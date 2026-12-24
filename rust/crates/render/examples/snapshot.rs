use std::path::PathBuf;
use std::sync::Arc;
use triki_render::headless::Headless;
use triki_render::wgpu;
use triki_render::{CapScene, Device, Reaction};

const W: u32 = 1280;
const H: u32 = 800;
const REST: [f64; 6] = [0.0, 0.0, 0.0, 0.0, 0.0, 1.0];

fn scene() -> CapScene {
    let mut s = CapScene::new();
    s.resize(W as f32, H as f32, egui::pos2(640.0, 400.0), 150.0);
    s
}

fn settle(s: &mut CapScene, frame: [f64; 6], n: usize, steps: usize) {
    s.asleep = false;
    s.searching = false;
    for _ in 0..n {
        s.motion.push(frame, 0.0);
    }
    for _ in 0..steps {
        s.step(1.0 / 60.0);
    }
}

fn pose(name: &str) -> CapScene {
    let mut s = scene();
    match name {
        "rest" => settle(&mut s, REST, 40, 120),
        "tilt" => settle(&mut s, [0.0, 0.0, 0.0, 0.35, -0.25, 0.9], 40, 120),
        "flip" => settle(&mut s, [0.0, 0.0, 0.0, 0.05, 0.0, -1.0], 40, 120),
        "press" => {
            settle(&mut s, REST, 40, 120);
            s.set_pressed(true);
            for _ in 0..18 {
                s.step(1.0 / 60.0);
            }
        }
        "waves" => {
            settle(&mut s, REST, 40, 120);
            s.waves.add(1.0);
            s.waves.add(0.5);
            for _ in 0..12 {
                s.step(1.0 / 60.0);
            }
        }
        "dial" => {
            settle(&mut s, REST, 40, 120);
            for k in 0..30 {
                s.motion
                    .push([0.0, 0.0, 70.0, 0.0, 0.0, 1.0], 0.1 + k as f64 * 0.02);
                s.step(1.0 / 52.0);
            }
        }
        _ => {
            s.asleep = true;
            s.searching = true;
            for _ in 0..90 {
                s.step(1.0 / 60.0);
            }
        }
    }
    s
}

const PHONE: [&str; 13] = [
    "rest",
    "tilt",
    "flip",
    "press",
    "waves",
    "dial",
    "asleep",
    "wake",
    "shake",
    "swap_out",
    "swap_in",
    "back_flat",
    "back_three_quarter",
];

fn phone(name: &str) -> CapScene {
    let mut s = scene();
    s.set_device(Device::Phone);
    let run = |s: &mut CapScene, n: usize| {
        for _ in 0..n {
            s.step(1.0 / 60.0);
        }
    };
    match name {
        "tilt" => settle(&mut s, [0.0, 0.0, 0.0, 0.35, -0.25, 0.9], 40, 120),
        "flip" | "back_flat" => settle(&mut s, [0.0, 0.0, 0.0, 0.05, 0.0, -1.0], 40, 120),
        "back_three_quarter" => {
            settle(&mut s, [0.0, 0.0, 0.0, 0.55, 0.35, -0.75], 40, 120);
            s.motion.q = s.motion.q.map(|q| glam::DQuat::from_rotation_z(0.6) * q);
        }
        "asleep" => {
            s.searching = true;
            run(&mut s, 90);
        }
        "wake" => settle(&mut s, REST, 40, 13),
        "dial" => {
            settle(&mut s, REST, 40, 120);
            for k in 0..30 {
                s.motion
                    .push([0.0, 0.0, 70.0, 0.0, 0.0, 1.0], 0.1 + k as f64 * 0.02);
                if k == 24 {
                    s.motion.mark();
                }
                s.step(1.0 / 52.0);
            }
        }
        _ => settle(&mut s, REST, 40, 120),
    }
    match name {
        "press" => {
            s.set_pressed(true);
            run(&mut s, 12);
        }
        "waves" => {
            s.waves.add(1.0);
            run(&mut s, 24);
        }
        "shake" => {
            s.react(Reaction::Shake);
            run(&mut s, 4);
        }
        "swap_out" => {
            s.set_device(Device::Cap);
            run(&mut s, 8);
        }
        "swap_in" => {
            s.set_device(Device::Cap);
            run(&mut s, 27);
        }
        _ => {}
    }
    if name.starts_with("back") {
        s.resize(W as f32, H as f32, egui::pos2(640.0, 400.0), 300.0);
    }
    s
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let dir = PathBuf::from(
        args.get(1)
            .map(String::as_str)
            .unwrap_or("target/tmp/render"),
    );
    let only = args.get(2).cloned();
    let _ = std::fs::create_dir_all(&dir);

    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
            .expect("adapter");
    println!("adapter: {}", adapter.get_info().name);
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
            .expect("device");
    let mut r = Headless::new(Arc::new(device), Arc::new(queue));

    for name in ["rest", "tilt", "flip", "press", "waves", "dial", "asleep"] {
        if only.as_deref().is_some_and(|o| o != name && o != "perf") {
            continue;
        }
        let s = pose(name);
        let rgba = r.render(&s, W, H).expect("render");
        let path = dir.join(format!("rust_{name}.png"));
        image::save_buffer(&path, &rgba, W, H, image::ColorType::Rgba8).expect("png");
        println!("wrote {}", path.display());
    }

    for name in PHONE {
        if only.as_deref().is_some_and(|o| o != "phone" && o != name) {
            continue;
        }
        let rgba = r.render(&phone(name), W, H).expect("render");
        let path = dir.join(format!("phone_{name}.png"));
        image::save_buffer(&path, &rgba, W, H, image::ColorType::Rgba8).expect("png");
        println!("wrote {}", path.display());
    }

    if only.as_deref() == Some("perf") {
        let mut s = pose("press");
        s.waves.add(1.0);
        let (pw, ph) = (2560u32, 1600u32);
        s.resize(pw as f32, ph as f32, egui::pos2(1280.0, 800.0), 300.0);
        let t = r.time_frames(&s, pw, ph, 300).expect("time");
        println!(
            "300 frames at {pw}x{ph}: {:?} total, {:.2} ms/frame",
            t,
            t.as_secs_f64() * 1000.0 / 300.0
        );
    }
}
