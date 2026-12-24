use crate::actions::{Action, CHOOSE, MOUSE, NEXT, NOTHING, RUN, Sender, parse, presets};
use crate::config::{self, Kind};
use crate::gestures::{Frame, GESTURES, Recognizer, is_gesture};
use crate::lang::{self, tr};
use crate::mouse::{MODES, Pointer, TAKEN, is_button, is_taken};
use crate::trackpad::{Touch, Trackpad};
use crate::trust::{Phone, Verdict};
use indexmap::IndexMap;
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::PathBuf;

pub const MOST_PROFILES: usize = 6;
pub const LONGEST_NAME: usize = 20;
pub const PHONE: &str = "iPhone";
const PHONES: &str = "phones.json";
const PHONES_VERSION: &str = "v2";
pub const TRACKPAD_BY: &str = "click2";
const BUTTON_ONLY: &[&str] = &["click", "click2", "click3", "hold"];

pub enum Inbox {
    Frame(Frame),
    Touch(Touch),
    Phone(Phone),
    Missed,
    Status(String, String),
    Window(Value),
    Next,
    Control,
    Mouse,
    Toggle,
    Show,
    Note(String),
    Quit,
}

pub trait LinkControl: Send {
    fn paused(&self) -> bool;
    fn set_paused(&self, paused: bool);
    fn name(&self) -> String;
    fn set_trackpad(&self, _on: bool) {}
    fn judge(&self, _key: &str, _verdict: Verdict) {}
    fn close(&self) {}
}

pub trait TrayView: Send {
    fn show(
        &mut self,
        connected: bool,
        battery: Option<u8>,
        details: &str,
        toggle: &str,
        profile: &str,
    );
    fn close(&mut self) {}
}

pub trait WindowPort: Send {
    fn show(&mut self);
    fn send(&mut self, message: Value);
    fn frame(&mut self, frame: &Frame, angle: f64);
    fn close(&mut self);
}

#[derive(Clone, Debug, PartialEq)]
pub enum Mapped {
    Switch,
    MouseToggle,
    Act(Action),
}

pub struct App {
    path: PathBuf,
    config: Value,
    inbox: crossbeam_channel::Sender<Inbox>,
    keys: HashMap<String, Mapped>,
    problems: IndexMap<String, String>,
    state: (String, String),
    last_z: f64,
    recognizer: Recognizer,
    sender: Sender,
    pointer: Pointer,
    trackpad: Trackpad,
    touching: bool,
    phone: Option<Phone>,
    phones: Vec<String>,
    asking: bool,
    link: Box<dyn LinkControl>,
    tray: Option<Box<dyn TrayView>>,
    window: Option<Box<dyn WindowPort>>,
    record: Option<std::fs::File>,
    frames: u64,
}

fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

fn coerce(kind: Kind, v: &Value) -> Option<Value> {
    match kind {
        Kind::Bool => Some(Value::Bool(truthy(v))),
        Kind::Int => match v {
            Value::Number(n) if !n.is_f64() => Some(Value::Number(n.clone())),
            Value::Number(n) => {
                let f = n.as_f64()?;
                f.is_finite().then(|| json!(f.trunc() as i64))
            }
            Value::Bool(b) => Some(json!(*b as i64)),
            Value::String(s) => s.trim().parse::<i64>().ok().map(|n| json!(n)),
            _ => None,
        },
        Kind::Float => match v {
            Value::Number(n) => serde_json::Number::from_f64(n.as_f64()?).map(Value::Number),
            Value::Bool(b) => serde_json::Number::from_f64(*b as i64 as f64).map(Value::Number),
            Value::String(s) => {
                serde_json::Number::from_f64(s.trim().parse::<f64>().ok()?).map(Value::Number)
            }
            _ => None,
        },
        Kind::Str => Some(Value::String(match v {
            Value::String(s) => s.clone(),
            Value::Null => "None".into(),
            Value::Bool(true) => "True".into(),
            Value::Bool(false) => "False".into(),
            other => other.to_string(),
        })),
        _ => None,
    }
}

fn py_eq(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        (Value::Bool(x), Value::Number(y)) | (Value::Number(y), Value::Bool(x)) => {
            y.as_f64() == Some(*x as i64 as f64)
        }
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(p, q)| py_eq(p, q))
        }
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| py_eq(v, w)))
        }
        _ => a == b,
    }
}

