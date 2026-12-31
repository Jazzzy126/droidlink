//! Ant Design Select 下拉选择组件。

use super::{ms_icon, zpx};
use crate::theme::{ActiveAntTheme as _, SelectToken};
use gpui_kit::{
    Anchor, App, ElementId, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, RenderOnce, Styled as _, Window, div,
    prelude::FluentBuilder as _,
    component::{
        button::Button,
        h_flex,
        menu::{DropdownMenu as _, PopupMenuItem},
    },
};
use std::rc::Rc;

#[derive(Clone)]
pub struct SelectOption<T: Clone + 'static> {
    pub value: T,
    pub label: String,
    pub swatch: Option<Hsla>,
    pub selected: bool,
}

impl<T: Clone + 'static> SelectOption<T> {
    pub fn new(value: T, label: impl Into<String>, selected: bool) -> Self {
        Self {
            value,
            label: label.into(),
            swatch: None,
            selected,
        }
    }

    pub fn with_swatch(mut self, swatch: Option<Hsla>) -> Self {
        self.swatch = swatch;
        self
    }
}

type SelectHandler<T> = Rc<dyn Fn(T, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct AntSelect<T: Clone + 'static> {
    id: ElementId,
    current_label: String,
    swatch: Option<Hsla>,
    options: Vec<SelectOption<T>>,
    disabled: bool,
    width: Option<Pixels>,
    token_override: Option<SelectToken>,
    on_select: Option<SelectHandler<T>>,
}

#[allow(dead_code)]
impl<T: Clone + 'static> AntSelect<T> {
    pub fn new(
        id: impl Into<ElementId>,
        current_label: impl Into<String>,
        options: Vec<SelectOption<T>>,
    ) -> Self {
        Self {
            id: id.into(),
            current_label: current_label.into(),
            swatch: None,
            options,
            disabled: false,
            width: None,
            token_override: None,
            on_select: None,
        }
    }

    pub fn swatch(mut self, swatch: Option<Hsla>) -> Self {
        self.swatch = swatch;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn with_token(mut self, token: SelectToken) -> Self {
        self.token_override = Some(token);
        self
    }

    pub fn on_select(mut self, handler: impl Fn(T, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }
}

impl<T: Clone + 'static> RenderOnce for AntSelect<T> {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let ant = cx.ant_theme();
        let tok = self.token_override.unwrap_or(ant.components.select);
        let width = self.width.unwrap_or(tok.min_width);
        let disabled = self.disabled;
        let current_text_color = if disabled { tok.disabled_text } else { tok.text };
        let arrow_color = if disabled { tok.disabled_text } else { tok.icon };

        let trigger_content = h_flex()
            .w_full()
            .items_center()
            .justify_between()
            .gap(zpx(8.0))
            .child(
                h_flex()
                    .items_center()
                    .gap(zpx(6.0))
                    .min_w_0()
                    .when_some(self.swatch, |el, dot| {
                        el.child(div().size(zpx(10.0)).flex_shrink_0().rounded_full().bg(dot))
                    })
                    .child(
                        div()
                            .text_size(tok.font_size)
                            .font_weight(FontWeight::NORMAL)
                            .text_color(current_text_color)
                            .truncate()
                            .child(self.current_label),
                    ),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .text_size(zpx(14.0))
                    .text_color(arrow_color)
                    .child("▾"),
            );

        if disabled {
            return div()
                .id(self.id)
                .w(width)
                .h(tok.height)
                .px(tok.padding_x)
                .rounded(tok.border_radius)
                .bg(tok.bg)
                .border_1()
                .border_color(tok.border)
                .flex()
                .items_center()
                .opacity(0.6)
                .child(trigger_content)
                .into_any_element();
        }

        let options = self.options;
        let on_select = self.on_select;
        let selected_text = tok.selected_text;
        let item_text = tok.text;
        let item_height = tok.height;
        let item_font = tok.font_size;

        Button::new(self.id)
            .outline()
            .w(width)
            .h(tok.height)
            .px(tok.padding_x)
            .bg(tok.bg)
            .rounded(tok.border_radius)
            .child(trigger_content)
            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, _| {
                let menu = menu.min_w(width);
                options.iter().fold(menu, |menu, opt| {
                    let val = opt.value.clone();
                    let item_label = opt.label.clone();
                    let item_swatch = opt.swatch;
                    let is_selected = opt.selected;
                    let on_select = on_select.clone();
                    menu.item(
                        PopupMenuItem::element(move |_, _| {
                            h_flex()
                                .w_full()
                                .h(item_height)
                                .items_center()
                                .justify_between()
                                .gap(zpx(8.0))
                                .child(
                                    h_flex()
                                        .items_center()
                                        .gap(zpx(8.0))
                                        .min_w_0()
                                        .when_some(item_swatch, |el, dot| {
                                            el.child(
                                                div()
                                                    .size(zpx(10.0))
                                                    .flex_shrink_0()
                                                    .rounded_full()
                                                    .bg(dot),
                                            )
                                        })
                                        .child(
                                            div()
                                                .text_size(item_font)
                                                .font_weight(if is_selected {
                                                    FontWeight::SEMIBOLD
                                                } else {
                                                    FontWeight::NORMAL
                                                })
                                                .text_color(if is_selected {
                                                    selected_text
                                                } else {
                                                    item_text
                                                })
                                                .truncate()
                                                .child(item_label.clone()),
                                        ),
                                )
                                .when(is_selected, |el| {
                                    el.child(
                                        ms_icon("check", 15.0)
                                            .flex_shrink_0()
                                            .text_color(selected_text),
                                    )
                                })
                        })
                        .on_click(move |_, window, cx| {
                            if let Some(handler) = &on_select {
                                handler(val.clone(), window, cx);
                            }
                        }),
                    )
                })
            })
            .into_any_element()
    }
}
