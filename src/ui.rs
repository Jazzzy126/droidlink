//! Stitch Precision Technical Workbench typography, spacing, shell dimensions,
//! concentric radii, micro-components, and panel animation.
//! All UI sizes use `Zpx`/`zpx(...)` so dynamic zoom scales uniformly without rem drift.
use crate::theme;
use gpui_kit::{
    AbsoluteLength, AnyElement, App, BoxShadow, ClickEvent, DefiniteLength, ElementId, Entity,
    FontWeight, Hsla, InteractiveElement as _, IntoElement, KeyDownEvent, Length, MouseButton,
    ParentElement as _, Pixels, RenderOnce, StatefulInteractiveElement as _, Styled, Window,
    WindowControlArea, div, point, prelude::FluentBuilder as _, px, transparent_black,
    component::{
        Sizable as _, Theme, h_flex,
        input::{Input, InputState},
        spinner::Spinner,
    },
};
use std::ops::{Add, Mul, Neg, Sub};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

static REDUCED_MOTION: AtomicBool = AtomicBool::new(false);

pub fn init_reduced_motion(enabled: bool) {
    REDUCED_MOTION.store(enabled, Ordering::Relaxed);
}

pub fn reduced_motion() -> bool {
    REDUCED_MOTION.load(Ordering::Relaxed)
}

pub fn set_reduced_motion(enabled: bool, cx: &mut App) {
    if REDUCED_MOTION.swap(enabled, Ordering::Relaxed) == enabled {
        return;
    }
    crate::prefs::update_prefs(|p| p.reduced_motion = enabled);
    cx.refresh_windows();
}

pub fn format_shortcut_for_platform(win_shortcut: &str, is_macos: bool) -> String {
    if is_macos {
        win_shortcut
            .replace("Alt+Ctrl+", "⌥⌘")
            .replace("Ctrl+Alt+", "⌃⌥")
            .replace("Ctrl+Shift+", "⌘⇧")
            .replace("Ctrl+", "⌘")
    } else {
        win_shortcut.to_string()
    }
}

pub fn shortcut_label(win_shortcut: &str) -> String {
    format_shortcut_for_platform(win_shortcut, cfg!(target_os = "macos"))
}

