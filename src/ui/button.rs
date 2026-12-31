//! Ant Design Button 组件（合并 Primary / Default / Dashed / Text / Link / Danger / Loading / 多尺寸）。

use super::{focus_ring_shadow, is_activate_key, ms_icon, zpx};
use crate::theme::{ActiveAntTheme as _, ButtonToken};
use gpui_kit::{
    App, ClickEvent, ElementId, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    KeyDownEvent, MouseButton, ParentElement as _, RenderOnce, StatefulInteractiveElement as _,
    Styled as _, Window, prelude::FluentBuilder as _, transparent_black,
    component::{Sizable as _, h_flex, spinner::Spinner},
};
use std::rc::Rc;

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[allow(dead_code)]
pub enum ButtonVariant {
    Primary,
    #[default]
    Default,
    Dashed,
    Text,
    Link,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[allow(dead_code)]
pub enum ButtonSize {
    Small,   // 24px
    Compact, // 28px
    #[default]
    Middle,  // 32px
    Large,   // 40px
}

#[derive(IntoElement)]
pub struct AntButton {
    id: ElementId,
    label: String,
    icon_name: Option<&'static str>,
    variant: ButtonVariant,
    size: ButtonSize,
    danger: bool,
    danger_solid: bool,
    disabled: bool,
    loading: bool,
    bordered: bool,
    token_override: Option<ButtonToken>,
    on_click: Option<ClickHandler>,
}

#[allow(dead_code)]
impl AntButton {
    pub fn new(id: impl Into<ElementId>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon_name: None,
            variant: ButtonVariant::Default,
            size: ButtonSize::Middle,
            danger: false,
            danger_solid: false,
            disabled: false,
            loading: false,
            bordered: true,
            token_override: None,
            on_click: None,
        }
    }

    pub fn icon(mut self, icon_name: &'static str) -> Self {
        self.icon_name = Some(icon_name);
        self
    }

    pub fn maybe_icon(mut self, icon_name: Option<&'static str>) -> Self {
        self.icon_name = icon_name;
        self
    }

    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn primary(mut self) -> Self {
        self.variant = ButtonVariant::Primary;
        self
    }

    pub fn text(mut self) -> Self {
        self.variant = ButtonVariant::Text;
        self
    }

    pub fn link(mut self) -> Self {
        self.variant = ButtonVariant::Link;
        self
    }

    pub fn dashed(mut self) -> Self {
        self.variant = ButtonVariant::Dashed;
        self
    }

    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    pub fn small(mut self) -> Self {
        self.size = ButtonSize::Small;
        self
    }

    pub fn compact(mut self) -> Self {
        self.size = ButtonSize::Compact;
        self
    }

    pub fn large(mut self) -> Self {
        self.size = ButtonSize::Large;
        self
    }

    pub fn danger(mut self, danger: bool) -> Self {
        self.danger = danger;
        self
    }

    pub fn danger_solid(mut self) -> Self {
        self.danger = true;
        self.danger_solid = true;
        self
    }

