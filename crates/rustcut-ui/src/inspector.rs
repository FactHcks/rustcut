use egui::{Color32, Pos2, RichText, ScrollArea, Stroke, Ui, Vec2};
use rustcut_core::{
    AnimatableProperty, BlendMode, CaptionAnimationStyle, ClipAnimationKind, ClipId, ClipKind,
    ColorGrade, EasingCurve, MaskShape, TextAlignment, TransitionId, TransitionKind, VelocityCurve,
};

use crate::state::{EditorState, Selection, TextInspectorTab, VideoInspectorTab};
use crate::theme::{
    ACCENT_CYAN, BG_CARD, BORDER_SUBTLE, DANGER_RED, KEYFRAME_GOLD, TEXT_PRIMARY, TEXT_SECONDARY,
};

pub fn draw_inspector_panel(ui: &mut Ui, state: &mut EditorState) {
    match state.selection {
        Selection::None => {
            ui.vertical_centered(|ui| {
                ui.add_space(24.0);
                ui.label(RichText::new("Inspector").strong().size(14.0).color(ACCENT_CYAN));
                ui.add_space(6.0);
                ui.label(
                    RichText::new("Select a clip or transition junction on the timeline to inspect and animate its properties.")
                        .size(12.0)
                        .color(TEXT_SECONDARY),
                );
            });
        }
        Selection::Transition(tr_id) => draw_transition_inspector(ui, state, tr_id),
        Selection::Clip(clip_id) => {
            let kind = state
                .project
                .timeline
                .find_clip(clip_id)
                .map(|(_, c)| c.kind);
            match kind {
                Some(ClipKind::Video | ClipKind::Image) => {
                    draw_video_inspector(ui, state, clip_id);
                }
                Some(ClipKind::Audio) => draw_audio_inspector(ui, state, clip_id),
                Some(ClipKind::Text | ClipKind::Sticker) => {
                    draw_text_inspector(ui, state, clip_id);
                }
                Some(ClipKind::Adjustment) => draw_adjustment_inspector(ui, state, clip_id),
                None => {
                    state.selection = Selection::None;
                }
            }
        }
    }
}

fn draw_transition_inspector(ui: &mut Ui, state: &mut EditorState, tr_id: TransitionId) {
    ui.label(RichText::new("Transition Inspector").strong().size(14.0).color(ACCENT_CYAN));
    ui.separator();

    let Some((_, tr)) = state.project.timeline.find_transition(tr_id) else {
        state.selection = Selection::None;
        return;
    };
    let mut kind = tr.kind;
    let mut dur_sec = rustcut_core::us_to_secs(tr.duration_us) as f32;
    let mut easing = tr.easing;
    let mut direction = tr.direction;
    let mut intensity = tr.intensity;
    let mut changed = false;

    ScrollArea::vertical().id_salt("tr_insp").show(ui, |ui| {
        ui.label(RichText::new("Effect").size(11.5).color(TEXT_SECONDARY));
        egui::ComboBox::from_id_salt("tr_kind_combo")
            .width(ui.available_width() - 8.0)
            .selected_text(format!("{} ({})", kind.display_name(), kind.category().label()))
            .show_ui(ui, |ui| {
                for k in TransitionKind::ALL {
                    if ui
                        .selectable_value(
                            &mut kind,
                            k,
                            format!("{} — {}", k.display_name(), k.category().label()),
                        )
                        .changed()
                    {
                        changed = true;
                    }
                }
            });

        ui.add_space(6.0);
        if ui
            .add(egui::Slider::new(&mut dur_sec, 0.1..=2.5).text("Duration (s)"))
            .changed()
        {
            changed = true;
        }

        if ui
            .add(egui::Slider::new(&mut intensity, 0.1..=2.0).text("Intensity"))
            .changed()
        {
            changed = true;
        }

        ui.add_space(4.0);
        ui.label(RichText::new("Easing Curve").size(11.5).color(TEXT_SECONDARY));
        egui::ComboBox::from_id_salt("tr_easing_combo")
            .selected_text(easing.label())
            .show_ui(ui, |ui| {
                for curve in [
                    EasingCurve::Linear,
                    EasingCurve::EaseIn,
                    EasingCurve::EaseOut,
                    EasingCurve::EaseInOut,
                    EasingCurve::CubicBezier {
                        x1: 0.2,
                        y1: 0.9,
                        x2: 0.3,
                        y2: 1.0,
                    },
                ] {
                    if ui
                        .selectable_value(&mut easing, curve, curve.label())
                        .changed()
                    {
                        changed = true;
                    }
                }
            });

        if let Some(labels) = kind.direction_labels() {
            ui.add_space(6.0);
            ui.label(RichText::new("Direction").size(11.5).color(TEXT_SECONDARY));
            ui.horizontal_wrapped(|ui| {
                for (i, lbl) in labels.iter().enumerate() {
                    let active = direction.round() as usize == i;
                    if ui
                        .add(
                            egui::Button::new(*lbl)
                                .fill(if active { ACCENT_CYAN } else { BG_CARD }),
                        )
                        .clicked()
                    {
                        direction = i as f32;
                        changed = true;
                    }
                }
            });
        }

        ui.add_space(12.0);
        if ui
            .add(egui::Button::new(RichText::new("Remove Transition").color(Color32::WHITE)).fill(DANGER_RED))
            .clicked()
        {
            state.delete_selected(false);
            return;
        }
    });

    if changed {
        if let Some((_, tr_mut)) = state.project.timeline.find_transition_mut(tr_id) {
            tr_mut.kind = kind;
            tr_mut.duration_us = rustcut_core::secs_to_us(dur_sec as f64);
            tr_mut.easing = easing;
            tr_mut.direction = direction;
            tr_mut.intensity = intensity;
        }
        state.mark_modified();
    }
}

