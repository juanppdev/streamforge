use egui::{CursorIcon, Id, Rect, Sense, Ui, vec2};

use crate::theme::ThemeColors;

#[derive(Debug, Clone, Copy)]
pub enum SplitterAxis {
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct SplitterResponse {
    pub delta: f32,
    pub dragging: bool,
    pub double_clicked: bool,
}

pub struct ResizableSplitter;

impl ResizableSplitter {
    pub fn show(
        ui: &mut Ui,
        id: Id,
        rect: Rect,
        axis: SplitterAxis,
        locked: bool,
        colors: &ThemeColors,
    ) -> SplitterResponse {
        if !ui.is_rect_visible(rect) {
            return SplitterResponse::default();
        }

        let sense = if locked {
            Sense::hover()
        } else {
            Sense::click_and_drag()
        };

        let response = ui.interact(rect, id, sense);

        let dragging = !locked && response.dragged();

        let hovered = !locked && response.hovered();

        let color = if dragging {
            colors.primary
        } else if hovered {
            colors.text_secondary
        } else {
            colors.border
        };

        if hovered || dragging {
            let cursor = match axis {
                SplitterAxis::Horizontal => CursorIcon::ResizeHorizontal,

                SplitterAxis::Vertical => CursorIcon::ResizeVertical,
            };

            ui.ctx().set_cursor_icon(cursor);
        }

        let painter = ui.painter_at(rect);

        let center = rect.center();

        let line_rect = match axis {
            SplitterAxis::Horizontal => Rect::from_center_size(
                center,
                vec2(
                    if dragging { 3.0 } else { 1.0 },
                    (rect.height() - 12.0).max(0.0),
                ),
            ),

            SplitterAxis::Vertical => Rect::from_center_size(
                center,
                vec2(
                    (rect.width() - 12.0).max(0.0),
                    if dragging { 3.0 } else { 1.0 },
                ),
            ),
        };

        painter.rect_filled(line_rect, 1.0, color);

        if !locked {
            for index in -1..=1 {
                let offset = index as f32 * 6.0;

                let position = match axis {
                    SplitterAxis::Horizontal => center + vec2(0.0, offset),

                    SplitterAxis::Vertical => center + vec2(offset, 0.0),
                };

                painter.circle_filled(position, 1.5, color);
            }
        }

        let delta = if dragging {
            let movement = response.drag_delta();

            match axis {
                SplitterAxis::Horizontal => movement.x,
                SplitterAxis::Vertical => movement.y,
            }
        } else {
            0.0
        };

        SplitterResponse {
            delta,

            dragging,

            double_clicked: !locked && response.double_clicked(),
        }
    }
}
