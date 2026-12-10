use streamforge_core::Result;

use crate::resources::{BufferSpec, GpuResourceManager, ResourceId};

use super::pattern::CanvasUniforms;

pub struct CanvasPipeline {
    shared: std::sync::Arc<SharedCanvasPipeline>,
    bind_group: wgpu::BindGroup,
    uniform_buffer_id: ResourceId,
}

pub(crate) struct SharedCanvasPipeline {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
}

impl CanvasPipeline {
    pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

    pub fn new(resources: &mut GpuResourceManager) -> Result<Self> {
        Self::new_shared(resources, None)
    }

    pub(crate) fn shared(&self) -> std::sync::Arc<SharedCanvasPipeline> {
        self.shared.clone()
    }

    pub(crate) fn new_shared(
        resources: &mut GpuResourceManager,
        shared: Option<std::sync::Arc<SharedCanvasPipeline>>,
    ) -> Result<Self> {
        let uniform_buffer_id = resources.acquire_buffer(
            BufferSpec::uniform(CanvasUniforms::SIZE),
            "StreamForge Canvas Uniform Buffer",
        )?;

        let context = resources.context();
        let device = context.device();

        let uniform_buffer = resources.buffer(uniform_buffer_id)?;

        let created = crate::context::checked_gpu(device, || {
            let shared = shared.unwrap_or_else(|| {
                let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                    label: Some("StreamForge Canvas Shader"),

                    source: wgpu::ShaderSource::Wgsl(
                        include_str!("shaders/test_pattern.wgsl").into(),
                    ),
                });

                let bind_group_layout =
                    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                        label: Some("StreamForge Canvas Bind Group Layout"),

                        entries: &[wgpu::BindGroupLayoutEntry {
                            binding: 0,

                            visibility: wgpu::ShaderStages::FRAGMENT,

                            ty: wgpu::BindingType::Buffer {
                                ty: wgpu::BufferBindingType::Uniform,

                                has_dynamic_offset: false,

                                min_binding_size: wgpu::BufferSize::new(CanvasUniforms::SIZE),
                            },

                            count: None,
                        }],
                    });

                let pipeline_layout =
                    device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                        label: Some("StreamForge Canvas Pipeline Layout"),

                        bind_group_layouts: &[&bind_group_layout],

                        push_constant_ranges: &[],
                    });

                let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some("StreamForge Canvas Render Pipeline"),

                    layout: Some(&pipeline_layout),

                    vertex: wgpu::VertexState {
                        module: &shader,

                        entry_point: Some("vs_main"),

                        buffers: &[],

                        compilation_options: wgpu::PipelineCompilationOptions::default(),
                    },

                    fragment: Some(wgpu::FragmentState {
                        module: &shader,

                        entry_point: Some("fs_main"),

                        targets: &[Some(wgpu::ColorTargetState {
                            format: Self::FORMAT,

                            blend: None,

                            write_mask: wgpu::ColorWrites::ALL,
                        })],

                        compilation_options: wgpu::PipelineCompilationOptions::default(),
                    }),

                    primitive: wgpu::PrimitiveState {
                        topology: wgpu::PrimitiveTopology::TriangleList,

                        cull_mode: None,

                        ..Default::default()
                    },

                    depth_stencil: None,

                    multisample: wgpu::MultisampleState::default(),

                    multiview: None,

                    cache: None,
                });

                std::sync::Arc::new(SharedCanvasPipeline {
                    pipeline,
                    layout: bind_group_layout,
                })
            });
            let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("StreamForge Canvas Bind Group"),

                layout: &shared.layout,

                entries: &[wgpu::BindGroupEntry {
                    binding: 0,

                    resource: uniform_buffer.as_entire_binding(),
                }],
            });

            (shared, bind_group)
        });
        let (shared, bind_group) = match created {
            Ok(value) => value,
            Err(error) => {
                let _ = resources.discard_buffer(uniform_buffer_id);
                return Err(error);
            }
        };
        tracing::info!("Canvas render pipeline created");

        Ok(Self {
            shared,
            bind_group,
            uniform_buffer_id,
        })
    }

    pub fn update_uniforms(
        &self,
        resources: &GpuResourceManager,
        uniforms: CanvasUniforms,
    ) -> Result<()> {
        let buffer = resources.buffer(self.uniform_buffer_id)?;

        resources
            .context()
            .queue()
            .write_buffer(buffer, 0, &uniforms.to_bytes());

        Ok(())
    }

    pub fn render(&self, encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView) {
        let attachments = [Some(wgpu::RenderPassColorAttachment {
            view: target,

            resolve_target: None,

            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),

                store: wgpu::StoreOp::Store,
            },
        })];

        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("StreamForge Canvas Render Pass"),

            color_attachments: &attachments,

            depth_stencil_attachment: None,

            timestamp_writes: None,

            occlusion_query_set: None,
        });

        pass.set_pipeline(&self.shared.pipeline);

        pass.set_bind_group(0, &self.bind_group, &[]);

        pass.draw(0..3, 0..1);
    }

    pub fn discard(self, resources: &mut GpuResourceManager) -> Result<()> {
        let Self {
            shared,
            bind_group,
            uniform_buffer_id,
        } = self;
        drop(bind_group);
        drop(shared);
        resources.discard_buffer(uniform_buffer_id)
    }

    pub fn release(self, resources: &mut GpuResourceManager) -> Result<()> {
        let Self {
            shared,
            bind_group,
            uniform_buffer_id,
        } = self;

        drop(bind_group);
        drop(shared);

        resources.release_buffer(uniform_buffer_id)
    }
}
