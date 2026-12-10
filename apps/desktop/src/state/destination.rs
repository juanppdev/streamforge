use streamforge_core::StreamingPlatform;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputOrientation {
    Horizontal,
    Vertical,
}

impl OutputOrientation {
    pub fn label(self) -> &'static str {
        match self {
            Self::Horizontal => "Horizontal",
            Self::Vertical => "Vertical",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Destination {
    pub platform: StreamingPlatform,
    pub enabled: bool,
    pub orientation: OutputOrientation,
    pub bitrate_kbps: u32,
}

impl Destination {
    pub fn new(platform: StreamingPlatform, orientation: OutputOrientation) -> Self {
        Self {
            platform,
            enabled: false,
            orientation,
            bitrate_kbps: 6000,
        }
    }

    pub fn name(&self) -> &'static str {
        match self.platform {
            StreamingPlatform::Twitch => "Twitch",
            StreamingPlatform::Kick => "Kick",
            StreamingPlatform::TikTok => "TikTok",
            StreamingPlatform::YouTube => "YouTube",
            StreamingPlatform::Instagram => "Instagram",
            StreamingPlatform::CustomRtmp => "Custom RTMP",
        }
    }
}
