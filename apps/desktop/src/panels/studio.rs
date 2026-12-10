use egui::{ScrollArea, Ui, vec2};

use streamforge_renderer::Canvas;

use crate::{
    components::PanelCard,
    panels::{
        AudioMixerPanel, ControlsPanel, DestinationsPanel, MultichatPanel, PreviewPanel,
        ScenesPanel, SourcesPanel,
    },
    state::StudioState,
    theme::ThemeColors,
};

pub struct StudioPanel;

impl StudioPanel {
    pub fn show(
        ui: &mut Ui,
        state: &mut StudioState,
        horizontal: &Canvas,
        vertical: &Canvas,
        colors: &ThemeColors,
    ) {
        let available = ui.available_size();

        let gap = 8.0;

        let top_height = (available.y * 0.56).max(180.0);

        let bottom_height = (available.y - top_height - gap).max(230.0);

        ScrollArea::both()
            .id_salt("studio_workspace")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = vec2(gap, gap);

                let workspace_width = available.x.max(1120.0);

                let chat_width = if state.show_chat {
                    (workspace_width * 0.25).clamp(240.0, 380.0)
                } else {
                    0.0
                };

                let preview_width = if state.show_chat {
                    workspace_width - chat_width - gap
                } else {
                    workspace_width
                };

                ui.horizontal_top(|ui| {
                    PanelCard::show(
                        ui,
                        "Program Preview",
                        vec2(preview_width, top_height),
                        colors,
                        |ui| {
                            PreviewPanel::show(ui, horizontal, vertical, colors);
                        },
                    );

                    if state.show_chat {
                        PanelCard::show(
                            ui,
                            "Multichat",
                            vec2(chat_width, top_height),
                            colors,
                            |ui| {
                                MultichatPanel::show(ui, state, colors);
                            },
                        );
                    }
                });

                let content_width = workspace_width - gap * 4.0;

                ui.horizontal_top(|ui| {
                    PanelCard::show(
                        ui,
                        "Scenes",
                        vec2(content_width * 0.17, bottom_height),
                        colors,
                        |ui| {
                            ScenesPanel::show(ui, state);
                        },
                    );

                    PanelCard::show(
                        ui,
                        "Sources",
                        vec2(content_width * 0.23, bottom_height),
                        colors,
                        |ui| {
                            SourcesPanel::show(ui, state, colors);
                        },
                    );

                    PanelCard::show(
                        ui,
                        "Audio Mixer",
                        vec2(content_width * 0.20, bottom_height),
                        colors,
                        |ui| {
                            AudioMixerPanel::show(ui, state, colors);
                        },
                    );

                    PanelCard::show(
                        ui,
                        "Destinations",
                        vec2(content_width * 0.20, bottom_height),
                        colors,
                        |ui| {
                            DestinationsPanel::show(ui, state, colors);
                        },
                    );

                    PanelCard::show(
                        ui,
                        "Controls",
                        vec2(content_width * 0.20, bottom_height),
                        colors,
                        |ui| {
                            ScrollArea::vertical()
                                .id_salt("controls_scroll")
                                .show(ui, |ui| {
                                    ControlsPanel::show(ui, state, colors);
                                });
                        },
                    );
                });
            });
    }
}
