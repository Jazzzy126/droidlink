//! Ant Design v5/v6 Design Token 主题系统。
//! 架构：SeedToken -> MapToken -> AliasToken -> ComponentTokens，挂载为 GPUI Global (`AntTheme`)
//! 并同步映射至 `gpui_kit::component::Theme`。

pub mod algorithm;
pub mod tokens;

pub use algorithm::{
    derive_alias_token, derive_component_tokens, derive_map_token, generate_palette, hex_alpha,
};
#[cfg(test)]
pub use algorithm::{contrast_ratio, hex_to_hsla};
pub use tokens::{
    AliasToken, ButtonToken, ComponentTokens, EmptyToken, MapToken,
    SeedToken, SegmentedToken, SelectToken, SwitchToken, TagToken,
};

use gpui_kit::{
    App, Global, Hsla, Window, hsla,
    component::{ActiveTheme as _, Theme, ThemeMode},
};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

/// Ant Design 全局主题状态，挂载于 GPUI `Global`。
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct AntTheme {
    pub dark: bool,
    pub seed: SeedToken,
    pub map: MapToken,
    pub alias: AliasToken,
    pub components: ComponentTokens,
}

impl Global for AntTheme {}

impl AntTheme {
    pub fn from_seed(seed: SeedToken) -> Self {
        let map = derive_map_token(&seed);
        let alias = derive_alias_token(&seed, &map);
        let components = derive_component_tokens(&seed, &map, &alias);
        Self {
            dark: seed.dark,
            seed,
            map,
            alias,
            components,
        }
    }
}

/// 便捷读取当前 `AntTheme` 的扩展 trait。
pub trait ActiveAntTheme {
    fn ant_theme(&self) -> &AntTheme;
}

impl ActiveAntTheme for App {
    fn ant_theme(&self) -> &AntTheme {
        self.global::<AntTheme>()
    }
}

/// Ant Design 预设主题色（默认 Blue `#1677FF`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccentColor {
    Blue,
    Teal,
    Amber,
    Violet,
    Graphite,
}

impl AccentColor {
    pub const ALL: [Self; 5] = [
        Self::Blue,
        Self::Teal,
        Self::Amber,
        Self::Violet,
        Self::Graphite,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Blue => "blue",
            Self::Teal => "teal",
            Self::Amber => "amber",
            Self::Violet => "violet",
            Self::Graphite => "graphite",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Blue => "拂晓蓝",
            Self::Teal => "明青",
            Self::Amber => "金盏黄",
            Self::Violet => "酱紫",
            Self::Graphite => "石墨灰",
        }
    }

    pub fn parse(value: &str) -> Self {
        match value.trim() {
            "teal" => Self::Teal,
            "amber" => Self::Amber,
            "violet" => Self::Violet,
            "graphite" => Self::Graphite,
            _ => Self::Blue,
        }
    }

    pub fn index(self) -> usize {
        match self {
            Self::Blue => 0,
            Self::Teal => 1,
            Self::Amber => 2,
            Self::Violet => 3,
            Self::Graphite => 4,
        }
    }

    pub fn from_index(idx: usize) -> Self {
        match idx {
            1 => Self::Teal,
            2 => Self::Amber,
            3 => Self::Violet,
            4 => Self::Graphite,
            _ => Self::Blue,
        }
    }

    pub fn primary_hex(self) -> u32 {
        match self {
            Self::Blue => 0x1677FF,
            Self::Teal => 0x13C2C2,
            Self::Amber => 0xFAAD14,
            Self::Violet => 0x722ED1,
            Self::Graphite => 0x595959,
        }
    }

    pub fn swatch_color(self, dark: bool) -> Hsla {
        let palette = generate_palette(self.primary_hex(), dark);
        palette[5]
    }
}

