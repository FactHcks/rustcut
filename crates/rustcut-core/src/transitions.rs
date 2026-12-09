use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use uuid::Uuid;

use crate::easing::EasingCurve;
use crate::time::TimeUs;

pub type TransitionId = Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TransitionCategory {
    BasicAndFade,
    CameraAndWhip,
    ZoomAndWarp,
    SlideAndSplit,
    GlitchAndDigital,
    BlurAndLight,
    GeometricAndIris,
    LiquidAndOrganic,
}

impl TransitionCategory {
    pub const ALL: [TransitionCategory; 8] = [
        TransitionCategory::BasicAndFade,
        TransitionCategory::CameraAndWhip,
        TransitionCategory::ZoomAndWarp,
        TransitionCategory::SlideAndSplit,
        TransitionCategory::GlitchAndDigital,
        TransitionCategory::BlurAndLight,
        TransitionCategory::GeometricAndIris,
        TransitionCategory::LiquidAndOrganic,
    ];

    pub fn label(self) -> &'static str {
        match self {
            TransitionCategory::BasicAndFade => "Basic & Fade",
            TransitionCategory::CameraAndWhip => "Camera & Whip",
            TransitionCategory::ZoomAndWarp => "Zoom & Warp",
            TransitionCategory::SlideAndSplit => "Slide & Split",
            TransitionCategory::GlitchAndDigital => "Glitch & Digital",
            TransitionCategory::BlurAndLight => "Blur & Light",
            TransitionCategory::GeometricAndIris => "Geometric & Iris",
            TransitionCategory::LiquidAndOrganic => "Liquid & Organic",
        }
    }
}

/// All 60 GPU WGSL Transitions across 8 Categories.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u32)]
pub enum TransitionKind {
    // --- Basic & Fade (8) ---
    CrossDissolve = 0,
    DipToBlack = 1,
    DipToWhite = 2,
    LumaFade = 3,
    AdditiveGlowDissolve = 4,
    FilmBurn = 5,

    // --- Camera & Whip Motion (9) ---
    WhipPan = 6,
    FastPushIn = 7,
    FastPullOut = 8,
    CameraShakeCut = 9,
    Flip3D = 10,
    SpinZoom = 11,
    PendulumSwing = 12,

    // --- Zoom & Warp (8) ---
    HyperZoomIn = 13,
    HyperZoomOut = 14,
    OpticalBarrelWarp = 15,
    PinchBulge = 16,
    SwirlVortex = 17,
    RippleWave = 18,

    // --- Slide & Split (9) ---
    Slide = 19,
    PushCut = 20,
    SplitHorizontal = 21,
    SplitVertical = 22,
    DiagonalSlice = 23,
    BlindsVenetians = 24,
    BarnDoors = 25,

    // --- Glitch & Digital (8) ---
    RgbSplitGlitch = 26,
    VhsTrackingTear = 27,
    BlockPixelateDissolve = 28,
    DatamoshDisplacement = 29,
    CrtScanlineWipe = 30,
    SignalStaticCut = 31,

    // --- Blur & Light (7) ---
    DirectionalMotionBlurWipe = 32,
    RadialZoomBlur = 33,
    GaussianDefocusDissolve = 34,
    AnamorphicFlareWipe = 35,
    FlashExposureBurst = 36,

    // --- Geometric & Iris (7) ---
    CircleIris = 37,
    DiamondWipe = 38,
    HeartWipe = 39,
    ClockRadialSweep = 40,
    StarburstWipe = 41,

    // --- Expanded Transitions (42..59) ---
    ExposureBloomFade = 42,
    VintageSepiaFade = 43,
    DutchRollCut = 44,
    CubeRotate3D = 45,
    KaleidoscopeWarp = 46,
    FisheyeBounce = 47,
    PageCurl = 48,
    MosaicTilesFlip = 49,
    HologramInterference = 50,
    MatrixDigitalRain = 51,
    PrismRefraction = 52,
    BokehLightLeak = 53,
    HexagonGridWipe = 54,
    CrosshairShutter = 55,

