use std::time::Duration;

use eframe::{App, CreationContext, Frame};

use egui::{CentralPanel, Context, TopBottomPanel, Visuals};

use streamforge_core::{Result, StreamForgeError};

use streamforge_engine::{EngineConfig, StreamForgeEngine};

use streamforge_renderer::{Canvas, GpuInfo};

use crate::{
    panels::{HeaderPanel, PreviewPanel, StatusBar},
    performance::PerformanceMonitor,
};

pub struct StreamForgeApp {
    engine: StreamForgeEngine,

    gpu_info: GpuInfo,

    horizontal_canvas: Canvas,
    vertical_canvas: Canvas,

    performance: PerformanceMonitor,

    low_power_mode: bool,
}

impl StreamForgeApp {
    pub fn new(cc: &CreationContext<'_>) -> Result<Self> {
        cc.egui_ctx.set_visuals(Visuals::dark());

        cc.egui_ctx.style_mut(|style| {
            style.animation_time = 0.0;
        });

        let render_state = cc.wgpu_render_state.as_ref().ok_or_else(|| {
            StreamForgeError::Rendering("WGPU render state is unavailable".into())
        })?;

        let gpu_info = GpuInfo::from_adapter(&render_state.adapter);

        tracing::info!(
            gpu = %gpu_info.name,
            vendor = %gpu_info.vendor_name(),
            backend = %gpu_info.backend,
            device_type = %gpu_info.device_type,
            max_texture_dimension =
                gpu_info.max_texture_dimension,
            "Graphics adapter initialized"
        );

        let config = EngineConfig::default();

        let mut horizontal_canvas = Canvas::horizontal();

        horizontal_canvas.resolution = config.horizontal.resolution;

        let mut vertical_canvas = Canvas::vertical();

        vertical_canvas.resolution = config.vertical.resolution;

        vertical_canvas.enabled = config.vertical_enabled;

        let mut engine = StreamForgeEngine::new(config);

        engine.initialize()?;

        Ok(Self {
            engine,

            gpu_info,

            horizontal_canvas,
            vertical_canvas,

            performance: PerformanceMonitor::new(),

            low_power_mode: false,
        })
    }

    fn repaint_interval(&self) -> Duration {
        if self.low_power_mode {
            Duration::from_millis(250)
        } else {
            Duration::from_millis(100)
        }
    }

    fn render_header(&mut self, ctx: &Context) {
        TopBottomPanel::top("main_header")
            .exact_height(48.0)
            .show(ctx, |ui| {
                ui.add_space(8.0);

                HeaderPanel::show(
                    ui,
                    &mut self.vertical_canvas.enabled,
                    &mut self.low_power_mode,
                );
            });
    }

    fn render_status_bar(&self, ctx: &Context) {
        TopBottomPanel::bottom("status_bar")
            .exact_height(28.0)
            .show(ctx, |ui| {
                ui.add_space(4.0);

                StatusBar::show(
                    ui,
                    self.performance.stats(),
                    &self.gpu_info,
                    self.low_power_mode,
                );
            });
    }

    fn render_preview(&self, ctx: &Context) {
        CentralPanel::default().show(ctx, |ui| {
            ui.add_space(12.0);

            PreviewPanel::show(ui, &self.horizontal_canvas, &self.vertical_canvas);
        });
    }
}

impl App for StreamForgeApp {
    fn update(&mut self, ctx: &Context, _frame: &mut Frame) {
        self.performance.update();

        self.render_header(ctx);

        self.render_status_bar(ctx);

        self.render_preview(ctx);

        ctx.request_repaint_after(self.repaint_interval());
    }
}

impl Drop for StreamForgeApp {
    fn drop(&mut self) {
        self.engine.stop();

        tracing::info!("StreamForge application closed");
    }
}
