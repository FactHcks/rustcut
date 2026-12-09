use serde::{Deserialize, Serialize};

use crate::time::TimeUs;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[repr(u32)]
pub enum BlendMode {
    #[default]
    Normal = 0,
    Add = 1,
    Screen = 2,
    Multiply = 3,
    Overlay = 4,
    Darken = 5,
    Lighten = 6,
    Difference = 7,
}

impl BlendMode {
    pub const ALL: [BlendMode; 8] = [
        BlendMode::Normal,
        BlendMode::Add,
        BlendMode::Screen,
        BlendMode::Multiply,
        BlendMode::Overlay,
        BlendMode::Darken,
        BlendMode::Lighten,
        BlendMode::Difference,
    ];

    pub fn label(self) -> &'static str {
        match self {
            BlendMode::Normal => "Normal",
            BlendMode::Add => "Add",
            BlendMode::Screen => "Screen",
            BlendMode::Multiply => "Multiply",
            BlendMode::Overlay => "Overlay",
            BlendMode::Darken => "Darken",
            BlendMode::Lighten => "Lighten",
            BlendMode::Difference => "Difference",
        }
    }

    pub fn shader_id(self) -> u32 {
        self as u32
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Transform2D {
    /// Normalized canvas offset (`0.0, 0.0` = centered; `1.0` = full width/height).
    pub position: [f32; 2],
    /// Uniform/non-uniform scale (`1.0, 1.0` = 100%).
    pub scale: [f32; 2],
    /// Clockwise rotation in degrees.
    pub rotation_deg: f32,
    /// Anchor point relative to clip center (`0.0, 0.0` = center).
    pub anchor: [f32; 2],
    /// Optional 2.5D tilt angles in degrees (`pitch_x`, `yaw_y`).
    pub tilt_deg: [f32; 2],
    /// Opacity (`0.0..=1.0`).
    pub opacity: f32,
    pub blend_mode: BlendMode,
    pub flip_x: bool,
    pub flip_y: bool,
}

impl Default for Transform2D {
    fn default() -> Self {
        Self {
            position: [0.0, 0.0],
            scale: [1.0, 1.0],
            rotation_deg: 0.0,
            anchor: [0.0, 0.0],
            tilt_deg: [0.0, 0.0],
            opacity: 1.0,
            blend_mode: BlendMode::Normal,
            flip_x: false,
            flip_y: false,
        }
    }
}

/// Color grading parameters matching CapCut's Adjustment panel + 3D LUT support.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ColorGrade {
    /// -1.0..=1.0 (in EV stops, roughly -2..+2 EV)
    pub exposure: f32,
    /// -1.0..=1.0
    pub contrast: f32,
    /// -1.0..=1.0
    pub highlights: f32,
    /// -1.0..=1.0
    pub shadows: f32,
    /// -1.0..=1.0
    pub whites: f32,
    /// -1.0..=1.0
    pub blacks: f32,
    /// -1.0..=1.0 (cool to warm)
    pub temp: f32,
    /// -1.0..=1.0 (green to magenta)
    pub tint: f32,
    /// -1.0..=1.0
    pub saturation: f32,
    /// -1.0..=1.0
    pub vibrance: f32,
    /// 0.0..=1.0
    pub sharpen: f32,
    /// 0.0..=1.0
    pub vignette: f32,
    /// 0.0..=1.0
    pub film_grain: f32,
    /// Optional path to a `.cube` 3D LUT file.
    pub lut_path: Option<String>,
    /// 0.0..=1.0 blend strength for 3D LUT.
    pub lut_intensity: f32,
}

impl Default for ColorGrade {
    fn default() -> Self {
        Self {
            exposure: 0.0,
            contrast: 0.0,
            highlights: 0.0,
            shadows: 0.0,
            whites: 0.0,
            blacks: 0.0,
            temp: 0.0,
            tint: 0.0,
            saturation: 0.0,
            vibrance: 0.0,
            sharpen: 0.0,
            vignette: 0.0,
            film_grain: 0.0,
            lut_path: None,
            lut_intensity: 1.0,
        }
    }
}

impl ColorGrade {
    pub fn is_identity(&self) -> bool {
        let eps = 1e-4;
        self.exposure.abs() < eps
            && self.contrast.abs() < eps
            && self.highlights.abs() < eps
            && self.shadows.abs() < eps
            && self.whites.abs() < eps
            && self.blacks.abs() < eps
            && self.temp.abs() < eps
            && self.tint.abs() < eps
            && self.saturation.abs() < eps
            && self.vibrance.abs() < eps
            && self.sharpen.abs() < eps
            && self.vignette.abs() < eps
            && self.film_grain.abs() < eps
            && self.lut_path.is_none()
    }

