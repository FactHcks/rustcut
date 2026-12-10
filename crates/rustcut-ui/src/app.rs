use egui::{Key, Margin, Modifiers, Stroke};
use rustcut_core::{frame_duration_us, secs_to_us};

use crate::browser::draw_browser_panel;
use crate::export_modal::draw_modals;
use crate::inspector::draw_inspector_panel;
use crate::state::EditorState;
use crate::theme::{apply_capcut_theme, BG_BASE, BG_PANEL, BORDER_SUBTLE};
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
            if i.key_pressed(Key::Space) {
                self.state.toggle_play();
            }
            if i.key_pressed(Key::J) {
                let next_spd = if self.state.is_playing && self.state.shuttle_speed < 0.0 {
                    (self.state.shuttle_speed * 2.0).max(-4.0)
                } else {
                    -1.0
                };
                self.state.set_shuttle(next_spd);
            }
            if i.key_pressed(Key::K) {
                self.state.pause_playback();
            }
            if i.key_pressed(Key::L) {
                let next_spd = if self.state.is_playing && self.state.shuttle_speed > 0.0 {
                    (self.state.shuttle_speed * 2.0).min(4.0)
                } else {
                    1.0
                };
                self.state.set_shuttle(next_spd);
            }
            if i.key_pressed(Key::ArrowLeft) {
                self.state.pause_playback();
                self.state.seek_to((self.state.playhead_us - frame_us).max(0));
            }
            if i.key_pressed(Key::ArrowRight) {
                self.state.pause_playback();
                self.state.seek_to((self.state.playhead_us + frame_us).min(max_t));
            }
            if i.modifiers.matches_logically(Modifiers::COMMAND) && i.key_pressed(Key::B) {
                self.state.split_at_playhead();
            } else if i.key_pressed(Key::B) {
                self.state.blade_tool_active = !self.state.blade_tool_active;
            }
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
                self.state.pause_playback();
            } else if next <= 0 {
                self.state.playhead_us = 0;
                self.state.pause_playback();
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
        self.state.poll_background_tasks(&ctx);
        self.handle_shortcuts(&ctx);
        self.advance_playback(&ctx);

        // 1. Sleek 40px Studio Header Bar
        egui::Panel::top("rustcut_top_bar")
            .exact_size(40.0)
            .frame(
                egui::Frame::new()
                    .fill(BG_PANEL)
                    .stroke(Stroke::new(1.0, BORDER_SUBTLE))
                    .inner_margin(Margin::symmetric(12, 0)),
            )
            .show(ui, |ui| {
                draw_top_bar(ui, &mut self.state);
            });

        // 2. Bottom Magnetic Multi-Track Timeline
        egui::Panel::bottom("rustcut_timeline")
            .resizable(true)
            .default_size(255.0)
            .size_range(175.0..=500.0)
            .frame(
                egui::Frame::new()
                    .fill(BG_PANEL)
                    .stroke(Stroke::new(1.0, BORDER_SUBTLE))
                    .inner_margin(Margin::symmetric(10, 7)),
            )
            .show(ui, |ui| {
                draw_timeline_panel(ui, &mut self.state);
            });

        // 3. Left Browser (Vertical Icon Rail + Procedural Thumbnail Drawer)
        egui::Panel::left("rustcut_browser")
            .resizable(true)
            .default_size(320.0)
            .size_range(260.0..=480.0)
            .frame(
                egui::Frame::new()
                    .fill(BG_PANEL)
                    .stroke(Stroke::new(1.0, BORDER_SUBTLE))
                    .inner_margin(Margin::ZERO),
            )
            .show(ui, |ui| {
                draw_browser_panel(ui, &mut self.state);
            });

        // 4. Right Context-Sensitive Inspector (Collapsible Cards + Pill Scrubbers)
        egui::Panel::right("rustcut_inspector")
            .resizable(true)
            .default_size(300.0)
            .size_range(260.0..=440.0)
            .frame(
                egui::Frame::new()
                    .fill(BG_PANEL)
                    .stroke(Stroke::new(1.0, BORDER_SUBTLE))
                    .inner_margin(Margin::symmetric(10, 8)),
            )
            .show(ui, |ui| {
                draw_inspector_panel(ui, &mut self.state);
            });

        // 5. Center Cinema Preview Stage & Floating Pill Transport Bar
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(BG_BASE)
                    .inner_margin(Margin::same(10)),
            )
            .show(ui, |ui| {
                draw_viewport_panel(ui, &mut self.state);
            });

        draw_modals(&ctx, &mut self.state);
        draw_drag_ghost(&ctx, &self.state);
        handle_os_file_drop(&ctx, &mut self.state);
    }
}

/// Handles OS-level drag-and-drop of MP3 / WAV / MP4 / MKV / PNG files straight onto RustCut.
fn handle_os_file_drop(ctx: &egui::Context, state: &mut EditorState) {
    let hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());
    if hovering {
        let screen = ctx.content_rect();
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::unique("rustcut_os_drop_overlay"),
        ));
        painter.rect_filled(
            screen,
            0.0,
            egui::Color32::from_rgba_unmultiplied(0x0B, 0x12, 0x16, 185),
        );
        painter.rect_stroke(
            screen.shrink(16.0),
            12.0,
            Stroke::new(2.0, crate::theme::ACCENT_CYAN),
            egui::StrokeKind::Inside,
        );
        painter.text(
            screen.center(),
            egui::Align2::CENTER_CENTER,
            "Drop Video, Audio (MP3 / WAV / FLAC), or Image files to import",
            egui::FontId::proportional(18.0),
            crate::theme::ACCENT_CYAN,
        );
    }

    let dropped = ctx.input(|i| i.raw.dropped_files.clone());
    if !dropped.is_empty() {
        let mut count = 0usize;
        for file in dropped {
            let path = file.path().to_path_buf();
            if state.import_media_path(path).is_ok() {
                count += 1;
            }
        }
        if count > 1 {
            state.status_message = format!("Imported {count} dropped files");
        }
    }
}

fn draw_drag_ghost(ctx: &egui::Context, state: &EditorState) {
    let Some(payload) = &state.drag_payload else {
        return;
    };
    let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else {
        return;
    };
    let label = match payload {
        crate::state::DragPayload::Media(_) => "Drop Media Clip onto Track".to_string(),
        crate::state::DragPayload::Transition(k) => {
            format!("Drop Transition: {}", k.display_name())
        }
        crate::state::DragPayload::Vfx(k) => format!("Drop VFX: {}", k.label()),
        crate::state::DragPayload::FilterPreset(n, _) => format!("Drop Filter: {n}"),
        crate::state::DragPayload::TextPreset(t) => format!("Drop Text: {t}"),
        crate::state::DragPayload::AdjustmentLayer => "Drop Adjustment Layer".to_string(),
    };
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Tooltip,
        egui::Id::unique("rustcut_drag_ghost"),
    ));
    let galley = painter.layout_no_wrap(
        label,
        egui::FontId::proportional(11.5),
        crate::theme::TEXT_PRIMARY,
    );
    let rect = egui::Rect::from_min_size(
        pos + egui::vec2(14.0, 14.0),
        galley.size() + egui::vec2(18.0, 10.0),
    );
    painter.rect(
        rect,
        7.0,
        crate::theme::BG_CARD,
        Stroke::new(1.2, crate::theme::ACCENT_CYAN),
        egui::StrokeKind::Inside,
    );
    painter.galley(rect.min + egui::vec2(9.0, 5.0), galley, crate::theme::TEXT_PRIMARY);
}
