//! Ant Design v5/v6 Token 结构体定义（四层架构）：
//! SeedToken -> MapToken -> AliasToken -> ComponentTokens

use gpui_kit::{Hsla, Pixels};

/// 第一层：Seed Token（种子标记）
/// 仅包含最基础的原子设计决策，修改任一字段即可通过算法派生整套设计系统。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SeedToken {
    pub color_primary: u32,
    pub color_success: u32,
    pub color_warning: u32,
    pub color_error: u32,
    pub color_info: u32,
    pub font_size: f32,
    pub border_radius: f32,
    pub size_unit: f32,
    pub control_height: f32,
    pub dark: bool,
    pub zoom: f32,
}

impl SeedToken {
    pub fn new(
        color_primary: u32,
        border_radius: f32,
        dark: bool,
        zoom: f32,
    ) -> Self {
        Self {
            color_primary,
            color_success: 0x52C41A,
            color_warning: 0xFAAD14,
            color_error: 0xFF4D4F,
            color_info: 0x1677FF,
            font_size: 14.0,
            border_radius,
            size_unit: 4.0,
            control_height: 32.0,
            dark,
            zoom,
        }
    }
}

/// 第二层：Map Token（映射标记）
/// 由 Seed Token 通过算法生成的语义化色彩、字号、圆角、间距与高度梯度。
#[derive(Debug, Clone, Copy)]
#[allow(dead_code)]
pub struct MapToken {
    // Primary gradient
    pub color_primary: Hsla,
    pub color_primary_bg: Hsla,
    pub color_primary_bg_hover: Hsla,
    pub color_primary_border: Hsla,
    pub color_primary_border_hover: Hsla,
    pub color_primary_hover: Hsla,
    pub color_primary_active: Hsla,
    pub color_primary_text: Hsla,
    pub color_primary_text_hover: Hsla,
    pub color_primary_text_active: Hsla,

    // Success gradient
    pub color_success: Hsla,
    pub color_success_bg: Hsla,
    pub color_success_bg_hover: Hsla,
    pub color_success_border: Hsla,
    pub color_success_border_hover: Hsla,
    pub color_success_hover: Hsla,
    pub color_success_active: Hsla,
    pub color_success_text: Hsla,
    pub color_success_text_hover: Hsla,
    pub color_success_text_active: Hsla,

    // Warning gradient
    pub color_warning: Hsla,
    pub color_warning_bg: Hsla,
    pub color_warning_bg_hover: Hsla,
    pub color_warning_border: Hsla,
    pub color_warning_border_hover: Hsla,
    pub color_warning_hover: Hsla,
    pub color_warning_active: Hsla,
    pub color_warning_text: Hsla,
    pub color_warning_text_hover: Hsla,
    pub color_warning_text_active: Hsla,

    // Error gradient
    pub color_error: Hsla,
    pub color_error_bg: Hsla,
    pub color_error_bg_hover: Hsla,
    pub color_error_border: Hsla,
    pub color_error_border_hover: Hsla,
    pub color_error_hover: Hsla,
    pub color_error_active: Hsla,
    pub color_error_text: Hsla,
    pub color_error_text_hover: Hsla,
    pub color_error_text_active: Hsla,

    // Info gradient
    pub color_info: Hsla,
    pub color_info_bg: Hsla,
    pub color_info_bg_hover: Hsla,
    pub color_info_border: Hsla,
    pub color_info_border_hover: Hsla,
    pub color_info_hover: Hsla,
    pub color_info_active: Hsla,
    pub color_info_text: Hsla,
    pub color_info_text_hover: Hsla,
    pub color_info_text_active: Hsla,

    // Neutral surfaces & text & borders & fills
    pub color_bg_layout: Hsla,
    pub color_bg_container: Hsla,
    pub color_bg_elevated: Hsla,
    pub color_bg_spotlight: Hsla,
    pub color_text: Hsla,
    pub color_text_secondary: Hsla,
    pub color_text_tertiary: Hsla,
    pub color_text_quaternary: Hsla,
    pub color_border: Hsla,
    pub color_border_secondary: Hsla,
    pub color_fill: Hsla,
    pub color_fill_secondary: Hsla,
    pub color_fill_tertiary: Hsla,
    pub color_fill_quaternary: Hsla,

