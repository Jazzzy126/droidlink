use super::format::fmt_bytes;
use super::*;
use crate::theme::{self, ActiveAntTheme as _};
use crate::ui::{
    AntButton, ButtonSize, ant_input, focus_ring_shadow, is_activate_key, keyed_focus, ms_icon,
    zpx,
};
use gpui_kit::{
    AnyElement, ClipboardItem, ExternalPaths, FontWeight, InteractiveElement as _, KeyDownEvent,
    ParentElement as _, StatefulInteractiveElement as _, Styled as _, Window, div,
    prelude::FluentBuilder as _,
    component::{checkbox::Checkbox, h_flex, progress::Progress, scroll::ScrollableElement as _, v_flex},
};

impl QuickLinkApp {
    pub(super) fn render_apk_topbar_controls(
        &self,
        cx: &Context<Self>,
    ) -> (AnyElement, Option<AnyElement>) {
        let ant = cx.ant_theme();
        let center = h_flex()
            .items_center()
            .gap(ant.map.size_xs)
            .child(ms_icon("deployed_code", 16.).text_color(ant.map.color_primary))
            .child(
                div()
                    .text_size(ant.map.font_size)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(ant.map.color_text)
                    .child("APK 快速安装"),
            )
            .into_any_element();

        (center, None)
    }

