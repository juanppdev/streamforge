use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StreamingPlatform {
    Twitch,
    Kick,
    TikTok,
    YouTube,
    Instagram,
    CustomRtmp,
}

impl StreamingPlatform {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Twitch => "Twitch",
            Self::Kick => "Kick",
            Self::TikTok => "TikTok LIVE",
            Self::YouTube => "YouTube Live",
            Self::Instagram => "Instagram Live",
            Self::CustomRtmp => "Custom RTMP",
        }
    }

    pub fn prefers_vertical(self) -> bool {
        matches!(self, Self::TikTok | Self::Instagram)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperatingSystem {
    Windows,
    MacOS,
    Linux,
    Unknown,
}

impl OperatingSystem {
    pub fn current() -> Self {
        match std::env::consts::OS {
            "windows" => Self::Windows,
            "macos" => Self::MacOS,
            "linux" => Self::Linux,
            _ => Self::Unknown,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Windows => "Windows",
            Self::MacOS => "macOS",
            Self::Linux => "Linux",
            Self::Unknown => "Unknown",
        }
    }

    pub fn is_supported(self) -> bool {
        matches!(self, Self::Windows | Self::MacOS)
    }
}
