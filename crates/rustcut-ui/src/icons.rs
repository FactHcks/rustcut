use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, Vec2};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconKind {
    Logo,
    Media,
    Audio,
    Text,
    Captions,
    Effects,
    Transitions,
    Filters,
    Adjustment,
    SelectCursor,
    Blade,
    Split,
    Freeze,
    Duplicate,
    Marker,
    Trash,
    Magnet,
    ChainMagnet,
    Play,
    Pause,
    SkipStart,
    StepBack,
    StepForward,
    Undo,
    Redo,
    Speaker,
    SpeakerMuted,
    Eye,
    EyeOff,
    Lock,
    Unlock,
    Scopes,
    Export,
    Plus,
    Search,
    ChevronDown,
    ChevronRight,
    Gizmo,
}

/// Draws a crisp, anti-aliased vector icon centered in `rect` using `egui::Painter`.
pub fn draw_icon(painter: &Painter, rect: Rect, kind: IconKind, color: Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height()) * 0.5;
    let stroke = Stroke::new((s * 0.22).clamp(1.2, 2.0), color);
    let thin = Stroke::new((s * 0.17).clamp(1.0, 1.6), color);

    match kind {
        IconKind::Logo => {
            // Stylized geometric play-diamond mark
            let pts = vec![
                Pos2::new(c.x - s * 0.75, c.y),
                Pos2::new(c.x, c.y - s * 0.8),
                Pos2::new(c.x + s * 0.75, c.y),
                Pos2::new(c.x, c.y + s * 0.8),
            ];
            painter.add(Shape::convex_polygon(pts, color, Stroke::NONE));
            let inner = vec![
                Pos2::new(c.x - s * 0.22, c.y - s * 0.30),
                Pos2::new(c.x + s * 0.34, c.y),
                Pos2::new(c.x - s * 0.22, c.y + s * 0.30),
            ];
            painter.add(Shape::convex_polygon(
                inner,
                Color32::from_rgb(0x0B, 0x0E, 0x11),
                Stroke::NONE,
            ));
        }

        IconKind::Media => {
            let r = Rect::from_center_size(c, Vec2::new(s * 1.55, s * 1.2));
            painter.rect_stroke(r, 2.5, stroke, egui::StrokeKind::Middle);
            let tri = vec![
                Pos2::new(c.x - s * 0.22, c.y - s * 0.28),
                Pos2::new(c.x + s * 0.32, c.y),
                Pos2::new(c.x - s * 0.22, c.y + s * 0.28),
            ];
            painter.add(Shape::convex_polygon(tri, color, Stroke::NONE));
        }

        IconKind::Audio => {
            // Equalizer waveform bars
            let heights = [0.35, 0.75, 0.95, 0.6, 0.4];
            for (i, &h) in heights.iter().enumerate() {
                let x = c.x + (i as f32 - 2.0) * s * 0.36;
                painter.line_segment(
                    [Pos2::new(x, c.y - s * h * 0.8), Pos2::new(x, c.y + s * h * 0.8)],
                    Stroke::new((s * 0.24).clamp(1.4, 2.2), color),
                );
            }
        }

        IconKind::Text => {
            painter.line_segment(
                [Pos2::new(c.x - s * 0.65, c.y - s * 0.65), Pos2::new(c.x + s * 0.65, c.y - s * 0.65)],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(c.x, c.y - s * 0.65), Pos2::new(c.x, c.y + s * 0.7)],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(c.x - s * 0.3, c.y + s * 0.7), Pos2::new(c.x + s * 0.3, c.y + s * 0.7)],
                thin,
            );
        }

        IconKind::Captions => {
            let r = Rect::from_center_size(c, Vec2::new(s * 1.6, s * 1.15));
            painter.rect_stroke(r, 2.5, stroke, egui::StrokeKind::Middle);
            painter.line_segment(
                [Pos2::new(c.x - s * 0.48, c.y - s * 0.12), Pos2::new(c.x + s * 0.48, c.y - s * 0.12)],
                thin,
            );
            painter.line_segment(
                [Pos2::new(c.x - s * 0.48, c.y + s * 0.22), Pos2::new(c.x + s * 0.18, c.y + s * 0.22)],
                thin,
            );
        }

        IconKind::Effects => {
            // 4-point sparkle star
            let pts = vec![
                Pos2::new(c.x, c.y - s * 0.82),
                Pos2::new(c.x + s * 0.22, c.y - s * 0.22),
                Pos2::new(c.x + s * 0.82, c.y),
                Pos2::new(c.x + s * 0.22, c.y + s * 0.22),
                Pos2::new(c.x, c.y + s * 0.82),
                Pos2::new(c.x - s * 0.22, c.y + s * 0.22),
                Pos2::new(c.x - s * 0.82, c.y),
                Pos2::new(c.x - s * 0.22, c.y - s * 0.22),
            ];
            painter.add(Shape::closed_line(pts, stroke));
        }

        IconKind::Transitions => {
            // CapCut-style bowtie transition icon
            let left = vec![
                Pos2::new(c.x - s * 0.78, c.y - s * 0.52),
                Pos2::new(c.x - s * 0.05, c.y),
                Pos2::new(c.x - s * 0.78, c.y + s * 0.52),
            ];
            let right = vec![
                Pos2::new(c.x + s * 0.78, c.y - s * 0.52),
                Pos2::new(c.x + s * 0.05, c.y),
                Pos2::new(c.x + s * 0.78, c.y + s * 0.52),
            ];
            painter.add(Shape::convex_polygon(left, color, Stroke::NONE));
            painter.add(Shape::convex_polygon(right, color, Stroke::NONE));
        }

        IconKind::Filters => {
            // Overlapping Venn circles
            painter.circle_stroke(Pos2::new(c.x - s * 0.28, c.y + s * 0.16), s * 0.44, thin);
            painter.circle_stroke(Pos2::new(c.x + s * 0.28, c.y + s * 0.16), s * 0.44, thin);
            painter.circle_stroke(Pos2::new(c.x, c.y - s * 0.28), s * 0.44, thin);
        }

        IconKind::Adjustment => {
            // 3 horizontal sliders
            for (i, kx) in [-0.25_f32, 0.3, -0.1].iter().enumerate() {
                let y = c.y + (i as f32 - 1.0) * s * 0.52;
                painter.line_segment(
                    [Pos2::new(c.x - s * 0.72, y), Pos2::new(c.x + s * 0.72, y)],
                    thin,
                );
                painter.circle_filled(Pos2::new(c.x + kx * s, y), s * 0.19, color);
            }
        }

        IconKind::SelectCursor => {
            let pts = vec![
                Pos2::new(c.x - s * 0.42, c.y - s * 0.68),
                Pos2::new(c.x + s * 0.58, c.y + s * 0.12),
                Pos2::new(c.x + s * 0.06, c.y + s * 0.20),
                Pos2::new(c.x - s * 0.38, c.y + s * 0.68),
            ];
            painter.add(Shape::convex_polygon(pts, color, Stroke::NONE));
        }

        IconKind::Blade => {
            // Crisp scissors icon
            painter.circle_stroke(Pos2::new(c.x - s * 0.46, c.y - s * 0.42), s * 0.24, thin);
            painter.circle_stroke(Pos2::new(c.x - s * 0.46, c.y + s * 0.42), s * 0.24, thin);
            painter.line_segment(
                [Pos2::new(c.x - s * 0.24, c.y - s * 0.30), Pos2::new(c.x + s * 0.68, c.y + s * 0.46)],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(c.x - s * 0.24, c.y + s * 0.30), Pos2::new(c.x + s * 0.68, c.y - s * 0.46)],
                stroke,
            );
        }

        IconKind::Split => {
            // Vertical cut line with bracketed clip halves
            painter.line_segment(
                [Pos2::new(c.x, c.y - s * 0.8), Pos2::new(c.x, c.y + s * 0.8)],
                stroke,
            );
            let l = Rect::from_min_max(
                Pos2::new(c.x - s * 0.78, c.y - s * 0.45),
                Pos2::new(c.x - s * 0.22, c.y + s * 0.45),
            );
            let r = Rect::from_min_max(
                Pos2::new(c.x + s * 0.22, c.y - s * 0.45),
                Pos2::new(c.x + s * 0.78, c.y + s * 0.45),
            );
            painter.rect_stroke(l, 1.5, thin, egui::StrokeKind::Middle);
            painter.rect_stroke(r, 1.5, thin, egui::StrokeKind::Middle);
        }

        IconKind::Freeze => {
            // Crisp 6-spoke crystal snowflake
            for i in 0..3 {
                let ang = (i as f32) * std::f32::consts::PI / 3.0;
                let d = Vec2::new(ang.cos(), ang.sin()) * s * 0.75;
                painter.line_segment([c - d, c + d], thin);
            }
            painter.circle_filled(c, s * 0.16, color);
        }

        IconKind::Duplicate => {
            let back = Rect::from_center_size(c + Vec2::new(s * 0.22, -s * 0.22), Vec2::splat(s * 1.05));
            let front = Rect::from_center_size(c + Vec2::new(-s * 0.22, s * 0.22), Vec2::splat(s * 1.05));
            painter.rect_stroke(back, 2.0, thin, egui::StrokeKind::Middle);
            painter.rect_stroke(front, 2.0, stroke, egui::StrokeKind::Middle);
        }

        IconKind::Marker => {
            painter.line_segment(
                [Pos2::new(c.x - s * 0.42, c.y - s * 0.72), Pos2::new(c.x - s * 0.42, c.y + s * 0.74)],
                stroke,
            );
            let flag = vec![
                Pos2::new(c.x - s * 0.42, c.y - s * 0.70),
                Pos2::new(c.x + s * 0.62, c.y - s * 0.34),
                Pos2::new(c.x - s * 0.42, c.y + s * 0.04),
            ];
            painter.add(Shape::convex_polygon(flag, color, Stroke::NONE));
        }

        IconKind::Trash => {
            painter.line_segment(
                [Pos2::new(c.x - s * 0.65, c.y - s * 0.44), Pos2::new(c.x + s * 0.65, c.y - s * 0.44)],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(c.x - s * 0.26, c.y - s * 0.68), Pos2::new(c.x + s * 0.26, c.y - s * 0.68)],
                thin,
            );
            let body = Rect::from_min_max(
                Pos2::new(c.x - s * 0.48, c.y - s * 0.36),
                Pos2::new(c.x + s * 0.48, c.y + s * 0.70),
            );
            painter.rect_stroke(body, 2.0, thin, egui::StrokeKind::Middle);
            painter.line_segment(
                [Pos2::new(c.x - s * 0.16, c.y - s * 0.14), Pos2::new(c.x - s * 0.16, c.y + s * 0.46)],
                thin,
            );
            painter.line_segment(
                [Pos2::new(c.x + s * 0.16, c.y - s * 0.14), Pos2::new(c.x + s * 0.16, c.y + s * 0.46)],
                thin,
            );
        }

        IconKind::Magnet | IconKind::ChainMagnet => {
            // Crisp U-shaped magnet
            let mut pts = Vec::new();
            pts.push(Pos2::new(c.x - s * 0.54, c.y - s * 0.58));
            pts.push(Pos2::new(c.x - s * 0.54, c.y + s * 0.12));
            for i in 0..=8 {
                let a = std::f32::consts::PI - (i as f32 / 8.0) * std::f32::consts::PI;
                pts.push(Pos2::new(
                    c.x + a.cos() * s * 0.54,
                    c.y + s * 0.12 + a.sin() * s * 0.54,
                ));
            }
            pts.push(Pos2::new(c.x + s * 0.54, c.y - s * 0.58));
            painter.add(Shape::line(pts, stroke));
            // Pole tips
            painter.line_segment(
                [Pos2::new(c.x - s * 0.68, c.y - s * 0.34), Pos2::new(c.x - s * 0.40, c.y - s * 0.34)],
                thin,
            );
            painter.line_segment(
                [Pos2::new(c.x + s * 0.40, c.y - s * 0.34), Pos2::new(c.x + s * 0.68, c.y - s * 0.34)],
                thin,
            );
            if kind == IconKind::ChainMagnet {
                painter.circle_filled(Pos2::new(c.x, c.y - s * 0.42), s * 0.16, color);
            }
        }

        IconKind::Play => {
            let pts = vec![
                Pos2::new(c.x - s * 0.38, c.y - s * 0.58),
                Pos2::new(c.x + s * 0.58, c.y),
                Pos2::new(c.x - s * 0.38, c.y + s * 0.58),
            ];
            painter.add(Shape::convex_polygon(pts, color, Stroke::NONE));
        }

        IconKind::Pause => {
            let l = Rect::from_center_size(Pos2::new(c.x - s * 0.30, c.y), Vec2::new(s * 0.32, s * 1.05));
            let r = Rect::from_center_size(Pos2::new(c.x + s * 0.30, c.y), Vec2::new(s * 0.32, s * 1.05));
            painter.rect_filled(l, 1.5, color);
            painter.rect_filled(r, 1.5, color);
        }

        IconKind::SkipStart => {
            painter.line_segment(
                [Pos2::new(c.x - s * 0.52, c.y - s * 0.52), Pos2::new(c.x - s * 0.52, c.y + s * 0.52)],
                stroke,
            );
            let pts = vec![
                Pos2::new(c.x + s * 0.52, c.y - s * 0.52),
                Pos2::new(c.x - s * 0.34, c.y),
                Pos2::new(c.x + s * 0.52, c.y + s * 0.52),
            ];
            painter.add(Shape::convex_polygon(pts, color, Stroke::NONE));
        }

        IconKind::StepBack => {
            let pts = vec![
                Pos2::new(c.x + s * 0.25, c.y - s * 0.50),
                Pos2::new(c.x - s * 0.55, c.y),
                Pos2::new(c.x + s * 0.25, c.y + s * 0.50),
            ];
            painter.add(Shape::convex_polygon(pts, color, Stroke::NONE));
            painter.line_segment(
                [Pos2::new(c.x + s * 0.50, c.y - s * 0.48), Pos2::new(c.x + s * 0.50, c.y + s * 0.48)],
                stroke,
            );
        }

        IconKind::StepForward => {
            let pts = vec![
                Pos2::new(c.x - s * 0.25, c.y - s * 0.50),
                Pos2::new(c.x + s * 0.55, c.y),
                Pos2::new(c.x - s * 0.25, c.y + s * 0.50),
            ];
            painter.add(Shape::convex_polygon(pts, color, Stroke::NONE));
            painter.line_segment(
                [Pos2::new(c.x - s * 0.50, c.y - s * 0.48), Pos2::new(c.x - s * 0.50, c.y + s * 0.48)],
                stroke,
            );
        }

        IconKind::Undo => {
            let pts = vec![
                Pos2::new(c.x - s * 0.58, c.y - s * 0.16),
                Pos2::new(c.x + s * 0.26, c.y - s * 0.16),
                Pos2::new(c.x + s * 0.58, c.y + s * 0.12),
                Pos2::new(c.x + s * 0.58, c.y + s * 0.42),
                Pos2::new(c.x + s * 0.22, c.y + s * 0.54),
            ];
            painter.add(Shape::line(pts, stroke));
            painter.line_segment(
                [Pos2::new(c.x - s * 0.58, c.y - s * 0.16), Pos2::new(c.x - s * 0.22, c.y - s * 0.52)],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(c.x - s * 0.58, c.y - s * 0.16), Pos2::new(c.x - s * 0.22, c.y + s * 0.20)],
                stroke,
            );
        }

        IconKind::Redo => {
            let pts = vec![
                Pos2::new(c.x + s * 0.58, c.y - s * 0.16),
                Pos2::new(c.x - s * 0.26, c.y - s * 0.16),
                Pos2::new(c.x - s * 0.58, c.y + s * 0.12),
                Pos2::new(c.x - s * 0.58, c.y + s * 0.42),
                Pos2::new(c.x - s * 0.22, c.y + s * 0.54),
            ];
            painter.add(Shape::line(pts, stroke));
            painter.line_segment(
                [Pos2::new(c.x + s * 0.58, c.y - s * 0.16), Pos2::new(c.x + s * 0.22, c.y - s * 0.52)],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(c.x + s * 0.58, c.y - s * 0.16), Pos2::new(c.x + s * 0.22, c.y + s * 0.20)],
                stroke,
            );
        }

        IconKind::Speaker | IconKind::SpeakerMuted => {
            let cone = vec![
                Pos2::new(c.x - s * 0.64, c.y - s * 0.24),
                Pos2::new(c.x - s * 0.24, c.y - s * 0.24),
                Pos2::new(c.x + s * 0.16, c.y - s * 0.62),
                Pos2::new(c.x + s * 0.16, c.y + s * 0.62),
                Pos2::new(c.x - s * 0.24, c.y + s * 0.24),
                Pos2::new(c.x - s * 0.64, c.y + s * 0.24),
            ];
            painter.add(Shape::closed_line(cone, thin));
            if kind == IconKind::Speaker {
                painter.line_segment(
                    [Pos2::new(c.x + s * 0.44, c.y - s * 0.34), Pos2::new(c.x + s * 0.58, c.y)],
                    thin,
                );
                painter.line_segment(
                    [Pos2::new(c.x + s * 0.58, c.y), Pos2::new(c.x + s * 0.44, c.y + s * 0.34)],
                    thin,
                );
            } else {
                painter.line_segment(
                    [Pos2::new(c.x + s * 0.34, c.y - s * 0.28), Pos2::new(c.x + s * 0.74, c.y + s * 0.28)],
                    stroke,
                );
                painter.line_segment(
                    [Pos2::new(c.x + s * 0.74, c.y - s * 0.28), Pos2::new(c.x + s * 0.34, c.y + s * 0.28)],
                    stroke,
                );
            }
        }

        IconKind::Eye | IconKind::EyeOff => {
            let top = vec![
                Pos2::new(c.x - s * 0.78, c.y),
                Pos2::new(c.x - s * 0.34, c.y - s * 0.46),
                Pos2::new(c.x + s * 0.34, c.y - s * 0.46),
                Pos2::new(c.x + s * 0.78, c.y),
                Pos2::new(c.x + s * 0.34, c.y + s * 0.46),
                Pos2::new(c.x - s * 0.34, c.y + s * 0.46),
            ];
            painter.add(Shape::closed_line(top, thin));
            painter.circle_filled(c, s * 0.22, color);
            if kind == IconKind::EyeOff {
                painter.line_segment(
                    [Pos2::new(c.x - s * 0.68, c.y + s * 0.58), Pos2::new(c.x + s * 0.68, c.y - s * 0.58)],
                    stroke,
                );
            }
        }

        IconKind::Lock | IconKind::Unlock => {
            let body = Rect::from_min_max(
                Pos2::new(c.x - s * 0.54, c.y - s * 0.12),
                Pos2::new(c.x + s * 0.54, c.y + s * 0.68),
            );
            painter.rect_stroke(body, 2.0, thin, egui::StrokeKind::Middle);
            let shackle_x = if kind == IconKind::Lock { 0.0 } else { s * 0.24 };
            painter.line_segment(
                [Pos2::new(c.x - s * 0.30 + shackle_x, c.y - s * 0.12), Pos2::new(c.x - s * 0.30 + shackle_x, c.y - s * 0.56)],
                thin,
            );
            painter.line_segment(
                [Pos2::new(c.x - s * 0.30 + shackle_x, c.y - s * 0.56), Pos2::new(c.x + s * 0.30 + shackle_x, c.y - s * 0.56)],
                thin,
            );
            if kind == IconKind::Lock {
                painter.line_segment(
                    [Pos2::new(c.x + s * 0.30, c.y - s * 0.56), Pos2::new(c.x + s * 0.30, c.y - s * 0.12)],
                    thin,
                );
            }
        }

        IconKind::Scopes => {
            let bars = [(0.35, -0.52), (0.85, -0.18), (0.55, 0.18), (0.72, 0.52)];
            for (h, x_off) in bars {
                let x = c.x + x_off * s;
                painter.line_segment(
                    [Pos2::new(x, c.y + s * 0.62), Pos2::new(x, c.y + s * 0.62 - h * s * 1.25)],
                    Stroke::new((s * 0.24).clamp(1.5, 2.4), color),
                );
            }
        }

        IconKind::Export => {
            painter.line_segment(
                [Pos2::new(c.x, c.y + s * 0.38), Pos2::new(c.x, c.y - s * 0.65)],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(c.x, c.y - s * 0.65), Pos2::new(c.x - s * 0.38, c.y - s * 0.25)],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(c.x, c.y - s * 0.65), Pos2::new(c.x + s * 0.38, c.y - s * 0.25)],
                stroke,
            );
            let tray = vec![
                Pos2::new(c.x - s * 0.65, c.y + s * 0.22),
                Pos2::new(c.x - s * 0.65, c.y + s * 0.66),
                Pos2::new(c.x + s * 0.65, c.y + s * 0.66),
                Pos2::new(c.x + s * 0.65, c.y + s * 0.22),
            ];
            painter.add(Shape::line(tray, stroke));
        }

        IconKind::Plus => {
            painter.line_segment([Pos2::new(c.x - s * 0.56, c.y), Pos2::new(c.x + s * 0.56, c.y)], stroke);
            painter.line_segment([Pos2::new(c.x, c.y - s * 0.56), Pos2::new(c.x, c.y + s * 0.56)], stroke);
        }

        IconKind::Search => {
            let center = c - Vec2::splat(s * 0.14);
            painter.circle_stroke(center, s * 0.46, thin);
            painter.line_segment(
                [center + Vec2::splat(s * 0.32), c + Vec2::splat(s * 0.66)],
                stroke,
            );
        }

        IconKind::ChevronDown => {
            painter.add(Shape::line(
                vec![
                    Pos2::new(c.x - s * 0.45, c.y - s * 0.20),
                    Pos2::new(c.x, c.y + s * 0.28),
                    Pos2::new(c.x + s * 0.45, c.y - s * 0.20),
                ],
                thin,
            ));
        }

        IconKind::ChevronRight => {
            painter.add(Shape::line(
                vec![
                    Pos2::new(c.x - s * 0.20, c.y - s * 0.45),
                    Pos2::new(c.x + s * 0.28, c.y),
                    Pos2::new(c.x - s * 0.20, c.y + s * 0.45),
                ],
                thin,
            ));
        }

        IconKind::Gizmo => {
            let r = Rect::from_center_size(c, Vec2::splat(s * 1.25));
            painter.rect_stroke(r, 1.5, thin, egui::StrokeKind::Middle);
            for pt in [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()] {
                painter.rect_filled(Rect::from_center_size(pt, Vec2::splat(s * 0.32)), 1.0, color);
            }
        }
    }
}
