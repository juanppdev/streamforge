use egui::{Pos2, Rect, Vec2, pos2, vec2};

use super::state::{LayoutState, PANEL_COUNT, StudioPanelKind};

pub const SPLITTER_SIZE: f32 = 8.0;

pub const MIN_PREVIEW_HEIGHT: f32 = 200.0;
pub const MIN_BOTTOM_HEIGHT: f32 = 230.0;

pub const MIN_PREVIEW_WIDTH: f32 = 480.0;
pub const MIN_CHAT_WIDTH: f32 = 240.0;

#[derive(Debug, Clone, Copy)]
pub struct PanelGeometry {
    pub kind: StudioPanelKind,
    pub rect: Rect,
}

#[derive(Debug, Clone, Copy)]
pub struct PanelSplitterGeometry {
    pub left: StudioPanelKind,
    pub right: StudioPanelKind,
    pub rect: Rect,
}

#[derive(Debug, Clone)]
pub struct StudioGeometry {
    pub workspace: Rect,

    pub preview: Rect,

    pub chat: Option<Rect>,

    pub horizontal_splitter: Option<Rect>,

    pub chat_splitter: Option<Rect>,

    pub bottom_panels: [Option<PanelGeometry>; PANEL_COUNT],

    pub bottom_splitters: [Option<PanelSplitterGeometry>; PANEL_COUNT - 1],
}

impl StudioGeometry {
    pub fn minimum_size(layout: &LayoutState, show_chat: bool) -> Vec2 {
        let visible_count = layout.visible_count();

        let bottom_width: f32 = layout.visible_panels().map(|panel| panel.min_width()).sum();

        let splitter_width = visible_count.saturating_sub(1) as f32 * SPLITTER_SIZE;

        let top_width = if show_chat {
            MIN_PREVIEW_WIDTH + MIN_CHAT_WIDTH + SPLITTER_SIZE
        } else {
            MIN_PREVIEW_WIDTH
        };

        let minimum_width = top_width.max(bottom_width + splitter_width);

        let minimum_height = if visible_count > 0 {
            MIN_PREVIEW_HEIGHT + MIN_BOTTOM_HEIGHT + SPLITTER_SIZE
        } else {
            MIN_PREVIEW_HEIGHT
        };

        vec2(minimum_width, minimum_height)
    }

    pub fn calculate(origin: Pos2, available: Vec2, layout: &LayoutState, show_chat: bool) -> Self {
        let minimum = Self::minimum_size(layout, show_chat);

        let width = available.x.max(minimum.x);
        let height = available.y.max(minimum.y);

        let workspace = Rect::from_min_size(origin, vec2(width, height));

        let visible_count = layout.visible_count();

        let top_height = if visible_count == 0 {
            height
        } else {
            let usable_height = height - SPLITTER_SIZE;

            (usable_height * layout.preview_ratio)
                .clamp(MIN_PREVIEW_HEIGHT, usable_height - MIN_BOTTOM_HEIGHT)
        };

        let horizontal_splitter = if visible_count > 0 {
            Some(Rect::from_min_size(
                pos2(origin.x, origin.y + top_height),
                vec2(width, SPLITTER_SIZE),
            ))
        } else {
            None
        };

        let mut chat = None;
        let mut chat_splitter = None;

        let preview_width = if show_chat {
            let usable_width = width - SPLITTER_SIZE;

            let chat_width = (usable_width * layout.chat_ratio)
                .clamp(MIN_CHAT_WIDTH, usable_width - MIN_PREVIEW_WIDTH);

            let preview_width = usable_width - chat_width;

            chat_splitter = Some(Rect::from_min_size(
                pos2(origin.x + preview_width, origin.y),
                vec2(SPLITTER_SIZE, top_height),
            ));

            chat = Some(Rect::from_min_size(
                pos2(origin.x + preview_width + SPLITTER_SIZE, origin.y),
                vec2(chat_width, top_height),
            ));

            preview_width
        } else {
            width
        };

        let preview = Rect::from_min_size(origin, vec2(preview_width, top_height));

        let mut bottom_panels = [None; PANEL_COUNT];

        let mut bottom_splitters = [None; PANEL_COUNT - 1];

        if visible_count > 0 {
            let bottom_y = origin.y + top_height + SPLITTER_SIZE;

            let bottom_height = height - top_height - SPLITTER_SIZE;

            let usable_width = width - visible_count.saturating_sub(1) as f32 * SPLITTER_SIZE;

            let minimum_width: f32 = layout.visible_panels().map(|panel| panel.min_width()).sum();

            let extra_width = (usable_width - minimum_width).max(0.0);

            let total_weight: f32 = layout
                .visible_panels()
                .map(|panel| layout.panel_weights[panel.index()])
                .sum();

            let mut x = origin.x;

            let mut previous_panel: Option<StudioPanelKind> = None;

            let mut splitter_index = 0;

            for panel in layout.visible_panels() {
                if let Some(previous) = previous_panel {
                    let splitter_rect =
                        Rect::from_min_size(pos2(x, bottom_y), vec2(SPLITTER_SIZE, bottom_height));

                    bottom_splitters[splitter_index] = Some(PanelSplitterGeometry {
                        left: previous,
                        right: panel,
                        rect: splitter_rect,
                    });

                    splitter_index += 1;

                    x += SPLITTER_SIZE;
                }

                let weight = layout.panel_weights[panel.index()];

                let ratio = if total_weight > 0.0 {
                    weight / total_weight
                } else {
                    1.0 / visible_count as f32
                };

                let panel_width = panel.min_width() + extra_width * ratio;

                let rect = Rect::from_min_size(pos2(x, bottom_y), vec2(panel_width, bottom_height));

                bottom_panels[panel.index()] = Some(PanelGeometry { kind: panel, rect });

                x += panel_width;

                previous_panel = Some(panel);
            }
        }

        Self {
            workspace,
            preview,
            chat,
            horizontal_splitter,
            chat_splitter,
            bottom_panels,
            bottom_splitters,
        }
    }

