use serde::{Deserialize, Serialize};

/// Timeline timestamp in microseconds (1_000_000 = 1 second).
pub type TimeUs = i64;

pub const US_PER_SEC: TimeUs = 1_000_000;
pub const US_PER_MS: TimeUs = 1_000;

#[inline]
pub fn secs_to_us(secs: f64) -> TimeUs {
    (secs * US_PER_SEC as f64).round() as TimeUs
}

#[inline]
pub fn us_to_secs(us: TimeUs) -> f64 {
    us as f64 / US_PER_SEC as f64
}

#[inline]
pub fn frame_duration_us(fps: f64) -> TimeUs {
    if fps <= 0.0 {
        return US_PER_SEC / 30;
    }
    (US_PER_SEC as f64 / fps).round() as TimeUs
}

#[inline]
pub fn us_to_frame(us: TimeUs, fps: f64) -> i64 {
    if fps <= 0.0 {
        return 0;
    }
    ((us as f64 / US_PER_SEC as f64) * fps).floor() as i64
}

#[inline]
pub fn frame_to_us(frame: i64, fps: f64) -> TimeUs {
    if fps <= 0.0 {
        return 0;
    }
    ((frame as f64 / fps) * US_PER_SEC as f64).round() as TimeUs
}

/// Format microseconds as CapCut-style timecode `HH:MM:SS:FF`.
pub fn format_timecode(us: TimeUs, fps: f64) -> String {
    let clamped = us.max(0);
    let fps_i = fps.round().max(1.0) as i64;
    let total_frames = ((clamped as f64 / US_PER_SEC as f64) * fps).floor() as i64;
    let ff = total_frames % fps_i;
    let total_secs = total_frames / fps_i;
    let ss = total_secs % 60;
    let mm = (total_secs / 60) % 60;
    let hh = total_secs / 3600;
    format!("{hh:02}:{mm:02}:{ss:02}:{ff:02}")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AspectRatio {
    Portrait9x16,
    Landscape16x9,
    Square1x1,
    Social4x5,
}

impl AspectRatio {
    pub const ALL: [AspectRatio; 4] = [
        AspectRatio::Portrait9x16,
        AspectRatio::Landscape16x9,
        AspectRatio::Square1x1,
        AspectRatio::Social4x5,
    ];

    pub fn label(self) -> &'static str {
        match self {
            AspectRatio::Portrait9x16 => "9:16",
            AspectRatio::Landscape16x9 => "16:9",
            AspectRatio::Square1x1 => "1:1",
            AspectRatio::Social4x5 => "4:5",
        }
    }

    pub fn ratio_f32(self) -> f32 {
        match self {
            AspectRatio::Portrait9x16 => 9.0 / 16.0,
            AspectRatio::Landscape16x9 => 16.0 / 9.0,
            AspectRatio::Square1x1 => 1.0,
            AspectRatio::Social4x5 => 4.0 / 5.0,
        }
    }

    /// Returns `(width, height)` for the given target short-edge resolution tier.
    pub fn dimensions(self, tier: ResolutionTier) -> (u32, u32) {
        let base = tier.short_edge();
        let (w, h) = match self {
            AspectRatio::Landscape16x9 => ((base * 16) / 9, base),
            AspectRatio::Portrait9x16 => (base, (base * 16) / 9),
            AspectRatio::Square1x1 => (base, base),
            AspectRatio::Social4x5 => (base, (base * 5) / 4),
        };
        // Ensure even dimensions for H.264/HEVC YUV420p compatibility.
        (w & !1, h & !1)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ResolutionTier {
    P720,
    P1080,
    P1440,
    Uhd4k2160,
}

impl ResolutionTier {
    pub const ALL: [ResolutionTier; 4] = [
        ResolutionTier::P720,
        ResolutionTier::P1080,
        ResolutionTier::P1440,
        ResolutionTier::Uhd4k2160,
    ];

    pub fn short_edge(self) -> u32 {
        match self {
            ResolutionTier::P720 => 720,
            ResolutionTier::P1080 => 1080,
            ResolutionTier::P1440 => 1440,
            ResolutionTier::Uhd4k2160 => 2160,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ResolutionTier::P720 => "720p",
            ResolutionTier::P1080 => "1080p",
            ResolutionTier::P1440 => "1440p (2K)",
            ResolutionTier::Uhd4k2160 => "4K (2160p)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PreviewProxyQuality {
    Full,
    Half,
    Quarter,
}

impl PreviewProxyQuality {
    pub fn scale_divisor(self) -> u32 {
        match self {
            PreviewProxyQuality::Full => 1,
            PreviewProxyQuality::Half => 2,
            PreviewProxyQuality::Quarter => 4,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            PreviewProxyQuality::Full => "Full",
            PreviewProxyQuality::Half => "1/2",
            PreviewProxyQuality::Quarter => "1/4",
        }
    }
}