fn draw_video_inspector(ui: &mut Ui, state: &mut EditorState, clip_id: ClipId) {
    ui.horizontal_wrapped(|ui| {
        for (tab, lbl) in [
            (VideoInspectorTab::Basic, "Basic"),
            (VideoInspectorTab::Mask, "Mask"),
            (VideoInspectorTab::Cutout, "Cutout"),
            (VideoInspectorTab::Speed, "Speed"),
            (VideoInspectorTab::Animation, "Animation"),
            (VideoInspectorTab::Color, "Color"),
        ] {
            let active = state.video_inspector_tab == tab;
            if ui
                .add(
                    egui::Button::new(
                        RichText::new(lbl)
                            .size(11.5)
                            .color(if active { Color32::BLACK } else { TEXT_PRIMARY }),
                    )
                    .fill(if active { ACCENT_CYAN } else { BG_CARD }),
                )
                .clicked()
            {
                state.video_inspector_tab = tab;
            }
        }
    });
    ui.separator();

    let playhead = state.playhead_us;
    let mut modified = false;

    ScrollArea::vertical().id_salt("video_insp_scroll").show(ui, |ui| {
        let Some((_, clip)) = state.project.timeline.find_clip_mut(clip_id) else {
            return;
        };
        let local_us = (playhead - clip.timeline_start_us).clamp(0, clip.duration_us);

        match state.video_inspector_tab {
            VideoInspectorTab::Basic => {
                ui.label(RichText::new("Transform").strong().color(ACCENT_CYAN));
                modified |= keyframe_slider(
                    ui,
                    "Pos X",
                    &mut clip.transform.position[0],
                    -1.0..=1.0,
                    AnimatableProperty::PositionX,
                    &mut clip.keyframes,
                    local_us,
                );
                modified |= keyframe_slider(
                    ui,
                    "Pos Y",
                    &mut clip.transform.position[1],
                    -1.0..=1.0,
                    AnimatableProperty::PositionY,
                    &mut clip.keyframes,
                    local_us,
                );
                modified |= keyframe_slider(
                    ui,
                    "Scale X",
                    &mut clip.transform.scale[0],
                    0.05..=4.0,
                    AnimatableProperty::ScaleX,
                    &mut clip.keyframes,
                    local_us,
                );
                modified |= keyframe_slider(
                    ui,
                    "Scale Y",
                    &mut clip.transform.scale[1],
                    0.05..=4.0,
                    AnimatableProperty::ScaleY,
                    &mut clip.keyframes,
                    local_us,
                );
                modified |= keyframe_slider(
                    ui,
                    "Rotate°",
                    &mut clip.transform.rotation_deg,
                    -360.0..=360.0,
                    AnimatableProperty::Rotation,
                    &mut clip.keyframes,
                    local_us,
                );
                modified |= keyframe_slider(
                    ui,
                    "Anchor X",
                    &mut clip.transform.anchor[0],
                    -0.5..=0.5,
                    AnimatableProperty::AnchorX,
                    &mut clip.keyframes,
                    local_us,
                );
                modified |= keyframe_slider(
                    ui,
                    "Anchor Y",
                    &mut clip.transform.anchor[1],
                    -0.5..=0.5,
                    AnimatableProperty::AnchorY,
                    &mut clip.keyframes,
                    local_us,
                );
                modified |= keyframe_slider(
                    ui,
                    "Opacity",
                    &mut clip.transform.opacity,
                    0.0..=1.0,
                    AnimatableProperty::Opacity,
                    &mut clip.keyframes,
                    local_us,
                );

                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label("2.5D Tilt:");
                    modified |= ui
                        .add(egui::DragValue::new(&mut clip.transform.tilt_deg[0]).speed(0.5).prefix("X:"))
                        .changed();
                    modified |= ui
                        .add(egui::DragValue::new(&mut clip.transform.tilt_deg[1]).speed(0.5).prefix("Y:"))
                        .changed();
                });

                ui.horizontal(|ui| {
                    modified |= ui.checkbox(&mut clip.transform.flip_x, "Flip H").changed();
                    modified |= ui.checkbox(&mut clip.transform.flip_y, "Flip V").changed();
                });

                ui.add_space(4.0);
                ui.label(RichText::new("Blend Mode").size(11.5).color(TEXT_SECONDARY));
                egui::ComboBox::from_id_salt("blend_mode_combo")
                    .selected_text(clip.transform.blend_mode.label())
                    .show_ui(ui, |ui| {
                        for m in BlendMode::ALL {
                            if ui
                                .selectable_value(&mut clip.transform.blend_mode, m, m.label())
                                .changed()
                            {
                                modified = true;
                            }
                        }
                    });
            }

            VideoInspectorTab::Mask => {
                ui.label(RichText::new("Clip Mask (GPU)").strong().color(ACCENT_CYAN));
                ui.horizontal_wrapped(|ui| {
                    for shape in MaskShape::ALL {
                        let active = clip.mask.shape == shape;
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(shape.label())
                                        .size(11.0)
                                        .color(if active { Color32::BLACK } else { TEXT_PRIMARY }),
                                )
                                .fill(if active { ACCENT_CYAN } else { BG_CARD }),
                            )
                            .clicked()
                        {
                            clip.mask.shape = shape;
                            modified = true;
                        }
                    }
                });
                if clip.mask.shape != MaskShape::None {
                    ui.add_space(6.0);
                    modified |= ui
                        .add(egui::Slider::new(&mut clip.mask.center[0], 0.0..=1.0).text("Center X"))
                        .changed();
                    modified |= ui
                        .add(egui::Slider::new(&mut clip.mask.center[1], 0.0..=1.0).text("Center Y"))
                        .changed();
                    modified |= ui
                        .add(egui::Slider::new(&mut clip.mask.size[0], 0.02..=1.0).text("Width"))
                        .changed();
                    modified |= ui
                        .add(egui::Slider::new(&mut clip.mask.size[1], 0.02..=1.0).text("Height"))
                        .changed();
                    modified |= ui
                        .add(egui::Slider::new(&mut clip.mask.rotation_deg, -180.0..=180.0).text("Rotate°"))
                        .changed();
                    modified |= ui
                        .add(egui::Slider::new(&mut clip.mask.feather, 0.0..=0.4).text("Feather"))
                        .changed();
                    modified |= ui.checkbox(&mut clip.mask.invert, "Invert Mask").changed();
                }
            }

            VideoInspectorTab::Cutout => {
                ui.label(RichText::new("Chroma Key & VFX Stack").strong().color(ACCENT_CYAN));
                let has_ck = clip
                    .vfx
                    .iter()
                    .any(|v| v.kind == rustcut_core::VfxKind::ChromaKey);
                if !has_ck && ui.button("+ Enable Chroma Key (Green/Blue Screen)").clicked() {
                    clip.vfx
                        .push(rustcut_core::VfxInstance::new(rustcut_core::VfxKind::ChromaKey));
                    modified = true;
                }

                let mut remove_idx = None;
                for (idx, vfx) in clip.vfx.iter_mut().enumerate() {
                    ui.separator();
                    ui.horizontal(|ui| {
                        modified |= ui.checkbox(&mut vfx.enabled, vfx.kind.label()).changed();
                        if ui.small_button("✕").clicked() {
                            remove_idx = Some(idx);
                        }
                    });
                    if vfx.kind == rustcut_core::VfxKind::ChromaKey {
                        ui.horizontal(|ui| {
                            if ui.small_button("Green").clicked() {
                                vfx.chroma_key.key_color = [0.0, 0.85, 0.15];
                                modified = true;
                            }
                            if ui.small_button("Blue").clicked() {
                                vfx.chroma_key.key_color = [0.05, 0.25, 0.9];
                                modified = true;
                            }
                            modified |= ui
                                .color_edit_button_rgb(&mut vfx.chroma_key.key_color)
                                .changed();
                        });
                        modified |= ui
                            .add(egui::Slider::new(&mut vfx.chroma_key.similarity, 0.01..=0.8).text("Similarity"))
                            .changed();
                        modified |= ui
                            .add(egui::Slider::new(&mut vfx.chroma_key.smoothness, 0.01..=0.5).text("Smoothness"))
                            .changed();
                        modified |= ui
                            .add(egui::Slider::new(&mut vfx.chroma_key.spill_suppression, 0.0..=1.0).text("Spill Suppr."))
                            .changed();
                    } else {
                        modified |= ui
                            .add(egui::Slider::new(&mut vfx.intensity, 0.0..=1.0).text("Intensity"))
                            .changed();
                        modified |= ui
                            .add(egui::Slider::new(&mut vfx.param_a, 0.0..=1.0).text("Param"))
                            .changed();
                    }
                }
                if let Some(i) = remove_idx {
                    clip.vfx.remove(i);
                    modified = true;
                }
            }

            VideoInspectorTab::Speed => {
                ui.label(RichText::new("Standard Speed").strong().color(ACCENT_CYAN));
                modified |= ui
                    .add(
                        egui::Slider::new(&mut clip.speed.rate, 0.1..=100.0)
                            .logarithmic(true)
                            .suffix("x")
                            .text("Rate"),
                    )
                    .changed();
                modified |= ui
                    .checkbox(&mut clip.speed.pitch_preserve, "Keep Audio Pitch")
                    .changed();
                modified |= ui
                    .checkbox(&mut clip.reversed, "Reverse Playback")
                    .changed();
                if let Some(frozen_us) = clip.freeze_frame_source_us {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!(
                                "❄ Frozen @ {:.2}s",
                                rustcut_core::us_to_secs(frozen_us)
                            ))
                            .color(ACCENT_CYAN),
                        );
                        if ui.small_button("Unfreeze").clicked() {
                            clip.freeze_frame_source_us = None;
                            modified = true;
                        }
                    });
                }

                ui.separator();
                ui.label(RichText::new("CapCut Velocity Curves").strong().color(ACCENT_CYAN));
                let presets = [
                    VelocityCurve::None,
                    VelocityCurve::Montage,
                    VelocityCurve::Hero,
                    VelocityCurve::Bullet,
                    VelocityCurve::JumpCut,
                    VelocityCurve::FlashIn,
                    VelocityCurve::FlashOut,
                ];
                ui.horizontal_wrapped(|ui| {
                    for p in presets {
                        let active = clip.speed.curve.label() == p.label();
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(p.label())
                                        .size(11.0)
                                        .color(if active { Color32::BLACK } else { TEXT_PRIMARY }),
                                )
                                .fill(if active { ACCENT_CYAN } else { BG_CARD }),
                            )
                            .clicked()
                        {
                            clip.speed.curve = p;
                            modified = true;
                        }
                    }
                });

                // Interactive Velocity Curve Visualization Graph
                ui.add_space(6.0);
                let (graph_rect, _) = ui.allocate_exact_size(
                    Vec2::new(ui.available_width() - 8.0, 72.0),
                    egui::Sense::hover(),
                );
                ui.painter().rect_filled(graph_rect, 4.0, BG_CARD);
                ui.painter().rect_stroke(
                    graph_rect,
                    4.0,
                    Stroke::new(1.0, BORDER_SUBTLE),
                    egui::StrokeKind::Inside,
                );
                let samples = 48;
                let mut prev: Option<Pos2> = None;
                for i in 0..=samples {
                    let u = i as f32 / samples as f32;
                    let spd = clip.speed.curve.speed_at(u);
                    let norm_y = ((spd - 0.1) / 5.5).clamp(0.0, 1.0);
                    let pt = Pos2::new(
                        graph_rect.left() + u * graph_rect.width(),
                        graph_rect.bottom() - 6.0 - norm_y * (graph_rect.height() - 12.0),
                    );
                    if let Some(p0) = prev {
                        ui.painter()
                            .line_segment([p0, pt], Stroke::new(2.0, ACCENT_CYAN));
                    }
                    prev = Some(pt);
                }
            }

            VideoInspectorTab::Animation => {
                ui.label(RichText::new("In / Out / Combo Animations").strong().color(ACCENT_CYAN));
                modified |= draw_anim_slot(ui, "In", &mut clip.animations.anim_in);
                ui.separator();
                modified |= draw_anim_slot(ui, "Out", &mut clip.animations.anim_out);
                ui.separator();
                modified |= draw_anim_slot(ui, "Combo", &mut clip.animations.combo);
            }

            VideoInspectorTab::Color => {
                modified |= draw_color_grade_controls(ui, &mut clip.color_grade);
            }
        }
    });

    if modified {
        state.mark_modified();
    }
}

