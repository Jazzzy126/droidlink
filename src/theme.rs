//! Stitch Precision Technical Workbench dual-mode theme:
//! Deep Obsidian (dark) / Cool Slate (light) with Crisp Teal primary and Warm Amber secondary.
use gpui_kit::{
    App, Hsla, Rgba, Window, hsla,
    component::{ActiveTheme as _, Theme, ThemeMode},
};
use std::sync::LazyLock;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccentColor {
    Teal,
    Blue,
    Amber,
    Violet,
    Graphite,
}

impl AccentColor {
    pub const ALL: [Self; 5] = [
        Self::Teal,
        Self::Blue,
        Self::Amber,
        Self::Violet,
        Self::Graphite,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Teal => "teal",
            Self::Blue => "blue",
            Self::Amber => "amber",
            Self::Violet => "violet",
            Self::Graphite => "graphite",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Teal => "青绿",
            Self::Blue => "技术蓝",
            Self::Amber => "琥珀橙",
            Self::Violet => "紫罗兰",
            Self::Graphite => "石墨灰",
        }
    }

    pub fn parse(value: &str) -> Self {
        match value.trim() {
            "blue" => Self::Blue,
            "amber" => Self::Amber,
            "violet" => Self::Violet,
            "graphite" => Self::Graphite,
            _ => Self::Teal,
        }
    }

    pub fn index(self) -> usize {
        match self {
            Self::Teal => 0,
            Self::Blue => 1,
            Self::Amber => 2,
            Self::Violet => 3,
            Self::Graphite => 4,
        }
    }

    pub fn from_index(idx: usize) -> Self {
        match idx {
            1 => Self::Blue,
            2 => Self::Amber,
            3 => Self::Violet,
            4 => Self::Graphite,
            _ => Self::Teal,
        }
    }

    pub fn swatch_hex(self, dark: bool) -> u32 {
        match (dark, self) {
            (true, Self::Teal) => 0x4FDBC8,
            (false, Self::Teal) => 0x006B5F,
            (true, Self::Blue) => 0x60A5FA,
            (false, Self::Blue) => 0x1D4ED8,
            (true, Self::Amber) => 0xFBBF24,
            (false, Self::Amber) => 0x9A4400,
            (true, Self::Violet) => 0xC4B5FD,
            (false, Self::Violet) => 0x6D28D9,
            (true, Self::Graphite) => 0xD1D5DB,
            (false, Self::Graphite) => 0x374151,
        }
    }

    pub fn swatch_color(self, dark: bool) -> Hsla {
        c(self.swatch_hex(dark))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RadiusStyle {
    Sharp,
    Default,
    Rounded,
}

impl RadiusStyle {
    pub const ALL: [Self; 3] = [Self::Sharp, Self::Default, Self::Rounded];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Sharp => "sharp",
            Self::Default => "default",
            Self::Rounded => "rounded",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Sharp => "锐利",
            Self::Default => "默认",
            Self::Rounded => "圆润",
        }
    }

    pub fn parse(value: &str) -> Self {
        match value.trim() {
            "sharp" => Self::Sharp,
            "rounded" => Self::Rounded,
            _ => Self::Default,
        }
    }

    pub fn index(self) -> usize {
        match self {
            Self::Sharp => 0,
            Self::Default => 1,
            Self::Rounded => 2,
        }
    }

    pub fn from_index(idx: usize) -> Self {
        match idx {
            0 => Self::Sharp,
            2 => Self::Rounded,
            _ => Self::Default,
        }
    }

    pub fn factor(self) -> f32 {
        match self {
            Self::Sharp => 0.25,
            Self::Default => 1.0,
            Self::Rounded => 1.5,
        }
    }
}

static ACCENT_COLOR: AtomicU8 = AtomicU8::new(0);
static RADIUS_STYLE: AtomicU8 = AtomicU8::new(1);
static RAIL_EXPANDED: AtomicBool = AtomicBool::new(false);

pub fn init_design_prefs(accent: AccentColor, radius: RadiusStyle, rail_expanded: bool) {
    ACCENT_COLOR.store(accent.index() as u8, Ordering::Relaxed);
    RADIUS_STYLE.store(radius.index() as u8, Ordering::Relaxed);
    RAIL_EXPANDED.store(rail_expanded, Ordering::Relaxed);
}

pub fn current_accent() -> AccentColor {
    AccentColor::from_index(ACCENT_COLOR.load(Ordering::Relaxed) as usize)
}

