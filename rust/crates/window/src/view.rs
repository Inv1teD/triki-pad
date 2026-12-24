use egui::epaint::Shadow;
use egui::{Align2, Color32, Pos2, Rect, Sense, Ui, Vec2, pos2, vec2};
use serde_json::json;
use triki_render::Device;

use crate::app::{App, Ev};
use crate::draw::{bezier, clamped, grad_fill, grad_stroke, ring, text_at, text_width};
use crate::icons::{paint_glyph, paint_icon, square};
use crate::model::Item;
use crate::theme::{AMBER, BG, DIM, FAINT, INK, LED, bold, lerp, regular, rgba, white};
use crate::widgets::{Pill, badge, hit, kbd_shadow, key_face, led_dot, small_button, switch};

const PAD: f32 = 18.0;
const GAP: f32 = 12.0;
const ROUND: f32 = 16.0;

const AREAS: &[(&str, usize, usize)] = &[
    ("click", 0, 0),
    ("click2", 1, 0),
    ("click3", 2, 0),
    ("hold", 3, 0),
    ("button_held", 4, 0),
    ("rot_left", 0, 1),
    ("rot_right", 4, 1),
    ("rot_left_held", 0, 2),
    ("rot_right_held", 4, 2),
    ("tap", 0, 3),
    ("tap2", 4, 3),
    ("flip_down", 1, 4),
    ("flip_up", 2, 4),
    ("shake", 3, 4),
];

pub fn cell(win: Rect, col: usize, row: usize) -> Rect {
    let w = (win.width() - 2.0 * PAD - 4.0 * GAP) / 5.0;
    let h = (win.height() - 2.0 * PAD - 4.0 * GAP) / 5.0;
    Rect::from_min_size(
        pos2(
            win.left() + PAD + col as f32 * (w + GAP),
            win.top() + PAD + row as f32 * (h + GAP),
        ),
        vec2(w, h),
    )
}

pub fn stage_rect(win: Rect) -> Rect {
    cell(win, 1, 1).union(cell(win, 3, 3))
}

fn radial(
    center: Pos2,
    from: Color32,
    to: Color32,
    reach: f32,
) -> impl Fn(Pos2) -> Color32 + Send + Sync + 'static {
    move |p| lerp(from, to, p.distance(center) / reach)
}

impl App {
    fn fx(&self, base: Rect) -> (Rect, f32) {
        if self.scene.waves.is_empty() {
            return (base, 0.0);
        }
        let d = base.center() - self.stage.center();
        let h = self.scene.waves.height(d.x as f64, d.y as f64) as f32;
        let len = d.length().max(0.001);
        let off = d / len * h * 9.0;
        let rect = Rect::from_center_size(base.center() + off, base.size() * (1.0 + h * 0.035));
        (rect, (h * 1.5).clamp(0.0, 1.0))
    }

    fn tile_base(&self, ui: &Ui, rect: Rect, fill: Color32, center: Pos2) {
        let p = ui.painter();
        p.rect_filled(rect, ROUND, fill);
        grad_stroke(
            p,
            rect,
            ROUND,
            1.0,
            radial(center, white(0.42), white(0.07), 470.0),
        );
    }

    pub fn draw(&mut self, ui: &mut Ui, now: f64) -> Vec<Ev> {
        let win = ui.max_rect();
        let mut ev = Vec::new();
        self.stage = stage_rect(win);
        let center = self.stage.center();
        let radius = (self.stage.height() * 0.4).min(self.stage.width() * 0.25);
        let layout = (win, center, radius);
        if self.scene_layout != Some(layout) {
            self.scene_layout = Some(layout);
            self.scene.resize(win.width(), win.height(), center, radius);
            self.scene.still = 0.0;
            self.running = true;
        }
        ui.painter().add(self.scene.paint_callback(win));

        let fade = self
            .ready_at
            .map(|t| bezier(0.25, 0.1, 0.25, 1.0, ((now - t) / 0.5) as f32))
            .unwrap_or(0.0);
        if fade < 1.0 && self.ready_at.is_some() {
            self.anim.set(true);
        }
        ui.set_opacity(fade);
        if fade <= 0.0 {
            return ev;
        }

        let names: Vec<String> = self.words.gestures.clone();
        for name in &names {
            if let Some(&(_, c, r)) = AREAS.iter().find(|(n, ..)| n == name) {
                self.slot(ui, name, cell(win, c, r), center, now, &mut ev);
            }
        }
        self.link_tile(ui, cell(win, 0, 4), center, &mut ev);
        self.settings_tile(ui, cell(win, 4, 4), center, &mut ev);
        self.stage_widgets(ui, win, &mut ev, now);
        self.toast(ui, win, now);
        self.flush_icons();
        ev
    }

