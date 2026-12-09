use egui::{Color32, Pos2, Rect, RichText, ScrollArea, Sense, Stroke, Ui, Vec2};
use rustcut_core::{
    AnimatableProperty, BlendMode, CaptionAnimationStyle, ClipAnimationKind, ClipId, ClipKind,
    ColorGrade, EasingCurve, MaskShape, TextAlignment, TransitionId, TransitionKind, VelocityCurve,
};

use crate::state::{EditorState, Selection, TextInspectorTab, VideoInspectorTab};
use crate::theme::{
    ACCENT_CORAL, ACCENT_CYAN, ACCENT_CYAN_SOFT, BG_CARD, BG_INPUT, BORDER_SUBTLE, TEXT_MUTED,
    TEXT_PRIMARY, TEXT_SECONDARY,
};
use crate::widgets::{pill_scrubber, studio_card};

pub fn draw_inspector_panel(ui: &mut Ui, state: &mut EditorState) {
    match state.selection {
        Selection::None => {
            ui.vertical_centered(|ui| {
                ui.add_space(40.0);
                ui.label(RichText::new("Inspector").strong().size(14.0).color(TEXT_PRIMARY));
                ui.add_space(6.0);
                ui.label(
                    RichText::new("Select a clip or transition junction\nto edit parameters and keyframes.")
                        .size(11.5)
                        .color(TEXT_MUTED),
                );
            });
        }
        Selection::Transition(tr_id) => draw_transition_inspector(ui, state, tr_id),
        Selection::Clip(clip_id) => {
            let clip_meta = state
                .project
                .timeline
                .find_clip(clip_id)
                .map(|(_, c)| (c.kind, c.name.clone(), c.duration_us));
            if let Some((kind, name, dur_us)) = clip_meta {
                draw_clip_header_pill(ui, kind, &name, dur_us);
                match kind {
                    ClipKind::Video | ClipKind::Image => {
                        draw_video_inspector(ui, state, clip_id);
                    }
                    ClipKind::Audio => draw_audio_inspector(ui, state, clip_id),
                    ClipKind::Text | ClipKind::Sticker => {
                        draw_text_inspector(ui, state, clip_id);
                    }
                    ClipKind::Adjustment => draw_adjustment_inspector(ui, state, clip_id),
                }
            } else {
                state.selection = Selection::None;
            }
        }
    }
}

fn draw_clip_header_pill(ui: &mut Ui, kind: ClipKind, name: &str, dur_us: rustcut_core::TimeUs) {
    let (badge, col) = match kind {
        ClipKind::Video => ("VIDEO", ACCENT_CYAN),
        ClipKind::Image => ("IMAGE", Color32::from_rgb(0x52, 0x9E, 0xFF)),
        ClipKind::Audio => ("AUDIO", Color32::from_rgb(0x2E, 0xCC, 0x9B)),
        ClipKind::Text | ClipKind::Sticker => ("TEXT", Color32::from_rgb(0xF5, 0x9E, 0x3F)),
        ClipKind::Adjustment => ("ADJUST", Color32::from_rgb(0xB4, 0x7A, 0xF5)),
    };
    egui::Frame::new()
        .fill(BG_CARD)
        .stroke(Stroke::new(1.0, BORDER_SUBTLE))
        .corner_radius(7.0)
        .inner_margin(egui::Margin::symmetric(8, 5))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                egui::Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 38))
                    .corner_radius(4.0)
                    .inner_margin(egui::Margin::symmetric(5, 1))
                    .show(ui, |ui| {
                        ui.label(RichText::new(badge).strong().size(9.5).color(col));
                    });
                ui.add(
                    egui::Label::new(RichText::new(name).strong().size(11.5).color(TEXT_PRIMARY))
                        .truncate(),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("{:.2}s", rustcut_core::us_to_secs(dur_us)))
                            .monospace()
                            .size(10.5)
                            .color(TEXT_SECONDARY),
                    );
                });
            });
        });
    ui.add_space(4.0);
}