fn draw_audio_inspector(ui: &mut Ui, state: &mut EditorState, clip_id: ClipId) {
    ui.label(RichText::new("Audio > Basic / Fade").strong().size(14.0).color(ACCENT_CYAN));
    ui.separator();
    let playhead = state.playhead_us;
    let mut modified = false;

    if let Some((_, clip)) = state.project.timeline.find_clip_mut(clip_id) {
        let local_us = (playhead - clip.timeline_start_us).clamp(0, clip.duration_us);
        modified |= keyframe_slider(
            ui,
            "Volume (dB)",
            &mut clip.audio.volume_db,
            -60.0..=18.0,
            AnimatableProperty::Volume,
            &mut clip.keyframes,
            local_us,
        );
        modified |= ui.checkbox(&mut clip.audio.muted, "Mute Clip").changed();
        modified |= ui
            .add(egui::Slider::new(&mut clip.audio.pan, -1.0..=1.0).text("Pan"))
            .changed();

        ui.separator();
        let mut fade_in = rustcut_core::us_to_secs(clip.audio.fade_in_us) as f32;
        let mut fade_out = rustcut_core::us_to_secs(clip.audio.fade_out_us) as f32;
        if ui
            .add(egui::Slider::new(&mut fade_in, 0.0..=4.0).text("Fade In (s)"))
            .changed()
        {
            clip.audio.fade_in_us = rustcut_core::secs_to_us(fade_in as f64);
            modified = true;
        }
        if ui
            .add(egui::Slider::new(&mut fade_out, 0.0..=4.0).text("Fade Out (s)"))
            .changed()
        {
            clip.audio.fade_out_us = rustcut_core::secs_to_us(fade_out as f64);
            modified = true;
        }
    }

    if modified {
        state.mark_modified();
    }
}