impl App {
    pub fn new(
        path: impl Into<PathBuf>,
        inbox: crossbeam_channel::Sender<Inbox>,
        link: Box<dyn LinkControl>,
        sender: Sender,
        pointer: Pointer,
        tray: Option<Box<dyn TrayView>>,
        window: Option<Box<dyn WindowPort>>,
    ) -> App {
        let path = path.into();
        let record = std::env::var_os("TRIKI_RECORD").and_then(|p| {
            std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(p)
                .ok()
        });
        let mut app = App {
            config: config::load(&path),
            inbox,
            keys: HashMap::new(),
            problems: IndexMap::new(),
            state: ("searching".into(), String::new()),
            last_z: 1.0,
            recognizer: Recognizer::new(),
            sender,
            pointer,
            trackpad: Trackpad::none(),
            touching: false,
            phone: None,
            phones: std::fs::read_to_string(path.with_file_name(PHONES))
                .ok()
                .and_then(|t| serde_json::from_str::<HashMap<String, Vec<String>>>(&t).ok())
                .and_then(|mut all| all.remove(PHONES_VERSION))
                .unwrap_or_default(),
            path,
            asking: false,
            link,
            tray,
            window,
            record,
            frames: 0,
        };
        app.apply();
        app
    }

    pub fn with_trackpad(mut self, trackpad: Trackpad) -> App {
        self.trackpad = trackpad;
        self.apply();
        self
    }

    pub fn touching(&self) -> bool {
        self.touching
    }

    pub fn config(&self) -> &Value {
        &self.config
    }

    pub fn keys(&self) -> &HashMap<String, Mapped> {
        &self.keys
    }

    pub fn problems(&self) -> &IndexMap<String, String> {
        &self.problems
    }

    pub fn recognizer(&self) -> &Recognizer {
        &self.recognizer
    }

    pub fn pointer(&self) -> &Pointer {
        &self.pointer
    }

    pub fn sender(&self) -> &Sender {
        &self.sender
    }

    pub fn link(&self) -> &dyn LinkControl {
        self.link.as_ref()
    }

    pub fn run(mut self, rx: crossbeam_channel::Receiver<Inbox>) {
        while let Ok(msg) = rx.recv() {
            if !self.handle(msg) {
                break;
            }
        }
        if let Some(t) = &mut self.tray {
            t.close();
        }
        if let Some(w) = &mut self.window {
            w.close();
        }
        self.link.close();
        self.sender.close();
        self.pointer.close();
    }

    pub fn handle(&mut self, msg: Inbox) -> bool {
        match msg {
            Inbox::Frame(f) => self.on_frame(&f),
            Inbox::Touch(Touch::Request { on }) => self.set_touching(on),
            Inbox::Touch(touch) => {
                if self.touching {
                    self.trackpad.push(touch);
                }
            }
            Inbox::Phone(phone) => {
                if self.phones.contains(&phone.key) {
                    self.link.judge(&phone.key, Verdict::Allowed);
                } else {
                    self.link.judge(&phone.key, Verdict::Unknown);
                    self.phone = Some(phone);
                    self.ask(true);
                }
            }
            Inbox::Missed => self.trackpad.release(),
            Inbox::Status(state, details) => self.on_status(&state, &details),
            Inbox::Window(m) => self.on_window(&m),
            Inbox::Next => self.next_profile(),
            Inbox::Control => {
                let on = !self.flag("enabled");
                self.config["enabled"] = json!(on);
                self.changed();
                self.tell(json!({"type": "note", "text": tr(match (on, self.on_phone()) { (true, _) => "control_on", (_, true) => "control_off_phone", _ => "control_off" }, &[])}));
            }
            Inbox::Mouse if self.on_phone() => self.set_touching(!self.touching),
            Inbox::Mouse => {
                let on = !self.flag("mouse");
                self.config["mouse"] = json!(on);
                self.changed();
            }
            Inbox::Toggle => self.toggle(),
            Inbox::Show => {
                if let Some(w) = &mut self.window {
                    w.show();
                }
            }
            Inbox::Note(text) => self.tell(json!({"type": "note", "text": text})),
            Inbox::Quit => return false,
        }
        true
    }

    fn flag(&self, key: &str) -> bool {
        self.config.get(key).is_some_and(truthy)
    }

    fn int(&self, key: &str) -> i64 {
        let v = &self.config[key];
        v.as_i64()
            .or_else(|| v.as_f64().map(|f| f as i64))
            .unwrap_or(0)
    }

