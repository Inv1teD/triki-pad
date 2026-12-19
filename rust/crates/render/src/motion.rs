use glam::{DQuat, DVec3};
use std::collections::VecDeque;

const RATE: f64 = 52.0;
const DT: f64 = 1.0 / RATE;
const LAG: f64 = 4.5;
const UP: DVec3 = DVec3::Z;
const OVER: DQuat = DQuat::from_xyzw(1.0, 0.0, 0.0, 0.0);

#[derive(Clone, Copy, Debug)]
pub struct MotionFrame {
    pub q: DQuat,
    pub lin: DVec3,
    pub turn: f64,
    pub hit: bool,
}

pub struct Motion {
    pub over: bool,
    pub bias: DVec3,
    pub calm: f64,
    pub q: Option<DQuat>,
    frames: VecDeque<MotionFrame>,
    first: i64,
    head: f64,
    mean: DVec3,
}

impl Default for Motion {
    fn default() -> Self {
        Self::new()
    }
}

impl Motion {
    pub fn new() -> Self {
        Self {
            over: false,
            bias: DVec3::ZERO,
            calm: 0.0,
            q: None,
            frames: VecDeque::with_capacity(124),
            first: 0,
            head: 0.0,
            mean: DVec3::ZERO,
        }
    }

    pub fn reset(&mut self) {
        self.frames.clear();
        self.first = 0;
        self.head = 0.0;
        self.q = None;
        self.bias = DVec3::ZERO;
        self.mean = DVec3::ZERO;
        self.calm = 0.0;
    }

    pub fn turn_over(&mut self) {
        self.over = !self.over;
        for f in self.frames.iter_mut() {
            f.q *= OVER;
        }
        if let Some(q) = self.q.as_mut() {
            *q *= OVER;
        }
    }

    pub fn ready(&self) -> bool {
        !self.frames.is_empty()
    }

    pub fn push(&mut self, frame: [f64; 6], turn: f64) {
        let [gx, gy, gz, ax, ay, az] = frame;
        let gyro = DVec3::new(gx, gy, gz);
        let mut accel = DVec3::new(ax, ay, az);
        let g = accel.length();
        if self.over {
            accel = OVER * accel;
        }
        let mut q = match self.q {
            Some(q) => q,
            None => {
                self.mean = gyro;
                DQuat::from_rotation_arc(accel.normalize_or_zero(), UP)
            }
        };

        self.mean = self.mean.lerp(gyro, 0.08);
        let steady =
            gyro.distance(self.mean) < 2.0 && self.mean.length() < 9.0 && (g - 1.0).abs() < 0.08;
        self.calm = if steady { self.calm + DT } else { 0.0 };
        if self.calm > 0.5 {
            self.bias = self.bias.lerp(self.mean, 0.1);
        } else {
            let mut spin = (gyro - self.bias) * (std::f64::consts::PI / 180.0 * DT);
            if self.over {
                spin = OVER * spin;
            }
            let angle = spin.length();
            if angle > 1e-6 {
                q = (q * DQuat::from_axis_angle(spin / angle, angle)).normalize();
            }
        }

        let mut lin = q * accel;
        if (g - 1.0).abs() < 0.15 {
            let fix = DQuat::from_rotation_arc(lin.normalize_or_zero(), UP);
            q = (DQuat::IDENTITY.slerp(fix, 0.04) * q).normalize();
        }
        lin -= UP;
        if lin.length() < 0.08 {
            lin = DVec3::ZERO;
        }
        self.q = Some(q);
        self.frames.push_back(MotionFrame {
            q,
            lin,
            turn,
            hit: false,
        });
        if self.frames.len() > 120 {
            self.frames.pop_front();
            self.first += 1;
        }
    }

    pub fn mark(&mut self) {
        if let Some(f) = self.frames.back_mut() {
            f.hit = true;
        }
    }

    pub fn sample(&mut self, dt: f64, mut seen: impl FnMut(&MotionFrame)) -> (DQuat, DVec3) {
        if self.frames.is_empty() {
            return (DQuat::IDENTITY, DVec3::ZERO);
        }
        let shown = self.head.floor() as i64;
        let first = self.first;
        let last = first + self.frames.len() as i64 - 1;
        let behind = last as f64 - self.head;
        if !(0.0..=20.0).contains(&behind) {
            self.head = (first as f64).max(last as f64 - LAG);
        } else {
            self.head += dt * RATE * (1.0 + ((behind - LAG) * 0.08).clamp(-0.5, 1.0));
        }
        self.head = self.head.clamp(first as f64, last as f64);
        let i = self.head.floor() as i64;
        for k in (shown + 1).max(first)..=i {
            seen(&self.frames[(k - first) as usize]);
        }
        let a = &self.frames[(i - first) as usize];
        let b = &self.frames[(last.min(i + 1) - first) as usize];
        let t = self.head - i as f64;
        (a.q.slerp(b.q, t), a.lin.lerp(b.lin, t))
    }

    pub fn up(&self) -> DVec3 {
        match self.q {
            Some(q) => q.inverse() * UP,
            None => UP,
        }
    }

    pub fn yaw(&self) -> f64 {
        let x = self.q.unwrap_or(DQuat::IDENTITY) * DVec3::X;
        x.y.atan2(x.x)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rest(m: &mut Motion, n: usize) {
        for _ in 0..n {
            m.push([0.0, 0.0, 0.0, 0.0, 0.0, 1.0], 0.0);
        }
    }

    #[test]
    fn rest_is_upright() {
        let mut m = Motion::new();
        assert!(!m.ready());
        rest(&mut m, 10);
        assert!(m.ready());
        assert!((m.up() - DVec3::Z).length() < 1e-9);
        assert!(m.calm > 0.0);
    }

    #[test]
    fn side_start_reports_tilt() {
        let mut m = Motion::new();
        m.push([0.0, 0.0, 0.0, 1.0, 0.0, 0.0], 0.0);
        assert!((m.up() - DVec3::X).length() < 1e-9);
    }

    #[test]
    fn gyro_turns_about_z() {
        let mut m = Motion::new();
        rest(&mut m, 5);
        m.calm = 0.0;
        m.mean = DVec3::new(100.0, 0.0, 0.0);
        for _ in 0..52 {
            m.push([0.0, 0.0, 90.0, 0.0, 0.0, 1.0], 0.0);
        }
        assert!(m.yaw().abs() > 0.3);
    }

    #[test]
    fn turn_over_flips_state() {
        let mut m = Motion::new();
        rest(&mut m, 3);
        m.turn_over();
        assert!(m.over);
        m.turn_over();
        assert!(!m.over);
    }

    #[test]
    fn sample_reports_each_frame_once_and_hits() {
        let mut m = Motion::new();
        rest(&mut m, 12);
        m.mark();
        let mut seen = 0;
        let mut hits = 0;
        for _ in 0..120 {
            m.sample(DT, |f| {
                seen += 1;
                hits += f.hit as u32;
            });
        }
        assert!(seen >= 1);
        assert_eq!(hits, 1);
    }

    #[test]
    fn reset_clears() {
        let mut m = Motion::new();
        rest(&mut m, 3);
        m.reset();
        assert!(!m.ready());
        assert!(m.q.is_none());
    }
}
