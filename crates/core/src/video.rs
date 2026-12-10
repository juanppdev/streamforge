use serde::{Deserialize, Serialize};

use crate::constants::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Resolution {
    pub width: u32,
    pub height: u32,
}

impl Resolution {
    pub const HD: Self = Self::new(1280, 720);

    pub const FULL_HD: Self = Self::new(1920, 1080);

    pub const QHD: Self = Self::new(2560, 1440);

    pub const UHD: Self = Self::new(3840, 2160);

    pub const VERTICAL_HD: Self = Self::new(720, 1280);

    pub const VERTICAL_FULL_HD: Self = Self::new(1080, 1920);

    pub const fn new(width: u32, height: u32) -> Self {
        Self { width, height }
    }

    pub fn is_vertical(&self) -> bool {
        self.height > self.width
    }

    pub fn pixel_count(&self) -> u64 {
        u64::from(self.width) * u64::from(self.height)
    }

    pub fn is_valid(&self) -> bool {
        self.width > 0 && self.height > 0 && self.width % 2 == 0 && self.height % 2 == 0
    }
}

impl Default for Resolution {
    fn default() -> Self {
        Self::FULL_HD
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CanvasOrientation {
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VideoEncoder {
    Auto,
    NvidiaNvenc,
    AmdAmf,
    IntelQuickSync,
    AppleVideoToolbox,
    SoftwareX264,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoSettings {
    pub resolution: Resolution,
    pub fps: u32,
    pub bitrate: u32,
    pub keyframe_interval: u32,
    pub encoder: VideoEncoder,
    pub orientation: CanvasOrientation,
}

impl VideoSettings {
    pub fn horizontal() -> Self {
        Self {
            resolution: Resolution::new(DEFAULT_WIDTH, DEFAULT_HEIGHT),
            fps: DEFAULT_FPS,
            bitrate: DEFAULT_VIDEO_BITRATE,
            keyframe_interval: DEFAULT_KEYFRAME_INTERVAL,
            encoder: VideoEncoder::Auto,
            orientation: CanvasOrientation::Horizontal,
        }
    }

    pub fn vertical() -> Self {
        Self {
            resolution: Resolution::new(DEFAULT_VERTICAL_WIDTH, DEFAULT_VERTICAL_HEIGHT),
            orientation: CanvasOrientation::Vertical,
            ..Self::horizontal()
        }
    }

    pub fn is_valid(&self) -> bool {
        self.resolution.is_valid()
            && self.fps > 0
            && self.fps <= 120
            && self.bitrate > 0
            && self.keyframe_interval > 0
            && match self.orientation {
                CanvasOrientation::Horizontal => self.resolution.width >= self.resolution.height,
                CanvasOrientation::Vertical => self.resolution.is_vertical(),
            }
    }
}

impl Default for VideoSettings {
    fn default() -> Self {
        Self::horizontal()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn horizontal_settings_are_valid() {
        let settings = VideoSettings::horizontal();

        assert!(settings.is_valid());
        assert_eq!(settings.resolution, Resolution::FULL_HD);
        assert_eq!(settings.fps, 60);
    }

    #[test]
    fn vertical_settings_are_valid() {
        let settings = VideoSettings::vertical();

        assert!(settings.is_valid());
        assert!(settings.resolution.is_vertical());
    }

    #[test]
    fn invalid_resolution_is_rejected() {
        let resolution = Resolution::new(0, 1080);

        assert!(!resolution.is_valid());
    }

    #[test]
    fn invalid_fps_is_rejected() {
        let settings = VideoSettings {
            fps: 0,
            ..VideoSettings::default()
        };

        assert!(!settings.is_valid());
    }
}
