struct VertexOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> VertexOut {
    var positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -3.0),
        vec2<f32>(3.0, 1.0),
        vec2<f32>(-1.0, 1.0),
    );
    var uvs = array<vec2<f32>, 3>(
        vec2<f32>(0.0, 2.0),
        vec2<f32>(2.0, 0.0),
        vec2<f32>(0.0, 0.0),
    );
    var out: VertexOut;
    out.pos = vec4<f32>(positions[idx], 0.0, 1.0);
    out.uv = uvs[idx];
    return out;
}

struct TransitionUniforms {
    transition_id: u32,
    progress: f32,
    direction: f32,
    intensity: f32,
    aspect: f32,
    time_sec: f32,
    _pad0: f32,
    _pad1: f32,
};

@group(0) @binding(0) var tex_a: texture_2d<f32>;
@group(0) @binding(1) var tex_b: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;
@group(0) @binding(3) var<uniform> u: TransitionUniforms;

const PI: f32 = 3.14159265359;
const TAU: f32 = 6.28318530718;

fn sample_a(uv: vec2<f32>) -> vec4<f32> {
    return textureSampleLevel(tex_a, samp, clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0);
}

fn sample_b(uv: vec2<f32>) -> vec4<f32> {
    return textureSampleLevel(tex_b, samp, clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0);
}

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

fn hash12(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.xyx) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

