use crate::pymath::{dist3, hypot3};
use crate::trackpad::{TOUCH_SIZE, Touch};
use crate::trust::PROOF_SIZE;
use std::collections::HashSet;

pub const RATE: f64 = 52.0;
pub const DT: f64 = 1.0 / RATE;

pub const GESTURES: &[(&str, &str)] = &[
    ("click", "Клік"),
    ("click2", "Подвійний клік"),
    ("click3", "Потрійний клік"),
    ("hold", "Утримання (1 секунда)"),
    ("button_held", "Поки кнопка затиснута"),
    ("rot_right", "Поворот праворуч"),
    ("rot_left", "Поворот ліворуч"),
    ("rot_right_held", "Поворот праворуч із кнопкою"),
    ("rot_left_held", "Поворот ліворуч із кнопкою"),
    ("flip_down", "Перевернув догори дном"),
    ("flip_up", "Повернув назад"),
    ("shake", "Струснув"),
    ("tap", "Тап"),
    ("tap2", "Подвійний тап"),
];

pub fn is_gesture(name: &str) -> bool {
    GESTURES.iter().any(|(id, _)| *id == name)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub gyro: [f64; 3],
    pub accel: [f64; 3],
    pub button: bool,
}

#[derive(Default)]
pub struct FrameParser {
    buf: Vec<u8>,
    phone: bool,
    touches: Vec<Touch>,
    proof: Option<Vec<u8>>,
}

impl FrameParser {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn for_phone() -> Self {
        Self {
            phone: true,
            ..Self::default()
        }
    }

    pub fn take_proof(&mut self) -> Option<Vec<u8>> {
        self.proof.take()
    }

    pub fn take_touches(&mut self) -> Vec<Touch> {
        std::mem::take(&mut self.touches)
    }

    pub fn feed(&mut self, data: &[u8]) -> Vec<Frame> {
        self.buf.extend_from_slice(data);
        let mut frames = Vec::new();
        let mut i = 0;
        while i < self.buf.len() {
            match self.buf[i] {
                0x22 => {
                    if self.buf.len() - i < 14 {
                        break;
                    }
                    let v: Vec<f64> = (0..6)
                        .map(|k| {
                            let at = i + 2 + 2 * k;
                            i16::from_le_bytes([self.buf[at], self.buf[at + 1]]) as f64
                        })
                        .collect();
                    frames.push(Frame {
                        gyro: [v[0] * 0.07, v[1] * 0.07, v[2] * 0.07],
                        accel: [v[3] / 2048.0, v[4] / 2048.0, v[5] / 2048.0],
                        button: self.buf[i + 1] & 1 != 0,
                    });
                    i += 14;
                }
                0x21 => {
                    if self.buf.len() - i < 5 {
                        break;
                    }
                    i += 5;
                }
                0x24 if self.phone => {
                    if self.buf.len() - i < PROOF_SIZE {
                        break;
                    }
                    self.proof = Some(self.buf[i..i + PROOF_SIZE].to_vec());
                    i += PROOF_SIZE;
                }
                0x23 if self.phone => {
                    if self.buf.len() - i < TOUCH_SIZE {
                        break;
                    }
                    self.touches
                        .extend(Touch::parse(&self.buf[i..i + TOUCH_SIZE]));
                    i += TOUCH_SIZE;
                }
                _ => i += 1,
            }
        }
        self.buf.drain(..i);
        frames
    }
}

type Events = Vec<(String, String)>;

fn push(out: &mut Events, name: &str, phase: &str) {
    out.push((name.to_string(), phase.to_string()));
}

pub struct Recognizer {
    pub step: f64,
    pub reverse: bool,
    pub up_sign: i32,
    pub angle: f64,
    pub rate: f64,
    t: f64,
    down: bool,
    down_at: f64,
    used: bool,
    holding: bool,
    clicks: usize,
    released_at: f64,
    still: f64,
    face_down: Option<bool>,
    face_time: f64,
    swing: bool,
    swing_peak: f64,
    swing_low: f64,
    jolts: Vec<f64>,
    shake_until: f64,
    accel: Option<[f64; 3]>,
    quiet: f64,
    spike_at: Option<f64>,
    spike_calm: u32,
    base: [f64; 3],
    restless: f64,
    taps: u32,
    first_tap: f64,
    tap_at: f64,
    button_at: f64,
}

impl Default for Recognizer {
    fn default() -> Self {
        Self::new()
    }
}

