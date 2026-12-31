//! Ant Design v5/v6 色彩与 Token 派生算法。
//! 实现 @ant-design/colors 的 10 阶 HSV 色板算法与亮/暗色映射。

use super::tokens::{
    AliasToken, ButtonToken, ComponentTokens, EmptyToken, InputToken, LayoutToken, MapToken,
    SeedToken, SegmentedToken, SelectToken, SwitchToken, TagToken,
};
use gpui_kit::{Hsla, Rgba, hsla, px};

// @ant-design/colors 核心常量
const HUE_STEP: f32 = 2.0;
const SATURATION_STEP: f32 = 0.16;
const SATURATION_STEP_2: f32 = 0.05;
const BRIGHTNESS_STEP_1: f32 = 0.05;
const BRIGHTNESS_STEP_2: f32 = 0.15;
const LIGHT_COLOR_COUNT: i32 = 5;
const DARK_COLOR_COUNT: i32 = 4;

/// 暗色模式混合映射表（源自 @ant-design/colors darkColorMap）
const DARK_COLOR_MAP: [(usize, f32); 10] = [
    (7, 0.15),
    (6, 0.25),
    (5, 0.30),
    (5, 0.45),
    (5, 0.65),
    (5, 0.85),
    (4, 0.90),
    (3, 0.95),
    (2, 0.97),
    (1, 0.98),
];

#[derive(Debug, Clone, Copy)]
struct Hsv {
    h: f32, // 0..360
    s: f32, // 0..1
    v: f32, // 0..1
}

pub fn hex_to_rgba(hex: u32) -> Rgba {
    Rgba {
        r: ((hex >> 16) & 0xff) as f32 / 255.0,
        g: ((hex >> 8) & 0xff) as f32 / 255.0,
        b: (hex & 0xff) as f32 / 255.0,
        a: 1.0,
    }
}

pub fn hex_to_hsla(hex: u32) -> Hsla {
    hex_to_rgba(hex).into()
}

pub fn hex_alpha(hex: u32, a: f32) -> Hsla {
    let mut col = hex_to_hsla(hex);
    col.a = a.clamp(0.0, 1.0);
    col
}

fn rgba_to_hsv(c: Rgba) -> Hsv {
    let max = c.r.max(c.g).max(c.b);
    let min = c.r.min(c.g).min(c.b);
    let delta = max - min;

    let h = if delta <= f32::EPSILON {
        0.0
    } else if (max - c.r).abs() <= f32::EPSILON {
        60.0 * (((c.g - c.b) / delta).rem_euclid(6.0))
    } else if (max - c.g).abs() <= f32::EPSILON {
        60.0 * ((c.b - c.r) / delta + 2.0)
    } else {
        60.0 * ((c.r - c.g) / delta + 4.0)
    };

    let s = if max <= f32::EPSILON {
        0.0
    } else {
        delta / max
    };

    Hsv { h, s, v: max }
}

fn hsv_to_rgba(hsv: Hsv) -> Rgba {
    let h = hsv.h.rem_euclid(360.0);
    let s = hsv.s.clamp(0.0, 1.0);
    let v = hsv.v.clamp(0.0, 1.0);

    let c = v * s;
    let x = c * (1.0 - (((h / 60.0) % 2.0) - 1.0).abs());
    let m = v - c;

    let (r1, g1, b1) = if h < 60.0 {
        (c, x, 0.0)
    } else if h < 120.0 {
        (x, c, 0.0)
    } else if h < 180.0 {
        (0.0, c, x)
    } else if h < 240.0 {
        (0.0, x, c)
    } else if h < 300.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };

    Rgba {
        r: (r1 + m).clamp(0.0, 1.0),
        g: (g1 + m).clamp(0.0, 1.0),
        b: (b1 + m).clamp(0.0, 1.0),
        a: 1.0,
    }
}

/// 混合两个 RGB 颜色，weight 为 c2 所占权重（0.0..=1.0）。
pub fn mix_rgba(c1: Rgba, c2: Rgba, weight: f32) -> Rgba {
    let w = weight.clamp(0.0, 1.0);
    Rgba {
        r: (c1.r * (1.0 - w) + c2.r * w).clamp(0.0, 1.0),
        g: (c1.g * (1.0 - w) + c2.g * w).clamp(0.0, 1.0),
        b: (c1.b * (1.0 - w) + c2.b * w).clamp(0.0, 1.0),
        a: (c1.a * (1.0 - w) + c2.a * w).clamp(0.0, 1.0),
    }
}

