use egui::{Color32, Pos2, Rect, RichText, ScrollArea, Sense, Stroke, Ui, Vec2};
use rustcut_core::{
    secs_to_us, us_to_secs, Clip, ClipId, TimeUs, TrackKind, TransitionKind, VfxInstance,
};

use crate::state::{DragPayload, EditorState, Selection};
use crate::theme::{
    ACCENT_CYAN, ACCENT_CYAN_DIM, BG_CARD, BG_PANEL, BG_ROOT, BORDER_SUBTLE, KEYFRAME_GOLD,
    TEXT_PRIMARY, TEXT_SECONDARY,
};

const TRACK_HEADER_W: f32 = 132.0;
const RULER_H: f32 = 24.0;

pub fn draw_timeline_panel(ui: &mut Ui, state: &mut EditorState) {
    // Timeline toolbar
    ui.horizontal(|ui| {
        let select_active = !state.blade_tool_active;
        if ui
            .add(
                egui::Button::new(
                    RichText::new("↖ Select")
                        .size(11.5)
                        .color(if select_active { Color32::BLACK } else { TEXT_PRIMARY }),
                )
                .fill(if select_active { ACCENT_CYAN } else { BG_CARD }),
            )
            .clicked()
        {
            state.blade_tool_active = false;
        }

        if ui
            .add(
                egui::Button::new(
                    RichText::new("✂ Blade (B)")
                        .size(11.5)
                        .color(if state.blade_tool_active {
                            Color32::BLACK
                        } else {
                            TEXT_PRIMARY
                        }),
                )
                .fill(if state.blade_tool_active {
                    ACCENT_CYAN
                } else {
                    BG_CARD
                }),
            )
            .clicked()
        {
            state.blade_tool_active = !state.blade_tool_active;
        }

        if ui
            .button("✂ Split (Ctrl+B)")
            .on_hover_text("Split clip at playhead")
            .clicked()
        {
            state.split_at_playhead();
        }

        if ui
            .button("❄ Freeze")
            .on_hover_text("Insert 2s Freeze Frame at playhead (Shift+F)")
            .clicked()
        {
            state.insert_freeze_frame_at_playhead();
        }

        if ui
            .button("⧉ Dup")
            .on_hover_text("Duplicate selected clip (Ctrl+D)")
            .clicked()
        {
            state.duplicate_selected_clip();
        }

        if ui
            .button("⚑ Mark")
            .on_hover_text("Toggle timeline marker at playhead (M)")
            .clicked()
        {
            state.toggle_marker_at_playhead();
        }

        if ui
            .button("🗑 Delete")
            .on_hover_text("Ripple delete selected clip or remove transition (Del)")
            .clicked()
        {
            state.delete_selected(true);
        }

        ui.separator();

        // Magnet Snap & Magnetic Main Track toggles
        let snap_on = state.project.timeline.magnet_snap_enabled;
        if ui
            .add(
                egui::Button::new(
                    RichText::new("🧲 Snap")
                        .size(11.5)
                        .color(if snap_on { Color32::BLACK } else { TEXT_SECONDARY }),
                )
                .fill(if snap_on { ACCENT_CYAN } else { BG_CARD }),
            )
            .clicked()
        {
            state.project.timeline.magnet_snap_enabled = !snap_on;
        }

        let mag_on = state.project.timeline.magnetic_main_track;
        if ui
            .add(
                egui::Button::new(
                    RichText::new("⛓ Main Magnet")
                        .size(11.5)
                        .color(if mag_on { Color32::BLACK } else { TEXT_SECONDARY }),
                )
                .fill(if mag_on { ACCENT_CYAN } else { BG_CARD }),
            )
            .clicked()
        {
            state.project.timeline.magnetic_main_track = !mag_on;
        }

        ui.separator();
        ui.menu_button("+ Track", |ui| {
            for kind in [
                TrackKind::OverlayVideo,
                TrackKind::Audio,
                TrackKind::Text,
                TrackKind::Adjustment,
            ] {
                if ui.button(format!("Add {} Track", kind.label())).clicked() {
                    let count = state
                        .project
                        .timeline
                        .tracks
                        .iter()
                        .filter(|t| t.kind == kind)
                        .count()
                        + 1;
                    state.history.execute(
                        format!("Add {} Track", kind.label()),
                        &mut state.project,
                        |p| {
                            p.timeline.add_track(format!("{} {count}", kind.label()), kind);
                            true
                        },
                    );
                    state.mark_modified();
                    ui.close();
                }
            }
        });

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add(
                egui::Slider::new(&mut state.timeline_px_per_sec, 30.0..=360.0)
                    .show_value(false)
                    .text("Zoom"),
            );
            ui.label(
                RichText::new(&state.status_message)
                    .size(11.0)
                    .color(TEXT_SECONDARY),
            );
        });
    });

    ui.separator();

    let px_per_sec = state.timeline_px_per_sec;
    let total_secs = (us_to_secs(state.project.timeline.duration_us()).max(12.0) + 6.0) as f32;
    let content_w = (total_secs * px_per_sec).max(ui.available_width() - TRACK_HEADER_W);

    let pointer_released = ui.input(|i| i.pointer.any_released());
    let pointer_pos = ui.input(|i| i.pointer.interact_pos());

    let mut deferred_transition_drop: Option<(rustcut_core::TrackId, ClipId, ClipId, TransitionKind)> =
        None;
    let mut deferred_clip_split: Option<(ClipId, TimeUs)> = None;
    let mut deferred_vfx_drop: Option<(ClipId, rustcut_core::VfxKind)> = None;
    let mut deferred_filter_drop: Option<(ClipId, String, rustcut_core::ColorGrade)> = None;
    let mut deferred_media_drop: Option<(rustcut_core::TrackId, rustcut_core::MediaId, TimeUs)> =
        None;

    ScrollArea::both()
        .id_salt("timeline_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            // --- Time Ruler Row ---
            let (ruler_row_rect, _) = ui.allocate_exact_size(
                Vec2::new(TRACK_HEADER_W + content_w, RULER_H),
                Sense::hover(),
            );
            let header_corner = Rect::from_min_size(
                ruler_row_rect.min,
                Vec2::new(TRACK_HEADER_W, RULER_H),
            );
            let ruler_rect = Rect::from_min_max(
                Pos2::new(ruler_row_rect.left() + TRACK_HEADER_W, ruler_row_rect.top()),
                ruler_row_rect.max,
            );

            ui.painter().rect_filled(header_corner, 0.0, BG_PANEL);
            ui.painter().rect_filled(ruler_rect, 0.0, BG_ROOT);
            ui.painter().line_segment(
                [ruler_rect.left_bottom(), ruler_rect.right_bottom()],
                Stroke::new(1.0, BORDER_SUBTLE),
            );

            // Scrub playhead via ruler click/drag
            let ruler_resp = ui.interact(
                ruler_rect,
                ui.scope_id().with("timeline_ruler"),
                Sense::click_and_drag(),
            );
            if ruler_resp.clicked() || ruler_resp.dragged() {
                if let Some(pos) = ruler_resp.interact_pointer_pos() {
                    let secs = ((pos.x - ruler_rect.left()) / px_per_sec).max(0.0) as f64;
                    state.playhead_us = secs_to_us(secs);
                    state.is_playing = false;
                    state.preview_dirty = true;
                }
            }

            // Ruler tick marks
            let step_sec: i32 = if px_per_sec >= 140.0 {
                1
            } else if px_per_sec >= 65.0 {
                2
            } else {
                5
            };
            let max_s = total_secs.ceil() as i32;
            for s in (0..=max_s).step_by(step_sec as usize) {
                let x = ruler_rect.left() + (s as f32) * px_per_sec;
                ui.painter().line_segment(
                    [Pos2::new(x, ruler_rect.bottom() - 9.0), Pos2::new(x, ruler_rect.bottom())],
                    Stroke::new(1.0, TEXT_SECONDARY),
                );
                ui.painter().text(
                    Pos2::new(x + 3.0, ruler_rect.top() + 3.0),
                    egui::Align2::LEFT_TOP,
                    format!("{:02}:{:02}", s / 60, s % 60),
                    egui::FontId::monospace(10.0),
                    TEXT_SECONDARY,
                );
            }

            // Timeline markers rendered as clickable cyan/gold flags on the ruler
            let markers_snapshot = state.project.timeline.markers.clone();
            for (idx, (m_us, m_label)) in markers_snapshot.iter().enumerate() {
                let mx = ruler_rect.left() + us_to_secs(*m_us) as f32 * px_per_sec;
                let flag_rect = Rect::from_min_size(
                    Pos2::new(mx - 6.0, ruler_rect.top() + 1.0),
                    Vec2::new(26.0, 14.0),
                );
                ui.painter().rect_filled(flag_rect, 3.0, KEYFRAME_GOLD);
                ui.painter().text(
                    flag_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    m_label,
                    egui::FontId::monospace(9.0),
                    Color32::BLACK,
                );
                let mresp = ui
                    .interact(flag_rect, ui.scope_id().with(("marker", idx)), Sense::click())
                    .on_hover_text(format!("Marker '{m_label}' — click to jump"));
                if mresp.clicked() {
                    state.playhead_us = *m_us;
                    state.preview_dirty = true;
                }
            }

            // --- Track Lanes ---
            let track_count = state.project.timeline.tracks.len();
            let tracks_top = ruler_row_rect.bottom();

            for t_idx in 0..track_count {
                let track = state.project.timeline.tracks[t_idx].clone();
                let lane_h = track.height;
                let (row_rect, _) = ui.allocate_exact_size(
                    Vec2::new(TRACK_HEADER_W + content_w, lane_h + 4.0),
                    Sense::hover(),
                );
                let header_rect = Rect::from_min_size(
                    row_rect.min,
                    Vec2::new(TRACK_HEADER_W - 2.0, lane_h),
                );
                let lane_rect = Rect::from_min_max(
                    Pos2::new(row_rect.left() + TRACK_HEADER_W, row_rect.top()),
                    Pos2::new(row_rect.right(), row_rect.top() + lane_h),
                );

                // Track header background + toggles
                ui.painter().rect_filled(header_rect, 4.0, BG_PANEL);
                ui.painter().rect_stroke(
                    header_rect,
                    4.0,
                    Stroke::new(1.0, BORDER_SUBTLE),
                    egui::StrokeKind::Inside,
                );

                let mut header_ui = ui.new_child(egui::UiBuilder::new().max_rect(header_rect.shrink(4.0)));
                header_ui.vertical(|ui| {
                    let badge_col = match track.kind {
                        TrackKind::MainVideo => ACCENT_CYAN,
                        TrackKind::OverlayVideo => Color32::from_rgb(0x66, 0xA8, 0xFF),
                        TrackKind::Audio => Color32::from_rgb(0x3D, 0xD6, 0xA3),
                        TrackKind::Text | TrackKind::Sticker => Color32::from_rgb(0xF5, 0xA6, 0x42),
                        TrackKind::Adjustment => Color32::from_rgb(0xB8, 0x82, 0xF5),
                    };
                    ui.label(RichText::new(&track.name).strong().size(11.0).color(badge_col));
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 3.0;
                        let tr_mut = &mut state.project.timeline.tracks[t_idx];
                        if ui
                            .small_button(if tr_mut.muted { "🔇" } else { "🔊" })
                            .on_hover_text("Mute Track")
                            .clicked()
                        {
                            tr_mut.muted = !tr_mut.muted;
                            state.preview_dirty = true;
                        }
                        if ui
                            .small_button(if tr_mut.hidden { "🚫" } else { "👁" })
                            .on_hover_text("Hide Track")
                            .clicked()
                        {
                            tr_mut.hidden = !tr_mut.hidden;
                            state.preview_dirty = true;
                        }
                        if ui
                            .small_button(if tr_mut.locked { "🔒" } else { "🔓" })
                            .on_hover_text("Lock Track")
                            .clicked()
                        {
                            tr_mut.locked = !tr_mut.locked;
                        }
                    });
                });

                // Track lane background
                let lane_bg = if track.kind == TrackKind::MainVideo {
                    Color32::from_rgb(0x18, 0x1A, 0x1F)
                } else {
                    BG_ROOT
                };
                ui.painter().rect_filled(lane_rect, 3.0, lane_bg);
                ui.painter().rect_stroke(
                    lane_rect,
                    3.0,
                    Stroke::new(0.8, BORDER_SUBTLE),
                    egui::StrokeKind::Inside,
                );

                // Handle Media drop onto empty lane
                if pointer_released {
                    if let (Some(pos), Some(DragPayload::Media(mid))) =
                        (pointer_pos, &state.drag_payload)
                    {
                        if lane_rect.contains(pos) {
                            let secs = ((pos.x - lane_rect.left()) / px_per_sec).max(0.0) as f64;
                            deferred_media_drop = Some((track.id, *mid, secs_to_us(secs)));
                        }
                    }
                }

                // Draw clips on this lane
                for clip in &track.clips {
                    let x0 = lane_rect.left() + us_to_secs(clip.timeline_start_us) as f32 * px_per_sec;
                    let w = (us_to_secs(clip.duration_us) as f32 * px_per_sec).max(16.0);
                    let clip_rect = Rect::from_min_size(
                        Pos2::new(x0, lane_rect.top() + 3.0),
                        Vec2::new(w, lane_h - 6.0),
                    );

                    let selected = state.selection == Selection::Clip(clip.id);
                    let fill = Color32::from_rgba_unmultiplied(
                        clip.clip_color[0],
                        clip.clip_color[1],
                        clip.clip_color[2],
                        235,
                    );
                    let border = if selected {
                        Stroke::new(2.0, ACCENT_CYAN)
                    } else {
                        Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 45))
                    };
                    ui.painter()
                        .rect(clip_rect, 5.0, fill, border, egui::StrokeKind::Inside);

                    // Waveform rendering inside Audio / Video clips
                    if let Some(mid) = clip.media_id {
                        if let Some(asset) = state.project.media_pool.get(&mid) {
                            if !asset.waveform_peaks.is_empty() && clip_rect.width() > 20.0 {
                                draw_waveform(ui, clip_rect, &asset.waveform_peaks);
                            }
                        }
                    }

                    // Clip title
                    ui.painter().with_clip_rect(clip_rect.shrink(4.0)).text(
                        clip_rect.min + Vec2::new(6.0, 4.0),
                        egui::Align2::LEFT_TOP,
                        &clip.name,
                        egui::FontId::proportional(11.0),
                        TEXT_PRIMARY,
                    );

                    // Keyframe diamonds on clip
                    for kf_us in clip.keyframes.all_keyframe_times() {
                        let kx = clip_rect.left() + us_to_secs(kf_us) as f32 * px_per_sec;
                        if kx >= clip_rect.left() + 4.0 && kx <= clip_rect.right() - 4.0 {
                            let ky = clip_rect.bottom() - 8.0;
                            draw_diamond(ui, Pos2::new(kx, ky), 4.0, KEYFRAME_GOLD);
                        }
                    }

                    // Clip interaction (select / blade split / horizontal drag with magnetic snap)
                    let clip_resp = ui.interact(
                        clip_rect,
                        ui.scope_id().with(("clip", clip.id)),
                        Sense::click_and_drag(),
                    );
                    if clip_resp.clicked() {
                        if state.blade_tool_active {
                            if let Some(pos) = clip_resp.interact_pointer_pos() {
                                let secs = ((pos.x - lane_rect.left()) / px_per_sec).max(0.0) as f64;
                                deferred_clip_split = Some((clip.id, secs_to_us(secs)));
                            }
                        } else {
                            state.selection = Selection::Clip(clip.id);
                        }
                    }

                    if clip_resp.drag_started() && !state.blade_tool_active {
                        state.selection = Selection::Clip(clip.id);
                        state.dragging_clip_id = Some(clip.id);
                        state.dragging_clip_orig_start = clip.timeline_start_us;
                        state.dragging_clip_snapshot = Some(state.project.clone());
                    }
                    if clip_resp.dragged() && state.dragging_clip_id == Some(clip.id) {
                        let delta_sec = clip_resp.drag_delta().x / px_per_sec;
                        let candidate = clip.timeline_start_us + secs_to_us(delta_sec as f64);
                        let snap_thresh = secs_to_us((10.0 / px_per_sec) as f64);
                        let snapped = state.project.timeline.snap_time_us(
                            candidate,
                            snap_thresh,
                            state.playhead_us,
                            Some(clip.id),
                        );
                        state.project.timeline.move_clip(clip.id, snapped);
                        state.preview_dirty = true;
                    }
                    if clip_resp.drag_stopped() && state.dragging_clip_id == Some(clip.id) {
                        if let Some(before) = state.dragging_clip_snapshot.take() {
                            state.history.record("Move Clip", &before);
                            state.mark_modified();
                        }
                        state.dragging_clip_id = None;
                    }

                    // Drop VFX or Filter preset directly onto clip
                    if pointer_released {
                        if let Some(pos) = pointer_pos {
                            if clip_rect.contains(pos) {
                                match &state.drag_payload {
                                    Some(DragPayload::Vfx(vk)) => {
                                        deferred_vfx_drop = Some((clip.id, *vk));
                                    }
                                    Some(DragPayload::FilterPreset(name, grade)) => {
                                        deferred_filter_drop =
                                            Some((clip.id, name.clone(), grade.clone()));
                                    }
                                    _ => {}
                                }
                            }
                        }
                    }
                }

                // Draw Clickable Transition Junction Badges between adjacent clips
                for (left_id, right_id, junction_us) in track.adjacent_junctions() {
                    let jx = lane_rect.left() + us_to_secs(junction_us) as f32 * px_per_sec;
                    let jy = lane_rect.center().y;
                    let badge_rect = Rect::from_center_size(Pos2::new(jx, jy), Vec2::splat(22.0));

                    let existing = track.transition_between(left_id, right_id);
                    let is_selected = existing
                        .is_some_and(|t| state.selection == Selection::Transition(t.id));

                    let (bg, fg, label) = if existing.is_some() {
                        (
                            if is_selected { ACCENT_CYAN } else { ACCENT_CYAN_DIM },
                            if is_selected { Color32::BLACK } else { TEXT_PRIMARY },
                            "✦",
                        )
                    } else {
                        (BG_CARD, TEXT_SECONDARY, "+")
                    };

                    ui.painter().rect(
                        badge_rect,
                        5.0,
                        bg,
                        Stroke::new(1.5, ACCENT_CYAN),
                        egui::StrokeKind::Inside,
                    );
                    ui.painter().text(
                        badge_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        label,
                        egui::FontId::proportional(12.0),
                        fg,
                    );

                    let hover_text = existing
                        .map(|t| {
                            format!(
                                "{} ({:.2}s) — Click to edit",
                                t.kind.display_name(),
                                us_to_secs(t.duration_us)
                            )
                        })
                        .unwrap_or_else(|| {
                            "Click or drop a transition onto this junction".to_string()
                        });
                    let jresp = ui
                        .interact(
                            badge_rect,
                            ui.scope_id().with(("junction", left_id, right_id)),
                            Sense::click(),
                        )
                        .on_hover_text(hover_text);

                    if jresp.clicked() {
                        if let Some(tr) = existing {
                            state.selection = Selection::Transition(tr.id);
                        } else {
                            deferred_transition_drop = Some((
                                track.id,
                                left_id,
                                right_id,
                                TransitionKind::CrossDissolve,
                            ));
                        }
                    }

                    // Drop dragged transition onto this junction badge (generous 32x32 target)
                    if pointer_released {
                        if let (Some(pos), Some(DragPayload::Transition(kind))) =
                            (pointer_pos, &state.drag_payload)
                        {
                            if badge_rect.expand(12.0).contains(pos) {
                                deferred_transition_drop = Some((track.id, left_id, right_id, *kind));
                            }
                        }
                    }
                }
            }

            // Cyan vertical Playhead line spanning ruler + all tracks
            let playhead_x = ruler_rect.left() + us_to_secs(state.playhead_us) as f32 * px_per_sec;
            let bottom_y = ui.min_rect().bottom().max(tracks_top + 120.0);
            ui.painter().line_segment(
                [Pos2::new(playhead_x, ruler_rect.top()), Pos2::new(playhead_x, bottom_y)],
                Stroke::new(2.0, ACCENT_CYAN),
            );
            // Playhead triangle cap
            ui.painter().add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(playhead_x - 6.0, ruler_rect.top()),
                    Pos2::new(playhead_x + 6.0, ruler_rect.top()),
                    Pos2::new(playhead_x, ruler_rect.top() + 10.0),
                ],
                ACCENT_CYAN,
                Stroke::NONE,
            ));
        });

    // Apply deferred timeline interactions cleanly
    if let Some((clip_id, split_us)) = deferred_clip_split {
        if state
            .history
            .execute("Blade Split", &mut state.project, |p| {
                p.timeline.blade_split(clip_id, split_us).is_some()
            })
        {
            state.status_message = "Split clip with blade tool".to_string();
            state.mark_modified();
        }
    }

    if let Some((track_id, left_id, right_id, kind)) = deferred_transition_drop {
        let mut created = None;
        if state.history.execute(
            format!("Set Transition: {}", kind.display_name()),
            &mut state.project,
            |p| {
                if let Some(tr) = p.timeline.track_mut(track_id) {
                    created = Some(tr.set_transition(left_id, right_id, kind, 500_000));
                    true
                } else {
                    false
                }
            },
        ) {
            if let Some(tid) = created {
                state.selection = Selection::Transition(tid);
            }
            state.status_message = format!("Attached {} transition", kind.display_name());
            state.mark_modified();
        }
    }

    if let Some((clip_id, vfx_kind)) = deferred_vfx_drop {
        if state.history.execute(
            format!("Drop VFX: {}", vfx_kind.label()),
            &mut state.project,
            |p| {
                if let Some((_, c)) = p.timeline.find_clip_mut(clip_id) {
                    c.vfx.push(VfxInstance::new(vfx_kind));
                    true
                } else {
                    false
                }
            },
        ) {
            state.selection = Selection::Clip(clip_id);
            state.status_message = format!("Applied {} to clip", vfx_kind.label());
            state.mark_modified();
        }
    }

    if let Some((clip_id, name, grade)) = deferred_filter_drop {
        if state
            .history
            .execute(format!("Drop Filter: {name}"), &mut state.project, |p| {
                if let Some((_, c)) = p.timeline.find_clip_mut(clip_id) {
                    c.color_grade = grade;
                    true
                } else {
                    false
                }
            })
        {
            state.selection = Selection::Clip(clip_id);
            state.status_message = format!("Applied filter {name}");
            state.mark_modified();
        }
    }

    if let Some((track_id, media_id, start_us)) = deferred_media_drop {
        if let Some(asset) = state.project.media_pool.get(&media_id).cloned() {
            let clip = if asset.kind == rustcut_core::MediaKind::Audio {
                Clip::new_audio(asset.name, Some(media_id), start_us, asset.duration_us)
            } else {
                Clip::new_video(asset.name, Some(media_id), start_us, asset.duration_us)
            };
            if state
                .history
                .execute("Drop Media Clip", &mut state.project, |p| {
                    p.timeline.add_clip(track_id, clip).is_some()
                })
            {
                state.mark_modified();
            }
        }
    }

    // Clear active browser drag payload once pointer is released
    if pointer_released && state.drag_payload.is_some() {
        state.drag_payload = None;
    }
}

