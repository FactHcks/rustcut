use egui::{Color32, ColorImage, Pos2, Rect, RichText, Sense, Stroke, TextureOptions, Ui, Vec2};
use rustcut_core::{
    format_timecode, frame_duration_us, AnimatableProperty, ClipKind, EasingCurve,
};

use crate::state::{EditorState, Selection};
use crate::theme::{ACCENT_CYAN, BG_CANVAS, BG_CARD, BORDER_SUBTLE, TEXT_PRIMARY, TEXT_SECONDARY};

pub fn draw_viewport_panel(ui: &mut Ui, state: &mut EditorState) {
    // Refresh GPU preview frame if playhead or edits changed
    refresh_preview_texture(ui.ctx(), state);

    let avail = ui.available_size();
    let transport_h = 40.0;
    let canvas_h = (avail.y - transport_h - 6.0).max(120.0);

    // Dark preview viewport area
    let (viewport_rect, _) =
        ui.allocate_exact_size(Vec2::new(avail.x, canvas_h), Sense::hover());
    ui.painter().rect_filled(viewport_rect, 4.0, BG_CANVAS);

    // Fit preview rect matching project AspectRatio inside viewport_rect with 12px margin
    let aspect = state.project.aspect_ratio.ratio_f32();
    let max_w = (viewport_rect.width() - 24.0).max(64.0);
    let max_h = (viewport_rect.height() - 24.0).max(64.0);
    let (draw_w, draw_h) = if max_w / max_h > aspect {
        (max_h * aspect, max_h)
    } else {
        (max_w, max_w / aspect)
    };
    let preview_rect = Rect::from_center_size(viewport_rect.center(), Vec2::new(draw_w, draw_h));

    if let Some(tex) = &state.preview_texture {
        ui.painter().image(
            tex.id(),
            preview_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    } else {
        ui.painter()
            .rect_filled(preview_rect, 2.0, Color32::from_rgb(0x12, 0x12, 0x15));
        ui.painter().text(
            preview_rect.center(),
            egui::Align2::CENTER_CENTER,
            "No GPU Preview",
            egui::FontId::proportional(14.0),
            TEXT_SECONDARY,
        );
    }

    ui.painter().rect_stroke(
        preview_rect,
        0.0,
        Stroke::new(1.0, BORDER_SUBTLE),
        egui::StrokeKind::Outside,
    );

    // Interactive Bounding-Box Transform Gizmo for the currently selected visual clip
    draw_transform_gizmo(ui, state, preview_rect);

    // Optional Live RGB Histogram / Color Scopes HUD
    if state.show_rgb_scopes {
        draw_rgb_scopes_hud(ui, state, preview_rect);
    }

    ui.add_space(4.0);

    // CapCut-style Transport Bar
    ui.horizontal_centered(|ui| {
        let cur_tc = format_timecode(state.playhead_us, state.project.timeline.fps);
        let dur_tc = format_timecode(state.project.timeline.duration_us(), state.project.timeline.fps);

        ui.label(
            RichText::new(cur_tc)
                .monospace()
                .strong()
                .color(ACCENT_CYAN),
        );
        ui.label(RichText::new(format!("/ {dur_tc}")).monospace().color(TEXT_SECONDARY));

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let scopes_on = state.show_rgb_scopes;
            if ui
                .add(
                    egui::Button::new(
                        RichText::new("📊 Scopes")
                            .size(11.0)
                            .color(if scopes_on { Color32::BLACK } else { TEXT_PRIMARY }),
                    )
                    .fill(if scopes_on { ACCENT_CYAN } else { BG_CARD }),
                )
                .on_hover_text("Toggle Live RGB Histogram Scopes HUD")
                .clicked()
            {
                state.show_rgb_scopes = !scopes_on;
                state.preview_dirty = true;
            }
        });

        ui.with_layout(egui::Layout::centered_and_justified(egui::Direction::LeftToRight), |ui| {
            ui.horizontal(|ui| {
                let frame_us = frame_duration_us(state.project.timeline.fps);
                if ui.button("⏮").on_hover_text("Jump to Start").clicked() {
                    state.playhead_us = 0;
                    state.preview_dirty = true;
                }
                if ui.button("◀|").on_hover_text("Previous Frame (Left)").clicked() {
                    state.playhead_us = (state.playhead_us - frame_us).max(0);
                    state.is_playing = false;
                    state.preview_dirty = true;
                }

                let play_lbl = if state.is_playing { " ⏸ " } else { " ▶ " };
                if ui
                    .add(
                        egui::Button::new(RichText::new(play_lbl).strong().color(ACCENT_CYAN))
                            .fill(BG_CARD),
                    )
                    .on_hover_text("Play / Pause (Space)  •  J/K/L Shuttle")
                    .clicked()
                {
                    state.is_playing = !state.is_playing;
                    state.shuttle_speed = 1.0;
                    state.last_frame_time = None;
                }

                if ui.button("|▶").on_hover_text("Next Frame (Right)").clicked() {
                    let max_t = state.project.timeline.duration_us();
                    state.playhead_us = (state.playhead_us + frame_us).min(max_t);
                    state.is_playing = false;
                    state.preview_dirty = true;
                }

                if state.is_playing && (state.shuttle_speed - 1.0).abs() > 0.05 {
                    ui.label(
                        RichText::new(format!("{:.1}x", state.shuttle_speed))
                            .strong()
                            .color(ACCENT_CYAN),
                    );
                }
            });
        });
    });
}

