use std::time::Duration;

use eframe::{App, CreationContext, Frame};

use egui::{CentralPanel, Context, TopBottomPanel};

use streamforge_core::{Result, StreamForgeError};

use streamforge_engine::{EngineConfig, StreamForgeEngine};

use streamforge_renderer::{Canvas, GpuInfo};

use crate::{
    panels::{HeaderPanel, PreviewPanel, StatusBar},
    performance::PerformanceMonitor,
    theme::{Spacing, ThemeManager},
};

pub struct StreamForgeApp {
    engine: StreamForgeEngine,

    gpu_info: GpuInfo,

    horizontal_canvas: Canvas,

    vertical_canvas: Canvas,

    performance: PerformanceMonitor,

    low_power_mode: bool,

    theme_manager: ThemeManager,
}

impl StreamForgeApp {
    pub fn new(cc: &CreationContext<'_>) -> Result<Self> {
        let theme_manager = ThemeManager::new(&cc.egui_ctx);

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

            theme_manager,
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
        let mut theme_settings = self.theme_manager.settings();

        let colors = *self.theme_manager.colors();

        TopBottomPanel::top("main_header")
            .exact_height(Spacing::HEADER_HEIGHT)
            .frame(
                egui::Frame::new()
                    .fill(colors.surface)
                    .inner_margin(egui::Margin::symmetric(12, 8)),
            )
            .show(ctx, |ui| {
                HeaderPanel::show(
                    ui,
                    &mut self.vertical_canvas.enabled,
                    &mut self.low_power_mode,
                    &mut theme_settings,
                    &colors,
                );
            });

        self.theme_manager.set_settings(ctx, theme_settings);
    }

    fn render_status_bar(&self, ctx: &Context) {
        let colors = self.theme_manager.colors();

        TopBottomPanel::bottom("status_bar")
            .exact_height(Spacing::STATUS_BAR_HEIGHT)
            .frame(
                egui::Frame::new()
                    .fill(colors.surface)
                    .inner_margin(egui::Margin::symmetric(12, 4)),
            )
            .show(ctx, |ui| {
                StatusBar::show(
                    ui,
                    self.performance.stats(),
                    &self.gpu_info,
                    self.low_power_mode,
                    colors,
                );
            });
    }

    fn render_preview(&self, ctx: &Context) {
        let colors = self.theme_manager.colors();

        CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(colors.background)
                    .inner_margin(egui::Margin::same(12)),
            )
            .show(ctx, |ui| {
                PreviewPanel::show(ui, &self.horizontal_canvas, &self.vertical_canvas, colors);
            });
    }
}

impl App for StreamForgeApp {
    fn update(&mut self, ctx: &Context, _frame: &mut Frame) {
        self.performance.update();

        self.theme_manager.sync_system_theme(ctx);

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
