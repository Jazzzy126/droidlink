//! Ant Design Tag / Kbd / Chip 组件。

use super::{focus_ring_shadow, is_activate_key, zpx};
use crate::theme::{self, ActiveAntTheme as _, TagToken};
use gpui_kit::{
    App, ClickEvent, ElementId, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    KeyDownEvent, ParentElement as _, RenderOnce, StatefulInteractiveElement as _, Styled as _,
    Window, div, prelude::FluentBuilder as _,
};
use std::rc::Rc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[allow(dead_code)]
pub enum TagColor {
    #[default]
    Default,
    Primary,
    Success,
    Warning,
    Error,
    Info,
    Custom(Hsla),
}

#[derive(IntoElement)]
pub struct AntTag {
    text: String,
    color: TagColor,
    bordered: bool,
    token_override: Option<TagToken>,
}

#[allow(dead_code)]
impl AntTag {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            color: TagColor::Default,
            bordered: false,
            token_override: None,
        }
    }

    pub fn color(mut self, color: TagColor) -> Self {
        self.color = color;
        self
    }

    pub fn custom_color(mut self, color: Hsla) -> Self {
        self.color = TagColor::Custom(color);
        self
    }

    pub fn bordered(mut self, bordered: bool) -> Self {
        self.bordered = bordered;
        self
    }

    pub fn with_token(mut self, token: TagToken) -> Self {
        self.token_override = Some(token);
        self
    }
}

impl RenderOnce for AntTag {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let ant = cx.ant_theme();
        let tok = self.token_override.unwrap_or(ant.components.tag);
        let map = &ant.map;

        let (bg, fg, border) = match self.color {
            TagColor::Default => (tok.default_bg, tok.default_text, tok.default_border),
            TagColor::Primary => (
                map.color_primary_bg,
                map.color_primary_text,
                map.color_primary_border,
            ),
            TagColor::Success => (
                map.color_success_bg,
                map.color_success_text,
                map.color_success_border,
            ),
            TagColor::Warning => (
                map.color_warning_bg,
                map.color_warning_text,
                map.color_warning_border,
            ),
            TagColor::Error => (
                map.color_error_bg,
                map.color_error_text,
                map.color_error_border,
            ),
            TagColor::Info => (map.color_info_bg, map.color_info_text, map.color_info_border),
            TagColor::Custom(c) => {
                let mut bg = c;
                bg.a = if ant.dark { 0.16 } else { 0.10 };
                (bg, c, c)
            }
        };

        div()
            .px(tok.padding_x)
            .py(tok.padding_y)
            .flex_shrink_0()
            .rounded(tok.border_radius)
            .bg(bg)
            .when(self.bordered, |el| el.border_1().border_color(border))
            .text_size(tok.font_size)
            .font_weight(FontWeight::MEDIUM)
            .text_color(fg)
            .child(self.text)
    }
}

#[derive(IntoElement)]
pub struct AntKbd {
    text: String,
    accent: bool,
}

impl AntKbd {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            accent: false,
        }
    }

    pub fn accent(mut self, accent: bool) -> Self {
        self.accent = accent;
        self
    }
}

impl RenderOnce for AntKbd {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let ant = cx.ant_theme();
        div()
            .px(zpx(6.0))
            .py(zpx(1.0))
            .flex_shrink_0()
            .rounded(ant.map.border_radius_xs)
            .bg(ant.map.color_fill_tertiary)
            .border_1()
            .border_color(ant.map.color_border_secondary)
            .font_family(theme::mono_font())
            .text_size(ant.map.font_size_sm)
            .text_color(if self.accent {
                ant.map.color_primary_text
            } else {
                ant.map.color_text_secondary
            })
            .child(self.text)
    }
}

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct AntChip {
    id: ElementId,
    label: String,
    active: bool,
    on_click: Option<ClickHandler>,
}

impl AntChip {
    pub fn new(id: impl Into<ElementId>, label: impl Into<String>, active: bool) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            active,
            on_click: None,
        }
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for AntChip {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (ring, active_bg, active_border, active_text, default_bg, default_border, default_text, hover_border, hover_text, radius, height, font_size) = {
            let ant = cx.ant_theme();
            let map = &ant.map;
            let btn = &ant.components.button;
            (
                map.color_primary,
                map.color_primary_bg,
                map.color_primary,
                map.color_primary_text,
                map.color_bg_container,
                map.color_border,
                map.color_text,
                map.color_primary_hover,
                map.color_primary_hover,
                map.border_radius,
                btn.height_md,
                map.font_size,
            )
        };
        let focus_key = ElementId::Name(format!("ant-chip-focus:{:?}", self.id).into());
        let focus_handle =
            window.use_keyed_state(focus_key, cx, |_, cx| cx.focus_handle().tab_stop(true));
        let fh = focus_handle.read(cx).clone();
        let focused = fh.is_focused(window);
        let on_click = self.on_click;

        div()
            .id(self.id)
            .track_focus(&fh)
            .h(height)
            .px(zpx(12.0))
            .flex_shrink_0()
            .rounded(radius)
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .text_size(font_size)
            .when(focused, |el| el.shadow(focus_ring_shadow(ring)))
            .map(|el| {
                if self.active {
                    el.bg(active_bg)
                        .border_1()
                        .border_color(active_border)
                        .text_color(active_text)
                        .font_weight(FontWeight::MEDIUM)
                } else {
                    el.bg(default_bg)
                        .border_1()
                        .border_color(default_border)
                        .text_color(default_text)
                        .hover(move |s| s.border_color(hover_border).text_color(hover_text))
                }
            })
            .active(|s| s.opacity(0.85))
            .when_some(on_click, |el, handler| {
                let handler_key = Rc::clone(&handler);
                el.on_key_down(move |ev: &KeyDownEvent, window, cx| {
                    if is_activate_key(ev) {
                        cx.stop_propagation();
                        handler_key(&ClickEvent::default(), window, cx);
                    }
                })
                .on_click(move |ev, window, cx| {
                    cx.stop_propagation();
                    handler(ev, window, cx);
                })
            })
            .child(self.label)
    }
}
