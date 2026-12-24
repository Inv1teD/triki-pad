use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crossbeam_channel::Receiver;
use egui::{Context, Pos2, Rect, TextureHandle};
use glam::DVec3;
use serde_json::{Value, json};
use triki_core::app::{PHONE, TRACKPAD_BY};
use triki_render::{CapScene, Device, Reaction};

use crate::dialogs::{Aligner, Picker, Renamer};
use crate::host::Host;
use crate::i18n::I18n;
use crate::model::{self, Config, Item, LinkState, Words};
use crate::proto::{Feed, Incoming, Sink, spawn_apps, spawn_icons};

pub const FRAME_PROBE: f64 = 0.05;

pub enum Ev {
    Send(Value),
    OpenPicker(String),
    OpenRenamer,
    Adding,
    AlignStart,
    AlignGo,
    AlignCancel,
    LangMenu(bool),
}

pub enum IconState {
    Wait,
    Tex(TextureHandle),
    Missing,
}

pub struct Flash {
    pub t0: f64,
}

pub struct App {
    pub rx: Receiver<Incoming>,
    pub out: Sink,
    pub host: Arc<dyn Host>,
    pub feed: Feed,
    pub busy: Arc<AtomicBool>,

    pub scene: CapScene,
    pub i18n: I18n,
    pub config: Config,
    pub words: Words,
    pub problems: HashMap<String, String>,
    pub link: Option<LinkState>,
    pub ready_at: Option<f64>,
    pub running: bool,
    pub last_step: Option<f64>,
    pub stage: Rect,
    pub scene_layout: Option<(Rect, Pos2, f32)>,

    pub flashes: HashMap<String, Flash>,
    pub off: HashMap<String, bool>,
    pub held: bool,
    pub swap_at: Option<f64>,
    pub note: Option<(String, f64)>,
    pub icons: RefCell<HashMap<String, IconState>>,
    pub wanted: RefCell<Vec<String>>,
    pub apps: Option<Vec<(String, String)>>,
    pub picker: Option<Picker>,
    pub renamer: Option<Renamer>,
    pub trust: Option<String>,
    pub trust_at: Option<f64>,
    pub adding: bool,
    pub aligner: Option<Aligner>,
    pub lang_menu: bool,
    pub lang_sel: usize,
    pub learned: String,
    pub cap_name: String,
    pub closing: bool,
    pub anim: std::cell::Cell<bool>,
    pub shot: Option<std::path::PathBuf>,
    pub shot_frames: u32,
    pub shot_asked: bool,
    pub shot_slot: Arc<std::sync::Mutex<Option<Arc<egui::ColorImage>>>>,
}

impl App {
    pub fn new(
        rx: Receiver<Incoming>,
        out: Sink,
        host: Arc<dyn Host>,
        feed: Feed,
        busy: Arc<AtomicBool>,
    ) -> Self {
        Self {
            rx,
            out,
            host,
            feed,
            busy,
            scene: CapScene::new(),
            i18n: I18n::new("uk"),
            config: Config::default(),
            words: Words::default(),
            problems: HashMap::new(),
            link: None,
            ready_at: None,
            running: false,
            last_step: None,
            stage: Rect::NOTHING,
            scene_layout: None,
            flashes: HashMap::new(),
            off: HashMap::new(),
            held: false,
            swap_at: None,
            note: None,
            icons: RefCell::new(HashMap::new()),
            wanted: RefCell::new(Vec::new()),
            apps: None,
            picker: None,
            renamer: None,
            trust: None,
            trust_at: None,
            adding: false,
            aligner: None,
            lang_menu: false,
            lang_sel: 0,
            learned: String::new(),
            cap_name: String::new(),
            closing: false,
            anim: std::cell::Cell::new(false),
            shot: None,
            shot_frames: 0,
            shot_asked: false,
            shot_slot: Arc::new(std::sync::Mutex::new(None)),
        }
    }

    pub fn send(&self, message: Value) {
        (self.out)(message);
    }

    pub fn t(&self, key: &str) -> String {
        self.i18n.t(key)
    }

