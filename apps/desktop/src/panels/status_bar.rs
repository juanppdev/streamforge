use egui::{Align, Color32, Layout, RichText, Ui};

use streamforge_renderer::GpuInfo;

use crate::performance::PerformanceStats;

pub struct StatusBar;

impl StatusBar {
    pub fn show(ui: &mut Ui, stats: PerformanceStats, gpu: &GpuInfo, low_power_mode: bool) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Not streaming").color(Color32::GRAY));

            ui.separator();

            ui.label(
                RichText::new(format!("{} · {}", gpu.name, gpu.backend))
                    .small()
                    .color(Color32::from_rgb(145, 150, 170)),
            );

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                Self::metric(ui, format!("RAM {:.1} MiB", stats.memory_mb));

                ui.separator();

                Self::metric(ui, format!("CPU {:.1}%", stats.cpu_usage));

                ui.separator();

                Self::metric(ui, format!("UI {:.0} FPS", stats.fps));

                if low_power_mode {
                    ui.separator();

                    ui.label(
                        RichText::new("Low Power")
                            .small()
                            .color(Color32::from_rgb(88, 205, 145)),
                    );
                }
            });
        });
    }

    fn metric(ui: &mut Ui, value: String) {
        ui.label(
            RichText::new(value)
                .small()
                .color(Color32::from_rgb(180, 185, 202)),
        );
    }
}
