use egui::{ComboBox, Context, DragValue, Ui, Window};

use crate::{
    persistence::{StorageAction, StorageInfo},
    screens::storage::StorageScreen,
    state::StudioState,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsTab {
    #[default]
    Video,
    Storage,
    Updates,
}

pub struct SettingsScreen;

impl SettingsScreen {
    pub fn show(
        ctx: &Context,
        state: &mut StudioState,
        tab: &mut SettingsTab,
        storage_info: &StorageInfo,
        updates: &mut crate::screens::updates::UpdatesScreen,
    ) -> Option<StorageAction> {
        if !state.show_settings {
            return None;
        }

        let mut open = state.show_settings;
        let mut close_requested = false;
        let mut action = None;

        Window::new("StreamForge Settings")
            .id(egui::Id::new("studio_settings"))
            .open(&mut open)
            .default_width(480.0)
            .resizable(true)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.selectable_value(tab, SettingsTab::Video, "Video");

                    ui.selectable_value(tab, SettingsTab::Storage, "Storage");
                    ui.selectable_value(tab, SettingsTab::Updates, "Updates");
                });

                ui.separator();

                egui::ScrollArea::vertical()
                    .max_height(520.0)
                    .show(ui, |ui| match *tab {
                        SettingsTab::Video => {
                            Self::video_settings(ui, state);
                        }

                        SettingsTab::Updates => updates.show(ui, ctx),
                        SettingsTab::Storage => {
                            action = StorageScreen::show(ui, storage_info);
                        }
                    });

                ui.separator();

                if ui.button("Done").clicked() {
                    close_requested = true;
                }
            });

        state.show_settings = open && !close_requested;

        action
    }

    fn video_settings(ui: &mut Ui, state: &mut StudioState) {
        ui.heading("Video");

        ui.separator();

        ui.label("Horizontal resolution");

        let mut horizontal = (state.video.horizontal_width, state.video.horizontal_height);

        ComboBox::from_id_salt("horizontal_resolution")
            .selected_text(format!("{} x {}", horizontal.0, horizontal.1,))
            .show_ui(ui, |ui| {
                for resolution in [(1280, 720), (1920, 1080), (2560, 1440), (3840, 2160)] {
                    ui.selectable_value(
                        &mut horizontal,
                        resolution,
                        format!("{} x {}", resolution.0, resolution.1,),
                    );
                }
            });

        state.video.horizontal_width = horizontal.0;
        state.video.horizontal_height = horizontal.1;

        ui.label("Vertical resolution");

        let mut vertical = (state.video.vertical_width, state.video.vertical_height);

        ComboBox::from_id_salt("vertical_resolution")
            .selected_text(format!("{} x {}", vertical.0, vertical.1,))
            .show_ui(ui, |ui| {
                for resolution in [(720, 1280), (1080, 1920), (1440, 2560), (2160, 3840)] {
                    ui.selectable_value(
                        &mut vertical,
                        resolution,
                        format!("{} x {}", resolution.0, resolution.1,),
                    );
                }
            });

        state.video.vertical_width = vertical.0;
        state.video.vertical_height = vertical.1;

        ui.separator();

        ui.label("Frame rate");

        ComboBox::from_id_salt("video_fps")
            .selected_text(format!("{} FPS", state.video.fps,))
            .show_ui(ui, |ui| {
                for fps in [24, 30, 48, 60] {
                    ui.selectable_value(&mut state.video.fps, fps, format!("{fps} FPS"));
                }
            });

        ui.horizontal(|ui| {
            ui.label("Default video bitrate");

            ui.add(
                DragValue::new(&mut state.video.bitrate_kbps)
                    .range(500..=50000)
                    .speed(100.0)
                    .suffix(" kbps"),
            );
        });

        if ui.button("Apply bitrate to all destinations").clicked() {
            for destination in &mut state.destinations {
                destination.bitrate_kbps = state.video.bitrate_kbps;
            }
        }

        ui.separator();

        ui.label("Encoder settings will be available in phase E.");

        if ui.button("Restore video defaults").clicked() {
            state.video = Default::default();
        }
    }
}
