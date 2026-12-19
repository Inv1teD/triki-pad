use indexmap::IndexMap;
use serde_json::{Value, json};
use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use triki_core::actions::{Action, MouseButton, Special, parse};
use triki_core::config;
use triki_core::gestures::{Frame, FrameParser, Recognizer};
use triki_core::mouse::{MouseBackend, Pointer, Press};
use triki_core::pymath;

fn rows(text: &'static str) -> Vec<Value> {
    text.lines()
        .filter(|l| !l.is_empty())
        .map(|l| serde_json::from_str(l).expect("trace line"))
        .collect()
}

fn f(v: &Value) -> f64 {
    v.as_f64().expect("number")
}

fn same(a: f64, b: f64) -> bool {
    a.to_bits() == b.to_bits()
}

// sin/cos дає системна бібліотека, і на Windows вона округлює останні біти інакше, ніж macOS, де записано траси.
fn close(a: f64, b: f64) -> bool {
    same(a, b) || (a - b).abs() <= 1e-12 * a.abs().max(b.abs()).max(1.0)
}

fn floats<const N: usize>(v: &Value) -> [f64; N] {
    let a = v.as_array().expect("array");
    std::array::from_fn(|i| f(&a[i]))
}

#[test]
fn math_matches_python() {
    let mut n = 0;
    for r in rows(include_str!("traces/math.jsonl")) {
        let kind = r[0].as_str().unwrap_or("");
        let v: Vec<f64> = r[1].as_array().unwrap().iter().map(f).collect();
        let (got, want) = if kind == "hypot" {
            (pymath::hypot(&v), f(&r[2]))
        } else {
            let w: Vec<f64> = r[2].as_array().unwrap().iter().map(f).collect();
            (
                pymath::dist3([v[0], v[1], v[2]], [w[0], w[1], w[2]]),
                f(&r[3]),
            )
        };
        assert!(same(got, want), "{kind} {v:?}: {got:?} != {want:?}");
        n += 1;
    }
    assert!(n > 2000);
}

#[test]
fn recognizer_matches_python() {
    let mut frames_total = 0;
    for case in rows(include_str!("traces/gestures.jsonl")) {
        let name = case["name"].as_str().unwrap_or("");
        let frames: Vec<Frame> = case["frames"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| {
                let a: [f64; 7] = floats(r);
                Frame {
                    gyro: [a[0], a[1], a[2]],
                    accel: [a[3], a[4], a[5]],
                    button: a[6] != 0.0,
                }
            })
            .collect();
        for run in case["runs"].as_array().unwrap() {
            let mapped: HashSet<String> = run["mapped"]
                .as_array()
                .unwrap()
                .iter()
                .map(|m| m.as_str().unwrap().to_string())
                .collect();
            let s = &run["settings"];
            let mut r = Recognizer::new();
            r.step = f(&s[0]);
            r.reverse = s[1].as_bool().unwrap();
            r.up_sign = s[2].as_i64().unwrap() as i32;
            let out = run["out"].as_array().unwrap();
            for (i, fr) in frames.iter().enumerate() {
                let events: Vec<Value> = r
                    .update(fr, &mapped)
                    .into_iter()
                    .map(|(n, p)| json!([n, p]))
                    .collect();
                let want = &out[i];
                assert_eq!(Value::Array(events), want[0], "{name} frame {i} events");
                assert!(
                    same(r.angle, f(&want[1])),
                    "{name} frame {i} angle {} != {}",
                    r.angle,
                    want[1]
                );
                assert!(
                    same(r.rate, f(&want[2])),
                    "{name} frame {i} rate {} != {}",
                    r.rate,
                    want[2]
                );
                frames_total += 1;
            }
        }
    }
    assert!(frames_total > 10_000);
}

#[test]
fn parser_matches_python() {
    for case in rows(include_str!("traces/parser.jsonl")) {
        let mut p = FrameParser::new();
        let out = case["out"].as_array().unwrap();
        for (i, chunk) in case["chunks"].as_array().unwrap().iter().enumerate() {
            let hex = chunk.as_str().unwrap();
            let bytes: Vec<u8> = (0..hex.len() / 2)
                .map(|k| u8::from_str_radix(&hex[2 * k..2 * k + 2], 16).unwrap())
                .collect();
            let got = p.feed(&bytes);
            let want = out[i].as_array().unwrap();
            assert_eq!(got.len(), want.len(), "{case}");
            for (g, w) in got.iter().zip(want) {
                let (gy, ac): ([f64; 3], [f64; 3]) = (floats(&w[0]), floats(&w[1]));
                assert!(
                    g.gyro.iter().zip(gy).all(|(a, b)| same(*a, b)),
                    "gyro {:?} != {gy:?}",
                    g.gyro
                );
                assert!(
                    g.accel.iter().zip(ac).all(|(a, b)| same(*a, b)),
                    "accel {:?} != {ac:?}",
                    g.accel
                );
                assert_eq!(g.button, w[2].as_bool().unwrap());
            }
        }
    }
}

fn describe(r: Result<Option<Action>, String>) -> Value {
    match r {
        Err(e) => json!(["err", e]),
        Ok(None) => json!(["none"]),
        Ok(Some(Action::Run(t))) => json!(["run", t]),
        Ok(Some(Action::Special(s))) => json!([
            "special",
            match s {
                Special::WheelUp => "wheel_up",
                Special::WheelDown => "wheel_down",
                Special::Lock => "lock",
            }
        ]),
        Ok(Some(Action::Light(n))) => json!(["light", n]),
        Ok(Some(Action::Button(b))) => json!([
            "button",
            match b {
                MouseButton::Left => "mouse_left",
                MouseButton::Right => "mouse_right",
                MouseButton::Middle => "mouse_middle",
            }
        ]),
        Ok(Some(Action::Keys(k))) => {
            json!(["keys", k.iter().map(|k| k.name()).collect::<Vec<_>>()])
        }
    }
}