    fn slot(&self, ui: &mut Ui, name: &str, base: Rect, center: Pos2, now: f64, ev: &mut Vec<Ev>) {
        let (rect, lit) = self.fx(base);
        let (resp, hover) = hit(ui, rect, ("slot", name));
        if resp.clicked() {
            ev.push(Ev::OpenPicker(name.to_string()));
        }
        let p = ui.painter();
        let down = name == "button_held" && self.held;
        let fill = if down {
            rgba(Color32::from_rgb(24, 62, 42), 0.75)
        } else {
            lerp(
                rgba(Color32::from_rgb(22, 24, 27), 0.62),
                rgba(Color32::from_rgb(34, 37, 41), 0.78),
                hover,
            )
        };
        self.tile_base(ui, rect, fill, center);

        let since = |key: &str| self.flashes.get(key).map(|f| now - f.t0);
        if let Some(t) = since(name).filter(|t| *t < 0.65) {
            self.anim.set(true);
            let k = (1.0 - bezier(0.2, 0.6, 0.3, 1.0, (t / 0.65) as f32)).max(0.0);
            let (strong, weak) = if self.off.get(name).copied().unwrap_or(false) {
                (white(0.4), white(0.05))
            } else {
                (rgba(LED, 0.75), rgba(LED, 0.1))
            };
            grad_fill(p, rect, ROUND, 3, |q| {
                let c = lerp(strong, weak, q.distance(center) / 620.0);
                c.gamma_multiply(k)
            });
        }

        let inner = rect.shrink(14.0);
        let role = self.role_of(name);
        let problem = self.problems.get(name).filter(|_| role.is_none());
        let item = self.assigned(name).and_then(|v| self.describe(&v));
        let empty = item.is_none() && role.is_none();

        let mut glyph_scale = 1.0;
        let mut glyph_color = DIM;
        if let Some(t) = since(name).filter(|t| *t < 0.5) {
            self.anim.set(true);
            let e = bezier(0.2, 1.5, 0.4, 1.0, (t / 0.5) as f32);
            glyph_scale = 1.22 - 0.22 * e;
            glyph_color = lerp(INK, DIM, e);
        }
        let g = square(
            pos2(inner.left() + 13.0, inner.top() + 13.0),
            26.0 * glyph_scale,
        );
        paint_glyph(ui, name, g, glyph_color);
        let name_x = inner.left() + 36.0;
        let label = self.i18n.gesture(name);
        let galley = crate::draw::wrapped(
            p,
            &label,
            regular(13.0),
            DIM,
            (inner.right() - name_x).max(20.0),
            3,
            false,
        );
        let gp = pos2(name_x, inner.top() + 13.0 - galley.size().y / 2.0);
        p.galley(gp, galley, DIM);

        let mut dy = 0.0;
        if let Some(t) = since(&format!("{name}/bump")).filter(|t| *t < 0.42) {
            self.anim.set(true);
            let ease = |x: f32| bezier(0.0, 0.0, 0.58, 1.0, x);
            let q = (t / 0.42) as f32;
            dy = if q < 0.5 {
                -4.0 * ease(q * 2.0)
            } else {
                -4.0 * (1.0 - ease((q - 0.5) * 2.0))
            };
        }
        let mut opacity = 1.0;
        if !self.config.enabled && !resp.hovered() {
            opacity *= 0.38;
        }
        if role.is_some_and(|r| r.1 == "m_taken") {
            opacity *= 0.45;
        }
        if let Some(start) = self.swap_at {
            let d = base.center() - self.stage.center();
            let delay = f64::from(d.length()) * 0.22 / 1000.0;
            let q = ((now - start - delay) / 0.3) as f32;
            if q < 1.0 {
                self.anim.set(true);
                let e = bezier(0.2, 0.8, 0.3, 1.0, q);
                opacity *= if q < 0.0 { 0.0 } else { e };
                dy += if q < 0.0 { 10.0 } else { 10.0 * (1.0 - e) };
            }
        }

        let bottom = inner.bottom() + dy;
        let width = inner.width();
        let mut sub = ui.new_child(egui::UiBuilder::new().max_rect(rect));
        sub.multiply_opacity(opacity);
        let ui = &sub;
        let p = ui.painter();
        let act_mid = bottom - 23.0;
        if let Some((icon, text)) = role {
            let b = Rect::from_min_size(pos2(inner.left(), bottom - 46.0), Vec2::splat(46.0));
            badge(ui, b, icon, LED, Some(rgba(LED, 0.3)), 13.0);
            let t = self.t(text);
            let g = clamped(p, &t, bold(16.0), INK, width - 58.0, 2);
            p.galley(pos2(b.right() + 12.0, act_mid - g.size().y / 2.0), g, INK);
        } else if let Some(msg) = problem {
            let b = Rect::from_min_size(pos2(inner.left(), bottom - 46.0), Vec2::splat(46.0));
            badge(ui, b, "warning", INK, None, 13.0);
            let g = clamped(p, msg, bold(13.0), AMBER, width - 58.0, 2);
            p.galley(pos2(b.right() + 12.0, act_mid - g.size().y / 2.0), g, AMBER);
        } else if let Some(item) = item {
            self.item_row(ui, &item, inner.left(), bottom, width);
        } else if empty {
            let tint = lerp(FAINT, INK, hover);
            let b = Rect::from_min_size(pos2(inner.left(), bottom - 46.0), Vec2::splat(46.0));
            ring(p, b, 13.0, 1.0, white(0.13));
            paint_icon(ui, "plus", square(b.center(), 24.0), tint);
            text_at(
                p,
                pos2(b.right() + 8.0, act_mid),
                Align2::LEFT_CENTER,
                &self.t("assign"),
                regular(13.0),
                tint,
            );
        }

        let tip = match role {
            Some((_, key)) => self.t(if key == "m_drag" {
                "m_drag_title"
            } else {
                if self.trackpad().is_some() {
                    "trackpad_title"
                } else {
                    "m_note"
                }
            }),
            None => problem.cloned().unwrap_or_default(),
        };
        if !tip.is_empty() {
            resp.on_hover_text(tip);
        }
        if lit > 0.01 {
            grad_stroke(
                ui.painter(),
                rect,
                ROUND,
                1.5,
                radial(
                    center,
                    LED.gamma_multiply(lit),
                    rgba(LED, 0.12).gamma_multiply(lit),
                    560.0,
                ),
            );
        }
    }

