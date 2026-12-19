use std::sync::{Arc, Mutex};
use triki_core::gestures::{DT, Frame, RATE};
use triki_core::mouse::{MouseBackend, Pointer};

#[derive(Default)]
struct State {
    calls: Vec<(&'static str, &'static str)>,
    x: i64,
    y: i64,
    wheels: [i64; 2],
}

struct Fake(Arc<Mutex<State>>);

impl MouseBackend for Fake {
    fn move_by(&mut self, dx: i32, dy: i32) {
        let mut s = self.0.lock().unwrap();
        s.x += dx as i64;
        s.y += dy as i64;
    }
    fn button(&mut self, right: bool, down: bool) {
        self.0.lock().unwrap().calls.push((
            if right { "right" } else { "left" },
            if down { "down" } else { "up" },
        ));
    }
    fn wheel(&mut self, delta: i32, sideways: bool) {
        self.0.lock().unwrap().wheels[sideways as usize] += delta as i64;
    }
}

fn lean(degrees: f64, toward: &str) -> [f64; 3] {
    let (s, c) = (degrees.to_radians().sin(), degrees.to_radians().cos());
    match toward {
        "right" => [-s, 0.0, c],
        "forward" => [0.0, -s, c],
        _ => [0.0, 0.0, 1.0],
    }
}

struct T {
    p: Pointer,
    s: Arc<Mutex<State>>,
}

fn setup() -> T {
    let s = Arc::new(Mutex::new(State::default()));
    T {
        p: Pointer::new_idle(Box::new(Fake(s.clone()))),
        s,
    }
}

impl T {
    fn play(&self, seconds: f64, accel: [f64; 3], button: bool, rate: f64) {
        for _ in 0..(seconds * RATE).round_ties_even() as usize {
            self.p.update(
                &Frame {
                    gyro: [0.0; 3],
                    accel,
                    button,
                },
                rate,
            );
        }
    }

    fn flush(&self) {
        let mut rest = [0.0, 0.0];
        for _ in 0..3 {
            self.p.tick(0.06, &mut rest);
        }
    }

    fn calls(&self) -> Vec<(&'static str, &'static str)> {
        self.s.lock().unwrap().calls.clone()
    }

    fn clear(&self) {
        self.s.lock().unwrap().calls.clear();
    }
}

const FLAT: [f64; 3] = [0.0, 0.0, 1.0];

#[test]
fn off_does_nothing() {
    let t = setup();
    t.play(1.0, lean(30.0, "right"), true, 0.0);
    assert!(t.calls().is_empty());
    assert_eq!(t.p.snapshot().velocity, [0.0, 0.0]);
}

#[test]
fn tilt_steers_like_a_joystick() {
    let t = setup();
    t.p.set_mode("tilt");
    t.play(0.1, lean(3.0, "right"), false, 0.0);
    assert_eq!(t.p.snapshot().velocity, [0.0, 0.0]);
    t.play(0.1, lean(25.0, "right"), false, 0.0);
    let [vx, vy] = t.p.snapshot().velocity;
    assert!(vx > 300.0);
    assert!(vy.abs() < 1e-7);
    t.play(0.1, lean(25.0, "forward"), false, 0.0);
    assert!(t.p.snapshot().velocity[1] < -300.0);
    t.play(0.1, [0.0, 0.0, -1.0], false, 0.0);
    assert_eq!(t.p.snapshot().velocity, [0.0, 0.0]);
}

#[test]
fn letter_turned_in_the_case() {
    let t = setup();
    t.p.set_mode("tilt");
    t.p.set_mount(90.0);
    t.play(0.1, lean(25.0, "right"), false, 0.0);
    let [vx, vy] = t.p.snapshot().velocity;
    assert!(vx.abs() < 1.0);
    assert!(vy.abs() > 300.0);
}

#[test]
fn click_hold_and_drag() {
    let t = setup();
    t.p.set_mode("tilt");
    t.play(0.1, FLAT, true, 0.0);
    t.play(0.2, FLAT, false, 0.0);
    assert_eq!(t.calls(), [("left", "down"), ("left", "up")]);
    t.clear();
    t.play(1.3, FLAT, true, 0.0);
    t.play(0.2, FLAT, false, 0.0);
    assert_eq!(t.calls(), [("right", "down"), ("right", "up")]);
    t.clear();
    t.play(3.2, FLAT, true, 0.0);
    t.play(0.2, FLAT, false, 0.0);
    assert!(t.calls().is_empty());
    t.play(0.1, FLAT, true, 0.0);
    t.play(0.5, lean(30.0, "right"), true, 0.0);
    assert_eq!(t.calls(), [("left", "down")]);
    t.play(0.1, FLAT, false, 0.0);
    assert_eq!(t.calls(), [("left", "down"), ("left", "up")]);
}

#[test]
fn turning_scrolls_in_tilt_mode() {
    let t = setup();
    t.p.set_mode("tilt");
    t.play(15.0 / 90.0, FLAT, false, 90.0);
    t.flush();
    assert!((t.s.lock().unwrap().wheels[0] + 120).abs() <= 8);
    t.play(0.05, FLAT, true, 0.0);
    t.play(15.0 / 90.0, FLAT, true, -90.0);
    t.play(0.1, FLAT, false, 0.0);
    t.flush();
    assert!(t.s.lock().unwrap().wheels[1] < -80);
    assert!(!t.calls().contains(&("left", "down")));
}

#[test]
fn turn_mode() {
    let t = setup();
    t.p.set_mode("turn");
    t.play(0.5, FLAT, false, 60.0);
    t.flush();
    assert!((t.s.lock().unwrap().x - 150).abs() <= 3);
    t.play(0.5, FLAT, true, -60.0);
    t.play(0.1, FLAT, false, 0.0);
    t.flush();
    assert!((t.s.lock().unwrap().y + 150).abs() <= 3);
    assert!(t.calls().is_empty());
    t.play(0.1, FLAT, true, 0.0);
    t.play(0.1, FLAT, false, 0.0);
    assert_eq!(t.calls(), [("left", "down"), ("left", "up")]);
}

#[test]
fn release_lets_go_of_a_drag() {
    let t = setup();
    t.p.set_mode("tilt");
    t.play(0.6, lean(30.0, "right"), true, 0.0);
    t.p.release();
    assert_eq!(t.calls(), [("left", "down"), ("left", "up")]);
}

#[test]
fn own_thread_moves_the_cursor_and_closes() {
    let s = Arc::new(Mutex::new(State::default()));
    let p = Pointer::new(Box::new(Fake(s.clone())));
    p.set_mode("turn");
    for _ in 0..30 {
        p.update(
            &Frame {
                gyro: [0.0; 3],
                accel: FLAT,
                button: false,
            },
            60.0,
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    std::thread::sleep(std::time::Duration::from_millis(150));
    p.close();
    let x = s.lock().unwrap().x;
    let expected = (30.0 * 60.0 * DT * 5.0) as i64;
    assert!((x - expected).abs() <= 10, "{x} vs {expected}");
}
