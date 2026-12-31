//! Ant Design Segmented 分段控制器（带滑动激活块）。

use super::{is_activate_key, keyed_focus, ms_icon, zpx};
use crate::theme::{ActiveAntTheme as _, SegmentedToken};
use gpui_kit::{
    AnyElement, App, BoxShadow, FontWeight, InteractiveElement as _, IntoElement, KeyDownEvent,
    MouseButton, ParentElement as _, RenderOnce, StatefulInteractiveElement as _, Styled as _,
    Window, div, point, prelude::FluentBuilder as _, px,
    component::h_flex,
};
use std::rc::Rc;

type SelectHandler<T> = Rc<dyn Fn(T, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct AntSegmented<T: Copy + PartialEq + 'static> {
    id_prefix: &'static str,
    items: Vec<(T, &'static str, &'static str)>,
    active: T,
    indicator_pos: f32,
    slot_width: f32,
    token_override: Option<SegmentedToken>,
    on_select: Option<SelectHandler<T>>,
}

#[allow(dead_code)]
impl<T: Copy + PartialEq + 'static> AntSegmented<T> {
    pub fn new(
        id_prefix: &'static str,
        items: &[(T, &'static str, &'static str)],
        active: T,
        indicator_pos: f32,
        slot_width: f32,
    ) -> Self {
        Self {
            id_prefix,
            items: items.to_vec(),
            active,
            indicator_pos,
            slot_width,
            token_override: None,
            on_select: None,
        }
    }

    pub fn with_token(mut self, token: SegmentedToken) -> Self {
        self.token_override = Some(token);
        self
    }

    pub fn on_select(mut self, handler: impl Fn(T, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }
}

impl<T: Copy + PartialEq + 'static> RenderOnce for AntSegmented<T> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let ant = cx.ant_theme();
        let tok = self.token_override.unwrap_or(ant.components.segmented);
        let primary = ant.map.color_primary;
        let on_select = self.on_select;

        let pad = 2.0;
        let slot_gap = 2.0;
        let indicator_left = pad + self.indicator_pos * (self.slot_width + slot_gap);

        let shadow = tok
            .active_shadow
            .map(|color| {
                vec![BoxShadow {
                    color,
                    offset: point(px(0.0), zpx(1.0)),
                    blur_radius: zpx(2.0),
                    spread_radius: px(0.0),
                    inset: false,
                }]
            })
            .unwrap_or_default();

        let focus_handles: Vec<_> = self
            .items
            .iter()
            .enumerate()
            .map(|(i, _)| keyed_focus(format!("{}-focus:{i}", self.id_prefix), true, window, cx).0)
            .collect();

        let tab_els: Vec<AnyElement> = self
            .items
            .iter()
            .enumerate()
            .map(|(i, &(val, icon_name, label))| {
                let is_active = val == self.active;
                let on_select_click = on_select.clone();
                let on_select_key = on_select.clone();
                let fh = focus_handles[i].clone();
                let active_color = tok.item_selected_color;
                let normal_color = tok.item_color;
                let hover_color = tok.item_hover_color;

                h_flex()
                    .id((self.id_prefix, i))
                    .track_focus(&fh)
                    .w(zpx(self.slot_width))
                    .h(tok.item_height)
                    .rounded(tok.item_radius)
                    .items_center()
                    .justify_center()
                    .gap(zpx(4.0))
                    .cursor_pointer()
                    .text_size(tok.font_size)
                    .font_weight(if is_active {
                        FontWeight::MEDIUM
                    } else {
                        FontWeight::NORMAL
                    })
                    .text_color(if is_active { active_color } else { normal_color })
                    .when(!is_active, |el| {
                        el.hover(move |s| s.text_color(hover_color))
                    })
                    .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                        if is_activate_key(ev) {
                            cx.stop_propagation();
                            if let Some(handler) = &on_select_key {
                                handler(val, window, cx);
                            }
                        }
                    })
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        if let Some(handler) = &on_select_click {
                            handler(val, window, cx);
                        }
                    })
                    .child(
                        ms_icon(icon_name, 16.0).text_color(if is_active {
                            primary
                        } else {
                            normal_color
                        }),
                    )
                    .child(label)
                    .into_any_element()
            })
            .collect();

        div()
            .relative()
            .h(tok.track_height)
            .p(tok.track_padding)
            .rounded(tok.track_radius)
            .bg(tok.track_bg)
            .flex_shrink_0()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .absolute()
                    .top(tok.track_padding)
                    .left(zpx(indicator_left))
                    .w(zpx(self.slot_width))
                    .h(tok.item_height)
                    .rounded(tok.item_radius)
                    .bg(tok.item_selected_bg)
                    .shadow(shadow),
            )
            .child(
                h_flex()
                    .relative()
                    .h_full()
                    .items_center()
                    .gap(tok.item_gap)
                    .children(tab_els),
            )
    }
}