pub fn is_activate_key(ev: &KeyDownEvent) -> bool {
    !ev.keystroke.modifiers.modified() && matches!(ev.keystroke.key.as_str(), "enter" | "space")
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zpx(pub f32);

pub fn zpx(value: f32) -> Pixels {
    px(value * crate::ui_zoom::factor())
}

impl Zpx {
    pub fn get(self) -> Pixels {
        zpx(self.0)
    }
}

impl From<Zpx> for Pixels {
    fn from(value: Zpx) -> Self {
        value.get()
    }
}

impl From<Zpx> for AbsoluteLength {
    fn from(value: Zpx) -> Self {
        value.get().into()
    }
}

impl From<Zpx> for DefiniteLength {
    fn from(value: Zpx) -> Self {
        value.get().into()
    }
}

impl From<Zpx> for Length {
    fn from(value: Zpx) -> Self {
        value.get().into()
    }
}

impl From<Zpx> for gpui_kit::component::Size {
    fn from(value: Zpx) -> Self {
        value.get().into()
    }
}

impl Mul<f32> for Zpx {
    type Output = Pixels;
    fn mul(self, rhs: f32) -> Pixels {
        self.get() * rhs
    }
}

impl Neg for Zpx {
    type Output = Pixels;
    fn neg(self) -> Pixels {
        -self.get()
    }
}

impl<T: Into<Pixels>> Add<T> for Zpx {
    type Output = Pixels;
    fn add(self, rhs: T) -> Pixels {
        self.get() + rhs.into()
    }
}

impl<T: Into<Pixels>> Sub<T> for Zpx {
    type Output = Pixels;
    fn sub(self, rhs: T) -> Pixels {
        self.get() - rhs.into()
    }
}

impl Add<Zpx> for Pixels {
    type Output = Pixels;
    fn add(self, rhs: Zpx) -> Pixels {
        self + rhs.get()
    }
}

impl Sub<Zpx> for Pixels {
    type Output = Pixels;
    fn sub(self, rhs: Zpx) -> Pixels {
        self - rhs.get()
    }
}

// ---------------- Typography Scale (Stitch) ----------------
#[allow(dead_code)]
pub const FONT_DISPLAY: Zpx = Zpx(28.);
pub const FONT_TITLE: Zpx = Zpx(20.);
pub const FONT_HEADING: Zpx = Zpx(16.);
pub const FONT_BODY: Zpx = Zpx(14.);
pub const FONT_ROW_TITLE: Zpx = Zpx(13.);
pub const FONT_CAPTION: Zpx = Zpx(12.);
pub const FONT_LABEL: Zpx = Zpx(12.);

// ---------------- 4px Spacing Grid ----------------
pub const SPACE_XS: Zpx = Zpx(4.);
pub const SPACE_SM: Zpx = Zpx(8.);
pub const SPACE_MD: Zpx = Zpx(12.);
pub const SPACE_LG: Zpx = Zpx(16.);
pub const SPACE_XL: Zpx = Zpx(24.);
pub const SPACE_XXL: Zpx = Zpx(32.);
pub const ICON_TEXT_GAP: Zpx = Zpx(6.);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rpx(pub f32);

impl Rpx {
    pub fn get(self) -> Pixels {
        px(self.0 * crate::ui_zoom::factor() * crate::theme::radius_factor())
    }
}

impl From<Rpx> for Pixels {
    fn from(value: Rpx) -> Self {
        value.get()
    }
}

impl From<Rpx> for AbsoluteLength {
    fn from(value: Rpx) -> Self {
        value.get().into()
    }
}

impl From<Rpx> for DefiniteLength {
    fn from(value: Rpx) -> Self {
        value.get().into()
    }
}

impl From<Rpx> for Length {
    fn from(value: Rpx) -> Self {
        value.get().into()
    }
}

// ---------------- Concentric Radii ----------------
#[allow(dead_code)]
pub const RADIUS_SM: Rpx = Rpx(2.);
pub const RADIUS_DEFAULT: Rpx = Rpx(4.);
pub const RADIUS_MD: Rpx = Rpx(6.);
pub const RADIUS_LG: Rpx = Rpx(8.);
pub const RADIUS_XL: Rpx = Rpx(12.);
pub const RADIUS_2XL: Rpx = Rpx(16.);
#[allow(dead_code)]
pub const RADIUS_3XL: Rpx = Rpx(20.);

// ---------------- Shell Dimensions (Stitch) ----------------
pub const BAND_HEIGHT: Zpx = Zpx(48.);
pub const SUBHEADER_HEIGHT: Zpx = Zpx(44.);
pub const RAIL_WIDTH: Zpx = Zpx(56.);
pub const RAIL_WIDTH_EXPANDED: Zpx = Zpx(152.);
pub const RAIL_BTN: Zpx = Zpx(40.);
pub const LIST_WIDTH: Zpx = Zpx(256.);
pub const LIST_WIDTH_WIRELESS: Zpx = Zpx(288.);
pub const LIST_WIDTH_NARROW: Zpx = Zpx(240.);
pub const INSPECTOR_WIDTH: Zpx = Zpx(288.);
pub const NARROW_WINDOW: f32 = 1040.;
pub const DOCK_MIN_READER: f32 = 695.;
pub const CONTENT_MAX_W: Zpx = Zpx(768.);
pub const CONTENT_MAX_W_NARROW: Zpx = Zpx(672.);

// ---------------- Segmented Shadow ----------------
pub fn segment_on_shadow(dark: bool) -> Vec<BoxShadow> {
    let Some(color) = theme::segment_shadow_color(dark) else {
        return Vec::new();
    };
    vec![BoxShadow {
        color,
        offset: point(px(0.), zpx(1.)),
        blur_radius: zpx(2.),
        spread_radius: px(0.),
        inset: false,
    }]
}

// ---------------- Focus Ring Shadow ----------------
pub fn focus_ring_shadow(_ring: Hsla) -> Vec<BoxShadow> {
    Vec::new()
}

pub fn keyed_focus(
    key: impl Into<ElementId>,
    tab_stop: bool,
    window: &mut Window,
    cx: &mut App,
) -> (gpui_kit::FocusHandle, bool) {
    let handle = window.use_keyed_state(key.into(), cx, |_, cx| {
        cx.focus_handle().tab_stop(tab_stop)
    });
    let fh = handle.read(cx).clone();
    let focused = tab_stop && fh.is_focused(window);
    (fh, focused)
}

// ---------------- Material Symbols Outlined Icon Helpers ----------------
pub fn ms_icon(name: &'static str, size_px: f32) -> gpui_kit::Div {
    div()
        .font_family(theme::icon_font())
        .font_weight(FontWeight::NORMAL)
        .text_size(zpx(size_px))
        .line_height(zpx(size_px))
        .flex_shrink_0()
        .child(name)
}

pub fn ms_icon_filled(name: &'static str, size_px: f32) -> gpui_kit::Div {
    div()
        .font_family(theme::icon_font())
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(zpx(size_px))
        .line_height(zpx(size_px))
        .flex_shrink_0()
        .child(name)
}

// ---------------- Stitch Compact Button (36px / 32px, 4px radius) ----------------
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub enum WakeBtnStyle {
    Subtle,
    Ghost,
    Primary,
    Danger,
    DangerSolid,
}

pub fn wake_btn(
    id: impl Into<ElementId>,
    icon_name: Option<&'static str>,
    label: impl Into<String>,
    style: WakeBtnStyle,
    disabled: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    theme: &Theme,
) -> AnyElement {
    wake_btn_inner(id, icon_name, label, style, disabled, false, on_click, theme)
}

pub fn wake_btn_compact(
    id: impl Into<ElementId>,
    icon_name: Option<&'static str>,
    label: impl Into<String>,
    style: WakeBtnStyle,
    disabled: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    theme: &Theme,
) -> AnyElement {
    wake_btn_inner(id, icon_name, label, style, disabled, true, on_click, theme)
}

#[allow(clippy::too_many_arguments)]
fn wake_btn_inner(
    id: impl Into<ElementId>,
    icon_name: Option<&'static str>,
    label: impl Into<String>,
    style: WakeBtnStyle,
    disabled: bool,
    compact: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    theme: &Theme,
) -> AnyElement {
    let wb = theme::workbench(theme.mode.is_dark());
    let ring = theme.ring;
    let id = id.into();
    let label = label.into();
    WakeButton {
        id,
        icon_name,
        label,
        style,
        disabled,
        compact,
        wb,
        ring,
        on_click: Rc::new(on_click),
    }
    .into_any_element()
}

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
type ToggleHandler = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

#[derive(IntoElement)]
struct WakeButton {
    id: ElementId,
    icon_name: Option<&'static str>,
    label: String,
    style: WakeBtnStyle,
    disabled: bool,
    compact: bool,
    wb: theme::WorkbenchColors,
    ring: Hsla,
    on_click: ClickHandler,
}

impl RenderOnce for WakeButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let disabled = self.disabled;
        let focus_key = ElementId::Name(format!("wake-btn-focus:{:?}", self.id).into());
        let focus_handle =
            window.use_keyed_state(focus_key, cx, |_, cx| cx.focus_handle().tab_stop(!disabled));
        let fh = focus_handle.read(cx).clone();
        let focused = !disabled && fh.is_focused(window);
        let wb = self.wb;

        let (bg, fg, border, hover_bg, hover_fg, hover_opacity) = if disabled {
            (
                wb.disabled,
                wb.on_disabled,
                None,
                wb.disabled,
                wb.on_disabled,
                1.0,
            )
        } else {
            match self.style {
                WakeBtnStyle::Subtle => (
                    wb.surface_high,
                    wb.on_surface,
                    Some(wb.outline_variant),
                    wb.surface_highest,
                    wb.on_surface,
                    1.0,
                ),
                WakeBtnStyle::Ghost => (
                    transparent_black(),
                    wb.on_surface_variant,
                    None,
                    wb.surface_high,
                    wb.on_surface,
                    1.0,
                ),
                WakeBtnStyle::Primary => (
                    wb.primary,
                    wb.on_primary,
                    None,
                    wb.primary_container,
                    wb.on_primary,
                    1.0,
                ),
                WakeBtnStyle::Danger | WakeBtnStyle::DangerSolid => (
                    wb.error_container,
                    wb.on_error_container,
                    Some(wb.error),
                    wb.error_container,
                    wb.on_error_container,
                    0.90,
                ),
            }
        };

        let on_click = self.on_click;
        let on_click_key = on_click.clone();
        let ring = self.ring;

        h_flex()
            .id(self.id)
            .track_focus(&fh)
            .h(zpx(32.))
            .px(if self.compact { SPACE_MD } else { Zpx(14.) })
            .flex_shrink_0()
            .rounded(RADIUS_MD)
            .bg(bg)
            .text_color(fg)
            .when_some(border, |el, b| el.border_1().border_color(b))
            .when(focused, |el| el.shadow(focus_ring_shadow(ring)))
            .items_center()
            .justify_center()
            .gap(if self.compact {
                SPACE_XS
            } else {
                ICON_TEXT_GAP
            })
            .text_size(FONT_ROW_TITLE)
            .font_weight(FontWeight::MEDIUM)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .when(!disabled, |el| {
                el.hover(move |s| s.bg(hover_bg).text_color(hover_fg).opacity(hover_opacity))
                    .active(|s| s.opacity(0.82))
                    .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                        if is_activate_key(ev) {
                            cx.stop_propagation();
                            on_click_key(&ClickEvent::default(), window, cx);
                        }
                    })
                    .on_click(move |ev, window, cx| {
                        cx.stop_propagation();
                        on_click(ev, window, cx);
                    })
            })
            .children(self.icon_name.map(|ic| ms_icon(ic, 16.)))
            .child(self.label)
    }
}

