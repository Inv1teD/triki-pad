use std::f64::consts::TAU;

pub const SPEED: f64 = 1050.0;
pub const LENGTH: f64 = 118.0;
pub const WIDTH: f64 = 125.0;
pub const SQUASH: f64 = 0.82;
pub const MAX: usize = 6;

#[derive(Clone, Copy, Debug)]
pub struct Wave {
    pub t: f64,
    pub power: f64,
}

#[derive(Default)]
pub struct Waves {
    pub list: Vec<Wave>,
}

impl Waves {
    pub fn new() -> Self {
        Self {
            list: Vec::with_capacity(MAX + 1),
        }
    }

    pub fn add(&mut self, power: f64) {
        self.list.push(Wave { t: 0.0, power });
        if self.list.len() > MAX {
            self.list.remove(0);
        }
    }

    pub fn step(&mut self, dt: f64) {
        for w in self.list.iter_mut() {
            w.t += dt;
        }
        self.list.retain(|w| w.t < 1.7);
    }

    pub fn height(&self, dx: f64, dy: f64) -> f64 {
        let d = dx.hypot(dy / SQUASH);
        let mut sum = 0.0;
        for w in &self.list {
            let x = d - w.t * SPEED;
            sum += w.power
                * (-((x / WIDTH).powi(2)) - d / 900.0).exp()
                * (x / LENGTH * TAU).cos()
                * (d / 90.0).min(1.0);
        }
        sum
    }

    pub fn len(&self) -> usize {
        self.list.len()
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_is_flat() {
        let w = Waves::new();
        assert!(w.is_empty());
        assert_eq!(w.height(100.0, 50.0), 0.0);
    }

    #[test]
    fn crest_travels_and_dies() {
        let mut w = Waves::new();
        w.add(1.0);
        w.step(0.1);
        assert_eq!(w.len(), 1);
        let peak = (0..400)
            .map(|i| w.height(i as f64 * 2.0, 0.0).abs())
            .fold(0.0, f64::max);
        assert!(peak > 0.1 && peak <= 1.0 + 1e-9);
        w.step(1.7);
        assert!(w.is_empty());
    }

    #[test]
    fn at_most_six() {
        let mut w = Waves::new();
        for _ in 0..10 {
            w.add(1.0);
        }
        assert_eq!(w.len(), MAX);
    }

    #[test]
    fn centre_is_calm() {
        let mut w = Waves::new();
        w.add(1.0);
        assert!(w.height(0.0, 0.0).abs() < 1e-12);
    }
}
