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

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Source {
    pub id: u64,
    pub name: String,
    pub kind: SourceKind,

    pub visible: bool,
    pub locked: bool,

    pub horizontal_enabled: bool,
    pub vertical_enabled: bool,

    #[serde(default)]
    pub visual: VisualSettings,
    #[serde(default)]
    pub horizontal_crop: Option<[f32; 4]>,
    #[serde(default)]
    pub vertical_crop: Option<[f32; 4]>,
    pub horizontal_transform: SourceTransform,
    pub vertical_transform: SourceTransform,
}

impl Source {
    pub fn crop(&self, vertical: bool) -> [f32; 4] {
        let c = (if vertical {
            self.vertical_crop
        } else {
            self.horizontal_crop
        })
        .unwrap_or(self.visual.crop);
        if c.iter().all(|v| v.is_finite())
            && c[0] >= 0.
            && c[1] >= 0.
            && c[2] > 0.
            && c[3] > 0.
            && c[0] + c[2] <= 1.00001
            && c[1] + c[3] <= 1.00001
        {
            c
        } else {
            [0., 0., 1., 1.]
        }
    }
    pub fn set_crop(&mut self, vertical: bool, crop: [f32; 4]) {
        if vertical {
            self.vertical_crop = Some(crop);
        } else {
            self.horizontal_crop = Some(crop);
        }
    }

    pub fn new(id: u64, name: impl Into<String>, kind: SourceKind) -> Self {
        Self {
            id,
            name: name.into(),
            kind,

            visible: true,
            locked: false,

            horizontal_enabled: true,
            vertical_enabled: true,

            visual: VisualSettings::default(),
            horizontal_crop: None,
            vertical_crop: None,
            horizontal_transform: SourceTransform::default(),
            vertical_transform: SourceTransform::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VisualSettings {
    pub color: [f32; 4],
    pub image_path: String,
    pub fit: u8,
    pub crop: [f32; 4],
    pub circle: bool,
    pub radius: f32,
    pub border: f32,
    pub border_color: [f32; 4],
}
impl Default for VisualSettings {
    fn default() -> Self {
        Self {
            color: [0.25, 0.45, 0.85, 1.],
            image_path: String::new(),
            fit: 0,
            crop: [0., 0., 1., 1.],
            circle: false,
            radius: 0.,
            border: 0.,
            border_color: [1.; 4],
        }
    }
}