#[allow(clippy::too_many_arguments)]
pub fn wake_btn_loading(
    id: impl Into<ElementId>,
    icon_name: Option<&'static str>,
    label: impl Into<String>,
    style: WakeBtnStyle,
    loading: bool,
    disabled: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    theme: &Theme,
) -> AnyElement {
    if !loading {
        return wake_btn(id, icon_name, label, style, disabled, on_click, theme);
    }
    let wb = theme::workbench(theme.mode.is_dark());
    let label = label.into();
    let (bg, fg, border) = match style {
        WakeBtnStyle::Primary => (wb.primary, wb.on_primary, None),
        WakeBtnStyle::Danger | WakeBtnStyle::DangerSolid => {
            (wb.error_container, wb.on_error_container, Some(wb.error))
        }
        _ => (wb.surface_high, wb.on_surface, Some(wb.outline_variant)),
    };
    h_flex()
        .id(id.into())
        .h(zpx(32.))
        .px(zpx(14.))
        .flex_shrink_0()
        .rounded(RADIUS_MD)
        .bg(bg)
        .text_color(fg)
        .when_some(border, |el, b| el.border_1().border_color(b))
        .opacity(0.80)
        .items_center()
        .justify_center()
        .gap(zpx(6.))
        .text_size(FONT_ROW_TITLE)
        .font_weight(FontWeight::MEDIUM)
        .child(Spinner::new().with_size(zpx(14.)).color(fg))
        .child(label)
        .into_any_element()
}

