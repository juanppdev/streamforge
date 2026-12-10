pub mod colors;
pub mod icons;
pub mod spacing;
pub mod style;
pub mod typography;

pub use colors::{AccentColor, ThemeColors, ThemeMode};

pub use icons::{Icon, IconPainter};

pub use spacing::Spacing;
pub use typography::Typography;

use serde::{Deserialize, Serialize};

use egui::Context;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ThemeSettings {
    pub mode: ThemeMode,
    pub accent: AccentColor,
}

impl Default for ThemeSettings {
    fn default() -> Self {
        Self {
            mode: ThemeMode::Dark,
            accent: AccentColor::Purple,
        }
    }
}

pub struct ThemeManager {
    settings: ThemeSettings,

    colors: ThemeColors,

    dark_mode: bool,
}

impl ThemeManager {
    pub fn new(ctx: &Context) -> Self {
        let settings = ThemeSettings::default();

        let dark_mode = Self::resolve_dark_mode(ctx, settings.mode);

        let colors = Self::create_colors(dark_mode, settings.accent);

        let manager = Self {
            settings,
            colors,
            dark_mode,
        };

        manager.apply(ctx);

        manager
    }

    pub fn settings(&self) -> ThemeSettings {
        self.settings
    }

    pub fn colors(&self) -> &ThemeColors {
        &self.colors
    }

    pub fn set_settings(&mut self, ctx: &Context, settings: ThemeSettings) {
        if self.settings == settings {
            return;
        }

        self.settings = settings;

        self.rebuild(ctx);
    }

    pub fn sync_system_theme(&mut self, ctx: &Context) {
        if self.settings.mode != ThemeMode::System {
            return;
        }

        let dark_mode = Self::resolve_dark_mode(ctx, self.settings.mode);

        if dark_mode != self.dark_mode {
            self.rebuild(ctx);
        }
    }

    fn rebuild(&mut self, ctx: &Context) {
        self.dark_mode = Self::resolve_dark_mode(ctx, self.settings.mode);

        self.colors = Self::create_colors(self.dark_mode, self.settings.accent);

        self.apply(ctx);
    }

    fn resolve_dark_mode(ctx: &Context, mode: ThemeMode) -> bool {
        match mode {
            ThemeMode::Dark => true,
            ThemeMode::Light => false,
            ThemeMode::System => match ctx.system_theme() {
                Some(egui::Theme::Light) => false,
                Some(egui::Theme::Dark) => true,
                None => true,
            },
        }
    }

    fn create_colors(dark_mode: bool, accent: AccentColor) -> ThemeColors {
        if dark_mode {
            ThemeColors::dark(accent)
        } else {
            ThemeColors::light(accent)
        }
    }

    fn apply(&self, ctx: &Context) {
        let theme = if self.dark_mode {
            egui::Theme::Dark
        } else {
            egui::Theme::Light
        };

        ctx.set_theme(theme);

        ctx.set_style(style::create_style(self.dark_mode, &self.colors));

        ctx.request_repaint();
    }
}