    pub fn wake(&mut self, ctx: &Context) {
        self.scene.still = 0.0;
        self.running = true;
        self.busy.store(true, Ordering::Relaxed);
        ctx.request_repaint();
    }

    pub fn assigned(&self, name: &str) -> Option<String> {
        if self.config.switch == name {
            return Some(self.words.next.clone());
        }
        self.config.profiles[self.config.profile]
            .actions
            .get(name)
            .cloned()
    }

    pub fn describe(&self, value: &str) -> Option<Item> {
        if value.is_empty() || value == self.words.nothing {
            return None;
        }
        if !self.words.run.is_empty()
            && let Some(label) = value.strip_prefix(self.words.run.as_str())
        {
            return Some(Item::Program {
                label: label.to_string(),
                target: self.config.apps.get(label).cloned(),
            });
        }
        if model::is_link(value) {
            let clean = value.replace('"', "");
            let label = if model::is_drive_path(&clean) {
                clean.rsplit('\\').next().unwrap_or(&clean).to_string()
            } else {
                let rest = clean
                    .strip_prefix("https://")
                    .or_else(|| clean.strip_prefix("http://"))
                    .or_else(|| clean.strip_prefix("HTTPS://"))
                    .or_else(|| clean.strip_prefix("HTTP://"))
                    .unwrap_or(&clean);
                let rest = rest.strip_prefix("www.").unwrap_or(rest);
                rest.strip_suffix('/').unwrap_or(rest).to_string()
            };
            return Some(Item::Link {
                label,
                target: clean,
            });
        }
        if let Some(glyph) = crate::icons::preset_icon(value) {
            return Some(Item::Preset {
                label: self.i18n.preset(value),
                glyph,
            });
        }
        let keys = value
            .split('+')
            .map(str::trim)
            .filter(|k| !k.is_empty())
            .map(model::key_label)
            .collect();
        Some(Item::Keys(keys))
    }

    pub fn icon_texture(&self, target: &str) -> Option<Option<egui::TextureId>> {
        let mut icons = self.icons.borrow_mut();
        match icons.get(target) {
            Some(IconState::Tex(t)) => Some(Some(t.id())),
            Some(IconState::Missing) => Some(None),
            Some(IconState::Wait) => None,
            None => {
                icons.insert(target.to_string(), IconState::Wait);
                self.wanted.borrow_mut().push(target.to_string());
                None
            }
        }
    }

    pub fn flush_icons(&self) {
        let wanted: Vec<String> = self.wanted.borrow_mut().drain(..).collect();
        if !wanted.is_empty() {
            spawn_icons(self.host.clone(), self.feed.clone(), wanted);
        }
    }

    pub fn show_note(&mut self, text: String, now: f64) {
        self.note = Some((text, now));
    }

    pub fn stop_aligning(&mut self) {
        self.aligner = None;
    }

    pub fn open_renamer(&mut self) {
        let name = self.config.profiles[self.config.profile].name.clone();
        let name = if name.is_empty() {
            self.t("profile_main")
        } else {
            name
        };
        self.renamer = Some(Renamer::new(self.config.profile, name));
    }

    pub fn open_picker(&mut self, name: &str) {
        self.picker = Some(Picker::new(name.to_string()));
        if self.apps.is_none() {
            spawn_apps(self.host.clone(), self.feed.clone());
        }
    }

    pub fn swap_actions(&mut self, now: f64) {
        self.swap_at = Some(now);
    }

    pub fn show_state(&mut self, ctx: &Context, frame: &mut eframe::Frame, s: LinkState) {
        let awake = s.state == "connected";
        if !awake {
            self.scene.motion.reset();
        } else if !self.scene.motion.ready() {
            let key = format!("bias {}", s.name);
            let stored = frame.storage().and_then(|st| st.get_string(&key));
            let bias: [f64; 3] = stored
                .and_then(|t| serde_json::from_str(&t).ok())
                .unwrap_or([0.0; 3]);
            self.scene.motion.bias = DVec3::from_array(bias);
        }
        if awake {
            self.scene.set_device(if s.name == PHONE {
                Device::Phone
            } else {
                Device::Cap
            });
        }
        self.cap_name = s.name.clone();
        self.scene.asleep = !awake;
        self.scene.searching = s.state == "searching" || s.state == "connecting";
        if !awake {
            self.scene.set_pressed(false);
            self.stop_aligning();
        }
        self.link = Some(s);
        self.wake(ctx);
    }

