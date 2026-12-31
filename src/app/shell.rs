use super::*;
use crate::theme::{self, ActiveAntTheme as _};
use crate::ui::{
    AntKbd, NARROW_WINDOW, focus_ring_shadow, is_activate_key, keyed_focus, ms_icon,
    ms_icon_filled, render_window_controls, shortcut_label, zpx,
};
use gpui_kit::{
    AnyElement, FontWeight, InteractiveElement as _, KeyDownEvent, MouseButton,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
    WindowControlArea, div, prelude::FluentBuilder as _, px,
    component::{Sizable as _, h_flex, spinner::Spinner, tooltip::Tooltip, v_flex},
};

pub(super) const RAIL_COLLAPSED_W: f32 = 56.0;
pub(super) const RAIL_EXPANDED_W: f32 = 152.0;

impl QuickLinkApp {
    pub(super) fn target_list_width(&self) -> f32 {
        let zoom = crate::ui_zoom::factor();
        let narrow = f32::from(self.viewport_width) < NARROW_WINDOW * zoom;
        if narrow {
            240.0
        } else if self.active_nav == NavTab::Wireless {
            288.0
        } else {
            256.0
        }
    }

    pub(super) fn list_width_now(&self) -> f32 {
        self.target_list_width()
    }

    pub(super) fn inspector_width_now(&self, cx: &App) -> f32 {
        match self.inspector_anim {
            Some(anim) => anim.sample().0,
            None if self.inspector_visible(cx) => {
                cx.ant_theme().components.layout.inspector_width_f32
            }
            None => 0.,
        }
    }

    pub(super) fn rail_width_now(&self) -> f32 {
        match self.rail_anim {
            Some(anim) => anim.sample().0,
            None if theme::rail_expanded() => RAIL_EXPANDED_W,
            None => RAIL_COLLAPSED_W,
        }
    }

    pub(super) fn rail_progress(&self) -> f32 {
        ((self.rail_width_now() - RAIL_COLLAPSED_W) / (RAIL_EXPANDED_W - RAIL_COLLAPSED_W))
            .clamp(0.0, 1.0)
    }

    pub(super) fn tick_panel_anims(&mut self, window: &mut Window) {
        for anim in [
            &mut self.rail_anim,
            &mut self.inspector_anim,
            &mut self.device_seg_anim,
            &mut self.wireless_tab_anim,
        ] {
            if let Some(a) = anim {
                if a.sample().1 {
                    *anim = None;
                } else {
                    window.request_animation_frame();
                }
            }
        }
    }

    pub(super) fn columns(&self, _cx: &App) -> (Pixels, Pixels) {
        let zoom = crate::ui_zoom::factor();
        let rail_w = px(self.rail_width_now() * zoom);
        let list_w = if self.active_nav == NavTab::Scrcpy {
            px(0.)
        } else {
            px(self.list_width_now().max(0.) * zoom)
        };
        (rail_w, list_w)
    }

    pub(super) fn reader_area(&self, cx: &App) -> Pixels {
        let (rail, list) = self.columns(cx);
        let area = f32::from(self.viewport_width) - f32::from(rail) - f32::from(list) - 1.;
        px(area.max(0.))
    }

