use std::sync::OnceLock;

use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
use rustcut_core::{CaptionAnimationStyle, TextAlignment, TextStyle};

static DEFAULT_FONT: OnceLock<FontRef<'static>> = OnceLock::new();

fn font() -> &'static FontRef<'static> {
    DEFAULT_FONT.get_or_init(|| {
        FontRef::try_from_slice(epaint_default_fonts::UBUNTU_LIGHT)
            .expect("embedded Ubuntu-Light TTF should always parse")
    })
}

/// Rasterizes crisp anti-aliased TrueType text and animated captions into an RGBA8 buffer
/// with smooth drop shadow, outline stroke, optional rounded pill bubble, and glow.
pub fn rasterize_text_overlay(
    style: &TextStyle,
    width: u32,
    height: u32,
    clip_progress: f32,
) -> Vec<u8> {
    let mut buf = vec![0u8; (width * height * 4) as usize];
    if style.content.trim().is_empty() || width == 0 || height == 0 {
        return buf;
    }

    let font = font();
    let px_size = (style.font_size * (height as f32 / 720.0)).clamp(12.0, 220.0);
    let scale = PxScale::from(px_size);
    let scaled = font.as_scaled(scale);

    let ascent = scaled.ascent();
    let descent = scaled.descent();
    let line_height = (ascent - descent + scaled.line_gap()).max(px_size * 1.15);

    let lines: Vec<&str> = style.content.lines().collect();
    let total_h = lines.len() as f32 * line_height;
    let start_y = (height as f32 - total_h) * 0.5 + ascent;

    let measure_line = |line: &str| -> f32 {
        let mut w = 0.0_f32;
        let mut prev = None;
        for ch in line.chars() {
            let gid = font.glyph_id(ch);
            if let Some(p) = prev {
                w += scaled.kern(p, gid);
            }
            w += scaled.h_advance(gid);
            prev = Some(gid);
        }
        w
    };

    let max_line_w = lines.iter().map(|l| measure_line(l)).fold(0.0_f32, f32::max);

    // Optional rounded pill bubble behind text
    if style.bubble_enabled {
        let pad_x = px_size * 0.55;
        let pad_y = px_size * 0.28;
        let bx0 = (width as f32 - max_line_w) * 0.5 - pad_x;
        let by0 = (height as f32 - total_h) * 0.5 - pad_y;
        let bx1 = (width as f32 + max_line_w) * 0.5 + pad_x;
        let by1 = (height as f32 + total_h) * 0.5 + pad_y;
        let r = style.bubble_radius.clamp(2.0, (by1 - by0) * 0.5);
        let bc = rgba_f32_to_u8(style.bubble_color);
        fill_rounded_rect(&mut buf, width, height, bx0, by0, bx1, by1, r, bc);
    }

    let words: Vec<&str> = style.content.split_whitespace().collect();
    let active_word_idx = if words.is_empty() {
        0
    } else {
        (clip_progress.clamp(0.0, 0.9999) * words.len() as f32).floor() as usize
    };

    let fill_base = rgba_f32_to_u8(style.color);
    let highlight_col = rgba_f32_to_u8(style.highlight_color);
    let stroke_col = rgba_f32_to_u8(style.stroke_color);
    let glow_col = rgba_f32_to_u8(style.glow_color);
    let shadow_col = [0, 0, 0, 145];

    let mut global_word_idx = 0usize;

    for (line_idx, line) in lines.iter().enumerate() {
        let line_w = measure_line(line);
        let mut cursor_x = match style.alignment {
            TextAlignment::Left => width as f32 * 0.08,
            TextAlignment::Center => (width as f32 - line_w) * 0.5,
            TextAlignment::Right => width as f32 * 0.92 - line_w,
        };
        let baseline_y = start_y + line_idx as f32 * line_height;
        let total_chars = line.chars().count().max(1);
        let mut prev_gid = None;
        let mut in_word = false;

        for (char_idx, ch) in line.chars().enumerate() {
            let gid = font.glyph_id(ch);
            if let Some(p) = prev_gid {
                cursor_x += scaled.kern(p, gid);
            }
            if ch.is_whitespace() {
                if in_word {
                    global_word_idx += 1;
                    in_word = false;
                }
                cursor_x += scaled.h_advance(gid);
                prev_gid = Some(gid);
                continue;
            }
            in_word = true;

            let is_active_word = global_word_idx == active_word_idx;
            let char_frac = char_idx as f32 / total_chars as f32;
            let mut char_color = fill_base;
            let mut y_off = 0.0_f32;
            let mut extra_glow = style.glow_enabled;

            match style.caption_style {
                CaptionAnimationStyle::None => {}
                CaptionAnimationStyle::PopInHighlight => {
                    if is_active_word {
                        char_color = highlight_col;
                        y_off = -px_size * 0.08;
                    }
                }
                CaptionAnimationStyle::Bounce => {
                    y_off = (clip_progress * 10.0 + char_idx as f32 * 0.45).sin() * px_size * 0.08;
                    if is_active_word {
                        char_color = highlight_col;
                    }
                }
                CaptionAnimationStyle::KaraokeFill => {
                    if char_frac <= clip_progress {
                        char_color = highlight_col;
                    }
                }
                CaptionAnimationStyle::OutlineGlow => {
                    extra_glow = true;
                    if is_active_word {
                        char_color = highlight_col;
                    }
                }
            }

            let glyph = gid.with_scale_and_position(
                scale,
                ab_glyph::point(cursor_x, baseline_y + y_off),
            );
            if let Some(outlined) = font.outline_glyph(glyph) {
                let bb = outlined.px_bounds();
                let ox = bb.min.x.floor() as i32;
                let oy = bb.min.y.floor() as i32;
                let gw = (bb.width().ceil() as usize).max(1);
                let gh = (bb.height().ceil() as usize).max(1);
                let mut cov = vec![0.0_f32; gw * gh];
                outlined.draw(|x, y, c| {
                    let ix = x as usize;
                    let iy = y as usize;
                    if ix < gw && iy < gh {
                        cov[iy * gw + ix] = c.clamp(0.0, 1.0);
                    }
                });

                // Soft drop shadow
                let sh_dx = (px_size * 0.04).round().max(1.0) as i32;
                let sh_dy = (px_size * 0.05).round().max(2.0) as i32;
                for y in 0..gh {
                    for x in 0..gw {
                        let c = cov[y * gw + x];
                        if c > 0.01 {
                            blend_cov(
                                &mut buf,
                                width,
                                height,
                                ox + x as i32 + sh_dx,
                                oy + y as i32 + sh_dy,
                                shadow_col,
                                c * 0.65,
                            );
                        }
                    }
                }

                // Optional glow halo
                if extra_glow {
                    let gr = (px_size * 0.07).round().clamp(2.0, 5.0) as i32;
                    for y in 0..gh {
                        for x in 0..gw {
                            let c = cov[y * gw + x];
                            if c > 0.2 {
                                for dy in -gr..=gr {
                                    for dx in -gr..=gr {
                                        let dist = ((dx * dx + dy * dy) as f32).sqrt();
                                        if dist <= gr as f32 {
                                            let w_g = (1.0 - dist / (gr as f32 + 0.5)) * 0.14 * c;
                                            blend_cov(
                                                &mut buf,
                                                width,
                                                height,
                                                ox + x as i32 + dx,
                                                oy + y as i32 + dy,
                                                glow_col,
                                                w_g,
                                            );
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                // Smooth outline stroke
                let sr = (style.stroke_width * (height as f32 / 720.0))
                    .round()
                    .clamp(0.0, 4.0) as i32;
                if sr > 0 {
                    for y in 0..gh {
                        for x in 0..gw {
                            let c = cov[y * gw + x];
                            if c > 0.15 {
                                for dy in -sr..=sr {
                                    for dx in -sr..=sr {
                                        if dx * dx + dy * dy <= sr * sr + 1 {
                                            blend_cov(
                                                &mut buf,
                                                width,
                                                height,
                                                ox + x as i32 + dx,
                                                oy + y as i32 + dy,
                                                stroke_col,
                                                c * 0.72,
                                            );
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                // Bold faux-weight + crisp anti-aliased foreground glyph
                for y in 0..gh {
                    for x in 0..gw {
                        let c = cov[y * gw + x];
                        if c > 0.01 {
                            blend_cov(&mut buf, width, height, ox + x as i32, oy + y as i32, char_color, c);
                            if style.bold {
                                blend_cov(
                                    &mut buf,
                                    width,
                                    height,
                                    ox + x as i32 + 1,
                                    oy + y as i32,
                                    char_color,
                                    c * 0.65,
                                );
                            }
                        }
                    }
                }
            }

            cursor_x += scaled.h_advance(gid);
            prev_gid = Some(gid);
        }
        if in_word {
            global_word_idx += 1;
        }
    }

    buf
}

#[allow(clippy::too_many_arguments)]
fn fill_rounded_rect(
    buf: &mut [u8],
    width: u32,
    height: u32,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    r: f32,
    col: [u8; 4],
) {
    let min_x = (x0.floor() as i32).max(0);
    let min_y = (y0.floor() as i32).max(0);
    let max_x = (x1.ceil() as i32).min(width as i32 - 1);
    let max_y = (y1.ceil() as i32).min(height as i32 - 1);
    let cx = 0.5 * (x0 + x1);
    let cy = 0.5 * (y0 + y1);
    let hx = 0.5 * (x1 - x0) - r;
    let hy = 0.5 * (y1 - y0) - r;

    for y in min_y..=max_y {
        for x in min_x..=max_x {
            let qx = (x as f32 - cx).abs() - hx;
            let qy = (y as f32 - cy).abs() - hy;
            let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r;
            let cov = (0.5 - d).clamp(0.0, 1.0);
            if cov > 0.01 {
                blend_cov(buf, width, height, x, y, col, cov);
            }
        }
    }
}

fn rgba_f32_to_u8(c: [f32; 4]) -> [u8; 4] {
    [
        (c[0].clamp(0.0, 1.0) * 255.0).round() as u8,
        (c[1].clamp(0.0, 1.0) * 255.0).round() as u8,
        (c[2].clamp(0.0, 1.0) * 255.0).round() as u8,
        (c[3].clamp(0.0, 1.0) * 255.0).round() as u8,
    ]
}

#[inline]
fn blend_cov(buf: &mut [u8], width: u32, height: u32, x: i32, y: i32, src: [u8; 4], cov: f32) {
    if x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
        return;
    }
    let idx = ((y as u32 * width + x as u32) * 4) as usize;
    let sa = (src[3] as f32 / 255.0) * cov.clamp(0.0, 1.0);
    if sa <= 1e-4 {
        return;
    }
    let da = buf[idx + 3] as f32 / 255.0;
    let out_a = sa + da * (1.0 - sa);
    if out_a <= 1e-5 {
        return;
    }
    for c in 0..3 {
        let sc = src[c] as f32 / 255.0;
        let dc = buf[idx + c] as f32 / 255.0;
        let out_c = (sc * sa + dc * da * (1.0 - sa)) / out_a;
        buf[idx + c] = (out_c.clamp(0.0, 1.0) * 255.0).round() as u8;
    }
    buf[idx + 3] = (out_a.clamp(0.0, 1.0) * 255.0).round() as u8;
}
