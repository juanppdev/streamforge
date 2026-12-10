use std::collections::VecDeque;

use serde::{Deserialize, Serialize};
use streamforge_core::StreamingPlatform;

const MAX_CHAT_MESSAGES: usize = 500;

#[derive(Debug, Clone)]
pub struct ChatMessage {
    pub platform: StreamingPlatform,
    pub username: String,
    pub message: String,
    pub timestamp: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ChatState {
    #[serde(skip)]
    pub messages: VecDeque<ChatMessage>,

    pub show_twitch: bool,
    pub show_kick: bool,
    pub show_tiktok: bool,
    pub show_other: bool,

    pub overlay_horizontal: bool,
    pub overlay_vertical: bool,
    pub overlay_recording: bool,

    pub auto_scroll: bool,

    #[serde(skip, default = "default_max_messages")]
    max_messages: usize,
}

fn default_max_messages() -> usize {
    MAX_CHAT_MESSAGES
}

impl Default for ChatState {
    fn default() -> Self {
        Self {
            messages: VecDeque::with_capacity(MAX_CHAT_MESSAGES),

            show_twitch: true,
            show_kick: true,
            show_tiktok: true,
            show_other: true,

            overlay_horizontal: false,
            overlay_vertical: false,
            overlay_recording: false,

            auto_scroll: true,

            max_messages: MAX_CHAT_MESSAGES,
        }
    }
}

impl ChatState {
    pub fn push(&mut self, message: ChatMessage) {
        while self.messages.len() >= self.max_messages {
            self.messages.pop_front();
        }

        self.messages.push_back(message);
    }

    pub fn is_visible(&self, platform: StreamingPlatform) -> bool {
        match platform {
            StreamingPlatform::Twitch => self.show_twitch,

            StreamingPlatform::Kick => self.show_kick,

            StreamingPlatform::TikTok => self.show_tiktok,

            _ => self.show_other,
        }
    }

    pub fn clear(&mut self) {
        self.messages.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_message(index: usize) -> ChatMessage {
        ChatMessage {
            platform: StreamingPlatform::Twitch,
            username: "TestUser".into(),
            message: format!("Message {index}"),
            timestamp: "12:00".into(),
        }
    }

    #[test]
    fn chat_respects_message_limit() {
        let mut chat = ChatState::default();

        for index in 0..1000 {
            chat.push(create_message(index));
        }

        assert_eq!(chat.messages.len(), 500);

        assert_eq!(chat.messages.front().unwrap().message, "Message 500",);
    }

    #[test]
    fn chat_filters_platforms() {
        let mut chat = ChatState::default();

        chat.show_twitch = false;

        assert!(!chat.is_visible(StreamingPlatform::Twitch));

        assert!(chat.is_visible(StreamingPlatform::Kick));
    }

    #[test]
    fn chat_preferences_are_persisted() {
        let mut chat = ChatState::default();

        chat.show_twitch = false;
        chat.overlay_vertical = true;

        let json = serde_json::to_string(&chat).unwrap();

        let restored: ChatState = serde_json::from_str(&json).unwrap();

        assert!(!restored.show_twitch);
        assert!(restored.overlay_vertical);
        assert_eq!(restored.max_messages, 500);
    }

    #[test]
    fn chat_messages_are_not_persisted() {
        let mut chat = ChatState::default();

        chat.push(create_message(1));

        let json = serde_json::to_string(&chat).unwrap();

        let restored: ChatState = serde_json::from_str(&json).unwrap();

        assert!(restored.messages.is_empty());
    }

    #[test]
    fn restored_chat_accepts_new_messages() {
        let mut chat: ChatState = serde_json::from_str("{}").unwrap();

        chat.push(create_message(1));

        assert_eq!(chat.messages.len(), 1);
        assert_eq!(chat.max_messages, 500);
    }
}