    pub fn show_settings(&mut self, ctx: &Context, message: &Value, now: f64) {
        let old = self.config.clone();
        self.config = Config::from_json(message.get("config").unwrap_or(&Value::Null));
        self.problems = model::problems(message);
        if self.config.lang != self.i18n.code {
            self.i18n.set(&self.config.lang);
        }
        if self.ready_at.is_some()
            && (old.profile != self.config.profile
                || old.profiles.len() > self.config.profiles.len())
        {
            self.swap_actions(now);
        }
        if self.adding {
            self.open_renamer();
        }
        self.adding = false;
        if self.ready_at.is_some()
            && (old.mouse != self.config.mouse
                || (self.config.mouse && old.mouse_by != self.config.mouse_by))
        {
            self.swap_actions(now);
            if self.config.mouse && !old.mouse {
                self.scene.waves.add(0.5);
            }
        }
        self.scene
            .set_sensor(self.config.mount.to_radians(), self.config.up_sign < 0);
        self.scene.set_step(self.config.step as f64);
        self.scene.dial.enabled = self.config.enabled;
        self.wake(ctx);
    }

    pub fn fired(&mut self, ctx: &Context, message: &Value, now: f64) {
        let name = message
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let phase = message
            .get("phase")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let sent = message
            .get("sent")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        if !self.words.gestures.contains(&name) {
            return;
        }
        if name == "button_held" {
            self.held = phase == "down";
        }
        if phase == "up" {
            return;
        }
        self.off.insert(name.clone(), !sent);
        self.flashes.insert(name.clone(), Flash { t0: now });
        if sent {
            self.flashes
                .insert(format!("{name}/bump"), Flash { t0: now });
        }
        if name == "shake" {
            self.scene.waves.add(1.1);
            self.scene.react(Reaction::Shake);
        }
        if name.starts_with("flip") {
            self.scene.waves.add(0.175);
            self.scene.react(Reaction::Flip);
        }
        if name.starts_with("tap") {
            self.scene.react(Reaction::Tap);
        }
        if name.starts_with("rot") {
            self.scene.motion.mark();
        }
        self.wake(ctx);
    }

    pub fn on_frame(&mut self, ctx: &Context, frame: &mut eframe::Frame, f: [f64; 8]) {
        let sign = if self.config.reverse { -1.0 } else { 1.0 };
        let turn = f[7] * sign * std::f64::consts::PI / 180.0;
        self.scene
            .motion
            .push([f[0], f[1], f[2], f[3], f[4], f[5]], turn);
        self.scene.set_pressed(f[6] != 0.0);
        if matches!(self.aligner.as_ref().map(|a| a.step), Some(2)) {
            self.watch_lean(ctx);
        }
        if self.scene.motion.calm > 3.0 && self.learned != self.cap_name {
            self.learned = self.cap_name.clone();
            if let Some(storage) = frame.storage_mut() {
                let b = self.scene.motion.bias;
                storage.set_string(
                    &format!("bias {}", self.cap_name),
                    json!([b.x, b.y, b.z]).to_string(),
                );
            }
        }
        if !self.running && self.scene.stirred() {
            self.wake(ctx);
        }
    }