    fn float(&self, key: &str) -> f64 {
        self.config[key].as_f64().unwrap_or(0.0)
    }

    fn text(&self, key: &str) -> String {
        self.config[key].as_str().unwrap_or("").to_string()
    }

    fn profile_index(&self) -> usize {
        let count = self.config["profiles"]
            .as_array()
            .map_or(1, Vec::len)
            .max(1) as i64;
        self.int("profile").clamp(0, count - 1) as usize
    }

    fn profile_count(&self) -> usize {
        self.config["profiles"].as_array().map_or(0, Vec::len)
    }

    fn profile_mut(&mut self) -> Option<&mut Value> {
        let i = self.profile_index();
        self.config["profiles"].get_mut(i)
    }

    fn set_touching(&mut self, on: bool) {
        let on = on && self.on_phone() && self.flag("enabled");
        self.link.set_trackpad(on);
        if on == self.touching {
            return;
        }
        self.touching = on;
        self.trackpad.release();
        self.recognizer.reset();
        self.sender.release_all();
        self.show_state();
    }

    fn ask(&mut self, on: bool) {
        if !on && !self.asking {
            return;
        }
        let code = self.phone.as_ref().filter(|_| on).map(|p| p.code.clone());
        self.asking = code.is_some();
        if self.asking
            && let Some(w) = &mut self.window
        {
            w.show();
        }
        self.tell(json!({"type": "trust", "code": code}));
    }

    fn answer(&mut self, yes: bool, code: &str) {
        if !self.asking || self.phone.as_ref().is_none_or(|p| p.code != code) {
            return;
        }
        self.ask(false);
        let Some(phone) = self.phone.take() else {
            return;
        };
        let verdict = if yes {
            Verdict::Allowed
        } else {
            Verdict::Refused
        };
        self.link.judge(&phone.key, verdict);
        if yes {
            self.phones.push(phone.key);
            let path = self.path.with_file_name(PHONES);
            let text = json!({PHONES_VERSION: self.phones}).to_string();
            let saved = path
                .parent()
                .map_or(Ok(()), std::fs::create_dir_all)
                .and_then(|()| std::fs::write(&path, text));
            if let Err(e) = saved {
                self.tell(json!({"type": "note", "text": tr("no_save", &[&e.to_string()])}));
            }
        }
    }

    fn on_phone(&self) -> bool {
        self.state.0 == "connected" && self.link.name() == PHONE
    }

    fn tell(&mut self, message: Value) {
        if let Some(w) = &mut self.window {
            w.send(message);
        }
    }

    fn post(&self, msg: Inbox) {
        let _ = self.inbox.send(msg);
    }

    pub fn on_frame(&mut self, frame: &Frame) {
        self.last_z = frame.accel[2];
        if self.touching {
            if let Some(w) = &mut self.window {
                w.frame(frame, 0.0);
            }
            return;
        }
        let phone = self.on_phone();
        let mouse = !self.pointer.mode().is_empty();
        let mut mapped: HashSet<String> = if mouse {
            self.keys
                .keys()
                .filter(|k| !is_taken(k))
                .cloned()
                .chain(["rot_right_held".to_string(), "rot_left_held".to_string()])
                .collect()
        } else {
            self.keys.keys().cloned().collect()
        };
        if phone {
            mapped.insert(TRACKPAD_BY.into());
        }
        let mut events = self.recognizer.update(frame, &mapped);
        if mouse {
            events.retain(|e| !is_button(&e.0));
            events.extend(self.pointer.update(frame, self.recognizer.rate));
        }
        let angle = self.recognizer.angle;
        if let Some(w) = &mut self.window {
            w.frame(frame, angle);
        }
        if let Some(file) = &mut self.record {
            self.frames += 1;
            let mut parts = vec![self.frames.to_string()];
            parts.extend(frame.gyro.iter().map(|v| format!("{v:.1}")));
            parts.extend(frame.accel.iter().map(|v| format!("{v:.3}")));
            parts.push((frame.button as i32).to_string());
            parts.extend(events.iter().map(|(n, p)| format!("{n}:{p}")));
            let _ = writeln!(file, "{}", parts.join(" "));
        }
        for (name, phase) in events {
            if name == "control" {
                self.post(Inbox::Control);
                continue;
            }
            if phone && name == TRACKPAD_BY {
                let sent = self.flag("enabled");
                self.tell(json!({"type": "gesture", "name": name, "phase": phase, "sent": sent}));
                self.set_touching(true);
                break;
            }
            if mouse && is_taken(&name) {
                self.tell(json!({"type": "gesture", "name": name, "phase": phase, "sent": true}));
                continue;
            }
            let mapped = self.keys.get(&name).cloned();
            let sent = mapped.is_some() && self.flag("enabled");
            match mapped {
                Some(Mapped::Switch) if sent => {
                    if phase != "up" {
                        self.post(Inbox::Next);
                    }
                }
                Some(Mapped::MouseToggle) if sent => {
                    if phase != "up" {
                        self.post(Inbox::Mouse);
                    }
                }
                Some(Mapped::Act(action)) if sent => self.sender.send(&action, &phase),
                _ => {}
            }
            self.tell(json!({"type": "gesture", "name": name, "phase": phase, "sent": sent}));
        }
    }

