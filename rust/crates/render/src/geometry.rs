use bytemuck::{Pod, Zeroable};
use glam::{Mat3, Vec2, Vec3};
use std::f32::consts::{FRAC_PI_2, TAU};

pub const TEETH: usize = 21;
pub const ROWS: usize = 150;
pub const COLS: usize = TEETH * 22;

pub const PROFILE: [[f32; 3]; 19] = [
    [0.0, 0.235, 0.0],
    [0.4, 0.234, 0.0],
    [0.7, 0.230, 0.0],
    [0.775, 0.222, 0.0],
    [0.82, 0.202, 0.0],
    [0.848, 0.165, 0.05],
    [0.862, 0.115, 0.2],
    [0.872, 0.06, 0.42],
    [0.888, -0.005, 0.66],
    [0.91, -0.07, 0.86],
    [0.934, -0.125, 1.0],
    [0.944, -0.15, 1.0],
    [0.937, -0.163, 1.0],
    [0.922, -0.152, 1.0],
    [0.898, -0.10, 0.9],
    [0.874, -0.04, 0.66],
    [0.852, 0.02, 0.42],
    [0.836, 0.07, 0.2],
    [0.826, 0.10, 0.0],
];

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default, Debug)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub nrm: [f32; 3],
    pub uv: [f32; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default, Debug)]
pub struct PartVertex {
    pub pos: [f32; 3],
    pub nrm: [f32; 3],
    pub uv: [f32; 2],
    pub mat: u32,
}

#[derive(Default)]
pub struct Mesh<V> {
    pub vertices: Vec<V>,
    pub indices: Vec<u32>,
}

fn catmull_point(points: &[Vec3], t: f32) -> Vec3 {
    let l = points.len();
    let p = (l - 1) as f32 * t;
    let mut int = p.floor() as usize;
    let mut weight = p - int as f32;
    if weight == 0.0 && int == l - 1 {
        int = l - 2;
        weight = 1.0;
    }
    let p1 = points[int];
    let p2 = points[int + 1];
    let p0 = if int == 0 {
        points[0] - points[1] + points[0]
    } else {
        points[int - 1]
    };
    let p3 = if int + 2 < l {
        points[int + 2]
    } else {
        points[l - 1] - points[l - 2] + points[l - 1]
    };
    let mut dt0 = p0.distance_squared(p1).powf(0.25);
    let mut dt1 = p1.distance_squared(p2).powf(0.25);
    let mut dt2 = p2.distance_squared(p3).powf(0.25);
    if dt1 < 1e-4 {
        dt1 = 1.0;
    }
    if dt0 < 1e-4 {
        dt0 = dt1;
    }
    if dt2 < 1e-4 {
        dt2 = dt1;
    }
    let axis = |x0: f32, x1: f32, x2: f32, x3: f32| {
        let mut t1 = (x1 - x0) / dt0 - (x2 - x0) / (dt0 + dt1) + (x2 - x1) / dt1;
        let mut t2 = (x2 - x1) / dt1 - (x3 - x1) / (dt1 + dt2) + (x3 - x2) / dt2;
        t1 *= dt1;
        t2 *= dt1;
        let c2 = -3.0 * x1 + 3.0 * x2 - 2.0 * t1 - t2;
        let c3 = 2.0 * x1 - 2.0 * x2 + t1 + t2;
        x1 + t1 * weight + c2 * weight * weight + c3 * weight * weight * weight
    };
    Vec3::new(
        axis(p0.x, p1.x, p2.x, p3.x),
        axis(p0.y, p1.y, p2.y, p3.y),
        axis(p0.z, p1.z, p2.z, p3.z),
    )
}

