use egui::{Color32, Pos2, Rect, RichText, ScrollArea, Sense, Shape, Stroke, Ui, Vec2};
use rustcut_core::{
    secs_to_us, us_to_secs, Clip, ClipId, ClipKind, TimeUs, TrackKind, TransitionKind, VfxInstance,
};

use crate::icons::{draw_icon, IconKind};
use crate::state::{DragPayload, EditorState, Selection};
use crate::theme::{
    ACCENT_CORAL, ACCENT_CYAN, BG_BASE, BG_CARD, BG_INPUT, BG_PANEL, BORDER_LIGHT, BORDER_SUBTLE,
    KEYFRAME_GOLD, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
};
use crate::widgets::{icon_only_button, studio_tool_button};

const TRACK_HEADER_W: f32 = 114.0;
const RULER_H: f32 = 24.0;

pub fn draw_timeline_panel(ui: &mut Ui, state: &mut EditorState) {
    // --- Sleek Vector-Icon Timeline Toolbar ---
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;

        if studio_tool_button(
            ui,
            IconKind::SelectCursor,
            Some("Select"),
            !state.blade_tool_active,
            "Select & Move Tool (V)",
        )
        .clicked()
        {
            state.blade_tool_active = false;
        }

        if studio_tool_button(
            ui,
            IconKind::Blade,
            Some("Blade"),
            state.blade_tool_active,
            "Blade Razor Tool (B)",
        )
        .clicked()
        {
            state.blade_tool_active = !state.blade_tool_active;
        }

        if studio_tool_button(
            ui,
            IconKind::Split,
            Some("Split"),
            false,
            "Split Clip at Playhead (Ctrl+B)",
        )
        .clicked()
        {
            state.split_at_playhead();
        }

        if studio_tool_button(
            ui,
            IconKind::Freeze,
            Some("Freeze"),
            false,
            "Insert 2s Freeze Frame (Shift+F)",
        )
        .clicked()
        {
            state.insert_freeze_frame_at_playhead();
        }

        if studio_tool_button(
            ui,
            IconKind::Duplicate,
            None,
            false,
            "Duplicate Selected Clip (Ctrl+D)",
        )
        .clicked()
        {
            state.duplicate_selected_clip();
        }

        if studio_tool_button(
            ui,
            IconKind::Marker,
            None,
            false,
            "Toggle Timeline Marker (M)",
        )
        .clicked()
        {
            state.toggle_marker_at_playhead();
        }

        if studio_tool_button(
            ui,
            IconKind::Trash,
            None,
            false,
            "Ripple Delete Selected (Del)",
        )
        .clicked()
        {
            state.delete_selected(true);
        }

        ui.separator();

        if studio_tool_button(
            ui,
            IconKind::Magnet,
            Some("Snap"),
            state.project.timeline.magnet_snap_enabled,
            "Toggle Magnetic Edge Snapping",
        )
        .clicked()
        {
            state.project.timeline.magnet_snap_enabled =
                !state.project.timeline.magnet_snap_enabled;
        }

        if studio_tool_button(
            ui,
            IconKind::ChainMagnet,
            Some("Main"),
            state.project.timeline.magnetic_main_track,
            "Toggle Magnetic Main Video Track",
        )
        .clicked()
        {
            state.project.timeline.magnetic_main_track =
                !state.project.timeline.magnetic_main_track;
        }

        ui.separator();
        ui.menu_button(RichText::new("+ Track").size(11.5).color(TEXT_PRIMARY), |ui| {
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
            ui.spacing_mut().item_spacing.x = 6.0;
            if ui
                .add(
                    egui::Button::new(RichText::new("Fit").size(10.5))
                        .fill(BG_CARD)
                        .corner_radius(5.0),
                )
                .on_hover_text("Fit entire timeline to view")
                .clicked()
            {
                let dur = us_to_secs(state.project.timeline.duration_us()).max(4.0) as f32;
                let avail = (ui.available_width() * 1.4).max(400.0);
                state.timeline_px_per_sec = (avail / (dur + 2.0)).clamp(35.0, 260.0);
            }

            // Custom sleek zoom pill scrubber
            let (zr, zresp) = ui.allocate_exact_size(Vec2::new(96.0, 18.0), Sense::click_and_drag());
            if zresp.clicked() || zresp.dragged() {
                if let Some(pos) = zresp.interact_pointer_pos() {
                    let f = ((pos.x - zr.left()) / zr.width()).clamp(0.0, 1.0);
                    state.timeline_px_per_sec = 30.0 + f * 310.0;
                }
            }
            let zf = ((state.timeline_px_per_sec - 30.0) / 310.0).clamp(0.0, 1.0);
            let zy = zr.center().y;
            ui.painter().rect_filled(
                Rect::from_min_max(Pos2::new(zr.left(), zy - 2.0), Pos2::new(zr.right(), zy + 2.0)),
                2.0,
                BG_INPUT,
            );
            ui.painter().rect_filled(
                Rect::from_min_max(
                    Pos2::new(zr.left(), zy - 2.0),
                    Pos2::new(zr.left() + zf * zr.width(), zy + 2.0),
                ),
                2.0,
                ACCENT_CYAN,
            );
            ui.painter()
                .circle_filled(Pos2::new(zr.left() + zf * zr.width(), zy), 4.5, TEXT_PRIMARY);

            ui.label(RichText::new("Zoom").size(10.5).color(TEXT_MUTED));
            ui.separator();
            ui.label(
                RichText::new(&state.status_message)
                    .size(10.5)
                    .color(TEXT_SECONDARY),
            );
        });
    });

    ui.add_space(4.0);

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
            // --- Time Ruler ---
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
            ui.painter().rect_filled(ruler_rect, 0.0, BG_BASE);
            ui.painter().line_segment(
                [ruler_row_rect.left_bottom(), ruler_row_rect.right_bottom()],
                Stroke::new(1.0, BORDER_SUBTLE),
            );
            ui.painter().text(
                header_corner.center(),
                egui::Align2::CENTER_CENTER,
                format!("{} FPS", state.project.timeline.fps.round() as i32),
                egui::FontId::monospace(9.5),
                TEXT_MUTED,
            );

            let ruler_resp = ui.interact(
                ruler_rect,
                ui.scope_id().with("timeline_ruler"),
                Sense::click_and_drag(),
            );
            if ruler_resp.clicked() || ruler_resp.dragged() {
                if let Some(pos) = ruler_resp.interact_pointer_pos() {
                    let secs = ((pos.x - ruler_rect.left()) / px_per_sec).max(0.0) as f64;
                    state.pause_playback();
                    state.seek_to(secs_to_us(secs));
                }
            }

            // Major + minor ruler ticks
            let step_sec: i32 = if px_per_sec >= 140.0 {
                1
            } else if px_per_sec >= 65.0 {
                2
            } else {
                5
            };
            let max_s = total_secs.ceil() as i32;
            for s in 0..=max_s {
                let x = ruler_rect.left() + (s as f32) * px_per_sec;
                let is_major = s % step_sec == 0;
                let tick_h = if is_major { 9.0 } else { 4.5 };
                let tick_col = if is_major { TEXT_MUTED } else { BORDER_SUBTLE };
                ui.painter().line_segment(
                    [Pos2::new(x, ruler_rect.bottom() - tick_h), Pos2::new(x, ruler_rect.bottom())],
                    Stroke::new(1.0, tick_col),
                );
                if is_major {
                    ui.painter().text(
                        Pos2::new(x + 4.0, ruler_rect.top() + 3.0),
                        egui::Align2::LEFT_TOP,
                        format!("{:02}:{:02}", s / 60, s % 60),
                        egui::FontId::monospace(9.5),
                        TEXT_SECONDARY,
                    );
                }
            }

            // Clickable Timeline Marker Flags
            let markers_snapshot = state.project.timeline.markers.clone();
            for (idx, (m_us, m_label)) in markers_snapshot.iter().enumerate() {
                let mx = ruler_rect.left() + us_to_secs(*m_us) as f32 * px_per_sec;
                let flag_rect = Rect::from_min_size(
                    Pos2::new(mx - 4.0, ruler_rect.top() + 2.0),
                    Vec2::new(26.0, 14.0),
                );
                ui.painter().rect_filled(flag_rect, 4.0, ACCENT_CORAL);
                ui.painter().text(
                    flag_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    m_label,
                    egui::FontId::monospace(8.5),
                    Color32::WHITE,
                );
                let mresp = ui
                    .interact(flag_rect, ui.scope_id().with(("marker", idx)), Sense::click())
                    .on_hover_text(format!("Marker '{m_label}' — click to jump"));
                if mresp.clicked() {
                    state.seek_to(*m_us);
                }
            }

            // --- Multi-Track Lanes ---
            let track_count = state.project.timeline.tracks.len();
            let tracks_top = ruler_row_rect.bottom();

            for t_idx in 0..track_count {
                let track = state.project.timeline.tracks[t_idx].clone();
                let lane_h = match track.kind {
                    TrackKind::MainVideo => 58.0,
                    TrackKind::OverlayVideo => 46.0,
                    TrackKind::Audio => 44.0,
                    TrackKind::Text | TrackKind::Sticker => 34.0,
                    TrackKind::Adjustment => 32.0,
                };
                let (row_rect, _) = ui.allocate_exact_size(
                    Vec2::new(TRACK_HEADER_W + content_w, lane_h + 4.0),
                    Sense::hover(),
                );
                let header_rect = Rect::from_min_size(
                    Pos2::new(row_rect.left(), row_rect.top() + 2.0),
                    Vec2::new(TRACK_HEADER_W - 4.0, lane_h),
                );
                let lane_rect = Rect::from_min_max(
                    Pos2::new(row_rect.left() + TRACK_HEADER_W, row_rect.top() + 2.0),
                    Pos2::new(row_rect.right(), row_rect.top() + 2.0 + lane_h),
                );

                let track_accent = match track.kind {
                    TrackKind::MainVideo => ACCENT_CYAN,
                    TrackKind::OverlayVideo => Color32::from_rgb(0x52, 0x9E, 0xFF),
                    TrackKind::Audio => Color32::from_rgb(0x2E, 0xCC, 0x9B),
                    TrackKind::Text | TrackKind::Sticker => Color32::from_rgb(0xF5, 0x9E, 0x3F),
                    TrackKind::Adjustment => Color32::from_rgb(0xB4, 0x7A, 0xF5),
                };

                // Compact Sleek Track Header with colored left accent bar & custom Painter icons
                ui.painter().rect(
                    header_rect,
                    6.0,
                    BG_PANEL,
                    Stroke::new(1.0, BORDER_SUBTLE),
                    egui::StrokeKind::Inside,
                );
                let stripe = Rect::from_min_size(
                    Pos2::new(header_rect.left() + 1.0, header_rect.top() + 5.0),
                    Vec2::new(3.0, header_rect.height() - 10.0),
                );
                ui.painter().rect_filled(stripe, 1.5, track_accent);

                let mut h_ui = ui.new_child(
                    egui::UiBuilder::new().max_rect(Rect::from_min_max(
                        Pos2::new(header_rect.left() + 8.0, header_rect.top() + 3.0),
                        Pos2::new(header_rect.right() - 4.0, header_rect.bottom() - 3.0),
                    )),
                );
                h_ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.label(
                        RichText::new(&track.name)
                            .strong()
                            .size(10.5)
                            .color(TEXT_PRIMARY),
                    );
                    let mut sync_audio = false;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 3.0;
                        let tr_mut = &mut state.project.timeline.tracks[t_idx];
                        if icon_only_button(
                            ui,
                            if tr_mut.muted { IconKind::SpeakerMuted } else { IconKind::Speaker },
                            18.0,
                            tr_mut.muted,
                            ACCENT_CORAL,
                            "Mute Track",
                        )
                        .clicked()
                        {
                            tr_mut.muted = !tr_mut.muted;
                            state.preview_dirty = true;
                            sync_audio = true;
                        }
                        if icon_only_button(
                            ui,
                            if tr_mut.hidden { IconKind::EyeOff } else { IconKind::Eye },
                            18.0,
                            tr_mut.hidden,
                            ACCENT_CORAL,
                            "Hide Track",
                        )
                        .clicked()
                        {
                            tr_mut.hidden = !tr_mut.hidden;
                            state.preview_dirty = true;
                        }
                        if icon_only_button(
                            ui,
                            if tr_mut.locked { IconKind::Lock } else { IconKind::Unlock },
                            18.0,
                            tr_mut.locked,
                            KEYFRAME_GOLD,
                            "Lock Track",
                        )
                        .clicked()
                        {
                            tr_mut.locked = !tr_mut.locked;
                        }
                    });
                    if sync_audio {
                        state.sync_audio_if_playing();
                    }
                });

                // Track Lane Surface
                let lane_bg = if track.kind == TrackKind::MainVideo {
                    Color32::from_rgb(0x16, 0x17, 0x1D)
                } else {
                    BG_BASE
                };
                ui.painter().rect(
                    lane_rect,
                    5.0,
                    lane_bg,
                    Stroke::new(1.0, BORDER_SUBTLE.linear_multiply(0.7)),
                    egui::StrokeKind::Inside,
                );

                // Media drop onto lane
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

                // --- Clips on Lane ---
                for clip in &track.clips {
                    let x0 = lane_rect.left() + us_to_secs(clip.timeline_start_us) as f32 * px_per_sec;
                    let w = (us_to_secs(clip.duration_us) as f32 * px_per_sec).max(20.0);
                    let clip_rect = Rect::from_min_size(
                        Pos2::new(x0, lane_rect.top() + 2.0),
                        Vec2::new(w, lane_h - 4.0),
                    );

                    let selected = state.selection == Selection::Clip(clip.id);
                    let base = Color32::from_rgba_unmultiplied(
                        clip.clip_color[0],
                        clip.clip_color[1],
                        clip.clip_color[2],
                        255,
                    );
                    let body_col = base.linear_multiply(0.36);
                    let header_col = base.linear_multiply(0.82);

                    // Rounded clip container
                    ui.painter().rect_filled(clip_rect, 6.0, body_col);

                    let cp = ui.painter().with_clip_rect(clip_rect);

                    // Clip Header Bar (top 16px)
                    let hdr_h = 16.0_f32.min(clip_rect.height() * 0.55);
                    let hdr_rect = Rect::from_min_size(clip_rect.min, Vec2::new(clip_rect.width(), hdr_h));
                    cp.rect_filled(hdr_rect, 4.0, header_col);

                    // Stylized filmstrip thumbnail cells on Video/Image clips
                    if matches!(clip.kind, ClipKind::Video | ClipKind::Image) && clip_rect.height() > 30.0 {
                        let film_top = hdr_rect.bottom() + 2.0;
                        let film_bottom = clip_rect.bottom() - 15.0;
                        if film_bottom > film_top + 6.0 {
                            let frame_w = 38.0;
                            let count = ((clip_rect.width() / frame_w).ceil() as usize).min(48);
                            for fi in 0..count {
                                let fx = clip_rect.left() + 2.0 + fi as f32 * frame_w;
                                let fr = Rect::from_min_max(
                                    Pos2::new(fx, film_top),
                                    Pos2::new((fx + frame_w - 2.0).min(clip_rect.right() - 2.0), film_bottom),
                                );
                                let shade = if fi % 2 == 0 { 0.44 } else { 0.37 };
                                cp.rect_filled(fr, 2.5, base.linear_multiply(shade));
                                // Subtle upper filmstrip highlight sheen
                                let sheen = Rect::from_min_max(
                                    fr.min,
                                    Pos2::new(fr.right(), fr.top() + fr.height() * 0.38),
                                );
                                cp.rect_filled(sheen, 2.0, Color32::from_white_alpha(12));
                                cp.rect_stroke(
                                    fr,
                                    2.5,
                                    Stroke::new(0.6, Color32::from_black_alpha(70)),
                                    egui::StrokeKind::Inside,
                                );
                            }
                        }
                    }

                    // Crisp DAW / CapCut Audio Waveform Bars
                    if let Some(mid) = clip.media_id {
                        if let Some(asset) = state.project.media_pool.get(&mid) {
                            if !asset.waveform_peaks.is_empty() && clip_rect.width() > 20.0 {
                                let wf_rect = if clip.kind == ClipKind::Audio {
                                    Rect::from_min_max(
                                        Pos2::new(clip_rect.left() + 3.0, hdr_rect.bottom() + 2.0),
                                        Pos2::new(clip_rect.right() - 3.0, clip_rect.bottom() - 3.0),
                                    )
                                } else {
                                    let tray = Rect::from_min_max(
                                        Pos2::new(clip_rect.left() + 2.0, clip_rect.bottom() - 14.0),
                                        Pos2::new(clip_rect.right() - 2.0, clip_rect.bottom() - 2.0),
                                    );
                                    cp.rect_filled(
                                        tray,
                                        2.5,
                                        Color32::from_rgba_unmultiplied(10, 16, 22, 165),
                                    );
                                    tray.shrink2(Vec2::new(2.0, 1.0))
                                };
                                draw_audio_waveform(
                                    &cp,
                                    wf_rect,
                                    &asset.waveform_peaks,
                                    clip.kind == ClipKind::Audio,
                                );
                            }
                        }
                    }

                    // Clip name + speed/freeze/reverse pills in header
                    let mut badge_str = clip.name.clone();
                    if clip.freeze_frame_source_us.is_some() {
                        badge_str.push_str(" [FREEZE]");
                    }
                    if clip.reversed {
                        badge_str.push_str(" [REV]");
                    }
                    if (clip.speed.rate - 1.0).abs() > 0.05 {
                        badge_str.push_str(&format!(" {:.1}x", clip.speed.rate));
                    }
                    cp.text(
                        Pos2::new(hdr_rect.left() + 6.0, hdr_rect.center().y),
                        egui::Align2::LEFT_CENTER,
                        badge_str,
                        egui::FontId::proportional(10.0),
                        TEXT_PRIMARY,
                    );

                    // Keyframe Diamonds
                    for kf_us in clip.keyframes.all_keyframe_times() {
                        let kx = clip_rect.left() + us_to_secs(kf_us) as f32 * px_per_sec;
                        if kx >= clip_rect.left() + 5.0 && kx <= clip_rect.right() - 5.0 {
                            draw_diamond(&cp, Pos2::new(kx, clip_rect.bottom() - 7.0), 4.0, KEYFRAME_GOLD);
                        }
                    }

                    // Crisp outer border (cyan glow if selected)
                    let border = if selected {
                        Stroke::new(2.0, ACCENT_CYAN)
                    } else {
                        Stroke::new(1.0, Color32::from_white_alpha(38))
                    };
                    ui.painter()
                        .rect_stroke(clip_rect, 6.0, border, egui::StrokeKind::Inside);

                    // Interactive Left & Right Edge Trim Handles on wide enough clips
                    let trim_w = 7.0;
                    if clip_rect.width() > 28.0 && !state.blade_tool_active {
                        let left_edge = Rect::from_min_max(
                            clip_rect.min,
                            Pos2::new(clip_rect.left() + trim_w, clip_rect.bottom()),
                        );
                        let right_edge = Rect::from_min_max(
                            Pos2::new(clip_rect.right() - trim_w, clip_rect.top()),
                            clip_rect.max,
                        );

                        let l_resp = ui.interact(
                            left_edge,
                            ui.scope_id().with(("trim_l", clip.id)),
                            Sense::drag(),
                        );
                        let r_resp = ui.interact(
                            right_edge,
                            ui.scope_id().with(("trim_r", clip.id)),
                            Sense::drag(),
                        );

                        if l_resp.hovered() || l_resp.dragged() || r_resp.hovered() || r_resp.dragged() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                        }

                        if selected || l_resp.hovered() || l_resp.dragged() {
                            let gx = clip_rect.left() + 3.0;
                            let gy0 = clip_rect.center().y - 6.0;
                            let gy1 = clip_rect.center().y + 6.0;
                            ui.painter().line_segment(
                                [Pos2::new(gx, gy0), Pos2::new(gx, gy1)],
                                Stroke::new(2.0, if l_resp.hovered() || l_resp.dragged() { ACCENT_CYAN } else { Color32::from_white_alpha(150) }),
                            );
                        }
                        if selected || r_resp.hovered() || r_resp.dragged() {
                            let gx = clip_rect.right() - 3.0;
                            let gy0 = clip_rect.center().y - 6.0;
                            let gy1 = clip_rect.center().y + 6.0;
                            ui.painter().line_segment(
                                [Pos2::new(gx, gy0), Pos2::new(gx, gy1)],
                                Stroke::new(2.0, if r_resp.hovered() || r_resp.dragged() { ACCENT_CYAN } else { Color32::from_white_alpha(150) }),
                            );
                        }

                        if l_resp.drag_started() || r_resp.drag_started() {
                            state.selection = Selection::Clip(clip.id);
                            state.dragging_clip_snapshot = Some(state.project.clone());
                        }
                        if l_resp.dragged() {
                            let delta_us = secs_to_us((l_resp.drag_delta().x / px_per_sec) as f64);
                            let end_us = clip.timeline_end_us();
                            let new_start = (clip.timeline_start_us + delta_us)
                                .clamp(0, (end_us - 100_000).max(0));
                            let new_dur = (end_us - new_start).max(100_000);
                            state.project.timeline.trim_clip(clip.id, new_start, new_dur);
                            state.preview_dirty = true;
                        }
                        if r_resp.dragged() {
                            let delta_us = secs_to_us((r_resp.drag_delta().x / px_per_sec) as f64);
                            let new_dur = (clip.duration_us + delta_us).max(100_000);
                            state
                                .project
                                .timeline
                                .trim_clip(clip.id, clip.timeline_start_us, new_dur);
                            state.preview_dirty = true;
                        }
                        if l_resp.drag_stopped() || r_resp.drag_stopped() {
                            if let Some(before) = state.dragging_clip_snapshot.take() {
                                state.history.record("Trim Clip", &before);
                                state.mark_modified();
                            }
                        }
                    }

                    // Clip body interactions (inset slightly so edge trim handles take priority)
                    let body_hit = if clip_rect.width() > 28.0 && !state.blade_tool_active {
                        clip_rect.shrink2(Vec2::new(trim_w, 0.0))
                    } else {
                        clip_rect
                    };
                    let clip_resp = ui.interact(
                        body_hit,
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

                    // Drop VFX / Filter onto clip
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

                // --- Glowing Interactive Transition Junction Pill Badges ---
                for (left_id, right_id, junction_us) in track.adjacent_junctions() {
                    let jx = lane_rect.left() + us_to_secs(junction_us) as f32 * px_per_sec;
                    let jy = lane_rect.center().y;
                    let badge_rect = Rect::from_center_size(Pos2::new(jx, jy), Vec2::new(26.0, 20.0));

                    let existing = track.transition_between(left_id, right_id);
                    let is_selected = existing
                        .is_some_and(|t| state.selection == Selection::Transition(t.id));

                    let hover_text = existing
                        .map(|t| {
                            format!(
                                "{} ({:.2}s) — Click to edit",
                                t.kind.display_name(),
                                us_to_secs(t.duration_us)
                            )
                        })
                        .unwrap_or_else(|| {
                            "Click or drop a transition onto this cut".to_string()
                        });
                    let jresp = ui
                        .interact(
                            badge_rect,
                            ui.scope_id().with(("junction", left_id, right_id)),
                            Sense::click(),
                        )
                        .on_hover_text(hover_text);

                    if existing.is_some() {
                        // Outer cyan glow halo
                        ui.painter().rect_filled(
                            badge_rect.expand(3.0),
                            11.0,
                            Color32::from_rgba_unmultiplied(
                                0x00,
                                0xC4,
                                0xCC,
                                if is_selected || jresp.hovered() { 95 } else { 42 },
                            ),
                        );
                        ui.painter().rect(
                            badge_rect,
                            9.0,
                            if is_selected { ACCENT_CYAN } else { BG_PANEL },
                            Stroke::new(1.4, ACCENT_CYAN),
                            egui::StrokeKind::Inside,
                        );
                        draw_icon(
                            ui.painter(),
                            badge_rect.shrink2(Vec2::new(5.5, 4.0)),
                            IconKind::Transitions,
                            if is_selected {
                                Color32::from_rgb(0x09, 0x10, 0x12)
                            } else {
                                ACCENT_CYAN
                            },
                        );
                    } else {
                        ui.painter().rect(
                            badge_rect,
                            9.0,
                            if jresp.hovered() { BG_CARD } else { BG_BASE },
                            Stroke::new(1.0, if jresp.hovered() { ACCENT_CYAN } else { BORDER_LIGHT }),
                            egui::StrokeKind::Inside,
                        );
                        draw_icon(
                            ui.painter(),
                            badge_rect.shrink2(Vec2::new(7.0, 5.0)),
                            IconKind::Plus,
                            if jresp.hovered() { ACCENT_CYAN } else { TEXT_SECONDARY },
                        );
                    }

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

                    if pointer_released {
                        if let (Some(pos), Some(DragPayload::Transition(kind))) =
                            (pointer_pos, &state.drag_payload)
                        {
                            if badge_rect.expand(14.0).contains(pos) {
                                deferred_transition_drop = Some((track.id, left_id, right_id, *kind));
                            }
                        }
                    }
                }
            }

            // --- Sleek Glowing Playhead ---
            let playhead_x = ruler_rect.left() + us_to_secs(state.playhead_us) as f32 * px_per_sec;
            let bottom_y = ui.min_rect().bottom().max(tracks_top + 130.0);
            // Soft outer glow + crisp center shaft
            ui.painter().line_segment(
                [Pos2::new(playhead_x, ruler_rect.top() + 10.0), Pos2::new(playhead_x, bottom_y)],
                Stroke::new(4.0, Color32::from_rgba_unmultiplied(0x00, 0xC4, 0xCC, 45)),
            );
            ui.painter().line_segment(
                [Pos2::new(playhead_x, ruler_rect.top() + 8.0), Pos2::new(playhead_x, bottom_y)],
                Stroke::new(1.6, TEXT_PRIMARY),
            );
            // Inverted shield playhead cap
            let cap = vec![
                Pos2::new(playhead_x - 6.0, ruler_rect.top() + 1.0),
                Pos2::new(playhead_x + 6.0, ruler_rect.top() + 1.0),
                Pos2::new(playhead_x + 6.0, ruler_rect.top() + 9.0),
                Pos2::new(playhead_x, ruler_rect.top() + 15.0),
                Pos2::new(playhead_x - 6.0, ruler_rect.top() + 9.0),
            ];
            ui.painter()
                .add(Shape::convex_polygon(cap, ACCENT_CYAN, Stroke::new(1.0, TEXT_PRIMARY)));
        });

    // Apply deferred actions cleanly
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

    if pointer_released && state.drag_payload.is_some() {
        state.drag_payload = None;
    }
}

