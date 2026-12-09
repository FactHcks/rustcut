use egui::{Color32, Pos2, Rect, Response, RichText, Sense, Shape, Stroke, Ui, Vec2};
use rustcut_core::{AnimatableProperty, EasingCurve, KeyframeMap, TimeUs};

use crate::icons::{draw_icon, IconKind};
use crate::theme::{
    ACCENT_CYAN, ACCENT_CYAN_SOFT, BG_CARD, BG_CARD_HOVER, BG_INPUT, BORDER_LIGHT, BORDER_SUBTLE,
    KEYFRAME_GOLD, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
};

/// Clean vector-icon toolbar button with optional label and sleek cyan active tint.
pub fn studio_tool_button(
    ui: &mut Ui,
    icon: IconKind,
    label: Option<&str>,
    active: bool,
    tooltip: &str,
) -> Response {
    let icon_size = 14.0;
    let pad_x = if label.is_some() { 9.0 } else { 7.0 };
    let text_galley = label.map(|t| {
        ui.painter().layout_no_wrap(
            t.to_string(),
            egui::FontId::proportional(11.5),
            if active { ACCENT_CYAN } else { TEXT_PRIMARY },
        )
    });
    let text_w = text_galley.as_ref().map_or(0.0, |g| g.size().x + 5.0);
    let desired = Vec2::new(pad_x * 2.0 + icon_size + text_w, 26.0);

    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    let bg = if active {
        ACCENT_CYAN_SOFT
    } else if resp.hovered() {
        BG_CARD_HOVER
    } else {
        Color32::TRANSPARENT
    };
    let border = if active {
        Stroke::new(1.0, ACCENT_CYAN)
    } else if resp.hovered() {
        Stroke::new(1.0, BORDER_SUBTLE)
    } else {
        Stroke::NONE
    };
    ui.painter()
        .rect(rect, 6.0, bg, border, egui::StrokeKind::Inside);

    let icon_col = if active {
        ACCENT_CYAN
    } else if resp.hovered() {
        TEXT_PRIMARY
    } else {
        TEXT_SECONDARY
    };
    let icon_rect = Rect::from_min_size(
        Pos2::new(rect.left() + pad_x, rect.center().y - icon_size * 0.5),
        Vec2::splat(icon_size),
    );
    draw_icon(ui.painter(), icon_rect, icon, icon_col);

    if let Some(galley) = text_galley {
        let ty = rect.center().y - galley.size().y * 0.5;
        ui.painter()
            .galley(Pos2::new(icon_rect.right() + 5.0, ty), galley, icon_col);
    }

    resp.on_hover_text(tooltip)
}

/// Compact square icon-only button (used in track headers & top bar).
pub fn icon_only_button(
    ui: &mut Ui,
    icon: IconKind,
    size: f32,
    active: bool,
    active_color: Color32,
    tooltip: &str,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    if resp.hovered() || active {
        let bg = if active {
            Color32::from_rgba_unmultiplied(active_color.r(), active_color.g(), active_color.b(), 32)
        } else {
            BG_CARD_HOVER
        };
        ui.painter().rect_filled(rect, 5.0, bg);
    }
    let col = if active {
        active_color
    } else if resp.hovered() {
        TEXT_PRIMARY
    } else {
        TEXT_SECONDARY
    };
    draw_icon(ui.painter(), rect.shrink(size * 0.2), icon, col);
    resp.on_hover_text(tooltip)
}

/// Collapsible dark studio card (`#222228`, 8px corners, 1px `#2A2A30` border, generous padding).
pub fn studio_card(
    ui: &mut Ui,
    id_salt: &str,
    title: &str,
    default_open: bool,
    add_contents: impl FnOnce(&mut Ui),
) {
    let state_id = ui.make_persistent_id(("studio_card", id_salt));
    let mut open = ui
        .data_mut(|d| d.get_temp::<bool>(state_id))
        .unwrap_or(default_open);

    egui::Frame::new()
        .fill(BG_CARD)
        .stroke(Stroke::new(1.0, BORDER_SUBTLE))
        .corner_radius(8.0)
        .inner_margin(egui::Margin::symmetric(12, 9))
        .show(ui, |ui| {
            let hdr_rect = ui.allocate_space(Vec2::new(ui.available_width(), 20.0)).1;
            let hdr_resp = ui.interact(hdr_rect, state_id.with("hdr"), Sense::click());
            if hdr_resp.clicked() {
                open = !open;
                ui.data_mut(|d| d.insert_temp(state_id, open));
            }

            let chev_rect = Rect::from_min_size(
                Pos2::new(hdr_rect.left(), hdr_rect.center().y - 6.0),
                Vec2::splat(12.0),
            );
            draw_icon(
                ui.painter(),
                chev_rect,
                if open {
                    IconKind::ChevronDown
                } else {
                    IconKind::ChevronRight
                },
                if hdr_resp.hovered() { ACCENT_CYAN } else { TEXT_SECONDARY },
            );
            ui.painter().text(
                Pos2::new(chev_rect.right() + 6.0, hdr_rect.center().y),
                egui::Align2::LEFT_CENTER,
                title,
                egui::FontId::proportional(12.0),
                TEXT_PRIMARY,
            );

            if open {
                ui.add_space(6.0);
                add_contents(ui);
            }
        });
    ui.add_space(6.0);
}