// ---------------- Stitch Text Input (32px / 28px, matching buttons) ----------------
pub fn wake_input(state: &Entity<InputState>) -> Input {
    Styled::h(Input::new(state), zpx(32.))
        .px(SPACE_MD)
        .py(zpx(0.))
        .text_size(FONT_ROW_TITLE)
        .rounded(RADIUS_MD)
}

pub fn wake_input_sm(state: &Entity<InputState>) -> Input {
    Styled::h(Input::new(state).small(), zpx(28.))
        .px(SPACE_SM)
        .py(zpx(0.))
        .text_size(FONT_CAPTION)
        .rounded(RADIUS_MD)
}

// ---------------- Stitch Chip Button ----------------
pub fn chip_btn(
    id: impl Into<ElementId>,
    label: impl Into<String>,
    active: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    theme: &Theme,
) -> AnyElement {
    let wb = theme::workbench(theme.mode.is_dark());
    ChipButton {
        id: id.into(),
        label: label.into(),
        active,
        wb,
        ring: theme.ring,
        on_click: Rc::new(on_click),
    }
    .into_any_element()
}

#[derive(IntoElement)]
struct ChipButton {
    id: ElementId,
    label: String,
    active: bool,
    wb: theme::WorkbenchColors,
    ring: Hsla,
    on_click: ClickHandler,
}

