//! Shared source textures and a single instanced GPU composition pipeline.
use crate::context::checked_gpu;
use crate::{BufferSpec, CanvasRenderTarget, GpuResourceManager, ResourceId, TextureSpec};
use std::collections::HashMap;
use streamforge_core::{CanvasOrientation, Resolution, Result, StreamForgeError};

pub const MAX_LAYERS: usize = 256;
const STRIDE: u64 = 112;
fn error(s: &str) -> StreamForgeError {
    StreamForgeError::Rendering(s.into())
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SourceId(pub u64);
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Fit {
    #[default]
    Stretch,
    Fit,
    Fill,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
    pub source: SourceId,
    pub rect: [f32; 4],
    pub rotation: f32,
    pub opacity: f32,
    pub crop: [f32; 4],
    pub fit: Fit,
    pub tint: [f32; 4],
    pub circle: bool,
    pub radius: f32,
    pub border: f32,
    pub border_color: [f32; 4],
}
impl Layer {
    pub fn new(source: SourceId) -> Self {
        Self {
            source,
            rect: [0., 0., 1., 1.],
            rotation: 0.,
            opacity: 1.,
            crop: [0., 0., 1., 1.],
            fit: Fit::Stretch,
            tint: [1.; 4],
            circle: false,
            radius: 0.,
            border: 0.,
            border_color: [1.; 4],
        }
    }
    pub fn valid(&self) -> bool {
        self.rect
            .iter()
            .chain(self.crop.iter())
            .chain(self.tint.iter())
            .chain(self.border_color.iter())
            .all(|v| v.is_finite())
            && self.rotation.is_finite()
            && self.opacity.is_finite()
            && self.radius.is_finite()
            && self.border.is_finite()
            && self.rect[2] > 0.
            && self.rect[3] > 0.
            && self.crop[0] >= 0.
            && self.crop[1] >= 0.
            && self.crop[2] > 0.
            && self.crop[3] > 0.
            && self.crop[0] + self.crop[2] <= 1.000001
            && self.crop[1] + self.crop[3] <= 1.000001
    }
    fn instance(&self, source: [u32; 2], target: Resolution) -> [f32; 28] {
        let mut r = self.rect;
        let mut c = self.crop;
        let a = source[0] as f32 * c[2] / (source[1] as f32 * c[3]);
        let b = r[2] * target.width as f32 / (r[3] * target.height as f32);
        match self.fit {
            Fit::Fit if a > b => {
                let h = r[3] * b / a;
                r[1] += (r[3] - h) / 2.;
                r[3] = h;
            }
            Fit::Fit => {
                let w = r[2] * a / b;
                r[0] += (r[2] - w) / 2.;
                r[2] = w;
            }
            Fit::Fill if a > b => {
                let w = c[2] * b / a;
                c[0] += (c[2] - w) / 2.;
                c[2] = w;
            }
            Fit::Fill => {
                let h = c[3] * a / b;
                c[1] += (c[3] - h) / 2.;
                c[3] = h;
            }
            _ => {}
        }
        let aspect = target.width as f32 / target.height as f32;
        let angle = self.rotation.to_radians();
        [
            r[0],
            r[1],
            r[2],
            r[3],
            c[0],
            c[1],
            c[2],
            c[3],
            angle.cos(),
            angle.sin(),
            aspect,
            self.opacity.clamp(0., 1.),
            self.tint[0],
            self.tint[1],
            self.tint[2],
            self.tint[3],
            self.radius.clamp(0., 0.5),
            self.border.clamp(0., 0.5),
            if self.circle { 1. } else { 0. },
            0.,
            self.border_color[0],
            self.border_color[1],
            self.border_color[2],
            self.border_color[3],
            r[2] * target.width as f32,
            r[3] * target.height as f32,
            0.,
            0.,
        ]
    }
}
struct Frame {
    texture: ResourceId,
    size: [u32; 2],
    revision: u64,
}
#[derive(Default)]
pub struct SharedFrameStore {
    frames: HashMap<SourceId, Frame>,
    revision: u64,
}
impl SharedFrameStore {
    pub fn contains(&self, id: SourceId) -> bool {
        self.frames.contains_key(&id)
    }
    pub fn len(&self) -> usize {
        self.frames.len()
    }
    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }
    pub fn upload(
        &mut self,
        resources: &mut GpuResourceManager,
        id: SourceId,
        width: u32,
        height: u32,
        rgba: &[u8],
    ) -> Result<()> {
        let bytes = u64::from(width)
            .checked_mul(u64::from(height))
            .and_then(|n| n.checked_mul(4))
            .ok_or_else(|| error("Image size overflow"))?;
        if bytes != rgba.len() as u64 || width == 0 || height == 0 || width > u32::MAX / 4 {
            return Err(error("Invalid RGBA frame"));
        }
        let same = self
            .frames
            .get(&id)
            .filter(|f| f.size == [width, height])
            .map(|f| f.texture);
        let texture = match same {
            Some(t) => t,
            None => resources
                .acquire_texture(TextureSpec::source_texture(width, height), "Shared source")?,
        };
        let result = checked_gpu(resources.context().device(), || -> Result<()> {
            resources.context().queue().write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: resources.texture(texture)?,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                rgba,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(width * 4),
                    rows_per_image: Some(height),
                },
                wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
            );
            Ok(())
        })
        .and_then(|r| r);
        if let Err(e) = result {
            if same.is_none() {
                let _ = resources.discard_texture(texture);
            }
            return Err(e);
        }
        self.revision = self.revision.wrapping_add(1);
        if let Some(old) = self.frames.insert(
            id,
            Frame {
                texture,
                size: [width, height],
                revision: self.revision,
            },
        ) {
            if old.texture != texture {
                resources.discard_texture(old.texture)?;
            }
        }
        Ok(())
    }
    pub fn remove(&mut self, resources: &mut GpuResourceManager, id: SourceId) -> Result<()> {
        if let Some(f) = self.frames.remove(&id) {
            resources.discard_texture(f.texture)?;
        }
        Ok(())
    }
}
#[derive(Debug, Clone, PartialEq)]
struct Signature {
    target: ResourceId,
    layers: Vec<(Layer, u64)>,
}
#[derive(Debug, Clone, Copy, Default)]
pub struct CompositionStats {
    pub submissions: u64,
    pub skips: u64,
    pub draws: u64,
}
struct Pipeline {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    instances: ResourceId,
}
#[derive(Default)]
pub struct Compositor {
    pub frames: SharedFrameStore,
    pipeline: Option<Pipeline>,
    last: [Option<Signature>; 2],
    pub stats: [CompositionStats; 2],
}
fn index(o: CanvasOrientation) -> usize {
    if o == CanvasOrientation::Horizontal {
        0
    } else {
        1
    }
}
impl Compositor {
    pub fn invalidate(&mut self, o: CanvasOrientation) {
        self.last[index(o)] = None;
    }
    pub fn render(
        &mut self,
        resources: &mut GpuResourceManager,
        o: CanvasOrientation,
        target: &CanvasRenderTarget,
        layers: &[Layer],
    ) -> Result<bool> {
        let i = index(o);
        if layers.len() > MAX_LAYERS || layers.iter().any(|l| !l.valid()) {
            return Err(error("Invalid composition layers"));
        }
        let signature = Signature {
            target: target.id(),
            layers: layers
                .iter()
                .filter_map(|l| {
                    self.frames
                        .frames
                        .get(&l.source)
                        .map(|f| (l.clone(), f.revision))
                })
                .collect(),
        };
        if self.last[i].as_ref() == Some(&signature) {
            self.stats[i].skips += 1;
            return Ok(false);
        }
        if self.pipeline.is_none() {
            self.pipeline = Some(Pipeline::new(resources)?);
        }
        let p = self.pipeline.as_ref().unwrap();
        let mut bytes = Vec::with_capacity(signature.layers.len() * STRIDE as usize);
        let mut groups = Vec::with_capacity(signature.layers.len());
        let ctx = resources.context();
        let device = ctx.device();
        checked_gpu(device, || -> Result<()> {
            for (layer, _) in &signature.layers {
                let f = &self.frames.frames[&layer.source];
                for v in layer.instance(f.size, target.resolution()) {
                    bytes.extend_from_slice(&v.to_le_bytes());
                }
                let view = resources
                    .texture(f.texture)?
                    .create_view(&Default::default());
                groups.push(device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("Source binding"),
                    layout: &p.layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(&view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::Sampler(&p.sampler),
                        },
                    ],
                }));
            }
            let buffer = resources.buffer(p.instances)?;
            if !bytes.is_empty() {
                ctx.queue().write_buffer(buffer, 0, &bytes);
            }
            let view = target.create_view(resources)?;
            let mut encoder = ctx.create_command_encoder("Composition");
            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("Composition"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                });
                pass.set_pipeline(&p.pipeline);
                pass.set_vertex_buffer(0, buffer.slice(..));
                for (n, g) in groups.iter().enumerate() {
                    pass.set_bind_group(0, g, &[]);
                    pass.draw(0..6, n as u32..n as u32 + 1);
                }
            }
            ctx.submit(encoder);
            Ok(())
        })??;
        self.stats[i].submissions += 1;
        self.stats[i].draws += signature.layers.len() as u64;
        self.last[i] = Some(signature);
        Ok(true)
    }
    pub fn release_idle_pipeline(&mut self, resources: &mut GpuResourceManager) -> Result<()> {
        if let Some(p) = self.pipeline.take() {
            resources.discard_buffer(p.instances)?;
        }
        self.last = [None, None];
        Ok(())
    }
}
impl Pipeline {
    fn new(resources: &mut GpuResourceManager) -> Result<Self> {
        let instances = resources.acquire_buffer(
            BufferSpec::vertex(STRIDE * MAX_LAYERS as u64),
            "Composition instances",
        )?;
        let d = resources.context().device();
        let result = checked_gpu(d, || {
            let layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Composition sources"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                ],
            });
            let sampler = d.create_sampler(&wgpu::SamplerDescriptor {
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            });
            let shader = d.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("Compositor"),
                source: wgpu::ShaderSource::Wgsl(include_str!("compose.wgsl").into()),
            });
            let pl = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: &[&layout],
                push_constant_ranges: &[],
            });
            let attributes = wgpu::vertex_attr_array![0=>Float32x4,1=>Float32x4,2=>Float32x4,3=>Float32x4,4=>Float32x4,5=>Float32x4,6=>Float32x4];
            let pipeline = d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("Compositor"),
                layout: Some(&pl),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    buffers: &[wgpu::VertexBufferLayout {
                        array_stride: STRIDE,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &attributes,
                    }],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_main"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: wgpu::TextureFormat::Rgba8Unorm,
                        blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview: None,
                cache: None,
            });
            Self {
                pipeline,
                layout,
                sampler,
                instances,
            }
        });
        if result.is_err() {
            let _ = resources.discard_buffer(instances);
        }
        result
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_invalid_crop() {
        let mut l = Layer::new(SourceId(1));
        l.crop = [0.8, 0., 0.5, 1.];
        assert!(!l.valid());
    }
    #[test]
    fn rejects_nan() {
        let mut l = Layer::new(SourceId(1));
        l.rotation = f32::NAN;
        assert!(!l.valid());
    }
    #[test]
    fn fit_preserves_aspect() {
        let mut l = Layer::new(SourceId(1));
        l.fit = Fit::Fit;
        let v = l.instance([100, 100], Resolution::new(1920, 1080));
        assert!((v[2] * 1920. - v[3] * 1080.).abs() < 0.01);
    }
    #[test]
    fn fill_crops() {
        let mut l = Layer::new(SourceId(1));
        l.fit = Fit::Fill;
        let v = l.instance([200, 100], Resolution::new(100, 100));
        assert_eq!(v[4], 0.25);
        assert_eq!(v[6], 0.5);
    }
    #[test]
    fn signature_tracks_revision_and_target() {
        let l = Layer::new(SourceId(1));
        let a = Signature {
            target: ResourceId(1),
            layers: vec![(l.clone(), 1)],
        };
        let b = Signature {
            target: ResourceId(1),
            layers: vec![(l.clone(), 2)],
        };
        let c = Signature {
            target: ResourceId(2),
            layers: vec![(l, 1)],
        };
        assert_ne!(a, b);
        assert_ne!(a, c);
    }
    #[test]
    fn stride_matches() {
        assert_eq!(std::mem::size_of::<[f32; 28]>() as u64, STRIDE);
    }
}

#[cfg(test)]
mod color_regression_tests {
    use super::*;
    #[test]
    fn color_change_invalidates_composition_signature() {
        let mut layer = Layer::new(SourceId(0));
        layer.tint = [0.25, 0.45, 0.85, 1.0];
        let before = Signature {
            target: ResourceId(1),
            layers: vec![(layer.clone(), 1)],
        };
        layer.tint = [1.0, 0.0, 0.0, 1.0];
        let after = Signature {
            target: ResourceId(1),
            layers: vec![(layer.clone(), 1)],
        };
        assert_ne!(before, after);
        assert_eq!(
            &layer.instance([1, 1], Resolution::new(1280, 720))[12..16],
            &[1.0, 0.0, 0.0, 1.0]
        );
    }
}
