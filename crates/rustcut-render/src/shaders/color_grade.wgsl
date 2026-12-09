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

struct ColorGradeUniforms {
    exposure: f32,
    contrast: f32,
    highlights: f32,
    shadows: f32,
    whites: f32,
    blacks: f32,
    temp: f32,
    tint: f32,
    saturation: f32,
    vibrance: f32,
    sharpen: f32,
    vignette: f32,
    film_grain: f32,
    lut_intensity: f32,
    time_sec: f32,
    opacity: f32,
    texel_size: vec2<f32>,
    _pad: vec2<f32>,
};

@group(0) @binding(0) var src_tex: texture_2d<f32>;
@group(0) @binding(1) var lut_tex: texture_3d<f32>;
@group(0) @binding(2) var samp: sampler;
@group(0) @binding(3) var<uniform> u: ColorGradeUniforms;

fn hash12(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.xyx) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let uv = in.uv;
    let orig = textureSampleLevel(src_tex, samp, uv, 0.0);
    var rgb = orig.rgb;

    // 1. Sharpen (unsharp mask)
    if u.sharpen > 0.001 {
        let dx = vec2<f32>(u.texel_size.x, 0.0);
        let dy = vec2<f32>(0.0, u.texel_size.y);
        let blur = (
            textureSampleLevel(src_tex, samp, uv + dx, 0.0).rgb +
            textureSampleLevel(src_tex, samp, uv - dx, 0.0).rgb +
            textureSampleLevel(src_tex, samp, uv + dy, 0.0).rgb +
            textureSampleLevel(src_tex, samp, uv - dy, 0.0).rgb
        ) * 0.25;
        rgb = rgb + (rgb - blur) * (u.sharpen * 1.5);
    }

    // 2. Exposure
    rgb *= exp2(u.exposure * 2.0);

    // 3. White balance (Temp / Tint)
    rgb.r *= 1.0 + u.temp * 0.25 + u.tint * 0.12;
    rgb.g *= 1.0 - u.tint * 0.18;
    rgb.b *= 1.0 - u.temp * 0.25 + u.tint * 0.12;

    // 4. Shadows / Highlights / Blacks / Whites
    let lum = dot(rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
    let shadow_w = 1.0 - smoothstep(0.0, 0.55, lum);
    let highlight_w = smoothstep(0.45, 1.0, lum);
    rgb += vec3<f32>(u.shadows * 0.35 * shadow_w + u.highlights * 0.35 * highlight_w);
    rgb = (rgb + vec3<f32>(u.blacks * 0.15)) * (1.0 + u.whites * 0.25);

    // 5. Contrast around 0.5 pivot
    rgb = (rgb - vec3<f32>(0.5)) * (1.0 + u.contrast) + vec3<f32>(0.5);

    // 6. Saturation & Vibrance
    let l = dot(rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
    let gray = vec3<f32>(l);
    let max_c = max(rgb.r, max(rgb.g, rgb.b));
    let min_c = min(rgb.r, min(rgb.g, rgb.b));
    let sat_level = max_c - min_c;
    let vib_boost = u.vibrance * (1.0 - sat_level);
    rgb = mix(gray, rgb, max(0.0, 1.0 + u.saturation + vib_boost));

    rgb = clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0));

    // 7. 3D LUT lookup (trilinear)
    if u.lut_intensity > 0.001 {
        let lut_col = textureSampleLevel(lut_tex, samp, rgb, 0.0).rgb;
        rgb = mix(rgb, lut_col, clamp(u.lut_intensity, 0.0, 1.0));
    }

    // 8. Vignette
    if u.vignette > 0.001 {
        let d = length(uv - vec2<f32>(0.5)) * 1.4142;
        let vig = 1.0 - smoothstep(0.45, 1.15, d) * u.vignette;
        rgb *= vig;
    }

    // 9. Film Grain
    if u.film_grain > 0.001 {
        let grain = (hash12(uv * 512.0 + vec2<f32>(u.time_sec * 37.0, u.time_sec * 19.0)) - 0.5) * u.film_grain * 0.25;
        rgb += vec3<f32>(grain);
    }

    let final_rgb = mix(orig.rgb, clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0)), clamp(u.opacity, 0.0, 1.0));
    return vec4<f32>(final_rgb, orig.a);
}
