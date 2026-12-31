use gpui_kit::App;
use std::sync::atomic::{AtomicU16, Ordering};

pub const PRESETS: [u16; 5] = [90, 100, 110, 125, 150];

static ZOOM_PERCENT: AtomicU16 = AtomicU16::new(100);

pub fn init(percent: u16) {
    ZOOM_PERCENT.store(snap_preset(percent), Ordering::Relaxed);
}

pub fn percent() -> u16 {
    ZOOM_PERCENT.load(Ordering::Relaxed)
}

pub fn factor() -> f32 {
    percent() as f32 / 100.0
}

pub fn snap_preset(value: u16) -> u16 {
    PRESETS
        .iter()
        .copied()
        .min_by_key(|p| p.abs_diff(value))
        .unwrap_or(100)
}

pub fn set_percent(value: u16, cx: &mut App) {
    let snapped = snap_preset(value);
    if ZOOM_PERCENT.swap(snapped, Ordering::Relaxed) == snapped {
        return;
    }
    crate::prefs::update_prefs(|p| p.ui_zoom = snapped);
    crate::theme::apply_wake_theme(cx);
    cx.refresh_windows();
}

pub fn step_in(cx: &mut App) {
    let cur = percent();
    if let Some(&next) = PRESETS.iter().find(|&&p| p > cur) {
        set_percent(next, cx);
    }
}

pub fn step_out(cx: &mut App) {
    let cur = percent();
    if let Some(&prev) = PRESETS.iter().rev().find(|&&p| p < cur) {
        set_percent(prev, cx);
    }
}

pub fn reset(cx: &mut App) {
    set_percent(100, cx);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snap_preset_rounds_to_nearest_valid_step() {
        assert_eq!(snap_preset(50), 90);
        assert_eq!(snap_preset(94), 90);
        assert_eq!(snap_preset(96), 100);
        assert_eq!(snap_preset(115), 110);
        assert_eq!(snap_preset(130), 125);
        assert_eq!(snap_preset(200), 150);
    }
}
