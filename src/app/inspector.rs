use super::format::{fmt_kb, format_uptime};
use super::*;
use crate::theme;
use crate::ui::{
    FONT_BODY, FONT_CAPTION, FONT_LABEL, INSPECTOR_WIDTH, RADIUS_DEFAULT,
    SPACE_LG, SPACE_MD, SPACE_SM, SPACE_XS, SUBHEADER_HEIGHT, focus_ring_shadow,
    is_activate_key, keyed_focus, ms_icon, zpx,
};
use gpui_kit::{
    AnyElement, FontWeight, Hsla, InteractiveElement as _, KeyDownEvent, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Window, div, prelude::FluentBuilder as _, px,
    component::{
        ActiveTheme as _, Sizable as _, h_flex, scroll::ScrollableElement as _,
        spinner::Spinner, tooltip::Tooltip, v_flex,
    },
};

impl QuickLinkApp {
    pub(super) fn render_inspector(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ring = cx.theme().ring;
        let wb = theme::workbench(cx.theme().mode.is_dark());

        let width_now = if self.inspector_docked() {
            px(self.inspector_width_now() * crate::ui_zoom::factor())
        } else {
            INSPECTOR_WIDTH.get()
        };

        let serial = self.selected_serial.clone();
        let serial_key = self.selected_serial.clone();
        let (refresh_fh, refresh_focused) =
            keyed_focus("inspector-refresh-focus", !self.details_loading, window, cx);
        let header = h_flex()
            .w_full()
            .h(SUBHEADER_HEIGHT)
            .flex_shrink_0()
            .px(SPACE_LG)
            .items_center()
            .justify_between()
            .child(
                div()
                    .text_size(FONT_BODY)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(wb.on_surface)
                    .child("设备详情"),
            )
            .child(
                div()
                    .id("inspector-refresh")
                    .track_focus(&refresh_fh)
                    .size(zpx(28.))
                    .rounded(RADIUS_DEFAULT)
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(refresh_focused, |el| el.shadow(focus_ring_shadow(ring)))
                    .text_color(wb.on_surface_variant)
                    .hover(move |s| s.bg(wb.surface_high).text_color(wb.on_surface))
                    .tooltip(|window, cx| Tooltip::new("刷新设备详情").build(window, cx))
                    .on_key_down(cx.listener(move |this, ev: &KeyDownEvent, _, cx| {
                        if is_activate_key(ev) && !serial_key.is_empty() {
                            cx.stop_propagation();
                            let s = serial_key.clone();
                            this.load_device_details(&s);
                            cx.notify();
                        }
                    }))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !serial.is_empty() {
                            let s = serial.clone();
                            this.load_device_details(&s);
                            cx.notify();
                        }
                    }))
                    .child(if self.details_loading {
                        Spinner::new()
                            .with_size(zpx(14.))
                            .color(wb.on_surface_variant)
                            .into_any_element()
                    } else {
                        ms_icon("refresh", 16.).into_any_element()
                    }),
            );

        let body: AnyElement = if let Some(d) = self.device_details.clone() {
            let sys_rows = [
                ("ins-model", "smartphone", "型号", format!("{} {}", d.brand, d.model), None),
                ("ins-code", "sell", "代号", format!("{} · {}", d.device_codename, d.hardware_serial), None),
                ("ins-soc", "memory", "芯片", d.soc, None),
                ("ins-android", "android", "系统", format!("{} (API {})", d.android_version, d.sdk_version), None),
                ("ins-patch", "shield", "补丁", d.security_patch, None),
                ("ins-build", "info", "构建", d.build_id, None),
                ("ins-kernel", "terminal", "内核", d.kernel_version, None),
                (
                    "ins-uptime",
                    "schedule",
                    "运行",
                    d.uptime_seconds
                        .map(format_uptime)
                        .unwrap_or_else(|| "-".into()),
                    None,
                ),
                ("ins-selinux", "lock", "SELinux", d.selinux, Some(wb.success)),
                (
                    "ins-abi",
                    "developer_board",
                    "架构",
                    if d.abi_list != d.abi && !d.abi_list.is_empty() {
                        format!("{} ({})", d.abi, d.abi_list)
                    } else {
                        d.abi
                    },
                    None,
                ),
            ];

            let screen_rows = [
                ("ins-res", "aspect_ratio", "分辨率", d.resolution, None),
                ("ins-dpi", "zoom_out_map", "DPI", d.density, None),
                (
                    "ins-fps",
                    "speed",
                    "刷新率",
                    d.refresh_rate
                        .map(|f| format!("{f:.0} Hz"))
                        .unwrap_or_else(|| "-".into()),
                    None,
                ),
                (
                    "ins-bat",
                    "battery_5_bar",
                    "电量",
                    format!(
                        "{} · {}{}",
                        d.battery_level
                            .map(|l| format!("{l}%"))
                            .unwrap_or_else(|| "-".into()),
                        d.battery_charge_type,
                        d.battery_voltage_mv
                            .map(|v| format!(" · {v}mV"))
                            .unwrap_or_default(),
                    ),
                    None,
                ),
                (
                    "ins-temp",
                    "thermostat",
                    "温度",
                    format!(
                        "{} · {}",
                        d.battery_temp_c
                            .map(|t| format!("{t:.1} °C"))
                            .unwrap_or_else(|| "-".into()),
                        d.battery_health
                    ),
                    Some(wb.success),
                ),
            ];

            let ram_used_kb = match (d.ram_total_kb, d.ram_available_kb) {
                (Some(total), Some(avail)) => Some(total.saturating_sub(avail)),
                _ => None,
            };
            let ram_ratio = match (d.ram_total_kb, ram_used_kb) {
                (Some(total), Some(used)) if total > 0 => {
                    (used as f32 / total as f32).clamp(0.0, 1.0)
                }
                _ => 0.0,
            };
            let disk_ratio = match (d.storage_total_kb, d.storage_used_kb) {
                (Some(total), Some(used)) if total > 0 => {
                    (used as f32 / total as f32).clamp(0.0, 1.0)
                }
                _ => 0.0,
            };

            let mem_section = v_flex()
                .w_full()
                .pt(SPACE_MD)
                .pb(SPACE_MD)
                .px(SPACE_LG)
                .border_t_1()
                .border_color(wb.outline_variant)
                .gap(SPACE_SM)
                .child(
                    div()
                        .text_size(FONT_CAPTION)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(wb.primary)
                        .child("内存与存储"),
                )
                .child(meter_bar(
                    "内存",
                    format!("{} / {}", fmt_kb(ram_used_kb), fmt_kb(d.ram_total_kb)),
                    ram_ratio,
                    Some(format!("可用 {}", fmt_kb(d.ram_available_kb))),
                    wb.primary,
                    wb.surface_highest,
                    wb.on_surface,
                    wb.on_surface_variant,
                ))
                .child(meter_bar(
                    "存储",
                    format!("{} / {}", fmt_kb(d.storage_used_kb), fmt_kb(d.storage_total_kb)),
                    disk_ratio,
                    Some(format!("可用 {}", fmt_kb(d.storage_avail_kb))),
                    wb.secondary,
                    wb.surface_highest,
                    wb.on_surface,
                    wb.on_surface_variant,
                ));

            let wifi_rows = [
                ("ins-ip", "public", "Wi-Fi IP", d.wifi_ip.unwrap_or_else(|| "-".into()), None),
                ("ins-ssid", "wifi", "SSID", d.wifi_ssid.unwrap_or_else(|| "-".into()), None),
                (
                    "ins-rssi",
                    "speed",
                    "信号",
                    d.wifi_rssi
                        .map(|r| format!("{r} dBm"))
                        .unwrap_or_else(|| "-".into()),
                    None,
                ),
            ];

            v_flex()
                .w_full()
                .child(self.inspector_section("系统", &sys_rows, false, wb, window, cx))
                .child(self.inspector_section("屏幕与电池", &screen_rows, true, wb, window, cx))
                .child(mem_section)
                .child(self.inspector_section("网络 Wi-Fi", &wifi_rows, true, wb, window, cx))
                .into_any_element()
        } else if self.details_loading {
            h_flex()
                .px(SPACE_LG)
                .py(SPACE_LG)
                .gap(SPACE_SM)
                .items_center()
                .text_size(FONT_CAPTION)
                .text_color(wb.on_surface_variant)
                .child(Spinner::new().with_size(zpx(14.)))
                .child("正在读取设备信息")
                .into_any_element()
        } else {
            div()
                .px(SPACE_LG)
                .py(SPACE_LG)
                .text_size(FONT_CAPTION)
                .text_color(wb.on_surface_variant)
                .child("暂无设备详情")
                .into_any_element()
        };

        v_flex()
            .w(width_now)
            .h_full()
            .flex_shrink_0()
            .bg(wb.surface_low)
            .border_l_1()
            .border_color(wb.outline_variant)
            .overflow_hidden()
            .child(
                v_flex()
                    .w(INSPECTOR_WIDTH)
                    .h_full()
                    .flex_shrink_0()
                    .child(header)
                    .child(
                        div()
                            .id("inspector-scroll")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scrollbar()
                            .child(v_flex().w_full().pb(SPACE_LG).child(body)),
                    ),
            )
            .into_any_element()
    }

    fn inspector_section(
        &self,
        title: &str,
        rows: &[(&'static str, &'static str, &str, String, Option<Hsla>)],
        top_border: bool,
        wb: theme::WorkbenchColors,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ring = cx.theme().ring;
        let row_focus_states: Vec<_> = rows
            .iter()
            .map(|(id, _, _, _, _)| keyed_focus(format!("ins-focus:{id}"), true, window, cx))
            .collect();
        v_flex()
            .w_full()
            .pt(SPACE_MD)
            .pb(SPACE_MD)
            .px(SPACE_MD)
            .gap(SPACE_XS)
            .when(top_border, |el| {
                el.border_t_1().border_color(wb.outline_variant)
            })
            .child(
                div()
                    .px(SPACE_XS)
                    .pb(SPACE_XS)
                    .text_size(FONT_CAPTION)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(wb.primary)
                    .child(title.to_string()),
            )
            .children(rows.iter().enumerate().map(|(i, (id, icon_name, label, value, val_color))| {
                let key = (*id).to_string();
                let key_k = key.clone();
                let val_copy = value.clone();
                let val_copy_k = val_copy.clone();
                let copied = self.is_copied(&key);
                let text_col = val_color.unwrap_or(wb.on_surface);
                let (row_fh, row_focused) = row_focus_states[i].clone();
                h_flex()
                    .id(*id)
                    .track_focus(&row_fh)
                    .w_full()
                    .h(zpx(26.))
                    .px(SPACE_XS)
                    .rounded(RADIUS_DEFAULT)
                    .items_center()
                    .justify_between()
                    .gap(SPACE_SM)
                    .when(row_focused, |el| el.shadow(focus_ring_shadow(ring)))
                    .hover(move |s| s.bg(wb.surface_high))
                    .tooltip({
                        let v = value.clone();
                        let l = (*label).to_string();
                        move |window, cx| Tooltip::new(format!("{l}: {v}")).build(window, cx)
                    })
                    .on_key_down(cx.listener(move |this, ev: &KeyDownEvent, _, cx| {
                        if is_activate_key(ev) {
                            cx.stop_propagation();
                            this.copy_inline(key_k.clone(), val_copy_k.clone(), cx);
                        }
                    }))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.copy_inline(key.clone(), val_copy.clone(), cx);
                    }))
                    .child(
                        h_flex()
                            .flex_shrink_0()
                            .items_center()
                            .gap(SPACE_XS)
                            .child(ms_icon(icon_name, 14.).text_color(wb.on_surface_variant))
                            .child(
                                div()
                                    .text_size(FONT_LABEL)
                                    .text_color(wb.on_surface_variant)
                                    .child(label.to_string()),
                            ),
                    )
                    .child(
                        h_flex()
                            .flex_1()
                            .min_w_0()
                            .justify_end()
                            .items_center()
                            .gap(SPACE_XS)
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .font_family(theme::mono_font())
                                    .text_size(FONT_LABEL)
                                    .text_color(text_col)
                                    .child(value.clone()),
                            )
                            .when(copied, |el| {
                                el.child(ms_icon("check", 13.).text_color(wb.success))
                            }),
                    )
            }))
            .into_any_element()
    }
}

