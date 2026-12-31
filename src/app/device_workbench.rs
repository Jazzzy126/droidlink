use super::*;
use crate::adb;
use crate::theme;
use crate::tools::{DebugToggleKey, DeviceAction};
use crate::ui::{
    FONT_BODY, FONT_CAPTION, FONT_HEADING, FONT_ROW_TITLE, RADIUS_DEFAULT, RADIUS_LG, RADIUS_MD,
    RADIUS_XL, SPACE_LG, SPACE_MD, SPACE_SM, SPACE_XL, SPACE_XS, SUBHEADER_HEIGHT, WakeBtnStyle,
    chip_btn, focus_ring_shadow, is_activate_key, keyed_focus, ms_icon, segment_on_shadow,
    shortcut_label, status_pill, wake_btn, wake_btn_compact, wake_btn_xs, wb_switch_disabled, zpx,
};
use gpui_kit::{
    Anchor, AnyElement, FontWeight, InteractiveElement as _, KeyDownEvent, MouseButton,
    ParentElement as _, StatefulInteractiveElement as _, Styled as _, Window, div,
    prelude::FluentBuilder as _,
    component::{
        ActiveTheme as _, Sizable as _, WindowExt as _,
        button::{Button, ButtonVariant, ButtonVariants as _},
        h_flex,
        menu::{DropdownMenu as _, PopupMenuItem},
        scroll::ScrollableElement as _,
        spinner::Spinner,
        tooltip::Tooltip,
        v_flex,
    },
};

impl QuickLinkApp {
    pub(super) fn render_device_topbar_controls(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (AnyElement, Option<AnyElement>) {
        let ring = cx.theme().ring;
        let dark = cx.theme().mode.is_dark();
        let wb = theme::workbench(dark);
        let maybe_dev = self.current_device().cloned();

        let Some(dev) = maybe_dev else {
            return (
                div()
                    .text_size(FONT_BODY)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(wb.on_surface_variant)
                    .child("设备工作台")
                    .into_any_element(),
                None,
            );
        };

        let title = dev.model.clone().unwrap_or_else(|| dev.serial.clone());
        let has_model = dev.model.is_some();
        let is_ready = dev.state == "device";
        let mirroring = self.is_mirroring(&dev.serial);
        let serial = dev.serial.clone();
        let model = dev.model;

        let center = div()
            .text_size(FONT_BODY)
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(wb.on_surface)
            .child("设备工作台")
            .into_any_element();

        let inspector_on = self.inspector_visible();
        let (ins_fh, ins_focused) =
            keyed_focus("device-inspector-toggle-focus", true, window, cx);
        let ins_tip = format!("设备详情  {}", shortcut_label("Alt+Ctrl+B"));
        let inspector_toggle = div()
            .id("device-inspector-toggle")
            .track_focus(&ins_fh)
            .size(zpx(32.))
            .flex_shrink_0()
            .rounded(RADIUS_LG)
            .flex()
            .items_center()
            .justify_center()
            .when(ins_focused, |el| el.shadow(focus_ring_shadow(ring)))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .map(|el| {
                if inspector_on {
                    el.bg(wb.surface_high)
                        .text_color(wb.primary)
                        .border_1()
                        .border_color(wb.outline_variant)
                } else {
                    el.text_color(wb.on_surface_variant)
                        .hover(move |s| s.bg(wb.surface_high).text_color(wb.on_surface))
                }
            })
            .tooltip(move |window, cx| Tooltip::new(ins_tip.clone()).build(window, cx))
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| {
                if is_activate_key(ev) {
                    cx.stop_propagation();
                    this.toggle_inspector(cx);
                }
            }))
            .on_click(cx.listener(|this, _, _, cx| {
                cx.stop_propagation();
                this.toggle_inspector(cx);
            }))
            .child(ms_icon("dock_to_left", 18.));

        let theme = cx.theme();
        let mirror_btn = if mirroring {
            wake_btn_compact(
                "header-stop-mirror",
                Some("stop"),
                "停止投屏",
                WakeBtnStyle::Danger,
                false,
                cx.listener(move |this, _, window, cx| {
                    this.stop_mirror(&serial, window, cx);
                }),
                theme,
            )
        } else {
            wake_btn_compact(
                "header-start-mirror",
                Some("cast"),
                "投屏",
                WakeBtnStyle::Primary,
                !is_ready,
                cx.listener(move |this, _, window, cx| {
                    this.launch_mirror(&serial, model.as_deref(), window, cx);
                }),
                theme,
            )
        };

