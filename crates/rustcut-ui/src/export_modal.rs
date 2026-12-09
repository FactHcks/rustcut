use std::path::PathBuf;
use std::sync::Arc;

use egui::{Color32, RichText};
use rustcut_core::{
    import_capcut_draft_file, load_project, save_project, us_to_secs, AspectRatio, ProjectFormat,
    ResolutionTier,
};
use rustcut_media::{
    export_project, extract_waveform_peaks_with_duration, probe_media, MediaDecoder, VideoCodec,
};
use rustcut_render::RenderEngine;

use crate::state::EditorState;
use crate::theme::{ACCENT_CYAN, TEXT_SECONDARY};

pub fn draw_modals(ctx: &egui::Context, state: &mut EditorState) {
    draw_export_modal(ctx, state);
    draw_import_media_modal(ctx, state);
    draw_capcut_import_modal(ctx, state);
    draw_project_io_modal(ctx, state);
}

fn draw_export_modal(ctx: &egui::Context, state: &mut EditorState) {
    if !state.show_export_modal {
        return;
    }

    let mut open = state.show_export_modal;
    egui::Window::new("Export Video — RustCut")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_width(430.0)
        .show(ctx, |ui| {
            let job_snapshot = state.export_job.lock().unwrap().clone();

            ui.label(RichText::new("Quick Platform Presets").size(11.5).color(ACCENT_CYAN));
            ui.horizontal_wrapped(|ui| {
                if ui.small_button("TikTok / Reels (9:16 1080p 60)").clicked() {
                    state.export_settings.aspect_ratio = AspectRatio::Portrait9x16;
                    state.export_settings.resolution = ResolutionTier::P1080;
                    state.export_settings.fps = 60;
                    state.export_settings.bitrate_kbps = 14_000;
                }
                if ui.small_button("YouTube 4K (16:9 2160p 60)").clicked() {
                    state.export_settings.aspect_ratio = AspectRatio::Landscape16x9;
                    state.export_settings.resolution = ResolutionTier::Uhd4k2160;
                    state.export_settings.fps = 60;
                    state.export_settings.bitrate_kbps = 42_000;
                }
                if ui.small_button("YouTube 1080p (16:9 30)").clicked() {
                    state.export_settings.aspect_ratio = AspectRatio::Landscape16x9;
                    state.export_settings.resolution = ResolutionTier::P1080;
                    state.export_settings.fps = 30;
                    state.export_settings.bitrate_kbps = 12_000;
                }
                if ui.small_button("IG Feed (4:5 1080p 30)").clicked() {
                    state.export_settings.aspect_ratio = AspectRatio::Social4x5;
                    state.export_settings.resolution = ResolutionTier::P1080;
                    state.export_settings.fps = 30;
                    state.export_settings.bitrate_kbps = 10_000;
                }
            });
            ui.add_space(6.0);

            ui.label(RichText::new("Output File (.mp4)").size(11.5).color(TEXT_SECONDARY));
            let mut path_str = state.export_settings.output_path.to_string_lossy().into_owned();
            if ui
                .add(egui::TextEdit::singleline(&mut path_str).desired_width(f32::INFINITY))
                .changed()
            {
                state.export_settings.output_path = PathBuf::from(path_str);
            }

            ui.add_space(8.0);
            egui::Grid::new("export_grid")
                .num_columns(2)
                .spacing([14.0, 8.0])
                .show(ui, |ui| {
                    ui.label("Resolution");
                    egui::ComboBox::from_id_salt("exp_res")
                        .selected_text(state.export_settings.resolution.label())
                        .show_ui(ui, |ui| {
                            for tier in ResolutionTier::ALL {
                                ui.selectable_value(
                                    &mut state.export_settings.resolution,
                                    tier,
                                    tier.label(),
                                );
                            }
                        });
                    ui.end_row();

                    ui.label("Aspect Ratio");
                    egui::ComboBox::from_id_salt("exp_ar")
                        .selected_text(state.export_settings.aspect_ratio.label())
                        .show_ui(ui, |ui| {
                            for ar in AspectRatio::ALL {
                                ui.selectable_value(
                                    &mut state.export_settings.aspect_ratio,
                                    ar,
                                    ar.label(),
                                );
                            }
                        });
                    ui.end_row();

                    ui.label("Frame Rate");
                    ui.horizontal(|ui| {
                        for fps in [24u32, 30, 60] {
                            ui.selectable_value(
                                &mut state.export_settings.fps,
                                fps,
                                format!("{fps} fps"),
                            );
                        }
                    });
                    ui.end_row();

                    ui.label("Encoder");
                    egui::ComboBox::from_id_salt("exp_codec")
                        .selected_text(state.export_settings.codec.label())
                        .show_ui(ui, |ui| {
                            for codec in VideoCodec::ALL {
                                ui.selectable_value(
                                    &mut state.export_settings.codec,
                                    codec,
                                    codec.label(),
                                );
                            }
                        });
                    ui.end_row();

                    ui.label("Video Bitrate");
                    ui.add(
                        egui::Slider::new(&mut state.export_settings.bitrate_kbps, 2_000..=60_000)
                            .suffix(" kbps"),
                    );
                    ui.end_row();
                });

            let (w, h) = state
                .export_settings
                .aspect_ratio
                .dimensions(state.export_settings.resolution);
            let dur_s = us_to_secs(state.project.timeline.duration_us());
            let est_mb = ((state.export_settings.bitrate_kbps + state.export_settings.audio_bitrate_kbps)
                as f64
                * dur_s)
                / (8.0 * 1024.0);
            ui.add_space(6.0);
            ui.label(
                RichText::new(format!(
                    "Output: {w}x{h} @ {}fps • Duration: {dur_s:.1}s • Est. Size: {est_mb:.1} MB",
                    state.export_settings.fps
                ))
                .size(11.5)
                .color(TEXT_SECONDARY),
            );

            if job_snapshot.running || !job_snapshot.message.is_empty() {
                ui.add_space(8.0);
                ui.add(egui::ProgressBar::new(job_snapshot.progress).show_percentage());
                ui.label(RichText::new(&job_snapshot.message).size(11.5));
            }

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let can_start = !job_snapshot.running;
                if ui
                    .add_enabled(
                        can_start,
                        egui::Button::new(
                            RichText::new("  Start Export  ")
                                .strong()
                                .color(Color32::from_rgb(0x0B, 0x10, 0x12)),
                        )
                        .fill(ACCENT_CYAN),
                    )
                    .clicked()
                {
                    let project_clone = state.project.clone();
                    let settings_clone = state.export_settings.clone();
                    let job_arc = Arc::clone(&state.export_job);
                    {
                        let mut st = job_arc.lock().unwrap();
                        st.running = true;
                        st.progress = 0.0;
                        st.message = "Initializing Vulkan GPU & ffmpeg encoder…".to_string();
                        st.finished_ok = None;
                    }
                    std::thread::spawn(move || {
                        let res = RenderEngine::new_headless().map_err(|e| e.to_string()).and_then(
                            |mut engine| {
                                let mut decoder = MediaDecoder::default();
                                export_project(
                                    &project_clone,
                                    &settings_clone,
                                    &mut engine,
                                    &mut decoder,
                                    |p| {
                                        let mut st = job_arc.lock().unwrap();
                                        st.progress = p.fraction();
                                        st.message = format!(
                                            "Encoding frame {}/{} ({})…",
                                            p.frame_index,
                                            p.total_frames,
                                            p.codec_used.ffmpeg_encoder()
                                        );
                                    },
                                )
                                .map_err(|e| e.to_string())
                            },
                        );

                        let mut st = job_arc.lock().unwrap();
                        st.running = false;
                        match res {
                            Ok(codec) => {
                                st.progress = 1.0;
                                st.finished_ok = Some(true);
                                st.message = format!(
                                    "Export complete ({}) -> {}",
                                    codec.ffmpeg_encoder(),
                                    settings_clone.output_path.display()
                                );
                            }
                            Err(err) => {
                                st.finished_ok = Some(false);
                                st.message = format!("Export failed: {err}");
                            }
                        }
                    });
                }
            });
        });

    state.show_export_modal = open;
}