/// Renders crisp DAW / CapCut-style audio peak bars using max-pooling per bar bucket.
/// - `full_audio == true` (Audio tracks): dense center-mirrored bars around a 0 dB hairline.
/// - `full_audio == false` (Video clip audio strip): crisp bottom-anchored CapCut peak bars.
fn draw_audio_waveform(painter: &egui::Painter, rect: Rect, peaks: &[f32], full_audio: bool) {
    if rect.height() < 4.0 || rect.width() < 6.0 || peaks.is_empty() {
        return;
    }

    let bar_w = 2.0_f32;
    let gap = 1.0_f32;
    let pitch = bar_w + gap;
    let bar_count = ((rect.width() / pitch).floor() as usize).clamp(4, 320);

    if full_audio {
        // Subtle 0 dB centerline on audio tracks
        painter.line_segment(
            [Pos2::new(rect.left(), rect.center().y), Pos2::new(rect.right(), rect.center().y)],
            Stroke::new(0.6, Color32::from_white_alpha(26)),
        );
    }

    let mid_y = rect.center().y;
    let max_half = rect.height() * 0.47;

    for i in 0..bar_count {
        // Max-pool peak values falling inside this bar's time bucket
        let b0 = (i * peaks.len()) / bar_count;
        let b1 = (((i + 1) * peaks.len()) / bar_count).max(b0 + 1).min(peaks.len());
        let mut peak = 0.0_f32;
        for &p in &peaks[b0..b1] {
            if p > peak {
                peak = p;
            }
        }
        let amp = peak.clamp(0.05, 1.0);
        let x = rect.left() + i as f32 * pitch;
        if x + bar_w > rect.right() {
            break;
        }

        let bar_col = if full_audio {
            if amp > 0.78 {
                Color32::from_rgb(0x5A, 0xF5, 0xC8)
            } else if amp > 0.42 {
                Color32::from_rgb(0x2E, 0xCC, 0x9B)
            } else {
                Color32::from_rgb(0x21, 0x92, 0x72)
            }
        } else if amp > 0.78 {
            Color32::from_rgb(0x4C, 0xEA, 0xF2)
        } else if amp > 0.42 {
            Color32::from_rgb(0x00, 0xB8, 0xC4)
        } else {
            Color32::from_rgb(0x0A, 0x76, 0x82)
        };

        let bar_rect = if full_audio {
            let h = (amp * max_half).max(1.0);
            Rect::from_min_max(Pos2::new(x, mid_y - h), Pos2::new(x + bar_w, mid_y + h))
        } else {
            let h = (amp * rect.height()).max(1.5);
            Rect::from_min_max(
                Pos2::new(x, rect.bottom() - h),
                Pos2::new(x + bar_w, rect.bottom()),
            )
        };
        painter.rect_filled(bar_rect, 0.8, bar_col);
    }
}

fn draw_diamond(painter: &egui::Painter, center: Pos2, radius: f32, color: Color32) {
    painter.add(Shape::convex_polygon(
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