    pub fn on_status(&mut self, state: &str, details: &str) {
        if state != "connected" {
            self.recognizer.reset();
            self.sender.release_all();
            self.pointer.release();
            self.set_touching(false);
            self.ask(false);
            self.phone = None;
        }
        self.state = (state.to_string(), details.to_string());
        if state == "connected" {
            self.recall_cap();
            self.apply();
        }
        self.show_state();
    }

    fn on_window(&mut self, message: &Value) {
        let Some(action) = message.get("do").and_then(Value::as_str) else {
            return;
        };
        match action {
            "ready" => {
                let mut hello = Map::new();
                hello.insert("type".into(), json!("hello"));
                let gestures: Map<String, Value> = GESTURES
                    .iter()
                    .map(|(k, v)| (k.to_string(), json!(v)))
                    .collect();
                hello.insert("gestures".into(), Value::Object(gestures));
                hello.insert("nothing".into(), json!(NOTHING));
                hello.insert("run".into(), json!(RUN));
                hello.insert("next".into(), json!(NEXT));
                hello.insert("mouse".into(), json!(MOUSE));
                let mut taken: Vec<&str> = TAKEN.to_vec();
                taken.sort_unstable();
                hello.insert("mouse_taken".into(), json!(taken));
                hello.insert("most_profiles".into(), json!(MOST_PROFILES));
                hello.insert("langs".into(), json!(lang::names()));
                let names: Vec<&str> = presets()
                    .keys()
                    .copied()
                    .filter(|p| *p != NOTHING && *p != CHOOSE)
                    .collect();
                hello.insert("presets".into(), json!(names));
                hello.insert("config".into(), self.config.clone());
                hello.insert("problems".into(), json!(self.problems));
                self.tell(Value::Object(hello));
                self.show_state();
                if self.asking {
                    self.ask(true);
                }
            }
            "toggle" => self.toggle(),
            "trackpad" => self.set_touching(message.get("on").is_some_and(truthy)),
            "trust" => {
                let code = message.get("code").and_then(Value::as_str).unwrap_or("");
                self.answer(message.get("on").is_some_and(truthy), code);
            }
            "action" => {
                let gesture = message.get("gesture").and_then(Value::as_str);
                let value = message.get("value").and_then(Value::as_str);
                if let (Some(g), Some(v)) = (gesture, value)
                    && is_gesture(g)
                {
                    let target = message
                        .get("target")
                        .and_then(Value::as_str)
                        .map(str::to_string);
                    self.assign(g, v, target);
                }
            }
            "profile" | "profile_add" | "profile_name" | "profile_delete" => {
                self.edit_profiles(action, message)
            }
            "set" => {
                let defaults = config::defaults();
                for key in [
                    "enabled",
                    "reverse",
                    "step",
                    "mount",
                    "lang",
                    "mouse",
                    "mouse_by",
                    "mouse_speed",
                ] {
                    let Some(v) = message.get(key) else { continue };
                    if let Some(value) = coerce(config::kind(&defaults[key]), v) {
                        self.config[key] = value;
                    }
                }
                if !lang::has(&self.text("lang")) {
                    self.config["lang"] = defaults["lang"].clone();
                }
                if !MODES.contains(&self.text("mouse_by").as_str()) {
                    self.config["mouse_by"] = defaults["mouse_by"].clone();
                }
                self.changed();
            }
            "upright" | "flip" => {
                let z = if action == "upright" {
                    self.last_z
                } else {
                    -(self.int("up_sign") as f64)
                };
                self.config["up_sign"] = json!(if z >= 0.0 { 1 } else { -1 });
                self.recognizer.reset();
                self.sender.release_all();
                self.changed();
            }
            _ => {}
        }
    }

