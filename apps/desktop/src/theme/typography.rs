use egui::{FontFamily, FontId, Style, TextStyle};

pub struct Typography;

impl Typography {
    pub const DISPLAY: f32 = 28.0;
    pub const HEADING: f32 = 20.0;
    pub const SECTION: f32 = 16.0;
    pub const BODY: f32 = 14.0;
    pub const SMALL: f32 = 12.0;
    pub const MONOSPACE: f32 = 12.0;

    pub fn apply(style: &mut Style) {
        style.text_styles.insert(
            TextStyle::Heading,
            FontId::new(Self::HEADING, FontFamily::Proportional),
        );

        style.text_styles.insert(
            TextStyle::Body,
            FontId::new(Self::BODY, FontFamily::Proportional),
        );

        style.text_styles.insert(
            TextStyle::Button,
            FontId::new(Self::BODY, FontFamily::Proportional),
        );

        style.text_styles.insert(
            TextStyle::Small,
            FontId::new(Self::SMALL, FontFamily::Proportional),
        );

        style.text_styles.insert(
            TextStyle::Monospace,
            FontId::new(Self::MONOSPACE, FontFamily::Monospace),
        );
    }
}