fn refresh_preview_texture(ctx: &egui::Context, state: &mut EditorState) {
    if !state.preview_dirty && state.last_preview_time_us == state.playhead_us {
        return;
    }
    let Some(engine) = state.render_engine.as_mut() else {
        return;
    };

    let (pw, ph) = state.project.preview_dimensions();
    // Cap interactive preview dimensions to keep real-time UI scrubbing crisp
    let scale = (960.0 / pw.max(ph) as f32).min(1.0);
    let w = ((pw as f32 * scale) as u32).max(64) & !1;
    let h = ((ph as f32 * scale) as u32).max(64) & !1;

    if let Ok(frame) =
        engine.render_project_frame(&state.project, state.playhead_us, w, h, &mut state.media_decoder)
    {
        if state.show_rgb_scopes {
            state.rgb_histogram = compute_rgb_histogram(&frame.data);
        }
        let image = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &frame.data);
        match &mut state.preview_texture {
            Some(handle) => handle.set(image, TextureOptions::LINEAR),
            None => {
                state.preview_texture =
                    Some(ctx.load_texture("rustcut_preview", image, TextureOptions::LINEAR));
            }
        }
        state.preview_dirty = false;
        state.last_preview_time_us = state.playhead_us;
    }
}

fn draw_transform_gizmo(ui: &mut Ui, state: &mut EditorState, preview_rect: Rect) {
    let Selection::Clip(clip_id) = state.selection else {
        return;
    };
    let Some((_, clip)) = state.project.timeline.find_clip(clip_id) else {
        return;
    };
    if matches!(clip.kind, ClipKind::Audio | ClipKind::Adjustment)
        || !clip.contains_time(state.playhead_us)
    {
        return;
    }

    let tf = clip.evaluate_transform(state.playhead_us);
    let center = Pos2::new(
        preview_rect.center().x + tf.position[0] * preview_rect.width(),
        preview_rect.center().y + tf.position[1] * preview_rect.height(),
    );
    let half_w = preview_rect.width() * 0.5 * tf.scale[0].abs().clamp(0.05, 4.0);
    let half_h = preview_rect.height() * 0.5 * tf.scale[1].abs().clamp(0.05, 4.0);
    let rad = tf.rotation_deg.to_radians();
    let (sin_r, cos_r) = rad.sin_cos();

    let rot = |dx: f32, dy: f32| -> Pos2 {
        Pos2::new(
            center.x + dx * cos_r - dy * sin_r,
            center.y + dx * sin_r + dy * cos_r,
        )
    };

    let corners = [
        rot(-half_w, -half_h),
        rot(half_w, -half_h),
        rot(half_w, half_h),
        rot(-half_w, half_h),
    ];
    let rot_stem_base = rot(0.0, -half_h);
    let rot_handle = rot(0.0, -half_h - 22.0);

    // Interactive body drag (move with center snap guides)
    let body_rect = Rect::from_center_size(center, Vec2::new(half_w * 2.0, half_h * 2.0))
        .intersect(preview_rect.expand(40.0));
    let body_resp = ui.interact(body_rect, ui.scope_id().with(("gizmo_move", clip_id)), Sense::drag());

    if body_resp.drag_started() {
        state.gizmo_drag_snapshot = Some(state.project.clone());
    }
    if body_resp.dragged() {
        let d = body_resp.drag_delta();
        let dx_norm = d.x / preview_rect.width().max(1.0);
        let dy_norm = d.y / preview_rect.height().max(1.0);
        if let Some((_, c)) = state.project.timeline.find_clip_mut(clip_id) {
            let mut nx = c.transform.position[0] + dx_norm;
            let mut ny = c.transform.position[1] + dy_norm;
            // Center snap guides within 2% of frame
            state.gizmo_snap_x = nx.abs() < 0.02;
            state.gizmo_snap_y = ny.abs() < 0.02;
            if state.gizmo_snap_x {
                nx = 0.0;
            }
            if state.gizmo_snap_y {
                ny = 0.0;
            }
            c.transform.position = [nx, ny];
            let local = (state.playhead_us - c.timeline_start_us).clamp(0, c.duration_us);
            if c.keyframes.has_keyframe_near(&AnimatableProperty::PositionX, local) {
                c.keyframes.set(AnimatableProperty::PositionX, local, nx, EasingCurve::EaseInOut);
            }
            if c.keyframes.has_keyframe_near(&AnimatableProperty::PositionY, local) {
                c.keyframes.set(AnimatableProperty::PositionY, local, ny, EasingCurve::EaseInOut);
            }
        }
        state.preview_dirty = true;
    }
    if body_resp.drag_stopped() {
        state.gizmo_snap_x = false;
        state.gizmo_snap_y = false;
        if let Some(before) = state.gizmo_drag_snapshot.take() {
            state.history.record("Move Clip Transform", &before);
            state.mark_modified();
        }
    }

    // Corner scale handles
    let mut scaled_now = false;
    for (i, corner) in corners.iter().enumerate() {
        let hrect = Rect::from_center_size(*corner, Vec2::splat(14.0));
        let hresp = ui.interact(hrect, ui.scope_id().with(("gizmo_scale", clip_id, i)), Sense::drag());
        if hresp.drag_started() {
            state.gizmo_drag_snapshot = Some(state.project.clone());
        }
        if hresp.dragged() {
            if let Some(pos) = hresp.interact_pointer_pos() {
                let dist_x = (pos.x - center.x).abs();
                let dist_y = (pos.y - center.y).abs();
                let sx = (dist_x / (preview_rect.width() * 0.5).max(1.0)).clamp(0.05, 5.0);
                let sy = (dist_y / (preview_rect.height() * 0.5).max(1.0)).clamp(0.05, 5.0);
                let uniform = 0.5 * (sx + sy);
                if let Some((_, c)) = state.project.timeline.find_clip_mut(clip_id) {
                    c.transform.scale = [uniform, uniform];
                }
                scaled_now = true;
            }
        }
        if hresp.drag_stopped() {
            if let Some(before) = state.gizmo_drag_snapshot.take() {
                state.history.record("Scale Clip Transform", &before);
                state.mark_modified();
            }
        }
    }
    if scaled_now {
        state.preview_dirty = true;
    }

    // Rotation handle
    let rrect = Rect::from_center_size(rot_handle, Vec2::splat(16.0));
    let rresp = ui.interact(rrect, ui.scope_id().with(("gizmo_rot", clip_id)), Sense::drag());
    if rresp.drag_started() {
        state.gizmo_drag_snapshot = Some(state.project.clone());
    }
    if rresp.dragged() {
        if let Some(pos) = rresp.interact_pointer_pos() {
            let v = pos - center;
            let deg = v.y.atan2(v.x).to_degrees() + 90.0;
            if let Some((_, c)) = state.project.timeline.find_clip_mut(clip_id) {
                // Snap near 0 / 90 / 180 / -90
                let snapped = [0.0_f32, 90.0, 180.0, -90.0, -180.0]
                    .into_iter()
                    .find(|&a| (deg - a).abs() < 3.0)
                    .unwrap_or(deg);
                c.transform.rotation_deg = snapped;
            }
            state.preview_dirty = true;
        }
    }
    if rresp.drag_stopped() {
        if let Some(before) = state.gizmo_drag_snapshot.take() {
            state.history.record("Rotate Clip Transform", &before);
            state.mark_modified();
        }
    }

    // Paint bounding box + handles + center snap guides
    let painter = ui.painter_at(preview_rect.expand(30.0));
    if state.gizmo_snap_x {
        painter.line_segment(
            [
                Pos2::new(preview_rect.center().x, preview_rect.top()),
                Pos2::new(preview_rect.center().x, preview_rect.bottom()),
            ],
            Stroke::new(1.2, ACCENT_CYAN),
        );
    }
    if state.gizmo_snap_y {
        painter.line_segment(
            [
                Pos2::new(preview_rect.left(), preview_rect.center().y),
                Pos2::new(preview_rect.right(), preview_rect.center().y),
            ],
            Stroke::new(1.2, ACCENT_CYAN),
        );
    }

    for i in 0..4 {
        painter.line_segment(
            [corners[i], corners[(i + 1) % 4]],
            Stroke::new(1.5, ACCENT_CYAN),
        );
    }
    for c in corners {
        painter.circle_filled(c, 4.5, TEXT_PRIMARY);
        painter.circle_stroke(c, 4.5, Stroke::new(1.5, ACCENT_CYAN));
    }
    painter.line_segment([rot_stem_base, rot_handle], Stroke::new(1.5, ACCENT_CYAN));
    painter.circle_filled(rot_handle, 5.0, ACCENT_CYAN);
}

