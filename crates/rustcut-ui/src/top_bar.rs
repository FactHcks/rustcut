use egui::{Color32, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2};
use rustcut_core::{AspectRatio, PreviewProxyQuality};

use crate::icons::{draw_icon, IconKind};
use crate::state::EditorState;
use crate::theme::{
    ACCENT_CYAN, ACCENT_CYAN_HOVER, BG_CARD, BG_INPUT, BORDER_SUBTLE, KEYFRAME_GOLD, TEXT_MUTED,
    TEXT_PRIMARY, TEXT_SECONDARY,
};
use crate::widgets::icon_only_button;

/// Sleek 40px CapCut / DaVinci Resolve studio header bar:
/// Left: brand mark + Menu + Project title pill
/// Center: Undo / Redo vector icons + Save status badge
/// Right: GPU badge + Aspect Ratio pill + Proxy pill + Glowing cyan Export button
pub fn draw_top_bar(ui: &mut Ui, state: &mut EditorState) {
    let full = ui.max_rect();

    // --- Left Zone ---
    let left_rect = Rect::from_min_max(full.min, Pos2::new(full.left() + 360.0, full.bottom()));
    let mut left_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(left_rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    left_ui.spacing_mut().item_spacing.x = 8.0;

    // Geometric RustCut logo + title
    let (logo_r, _) = left_ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
    draw_icon(left_ui.painter(), logo_r, IconKind::Logo, ACCENT_CYAN);
    left_ui.label(
        RichText::new("RUSTCUT")
            .strong()
            .size(13.5)
            .color(TEXT_PRIMARY),
    );

    // Subtle divider
    draw_v_sep(&mut left_ui);

    // Compact File menu
    left_ui.menu_button(RichText::new("Menu").size(12.0).color(TEXT_SECONDARY), |ui| {
        if ui.button("New Demo Project").clicked() {
            state.project = rustcut_core::Project::demo_project();
            state.history.clear();
            state.playhead_us = 0;
            state.mark_modified();
            ui.close();
        }
        if ui.button("Save / Load .rustcut…").clicked() {
            state.show_project_io_modal = true;
            ui.close();
        }
        ui.separator();
        if ui.button("Import Media Files…").clicked() {
            state.open_native_media_picker();
            ui.close();
        }
        if ui.button("Import by Path…").clicked() {
            state.import_error_message = None;
            state.show_import_modal = true;
            ui.close();
        }
        if ui.button("Import CapCut draft_content.json…").clicked() {
            state.show_capcut_modal = true;
            ui.close();
        }
    });

    // Project Title Pill
    egui::Frame::new()
        .fill(BG_CARD)
        .stroke(Stroke::new(1.0, BORDER_SUBTLE))
        .corner_radius(6.0)
        .inner_margin(egui::Margin::symmetric(8, 2))
        .show(&mut left_ui, |ui| {
            let edit = ui.add(
                egui::TextEdit::singleline(&mut state.project.name)
                    .desired_width(142.0)
                    .frame(egui::Frame::NONE)
                    .font(egui::FontId::proportional(12.0)),
            );
            if edit.changed() {
                state.mark_modified();
            }
        });

    // --- Center Zone: Undo / Redo + Save Status ---
    let center_w = 220.0;
    let center_rect = Rect::from_center_size(full.center(), Vec2::new(center_w, full.height()));
    let mut center_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(center_rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    center_ui.spacing_mut().item_spacing.x = 6.0;

    let undo_tip = state
        .history
        .undo_label()
        .map(|l| format!("Undo: {l} (Ctrl+Z)"))
        .unwrap_or_else(|| "Undo (Ctrl+Z)".to_string());
    center_ui.add_enabled_ui(state.history.can_undo(), |ui| {
        if icon_only_button(ui, IconKind::Undo, 26.0, false, ACCENT_CYAN, &undo_tip).clicked() {
            if let Some(lbl) = state.history.undo(&mut state.project) {
                state.status_message = format!("Undid: {lbl}");
                state.mark_modified();
            }
        }
    });

    let redo_tip = state
        .history
        .redo_label()
        .map(|l| format!("Redo: {l} (Ctrl+Shift+Z)"))
        .unwrap_or_else(|| "Redo (Ctrl+Shift+Z)".to_string());
    center_ui.add_enabled_ui(state.history.can_redo(), |ui| {
        if icon_only_button(ui, IconKind::Redo, 26.0, false, ACCENT_CYAN, &redo_tip).clicked() {
            if let Some(lbl) = state.history.redo(&mut state.project) {
                state.status_message = format!("Redid: {lbl}");
                state.mark_modified();
            }
        }
    });

    draw_v_sep(&mut center_ui);

    let (dot_col, status_col) = if state.history.is_dirty() {
        (KEYFRAME_GOLD, TEXT_PRIMARY)
    } else {
        (ACCENT_CYAN, TEXT_SECONDARY)
    };
    let (dot_r, _) = center_ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
    center_ui.painter().circle_filled(dot_r.center(), 3.0, dot_col);
    center_ui.label(
        RichText::new(&state.auto_save_label)
            .size(11.0)
            .color(status_col),
    );

    // --- Right Zone: GPU Badge, Aspect Pill, Proxy Pill, Glowing Cyan Export CTA ---
    let right_rect = Rect::from_min_max(
        Pos2::new(full.right() - 480.0, full.top()),
        full.max,
    );
    let mut right_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(right_rect)
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    right_ui.spacing_mut().item_spacing.x = 8.0;

    // Glowing Cyan Export CTA Button
    let (exp_rect, exp_resp) = right_ui.allocate_exact_size(Vec2::new(86.0, 27.0), Sense::click());
    // Subtle outer cyan glow halo
    right_ui.painter().rect_filled(
        exp_rect.expand(2.5),
        8.5,
        Color32::from_rgba_unmultiplied(0x00, 0xC4, 0xCC, if exp_resp.hovered() { 70 } else { 36 }),
    );
    let fill = if exp_resp.hovered() {
        ACCENT_CYAN_HOVER
    } else {
        ACCENT_CYAN
    };
    right_ui.painter().rect_filled(exp_rect, 6.5, fill);
    let dark_fg = Color32::from_rgb(0x09, 0x10, 0x12);
    let exp_icon_rect = Rect::from_min_size(
        Pos2::new(exp_rect.left() + 10.0, exp_rect.center().y - 6.5),
        Vec2::splat(13.0),
    );
    draw_icon(right_ui.painter(), exp_icon_rect, IconKind::Export, dark_fg);
    right_ui.painter().text(
        Pos2::new(exp_icon_rect.right() + 6.0, exp_rect.center().y),
        egui::Align2::LEFT_CENTER,
        "Export",
        egui::FontId::proportional(12.0),
        dark_fg,
    );
    if exp_resp.on_hover_text("Export MP4 video (NVENC / libx264)").clicked() {
        state.export_settings.aspect_ratio = state.project.aspect_ratio;
        state.export_settings.resolution = state.project.resolution;
        state.show_export_modal = true;
    }

    // Proxy Quality Pill
    egui::ComboBox::from_id_salt("proxy_quality")
        .width(64.0)
        .selected_text(RichText::new(state.project.preview_quality.label()).size(11.5))
        .show_ui(&mut right_ui, |ui| {
            for q in [
                PreviewProxyQuality::Full,
                PreviewProxyQuality::Half,
                PreviewProxyQuality::Quarter,
            ] {
                if ui
                    .selectable_value(&mut state.project.preview_quality, q, q.label())
                    .changed()
                {
                    state.preview_dirty = true;
                }
            }
        });

    // Aspect Ratio Pill
    egui::ComboBox::from_id_salt("aspect_ratio")
        .width(56.0)
        .selected_text(
            RichText::new(state.project.aspect_ratio.label())
                .strong()
                .size(11.5)
                .color(ACCENT_CYAN),
        )
        .show_ui(&mut right_ui, |ui| {
            for ar in AspectRatio::ALL {
                if ui
                    .selectable_value(&mut state.project.aspect_ratio, ar, ar.label())
                    .changed()
                {
                    state.export_settings.aspect_ratio = ar;
                    state.preview_dirty = true;
                }
            }
        });

    // GPU Hardware Badge Pill
    egui::Frame::new()
        .fill(BG_INPUT)
        .stroke(Stroke::new(1.0, BORDER_SUBTLE))
        .corner_radius(12.0)
        .inner_margin(egui::Margin::symmetric(9, 3))
        .show(&mut right_ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                let short_gpu = state
                    .gpu_label
                    .split('(')
                    .next()
                    .unwrap_or("Vulkan")
                    .replace("NVIDIA GeForce ", "")
                    .trim()
                    .to_string();
                ui.label(RichText::new(short_gpu).size(10.5).color(TEXT_SECONDARY));
                let (led, _) = ui.allocate_exact_size(Vec2::splat(6.0), Sense::hover());
                ui.painter().circle_filled(led.center(), 2.8, ACCENT_CYAN);
            });
        });
}

fn draw_v_sep(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(6.0, 18.0), Sense::hover());
    ui.painter().line_segment(
        [Pos2::new(r.center().x, r.top()), Pos2::new(r.center().x, r.bottom())],
        Stroke::new(1.0, TEXT_MUTED.linear_multiply(0.4)),
    );
}
