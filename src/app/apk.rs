use super::format::fmt_bytes;
use super::*;
use crate::theme;
use crate::ui::{
    CONTENT_MAX_W, FONT_BODY, FONT_CAPTION, FONT_HEADING, FONT_LABEL, FONT_ROW_TITLE,
    RADIUS_DEFAULT, RADIUS_MD, RADIUS_XL, SPACE_LG, SPACE_MD, SPACE_SM, SPACE_XL, SPACE_XS,
    SPACE_XXL, SUBHEADER_HEIGHT, WakeBtnStyle, focus_ring_shadow, is_activate_key, keyed_focus,
    ms_icon, wake_btn, wake_btn_xs, wake_input, zpx,
};
use gpui_kit::{
    AnyElement, ClipboardItem, ExternalPaths, FontWeight, InteractiveElement as _, KeyDownEvent,
    ParentElement as _, StatefulInteractiveElement as _, Styled as _, Window, div,
    prelude::FluentBuilder as _,
    component::{
        ActiveTheme as _, checkbox::Checkbox, h_flex, progress::Progress,
        scroll::ScrollableElement as _, v_flex,
    },
};

impl QuickLinkApp {
    pub(super) fn render_apk_topbar_controls(
        &self,
        cx: &Context<Self>,
    ) -> (AnyElement, Option<AnyElement>) {
        let wb = theme::workbench(cx.theme().mode.is_dark());
        let target_label = self
            .current_device()
            .map(|d| format!("{} ({})", d.model.as_deref().unwrap_or(&d.serial), d.serial))
            .unwrap_or_else(|| "未选择设备".to_string());

        let center = div()
            .text_size(FONT_BODY)
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(wb.on_surface)
            .child("APK 快速安装")
            .into_any_element();

        let right = div()
            .max_w(zpx(280.))
            .truncate()
            .font_family(theme::mono_font())
            .text_size(FONT_CAPTION)
            .text_color(wb.on_surface_variant)
            .child(target_label)
            .into_any_element();

        (center, Some(right))
    }

    pub(super) fn render_apk_device_list(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let wb = theme::workbench(cx.theme().mode.is_dark());
        let devs = self.devices.clone();

        let header = h_flex()
            .w_full()
            .h(SUBHEADER_HEIGHT)
            .flex_shrink_0()
            .px(SPACE_MD)
            .items_center()
            .gap(SPACE_SM)
            .child(
                div()
                    .text_size(FONT_BODY)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(wb.on_surface)
                    .child("目标设备"),
            )
            .child(
                div()
                    .px(zpx(6.))
                    .py(zpx(1.))
                    .rounded(RADIUS_DEFAULT)
                    .bg(wb.surface_high)
                    .text_size(FONT_LABEL)
                    .text_color(wb.on_surface_variant)
                    .child(devs.len().to_string()),
            );

        let body: AnyElement = if devs.is_empty() {
            div()
                .px(SPACE_MD)
                .py(zpx(24.))
                .text_size(FONT_CAPTION)
                .text_color(wb.on_surface_variant)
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
                .px(SPACE_MD)
                .gap(SPACE_SM)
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
                    .child(v_flex().w_full().pb(SPACE_MD).child(body)),
            )
            .into_any_element()
    }