impl Recognizer {
    pub const HOLD: f64 = 1.0;
    pub const TOGGLE: f64 = 3.0;
    pub const CLICK_GAP: f64 = 0.35;
    pub const DEADZONE: f64 = 15.0;
    pub const FACE: f64 = 0.7;
    pub const FACE_TIME: f64 = 0.3;
    pub const JOLT: f64 = 0.8;
    pub const JOLTS: usize = 4;
    pub const JOLT_WINDOW: f64 = 1.0;
    pub const SHAKE_PAUSE: f64 = 0.5;
    pub const TAP: f64 = 0.18;
    pub const TAP_GYRO: f64 = 90.0;
    pub const CALM: f64 = 0.08;
    pub const CALM_GYRO: f64 = 45.0;
    pub const BACK: f64 = 0.15;
    pub const TAP_QUIET: f64 = 0.2;
    pub const TAP_LEN: f64 = 0.15;
    pub const TAP_GAP: f64 = 0.4;
    pub const TAP_BUTTON: f64 = 0.3;

    pub fn new() -> Self {
        let mut r = Recognizer {
            step: 15.0,
            reverse: false,
            up_sign: 1,
            angle: 0.0,
            rate: 0.0,
            t: 0.0,
            down: false,
            down_at: 0.0,
            used: false,
            holding: false,
            clicks: 0,
            released_at: 0.0,
            still: 0.0,
            face_down: None,
            face_time: 0.0,
            swing: false,
            swing_peak: 0.0,
            swing_low: 0.0,
            jolts: Vec::new(),
            shake_until: 0.0,
            accel: None,
            quiet: 0.0,
            spike_at: None,
            spike_calm: 0,
            base: [0.0, 0.0, 1.0],
            restless: 0.0,
            taps: 0,
            first_tap: 0.0,
            tap_at: 0.0,
            button_at: -1.0,
        };
        r.reset();
        r
    }

    pub fn reset(&mut self) {
        self.t = 0.0;
        self.down = false;
        self.down_at = 0.0;
        self.used = false;
        self.holding = false;
        self.clicks = 0;
        self.released_at = 0.0;
        self.angle = 0.0;
        self.still = 0.0;
        self.face_down = None;
        self.face_time = 0.0;
        self.swing = false;
        self.swing_peak = 0.0;
        self.swing_low = 0.0;
        self.jolts = Vec::new();
        self.shake_until = 0.0;
        self.rate = 0.0;
        self.accel = None;
        self.quiet = 0.0;
        self.spike_at = None;
        self.spike_calm = 0;
        self.base = [0.0, 0.0, 1.0];
        self.restless = 0.0;
        self.taps = 0;
        self.first_tap = 0.0;
        self.tap_at = 0.0;
        self.button_at = -1.0;
    }

    pub fn update(&mut self, f: &Frame, mapped: &HashSet<String>) -> Events {
        self.t += DT;
        let mut out = Vec::new();
        self.button(f.button, mapped, &mut out);
        let jolt = (hypot3(f.accel) - 1.0).abs();
        let shaken = jolt > Self::JOLT;
        self.shake(jolt, &mut out);
        self.flip(f.accel[2] * self.up_sign as f64, &mut out);
        self.rotate(f.gyro, shaken, mapped, &mut out);
        self.tap(f, mapped, &mut out);
        out
    }

    fn button(&mut self, pressed: bool, mapped: &HashSet<String>, out: &mut Events) {
        let has = |k: &str| mapped.contains(k);
        if pressed != self.down {
            self.button_at = self.t;
        }
        if pressed && !self.down {
            self.down = true;
            self.down_at = self.t;
            self.used = false;
            self.angle = 0.0;
            if has("button_held") {
                self.holding = true;
                self.used = true;
                push(out, "button_held", "down");
            }
        } else if !pressed && self.down {
            self.down = false;
            self.angle = 0.0;
            if self.holding {
                self.holding = false;
                push(out, "button_held", "up");
            }
            let held = self.t - self.down_at;
            let slow_matters = has("hold") || has("rot_right_held") || has("rot_left_held");
            if self.used {
            } else if has("hold") && held >= Self::HOLD {
                self.clicks = 0;
                push(out, "hold", "tap");
            } else if !slow_matters || held < Self::HOLD {
                self.clicks += 1;
                self.released_at = self.t;
            }
        }
        if self.down && !self.used && !has("button_held") && self.t - self.down_at >= Self::TOGGLE {
            self.used = true;
            self.clicks = 0;
            push(out, "control", "tap");
        }
        let longest = if has("click3") {
            3
        } else if has("click2") {
            2
        } else {
            1
        };
        if self.clicks > 0
            && (self.clicks >= longest
                || (!self.down && self.t - self.released_at > Self::CLICK_GAP))
        {
            let name = ["click", "click2", "click3"][(self.clicks - 1).min(2)];
            push(out, name, "tap");
            self.clicks = 0;
        }
    }

