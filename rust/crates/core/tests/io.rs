use crossbeam_channel::{Receiver, Sender as Tx, unbounded};
use indexmap::IndexMap;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use triki_core::actions::{self, Action, KeyBackend, MouseButton, NoKeys, Sender, Special, parse};
use triki_core::app::{App, Inbox, LinkControl, Mapped, TrayView, WindowPort};
use triki_core::gestures::{Frame, GESTURES};
use triki_core::keys::Key;
use triki_core::mouse::{MouseBackend, Pointer};
use triki_core::{config, lang};

static GLOBAL: Mutex<()> = Mutex::new(());

fn guard() -> MutexGuard<'static, ()> {
    let g = GLOBAL.lock().unwrap_or_else(|e| e.into_inner());
    lang::set_lang("uk");
    g
}

fn wait(mut condition: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + Duration::from_secs(8);
    while !condition() && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(10));
    }
    condition()
}

type Log = Arc<Mutex<Vec<String>>>;

struct Rec(Log);

impl KeyBackend for Rec {
    fn key(&mut self, key: Key, down: bool) -> Result<(), String> {
        self.0.lock().unwrap().push(format!(
            "{} {}",
            key.name(),
            if down { "down" } else { "up" }
        ));
        Ok(())
    }
    fn special(&mut self, s: Special) -> Result<(), String> {
        self.0.lock().unwrap().push(format!("{s:?}"));
        Ok(())
    }
    fn mouse(&mut self, b: MouseButton, down: bool) -> Result<(), String> {
        self.0
            .lock()
            .unwrap()
            .push(format!("{b:?} {}", if down { "down" } else { "up" }));
        Ok(())
    }
    fn light(&mut self, percent: i32) -> Result<(), String> {
        self.0.lock().unwrap().push(format!("light {percent}"));
        Ok(())
    }
    fn run(&mut self, target: &str) -> Result<(), String> {
        if target.contains("none") {
            return Err(format!("Не вдалося запустити {target}: немає файлу"));
        }
        self.0.lock().unwrap().push(format!("run {target}"));
        Ok(())
    }
}

fn no_apps() -> IndexMap<String, String> {
    IndexMap::new()
}

fn p(text: &str) -> Action {
    parse(text, &no_apps()).unwrap().unwrap()
}

fn run_keys(steps: &[(&str, &str)]) -> Vec<String> {
    let log: Log = Default::default();
    let sender = Sender::new(Box::new(Rec(log.clone())), Box::new(|_| {}));
    for (text, phase) in steps {
        sender.send(&p(text), phase);
    }
    sender.close();
    log.lock().unwrap().clone()
}

#[test]
fn tap_and_combo() {
    let _g = guard();
    assert_eq!(run_keys(&[("F13", "tap")]), ["f13 down", "f13 up"]);
    assert_eq!(
        run_keys(&[("ctrl+m", "tap")]),
        ["ctrl down", "m down", "m up", "ctrl up"]
    );
    assert_eq!(
        run_keys(&[("Гучність +", "tap")]),
        ["volume_up down", "volume_up up"]
    );
}

#[test]
fn special() {
    let _g = guard();
    assert_eq!(
        run_keys(&[("wheel_down", "tap"), ("lock", "down"), ("lock", "up")]),
        ["WheelDown", "Lock"]
    );
}

#[test]
fn mouse_buttons() {
    let _g = guard();
    assert_eq!(
        run_keys(&[
            ("Лівий клік мишею", "tap"),
            ("Правий клік мишею", "down"),
            ("Правий клік мишею", "up")
        ]),
        ["Left down", "Left up", "Right down", "Right up"]
    );
    assert_eq!(
        run_keys(&[("Середній клік мишею", "down")]),
        ["Middle down", "Middle up"]
    );
}

#[test]
fn held_key_is_released_on_close() {
    let _g = guard();
    assert_eq!(run_keys(&[("F14", "down")]), ["f14 down", "f14 up"]);
}

#[test]
fn run_targets() {
    let _g = guard();
    let apps: IndexMap<String, String> = [(
        "Deadlock".to_string(),
        "steam://rungameid/1422450".to_string(),
    )]
    .into();
    let run = |t: &str| Action::Run(t.to_string());
    assert_eq!(
        parse("Запустити: Deadlock", &apps).unwrap(),
        Some(run("steam://rungameid/1422450"))
    );
    assert_eq!(
        parse("https://Example.com/A", &no_apps()).unwrap(),
        Some(run("https://Example.com/A"))
    );
    assert_eq!(
        parse("\"C:\\My Games\\Game.exe\"", &no_apps()).unwrap(),
        Some(run("C:\\My Games\\Game.exe"))
    );
    assert_eq!(parse(actions::CHOOSE, &no_apps()).unwrap(), None);
    assert!(parse("Запустити: Чужа гра", &apps).is_err());
}