pub fn spaced_points(points: &[Vec3], divisions: usize) -> Vec<Vec3> {
    const ARC: usize = 200;
    let mut lengths = Vec::with_capacity(ARC + 1);
    lengths.push(0.0f32);
    let mut last = catmull_point(points, 0.0);
    let mut sum = 0.0;
    for p in 1..=ARC {
        let cur = catmull_point(points, p as f32 / ARC as f32);
        sum += cur.distance(last);
        lengths.push(sum);
        last = cur;
    }
    let total = lengths[ARC];
    (0..=divisions)
        .map(|d| {
            let target = d as f32 / divisions as f32 * total;
            let (mut lo, mut hi) = (0usize, ARC);
            let mut i;
            while lo <= hi {
                i = lo + (hi - lo) / 2;
                let c = lengths[i] - target;
                if c < 0.0 {
                    lo = i + 1;
                } else if c > 0.0 {
                    if i == 0 {
                        break;
                    }
                    hi = i - 1;
                } else {
                    hi = i;
                    break;
                }
            }
            i = hi;
            let t = if lengths[i] == target {
                i as f32 / ARC as f32
            } else {
                let before = lengths[i];
                let after = lengths[i + 1];
                (i as f32 + (target - before) / (after - before)) / ARC as f32
            };
            catmull_point(points, t.clamp(0.0, 1.0))
        })
        .collect()
}

pub fn compute_normals(pos: &[[f32; 3]], index: &[u32]) -> Vec<Vec3> {
    let mut n = vec![Vec3::ZERO; pos.len()];
    for t in index.chunks_exact(3) {
        let (a, b, c) = (t[0] as usize, t[1] as usize, t[2] as usize);
        let (pa, pb, pc) = (Vec3::from(pos[a]), Vec3::from(pos[b]), Vec3::from(pos[c]));
        let f = (pc - pb).cross(pa - pb);
        n[a] += f;
        n[b] += f;
        n[c] += f;
    }
    for v in n.iter_mut() {
        *v = v.normalize_or_zero();
    }
    n
}

pub fn shell() -> Mesh<Vertex> {
    let points: Vec<Vec3> = PROFILE.iter().map(|p| Vec3::from(*p)).collect();
    let profile = spaced_points(&points, ROWS);
    let mut pos: Vec<[f32; 3]> = Vec::with_capacity((ROWS + 1) * (COLS + 1));
    let mut uv: Vec<[f32; 2]> = Vec::with_capacity(pos.capacity());
    let mut index = Vec::with_capacity(ROWS * COLS * 6);
    for (i, pr) in profile.iter().enumerate() {
        let (r0, h, k) = (pr.x, pr.y, pr.z);
        let inner = if i as f32 > ROWS as f32 * 0.62 {
            0.8
        } else {
            1.0
        };
        for j in 0..=COLS {
            let a = j as f32 / COLS as f32 * TAU;
            let ridge = (0.5 + 0.5 * (a * TEETH as f32).cos()).powf(1.7);
            let kk = k.max(0.0);
            let r = r0.max(0.0) + kk * (ridge * 0.085 - 0.022) * inner;
            let z = h - kk * ridge * 0.02;
            let x = a.cos() * r;
            let y = a.sin() * r;
            pos.push([x, y, z]);
            uv.push([x / 2.0 + 0.5, 0.5 - y / 2.0]);
            if i < ROWS && j < COLS {
                let p = (i * (COLS + 1) + j) as u32;
                let w = COLS as u32 + 1;
                index.extend_from_slice(&[p, p + w, p + 1, p + 1, p + w, p + w + 1]);
            }
        }
    }
    let mut normals = compute_normals(&pos, &index);
    for i in 0..=ROWS {
        let p = i * (COLS + 1);
        let v = (normals[p] + normals[p + COLS]).normalize_or_zero();
        normals[p] = v;
        normals[p + COLS] = v;
        if i == 0 {
            for n in normals.iter_mut().take(COLS + 1) {
                *n = Vec3::Z;
            }
        }
    }
    let vertices = (0..pos.len())
        .map(|i| Vertex {
            pos: pos[i],
            nrm: normals[i].into(),
            uv: uv[i],
        })
        .collect();
    Mesh {
        vertices,
        indices: index,
    }
}

