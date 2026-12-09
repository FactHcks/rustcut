use rustcut_core::{CaptionAnimationStyle, TextAlignment, TextStyle};

/// Rasterizes a text or animated caption clip into an RGBA8 buffer of size `width x height`.
/// Uses a crisp built-in 5x7 bitmap glyph set with outline stroke, rounded bubble, glow halo,
/// and animated caption modes (Pop-In Highlight, Bounce, Karaoke Fill, Outline/Glow) so text
/// renders reliably on any Linux system without external font path dependencies.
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

    let scale = ((style.font_size / 14.0) * (height as f32 / 720.0)).clamp(1.0, 24.0);
    let glyph_w = (5.0 * scale).round() as i32;
    let glyph_h = (7.0 * scale).round() as i32;
    let advance = glyph_w + (scale * 1.5).round().max(1.0) as i32;
    let line_h = glyph_h + (scale * 3.0).round().max(2.0) as i32;

    let lines: Vec<&str> = style.content.lines().collect();
    let total_h = (lines.len() as i32) * line_h;
    let max_line_w = lines
        .iter()
        .map(|l| (l.chars().count() as i32) * advance)
        .max()
        .unwrap_or(0);

    let base_y = ((height as i32 - total_h) / 2).max(4);
    let base_x_center = (width as i32 - max_line_w) / 2;

    // Optional rounded bubble background
    if style.bubble_enabled {
        let pad_x = (scale * 4.0).round() as i32;
        let pad_y = (scale * 3.0).round() as i32;
        let x0 = (base_x_center - pad_x).max(0);
        let y0 = (base_y - pad_y).max(0);
        let x1 = (base_x_center + max_line_w + pad_x).min(width as i32 - 1);
        let y1 = (base_y + total_h + pad_y).min(height as i32 - 1);
        let bc = rgba_f32_to_u8(style.bubble_color);
        for y in y0..=y1 {
            for x in x0..=x1 {
                blend_pixel(&mut buf, width, height, x, y, bc);
            }
        }
    }

    let words: Vec<&str> = style.content.split_whitespace().collect();
    let active_word_idx = if words.is_empty() {
        0
    } else {
        ((clip_progress.clamp(0.0, 0.9999)) * words.len() as f32).floor() as usize
    };

    let fill_base = rgba_f32_to_u8(style.color);
    let highlight_col = rgba_f32_to_u8(style.highlight_color);
    let stroke_col = rgba_f32_to_u8(style.stroke_color);
    let glow_col = rgba_f32_to_u8(style.glow_color);
    let stroke_px = (style.stroke_width * (scale / 3.0)).round().clamp(0.0, 4.0) as i32;

    let mut global_word_idx = 0usize;

    for (line_idx, line) in lines.iter().enumerate() {
        let line_w = (line.chars().count() as i32) * advance;
        let mut cursor_x = match style.alignment {
            TextAlignment::Left => (width as i32 / 10).max(8),
            TextAlignment::Center => (width as i32 - line_w) / 2,
            TextAlignment::Right => width as i32 - line_w - (width as i32 / 10).max(8),
        };
        let line_y = base_y + (line_idx as i32) * line_h;

        let mut in_word = false;
        let total_chars = line.chars().count().max(1);

        for (char_idx, ch) in line.chars().enumerate() {
            if ch.is_whitespace() {
                if in_word {
                    global_word_idx += 1;
                    in_word = false;
                }
                cursor_x += advance;
                continue;
            }
            in_word = true;

            let is_active_word = global_word_idx == active_word_idx;
            let char_frac = char_idx as f32 / total_chars as f32;

            let mut char_color = fill_base;
            let mut y_offset = 0i32;
            let mut extra_glow = style.glow_enabled;

            match style.caption_style {
                CaptionAnimationStyle::None => {}
                CaptionAnimationStyle::PopInHighlight => {
                    if is_active_word {
                        char_color = highlight_col;
                        y_offset = -(scale * 1.2).round() as i32;
                    }
                }
                CaptionAnimationStyle::Bounce => {
                    let phase = (clip_progress * 10.0 + char_idx as f32 * 0.45).sin();
                    y_offset = (phase * scale * 1.4).round() as i32;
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

            let bits = glyph_5x7(ch.to_ascii_uppercase());
            draw_glyph(
                &mut buf,
                width,
                height,
                cursor_x,
                line_y + y_offset,
                scale,
                &bits,
                char_color,
                stroke_col,
                stroke_px,
                extra_glow,
                glow_col,
            );
            cursor_x += advance;
        }
        if in_word {
            global_word_idx += 1;
        }
    }

    buf
}

#[allow(clippy::too_many_arguments)]
fn draw_glyph(
    buf: &mut [u8],
    width: u32,
    height: u32,
    ox: i32,
    oy: i32,
    scale: f32,
    rows: &[u8; 7],
    fill: [u8; 4],
    stroke: [u8; 4],
    stroke_px: i32,
    glow: bool,
    glow_col: [u8; 4],
) {
    let cell = scale.round().max(1.0) as i32;

    // Glow pass
    if glow {
        let mut gcol = glow_col;
        gcol[3] = (gcol[3] as f32 * 0.35) as u8;
        let gr = (stroke_px + 2).min(5);
        for (ry, &row_bits) in rows.iter().enumerate() {
            for rx in 0..5 {
                if (row_bits >> (4 - rx)) & 1 == 1 {
                    let px = ox + rx * cell;
                    let py = oy + (ry as i32) * cell;
                    for dy in -gr..=(cell + gr) {
                        for dx in -gr..=(cell + gr) {
                            blend_pixel(buf, width, height, px + dx, py + dy, gcol);
                        }
                    }
                }
            }
        }
    }

    // Outline stroke pass
    if stroke_px > 0 {
        for (ry, &row_bits) in rows.iter().enumerate() {
            for rx in 0..5 {
                if (row_bits >> (4 - rx)) & 1 == 1 {
                    let px = ox + rx * cell;
                    let py = oy + (ry as i32) * cell;
                    for dy in -stroke_px..(cell + stroke_px) {
                        for dx in -stroke_px..(cell + stroke_px) {
                            blend_pixel(buf, width, height, px + dx, py + dy, stroke);
                        }
                    }
                }
            }
        }
    }

    // Core glyph fill
    for (ry, &row_bits) in rows.iter().enumerate() {
        for rx in 0..5 {
            if (row_bits >> (4 - rx)) & 1 == 1 {
                let px = ox + rx * cell;
                let py = oy + (ry as i32) * cell;
                for dy in 0..cell {
                    for dx in 0..cell {
                        blend_pixel(buf, width, height, px + dx, py + dy, fill);
                    }
                }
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
fn blend_pixel(buf: &mut [u8], width: u32, height: u32, x: i32, y: i32, src: [u8; 4]) {
    if x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
        return;
    }
    let idx = ((y as u32 * width + x as u32) * 4) as usize;
    let sa = src[3] as f32 / 255.0;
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

fn glyph_5x7(ch: char) -> [u8; 7] {
    match ch {
        'A' => [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'B' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110],
        'C' => [0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110],
        'D' => [0b11100, 0b10010, 0b10001, 0b10001, 0b10001, 0b10010, 0b11100],
        'E' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
        'F' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000],
        'G' => [0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01110],
        'H' => [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'I' => [0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        'J' => [0b00111, 0b00010, 0b00010, 0b00010, 0b10010, 0b10010, 0b01100],
        'K' => [0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001],
        'L' => [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
        'M' => [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001],
        'N' => [0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001],
        'O' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'P' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000],
        'Q' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101],
        'R' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001],
        'S' => [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110],
        'T' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
        'U' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'V' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100],
        'W' => [0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b11011, 0b10001],
        'X' => [0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001],
        'Y' => [0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100],
        'Z' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111],
        '0' => [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110],
        '1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        '2' => [0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111],
        '3' => [0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110],
        '4' => [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
        '5' => [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110],
        '6' => [0b01110, 0b10000, 0b11110, 0b10001, 0b10001, 0b10001, 0b01110],
        '7' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000],
        '8' => [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
        '9' => [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00001, 0b01110],
        '!' => [0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00000, 0b00100],
        '?' => [0b01110, 0b10001, 0b00010, 0b00100, 0b00100, 0b00000, 0b00100],
        '.' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b01100, 0b01100],
        ',' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00100, 0b00100, 0b01000],
        '-' => [0b00000, 0b00000, 0b00000, 0b11111, 0b00000, 0b00000, 0b00000],
        ':' => [0b00000, 0b00100, 0b00100, 0b00000, 0b00100, 0b00100, 0b00000],
        '/' => [0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b00000, 0b00000],
        _ => [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
    }
}
