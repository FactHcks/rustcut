use egui::{Color32, Pos2, Rect, RichText, ScrollArea, Sense, Shape, Stroke, Ui, Vec2};
use rustcut_core::{
    CaptionAnimationStyle, Clip, ColorGrade, MediaKind, TrackKind, TransitionCategory,
    TransitionKind, VfxInstance, VfxKind,
};

use crate::icons::{draw_icon, IconKind};
use crate::state::{BrowserTab, DragPayload, EditorState, Selection};
use crate::theme::{
    ACCENT_CORAL, ACCENT_CYAN, ACCENT_CYAN_SOFT, BG_CARD, BG_CARD_HOVER, BG_INPUT, BG_RAIL,
    BORDER_LIGHT, BORDER_SUBTLE, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
};

const RAIL_W: f32 = 58.0;

/// CapCut Desktop-style Left Browser: Vertical Icon Rail + Spacious Content Drawer
/// with procedural shader-style Painter preview thumbnails.
pub fn draw_browser_panel(ui: &mut Ui, state: &mut EditorState) {
    let full = ui.max_rect();
    let rail_rect = Rect::from_min_max(full.min, Pos2::new(full.left() + RAIL_W, full.bottom()));
    let drawer_rect = Rect::from_min_max(
        Pos2::new(full.left() + RAIL_W + 1.0, full.top()),
        full.max,
    );

    // Paint vertical rail backdrop + 1px divider
    ui.painter().rect_filled(rail_rect, 0.0, BG_RAIL);
    ui.painter().line_segment(
        [
            Pos2::new(rail_rect.right(), rail_rect.top()),
            Pos2::new(rail_rect.right(), rail_rect.bottom()),
        ],
        Stroke::new(1.0, BORDER_SUBTLE),
    );

    // --- Vertical Icon Rail ---
    let mut rail_ui = ui.new_child(egui::UiBuilder::new().max_rect(rail_rect.shrink2(Vec2::new(3.0, 6.0))));
    rail_ui.vertical_centered(|ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        let tabs = [
            (BrowserTab::Media, IconKind::Media, "Media"),
            (BrowserTab::Audio, IconKind::Audio, "Audio"),
            (BrowserTab::Text, IconKind::Text, "Text"),
            (BrowserTab::Captions, IconKind::Captions, "Capt."),
            (BrowserTab::Effects, IconKind::Effects, "FX"),
            (BrowserTab::Transitions, IconKind::Transitions, "Trans."),
            (BrowserTab::Filters, IconKind::Filters, "Filters"),
            (BrowserTab::Adjustment, IconKind::Adjustment, "Adjust"),
        ];
        for (tab, icon, short_lbl) in tabs {
            let active = state.browser_tab == tab;
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(RAIL_W - 8.0, 44.0), Sense::click());
            if active {
                ui.painter().rect_filled(rect, 6.0, ACCENT_CYAN_SOFT);
                // Crisp left cyan indicator pill
                let bar = Rect::from_min_size(
                    Pos2::new(rect.left() - 2.0, rect.top() + 8.0),
                    Vec2::new(3.0, rect.height() - 16.0),
                );
                ui.painter().rect_filled(bar, 1.5, ACCENT_CYAN);
            } else if resp.hovered() {
                ui.painter().rect_filled(rect, 6.0, BG_CARD);
            }

            let col = if active {
                ACCENT_CYAN
            } else if resp.hovered() {
                TEXT_PRIMARY
            } else {
                TEXT_SECONDARY
            };
            let icon_r = Rect::from_center_size(
                Pos2::new(rect.center().x, rect.top() + 16.0),
                Vec2::splat(16.0),
            );
            draw_icon(ui.painter(), icon_r, icon, col);
            ui.painter().text(
                Pos2::new(rect.center().x, rect.bottom() - 9.0),
                egui::Align2::CENTER_CENTER,
                short_lbl,
                egui::FontId::proportional(9.5),
                col,
            );
            if resp.on_hover_text(tab.label()).clicked() {
                state.browser_tab = tab;
            }
        }
    });

    // --- Content Drawer ---
    let mut drawer_ui = ui.new_child(egui::UiBuilder::new().max_rect(drawer_rect.shrink(10.0)));
    match state.browser_tab {
        BrowserTab::Media => draw_media_tab(&mut drawer_ui, state, false),
        BrowserTab::Audio => draw_media_tab(&mut drawer_ui, state, true),
        BrowserTab::Text => draw_text_tab(&mut drawer_ui, state),
        BrowserTab::Captions => draw_captions_tab(&mut drawer_ui, state),
        BrowserTab::Effects => draw_effects_tab(&mut drawer_ui, state),
        BrowserTab::Transitions => draw_transitions_tab(&mut drawer_ui, state),
        BrowserTab::Filters => draw_filters_tab(&mut drawer_ui, state),
        BrowserTab::Adjustment => draw_adjustment_tab(&mut drawer_ui, state),
    }
}

fn draw_drawer_header(ui: &mut Ui, title: &str, subtitle: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).strong().size(13.5).color(TEXT_PRIMARY));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(RichText::new(subtitle).size(10.5).color(TEXT_MUTED));
        });
    });
    ui.add_space(6.0);
}

