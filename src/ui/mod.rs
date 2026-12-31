//! Ant Design v5/v6 组件库（GPUI 原生实现）。
//! 所有组件均通过 `cx.ant_theme()` 读取四层 Design Token，并支持 `.with_token(...)` 局部覆写。

pub mod button;
pub mod empty;
pub mod input;
pub mod segmented;
pub mod select;
pub mod switch;
pub mod tag;
pub mod window_controls;

pub use button::{AntButton, ButtonSize, ButtonVariant};
pub use empty::AntEmpty;
pub use input::ant_input;
pub use segmented::AntSegmented;
pub use select::{AntSelect, SelectOption};
pub use switch::AntSwitch;
pub use tag::{AntChip, AntKbd, AntTag, TagColor};
pub use window_controls::render_window_controls;

use crate::theme;
use gpui_kit::{
    AbsoluteLength, App, BoxShadow, DefiniteLength, ElementId, FontWeight, Hsla, KeyDownEvent,
    Length, ParentElement as _, Pixels, Styled as _, Window, div, px,
};
use std::ops::{Add, Mul, Neg, Sub};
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

// ---------------- Layout Thresholds ----------------
pub const NARROW_WINDOW: f32 = 1040.0;
pub const DOCK_MIN_READER: f32 = 695.0;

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