fn value_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (vec2<f32>(3.0) - 2.0 * f);
    let a = hash12(i);
    let b = hash12(i + vec2<f32>(1.0, 0.0));
    let c = hash12(i + vec2<f32>(0.0, 1.0));
    let d = hash12(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

fn fbm(p_in: vec2<f32>) -> f32 {
    var p = p_in;
    var v = 0.0;
    var amp = 0.5;
    for (var i = 0; i < 4; i = i + 1) {
        v += amp * value_noise(p);
        p = p * 2.03 + vec2<f32>(17.1, 31.7);
        amp *= 0.5;
    }
    return v;
}

fn dir_vec(dir: f32) -> vec2<f32> {
    let d = u32(round(dir)) % 4u;
    if d == 0u {
        return vec2<f32>(-1.0, 0.0); // Left
    } else if d == 1u {
        return vec2<f32>(1.0, 0.0);  // Right
    } else if d == 2u {
        return vec2<f32>(0.0, -1.0); // Up
    }
    return vec2<f32>(0.0, 1.0);      // Down
}

fn blur_sample_a(uv: vec2<f32>, step_v: vec2<f32>) -> vec4<f32> {
    var acc = vec4<f32>(0.0);
    for (var i = -3; i <= 3; i = i + 1) {
        acc += sample_a(uv + step_v * f32(i));
    }
    return acc / 7.0;
}

fn blur_sample_b(uv: vec2<f32>, step_v: vec2<f32>) -> vec4<f32> {
    var acc = vec4<f32>(0.0);
    for (var i = -3; i <= 3; i = i + 1) {
        acc += sample_b(uv + step_v * f32(i));
    }
    return acc / 7.0;
}

fn radial_blur_a(uv: vec2<f32>, strength: f32) -> vec4<f32> {
    let center = vec2<f32>(0.5, 0.5);
    let delta = (uv - center) * strength;
    var acc = vec4<f32>(0.0);
    for (var i = 0; i < 8; i = i + 1) {
        let f = f32(i) / 7.0;
        acc += sample_a(uv - delta * f);
    }
    return acc / 8.0;
}

fn radial_blur_b(uv: vec2<f32>, strength: f32) -> vec4<f32> {
    let center = vec2<f32>(0.5, 0.5);
    let delta = (uv - center) * strength;
    var acc = vec4<f32>(0.0);
    for (var i = 0; i < 8; i = i + 1) {
        let f = f32(i) / 7.0;
        acc += sample_b(uv - delta * f);
    }
    return acc / 8.0;
}

fn rotate2d(p: vec2<f32>, angle: f32) -> vec2<f32> {
    let c = cos(angle);
    let s = sin(angle);
    return vec2<f32>(p.x * c - p.y * s, p.x * s + p.y * c);
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let uv = in.uv;
    let p = clamp(u.progress, 0.0, 1.0);
    let inten = max(u.intensity, 0.05);
    let peak = sin(p * PI); // 0 at ends, 1 at midpoint

    // Fast exact endpoints for clean cuts at 0.0 and 1.0
    if p <= 0.0001 {
        return sample_a(uv);
    }
    if p >= 0.9999 {
        return sample_b(uv);
    }

    switch u.transition_id {
        // ==================== 1. BASIC & FADE (0..5) ====================
        // 0: Cross Dissolve
        case 0u: {
            return mix(sample_a(uv), sample_b(uv), p);
        }
        // 1: Dip to Black
        case 1u: {
            if p < 0.5 {
                let k = 1.0 - p * 2.0;
                let a = sample_a(uv);
                return vec4<f32>(a.rgb * k, a.a);
            } else {
                let k = (p - 0.5) * 2.0;
                let b = sample_b(uv);
                return vec4<f32>(b.rgb * k, b.a);
            }
        }
        // 2: Dip to White
        case 2u: {
            if p < 0.5 {
                let k = p * 2.0;
                let a = sample_a(uv);
                return vec4<f32>(mix(a.rgb, vec3<f32>(1.0), k), a.a);
            } else {
                let k = (p - 0.5) * 2.0;
                let b = sample_b(uv);
                return vec4<f32>(mix(vec3<f32>(1.0), b.rgb, k), b.a);
            }
        }
        // 3: Luma Fade
        case 3u: {
            let a = sample_a(uv);
            let b = sample_b(uv);
            let lum = luma(a.rgb);
            let feather = 0.15 * inten;
            let mask = smoothstep(p - feather, p + feather, lum);
            return mix(b, a, mask * (1.0 - p * 0.25));
        }
        // 4: Additive Glow Dissolve
        case 4u: {
            let a = sample_a(uv);
            let b = sample_b(uv);
            let base = mix(a, b, p);
            let glow = (a.rgb * a.rgb + b.rgb * b.rgb) * peak * 0.85 * inten;
            return vec4<f32>(clamp(base.rgb + glow, vec3<f32>(0.0), vec3<f32>(1.0)), max(a.a, b.a));
        }
        // 5: Film Burn
        case 5u: {
            let a = sample_a(uv);
            let b = sample_b(uv);
            let n = hash12(floor(uv * 16.0)) * 0.35 + sin(uv.x * 6.0 + uv.y * 4.0) * 0.2 + 0.5;
            let burn_mask = smoothstep(0.15, 0.95, peak * (0.7 + 0.6 * n) * inten);
            let amber = vec3<f32>(1.0, 0.42, 0.08) * burn_mask * 1.4;
            let hotspot = vec3<f32>(1.0, 0.92, 0.68) * pow(burn_mask, 3.0) * 1.2;
            let base = mix(a.rgb, b.rgb, smoothstep(0.3, 0.7, p));
            return vec4<f32>(clamp(base + amber + hotspot, vec3<f32>(0.0), vec3<f32>(1.0)), max(a.a, b.a));
        }

        // ==================== 2. CAMERA & WHIP MOTION (6..12) ====================
        // 6: Whip Pan (Left/Right/Up/Down)
        case 6u: {
            let d = dir_vec(u.direction);
            let shift = d * p;
            let blur_step = d * (peak * 0.032 * inten);
            let uv_a = uv + shift;
            let uv_b = uv + shift - d;
            let in_a = uv_a.x >= 0.0 && uv_a.x <= 1.0 && uv_a.y >= 0.0 && uv_a.y <= 1.0;
            if in_a {
                return blur_sample_a(uv_a, blur_step);
            }
            return blur_sample_b(uv_b, blur_step);
        }
        // 7: Fast Push In
        case 7u: {
            let c = vec2<f32>(0.5);
            if p < 0.5 {
                let k = p * 2.0;
                let scale = 1.0 + k * k * 1.6 * inten;
                let zuv = (uv - c) / scale + c;
                return radial_blur_a(zuv, k * 0.14 * inten);
            } else {
                let k = (p - 0.5) * 2.0;
                let scale = 0.55 + 0.45 * (1.0 - (1.0 - k) * (1.0 - k));
                let zuv = (uv - c) / scale + c;
                return radial_blur_b(zuv, (1.0 - k) * 0.12 * inten);
            }
        }
        // 8: Fast Pull Out
        case 8u: {
            let c = vec2<f32>(0.5);
            if p < 0.5 {
                let k = p * 2.0;
                let scale = 1.0 - k * 0.45 * inten;
                let zuv = (uv - c) / max(scale, 0.25) + c;
                return radial_blur_a(zuv, k * 0.10 * inten);
            } else {
                let k = (p - 0.5) * 2.0;
                let scale = 1.0 + (1.0 - k) * (1.0 - k) * 1.4 * inten;
                let zuv = (uv - c) / scale + c;
                return radial_blur_b(zuv, (1.0 - k) * 0.14 * inten);
            }
        }
        // 9: Camera Shake Cut
        case 9u: {
            let amp = peak * 0.055 * inten;
            let jitter = vec2<f32>(
                sin(p * 65.0 + 1.3) * amp,
                cos(p * 78.0 + 2.7) * amp
            );
            let rot = sin(p * 50.0) * 0.09 * peak * inten;
            let suv = rotate2d(uv - vec2<f32>(0.5), rot) + vec2<f32>(0.5) + jitter;
            let col = select(sample_b(suv), sample_a(suv), p < 0.5);
            let ca = vec2<f32>(amp * 0.35, 0.0);
            let r = select(sample_b(suv + ca).r, sample_a(suv + ca).r, p < 0.5);
            let b_ch = select(sample_b(suv - ca).b, sample_a(suv - ca).b, p < 0.5);
            return vec4<f32>(r, col.g, b_ch, col.a);
        }
        // 10: 3D Flip Horizontal / Vertical
        case 10u: {
            let vertical = u32(round(u.direction)) % 2u == 1u;
            let angle = p * PI;
            let c = abs(cos(angle));
            let axis = select(uv.x, uv.y, vertical);
            let centered = (axis - 0.5) / max(c, 0.02);
            if abs(centered) > 0.5 {
                return vec4<f32>(0.02, 0.02, 0.03, 1.0);
            }
            let persp = 1.0 + sin(angle) * centered * 0.35 * inten;
            var fuv = uv;
            if vertical {
                fuv.y = centered + 0.5;
                fuv.x = (uv.x - 0.5) * persp + 0.5;
            } else {
                fuv.x = centered + 0.5;
                fuv.y = (uv.y - 0.5) * persp + 0.5;
            }
            if fuv.x < 0.0 || fuv.x > 1.0 || fuv.y < 0.0 || fuv.y > 1.0 {
                return vec4<f32>(0.02, 0.02, 0.03, 1.0);
            }
            let shade = 0.55 + 0.45 * c;
            if p < 0.5 {
                let col = sample_a(fuv);
                return vec4<f32>(col.rgb * shade, col.a);
            } else {
                if vertical {
                    fuv.y = 1.0 - fuv.y;
                } else {
                    fuv.x = 1.0 - fuv.x;
                }
                let col = sample_b(fuv);
                return vec4<f32>(col.rgb * shade, col.a);
            }
        }
        // 11: Spin Zoom
        case 11u: {
            let c = vec2<f32>(0.5);
            let angle = peak * PI * inten;
            let scale = 1.0 + peak * 0.9 * inten;
            var p_uv = uv - c;
            p_uv.x *= u.aspect;
            p_uv = rotate2d(p_uv, angle) / scale;
            p_uv.x /= u.aspect;
            p_uv += c;
            let a = radial_blur_a(p_uv, peak * 0.1 * inten);
            let b = radial_blur_b(p_uv, peak * 0.1 * inten);
            return mix(a, b, smoothstep(0.35, 0.65, p));
        }
        // 12: Pendulum Swing
        case 12u: {
            let pivot = vec2<f32>(0.5, -0.35);
            let angle_a = p * 1.15 * inten;
            let angle_b = (p - 1.0) * 1.15 * inten;
            var pa = uv - pivot;
            pa.x *= u.aspect;
            pa = rotate2d(pa, angle_a);
            pa.x /= u.aspect;
            pa += pivot;

            var pb = uv - pivot;
            pb.x *= u.aspect;
            pb = rotate2d(pb, angle_b);
            pb.x /= u.aspect;
            pb += pivot;

            let in_a = pa.x >= 0.0 && pa.x <= 1.0 && pa.y >= 0.0 && pa.y <= 1.0;
            if p < 0.5 && in_a {
                return sample_a(pa);
            }
            return sample_b(pb);
        }

        // ==================== 3. ZOOM & WARP (13..18) ====================
        // 13: Hyper Zoom In
        case 13u: {
            let c = vec2<f32>(0.5);
            let zoom_a = 1.0 + pow(p, 2.2) * 4.0 * inten;
            let zoom_b = 0.25 + 0.75 * p;
            let a = radial_blur_a((uv - c) / zoom_a + c, p * 0.2 * inten);
            let b = radial_blur_b((uv - c) / zoom_b + c, (1.0 - p) * 0.18 * inten);
            return mix(a, b, smoothstep(0.35, 0.72, p));
        }
        // 14: Hyper Zoom Out
        case 14u: {
            let c = vec2<f32>(0.5);
            let zoom_a = max(1.0 - p * 0.75, 0.25);
            let zoom_b = 1.0 + pow(1.0 - p, 2.2) * 4.0 * inten;
            let a = radial_blur_a((uv - c) / zoom_a + c, p * 0.18 * inten);
            let b = radial_blur_b((uv - c) / zoom_b + c, (1.0 - p) * 0.2 * inten);
            return mix(a, b, smoothstep(0.28, 0.65, p));
        }
        // 15: Optical Barrel Warp
        case 15u: {
            let d = uv - vec2<f32>(0.5);
            let r2 = dot(d, d);
            let k = peak * 1.4 * inten;
            let wuv = vec2<f32>(0.5) + d * (1.0 + k * r2);
            let ca = d * (peak * 0.06 * inten);
            let a = vec4<f32>(sample_a(wuv + ca).r, sample_a(wuv).g, sample_a(wuv - ca).b, 1.0);
            let b = vec4<f32>(sample_b(wuv + ca).r, sample_b(wuv).g, sample_b(wuv - ca).b, 1.0);
            return mix(a, b, smoothstep(0.25, 0.75, p));
        }
        // 16: Pinch Bulge
        case 16u: {
            let d = uv - vec2<f32>(0.5);
            let r = length(d);
            let factor = pow(max(r * 2.0, 0.001), 1.0 + peak * 1.2 * inten) * 0.5 / max(r, 0.001);
            let wuv = vec2<f32>(0.5) + d * factor;
            return mix(sample_a(wuv), sample_b(wuv), smoothstep(0.2, 0.8, p));
        }
        // 17: Swirl Vortex
        case 17u: {
            let c = vec2<f32>(0.5);
            let d = uv - c;
            let dist = length(d);
            let swirl = (1.0 - smoothstep(0.0, 0.75, dist)) * peak * 5.0 * inten;
            let suv = rotate2d(d, swirl) + c;
            return mix(sample_a(suv), sample_b(suv), smoothstep(0.25, 0.75, p));
        }
        // 18: Ripple Wave
        case 18u: {
            let c = vec2<f32>(0.5);
            let d = uv - c;
            let dist = length(d);
            let wave = sin(dist * 32.0 - p * 16.0) * 0.04 * peak * inten;
            let dir = normalize(d + vec2<f32>(1e-5, 0.0));
            let wuv = uv + dir * wave;
            return mix(sample_a(wuv), sample_b(wuv), smoothstep(0.2, 0.8, p));
        }

        // ==================== 4. SLIDE & SPLIT (19..25) ====================
        // 19: Slide (B slides over A)
        case 19u: {
            let d = dir_vec(u.direction);
            let b_uv = uv + d * (1.0 - p);
            let in_b = b_uv.x >= 0.0 && b_uv.x <= 1.0 && b_uv.y >= 0.0 && b_uv.y <= 1.0;
            if in_b {
                return sample_b(b_uv);
            }
            return sample_a(uv);
        }
        // 20: Push Cut (B pushes A out)
        case 20u: {
            let d = dir_vec(u.direction);
            let a_uv = uv + d * p;
            let b_uv = uv + d * (p - 1.0);
            let in_a = a_uv.x >= 0.0 && a_uv.x <= 1.0 && a_uv.y >= 0.0 && a_uv.y <= 1.0;
            if in_a {
                return sample_a(a_uv);
            }
            return sample_b(b_uv);
        }
        // 21: Split Horizontal (Open / Close)
        case 21u: {
            let close_mode = u32(round(u.direction)) % 2u == 1u;
            let half_p = p * 0.5;
            if !close_mode {
                if abs(uv.y - 0.5) < half_p {
                    return sample_b(uv);
                }
                let shift = select(-half_p, half_p, uv.y < 0.5);
                return sample_a(vec2<f32>(uv.x, uv.y + shift));
            } else {
                if abs(uv.y - 0.5) > (0.5 - half_p) {
                    return sample_b(uv);
                }
                return sample_a(uv);
            }
        }
        // 22: Split Vertical (Open / Close)
        case 22u: {
            let close_mode = u32(round(u.direction)) % 2u == 1u;
            let half_p = p * 0.5;
            if !close_mode {
                if abs(uv.x - 0.5) < half_p {
                    return sample_b(uv);
                }
                let shift = select(-half_p, half_p, uv.x < 0.5);
                return sample_a(vec2<f32>(uv.x + shift, uv.y));
            } else {
                if abs(uv.x - 0.5) > (0.5 - half_p) {
                    return sample_b(uv);
                }
                return sample_a(uv);
            }
        }
        // 23: Diagonal Slice
        case 23u: {
            let diag = (uv.x + uv.y) * 0.5;
            let m = smoothstep(p - 0.025, p + 0.025, diag);
            return mix(sample_b(uv), sample_a(uv), m);
        }
        // 24: Blinds Venetians
        case 24u: {
            let slats = 10.0 * clamp(inten, 0.4, 2.0);
            let local = fract(uv.y * slats);
            let m = smoothstep(p - 0.04, p + 0.04, local);
            return mix(sample_b(uv), sample_a(uv), m);
        }
        // 25: Barn Doors
        case 25u: {
            let close_mode = u32(round(u.direction)) % 2u == 1u;
            let dist = abs(uv.x - 0.5);
            let edge = select(p * 0.5, 0.5 - p * 0.5, close_mode);
            let reveal_b = select((dist < edge), (dist > edge), close_mode);
            if reveal_b {
                return sample_b(uv);
            }
            return sample_a(uv);
        }

        // ==================== 5. GLITCH & DIGITAL (26..31) ====================
        // 26: RGB Split Glitch
        case 26u: {
            let band = floor(uv.y * 28.0);
            let jitter = (hash12(vec2<f32>(band, floor(p * 24.0))) - 0.5) * 0.12 * peak * inten;
            let split = 0.035 * peak * inten;
            let guv = vec2<f32>(uv.x + jitter, uv.y);
            let a = vec4<f32>(
                sample_a(guv + vec2<f32>(split, 0.0)).r,
                sample_a(guv).g,
                sample_a(guv - vec2<f32>(split, 0.0)).b,
                1.0
            );
            let b = vec4<f32>(
                sample_b(guv + vec2<f32>(split, 0.0)).r,
                sample_b(guv).g,
                sample_b(guv - vec2<f32>(split, 0.0)).b,
                1.0
            );
            return mix(a, b, step(0.5, p + (hash12(vec2<f32>(band, 7.0)) - 0.5) * 0.35 * peak));
        }
        // 27: VHS Tracking Tear
        case 27u: {
            let tear_y = fract(p * 2.5);
            let tear_band = exp(-abs(uv.y - tear_y) * 18.0) * peak * inten;
            let offset_x = sin(uv.y * 90.0 + p * 40.0) * 0.08 * tear_band;
            let tuv = vec2<f32>(fract(uv.x + offset_x), uv.y);
            let noise = (hash12(uv * 120.0 + vec2<f32>(p * 30.0)) - 0.5) * 0.45 * tear_band;
            let col = mix(sample_a(tuv), sample_b(tuv), smoothstep(0.35, 0.65, p));
            return vec4<f32>(clamp(col.rgb + vec3<f32>(noise), vec3<f32>(0.0), vec3<f32>(1.0)), col.a);
        }
        // 28: Block Pixelate Dissolve
        case 28u: {
            let grid = max(4.0, mix(120.0, 10.0, peak * clamp(inten, 0.2, 1.5)));
            let puv = (floor(uv * grid) + vec2<f32>(0.5)) / grid;
            let cell_rnd = hash12(floor(uv * grid));
            let m = smoothstep(cell_rnd - 0.1, cell_rnd + 0.1, p);
            return mix(sample_a(puv), sample_b(puv), m);
        }
        // 29: Datamosh Displacement
        case 29u: {
            let blk = floor(uv * 20.0) / 20.0;
            let a_blk = sample_a(blk).rgb;
            let mv = (a_blk.rg - vec2<f32>(0.5)) * 0.28 * peak * inten;
            let a = sample_a(uv + mv * p);
            let b = sample_b(uv - mv * (1.0 - p));
            return mix(a, b, smoothstep(0.3, 0.75, p));
        }
        // 30: CRT Scanline Wipe
        case 30u: {
            let scan = 0.75 + 0.25 * sin(uv.y * 240.0);
            let beam = exp(-abs(uv.y - p) * 28.0) * inten;
            let col = select(sample_a(uv), sample_b(uv), uv.y < p);
            let glow = vec3<f32>(0.2, 0.9, 1.0) * beam;
            return vec4<f32>(clamp(col.rgb * mix(1.0, scan, peak) + glow, vec3<f32>(0.0), vec3<f32>(1.0)), col.a);
        }
        // 31: Signal Static Cut
        case 31u: {
            let static_noise = hash12(floor(uv * 240.0) + vec2<f32>(floor(p * 60.0) * 13.7));
            let snow = vec3<f32>(static_noise);
            let base = select(sample_b(uv), sample_a(uv), p < 0.5);
            let mix_k = pow(peak, 1.5) * clamp(inten, 0.2, 1.0);
            return vec4<f32>(mix(base.rgb, snow, mix_k), base.a);
        }

        // ==================== 6. BLUR & LIGHT (32..36) ====================
        // 32: Directional Motion Blur Wipe
        case 32u: {
            let d = dir_vec(u.direction);
            let step_v = d * (0.025 * peak * inten);
            let coord = dot(uv - vec2<f32>(0.5), d) + 0.5;
            let m = smoothstep(p - 0.12, p + 0.12, coord);
            return mix(blur_sample_b(uv, step_v), blur_sample_a(uv, step_v), m);
        }
        // 33: Radial Zoom Blur
        case 33u: {
            let str = 0.22 * peak * inten;
            return mix(radial_blur_a(uv, str), radial_blur_b(uv, str), p);
        }
        // 34: Gaussian Defocus Dissolve
        case 34u: {
            let rad = 0.018 * peak * inten;
            var acc_a = vec4<f32>(0.0);
            var acc_b = vec4<f32>(0.0);
            for (var x = -1; x <= 1; x = x + 1) {
                for (var y = -1; y <= 1; y = y + 1) {
                    let off = vec2<f32>(f32(x), f32(y)) * rad;
                    acc_a += sample_a(uv + off);
                    acc_b += sample_b(uv + off);
                }
            }
            return mix(acc_a / 9.0, acc_b / 9.0, p);
        }
        // 35: Anamorphic Flare Wipe
        case 35u: {
            let x_dist = abs(uv.x - p);
            let streak = exp(-x_dist * 16.0) * exp(-abs(uv.y - 0.5) * 4.5) * inten;
            let flare_col = vec3<f32>(0.25, 0.85, 1.0) * streak * 1.35 + vec3<f32>(1.0) * pow(streak, 2.0);
            let base = mix(sample_b(uv), sample_a(uv), smoothstep(p - 0.06, p + 0.06, uv.x));
            return vec4<f32>(clamp(base.rgb + flare_col, vec3<f32>(0.0), vec3<f32>(1.0)), base.a);
        }
        // 36: Flash Exposure Burst
        case 36u: {
            let flash = pow(peak, 2.0) * 1.8 * inten;
            let base = mix(sample_a(uv), sample_b(uv), smoothstep(0.35, 0.65, p));
            return vec4<f32>(clamp(base.rgb + vec3<f32>(flash), vec3<f32>(0.0), vec3<f32>(1.0)), base.a);
        }

        // ==================== 7. GEOMETRIC & IRIS (37..41) ====================
        // 37: Circle Iris
        case 37u: {
            var d = uv - vec2<f32>(0.5);
            d.x *= u.aspect;
            let max_r = length(vec2<f32>(0.5 * u.aspect, 0.5));
            let r = length(d) / max_r;
            let m = smoothstep(p - 0.02, p + 0.02, r);
            return mix(sample_b(uv), sample_a(uv), m);
        }
        // 38: Diamond Wipe
        case 38u: {
            let d = abs(uv.x - 0.5) + abs(uv.y - 0.5);
            let m = smoothstep(p - 0.025, p + 0.025, d);
            return mix(sample_b(uv), sample_a(uv), m);
        }
        // 39: Heart Wipe
        case 39u: {
            var q = (uv - vec2<f32>(0.5, 0.45)) * vec2<f32>(2.4 * u.aspect, -2.4);
            q /= max(p * 2.2, 0.001);
            let x2 = q.x * q.x;
            let y_adj = q.y - sqrt(abs(q.x)) * 0.65;
            let heart = x2 + y_adj * y_adj;
            let m = smoothstep(0.95, 1.05, heart);
            return mix(sample_b(uv), sample_a(uv), m);
        }
        // 40: Clock Radial Sweep
        case 40u: {
            let d = uv - vec2<f32>(0.5);
            let ang = fract((atan2(d.x, -d.y) + TAU) / TAU);
            let m = smoothstep(p - 0.015, p + 0.015, ang);
            return mix(sample_b(uv), sample_a(uv), m);
        }
        // 41: Starburst Wipe
        case 41u: {
            var d = uv - vec2<f32>(0.5);
            d.x *= u.aspect;
            let ang = atan2(d.y, d.x);
            let spikes = 0.72 + 0.28 * cos(ang * 5.0);
            let r = length(d) / (spikes * length(vec2<f32>(0.5 * u.aspect, 0.5)));
            let m = smoothstep(p * 1.35 - 0.03, p * 1.35 + 0.03, r);
            return mix(sample_b(uv), sample_a(uv), m);
        }

        // ==================== EXPANDED TRANSITIONS (42..55) ====================
        // 42: Exposure Bloom Fade
        case 42u: {
            let a = sample_a(uv);
            let b = sample_b(uv);
            let boost = exp2(peak * 2.4 * inten);
            let base = mix(a.rgb, b.rgb, smoothstep(0.25, 0.75, p));
            return vec4<f32>(clamp(base * boost, vec3<f32>(0.0), vec3<f32>(1.0)), max(a.a, b.a));
        }
        // 43: Vintage Sepia Fade
        case 43u: {
            let a = sample_a(uv);
            let b = sample_b(uv);
            let base = mix(a.rgb, b.rgb, p);
            let lum = luma(base);
            let sepia = vec3<f32>(lum * 1.15, lum * 0.92, lum * 0.65);
            let vig = 1.0 - smoothstep(0.35, 1.1, length(uv - vec2<f32>(0.5)) * 1.4) * peak * 0.55;
            return vec4<f32>(clamp(mix(base, sepia, peak * clamp(inten, 0.2, 1.0)) * vig, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
        }
        // 44: Dutch Roll Cut
        case 44u: {
            let roll = peak * 0.55 * inten * select(-1.0, 1.0, p < 0.5);
            let scale = 1.0 + peak * 0.35 * inten;
            var q = uv - vec2<f32>(0.5);
            q.x *= u.aspect;
            q = rotate2d(q, roll) / scale;
            q.x /= u.aspect;
            q += vec2<f32>(0.5);
            let step_v = vec2<f32>(cos(roll), sin(roll)) * (0.015 * peak * inten);
            if p < 0.5 {
                return blur_sample_a(q, step_v);
            }
            return blur_sample_b(q, step_v);
        }
        // 45: 3D Cube Rotate (Horizontal / Vertical)
        case 45u: {
            let vertical = u32(round(u.direction)) % 2u == 1u;
            let coord = select(uv.x, uv.y, vertical);
            let other = select(uv.y, uv.x, vertical);
            let split = 1.0 - p;
            if coord < split {
                let u_face = coord / max(split, 0.001);
                let persp = 1.0 + (1.0 - u_face) * p * 0.28 * inten;
                let v_face = (other - 0.5) * persp + 0.5;
                if v_face < 0.0 || v_face > 1.0 {
                    return vec4<f32>(0.03, 0.03, 0.04, 1.0);
                }
                let fuv = select(vec2<f32>(u_face, v_face), vec2<f32>(v_face, u_face), vertical);
                let shade = 0.55 + 0.45 * split;
                let col = sample_a(fuv);
                return vec4<f32>(col.rgb * shade, col.a);
            } else {
                let u_face = (coord - split) / max(p, 0.001);
                let persp = 1.0 + u_face * (1.0 - p) * 0.28 * inten;
                let v_face = (other - 0.5) * persp + 0.5;
                if v_face < 0.0 || v_face > 1.0 {
                    return vec4<f32>(0.03, 0.03, 0.04, 1.0);
                }
                let fuv = select(vec2<f32>(u_face, v_face), vec2<f32>(v_face, u_face), vertical);
                let shade = 0.55 + 0.45 * p;
                let col = sample_b(fuv);
                return vec4<f32>(col.rgb * shade, col.a);
            }
        }
        // 46: Kaleidoscope Warp
        case 46u: {
            let c = vec2<f32>(0.5);
            var d = uv - c;
            let r = length(d);
            let seg = TAU / 6.0;
            var ang = atan2(d.y, d.x) + peak * 2.2 * inten;
            ang = abs(((ang % seg) + seg) % seg - seg * 0.5);
            let k_uv = c + vec2<f32>(cos(ang), sin(ang)) * r;
            let blended_uv = mix(uv, k_uv, peak * clamp(inten, 0.2, 1.0));
            return mix(sample_a(blended_uv), sample_b(blended_uv), smoothstep(0.25, 0.75, p));
        }
        // 47: Fisheye Bounce
        case 47u: {
            let d = uv - vec2<f32>(0.5);
            let r = length(d);
            let bounce = sin(p * PI * 2.0) * 0.25 + peak;
            let power = 1.0 + bounce * 1.15 * inten;
            let f_uv = vec2<f32>(0.5) + normalize(d + vec2<f32>(1e-5, 0.0)) * pow(r * 2.0, power) * 0.5;
            return mix(sample_a(f_uv), sample_b(f_uv), smoothstep(0.3, 0.7, p));
        }
        // 48: Page Curl
        case 48u: {
            let diag = (1.0 - uv.x) * 0.7 + (1.0 - uv.y) * 0.3;
            let curl_edge = p * 1.15;
            if diag < curl_edge - 0.14 {
                return sample_b(uv);
            } else if diag < curl_edge {
                let t = (curl_edge - diag) / 0.14;
                let fold_uv = clamp(uv + vec2<f32>(t * 0.12, t * 0.08), vec2<f32>(0.0), vec2<f32>(1.0));
                let back = sample_a(fold_uv).rgb * (0.45 + 0.45 * sin(t * PI));
                return vec4<f32>(back, 1.0);
            }
            let shadow = 1.0 - exp(-(diag - curl_edge) * 18.0) * 0.45 * peak;
            let a = sample_a(uv);
            return vec4<f32>(a.rgb * shadow, a.a);
        }
        // 49: Mosaic Tiles Flip
        case 49u: {
            let grid = vec2<f32>(6.0, 4.0);
            let cell = floor(uv * grid);
            let local = fract(uv * grid);
            let delay = (cell.x / grid.x + cell.y / grid.y) * 0.42;
            let tp = clamp((p - delay * 0.65) / 0.58, 0.0, 1.0);
            let cos_a = abs(cos(tp * PI));
            let fx = (local.x - 0.5) / max(cos_a, 0.04) + 0.5;
            if fx < 0.0 || fx > 1.0 {
                return vec4<f32>(0.05, 0.05, 0.07, 1.0);
            }
            let fuv = (cell + vec2<f32>(fx, local.y)) / grid;
            let shade = 0.6 + 0.4 * cos_a;
            let col = select(sample_b(fuv), sample_a(fuv), tp < 0.5);
            return vec4<f32>(col.rgb * shade, col.a);
        }
        // 50: Hologram Interference
        case 50u: {
            let scan = sin(uv.y * 180.0 + p * 35.0) * 0.5 + 0.5;
            let jitter = (hash12(vec2<f32>(floor(uv.y * 42.0), floor(p * 30.0))) - 0.5) * 0.05 * peak * inten;
            let huv = vec2<f32>(uv.x + jitter, uv.y);
            let base = mix(sample_a(huv), sample_b(huv), smoothstep(0.3, 0.7, p));
            let holo = vec3<f32>(0.0, 0.85, 0.95) * (0.35 + 0.65 * scan) * peak * 0.65 * inten;
            return vec4<f32>(clamp(base.rgb + holo, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
        }
        // 51: Matrix Digital Rain
        case 51u: {
            let cols = 32.0;
            let col_id = floor(uv.x * cols);
            let col_delay = hash12(vec2<f32>(col_id, 3.14)) * 0.45;
            let drop_y = clamp((p - col_delay * 0.6) / 0.65, 0.0, 1.25);
            let head = exp(-abs(uv.y - drop_y) * 26.0) * inten;
            let trail = select(0.0, exp(-(drop_y - uv.y) * 5.0) * 0.55 * inten, uv.y < drop_y);
            let glyph_flicker = hash12(vec2<f32>(col_id, floor(uv.y * 28.0 + p * 18.0)));
            let base = select(sample_a(uv), sample_b(uv), uv.y < drop_y);
            let rain_col = vec3<f32>(0.0, 0.92, 0.68) * (head * 1.4 + trail * glyph_flicker);
            return vec4<f32>(clamp(base.rgb + rain_col * peak, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
        }
        // 52: Prism Refraction
        case 52u: {
            let shift = 0.055 * peak * inten;
            let edge = smoothstep(p - 0.14, p + 0.14, uv.x);
            let ar = sample_a(uv + vec2<f32>(shift, 0.0)).r;
            let ag = sample_a(uv).g;
            let ab = sample_a(uv - vec2<f32>(shift, 0.0)).b;
            let br = sample_b(uv + vec2<f32>(shift, 0.0)).r;
            let bg = sample_b(uv).g;
            let bb = sample_b(uv - vec2<f32>(shift, 0.0)).b;
            let col = mix(vec3<f32>(br, bg, bb), vec3<f32>(ar, ag, ab), edge);
            let spec = exp(-abs(uv.x - p) * 18.0) * vec3<f32>(0.9, 0.5, 1.0) * 0.55 * inten;
            return vec4<f32>(clamp(col + spec, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
        }
        // 53: Bokeh Light Leak
        case 53u: {
            let base = mix(sample_a(uv), sample_b(uv), smoothstep(0.25, 0.75, p));
            var bokeh = vec3<f32>(0.0);
            for (var i = 0; i < 6; i = i + 1) {
                let fi = f32(i);
                let center = vec2<f32>(
                    fract(0.17 * fi + p * 0.35 + 0.12),
                    fract(0.29 * fi + 0.25 * sin(fi + p * 3.0) + 0.2)
                );
                let d = length((uv - center) * vec2<f32>(u.aspect, 1.0));
                let disc = 1.0 - smoothstep(0.06, 0.16, d);
                let tint = mix(vec3<f32>(1.0, 0.65, 0.25), vec3<f32>(0.0, 0.85, 0.95), fract(fi * 0.37));
                bokeh += tint * disc * 0.42;
            }
            return vec4<f32>(clamp(base.rgb + bokeh * peak * inten, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
        }
        // 54: Hexagon Grid Wipe
        case 54u: {
            let scale = 8.0;
            var q = uv * vec2<f32>(u.aspect * scale, scale);
            let row = floor(q.y);
            q.x += (row % 2.0) * 0.5;
            let cell = floor(q);
            let f = fract(q) - vec2<f32>(0.5);
            let hex_d = max(abs(f.x) * 0.866025 + abs(f.y) * 0.5, abs(f.y));
            let cell_delay = hash12(cell) * 0.4;
            let lp = clamp((p - cell_delay * 0.55) / 0.62, 0.0, 1.0);
            let m = smoothstep(lp * 0.65 - 0.03, lp * 0.65 + 0.03, hex_d);
            return mix(sample_b(uv), sample_a(uv), m);
        }
        // 55: Crosshair Shutter
        case 55u: {
            var d = uv - vec2<f32>(0.5);
            d.x *= u.aspect;
            let ang = atan2(d.y, d.x) + p * 1.4;
            let blades = cos(ang * 6.0) * 0.12 + 0.88;
            let r = length(d) / (blades * length(vec2<f32>(0.5 * u.aspect, 0.5)));
            let close_open = abs(p * 2.0 - 1.0);
            if r > close_open * 1.1 {
                return vec4<f32>(0.04, 0.04, 0.05, 1.0);
            }
            return select(sample_b(uv), sample_a(uv), p < 0.5);
        }

        // ==================== 8. LIQUID & ORGANIC (56..59) ====================
        // 56: Liquid Melt
        case 56u: {
            let drip = sin(uv.x * 18.0) * 0.09 + sin(uv.x * 37.0 + 1.4) * 0.05 + fbm(vec2<f32>(uv.x * 8.0, 1.0)) * 0.18;
            let front = p * 1.35 - 0.15 + drip * inten;
            if uv.y < front {
                return sample_b(uv);
            }
            let stretch = clamp((uv.y - front) * 0.35 * peak * inten, 0.0, 0.25);
            return sample_a(vec2<f32>(uv.x, uv.y - stretch));
        }
        // 57: Ink Bleed Spread
        case 57u: {
            let n = fbm(uv * 6.5 * clamp(inten, 0.4, 2.0));
            let center_d = length((uv - vec2<f32>(0.5)) * vec2<f32>(u.aspect, 1.0));
            let field = center_d * 0.65 + n * 0.65;
            let thresh = p * 1.35;
            let edge = smoothstep(thresh - 0.06, thresh + 0.06, field);
            let ink_rim = exp(-abs(field - thresh) * 28.0) * 0.35;
            let col = mix(sample_b(uv), sample_a(uv), edge);
            return vec4<f32>(col.rgb * (1.0 - ink_rim), col.a);
        }
        // 58: Smoke Turbulence
        case 58u: {
            let flow = vec2<f32>(fbm(uv * 5.0 + vec2<f32>(p * 2.0, 0.0)), fbm(uv * 5.0 + vec2<f32>(0.0, p * 2.0)));
            let disp = (flow - vec2<f32>(0.5)) * 0.18 * peak * inten;
            let mask_n = fbm(uv * 4.0 + disp * 4.0);
            let m = smoothstep(p * 1.25 - 0.25, p * 1.25 + 0.05, mask_n);
            let smoke = vec3<f32>(0.78, 0.82, 0.86) * peak * 0.22 * (1.0 - abs(m - 0.5) * 2.0);
            let base = mix(sample_b(uv - disp), sample_a(uv + disp), m);
            return vec4<f32>(clamp(base.rgb + smoke, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
        }
        // 59: Water Drop Splash
        case 59u: {
            var d = uv - vec2<f32>(0.5);
            d.x *= u.aspect;
            let dist = length(d);
            let radius = p * 1.25;
            let ring = exp(-abs(dist - radius) * 20.0) * sin((dist - radius) * 48.0) * 0.06 * inten;
            let refract_uv = uv + normalize(d + vec2<f32>(1e-5, 0.0)) * ring;
            let m = smoothstep(radius - 0.04, radius + 0.04, dist);
            let spec = exp(-abs(dist - radius) * 28.0) * 0.28 * peak;
            let col = mix(sample_b(refract_uv), sample_a(refract_uv), m);
            return vec4<f32>(clamp(col.rgb + vec3<f32>(spec), vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
        }

        default: {
            return mix(sample_a(uv), sample_b(uv), p);
        }
    }
}