    // --- Liquid & Organic (4) ---
    LiquidMelt = 56,
    InkBleedSpread = 57,
    SmokeTurbulence = 58,
    WaterDropSplash = 59,
}

impl TransitionKind {
    pub const ALL: [TransitionKind; 60] = [
        // Basic & Fade (8)
        TransitionKind::CrossDissolve,
        TransitionKind::DipToBlack,
        TransitionKind::DipToWhite,
        TransitionKind::LumaFade,
        TransitionKind::AdditiveGlowDissolve,
        TransitionKind::FilmBurn,
        TransitionKind::ExposureBloomFade,
        TransitionKind::VintageSepiaFade,
        // Camera & Whip Motion (9)
        TransitionKind::WhipPan,
        TransitionKind::FastPushIn,
        TransitionKind::FastPullOut,
        TransitionKind::CameraShakeCut,
        TransitionKind::Flip3D,
        TransitionKind::SpinZoom,
        TransitionKind::PendulumSwing,
        TransitionKind::DutchRollCut,
        TransitionKind::CubeRotate3D,
        // Zoom & Warp (8)
        TransitionKind::HyperZoomIn,
        TransitionKind::HyperZoomOut,
        TransitionKind::OpticalBarrelWarp,
        TransitionKind::PinchBulge,
        TransitionKind::SwirlVortex,
        TransitionKind::RippleWave,
        TransitionKind::KaleidoscopeWarp,
        TransitionKind::FisheyeBounce,
        // Slide & Split (9)
        TransitionKind::Slide,
        TransitionKind::PushCut,
        TransitionKind::SplitHorizontal,
        TransitionKind::SplitVertical,
        TransitionKind::DiagonalSlice,
        TransitionKind::BlindsVenetians,
        TransitionKind::BarnDoors,
        TransitionKind::PageCurl,
        TransitionKind::MosaicTilesFlip,
        // Glitch & Digital (8)
        TransitionKind::RgbSplitGlitch,
        TransitionKind::VhsTrackingTear,
        TransitionKind::BlockPixelateDissolve,
        TransitionKind::DatamoshDisplacement,
        TransitionKind::CrtScanlineWipe,
        TransitionKind::SignalStaticCut,
        TransitionKind::HologramInterference,
        TransitionKind::MatrixDigitalRain,
        // Blur & Light (7)
        TransitionKind::DirectionalMotionBlurWipe,
        TransitionKind::RadialZoomBlur,
        TransitionKind::GaussianDefocusDissolve,
        TransitionKind::AnamorphicFlareWipe,
        TransitionKind::FlashExposureBurst,
        TransitionKind::PrismRefraction,
        TransitionKind::BokehLightLeak,
        // Geometric & Iris (7)
        TransitionKind::CircleIris,
        TransitionKind::DiamondWipe,
        TransitionKind::HeartWipe,
        TransitionKind::ClockRadialSweep,
        TransitionKind::StarburstWipe,
        TransitionKind::HexagonGridWipe,
        TransitionKind::CrosshairShutter,
        // Liquid & Organic (4)
        TransitionKind::LiquidMelt,
        TransitionKind::InkBleedSpread,
        TransitionKind::SmokeTurbulence,
        TransitionKind::WaterDropSplash,
    ];

    pub fn shader_id(self) -> u32 {
        self as u32
    }

