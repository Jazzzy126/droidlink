//! Ant Design Empty 空状态组件。

use super::ms_icon;
use crate::theme::{ActiveAntTheme as _, EmptyToken};
use gpui_kit::{
    AnyElement, App, FontWeight, IntoElement, ParentElement as _, RenderOnce, Styled as _, Window,
    div, prelude::FluentBuilder as _,
    component::v_flex,
};

#[derive(IntoElement)]
pub struct AntEmpty {
    icon_name: &'static str,
    title: String,
    description: Option<String>,
    action: Option<AnyElement>,
    compact: bool,
    token_override: Option<EmptyToken>,
}

#[allow(dead_code)]
impl AntEmpty {
    pub fn new(icon_name: &'static str, title: impl Into<String>) -> Self {
        Self {
            icon_name,
            title: title.into(),
            description: None,
            action: None,
            compact: false,
            token_override: None,
        }
    }

    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn maybe_description(mut self, description: Option<&str>) -> Self {
        self.description = description.map(str::to_string);
        self
    }

    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.action = Some(action.into_any_element());
        self
    }

    pub fn maybe_action(mut self, action: Option<AnyElement>) -> Self {
        self.action = action;
        self
    }

    pub fn compact(mut self, compact: bool) -> Self {
        self.compact = compact;
        self
    }

    pub fn with_token(mut self, token: EmptyToken) -> Self {
        self.token_override = Some(token);
        self
    }
}

impl RenderOnce for AntEmpty {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let ant = cx.ant_theme();
        let tok = self.token_override.unwrap_or(ant.components.empty);
        let map = &ant.map;

        if self.compact {
            v_flex()
                .w_full()
                .py(map.size_lg)
                .px(map.size_sm)
                .items_center()
                .justify_center()
                .gap(map.size_xxs)
                .child(
                    div()
                        .size(tok.icon_box_size_compact)
                        .rounded(tok.border_radius_compact)
                        .bg(tok.icon_box_bg)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(ms_icon(self.icon_name, 18.0).text_color(tok.icon_color)),
                )
                .child(
                    div()
                        .pt(map.size_xxs)
                        .text_size(map.font_size_sm)
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(tok.desc_color)
                        .child(self.title),
                )
                .when_some(self.description, |el, desc| {
                    el.child(
                        div()
                            .text_size(map.font_size_sm)
                            .text_color(tok.icon_color)
                            .child(desc),
                    )
                })
                .when_some(self.action, |el, act| el.child(div().pt(map.size_xxs).child(act)))
        } else {
            v_flex()
                .w_full()
                .py(map.size_xl)
                .px(map.size)
                .items_center()
                .justify_center()
                .gap(map.size_xs)
                .child(
                    div()
                        .size(tok.icon_box_size)
                        .rounded(tok.border_radius)
                        .bg(tok.icon_box_bg)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(ms_icon(self.icon_name, 24.0).text_color(tok.icon_color)),
                )
                .child(
                    div()
                        .pt(map.size_xxs)
                        .text_size(map.font_size)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(tok.title_color)
                        .child(self.title),
                )
                .when_some(self.description, |el, desc| {
                    el.child(
                        div()
                            .text_size(map.font_size_sm)
                            .text_color(tok.desc_color)
                            .child(desc),
                    )
                })
                .when_some(self.action, |el, act| el.child(div().pt(map.size_xs).child(act)))
        }
    }
}
