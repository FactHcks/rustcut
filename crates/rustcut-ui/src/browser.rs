use egui::{Color32, RichText, ScrollArea, Sense, Ui, Vec2};
use rustcut_core::{
    CaptionAnimationStyle, Clip, ColorGrade, MediaKind, TrackKind, TransitionCategory, VfxInstance,
    VfxKind,
};

use crate::state::{BrowserTab, DragPayload, EditorState, Selection};
use crate::theme::{ACCENT_CYAN, ACCENT_CYAN_DIM, BG_CARD, BG_CARD_HOVER, BORDER_SUBTLE, TEXT_PRIMARY, TEXT_SECONDARY};

pub fn draw_browser_panel(ui: &mut Ui, state: &mut EditorState) {
    // Horizontal CapCut-style category tab strip
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
        for tab in BrowserTab::ALL {
            let active = state.browser_tab == tab;
            let text = RichText::new(tab.label())
                .size(11.5)
                .color(if active { Color32::from_rgb(0x0B, 0x10, 0x12) } else { TEXT_PRIMARY });
            let btn = egui::Button::new(text)
                .fill(if active { ACCENT_CYAN } else { BG_CARD })
                .corner_radius(4.0);
            if ui.add(btn).clicked() {
                state.browser_tab = tab;
            }
        }
    });

    ui.separator();

    match state.browser_tab {
        BrowserTab::Media => draw_media_tab(ui, state, false),
        BrowserTab::Audio => draw_media_tab(ui, state, true),
        BrowserTab::Text => draw_text_tab(ui, state),
        BrowserTab::Captions => draw_captions_tab(ui, state),
        BrowserTab::Effects => draw_effects_tab(ui, state),
        BrowserTab::Transitions => draw_transitions_tab(ui, state),
        BrowserTab::Filters => draw_filters_tab(ui, state),
        BrowserTab::Adjustment => draw_adjustment_tab(ui, state),
    }
}

fn draw_media_tab(ui: &mut Ui, state: &mut EditorState, audio_only: bool) {
    ui.horizontal(|ui| {
        if ui
            .button(RichText::new("+ Import File").color(ACCENT_CYAN))
            .clicked()
        {
            state.show_import_modal = true;
        }
        if ui.button("+ CapCut Draft").clicked() {
            state.show_capcut_modal = true;
        }
    });
    ui.add_space(4.0);

    let assets: Vec<_> = state
        .project
        .media_pool
        .values()
        .filter(|a| {
            if audio_only {
                a.kind == MediaKind::Audio || a.has_audio
            } else {
                a.kind != MediaKind::Audio
            }
        })
        .cloned()
        .collect();

    if assets.is_empty() {
        ui.label(
            RichText::new("No media imported yet. Click '+ Import File' to add clips.")
                .color(TEXT_SECONDARY),
        );
        return;
    }

    ScrollArea::vertical().id_salt("media_scroll").show(ui, |ui| {
        for asset in assets {
            let card = egui::Frame::new()
                .fill(BG_CARD)
                .stroke(egui::Stroke::new(1.0, BORDER_SUBTLE))
                .corner_radius(6.0)
                .inner_margin(6.0);
            card.show(ui, |ui| {
                ui.horizontal(|ui| {
                    let swatch_col = Color32::from_rgba_unmultiplied(
                        asset.placeholder_rgba[0],
                        asset.placeholder_rgba[1],
                        asset.placeholder_rgba[2],
                        255,
                    );
                    let (rect, resp) =
                        ui.allocate_exact_size(Vec2::new(42.0, 28.0), Sense::click_and_drag());
                    ui.painter().rect_filled(rect, 4.0, swatch_col);
                    if resp.drag_started() {
                        state.drag_payload = Some(DragPayload::Media(asset.id));
                    }

                    ui.vertical(|ui| {
                        ui.label(RichText::new(&asset.name).strong().size(12.0));
                        let secs = rustcut_core::us_to_secs(asset.duration_us);
                        let meta = if asset.kind == MediaKind::Audio {
                            format!("{secs:.1}s • {} Hz", asset.sample_rate)
                        } else {
                            format!("{secs:.1}s • {}x{}", asset.width, asset.height)
                        };
                        ui.label(RichText::new(meta).size(10.5).color(TEXT_SECONDARY));
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("+ Add").clicked() {
                            let target_kind = if audio_only || asset.kind == MediaKind::Audio {
                                TrackKind::Audio
                            } else {
                                TrackKind::MainVideo
                            };
                            let start = state.playhead_us;
                            let clip = if target_kind == TrackKind::Audio {
                                Clip::new_audio(
                                    asset.name.clone(),
                                    Some(asset.id),
                                    start,
                                    asset.duration_us,
                                )
                            } else {
                                Clip::new_video(
                                    asset.name.clone(),
                                    Some(asset.id),
                                    start,
                                    asset.duration_us,
                                )
                            };
                            let mut added_id = None;
                            if state.history.execute(
                                format!("Add Clip: {}", asset.name),
                                &mut state.project,
                                |p| {
                                    let tid = p
                                        .timeline
                                        .tracks
                                        .iter()
                                        .find(|t| t.kind == target_kind)
                                        .map(|t| t.id)
                                        .unwrap_or_else(|| {
                                            p.timeline.add_track(target_kind.label(), target_kind)
                                        });
                                    added_id = p.timeline.add_clip(tid, clip);
                                    added_id.is_some()
                                },
                            ) {
                                if let Some(cid) = added_id {
                                    state.selection = Selection::Clip(cid);
                                }
                                state.mark_modified();
                            }
                        }
                    });
                });
            });
            ui.add_space(4.0);
        }
    });
}

