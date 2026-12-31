//! Ant Design Input 包装函数，样式由 `InputToken` 驱动。

use crate::theme::ActiveAntTheme as _;
use gpui_kit::{
    App, Entity, Styled, px,
    component::input::{Input, InputState},
};

pub fn ant_input(state: &Entity<InputState>, cx: &App) -> Input {
    let tok = cx.ant_theme().components.input;
    Styled::h(Input::new(state), tok.height)
        .px(tok.padding_x)
        .py(px(0.0))
        .text_size(tok.font_size)
        .rounded(tok.border_radius)
}