#[test]
fn many_steps_run_program_once() {
    let _g = guard();
    let log: Log = Default::default();
    let sender = Sender::with_timing(
        Box::new(Rec(log.clone())),
        Box::new(|_| {}),
        Duration::from_millis(200),
        Duration::from_millis(120),
    );
    let a = Action::Run("a".into());
    let b = Action::Run("b".into());
    for _ in 0..5 {
        sender.send(&a, "tap");
    }
    sender.send(&b, "down");
    sender.send(&b, "up");
    assert!(wait(|| log.lock().unwrap().len() == 2));
    std::thread::sleep(Duration::from_millis(300));
    sender.send(&a, "tap");
    sender.close();
    assert_eq!(*log.lock().unwrap(), ["run a", "run b", "run a"]);
}

#[test]
fn light_steps_are_gathered() {
    let _g = guard();
    let log: Log = Default::default();
    let sender = Sender::with_timing(
        Box::new(Rec(log.clone())),
        Box::new(|_| {}),
        Duration::from_secs(2),
        Duration::from_millis(100),
    );
    sender.send(&p("Підсвітка клавіатури +"), "tap");
    assert!(wait(|| *log.lock().unwrap() == ["light 10"]));
    for name in ["light_up", "light_up", "light_up", "light_down"] {
        sender.send(&p(name), "tap");
    }
    sender.send(&p("lock"), "tap");
    sender.send(&p("light_down"), "tap");
    sender.close();
    assert_eq!(
        *log.lock().unwrap(),
        ["light 10", "light 20", "Lock", "light -10"]
    );
}

#[test]
fn failed_run_is_reported() {
    let _g = guard();
    let errors: Log = Default::default();
    let e = errors.clone();
    let sender = Sender::new(
        Box::new(Rec(Default::default())),
        Box::new(move |t| e.lock().unwrap().push(t)),
    );
    sender.send(&Action::Run("C:\\none.exe".into()), "tap");
    sender.close();
    assert_eq!(
        *errors.lock().unwrap(),
        ["Не вдалося запустити C:\\none.exe: немає файлу"]
    );
}

#[test]
fn unknown_key() {
    let _g = guard();
    assert!(parse("ctrl+ь", &no_apps()).is_err());
}

#[test]
fn light_presets_and_buttons() {
    let _g = guard();
    assert_eq!(p("Підсвітка клавіатури −"), Action::Light(-10));
    assert_eq!(p("Правий клік мишею"), Action::Button(MouseButton::Right));
    let names: Vec<&str> = actions::presets().keys().copied().collect();
    assert_eq!(
        &names[..4],
        [actions::NOTHING, actions::CHOOSE, "F13", "F14"]
    );
    assert_eq!(*names.last().unwrap(), "F12");
}

#[test]
fn every_language_is_complete() {
    fn shape(words: &Value) -> Value {
        let mut m = serde_json::Map::new();
        for (k, v) in words.as_object().unwrap() {
            if k == "presets" {
                continue;
            }
            m.insert(
                k.clone(),
                if v.is_object() {
                    shape(v)
                } else {
                    json!(v.as_str().unwrap().matches("{}").count())
                },
            );
        }
        Value::Object(m)
    }
    let base = lang::json(lang::BASE).unwrap();
    let named: std::collections::HashSet<&str> = actions::presets()
        .keys()
        .copied()
        .filter(|p| !(p.starts_with('F') && p[1..].chars().all(|c| c.is_ascii_digit())))
        .filter(|p| *p != actions::NOTHING && *p != actions::CHOOSE)
        .collect();
    for code in lang::codes() {
        let words = lang::json(&code).unwrap();
        assert_eq!(shape(words), shape(base), "{code}");
        if code != lang::BASE {
            let got: std::collections::HashSet<&str> = words["ui"]["presets"]
                .as_object()
                .unwrap()
                .keys()
                .map(String::as_str)
                .collect();
            assert_eq!(got, named, "{code}");
        }
    }
}

