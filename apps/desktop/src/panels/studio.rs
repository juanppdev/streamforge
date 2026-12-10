use egui::{Rect, ScrollArea, Sense, TextureId, Ui};

use streamforge_renderer::Canvas;

use crate::{
    components::PanelCard,
    layout::{
        DEFAULT_PANEL_WEIGHTS, LayoutState, MIN_BOTTOM_HEIGHT, MIN_CHAT_WIDTH, MIN_PREVIEW_HEIGHT,
        MIN_PREVIEW_WIDTH, ResizableSplitter, SPLITTER_SIZE, SplitterAxis, StudioGeometry,
        StudioPanelKind,
    },
    panels::{
        AudioMixerPanel, ControlsPanel, DestinationsPanel, LayoutToolbar, MultichatPanel,
        PreviewPanel, ScenesPanel, SourcesPanel,
    },
    state::StudioState,
    theme::ThemeColors,
};

pub struct StudioPanel;

impl StudioPanel {
    pub fn show(
        ui: &mut Ui,
        state: &mut StudioState,
        layout: &mut LayoutState,
        horizontal: &Canvas,
        vertical: &Canvas,
        horizontal_texture: Option<TextureId>,
        vertical_texture: Option<TextureId>,
        colors: &ThemeColors,
    ) {
        LayoutToolbar::show(ui, layout, state, colors);

        ui.separator();

        let available = ui.available_size();

        let minimum = StudioGeometry::minimum_size(layout, state.show_chat);

        let workspace_size = egui::vec2(available.x.max(minimum.x), available.y.max(minimum.y));

        ui.style_mut().spacing.scroll = egui::style::ScrollStyle::floating();

        ScrollArea::both()
            .id_salt("studio_workspace")
            .auto_shrink([false, false])
            .animated(false)
            .show(ui, |ui| {
                let (workspace, _) = ui.allocate_exact_size(workspace_size, Sense::hover());

                let geometry = StudioGeometry::calculate(
                    workspace.min,
                    workspace.size(),
                    layout,
                    state.show_chat,
                );

                Self::render_preview(
                    ui,
                    state,
                    &geometry,
                    horizontal,
                    vertical,
                    horizontal_texture,
                    vertical_texture,
                    colors,
                );

                Self::render_chat(ui, state, &geometry, colors);

                Self::render_bottom_panels(ui, state, &geometry, colors);

                Self::render_splitters(ui, layout, &geometry, colors);
            });
    }

    fn render_preview(
        ui: &mut Ui,
        state: &mut StudioState,
        geometry: &StudioGeometry,
        horizontal: &Canvas,
        vertical: &Canvas,
        horizontal_texture: Option<TextureId>,
        vertical_texture: Option<TextureId>,
        colors: &ThemeColors,
    ) {
        PanelCard::show_at(ui, "Program Preview", geometry.preview, colors, |ui| {
            PreviewPanel::show(
                ui,
                state,
                horizontal,
                vertical,
                horizontal_texture,
                vertical_texture,
                colors,
            );
        });
    }

    fn render_chat(
        ui: &mut Ui,
        state: &mut StudioState,
        geometry: &StudioGeometry,
        colors: &ThemeColors,
    ) {
        let Some(rect) = geometry.chat else {
            return;
        };

        PanelCard::show_at(ui, "Multichat", rect, colors, |ui| {
            MultichatPanel::show(ui, state, colors);
        });
    }

    fn render_bottom_panels(
        ui: &mut Ui,
        state: &mut StudioState,
        geometry: &StudioGeometry,
        colors: &ThemeColors,
    ) {
        for panel in geometry.bottom_panels.iter().flatten() {
            Self::render_panel(ui, state, panel.kind, panel.rect, colors);
        }
    }

    fn render_panel(
        ui: &mut Ui,
        state: &mut StudioState,
        kind: StudioPanelKind,
        rect: Rect,
        colors: &ThemeColors,
    ) {
        PanelCard::show_at(ui, kind.label(), rect, colors, |ui| match kind {
            StudioPanelKind::Scenes => {
                ScenesPanel::show(ui, state);
            }

            StudioPanelKind::Sources => {
                SourcesPanel::show(ui, state, colors);
            }

            StudioPanelKind::AudioMixer => {
                AudioMixerPanel::show(ui, state, colors);
            }

            StudioPanelKind::Destinations => {
                DestinationsPanel::show(ui, state, colors);
            }

            StudioPanelKind::Controls => {
                ScrollArea::vertical()
                    .id_salt("controls_scroll")
                    .show(ui, |ui| {
                        ControlsPanel::show(ui, state, colors);
                    });
            }
        });
    }

