use std::time::Instant;

use streamforge_core::{Result, StreamForgeError};

use super::{
    descriptor::{BufferSpec, TextureSpec},
    id::ResourceId,
    manager::GpuResourceManager,
};

#[derive(Debug, Clone)]
pub struct ResourceDiagnosticReport {
    pub passed: bool,

    pub texture_reused: bool,

    pub buffer_reused: bool,

    pub stale_ids_rejected: bool,

    pub active_resources_restored: bool,

    pub allocation_delta: u64,

    pub reuse_delta: u64,

    pub elapsed_ms: f64,
}

pub struct ResourceDiagnostics;

impl ResourceDiagnostics {
    pub fn run(manager: &mut GpuResourceManager) -> Result<ResourceDiagnosticReport> {
        let started_at = Instant::now();

        let before = manager.stats();

        let texture_spec = TextureSpec::render_target(64, 64);

        let buffer_spec = BufferSpec::upload(4096);

        let mut held_texture = None;

        let mut held_buffer = None;

        let result = (|| -> Result<bool> {
            let texture_id = manager.acquire_texture(texture_spec, "Resource Test Texture")?;

            held_texture = Some(texture_id);

            let buffer_id = manager.acquire_buffer(buffer_spec, "Resource Test Buffer")?;

            held_buffer = Some(buffer_id);

            Self::submit_test_commands(manager, texture_id, buffer_id)?;

            manager.release_texture(texture_id)?;

            held_texture = None;

            manager.release_buffer(buffer_id)?;

            held_buffer = None;

            let stale_ids_rejected =
                manager.texture(texture_id).is_err() && manager.buffer(buffer_id).is_err();

            let before_reuse = manager.stats();

            let new_texture_id = manager.acquire_texture(texture_spec, "Reused Test Texture")?;

            held_texture = Some(new_texture_id);

            let new_buffer_id = manager.acquire_buffer(buffer_spec, "Reused Test Buffer")?;

            held_buffer = Some(new_buffer_id);

            let after_reuse = manager.stats();

            let texture_reused = after_reuse.textures.reuses > before_reuse.textures.reuses;

            let buffer_reused = after_reuse.buffers.reuses > before_reuse.buffers.reuses;

            Self::submit_test_commands(manager, new_texture_id, new_buffer_id)?;

            if !texture_reused || !buffer_reused {
                return Err(StreamForgeError::Rendering(
                    "Resource reuse test failed".into(),
                ));
            }

            Ok(stale_ids_rejected && texture_id != new_texture_id && buffer_id != new_buffer_id)
        })();

        // Liberar recursos incluso si la prueba falla.
        let failed = !matches!(&result, Ok(true));
        let texture_cleanup = held_texture.map(|id| {
            if failed {
                manager.discard_texture(id)
            } else {
                manager.release_texture(id)
            }
        });
        let buffer_cleanup = held_buffer.map(|id| {
            if failed {
                manager.discard_buffer(id)
            } else {
                manager.release_buffer(id)
            }
        });
        let stale_ids_rejected = result?;
        texture_cleanup.transpose()?;
        buffer_cleanup.transpose()?;

        let after = manager.stats();

        let active_resources_restored = before.textures.active_resources
            == after.textures.active_resources
            && before.buffers.active_resources == after.buffers.active_resources
            && before.active_bytes() == after.active_bytes();

        let report = ResourceDiagnosticReport {
            passed: stale_ids_rejected && active_resources_restored,

            texture_reused: true,

            buffer_reused: true,

            stale_ids_rejected,

            active_resources_restored,

            allocation_delta: after.total_allocations() - before.total_allocations(),

            reuse_delta: after.total_reuses() - before.total_reuses(),

            elapsed_ms: started_at.elapsed().as_secs_f64() * 1000.0,
        };

        tracing::info!(
            passed = report.passed,
            allocations = report.allocation_delta,
            reuses = report.reuse_delta,
            elapsed_ms = report.elapsed_ms,
            "GPU resource diagnostic completed"
        );

        Ok(report)
    }

    fn submit_test_commands(
        manager: &GpuResourceManager,
        texture_id: ResourceId,
        buffer_id: ResourceId,
    ) -> Result<()> {
        let texture = manager.texture(texture_id)?;

        let buffer = manager.buffer(buffer_id)?;

        let context = manager.context();

        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());

        let mut encoder = context.create_command_encoder("GPU Resource Test Commands");

        {
            let attachments = [Some(wgpu::RenderPassColorAttachment {
                view: &view,

                resolve_target: None,

                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: 0.2,
                        g: 0.4,
                        b: 0.8,
                        a: 1.0,
                    }),

                    store: wgpu::StoreOp::Store,
                },
            })];

            let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Resource Test Clear Pass"),

                color_attachments: &attachments,

                depth_stencil_attachment: None,

                timestamp_writes: None,

                occlusion_query_set: None,
            });
        }

        encoder.clear_buffer(buffer, 0, None);

        let submission = context.submit(encoder);

        context
            .device()
            .poll(wgpu::PollType::WaitForSubmissionIndex(submission))
            .map_err(|error| {
                StreamForgeError::Rendering(format!("Resource GPU test failed: {error:?}"))
            })?;

        Ok(())
    }
}
