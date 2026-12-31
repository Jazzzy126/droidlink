use super::*;
use crate::theme::{self, ActiveAntTheme as _};
use crate::ui::{
    AntEmpty, focus_ring_shadow, is_activate_key, keyed_focus, ms_icon, shortcut_label, zpx,
};
use gpui_kit::{
    Anchor, AnyElement, FontWeight, InteractiveElement as _, KeyDownEvent, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Window, div, prelude::FluentBuilder as _,
    component::{
        Sizable as _,
        button::{Button, ButtonVariants as _},
        h_flex,
        menu::{DropdownMenu as _, PopupMenuItem},
        scroll::ScrollableElement as _,
        tooltip::Tooltip,
        v_flex,
    },
};

impl QuickLinkApp {
    fn filtered_devices(&self) -> Vec<AdbDevice> {
        self.devices
            .iter()
            .filter(|d| match self.device_filter {
                DeviceFilter::All => true,
                DeviceFilter::Usb => !d.is_wireless,
                DeviceFilter::Wireless => d.is_wireless,
            })
            .cloned()
            .collect()
    }

    pub(super) fn render_devices_list(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ant = cx.ant_theme().clone();
        let map = ant.map;
        let alias = ant.alias;
        let layout = ant.components.layout;
        let ring = map.color_primary;
        let filtered = self.filtered_devices();
        let total_count = filtered.len();
        let is_filtered = self.device_filter != DeviceFilter::All;

        let weak = cx.weak_entity();
        let current_filter = self.device_filter;
        let filter_btn = div()
            .relative()
            .child(
                Button::new("devices-filter-btn")
                    .ghost()
                    .small()
                    .tooltip("筛选连接类型")
                    .when(is_filtered, |el| el.text_color(map.color_primary))
                    .child(ms_icon("filter_list", 16.))
                    .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, _| {
                        let options = [
                            (DeviceFilter::All, "全部设备"),
                            (DeviceFilter::Usb, "仅 USB"),
                            (DeviceFilter::Wireless, "仅无线"),
                        ];
                        options.into_iter().fold(menu, |menu, (f, label)| {
                            let weak = weak.clone();
                            menu.item(
                                PopupMenuItem::new(label)
                                    .checked(current_filter == f)
                                    .on_click(move |_, _, cx| {
                                        let _ = weak.update(cx, |this, cx| {
                                            this.device_filter = f;
                                            cx.notify();
                                        });
                                    }),
                            )
                        })
                    }),
            )
            .when(is_filtered, |el| {
                el.child(
                    div()
                        .absolute()
                        .top(zpx(3.))
                        .right(zpx(3.))
                        .size(zpx(5.))
                        .rounded_full()
                        .bg(map.color_primary),
                )
            });

