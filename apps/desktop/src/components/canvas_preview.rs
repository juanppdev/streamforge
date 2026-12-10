use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};

use streamforge_renderer::Canvas;

pub struct CanvasPreview;

impl CanvasPreview {
    pub fn show(ui: &mut Ui, canvas: &Canvas, available_size: Vec2) {
        let (width, height) = canvas.fit_size(available_size.x, available_size.y);

        let size = Vec2::new(width, height);

        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());

        if !ui.is_rect_visible(rect) {
            return;
        }

        let painter = ui.painter_at(rect);

        painter.rect_filled(rect, 6.0, Color32::from_rgb(12, 14, 21));

        Self::draw_grid(ui, rect);

        painter.rect_stroke(
            rect,
            6.0,
            Stroke::new(1.0, Color32::from_rgb(45, 48, 62)),
            StrokeKind::Inside,
        );

        let center = rect.center();

        painter.text(
            center - Vec2::new(0.0, 20.0),
            Align2::CENTER_CENTER,
            &canvas.name,
            FontId::proportional(22.0),
            Color32::from_rgb(180, 184, 201),
        );

        painter.text(
            center + Vec2::new(0.0, 8.0),
            Align2::CENTER_CENTER,
            canvas.resolution_label(),
            FontId::monospace(13.0),
            Color32::from_rgb(115, 120, 142),
        );

        painter.text(
            center + Vec2::new(0.0, 32.0),
            Align2::CENTER_CENTER,
            "No active sources",
            FontId::proportional(12.0),
            Color32::from_rgb(92, 96, 116),
        );
    }

    fn draw_grid(ui: &Ui, rect: Rect) {
        let painter = ui.painter_at(rect);

        let grid_color = Color32::from_rgb(22, 25, 35);

        let stroke = Stroke::new(1.0, grid_color);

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