        let serial_for_menu = dev.serial.clone();
        let is_wireless = dev.is_wireless;
        let tcpip_port = self.tcpip_port;
        let title_for_dialog = title.clone();
        let weak_menu = cx.weak_entity();
        let more_btn = Button::new("device-more-btn")
            .ghost()
            .small()
            .tooltip("更多操作")
            .child(ms_icon("more_horiz", 16.))
            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, _| {
                let s_copy = serial_for_menu.clone();
                let s_tcp = serial_for_menu.clone();
                let s_disc = serial_for_menu.clone();
                let s_reb = serial_for_menu.clone();
                let label_reb = title_for_dialog.clone();
                let w_copy = weak_menu.clone();
                let w_apk = weak_menu.clone();
                let w_tcp = weak_menu.clone();
                let w_disc = weak_menu.clone();
                let w_reb = weak_menu.clone();

                let mut m = menu
                    .item(PopupMenuItem::new("复制序列号").on_click(move |_, _, cx| {
                        let _ = w_copy.update(cx, |this, cx| {
                            this.copy_inline("serial", s_copy.clone(), cx);
                        });
                    }))
                    .item(PopupMenuItem::new("安装 APK").on_click(move |_, _, cx| {
                        let _ = w_apk.update(cx, |this, cx| {
                            this.active_nav = NavTab::Apk;
                            cx.notify();
                        });
                    }));

                if !is_wireless && is_ready {
                    m = m.item(
                        PopupMenuItem::new(format!("开启无线 (tcpip {tcpip_port})")).on_click(
                            move |_, _, cx| {
                                let _ = w_tcp.update(cx, |this, cx| {
                                    let serial = s_tcp.clone();
                                    let port = this.tcpip_port;
                                    let tx = this.event_tx.clone();
                                    this.rt.spawn(async move {
                                        let res = adb::enable_tcpip(serial, port).await;
                                        let _ = tx.send(AppEvent::CommandFeedback {
                                            context: "开启 TCP/IP".into(),
                                            result: res,
                                            refresh_devices: false,
                                        });
                                    });
                                    cx.notify();
                                });
                            },
                        ),
                    );
                }

                if is_wireless {
                    m = m.item(PopupMenuItem::new("断开无线连接").on_click(move |_, _, cx| {
                        let _ = w_disc.update(cx, |this, cx| {
                            let addr = s_disc.clone();
                            let tx = this.event_tx.clone();
                            this.rt.spawn(async move {
                                let res = adb::disconnect_device(Some(addr)).await;
                                let _ = tx.send(AppEvent::CommandFeedback {
                                    context: "断开设备".into(),
                                    result: res,
                                    refresh_devices: true,
                                });
                            });
                            cx.notify();
                        });
                    }));
                }

                if is_ready {
                    m = m.separator().item(
                        PopupMenuItem::new("重启设备…")
                            .danger()
                            .on_click(move |_, window, cx| {
                                let _ = w_reb.update(cx, |this, cx| {
                                    this.confirm_reboot_device(
                                        s_reb.clone(),
                                        label_reb.clone(),
                                        window,
                                        cx,
                                    );
                                });
                            }),
                    );
                }

                m
            });

        let right = h_flex()
            .flex_shrink_0()
            .items_center()
            .gap(SPACE_SM)
            .child(
                h_flex()
                    .items_center()
                    .gap(zpx(6.))
                    .child(
                        div()
                            .size(zpx(8.))
                            .rounded_full()
                            .bg(if is_ready { wb.success } else { wb.warning }),
                    )
                    .child(
                        div()
                            .max_w(zpx(140.))
                            .truncate()
                            .when(!has_model, |el| el.font_family(theme::mono_font()))
                            .text_size(FONT_BODY)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(wb.on_surface)
                            .child(title),
                    )
                    .child(more_btn),
            )
            .child(mirror_btn)
            .child(inspector_toggle)
            .into_any_element();

        (center, Some(right))
    }

    fn render_device_segment_tabs(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ring = cx.theme().ring;
        let dark = cx.theme().mode.is_dark();
        let wb = theme::workbench(dark);

        let seg_items = [
            (DeviceSegment::Overview, "dashboard", "概览"),
            (DeviceSegment::Debug, "build", "调试"),
            (DeviceSegment::Files, "folder", "文件"),
        ];

        let mut seg_els = Vec::with_capacity(seg_items.len());
        for (seg, icon_name, label) in seg_items {
            let active = self.device_segment == seg;
            let (seg_fh, seg_focused) =
                keyed_focus(format!("dev-seg-focus:{}", seg.index()), true, window, cx);
            seg_els.push(
                h_flex()
                    .id(("dev-seg", seg.index()))
                    .track_focus(&seg_fh)
                    .h(zpx(24.))
                    .px(SPACE_MD)
                    .rounded(RADIUS_DEFAULT)
                    .items_center()
                    .gap(SPACE_XS)
                    .when(seg_focused, |el| el.shadow(focus_ring_shadow(ring)))
                    .map(|el| {
                        if active {
                            el.bg(if dark {
                                wb.surface_high
                            } else {
                                wb.surface_lowest
                            })
                            .shadow(segment_on_shadow(dark))
                            .text_color(wb.on_surface)
                            .font_weight(FontWeight::MEDIUM)
                        } else {
                            el.text_color(wb.on_surface_variant)
                                .hover(move |s| s.text_color(wb.on_surface))
                        }
                    })
                    .on_key_down(cx.listener(move |this, ev: &KeyDownEvent, _, cx| {
                        if is_activate_key(ev) {
                            cx.stop_propagation();
                            this.device_segment = seg;
                            if seg == DeviceSegment::Files && !this.selected_serial.is_empty() {
                                let s = this.selected_serial.clone();
                                let d = this.remote_dir.clone();
                                this.load_remote_files(&s, &d);
                            }
                            cx.notify();
                        }
                    }))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.device_segment = seg;
                        if seg == DeviceSegment::Files && !this.selected_serial.is_empty() {
                            let s = this.selected_serial.clone();
                            let d = this.remote_dir.clone();
                            this.load_remote_files(&s, &d);
                        }
                        cx.notify();
                    }))
                    .child(ms_icon(icon_name, 16.).text_color(if active {
                        wb.primary
                    } else {
                        wb.on_surface_variant
                    }))
                    .child(div().text_size(FONT_CAPTION).child(label)),
            );
        }

        let segmented = h_flex()
            .h(zpx(32.))
            .p(zpx(3.))
            .rounded(RADIUS_LG)
            .bg(wb.surface_low)
            .border_1()
            .border_color(wb.outline_variant)
            .items_center()
            .gap(SPACE_XS)
            .flex_shrink_0()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .children(seg_els);

        h_flex()
            .w_full()
            .h(SUBHEADER_HEIGHT)
            .flex_shrink_0()
            .px(SPACE_XL)
            .items_center()
            .child(segmented)
            .into_any_element()
    }

    pub(super) fn render_device_workbench(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (bg, overlay_bg) = {
            let theme = cx.theme();
            (theme.background, theme.overlay)
        };
        let docked = self.inspector_docked();
        let inspector_w = self.inspector_width_now();
        let show_inspector = inspector_w > 0.5 && self.current_device().is_some();
        let segment_tabs = self
            .current_device()
            .is_some()
            .then(|| self.render_device_segment_tabs(window, cx));
        let has_tabs = segment_tabs.is_some();

        let content = self.render_device_content(window, cx);

        let docked_inspector = (docked && show_inspector).then(|| self.render_inspector(window, cx));
        let overlay_inspector =
            (!docked && self.inspector_overlay_open && self.current_device().is_some())
                .then(|| self.render_inspector(window, cx));

        div()
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .min_h_0()
            .flex()
            .flex_col()
            .bg(bg)
            .child(
                h_flex()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .min_h_0()
                            .children(segment_tabs)
                            .child(
                                div()
                                    .id("device-workbench-scroll")
                                    .flex_1()
                                    .min_w_0()
                                    .min_h_0()
                                    .overflow_y_scrollbar()
                                    .child(
                                        v_flex()
                                            .w_full()
                                            .px(SPACE_XL)
                                            .pb(SPACE_XL)
                                            .when(has_tabs, |el| el.pt(SPACE_SM))
                                            .when(!has_tabs, |el| el.pt(SPACE_XL))
                                            .child(content),
                                    ),
                            ),
                    )
                    .children(docked_inspector),
            )
            .when_some(overlay_inspector, |el, ins| {
                el.child(
                    div()
                        .id("inspector-overlay-backdrop")
                        .absolute()
                        .top_0()
                        .left_0()
                        .right_0()
                        .bottom_0()
                        .bg(overlay_bg)
                        .flex()
                        .justify_end()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.inspector_overlay_open = false;
                                this.inspector_anim =
                                    Some(PanelAnim::new(this.inspector_width_now(), 0.));
                                cx.notify();
                            }),
                        )
                        .child(
                            div()
                                .h_full()
                                .shadow_lg()
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .child(ins),
                        ),
                )
            })
            .into_any_element()
    }

    fn confirm_reboot_device(
        &self,
        serial: String,
        label: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let weak = cx.weak_entity();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let serial = serial.clone();
            let weak = weak.clone();
            alert
                .confirm()
                .centered()
                .title(format!("重启设备「{label}」？"))
                .description("设备将立即重新启动，当前投屏与调试会话会断开。")
                .ok_text("重启")
                .ok_variant(ButtonVariant::Danger)
                .cancel_text("取消")
                .on_ok(move |_, _, cx| {
                    let _ = weak.update(cx, |this, cx| {
                        this.run_device_action(&serial, DeviceAction::Reboot);
                        cx.notify();
                    });
                    true
                })
        });
    }

    fn render_device_content(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let wb = theme::workbench(theme.mode.is_dark());

        let Some(dev) = self.current_device().cloned() else {
            return v_flex()
                .w_full()
                .py(zpx(88.))
                .items_center()
                .gap(SPACE_SM)
                .child(
                    div()
                        .size(zpx(48.))
                        .rounded(RADIUS_MD)
                        .bg(wb.surface_high)
                        .border_1()
                        .border_color(wb.outline_variant)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(ms_icon("smartphone", 24.).text_color(wb.on_surface_variant)),
                )
                .child(
                    div()
                        .pt(SPACE_XS)
                        .text_size(FONT_HEADING)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(wb.on_surface)
                        .child("未选中设备"),
                )
                .child(
                    div()
                        .pb(SPACE_SM)
                        .text_size(FONT_CAPTION)
                        .text_color(wb.on_surface_variant)
                        .child("通过 USB 连接并开启调试，或在左侧点击发现的无线设备"),
                )
                .child(wake_btn(
                    "empty-go-wireless",
                    Some("wifi"),
                    "前往无线配对",
                    WakeBtnStyle::Primary,
                    false,
                    cx.listener(|this, _, _, cx| {
                        this.active_nav = NavTab::Wireless;
                        cx.notify();
                    }),
                    theme,
                ))
                .into_any_element();
        };

        match self.device_segment {
            DeviceSegment::Overview => self.render_overview_segment(&dev, window, cx),
            DeviceSegment::Debug => self.render_debug_segment(&dev, cx),
            DeviceSegment::Files => self.render_files_segment(&dev, window, cx),
        }
    }

    fn render_overview_segment(
        &mut self,
        dev: &AdbDevice,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ring = cx.theme().ring;
        let is_ready = dev.state == "device";
        let mut act_focus_states = Vec::with_capacity(6);
        for i in 0..6 {
            act_focus_states.push(keyed_focus(
                format!("ov-act-focus:{i}"),
                is_ready,
                window,
                cx,
            ));
        }
        let theme = cx.theme();
        let wb = theme::workbench(theme.mode.is_dark());
        let mirror_session = self.active_mirrors.iter().find(|s| s.serial == dev.serial);
        let serial_for_actions = dev.serial.clone();

        // 1. Online Status Banner
        let status_banner = h_flex()
            .w_full()
            .p(SPACE_SM)
            .rounded(RADIUS_XL)
            .bg(wb.surface_low)
            .border_1()
            .border_color(wb.outline_variant)
            .items_center()
            .gap(SPACE_MD)
            .child(
                div()
                    .size(zpx(40.))
                    .flex_shrink_0()
                    .rounded(RADIUS_DEFAULT)
                    .bg(wb.surface_high)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        ms_icon("link", 22.)
                            .text_color(if is_ready { wb.success } else { wb.warning }),
                    ),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(zpx(2.))
                    .child(
                        h_flex()
                            .items_center()
                            .gap(SPACE_SM)
                            .child(
                                div()
                                    .font_family(theme::headline_font())
                                    .text_size(FONT_HEADING)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(wb.on_surface)
                                    .child(if is_ready {
                                        "设备在线"
                                    } else {
                                        "等待授权"
                                    }),
                            )
                            .child(status_pill(
                                if dev.is_wireless {
                                    "ADB TLS 已连接"
                                } else {
                                    "USB 已连接"
                                },
                                if is_ready { wb.success } else { wb.warning },
                                theme,
                            ))
                            .when_some(mirror_session, |el, s| {
                                el.child(status_pill(
                                    format!("投屏中 · PID {}", s.pid),
                                    wb.primary,
                                    theme,
                                ))
                            }),
                    )
                    .child(
                        div()
                            .truncate()
                            .font_family(theme::mono_font())
                            .text_size(FONT_CAPTION)
                            .text_color(wb.on_surface_variant)
                            .child(format!(
                                "{} · {}",
                                if dev.is_wireless {
                                    "无线调试"
                                } else {
                                    "USB 连接"
                                },
                                dev.serial
                            )),
                    ),
            );

        // 2. Quick Controls (6 vertical icon cards)
        let dev_label = dev.model.clone().unwrap_or_else(|| dev.serial.clone());
        let quick_actions: [(DeviceAction, &'static str, &str, bool); 6] = [
            (DeviceAction::ForegroundActivity, "layers", "前台 Activity", false),
            (DeviceAction::Wakeup, "wb_sunny", "唤醒", false),
            (DeviceAction::Sleep, "bedtime", "息屏", false),
            (DeviceAction::KeyHome, "home", "Home", false),
            (DeviceAction::KeyBack, "arrow_back", "返回", false),
            (DeviceAction::Reboot, "restart_alt", "重启…", true),
        ];

        let mut action_cards: Vec<AnyElement> = Vec::with_capacity(quick_actions.len());
        for (i, (act, icon_name, label, is_danger)) in quick_actions.into_iter().enumerate() {
            let s = serial_for_actions.clone();
            let s_key = serial_for_actions.clone();
            let dlg_label = dev_label.clone();
            let dlg_label_key = dev_label.clone();
            let icon_color = if is_danger {
                wb.error
            } else if i == 0 {
                wb.primary
            } else {
                wb.on_surface_variant
            };
            let (act_fh, act_focused) = act_focus_states[i].clone();
            action_cards.push(
                v_flex()
                    .id(("ov-act", i))
                    .track_focus(&act_fh)
                    .flex_1()
                    .min_w_0()
                    .p(SPACE_MD)
                    .rounded(RADIUS_XL)
                    .border_1()
                    .items_center()
                    .justify_center()
                    .gap(SPACE_XS)
                    .when(act_focused, |el| el.shadow(focus_ring_shadow(ring)))
                    .map(|el| {
                        if is_danger {
                            el.bg(wb.surface_low)
                                .border_color(wb.outline_variant)
                                .text_color(wb.error)
                        } else {
                            el.bg(wb.surface_low)
                                .border_color(wb.outline_variant)
                                .text_color(wb.on_surface)
                        }
                    })
                    .when(!is_ready, |el| el.opacity(0.45))
                    .when(is_ready, |el| {
                        el.hover(move |st| st.bg(wb.surface_high))
                            .active(|st| st.opacity(0.8))
                            .on_key_down(cx.listener(move |this, ev: &KeyDownEvent, window, cx| {
                                if is_activate_key(ev) {
                                    cx.stop_propagation();
                                    if matches!(act, DeviceAction::Reboot) {
                                        this.confirm_reboot_device(
                                            s_key.clone(),
                                            dlg_label_key.clone(),
                                            window,
                                            cx,
                                        );
                                        return;
                                    }
                                    this.run_device_action(&s_key, act);
                                    cx.notify();
                                }
                            }))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                if matches!(act, DeviceAction::Reboot) {
                                    this.confirm_reboot_device(
                                        s.clone(),
                                        dlg_label.clone(),
                                        window,
                                        cx,
                                    );
                                    return;
                                }
                                this.run_device_action(&s, act);
                                cx.notify();
                            }))
                    })
                    .child(ms_icon(icon_name, 20.).text_color(icon_color))
                    .child(
                        div()
                            .truncate()
                            .text_size(FONT_CAPTION)
                            .font_weight(FontWeight::MEDIUM)
                            .child(label),
                    )
                    .into_any_element(),
            );
        }

        let zoom = crate::ui_zoom::factor();
        let ins_w = if self.inspector_docked() && self.inspector_open {
            crate::ui::INSPECTOR_WIDTH.0 * zoom
        } else {
            0.
        };
        let available_w = (f32::from(self.reader_area()) - ins_w).max(0.);
        let use_two_rows = available_w < 640. * zoom;

        let actions_grid: AnyElement = if use_two_rows {
            let row1: Vec<AnyElement> = action_cards.drain(..3).collect();
            let row2 = action_cards;
            v_flex()
                .w_full()
                .gap(SPACE_SM)
                .child(h_flex().w_full().gap(SPACE_SM).children(row1))
                .child(h_flex().w_full().gap(SPACE_SM).children(row2))
                .into_any_element()
        } else {
            h_flex()
                .w_full()
                .gap(SPACE_SM)
                .children(action_cards)
                .into_any_element()
        };

        let quick_controls_section = v_flex()
            .w_full()
            .gap(SPACE_MD)
            .child(
                h_flex()
                    .w_full()
                    .items_baseline()
                    .justify_between()
                    .child(section_title("快捷控制", wb.on_surface))
                    .child(
                        div()
                            .text_size(FONT_CAPTION)
                            .text_color(wb.on_surface_variant)
                            .child("即时向设备发送按键与电源指令"),
                    ),
            )
            .child(actions_grid);

        // 3. Scrcpy Quality Quick-Select Card
        let max_sizes = [
            (0u32, "原始"),
            (800, "800p"),
            (1024, "1024p"),
            (1280, "1280p"),
            (1920, "1920p"),
        ];
        let max_fps_list = [
            (0u32, "不限"),
            (30, "30"),
            (60, "60"),
            (90, "90"),
            (120, "120"),
        ];
        let cfg_size = self.scrcpy_config.max_size;
        let cfg_fps = self.scrcpy_config.max_fps;

        let dev_mirroring = mirror_session.is_some();
        let dirty_hint = (dev_mirroring && self.scrcpy_dirty_while_mirroring).then(|| {
            let s_restart = dev.serial.clone();
            let m_restart = dev.model.clone();
            h_flex()
                .w_full()
                .p(SPACE_SM)
                .rounded(RADIUS_MD)
                .bg(wb.surface_high)
                .border_1()
                .border_color(wb.warning)
                .items_center()
                .justify_between()
                .gap(SPACE_SM)
                .child(
                    h_flex()
                        .items_center()
                        .gap(SPACE_XS)
                        .child(ms_icon("info", 15.).text_color(wb.warning))
                        .child(
                            div()
                                .text_size(FONT_CAPTION)
                                .text_color(wb.on_surface)
                                .child("参数修改将在下次投屏生效"),
                        ),
                )
                .child(wake_btn_xs(
                    "ov-restart-mirror",
                    Some("refresh"),
                    "重启投屏",
                    WakeBtnStyle::Primary,
                    24.,
                    false,
                    false,
                    cx.listener(move |this, _, window, cx| {
                        this.stop_mirror(&s_restart, window, cx);
                        this.launch_mirror(&s_restart, m_restart.as_deref(), window, cx);
                    }),
                    theme,
                ))
        });

        let preset_card = v_flex()
            .w_full()
            .p(SPACE_LG)
            .rounded(RADIUS_XL)
            .bg(wb.surface_low)
            .border_1()
            .border_color(wb.outline_variant)
            .gap(SPACE_LG)
            .child(
                h_flex()
                    .w_full()
                    .pb(SPACE_SM)
                    .border_b_1()
                    .border_color(wb.outline_variant)
                    .items_center()
                    .justify_between()
                    .child(section_title("投屏画质快选", wb.on_surface))
                    .child(wake_btn_xs(
                        "ov-all-scrcpy",
                        Some("tune"),
                        "全部参数",
                        WakeBtnStyle::Ghost,
                        24.,
                        false,
                        false,
                        cx.listener(|this, _, _, cx| {
                            this.active_nav = NavTab::Scrcpy;
                            cx.notify();
                        }),
                        theme,
                    )),
            )
            .children(dirty_hint)
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .gap(SPACE_MD)
                    .child(
                        div()
                            .text_size(FONT_ROW_TITLE)
                            .text_color(wb.on_surface_variant)
                            .child("最大分辨率"),
                    )
                    .child(h_flex().gap(SPACE_XS).flex_wrap().children(
                        max_sizes.into_iter().map(|(val, label)| {
                            chip_btn(
                                ("ov-size", val as usize),
                                label,
                                cfg_size == val,
                                cx.listener(move |this, _, _, cx| {
                                    this.scrcpy_config.max_size = val;
                                    if dev_mirroring {
                                        this.scrcpy_dirty_while_mirroring = true;
                                    }
                                    cx.notify();
                                }),
                                theme,
                            )
                        }),
                    )),
            )
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .gap(SPACE_MD)
                    .child(
                        div()
                            .text_size(FONT_ROW_TITLE)
                            .text_color(wb.on_surface_variant)
                            .child("最大帧率 (FPS)"),
                    )
                    .child(h_flex().gap(SPACE_XS).flex_wrap().children(
                        max_fps_list.into_iter().map(|(val, label)| {
                            chip_btn(
                                ("ov-fps", val as usize),
                                label,
                                cfg_fps == val,
                                cx.listener(move |this, _, _, cx| {
                                    this.scrcpy_config.max_fps = val;
                                    if dev_mirroring {
                                        this.scrcpy_dirty_while_mirroring = true;
                                    }
                                    cx.notify();
                                }),
                                theme,
                            )
                        }),
                    )),
            );

        let last_out = (!self.last_action_output.is_empty()).then(|| {
            v_flex()
                .w_full()
                .gap(SPACE_SM)
                .child(section_title("最近输出", wb.on_surface))
                .child(
                    div()
                        .w_full()
                        .p(SPACE_MD)
                        .rounded(RADIUS_XL)
                        .bg(wb.surface_lowest)
                        .border_1()
                        .border_color(wb.outline_variant)
                        .font_family(theme::mono_font())
                        .text_size(FONT_CAPTION)
                        .text_color(wb.on_surface)
                        .child(self.last_action_output.clone()),
                )
        });

        v_flex()
            .w_full()
            .gap(SPACE_XL)
            .child(status_banner)
            .child(quick_controls_section)
            .child(preset_card)
            .children(last_out)
            .into_any_element()
    }

    fn render_debug_segment(
        &mut self,
        dev: &AdbDevice,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let wb = theme::workbench(theme.mode.is_dark());
        let serial = dev.serial.clone();
        let is_ready = dev.state == "device";

        let header = h_flex()
            .w_full()
            .items_center()
            .justify_between()
            .gap(SPACE_MD)
            .child(
                v_flex()
                    .gap(zpx(2.))
                    .child(
                        div()
                            .font_family(theme::headline_font())
                            .text_size(FONT_HEADING)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(wb.on_surface)
                            .child("开发者调试开关"),
                    )
                    .child(
                        div()
                            .text_size(FONT_CAPTION)
                            .text_color(wb.on_surface_variant)
                            .child("通过 ADB 实时读写系统调试属性，变更立即在设备上生效"),
                    ),
            )
            .child(wake_btn_xs(
                "dbg-refresh",
                Some("refresh"),
                "刷新状态",
                WakeBtnStyle::Subtle,
                28.,
                true,
                !is_ready,
                cx.listener({
                    let s = serial.clone();
                    move |this, _, _, cx| {
                        this.load_debug_toggles(&s);
                        cx.notify();
                    }
                }),
                theme,
            ));

        let not_ready_banner = (!is_ready).then(|| {
            h_flex()
                .w_full()
                .p(SPACE_MD)
                .rounded(RADIUS_XL)
                .bg(wb.surface_low)
                .border_1()
                .border_color(wb.warning)
                .items_center()
                .gap(SPACE_SM)
                .child(ms_icon("warning", 18.).text_color(wb.warning))
                .child(
                    div()
                        .text_size(FONT_CAPTION)
                        .text_color(wb.on_surface)
                        .child("设备未就绪，请先在手机上允许 USB 调试后再修改开关"),
                )
        });

        if self.toggles_loading {
            return v_flex()
                .w_full()
                .gap(SPACE_LG)
                .child(header)
                .child(
                    h_flex()
                        .gap(SPACE_SM)
                        .items_center()
                        .py(SPACE_LG)
                        .text_size(FONT_CAPTION)
                        .text_color(wb.on_surface_variant)
                        .child(Spinner::new().with_size(zpx(15.)))
                        .child("正在读取开关状态"),
                )
                .into_any_element();
        }

        let t = self.debug_toggles.clone();
        let rows = [
            (
                "dbg-layout",
                "显示布局边界",
                "debug.layout",
                t.layout_bounds,
                DebugToggleKey::LayoutBounds,
            ),
            (
                "dbg-pointer",
                "指针位置",
                "pointer_location",
                t.pointer_location,
                DebugToggleKey::PointerLocation,
            ),
            (
                "dbg-touches",
                "显示触摸点",
                "show_touches",
                t.show_touches,
                DebugToggleKey::ShowTouches,
            ),
            (
                "dbg-dark",
                "系统深色模式",
                "uimode night",
                t.dark_mode,
                DebugToggleKey::DarkMode,
            ),
        ];

        let card = v_flex()
            .w_full()
            .rounded(RADIUS_XL)
            .bg(wb.surface_low)
            .border_1()
            .border_color(wb.outline_variant)
            .when(!is_ready, |el| el.opacity(0.6))
            .children(
                rows.into_iter()
                    .enumerate()
                    .map(|(i, (id, title, sub, checked, key))| {
                        let s = serial.clone();
                        h_flex()
                            .w_full()
                            .p(SPACE_LG)
                            .when(i > 0, |el| {
                                el.border_t_1().border_color(wb.outline_variant)
                            })
                            .when(is_ready, |el| el.hover(move |s| s.bg(wb.surface_container)))
                            .items_center()
                            .justify_between()
                            .gap(SPACE_MD)
                            .child(
                                v_flex()
                                    .gap(zpx(2.))
                                    .child(
                                        div()
                                            .text_size(FONT_BODY)
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(wb.on_surface)
                                            .child(title),
                                    )
                                    .child(
                                        div()
                                            .font_family(theme::mono_font())
                                            .text_size(FONT_CAPTION)
                                            .text_color(wb.on_surface_variant)
                                            .child(sub),
                                    ),
                            )
                            .child(wb_switch_disabled(
                                id,
                                checked,
                                !is_ready,
                                cx.listener(move |this, v: &bool, _, _| {
                                    this.set_debug_toggle(
                                        &s,
                                        key,
                                        if *v { "true" } else { "false" },
                                    );
                                }),
                                theme,
                            ))
                    }),
            )
            .child(
                h_flex()
                    .w_full()
                    .p(SPACE_LG)
                    .border_t_1()
                    .border_color(wb.outline_variant)
                    .items_center()
                    .justify_between()
                    .gap(SPACE_MD)
                    .child(
                        v_flex()
                            .gap(zpx(2.))
                            .child(
                                div()
                                    .text_size(FONT_BODY)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(wb.on_surface)
                                    .child("系统动画缩放"),
                            )
                            .child(
                                div()
                                    .font_family(theme::mono_font())
                                    .text_size(FONT_CAPTION)
                                    .text_color(wb.on_surface_variant)
                                    .child("window / transition / animator scale"),
                            ),
                    )
                    .child(h_flex().gap(SPACE_XS).children(
                        ["0", "0.5", "1", "2", "5"].into_iter().enumerate().map(
                            |(i, scale)| {
                                let active = t.animation_scale == scale
                                    || t.animation_scale == format!("{scale}.0");
                                let s = serial.clone();
                                chip_btn(
                                    ("dbg-anim", i),
                                    format!("{scale}x"),
                                    active,
                                    cx.listener(move |this, _, _, _| {
                                        if is_ready {
                                            this.set_debug_toggle(
                                                &s,
                                                DebugToggleKey::AnimationScale,
                                                scale,
                                            );
                                        }
                                    }),
                                    theme,
                                )
                            },
                        ),
                    )),
            );

        v_flex()
            .w_full()
            .gap(SPACE_LG)
            .child(header)
            .children(not_ready_banner)
            .child(card)
            .into_any_element()
    }
}

fn section_title(text: &str, fg: gpui_kit::Hsla) -> AnyElement {
    div()
        .text_size(FONT_BODY)
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(fg)
        .child(text.to_string())
        .into_any_element()
}
