use serde::{Deserialize, Serialize};

use crate::{
    layout::LayoutState,
    state::{SessionStatus, StudioState},
    theme::ThemeSettings,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowSettings {
    pub width: f32,
    pub height: f32,

    pub position: Option<[f32; 2]>,

    pub maximized: bool,
}

impl Default for WindowSettings {
    fn default() -> Self {
        Self {
            width: 1440.0,
            height: 900.0,
            position: None,
            maximized: false,
        }
    }
}

impl WindowSettings {
    pub fn normalize(&mut self) {
        if !self.width.is_finite() {
            self.width = 1440.0;
        }

        if !self.height.is_finite() {
            self.height = 900.0;
        }

        self.width = self.width.clamp(1000.0, 16384.0);

        self.height = self.height.clamp(650.0, 16384.0);

        if let Some(position) = self.position {
            if !position[0].is_finite() || !position[1].is_finite() {
                self.position = None;
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SettingsSnapshot {
    pub theme: ThemeSettings,

    pub layout: LayoutState,

    pub studio: StudioState,

    pub window: WindowSettings,

    pub low_power_mode: bool,

    pub vertical_enabled: bool,
}

impl Default for SettingsSnapshot {
    fn default() -> Self {
        Self {
            theme: ThemeSettings::default(),

            layout: LayoutState::default(),

            studio: StudioState::default(),

            window: WindowSettings::default(),

            low_power_mode: false,

            vertical_enabled: true,
        }
    }
}

impl SettingsSnapshot {
    pub fn normalize(&mut self) {
        self.layout.normalize();

        self.window.normalize();

        self.studio.streaming = SessionStatus::Idle;

        self.studio.recording = SessionStatus::Idle;

        self.studio.show_settings = false;

        self.studio.notification = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalization_resets_session_status() {
        let mut snapshot = SettingsSnapshot::default();

        snapshot.studio.streaming = SessionStatus::Requested;

        snapshot.studio.recording = SessionStatus::Requested;

        snapshot.studio.show_settings = true;

        snapshot.normalize();

        assert_eq!(snapshot.studio.streaming, SessionStatus::Idle,);

        assert_eq!(snapshot.studio.recording, SessionStatus::Idle,);

        assert!(!snapshot.studio.show_settings);
    }

    #[test]
    fn session_status_is_not_persisted() {
        let mut snapshot = SettingsSnapshot::default();

        snapshot.studio.streaming = SessionStatus::Requested;

        snapshot.studio.recording = SessionStatus::Requested;

        let json = serde_json::to_string(&snapshot).unwrap();

        let restored: SettingsSnapshot = serde_json::from_str(&json).unwrap();

        assert_eq!(restored.studio.streaming, SessionStatus::Idle,);

        assert_eq!(restored.studio.recording, SessionStatus::Idle,);
    }

    #[test]
    fn preferences_survive_serialization() {
        let mut snapshot = SettingsSnapshot::default();

        snapshot.low_power_mode = true;

        snapshot.vertical_enabled = false;

        snapshot.window.width = 1600.0;

        snapshot.window.height = 1000.0;

        let json = serde_json::to_string(&snapshot).unwrap();

        let restored: SettingsSnapshot = serde_json::from_str(&json).unwrap();

        assert!(restored.low_power_mode);

        assert!(!restored.vertical_enabled);

        assert_eq!(restored.window.width, 1600.0);

        assert_eq!(restored.window.height, 1000.0);
    }
}
