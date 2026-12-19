use std::collections::HashSet;
use triki_core::gestures::{DT, Frame, FrameParser, RATE, Recognizer};

fn raw(gyro: [i16; 3], accel: [i16; 3], button: bool) -> Vec<u8> {
    let mut v = vec![0x22, button as u8];
    for x in gyro.iter().chain(accel.iter()) {
        v.extend_from_slice(&x.to_le_bytes());
    }
    v
}

#[derive(Clone, Copy)]
struct P {
    gz: f64,
    z: f64,
    button: bool,
    gyro: Option<[f64; 3]>,
    accel: Option<[f64; 3]>,
}

impl P {
    fn new() -> P {
        P {
            gz: 0.0,
            z: 1.0,
            button: false,
            gyro: None,
            accel: None,
        }
    }
    fn gz(mut self, v: f64) -> P {
        self.gz = v;
        self
    }
    fn z(mut self, v: f64) -> P {
        self.z = v;
        self
    }
    fn btn(mut self) -> P {
        self.button = true;
        self
    }
    fn gyro(mut self, v: [f64; 3]) -> P {
        self.gyro = Some(v);
        self
    }
    fn accel(mut self, v: [f64; 3]) -> P {
        self.accel = Some(v);
        self
    }
}

struct Sim {
    r: Recognizer,
    mapped: HashSet<String>,
    events: Vec<(String, String)>,
}

fn sim(mapped: &[&str]) -> Sim {
    let mut s = Sim {
        r: Recognizer::new(),
        mapped: mapped.iter().map(|m| m.to_string()).collect(),
        events: vec![],
    };
    s.play(0.5, P::new());
    s
}

impl Sim {
    fn play(&mut self, seconds: f64, p: P) -> &mut Sim {
        let f = Frame {
            gyro: p.gyro.unwrap_or([0.0, 0.0, p.gz]),
            accel: p.accel.unwrap_or([0.0, 0.0, p.z]),
            button: p.button,
        };
        for _ in 0..(seconds * RATE).round_ties_even() as usize {
            let ev = self.r.update(&f, &self.mapped);
            self.events.extend(ev);
        }
        self
    }

    fn names(&self) -> Vec<&str> {
        self.events.iter().map(|(n, _)| n.as_str()).collect()
    }
}

fn pair(a: &str, b: &str) -> (String, String) {
    (a.to_string(), b.to_string())
}

#[test]
fn parser_split_at_any_byte() {
    let mut data = vec![0x21, 0, 0, 0, 0];
    data.extend(raw([100, 0, -100], [0, 0, 2048], true));
    data.extend([0x89, 0x01]);
    data.extend(raw([0; 3], [0, 0, 2048], false));
    for cut in 0..=data.len() {
        let mut p = FrameParser::new();
        let mut frames = p.feed(&data[..cut]);
        frames.extend(p.feed(&data[cut..]));
        assert_eq!(
            frames.iter().map(|f| f.button).collect::<Vec<_>>(),
            [true, false],
            "{cut}"
        );
        assert!((frames[0].gyro[0] - 7.0).abs() < 1e-6);
        assert_eq!(frames[0].accel, [0.0, 0.0, 1.0]);
    }
}

#[test]
fn click_is_instant_when_double_not_mapped() {
    let mut s = sim(&["click"]);
    s.play(0.1, P::new().btn()).play(0.02, P::new());
    assert_eq!(s.names(), ["click"]);
}

#[test]
fn slow_press_is_still_a_click() {
    let mut s = sim(&["click"]);
    s.play(1.5, P::new().btn()).play(0.1, P::new());
    assert_eq!(s.names(), ["click"]);
}

#[test]
fn series() {
    for (n, name) in [(1, "click"), (2, "click2"), (3, "click3")] {
        let mut s = sim(&["click", "click2", "click3"]);
        for _ in 0..n {
            s.play(0.1, P::new().btn()).play(0.1, P::new());
        }
        s.play(1.0, P::new());
        assert_eq!(s.names(), [name]);
    }
}

#[test]
fn hold_fires_on_release() {
    let mut s = sim(&["click", "hold"]);
    s.play(1.5, P::new().btn());
    assert!(s.names().is_empty());
    s.play(0.1, P::new());
    assert_eq!(s.names(), ["hold"]);
}