    fn assign(&mut self, gesture: &str, value: &str, target: Option<String>) {
        if value == NEXT {
            self.config["switch"] = json!(gesture);
        } else {
            let mut value = value.to_string();
            if let Some(target) = target.filter(|t| !t.is_empty()) {
                self.config["apps"][value.as_str()] = json!(target);
                value = format!("{RUN}{value}");
            }
            if self.text("switch") == gesture {
                self.config["switch"] = json!("");
            }
            let value = value.trim();
            let value = if value.is_empty() { NOTHING } else { value };
            if let Some(profile) = self.profile_mut() {
                profile["actions"][gesture] = json!(value);
            }
        }
        self.changed();
    }

    fn next_profile(&mut self) {
        let count = self.profile_count();
        if count <= 1 {
            self.tell(json!({"type": "note", "text": tr("one_profile", &[])}));
            return;
        }
        self.config["profile"] = json!((self.profile_index() + 1) % count);
        self.changed();
    }

    fn edit_profiles(&mut self, action: &str, message: &Value) {
        let count = self.profile_count() as i64;
        let index = match message.get("index") {
            None => Some(self.profile_index() as i64),
            Some(v) => v.as_i64(),
        };
        if action == "profile_add" {
            if count as usize >= MOST_PROFILES {
                return;
            }
            let names: HashSet<String> = self.config["profiles"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|p| p["name"].as_str().map(str::to_string))
                .collect();
            let number = (count + 1..99)
                .find(|n| !names.contains(&tr("profile_n", &[&n.to_string()])))
                .unwrap_or(99);
            let name = tr("profile_n", &[&number.to_string()]);
            if let Some(list) = self.config["profiles"].as_array_mut() {
                list.push(json!({"name": name, "actions": {}}));
            }
            self.config["profile"] = json!(count);
        } else {
            let Some(index) = index.filter(|i| (0..count).contains(i)) else {
                return;
            };
            let i = index as usize;
            if action == "profile" {
                self.config["profile"] = json!(index);
            } else if action == "profile_name" {
                let raw = message.get("name").and_then(Value::as_str).unwrap_or("");
                let joined = raw.split_whitespace().collect::<Vec<_>>().join(" ");
                let name: String = joined.chars().take(LONGEST_NAME).collect();
                if !name.is_empty() {
                    self.config["profiles"][i]["name"] = json!(name);
                }
            } else if count > 1 {
                if let Some(list) = self.config["profiles"].as_array_mut() {
                    list.remove(i);
                }
                if self.int("profile") >= index.max(1) {
                    self.config["profile"] = json!(self.int("profile") - 1);
                }
            }
        }
        self.changed();
    }

    fn settings(&self) -> Map<String, Value> {
        let mut m = Map::new();
        m.insert("config".into(), self.config.clone());
        m.insert("problems".into(), json!(self.problems));
        m
    }

    fn sensor(&self) -> Value {
        json!({"up_sign": self.config["up_sign"], "mount": self.config["mount"]})
    }

    fn recall_cap(&mut self) {
        let name = self.link.name();
        let mine = if name == PHONE {
            let defaults = config::defaults();
            json!({"up_sign": defaults["up_sign"], "mount": defaults["mount"]})
        } else {
            self.sensor()
        };
        let caps = &mut self.config["caps"];
        if !caps.is_object() {
            *caps = json!({});
        }
        let stored = caps
            .as_object_mut()
            .map(|m| m.entry(name).or_insert_with(|| mine.clone()).clone());
        if let Some(stored) = stored
            && !py_eq(&stored, &self.sensor())
            && let Value::Object(sensor) = stored
        {
            for (k, v) in sensor {
                self.config[k.as_str()] = v;
            }
            self.changed();
        }
    }

    fn changed(&mut self) {
        self.apply();
        if self.state.0 == "connected" {
            let name = self.link.name();
            let sensor = self.sensor();
            self.config["caps"][name.as_str()] = sensor;
        }
        if let Err(e) = config::save(&self.path, &self.config) {
            self.tell(json!({"type": "note", "text": tr("no_save", &[&e.to_string()])}));
        }
        let mut settings = Map::new();
        settings.insert("type".into(), json!("settings"));
        settings.extend(self.settings());
        self.tell(Value::Object(settings));
        self.show_state();
    }

