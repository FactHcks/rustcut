use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use uuid::Uuid;

use crate::easing::{AnimatableProperty, EasingCurve, KeyframeMap};
use crate::effects::{AudioSettings, ClipMask, ColorGrade, TextStyle, Transform2D, VfxInstance};
use crate::speed::SpeedConfig;
use crate::time::{AspectRatio, PreviewProxyQuality, ResolutionTier, TimeUs};
use crate::transitions::{ClipAnimations, TransitionId, TransitionJunction, TransitionKind};

pub type MediaId = Uuid;
pub type TrackId = Uuid;
pub type ClipId = Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MediaKind {
    Video,
    Audio,
    Image,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MediaAsset {
    pub id: MediaId,
    pub name: String,
    pub path: PathBuf,
    pub kind: MediaKind,
    pub duration_us: TimeUs,
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub has_audio: bool,
    pub sample_rate: u32,
    pub channels: u16,
    /// Optional pre-extracted normalized waveform peaks (`0.0..=1.0`).
    pub waveform_peaks: Vec<f32>,
    /// Optional color swatch for synthetic/demo clips when no file is on disk.
    pub placeholder_rgba: [u8; 4],
    /// Optional lightweight editing proxy path (used for fast preview scrubbing; export uses `path`).
    #[serde(default)]
    pub proxy_path: Option<PathBuf>,
    /// Source file size in bytes (used to detect multi-GB clips and suggest editing proxies).
    #[serde(default)]
    pub file_size_bytes: u64,
}

impl MediaAsset {
    /// Returns the lightweight proxy path if present on disk, otherwise the original source path.
    pub fn preview_path(&self) -> &std::path::Path {
        if let Some(ref p) = self.proxy_path {
            if p.exists() {
                return p.as_path();
            }
        }
        self.path.as_path()
    }

    pub fn new_video(name: impl Into<String>, path: PathBuf, duration_us: TimeUs, width: u32, height: u32, fps: f64) -> Self {
        Self {
            id: Uuid::new_v4(),
            name: name.into(),
            path,
            kind: MediaKind::Video,
            duration_us,
            width,
            height,
            fps,
            has_audio: true,
            sample_rate: 48_000,
            channels: 2,
            waveform_peaks: Vec::new(),
            placeholder_rgba: [36, 132, 168, 255],
            proxy_path: None,
            file_size_bytes: 0,
        }
    }

    pub fn new_audio(name: impl Into<String>, path: PathBuf, duration_us: TimeUs) -> Self {
        Self {
            id: Uuid::new_v4(),
            name: name.into(),
            path,
            kind: MediaKind::Audio,
            duration_us,
            width: 0,
            height: 0,
            fps: 0.0,
            has_audio: true,
            sample_rate: 48_000,
            channels: 2,
            waveform_peaks: Vec::new(),
            placeholder_rgba: [0, 196, 204, 255],
            proxy_path: None,
            file_size_bytes: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TrackKind {
    MainVideo,
    OverlayVideo,
    Audio,
    Text,
    Sticker,
    Adjustment,
}

impl TrackKind {
    pub fn label(self) -> &'static str {
        match self {
            TrackKind::MainVideo => "Main Video",
            TrackKind::OverlayVideo => "Overlay",
            TrackKind::Audio => "Audio",
            TrackKind::Text => "Text",
            TrackKind::Sticker => "Sticker",
            TrackKind::Adjustment => "Adjustment",
        }
    }

    pub fn is_visual(self) -> bool {
        !matches!(self, TrackKind::Audio)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ClipKind {
    Video,
    Image,
    Audio,
    Text,
    Sticker,
    Adjustment,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Clip {
    pub id: ClipId,
    pub name: String,
    pub kind: ClipKind,
    pub media_id: Option<MediaId>,
    pub timeline_start_us: TimeUs,
    pub duration_us: TimeUs,
    pub source_in_us: TimeUs,
    pub source_out_us: TimeUs,
    pub transform: Transform2D,
    #[serde(default)]
    pub mask: ClipMask,
    pub color_grade: ColorGrade,
    pub vfx: Vec<VfxInstance>,
    pub audio: AudioSettings,
    pub speed: SpeedConfig,
    #[serde(default)]
    pub reversed: bool,
    #[serde(default)]
    pub freeze_frame_source_us: Option<TimeUs>,
    pub animations: ClipAnimations,
    pub text: Option<TextStyle>,
    pub keyframes: KeyframeMap,
    /// Accent color for visual differentiation on the timeline.
    pub clip_color: [u8; 4],
}

impl Clip {
    pub fn new_video(name: impl Into<String>, media_id: Option<MediaId>, start_us: TimeUs, duration_us: TimeUs) -> Self {
        Self {
            id: Uuid::new_v4(),
            name: name.into(),
            kind: ClipKind::Video,
            media_id,
            timeline_start_us: start_us,
            duration_us,
            source_in_us: 0,
            source_out_us: duration_us,
            transform: Transform2D::default(),
            mask: ClipMask::default(),
            color_grade: ColorGrade::default(),
            vfx: Vec::new(),
            audio: AudioSettings::default(),
            speed: SpeedConfig::default(),
            reversed: false,
            freeze_frame_source_us: None,
            animations: ClipAnimations::default(),
            text: None,
            keyframes: KeyframeMap::default(),
            clip_color: [44, 114, 148, 255],
        }
    }

    pub fn new_audio(name: impl Into<String>, media_id: Option<MediaId>, start_us: TimeUs, duration_us: TimeUs) -> Self {
        let mut c = Self::new_video(name, media_id, start_us, duration_us);
        c.kind = ClipKind::Audio;
        c.clip_color = [32, 138, 118, 255];
        c
    }

    pub fn new_text(name: impl Into<String>, content: impl Into<String>, start_us: TimeUs, duration_us: TimeUs) -> Self {
        let mut c = Self::new_video(name, None, start_us, duration_us);
        c.kind = ClipKind::Text;
        c.text = Some(TextStyle {
            content: content.into(),
            ..Default::default()
        });
        c.clip_color = [166, 98, 52, 255];
        c
    }

    pub fn new_adjustment(name: impl Into<String>, start_us: TimeUs, duration_us: TimeUs) -> Self {
        let mut c = Self::new_video(name, None, start_us, duration_us);
        c.kind = ClipKind::Adjustment;
        c.clip_color = [126, 78, 168, 255];
        c
    }

    #[inline]
    pub fn timeline_end_us(&self) -> TimeUs {
        self.timeline_start_us + self.duration_us
    }

    #[inline]
    pub fn contains_time(&self, time_us: TimeUs) -> bool {
        time_us >= self.timeline_start_us && time_us < self.timeline_end_us()
    }

    /// Evaluates the clip's transform at timeline timestamp `time_us`, combining base properties,
    /// keyframe curves, and In/Out/Combo animations.
    pub fn evaluate_transform(&self, time_us: TimeUs) -> Transform2D {
        let local = (time_us - self.timeline_start_us).clamp(0, self.duration_us);
        let anim = self.animations.evaluate(local, self.duration_us);

        let pos_x = self
            .keyframes
            .evaluate(&AnimatableProperty::PositionX, local, self.transform.position[0])
            + anim.translate[0];
        let pos_y = self
            .keyframes
            .evaluate(&AnimatableProperty::PositionY, local, self.transform.position[1])
            + anim.translate[1];
        let scale_x = self
            .keyframes
            .evaluate(&AnimatableProperty::ScaleX, local, self.transform.scale[0])
            * anim.scale_mul[0];
        let scale_y = self
            .keyframes
            .evaluate(&AnimatableProperty::ScaleY, local, self.transform.scale[1])
            * anim.scale_mul[1];
        let rotation = self
            .keyframes
            .evaluate(&AnimatableProperty::Rotation, local, self.transform.rotation_deg)
            + anim.rotation_deg;
        let anchor_x = self
            .keyframes
            .evaluate(&AnimatableProperty::AnchorX, local, self.transform.anchor[0]);
        let anchor_y = self
            .keyframes
            .evaluate(&AnimatableProperty::AnchorY, local, self.transform.anchor[1]);
        let opacity = (self
            .keyframes
            .evaluate(&AnimatableProperty::Opacity, local, self.transform.opacity)
            * anim.opacity_mul)
            .clamp(0.0, 1.0);

        Transform2D {
            position: [pos_x, pos_y],
            scale: [scale_x, scale_y],
            rotation_deg: rotation,
            anchor: [anchor_x, anchor_y],
            tilt_deg: self.transform.tilt_deg,
            opacity,
            blend_mode: self.transform.blend_mode,
            flip_x: self.transform.flip_x,
            flip_y: self.transform.flip_y,
        }
    }

    /// Evaluates source media timestamp for this clip at timeline timestamp `time_us`,
    /// respecting Freeze Frame lock and Reverse Playback.
    pub fn evaluate_source_time_us(&self, time_us: TimeUs) -> TimeUs {
        if let Some(frozen_us) = self.freeze_frame_source_us {
            return frozen_us;
        }
        let local = (time_us - self.timeline_start_us).clamp(0, self.duration_us);
        let mapped = self.speed.map_timeline_to_source_us(
            local,
            self.duration_us,
            self.source_in_us,
            self.source_out_us,
        );
        if self.reversed {
            let offset = (mapped - self.source_in_us).max(0);
            (self.source_out_us - offset).clamp(self.source_in_us, self.source_out_us.max(self.source_in_us))
        } else {
            mapped
        }
    }

    /// Evaluates effective audio gain including keyframes and fade-in/out.
    pub fn evaluate_audio_gain(&self, time_us: TimeUs) -> f32 {
        let local = (time_us - self.timeline_start_us).clamp(0, self.duration_us);
        let db = self
            .keyframes
            .evaluate(&AnimatableProperty::Volume, local, self.audio.volume_db);
        let mut temp = self.audio.clone();
        temp.volume_db = db;
        temp.envelope_gain(local, self.duration_us)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Track {
    pub id: TrackId,
    pub name: String,
    pub kind: TrackKind,
    pub muted: bool,
    pub hidden: bool,
    pub locked: bool,
    pub height: f32,
    pub clips: Vec<Clip>,
    pub transitions: Vec<TransitionJunction>,
}

impl Track {
    pub fn new(name: impl Into<String>, kind: TrackKind) -> Self {
        let height = match kind {
            TrackKind::MainVideo => 64.0,
            TrackKind::OverlayVideo => 52.0,
            TrackKind::Audio => 48.0,
            TrackKind::Text | TrackKind::Sticker => 36.0,
            TrackKind::Adjustment => 34.0,
        };
        Self {
            id: Uuid::new_v4(),
            name: name.into(),
            kind,
            muted: false,
            hidden: false,
            locked: false,
            height,
            clips: Vec::new(),
            transitions: Vec::new(),
        }
    }

    pub fn sort_clips(&mut self) {
        self.clips.sort_by_key(|c| c.timeline_start_us);
    }

    /// Closes all gaps and resolves overlaps sequentially on a magnetic track.
    pub fn pack_magnetically(&mut self) {
        self.sort_clips();
        let mut cursor: TimeUs = 0;
        for clip in &mut self.clips {
            clip.timeline_start_us = cursor;
            cursor += clip.duration_us;
        }
        self.prune_invalid_transitions();
    }

    /// Returns pairs `(left_clip_id, right_clip_id, junction_time_us)` for adjacent clips on this track.
    pub fn adjacent_junctions(&self) -> Vec<(ClipId, ClipId, TimeUs)> {
        let mut sorted: Vec<&Clip> = self.clips.iter().collect();
        sorted.sort_by_key(|c| c.timeline_start_us);
        let mut junctions = Vec::new();
        for pair in sorted.windows(2) {
            let left = pair[0];
            let right = pair[1];
            // Consider clips adjacent if gap <= 20ms (magnetic adjacency tolerance)
            if (right.timeline_start_us - left.timeline_end_us()).abs() <= 20_000 {
                junctions.push((left.id, right.id, left.timeline_end_us()));
            }
        }
        junctions
    }

    pub fn transition_between(&self, left_id: ClipId, right_id: ClipId) -> Option<&TransitionJunction> {
        self.transitions
            .iter()
            .find(|t| t.left_clip_id == left_id && t.right_clip_id == right_id)
    }

    pub fn transition_between_mut(
        &mut self,
        left_id: ClipId,
        right_id: ClipId,
    ) -> Option<&mut TransitionJunction> {
        self.transitions
            .iter_mut()
            .find(|t| t.left_clip_id == left_id && t.right_clip_id == right_id)
    }

    pub fn set_transition(
        &mut self,
        left_id: ClipId,
        right_id: ClipId,
        kind: TransitionKind,
        duration_us: TimeUs,
    ) -> TransitionId {
        // Clamp transition duration so it never exceeds either neighbor clip
        let left_dur = self
            .clips
            .iter()
            .find(|c| c.id == left_id)
            .map_or(duration_us, |c| c.duration_us);
        let right_dur = self
            .clips
            .iter()
            .find(|c| c.id == right_id)
            .map_or(duration_us, |c| c.duration_us);
        let max_dur = left_dur.min(right_dur).max(50_000);
        let clamped_dur = duration_us.clamp(50_000, max_dur);

        if let Some(existing) = self.transition_between_mut(left_id, right_id) {
            existing.kind = kind;
            existing.duration_us = clamped_dur;
            return existing.id;
        }
        let mut junction = TransitionJunction::new(left_id, right_id, kind);
        junction.duration_us = clamped_dur;
        let id = junction.id;
        self.transitions.push(junction);
        id
    }

    pub fn remove_transition(&mut self, transition_id: TransitionId) -> bool {
        let before = self.transitions.len();
        self.transitions.retain(|t| t.id != transition_id);
        self.transitions.len() != before
    }

    pub fn prune_invalid_transitions(&mut self) {
        let valid_pairs = self.adjacent_junctions();
        self.transitions.retain(|tr| {
            valid_pairs
                .iter()
                .any(|(l, r, _)| *l == tr.left_clip_id && *r == tr.right_clip_id)
        });
    }
}

/// Active transition evaluated at a specific playhead time.
#[derive(Debug, Clone)]
pub struct ActiveTransition<'a> {
    pub track_id: TrackId,
    pub junction: &'a TransitionJunction,
    pub left_clip: &'a Clip,
    pub right_clip: &'a Clip,
    pub progress: f32,
}

/// Evaluated visual layer at a playhead timestamp, ordered bottom-to-top for compositing.
#[derive(Debug, Clone)]
pub enum EvaluatedLayer<'a> {
    SingleClip {
        track_id: TrackId,
        track_kind: TrackKind,
        clip: &'a Clip,
        transform: Transform2D,
        source_time_us: TimeUs,
    },
    Transition {
        track_id: TrackId,
        track_kind: TrackKind,
        junction: &'a TransitionJunction,
        left_clip: &'a Clip,
        right_clip: &'a Clip,
        left_transform: Transform2D,
        right_transform: Transform2D,
        left_source_us: TimeUs,
        right_source_us: TimeUs,
        progress: f32,
    },
    Adjustment {
        track_id: TrackId,
        clip: &'a Clip,
        opacity: f32,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Timeline {
    pub fps: f64,
    pub magnetic_main_track: bool,
    pub magnet_snap_enabled: bool,
    pub tracks: Vec<Track>,
    pub markers: Vec<(TimeUs, String)>,
}

impl Default for Timeline {
    fn default() -> Self {
        Self {
            fps: 30.0,
            magnetic_main_track: true,
            magnet_snap_enabled: true,
            tracks: vec![
                Track::new("Main Video", TrackKind::MainVideo),
                Track::new("Overlay 1", TrackKind::OverlayVideo),
                Track::new("Text 1", TrackKind::Text),
                Track::new("Audio 1", TrackKind::Audio),
            ],
            markers: Vec::new(),
        }
    }
}

impl Timeline {
    pub fn duration_us(&self) -> TimeUs {
        self.tracks
            .iter()
            .flat_map(|t| t.clips.iter())
            .map(|c| c.timeline_end_us())
            .max()
            .unwrap_or(0)
    }

    pub fn main_video_track_id(&self) -> Option<TrackId> {
        self.tracks
            .iter()
            .find(|t| t.kind == TrackKind::MainVideo)
            .map(|t| t.id)
    }

    pub fn add_track(&mut self, name: impl Into<String>, kind: TrackKind) -> TrackId {
        let track = Track::new(name, kind);
        let id = track.id;
        self.tracks.push(track);
        id
    }

    pub fn track(&self, track_id: TrackId) -> Option<&Track> {
        self.tracks.iter().find(|t| t.id == track_id)
    }

    pub fn track_mut(&mut self, track_id: TrackId) -> Option<&mut Track> {
        self.tracks.iter_mut().find(|t| t.id == track_id)
    }

    pub fn find_clip(&self, clip_id: ClipId) -> Option<(TrackId, &Clip)> {
        for track in &self.tracks {
            if let Some(clip) = track.clips.iter().find(|c| c.id == clip_id) {
                return Some((track.id, clip));
            }
        }
        None
    }

    pub fn find_clip_mut(&mut self, clip_id: ClipId) -> Option<(TrackId, &mut Clip)> {
        for track in &mut self.tracks {
            let tid = track.id;
            if let Some(clip) = track.clips.iter_mut().find(|c| c.id == clip_id) {
                return Some((tid, clip));
            }
        }
        None
    }

    pub fn find_transition(&self, transition_id: TransitionId) -> Option<(TrackId, &TransitionJunction)> {
        for track in &self.tracks {
            if let Some(tr) = track.transitions.iter().find(|t| t.id == transition_id) {
                return Some((track.id, tr));
            }
        }
        None
    }

    pub fn find_transition_mut(
        &mut self,
        transition_id: TransitionId,
    ) -> Option<(TrackId, &mut TransitionJunction)> {
        for track in &mut self.tracks {
            let tid = track.id;
            if let Some(tr) = track.transitions.iter_mut().find(|t| t.id == transition_id) {
                return Some((tid, tr));
            }
        }
        None
    }

    pub fn add_clip(&mut self, track_id: TrackId, mut clip: Clip) -> Option<ClipId> {
        let magnetic = self.magnetic_main_track;
        let track = self.track_mut(track_id)?;
        if track.locked {
            return None;
        }
        let id = clip.id;
        if magnetic && track.kind == TrackKind::MainVideo {
            let end = track
                .clips
                .iter()
                .map(|c| c.timeline_end_us())
                .max()
                .unwrap_or(0);
            if clip.timeline_start_us < 0 || clip.timeline_start_us == 0 && !track.clips.is_empty() {
                clip.timeline_start_us = end;
            }
            track.clips.push(clip);
            track.pack_magnetically();
        } else {
            clip.timeline_start_us = clip.timeline_start_us.max(0);
            track.clips.push(clip);
            track.sort_clips();
        }
        Some(id)
    }

    /// Magnetic snap helper: snaps `candidate_us` to nearby clip edges, markers, playhead, or 0.
    pub fn snap_time_us(
        &self,
        candidate_us: TimeUs,
        threshold_us: TimeUs,
        playhead_us: TimeUs,
        ignore_clip_id: Option<ClipId>,
    ) -> TimeUs {
        if !self.magnet_snap_enabled {
            return candidate_us.max(0);
        }
        let mut best = candidate_us.max(0);
        let mut best_dist = threshold_us + 1;

        let mut check = |target: TimeUs| {
            let dist = (candidate_us - target).abs();
            if dist <= threshold_us && dist < best_dist {
                best_dist = dist;
                best = target.max(0);
            }
        };

        check(0);
        check(playhead_us);
        for (m_us, _) in &self.markers {
            check(*m_us);
        }
        for track in &self.tracks {
            for clip in &track.clips {
                if Some(clip.id) == ignore_clip_id {
                    continue;
                }
                check(clip.timeline_start_us);
                check(clip.timeline_end_us());
            }
        }
        best
    }

    /// Blade split: splits `clip_id` at `split_time_us` into two adjacent clips, preserving source
    /// ranges and splitting keyframes cleanly across both halves.
    pub fn blade_split(&mut self, clip_id: ClipId, split_time_us: TimeUs) -> Option<(ClipId, ClipId)> {
        let min_clip_us: TimeUs = 50_000; // 50ms minimum split fragment
        for track in &mut self.tracks {
            if track.locked {
                continue;
            }
            if let Some(idx) = track.clips.iter().position(|c| c.id == clip_id) {
                let orig = track.clips[idx].clone();
                let local = split_time_us - orig.timeline_start_us;
                if local < min_clip_us || orig.duration_us - local < min_clip_us {
                    return None;
                }

                let split_src_us = orig.evaluate_source_time_us(split_time_us);
                let (left_kf, right_kf) = orig.keyframes.split_at(local);

                let mut left = orig.clone();
                left.duration_us = local;
                left.source_out_us = split_src_us;
                left.keyframes = left_kf;

                let mut right = orig.clone();
                right.id = Uuid::new_v4();
                right.name = format!("{} (2)", orig.name);
                right.timeline_start_us = split_time_us;
                right.duration_us = orig.duration_us - local;
                right.source_in_us = split_src_us;
                right.keyframes = right_kf;

                let right_id = right.id;
                track.clips[idx] = left;
                track.clips.insert(idx + 1, right);

                // Any transition that previously ended on `orig` on its right stays on `left`;
                // any transition that started on `orig` on its left now starts on `right`!
                for tr in &mut track.transitions {
                    if tr.left_clip_id == orig.id {
                        tr.left_clip_id = right_id;
                    }
                }
                track.prune_invalid_transitions();
                return Some((orig.id, right_id));
            }
        }
        None
    }

    /// Deletes a clip. If `ripple` is true (or on a magnetic main video track), shifts subsequent
    /// clips on that track left to close the gap.
    pub fn delete_clip(&mut self, clip_id: ClipId, ripple: bool) -> bool {
        let magnetic_main = self.magnetic_main_track;
        for track in &mut self.tracks {
            if track.locked {
                continue;
            }
            if let Some(idx) = track.clips.iter().position(|c| c.id == clip_id) {
                let removed = track.clips.remove(idx);
                if ripple || (magnetic_main && track.kind == TrackKind::MainVideo) {
                    let shift = removed.duration_us;
                    for clip in &mut track.clips {
                        if clip.timeline_start_us >= removed.timeline_end_us() {
                            clip.timeline_start_us = (clip.timeline_start_us - shift).max(0);
                        }
                    }
                    if magnetic_main && track.kind == TrackKind::MainVideo {
                        track.pack_magnetically();
                    }
                }
                track.prune_invalid_transitions();
                return true;
            }
        }
        false
    }

    /// Moves a clip to a new start time (and optionally another compatible track).
    pub fn move_clip(&mut self, clip_id: ClipId, new_start_us: TimeUs) -> bool {
        let magnetic_main = self.magnetic_main_track;
        for track in &mut self.tracks {
            if track.locked {
                continue;
            }
            if let Some(clip) = track.clips.iter_mut().find(|c| c.id == clip_id) {
                clip.timeline_start_us = new_start_us.max(0);
                if magnetic_main && track.kind == TrackKind::MainVideo {
                    track.pack_magnetically();
                } else {
                    track.sort_clips();
                    track.prune_invalid_transitions();
                }
                return true;
            }
        }
        false
    }

    /// Trims clip start or end while respecting source bounds.
    pub fn trim_clip(&mut self, clip_id: ClipId, new_start_us: TimeUs, new_duration_us: TimeUs) -> bool {
        let magnetic_main = self.magnetic_main_track;
        let clamped_dur = new_duration_us.max(50_000);
        for track in &mut self.tracks {
            if track.locked {
                continue;
            }
            if let Some(clip) = track.clips.iter_mut().find(|c| c.id == clip_id) {
                let delta_start = new_start_us - clip.timeline_start_us;
                clip.timeline_start_us = new_start_us.max(0);
                clip.source_in_us = (clip.source_in_us + delta_start).max(0);
                clip.duration_us = clamped_dur;
                clip.source_out_us =
                    clip.source_in_us + (clamped_dur as f64 * clip.speed.clamped_rate() as f64).round() as TimeUs;
                if magnetic_main && track.kind == TrackKind::MainVideo {
                    track.pack_magnetically();
                } else {
                    track.sort_clips();
                    track.prune_invalid_transitions();
                }
                return true;
            }
        }
        false
    }

    /// CapCut-style Freeze Frame: splits `clip_id` at `at_time_us` (if inside clip) and inserts
    /// a frozen hold clip locked to the exact source frame timestamp.
    pub fn insert_freeze_frame(
        &mut self,
        clip_id: ClipId,
        at_time_us: TimeUs,
        freeze_duration_us: TimeUs,
    ) -> Option<ClipId> {
        let freeze_dur = freeze_duration_us.max(200_000);
        let (track_id, frozen_src_us, template_clip) = {
            let (tid, clip) = self.find_clip(clip_id)?;
            if !clip.contains_time(at_time_us) {
                return None;
            }
            (tid, clip.evaluate_source_time_us(at_time_us), clip.clone())
        };

        // Split clip at playhead if not right at an edge
        let _ = self.blade_split(clip_id, at_time_us);

        let mut freeze_clip = template_clip;
        freeze_clip.id = Uuid::new_v4();
        freeze_clip.name = format!("{} [Freeze]", freeze_clip.name);
        freeze_clip.timeline_start_us = at_time_us;
        freeze_clip.duration_us = freeze_dur;
        freeze_clip.freeze_frame_source_us = Some(frozen_src_us);
        freeze_clip.audio.muted = true;
        freeze_clip.clip_color = [48, 152, 168, 255];
        let freeze_id = freeze_clip.id;

        let magnetic_main = self.magnetic_main_track;
        let track = self.track_mut(track_id)?;
        if track.locked {
            return None;
        }
        // Push clips at or after `at_time_us` right by `freeze_dur`
        for c in &mut track.clips {
            if c.timeline_start_us >= at_time_us - 1_000 {
                c.timeline_start_us += freeze_dur;
            }
        }
        track.clips.push(freeze_clip);
        if magnetic_main && track.kind == TrackKind::MainVideo {
            track.pack_magnetically();
        } else {
            track.sort_clips();
            track.prune_invalid_transitions();
        }
        Some(freeze_id)
    }

    /// Duplicates `clip_id` right after the original clip on the same track.
    pub fn duplicate_clip(&mut self, clip_id: ClipId) -> Option<ClipId> {
        let magnetic_main = self.magnetic_main_track;
        for track in &mut self.tracks {
            if track.locked {
                continue;
            }
            if let Some(orig) = track.clips.iter().find(|c| c.id == clip_id).cloned() {
                let mut dup = orig.clone();
                dup.id = Uuid::new_v4();
                dup.name = format!("{} (Copy)", orig.name);
                dup.timeline_start_us = orig.timeline_end_us();
                let dup_id = dup.id;
                track.clips.push(dup);
                if magnetic_main && track.kind == TrackKind::MainVideo {
                    track.pack_magnetically();
                } else {
                    track.sort_clips();
                }
                return Some(dup_id);
            }
        }
        None
    }

    /// Quick-trim clip start to playhead (`Q` shortcut in CapCut/Premiere).
    pub fn trim_start_to_playhead(&mut self, clip_id: ClipId, playhead_us: TimeUs) -> bool {
        let Some((_, clip)) = self.find_clip(clip_id) else {
            return false;
        };
        if playhead_us <= clip.timeline_start_us || playhead_us >= clip.timeline_end_us() - 50_000 {
            return false;
        }
        let new_dur = clip.timeline_end_us() - playhead_us;
        self.trim_clip(clip_id, playhead_us, new_dur)
    }

    /// Quick-trim clip end to playhead (`W` shortcut in CapCut/Premiere).
    pub fn trim_end_to_playhead(&mut self, clip_id: ClipId, playhead_us: TimeUs) -> bool {
        let Some((_, clip)) = self.find_clip(clip_id) else {
            return false;
        };
        if playhead_us <= clip.timeline_start_us + 50_000 || playhead_us >= clip.timeline_end_us() {
            return false;
        }
        let start = clip.timeline_start_us;
        let new_dur = playhead_us - start;
        self.trim_clip(clip_id, start, new_dur)
    }

    /// Adds a named marker at `time_us`, or removes an existing marker within 100ms.
    pub fn toggle_marker(&mut self, time_us: TimeUs, label: impl Into<String>) -> bool {
        let t = time_us.max(0);
        if let Some(idx) = self.markers.iter().position(|(m, _)| (*m - t).abs() <= 100_000) {
            self.markers.remove(idx);
            false
        } else {
            self.markers.push((t, label.into()));
            self.markers.sort_by_key(|(m, _)| *m);
            true
        }
    }

    /// Evaluates all visible compositing layers at `time_us`, ordered bottom-to-top:
    /// MainVideo -> OverlayVideo (in track order) -> Text/Sticker -> Adjustment.
    pub fn evaluate_visual_layers(&self, time_us: TimeUs) -> Vec<EvaluatedLayer<'_>> {
        let mut layers = Vec::new();

        // Sort tracks by compositing z-order: MainVideo first, then OverlayVideo, Text, Sticker, Adjustment.
        let mut ordered_tracks: Vec<&Track> = self
            .tracks
            .iter()
            .filter(|t| !t.hidden && t.kind.is_visual())
            .collect();
        ordered_tracks.sort_by_key(|t| match t.kind {
            TrackKind::MainVideo => 0,
            TrackKind::OverlayVideo => 1,
            TrackKind::Text => 2,
            TrackKind::Sticker => 3,
            TrackKind::Adjustment => 4,
            TrackKind::Audio => 5,
        });

        for track in ordered_tracks {
            if track.kind == TrackKind::Adjustment {
                for clip in &track.clips {
                    if clip.contains_time(time_us) {
                        let tf = clip.evaluate_transform(time_us);
                        layers.push(EvaluatedLayer::Adjustment {
                            track_id: track.id,
                            clip,
                            opacity: tf.opacity,
                        });
                    }
                }
                continue;
            }

            // Check if an active transition on this track covers `time_us`.
            let mut handled_by_transition: Option<(ClipId, ClipId)> = None;
            for tr in &track.transitions {
                let Some(left) = track.clips.iter().find(|c| c.id == tr.left_clip_id) else {
                    continue;
                };
                let Some(right) = track.clips.iter().find(|c| c.id == tr.right_clip_id) else {
                    continue;
                };
                let junction_us = left.timeline_end_us();
                if let Some(progress) = tr.evaluate_progress(junction_us, time_us) {
                    layers.push(EvaluatedLayer::Transition {
                        track_id: track.id,
                        track_kind: track.kind,
                        junction: tr,
                        left_clip: left,
                        right_clip: right,
                        left_transform: left.evaluate_transform(time_us),
                        right_transform: right.evaluate_transform(time_us),
                        left_source_us: left.evaluate_source_time_us(time_us),
                        right_source_us: right.evaluate_source_time_us(time_us),
                        progress,
                    });
                    handled_by_transition = Some((left.id, right.id));
                    break;
                }
            }

            for clip in &track.clips {
                if let Some((l, r)) = handled_by_transition {
                    if clip.id == l || clip.id == r {
                        continue;
                    }
                }
                if clip.contains_time(time_us) {
                    layers.push(EvaluatedLayer::SingleClip {
                        track_id: track.id,
                        track_kind: track.kind,
                        clip,
                        transform: clip.evaluate_transform(time_us),
                        source_time_us: clip.evaluate_source_time_us(time_us),
                    });
                }
            }
        }

        layers
    }

    pub fn active_transitions_at(&self, time_us: TimeUs) -> Vec<ActiveTransition<'_>> {
        let mut out = Vec::new();
        for track in &self.tracks {
            if track.hidden {
                continue;
            }
            for tr in &track.transitions {
                let Some(left) = track.clips.iter().find(|c| c.id == tr.left_clip_id) else {
                    continue;
                };
                let Some(right) = track.clips.iter().find(|c| c.id == tr.right_clip_id) else {
                    continue;
                };
                if let Some(progress) = tr.evaluate_progress(left.timeline_end_us(), time_us) {
                    out.push(ActiveTransition {
                        track_id: track.id,
                        junction: tr,
                        left_clip: left,
                        right_clip: right,
                        progress,
                    });
                }
            }
        }
        out
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub id: Uuid,
    pub name: String,
    pub aspect_ratio: AspectRatio,
    pub resolution: ResolutionTier,
    pub preview_quality: PreviewProxyQuality,
    pub media_pool: BTreeMap<MediaId, MediaAsset>,
    pub timeline: Timeline,
}

impl Default for Project {
    fn default() -> Self {
        Self::new("Untitled RustCut Project")
    }
}

impl Project {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4(),
            name: name.into(),
            aspect_ratio: AspectRatio::Landscape16x9,
            resolution: ResolutionTier::P1080,
            preview_quality: PreviewProxyQuality::Half,
            media_pool: BTreeMap::new(),
            timeline: Timeline::default(),
        }
    }

    pub fn canvas_dimensions(&self) -> (u32, u32) {
        self.aspect_ratio.dimensions(self.resolution)
    }

    pub fn preview_dimensions(&self) -> (u32, u32) {
        let (w, h) = self.canvas_dimensions();
        let div = self.preview_quality.scale_divisor().max(1);
        ((w / div).max(64) & !1, (h / div).max(64) & !1)
    }

    pub fn import_media(&mut self, asset: MediaAsset) -> MediaId {
        let id = asset.id;
        self.media_pool.insert(id, asset);
        id
    }

    /// Creates a starter demo project with two adjacent clips and a transition so the UI and
    /// tests can exercise every feature immediately out of the box.
    pub fn demo_project() -> Self {
        let mut proj = Self::new("RustCut Demo Edit");
        let a1 = MediaAsset {
            placeholder_rgba: [28, 128, 168, 255],
            waveform_peaks: synth_realistic_waveform(256, 11, false),
            ..MediaAsset::new_video("Intro_Aerial.mp4", PathBuf::from("Intro_Aerial.mp4"), 3_000_000, 1920, 1080, 30.0)
        };
        let a2 = MediaAsset {
            placeholder_rgba: [186, 78, 92, 255],
            waveform_peaks: synth_realistic_waveform(320, 37, false),
            ..MediaAsset::new_video("Main_Action.mp4", PathBuf::from("Main_Action.mp4"), 4_000_000, 1920, 1080, 30.0)
        };
        let bgm = MediaAsset {
            waveform_peaks: synth_realistic_waveform(512, 73, true),
            ..MediaAsset::new_audio("Synthwave_Beat.wav", PathBuf::from("Synthwave_Beat.wav"), 7_000_000)
        };

        let id1 = proj.import_media(a1);
        let id2 = proj.import_media(a2);
        let bgm_id = proj.import_media(bgm);

        let main_track = proj.timeline.main_video_track_id().unwrap();
        let c1 = Clip::new_video("Intro_Aerial", Some(id1), 0, 3_000_000);
        let mut c2 = Clip::new_video("Main_Action", Some(id2), 3_000_000, 4_000_000);
        c2.clip_color = [156, 72, 92, 255];
        c2.keyframes
            .set(AnimatableProperty::ScaleX, 0, 1.0, EasingCurve::EaseInOut);
        c2.keyframes
            .set(AnimatableProperty::ScaleX, 2_000_000, 1.12, EasingCurve::EaseInOut);
        c2.keyframes
            .set(AnimatableProperty::ScaleY, 0, 1.0, EasingCurve::EaseInOut);
        c2.keyframes
            .set(AnimatableProperty::ScaleY, 2_000_000, 1.12, EasingCurve::EaseInOut);

        let c1_id = proj.timeline.add_clip(main_track, c1).unwrap();
        let c2_id = proj.timeline.add_clip(main_track, c2).unwrap();

        if let Some(track) = proj.timeline.track_mut(main_track) {
            track.set_transition(c1_id, c2_id, TransitionKind::WhipPan, 600_000);
        }

        if let Some(text_track) = proj
            .timeline
            .tracks
            .iter()
            .find(|t| t.kind == TrackKind::Text)
            .map(|t| t.id)
        {
            let title = Clip::new_text("Title Card", "RUSTCUT STUDIO", 400_000, 2_200_000);
            proj.timeline.add_clip(text_track, title);
        }

        if let Some(audio_track) = proj
            .timeline
            .tracks
            .iter()
            .find(|t| t.kind == TrackKind::Audio)
            .map(|t| t.id)
        {
            let audio_clip = Clip::new_audio("Synthwave_Beat", Some(bgm_id), 0, 7_000_000);
            proj.timeline.add_clip(audio_track, audio_clip);
        }

        proj
    }
}

/// Deterministic realistic audio peak envelope generator (transients, beat hits, phrase pauses)
/// for synthetic demo clips so timeline waveforms look like real speech/music rather than sine loops.
fn synth_realistic_waveform(len: usize, seed: u32, musical_beats: bool) -> Vec<f32> {
    let mut out = Vec::with_capacity(len);
    let mut state = seed.wrapping_mul(747796405).wrapping_add(2891336453);
    let mut next_rand = || -> f32 {
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        ((state >> 8) & 0xFFFF) as f32 / 65535.0
    };

    let mut env = 0.25_f32;
    for i in 0..len {
        let t = i as f32 / len.max(1) as f32;
        let r1 = next_rand();
        let r2 = next_rand();

        // Phrase dynamics: occasional quiet gaps/breaths in dialogue or drum breaks in music
        let phrase = if musical_beats {
            0.55 + 0.45 * (t * std::f32::consts::TAU * 2.5).sin().abs()
        } else {
            let gap = ((t * 5.3 + seed as f32 * 0.1).sin()).clamp(-0.2, 1.0);
            if gap < 0.05 { 0.08 } else { 0.35 + 0.65 * gap }
        };

        // Beat / syllable transient attacks with natural exponential decay
        let hit = if musical_beats && i % 16 == 0 {
            0.95
        } else if musical_beats && i % 8 == 4 {
            0.78
        } else if r1 > 0.78 {
            0.45 + r2 * 0.55
        } else {
            0.0
        };

        env = (env * 0.62).max(hit);
        let micro = 0.14 + r1 * 0.42 * r2;
        let peak = ((env * 0.72 + micro * 0.52) * phrase).clamp(0.03, 1.0);
        out.push(peak);
    }
    out
}
