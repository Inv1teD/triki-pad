# triki-render API

Port of `src/ui/cap.js`, `motion.js`, `dial.js` to wgpu 30 (via `egui_wgpu::wgpu`). Everything is
re-exported from the crate root. Units: **egui points** for every screen position and size
(CSS pixels in the JS), **radians** for angles (except `set_step`, degrees, like JS), **seconds** for time,
**g** for acceleration, **deg/s** for gyro. Math is `f64` (glam `DQuat`/`DVec3`) on the CPU, `f32` on the GPU.

## Window side (what `crates/window` has to do)

```rust
// once, in the eframe creation context (cc.wgpu_render_state is Some):
triki_render::init(&render_state);

let mut scene = triki_render::CapScene::new();      // no GPU needed, pure state

// layout (JS layout()): `rect` = the whole window, `center` and `radius` from the stage tile
scene.resize(rect.width(), rect.height(), center /* egui::Pos2, points */, radius /* points */);

// every frame the scene is wanted (JS draw()):
let running = scene.step(dt);          // dt seconds, clamp to 0.05 yourself like JS; true = needs more frames
// paint FIRST (behind all tiles), full window rect:
ui.painter().add(scene.paint_callback(rect));
if running { ctx.request_repaint(); }   // else: sleep until a frame arrives or a resize
```

* `paint_callback` snapshots the scene state into one uniform buffer (a single `write_buffer` per frame,
  no allocation); nothing else is needed after `step`.
* The callback must cover the whole window (`rect` == the `width`/`height` given to `resize`), it draws the
  opaque floor, so tiles are drawn after (on top).
* Offscreen target: `Rgba16Float`, 4x MSAA + `Depth32Float`, size `rect * min(pixels_per_point, 2)`, recreated
  only when the size changes. It is drawn into egui's pass with a tone-map/blit triangle. egui's pass needs
  no depth and no MSAA; the output is opaque and picks sRGB vs linear by `RenderState::target_format`.
* After `Waves::add`, `set_pressed`, frames etc. call `ctx.request_repaint()` when `!running && scene.stirred()`
  (JS `onFrame`: `if (!running && scene.stirred()) wake()`).

## `CapScene`

| JS | Rust |
|---|---|
| `new CapScene(canvas)` | `CapScene::new()` |
| `scene.motion` / `.waves` / `.dial` | pub fields `motion: Motion`, `waves: Waves`, `dial: Dial` |
| `resize(w, h, center, radius)` | `resize(&mut self, width: f32, height: f32, center: egui::Pos2, radius: f32)` (points) |
| `setSensor(mount, over)` | `set_sensor(&mut self, mount: f64, over: bool)` (radians) |
| `mirror(mount)` | `mirror(&self, mount: f64) -> f64` |
| `setStep(deg)` | `set_step(&mut self, degrees: f64)` |
| `heading(q)` | `heading(&self, q: DQuat) -> f64` |
| `straighten()` | `straighten(&mut self)` |
| `stirred()` | `stirred(&self) -> bool` |
| `setPressed(down)` | `set_pressed(&mut self, down: bool)` |
| `step(dt)` | `step(&mut self, dt: f64) -> bool` true while it still needs frames |
| `render()` | folded into `paint_callback` |
| fields | pub `mount: f64`, `asleep: bool`, `searching: bool`, `up: DVec3` (scratch of `motion.up`), `still: f64` (set to 0 to force frames) |

`scene.dial.enabled = config.enabled` -> `scene.dial.enabled = ...`.

## The phone (Rust only)

`Device::{Cap, Phone}` picks the body drawn in the middle; the ring, floor and motion are shared.

* `set_device(&mut self, device: Device)`: before the first `step` it takes effect at once, later it
  runs a 0.6 s swap (the old body shrinks away, the new one grows in). Calling it again mid-swap turns
  the swap back without a jump. `scene.device` is the chosen device; read it, but set it only through this.
* `react(&mut self, kind: Reaction)`: `Reaction::{Shake, Flip, Tap}` flash the phone's screen. No effect
  on the cap. Call it when the gesture arrives, then `ctx.request_repaint()`.
* Everything else on the screen follows existing state: `searching` (radar sweep in step with the ring),
  `asleep` -> awake (lights up from the centre), `set_pressed` and `waves` (ripples), `motion.mark()`
  (tick), the turn progress of `dial`, tilt (the dot) and `dial.enabled` (green or white).
* Phone axes are the sensor's: +x right, +y top, +z out of the screen. Use `mount` 0.
* `step` returns false for an awake, still phone, as for the cap.

The mesh is in `src/phone.rs`, the screen and materials in `src/shaders/phone.wgsl` (appended to
`scene.wgsl`). `cargo run -p triki-render --example snapshot -- <dir> phone` renders its poses.

## `Motion` (motion.js)

`new()`, `reset()`, `turn_over()`, `ready() -> bool`, `push(&mut self, frame: [f64; 6], turn: f64)`
(`[gx,gy,gz,ax,ay,az]`, `turn` radians), `mark()`, `up(&self) -> DVec3`, `yaw(&self) -> f64`,
`sample(&mut self, dt, seen: impl FnMut(&MotionFrame)) -> (DQuat, DVec3)`.
Pub fields: `over: bool`, `bias: DVec3` (gyro bias to restore from / save to storage), `calm: f64` (seconds still),
`q: Option<DQuat>`.

## `Waves` (cap.js)

`Waves::new()`, `add(power)`, `step(dt)`, `height(dx, dy) -> f64` (points from the cap, about -1..1),
`len()`, `is_empty()`. `scene.waves.list.length > 0` -> `!scene.waves.is_empty()`.

## `Dial` (dial.js)

`pub step: f64` (radians), `pub enabled: bool`, `pub moving: bool`. The rest is driven by `CapScene::step`.