pub fn current_radius_style() -> RadiusStyle {
    RadiusStyle::from_index(RADIUS_STYLE.load(Ordering::Relaxed) as usize)
}

pub fn radius_factor() -> f32 {
    current_radius_style().factor()
}

pub fn rail_expanded() -> bool {
    RAIL_EXPANDED.load(Ordering::Relaxed)
}

pub fn set_accent_color(accent: AccentColor, cx: &mut App) {
    ACCENT_COLOR.store(accent.index() as u8, Ordering::Relaxed);
    crate::prefs::update_prefs(|p| p.accent_color = accent.as_str().to_string());
    apply_wake_theme(cx);
    cx.refresh_windows();
}

pub fn set_radius_style(style: RadiusStyle, cx: &mut App) {
    RADIUS_STYLE.store(style.index() as u8, Ordering::Relaxed);
    crate::prefs::update_prefs(|p| p.radius_style = style.as_str().to_string());
    apply_wake_theme(cx);
    cx.refresh_windows();
}

pub fn set_rail_expanded(expanded: bool, cx: &mut App) {
    RAIL_EXPANDED.store(expanded, Ordering::Relaxed);
    crate::prefs::update_prefs(|p| p.rail_expanded = expanded);
    cx.refresh_windows();
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppearancePreference {
    System,
    Light,
    Dark,
}

impl AppearancePreference {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    pub fn parse(value: &str) -> Self {
        match value.trim() {
            "light" => Self::Light,
            "dark" => Self::Dark,
            _ => Self::System,
        }
    }

    pub fn index(self) -> usize {
        match self {
            Self::System => 0,
            Self::Light => 1,
            Self::Dark => 2,
        }
    }
}

pub fn current_preference() -> AppearancePreference {
    let prefs = crate::prefs::load_prefs();
    AppearancePreference::parse(&prefs.appearance)
}

pub fn apply_appearance(
    preference: AppearancePreference,
    window: Option<&mut Window>,
    cx: &mut App,
) {
    match preference {
        AppearancePreference::System => Theme::sync_system_appearance(window, cx),
        AppearancePreference::Light => Theme::change(ThemeMode::Light, window, cx),
        AppearancePreference::Dark => Theme::change(ThemeMode::Dark, window, cx),
    }
    apply_wake_theme(cx);
    cx.refresh_windows();
}

pub fn set_appearance(
    preference: AppearancePreference,
    window: Option<&mut Window>,
    cx: &mut App,
) {
    crate::prefs::update_prefs(|p| p.appearance = preference.as_str().to_string());
    apply_appearance(preference, window, cx);
}

fn c(hex: u32) -> Hsla {
    Rgba {
        r: ((hex >> 16) & 0xff) as f32 / 255.0,
        g: ((hex >> 8) & 0xff) as f32 / 255.0,
        b: (hex & 0xff) as f32 / 255.0,
        a: 1.0,
    }
    .into()
}

fn ca(hex: u32, a: f32) -> Hsla {
    let mut col = c(hex);
    col.a = a;
    col
}

/// Embed Stitch Google Fonts (excluding the large CJK font) and Material Symbols Outlined icon TTFs.
/// If a cached Noto Sans SC font exists on disk, load it immediately as well.
pub fn load_embedded_fonts(cx: &mut App) {
    use std::borrow::Cow;
    let fonts: Vec<Cow<'static, [u8]>> = vec![
        Cow::Borrowed(include_bytes!("../assets/fonts/RadioCanadaBig-Regular.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/RadioCanadaBig-Medium.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/RadioCanadaBig-SemiBold.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/RedHatText-SemiBold.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/RedHatText-Bold.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/RedHatMono-Regular.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/RedHatMono-Medium.ttf")),
        Cow::Borrowed(include_bytes!(
            "../assets/fonts/MaterialSymbolsOutlined-Regular.ttf"
        )),
        Cow::Borrowed(include_bytes!(
            "../assets/fonts/MaterialSymbolsOutlined-Filled.ttf"
        )),
    ];
    if let Err(err) = cx.text_system().add_fonts(fonts) {
        eprintln!("Failed to register embedded Stitch fonts: {err}");
    }
    if let Some(bytes) = crate::fonts::load_cached_cjk_font_bytes() {
        register_cjk_font_bytes(bytes, cx);
    }
}