    // Font sizes (scaled by zoom)
    pub font_size_sm: Pixels,
    pub font_size: Pixels,
    pub font_size_lg: Pixels,
    pub font_size_xl: Pixels,
    pub font_size_heading_1: Pixels,
    pub font_size_heading_2: Pixels,
    pub font_size_heading_3: Pixels,
    pub font_size_heading_4: Pixels,
    pub font_size_heading_5: Pixels,

    // Radii (scaled by zoom)
    pub border_radius_xs: Pixels,
    pub border_radius_sm: Pixels,
    pub border_radius: Pixels,
    pub border_radius_lg: Pixels,
    pub border_radius_xl: Pixels,

    // Spacing (scaled by zoom)
    pub size_xxs: Pixels,
    pub size_xs: Pixels,
    pub size_sm: Pixels,
    pub size: Pixels,
    pub size_md: Pixels,
    pub size_lg: Pixels,
    pub size_xl: Pixels,

    // Control heights (scaled by zoom)
    pub control_height_xs: Pixels,
    pub control_height_sm: Pixels,
    pub control_height: Pixels,
    pub control_height_lg: Pixels,
}

/// 第三层：Alias Token（别名标记）
/// 批量控制通用组件外观的语义别名变量。
#[derive(Debug, Clone, Copy)]
#[allow(dead_code)]
pub struct AliasToken {
    pub color_text_heading: Hsla,
    pub color_text_description: Hsla,
    pub color_text_disabled: Hsla,
    pub color_text_placeholder: Hsla,
    pub color_text_light_solid: Hsla,
    pub color_icon: Hsla,
    pub color_icon_hover: Hsla,
    pub color_bg_text_hover: Hsla,
    pub color_bg_text_active: Hsla,
    pub color_bg_container_disabled: Hsla,
    pub color_split: Hsla,
    pub color_link: Hsla,
    pub color_link_hover: Hsla,
    pub color_link_active: Hsla,
    pub control_outline: Hsla,
    pub control_item_bg_hover: Hsla,
    pub control_item_bg_active: Hsla,
    pub control_item_bg_active_hover: Hsla,
    pub color_bg_mask: Hsla,
}

/// 第四层：Component Tokens（组件标记）
/// 专属于单个组件的局部变量，支持通过 `.with_token(...)` 局部覆写。
#[derive(Debug, Clone, Copy)]
pub struct ComponentTokens {
    pub button: ButtonToken,
    pub input: InputToken,
    pub switch: SwitchToken,
    pub select: SelectToken,
    pub segmented: SegmentedToken,
    pub tag: TagToken,
    pub empty: EmptyToken,
    pub layout: LayoutToken,
}

#[derive(Debug, Clone, Copy)]
#[allow(dead_code)]
pub struct ButtonToken {
    pub primary_bg: Hsla,
    pub primary_fg: Hsla,
    pub primary_hover_bg: Hsla,
    pub primary_active_bg: Hsla,
    pub default_bg: Hsla,
    pub default_fg: Hsla,
    pub default_border: Hsla,
    pub default_hover_bg: Hsla,
    pub default_hover_fg: Hsla,
    pub default_hover_border: Hsla,
    pub text_fg: Hsla,
    pub text_hover_bg: Hsla,
    pub text_hover_fg: Hsla,
    pub link_fg: Hsla,
    pub link_hover_fg: Hsla,
    pub danger_bg: Hsla,
    pub danger_fg: Hsla,
    pub danger_border: Hsla,
    pub danger_solid_bg: Hsla,
    pub danger_solid_fg: Hsla,
    pub danger_solid_hover_bg: Hsla,
    pub disabled_bg: Hsla,
    pub disabled_fg: Hsla,
    pub disabled_border: Hsla,
    pub height_xs: Pixels,
    pub height_sm: Pixels,
    pub height_md: Pixels,
    pub height_lg: Pixels,
    pub padding_x_xs: Pixels,
    pub padding_x_sm: Pixels,
    pub padding_x_md: Pixels,
    pub padding_x_lg: Pixels,
    pub radius_sm: Pixels,
    pub radius: Pixels,
    pub radius_lg: Pixels,
    pub font_size_sm: Pixels,
    pub font_size: Pixels,
    pub font_size_lg: Pixels,
}

