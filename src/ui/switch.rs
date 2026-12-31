//! Ant Design Switch 组件（44x22 轨道、18px 圆形手柄）。

use super::{focus_ring_shadow, is_activate_key};
use crate::theme::{ActiveAntTheme as _, SwitchToken};
use gpui_kit::{
    App, ElementId, InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton,
    ParentElement as _, RenderOnce, StatefulInteractiveElement as _, Styled as _, Window, div,
    prelude::FluentBuilder as _,
};
use std::rc::Rc;

type ToggleHandler = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct AntSwitch {
    id: ElementId,
    checked: bool,
    disabled: bool,
    token_override: Option<SwitchToken>,
    on_change: Option<ToggleHandler>,
}

#[allow(dead_code)]
impl AntSwitch {
    pub fn new(id: impl Into<ElementId>, checked: bool) -> Self {
        Self {
            id: id.into(),
            checked,
            disabled: false,
            token_override: None,
            on_change: None,
        }
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn with_token(mut self, token: SwitchToken) -> Self {
        self.token_override = Some(token);
        self
    }

    pub fn on_change(mut self, handler: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for AntSwitch {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let ant = cx.ant_theme();
        let tok = self.token_override.unwrap_or(ant.components.switch);
        let ring = ant.map.color_primary;
        let disabled = self.disabled;
        let checked = self.checked;

        let focus_key = ElementId::Name(format!("ant-switch-focus:{:?}", self.id).into());
        let focus_handle =
            window.use_keyed_state(focus_key, cx, |_, cx| cx.focus_handle().tab_stop(!disabled));
        let fh = focus_handle.read(cx).clone();
        let focused = !disabled && fh.is_focused(window);

        let on_change = self.on_change;

        div()
            .id(self.id)
            .track_focus(&fh)
            .w(tok.track_width)
            .h(tok.track_height)
            .px(tok.track_padding)
            .flex_shrink_0()
            .rounded_full()
            .flex()
            .items_center()
            .when(disabled, |el| el.opacity(tok.disabled_opacity))
            .when(focused, |el| el.shadow(focus_ring_shadow(ring)))
            .map(|el| {
                if checked {
                    el.bg(tok.checked_bg).justify_end().when(!disabled, |el| {
                        el.cursor_pointer()
                            .hover(move |s| s.bg(tok.checked_hover_bg))
                            .active(|s| s.opacity(0.88))
                    })
                } else {
                    el.bg(tok.unchecked_bg).justify_start().when(!disabled, |el| {
                        el.cursor_pointer()
                            .hover(move |s| s.bg(tok.unchecked_hover_bg))
                            .active(|s| s.opacity(0.88))
                    })
                }
            })
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .when(!disabled, |el| {
                el.when_some(on_change, |el, handler| {
                    let handler_key = Rc::clone(&handler);
                    el.on_key_down(move |ev: &KeyDownEvent, window, cx| {
                        if is_activate_key(ev) {
                            cx.stop_propagation();
                            let next = !checked;
                            handler_key(&next, window, cx);
                        }
                    })
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        let next = !checked;
                        handler(&next, window, cx);
                    })
                })
            })
            .child(div().size(tok.handle_size).rounded_full().bg(tok.handle_bg))
    }
}
