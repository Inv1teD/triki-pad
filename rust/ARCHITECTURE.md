# Triki Pad in Rust: architecture

The Python version in `../python/src` is the reference: the Rust app does everything it does, on
Windows 10/11 and macOS (Apple Silicon), and is checked against it (see decision 7).

## Decisions

1. **UI: egui (eframe 0.38, wgpu backend).** 3D through an `egui_wgpu::CallbackTrait` paint
   callback (the pattern of egui's `custom3d_wgpu` demo). Slint was rejected: its wgpu
   integration is behind `unstable-wgpu-*` features.
2. **3D: hand-written wgpu 30 + WGSL**, using `egui_wgpu::wgpu` (re-export) so versions always
   match. No three.js, no engine. The look must match `../docs/window.png` and `../python/src/ui/cap.js`.
3. **Two processes, one binary**, like the Python app: `triki-pad` is the background part (menu bar /
   tray icon, Bluetooth, gestures, key presses, no GPU). It spawns `triki-pad --window` for the
   window and talks to it with JSON lines over the child's stdin/stdout. Closing the window ends
   that process and frees its memory and GPU. `triki-pad --tray` starts without opening the window.
4. **Wire protocol is unchanged** from `../python/src/app.py` and `../python/src/ui/main.js` (see below), so the
   window port is a 1:1 port of `main.js`.
5. **Config file format is unchanged** (same keys and values, including the Ukrainian preset names
   stored as values, e.g. `"Гучність +"`). Path: macOS `~/Library/Application Support/TrikiPad/config.json`,
   Windows `%APPDATA%\TrikiPad\config.json`.
6. **Translations and icon are shared** with the Python version in `../assets`. `crates/core/build.rs`
   embeds every `../assets/lang/*.json` with `include_str!`, so a new language is just a new file;
   same fallback to Ukrainian.
7. **Behaviour parity**: gestures, mouse mode and the app state machine are ported with the same
   f64 arithmetic in the same order. Parity is proven by the ported Python tests plus traces
   recorded from the Python code (`crates/core/tests/traces/*.jsonl`) that the Rust tests replay.
8. **Keys are platform-neutral names** in the core (`"ctrl"`, `"a"`, `"f13"`, `"volume_up"`, ...,
   the keys of `VK` in `../python/src/actions.py`). The platform crate maps names to Windows VK codes or
   macOS `kVK_*` codes. On macOS `win` means Command.
9. **macOS-specific presets**: the stored preset *names* stay the same, only what they do differs:
   screenshot `cmd+shift+4`... see `triki_core::actions::presets()`. Decided per preset in the core crate.

## Crates

| Crate | Path | Owns |
|---|---|---|
| `triki-core` | `crates/core` | gestures, actions parsing + `Sender`, mouse `Pointer`, config, `App` state machine, translations. No OS calls, no GUI. |
| `triki-platform` | `crates/platform` | key/mouse injection, app list + launch, app icons, keyboard backlight (hidapi), single instance, config dir, error dialog, file picker, macOS Accessibility permission. |
| `triki-render` | `crates/render` | the 3D scene: cap model, materials, floor waves, dial ring, LED, orientation filter (`motion.js`), as an egui paint callback. |
| `triki-window` | `crates/window` | the window process: port of `main.js`, `style.css`, `icons.js`, `glyphs.js`, `align-art.js`, `i18n.js` to egui. |
| `triki-pad` | `crates/app` | the binary: roles, Bluetooth (btleplug), tray / menu bar icon (tray-icon + winit 0.30), spawning the window process, packaging (`.app`, `.exe`). |

Dependency direction: `app -> {core, platform, window}`, `window -> {core, platform, render}`,
`platform -> core`. Nothing depends on `app`.

## Public API of each crate

### triki-core

```rust
pub mod gestures {
    pub const RATE: f64 = 52.0; pub const DT: f64 = 1.0 / RATE;
    pub const GESTURES: &[(&str, &str)];          // (id, Ukrainian name), order of ../python/src/gestures.py
    pub struct Frame { pub gyro: [f64; 3], pub accel: [f64; 3], pub button: bool }
    pub struct FrameParser;  impl FrameParser { pub fn new() -> Self; pub fn feed(&mut self, data: &[u8]) -> Vec<Frame>; }
    pub struct Recognizer { pub step: f64, pub reverse: bool, pub up_sign: i32, pub angle: f64, pub rate: f64, /* private */ }
    impl Recognizer { pub fn new() -> Self; pub fn reset(&mut self); pub fn update(&mut self, f: &Frame, mapped: &HashSet<String>) -> Vec<(String, String)>; }
}
pub mod lang {
    pub fn names() -> IndexMap<String, String>;               // code -> own name, like NAMES
    pub fn json(code: &str) -> Option<&'static serde_json::Value>;   // whole file, for the window
    pub fn set_lang(code: &str); pub fn tr(key: &str, args: &[&str]) -> String;   // the "app" section
}
pub mod actions {
    pub const NOTHING: &str; pub const CHOOSE: &str; pub const NEXT: &str; pub const MOUSE: &str; pub const RUN: &str;
    pub fn presets() -> &'static IndexMap<&'static str, &'static str>;
    pub enum Action { Keys(Vec<Key>), Run(String), Special(Special), Light(i32), Button(MouseButton) }
    pub fn parse(text: &str, apps: &IndexMap<String, String>) -> Result<Option<Action>, String>;
    pub trait KeyBackend: Send + 'static {
        fn key(&mut self, key: Key, down: bool) -> Result<(), String>;
        fn special(&mut self, s: Special) -> Result<(), String>;     // wheel up/down, lock
        fn mouse(&mut self, b: MouseButton, down: bool) -> Result<(), String>;
        fn light(&mut self, percent: i32) -> Result<(), String>;
        fn run(&mut self, target: &str) -> Result<(), String>;
    }
    pub struct NoKeys;  pub struct Sender;   // Sender::new(Box<dyn KeyBackend>, on_error: Box<dyn Fn(String) + Send>)
}
pub mod keys { pub struct Key(pub &'static str); pub const KEY_NAMES: &[&str]; }
pub mod mouse {
    pub trait MouseBackend: Send + 'static { fn move_by(&mut self, dx: i32, dy: i32); fn button(&mut self, right: bool, down: bool); fn wheel(&mut self, delta: i32, sideways: bool); }
    pub struct NoMouse; pub struct Pointer;   // Pointer::new(Box<dyn MouseBackend>)
}
pub mod config { pub fn load(path: &Path) -> serde_json::Value /* or a typed struct */; }
pub mod app {
    pub enum Inbox { Frame(Frame), Status(String, String), Window(serde_json::Value), Next, Control, Mouse, Toggle, Show, Note(String), Quit }
    pub trait LinkControl: Send { fn paused(&self) -> bool; fn set_paused(&self, paused: bool); fn name(&self) -> String; }
    pub trait TrayView: Send { fn show(&mut self, connected: bool, battery: Option<u8>, details: &str, toggle: &str, profile: &str); }
    pub trait WindowPort: Send { fn show(&mut self); fn send(&mut self, message: serde_json::Value); fn frame(&mut self, frame: &Frame, angle: f64); fn close(&mut self); }
    pub struct App;  // App::new(config_path, inbox: crossbeam_channel::Sender<Inbox>, link, sender, pointer, tray, window)
    // App::run(self, rx: Receiver<Inbox>) loops until Inbox::Quit; frames and status come through the same channel.
}
```

### triki-platform

```rust
pub struct SystemKeys;  impl triki_core::actions::KeyBackend for SystemKeys
pub struct SystemMouse; impl triki_core::mouse::MouseBackend for SystemMouse
pub fn installed_apps() -> Vec<(String, String)>;            // (name, target), sorted case-insensitively
pub fn launch(target: &str) -> Result<(), String>;
pub fn app_icon(target: &str, size: u32) -> Option<(u32, u32, Vec<u8>)>;   // RGBA8, None if there is none
pub fn pick_file() -> Option<String>;
pub fn config_dir() -> PathBuf;                              // .../TrikiPad
pub fn show_error(title: &str, text: &str);
pub fn input_allowed(prompt: bool) -> bool;                  // macOS Accessibility; always true on Windows
pub struct SingleInstance;  // SingleInstance::acquire(on_show: impl Fn() + Send + 'static) -> Option<SingleInstance>; None: another copy runs and was asked to show itself
pub mod backlight { pub fn turn(percent: i32) -> Result<(), String>; }
```

### triki-render

Described in `crates/render/API.md`. It mirrors the JS classes `CapScene`, `Motion`, `Waves`, `Dial`
(only what `main.js` uses), snake_case, same semantics, plus:

```rust
pub fn init(render_state: &egui_wgpu::RenderState);                       // once, at window start
impl CapScene { pub fn paint_callback(&self, rect: egui::Rect) -> egui::PaintCallback; }
```

### triki-window

```rust
pub fn run() -> eframe::Result;   // the whole window process; reads stdin, writes stdout
```

## Wire protocol (unchanged from Python)

Background -> window, one JSON value per line:
- an array `[gx, gy, gz, ax, ay, az, button, angle]` per sensor frame (rounded like `Window.frame`);
- `{"type": "show"}` bring the window forward (handled by the window process itself);
- `{"type": "hello" | "settings" | "state" | "gesture" | "note", ...}` exactly as `app.py` builds them.

Window -> background: `{"do": "ready" | "toggle" | "action" | "profile" | "profile_add" |
"profile_name" | "profile_delete" | "set" | "upright" | "flip" | "closed", ...}` as in `main.js`.
The window process itself serves what `window.py`'s `Bridge` served: app list, icons and the file
picker, by calling `triki_platform` directly.

## iPhone

`../ios` is a BLE peripheral with the cap's protocol, recognised by its own service UUID; packets are in
[`../ios/README.md`](../ios/README.md). On top of the cap's stream:

- `crates/core/src/trackpad.rs` turns touch packets into pointer, button, scroll and swipe events: playout by the
  phone's timestamps, acceleration by finger speed in mm/s, scroll inertia. The phone recognises the taps.
- `crates/platform/src/mac_gestures.rs` posts the Dock's own swipe events, so Mission Control and Spaces follow
  the fingers. They are private; macOS 27 reads them from an attached IOHIDEvent, older versions from event
  fields. The other gestures, and all of them on Windows, are one-shot (`System` in `mouse.rs`).
- `crates/core/src/trust.rs` is the handshake: both sides have an Ed25519 key, the phone commits to its half
  before it sees the computer's nonce, so the six-digit code can't be steered. X25519 keys then seal every
  packet with ChaCha20-Poly1305. The computer's key is `computer.key`, approved phones are in `phones.json`.
  Nothing from the phone counts until both sides have approved. A cap has no keys and is accepted as before.
- `{"type": "state", "trackpad": bool}` and `{"type": "trust", "code"}` go to the window;
  `{"do": "trackpad", "on"}` and `{"do": "trust", "on", "code"}` come back. The Python version has none of this.

## Conventions

- Rust 2024, stable toolchain.
- `cargo fmt`, `cargo clippy --workspace -- -D warnings` and `cargo test --workspace` pass.
- Both targets compile: on macOS, `cargo check --target x86_64-pc-windows-msvc` for Windows.
- Comments: default none. Only for an external constraint or a warning; one line, Ukrainian like the
  rest of the repository.
- No `unwrap()` / `expect()` on anything that can fail at runtime (I/O, devices, parsing); return errors.
- `unsafe` only where an OS API needs it, minimal, each block with a `// SAFETY:` line.
- A behaviour change starts in the Python version; record the traces again, then follow in Rust.
