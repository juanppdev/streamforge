use std::time::Instant;

use streamforge_core::{Result, StreamForgeError};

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

pub struct ForgeRenderer {
    context: GpuContext,

    state: RendererState,

    diagnostic_pipeline: Option<DiagnosticPipeline>,

    diagnostic_report: Option<DiagnosticReport>,

    stats: RendererStats,
}

impl ForgeRenderer {
    pub fn new(context: GpuContext) -> Self {
        Self {
            context,

            state: RendererState::Created,

            diagnostic_pipeline: None,

            diagnostic_report: None,

            stats: RendererStats::default(),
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
}
