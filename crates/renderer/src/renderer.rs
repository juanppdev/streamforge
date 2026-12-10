use std::time::Instant;

use streamforge_core::{Result, StreamForgeError};

use crate::resources::{
    GpuResourceManager, MemoryBudget, ResourceDiagnosticReport, ResourceDiagnostics, ResourceStats,
};

use crate::{
    context::GpuContext,
    diagnostics::{DiagnosticReport, GpuDiagnostics},
    pipeline::DiagnosticPipeline,
    stats::RendererStats,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RendererState {
    Created,
    Initializing,
    Ready,
    Error,
}

use streamforge_core::{CanvasOrientation, Resolution};

use crate::canvas_render::{
    CanvasRenderStats, CanvasRenderTarget, CanvasRenderer, CanvasTestPattern,
    HorizontalCanvasRenderer,
};

pub struct ForgeRenderer {
    context: GpuContext,

    state: RendererState,

    diagnostic_pipeline: Option<DiagnosticPipeline>,

    diagnostic_report: Option<DiagnosticReport>,

    stats: RendererStats,

    resources: GpuResourceManager,

    resource_diagnostic_report: Option<ResourceDiagnosticReport>,

    horizontal_canvas: Option<HorizontalCanvasRenderer>,
    vertical_canvas: Option<CanvasRenderer>,
    compositor: crate::compositor::Compositor,
    layers: [Vec<crate::compositor::Layer>; 2],
    pattern_override: [bool; 2],
}

impl ForgeRenderer {
    pub fn new(context: GpuContext) -> Self {
        let resources = GpuResourceManager::new(context.clone());

        Self {
            context,

            state: RendererState::Created,

            diagnostic_pipeline: None,

            diagnostic_report: None,

            stats: RendererStats::default(),

            resources,

            resource_diagnostic_report: None,

            horizontal_canvas: None,
            vertical_canvas: None,
            compositor: Default::default(),
            layers: Default::default(),
            pattern_override: [false; 2],
        }
    }

    pub fn initialize(&mut self) -> Result<()> {
        if self.state == RendererState::Ready {
            return Ok(());
        }

        self.state = RendererState::Initializing;

        tracing::info!("Initializing StreamForge Renderer");

        self.diagnostic_pipeline = Some(DiagnosticPipeline::new(&self.context));

        match self.run_diagnostic() {
            Ok(report) if report.passed => {
                self.state = RendererState::Ready;

                tracing::info!("StreamForge Renderer ready");

                Ok(())
            }

            Ok(report) => {
                self.state = RendererState::Error;

                Err(StreamForgeError::Rendering(format!(
                    "GPU diagnostic failed: {} mismatched pixels",
                    report.mismatched_pixels,
                )))
            }

            Err(error) => {
                self.state = RendererState::Error;

                Err(error)
            }
        }
    }

    pub fn run_diagnostic(&mut self) -> Result<DiagnosticReport> {
        let pipeline = self.diagnostic_pipeline.as_ref().ok_or_else(|| {
            StreamForgeError::Rendering("Diagnostic pipeline is not initialized".into())
        })?;

        let started_at = Instant::now();

        let result = GpuDiagnostics::run(&self.context, pipeline);

        match result {
            Ok(report) => {
                self.stats.register_submission(1);

                self.stats
                    .register_diagnostic(report.passed, report.elapsed_ms);

                self.diagnostic_report = Some(report.clone());

                self.state = if report.passed {
                    RendererState::Ready
                } else {
                    RendererState::Error
                };

                Ok(report)
            }

            Err(error) => {
                self.stats
                    .register_diagnostic(false, started_at.elapsed().as_secs_f64() * 1000.0);

                self.diagnostic_report = None;

                self.state = RendererState::Error;

                Err(error)
            }
        }
    }

    pub fn state(&self) -> RendererState {
        self.state
    }

    pub fn is_ready(&self) -> bool {
        self.state == RendererState::Ready
    }

    pub fn context(&self) -> &GpuContext {
        &self.context
    }

    pub fn stats(&self) -> RendererStats {
        self.stats
    }

    pub fn diagnostic_report(&self) -> Option<&DiagnosticReport> {
        self.diagnostic_report.as_ref()
    }

    pub fn resources(&self) -> &GpuResourceManager {
        &self.resources
    }

    pub fn resources_mut(&mut self) -> &mut GpuResourceManager {
        &mut self.resources
    }

    pub fn resource_stats(&self) -> ResourceStats {
        self.resources.stats()
    }

    pub fn memory_budget(&self) -> MemoryBudget {
        self.resources.budget()
    }

    pub fn set_memory_budget(&mut self, budget: MemoryBudget) -> Result<()> {
        self.resources.set_budget(budget)
    }

    pub fn cleanup_resources(&mut self) {
        self.resources.cleanup_expired();
    }

    pub fn clear_resource_cache(&mut self) {
        self.resources.clear_cached();
    }

    pub fn resource_diagnostic_report(&self) -> Option<&ResourceDiagnosticReport> {
        self.resource_diagnostic_report.as_ref()
    }

    pub fn run_resource_diagnostic(&mut self) -> Result<ResourceDiagnosticReport> {
        self.resource_diagnostic_report = None;

        if !self.is_ready() {
            return Err(StreamForgeError::Rendering("Renderer is not ready".into()));
        }

        let report = ResourceDiagnostics::run(&mut self.resources)?;

        self.resource_diagnostic_report = Some(report.clone());

        Ok(report)
    }

    fn canvas_index(o: CanvasOrientation) -> usize {
        if o == CanvasOrientation::Horizontal {
            0
        } else {
            1
        }
    }
    pub fn set_layers(&mut self, o: CanvasOrientation, layers: Vec<crate::compositor::Layer>) {
        let i = Self::canvas_index(o);
        if self.layers[i] != layers {
            if self.layers[i].is_empty() != layers.is_empty() {
                self.invalidate_canvas(o);
            }
            self.layers[i] = layers;
        }
    }
    pub fn pattern_override(&self, o: CanvasOrientation) -> bool {
        self.pattern_override[Self::canvas_index(o)]
    }
    pub fn set_pattern_override(&mut self, o: CanvasOrientation, value: bool) {
        let i = Self::canvas_index(o);
        if self.pattern_override[i] != value {
            self.pattern_override[i] = value;
            self.invalidate_canvas(o);
        }
    }
    pub fn composition_stats(&self, o: CanvasOrientation) -> crate::compositor::CompositionStats {
        self.compositor.stats[Self::canvas_index(o)]
    }
    pub fn shared_frame_count(&self) -> usize {
        self.compositor.frames.len()
    }
    pub fn upload_source(
        &mut self,
        id: crate::compositor::SourceId,
        w: u32,
        h: u32,
        rgba: &[u8],
    ) -> Result<()> {
        self.compositor
            .frames
            .upload(&mut self.resources, id, w, h, rgba)
    }
    pub fn remove_source_frame(&mut self, id: crate::compositor::SourceId) -> Result<()> {
        self.compositor.frames.remove(&mut self.resources, id)
    }
    pub fn release_idle_compositor(&mut self) -> Result<()> {
        if self.layers.iter().all(Vec::is_empty) {
            self.compositor.release_idle_pipeline(&mut self.resources)?;
        }
        Ok(())
    }
    pub fn canvas(&self, orientation: CanvasOrientation) -> Option<&CanvasRenderer> {
        match orientation {
            CanvasOrientation::Horizontal => self.horizontal_canvas.as_ref(),
            CanvasOrientation::Vertical => self.vertical_canvas.as_ref(),
        }
    }
    pub fn initialize_canvas(
        &mut self,
        orientation: CanvasOrientation,
        resolution: Resolution,
    ) -> Result<()> {
        if !self.is_ready() || self.canvas(orientation).is_some() {
            return Err(StreamForgeError::Rendering(
                "Canvas unavailable or already initialized".into(),
            ));
        }
        let shared = self
            .horizontal_canvas
            .as_ref()
            .or(self.vertical_canvas.as_ref())
            .map(CanvasRenderer::shared_pipeline);
        let mut canvas =
            CanvasRenderer::new_shared(&mut self.resources, resolution, orientation, shared)?;
        match canvas.render_if_dirty(&self.resources) {
            Ok(true) => self.stats.register_submission(1),
            Ok(false) => {}
            Err(error) => {
                let _ = canvas.discard(&mut self.resources);
                return Err(error);
            }
        }
        match orientation {
            CanvasOrientation::Horizontal => self.horizontal_canvas = Some(canvas),
            CanvasOrientation::Vertical => self.vertical_canvas = Some(canvas),
        }
        Ok(())
    }
    pub fn canvas_view(&self, orientation: CanvasOrientation) -> Result<wgpu::TextureView> {
        self.canvas(orientation)
            .ok_or_else(|| StreamForgeError::Rendering("Canvas not initialized".into()))?
            .target()
            .create_view(&self.resources)
    }
    pub fn set_canvas_pattern(
        &mut self,
        orientation: CanvasOrientation,
        pattern: CanvasTestPattern,
    ) -> Result<()> {
        self.set_pattern_override(orientation, true);
        let canvas = match orientation {
            CanvasOrientation::Horizontal => &mut self.horizontal_canvas,
            CanvasOrientation::Vertical => &mut self.vertical_canvas,
        };
        canvas
            .as_mut()
            .ok_or_else(|| StreamForgeError::Rendering("Canvas not initialized".into()))?
            .set_pattern(pattern);
        Ok(())
    }
    pub fn invalidate_canvas(&mut self, orientation: CanvasOrientation) {
        self.compositor.invalidate(orientation);
        let canvas = match orientation {
            CanvasOrientation::Horizontal => &mut self.horizontal_canvas,
            CanvasOrientation::Vertical => &mut self.vertical_canvas,
        };
        if let Some(canvas) = canvas {
            canvas.invalidate();
        }
    }
    pub fn render_canvas(&mut self, orientation: CanvasOrientation) -> Result<bool> {
        if !self.is_ready() {
            return Err(StreamForgeError::Rendering("Renderer not ready".into()));
        }
        let canvas = match orientation {
            CanvasOrientation::Horizontal => &mut self.horizontal_canvas,
            CanvasOrientation::Vertical => &mut self.vertical_canvas,
        };
        let canvas = canvas
            .as_mut()
            .ok_or_else(|| StreamForgeError::Rendering("Canvas not initialized".into()))?;
        let i = Self::canvas_index(orientation);
        let rendered = if !self.pattern_override[i] && !self.layers[i].is_empty() {
            let start = Instant::now();
            if canvas.is_dirty() {
                self.compositor.invalidate(orientation);
            }
            let rendered = self.compositor.render(
                &mut self.resources,
                orientation,
                canvas.target(),
                &self.layers[i],
            )?;
            canvas.record_composition(rendered, start.elapsed().as_secs_f64() * 1000.);
            rendered
        } else {
            canvas.render_if_dirty(&self.resources)?
        };
        if rendered {
            self.stats.register_submission(1);
        }
        Ok(rendered)
    }
    pub fn resize_canvas(
        &mut self,
        orientation: CanvasOrientation,
        resolution: Resolution,
    ) -> Result<Option<CanvasRenderTarget>> {
        if !self.is_ready() {
            return Err(StreamForgeError::Rendering("Renderer not ready".into()));
        }
        let canvas = match orientation {
            CanvasOrientation::Horizontal => &mut self.horizontal_canvas,
            CanvasOrientation::Vertical => &mut self.vertical_canvas,
        };
        let previous = canvas
            .as_mut()
            .ok_or_else(|| StreamForgeError::Rendering("Canvas not initialized".into()))?
            .resize(&mut self.resources, resolution)?;
        if previous.is_some() {
            self.compositor.invalidate(orientation);
            self.stats.register_submission(1);
        }
        Ok(previous)
    }
    pub fn take_canvas(&mut self, orientation: CanvasOrientation) -> Option<CanvasRenderer> {
        self.compositor.invalidate(orientation);
        match orientation {
            CanvasOrientation::Horizontal => self.horizontal_canvas.take(),
            CanvasOrientation::Vertical => self.vertical_canvas.take(),
        }
    }
    pub fn release_retired_canvas(&mut self, canvas: CanvasRenderer) -> Result<()> {
        canvas.release(&mut self.resources)
    }
    pub fn initialize_horizontal_canvas(&mut self, resolution: Resolution) -> Result<()> {
        self.initialize_canvas(CanvasOrientation::Horizontal, resolution)
    }
    pub fn horizontal_canvas(&self) -> Option<&HorizontalCanvasRenderer> {
        self.canvas(CanvasOrientation::Horizontal)
    }
    pub fn horizontal_canvas_stats(&self) -> Option<CanvasRenderStats> {
        self.horizontal_canvas().map(CanvasRenderer::stats)
    }
    pub fn horizontal_canvas_view(&self) -> Result<wgpu::TextureView> {
        self.canvas_view(CanvasOrientation::Horizontal)
    }
    pub fn set_horizontal_canvas_pattern(&mut self, pattern: CanvasTestPattern) -> Result<()> {
        self.set_canvas_pattern(CanvasOrientation::Horizontal, pattern)
    }
    pub fn invalidate_horizontal_canvas(&mut self) {
        self.invalidate_canvas(CanvasOrientation::Horizontal);
    }
    pub fn render_horizontal_canvas(&mut self) -> Result<bool> {
        self.render_canvas(CanvasOrientation::Horizontal)
    }
    pub fn resize_horizontal_canvas(
        &mut self,
        resolution: Resolution,
    ) -> Result<Option<CanvasRenderTarget>> {
        self.resize_canvas(CanvasOrientation::Horizontal, resolution)
    }

    pub fn release_canvas_target(&mut self, target: CanvasRenderTarget) -> Result<()> {
        target.release(&mut self.resources)
    }

    pub fn shutdown_horizontal_canvas(&mut self) -> Result<()> {
        if let Some(canvas) = self.horizontal_canvas.take() {
            canvas.release(&mut self.resources)?;
        }

        Ok(())
    }
}
