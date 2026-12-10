use serde::{Deserialize, Serialize};

pub const PANEL_COUNT: usize = 5;

pub const DEFAULT_PANEL_WEIGHTS: [f32; PANEL_COUNT] = [0.17, 0.23, 0.20, 0.20, 0.20];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StudioPanelKind {
    Scenes,
    Sources,
    AudioMixer,
    Destinations,
    Controls,
}

impl StudioPanelKind {
    pub const ALL: [Self; PANEL_COUNT] = [
        Self::Scenes,
        Self::Sources,
        Self::AudioMixer,
        Self::Destinations,
        Self::Controls,
    ];

    pub fn index(self) -> usize {
        match self {
            Self::Scenes => 0,
            Self::Sources => 1,
            Self::AudioMixer => 2,
            Self::Destinations => 3,
            Self::Controls => 4,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Scenes => "Scenes",
            Self::Sources => "Sources",
            Self::AudioMixer => "Audio Mixer",
            Self::Destinations => "Destinations",
            Self::Controls => "Controls",
        }
    }

    pub fn min_width(self) -> f32 {
        match self {
            Self::Scenes => 180.0,
            Self::Sources => 240.0,
            Self::AudioMixer => 200.0,
            Self::Destinations => 210.0,
            Self::Controls => 210.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct LayoutState {
    pub version: u32,

    pub preview_ratio: f32,

    pub chat_ratio: f32,

    pub panel_weights: [f32; PANEL_COUNT],

    pub panel_visibility: [bool; PANEL_COUNT],

    pub locked: bool,
}

impl Default for LayoutState {
    fn default() -> Self {
        Self {
            version: 1,

            preview_ratio: 0.56,

            chat_ratio: 0.25,

            panel_weights: DEFAULT_PANEL_WEIGHTS,

            panel_visibility: [true; PANEL_COUNT],

            locked: false,
        }
    }
}

impl LayoutState {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn is_visible(&self, panel: StudioPanelKind) -> bool {
        self.panel_visibility[panel.index()]
    }

    pub fn set_visible(&mut self, panel: StudioPanelKind, visible: bool) {
        self.panel_visibility[panel.index()] = visible;
    }

    pub fn visible_count(&self) -> usize {
        self.panel_visibility
            .iter()
            .filter(|&&visible| visible)
            .count()
    }

    pub fn visible_panels(&self) -> impl Iterator<Item = StudioPanelKind> + '_ {
        StudioPanelKind::ALL
            .into_iter()
            .filter(|&panel| self.is_visible(panel))
    }

    pub fn set_preview_ratio(&mut self, ratio: f32) {
        if ratio.is_finite() {
            self.preview_ratio = ratio.clamp(0.20, 0.85);
        }
    }

    pub fn set_chat_ratio(&mut self, ratio: f32) {
        if ratio.is_finite() {
            self.chat_ratio = ratio.clamp(0.15, 0.60);
        }
    }

    pub fn normalize(&mut self) {
        if !self.preview_ratio.is_finite() {
            self.preview_ratio = 0.56;
        }

        if !self.chat_ratio.is_finite() {
            self.chat_ratio = 0.25;
        }

        self.preview_ratio = self.preview_ratio.clamp(0.20, 0.85);

        self.chat_ratio = self.chat_ratio.clamp(0.15, 0.60);

        let invalid_weights = self
            .panel_weights
            .iter()
            .any(|weight| !weight.is_finite() || *weight <= 0.0);

        if invalid_weights {
            self.panel_weights = DEFAULT_PANEL_WEIGHTS;
        }

        let sum: f32 = self.panel_weights.iter().sum();

        if !sum.is_finite() || sum <= 0.0 {
            self.panel_weights = DEFAULT_PANEL_WEIGHTS;
        } else {
            for weight in &mut self.panel_weights {
                *weight /= sum;
            }
        }
    }

    pub fn resize_pair(
        &mut self,
        left: StudioPanelKind,
        right: StudioPanelKind,
        left_extra: f32,
        right_extra: f32,
    ) {
        if self.locked || left == right {
            return;
        }

        if !left_extra.is_finite() || !right_extra.is_finite() {
            return;
        }

        let left_index = left.index();
        let right_index = right.index();

        let total_weight = self.panel_weights[left_index] + self.panel_weights[right_index];

        let total_extra = left_extra + right_extra;

        if total_extra <= f32::EPSILON {
            return;
        }

        let ratio = (left_extra / total_extra).clamp(0.001, 0.999);

        self.panel_weights[left_index] = total_weight * ratio;

        self.panel_weights[right_index] = total_weight * (1.0 - ratio);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_panels_are_visible_by_default() {
        let layout = LayoutState::default();

        assert_eq!(layout.visible_count(), PANEL_COUNT,);
    }

    #[test]
    fn panel_can_be_hidden() {
        let mut layout = LayoutState::default();

        layout.set_visible(StudioPanelKind::Scenes, false);

        assert!(!layout.is_visible(StudioPanelKind::Scenes,));

        assert_eq!(layout.visible_count(), 4);
    }

    #[test]
    fn panel_can_be_restored() {
        let mut layout = LayoutState::default();

        layout.set_visible(StudioPanelKind::Sources, false);

        layout.set_visible(StudioPanelKind::Sources, true);

        assert!(layout.is_visible(StudioPanelKind::Sources,));
    }

    #[test]
    fn reset_restores_default_layout() {
        let mut layout = LayoutState::default();

        layout.preview_ratio = 0.30;
        layout.chat_ratio = 0.40;
        layout.locked = true;

        layout.set_visible(StudioPanelKind::Controls, false);

        layout.reset();

        assert_eq!(layout.preview_ratio, 0.56);
        assert_eq!(layout.chat_ratio, 0.25);
        assert!(!layout.locked);

        assert_eq!(layout.visible_count(), PANEL_COUNT,);
    }

    #[test]
    fn preview_ratio_is_clamped() {
        let mut layout = LayoutState::default();

        layout.set_preview_ratio(2.0);

        assert_eq!(layout.preview_ratio, 0.85);

        layout.set_preview_ratio(-1.0);

        assert_eq!(layout.preview_ratio, 0.20);
    }

    #[test]
    fn chat_ratio_is_clamped() {
        let mut layout = LayoutState::default();

        layout.set_chat_ratio(2.0);

        assert_eq!(layout.chat_ratio, 0.60);

        layout.set_chat_ratio(-1.0);

        assert_eq!(layout.chat_ratio, 0.15);
    }

    #[test]
    fn invalid_weights_are_repaired() {
        let mut layout = LayoutState::default();

        layout.panel_weights = [-1.0, 0.0, f32::NAN, 0.2, 0.2];

        layout.normalize();

        assert_eq!(layout.panel_weights, DEFAULT_PANEL_WEIGHTS,);
    }

    #[test]
    fn weights_are_normalized() {
        let mut layout = LayoutState::default();

        layout.panel_weights = [2.0, 3.0, 4.0, 5.0, 6.0];

        layout.normalize();

        let sum: f32 = layout.panel_weights.iter().sum();

        assert!((sum - 1.0).abs() < 0.0001);
    }

    #[test]
    fn resizing_preserves_combined_weight() {
        let mut layout = LayoutState::default();

        let left = StudioPanelKind::Scenes;
        let right = StudioPanelKind::Sources;

        let before = layout.panel_weights[left.index()] + layout.panel_weights[right.index()];

        layout.resize_pair(left, right, 100.0, 200.0);

        let after = layout.panel_weights[left.index()] + layout.panel_weights[right.index()];

        assert!((before - after).abs() < 0.0001);
    }

    #[test]
    fn locked_layout_cannot_resize_pair() {
        let mut layout = LayoutState::default();

        layout.locked = true;

        let before = layout.panel_weights;

        layout.resize_pair(
            StudioPanelKind::Scenes,
            StudioPanelKind::Sources,
            100.0,
            200.0,
        );

        assert_eq!(before, layout.panel_weights,);
    }

    #[test]
    fn layout_can_be_serialized() {
        let mut layout = LayoutState::default();

        layout.set_chat_ratio(0.40);

        layout.set_visible(StudioPanelKind::Controls, false);

        let json = serde_json::to_string(&layout).unwrap();

        let restored: LayoutState = serde_json::from_str(&json).unwrap();

        assert_eq!(restored.chat_ratio, 0.40);

        assert!(!restored.is_visible(StudioPanelKind::Controls,));
    }
}