/// Register downloaded Noto Sans SC font bytes dynamically and refresh all open windows.
pub fn register_cjk_font_bytes(bytes: Vec<u8>, cx: &mut App) {
    let fonts = vec![std::borrow::Cow::Owned(bytes)];
    if let Err(err) = cx.text_system().add_fonts(fonts) {
        eprintln!("Failed to register cached CJK font: {err}");
    }
    cx.refresh_windows();
}

/// Global UI font with Stitch `Radio Canada Big` primary family and explicit CJK fallbacks.
pub fn ui_font() -> gpui_kit::Font {
    gpui_kit::Font {
        family: "Radio Canada Big".into(),
        features: gpui_kit::FontFeatures::default(),
        fallbacks: Some(gpui_kit::FontFallbacks::from_fonts(vec![
            "Noto Sans SC".into(),
            "PingFang SC".into(),
            "Microsoft YaHei UI".into(),
            "Microsoft YaHei".into(),
        ])),
        weight: gpui_kit::FontWeight::NORMAL,
        style: gpui_kit::FontStyle::Normal,
    }
}

/// Headline font family matching Stitch `headline-*` tokens.
pub fn headline_font() -> &'static str {
    "Red Hat Text"
}

/// Monospace font family matching Stitch `mono-*` tokens for IDs, paths, flags, and telemetry.
pub fn mono_font() -> &'static str {
    "Red Hat Mono"
}

/// Icon font family matching Stitch Material Symbols Outlined.
pub fn icon_font() -> &'static str {
    "Material Symbols Outlined"
}

/// Subtle shadow ink for the active segment pill in light mode (dark mode is flat).
pub fn segment_shadow_color(dark: bool) -> Option<Hsla> {
    if dark {
        None
    } else {
        Some(hsla(0., 0., 0., 0.08))
    }
}

/// Complete Stitch Precision Technical Workbench semantic color palette.
#[derive(Clone, Copy)]
#[allow(dead_code)]
pub struct WorkbenchColors {
    pub surface: Hsla,
    pub surface_lowest: Hsla,
    pub surface_low: Hsla,
    pub surface_container: Hsla,
    pub surface_high: Hsla,
    pub surface_highest: Hsla,
    pub primary: Hsla,
    pub on_primary: Hsla,
    pub primary_container: Hsla,
    pub on_primary_container: Hsla,
    pub secondary: Hsla,
    pub on_secondary: Hsla,
    pub error: Hsla,
    pub on_error: Hsla,
    pub error_container: Hsla,
    pub on_error_container: Hsla,
    pub on_surface: Hsla,
    pub on_surface_variant: Hsla,
    pub outline: Hsla,
    pub outline_variant: Hsla,
    pub success: Hsla,
    pub warning: Hsla,
    pub info: Hsla,
    pub disabled: Hsla,
    pub on_disabled: Hsla,
}

pub fn workbench(dark: bool) -> WorkbenchColors {
    static DARK: LazyLock<[WorkbenchColors; 5]> = LazyLock::new(|| {
        [
            build_workbench_for(true, AccentColor::Teal),
            build_workbench_for(true, AccentColor::Blue),
            build_workbench_for(true, AccentColor::Amber),
            build_workbench_for(true, AccentColor::Violet),
            build_workbench_for(true, AccentColor::Graphite),
        ]
    });
    static LIGHT: LazyLock<[WorkbenchColors; 5]> = LazyLock::new(|| {
        [
            build_workbench_for(false, AccentColor::Teal),
            build_workbench_for(false, AccentColor::Blue),
            build_workbench_for(false, AccentColor::Amber),
            build_workbench_for(false, AccentColor::Violet),
            build_workbench_for(false, AccentColor::Graphite),
        ]
    });
    let idx = current_accent().index();
    if dark { DARK[idx] } else { LIGHT[idx] }
}

