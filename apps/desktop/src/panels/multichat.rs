use egui::{RichText, ScrollArea, Ui};

use crate::{
    state::StudioState,
    theme::{ThemeColors, colors::platform_color},
};

pub struct MultichatPanel;

impl MultichatPanel {
    pub fn show(ui: &mut Ui, state: &mut StudioState, colors: &ThemeColors) {
        let chat = &mut state.chat;

        ui.horizontal_wrapped(|ui| {
            ui.toggle_value(&mut chat.show_twitch, "Twitch");
            ui.toggle_value(&mut chat.show_kick, "Kick");
            ui.toggle_value(&mut chat.show_tiktok, "TikTok");
            ui.toggle_value(&mut chat.show_other, "Other");
        });

        ui.separator();

        ui.horizontal(|ui| {
            ui.checkbox(&mut chat.auto_scroll, "Auto-scroll");

            if ui.small_button("Clear").clicked() {
                chat.clear();
            }
        });

        ui.separator();

        let chat_height = (ui.available_height() - 115.0).max(40.0);

        ScrollArea::vertical()
            .id_salt("multichat_messages")
            .max_height(chat_height)
            .stick_to_bottom(chat.auto_scroll)
            .show(ui, |ui| {
                if chat.messages.is_empty() {
                    ui.label(
                        RichText::new("Waiting for messages...")
                            .small()
                            .color(colors.text_muted),
                    );
                }

                for message in &chat.messages {
                    if !chat.is_visible(message.platform) {
                        continue;
                    }

                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(&message.timestamp)
                                .small()
                                .color(colors.text_muted),
                        );

                        ui.label(
                            RichText::new(&message.username)
                                .strong()
                                .color(platform_color(message.platform)),
                        );
                    });

                    ui.label(&message.message);

                    ui.add_space(4.0);
                }
            });

        ui.separator();

        ui.collapsing("Chat overlay", |ui| {
            ui.checkbox(&mut chat.overlay_horizontal, "Horizontal output");

            ui.checkbox(&mut chat.overlay_vertical, "Vertical output");

            ui.checkbox(&mut chat.overlay_recording, "Recording");
        });
    }
}
