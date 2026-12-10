use egui::{ScrollArea, Ui};

use crate::state::StudioState;

pub struct ScenesPanel;

impl ScenesPanel {
    pub fn show(ui: &mut Ui, state: &mut StudioState) {
        ui.horizontal(|ui| {
            if ui.button("+").on_hover_text("Add scene").clicked() {
                let mut number = state.scenes.len() + 1;

                while state
                    .scenes
                    .iter()
                    .any(|scene| scene.name == format!("Scene {number}"))
                {
                    number += 1;
                }

                state.add_scene(format!("Scene {number}"));
            }

            ui.menu_button("Rename", |ui| {
                if let Some(scene) = state.active_scene_mut() {
                    ui.label("Scene name");

                    ui.text_edit_singleline(&mut scene.name);
                }
            });

            if ui
                .add_enabled(state.scenes.len() > 1, egui::Button::new("Delete"))
                .clicked()
            {
                if let Some(id) = state.selected_scene {
                    state.remove_scene(id);
                }
            }
        });

        ui.separator();

        let mut selected = None;

        ScrollArea::vertical()
            .id_salt("scenes_scroll")
            .show(ui, |ui| {
                for scene in &state.scenes {
                    let is_selected = state.selected_scene == Some(scene.id);

                    let label = if scene.name.trim().is_empty() {
                        "Unnamed scene"
                    } else {
                        &scene.name
                    };

                    if ui.selectable_label(is_selected, label).clicked() {
                        selected = Some(scene.id);
                    }
                }
            });

        if let Some(id) = selected {
            state.select_scene(id);
        }
    }
}