    fn render_splitters(
        ui: &mut Ui,
        layout: &mut LayoutState,
        geometry: &StudioGeometry,
        colors: &ThemeColors,
    ) {
        Self::resize_preview(ui, layout, geometry, colors);

        Self::resize_chat(ui, layout, geometry, colors);

        Self::resize_bottom_panels(ui, layout, geometry, colors);
    }

    fn resize_preview(
        ui: &mut Ui,
        layout: &mut LayoutState,
        geometry: &StudioGeometry,
        colors: &ThemeColors,
    ) {
        let Some(rect) = geometry.horizontal_splitter else {
            return;
        };

        let response = ResizableSplitter::show(
            ui,
            ui.id().with("preview_height_splitter"),
            rect,
            SplitterAxis::Vertical,
            layout.locked,
            colors,
        );

        if response.double_clicked {
            layout.set_preview_ratio(0.56);

            return;
        }

        if response.dragging && response.delta != 0.0 {
            let usable_height = geometry.workspace.height() - SPLITTER_SIZE;

            let new_height = (geometry.preview.height() + response.delta)
                .clamp(MIN_PREVIEW_HEIGHT, usable_height - MIN_BOTTOM_HEIGHT);

            layout.set_preview_ratio(new_height / usable_height);
        }
    }

    fn resize_chat(
        ui: &mut Ui,
        layout: &mut LayoutState,
        geometry: &StudioGeometry,
        colors: &ThemeColors,
    ) {
        let Some(rect) = geometry.chat_splitter else {
            return;
        };

        let Some(chat_rect) = geometry.chat else {
            return;
        };

        let response = ResizableSplitter::show(
            ui,
            ui.id().with("chat_width_splitter"),
            rect,
            SplitterAxis::Horizontal,
            layout.locked,
            colors,
        );

        if response.double_clicked {
            layout.set_chat_ratio(0.25);

            return;
        }

        if response.dragging && response.delta != 0.0 {
            let usable_width = geometry.workspace.width() - SPLITTER_SIZE;

            let new_width = (chat_rect.width() - response.delta)
                .clamp(MIN_CHAT_WIDTH, usable_width - MIN_PREVIEW_WIDTH);

            layout.set_chat_ratio(new_width / usable_width);
        }
    }

    fn resize_bottom_panels(
        ui: &mut Ui,
        layout: &mut LayoutState,
        geometry: &StudioGeometry,
        colors: &ThemeColors,
    ) {
        for splitter in geometry.bottom_splitters.iter().flatten() {
            let response = ResizableSplitter::show(
                ui,
                ui.id().with((
                    "bottom_splitter",
                    splitter.left.index(),
                    splitter.right.index(),
                )),
                splitter.rect,
                SplitterAxis::Horizontal,
                layout.locked,
                colors,
            );

            let left_index = splitter.left.index();
            let right_index = splitter.right.index();

            if response.double_clicked {
                let total_weight =
                    layout.panel_weights[left_index] + layout.panel_weights[right_index];

                let default_left = DEFAULT_PANEL_WEIGHTS[left_index];

                let default_right = DEFAULT_PANEL_WEIGHTS[right_index];

                let ratio = default_left / (default_left + default_right);

                layout.panel_weights[left_index] = total_weight * ratio;

                layout.panel_weights[right_index] = total_weight * (1.0 - ratio);

                continue;
            }

            if !response.dragging || response.delta == 0.0 {
                continue;
            }

            let Some(left_rect) = geometry.panel_rect(splitter.left) else {
                continue;
            };

            let Some(right_rect) = geometry.panel_rect(splitter.right) else {
                continue;
            };

            let left_min = splitter.left.min_width();

            let right_min = splitter.right.min_width();

            let combined_width = left_rect.width() + right_rect.width();

            let total_extra = combined_width - left_min - right_min;

            if total_extra <= 0.01 {
                continue;
            }

            let new_left_width =
                (left_rect.width() + response.delta).clamp(left_min, combined_width - right_min);

            let new_right_width = combined_width - new_left_width;

            layout.resize_pair(
                splitter.left,
                splitter.right,
                new_left_width - left_min,
                new_right_width - right_min,
            );
        }
    }
}
