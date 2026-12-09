use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::time::TimeUs;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
pub enum EasingCurve {
    #[default]
    Linear,
    EaseIn,
    EaseOut,
    EaseInOut,
    CubicBezier {
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
    },
}

impl EasingCurve {
    pub fn label(self) -> &'static str {
        match self {
            EasingCurve::Linear => "Linear",
            EasingCurve::EaseIn => "Ease In",
            EasingCurve::EaseOut => "Ease Out",
            EasingCurve::EaseInOut => "Ease In-Out",
            EasingCurve::CubicBezier { .. } => "Cubic Bezier",
        }
    }

    pub fn evaluate(self, t: f32) -> f32 {
        let u = t.clamp(0.0, 1.0);
        match self {
            EasingCurve::Linear => u,
            EasingCurve::EaseIn => cubic_bezier_eval(0.42, 0.0, 1.0, 1.0, u),
            EasingCurve::EaseOut => cubic_bezier_eval(0.0, 0.0, 0.58, 1.0, u),
            EasingCurve::EaseInOut => cubic_bezier_eval(0.42, 0.0, 0.58, 1.0, u),
            EasingCurve::CubicBezier { x1, y1, x2, y2 } => cubic_bezier_eval(x1, y1, x2, y2, u),
        }
    }
}

/// Evaluates a standard CSS-style cubic-bezier(x1, y1, x2, y2) at input `x` in `[0, 1]`.
pub fn cubic_bezier_eval(x1: f32, y1: f32, x2: f32, y2: f32, x: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }

    let cx = 3.0 * x1;
    let bx = 3.0 * (x2 - x1) - cx;
    let ax = 1.0 - cx - bx;

    let cy = 3.0 * y1;
    let by = 3.0 * (y2 - y1) - cy;
    let ay = 1.0 - cy - by;

    let sample_x = |t: f32| ((ax * t + bx) * t + cx) * t;
    let sample_dx = |t: f32| (3.0 * ax * t + 2.0 * bx) * t + cx;
    let sample_y = |t: f32| ((ay * t + by) * t + cy) * t;

    // Newton-Raphson iterations
    let mut t = x;
    for _ in 0..8 {
        let err = sample_x(t) - x;
        if err.abs() < 1e-6 {
            return sample_y(t);
        }
        let d = sample_dx(t);
        if d.abs() < 1e-6 {
            break;
        }
        t = (t - err / d).clamp(0.0, 1.0);
    }

    // Bisection fallback for steep curves
    let mut lo = 0.0_f32;
    let mut hi = 1.0_f32;
    t = x;
    for _ in 0..24 {
        let sx = sample_x(t);
        if (sx - x).abs() < 1e-6 {
            break;
        }
        if sx < x {
            lo = t;
        } else {
            hi = t;
        }
        t = 0.5 * (lo + hi);
    }

    sample_y(t)
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum AnimatableProperty {
    PositionX,
    PositionY,
    ScaleX,
    ScaleY,
    Rotation,
    AnchorX,
    AnchorY,
    Opacity,
    Volume,
    EffectParam(String),
    TransitionParam(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Keyframe {
    /// Local time relative to the clip start in microseconds.
    pub time_us: TimeUs,
    pub value: f32,
    pub easing: EasingCurve,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct KeyframeTrack {
    pub keyframes: Vec<Keyframe>,
}

impl KeyframeTrack {
    pub fn is_empty(&self) -> bool {
        self.keyframes.is_empty()
    }

    /// Insert or replace a keyframe at `time_us` (within 100us tolerance).
    pub fn set_keyframe(&mut self, time_us: TimeUs, value: f32, easing: EasingCurve) {
        if let Some(existing) = self
            .keyframes
            .iter_mut()
            .find(|k| (k.time_us - time_us).abs() <= 100)
        {
            existing.time_us = time_us;
            existing.value = value;
            existing.easing = easing;
        } else {
            self.keyframes.push(Keyframe {
                time_us,
                value,
                easing,
            });
            self.keyframes.sort_by_key(|k| k.time_us);
        }
    }

    pub fn remove_keyframe_near(&mut self, time_us: TimeUs, tolerance_us: TimeUs) -> bool {
        let before = self.keyframes.len();
        self.keyframes
            .retain(|k| (k.time_us - time_us).abs() > tolerance_us);
        self.keyframes.len() != before
    }

    pub fn has_keyframe_near(&self, time_us: TimeUs, tolerance_us: TimeUs) -> bool {
        self.keyframes
            .iter()
            .any(|k| (k.time_us - time_us).abs() <= tolerance_us)
    }

    pub fn evaluate(&self, local_time_us: TimeUs, default_value: f32) -> f32 {
        if self.keyframes.is_empty() {
            return default_value;
        }
        if self.keyframes.len() == 1 || local_time_us <= self.keyframes[0].time_us {
            return self.keyframes[0].value;
        }
        let last = self.keyframes.last().unwrap();
        if local_time_us >= last.time_us {
            return last.value;
        }

        for pair in self.keyframes.windows(2) {
            let a = &pair[0];
            let b = &pair[1];
            if local_time_us >= a.time_us && local_time_us <= b.time_us {
                let span = (b.time_us - a.time_us).max(1) as f32;
                let raw_t = (local_time_us - a.time_us) as f32 / span;
                let eased = a.easing.evaluate(raw_t);
                return a.value + (b.value - a.value) * eased;
            }
        }
        default_value
    }

    /// Splits the keyframe track at `split_local_us`, shifting the right half to start at 0.
    pub fn split_at(&self, split_local_us: TimeUs, default_value: f32) -> (Self, Self) {
        if self.keyframes.is_empty() {
            return (Self::default(), Self::default());
        }
        let boundary_val = self.evaluate(split_local_us, default_value);
        let mut left = Vec::new();
        let mut right = Vec::new();

        for kf in &self.keyframes {
            if kf.time_us < split_local_us {
                left.push(kf.clone());
            } else if kf.time_us > split_local_us {
                right.push(Keyframe {
                    time_us: kf.time_us - split_local_us,
                    value: kf.value,
                    easing: kf.easing,
                });
            } else {
                left.push(kf.clone());
                right.push(Keyframe {
                    time_us: 0,
                    value: kf.value,
                    easing: kf.easing,
                });
            }
        }

        if !left.is_empty() && !right.is_empty() {
            if left.last().is_some_and(|k| k.time_us < split_local_us) {
                left.push(Keyframe {
                    time_us: split_local_us,
                    value: boundary_val,
                    easing: EasingCurve::Linear,
                });
            }
            if right.first().is_some_and(|k| k.time_us > 0) {
                right.insert(
                    0,
                    Keyframe {
                        time_us: 0,
                        value: boundary_val,
                        easing: EasingCurve::Linear,
                    },
                );
            }
        }

        (
            Self { keyframes: left },
            Self { keyframes: right },
        )
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct KeyframeMap {
    pub tracks: BTreeMap<AnimatableProperty, KeyframeTrack>,
}

impl KeyframeMap {
    pub fn set(
        &mut self,
        prop: AnimatableProperty,
        local_time_us: TimeUs,
        value: f32,
        easing: EasingCurve,
    ) {
        self.tracks
            .entry(prop)
            .or_default()
            .set_keyframe(local_time_us, value, easing);
    }

    pub fn toggle(
        &mut self,
        prop: AnimatableProperty,
        local_time_us: TimeUs,
        current_value: f32,
        easing: EasingCurve,
    ) -> bool {
        let track = self.tracks.entry(prop.clone()).or_default();
        if track.has_keyframe_near(local_time_us, 15_000) {
            track.remove_keyframe_near(local_time_us, 15_000);
            if track.is_empty() {
                self.tracks.remove(&prop);
            }
            false
        } else {
            track.set_keyframe(local_time_us, current_value, easing);
            true
        }
    }

    pub fn has_keyframe_near(&self, prop: &AnimatableProperty, local_time_us: TimeUs) -> bool {
        self.tracks
            .get(prop)
            .is_some_and(|t| t.has_keyframe_near(local_time_us, 15_000))
    }

    pub fn evaluate(&self, prop: &AnimatableProperty, local_time_us: TimeUs, default: f32) -> f32 {
        self.tracks
            .get(prop)
            .map_or(default, |t| t.evaluate(local_time_us, default))
    }

    pub fn all_keyframe_times(&self) -> Vec<TimeUs> {
        let mut times: Vec<TimeUs> = self
            .tracks
            .values()
            .flat_map(|t| t.keyframes.iter().map(|k| k.time_us))
            .collect();
        times.sort_unstable();
        times.dedup();
        times
    }

    pub fn split_at(&self, split_local_us: TimeUs) -> (Self, Self) {
        let mut left = Self::default();
        let mut right = Self::default();
        for (prop, track) in &self.tracks {
            let (lt, rt) = track.split_at(split_local_us, 0.0);
            if !lt.is_empty() {
                left.tracks.insert(prop.clone(), lt);
            }
            if !rt.is_empty() {
                right.tracks.insert(prop.clone(), rt);
            }
        }
        (left, right)
    }
}
