use super::*;
use crate::theme;
use crate::ui::{
    BAND_HEIGHT, FONT_CAPTION, FONT_ROW_TITLE, INSPECTOR_WIDTH, LIST_WIDTH, LIST_WIDTH_NARROW,
    LIST_WIDTH_WIRELESS, NARROW_WINDOW, RADIUS_LG, RAIL_BTN,
    RAIL_WIDTH, RAIL_WIDTH_EXPANDED, SPACE_MD, SPACE_SM, SPACE_XS, focus_ring_shadow,
    is_activate_key, kbd_badge, keyed_focus, ms_icon, ms_icon_filled, render_window_controls,
    shortcut_label, zpx,
};
use gpui_kit::{
    AnyElement, FontWeight, InteractiveElement as _, KeyDownEvent, MouseButton,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
    WindowControlArea, div, prelude::FluentBuilder as _, px,
    component::{ActiveTheme as _, Sizable as _, h_flex, spinner::Spinner, tooltip::Tooltip, v_flex},
};

impl QuickLinkApp {
    pub(super) fn target_list_width(&self) -> f32 {
        let zoom = crate::ui_zoom::factor();
        let narrow = f32::from(self.viewport_width) < NARROW_WINDOW * zoom;
        if narrow {
            LIST_WIDTH_NARROW.0
        } else if self.active_nav == NavTab::Wireless {
            LIST_WIDTH_WIRELESS.0
        } else {
            LIST_WIDTH.0
        }
    }

    pub(super) fn list_width_now(&self) -> f32 {
        match self.list_anim {
            Some(anim) => anim.sample().0,
            None if self.list_collapsed => 0.,
            None => self.target_list_width(),
        }
    }

    pub(super) fn inspector_width_now(&self) -> f32 {
        match self.inspector_anim {
            Some(anim) => anim.sample().0,
            None if self.inspector_visible() => INSPECTOR_WIDTH.0,
            None => 0.,
        }
    }

    pub(super) fn tick_panel_anims(&mut self, window: &mut Window) {
        for anim in [&mut self.list_anim, &mut self.inspector_anim] {
            if let Some(a) = anim {
                if a.sample().1 {
                    *anim = None;
                } else {
                    window.request_animation_frame();
                }
            }
        }
    }

    fn active_rail_width() -> Pixels {
        if theme::rail_expanded() {
            RAIL_WIDTH_EXPANDED.get()
        } else {
            RAIL_WIDTH.get()
        }
    }

    pub(super) fn columns(&self) -> (Pixels, Pixels) {
        let zoom = crate::ui_zoom::factor();
        let rail_w = Self::active_rail_width();
        let list_w = if self.active_nav == NavTab::Scrcpy {
            px(0.)
        } else {
            px(self.list_width_now().max(0.) * zoom)
        };
        (rail_w, list_w)
    }

    pub(super) fn reader_area(&self) -> Pixels {
        let (rail, list) = self.columns();
        let area = f32::from(self.viewport_width) - f32::from(rail) - f32::from(list) - 1.;
        px(area.max(0.))
    }

    pub(super) fn render_shell(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.tick_panel_anims(window);
        if self.inspector_docked() {
            self.inspector_overlay_open = false;
        }

        let (_rail_w, list_w) = self.columns();
        let full_page = self.active_nav == NavTab::Scrcpy;
        let show_list = !full_page && list_w > px(0.5);

        let topbar = self.render_topbar(window, cx);
        let rail = self.render_rail(window, cx);

        let list_el: Option<AnyElement> = show_list.then(|| match self.active_nav {
            NavTab::Devices => self.render_devices_list(window, cx).into_any_element(),
            NavTab::Wireless => self.render_wireless_list(window, cx).into_any_element(),
            NavTab::Apk => self.render_apk_device_list(window, cx).into_any_element(),
            NavTab::Scrcpy => div().into_any_element(),
        });

        let main_area: AnyElement = match self.active_nav {
            NavTab::Devices => self.render_device_workbench(window, cx).into_any_element(),
            NavTab::Wireless => self.render_wireless_pane(window, cx).into_any_element(),
            NavTab::Apk => self.render_apk_pane(window, cx).into_any_element(),
            NavTab::Scrcpy => self.render_scrcpy_page(window, cx).into_any_element(),
        };

        let wb = theme::workbench(cx.theme().mode.is_dark());
        let target_w = px(self.target_list_width() * crate::ui_zoom::factor());

        v_flex()
            .size_full()
            .min_h_0()
            .min_w_0()
            .bg(wb.surface)
            .child(topbar)
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .w_full()
                    .child(rail)
                    .when_some(list_el, |el, list_content| {
                        el.child(
                            div()
                                .w(list_w)
                                .flex_shrink_0()
                                .h_full()
                                .min_h_0()
                                .flex()
                                .flex_col()
                                .bg(wb.surface_low)
                                .border_r_1()
                                .border_color(wb.outline_variant)
                                .overflow_hidden()
                                .child(
                                    div()
                                        .w(target_w)
                                        .h_full()
                                        .min_h_0()
                                        .flex()
                                        .flex_col()
                                        .flex_shrink_0()
                                        .child(list_content),
                                ),
                        )
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .min_h_0()
                            .flex()
                            .flex_col()
                            .bg(wb.surface)
                            .overflow_hidden()
                            .child(main_area),
                    ),
            )
            .into_any_element()
    }

