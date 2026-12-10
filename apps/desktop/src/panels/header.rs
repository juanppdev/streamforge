use egui::{Align, Color32, Layout, RichText, Ui};

use streamforge_core::constants::APP_VERSION;

pub struct HeaderPanel;

impl HeaderPanel {
    pub fn show(ui: &mut Ui, vertical_enabled: &mut bool, low_power_mode: &mut bool) {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("StreamForge")
                    .size(20.0)
                    .strong()
                    .color(Color32::from_rgb(230, 231, 240)),
            );

            ui.label(
                RichText::new(format!("v{}", APP_VERSION))
                    .small()
                    .color(Color32::GRAY),
            );

            ui.separator();

            ui.label(RichText::new("Studio").color(Color32::GRAY));

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.toggle_value(low_power_mode, "Low Power");

                ui.separator();

                ui.toggle_value(vertical_enabled, "Vertical");
            });
        });
    }
}
