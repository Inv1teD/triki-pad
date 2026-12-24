use egui::epaint::Shadow;
use egui::{
    Align2, Area, Color32, Context, Event, Id, Key, Modifiers, Order, Pos2, Rect, Response,
    ScrollArea, Sense, TextEdit, Ui, Vec2, pos2, vec2,
};
use serde_json::json;

use crate::app::{App, Ev};
use crate::art;
use crate::draw::{bezier, clamped, ring, text_at, text_width};
use crate::icons::{paint_glyph, paint_icon, square};
use crate::theme::{AMBER, DIM, FAINT, INK, LED, bold, lerp, regular, rgba, white};
use crate::widgets::{Pill, badge_sized, hit};

const DIALOG: Color32 = Color32::from_rgb(0x17, 0x19, 0x1c);

pub struct Picker {
    pub gesture: String,
    pub query: String,
    pub recording: bool,
    pub sel: Option<usize>,
    pub rects: Vec<Rect>,
    pub fresh: bool,
    pub scroll_to: Option<usize>,
    pub opened: Option<f64>,
}

impl Picker {
    pub fn new(gesture: String) -> Self {
        Self {
            gesture,
            query: String::new(),
            recording: false,
            sel: None,
            rects: Vec::new(),
            fresh: true,
            scroll_to: None,
            opened: None,
        }
    }
}

pub struct Renamer {
    pub index: usize,
    pub name: String,
    pub sure: bool,
    pub fresh: bool,
    pub opened: Option<f64>,
}

impl Renamer {
    pub fn new(index: usize, name: String) -> Self {
        Self {
            index,
            name,
            sure: false,
            fresh: true,
            opened: None,
        }
    }
}

pub struct Aligner {
    pub step: u8,
    pub t0: f64,
    pub live: bool,
    pub lifted: bool,
    pub tilt: f32,
    pub meter: f32,
    pub most: f64,
    pub lean: (f64, f64),
    pub done_at: Option<f64>,
}

impl Aligner {
    pub fn new(step: u8, now: f64) -> Self {
        Self {
            step,
            t0: now,
            live: false,
            lifted: false,
            tilt: 0.0,
            meter: 0.0,
            most: 0.0,
            lean: (0.0, 0.0),
            done_at: None,
        }
    }
}

const LIFT: f64 = 0.3;
const TRUST_WAIT: f64 = 0.7;

enum Pick {
    Value(String),
    App(String, String),
}

struct Opt {
    keys: bool,
    item: Option<OptPic>,
    label: String,
    chosen: bool,
    wide: bool,
    pick: Pick,
}

enum OptPic {
    Glyph(&'static str),
    Target(Option<String>),
}

fn key_name(key: Key) -> Option<String> {
    let name = match key {
        Key::Escape => "esc".to_string(),
        Key::ArrowLeft => "left".into(),
        Key::ArrowRight => "right".into(),
        Key::ArrowUp => "up".into(),
        Key::ArrowDown => "down".into(),
        Key::Semicolon | Key::Colon => ";".into(),
        Key::Equals | Key::Plus => "=".into(),
        Key::Comma => ",".into(),
        Key::Minus => "-".into(),
        Key::Period => ".".into(),
        Key::Slash | Key::Questionmark => "/".into(),
        Key::Backtick => "`".into(),
        Key::OpenBracket | Key::OpenCurlyBracket => "[".into(),
        Key::CloseBracket | Key::CloseCurlyBracket => "]".into(),
        Key::Backslash | Key::Pipe => "\\".into(),
        Key::Quote => "'".into(),
        other => other.name().to_lowercase(),
    };
    triki_core::keys::KEY_NAMES
        .contains(&name.as_str())
        .then_some(name)
}

fn record(ctx: &Context) -> Option<String> {
    ctx.input_mut(|i| {
        let mut found = None;
        for event in &i.events {
            if let Event::Key {
                key,
                physical_key,
                pressed: true,
                modifiers,
                ..
            } = event
            {
                let Some(name) = physical_key.and_then(key_name).or_else(|| key_name(*key)) else {
                    continue;
                };
                let held: Vec<&str> = [
                    (modifiers.ctrl, "ctrl"),
                    (modifiers.shift, "shift"),
                    (modifiers.alt, "alt"),
                    (modifiers.mac_cmd, "win"),
                ]
                .iter()
                .filter(|(on, _)| *on)
                .map(|(_, n)| *n)
                .collect();
                if matches!(name.as_str(), "ctrl" | "shift" | "alt" | "win") {
                    continue;
                }
                let mut parts: Vec<String> = held.iter().map(|s| s.to_string()).collect();
                parts.push(name);
                found = Some(parts.join("+"));
            }
        }
        i.events.retain(|e| {
            !matches!(
                e,
                Event::Key { .. } | Event::Text(_) | Event::Copy | Event::Cut | Event::Paste(_)
            )
        });
        found
    })
}

fn backdrop(ctx: &Context, id: &str, alpha: f32) -> Response {
    let screen = ctx.content_rect();
    Area::new(Id::unique(id))
        // egui піднімає натиснутий шар у межах його Order, тож затемнення має бути нижче за вікно.
        .order(Order::Middle)
        .fixed_pos(screen.min)
        .movable(false)
        .show(ctx, |ui| {
            let r = ui.allocate_rect(screen, Sense::click());
            ui.painter()
                .rect_filled(screen, 0.0, rgba(Color32::from_rgb(6, 7, 8), 0.62 * alpha));
            r
        })
        .inner
}

fn frame(ui: &Ui, rect: Rect, radius: f32, alpha: f32) {
    let p = ui.painter();
    p.add(
        Shadow {
            offset: [0, 30],
            blur: 90,
            spread: 0,
            color: Color32::from_black_alpha((178.0 * alpha) as u8),
        }
        .as_shape(rect, radius),
    );
    p.rect_filled(rect, radius, DIALOG);
    ring(p, rect, radius, 1.0, white(0.1));
}

fn field(
    ui: &mut Ui,
    rect: Rect,
    text: &mut String,
    hint: &str,
    id: &str,
    max: Option<usize>,
    pad_left: f32,
) -> Response {
    let focused = ui.memory(|m| m.has_focus(Id::unique(id)));
    let p = ui.painter();
    p.rect_filled(rect, 11.0, Color32::from_rgb(0x0e, 0x10, 0x12));
    if focused {
        ring(p, rect, 11.0, 1.5, LED);
    } else {
        ring(p, rect, 11.0, 1.0, white(0.1));
    }
    let inner = Rect::from_min_max(
        pos2(rect.left() + pad_left, rect.top() + 4.0),
        pos2(rect.right() - 14.0, rect.bottom() - 4.0),
    );
    let mut edit = TextEdit::singleline(text)
        .id(Id::unique(id))
        .font(regular(15.0))
        .text_color(INK)
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::ZERO)
        .align(egui::Align2::LEFT_CENTER)
        .hint_text(
            egui::RichText::new(hint)
                .color(Color32::from_rgb(0x7d, 0x83, 0x8b))
                .size(15.0),
        );
    if let Some(m) = max {
        edit = edit.char_limit(m);
    }
    ui.put(inner, edit)
}

