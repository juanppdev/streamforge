mod app;
mod components;
mod layout;
mod panels;
mod performance;
mod persistence;
mod screens;
mod state;
mod theme;
mod window;

use streamforge_settings::{AppPaths, LoadSource, SettingsStore};

use crate::persistence::SettingsSnapshot;

use anyhow::Result;

use tracing_subscriber::EnvFilter;

use crate::app::StreamForgeApp;

fn main() -> Result<()> {
    initialize_logging();

    tracing::info!("Starting StreamForge Studio");

    tracing::info!(
        os = std::env::consts::OS,
        arch = std::env::consts::ARCH,
        "System information"
    );

    let paths = AppPaths::discover()?;

    paths.ensure_directories()?;

    tracing::info!(
        path = %paths.config_dir.display(),
        "Configuration directory"
    );

    let store = SettingsStore::new(paths.settings_file.clone(), paths.backup_file.clone());

    let loaded = store.load::<SettingsSnapshot>()?;

    let source = loaded.source;

    let mut snapshot = loaded.data;

    snapshot.normalize();

    if source != LoadSource::Primary {
        store.save(&snapshot)?;

        tracing::info!("Initial configuration saved");
    }

    match source {
        LoadSource::Primary => {
            tracing::info!("Configuration loaded");
        }

        LoadSource::Backup => {
            tracing::warn!("Configuration recovered from backup");
        }

        LoadSource::Default => {
            tracing::info!("Using default configuration");
        }
    }

    let options = window::create_window_options(&snapshot.window);

    eframe::run_native(
        "StreamForge Studio",
        options,
        Box::new(move |cc| {
            Ok(Box::new(StreamForgeApp::new(
                cc,
                snapshot,
                store,
                LoadSource::Primary,
            )?))
        }),
    )
    .map_err(|error| anyhow::anyhow!("Failed to start StreamForge: {error}"))?;

    Ok(())
}

fn initialize_logging() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("info,wgpu_core=warn,wgpu_hal=warn,naga=warn")),
        )
        .with_target(false)
        .init();
}