    pub fn panel_rect(&self, panel: StudioPanelKind) -> Option<Rect> {
        self.bottom_panels[panel.index()].map(|geometry| geometry.rect)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn geometry_respects_panel_minimum_widths() {
        let layout = LayoutState::default();

        let geometry = StudioGeometry::calculate(Pos2::ZERO, vec2(1440.0, 900.0), &layout, true);

        for panel in geometry.bottom_panels.iter().flatten() {
            assert!(panel.rect.width() >= panel.kind.min_width() - 0.01);
        }
    }

    #[test]
    fn preview_uses_full_width_without_chat() {
        let layout = LayoutState::default();

        let geometry = StudioGeometry::calculate(Pos2::ZERO, vec2(1440.0, 900.0), &layout, false);

        assert!(geometry.chat.is_none());

        assert!(geometry.chat_splitter.is_none());

        assert_eq!(geometry.preview.width(), geometry.workspace.width(),);
    }

    #[test]
    fn hidden_panel_has_no_geometry() {
        let mut layout = LayoutState::default();

        layout.set_visible(StudioPanelKind::Scenes, false);

        let geometry = StudioGeometry::calculate(Pos2::ZERO, vec2(1440.0, 900.0), &layout, true);

        assert!(geometry.panel_rect(StudioPanelKind::Scenes,).is_none());
    }

    #[test]
    fn small_window_preserves_minimum_size() {
        let layout = LayoutState::default();

        let geometry = StudioGeometry::calculate(Pos2::ZERO, vec2(400.0, 300.0), &layout, true);

        let minimum = StudioGeometry::minimum_size(&layout, true);

        assert!(geometry.workspace.width() >= minimum.x);

        assert!(geometry.workspace.height() >= minimum.y);
    }

    #[test]
    fn preview_expands_without_bottom_panels() {
        let mut layout = LayoutState::default();

        layout.panel_visibility = [false; PANEL_COUNT];

        let geometry = StudioGeometry::calculate(Pos2::ZERO, vec2(1440.0, 900.0), &layout, true);

        assert!(geometry.horizontal_splitter.is_none());

        assert_eq!(geometry.preview.height(), geometry.workspace.height(),);
    }

    #[test]
    fn bottom_panels_fill_available_width() {
        let layout = LayoutState::default();

        let geometry = StudioGeometry::calculate(Pos2::ZERO, vec2(1440.0, 900.0), &layout, true);

        let panels_width: f32 = geometry
            .bottom_panels
            .iter()
            .flatten()
            .map(|panel| panel.rect.width())
            .sum();

        let splitters_width: f32 = geometry
            .bottom_splitters
            .iter()
            .flatten()
            .map(|splitter| splitter.rect.width())
            .sum();

        let total = panels_width + splitters_width;

        assert!((total - geometry.workspace.width()).abs() < 0.01);
    }

    #[test]
    fn visible_panels_do_not_overlap() {
        let layout = LayoutState::default();

        let geometry = StudioGeometry::calculate(Pos2::ZERO, vec2(1440.0, 900.0), &layout, true);

        let mut previous_right = None;

        for panel in geometry.bottom_panels.iter().flatten() {
            if let Some(right) = previous_right {
                assert!(panel.rect.left() >= right);
            }

            previous_right = Some(panel.rect.right());
        }
    }
}