    pub(super) fn render_apk_device_list(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ant = cx.ant_theme();
        let map = ant.map;
        let alias = ant.alias;
        let layout = ant.components.layout;
        let devs = self.devices.clone();

        let header = h_flex()
            .w_full()
            .h(layout.subheader_height)
            .flex_shrink_0()
            .px(map.size_sm)
            .border_b_1()
            .border_color(alias.color_split)
            .items_center()
            .gap(map.size_xs)
            .child(
                div()
                    .text_size(map.font_size)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(map.color_text)
                    .child("目标设备"),
            )
            .child(
                div()
                    .px(zpx(6.))
                    .py(zpx(1.))
                    .rounded(map.border_radius_xs)
                    .bg(map.color_fill_tertiary)
                    .text_size(map.font_size_sm)
                    .text_color(map.color_text_secondary)
                    .child(devs.len().to_string()),
            );

        let body: AnyElement = if devs.is_empty() {
            div()
                .px(map.size_sm)
                .py(zpx(24.))
                .text_size(map.font_size_sm)
                .text_color(map.color_text_tertiary)
                .child("暂无在线设备，请先连接 Android 设备")
                .into_any_element()
        } else {
            let mut rows = Vec::with_capacity(devs.len());
            for (idx, d) in devs.into_iter().enumerate() {
                let selected = self.selected_serial == d.serial;
                let badge_text = if selected && self.installing_apk {
                    "安装中"
                } else if selected {
                    "已选中"
                } else if d.state == "device" {
                    "已就绪"
                } else {
                    "未就绪"
                };
                let serial_click = d.serial.clone();
                let serial_key = d.serial.clone();
                rows.push(super::devices::render_device_card(
                    "apk-dev-row",
                    idx,
                    &d,
                    selected,
                    badge_text,
                    false,
                    window,
                    cx,
                    cx.listener(move |this, _, _, cx| {
                        this.selected_serial = serial_click.clone();
                        cx.notify();
                    }),
                    cx.listener(move |this, ev: &KeyDownEvent, _, cx| {
                        if is_activate_key(ev) {
                            cx.stop_propagation();
                            this.selected_serial = serial_key.clone();
                            cx.notify();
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

        v_flex()
            .size_full()
            .min_h_0()
            .child(header)
            .child(
                div()
                    .id("apk-device-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .child(v_flex().w_full().pt(map.size_sm).pb(map.size_sm).child(body)),
            )
            .into_any_element()
    }

    pub(super) fn render_apk_pane(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (drop_fh, drop_focused) = keyed_focus("apk-drop-zone-focus", true, window, cx);
        let ant = cx.ant_theme().clone();
        let map = ant.map;
        let alias = ant.alias;
        let layout = ant.components.layout;
        let ring = map.color_primary;

        let apk_path_val = self.apk_path_input.read(cx).value().trim().to_string();
        let has_apk = !apk_path_val.is_empty();
        let has_device = !self.selected_serial.is_empty();
        let can_install = !self.installing_apk && has_device && has_apk;

        let show_progress_view = self.installing_apk || !self.apk_logs.is_empty();

        let content: AnyElement = if show_progress_view {
            let file_name = std::path::Path::new(&apk_path_val)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(&apk_path_val)
                .to_string();
            let file_size = std::fs::metadata(&apk_path_val)
                .map(|m| fmt_bytes(m.len()))
                .unwrap_or_else(|_| "-".to_string());
            let mut flags_label = Vec::new();
            if self.apk_replace {
                flags_label.push("-r");
            }
            if self.apk_downgrade {
                flags_label.push("-d");
            }

            let summary_card = h_flex()
                .w_full()
                .p(map.size_sm)
                .rounded(map.border_radius_lg)
                .bg(map.color_bg_container)
                .border_1()
                .border_color(map.color_border_secondary)
                .items_center()
                .justify_between()
                .gap(map.size_sm)
                .child(
                    h_flex()
                        .flex_1()
                        .min_w_0()
                        .items_center()
                        .gap(map.size_sm)
                        .child(
                            div()
                                .size(zpx(40.))
                                .flex_shrink_0()
                                .rounded(map.border_radius)
                                .bg(map.color_primary_bg)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(ms_icon("deployed_code", 22.).text_color(map.color_primary)),
                        )
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap(zpx(2.))
                                .child(
                                    div()
                                        .truncate()
                                        .font_family(theme::mono_font())
                                        .text_size(map.font_size)
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(map.color_text)
                                        .child(file_name),
                                )
                                .child(
                                    div()
                                        .truncate()
                                        .font_family(theme::mono_font())
                                        .text_size(map.font_size_sm)
                                        .text_color(map.color_text_secondary)
                                        .child(format!(
                                            "{file_size} · 参数 {} · {apk_path_val}",
                                            if flags_label.is_empty() {
                                                "默认".to_string()
                                            } else {
                                                flags_label.join(" ")
                                            }
                                        )),
                                ),
                        ),
                )
                .child(
                    AntButton::new("apk-change-file", "更换文件")
                        .size(ButtonSize::Compact)
                        .disabled(self.installing_apk)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.apk_logs.clear();
                            this.apk_stage = ApkInstallStage::Idle;
                            this.apk_result = None;
                            this.pick_apk_file();
                            cx.notify();
                        })),
                );

            let (headline, dot_color, fill_color) = match self.apk_stage {
                ApkInstallStage::Idle => ("准备安装", map.color_text_secondary, map.color_primary),
                ApkInstallStage::Validating => ("正在校验安装包", map.color_primary, map.color_primary),
                ApkInstallStage::Pushing => ("正在推送并安装 APK", map.color_primary, map.color_primary),
                ApkInstallStage::Installing => ("正在推送并安装 APK", map.color_primary, map.color_primary),
                ApkInstallStage::Finished(true) => ("APK 安装完成", map.color_success, map.color_success),
                ApkInstallStage::Finished(false) => ("APK 安装失败", map.color_error, map.color_error),
            };
            let status_text = if self.installing_apk {
                self.apk_install_started_at
                    .map(|t| format!("{:.0}s", t.elapsed().as_secs_f32()))
                    .unwrap_or_else(|| "进行中".to_string())
            } else {
                match self.apk_stage {
                    ApkInstallStage::Finished(true) => "完成".to_string(),
                    ApkInstallStage::Finished(false) => "失败".to_string(),
                    _ => "待命".to_string(),
                }
            };

            let step_states = match self.apk_stage {
                ApkInstallStage::Idle => (0u8, 0u8, 0u8),
                ApkInstallStage::Validating => (1, 0, 0),
                ApkInstallStage::Pushing => (2, 1, 0),
                ApkInstallStage::Installing => (2, 2, 1),
                ApkInstallStage::Finished(true) => (2, 2, 2),
                ApkInstallStage::Finished(false) => (2, 2, 3),
            };

            let progress_card = v_flex()
                .w_full()
                .p(map.size)
                .rounded(map.border_radius_lg)
                .bg(map.color_bg_container)
                .border_1()
                .border_color(map.color_border_secondary)
                .gap(map.size)
                .child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .justify_between()
                        .gap(map.size_sm)
                        .child(
                            h_flex()
                                .items_center()
                                .gap(map.size_xs)
                                .child(div().size(zpx(10.)).rounded_full().bg(dot_color))
                                .child(
                                    div()
                                        .font_family(theme::headline_font())
                                        .text_size(map.font_size_lg)
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(map.color_text)
                                        .child(headline),
                                ),
                        )
                        .child(
                            h_flex()
                                .items_center()
                                .gap(map.size_sm)
                                .child(
                                    div()
                                        .font_family(theme::mono_font())
                                        .text_size(map.font_size)
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(dot_color)
                                        .child(status_text),
                                )
                                .when(self.installing_apk, |el| {
                                    el.child(
                                        AntButton::new("apk-cancel-install", "取消安装")
                                            .size(ButtonSize::Compact)
                                            .danger(true)
                                            .bordered(false)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.cancel_apk_install(cx);
                                            })),
                                    )
                                })
                                .when(!self.installing_apk, |el| {
                                    el.child(
                                        AntButton::new("apk-back-config", "返回配置")
                                            .icon("arrow_back")
                                            .size(ButtonSize::Compact)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.apk_logs.clear();
                                                this.apk_stage = ApkInstallStage::Idle;
                                                this.apk_result = None;
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        AntButton::new("apk-retry-install", "重新安装")
                                            .icon("refresh")
                                            .primary()
                                            .size(ButtonSize::Compact)
                                            .disabled(!can_install)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.start_apk_install(cx);
                                            })),
                                    )
                                }),
                        ),
                )
                .child(if self.installing_apk {
                    Progress::new("apk-install-progress")
                        .value(0.0)
                        .loading(true)
                        .into_any_element()
                } else {
                    div()
                        .w_full()
                        .h(zpx(8.))
                        .rounded_full()
                        .bg(map.color_fill_secondary)
                        .overflow_hidden()
                        .child(div().h_full().w_full().rounded_full().bg(fill_color))
                        .into_any_element()
                })
                .child(
                    h_flex()
                        .w_full()
                        .gap(map.size_xs)
                        .child(pipeline_step(
                            "1. 校验安装包",
                            step_states.0,
                            "已完成",
                            "校验中",
                            "等待开始",
                            &ant,
                        ))
                        .child(pipeline_step(
                            "2. 流式推送至设备",
                            step_states.1,
                            "已发送",
                            "推送中",
                            "等待校验完成",
                            &ant,
                        ))
                        .child(pipeline_step(
                            "3. 执行 pm install",
                            step_states.2,
                            "安装成功",
                            "执行中",
                            "等待推送完成",
                            &ant,
                        )),
                );

            let log_copy_text: String = self
                .apk_logs
                .iter()
                .map(|(ts, tag, msg)| format!("{ts} [{tag}] {msg}"))
                .collect::<Vec<_>>()
                .join("\n");
            let log_copied = self.is_copied("apk-log");

            let log_len = self.apk_logs.len();
            let logs_card = v_flex()
                .w_full()
                .p(map.size)
                .rounded(map.border_radius_lg)
                .bg(map.color_bg_container)
                .border_1()
                .border_color(map.color_border_secondary)
                .gap(map.size_xs)
                .child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .justify_between()
                        .child(
                            h_flex()
                                .items_center()
                                .gap(map.size_xs)
                                .child(ms_icon("terminal", 18.).text_color(alias.color_icon))
                                .child(
                                    div()
                                        .text_size(map.font_size)
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(map.color_text)
                                        .child("ADB 实时日志"),
                                ),
                        )
                        .child(
                            AntButton::new(
                                "apk-copy-log",
                                if log_copied { "已复制" } else { "复制日志" },
                            )
                            .icon(if log_copied { "check" } else { "content_copy" })
                            .text()
                            .size(ButtonSize::Small)
                            .disabled(self.apk_logs.is_empty())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(
                                    log_copy_text.clone(),
                                ));
                                this.copy_inline("apk-log", log_copy_text.clone(), cx);
                            })),
                        ),
                )
                .child(
                    div()
                        .id("apk-logs-scroll")
                        .track_scroll(&self.apk_logs_scroll)
                        .w_full()
                        .max_h(zpx(260.))
                        .rounded(map.border_radius)
                        .bg(map.color_bg_layout)
                        .overflow_y_scrollbar()
                        .child(
                            v_flex()
                                .w_full()
                                .p(map.size_sm)
                                .font_family(theme::mono_font())
                                .gap(map.size_xxs)
                                .children(self.apk_logs.iter().enumerate().map(
                                    |(i, (ts, tag, msg))| {
                                        let tag_color = match *tag {
                                            "INFO" => map.color_info,
                                            "ADB" => map.color_primary,
                                            "STREAM" => map.color_success,
                                            _ => map.color_error,
                                        };
                                        let msg_color = if i + 1 == log_len {
                                            map.color_text
                                        } else {
                                            map.color_text_secondary
                                        };
                                        h_flex()
                                            .w_full()
                                            .gap(map.size_xs)
                                            .items_start()
                                            .text_size(map.font_size_sm)
                                            .child(
                                                div()
                                                    .flex_shrink_0()
                                                    .text_color(map.color_text_tertiary)
                                                    .child(format!("[{ts}]")),
                                            )
                                            .child(
                                                div()
                                                    .flex_shrink_0()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(tag_color)
                                                    .child(format!("[{tag}]")),
                                            )
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .text_color(msg_color)
                                                    .child(msg.clone()),
                                            )
                                    },
                                )),
                        ),
                );

            v_flex()
                .w_full()
                .max_w(layout.content_max_w)
                .gap(map.size)
                .child(summary_card)
                .child(progress_card)
                .child(logs_card)
                .into_any_element()
        } else {
            let drop_zone = v_flex()
                .id("apk-drop-zone")
                .track_focus(&drop_fh)
                .w_full()
                .py(map.size_xl)
                .px(map.size)
                .rounded(map.border_radius_lg)
                .bg(map.color_bg_container)
                .border_2()
                .border_dashed()
                .border_color(map.color_border)
                .cursor_pointer()
                .when(drop_focused, |el| el.shadow(focus_ring_shadow(ring)))
                .items_center()
                .gap(map.size_xs)
                .hover(move |s| s.border_color(map.color_primary))
                .drag_over::<ExternalPaths>(move |s, _, _, _| {
                    s.border_color(map.color_primary)
                        .bg(map.color_primary_bg)
                })
                .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, _| {
                    if is_activate_key(ev) {
                        this.pick_apk_file();
                    }
                }))
                .on_click(cx.listener(|this, _, _, _| {
                    this.pick_apk_file();
                }))
                .child(
                    div()
                        .size(zpx(48.))
                        .rounded(map.border_radius)
                        .bg(map.color_primary_bg)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(ms_icon("deployed_code", 28.).text_color(map.color_primary)),
                )
                .child(
                    div()
                        .text_size(map.font_size)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(map.color_text)
                        .child(if has_apk {
                            "点击更换安装包，或继续拖入新 .apk 文件"
                        } else {
                            "将 .apk 文件拖入窗口，或点击此处选择"
                        }),
                )
                .child(
                    div()
                        .text_size(map.font_size_sm)
                        .text_color(map.color_text_secondary)
                        .child("支持覆盖安装 (-r) 与降级安装 (-d)，安装日志实时回显"),
                );

            v_flex()
                .w_full()
                .max_w(layout.content_max_w)
                .gap(map.size)
                .child(drop_zone)
                .child(
                    v_flex()
                        .w_full()
                        .gap(map.size_xxs)
                        .child(
                            div()
                                .text_size(map.font_size_sm)
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(map.color_text_secondary)
                                .child("APK 文件路径"),
                        )
                        .child(
                            h_flex()
                                .gap(map.size_xs)
                                .items_center()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .child(ant_input(&self.apk_path_input, cx)),
                                )
                                .child(
                                    AntButton::new("browse-apk", "浏览…")
                                        .icon("folder_open")
                                        .on_click(cx.listener(|this, _, _, _| {
                                            this.pick_apk_file();
                                        })),
                                ),
                        ),
                )
                .child(
                    h_flex()
                        .w_full()
                        .pt(map.size)
                        .border_t_1()
                        .border_color(alias.color_split)
                        .items_center()
                        .justify_between()
                        .flex_wrap()
                        .gap(map.size)
                        .child(
                            h_flex()
                                .gap(map.size_lg)
                                .items_center()
                                .child(
                                    Checkbox::new("apk-replace")
                                        .checked(self.apk_replace)
                                        .label("覆盖安装 (-r)")
                                        .on_click(cx.listener(|this, checked: &bool, _, cx| {
                                            this.apk_replace = *checked;
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    Checkbox::new("apk-downgrade")
                                        .checked(self.apk_downgrade)
                                        .label("允许降级安装 (-d)")
                                        .on_click(cx.listener(|this, checked: &bool, _, cx| {
                                            this.apk_downgrade = *checked;
                                            cx.notify();
                                        })),
                                ),
                        )
                        .child(
                            h_flex()
                                .items_center()
                                .gap(map.size_sm)
                                .when(!can_install, |el| {
                                    let hint = if !has_device {
                                        "请先在左侧选择在线设备"
                                    } else {
                                        "请先选择或拖入 .apk 文件"
                                    };
                                    el.child(
                                        div()
                                            .text_size(map.font_size_sm)
                                            .text_color(map.color_text_secondary)
                                            .child(hint),
                                    )
                                })
                                .child(
                                    AntButton::new("start-install-apk", "开始安装 APK")
                                        .icon("upload")
                                        .primary()
                                        .disabled(!can_install)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.start_apk_install(cx);
                                        })),
                                ),
                        ),
                )
                .into_any_element()
        };

        div()
            .id("apk-pane-scroll")
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scrollbar()
            .child(div().w_full().px(map.size_lg).py(map.size).child(content))
            .into_any_element()
    }
}