    fn render_topbar(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let ring = cx.theme().ring;
        let wb = theme::workbench(cx.theme().mode.is_dark());
        let win_controls = render_window_controls(window, cx.theme());

        let full_page = self.active_nav == NavTab::Scrcpy;
        let toggle_tip: SharedString = if self.list_collapsed {
            format!("展开列表栏  {}", shortcut_label("Ctrl+\\")).into()
        } else {
            format!("收起列表栏  {}", shortcut_label("Ctrl+\\")).into()
        };

        let (collapse_fh, collapse_focused) =
            keyed_focus("band-toggle-rail-focus", !full_page, window, cx);
        let collapse_btn = div()
            .id("band-toggle-rail")
            .track_focus(&collapse_fh)
            .size(zpx(32.))
            .flex_shrink_0()
            .rounded(RADIUS_LG)
            .flex()
            .items_center()
            .justify_center()
            .text_color(wb.on_surface_variant)
            .when(collapse_focused, |el| el.shadow(focus_ring_shadow(ring)))
            .when(full_page, |el| el.opacity(0.45))
            .when(!full_page, |el| {
                el.hover(move |s| s.bg(wb.surface_high).text_color(wb.on_surface))
                    .tooltip(move |window, cx| Tooltip::new(toggle_tip.clone()).build(window, cx))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| {
                        if is_activate_key(ev) {
                            cx.stop_propagation();
                            this.toggle_rail(cx);
                        }
                    }))
                    .on_click(cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.toggle_rail(cx);
                    }))
            })
            .child(ms_icon("dock_to_right", 18.));

        let search_hint = match self.active_nav {
            NavTab::Devices => "搜索设备或命令",
            NavTab::Wireless => "搜索 mDNS 或命令",
            NavTab::Apk => "搜索设备或命令",
            NavTab::Scrcpy => "搜索命令或切换页面",
        };
        let search_w = if f32::from(self.viewport_width) < NARROW_WINDOW * crate::ui_zoom::factor() {
            zpx(196.)
        } else {
            zpx(240.)
        };

        let (search_fh, search_focused) =
            keyed_focus("band-command-search-focus", true, window, cx);
        let search_entry = div()
            .id("band-command-search")
            .track_focus(&search_fh)
            .w(search_w)
            .flex_shrink_0()
            .h(zpx(32.))
            .pl(SPACE_SM)
            .pr(SPACE_XS)
            .rounded(RADIUS_LG)
            .bg(wb.surface_low)
            .border_1()
            .border_color(if self.palette_open {
                wb.primary
            } else {
                wb.outline_variant
            })
            .when(search_focused, |el| el.shadow(focus_ring_shadow(ring)))
            .flex()
            .items_center()
            .gap(zpx(6.))
            .hover(move |s| s.border_color(wb.primary))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                if is_activate_key(ev) {
                    cx.stop_propagation();
                    this.open_command_palette(window, cx);
                }
            }))
            .on_click(cx.listener(|this, _, window, cx| {
                cx.stop_propagation();
                this.open_command_palette(window, cx);
            }))
            .child(
                ms_icon("search", 16.).text_color(if self.palette_open {
                    wb.primary
                } else {
                    wb.on_surface_variant
                }),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_size(FONT_CAPTION)
                    .text_color(wb.on_surface_variant)
                    .child(search_hint),
            )
            .child(kbd_badge(shortcut_label("Ctrl+K"), false, cx.theme()));

        let (center_controls, right_controls) = match self.active_nav {
            NavTab::Devices => self.render_device_topbar_controls(window, cx),
            NavTab::Wireless => self.render_wireless_topbar_controls(window, cx),
            NavTab::Apk => self.render_apk_topbar_controls(cx),
            NavTab::Scrcpy => self.render_scrcpy_topbar_controls(cx),
        };

        h_flex()
            .w_full()
            .h(BAND_HEIGHT)
            .flex_shrink_0()
            .px(SPACE_MD)
            .gap(SPACE_SM)
            .bg(wb.surface_lowest)
            .border_b_1()
            .border_color(wb.outline_variant)
            .items_center()
            .justify_between()
            .child(
                h_flex()
                    .flex_shrink_0()
                    .items_center()
                    .gap(SPACE_SM)
                    .child(collapse_btn)
                    .child(search_entry),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(zpx(12.))
                    .h_full()
                    .window_control_area(WindowControlArea::Drag),
            )
            .child(
                h_flex()
                    .flex_shrink_0()
                    .items_center()
                    .child(center_controls),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(zpx(12.))
                    .h_full()
                    .window_control_area(WindowControlArea::Drag),
            )
            .child(
                h_flex()
                    .flex_shrink_0()
                    .items_center()
                    .gap(SPACE_SM)
                    .children(right_controls)
                    .child(
                        h_flex()
                            .flex_shrink_0()
                            .items_center()
                            .pl(SPACE_SM)
                            .border_l_1()
                            .border_color(wb.outline_variant)
                            .child(win_controls),
                    ),
            )
            .into_any_element()
    }

    fn render_rail(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let ring = cx.theme().ring;
        let wb = theme::workbench(cx.theme().mode.is_dark());
        let expanded = theme::rail_expanded();
        let full = Self::active_rail_width();

        let nav_items = [
            (
                NavTab::Devices,
                "smartphone",
                "设备管理",
                format!("设备管理  {}", shortcut_label("Ctrl+1")),
                "rail-devices",
            ),
            (
                NavTab::Wireless,
                "wifi",
                "无线调试",
                format!("无线调试配对  {}", shortcut_label("Ctrl+2")),
                "rail-wireless",
            ),
            (
                NavTab::Apk,
                "deployed_code",
                "APK 安装",
                format!("APK 快速安装  {}", shortcut_label("Ctrl+3")),
                "rail-apk",
            ),
            (
                NavTab::Scrcpy,
                "tune",
                "投屏参数",
                format!("投屏参数  {}", shortcut_label("Ctrl+4")),
                "rail-scrcpy",
            ),
        ];

        let refresh_busy = self.loading_devices;
        let refresh_failed = self.last_refresh_error.clone();
        let refresh_tip: SharedString = if refresh_busy {
            "正在刷新".into()
        } else if let Some(err) = &refresh_failed {
            format!("刷新失败：{err}").into()
        } else {
            match self.active_nav {
                NavTab::Wireless => format!("刷新扫描  {}", shortcut_label("Ctrl+R")).into(),
                NavTab::Scrcpy => format!("刷新状态  {}", shortcut_label("Ctrl+R")).into(),
                _ => format!("刷新设备  {}", shortcut_label("Ctrl+R")).into(),
            }
        };

        let (refresh_fh, refresh_focused) =
            keyed_focus("rail-refresh-focus", !refresh_busy, window, cx);
        let refresh_icon = if refresh_busy {
            Spinner::new()
                .with_size(zpx(18.))
                .color(wb.on_surface_variant)
                .into_any_element()
        } else {
            ms_icon("refresh", 20.).into_any_element()
        };
        let refresh_btn = div()
            .id("rail-refresh")
            .track_focus(&refresh_fh)
            .flex_shrink_0()
            .rounded(RADIUS_LG)
            .flex()
            .items_center()
            .map(|el| {
                if expanded {
                    el.w_full()
                        .h(zpx(36.))
                        .px(SPACE_SM)
                        .gap(SPACE_SM)
                        .justify_start()
                } else {
                    el.size(RAIL_BTN).justify_center()
                }
            })
            .when(refresh_focused, |el| el.shadow(focus_ring_shadow(ring)))
            .text_color(if refresh_failed.is_some() && !refresh_busy {
                wb.error
            } else {
                wb.on_surface_variant
            })
            .when(!refresh_busy, |el| {
                el.hover(move |s| s.bg(wb.surface_high).text_color(wb.on_surface))
                    .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| {
                        if is_activate_key(ev) {
                            cx.stop_propagation();
                            this.refresh_current_page(cx);
                        }
                    }))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.refresh_current_page(cx);
                    }))
            })
            .when(!expanded, |el| {
                el.tooltip(move |window, cx| Tooltip::new(refresh_tip.clone()).build(window, cx))
            })
            .child(refresh_icon)
            .when(expanded, |el| {
                el.child(
                    div()
                        .text_size(FONT_ROW_TITLE)
                        .font_weight(FontWeight::MEDIUM)
                        .truncate()
                        .child(if refresh_busy { "正在刷新" } else { "刷新" }),
                )
            });

        let tools_dot = self.tools_need_attention();
        let (settings_fh, settings_focused) =
            keyed_focus("rail-settings-focus", true, window, cx);
        let settings_tip = format!("系统设置  {}", shortcut_label("Ctrl+,"));
        let settings_btn = div()
            .id("rail-settings")
            .track_focus(&settings_fh)
            .relative()
            .flex_shrink_0()
            .rounded(RADIUS_LG)
            .flex()
            .items_center()
            .map(|el| {
                if expanded {
                    el.w_full()
                        .h(zpx(36.))
                        .px(SPACE_SM)
                        .gap(SPACE_SM)
                        .justify_start()
                } else {
                    el.size(RAIL_BTN).justify_center()
                }
            })
            .when(settings_focused, |el| el.shadow(focus_ring_shadow(ring)))
            .text_color(wb.on_surface_variant)
            .hover(move |s| s.bg(wb.surface_high).text_color(wb.on_surface))
            .when(!expanded, |el| {
                el.tooltip(move |window, cx| Tooltip::new(settings_tip.clone()).build(window, cx))
            })
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| {
                if is_activate_key(ev) {
                    cx.stop_propagation();
                    let tab = if this.adb_status.as_ref().is_some_and(|s| !s.available) {
                        SettingsTab::Adb
                    } else if this.scrcpy_status.as_ref().is_some_and(|s| !s.available) {
                        SettingsTab::Scrcpy
                    } else {
                        SettingsTab::Appearance
                    };
                    settings_window::open_settings(tab, cx);
                }
            }))
            .on_click(cx.listener(|this, _, _, cx| {
                let tab = if this.adb_status.as_ref().is_some_and(|s| !s.available) {
                    SettingsTab::Adb
                } else if this.scrcpy_status.as_ref().is_some_and(|s| !s.available) {
                    SettingsTab::Scrcpy
                } else {
                    SettingsTab::Appearance
                };
                settings_window::open_settings(tab, cx);
            }))
            .child(ms_icon("settings", 20.))
            .when(expanded, |el| {
                el.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(FONT_ROW_TITLE)
                        .font_weight(FontWeight::MEDIUM)
                        .truncate()
                        .child("系统设置"),
                )
            })
            .when(tools_dot, |el| {
                if expanded {
                    el.child(div().size(zpx(6.)).rounded_full().bg(wb.warning))
                } else {
                    el.child(
                        div()
                            .absolute()
                            .top(zpx(7.))
                            .right(zpx(7.))
                            .size(zpx(6.))
                            .rounded_full()
                            .bg(wb.warning),
                    )
                }
            });

        let mut nav_els = Vec::with_capacity(nav_items.len());
        for (tab, icon_name, label, tip, id) in nav_items {
            let active = self.active_nav == tab;
            let (nav_fh, nav_focused) =
                keyed_focus(format!("rail-focus:{id}"), true, window, cx);
            nav_els.push(
                div()
                    .id(id)
                    .track_focus(&nav_fh)
                    .flex_shrink_0()
                    .rounded(RADIUS_LG)
                    .flex()
                    .items_center()
                    .map(|el| {
                        if expanded {
                            el.w_full()
                                .h(zpx(36.))
                                .px(SPACE_SM)
                                .gap(SPACE_SM)
                                .justify_start()
                        } else {
                            el.size(RAIL_BTN).justify_center()
                        }
                    })
                    .when(nav_focused, |el| el.shadow(focus_ring_shadow(ring)))
                    .map(|el| {
                        if active {
                            el.bg(wb.surface_high).text_color(wb.primary)
                        } else {
                            el.text_color(wb.on_surface_variant).hover(move |s| {
                                s.bg(wb.surface_high).text_color(wb.on_surface)
                            })
                        }
                    })
                    .when(!expanded, |el| {
                        el.tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
                    })
                    .on_key_down(cx.listener(move |this, ev: &KeyDownEvent, _, cx| {
                        if is_activate_key(ev) {
                            cx.stop_propagation();
                            this.active_nav = tab;
                            cx.notify();
                        }
                    }))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.active_nav = tab;
                        cx.notify();
                    }))
                    .child(if active {
                        ms_icon_filled(icon_name, 20.)
                    } else {
                        ms_icon(icon_name, 20.)
                    })
                    .when(expanded, |el| {
                        el.child(
                            div()
                                .text_size(FONT_ROW_TITLE)
                                .font_weight(FontWeight::MEDIUM)
                                .truncate()
                                .child(label),
                        )
                    }),
            );
        }

        v_flex()
            .w(full)
            .h_full()
            .flex_shrink_0()
            .bg(wb.surface_lowest)
            .border_r_1()
            .border_color(wb.outline_variant)
            .when(expanded, |el| el.px(SPACE_SM))
            .when(!expanded, |el| el.items_center())
            .justify_between()
            .py(SPACE_MD)
            .child(
                v_flex()
                    .when(expanded, |el| el.w_full())
                    .when(!expanded, |el| el.items_center())
                    .gap(SPACE_SM)
                    .children(nav_els),
            )
            .child(
                v_flex()
                    .when(expanded, |el| el.w_full())
                    .when(!expanded, |el| el.items_center())
                    .gap(SPACE_SM)
                    .child(refresh_btn)
                    .child(settings_btn),
            )
            .into_any_element()
    }
}
