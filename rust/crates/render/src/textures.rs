use std::f32::consts::{PI, TAU};
use tiny_skia::{Paint, PathBuilder, Pixmap, Stroke, Transform};

pub struct MipImage {
    pub size: u32,
    pub channels: usize,
    pub levels: Vec<Vec<u8>>,
}

pub const MASK_SIZE: u32 = 2048;
pub const BUMP_SIZE: u32 = 1024;
pub const BOARD_SIZE: u32 = 1024;

fn mips(size: u32, channels: usize, base: Vec<u8>) -> MipImage {
    let mut levels = vec![base];
    let mut n = size as usize;
    while n > 1 {
        let src = &levels[levels.len() - 1];
        let m = n / 2;
        let mut out = vec![0u8; m * m * channels];
        for y in 0..m {
            for x in 0..m {
                for c in 0..channels {
                    let at = |xx: usize, yy: usize| src[(yy * n + xx) * channels + c] as u32;
                    let s = at(2 * x, 2 * y)
                        + at(2 * x + 1, 2 * y)
                        + at(2 * x, 2 * y + 1)
                        + at(2 * x + 1, 2 * y + 1);
                    out[(y * m + x) * channels + c] = ((s + 2) / 4) as u8;
                }
            }
        }
        levels.push(out);
        n = m;
    }
    MipImage {
        size,
        channels,
        levels,
    }
}

fn round_rect(pb: &mut PathBuilder, x0: f32, y0: f32, w: f32, h: f32, r: [f32; 4]) {
    let k = 0.5523;
    let [tl, tr, br, bl] = r;
    pb.move_to(x0 + tl, y0);
    pb.line_to(x0 + w - tr, y0);
    if tr > 0.0 {
        pb.cubic_to(
            x0 + w - tr + k * tr,
            y0,
            x0 + w,
            y0 + tr - k * tr,
            x0 + w,
            y0 + tr,
        );
    }
    pb.line_to(x0 + w, y0 + h - br);
    if br > 0.0 {
        pb.cubic_to(
            x0 + w,
            y0 + h - br + k * br,
            x0 + w - br + k * br,
            y0 + h,
            x0 + w - br,
            y0 + h,
        );
    }
    pb.line_to(x0 + bl, y0 + h);
    if bl > 0.0 {
        pb.cubic_to(
            x0 + bl - k * bl,
            y0 + h,
            x0,
            y0 + h - bl + k * bl,
            x0,
            y0 + h - bl,
        );
    }
    pb.line_to(x0, y0 + tl);
    if tl > 0.0 {
        pb.cubic_to(x0, y0 + tl - k * tl, x0 + tl - k * tl, y0, x0 + tl, y0);
    }
    pb.close();
}

fn white() -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color_rgba8(255, 255, 255, 255);
    p.anti_alias = true;
    p
}

fn letter_coverage(size: u32) -> Vec<f32> {
    let mut pix = match Pixmap::new(size, size) {
        Some(p) => p,
        None => return vec![0.0; (size * size) as usize],
    };
    let s = size as f32 / 2.0;
    let t = Transform::from_row(s, 0.0, 0.0, -s, s, s);
    let r = 0.094;
    let paint = white();
    let mut fill = |build: &dyn Fn(&mut PathBuilder)| {
        let mut pb = PathBuilder::new();
        build(&mut pb);
        if let Some(path) = pb.finish() {
            pix.fill_path(&path, &paint, tiny_skia::FillRule::Winding, t, None);
        }
    };
    fill(&|pb| round_rect(pb, -0.505, -0.035, 0.605, 0.188, [r, 0.0, 0.0, r]));
    fill(&|pb| round_rect(pb, -0.092, -0.435, 0.192, 0.588, [r, r, 0.0, 0.0]));
    fill(&|pb| round_rect(pb, 0.1, 0.153, 0.4, 0.188, [0.0, r, r, r * 0.9]));
    for (x, y, ax, ay) in [
        (0.1f32, 0.153f32, -1.0f32, 1.0f32),
        (0.1, 0.153, 1.0, -1.0),
        (-0.092, -0.035, -1.0, -1.0),
    ] {
        let f = 0.05;
        fill(&|pb| {
            pb.move_to(x, y);
            pb.line_to(x + ax * f, y);
            pb.quad_to(x, y, x, y + ay * f);
            pb.close();
        });
    }
    pix.data()
        .chunks_exact(4)
        .map(|p| p[3] as f32 / 255.0)
        .collect()
}

pub fn letter_mask() -> MipImage {
    let c = letter_coverage(MASK_SIZE);
    let base: Vec<u8> = c.iter().map(|v| (v * 255.0).round() as u8).collect();
    mips(MASK_SIZE, 1, base)
}

