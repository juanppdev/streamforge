use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioChannel {
    pub id: u64,
    pub name: String,
    pub volume: f32,
    pub muted: bool,

    #[serde(skip, default = "default_peak_db")]
    pub peak_db: f32,
}

fn default_peak_db() -> f32 {
    -60.0
}

impl AudioChannel {
    pub fn new(id: u64, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            volume: 1.0,
            muted: false,
            peak_db: -60.0,
        }
    }

    pub fn effective_volume(&self) -> f32 {
        if self.muted { 0.0 } else { self.volume }
    }
}
