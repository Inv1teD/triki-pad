use crate::geometry::{Mesh, PartVertex};
use glam::{Vec2, Vec3};
use std::f32::consts::{FRAC_PI_2, TAU};

pub const HALF: Vec3 = Vec3::new(0.468, 0.98, 0.0525);
pub const BUMP: f32 = 0.068;
const CORNER: f32 = 0.165;
const ARC: usize = 20;

pub const BODY: u32 = 0;
pub const SCREEN: u32 = 1;
pub const RING: u32 = 2;
pub const LENS: u32 = 3;
pub const FLASH: u32 = 4;
pub const DARK: u32 = 5;

#[derive(Clone, Copy)]
struct Outline {
    half: Vec2,
    radius: f32,
    power: f32,
}

impl Outline {
    fn ring(&self, inset: f32) -> Vec<(Vec2, Vec2)> {
        let half = self.half - inset;
        let r = (self.radius - inset).max(0.0);
        let e = 2.0 / self.power;
        let mut out = Vec::with_capacity(4 * (ARC + 1));
        for (k, sign) in [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)]
            .into_iter()
            .enumerate()
        {
            for i in 0..=ARC {
                let t = i as f32 / ARC as f32;
                let a = (if k % 2 == 0 { t } else { 1.0 - t }) * FRAC_PI_2;
                let (s, c) = (a.sin().max(0.0), a.cos().max(0.0));
                let sign = Vec2::from(sign);
                let p = Vec2::new(c.powf(e), s.powf(e)) * r + half - r;
                let n = Vec2::new(c.powf(2.0 - e), s.powf(2.0 - e)).normalize_or_zero();
                out.push((p * sign, n * sign));
            }
        }
        out
    }
}

#[derive(Clone, Copy)]
struct Place {
    at: Vec3,
    u: Vec3,
    v: Vec3,
    w: Vec3,
}

impl Place {
    fn point(&self, p: Vec2, z: f32) -> Vec3 {
        self.at + self.u * p.x + self.v * p.y + self.w * z
    }
}

struct Step {
    inset: f32,
    z: f32,
    out: f32,
    up: f32,
}

fn round(from: (f32, f32), radius: Vec2, start: f32, end: f32, n: usize) -> Vec<Step> {
    (0..=n)
        .map(|i| {
            let a = start + (end - start) * i as f32 / n as f32;
            Step {
                inset: from.0 - radius.x * a.cos(),
                z: from.1 + radius.y * a.sin(),
                out: a.cos() / radius.x,
                up: a.sin() / radius.y,
            }
        })
        .collect()
}

#[derive(Default)]
struct Builder {
    mesh: Mesh<PartVertex>,
}

impl Builder {
    fn push(&mut self, pos: Vec3, nrm: Vec3, uv: Vec2, mat: u32) -> u32 {
        self.mesh.vertices.push(PartVertex {
            pos: pos.into(),
            nrm: nrm.normalize_or_zero().into(),
            uv: uv.into(),
            mat,
        });
        self.mesh.vertices.len() as u32 - 1
    }

    fn loft(&mut self, o: Outline, steps: &[Step], place: Place, mat: u32) {
        let mut last: Option<u32> = None;
        for s in steps {
            let ring = o.ring(s.inset);
            let n = ring.len() as u32;
            let base = self.mesh.vertices.len() as u32;
            for (p, out) in ring {
                let normal = (place.u * out.x + place.v * out.y) * s.out + place.w * s.up;
                self.push(place.point(p, s.z), normal, p / o.half.x, mat);
            }
            if let Some(before) = last {
                for i in 0..n {
                    let j = (i + 1) % n;
                    self.mesh.indices.extend_from_slice(&[
                        before + i,
                        before + j,
                        base + i,
                        before + j,
                        base + j,
                        base + i,
                    ]);
                }
            }
            last = Some(base);
        }
    }

    fn lid(&mut self, o: Outline, inset: f32, z: f32, place: Place, mat: u32) {
        let centre = self.push(place.point(Vec2::ZERO, z), place.w, Vec2::ZERO, mat);
        let ring = o.ring(inset);
        let n = ring.len() as u32;
        for (p, _) in ring {
            self.push(place.point(p, z), place.w, p / o.half.x, mat);
        }
        for i in 0..n {
            self.mesh.indices.extend_from_slice(&[
                centre,
                centre + 1 + i,
                centre + 1 + (i + 1) % n,
            ]);
        }
    }

    fn slab(&mut self, o: Outline, height: f32, edge: f32, place: Place, mat: u32) {
        let mut steps = vec![Step {
            inset: 0.0,
            z: 0.0,
            out: 1.0,
            up: 0.0,
        }];
        steps.extend(round(
            (edge, height - edge),
            Vec2::splat(edge),
            0.0,
            FRAC_PI_2,
            6,
        ));
        self.loft(o, &steps, place, mat);
        self.lid(o, edge, height, place, mat);
    }
}

fn disc(r: f32) -> Outline {
    Outline {
        half: Vec2::splat(r),
        radius: r,
        power: 2.0,
    }
}

fn behind(x: f32, y: f32, z: f32) -> Place {
    Place {
        at: Vec3::new(x, y, -HALF.z - z),
        u: Vec3::NEG_X,
        v: Vec3::Y,
        w: Vec3::NEG_Z,
    }
}

