use std::sync::{Arc, Mutex};
use triki_core::mouse::{MouseBackend, ScrollPhase};
use triki_core::trackpad::{Pad, Press, Touch};

#[derive(Clone, Debug, PartialEq)]
enum Call {
    Move(i32, i32),
    Button(bool, bool),
    Grab,
    Scroll(i32, i32, ScrollPhase),
}

#[derive(Clone, Default)]
struct Fake(Arc<Mutex<Vec<Call>>>);

impl MouseBackend for Fake {
    fn move_by(&mut self, dx: i32, dy: i32) {
        self.0.lock().unwrap().push(Call::Move(dx, dy));
    }
    fn button(&mut self, right: bool, down: bool) {
        self.0.lock().unwrap().push(Call::Button(right, down));
    }
    fn wheel(&mut self, _: i32, _: bool) {}
    fn grab(&mut self) {
        self.0.lock().unwrap().push(Call::Grab);
    }
    fn scroll(&mut self, dx: i32, dy: i32, phase: ScrollPhase) {
        self.0.lock().unwrap().push(Call::Scroll(dx, dy, phase));
    }
}

struct T {
    pad: Pad,
    log: Fake,
    now: f64,
    ms: u16,
}

const STEP: u16 = 8;

impl T {
    fn new() -> T {
        let log = Fake::default();
        T {
            pad: Pad::new(Box::new(log.clone())),
            log,
            now: 10.0,
            ms: 65_000,
        }
    }

    fn wait(&mut self, ms: u16) {
        for _ in 0..ms {
            self.now += 0.001;
            self.ms = self.ms.wrapping_add(1);
            if self.ms.is_multiple_of(STEP) {
                self.pad.tick(self.now);
            }
        }
    }

    fn slide(&mut self, mm: [f64; 2], ms: u16, scroll: bool) {
        let n = ms / STEP;
        for _ in 0..n {
            self.wait(STEP);
            let (t, x, y) = (self.ms, mm[0] / f64::from(n), mm[1] / f64::from(n));
            let touch = if scroll {
                Touch::Scroll { t, x, y }
            } else {
                Touch::Move { t, x, y }
            };
            self.pad.push(touch, self.now);
        }
    }

    fn button(&mut self, press: Press) {
        let t = self.ms;
        self.pad.push(
            Touch::Button {
                t,
                right: false,
                press,
            },
            self.now,
        );
    }

    fn calls(&self) -> Vec<Call> {
        self.log.0.lock().unwrap().clone()
    }

    fn moved(&self) -> (i32, i32) {
        self.calls().iter().fold((0, 0), |s, c| match c {
            Call::Move(x, y) => (s.0 + x, s.1 + y),
            _ => s,
        })
    }

    fn scrolled(&self, momentum: bool) -> i32 {
        self.calls().iter().fold(0, |s, c| match c {
            Call::Scroll(_, y, ScrollPhase::Began | ScrollPhase::Changed) if !momentum => s + y,
            Call::Scroll(_, y, ScrollPhase::MomentumBegan | ScrollPhase::MomentumChanged)
                if momentum =>
            {
                s + y
            }
            _ => s,
        })
    }
}

#[test]
fn slow_movement_keeps_every_fraction() {
    let mut t = T::new();
    t.slide([5.0, 0.0], 2000, false);
    t.wait(100);
    let (x, y) = t.moved();
    assert!((13..=16).contains(&x), "{x}");
    assert_eq!(y, 0);
}

#[test]
fn fast_movement_goes_further_for_the_same_distance() {
    let far = |ms| {
        let mut t = T::new();
        t.slide([30.0, 0.0], ms, false);
        t.wait(100);
        t.moved().0
    };
    let (slow, fast) = (far(3000), far(80));
    assert!(fast > slow * 4, "{slow} {fast}");
}

#[test]
fn there_and_back_returns_home() {
    let mut t = T::new();
    t.slide([20.0, 12.0], 400, false);
    t.wait(100);
    t.slide([-20.0, -12.0], 400, false);
    t.wait(100);
    let (x, y) = t.moved();
    assert!(x.abs() <= 1 && y.abs() <= 1, "{x} {y}");
}

#[test]
fn a_late_burst_is_not_lost() {
    let mut t = T::new();
    let mut steady = T::new();
    steady.slide([10.0, 0.0], 160, false);
    steady.wait(100);
    t.slide([1.0, 0.0], 16, false);
    let from = t.ms;
    t.wait(144);
    for i in 1..=18u16 {
        let touch = Touch::Move {
            t: from.wrapping_add(i * STEP),
            x: 0.5,
            y: 0.0,
        };
        t.pad.push(touch, t.now);
    }
    t.wait(100);
    assert!((t.moved().0 - steady.moved().0).abs() <= 2);
}

