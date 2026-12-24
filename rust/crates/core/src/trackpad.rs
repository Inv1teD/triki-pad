use crate::mouse::{Axis, MouseBackend, NoMouse, ScrollPhase, SwipePhase, System};
use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

pub const TOUCH_SIZE: usize = 8;
const MM: f64 = 0.005;
const TICK: Duration = Duration::from_micros(8333);
const DELAY: f64 = 0.012;
const DRIFT: f64 = 0.0002;
const IDLE: f64 = 1.0;
const WINDOW: f64 = 0.04;
const GAP: f64 = 0.05;
const FLING: f64 = 50.0;
const REST: f64 = 20.0;
const DECAY: f64 = 0.998;
const ENOUGH: f64 = 0.2;

const POINTER_GAIN: &[(f64, f64)] = &[
    (0.0, 2.8),
    (50.0, 5.3),
    (100.0, 8.0),
    (200.0, 13.0),
    (300.0, 17.0),
    (400.0, 21.5),
    (600.0, 26.5),
    (800.0, 29.0),
];
const SCROLL_GAIN: &[(f64, f64)] = &[(0.0, 6.0), (50.0, 6.0), (400.0, 18.0)];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Touch {
    Move { t: u16, x: f64, y: f64 },
    Scroll { t: u16, x: f64, y: f64 },
    ScrollEnd { t: u16, cancelled: bool },
    Button { t: u16, right: bool, press: Press },
    Request { on: bool },
    Down { t: u16 },
    Swipe { t: u16, axis: Axis, mm: f64 },
    SwipeEnd { t: u16, cancelled: bool },
    Edge { t: u16 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Up,
    Down,
    Drag,
}

impl Touch {
    pub fn parse(data: &[u8]) -> Option<Touch> {
        let word = |at: usize| Some([*data.get(at)?, *data.get(at + 1)?]);
        let t = u16::from_le_bytes(word(2)?);
        let a = i16::from_le_bytes(word(4)?);
        let b = i16::from_le_bytes(word(6)?);
        let (x, y) = (f64::from(a) * MM, f64::from(b) * MM);
        Some(match data[1] {
            1 => Touch::Move { t, x, y },
            2 => Touch::Scroll { t, x, y },
            3 => Touch::ScrollEnd {
                t,
                cancelled: a != 0,
            },
            4 => Touch::Button {
                t,
                right: a == 1,
                press: match b {
                    0 => Press::Up,
                    1 => Press::Down,
                    _ => Press::Drag,
                },
            },
            5 => Touch::Request { on: a == 1 },
            7 => Touch::Swipe {
                t,
                axis: match b {
                    1 => Axis::Horizontal,
                    2 => Axis::Vertical,
                    3 => Axis::Pinch,
                    _ => return None,
                },
                mm: x,
            },
            8 => Touch::SwipeEnd {
                t,
                cancelled: a != 0,
            },
            9 if a == 1 => Touch::Edge { t },
            6 => Touch::Down { t },
            _ => return None,
        })
    }

    fn time(&self) -> Option<u16> {
        match *self {
            Touch::Move { t, .. }
            | Touch::Scroll { t, .. }
            | Touch::ScrollEnd { t, .. }
            | Touch::Button { t, .. }
            | Touch::Down { t }
            | Touch::Swipe { t, .. }
            | Touch::SwipeEnd { t, .. }
            | Touch::Edge { t } => Some(t),
            Touch::Request { .. } => None,
        }
    }
}

pub fn gain(curve: &[(f64, f64)], speed: f64) -> f64 {
    for pair in curve.windows(2) {
        let ((x0, y0), (x1, y1)) = (pair[0], pair[1]);
        if speed < x1 {
            return y0 + (y1 - y0) * ((speed - x0) / (x1 - x0)).max(0.0);
        }
    }
    curve.last().map_or(1.0, |p| p.1)
}

#[derive(Default)]
struct History(VecDeque<(f64, f64, f64)>);

impl History {
    fn push(&mut self, t: f64, x: f64, y: f64) {
        if self.0.back().is_some_and(|s| t - s.0 > GAP) {
            self.0.clear();
        }
        self.0.push_back((t, x, y));
        while self.0.front().is_some_and(|s| t - s.0 > WINDOW) {
            self.0.pop_front();
        }
    }

    fn velocity(&self) -> [f64; 2] {
        let (Some(first), Some(last)) = (self.0.front(), self.0.back()) else {
            return [0.0, 0.0];
        };
        let span = last.0 - first.0;
        if span < 0.002 {
            return [last.1 / 0.016, last.2 / 0.016];
        }
        let sum = self
            .0
            .iter()
            .skip(1)
            .fold([0.0, 0.0], |s, p| [s[0] + p.1, s[1] + p.2]);
        [sum[0] / span, sum[1] / span]
    }

    fn speed(&self) -> f64 {
        let v = self.velocity();
        v[0].hypot(v[1])
    }
}

#[derive(Clone, Copy, Debug)]
enum Act {
    Move([f64; 2]),
    Scroll([f64; 2]),
    ScrollEnd([f64; 2]),
    Button(bool, Press),
    Swipe(Axis, [f64; 2]),
    SwipeEnd(Option<f64>),
    Edge,
    Stop,
}

struct Item {
    start: f64,
    due: f64,
    act: Act,
}

fn full_swipe(axis: Axis) -> f64 {
    match axis {
        Axis::Horizontal => 45.0,
        Axis::Vertical => 35.0,
        Axis::Pinch => 30.0,
    }
}

struct Swipe {
    axis: Axis,
    progress: f64,
    fluid: bool,
    fired: bool,
}

#[derive(Default)]
struct Flow {
    scrolling: bool,
    momentum: Option<([f64; 2], bool)>,
}

pub struct Pad {
    backend: Box<dyn MouseBackend>,
    speed: i32,
    natural: bool,
    clock: Option<(u16, f64)>,
    base: f64,
    heard: f64,
    queue: VecDeque<Item>,
    last_due: f64,
    moves: History,
    scrolls: History,
    swipes: History,
    swipe: Option<Swipe>,
    move_rest: [f64; 2],
    scroll_rest: [f64; 2],
    flow: Flow,
    held: [bool; 2],
    ticked: f64,
}

fn whole(rest: &mut [f64; 2], add: [f64; 2]) -> [i32; 2] {
    let mut out = [0, 0];
    for i in 0..2 {
        rest[i] += add[i];
        out[i] = rest[i].trunc() as i32;
        rest[i] -= f64::from(out[i]);
    }
    out
}

impl Pad {
    pub fn new(backend: Box<dyn MouseBackend>) -> Pad {
        Pad {
            backend,
            speed: 5,
            natural: true,
            clock: None,
            base: 0.0,
            heard: f64::NEG_INFINITY,
            queue: VecDeque::new(),
            last_due: 0.0,
            moves: History::default(),
            scrolls: History::default(),
            swipes: History::default(),
            swipe: None,
            move_rest: [0.0; 2],
            scroll_rest: [0.0; 2],
            flow: Flow::default(),
            held: [false; 2],
            ticked: 0.0,
        }
    }

    fn schedule(&mut self, stamp: u16, now: f64) -> (f64, f64) {
        let time = match self.clock {
            Some((last, at)) if now - self.heard < IDLE => {
                at + f64::from(stamp.wrapping_sub(last) as i16) / 1000.0
            }
            _ => {
                self.base = f64::INFINITY;
                0.0
            }
        };
        self.clock = Some((stamp, time));
        self.heard = now;
        self.base = (self.base + DRIFT).min(now - time);
        (time, time + self.base + DELAY)
    }

    pub fn push(&mut self, touch: Touch, now: f64) {
        let Some(stamp) = touch.time() else { return };
        let (time, due) = self.schedule(stamp, now);
        let due = due.max(self.last_due);
        let mut start = due;
        let act = match touch {
            Touch::Move { x, y, .. } => {
                self.moves.push(time, x, y);
                let k = gain(POINTER_GAIN, self.moves.speed())
                    * 1.25f64.powi(self.speed.clamp(1, 10) - 5);
                start = self.last_due.max(due - GAP);
                Act::Move([x * k, y * k])
            }
            Touch::Scroll { x, y, .. } => {
                self.scrolls.push(time, x, y);
                start = self.last_due.max(due - GAP);
                let k = gain(SCROLL_GAIN, self.scrolls.speed());
                Act::Scroll(self.along([x * k, y * k]))
            }
            Touch::ScrollEnd { cancelled, .. } => {
                let fresh = self.scrolls.0.back().is_some_and(|s| time - s.0 < GAP);
                let v = if fresh && !cancelled {
                    let k = gain(SCROLL_GAIN, self.scrolls.speed());
                    let v = self.scrolls.velocity();
                    self.along([v[0] * k, v[1] * k])
                } else {
                    [0.0, 0.0]
                };
                self.scrolls.0.clear();
                Act::ScrollEnd(v)
            }
            Touch::Swipe { axis, mm, .. } => {
                let part = mm / full_swipe(axis);
                self.swipes.push(time, part, 0.0);
                start = self.last_due.max(due - GAP);
                Act::Swipe(axis, [part, 0.0])
            }
            Touch::SwipeEnd { cancelled, .. } => {
                let fresh = self.swipes.0.back().is_some_and(|s| time - s.0 < GAP);
                let speed = if fresh {
                    self.swipes.velocity()[0]
                } else {
                    0.0
                };
                self.swipes.0.clear();
                Act::SwipeEnd((!cancelled).then_some(speed))
            }
            Touch::Edge { .. } => Act::Edge,
            Touch::Button { right, press, .. } => Act::Button(right, press),
            Touch::Down { .. } => {
                self.moves.0.clear();
                self.scrolls.0.clear();
                self.swipes.0.clear();
                Act::Stop
            }
            Touch::Request { .. } => return,
        };
        self.last_due = due;
        self.queue.push_back(Item { start, due, act });
    }

    fn along(&self, v: [f64; 2]) -> [f64; 2] {
        let [x, y] = self.scrolls.velocity().map(f64::abs);
        if x < y * 0.5 {
            [0.0, v[1]]
        } else if y < x * 0.5 {
            [v[0], 0.0]
        } else {
            v
        }
    }

    pub fn active(&self) -> bool {
        !self.queue.is_empty() || self.flow.momentum.is_some()
    }

    pub fn tick(&mut self, now: f64) {
        let dt = (now - self.ticked).clamp(0.0, 0.05);
        self.ticked = now;
        let (mut mv, mut sc, mut sw) = ([0.0; 2], [0.0; 2], None::<(Axis, f64)>);
        while let Some(item) = self.queue.front_mut() {
            let part = if now >= item.due {
                1.0
            } else if now > item.start {
                (now - item.start) / (item.due - item.start)
            } else {
                break;
            };
            match &mut item.act {
                Act::Move(d) | Act::Scroll(d) | Act::Swipe(_, d) if part < 1.0 => {
                    let taken = d.map(|v| v * part);
                    *d = [d[0] - taken[0], d[1] - taken[1]];
                    if let Act::Swipe(axis, _) = item.act {
                        sw = Some((axis, sw.map_or(0.0, |s| s.1) + taken[0]));
                        item.start = now;
                        break;
                    }
                    let sum = if matches!(item.act, Act::Move(_)) {
                        &mut mv
                    } else {
                        &mut sc
                    };
                    *sum = [sum[0] + taken[0], sum[1] + taken[1]];
                    item.start = now;
                    break;
                }
                _ if part < 1.0 => break,
                _ => {}
            }
            let Some(item) = self.queue.pop_front() else {
                break;
            };
            match item.act {
                Act::Move(d) => mv = [mv[0] + d[0], mv[1] + d[1]],
                Act::Scroll(d) => sc = [sc[0] + d[0], sc[1] + d[1]],
                Act::ScrollEnd(v) => {
                    self.scroll(std::mem::take(&mut sc));
                    self.end_scroll(v);
                }
                Act::Swipe(axis, d) => sw = Some((axis, sw.map_or(0.0, |s| s.1) + d[0])),
                Act::SwipeEnd(speed) => {
                    self.swipe_by(sw.take());
                    self.end_swipe(speed);
                }
                Act::Edge => self.backend.system(System::Notifications),
                Act::Button(right, press) => {
                    self.move_by(std::mem::take(&mut mv));
                    self.button(right, press);
                }
                Act::Stop => {
                    self.scroll(std::mem::take(&mut sc));
                    self.end_scroll([0.0, 0.0]);
                    self.stop_momentum();
                }
            }
        }
        self.move_by(mv);
        self.scroll(sc);
        self.swipe_by(sw);
        self.coast(dt);
    }

    fn move_by(&mut self, d: [f64; 2]) {
        let [x, y] = whole(&mut self.move_rest, d);
        if x != 0 || y != 0 {
            self.backend.move_by(x, y);
        }
    }

    fn swipe_by(&mut self, step: Option<(Axis, f64)>) {
        let Some((axis, part)) = step else { return };
        if self.swipe.as_ref().is_some_and(|s| s.axis != axis) {
            self.end_swipe(None);
        }
        let phase = if self.swipe.is_some() {
            SwipePhase::Changed
        } else {
            SwipePhase::Began
        };
        let fluid = self.backend.follows(axis);
        let swipe = self.swipe.get_or_insert(Swipe {
            axis,
            progress: 0.0,
            fluid,
            fired: false,
        });
        swipe.progress += part;
        if swipe.fluid {
            self.backend.swipe(axis, swipe.progress, phase);
        } else if !swipe.fired && swipe.progress.abs() >= ENOUGH {
            swipe.fired = true;
            self.backend.system(match (axis, swipe.progress > 0.0) {
                (Axis::Horizontal, true) => System::PreviousDesktop,
                (Axis::Horizontal, false) => System::NextDesktop,
                (Axis::Vertical, true) => System::Overview,
                (Axis::Vertical, false) => System::AppWindows,
                (Axis::Pinch, true) => System::ShowDesktop,
                (Axis::Pinch, false) => System::Apps,
            });
        }
    }

    fn end_swipe(&mut self, speed: Option<f64>) {
        let Some(swipe) = self.swipe.take().filter(|s| s.fluid) else {
            return;
        };
        let phase = match speed {
            Some(v) if v * swipe.progress >= 0.0 => SwipePhase::Ended(v),
            _ => SwipePhase::Cancelled,
        };
        self.backend.swipe(swipe.axis, swipe.progress, phase);
    }

    fn button(&mut self, right: bool, press: Press) {
        let down = press != Press::Up;
        if self.held[right as usize] == down {
            return;
        }
        self.held[right as usize] = down;
        if press == Press::Drag {
            self.backend.grab();
        } else {
            self.backend.button(right, down);
        }
    }

    fn pixels(&mut self, d: [f64; 2]) -> [i32; 2] {
        let sign = if self.natural { 1.0 } else { -1.0 };
        whole(&mut self.scroll_rest, d.map(|v| v * sign))
    }

    fn scroll(&mut self, d: [f64; 2]) {
        if d == [0.0, 0.0] {
            return;
        }
        self.stop_momentum();
        let [x, y] = self.pixels(d);
        if x == 0 && y == 0 {
            return;
        }
        let phase = if self.flow.scrolling {
            ScrollPhase::Changed
        } else {
            ScrollPhase::Began
        };
        self.flow.scrolling = true;
        self.backend.scroll(x, y, phase);
    }

    fn end_scroll(&mut self, v: [f64; 2]) {
        if !std::mem::take(&mut self.flow.scrolling) {
            return;
        }
        self.backend.scroll(0, 0, ScrollPhase::Ended);
        self.scroll_rest = [0.0, 0.0];
        if v[0].hypot(v[1]) > FLING {
            self.flow.momentum = Some((v, false));
        }
    }

    fn stop_momentum(&mut self) {
        if let Some((_, true)) = self.flow.momentum.take() {
            self.backend.scroll(0, 0, ScrollPhase::MomentumEnded);
        }
    }

    fn coast(&mut self, dt: f64) {
        let Some((v, begun)) = self.flow.momentum else {
            return;
        };
        if v[0].hypot(v[1]) < REST {
            self.stop_momentum();
            return;
        }
        let [x, y] = self.pixels(v.map(|v| v * dt));
        let k = DECAY.powf(dt * 1000.0);
        let mut begun = begun;
        if x != 0 || y != 0 {
            let phase = if begun {
                ScrollPhase::MomentumChanged
            } else {
                ScrollPhase::MomentumBegan
            };
            begun = true;
            self.backend.scroll(x, y, phase);
        }
        self.flow.momentum = Some((v.map(|v| v * k), begun));
    }

    pub fn release(&mut self) {
        self.queue.clear();
        for right in [false, true] {
            self.button(right, Press::Up);
        }
        self.end_scroll([0.0, 0.0]);
        self.stop_momentum();
        self.end_swipe(None);
        self.swipes.0.clear();
        self.moves.0.clear();
        self.scrolls.0.clear();
        self.move_rest = [0.0, 0.0];
        self.scroll_rest = [0.0, 0.0];
        self.clock = None;
        self.last_due = 0.0;
    }
}

struct Shared {
    pad: Mutex<Pad>,
    closed: Mutex<bool>,
    wake: Condvar,
    zero: Instant,
}

impl Shared {
    fn pad(&self) -> MutexGuard<'_, Pad> {
        self.pad.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn now(&self) -> f64 {
        self.zero.elapsed().as_secs_f64()
    }

    fn closed(&self) -> bool {
        *self.closed.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn run(&self) {
        while !self.closed() {
            {
                let pad = self.pad();
                if !pad.active() {
                    drop(
                        self.wake
                            .wait_timeout_while(pad, Duration::from_secs(1), |p| !p.active())
                            .unwrap_or_else(|e| e.into_inner()),
                    );
                    let now = self.now();
                    self.pad().ticked = now;
                }
            }
            std::thread::sleep(TICK);
            let now = self.now();
            self.pad().tick(now);
        }
    }
}

pub struct Trackpad(Arc<Shared>);

impl Trackpad {
    pub fn new(backend: Box<dyn MouseBackend>) -> Trackpad {
        let pad = Trackpad::idle(backend);
        let shared = pad.0.clone();
        let _ = std::thread::Builder::new()
            .name("triki-trackpad".into())
            .spawn(move || shared.run());
        pad
    }

    #[doc(hidden)]
    pub fn idle(backend: Box<dyn MouseBackend>) -> Trackpad {
        Trackpad(Arc::new(Shared {
            pad: Mutex::new(Pad::new(backend)),
            closed: Mutex::new(false),
            wake: Condvar::new(),
            zero: Instant::now(),
        }))
    }

    pub fn none() -> Trackpad {
        Trackpad::idle(Box::new(NoMouse))
    }

    pub fn push(&self, touch: Touch) {
        let now = self.0.now();
        self.0.pad().push(touch, now);
        self.0.wake.notify_all();
    }

    pub fn set_speed(&self, speed: i32) {
        self.0.pad().speed = speed;
    }

    pub fn set_natural(&self, natural: bool) {
        self.0.pad().natural = natural;
    }

    pub fn release(&self) {
        self.0.pad().release();
    }
}

impl Drop for Trackpad {
    fn drop(&mut self) {
        self.release();
        *self.0.closed.lock().unwrap_or_else(|e| e.into_inner()) = true;
        self.0.wake.notify_all();
    }
}
