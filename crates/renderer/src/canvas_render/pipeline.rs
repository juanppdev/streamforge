use streamforge_core::Result;

use crate::resources::{BufferSpec, GpuResourceManager, ResourceId};

use super::pattern::CanvasUniforms;

pub struct CanvasPipeline {
    pipeline: wgpu::RenderPipeline,
    bind_group: wgpu::BindGroup,
    uniform_buffer_id: ResourceId,
}

impl CanvasPipeline {
    pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

    pub fn new(resources: &mut GpuResourceManager) -> Result<Self> {
        let uniform_buffer_id = resources.acquire_buffer(
            BufferSpec::uniform(CanvasUniforms::SIZE),
            "StreamForge Canvas Uniform Buffer",
        )?;

        let context = resources.context();
        let device = context.device();

        let uniform_buffer = resources.buffer(uniform_buffer_id)?;

        let created = crate::context::checked_gpu(device, || {
            let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("StreamForge Canvas Shader"),

                source: wgpu::ShaderSource::Wgsl(include_str!("shaders/test_pattern.wgsl").into()),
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

            let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("StreamForge Canvas Bind Group"),

                layout: &bind_group_layout,

                entries: &[wgpu::BindGroupEntry {
                    binding: 0,

                    resource: uniform_buffer.as_entire_binding(),
                }],
            });

            let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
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

            (pipeline, bind_group)
        });
        let (pipeline, bind_group) = match created {
            Ok(value) => value,
            Err(error) => {
                let _ = resources.discard_buffer(uniform_buffer_id);
                return Err(error);
            }
        };
        tracing::info!("Canvas render pipeline created");

        Ok(Self {
            pipeline,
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

        pass.set_pipeline(&self.pipeline);

        pass.set_bind_group(0, &self.bind_group, &[]);

        pass.draw(0..3, 0..1);
    }

    pub fn release(self, resources: &mut GpuResourceManager) -> Result<()> {
        let Self {
            pipeline,
            bind_group,
            uniform_buffer_id,
        } = self;

        drop(bind_group);
        drop(pipeline);

        resources.release_buffer(uniform_buffer_id)
    }
}
