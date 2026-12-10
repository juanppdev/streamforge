use egui::{Align2, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};

use streamforge_renderer::Canvas;

use crate::theme::{ThemeColors, Typography};

pub struct CanvasPreview;

impl CanvasPreview {
    pub fn show(ui: &mut Ui, canvas: &Canvas, available_size: Vec2, colors: &ThemeColors) {
        let (width, height) = canvas.fit_size(available_size.x, available_size.y);

        let size = Vec2::new(width, height);

        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());

        if !ui.is_rect_visible(rect) {
            return;
        }

        let painter = ui.painter_at(rect);

        painter.rect_filled(rect, 6.0, colors.canvas);

        Self::draw_grid(ui, rect, colors);

        painter.rect_stroke(
            rect,
            6.0,
            Stroke::new(1.0, colors.border),
            StrokeKind::Inside,
        );

        let center = rect.center();

        painter.text(
            center - Vec2::new(0.0, 20.0),
            Align2::CENTER_CENTER,
            &canvas.name,
            FontId::proportional(Typography::HEADING),
            colors.text_secondary,
        );

        painter.text(
            center + Vec2::new(0.0, 8.0),
            Align2::CENTER_CENTER,
            canvas.resolution_label(),
            FontId::monospace(Typography::MONOSPACE),
            colors.text_muted,
        );

        painter.text(
            center + Vec2::new(0.0, 32.0),
            Align2::CENTER_CENTER,
            "No active sources",
            FontId::proportional(Typography::SMALL),
            colors.text_muted,
        );
    }

    fn draw_grid(ui: &Ui, rect: Rect, colors: &ThemeColors) {
        let painter = ui.painter_at(rect);

        let stroke = Stroke::new(1.0, colors.canvas_grid);

        let grid_size = 32.0;

        let mut x = rect.left() + grid_size;

        while x < rect.right() {
            painter.line_segment(
                [Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())],
                stroke,
            );

            x += grid_size;
        }

        let mut y = rect.top() + grid_size;

        while y < rect.bottom() {
            painter.line_segment(
                [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
                stroke,
            );

            y += grid_size;
        }
    }
}