impl App {
    pub fn dialogs(&mut self, ctx: &Context, now: f64) -> Vec<Ev> {
        let mut ev = Vec::new();
        self.picker_ui(ctx, now, &mut ev);
        self.renamer_ui(ctx, now, &mut ev);
        self.aligner_ui(ctx, now, &mut ev);
        self.lang_menu_ui(ctx, &mut ev);
        self.trust_ui(ctx, &mut ev);
        ev
    }

    fn options(&self, picker: &Picker) -> Vec<(String, Vec<Opt>)> {
        let text = picker.query.trim().to_string();
        let low = text.to_lowercase();
        let now = self.assigned(&picker.gesture).unwrap_or_default();
        let fits = |label: &str| {
            label.to_lowercase().contains(&low)
                || self.i18n.preset(label).to_lowercase().contains(&low)
        };
        let mut groups: Vec<(String, Vec<Opt>)> = Vec::new();
        let typed =
            !text.is_empty() && (crate::model::is_link(&text) || crate::model::is_combo(&text));
        if typed {
            let label = match self.describe(&text) {
                Some(crate::model::Item::Link { label, .. }) => self.i18n.tf("open_x", &[&label]),
                Some(crate::model::Item::Keys(k)) => self.i18n.tf("press_x", &[&k.join(" + ")]),
                _ => text.clone(),
            };
            let link = crate::model::is_link(&text);
            groups.push((
                String::new(),
                vec![Opt {
                    keys: !link,
                    item: link.then(|| OptPic::Target(Some(text.replace('"', "")))),
                    label,
                    chosen: false,
                    wide: true,
                    pick: Pick::Value(text.clone()),
                }],
            ));
        }
        let mut actions = Vec::new();
        for (preset, glyph) in crate::icons::PRESET_ICONS {
            if self.words.presets.iter().any(|p| p == preset) && fits(preset) {
                actions.push(Opt {
                    keys: false,
                    item: Some(OptPic::Glyph(glyph)),
                    label: self.i18n.preset(preset),
                    chosen: *preset == now,
                    wide: false,
                    pick: Pick::Value(preset.to_string()),
                });
            }
        }
        groups.push((self.t("g_actions"), actions));
        let apps = self
            .apps
            .iter()
            .flatten()
            .filter(|(label, _)| fits(label))
            .map(|(label, target)| Opt {
                keys: false,
                item: Some(OptPic::Target(Some(target.clone()))),
                label: label.clone(),
                chosen: now == format!("{}{}", self.words.run, label),
                wide: false,
                pick: Pick::App(label.clone(), target.clone()),
            })
            .collect();
        groups.push((self.t("g_apps"), apps));
        let keys = self
            .words
            .presets
            .iter()
            .filter(|p| crate::icons::preset_icon(p).is_none() && fits(p))
            .map(|p| Opt {
                keys: true,
                item: None,
                label: self.i18n.preset(p),
                chosen: *p == now,
                wide: false,
                pick: Pick::Value(p.clone()),
            })
            .collect();
        groups.push((self.t("g_keys"), keys));
        groups.retain(|(_, o)| !o.is_empty());
        groups
    }

