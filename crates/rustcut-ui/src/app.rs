use egui::{Key, Margin, Modifiers, Stroke};
use rustcut_core::{frame_duration_us, secs_to_us};

use crate::browser::draw_browser_panel;
use crate::export_modal::draw_modals;
use crate::inspector::draw_inspector_panel;
use crate::state::EditorState;
use crate::theme::{apply_capcut_theme, BG_PANEL, BG_ROOT, BORDER_SUBTLE};
use crate::timeline_ui::draw_timeline_panel;
use crate::top_bar::draw_top_bar;
use crate::viewport::draw_viewport_panel;

pub struct RustCutApp {
    pub state: EditorState,
}

impl RustCutApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        apply_capcut_theme(&cc.egui_ctx);
        Self {
            state: EditorState::new(),
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        let frame_us = frame_duration_us(self.state.project.timeline.fps);
        let max_t = self.state.project.timeline.duration_us();

        ctx.input(|i| {
            // Space: Play / Pause
            if i.key_pressed(Key::Space) {
                self.state.is_playing = !self.state.is_playing;
                self.state.shuttle_speed = 1.0;
                self.state.last_frame_time = None;
            }
            // J / K / L Shuttle
            if i.key_pressed(Key::J) {
                self.state.is_playing = true;
                self.state.shuttle_speed = if self.state.shuttle_speed < 0.0 {
                    (self.state.shuttle_speed * 2.0).max(-4.0)
                } else {
                    -1.0
                };
            }
            if i.key_pressed(Key::K) {
                self.state.is_playing = false;
                self.state.shuttle_speed = 1.0;
            }
            if i.key_pressed(Key::L) {
                self.state.is_playing = true;
                self.state.shuttle_speed = if self.state.shuttle_speed > 0.0 && self.state.is_playing
                {
                    (self.state.shuttle_speed * 2.0).min(4.0)
                } else {
                    1.0
                };
            }
            // Frame step
            if i.key_pressed(Key::ArrowLeft) {
                self.state.playhead_us = (self.state.playhead_us - frame_us).max(0);
                self.state.is_playing = false;
                self.state.preview_dirty = true;
            }
            if i.key_pressed(Key::ArrowRight) {
                self.state.playhead_us = (self.state.playhead_us + frame_us).min(max_t);
                self.state.is_playing = false;
                self.state.preview_dirty = true;
            }
            // Ctrl+B instant split, B blade toggle
            if i.modifiers.matches_logically(Modifiers::COMMAND) && i.key_pressed(Key::B) {
                self.state.split_at_playhead();
            } else if i.key_pressed(Key::B) {
                self.state.blade_tool_active = !self.state.blade_tool_active;
            }
            // Shift+F freeze frame, Ctrl+D duplicate, Q/W quick trim, M marker
            if i.modifiers.matches_logically(Modifiers::SHIFT) && i.key_pressed(Key::F) {
                self.state.insert_freeze_frame_at_playhead();
            }
            if i.modifiers.matches_logically(Modifiers::COMMAND) && i.key_pressed(Key::D) {
                self.state.duplicate_selected_clip();
            }
            if i.key_pressed(Key::Q) {
                self.state.trim_start_to_playhead();
            }
            if i.key_pressed(Key::W) {
                self.state.trim_end_to_playhead();
            }
            if i.key_pressed(Key::M) {
                self.state.toggle_marker_at_playhead();
            }
            // Undo / Redo
            if i.modifiers.matches_logically(Modifiers::COMMAND | Modifiers::SHIFT)
                && i.key_pressed(Key::Z)
            {
                if let Some(lbl) = self.state.history.redo(&mut self.state.project) {
                    self.state.status_message = format!("Redid: {lbl}");
                    self.state.mark_modified();
                }
            } else if i.modifiers.matches_logically(Modifiers::COMMAND) && i.key_pressed(Key::Z) {
                if let Some(lbl) = self.state.history.undo(&mut self.state.project) {
                    self.state.status_message = format!("Undid: {lbl}");
                    self.state.mark_modified();
                }
            }
            // Delete selected
            if i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace) {
                self.state.delete_selected(true);
            }
        });
    }

    fn advance_playback(&mut self, ctx: &egui::Context) {
        if !self.state.is_playing {
            self.state.last_frame_time = None;
            return;
        }
        let now = ctx.input(|i| i.time);
        if let Some(prev) = self.state.last_frame_time {
            let dt = (now - prev).clamp(0.0, 0.1) * self.state.shuttle_speed as f64;
            let max_t = self.state.project.timeline.duration_us();
            let next = self.state.playhead_us + secs_to_us(dt);
            if next >= max_t {
                self.state.playhead_us = max_t;
                self.state.is_playing = false;
            } else if next <= 0 {
                self.state.playhead_us = 0;
                self.state.is_playing = false;
            } else {
                self.state.playhead_us = next;
            }
            self.state.preview_dirty = true;
        }
        self.state.last_frame_time = Some(now);
        ctx.request_repaint();
    }
}

impl eframe::App for RustCutApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.handle_shortcuts(&ctx);
        self.advance_playback(&ctx);

        // 1. Top Studio Header Bar
        egui::Panel::top("rustcut_top_bar")
            .exact_size(44.0)
            .frame(
                egui::Frame::new()
                    .fill(BG_PANEL)
                    .stroke(Stroke::new(1.0, BORDER_SUBTLE))
                    .inner_margin(Margin::symmetric(12, 6)),
            )
            .show(ui, |ui| {
                draw_top_bar(ui, &mut self.state);
            });

        // 2. Bottom Magnetic Multi-Track Timeline
        egui::Panel::bottom("rustcut_timeline")
            .resizable(true)
            .default_size(270.0)
            .size_range(180.0..=520.0)
            .frame(
                egui::Frame::new()
                    .fill(BG_ROOT)
                    .stroke(Stroke::new(1.0, BORDER_SUBTLE))
                    .inner_margin(Margin::symmetric(8, 6)),
            )
            .show(ui, |ui| {
                draw_timeline_panel(ui, &mut self.state);
            });

        // 3. Top-Left Categorized Asset & Transitions Browser
        egui::Panel::left("rustcut_browser")
            .resizable(true)
            .default_size(310.0)
            .size_range(240.0..=480.0)
            .frame(
                egui::Frame::new()
                    .fill(BG_PANEL)
                    .stroke(Stroke::new(1.0, BORDER_SUBTLE))
                    .inner_margin(Margin::same(8)),
            )
            .show(ui, |ui| {
                draw_browser_panel(ui, &mut self.state);
            });

        // 4. Right Context-Sensitive Inspector
        egui::Panel::right("rustcut_inspector")
            .resizable(true)
            .default_size(300.0)
            .size_range(240.0..=440.0)
            .frame(
                egui::Frame::new()
                    .fill(BG_PANEL)
                    .stroke(Stroke::new(1.0, BORDER_SUBTLE))
                    .inner_margin(Margin::same(10)),
            )
            .show(ui, |ui| {
                draw_inspector_panel(ui, &mut self.state);
            });

        // 5. Center GPU Preview Viewport & Transport Bar
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(BG_ROOT)
                    .inner_margin(Margin::same(8)),
            )
            .show(ui, |ui| {
                draw_viewport_panel(ui, &mut self.state);
            });

        // Modals (Export, Import Media, CapCut Draft Import, .rustcut Save/Load)
        draw_modals(&ctx, &mut self.state);
    }
}