#[derive(Debug, Clone, Copy)]
#[allow(dead_code)]
pub struct InputToken {
    pub height: Pixels,
    pub padding_x: Pixels,
    pub border_radius: Pixels,
    pub font_size: Pixels,
    pub bg: Hsla,
    pub border: Hsla,
    pub text: Hsla,
    pub placeholder: Hsla,
}

#[derive(Debug, Clone, Copy)]
pub struct SwitchToken {
    pub track_width: Pixels,
    pub track_height: Pixels,
    pub handle_size: Pixels,
    pub track_padding: Pixels,
    pub checked_bg: Hsla,
    pub checked_hover_bg: Hsla,
    pub unchecked_bg: Hsla,
    pub unchecked_hover_bg: Hsla,
    pub handle_bg: Hsla,
    pub disabled_opacity: f32,
}

#[derive(Debug, Clone, Copy)]
#[allow(dead_code)]
pub struct SelectToken {
    pub height: Pixels,
    pub min_width: Pixels,
    pub padding_x: Pixels,
    pub border_radius: Pixels,
    pub font_size: Pixels,
    pub bg: Hsla,
    pub border: Hsla,
    pub text: Hsla,
    pub icon: Hsla,
    pub selected_bg: Hsla,
    pub selected_text: Hsla,
    pub disabled_text: Hsla,
}

#[derive(Debug, Clone, Copy)]
pub struct SegmentedToken {
    pub track_bg: Hsla,
    pub track_padding: Pixels,
    pub track_height: Pixels,
    pub track_radius: Pixels,
    pub item_selected_bg: Hsla,
    pub item_selected_color: Hsla,
    pub item_color: Hsla,
    pub item_hover_color: Hsla,
    pub item_radius: Pixels,
    pub item_height: Pixels,
    pub item_gap: Pixels,
    pub font_size: Pixels,
    pub active_shadow: Option<Hsla>,
}

#[derive(Debug, Clone, Copy)]
#[allow(dead_code)]
pub struct TagToken {
    pub default_bg: Hsla,
    pub default_border: Hsla,
    pub default_text: Hsla,
    pub border_radius: Pixels,
    pub padding_x: Pixels,
    pub padding_y: Pixels,
    pub font_size: Pixels,
}

#[derive(Debug, Clone, Copy)]
#[allow(dead_code)]
pub struct EmptyToken {
    pub icon_box_bg: Hsla,
    pub icon_color: Hsla,
    pub title_color: Hsla,
    pub desc_color: Hsla,
    pub icon_box_size: Pixels,
    pub icon_box_size_compact: Pixels,
    pub border_radius: Pixels,
    pub border_radius_compact: Pixels,
}

#[derive(Debug, Clone, Copy)]
#[allow(dead_code)]
pub struct LayoutToken {
    pub header_height: Pixels,
    pub subheader_height: Pixels,
    pub sider_width: Pixels,
    pub sider_width_expanded: Pixels,
    pub sider_btn_size: Pixels,
    pub list_width: Pixels,
    pub list_width_wireless: Pixels,
    pub list_width_narrow: Pixels,
    pub inspector_width: Pixels,
    pub content_max_w: Pixels,
    pub content_max_w_narrow: Pixels,
    /// Unscaled logical widths for animations / viewport thresholds
    pub list_width_f32: f32,
    pub list_width_wireless_f32: f32,
    pub list_width_narrow_f32: f32,
    pub inspector_width_f32: f32,
}
