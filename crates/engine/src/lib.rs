use streamforge_core::{OperatingSystem, Result, StreamForgeError, VideoSettings};

use tracing::info;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineState {
    Idle,
    Initializing,
    Ready,
    Running,
    Stopping,
    Stopped,
    Error,
}

#[derive(Debug, Clone)]
pub struct EngineConfig {
    pub horizontal: VideoSettings,
    pub vertical: VideoSettings,
    pub vertical_enabled: bool,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            horizontal: VideoSettings::horizontal(),
            vertical: VideoSettings::vertical(),
            vertical_enabled: true,
        }
    }
}

pub struct StreamForgeEngine {
    state: EngineState,
    config: EngineConfig,
    operating_system: OperatingSystem,
}

impl StreamForgeEngine {
    pub fn new(config: EngineConfig) -> Self {
        Self {
            state: EngineState::Idle,
            config,
            operating_system: OperatingSystem::current(),
        }
    }

    pub fn initialize(&mut self) -> Result<()> {
        if self.state != EngineState::Idle && self.state != EngineState::Stopped {
            return Err(StreamForgeError::InvalidConfiguration(
                "Engine is already initialized".into(),
            ));
        }

        self.state = EngineState::Initializing;

        info!("Initializing StreamForge Engine");

        if !self.operating_system.is_supported() {
            self.state = EngineState::Error;

            return Err(StreamForgeError::UnsupportedOperatingSystem(
                self.operating_system.display_name().into(),
            ));
        }

        if !self.config.horizontal.is_valid() {
            self.state = EngineState::Error;

            return Err(StreamForgeError::InvalidConfiguration(
                "Invalid horizontal video settings".into(),
            ));
        }

        if self.config.vertical_enabled && !self.config.vertical.is_valid() {
            self.state = EngineState::Error;

            return Err(StreamForgeError::InvalidConfiguration(
                "Invalid vertical video settings".into(),
            ));
        }

        self.state = EngineState::Ready;

        info!("StreamForge Engine initialized successfully");

        Ok(())
    }

    pub fn start(&mut self) -> Result<()> {
        if self.state != EngineState::Ready {
            return Err(StreamForgeError::InvalidConfiguration(
                "Engine is not ready".into(),
            ));
        }

        self.state = EngineState::Running;

        info!("Engine lifecycle started");

        Ok(())
    }

    pub fn stop(&mut self) {
        if self.state != EngineState::Running {
            return;
        }

        self.state = EngineState::Stopping;

        info!("Stopping StreamForge Engine");

        self.state = EngineState::Stopped;

        info!("StreamForge Engine stopped");
    }

    pub fn update_config(&mut self, config: EngineConfig) -> Result<()> {
        if self.state != EngineState::Ready
            || !config.horizontal.is_valid()
            || !config.vertical.is_valid()
        {
            return Err(StreamForgeError::InvalidConfiguration(
                "Engine cannot apply video configuration".into(),
            ));
        }
        self.config = config;
        Ok(())
    }

    pub fn state(&self) -> EngineState {
        self.state
    }

    pub fn config(&self) -> &EngineConfig {
        &self.config
    }

    pub fn operating_system(&self) -> OperatingSystem {
        self.operating_system
    }
}
