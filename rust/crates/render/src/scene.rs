use crate::dial::{Dial, DialUpdate, LED};
use crate::geometry::{MAT_BOARD, MAT_BULB, part_table};
use crate::gpu::{FrameData, FrameUniform};
use crate::motion::Motion;
use crate::phone;
use crate::waves::Waves;
use glam::{DMat3, DMat4, DQuat, DVec2, DVec3, DVec4};
use std::f64::consts::{FRAC_PI_2, PI};
use std::sync::{Arc, Mutex};

const FLOOR: f64 = -0.33;
const CAMERA: DVec3 = DVec3::new(0.0, 7.1, 5.0);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Device {
    #[default]
    Cap,
    Phone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reaction {
    Shake,
    Flip,
    Tap,
}

const SWAP: f64 = 0.6;

pub struct CapScene {
    pub device: Device,
    pub motion: Motion,
    pub waves: Waves,
    pub dial: Dial,
    pub mount: f64,
    pub asleep: bool,
    pub searching: bool,
    pub up: DVec3,
    pub still: f64,
    pub(crate) shared: Arc<Mutex<FrameData>>,
    size: (f32, f32),
    center: (f32, f32),
    radius: f32,
    ring_radius: f64,
    align: f64,
    turning: f64,
    pressed: bool,
    press: (f64, f64),
    offset: DVec3,
    speed: DVec3,
    led: f64,
    wake: f64,
    time: f64,
    body_q: DQuat,
    body_pos: DVec3,
    face_z: f64,
    face_scale: DVec3,
    from: Device,
    swap: f64,
    tick: f64,
    react: [f64; 3],
    search: f64,
    pulse: f64,
}

impl Default for CapScene {
    fn default() -> Self {
        Self::new()
    }
}

impl CapScene {
    pub fn new() -> Self {
        Self {
            device: Device::Cap,
            motion: Motion::new(),
            waves: Waves::new(),
            dial: Dial::new(),
            mount: 0.0,
            asleep: true,
            searching: false,
            up: DVec3::ZERO,
            still: 0.0,
            shared: Arc::new(Mutex::new(FrameData::default())),
            size: (1.0, 1.0),
            center: (0.0, 0.0),
            radius: 100.0,
            ring_radius: 120.0,
            align: 0.0,
            turning: 0.0,
            pressed: false,
            press: (0.0, 0.0),
            offset: DVec3::ZERO,
            speed: DVec3::ZERO,
            led: 0.0,
            wake: 0.0,
            time: 0.0,
            body_q: DQuat::IDENTITY,
            body_pos: DVec3::ZERO,
            face_z: 0.0,
            face_scale: DVec3::ONE,
            from: Device::Cap,
            swap: 1.0,
            tick: 0.0,
            react: [0.0; 3],
            search: 0.0,
            pulse: 0.0,
        }
    }

    pub fn resize(&mut self, width: f32, height: f32, center: egui::Pos2, radius: f32) {
        self.size = (width.max(1.0), height.max(1.0));
        self.center = (center.x, center.y);
        self.radius = radius.max(1.0);
        self.ring_radius = radius as f64 * 1.2;
        self.still = 0.0;
    }

    pub fn set_device(&mut self, device: Device) {
        if device == self.device {
            return;
        }
        let shown = self.shown();
        self.device = device;
        self.still = 0.0;
        if self.time == 0.0 {
            self.from = device;
            return;
        }
        if device == shown || self.swap >= 0.5 {
            self.swap = 1.0 - self.swap;
        }
        self.from = if device == shown {
            other(device)
        } else {
            shown
        };
    }

    pub fn react(&mut self, kind: Reaction) {
        if self.device == Device::Phone {
            self.react[kind as usize] = 1.0;
            self.still = 0.0;
        }
    }

    fn shown(&self) -> Device {
        if self.swap < 0.5 {
            self.from
        } else {
            self.device
        }
    }

    pub fn set_sensor(&mut self, mount: f64, over: bool) {
        if over != self.motion.over {
            self.motion.turn_over();
            if self.motion.ready() {
                self.turning = PI;
            }
        }
        self.mount = self.mirror(mount);
    }

    pub fn mirror(&self, mount: f64) -> f64 {
        if self.motion.over { PI - mount } else { mount }
    }

    pub fn set_step(&mut self, degrees: f64) {
        self.dial.step = degrees.to_radians();
    }

    pub fn heading(&self, q: DQuat) -> f64 {
        heading(self.mount, q)
    }

    pub fn straighten(&mut self) {
        if let (true, Some(q)) = (self.motion.ready(), self.motion.q) {
            self.align = FRAC_PI_2 - self.heading(q);
        }
    }

    pub fn stirred(&self) -> bool {
        let Some(m) = self.motion.q else {
            return self.pressed;
        };
        let q = DQuat::from_rotation_z(self.align) * m;
        self.pressed || angle(q, self.body_q) > 0.004
    }

    pub fn set_pressed(&mut self, down: bool) {
        if down == self.pressed {
            return;
        }
        self.pressed = down;
        if down {
            self.led = 1.6;
            self.press.1 = 9.0;
            self.waves.add(1.0);
        } else {
            self.waves.add(0.3);
        }
        self.still = 0.0;
    }

    pub fn step(&mut self, dt: f64) -> bool {
        self.time += dt;
        self.waves.step(dt);
        let q;
        let mut lin = DVec3::ZERO;
        if !self.asleep && self.motion.ready() {
            if self.wake == 0.0 {
                self.straighten();
            }
            let (mount, align) = (self.mount, self.align);
            let dial = &mut self.dial;
            let tick = &mut self.tick;
            let (m, l) = self.motion.sample(dt, |f| {
                if f.hit {
                    *tick = 1.0;
                }
                dial.follow(heading(mount, f.q) + align, f.turn, f.hit)
            });
            let rz = DQuat::from_rotation_z(self.align);
            q = rz * m;
            lin = rz * l;
            self.wake = (self.wake + dt * 2.5).min(1.0);
        } else {
            let t = self.time;
            q = DQuat::from_rotation_x((t * 0.7).sin() * 0.13 - 0.05)
                * DQuat::from_rotation_y((t * 0.53).cos() * 0.15)
                * DQuat::from_rotation_z((t * 0.23).sin() * 0.5 - self.mount);
            self.wake = (self.wake - dt * 2.5).max(0.0);
        }
        self.swap = (self.swap + dt / SWAP).min(1.0);
        self.react = self.react.map(|r| fade(r, dt * 4.0));
        let seeking = self.asleep && self.searching;
        self.search +=
            ((if seeking { 1.0 } else { 0.0 }) - self.search) * (1.0 - (-dt * 5.0).exp());
        self.pulse = (self.pulse + dt * 0.55).fract();
        let before = self.body_q;
        self.body_q = if self.wake >= 1.0 {
            q
        } else {
            self.body_q.slerp(q, 1.0 - (-dt * 9.0).exp())
        };

        self.speed =
            (self.speed + lin * (34.0 * dt) + self.offset * (-150.0 * dt)) * (-13.0 * dt).exp();
        self.offset += self.speed * dt;
        let reach = self.offset.length();
        self.body_pos = self.offset;
        if reach > 0.001 {
            self.body_pos *= (reach / 0.55).tanh() * 0.55 / reach;
        }

        let p = &mut self.press;
        p.1 += ((if self.pressed { 1.0 } else { 0.0 }) - p.0) * 620.0 * dt - p.1 * 26.0 * dt;
        p.0 += p.1 * dt;
        self.face_z = -p.0 * 0.13;
        self.face_scale = DVec3::new(1.0 + p.0 * 0.012, 1.0 + p.0 * 0.012, 1.0 - p.0 * 0.12);
        self.turning *= (-dt * 6.0).exp();

        let ticking = self.tick;
        self.tick = fade(self.tick, dt * 7.0);

        let rest = if self.asleep {
            if self.searching {
                (self.time * 2.6).sin().max(0.0).powi(6) * 0.8
            } else {
                0.0
            }
        } else if self.pressed {
            0.75
        } else {
            0.0
        };
        self.led +=
            (rest - self.led) * (1.0 - (-dt * if self.led > rest { 5.0 } else { 22.0 }).exp());

        let scan = if self.asleep && self.searching {
            Some(FRAC_PI_2 + (self.time * 1.5).sin() * 1.75)
        } else {
            None
        };
        self.dial.update(
            dt,
            DialUpdate {
                heading: heading(self.mount, self.body_q),
                awake: !self.asleep && self.motion.ready(),
                glow: self.led,
                scan,
                swell: self.waves.height(self.ring_radius, 0.0),
            },
        );
        let moving = self.asleep
            || self.dial.moving
            || self.turning > 0.002
            || !self.waves.is_empty()
            || angle(before, self.body_q) > 0.0004
            || reach > 0.004
            || self.speed.length_squared() > 1e-4
            || self.press.1.abs() > 0.01
            || (self.led - rest).abs() > 0.004
            || self.wake < 1.0
            || self.swap < 1.0
            || ticking > 0.0
            || self.react.iter().any(|r| *r > 0.0);
        self.still = if moving { 0.0 } else { self.still + dt };
        self.still < 0.3
    }

    pub fn paint_callback(&self, rect: egui::Rect) -> egui::PaintCallback {
        {
            let mut g = self.shared.lock().unwrap_or_else(|e| e.into_inner());
            self.fill(&mut g);
        }
        egui_wgpu::Callback::new_paint_callback(
            rect,
            crate::SceneCallback {
                data: self.shared.clone(),
                rect,
            },
        )
    }

    pub fn frame_data(&self) -> FrameData {
        let mut d = FrameData::default();
        self.fill(&mut d);
        d
    }

    pub(crate) fn fill(&self, out: &mut FrameData) {
        let u = &mut out.uniform;
        let (w, h) = (self.size.0 as f64, self.size.1 as f64);
        let distance = CAMERA.length();
        let fov = 2.0 * ((h / 2.0) / (self.radius as f64 * distance)).atan();
        let near = 0.1;
        let far = 100.0;
        let top0 = near * (fov / 2.0).tan();
        let height = 2.0 * top0;
        let width = w / h * height;
        let offset_x = w / 2.0 - self.center.0 as f64;
        let offset_y = h / 2.0 - self.center.1 as f64;
        let left = -0.5 * width + offset_x * width / w;
        let top = top0 - offset_y * height / h;
        let proj = frustum(left, left + width, top - height, top, near, far).as_mat4();
        let view = look_at(CAMERA, DVec3::ZERO, DVec3::Y).as_mat4();
        let view_proj = proj * view;

        let world = DMat4::from_rotation_x(-FRAC_PI_2);
        let body = DMat4::from_rotation_translation(self.body_q, self.body_pos);
        let face = DMat4::from_translation(DVec3::new(0.0, 0.0, self.face_z))
            * DMat4::from_quat(
                DQuat::from_rotation_z(self.mount) * DQuat::from_rotation_y(self.turning),
            )
            * DMat4::from_scale(self.face_scale);
        let (scale, lift) = self.swapping();
        let swap = DMat4::from_translation(DVec3::Z * lift)
            * DMat4::from_rotation_z(lift)
            * DMat4::from_scale(DVec3::splat(scale));
        let shell = if scale < 1.0 {
            world * swap * body * face
        } else {
            world * body * face
        };
        let back = shell
            * DMat4::from_translation(DVec3::new(0.0, 0.0, 0.035))
            * DMat4::from_rotation_x(PI);
        let normal = |m: DMat4| {
            let n = DMat3::from_mat4(m).inverse().transpose();
            [n.x_axis, n.y_axis, n.z_axis].map(|c| [c.x as f32, c.y as f32, c.z as f32, 0.0])
        };

        u.view_proj = view_proj.to_cols_array_2d();
        u.view = view.to_cols_array_2d();
        u.proj = proj.to_cols_array_2d();
        u.model_shell = shell.as_mat4().to_cols_array_2d();
        u.model_back = back.as_mat4().to_cols_array_2d();
        u.nrm_shell = normal(shell);
        u.nrm_back = normal(back);
        u.cam = [CAMERA.x as f32, CAMERA.y as f32, CAMERA.z as f32, 1.0];
        let key = DVec3::new(-3.0, 6.0, 1.0).normalize();
        u.key = [key.x as f32, key.y as f32, key.z as f32, 1.1];

        let lamp = back.transform_point3(DVec3::new(0.0, 0.6, 0.22));
        let lamp_k = self.led * 3.2;
        u.lamp_pos = [lamp.x as f32, lamp.y as f32, lamp.z as f32, 4.0];
        u.lamp_col = [
            (LED.x * lamp_k) as f32,
            (LED.y * lamp_k) as f32,
            (LED.z * lamp_k) as f32,
            1.6,
        ];
        let d = &self.dial;
        u.dial_pos = [
            d.lamp_pos.x as f32,
            d.lamp_pos.y as f32,
            d.lamp_pos.z as f32,
            2.2,
        ];
        let dk = d.lamp_intensity;
        u.dial_col = [
            (d.tint.x * dk) as f32,
            (d.tint.y * dk) as f32,
            (d.tint.z * dk) as f32,
            1.8,
        ];

        u.env = [(0.42 + 0.58 * self.wake) as f32, 0.6, 1.0, 1.0];
        u.floor = [self.center.0, self.center.1, self.size.0, self.size.1];

        let down = (self.body_q * DVec3::new(0.0, 0.0, -1.0)).z;
        let face_k = (-down).max(0.25);
        let lift = 1.0 + self.body_pos.z.max(0.0) * 0.5;
        u.shadow = [
            (self.body_pos.x * 0.8) as f32,
            -0.32,
            (-self.body_pos.y * 0.8) as f32,
            lift as f32,
        ];
        u.halo = [
            self.body_pos.x as f32,
            -0.31,
            -self.body_pos.y as f32,
            (self.led * (0.2 + 0.25 * face_k)) as f32,
        ];
        u.misc = [
            self.led as f32,
            d.pointer as f32,
            (0.85 / lift) as f32,
            self.led.min(1.0) as f32,
        ];
        u.tint = [d.tint.x as f32, d.tint.y as f32, d.tint.z as f32, 1.0];
        u.bulb = [
            (0.35 + self.led * 0.9) as f32,
            (0.42 + self.led * 1.6) as f32,
            (0.38 + self.led) as f32,
            1.0,
        ];
        let flare = back.transform_point3(DVec3::new(0.0, 0.68, 0.14));
        u.flare = [flare.x as f32, flare.y as f32, flare.z as f32, 1.15];

        u.waves = [[0.0; 4]; 6];
        for (slot, w) in u.waves.iter_mut().zip(&self.waves.list) {
            *slot = [w.t as f32, w.power as f32, 0.0, 0.0];
        }
        for (i, (c, m, r)) in part_table().into_iter().enumerate() {
            u.part_a[i] = [c[0], c[1], c[2], m];
            let board = if i as u32 == MAT_BOARD { 1.0 } else { 0.0 };
            let bulb = if i as u32 == MAT_BULB { 1.0 } else { 0.0 };
            u.part_b[i] = [r, board, bulb, 0.0];
        }
        for (i, p) in d.pins.iter().enumerate() {
            u.pins[i] = [p.size, p.seen, p.green, p.white];
        }
        for (i, r) in d.ring.iter().enumerate() {
            u.ring[i] = [r.r, r.g, r.b, 0.0];
        }

        let ndc_z = |p: DVec3| {
            let c = view_proj * p.as_vec3().extend(1.0);
            c.z / c.w
        };
        out.phone = self.shown() == Device::Phone;
        if out.phone {
            u.lamp_col = [0.0, 0.0, 0.0, 1.6];
            self.fill_phone(u, world * swap, scale, lift);
        } else if scale < 1.0 {
            u.shadow[3] *= scale as f32;
            u.misc[2] *= scale as f32;
            u.halo[3] *= scale as f32;
            u.misc[3] *= scale as f32;
        }
        out.flare_first = ndc_z(flare) > ndc_z(back.transform_point3(DVec3::ZERO));
    }

    fn swapping(&self) -> (f64, f64) {
        let t = (2.0 * self.swap - 1.0).abs();
        let s = (t * t * (3.0 - 2.0 * t)).max(0.002);
        (s, (1.0 - s) * 0.6)
    }

    fn fill_phone(&self, u: &mut FrameUniform, root: DMat4, scale: f64, lift: f64) {
        let half = phone::HALF.as_dvec3();
        let turn =
            self.body_q * DQuat::from_rotation_z(self.mount) * DQuat::from_rotation_y(self.turning);
        let (x, y, z) = (turn * DVec3::X, turn * DVec3::Y, turn * DVec3::Z);
        let tall = x.z.abs() * half.x + y.z.abs() * half.y + z.z.abs() * half.z;
        let rest = half.z + phone::BUMP as f64;
        let above = (tall - half.z).max(0.0) * 0.62;
        let dip = self.press.0 * 0.05;
        let at = self.body_pos + DVec3::Z * (FLOOR + 0.05 + rest + above - dip);
        let model = root * DMat4::from_rotation_translation(turn, at);
        let n = DMat3::from_mat4(model).inverse().transpose();
        u.model_phone = model.as_mat4().to_cols_array_2d();
        u.nrm_phone =
            [n.x_axis, n.y_axis, n.z_axis].map(|c| [c.x as f32, c.y as f32, c.z as f32, 0.0]);

        let flat = |v: DVec3| DVec2::new(v.x, v.y);
        let (fx, fy, fz) = (flat(x), flat(y), flat(z));
        let along = if fx.length_squared() > fy.length_squared() {
            fx.normalize_or(DVec2::X)
        } else {
            -fy.normalize_or(DVec2::Y).perp()
        };
        let reach = |d: DVec2| {
            fx.dot(d).abs() * half.x + fy.dot(d).abs() * half.y + fz.dot(d).abs() * half.z
        };
        let high = (above + self.body_pos.z.max(0.0) + lift).min(1.0);
        u.foot_at = [
            (self.body_pos.x + 0.02) as f32,
            (self.body_pos.y - 0.02) as f32,
            along.x as f32,
            along.y as f32,
        ];
        u.foot_size = [
            (reach(along) * scale) as f32,
            (reach(along.perp()) * scale) as f32,
            (0.07 + high * 0.45) as f32,
            (0.92 * scale / (1.0 + high * 1.2)) as f32,
        ];

        let yaw = heading(self.mount, self.body_q) - FRAC_PI_2;
        let up = turn.inverse() * DVec3::Z;
        let d = &self.dial;
        let run = phone::wrap(d.from - d.pointer);
        let scan = FRAC_PI_2 + (self.time * 1.5).sin() * 1.75;
        let [shake, flip, tap] = self.react;
        u.scr = [
            self.wake as f32,
            self.press.0.clamp(0.0, 1.3) as f32,
            self.search as f32,
            (scan - yaw) as f32,
        ];
        u.scr2 = [
            (FRAC_PI_2 - yaw) as f32,
            run as f32,
            (self.tick * self.tick) as f32,
            0.0,
        ];
        u.scr3 = [
            (d.live * (0.5 + 0.5 * d.charge)) as f32,
            (up.x * 0.2) as f32,
            (up.y * 0.2) as f32,
            self.pulse as f32,
        ];
        let under = (-z.z).max(0.0);
        let spill = self.led * 0.32
            + flip * flip * 0.5
            + shake * 0.3
            + under * self.wake * 0.14 / (1.0 + high * 5.0);
        u.scr4 = [
            (shake * shake) as f32,
            (flip * flip) as f32,
            tap as f32,
            (spill * scale) as f32,
        ];
    }
}

fn other(device: Device) -> Device {
    match device {
        Device::Cap => Device::Phone,
        Device::Phone => Device::Cap,
    }
}

fn fade(x: f64, rate: f64) -> f64 {
    let x = x * (-rate).exp();
    if x > 0.01 { x } else { 0.0 }
}

fn frustum(l: f64, r: f64, b: f64, t: f64, n: f64, f: f64) -> DMat4 {
    DMat4::from_cols(
        DVec4::new(2.0 * n / (r - l), 0.0, 0.0, 0.0),
        DVec4::new(0.0, 2.0 * n / (t - b), 0.0, 0.0),
        DVec4::new((r + l) / (r - l), (t + b) / (t - b), f / (n - f), -1.0),
        DVec4::new(0.0, 0.0, n * f / (n - f), 0.0),
    )
}

fn look_at(eye: DVec3, target: DVec3, up: DVec3) -> DMat4 {
    let f = (target - eye).normalize();
    let s = f.cross(up).normalize();
    let u = s.cross(f);
    DMat4::from_cols(
        DVec4::new(s.x, u.x, -f.x, 0.0),
        DVec4::new(s.y, u.y, -f.y, 0.0),
        DVec4::new(s.z, u.z, -f.z, 0.0),
        DVec4::new(-s.dot(eye), -u.dot(eye), f.dot(eye), 1.0),
    )
}

fn heading(mount: f64, q: DQuat) -> f64 {
    let top = q * DVec3::new(-mount.sin(), mount.cos(), 0.0);
    top.y.atan2(top.x)
}

fn angle(a: DQuat, b: DQuat) -> f64 {
    2.0 * a.dot(b).abs().min(1.0).acos()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene() -> CapScene {
        let mut s = CapScene::new();
        s.resize(1280.0, 800.0, egui::pos2(640.0, 380.0), 160.0);
        s
    }

    #[test]
    fn asleep_scene_keeps_running() {
        let mut s = scene();
        assert!(s.step(1.0 / 60.0));
    }

    #[test]
    fn awake_still_scene_settles() {
        let mut s = scene();
        s.asleep = false;
        for _ in 0..30 {
            s.motion.push([0.0, 0.0, 0.0, 0.0, 0.0, 1.0], 0.0);
        }
        let mut running = true;
        for _ in 0..600 {
            running = s.step(1.0 / 60.0);
            if !running {
                break;
            }
        }
        assert!(!running);
        assert!(!s.stirred());
    }

    #[test]
    fn press_lights_the_led_and_adds_a_wave() {
        let mut s = scene();
        s.asleep = false;
        s.motion.push([0.0, 0.0, 0.0, 0.0, 0.0, 1.0], 0.0);
        s.set_pressed(true);
        assert_eq!(s.waves.len(), 1);
        s.step(0.02);
        assert!(s.led > 0.5);
        assert!(s.stirred());
        s.set_pressed(false);
        assert_eq!(s.waves.len(), 2);
    }

    #[test]
    fn mirror_is_an_involution() {
        let mut s = scene();
        let m = 0.7;
        assert_eq!(s.mirror(m), m);
        s.set_sensor(m, true);
        assert!((s.mirror(s.mirror(m)) - m).abs() < 1e-12);
        assert!(s.motion.over);
    }

    fn phone() -> CapScene {
        let mut s = scene();
        s.set_device(Device::Phone);
        s.asleep = false;
        for _ in 0..30 {
            s.motion.push([0.0, 0.0, 0.0, 0.0, 0.0, 1.0], 0.0);
        }
        s
    }

    fn settles(s: &mut CapScene) -> bool {
        (0..900).any(|_| !s.step(1.0 / 60.0))
    }

    #[test]
    fn phone_sleeps_when_awake_and_still() {
        let mut s = phone();
        assert!(settles(&mut s));
        for kind in [Reaction::Shake, Reaction::Flip, Reaction::Tap] {
            s.react(kind);
            assert!(s.step(1.0 / 60.0));
            assert!(settles(&mut s));
        }
        s.motion.mark();
        assert!(settles(&mut s));
    }

    #[test]
    fn cap_ignores_reactions() {
        let mut s = scene();
        s.react(Reaction::Shake);
        assert_eq!(s.react, [0.0; 3]);
    }

    #[test]
    fn swap_runs_and_finishes() {
        let mut s = phone();
        assert_eq!(s.shown(), Device::Phone);
        assert!(settles(&mut s));
        s.set_device(Device::Cap);
        assert_eq!(s.shown(), Device::Phone);
        for _ in 0..30 {
            assert!(s.step(1.0 / 60.0));
        }
        assert_eq!(s.shown(), Device::Cap);
        assert!(settles(&mut s));
        assert_eq!(s.swapping(), (1.0, 0.0));
    }

    #[test]
    fn swap_turns_back_without_a_jump() {
        for steps in [6, 28] {
            let mut s = phone();
            s.step(1.0 / 60.0);
            s.set_device(Device::Cap);
            for _ in 0..steps {
                s.step(1.0 / 60.0);
            }
            let (shown, before) = (s.shown(), s.swapping().0);
            s.set_device(Device::Phone);
            assert_eq!(s.shown(), shown);
            assert!((s.swapping().0 - before).abs() < 1e-9);
            assert!(settles(&mut s));
            assert_eq!(s.shown(), Device::Phone);
        }
    }

    #[test]
    fn phone_uniform_is_finite_in_any_pose() {
        for a in [
            [0.0, 0.0, 1.0],
            [0.0, 1.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 0.0, -1.0],
        ] {
            let mut s = scene();
            s.set_device(Device::Phone);
            s.asleep = false;
            for _ in 0..30 {
                s.motion.push([0.0, 0.0, 0.0, a[0], a[1], a[2]], 0.0);
            }
            s.step(0.016);
            s.set_device(Device::Cap);
            for _ in 0..40 {
                s.step(0.016);
                let d = s.frame_data();
                let all: &[f32] = bytemuck::cast_slice(bytemuck::bytes_of(&d.uniform));
                assert!(all.iter().all(|x| x.is_finite()));
            }
        }
    }

    #[test]
    fn uniform_is_finite() {
        let mut s = scene();
        s.step(0.016);
        let d = s.frame_data();
        let bytes: &[f32] = bytemuck::cast_slice(bytemuck::bytes_of(&d.uniform));
        assert!(bytes.iter().all(|x| x.is_finite()));
    }
}
