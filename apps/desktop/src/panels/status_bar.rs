use egui::{Align, Layout, RichText, Ui};

use streamforge_renderer::GpuInfo;

use crate::{
    components::{Status, StatusIndicator},
    performance::PerformanceStats,
    theme::ThemeColors,
};

pub struct StatusBar;

impl StatusBar {
    pub fn show(
        ui: &mut Ui,
        stats: PerformanceStats,
        gpu: &GpuInfo,
        low_power_mode: bool,
        colors: &ThemeColors,
    ) {
        ui.horizontal(|ui| {
            StatusIndicator::show_with_label(ui, Status::Offline, "Not streaming", colors);

            ui.separator();

            ui.label(
                RichText::new(format!("{} · {}", gpu.name, gpu.backend,))
                    .small()
                    .color(colors.text_muted),
            );

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                Self::metric(ui, format!("RAM {:.1} MiB", stats.memory_mb,), colors);

                ui.separator();

                Self::metric(ui, format!("CPU {:.1}%", stats.cpu_usage,), colors);

                ui.separator();

                Self::metric(ui, format!("UI {:.0} Hz", stats.fps,), colors);

                if low_power_mode {
                    ui.separator();

                    ui.label(RichText::new("Low Power").small().color(colors.success));
                }
            });
        });
    }

    fn metric(ui: &mut Ui, value: String, colors: &ThemeColors) {
        ui.label(RichText::new(value).small().color(colors.text_secondary));
    }
}
