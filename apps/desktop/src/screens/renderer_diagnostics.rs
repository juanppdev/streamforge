use egui::{Color32, Context, RichText, Window};

use streamforge_renderer::{ForgeRenderer, RendererState};

use crate::screens::resource_diagnostics::ResourceDiagnosticsScreen;

use crate::screens::canvas_diagnostics::CanvasDiagnosticsScreen;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RendererDiagnosticsTab {
    #[default]
    Gpu,

    Resources,

    Canvas,
}

pub struct RendererDiagnosticsScreen;

impl RendererDiagnosticsScreen {
    pub fn show(
        ctx: &Context,
        open: &mut bool,
        renderer: &mut ForgeRenderer,
        error_message: &mut Option<String>,
        tab: &mut RendererDiagnosticsTab,
        resource_error: &mut Option<String>,
    ) {
        if !*open {
            return;
        }

        let mut run_requested = false;

        Window::new("Renderer Diagnostics")
            .id(egui::Id::new("renderer_diagnostics"))
            .open(open)
            .default_width(420.0)
            .resizable(true)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.selectable_value(tab, RendererDiagnosticsTab::Gpu, "GPU Diagnostics");

                    ui.selectable_value(tab, RendererDiagnosticsTab::Resources, "Resources");
                });

                ui.separator();

                if *tab == RendererDiagnosticsTab::Resources {
                    egui::ScrollArea::vertical()
                        .max_height(560.0)
                        .show(ui, |ui| {
                            ResourceDiagnosticsScreen::show(ui, renderer, resource_error);
                        });

                    return;
                }

                if *tab == RendererDiagnosticsTab::Canvas {
                    egui::ScrollArea::vertical()
                        .max_height(560.0)
                        .show(ui, |ui| {
                            CanvasDiagnosticsScreen::show(ui, renderer);
                        });

                    return;
                }

                let state = renderer.state();

                let status_color = match state {
                    RendererState::Ready => Color32::from_rgb(54, 201, 143),

                    RendererState::Error => Color32::from_rgb(239, 68, 68),

                    _ => Color32::from_rgb(245, 185, 66),
                };

                ui.colored_label(status_color, format!("● {state:?}"));

                ui.separator();

                ui.heading("Graphics Device");

                let context = renderer.context();

                let info = context.info();

                egui::Grid::new("renderer_device_info")
                    .num_columns(2)
                    .spacing([16.0, 8.0])
                    .show(ui, |ui| {
                        ui.label("GPU");
                        ui.label(&info.name);
                        ui.end_row();

                        ui.label("Backend");
                        ui.label(&info.backend);
                        ui.end_row();

                        ui.label("Vendor");
                        ui.label(info.vendor_name());
                        ui.end_row();

                        ui.label("Device type");
                        ui.label(&info.device_type);
                        ui.end_row();

                        ui.label("GPU context");
                        ui.label("Shared with eframe");
                        ui.end_row();

                        ui.label("Max texture size");
                        ui.label(format!("{} px", context.max_texture_size(),));
                        ui.end_row();
                    });

                ui.separator();

                ui.heading("GPU Diagnostic");

                if let Some(report) = renderer.diagnostic_report() {
                    let color = Color32::from_rgba_unmultiplied(
                        report.actual_pixel[0],
                        report.actual_pixel[1],
                        report.actual_pixel[2],
                        report.actual_pixel[3],
                    );

                    ui.horizontal(|ui| {
                        let (rect, _) =
                            ui.allocate_exact_size(egui::vec2(72.0, 72.0), egui::Sense::hover());

                        ui.painter().rect_filled(rect, 4.0, color);

                        ui.vertical(|ui| {
                            ui.colored_label(
                                if report.passed {
                                    Color32::from_rgb(54, 201, 143)
                                } else {
                                    Color32::from_rgb(239, 68, 68)
                                },
                                if report.passed { "PASSED" } else { "FAILED" },
                            );

                            ui.label(format!(
                                "Verified: {} / {} pixels",
                                report.checked_pixels - report.mismatched_pixels,
                                report.checked_pixels,
                            ));

                            ui.label(format!("Mismatches: {}", report.mismatched_pixels,));
                        });
                    });

                    ui.label(format!("Expected: {:?}", report.expected_pixel,));

                    ui.label(format!("Actual: {:?}", report.actual_pixel,));

                    ui.label(format!("Diagnostic time: {:.3} ms", report.elapsed_ms,));
                } else {
                    ui.label("No diagnostic report available.");
                }

                ui.separator();

                ui.heading("Renderer Statistics");

                let stats = renderer.stats();

                ui.horizontal(|ui| {
                    ui.selectable_value(tab, RendererDiagnosticsTab::Gpu, "GPU");

                    ui.selectable_value(tab, RendererDiagnosticsTab::Resources, "Resources");

                    ui.selectable_value(tab, RendererDiagnosticsTab::Canvas, "Canvas");
                });

                egui::Grid::new("renderer_statistics")
                    .num_columns(2)
                    .show(ui, |ui| {
                        ui.label("Submitted frames");
                        ui.label(stats.submitted_frames.to_string());
                        ui.end_row();

                        ui.label("Render passes");
                        ui.label(stats.submitted_render_passes.to_string());
                        ui.end_row();

                        ui.label("Diagnostic runs");
                        ui.label(stats.diagnostic_runs.to_string());
                        ui.end_row();

                        ui.label("Successful diagnostics");
                        ui.label(stats.diagnostic_successes.to_string());
                        ui.end_row();

                        ui.label("Failed diagnostics");
                        ui.label(stats.diagnostic_failures.to_string());
                        ui.end_row();
                    });

                ui.separator();

                if ui.button("Run GPU Diagnostic").clicked() {
                    run_requested = true;
                }

                if let Some(error) = error_message.as_ref() {
                    ui.label(RichText::new(error).color(Color32::from_rgb(239, 68, 68)));
                }

                ui.label(
                    RichText::new(
                        "Diagnostic mode only. \
                         Video composition is not active.",
                    )
                    .small(),
                );
            });

        if run_requested {
            match renderer.run_diagnostic() {
                Ok(_) => {
                    *error_message = None;
                }

                Err(error) => {
                    *error_message = Some(error.to_string());
                }
            }

            ctx.request_repaint();
        }
    }
}
