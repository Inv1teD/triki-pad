use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, Sender, unbounded};
use serde_json::{Value, json};
use triki_core::app::{Inbox, WindowPort};
use triki_core::gestures::Frame;

const BEHIND: usize = 100;

struct Open {
    id: u64,
    out: Sender<Option<Value>>,
    child: Arc<Mutex<Child>>,
}

#[derive(Default)]
struct State {
    open: Option<Open>,
    counter: u64,
}

pub struct Window {
    command: Box<dyn Fn() -> Command + Send>,
    inbox: Sender<Inbox>,
    state: Arc<Mutex<State>>,
}

impl Window {
    pub fn new(inbox: Sender<Inbox>) -> Window {
        Window::with_command(
            inbox,
            Box::new(|| {
                let exe = std::env::current_exe().unwrap_or_else(|_| "triki-pad".into());
                let mut command = Command::new(exe);
                command.arg("--window");
                command
            }),
        )
    }

    pub fn with_command(inbox: Sender<Inbox>, command: Box<dyn Fn() -> Command + Send>) -> Window {
        Window {
            command,
            inbox,
            state: Arc::default(),
        }
    }

    pub fn is_open(&self) -> bool {
        self.state.lock().map(|s| s.open.is_some()).unwrap_or(false)
    }

    #[cfg(all(test, unix))]
    fn pending(&self) -> usize {
        self.state
            .lock()
            .ok()
            .and_then(|s| s.open.as_ref().map(|o| o.out.len()))
            .unwrap_or(0)
    }

    fn queue(&self, message: Value, droppable: bool) {
        if let Ok(state) = self.state.lock()
            && let Some(open) = &state.open
            && (!droppable || open.out.len() < BEHIND)
        {
            let _ = open.out.send(Some(message));
        }
    }

    fn spawn(&mut self) -> Result<(), String> {
        let mut child = (self.command)()
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| e.to_string())?;
        let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
            let _ = child.kill();
            return Err("no pipes".into());
        };
        let (out, queue) = unbounded();
        let child = Arc::new(Mutex::new(child));
        let id = {
            let mut state = self.state.lock().map_err(|e| e.to_string())?;
            state.counter += 1;
            state.open = Some(Open {
                id: state.counter,
                out: out.clone(),
                child: child.clone(),
            });
            state.counter
        };
        thread::spawn(move || write(stdin, queue));
        let (state, inbox) = (self.state.clone(), self.inbox.clone());
        thread::spawn(move || read(stdout, id, state, inbox, out, child));
        Ok(())
    }
}

fn write(mut stdin: impl Write, queue: Receiver<Option<Value>>) {
    while let Ok(Some(item)) = queue.recv() {
        if writeln!(stdin, "{item}").is_err() {
            return;
        }
        if queue.is_empty() && stdin.flush().is_err() {
            return;
        }
    }
}

fn read(
    stdout: impl std::io::Read,
    id: u64,
    state: Arc<Mutex<State>>,
    inbox: Sender<Inbox>,
    out: Sender<Option<Value>>,
    child: Arc<Mutex<Child>>,
) {
    for line in BufReader::new(stdout).lines().map_while(Result::ok) {
        let Ok(message) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if message.get("do").and_then(Value::as_str) == Some("closed") {
            break;
        }
        let _ = inbox.send(Inbox::Window(message));
    }
    if let Ok(mut state) = state.lock()
        && state.open.as_ref().is_some_and(|o| o.id == id)
    {
        state.open = None;
    }
    let _ = out.send(None);
    if let Ok(mut child) = child.lock() {
        let _ = child.wait();
    }
}

fn round(value: f64, digits: i32) -> f64 {
    let scale = 10f64.powi(digits);
    (value * scale).round() / scale
}

pub fn frame_message(frame: &Frame, angle: f64) -> Value {
    json!([
        round(frame.gyro[0], 2),
        round(frame.gyro[1], 2),
        round(frame.gyro[2], 2),
        round(frame.accel[0], 3),
        round(frame.accel[1], 3),
        round(frame.accel[2], 3),
        i32::from(frame.button),
        round(angle, 1)
    ])
}

