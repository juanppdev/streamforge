use std::collections::VecDeque;

use streamforge_core::StreamingPlatform;

#[derive(Debug, Clone)]
pub struct ChatMessage {
    pub platform: StreamingPlatform,
    pub username: String,
    pub message: String,
    pub timestamp: String,
}

pub struct ChatState {
    pub messages: VecDeque<ChatMessage>,

    pub show_twitch: bool,
    pub show_kick: bool,
    pub show_tiktok: bool,
    pub show_other: bool,

    pub overlay_horizontal: bool,
    pub overlay_vertical: bool,
    pub overlay_recording: bool,

    pub auto_scroll: bool,

    max_messages: usize,
}

impl Default for ChatState {
    fn default() -> Self {
        Self {
            messages: VecDeque::with_capacity(500),

            show_twitch: true,
            show_kick: true,
            show_tiktok: true,
            show_other: true,

            overlay_horizontal: false,
            overlay_vertical: false,
            overlay_recording: false,

            auto_scroll: true,

            max_messages: 500,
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

    pub fn is_visible(&self, message: &ChatMessage) -> bool {
        match message.platform {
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

    #[test]
    fn chat_history_is_bounded() {
        let mut chat = ChatState::default();

        for index in 0..1000 {
            chat.push(ChatMessage {
                platform: StreamingPlatform::Twitch,
                username: "TestUser".into(),
                message: format!("Message {index}"),
                timestamp: "12:00".into(),
            });
        }

        assert_eq!(chat.messages.len(), 500);

        assert_eq!(chat.messages.front().unwrap().message, "Message 500",);
    }

    #[test]
    fn platform_filter_hides_messages() {
        let mut chat = ChatState::default();

        chat.show_twitch = false;

        let message = ChatMessage {
            platform: StreamingPlatform::Twitch,
            username: "TestUser".into(),
            message: "Hello".into(),
            timestamp: "12:00".into(),
        };

        assert!(!chat.is_visible(&message));
    }
}