    pub(super) fn render_apk_pane(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (ring, drop_fh, drop_focused) = {
            let (fh, f) = keyed_focus("apk-drop-zone-focus", true, window, cx);
            (cx.theme().ring, fh, f)
        };
        let theme = cx.theme();
        let wb = theme::workbench(theme.mode.is_dark());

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
                .p(SPACE_MD)
                .rounded(RADIUS_XL)
                .bg(wb.surface_low)
                .border_1()
                .border_color(wb.outline_variant)
                .items_center()
                .justify_between()
                .gap(SPACE_MD)
                .child(
                    h_flex()
                        .flex_1()
                        .min_w_0()
                        .items_center()
                        .gap(SPACE_MD)
                        .child(
                            div()
                                .size(zpx(40.))
                                .flex_shrink_0()
                                .rounded(RADIUS_MD)
                                .bg(wb.surface_high)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(ms_icon("deployed_code", 22.).text_color(wb.primary)),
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
                                        .text_size(FONT_BODY)
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(wb.on_surface)
                                        .child(file_name),
                                )
                                .child(
                                    div()
                                        .truncate()
                                        .font_family(theme::mono_font())
                                        .text_size(FONT_CAPTION)
                                        .text_color(wb.on_surface_variant)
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
                .child(wake_btn_xs(
                    "apk-change-file",
                    None,
                    "更换文件",
                    WakeBtnStyle::Subtle,
                    28.,
                    true,
                    self.installing_apk,
                    cx.listener(|this, _, _, cx| {
                        this.apk_logs.clear();
                        this.apk_stage = ApkInstallStage::Idle;
                        this.apk_result = None;
                        this.pick_apk_file();
                        cx.notify();
                    }),
                    theme,
                ));

            let (headline, dot_color, fill_color) = match self.apk_stage {
                ApkInstallStage::Idle => ("准备安装", wb.on_surface_variant, wb.primary),
                ApkInstallStage::Validating => ("正在校验安装包", wb.primary, wb.primary),
                ApkInstallStage::Pushing => ("正在推送并安装 APK", wb.primary, wb.primary),
                ApkInstallStage::Installing => ("正在推送并安装 APK", wb.primary, wb.primary),
                ApkInstallStage::Finished(true) => ("APK 安装完成", wb.success, wb.success),
                ApkInstallStage::Finished(false) => ("APK 安装失败", wb.error, wb.error),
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
                .p(SPACE_LG)
                .rounded(RADIUS_XL)
                .bg(wb.surface_container)
                .border_1()
                .border_color(wb.outline_variant)
                .gap(SPACE_LG)
                .child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .justify_between()
                        .gap(SPACE_MD)
                        .child(
                            h_flex()
                                .items_center()
                                .gap(SPACE_SM)
                                .child(div().size(zpx(10.)).rounded_full().bg(dot_color))
                                .child(
                                    div()
                                        .font_family(theme::headline_font())
                                        .text_size(FONT_HEADING)
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(wb.on_surface)
                                        .child(headline),
                                ),
                        )
                        .child(
                            h_flex()
                                .items_center()
                                .gap(SPACE_MD)
                                .child(
                                    div()
                                        .font_family(theme::mono_font())
                                        .text_size(FONT_BODY)
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(dot_color)
                                        .child(status_text),
                                )
                                .when(self.installing_apk, |el| {
                                    el.child(wake_btn_xs(
                                        "apk-cancel-install",
                                        None,
                                        "取消安装",
                                        WakeBtnStyle::Danger,
                                        28.,
                                        false,
                                        false,
                                        cx.listener(|this, _, _, cx| {
                                            this.cancel_apk_install(cx);
                                        }),
                                        theme,
                                    ))
                                })
                                .when(!self.installing_apk, |el| {
                                    el.child(wake_btn_xs(
                                        "apk-back-config",
                                        Some("arrow_back"),
                                        "返回配置",
                                        WakeBtnStyle::Subtle,
                                        28.,
                                        true,
                                        false,
                                        cx.listener(|this, _, _, cx| {
                                            this.apk_logs.clear();
                                            this.apk_stage = ApkInstallStage::Idle;
                                            this.apk_result = None;
                                            cx.notify();
                                        }),
                                        theme,
                                    ))
                                    .child(wake_btn_xs(
                                        "apk-retry-install",
                                        Some("refresh"),
                                        "重新安装",
                                        WakeBtnStyle::Primary,
                                        28.,
                                        false,
                                        !can_install,
                                        cx.listener(|this, _, _, cx| {
                                            this.start_apk_install(cx);
                                        }),
                                        theme,
                                    ))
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
                        .bg(wb.surface_highest)
                        .overflow_hidden()
                        .child(div().h_full().w_full().rounded_full().bg(fill_color))
                        .into_any_element()
                })
                .child(
                    h_flex()
                        .w_full()
                        .gap(SPACE_SM)
                        .child(pipeline_step(
                            "1. 校验安装包",
                            step_states.0,
                            "已完成",
                            "校验中",
                            "等待开始",
                            wb,
                        ))
                        .child(pipeline_step(
                            "2. 流式推送至设备",
                            step_states.1,
                            "已发送",
                            "推送中",
                            "等待校验完成",
                            wb,
                        ))
                        .child(pipeline_step(
                            "3. 执行 pm install",
                            step_states.2,
                            "安装成功",
                            "执行中",
                            "等待推送完成",
                            wb,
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
                .p(SPACE_LG)
                .rounded(RADIUS_XL)
                .bg(wb.surface_container)
                .border_1()
                .border_color(wb.outline_variant)
                .gap(SPACE_SM)
                .child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .justify_between()
                        .child(
                            h_flex()
                                .items_center()
                                .gap(SPACE_SM)
                                .child(ms_icon("terminal", 18.).text_color(wb.on_surface_variant))
                                .child(
                                    div()
                                        .text_size(FONT_BODY)
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(wb.on_surface)
                                        .child("ADB 实时日志"),
                                ),
                        )
                        .child(wake_btn_xs(
                            "apk-copy-log",
                            Some(if log_copied { "check" } else { "content_copy" }),
                            if log_copied { "已复制" } else { "复制日志" },
                            WakeBtnStyle::Ghost,
                            24.,
                            false,
                            self.apk_logs.is_empty(),
                            cx.listener(move |this, _, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(
                                    log_copy_text.clone(),
                                ));
                                this.copy_inline("apk-log", log_copy_text.clone(), cx);
                            }),
                            theme,
                        )),
                )
                .child(
                    div()
                        .id("apk-logs-scroll")
                        .track_scroll(&self.apk_logs_scroll)
                        .w_full()
                        .max_h(zpx(260.))
                        .rounded(RADIUS_XL)
                        .bg(wb.surface_lowest)
                        .border_1()
                        .border_color(wb.outline_variant)
                        .overflow_y_scrollbar()
                        .child(
                            v_flex()
                                .w_full()
                                .p(SPACE_MD)
                                .font_family(theme::mono_font())
                                .gap(SPACE_XS)
                                .children(self.apk_logs.iter().enumerate().map(|(i, (ts, tag, msg))| {
                            let tag_color = match *tag {
                                "INFO" => wb.info,
                                "ADB" => wb.primary,
                                "STREAM" => wb.success,
                                _ => wb.error,
                            };
                            let msg_color = if i + 1 == log_len {
                                wb.on_surface
                            } else {
                                wb.on_surface_variant
                            };
                            h_flex()
                                .w_full()
                                .gap(SPACE_SM)
                                .items_start()
                                .text_size(FONT_CAPTION)
                                .child(
                                    div()
                                        .flex_shrink_0()
                                        .text_color(wb.outline)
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
                        })),
                        ),
                );

            v_flex()
                .w_full()
                .max_w(CONTENT_MAX_W)
                .gap(SPACE_LG)
                .child(summary_card)
                .child(progress_card)
                .child(logs_card)
                .into_any_element()
        } else {
            let drop_zone = v_flex()
                .id("apk-drop-zone")
                .track_focus(&drop_fh)
                .w_full()
                .py(SPACE_XXL)
                .px(SPACE_LG)
                .rounded(RADIUS_XL)
                .bg(wb.surface_low)
                .border_2()
                .border_color(wb.outline_variant)
                .when(drop_focused, |el| el.shadow(focus_ring_shadow(ring)))
                .items_center()
                .gap(SPACE_SM)
                .hover(move |s| s.border_color(wb.primary))
                .drag_over::<ExternalPaths>(move |s, _, _, _| {
                    s.border_color(wb.primary).bg(wb.surface_high)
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
                        .rounded(RADIUS_MD)
                        .bg(wb.surface_high)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(ms_icon("deployed_code", 28.).text_color(wb.primary)),
                )
                .child(
                    div()
                        .text_size(FONT_BODY)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(wb.on_surface)
                        .child(if has_apk {
                            "点击更换安装包，或继续拖入新 .apk 文件"
                        } else {
                            "将 .apk 文件拖入窗口，或点击此处选择"
                        }),
                )
                .child(
                    div()
                        .text_size(FONT_CAPTION)
                        .text_color(wb.on_surface_variant)
                        .child("支持覆盖安装 (-r) 与降级安装 (-d)，安装日志实时回显"),
                );

            v_flex()
                .w_full()
                .max_w(CONTENT_MAX_W)
                .gap(SPACE_LG)
                .child(drop_zone)
                .child(
                    v_flex()
                        .w_full()
                        .gap(SPACE_XS)
                        .child(
                            div()
                                .text_size(FONT_CAPTION)
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(wb.on_surface_variant)
                                .child("APK 文件路径"),
                        )
                        .child(
                            h_flex()
                                .gap(SPACE_SM)
                                .items_center()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .child(wake_input(&self.apk_path_input)),
                                )
                                .child(wake_btn(
                                    "browse-apk",
                                    Some("folder_open"),
                                    "浏览…",
                                    WakeBtnStyle::Subtle,
                                    false,
                                    cx.listener(|this, _, _, _| {
                                        this.pick_apk_file();
                                    }),
                                    theme,
                                )),
                        ),
                )
                .child(
                    h_flex()
                        .w_full()
                        .pt(SPACE_LG)
                        .border_t_1()
                        .border_color(wb.outline_variant)
                        .items_center()
                        .justify_between()
                        .flex_wrap()
                        .gap(SPACE_LG)
                        .child(
                            h_flex()
                                .gap(SPACE_XL)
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
                                .gap(SPACE_MD)
                                .when(!can_install, |el| {
                                    let hint = if !has_device {
                                        "请先在左侧选择在线设备"
                                    } else {
                                        "请先选择或拖入 .apk 文件"
                                    };
                                    el.child(
                                        div()
                                            .text_size(FONT_CAPTION)
                                            .text_color(wb.on_surface_variant)
                                            .child(hint),
                                    )
                                })
                                .child(wake_btn(
                                    "start-install-apk",
                                    Some("upload"),
                                    "开始安装 APK",
                                    WakeBtnStyle::Primary,
                                    !can_install,
                                    cx.listener(|this, _, _, cx| {
                                        this.start_apk_install(cx);
                                    }),
                                    theme,
                                )),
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
            .child(div().w_full().p(SPACE_XXL).child(content))
            .into_any_element()
    }
}

fn pipeline_step(
    title: &str,
    state: u8,
    done_text: &str,
    active_text: &str,
    wait_text: &str,
    wb: theme::WorkbenchColors,
) -> AnyElement {
    let (bg, border, icon, icon_col, sub_text, sub_col) = match state {
        2 => (
            wb.surface_low,
            wb.outline_variant,
            "check_circle",
            wb.success,
            done_text,
            wb.success,
        ),
        1 => (
            wb.surface_high,
            wb.primary,
            "sync",
            wb.primary,
            active_text,
            wb.primary,
        ),
        3 => (
            wb.error_container,
            wb.error,
            "error",
            wb.on_error_container,
            "安装失败",
            wb.on_error_container,
        ),
        _ => (
            wb.surface_low,
            wb.outline_variant,
            "schedule",
            wb.on_surface_variant,
            wait_text,
            wb.on_surface_variant,
        ),
    };

    h_flex()
        .flex_1()
        .min_w_0()
        .p(SPACE_SM)
        .rounded(RADIUS_XL)
        .bg(bg)
        .border_1()
        .border_color(border)
        .items_center()
        .gap(SPACE_SM)
        .child(ms_icon(icon, 18.).text_color(icon_col))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap(zpx(2.))
                .child(
                    div()
                        .truncate()
                        .text_size(FONT_ROW_TITLE)
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(wb.on_surface)
                        .child(title.to_string()),
                )
                .child(
                    div()
                        .truncate()
                        .font_family(theme::mono_font())
                        .text_size(FONT_LABEL)
                        .text_color(sub_col)
                        .child(sub_text.to_string()),
                ),
        )
        .into_any_element()
}
