use egui::epaint::Shadow;
use egui::{Align2, Color32, CursorIcon, Id, Pos2, Rect, Response, Sense, Ui, Vec2, pos2, vec2};

use crate::draw::{ring, text_at, v_gradient};
use crate::icons::paint_icon;
use crate::theme::{self, DIM, INK, LED, bold, regular, white};

pub fn hit(ui: &Ui, rect: Rect, id: impl std::hash::Hash + std::fmt::Debug) -> (Response, f32) {
    let resp = ui.interact(rect, Id::unique(id), Sense::click());
    let hover = ui
        .ctx()
        .animate_bool_with_time(resp.id.with("hover"), resp.hovered(), 0.15);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    (resp, hover)
}

pub struct Pill<'a> {
    pub label: &'a str,
    pub icon: Option<&'a str>,
    pub fill: Color32,
    pub fill_hover: Color32,
    pub text: Color32,
    pub strong: bool,
    pub radius: f32,
}

impl<'a> Pill<'a> {
    pub fn quiet(label: &'a str, icon: Option<&'a str>) -> Self {
        Self {
            label,
            icon,
            fill: white(0.07),
            fill_hover: white(0.14),
            text: INK,
            strong: false,
            radius: 9.0,
        }
    }

    pub fn natural_width(&self, ui: &Ui, size: f32, pad: f32) -> f32 {
        let font = if self.strong {
            bold(size)
        } else {
            regular(size)
        };
        let tw = if self.label.is_empty() {
            0.0
        } else {
            crate::draw::text_width(ui.painter(), self.label, font)
        };
        let iw = if self.icon.is_some() { 16.0 } else { 0.0 };
        let gap = if self.icon.is_some() && !self.label.is_empty() {
            8.0
        } else {
            0.0
        };
        pad * 2.0 + iw + gap + tw
    }

    pub fn draw(
        &self,
        ui: &Ui,
        rect: Rect,
        id: impl std::hash::Hash + std::fmt::Debug,
        size: f32,
    ) -> Response {
        let (resp, h) = hit(ui, rect, id);
        let p = ui.painter();
        p.rect_filled(
            rect,
            self.radius,
            theme::lerp(self.fill, self.fill_hover, h),
        );
        let font = if self.strong {
            bold(size)
        } else {
            regular(size)
        };
        let tw = if self.label.is_empty() {
            0.0
        } else {
            crate::draw::text_width(p, self.label, font.clone())
        };
        let iw = if self.icon.is_some() { 16.0 } else { 0.0 };
        let gap = if self.icon.is_some() && !self.label.is_empty() {
            8.0
        } else {
            0.0
        };
        let total = iw + gap + tw;
        let mut x = rect.center().x - total / 2.0;
        let cy = rect.center().y;
        if let Some(icon) = self.icon {
            paint_icon(
                ui,
                icon,
                Rect::from_center_size(pos2(x + 8.0, cy), Vec2::splat(16.0)),
                self.text,
            );
            x += iw + gap;
        }
        if tw > 0.0 {
            text_at(
                p,
                pos2(x, cy),
                Align2::LEFT_CENTER,
                self.label,
                font,
                self.text,
            );
        }
        resp
    }
}

pub fn kbd_shadow(ui: &Ui, rect: Rect, r: f32) {
    let p = ui.painter();
    p.add(
        Shadow {
            offset: [0, 3],
            blur: 6,
            spread: 0,
            color: Color32::from_black_alpha(115),
        }
        .as_shape(rect, r),
    );
    p.rect_filled(
        rect.translate(vec2(0.0, 2.0)),
        r,
        Color32::from_rgb(0x11, 0x13, 0x15),
    );
}

pub fn key_face(ui: &Ui, rect: Rect, r: f32, hi: f32) {
    let p = ui.painter();
    v_gradient(
        p,
        rect,
        r,
        Color32::from_rgb(0x3a, 0x3e, 0x44),
        Color32::from_rgb(0x24, 0x27, 0x2b),
    );
    p.line_segment(
        [
            pos2(rect.left() + r * 0.8, rect.top() + 0.5),
            pos2(rect.right() - r * 0.8, rect.top() + 0.5),
        ],
        egui::Stroke::new(1.0, white(hi)),
    );
}

pub fn badge(ui: &Ui, rect: Rect, icon: &str, tint: Color32, ring_color: Option<Color32>, r: f32) {
    let size = if rect.width() > 40.0 { 24.0 } else { 18.0 };
    badge_sized(ui, rect, icon, tint, ring_color, r, size);
}

pub fn badge_sized(
    ui: &Ui,
    rect: Rect,
    icon: &str,
    tint: Color32,
    ring_color: Option<Color32>,
    r: f32,
    size: f32,
) {
    let p = ui.painter();
    p.add(
        Shadow {
            offset: [0, 2],
            blur: 5,
            spread: 0,
            color: Color32::from_black_alpha(102),
        }
        .as_shape(rect, r),
    );
    key_face(ui, rect, r, 0.16);
    if let Some(c) = ring_color {
        ring(p, rect, r, 1.0, c);
    }
    paint_icon(
        ui,
        icon,
        Rect::from_center_size(rect.center(), Vec2::splat(size)),
        tint,
    );
}

pub fn switch(
    ui: &Ui,
    rect: Rect,
    on: bool,
    id: impl std::hash::Hash + std::fmt::Debug,
) -> Response {
    let (resp, _) = hit(ui, rect, id);
    let t = ui
        .ctx()
        .animate_bool_with_time(resp.id.with("on"), on, 0.22);
    let p = ui.painter();
    p.rect_filled(rect, 11.0, theme::lerp(white(0.12), INK, t));
    ring(p, rect, 11.0, 1.0, white(0.18 * (1.0 - t)));
    let x = rect.left() + 4.0 + 7.0 + 18.0 * t;
    p.circle_filled(
        pos2(x, rect.center().y),
        7.0,
        theme::lerp(DIM, Color32::from_rgb(0x16, 0x18, 0x1b), t),
    );
    resp
}

pub fn small_button(
    ui: &Ui,
    rect: Rect,
    label: &str,
    id: impl std::hash::Hash + std::fmt::Debug,
) -> Response {
    let (resp, h) = hit(ui, rect, id);
    ui.painter()
        .rect_filled(rect, 8.0, theme::lerp(white(0.08), white(0.17), h));
    text_at(
        ui.painter(),
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        regular(15.0),
        INK,
    );
    resp
}

pub fn led_dot(ui: &Ui, center: Pos2, color: Color32, glow: bool, alpha: f32) {
    let p = ui.painter();
    if glow {
        p.circle_filled(center, 11.0, super::theme::rgba(LED, 0.07 * alpha));
        p.circle_filled(center, 7.0, super::theme::rgba(LED, 0.14 * alpha));
    }
    p.circle_filled(center, 4.0, color.gamma_multiply(alpha));
}
