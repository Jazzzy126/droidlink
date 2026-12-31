use super::format::{fmt_kb, format_uptime};
use super::*;
use crate::theme::{self, ActiveAntTheme as _};
use crate::ui::{
    AntEmpty, focus_ring_shadow, is_activate_key, keyed_focus, ms_icon, zpx,
};
use gpui_kit::{
    AnyElement, FontWeight, Hsla, InteractiveElement as _, KeyDownEvent, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Window, div, prelude::FluentBuilder as _, px,
    component::{
        Sizable as _, h_flex, scroll::ScrollableElement as _,
        spinner::Spinner, tooltip::Tooltip, v_flex,
    },
};

impl QuickLinkApp {
    pub(super) fn render_inspector(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ant = cx.ant_theme().clone();
        let map = ant.map;
        let alias = ant.alias;
        let layout = ant.components.layout;
        let ring = map.color_primary;

        let width_now = if self.inspector_docked(cx) {
            px(self.inspector_width_now(cx) * crate::ui_zoom::factor())
        } else {
            layout.inspector_width
        };

        let serial = self.selected_serial.clone();
        let serial_key = self.selected_serial.clone();
        let (refresh_fh, refresh_focused) =
            keyed_focus("inspector-refresh-focus", !self.details_loading, window, cx);
        let header = h_flex()
            .w_full()
            .h(layout.subheader_height)
            .flex_shrink_0()
            .px(map.size)
            .border_b_1()
            .border_color(alias.color_split)
            .items_center()
            .justify_between()
            .child(
                div()
                    .text_size(map.font_size)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(map.color_text)
                    .child("设备详情"),
            )
            .child(
                div()
                    .id("inspector-refresh")
                    .track_focus(&refresh_fh)
                    .size(zpx(28.))
                    .rounded(map.border_radius_xs)
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .when(refresh_focused, |el| el.shadow(focus_ring_shadow(ring)))
                    .text_color(map.color_text_secondary)
                    .hover(move |s| s.bg(alias.color_bg_text_hover).text_color(map.color_text))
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
                            .color(map.color_text_secondary)
                            .into_any_element()
                    } else {
                        ms_icon("refresh", 16.).into_any_element()
                    }),
            );

        let body: AnyElement = if let Some(d) = self.device_details.clone() {
            let mut sys_rows: Vec<(&'static str, &'static str, &str, String, Option<Hsla>)> = vec![
                ("ins-model", "smartphone", "型号", format!("{} {}", d.brand, d.model), None),
                ("ins-code", "sell", "代号", format!("{} · {}", d.device_codename, d.hardware_serial), None),
            ];
            if let Some(os) = d.os_version {
                sys_rows.push(("ins-os", "layers", "OS 版本", os, Some(map.color_primary_text)));
            }
            sys_rows.extend([
                ("ins-android", "android", "Android", format!("{} (API {})", d.android_version, d.sdk_version), None),
                ("ins-patch", "shield", "补丁", d.security_patch, None),
                (
                    "ins-build",
                    "info",
                    "构建",
                    if d.build_type != "-" && !d.build_type.is_empty() {
                        format!("{} ({})", d.build_id, d.build_type)
                    } else {
                        d.build_id
                    },
                    None,
                ),
                ("ins-fp", "description", "指纹", d.fingerprint, None),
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
                ("ins-locale", "public", "语言/时区", d.locale_timezone, None),
            ]);

            let hw_rows = [
                (
                    "ins-soc",
                    "memory",
                    "芯片",
                    match d.cpu_cores {
                        Some(cores) => format!("{} ({cores} 核)", d.soc),
                        None => d.soc,
                    },
                    None,
                ),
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
                (
                    "ins-gles",
                    "tune",
                    "OpenGL ES",
                    d.opengles_version.unwrap_or_else(|| "-".into()),
                    None,
                ),
                (
                    "ins-baseband",
                    "speed",
                    "基带",
                    d.baseband.unwrap_or_else(|| "-".into()),
                    None,
                ),
            ];

            let selinux_color = match d.selinux.as_str() {
                "Enforcing" => Some(map.color_success),
                "Permissive" => Some(map.color_warning),
                _ => None,
            };
            let bl_color = if d.bootloader_state.contains("已解锁") {
                Some(map.color_warning)
            } else if d.bootloader_state.contains("已锁定") {
                Some(map.color_success)
            } else {
                None
            };
            let root_text = if d.rooted { "已 Root (检测到 su)".into() } else { "未 Root".into() };
            let root_color = if d.rooted { Some(map.color_warning) } else { None };
            let sec_rows = [
                ("ins-selinux", "lock", "SELinux", d.selinux, selinux_color),
                ("ins-bl", "shield", "Bootloader", d.bootloader_state, bl_color),
                ("ins-slot", "layers", "分区", d.ab_slot, None),
                ("ins-treble", "developer_board", "Treble", d.treble_vndk, None),
                ("ins-root", "terminal", "Root", root_text, root_color),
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
                    Some(map.color_success),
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
                .pt(map.size_sm)
                .pb(map.size_sm)
                .px(map.size)
                .border_t_1()
                .border_color(alias.color_split)
                .gap(map.size_xs)
                .child(
                    div()
                        .text_size(map.font_size_sm)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(map.color_text_secondary)
                        .child("内存与存储"),
                )
                .child(meter_bar(
                    "内存",
                    format!("{} / {}", fmt_kb(ram_used_kb), fmt_kb(d.ram_total_kb)),
                    ram_ratio,
                    Some(format!("可用 {}", fmt_kb(d.ram_available_kb))),
                    map.color_primary,
                    map.color_fill_secondary,
                    map.color_text,
                    map.color_text_secondary,
                    map.font_size_sm,
                ))
                .child(meter_bar(
                    "存储",
                    format!("{} / {}", fmt_kb(d.storage_used_kb), fmt_kb(d.storage_total_kb)),
                    disk_ratio,
                    Some(format!("可用 {}", fmt_kb(d.storage_avail_kb))),
                    map.color_warning,
                    map.color_fill_secondary,
                    map.color_text,
                    map.color_text_secondary,
                    map.font_size_sm,
                ));

            let signal_text = match (d.wifi_rssi, d.wifi_link_speed_mbps) {
                (Some(r), Some(spd)) => format!("{r} dBm · {spd} Mbps"),
                (Some(r), None) => format!("{r} dBm"),
                (None, Some(spd)) => format!("{spd} Mbps"),
                (None, None) => "-".into(),
            };
            let wifi_rows = [
                ("ins-ip", "public", "Wi-Fi IP", d.wifi_ip.unwrap_or_else(|| "-".into()), None),
                ("ins-ssid", "wifi", "SSID", d.wifi_ssid.unwrap_or_else(|| "-".into()), None),
                ("ins-rssi", "speed", "信号/速率", signal_text, None),
                ("ins-op", "smartphone", "运营商", d.operator.unwrap_or_else(|| "-".into()), None),
            ];

            v_flex()
                .w_full()
                .child(self.inspector_section("系统与 ROM", &sys_rows, false, &ant, window, cx))
                .child(self.inspector_section("硬件与芯片", &hw_rows, true, &ant, window, cx))
                .child(self.inspector_section("安全与分区", &sec_rows, true, &ant, window, cx))
                .child(self.inspector_section("屏幕与电池", &screen_rows, true, &ant, window, cx))
                .child(mem_section)
                .child(self.inspector_section("网络与连接", &wifi_rows, true, &ant, window, cx))
                .into_any_element()
        } else if self.details_loading {
            h_flex()
                .px(map.size)
                .py(map.size)
                .gap(map.size_xs)
                .items_center()
                .text_size(map.font_size_sm)
                .text_color(map.color_text_secondary)
                .child(Spinner::new().with_size(zpx(14.)))
                .child("正在读取设备信息")
                .into_any_element()
        } else {
            AntEmpty::new("info", "暂无设备详情")
                .description("选择在线设备后自动读取")
                .compact(true)
                .into_any_element()
        };

        v_flex()
            .w(width_now)
            .h_full()
            .flex_shrink_0()
            .bg(map.color_bg_container)
            .border_l_1()
            .border_color(alias.color_split)
            .overflow_hidden()
            .child(
                v_flex()
                    .w(layout.inspector_width)
                    .h_full()
                    .flex_shrink_0()
                    .child(header)
                    .child(
                        div()
                            .id("inspector-scroll")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scrollbar()
                            .child(v_flex().w_full().pt(map.size_sm).pb(map.size).child(body)),
                    ),
            )
            .into_any_element()
    }

    fn inspector_section(
        &self,
        title: &str,
        rows: &[(&'static str, &'static str, &str, String, Option<Hsla>)],
        top_border: bool,
        ant: &theme::AntTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let map = ant.map;
        let alias = ant.alias;
        let ring = map.color_primary;
        let row_focus_states: Vec<_> = rows
            .iter()
            .map(|(id, _, _, _, _)| keyed_focus(format!("ins-focus:{id}"), true, window, cx))
            .collect();
        v_flex()
            .w_full()
            .pt(map.size_sm)
            .pb(map.size_sm)
            .px(map.size_sm)
            .gap(map.size_xxs)
            .when(top_border, |el| el.border_t_1().border_color(alias.color_split))
            .child(
                div()
                    .px(map.size_xxs)
                    .pb(map.size_xxs)
                    .text_size(map.font_size_sm)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(map.color_text_secondary)
                    .child(title.to_string()),
            )
            .children(rows.iter().enumerate().map(|(i, (id, icon_name, label, value, val_color))| {
                let key = (*id).to_string();
                let key_k = key.clone();
                let val_copy = value.clone();
                let val_copy_k = val_copy.clone();
                let copied = self.is_copied(&key);
                let text_col = val_color.unwrap_or(map.color_text);
                let (row_fh, row_focused) = row_focus_states[i].clone();
                h_flex()
                    .id(*id)
                    .track_focus(&row_fh)
                    .w_full()
                    .h(zpx(26.))
                    .px(map.size_xxs)
                    .rounded(map.border_radius_xs)
                    .items_center()
                    .justify_between()
                    .gap(map.size_xs)
                    .when(row_focused, |el| el.shadow(focus_ring_shadow(ring)))
                    .hover(move |s| s.bg(alias.color_bg_text_hover))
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
                            .gap(map.size_xxs)
                            .child(ms_icon(icon_name, 14.).text_color(alias.color_icon))
                            .child(
                                div()
                                    .text_size(map.font_size_sm)
                                    .text_color(map.color_text_secondary)
                                    .child(label.to_string()),
                            ),
                    )
                    .child(
                        h_flex()
                            .flex_1()
                            .min_w_0()
                            .justify_end()
                            .items_center()
                            .gap(map.size_xxs)
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .font_family(theme::mono_font())
                                    .text_size(map.font_size_sm)
                                    .text_color(text_col)
                                    .child(value.clone()),
                            )
                            .when(copied, |el| {
                                el.child(ms_icon("check", 13.).text_color(map.color_success))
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
    font_size: Pixels,
) -> AnyElement {
    let tip_id = format!("meter-{label}");
    v_flex()
        .id(gpui_kit::SharedString::from(tip_id))
        .w_full()
        .gap(zpx(4.))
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
                        .text_size(font_size)
                        .text_color(muted_fg)
                        .child(label.to_string()),
                )
                .child(
                    div()
                        .font_family(theme::mono_font())
                        .text_size(font_size)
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
