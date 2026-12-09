use std::path::Path;
use std::process::Command;

use rustcut_core::{secs_to_us, MediaAsset, MediaKind, TimeUs};
use serde::Deserialize;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum MediaError {
    #[error("Failed to launch ffmpeg/ffprobe: {0}")]
    ProcessLaunch(#[from] std::io::Error),
    #[error("ffprobe failed: {0}")]
    ProbeFailed(String),
    #[error("Failed to parse ffprobe JSON: {0}")]
    ProbeJson(#[from] serde_json::Error),
    #[error("ffmpeg command failed: {0}")]
    FfmpegFailed(String),
}

#[derive(Debug, Deserialize)]
struct FfprobeOutput {
    #[serde(default)]
    streams: Vec<FfprobeStream>,
    #[serde(default)]
    format: Option<FfprobeFormat>,
}

#[derive(Debug, Deserialize)]
struct FfprobeFormat {
    #[serde(default)]
    duration: Option<String>,
}

#[derive(Debug, Deserialize)]
struct FfprobeStream {
    #[serde(default)]
    codec_type: Option<String>,
    #[serde(default)]
    codec_name: Option<String>,
    #[serde(default)]
    width: Option<u32>,
    #[serde(default)]
    height: Option<u32>,
    #[serde(default)]
    avg_frame_rate: Option<String>,
    #[serde(default)]
    r_frame_rate: Option<String>,
    #[serde(default)]
    duration: Option<String>,
    #[serde(default)]
    sample_rate: Option<String>,
    #[serde(default)]
    channels: Option<u16>,
}

/// Probes a media file via `ffprobe` and builds a populated `MediaAsset`.
pub fn probe_media(path: impl AsRef<Path>) -> Result<MediaAsset, MediaError> {
    let path = path.as_ref();
    let out = Command::new("ffprobe")
        .args([
            "-v",
            "quiet",
            "-print_format",
            "json",
            "-show_format",
            "-show_streams",
        ])
        .arg(path)
        .output()?;

    if !out.status.success() {
        return Err(MediaError::ProbeFailed(
            String::from_utf8_lossy(&out.stderr).into_owned(),
        ));
    }

    let parsed: FfprobeOutput = serde_json::from_slice(&out.stdout)?;
    let video_stream = parsed
        .streams
        .iter()
        .find(|s| s.codec_type.as_deref() == Some("video"));
    let audio_stream = parsed
        .streams
        .iter()
        .find(|s| s.codec_type.as_deref() == Some("audio"));

    let duration_sec = parsed
        .format
        .as_ref()
        .and_then(|f| f.duration.as_deref())
        .and_then(|s| s.parse::<f64>().ok())
        .or_else(|| {
            video_stream
                .and_then(|v| v.duration.as_deref())
                .and_then(|s| s.parse::<f64>().ok())
        })
        .or_else(|| {
            audio_stream
                .and_then(|a| a.duration.as_deref())
                .and_then(|s| s.parse::<f64>().ok())
        })
        .unwrap_or(5.0);

    let duration_us: TimeUs = secs_to_us(duration_sec).max(100_000);
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("Media")
        .to_string();

    let is_still_image = video_stream.is_some_and(|v| {
        matches!(
            v.codec_name.as_deref(),
            Some("png" | "mjpeg" | "webp" | "bmp" | "tiff")
        )
    });

    let mut asset = if let Some(vs) = video_stream {
        let fps = parse_fraction(vs.avg_frame_rate.as_deref())
            .or_else(|| parse_fraction(vs.r_frame_rate.as_deref()))
            .filter(|f| *f > 0.1 && *f <= 240.0)
            .unwrap_or(30.0);
        let mut a = MediaAsset::new_video(
            name,
            path.to_path_buf(),
            if is_still_image { 5_000_000 } else { duration_us },
            vs.width.unwrap_or(1920),
            vs.height.unwrap_or(1080),
            fps,
        );
        if is_still_image {
            a.kind = MediaKind::Image;
        }
        a.has_audio = audio_stream.is_some();
        a
    } else {
        MediaAsset::new_audio(name, path.to_path_buf(), duration_us)
    };

    if let Some(as_) = audio_stream {
        asset.has_audio = true;
        if let Some(sr) = as_.sample_rate.as_deref().and_then(|s| s.parse().ok()) {
            asset.sample_rate = sr;
        }
        if let Some(ch) = as_.channels {
            asset.channels = ch;
        }
    }

    Ok(asset)
}

/// Extracts normalized audio waveform peaks (`0.0..=1.0`) by decoding mono f32le PCM at 8 kHz via ffmpeg.
pub fn extract_waveform_peaks(
    path: impl AsRef<Path>,
    bucket_count: usize,
) -> Result<Vec<f32>, MediaError> {
    let bucket_count = bucket_count.clamp(16, 4096);
    let out = Command::new("ffmpeg")
        .args(["-v", "error", "-i"])
        .arg(path.as_ref())
        .args([
            "-vn",
            "-ac",
            "1",
            "-ar",
            "8000",
            "-f",
            "f32le",
            "pipe:1",
        ])
        .output()?;

    if !out.status.success() {
        return Err(MediaError::FfmpegFailed(
            String::from_utf8_lossy(&out.stderr).into_owned(),
        ));
    }

    let sample_count = out.stdout.len() / 4;
    if sample_count == 0 {
        return Ok(vec![0.0; bucket_count]);
    }

    let mut peaks = vec![0.0_f32; bucket_count];
    for (idx, chunk) in out.stdout.chunks_exact(4).enumerate() {
        let sample = f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]).abs();
        let bucket = ((idx as u64 * bucket_count as u64) / sample_count as u64)
            .min((bucket_count - 1) as u64) as usize;
        if sample > peaks[bucket] {
            peaks[bucket] = sample.min(1.0);
        }
    }

    Ok(peaks)
}

fn parse_fraction(raw: Option<&str>) -> Option<f64> {
    let raw = raw?;
    if let Some((num, den)) = raw.split_once('/') {
        let n: f64 = num.parse().ok()?;
        let d: f64 = den.parse().ok()?;
        if d > 0.0 {
            return Some(n / d);
        }
    }
    raw.parse().ok()
}
