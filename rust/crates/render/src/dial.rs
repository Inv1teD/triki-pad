use glam::DVec3;
use std::f64::consts::{PI, TAU};

pub const COUNT: usize = 120;
const GAP: f64 = TAU / COUNT as f64;

pub const LED: DVec3 = DVec3::new(0.035601, 1.0, 0.194618);
const WHITE: DVec3 = DVec3::new(0.62, 0.66, 0.70);

fn wrap(a: f64) -> f64 {
    a - TAU * (a / TAU).round_ties_away()
}

trait RoundJs {
    fn round_ties_away(self) -> f64;
}

impl RoundJs for f64 {
    fn round_ties_away(self) -> f64 {
        (self + 0.5).floor()
    }
}

fn bell(x: f64, width: f64) -> f64 {
    (-((x / width).powi(2))).exp()
}

fn clamp(x: f64) -> f64 {
    x.clamp(0.0, 1.0)
}

fn ease(dt: f64, rate: f64) -> f64 {
    1.0 - (-dt * rate).exp()
}

fn sign(x: f64) -> f64 {
    if x > 0.0 {
        1.0
    } else if x < 0.0 {
        -1.0
    } else {
        0.0
    }
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Pin {
    pub size: f32,
    pub seen: f32,
    pub green: f32,
    pub white: f32,
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Ring {
    pub r: f32,
    pub g: f32,
    pub b: f32,
}

pub struct DialUpdate {
    pub heading: f64,
    pub awake: bool,
    pub scan: Option<f64>,
    pub swell: f64,
    pub glow: f64,
}

pub struct Dial {
    pub step: f64,
    pub enabled: bool,
    pub moving: bool,
    pub pointer: f64,
    pub tint: DVec3,
    pub lamp_pos: DVec3,
    pub lamp_intensity: f64,
    pub pins: [Pin; COUNT],
    pub ring: [Ring; COUNT],
    trail: [f64; COUNT],
    pub(crate) from: f64,
    turn: f64,
    gates: [f64; 2],
    pub(crate) charge: f64,
    pub(crate) live: f64,
    open: f64,
    flash: f64,
}

impl Default for Dial {
    fn default() -> Self {
        Self::new()
    }
}

impl Dial {
    pub fn new() -> Self {
        let from = PI / 2.0;
        let step = 0.87;
        Self {
            step,
            enabled: true,
            moving: true,
            pointer: PI / 2.0,
            tint: LED,
            lamp_pos: DVec3::ZERO,
            lamp_intensity: 0.0,
            pins: [Pin::default(); COUNT],
            ring: [Ring::default(); COUNT],
            trail: [0.0; COUNT],
            from,
            turn: 0.0,
            gates: [from - step, from + step],
            charge: 0.0,
            live: 0.0,
            open: 0.0,
            flash: 0.0,
        }
    }

    pub fn follow(&mut self, heading: f64, turn: f64, hit: bool) {
        self.turn = turn;
        self.from = heading + turn;
        if hit {
            self.strike(heading);
        }
    }

    fn strike(&mut self, at: f64) {
        for i in 0..COUNT {
            self.trail[i] = self.trail[i].max(bell(wrap(i as f64 * GAP - at), 0.13) * 1.25);
        }
    }

    pub fn update(&mut self, dt: f64, u: DialUpdate) {
        let DialUpdate {
            heading,
            awake,
            scan,
            swell,
            glow,
        } = u;
        self.open = if awake {
            (self.open + dt * 1.15).min(1.0)
        } else {
            (self.open - dt * 2.2).max(0.0)
        };
        if !awake {
            self.turn = 0.0;
        }
        let before = self.pointer;
        self.pointer += wrap(heading - self.pointer) * ease(dt, 40.0);
        let moved = wrap(self.pointer - before);
        self.live += ((if self.turn != 0.0 { 1.0 } else { 0.0 }) - self.live)
            * ease(dt, if self.turn != 0.0 { 14.0 } else { 4.0 });
        if self.turn == 0.0 {
            self.from = self.pointer;
        }

        let side = sign(self.turn);
        let done = if side != 0.0 {
            (side * wrap(self.from - self.pointer)).clamp(0.0, self.step)
        } else {
            0.0
        };
        let progress = done / self.step;
        self.charge += (progress - self.charge) * ease(dt, 18.0);
        let targets = [self.from - self.step, self.from + self.step];
        let mut shift: f64 = 0.0;
        for k in 0..2 {
            let way = wrap(targets[k] - self.gates[k]);
            self.gates[k] = wrap(self.gates[k] + way * ease(dt, 16.0));
            shift = shift.max(way.abs());
        }

        let color = if self.enabled { LED } else { WHITE };
        self.tint = self.tint.lerp(color, ease(dt, 8.0));

        let mut busy = shift > 0.002
            || moved.abs() > 0.0004
            || self.turn != 0.0
            || self.live > 0.01
            || self.charge > 0.01
            || (self.open > 0.0 && self.open < 1.0)
            || scan.is_some()
            || self.flash > 0.01;
        let fade = (-dt * 2.1).exp();
        let hide = (-dt * 16.0).exp();
        self.flash = (self.flash * (-dt * 4.5).exp()).max(swell.max(0.0).powf(1.5));
        let beam_scan = scan;
        for i in 0..COUNT {
            let a = i as f64 * GAP;
            let off = wrap(a - self.pointer);
            let along = clamp(if moved != 0.0 { -off / moved } else { 0.0 });
            let path = bell(off + moved * along, 0.075);
            self.trail[i] =
                (self.trail[i] * if side * off < 0.0 { hide } else { fade }).max(path * self.live);

            let away = wrap(a - PI / 2.0).abs() / PI;
            let opened = clamp(self.open * 2.0 - away);
            let beam = match beam_scan {
                None => 0.0,
                Some(s) => bell(wrap(a - s), 0.3),
            };
            let shown = (opened * opened * (3.0 - 2.0 * opened)).max(beam * 0.8);
            let front = opened * (1.0 - opened) * 3.0;

            let arc = if side != 0.0 {
                clamp(side * wrap(self.from - a) / GAP + 0.5)
                    * clamp(side * wrap(a - self.pointer) / GAP + 1.0)
            } else {
                0.0
            };
            let g0 = bell(wrap(a - self.gates[0]), 0.034)
                * if side > 0.0 {
                    0.3 + 0.9 * self.charge.powi(2)
                } else if side < 0.0 {
                    0.0
                } else {
                    0.34
                };
            let g1 = bell(wrap(a - self.gates[1]), 0.034)
                * if side < 0.0 {
                    0.3 + 0.9 * self.charge.powi(2)
                } else if side > 0.0 {
                    0.0
                } else {
                    0.34
                };
            let gate = g0.max(g1);
            let tip = bell(off, 0.085);
            let height = 0.045
                + gate * 0.075
                + tip * (0.05 + 0.17 * self.live)
                + arc * 0.022 * (1.0 + self.charge)
                + self.trail[i] * 0.03
                + swell * if swell > 0.0 { 0.13 } else { 0.03 }
                + front * 0.09;
            let size = (height * shown).max(0.0001);
            let green = self.trail[i]
                .max(arc * (0.28 + 0.4 * self.charge))
                .max(front * 0.7)
                .max(beam * 0.85)
                + self.flash * 0.6
                + glow * 0.16;
            let white = (gate + tip * (0.42 * (1.0 - self.live) + 0.25 * self.live)) * shown;

            let seen = (shown * 5.0).min(1.0);
            self.pins[i] = Pin {
                size: size as f32,
                seen: seen as f32,
                green: (green * shown) as f32,
                white: white as f32,
            };
            self.ring[i] = Ring {
                r: (green * shown * 127.0).min(255.0) as f32 / 255.0,
                g: (tip * shown * 60.0).min(255.0) as f32 / 255.0,
                b: (shown * 255.0).min(255.0) as f32 / 255.0,
            };
            if self.trail[i] > 0.012 {
                busy = true;
            }
        }

        let beam = scan.unwrap_or(self.pointer);
        self.lamp_pos = DVec3::new(beam.cos() * 1.25, -0.12, -beam.sin() * 1.25);
        self.lamp_intensity = (if scan.is_none() {
            self.live * self.open
        } else {
            0.5
        }) * (1.1 + self.charge * 0.9);
        self.moving = busy;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn awake(d: &mut Dial, heading: f64, n: usize) {
        for _ in 0..n {
            d.update(
                1.0 / 60.0,
                DialUpdate {
                    heading,
                    awake: true,
                    scan: None,
                    swell: 0.0,
                    glow: 0.0,
                },
            );
        }
    }

    #[test]
    fn wrap_stays_in_pi() {
        for k in -20..20 {
            let w = wrap(k as f64 * 0.7);
            assert!(w.abs() <= PI + 1e-12);
        }
    }

    #[test]
    fn opens_from_the_top() {
        let mut d = Dial::new();
        d.update(
            0.01,
            DialUpdate {
                heading: PI / 2.0,
                awake: false,
                scan: None,
                swell: 0.0,
                glow: 0.0,
            },
        );
        assert!(d.pins.iter().all(|p| p.seen < 0.01));
        awake(&mut d, PI / 2.0, 120);
        assert!(d.pins.iter().all(|p| p.seen > 0.99));
        assert!(!d.moving || d.pins.iter().all(|p| p.size > 0.0));
    }

    #[test]
    fn tip_follows_heading() {
        let mut d = Dial::new();
        awake(&mut d, 0.3, 240);
        assert!((wrap(d.pointer - 0.3)).abs() < 1e-3);
        let tallest = d
            .pins
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.size.total_cmp(&b.1.size))
            .map(|p| p.0)
            .unwrap_or(0);
        let at = tallest as f64 * GAP;
        assert!(wrap(at - 0.3).abs() < 0.1);
    }

    #[test]
    fn hit_lights_the_trail() {
        let mut d = Dial::new();
        awake(&mut d, 1.0, 120);
        d.follow(1.0, 0.0, true);
        awake(&mut d, 1.0, 1);
        assert!(d.pins.iter().any(|p| p.green > 0.5));
    }

    #[test]
    fn scan_beam_shows_pins_while_asleep() {
        let mut d = Dial::new();
        d.update(
            0.016,
            DialUpdate {
                heading: PI / 2.0,
                awake: false,
                scan: Some(0.0),
                swell: 0.0,
                glow: 0.0,
            },
        );
        assert!(d.pins[0].seen > 0.5);
        assert!(d.moving);
    }
}
