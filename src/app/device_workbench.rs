use super::*;
use crate::adb;
use crate::theme::{self, ActiveAntTheme as _};
use crate::tools::{DebugToggleKey, DeviceAction};
use crate::ui::{
    AntButton, AntEmpty, AntSegmented, AntSelect, AntSwitch, AntTag, ButtonSize, ButtonVariant,
    SelectOption, TagColor, focus_ring_shadow, is_activate_key, keyed_focus, ms_icon,
    shortcut_label, zpx,
};
use gpui_kit::{
    Anchor, AnyElement, FontWeight, InteractiveElement as _, KeyDownEvent, MouseButton,
    ParentElement as _, StatefulInteractiveElement as _, Styled as _, Window, div,
    prelude::FluentBuilder as _,
    component::{
        ActiveTheme as _, Sizable as _, WindowExt as _,
        button::{Button, ButtonVariant as KitButtonVariant, ButtonVariants as _},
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
        let ant = cx.ant_theme();
        let map = ant.map;
        let alias = ant.alias;
        let ring = map.color_primary;
        let has_dev = self.current_device().is_some();

        let center = h_flex()
            .items_center()
            .gap(map.size_xs)
            .child(ms_icon("smartphone", 16.).text_color(if has_dev {
                map.color_primary
            } else {
                alias.color_icon
            }))
            .child(
                div()
                    .text_size(map.font_size)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(if has_dev {
                        map.color_text
                    } else {
                        map.color_text_secondary
                    })
                    .child("设备工作台"),
            )
            .into_any_element();

        if !has_dev {
            return (center, None);
        }

        let inspector_on = self.inspector_visible(cx);
        let (ins_fh, ins_focused) =
            keyed_focus("device-inspector-toggle-focus", true, window, cx);
        let ins_tip = format!("设备详情  {}", shortcut_label("Alt+Ctrl+B"));
        let inspector_toggle = div()
            .id("device-inspector-toggle")
            .track_focus(&ins_fh)
            .size(zpx(32.))
            .flex_shrink_0()
            .rounded(map.border_radius_lg)
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .when(ins_focused, |el| el.shadow(focus_ring_shadow(ring)))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .map(|el| {
                if inspector_on {
                    el.bg(map.color_primary_bg)
                        .text_color(map.color_primary_text)
                } else {
                    el.text_color(map.color_text_secondary)
                        .hover(move |s| s.bg(alias.color_bg_text_hover).text_color(map.color_text))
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
            .child(ms_icon("dock_to_left", 18.))
            .into_any_element();

        (center, Some(inspector_toggle))
    }

    fn render_device_segment_tabs(
        &self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let seg_items = [
            (DeviceSegment::Overview, "dashboard", "概览"),
            (DeviceSegment::Debug, "build", "调试"),
            (DeviceSegment::Files, "folder", "文件"),
        ];
        let weak = cx.weak_entity();
        let segmented = AntSegmented::new(
            "dev-seg",
            &seg_items,
            self.device_segment,
            self.device_seg_pos_now(),
            84.,
        )
        .on_select(move |seg, _, cx| {
            let _ = weak.update(cx, |this, cx| this.set_device_segment(seg, cx));
        });

        let right_actions: Option<AnyElement> = self.current_device().cloned().map(|dev| {
            let title = dev.model.clone().unwrap_or_else(|| dev.serial.clone());
            let is_ready = dev.state == "device";
            let mirroring = self.is_mirroring(&dev.serial);
            let serial = dev.serial.clone();
            let model = dev.model;

            let mirror_btn = if mirroring {
                AntButton::new("header-stop-mirror", "停止投屏")
                    .icon("stop")
                    .danger(true)
                    .size(ButtonSize::Compact)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.stop_mirror(&serial, window, cx);
                    }))
            } else {
                AntButton::new("header-start-mirror", "投屏")
                    .icon("cast")
                    .primary()
                    .size(ButtonSize::Compact)
                    .disabled(!is_ready)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.launch_mirror(&serial, model.as_deref(), window, cx);
                    }))
            };

            let serial_for_menu = dev.serial;
            let is_wireless = dev.is_wireless;
            let tcpip_port = self.tcpip_port;
            let title_for_dialog = title;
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

            h_flex()
                .flex_shrink_0()
                .items_center()
                .gap(cx.ant_theme().map.size_xs)
                .child(more_btn)
                .child(mirror_btn)
                .into_any_element()
        });

        let ant = cx.ant_theme();
        h_flex()
            .w_full()
            .h(ant.components.layout.subheader_height)
            .flex_shrink_0()
            .px(ant.map.size_lg)
            .border_b_1()
            .border_color(ant.alias.color_split)
            .items_center()
            .justify_between()
            .child(segmented)
            .children(right_actions)
            .into_any_element()
    }

    pub(super) fn render_device_workbench(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ant = cx.ant_theme().clone();
        let bg = ant.map.color_bg_layout;
        let overlay_bg = cx.theme().overlay;
        let docked = self.inspector_docked(cx);
        let inspector_w = self.inspector_width_now(cx);
        let show_inspector = inspector_w > 0.5 && self.current_device().is_some();
        let segment_tabs = self
            .current_device()
            .is_some()
            .then(|| self.render_device_segment_tabs(window, cx));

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
                                            .px(ant.map.size_lg)
                                            .py(ant.map.size)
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
                                    Some(PanelAnim::new(this.inspector_width_now(cx), 0.));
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
                .ok_variant(KitButtonVariant::Danger)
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
        let Some(dev) = self.current_device().cloned() else {
            let action = AntButton::new("empty-go-wireless", "前往无线配对")
                .icon("wifi")
                .primary()
                .on_click(cx.listener(|this, _, _, cx| {
                    this.active_nav = NavTab::Wireless;
                    cx.notify();
                }));
            return div()
                .w_full()
                .py(cx.ant_theme().map.size_lg)
                .child(
                    AntEmpty::new("smartphone", "未选中设备")
                        .description("通过 USB 连接并开启调试，或在左侧点击发现的无线设备")
                        .action(action),
                )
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
        let ant = cx.ant_theme().clone();
        let map = ant.map;
        let alias = ant.alias;
        let ring = map.color_primary;
        let mirror_session = self.active_mirrors.iter().find(|s| s.serial == dev.serial);
        let serial_for_actions = dev.serial.clone();

        // 1. Online Status Banner
        let status_banner = h_flex()
            .w_full()
            .px(map.size)
            .py(map.size_sm)
            .rounded(map.border_radius_lg)
            .bg(map.color_bg_container)
            .border_1()
            .border_color(map.color_border_secondary)
            .items_center()
            .gap(map.size_sm)
            .child(
                div()
                    .size(zpx(40.))
                    .flex_shrink_0()
                    .rounded(map.border_radius)
                    .bg(if is_ready {
                        map.color_success_bg
                    } else {
                        map.color_warning_bg
                    })
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(ms_icon("link", 22.).text_color(if is_ready {
                        map.color_success
                    } else {
                        map.color_warning
                    })),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(zpx(2.))
                    .child(
                        h_flex()
                            .items_center()
                            .gap(map.size_xs)
                            .child(
                                div()
                                    .font_family(theme::headline_font())
                                    .text_size(map.font_size_lg)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(map.color_text)
                                    .child(if is_ready {
                                        "设备在线"
                                    } else {
                                        "等待授权"
                                    }),
                            )
                            .child(
                                AntTag::new(if dev.is_wireless {
                                    "ADB TLS 已连接"
                                } else {
                                    "USB 已连接"
                                })
                                .color(if is_ready {
                                    TagColor::Success
                                } else {
                                    TagColor::Warning
                                }),
                            )
                            .when_some(mirror_session, |el, s| {
                                el.child(
                                    AntTag::new(format!("投屏中 · PID {}", s.pid))
                                        .color(TagColor::Primary),
                                )
                            }),
                    )
                    .child(
                        div()
                            .truncate()
                            .font_family(theme::mono_font())
                            .text_size(map.font_size_sm)
                            .text_color(map.color_text_secondary)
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
                map.color_error
            } else {
                map.color_text_secondary
            };
            let (act_fh, act_focused) = act_focus_states[i].clone();
            action_cards.push(
                v_flex()
                    .id(("ov-act", i))
                    .track_focus(&act_fh)
                    .flex_1()
                    .min_w_0()
                    .p(map.size_sm)
                    .rounded(map.border_radius_lg)
                    .items_center()
                    .justify_center()
                    .gap(map.size_xxs)
                    .border_1()
                    .border_color(map.color_border_secondary)
                    .when(act_focused, |el| el.shadow(focus_ring_shadow(ring)))
                    .map(|el| {
                        if is_danger {
                            el.bg(map.color_error_bg).text_color(map.color_error_text)
                        } else {
                            el.bg(map.color_fill_quaternary).text_color(map.color_text)
                        }
                    })
                    .when(!is_ready, |el| el.opacity(0.45))
                    .when(is_ready, |el| {
                        el.cursor_pointer()
                            .hover(move |st| {
                                if is_danger {
                                    st.border_color(map.color_error_border)
                                } else {
                                    st.bg(map.color_fill_tertiary)
                                        .border_color(map.color_border)
                                }
                            })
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
                            .text_size(map.font_size_sm)
                            .font_weight(FontWeight::MEDIUM)
                            .child(label),
                    )
                    .into_any_element(),
            );
        }

        let zoom = crate::ui_zoom::factor();
        let ins_w = if self.inspector_docked(cx) && self.inspector_open {
            ant.components.layout.inspector_width_f32 * zoom
        } else {
            0.
        };
        let available_w = (f32::from(self.reader_area(cx)) - ins_w).max(0.);
        let use_two_rows = available_w < 640. * zoom;

        let actions_grid: AnyElement = if use_two_rows {
            let row1: Vec<AnyElement> = action_cards.drain(..3).collect();
            let row2 = action_cards;
            v_flex()
                .w_full()
                .gap(map.size_xs)
                .child(h_flex().w_full().gap(map.size_xs).children(row1))
                .child(h_flex().w_full().gap(map.size_xs).children(row2))
                .into_any_element()
        } else {
            h_flex()
                .w_full()
                .gap(map.size_xs)
                .children(action_cards)
                .into_any_element()
        };

        let quick_controls_section = v_flex()
            .w_full()
            .p(map.size)
            .rounded(map.border_radius_lg)
            .bg(map.color_bg_container)
            .border_1()
            .border_color(map.color_border_secondary)
            .gap(map.size_sm)
            .child(
                h_flex()
                    .w_full()
                    .pb(map.size_xs)
                    .border_b_1()
                    .border_color(alias.color_split)
                    .items_baseline()
                    .justify_between()
                    .child(section_title("快捷控制", map.color_text, map.font_size))
                    .child(
                        div()
                            .text_size(map.font_size_sm)
                            .text_color(map.color_text_secondary)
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
                .p(map.size_xs)
                .rounded(map.border_radius)
                .bg(map.color_warning_bg)
                .border_1()
                .border_color(map.color_warning_border)
                .items_center()
                .justify_between()
                .gap(map.size_xs)
                .child(
                    h_flex()
                        .items_center()
                        .gap(map.size_xxs)
                        .child(ms_icon("info", 15.).text_color(map.color_warning))
                        .child(
                            div()
                                .text_size(map.font_size_sm)
                                .text_color(map.color_text)
                                .child("参数修改将在下次投屏生效"),
                        ),
                )
                .child(
                    AntButton::new("ov-restart-mirror", "重启投屏")
                        .icon("refresh")
                        .primary()
                        .size(ButtonSize::Small)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.stop_mirror(&s_restart, window, cx);
                            this.launch_mirror(&s_restart, m_restart.as_deref(), window, cx);
                        })),
                )
        });

        let preset_card = v_flex()
            .w_full()
            .rounded(map.border_radius_lg)
            .bg(map.color_bg_container)
            .border_1()
            .border_color(map.color_border_secondary)
            .child(
                h_flex()
                    .w_full()
                    .px(map.size)
                    .py(map.size_sm)
                    .items_center()
                    .justify_between()
                    .child(section_title("投屏画质快选", map.color_text, map.font_size))
                    .child(
                        AntButton::new("ov-all-scrcpy", "全部参数")
                            .icon("tune")
                            .variant(ButtonVariant::Text)
                            .size(ButtonSize::Small)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.active_nav = NavTab::Scrcpy;
                                cx.notify();
                            })),
                    ),
            )
            .when_some(dirty_hint, |el, hint| {
                el.child(div().w_full().px(map.size).pb(map.size_sm).child(hint))
            })
            .child(
                h_flex()
                    .w_full()
                    .px(map.size)
                    .py(map.size_sm)
                    .border_t_1()
                    .border_color(alias.color_split)
                    .items_center()
                    .justify_between()
                    .gap(map.size_sm)
                    .child(
                        v_flex()
                            .gap(zpx(2.))
                            .child(
                                div()
                                    .text_size(map.font_size)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(map.color_text)
                                    .child("最大分辨率"),
                            )
                            .child(
                                div()
                                    .font_family(theme::mono_font())
                                    .text_size(map.font_size_sm)
                                    .text_color(map.color_text_secondary)
                                    .child("--max-size"),
                            ),
                    )
                    .child({
                        let weak = cx.weak_entity();
                        let cur_label = max_sizes
                            .iter()
                            .find(|(v, _)| *v == cfg_size)
                            .map(|(_, l)| (*l).to_string())
                            .unwrap_or_else(|| format!("{cfg_size}p"));
                        AntSelect::new(
                            "ov-size-dd",
                            cur_label,
                            max_sizes
                                .into_iter()
                                .map(|(val, label)| SelectOption::new(val, label, cfg_size == val))
                                .collect(),
                        )
                        .on_select(move |val, _, cx| {
                            let _ = weak.update(cx, |this, cx| {
                                this.scrcpy_config.max_size = val;
                                if dev_mirroring {
                                    this.scrcpy_dirty_while_mirroring = true;
                                }
                                cx.notify();
                            });
                        })
                    }),
            )
            .child(
                h_flex()
                    .w_full()
                    .px(map.size)
                    .py(map.size_sm)
                    .border_t_1()
                    .border_color(alias.color_split)
                    .items_center()
                    .justify_between()
                    .gap(map.size_sm)
                    .child(
                        v_flex()
                            .gap(zpx(2.))
                            .child(
                                div()
                                    .text_size(map.font_size)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(map.color_text)
                                    .child("最大帧率 (FPS)"),
                            )
                            .child(
                                div()
                                    .font_family(theme::mono_font())
                                    .text_size(map.font_size_sm)
                                    .text_color(map.color_text_secondary)
                                    .child("--max-fps"),
                            ),
                    )
                    .child({
                        let weak = cx.weak_entity();
                        let cur_label = max_fps_list
                            .iter()
                            .find(|(v, _)| *v == cfg_fps)
                            .map(|(_, l)| (*l).to_string())
                            .unwrap_or_else(|| cfg_fps.to_string());
                        AntSelect::new(
                            "ov-fps-dd",
                            cur_label,
                            max_fps_list
                                .into_iter()
                                .map(|(val, label)| SelectOption::new(val, label, cfg_fps == val))
                                .collect(),
                        )
                        .on_select(move |val, _, cx| {
                            let _ = weak.update(cx, |this, cx| {
                                this.scrcpy_config.max_fps = val;
                                if dev_mirroring {
                                    this.scrcpy_dirty_while_mirroring = true;
                                }
                                cx.notify();
                            });
                        })
                    }),
            );

        let last_out = (!self.last_action_output.is_empty()).then(|| {
            v_flex()
                .w_full()
                .gap(map.size_xs)
                .child(section_title("最近输出", map.color_text, map.font_size))
                .child(
                    div()
                        .w_full()
                        .p(map.size_sm)
                        .rounded(map.border_radius_lg)
                        .bg(map.color_bg_container)
                        .border_1()
                        .border_color(map.color_border_secondary)
                        .font_family(theme::mono_font())
                        .text_size(map.font_size_sm)
                        .text_color(map.color_text)
                        .child(self.last_action_output.clone()),
                )
        });

        v_flex()
            .w_full()
            .gap(map.size)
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
        let ant = cx.ant_theme().clone();
        let map = ant.map;
        let alias = ant.alias;
        let serial = dev.serial.clone();
        let is_ready = dev.state == "device";

        let header = h_flex()
            .w_full()
            .items_center()
            .justify_between()
            .gap(map.size_sm)
            .child(
                v_flex()
                    .gap(zpx(2.))
                    .child(
                        div()
                            .font_family(theme::headline_font())
                            .text_size(map.font_size_lg)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(map.color_text)
                            .child("开发者调试开关"),
                    )
                    .child(
                        div()
                            .text_size(map.font_size_sm)
                            .text_color(map.color_text_secondary)
                            .child("通过 ADB 实时读写系统调试属性，变更立即在设备上生效"),
                    ),
            )
            .child(
                AntButton::new("dbg-refresh", "刷新状态")
                    .icon("refresh")
                    .size(ButtonSize::Compact)
                    .disabled(!is_ready)
                    .on_click(cx.listener({
                        let s = serial.clone();
                        move |this, _, _, cx| {
                            this.load_debug_toggles(&s);
                            cx.notify();
                        }
                    })),
            );

        let not_ready_banner = (!is_ready).then(|| {
            h_flex()
                .w_full()
                .p(map.size_sm)
                .rounded(map.border_radius_lg)
                .bg(map.color_warning_bg)
                .border_1()
                .border_color(map.color_warning_border)
                .items_center()
                .gap(map.size_xs)
                .child(ms_icon("error_outline", 18.).text_color(map.color_warning))
                .child(
                    div()
                        .text_size(map.font_size_sm)
                        .text_color(map.color_text)
                        .child("设备未就绪，请先在手机上允许 USB 调试后再修改开关"),
                )
        });

        if self.toggles_loading {
            return v_flex()
                .w_full()
                .gap(map.size)
                .child(header)
                .child(
                    h_flex()
                        .gap(map.size_xs)
                        .items_center()
                        .py(map.size)
                        .text_size(map.font_size_sm)
                        .text_color(map.color_text_secondary)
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
            .rounded(map.border_radius_lg)
            .bg(map.color_bg_container)
            .border_1()
            .border_color(map.color_border_secondary)
            .when(!is_ready, |el| el.opacity(0.6))
            .children(
                rows.into_iter()
                    .enumerate()
                    .map(|(i, (id, title, sub, checked, key))| {
                        let s = serial.clone();
                        h_flex()
                            .w_full()
                            .p(map.size)
                            .when(i > 0, |el| {
                                el.border_t_1().border_color(alias.color_split)
                            })
                            .when(is_ready, |el| {
                                el.hover(move |s| s.bg(map.color_fill_quaternary))
                            })
                            .items_center()
                            .justify_between()
                            .gap(map.size_sm)
                            .child(
                                v_flex()
                                    .gap(zpx(2.))
                                    .child(
                                        div()
                                            .text_size(map.font_size)
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(map.color_text)
                                            .child(title),
                                    )
                                    .child(
                                        div()
                                            .font_family(theme::mono_font())
                                            .text_size(map.font_size_sm)
                                            .text_color(map.color_text_secondary)
                                            .child(sub),
                                    ),
                            )
                            .child(
                                AntSwitch::new(id, checked)
                                    .disabled(!is_ready)
                                    .on_change(cx.listener(move |this, v: &bool, _, _| {
                                        this.set_debug_toggle(
                                            &s,
                                            key,
                                            if *v { "true" } else { "false" },
                                        );
                                    })),
                            )
                    }),
            )
            .child(
                h_flex()
                    .w_full()
                    .p(map.size)
                    .border_t_1()
                    .border_color(alias.color_split)
                    .items_center()
                    .justify_between()
                    .gap(map.size_sm)
                    .child(
                        v_flex()
                            .gap(zpx(2.))
                            .child(
                                div()
                                    .text_size(map.font_size)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(map.color_text)
                                    .child("系统动画缩放"),
                            )
                            .child(
                                div()
                                    .font_family(theme::mono_font())
                                    .text_size(map.font_size_sm)
                                    .text_color(map.color_text_secondary)
                                    .child("window / transition / animator scale"),
                            ),
                    )
                    .child({
                        let weak = cx.weak_entity();
                        let cur_scale = t.animation_scale;
                        let scales = ["0", "0.5", "1", "2", "5"];
                        let cur_label = format!("{}x", cur_scale.trim_end_matches(".0"));
                        let s = serial;
                        AntSelect::new(
                            "dbg-anim-dd",
                            cur_label,
                            scales
                                .into_iter()
                                .map(|scale| {
                                    let active = cur_scale == scale
                                        || cur_scale == format!("{scale}.0");
                                    SelectOption::new(
                                        scale.to_string(),
                                        format!("{scale}x"),
                                        active,
                                    )
                                })
                                .collect(),
                        )
                        .disabled(!is_ready)
                        .on_select(move |scale, _, cx| {
                            let _ = weak.update(cx, |this, _| {
                                this.set_debug_toggle(&s, DebugToggleKey::AnimationScale, &scale);
                            });
                        })
                    }),
            );

        v_flex()
            .w_full()
            .gap(map.size)
            .child(header)
            .children(not_ready_banner)
            .child(card)
            .into_any_element()
    }
}

fn section_title(text: &str, fg: gpui_kit::Hsla, font_size: Pixels) -> AnyElement {
    div()
        .text_size(font_size)
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(fg)
        .child(text.to_string())
        .into_any_element()
}