/// Sleek single-row CapCut-style underline tab bar.
fn draw_underline_tabs<T: Copy + PartialEq>(
    ui: &mut Ui,
    current: &mut T,
    tabs: &[(T, &str)],
) {
    let total_w = ui.available_width();
    let tab_w = (total_w / tabs.len().max(1) as f32).max(38.0);
    let (row_rect, _) = ui.allocate_exact_size(Vec2::new(total_w, 28.0), Sense::hover());

    // Bottom subtle hairline
    ui.painter().line_segment(
        [row_rect.left_bottom(), row_rect.right_bottom()],
        Stroke::new(1.0, BORDER_SUBTLE),
    );

    for (i, (val, lbl)) in tabs.iter().enumerate() {
        let active = *current == *val;
        let rect = Rect::from_min_size(
            Pos2::new(row_rect.left() + i as f32 * tab_w, row_rect.top()),
            Vec2::new(tab_w, row_rect.height()),
        );
        let resp = ui.interact(rect, ui.scope_id().with(("insp_tab", i)), Sense::click());
        let col = if active {
            ACCENT_CYAN
        } else if resp.hovered() {
            TEXT_PRIMARY
        } else {
            TEXT_SECONDARY
        };
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            *lbl,
            egui::FontId::proportional(11.0),
            col,
        );
        if active {
            let line = Rect::from_min_max(
                Pos2::new(rect.left() + 6.0, rect.bottom() - 2.0),
                Pos2::new(rect.right() - 6.0, rect.bottom()),
            );
            ui.painter().rect_filled(line, 1.0, ACCENT_CYAN);
        }
        if resp.clicked() {
            *current = *val;
        }
    }
    ui.add_space(8.0);
}