pub fn pin() -> Mesh<Vertex> {
    let (w, h, d) = (0.03f32, 1.0f32, 0.15f32);
    let faces: [([f32; 3], [f32; 3], [f32; 3]); 6] = [
        ([0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
        ([0.0, 0.0, -1.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
        ([1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]),
        ([-1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
        ([0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, -1.0]),
        ([0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
    ];
    let size = Vec3::new(w, h, d);
    let mut pos: Vec<[f32; 3]> = Vec::new();
    let mut index = Vec::new();
    for (n, u, v) in faces {
        let (n, u, v) = (Vec3::from(n), Vec3::from(u), Vec3::from(v));
        let base = pos.len() as u32;
        for (su, sv) in [(-1.0, 1.0), (1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)] {
            let p = (n * 0.5 + u * 0.5 * su + v * 0.5 * sv) * size + Vec3::new(0.0, 0.5, 0.0);
            pos.push(p.into());
        }
        index.extend_from_slice(&[base, base + 2, base + 1, base + 2, base + 3, base + 1]);
    }
    for p in pos.iter_mut() {
        if p[1] < 0.5 {
            continue;
        }
        if p[2] > 0.0 {
            p[1] = 0.62;
        }
        p[0] *= 0.72;
    }
    let normals = compute_normals(&pos, &index);
    let vertices = pos
        .iter()
        .zip(&normals)
        .map(|(p, n)| Vertex {
            pos: *p,
            nrm: (*n).into(),
            uv: [0.0; 2],
        })
        .collect();
    Mesh {
        vertices,
        indices: index,
    }
}

pub fn glass() -> Mesh<Vertex> {
    let dome: Vec<Vec2> = (0..=24)
        .map(|i| {
            let t = i as f32 / 24.0;
            Vec2::new(
                0.85 * (t * FRAC_PI_2).sin(),
                0.13 * (t * FRAC_PI_2).cos().max(0.0).powf(0.55),
            )
        })
        .collect();
    let segments = 96usize;
    let n = dome.len();
    let mut init = Vec::with_capacity(n);
    let mut prev = Vec2::ZERO;
    for j in 0..n {
        if j == 0 || j < n - 1 {
            let dx = dome[j + 1].x - dome[j].x;
            let dy = dome[j + 1].y - dome[j].y;
            let cur = Vec2::new(dy, -dx);
            if j == 0 {
                prev = cur;
                init.push(cur.normalize_or_zero());
            } else {
                init.push((cur + prev).normalize_or_zero());
                prev = cur;
            }
        } else {
            init.push(prev.normalize_or_zero());
        }
    }
    let mut vertices = Vec::new();
    for i in 0..=segments {
        let phi = i as f32 / segments as f32 * TAU;
        let (s, c) = phi.sin_cos();
        for j in 0..n {
            let p = dome[j];
            let nn = init[j];
            vertices.push(Vertex {
                pos: [p.x * s, p.y, p.x * c],
                nrm: [nn.x * s, nn.y, nn.x * c],
                uv: [0.0; 2],
            });
        }
    }
    let mut indices = Vec::new();
    for i in 0..segments {
        for j in 0..n - 1 {
            let base = (j + n * i) as u32;
            let a = base;
            let b = base + n as u32;
            let c = base + n as u32 + 1;
            let d = base + 1;
            indices.extend_from_slice(&[a, b, d, c, d, b]);
        }
    }
    Mesh { vertices, indices }
}

fn srgb(c: u32) -> [f32; 3] {
    let f = |v: u32| {
        let x = v as f32 / 255.0;
        if x <= 0.04045 {
            x / 12.92
        } else {
            ((x + 0.055) / 1.055).powf(2.4)
        }
    };
    [f((c >> 16) & 255), f((c >> 8) & 255), f(c & 255)]
}

pub const MAT_BLACK: u32 = 0;
pub const MAT_TAN: u32 = 1;
pub const MAT_STEEL: u32 = 2;
pub const MAT_GOLD: u32 = 3;
pub const MAT_POST: u32 = 4;
pub const MAT_BOARD: u32 = 5;
pub const MAT_BULB: u32 = 6;

pub fn part_table() -> [([f32; 3], f32, f32); 8] {
    [
        (srgb(0x15191a), 0.2, 0.5),
        (srgb(0xb9a27c), 0.1, 0.6),
        (srgb(0xd5d8da), 1.0, 0.3),
        (srgb(0xc9a24c), 1.0, 0.32),
        (srgb(0x86b596), 0.0, 0.2),
        ([1.0; 3], 0.0, 0.42),
        ([1.0; 3], 0.0, 1.0),
        ([1.0; 3], 0.0, 1.0),
    ]
}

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
        (self.mesh.vertices.len() - 1) as u32
    }

    fn cuboid(&mut self, c: Vec3, size: Vec3, turn: f32, mat: u32) {
        let rot = Mat3::from_rotation_z(turn);
        let faces: [([f32; 3], [f32; 3], [f32; 3]); 6] = [
            ([0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
            ([0.0, 0.0, -1.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
            ([1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]),
            ([-1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
            ([0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, -1.0]),
            ([0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
        ];
        for (n, u, v) in faces {
            let (n, u, v) = (Vec3::from(n), Vec3::from(u), Vec3::from(v));
            let mut ids = [0u32; 4];
            for (k, (su, sv)) in [(-1.0, 1.0), (1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)]
                .into_iter()
                .enumerate()
            {
                let local = (n * 0.5 + u * 0.5 * su + v * 0.5 * sv) * size;
                ids[k] = self.push(c + rot * local, rot * n, Vec2::ZERO, mat);
            }
            self.mesh
                .indices
                .extend_from_slice(&[ids[0], ids[2], ids[1], ids[2], ids[3], ids[1]]);
        }
    }

    fn torus(
        &mut self,
        center: Vec3,
        radius: f32,
        tube: f32,
        radial: usize,
        tubular: usize,
        mat: u32,
    ) {
        let base = self.mesh.vertices.len() as u32;
        for j in 0..=radial {
            for i in 0..=tubular {
                let u = i as f32 / tubular as f32 * TAU;
                let v = j as f32 / radial as f32 * TAU;
                let p = Vec3::new(
                    (radius + tube * v.cos()) * u.cos(),
                    (radius + tube * v.cos()) * u.sin(),
                    tube * v.sin(),
                );
                let n = p - Vec3::new(radius * u.cos(), radius * u.sin(), 0.0);
                self.push(center + p, n, Vec2::ZERO, mat);
            }
        }
        let w = tubular as u32 + 1;
        for j in 1..=radial as u32 {
            for i in 1..=tubular as u32 {
                let a = base + w * j + i - 1;
                let b = base + w * (j - 1) + i - 1;
                let c = base + w * (j - 1) + i;
                let d = base + w * j + i;
                self.mesh.indices.extend_from_slice(&[a, b, d, b, c, d]);
            }
        }
    }

    fn post(&mut self, x: f32, mat: u32) {
        let (rt, rb, h, seg) = (0.062f32, 0.085f32, 0.06f32, 32usize);
        let rot = Mat3::from_rotation_x(FRAC_PI_2);
        let at = Vec3::new(x, 0.0, 0.03);
        let slope = (rb - rt) / h;
        let mut grid = [[0u32; 33]; 2];
        for (y, row) in grid.iter_mut().enumerate() {
            let v = y as f32;
            let radius = v * (rb - rt) + rt;
            for (xx, cell) in row.iter_mut().enumerate().take(seg + 1) {
                let theta = xx as f32 / seg as f32 * TAU;
                let (s, c) = theta.sin_cos();
                let p = Vec3::new(radius * s, -v * h + h / 2.0, radius * c);
                *cell = self.push(at + rot * p, rot * Vec3::new(s, slope, c), Vec2::ZERO, mat);
            }
        }
        for x in 0..seg {
            let (a, b, c, d) = (grid[0][x], grid[1][x], grid[1][x + 1], grid[0][x + 1]);
            self.mesh.indices.extend_from_slice(&[a, b, d, b, c, d]);
        }
        for (sign, radius) in [(1.0f32, rt), (-1.0, rb)] {
            let centre = self.push(
                at + rot * Vec3::new(0.0, h / 2.0 * sign, 0.0),
                rot * Vec3::new(0.0, sign, 0.0),
                Vec2::ZERO,
                mat,
            );
            let start = self.mesh.vertices.len() as u32;
            for xx in 0..=seg {
                let theta = xx as f32 / seg as f32 * TAU;
                let (s, c) = theta.sin_cos();
                self.push(
                    at + rot * Vec3::new(radius * s, h / 2.0 * sign, radius * c),
                    rot * Vec3::new(0.0, sign, 0.0),
                    Vec2::ZERO,
                    mat,
                );
            }
            for i in 0..seg as u32 {
                let (a, b) = (start + i, start + i + 1);
                if sign > 0.0 {
                    self.mesh.indices.extend_from_slice(&[a, b, centre]);
                } else {
                    self.mesh.indices.extend_from_slice(&[b, a, centre]);
                }
            }
        }
    }
}

pub fn parts() -> Mesh<PartVertex> {
    let mut b = Builder {
        mesh: Mesh {
            vertices: Vec::new(),
            indices: Vec::new(),
        },
    };

    let centre = b.push(Vec3::ZERO, Vec3::Z, Vec2::new(0.5, 0.5), MAT_BOARD);
    let first = b.mesh.vertices.len() as u32;
    for i in 0..=96u32 {
        let a = i as f32 / 96.0 * TAU;
        let (s, c) = a.sin_cos();
        b.push(
            Vec3::new(0.85 * c, 0.85 * s, 0.0),
            Vec3::Z,
            Vec2::new((c + 1.0) / 2.0, 1.0 - (s + 1.0) / 2.0),
            MAT_BOARD,
        );
    }
    for i in 0..96u32 {
        b.mesh
            .indices
            .extend_from_slice(&[first + i, first + i + 1, centre]);
    }

    let mut bx = |x: f32, y: f32, w: f32, h: f32, d: f32, m: u32, turn: f32| {
        b.cuboid(Vec3::new(x, y, d / 2.0), Vec3::new(w, h, d), turn, m);
    };
    bx(0.37, 0.01, 0.34, 0.34, 0.05, MAT_BLACK, 0.0);
    for i in 0..10 {
        let t = -0.145 + i as f32 * 0.032;
        for (x, y, w, h) in [
            (0.37 + t, 0.19, 0.014, 0.03),
            (0.37 + t, -0.17, 0.014, 0.03),
            (0.19, 0.01 + t, 0.03, 0.014),
            (0.55, 0.01 + t, 0.03, 0.014),
        ] {
            bx(x, y, w, h, 0.012, MAT_STEEL, 0.0);
        }
    }
    bx(0.04, 0.4, 0.15, 0.17, 0.05, MAT_STEEL, 0.0);
    bx(-0.09, -0.27, 0.13, 0.16, 0.05, MAT_BLACK, 0.2);
    bx(0.16, -0.44, 0.12, 0.09, 0.04, MAT_STEEL, 0.0);
    let small: [[f32; 2]; 22] = [
        [-0.6, 0.24],
        [-0.52, 0.24],
        [-0.6, 0.16],
        [-0.52, 0.16],
        [0.2, 0.42],
        [0.28, 0.42],
        [0.34, 0.5],
        [0.36, 0.3],
        [-0.36, -0.04],
        [-0.28, -0.04],
        [-0.36, -0.14],
        [-0.6, -0.2],
        [0.1, 0.16],
        [-0.12, -0.12],
        [0.36, -0.36],
        [-0.5, -0.5],
        [-0.38, -0.52],
        [0.5, -0.5],
        [0.42, -0.56],
        [0.2, -0.6],
        [-0.02, -0.36],
        [0.62, -0.2],
    ];
    for (i, [x, y]) in small.into_iter().enumerate() {
        let turn = if i % 3 == 0 { FRAC_PI_2 } else { 0.0 };
        bx(x, y, 0.03, 0.036, 0.028, MAT_TAN, turn);
        let (dx, dy) = if turn != 0.0 {
            (0.0, 0.026)
        } else {
            (0.026, 0.0)
        };
        bx(x + dx, y + dy, 0.018, 0.036, 0.03, MAT_STEEL, turn);
        bx(x - dx, y - dy, 0.018, 0.036, 0.03, MAT_STEEL, turn);
    }
    b.torus(Vec3::new(0.0, 0.0, 0.02), 0.066, 0.026, 12, 40, MAT_GOLD);
    for x in [-0.74, 0.74] {
        b.post(x, MAT_POST);
    }
    b.cuboid(
        Vec3::new(0.0, 0.68, 0.015),
        Vec3::new(0.16, 0.09, 0.03),
        0.0,
        MAT_STEEL,
    );
    b.cuboid(
        Vec3::new(0.0, 0.68, 0.025),
        Vec3::new(0.1, 0.07, 0.05),
        0.0,
        MAT_BULB,
    );
    b.mesh
}

#[cfg(test)]
mod tests {
    use super::*;

    fn finite(v: &[Vertex]) -> bool {
        v.iter().all(|v| {
            v.pos
                .iter()
                .chain(&v.nrm)
                .chain(&v.uv)
                .all(|x| x.is_finite())
        })
    }

    #[test]
    fn shell_counts_and_normals() {
        let m = shell();
        assert_eq!(m.vertices.len(), (ROWS + 1) * (COLS + 1));
        assert_eq!(m.indices.len(), ROWS * COLS * 6);
        assert!(finite(&m.vertices));
        assert!(m.indices.iter().all(|i| (*i as usize) < m.vertices.len()));
        for v in &m.vertices {
            let l = Vec3::from(v.nrm).length();
            assert!((l - 1.0).abs() < 1e-3, "{l}");
        }
        assert_eq!(Vec3::from(m.vertices[0].nrm), Vec3::Z);
    }

    #[test]
    fn shell_profile_extents() {
        let m = shell();
        let r = m
            .vertices
            .iter()
            .map(|v| v.pos[0].hypot(v.pos[1]))
            .fold(0.0, f32::max);
        assert!(r > 0.93 && r < 1.05, "{r}");
        let top = m.vertices.iter().map(|v| v.pos[2]).fold(f32::MIN, f32::max);
        assert!((top - 0.235).abs() < 1e-3);
    }

    #[test]
    fn shell_top_normals_face_up() {
        let m = shell();
        let mid = (ROWS / 10) * (COLS + 1) + 7;
        assert!(m.vertices[mid].nrm[2] > 0.9);
    }

    #[test]
    fn pin_is_closed_box() {
        let m = pin();
        assert_eq!(m.vertices.len(), 24);
        assert_eq!(m.indices.len(), 36);
        assert!(finite(&m.vertices));
    }

    #[test]
    fn glass_dome() {
        let m = glass();
        assert_eq!(m.vertices.len(), 25 * 97);
        assert_eq!(m.indices.len(), 96 * 24 * 6);
        assert!(finite(&m.vertices));
    }

    #[test]
    fn parts_are_sound() {
        let m = parts();
        assert!(m.vertices.len() > 1000);
        assert!(m.indices.iter().all(|i| (*i as usize) < m.vertices.len()));
        assert!(
            m.vertices
                .iter()
                .all(|v| v.pos.iter().chain(&v.nrm).all(|x| x.is_finite()) && v.mat <= MAT_BULB)
        );
        assert_eq!(m.indices.len() % 3, 0);
    }

    #[test]
    fn spaced_points_hit_the_ends() {
        let pts: Vec<Vec3> = PROFILE.iter().map(|p| Vec3::from(*p)).collect();
        let s = spaced_points(&pts, ROWS);
        assert_eq!(s.len(), ROWS + 1);
        assert!(s[0].distance(pts[0]) < 1e-4);
        assert!(s[ROWS].distance(pts[18]) < 1e-3);
    }
}
