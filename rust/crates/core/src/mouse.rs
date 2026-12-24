use crate::gestures::{DT, Frame};
use crate::pymath::hypot2;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub const MODES: &[&str] = &["tilt", "turn"];
pub const BUTTON: &[&str] = &["click", "click2", "click3", "hold", "button_held"];
pub const TURNS: &[&str] = &["rot_right", "rot_left", "rot_right_held", "rot_left_held"];
pub const TAKEN: &[&str] = &[
    "click",
    "click2",
    "click3",
    "hold",
    "button_held",
    "rot_right",
    "rot_left",
    "rot_right_held",
    "rot_left_held",
];

pub fn is_taken(name: &str) -> bool {
    TAKEN.contains(&name)
}

pub fn is_button(name: &str) -> bool {
    BUTTON.contains(&name)
}

pub trait MouseBackend: Send + 'static {
    fn move_by(&mut self, dx: i32, dy: i32);
    fn button(&mut self, right: bool, down: bool);
    fn wheel(&mut self, delta: i32, sideways: bool);

    fn grab(&mut self) {
        self.button(false, true);
    }

    fn follows(&self, _axis: Axis) -> bool {
        false
    }

    fn swipe(&mut self, _axis: Axis, _progress: f64, _phase: SwipePhase) {}

    fn system(&mut self, _what: System) {}

    fn scroll(&mut self, dx: i32, dy: i32, _phase: ScrollPhase) {
        if dy != 0 {
            self.wheel(dy * 3, false);
        }
        if dx != 0 {
            self.wheel(-dx * 3, true);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    Horizontal,
    Vertical,
    Pinch,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SwipePhase {
    Began,
    Changed,
    Ended(f64),
    Cancelled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum System {
    Overview,
    AppWindows,
    PreviousDesktop,
    NextDesktop,
    Apps,
    ShowDesktop,
    Notifications,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollPhase {
    Began,
    Changed,
    Ended,
    MomentumBegan,
    MomentumChanged,
    MomentumEnded,
}

pub struct NoMouse;

impl MouseBackend for NoMouse {
    fn move_by(&mut self, _: i32, _: i32) {}
    fn button(&mut self, _: bool, _: bool) {}
    fn wheel(&mut self, _: i32, _: bool) {}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Wait,
    Drag,
    Used,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    pub velocity: [f64; 2],
    pub pending: [f64; 2],
    pub wheel: [f64; 2],
    pub press: Option<Press>,
}

const HOLD: f64 = 1.0;
const TOGGLE: f64 = 3.0;
const DRAG: f64 = 10.0;
const SETTLE: f64 = 0.12;
const TOO_FAR: f64 = 0.45;
const FASTEST: f64 = 1500.0;
const PX_PER_DEGREE: f64 = 5.0;
const WHEEL_PER_DEGREE: f64 = 8.0;
const TICK: Duration = Duration::from_millis(8);

fn dead() -> f64 {
    6f64.to_radians().sin()
}

fn full() -> f64 {
    40f64.to_radians().sin()
}

type Backend = Arc<Mutex<Box<dyn MouseBackend>>>;

struct Core {
    backend: Backend,
    mode: String,
    speed: i32,
    up_sign: i32,
    mount: f64,
    velocity: [f64; 2],
    pending: [f64; 2],
    wheel: [f64; 2],
    fresh: Option<Instant>,
    t: f64,
    press: Option<Press>,
    pressed_at: f64,
    travel: f64,
    held: [f64; 2],
    settle_until: f64,
    events: Vec<(String, String)>,
    closed: bool,
}

fn with_backend<R>(b: &Backend, f: impl FnOnce(&mut dyn MouseBackend) -> R) -> R {
    let mut g = b.lock().unwrap_or_else(|e| e.into_inner());
    f(g.as_mut())
}

impl Core {
    fn event(&mut self, name: &str, phase: &str) {
        self.events.push((name.to_string(), phase.to_string()));
    }

    fn update(&mut self, f: &Frame, rate: f64) -> Vec<(String, String)> {
        if self.mode.is_empty() {
            return Vec::new();
        }
        self.t += DT;
        self.fresh = Some(Instant::now());
        let gain = self.speed as f64 / 5.0;
        let (mut dx, mut dy) = (0.0, 0.0);
        if self.mode == "tilt" {
            self.velocity = self.tilt(f.accel, gain);
            if self.press.is_none() || self.press == Some(Press::Used) {
                let used = self.press.is_some();
                self.wheel[used as usize] +=
                    rate * DT * WHEEL_PER_DEGREE * (if used { 1.0 } else { -1.0 });
            } else if rate != 0.0 {
                self.press = Some(Press::Used);
            }
        } else {
            let step = rate * DT * PX_PER_DEGREE * gain;
            if f.button {
                dy = step;
            } else {
                dx = step;
            }
        }
        self.button(f.button, dx, dy);
        std::mem::take(&mut self.events)
    }

    fn tilt(&self, accel: [f64; 3], gain: f64) -> [f64; 2] {
        let [x, mut y, mut z] = accel;
        if self.up_sign < 0 {
            y = -y;
            z = -z;
        }
        let g = (x * x + y * y + z * z).sqrt();
        if z < TOO_FAR || (g - 1.0).abs() > 0.35 {
            return [0.0, 0.0];
        }
        let mut m = self.mount.to_radians();
        if self.up_sign < 0 {
            m = std::f64::consts::PI - m;
        }
        let forward = (-m.sin() * x + m.cos() * y) / g;
        let right = (m.cos() * x + m.sin() * y) / g;
        let lean = hypot2(forward, right);
        let (dead, full) = (dead(), full());
        if lean <= dead {
            return [0.0, 0.0];
        }
        let power = f64::min(1.0, (lean - dead) / (full - dead)).powf(1.8);
        let speed = FASTEST * gain * power / lean;
        [-right * speed, forward * speed]
    }

    fn button(&mut self, pressed: bool, mut dx: f64, mut dy: f64) {
        if pressed && self.press.is_none() {
            self.press = Some(Press::Wait);
            self.pressed_at = self.t;
            self.travel = 0.0;
            self.held = [0.0, 0.0];
        }
        if self.press == Some(Press::Wait) {
            if self.mode == "tilt" {
                let [vx, vy] = self.velocity;
                dx = vx * DT;
                dy = vy * DT;
                self.velocity = [0.0, 0.0];
            }
            self.held[0] += dx;
            self.held[1] += dy;
            self.travel += hypot2(dx, dy);
            if self.travel > DRAG {
                if self.mode == "tilt" {
                    with_backend(&self.backend, |b| b.button(false, true));
                    self.press = Some(Press::Drag);
                    self.event("button_held", "down");
                } else {
                    self.press = Some(Press::Used);
                }
                self.pending[0] += self.held[0];
                self.pending[1] += self.held[1];
            } else if !pressed {
                let held = self.t - self.pressed_at;
                let right = held >= HOLD;
                if held < TOGGLE {
                    with_backend(&self.backend, |b| {
                        b.button(right, true);
                        b.button(right, false);
                    });
                    self.event(if right { "hold" } else { "click" }, "tap");
                }
            }
        } else {
            self.pending[0] += dx;
            self.pending[1] += dy;
        }
        if !pressed && self.press.is_some() {
            if self.press == Some(Press::Drag) {
                with_backend(&self.backend, |b| b.button(false, false));
                self.event("button_held", "up");
            }
            self.press = None;
            self.settle_until = self.t + SETTLE;
        }
        if self.t < self.settle_until {
            self.velocity = [0.0, 0.0];
        }
    }

    fn release(&mut self) {
        if self.press == Some(Press::Drag) {
            with_backend(&self.backend, |b| b.button(false, false));
        }
        self.press = None;
        self.velocity = [0.0, 0.0];
        self.pending = [0.0, 0.0];
        self.wheel = [0.0, 0.0];
    }

    fn take_motion(&mut self, dt: f64, stale: bool) -> ([f64; 2], [i32; 2]) {
        if stale {
            self.velocity = [0.0, 0.0];
        }
        let [vx, vy] = self.velocity;
        let mut mv = [vx * dt, vy * dt];
        for i in 0..2 {
            let part = self.pending[i] * f64::min(1.0, dt / 0.06);
            self.pending[i] -= part;
            mv[i] += part;
        }
        let wheel = [self.wheel[0] as i32, self.wheel[1] as i32];
        self.wheel = [
            self.wheel[0] - wheel[0] as f64,
            self.wheel[1] - wheel[1] as f64,
        ];
        (mv, wheel)
    }
}

struct Shared {
    core: Mutex<Core>,
    wake: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Core> {
        self.core.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn step(&self, dt: f64, rest: &mut [f64; 2]) {
        let (mv, wheel, backend) = {
            let mut c = self.lock();
            let stale = c.fresh.is_none_or(|t| t.elapsed().as_secs_f64() > 0.3);
            let (mv, wheel) = c.take_motion(dt, stale);
            (mv, wheel, c.backend.clone())
        };
        let dx = (mv[0] + rest[0]) as i32;
        let dy = (mv[1] + rest[1]) as i32;
        *rest = [mv[0] + rest[0] - dx as f64, mv[1] + rest[1] - dy as f64];
        with_backend(&backend, |b| {
            if dx != 0 || dy != 0 {
                b.move_by(dx, dy);
            }
            if wheel[0] != 0 {
                b.wheel(wheel[0], false);
            }
            if wheel[1] != 0 {
                b.wheel(wheel[1], true);
            }
        });
    }

    fn run(&self) {
        let mut rest = [0.0, 0.0];
        let mut last = Instant::now();
        loop {
            {
                let mut c = self.lock();
                while c.mode.is_empty() && !c.closed {
                    c = self.wake.wait(c).unwrap_or_else(|e| e.into_inner());
                    last = Instant::now();
                }
                if c.closed {
                    return;
                }
            }
            std::thread::sleep(TICK);
            let now = Instant::now();
            let dt = f64::min(0.05, now.duration_since(last).as_secs_f64());
            last = now;
            if self.lock().closed {
                return;
            }
            self.step(dt, &mut rest);
        }
    }
}

pub struct Pointer {
    shared: Arc<Shared>,
    thread: Mutex<Option<JoinHandle<()>>>,
}

impl Pointer {
    pub fn new(backend: Box<dyn MouseBackend>) -> Pointer {
        let mut p = Self::new_idle(backend);
        let shared = p.shared.clone();
        let thread = std::thread::Builder::new()
            .name("triki-pointer".into())
            .spawn(move || shared.run())
            .ok();
        p.thread = Mutex::new(thread);
        p
    }

    #[doc(hidden)]
    pub fn new_idle(backend: Box<dyn MouseBackend>) -> Pointer {
        let core = Core {
            backend: Arc::new(Mutex::new(backend)),
            mode: String::new(),
            speed: 5,
            up_sign: 1,
            mount: 0.0,
            velocity: [0.0, 0.0],
            pending: [0.0, 0.0],
            wheel: [0.0, 0.0],
            fresh: None,
            t: 0.0,
            press: None,
            pressed_at: 0.0,
            travel: 0.0,
            held: [0.0, 0.0],
            settle_until: 0.0,
            events: Vec::new(),
            closed: false,
        };
        Pointer {
            shared: Arc::new(Shared {
                core: Mutex::new(core),
                wake: Condvar::new(),
            }),
            thread: Mutex::new(None),
        }
    }

    pub fn mode(&self) -> String {
        self.shared.lock().mode.clone()
    }

    pub fn set_mode(&self, mode: &str) {
        self.shared.lock().mode = mode.to_string();
        self.shared.wake.notify_all();
    }

    pub fn set_speed(&self, speed: i32) {
        self.shared.lock().speed = speed;
    }

    pub fn set_up_sign(&self, sign: i32) {
        self.shared.lock().up_sign = sign;
    }

    pub fn set_mount(&self, mount: f64) {
        self.shared.lock().mount = mount;
    }

    pub fn update(&self, f: &Frame, rate: f64) -> Vec<(String, String)> {
        let events = self.shared.lock().update(f, rate);
        self.shared.wake.notify_all();
        events
    }

    pub fn release(&self) {
        self.shared.lock().release();
    }

    pub fn close(&self) {
        self.release();
        self.shared.lock().closed = true;
        self.shared.wake.notify_all();
        let handle = self.thread.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(h) = handle {
            let _ = h.join();
        }
    }

    #[doc(hidden)]
    pub fn snapshot(&self) -> Snapshot {
        let c = self.shared.lock();
        Snapshot {
            velocity: c.velocity,
            pending: c.pending,
            wheel: c.wheel,
            press: c.press,
        }
    }

    #[doc(hidden)]
    pub fn tick(&self, dt: f64, rest: &mut [f64; 2]) {
        self.shared.step(dt, rest);
    }
}

impl Drop for Pointer {
    fn drop(&mut self) {
        self.shared.lock().closed = true;
        self.shared.wake.notify_all();
    }
}
