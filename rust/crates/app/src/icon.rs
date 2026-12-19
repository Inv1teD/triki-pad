use tiny_skia::{Color, FillRule, Mask, Paint, PathBuilder, Pixmap, Rect, Stroke, Transform};

pub const LEVELS: [u8; 5] = [10, 25, 50, 75, 90];
const LIGHT: (u8, u8, u8) = (0xf2, 0xf2, 0xf2);
const GREY: (u8, u8, u8) = (0x8a, 0x8a, 0x8a);
const DARK: (u8, u8, u8) = (0x2b, 0x2b, 0x2b);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Style {
    Color,
    Template,
}

pub fn stage(battery: u8) -> usize {
    LEVELS.iter().filter(|limit| battery >= **limit).count()
}

fn cap(size: f32, radius: f32, teeth: f32) -> PathBuilder {
    let middle = size / 2.0;
    let mut path = PathBuilder::new();
    for i in 0..360 {
        let a = std::f32::consts::TAU * i as f32 / 360.0;
        let r = (radius + teeth * (12.0 * a).cos()) * size;
        let point = (middle + r * a.sin(), middle - r * a.cos());
        if i == 0 {
            path.move_to(point.0, point.1);
        } else {
            path.line_to(point.0, point.1);
        }
    }
    path.close();
    path
}

fn paint(color: (u8, u8, u8), alpha: u8) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color(Color::from_rgba8(color.0, color.1, color.2, alpha));
    paint.anti_alias = true;
    paint
}

pub fn draw(connected: bool, battery: Option<u8>, size: u32, style: Style) -> Vec<u8> {
    let Some(mut pixmap) = Pixmap::new(size, size) else {
        return Vec::new();
    };
    let s = size as f32;
    let id = Transform::identity();
    let inner = cap(s, 0.34, 0.02).finish();
    let body = cap(s, 0.44, 0.035).finish();
    let rim = cap(s, 0.47, 0.03).finish();
    let (Some(inner), Some(body), Some(rim)) = (inner, body, rim) else {
        return Vec::new();
    };

    let template = style == Style::Template;
    if template {
        let mut ring = PathBuilder::new();
        ring.push_path(&body);
        ring.push_path(&inner);
        if let Some(ring) = ring.finish() {
            let alpha = if connected { 255 } else { 110 };
            pixmap.fill_path(&ring, &paint((0, 0, 0), alpha), FillRule::EvenOdd, id, None);
        }
    } else {
        pixmap.fill_path(&rim, &paint(DARK, 255), FillRule::Winding, id, None);
        pixmap.fill_path(
            &body,
            &paint(if connected { LIGHT } else { GREY }, 255),
            FillRule::Winding,
            id,
            None,
        );
        pixmap.fill_path(&inner, &paint(DARK, 255), FillRule::Winding, id, None);
    }

    let fill = if template { (0, 0, 0) } else { LIGHT };
    if let (true, Some(battery)) = (connected, battery) {
        let (top, bottom) = (inner.bounds().top(), inner.bounds().bottom());
        let level =
            bottom - (bottom - top) * (stage(battery) + 1) as f32 / (LEVELS.len() + 1) as f32;
        let level = level.round().clamp(0.0, s);
        if let (Some(mut mask), Some(below)) =
            (Mask::new(size, size), Rect::from_ltrb(0.0, level, s, s))
        {
            mask.fill_path(&PathBuilder::from_rect(below), FillRule::Winding, false, id);
            pixmap.fill_path(
                &inner,
                &paint(fill, 255),
                FillRule::Winding,
                id,
                Some(&mask),
            );
        }
    } else if !connected {
        let mut line = PathBuilder::new();
        line.move_to(s * 0.3, s * 0.7);
        line.line_to(s * 0.7, s * 0.3);
        if let Some(line) = line.finish() {
            let stroke = Stroke {
                width: (s * 0.09).round().max(1.0),
                ..Stroke::default()
            };
            let color = if template { (0, 0, 0) } else { GREY };
            pixmap.stroke_path(&line, &paint(color, 255), &stroke, id, None);
        }
    }
    pixmap.take_demultiplied()
}

pub fn tooltip(connected: bool, battery: Option<u8>, details: &str, profile: &str) -> String {
    use triki_core::lang::tr;
    let mut lines = vec!["Triki Pad".to_string()];
    if !profile.is_empty() {
        lines.push(tr("tip_profile", &[profile]));
    }
    if connected {
        lines.push(tr("tip_on", &[]));
        let value = battery.map_or_else(|| tr("unknown", &[]), |b| format!("{b}%"));
        lines.push(tr("charge", &[&value]));
    } else {
        lines.push(tr("tip_off", &[]));
        lines.push(details.to_string());
    }
    lines.join("\n").chars().take(127).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lit(image: &[u8], size: u32) -> usize {
        let _ = size;
        image.chunks(4).filter(|p| p[0] > 200 && p[3] > 200).count()
    }

    #[test]
    fn stages_follow_the_limits() {
        let stages: Vec<usize> = [0, 9, 10, 24, 25, 49, 50, 74, 75, 89, 90, 100]
            .map(stage)
            .to_vec();
        assert_eq!(stages, [0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5]);
    }

    #[test]
    fn size_matches() {
        for size in [18, 32, 36, 64] {
            assert_eq!(
                draw(true, Some(80), size, Style::Color).len(),
                (size * size * 4) as usize
            );
        }
    }

    #[test]
    fn fill_grows_with_the_stage() {
        let counts: Vec<usize> = [5u8, 10, 25, 50, 75, 90]
            .iter()
            .map(|b| lit(&draw(true, Some(*b), 32, Style::Color), 32))
            .collect();
        assert!(counts.windows(2).all(|w| w[0] < w[1]), "{counts:?}");
    }

    #[test]
    fn same_stage_same_picture() {
        assert_eq!(
            draw(true, Some(51), 32, Style::Color),
            draw(true, Some(74), 32, Style::Color)
        );
    }

    #[test]
    fn disconnected_is_grey_with_a_slash() {
        let off = draw(false, None, 32, Style::Color);
        let on = draw(true, None, 32, Style::Color);
        assert_ne!(off, on);
        assert_eq!(lit(&off, 32), 0);
        let centre = (16 * 32 + 16) * 4;
        assert_eq!(&off[centre..centre + 3], &[0x8a, 0x8a, 0x8a]);
    }

    #[test]
    fn template_is_black_with_alpha_only() {
        let image = draw(true, Some(60), 36, Style::Template);
        assert!(image.chunks(4).all(|p| p[3] == 0 || p[..3] == [0, 0, 0]));
        assert!(image.chunks(4).any(|p| p[3] == 255));
        assert!(image.chunks(4).any(|p| p[3] == 0));
    }
}
