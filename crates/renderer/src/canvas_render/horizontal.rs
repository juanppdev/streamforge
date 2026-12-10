use std::time::Instant;

use streamforge_core::{Resolution, Result, StreamForgeError};

use crate::resources::GpuResourceManager;

use super::{
    pattern::{CanvasTestPattern, CanvasUniforms},
    pipeline::CanvasPipeline,
    stats::CanvasRenderStats,
    target::CanvasRenderTarget,
};

pub struct HorizontalCanvasRenderer {
    target: CanvasRenderTarget,
    pipeline: CanvasPipeline,
    pattern: CanvasTestPattern,
    dirty: bool,
    stats: CanvasRenderStats,
}

impl HorizontalCanvasRenderer {
    pub fn new(resources: &mut GpuResourceManager, resolution: Resolution) -> Result<Self> {
        Self::validate_resolution(resolution)?;

        let target = CanvasRenderTarget::new(resources, resolution)?;

        let pipeline = match CanvasPipeline::new(resources) {
            Ok(pipeline) => pipeline,

            Err(error) => {
                let _ = target.release(resources);

                return Err(error);
            }
        };

        let mut stats = CanvasRenderStats::default();

        stats.set_target_memory(target.estimated_bytes());

        Ok(Self {
            target,
            pipeline,
            pattern: CanvasTestPattern::default(),
            dirty: true,
            stats,
        })
    }

    pub fn validate_resolution(resolution: Resolution) -> Result<()> {
        CanvasRenderTarget::validate_resolution(resolution)?;

        if resolution.is_vertical() {
            return Err(StreamForgeError::InvalidConfiguration(
                "Horizontal canvas requires a horizontal resolution".into(),
            ));
        }

        Ok(())
    }

    pub fn resolution(&self) -> Resolution {
        self.target.resolution()
    }

    pub fn pattern(&self) -> CanvasTestPattern {
        self.pattern
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    pub fn stats(&self) -> CanvasRenderStats {
        self.stats
    }

    pub fn target(&self) -> &CanvasRenderTarget {
        &self.target
    }

    pub fn set_pattern(&mut self, pattern: CanvasTestPattern) {
        if self.pattern == pattern {
            return;
        }

        self.pattern = pattern;
        self.dirty = true;

        self.stats.record_pattern_change();
    }

    pub fn invalidate(&mut self) {
        self.dirty = true;
    }

    pub fn render_if_dirty(&mut self, resources: &GpuResourceManager) -> Result<bool> {
        if !self.dirty {
            self.stats.record_skip();

            return Ok(false);
        }

        let started_at = Instant::now();

        let resolution = self.target.resolution();

        let uniforms = CanvasUniforms::new(resolution.width, resolution.height, self.pattern);

        let view = self.target.create_view(resources)?;
        let context = resources.context();
        crate::context::checked_gpu(context.device(), || -> Result<()> {
            self.pipeline.update_uniforms(resources, uniforms)?;

            let mut encoder =
                context.create_command_encoder("StreamForge Horizontal Canvas Encoder");

            self.pipeline.render(&mut encoder, &view);

            context.submit(encoder);
            Ok(())
        })??;

        self.dirty = false;

        self.stats
            .record_render(started_at.elapsed().as_secs_f64() * 1000.0);

        Ok(true)
    }

    /// Returns the previous target to the caller.
    ///
    /// The caller must unregister its external texture
    /// references and ensure GPU work has completed
    /// before returning it to the resource pool.
    pub fn resize(
        &mut self,
        resources: &mut GpuResourceManager,
        resolution: Resolution,
    ) -> Result<Option<CanvasRenderTarget>> {
        Self::validate_resolution(resolution)?;

        if self.resolution() == resolution {
            return Ok(None);
        }

        let new_target = CanvasRenderTarget::new(resources, resolution)?;

        let started = Instant::now();
        let result = (|| -> Result<()> {
            let view = new_target.create_view(resources)?;
            let context = resources.context();
            crate::context::checked_gpu(context.device(), || -> Result<()> {
                self.pipeline.update_uniforms(
                    resources,
                    CanvasUniforms::new(resolution.width, resolution.height, self.pattern),
                )?;
                let mut encoder = context.create_command_encoder("Provisional canvas");
                self.pipeline.render(&mut encoder, &view);
                context.submit(encoder);
                Ok(())
            })??;
            Ok(())
        })();
        if let Err(error) = result {
            let _ = resources.discard_texture(new_target.id());
            return Err(error);
        }
        let previous_target = std::mem::replace(&mut self.target, new_target);

        self.dirty = false;
        self.stats
            .record_render(started.elapsed().as_secs_f64() * 1000.0);
        self.stats.record_resize();

        self.stats.set_target_memory(self.target.estimated_bytes());

        tracing::info!(
            width = resolution.width,
            height = resolution.height,
            "Horizontal canvas resized"
        );

        Ok(Some(previous_target))
    }

    pub fn release(self, resources: &mut GpuResourceManager) -> Result<()> {
        let Self {
            target, pipeline, ..
        } = self;

        let target_result = target.release(resources);

        let pipeline_result = pipeline.release(resources);

        target_result.and(pipeline_result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn horizontal_resolution_is_accepted() {
        assert!(HorizontalCanvasRenderer::validate_resolution(Resolution::FULL_HD,).is_ok());
    }

    #[test]
    fn vertical_resolution_is_rejected() {
        assert!(
            HorizontalCanvasRenderer::validate_resolution(Resolution::VERTICAL_FULL_HD,).is_err()
        );
    }

    #[test]
    fn invalid_resolution_is_rejected() {
        assert!(HorizontalCanvasRenderer::validate_resolution(Resolution::new(0, 1080),).is_err());
    }
}
