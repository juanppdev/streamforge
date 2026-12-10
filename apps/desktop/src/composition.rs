use crate::state::{StudioState, source::SourceKind};
use std::collections::{HashMap, HashSet};
use streamforge_core::CanvasOrientation;
use streamforge_renderer::{
    ForgeRenderer,
    compositor::{Fit, Layer, MAX_LAYERS, SourceId},
};
const WHITE: SourceId = SourceId(0);
#[derive(Default)]
pub struct SceneComposition {
    images: HashMap<SourceId, String>,
    white: bool,
}
impl SceneComposition {
    pub fn sync(
        &mut self,
        state: &StudioState,
        renderer: &mut ForgeRenderer,
        vertical: bool,
        draft: Option<&crate::state::source::Source>,
    ) -> anyhow::Result<()> {
        let mut layers: [Vec<Layer>; 2] = Default::default();
        let mut wanted = HashSet::new();
        let mut white = false;
        let mut failure = None;
        if let Some(scene) = state.active_scene() {
            for committed in scene.sources.iter().rev().filter(|s| s.visible) {
                let source = draft
                    .filter(|d| d.id == committed.id && !committed.locked)
                    .unwrap_or(committed);
                if !source.horizontal_enabled && !(vertical && source.vertical_enabled) {
                    continue;
                }
                let id = match source.kind {
                    SourceKind::Color => {
                        white = true;
                        if !self.white {
                            renderer.upload_source(WHITE, 1, 1, &[255; 4])?;
                            self.white = true;
                        }
                        WHITE
                    }
                    SourceKind::Image => {
                        if source.visual.image_path.is_empty() {
                            continue;
                        }
                        let id = SourceId(source.id);
                        wanted.insert(id);
                        if self.images.get(&id) != Some(&source.visual.image_path) {
                            let _ = renderer.remove_source_frame(id);
                            self.images.insert(id, source.visual.image_path.clone());
                            let result = (|| -> anyhow::Result<()> {
                                let mut reader =
                                    image::ImageReader::open(&source.visual.image_path)?
                                        .with_guessed_format()?;
                                let mut limits = image::Limits::default();
                                limits.max_image_width = Some(8192);
                                limits.max_image_height = Some(8192);
                                limits.max_alloc = Some(64 * 1024 * 1024);
                                reader.limits(limits);
                                let rgba = reader.decode()?.into_rgba8();
                                renderer.upload_source(
                                    id,
                                    rgba.width(),
                                    rgba.height(),
                                    rgba.as_raw(),
                                )?;
                                Ok(())
                            })();
                            if let Err(e) = result {
                                failure = Some(e);
                            }
                        }
                        id
                    }
                    _ => continue,
                };
                for (i, enabled, t) in [
                    (0, source.horizontal_enabled, source.horizontal_transform),
                    (
                        1,
                        vertical && source.vertical_enabled,
                        source.vertical_transform,
                    ),
                ] {
                    if !enabled || layers[i].len() >= MAX_LAYERS {
                        continue;
                    }
                    let mut l = Layer::new(id);
                    l.rect = [t.x, t.y, t.width, t.height];
                    l.rotation = t.rotation;
                    l.opacity = t.opacity;
                    let v = &source.visual;
                    l.crop = source.crop(i == 1);
                    l.fit = match v.fit {
                        1 => Fit::Fit,
                        2 => Fit::Fill,
                        _ => Fit::Stretch,
                    };
                    l.circle = v.circle;
                    l.radius = v.radius;
                    l.border = v.border;
                    l.border_color = v.border_color;
                    if source.kind == SourceKind::Color {
                        l.tint = v.color;
                        l.fit = Fit::Stretch;
                    }
                    if l.valid() {
                        layers[i].push(l);
                    }
                }
            }
        }
        self.images.retain(|id, _| {
            if wanted.contains(id) {
                true
            } else {
                let _ = renderer.remove_source_frame(*id);
                false
            }
        });
        if !white && self.white {
            renderer.remove_source_frame(WHITE)?;
            self.white = false;
        }
        let [h, v] = layers;
        renderer.set_layers(CanvasOrientation::Horizontal, h);
        renderer.set_layers(CanvasOrientation::Vertical, v);
        renderer.release_idle_compositor()?;
        if let Some(e) = failure {
            return Err(e);
        }
        Ok(())
    }
}