    fn item_row(&self, ui: &Ui, item: &Item, left: f32, bottom: f32, width: f32) {
        let p = ui.painter();
        let mid = bottom - 23.0;
        match item {
            Item::Keys(keys) => {
                let font = bold(14.0);
                let widths: Vec<f32> = keys
                    .iter()
                    .map(|k| (text_width(p, k, font.clone()) + 22.0).max(38.0))
                    .collect();
                let (mut rows, mut x, mut count) = (1, 0.0f32, 0);
                let mut places = Vec::new();
                for w in &widths {
                    if count > 0 && x + w > width {
                        rows += 1;
                        x = 0.0;
                        count = 0;
                    }
                    places.push((rows - 1, x));
                    x += w + 5.0;
                    count += 1;
                }
                let total = rows as f32 * 35.0 + (rows - 1) as f32 * 5.0;
                let top = mid - total / 2.0;
                for (i, key) in keys.iter().enumerate() {
                    let (row, x) = places[i];
                    let r = Rect::from_min_size(
                        pos2(left + x, top + row as f32 * 40.0),
                        vec2(widths[i], 35.0),
                    );
                    kbd_shadow(ui, r, 8.0);
                    key_face(ui, r, 8.0, 0.18);
                    text_at(
                        p,
                        r.center() + vec2(0.0, 0.5),
                        Align2::CENTER_CENTER,
                        key,
                        font.clone(),
                        INK,
                    );
                }
            }
            Item::Preset { label, glyph } => {
                let b = Rect::from_min_size(pos2(left, bottom - 46.0), Vec2::splat(46.0));
                badge(ui, b, glyph, INK, None, 13.0);
                let g = clamped(p, label, bold(16.0), INK, width - 58.0, 2);
                p.galley(pos2(b.right() + 12.0, mid - g.size().y / 2.0), g, INK);
            }
            Item::Program { label, target } => {
                let b = Rect::from_min_size(pos2(left, bottom - 46.0), Vec2::splat(46.0));
                self.picture(ui, b, target.as_deref(), 13.0);
                let g = clamped(p, label, bold(16.0), INK, width - 58.0, 2);
                p.galley(pos2(b.right() + 12.0, mid - g.size().y / 2.0), g, INK);
            }
            Item::Link { label, target } => {
                let b = Rect::from_min_size(pos2(left, bottom - 46.0), Vec2::splat(46.0));
                self.picture(ui, b, Some(target), 13.0);
                let g = clamped(p, label, bold(16.0), INK, width - 58.0, 2);
                p.galley(pos2(b.right() + 12.0, mid - g.size().y / 2.0), g, INK);
            }
        }
    }

