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

use streamforge_core::Resolution;

use crate::canvas_render::{
    CanvasRenderStats, CanvasRenderTarget, CanvasTestPattern, HorizontalCanvasRenderer,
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

    pub fn initialize_horizontal_canvas(&mut self, resolution: Resolution) -> Result<()> {
        if !self.is_ready() {
            return Err(StreamForgeError::Rendering("Renderer is not ready".into()));
        }

        if self.horizontal_canvas.is_some() {
            return Err(StreamForgeError::Rendering(
                "Horizontal canvas is already initialized".into(),
            ));
        }

        let mut canvas = HorizontalCanvasRenderer::new(&mut self.resources, resolution)?;

        match canvas.render_if_dirty(&self.resources) {
            Ok(rendered) => {
                if rendered {
                    self.stats.register_submission(1);
                }
            }

            Err(error) => {
                let _ = canvas.release(&mut self.resources);

                return Err(error);
            }
        }

        self.horizontal_canvas = Some(canvas);

        tracing::info!(
            width = resolution.width,
            height = resolution.height,
            "Horizontal GPU canvas initialized"
        );

        Ok(())
    }

    pub fn horizontal_canvas(&self) -> Option<&HorizontalCanvasRenderer> {
        self.horizontal_canvas.as_ref()
    }

    pub fn horizontal_canvas_stats(&self) -> Option<CanvasRenderStats> {
        self.horizontal_canvas
            .as_ref()
            .map(HorizontalCanvasRenderer::stats)
    }

    pub fn horizontal_canvas_view(&self) -> Result<wgpu::TextureView> {
        let canvas = self.horizontal_canvas.as_ref().ok_or_else(|| {
            StreamForgeError::Rendering("Horizontal canvas is not initialized".into())
        })?;

        canvas.target().create_view(&self.resources)
    }

    pub fn set_horizontal_canvas_pattern(&mut self, pattern: CanvasTestPattern) -> Result<()> {
        let canvas = self.horizontal_canvas.as_mut().ok_or_else(|| {
            StreamForgeError::Rendering("Horizontal canvas is not initialized".into())
        })?;

        canvas.set_pattern(pattern);

        Ok(())
    }

    pub fn invalidate_horizontal_canvas(&mut self) {
        if let Some(canvas) = self.horizontal_canvas.as_mut() {
            canvas.invalidate();
        }
    }

    pub fn render_horizontal_canvas(&mut self) -> Result<bool> {
        if !self.is_ready() {
            return Err(StreamForgeError::Rendering("Renderer is not ready".into()));
        }

        let canvas = self.horizontal_canvas.as_mut().ok_or_else(|| {
            StreamForgeError::Rendering("Horizontal canvas is not initialized".into())
        })?;

        let rendered = canvas.render_if_dirty(&self.resources)?;

        if rendered {
            self.stats.register_submission(1);
        }

        Ok(rendered)
    }

    pub fn resize_horizontal_canvas(
        &mut self,
        resolution: Resolution,
    ) -> Result<Option<CanvasRenderTarget>> {
        if !self.is_ready() {
            return Err(StreamForgeError::Rendering("Renderer is not ready".into()));
        }

        let canvas = self.horizontal_canvas.as_mut().ok_or_else(|| {
            StreamForgeError::Rendering("Horizontal canvas is not initialized".into())
        })?;

        let previous = canvas.resize(&mut self.resources, resolution)?;
        if previous.is_some() {
            self.stats.register_submission(1);
        }
        Ok(previous)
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