fn pipeline_step(
    title: &str,
    state: u8,
    done_text: &str,
    active_text: &str,
    wait_text: &str,
    ant: &theme::AntTheme,
) -> AnyElement {
    let map = ant.map;
    let (bg, border, icon, icon_col, sub_text, sub_col) = match state {
        2 => (
            map.color_success_bg,
            map.color_success_border,
            "check_circle",
            map.color_success,
            done_text,
            map.color_success_text,
        ),
        1 => (
            map.color_primary_bg,
            map.color_primary_border,
            "sync",
            map.color_primary,
            active_text,
            map.color_primary_text,
        ),
        3 => (
            map.color_error_bg,
            map.color_error_border,
            "error",
            map.color_error,
            "安装失败",
            map.color_error_text,
        ),
        _ => (
            map.color_bg_layout,
            map.color_border_secondary,
            "schedule",
            map.color_text_tertiary,
            wait_text,
            map.color_text_tertiary,
        ),
    };

    h_flex()
        .flex_1()
        .min_w_0()
        .p(map.size_sm)
        .rounded(map.border_radius_lg)
        .bg(bg)
        .border_1()
        .border_color(border)
        .items_center()
        .gap(map.size_xs)
        .child(ms_icon(icon, 18.).text_color(icon_col))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap(zpx(2.))
                .child(
                    div()
                        .truncate()
                        .text_size(map.font_size)
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(map.color_text)
                        .child(title.to_string()),
                )
                .child(
                    div()
                        .truncate()
                        .font_family(theme::mono_font())
                        .text_size(map.font_size_sm)
                        .text_color(sub_col)
                        .child(sub_text.to_string()),
                ),
        )
        .into_any_element()
}
