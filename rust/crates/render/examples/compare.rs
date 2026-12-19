use image::{GenericImageView, Rgba, RgbaImage};
use std::path::PathBuf;

fn main() {
    let dir = PathBuf::from(
        std::env::args()
            .nth(1)
            .unwrap_or_else(|| "target/tmp/render".into()),
    );
    let crop: Vec<u32> = std::env::var("CROP")
        .ok()
        .map(|v| v.split(',').filter_map(|n| n.parse().ok()).collect())
        .unwrap_or_default();
    let (x0, y0, w, h) = if crop.len() >= 4 {
        (crop[0], crop[1], crop[2], crop[3])
    } else {
        (380u32, 230u32, 520u32, 420u32)
    };
    let zoom = crop.get(4).copied().unwrap_or(1);
    for name in ["rest", "tilt", "flip", "press", "waves", "dial", "asleep"] {
        let (Ok(a), Ok(b)) = (
            image::open(dir.join(format!("ref_{name}.png"))),
            image::open(dir.join(format!("rust_{name}.png"))),
        ) else {
            continue;
        };
        let mut out = RgbaImage::new(w * 3 * zoom, h * zoom);
        let mut sum = 0u64;
        for y in 0..h {
            for x in 0..w {
                let pa = a.get_pixel(x0 + x, y0 + y);
                let pb = b.get_pixel(x0 + x, y0 + y);
                let mut d = [0u8; 4];
                for c in 0..3 {
                    let e = (pa[c] as i32 - pb[c] as i32).unsigned_abs();
                    sum += e as u64;
                    d[c] = (e * 6).min(255) as u8;
                }
                d[3] = 255;
                for zy in 0..zoom {
                    for zx in 0..zoom {
                        out.put_pixel(x * zoom + zx, y * zoom + zy, pa);
                        out.put_pixel((w + x) * zoom + zx, y * zoom + zy, pb);
                        out.put_pixel((2 * w + x) * zoom + zx, y * zoom + zy, Rgba(d));
                    }
                }
            }
        }
        let mean = sum as f64 / (w * h * 3) as f64;
        println!("{name}: mean abs diff {mean:.2} / 255");
        let _ = out.save(dir.join(format!("cmp_{name}.png")));
    }
}
