use egui::{Color32, Pos2, Rect, ScrollArea, Sense, Slider, Ui, vec2};

use crate::{state::StudioState, theme::ThemeColors};

pub struct AudioMixerPanel;

impl AudioMixerPanel {
    pub fn show(ui: &mut Ui, state: &mut StudioState, colors: &ThemeColors) {
        ScrollArea::vertical()
            .id_salt("audio_mixer_scroll")
            .show(ui, |ui| {
                for channel in &mut state.audio_channels {
                    ui.push_id(channel.id, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(&channel.name);

                            let label = if channel.muted { "Unmute" } else { "Mute" };

                            if ui.small_button(label).clicked() {
                                channel.muted = !channel.muted;
                            }
                        });

                        let peak = if channel.muted {
                            -60.0
                        } else {
                            channel.peak_db
                        };

                        Self::level_meter(ui, peak, colors);

                        ui.add(
                            Slider::new(&mut channel.volume, 0.0..=1.0)
                                .custom_formatter(|value, _| format!("{:.0}%", value * 100.0))
                                .custom_parser(|text| {
                                    text.trim()
                                        .trim_end_matches('%')
                                        .parse::<f64>()
                                        .ok()
                                        .map(|value| value / 100.0)
                                }),
                        );

                        ui.separator();
                    });
                }
            });
    }

    fn level_meter(ui: &mut Ui, peak_db: f32, colors: &ThemeColors) {
        let width = ui.available_width().max(0.0);

        let (rect, _) = ui.allocate_exact_size(vec2(width, 10.0), Sense::hover());

        if !ui.is_rect_visible(rect) {
            return;
        }

        let painter = ui.painter_at(rect);

        let level = ((peak_db + 60.0) / 60.0).clamp(0.0, 1.0);

        let segments = 32;

        let segment_width = rect.width() / segments as f32;

        for index in 0..segments {
            let position = (index + 1) as f32 / segments as f32;

            let color = if position < 0.70 {
                colors.success
            } else if position < 0.90 {
                colors.warning
            } else {
                colors.danger
            };

            let fill = if position <= level {
                color
            } else {
                Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 40)
            };

            let left = rect.left() + index as f32 * segment_width;

            let segment = Rect::from_min_max(
                Pos2::new(left, rect.top()),
                Pos2::new(left + (segment_width - 2.0).max(0.0), rect.bottom()),
            );

            painter.rect_filled(segment, 1.0, fill);
        }
    }
}
