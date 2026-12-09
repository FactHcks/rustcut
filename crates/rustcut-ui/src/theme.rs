use egui::{Color32, CornerRadius, Margin, Stroke, Style, Visuals};

/// Modern CapCut / DaVinci Resolve Deep Layered Studio Palette
pub const BG_BASE: Color32 = Color32::from_rgb(0x11, 0x11, 0x14); // #111114 deepest canvas/root
pub const BG_ROOT: Color32 = BG_BASE;
pub const BG_CINEMA: Color32 = Color32::from_rgb(0x0B, 0x0B, 0x0E); // #0B0B0E cinema preview stage
pub const BG_PANEL: Color32 = Color32::from_rgb(0x18, 0x18, 0x1D); // #18181D side & bottom panels
pub const BG_RAIL: Color32 = Color32::from_rgb(0x13, 0x13, 0x17); // #131317 left vertical icon rail
pub const BG_CARD: Color32 = Color32::from_rgb(0x22, 0x22, 0x28); // #222228 cards & pills
pub const BG_CARD_HOVER: Color32 = Color32::from_rgb(0x2B, 0x2B, 0x34);
pub const BG_INPUT: Color32 = Color32::from_rgb(0x16, 0x16, 0x1B);
pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(0x2A, 0x2A, 0x30); // #2A2A30 subtle 1px border
pub const BORDER_LIGHT: Color32 = Color32::from_rgb(0x38, 0x38, 0x42);

pub const ACCENT_CYAN: Color32 = Color32::from_rgb(0x00, 0xC4, 0xCC); // #00C4CC primary accent
pub const ACCENT_CYAN_HOVER: Color32 = Color32::from_rgb(0x1E, 0xDC, 0xE4);
pub const ACCENT_CYAN_DIM: Color32 = Color32::from_rgb(0x00, 0x56, 0x5C);
pub const ACCENT_CYAN_SOFT: Color32 = Color32::from_rgba_premultiplied(0, 56, 60, 72);
pub const ACCENT_CORAL: Color32 = Color32::from_rgb(0xFF, 0x4D, 0x6D); // #FF4D6D secondary accent

pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(0xF2, 0xF2, 0xF7);
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(0x8E, 0x8E, 0x9E);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(0x5E, 0x5E, 0x6E);
pub const KEYFRAME_GOLD: Color32 = Color32::from_rgb(0xF5, 0xB7, 0x31);
pub const DANGER_RED: Color32 = ACCENT_CORAL;

pub fn apply_capcut_theme(ctx: &egui::Context) {
    let mut style = Style::default();
    let mut visuals = Visuals::dark();

    visuals.window_fill = BG_PANEL;
    visuals.panel_fill = BG_PANEL;
    visuals.faint_bg_color = BG_BASE;
    visuals.extreme_bg_color = BG_INPUT;

    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(0x00, 0xC4, 0xCC, 58);
    visuals.selection.stroke = Stroke::new(1.2, ACCENT_CYAN);
    visuals.hyperlink_color = ACCENT_CYAN;

    visuals.widgets.noninteractive.bg_fill = BG_PANEL;
    visuals.widgets.noninteractive.weak_bg_fill = BG_BASE;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER_SUBTLE);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(6);

    visuals.widgets.inactive.bg_fill = BG_CARD;
    visuals.widgets.inactive.weak_bg_fill = BG_CARD;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER_SUBTLE);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(6);

    visuals.widgets.hovered.bg_fill = BG_CARD_HOVER;
    visuals.widgets.hovered.weak_bg_fill = BG_CARD_HOVER;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, BORDER_LIGHT);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(6);

    visuals.widgets.active.bg_fill = Color32::from_rgb(0x17, 0x38, 0x3D);
    visuals.widgets.active.weak_bg_fill = Color32::from_rgb(0x17, 0x38, 0x3D);
    visuals.widgets.active.bg_stroke = Stroke::new(1.2, ACCENT_CYAN);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.active.corner_radius = CornerRadius::same(6);

    visuals.window_stroke = Stroke::new(1.0, BORDER_LIGHT);
    visuals.window_corner_radius = CornerRadius::same(8);
    visuals.popup_shadow = egui::Shadow {
        offset: [0, 6],
        blur: 18,
        spread: 0,
        color: Color32::from_black_alpha(140),
    };

    style.visuals = visuals;
    style.spacing.item_spacing = egui::vec2(7.0, 6.0);
    style.spacing.button_padding = egui::vec2(10.0, 5.0);
    style.spacing.window_margin = Margin::same(14);
    style.spacing.slider_width = 120.0;
    style.spacing.scroll.bar_width = 6.0;
    style.spacing.scroll.floating = true;

    ctx.set_theme(egui::Theme::Dark);
    ctx.set_style_of(egui::Theme::Dark, style);
}
