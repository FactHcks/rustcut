use egui::{Color32, ColorImage, Pos2, Rect, RichText, Sense, Stroke, TextureOptions, Ui, Vec2};
use rustcut_core::{
    format_timecode, frame_duration_us, AnimatableProperty, ClipKind, EasingCurve,
};

use crate::icons::{draw_icon, IconKind};
use crate::state::{EditorState, Selection, ViewportZoom};
use crate::theme::{
    ACCENT_CYAN, ACCENT_CYAN_HOVER, BG_CARD, BG_CINEMA, BG_PANEL, BORDER_LIGHT, BORDER_SUBTLE,
    TEXT_PRIMARY, TEXT_SECONDARY,
};
use crate::widgets::icon_only_button;

/// Deep dark cinema preview stage with generous breathing room, soft drop shadow,
/// sleek bounding-box transform gizmo, and a floating pill transport bar underneath.
pub fn draw_viewport_panel(ui: &mut Ui, state: &mut EditorState) {
    // Configure async decoder scrub/prefetch hints before rendering
    state.media_decoder.scrub_fast_mode = !state.is_playing && ui.input(|i| i.pointer.any_down());
    state.media_decoder.prefetch_mode = state.is_playing;
    refresh_preview_texture(ui.ctx(), state);

    let full = ui.max_rect();
    let transport_bar_h = 46.0;
    let stage_rect = Rect::from_min_max(
        full.min,
        Pos2::new(full.right(), (full.bottom() - transport_bar_h).max(full.top() + 120.0)),
    );
    let transport_zone = Rect::from_min_max(
        Pos2::new(full.left(), stage_rect.bottom()),
        full.max,
    );

    // Cinema stage backdrop
    ui.painter().rect_filled(stage_rect, 8.0, BG_CINEMA);
    ui.painter().rect_stroke(
        stage_rect,
        8.0,
        Stroke::new(1.0, BORDER_SUBTLE),
        egui::StrokeKind::Inside,
    );

    // Compute fitted preview canvas rect with generous cinema padding
    let aspect = state.project.aspect_ratio.ratio_f32();
    let pad = 28.0;
    let avail_w = (stage_rect.width() - pad * 2.0).max(80.0);
    let avail_h = (stage_rect.height() - pad * 2.0).max(80.0);
    let (fit_w, fit_h) = if avail_w / avail_h > aspect {
        (avail_h * aspect, avail_h)
    } else {
        (avail_w, avail_w / aspect)
    };
    let zoom_mul = state.viewport_zoom.scale().unwrap_or(1.0);
    let draw_w = (fit_w * zoom_mul).min(stage_rect.width() - 12.0);
    let draw_h = (fit_h * zoom_mul).min(stage_rect.height() - 12.0);
    let preview_rect = Rect::from_center_size(stage_rect.center(), Vec2::new(draw_w, draw_h));

    // Multi-layered cinema drop shadow behind video frame
    for (expand, alpha) in [(16.0, 26), (9.0, 46), (4.0, 72)] {
        ui.painter().rect_filled(
            preview_rect.expand(expand).translate(Vec2::new(0.0, 4.0)),
            6.0,
            Color32::from_black_alpha(alpha),
        );
    }

    if let Some(tex) = &state.preview_texture {
        ui.painter().image(
            tex.id(),
            preview_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    } else {
        ui.painter().rect_filled(preview_rect, 2.0, BG_PANEL);
        ui.painter().text(
            preview_rect.center(),
            egui::Align2::CENTER_CENTER,
            "No GPU Preview",
            egui::FontId::proportional(13.0),
            TEXT_SECONDARY,
        );
    }

    ui.painter().rect_stroke(
        preview_rect,
        1.0,
        Stroke::new(1.0, BORDER_LIGHT.linear_multiply(0.55)),
        egui::StrokeKind::Outside,
    );

    if state.show_gizmo {
        draw_transform_gizmo(ui, state, preview_rect);
    }

    if state.show_rgb_scopes {
        draw_rgb_scopes_hud(ui, state, stage_rect);
    }

    // Subtle non-blocking decode status pill when seeking deep inside a multi-GB file
    if state.media_decoder.is_decoding() {
        let pill = Rect::from_min_size(
            stage_rect.min + Vec2::new(10.0, 10.0),
            Vec2::new(82.0, 20.0),
        );
        ui.painter()
            .rect_filled(pill, 10.0, Color32::from_rgba_unmultiplied(16, 18, 24, 205));
        ui.painter()
            .rect_stroke(pill, 10.0, Stroke::new(1.0, ACCENT_CYAN), egui::StrokeKind::Inside);
        ui.painter().text(
            pill.center(),
            egui::Align2::CENTER_CENTER,
            "Decoding…",
            egui::FontId::proportional(10.0),
            ACCENT_CYAN,
        );
    }

    // --- Floating Pill Transport Bar ---
    draw_floating_transport_bar(ui, state, transport_zone);
}

fn draw_floating_transport_bar(ui: &mut Ui, state: &mut EditorState, zone: Rect) {
    let pill_w = (zone.width() - 16.0).clamp(440.0, 720.0);
    let pill_h = 34.0;
    let pill_rect = Rect::from_center_size(zone.center(), Vec2::new(pill_w, pill_h));

    // Soft drop shadow + elevated floating pill surface
    ui.painter().rect_filled(
        pill_rect.expand(2.0).translate(Vec2::new(0.0, 2.0)),
        18.0,
        Color32::from_black_alpha(90),
    );
    ui.painter().rect(
        pill_rect,
        17.0,
        BG_PANEL,
        Stroke::new(1.0, BORDER_LIGHT),
        egui::StrokeKind::Inside,
    );

    // 1. Left inside pill: Timecode readout
    let tc_rect = Rect::from_min_max(
        Pos2::new(pill_rect.left() + 14.0, pill_rect.top()),
        Pos2::new(pill_rect.left() + 190.0, pill_rect.bottom()),
    );
    let mut tc_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(tc_rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    let cur_tc = format_timecode(state.playhead_us, state.project.timeline.fps);
    let dur_tc = format_timecode(state.project.timeline.duration_us(), state.project.timeline.fps);
    tc_ui.label(RichText::new(cur_tc).monospace().strong().size(11.5).color(ACCENT_CYAN));
    tc_ui.label(RichText::new(format!("/ {dur_tc}")).monospace().size(11.0).color(TEXT_SECONDARY));

    // 2. Dead-Center inside pill: SkipStart, StepBack, Circular Cyan Play/Pause, StepForward
    let controls_w = 136.0;
    let controls_rect = Rect::from_center_size(pill_rect.center(), Vec2::new(controls_w, pill_h));
    let mut ctl_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(controls_rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    ctl_ui.spacing_mut().item_spacing.x = 6.0;
    let frame_us = frame_duration_us(state.project.timeline.fps);

    if icon_only_button(&mut ctl_ui, IconKind::SkipStart, 24.0, false, ACCENT_CYAN, "Jump to Start").clicked() {
        state.seek_to(0);
    }
    if icon_only_button(&mut ctl_ui, IconKind::StepBack, 24.0, false, ACCENT_CYAN, "Previous Frame (Left)").clicked() {
        state.pause_playback();
        state.seek_to((state.playhead_us - frame_us).max(0));
    }

    // Prominent circular Play / Pause button
    let (play_r, play_resp) = ctl_ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
    let play_bg = if play_resp.hovered() {
        ACCENT_CYAN_HOVER
    } else {
        ACCENT_CYAN
    };
    ctl_ui.painter().circle_filled(
        play_r.center(),
        14.0,
        Color32::from_rgba_unmultiplied(0, 196, 204, if play_resp.hovered() { 64 } else { 32 }),
    );
    ctl_ui.painter().circle_filled(play_r.center(), 12.5, play_bg);
    draw_icon(
        ctl_ui.painter(),
        play_r.shrink(7.0),
        if state.is_playing { IconKind::Pause } else { IconKind::Play },
        Color32::from_rgb(0x09, 0x10, 0x12),
    );
    if play_resp
        .on_hover_text("Play / Pause (Space)  •  J / K / L Shuttle")
        .clicked()
    {
        state.toggle_play();
    }

    if icon_only_button(&mut ctl_ui, IconKind::StepForward, 24.0, false, ACCENT_CYAN, "Next Frame (Right)").clicked() {
        state.pause_playback();
        let max_t = state.project.timeline.duration_us();
        state.seek_to((state.playhead_us + frame_us).min(max_t));
    }

    if state.is_playing && (state.shuttle_speed - 1.0).abs() > 0.05 {
        ctl_ui.label(
            RichText::new(format!("{:.0}x", state.shuttle_speed))
                .strong()
                .size(10.5)
                .color(ACCENT_CYAN),
        );
    }

    // 3. Right inside pill: Master Volume + Mute, Zoom-to-Fit, Gizmo, Scopes
    let right_rect = Rect::from_min_max(
        Pos2::new(pill_rect.right() - 245.0, pill_rect.top()),
        Pos2::new(pill_rect.right() - 10.0, pill_rect.bottom()),
    );
    let mut r_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(right_rect)
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    r_ui.spacing_mut().item_spacing.x = 5.0;

    if icon_only_button(
        &mut r_ui,
        IconKind::Scopes,
        24.0,
        state.show_rgb_scopes,
        ACCENT_CYAN,
        "Toggle RGB Histogram Scopes",
    )
    .clicked()
    {
        state.show_rgb_scopes = !state.show_rgb_scopes;
        state.preview_dirty = true;
    }

    if icon_only_button(
        &mut r_ui,
        IconKind::Gizmo,
        24.0,
        state.show_gizmo,
        ACCENT_CYAN,
        "Toggle Transform Gizmo Overlay",
    )
    .clicked()
    {
        state.show_gizmo = !state.show_gizmo;
    }

    egui::ComboBox::from_id_salt("viewport_zoom")
        .width(50.0)
        .selected_text(RichText::new(state.viewport_zoom.label()).size(10.5))
        .show_ui(&mut r_ui, |ui| {
            for z in ViewportZoom::ALL {
                ui.selectable_value(&mut state.viewport_zoom, z, z.label());
            }
        });

    // Sleek compact master volume pill slider
    let (vr, vresp) = r_ui.allocate_exact_size(Vec2::new(52.0, 18.0), Sense::click_and_drag());
    if vresp.clicked() || vresp.dragged() {
        if let Some(pos) = vresp.interact_pointer_pos() {
            let v = ((pos.x - vr.left()) / vr.width()).clamp(0.0, 1.0);
            state.master_volume = v;
            state.master_muted = v <= 0.005;
            state.audio_player.set_master_volume(v);
            state.audio_player.set_muted(state.master_muted);
        }
    }
    let vy = vr.center().y;
    let display_vol = if state.master_muted { 0.0 } else { state.master_volume };
    r_ui.painter().rect_filled(
        Rect::from_min_max(Pos2::new(vr.left(), vy - 2.0), Pos2::new(vr.right(), vy + 2.0)),
        2.0,
        BG_CARD,
    );
    r_ui.painter().rect_filled(
        Rect::from_min_max(
            Pos2::new(vr.left(), vy - 2.0),
            Pos2::new(vr.left() + display_vol * vr.width(), vy + 2.0),
        ),
        2.0,
        ACCENT_CYAN,
    );
    r_ui.painter().circle_filled(
        Pos2::new(vr.left() + display_vol * vr.width(), vy),
        4.0,
        TEXT_PRIMARY,
    );
    let _ = vresp.on_hover_text(format!("Preview Volume: {:.0}%", display_vol * 100.0));

    if icon_only_button(
        &mut r_ui,
        if state.master_muted { IconKind::SpeakerMuted } else { IconKind::Speaker },
        22.0,
        state.master_muted,
        crate::theme::ACCENT_CORAL,
        if state.master_muted { "Unmute Preview Audio" } else { "Mute Preview Audio" },
    )
    .clicked()
    {
        state.master_muted = !state.master_muted;
        state.audio_player.set_muted(state.master_muted);
    }
}

fn refresh_preview_texture(ctx: &egui::Context, state: &mut EditorState) {
    if !state.preview_dirty && state.last_preview_time_us == state.playhead_us {
        return;
    }
    let Some(engine) = state.render_engine.as_mut() else {
        return;
    };

    let (pw, ph) = state.project.preview_dimensions();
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
    let edge_mids = [
        rot(0.0, -half_h),
        rot(half_w, 0.0),
        rot(0.0, half_h),
        rot(-half_w, 0.0),
    ];
    let rot_stem_base = edge_mids[0];
    let rot_handle = rot(0.0, -half_h - 18.0);

    // Body drag (move + center snap guides)
    let body_rect = Rect::from_center_size(center, Vec2::new(half_w * 2.0, half_h * 2.0))
        .intersect(preview_rect.expand(30.0));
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

    // Corner uniform scale handles
    for (i, corner) in corners.iter().enumerate() {
        let hrect = Rect::from_center_size(*corner, Vec2::splat(13.0));
        let hresp = ui.interact(hrect, ui.scope_id().with(("gizmo_scale", clip_id, i)), Sense::drag());
        if hresp.drag_started() {
            state.gizmo_drag_snapshot = Some(state.project.clone());
        }
        if hresp.dragged() {
            if let Some(pos) = hresp.interact_pointer_pos() {
                let sx = ((pos.x - center.x).abs() / (preview_rect.width() * 0.5).max(1.0)).clamp(0.05, 5.0);
                let sy = ((pos.y - center.y).abs() / (preview_rect.height() * 0.5).max(1.0)).clamp(0.05, 5.0);
                let uniform = 0.5 * (sx + sy);
                if let Some((_, c)) = state.project.timeline.find_clip_mut(clip_id) {
                    c.transform.scale = [uniform, uniform];
                }
                state.preview_dirty = true;
            }
        }
        if hresp.drag_stopped() {
            if let Some(before) = state.gizmo_drag_snapshot.take() {
                state.history.record("Scale Clip Transform", &before);
                state.mark_modified();
            }
        }
    }

    // Edge non-uniform resize handles (top/right/bottom/left)
    for (i, edge) in edge_mids.iter().enumerate() {
        let erect = Rect::from_center_size(*edge, Vec2::splat(11.0));
        let eresp = ui.interact(erect, ui.scope_id().with(("gizmo_edge", clip_id, i)), Sense::drag());
        if eresp.drag_started() {
            state.gizmo_drag_snapshot = Some(state.project.clone());
        }
        if eresp.dragged() {
            if let Some(pos) = eresp.interact_pointer_pos() {
                if let Some((_, c)) = state.project.timeline.find_clip_mut(clip_id) {
                    if i == 1 || i == 3 {
                        c.transform.scale[0] =
                            ((pos.x - center.x).abs() / (preview_rect.width() * 0.5).max(1.0)).clamp(0.05, 5.0);
                    } else {
                        c.transform.scale[1] =
                            ((pos.y - center.y).abs() / (preview_rect.height() * 0.5).max(1.0)).clamp(0.05, 5.0);
                    }
                }
                state.preview_dirty = true;
            }
        }
        if eresp.drag_stopped() {
            if let Some(before) = state.gizmo_drag_snapshot.take() {
                state.history.record("Resize Clip Transform", &before);
                state.mark_modified();
            }
        }
    }

    // Rotation stem handle
    let rrect = Rect::from_center_size(rot_handle, Vec2::splat(15.0));
    let rresp = ui.interact(rrect, ui.scope_id().with(("gizmo_rot", clip_id)), Sense::drag());
    if rresp.drag_started() {
        state.gizmo_drag_snapshot = Some(state.project.clone());
    }
    if rresp.dragged() {
        if let Some(pos) = rresp.interact_pointer_pos() {
            let v = pos - center;
            let deg = v.y.atan2(v.x).to_degrees() + 90.0;
            if let Some((_, c)) = state.project.timeline.find_clip_mut(clip_id) {
                c.transform.rotation_deg = [0.0_f32, 90.0, 180.0, -90.0, -180.0]
                    .into_iter()
                    .find(|&a| (deg - a).abs() < 3.0)
                    .unwrap_or(deg);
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

    // Paint sleek thin gizmo frame, crisp square corner handles, and subtle pill edge handles
    let painter = ui.painter_at(preview_rect.expand(26.0));
    if state.gizmo_snap_x {
        painter.line_segment(
            [
                Pos2::new(preview_rect.center().x, preview_rect.top()),
                Pos2::new(preview_rect.center().x, preview_rect.bottom()),
            ],
            Stroke::new(1.0, ACCENT_CYAN),
        );
    }
    if state.gizmo_snap_y {
        painter.line_segment(
            [
                Pos2::new(preview_rect.left(), preview_rect.center().y),
                Pos2::new(preview_rect.right(), preview_rect.center().y),
            ],
            Stroke::new(1.0, ACCENT_CYAN),
        );
    }

    let line_col = Color32::from_rgba_unmultiplied(0x00, 0xD8, 0xE2, 200);
    for i in 0..4 {
        painter.line_segment([corners[i], corners[(i + 1) % 4]], Stroke::new(1.2, line_col));
    }
    for c_pt in corners {
        let r = Rect::from_center_size(c_pt, Vec2::splat(7.0));
        painter.rect_filled(r, 1.5, TEXT_PRIMARY);
        painter.rect_stroke(r, 1.5, Stroke::new(1.2, ACCENT_CYAN), egui::StrokeKind::Outside);
    }
    for (i, e_pt) in edge_mids.iter().enumerate() {
        let sz = if i % 2 == 0 { Vec2::new(12.0, 4.0) } else { Vec2::new(4.0, 12.0) };
        let r = Rect::from_center_size(*e_pt, sz);
        painter.rect_filled(r, 2.0, TEXT_PRIMARY);
        painter.rect_stroke(r, 2.0, Stroke::new(1.0, BG_CARD), egui::StrokeKind::Outside);
    }
    painter.line_segment([rot_stem_base, rot_handle], Stroke::new(1.2, line_col));
    painter.circle_filled(rot_handle, 4.5, BG_PANEL);
    painter.circle_stroke(rot_handle, 4.5, Stroke::new(1.5, ACCENT_CYAN));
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

fn draw_rgb_scopes_hud(ui: &Ui, state: &EditorState, stage_rect: Rect) {
    let hud_w = 160.0_f32.min(stage_rect.width() * 0.42);
    let hud_h = 72.0;
    let rect = Rect::from_min_size(
        Pos2::new(stage_rect.right() - hud_w - 10.0, stage_rect.top() + 10.0),
        Vec2::new(hud_w, hud_h),
    );
    let p = ui.painter();
    p.rect_filled(rect, 7.0, Color32::from_rgba_unmultiplied(16, 16, 22, 224));
    p.rect_stroke(rect, 7.0, Stroke::new(1.0, BORDER_LIGHT), egui::StrokeKind::Inside);
    p.text(
        rect.min + Vec2::new(8.0, 5.0),
        egui::Align2::LEFT_TOP,
        "RGB SCOPE",
        egui::FontId::monospace(9.0),
        TEXT_SECONDARY,
    );

    let plot = Rect::from_min_max(
        Pos2::new(rect.left() + 6.0, rect.top() + 18.0),
        Pos2::new(rect.right() - 6.0, rect.bottom() - 6.0),
    );
    let (rh, gh, bh) = &state.rgb_histogram;
    for (bins, col) in [
        (rh, Color32::from_rgba_unmultiplied(255, 77, 109, 195)),
        (gh, Color32::from_rgba_unmultiplied(58, 226, 138, 195)),
        (bh, Color32::from_rgba_unmultiplied(0, 196, 204, 195)),
    ] {
        let mut prev: Option<Pos2> = None;
        for (i, &v) in bins.iter().enumerate() {
            let x = plot.left() + (i as f32 / 63.0) * plot.width();
            let y = plot.bottom() - v * plot.height();
            let pt = Pos2::new(x, y);
            if let Some(p0) = prev {
                p.line_segment([p0, pt], Stroke::new(1.3, col));
            }
            prev = Some(pt);
        }
    }
}
