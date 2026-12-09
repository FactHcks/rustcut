use serde::Deserialize;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use thiserror::Error;

use crate::easing::{AnimatableProperty, EasingCurve};
use crate::effects::TextStyle;
use crate::time::{AspectRatio, ResolutionTier, TimeUs};
use crate::timeline::{Clip, ClipId, ClipKind, MediaAsset, MediaId, MediaKind, Project, Track, TrackKind};
use crate::transitions::TransitionKind;

#[derive(Debug, Error)]
pub enum CapCutImportError {
    #[error("I/O error reading CapCut draft: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON parse error in CapCut draft_content.json: {0}")]
    Json(#[from] serde_json::Error),
}

#[derive(Debug, Deserialize, Default)]
struct DraftRoot {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    fps: Option<f64>,
    #[serde(default)]
    canvas_config: Option<DraftCanvas>,
    #[serde(default)]
    materials: DraftMaterials,
    #[serde(default)]
    tracks: Vec<DraftTrack>,
}

#[derive(Debug, Deserialize, Default)]
struct DraftCanvas {
    #[serde(default)]
    width: u32,
    #[serde(default)]
    height: u32,
}

#[derive(Debug, Deserialize, Default)]
struct DraftMaterials {
    #[serde(default)]
    videos: Vec<DraftVideoMaterial>,
    #[serde(default)]
    audios: Vec<DraftAudioMaterial>,
    #[serde(default)]
    texts: Vec<DraftTextMaterial>,
    #[serde(default)]
    transitions: Vec<DraftTransitionMaterial>,
    #[serde(default)]
    speeds: Vec<DraftSpeedMaterial>,
}

#[derive(Debug, Deserialize, Default)]
struct DraftVideoMaterial {
    #[serde(default)]
    id: String,
    #[serde(default)]
    material_name: Option<String>,
    #[serde(default)]
    path: String,
    #[serde(default)]
    duration: TimeUs,
    #[serde(default)]
    width: u32,
    #[serde(default)]
    height: u32,
    #[serde(rename = "type", default)]
    kind: String,
}

#[derive(Debug, Deserialize, Default)]
struct DraftAudioMaterial {
    #[serde(default)]
    id: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    path: String,
    #[serde(default)]
    duration: TimeUs,
}

#[derive(Debug, Deserialize, Default)]
struct DraftTextMaterial {
    #[serde(default)]
    id: String,
    #[serde(default)]
    content: String,
    #[serde(default)]
    font_size: Option<f32>,
}

#[derive(Debug, Deserialize, Default)]
struct DraftTransitionMaterial {
    #[serde(default)]
    id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    duration: TimeUs,
}

#[derive(Debug, Deserialize, Default)]
struct DraftSpeedMaterial {
    #[serde(default)]
    id: String,
    #[serde(default)]
    speed: f32,
}

#[derive(Debug, Deserialize, Default)]
struct DraftTrack {
    #[serde(rename = "type", default)]
    track_type: String,
    #[serde(default)]
    segments: Vec<DraftSegment>,
}

#[derive(Debug, Deserialize, Default)]
struct DraftSegment {
    #[serde(default)]
    material_id: String,
    #[serde(default)]
    extra_material_refs: Vec<String>,
    #[serde(default)]
    target_timerange: Option<DraftTimeRange>,
    #[serde(default)]
    source_timerange: Option<DraftTimeRange>,
    #[serde(default)]
    speed: Option<f32>,
    #[serde(default)]
    volume: Option<f32>,
    #[serde(default)]
    clip: Option<DraftClipTransform>,
    #[serde(default)]
    common_keyframes: Vec<DraftKeyframeGroup>,
}

#[derive(Debug, Deserialize, Default)]
struct DraftTimeRange {
    #[serde(default)]
    start: TimeUs,
    #[serde(default)]
    duration: TimeUs,
}

#[derive(Debug, Deserialize, Default)]
struct DraftClipTransform {
    #[serde(default)]
    alpha: Option<f32>,
    #[serde(default)]
    rotation: Option<f32>,
    #[serde(default)]
    scale: Option<DraftXY>,
    #[serde(default)]
    transform: Option<DraftXY>,
}

#[derive(Debug, Deserialize, Default)]
struct DraftXY {
    #[serde(default)]
    x: f32,
    #[serde(default)]
    y: f32,
}

#[derive(Debug, Deserialize, Default)]
struct DraftKeyframeGroup {
    #[serde(default)]
    property_type: String,
    #[serde(default)]
    keyframe_list: Vec<DraftKeyframePoint>,
}

#[derive(Debug, Deserialize, Default)]
struct DraftKeyframePoint {
    #[serde(default)]
    time_offset: TimeUs,
    #[serde(default)]
    values: Vec<f32>,
}

pub fn import_capcut_draft_file(path: impl AsRef<Path>) -> Result<Project, CapCutImportError> {
    let raw = fs::read_to_string(path)?;
    import_capcut_draft_str(&raw)
}

/// Imports a CapCut Desktop `draft_content.json` document into a native RustCut `Project`.
pub fn import_capcut_draft_str(json_str: &str) -> Result<Project, CapCutImportError> {
    let draft: DraftRoot = serde_json::from_str(json_str)?;

    let mut project = Project::new(
        draft
            .name
            .unwrap_or_else(|| "Imported CapCut Project".to_string()),
    );
    project.timeline.tracks.clear();
    if let Some(fps) = draft.fps {
        if fps > 1.0 {
            project.timeline.fps = fps;
        }
    }

    if let Some(canvas) = draft.canvas_config {
        if canvas.width > 0 && canvas.height > 0 {
            let ratio = canvas.width as f32 / canvas.height as f32;
            project.aspect_ratio = if ratio < 0.7 {
                AspectRatio::Portrait9x16
            } else if ratio < 0.9 {
                AspectRatio::Social4x5
            } else if ratio < 1.2 {
                AspectRatio::Square1x1
            } else {
                AspectRatio::Landscape16x9
            };
            let short = canvas.width.min(canvas.height);
            project.resolution = if short >= 2000 {
                ResolutionTier::Uhd4k2160
            } else if short >= 1300 {
                ResolutionTier::P1440
            } else if short >= 1000 {
                ResolutionTier::P1080
            } else {
                ResolutionTier::P720
            };
        }
    }

    // Index materials
    let mut video_map: HashMap<String, (MediaId, String, ClipKind)> = HashMap::new();
    for vm in &draft.materials.videos {
        let name = vm
            .material_name
            .clone()
            .filter(|s| !s.is_empty())
            .or_else(|| {
                Path::new(&vm.path)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .map(String::from)
            })
            .unwrap_or_else(|| vm.id.clone());
        let is_photo = vm.kind.eq_ignore_ascii_case("photo") || vm.kind.eq_ignore_ascii_case("image");
        let mut asset = MediaAsset::new_video(
            name.clone(),
            PathBuf::from(&vm.path),
            vm.duration.max(1_000_000),
            vm.width.max(1920),
            vm.height.max(1080),
            project.timeline.fps,
        );
        if is_photo {
            asset.kind = MediaKind::Image;
            asset.has_audio = false;
        }
        let media_id = project.import_media(asset);
        video_map.insert(
            vm.id.clone(),
            (
                media_id,
                name,
                if is_photo { ClipKind::Image } else { ClipKind::Video },
            ),
        );
    }

    let mut audio_map: HashMap<String, (MediaId, String)> = HashMap::new();
    for am in &draft.materials.audios {
        let name = am
            .name
            .clone()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| am.id.clone());
        let asset = MediaAsset::new_audio(
            name.clone(),
            PathBuf::from(&am.path),
            am.duration.max(1_000_000),
        );
        let media_id = project.import_media(asset);
        audio_map.insert(am.id.clone(), (media_id, name));
    }

