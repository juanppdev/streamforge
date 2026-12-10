use egui::{Align, Layout, RichText, Ui};

use streamforge_core::constants::APP_VERSION;

use crate::{
    components::{ButtonVariant, ForgeButton},
    theme::{
        AccentColor, Icon, IconPainter, Spacing, ThemeColors, ThemeMode, ThemeSettings, Typography,
    },
};

pub struct HeaderPanel;

impl HeaderPanel {
    pub fn show(
        ui: &mut Ui,
        vertical_enabled: &mut bool,
        low_power_mode: &mut bool,
        theme_settings: &mut ThemeSettings,
        colors: &ThemeColors,
    ) {
        ui.horizontal(|ui| {
            IconPainter::show(ui, Icon::Layers, 24.0, colors.primary);

            ui.label(
                RichText::new("StreamForge")
                    .size(Typography::HEADING)
                    .strong()
                    .color(colors.text),
            );

            ui.label(
                RichText::new(format!("v{}", APP_VERSION))
                    .small()
                    .color(colors.text_muted),
            );

            ui.separator();

            ui.label(RichText::new("Studio").color(colors.text_secondary));

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                Self::appearance_menu(ui, theme_settings, colors);

                ui.separator();

                let power_variant = if *low_power_mode {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Secondary
                };

                if ForgeButton::show(ui, "Low Power", power_variant, colors).clicked() {
                    *low_power_mode = !*low_power_mode;
                }

                let vertical_variant = if *vertical_enabled {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Secondary
                };

                if ForgeButton::show(ui, "Vertical", vertical_variant, colors).clicked() {
                    *vertical_enabled = !*vertical_enabled;
                }
            });
        });
    }

    fn appearance_menu(ui: &mut Ui, settings: &mut ThemeSettings, colors: &ThemeColors) {
        ui.menu_button("Appearance", |ui| {
            ui.set_min_width(180.0);

            ui.label(RichText::new("Theme").strong().color(colors.text));

            ui.add_space(Spacing::XS);

            for mode in [ThemeMode::Dark, ThemeMode::Light, ThemeMode::System] {
                ui.radio_value(&mut settings.mode, mode, mode.label());
            }

            ui.separator();

            ui.label(RichText::new("Accent color").strong().color(colors.text));

            ui.add_space(Spacing::XS);

            for accent in AccentColor::ALL {
                ui.horizontal(|ui| {
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());

                    ui.painter()
                        .circle_filled(rect.center(), 7.0, accent.color());

                    ui.radio_value(&mut settings.accent, accent, accent.label());
                });
            }

            ui.separator();

            if ui.button("Reset appearance").clicked() {
                *settings = ThemeSettings::default();
            }
        });
    }
}