fn draw_text_inspector(ui: &mut Ui, state: &mut EditorState, clip_id: ClipId) {
    ui.horizontal(|ui| {
        for (tab, lbl) in [
            (TextInspectorTab::Style, "Style"),
            (TextInspectorTab::Bubble, "Bubble"),
            (TextInspectorTab::Animation, "Animation"),
        ] {
            let active = state.text_inspector_tab == tab;
            if ui
                .add(
                    egui::Button::new(
                        RichText::new(lbl)
                            .size(11.5)
                            .color(if active { Color32::BLACK } else { TEXT_PRIMARY }),
                    )
                    .fill(if active { ACCENT_CYAN } else { BG_CARD }),
                )
                .clicked()
            {
                state.text_inspector_tab = tab;
            }
        }
    });
    ui.separator();

    let mut modified = false;
    ScrollArea::vertical().id_salt("text_insp").show(ui, |ui| {
        let Some((_, clip)) = state.project.timeline.find_clip_mut(clip_id) else {
            return;
        };
        let Some(ts) = clip.text.as_mut() else {
            return;
        };

        match state.text_inspector_tab {
            TextInspectorTab::Style => {
                ui.label(RichText::new("Text Content").size(11.5).color(TEXT_SECONDARY));
                modified |= ui
                    .add(
                        egui::TextEdit::multiline(&mut ts.content)
                            .desired_rows(3)
                            .desired_width(f32::INFINITY),
                    )
                    .changed();
                modified |= ui
                    .add(egui::Slider::new(&mut ts.font_size, 14.0..=120.0).text("Font Size"))
                    .changed();
                ui.horizontal(|ui| {
                    ui.label("Fill:");
                    modified |= ui
                        .color_edit_button_rgba_unmultiplied(&mut ts.color)
                        .changed();
                    ui.label("Stroke:");
                    modified |= ui
                        .color_edit_button_rgba_unmultiplied(&mut ts.stroke_color)
                        .changed();
                });
                modified |= ui
                    .add(egui::Slider::new(&mut ts.stroke_width, 0.0..=8.0).text("Stroke W"))
                    .changed();
                ui.horizontal(|ui| {
                    ui.label("Align:");
                    for (al, lbl) in [
                        (TextAlignment::Left, "L"),
                        (TextAlignment::Center, "C"),
                        (TextAlignment::Right, "R"),
                    ] {
                        if ui.selectable_value(&mut ts.alignment, al, lbl).changed() {
                            modified = true;
                        }
                    }
                });
                modified |= ui.checkbox(&mut ts.glow_enabled, "Neon Glow").changed();
            }
            TextInspectorTab::Bubble => {
                modified |= ui.checkbox(&mut ts.bubble_enabled, "Enable Text Bubble").changed();
                ui.horizontal(|ui| {
                    ui.label("Bubble Color:");
                    modified |= ui
                        .color_edit_button_rgba_unmultiplied(&mut ts.bubble_color)
                        .changed();
                });
                modified |= ui
                    .add(egui::Slider::new(&mut ts.bubble_radius, 0.0..=24.0).text("Radius"))
                    .changed();
            }
            TextInspectorTab::Animation => {
                ui.label(RichText::new("Caption Animation").size(11.5).color(TEXT_SECONDARY));
                egui::ComboBox::from_id_salt("text_cap_anim")
                    .selected_text(ts.caption_style.label())
                    .show_ui(ui, |ui| {
                        for st in CaptionAnimationStyle::ALL {
                            if ui
                                .selectable_value(&mut ts.caption_style, st, st.label())
                                .changed()
                            {
                                modified = true;
                            }
                        }
                    });
                ui.separator();
                modified |= draw_anim_slot(ui, "In", &mut clip.animations.anim_in);
                modified |= draw_anim_slot(ui, "Out", &mut clip.animations.anim_out);
            }
        }
    });

    if modified {
        state.mark_modified();
    }
}