    pub fn picture(&self, ui: &Ui, rect: Rect, target: Option<&str>, radius: f32) {
        let Some(target) = target else {
            badge(ui, rect, "app", INK, None, radius);
            return;
        };
        match self.icon_texture(target) {
            Some(Some(id)) => {
                ui.painter().image(
                    id,
                    rect,
                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
            Some(None) => {
                let web = crate::model::is_scheme_url(target)
                    && !target.to_lowercase().starts_with("shell:");
                badge(ui, rect, if web { "web" } else { "app" }, INK, None, radius);
            }
            None => {}
        }
    }

    fn link_tile(&self, ui: &Ui, base: Rect, center: Pos2, _ev: &mut Vec<Ev>) {
        let (rect, _) = self.fx(base);
        self.tile_base(ui, rect, rgba(Color32::from_rgb(22, 24, 27), 0.62), center);
        let p = ui.painter();
        let inner = rect.shrink(14.0);
        let Some(link) = self.link.as_ref() else {
            return;
        };
        let toggle = Rect::from_min_size(
            pos2(inner.left(), inner.bottom() - 34.0),
            vec2(inner.width(), 34.0),
        );
        let label = self.t(if link.state == "paused" {
            "connect"
        } else {
            "disconnect"
        });
        let pill = Pill::quiet(&label, Some("power"));
        let resp = pill.draw(ui, toggle, "toggle", 13.0);
        if resp.clicked() {
            _ev.push(Ev::Send(json!({"do": "toggle"})));
        }
        if !link.toggle.is_empty() {
            resp.on_hover_text(&link.toggle);
        }

        let name = if link.name.is_empty() {
            self.t("cap")
        } else {
            link.name.clone()
        };
        let state = self.i18n.state(&link.state);
        let has_battery = link.battery.is_some();
        let block_h = 16.0 + 6.0 + 24.0 + if has_battery { 6.0 + 16.0 } else { 0.0 };
        let region = Rect::from_min_max(inner.min, pos2(inner.max.x, toggle.top() - 10.0));
        let mut y = region.center().y - block_h / 2.0;
        let sw = text_width(p, &state, regular(12.5));
        let total = 8.0 + 7.0 + sw;
        let x0 = region.center().x - total / 2.0;
        let (color, glow, mut alpha) = match link.state.as_str() {
            "connected" => (LED, true, 1.0),
            "searching" | "connecting" => (AMBER, false, 1.0),
            "error" => (AMBER, false, 1.0),
            _ => (FAINT, false, 1.0),
        };
        if matches!(link.state.as_str(), "searching" | "connecting") {
            let t = (ui.input(|i| i.time) / 1.2).fract() as f32;
            alpha = 0.25 + 0.75 * (0.5 + 0.5 * (t * std::f32::consts::TAU).cos());
        }
        led_dot(ui, pos2(x0 + 4.0, y + 8.0), color, glow, alpha);
        text_at(
            p,
            pos2(x0 + 15.0, y + 8.0),
            Align2::LEFT_CENTER,
            &state,
            regular(12.5),
            DIM,
        );
        y += 22.0;
        let g = clamped(p, &name, bold(19.0), INK, region.width(), 1);
        let gw = g.size().x;
        p.galley(
            pos2(region.center().x - gw / 2.0, y + 12.0 - g.size().y / 2.0),
            g,
            INK,
        );
        y += 30.0;
        if let Some(b) = link.battery {
            let w = region.width().min(170.0);
            let left = region.center().x - w / 2.0;
            let bar = Rect::from_min_size(pos2(left, y + 5.0), vec2(w - 9.0 - 34.0, 6.0));
            let low = b < 15;
            p.rect_filled(bar, 3.0, white(0.1));
            let fill = Rect::from_min_size(
                bar.min,
                vec2(bar.width() * (b.clamp(0, 100) as f32 / 100.0), 6.0),
            );
            p.rect_filled(fill, 3.0, if low { AMBER } else { INK });
            text_at(
                p,
                pos2(left + w, y + 8.0),
                Align2::RIGHT_CENTER,
                &format!("{b}%"),
                bold(13.0),
                if low { AMBER } else { INK },
            );
        }
    }

    fn settings_tile(&self, ui: &Ui, base: Rect, center: Pos2, ev: &mut Vec<Ev>) {
        let (rect, _) = self.fx(base);
        self.tile_base(ui, rect, rgba(Color32::from_rgb(22, 24, 27), 0.62), center);
        let p = ui.painter();
        let inner = rect.shrink(14.0);
        let spare = inner.height() - 120.0;
        let gap = if spare >= 12.0 {
            (spare / 4.0).max(4.0)
        } else {
            4.0
        };
        let total = 120.0 + gap * 3.0;
        let mut y = if spare >= 12.0 {
            inner.top() + (inner.height() - total) / 2.0
        } else {
            inner.center().y - total / 2.0
        };
        if spare >= 12.0 {
            let each = spare / 4.0;
            y = inner.top() + each / 2.0;
        }
        let step = if spare >= 12.0 {
            30.0 + spare / 4.0
        } else {
            34.0
        };
        let row = |i: usize| {
            Rect::from_min_size(
                pos2(inner.left(), y + i as f32 * step),
                vec2(inner.width(), 30.0),
            )
        };
        let label = |r: Rect, text: &str| {
            text_at(
                p,
                pos2(r.left(), r.center().y),
                Align2::LEFT_CENTER,
                text,
                regular(13.0),
                INK,
            );
        };

        let r = row(0);
        label(r, &self.t("enabled"));
        let sw = Rect::from_center_size(pos2(r.right() - 20.0, r.center().y), vec2(40.0, 22.0));
        let (row_resp, _) = hit(ui, r, "row-enabled");
        let toggled =
            switch(ui, sw, self.config.enabled, "sw-enabled").clicked() || row_resp.clicked();
        if toggled {
            ev.push(Ev::Send(
                json!({"do": "set", "enabled": !self.config.enabled}),
            ));
        }
        let tip = self.t("enabled_tip");
        row_resp.on_hover_ui(|ui| {
            ui.set_max_width(250.0);
            ui.label(egui::RichText::new(tip).size(12.5));
        });

        let r = row(1);
        label(r, &self.t("reverse"));
        let sw = Rect::from_center_size(pos2(r.right() - 20.0, r.center().y), vec2(40.0, 22.0));
        let (row_resp, _) = hit(ui, r, "row-reverse");
        let toggled =
            switch(ui, sw, self.config.reverse, "sw-reverse").clicked() || row_resp.clicked();
        if toggled {
            ev.push(Ev::Send(
                json!({"do": "set", "reverse": !self.config.reverse}),
            ));
        }

        let r = row(2);
        label(r, &self.t("step"));
        let plus = Rect::from_center_size(pos2(r.right() - 13.0, r.center().y), Vec2::splat(26.0));
        let minus = plus.translate(vec2(-(26.0 + 38.0), 0.0));
        text_at(
            p,
            pos2(minus.right() + 19.0, r.center().y),
            Align2::CENTER_CENTER,
            &format!("{}°", self.config.step),
            bold(13.0),
            INK,
        );
        let step_resp = ui.interact(r, egui::Id::unique("row-step"), Sense::hover());
        if small_button(ui, minus, "−", "less").clicked() {
            ev.push(Ev::Send(
                json!({"do": "set", "step": (self.config.step - 5).clamp(5, 90)}),
            ));
        }
        if small_button(ui, plus, "+", "more").clicked() {
            ev.push(Ev::Send(
                json!({"do": "set", "step": (self.config.step + 5).clamp(5, 90)}),
            ));
        }
        step_resp.on_hover_text(self.t("step_title"));

        let r = row(3);
        label(r, &self.t("lang"));
        let name = self
            .words
            .langs
            .iter()
            .find(|(c, _)| *c == self.i18n.code)
            .map(|(_, n)| n.clone())
            .unwrap_or_else(|| self.i18n.code.clone());
        let nw = text_width(p, &name, bold(12.5));
        let bw = 9.0 + 14.0 + 6.0 + nw + 6.0 + 14.0 + 8.0;
        let b = Rect::from_center_size(pos2(r.right() - bw / 2.0, r.center().y), vec2(bw, 26.0));
        let (resp, h) = hit(ui, b, "lang-button");
        let open = self.lang_menu;
        p.rect_filled(
            b,
            8.0,
            lerp(white(0.08), white(0.15), if open { 1.0 } else { h }),
        );
        paint_icon(
            ui,
            "web",
            Rect::from_center_size(pos2(b.left() + 9.0 + 7.0, b.center().y), Vec2::splat(14.0)),
            DIM,
        );
        text_at(
            p,
            pos2(b.left() + 9.0 + 14.0 + 6.0, b.center().y),
            Align2::LEFT_CENTER,
            &name,
            bold(12.5),
            INK,
        );
        let chev =
            Rect::from_center_size(pos2(b.right() - 8.0 - 7.0, b.center().y), Vec2::splat(14.0));
        let angle = if open { std::f32::consts::PI } else { 0.0 };
        crate::icons::icon("chevron")
            .tint(DIM)
            .rotate(angle, Vec2::splat(0.5))
            .paint_at(ui, chev);
        if resp.clicked() {
            ev.push(Ev::LangMenu(!open));
        }
        ui.data_mut(|d| d.insert_temp(egui::Id::unique("lang-anchor"), b));
    }

    fn stage_widgets(&self, ui: &mut Ui, win: Rect, ev: &mut Vec<Ev>, now: f64) {
        let stage = self.stage;
        let p = ui.painter();
        let asleep = self.link.as_ref().is_none_or(|l| l.state != "connected");

        let max_w = stage.width();
        let mut names: Vec<(String, f32, bool)> = Vec::new();
        for (i, profile) in self.config.profiles.iter().enumerate() {
            let name = if profile.name.is_empty() {
                self.t("profile_main")
            } else {
                profile.name.clone()
            };
            let on = i == self.config.profile;
            let w = text_width(p, &name, if on { bold(13.0) } else { regular(13.0) });
            names.push((name, w, on));
        }
        let can_add = self.config.profiles.len() < self.words.most_profiles;
        let add_w = if can_add { 34.0 } else { 0.0 };
        let fixed: f32 = names
            .iter()
            .map(|(_, _, on)| 26.0 + if *on { 22.0 } else { 0.0 })
            .sum();
        let text_total: f32 = names.iter().map(|n| n.1).sum();
        let gaps = 2.0 * (names.len() as f32 - 1.0 + if can_add { 1.0 } else { 0.0 }).max(0.0);
        let mut over = fixed + text_total + add_w + gaps + 6.0 - max_w;
        let long_total: f32 = names
            .iter()
            .filter(|n| n.0.chars().count() > 8)
            .map(|n| n.1)
            .sum();
        let mut factor = 1.0;
        if over > 0.0 && long_total > 0.0 {
            factor = ((long_total - over) / long_total).clamp(0.1, 1.0);
            over = 0.0;
        }
        let _ = over;
        let widths: Vec<f32> = names
            .iter()
            .map(|(n, w, on)| {
                26.0 + if *on { 22.0 } else { 0.0 }
                    + if n.chars().count() > 8 {
                        w * factor
                    } else {
                        *w
                    }
            })
            .collect();
        let nav_w = widths.iter().sum::<f32>() + add_w + gaps + 6.0;
        let nav = Rect::from_min_size(
            pos2(stage.center().x - nav_w / 2.0, stage.top()),
            vec2(nav_w, 36.0),
        );
        p.rect_filled(nav, 12.0, rgba(Color32::from_rgb(22, 24, 27), 0.72));
        ring(p, nav, 12.0, 1.0, white(0.07));
        let mut x = nav.left() + 3.0;
        for (i, (name, _, on)) in names.iter().enumerate() {
            let r = Rect::from_min_size(pos2(x, nav.top() + 3.0), vec2(widths[i], 30.0));
            let (resp, h) = hit(ui, r, ("profile", i));
            if *on {
                p.rect_filled(r, 9.0, white(0.15));
            } else {
                p.rect_filled(r, 9.0, white(0.07 * h));
            }
            let color = if *on { INK } else { lerp(DIM, INK, h) };
            let text_w = widths[i] - 26.0 - if *on { 22.0 } else { 0.0 };
            let g = clamped(
                p,
                name,
                if *on { bold(13.0) } else { regular(13.0) },
                color,
                text_w + 0.5,
                1,
            );
            p.galley(
                pos2(r.left() + 13.0, r.center().y - g.size().y / 2.0),
                g,
                color,
            );
            if *on {
                let c = pos2(r.right() - 13.0 - 7.0, r.center().y);
                paint_icon(ui, "pencil", square(c, 14.0), lerp(DIM, INK, h));
            }
            let tip = if *on {
                self.t("profile_edit")
            } else {
                name.clone()
            };
            if resp.clicked() {
                if *on {
                    ev.push(Ev::OpenRenamer);
                } else {
                    ev.push(Ev::Send(json!({"do": "profile", "index": i})));
                }
            }
            resp.on_hover_text(tip);
            x += widths[i] + 2.0;
        }
        if can_add {
            let r = Rect::from_min_size(pos2(x, nav.top() + 3.0), vec2(34.0, 30.0));
            let (resp, h) = hit(ui, r, "profile-add");
            p.rect_filled(r, 9.0, white(0.07 * h));
            paint_icon(ui, "plus", square(r.center(), 14.0), lerp(DIM, INK, h));
            if resp.clicked() {
                ev.push(Ev::Adding);
            }
            resp.on_hover_text(self.t("profile_new"));
        }

        let hint_alpha = ui
            .ctx()
            .animate_bool_with_time(egui::Id::unique("hint"), asleep, 0.4);
        if hint_alpha > 0.0 {
            let text = match self.link.as_ref().map(|l| l.state.as_str()) {
                Some("searching") => self.t("wake"),
                Some("error") => self
                    .link
                    .as_ref()
                    .map(|l| l.text.clone())
                    .unwrap_or_default(),
                _ => String::new(),
            };
            text_at(
                p,
                pos2(stage.center().x, stage.bottom() - 14.0),
                Align2::CENTER_BOTTOM,
                &text,
                regular(14.0),
                DIM.gamma_multiply(hint_alpha),
            );
        }

        let show = ui
            .ctx()
            .animate_bool_with_time(egui::Id::unique("stage-buttons"), !asleep, 0.3);
        let compact = win.width() < 1150.0;
        if show > 0.0 && !asleep && self.scene.device == Device::Cap {
            for (id, icon, key, title, right) in [
                ("flip", "flip", "flip", "flip_title", false),
                ("align", "align", "align", "align_title", true),
            ] {
                let label = if compact { String::new() } else { self.t(key) };
                let mut pill = Pill::quiet(&label, Some(icon));
                let w = if compact {
                    34.0
                } else {
                    pill.natural_width(ui, 13.0, 12.0)
                };
                let r = if right {
                    Rect::from_min_size(
                        pos2(stage.right() - 4.0 - w, stage.bottom() - 4.0 - 31.0),
                        vec2(w, 31.0),
                    )
                } else {
                    Rect::from_min_size(
                        pos2(stage.left() + 4.0, stage.bottom() - 4.0 - 31.0),
                        vec2(w, 31.0),
                    )
                };
                let (_, h) = hit(ui, r, ("stage", id));
                let a = (0.75 + 0.25 * h) * show;
                let mut sub = ui.new_child(egui::UiBuilder::new().max_rect(r));
                sub.multiply_opacity(a);
                pill.fill = white(0.07);
                let resp = pill.draw(&sub, r, ("stage", id), 13.0);
                if resp.clicked() {
                    ev.push(if id == "flip" {
                        Ev::Send(json!({"do": "flip"}))
                    } else {
                        Ev::AlignStart
                    });
                }
                resp.on_hover_text(self.t(title));
            }
        }

        if (self.config.mouse || self.trackpad().is_some()) && !asleep {
            self.mouse_bar(ui, ev);
        }
        let _ = now;
        let _ = BG;
    }

    fn mouse_bar(&self, ui: &Ui, ev: &mut Vec<Ev>) {
        let stage = self.stage;
        let p = ui.painter();
        let trackpad = self.trackpad();
        let by = match trackpad {
            Some(true) => "trackpad",
            Some(false) => "",
            None => self.config.mouse_by.as_str(),
        };
        let lead = self.t(if trackpad.is_some() {
            "trackpad"
        } else {
            "mouse"
        });
        let lead_w = 9.0 + 16.0 + 7.0 + text_width(p, &lead, regular(13.0)) + 10.0;
        let options: &[(&str, &str, Option<&str>)] = if trackpad.is_some() {
            &[
                ("", "mouse_off", None),
                ("trackpad", "trackpad_on", Some("trackpad_title")),
            ]
        } else {
            &[
                ("", "mouse_off", None),
                ("tilt", "mouse_tilt", Some("mouse_tilt_title")),
                ("turn", "mouse_turn", Some("mouse_turn_title")),
            ]
        };
        let widths: Vec<f32> = options
            .iter()
            .map(|(k, key, _)| {
                text_width(
                    p,
                    &self.t(key),
                    if *k == by { bold(13.0) } else { regular(13.0) },
                ) + 24.0
            })
            .collect();
        let speed_w = 4.0 + 4.0 + 28.0 + 18.0 + 28.0;
        let total =
            6.0 + lead_w + widths.iter().sum::<f32>() + 2.0 * options.len() as f32 + speed_w;
        let bar = Rect::from_min_size(
            pos2(stage.center().x - total / 2.0, stage.bottom() - 36.0),
            vec2(total, 36.0),
        );
        p.rect_filled(bar, 12.0, rgba(Color32::from_rgb(22, 24, 27), 0.72));
        ring(p, bar, 12.0, 1.0, rgba(LED, 0.35));
        p.add(
            Shadow {
                offset: [0, 0],
                blur: 22,
                spread: 0,
                color: rgba(LED, 0.12),
            }
            .as_shape(bar, 12.0),
        );
        let mut x = bar.left() + 3.0;
        let cy = bar.center().y;
        paint_icon(ui, "mouse", square(pos2(x + 9.0 + 8.0, cy), 16.0), LED);
        text_at(
            p,
            pos2(x + 9.0 + 16.0 + 7.0, cy),
            Align2::LEFT_CENTER,
            &lead,
            regular(13.0),
            DIM,
        );
        x += lead_w;
        for (i, (key, label, tip)) in options.iter().enumerate() {
            let r = Rect::from_min_size(pos2(x, bar.top() + 3.0), vec2(widths[i], 30.0));
            let (resp, h) = hit(ui, r, ("mouse-by", *key));
            let on = *key == by;
            if on {
                p.rect_filled(r, 9.0, rgba(LED, 0.16));
            } else {
                p.rect_filled(r, 9.0, white(0.07 * h));
            }
            let color = if on { LED } else { lerp(DIM, INK, h) };
            text_at(
                p,
                r.center(),
                Align2::CENTER_CENTER,
                &self.t(label),
                if on { bold(13.0) } else { regular(13.0) },
                color,
            );
            if resp.clicked() {
                ev.push(Ev::Send(if trackpad.is_some() {
                    json!({"do": "trackpad", "on": !key.is_empty()})
                } else if key.is_empty() {
                    json!({"do": "set", "mouse": false})
                } else {
                    json!({"do": "set", "mouse": true, "mouse_by": key})
                }));
            }
            if let Some(tip) = tip {
                resp.on_hover_text(self.t(tip));
            }
            x += widths[i] + 2.0;
        }
        x += 4.0;
        p.line_segment(
            [pos2(x, bar.top() + 7.0), pos2(x, bar.bottom() - 7.0)],
            egui::Stroke::new(1.0, white(0.1)),
        );
        x += 5.0;
        for (id, label, by, dx) in [("slower", "−", -1, x), ("faster", "+", 1, x + 28.0 + 18.0)] {
            let r = Rect::from_min_size(pos2(dx, bar.top() + 3.0), vec2(28.0, 30.0));
            let (resp, h) = hit(ui, r, id);
            p.rect_filled(r, 9.0, white(0.07 * h));
            text_at(
                p,
                r.center(),
                Align2::CENTER_CENTER,
                label,
                regular(15.0),
                lerp(DIM, INK, h),
            );
            if resp.clicked() {
                ev.push(Ev::Send(json!({"do": "set", "mouse_speed": (self.config.mouse_speed + by).clamp(1, 10)})));
            }
        }
        text_at(
            p,
            pos2(x + 28.0 + 9.0, cy),
            Align2::CENTER_CENTER,
            &self.config.mouse_speed.to_string(),
            bold(13.0),
            INK,
        );
        let speed_zone = Rect::from_min_size(pos2(x, bar.top()), vec2(74.0, 36.0));
        ui.interact(speed_zone, egui::Id::unique("speed-tip"), Sense::hover())
            .on_hover_text(
                self.i18n
                    .tf("speed", &[&self.config.mouse_speed.to_string()]),
            );
    }

    fn toast(&self, ui: &Ui, win: Rect, now: f64) {
        let Some((text, t0)) = &self.note else { return };
        let age = now - t0;
        if age > 6.4 {
            return;
        }
        let slide = if age < 0.35 {
            1.0 - bezier(0.2, 0.9, 0.3, 1.0, (age / 0.35) as f32)
        } else if age > 6.0 {
            bezier(0.2, 0.9, 0.3, 1.0, ((age - 6.0) / 0.35) as f32)
        } else {
            0.0
        };
        self.anim.set(true);
        let layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("toast"));
        let p = ui.ctx().layer_painter(layer);
        let g = clamped(&p, text, regular(14.0), AMBER, 620.0 - 32.0, 4);
        let size = g.size() + vec2(32.0, 22.0);
        let rect = Rect::from_min_size(
            pos2(
                win.center().x - size.x / 2.0,
                win.bottom() - 26.0 - size.y + slide * 90.0,
            ),
            size,
        );
        p.add(
            Shadow {
                offset: [0, 8],
                blur: 30,
                spread: 0,
                color: Color32::from_black_alpha(128),
            }
            .as_shape(rect, 11.0),
        );
        p.rect_filled(rect, 11.0, Color32::from_rgb(0x2b, 0x24, 0x18));
        p.galley(rect.min + vec2(16.0, 11.0), g, AMBER);
    }
}