fn draw_text_tab(ui: &mut Ui, state: &mut EditorState) {
    let presets = [
        ("Default Title", "RUSTCUT TITLE", 52.0, false, false),
        ("Bold Headline", "BIG MOMENT", 64.0, true, false),
        ("Cyan Glow Tag", "FOLLOW NOW", 46.0, false, true),
        ("Lower Third", "SPEAKER NAME", 36.0, true, false),
        ("Minimal Caption", "Subtitles Here", 34.0, false, false),
    ];

    ScrollArea::vertical().id_salt("text_scroll").show(ui, |ui| {
        for (label, sample, size, bubble, glow) in presets {
            let resp = ui
                .add_sized(
                    [ui.available_width(), 38.0],
                    egui::Button::new(
                        RichText::new(format!("T  {label}  —  \"{sample}\"")).size(12.0),
                    )
                    .fill(BG_CARD),
                )
                .interact(Sense::click_and_drag());
            if resp.drag_started() {
                state.drag_payload = Some(DragPayload::TextPreset(sample.to_string()));
            }
            if resp.clicked() {
                let start = state.playhead_us;
                let mut clip = Clip::new_text(label, sample, start, 3_000_000);
                if let Some(ts) = clip.text.as_mut() {
                    ts.font_size = size;
                    ts.bubble_enabled = bubble;
                    ts.glow_enabled = glow;
                }
                let mut added_id = None;
                if state
                    .history
                    .execute(format!("Add Text: {label}"), &mut state.project, |p| {
                        let tid = p
                            .timeline
                            .tracks
                            .iter()
                            .find(|t| t.kind == TrackKind::Text)
                            .map(|t| t.id)
                            .unwrap_or_else(|| p.timeline.add_track("Text", TrackKind::Text));
                        added_id = p.timeline.add_clip(tid, clip);
                        added_id.is_some()
                    })
                {
                    if let Some(cid) = added_id {
                        state.selection = Selection::Clip(cid);
                    }
                    state.mark_modified();
                }
            }
            ui.add_space(4.0);
        }
    });
}