        let (add_fh, add_focused) =
            keyed_focus("devices-quick-pair-focus", true, window, cx);
        let add_pair_tip = format!("添加无线设备  {}", shortcut_label("Ctrl+2"));
        let add_pair_btn = div()
            .id("devices-quick-pair-btn")
            .track_focus(&add_fh)
            .size(zpx(28.))
            .rounded(map.border_radius_sm)
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .when(add_focused, |el| el.shadow(focus_ring_shadow(ring)))
            .text_color(map.color_text_secondary)
            .hover(move |s| s.bg(alias.color_bg_text_hover).text_color(map.color_text))
            .tooltip(move |window, cx| Tooltip::new(add_pair_tip.clone()).build(window, cx))
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| {
                if is_activate_key(ev) {
                    cx.stop_propagation();
                    this.active_nav = NavTab::Wireless;
                    cx.notify();
                }
            }))
            .on_click(cx.listener(|this, _, _, cx| {
                this.active_nav = NavTab::Wireless;
                cx.notify();
            }))
            .child(ms_icon("add", 18.));

        let header = h_flex()
            .w_full()
            .h(layout.subheader_height)
            .flex_shrink_0()
            .px(map.size_sm)
            .border_b_1()
            .border_color(alias.color_split)
            .items_center()
            .justify_between()
            .child(
                h_flex()
                    .items_center()
                    .gap(map.size_xxs)
                    .child(
                        div()
                            .text_size(map.font_size)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(map.color_text)
                            .child("设备"),
                    )
                    .child(
                        div()
                            .px(map.size_xxs)
                            .py(zpx(1.))
                            .rounded(map.border_radius_xs)
                            .bg(map.color_fill_tertiary)
                            .text_size(map.font_size_sm)
                            .text_color(map.color_text_secondary)
                            .child(total_count.to_string()),
                    ),
            )
            .child(
                h_flex()
                    .gap(zpx(2.))
                    .items_center()
                    .child(filter_btn)
                    .child(add_pair_btn),
            );

        let filter_pill = is_filtered.then(|| {
            let label = match self.device_filter {
                DeviceFilter::Usb => "USB 连接",
                DeviceFilter::Wireless => "无线连接",
                DeviceFilter::All => "",
            };
            let (pill_fh, pill_focused) =
                keyed_focus("clear-device-filter-pill-focus", true, window, cx);
            h_flex()
                .w_full()
                .px(map.size_sm)
                .pb(map.size_xs)
                .gap(zpx(6.))
                .child(
                    h_flex()
                        .id("clear-device-filter-pill")
                        .track_focus(&pill_fh)
                        .h(zpx(22.))
                        .pl(map.size_sm)
                        .pr(zpx(7.))
                        .rounded_full()
                        .bg(map.color_primary_bg)
                        .border_1()
                        .border_color(map.color_primary_border)
                        .cursor_pointer()
                        .when(pill_focused, |el| el.shadow(focus_ring_shadow(ring)))
                        .items_center()
                        .gap(zpx(5.))
                        .text_size(map.font_size_sm)
                        .text_color(map.color_primary_text)
                        .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| {
                            if is_activate_key(ev) {
                                cx.stop_propagation();
                                this.device_filter = DeviceFilter::All;
                                cx.notify();
                            }
                        }))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.device_filter = DeviceFilter::All;
                            cx.notify();
                        }))
                        .child(
                            ms_icon(
                                if self.device_filter == DeviceFilter::Wireless {
                                    "wifi"
                                } else {
                                    "usb"
                                },
                                13.,
                            )
                            .text_color(map.color_primary),
                        )
                        .child(label)
                        .child(ms_icon("close", 12.).text_color(map.color_text_secondary)),
                )
        });

        let connected_rows: AnyElement = if filtered.is_empty() {
            AntEmpty::new("smartphone", "暂未检测到设备")
                .description("请连接 USB 或使用无线配对")
                .compact(true)
                .into_any_element()
        } else {
            let mut rows = Vec::with_capacity(filtered.len());
            for (idx, dev) in filtered.into_iter().enumerate() {
                let selected = self.selected_serial == dev.serial;
                let mirroring = self.is_mirroring(&dev.serial);
                let badge_text = if mirroring {
                    "投屏中"
                } else {
                    match dev.state.as_str() {
                        "device" => "已就绪",
                        "unauthorized" => "未授权",
                        "offline" => "离线",
                        other => other,
                    }
                };
                let serial_click = dev.serial.clone();
                let serial_key = dev.serial.clone();
                rows.push(render_device_card(
                    "dev-list-row",
                    idx,
                    &dev,
                    selected,
                    badge_text,
                    true,
                    window,
                    cx,
                    cx.listener(move |this, _, window, cx| {
                        this.select_device(serial_click.clone(), window, cx);
                    }),
                    cx.listener(move |this, ev: &KeyDownEvent, window, cx| {
                        if is_activate_key(ev) {
                            cx.stop_propagation();
                            this.select_device(serial_key.clone(), window, cx);
                        }
                    }),
                ));
            }
            v_flex()
                .w_full()
                .px(map.size_sm)
                .gap(map.size_xs)
                .children(rows)
                .into_any_element()
        };

        let mdns_list = self.mdns_devices.clone();
        let mdns_rows: AnyElement = if mdns_list.is_empty() {
            div()
                .px(map.size_sm)
                .py(map.size_xs)
                .text_size(map.font_size_sm)
                .text_color(map.color_text_tertiary)
                .child("正在监听局域网无线调试服务")
                .into_any_element()
        } else {
            v_flex()
                .w_full()
                .px(map.size_sm)
                .gap(map.size_xxs)
                .children(
                    mdns_list
                        .into_iter()
                        .enumerate()
                        .map(|(idx, m)| {
                            self.render_mdns_card("dev-mdns-row", idx, m, &ant, window, cx)
                        }),
                )
                .into_any_element()
        };

        v_flex()
            .relative()
            .size_full()
            .min_h_0()
            .child(header)
            .children(filter_pill)
            .child(
                div()
                    .id("devices-list-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .child(
                        v_flex()
                            .w_full()
                            .pt(map.size_sm)
                            .pb(map.size_sm)
                            .gap(map.size)
                            .child(
                                v_flex()
                                    .gap(map.size_xs)
                                    .child(section_label("已连接设备", map.color_text_tertiary, map.size_sm, map.font_size_sm))
                                    .child(connected_rows),
                            )
                            .child(
                                v_flex()
                                    .pt(map.size_xs)
                                    .border_t_1()
                                    .border_color(alias.color_split)
                                    .gap(map.size_xs)
                                    .child(section_label(
                                        "局域网发现 (mDNS)",
                                        map.color_text_tertiary,
                                        map.size_sm,
                                        map.font_size_sm,
                                    ))
                                    .child(mdns_rows),
                            ),
                    ),
            )
            .into_any_element()
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn render_device_card(
    id_prefix: &'static str,
    idx: usize,
    dev: &AdbDevice,
    selected: bool,
    badge_text: &str,
    show_codename: bool,
    window: &mut Window,
    cx: &mut Context<QuickLinkApp>,
    on_click: impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut App) + 'static,
    on_key_down: impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let ant = cx.ant_theme();
    let map = ant.map;
    let alias = ant.alias;
    let ring = map.color_primary;
    let title = dev.model.clone().unwrap_or_else(|| dev.serial.clone());
    let has_model = dev.model.is_some();
    let state_color = match dev.state.as_str() {
        "device" => map.color_success,
        "unauthorized" => map.color_warning,
        _ => map.color_error,
    };
    let subtitle = if show_codename {
        format!(
            "{}{}",
            dev.serial,
            dev.device
                .as_deref()
                .map(|d| format!(" · {d}"))
                .unwrap_or_default()
        )
    } else {
        dev.serial.clone()
    };
    let (row_fh, row_focused) = keyed_focus(format!("{id_prefix}-focus:{idx}"), true, window, cx);

    v_flex()
        .id((id_prefix, idx))
        .track_focus(&row_fh)
        .w_full()
        .h(zpx(64.))
        .flex_shrink_0()
        .px(map.size_sm)
        .py(zpx(10.))
        .justify_center()
        .rounded(map.border_radius_lg)
        .border_1()
        .gap(map.size_xxs)
        .cursor_pointer()
        .when(row_focused, |el| el.shadow(focus_ring_shadow(ring)))
        .map(|el| {
            if selected {
                el.bg(alias.control_item_bg_active)
                    .border_color(map.color_primary_border)
            } else {
                el.bg(map.color_bg_container)
                    .border_color(map.color_border_secondary)
                    .hover(move |s| s.bg(alias.control_item_bg_hover))
            }
        })
        .on_key_down(on_key_down)
        .on_click(on_click)
        .child(
            h_flex()
                .w_full()
                .items_center()
                .justify_between()
                .gap(map.size_xs)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .when(!has_model, |el| el.font_family(theme::mono_font()))
                        .text_size(map.font_size)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(map.color_text)
                        .child(title),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .text_size(map.font_size_sm)
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(state_color)
                        .child(badge_text.to_string()),
                ),
        )
        .child(
            h_flex()
                .w_full()
                .items_center()
                .gap(zpx(6.))
                .child(
                    ms_icon(if dev.is_wireless { "wifi" } else { "usb" }, 14.)
                        .text_color(state_color),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .font_family(theme::mono_font())
                        .text_size(map.font_size_sm)
                        .text_color(map.color_text_secondary)
                        .child(subtitle),
                ),
        )
        .into_any_element()
}

fn section_label(
    label: &str,
    color: gpui_kit::Hsla,
    pad_x: Pixels,
    font_size: Pixels,
) -> AnyElement {
    div()
        .px(pad_x)
        .text_size(font_size)
        .font_weight(FontWeight::MEDIUM)
        .text_color(color)
        .child(label.to_string())
        .into_any_element()
}
