mod app;
mod components;
mod layout;
mod panels;
mod performance;
mod screens;
mod state;
mod theme;
mod window;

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

    let options = window::create_window_options();

    eframe::run_native(
        "StreamForge Studio",
        options,
        Box::new(|cc| Ok(Box::new(StreamForgeApp::new(cc)?))),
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