fn draw_captions_tab(ui: &mut Ui, state: &mut EditorState) {
    ScrollArea::vertical().id_salt("captions_scroll").show(ui, |ui| {
        ui.label(RichText::new("Auto-Captions (Offline Local)").strong().color(ACCENT_CYAN));
        ui.label(
            RichText::new(if rustcut_captions::is_whisper_enabled() {
                "whisper-rs feature: ENABLED (offline local Whisper ready)"
            } else {
                "whisper-rs feature: optional (build with `--features captions` to enable Whisper)"
            })
            .size(11.0)
            .color(TEXT_SECONDARY),
        );

        ui.add_space(6.0);
        ui.label(RichText::new("Caption Style").size(11.5).color(TEXT_SECONDARY));
        egui::ComboBox::from_id_salt("caption_anim_style")
            .selected_text(state.caption_style.label())
            .show_ui(ui, |ui| {
                for st in CaptionAnimationStyle::ALL {
                    ui.selectable_value(&mut state.caption_style, st, st.label());
                }
            });

        ui.add_space(6.0);
        ui.label(RichText::new("Whisper GGML Model Path (optional)").size(11.5).color(TEXT_SECONDARY));
        ui.text_edit_singleline(&mut state.caption_model_path);

        ui.add_space(4.0);
        if ui.button("Transcribe Active Audio with Whisper").clicked() {
            let audio_path = state
                .project
                .media_pool
                .values()
                .find(|a| a.has_audio && a.path.exists())
                .map(|a| a.path.clone());
            match audio_path {
                Some(path) => {
                    let cfg = rustcut_captions::CaptionConfig {
                        style: state.caption_style,
                        ..Default::default()
                    };
                    match rustcut_captions::transcribe_media_offline(
                        state.caption_model_path.trim(),
                        &path,
                        &cfg,
                    ) {
                        Ok(words) => {
                            let clips = rustcut_captions::build_animated_caption_clips(&words, &cfg);
                            let mut count = 0usize;
                            state.history.execute(
                                "Auto-Transcribe Captions",
                                &mut state.project,
                                |p| {
                                    count = rustcut_captions::apply_captions_to_project(p, clips);
                                    count > 0
                                },
                            );
                            state.caption_status = format!("Transcribed {count} caption clips");
                            state.mark_modified();
                        }
                        Err(e) => {
                            state.caption_status = format!("{e}");
                        }
                    }
                }
                None => {
                    state.caption_status =
                        "Import a local media file with audio first to transcribe".to_string();
                }
            }
        }

        ui.separator();
        ui.label(RichText::new("Script / SRT (word-timed generator)").size(11.5).color(TEXT_SECONDARY));
        ui.add(
            egui::TextEdit::multiline(&mut state.caption_script_text)
                .desired_rows(3)
                .desired_width(f32::INFINITY),
        );

        ui.add_space(6.0);
        if ui
            .add(
                egui::Button::new(
                    RichText::new("Generate Animated Captions")
                        .strong()
                        .color(Color32::from_rgb(0x0B, 0x10, 0x12)),
                )
                .fill(ACCENT_CYAN),
            )
            .clicked()
        {
            let duration = state.project.timeline.duration_us().max(3_000_000);
            let words = if state.caption_script_text.contains("-->") {
                rustcut_captions::parse_srt(&state.caption_script_text)
            } else {
                rustcut_captions::generate_word_timings_from_script(
                    &state.caption_script_text,
                    0,
                    duration,
                )
            };
            let cfg = rustcut_captions::CaptionConfig {
                style: state.caption_style,
                ..Default::default()
            };
            let clips = rustcut_captions::build_animated_caption_clips(&words, &cfg);
            if !clips.is_empty() {
                let mut count = 0usize;
                if state
                    .history
                    .execute("Generate Auto-Captions", &mut state.project, |p| {
                        count = rustcut_captions::apply_captions_to_project(p, clips);
                        count > 0
                    })
                {
                    state.caption_status = format!("Created {count} animated caption clips");
                    state.mark_modified();
                }
            }
        }

        ui.add_space(4.0);
        ui.label(RichText::new(&state.caption_status).size(11.0).color(TEXT_SECONDARY));
    });
}

fn draw_effects_tab(ui: &mut Ui, state: &mut EditorState) {
    ui.label(
        RichText::new("Click or drag a GPU VFX onto a selected clip:")
            .size(11.5)
            .color(TEXT_SECONDARY),
    );
    ui.add_space(4.0);

    ScrollArea::vertical().id_salt("vfx_scroll").show(ui, |ui| {
        for kind in VfxKind::ALL {
            let resp = ui
                .add_sized(
                    [ui.available_width(), 32.0],
                    egui::Button::new(format!("✦  {}", kind.label())).fill(BG_CARD),
                )
                .interact(Sense::click_and_drag());
            if resp.drag_started() {
                state.drag_payload = Some(DragPayload::Vfx(kind));
            }
            if resp.clicked() {
                if let Selection::Clip(cid) = state.selection {
                    if state.history.execute(
                        format!("Add VFX: {}", kind.label()),
                        &mut state.project,
                        |p| {
                            if let Some((_, clip)) = p.timeline.find_clip_mut(cid) {
                                clip.vfx.push(VfxInstance::new(kind));
                                true
                            } else {
                                false
                            }
                        },
                    ) {
                        state.status_message = format!("Added {} to clip", kind.label());
                        state.mark_modified();
                    }
                } else {
                    state.status_message = "Select a clip first to apply VFX".to_string();
                }
            }
            ui.add_space(3.0);
        }
    });
}

