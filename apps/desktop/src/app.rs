use eframe::{App, CreationContext, Frame};

use egui::{CentralPanel, Context, TopBottomPanel};

use streamforge_core::{Result, StreamForgeError};

use streamforge_engine::{EngineConfig, StreamForgeEngine};

use streamforge_renderer::{Canvas, ForgeRenderer, GpuContext, GpuInfo};

use crate::screens::renderer_diagnostics::{RendererDiagnosticsScreen, RendererDiagnosticsTab};

use streamforge_settings::{LoadSource, SettingsStore};

use crate::persistence::{StorageAction, StorageInfo};

use crate::screens::settings::SettingsTab;

use streamforge_core::{CanvasOrientation, Resolution};

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use streamforge_renderer::{CanvasRenderTarget, CanvasRenderer};

enum RetiredCanvas {
    Target(CanvasRenderTarget),
    Full(CanvasRenderer),
}

use crate::gpu_preview::CanvasTextureRegistry;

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
    composition: crate::composition::SceneComposition,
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
    updates: crate::screens::updates::UpdatesScreen,

    storage_info: StorageInfo,

    storage_confirmation: Option<StorageAction>,

    renderer: ForgeRenderer,

    show_renderer_diagnostics: bool,

    renderer_diagnostic_error: Option<String>,

    renderer_diagnostics_tab: RendererDiagnosticsTab,

    resource_diagnostic_error: Option<String>,

    last_resource_cleanup: Instant,

    resource_low_power_mode: bool,

    canvas_texture_registry: CanvasTextureRegistry,

    vertical_texture_registry: CanvasTextureRegistry,
    retired_canvas_targets: Vec<(RetiredCanvas, Arc<AtomicBool>)>,
    pending_snapshot: Option<(SettingsSnapshot, String)>,
    budget_retry_at: Instant,

    canvas_error: Option<String>,
}

impl StreamForgeApp {
    pub fn new(
        cc: &CreationContext<'_>,
        mut snapshot: SettingsSnapshot,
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

        let mut recovered = false;
        if Self::validate_imported_snapshot(&mut snapshot).is_err() {
            recovered = true;
            tracing::warn!("Invalid saved configuration; repairing video and scene data");
            snapshot.studio.video = Default::default();
            if snapshot.studio.validate_structure().is_err() {
                snapshot.studio = Default::default();
            }
        }
        for (w, h) in [
            (
                snapshot.studio.video.horizontal_width,
                snapshot.studio.video.horizontal_height,
            ),
            (
                snapshot.studio.video.vertical_width,
                snapshot.studio.video.vertical_height,
            ),
        ] {
            if !renderer.context().supports_texture_size(w, h) {
                recovered = true;
                snapshot.studio.video = Default::default();
                break;
            }
        }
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

        if let Err(error) = renderer.initialize_horizontal_canvas(horizontal_canvas.resolution) {
            tracing::warn!(%error, "Retrying canvas with HD resolution");
            recovered = true;
            config.horizontal.resolution = Resolution::HD;
            horizontal_canvas.resolution = Resolution::HD;
            snapshot.studio.video.horizontal_width = Resolution::HD.width;
            snapshot.studio.video.horizontal_height = Resolution::HD.height;
            renderer.initialize_horizontal_canvas(Resolution::HD)?;
        }
        if recovered {
            snapshot.studio.notification =
                Some("Invalid settings recovered; review video and scene settings.".into());
        }

        let mut canvas_texture_registry =
            CanvasTextureRegistry::new(render_state.clone(), CanvasOrientation::Horizontal);

        canvas_texture_registry.register(&renderer)?;

        let mut vertical_canvas = Canvas::vertical();

        vertical_canvas.resolution = config.vertical.resolution;

        vertical_canvas.enabled = snapshot.vertical_enabled;

        let mut vertical_texture_registry =
            CanvasTextureRegistry::new(render_state.clone(), CanvasOrientation::Vertical);
        if vertical_canvas.enabled {
            match renderer
                .initialize_canvas(CanvasOrientation::Vertical, vertical_canvas.resolution)
            {
                Ok(()) => {
                    vertical_texture_registry.register(&renderer)?;
                }
                Err(error) => {
                    tracing::warn!(%error, "Vertical canvas disabled after initialization failure");
                    vertical_canvas.enabled = false;
                    config.vertical_enabled = false;
                    snapshot.studio.notification =
                        Some(format!("Vertical canvas unavailable: {error}"));
                }
            }
        }
        let mut engine = StreamForgeEngine::new(config);

        engine.initialize()?;

        Ok(Self {
            composition: Default::default(),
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
            updates: Default::default(),

            storage_info: StorageInfo::default(),

            storage_confirmation: None,

            renderer,

            show_renderer_diagnostics: false,

            renderer_diagnostic_error: None,

            renderer_diagnostics_tab: RendererDiagnosticsTab::default(),

            resource_diagnostic_error: None,

            last_resource_cleanup: Instant::now(),

            resource_low_power_mode,

            canvas_texture_registry,
            vertical_texture_registry,

            retired_canvas_targets: Vec::new(),
            pending_snapshot: None,
            budget_retry_at: Instant::now(),

            canvas_error: None,
        })
    }

