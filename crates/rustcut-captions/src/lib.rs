use std::path::Path;
use std::process::Command;

use rustcut_core::{
    CaptionAnimationStyle, Clip, ClipAnimationKind, Project, TextAlignment, TimeUs, TrackKind,
};
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum CaptionError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("ffmpeg audio extraction failed: {0}")]
    AudioExtract(String),
    #[error("Local Whisper transcription requires building with `--features captions`")]
    WhisperNotEnabled,
    #[error("Whisper model path does not exist: {0}")]
    InvalidModelPath(String),
    #[error("Whisper inference error: {0}")]
    Whisper(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WordTiming {
    pub word: String,
    pub start_us: TimeUs,
    pub end_us: TimeUs,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CaptionConfig {
    pub style: CaptionAnimationStyle,
    pub max_words_per_clip: usize,
    pub font_size: f32,
    pub text_color: [f32; 4],
    pub highlight_color: [f32; 4],
    pub stroke_color: [f32; 4],
    pub stroke_width: f32,
    pub bubble_enabled: bool,
    pub bubble_color: [f32; 4],
    pub glow_enabled: bool,
    pub y_position: f32,
    pub language: Option<String>,
}

impl Default for CaptionConfig {
    fn default() -> Self {
        Self {
            style: CaptionAnimationStyle::PopInHighlight,
            max_words_per_clip: 3,
            font_size: 46.0,
            text_color: [1.0, 1.0, 1.0, 1.0],
            highlight_color: [0.0, 0.77, 0.80, 1.0], // CapCut cyan accent
            stroke_color: [0.0, 0.0, 0.0, 1.0],
            stroke_width: 3.0,
            bubble_enabled: false,
            bubble_color: [0.08, 0.08, 0.10, 0.82],
            glow_enabled: false,
            y_position: 0.30,
            language: Some("en".to_string()),
        }
    }
}

pub fn is_whisper_enabled() -> bool {
    cfg!(feature = "captions")
}

/// Decodes an audio or video file to 16 kHz mono f32le PCM (the exact input format expected by Whisper).
pub fn extract_pcm_16khz_mono(media_path: impl AsRef<Path>) -> Result<Vec<f32>, CaptionError> {
    let out = Command::new("ffmpeg")
        .args(["-v", "error", "-nostdin", "-i"])
        .arg(media_path.as_ref())
        .args([
            "-vn",
            "-ac",
            "1",
            "-ar",
            "16000",
            "-f",
            "f32le",
            "pipe:1",
        ])
        .output()?;

    if !out.status.success() {
        return Err(CaptionError::AudioExtract(
            String::from_utf8_lossy(&out.stderr).into_owned(),
        ));
    }

    let mut samples = Vec::with_capacity(out.stdout.len() / 4);
    for chunk in out.stdout.chunks_exact(4) {
        samples.push(f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
    }
    Ok(samples)
}

/// Runs offline local speech-to-text via `whisper-rs` (enabled with `--features captions`)
/// and returns word-timed captions.
#[cfg(feature = "captions")]
pub fn transcribe_media_offline(
    model_path: impl AsRef<Path>,
    media_path: impl AsRef<Path>,
    config: &CaptionConfig,
) -> Result<Vec<WordTiming>, CaptionError> {
    use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

    let model_path = model_path.as_ref();
    if !model_path.exists() {
        return Err(CaptionError::InvalidModelPath(
            model_path.display().to_string(),
        ));
    }

    let pcm = extract_pcm_16khz_mono(media_path)?;
    let ctx = WhisperContext::new_with_params(
        model_path.to_str().unwrap_or_default(),
        WhisperContextParameters::default(),
    )
    .map_err(|e| CaptionError::Whisper(e.to_string()))?;

    let mut state = ctx
        .create_state()
        .map_err(|e| CaptionError::Whisper(e.to_string()))?;

    let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    params.set_token_timestamps(true);
    params.set_print_special(false);
    params.set_print_progress(false);
    params.set_print_realtime(false);
    params.set_print_timestamps(false);
    if let Some(lang) = config.language.as_deref() {
        params.set_language(Some(lang));
    }

    state
        .full(params, &pcm)
        .map_err(|e| CaptionError::Whisper(e.to_string()))?;

    let num_segments = state.full_n_segments();
    let mut words = Vec::new();
    for seg_idx in 0..num_segments {
        let Some(segment) = state.get_segment(seg_idx) else {
            continue;
        };
        let text = segment
            .to_str_lossy()
            .map_err(|e| CaptionError::Whisper(e.to_string()))?;
        let start_us = segment.start_timestamp() * 10_000; // centiseconds -> microseconds
        let end_us = segment.end_timestamp() * 10_000;
        let seg_words = generate_word_timings_from_script(
            text.trim(),
            start_us,
            (end_us - start_us).max(200_000),
        );
        words.extend(seg_words);
    }

    Ok(words)
}

#[cfg(not(feature = "captions"))]
pub fn transcribe_media_offline(
    _model_path: impl AsRef<Path>,
    _media_path: impl AsRef<Path>,
    _config: &CaptionConfig,
) -> Result<Vec<WordTiming>, CaptionError> {
    Err(CaptionError::WhisperNotEnabled)
}

/// Generates character-weighted word timings from a script over `[start_us, start_us + duration_us]`.
pub fn generate_word_timings_from_script(
    script: &str,
    start_us: TimeUs,
    duration_us: TimeUs,
) -> Vec<WordTiming> {
    let raw_words: Vec<&str> = script.split_whitespace().collect();
    if raw_words.is_empty() || duration_us <= 0 {
        return Vec::new();
    }

    let total_weight: usize = raw_words.iter().map(|w| w.chars().count().max(2)).sum();
    let mut cursor = start_us;
    let mut out = Vec::with_capacity(raw_words.len());

    for (idx, word) in raw_words.iter().enumerate() {
        let w = word.chars().count().max(2);
        let slice_us = if idx + 1 == raw_words.len() {
            (start_us + duration_us - cursor).max(60_000)
        } else {
            ((duration_us as f64) * (w as f64 / total_weight as f64)).round() as TimeUs
        };
        let end = cursor + slice_us.max(60_000);
        out.push(WordTiming {
            word: (*word).to_string(),
            start_us: cursor,
            end_us: end,
        });
        cursor = end;
    }

    out
}

/// Parses standard SubRip (`.srt`) subtitles into word-timed entries.
pub fn parse_srt(srt: &str) -> Vec<WordTiming> {
    let mut out = Vec::new();
    for block in srt.replace("\r\n", "\n").split("\n\n") {
        let lines: Vec<&str> = block.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
        if lines.len() < 2 {
            continue;
        }
        let Some(time_line_idx) = lines.iter().position(|l| l.contains("-->")) else {
            continue;
        };
        let Some((lhs, rhs)) = lines[time_line_idx].split_once("-->") else {
            continue;
        };
        let (Some(start_us), Some(end_us)) = (parse_srt_ts(lhs.trim()), parse_srt_ts(rhs.trim()))
        else {
            continue;
        };
        let cue_text = lines[time_line_idx + 1..].join(" ");
        out.extend(generate_word_timings_from_script(
            &cue_text,
            start_us,
            (end_us - start_us).max(150_000),
        ));
    }
    out
}

fn parse_srt_ts(s: &str) -> Option<TimeUs> {
    let normalized = s.replace(',', ".");
    let parts: Vec<&str> = normalized.split(':').collect();
    if parts.len() != 3 {
        return None;
    }
    let hh: i64 = parts[0].parse().ok()?;
    let mm: i64 = parts[1].parse().ok()?;
    let ss: f64 = parts[2].parse().ok()?;
    let total_secs = (hh * 3600 + mm * 60) as f64 + ss;
    Some((total_secs * 1_000_000.0).round() as TimeUs)
}

/// Groups word timings into CapCut-style animated subtitle clips.
pub fn build_animated_caption_clips(words: &[WordTiming], config: &CaptionConfig) -> Vec<Clip> {
    let group_size = config.max_words_per_clip.clamp(1, 10);
    let mut clips = Vec::new();

    for (idx, chunk) in words.chunks(group_size).enumerate() {
        let Some(first) = chunk.first() else {
            continue;
        };
        let Some(last) = chunk.last() else {
            continue;
        };
        let text = chunk
            .iter()
            .map(|w| w.word.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        let start_us = first.start_us.max(0);
        let dur_us = (last.end_us - first.start_us).max(200_000);

        let mut clip = Clip::new_text(format!("Caption {}", idx + 1), text, start_us, dur_us);
        clip.transform.position = [0.0, config.y_position];

        if let Some(ts) = clip.text.as_mut() {
            ts.font_size = config.font_size;
            ts.color = config.text_color;
            ts.highlight_color = config.highlight_color;
            ts.stroke_color = config.stroke_color;
            ts.stroke_width = config.stroke_width;
            ts.bubble_enabled = config.bubble_enabled;
            ts.bubble_color = config.bubble_color;
            ts.glow_enabled =
                config.glow_enabled || config.style == CaptionAnimationStyle::OutlineGlow;
            ts.alignment = TextAlignment::Center;
            ts.caption_style = config.style;
        }

        // Pair entry animation with short-form caption style
        match config.style {
            CaptionAnimationStyle::PopInHighlight => {
                clip.animations.anim_in.kind = ClipAnimationKind::ZoomIn;
                clip.animations.anim_in.duration_us = (dur_us / 4).min(180_000);
            }
            CaptionAnimationStyle::Bounce => {
                clip.animations.anim_in.kind = ClipAnimationKind::Bounce;
                clip.animations.anim_in.duration_us = (dur_us / 3).min(240_000);
            }
            CaptionAnimationStyle::KaraokeFill | CaptionAnimationStyle::OutlineGlow => {
                clip.animations.anim_in.kind = ClipAnimationKind::Fade;
                clip.animations.anim_in.duration_us = (dur_us / 5).min(150_000);
            }
            CaptionAnimationStyle::None => {}
        }

        clips.push(clip);
    }

    clips
}

/// Inserts generated caption clips onto a `Captions` text track in `project`.
pub fn apply_captions_to_project(project: &mut Project, clips: Vec<Clip>) -> usize {
    if clips.is_empty() {
        return 0;
    }
    let track_id = project
        .timeline
        .tracks
        .iter()
        .find(|t| t.kind == TrackKind::Text && t.name.eq_ignore_ascii_case("Captions"))
        .map(|t| t.id)
        .unwrap_or_else(|| project.timeline.add_track("Captions", TrackKind::Text));

    let count = clips.len();
    for clip in clips {
        project.timeline.add_clip(track_id, clip);
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_script_word_timings_and_animated_caption_clips() {
        let words = generate_word_timings_from_script(
            "Build RustCut native nonlinear video editor",
            0,
            3_000_000,
        );
        assert_eq!(words.len(), 6);
        assert_eq!(words.first().unwrap().start_us, 0);
        assert!(words.last().unwrap().end_us >= 2_900_000);

        for style in CaptionAnimationStyle::ALL {
            let cfg = CaptionConfig {
                style,
                max_words_per_clip: 2,
                ..Default::default()
            };
            let clips = build_animated_caption_clips(&words, &cfg);
            assert_eq!(clips.len(), 3);
            assert_eq!(clips[0].text.as_ref().unwrap().caption_style, style);
            assert_eq!(clips[0].text.as_ref().unwrap().content, "Build RustCut");
        }
    }

    #[test]
    fn test_srt_parser_and_apply_to_project() {
        let srt = "\
1
00:00:00,500 --> 00:00:02,000
Hello world

2
00:00:02,500 --> 00:00:04,500
RustCut rocks
";
        let words = parse_srt(srt);
        assert_eq!(words.len(), 4);
        assert_eq!(words[0].start_us, 500_000);
        assert_eq!(words[2].word, "RustCut");

        let clips = build_animated_caption_clips(&words, &CaptionConfig::default());
        let mut proj = Project::new("Caption Test");
        let added = apply_captions_to_project(&mut proj, clips);
        assert!(added >= 2);
        assert!(proj
            .timeline
            .tracks
            .iter()
            .any(|t| t.name == "Captions" && t.clips.len() == added));
    }

    #[cfg(not(feature = "captions"))]
    #[test]
    fn test_whisper_returns_feature_gate_error_when_disabled() {
        let res = transcribe_media_offline("model.bin", "audio.wav", &CaptionConfig::default());
        assert!(matches!(res, Err(CaptionError::WhisperNotEnabled)));
    }
}