#[test]
fn three_seconds_toggle_control() {
    let mut s = sim(&["click", "hold"]);
    s.play(3.2, P::new().btn());
    assert_eq!(s.names(), ["control"]);
    s.play(1.0, P::new());
    assert_eq!(s.names(), ["control"]);
    let mut s = sim(&["button_held"]);
    s.play(5.0, P::new().btn()).play(1.0, P::new());
    assert!(!s.names().contains(&"control"));
}

#[test]
fn hold_replaces_click() {
    let mut s = sim(&["click", "hold"]);
    s.play(1.5, P::new().btn()).play(1.0, P::new());
    assert_eq!(s.names(), ["hold"]);
}

#[test]
fn push_to_talk() {
    let mut s = sim(&["button_held", "click"]);
    s.play(1.0, P::new().btn()).play(1.0, P::new());
    assert_eq!(
        s.events,
        [pair("button_held", "down"), pair("button_held", "up")]
    );
}

#[test]
fn rotation_steps_and_direction() {
    assert_eq!(
        sim(&["rot_right"]).play(1.0, P::new().gz(-92.0)).names(),
        ["rot_right"; 6]
    );
    assert_eq!(
        sim(&["rot_left"]).play(1.0, P::new().gz(92.0)).names(),
        ["rot_left"; 6]
    );
    let mut s = sim(&[]);
    s.r.reverse = true;
    assert_eq!(s.play(1.0, P::new().gz(92.0)).names(), ["rot_right"; 6]);
}

#[test]
fn direction_is_same_seen_from_above_when_face_down() {
    let mut s = sim(&[]);
    s.play(1.0, P::new().z(-1.0));
    s.events.clear();
    s.play(1.0, P::new().z(-1.0).gz(92.0));
    let names: HashSet<&str> = s.names().into_iter().collect();
    assert_eq!(names, HashSet::from(["rot_right"]));
}

#[test]
fn drift_and_tiny_moves_do_nothing() {
    assert!(sim(&[]).play(60.0, P::new().gz(3.0)).names().is_empty());
    let mut s = sim(&[]);
    for _ in 0..20 {
        s.play(0.1, P::new().gz(90.0)).play(0.5, P::new());
    }
    assert!(s.names().is_empty());
}

#[test]
fn rotation_with_button_is_not_a_click() {
    let mut s = sim(&["click", "rot_right_held"]);
    s.play(0.3, P::new().gz(-100.0).btn()).play(1.0, P::new());
    let names: HashSet<&str> = s.names().into_iter().collect();
    assert_eq!(names, HashSet::from(["rot_right_held"]));
}

#[test]
fn flip_there_and_back() {
    let mut s = sim(&[]);
    for z in [-1.0, 1.0] {
        s.play(
            0.3,
            P::new().gyro([600.0, 0.0, 50.0]).accel([0.0, 1.0, 0.0]),
        )
        .play(1.0, P::new().z(z));
    }
    assert_eq!(s.names(), ["flip_down", "flip_up"]);
}

#[test]
fn calibrated_upside_down() {
    let mut s = sim(&[]);
    s.r.up_sign = -1;
    s.r.reset();
    assert!(s.play(1.0, P::new().z(-1.0)).names().is_empty());
    assert_eq!(s.play(1.0, P::new().z(1.0)).names(), ["flip_down"]);
}

#[test]
fn shake_once_and_no_rotation() {
    let mut s = sim(&[]);
    for _ in 0..5 {
        s.play(0.08, P::new().accel([2.5, 0.0, 1.0]).gz(300.0))
            .play(0.08, P::new().accel([0.3, 0.0, 1.0]).gz(40.0));
    }
    assert_eq!(s.names(), ["shake"]);
}

#[test]
fn real_shake() {
    let recorded = [
        2.3, 3.5, 3.8, 2.8, 3.9, 7.4, 11.0, 7.0, 2.6, 2.1, 2.9, 4.4, 5.2, 4.8, 3.2, 2.6, 5.3, 11.6,
        10.2, 5.0, 4.4, 5.9, 8.3, 7.6, 4.6, 3.1, 3.7, 6.9, 12.9, 10.1, 4.6, 3.6, 4.3, 6.9, 7.8,
        5.7, 3.2, 2.8, 4.9, 10.0, 11.3, 6.2, 4.1, 4.1, 6.3, 7.2, 4.9, 2.9, 2.0, 2.1, 3.2, 5.4, 8.2,
        8.1, 4.4, 2.3,
    ];
    let mut s = sim(&[]);
    for _ in 0..2 {
        for a in recorded {
            s.play(DT, P::new().accel([0.0, 0.0, a]));
        }
        s.play(1.5, P::new());
    }
    assert_eq!(s.names(), ["shake", "shake"]);
}

