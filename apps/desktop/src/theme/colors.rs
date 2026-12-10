use egui::Color32;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    Dark,
    Light,
    System,
}

impl ThemeMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Dark => "Dark",
            Self::Light => "Light",
            Self::System => "System",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccentColor {
    Purple,
    Blue,
    Green,
    Orange,
    Pink,
}

impl AccentColor {
    pub const ALL: [Self; 5] = [
        Self::Purple,
        Self::Blue,
        Self::Green,
        Self::Orange,
        Self::Pink,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Purple => "Purple",
            Self::Blue => "Blue",
            Self::Green => "Green",
            Self::Orange => "Orange",
            Self::Pink => "Pink",
        }
    }

    pub fn color(self) -> Color32 {
        match self {
            Self::Purple => Color32::from_rgb(128, 101, 237),
            Self::Blue => Color32::from_rgb(57, 121, 217),
            Self::Green => Color32::from_rgb(33, 155, 120),
            Self::Orange => Color32::from_rgb(209, 124, 56),
            Self::Pink => Color32::from_rgb(209, 76, 121),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ThemeColors {
    pub background: Color32,
    pub surface: Color32,
    pub elevated: Color32,
    pub border: Color32,

    pub primary: Color32,
    pub primary_hover: Color32,
    pub primary_pressed: Color32,
    pub on_primary: Color32,

    pub text: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,

    pub success: Color32,
    pub warning: Color32,
    pub danger: Color32,

    pub canvas: Color32,
    pub canvas_grid: Color32,

    pub hover: Color32,
    pub pressed: Color32,
    pub selection: Color32,
}

impl ThemeColors {
    pub fn dark(accent: AccentColor) -> Self {
        let primary = accent.color();

        Self {
            background: Color32::from_rgb(16, 17, 22),
            surface: Color32::from_rgb(23, 25, 32),
            elevated: Color32::from_rgb(32, 34, 44),
            border: Color32::from_rgb(43, 45, 56),

            primary,
            primary_hover: lighten(primary, 0.12),
            primary_pressed: darken(primary, 0.15),
            on_primary: contrasting_text(primary),

            text: Color32::from_rgb(236, 238, 245),
            text_secondary: Color32::from_rgb(180, 185, 202),
            text_muted: Color32::from_rgb(146, 151, 170),

            success: Color32::from_rgb(54, 201, 143),
            warning: Color32::from_rgb(245, 185, 66),
            danger: Color32::from_rgb(239, 68, 68),

            canvas: Color32::from_rgb(12, 14, 21),
            canvas_grid: Color32::from_rgb(22, 25, 35),

            hover: Color32::from_rgb(39, 42, 54),
            pressed: Color32::from_rgb(48, 51, 65),
            selection: darken(primary, 0.55),
        }
    }

    pub fn light(accent: AccentColor) -> Self {
        let primary = accent.color();

        Self {
            background: Color32::from_rgb(238, 240, 245),
            surface: Color32::WHITE,
            elevated: Color32::from_rgb(229, 232, 240),
            border: Color32::from_rgb(216, 220, 230),

            primary,
            primary_hover: lighten(primary, 0.12),
            primary_pressed: darken(primary, 0.15),
            on_primary: contrasting_text(primary),

            text: Color32::from_rgb(34, 38, 53),
            text_secondary: Color32::from_rgb(75, 82, 99),
            text_muted: Color32::from_rgb(98, 106, 124),

            success: Color32::from_rgb(22, 131, 91),
            warning: Color32::from_rgb(166, 106, 0),
            danger: Color32::from_rgb(204, 51, 51),

            canvas: Color32::from_rgb(225, 229, 237),
            canvas_grid: Color32::from_rgb(210, 215, 226),

            hover: Color32::from_rgb(225, 229, 238),
            pressed: Color32::from_rgb(211, 216, 229),
            selection: lighten(primary, 0.70),
        }
    }
}

pub fn lighten(color: Color32, amount: f32) -> Color32 {
    let amount = amount.clamp(0.0, 1.0);

    let blend = |value: u8| (value as f32 + (255.0 - value as f32) * amount).round() as u8;

    Color32::from_rgb(blend(color.r()), blend(color.g()), blend(color.b()))
}

pub fn darken(color: Color32, amount: f32) -> Color32 {
    let amount = amount.clamp(0.0, 1.0);

    let blend = |value: u8| (value as f32 * (1.0 - amount)).round() as u8;

    Color32::from_rgb(blend(color.r()), blend(color.g()), blend(color.b()))
}

pub fn contrasting_text(background: Color32) -> Color32 {
    fn linear(channel: u8) -> f32 {
        let value = channel as f32 / 255.0;

        if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    }

    let luminance = 0.2126 * linear(background.r())
        + 0.7152 * linear(background.g())
        + 0.0722 * linear(background.b());

    let white_contrast = 1.05 / (luminance + 0.05);
    let black_contrast = (luminance + 0.05) / 0.05;

    if white_contrast >= black_contrast {
        Color32::WHITE
    } else {
        Color32::BLACK
    }
}

pub fn platform_color(platform: streamforge_core::StreamingPlatform) -> Color32 {
    use streamforge_core::StreamingPlatform;

    match platform {
        StreamingPlatform::Twitch => Color32::from_rgb(145, 70, 255),

        StreamingPlatform::Kick => Color32::from_rgb(83, 252, 24),

        StreamingPlatform::TikTok => Color32::from_rgb(254, 44, 85),

        StreamingPlatform::YouTube => Color32::from_rgb(255, 0, 0),

        StreamingPlatform::Instagram => Color32::from_rgb(225, 48, 108),

        StreamingPlatform::CustomRtmp => Color32::from_rgb(100, 116, 139),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dark_theme_uses_selected_accent() {
        let colors = ThemeColors::dark(AccentColor::Blue);

        assert_eq!(colors.primary, AccentColor::Blue.color(),);
    }

    #[test]
    fn light_theme_uses_selected_accent() {
        let colors = ThemeColors::light(AccentColor::Green);

        assert_eq!(colors.primary, AccentColor::Green.color(),);
    }

    #[test]
    fn dark_and_light_backgrounds_are_different() {
        let dark = ThemeColors::dark(AccentColor::Purple);

        let light = ThemeColors::light(AccentColor::Purple);

        assert_ne!(dark.background, light.background,);
    }

    #[test]
    fn black_background_uses_white_text() {
        assert_eq!(contrasting_text(Color32::BLACK), Color32::WHITE,);
    }

    #[test]
    fn white_background_uses_black_text() {
        assert_eq!(contrasting_text(Color32::WHITE), Color32::BLACK,);
    }

    #[test]
    fn lighten_black_produces_white() {
        assert_eq!(lighten(Color32::BLACK, 1.0), Color32::WHITE,);
    }

    #[test]
    fn darken_white_produces_black() {
        assert_eq!(darken(Color32::WHITE, 1.0), Color32::BLACK,);
    }

    #[test]
    fn all_accent_colors_are_available() {
        assert_eq!(AccentColor::ALL.len(), 5,);
    }
}