fn box_blur(src: &[f32], out: &mut [f32], n: usize, w: usize, horizontal: bool) {
    let r = (w / 2) as isize;
    let inv = 1.0 / w as f32;
    for line in 0..n {
        let at = |i: isize| {
            let i = i.clamp(0, n as isize - 1) as usize;
            if horizontal {
                src[line * n + i]
            } else {
                src[i * n + line]
            }
        };
        let mut acc: f32 = (-r..=r).map(at).sum();
        for i in 0..n as isize {
            let v = acc * inv;
            if horizontal {
                out[line * n + i as usize] = v
            } else {
                out[i as usize * n + line] = v
            }
            acc += at(i + r + 1) - at(i - r);
        }
    }
}

pub fn bump_map() -> MipImage {
    let size = BUMP_SIZE;
    let n = size as usize;
    let cov = letter_coverage(size);
    let mut a = cov;
    let mut b = vec![0.0f32; n * n];
    for w in [5usize, 5, 5] {
        box_blur(&a, &mut b, n, w, true);
        box_blur(&b, &mut a, n, w, false);
    }
    let mut seed: u64 = 7;
    let mid = size as f32 / 2.0;
    let (r0, r1) = (size as f32 * 0.385, size as f32 * 0.785);
    let mut out = vec![0u8; n * n];
    for y in 0..n {
        for x in 0..n {
            let v = 200.0 + (32.0 - 200.0) * a[y * n + x];
            let v = v.round();
            seed = (seed * 16807) % 2147483647;
            let noise = (seed as f32 / 2147483647.0 - 0.5) * 9.0;
            let v = (v + noise).round().clamp(0.0, 255.0);
            let d = (x as f32 + 0.5 - mid).hypot(y as f32 + 0.5 - mid);
            let ring = ((d - r0 + 0.5).clamp(0.0, 1.0)) * ((r1 - d + 0.5).clamp(0.0, 1.0));
            out[y * n + x] = (v + (200.0 - v) * ring).round() as u8;
        }
    }
    mips(size, 1, out)
}

fn gradient(x: f32, y: f32, s: f32) -> [u8; 3] {
    let (r0, dr) = (20.0f32, s - 20.0);
    let (qx, qy) = (x - s, y - s * 0.8);
    let dc = s * 0.2;
    let a = dc * dc - dr * dr;
    let bq = qy * dc + r0 * dr;
    let c = qx * qx + qy * qy - r0 * r0;
    let disc = (bq * bq - a * c).max(0.0).sqrt();
    let t = [(bq + disc) / a, (bq - disc) / a]
        .into_iter()
        .filter(|t| r0 + t * dr >= 0.0)
        .fold(f32::MIN, f32::max);
    let t = if t == f32::MIN {
        1.0
    } else {
        t.clamp(0.0, 1.0)
    };
    let stops: [(f32, [f32; 3]); 3] = [
        (0.0, [11.0, 90.0, 60.0]),
        (0.7, [6.0, 63.0, 43.0]),
        (1.0, [2.0, 35.0, 26.0]),
    ];
    let (lo, hi) = if t < 0.7 {
        (stops[0], stops[1])
    } else {
        (stops[1], stops[2])
    };
    let f = (t - lo.0) / (hi.0 - lo.0);
    [0, 1, 2].map(|i| (lo.1[i] + (hi.1[i] - lo.1[i]) * f).round() as u8)
}

fn arc_path(pb: &mut PathBuilder, cx: f32, cy: f32, r: f32, a0: f32, a1: f32, first_move: bool) {
    let n = (((a1 - a0).abs() / TAU) * 64.0).ceil().max(4.0) as usize;
    for i in 0..=n {
        let a = a0 + (a1 - a0) * i as f32 / n as f32;
        let (x, y) = (cx + r * a.cos(), cy + r * a.sin());
        if i == 0 && first_move {
            pb.move_to(x, y);
        } else {
            pb.line_to(x, y);
        }
    }
}