fn draw_import_media_modal(ctx: &egui::Context, state: &mut EditorState) {
    if !state.show_import_modal {
        return;
    }
    let mut open = state.show_import_modal;
    let mut close_after = false;
    egui::Window::new("Import Media File")
        .open(&mut open)
        .collapsible(false)
        .default_width(400.0)
        .show(ctx, |ui| {
            ui.label("Enter path to a local video, audio, or image file:");
            ui.add(
                egui::TextEdit::singleline(&mut state.import_path_buf)
                    .hint_text("/path/to/clip.mp4")
                    .desired_width(f32::INFINITY),
            );
            ui.add_space(6.0);
            if ui
                .add(
                    egui::Button::new(RichText::new("Probe & Import").color(Color32::BLACK))
                        .fill(ACCENT_CYAN),
                )
                .clicked()
            {
                let path = PathBuf::from(state.import_path_buf.trim());
                match probe_media(&path) {
                    Ok(asset) => {
                        let name = asset.name.clone();
                        let media_id = asset.id;
                        let has_audio = asset.has_audio;
                        let dur_us = asset.duration_us;
                        let size_bytes = asset.file_size_bytes;

                        state.history.execute(
                            format!("Import Media: {name}"),
                            &mut state.project,
                            |p| {
                                p.import_media(asset);
                                true
                            },
                        );

                        // Extract audio waveform asynchronously in bounded 64 KB chunks so 13+ GB clips import instantly!
                        if has_audio {
                            let wf_queue = Arc::clone(&state.bg_waveforms);
                            let wf_path = path.clone();
                            std::thread::spawn(move || {
                                if let Ok(peaks) = extract_waveform_peaks_with_duration(
                                    &wf_path,
                                    256,
                                    Some(dur_us),
                                ) {
                                    if let Ok(mut q) = wf_queue.lock() {
                                        q.push((media_id, peaks));
                                    }
                                }
                            });
                        }

                        if size_bytes >= 500 * 1024 * 1024 {
                            let gb = size_bytes as f64 / (1024.0 * 1024.0 * 1024.0);
                            state.status_message = format!(
                                "Imported {name} ({gb:.1} GB) — click 'Proxy' in Media Pool for instant scrubbing"
                            );
                        } else {
                            state.status_message = format!("Imported {name}");
                        }
                        state.mark_modified();
                        close_after = true;
                    }
                    Err(e) => {
                        state.status_message = format!("Import error: {e}");
                    }
                }
            }
        });
    state.show_import_modal = open && !close_after;
}