    pub fn category(self) -> TransitionCategory {
        match self as u32 {
            0..=5 | 42..=43 => TransitionCategory::BasicAndFade,
            6..=12 | 44..=45 => TransitionCategory::CameraAndWhip,
            13..=18 | 46..=47 => TransitionCategory::ZoomAndWarp,
            19..=25 | 48..=49 => TransitionCategory::SlideAndSplit,
            26..=31 | 50..=51 => TransitionCategory::GlitchAndDigital,
            32..=36 | 52..=53 => TransitionCategory::BlurAndLight,
            37..=41 | 54..=55 => TransitionCategory::GeometricAndIris,
            _ => TransitionCategory::LiquidAndOrganic,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            TransitionKind::CrossDissolve => "Cross Dissolve",
            TransitionKind::DipToBlack => "Dip to Black",
            TransitionKind::DipToWhite => "Dip to White",
            TransitionKind::LumaFade => "Luma Fade",
            TransitionKind::AdditiveGlowDissolve => "Additive Glow Dissolve",
            TransitionKind::FilmBurn => "Film Burn",
            TransitionKind::ExposureBloomFade => "Exposure Bloom Fade",
            TransitionKind::VintageSepiaFade => "Vintage Sepia Fade",
            TransitionKind::WhipPan => "Whip Pan",
            TransitionKind::FastPushIn => "Fast Push In",
            TransitionKind::FastPullOut => "Fast Pull Out",
            TransitionKind::CameraShakeCut => "Camera Shake Cut",
            TransitionKind::Flip3D => "3D Flip",
            TransitionKind::SpinZoom => "Spin Zoom",
            TransitionKind::PendulumSwing => "Pendulum Swing",
            TransitionKind::DutchRollCut => "Dutch Roll Cut",
            TransitionKind::CubeRotate3D => "3D Cube Rotate",
            TransitionKind::HyperZoomIn => "Hyper Zoom In",
            TransitionKind::HyperZoomOut => "Hyper Zoom Out",
            TransitionKind::OpticalBarrelWarp => "Optical Barrel Warp",
            TransitionKind::PinchBulge => "Pinch Bulge",
            TransitionKind::SwirlVortex => "Swirl Vortex",
            TransitionKind::RippleWave => "Ripple Wave",
            TransitionKind::KaleidoscopeWarp => "Kaleidoscope Warp",
            TransitionKind::FisheyeBounce => "Fisheye Bounce",
            TransitionKind::Slide => "Slide",
            TransitionKind::PushCut => "Push Cut",
            TransitionKind::SplitHorizontal => "Split Horizontal",
            TransitionKind::SplitVertical => "Split Vertical",
            TransitionKind::DiagonalSlice => "Diagonal Slice",
            TransitionKind::BlindsVenetians => "Blinds Venetians",
            TransitionKind::BarnDoors => "Barn Doors",
            TransitionKind::PageCurl => "Page Curl",
            TransitionKind::MosaicTilesFlip => "Mosaic Tiles Flip",
            TransitionKind::RgbSplitGlitch => "RGB Split Glitch",
            TransitionKind::VhsTrackingTear => "VHS Tracking Tear",
            TransitionKind::BlockPixelateDissolve => "Block Pixelate Dissolve",
            TransitionKind::DatamoshDisplacement => "Datamosh Displacement",
            TransitionKind::CrtScanlineWipe => "CRT Scanline Wipe",
            TransitionKind::SignalStaticCut => "Signal Static Cut",
            TransitionKind::HologramInterference => "Hologram Interference",
            TransitionKind::MatrixDigitalRain => "Matrix Digital Rain",
            TransitionKind::DirectionalMotionBlurWipe => "Directional Motion Blur Wipe",
            TransitionKind::RadialZoomBlur => "Radial Zoom Blur",
            TransitionKind::GaussianDefocusDissolve => "Gaussian Defocus Dissolve",
            TransitionKind::AnamorphicFlareWipe => "Anamorphic Flare Wipe",
            TransitionKind::FlashExposureBurst => "Flash Exposure Burst",
            TransitionKind::PrismRefraction => "Prism Refraction",
            TransitionKind::BokehLightLeak => "Bokeh Light Leak",
            TransitionKind::CircleIris => "Circle Iris",
            TransitionKind::DiamondWipe => "Diamond Wipe",
            TransitionKind::HeartWipe => "Heart Wipe",
            TransitionKind::ClockRadialSweep => "Clock Radial Sweep",
            TransitionKind::StarburstWipe => "Starburst Wipe",
            TransitionKind::HexagonGridWipe => "Hexagon Grid Wipe",
            TransitionKind::CrosshairShutter => "Crosshair Shutter",
            TransitionKind::LiquidMelt => "Liquid Melt",
            TransitionKind::InkBleedSpread => "Ink Bleed Spread",
            TransitionKind::SmokeTurbulence => "Smoke Turbulence",
            TransitionKind::WaterDropSplash => "Water Drop Splash",
        }
    }

