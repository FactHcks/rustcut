use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::exporter::ffmpeg_has_encoder;
use crate::probe::MediaError;

/// Generates a lightweight, instant-scrubbing 540p short-GOP (`-g 30`) editing proxy
/// for huge multi-GB video files so timeline scrubbing and playback stay locked at 60fps.
///
/// - Stores proxies alongside the source file in `<source_dir>/.rustcut_proxies/` whenever
///   writable so clips on a large secondary drive never fill up a smaller OS root partition.
///   Can be overridden via `RUSTCUT_PROXY_DIR`.
/// - Uses `h264_nvenc` (GPU hardware transcode, 10x–20x realtime) with automatic `libx264 ultrafast`
///   fallback (except on out-of-disk-space errors).
/// - Cleans up partial `.tmp.mp4` files automatically if encoding fails.
/// - Final MP4 export always renders from the original full-resolution source file.
pub fn generate_edit_proxy(source_path: impl AsRef<Path>) -> Result<PathBuf, MediaError> {
    let source = source_path.as_ref();
    let meta = std::fs::metadata(source)?;

    let mut hasher = DefaultHasher::new();
    source.to_string_lossy().hash(&mut hasher);
    meta.len().hash(&mut hasher);
    let key = hasher.finish();

    let proxy_dir = proxy_dir_for_source(source);
    std::fs::create_dir_all(&proxy_dir)?;
    let out_path = proxy_dir.join(format!("proxy_{key:016x}.mp4"));

    if out_path.exists() && std::fs::metadata(&out_path).is_ok_and(|m| m.len() > 1024) {
        return Ok(out_path);
    }

    let tmp_path = proxy_dir.join(format!("proxy_{key:016x}.tmp.mp4"));
    let use_nvenc = ffmpeg_has_encoder("h264_nvenc");

    let run = |nvenc: bool| -> Result<(), MediaError> {
        let mut cmd = Command::new("ffmpeg");
        cmd.args(["-y", "-v", "error", "-nostdin"]);
        if nvenc {
            cmd.args(["-hwaccel", "auto"]);
        }
        cmd.args(["-i"]).arg(source).args([
            "-vf",
            "scale=-2:540:flags=fast_bilinear",
            "-g",
            "30",
            "-keyint_min",
            "30",
            "-bf",
            "0",
            "-an",
        ]);
        if nvenc {
            cmd.args(["-c:v", "h264_nvenc", "-preset", "p1", "-rc", "constqp", "-qp", "29"]);
        } else {
            cmd.args([
                "-c:v",
                "libx264",
                "-preset",
                "ultrafast",
                "-tune",
                "fastdecode",
                "-crf",
                "30",
            ]);
        }
        cmd.args(["-pix_fmt", "yuv420p", "-movflags", "+faststart"])
            .arg(&tmp_path);

        let out = cmd.output()?;
        if !out.status.success() {
            let _ = std::fs::remove_file(&tmp_path);
            return Err(MediaError::FfmpegFailed(
                String::from_utf8_lossy(&out.stderr).into_owned(),
            ));
        }
        Ok(())
    };

    let result = if use_nvenc {
        match run(true) {
            Ok(()) => Ok(()),
            Err(MediaError::FfmpegFailed(msg))
                if msg.to_ascii_lowercase().contains("no space left on device") =>
            {
                Err(MediaError::FfmpegFailed(msg))
            }
            Err(_) => run(false),
        }
    } else {
        run(false)
    };

    if let Err(err) = result {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(err);
    }

    if let Err(err) = std::fs::rename(&tmp_path, &out_path) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(err.into());
    }
    Ok(out_path)
}

/// Resolves the proxy directory for a given source media file.
/// Prefers `RUSTCUT_PROXY_DIR`, then `<source_dir>/.rustcut_proxies/` (keeping large proxies on
/// the same drive as the source clip instead of filling the OS root partition), and finally
/// falls back to `proxy_cache_dir()`.
pub fn proxy_dir_for_source(source: &Path) -> PathBuf {
    if let Ok(custom) = std::env::var("RUSTCUT_PROXY_DIR") {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    if let Some(parent) = source.parent() {
        if !parent.as_os_str().is_empty() {
            let sidecar = parent.join(".rustcut_proxies");
            if std::fs::create_dir_all(&sidecar).is_ok() {
                return sidecar;
            }
        }
    }
    proxy_cache_dir()
}

pub fn proxy_cache_dir() -> PathBuf {
    if let Ok(xdg) = std::env::var("XDG_CACHE_HOME") {
        if !xdg.trim().is_empty() {
            return PathBuf::from(xdg).join("rustcut").join("proxies");
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home)
            .join(".cache")
            .join("rustcut")
            .join("proxies");
    }
    std::env::temp_dir().join("rustcut_proxies")
}