#[test]
fn lang_fallback_and_placeholders() {
    let _g = guard();
    assert_eq!(lang::codes(), ["uk", "en"]);
    assert_eq!(lang::names()["uk"], "Українська");
    assert_eq!(lang::tr("profile_n", &["3"]), "Профіль 3");
    assert_eq!(lang::tr("немає такого ключа", &[]), "немає такого ключа");
    lang::set_lang("en");
    assert_eq!(lang::tr("profile_n", &["3"]), "Profile 3");
    lang::set_lang("xx");
    assert_eq!(lang::current(), "uk");
}

struct FakeLink {
    paused: AtomicBool,
    name: Mutex<String>,
    closed: AtomicUsize,
    judged: Mutex<Vec<(String, triki_core::trust::Verdict)>>,
}

struct SharedLink(Arc<FakeLink>);

impl LinkControl for SharedLink {
    fn paused(&self) -> bool {
        self.0.paused.load(Ordering::SeqCst)
    }
    fn set_paused(&self, paused: bool) {
        self.0.paused.store(paused, Ordering::SeqCst);
    }
    fn name(&self) -> String {
        self.0.name.lock().unwrap().clone()
    }
    fn judge(&self, key: &str, verdict: triki_core::trust::Verdict) {
        self.0.judged.lock().unwrap().push((key.into(), verdict));
    }
    fn close(&self) {
        self.0.closed.fetch_add(1, Ordering::SeqCst);
    }
}

#[derive(Default)]
struct WinLog {
    messages: Vec<Value>,
    frames: usize,
    shows: usize,
    closes: usize,
}

struct FakeWindow(Arc<Mutex<WinLog>>);

impl WindowPort for FakeWindow {
    fn show(&mut self) {
        self.0.lock().unwrap().shows += 1;
    }
    fn send(&mut self, message: Value) {
        self.0.lock().unwrap().messages.push(message);
    }
    fn frame(&mut self, _: &Frame, _: f64) {
        self.0.lock().unwrap().frames += 1;
    }
    fn close(&mut self) {
        self.0.lock().unwrap().closes += 1;
    }
}

type TrayCall = (bool, Option<u8>, String, String, String);

#[derive(Default)]
struct TrayLog {
    calls: Vec<TrayCall>,
    closes: usize,
}

struct FakeTray(Arc<Mutex<TrayLog>>);

impl TrayView for FakeTray {
    fn show(
        &mut self,
        connected: bool,
        battery: Option<u8>,
        details: &str,
        toggle: &str,
        profile: &str,
    ) {
        self.0.lock().unwrap().calls.push((
            connected,
            battery,
            details.into(),
            toggle.into(),
            profile.into(),
        ));
    }
    fn close(&mut self) {
        self.0.lock().unwrap().closes += 1;
    }
}

struct MouseRec(Arc<Mutex<Vec<(bool, bool)>>>);

impl MouseBackend for MouseRec {
    fn move_by(&mut self, _: i32, _: i32) {}
    fn button(&mut self, right: bool, down: bool) {
        self.0.lock().unwrap().push((right, down));
    }
    fn wheel(&mut self, _: i32, _: bool) {}
}

struct H {
    _g: MutexGuard<'static, ()>,
    dir: PathBuf,
    path: PathBuf,
    app: App,
    tx: Tx<Inbox>,
    rx: Receiver<Inbox>,
    window: Arc<Mutex<WinLog>>,
    tray: Arc<Mutex<TrayLog>>,
    keys: Log,
    link: Arc<FakeLink>,
    mouse: Arc<Mutex<Vec<(bool, bool)>>>,
}

