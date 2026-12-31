use super::*;
use crate::theme;
use crate::ui::{
    FONT_BODY, FONT_CAPTION, FONT_LABEL, ICON_TEXT_GAP, RADIUS_DEFAULT, RADIUS_MD,
    RADIUS_XL, SPACE_LG, SPACE_MD, SPACE_SM, SPACE_XS, SUBHEADER_HEIGHT, focus_ring_shadow,
    is_activate_key, keyed_focus, ms_icon, shortcut_label, zpx,
};
use gpui_kit::{
    Anchor, AnyElement, FontWeight, InteractiveElement as _, KeyDownEvent, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Window, div, prelude::FluentBuilder as _,
    component::{
        ActiveTheme as _, Sizable as _,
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
        let ring = cx.theme().ring;
        let wb = theme::workbench(cx.theme().mode.is_dark());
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
                    .when(is_filtered, |el| el.text_color(wb.primary))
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
                        .bg(wb.primary),
                )
            });

        let (add_fh, add_focused) =
            keyed_focus("devices-quick-pair-focus", true, window, cx);
        let add_pair_tip = format!("添加无线设备  {}", shortcut_label("Ctrl+2"));
        let add_pair_btn = div()
            .id("devices-quick-pair-btn")
            .track_focus(&add_fh)
            .size(zpx(28.))
            .rounded(RADIUS_MD)
            .flex()
            .items_center()
            .justify_center()
            .when(add_focused, |el| el.shadow(focus_ring_shadow(ring)))
            .text_color(wb.on_surface_variant)
            .hover(move |s| s.bg(wb.surface_high).text_color(wb.on_surface))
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
            .h(SUBHEADER_HEIGHT)
            .flex_shrink_0()
            .px(SPACE_MD)
            .items_center()
            .justify_between()
            .child(
                h_flex()
                    .items_center()
                    .gap(SPACE_XS)
                    .child(
                        div()
                            .text_size(FONT_BODY)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(wb.on_surface)
                            .child("设备"),
                    )
                    .child(
                        div()
                            .px(SPACE_XS)
                            .py(zpx(2.))
                            .rounded(RADIUS_DEFAULT)
                            .bg(wb.surface_high)
                            .text_size(FONT_LABEL)
                            .text_color(wb.on_surface_variant)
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
                .px(SPACE_MD)
                .pb(SPACE_SM)
                .gap(zpx(6.))
                .child(
                    h_flex()
                        .id("clear-device-filter-pill")
                        .track_focus(&pill_fh)
                        .h(zpx(22.))
                        .pl(SPACE_SM)
                        .pr(zpx(7.))
                        .rounded_full()
                        .bg(wb.surface_high)
                        .border_1()
                        .border_color(wb.outline_variant)
                        .when(pill_focused, |el| el.shadow(focus_ring_shadow(ring)))
                        .items_center()
                        .gap(zpx(5.))
                        .text_size(FONT_LABEL)
                        .text_color(wb.on_surface)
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
                            .text_color(wb.primary),
                        )
                        .child(label)
                        .child(ms_icon("close", 12.).text_color(wb.on_surface_variant)),
                )
        });

        let connected_rows: AnyElement = if filtered.is_empty() {
            div()
                .px(SPACE_MD)
                .py(zpx(18.))
                .text_size(FONT_CAPTION)
                .text_color(wb.on_surface_variant)
                .child("暂未检测到设备")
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
                .px(SPACE_MD)
                .gap(SPACE_SM)
                .children(rows)
                .into_any_element()
        };

        let mdns_list = self.mdns_devices.clone();
        let mdns_rows: AnyElement = if mdns_list.is_empty() {
            div()
                .px(SPACE_MD)
                .py(SPACE_SM)
                .text_size(FONT_LABEL)
                .text_color(wb.on_surface_variant)
                .child("正在监听局域网无线调试服务")
                .into_any_element()
        } else {
            v_flex()
                .w_full()
                .px(SPACE_MD)
                .gap(SPACE_XS)
                .children(
                    mdns_list
                        .into_iter()
                        .enumerate()
                        .map(|(idx, m)| {
                            self.render_mdns_card("dev-mdns-row", idx, m, wb, window, cx)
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
                            .pb(SPACE_MD)
                            .gap(SPACE_LG)
                            .child(
                                v_flex()
                                    .gap(SPACE_SM)
                                    .child(section_label("已连接设备", wb.on_surface_variant))
                                    .child(connected_rows),
                            )
                            .child(
                                v_flex()
                                    .pt(SPACE_SM)
                                    .border_t_1()
                                    .border_color(wb.outline_variant)
                                    .gap(SPACE_SM)
                                    .child(section_label(
                                        "局域网发现 (mDNS)",
                                        wb.on_surface_variant,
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
    let ring = cx.theme().ring;
    let wb = theme::workbench(cx.theme().mode.is_dark());
    let title = dev.model.clone().unwrap_or_else(|| dev.serial.clone());
    let has_model = dev.model.is_some();
    let state_color = match dev.state.as_str() {
        "device" => wb.success,
        "unauthorized" => wb.warning,
        _ => wb.error,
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
        .p(SPACE_MD)
        .rounded(RADIUS_XL)
        .border_1()
        .gap(SPACE_XS)
        .when(row_focused, |el| el.shadow(focus_ring_shadow(ring)))
        .map(|el| {
            if selected {
                el.bg(wb.surface_high).border_color(wb.outline)
            } else {
                el.bg(wb.surface_low)
                    .border_color(wb.outline_variant)
                    .hover(move |s| s.bg(wb.surface_high))
            }
        })
        .on_key_down(on_key_down)
        .on_click(on_click)
        .child(
            h_flex()
                .w_full()
                .items_center()
                .justify_between()
                .gap(SPACE_SM)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .when(!has_model, |el| el.font_family(theme::mono_font()))
                        .text_size(FONT_BODY)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(wb.on_surface)
                        .child(title),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .text_size(FONT_LABEL)
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(state_color)
                        .child(badge_text.to_string()),
                ),
        )
        .child(
            h_flex()
                .w_full()
                .items_center()
                .gap(ICON_TEXT_GAP)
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
                        .text_size(FONT_LABEL)
                        .text_color(wb.on_surface_variant)
                        .child(subtitle),
                ),
        )
        .into_any_element()
}

fn section_label(label: &str, color: gpui_kit::Hsla) -> AnyElement {
    div()
        .px(SPACE_MD)
        .text_size(FONT_LABEL)
        .font_weight(FontWeight::MEDIUM)
        .text_color(color)
        .child(label.to_string())
        .into_any_element()
}