#[allow(dead_code)]
pub fn mix_color(c1: Hsla, c2: Hsla, weight: f32) -> Hsla {
    mix_rgba(c1.into(), c2.into(), weight).into()
}

fn get_hue(hsv: Hsv, i: i32, light: bool) -> f32 {
    let hue = if hsv.h.round() >= 60.0 && hsv.h.round() <= 240.0 {
        if light {
            hsv.h.round() - HUE_STEP * i as f32
        } else {
            hsv.h.round() + HUE_STEP * i as f32
        }
    } else if light {
        hsv.h.round() + HUE_STEP * i as f32
    } else {
        hsv.h.round() - HUE_STEP * i as f32
    };
    hue.rem_euclid(360.0)
}

fn get_saturation(hsv: Hsv, i: i32, light: bool) -> f32 {
    // 灰阶（极低饱和度）不做色相/饱和度偏移
    if hsv.h == 0.0 && hsv.s == 0.0 {
        return hsv.s;
    }
    let mut saturation = if light {
        hsv.s - SATURATION_STEP * i as f32
    } else if i == DARK_COLOR_COUNT {
        hsv.s + SATURATION_STEP
    } else {
        hsv.s + SATURATION_STEP_2 * i as f32
    };
    saturation = saturation.min(1.0);
    if light && i == LIGHT_COLOR_COUNT && saturation > 0.1 {
        saturation = 0.1;
    }
    if saturation < 0.06 {
        saturation = 0.06;
    }
    (saturation * 100.0).round() / 100.0
}

fn get_value(hsv: Hsv, i: i32, light: bool) -> f32 {
    let value = if light {
        hsv.v + BRIGHTNESS_STEP_1 * i as f32
    } else {
        hsv.v - BRIGHTNESS_STEP_2 * i as f32
    };
    value.clamp(0.0, 1.0)
}

/// 生成 Ant Design 10 阶色板（索引 0..=9，其中 5 为主色基准）。
pub fn generate_palette(base_hex: u32, dark: bool) -> [Hsla; 10] {
    let base_rgba = hex_to_rgba(base_hex);
    let hsv = rgba_to_hsv(base_rgba);

    let mut light_rgbas = [base_rgba; 10];
    for i in (1..=LIGHT_COLOR_COUNT).rev() {
        let idx = (LIGHT_COLOR_COUNT - i) as usize;
        light_rgbas[idx] = hsv_to_rgba(Hsv {
            h: get_hue(hsv, i, true),
            s: get_saturation(hsv, i, true),
            v: get_value(hsv, i, true),
        });
    }
    light_rgbas[5] = base_rgba;
    for i in 1..=DARK_COLOR_COUNT {
        let idx = (5 + i) as usize;
        light_rgbas[idx] = hsv_to_rgba(Hsv {
            h: get_hue(hsv, i, false),
            s: get_saturation(hsv, i, false),
            v: get_value(hsv, i, false),
        });
    }

    if !dark {
        return light_rgbas.map(Into::into);
    }

    let bg = hex_to_rgba(0x141414);
    let mut dark_rgbas = [bg; 10];
    for (i, &(source_idx, opacity)) in DARK_COLOR_MAP.iter().enumerate() {
        dark_rgbas[i] = mix_rgba(bg, light_rgbas[source_idx], opacity);
    }
    dark_rgbas.map(Into::into)
}

