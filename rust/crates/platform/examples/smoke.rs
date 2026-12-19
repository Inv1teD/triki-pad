//! Ручна перевірка. Нічого не запускається автоматично; події клавіатури й миші надсилаються лише за командою.
//!   cargo run -p triki-platform --example smoke -- apps
//!   cargo run -p triki-platform --example smoke -- icon /System/Applications/Calculator.app /tmp/icon.ppm
//!   cargo run -p triki-platform --example smoke -- permission
//!   cargo run -p triki-platform --example smoke -- keys      (натискає Shift і відпускає)
//!   cargo run -p triki-platform --example smoke -- volume    (гучність + і −)
//!   cargo run -p triki-platform --example smoke -- mouse     (зсуває курсор на 40 пікселів і назад)
//!   cargo run -p triki-platform --example smoke -- scroll
//!   cargo run -p triki-platform --example smoke -- launch /System/Applications/Calculator.app
use std::{thread::sleep, time::Duration};
use triki_platform::{SystemKeys, SystemMouse};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("apps") => {
            for (name, target) in triki_platform::installed_apps() {
                println!("{name}\t{target}");
            }
        }
        Some("icon") => {
            let (w, h, rgba) = triki_platform::app_icon(&args[1], 64).expect("немає іконки");
            let mut ppm = format!("P6\n{w} {h}\n255\n").into_bytes();
            for px in rgba.as_chunks::<4>().0 {
                let a = u32::from(px[3]);
                for c in &px[..3] {
                    ppm.push(((u32::from(*c) * a + 200 * (255 - a)) / 255) as u8);
                }
            }
            std::fs::write(&args[2], ppm).expect("запис");
        }
        Some("permission") => println!("{}", triki_platform::input_allowed(true)),
        Some("keys") => {
            let mut keys = SystemKeys::new();
            keys.key("shift", true).unwrap();
            sleep(Duration::from_millis(100));
            keys.key("shift", false).unwrap();
        }
        Some("volume") => {
            let mut keys = SystemKeys::new();
            for name in ["volume_up", "volume_down"] {
                keys.key(name, true).unwrap();
                keys.key(name, false).unwrap();
                sleep(Duration::from_millis(300));
            }
        }
        Some("mouse") => {
            let mut mouse = SystemMouse::new();
            mouse.move_by(40, 0);
            sleep(Duration::from_millis(300));
            mouse.move_by(-40, 0);
        }
        Some("scroll") => {
            let mut mouse = SystemMouse::new();
            mouse.wheel(120, false);
            sleep(Duration::from_millis(300));
            mouse.wheel(-120, false);
        }
        Some("launch") => triki_platform::launch(&args[1]).expect("не запустилось"),
        _ => eprintln!("див. коментар на початку файлу"),
    }
}
