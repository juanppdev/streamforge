#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceKind {
    DisplayCapture,
    WindowCapture,
    GameCapture,
    Webcam,
    Image,
    Video,
    Text,
    Browser,
    ChatOverlay,
    Alerts,
    Color,
    AudioInput,
}

use serde::{Deserialize, Serialize};

impl SourceKind {
    pub const ALL: [Self; 12] = [
        Self::DisplayCapture,
        Self::WindowCapture,
        Self::GameCapture,
        Self::Webcam,
        Self::Image,
        Self::Video,
        Self::Text,
        Self::Browser,
        Self::ChatOverlay,
        Self::Alerts,
        Self::Color,
        Self::AudioInput,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::DisplayCapture => "Display Capture",
            Self::WindowCapture => "Window Capture",
            Self::GameCapture => "Game Capture",
            Self::Webcam => "Webcam",
            Self::Image => "Image",
            Self::Video => "Video",
            Self::Text => "Text",
            Self::Browser => "Browser Source",
            Self::ChatOverlay => "Chat Overlay",
            Self::Alerts => "Alerts",
            Self::Color => "Color Source",
            Self::AudioInput => "Audio Input",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct SourceTransform {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub rotation: f32,
    pub opacity: f32,
}

impl Default for SourceTransform {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            width: 1.0,
            height: 1.0,
            rotation: 0.0,
            opacity: 1.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Source {
    pub id: u64,
    pub name: String,
    pub kind: SourceKind,

    pub visible: bool,
    pub locked: bool,

    pub horizontal_enabled: bool,
    pub vertical_enabled: bool,

    pub horizontal_transform: SourceTransform,
    pub vertical_transform: SourceTransform,
}

impl Source {
    pub fn new(id: u64, name: impl Into<String>, kind: SourceKind) -> Self {
        Self {
            id,
            name: name.into(),
            kind,

            visible: true,
            locked: false,

            horizontal_enabled: true,
            vertical_enabled: true,

            horizontal_transform: SourceTransform::default(),
            vertical_transform: SourceTransform::default(),
        }
    }
}