fn draw_transition_inspector(ui: &mut Ui, state: &mut EditorState, tr_id: TransitionId) {
    ui.label(RichText::new("Transition").strong().size(13.5).color(TEXT_PRIMARY));
    ui.add_space(6.0);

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
        studio_card(ui, "tr_settings", "Transition Effect", true, |ui| {
            ui.label(RichText::new("Shader Preset").size(11.0).color(TEXT_SECONDARY));
            egui::ComboBox::from_id_salt("tr_kind_combo")
                .width(ui.available_width())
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
            changed |= pill_scrubber(ui, "Duration", &mut dur_sec, 0.1..=2.5, 0.5, "s", None);
            changed |= pill_scrubber(ui, "Intensity", &mut intensity, 0.1..=2.0, 1.0, "", None);

            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Curve").size(11.5).color(TEXT_SECONDARY));
                egui::ComboBox::from_id_salt("tr_easing_combo")
                    .width(ui.available_width())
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
            });

            if let Some(labels) = kind.direction_labels() {
                ui.add_space(6.0);
                ui.label(RichText::new("Direction").size(11.0).color(TEXT_SECONDARY));
                ui.horizontal_wrapped(|ui| {
                    for (i, lbl) in labels.iter().enumerate() {
                        let active = direction.round() as usize == i;
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(*lbl)
                                        .size(11.0)
                                        .color(if active { ACCENT_CYAN } else { TEXT_PRIMARY }),
                                )
                                .fill(if active { ACCENT_CYAN_SOFT } else { BG_INPUT })
                                .stroke(Stroke::new(
                                    1.0,
                                    if active { ACCENT_CYAN } else { BORDER_SUBTLE },
                                )),
                            )
                            .clicked()
                        {
                            direction = i as f32;
                            changed = true;
                        }
                    }
                });
            }
        });

        if ui
            .add_sized(
                [ui.available_width(), 28.0],
                egui::Button::new(RichText::new("Remove Transition").color(Color32::WHITE))
                    .fill(ACCENT_CORAL)
                    .corner_radius(6.0),
            )
            .clicked()
        {
            state.delete_selected(false);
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
    draw_underline_tabs(
        ui,
        &mut state.video_inspector_tab,
        &[
            (VideoInspectorTab::Basic, "Basic"),
            (VideoInspectorTab::Mask, "Mask"),
            (VideoInspectorTab::Cutout, "VFX"),
            (VideoInspectorTab::Speed, "Speed"),
            (VideoInspectorTab::Animation, "Anim"),
            (VideoInspectorTab::Color, "Color"),
        ],
    );

    let playhead = state.playhead_us;
    let mut modified = false;

    ScrollArea::vertical().id_salt("video_insp_scroll").show(ui, |ui| {
        let Some((_, clip)) = state.project.timeline.find_clip_mut(clip_id) else {
            return;
        };
        let local_us = (playhead - clip.timeline_start_us).clamp(0, clip.duration_us);

        match state.video_inspector_tab {
            VideoInspectorTab::Basic => {
                studio_card(ui, "vid_transform", "Transform", true, |ui| {
                    modified |= pill_scrubber(
                        ui,
                        "Pos X",
                        &mut clip.transform.position[0],
                        -1.0..=1.0,
                        0.0,
                        "",
                        Some((AnimatableProperty::PositionX, &mut clip.keyframes, local_us)),
                    );
                    modified |= pill_scrubber(
                        ui,
                        "Pos Y",
                        &mut clip.transform.position[1],
                        -1.0..=1.0,
                        0.0,
                        "",
                        Some((AnimatableProperty::PositionY, &mut clip.keyframes, local_us)),
                    );
                    modified |= pill_scrubber(
                        ui,
                        "Scale X",
                        &mut clip.transform.scale[0],
                        0.05..=4.0,
                        1.0,
                        "x",
                        Some((AnimatableProperty::ScaleX, &mut clip.keyframes, local_us)),
                    );
                    modified |= pill_scrubber(
                        ui,
                        "Scale Y",
                        &mut clip.transform.scale[1],
                        0.05..=4.0,
                        1.0,
                        "x",
                        Some((AnimatableProperty::ScaleY, &mut clip.keyframes, local_us)),
                    );
                    modified |= pill_scrubber(
                        ui,
                        "Rotate",
                        &mut clip.transform.rotation_deg,
                        -360.0..=360.0,
                        0.0,
                        "°",
                        Some((AnimatableProperty::Rotation, &mut clip.keyframes, local_us)),
                    );
                    modified |= pill_scrubber(
                        ui,
                        "Anchor X",
                        &mut clip.transform.anchor[0],
                        -0.5..=0.5,
                        0.0,
                        "",
                        Some((AnimatableProperty::AnchorX, &mut clip.keyframes, local_us)),
                    );
                    modified |= pill_scrubber(
                        ui,
                        "Anchor Y",
                        &mut clip.transform.anchor[1],
                        -0.5..=0.5,
                        0.0,
                        "",
                        Some((AnimatableProperty::AnchorY, &mut clip.keyframes, local_us)),
                    );
                    ui.add_space(4.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(RichText::new("Reset Transform").size(10.5))
                                    .fill(BG_INPUT)
                                    .corner_radius(5.0),
                            )
                            .clicked()
                        {
                            clip.transform.position = [0.0, 0.0];
                            clip.transform.scale = [1.0, 1.0];
                            clip.transform.rotation_deg = 0.0;
                            clip.transform.anchor = [0.0, 0.0];
                            modified = true;
                        }
                    });
                });

                studio_card(ui, "vid_opacity_blend", "Opacity & Blend", true, |ui| {
                    modified |= pill_scrubber(
                        ui,
                        "Opacity",
                        &mut clip.transform.opacity,
                        0.0..=1.0,
                        1.0,
                        "",
                        Some((AnimatableProperty::Opacity, &mut clip.keyframes, local_us)),
                    );
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Blend Mode").size(11.5).color(TEXT_SECONDARY));
                        egui::ComboBox::from_id_salt("blend_mode_combo")
                            .width(ui.available_width())
                            .selected_text(clip.transform.blend_mode.label())
                            .show_ui(ui, |ui| {
                                for m in BlendMode::ALL {
                                    if ui
                                        .selectable_value(
                                            &mut clip.transform.blend_mode,
                                            m,
                                            m.label(),
                                        )
                                        .changed()
                                    {
                                        modified = true;
                                    }
                                }
                            });
                    });
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        modified |= ui.checkbox(&mut clip.transform.flip_x, "Flip Horizontal").changed();
                        modified |= ui.checkbox(&mut clip.transform.flip_y, "Flip Vertical").changed();
                    });
                });

                studio_card(ui, "vid_25d", "2.5D Perspective", false, |ui| {
                    modified |= pill_scrubber(
                        ui,
                        "Tilt X",
                        &mut clip.transform.tilt_deg[0],
                        -60.0..=60.0,
                        0.0,
                        "°",
                        None,
                    );
                    modified |= pill_scrubber(
                        ui,
                        "Tilt Y",
                        &mut clip.transform.tilt_deg[1],
                        -60.0..=60.0,
                        0.0,
                        "°",
                        None,
                    );
                });
            }

            VideoInspectorTab::Mask => {
                studio_card(ui, "vid_mask", "GPU Clip Mask", true, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(5.0, 5.0);
                        for shape in MaskShape::ALL {
                            let active = clip.mask.shape == shape;
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(shape.label())
                                            .size(11.0)
                                            .color(if active { ACCENT_CYAN } else { TEXT_PRIMARY }),
                                    )
                                    .fill(if active { ACCENT_CYAN_SOFT } else { BG_INPUT })
                                    .stroke(Stroke::new(
                                        1.0,
                                        if active { ACCENT_CYAN } else { BORDER_SUBTLE },
                                    )),
                                )
                                .clicked()
                            {
                                clip.mask.shape = shape;
                                modified = true;
                            }
                        }
                    });
                    if clip.mask.shape != MaskShape::None {
                        ui.add_space(8.0);
                        modified |= pill_scrubber(ui, "Center X", &mut clip.mask.center[0], 0.0..=1.0, 0.5, "", None);
                        modified |= pill_scrubber(ui, "Center Y", &mut clip.mask.center[1], 0.0..=1.0, 0.5, "", None);
                        modified |= pill_scrubber(ui, "Width", &mut clip.mask.size[0], 0.02..=1.0, 0.35, "", None);
                        modified |= pill_scrubber(ui, "Height", &mut clip.mask.size[1], 0.02..=1.0, 0.35, "", None);
                        modified |= pill_scrubber(ui, "Rotate", &mut clip.mask.rotation_deg, -180.0..=180.0, 0.0, "°", None);
                        modified |= pill_scrubber(ui, "Feather", &mut clip.mask.feather, 0.0..=0.4, 0.04, "", None);
                        ui.add_space(4.0);
                        modified |= ui.checkbox(&mut clip.mask.invert, "Invert Mask").changed();
                    }
                });
            }

            VideoInspectorTab::Cutout => {
                studio_card(ui, "vid_vfx_stack", "Chroma Key & VFX Stack", true, |ui| {
                    let has_ck = clip
                        .vfx
                        .iter()
                        .any(|v| v.kind == rustcut_core::VfxKind::ChromaKey);
                    if !has_ck
                        && ui
                            .add_sized(
                                [ui.available_width(), 28.0],
                                egui::Button::new(
                                    RichText::new("+ Enable Chroma Key").color(ACCENT_CYAN),
                                )
                                .fill(ACCENT_CYAN_SOFT)
                                .stroke(Stroke::new(1.0, ACCENT_CYAN)),
                            )
                            .clicked()
                    {
                        clip.vfx
                            .push(rustcut_core::VfxInstance::new(rustcut_core::VfxKind::ChromaKey));
                        modified = true;
                    }

                    if clip.vfx.is_empty() {
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new("Drag or click effects from the FX drawer to stack GPU shaders.")
                                .size(11.0)
                                .color(TEXT_MUTED),
                        );
                    }

                    let mut remove_idx = None;
                    for (idx, vfx) in clip.vfx.iter_mut().enumerate() {
                        ui.add_space(6.0);
                        ui.separator();
                        ui.horizontal(|ui| {
                            modified |= ui.checkbox(&mut vfx.enabled, RichText::new(vfx.kind.label()).strong()).changed();
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.small_button("×").clicked() {
                                    remove_idx = Some(idx);
                                }
                            });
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
                            modified |= pill_scrubber(ui, "Similar", &mut vfx.chroma_key.similarity, 0.01..=0.8, 0.35, "", None);
                            modified |= pill_scrubber(ui, "Smooth", &mut vfx.chroma_key.smoothness, 0.01..=0.5, 0.12, "", None);
                            modified |= pill_scrubber(ui, "Spill", &mut vfx.chroma_key.spill_suppression, 0.0..=1.0, 0.5, "", None);
                        } else {
                            modified |= pill_scrubber(ui, "Intensity", &mut vfx.intensity, 0.0..=1.0, 0.5, "", None);
                            modified |= pill_scrubber(ui, "Param", &mut vfx.param_a, 0.0..=1.0, 0.5, "", None);
                        }
                    }
                    if let Some(i) = remove_idx {
                        clip.vfx.remove(i);
                        modified = true;
                    }
                });
            }

            VideoInspectorTab::Speed => {
                studio_card(ui, "vid_speed", "Speed & Playback", true, |ui| {
                    modified |= pill_scrubber(ui, "Rate", &mut clip.speed.rate, 0.1..=16.0, 1.0, "x", None);
                    ui.add_space(4.0);
                    modified |= ui
                        .checkbox(&mut clip.speed.pitch_preserve, "Keep Audio Pitch")
                        .changed();
                    modified |= ui
                        .checkbox(&mut clip.reversed, "Reverse Playback")
                        .changed();
                    if let Some(frozen_us) = clip.freeze_frame_source_us {
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!(
                                    "Frozen @ {:.2}s",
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
                });

                studio_card(ui, "vid_vel_curve", "Velocity Ramps", true, |ui| {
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
                        ui.spacing_mut().item_spacing = egui::vec2(5.0, 5.0);
                        for p in presets {
                            let active = clip.speed.curve.label() == p.label();
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(p.label())
                                            .size(10.5)
                                            .color(if active { ACCENT_CYAN } else { TEXT_PRIMARY }),
                                    )
                                    .fill(if active { ACCENT_CYAN_SOFT } else { BG_INPUT })
                                    .stroke(Stroke::new(
                                        1.0,
                                        if active { ACCENT_CYAN } else { BORDER_SUBTLE },
                                    )),
                                )
                                .clicked()
                            {
                                clip.speed.curve = p;
                                modified = true;
                            }
                        }
                    });

                    ui.add_space(8.0);
                    let (graph_rect, _) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), 74.0),
                        Sense::hover(),
                    );
                    ui.painter().rect(
                        graph_rect,
                        6.0,
                        BG_INPUT,
                        Stroke::new(1.0, BORDER_SUBTLE),
                        egui::StrokeKind::Inside,
                    );
                    // Reference 1.0x dashed guide
                    let ref_y = graph_rect.bottom() - 8.0 - (0.9 / 5.5) * (graph_rect.height() - 16.0);
                    ui.painter().line_segment(
                        [Pos2::new(graph_rect.left() + 4.0, ref_y), Pos2::new(graph_rect.right() - 4.0, ref_y)],
                        Stroke::new(1.0, BORDER_SUBTLE),
                    );
                    let samples = 48;
                    let mut prev: Option<Pos2> = None;
                    for i in 0..=samples {
                        let u = i as f32 / samples as f32;
                        let spd = clip.speed.curve.speed_at(u);
                        let norm_y = ((spd - 0.1) / 5.5).clamp(0.0, 1.0);
                        let pt = Pos2::new(
                            graph_rect.left() + 4.0 + u * (graph_rect.width() - 8.0),
                            graph_rect.bottom() - 8.0 - norm_y * (graph_rect.height() - 16.0),
                        );
                        if let Some(p0) = prev {
                            ui.painter()
                                .line_segment([p0, pt], Stroke::new(2.0, ACCENT_CYAN));
                        }
                        prev = Some(pt);
                    }
                });
            }

            VideoInspectorTab::Animation => {
                studio_card(ui, "vid_anim_in", "In Animation", true, |ui| {
                    modified |= draw_anim_slot(ui, "in", &mut clip.animations.anim_in);
                });
                studio_card(ui, "vid_anim_out", "Out Animation", true, |ui| {
                    modified |= draw_anim_slot(ui, "out", &mut clip.animations.anim_out);
                });
                studio_card(ui, "vid_anim_combo", "Combo Motion", false, |ui| {
                    modified |= draw_anim_slot(ui, "combo", &mut clip.animations.combo);
                });
            }

            VideoInspectorTab::Color => {
                modified |= draw_color_grade_cards(ui, &mut clip.color_grade);
            }
        }
    });

    if modified {
        state.mark_modified();
    }
}