fn draw_media_tab(ui: &mut Ui, state: &mut EditorState, audio_only: bool) {
    draw_drawer_header(
        ui,
        if audio_only { "Audio Library" } else { "Media Pool" },
        if audio_only { "MP3 / WAV / FLAC" } else { "Drop files or import" },
    );

    ui.horizontal(|ui| {
        if ui
            .add(
                egui::Button::new(RichText::new("+ Import").size(11.5).color(Color32::BLACK))
                    .fill(ACCENT_CYAN)
                    .corner_radius(6.0),
            )
            .on_hover_text("Browse files (MP4, MKV, MP3, WAV, FLAC, PNG…)")
            .clicked()
        {
            state.open_native_media_picker();
        }
        if ui
            .add(
                egui::Button::new(RichText::new("Path…").size(11.0))
                    .fill(BG_CARD)
                    .corner_radius(6.0),
            )
            .on_hover_text("Enter or paste a file path manually")
            .clicked()
        {
            state.import_error_message = None;
            state.show_import_modal = true;
        }
        if ui
            .add(
                egui::Button::new(RichText::new("CapCut").size(11.0))
                    .fill(BG_CARD)
                    .corner_radius(6.0),
            )
            .on_hover_text("Import CapCut draft_content.json")
            .clicked()
        {
            state.show_capcut_modal = true;
        }
    });
    ui.add_space(8.0);

    let assets: Vec<_> = state
        .project
        .media_pool
        .values()
        .filter(|a| {
            if audio_only {
                a.kind == MediaKind::Audio || a.has_audio
            } else {
                true // Show all imported media (Video, Image, and Audio/MP3) in Media Pool!
            }
        })
        .cloned()
        .collect();

    if assets.is_empty() {
        egui::Frame::new()
            .fill(BG_CARD)
            .stroke(Stroke::new(1.0, BORDER_SUBTLE))
            .corner_radius(8.0)
            .inner_margin(16.0)
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("No media imported").color(TEXT_SECONDARY));
                    ui.label(
                        RichText::new("Click '+ Import Media' to load clips")
                            .size(10.5)
                            .color(TEXT_MUTED),
                    );
                });
            });
        return;
    }

    ScrollArea::vertical().id_salt("media_scroll").show(ui, |ui| {
        for asset in assets {
            egui::Frame::new()
                .fill(BG_CARD)
                .stroke(Stroke::new(1.0, BORDER_SUBTLE))
                .corner_radius(8.0)
                .inner_margin(8.0)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let base_col = Color32::from_rgba_unmultiplied(
                            asset.placeholder_rgba[0],
                            asset.placeholder_rgba[1],
                            asset.placeholder_rgba[2],
                            255,
                        );
                        let (rect, resp) =
                            ui.allocate_exact_size(Vec2::new(54.0, 34.0), Sense::click_and_drag());
                        ui.painter().rect_filled(rect, 5.0, base_col.linear_multiply(0.55));
                        // Mini audio bars or video play icon inside media thumb
                        draw_icon(
                            ui.painter(),
                            rect.shrink(9.0),
                            if asset.kind == MediaKind::Audio {
                                IconKind::Audio
                            } else {
                                IconKind::Media
                            },
                            TEXT_PRIMARY,
                        );
                        if resp.drag_started() {
                            state.drag_payload = Some(DragPayload::Media(asset.id));
                        }

                        ui.vertical(|ui| {
                            ui.label(RichText::new(&asset.name).strong().size(11.5).color(TEXT_PRIMARY));
                            let secs = rustcut_core::us_to_secs(asset.duration_us);
                            let size_tag = if asset.file_size_bytes >= 1024 * 1024 * 1024 {
                                format!(" • {:.1} GB", asset.file_size_bytes as f64 / (1024.0 * 1024.0 * 1024.0))
                            } else if asset.file_size_bytes >= 1024 * 1024 {
                                format!(" • {:.0} MB", asset.file_size_bytes as f64 / (1024.0 * 1024.0))
                            } else {
                                String::new()
                            };
                            let meta = if asset.kind == MediaKind::Audio {
                                format!("{secs:.1}s • {} Hz{size_tag}", asset.sample_rate)
                            } else {
                                format!("{secs:.1}s • {}×{}{size_tag}", asset.width, asset.height)
                            };
                            ui.label(RichText::new(meta).size(10.0).color(TEXT_SECONDARY));
                        });

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .add(
                                    egui::Button::new(RichText::new("+").strong().color(ACCENT_CYAN))
                                        .fill(BG_INPUT)
                                        .corner_radius(5.0),
                                )
                                .on_hover_text("Add to timeline")
                                .clicked()
                            {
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

                            // 1-Click 540p Short-GOP Editing Proxy button for large video files
                            if asset.kind == MediaKind::Video && asset.path.exists() {
                                let has_proxy = asset.proxy_path.as_ref().is_some_and(|p| p.exists());
                                let building = state.proxy_jobs_in_progress.contains(&asset.id);
                                if has_proxy {
                                    egui::Frame::new()
                                        .fill(ACCENT_CYAN_SOFT)
                                        .corner_radius(4.0)
                                        .inner_margin(egui::Margin::symmetric(5, 2))
                                        .show(ui, |ui| {
                                            ui.label(
                                                RichText::new("PROXY")
                                                    .strong()
                                                    .size(9.0)
                                                    .color(ACCENT_CYAN),
                                            );
                                        });
                                } else if building {
                                    ui.label(
                                        RichText::new("Proxy…")
                                            .size(9.5)
                                            .color(ACCENT_CYAN),
                                    );
                                } else if ui
                                    .add(
                                        egui::Button::new(RichText::new("Proxy").size(9.5))
                                            .fill(BG_INPUT)
                                            .corner_radius(5.0),
                                    )
                                    .on_hover_text(
                                        "Generate lightweight 540p short-GOP proxy (NVENC) for lag-free scrubbing of multi-GB clips",
                                    )
                                    .clicked()
                                {
                                    state.start_proxy_generation(asset.id);
                                }
                            }
                        });
                    });
                });
            ui.add_space(5.0);
        }
    });
}