    fn picker_ui(&mut self, ctx: &Context, now: f64, ev: &mut Vec<Ev>) {
        let Some(mut picker) = self.picker.take() else {
            return;
        };
        let opened = *picker.opened.get_or_insert(now);
        let alpha = bezier(0.2, 0.9, 0.3, 1.0, ((now - opened) / 0.2) as f32);
        if alpha < 1.0 {
            ctx.request_repaint();
        }
        let mut chosen: Option<(String, Option<String>)> = None;
        let mut close = false;

        if picker.recording
            && let Some(combo) = record(ctx)
        {
            picker.recording = false;
            chosen = Some((combo, None));
        }
        if !picker.recording {
            if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
                close = true;
            }
            let down = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowDown));
            let up = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowUp));
            let tab = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Tab));
            let btab = ctx.input_mut(|i| i.consume_key(Modifiers::SHIFT, Key::Tab));
            let n = picker.rects.len();
            if n > 0 {
                let cur = picker.sel.or(if picker.query.trim().is_empty() {
                    None
                } else {
                    Some(0)
                });
                let next = match (down, up, tab, btab, cur) {
                    (true, _, _, _, None) | (_, _, true, _, None) => Some(0),
                    (_, true, _, _, None) | (_, _, _, true, None) => Some(n - 1),
                    (_, _, true, _, Some(c)) => Some((c + 1) % n),
                    (_, _, _, true, Some(c)) => Some((c + n - 1) % n),
                    (true, _, _, _, Some(c)) => spatial(&picker.rects, c, true),
                    (_, true, _, _, Some(c)) => spatial(&picker.rects, c, false),
                    _ => None,
                };
                if let Some(i) = next {
                    picker.sel = Some(i);
                    picker.scroll_to = Some(i);
                }
            }
        }

        let screen = ctx.content_rect();
        let h = 640.0f32.min(screen.height() - 60.0);
        let rect = Rect::from_center_size(screen.center(), vec2(640.0, h));
        let back = backdrop(ctx, "picker-back", alpha);
        if back.clicked() {
            close = true;
        }
        let groups = self.options(&picker);
        let flat: Vec<&Opt> = groups.iter().flat_map(|(_, o)| o.iter()).collect();
        let title = self.i18n.gesture(&picker.gesture);
        let slide = (1.0 - alpha) * 10.0;
        let rect = rect.translate(vec2(0.0, slide));
        let mut new_rects: Vec<Rect> = Vec::new();
        let mut enter = false;
        let mut file = false;
        let mut clear = false;
        let query_before = picker.query.clone();
        Area::new(Id::unique("picker"))
            .order(Order::Foreground)
            .fixed_pos(rect.min)
            .movable(false)
            .show(ctx, |ui| {
                ui.set_opacity(alpha);
                ui.allocate_rect(rect, Sense::click());
                frame(ui, rect, 20.0, alpha);
                let p = ui.painter().clone();
                let hy = rect.top() + 18.0;
                paint_glyph(
                    ui,
                    &picker.gesture,
                    square(pos2(rect.left() + 22.0 + 14.0, hy + 17.0), 28.0),
                    INK,
                );
                text_at(
                    &p,
                    pos2(rect.left() + 62.0, hy + 17.0),
                    Align2::LEFT_CENTER,
                    &title,
                    bold(18.0),
                    INK,
                );
                let close_btn =
                    Rect::from_min_size(pos2(rect.right() - 18.0 - 34.0, hy), Vec2::splat(34.0));
                let (resp, hv) = hit(ui, close_btn, "picker-close");
                p.rect_filled(close_btn, 9.0, lerp(white(0.07), white(0.14), hv));
                paint_icon(ui, "close", square(close_btn.center(), 16.0), INK);
                if resp.clicked() {
                    close = true;
                }
                let search = Rect::from_min_size(
                    pos2(rect.left() + 18.0, rect.top() + 64.0),
                    vec2(rect.width() - 36.0, 41.0),
                );
                let hint = self.t("search");
                let r = field(
                    ui,
                    search,
                    &mut picker.query,
                    &hint,
                    "picker-query",
                    None,
                    42.0,
                );
                paint_icon(
                    ui,
                    "search",
                    square(
                        pos2(search.left() + 13.0 + 9.0, search.top() + 12.0 + 9.0),
                        18.0,
                    ),
                    DIM,
                );
                if picker.fresh {
                    r.request_focus();
                    picker.fresh = false;
                }
                if r.has_focus() && ui.input(|i| i.key_pressed(Key::Enter)) && !picker.recording {
                    enter = true;
                }

                let ty = search.bottom() + 10.0;
                let mut buttons: Vec<(&str, String, &str)> = vec![
                    (
                        "record",
                        self.t(if picker.recording {
                            "recording"
                        } else {
                            "record"
                        }),
                        "keyboard",
                    ),
                    ("file", self.t("file"), "folder"),
                ];
                if self
                    .assigned(&picker.gesture)
                    .and_then(|v| self.describe(&v))
                    .is_some()
                {
                    buttons.push(("clear", self.t("clear"), "trash"));
                }
                let total_w = rect.width() - 36.0;
                let bw = (total_w - 8.0 * (buttons.len() as f32 - 1.0)) / buttons.len() as f32;
                for (i, (id, label, icon)) in buttons.iter().enumerate() {
                    let r = Rect::from_min_size(
                        pos2(rect.left() + 18.0 + i as f32 * (bw + 8.0), ty),
                        vec2(bw, 36.0),
                    );
                    let mut pill = Pill::quiet(label, Some(icon));
                    pill.radius = 10.0;
                    if *id == "record" && picker.recording {
                        pill.fill = LED;
                        pill.fill_hover = LED;
                        pill.text = Color32::from_rgb(0x04, 0x15, 0x0b);
                        pill.strong = true;
                    }
                    if pill.draw(ui, r, ("picker-tool", *id), 13.0).clicked() {
                        match *id {
                            "record" => picker.recording = !picker.recording,
                            "file" => file = true,
                            _ => clear = true,
                        }
                    }
                }

                let list = Rect::from_min_max(pos2(rect.left(), ty + 36.0 + 12.0), rect.max);
                let cw = (list.width() - 36.0 - 14.0) / 3.0;
                let mut list_ui = ui.new_child(egui::UiBuilder::new().max_rect(list));
                list_ui.set_clip_rect(list.intersect(ui.clip_rect()));
                ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(&mut list_ui, |ui| {
                        let width = list.width();
                        let mut height = 18.0;
                        for (title, opts) in &groups {
                            if !title.is_empty() {
                                height += 14.0 + 13.0 + 9.0;
                            }
                            let mut col = 0;
                            for o in opts {
                                if o.wide {
                                    if col != 0 {
                                        height += 55.0;
                                        col = 0;
                                    }
                                    height += 55.0;
                                } else {
                                    col += 1;
                                    if col == 3 {
                                        height += 55.0;
                                        col = 0;
                                    }
                                }
                            }
                            if col != 0 {
                                height += 55.0;
                            }
                        }
                        if self.apps.is_none() || groups.is_empty() {
                            height += 60.0;
                        }
                        let (area, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
                        let p = ui.painter().clone();
                        let mut y = area.top();
                        let mut index = 0;
                        for (title, opts) in &groups {
                            if !title.is_empty() {
                                y += 14.0;
                                text_at(
                                    &p,
                                    pos2(area.left() + 18.0 + 4.0, y),
                                    Align2::LEFT_TOP,
                                    title,
                                    bold(13.0),
                                    DIM,
                                );
                                y += 13.0 + 9.0;
                            }
                            let mut col = 0;
                            for o in opts {
                                let (x, w) = if o.wide {
                                    if col != 0 {
                                        y += 55.0;
                                        col = 0;
                                    }
                                    (area.left() + 18.0, width - 36.0)
                                } else {
                                    (area.left() + 18.0 + col as f32 * (cw + 7.0), cw)
                                };
                                let r = Rect::from_min_size(pos2(x, y), vec2(w, 48.0));
                                new_rects.push(r);
                                let first = index == 0
                                    && !picker.query.trim().is_empty()
                                    && picker.sel.is_none();
                                let selected = picker.sel == Some(index);
                                let (resp, hv) = hit(ui, r, ("picker-opt", index));
                                if picker.scroll_to == Some(index) {
                                    ui.scroll_to_rect(r.expand(6.0), None);
                                }
                                let lit = if first || selected { 1.0 } else { hv };
                                p.rect_filled(r, 11.0, lerp(white(0.04), white(0.11), lit));
                                if o.chosen {
                                    ring(&p, r, 11.0, 1.5, LED);
                                }
                                let pic = Rect::from_min_size(
                                    pos2(r.left() + 10.0, r.center().y - 15.0),
                                    Vec2::splat(30.0),
                                );
                                if o.keys {
                                    badge_sized(ui, pic, "keyboard", INK, None, 8.0, 18.0);
                                } else if let Some(pc) = &o.item {
                                    match pc {
                                        OptPic::Glyph(g) => {
                                            badge_sized(ui, pic, g, INK, None, 8.0, 18.0)
                                        }
                                        OptPic::Target(t) => {
                                            self.picture_small(ui, pic, t.as_deref())
                                        }
                                    }
                                }
                                let g = clamped(
                                    &p,
                                    &o.label,
                                    regular(13.0),
                                    INK,
                                    w - 10.0 - 30.0 - 10.0 - 10.0,
                                    2,
                                );
                                p.galley(
                                    pos2(pic.right() + 10.0, r.center().y - g.size().y / 2.0),
                                    g,
                                    INK,
                                );
                                if resp.clicked() {
                                    chosen = Some(match &o.pick {
                                        Pick::Value(v) => (v.clone(), None),
                                        Pick::App(l, t) => (l.clone(), Some(t.clone())),
                                    });
                                }
                                index += 1;
                                if o.wide {
                                    y += 55.0;
                                } else {
                                    col += 1;
                                    if col == 3 {
                                        col = 0;
                                        y += 55.0;
                                    }
                                }
                            }
                            if col != 0 {
                                y += 55.0;
                            }
                        }
                        if self.apps.is_none() {
                            text_at(
                                &p,
                                pos2(area.left() + 22.0, y + 20.0),
                                Align2::LEFT_TOP,
                                &self.t("loading"),
                                regular(14.0),
                                DIM,
                            );
                        } else if groups.is_empty() {
                            text_at(
                                &p,
                                pos2(area.left() + 22.0, y + 20.0),
                                Align2::LEFT_TOP,
                                &self.t("none"),
                                regular(14.0),
                                DIM,
                            );
                        }
                    });
            });
        picker.scroll_to = None;
        if picker.query != query_before {
            picker.sel = None;
        }
        picker.rects = new_rects;
        if enter && chosen.is_none() {
            let idx = picker.sel.or(if picker.query.trim().is_empty() {
                None
            } else {
                Some(0)
            });
            if let Some(o) = idx.and_then(|i| flat.get(i)) {
                chosen = Some(match &o.pick {
                    Pick::Value(v) => (v.clone(), None),
                    Pick::App(l, t) => (l.clone(), Some(t.clone())),
                });
            }
        }
        drop(flat);
        drop(groups);
        let wants_apps = self.apps.is_none();
        let _ = wants_apps;
        self.picker = Some(picker);
        if file {
            crate::proto::spawn_pick(self.host.clone(), self.feed.clone());
        }
        if clear {
            let nothing = self.words.nothing.clone();
            self.choose(nothing, None);
        } else if let Some((value, target)) = chosen {
            self.choose(value, target);
        } else if close {
            self.picker = None;
        }
        let _ = ev;
    }

    fn picture_small(&self, ui: &Ui, rect: Rect, target: Option<&str>) {
        self.picture(ui, rect, target, 8.0);
    }

    fn trust_ui(&mut self, ctx: &Context, ev: &mut Vec<Ev>) {
        let Some(code) = self.trust.clone() else {
            return;
        };
        let screen = ctx.content_rect();
        let rect = Rect::from_center_size(screen.center(), vec2(440.0, 264.0));
        backdrop(ctx, "trust-back", 1.0);
        let now = ctx.input(|i| i.time);
        let armed = now - *self.trust_at.get_or_insert(now) > TRUST_WAIT;
        let mut answer = ctx
            .input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
            .then_some(false);
        Area::new(Id::unique("trust"))
            .order(Order::Foreground)
            .fixed_pos(rect.min)
            .movable(false)
            .show(ctx, |ui| {
                ui.allocate_rect(rect, Sense::click());
                frame(ui, rect, 20.0, 1.0);
                let p = ui.painter().clone();
                let left = rect.left() + 22.0;
                let title = pos2(left, rect.top() + 22.0);
                text_at(
                    &p,
                    title,
                    Align2::LEFT_TOP,
                    &self.t("trust_title"),
                    bold(18.0),
                    INK,
                );
                let g = crate::draw::wrapped(
                    &p,
                    &self.t("trust_text"),
                    regular(13.5),
                    DIM,
                    rect.width() - 44.0,
                    3,
                    false,
                );
                p.galley(pos2(left, rect.top() + 54.0), g, DIM);
                text_at(
                    &p,
                    pos2(rect.center().x, rect.top() + 154.0),
                    Align2::CENTER_CENTER,
                    &format!("{} {}", &code[..code.len() / 2], &code[code.len() / 2..]),
                    bold(38.0),
                    LED,
                );
                let size = vec2((rect.width() - 52.0) / 2.0, 38.0);
                let no = Rect::from_min_size(pos2(left, rect.bottom() - 60.0), size);
                let yes = no.translate(vec2(size.x + 8.0, 0.0));
                let label = self.t("trust_no");
                let mut pill = Pill::quiet(&label, None);
                pill.radius = 10.0;
                if pill.draw(ui, no, "trust-no", 13.0).clicked() {
                    answer = Some(false);
                }
                let label = self.t("trust_yes");
                let mut pill = Pill::quiet(&label, None);
                pill.fill = INK;
                pill.fill_hover = Color32::WHITE;
                pill.text = Color32::from_rgb(0x11, 0x13, 0x15);
                pill.strong = true;
                pill.radius = 10.0;
                if pill.draw(ui, yes, "trust-yes", 13.0).clicked() && armed {
                    answer = Some(true);
                }
            });
        if let Some(on) = answer {
            self.trust = None;
            ev.push(Ev::Send(json!({"do": "trust", "on": on, "code": code})));
        }
    }

    fn renamer_ui(&mut self, ctx: &Context, now: f64, ev: &mut Vec<Ev>) {
        let Some(mut r) = self.renamer.take() else {
            return;
        };
        let opened = *r.opened.get_or_insert(now);
        let alpha = bezier(0.2, 0.9, 0.3, 1.0, ((now - opened) / 0.2) as f32);
        if alpha < 1.0 {
            ctx.request_repaint();
        }
        let mut close = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        let screen = ctx.content_rect();
        let can_delete = self.config.profiles.len() >= 2;
        let rect = Rect::from_center_size(
            screen.center(),
            vec2(
                400.0,
                22.0 + 24.0 + 14.0 + 41.0 + 4.0 + 10.0 + 36.0 + 10.0 + 12.0,
            ),
        )
        .translate(vec2(0.0, (1.0 - alpha) * 10.0));
        if backdrop(ctx, "renamer-back", alpha).clicked() {
            close = true;
        }
        let mut submit = false;
        let mut delete = false;
        let title = self.t("profile_name");
        let done = self.t("profile_done");
        let del = self.t(if r.sure {
            "profile_sure"
        } else {
            "profile_delete"
        });
        Area::new(Id::unique("renamer"))
            .order(Order::Foreground)
            .fixed_pos(rect.min)
            .movable(false)
            .show(ctx, |ui| {
                ui.set_opacity(alpha);
                ui.allocate_rect(rect, Sense::click());
                frame(ui, rect, 20.0, alpha);
                let p = ui.painter().clone();
                text_at(
                    &p,
                    pos2(rect.left() + 22.0, rect.top() + 22.0),
                    Align2::LEFT_TOP,
                    &title,
                    bold(18.0),
                    INK,
                );
                let input = Rect::from_min_size(
                    pos2(rect.left() + 22.0, rect.top() + 22.0 + 24.0 + 14.0),
                    vec2(rect.width() - 44.0, 41.0),
                );
                let resp = field(ui, input, &mut r.name, "", "renamer-name", Some(20), 14.0);
                if r.fresh {
                    resp.request_focus();
                    if let Some(mut state) =
                        egui::TextEdit::load_state(ui.ctx(), Id::unique("renamer-name"))
                    {
                        state
                            .cursor
                            .set_char_range(Some(egui::text::CCursorRange::two(
                                egui::text::CCursor::new(0),
                                egui::text::CCursor::new(r.name.chars().count()),
                            )));
                        state.store(ui.ctx(), Id::unique("renamer-name"));
                    }
                    r.fresh = false;
                }
                if resp.has_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    submit = true;
                }
                let ty = input.bottom() + 4.0 + 10.0;
                let total = rect.width() - 44.0;
                let (mw, dw) = if can_delete {
                    ((total - 8.0) / 2.0, (total - 8.0) / 2.0)
                } else {
                    (total, 0.0)
                };
                let main = Rect::from_min_size(pos2(rect.left() + 22.0, ty), vec2(mw, 36.0));
                let mut pill = Pill::quiet(&done, None);
                pill.fill = INK;
                pill.fill_hover = Color32::WHITE;
                pill.text = Color32::from_rgb(0x11, 0x13, 0x15);
                pill.strong = true;
                pill.radius = 10.0;
                if pill.draw(ui, main, "renamer-done", 13.0).clicked() {
                    submit = true;
                }
                if can_delete {
                    let b = Rect::from_min_size(pos2(main.right() + 8.0, ty), vec2(dw, 36.0));
                    let mut pill = Pill::quiet(&del, Some("trash"));
                    pill.radius = 10.0;
                    if r.sure {
                        pill.fill = AMBER;
                        pill.fill_hover = AMBER;
                        pill.text = Color32::from_rgb(0x1d, 0x14, 0x05);
                        pill.strong = true;
                    }
                    if pill.draw(ui, b, "renamer-delete", 13.0).clicked() {
                        if r.sure {
                            delete = true;
                        } else {
                            r.sure = true;
                        }
                    }
                }
            });
        if submit && !r.name.trim().is_empty() {
            self.send(json!({"do": "profile_name", "index": r.index, "name": r.name}));
            close = true;
        }
        if delete {
            self.send(json!({"do": "profile_delete", "index": r.index}));
            close = true;
        }
        if !close {
            self.renamer = Some(r);
        }
        let _ = ev;
    }

    pub fn watch_lean(&mut self, ctx: &Context) {
        let up = self.scene.motion.up();
        let tilt = up.x.hypot(up.y);
        let Some(a) = self.aligner.as_mut() else {
            return;
        };
        if tilt > a.most {
            a.most = tilt;
            a.lean = (up.x, up.y);
        }
        a.live = tilt > 0.04 || a.most > LIFT;
        a.tilt = (-tilt.min(1.0).asin()) as f32;
        a.meter = (a.most / LIFT).min(1.0) as f32;
        if a.most > LIFT && !a.lifted {
            a.lifted = true;
        }
        if a.most > LIFT && tilt < 0.12 {
            let mount = a.lean.1.atan2(a.lean.0) + std::f64::consts::FRAC_PI_2;
            a.step = 3;
            a.done_at = Some(ctx.input(|i| i.time));
            a.live = false;
            self.scene.mount = mount;
            self.scene.straighten();
            let sent = self.scene.mirror(self.scene.mount).to_degrees();
            self.send(json!({"do": "set", "mount": sent}));
            self.scene.waves.add(0.8);
            self.wake(ctx);
        }
        ctx.request_repaint();
    }

    fn aligner_ui(&mut self, ctx: &Context, now: f64, ev: &mut Vec<Ev>) {
        let Some(a) = self.aligner.as_ref() else {
            return;
        };
        let (step, t0, live, lifted, tilt, meter, done_at) =
            (a.step, a.t0, a.live, a.lifted, a.tilt, a.meter, a.done_at);
        if step == 3 && done_at.is_some_and(|d| now - d > 1.6) {
            self.aligner = None;
            return;
        }
        ctx.request_repaint();
        let screen = ctx.content_rect();
        let rect = Rect::from_min_size(
            pos2(screen.center().x - 310.0, screen.top() + 16.0),
            vec2(620.0, 228.0),
        );
        let title = self.t(&format!("a{step}_title"));
        let body = if step == 2 && lifted {
            self.t("a2_back")
        } else {
            self.t(&format!("a{step}_text"))
        };
        let main_label = if step == 1 {
            self.t("a1_go")
        } else {
            self.t("a2_wait")
        };
        let cancel = self.t("cancel");
        let screen_label = self.t("screen").to_uppercase();
        let you_label = self.t("you").to_uppercase();
        let age = (now - t0) as f32;
        let mut go = false;
        let mut stop = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        if step == 1 && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter)) {
            go = true;
        }
        Area::new(Id::unique("aligner"))
            .order(Order::Foreground)
            .fixed_pos(rect.min)
            .movable(false)
            .show(ctx, |ui| {
                ui.allocate_rect(rect, Sense::click());
                frame(ui, rect, 20.0, 1.0);
                let p = ui.painter().clone();
                let art_rect = Rect::from_min_size(
                    pos2(rect.left() + 10.0, rect.top() + 14.0),
                    vec2(210.0, 200.0),
                );
                let label_font = bold(12.0);
                let spaced = |s: &str| {
                    s.chars()
                        .map(|c| c.to_string())
                        .collect::<Vec<_>>()
                        .join("\u{200a}")
                };
                match step {
                    1 => {
                        let k = 210.0 / 244.0;
                        let size = vec2(244.0, 192.0) * k;
                        let origin = pos2(art_rect.left(), art_rect.center().y - size.y / 2.0);
                        let at =
                            |dx: f32, dy: f32| Rect::from_min_size(origin + vec2(dx, dy) * k, size);
                        art::layer("top_base").paint_at(ui, at(0.0, 0.0));
                        text_at(
                            &p,
                            origin + vec2(122.0, 35.0) * k,
                            Align2::CENTER_CENTER,
                            &spaced(&screen_label),
                            label_font.clone(),
                            DIM,
                        );
                        let t = age / 0.7;
                        let e = bezier(0.3, 1.35, 0.5, 1.0, t);
                        let shade_t = bezier(0.0, 0.0, 0.58, 1.0, t);
                        let (cx, cy, rx, ry, h) = art::TOP_CAP;
                        let shade_c = origin + vec2(cx, cy + h + 4.0) * k;
                        let _ = (rx, ry);
                        art::layer("top_shade")
                            .tint(Color32::WHITE.gamma_multiply(shade_t))
                            .paint_at(ui, scale_about(at(0.0, 0.0), shade_c, 0.6 + 0.4 * shade_t));
                        art::layer("top_cap")
                            .tint(Color32::WHITE.gamma_multiply((t / 0.4).clamp(0.0, 1.0)))
                            .paint_at(ui, at(0.0, -26.0 * (1.0 - e).max(-1.0)));
                        let nudge = {
                            let u = ((age - 0.7) / 1.6).rem_euclid(1.0);
                            if age < 0.7 {
                                0.0
                            } else if u < 0.5 {
                                5.0 * bezier(0.42, 0.0, 0.58, 1.0, u * 2.0)
                            } else {
                                5.0 * (1.0 - bezier(0.42, 0.0, 0.58, 1.0, (u - 0.5) * 2.0))
                            }
                        };
                        art::layer("top_arrow").paint_at(ui, at(0.0, nudge));
                        text_at(
                            &p,
                            origin + vec2(122.0, 189.0) * k,
                            Align2::CENTER_CENTER,
                            &spaced(&you_label),
                            label_font.clone(),
                            DIM,
                        );
                    }
                    2 => {
                        let k = 210.0 / 244.0;
                        let size = vec2(244.0, 140.0) * k;
                        let origin = pos2(art_rect.left(), art_rect.center().y - size.y / 2.0);
                        let full = Rect::from_min_size(origin, size);
                        art::layer("side_base").paint_at(ui, full);
                        text_at(
                            &p,
                            origin + vec2(35.0 - 12.0, 14.0) * k,
                            Align2::CENTER_CENTER,
                            &spaced(&screen_label),
                            label_font.clone(),
                            DIM,
                        );
                        text_at(
                            &p,
                            origin + vec2(230.0 - 12.0, 30.0) * k,
                            Align2::CENTER_CENTER,
                            &spaced(&you_label),
                            label_font.clone(),
                            DIM,
                        );
                        let angle = if live {
                            tilt
                        } else {
                            let u = (age / 2.6).rem_euclid(1.0);
                            let ease = |x: f32| bezier(0.45, 0.0, 0.3, 1.0, x);
                            let deg = if u < 0.18 {
                                0.0
                            } else if u < 0.45 {
                                -24.0 * ease((u - 0.18) / 0.27)
                            } else if u < 0.62 {
                                -24.0
                            } else if u < 0.9 {
                                -24.0 * (1.0 - ease((u - 0.62) / 0.28))
                            } else {
                                0.0
                            };
                            deg.to_radians()
                        };
                        let origin_frac = vec2((95.0 - 12.0) / 244.0, 120.0 / 140.0);
                        art::layer("side_lift")
                            .rotate(angle, origin_frac)
                            .paint_at(ui, full);
                        art::layer("side_arrow")
                            .tint(Color32::WHITE.gamma_multiply(if live { 0.25 } else { 1.0 }))
                            .paint_at(ui, full);
                    }
                    _ => {
                        let k = 210.0 / 260.0;
                        let size = vec2(260.0, 150.0) * k;
                        let r = Rect::from_min_size(
                            pos2(art_rect.left(), art_rect.center().y - size.y / 2.0),
                            size,
                        );
                        art::layer("done").paint_at(ui, r);
                    }
                }

                let x = rect.left() + 10.0 + 210.0 + 6.0;
                let w = rect.width() - (x - rect.left()) - 20.0;
                let mut y = rect.top() + 14.0 + 7.0;
                let lit = LED;
                for i in 0..2 {
                    let on = i == 0 || step >= 2;
                    let d = Rect::from_min_size(pos2(x + i as f32 * 28.0, y), vec2(22.0, 4.0));
                    p.rect_filled(d, 2.0, if on { lit } else { white(0.14) });
                }
                y += 4.0 + 10.0;
                let g = clamped(
                    &p,
                    &title,
                    bold(20.0),
                    if step == 3 { LED } else { INK },
                    w,
                    1,
                );
                let gh = g.size().y;
                p.galley(pos2(x, y), g, INK);
                y += gh.max(26.0) + 6.0;
                let mut job = egui::text::LayoutJob::simple(
                    body.clone(),
                    regular(14.0),
                    if lifted && step == 2 { LED } else { DIM },
                    w,
                );
                for s in &mut job.sections {
                    s.format.line_height = Some(20.3);
                }
                let g = p.layout_job(job);
                let gh = g.size().y;
                p.galley(pos2(x, y), g, DIM);
                y += gh + 12.0;
                if step == 2 {
                    let bar = Rect::from_min_size(pos2(x, y), vec2(w, 6.0));
                    p.rect_filled(bar, 3.0, white(0.1));
                    let fill = Rect::from_min_size(bar.min, vec2(w * meter, 6.0));
                    p.rect_filled(fill, 3.0, if lifted { LED } else { INK });
                    y += 6.0 + 4.0;
                }
                if step != 3 {
                    y += 8.0;
                    let bw = (w - 8.0) / 2.0;
                    let c = Rect::from_min_size(pos2(x, y), vec2(bw, 36.0));
                    let mut pill = Pill::quiet(&cancel, None);
                    pill.radius = 10.0;
                    if pill.draw(ui, c, "align-cancel", 13.0).clicked() {
                        stop = true;
                    }
                    let m = Rect::from_min_size(pos2(x + bw + 8.0, y), vec2(bw, 36.0));
                    let mut pill = Pill::quiet(&main_label, None);
                    pill.radius = 10.0;
                    if step == 1 {
                        pill.fill = INK;
                        pill.fill_hover = Color32::WHITE;
                        pill.text = Color32::from_rgb(0x11, 0x13, 0x15);
                        pill.strong = true;
                        ring(&p, m.expand(2.0), 11.0, 2.0, LED);
                        if pill.draw(ui, m, "align-main", 13.0).clicked() {
                            go = true;
                        }
                    } else {
                        pill.fill = white(0.07);
                        pill.fill_hover = white(0.07);
                        pill.text = DIM;
                        pill.draw(ui, m, "align-main", 13.0);
                    }
                }
            });
        if stop {
            ev.push(Ev::AlignCancel);
        } else if go && step == 1 {
            ev.push(Ev::AlignGo);
        }
        let _ = text_width;
        let _ = FAINT;
    }

    fn lang_menu_ui(&mut self, ctx: &Context, ev: &mut Vec<Ev>) {
        if !self.lang_menu {
            return;
        }
        let Some(anchor) = ctx.data(|d| d.get_temp::<Rect>(Id::unique("lang-anchor"))) else {
            return;
        };
        let langs = self.words.langs.clone();
        let current = self.i18n.code.clone();
        let item_h = 32.0;
        let font = regular(13.0);
        let width = langs
            .iter()
            .map(|(_, n)| {
                ctx.fonts_mut(|f| {
                    f.layout_no_wrap(n.clone(), font.clone(), Color32::WHITE)
                        .size()
                        .x
                }) + 20.0
                    + 12.0
                    + 16.0
            })
            .fold(160.0f32, f32::max);
        let size = vec2(width + 10.0, langs.len() as f32 * item_h + 10.0);
        let rect = Rect::from_min_size(
            pos2(anchor.right() - size.x, anchor.top() - 6.0 - size.y),
            size,
        );
        let mut esc = false;
        let mut pick: Option<String> = None;
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            esc = true;
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowDown)) {
            self.lang_sel = (self.lang_sel + 1).min(langs.len().saturating_sub(1));
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowUp)) {
            self.lang_sel = self.lang_sel.saturating_sub(1);
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter))
            && let Some((c, _)) = langs.get(self.lang_sel)
        {
            pick = Some(c.clone());
        }
        let sel = self.lang_sel;
        Area::new(Id::unique("lang-menu"))
            .order(Order::Foreground)
            .fixed_pos(rect.min)
            .movable(false)
            .show(ctx, |ui| {
                ui.allocate_rect(rect, Sense::click());
                let p = ui.painter().clone();
                p.add(
                    Shadow {
                        offset: [0, 16],
                        blur: 40,
                        spread: 0,
                        color: Color32::from_black_alpha(153),
                    }
                    .as_shape(rect, 12.0),
                );
                p.rect_filled(rect, 12.0, Color32::from_rgb(0x1d, 0x20, 0x24));
                ring(&p, rect, 12.0, 1.0, white(0.1));
                for (i, (code, name)) in langs.iter().enumerate() {
                    let r = Rect::from_min_size(
                        pos2(rect.left() + 5.0, rect.top() + 5.0 + i as f32 * item_h),
                        vec2(size.x - 10.0, item_h),
                    );
                    let (resp, hv) = hit(ui, r, ("lang-item", i));
                    if resp.hovered() || i == sel {
                        p.rect_filled(r, 8.0, white(0.08 * if i == sel { 1.0 } else { hv }));
                    }
                    text_at(
                        &p,
                        pos2(r.left() + 10.0, r.center().y),
                        Align2::LEFT_CENTER,
                        name,
                        font.clone(),
                        INK,
                    );
                    if *code == current {
                        paint_icon(
                            ui,
                            "check",
                            square(pos2(r.right() - 10.0 - 8.0, r.center().y), 16.0),
                            LED,
                        );
                    }
                    if resp.clicked() {
                        pick = Some(code.clone());
                    }
                }
            });
        let outside = ctx.input(|i| i.pointer.any_pressed())
            && ctx
                .input(|i| i.pointer.interact_pos())
                .is_some_and(|p: Pos2| !rect.contains(p) && !anchor.contains(p));
        if let Some(code) = pick {
            ev.push(Ev::LangMenu(false));
            if code != current {
                ev.push(Ev::Send(json!({"do": "set", "lang": code})));
            }
        } else if esc || outside {
            ev.push(Ev::LangMenu(false));
        }
    }
}