fn draw_audio_inspector(ui: &mut Ui, state: &mut EditorState, clip_id: ClipId) {
    ui.label(RichText::new("Audio Inspector").strong().size(13.5).color(TEXT_PRIMARY));
    ui.add_space(6.0);
    let playhead = state.playhead_us;
    let mut modified = false;

    ScrollArea::vertical().id_salt("audio_insp").show(ui, |ui| {
        if let Some((_, clip)) = state.project.timeline.find_clip_mut(clip_id) {
            let local_us = (playhead - clip.timeline_start_us).clamp(0, clip.duration_us);
            studio_card(ui, "aud_basic", "Levels & Pan", true, |ui| {
                modified |= pill_scrubber(
                    ui,
                    "Volume",
                    &mut clip.audio.volume_db,
                    -60.0..=18.0,
                    0.0,
                    "dB",
                    Some((AnimatableProperty::Volume, &mut clip.keyframes, local_us)),
                );
                modified |= pill_scrubber(ui, "Pan", &mut clip.audio.pan, -1.0..=1.0, 0.0, "", None);
                ui.add_space(4.0);
                modified |= ui.checkbox(&mut clip.audio.muted, "Mute Clip").changed();
            });

            studio_card(ui, "aud_fade", "Fade Envelope", true, |ui| {
                let mut fade_in = rustcut_core::us_to_secs(clip.audio.fade_in_us) as f32;
                let mut fade_out = rustcut_core::us_to_secs(clip.audio.fade_out_us) as f32;
                if pill_scrubber(ui, "Fade In", &mut fade_in, 0.0..=4.0, 0.0, "s", None) {
                    clip.audio.fade_in_us = rustcut_core::secs_to_us(fade_in as f64);
                    modified = true;
                }
                if pill_scrubber(ui, "Fade Out", &mut fade_out, 0.0..=4.0, 0.0, "s", None) {
                    clip.audio.fade_out_us = rustcut_core::secs_to_us(fade_out as f64);
                    modified = true;
                }
            });
        }
    });

    if modified {
        state.mark_modified();
    }
}