fn draw_text_tab(ui: &mut Ui, state: &mut EditorState) {
    draw_drawer_header(ui, "Text Templates", "Click or drag");
    let presets = [
        ("Clean Title", "RUSTCUT TITLE", 52.0, false, false, Color32::WHITE),
        ("Headline Pill", "BIG MOMENT", 58.0, true, false, ACCENT_CYAN),
        ("Neon Glow", "SUBSCRIBE", 46.0, false, true, Color32::from_rgb(0x45, 0xF0, 0xFF)),
        ("Lower Third", "SPEAKER NAME", 36.0, true, false, ACCENT_CORAL),
        ("Minimal Sub", "Clean Subtitles", 34.0, false, false, TEXT_SECONDARY),
    ];

    ScrollArea::vertical().id_salt("text_scroll").show(ui, |ui| {
        for (label, sample, size, bubble, glow, accent) in presets {
            let (rect, resp) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 56.0), Sense::click_and_drag());
            let bg = if resp.hovered() { BG_CARD_HOVER } else { BG_CARD };
            let border = if resp.hovered() { ACCENT_CYAN } else { BORDER_SUBTLE };
            ui.painter()
                .rect(rect, 7.0, bg, Stroke::new(1.0, border), egui::StrokeKind::Inside);

            if bubble {
                let pill = Rect::from_center_size(
                    Pos2::new(rect.center().x, rect.top() + 21.0),
                    Vec2::new(rect.width() * 0.65, 22.0),
                );
                ui.painter()
                    .rect_filled(pill, 5.0, accent.linear_multiply(0.32));
            }
            ui.painter().text(
                Pos2::new(rect.center().x, rect.top() + 21.0),
                egui::Align2::CENTER_CENTER,
                sample,
                egui::FontId::proportional(13.5),
                accent,
            );
            ui.painter().text(
                Pos2::new(rect.center().x, rect.bottom() - 10.0),
                egui::Align2::CENTER_CENTER,
                label,
                egui::FontId::proportional(10.0),
                TEXT_SECONDARY,
            );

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
            ui.add_space(5.0);
        }
    });
}

fn draw_captions_tab(ui: &mut Ui, state: &mut EditorState) {
    draw_drawer_header(ui, "Auto-Captions", "Offline AI");
    ScrollArea::vertical().id_salt("captions_scroll").show(ui, |ui| {
        egui::Frame::new()
            .fill(BG_CARD)
            .stroke(Stroke::new(1.0, BORDER_SUBTLE))
            .corner_radius(8.0)
            .inner_margin(10.0)
            .show(ui, |ui| {
                ui.label(
                    RichText::new(if rustcut_captions::is_whisper_enabled() {
                        "Whisper engine: Ready (offline)"
                    } else {
                        "Whisper engine: Optional (`--features captions`)"
                    })
                    .size(11.0)
                    .color(TEXT_SECONDARY),
                );
                ui.add_space(6.0);
                ui.label(RichText::new("Animation Style").size(11.0).color(TEXT_SECONDARY));
                egui::ComboBox::from_id_salt("caption_anim_style")
                    .width(ui.available_width())
                    .selected_text(state.caption_style.label())
                    .show_ui(ui, |ui| {
                        for st in CaptionAnimationStyle::ALL {
                            ui.selectable_value(&mut state.caption_style, st, st.label());
                        }
                    });

                ui.add_space(6.0);
                ui.label(RichText::new("GGML Model Path").size(11.0).color(TEXT_SECONDARY));
                ui.add(
                    egui::TextEdit::singleline(&mut state.caption_model_path)
                        .hint_text("ggml-base.en.bin")
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(5.0);
                if ui.button("Transcribe Audio (Whisper)").clicked() {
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
                                    let clips =
                                        rustcut_captions::build_animated_caption_clips(&words, &cfg);
                                    let mut count = 0usize;
                                    state.history.execute(
                                        "Auto-Transcribe Captions",
                                        &mut state.project,
                                        |p| {
                                            count = rustcut_captions::apply_captions_to_project(
                                                p, clips,
                                            );
                                            count > 0
                                        },
                                    );
                                    state.caption_status =
                                        format!("Transcribed {count} caption clips");
                                    state.mark_modified();
                                }
                                Err(e) => state.caption_status = format!("{e}"),
                            }
                        }
                        None => {
                            state.caption_status =
                                "Import a media file with audio first".to_string();
                        }
                    }
                }
            });

        ui.add_space(8.0);
        egui::Frame::new()
            .fill(BG_CARD)
            .stroke(Stroke::new(1.0, BORDER_SUBTLE))
            .corner_radius(8.0)
            .inner_margin(10.0)
            .show(ui, |ui| {
                ui.label(RichText::new("Script / SRT Generator").strong().size(11.5));
                ui.add_space(4.0);
                ui.add(
                    egui::TextEdit::multiline(&mut state.caption_script_text)
                        .desired_rows(3)
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(6.0);
                if ui
                    .add_sized(
                        [ui.available_width(), 28.0],
                        egui::Button::new(
                            RichText::new("Generate Captions")
                                .strong()
                                .color(Color32::from_rgb(0x09, 0x10, 0x12)),
                        )
                        .fill(ACCENT_CYAN)
                        .corner_radius(6.0),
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
                        if state.history.execute(
                            "Generate Auto-Captions",
                            &mut state.project,
                            |p| {
                                count = rustcut_captions::apply_captions_to_project(p, clips);
                                count > 0
                            },
                        ) {
                            state.caption_status = format!("Created {count} caption clips");
                            state.mark_modified();
                        }
                    }
                }
            });

        ui.add_space(6.0);
        ui.label(RichText::new(&state.caption_status).size(10.5).color(TEXT_SECONDARY));
    });
}

