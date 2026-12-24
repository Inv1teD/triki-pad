use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use triki_window::{Feed, Incoming, Link, SystemHost, proto};

const NOTHING: &str = "— нічого —";
const RUN: &str = "Запустити: ";
const NEXT: &str = "Наступний профіль";
const MOUSE: &str = "Мишка: увімкнути / вимкнути";

fn hello(lang: &str, mouse: bool) -> Value {
    let mut presets: Vec<String> = (13..=24).map(|n| format!("F{n}")).collect();
    presets.extend(
        [
            "Гучність +",
            "Гучність −",
            "Вимкнути / увімкнути звук",
            "Пауза / відтворення",
            "Наступний трек",
            "Попередній трек",
            "Прокрутка вгору",
            "Прокрутка вниз",
            "Знімок екрана",
            "Показати робочий стіл",
            "Диспетчер завдань",
            "Попереднє вікно (Alt+Tab)",
            "Заблокувати комп'ютер",
            "Підсвітка клавіатури +",
            "Підсвітка клавіатури −",
            "Лівий клік мишею",
            "Правий клік мишею",
            "Середній клік мишею",
            NEXT,
            MOUSE,
        ]
        .map(String::from),
    );
    presets.extend((1..=12).map(|n| format!("F{n}")));
    json!({
        "type": "hello",
        "gestures": {
            "click": "Клік", "click2": "Подвійний клік", "click3": "Потрійний клік", "hold": "Утримання",
            "button_held": "Поки кнопка затиснута", "rot_right": "Поворот праворуч", "rot_left": "Поворот ліворуч",
            "rot_right_held": "Поворот праворуч із кнопкою", "rot_left_held": "Поворот ліворуч із кнопкою",
            "flip_down": "Перевернув догори дном", "flip_up": "Повернув назад", "shake": "Струснув",
            "tap": "Тап", "tap2": "Подвійний тап"
        },
        "nothing": NOTHING, "run": RUN, "next": NEXT, "mouse": MOUSE,
        "mouse_taken": ["button_held", "rot_left", "rot_right", "rot_left_held", "rot_right_held"],
        "most_profiles": 6,
        "langs": {"uk": "Українська", "en": "English"},
        "presets": presets,
        "config": config(lang, mouse),
        "problems": {"click3": "Не знаю клавіші «foo»"},
    })
}

fn config(lang: &str, mouse: bool) -> Value {
    json!({
        "enabled": true, "step": 15, "reverse": false, "up_sign": 1, "lang": lang, "mount": 0.0,
        "profiles": [
            {"name": "", "actions": {
                "click": "F13", "click2": "Пауза / відтворення", "hold": "Знімок екрана", "rot_left": "Попередній трек",
                "rot_right": "Наступний трек", "rot_left_held": "Гучність −", "rot_right_held": "Гучність +",
                "flip_down": "Вимкнути / увімкнути звук", "shake": "ctrl+shift+m", "tap": format!("{RUN}Safari"),
                "tap2": "https://github.com/anthropics"
            }},
            {"name": "Гра", "actions": {}}
        ],
        "profile": 0, "switch": "", "mouse": mouse, "mouse_by": "tilt", "mouse_speed": 5,
        "apps": {"Safari": "/Applications/Safari.app"}, "caps": {}
    })
}

fn state(phone: bool) -> Value {
    if phone {
        return json!({"type": "state", "state": "connected", "text": "Підключено", "toggle": "Відключити iPhone",
                      "name": "iPhone", "battery": 64, "trackpad": true});
    }
    json!({"type": "state", "state": "connected", "text": "Підключено", "toggle": "Відключити кришечку",
           "name": "Triki 4F2A", "battery": 78})
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let arg = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let lang = arg("--lang").unwrap_or_else(|| "en".into());
    let shot = arg("--shot");
    let open = arg("--open");
    let query = arg("--query");
    let mouse = args.iter().any(|a| a == "--mouse");
    let asleep = args.iter().any(|a| a == "--asleep");
    let still = args.iter().any(|a| a == "--still");
    let phone = args.iter().any(|a| a == "--phone");
    let trust = args.iter().any(|a| a == "--trust");
    let quiet = args.iter().any(|a| a == "--quiet");

    let out: proto::Sink = Arc::new(|v: Value| eprintln!("reply: {v}"));
    let start: Box<dyn FnOnce(Feed) + Send> = Box::new(move |feed: Feed| {
        std::thread::spawn(move || {
            feed.push(Incoming::Message(hello(&lang, mouse)));
            if asleep {
                feed.push(Incoming::Message(
                    json!({"type": "state", "state": "searching", "text": "Шукаю…",
                    "toggle": "Відключити кришечку", "name": "", "battery": null}),
                ));
            } else {
                feed.push(Incoming::Message(state(phone)));
            }
            if trust {
                feed.push(Incoming::Message(
                    json!({"type": "trust", "code": "482913"}),
                ));
            }
            std::thread::sleep(Duration::from_millis(300));
            if let Some(open) = open {
                let mut message = json!({"type": "debug", "open": open, "gesture": "click"});
                if let Some(q) = query {
                    message["query"] = Value::String(q);
                }
                feed.push(Incoming::Message(message));
            }
            let mut n = 0u64;
            loop {
                std::thread::sleep(Duration::from_micros(19230));
                n += 1;
                if still {
                    let noise = |k: u64| {
                        let x = (n
                            .wrapping_mul(6364136223846793005)
                            .wrapping_add(k * 1442695040888963407)
                            >> 33) as f64;
                        x / (1u64 << 31) as f64 - 0.5
                    };
                    let r = |v: f64, d: f64| (v * d).round() / d;
                    feed.push(Incoming::Frame([
                        r(0.4 + noise(1) * 0.6, 100.0),
                        r(-0.2 + noise(2) * 0.6, 100.0),
                        r(0.1 + noise(3) * 0.6, 100.0),
                        r(noise(4) * 0.006, 1000.0),
                        r(noise(5) * 0.006, 1000.0),
                        r(1.0 + noise(6) * 0.006, 1000.0),
                        0.0,
                        0.0,
                    ]));
                } else if !asleep {
                    let t = n as f64 / 52.0;
                    let wobble = (t * 0.7).sin() * 25.0;
                    feed.push(Incoming::Frame([wobble, 0.5, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0]));
                }
                if quiet {
                    continue;
                }
                if n % 260 == 130 {
                    feed.push(Incoming::Message(
                        json!({"type": "gesture", "name": "click", "phase": "fire", "sent": true}),
                    ));
                }
                if n.is_multiple_of(260) {
                    feed.push(Incoming::Message(json!({"type": "gesture", "name": "click3", "phase": "fire", "sent": false})));
                }
            }
        });
    });
    let mut link = Link::new(out, Arc::new(SystemHost), start);
    link.screenshot = shot.map(Into::into);
    if let Err(e) = triki_window::run_with(link) {
        eprintln!("window failed: {e}");
    }
}
