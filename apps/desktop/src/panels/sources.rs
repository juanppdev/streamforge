use egui::{Align, Layout, ScrollArea, Ui};

use crate::{
    state::{StudioState, source::SourceKind},
    theme::{Icon, IconPainter, ThemeColors},
};

pub struct SourcesPanel;

impl SourcesPanel {
    pub fn show(ui: &mut Ui, state: &mut StudioState, colors: &ThemeColors) {
        let mut add_kind = None;

        ui.horizontal(|ui| {
            ui.menu_button("+ Add", |ui| {
                for kind in SourceKind::ALL {
                    if ui.button(kind.label()).clicked() {
                        add_kind = Some(kind);
                        ui.close();
                    }
                }
            });

            if let Some(id) = state.selected_source {
                if ui.button("Up").clicked() {
                    state.move_source(id, -1);
                }

                if ui.button("Down").clicked() {
                    state.move_source(id, 1);
                }

                if ui.button("Delete").clicked() {
                    state.remove_source(id);
                }
            }
        });

        if let Some(kind) = add_kind {
            state.add_source(kind);
        }

        ui.separator();

        let selected=state.selected_source;
        if let Some(source)=state.active_scene_mut().and_then(|s|s.sources.iter_mut().find(|s|Some(s.id)==selected)) {
            if matches!(source.kind,SourceKind::Color|SourceKind::Image) {
                let key=egui::Id::new("source_visual_properties");
                let mut open=ui.ctx().data(|d|d.get_temp::<bool>(key)).unwrap_or(false);
                if ui.button("Visual properties").clicked(){open=true;}
                let ctx=ui.ctx().clone();
                egui::Window::new("Visual properties").id(key).open(&mut open).vscroll(true).show(&ctx,|ui| {
                    ui.add_enabled_ui(!source.locked,|ui| {
                        if source.kind==SourceKind::Color {ui.color_edit_button_rgba_unmultiplied(&mut source.visual.color);} else {
                            if ui.button("Choose PNG image").clicked(){if let Some(path)=rfd::FileDialog::new().add_filter("PNG",&["png"]).pick_file(){source.visual.image_path=path.to_string_lossy().into_owned();}}
                            ui.label(&source.visual.image_path);
                            if ui.button("Clear image").clicked(){source.visual.image_path.clear();}
                        }
                        ui.checkbox(&mut source.horizontal_enabled,"Horizontal");ui.checkbox(&mut source.vertical_enabled,"Vertical");
                        for (name,t) in [("Horizontal transform",&mut source.horizontal_transform),("Vertical transform",&mut source.vertical_transform)] {
                            ui.collapsing(name,|ui|{for (label,value,range) in [("X",&mut t.x,-2.0..=2.0),("Y",&mut t.y,-2.0..=2.0),("Width",&mut t.width,0.01..=4.0),("Height",&mut t.height,0.01..=4.0),("Rotation °",&mut t.rotation,-360.0..=360.0),("Opacity",&mut t.opacity,0.0..=1.0)] {ui.add(egui::Slider::new(value,range).text(label));}});
                        }
                        egui::ComboBox::from_id_salt("fit").selected_text(match source.visual.fit{1=>"Fit",2=>"Fill",_=>"Stretch"}).show_ui(ui,|ui|{for (i,n) in [(0,"Stretch"),(1,"Fit"),(2,"Fill")]{ui.selectable_value(&mut source.visual.fit,i,n);}});
                        let c=&mut source.visual.crop;
                        ui.add(egui::Slider::new(&mut c[0],0.0..=0.99).text("Crop X"));ui.add(egui::Slider::new(&mut c[1],0.0..=0.99).text("Crop Y"));
                        let max_w=1.0-c[0];let max_h=1.0-c[1];c[2]=c[2].clamp(0.01,max_w.max(0.01));c[3]=c[3].clamp(0.01,max_h.max(0.01));
                        ui.add(egui::Slider::new(&mut c[2],0.01..=max_w.max(0.01)).text("Crop width"));ui.add(egui::Slider::new(&mut c[3],0.01..=max_h.max(0.01)).text("Crop height"));
                        ui.checkbox(&mut source.visual.circle,"Circular mask");ui.add(egui::Slider::new(&mut source.visual.radius,0.0..=0.5).text("Corner radius"));ui.add(egui::Slider::new(&mut source.visual.border,0.0..=0.5).text("Border"));ui.color_edit_button_rgba_unmultiplied(&mut source.visual.border_color);
                    });
                });
                ctx.data_mut(|d|d.insert_temp(key,open));
            }
        }

        let selected_source = state.selected_source;

        let mut new_selection = None;

        if let Some(scene) = state.active_scene_mut() {
            ScrollArea::vertical()
                .id_salt("sources_scroll")
                .show(ui, |ui| {
                    for source in &mut scene.sources {
                        ui.push_id(source.id, |ui| {
                            ui.horizontal(|ui| {
                                let icon = match source.kind {
                                    SourceKind::Webcam => Icon::Camera,

                                    SourceKind::AudioInput => Icon::Microphone,

                                    SourceKind::ChatOverlay => Icon::Chat,

                                    SourceKind::DisplayCapture
                                    | SourceKind::WindowCapture
                                    | SourceKind::GameCapture => Icon::Monitor,

                                    _ => Icon::Layers,
                                };

                                IconPainter::show(ui, icon, 16.0, colors.text_muted);

                                let selected = selected_source == Some(source.id);

                                if ui.selectable_label(selected, &source.name).clicked() {
                                    new_selection = Some(source.id);
                                }

                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    let lock_icon = if source.locked {
                                        Icon::Lock
                                    } else {
                                        Icon::Unlock
                                    };

                                    if Self::icon_button(ui, lock_icon, colors)
                                        .on_hover_text("Lock source")
                                        .clicked()
                                    {
                                        source.locked = !source.locked;
                                    }

                                    let visibility_icon = if source.visible {
                                        Icon::Eye
                                    } else {
                                        Icon::EyeOff
                                    };

                                    if Self::icon_button(ui, visibility_icon, colors)
                                        .on_hover_text("Toggle visibility")
                                        .clicked()
                                    {
                                        source.visible = !source.visible;
                                    }
                                });
                            });
                        });
                    }

                    if scene.sources.is_empty() {
                        ui.label("No sources");
                    }
                });
        }

        if let Some(id) = new_selection {
            state.selected_source = Some(id);
        }

    }

    fn icon_button(ui: &mut Ui, icon: Icon, colors: &ThemeColors) -> egui::Response {
        let (rect, response) = ui.allocate_exact_size(egui::vec2(24.0, 24.0), egui::Sense::click());

        if response.hovered() {
            ui.painter().rect_filled(rect, 4.0, colors.hover);
        }

        IconPainter::paint(ui, rect.shrink(4.0), icon, colors.text_secondary);

        response
    }
}