fn draw_adjustment_inspector(ui: &mut Ui, state: &mut EditorState, clip_id: ClipId) {
    ui.label(RichText::new("Adjustment Layer").strong().size(14.0).color(ACCENT_CYAN));
    ui.separator();
    let mut modified = false;
    ScrollArea::vertical().id_salt("adj_insp").show(ui, |ui| {
        if let Some((_, clip)) = state.project.timeline.find_clip_mut(clip_id) {
            modified |= ui
                .add(egui::Slider::new(&mut clip.transform.opacity, 0.0..=1.0).text("Strength"))
                .changed();
            ui.separator();
            modified |= draw_color_grade_controls(ui, &mut clip.color_grade);
        }
    });
    if modified {
        state.mark_modified();
    }
}

fn draw_color_grade_controls(ui: &mut Ui, g: &mut ColorGrade) -> bool {
    let mut m = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new("Color Grading").strong().color(ACCENT_CYAN));
        if ui.small_button("Reset").clicked() {
            *g = ColorGrade::default();
            m = true;
        }
    });
    m |= ui.add(egui::Slider::new(&mut g.exposure, -1.0..=1.0).text("Exposure")).changed();
    m |= ui.add(egui::Slider::new(&mut g.contrast, -1.0..=1.0).text("Contrast")).changed();
    m |= ui.add(egui::Slider::new(&mut g.highlights, -1.0..=1.0).text("Highlights")).changed();
    m |= ui.add(egui::Slider::new(&mut g.shadows, -1.0..=1.0).text("Shadows")).changed();
    m |= ui.add(egui::Slider::new(&mut g.whites, -1.0..=1.0).text("Whites")).changed();
    m |= ui.add(egui::Slider::new(&mut g.blacks, -1.0..=1.0).text("Blacks")).changed();
    m |= ui.add(egui::Slider::new(&mut g.temp, -1.0..=1.0).text("Temp")).changed();
    m |= ui.add(egui::Slider::new(&mut g.tint, -1.0..=1.0).text("Tint")).changed();
    m |= ui.add(egui::Slider::new(&mut g.saturation, -1.0..=1.0).text("Saturation")).changed();
    m |= ui.add(egui::Slider::new(&mut g.vibrance, -1.0..=1.0).text("Vibrance")).changed();
    m |= ui.add(egui::Slider::new(&mut g.sharpen, 0.0..=1.0).text("Sharpen")).changed();
    m |= ui.add(egui::Slider::new(&mut g.vignette, 0.0..=1.0).text("Vignette")).changed();
    m |= ui.add(egui::Slider::new(&mut g.film_grain, 0.0..=1.0).text("Film Grain")).changed();
    if g.lut_path.is_some() {
        m |= ui
            .add(egui::Slider::new(&mut g.lut_intensity, 0.0..=1.0).text("3D LUT"))
            .changed();
    }
    m
}