impl RenderOnce for ChipButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus_key = ElementId::Name(format!("chip-focus:{:?}", self.id).into());
        let focus_handle =
            window.use_keyed_state(focus_key, cx, |_, cx| cx.focus_handle().tab_stop(true));
        let fh = focus_handle.read(cx).clone();
        let focused = fh.is_focused(window);
        let wb = self.wb;
        let on_click = self.on_click;
        let on_click_key = on_click.clone();
        let ring = self.ring;

        div()
            .id(self.id)
            .track_focus(&fh)
            .h(zpx(28.))
            .px(SPACE_MD)
            .flex_shrink_0()
            .rounded(RADIUS_MD)
            .flex()
            .items_center()
            .justify_center()
            .text_size(FONT_CAPTION)
            .when(focused, |el| el.shadow(focus_ring_shadow(ring)))
            .map(|el| {
                if self.active {
                    el.bg(wb.primary)
                        .text_color(wb.on_primary)
                        .font_weight(FontWeight::SEMIBOLD)
                } else {
                    el.bg(wb.surface_high)
                        .border_1()
                        .border_color(wb.outline_variant)
                        .text_color(wb.on_surface)
                        .hover(move |s| s.bg(wb.surface_highest))
                }
            })
            .active(|s| s.opacity(0.85))
            .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                if is_activate_key(ev) {
                    cx.stop_propagation();
                    on_click_key(&ClickEvent::default(), window, cx);
                }
            })
            .on_click(move |ev, window, cx| {
                cx.stop_propagation();
                on_click(ev, window, cx);
            })
            .child(self.label)
    }
}

// ---------------- Stitch Keycap Badge (<kbd>) ----------------
pub fn kbd_badge(text: impl Into<String>, accent_primary: bool, theme: &Theme) -> AnyElement {
    let wb = theme::workbench(theme.mode.is_dark());
    div()
        .px(zpx(6.))
        .py(zpx(2.))
        .flex_shrink_0()
        .rounded(RADIUS_DEFAULT)
        .bg(wb.surface_high)
        .font_family(theme::mono_font())
        .text_size(FONT_LABEL)
        .text_color(if accent_primary {
            wb.primary
        } else {
            wb.on_surface_variant
        })
        .child(text.into())
        .into_any_element()
}

// ---------------- Stitch Custom 44x24 Toggle Switch ----------------
pub fn wb_switch(
    id: impl Into<ElementId>,
    checked: bool,
    on_toggle: impl Fn(&bool, &mut Window, &mut App) + 'static,
    theme: &Theme,
) -> AnyElement {
    wb_switch_inner(id, checked, false, on_toggle, theme)
}

pub fn wb_switch_disabled(
    id: impl Into<ElementId>,
    checked: bool,
    disabled: bool,
    on_toggle: impl Fn(&bool, &mut Window, &mut App) + 'static,
    theme: &Theme,
) -> AnyElement {
    wb_switch_inner(id, checked, disabled, on_toggle, theme)
}

fn wb_switch_inner(
    id: impl Into<ElementId>,
    checked: bool,
    disabled: bool,
    on_toggle: impl Fn(&bool, &mut Window, &mut App) + 'static,
    theme: &Theme,
) -> AnyElement {
    let wb = theme::workbench(theme.mode.is_dark());
    WbSwitch {
        id: id.into(),
        checked,
        disabled,
        wb,
        ring: theme.ring,
        on_toggle: Rc::new(on_toggle),
    }
    .into_any_element()
}

#[derive(IntoElement)]
struct WbSwitch {
    id: ElementId,
    checked: bool,
    disabled: bool,
    wb: theme::WorkbenchColors,
    ring: Hsla,
    on_toggle: ToggleHandler,
}

impl RenderOnce for WbSwitch {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let disabled = self.disabled;
        let focus_key = ElementId::Name(format!("switch-focus:{:?}", self.id).into());
        let focus_handle =
            window.use_keyed_state(focus_key, cx, |_, cx| cx.focus_handle().tab_stop(!disabled));
        let fh = focus_handle.read(cx).clone();
        let focused = !disabled && fh.is_focused(window);
        let wb = self.wb;
        let checked = self.checked;
        let on_toggle = self.on_toggle;
        let on_toggle_key = on_toggle.clone();
        let ring = self.ring;

        div()
            .id(self.id)
            .track_focus(&fh)
            .w(zpx(44.))
            .h(zpx(24.))
            .px(zpx(4.))
            .flex_shrink_0()
            .rounded_full()
            .flex()
            .items_center()
            .when(disabled, |el| el.opacity(0.45))
            .when(focused, |el| el.shadow(focus_ring_shadow(ring)))
            .map(|el| {
                if checked {
                    el.bg(wb.primary).justify_end().when(!disabled, |el| {
                        el.hover(|s| s.opacity(0.9)).active(|s| s.opacity(0.82))
                    })
                } else {
                    el.bg(wb.surface_highest)
                        .border_1()
                        .border_color(wb.outline_variant)
                        .justify_start()
                        .when(!disabled, |el| {
                            el.hover(move |s| s.border_color(wb.primary))
                                .active(|s| s.opacity(0.85))
                        })
                }
            })
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .when(!disabled, |el| {
                el.on_key_down(move |ev: &KeyDownEvent, window, cx| {
                    if is_activate_key(ev) {
                        cx.stop_propagation();
                        let next = !checked;
                        on_toggle_key(&next, window, cx);
                    }
                })
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    let next = !checked;
                    on_toggle(&next, window, cx);
                })
            })
            .child(
                div()
                    .size(zpx(16.))
                    .rounded_full()
                    .bg(if checked {
                        wb.on_primary
                    } else {
                        wb.on_surface_variant
                    }),
            )
    }
}

