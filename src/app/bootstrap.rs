use super::*;
use crate::downloader::DownloadStage;
use crate::theme::{self, ActiveAntTheme as _};
use crate::ui::{AntButton, AntTag, TagColor, ms_icon, render_window_controls, zpx};
use gpui_kit::{
    AnyElement, FontWeight, ParentElement as _, Styled as _, Window, WindowControlArea, div,
    prelude::FluentBuilder as _, relative,
    component::{Sizable as _, h_flex, spinner::Spinner, v_flex},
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
        let ant = cx.ant_theme().clone();
        let map = ant.map;
        let alias = ant.alias;
        let layout = ant.components.layout;
        let win_controls = render_window_controls(window, cx);

        let any_busy = self.bootstrap_font.is_busy()
            || self.bootstrap_adb.is_busy()
            || self.bootstrap_scrcpy.is_busy();
        let any_failed = self.bootstrap_font.is_failed()
            || self.bootstrap_adb.is_failed()
            || self.bootstrap_scrcpy.is_failed();

        let topbar = h_flex()
            .w_full()
            .h(layout.header_height)
            .flex_shrink_0()
            .pl(map.size)
            .pr(zpx(0.))
            .items_center()
            .justify_between()
            .border_b_1()
            .border_color(alias.color_split)
            .bg(map.color_bg_container)
            .child(
                h_flex()
                    .flex_1()
                    .h_full()
                    .items_center()
                    .gap(map.size_xs)
                    .window_control_area(WindowControlArea::Drag)
                    .child(ms_icon("smartphone", 18.).text_color(map.color_primary))
                    .child(
                        div()
                            .font_family(theme::headline_font())
                            .text_size(map.font_size)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(map.color_text)
                            .child("DroidLink"),
                    ),
            )
            .child(win_controls);

        let header_icon: AnyElement = if any_busy {
            Spinner::new().small().color(map.color_primary).into_any_element()
        } else if any_failed {
            ms_icon("error", 22.)
                .text_color(map.color_error)
                .into_any_element()
        } else {
            ms_icon("check_circle", 22.)
                .text_color(map.color_success)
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
            &ant,
        );
        let adb_row = render_bootstrap_row(
            "ADB 工具",
            "Android Platform-Tools",
            &self.bootstrap_adb,
            self.adb_progress.as_ref(),
            &ant,
        );
        let scrcpy_row = render_bootstrap_row(
            "投屏工具",
            "scrcpy",
            &self.bootstrap_scrcpy,
            self.scrcpy_progress.as_ref(),
            &ant,
        );

        let footer: AnyElement = if any_failed {
            h_flex()
                .w_full()
                .pt(map.size_xxs)
                .gap(map.size_xs)
                .justify_end()
                .child(
                    AntButton::new("bootstrap-skip", "跳过并进入应用")
                        .icon("arrow_forward")
                        .on_click(cx.listener(|this, _, _, cx| this.skip_bootstrap(cx))),
                )
                .child(
                    AntButton::new("bootstrap-retry", "重试失败项")
                        .icon("refresh")
                        .primary()
                        .disabled(any_busy)
                        .on_click(cx.listener(|this, _, _, cx| this.retry_failed_bootstrap(cx))),
                )
                .into_any_element()
        } else {
            div()
                .text_size(map.font_size_sm)
                .text_color(map.color_text_secondary)
                .child("首次启动会自动下载缺失组件，后续启动将直接使用本地缓存")
                .into_any_element()
        };

        let card = v_flex()
            .w_full()
            .max_w(zpx(520.))
            .bg(map.color_bg_container)
            .border_1()
            .border_color(map.color_border_secondary)
            .rounded(map.border_radius_lg)
            .p(map.size_lg)
            .gap(map.size_sm)
            .child(
                v_flex()
                    .w_full()
                    .gap(map.size_xxs)
                    .child(
                        h_flex()
                            .items_center()
                            .gap(map.size_xs)
                            .child(header_icon)
                            .child(
                                div()
                                    .font_family(theme::headline_font())
                                    .text_size(map.font_size_xl)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(map.color_text)
                                    .child("正在初始化"),
                            ),
                    )
                    .child(
                        div()
                            .text_size(map.font_size)
                            .text_color(map.color_text_secondary)
                            .child(subtitle),
                    ),
            )
            .child(
                v_flex()
                    .w_full()
                    .gap(map.size_xs)
                    .child(font_row)
                    .child(adb_row)
                    .child(scrcpy_row),
            )
            .child(footer);

        v_flex()
            .size_full()
            .bg(map.color_bg_layout)
            .child(topbar)
            .child(
                div()
                    .flex_1()
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .p(map.size_lg)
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
    ant: &theme::AntTheme,
) -> AnyElement {
    let map = ant.map;

    let icon: AnyElement = match state {
        BootstrapItemState::Checking | BootstrapItemState::Downloading => {
            Spinner::new().small().color(map.color_primary).into_any_element()
        }
        BootstrapItemState::Ready(_) => ms_icon("check_circle", 18.)
            .text_color(map.color_success)
            .into_any_element(),
        BootstrapItemState::Failed(_) => ms_icon("error", 18.)
            .text_color(map.color_error)
            .into_any_element(),
    };

    let (pill_text, pill_color) = match state {
        BootstrapItemState::Checking => ("检测中".to_string(), TagColor::Default),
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
            (text, TagColor::Primary)
        }
        BootstrapItemState::Ready(detail) => {
            let text = if detail.is_empty() {
                "已就绪".to_string()
            } else {
                format!("已就绪 · {detail}")
            };
            (text, TagColor::Success)
        }
        BootstrapItemState::Failed(_) => ("失败".to_string(), TagColor::Error),
    };

    let progress_el: Option<AnyElement> = if matches!(state, BootstrapItemState::Downloading) {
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
                .gap(map.size_xxs)
                .child(
                    div()
                        .w_full()
                        .h(zpx(4.))
                        .rounded(zpx(2.))
                        .bg(map.color_fill_secondary)
                        .overflow_hidden()
                        .child(
                            div()
                                .h_full()
                                .w(relative(ratio))
                                .rounded(zpx(2.))
                                .bg(map.color_primary),
                        ),
                )
                .child(
                    div()
                        .text_size(map.font_size_sm)
                        .text_color(map.color_text_secondary)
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
                .text_size(map.font_size_sm)
                .text_color(map.color_error_text)
                .child(err.clone())
                .into_any_element(),
        ),
        _ => None,
    };

    v_flex()
        .w_full()
        .p(map.size_sm)
        .rounded(map.border_radius_lg)
        .bg(map.color_bg_layout)
        .border_1()
        .border_color(map.color_border_secondary)
        .gap(map.size_xxs)
        .child(
            h_flex()
                .w_full()
                .items_center()
                .justify_between()
                .gap(map.size_xs)
                .child(
                    h_flex()
                        .items_center()
                        .gap(map.size_xs)
                        .min_w_0()
                        .child(icon)
                        .child(
                            v_flex()
                                .min_w_0()
                                .child(
                                    div()
                                        .text_size(map.font_size)
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(map.color_text)
                                        .child(title),
                                )
                                .child(
                                    div()
                                        .text_size(map.font_size_sm)
                                        .text_color(map.color_text_secondary)
                                        .child(subtitle),
                                ),
                        ),
                )
                .child(AntTag::new(pill_text).color(pill_color)),
        )
        .when_some(progress_el, |el, bar| el.child(bar))
        .when_some(error_el, |el, err| el.child(err))
        .into_any_element()
}
