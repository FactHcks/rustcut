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

struct CompositeUniforms {
    /// Inverse 2D/2.5D transform matrix mapping output NDC [-1, 1] -> source NDC [-1, 1].
    inv_transform: mat4x4<f32>,
    blend_mode: u32,
    opacity: f32,
    flip_x: u32,
    flip_y: u32,
    /// Clip Mask parameters
    mask_shape: u32,
    mask_invert: u32,
    mask_rotation: f32,
    mask_feather: f32,
    mask_center: vec2<f32>,
    mask_size: vec2<f32>,
};

@group(0) @binding(0) var bg_tex: texture_2d<f32>;
@group(0) @binding(1) var fg_tex: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;
@group(0) @binding(3) var<uniform> u: CompositeUniforms;

fn blend_rgb(bg: vec3<f32>, fg: vec3<f32>, mode: u32) -> vec3<f32> {
    switch mode {
        case 0u: { return fg; }
        case 1u: { return min(bg + fg, vec3<f32>(1.0)); }
        case 2u: { return vec3<f32>(1.0) - (vec3<f32>(1.0) - bg) * (vec3<f32>(1.0) - fg); }
        case 3u: { return bg * fg; }
        case 4u: {
            let low = 2.0 * bg * fg;
            let high = vec3<f32>(1.0) - 2.0 * (vec3<f32>(1.0) - bg) * (vec3<f32>(1.0) - fg);
            return select(high, low, bg < vec3<f32>(0.5));
        }
        case 5u: { return min(bg, fg); }
        case 6u: { return max(bg, fg); }
        case 7u: { return abs(bg - fg); }
        default: { return fg; }
    }
}

fn evaluate_mask(uv: vec2<f32>) -> f32 {
    if u.mask_shape == 0u {
        return 1.0;
    }
    let d_raw = uv - u.mask_center;
    let c = cos(-u.mask_rotation);
    let s = sin(-u.mask_rotation);
    let p = vec2<f32>(d_raw.x * c - d_raw.y * s, d_raw.x * s + d_raw.y * c);
    let sz = max(u.mask_size, vec2<f32>(0.01));
    let f = max(u.mask_feather, 0.002);

    var m = 1.0;
    switch u.mask_shape {
        // 1: Split Linear
        case 1u: {
            m = smoothstep(-f, f, -p.y);
        }
        // 2: Mirror Strip
        case 2u: {
            m = 1.0 - smoothstep(sz.y - f, sz.y + f, abs(p.y));
        }
        // 3: Circle / Ellipse
        case 3u: {
            let dist = length(p / sz);
            m = 1.0 - smoothstep(1.0 - f, 1.0 + f, dist);
        }
        // 4: Rectangle
        case 4u: {
            let q = abs(p) - sz;
            let dist = max(q.x, q.y);
            m = 1.0 - smoothstep(-f, f, dist);
        }
        // 5: Heart
        case 5u: {
            let h = vec2<f32>(p.x / sz.x, -p.y / sz.y);
            let y_adj = h.y - sqrt(abs(h.x)) * 0.65;
            let val = h.x * h.x + y_adj * y_adj;
            m = 1.0 - smoothstep(1.0 - f * 2.0, 1.0 + f * 2.0, val);
        }
        // 6: Star
        case 6u: {
            let np = p / sz;
            let ang = atan2(np.y, np.x);
            let spikes = 0.72 + 0.28 * cos(ang * 5.0);
            let dist = length(np) / spikes;
            m = 1.0 - smoothstep(1.0 - f, 1.0 + f, dist);
        }
        default: {
            m = 1.0;
        }
    }

    if u.mask_invert != 0u {
        return 1.0 - m;
    }
    return m;
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let bg = textureSampleLevel(bg_tex, samp, in.uv, 0.0);

    let ndc = vec4<f32>(in.uv.x * 2.0 - 1.0, 1.0 - in.uv.y * 2.0, 0.0, 1.0);
    let mapped = u.inv_transform * ndc;
    if abs(mapped.w) < 1e-5 {
        return bg;
    }
    let src_ndc = mapped.xy / mapped.w;
    var fg_uv = vec2<f32>(src_ndc.x * 0.5 + 0.5, 0.5 - src_ndc.y * 0.5);

    if fg_uv.x < 0.0 || fg_uv.x > 1.0 || fg_uv.y < 0.0 || fg_uv.y > 1.0 {
        return bg;
    }

    let mask_alpha = evaluate_mask(fg_uv);

    if u.flip_x != 0u {
        fg_uv.x = 1.0 - fg_uv.x;
    }
    if u.flip_y != 0u {
        fg_uv.y = 1.0 - fg_uv.y;
    }

    let fg = textureSampleLevel(fg_tex, samp, fg_uv, 0.0);
    let alpha = clamp(fg.a * u.opacity * mask_alpha, 0.0, 1.0);
    let blended = blend_rgb(bg.rgb, fg.rgb, u.blend_mode);
    let out_rgb = mix(bg.rgb, blended, alpha);
    let out_a = clamp(bg.a + alpha * (1.0 - bg.a), 0.0, 1.0);
    return vec4<f32>(out_rgb, out_a);
}
