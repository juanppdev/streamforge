use std::time::Instant;

use streamforge_core::{CanvasOrientation, Resolution, Result, StreamForgeError};

use crate::resources::GpuResourceManager;

use super::{
    pattern::{CanvasTestPattern, CanvasUniforms},
    pipeline::CanvasPipeline,
    stats::CanvasRenderStats,
    target::CanvasRenderTarget,
};

pub struct CanvasRenderer {
    orientation: CanvasOrientation,
    target: CanvasRenderTarget,
    pipeline: CanvasPipeline,
    pattern: CanvasTestPattern,
    dirty: bool,
    stats: CanvasRenderStats,
}

pub type HorizontalCanvasRenderer = CanvasRenderer;

impl CanvasRenderer {
    pub fn new(resources: &mut GpuResourceManager, resolution: Resolution) -> Result<Self> {
        Self::new_oriented(resources, resolution, CanvasOrientation::Horizontal)
    }

    pub fn new_oriented(
        resources: &mut GpuResourceManager,
        resolution: Resolution,
        orientation: CanvasOrientation,
    ) -> Result<Self> {
        Self::new_shared(resources, resolution, orientation, None)
    }

    pub(crate) fn shared_pipeline(&self) -> std::sync::Arc<super::pipeline::SharedCanvasPipeline> {
        self.pipeline.shared()
    }

    pub(crate) fn new_shared(
        resources: &mut GpuResourceManager,
        resolution: Resolution,
        orientation: CanvasOrientation,
        shared: Option<std::sync::Arc<super::pipeline::SharedCanvasPipeline>>,
    ) -> Result<Self> {
        Self::validate_oriented(resolution, orientation)?;

        let target = CanvasRenderTarget::new(resources, resolution)?;

        let pipeline = match CanvasPipeline::new_shared(resources, shared) {
            Ok(pipeline) => pipeline,

            Err(error) => {
                let _ = target.release(resources);

                return Err(error);
            }
        };

        let mut stats = CanvasRenderStats::default();

        stats.set_target_memory(target.estimated_bytes());

        Ok(Self {
            orientation,
            target,
            pipeline,
            pattern: CanvasTestPattern::default(),
            dirty: true,
            stats,
        })
    }

    pub fn validate_resolution(resolution: Resolution) -> Result<()> {
        Self::validate_oriented(resolution, CanvasOrientation::Horizontal)
    }

    pub fn validate_oriented(resolution: Resolution, orientation: CanvasOrientation) -> Result<()> {
        CanvasRenderTarget::validate_resolution(resolution)?;

        if resolution.is_vertical() != (orientation == CanvasOrientation::Vertical) {
            return Err(StreamForgeError::InvalidConfiguration(
                "Canvas resolution does not match orientation".into(),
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

    pub(crate) fn record_composition(&mut self, rendered: bool, elapsed: f64) {
        self.dirty = false;
        if rendered {
            self.stats.record_render(elapsed);
        } else {
            self.stats.record_skip();
        }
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

            let mut encoder = context.create_command_encoder("StreamForge Canvas Encoder");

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
        Self::validate_oriented(resolution, self.orientation)?;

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
            "Canvas resized"
        );

        Ok(Some(previous_target))
    }

    pub fn discard(self, resources: &mut GpuResourceManager) -> Result<()> {
        let Self {
            target, pipeline, ..
        } = self;
        let result = resources.discard_texture(target.id());
        result.and(pipeline.discard(resources))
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

#[cfg(test)]
mod vertical_tests {
    use super::*;
    #[test]
    fn vertical_presets() {
        for (w, h) in [(720, 1280), (1080, 1920), (1440, 2560), (2160, 3840)] {
            assert!(
                CanvasRenderer::validate_oriented(
                    Resolution::new(w, h),
                    CanvasOrientation::Vertical
                )
                .is_ok()
            );
        }
    }
    #[test]
    fn rejects_landscape_and_square() {
        for (w, h) in [(1920, 1080), (1080, 1080), (721, 1280), (0, 1280)] {
            assert!(
                CanvasRenderer::validate_oriented(
                    Resolution::new(w, h),
                    CanvasOrientation::Vertical
                )
                .is_err()
            );
        }
    }
}
