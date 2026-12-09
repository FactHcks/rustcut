use serde::{Deserialize, Serialize};

use crate::time::TimeUs;

pub const MIN_SPEED: f32 = 0.1;
pub const MAX_SPEED: f32 = 100.0;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct VelocityPoint {
    /// Normalized position along clip timeline duration (`0.0..=1.0`).
    pub t: f32,
    /// Instantaneous speed multiplier (`0.1..=10.0` for velocity ramps).
    pub speed: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub enum VelocityCurve {
    #[default]
    None,
    Montage,
    Hero,
    Bullet,
    JumpCut,
    FlashIn,
    FlashOut,
    Custom(Vec<VelocityPoint>),
}

impl VelocityCurve {
    pub fn preset_names() -> &'static [&'static str] {
        &[
            "None",
            "Montage",
            "Hero",
            "Bullet",
            "Jump Cut",
            "Flash In",
            "Flash Out",
        ]
    }

    pub fn label(&self) -> &'static str {
        match self {
            VelocityCurve::None => "None",
            VelocityCurve::Montage => "Montage",
            VelocityCurve::Hero => "Hero",
            VelocityCurve::Bullet => "Bullet",
            VelocityCurve::JumpCut => "Jump Cut",
            VelocityCurve::FlashIn => "Flash In",
            VelocityCurve::FlashOut => "Flash Out",
            VelocityCurve::Custom(_) => "Custom",
        }
    }

    /// CapCut-faithful velocity curve control points.
    pub fn control_points(&self) -> Vec<VelocityPoint> {
        match self {
            VelocityCurve::None => vec![
                VelocityPoint { t: 0.0, speed: 1.0 },
                VelocityPoint { t: 1.0, speed: 1.0 },
            ],
            VelocityCurve::Montage => vec![
                VelocityPoint { t: 0.0, speed: 1.0 },
                VelocityPoint { t: 0.25, speed: 0.4 },
                VelocityPoint { t: 0.5, speed: 4.0 },
                VelocityPoint { t: 0.75, speed: 0.45 },
                VelocityPoint { t: 1.0, speed: 1.0 },
            ],
            VelocityCurve::Hero => vec![
                VelocityPoint { t: 0.0, speed: 3.5 },
                VelocityPoint { t: 0.2, speed: 0.35 },
                VelocityPoint { t: 0.75, speed: 0.35 },
                VelocityPoint { t: 1.0, speed: 3.5 },
            ],
            VelocityCurve::Bullet => vec![
                VelocityPoint { t: 0.0, speed: 4.5 },
                VelocityPoint { t: 0.3, speed: 4.5 },
                VelocityPoint { t: 0.5, speed: 0.25 },
                VelocityPoint { t: 0.8, speed: 0.25 },
                VelocityPoint { t: 1.0, speed: 4.5 },
            ],
            VelocityCurve::JumpCut => vec![
                VelocityPoint { t: 0.0, speed: 1.0 },
                VelocityPoint { t: 0.2, speed: 5.0 },
                VelocityPoint { t: 0.35, speed: 0.5 },
                VelocityPoint { t: 0.55, speed: 5.0 },
                VelocityPoint { t: 0.7, speed: 0.5 },
                VelocityPoint { t: 0.85, speed: 5.0 },
                VelocityPoint { t: 1.0, speed: 1.0 },
            ],
            VelocityCurve::FlashIn => vec![
                VelocityPoint { t: 0.0, speed: 5.0 },
                VelocityPoint { t: 0.25, speed: 1.0 },
                VelocityPoint { t: 1.0, speed: 1.0 },
            ],
            VelocityCurve::FlashOut => vec![
                VelocityPoint { t: 0.0, speed: 1.0 },
                VelocityPoint { t: 0.75, speed: 1.0 },
                VelocityPoint { t: 1.0, speed: 5.0 },
            ],
            VelocityCurve::Custom(pts) => {
                if pts.len() < 2 {
                    vec![
                        VelocityPoint { t: 0.0, speed: 1.0 },
                        VelocityPoint { t: 1.0, speed: 1.0 },
                    ]
                } else {
                    let mut sorted = pts.clone();
                    sorted.sort_by(|a, b| a.t.total_cmp(&b.t));
                    sorted
                }
            }
        }
    }

    /// Evaluates instantaneous speed multiplier at normalized timeline position `u` in `[0, 1]`.
    pub fn speed_at(&self, u: f32) -> f32 {
        let u = u.clamp(0.0, 1.0);
        let pts = self.control_points();
        if u <= pts[0].t {
            return pts[0].speed.clamp(MIN_SPEED, MAX_SPEED);
        }
        let last = pts.last().unwrap();
        if u >= last.t {
            return last.speed.clamp(MIN_SPEED, MAX_SPEED);
        }
        for pair in pts.windows(2) {
            let a = pair[0];
            let b = pair[1];
            if u >= a.t && u <= b.t {
                let span = (b.t - a.t).max(1e-5);
                let frac = (u - a.t) / span;
                // Smoothstep interpolation between velocity ramp nodes
                let smooth = frac * frac * (3.0 - 2.0 * frac);
                return (a.speed + (b.speed - a.speed) * smooth).clamp(MIN_SPEED, MAX_SPEED);
            }
        }
        1.0
    }

    /// Average speed multiplier across the entire curve (integral over [0, 1]).
    pub fn average_speed(&self) -> f32 {
        if matches!(self, VelocityCurve::None) {
            return 1.0;
        }
        const STEPS: usize = 128;
        let mut acc = 0.0_f64;
        for i in 0..STEPS {
            let u0 = i as f32 / STEPS as f32;
            let u1 = (i + 1) as f32 / STEPS as f32;
            acc += 0.5 * (self.speed_at(u0) as f64 + self.speed_at(u1) as f64) / STEPS as f64;
        }
        (acc as f32).clamp(MIN_SPEED, MAX_SPEED)
    }

    /// Normalized source progress (`0.0..=1.0`) corresponding to normalized timeline progress `u`.
    pub fn integrate_normalized(&self, u: f32) -> f32 {
        let u = u.clamp(0.0, 1.0);
        if matches!(self, VelocityCurve::None) {
            return u;
        }
        let avg = self.average_speed() as f64;
        if avg <= 1e-6 {
            return u;
        }
        const STEPS: usize = 64;
        let mut acc = 0.0_f64;
        let du = u as f64 / STEPS as f64;
        for i in 0..STEPS {
            let t0 = (i as f64 * du) as f32;
            let t1 = ((i + 1) as f64 * du) as f32;
            acc += 0.5 * (self.speed_at(t0) as f64 + self.speed_at(t1) as f64) * du;
        }
        (acc / avg).clamp(0.0, 1.0) as f32
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpeedConfig {
    /// Constant speed multiplier (`0.1x..=100.0x`).
    pub rate: f32,
    /// Preserve audio pitch when speed != 1.0 (e.g., via rubberband / atempo filter chain).
    pub pitch_preserve: bool,
    /// Optional CapCut-style velocity ramp curve applied on top of `rate`.
    pub curve: VelocityCurve,
}

impl Default for SpeedConfig {
    fn default() -> Self {
        Self {
            rate: 1.0,
            pitch_preserve: true,
            curve: VelocityCurve::None,
        }
    }
}

impl SpeedConfig {
    pub fn clamped_rate(&self) -> f32 {
        self.rate.clamp(MIN_SPEED, MAX_SPEED)
    }

    pub fn effective_average_speed(&self) -> f32 {
        (self.clamped_rate() * self.curve.average_speed()).clamp(MIN_SPEED, MAX_SPEED)
    }

    /// Maps a local timeline offset (`0..=clip_duration_us`) into a source media timestamp
    /// in `[source_in_us, source_out_us]`.
    pub fn map_timeline_to_source_us(
        &self,
        local_time_us: TimeUs,
        clip_duration_us: TimeUs,
        source_in_us: TimeUs,
        source_out_us: TimeUs,
    ) -> TimeUs {
        if clip_duration_us <= 0 {
            return source_in_us;
        }
        let u = (local_time_us as f64 / clip_duration_us as f64).clamp(0.0, 1.0) as f32;
        let src_span = (source_out_us - source_in_us).max(0) as f64;
        if matches!(self.curve, VelocityCurve::None) {
            let expected = (local_time_us as f64 * self.clamped_rate() as f64).round() as TimeUs;
            return (source_in_us + expected).clamp(source_in_us, source_out_us.max(source_in_us));
        }
        let src_u = self.curve.integrate_normalized(u) as f64;
        source_in_us + (src_u * src_span).round() as TimeUs
    }

    /// Instantaneous speed at local timeline offset.
    pub fn instantaneous_speed(&self, local_time_us: TimeUs, clip_duration_us: TimeUs) -> f32 {
        let u = if clip_duration_us <= 0 {
            0.0
        } else {
            (local_time_us as f32 / clip_duration_us as f32).clamp(0.0, 1.0)
        };
        (self.clamped_rate() * self.curve.speed_at(u)).clamp(MIN_SPEED, MAX_SPEED)
    }

    /// Builds an ffmpeg `atempo` filter chain string for arbitrary constant speeds `0.1x..=100x`
    /// while preserving pitch (`atempo` accepts `0.5..=2.0` per stage).
    pub fn ffmpeg_atempo_chain(&self) -> String {
        let mut remaining = self.effective_average_speed() as f64;
        if (remaining - 1.0).abs() < 1e-3 {
            return "anull".to_string();
        }
        let mut stages = Vec::new();
        while remaining > 2.0 {
            stages.push("atempo=2.0".to_string());
            remaining /= 2.0;
        }
        while remaining < 0.5 {
            stages.push("atempo=0.5".to_string());
            remaining /= 0.5;
        }
        stages.push(format!("atempo={remaining:.4}"));
        stages.join(",")
    }
}