fn draw_anim_slot(
    ui: &mut Ui,
    label: &str,
    slot: &mut rustcut_core::ClipAnimationSlot,
) -> bool {
    let mut m = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).strong());
        egui::ComboBox::from_id_salt(("anim_slot", label))
            .selected_text(slot.kind.label())
            .show_ui(ui, |ui| {
                for k in ClipAnimationKind::ALL {
                    if ui.selectable_value(&mut slot.kind, k, k.label()).changed() {
                        m = true;
                    }
                }
            });
    });
    if slot.kind != ClipAnimationKind::None {
        let mut dur = rustcut_core::us_to_secs(slot.duration_us) as f32;
        if ui
            .add(egui::Slider::new(&mut dur, 0.1..=3.0).text("Dur (s)"))
            .changed()
        {
            slot.duration_us = rustcut_core::secs_to_us(dur as f64);
            m = true;
        }
    }
    m
}

/// Property slider paired with CapCut-style Keyframe Diamond (`◆`) toggle button.
fn keyframe_slider(
    ui: &mut Ui,
    label: &str,
    val: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    prop: AnimatableProperty,
    keyframes: &mut rustcut_core::KeyframeMap,
    local_us: rustcut_core::TimeUs,
) -> bool {
    let mut changed = false;
    let has_kf = keyframes.has_keyframe_near(&prop, local_us);
    ui.horizontal(|ui| {
        let diamond_color = if has_kf { KEYFRAME_GOLD } else { TEXT_SECONDARY };
        if ui
            .add(
                egui::Button::new(RichText::new("◆").size(12.0).color(diamond_color))
                    .frame(false),
            )
            .on_hover_text(if has_kf {
                "Remove keyframe at playhead"
            } else {
                "Add keyframe at playhead"
            })
            .clicked()
        {
            keyframes.toggle(prop.clone(), local_us, *val, EasingCurve::EaseInOut);
            changed = true;
        }

        if ui.add(egui::Slider::new(val, range).text(label)).changed() {
            if has_kf {
                keyframes.set(prop, local_us, *val, EasingCurve::EaseInOut);
            }
            changed = true;
        }
    });
    changed
}
