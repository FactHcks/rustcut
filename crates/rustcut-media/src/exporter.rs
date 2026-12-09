use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use rustcut_core::{frame_to_us, us_to_secs, AspectRatio, Project, ResolutionTier, TrackKind};
use rustcut_render::{FrameProvider, RenderEngine};
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VideoCodec {
    H264Nvenc,
    HevcNvenc,
    Libx264,
}

impl VideoCodec {
    pub const ALL: [VideoCodec; 3] = [
        VideoCodec::H264Nvenc,
        VideoCodec::HevcNvenc,
        VideoCodec::Libx264,
    ];

    pub fn label(self) -> &'static str {
        match self {
            VideoCodec::H264Nvenc => "H.264 (NVENC GPU)",
            VideoCodec::HevcNvenc => "HEVC / H.265 (NVENC GPU)",
            VideoCodec::Libx264 => "H.264 (libx264 CPU)",
        }
    }

    pub fn ffmpeg_encoder(self) -> &'static str {
        match self {
            VideoCodec::H264Nvenc => "h264_nvenc",
            VideoCodec::HevcNvenc => "hevc_nvenc",
            VideoCodec::Libx264 => "libx264",
        }
    }

    pub fn is_nvenc(self) -> bool {
        matches!(self, VideoCodec::H264Nvenc | VideoCodec::HevcNvenc)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportSettings {
    pub output_path: PathBuf,
    pub resolution: ResolutionTier,
    pub aspect_ratio: AspectRatio,
    pub fps: u32,
    pub codec: VideoCodec,
    /// Video bitrate in kbps (e.g., 12_000 for 1080p).
    pub bitrate_kbps: u32,
    /// Audio bitrate in kbps (default 192).
    pub audio_bitrate_kbps: u32,
}

impl Default for ExportSettings {
    fn default() -> Self {
        Self {
            output_path: PathBuf::from("rustcut_export.mp4"),
            resolution: ResolutionTier::P1080,
            aspect_ratio: AspectRatio::Landscape16x9,
            fps: 30,
            codec: VideoCodec::H264Nvenc,
            bitrate_kbps: 12_000,
            audio_bitrate_kbps: 192,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ExportProgress {
    pub frame_index: u64,
    pub total_frames: u64,
    pub codec_used: VideoCodec,
}

impl ExportProgress {
    pub fn fraction(&self) -> f32 {
        if self.total_frames == 0 {
            1.0
        } else {
            (self.frame_index as f32 / self.total_frames as f32).clamp(0.0, 1.0)
        }
    }
}

#[derive(Debug, Error)]
pub enum ExportError {
    #[error("Timeline has zero duration; nothing to export")]
    EmptyTimeline,
    #[error("GPU render error during export: {0}")]
    Render(#[from] rustcut_render::RenderError),
    #[error("Failed to spawn ffmpeg encoder: {0}")]
    Io(#[from] std::io::Error),
    #[error("ffmpeg export failed: {0}")]
    Ffmpeg(String),
}

/// Checks if the host `ffmpeg` binary advertises a given encoder name.
pub fn ffmpeg_has_encoder(encoder: &str) -> bool {
    Command::new("ffmpeg")
        .args(["-hide_banner", "-encoders"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).contains(encoder))
        .unwrap_or(false)
}

/// Renders every frame of `project` through the Vulkan `RenderEngine` and encodes an MP4 via
/// `ffmpeg`, attempting NVENC first when configured and automatically falling back to `libx264`.
pub fn export_project<F>(
    project: &Project,
    settings: &ExportSettings,
    engine: &mut RenderEngine,
    provider: &mut dyn FrameProvider,
    mut on_progress: F,
) -> Result<VideoCodec, ExportError>
where
    F: FnMut(ExportProgress),
{
    let duration_us = project.timeline.duration_us();
    if duration_us <= 0 {
        return Err(ExportError::EmptyTimeline);
    }

    let fps = settings.fps.clamp(1, 120);
    let total_frames = ((us_to_secs(duration_us) * fps as f64).ceil() as u64).max(1);
    let (width, height) = settings.aspect_ratio.dimensions(settings.resolution);

    let codecs_to_try: Vec<VideoCodec> = if settings.codec.is_nvenc() {
        vec![settings.codec, VideoCodec::Libx264]
    } else {
        vec![settings.codec]
    };

    let mut last_err = None;
    for codec in codecs_to_try {
        if codec.is_nvenc() && !ffmpeg_has_encoder(codec.ffmpeg_encoder()) {
            continue;
        }
        match run_export_pass(
            project,
            settings,
            codec,
            width,
            height,
            fps,
            total_frames,
            engine,
            provider,
            &mut on_progress,
        ) {
            Ok(()) => return Ok(codec),
            Err(e) => {
                log::warn!(
                    "Export with codec {} failed ({e}); attempting fallback if available",
                    codec.ffmpeg_encoder()
                );
                last_err = Some(e);
            }
        }
    }

    Err(last_err.unwrap_or_else(|| ExportError::Ffmpeg("No usable video encoder".to_string())))
}

#[allow(clippy::too_many_arguments)]
fn run_export_pass<F>(
    project: &Project,
    settings: &ExportSettings,
    codec: VideoCodec,
    width: u32,
    height: u32,
    fps: u32,
    total_frames: u64,
    engine: &mut RenderEngine,
    provider: &mut dyn FrameProvider,
    on_progress: &mut F,
) -> Result<(), ExportError>
where
    F: FnMut(ExportProgress),
{
    let size_arg = format!("{width}x{height}");
    let fps_arg = fps.to_string();
    let vbitrate = format!("{}k", settings.bitrate_kbps.max(500));
    let abitrate = format!("{}k", settings.audio_bitrate_kbps.max(64));

    // Collect existing audio source files from audio/video tracks for muxing
    let mut audio_sources: Vec<(PathBuf, f64, f64, f32, String)> = Vec::new();
    for track in &project.timeline.tracks {
        if track.muted {
            continue;
        }
        if !matches!(track.kind, TrackKind::Audio | TrackKind::MainVideo | TrackKind::OverlayVideo)
        {
            continue;
        }
        for clip in &track.clips {
            if clip.audio.muted {
                continue;
            }
            if let Some(mid) = clip.media_id {
                if let Some(asset) = project.media_pool.get(&mid) {
                    if asset.has_audio && asset.path.exists() {
                        audio_sources.push((
                            asset.path.clone(),
                            us_to_secs(clip.source_in_us),
                            us_to_secs(clip.timeline_start_us),
                            clip.audio.linear_gain(),
                            clip.speed.ffmpeg_atempo_chain(),
                        ));
                    }
                }
            }
        }
    }

    let mut cmd = Command::new("ffmpeg");
    cmd.args([
        "-y",
        "-v",
        "error",
        "-f",
        "rawvideo",
        "-pix_fmt",
        "rgba",
        "-s",
        &size_arg,
        "-r",
        &fps_arg,
        "-i",
        "pipe:0",
    ]);

    for (path, src_in, _, _, _) in &audio_sources {
        cmd.args(["-ss", &format!("{src_in:.4}"), "-i"]).arg(path);
    }

    if !audio_sources.is_empty() {
        let mut filter_parts = Vec::new();
        let mut mix_labels = Vec::new();
        for (idx, (_, _, tl_start, gain, atempo)) in audio_sources.iter().enumerate() {
            let input_idx = idx + 1;
            let delay_ms = (tl_start * 1000.0).round().max(0.0) as u64;
            let label = format!("a{idx}");
            filter_parts.push(format!(
                "[{input_idx}:a]{atempo},volume={gain:.3},adelay={delay_ms}|{delay_ms}[{label}]"
            ));
            mix_labels.push(format!("[{label}]"));
        }
        let filter_complex = if mix_labels.len() == 1 {
            format!("{}[0:v]null[vout]", filter_parts[0])
        } else {
            format!(
                "{};{}amix=inputs={}:duration=longest:dropout_transition=0[aout]",
                filter_parts.join(";"),
                mix_labels.join(""),
                mix_labels.len()
            )
        };
        if mix_labels.len() == 1 {
            cmd.args(["-filter_complex", &filter_complex, "-map", "[vout]", "-map", "[a0]"]);
        } else {
            cmd.args(["-filter_complex", &filter_complex, "-map", "0:v", "-map", "[aout]"]);
        }
        cmd.args(["-c:a", "aac", "-b:a", &abitrate, "-shortest"]);
    } else {
        cmd.args(["-an"]);
    }

    cmd.args(["-c:v", codec.ffmpeg_encoder()]);
    match codec {
        VideoCodec::H264Nvenc | VideoCodec::HevcNvenc => {
            cmd.args(["-preset", "p4", "-b:v", &vbitrate]);
        }
        VideoCodec::Libx264 => {
            cmd.args(["-preset", "medium", "-crf", "18", "-b:v", &vbitrate]);
        }
    }

    cmd.args(["-pix_fmt", "yuv420p", "-movflags", "+faststart"])
        .arg(&settings.output_path)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());

    let mut child = cmd.spawn()?;
    let mut stdin = child
        .stdin
        .take()
        .ok_or_else(|| ExportError::Ffmpeg("Failed to open ffmpeg stdin".to_string()))?;

    let mut write_err: Option<std::io::Error> = None;
    for frame_idx in 0..total_frames {
        let time_us = frame_to_us(frame_idx as i64, fps as f64);
        let frame = engine.render_project_frame(project, time_us, width, height, provider)?;
        if let Err(e) = stdin.write_all(&frame.data) {
            write_err = Some(e);
            break;
        }
        on_progress(ExportProgress {
            frame_index: frame_idx + 1,
            total_frames,
            codec_used: codec,
        });
    }
    drop(stdin);

    let output = child.wait_with_output()?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
        return Err(ExportError::Ffmpeg(if stderr.is_empty() {
            format!(
                "ffmpeg exited with {} (write_err: {:?})",
                output.status, write_err
            )
        } else {
            stderr
        }));
    }
    if let Some(e) = write_err {
        return Err(ExportError::Io(e));
    }
    Ok(())
}