    pub fn bordered(mut self, bordered: bool) -> Self {
        self.bordered = bordered;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    pub fn with_token(mut self, token: ButtonToken) -> Self {
        self.token_override = Some(token);
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for AntButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let ant = cx.ant_theme();
        let tok = self.token_override.unwrap_or(ant.components.button);
        let ring = ant.map.color_primary;
        let is_disabled = self.disabled || self.loading;

        let focus_key = ElementId::Name(format!("ant-btn-focus:{:?}", self.id).into());
        let focus_handle = window.use_keyed_state(focus_key, cx, |_, cx| {
            cx.focus_handle().tab_stop(!is_disabled)
        });
        let fh = focus_handle.read(cx).clone();
        let focused = !is_disabled && fh.is_focused(window);

        let (height, px_val, radius, font_size, icon_px, gap) = match self.size {
            ButtonSize::Small => (
                tok.height_xs,
                tok.padding_x_xs,
                tok.radius_sm,
                tok.font_size_sm,
                14.0,
                zpx(4.0),
            ),
            ButtonSize::Compact => (
                tok.height_sm,
                tok.padding_x_sm,
                tok.radius_sm,
                tok.font_size_sm,
                15.0,
                zpx(4.0),
            ),
            ButtonSize::Middle => (
                tok.height_md,
                tok.padding_x_md,
                tok.radius,
                tok.font_size,
                16.0,
                zpx(6.0),
            ),
            ButtonSize::Large => (
                tok.height_lg,
                tok.padding_x_lg,
                tok.radius_lg,
                tok.font_size_lg,
                18.0,
                zpx(8.0),
            ),
        };

        let (bg, fg, border, hover_bg, hover_fg, hover_border): (
            Hsla,
            Hsla,
            Option<Hsla>,
            Hsla,
            Hsla,
            Option<Hsla>,
        ) = if self.disabled && !self.loading {
            let b = matches!(self.variant, ButtonVariant::Default | ButtonVariant::Dashed)
                && self.bordered;
            (
                if b {
                    tok.disabled_bg
                } else {
                    transparent_black()
                },
                tok.disabled_fg,
                b.then_some(tok.disabled_border),
                if b {
                    tok.disabled_bg
                } else {
                    transparent_black()
                },
                tok.disabled_fg,
                b.then_some(tok.disabled_border),
            )
        } else if self.danger {
            if self.danger_solid || self.variant == ButtonVariant::Primary {
                (
                    tok.danger_solid_bg,
                    tok.danger_solid_fg,
                    None,
                    tok.danger_solid_hover_bg,
                    tok.danger_solid_fg,
                    None,
                )
            } else if self.variant == ButtonVariant::Text {
                (
                    transparent_black(),
                    tok.danger_fg,
                    None,
                    tok.danger_bg,
                    tok.danger_fg,
                    None,
                )
            } else {
                (
                    tok.danger_bg,
                    tok.danger_fg,
                    self.bordered.then_some(tok.danger_border),
                    tok.danger_bg,
                    tok.danger_fg,
                    self.bordered.then_some(tok.danger_solid_hover_bg),
                )
            }
        } else {
            match self.variant {
                ButtonVariant::Primary => (
                    tok.primary_bg,
                    tok.primary_fg,
                    None,
                    tok.primary_hover_bg,
                    tok.primary_fg,
                    None,
                ),
                ButtonVariant::Default | ButtonVariant::Dashed => (
                    tok.default_bg,
                    tok.default_fg,
                    self.bordered.then_some(tok.default_border),
                    tok.default_hover_bg,
                    tok.default_hover_fg,
                    self.bordered.then_some(tok.default_hover_border),
                ),
                ButtonVariant::Text => (
                    transparent_black(),
                    tok.text_fg,
                    None,
                    tok.text_hover_bg,
                    tok.text_hover_fg,
                    None,
                ),
                ButtonVariant::Link => (
                    transparent_black(),
                    tok.link_fg,
                    None,
                    transparent_black(),
                    tok.link_hover_fg,
                    None,
                ),
            }
        };

        let on_click = self.on_click;

        h_flex()
            .id(self.id)
            .track_focus(&fh)
            .h(height)
            .px(px_val)
            .flex_shrink_0()
            .rounded(radius)
            .bg(bg)
            .text_color(fg)
            .when_some(border, |el, b| {
                el.border_1()
                    .border_color(b)
                    .when(self.variant == ButtonVariant::Dashed, |el| el.border_dashed())
            })
            .when(focused, |el| el.shadow(focus_ring_shadow(ring)))
            .when(self.loading, |el| el.opacity(0.75))
            .items_center()
            .justify_center()
            .gap(gap)
            .text_size(font_size)
            .font_weight(FontWeight::MEDIUM)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .when(!is_disabled, |el| {
                el.cursor_pointer()
                    .hover(move |s| {
                        let s = s.bg(hover_bg).text_color(hover_fg);
                        match hover_border {
                            Some(hb) => s.border_color(hb),
                            None => s,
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
            })
            .when(self.loading, |el| {
                el.child(Spinner::new().with_size(zpx(icon_px - 2.0)).color(fg))
            })
            .when(!self.loading, |el| {
                el.children(self.icon_name.map(|ic| ms_icon(ic, icon_px)))
            })
            .when(!self.label.is_empty(), |el| el.child(self.label))
    }
}