impl WindowPort for Window {
    fn show(&mut self) {
        if self.is_open() {
            self.queue(json!({"type": "show"}), false);
        } else if let Err(e) = self.spawn() {
            let _ = self.inbox.send(Inbox::Note(e));
        }
    }

    fn send(&mut self, message: Value) {
        self.queue(message, false);
    }

    fn frame(&mut self, frame: &Frame, angle: f64) {
        self.queue(frame_message(frame, angle), true);
    }

    fn close(&mut self) {
        let open = self.state.lock().ok().and_then(|mut s| s.open.take());
        let Some(open) = open else { return };
        let _ = open.out.send(None);
        let end = Instant::now() + Duration::from_secs(3);
        while Instant::now() < end {
            match open.child.lock().map(|mut c| c.try_wait()) {
                Ok(Ok(Some(_))) | Ok(Err(_)) | Err(_) => return,
                Ok(Ok(None)) => thread::sleep(Duration::from_millis(50)),
            }
        }
        if let Ok(mut child) = open.child.lock() {
            let _ = child.kill();
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    fn shell(script: &'static str) -> Box<dyn Fn() -> Command + Send> {
        Box::new(move || {
            let mut command = Command::new("sh");
            command.args(["-c", script]);
            command
        })
    }

    fn wait_for(mut check: impl FnMut() -> bool) -> bool {
        for _ in 0..100 {
            if check() {
                return true;
            }
            thread::sleep(Duration::from_millis(50));
        }
        false
    }

    fn sample() -> Frame {
        Frame {
            gyro: [1.234, 0.0, -2.0],
            accel: [0.12345, 0.0, 1.0],
            button: true,
        }
    }

    #[test]
    fn frame_is_rounded_like_python() {
        assert_eq!(
            frame_message(&sample(), 12.345),
            json!([1.23, 0.0, -2.0, 0.123, 0.0, 1.0, 1, 12.3])
        );
    }

    #[test]
    fn echo_reaches_the_inbox_and_closed_ends_it() {
        let (tx, rx) = unbounded();
        let mut window = Window::with_command(tx, shell("cat"));
        window.show();
        assert!(window.is_open());
        window.send(json!({"do": "ready"}));
        let Ok(Inbox::Window(value)) = rx.recv_timeout(Duration::from_secs(5)) else {
            panic!("no echo")
        };
        assert_eq!(value, json!({"do": "ready"}));
        window.send(json!({"do": "closed"}));
        assert!(wait_for(|| !window.is_open()));
        window.show();
        assert!(window.is_open());
        window.close();
        assert!(!window.is_open());
    }

    #[test]
    fn show_on_open_window_resends_show() {
        let (tx, rx) = unbounded();
        let mut window = Window::with_command(tx, shell("cat"));
        window.show();
        window.show();
        let Ok(Inbox::Window(value)) = rx.recv_timeout(Duration::from_secs(5)) else {
            panic!("no echo")
        };
        assert_eq!(value, json!({"type": "show"}));
        window.close();
    }

    #[test]
    fn frames_are_dropped_when_the_window_is_behind() {
        let (tx, _rx) = unbounded();
        let mut window = Window::with_command(tx, shell("sleep 20"));
        window.show();
        for _ in 0..20_000 {
            window.frame(&sample(), 0.0);
        }
        assert!(window.pending() <= BEHIND + 1, "{}", window.pending());
        thread::sleep(Duration::from_millis(300));
        let before = window.pending();
        for _ in 0..50 {
            window.send(json!({"type": "note"}));
        }
        assert_eq!(window.pending(), before + 50);
        window.close();
    }

    #[test]
    fn nothing_is_queued_without_a_window() {
        let (tx, _rx) = unbounded();
        let mut window = Window::with_command(tx, shell("cat"));
        window.frame(&sample(), 0.0);
        window.send(json!({}));
        assert_eq!(window.pending(), 0);
    }
}