fn compute_rgb_histogram(rgba: &[u8]) -> ([f32; 64], [f32; 64], [f32; 64]) {
    let mut r = [0u32; 64];
    let mut g = [0u32; 64];
    let mut b = [0u32; 64];
    for px in rgba.chunks_exact(4).step_by(4) {
        r[(px[0] as usize) >> 2] += 1;
        g[(px[1] as usize) >> 2] += 1;
        b[(px[2] as usize) >> 2] += 1;
    }
    let max_v = r
        .iter()
        .chain(g.iter())
        .chain(b.iter())
        .copied()
        .max()
        .unwrap_or(1)
        .max(1) as f32;
    let mut rf = [0.0; 64];
    let mut gf = [0.0; 64];
    let mut bf = [0.0; 64];
    for i in 0..64 {
        rf[i] = (r[i] as f32 / max_v).sqrt();
        gf[i] = (g[i] as f32 / max_v).sqrt();
        bf[i] = (b[i] as f32 / max_v).sqrt();
    }
    (rf, gf, bf)
}

fn draw_rgb_scopes_hud(ui: &Ui, state: &EditorState, preview_rect: Rect) {
    let hud_w = 152.0_f32.min(preview_rect.width() * 0.45);
    let hud_h = 68.0;
    let rect = Rect::from_min_size(
        Pos2::new(preview_rect.right() - hud_w - 8.0, preview_rect.top() + 8.0),
        Vec2::new(hud_w, hud_h),
    );
    let p = ui.painter();
    p.rect_filled(rect, 5.0, Color32::from_rgba_unmultiplied(14, 14, 18, 215));
    p.rect_stroke(
        rect,
        5.0,
        Stroke::new(1.0, BORDER_SUBTLE),
        egui::StrokeKind::Inside,
    );
    p.text(
        rect.min + Vec2::new(6.0, 3.0),
        egui::Align2::LEFT_TOP,
        "RGB SCOPE",
        egui::FontId::monospace(9.0),
        TEXT_SECONDARY,
    );

    let plot = Rect::from_min_max(
        Pos2::new(rect.left() + 4.0, rect.top() + 16.0),
        Pos2::new(rect.right() - 4.0, rect.bottom() - 4.0),
    );
    let (rh, gh, bh) = &state.rgb_histogram;
    for (bins, col) in [
        (rh, Color32::from_rgba_unmultiplied(245, 72, 84, 180)),
        (gh, Color32::from_rgba_unmultiplied(72, 230, 128, 180)),
        (bh, Color32::from_rgba_unmultiplied(64, 188, 255, 180)),
    ] {
        let mut prev: Option<Pos2> = None;
        for (i, &v) in bins.iter().enumerate() {
            let x = plot.left() + (i as f32 / 63.0) * plot.width();
            let y = plot.bottom() - v * plot.height();
            let pt = Pos2::new(x, y);
            if let Some(p0) = prev {
                p.line_segment([p0, pt], Stroke::new(1.2, col));
            }
            prev = Some(pt);
        }
    }
}