fn draw_text_inspector(ui: &mut Ui, state: &mut EditorState, clip_id: ClipId) {
    draw_underline_tabs(
        ui,
        &mut state.text_inspector_tab,
        &[
            (TextInspectorTab::Style, "Style"),
            (TextInspectorTab::Bubble, "Bubble"),
            (TextInspectorTab::Animation, "Animation"),
        ],
    );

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
                studio_card(ui, "txt_content", "Typography", true, |ui| {
                    modified |= ui
                        .add(
                            egui::TextEdit::multiline(&mut ts.content)
                                .desired_rows(3)
                                .desired_width(f32::INFINITY),
                        )
                        .changed();
                    ui.add_space(6.0);
                    modified |= pill_scrubber(ui, "Size", &mut ts.font_size, 14.0..=120.0, 48.0, "px", None);
                    modified |= pill_scrubber(ui, "Stroke", &mut ts.stroke_width, 0.0..=8.0, 2.5, "px", None);
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Fill").size(11.5).color(TEXT_SECONDARY));
                        modified |= ui.color_edit_button_rgba_unmultiplied(&mut ts.color).changed();
                        ui.add_space(8.0);
                        ui.label(RichText::new("Outline").size(11.5).color(TEXT_SECONDARY));
                        modified |= ui.color_edit_button_rgba_unmultiplied(&mut ts.stroke_color).changed();
                    });
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Align").size(11.5).color(TEXT_SECONDARY));
                        for (al, lbl) in [
                            (TextAlignment::Left, "Left"),
                            (TextAlignment::Center, "Center"),
                            (TextAlignment::Right, "Right"),
                        ] {
                            let act = ts.alignment == al;
                            if ui
                                .add(
                                    egui::Button::new(RichText::new(lbl).size(10.5))
                                        .fill(if act { ACCENT_CYAN_SOFT } else { BG_INPUT }),
                                )
                                .clicked()
                            {
                                ts.alignment = al;
                                modified = true;
                            }
                        }
                    });
                    ui.add_space(4.0);
                    modified |= ui.checkbox(&mut ts.glow_enabled, "Neon Text Glow").changed();
                });
            }
            TextInspectorTab::Bubble => {
                studio_card(ui, "txt_bubble", "Background Bubble", true, |ui| {
                    modified |= ui.checkbox(&mut ts.bubble_enabled, "Enable Text Bubble").changed();
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Bubble Color").size(11.5).color(TEXT_SECONDARY));
                        modified |= ui
                            .color_edit_button_rgba_unmultiplied(&mut ts.bubble_color)
                            .changed();
                    });
                    modified |= pill_scrubber(ui, "Radius", &mut ts.bubble_radius, 0.0..=24.0, 10.0, "px", None);
                });
            }
            TextInspectorTab::Animation => {
                studio_card(ui, "txt_cap_anim", "Caption Animation", true, |ui| {
                    egui::ComboBox::from_id_salt("text_cap_anim")
                        .width(ui.available_width())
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
                });
                studio_card(ui, "txt_in_out", "Entry & Exit", true, |ui| {
                    modified |= draw_anim_slot(ui, "txt_in", &mut clip.animations.anim_in);
                    ui.add_space(4.0);
                    modified |= draw_anim_slot(ui, "txt_out", &mut clip.animations.anim_out);
                });
            }
        }
    });

    if modified {
        state.mark_modified();
    }
}