fn draw_transitions_tab(ui: &mut Ui, state: &mut EditorState) {
    // Search input
    ui.horizontal(|ui| {
        ui.label(RichText::new("🔍").color(TEXT_SECONDARY));
        ui.add(
            egui::TextEdit::singleline(&mut state.transition_search)
                .hint_text("Search 60 GPU transitions…")
                .desired_width(ui.available_width() - 28.0),
        );
        if !state.transition_search.is_empty() && ui.small_button("✕").clicked() {
            state.transition_search.clear();
        }
    });

    ui.add_space(4.0);

    // 8 Category Filter Chips + "All"
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
        let all_active = state.transition_category.is_none();
        if ui
            .add(
                egui::Button::new(
                    RichText::new("All (60)")
                        .size(10.5)
                        .color(if all_active { Color32::BLACK } else { TEXT_PRIMARY }),
                )
                .fill(if all_active { ACCENT_CYAN } else { BG_CARD }),
            )
            .clicked()
        {
            state.transition_category = None;
        }
        for cat in TransitionCategory::ALL {
            let active = state.transition_category == Some(cat);
            if ui
                .add(
                    egui::Button::new(
                        RichText::new(cat.label())
                            .size(10.5)
                            .color(if active { Color32::BLACK } else { TEXT_PRIMARY }),
                    )
                    .fill(if active { ACCENT_CYAN } else { BG_CARD }),
                )
                .clicked()
            {
                state.transition_category = Some(cat);
            }
        }
    });

    ui.add_space(4.0);
    let matches = state.filtered_transitions();
    ui.label(
        RichText::new(format!(
            "{} transitions — click to apply or drag onto timeline junction",
            matches.len()
        ))
        .size(10.5)
        .color(TEXT_SECONDARY),
    );
    ui.add_space(4.0);

    ScrollArea::vertical()
        .id_salt("transitions_scroll")
        .show(ui, |ui| {
            let col_w = ((ui.available_width() - 8.0) / 2.0).max(100.0);
            egui::Grid::new("transitions_grid")
                .num_columns(2)
                .spacing([6.0, 6.0])
                .show(ui, |ui| {
                    for (idx, kind) in matches.iter().copied().enumerate() {
                        let (rect, resp) =
                            ui.allocate_exact_size(Vec2::new(col_w, 48.0), Sense::click_and_drag());

                        let bg = if resp.hovered() {
                            BG_CARD_HOVER
                        } else {
                            BG_CARD
                        };
                        let stroke = if resp.hovered() {
                            egui::Stroke::new(1.2, ACCENT_CYAN)
                        } else {
                            egui::Stroke::new(1.0, BORDER_SUBTLE)
                        };
                        ui.painter().rect(rect, 6.0, bg, stroke, egui::StrokeKind::Inside);

                        // Mini dual-tone transition thumbnail bar
                        let bar = egui::Rect::from_min_size(
                            rect.min + Vec2::new(6.0, 6.0),
                            Vec2::new(rect.width() - 12.0, 12.0),
                        );
                        ui.painter().rect_filled(bar, 3.0, ACCENT_CYAN_DIM);
                        let half_bar = egui::Rect::from_min_size(
                            bar.min,
                            Vec2::new(bar.width() * 0.5, bar.height()),
                        );
                        ui.painter()
                            .rect_filled(half_bar, 3.0, Color32::from_rgb(0x3B, 0x4E, 0x6B));

                        ui.painter().text(
                            rect.min + Vec2::new(7.0, 22.0),
                            egui::Align2::LEFT_TOP,
                            kind.display_name(),
                            egui::FontId::proportional(11.0),
                            TEXT_PRIMARY,
                        );
                        ui.painter().text(
                            rect.min + Vec2::new(7.0, 35.0),
                            egui::Align2::LEFT_TOP,
                            kind.category().label(),
                            egui::FontId::proportional(9.5),
                            TEXT_SECONDARY,
                        );

                        if resp.drag_started() {
                            state.drag_payload = Some(DragPayload::Transition(kind));
                        }
                        if resp.clicked() {
                            state.apply_transition_to_nearest_junction(kind);
                        }

                        if idx % 2 == 1 {
                            ui.end_row();
                        }
                    }
                });
        });
}

