use egui::{Color32, CornerRadius, Margin, Stroke, Style, Visuals, vec2};

use super::{colors::ThemeColors, spacing::Spacing, typography::Typography};

pub fn create_style(dark_mode: bool, colors: &ThemeColors) -> Style {
    let mut style = Style::default();

    style.visuals = if dark_mode {
        Visuals::dark()
    } else {
        Visuals::light()
    };

    Typography::apply(&mut style);

    apply_spacing(&mut style);

    apply_visuals(&mut style, colors);

    // Keep animations disabled to avoid
    // unnecessary repaint requests.
    style.animation_time = 0.0;

    style
}

fn apply_spacing(style: &mut Style) {
    style.spacing.item_spacing = vec2(Spacing::SM, Spacing::SM);

    style.spacing.window_margin = Margin::same(Spacing::MD as i8);

    style.spacing.button_padding = vec2(Spacing::MD, Spacing::XS);

    style.spacing.interact_size = vec2(40.0, Spacing::BUTTON_HEIGHT);

    style.spacing.indent = Spacing::LG;

    style.spacing.icon_width = Spacing::ICON_SIZE;

    style.spacing.icon_spacing = Spacing::SM;

    style.spacing.slider_width = 140.0;

    style.spacing.combo_width = 140.0;
}

fn apply_visuals(style: &mut Style, colors: &ThemeColors) {
    let visuals = &mut style.visuals;

    visuals.override_text_color = Some(colors.text);

    visuals.panel_fill = colors.background;

    visuals.window_fill = colors.surface;

    visuals.window_stroke = Stroke::new(1.0, colors.border);

    visuals.window_corner_radius = CornerRadius::same(Spacing::RADIUS_LARGE);

    visuals.menu_corner_radius = CornerRadius::same(Spacing::RADIUS_MEDIUM);

    visuals.extreme_bg_color = colors.canvas;

    visuals.faint_bg_color = colors.elevated;

    visuals.code_bg_color = colors.elevated;

    visuals.hyperlink_color = colors.primary;

    visuals.warn_fg_color = colors.warning;

    visuals.error_fg_color = colors.danger;

    visuals.selection.bg_fill = colors.selection;

    visuals.selection.stroke = Stroke::new(1.0, colors.primary);

    let radius = CornerRadius::same(Spacing::RADIUS_MEDIUM);

    let widgets = &mut visuals.widgets;

    // Static elements
    widgets.noninteractive.bg_fill = colors.surface;
    widgets.noninteractive.weak_bg_fill = colors.surface;
    widgets.noninteractive.bg_stroke = Stroke::new(1.0, colors.border);
    widgets.noninteractive.fg_stroke = Stroke::new(1.0, colors.text_secondary);
    widgets.noninteractive.corner_radius = radius;

    // Normal interactive elements
    widgets.inactive.bg_fill = colors.elevated;
    widgets.inactive.weak_bg_fill = colors.elevated;
    widgets.inactive.bg_stroke = Stroke::new(1.0, colors.border);
    widgets.inactive.fg_stroke = Stroke::new(1.0, colors.text);
    widgets.inactive.corner_radius = radius;

    // Hovered elements
    widgets.hovered.bg_fill = colors.hover;
    widgets.hovered.weak_bg_fill = colors.hover;
    widgets.hovered.bg_stroke = Stroke::new(1.0, colors.primary);
    widgets.hovered.fg_stroke = Stroke::new(1.0, colors.text);
    widgets.hovered.corner_radius = radius;
    widgets.hovered.expansion = 0.0;

    // Pressed elements
    widgets.active.bg_fill = colors.pressed;
    widgets.active.weak_bg_fill = colors.pressed;
    widgets.active.bg_stroke = Stroke::new(1.0, colors.primary);
    widgets.active.fg_stroke = Stroke::new(1.0, colors.text);
    widgets.active.corner_radius = radius;
    widgets.active.expansion = 0.0;

    // Open menus
    widgets.open.bg_fill = colors.surface;
    widgets.open.weak_bg_fill = colors.surface;
    widgets.open.bg_stroke = Stroke::new(1.0, colors.border);
    widgets.open.fg_stroke = Stroke::new(1.0, colors.text);
    widgets.open.corner_radius = radius;

    visuals.window_shadow.color = Color32::TRANSPARENT;

    visuals.popup_shadow.color = Color32::TRANSPARENT;
}