fn body(b: &mut Builder) {
    let o = Outline {
        half: HALF.truncate(),
        radius: CORNER,
        power: 2.35,
    };
    let front = Place {
        at: Vec3::ZERO,
        u: Vec3::X,
        v: Vec3::Y,
        w: Vec3::Z,
    };
    let (near, far) = (0.021, 0.036);
    let mut steps = round((far, far - HALF.z), Vec2::splat(far), -FRAC_PI_2, 0.0, 10);
    steps.extend(round(
        (near, HALF.z - near),
        Vec2::splat(near),
        0.0,
        FRAC_PI_2,
        8,
    ));
    b.loft(o, &steps, front, BODY);
    b.lid(o, far, 0.0, behind(0.0, 0.0, 0.0), BODY);

    let glass = Place {
        at: Vec3::Z * (HALF.z - 0.002),
        ..front
    };
    let edge = round((0.027, 0.0), Vec2::new(0.009, 0.005), 0.0, FRAC_PI_2, 5);
    b.loft(o, &edge, glass, SCREEN);
    b.lid(o, 0.027, 0.005, glass, SCREEN);
}

fn back(b: &mut Builder) {
    let plateau = Outline {
        half: Vec2::new(0.44, 0.243),
        radius: 0.142,
        power: 2.35,
    };
    let top = behind(0.0, 0.709, 0.0);
    let (foot, edge, high) = (0.012, 0.016, 0.040);
    let mut steps: Vec<Step> = (0..=6)
        .map(|i| {
            let a = i as f32 / 6.0 * FRAC_PI_2;
            Step {
                inset: -foot * (1.0 - a.sin()),
                z: foot * (1.0 - a.cos()),
                out: a.sin(),
                up: a.cos(),
            }
        })
        .collect();
    steps.extend(round(
        (edge, high - edge),
        Vec2::splat(edge),
        0.0,
        FRAC_PI_2,
        8,
    ));
    b.loft(plateau, &steps, top, BODY);
    b.lid(plateau, edge, high, top, BODY);

    for (x, y) in [(0.298, 0.826), (0.298, 0.592), (0.094, 0.709)] {
        let at = behind(x, y, high);
        let r = disc(0.106);
        let mut collar = vec![Step {
            inset: 0.0,
            z: 0.0,
            out: 1.0,
            up: 0.0,
        }];
        collar.extend(round((0.008, 0.013), Vec2::splat(0.008), 0.0, FRAC_PI_2, 6));
        b.loft(r, &collar, at, BODY);
        let mut ring = round((0.015, 0.021), Vec2::splat(0.007), 0.0, FRAC_PI_2, 6);
        ring.push(Step {
            inset: 0.017,
            z: 0.028,
            out: -0.8,
            up: 0.6,
        });
        ring.push(Step {
            inset: 0.022,
            z: 0.024,
            out: -0.8,
            up: 0.6,
        });
        b.loft(r, &ring, at, RING);
        let glass = Place {
            at: at.at + at.w * 0.024,
            ..at
        };
        b.lid(disc(0.084), 0.0, 0.0, glass, LENS);
    }
    b.slab(
        disc(0.038),
        0.002,
        0.0015,
        behind(-0.316, 0.826, high),
        FLASH,
    );
    b.lid(disc(0.007), 0.0, 0.0008, behind(-0.316, 0.709, high), DARK);
    b.slab(
        disc(0.036),
        0.002,
        0.0015,
        behind(-0.316, 0.592, high),
        DARK,
    );
}

fn buttons(b: &mut Builder) {
    for (side, y, half, tall) in [
        (-1.0, 0.565, 0.042, 0.009),
        (-1.0, 0.40, 0.07, 0.009),
        (-1.0, 0.225, 0.07, 0.009),
        (1.0, 0.33, 0.115, 0.009),
        (1.0, -0.18, 0.095, 0.0015),
    ] {
        let place = Place {
            at: Vec3::new(side * (HALF.x - 0.001), y, 0.004),
            u: Vec3::Y,
            v: Vec3::Z,
            w: Vec3::X * side,
        };
        let o = Outline {
            half: Vec2::new(half, 0.017),
            radius: 0.017,
            power: 2.0,
        };
        b.slab(o, tall + 0.001, (tall * 0.5).min(0.004), place, BODY);
    }
}

pub fn mesh() -> Mesh<PartVertex> {
    let mut b = Builder::default();
    body(&mut b);
    back(&mut b);
    buttons(&mut b);
    b.mesh
}

pub fn wrap(a: f64) -> f64 {
    let t = TAU as f64;
    a - t * (a / t).round()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mesh_is_sound() {
        let m = mesh();
        assert_eq!(m.indices.len() % 3, 0);
        assert!(m.indices.iter().all(|i| (*i as usize) < m.vertices.len()));
        for v in &m.vertices {
            assert!(v.pos.iter().chain(&v.uv).all(|x| x.is_finite()));
            assert!((Vec3::from(v.nrm).length() - 1.0).abs() < 1e-3);
            assert!(v.mat <= DARK);
        }
    }

    #[test]
    fn mesh_fits_inside_the_pins() {
        for v in &mesh().vertices {
            let [x, y, z] = v.pos;
            assert!(x.hypot(y) < 1.05, "{x} {y}");
            assert!(x.abs() < HALF.x + 0.012 && y.abs() <= HALF.y + 1e-5);
            assert!((-HALF.z - BUMP - 1e-4..=HALF.z + 0.004).contains(&z), "{z}");
        }
    }

    #[test]
    fn screen_faces_up_and_lenses_face_down() {
        let m = mesh();
        let faces = |mat: u32, z: f32| {
            m.vertices
                .iter()
                .filter(|v| v.mat == mat)
                .any(|v| v.nrm[2] == z)
        };
        assert!(faces(SCREEN, 1.0) && faces(LENS, -1.0));
    }
}