fn accent_palette(dark: bool, accent: AccentColor) -> (Hsla, Hsla, Hsla, Hsla) {
    let (primary, on_primary, container, on_container) = match (dark, accent) {
        (true, AccentColor::Teal) => (0x4FDBC8, 0x003731, 0x14B8A6, 0x00423B),
        (false, AccentColor::Teal) => (0x006B5F, 0xFFFFFF, 0x00574D, 0xFFFFFF),
        (true, AccentColor::Blue) => (0x60A5FA, 0x06152E, 0x4C93F8, 0x06152E),
        (false, AccentColor::Blue) => (0x1D4ED8, 0xFFFFFF, 0x1E40AF, 0xFFFFFF),
        (true, AccentColor::Amber) => (0xFBBF24, 0x2B1900, 0xF59E0B, 0x2B1900),
        (false, AccentColor::Amber) => (0x9A4400, 0xFFFFFF, 0x7C3600, 0xFFFFFF),
        (true, AccentColor::Violet) => (0xC4B5FD, 0x1E0D42, 0xA78BFA, 0x1E0D42),
        (false, AccentColor::Violet) => (0x6D28D9, 0xFFFFFF, 0x5B21B6, 0xFFFFFF),
        (true, AccentColor::Graphite) => (0xD1D5DB, 0x111827, 0x9CA3AF, 0x111827),
        (false, AccentColor::Graphite) => (0x374151, 0xFFFFFF, 0x1F2937, 0xFFFFFF),
    };
    (c(primary), c(on_primary), c(container), c(on_container))
}

fn build_workbench_for(dark: bool, accent: AccentColor) -> WorkbenchColors {
    let (primary, on_primary, primary_container, on_primary_container) =
        accent_palette(dark, accent);
    if dark {
        WorkbenchColors {
            surface: c(0x10141A),
            surface_lowest: c(0x0A0E14),
            surface_low: c(0x181C22),
            surface_container: c(0x1C2026),
            surface_high: c(0x262A31),
            surface_highest: c(0x31353C),
            primary,
            on_primary,
            primary_container,
            on_primary_container,
            secondary: c(0xFFB95F),
            on_secondary: c(0x472A00),
            error: c(0xFFB4AB),
            on_error: c(0x690005),
            error_container: c(0x93000A),
            on_error_container: c(0xFFDAD6),
            on_surface: c(0xDFE2EB),
            on_surface_variant: c(0xBBCAC6),
            outline: c(0x859490),
            outline_variant: c(0x3C4947),
            success: c(0x10B981),
            warning: c(0xF59E0B),
            info: c(0x38BDF8),
            disabled: c(0x2D3137),
            on_disabled: c(0x94989E),
        }
    } else {
        WorkbenchColors {
            surface: c(0xF8F9FF),
            surface_lowest: c(0xFFFFFF),
            surface_low: c(0xF1F3FC),
            surface_container: c(0xEBEEF7),
            surface_high: c(0xE5E8F1),
            surface_highest: c(0xDFE2EB),
            primary,
            on_primary,
            primary_container,
            on_primary_container,
            secondary: c(0x855300),
            on_secondary: c(0xFFFFFF),
            error: c(0xBA1A1A),
            on_error: c(0xFFFFFF),
            error_container: c(0xFFDAD6),
            on_error_container: c(0x93000A),
            on_surface: c(0x181C22),
            on_surface_variant: c(0x3C4947),
            outline: c(0x5A6664),
            outline_variant: c(0xBBCAC6),
            success: c(0x046C4E),
            warning: c(0x9A4400),
            info: c(0x0369A1),
            disabled: c(0xE5E8F1),
            on_disabled: c(0x556260),
        }
    }
}