fn draw_waveform(ui: &Ui, clip_rect: Rect, peaks: &[f32]) {
    let wf_top = clip_rect.top() + 18.0;
    let wf_bottom = clip_rect.bottom() - 3.0;
    if wf_bottom <= wf_top + 4.0 {
        return;
    }
    let mid_y = 0.5 * (wf_top + wf_bottom);
    let max_half = 0.5 * (wf_bottom - wf_top);
    let bars = ((clip_rect.width() / 3.0) as usize).clamp(4, 240);
    let color = Color32::from_rgba_unmultiplied(0x00, 0xE6, 0xEC, 145);

    for i in 0..bars {
        let p_idx = (i * peaks.len()) / bars;
        let amp = peaks[p_idx.min(peaks.len() - 1)].clamp(0.05, 1.0);
        let x = clip_rect.left() + 2.0 + (i as f32 / bars as f32) * (clip_rect.width() - 4.0);
        let h = amp * max_half;
        ui.painter().line_segment(
            [Pos2::new(x, mid_y - h), Pos2::new(x, mid_y + h)],
            Stroke::new(1.5, color),
        );
    }
}

fn draw_diamond(ui: &Ui, center: Pos2, radius: f32, color: Color32) {
    ui.painter().add(egui::Shape::convex_polygon(
        vec![
            Pos2::new(center.x, center.y - radius),
            Pos2::new(center.x + radius, center.y),
            Pos2::new(center.x, center.y + radius),
            Pos2::new(center.x - radius, center.y),
        ],
        color,
        Stroke::new(1.0, Color32::BLACK),
    ));
}