    pub fn preset_cinematic() -> Self {
        Self {
            contrast: 0.18,
            highlights: -0.12,
            shadows: 0.1,
            temp: 0.14,
            tint: -0.04,
            saturation: -0.08,
            vibrance: 0.22,
            vignette: 0.28,
            film_grain: 0.12,
            ..Default::default()
        }
    }

    pub fn preset_vivid() -> Self {
        Self {
            exposure: 0.08,
            contrast: 0.2,
            saturation: 0.25,
            vibrance: 0.35,
            sharpen: 0.2,
            ..Default::default()
        }
    }

    pub fn preset_noir() -> Self {
        Self {
            contrast: 0.45,
            blacks: -0.25,
            whites: 0.2,
            saturation: -1.0,
            vignette: 0.45,
            film_grain: 0.3,
            ..Default::default()
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[repr(u32)]
pub enum MaskShape {
    #[default]
    None = 0,
    SplitLinear = 1,
    MirrorStrip = 2,
    Circle = 3,
    Rectangle = 4,
    Heart = 5,
    Star = 6,
}

impl MaskShape {
    pub const ALL: [MaskShape; 7] = [
        MaskShape::None,
        MaskShape::SplitLinear,
        MaskShape::MirrorStrip,
        MaskShape::Circle,
        MaskShape::Rectangle,
        MaskShape::Heart,
        MaskShape::Star,
    ];

    pub fn label(self) -> &'static str {
        match self {
            MaskShape::None => "None",
            MaskShape::SplitLinear => "Split Linear",
            MaskShape::MirrorStrip => "Mirror Strip",
            MaskShape::Circle => "Circle",
            MaskShape::Rectangle => "Rectangle",
            MaskShape::Heart => "Heart",
            MaskShape::Star => "Star",
        }
    }

    pub fn shader_id(self) -> u32 {
        self as u32
    }
}

/// CapCut-style GPU clip mask evaluated directly in the compositor pass.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ClipMask {
    pub shape: MaskShape,
    /// Center in normalized UV space (`0.5, 0.5` = center).
    pub center: [f32; 2],
    /// Mask width/height radii (`0.35, 0.35` default).
    pub size: [f32; 2],
    pub rotation_deg: f32,
    /// Soft edge feather (`0.0..=0.5`).
    pub feather: f32,
    pub invert: bool,
}

impl Default for ClipMask {
    fn default() -> Self {
        Self {
            shape: MaskShape::None,
            center: [0.5, 0.5],
            size: [0.35, 0.35],
            rotation_deg: 0.0,
            feather: 0.04,
            invert: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u32)]
pub enum VfxKind {
    ChromaticAberration = 0,
    NeonGlow = 1,
    DirectionalMotionBlur = 2,
    RadialMotionBlur = 3,
    CameraShake = 4,
    VhsGlitch = 5,
    LensDistortion = 6,
    Pixelate = 7,
    ChromaKey = 8,
    HalftoneComic = 9,
    ThermalVision = 10,
    MirrorKaleidoscope = 11,
}

impl VfxKind {
    pub const ALL: [VfxKind; 12] = [
        VfxKind::ChromaticAberration,
        VfxKind::NeonGlow,
        VfxKind::DirectionalMotionBlur,
        VfxKind::RadialMotionBlur,
        VfxKind::CameraShake,
        VfxKind::VhsGlitch,
        VfxKind::LensDistortion,
        VfxKind::Pixelate,
        VfxKind::ChromaKey,
        VfxKind::HalftoneComic,
        VfxKind::ThermalVision,
        VfxKind::MirrorKaleidoscope,
    ];

    pub fn label(self) -> &'static str {
        match self {
            VfxKind::ChromaticAberration => "Chromatic Aberration",
            VfxKind::NeonGlow => "Neon Glow / Halation",
            VfxKind::DirectionalMotionBlur => "Directional Motion Blur",
            VfxKind::RadialMotionBlur => "Radial Motion Blur",
            VfxKind::CameraShake => "Camera Shake",
            VfxKind::VhsGlitch => "VHS / Glitch",
            VfxKind::LensDistortion => "Lens Distortion",
            VfxKind::Pixelate => "Pixelate",
            VfxKind::ChromaKey => "Chroma Key",
            VfxKind::HalftoneComic => "Halftone Comic",
            VfxKind::ThermalVision => "Thermal Vision",
            VfxKind::MirrorKaleidoscope => "Mirror Kaleidoscope",
        }
    }

