use crate::keys::Key;
use crate::lang::tr;
use indexmap::IndexMap;
use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub const NOTHING: &str = "— нічого —";
pub const CHOOSE: &str = "Запустити програму…";
pub const NEXT: &str = "Наступний профіль";
pub const MOUSE: &str = "Мишка: увімкнути / вимкнути";
pub const RUN: &str = "Запустити: ";

const RUN_PREFIX: &str = "@run:";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Special {
    WheelUp,
    WheelDown,
    Lock,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Keys(Vec<Key>),
    Run(String),
    Special(Special),
    Light(i32),
    Button(MouseButton),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Tap,
    Down,
    Up,
}

impl Phase {
    pub fn from_name(name: &str) -> Phase {
        match name {
            "tap" => Phase::Tap,
            "up" => Phase::Up,
            _ => Phase::Down,
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod os {
    pub const SCREENSHOT: &str = "win+shift+s";
    pub const DESKTOP: &str = "win+d";
    pub const TASKS: &str = "ctrl+shift+esc";
    pub const SWITCH_WINDOW: &str = "alt+tab";
    pub const LOCK: &str = "lock";
}

#[cfg(target_os = "macos")]
mod os {
    pub const SCREENSHOT: &str = "win+shift+4";
    pub const DESKTOP: &str = "f11";
    pub const TASKS: &str = "@run:/System/Applications/Utilities/Activity Monitor.app";
    pub const SWITCH_WINDOW: &str = "win+tab";
    pub const LOCK: &str = "ctrl+win+q";
}

pub fn presets() -> &'static IndexMap<&'static str, &'static str> {
    static PRESETS: OnceLock<IndexMap<&'static str, &'static str>> = OnceLock::new();
    PRESETS.get_or_init(|| {
        const F: [&str; 24] = [
            "f1", "f2", "f3", "f4", "f5", "f6", "f7", "f8", "f9", "f10", "f11", "f12", "f13",
            "f14", "f15", "f16", "f17", "f18", "f19", "f20", "f21", "f22", "f23", "f24",
        ];
        const FN: [&str; 24] = [
            "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12", "F13",
            "F14", "F15", "F16", "F17", "F18", "F19", "F20", "F21", "F22", "F23", "F24",
        ];
        let mut m = IndexMap::new();
        m.insert(NOTHING, "");
        m.insert(CHOOSE, "");
        for n in 12..24 {
            m.insert(FN[n], F[n]);
        }
        for (k, v) in [
            ("Гучність +", "volume_up"),
            ("Гучність −", "volume_down"),
            ("Вимкнути / увімкнути звук", "volume_mute"),
            ("Пауза / відтворення", "media_play"),
            ("Наступний трек", "media_next"),
            ("Попередній трек", "media_prev"),
            ("Прокрутка вгору", "wheel_up"),
            ("Прокрутка вниз", "wheel_down"),
            ("Знімок екрана", os::SCREENSHOT),
            ("Показати робочий стіл", os::DESKTOP),
            ("Диспетчер завдань", os::TASKS),
            ("Попереднє вікно (Alt+Tab)", os::SWITCH_WINDOW),
            ("Заблокувати комп'ютер", os::LOCK),
            ("Підсвітка клавіатури +", "light_up"),
            ("Підсвітка клавіатури −", "light_down"),
            ("Лівий клік мишею", "mouse_left"),
            ("Правий клік мишею", "mouse_right"),
            ("Середній клік мишею", "mouse_middle"),
            (NEXT, ""),
            (MOUSE, ""),
        ] {
            m.insert(k, v);
        }
        for n in 0..12 {
            m.insert(FN[n], F[n]);
        }
        m
    })
}

fn single(text: &str) -> Option<Action> {
    Some(match text {
        "wheel_up" => Action::Special(Special::WheelUp),
        "wheel_down" => Action::Special(Special::WheelDown),
        "lock" => Action::Special(Special::Lock),
        "light_up" => Action::Light(10),
        "light_down" => Action::Light(-10),
        "mouse_left" => Action::Button(MouseButton::Left),
        "mouse_right" => Action::Button(MouseButton::Right),
        "mouse_middle" => Action::Button(MouseButton::Middle),
        _ => return None,
    })
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn looks_like_target(text: &str) -> bool {
    let t = text.strip_prefix('"').unwrap_or(text);
    let mut chars = t.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !first.is_ascii_alphabetic() {
        return false;
    }
    let rest = chars.as_str();
    if rest.starts_with(":\\") {
        return true;
    }
    let n = rest
        .find(|c: char| !(is_word(c) || c == '.' || c == '-'))
        .unwrap_or(rest.len());
    n > 0 && rest[n..].starts_with("://")
}

#[cfg(target_os = "macos")]
fn is_unix_path(text: &str) -> bool {
    let t = text.trim_matches('"');
    (t.starts_with('/') && t.len() > 1) || t.starts_with("~/")
}

#[cfg(not(target_os = "macos"))]
fn is_unix_path(_text: &str) -> bool {
    false
}

pub fn parse(text: &str, apps: &IndexMap<String, String>) -> Result<Option<Action>, String> {
    let text = text.trim();
    if let Some(name) = text.strip_prefix(RUN) {
        return match apps.get(name).filter(|t| !t.is_empty()) {
            Some(target) => Ok(Some(Action::Run(target.clone()))),
            None => Err(tr("no_app", &[name])),
        };
    }
    if looks_like_target(text) || is_unix_path(text) {
        return Ok(Some(Action::Run(text.trim_matches('"').to_string())));
    }
    let mapped = presets().get(text).copied().unwrap_or(text);
    if let Some(target) = mapped.strip_prefix(RUN_PREFIX) {
        return Ok(Some(Action::Run(target.to_string())));
    }
    let text = mapped.trim().to_lowercase();
    if text.is_empty() {
        return Ok(None);
    }
    if let Some(a) = single(&text) {
        return Ok(Some(a));
    }
    let mut keys = Vec::new();
    for name in text.split('+').map(str::trim) {
        match Key::from_name(name) {
            Some(k) => keys.push(k),
            None => return Err(tr("no_key", &[name])),
        }
    }
    Ok(Some(Action::Keys(keys)))
}

pub trait KeyBackend: Send + 'static {
    fn key(&mut self, key: Key, down: bool) -> Result<(), String>;
    fn special(&mut self, s: Special) -> Result<(), String>;
    fn mouse(&mut self, b: MouseButton, down: bool) -> Result<(), String>;
    fn light(&mut self, percent: i32) -> Result<(), String>;
    fn run(&mut self, target: &str) -> Result<(), String>;
}

pub struct NoKeys;

impl KeyBackend for NoKeys {
    fn key(&mut self, _: Key, _: bool) -> Result<(), String> {
        Ok(())
    }
    fn special(&mut self, _: Special) -> Result<(), String> {
        Ok(())
    }
    fn mouse(&mut self, _: MouseButton, _: bool) -> Result<(), String> {
        Ok(())
    }
    fn light(&mut self, _: i32) -> Result<(), String> {
        Ok(())
    }
    fn run(&mut self, _: &str) -> Result<(), String> {
        Ok(())
    }
}

enum Item {
    Act(Action, Phase),
    Release,
    Sync(crossbeam_channel::Sender<()>),
    Stop,
}

#[derive(Clone, Copy, PartialEq)]
enum Held {
    Key(Key),
    Button(MouseButton),
}

struct Shared {
    queue: Mutex<VecDeque<Item>>,
    wake: Condvar,
}

impl Shared {
    fn lock(&self) -> std::sync::MutexGuard<'_, VecDeque<Item>> {
        self.queue.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn put(&self, item: Item) {
        self.lock().push_back(item);
        self.wake.notify_one();
    }
}

pub struct Sender {
    shared: Arc<Shared>,
    thread: Mutex<Option<JoinHandle<()>>>,
}

struct Worker {
    shared: Arc<Shared>,
    backend: Box<dyn KeyBackend>,
    held: Vec<Held>,
    run_at: IndexMap<String, Instant>,
    run_pause: Duration,
    light_pause: Duration,
}

impl Sender {
    pub const RUN_PAUSE: Duration = Duration::from_secs(2);
    pub const LIGHT_PAUSE: Duration = Duration::from_millis(120);
    const BACKLOG: usize = 20;

    pub fn new(backend: Box<dyn KeyBackend>, on_error: Box<dyn Fn(String) + Send>) -> Sender {
        Self::with_timing(backend, on_error, Self::RUN_PAUSE, Self::LIGHT_PAUSE)
    }

    pub fn with_timing(
        backend: Box<dyn KeyBackend>,
        on_error: Box<dyn Fn(String) + Send>,
        run_pause: Duration,
        light_pause: Duration,
    ) -> Sender {
        let shared = Arc::new(Shared {
            queue: Mutex::new(VecDeque::new()),
            wake: Condvar::new(),
        });
        let mut worker = Worker {
            shared: shared.clone(),
            backend,
            held: Vec::new(),
            run_at: IndexMap::new(),
            run_pause,
            light_pause,
        };
        let thread = std::thread::Builder::new()
            .name("triki-sender".into())
            .spawn(move || worker.run(on_error))
            .ok();
        Sender {
            shared,
            thread: Mutex::new(thread),
        }
    }

    pub fn send(&self, action: &Action, phase: &str) {
        let phase = Phase::from_name(phase);
        let mut q = self.shared.lock();
        if phase != Phase::Tap || q.len() < Self::BACKLOG {
            q.push_back(Item::Act(action.clone(), phase));
            self.shared.wake.notify_one();
        }
    }

    pub fn release_all(&self) {
        self.shared.put(Item::Release);
    }

    pub fn wait_idle(&self) {
        let (tx, rx) = crossbeam_channel::bounded(1);
        self.shared.put(Item::Sync(tx));
        let _ = rx.recv_timeout(Duration::from_secs(10));
    }

    pub fn close(&self) {
        self.release_all();
        self.shared.put(Item::Stop);
        let handle = self.thread.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(h) = handle {
            let _ = h.join();
        }
    }
}

impl Drop for Sender {
    fn drop(&mut self) {
        self.shared.put(Item::Stop);
    }
}

impl Worker {
    fn run(&mut self, on_error: Box<dyn Fn(String) + Send>) {
        loop {
            let item = {
                let mut q = self.shared.lock();
                loop {
                    if let Some(item) = q.pop_front() {
                        break item;
                    }
                    q = self.shared.wake.wait(q).unwrap_or_else(|e| e.into_inner());
                }
            };
            let result = match item {
                Item::Stop => break,
                Item::Sync(tx) => {
                    let _ = tx.send(());
                    Ok(())
                }
                Item::Release => self.up(self.held.clone()),
                Item::Act(action, phase) => self.act(action, phase),
            };
            if let Err(e) = result {
                on_error(e);
            }
        }
    }

    fn act(&mut self, action: Action, phase: Phase) -> Result<(), String> {
        match action {
            Action::Run(target) => {
                if phase != Phase::Up {
                    let now = Instant::now();
                    let again = self
                        .run_at
                        .get(&target)
                        .is_some_and(|t| now.duration_since(*t) < self.run_pause);
                    self.run_at.insert(target.clone(), now);
                    if !again {
                        self.backend.run(&target)?;
                    }
                }
            }
            Action::Light(step) => {
                if phase != Phase::Up {
                    let mut percent = step;
                    {
                        let mut q = self.shared.lock();
                        while let Some(Item::Act(Action::Light(n), Phase::Tap)) = q.front() {
                            percent += *n;
                            q.pop_front();
                        }
                    }
                    if percent != 0 {
                        self.backend.light(percent)?;
                        std::thread::sleep(self.light_pause);
                    }
                }
            }
            Action::Button(b) => {
                if phase == Phase::Up {
                    self.up(vec![Held::Button(b)])?;
                } else if !self.held.contains(&Held::Button(b)) {
                    self.held.push(Held::Button(b));
                    self.backend.mouse(b, true)?;
                    if phase == Phase::Tap {
                        self.up(vec![Held::Button(b)])?;
                    }
                }
            }
            Action::Special(s) => {
                if phase != Phase::Up {
                    self.backend.special(s)?;
                }
            }
            Action::Keys(keys) => {
                let held: Vec<Held> = keys.iter().map(|k| Held::Key(*k)).collect();
                if phase == Phase::Up {
                    self.up(held)?;
                } else {
                    for k in &keys {
                        self.held.push(Held::Key(*k));
                        self.backend.key(*k, true)?;
                    }
                    if phase == Phase::Tap {
                        if !keys.first().is_some_and(Key::is_media) {
                            std::thread::sleep(Duration::from_millis(30));
                        }
                        self.up(held)?;
                    }
                }
            }
        }
        Ok(())
    }

    fn up(&mut self, items: Vec<Held>) -> Result<(), String> {
        for item in items.into_iter().rev() {
            if let Some(pos) = self.held.iter().position(|h| *h == item) {
                self.held.remove(pos);
                match item {
                    Held::Button(b) => self.backend.mouse(b, false)?,
                    Held::Key(k) => self.backend.key(k, false)?,
                }
            }
        }
        Ok(())
    }
}
