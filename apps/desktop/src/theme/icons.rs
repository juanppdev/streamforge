use egui::{Color32, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, vec2};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Settings,
    Monitor,
    Camera,
    Microphone,
    Audio,
    Stream,
    Record,
    Plus,
    Delete,
    Layers,
    Eye,
    EyeOff,
    Lock,
    Unlock,
    Chat,
}

pub struct IconPainter;

impl IconPainter {
    pub fn show(ui: &mut Ui, icon: Icon, size: f32, color: Color32) -> Response {
        let (rect, response) = ui.allocate_exact_size(vec2(size, size), Sense::hover());

        Self::paint(ui, rect, icon, color);

        response
    }

    pub fn paint(ui: &Ui, rect: Rect, icon: Icon, color: Color32) {
        if !ui.is_rect_visible(rect) {
            return;
        }

        let painter = ui.painter_at(rect);

        let size = rect.width().min(rect.height());

        let origin = rect.center() - vec2(size / 2.0, size / 2.0);

        let p = |x: f32, y: f32| origin + vec2(x * size / 24.0, y * size / 24.0);

        let stroke = Stroke::new((size / 14.0).max(1.0), color);

        let line = |a: Pos2, b: Pos2| {
            painter.line_segment([a, b], stroke);
        };

        let outline = |a: Pos2, b: Pos2| {
            painter.rect_stroke(Rect::from_two_pos(a, b), 2.0, stroke, StrokeKind::Inside);
        };

        let circle = |x: f32, y: f32, radius: f32| {
            painter.circle_stroke(p(x, y), radius * size / 24.0, stroke);
        };

        match icon {
            Icon::Plus => {
                line(p(12.0, 5.0), p(12.0, 19.0));
                line(p(5.0, 12.0), p(19.0, 12.0));
            }

            Icon::Monitor => {
                outline(p(2.0, 3.0), p(22.0, 17.0));
                line(p(12.0, 17.0), p(12.0, 21.0));
                line(p(7.0, 21.0), p(17.0, 21.0));
            }

            Icon::Camera => {
                outline(p(2.0, 6.0), p(15.0, 18.0));

                line(p(15.0, 10.0), p(22.0, 6.0));
                line(p(22.0, 6.0), p(22.0, 18.0));
                line(p(22.0, 18.0), p(15.0, 14.0));
            }

            Icon::Microphone => {
                outline(p(9.0, 2.0), p(15.0, 14.0));

                line(p(5.0, 10.0), p(5.0, 15.0));
                line(p(5.0, 15.0), p(12.0, 18.0));
                line(p(12.0, 18.0), p(19.0, 15.0));
                line(p(19.0, 15.0), p(19.0, 10.0));
                line(p(12.0, 18.0), p(12.0, 22.0));
                line(p(8.0, 22.0), p(16.0, 22.0));
            }

            Icon::Audio => {
                painter.add(egui::Shape::closed_line(
                    vec![
                        p(3.0, 9.0),
                        p(7.0, 9.0),
                        p(12.0, 4.0),
                        p(12.0, 20.0),
                        p(7.0, 15.0),
                        p(3.0, 15.0),
                    ],
                    stroke,
                ));

                line(p(16.0, 8.0), p(19.0, 12.0));
                line(p(19.0, 12.0), p(16.0, 16.0));

                line(p(19.0, 5.0), p(23.0, 12.0));
                line(p(23.0, 12.0), p(19.0, 19.0));
            }

            Icon::Record => {
                circle(12.0, 12.0, 9.0);

                painter.circle_filled(p(12.0, 12.0), size * 0.20, color);
            }

            Icon::Stream => {
                painter.circle_filled(p(12.0, 12.0), size * 0.09, color);

                line(p(7.0, 7.0), p(4.0, 12.0));
                line(p(4.0, 12.0), p(7.0, 17.0));

                line(p(17.0, 7.0), p(20.0, 12.0));
                line(p(20.0, 12.0), p(17.0, 17.0));

                line(p(4.0, 3.0), p(1.0, 12.0));
                line(p(1.0, 12.0), p(4.0, 21.0));

                line(p(20.0, 3.0), p(23.0, 12.0));
                line(p(23.0, 12.0), p(20.0, 21.0));
            }

            Icon::Delete => {
                line(p(3.0, 6.0), p(21.0, 6.0));

                outline(p(6.0, 6.0), p(18.0, 22.0));
                outline(p(9.0, 2.0), p(15.0, 6.0));

                line(p(10.0, 10.0), p(10.0, 18.0));
                line(p(14.0, 10.0), p(14.0, 18.0));
            }

            Icon::Layers => {
                painter.add(egui::Shape::closed_line(
                    vec![p(12.0, 2.0), p(22.0, 8.0), p(12.0, 14.0), p(2.0, 8.0)],
                    stroke,
                ));

                line(p(2.0, 12.0), p(12.0, 18.0));
                line(p(12.0, 18.0), p(22.0, 12.0));

                line(p(2.0, 16.0), p(12.0, 22.0));
                line(p(12.0, 22.0), p(22.0, 16.0));
            }

            Icon::Eye | Icon::EyeOff => {
                painter.add(egui::Shape::closed_line(
                    vec![
                        p(2.0, 12.0),
                        p(7.0, 6.0),
                        p(17.0, 6.0),
                        p(22.0, 12.0),
                        p(17.0, 18.0),
                        p(7.0, 18.0),
                    ],
                    stroke,
                ));

                circle(12.0, 12.0, 3.0);

                if icon == Icon::EyeOff {
                    line(p(3.0, 3.0), p(21.0, 21.0));
                }
            }

            Icon::Lock | Icon::Unlock => {
                outline(p(5.0, 10.0), p(19.0, 22.0));

                line(p(8.0, 10.0), p(8.0, 3.0));
                line(p(8.0, 3.0), p(16.0, 3.0));

                let end = if icon == Icon::Lock { 10.0 } else { 6.0 };

                line(p(16.0, 3.0), p(16.0, end));

                circle(12.0, 15.0, 1.0);
            }

            Icon::Chat => {
                painter.add(egui::Shape::closed_line(
                    vec![
                        p(2.0, 3.0),
                        p(22.0, 3.0),
                        p(22.0, 17.0),
                        p(9.0, 17.0),
                        p(3.0, 22.0),
                        p(3.0, 17.0),
                        p(2.0, 17.0),
                    ],
                    stroke,
                ));

                line(p(6.0, 8.0), p(18.0, 8.0));
                line(p(6.0, 12.0), p(15.0, 12.0));
            }

            Icon::Settings => {
                circle(12.0, 12.0, 7.0);
                circle(12.0, 12.0, 3.0);

                for index in 0..8 {
                    let angle = index as f32 * std::f32::consts::TAU / 8.0;

                    let x = angle.cos();
                    let y = angle.sin();

                    line(
                        p(12.0 + x * 7.0, 12.0 + y * 7.0),
                        p(12.0 + x * 10.0, 12.0 + y * 10.0),
                    );
                }
            }
        }
    }
}