    pub fn shader_id(self) -> u32 {
        self as u32
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChromaKeyParams {
    /// Target key color in RGB `0.0..=1.0` (defaults to green screen `[0.0, 0.85, 0.15]`).
    pub key_color: [f32; 3],
    /// Similarity tolerance (`0.0..=1.0`).
    pub similarity: f32,
    /// Edge feather smoothness (`0.0..=1.0`).
    pub smoothness: f32,
    /// Green/blue spill suppression (`0.0..=1.0`).
    pub spill_suppression: f32,
}

impl Default for ChromaKeyParams {
    fn default() -> Self {
        Self {
            key_color: [0.0, 0.85, 0.15],
            similarity: 0.35,
            smoothness: 0.12,
            spill_suppression: 0.5,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VfxInstance {
    pub kind: VfxKind,
    pub enabled: bool,
    /// Primary intensity (`0.0..=1.0`).
    pub intensity: f32,
    /// Secondary parameter (angle for motion blur, speed for shake, pixel block size, threshold for glow).
    pub param_a: f32,
    /// Tertiary parameter.
    pub param_b: f32,
    /// Dedicated ChromaKey settings (used when `kind == VfxKind::ChromaKey`).
    pub chroma_key: ChromaKeyParams,
}

impl VfxInstance {
    pub fn new(kind: VfxKind) -> Self {
        Self {
            kind,
            enabled: true,
            intensity: 0.5,
            param_a: 0.5,
            param_b: 0.25,
            chroma_key: ChromaKeyParams::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AudioSettings {
    /// Volume in decibels (`-60.0..=+24.0`, `0.0` = unity).
    pub volume_db: f32,
    pub muted: bool,
    pub fade_in_us: TimeUs,
    pub fade_out_us: TimeUs,
    /// Stereo pan (`-1.0` left .. `1.0` right).
    pub pan: f32,
}

impl Default for AudioSettings {
    fn default() -> Self {
        Self {
            volume_db: 0.0,
            muted: false,
            fade_in_us: 0,
            fade_out_us: 0,
            pan: 0.0,
        }
    }
}

impl AudioSettings {
    pub fn linear_gain(&self) -> f32 {
        if self.muted || self.volume_db <= -59.5 {
            0.0
        } else {
            10.0_f32.powf(self.volume_db / 20.0)
        }
    }

    pub fn envelope_gain(&self, local_time_us: TimeUs, duration_us: TimeUs) -> f32 {
        let mut g = self.linear_gain();
        if self.fade_in_us > 0 && local_time_us < self.fade_in_us {
            g *= (local_time_us as f32 / self.fade_in_us as f32).clamp(0.0, 1.0);
        }
        if self.fade_out_us > 0 && local_time_us > duration_us - self.fade_out_us {
            let rem = (duration_us - local_time_us).max(0);
            g *= (rem as f32 / self.fade_out_us as f32).clamp(0.0, 1.0);
        }
        g
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum TextAlignment {
    Left,
    #[default]
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum CaptionAnimationStyle {
    #[default]
    None,
    PopInHighlight,
    Bounce,
    KaraokeFill,
    OutlineGlow,
}

impl CaptionAnimationStyle {
    pub const ALL: [CaptionAnimationStyle; 5] = [
        CaptionAnimationStyle::None,
        CaptionAnimationStyle::PopInHighlight,
        CaptionAnimationStyle::Bounce,
        CaptionAnimationStyle::KaraokeFill,
        CaptionAnimationStyle::OutlineGlow,
    ];

    pub fn label(self) -> &'static str {
        match self {
            CaptionAnimationStyle::None => "Static",
            CaptionAnimationStyle::PopInHighlight => "Pop-In Highlight",
            CaptionAnimationStyle::Bounce => "Bounce",
            CaptionAnimationStyle::KaraokeFill => "Karaoke Fill",
            CaptionAnimationStyle::OutlineGlow => "Outline / Glow",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TextStyle {
    pub content: String,
    pub font_family: String,
    pub font_size: f32,
    pub color: [f32; 4],
    pub stroke_color: [f32; 4],
    pub stroke_width: f32,
    pub bubble_enabled: bool,
    pub bubble_color: [f32; 4],
    pub bubble_radius: f32,
    pub glow_enabled: bool,
    pub glow_color: [f32; 4],
    pub alignment: TextAlignment,
    pub bold: bool,
    pub italic: bool,
    pub caption_style: CaptionAnimationStyle,
    /// Optional active word index / timing for animated captions.
    pub highlight_color: [f32; 4],
}

impl Default for TextStyle {
    fn default() -> Self {
        Self {
            content: "Default Text".to_string(),
            font_family: "Inter".to_string(),
            font_size: 48.0,
            color: [1.0, 1.0, 1.0, 1.0],
            stroke_color: [0.0, 0.0, 0.0, 1.0],
            stroke_width: 2.5,
            bubble_enabled: false,
            bubble_color: [0.0, 0.77, 0.80, 0.85],
            bubble_radius: 10.0,
            glow_enabled: false,
            glow_color: [0.0, 0.77, 0.80, 0.9],
            alignment: TextAlignment::Center,
            bold: true,
            italic: false,
            caption_style: CaptionAnimationStyle::None,
            highlight_color: [0.0, 0.77, 0.80, 1.0],
        }
    }
}
