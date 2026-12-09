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

struct VfxUniforms {
    vfx_id: u32,
    intensity: f32,
    param_a: f32,
    param_b: f32,
    key_r: f32,
    key_g: f32,
    key_b: f32,
    similarity: f32,
    smoothness: f32,
    spill: f32,
    time_sec: f32,
    aspect: f32,
};

@group(0) @binding(0) var src_tex: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;
@group(0) @binding(2) var<uniform> u: VfxUniforms;

fn sample_src(uv: vec2<f32>) -> vec4<f32> {
    return textureSampleLevel(src_tex, samp, clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0);
}

fn hash12(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.xyx) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

fn rgb_to_cbcr(c: vec3<f32>) -> vec2<f32> {
    let cb = -0.168736 * c.r - 0.331264 * c.g + 0.5 * c.b;
    let cr = 0.5 * c.r - 0.418688 * c.g - 0.081312 * c.b;
    return vec2<f32>(cb, cr);
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let uv = in.uv;
    let inten = u.intensity;

    switch u.vfx_id {
        // 0: Chromatic Aberration
        case 0u: {
            let dir = (uv - vec2<f32>(0.5)) * (0.04 * inten);
            let r = sample_src(uv + dir).r;
            let g = sample_src(uv).g;
            let b = sample_src(uv - dir).b;
            let a = sample_src(uv).a;
            return vec4<f32>(r, g, b, a);
        }
        // 1: Neon Glow / Halation
        case 1u: {
            let base = sample_src(uv);
            let threshold = clamp(u.param_a, 0.1, 0.95);
            let rad = 0.012 * (0.5 + inten);
            var bloom = vec3<f32>(0.0);
            for (var x = -2; x <= 2; x = x + 1) {
                for (var y = -2; y <= 2; y = y + 1) {
                    let s = sample_src(uv + vec2<f32>(f32(x), f32(y)) * rad).rgb;
                    let lum = dot(s, vec3<f32>(0.2126, 0.7152, 0.0722));
                    bloom += s * smoothstep(threshold, 1.0, lum);
                }
            }
            bloom /= 25.0;
            // Warm halation tint + additive bloom
            let halation = bloom * vec3<f32>(1.15, 0.95, 1.05) * (inten * 1.8);
            return vec4<f32>(clamp(base.rgb + halation, vec3<f32>(0.0), vec3<f32>(1.0)), base.a);
        }
        // 2: Directional Motion Blur
        case 2u: {
            let angle = u.param_a * 6.2831853;
            let step_v = vec2<f32>(cos(angle), sin(angle)) * (0.012 * inten);
            var acc = vec4<f32>(0.0);
            for (var i = -4; i <= 4; i = i + 1) {
                acc += sample_src(uv + step_v * f32(i));
            }
            return acc / 9.0;
        }
        // 3: Radial Motion Blur
        case 3u: {
            let delta = (uv - vec2<f32>(0.5)) * (0.14 * inten);
            var acc = vec4<f32>(0.0);
            for (var i = 0; i < 8; i = i + 1) {
                acc += sample_src(uv - delta * (f32(i) / 7.0));
            }
            return acc / 8.0;
        }
        // 4: Camera Shake
        case 4u: {
            let freq = 8.0 + u.param_a * 24.0;
            let amp = 0.03 * inten;
            let offset = vec2<f32>(
                sin(u.time_sec * freq) * amp,
                cos(u.time_sec * freq * 1.27) * amp
            );
            return sample_src(uv + offset);
        }
        // 5: VHS / Glitch
        case 5u: {
            let band = floor(uv.y * 36.0);
            let jitter = (hash12(vec2<f32>(band, floor(u.time_sec * 18.0))) - 0.5) * 0.06 * inten;
            let guv = vec2<f32>(uv.x + jitter, uv.y);
            let split = 0.014 * inten;
            let r = sample_src(guv + vec2<f32>(split, 0.0)).r;
            let g = sample_src(guv).g;
            let b = sample_src(guv - vec2<f32>(split, 0.0)).b;
            let scan = 1.0 - 0.16 * inten * (0.5 + 0.5 * sin(uv.y * 280.0));
            return vec4<f32>(vec3<f32>(r, g, b) * scan, 1.0);
        }
        // 6: Lens Distortion
        case 6u: {
            let d = uv - vec2<f32>(0.5);
            let r2 = dot(d, d);
            let k = (u.param_a - 0.5) * 2.4 * inten;
            let luv = vec2<f32>(0.5) + d * (1.0 + k * r2);
            if luv.x < 0.0 || luv.x > 1.0 || luv.y < 0.0 || luv.y > 1.0 {
                return vec4<f32>(0.0, 0.0, 0.0, 1.0);
            }
            return sample_src(luv);
        }
        // 7: Pixelate
        case 7u: {
            let blocks = max(4.0, mix(200.0, 12.0, clamp(inten, 0.0, 1.0)));
            let puv = (floor(uv * blocks) + vec2<f32>(0.5)) / blocks;
            return sample_src(puv);
        }
        // 8: Chroma Key (Green/Blue Screen + Spill Suppression)
        case 8u: {
            let col = sample_src(uv);
            let key_rgb = vec3<f32>(u.key_r, u.key_g, u.key_b);
            let dist = distance(rgb_to_cbcr(col.rgb), rgb_to_cbcr(key_rgb));
            let sim = max(u.similarity, 0.01);
            let sm = max(u.smoothness, 0.005);
            let matte = smoothstep(sim, sim + sm, dist);

            // Spill suppression reduces dominant key channel toward average of other two
            var rgb = col.rgb;
            if u.spill > 0.001 {
                if key_rgb.g >= key_rgb.b && key_rgb.g >= key_rgb.r {
                    let avg_rb = 0.5 * (rgb.r + rgb.b);
                    let excess = max(rgb.g - avg_rb, 0.0);
                    rgb.g -= excess * u.spill;
                } else if key_rgb.b >= key_rgb.r {
                    let avg_rg = 0.5 * (rgb.r + rgb.g);
                    let excess = max(rgb.b - avg_rg, 0.0);
                    rgb.b -= excess * u.spill;
                }
            }
            return vec4<f32>(clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0)), col.a * matte);
        }
        // 9: Halftone Comic
        case 9u: {
            let col = sample_src(uv);
            let density = mix(90.0, 26.0, clamp(u.param_a, 0.0, 1.0));
            let cell = fract(uv * vec2<f32>(density * u.aspect, density)) - vec2<f32>(0.5);
            let lum = dot(col.rgb, vec3<f32>(0.299, 0.587, 0.114));
            let radius = sqrt(clamp(1.0 - lum, 0.0, 1.0)) * 0.48;
            let dot_mask = smoothstep(radius + 0.06, radius - 0.06, length(cell));
            let comic_rgb = mix(col.rgb * 1.15, vec3<f32>(0.06, 0.07, 0.09), dot_mask * 0.75);
            return vec4<f32>(mix(col.rgb, clamp(comic_rgb, vec3<f32>(0.0), vec3<f32>(1.0)), inten), col.a);
        }
        // 10: Thermal Vision
        case 10u: {
            let col = sample_src(uv);
            let t = clamp(dot(col.rgb, vec3<f32>(0.2126, 0.7152, 0.0722)), 0.0, 1.0);
            let c0 = vec3<f32>(0.05, 0.02, 0.25);
            let c1 = vec3<f32>(0.55, 0.05, 0.65);
            let c2 = vec3<f32>(0.95, 0.35, 0.05);
            let c3 = vec3<f32>(1.0, 0.96, 0.55);
            var therm = c0;
            if t < 0.33 {
                therm = mix(c0, c1, t / 0.33);
            } else if t < 0.66 {
                therm = mix(c1, c2, (t - 0.33) / 0.33);
            } else {
                therm = mix(c2, c3, (t - 0.66) / 0.34);
            }
            return vec4<f32>(mix(col.rgb, therm, inten), col.a);
        }
        // 11: Mirror Kaleidoscope
        case 11u: {
            let c = vec2<f32>(0.5);
            let d = uv - c;
            let segs = max(2.0, floor(4.0 + u.param_a * 8.0));
            let seg = 6.2831853 / segs;
            let r = length(d);
            var ang = atan2(d.y, d.x) + u.time_sec * 0.35;
            ang = abs(((ang % seg) + seg) % seg - seg * 0.5);
            let kuv = c + vec2<f32>(cos(ang), sin(ang)) * r;
            return sample_src(mix(uv, kuv, inten));
        }
        default: {
            return sample_src(uv);
        }
    }
}
