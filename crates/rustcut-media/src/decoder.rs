use std::path::Path;
use std::process::Command;

use rustcut_core::{frame_duration_us, us_to_secs, MediaAsset, MediaKind, TimeUs};
use rustcut_render::{FrameProvider, RgbaFrame};

use crate::cache::{FrameCacheKey, LruFrameCache, DEFAULT_MAX_CACHE_BYTES};
use crate::probe::MediaError;

/// Hardware-accelerated (with automatic software fallback) frame-accurate ffmpeg decoder
/// backed by a strictly bounded `<= 512 MB` LRU decoded-frame cache.
pub struct MediaDecoder {
    cache: LruFrameCache,
    prefer_hwaccel: bool,
}

impl Default for MediaDecoder {
    fn default() -> Self {
        Self::new(DEFAULT_MAX_CACHE_BYTES)
    }
}

impl MediaDecoder {
    pub fn new(max_cache_bytes: usize) -> Self {
        Self {
            cache: LruFrameCache::new(max_cache_bytes),
            prefer_hwaccel: true,
        }
    }

    pub fn cache_bytes(&self) -> usize {
        self.cache.current_bytes()
    }

    pub fn cache_limit_bytes(&self) -> usize {
        self.cache.max_bytes()
    }

    pub fn cache_len(&self) -> usize {
        self.cache.len()
    }

    pub fn clear_cache(&mut self) {
        self.cache.clear();
    }

    /// Decodes a single RGBA8 frame at `source_time_us`, using the LRU cache when available.
    pub fn decode_frame(
        &mut self,
        asset: &MediaAsset,
        source_time_us: TimeUs,
        target_w: u32,
        target_h: u32,
    ) -> Result<RgbaFrame, MediaError> {
        let frame_dur = frame_duration_us(asset.fps.max(1.0)).max(16_667);
        let clamped_us = source_time_us.clamp(0, asset.duration_us.max(0));
        let bucket_us = if asset.kind == MediaKind::Image {
            0
        } else {
            (clamped_us / frame_dur) * frame_dur
        };

        let key = FrameCacheKey {
            media_id: asset.id,
            frame_bucket_us: bucket_us,
            width: target_w,
            height: target_h,
        };

        if let Some(cached) = self.cache.get(&key) {
            return Ok((*cached).clone());
        }

        let decoded = if self.prefer_hwaccel {
            decode_single_frame_ffmpeg(&asset.path, bucket_us, target_w, target_h, true)
                .or_else(|_| {
                    decode_single_frame_ffmpeg(&asset.path, bucket_us, target_w, target_h, false)
                })?
        } else {
            decode_single_frame_ffmpeg(&asset.path, bucket_us, target_w, target_h, false)?
        };

        let arc = self.cache.insert(key, decoded);
        Ok((*arc).clone())
    }
}

impl FrameProvider for MediaDecoder {
    fn fetch_frame(
        &mut self,
        asset: &MediaAsset,
        source_time_us: TimeUs,
        target_w: u32,
        target_h: u32,
    ) -> Option<RgbaFrame> {
        if !asset.path.exists() {
            return None;
        }
        self.decode_frame(asset, source_time_us, target_w, target_h)
            .ok()
    }
}

fn decode_single_frame_ffmpeg(
    path: &Path,
    timestamp_us: TimeUs,
    width: u32,
    height: u32,
    use_hwaccel: bool,
) -> Result<RgbaFrame, MediaError> {
    let ts_sec = format!("{:.6}", us_to_secs(timestamp_us).max(0.0));
    let scale_filter = format!(
        "scale={width}:{height}:force_original_aspect_ratio=decrease,pad={width}:{height}:(ow-iw)/2:(oh-ih)/2:color=black"
    );

    let mut cmd = Command::new("ffmpeg");
    cmd.args(["-v", "error", "-nostdin"]);
    if use_hwaccel {
        cmd.args(["-hwaccel", "auto"]);
    }
    cmd.args(["-ss", &ts_sec, "-i"])
        .arg(path)
        .args([
            "-frames:v",
            "1",
            "-vf",
            &scale_filter,
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgba",
            "pipe:1",
        ]);

    let out = cmd.output()?;
    let expected = (width as usize) * (height as usize) * 4;
    if !out.status.success() || out.stdout.len() < expected {
        return Err(MediaError::FfmpegFailed(format!(
            "Frame decode failed (got {} / {} bytes): {}",
            out.stdout.len(),
            expected,
            String::from_utf8_lossy(&out.stderr)
        )));
    }

    let mut data = out.stdout;
    data.truncate(expected);
    Ok(RgbaFrame {
        width,
        height,
        data,
    })
}