#[test]
fn single_bump_is_not_a_shake() {
    let mut s = sim(&[]);
    s.play(0.05, P::new().accel([0.0, 0.0, 4.0]))
        .play(1.0, P::new());
    assert!(!s.names().contains(&"shake"));
}

const KNOCK: [f64; 3] = [0.35, 0.2, 1.55];

fn knock(s: &mut Sim, button: bool) {
    let mut p = P::new();
    p.button = button;
    s.play(DT, p.accel(KNOCK))
        .play(DT, p.accel([0.1, 0.0, 0.8]));
}

#[test]
fn tap() {
    let mut s = sim(&["tap"]);
    knock(&mut s, false);
    s.play(0.5, P::new());
    assert_eq!(s.names(), ["tap"]);
}

#[test]
fn double_tap() {
    let mut s = sim(&["tap", "tap2"]);
    knock(&mut s, false);
    s.play(0.2, P::new());
    knock(&mut s, false);
    s.play(0.6, P::new());
    assert_eq!(s.names(), ["tap2"]);
}

#[test]
fn one_tap_waits_for_second_only_when_it_matters() {
    let mut s = sim(&["tap", "tap2"]);
    knock(&mut s, false);
    s.play(0.2, P::new());
    assert!(s.names().is_empty());
    s.play(0.4, P::new());
    assert_eq!(s.names(), ["tap"]);
}

#[test]
fn button_press_is_not_a_tap() {
    let mut s = sim(&["tap", "click"]);
    knock(&mut s, true);
    s.play(0.1, P::new().btn()).play(0.5, P::new());
    assert_eq!(s.names(), ["click"]);
}

#[test]
fn moving_or_shaking_is_not_a_tap() {
    let mut s = sim(&["tap", "shake"]);
    for i in 0..30 {
        s.play(
            DT,
            P::new().accel([if i % 3 == 0 { 1.8 } else { -0.4 }, 0.0, 1.0]),
        );
    }
    s.play(1.0, P::new());
    assert_eq!(s.names(), ["shake"]);
    let mut s = sim(&["tap"]);
    for i in 0..20 {
        let i = i as f64;
        s.play(
            DT,
            P::new()
                .accel([0.05 * i, 0.2, 1.0 + 0.03 * i])
                .gyro([80.0, 20.0, 0.0]),
        );
    }
    assert!(s.play(1.0, P::new()).names().is_empty());
}

#[test]
fn soft_tap_and_side_tap() {
    let mut s = sim(&["tap"]);
    s.play(DT, P::new().accel([0.12, 0.05, 1.17]))
        .play(0.5, P::new());
    assert_eq!(s.names(), ["tap"]);
    let mut s = sim(&["tap"]);
    s.play(
        DT,
        P::new().gyro([150.0, -40.0, 30.0]).accel([0.03, 0.0, 1.02]),
    )
    .play(DT, P::new().gyro([-60.0, 10.0, 0.0]))
    .play(0.5, P::new());
    assert_eq!(s.names(), ["tap"]);
}

#[test]
fn desk_vibration_is_not_a_tap() {
    let mut s = sim(&["tap"]);
    for i in 0..100 {
        let a = (i % 3) as f64 - 1.0;
        s.play(
            DT,
            P::new()
                .accel([0.02 * a, 0.0, 1.0 + 0.04 * (i % 2) as f64])
                .gyro([3.0 * (i % 2) as f64, 0.0, 0.0]),
        );
    }
    assert!(s.play(0.5, P::new()).names().is_empty());
}

#[test]
fn rate_follows_turning() {
    let mut s = sim(&[]);
    s.play(0.2, P::new().gz(-90.0));
    assert!((s.r.rate - 90.0).abs() < 1e-7);
    assert_eq!(s.play(0.1, P::new().gz(5.0)).r.rate, 0.0);
}
