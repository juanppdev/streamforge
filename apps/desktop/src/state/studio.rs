use streamforge_core::StreamingPlatform;

use super::{
    audio::AudioChannel,
    chat::ChatState,
    destination::{Destination, OutputOrientation},
    scene::Scene,
    source::{Source, SourceKind},
};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct VideoSettings {
    pub horizontal_width: u32,
    pub horizontal_height: u32,

    pub vertical_width: u32,
    pub vertical_height: u32,

    pub fps: u32,
    pub bitrate_kbps: u32,
}

impl Default for VideoSettings {
    fn default() -> Self {
        Self {
            horizontal_width: 1920,
            horizontal_height: 1080,

            vertical_width: 1080,
            vertical_height: 1920,

            fps: 60,
            bitrate_kbps: 6000,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SessionStatus {
    #[default]
    Idle,

    Requested,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct StudioState {
    pub scenes: Vec<Scene>,

    pub selected_scene: Option<u64>,
    pub selected_source: Option<u64>,

    pub audio_channels: Vec<AudioChannel>,

    pub destinations: Vec<Destination>,

    pub chat: ChatState,

    pub video: VideoSettings,

    pub show_chat: bool,

    #[serde(skip)]
    pub show_settings: bool,

    #[serde(skip)]
    pub streaming: SessionStatus,

    #[serde(skip)]
    pub recording: SessionStatus,

    #[serde(skip)]
    pub notification: Option<String>,

    next_id: u64,
}

impl Default for StudioState {
    fn default() -> Self {
        let mut state = Self {
            scenes: Vec::new(),

            selected_scene: None,
            selected_source: None,

            audio_channels: vec![
                AudioChannel::new(1, "Desktop Audio"),
                AudioChannel::new(2, "Microphone"),
            ],

            destinations: vec![
                Destination::new(StreamingPlatform::Twitch, OutputOrientation::Horizontal),
                Destination::new(StreamingPlatform::Kick, OutputOrientation::Horizontal),
                Destination::new(StreamingPlatform::TikTok, OutputOrientation::Vertical),
                Destination::new(StreamingPlatform::YouTube, OutputOrientation::Horizontal),
                Destination::new(StreamingPlatform::Instagram, OutputOrientation::Vertical),
                Destination::new(StreamingPlatform::CustomRtmp, OutputOrientation::Horizontal),
            ],

            chat: ChatState::default(),
            video: VideoSettings::default(),

            show_chat: true,
            show_settings: false,

            streaming: SessionStatus::Idle,
            recording: SessionStatus::Idle,

            notification: None,

            next_id: 3,
        };

        state.add_scene("Gaming");

        state.add_source(SourceKind::GameCapture);
        state.add_source(SourceKind::Webcam);

        state.add_scene("Just Chatting");
        state.add_scene("Starting Soon");
        state.add_scene("BRB");

        if let Some(scene) = state.scenes.first() {
            state.selected_scene = Some(scene.id);
        }

        state.selected_source = None;

        state
    }
}

impl StudioState {
    pub fn validate_structure(&mut self) -> anyhow::Result<()> {
        use std::collections::HashSet;
        let mut ids = HashSet::new();
        anyhow::ensure!(!self.scenes.is_empty(), "At least one scene is required");
        for scene in &self.scenes {
            anyhow::ensure!(
                scene.id != 0 && ids.insert(scene.id),
                "Duplicate or invalid scene ID"
            );
            for source in &scene.sources {
                anyhow::ensure!(
                    source.id != 0 && ids.insert(source.id),
                    "Duplicate or invalid source ID"
                );
                for t in [source.horizontal_transform, source.vertical_transform] {
                    anyhow::ensure!(
                        [t.x, t.y, t.width, t.height, t.rotation, t.opacity]
                            .iter()
                            .all(|v| v.is_finite())
                            && t.width > 0.0
                            && t.height > 0.0
                            && (0.0..=1.0).contains(&t.opacity),
                        "Invalid source transform"
                    );
                }
            }
        }
        for channel in &self.audio_channels {
            anyhow::ensure!(
                channel.id != 0 && ids.insert(channel.id),
                "Duplicate or invalid audio ID"
            );
            anyhow::ensure!(
                channel.volume.is_finite() && channel.volume >= 0.0,
                "Invalid audio volume"
            );
        }
        if !self
            .scenes
            .iter()
            .any(|s| Some(s.id) == self.selected_scene)
        {
            self.selected_scene = self.scenes.first().map(|s| s.id);
            self.selected_source = None;
        }
        if !self
            .scenes
            .iter()
            .filter(|s| Some(s.id) == self.selected_scene)
            .flat_map(|s| &s.sources)
            .any(|s| Some(s.id) == self.selected_source)
        {
            self.selected_source = None;
        }
        let max_id = ids.into_iter().max().unwrap_or(0);
        anyhow::ensure!(max_id < u64::MAX - 1_000_000, "ID range exhausted");
        self.next_id = max_id + 1;
        Ok(())
    }

    fn allocate_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub fn add_scene(&mut self, name: impl Into<String>) -> u64 {
        let id = self.allocate_id();

        self.scenes.push(Scene::new(id, name));

        self.selected_scene = Some(id);
        self.selected_source = None;

        id
    }

    pub fn select_scene(&mut self, id: u64) {
        if self.scenes.iter().any(|scene| scene.id == id) {
            self.selected_scene = Some(id);
            self.selected_source = None;
        }
    }

    pub fn active_scene(&self) -> Option<&Scene> {
        let id = self.selected_scene?;

        self.scenes.iter().find(|scene| scene.id == id)
    }

    pub fn active_scene_mut(&mut self) -> Option<&mut Scene> {
        let id = self.selected_scene?;

        self.scenes.iter_mut().find(|scene| scene.id == id)
    }

    pub fn remove_scene(&mut self, id: u64) {
        if self.scenes.len() <= 1 {
            self.notification = Some("At least one scene is required.".into());

            return;
        }

        self.scenes.retain(|scene| scene.id != id);

        if self.selected_scene == Some(id) {
            self.selected_scene = self.scenes.first().map(|scene| scene.id);

            self.selected_source = None;
        }
    }

    pub fn add_source(&mut self, kind: SourceKind) {
        if self.selected_scene.is_none() {
            return;
        }

        let id = self.allocate_id();

        if let Some(scene) = self.active_scene_mut() {
            scene.sources.insert(0, Source::new(id, kind.label(), kind));

            self.selected_source = Some(id);
        }
    }

    pub fn remove_source(&mut self, id: u64) {
        if let Some(scene) = self.active_scene_mut() {
            scene.sources.retain(|source| source.id != id);
        }

        if self.selected_source == Some(id) {
            self.selected_source = None;
        }
    }

    pub fn move_source(&mut self, id: u64, direction: isize) {
        let Some(scene) = self.active_scene_mut() else {
            return;
        };

        let Some(index) = scene.sources.iter().position(|source| source.id == id) else {
            return;
        };

        let new_index = index as isize + direction;

        if new_index >= 0 && new_index < scene.sources.len() as isize {
            scene.sources.swap(index, new_index as usize);
        }
    }

    pub fn enabled_destinations(&self) -> usize {
        self.destinations
            .iter()
            .filter(|destination| destination.enabled)
            .count()
    }

    pub fn toggle_streaming(&mut self) {
        if self.streaming == SessionStatus::Requested {
            self.streaming = SessionStatus::Idle;

            self.notification = Some("Stream request cancelled.".into());

            return;
        }

        if self.enabled_destinations() == 0 {
            self.notification = Some("Enable at least one destination.".into());

            return;
        }

        self.streaming = SessionStatus::Requested;

        self.notification = Some("Demo only: streaming engine is not implemented.".into());
    }

    pub fn toggle_recording(&mut self) {
        if self.recording == SessionStatus::Requested {
            self.recording = SessionStatus::Idle;

            self.notification = Some("Recording request cancelled.".into());
        } else {
            self.recording = SessionStatus::Requested;

            self.notification = Some("Demo only: recording engine is not implemented.".into());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn studio_has_default_scenes() {
        let state = StudioState::default();

        assert_eq!(state.scenes.len(), 4);
        assert!(state.active_scene().is_some());
    }

    #[test]
    fn adding_scene_selects_it() {
        let mut state = StudioState::default();

        let id = state.add_scene("Test Scene");

        assert_eq!(state.selected_scene, Some(id));
    }

    #[test]
    fn adding_source_updates_active_scene() {
        let mut state = StudioState::default();

        state.add_scene("Test");

        state.add_source(SourceKind::Webcam);

        let scene = state.active_scene().unwrap();

        assert_eq!(scene.sources.len(), 1);
        assert_eq!(scene.sources[0].kind, SourceKind::Webcam,);
    }

    #[test]
    fn removing_source_clears_selection() {
        let mut state = StudioState::default();

        state.add_scene("Test");
        state.add_source(SourceKind::Image);

        let id = state.selected_source.unwrap();

        state.remove_source(id);

        assert!(state.selected_source.is_none());

        assert!(state.active_scene().unwrap().sources.is_empty());
    }

    #[test]
    fn last_scene_cannot_be_removed() {
        let mut state = StudioState::default();

        while state.scenes.len() > 1 {
            let id = state.scenes[0].id;

            state.remove_scene(id);
        }

        let id = state.scenes[0].id;

        state.remove_scene(id);

        assert_eq!(state.scenes.len(), 1);
    }

    #[test]
    fn moving_source_changes_order() {
        let mut state = StudioState::default();

        state.add_scene("Test");

        state.add_source(SourceKind::Webcam);
        state.add_source(SourceKind::Image);

        let id = state.selected_source.unwrap();

        state.move_source(id, 1);

        let scene = state.active_scene().unwrap();

        assert_eq!(scene.sources[1].id, id);
    }

    #[test]
    fn switching_scene_clears_source_selection() {
        let mut state = StudioState::default();

        state.add_source(SourceKind::Image);

        let id = state.scenes[1].id;

        state.select_scene(id);

        assert_eq!(state.selected_scene, Some(id));
        assert!(state.selected_source.is_none());
    }

    #[test]
    fn streaming_requires_destination() {
        let mut state = StudioState::default();

        state.toggle_streaming();

        assert_eq!(state.streaming, SessionStatus::Idle,);
    }

    #[test]
    fn streaming_request_with_destination() {
        let mut state = StudioState::default();

        state.destinations[0].enabled = true;

        state.toggle_streaming();

        assert_eq!(state.streaming, SessionStatus::Requested,);
    }

    #[test]
    fn recording_request_can_be_cancelled() {
        let mut state = StudioState::default();

        state.toggle_recording();

        assert_eq!(state.recording, SessionStatus::Requested,);

        state.toggle_recording();

        assert_eq!(state.recording, SessionStatus::Idle,);
    }
}

#[cfg(test)]
mod stabilization_tests {
    use super::*;
    #[test]
    fn duplicate_scene_is_rejected() {
        let mut state = StudioState::default();
        state.scenes.push(state.scenes[0].clone());
        assert!(state.validate_structure().is_err());
    }
    #[test]
    fn stale_selection_and_next_id_are_repaired() {
        let mut state = StudioState::default();
        state.selected_scene = Some(u64::MAX);
        state.next_id = 1;
        state.validate_structure().unwrap();
        assert_eq!(state.selected_scene, Some(state.scenes[0].id));
        let id = state.add_scene("Test");
        assert!(id > 2);
        state.validate_structure().unwrap();
    }
}