// ---------------- Stitch Extra-Compact Button (28px / 24px) ----------------
#[allow(clippy::too_many_arguments)]
pub fn wake_btn_xs(
    id: impl Into<ElementId>,
    icon_name: Option<&'static str>,
    label: impl Into<String>,
    style: WakeBtnStyle,
    height_px: f32,
    with_border: bool,
    disabled: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    theme: &Theme,
) -> AnyElement {
    let wb = theme::workbench(theme.mode.is_dark());
    WakeButtonXs {
        id: id.into(),
        icon_name,
        label: label.into(),
        style,
        height_px,
        with_border,
        disabled,
        wb,
        ring: theme.ring,
        on_click: Rc::new(on_click),
    }
    .into_any_element()
}

#[derive(IntoElement)]
struct WakeButtonXs {
    id: ElementId,
    icon_name: Option<&'static str>,
    label: String,
    style: WakeBtnStyle,
    height_px: f32,
    with_border: bool,
    disabled: bool,
    wb: theme::WorkbenchColors,
    ring: Hsla,
    on_click: ClickHandler,
}

impl RenderOnce for WakeButtonXs {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let disabled = self.disabled;
        let focus_key = ElementId::Name(format!("wake-btn-xs-focus:{:?}", self.id).into());
        let focus_handle =
            window.use_keyed_state(focus_key, cx, |_, cx| cx.focus_handle().tab_stop(!disabled));
        let fh = focus_handle.read(cx).clone();
        let focused = !disabled && fh.is_focused(window);
        let wb = self.wb;

        let (bg, fg, border, hover_bg, hover_fg) = if disabled {
            (
                wb.disabled,
                wb.on_disabled,
                None,
                wb.disabled,
                wb.on_disabled,
            )
        } else {
            match self.style {
                WakeBtnStyle::Subtle => (
                    wb.surface_high,
                    wb.on_surface,
                    self.with_border.then_some(wb.outline_variant),
                    wb.surface_highest,
                    wb.on_surface,
                ),
                WakeBtnStyle::Ghost => (
                    transparent_black(),
                    wb.on_surface_variant,
                    None,
                    wb.surface_high,
                    wb.on_surface,
                ),
                WakeBtnStyle::Primary => (
                    wb.primary,
                    wb.on_primary,
                    None,
                    wb.primary_container,
                    wb.on_primary,
                ),
                WakeBtnStyle::Danger | WakeBtnStyle::DangerSolid => (
                    wb.error_container,
                    wb.on_error_container,
                    self.with_border.then_some(wb.error),
                    wb.error_container,
                    wb.on_error_container,
                ),
            }
        };

        let on_click = self.on_click;
        let on_click_key = on_click.clone();
        let ring = self.ring;
        let h = self.height_px;

        h_flex()
            .id(self.id)
            .track_focus(&fh)
            .h(zpx(h))
            .px(if h <= 24. { SPACE_SM } else { SPACE_MD })
            .flex_shrink_0()
            .rounded(RADIUS_MD)
            .bg(bg)
            .text_color(fg)
            .when_some(border, |el, b| el.border_1().border_color(b))
            .when(focused, |el| el.shadow(focus_ring_shadow(ring)))
            .items_center()
            .justify_center()
            .gap(SPACE_XS)
            .text_size(FONT_CAPTION)
            .font_weight(FontWeight::MEDIUM)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .when(!disabled, |el| {
                el.hover(move |s| s.bg(hover_bg).text_color(hover_fg).opacity(0.92))
                    .active(|s| s.opacity(0.82))
                    .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                        if is_activate_key(ev) {
                            cx.stop_propagation();
                            on_click_key(&ClickEvent::default(), window, cx);
                        }
                    })
                    .on_click(move |ev, window, cx| {
                        cx.stop_propagation();
                        on_click(ev, window, cx);
                    })
            })
            .children(self.icon_name.map(|ic| ms_icon(ic, if h <= 24. { 14. } else { 16. })))
            .child(self.label)
    }
}

