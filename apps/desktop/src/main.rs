#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

mod app;
mod components;
mod composition;
mod gpu_preview;
mod layout;
mod panels;
mod performance;
mod persistence;
mod scene_editor;
mod screens;
mod state;
mod theme;
#[cfg(windows)]
mod update_guard;
mod update_security;
#[cfg(windows)]
mod update_transaction;
mod window;

use streamforge_settings::{AppPaths, LoadSource, SettingsStore};

use crate::persistence::SettingsSnapshot;

use anyhow::Result;

use tracing_subscriber::EnvFilter;

use crate::app::StreamForgeApp;

fn main() -> Result<()> {
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--version-probe")) {
        let path = std::env::args_os()
            .nth(2)
            .ok_or_else(|| anyhow::anyhow!("Missing probe path"))?;
        std::fs::write(path, env!("CARGO_PKG_VERSION"))?;
        return Ok(());
    }
    initialize_logging();

    tracing::info!("Starting StreamForge Studio");

    tracing::info!(
        os = std::env::consts::OS,
        arch = std::env::consts::ARCH,
        "System information"
    );

    let paths = AppPaths::discover()?;

    paths.ensure_directories()?;
    #[cfg(windows)]
    let restart_root = if std::env::args_os().nth(1).as_deref()
        == Some(std::ffi::OsStr::new("--update-restart"))
    {
        let requested = std::path::PathBuf::from(
            std::env::args_os()
                .nth(2)
                .ok_or_else(|| anyhow::anyhow!("Missing restart directory"))?,
        )
        .canonicalize()?;
        let root = update_transaction::recovery_root(
            &paths.cache_dir,
            &update_guard::marker(&paths.cache_dir),
        )?;
        anyhow::ensure!(requested == root, "Restart directory mismatch");
        let journal = update_transaction::Journal::load(&root)?;
        anyhow::ensure!(
            journal.phase == update_transaction::Phase::RestartPending
                && journal.restart_version.as_deref() == Some(env!("CARGO_PKG_VERSION")),
            "Restart not authorized"
        );
        // A live updater must still hold the gate. Normal launches cannot bypass it.
        anyhow::ensure!(
            update_guard::lock(&paths.cache_dir, "update.lock").is_err(),
            "No active update gate"
        );
        Some(root)
    } else {
        None
    };
    #[cfg(windows)]
    let _application_lock = match if restart_root.is_some() {
        update_guard::lock(&paths.cache_dir, "application.lock")
    } else {
        update_guard::startup(&paths.cache_dir)
    } {
        Ok(lock) => lock,
        Err(error) => {
            rfd::MessageDialog::new().set_title("StreamForge").set_description(format!("Cannot start StreamForge: {error:#}\nClose other instances or check updater.log if recovery is required.")).show();
            return Ok(());
        }
    };

    tracing::info!(
        path = %paths.config_dir.display(),
        "Configuration directory"
    );

    let store = SettingsStore::new(paths.settings_file.clone(), paths.backup_file.clone());

    let loaded = store.load::<SettingsSnapshot>()?;

    let source = loaded.source;

    let mut snapshot = loaded.data;

    snapshot.normalize();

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
            let app = StreamForgeApp::new(cc, snapshot, store, source)?;
            #[cfg(windows)]
            if let Some(root) = restart_root {
                use std::io::Write;
                let mut ack = tempfile::NamedTempFile::new_in(&root)?;
                write!(ack, "{}:{}", std::process::id(), env!("CARGO_PKG_VERSION"))?;
                ack.as_file().sync_all()?;
                ack.persist_noclobber(root.join("startup-ack"))?;
            }
            Ok(Box::new(app))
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