pub fn apply_wake_theme(cx: &mut App) {
    let dark = cx.theme().mode.is_dark();
    let wb = workbench(dark);
    let theme = Theme::global_mut(cx);

    theme.background = wb.surface;
    theme.foreground = wb.on_surface;
    theme.border = wb.outline_variant;
    theme.ring = wb.primary;

    theme.sidebar = wb.surface_lowest;
    theme.sidebar_foreground = wb.on_surface_variant;
    theme.sidebar_border = wb.outline_variant;
    theme.sidebar_accent = wb.surface_high;
    theme.sidebar_accent_foreground = wb.primary;
    theme.sidebar_primary = wb.primary;
    theme.sidebar_primary_foreground = wb.on_primary;

    theme.colors.list = wb.surface_low;
    theme.list_hover = wb.surface_high;
    theme.list_active = wb.surface_container;
    theme.list_active_border = wb.primary;
    theme.list_even = wb.surface_low;
    theme.list_head = wb.surface_container;

    theme.muted = wb.surface_high;
    theme.muted_foreground = wb.on_surface_variant;
    theme.accent = wb.surface_high;
    theme.accent_foreground = wb.on_surface;

    theme.primary = wb.primary;
    theme.primary_hover = wb.primary_container;
    theme.primary_active = wb.primary_container;
    theme.primary_foreground = wb.on_primary;

    theme.secondary = wb.surface_high;
    theme.secondary_hover = wb.surface_highest;
    theme.secondary_active = wb.surface_highest;
    theme.secondary_foreground = wb.on_surface;

    theme.popover = wb.surface_container;
    theme.popover_foreground = wb.on_surface;
    theme.input = wb.outline_variant;
    theme.selection = ca(current_accent().swatch_hex(dark), 0.28);
    theme.caret = wb.primary;

    theme.title_bar = wb.surface_lowest;
    theme.title_bar_border = wb.outline_variant;

    theme.scrollbar_thumb = if dark { c(0x31353C) } else { c(0xBBCAC6) };
    theme.scrollbar_thumb_hover = if dark { c(0x454A54) } else { c(0x9BA9A5) };

    theme.link = wb.primary;
    theme.danger = wb.error;
    theme.danger_hover = wb.error;
    theme.danger_active = wb.error_container;
    theme.danger_foreground = wb.on_error;
    theme.success = wb.success;
    theme.success_foreground = if dark { c(0x00291B) } else { c(0xFFFFFF) };
    theme.warning = wb.warning;
    theme.warning_foreground = if dark { c(0x2A1700) } else { c(0xFFFFFF) };
    theme.overlay = if dark {
        ca(0x0A0E14, 0.80)
    } else {
        hsla(0., 0., 0., 0.45)
    };

    theme.tokens.primary = theme.primary.into();
    theme.font_family = "Radio Canada Big".into();
    theme.mono_font_family = "Red Hat Mono".into();
    theme.font_size = crate::ui::zpx(13.);
    theme.mono_font_size = crate::ui::zpx(12.);
    theme.radius = crate::ui::RADIUS_DEFAULT.get();
    theme.radius_lg = crate::ui::RADIUS_XL.get();
    theme.focus_ring = false;
    theme.shadow = true;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn relative_luminance(color: Hsla) -> f32 {
        let rgba: Rgba = color.into();
        let linear = |v: f32| {
            if v <= 0.03928 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(rgba.r) + 0.7152 * linear(rgba.g) + 0.0722 * linear(rgba.b)
    }

    fn contrast_ratio(fg: Hsla, bg: Hsla) -> f32 {
        let l1 = relative_luminance(fg);
        let l2 = relative_luminance(bg);
        let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
        (hi + 0.05) / (lo + 0.05)
    }

    fn assert_wcag_aa(mode: &str, wb: WorkbenchColors) {
        let pairs = [
            ("on_surface / surface", wb.on_surface, wb.surface),
            (
                "on_surface_variant / surface_low",
                wb.on_surface_variant,
                wb.surface_low,
            ),
            ("outline / surface_low", wb.outline, wb.surface_low),
            ("outline / surface_lowest", wb.outline, wb.surface_lowest),
            ("on_primary / primary", wb.on_primary, wb.primary),
            (
                "on_primary / primary_container",
                wb.on_primary,
                wb.primary_container,
            ),
            ("success / surface_low", wb.success, wb.surface_low),
            ("success / surface_high", wb.success, wb.surface_high),
            ("warning / surface_low", wb.warning, wb.surface_low),
            ("warning / surface_high", wb.warning, wb.surface_high),
            ("info / surface_low", wb.info, wb.surface_low),
            ("info / surface_lowest", wb.info, wb.surface_lowest),
            ("primary / surface_high", wb.primary, wb.surface_high),
            (
                "on_error_container / error_container",
                wb.on_error_container,
                wb.error_container,
            ),
            ("on_disabled / disabled", wb.on_disabled, wb.disabled),
        ];

        for (name, fg, bg) in pairs {
            let ratio = contrast_ratio(fg, bg);
            assert!(
                ratio >= 4.5,
                "[{mode}] {name} contrast ratio {ratio:.2}:1 is below WCAG AA 4.5:1"
            );
        }
    }

    #[test]
    fn dark_workbench_meets_wcag_aa_contrast() {
        for accent in AccentColor::ALL {
            assert_wcag_aa(
                &format!("dark/{}", accent.as_str()),
                build_workbench_for(true, accent),
            );
        }
    }

    #[test]
    fn light_workbench_meets_wcag_aa_contrast() {
        for accent in AccentColor::ALL {
            assert_wcag_aa(
                &format!("light/{}", accent.as_str()),
                build_workbench_for(false, accent),
            );
        }
    }
}
