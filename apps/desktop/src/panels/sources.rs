use egui::{Align, Layout, ScrollArea, Ui};

use crate::{
    state::{StudioState, source::SourceKind},
    theme::{Icon, IconPainter, ThemeColors},
};

pub struct SourcesPanel;

// Draft is never written to StudioState until explicitly committed.
#[derive(Clone, PartialEq)]
pub(crate) struct VisualDraft {
    pub scene_id: u64,
    pub source: crate::state::source::Source,
}

pub(crate) fn visual_draft_key() -> egui::Id {
    egui::Id::new("source_visual_draft_live")
}

pub(crate) fn live_draft(ctx: &egui::Context, state: &StudioState) -> Option<VisualDraft> {
    let draft = ctx.data(|data| data.get_temp::<VisualDraft>(visual_draft_key()))?;
    if state.selected_scene != Some(draft.scene_id)
        || state.selected_source != Some(draft.source.id)
    {
        return None;
    }
    state
        .active_scene()?
        .sources
        .iter()
        .find(|s| s.id == draft.source.id && !s.locked)?;
    Some(draft)
}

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

        let selected = state.selected_source;
        let draft_key = visual_draft_key();
        let scene_id = state.selected_scene;
        let ctx = ui.ctx().clone();
        if let Some(source) = state
            .active_scene_mut()
            .and_then(|scene| {
                scene
                    .sources
                    .iter_mut()
                    .find(|source| Some(source.id) == selected)
            })
            .filter(|source| matches!(source.kind, SourceKind::Color | SourceKind::Image))
        {
            let mut draft = ctx
                .data(|data| data.get_temp::<VisualDraft>(draft_key))
                .filter(|draft| Some(draft.scene_id) == scene_id && draft.source.id == source.id)
                .map(|draft| draft.source);
            if ui.button("Visual properties").clicked() {
                draft = Some(source.clone());
            }
            if let Some(mut draft) = draft {
                let previous = draft.clone();
                let mut open = true;
                let mut close = false;
                egui::Window::new("Visual properties")
                    .id(egui::Id::new(("source_visual_window", source.id)))
                    .open(&mut open)
                    .vscroll(true)
                    .show(&ctx, |ui| {
                        ui.label(&source.name);
                        ui.label("Live preview — Apply Changes to save; Cancel to discard.");
                        ui.add_enabled_ui(!source.locked, |ui| {
                            if source.kind == SourceKind::Color {
                                ui.label("Color (live preview)");
                                ui.color_edit_button_rgba_unmultiplied(&mut draft.visual.color);
                                // Direct channel controls also work without the popup picker.
                                for (i, label) in
                                    ["Red", "Green", "Blue", "Alpha"].into_iter().enumerate()
                                {
                                    ui.add(
                                        egui::Slider::new(&mut draft.visual.color[i], 0.0..=1.0)
                                            .text(label),
                                    );
                                }
                                ui.horizontal(|ui| {
                                    ui.label("Applied color");
                                    let mut applied = source.visual.color;
                                    ui.add_enabled_ui(false, |ui| {
                                        ui.color_edit_button_rgba_unmultiplied(&mut applied);
                                    });
                                });
                                if ui.button("Apply Color").clicked() {
                                    source.visual.color = draft.visual.color;
                                    ctx.request_repaint();
                                }
                            } else {
                                if ui.button("Choose PNG image").clicked() {
                                    if let Some(path) = rfd::FileDialog::new()
                                        .add_filter("PNG", &["png"])
                                        .pick_file()
                                    {
                                        draft.visual.image_path =
                                            path.to_string_lossy().into_owned();
                                    }
                                }
                                ui.label(&draft.visual.image_path);
                                if ui.button("Clear image").clicked() {
                                    draft.visual.image_path.clear();
                                }
                            }
                            ui.checkbox(&mut draft.horizontal_enabled, "Horizontal");
                            ui.checkbox(&mut draft.vertical_enabled, "Vertical");
                            for (name, t) in [
                                ("Horizontal transform", &mut draft.horizontal_transform),
                                ("Vertical transform", &mut draft.vertical_transform),
                            ] {
                                ui.collapsing(name, |ui| {
                                    for (label, value, range) in [
                                        ("X", &mut t.x, -2.0..=2.0),
                                        ("Y", &mut t.y, -2.0..=2.0),
                                        ("Width", &mut t.width, 0.01..=4.0),
                                        ("Height", &mut t.height, 0.01..=4.0),
                                        ("Rotation °", &mut t.rotation, -360.0..=360.0),
                                        ("Opacity", &mut t.opacity, 0.0..=1.0),
                                    ] {
                                        ui.add(egui::Slider::new(value, range).text(label));
                                    }
                                });
                            }
                            egui::ComboBox::from_id_salt("fit")
                                .selected_text(match draft.visual.fit {
                                    1 => "Fit",
                                    2 => "Fill",
                                    _ => "Stretch",
                                })
                                .show_ui(ui, |ui| {
                                    for (i, n) in [(0, "Stretch"), (1, "Fit"), (2, "Fill")] {
                                        ui.selectable_value(&mut draft.visual.fit, i, n);
                                    }
                                });
                            for (vertical, label) in
                                [(false, "Horizontal crop"), (true, "Vertical crop")]
                            {
                                ui.collapsing(label, |ui| {
                                    let mut crop = draft.crop(vertical);
                                    let c = &mut crop;
                                    ui.add(egui::Slider::new(&mut c[0], 0.0..=0.99).text("Crop X"));
                                    ui.add(egui::Slider::new(&mut c[1], 0.0..=0.99).text("Crop Y"));
                                    let max_w = 1.0 - c[0];
                                    let max_h = 1.0 - c[1];
                                    c[2] = c[2].clamp(0.01, max_w.max(0.01));
                                    c[3] = c[3].clamp(0.01, max_h.max(0.01));
                                    ui.add(
                                        egui::Slider::new(&mut c[2], 0.01..=max_w.max(0.01))
                                            .text("Crop width"),
                                    );
                                    ui.add(
                                        egui::Slider::new(&mut c[3], 0.01..=max_h.max(0.01))
                                            .text("Crop height"),
                                    );
                                    if ui.button("Reset crop").clicked() {
                                        crop = [0., 0., 1., 1.];
                                    }
                                    if crop != draft.crop(vertical) {
                                        draft.set_crop(vertical, crop);
                                    }
                                });
                            }
                            ui.checkbox(&mut draft.visual.circle, "Circular mask");
                            ui.add(
                                egui::Slider::new(&mut draft.visual.radius, 0.0..=0.5)
                                    .text("Corner radius"),
                            );
                            ui.add(
                                egui::Slider::new(&mut draft.visual.border, 0.0..=0.5)
                                    .text("Border"),
                            );
                            ui.color_edit_button_rgba_unmultiplied(&mut draft.visual.border_color);
                            ui.separator();
                            if ui.button("Apply Changes").clicked() {
                                source.visual = draft.visual.clone();
                                source.horizontal_crop = draft.horizontal_crop;
                                source.vertical_crop = draft.vertical_crop;
                                source.horizontal_enabled = draft.horizontal_enabled;
                                source.vertical_enabled = draft.vertical_enabled;
                                source.horizontal_transform = draft.horizontal_transform;
                                source.vertical_transform = draft.vertical_transform;
                                close = true;
                                ctx.request_repaint();
                            }
                        });
                        if ui.button("Cancel").clicked() {
                            close = true;
                        }
                    });
                let changed = previous != draft;
                ctx.data_mut(|data| {
                    if open && !close {
                        if let Some(scene_id) = scene_id {
                            data.insert_temp(
                                draft_key,
                                VisualDraft {
                                    scene_id,
                                    source: draft,
                                },
                            );
                        }
                    } else {
                        data.remove::<VisualDraft>(draft_key);
                    }
                });
                if changed || !open || close {
                    ctx.request_repaint();
                }
            } else {
                ctx.data_mut(|data| data.remove::<VisualDraft>(draft_key));
            }
        } else {
            ctx.data_mut(|data| data.remove::<VisualDraft>(draft_key));
        }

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
            ctx.data_mut(|data| data.remove::<VisualDraft>(draft_key));
            ctx.request_repaint();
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