const PLATFORM_PRESETS: &[&str] = &[
    "Знімок екрана",
    "Показати робочий стіл",
    "Диспетчер завдань",
    "Попереднє вікно (Alt+Tab)",
    "Заблокувати комп'ютер",
];

#[test]
fn parse_matches_python() {
    let mut n = 0;
    for r in rows(include_str!("traces/parse.jsonl")) {
        let text = r["text"].as_str().unwrap();
        let apps: IndexMap<String, String> = r["apps"]
            .as_object()
            .map(|o| {
                o.iter()
                    .map(|(k, v)| (k.clone(), v.as_str().unwrap().to_string()))
                    .collect()
            })
            .unwrap_or_default();
        let got = describe(parse(text, &apps));
        if cfg!(target_os = "macos") && PLATFORM_PRESETS.contains(&text) {
            continue;
        }
        assert_eq!(got, r["result"], "{text:?}");
        n += 1;
    }
    assert!(n > 200);
}

#[cfg(target_os = "macos")]
#[test]
fn macos_presets() {
    let apps = IndexMap::new();
    let keys = |t: &str| describe(parse(t, &apps));
    assert_eq!(
        keys("Знімок екрана"),
        json!(["keys", ["win", "shift", "4"]])
    );
    assert_eq!(keys("Показати робочий стіл"), json!(["keys", ["f11"]]));
    assert_eq!(
        keys("Диспетчер завдань"),
        json!(["run", "/System/Applications/Utilities/Activity Monitor.app"])
    );
    assert_eq!(
        keys("Попереднє вікно (Alt+Tab)"),
        json!(["keys", ["win", "tab"]])
    );
    assert_eq!(
        keys("Заблокувати комп'ютер"),
        json!(["keys", ["ctrl", "win", "q"]])
    );
}

#[test]
fn config_matches_python() {
    let dir = std::env::temp_dir().join(format!("triki-core-config-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("config.json");
    for r in rows(include_str!("traces/config.jsonl")) {
        let _ = std::fs::remove_file(&path);
        if let Some(text) = r["input"].as_str() {
            std::fs::write(&path, text).unwrap();
        }
        let got = config::load(&path);
        if r["crash"].as_bool() == Some(true) {
            assert_eq!(got, config::defaults(), "{}", r["input"]);
            continue;
        }
        assert_eq!(
            serde_json::to_string(&got).unwrap(),
            r["compact"].as_str().unwrap(),
            "{}",
            r["input"]
        );
        assert_eq!(
            config::to_text(&got),
            r["pretty"].as_str().unwrap(),
            "{}",
            r["input"]
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

struct Fake(Arc<Mutex<Vec<(bool, bool)>>>);

impl MouseBackend for Fake {
    fn move_by(&mut self, _: i32, _: i32) {}
    fn button(&mut self, right: bool, down: bool) {
        self.0.lock().unwrap().push((right, down));
    }
    fn wheel(&mut self, _: i32, _: bool) {}
}

fn press_name(p: Option<Press>) -> Value {
    match p {
        None => Value::Null,
        Some(Press::Wait) => json!("wait"),
        Some(Press::Drag) => json!("drag"),
        Some(Press::Used) => json!("used"),
    }
}

#[test]
fn pointer_matches_python() {
    let mut total = 0;
    for case in rows(include_str!("traces/pointer.jsonl")) {
        let name = case["name"].as_str().unwrap();
        for run in case["runs"].as_array().unwrap() {
            let calls = Arc::new(Mutex::new(Vec::new()));
            let p = Pointer::new_idle(Box::new(Fake(calls.clone())));
            p.set_mode(run["mode"].as_str().unwrap());
            p.set_speed(run["speed"].as_i64().unwrap() as i32);
            p.set_up_sign(run["up_sign"].as_i64().unwrap() as i32);
            p.set_mount(f(&run["mount"]));
            let out = run["out"].as_array().unwrap();
            for (i, st) in case["steps"].as_array().unwrap().iter().enumerate() {
                let before = calls.lock().unwrap().len();
                let events: Vec<Value> = if st.as_str() == Some("release") {
                    p.release();
                    vec![]
                } else {
                    let a: [f64; 5] = floats(st);
                    let fr = Frame {
                        gyro: [0.0; 3],
                        accel: [a[0], a[1], a[2]],
                        button: a[3] != 0.0,
                    };
                    p.update(&fr, a[4])
                        .into_iter()
                        .map(|(n, p)| json!([n, p]))
                        .collect()
                };
                let want = &out[i];
                let ctx = format!("{name} {} step {i}", run["mode"]);
                assert_eq!(Value::Array(events), want[0], "{ctx} events");
                let snap = p.snapshot();
                for (label, got, w) in [
                    ("velocity", snap.velocity, &want[1]),
                    ("pending", snap.pending, &want[2]),
                    ("wheel", snap.wheel, &want[3]),
                ] {
                    let w: [f64; 2] = floats(w);
                    assert!(
                        close(got[0], w[0]) && close(got[1], w[1]),
                        "{ctx} {label} {got:?} != {w:?}"
                    );
                }
                assert_eq!(press_name(snap.press), want[4], "{ctx} press");
                let new: Vec<Value> = calls.lock().unwrap()[before..]
                    .iter()
                    .map(|(r, d)| {
                        json!([
                            if *r { "right" } else { "left" },
                            if *d { "down" } else { "up" }
                        ])
                    })
                    .collect();
                assert_eq!(Value::Array(new), want[5], "{ctx} calls");
                total += 1;
            }
        }
    }
    assert!(total > 2000);
}
