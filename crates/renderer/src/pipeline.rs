use crate::context::GpuContext;

pub struct DiagnosticPipeline {
    pipeline: wgpu::RenderPipeline,
}

impl DiagnosticPipeline {
    pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

    pub fn new(context: &GpuContext) -> Self {
        let device = context.device();

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("StreamForge Diagnostic Shader"),

            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/diagnostic.wgsl").into()),
        });

        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("StreamForge Diagnostic Layout"),

            bind_group_layouts: &[],

            push_constant_ranges: &[],
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("StreamForge Diagnostic Pipeline"),

            layout: Some(&layout),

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

        tracing::info!("Diagnostic render pipeline created");

        Self { pipeline }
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
            label: Some("StreamForge Diagnostic Render Pass"),

            color_attachments: &attachments,

            depth_stencil_attachment: None,

            timestamp_writes: None,

            occlusion_query_set: None,
        });

        pass.set_pipeline(&self.pipeline);

        pass.draw(0..3, 0..1);
    }
}