fn spatial(rects: &[Rect], cur: usize, down: bool) -> Option<usize> {
    let c = rects.get(cur)?.center();
    let mut best: Option<(f32, f32, usize)> = None;
    for (i, r) in rects.iter().enumerate() {
        let d = r.center().y - c.y;
        if (down && d > 5.0) || (!down && d < -5.0) {
            let key = (d.abs(), (r.center().x - c.x).abs(), i);
            if best.is_none_or(|b| (key.0, key.1) < (b.0, b.1)) {
                best = Some(key);
            }
        }
    }
    best.map(|b| b.2).or(Some(cur))
}

fn scale_about(rect: Rect, about: Pos2, k: f32) -> Rect {
    Rect::from_min_max(
        about + (rect.min - about) * k,
        about + (rect.max - about) * k,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;

    #[test]
    fn dialog_stays_above_the_backdrop_after_a_click_outside() {
        let mut harness = Harness::builder()
            .with_size(vec2(800.0, 600.0))
            .build_ui_state(
                |ui, open: &mut bool| {
                    if !*open {
                        return;
                    }
                    let ctx = ui.ctx().clone();
                    if backdrop(&ctx, "test-back", 1.0).clicked() {
                        *open = false;
                    }
                    Area::new(Id::unique("test-dialog"))
                        .order(Order::Foreground)
                        .fixed_pos(pos2(300.0, 200.0))
                        .movable(false)
                        .show(&ctx, |ui| ui.allocate_space(vec2(200.0, 200.0)));
                },
                true,
            );
        let dialog = egui::LayerId::new(Order::Foreground, Id::unique("test-dialog"));
        let top = |h: &Harness<bool>| h.ctx.layer_id_at(pos2(400.0, 300.0));
        harness.run();
        assert_eq!(top(&harness), Some(dialog));

        harness.hover_at(pos2(50.0, 50.0));
        for pressed in [true, false] {
            harness.event(egui::Event::PointerButton {
                pos: pos2(50.0, 50.0),
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            });
            harness.run();
        }
        assert!(!*harness.state(), "a click outside closes the dialog");

        *harness.state_mut() = true;
        harness.run();
        assert_eq!(top(&harness), Some(dialog));
    }
}
