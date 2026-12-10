use egui::{Align, Layout, ScrollArea, Ui};

use crate::{
    state::{StudioState, source::SourceKind},
    theme::{Icon, IconPainter, ThemeColors},
};

pub struct SourcesPanel;

impl SourcesPanel {
    pub fn show(ui: &mut Ui, state: &mut StudioState, colors: &ThemeColors) {
        let mut add_kind = None;

        ui.horizontal(|ui| {
            ui.menu_button("+ Add", |ui| {
                for kind in SourceKind::ALL {
                    if ui.button(kind.label()).clicked() {
                        add_kind = Some(kind);
                        ui.close();
                    }
                }
            });

            if let Some(id) = state.selected_source {
                if ui.button("Up").clicked() {
                    state.move_source(id, -1);
                }

                if ui.button("Down").clicked() {
                    state.move_source(id, 1);
                }

                if ui.button("Delete").clicked() {
                    state.remove_source(id);
                }
            }
        });

        if let Some(kind) = add_kind {
            state.add_source(kind);
        }

        ui.separator();

        let selected_source = state.selected_source;

        let mut new_selection = None;

        if let Some(scene) = state.active_scene_mut() {
            ScrollArea::vertical()
                .id_salt("sources_scroll")
                .show(ui, |ui| {
                    for source in &mut scene.sources {
                        ui.push_id(source.id, |ui| {
                            ui.horizontal(|ui| {
                                let icon = match source.kind {
                                    SourceKind::Webcam => Icon::Camera,

                                    SourceKind::AudioInput => Icon::Microphone,

                                    SourceKind::ChatOverlay => Icon::Chat,

                                    SourceKind::DisplayCapture
                                    | SourceKind::WindowCapture
                                    | SourceKind::GameCapture => Icon::Monitor,

                                    _ => Icon::Layers,
                                };

                                IconPainter::show(ui, icon, 16.0, colors.text_muted);

                                let selected = selected_source == Some(source.id);

                                if ui.selectable_label(selected, &source.name).clicked() {
                                    new_selection = Some(source.id);
                                }

                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    let lock_icon = if source.locked {
                                        Icon::Lock
                                    } else {
                                        Icon::Unlock
                                    };

                                    if Self::icon_button(ui, lock_icon, colors)
                                        .on_hover_text("Lock source")
                                        .clicked()
                                    {
                                        source.locked = !source.locked;
                                    }

                                    let visibility_icon = if source.visible {
                                        Icon::Eye
                                    } else {
                                        Icon::EyeOff
                                    };

                                    if Self::icon_button(ui, visibility_icon, colors)
                                        .on_hover_text("Toggle visibility")
                                        .clicked()
                                    {
                                        source.visible = !source.visible;
                                    }
                                });
                            });
                        });
                    }

                    if scene.sources.is_empty() {
                        ui.label("No sources");
                    }
                });
        }

        if let Some(id) = new_selection {
            state.selected_source = Some(id);
        }
    }

    fn icon_button(ui: &mut Ui, icon: Icon, colors: &ThemeColors) -> egui::Response {
        let (rect, response) = ui.allocate_exact_size(egui::vec2(24.0, 24.0), egui::Sense::click());

        if response.hovered() {
            ui.painter().rect_filled(rect, 4.0, colors.hover);
        }

        IconPainter::paint(ui, rect.shrink(4.0), icon, colors.text_secondary);

        response
    }
}
