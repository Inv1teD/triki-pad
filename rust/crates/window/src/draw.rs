use egui::epaint::{Mesh, PathShape, PathStroke, Vertex, WHITE_UV};
use egui::{
    Align2, Color32, FontId, Galley, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2, pos2,
};
use std::sync::Arc;

pub fn rr_points(rect: Rect, r: f32, seg: usize) -> Vec<Pos2> {
    let r = r.min(rect.width() / 2.0).min(rect.height() / 2.0).max(0.0);
    let corners = [
        (pos2(rect.right() - r, rect.top() + r), -90.0f32),
        (pos2(rect.right() - r, rect.bottom() - r), 0.0),
        (pos2(rect.left() + r, rect.bottom() - r), 90.0),
        (pos2(rect.left() + r, rect.top() + r), 180.0),
    ];
    let mut out = Vec::with_capacity(4 * (seg + 1));
    for (c, start) in corners {
        for i in 0..=seg {
            let a = (start + 90.0 * i as f32 / seg as f32).to_radians();
            out.push(c + Vec2::new(a.cos(), a.sin()) * r);
        }
    }
    out
}

fn vertex(pos: Pos2, color: Color32) -> Vertex {
    Vertex {
        pos,
        uv: WHITE_UV,
        color,
    }
}

pub fn grad_fill(
    painter: &Painter,
    rect: Rect,
    r: f32,
    rings: usize,
    color: impl Fn(Pos2) -> Color32,
) {
    let pts = rr_points(rect, r, 6);
    let n = pts.len();
    let c = rect.center();
    let mut mesh = Mesh::default();
    mesh.vertices.push(vertex(c, color(c)));
    for k in 0..rings {
        let s = (k + 1) as f32 / rings as f32;
        for p in &pts {
            let q = c + (*p - c) * s;
            mesh.vertices.push(vertex(q, color(q)));
        }
    }
    for i in 0..n {
        let j = (i + 1) % n;
        mesh.add_triangle(0, 1 + i as u32, 1 + j as u32);
    }
    for k in 1..rings {
        let (a, b) = (1 + (k - 1) * n, 1 + k * n);
        for i in 0..n {
            let j = (i + 1) % n;
            let (a0, a1, b0, b1) = (
                (a + i) as u32,
                (a + j) as u32,
                (b + i) as u32,
                (b + j) as u32,
            );
            mesh.add_triangle(a0, b0, b1);
            mesh.add_triangle(a0, b1, a1);
        }
    }
    painter.add(Shape::mesh(mesh));
}

pub fn v_gradient(painter: &Painter, rect: Rect, r: f32, top: Color32, bottom: Color32) {
    let (t, h) = (rect.top(), rect.height().max(1.0));
    grad_fill(painter, rect, r, 1, |p| {
        top.lerp_to_gamma(bottom, ((p.y - t) / h).clamp(0.0, 1.0))
    });
}

pub fn grad_stroke(
    painter: &Painter,
    rect: Rect,
    r: f32,
    width: f32,
    color: impl Fn(Pos2) -> Color32 + Send + Sync + 'static,
) {
    let pts = rr_points(rect.shrink(width / 2.0), (r - width / 2.0).max(0.0), 6);
    let stroke = PathStroke::new_uv(width, move |_, p| color(p));
    painter.add(Shape::Path(PathShape::closed_line(pts, stroke)));
}

pub fn ring(painter: &Painter, rect: Rect, r: f32, width: f32, color: Color32) {
    painter.rect_stroke(rect, r, Stroke::new(width, color), StrokeKind::Inside);
}

pub fn bezier(x1: f32, y1: f32, x2: f32, y2: f32, t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let curve = |a: f32, b: f32, s: f32| {
        3.0 * a * s * (1.0 - s).powi(2) + 3.0 * b * s * s * (1.0 - s) + s.powi(3)
    };
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for _ in 0..24 {
        let mid = (lo + hi) / 2.0;
        if curve(x1, x2, mid) < t {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    curve(y1, y2, (lo + hi) / 2.0)
}

pub fn clamped(
    painter: &Painter,
    text: &str,
    font: FontId,
    color: Color32,
    width: f32,
    rows: usize,
) -> Arc<Galley> {
    wrapped(painter, text, font, color, width, rows, true)
}

pub fn wrapped(
    painter: &Painter,
    text: &str,
    font: FontId,
    color: Color32,
    width: f32,
    rows: usize,
    anywhere: bool,
) -> Arc<Galley> {
    let mut job = egui::text::LayoutJob::simple(text.to_string(), font, color, width);
    job.wrap.max_rows = rows;
    job.wrap.break_anywhere = anywhere;
    job.wrap.overflow_character = Some('…');
    painter.layout_job(job)
}

pub fn text_width(painter: &Painter, text: &str, font: FontId) -> f32 {
    painter
        .layout_no_wrap(text.to_string(), font, Color32::WHITE)
        .size()
        .x
}

pub fn text_at(
    painter: &Painter,
    pos: Pos2,
    anchor: Align2,
    text: &str,
    font: FontId,
    color: Color32,
) -> Rect {
    painter.text(pos, anchor, text, font, color)
}
