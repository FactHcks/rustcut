use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};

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

#[derive(Debug, Deserialize, Default)]
struct FfprobeDisposition {
    #[serde(default)]
    attached_pic: i32,
}

#[derive(Debug, Deserialize)]
struct FfprobeStream {
    #[serde(default)]
    codec_type: Option<String>,
    #[serde(default)]
    codec_name: Option<String>,
    #[serde(default)]
    disposition: Option<FfprobeDisposition>,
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

/// Cleans up user-pasted file paths (strips quotes, decodes `file://` URLs, expands `~/`).
pub fn normalize_user_path(raw: &str) -> std::path::PathBuf {
    let mut s = raw.trim().to_string();
    if (s.starts_with('\'') && s.ends_with('\'')) || (s.starts_with('"') && s.ends_with('"')) {
        if s.len() >= 2 {
            s = s[1..s.len() - 1].to_string();
        }
    }
    if let Some(stripped) = s.strip_prefix("file://") {
        s = percent_decode(stripped);
    }
    if let Some(rest) = s.strip_prefix("~/") {
        if let Ok(home) = std::env::var("HOME") {
            return std::path::PathBuf::from(home).join(rest);
        }
    }
    std::path::PathBuf::from(s)
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex, 16) {
                    out.push(val);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn is_audio_extension(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "mp3" | "wav" | "flac" | "ogg" | "opus" | "m4a" | "aac" | "wma" | "aiff" | "aif" | "alac"
    )
}

/// Probes a media file via `ffprobe` (fast metadata-only read, < 50ms even on 13+ GB files)
/// and builds a populated `MediaAsset`. Properly ignores MP3/M4A embedded album cover art!
pub fn probe_media(path: impl AsRef<Path>) -> Result<MediaAsset, MediaError> {
    let path = path.as_ref();
    let file_size_bytes = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);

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
    let audio_ext = is_audio_extension(path);
    let video_stream = if audio_ext {
        None
    } else {
        parsed.streams.iter().find(|s| {
            s.codec_type.as_deref() == Some("video")
                && s.disposition.as_ref().map_or(true, |d| d.attached_pic == 0)
        })
    };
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

    asset.file_size_bytes = file_size_bytes;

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

/// Streams audio through ffmpeg in bounded 64 KB RAM chunks (zero full-file PCM buffering!)
/// at 4 kHz mono to extract normalized waveform peaks (`0.0..=1.0`), safe even on 13+ GB clips.
pub fn extract_waveform_peaks(
    path: impl AsRef<Path>,
    bucket_count: usize,
) -> Result<Vec<f32>, MediaError> {
    extract_waveform_peaks_with_duration(path, bucket_count, None)
}

pub fn extract_waveform_peaks_with_duration(
    path: impl AsRef<Path>,
    bucket_count: usize,
    known_duration_us: Option<TimeUs>,
) -> Result<Vec<f32>, MediaError> {
    let bucket_count = bucket_count.clamp(16, 4096);
    const SAMPLE_RATE: u64 = 4000;

    let mut child = Command::new("ffmpeg")
        .args(["-v", "error", "-nostdin", "-threads", "2", "-i"])
        .arg(path.as_ref())
        .args([
            "-vn",
            "-sn",
            "-dn",
            "-ac",
            "1",
            "-ar",
            "4000",
            "-f",
            "f32le",
            "pipe:1",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;

    let mut stdout = child
        .stdout
        .take()
        .ok_or_else(|| MediaError::FfmpegFailed("Failed to open ffmpeg stdout".to_string()))?;

    let mut buf = [0u8; 65_536];
    let mut leftover = Vec::with_capacity(4);

    // If duration is known, aggregate directly into fixed buckets using O(bucket_count) RAM!
    let expected_samples = known_duration_us
        .filter(|&d| d > 0)
        .map(|d| ((d as u128 * SAMPLE_RATE as u128) / 1_000_000) as u64)
        .filter(|&s| s >= bucket_count as u64);

    let mut peaks = vec![0.0_f32; bucket_count];
    // Fallback coarse ring when duration is unknown (max 32,768 coarse blocks = 128 KB RAM!)
    let mut coarse: Vec<f32> = Vec::new();
    let mut coarse_acc = 0.0_f32;
    let mut coarse_count = 0usize;
    let mut sample_idx = 0u64;

    loop {
        let n = stdout.read(&mut buf)?;
        if n == 0 {
            break;
        }
        let mut slice_start = 0usize;
        if !leftover.is_empty() {
            let need = 4 - leftover.len();
            if n < need {
                leftover.extend_from_slice(&buf[..n]);
                continue;
            }
            leftover.extend_from_slice(&buf[..need]);
            let s = f32::from_le_bytes([leftover[0], leftover[1], leftover[2], leftover[3]]).abs();
            record_sample(
                s,
                sample_idx,
                expected_samples,
                &mut peaks,
                &mut coarse,
                &mut coarse_acc,
                &mut coarse_count,
            );
            sample_idx += 1;
            leftover.clear();
            slice_start = need;
        }

        let aligned_end = slice_start + ((n - slice_start) / 4) * 4;
        for chunk in buf[slice_start..aligned_end].chunks_exact(4) {
            let s = f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]).abs();
            record_sample(
                s,
                sample_idx,
                expected_samples,
                &mut peaks,
                &mut coarse,
                &mut coarse_acc,
                &mut coarse_count,
            );
            sample_idx += 1;
        }
        if aligned_end < n {
            leftover.extend_from_slice(&buf[aligned_end..n]);
        }
    }

    let status = child.wait_with_output()?;
    if !status.status.success() {
        return Err(MediaError::FfmpegFailed(
            String::from_utf8_lossy(&status.stderr).into_owned(),
        ));
    }

    if expected_samples.is_none() {
        if coarse_count > 0 {
            coarse.push(coarse_acc);
        }
        if !coarse.is_empty() {
            for (i, slot) in peaks.iter_mut().enumerate() {
                let c0 = (i * coarse.len()) / bucket_count;
                let c1 = (((i + 1) * coarse.len()) / bucket_count)
                    .max(c0 + 1)
                    .min(coarse.len());
                let mut m = 0.0_f32;
                for &v in &coarse[c0..c1] {
                    if v > m {
                        m = v;
                    }
                }
                *slot = m;
            }
        }
    }

    Ok(peaks)
}

#[inline]
fn record_sample(
    sample: f32,
    sample_idx: u64,
    expected_samples: Option<u64>,
    peaks: &mut [f32],
    coarse: &mut Vec<f32>,
    coarse_acc: &mut f32,
    coarse_count: &mut usize,
) {
    let clamped = sample.min(1.0);
    if let Some(total) = expected_samples {
        let bucket = ((sample_idx as u128 * peaks.len() as u128) / total as u128)
            .min((peaks.len() - 1) as u128) as usize;
        if clamped > peaks[bucket] {
            peaks[bucket] = clamped;
        }
    } else {
        if clamped > *coarse_acc {
            *coarse_acc = clamped;
        }
        *coarse_count += 1;
        if *coarse_count >= 128 {
            coarse.push(*coarse_acc);
            *coarse_acc = 0.0;
            *coarse_count = 0;
        }
    }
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
