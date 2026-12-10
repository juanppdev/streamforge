use egui::{Color32, Ui};

use crate::persistence::{StorageAction, StorageInfo};

pub struct StorageScreen;

impl StorageScreen {
    pub fn show(ui: &mut Ui, info: &StorageInfo) -> Option<StorageAction> {
        let mut action = None;

        ui.heading("Local Storage");

        ui.add_space(8.0);

        ui.label("Configuration directory");

        ui.label(egui::RichText::new(&info.directory).monospace().small());

        ui.add_space(8.0);

        Self::file_status(ui, "settings.json", info.primary_exists, info.primary_size);

        Self::file_status(
            ui,
            "settings.backup.json",
            info.backup_exists,
            info.backup_size,
        );

        ui.separator();

        ui.heading("Configuration");

        ui.label("Preferences are saved automatically.");

        if ui.button("Save Configuration").clicked() {
            action = Some(StorageAction::Save);
        }

        if ui.button("Export Configuration").clicked() {
            action = Some(StorageAction::Export);
        }

        if ui.button("Import Configuration").clicked() {
            action = Some(StorageAction::Import);
        }

        ui.separator();

        ui.heading("Backup Management");

        if ui.button("Create Backup").clicked() {
            action = Some(StorageAction::CreateBackup);
        }

        if ui
            .add_enabled(info.backup_exists, egui::Button::new("Restore Backup"))
            .clicked()
        {
            action = Some(StorageAction::RestoreBackup);
        }

        ui.label(
            egui::RichText::new(
                "The local backup is rotated \
                 when preferences are saved.",
            )
            .small(),
        );

        ui.separator();

        if ui.button("Open Storage Folder").clicked() {
            action = Some(StorageAction::OpenFolder);
        }

        ui.add_space(8.0);

        if ui
            .button(
                egui::RichText::new("Reset Configuration").color(Color32::from_rgb(239, 68, 68)),
            )
            .clicked()
        {
            action = Some(StorageAction::Reset);
        }

        action
    }

    fn file_status(ui: &mut Ui, name: &str, exists: bool, size: Option<u64>) {
        ui.group(|ui| {
            ui.horizontal(|ui| {
                ui.strong(name);

                if exists {
                    ui.colored_label(Color32::from_rgb(54, 201, 143), "Available");
                } else {
                    ui.colored_label(Color32::from_rgb(245, 185, 66), "Missing");
                }
            });

            if let Some(bytes) = size {
                ui.label(format!("Size: {:.2} KiB", bytes as f64 / 1024.0,));
            }
        });
    }
}
