use egui::{Color32, RichText, Ui};
use rustcut_core::{AspectRatio, PreviewProxyQuality};

use crate::state::EditorState;
use crate::theme::{ACCENT_CYAN, BG_CARD, TEXT_PRIMARY, TEXT_SECONDARY};

pub fn draw_top_bar(ui: &mut Ui, state: &mut EditorState) {
    ui.horizontal_centered(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;

        // Brand badge
        ui.label(
            RichText::new("◆ RUSTCUT")
                .strong()
                .size(15.0)
                .color(ACCENT_CYAN),
        );

        ui.separator();

        // Project Menu / Save / CapCut Import
        ui.menu_button("File", |ui| {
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
            if ui.button("Import Media File…").clicked() {
                state.show_import_modal = true;
                ui.close();
            }
            if ui.button("Import CapCut draft_content.json…").clicked() {
                state.show_capcut_modal = true;
                ui.close();
            }
        });

        // Editable Project Name
        let name_edit = ui.add(
            egui::TextEdit::singleline(&mut state.project.name).desired_width(170.0),
        );
        if name_edit.changed() {
            state.mark_modified();
        }

        ui.separator();

        // Undo / Redo
        let undo_text = state
            .history
            .undo_label()
            .map(|l| format!("↩ Undo ({l})"))
            .unwrap_or_else(|| "↩ Undo".to_string());
        if ui
            .add_enabled(state.history.can_undo(), egui::Button::new("↩"))
            .on_hover_text(undo_text)
            .clicked()
        {
            if let Some(lbl) = state.history.undo(&mut state.project) {
                state.status_message = format!("Undid: {lbl}");
                state.mark_modified();
            }
        }

        let redo_text = state
            .history
            .redo_label()
            .map(|l| format!("↪ Redo ({l})"))
            .unwrap_or_else(|| "↪ Redo".to_string());
        if ui
            .add_enabled(state.history.can_redo(), egui::Button::new("↪"))
            .on_hover_text(redo_text)
            .clicked()
        {
            if let Some(lbl) = state.history.redo(&mut state.project) {
                state.status_message = format!("Redid: {lbl}");
                state.mark_modified();
            }
        }

        // Auto-save indicator
        let save_color = if state.history.is_dirty() {
            Color32::from_rgb(0xF5, 0xB7, 0x31)
        } else {
            TEXT_SECONDARY
        };
        ui.label(RichText::new(format!("● {}", state.auto_save_label)).size(11.5).color(save_color));

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            // Primary CapCut-style cyan Export CTA
            let export_btn = egui::Button::new(
                RichText::new("  Export  ")
                    .strong()
                    .color(Color32::from_rgb(0x0B, 0x10, 0x12)),
            )
            .fill(ACCENT_CYAN);
            if ui.add(export_btn).clicked() {
                state.export_settings.aspect_ratio = state.project.aspect_ratio;
                state.export_settings.resolution = state.project.resolution;
                state.show_export_modal = true;
            }

            ui.separator();

            // Preview Proxy Quality Selector (Full / 1/2 / 1/4)
            egui::ComboBox::from_id_salt("proxy_quality")
                .width(68.0)
                .selected_text(format!("Proxy {}", state.project.preview_quality.label()))
                .show_ui(ui, |ui| {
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

            // Aspect Ratio Switcher (9:16, 16:9, 1:1, 4:5)
            egui::ComboBox::from_id_salt("aspect_ratio")
                .width(66.0)
                .selected_text(state.project.aspect_ratio.label())
                .show_ui(ui, |ui| {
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

            // Compact GPU status chip
            egui::Frame::new()
                .fill(BG_CARD)
                .corner_radius(4.0)
                .inner_margin(egui::Margin::symmetric(6, 2))
                .show(ui, |ui| {
                    let short_gpu = state
                        .gpu_label
                        .split('(')
                        .next()
                        .unwrap_or("Vulkan")
                        .trim();
                    ui.label(
                        RichText::new(format!("GPU: {short_gpu}"))
                            .size(11.0)
                            .color(TEXT_PRIMARY),
                    );
                });
        });
    });
}