    pub(super) fn render_shell(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let cur_expanded = theme::rail_expanded();
        if cur_expanded != self.last_rail_expanded {
            let from = if self.last_rail_expanded {
                RAIL_EXPANDED_W
            } else {
                RAIL_COLLAPSED_W
            };
            let to = if cur_expanded {
                RAIL_EXPANDED_W
            } else {
                RAIL_COLLAPSED_W
            };
            self.last_rail_expanded = cur_expanded;
            self.rail_anim = Some(PanelAnim::new(from, to));
        }
        self.tick_panel_anims(window);
        if self.inspector_docked(cx) {
            self.inspector_overlay_open = false;
        }

        let (_rail_w, list_w) = self.columns(cx);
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

        let ant = cx.ant_theme();
        let bg_layout = ant.map.color_bg_layout;
        let bg_container = ant.map.color_bg_container;
        let split = ant.alias.color_split;
        let target_w = px(self.target_list_width() * crate::ui_zoom::factor());

        v_flex()
            .size_full()
            .min_h_0()
            .min_w_0()
            .bg(bg_layout)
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
                                .bg(bg_container)
                                .border_r_1()
                                .border_color(split)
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
                            .bg(bg_layout)
                            .overflow_hidden()
                            .child(main_area),
                    ),
            )
            .into_any_element()
    }

    fn render_topbar(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let ant = cx.ant_theme();
        let map = ant.map;
        let alias = ant.alias;
        let layout = ant.components.layout;
        let ring = map.color_primary;
        let win_controls = render_window_controls(window, cx);

        let rail_expanded = theme::rail_expanded();
        let toggle_tip: SharedString = if rail_expanded {
            format!("收起导航栏  {}", shortcut_label("Ctrl+\\")).into()
        } else {
            format!("展开导航栏  {}", shortcut_label("Ctrl+\\")).into()
        };

        let (collapse_fh, collapse_focused) =
            keyed_focus("band-toggle-rail-focus", true, window, cx);
        let collapse_btn = div()
            .id("band-toggle-rail")
            .track_focus(&collapse_fh)
            .size(zpx(32.))
            .flex_shrink_0()
            .rounded(map.border_radius_lg)
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .when(collapse_focused, |el| el.shadow(focus_ring_shadow(ring)))
            .map(|el| {
                if rail_expanded {
                    el.bg(map.color_primary_bg)
                        .text_color(map.color_primary_text)
                } else {
                    el.text_color(map.color_text_secondary)
                        .hover(move |s| s.bg(alias.color_bg_text_hover).text_color(map.color_text))
                }
            })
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
            .pl(map.size_sm)
            .pr(map.size_xxs)
            .rounded(map.border_radius_lg)
            .bg(map.color_fill_quaternary)
            .border_1()
            .border_color(if self.palette_open {
                map.color_primary
            } else {
                map.color_border
            })
            .when(search_focused, |el| el.shadow(focus_ring_shadow(ring)))
            .flex()
            .items_center()
            .gap(zpx(6.))
            .cursor_pointer()
            .hover(move |s| s.border_color(map.color_primary))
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
                    map.color_primary
                } else {
                    alias.color_icon
                }),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_size(map.font_size_sm)
                    .text_color(map.color_text_tertiary)
                    .child(search_hint),
            )
            .child(AntKbd::new(shortcut_label("Ctrl+K")));

        let (center_controls, right_controls) = match self.active_nav {
            NavTab::Devices => self.render_device_topbar_controls(window, cx),
            NavTab::Wireless => self.render_wireless_topbar_controls(window, cx),
            NavTab::Apk => self.render_apk_topbar_controls(cx),
            NavTab::Scrcpy => self.render_scrcpy_topbar_controls(cx),
        };

        h_flex()
            .w_full()
            .h(layout.header_height)
            .flex_shrink_0()
            .px(map.size_sm)
            .gap(map.size_xs)
            .bg(map.color_bg_container)
            .border_b_1()
            .border_color(alias.color_split)
            .items_center()
            .justify_between()
            .child(
                h_flex()
                    .flex_shrink_0()
                    .items_center()
                    .gap(map.size_xs)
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
                    .gap(map.size_xs)
                    .children(right_controls)
                    .child(
                        h_flex()
                            .flex_shrink_0()
                            .items_center()
                            .pl(map.size_xs)
                            .border_l_1()
                            .border_color(alias.color_split)
                            .child(win_controls),
                    ),
            )
            .into_any_element()
    }

    fn render_rail(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let ant = cx.ant_theme();
        let map = ant.map;
        let alias = ant.alias;
        let ring = map.color_primary;
        let expanded = theme::rail_expanded();
        let rail_w = px(self.rail_width_now() * crate::ui_zoom::factor());
        let t = self.rail_progress();
        let show_label = t > 0.05;
        let label_opacity = ((t - 0.15) / 0.85).clamp(0.0, 1.0);
        let btn_size = zpx(40.);

        let icon_slot = |icon: AnyElement| {
            div()
                .w(btn_size)
                .h_full()
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .child(icon)
        };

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
                .color(map.color_text_secondary)
                .into_any_element()
        } else {
            ms_icon("refresh", 20.).into_any_element()
        };
        let refresh_btn = h_flex()
            .id("rail-refresh")
            .track_focus(&refresh_fh)
            .w_full()
            .h(btn_size)
            .flex_shrink_0()
            .rounded(map.border_radius_lg)
            .items_center()
            .justify_start()
            .overflow_hidden()
            .when(refresh_focused, |el| el.shadow(focus_ring_shadow(ring)))
            .text_color(if refresh_failed.is_some() && !refresh_busy {
                map.color_error
            } else {
                map.color_text_secondary
            })
            .when(!refresh_busy, |el| {
                el.cursor_pointer()
                    .hover(move |s| s.bg(alias.color_bg_text_hover).text_color(map.color_text))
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
            .child(icon_slot(refresh_icon))
            .when(show_label, |el| {
                el.child(
                    div()
                        .pr(map.size_xs)
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .opacity(label_opacity)
                        .text_size(map.font_size)
                        .font_weight(FontWeight::MEDIUM)
                        .child(if refresh_busy { "正在刷新" } else { "刷新" }),
                )
            });

        let tools_dot = self.tools_need_attention();
        let (settings_fh, settings_focused) =
            keyed_focus("rail-settings-focus", true, window, cx);
        let settings_tip = format!("系统设置  {}", shortcut_label("Ctrl+,"));
        let settings_btn = h_flex()
            .id("rail-settings")
            .track_focus(&settings_fh)
            .relative()
            .w_full()
            .h(btn_size)
            .flex_shrink_0()
            .rounded(map.border_radius_lg)
            .items_center()
            .justify_start()
            .overflow_hidden()
            .cursor_pointer()
            .when(settings_focused, |el| el.shadow(focus_ring_shadow(ring)))
            .text_color(map.color_text_secondary)
            .hover(move |s| s.bg(alias.color_bg_text_hover).text_color(map.color_text))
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
            .child(icon_slot(ms_icon("settings", 20.).into_any_element()))
            .when(show_label, |el| {
                el.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .pr(map.size_xs)
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .opacity(label_opacity)
                        .text_size(map.font_size)
                        .font_weight(FontWeight::MEDIUM)
                        .child("系统设置"),
                )
            })
            .when(tools_dot, |el| {
                el.child(
                    div()
                        .absolute()
                        .top(zpx(7.))
                        .right(zpx(7.))
                        .size(zpx(6.))
                        .rounded_full()
                        .bg(map.color_warning),
                )
            });

        let mut nav_els = Vec::with_capacity(nav_items.len());
        for (tab, icon_name, label, tip, id) in nav_items {
            let active = self.active_nav == tab;
            let (nav_fh, nav_focused) =
                keyed_focus(format!("rail-focus:{id}"), true, window, cx);
            let icon = if active {
                ms_icon_filled(icon_name, 20.).into_any_element()
            } else {
                ms_icon(icon_name, 20.).into_any_element()
            };
            nav_els.push(
                h_flex()
                    .id(id)
                    .track_focus(&nav_fh)
                    .w_full()
                    .h(btn_size)
                    .flex_shrink_0()
                    .rounded(map.border_radius_lg)
                    .items_center()
                    .justify_start()
                    .overflow_hidden()
                    .cursor_pointer()
                    .when(nav_focused, |el| el.shadow(focus_ring_shadow(ring)))
                    .map(|el| {
                        if active {
                            el.bg(map.color_primary_bg).text_color(map.color_primary_text)
                        } else {
                            el.text_color(map.color_text_secondary).hover(move |s| {
                                s.bg(alias.color_bg_text_hover).text_color(map.color_text)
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
                    .child(icon_slot(icon))
                    .when(show_label, |el| {
                        el.child(
                            div()
                                .pr(map.size_xs)
                                .whitespace_nowrap()
                                .overflow_hidden()
                                .opacity(label_opacity)
                                .text_size(map.font_size)
                                .font_weight(FontWeight::MEDIUM)
                                .child(label),
                        )
                    }),
            );
        }

        v_flex()
            .w(rail_w)
            .h_full()
            .flex_shrink_0()
            .overflow_hidden()
            .bg(map.color_bg_container)
            .border_r_1()
            .border_color(alias.color_split)
            .px(zpx(8.))
            .justify_between()
            .py(map.size_sm)
            .child(v_flex().w_full().gap(map.size_xs).children(nav_els))
            .child(
                v_flex()
                    .w_full()
                    .gap(map.size_xs)
                    .child(refresh_btn)
                    .child(settings_btn),
            )
            .into_any_element()
    }
}