    fn apply(&mut self) {
        let defaults = config::defaults();
        lang::set_lang(&self.text("lang"));
        let mut keys = HashMap::new();
        let mut problems = IndexMap::new();
        let actions = self.config["profiles"][self.profile_index()]["actions"].clone();
        let switch = self.text("switch");
        let apps: IndexMap<String, String> = self.config["apps"]
            .as_object()
            .into_iter()
            .flatten()
            .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string())))
            .collect();
        for (name, _) in GESTURES {
            if *name == switch {
                keys.insert(name.to_string(), Mapped::Switch);
                continue;
            }
            let text = actions.get(*name).and_then(Value::as_str);
            if text == Some(MOUSE) {
                keys.insert(name.to_string(), Mapped::MouseToggle);
                continue;
            }
            match parse(text.unwrap_or(""), &apps) {
                Ok(Some(action)) => {
                    keys.insert(name.to_string(), Mapped::Act(action));
                }
                Ok(None) => {}
                Err(e) => {
                    problems.insert(name.to_string(), e);
                }
            }
        }
        if BUTTON_ONLY.contains(&switch.as_str()) && keys.contains_key("button_held") {
            problems.insert(switch.clone(), tr("blocked", &[]));
        }
        self.config["step"] = json!(self.int("step").clamp(5, 90));
        self.config["mouse_speed"] = json!(self.int("mouse_speed").clamp(1, 10));
        if !MODES.contains(&self.text("mouse_by").as_str()) {
            self.config["mouse_by"] = defaults["mouse_by"].clone();
        }
        if !self.flag("enabled") {
            self.set_touching(false);
        }
        self.trackpad.set_speed(self.int("mouse_speed") as i32);
        let mode = if self.flag("mouse") && self.flag("enabled") && !self.on_phone() {
            self.text("mouse_by")
        } else {
            String::new()
        };
        if mode != self.pointer.mode() {
            self.pointer.release();
            self.recognizer.reset();
            self.sender.release_all();
        }
        let up_sign = if self.int("up_sign") >= 0 { 1 } else { -1 };
        self.pointer.set_speed(self.int("mouse_speed") as i32);
        self.pointer.set_up_sign(up_sign);
        self.pointer.set_mount(self.float("mount"));
        self.pointer.set_mode(&mode);
        if !self.flag("enabled") || keys != self.keys {
            self.sender.release_all();
        }
        self.keys = keys;
        self.problems = problems;
        self.recognizer.step = self.int("step") as f64;
        self.recognizer.reverse = self.flag("reverse");
        self.recognizer.up_sign = up_sign;
    }

    fn toggle(&mut self) {
        let paused = self.link.paused();
        self.link.set_paused(!paused);
        self.show_state();
    }

    fn show_state(&mut self) {
        let (mut state, mut details) = self.state.clone();
        let paused = self.link.paused();
        if paused != (state == "paused") {
            (state, details) = if paused {
                ("paused".into(), String::new())
            } else {
                ("searching".into(), String::new())
            };
        }
        let connected = state == "connected";
        let battery: Option<u8> = if connected && !details.is_empty() {
            let mut digits = details.clone();
            digits.pop();
            digits.parse().ok()
        } else {
            None
        };
        let mut text = tr(&state, &[]);
        if !details.is_empty() && !connected {
            text = format!("{text}: {details}");
        }
        let toggle = tr(
            match (paused, self.on_phone()) {
                (true, _) => "resume",
                (_, true) => "pause_phone",
                _ => "pause",
            },
            &[],
        );
        let name = if connected {
            self.link.name()
        } else {
            String::new()
        };
        let mut message = json!({"type": "state", "state": state, "text": text, "toggle": toggle, "name": name, "battery": battery});
        if connected && self.on_phone() {
            message["trackpad"] = json!(self.touching);
        }
        self.tell(message);
        if self.tray.is_some() {
            let profile = if self.profile_count() > 1 {
                let name = self.config["profiles"][self.profile_index()]["name"]
                    .as_str()
                    .unwrap_or("")
                    .to_string();
                if name.is_empty() {
                    tr("profile_main", &[])
                } else {
                    name
                }
            } else {
                String::new()
            };
            if let Some(t) = &mut self.tray {
                t.show(connected, battery, &text, &toggle, &profile);
            }
        }
    }
}