// ---------------- Stitch Status Pill ----------------
pub fn status_pill(text: impl Into<String>, color: Hsla, theme: &Theme) -> AnyElement {
    let wb = theme::workbench(theme.mode.is_dark());
    div()
        .px(SPACE_SM)
        .py(zpx(2.))
        .flex_shrink_0()
        .rounded_full()
        .bg(wb.surface_high)
        .text_size(FONT_LABEL)
        .font_weight(FontWeight::MEDIUM)
        .text_color(color)
        .child(text.into())
        .into_any_element()
}

// ---------------- Native Windows/Linux Window Controls (28x28) ----------------
pub fn render_window_controls(window: &Window, theme: &Theme) -> AnyElement {
    if cfg!(target_os = "macos") {
        return div().into_any_element();
    }

    let wb = theme::workbench(theme.mode.is_dark());
    let muted_fg = wb.on_surface_variant;
    let fg = wb.on_surface;
    let hover = wb.surface_high;
    let err_bg = wb.error_container;
    let err_fg = wb.on_error_container;
    let maximized = window.is_maximized();

    let ctrl_btn = |id: &'static str,
                    icon_name: &'static str,
                    tip: &'static str,
                    area: WindowControlArea,
                    is_close: bool| {
        div()
            .id(id)
            .size(zpx(28.))
            .flex_shrink_0()
            .rounded(RADIUS_MD)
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
            .child(ms_icon(icon_name, 16.))
    };

    h_flex()
        .flex_shrink_0()
        .items_center()
        .gap(SPACE_XS)
        .child(ctrl_btn(
            "wc-min",
            "remove",
            "最小化",
            WindowControlArea::Min,
            false,
        ))
        .child(ctrl_btn(
            "wc-max",
            if maximized { "filter_none" } else { "crop_square" },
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

// ---------------- Panel Animation (200ms cubic ease-out) ----------------
const PANEL_ANIM_DURATION: Duration = Duration::from_millis(200);

#[derive(Clone, Copy, Debug)]
pub struct PanelAnim {
    start: Instant,
    from: f32,
    to: f32,
}

impl PanelAnim {
    pub fn new(from: f32, to: f32) -> Self {
        Self {
            start: Instant::now(),
            from,
            to,
        }
    }

    pub fn sample_at(&self, elapsed: Duration) -> (f32, bool) {
        let t = (elapsed.as_secs_f32() / PANEL_ANIM_DURATION.as_secs_f32()).clamp(0., 1.);
        let eased = 1. - (1. - t).powi(3);
        (self.from + (self.to - self.from) * eased, t >= 1.)
    }

    pub fn sample(&self) -> (f32, bool) {
        if reduced_motion() {
            return (self.to, true);
        }
        self.sample_at(self.start.elapsed())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panel_anim_interpolates_with_cubic_ease_out() {
        let anim = PanelAnim::new(0., 100.);
        let (start, done0) = anim.sample_at(Duration::from_millis(0));
        let (mid, done_mid) = anim.sample_at(Duration::from_millis(100));
        let (end, done_end) = anim.sample_at(Duration::from_millis(200));
        assert!((start - 0.).abs() < 0.01);
        assert!(!done0);
        // 1 - (1 - 0.5)^3 = 0.875
        assert!((mid - 87.5).abs() < 0.1);
        assert!(!done_mid);
        assert!((end - 100.).abs() < 0.01);
        assert!(done_end);
    }

    #[test]
    fn format_shortcut_adapts_for_macos_and_windows() {
        assert_eq!(format_shortcut_for_platform("Ctrl+K", true), "⌘K");
        assert_eq!(format_shortcut_for_platform("Ctrl+\\", true), "⌘\\");
        assert_eq!(format_shortcut_for_platform("Alt+Ctrl+B", true), "⌥⌘B");
        assert_eq!(format_shortcut_for_platform("Ctrl+Shift+S", true), "⌘⇧S");
        assert_eq!(format_shortcut_for_platform("Ctrl+K", false), "Ctrl+K");
        assert_eq!(
            format_shortcut_for_platform("Alt+Ctrl+B", false),
            "Alt+Ctrl+B"
        );
    }
}
