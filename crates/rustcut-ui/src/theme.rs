use egui::{Color32, CornerRadius, Stroke, Style, Visuals};

/// CapCut Desktop 1:1 Dark Studio Palette
pub const BG_ROOT: Color32 = Color32::from_rgb(0x14, 0x14, 0x16); // #141416
pub const BG_PANEL: Color32 = Color32::from_rgb(0x1E, 0x1E, 0x22); // #1E1E22
pub const BG_CARD: Color32 = Color32::from_rgb(0x26, 0x26, 0x2C); // #26262C
pub const BG_CARD_HOVER: Color32 = Color32::from_rgb(0x30, 0x30, 0x38);
pub const BG_CANVAS: Color32 = Color32::from_rgb(0x0D, 0x0D, 0x0F);
pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(0x32, 0x32, 0x3B);
pub const ACCENT_CYAN: Color32 = Color32::from_rgb(0x00, 0xC4, 0xCC); // #00C4CC
pub const ACCENT_CYAN_HOVER: Color32 = Color32::from_rgb(0x1A, 0xD8, 0xE0);
pub const ACCENT_CYAN_DIM: Color32 = Color32::from_rgb(0x00, 0x62, 0x68);
pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(0xF0, 0xF0, 0xF5);
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(0x98, 0x98, 0xA6);
pub const KEYFRAME_GOLD: Color32 = Color32::from_rgb(0xF5, 0xB7, 0x31);
pub const DANGER_RED: Color32 = Color32::from_rgb(0xE0, 0x4F, 0x5F);

pub fn apply_capcut_theme(ctx: &egui::Context) {
    let mut style = Style::default();
    let mut visuals = Visuals::dark();

    visuals.window_fill = BG_PANEL;
    visuals.panel_fill = BG_PANEL;
    visuals.faint_bg_color = BG_ROOT;
    visuals.extreme_bg_color = BG_ROOT;

    visuals.selection.bg_fill = ACCENT_CYAN_DIM;
    visuals.selection.stroke = Stroke::new(1.5, ACCENT_CYAN);
    visuals.hyperlink_color = ACCENT_CYAN;

    visuals.widgets.noninteractive.bg_fill = BG_PANEL;
    visuals.widgets.noninteractive.weak_bg_fill = BG_ROOT;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER_SUBTLE);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(4);

    visuals.widgets.inactive.bg_fill = BG_CARD;
    visuals.widgets.inactive.weak_bg_fill = BG_CARD;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER_SUBTLE);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(5);

    visuals.widgets.hovered.bg_fill = BG_CARD_HOVER;
    visuals.widgets.hovered.weak_bg_fill = BG_CARD_HOVER;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, ACCENT_CYAN);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(5);

    visuals.widgets.active.bg_fill = ACCENT_CYAN_DIM;
    visuals.widgets.active.weak_bg_fill = ACCENT_CYAN_DIM;
    visuals.widgets.active.bg_stroke = Stroke::new(1.5, ACCENT_CYAN_HOVER);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.active.corner_radius = CornerRadius::same(5);

    visuals.window_stroke = Stroke::new(1.0, BORDER_SUBTLE);
    visuals.window_corner_radius = CornerRadius::same(8);

    style.visuals = visuals;
    style.spacing.item_spacing = egui::vec2(6.0, 6.0);
    style.spacing.button_padding = egui::vec2(8.0, 4.0);
    style.spacing.slider_width = 135.0;

    ctx.set_theme(egui::Theme::Dark);
    ctx.set_style_of(egui::Theme::Dark, style);
}