    let text_map: HashMap<String, &DraftTextMaterial> = draft
        .materials
        .texts
        .iter()
        .map(|t| (t.id.clone(), t))
        .collect();

    let transition_map: HashMap<String, &DraftTransitionMaterial> = draft
        .materials
        .transitions
        .iter()
        .map(|t| (t.id.clone(), t))
        .collect();

    let speed_map: HashMap<String, f32> = draft
        .materials
        .speeds
        .iter()
        .map(|s| (s.id.clone(), s.speed))
        .collect();

    let mut has_main_video = false;
    let mut overlay_idx = 0usize;
    let mut audio_idx = 0usize;
    let mut text_idx = 0usize;
    let mut adj_idx = 0usize;

    for dt in &draft.tracks {
        let (kind, name) = match dt.track_type.to_ascii_lowercase().as_str() {
            "video" => {
                if !has_main_video {
                    has_main_video = true;
                    (TrackKind::MainVideo, "Main Video".to_string())
                } else {
                    overlay_idx += 1;
                    (TrackKind::OverlayVideo, format!("Overlay {overlay_idx}"))
                }
            }
            "audio" => {
                audio_idx += 1;
                (TrackKind::Audio, format!("Audio {audio_idx}"))
            }
            "text" => {
                text_idx += 1;
                (TrackKind::Text, format!("Text {text_idx}"))
            }
            "sticker" => (TrackKind::Sticker, "Sticker".to_string()),
            "filter" | "effect" | "adjust" => {
                adj_idx += 1;
                (TrackKind::Adjustment, format!("Adjustment {adj_idx}"))
            }
            _ => {
                overlay_idx += 1;
                (TrackKind::OverlayVideo, format!("Overlay {overlay_idx}"))
            }
        };

        let mut track = Track::new(name, kind);
        let mut pending_transitions: Vec<(ClipId, TransitionKind, TimeUs)> = Vec::new();

        for seg in &dt.segments {
            let target = seg.target_timerange.as_ref();
            let start_us = target.map_or(0, |r| r.start);
            let dur_us = target.map_or(1_000_000, |r| r.duration.max(50_000));

            let mut clip = match kind {
                TrackKind::MainVideo | TrackKind::OverlayVideo => {
                    if let Some((mid, mname, ckind)) = video_map.get(&seg.material_id) {
                        let mut c = Clip::new_video(mname.clone(), Some(*mid), start_us, dur_us);
                        c.kind = *ckind;
                        c
                    } else {
                        Clip::new_video("Video Clip", None, start_us, dur_us)
                    }
                }
                TrackKind::Audio => {
                    if let Some((mid, mname)) = audio_map.get(&seg.material_id) {
                        Clip::new_audio(mname.clone(), Some(*mid), start_us, dur_us)
                    } else {
                        Clip::new_audio("Audio Clip", None, start_us, dur_us)
                    }
                }
                TrackKind::Text | TrackKind::Sticker => {
                    let text_content = text_map
                        .get(&seg.material_id)
                        .map(|t| extract_capcut_text_content(&t.content))
                        .unwrap_or_else(|| "Text".to_string());
                    let mut c = Clip::new_text(text_content.clone(), text_content, start_us, dur_us);
                    if let Some(tm) = text_map.get(&seg.material_id) {
                        if let Some(sz) = tm.font_size {
                            if let Some(ts) = c.text.as_mut() {
                                ts.font_size = sz.max(8.0);
                            }
                        }
                    }
                    if kind == TrackKind::Sticker {
                        c.kind = ClipKind::Sticker;
                        if c.text.is_none() {
                            c.text = Some(TextStyle::default());
                        }
                    }
                    c
                }
                TrackKind::Adjustment => Clip::new_adjustment("Adjustment", start_us, dur_us),
            };

            if let Some(src) = &seg.source_timerange {
                clip.source_in_us = src.start.max(0);
                clip.source_out_us = (src.start + src.duration).max(clip.source_in_us);
            }

            // Speed
            if let Some(spd) = seg.speed {
                if spd > 0.0 {
                    clip.speed.rate = spd;
                }
            }
            for ext in &seg.extra_material_refs {
                if let Some(&spd) = speed_map.get(ext) {
                    if spd > 0.0 {
                        clip.speed.rate = spd;
                    }
                }
                if let Some(tr) = transition_map.get(ext) {
                    let tr_kind = TransitionKind::from_capcut_name(&tr.name);
                    let tr_dur = if tr.duration > 0 { tr.duration } else { 500_000 };
                    pending_transitions.push((clip.id, tr_kind, tr_dur));
                }
            }

            // Audio volume (CapCut stores linear gain `0.0..=2.0`)
            if let Some(vol) = seg.volume {
                if vol <= 0.0001 {
                    clip.audio.muted = true;
                    clip.audio.volume_db = -60.0;
                } else {
                    clip.audio.volume_db = (20.0 * vol.log10()).clamp(-60.0, 24.0);
                }
            }

            // Transform
            if let Some(tf) = &seg.clip {
                if let Some(a) = tf.alpha {
                    clip.transform.opacity = a.clamp(0.0, 1.0);
                }
                if let Some(rot) = tf.rotation {
                    clip.transform.rotation_deg = rot;
                }
                if let Some(sc) = &tf.scale {
                    clip.transform.scale = [sc.x, sc.y];
                }
                if let Some(tr) = &tf.transform {
                    clip.transform.position = [tr.x, tr.y];
                }
            }

            // Keyframes
            for kf_group in &seg.common_keyframes {
                let prop = match kf_group.property_type.as_str() {
                    "KFTypePositionX" => Some(AnimatableProperty::PositionX),
                    "KFTypePositionY" => Some(AnimatableProperty::PositionY),
                    "KFTypeScaleX" => Some(AnimatableProperty::ScaleX),
                    "KFTypeScaleY" => Some(AnimatableProperty::ScaleY),
                    "KFTypeRotation" => Some(AnimatableProperty::Rotation),
                    "KFTypeAlpha" => Some(AnimatableProperty::Opacity),
                    "KFTypeVolume" => Some(AnimatableProperty::Volume),
                    _ => None,
                };
                if let Some(prop) = prop {
                    for pt in &kf_group.keyframe_list {
                        if let Some(&val) = pt.values.first() {
                            clip.keyframes
                                .set(prop.clone(), pt.time_offset, val, EasingCurve::EaseInOut);
                        }
                    }
                }
            }

            track.clips.push(clip);
        }

        track.sort_clips();

        // Bind CapCut transitions onto adjacent clip junctions.
        for (left_id, tr_kind, tr_dur) in pending_transitions {
            if let Some(pos) = track.clips.iter().position(|c| c.id == left_id) {
                if let Some(next_clip) = track.clips.get(pos + 1) {
                    let right_id = next_clip.id;
                    track.set_transition(left_id, right_id, tr_kind, tr_dur);
                }
            }
        }

        project.timeline.tracks.push(track);
    }

    // Ensure at least a main video track exists.
    if project.timeline.main_video_track_id().is_none() {
        project
            .timeline
            .tracks
            .insert(0, Track::new("Main Video", TrackKind::MainVideo));
    }

    Ok(project)
}

/// CapCut stores text content either as plain text or as a JSON-encoded string `{"text": "..."}`.
fn extract_capcut_text_content(raw: &str) -> String {
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(raw) {
        if let Some(text) = val.get("text").and_then(|v| v.as_str()) {
            return text.to_string();
        }
    }
    raw.to_string()
}
