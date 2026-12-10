use egui::{Color32, RichText, Ui};

use streamforge_renderer::{ForgeRenderer, MIB, PoolStats};

pub struct ResourceDiagnosticsScreen;

impl ResourceDiagnosticsScreen {
    pub fn show(ui: &mut Ui, renderer: &mut ForgeRenderer, error_message: &mut Option<String>) {
        let stats = renderer.resource_stats();

        let budget = renderer.memory_budget();

        ui.heading("GPU Resource Manager");

        ui.label(RichText::new("Estimated managed GPU memory").small());

        ui.separator();

        egui::Grid::new("gpu_resource_memory")
            .num_columns(2)
            .spacing([16.0, 8.0])
            .show(ui, |ui| {
                Self::metric(
                    ui,
                    "Managed memory",
                    Self::format_bytes(stats.total_bytes()),
                );

                Self::metric(
                    ui,
                    "Active memory",
                    Self::format_bytes(stats.active_bytes()),
                );

                Self::metric(
                    ui,
                    "Cached memory",
                    Self::format_bytes(stats.cached_bytes()),
                );

                Self::metric(ui, "Peak memory", Self::format_bytes(stats.peak_bytes));

                Self::metric(ui, "Total resources", stats.total_resources().to_string());
            });

        ui.separator();

        ui.heading("Memory Budget");

        let usage = stats.total_bytes() as f64 / budget.max_total_bytes as f64;

        ui.add(
            egui::ProgressBar::new(usage.clamp(0.0, 1.0) as f32).text(format!(
                "{} / {} MiB",
                Self::format_bytes(stats.total_bytes(),),
                budget.max_total_bytes / MIB,
            )),
        );

        ui.label(format!(
            "Cache limit: {} MiB",
            budget.max_cached_bytes / MIB,
        ));

        ui.label(format!(
            "Idle lifetime: {:.1} seconds",
            budget.max_idle_time.as_secs_f64(),
        ));

        ui.separator();

        Self::show_pool(ui, "Texture Pool", "texture_pool_stats", stats.textures);

        ui.separator();

        Self::show_pool(ui, "Buffer Pool", "buffer_pool_stats", stats.buffers);

        ui.separator();

        ui.heading("Global Statistics");

        egui::Grid::new("global_resource_stats")
            .num_columns(2)
            .show(ui, |ui| {
                Self::metric(ui, "Allocations", stats.total_allocations().to_string());

                Self::metric(ui, "Reuses", stats.total_reuses().to_string());

                Self::metric(ui, "Evictions", stats.total_evictions().to_string());

                Self::metric(
                    ui,
                    "Rejected allocations",
                    stats.rejected_allocations.to_string(),
                );
            });

        ui.separator();

        ui.heading("Resource Diagnostic");

        if let Some(report) = renderer.resource_diagnostic_report() {
            let color = if report.passed {
                Color32::from_rgb(54, 201, 143)
            } else {
                Color32::from_rgb(239, 68, 68)
            };

            ui.colored_label(color, if report.passed { "PASSED" } else { "FAILED" });

            ui.label(format!("Texture reused: {}", report.texture_reused,));

            ui.label(format!("Buffer reused: {}", report.buffer_reused,));

            ui.label(format!("Stale IDs rejected: {}", report.stale_ids_rejected,));

            ui.label(format!(
                "Active resources restored: {}",
                report.active_resources_restored,
            ));

            ui.label(format!("New allocations: {}", report.allocation_delta,));

            ui.label(format!("Resource reuses: {}", report.reuse_delta,));

            ui.label(format!("Diagnostic time: {:.3} ms", report.elapsed_ms,));
        } else {
            ui.label("Resource test has not been run.");
        }

        ui.add_space(8.0);

        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(renderer.is_ready(), egui::Button::new("Run Resource Test"))
                .clicked()
            {
                match renderer.run_resource_diagnostic() {
                    Ok(_) => {
                        *error_message = None;
                    }

                    Err(error) => {
                        *error_message = Some(error.to_string());
                    }
                }

                ui.ctx().request_repaint();
            }

            if ui.button("Clear Resource Pool").clicked() {
                renderer.clear_resource_cache();

                ui.ctx().request_repaint();
            }
        });

        if let Some(error) = error_message.as_ref() {
            ui.colored_label(Color32::from_rgb(239, 68, 68), error);
        }

        ui.add_space(8.0);

        ui.label(
            RichText::new(
                "Memory values are estimates for \
                 managed resources, not total VRAM.",
            )
            .small(),
        );
    }

    fn show_pool(ui: &mut Ui, title: &str, id: &str, stats: PoolStats) {
        ui.heading(title);

        egui::Grid::new(id)
            .num_columns(2)
            .spacing([16.0, 6.0])
            .show(ui, |ui| {
                Self::metric(ui, "Active resources", stats.active_resources.to_string());

                Self::metric(ui, "Cached resources", stats.cached_resources.to_string());

                Self::metric(
                    ui,
                    "Estimated memory",
                    Self::format_bytes(stats.total_bytes()),
                );

                Self::metric(ui, "Allocations", stats.allocations.to_string());

                Self::metric(ui, "Reuses", stats.reuses.to_string());

                Self::metric(ui, "Releases", stats.releases.to_string());

                Self::metric(ui, "Evictions", stats.evictions.to_string());

                Self::metric(ui, "Reuse rate", format!("{:.1}%", stats.reuse_rate(),));
            });
    }

    fn metric(ui: &mut Ui, name: &str, value: String) {
        ui.label(name);

        ui.label(RichText::new(value).strong());

        ui.end_row();
    }

    fn format_bytes(bytes: u64) -> String {
        if bytes >= MIB {
            format!("{:.2} MiB", bytes as f64 / MIB as f64,)
        } else if bytes >= 1024 {
            format!("{:.2} KiB", bytes as f64 / 1024.0,)
        } else {
            format!("{bytes} B")
        }
    }
}
