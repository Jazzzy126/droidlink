use super::*;
use crate::downloader::DownloadStage;
use crate::theme;
use crate::ui::{
    BAND_HEIGHT, FONT_BODY, FONT_CAPTION, FONT_TITLE, RADIUS_LG, SPACE_MD, SPACE_SM, SPACE_XS,
    WakeBtnStyle, ms_icon, render_window_controls, status_pill, wake_btn, zpx,
};
use gpui_kit::{
    AnyElement, FontWeight, ParentElement as _, Styled as _, Window, WindowControlArea, div,
    prelude::FluentBuilder as _, relative,
    component::{ActiveTheme as _, Sizable as _, h_flex, spinner::Spinner, v_flex},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum BootstrapItemState {
    Checking,
    Downloading,
    Ready(String),
    Failed(String),
}

impl BootstrapItemState {
    fn is_busy(&self) -> bool {
        matches!(self, Self::Checking | Self::Downloading)
    }

    fn is_failed(&self) -> bool {
        matches!(self, Self::Failed(_))
    }
}

impl QuickLinkApp {
    pub(super) fn render_bootstrap_screen(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui_theme = cx.theme();
        let wb = theme::workbench(ui_theme.mode.is_dark());
        let win_controls = render_window_controls(window, ui_theme);

        let any_busy = self.bootstrap_font.is_busy()
            || self.bootstrap_adb.is_busy()
            || self.bootstrap_scrcpy.is_busy();
        let any_failed = self.bootstrap_font.is_failed()
            || self.bootstrap_adb.is_failed()
            || self.bootstrap_scrcpy.is_failed();

        let topbar = h_flex()
            .w_full()
            .h(BAND_HEIGHT)
            .flex_shrink_0()
            .pl(zpx(16.))
            .pr(zpx(0.))
            .items_center()
            .justify_between()
            .border_b_1()
            .border_color(wb.outline_variant)
            .bg(wb.surface_low)
            .child(
                h_flex()
                    .flex_1()
                    .h_full()
                    .items_center()
                    .gap(SPACE_SM)
                    .window_control_area(WindowControlArea::Drag)
                    .child(ms_icon("devices", 18.).text_color(wb.primary))
                    .child(
                        div()
                            .font_family(theme::headline_font())
                            .text_size(FONT_BODY)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(wb.on_surface)
                            .child("DroidLink"),
                    ),
            )
            .child(win_controls);

        let header_icon: AnyElement = if any_busy {
            Spinner::new().small().color(wb.primary).into_any_element()
        } else if any_failed {
            ms_icon("error", 22.)
                .text_color(wb.error)
                .into_any_element()
        } else {
            ms_icon("check_circle", 22.)
                .text_color(wb.success)
                .into_any_element()
        };

        let subtitle = if any_failed {
            "部分组件准备失败，可重试失败项或先跳过进入应用"
        } else {
            "正在检测并准备运行所需组件，完成后将自动进入应用"
        };

        let font_row = render_bootstrap_row(
            "中文字体",
            "Noto Sans SC",
            &self.bootstrap_font,
            self.font_progress.as_ref(),
            ui_theme,
        );
        let adb_row = render_bootstrap_row(
            "ADB 工具",
            "Android Platform-Tools",
            &self.bootstrap_adb,
            self.adb_progress.as_ref(),
            ui_theme,
        );
        let scrcpy_row = render_bootstrap_row(
            "投屏工具",
            "scrcpy",
            &self.bootstrap_scrcpy,
            self.scrcpy_progress.as_ref(),
            ui_theme,
        );

        let footer: AnyElement = if any_failed {
            h_flex()
                .w_full()
                .pt(SPACE_XS)
                .gap(SPACE_SM)
                .justify_end()
                .child(wake_btn(
                    "bootstrap-skip",
                    Some("arrow_forward"),
                    "跳过并进入应用",
                    WakeBtnStyle::Subtle,
                    false,
                    cx.listener(|this, _, _, cx| this.skip_bootstrap(cx)),
                    ui_theme,
                ))
                .child(wake_btn(
                    "bootstrap-retry",
                    Some("refresh"),
                    "重试失败项",
                    WakeBtnStyle::Primary,
                    any_busy,
                    cx.listener(|this, _, _, cx| this.retry_failed_bootstrap(cx)),
                    ui_theme,
                ))
                .into_any_element()
        } else {
            div()
                .text_size(FONT_CAPTION)
                .text_color(wb.on_surface_variant)
                .child("首次启动会自动下载缺失组件，后续启动将直接使用本地缓存")
                .into_any_element()
        };

        let card = v_flex()
            .w_full()
            .max_w(zpx(520.))
            .bg(wb.surface_low)
            .border_1()
            .border_color(wb.outline_variant)
            .rounded(RADIUS_LG)
            .p(zpx(24.))
            .gap(SPACE_MD)
            .child(
                v_flex()
                    .w_full()
                    .gap(SPACE_XS)
                    .child(
                        h_flex()
                            .items_center()
                            .gap(SPACE_SM)
                            .child(header_icon)
                            .child(
                                div()
                                    .font_family(theme::headline_font())
                                    .text_size(FONT_TITLE)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(wb.on_surface)
                                    .child("正在初始化"),
                            ),
                    )
                    .child(
                        div()
                            .text_size(FONT_BODY)
                            .text_color(wb.on_surface_variant)
                            .child(subtitle),
                    ),
            )
            .child(
                v_flex()
                    .w_full()
                    .gap(SPACE_SM)
                    .child(font_row)
                    .child(adb_row)
                    .child(scrcpy_row),
            )
            .child(footer);

        v_flex()
            .size_full()
            .bg(wb.surface)
            .child(topbar)
            .child(
                div()
                    .flex_1()
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .p(zpx(24.))
                    .child(card),
            )
            .into_any_element()
    }
}

fn render_bootstrap_row(
    title: &'static str,
    subtitle: &'static str,
    state: &BootstrapItemState,
    progress: Option<&DownloadProgress>,
    ui_theme: &gpui_kit::component::Theme,
) -> AnyElement {
    let wb = theme::workbench(ui_theme.mode.is_dark());

    let icon: AnyElement = match state {
        BootstrapItemState::Checking | BootstrapItemState::Downloading => {
            Spinner::new().small().color(wb.primary).into_any_element()
        }
        BootstrapItemState::Ready(_) => ms_icon("check_circle", 18.)
            .text_color(wb.success)
            .into_any_element(),
        BootstrapItemState::Failed(_) => ms_icon("error", 18.)
            .text_color(wb.error)
            .into_any_element(),
    };

    let (pill_text, pill_color) = match state {
        BootstrapItemState::Checking => ("检测中".to_string(), wb.on_surface_variant),
        BootstrapItemState::Downloading => {
            let text = match progress {
                Some(p) if p.stage == DownloadStage::Extracting => "解压中".to_string(),
                Some(p) => match p.total {
                    Some(total) if total > 0 => {
                        let pct = ((p.downloaded as f64 / total as f64) * 100.0).clamp(0.0, 100.0);
                        format!("下载中 {pct:.0}%")
                    }
                    _ => "下载中".to_string(),
                },
                None => "下载中".to_string(),
            };
            (text, wb.primary)
        }
        BootstrapItemState::Ready(detail) => {
            let text = if detail.is_empty() {
                "已就绪".to_string()
            } else {
                format!("已就绪 · {detail}")
            };
            (text, wb.success)
        }
        BootstrapItemState::Failed(_) => ("失败".to_string(), wb.error),
    };

    let progress_el: Option<AnyElement> =
        if matches!(state, BootstrapItemState::Downloading) {
            let (ratio, detail_text) = match progress {
                Some(p) => {
                    let ratio = match p.total {
                        Some(total) if total > 0 => {
                            (p.downloaded as f32 / total as f32).clamp(0.0, 1.0)
                        }
                        _ if p.stage == DownloadStage::Extracting => 1.0,
                        _ => 0.25,
                    };
                    let size_text = match p.total {
                        Some(total) if total > 0 => format!(
                            "{} / {}",
                            format::fmt_bytes(p.downloaded),
                            format::fmt_bytes(total)
                        ),
                        _ if p.downloaded > 0 => format::fmt_bytes(p.downloaded),
                        _ => String::new(),
                    };
                    let msg = if size_text.is_empty() {
                        p.message.clone()
                    } else {
                        format!("{} · {size_text}", p.message)
                    };
                    (ratio, msg)
                }
                None => (0.25, "准备下载…".to_string()),
            };

            Some(
                v_flex()
                    .w_full()
                    .gap(SPACE_XS)
                    .child(
                        div()
                            .w_full()
                            .h(zpx(4.))
                            .rounded(zpx(2.))
                            .bg(wb.surface_high)
                            .overflow_hidden()
                            .child(
                                div()
                                    .h_full()
                                    .w(relative(ratio))
                                    .rounded(zpx(2.))
                                    .bg(wb.primary),
                            ),
                    )
                    .child(
                        div()
                            .text_size(FONT_CAPTION)
                            .text_color(wb.on_surface_variant)
                            .child(detail_text),
                    )
                    .into_any_element(),
            )
        } else {
            None
        };

    let error_el: Option<AnyElement> = match state {
        BootstrapItemState::Failed(err) => Some(
            div()
                .text_size(FONT_CAPTION)
                .text_color(wb.error)
                .child(err.clone())
                .into_any_element(),
        ),
        _ => None,
    };

    v_flex()
        .w_full()
        .p(SPACE_SM)
        .rounded(RADIUS_LG)
        .bg(wb.surface)
        .border_1()
        .border_color(wb.outline_variant)
        .gap(SPACE_XS)
        .child(
            h_flex()
                .w_full()
                .items_center()
                .justify_between()
                .gap(SPACE_SM)
                .child(
                    h_flex()
                        .items_center()
                        .gap(SPACE_SM)
                        .min_w_0()
                        .child(icon)
                        .child(
                            v_flex()
                                .min_w_0()
                                .child(
                                    div()
                                        .text_size(FONT_BODY)
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(wb.on_surface)
                                        .child(title),
                                )
                                .child(
                                    div()
                                        .text_size(FONT_CAPTION)
                                        .text_color(wb.on_surface_variant)
                                        .child(subtitle),
                                ),
                        ),
                )
                .child(status_pill(pill_text, pill_color, ui_theme)),
        )
        .when_some(progress_el, |el, bar| el.child(bar))
        .when_some(error_el, |el, err| el.child(err))
        .into_any_element()
}