fn draw_effects_tab(ui: &mut Ui, state: &mut EditorState) {
    draw_drawer_header(ui, "Video Effects", "12 GPU VFX");

    ScrollArea::vertical().id_salt("vfx_scroll").show(ui, |ui| {
        let col_w = ((ui.available_width() - 8.0) * 0.5).max(90.0);
        egui::Grid::new("vfx_grid")
            .num_columns(2)
            .spacing([8.0, 8.0])
            .show(ui, |ui| {
                for (idx, kind) in VfxKind::ALL.iter().copied().enumerate() {
                    let (rect, resp) =
                        ui.allocate_exact_size(Vec2::new(col_w, 72.0), Sense::click_and_drag());
                    let bg = if resp.hovered() { BG_CARD_HOVER } else { BG_CARD };
                    let border = if resp.hovered() { ACCENT_CYAN } else { BORDER_SUBTLE };
                    ui.painter()
                        .rect(rect, 7.0, bg, Stroke::new(1.0, border), egui::StrokeKind::Inside);

                    let thumb = Rect::from_min_size(
                        rect.min + Vec2::new(5.0, 5.0),
                        Vec2::new(rect.width() - 10.0, 42.0),
                    );
                    paint_vfx_thumbnail(ui.painter(), thumb, kind);

                    ui.painter().text(
                        Pos2::new(rect.left() + 6.0, rect.bottom() - 12.0),
                        egui::Align2::LEFT_CENTER,
                        kind.label(),
                        egui::FontId::proportional(10.0),
                        TEXT_PRIMARY,
                    );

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
                                state.status_message = format!("Applied {} to clip", kind.label());
                                state.mark_modified();
                            }
                        } else {
                            state.status_message = "Select a clip first to apply VFX".to_string();
                        }
                    }

                    if idx % 2 == 1 {
                        ui.end_row();
                    }
                }
            });
    });
}

