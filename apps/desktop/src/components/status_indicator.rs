use egui::{Color32, RichText, Sense, Ui, vec2};

use crate::theme::{ThemeColors, Typography};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Offline,
    Connecting,
    Connected,
    Live,
    Recording,
    Error,
}

impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Self::Offline => "Offline",
            Self::Connecting => "Connecting",
            Self::Connected => "Connected",
            Self::Live => "Live",
            Self::Recording => "Recording",
            Self::Error => "Error",
        }
    }

    pub fn color(self, colors: &ThemeColors) -> Color32 {
        match self {
            Self::Offline => colors.text_muted,
            Self::Connecting => colors.warning,
            Self::Connected => colors.success,

            Self::Live | Self::Recording | Self::Error => colors.danger,
        }
    }
}

pub struct StatusIndicator;

impl StatusIndicator {
    pub fn show(ui: &mut Ui, status: Status, colors: &ThemeColors) {
        Self::show_with_label(ui, status, status.label(), colors);
    }

    pub fn show_with_label(ui: &mut Ui, status: Status, label: &str, colors: &ThemeColors) {
        let color = status.color(colors);

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;

            let (rect, _) = ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());

            ui.painter().circle_filled(rect.center(), 4.0, color);

            ui.label(RichText::new(label).size(Typography::SMALL).color(color));
        });
    }
}