fn draw_adjustment_inspector(ui: &mut Ui, state: &mut EditorState, clip_id: ClipId) {
    ui.label(RichText::new("Adjustment Layer").strong().size(13.5).color(TEXT_PRIMARY));
    ui.add_space(6.0);
    let mut modified = false;
    ScrollArea::vertical().id_salt("adj_insp").show(ui, |ui| {
        if let Some((_, clip)) = state.project.timeline.find_clip_mut(clip_id) {
            studio_card(ui, "adj_strength", "Layer Strength", true, |ui| {
                modified |= pill_scrubber(ui, "Opacity", &mut clip.transform.opacity, 0.0..=1.0, 1.0, "", None);
            });
            modified |= draw_color_grade_cards(ui, &mut clip.color_grade);
        }
    });
    if modified {
        state.mark_modified();
    }
}

fn draw_color_grade_cards(ui: &mut Ui, g: &mut ColorGrade) -> bool {
    let mut m = false;

    studio_card(ui, "cg_light", "Light & Tone", true, |ui| {
        m |= pill_scrubber(ui, "Exposure", &mut g.exposure, -1.0..=1.0, 0.0, "", None);
        m |= pill_scrubber(ui, "Contrast", &mut g.contrast, -1.0..=1.0, 0.0, "", None);
        m |= pill_scrubber(ui, "Highl.", &mut g.highlights, -1.0..=1.0, 0.0, "", None);
        m |= pill_scrubber(ui, "Shadows", &mut g.shadows, -1.0..=1.0, 0.0, "", None);
        m |= pill_scrubber(ui, "Whites", &mut g.whites, -1.0..=1.0, 0.0, "", None);
        m |= pill_scrubber(ui, "Blacks", &mut g.blacks, -1.0..=1.0, 0.0, "", None);
    });

    studio_card(ui, "cg_color", "Color Balance", true, |ui| {
        m |= pill_scrubber(ui, "Temp", &mut g.temp, -1.0..=1.0, 0.0, "", None);
        m |= pill_scrubber(ui, "Tint", &mut g.tint, -1.0..=1.0, 0.0, "", None);
        m |= pill_scrubber(ui, "Satur.", &mut g.saturation, -1.0..=1.0, 0.0, "", None);
        m |= pill_scrubber(ui, "Vibrance", &mut g.vibrance, -1.0..=1.0, 0.0, "", None);
    });

    studio_card(ui, "cg_finish", "Finish & 3D LUT", false, |ui| {
        m |= pill_scrubber(ui, "Sharpen", &mut g.sharpen, 0.0..=1.0, 0.0, "", None);
        m |= pill_scrubber(ui, "Vignette", &mut g.vignette, 0.0..=1.0, 0.0, "", None);
        m |= pill_scrubber(ui, "Grain", &mut g.film_grain, 0.0..=1.0, 0.0, "", None);
        if g.lut_path.is_some() {
            m |= pill_scrubber(ui, "LUT", &mut g.lut_intensity, 0.0..=1.0, 1.0, "", None);
        }
        ui.add_space(4.0);
        if ui
            .add(egui::Button::new("Reset All Color").fill(BG_CARD))
            .clicked()
        {
            *g = ColorGrade::default();
            m = true;
        }
    });

    m
}

fn draw_anim_slot(
    ui: &mut Ui,
    id: &str,
    slot: &mut rustcut_core::ClipAnimationSlot,
) -> bool {
    let mut m = false;
    egui::ComboBox::from_id_salt(("anim_slot", id))
        .width(ui.available_width())
        .selected_text(slot.kind.label())
        .show_ui(ui, |ui| {
            for k in ClipAnimationKind::ALL {
                if ui.selectable_value(&mut slot.kind, k, k.label()).changed() {
                    m = true;
                }
            }
        });
    if slot.kind != ClipAnimationKind::None {
        ui.add_space(4.0);
        let mut dur = rustcut_core::us_to_secs(slot.duration_us) as f32;
        if pill_scrubber(ui, "Duration", &mut dur, 0.1..=3.0, 0.5, "s", None) {
            slot.duration_us = rustcut_core::secs_to_us(dur as f64);
            m = true;
        }
    }
    m
}