fn draw_transitions_tab(ui: &mut Ui, state: &mut EditorState) {
    let matches = state.filtered_transitions();
    draw_drawer_header(ui, "Transitions", &format!("{} / 60 GPU", matches.len()));

    // Sleek dark search pill with vector magnifying glass icon
    egui::Frame::new()
        .fill(BG_INPUT)
        .stroke(Stroke::new(1.0, BORDER_SUBTLE))
        .corner_radius(6.0)
        .inner_margin(egui::Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let (sr, _) = ui.allocate_exact_size(Vec2::splat(13.0), Sense::hover());
                draw_icon(ui.painter(), sr, IconKind::Search, TEXT_MUTED);
                ui.add(
                    egui::TextEdit::singleline(&mut state.transition_search)
                        .hint_text("Search transitions…")
                        .frame(egui::Frame::NONE)
                        .desired_width(ui.available_width() - 18.0),
                );
                if !state.transition_search.is_empty() && ui.small_button("×").clicked() {
                    state.transition_search.clear();
                }
            });
        });

    ui.add_space(6.0);

    // Compact Horizontal Scrollable Category Filter Pills
    ScrollArea::horizontal()
        .id_salt("tr_cat_strip")
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                draw_filter_pill(ui, "All", state.transition_category.is_none(), || {
                    state.transition_category = None;
                });
                for cat in TransitionCategory::ALL {
                    let active = state.transition_category == Some(cat);
                    draw_filter_pill(ui, cat.label(), active, || {
                        state.transition_category = Some(cat);
                    });
                }
            });
        });

    ui.add_space(8.0);

    let time = ui.ctx().input(|i| i.time) as f32;

    ScrollArea::vertical()
        .id_salt("transitions_scroll")
        .show(ui, |ui| {
            let col_w = ((ui.available_width() - 8.0) * 0.5).max(94.0);
            egui::Grid::new("transitions_grid")
                .num_columns(2)
                .spacing([8.0, 8.0])
                .show(ui, |ui| {
                    for (idx, kind) in matches.iter().copied().enumerate() {
                        let (rect, resp) =
                            ui.allocate_exact_size(Vec2::new(col_w, 76.0), Sense::click_and_drag());

                        let hovered = resp.hovered();
                        if hovered {
                            ui.ctx().request_repaint();
                        }
                        let anim_p = if hovered {
                            (time * 0.85).fract()
                        } else {
                            0.48
                        };

                        let bg = if hovered { BG_CARD_HOVER } else { BG_CARD };
                        let border = if hovered {
                            Stroke::new(1.2, ACCENT_CYAN)
                        } else {
                            Stroke::new(1.0, BORDER_SUBTLE)
                        };
                        ui.painter()
                            .rect(rect, 7.0, bg, border, egui::StrokeKind::Inside);

                        let thumb = Rect::from_min_size(
                            rect.min + Vec2::new(5.0, 5.0),
                            Vec2::new(rect.width() - 10.0, 44.0),
                        );
                        paint_transition_thumbnail(ui.painter(), thumb, kind, anim_p);

                        // Subtle '+' quick-add badge in bottom-right of thumbnail on hover
                        if hovered {
                            let badge = Rect::from_min_size(
                                Pos2::new(thumb.right() - 18.0, thumb.bottom() - 18.0),
                                Vec2::splat(16.0),
                            );
                            ui.painter().rect_filled(badge, 4.0, ACCENT_CYAN);
                            draw_icon(
                                ui.painter(),
                                badge.shrink(3.5),
                                IconKind::Plus,
                                Color32::from_rgb(0x09, 0x10, 0x12),
                            );
                        }

                        ui.painter()
                            .with_clip_rect(rect.shrink(4.0))
                            .text(
                                Pos2::new(rect.left() + 6.0, rect.bottom() - 14.0),
                                egui::Align2::LEFT_CENTER,
                                kind.display_name(),
                                egui::FontId::proportional(10.5),
                                TEXT_PRIMARY,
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
    draw_drawer_header(ui, "Color Filters & LUTs", "Presets");
    let presets = [
        ("Neutral", ColorGrade::default(), [Color32::from_rgb(70, 74, 84), Color32::from_rgb(130, 134, 144)]),
        ("Cinematic Teal", ColorGrade::preset_cinematic(), [Color32::from_rgb(18, 92, 108), Color32::from_rgb(214, 126, 62)]),
        ("Vivid Pop", ColorGrade::preset_vivid(), [Color32::from_rgb(0, 186, 206), Color32::from_rgb(255, 78, 122)]),
        ("Noir B&W", ColorGrade::preset_noir(), [Color32::from_rgb(24, 24, 28), Color32::from_rgb(212, 212, 218)]),
        (
            "Golden Hour",
            ColorGrade {
                temp: 0.35,
                tint: 0.05,
                contrast: 0.14,
                highlights: 0.12,
                vibrance: 0.25,
                vignette: 0.2,
                ..Default::default()
            },
            [Color32::from_rgb(186, 86, 48), Color32::from_rgb(246, 192, 92)],
        ),
    ];

    ScrollArea::vertical().id_salt("filters_scroll").show(ui, |ui| {
        let col_w = ((ui.available_width() - 8.0) * 0.5).max(90.0);
        egui::Grid::new("filter_grid")
            .num_columns(2)
            .spacing([8.0, 8.0])
            .show(ui, |ui| {
                for (idx, (name, grade, colors)) in presets.iter().enumerate() {
                    let (rect, resp) =
                        ui.allocate_exact_size(Vec2::new(col_w, 70.0), Sense::click_and_drag());
                    let border = if resp.hovered() { ACCENT_CYAN } else { BORDER_SUBTLE };
                    ui.painter().rect(
                        rect,
                        7.0,
                        if resp.hovered() { BG_CARD_HOVER } else { BG_CARD },
                        Stroke::new(1.0, border),
                        egui::StrokeKind::Inside,
                    );

                    // Dual split-tone visual swatch
                    let thumb = Rect::from_min_size(
                        rect.min + Vec2::new(5.0, 5.0),
                        Vec2::new(rect.width() - 10.0, 40.0),
                    );
                    let left_half = Rect::from_min_max(thumb.min, Pos2::new(thumb.center().x, thumb.bottom()));
                    let right_half = Rect::from_min_max(Pos2::new(thumb.center().x, thumb.top()), thumb.max);
                    ui.painter().rect_filled(left_half, 4.0, colors[0]);
                    ui.painter().rect_filled(right_half, 4.0, colors[1]);
                    ui.painter().circle_filled(
                        thumb.center(),
                        10.0,
                        Color32::from_rgba_unmultiplied(255, 255, 255, 40),
                    );

                    ui.painter().text(
                        Pos2::new(rect.left() + 6.0, rect.bottom() - 12.0),
                        egui::Align2::LEFT_CENTER,
                        *name,
                        egui::FontId::proportional(10.5),
                        TEXT_PRIMARY,
                    );

                    if resp.drag_started() {
                        state.drag_payload =
                            Some(DragPayload::FilterPreset((*name).to_string(), grade.clone()));
                    }
                    if resp.clicked() {
                        if let Selection::Clip(cid) = state.selection {
                            let g = grade.clone();
                            if state.history.execute(
                                format!("Apply Filter: {name}"),
                                &mut state.project,
                                |p| {
                                    if let Some((_, clip)) = p.timeline.find_clip_mut(cid) {
                                        clip.color_grade = g;
                                        true
                                    } else {
                                        false
                                    }
                                },
                            ) {
                                state.status_message = format!("Applied filter {name}");
                                state.mark_modified();
                            }
                        } else {
                            state.status_message = "Select a clip first".to_string();
                        }
                    }
                    if idx % 2 == 1 {
                        ui.end_row();
                    }
                }
            });

        ui.add_space(10.0);
        egui::Frame::new()
            .fill(BG_CARD)
            .stroke(Stroke::new(1.0, BORDER_SUBTLE))
            .corner_radius(8.0)
            .inner_margin(10.0)
            .show(ui, |ui| {
                ui.label(RichText::new("Custom 3D LUT (.cube)").strong().size(11.5).color(ACCENT_CYAN));
                ui.add_space(4.0);
                ui.add(
                    egui::TextEdit::singleline(&mut state.lut_path_input)
                        .hint_text("/path/to/film.cube")
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(6.0);
                if ui.button("Apply 3D LUT to Selected Clip").clicked() {
                    let path = state.lut_path_input.trim().to_string();
                    if !path.is_empty() {
                        if let Selection::Clip(cid) = state.selection {
                            if state.history.execute("Apply 3D LUT", &mut state.project, |p| {
                                if let Some((_, clip)) = p.timeline.find_clip_mut(cid) {
                                    clip.color_grade.lut_path = Some(path.clone());
                                    clip.color_grade.lut_intensity = 1.0;
                                    true
                                } else {
                                    false
                                }
                            }) {
                                state.mark_modified();
                            }
                        }
                    }
                }
            });
    });
}

fn draw_adjustment_tab(ui: &mut Ui, state: &mut EditorState) {
    draw_drawer_header(ui, "Adjustment Layer", "Global Grade");
    egui::Frame::new()
        .fill(BG_CARD)
        .stroke(Stroke::new(1.0, BORDER_SUBTLE))
        .corner_radius(8.0)
        .inner_margin(12.0)
        .show(ui, |ui| {
            ui.label(
                RichText::new("Apply color grading, 3D LUTs, and GPU VFX non-destructively across every track beneath.")
                    .size(11.0)
                    .color(TEXT_SECONDARY),
            );
            ui.add_space(10.0);
            let resp = ui
                .add_sized(
                    [ui.available_width(), 34.0],
                    egui::Button::new(
                        RichText::new("+ Add Adjustment Layer")
                            .strong()
                            .color(Color32::from_rgb(0x09, 0x10, 0x12)),
                    )
                    .fill(ACCENT_CYAN)
                    .corner_radius(6.0),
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
                            .unwrap_or_else(|| {
                                p.timeline.add_track("Adjustment", TrackKind::Adjustment)
                            });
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
        });
}

fn draw_filter_pill(ui: &mut Ui, label: &str, active: bool, on_click: impl FnOnce()) {
    let text_col = if active {
        Color32::from_rgb(0x09, 0x10, 0x12)
    } else {
        TEXT_SECONDARY
    };
    let fill = if active { ACCENT_CYAN } else { BG_CARD };
    let resp = ui.add(
        egui::Button::new(RichText::new(label).size(10.5).color(text_col))
            .fill(fill)
            .stroke(Stroke::new(1.0, if active { ACCENT_CYAN } else { BORDER_SUBTLE }))
            .corner_radius(11.0),
    );
    if resp.clicked() {
        on_click();
    }
}

/// Paints a bespoke, animated procedural shader-style preview thumbnail for each transition.
fn paint_transition_thumbnail(
    painter: &egui::Painter,
    rect: Rect,
    kind: TransitionKind,
    p: f32,
) {
    let clip_painter = painter.with_clip_rect(rect);
    let col_a = Color32::from_rgb(0x1E, 0x35, 0x4A);
    let col_b = Color32::from_rgb(0x00, 0x9C, 0xA8);
    let glow = Color32::from_rgba_unmultiplied(0x00, 0xE5, 0xEE, 180);
    let warm = Color32::from_rgb(0xFF, 0x7A, 0x3D);
    let c = rect.center();
    let w = rect.width();
    let h = rect.height();

    // Base frame A
    clip_painter.rect_filled(rect, 4.0, col_a);

    match kind.category() {
        TransitionCategory::BasicAndFade => {
            let steps = 8;
            for i in 0..steps {
                let t = i as f32 / (steps - 1) as f32;
                let sub = Rect::from_min_max(
                    Pos2::new(rect.left() + t * w, rect.top()),
                    Pos2::new(rect.left() + (t + 1.0 / steps as f32) * w + 1.0, rect.bottom()),
                );
                let col = match kind {
                    TransitionKind::DipToBlack => {
                        let d = (t - 0.5).abs() * 2.0;
                        Color32::from_rgb((d * 30.0) as u8, (d * 130.0) as u8, (d * 155.0) as u8)
                    }
                    TransitionKind::DipToWhite | TransitionKind::ExposureBloomFade => {
                        let d = 1.0 - (t - 0.5).abs() * 2.0;
                        Color32::from_rgb(
                            (30.0 + d * 220.0) as u8,
                            (95.0 + d * 155.0) as u8,
                            (130.0 + d * 120.0) as u8,
                        )
                    }
                    TransitionKind::FilmBurn | TransitionKind::VintageSepiaFade => {
                        let d = 1.0 - (t - p).abs().min(1.0);
                        Color32::from_rgb(
                            (45.0 + d * 205.0) as u8,
                            (42.0 + d * 100.0) as u8,
                            (40.0 + (1.0 - d) * 65.0) as u8,
                        )
                    }
                    _ => Color32::from_rgb(
                        (30.0 * (1.0 - t)) as u8,
                        (53.0 + t * 125.0) as u8,
                        (74.0 + t * 112.0) as u8,
                    ),
                };
                clip_painter.rect_filled(sub, 0.0, col);
            }
            if kind == TransitionKind::AdditiveGlowDissolve || kind == TransitionKind::FilmBurn {
                clip_painter.circle_filled(
                    Pos2::new(rect.left() + p * w, c.y),
                    h * 0.42,
                    Color32::from_rgba_unmultiplied(255, 165, 80, 95),
                );
            }
        }

        TransitionCategory::CameraAndWhip => {
            let split_x = rect.left() + w * (0.2 + 0.6 * p);
            let b_rect = Rect::from_min_max(Pos2::new(split_x, rect.top()), rect.max);
            clip_painter.rect_filled(b_rect, 0.0, col_b);
            match kind {
                TransitionKind::Flip3D | TransitionKind::CubeRotate3D => {
                    let skew = 6.0;
                    let quad = vec![
                        Pos2::new(rect.left() + 8.0, rect.top() + skew),
                        Pos2::new(split_x, rect.top() + 2.0),
                        Pos2::new(split_x, rect.bottom() - 2.0),
                        Pos2::new(rect.left() + 8.0, rect.bottom() - skew),
                    ];
                    clip_painter.add(Shape::convex_polygon(
                        quad,
                        Color32::from_rgb(0x2A, 0x4E, 0x6B),
                        Stroke::new(1.0, glow),
                    ));
                }
                TransitionKind::SpinZoom | TransitionKind::DutchRollCut | TransitionKind::PendulumSwing => {
                    let ang = (p - 0.5) * 1.4;
                    let (sa, ca) = ang.sin_cos();
                    for r in [7.0_f32, 14.0] {
                        clip_painter.line_segment(
                            [c - Vec2::new(ca * r, sa * r), c + Vec2::new(ca * r, sa * r)],
                            Stroke::new(1.6, glow),
                        );
                    }
                    clip_painter.circle_stroke(c, 12.0, Stroke::new(1.2, glow));
                }
                _ => {
                    // Whip-pan / push directional motion streaks
                    for i in 0..4 {
                        let y = rect.top() + 8.0 + i as f32 * 9.0;
                        clip_painter.line_segment(
                            [Pos2::new(split_x - 18.0, y), Pos2::new(split_x + 12.0, y)],
                            Stroke::new(1.4, glow),
                        );
                    }
                }
            }
        }

        TransitionCategory::ZoomAndWarp => {
            clip_painter.rect_filled(rect, 4.0, Color32::from_rgb(0x16, 0x24, 0x36));
            for i in 1..=4 {
                let r = (i as f32 * 5.0 + p * 6.0) % 24.0;
                clip_painter.circle_stroke(c, r, Stroke::new(1.3, if i % 2 == 0 { glow } else { col_b }));
            }
            for i in 0..6 {
                let a = i as f32 * std::f32::consts::TAU / 6.0 + p * 1.5;
                let dir = Vec2::new(a.cos(), a.sin());
                clip_painter.line_segment([c + dir * 5.0, c + dir * 19.0], Stroke::new(1.0, glow));
            }
        }

        TransitionCategory::SlideAndSplit => {
            match kind {
                TransitionKind::DiagonalSlice | TransitionKind::PageCurl => {
                    let tri = vec![
                        Pos2::new(rect.left() + w * p, rect.top()),
                        rect.right_top(),
                        rect.right_bottom(),
                        Pos2::new(rect.left() + w * (p - 0.35).max(0.0), rect.bottom()),
                    ];
                    clip_painter.add(Shape::convex_polygon(tri, col_b, Stroke::new(1.0, glow)));
                }
                TransitionKind::BlindsVenetians => {
                    for i in 0..5 {
                        let y = rect.top() + i as f32 * (h / 5.0);
                        let slat = Rect::from_min_size(
                            Pos2::new(rect.left(), y),
                            Vec2::new(w, (h / 5.0) * p.clamp(0.25, 0.85)),
                        );
                        clip_painter.rect_filled(slat, 0.0, col_b);
                    }
                }
                TransitionKind::MosaicTilesFlip => {
                    for gx in 0..4 {
                        for gy in 0..2 {
                            if (gx + gy) % 2 == 0 {
                                let cell = Rect::from_min_size(
                                    Pos2::new(rect.left() + gx as f32 * (w * 0.25), rect.top() + gy as f32 * (h * 0.5)),
                                    Vec2::new(w * 0.23, h * 0.46),
                                );
                                clip_painter.rect_filled(cell, 2.0, col_b);
                            }
                        }
                    }
                }
                TransitionKind::SplitHorizontal => {
                    let band = Rect::from_center_size(c, Vec2::new(w, h * (0.25 + 0.5 * p)));
                    clip_painter.rect_filled(band, 0.0, col_b);
                }
                TransitionKind::SplitVertical | TransitionKind::BarnDoors => {
                    let band = Rect::from_center_size(c, Vec2::new(w * (0.25 + 0.5 * p), h));
                    clip_painter.rect_filled(band, 0.0, col_b);
                }
                _ => {
                    let b_rect = Rect::from_min_max(Pos2::new(rect.left() + w * (1.0 - p), rect.top()), rect.max);
                    clip_painter.rect_filled(b_rect, 0.0, col_b);
                    clip_painter.line_segment(
                        [Pos2::new(b_rect.left(), rect.top()), Pos2::new(b_rect.left(), rect.bottom())],
                        Stroke::new(1.5, TEXT_PRIMARY),
                    );
                }
            }
        }

        TransitionCategory::GlitchAndDigital => {
            clip_painter.rect_filled(rect, 4.0, Color32::from_rgb(0x14, 0x16, 0x1E));
            let bands = [(0.15, 0.35, ACCENT_CORAL), (0.42, 0.60, ACCENT_CYAN), (0.68, 0.85, col_b)];
            for (i, (y0, y1, col)) in bands.iter().enumerate() {
                let shift = ((p * 12.0 + i as f32 * 2.1).sin()) * 8.0;
                let r = Rect::from_min_max(
                    Pos2::new(rect.left() + 8.0 + shift, rect.top() + h * y0),
                    Pos2::new(rect.right() - 8.0 + shift, rect.top() + h * y1),
                );
                clip_painter.rect_filled(r, 1.5, col.linear_multiply(0.75));
            }
            for s in 0..6 {
                let sy = rect.top() + s as f32 * (h / 6.0);
                clip_painter.line_segment(
                    [Pos2::new(rect.left(), sy), Pos2::new(rect.right(), sy)],
                    Stroke::new(0.6, Color32::from_white_alpha(28)),
                );
            }
        }

        TransitionCategory::BlurAndLight => {
            let x = rect.left() + w * p;
            clip_painter.rect_filled(
                Rect::from_min_max(rect.min, Pos2::new(x, rect.bottom())),
                0.0,
                col_b.linear_multiply(0.75),
            );
            // Anamorphic light streak / bokeh glow
            clip_painter.circle_filled(Pos2::new(x, c.y), 14.0, Color32::from_rgba_unmultiplied(0, 224, 236, 75));
            clip_painter.circle_filled(Pos2::new(x, c.y), 6.0, Color32::from_rgba_unmultiplied(255, 255, 255, 190));
            clip_painter.line_segment(
                [Pos2::new(rect.left() + 4.0, c.y), Pos2::new(rect.right() - 4.0, c.y)],
                Stroke::new(1.5, glow),
            );
        }

        TransitionCategory::GeometricAndIris => {
            let r = 8.0 + p * 12.0;
            match kind {
                TransitionKind::DiamondWipe => {
                    let pts = vec![
                        Pos2::new(c.x, c.y - r),
                        Pos2::new(c.x + r * 1.25, c.y),
                        Pos2::new(c.x, c.y + r),
                        Pos2::new(c.x - r * 1.25, c.y),
                    ];
                    clip_painter.add(Shape::convex_polygon(pts, col_b, Stroke::new(1.2, glow)));
                }
                TransitionKind::ClockRadialSweep => {
                    let mut pts = vec![c];
                    for i in 0..=8 {
                        let a = -std::f32::consts::FRAC_PI_2 + (i as f32 / 8.0) * std::f32::consts::TAU * p.max(0.2);
                        pts.push(c + Vec2::new(a.cos(), a.sin()) * 24.0);
                    }
                    clip_painter.add(Shape::convex_polygon(pts, col_b, Stroke::NONE));
                }
                TransitionKind::StarburstWipe | TransitionKind::CrosshairShutter => {
                    let mut pts = Vec::new();
                    for i in 0..10 {
                        let a = i as f32 * std::f32::consts::TAU / 10.0 - std::f32::consts::FRAC_PI_2;
                        let rad = if i % 2 == 0 { r } else { r * 0.46 };
                        pts.push(c + Vec2::new(a.cos(), a.sin()) * rad);
                    }
                    clip_painter.add(Shape::closed_line(pts, Stroke::new(1.5, glow)));
                }
                TransitionKind::HexagonGridWipe => {
                    for ox in [-14.0_f32, 0.0, 14.0] {
                        let hc = Pos2::new(c.x + ox, c.y);
                        let pts: Vec<Pos2> = (0..6)
                            .map(|i| {
                                let a = i as f32 * std::f32::consts::TAU / 6.0;
                                hc + Vec2::new(a.cos(), a.sin()) * (6.0 + p * 3.0)
                            })
                            .collect();
                        clip_painter.add(Shape::convex_polygon(pts, col_b, Stroke::new(1.0, glow)));
                    }
                }
                _ => {
                    clip_painter.circle_filled(c, r, col_b);
                    clip_painter.circle_stroke(c, r, Stroke::new(1.2, glow));
                }
            }
        }

        TransitionCategory::LiquidAndOrganic => {
            // Organic flowing wave boundary
            let mut pts = vec![rect.left_top()];
            let segs = 12;
            for i in 0..=segs {
                let u = i as f32 / segs as f32;
                let wave = (u * 10.0 + p * 6.0).sin() * 5.0;
                let y = rect.top() + h * (0.25 + 0.5 * p) + wave;
                pts.push(Pos2::new(rect.left() + u * w, y));
            }
            pts.push(rect.right_top());
            let fill = if kind == TransitionKind::InkBleedSpread {
                warm
            } else {
                col_b
            };
            clip_painter.add(Shape::line(pts[1..pts.len() - 1].to_vec(), Stroke::new(2.0, glow)));
            clip_painter.circle_filled(Pos2::new(c.x - 10.0, c.y + 3.0), 7.0 + p * 6.0, fill.linear_multiply(0.8));
            clip_painter.circle_filled(Pos2::new(c.x + 12.0, c.y - 2.0), 5.0 + p * 7.0, fill.linear_multiply(0.65));
        }
    }

    // Crisp subtle inner border around thumbnail
    painter.rect_stroke(rect, 4.0, Stroke::new(1.0, BORDER_LIGHT.linear_multiply(0.5)), egui::StrokeKind::Inside);
}

fn paint_vfx_thumbnail(painter: &egui::Painter, rect: Rect, kind: VfxKind) {
    let cp = painter.with_clip_rect(rect);
    let c = rect.center();
    cp.rect_filled(rect, 4.0, Color32::from_rgb(0x16, 0x19, 0x22));

    match kind {
        VfxKind::ChromaticAberration => {
            cp.circle_stroke(c - Vec2::new(4.0, 0.0), 11.0, Stroke::new(1.8, ACCENT_CORAL));
            cp.circle_stroke(c + Vec2::new(4.0, 0.0), 11.0, Stroke::new(1.8, ACCENT_CYAN));
            cp.circle_stroke(c, 11.0, Stroke::new(1.4, TEXT_PRIMARY));
        }
        VfxKind::NeonGlow => {
            cp.circle_filled(c, 15.0, Color32::from_rgba_unmultiplied(0, 200, 215, 55));
            cp.circle_filled(c, 8.0, Color32::from_rgba_unmultiplied(0, 235, 245, 130));
            cp.circle_filled(c, 3.5, Color32::WHITE);
        }
        VfxKind::DirectionalMotionBlur | VfxKind::RadialMotionBlur => {
            for i in -2i32..=2 {
                let y = c.y + i as f32 * 5.0;
                cp.line_segment(
                    [Pos2::new(rect.left() + 8.0, y), Pos2::new(rect.right() - 8.0, y)],
                    Stroke::new(1.5, ACCENT_CYAN.linear_multiply(1.0 - (i.abs() as f32) * 0.2)),
                );
            }
        }
        VfxKind::ChromaKey => {
            cp.rect_filled(rect, 4.0, Color32::from_rgb(0x16, 0x7A, 0x3A));
            cp.circle_filled(c, 11.0, Color32::from_rgb(0x28, 0x2C, 0x36));
            cp.circle_stroke(c, 11.0, Stroke::new(1.4, ACCENT_CYAN));
        }
        VfxKind::Pixelate => {
            for x in 0..6 {
                for y in 0..3 {
                    let shade = 38 + ((x * 29 + y * 47) % 120) as u8;
                    let cell = Rect::from_min_size(
                        Pos2::new(rect.left() + x as f32 * (rect.width() / 6.0), rect.top() + y as f32 * (rect.height() / 3.0)),
                        Vec2::new(rect.width() / 6.0 - 1.0, rect.height() / 3.0 - 1.0),
                    );
                    cp.rect_filled(cell, 1.0, Color32::from_rgb(shade / 2, shade, shade.saturating_add(30)));
                }
            }
        }
        VfxKind::ThermalVision => {
            let cols = [
                Color32::from_rgb(28, 12, 92),
                Color32::from_rgb(168, 22, 148),
                Color32::from_rgb(245, 108, 24),
                Color32::from_rgb(252, 238, 126),
            ];
            for (i, col) in cols.iter().enumerate() {
                let seg = Rect::from_min_size(
                    Pos2::new(rect.left() + i as f32 * (rect.width() * 0.25), rect.top()),
                    Vec2::new(rect.width() * 0.26, rect.height()),
                );
                cp.rect_filled(seg, 0.0, *col);
            }
        }
        VfxKind::HalftoneComic => {
            for x in 0..6 {
                for y in 0..3 {
                    let pt = Pos2::new(
                        rect.left() + 8.0 + x as f32 * ((rect.width() - 16.0) / 5.0),
                        rect.top() + 8.0 + y as f32 * ((rect.height() - 16.0) / 2.0),
                    );
                    cp.circle_filled(pt, 2.5 + (x as f32 * 0.35), ACCENT_CYAN);
                }
            }
        }
        _ => {
            cp.circle_stroke(c, 11.0, Stroke::new(1.4, ACCENT_CYAN));
            cp.line_segment([c - Vec2::new(14.0, 0.0), c + Vec2::new(14.0, 0.0)], Stroke::new(1.0, ACCENT_CORAL));
            cp.line_segment([c - Vec2::new(0.0, 14.0), c + Vec2::new(0.0, 14.0)], Stroke::new(1.0, ACCENT_CORAL));
        }
    }
}