/// Ant Design 圆角风格 Seed 预设。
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

    pub fn base_radius(self) -> f32 {
        match self {
            Self::Sharp => 2.0,
            Self::Default => 6.0,
            Self::Rounded => 10.0,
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

pub fn rail_expanded() -> bool {
    RAIL_EXPANDED.load(Ordering::Relaxed)
}

pub fn set_accent_color(accent: AccentColor, cx: &mut App) {
    ACCENT_COLOR.store(accent.index() as u8, Ordering::Relaxed);
    crate::prefs::update_prefs(|p| p.accent_color = accent.as_str().to_string());
    apply_theme(cx);
    cx.refresh_windows();
}

pub fn set_radius_style(style: RadiusStyle, cx: &mut App) {
    RADIUS_STYLE.store(style.index() as u8, Ordering::Relaxed);
    crate::prefs::update_prefs(|p| p.radius_style = style.as_str().to_string());
    apply_theme(cx);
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
    apply_theme(cx);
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

/// Embed bundled fonts and Material Symbols Outlined icon TTFs.
pub fn load_embedded_fonts(cx: &mut App) {
    use std::borrow::Cow;
    let fonts: Vec<Cow<'static, [u8]>> = vec![
        Cow::Borrowed(include_bytes!(
            "../../assets/fonts/RadioCanadaBig-Regular.ttf"
        )),
        Cow::Borrowed(include_bytes!(
            "../../assets/fonts/RadioCanadaBig-Medium.ttf"
        )),
        Cow::Borrowed(include_bytes!(
            "../../assets/fonts/RadioCanadaBig-SemiBold.ttf"
        )),
        Cow::Borrowed(include_bytes!(
            "../../assets/fonts/RedHatText-SemiBold.ttf"
        )),
        Cow::Borrowed(include_bytes!("../../assets/fonts/RedHatText-Bold.ttf")),
        Cow::Borrowed(include_bytes!(
            "../../assets/fonts/RedHatMono-Regular.ttf"
        )),
        Cow::Borrowed(include_bytes!("../../assets/fonts/RedHatMono-Medium.ttf")),
        Cow::Borrowed(include_bytes!(
            "../../assets/fonts/MaterialSymbolsOutlined-Regular.ttf"
        )),
        Cow::Borrowed(include_bytes!(
            "../../assets/fonts/MaterialSymbolsOutlined-Filled.ttf"
        )),
    ];
    if let Err(err) = cx.text_system().add_fonts(fonts) {
        eprintln!("Failed to register embedded fonts: {err}");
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

pub fn headline_font() -> &'static str {
    "Red Hat Text"
}

pub fn mono_font() -> &'static str {
    "Red Hat Mono"
}

pub fn icon_font() -> &'static str {
    "Material Symbols Outlined"
}

/// 从当前设计偏好重新派生 AntTheme，写入 GPUI Global，并同步至 `gpui_kit::component::Theme`。
pub fn apply_theme(cx: &mut App) {
    let dark = cx.theme().mode.is_dark();
    let zoom = crate::ui_zoom::factor();
    let seed = SeedToken::new(
        current_accent().primary_hex(),
        current_radius_style().base_radius(),
        dark,
        zoom,
    );
    let ant = AntTheme::from_seed(seed);
    let map = ant.map;
    let alias = ant.alias;
    let btn = ant.components.button;

    cx.set_global(ant);

    let theme = Theme::global_mut(cx);

    theme.background = map.color_bg_layout;
    theme.foreground = map.color_text;
    theme.border = map.color_border;
    theme.ring = map.color_primary;

    theme.sidebar = map.color_bg_container;
    theme.sidebar_foreground = map.color_text_secondary;
    theme.sidebar_border = alias.color_split;
    theme.sidebar_accent = map.color_fill_tertiary;
    theme.sidebar_accent_foreground = map.color_primary;
    theme.sidebar_primary = map.color_primary;
    theme.sidebar_primary_foreground = btn.primary_fg;

    theme.colors.list = map.color_bg_container;
    theme.list_hover = map.color_fill_tertiary;
    theme.list_active = alias.control_item_bg_active;
    theme.list_active_border = map.color_primary;
    theme.list_even = map.color_bg_container;
    theme.list_head = map.color_fill_quaternary;

    theme.muted = map.color_fill_tertiary;
    theme.muted_foreground = map.color_text_secondary;
    theme.accent = map.color_fill_tertiary;
    theme.accent_foreground = map.color_text;

    theme.primary = map.color_primary;
    theme.primary_hover = map.color_primary_hover;
    theme.primary_active = map.color_primary_active;
    theme.primary_foreground = btn.primary_fg;

    theme.secondary = map.color_fill_secondary;
    theme.secondary_hover = map.color_fill;
    theme.secondary_active = map.color_fill;
    theme.secondary_foreground = map.color_text;

    theme.popover = map.color_bg_elevated;
    theme.popover_foreground = map.color_text;
    theme.input = map.color_border;
    theme.selection = hex_alpha(seed.color_primary, 0.22);
    theme.caret = map.color_primary;

    theme.title_bar = map.color_bg_container;
    theme.title_bar_border = alias.color_split;

    theme.scrollbar_thumb = if dark {
        hex_alpha(0xFFFFFF, 0.20)
    } else {
        hex_alpha(0x000000, 0.20)
    };
    theme.scrollbar_thumb_hover = if dark {
        hex_alpha(0xFFFFFF, 0.35)
    } else {
        hex_alpha(0x000000, 0.35)
    };

    theme.link = alias.color_link;
    theme.danger = map.color_error;
    theme.danger_hover = map.color_error_hover;
    theme.danger_active = map.color_error_active;
    theme.danger_foreground = btn.danger_solid_fg;
    theme.success = map.color_success;
    theme.success_foreground = alias.color_text_light_solid;
    theme.warning = map.color_warning;
    theme.warning_foreground = alias.color_text_light_solid;
    theme.overlay = if dark {
        hex_alpha(0x000000, 0.65)
    } else {
        hsla(0.0, 0.0, 0.0, 0.45)
    };

    theme.tokens.primary = theme.primary.into();
    theme.font_family = "Radio Canada Big".into();
    theme.mono_font_family = "Red Hat Mono".into();
    theme.font_size = map.font_size;
    theme.mono_font_size = map.font_size_sm;
    theme.radius = map.border_radius;
    theme.radius_lg = map.border_radius_lg;
    theme.focus_ring = false;
    theme.shadow = true;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_has_ten_steps_and_preserves_light_base() {
        let light = generate_palette(0x1677FF, false);
        let dark = generate_palette(0x1677FF, true);
        assert_eq!(light.len(), 10);
        assert_eq!(dark.len(), 10);
        assert_eq!(light[5], hex_to_hsla(0x1677FF));
        // 亮色第 1 阶应比第 6 阶更亮，第 10 阶应比第 6 阶更暗
        assert!(algorithm::relative_luminance(light[0]) > algorithm::relative_luminance(light[5]));
        assert!(algorithm::relative_luminance(light[9]) < algorithm::relative_luminance(light[5]));
        // 暗色第 1 阶最暗，第 10 阶最亮
        assert!(algorithm::relative_luminance(dark[0]) < algorithm::relative_luminance(dark[5]));
        assert!(algorithm::relative_luminance(dark[9]) > algorithm::relative_luminance(dark[5]));
    }

    #[test]
    fn derived_tokens_have_readable_primary_contrast() {
        for dark in [false, true] {
            for accent in AccentColor::ALL {
                let seed = SeedToken::new(accent.primary_hex(), 6.0, dark, 1.0);
                let ant = AntTheme::from_seed(seed);
                let btn = ant.components.button;
                let ratio = contrast_ratio(btn.primary_fg, btn.primary_bg);
                assert!(
                    ratio >= 3.0,
                    "[{}/{}] primary_fg/primary_bg contrast {ratio:.2}:1 is too low",
                    if dark { "dark" } else { "light" },
                    accent.as_str()
                );
                let text_ratio =
                    contrast_ratio(ant.map.color_text, ant.map.color_bg_container);
                assert!(
                    text_ratio >= 4.5,
                    "[{}/{}] color_text/color_bg_container contrast {text_ratio:.2}:1 is below 4.5:1",
                    if dark { "dark" } else { "light" },
                    accent.as_str()
                );
            }
        }
    }

    #[test]
    fn accent_parse_defaults_to_blue_and_supports_legacy_values() {
        assert_eq!(AccentColor::parse("unknown"), AccentColor::Blue);
        assert_eq!(AccentColor::parse("teal"), AccentColor::Teal);
        assert_eq!(AccentColor::parse("amber"), AccentColor::Amber);
        assert_eq!(AccentColor::parse("violet"), AccentColor::Violet);
        assert_eq!(AccentColor::parse("graphite"), AccentColor::Graphite);
    }

    #[test]
    fn radius_styles_produce_monotonic_radii() {
        let sharp = AntTheme::from_seed(SeedToken::new(0x1677FF, RadiusStyle::Sharp.base_radius(), false, 1.0));
        let default = AntTheme::from_seed(SeedToken::new(0x1677FF, RadiusStyle::Default.base_radius(), false, 1.0));
        let rounded = AntTheme::from_seed(SeedToken::new(0x1677FF, RadiusStyle::Rounded.base_radius(), false, 1.0));
        assert!(f32::from(sharp.map.border_radius) < f32::from(default.map.border_radius));
        assert!(f32::from(default.map.border_radius) < f32::from(rounded.map.border_radius));
    }
}