pub fn board_map() -> MipImage {
    let size = BOARD_SIZE;
    let s = size as f32 / 2.0;
    let mut pix = match Pixmap::new(size, size) {
        Some(p) => p,
        None => return mips(size, 4, vec![0; (size * size * 4) as usize]),
    };
    for (i, p) in pix.data_mut().chunks_exact_mut(4).enumerate() {
        let (x, y) = (
            (i as u32 % size) as f32 + 0.5,
            (i as u32 / size) as f32 + 0.5,
        );
        let c = gradient(x, y, s);
        p.copy_from_slice(&[c[0], c[1], c[2], 255]);
    }
    let t = Transform::from_row(s, 0.0, 0.0, -s, s, s);
    let paint = |r, g, b, a| {
        let mut p = Paint::default();
        p.set_color_rgba8(r, g, b, a);
        p.anti_alias = true;
        p
    };
    let stroke = |w: f32| Stroke {
        width: w,
        ..Stroke::default()
    };

    let copper = paint(3, 44, 32, 115);
    for poly in [
        &[
            [-0.2, 0.33],
            [0.12, 0.33],
            [0.12, 0.2],
            [0.02, 0.2],
            [-0.3, -0.4],
            [-0.62, -0.4],
            [-0.62, -0.2],
            [-0.3, -0.2],
            [-0.2, 0.0],
        ][..],
        &[
            [0.12, -0.3],
            [0.62, -0.3],
            [0.62, -0.46],
            [-0.2, -0.62],
            [-0.42, -0.5],
            [-0.3, -0.42],
            [0.12, -0.42],
        ][..],
        &[[0.18, 0.6], [0.5, 0.6], [0.62, 0.34], [0.3, 0.34]][..],
    ] {
        let mut pb = PathBuilder::new();
        for (i, p) in poly.iter().enumerate() {
            if i == 0 {
                pb.move_to(p[0], p[1])
            } else {
                pb.line_to(p[0], p[1])
            }
        }
        pb.close();
        if let Some(path) = pb.finish() {
            pix.fill_path(&path, &copper, tiny_skia::FillRule::Winding, t, None);
        }
    }

    let track = paint(42, 140, 98, 140);
    let dot = paint(0x5d, 0xa4, 0x87, 255);
    let mut seed: u64 = 11;
    let mut rnd = || {
        seed = (seed * 48271) % 2147483647;
        seed as f32 / 2147483647.0
    };
    for _ in 0..46 {
        let a = rnd() * TAU;
        let mut px = a.cos() * (0.25 + rnd() * 0.5);
        let mut py = a.sin() * (0.25 + rnd() * 0.5);
        let mut pb = PathBuilder::new();
        pb.move_to(px, py);
        for _ in 0..3 {
            let dir = (rnd() * 8.0 + 0.5).floor() * PI / 4.0;
            let len = 0.05 + rnd() * 0.16;
            px += dir.cos() * len;
            py += dir.sin() * len;
            pb.line_to(px, py);
        }
        if let Some(path) = pb.finish() {
            pix.stroke_path(&path, &track, &stroke(0.009), t, None);
        }
        let mut pb = PathBuilder::new();
        pb.push_circle(px, py, 0.013);
        if let Some(path) = pb.finish() {
            pix.fill_path(&path, &dot, tiny_skia::FillRule::Winding, t, None);
        }
    }

    let silk = paint(170, 220, 195, 97);
    for [a, b, r] in [
        [-0.22, 0.72, 0.06],
        [0.3, 0.68, 0.05],
        [0.7, 0.34, 0.06],
        [-0.7, 0.33, 0.06],
        [0.72, -0.3, 0.05],
        [-0.42, -0.66, 0.07],
        [0.03, -0.8, 0.06],
    ] {
        let mut pb = PathBuilder::new();
        pb.push_circle(a, b, r);
        if let Some(path) = pb.finish() {
            pix.stroke_path(&path, &silk, &stroke(0.008), t, None);
        }
    }
    for r in [0.66, 0.56] {
        let mut pb = PathBuilder::new();
        arc_path(&mut pb, 0.0, 0.0, r, PI * 1.22, PI * 1.78, true);
        if let Some(path) = pb.finish() {
            pix.stroke_path(&path, &silk, &stroke(0.008), t, None);
        }
    }
    let gold = paint(0xd9, 0xc6, 0x8a, 255);
    for [a, b] in [[-0.28, 0.43], [-0.16, 0.27], [0.55, 0.53], [-0.02, -0.79]] {
        let mut pb = PathBuilder::new();
        pb.push_circle(a, b, 0.045);
        if let Some(path) = pb.finish() {
            pix.fill_path(&path, &gold, tiny_skia::FillRule::Winding, t, None);
        }
    }
    mips(size, 4, pix.data().to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mask_has_a_letter() {
        let c = letter_coverage(256);
        let on = c.iter().filter(|v| **v > 0.5).count();
        assert!(on > 1500 && on < 20000, "{on}");
    }

    #[test]
    fn bump_levels_chain() {
        let m = bump_map();
        assert_eq!(m.levels.len(), 11);
        assert_eq!(m.levels[0].len(), (BUMP_SIZE * BUMP_SIZE) as usize);
        assert_eq!(m.levels[10].len(), 1);
    }

    #[test]
    fn board_is_opaque_green() {
        let m = board_map();
        let px = &m.levels[0][(512 * 1024 + 512) * 4..][..4];
        assert_eq!(px[3], 255);
        assert!(px[1] > px[0]);
    }
}