/// Custom pill-shaped studio scrubber slider with thin cyan progress track, crisp white knob,
/// reset-to-default dot, value pill, and optional diamond keyframe toggle.
#[allow(clippy::too_many_arguments)]
pub fn pill_scrubber(
    ui: &mut Ui,
    label: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    default_val: f32,
    suffix: &str,
    kf: Option<(AnimatableProperty, &mut KeyframeMap, TimeUs)>,
) -> bool {
    let mut changed = false;
    let min_v = *range.start();
    let max_v = *range.end();
    let span = (max_v - min_v).max(1e-5);
    let is_modified = (*value - default_val).abs() > span * 0.004;

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;

        // 1. Reset-to-default dot
        let (dot_rect, dot_resp) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::click());
        let dot_col = if is_modified {
            if dot_resp.hovered() {
                ACCENT_CYAN
            } else {
                TEXT_SECONDARY
            }
        } else {
            Color32::from_rgb(0x32, 0x32, 0x3C)
        };
        ui.painter()
            .circle_filled(dot_rect.center(), if is_modified { 3.0 } else { 2.0 }, dot_col);
        if is_modified && dot_resp.on_hover_text("Reset to default").clicked() {
            *value = default_val;
            changed = true;
        }

        // 2. Fixed-width clean label
        ui.add_sized(
            [62.0, 18.0],
            egui::Label::new(RichText::new(label).size(11.5).color(TEXT_SECONDARY)).truncate(),
        );

        // 3. Custom slim pill scrubber track
        let track_w = (ui.available_width() - 68.0).max(58.0);
        let (track_rect, track_resp) =
            ui.allocate_exact_size(Vec2::new(track_w, 20.0), Sense::click_and_drag());

        if track_resp.clicked() || track_resp.dragged() {
            if let Some(pos) = track_resp.interact_pointer_pos() {
                let frac = ((pos.x - track_rect.left()) / track_rect.width()).clamp(0.0, 1.0);
                *value = min_v + frac * span;
                changed = true;
            }
        }
        if track_resp.double_clicked() {
            *value = default_val;
            changed = true;
        }

        let frac = ((*value - min_v) / span).clamp(0.0, 1.0);
        let bar_y = track_rect.center().y;
        let rail = Rect::from_min_max(
            Pos2::new(track_rect.left(), bar_y - 2.0),
            Pos2::new(track_rect.right(), bar_y + 2.0),
        );
        ui.painter().rect_filled(rail, 2.0, BG_INPUT);

        // Filled active cyan segment (from default pivot or left edge)
        let origin_frac = ((default_val - min_v) / span).clamp(0.0, 1.0);
        let fill_x0 = track_rect.left() + frac.min(origin_frac) * track_rect.width();
        let fill_x1 = track_rect.left() + frac.max(origin_frac) * track_rect.width();
        let fill_rect = Rect::from_min_max(
            Pos2::new(fill_x0, bar_y - 2.0),
            Pos2::new(fill_x1.max(fill_x0 + 2.0), bar_y + 2.0),
        );
        ui.painter().rect_filled(fill_rect, 2.0, ACCENT_CYAN);

        // Crisp thumb knob
        let knob_x = track_rect.left() + frac * track_rect.width();
        let knob_r = if track_resp.hovered() || track_resp.dragged() {
            6.0
        } else {
            4.8
        };
        ui.painter()
            .circle_filled(Pos2::new(knob_x, bar_y), knob_r, TEXT_PRIMARY);
        ui.painter().circle_stroke(
            Pos2::new(knob_x, bar_y),
            knob_r,
            Stroke::new(1.2, if track_resp.dragged() { ACCENT_CYAN } else { BG_INPUT }),
        );

        // 4. Compact pill value readout (draggable numeric scrub)
        let (val_rect, val_resp) = ui.allocate_exact_size(Vec2::new(42.0, 20.0), Sense::drag());
        if val_resp.dragged() {
            let delta = val_resp.drag_delta().x * (span / 180.0);
            *value = (*value + delta).clamp(min_v, max_v);
            changed = true;
        }
        ui.painter().rect(
            val_rect,
            5.0,
            BG_INPUT,
            Stroke::new(1.0, if val_resp.hovered() { BORDER_LIGHT } else { BORDER_SUBTLE }),
            egui::StrokeKind::Inside,
        );
        let formatted = if span >= 50.0 {
            format!("{:.0}{suffix}", *value)
        } else {
            format!("{:.2}{suffix}", *value)
        };
        ui.painter().text(
            val_rect.center(),
            egui::Align2::CENTER_CENTER,
            formatted,
            egui::FontId::monospace(10.0),
            TEXT_PRIMARY,
        );

        // 5. Optional Diamond Keyframe Toggle
        if let Some((prop, keyframes, local_us)) = kf {
            let has_kf = keyframes.has_keyframe_near(&prop, local_us);
            let (kf_rect, kf_resp) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::click());
            let r = 4.2;
            let c = kf_rect.center();
            let pts = vec![
                Pos2::new(c.x, c.y - r),
                Pos2::new(c.x + r, c.y),
                Pos2::new(c.x, c.y + r),
                Pos2::new(c.x - r, c.y),
            ];
            let (fill, stroke) = if has_kf {
                (KEYFRAME_GOLD, Stroke::new(1.0, KEYFRAME_GOLD))
            } else if kf_resp.hovered() {
                (Color32::TRANSPARENT, Stroke::new(1.2, ACCENT_CYAN))
            } else {
                (Color32::TRANSPARENT, Stroke::new(1.0, TEXT_MUTED))
            };
            ui.painter().add(Shape::convex_polygon(pts, fill, stroke));

            if kf_resp
                .on_hover_text(if has_kf {
                    "Remove keyframe at playhead"
                } else {
                    "Add keyframe at playhead"
                })
                .clicked()
            {
                keyframes.toggle(prop.clone(), local_us, *value, EasingCurve::EaseInOut);
                changed = true;
            } else if changed && has_kf {
                keyframes.set(prop, local_us, *value, EasingCurve::EaseInOut);
            }
        }
    });

    changed
}
