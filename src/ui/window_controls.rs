//! Windows/Linux 原生窗口控制按钮（最小化 / 最大化 / 关闭）。

use super::{ms_icon, zpx};
use crate::theme::ActiveAntTheme as _;
use gpui_kit::{
    AnyElement, App, InteractiveElement as _, IntoElement, MouseButton, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Window, WindowControlArea, div,
    prelude::FluentBuilder as _,
    component::h_flex,
};

pub fn render_window_controls(window: &Window, cx: &App) -> AnyElement {
    if cfg!(target_os = "macos") {
        return div().into_any_element();
    }

    let ant = cx.ant_theme();
    let muted_fg = ant.alias.color_icon;
    let fg = ant.map.color_text;
    let hover = ant.alias.color_bg_text_hover;
    let err_bg = ant.map.color_error;
    let err_fg = ant.alias.color_text_light_solid;
    let radius = ant.map.border_radius_sm;
    let maximized = window.is_maximized();

    let ctrl_btn = |id: &'static str,
                    icon_name: &'static str,
                    tip: &'static str,
                    area: WindowControlArea,
                    is_close: bool| {
        div()
            .id(id)
            .size(zpx(28.0))
            .flex_shrink_0()
            .rounded(radius)
            .flex()
            .items_center()
            .justify_center()
            .text_color(muted_fg)
            .window_control_area(area)
            .tooltip(move |window, cx| {
                gpui_kit::component::tooltip::Tooltip::new(tip).build(window, cx)
            })
            .on_mouse_down(MouseButton::Left, |_, window, _| {
                window.prevent_default();
            })
            .map(|el| {
                if is_close {
                    el.hover(move |s| s.bg(err_bg).text_color(err_fg))
                } else {
                    el.hover(move |s| s.bg(hover).text_color(fg))
                }
            })
            .child(ms_icon(icon_name, 16.0))
    };

    h_flex()
        .flex_shrink_0()
        .items_center()
        .gap(zpx(4.0))
        .child(ctrl_btn(
            "wc-min",
            "remove",
            "最小化",
            WindowControlArea::Min,
            false,
        ))
        .child(ctrl_btn(
            "wc-max",
            if maximized {
                "filter_none"
            } else {
                "crop_square"
            },
            if maximized { "还原" } else { "最大化" },
            WindowControlArea::Max,
            false,
        ))
        .child(ctrl_btn(
            "wc-close",
            "close",
            "关闭",
            WindowControlArea::Close,
            true,
        ))
        .into_any_element()
}