    fn rotate(&mut self, gyro: [f64; 3], shaken: bool, mapped: &HashSet<String>, out: &mut Events) {
        let rate = -gyro[2]
            * self.up_sign as f64
            * (if self.face_down == Some(true) {
                -1.0
            } else {
                1.0
            })
            * (if self.reverse { -1.0 } else { 1.0 });
        self.rate = 0.0;
        if shaken || gyro[2].abs() < 0.7 * hypot3(gyro) {
            self.angle = 0.0;
            return;
        }
        if rate.abs() < Self::DEADZONE {
            self.still += DT;
            if self.still > 0.25 {
                self.angle = 0.0;
            }
            return;
        }
        self.still = 0.0;
        self.rate = rate;
        if rate * self.angle < 0.0 {
            self.angle = 0.0;
        }
        self.angle += rate * DT;
        while self.angle.abs() >= self.step {
            let right = self.angle > 0.0;
            self.angle -= self.step.copysign(self.angle);
            let name = if right { "rot_right" } else { "rot_left" };
            if !self.down {
                push(out, name, "tap");
            } else {
                let held = format!("{name}_held");
                if mapped.contains(&held) {
                    self.used = true;
                    push(out, &held, "tap");
                }
            }
        }
    }

    fn flip(&mut self, z: f64, out: &mut Events) {
        let side = if z < -Self::FACE {
            Some(true)
        } else if z > Self::FACE {
            Some(false)
        } else {
            None
        };
        let Some(side) = side else {
            self.face_time = 0.0;
            return;
        };
        if Some(side) == self.face_down {
            self.face_time = 0.0;
            return;
        }
        self.face_time += DT;
        if self.face_time >= Self::FACE_TIME {
            if self.face_down.is_some() {
                push(out, if side { "flip_down" } else { "flip_up" }, "tap");
            }
            self.face_down = Some(side);
            self.face_time = 0.0;
        }
    }

    fn shake(&mut self, jolt: f64, out: &mut Events) {
        let started;
        if self.swing {
            self.swing_peak = self.swing_peak.max(jolt);
            if jolt < self.swing_peak / 2.0 {
                self.swing = false;
                self.swing_low = jolt;
            }
            started = false;
        } else {
            self.swing_low = self.swing_low.min(jolt);
            started = jolt > Self::JOLT.max(self.swing_low * 2.0);
            if started {
                self.swing = true;
                self.swing_peak = jolt;
            }
        }
        if self.t < self.shake_until {
            if jolt > Self::JOLT {
                self.shake_until = self.t + Self::SHAKE_PAUSE;
            }
        } else if started {
            let now = self.t;
            self.jolts.retain(|t| now - t < Self::JOLT_WINDOW);
            self.jolts.push(now);
            if self.jolts.len() >= Self::JOLTS {
                self.jolts.clear();
                self.shake_until = self.t + Self::SHAKE_PAUSE;
                push(out, "shake", "tap");
            }
        }
    }

    fn tap(&mut self, f: &Frame, mapped: &HashSet<String>, out: &mut Events) {
        let last = self.accel.replace(f.accel);
        let Some(last) = last else {
            return;
        };
        let jerk = dist3(f.accel, last);
        let gyro_speed = hypot3(f.gyro);
        let calm = jerk < Self::CALM && gyro_speed < Self::CALM_GYRO;
        if let Some(spike_at) = self.spike_at {
            let back = dist3(f.accel, self.base) < Self::BACK && gyro_speed < Self::CALM_GYRO;
            self.spike_calm = if back { self.spike_calm + 1 } else { 0 };
            let length = self.t - spike_at - self.spike_calm as f64 * DT;
            if length > Self::TAP_LEN {
                self.spike_at = None;
                self.taps = 0;
                self.quiet = 0.0;
                return;
            }
            if self.spike_calm < 2 {
                return;
            }
            let started = spike_at;
            self.spike_at = None;
            self.quiet = 2.0 * DT;
            if self.taps == 0 {
                self.first_tap = started;
            }
            self.taps += 1;
            self.tap_at = self.t;
            self.restless = 0.0;
        } else if (jerk > Self::TAP || gyro_speed > Self::TAP_GYRO)
            && self.quiet
                >= (if self.taps == 0 {
                    Self::TAP_QUIET
                } else {
                    2.0 * DT
                })
        {
            self.spike_at = Some(self.t);
            self.spike_calm = 0;
            self.base = last;
            return;
        } else if calm {
            self.quiet += DT;
        } else {
            self.quiet = 0.0;
            self.restless += DT;
            if self.restless > 0.1 {
                self.taps = 0;
            }
        }
        if self.taps == 0 {
            return;
        }
        let wait = if mapped.contains("tap2") && self.taps == 1 {
            Self::TAP_GAP
        } else {
            0.15
        };
        if self.taps < 2 && self.t - self.tap_at < wait {
            return;
        }
        let count = self.taps;
        self.taps = 0;
        let near_button = self.down || self.button_at > self.first_tap - Self::TAP_BUTTON;
        if count <= 2 && !near_button && self.t >= self.shake_until {
            push(out, if count == 1 { "tap" } else { "tap2" }, "tap");
        }
    }
}
