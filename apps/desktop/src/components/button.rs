use egui::{Button, Color32, CornerRadius, Response, RichText, Stroke, Ui, vec2};

use crate::theme::{Spacing, ThemeColors, Typography, colors::contrasting_text};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonVariant {
    Primary,
    Secondary,
    Danger,
    Ghost,
}

pub struct ForgeButton;

impl ForgeButton {
    pub fn show(
        ui: &mut Ui,
        label: &str,
        variant: ButtonVariant,
        colors: &ThemeColors,
    ) -> Response {
        let (fill, text_color, stroke) = match variant {
            ButtonVariant::Primary => (colors.primary, colors.on_primary, Stroke::NONE),

            ButtonVariant::Secondary => (
                colors.elevated,
                colors.text,
                Stroke::new(1.0_f32, colors.border),
            ),

            ButtonVariant::Danger => (colors.danger, contrasting_text(colors.danger), Stroke::NONE),

            ButtonVariant::Ghost => (Color32::TRANSPARENT, colors.text, Stroke::NONE),
        };

        let button = Button::new(
            RichText::new(label)
                .size(Typography::BODY)
                .color(text_color),
        )
        .fill(fill)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(Spacing::RADIUS_MEDIUM))
        .min_size(vec2(0.0, Spacing::BUTTON_HEIGHT));

        ui.add(button)
    }
}
