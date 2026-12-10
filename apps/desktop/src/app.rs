use eframe::{App, CreationContext, Frame};

use egui::{CentralPanel, Context, TopBottomPanel};

use streamforge_core::{Result, StreamForgeError};

use streamforge_engine::{EngineConfig, StreamForgeEngine};

use streamforge_renderer::{Canvas, ForgeRenderer, GpuContext, GpuInfo};

use crate::screens::renderer_diagnostics::{RendererDiagnosticsScreen, RendererDiagnosticsTab};

use streamforge_settings::{LoadSource, SettingsStore};

use crate::persistence::{StorageAction, StorageInfo};

use crate::screens::settings::SettingsTab;

use crate::{
    layout::LayoutState,
    panels::{HeaderPanel, StatusBar, StudioPanel},
    performance::PerformanceMonitor,
    persistence::{AutoSave, SettingsSnapshot, WindowSettings},
    screens::SettingsScreen,
    state::StudioState,
    theme::{Spacing, ThemeManager},
};

use std::time::{Duration, Instant};

use streamforge_renderer::MemoryBudget;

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

    settings_tab: SettingsTab,

    storage_info: StorageInfo,

    storage_confirmation: Option<StorageAction>,

    renderer: ForgeRenderer,

    show_renderer_diagnostics: bool,

    renderer_diagnostic_error: Option<String>,

    renderer_diagnostics_tab: RendererDiagnosticsTab,

    resource_diagnostic_error: Option<String>,

    last_resource_cleanup: Instant,

    resource_low_power_mode: bool,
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

        let gpu_context = GpuContext::new(
            &render_state.adapter,
            &render_state.device,
            &render_state.queue,
        );

        let mut renderer = ForgeRenderer::new(gpu_context);

        renderer.initialize()?;

        let resource_low_power_mode = snapshot.low_power_mode;

        if resource_low_power_mode {
            renderer.set_memory_budget(MemoryBudget::low_power())?;
        }

        let gpu_info = renderer.context().info().clone();

        tracing::info!(
            gpu = %gpu_info.name,
            vendor = %gpu_info.vendor_name(),
            backend = %gpu_info.backend,
            device_type = %gpu_info.device_type,
            max_texture_dimension =
                gpu_info.max_texture_dimension,
            "Graphics adapter initialized"
        );

        let mut config = EngineConfig::default();

        let video = &snapshot.studio.video;

        config.horizontal.resolution =
            streamforge_core::Resolution::new(video.horizontal_width, video.horizontal_height);

        config.horizontal.fps = video.fps;

        config.horizontal.bitrate = video.bitrate_kbps;

        config.vertical.resolution =
            streamforge_core::Resolution::new(video.vertical_width, video.vertical_height);

        config.vertical.fps = video.fps;

        config.vertical.bitrate = video.bitrate_kbps;

        config.vertical_enabled = snapshot.vertical_enabled;

        for settings in [&config.horizontal, &config.vertical] {
            if !settings.is_valid() {
                return Err(StreamForgeError::InvalidConfiguration(
                    "Invalid saved video settings".into(),
                ));
            }

            if !renderer
                .context()
                .supports_texture_size(settings.resolution.width, settings.resolution.height)
            {
                return Err(StreamForgeError::Rendering(format!(
                    "Resolution {} x {} exceeds GPU limits",
                    settings.resolution.width, settings.resolution.height,
                )));
            }
        }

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

            settings_tab: SettingsTab::default(),

            storage_info: StorageInfo::default(),

            storage_confirmation: None,

            renderer,

            show_renderer_diagnostics: false,

            renderer_diagnostic_error: None,

            renderer_diagnostics_tab: RendererDiagnosticsTab::default(),

            resource_diagnostic_error: None,

            last_resource_cleanup: Instant::now(),

            resource_low_power_mode,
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

    fn refresh_storage_info(&mut self) {
        let store = self.autosave.store();

        self.storage_info = StorageInfo {
            directory: store.config_directory().display().to_string(),

            primary_exists: store.primary_exists(),

            backup_exists: store.backup_exists(),

            primary_size: store.primary_size(),

            backup_size: store.backup_size(),
        };
    }

    fn apply_settings_snapshot(&mut self, ctx: &Context, mut snapshot: SettingsSnapshot) {
        snapshot.normalize();

        self.theme_manager.set_settings(ctx, snapshot.theme);

        self.layout = snapshot.layout;

        self.studio = snapshot.studio;

        self.low_power_mode = snapshot.low_power_mode;

        self.vertical_canvas.enabled = snapshot.vertical_enabled;

        self.window_settings = snapshot.window;

        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(
            self.window_settings.width,
            self.window_settings.height,
        )));

        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(
            self.window_settings.maximized,
        ));

        self.studio.show_settings = true;

        self.sync_video_settings();

        ctx.request_repaint();
    }

    fn validate_imported_snapshot(snapshot: &SettingsSnapshot) -> anyhow::Result<()> {
        use streamforge_core::Resolution;

        let video = &snapshot.studio.video;

        let horizontal = Resolution::new(video.horizontal_width, video.horizontal_height);

        let vertical = Resolution::new(video.vertical_width, video.vertical_height);

        anyhow::ensure!(
            horizontal.is_valid()
                && !horizontal.is_vertical()
                && horizontal.width <= 3840
                && horizontal.height <= 2160,
            "Invalid horizontal resolution"
        );

        anyhow::ensure!(
            vertical.is_valid()
                && vertical.is_vertical()
                && vertical.width <= 2160
                && vertical.height <= 3840,
            "Invalid vertical resolution"
        );

        anyhow::ensure!((1..=120).contains(&video.fps), "Invalid frame rate");

        anyhow::ensure!(
            (500..=50000).contains(&video.bitrate_kbps),
            "Invalid video bitrate"
        );

        anyhow::ensure!(
            !snapshot.studio.scenes.is_empty(),
            "Configuration must contain at least one scene"
        );

        Ok(())
    }

    fn execute_storage_action(
        &mut self,
        ctx: &Context,
        action: StorageAction,
    ) -> anyhow::Result<Option<String>> {
        match action {
            StorageAction::Save => {
                self.update_window_settings(ctx);

                let snapshot = self.create_settings_snapshot();

                self.autosave.force_save(&snapshot)?;

                Ok(Some("Configuration saved successfully.".into()))
            }

            StorageAction::Export => {
                let path = rfd::FileDialog::new()
                    .add_filter("JSON Configuration", &["json"])
                    .set_file_name("streamforge-config.json")
                    .save_file();

                let Some(path) = path else {
                    return Ok(None);
                };

                self.update_window_settings(ctx);

                let snapshot = self.create_settings_snapshot();

                let store = self.autosave.store();

                anyhow::ensure!(
                    path.as_path() != store.primary_path() && path.as_path() != store.backup_path(),
                    "Select an external export file"
                );

                store.export(&path, &snapshot)?;

                Ok(Some("Configuration exported successfully.".into()))
            }

            StorageAction::Import => {
                let path = rfd::FileDialog::new()
                    .add_filter("JSON Configuration", &["json"])
                    .pick_file();

                let Some(path) = path else {
                    return Ok(None);
                };

                let mut snapshot: SettingsSnapshot = self.autosave.store().import(&path)?;

                snapshot.normalize();

                Self::validate_imported_snapshot(&snapshot)?;

                self.autosave.force_save(&snapshot)?;

                self.apply_settings_snapshot(ctx, snapshot);

                Ok(Some("Configuration imported successfully.".into()))
            }

            StorageAction::CreateBackup => {
                self.update_window_settings(ctx);

                let snapshot = self.create_settings_snapshot();

                self.autosave.force_save(&snapshot)?;

                self.autosave.store().create_backup(&snapshot)?;

                Ok(Some("Backup created successfully.".into()))
            }

            StorageAction::RestoreBackup => {
                let mut snapshot: SettingsSnapshot = self.autosave.store().load_backup()?;

                snapshot.normalize();

                Self::validate_imported_snapshot(&snapshot)?;

                self.autosave.force_save(&snapshot)?;

                self.apply_settings_snapshot(ctx, snapshot);

                Ok(Some("Backup restored successfully.".into()))
            }

            StorageAction::OpenFolder => {
                let directory = self.autosave.store().config_directory();

                open::that(directory)?;

                Ok(None)
            }

            StorageAction::Reset => {
                let mut snapshot = SettingsSnapshot::default();

                snapshot.normalize();

                self.autosave.force_save(&snapshot)?;

                self.apply_settings_snapshot(ctx, snapshot);

                Ok(Some("Default configuration restored.".into()))
            }
        }
    }

    fn handle_storage_action(&mut self, ctx: &Context, action: StorageAction) {
        match self.execute_storage_action(ctx, action) {
            Ok(Some(message)) => {
                self.studio.notification = Some(message);
            }

            Ok(None) => {}

            Err(error) => {
                tracing::error!(
                    %error,
                    "Storage operation failed"
                );

                self.studio.notification = Some(format!("Storage error: {error}"));
            }
        }

        self.refresh_storage_info();
    }

    fn render_storage_confirmation(&mut self, ctx: &Context) {
        let Some(action) = self.storage_confirmation else {
            return;
        };

        let message = match action {
            StorageAction::Import => {
                "Importing a configuration will replace \
             your current preferences."
            }

            StorageAction::RestoreBackup => {
                "Restoring the backup will replace \
             your current configuration."
            }

            StorageAction::Reset => {
                "This will reset all local preferences \
             to their default values."
            }

            StorageAction::CreateBackup => "This will replace the existing local backup.",

            _ => {
                self.storage_confirmation = None;
                return;
            }
        };

        let mut confirmed = false;
        let mut cancelled = false;

        egui::Window::new("Confirm operation")
            .id(egui::Id::new("storage_confirmation"))
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label(message);

                ui.add_space(12.0);

                ui.horizontal(|ui| {
                    if ui.button("Cancel").clicked() {
                        cancelled = true;
                    }

                    if ui.button("Confirm").clicked() {
                        confirmed = true;
                    }
                });
            });

        if cancelled {
            self.storage_confirmation = None;
        }

        if confirmed {
            self.storage_confirmation = None;

            self.handle_storage_action(ctx, action);
        }
    }

    fn render_renderer_diagnostics(&mut self, ctx: &Context) {
        if ctx.input(|input| input.key_pressed(egui::Key::F8)) {
            self.show_renderer_diagnostics = !self.show_renderer_diagnostics;
        }

        RendererDiagnosticsScreen::show(
            ctx,
            &mut self.show_renderer_diagnostics,
            &mut self.renderer,
            &mut self.renderer_diagnostic_error,
            &mut self.renderer_diagnostics_tab,
            &mut self.resource_diagnostic_error,
        );
    }

    fn update_gpu_resources(&mut self) {
        if self.resource_low_power_mode != self.low_power_mode {
            let budget = if self.low_power_mode {
                MemoryBudget::low_power()
            } else {
                MemoryBudget::default()
            };

            match self.renderer.set_memory_budget(budget) {
                Ok(()) => {
                    self.resource_low_power_mode = self.low_power_mode;

                    tracing::info!(
                        low_power = self.low_power_mode,
                        cache_limit = budget.max_cached_bytes,
                        "GPU memory budget updated"
                    );
                }

                Err(error) => {
                    tracing::warn!(
                        %error,
                        "Failed to update GPU memory budget"
                    );

                    // Evitar reintentos y logs
                    // en cada actualización de UI.
                    self.resource_low_power_mode = self.low_power_mode;
                }
            }
        }

        if self.last_resource_cleanup.elapsed() < Duration::from_secs(1) {
            return;
        }

        self.last_resource_cleanup = Instant::now();

        if self.renderer.resource_stats().cached_bytes() == 0 {
            return;
        }

        self.renderer.cleanup_resources();
    }
}

impl App for StreamForgeApp {
    fn update(&mut self, ctx: &Context, _frame: &mut Frame) {
        self.performance.update();

        self.theme_manager.sync_system_theme(ctx);

        self.render_header(ctx);

        self.render_status_bar(ctx);

        self.sync_video_settings();

        let settings_was_open = self.studio.show_settings;

        self.render_studio(ctx);

        if self.studio.show_settings && !settings_was_open {
            self.refresh_storage_info();
        }

        if let Some(action) = SettingsScreen::show(
            ctx,
            &mut self.studio,
            &mut self.settings_tab,
            &self.storage_info,
        ) {
            match action {
                StorageAction::Import
                | StorageAction::RestoreBackup
                | StorageAction::CreateBackup
                | StorageAction::Reset => {
                    self.storage_confirmation = Some(action);
                }

                _ => {
                    self.handle_storage_action(ctx, action);
                }
            }
        }

        self.render_storage_confirmation(ctx);

        self.update_gpu_resources();

        self.render_renderer_diagnostics(ctx);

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