pub fn relative_luminance(color: Hsla) -> f32 {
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

pub fn contrast_ratio(fg: Hsla, bg: Hsla) -> f32 {
    let l1 = relative_luminance(fg);
    let l2 = relative_luminance(bg);
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
}

/// 第二层派生：SeedToken -> MapToken
pub fn derive_map_token(seed: &SeedToken) -> MapToken {
    let p = generate_palette(seed.color_primary, seed.dark);
    let s = generate_palette(seed.color_success, seed.dark);
    let w = generate_palette(seed.color_warning, seed.dark);
    let e = generate_palette(seed.color_error, seed.dark);
    let inf = generate_palette(seed.color_info, seed.dark);

    let z = seed.zoom;
    let r = seed.border_radius;
    let u = seed.size_unit;

    // Ant Design 标准圆角派生
    let radius_xs = (r - 4.0).max(1.0);
    let radius_sm = (r - 2.0).max(2.0);
    let radius_lg = r + 2.0;
    let radius_xl = r + 6.0;

    let (
        bg_layout,
        bg_container,
        bg_elevated,
        bg_spotlight,
        text,
        text_secondary,
        text_tertiary,
        text_quaternary,
        border,
        border_secondary,
        fill,
        fill_secondary,
        fill_tertiary,
        fill_quaternary,
    ) = if seed.dark {
        (
            hex_to_hsla(0x000000),
            hex_to_hsla(0x141414),
            hex_to_hsla(0x1F1F1F),
            hex_to_hsla(0x424242),
            hex_alpha(0xFFFFFF, 0.85),
            hex_alpha(0xFFFFFF, 0.65),
            hex_alpha(0xFFFFFF, 0.45),
            hex_alpha(0xFFFFFF, 0.25),
            hex_to_hsla(0x424242),
            hex_to_hsla(0x303030),
            hex_alpha(0xFFFFFF, 0.18),
            hex_alpha(0xFFFFFF, 0.12),
            hex_alpha(0xFFFFFF, 0.08),
            hex_alpha(0xFFFFFF, 0.04),
        )
    } else {
        (
            hex_to_hsla(0xF5F5F5),
            hex_to_hsla(0xFFFFFF),
            hex_to_hsla(0xFFFFFF),
            hex_alpha(0x000000, 0.85),
            hex_alpha(0x000000, 0.88),
            hex_alpha(0x000000, 0.65),
            hex_alpha(0x000000, 0.45),
            hex_alpha(0x000000, 0.25),
            hex_to_hsla(0xD9D9D9),
            hex_to_hsla(0xF0F0F0),
            hex_alpha(0x000000, 0.15),
            hex_alpha(0x000000, 0.06),
            hex_alpha(0x000000, 0.04),
            hex_alpha(0x000000, 0.02),
        )
    };

    let (hover_i, active_i, text_i, text_hover_i, text_active_i) = (4, 6, 5, 4, 6);

    MapToken {
        color_primary: p[5],
        color_primary_bg: p[0],
        color_primary_bg_hover: p[1],
        color_primary_border: p[2],
        color_primary_border_hover: p[3],
        color_primary_hover: p[hover_i],
        color_primary_active: p[active_i],
        color_primary_text: p[text_i],
        color_primary_text_hover: p[text_hover_i],
        color_primary_text_active: p[text_active_i],

        color_success: s[5],
        color_success_bg: s[0],
        color_success_bg_hover: s[1],
        color_success_border: s[2],
        color_success_border_hover: s[3],
        color_success_hover: s[hover_i],
        color_success_active: s[active_i],
        color_success_text: s[text_i],
        color_success_text_hover: s[text_hover_i],
        color_success_text_active: s[text_active_i],

        color_warning: w[5],
        color_warning_bg: w[0],
        color_warning_bg_hover: w[1],
        color_warning_border: w[2],
        color_warning_border_hover: w[3],
        color_warning_hover: w[hover_i],
        color_warning_active: w[active_i],
        color_warning_text: w[text_i],
        color_warning_text_hover: w[text_hover_i],
        color_warning_text_active: w[text_active_i],

        color_error: e[5],
        color_error_bg: e[0],
        color_error_bg_hover: e[1],
        color_error_border: e[2],
        color_error_border_hover: e[3],
        color_error_hover: e[hover_i],
        color_error_active: e[active_i],
        color_error_text: e[text_i],
        color_error_text_hover: e[text_hover_i],
        color_error_text_active: e[text_active_i],

        color_info: inf[5],
        color_info_bg: inf[0],
        color_info_bg_hover: inf[1],
        color_info_border: inf[2],
        color_info_border_hover: inf[3],
        color_info_hover: inf[hover_i],
        color_info_active: inf[active_i],
        color_info_text: inf[text_i],
        color_info_text_hover: inf[text_hover_i],
        color_info_text_active: inf[text_active_i],

        color_bg_layout: bg_layout,
        color_bg_container: bg_container,
        color_bg_elevated: bg_elevated,
        color_bg_spotlight: bg_spotlight,
        color_text: text,
        color_text_secondary: text_secondary,
        color_text_tertiary: text_tertiary,
        color_text_quaternary: text_quaternary,
        color_border: border,
        color_border_secondary: border_secondary,
        color_fill: fill,
        color_fill_secondary: fill_secondary,
        color_fill_tertiary: fill_tertiary,
        color_fill_quaternary: fill_quaternary,

        font_size_sm: px((seed.font_size - 2.0) * z),
        font_size: px(seed.font_size * z),
        font_size_lg: px((seed.font_size + 2.0) * z),
        font_size_xl: px((seed.font_size + 6.0) * z),
        font_size_heading_1: px(28.0 * z),
        font_size_heading_2: px(24.0 * z),
        font_size_heading_3: px(20.0 * z),
        font_size_heading_4: px(16.0 * z),
        font_size_heading_5: px(14.0 * z),

        border_radius_xs: px(radius_xs * z),
        border_radius_sm: px(radius_sm * z),
        border_radius: px(r * z),
        border_radius_lg: px(radius_lg * z),
        border_radius_xl: px(radius_xl * z),

        size_xxs: px(u * z),
        size_xs: px(u * 2.0 * z),
        size_sm: px(u * 3.0 * z),
        size: px(u * 4.0 * z),
        size_md: px(u * 5.0 * z),
        size_lg: px(u * 6.0 * z),
        size_xl: px(u * 8.0 * z),

        control_height_xs: px((seed.control_height - 8.0) * z),
        control_height_sm: px((seed.control_height - 4.0) * z),
        control_height: px(seed.control_height * z),
        control_height_lg: px((seed.control_height + 8.0) * z),
    }
}

/// 第三层派生：SeedToken + MapToken -> AliasToken
pub fn derive_alias_token(seed: &SeedToken, map: &MapToken) -> AliasToken {
    let split = if seed.dark {
        hex_alpha(0xFDFDFD, 0.12)
    } else {
        hex_alpha(0x050505, 0.06)
    };
    let mask = if seed.dark {
        hex_alpha(0x000000, 0.65)
    } else {
        hex_alpha(0x000000, 0.45)
    };

    AliasToken {
        color_text_heading: map.color_text,
        color_text_description: map.color_text_tertiary,
        color_text_disabled: map.color_text_quaternary,
        color_text_placeholder: map.color_text_quaternary,
        color_text_light_solid: hex_to_hsla(0xFFFFFF),
        color_icon: map.color_text_tertiary,
        color_icon_hover: map.color_text,
        color_bg_text_hover: map.color_fill_secondary,
        color_bg_text_active: map.color_fill,
        color_bg_container_disabled: map.color_fill_tertiary,
        color_split: split,
        color_link: map.color_primary_text,
        color_link_hover: map.color_primary_text_hover,
        color_link_active: map.color_primary_text_active,
        control_outline: hex_alpha(seed.color_primary, 0.16),
        control_item_bg_hover: map.color_fill_tertiary,
        control_item_bg_active: map.color_primary_bg,
        control_item_bg_active_hover: map.color_primary_bg_hover,
        color_bg_mask: mask,
    }
}

/// 第四层派生：SeedToken + MapToken + AliasToken -> ComponentTokens
pub fn derive_component_tokens(
    seed: &SeedToken,
    map: &MapToken,
    alias: &AliasToken,
) -> ComponentTokens {
    let z = seed.zoom;
    let dark_text = hex_alpha(0x000000, 0.88);
    let light_text = alias.color_text_light_solid;
    let primary_fg = if contrast_ratio(dark_text, map.color_primary)
        > contrast_ratio(light_text, map.color_primary)
    {
        dark_text
    } else {
        light_text
    };
    let danger_solid_fg = if contrast_ratio(dark_text, map.color_error)
        > contrast_ratio(light_text, map.color_error)
    {
        dark_text
    } else {
        light_text
    };

    let button = ButtonToken {
        primary_bg: map.color_primary,
        primary_fg,
        primary_hover_bg: map.color_primary_hover,
        primary_active_bg: map.color_primary_active,
        default_bg: map.color_bg_container,
        default_fg: map.color_text,
        default_border: map.color_border,
        default_hover_bg: map.color_bg_container,
        default_hover_fg: map.color_primary_hover,
        default_hover_border: map.color_primary_hover,
        text_fg: map.color_text_secondary,
        text_hover_bg: alias.color_bg_text_hover,
        text_hover_fg: map.color_text,
        link_fg: alias.color_link,
        link_hover_fg: alias.color_link_hover,
        danger_bg: map.color_error_bg,
        danger_fg: map.color_error_text,
        danger_border: map.color_error_border,
        danger_solid_bg: map.color_error,
        danger_solid_fg,
        danger_solid_hover_bg: map.color_error_hover,
        disabled_bg: alias.color_bg_container_disabled,
        disabled_fg: alias.color_text_disabled,
        disabled_border: map.color_border,
        height_xs: map.control_height_xs,
        height_sm: map.control_height_sm,
        height_md: map.control_height,
        height_lg: map.control_height_lg,
        padding_x_xs: px(8.0 * z),
        padding_x_sm: px(11.0 * z),
        padding_x_md: px(15.0 * z),
        padding_x_lg: px(19.0 * z),
        radius_sm: map.border_radius_sm,
        radius: map.border_radius,
        radius_lg: map.border_radius_lg,
        font_size_sm: map.font_size_sm,
        font_size: map.font_size,
        font_size_lg: map.font_size_lg,
    };

    let input = InputToken {
        height: map.control_height,
        padding_x: px(11.0 * z),
        border_radius: map.border_radius,
        font_size: map.font_size,
        bg: map.color_bg_container,
        border: map.color_border,
        text: map.color_text,
        placeholder: alias.color_text_placeholder,
    };

    let switch = SwitchToken {
        track_width: px(44.0 * z),
        track_height: px(22.0 * z),
        handle_size: px(18.0 * z),
        track_padding: px(2.0 * z),
        checked_bg: map.color_primary,
        checked_hover_bg: map.color_primary_hover,
        unchecked_bg: if seed.dark {
            hex_alpha(0xFFFFFF, 0.25)
        } else {
            hex_alpha(0x000000, 0.25)
        },
        unchecked_hover_bg: if seed.dark {
            hex_alpha(0xFFFFFF, 0.35)
        } else {
            hex_alpha(0x000000, 0.45)
        },
        handle_bg: hex_to_hsla(0xFFFFFF),
        disabled_opacity: 0.45,
    };

    let select = SelectToken {
        height: map.control_height,
        min_width: px(180.0 * z),
        padding_x: px(11.0 * z),
        border_radius: map.border_radius,
        font_size: map.font_size,
        bg: map.color_bg_container,
        border: map.color_border,
        text: map.color_text,
        icon: alias.color_icon,
        selected_bg: alias.control_item_bg_active,
        selected_text: map.color_primary_text,
        disabled_text: alias.color_text_disabled,
    };

    let segmented = SegmentedToken {
        track_bg: if seed.dark {
            hex_to_hsla(0x000000)
        } else {
            map.color_fill_tertiary
        },
        track_padding: px(2.0 * z),
        track_height: map.control_height,
        track_radius: map.border_radius,
        item_selected_bg: if seed.dark {
            hex_to_hsla(0x1F1F1F)
        } else {
            map.color_bg_container
        },
        item_selected_color: map.color_text,
        item_color: map.color_text_secondary,
        item_hover_color: map.color_text,
        item_radius: map.border_radius_sm,
        item_height: px(28.0 * z),
        item_gap: px(2.0 * z),
        font_size: map.font_size_sm,
        active_shadow: if seed.dark {
            None
        } else {
            Some(hsla(0.0, 0.0, 0.0, 0.08))
        },
    };

    let tag = TagToken {
        default_bg: map.color_fill_tertiary,
        default_border: map.color_border_secondary,
        default_text: map.color_text,
        border_radius: map.border_radius_sm,
        padding_x: px(7.0 * z),
        padding_y: px(1.0 * z),
        font_size: map.font_size_sm,
    };

    let empty = EmptyToken {
        icon_box_bg: map.color_fill_tertiary,
        icon_color: map.color_text_tertiary,
        title_color: map.color_text,
        desc_color: map.color_text_secondary,
        icon_box_size: px(48.0 * z),
        icon_box_size_compact: px(36.0 * z),
        border_radius: map.border_radius_lg,
        border_radius_compact: map.border_radius,
    };

    let layout = LayoutToken {
        header_height: px(48.0 * z),
        subheader_height: px(44.0 * z),
        sider_width: px(56.0 * z),
        sider_width_expanded: px(152.0 * z),
        sider_btn_size: px(40.0 * z),
        list_width: px(256.0 * z),
        list_width_wireless: px(288.0 * z),
        list_width_narrow: px(240.0 * z),
        inspector_width: px(288.0 * z),
        content_max_w: px(768.0 * z),
        content_max_w_narrow: px(672.0 * z),
        list_width_f32: 256.0,
        list_width_wireless_f32: 288.0,
        list_width_narrow_f32: 240.0,
        inspector_width_f32: 288.0,
    };

    ComponentTokens {
        button,
        input,
        switch,
        select,
        segmented,
        tag,
        empty,
        layout,
    }
}
