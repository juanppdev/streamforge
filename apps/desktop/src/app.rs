use std::time::Duration;

use eframe::{App, CreationContext, Frame};

use egui::{CentralPanel, Context, TopBottomPanel};

use streamforge_core::{Result, StreamForgeError};

use streamforge_engine::{EngineConfig, StreamForgeEngine};

use streamforge_renderer::{Canvas, GpuInfo};

use streamforge_settings::{LoadSource, SettingsStore};

use crate::{
    layout::LayoutState,
    panels::{HeaderPanel, StatusBar, StudioPanel},
    performance::PerformanceMonitor,
    persistence::{AutoSave, SettingsSnapshot, WindowSettings},
    screens::SettingsScreen,
    state::StudioState,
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

    studio: StudioState,

    layout: LayoutState,

    autosave: AutoSave,

    window_settings: WindowSettings,
}

impl StreamForgeApp {
    pub fn new(
        cc: &CreationContext<'_>,
        snapshot: SettingsSnapshot,
        store: SettingsStore,
        source: LoadSource,
    ) -> Result<Self> {
        let mut theme_manager = ThemeManager::new(&cc.egui_ctx);

        theme_manager.set_settings(&cc.egui_ctx, snapshot.theme);

        let mut autosave = AutoSave::new(store);

        if source == LoadSource::Primary {
            if let Err(error) = autosave.mark_saved(&snapshot) {
                tracing::warn!(
                    %error,
                    "Unable to initialize autosave baseline"
                );
            }
        }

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

        vertical_canvas.enabled = snapshot.vertical_enabled;

        let mut engine = StreamForgeEngine::new(config);

        engine.initialize()?;

        Ok(Self {
            engine,

            gpu_info,

            horizontal_canvas,

            vertical_canvas,

            performance: PerformanceMonitor::new(),

            low_power_mode: snapshot.low_power_mode,

            theme_manager,

            studio: snapshot.studio,

            layout: snapshot.layout,

            window_settings: snapshot.window,

            autosave,
        })
    }

    fn create_settings_snapshot(&self) -> SettingsSnapshot {
        SettingsSnapshot {
            theme: self.theme_manager.settings(),

            layout: self.layout.clone(),

            studio: self.studio.clone(),

            window: self.window_settings.clone(),

            low_power_mode: self.low_power_mode,

            vertical_enabled: self.vertical_canvas.enabled,
        }
    }

    fn update_window_settings(&mut self, ctx: &Context) {
        ctx.input(|input| {
            let viewport = input.viewport();

            let maximized = viewport.maximized.unwrap_or(self.window_settings.maximized);

            let minimized = viewport.minimized.unwrap_or(false);

            if minimized {
                return;
            }

            self.window_settings.maximized = maximized;

            if maximized {
                return;
            }

            if let Some(rect) = viewport.inner_rect {
                if rect.width() >= 1000.0 && rect.height() >= 650.0 {
                    self.window_settings.width = rect.width();

                    self.window_settings.height = rect.height();
                }
            }

            if let Some(rect) = viewport.outer_rect {
                self.window_settings.position = Some([rect.min.x, rect.min.y]);
            }
        });
    }

    fn update_persistence(&mut self, ctx: &Context) {
        if !self.autosave.should_check() {
            return;
        }

        self.update_window_settings(ctx);

        let snapshot = self.create_settings_snapshot();

        if let Err(error) = self.autosave.observe(&snapshot) {
            tracing::warn!(
                %error,
                "Unable to save configuration"
            );
        }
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

    fn render_studio(&mut self, ctx: &Context) {
        let colors = *self.theme_manager.colors();

        CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(colors.background)
                    .inner_margin(egui::Margin::same(8)),
            )
            .show(ctx, |ui| {
                StudioPanel::show(
                    ui,
                    &mut self.studio,
                    &mut self.layout,
                    &self.horizontal_canvas,
                    &self.vertical_canvas,
                    &colors,
                );
            });
    }

    fn sync_video_settings(&mut self) {
        self.horizontal_canvas.resolution.width = self.studio.video.horizontal_width;

        self.horizontal_canvas.resolution.height = self.studio.video.horizontal_height;

        self.vertical_canvas.resolution.width = self.studio.video.vertical_width;

        self.vertical_canvas.resolution.height = self.studio.video.vertical_height;
    }
}

impl App for StreamForgeApp {
    fn update(&mut self, ctx: &Context, _frame: &mut Frame) {
        self.performance.update();

        self.theme_manager.sync_system_theme(ctx);

        self.render_header(ctx);

        self.render_status_bar(ctx);

        self.sync_video_settings();

        self.render_studio(ctx);

        SettingsScreen::show(ctx, &mut self.studio);

        self.update_persistence(ctx);

        if ctx.input(|input| input.viewport().close_requested()) {
            self.update_window_settings(ctx);
        }

        ctx.request_repaint_after(self.repaint_interval());
    }
}

impl Drop for StreamForgeApp {
    fn drop(&mut self) {
        let snapshot = self.create_settings_snapshot();

        if let Err(error) = self.autosave.flush(&snapshot) {
            tracing::error!(
                %error,
                "Unable to save configuration on exit"
            );
        }

        self.engine.stop();

        tracing::info!("StreamForge application closed");
    }
}