#[test]
fn double_tap_is_two_clicks_in_order() {
    let mut t = T::new();
    for _ in 0..2 {
        t.button(Press::Down);
        t.wait(15);
        t.button(Press::Up);
        t.wait(120);
    }
    let pair = [Call::Button(false, true), Call::Button(false, false)];
    assert_eq!(t.calls(), [pair.clone(), pair].concat());
}

#[test]
fn drag_holds_the_button_around_the_movement() {
    let mut t = T::new();
    t.button(Press::Drag);
    t.slide([10.0, 0.0], 200, false);
    t.button(Press::Up);
    t.wait(100);
    let calls = t.calls();
    assert_eq!(calls.first(), Some(&Call::Grab));
    assert_eq!(calls.last(), Some(&Call::Button(false, false)));
    assert!(t.moved().0 > 20);
}

#[test]
fn release_lets_go_of_a_dragged_button() {
    let mut t = T::new();
    t.button(Press::Drag);
    t.wait(50);
    t.pad.release();
    t.wait(50);
    assert_eq!(t.calls(), [Call::Grab, Call::Button(false, false)]);
}

#[test]
fn flick_coasts_and_dies_out() {
    let mut t = T::new();
    t.slide([0.0, 20.0], 160, true);
    let ms = t.ms;
    t.pad.push(
        Touch::ScrollEnd {
            t: ms,
            cancelled: false,
        },
        t.now,
    );
    t.wait(5000);
    assert!(t.scrolled(false) > 100);
    assert!(t.scrolled(true) > 200, "{}", t.scrolled(true));
    let phases: Vec<_> = t
        .calls()
        .iter()
        .filter_map(|c| match c {
            Call::Scroll(_, _, p) if *p != ScrollPhase::Changed => Some(*p),
            _ => None,
        })
        .filter(|p| *p != ScrollPhase::MomentumChanged)
        .collect();
    assert_eq!(
        phases,
        [
            ScrollPhase::Began,
            ScrollPhase::Ended,
            ScrollPhase::MomentumBegan,
            ScrollPhase::MomentumEnded
        ]
    );
    assert!(!t.pad.active());
}

#[test]
fn a_touch_stops_the_coasting() {
    let mut t = T::new();
    t.slide([0.0, 20.0], 160, true);
    let ms = t.ms;
    t.pad.push(
        Touch::ScrollEnd {
            t: ms,
            cancelled: false,
        },
        t.now,
    );
    t.wait(100);
    let ms = t.ms;
    t.pad.push(Touch::Down { t: ms }, t.now);
    t.wait(50);
    let stopped = t.calls().len();
    t.wait(500);
    assert_eq!(t.calls().len(), stopped);
    assert!(matches!(
        t.calls().last(),
        Some(Call::Scroll(0, 0, ScrollPhase::MomentumEnded))
    ));
}

#[test]
fn a_pause_before_lifting_does_not_coast() {
    let mut t = T::new();
    t.slide([0.0, 20.0], 160, true);
    t.wait(120);
    let ms = t.ms;
    t.pad.push(
        Touch::ScrollEnd {
            t: ms,
            cancelled: false,
        },
        t.now,
    );
    t.wait(500);
    assert_eq!(t.scrolled(true), 0);
}

#[test]
fn slightly_crooked_scroll_stays_vertical() {
    let mut t = T::new();
    t.slide([3.0, 15.0], 240, true);
    t.wait(100);
    let aside: i32 = t
        .calls()
        .iter()
        .map(|c| match c {
            Call::Scroll(x, ..) => x.abs(),
            _ => 0,
        })
        .sum();
    assert_eq!(aside, 0);
}

#[test]
fn packets_are_read() {
    let read = |b: [u8; 8]| Touch::parse(&b);
    assert_eq!(
        read([0x23, 4, 1, 1, 1, 0, 1, 0]),
        Some(Touch::Button {
            t: 257,
            right: true,
            press: Press::Down
        })
    );
    assert_eq!(
        read([0x23, 5, 0, 0, 1, 0, 0, 0]),
        Some(Touch::Request { on: true })
    );
    assert_eq!(read([0x23, 9, 0, 0, 0, 0, 0, 0]), None);
    assert_eq!(Touch::parse(&[0x23, 1]), None);
}