    fn create_settings_snapshot(&self) -> SettingsSnapshot {
        SettingsSnapshot {
            theme: self.theme_manager.settings(),

            layout: self.layout.clone(),

            studio: {
                let mut studio = self.studio.clone();
                let config = self.engine.config();
                studio.video.horizontal_width = config.horizontal.resolution.width;
                studio.video.horizontal_height = config.horizontal.resolution.height;
                studio.video.vertical_width = config.vertical.resolution.width;
                studio.video.vertical_height = config.vertical.resolution.height;
                studio.video.fps = config.horizontal.fps;
                studio.video.bitrate_kbps = config.horizontal.bitrate;
                studio
            },

            window: self.window_settings.clone(),

            low_power_mode: self.low_power_mode,

            vertical_enabled: self.engine.config().vertical_enabled,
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
        let colors = self.theme_manager.colors().clone();

        let horizontal_texture = self.canvas_texture_registry.texture_id();
        let vertical_texture = self.vertical_texture_registry.texture_id();

        CentralPanel::default()
            .frame(egui::Frame::new().fill(colors.background).inner_margin(8))
            .show(ctx, |ui| {
                StudioPanel::show(
                    ui,
                    &mut self.studio,
                    &mut self.layout,
                    &self.horizontal_canvas,
                    &self.vertical_canvas,
                    horizontal_texture,
                    vertical_texture,
                    &colors,
                );
            });
    }

    fn sync_video_settings(&mut self, ctx: &Context) {
        let draft = crate::panels::sources::live_draft(ctx, &self.studio);
        let editor_draft = crate::scene_editor::draft(ctx, &self.studio);
        if let Err(e) = self.composition.sync(
            &self.studio,
            &mut self.renderer,
            self.vertical_canvas.enabled,
            draft.as_ref().map(|d| &d.source).or(editor_draft.as_ref()),
        ) {
            self.studio.notification = Some(format!("Composition: {e}"));
        }

        let vertical_resolution = Resolution::new(
            self.studio.video.vertical_width,
            self.studio.video.vertical_height,
        );

        if let Err(error) =
            self.sync_vertical_canvas(self.vertical_canvas.enabled, vertical_resolution)
        {
            self.studio.notification = Some(format!("Vertical canvas: {error}"));
            self.vertical_canvas.enabled =
                self.renderer.canvas(CanvasOrientation::Vertical).is_some();
            self.studio.video.vertical_width = self.vertical_canvas.resolution.width;
            self.studio.video.vertical_height = self.vertical_canvas.resolution.height;
        }

        self.update_gpu_canvas();
        let mut config = self.engine.config().clone();
        config.horizontal.resolution = self.horizontal_canvas.resolution;
        config.vertical.resolution = self.vertical_canvas.resolution;
        config.horizontal.fps = self.studio.video.fps;
        config.vertical.fps = self.studio.video.fps;
        config.horizontal.bitrate = self.studio.video.bitrate_kbps;
        config.vertical.bitrate = self.studio.video.bitrate_kbps;
        config.vertical_enabled = self.vertical_canvas.enabled;
        if let Err(error) = self.engine.update_config(config) {
            tracing::warn!(%error, "Engine config rejected");
        }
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

        crate::scene_editor::clear(ctx);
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

        ctx.request_repaint();
    }

    fn validate_imported_snapshot(snapshot: &mut SettingsSnapshot) -> anyhow::Result<()> {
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

        snapshot.studio.validate_structure()?;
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
                    path.as_path() != store.primary_path()
                        && path.as_path() != store.backup_path()
                        && path != store.manual_backup_path(),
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

                Self::validate_imported_snapshot(&mut snapshot)?;

                self.pending_snapshot =
                    Some((snapshot, "Configuration imported successfully.".into()));
                ctx.request_repaint();
                Ok(None)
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

                Self::validate_imported_snapshot(&mut snapshot)?;

                self.pending_snapshot = Some((snapshot, "Backup restored successfully.".into()));
                ctx.request_repaint();
                Ok(None)
            }

            StorageAction::OpenFolder => {
                let directory = self.autosave.store().config_directory();

                open::that(directory)?;

                Ok(None)
            }

            StorageAction::Reset => {
                let mut snapshot = SettingsSnapshot::default();

                snapshot.normalize();

                self.pending_snapshot = Some((snapshot, "Default configuration restored.".into()));
                ctx.request_repaint();
                Ok(None)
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
        if self.resource_low_power_mode != self.low_power_mode
            && Instant::now() >= self.budget_retry_at
        {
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

                    self.budget_retry_at = Instant::now() + Duration::from_secs(5);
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

    fn retire_canvas(&mut self, resource: RetiredCanvas) {
        let completed = Arc::new(AtomicBool::new(false));
        let signal = completed.clone();
        self.renderer
            .context()
            .queue()
            .on_submitted_work_done(move || {
                signal.store(true, Ordering::Release);
            });
        self.retired_canvas_targets.push((resource, completed));
    }

    fn resize_preview(&mut self, resolution: Resolution) -> Result<()> {
        self.resize_oriented_preview(CanvasOrientation::Horizontal, resolution)
    }

    fn resize_oriented_preview(
        &mut self,
        orientation: CanvasOrientation,
        resolution: Resolution,
    ) -> Result<()> {
        if let Some(previous) = self.renderer.resize_canvas(orientation, resolution)? {
            let result = match orientation {
                CanvasOrientation::Horizontal => {
                    self.canvas_texture_registry.replace(&self.renderer)
                }
                CanvasOrientation::Vertical => {
                    self.vertical_texture_registry.replace(&self.renderer)
                }
            };
            // Preserve tracking even if registry replacement fails. Unregister the old view before retirement.
            if result.is_err() {
                match orientation {
                    CanvasOrientation::Horizontal => self.canvas_texture_registry.unregister(),
                    CanvasOrientation::Vertical => self.vertical_texture_registry.unregister(),
                }
            }
            self.retire_canvas(RetiredCanvas::Target(previous));
            match orientation {
                CanvasOrientation::Horizontal => self.horizontal_canvas.resolution = resolution,
                CanvasOrientation::Vertical => self.vertical_canvas.resolution = resolution,
            }
            result?;
        }
        Ok(())
    }

    fn sync_vertical_canvas(&mut self, enabled: bool, resolution: Resolution) -> Result<()> {
        let orientation = CanvasOrientation::Vertical;
        CanvasRenderer::validate_oriented(resolution, orientation)?;
        if !self
            .renderer
            .context()
            .supports_texture_size(resolution.width, resolution.height)
        {
            return Err(StreamForgeError::Rendering(
                "Vertical resolution exceeds GPU limits".into(),
            ));
        }
        if !enabled {
            self.vertical_texture_registry.unregister();
            if let Some(canvas) = self.renderer.take_canvas(orientation) {
                self.retire_canvas(RetiredCanvas::Full(canvas));
            }
            self.vertical_canvas.resolution = resolution;
            self.vertical_canvas.enabled = false;
            return Ok(());
        }
        if self.renderer.canvas(orientation).is_none() {
            self.renderer.initialize_canvas(orientation, resolution)?;
            self.vertical_canvas.resolution = resolution;
        } else {
            self.resize_oriented_preview(orientation, resolution)?;
        }
        if !self.vertical_texture_registry.is_registered() {
            self.vertical_texture_registry.register(&self.renderer)?;
        }
        self.vertical_canvas.enabled = true;
        self.renderer.render_canvas(orientation)?;
        Ok(())
    }

    fn release_retired_resource(&mut self, resource: RetiredCanvas) -> Result<()> {
        match resource {
            RetiredCanvas::Target(target) => self.renderer.release_canvas_target(target),
            RetiredCanvas::Full(canvas) => self.renderer.release_retired_canvas(canvas),
        }
    }

    fn update_horizontal_gpu_canvas(&mut self) -> Result<()> {
        let requested = Resolution::new(
            self.studio.video.horizontal_width,
            self.studio.video.horizontal_height,
        );
        self.resize_preview(requested)?;
        if !self.canvas_texture_registry.is_registered() {
            self.canvas_texture_registry.register(&self.renderer)?;
        }
        self.renderer.render_horizontal_canvas()?;
        Ok(())
    }

    fn release_retired_canvas_targets(&mut self) {
        if self.retired_canvas_targets.is_empty() {
            return;
        }
        if let Err(error) = self
            .renderer
            .context()
            .device()
            .poll(eframe::egui_wgpu::wgpu::PollType::Poll)
        {
            tracing::error!(%error, "GPU retirement poll failed");
            return;
        }
        let mut i = 0;
        while i < self.retired_canvas_targets.len() {
            if self.retired_canvas_targets[i]
                .1
                .load(std::sync::atomic::Ordering::Acquire)
            {
                let (target, _) = self.retired_canvas_targets.swap_remove(i);
                if let Err(error) = self.release_retired_resource(target) {
                    tracing::error!(%error, "Target release failed");
                }
            } else {
                i += 1;
            }
        }
    }

    fn apply_pending_snapshot(&mut self, ctx: &Context) {
        let Some((mut snapshot, message)) = self.pending_snapshot.take() else {
            return;
        };
        let result = (|| -> anyhow::Result<()> {
            Self::validate_imported_snapshot(&mut snapshot)?;
            let v = &snapshot.studio.video;
            for (w, h) in [
                (v.horizontal_width, v.horizontal_height),
                (v.vertical_width, v.vertical_height),
            ] {
                anyhow::ensure!(
                    self.renderer.context().supports_texture_size(w, h),
                    "Resolution exceeds GPU limits"
                );
            }
            let previous_horizontal = self.horizontal_canvas.resolution;
            self.resize_preview(Resolution::new(v.horizontal_width, v.horizontal_height))?;
            if let Err(error) = self.sync_vertical_canvas(
                snapshot.vertical_enabled,
                Resolution::new(v.vertical_width, v.vertical_height),
            ) {
                if let Err(rollback) = self.resize_preview(previous_horizontal) {
                    tracing::error!(%rollback, "Horizontal rollback failed");
                }
                return Err(error.into());
            }
            ctx.data_mut(|data| {
                data.remove::<crate::panels::sources::VisualDraft>(
                    crate::panels::sources::visual_draft_key(),
                )
            });
            self.apply_settings_snapshot(ctx, snapshot);
            self.sync_video_settings(ctx);
            let confirmed = self.create_settings_snapshot();
            self.autosave.force_save(&confirmed)?;
            Ok(())
        })();
        self.studio.notification = Some(match result {
            Ok(()) => message,
            Err(e) => format!("Configuration operation failed: {e}"),
        });
        self.refresh_storage_info();
    }

    fn update_gpu_canvas(&mut self) {
        match self.update_horizontal_gpu_canvas() {
            Ok(()) => {
                self.canvas_error = None;
            }

            Err(error) => {
                let message = error.to_string();

                if self.canvas_error.as_deref() != Some(message.as_str()) {
                    tracing::error!(
                        %error,
                        "Unable to update horizontal canvas"
                    );
                }

                self.canvas_error = Some(message.clone());

                self.studio.notification = Some(message);

                // Roll back the requested settings if the
                // resource allocation was rejected.
                if let Some(canvas) = self.renderer.horizontal_canvas() {
                    let resolution = canvas.resolution();

                    self.studio.video.horizontal_width = resolution.width;

                    self.studio.video.horizontal_height = resolution.height;
                }
            }
        }
    }

    fn shutdown_gpu_canvas(&mut self) {
        self.canvas_texture_registry.unregister();
        self.vertical_texture_registry.unregister();

        let result = self
            .renderer
            .context()
            .device()
            .poll(eframe::egui_wgpu::wgpu::PollType::Wait);

        if let Err(error) = result {
            tracing::error!(
                %error,
                "GPU synchronization failed during shutdown"
            );

            // Do not return potentially in-use targets
            // to the reusable pool.
            return;
        }

        let targets = std::mem::take(&mut self.retired_canvas_targets);

        for (target, _) in targets {
            if let Err(error) = self.release_retired_resource(target) {
                tracing::error!(
                    %error,
                    "Unable to release retired canvas target"
                );
            }
        }

        if let Err(error) = self.renderer.shutdown_horizontal_canvas() {
            tracing::error!(
                %error,
                "Unable to release horizontal canvas"
            );
        }

        if let Some(canvas) = self.renderer.take_canvas(CanvasOrientation::Vertical) {
            if let Err(error) = self.renderer.release_retired_canvas(canvas) {
                tracing::error!(%error, "Vertical shutdown failed");
            }
        }
        self.renderer.clear_resource_cache();
        tracing::info!("Dual GPU canvas shutdown completed");
    }
}

impl App for StreamForgeApp {
    fn update(&mut self, ctx: &Context, _frame: &mut Frame) {
        self.release_retired_canvas_targets();
        self.apply_pending_snapshot(ctx);
        self.performance.update();

        self.theme_manager.sync_system_theme(ctx);

        self.render_header(ctx);

        self.render_status_bar(ctx);

        self.sync_video_settings(ctx);

        let settings_was_open = self.studio.show_settings;

        self.render_studio(ctx);

        if self.studio.show_settings && !settings_was_open {
            self.refresh_storage_info();
        }

        self.updates.poll(ctx);
        self.updates.install_allowed = crate::update_security::installed_dir().is_ok()
            && self.studio.streaming == crate::state::studio::SessionStatus::Idle
            && self.studio.recording == crate::state::studio::SessionStatus::Idle;
        if let Some(action) = SettingsScreen::show(
            ctx,
            &mut self.studio,
            &mut self.settings_tab,
            &self.storage_info,
            &mut self.updates,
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

        if std::mem::take(&mut self.updates.install_requested) && self.updates.install_allowed {
            if let Err(error) = self.updates.launch_installer(ctx) {
                self.updates.install_error = Some(error.to_string());
            }
        }
        if let Some(result) = self.updates.take_prepared() {
            match result {
                Ok(prepared)
                    if self.updates.install_allowed
                        && self.studio.streaming == crate::state::studio::SessionStatus::Idle
                        && self.studio.recording == crate::state::studio::SessionStatus::Idle =>
                {
                    self.update_window_settings(ctx);
                    let snapshot = self.create_settings_snapshot();
                    match self
                        .autosave
                        .force_save(&snapshot)
                        .map_err(anyhow::Error::from)
                        .and_then(|_| prepared.commit())
                    {
                        Ok(()) => {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            return;
                        }
                        Err(error) => self.updates.install_error = Some(error.to_string()),
                    }
                }
                Ok(_) => {
                    self.updates.install_error =
                        Some("Installation cancelled: streaming or recording active".into())
                }
                Err(error) => self.updates.install_error = Some(error),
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
        self.shutdown_gpu_canvas();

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
