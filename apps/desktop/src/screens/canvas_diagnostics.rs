use egui::{Color32, ComboBox, Grid, RichText, Ui};

use streamforge_renderer::{CanvasTestPattern, ForgeRenderer};

pub struct CanvasDiagnosticsScreen;

impl CanvasDiagnosticsScreen {
    pub fn show(ui: &mut Ui, renderer: &mut ForgeRenderer) {
        ui.heading("Horizontal Canvas");

        let Some(canvas) = renderer.horizontal_canvas() else {
            ui.colored_label(Color32::RED, "Canvas is not initialized");

            return;
        };

        let resolution = canvas.resolution();

        let stats = canvas.stats();

        let dirty = canvas.is_dirty();

        let resource_id = canvas.target().id();

        let previous_pattern = canvas.pattern();

        let mut pattern = previous_pattern;

        ui.colored_label(
            if renderer.is_ready() {
                Color32::GREEN
            } else {
                Color32::RED
            },
            if renderer.is_ready() {
                "READY"
            } else {
                "ERROR"
            },
        );

        ui.separator();

        Grid::new("horizontal_canvas_diagnostics")
            .num_columns(2)
            .striped(true)
            .spacing([16.0, 6.0])
            .show(ui, |ui| {
                ui.label("Resolution");

                ui.label(format!("{} × {}", resolution.width, resolution.height,));

                ui.end_row();

                ui.label("Texture format");
                ui.label("RGBA8 Unorm");
                ui.end_row();

                ui.label("Resource ID");
                ui.label(resource_id.to_string());
                ui.end_row();

                ui.label("Target memory");

                ui.label(format!("{:.2} MiB", stats.target_memory_mib(),));

                ui.end_row();

                ui.label("Uniform buffer");
                ui.label("16 B");
                ui.end_row();

                ui.label("Dirty");
                ui.label(dirty.to_string());
                ui.end_row();

                ui.label("Submitted frames");

                ui.label(stats.submitted_frames.to_string());

                ui.end_row();

                ui.label("Render passes");

                ui.label(stats.render_passes.to_string());

                ui.end_row();

                ui.label("Skipped updates");

                ui.label(stats.skipped_frames.to_string());

                ui.end_row();

                ui.label("Resize count");

                ui.label(stats.resize_count.to_string());

                ui.end_row();

                ui.label("Pattern changes");

                ui.label(stats.pattern_changes.to_string());

                ui.end_row();

                ui.label("Last submission");

                ui.label(format!("{:.3} ms", stats.last_submission_ms,));

                ui.end_row();

                ui.label("Preview CPU readback");
                ui.label("Disabled");
                ui.end_row();
            });

        ui.separator();

        ui.label(RichText::new("Test Pattern").strong());

        ComboBox::from_id_salt("horizontal_canvas_pattern")
            .selected_text(pattern.label())
            .show_ui(ui, |ui| {
                for item in CanvasTestPattern::ALL {
                    ui.selectable_value(&mut pattern, item, item.label());
                }
            });

        if pattern != previous_pattern {
            match renderer.set_horizontal_canvas_pattern(pattern) {
                Ok(()) => {
                    ui.ctx().request_repaint();
                }

                Err(error) => {
                    tracing::error!(
                        %error,
                        "Unable to change canvas pattern"
                    );
                }
            }
        }

        ui.add_space(8.0);

        if ui.button("Force Render").clicked() {
            renderer.invalidate_horizontal_canvas();

            ui.ctx().request_repaint();
        }

        ui.separator();

        ui.small(
            "Static GPU test pattern. \
             Real capture sources are not active yet.",
        );

        ui.small(
            "Submission time measures CPU command \
             preparation and submission, not GPU execution.",
        );
    }
}
