use std::collections::VecDeque;
use std::io::{BufRead, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crossbeam_channel::Sender;
use glam::DQuat;
use serde_json::Value;

use crate::host::Host;
use triki_render::Motion;

pub type Rgba = (u32, u32, Vec<u8>);

pub enum Incoming {
    Frame([f64; 8]),
    Message(Value),
    Apps(Vec<(String, String)>),
    Icons(Vec<(String, Option<Rgba>)>),
    Picked(Option<String>),
    Eof,
}

pub type Sink = Arc<dyn Fn(Value) + Send + Sync>;

pub fn stdout_sink() -> Sink {
    Arc::new(|message: Value| {
        let mut line = message.to_string().into_bytes();
        line.push(b'\n');
        let mut out = std::io::stdout().lock();
        let _ = out.write_all(&line);
        let _ = out.flush();
    })
}

#[derive(Clone)]
pub struct Feed {
    tx: Sender<Incoming>,
    ctx: egui::Context,
    busy: Arc<AtomicBool>,
    gate: Arc<Mutex<Gate>>,
}

const HELD: usize = 600;

#[derive(Default)]
struct Gate {
    motion: Motion,
    seen: Option<DQuat>,
    last: Option<(f64, f64)>,
    settled: bool,
    held: VecDeque<[f64; 8]>,
}

impl Gate {
    fn changed(&mut self, f: &[f64; 8]) -> bool {
        self.motion.push([f[0], f[1], f[2], f[3], f[4], f[5]], 0.0);
        let q = self.motion.q.unwrap_or(DQuat::IDENTITY);
        let keys = (f[6], f[7]);
        let moved = self.seen.is_none_or(|s| s.angle_between(q) > 0.004);
        let pressed = self.last != Some(keys);
        let calm = self.motion.calm > 3.0;
        let settling = calm && !self.settled;
        if !calm {
            self.settled = false;
        }
        if moved || pressed || settling {
            self.seen = Some(q);
            self.last = Some(keys);
            self.settled |= settling;
            return true;
        }
        false
    }
}

impl Feed {
    pub fn new(tx: Sender<Incoming>, ctx: egui::Context, busy: Arc<AtomicBool>) -> Self {
        Self {
            tx,
            ctx,
            busy,
            gate: Arc::default(),
        }
    }

    pub fn push(&self, item: Incoming) {
        let Ok(mut gate) = self.gate.lock() else {
            return;
        };
        if let Incoming::Frame(f) = &item {
            let wake = gate.changed(f);
            if !wake && !self.busy.load(Ordering::Relaxed) {
                if gate.held.len() >= HELD {
                    gate.held.pop_front();
                }
                gate.held.push_back(*f);
                return;
            }
        }
        for f in gate.held.drain(..) {
            if self.tx.send(Incoming::Frame(f)).is_err() {
                return;
            }
        }
        if self.tx.send(item).is_ok() {
            self.ctx.request_repaint();
        }
    }

    pub fn ctx(&self) -> &egui::Context {
        &self.ctx
    }

    pub fn sender(&self) -> &Sender<Incoming> {
        &self.tx
    }
}

pub fn parse_line(line: &str) -> Option<Incoming> {
    let value: Value = serde_json::from_str(line).ok()?;
    if let Value::Array(items) = &value {
        let mut frame = [0.0; 8];
        for (slot, item) in frame.iter_mut().zip(items) {
            *slot = item.as_f64().unwrap_or(0.0);
        }
        return Some(Incoming::Frame(frame));
    }
    Some(Incoming::Message(value))
}

pub fn read_stdin(feed: Feed) {
    std::thread::spawn(move || {
        let stdin = std::io::stdin();
        for line in stdin.lock().lines() {
            let Ok(line) = line else { break };
            if let Some(item) = parse_line(&line) {
                feed.push(item);
            }
        }
        feed.push(Incoming::Eof);
    });
}

pub fn spawn_apps(host: Arc<dyn Host>, feed: Feed) {
    std::thread::spawn(move || feed.push(Incoming::Apps(host.apps())));
}

pub fn spawn_icons(host: Arc<dyn Host>, feed: Feed, targets: Vec<String>) {
    std::thread::spawn(move || {
        for part in targets.chunks(12) {
            let got = part.iter().map(|t| (t.clone(), host.icon(t, 64))).collect();
            feed.push(Incoming::Icons(got));
        }
    });
}

pub fn spawn_pick(host: Arc<dyn Host>, feed: Feed) {
    std::thread::spawn(move || feed.push(Incoming::Picked(host.pick_file())));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rest(n: u64) -> [f64; 8] {
        let jitter = ((n * 37) % 11) as f64 / 100.0 - 0.05;
        [0.4 + jitter, -0.2, 0.1, 0.0, 0.002, 1.0, 0.0, 0.0]
    }

    #[test]
    fn resting_pad_stops_waking_the_window() {
        let (tx, rx) = crossbeam_channel::unbounded();
        let feed = Feed::new(tx, egui::Context::default(), Arc::default());
        for n in 0..520 {
            feed.push(Incoming::Frame(rest(n)));
        }
        let woke = rx.try_iter().count();
        for n in 520..1040 {
            feed.push(Incoming::Frame(rest(n)));
        }
        assert_eq!(rx.try_iter().count(), 0);
        assert!(woke < 520);

        let mut press = rest(1040);
        press[6] = 1.0;
        feed.push(Incoming::Frame(press));
        assert_eq!(rx.try_iter().count(), HELD + 1);
    }
}