fn draw_capcut_import_modal(ctx: &egui::Context, state: &mut EditorState) {
    if !state.show_capcut_modal {
        return;
    }
    let mut open = state.show_capcut_modal;
    let mut close_after = false;
    egui::Window::new("Import CapCut draft_content.json")
        .open(&mut open)
        .collapsible(false)
        .default_width(420.0)
        .show(ctx, |ui| {
            ui.label("Path to CapCut Desktop `draft_content.json`:");
            ui.add(
                egui::TextEdit::singleline(&mut state.capcut_path_buf)
                    .hint_text("/path/to/draft_content.json")
                    .desired_width(f32::INFINITY),
            );
            ui.add_space(6.0);
            if ui
                .add(
                    egui::Button::new(RichText::new("Import CapCut Draft").color(Color32::BLACK))
                        .fill(ACCENT_CYAN),
                )
                .clicked()
            {
                let path = PathBuf::from(state.capcut_path_buf.trim());
                match import_capcut_draft_file(&path) {
                    Ok(imported) => {
                        state.project = imported;
                        state.history.clear();
                        state.playhead_us = 0;
                        state.status_message =
                            format!("Imported CapCut draft: {}", state.project.name);
                        state.mark_modified();
                        close_after = true;
                    }
                    Err(e) => {
                        state.status_message = format!("CapCut import error: {e}");
                    }
                }
            }
        });
    state.show_capcut_modal = open && !close_after;
}

fn draw_project_io_modal(ctx: &egui::Context, state: &mut EditorState) {
    if !state.show_project_io_modal {
        return;
    }
    let mut open = state.show_project_io_modal;
    let mut close_after = false;
    egui::Window::new("Save / Load .rustcut Project")
        .open(&mut open)
        .collapsible(false)
        .default_width(400.0)
        .show(ctx, |ui| {
            ui.label("Project file path:");
            ui.add(
                egui::TextEdit::singleline(&mut state.project_io_path_buf)
                    .desired_width(f32::INFINITY),
            );
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let path = PathBuf::from(state.project_io_path_buf.trim());
                if ui.button("Save JSON").clicked() {
                    match save_project(&state.project, &path, ProjectFormat::Json) {
                        Ok(()) => {
                            state.project_path = Some(path.clone());
                            state.history.mark_saved();
                            state.auto_save_label = "Saved (JSON)".to_string();
                            state.status_message = "Project saved as JSON".to_string();
                            close_after = true;
                        }
                        Err(e) => state.status_message = format!("Save failed: {e}"),
                    }
                }
                if ui.button("Save MessagePack").clicked() {
                    match save_project(&state.project, &path, ProjectFormat::MessagePack) {
                        Ok(()) => {
                            state.project_path = Some(path.clone());
                            state.history.mark_saved();
                            state.auto_save_label = "Saved (MsgPack)".to_string();
                            state.status_message = "Project saved as MessagePack".to_string();
                            close_after = true;
                        }
                        Err(e) => state.status_message = format!("Save failed: {e}"),
                    }
                }
                if ui.button("Load .rustcut").clicked() {
                    match load_project(&path) {
                        Ok(proj) => {
                            state.project = proj;
                            state.project_path = Some(path.clone());
                            state.history.clear();
                            state.playhead_us = 0;
                            state.status_message = "Project loaded".to_string();
                            state.mark_modified();
                            close_after = true;
                        }
                        Err(e) => state.status_message = format!("Load failed: {e}"),
                    }
                }
            });
        });
    state.show_project_io_modal = open && !close_after;
}