    pub fn by_category(category: TransitionCategory) -> Vec<TransitionKind> {
        Self::ALL
            .into_iter()
            .filter(|t| t.category() == category)
            .collect()
    }

    pub fn direction_labels(self) -> Option<&'static [&'static str]> {
        match self {
            TransitionKind::WhipPan
            | TransitionKind::Slide
            | TransitionKind::PushCut
            | TransitionKind::DirectionalMotionBlurWipe
            | TransitionKind::LiquidMelt => Some(&["Left", "Right", "Up", "Down"]),
            TransitionKind::Flip3D | TransitionKind::CubeRotate3D => {
                Some(&["Horizontal", "Vertical"])
            }
            TransitionKind::SplitHorizontal
            | TransitionKind::SplitVertical
            | TransitionKind::BarnDoors => Some(&["Open", "Close"]),
            _ => None,
        }
    }

    /// Maps a CapCut transition name/identifier onto the closest RustCut GPU transition.
    pub fn from_capcut_name(name: &str) -> Self {
        let lower = name.to_ascii_lowercase();
        if lower.contains("black") {
            TransitionKind::DipToBlack
        } else if lower.contains("white") || lower.contains("flash") {
            TransitionKind::FlashExposureBurst
        } else if lower.contains("whip") {
            TransitionKind::WhipPan
        } else if lower.contains("pull") {
            TransitionKind::FastPullOut
        } else if lower.contains("push") {
            TransitionKind::FastPushIn
        } else if lower.contains("shake") {
            TransitionKind::CameraShakeCut
        } else if lower.contains("flip") {
            TransitionKind::Flip3D
        } else if lower.contains("spin") || lower.contains("rotate") {
            TransitionKind::SpinZoom
        } else if lower.contains("zoom_out") || lower.contains("zoom out") {
            TransitionKind::HyperZoomOut
        } else if lower.contains("zoom") {
            TransitionKind::HyperZoomIn
        } else if lower.contains("glitch") || lower.contains("rgb") {
            TransitionKind::RgbSplitGlitch
        } else if lower.contains("vhs") {
            TransitionKind::VhsTrackingTear
        } else if lower.contains("blur") {
            TransitionKind::RadialZoomBlur
        } else if lower.contains("burn") || lower.contains("film") {
            TransitionKind::FilmBurn
        } else if lower.contains("slide") {
            TransitionKind::Slide
        } else if lower.contains("circle") || lower.contains("iris") {
            TransitionKind::CircleIris
        } else if lower.contains("heart") {
            TransitionKind::HeartWipe
        } else if lower.contains("clock") {
            TransitionKind::ClockRadialSweep
        } else if lower.contains("swirl") || lower.contains("vortex") {
            TransitionKind::SwirlVortex
        } else if lower.contains("ripple") || lower.contains("wave") {
            TransitionKind::RippleWave
        } else if lower.contains("glow") || lower.contains("flare") {
            TransitionKind::AdditiveGlowDissolve
        } else {
            TransitionKind::CrossDissolve
        }
    }
}

/// Transition attached at the junction between two adjacent clips on the same track.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TransitionJunction {
    pub id: TransitionId,
    pub left_clip_id: Uuid,
    pub right_clip_id: Uuid,
    pub kind: TransitionKind,
    /// Total overlap/transition window centered on the junction (`duration_us / 2` on each side).
    pub duration_us: TimeUs,
    pub easing: EasingCurve,
    /// Directional selector (e.g., 0=Left/Open/Horiz, 1=Right/Close/Vert, 2=Up, 3=Down).
    pub direction: f32,
    /// Effect intensity multiplier (`0.0..=2.0`, default `1.0`).
    pub intensity: f32,
    pub custom_params: BTreeMap<String, f32>,
}

impl TransitionJunction {
    pub fn new(left_clip_id: Uuid, right_clip_id: Uuid, kind: TransitionKind) -> Self {
        Self {
            id: Uuid::new_v4(),
            left_clip_id,
            right_clip_id,
            kind,
            duration_us: 500_000, // 0.5s CapCut default
            easing: EasingCurve::EaseInOut,
            direction: 0.0,
            intensity: 1.0,
            custom_params: BTreeMap::new(),
        }
    }

