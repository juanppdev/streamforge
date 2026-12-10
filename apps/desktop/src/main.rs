use anyhow::Result;

use streamforge_core::constants::{APP_NAME, APP_VERSION};

use streamforge_engine::{EngineConfig, StreamForgeEngine};

use tracing_subscriber::EnvFilter;

fn main() -> Result<()> {
    initialize_logging();

    print_banner();

    let config = EngineConfig::default();

    let mut engine = StreamForgeEngine::new(config);

    engine.initialize()?;

    println!(
        "Operating System: {}",
        engine.operating_system().display_name()
    );

    println!("Architecture: {}", std::env::consts::ARCH);

    println!("Engine State: {:?}", engine.state());

    print_video_settings(&engine);

    engine.start()?;

    println!("Engine State: {:?}", engine.state());

    engine.stop();

    println!("Engine State: {:?}", engine.state());

    Ok(())
}

fn initialize_logging() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .with_target(false)
        .init();
}

fn print_banner() {
    println!("========================================");
    println!("        {} v{}", APP_NAME, APP_VERSION);
    println!("   Cross-platform Streaming Software");
    println!("========================================");
}

fn print_video_settings(engine: &StreamForgeEngine) {
    let config = engine.config();

    let horizontal = &config.horizontal;
    let vertical = &config.vertical;

    println!();
    println!("Horizontal Canvas");
    println!("----------------------------------------");

    println!(
        "Resolution: {}x{}",
        horizontal.resolution.width, horizontal.resolution.height
    );

    println!("FPS: {}", horizontal.fps);
    println!("Bitrate: {} kbps", horizontal.bitrate);
    println!("Encoder: {:?}", horizontal.encoder);

    println!();
    println!("Vertical Canvas");
    println!("----------------------------------------");

    println!("Enabled: {}", config.vertical_enabled);

    println!(
        "Resolution: {}x{}",
        vertical.resolution.width, vertical.resolution.height
    );

    println!("FPS: {}", vertical.fps);
    println!("Bitrate: {} kbps", vertical.bitrate);
    println!("Encoder: {:?}", vertical.encoder);

    println!();
}