    pub fn handle(&mut self, ctx: &Context, frame: &mut eframe::Frame, item: Incoming, now: f64) {
        match item {
            Incoming::Frame(f) => self.on_frame(ctx, frame, f),
            Incoming::Message(message) => self.on_message(ctx, frame, message, now),
            Incoming::Apps(list) => {
                self.apps = Some(list);
            }
            Incoming::Icons(list) => {
                let mut icons = self.icons.borrow_mut();
                for (target, image) in list {
                    let state = match image {
                        Some((w, h, rgba))
                            if w > 0 && h > 0 && rgba.len() == (w * h * 4) as usize =>
                        {
                            let image = egui::ColorImage::from_rgba_unmultiplied(
                                [w as usize, h as usize],
                                &rgba,
                            );
                            IconState::Tex(ctx.load_texture(
                                format!("app:{target}"),
                                image,
                                egui::TextureOptions::LINEAR,
                            ))
                        }
                        _ => IconState::Missing,
                    };
                    icons.insert(target, state);
                }
            }
            Incoming::Picked(path) => {
                if let Some(path) = path.filter(|p| !p.is_empty()) {
                    let file = path.rsplit(['\\', '/']).next().unwrap_or(&path);
                    let label = match file.rfind('.') {
                        Some(i) if i > 0 => &file[..i],
                        _ => file,
                    };
                    self.choose(label.to_string(), Some(path));
                }
            }
            Incoming::Eof => {
                self.closing = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    fn on_message(&mut self, ctx: &Context, frame: &mut eframe::Frame, message: Value, now: f64) {
        match message.get("type").and_then(Value::as_str) {
            Some("show") => {
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            }
            Some("hello") => {
                self.words = Words::from_json(&message);
                let lang = message
                    .get("config")
                    .and_then(|c| c.get("lang"))
                    .and_then(Value::as_str)
                    .unwrap_or("uk")
                    .to_string();
                self.i18n.set(&lang);
                self.show_settings(ctx, &message, now);
                self.ready_at = Some(now);
            }
            Some("settings") => self.show_settings(ctx, &message, now),
            Some("trust") => {
                self.trust_at = None;
                self.trust = message
                    .get("code")
                    .and_then(Value::as_str)
                    .map(str::to_string);
                self.wake(ctx);
            }
            Some("state") => self.show_state(ctx, frame, LinkState::from_json(&message)),
            Some("gesture") => self.fired(ctx, &message, now),
            Some("note") => {
                let text = message
                    .get("text")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();
                self.show_note(text, now);
            }
            Some("debug") => self.debug(ctx, &message, now),
            _ => {}
        }
    }

    fn debug(&mut self, ctx: &Context, message: &Value, now: f64) {
        let gesture = message
            .get("gesture")
            .and_then(Value::as_str)
            .unwrap_or("click")
            .to_string();
        match message.get("open").and_then(Value::as_str) {
            Some("picker") => {
                self.open_picker(&gesture);
                if let (Some(p), Some(q)) = (
                    self.picker.as_mut(),
                    message.get("query").and_then(Value::as_str),
                ) {
                    p.query = q.to_string();
                }
            }
            Some("renamer") => self.open_renamer(),
            Some("align1") => self.aligner = Some(Aligner::new(1, now)),
            Some("align2") => self.aligner = Some(Aligner::new(2, now)),
            Some("align3") => {
                let mut a = Aligner::new(3, now);
                a.done_at = Some(now + 100.0);
                self.aligner = Some(a);
            }
            Some("langs") => self.apply(ctx, Ev::LangMenu(true), now),
            _ => {}
        }
        self.wake(ctx);
    }

    pub fn choose(&mut self, value: String, target: Option<String>) {
        let Some(picker) = self.picker.take() else {
            return;
        };
        let mut message = json!({"do": "action", "gesture": picker.gesture, "value": value});
        if let Some(target) = target {
            message["target"] = Value::String(target);
        }
        self.send(message);
    }

    pub fn trackpad(&self) -> Option<bool> {
        self.link.as_ref().and_then(|l| l.trackpad)
    }

    pub fn role_of(&self, name: &str) -> Option<(&'static str, &'static str)> {
        if self.trackpad().is_some() {
            return (name == TRACKPAD_BY).then_some(("mouse", "trackpad"));
        }
        if !self.config.mouse {
            return None;
        }
        let left = match name {
            "click" => Some(("mouse_left", "m_left")),
            "click2" => Some(("mouse_left", "m_double")),
            "click3" => Some(("mouse_left", "m_triple")),
            "hold" => Some(("mouse_right", "m_right")),
            _ => None,
        };
        if left.is_some() {
            return left;
        }
        match (self.config.mouse_by.as_str(), name) {
            ("tilt", "button_held") => Some(("drag", "m_drag")),
            ("tilt", "rot_right") => Some(("scroll_down", "m_scroll_down")),
            ("tilt", "rot_left") => Some(("scroll_up", "m_scroll_up")),
            ("tilt", "rot_right_held" | "rot_left_held") => Some(("scroll_side", "m_scroll_side")),
            ("turn", "button_held") => Some(("mouse", "m_taken")),
            ("turn", "rot_right") => Some(("arrow_right", "m_pointer_right")),
            ("turn", "rot_left") => Some(("arrow_left", "m_pointer_left")),
            ("turn", "rot_right_held") => Some(("arrow_down", "m_pointer_down")),
            ("turn", "rot_left_held") => Some(("arrow_up", "m_pointer_up")),
            _ => None,
        }
    }

    pub fn apply(&mut self, ctx: &Context, ev: Ev, now: f64) {
        match ev {
            Ev::Send(v) => self.send(v),
            Ev::OpenPicker(name) => self.open_picker(&name),
            Ev::OpenRenamer => self.open_renamer(),
            Ev::Adding => {
                self.adding = true;
                self.send(json!({"do": "profile_add"}));
            }
            Ev::AlignStart => self.aligner = Some(Aligner::new(1, now)),
            Ev::AlignCancel => self.stop_aligning(),
            Ev::AlignGo => {
                self.send(json!({"do": "upright"}));
                self.scene.straighten();
                self.aligner = Some(Aligner::new(2, now));
            }
            Ev::LangMenu(open) => {
                self.lang_menu = open;
                if open {
                    self.lang_sel = self
                        .words
                        .langs
                        .iter()
                        .position(|(c, _)| *c == self.i18n.code)
                        .unwrap_or(0);
                }
            }
        }
        self.wake(ctx);
    }
}

impl App {
    pub fn finish(&mut self, ctx: &Context, now: f64) {
        let (focused, minimized) = ctx.input(|i| {
            let v = i.viewport();
            (v.focused.unwrap_or(true), v.minimized.unwrap_or(false))
        });
        let asleep =
            self.link.as_ref().is_none_or(|l| l.state != "connected") || !self.scene.motion.ready();
        if self.anim.get() || (self.running && !asleep) {
            ctx.request_repaint();
        } else if self.running && focused && !minimized {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
        if let Some((_, t0)) = &self.note {
            let left = 6.4 - (now - t0);
            if left > 0.0 {
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(left.min(0.5)));
            } else {
                self.note = None;
            }
        }
        if let Some(path) = self.shot.clone() {
            self.shoot(ctx, path);
        }
        if self.swap_at.is_some_and(|t| now - t > 1.5) {
            self.swap_at = None;
        }
        self.flashes.retain(|_, f| now - f.t0 < 1.0);
    }

    fn shoot(&mut self, ctx: &Context, path: std::path::PathBuf) {
        self.shot_frames += 1;
        let now = ctx.input(|i| i.time);
        let settled = self.ready_at.is_some_and(|t| now - t > 1.5);
        if now > 2.5 && settled && !self.shot_asked {
            self.shot_asked = true;
            let slot = self.shot_slot.clone();
            let callback = egui::ScreenshotCallback::new(move |image| {
                if let Ok(mut s) = slot.lock() {
                    *s = Some(image);
                }
            });
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(callback));
        }
        let image = self.shot_slot.lock().ok().and_then(|mut s| s.take());
        if let Some(image) = image {
            let [w, h] = image.resolution();
            let bytes: Vec<u8> = image.pixels().iter().flat_map(|c| c.to_array()).collect();
            if let Some(buffer) = image::RgbaImage::from_raw(w as u32, h as u32, bytes) {
                let _ = buffer.save(&path);
            }
            self.shot = None;
            self.closing = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        } else {
            ctx.request_repaint();
        }
    }
}