    /// Evaluates normalized eased progress (`0.0..=1.0`) if `time_us` is inside the junction window.
    pub fn evaluate_progress(&self, junction_time_us: TimeUs, time_us: TimeUs) -> Option<f32> {
        let half = (self.duration_us / 2).max(1);
        let start = junction_time_us - half;
        let end = junction_time_us + half;
        if time_us < start || time_us > end {
            return None;
        }
        let raw = ((time_us - start) as f32 / (end - start) as f32).clamp(0.0, 1.0);
        Some(self.easing.evaluate(raw))
    }
}

/// Single-clip In / Out / Combo animations (CapCut Animation tab).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ClipAnimationKind {
    None,
    Fade,
    ZoomIn,
    ZoomOut,
    SlideLeft,
    SlideRight,
    SlideUp,
    SlideDown,
    Bounce,
    Spin,
    Shake,
    Pendulum,
}

impl ClipAnimationKind {
    pub const ALL: [ClipAnimationKind; 12] = [
        ClipAnimationKind::None,
        ClipAnimationKind::Fade,
        ClipAnimationKind::ZoomIn,
        ClipAnimationKind::ZoomOut,
        ClipAnimationKind::SlideLeft,
        ClipAnimationKind::SlideRight,
        ClipAnimationKind::SlideUp,
        ClipAnimationKind::SlideDown,
        ClipAnimationKind::Bounce,
        ClipAnimationKind::Spin,
        ClipAnimationKind::Shake,
        ClipAnimationKind::Pendulum,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ClipAnimationKind::None => "None",
            ClipAnimationKind::Fade => "Fade",
            ClipAnimationKind::ZoomIn => "Zoom In",
            ClipAnimationKind::ZoomOut => "Zoom Out",
            ClipAnimationKind::SlideLeft => "Slide Left",
            ClipAnimationKind::SlideRight => "Slide Right",
            ClipAnimationKind::SlideUp => "Slide Up",
            ClipAnimationKind::SlideDown => "Slide Down",
            ClipAnimationKind::Bounce => "Bounce",
            ClipAnimationKind::Spin => "Spin",
            ClipAnimationKind::Shake => "Shake",
            ClipAnimationKind::Pendulum => "Pendulum",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClipAnimationSlot {
    pub kind: ClipAnimationKind,
    pub duration_us: TimeUs,
    pub easing: EasingCurve,
}

impl Default for ClipAnimationSlot {
    fn default() -> Self {
        Self {
            kind: ClipAnimationKind::None,
            duration_us: 500_000,
            easing: EasingCurve::EaseOut,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ClipAnimations {
    pub anim_in: ClipAnimationSlot,
    pub anim_out: ClipAnimationSlot,
    pub combo: ClipAnimationSlot,
}

/// Evaluated transform delta produced by clip In/Out/Combo animations.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnimationDelta {
    pub translate: [f32; 2],
    pub scale_mul: [f32; 2],
    pub rotation_deg: f32,
    pub opacity_mul: f32,
}

impl Default for AnimationDelta {
    fn default() -> Self {
        Self {
            translate: [0.0, 0.0],
            scale_mul: [1.0, 1.0],
            rotation_deg: 0.0,
            opacity_mul: 1.0,
        }
    }
}

impl ClipAnimations {
    pub fn evaluate(&self, local_time_us: TimeUs, clip_duration_us: TimeUs) -> AnimationDelta {
        let mut delta = AnimationDelta::default();
        if clip_duration_us <= 0 {
            return delta;
        }

        // In animation
        if self.anim_in.kind != ClipAnimationKind::None && self.anim_in.duration_us > 0 {
            let dur = self.anim_in.duration_us.min(clip_duration_us);
            if local_time_us < dur {
                let raw = (local_time_us as f32 / dur as f32).clamp(0.0, 1.0);
                let p = self.anim_in.easing.evaluate(raw);
                apply_anim_phase(self.anim_in.kind, p, &mut delta);
            }
        }

        // Out animation
        if self.anim_out.kind != ClipAnimationKind::None && self.anim_out.duration_us > 0 {
            let dur = self.anim_out.duration_us.min(clip_duration_us);
            let start_out = clip_duration_us - dur;
            if local_time_us > start_out {
                let raw = ((local_time_us - start_out) as f32 / dur as f32).clamp(0.0, 1.0);
                let p = 1.0 - self.anim_out.easing.evaluate(raw);
                apply_anim_phase(self.anim_out.kind, p, &mut delta);
            }
        }

        // Combo animation across entire clip
        if self.combo.kind != ClipAnimationKind::None {
            let raw = (local_time_us as f32 / clip_duration_us as f32).clamp(0.0, 1.0);
            let p = self.combo.easing.evaluate(raw);
            apply_combo_phase(self.combo.kind, p, &mut delta);
        }

        delta
    }
}

fn apply_anim_phase(kind: ClipAnimationKind, p: f32, delta: &mut AnimationDelta) {
    let inv = 1.0 - p;
    match kind {
        ClipAnimationKind::None => {}
        ClipAnimationKind::Fade => delta.opacity_mul *= p,
        ClipAnimationKind::ZoomIn => {
            let s = 0.25 + 0.75 * p;
            delta.scale_mul[0] *= s;
            delta.scale_mul[1] *= s;
            delta.opacity_mul *= p;
        }
        ClipAnimationKind::ZoomOut => {
            let s = 1.0 + 0.6 * inv;
            delta.scale_mul[0] *= s;
            delta.scale_mul[1] *= s;
            delta.opacity_mul *= p;
        }
        ClipAnimationKind::SlideLeft => delta.translate[0] += inv * 1.0,
        ClipAnimationKind::SlideRight => delta.translate[0] -= inv * 1.0,
        ClipAnimationKind::SlideUp => delta.translate[1] += inv * 1.0,
        ClipAnimationKind::SlideDown => delta.translate[1] -= inv * 1.0,
        ClipAnimationKind::Bounce => {
            let overshoot = 1.0 + (p * std::f32::consts::PI * 2.5).sin() * 0.22 * inv;
            delta.scale_mul[0] *= overshoot;
            delta.scale_mul[1] *= overshoot;
            delta.opacity_mul *= p.min(1.0);
        }
        ClipAnimationKind::Spin => {
            delta.rotation_deg += inv * 360.0;
            delta.opacity_mul *= p;
        }
        ClipAnimationKind::Shake => {
            let s = (p * std::f32::consts::TAU * 5.0).sin() * 0.05 * inv;
            delta.translate[0] += s;
            delta.rotation_deg += s * 40.0;
        }
        ClipAnimationKind::Pendulum => {
            delta.rotation_deg += (p * std::f32::consts::PI * 3.0).sin() * 25.0 * inv;
        }
    }
}

fn apply_combo_phase(kind: ClipAnimationKind, p: f32, delta: &mut AnimationDelta) {
    let wave = (p * std::f32::consts::TAU).sin();
    match kind {
        ClipAnimationKind::None => {}
        ClipAnimationKind::Pendulum => delta.rotation_deg += wave * 12.0,
        ClipAnimationKind::Bounce => {
            let s = 1.0 + wave.abs() * 0.12;
            delta.scale_mul[0] *= s;
            delta.scale_mul[1] *= s;
        }
        ClipAnimationKind::ZoomIn => {
            let s = 1.0 + 0.25 * p;
            delta.scale_mul[0] *= s;
            delta.scale_mul[1] *= s;
        }
        ClipAnimationKind::ZoomOut => {
            let s = 1.25 - 0.25 * p;
            delta.scale_mul[0] *= s;
            delta.scale_mul[1] *= s;
        }
        ClipAnimationKind::Spin => delta.rotation_deg += p * 360.0,
        ClipAnimationKind::Shake => {
            delta.translate[0] += (p * 40.0).sin() * 0.02;
            delta.translate[1] += (p * 33.0).cos() * 0.02;
        }
        other => apply_anim_phase(other, p, delta),
    }
}