#[allow(clippy::too_many_arguments)]
fn meter_bar(
    label: &str,
    value_text: String,
    ratio: f32,
    tip: Option<String>,
    fill_color: Hsla,
    track_color: Hsla,
    fg: Hsla,
    muted_fg: Hsla,
) -> AnyElement {
    let tip_id = format!("meter-{label}");
    v_flex()
        .id(gpui_kit::SharedString::from(tip_id))
        .w_full()
        .gap(SPACE_XS)
        .when_some(tip, |el, t| {
            el.tooltip(move |window, cx| Tooltip::new(t.clone()).build(window, cx))
        })
        .child(
            h_flex()
                .w_full()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(FONT_LABEL)
                        .text_color(muted_fg)
                        .child(label.to_string()),
                )
                .child(
                    div()
                        .font_family(theme::mono_font())
                        .text_size(FONT_LABEL)
                        .text_color(fg)
                        .child(value_text),
                ),
        )
        .child(
            div()
                .w_full()
                .h(zpx(6.))
                .rounded_full()
                .bg(track_color)
                .overflow_hidden()
                .child(
                    div()
                        .h_full()
                        .w(gpui_kit::relative(ratio))
                        .rounded_full()
                        .bg(fill_color),
                ),
        )
        .into_any_element()
}