fn draw_filters_tab(ui: &mut Ui, state: &mut EditorState) {
    let presets = [
        ("Reset / Neutral", ColorGrade::default()),
        ("Cinematic Teal & Orange", ColorGrade::preset_cinematic()),
        ("Vivid Pop", ColorGrade::preset_vivid()),
        ("Classic Noir B&W", ColorGrade::preset_noir()),
        (
            "Warm Golden Hour",
            ColorGrade {
                temp: 0.35,
                tint: 0.05,
                contrast: 0.14,
                highlights: 0.12,
                vibrance: 0.25,
                vignette: 0.2,
                ..Default::default()
            },
        ),
    ];

    ScrollArea::vertical().id_salt("filters_scroll").show(ui, |ui| {
        for (name, grade) in presets {
            let resp = ui
                .add_sized(
                    [ui.available_width(), 32.0],
                    egui::Button::new(format!("◈  {name}")).fill(BG_CARD),
                )
                .interact(Sense::click_and_drag());
            if resp.drag_started() {
                state.drag_payload = Some(DragPayload::FilterPreset(name.to_string(), grade.clone()));
            }
            if resp.clicked() {
                if let Selection::Clip(cid) = state.selection {
                    let g = grade.clone();
                    if state
                        .history
                        .execute(format!("Apply Filter: {name}"), &mut state.project, |p| {
                            if let Some((_, clip)) = p.timeline.find_clip_mut(cid) {
                                clip.color_grade = g;
                                true
                            } else {
                                false
                            }
                        })
                    {
                        state.status_message = format!("Applied filter {name}");
                        state.mark_modified();
                    }
                } else {
                    state.status_message = "Select a clip or adjustment layer first".to_string();
                }
            }
            ui.add_space(3.0);
        }

        ui.separator();
        ui.label(RichText::new("3D LUT (.cube)").strong().color(ACCENT_CYAN));
        ui.text_edit_singleline(&mut state.lut_path_input);
        if ui.button("Apply .cube LUT to Selected Clip").clicked() {
            let path = state.lut_path_input.trim().to_string();
            if !path.is_empty() {
                if let Selection::Clip(cid) = state.selection {
                    if state
                        .history
                        .execute("Apply 3D LUT", &mut state.project, |p| {
                            if let Some((_, clip)) = p.timeline.find_clip_mut(cid) {
                                clip.color_grade.lut_path = Some(path.clone());
                                clip.color_grade.lut_intensity = 1.0;
                                true
                            } else {
                                false
                            }
                        })
                    {
                        state.mark_modified();
                    }
                }
            }
        }
    });
}

fn draw_adjustment_tab(ui: &mut Ui, state: &mut EditorState) {
    ui.label(
        RichText::new("Adjustment layers apply Color Grading, 3D LUTs, and VFX to all tracks underneath.")
            .size(11.5)
            .color(TEXT_SECONDARY),
    );
    ui.add_space(8.0);

    let resp = ui
        .add_sized(
            [ui.available_width(), 44.0],
            egui::Button::new(
                RichText::new("+ Add Custom Adjustment Layer")
                    .strong()
                    .color(ACCENT_CYAN),
            )
            .fill(BG_CARD),
        )
        .interact(Sense::click_and_drag());

    if resp.drag_started() {
        state.drag_payload = Some(DragPayload::AdjustmentLayer);
    }
    if resp.clicked() {
        let start = state.playhead_us;
        let clip = Clip::new_adjustment("Custom Adjustment", start, 3_000_000);
        let mut added = None;
        if state
            .history
            .execute("Add Adjustment Layer", &mut state.project, |p| {
                let tid = p
                    .timeline
                    .tracks
                    .iter()
                    .find(|t| t.kind == TrackKind::Adjustment)
                    .map(|t| t.id)
                    .unwrap_or_else(|| p.timeline.add_track("Adjustment", TrackKind::Adjustment));
                added = p.timeline.add_clip(tid, clip);
                added.is_some()
            })
        {
            if let Some(cid) = added {
                state.selection = Selection::Clip(cid);
            }
            state.mark_modified();
        }
    }
}