impl Drop for H {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn unique_dir() -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    std::env::temp_dir().join(format!(
        "triki-core-app-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ))
}

impl H {
    fn new() -> H {
        let g = guard();
        let dir = unique_dir();
        let path = dir.join("new").join("config.json");
        let window = Arc::new(Mutex::new(WinLog::default()));
        let tray = Arc::new(Mutex::new(TrayLog::default()));
        let keys: Log = Default::default();
        let mouse = Arc::new(Mutex::new(Vec::new()));
        let link = Arc::new(FakeLink {
            paused: AtomicBool::new(false),
            name: Mutex::new("Triki 123".into()),
            closed: AtomicUsize::new(0),
            judged: Mutex::default(),
        });
        let (tx, rx) = unbounded();
        let app = Self::make(&path, &tx, &link, &keys, &tray, &window, &mouse);
        H {
            _g: g,
            dir,
            path,
            app,
            tx,
            rx,
            window,
            tray,
            keys,
            link,
            mouse,
        }
    }

    fn make(
        path: &Path,
        tx: &Tx<Inbox>,
        link: &Arc<FakeLink>,
        keys: &Log,
        tray: &Arc<Mutex<TrayLog>>,
        window: &Arc<Mutex<WinLog>>,
        mouse: &Arc<Mutex<Vec<(bool, bool)>>>,
    ) -> App {
        let sender = Sender::new(
            Box::new(Rec(keys.clone())),
            Box::new(NoteTo(tx.clone()).into_fn()),
        );
        App::new(
            path,
            tx.clone(),
            Box::new(SharedLink(link.clone())),
            sender,
            Pointer::new(Box::new(MouseRec(mouse.clone()))),
            Some(Box::new(FakeTray(tray.clone()))),
            Some(Box::new(FakeWindow(window.clone()))),
        )
    }

    fn start(&mut self) {
        let (tx, rx) = unbounded();
        self.app = Self::make(
            &self.path,
            &tx,
            &self.link,
            &self.keys,
            &self.tray,
            &self.window,
            &self.mouse,
        );
        self.tx = tx;
        self.rx = rx;
    }

    fn say(&self, message: Value) {
        self.tx.send(Inbox::Window(message)).unwrap();
    }

    fn work(&mut self) -> bool {
        let mut going = true;
        while let Ok(msg) = self.rx.try_recv() {
            going = self.app.handle(msg);
        }
        going
    }

    fn told(&mut self, kind: &str) -> Value {
        self.work();
        let log = self.window.lock().unwrap();
        log.messages
            .iter()
            .rev()
            .find(|m| m["type"] == kind)
            .cloned()
            .unwrap_or(Value::Null)
    }

    fn sent(&self) -> Vec<String> {
        self.app.sender().wait_idle();
        self.keys.lock().unwrap().clone()
    }

    fn press(&mut self, times: usize) {
        for _ in 0..times {
            for b in [true, true, false, false] {
                self.frame(b);
            }
        }
        for _ in 0..25 {
            self.frame(false);
        }
        self.work();
    }

    fn frame(&mut self, button: bool) {
        self.app.on_frame(&Frame {
            gyro: [0.0; 3],
            accel: [0.0, 0.0, 1.0],
            button,
        });
    }

    fn names(&mut self) -> (Vec<String>, i64) {
        self.work();
        let c = self.app.config();
        let names = c["profiles"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["name"].as_str().unwrap().to_string())
            .collect();
        (names, c["profile"].as_i64().unwrap())
    }

    fn last_tray(&self) -> TrayCall {
        self.tray.lock().unwrap().calls.last().cloned().unwrap()
    }
}

struct NoteTo(Tx<Inbox>);

impl NoteTo {
    fn into_fn(self) -> impl Fn(String) + Send + 'static {
        move |text| {
            let _ = self.0.send(Inbox::Note(text));
        }
    }
}

#[test]
fn toggle_from_window_and_tray() {
    let mut h = H::new();
    let look = |h: &mut H| {
        let s = h.told("state");
        (
            s["state"].as_str().unwrap().to_string(),
            s["name"].as_str().unwrap().to_string(),
            s["battery"].as_u64(),
            h.link.paused.load(Ordering::SeqCst),
        )
    };
    let (off, on) = ("Відключити кришечку", "Підключити кришечку");
    let connected = (
        "connected".to_string(),
        "Triki 123".to_string(),
        Some(25),
        false,
    );
    h.app.on_status("connected", "25%");
    assert_eq!(look(&mut h), connected);
    assert_eq!(
        h.last_tray(),
        (true, Some(25), "Підключено".into(), off.into(), "".into())
    );
    h.say(json!({"do": "toggle"}));
    assert_eq!(look(&mut h), ("paused".into(), "".into(), None, true));
    assert_eq!(
        h.last_tray(),
        (
            false,
            None,
            "Відключено вручну".into(),
            on.into(),
            "".into()
        )
    );
    h.say(json!({"do": "toggle"}));
    assert_eq!(look(&mut h), connected);
    h.tx.send(Inbox::Toggle).unwrap();
    assert_eq!(look(&mut h), ("paused".into(), "".into(), None, true));
    h.app.on_status("paused", "");
    h.say(json!({"do": "toggle"}));
    assert_eq!(look(&mut h), ("searching".into(), "".into(), None, false));
}

#[test]
fn window_changes_are_applied_and_saved() {
    let mut h = H::new();
    h.say(json!({"do": "action", "gesture": "shake", "value": "Deadlock", "target": "steam://rungameid/1422450"}));
    h.say(json!({"do": "action", "gesture": "click", "value": ""}));
    h.say(json!({"do": "action", "gesture": "hold", "value": "ctrl+ь"}));
    h.say(json!({"do": "action", "gesture": "немає такого", "value": "F14"}));
    h.say(json!({"do": "set", "step": 500, "reverse": true, "mount": 90, "чуже": 1}));
    let settings = h.told("settings");
    assert_eq!(
        settings["config"]["profiles"][0]["actions"]["shake"],
        "Запустити: Deadlock"
    );
    assert_eq!(
        settings["problems"]
            .as_object()
            .unwrap()
            .keys()
            .collect::<Vec<_>>(),
        ["hold"]
    );
    assert_eq!(
        h.app.keys()["shake"],
        Mapped::Act(Action::Run("steam://rungameid/1422450".into()))
    );
    assert!(!h.app.keys().contains_key("click"));
    assert_eq!(
        (h.app.recognizer().step, h.app.recognizer().reverse),
        (90.0, true)
    );
    let (config, keys) = (h.app.config().clone(), h.app.keys().clone());
    h.start();
    assert_eq!((h.app.config(), h.app.keys()), (&config, &keys));
    assert_eq!(h.app.config()["mount"], json!(90.0));
    assert!(h.app.config().get("чуже").is_none());
    let text = std::fs::read_to_string(&h.path).unwrap();
    assert!(text.starts_with("{\n  \"enabled\": true,\n  \"step\": 90,"));
}

#[test]
fn double_tap_on_the_phone_turns_on_the_trackpad() {
    use triki_core::trackpad::Touch;
    let mut h = H::new();
    h.say(json!({"do": "action", "gesture": "click2", "value": "F20"}));
    h.work();
    *h.link.name.lock().unwrap() = triki_core::app::PHONE.into();
    h.app.on_status("connected", "64%");
    assert_eq!(h.told("state")["trackpad"], false);
    h.press(2);
    h.work();
    assert!(h.app.touching());
    assert_eq!(h.told("state")["trackpad"], true);
    h.press(1);
    assert_eq!(h.sent(), Vec::<String>::new());
    h.tx.send(Inbox::Touch(Touch::Request { on: false }))
        .unwrap();
    h.work();
    assert!(!h.app.touching());
    h.say(json!({"do": "trackpad", "on": true}));
    h.work();
    assert!(h.app.touching());
    h.say(json!({"do": "set", "enabled": false}));
    h.work();
    assert!(!h.app.touching());
    h.say(json!({"do": "set", "enabled": true}));
    h.say(json!({"do": "trackpad", "on": true}));
    h.work();
    h.app.on_status("searching", "");
    assert!(!h.app.touching());
    *h.link.name.lock().unwrap() = "Triki 123".into();
    h.app.on_status("connected", "25%");
    h.say(json!({"do": "trackpad", "on": true}));
    h.work();
    assert!(!h.app.touching());
    h.press(2);
    assert_eq!(h.sent(), ["f20 down", "f20 up"]);
}

#[test]
fn unknown_phone_is_asked_about_once_and_remembered() {
    use triki_core::trust::{Phone, Verdict};
    let mut h = H::new();
    let phone = |key: &str, code: &str| {
        Inbox::Phone(Phone {
            key: key.into(),
            code: code.into(),
        })
    };
    let judged = |h: &H| h.link.judged.lock().unwrap().last().cloned().unwrap();
    std::fs::create_dir_all(h.path.parent().unwrap()).unwrap();
    std::fs::write(h.path.with_file_name("phones.json"), r#"["aa"]"#).unwrap();
    h.start();
    h.app.on_status("connecting", "");
    h.tx.send(phone("aa", "482913")).unwrap();
    h.work();
    assert_eq!(
        judged(&h),
        ("aa".to_string(), Verdict::Unknown),
        "2.1.0 approvals do not count"
    );
    assert_eq!(h.told("trust")["code"], "482913");
    h.say(json!({"do": "trust", "on": true, "code": "111111"}));
    h.work();
    assert_eq!(
        judged(&h).1,
        Verdict::Unknown,
        "an answer to another question"
    );
    h.say(json!({"do": "trust", "on": true, "code": "482913"}));
    h.work();
    assert_eq!(judged(&h), ("aa".to_string(), Verdict::Allowed));
    assert_eq!(h.told("trust")["code"], Value::Null);

    h.start();
    h.app.on_status("connecting", "");
    h.tx.send(phone("aa", "000001")).unwrap();
    h.work();
    assert_eq!(judged(&h), ("aa".to_string(), Verdict::Allowed));
    h.app.on_status("searching", "");
    h.tx.send(phone("bb", "000002")).unwrap();
    h.work();
    h.say(json!({"do": "trust", "on": false, "code": "000002"}));
    h.work();
    assert_eq!(judged(&h), ("bb".to_string(), Verdict::Refused));
    h.tx.send(phone("bb", "000003")).unwrap();
    h.work();
    h.app.on_status("searching", "");
    h.work();
    assert_eq!(h.told("trust")["code"], Value::Null, "gone with the phone");
    h.say(json!({"do": "trust", "on": true, "code": "000003"}));
    h.work();
    assert_eq!(judged(&h).1, Verdict::Unknown);
}

#[test]
fn phone_does_not_inherit_the_caps_mounting() {
    let mut h = H::new();
    h.app.on_status("connected", "25%");
    h.say(json!({"do": "flip"}));
    h.say(json!({"do": "set", "mount": 30}));
    h.work();
    assert_eq!(h.app.config()["up_sign"], -1);
    *h.link.name.lock().unwrap() = triki_core::app::PHONE.into();
    h.app.on_status("connected", "64%");
    h.work();
    assert_eq!(h.app.config()["up_sign"], 1);
    assert_eq!(h.app.config()["mount"], json!(0.0));
    assert_eq!(h.last_tray().3, "Відключити iPhone");
    *h.link.name.lock().unwrap() = "Triki 123".into();
    h.app.on_status("connected", "25%");
    h.work();
    assert_eq!(h.app.config()["up_sign"], -1);
    assert_eq!(h.app.config()["mount"], json!(30.0));
}

#[test]
fn flipped_cap_is_remembered_by_name() {
    let mut h = H::new();
    let sign = |h: &mut H| {
        h.work();
        (
            h.app.config()["up_sign"].as_i64().unwrap(),
            h.app.recognizer().up_sign,
        )
    };
    h.app.on_status("connected", "25%");
    h.say(json!({"do": "flip"}));
    h.say(json!({"do": "set", "mount": 30}));
    assert_eq!(sign(&mut h), (-1, -1));
    h.app.on_status("searching", "");
    *h.link.name.lock().unwrap() = "Triki 456".into();
    h.app.on_status("connected", "80%");
    h.work();
    h.frame(false);
    h.say(json!({"do": "upright"}));
    assert_eq!(sign(&mut h), (1, 1));
    *h.link.name.lock().unwrap() = "Triki 123".into();
    h.start();
    h.app.on_status("connected", "25%");
    assert_eq!(sign(&mut h), (-1, -1));
    assert_eq!(h.told("settings")["config"]["mount"], json!(30.0));
}

#[test]
fn window_gets_everything_when_ready() {
    let mut h = H::new();
    h.app.on_status("connected", "25%");
    h.say(json!({"do": "ready"}));
    let hello = h.told("hello");
    let gestures: serde_json::Map<String, Value> = GESTURES
        .iter()
        .map(|(k, v)| (k.to_string(), json!(v)))
        .collect();
    assert_eq!(hello["gestures"], Value::Object(gestures));
    assert!(
        !hello["presets"]
            .as_array()
            .unwrap()
            .contains(&json!("Запустити програму…"))
    );
    assert_eq!(hello["mouse_taken"][0], "button_held");
    assert_eq!(hello["langs"]["en"], "English");
    assert_eq!(h.told("state")["battery"], 25);
}

#[test]
fn gesture_runs_action_unless_control_is_off() {
    let mut h = H::new();
    let click = |h: &mut H| {
        for b in [true, true, false, false] {
            h.frame(b);
        }
        h.told("gesture")
    };
    assert_eq!(
        click(&mut h),
        json!({"type": "gesture", "name": "click", "phase": "tap", "sent": true})
    );
    assert_eq!(h.sent(), ["f13 down", "f13 up"]);
    h.say(json!({"do": "set", "enabled": false}));
    h.work();
    assert_eq!(click(&mut h)["sent"], false);
    assert_eq!(h.sent().len(), 2);
    assert_eq!(h.window.lock().unwrap().frames, 8);
}

#[test]
fn mouse_mode_takes_the_button_and_comes_back() {
    let mut h = H::new();
    h.say(json!({"do": "action", "gesture": "tap", "value": actions::MOUSE}));
    h.say(json!({"do": "set", "mouse_by": "nonsense", "mouse_speed": 99}));
    h.work();
    assert_eq!(
        (
            h.app.config()["mouse_by"].clone(),
            h.app.config()["mouse_speed"].clone()
        ),
        (json!("tilt"), json!(10))
    );
    assert_eq!(h.app.pointer().mode(), "");
    h.tx.send(Inbox::Mouse).unwrap();
    h.work();
    assert_eq!(h.app.config()["mouse"], true);
    assert_eq!(h.app.pointer().mode(), "tilt");
    h.press(1);
    assert!(h.sent().is_empty());
    assert_eq!(*h.mouse.lock().unwrap(), [(false, true), (false, false)]);
    assert_eq!(h.told("gesture")["sent"], true);
    h.say(json!({"do": "set", "enabled": false}));
    h.work();
    assert_eq!(h.app.pointer().mode(), "");
    h.say(json!({"do": "set", "enabled": true, "mouse": false}));
    h.work();
    h.press(1);
    assert_eq!(h.sent(), ["f13 down", "f13 up"]);
}

#[test]
fn three_second_hold_switches_control() {
    let mut h = H::new();
    let hold = |h: &mut H| {
        for _ in 0..170 {
            h.frame(true);
        }
        for _ in 0..30 {
            h.frame(false);
        }
        h.work();
    };
    hold(&mut h);
    assert_eq!(h.app.config()["enabled"], false);
    assert!(h.told("note")["text"].as_str().unwrap().contains('3'));
    assert!(h.sent().is_empty());
    hold(&mut h);
    assert_eq!(h.app.config()["enabled"], true);
}

#[test]
fn double_click_brings_another_set_of_actions() {
    let mut h = H::new();
    h.say(json!({"do": "action", "gesture": "click2", "value": "F14"}));
    h.say(json!({"do": "action", "gesture": "click2", "value": actions::NEXT}));
    h.say(json!({"do": "profile_add"}));
    h.say(json!({"do": "action", "gesture": "click", "value": "F15"}));
    assert_eq!(
        h.names(),
        (vec!["".to_string(), "Профіль 2".to_string()], 1)
    );
    let mut got: Vec<&String> = h.app.keys().keys().collect();
    got.sort();
    assert_eq!(got, ["click", "click2"]);

    h.press(1);
    assert_eq!(h.sent(), ["f15 down", "f15 up"]);
    h.press(2);
    assert_eq!(h.app.config()["profile"], 0);
    assert_eq!(h.last_tray().4, "Основний");
    h.press(1);
    assert_eq!(h.sent(), ["f15 down", "f15 up", "f13 down", "f13 up"]);

    h.start();
    assert_eq!(
        (
            h.app.config()["switch"].clone(),
            h.app.config()["profile"].clone()
        ),
        (json!("click2"), json!(0))
    );
    h.say(json!({"do": "set", "enabled": false}));
    h.work();
    h.press(2);
    assert_eq!(h.app.config()["profile"], 0);
    h.say(json!({"do": "action", "gesture": "click2", "value": actions::NOTHING}));
    h.work();
    assert_eq!(
        (
            h.app.config()["switch"].clone(),
            h.app.keys().contains_key("click2")
        ),
        (json!(""), false)
    );
}

#[test]
fn profiles_are_named_chosen_and_deleted() {
    let mut h = H::new();
    for _ in 0..9 {
        h.say(json!({"do": "profile_add"}));
    }
    let n = h.names();
    assert_eq!((n.0.len(), n.1), (app_most(), app_most() as i64 - 1));
    h.say(json!({"do": "profile_name", "index": 1, "name": "  Ігри \n та все-все інше  "}));
    h.say(json!({"do": "profile_name", "index": 2, "name": "   "}));
    h.say(json!({"do": "profile", "index": 2}));
    h.say(json!({"do": "profile", "index": 77}));
    let n = h.names();
    let long: String = "Ігри та все-все інше".chars().take(20).collect();
    assert_eq!(
        (n.0[1..3].to_vec(), n.1),
        (vec![long.clone(), "Профіль 3".to_string()], 2)
    );
    h.say(json!({"do": "profile_delete", "index": 0}));
    let n = h.names();
    assert_eq!((n.0[0].clone(), n.1), (long, 1));
    h.say(json!({"do": "profile_delete", "index": 1}));
    assert_eq!(h.names().1, 0);
    h.say(json!({"do": "profile_add"}));
    let names = h.names().0;
    let unique: std::collections::HashSet<&String> = names.iter().collect();
    assert_eq!(unique.len(), names.len());
    for _ in 0..9 {
        h.say(json!({"do": "profile_delete", "index": 0}));
    }
    let n = h.names();
    assert_eq!((n.0.len(), n.1), (1, 0));
}

fn app_most() -> usize {
    triki_core::app::MOST_PROFILES
}

#[test]
fn switch_without_another_profile_or_way_out() {
    let mut h = H::new();
    h.say(json!({"do": "action", "gesture": "click2", "value": actions::NEXT}));
    h.work();
    h.press(2);
    assert!(
        h.told("note")["text"]
            .as_str()
            .unwrap()
            .contains("лише один")
    );
    h.say(json!({"do": "action", "gesture": "button_held", "value": "F14"}));
    let problems = h.told("settings")["problems"].clone();
    assert_eq!(
        problems.as_object().unwrap().keys().collect::<Vec<_>>(),
        ["click2"]
    );
}

#[test]
fn old_and_broken_settings() {
    let _g = guard();
    let dir = unique_dir();
    let path = dir.join("config.json");
    std::fs::create_dir_all(&dir).unwrap();
    let load = |text: &str| {
        std::fs::write(&path, text).unwrap();
        config::load(&path)
    };
    let old = load(r#"{"step": 50, "actions": {"click": "F20"}}"#);
    assert_eq!(old["step"], 50);
    assert_eq!(
        old["profiles"],
        json!([{"name": "", "actions": {"click": "F20"}}])
    );
    assert!(old.get("actions").is_none());
    for text in [
        "[1]",
        "{",
        r#"{"profiles": []}"#,
        r#"{"profiles": [5, {"name": "x"}], "profile": 9}"#,
        r#"{"actions": 7}"#,
    ] {
        assert_eq!(load(text), config::defaults(), "{text}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn save_round_trips_python_format() {
    let _g = guard();
    let dir = unique_dir();
    let path = dir.join("a").join("config.json");
    let mut c = config::defaults();
    c["profiles"][0]["name"] = json!("Ігри");
    config::save(&path, &c).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("\"name\": \"Ігри\""));
    assert!(text.contains("\"mount\": 0.0"));
    assert!(text.contains("\"apps\": {}"));
    assert_eq!(config::load(&path), c);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn language_reaches_tray_and_new_profiles() {
    let mut h = H::new();
    h.app.on_status("connected", "25%");
    h.say(json!({"do": "set", "lang": "en"}));
    h.say(json!({"do": "profile_add"}));
    assert_eq!(
        h.names(),
        (vec!["".to_string(), "Profile 2".to_string()], 1)
    );
    h.say(json!({"do": "profile", "index": 0}));
    h.work();
    assert_eq!(
        h.last_tray(),
        (
            true,
            Some(25),
            "Connected".into(),
            "Disconnect cap".into(),
            "Main".into()
        )
    );
    h.say(json!({"do": "set", "lang": "немає такої"}));
    h.work();
    assert_eq!(h.app.config()["lang"], "uk");
}

#[test]
fn quit_closes_everything() {
    let mut h = H::new();
    h.tx.send(Inbox::Show).unwrap();
    h.tx.send(Inbox::Quit).unwrap();
    let (window, tray, link) = (h.window.clone(), h.tray.clone(), h.link.clone());
    let H { app, rx, .. } = &mut h;
    let app = std::mem::replace(
        app,
        App::new(
            "/nonexistent/x.json",
            unbounded().0,
            Box::new(SharedLink(link.clone())),
            Sender::new(Box::new(NoKeys), Box::new(|_| {})),
            Pointer::new_idle(Box::new(triki_core::mouse::NoMouse)),
            None,
            None,
        ),
    );
    app.run(rx.clone());
    assert_eq!(window.lock().unwrap().shows, 1);
    assert_eq!(window.lock().unwrap().closes, 1);
    assert_eq!(tray.lock().unwrap().closes, 1);
    assert_eq!(link.closed.load(Ordering::SeqCst), 1);
}
