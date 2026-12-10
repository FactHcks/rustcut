use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use rustcut_core::{
    CaptionAnimationStyle, ClipId, ColorGrade, CommandHistory, MediaId, Project, TimeUs,
    TransitionCategory, TransitionId, TransitionKind, VfxKind,
};
use rustcut_media::{
    extract_waveform_peaks_with_duration, probe_media, AsyncMediaDecoder, ExportSettings,
    TimelineAudioPlayer,
};
use rustcut_render::RenderEngine;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrowserTab {
    Media,
    Audio,
    Text,
    Captions,
    Effects,
    Transitions,
    Filters,
    Adjustment,
}

impl BrowserTab {
    pub const ALL: [BrowserTab; 8] = [
        BrowserTab::Media,
        BrowserTab::Audio,
        BrowserTab::Text,
        BrowserTab::Captions,
        BrowserTab::Effects,
        BrowserTab::Transitions,
        BrowserTab::Filters,
        BrowserTab::Adjustment,
    ];

    pub fn label(self) -> &'static str {
        match self {
            BrowserTab::Media => "Media",
            BrowserTab::Audio => "Audio",
            BrowserTab::Text => "Text",
            BrowserTab::Captions => "Captions",
            BrowserTab::Effects => "Effects",
            BrowserTab::Transitions => "Transitions",
            BrowserTab::Filters => "Filters",
            BrowserTab::Adjustment => "Adjustment",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoInspectorTab {
    Basic,
    Mask,
    Cutout,
    Speed,
    Animation,
    Color,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextInspectorTab {
    Style,
    Bubble,
    Animation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewportZoom {
    Fit,
    Pct50,
    Pct75,
    Pct100,
    Pct150,
}

impl ViewportZoom {
    pub const ALL: [ViewportZoom; 5] = [
        ViewportZoom::Fit,
        ViewportZoom::Pct50,
        ViewportZoom::Pct75,
        ViewportZoom::Pct100,
        ViewportZoom::Pct150,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ViewportZoom::Fit => "Fit",
            ViewportZoom::Pct50 => "50%",
            ViewportZoom::Pct75 => "75%",
            ViewportZoom::Pct100 => "100%",
            ViewportZoom::Pct150 => "150%",
        }
    }

    pub fn scale(self) -> Option<f32> {
        match self {
            ViewportZoom::Fit => None,
            ViewportZoom::Pct50 => Some(0.5),
            ViewportZoom::Pct75 => Some(0.75),
            ViewportZoom::Pct100 => Some(1.0),
            ViewportZoom::Pct150 => Some(1.5),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Selection {
    None,
    Clip(ClipId),
    Transition(TransitionId),
}

#[derive(Debug, Clone)]
pub enum DragPayload {
    Media(MediaId),
    Transition(TransitionKind),
    Vfx(VfxKind),
    FilterPreset(String, ColorGrade),
    TextPreset(String),
    AdjustmentLayer,
}

#[derive(Debug, Clone, Default)]
pub struct ExportJobStatus {
    pub running: bool,
    pub progress: f32,
    pub message: String,
    pub finished_ok: Option<bool>,
}

pub struct EditorState {
    pub project: Project,
    pub history: CommandHistory,
    pub project_path: Option<PathBuf>,
    pub auto_save_label: String,
    pub status_message: String,

    // Playback & Transport
    pub playhead_us: TimeUs,
    pub is_playing: bool,
    pub shuttle_speed: f32,
    pub last_frame_time: Option<f64>,

    // Navigation & Selection
    pub selection: Selection,
    pub browser_tab: BrowserTab,
    pub video_inspector_tab: VideoInspectorTab,
    pub text_inspector_tab: TextInspectorTab,

    // Searchable 7-category transitions filter
    pub transition_search: String,
    pub transition_category: Option<TransitionCategory>,

    // Drag-and-drop payload from browser -> timeline
    pub drag_payload: Option<DragPayload>,

    // Timeline UI controls
    pub timeline_px_per_sec: f32,
    pub timeline_scroll_x: f32,
    pub blade_tool_active: bool,
    pub dragging_clip_id: Option<ClipId>,
    pub dragging_clip_orig_start: TimeUs,
    pub dragging_clip_snapshot: Option<Project>,

    // Viewport gizmo & color scopes state
    pub gizmo_snap_x: bool,
    pub gizmo_snap_y: bool,
    pub gizmo_drag_snapshot: Option<Project>,
    pub show_gizmo: bool,
    pub viewport_zoom: ViewportZoom,
    pub show_rgb_scopes: bool,
    pub rgb_histogram: ([f32; 64], [f32; 64], [f32; 64]),

    // Modals & Inputs
    pub show_import_modal: bool,
    pub import_path_buf: String,
    pub import_error_message: Option<String>,
    pub show_capcut_modal: bool,
    pub capcut_path_buf: String,
    pub show_project_io_modal: bool,
    pub project_io_path_buf: String,
    pub show_export_modal: bool,
    pub export_settings: ExportSettings,
    pub export_job: Arc<Mutex<ExportJobStatus>>,

    // Captions settings
    pub caption_model_path: String,
    pub caption_script_text: String,
    pub caption_style: CaptionAnimationStyle,
    pub caption_status: String,

    // LUT quick input
    pub lut_path_input: String,

    // GPU Render, Real-Time Preview Audio & Non-Blocking Background Media Decode
    pub render_engine: Option<RenderEngine>,
    pub gpu_label: String,
    pub media_decoder: AsyncMediaDecoder,
    pub audio_player: TimelineAudioPlayer,
    pub master_volume: f32,
    pub master_muted: bool,
    pub bg_waveforms: Arc<Mutex<Vec<(MediaId, Vec<f32>)>>>,
    pub bg_proxies: Arc<Mutex<Vec<(MediaId, Result<PathBuf, String>)>>>,
    pub proxy_jobs_in_progress: HashSet<MediaId>,
    pub preview_texture: Option<egui::TextureHandle>,
    pub preview_dirty: bool,
    pub last_preview_time_us: TimeUs,
}

impl EditorState {
    pub fn new() -> Self {
        let project = Project::demo_project();
        let first_clip = project
            .timeline
            .tracks
            .first()
            .and_then(|t| t.clips.first())
            .map(|c| Selection::Clip(c.id))
            .unwrap_or(Selection::None);

        let (render_engine, gpu_label) = match RenderEngine::new_headless() {
            Ok(eng) => {
                let label = eng.adapter_summary();
                (Some(eng), label)
            }
            Err(e) => (None, format!("GPU Unavailable ({e})")),
        };

        let mut export_settings = ExportSettings::default();
        export_settings.aspect_ratio = project.aspect_ratio;
        export_settings.resolution = project.resolution;

        Self {
            project,
            history: CommandHistory::default(),
            project_path: None,
            auto_save_label: "Auto-saved".to_string(),
            status_message: "Ready — RustCut Studio".to_string(),
            playhead_us: 1_000_000,
            is_playing: false,
            shuttle_speed: 1.0,
            last_frame_time: None,
            selection: first_clip,
            browser_tab: BrowserTab::Transitions,
            video_inspector_tab: VideoInspectorTab::Basic,
            text_inspector_tab: TextInspectorTab::Style,
            transition_search: String::new(),
            transition_category: None,
            drag_payload: None,
            timeline_px_per_sec: 110.0,
            timeline_scroll_x: 0.0,
            blade_tool_active: false,
            dragging_clip_id: None,
            dragging_clip_orig_start: 0,
            dragging_clip_snapshot: None,
            gizmo_snap_x: false,
            gizmo_snap_y: false,
            gizmo_drag_snapshot: None,
            show_gizmo: true,
            viewport_zoom: ViewportZoom::Fit,
            show_rgb_scopes: false,
            rgb_histogram: ([0.0; 64], [0.0; 64], [0.0; 64]),
            show_import_modal: false,
            import_path_buf: String::new(),
            import_error_message: None,
            show_capcut_modal: false,
            capcut_path_buf: String::new(),
            show_project_io_modal: false,
            project_io_path_buf: "project.rustcut".to_string(),
            show_export_modal: false,
            export_settings,
            export_job: Arc::new(Mutex::new(ExportJobStatus::default())),
            caption_model_path: String::new(),
            caption_script_text: "Welcome to RustCut Studio! Native Rust GPU video editing."
                .to_string(),
            caption_style: CaptionAnimationStyle::PopInHighlight,
            caption_status: "Ready to generate word-timed captions".to_string(),
            lut_path_input: String::new(),
            render_engine,
            gpu_label,
            media_decoder: AsyncMediaDecoder::default(),
            audio_player: TimelineAudioPlayer::new(),
            master_volume: 1.0,
            master_muted: false,
            bg_waveforms: Arc::new(Mutex::new(Vec::new())),
            bg_proxies: Arc::new(Mutex::new(Vec::new())),
            proxy_jobs_in_progress: HashSet::new(),
            preview_texture: None,
            preview_dirty: true,
            last_preview_time_us: -1,
        }
    }

    /// Drains completed background waveform extractions, editing proxy builds, and newly decoded
    /// frames from the background streaming worker without ever blocking the UI thread.
    pub fn poll_background_tasks(&mut self, ctx: &egui::Context) {
        if self.media_decoder.poll_new_frames() {
            self.preview_dirty = true;
            ctx.request_repaint();
        }
        if self.media_decoder.is_decoding() || !self.proxy_jobs_in_progress.is_empty() {
            ctx.request_repaint_after(std::time::Duration::from_millis(32));
        }

        if let Ok(mut wf_queue) = self.bg_waveforms.try_lock() {
            for (media_id, peaks) in wf_queue.drain(..) {
                if let Some(asset) = self.project.media_pool.get_mut(&media_id) {
                    asset.waveform_peaks = peaks;
                    ctx.request_repaint();
                }
            }
        }

        if let Ok(mut px_queue) = self.bg_proxies.try_lock() {
            for (media_id, res) in px_queue.drain(..) {
                self.proxy_jobs_in_progress.remove(&media_id);
                match res {
                    Ok(proxy_path) => {
                        if let Some(asset) = self.project.media_pool.get_mut(&media_id) {
                            asset.proxy_path = Some(proxy_path);
                            self.status_message =
                                format!("Editing proxy ready for {}", asset.name);
                        }
                        self.media_decoder.clear_cache();
                        self.preview_dirty = true;
                        ctx.request_repaint();
                    }
                    Err(e) => {
                        self.status_message = format!("Proxy generation failed: {e}");
                    }
                }
            }
        }
    }

    pub fn start_proxy_generation(&mut self, media_id: MediaId) {
        if self.proxy_jobs_in_progress.contains(&media_id) {
            return;
        }
        let Some(asset) = self.project.media_pool.get(&media_id) else {
            return;
        };
        if !asset.path.exists() {
            self.status_message = "Cannot build proxy: source file not found on disk".to_string();
            return;
        }
        let source_path = asset.path.clone();
        let name = asset.name.clone();
        self.proxy_jobs_in_progress.insert(media_id);
        self.status_message = format!("Building 540p fast-scrub proxy for {name}…");

        let queue = Arc::clone(&self.bg_proxies);
        std::thread::spawn(move || {
            let res = rustcut_media::generate_edit_proxy(&source_path).map_err(|e| e.to_string());
            if let Ok(mut q) = queue.lock() {
                q.push((media_id, res));
            }
        });
    }

    /// Toggles preview playback and synchronizes real-time multi-track audio output.
    pub fn toggle_play(&mut self) {
        if self.is_playing {
            self.pause_playback();
        } else {
            let max_t = self.project.timeline.duration_us();
            if self.playhead_us >= max_t && max_t > 0 {
                self.playhead_us = 0;
            }
            self.is_playing = true;
            self.shuttle_speed = 1.0;
            self.last_frame_time = None;
            self.audio_player
                .start(&self.project, self.playhead_us, self.shuttle_speed);
        }
    }

    pub fn pause_playback(&mut self) {
        self.is_playing = false;
        self.shuttle_speed = 1.0;
        self.last_frame_time = None;
        self.audio_player.stop();
    }

    pub fn set_shuttle(&mut self, speed: f32) {
        self.is_playing = true;
        self.shuttle_speed = speed;
        self.last_frame_time = None;
        self.audio_player
            .start(&self.project, self.playhead_us, self.shuttle_speed);
    }

    pub fn seek_to(&mut self, time_us: TimeUs) {
        let max_t = self.project.timeline.duration_us().max(0);
        self.playhead_us = time_us.clamp(0, max_t);
        self.preview_dirty = true;
        if self.is_playing {
            self.audio_player
                .start(&self.project, self.playhead_us, self.shuttle_speed);
        }
    }

    pub fn sync_audio_if_playing(&mut self) {
        if self.is_playing {
            self.audio_player
                .start(&self.project, self.playhead_us, self.shuttle_speed);
        }
    }

    /// Imports any video, audio (MP3/WAV/FLAC/M4A/OGG), or image file non-blockingly.
    pub fn import_media_path(&mut self, path: PathBuf) -> Result<String, String> {
        if !path.exists() {
            return Err(format!("File not found: {}", path.display()));
        }
        let asset = probe_media(&path).map_err(|e| format!("{e}"))?;
        let name = asset.name.clone();
        let media_id = asset.id;
        let has_audio = asset.has_audio;
        let dur_us = asset.duration_us;
        let size_bytes = asset.file_size_bytes;

        self.history
            .execute(format!("Import Media: {name}"), &mut self.project, |p| {
                p.import_media(asset);
                true
            });

        if has_audio {
            let wf_queue = Arc::clone(&self.bg_waveforms);
            let wf_path = path.clone();
            std::thread::spawn(move || {
                if let Ok(peaks) =
                    extract_waveform_peaks_with_duration(&wf_path, 256, Some(dur_us))
                {
                    if let Ok(mut q) = wf_queue.lock() {
                        q.push((media_id, peaks));
                    }
                }
            });
        }

        let msg = if size_bytes >= 500 * 1024 * 1024 {
            let gb = size_bytes as f64 / (1024.0 * 1024.0 * 1024.0);
            format!(
                "Imported {name} ({gb:.1} GB) — click 'Proxy' in Media Pool for instant scrubbing"
            )
        } else {
            format!("Imported {name}")
        };
        self.status_message = msg.clone();
        self.mark_modified();
        Ok(msg)
    }

    /// Opens the native OS multi-file picker dialog (KDE/XDG Portal on Linux, Explorer on Windows).
    pub fn open_native_media_picker(&mut self) {
        if let Some(files) = rfd::FileDialog::new()
            .set_title("Import Video, Audio (MP3/WAV/FLAC), or Image")
            .add_filter(
                "Media Files",
                &[
                    "mp4", "mkv", "mov", "webm", "avi", "m4v", "mp3", "wav", "flac", "ogg", "opus",
                    "m4a", "aac", "png", "jpg", "jpeg", "webp",
                ],
            )
            .add_filter("Audio Files", &["mp3", "wav", "flac", "ogg", "opus", "m4a", "aac"])
            .add_filter("Video Files", &["mp4", "mkv", "mov", "webm", "avi", "m4v"])
            .pick_files()
        {
            let mut imported = 0usize;
            let mut last_err = None;
            for path in files {
                match self.import_media_path(path) {
                    Ok(_) => imported += 1,
                    Err(e) => last_err = Some(e),
                }
            }
            if imported > 1 {
                self.status_message = format!("Imported {imported} media files");
            } else if let Some(err) = last_err {
                self.status_message = format!("Import error: {err}");
            }
        }
    }

    pub fn mark_modified(&mut self) {
        self.preview_dirty = true;
        self.auto_save_label = if self.history.is_dirty() {
            "Unsaved changes".to_string()
        } else {
            "Auto-saved".to_string()
        };
    }

    /// Filters all 42 transitions by current search query and selected category.
    pub fn filtered_transitions(&self) -> Vec<TransitionKind> {
        let query = self.transition_search.trim().to_ascii_lowercase();
        TransitionKind::ALL
            .into_iter()
            .filter(|kind| {
                if let Some(cat) = self.transition_category {
                    if kind.category() != cat {
                        return false;
                    }
                }
                if query.is_empty() {
                    return true;
                }
                kind.display_name().to_ascii_lowercase().contains(&query)
                    || kind
                        .category()
                        .label()
                        .to_ascii_lowercase()
                        .contains(&query)
            })
            .collect()
    }

    pub fn split_at_playhead(&mut self) {
        let target_clip = match self.selection {
            Selection::Clip(id) => Some(id),
            _ => self
                .project
                .timeline
                .tracks
                .iter()
                .flat_map(|t| t.clips.iter())
                .find(|c| c.contains_time(self.playhead_us))
                .map(|c| c.id),
        };
        if let Some(clip_id) = target_clip {
            let t = self.playhead_us;
            let mut new_right = None;
            if self
                .history
                .execute("Blade Split", &mut self.project, |p| {
                    if let Some((_, right_id)) = p.timeline.blade_split(clip_id, t) {
                        new_right = Some(right_id);
                        true
                    } else {
                        false
                    }
                })
            {
                if let Some(rid) = new_right {
                    self.selection = Selection::Clip(rid);
                }
                self.status_message = "Split clip at playhead".to_string();
                self.mark_modified();
            }
        }
    }

    pub fn insert_freeze_frame_at_playhead(&mut self) {
        let target_clip = match self.selection {
            Selection::Clip(id) => Some(id),
            _ => self
                .project
                .timeline
                .tracks
                .iter()
                .flat_map(|t| t.clips.iter())
                .find(|c| c.contains_time(self.playhead_us))
                .map(|c| c.id),
        };
        if let Some(clip_id) = target_clip {
            let t = self.playhead_us;
            let mut created = None;
            if self
                .history
                .execute("Insert Freeze Frame", &mut self.project, |p| {
                    created = p.timeline.insert_freeze_frame(clip_id, t, 2_000_000);
                    created.is_some()
                })
            {
                if let Some(fid) = created {
                    self.selection = Selection::Clip(fid);
                }
                self.status_message = "Inserted 2.0s Freeze Frame".to_string();
                self.mark_modified();
            }
        }
    }

    pub fn duplicate_selected_clip(&mut self) {
        if let Selection::Clip(clip_id) = self.selection {
            let mut dup_id = None;
            if self
                .history
                .execute("Duplicate Clip", &mut self.project, |p| {
                    dup_id = p.timeline.duplicate_clip(clip_id);
                    dup_id.is_some()
                })
            {
                if let Some(id) = dup_id {
                    self.selection = Selection::Clip(id);
                }
                self.status_message = "Duplicated clip".to_string();
                self.mark_modified();
            }
        }
    }

    pub fn trim_start_to_playhead(&mut self) {
        if let Selection::Clip(clip_id) = self.selection {
            let t = self.playhead_us;
            if self
                .history
                .execute("Trim Start to Playhead (Q)", &mut self.project, |p| {
                    p.timeline.trim_start_to_playhead(clip_id, t)
                })
            {
                self.status_message = "Trimmed clip start to playhead".to_string();
                self.mark_modified();
            }
        }
    }

    pub fn trim_end_to_playhead(&mut self) {
        if let Selection::Clip(clip_id) = self.selection {
            let t = self.playhead_us;
            if self
                .history
                .execute("Trim End to Playhead (W)", &mut self.project, |p| {
                    p.timeline.trim_end_to_playhead(clip_id, t)
                })
            {
                self.status_message = "Trimmed clip end to playhead".to_string();
                self.mark_modified();
            }
        }
    }

    pub fn toggle_marker_at_playhead(&mut self) {
        let t = self.playhead_us;
        let idx = self.project.timeline.markers.len() + 1;
        let mut added = false;
        self.history
            .execute("Toggle Marker", &mut self.project, |p| {
                added = p.timeline.toggle_marker(t, format!("M{idx}"));
                true
            });
        self.status_message = if added {
            format!("Added marker M{idx}")
        } else {
            "Removed marker at playhead".to_string()
        };
        self.mark_modified();
    }

    pub fn delete_selected(&mut self, ripple: bool) {
        match self.selection {
            Selection::Clip(clip_id) => {
                let label = if ripple { "Ripple Delete Clip" } else { "Delete Clip" };
                if self.history.execute(label, &mut self.project, |p| {
                    p.timeline.delete_clip(clip_id, ripple)
                }) {
                    self.selection = Selection::None;
                    self.status_message = label.to_string();
                    self.mark_modified();
                }
            }
            Selection::Transition(tr_id) => {
                if self
                    .history
                    .execute("Remove Transition", &mut self.project, |p| {
                        p.timeline
                            .tracks
                            .iter_mut()
                            .any(|t| t.remove_transition(tr_id))
                    })
                {
                    self.selection = Selection::None;
                    self.status_message = "Removed transition".to_string();
                    self.mark_modified();
                }
            }
            Selection::None => {}
        }
    }

    pub fn apply_transition_to_nearest_junction(&mut self, kind: TransitionKind) {
        // If a transition is currently selected, replace its kind
        if let Selection::Transition(tr_id) = self.selection {
            if self.history.execute(
                format!("Set Transition: {}", kind.display_name()),
                &mut self.project,
                |p| {
                    if let Some((_, tr)) = p.timeline.find_transition_mut(tr_id) {
                        tr.kind = kind;
                        true
                    } else {
                        false
                    }
                },
            ) {
                self.status_message = format!("Applied {}", kind.display_name());
                self.mark_modified();
                return;
            }
        }

        // Otherwise attach to the junction closest to the playhead on the main track (or any track)
        let mut best: Option<(rustcut_core::TrackId, ClipId, ClipId, i64)> = None;
        for track in &self.project.timeline.tracks {
            for (l, r, jt) in track.adjacent_junctions() {
                let dist = (jt - self.playhead_us).abs();
                if best.is_none_or(|b| dist < b.3) {
                    best = Some((track.id, l, r, dist));
                }
            }
        }

        if let Some((track_id, l, r, _)) = best {
            let mut created_id = None;
            if self.history.execute(
                format!("Add Transition: {}", kind.display_name()),
                &mut self.project,
                |p| {
                    if let Some(track) = p.timeline.track_mut(track_id) {
                        created_id = Some(track.set_transition(l, r, kind, 500_000));
                        true
                    } else {
                        false
                    }
                },
            ) {
                if let Some(tid) = created_id {
                    self.selection = Selection::Transition(tid);
                }
                self.status_message = format!("Added {} transition", kind.display_name());
                self.mark_modified();
            }
        } else {
            self.status_message =
                "Place two adjacent clips on a track to attach a transition".to_string();
        }
    }
}

impl Default for EditorState {
    fn default() -> Self {
        Self::new()
    }
}
