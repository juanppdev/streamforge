use egui::{RichText, Ui};

use crate::{
    components::{ButtonVariant, ForgeButton},
    state::{SessionStatus, StudioState},
    theme::ThemeColors,
};

pub struct ControlsPanel;

impl ControlsPanel {
    pub fn show(ui: &mut Ui, state: &mut StudioState, colors: &ThemeColors) {
        let stream_requested = state.streaming == SessionStatus::Requested;

        let stream_label = if stream_requested {
            "Cancel Stream Request"
        } else {
            "Start Streaming"
        };

        let stream_variant = if stream_requested {
            ButtonVariant::Danger
        } else {
            ButtonVariant::Primary
        };

        if ForgeButton::show(ui, stream_label, stream_variant, colors).clicked() {
            state.toggle_streaming();
        }

        let recording_requested = state.recording == SessionStatus::Requested;

        let recording_label = if recording_requested {
            "Cancel Record Request"
        } else {
            "Start Recording"
        };

        let recording_variant = if recording_requested {
            ButtonVariant::Danger
        } else {
            ButtonVariant::Secondary
        };

        if ForgeButton::show(ui, recording_label, recording_variant, colors).clicked() {
            state.toggle_recording();
        }

        ui.add_enabled(false, egui::Button::new("Start Replay Buffer"))
            .on_disabled_hover_text("Available in phase E.7");

        ui.separator();

        ui.checkbox(&mut state.show_chat, "Show Multichat");

        if ForgeButton::show(ui, "Settings", ButtonVariant::Secondary, colors).clicked() {
            state.show_settings = true;
        }

        if let Some(notification) = &state.notification {
            ui.separator();

            ui.label(RichText::new(notification).small().color(colors.warning));

            if ui.small_button("Dismiss").clicked() {
                state.notification = None;
            }
        }
    }
}
