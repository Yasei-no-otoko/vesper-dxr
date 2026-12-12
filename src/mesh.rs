//! Indexed by DXR PrimitiveIndex. Each face carries a normal and a material ID.
use glam::{vec3, Quat, Vec3};
use std::f32::consts::{PI, TAU};

#[derive(Default)]
pub struct Mesh {
    pub vertices: Vec<[f32; 3]>,
    pub surfaces: Vec<[f32; 4]>,
}
impl Mesh {
    pub fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3, mat: u32) {
        let n = (b - a).cross(c - a).normalize_or_zero();
        if n == Vec3::ZERO {
            return;
        }
        self.vertices
            .extend([a.to_array(), b.to_array(), c.to_array()]);
        self.surfaces.push([n.x, n.y, n.z, mat as f32]);
    }
    pub fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, mat: u32) {
        self.tri(a, b, c, mat);
        self.tri(c, d, a, mat)
    }
    pub fn block(&mut self, c: Vec3, size: Vec3, mat: u32) {
        let axes = [
            Vec3::X * size.x * 0.5,
            Vec3::Y * size.y * 0.5,
            Vec3::Z * size.z * 0.5,
        ];
        for i in 0..3 {
            let (u, v) = (axes[(i + 1) % 3], axes[(i + 2) % 3]);
            for sign in [-1., 1.] {
                let p = c + axes[i] * sign;
                self.quad(p - u - v, p + u - v, p + u + v, p - u + v, mat)
            }
        }
    }
    pub fn beam(&mut self, a: Vec3, b: Vec3, r: f32, sides: usize, mat: u32) {
        let Some(axis) = (b - a).try_normalize() else {
            return;
        };
        let (u, v) = axis.any_orthonormal_pair();
        let at = |i: usize| {
            let (s, c) = (TAU * i as f32 / sides as f32).sin_cos();
            (u * c + v * s) * r
        };
        for i in 0..sides {
            let (x, y) = (at(i), at(i + 1));
            self.quad(a + x, b + x, b + y, a + y, mat);
            self.tri(a, a + x, a + y, mat);
            self.tri(b, b + x, b + y, mat);
        }
    }
    pub fn ball(&mut self, p: Vec3, r: f32, sides: usize, mat: u32) {
        let n = sides.max(4);
        let at = |i: usize, j: usize| {
            let (s, c) = (TAU * i as f32 / n as f32).sin_cos();
            let (y, w) = (PI * (j as f32 / (n / 2) as f32 - 0.5)).sin_cos();
            p + r * vec3(s * w, y, c * w)
        };
        for j in 0..n / 2 {
            for i in 0..n {
                self.quad(at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1), mat)
            }
        }
    }
}
const EYE: Vec3 = vec3(0., 8., 3.);
fn orrery(m: &mut Mesh) {
    // Concentric turned mouldings and the engraved chapter ring.
    let dial = |a: f32, r: f32, z: f32| EYE + vec3(a.sin() * r, a.cos() * r, z);
    for (rad, depth, thickness, mat) in [
        (7.34, 0., 0.32, 0),
        (7.55, -0.20, 0.095, 1),
        (7.15, -0.24, 0.10, 1),
        (7.01, -0.08, 0.055, 5),
        (6.38, 0., 0.13, 1),
        (6.22, -0.06, 0.047, 1),
        (6.05, 0.11, 0.027, 4),
        (7.65, 0.09, 0.037, 1),
        (6.63, 0.11, 0.04, 5),
        (6.79, 0.11, 0.04, 5),
    ] {
        let pt = |i: usize, j: usize| {
            let (s, c) = (TAU * j as f32 / 10.).sin_cos();
            dial(
                TAU * i as f32 / 288.,
                rad + c * thickness,
                depth + thickness * s,
            )
        };
        for i in 0..288 {
            for j in 0..10 {
                m.quad(pt(i, j), pt(i + 1, j), pt(i + 1, j + 1), pt(i, j + 1), mat)
            }
        }
    }
    for i in 0..360 {
        let a = i as f32 * TAU / 360.;
        let major = i % 15 == 0;
        let middle = i % 5 == 0;
        let start = if major {
            6.14
        } else if middle {
            6.49
        } else {
            6.86
        };
        m.beam(
            dial(a, start, -0.16),
            dial(a, 7.27, -0.16),
            if major {
                0.065
            } else if middle {
                0.033
            } else {
                0.013
            },
            6,
            1,
        );
        if major {
            m.ball(dial(a, 7.34, -0.31), 0.125, 10, 1);
            m.ball(dial(a, 6.36, -0.21), 0.085, 8, 4);
            for side in [-1., 1.] {
                let mid = dial(a + side * PI / 24., 6.72, 0.);
                m.beam(dial(a, 7.13, 0.), mid, 0.035, 6, 1);
                m.beam(mid, dial(a, 6.39, 0.), 0.035, 6, 1);
            }
        }
    }
    // Great circles of a fixed celestial armillary.
    for tilt in [-0.86, 0.91] {
        let q = Quat::from_rotation_z(tilt) * Quat::from_rotation_y(0.77);
        for j in 0..192 {
            let at = |i: i32, r: f32| EYE + q * (dial(i as f32 * TAU / 192., r, 0.) - EYE);
            m.beam(at(j, 5.9), at(j + 1, 5.9), 0.065, 8, 1);
            m.beam(at(j, 5.68), at(j + 1, 5.68), 0.026, 6, 1);
            if j % 4 == 0 {
                m.beam(at(j, 5.65), at(j, 5.95), 0.028, 6, 5)
            }
            if j % 24 == 0 {
                m.ball(at(j, 5.9), 0.155, 12, 1)
            }
        }
    }
    for side in [-1., 1.] {
        let x = side * 8.32;
        let p = vec3(x, 0., 3.);
        for (h, r, w, mat) in [
            (0., 1.08, 2.8, 2),
            (1.5, 0.9, 0.41, 1),
            (4.8, 0.56, 6.25, 6),
            (8., 0.9, 0.45, 1),
            (8.5, 0.72, 0.5, 2),
            (9., 0.48, 0.7, 0),
            (9.42, 0.49, 0.13, 1),
        ] {
            m.beam(
                p + Vec3::Y * (h - w * 0.5),
                p + Vec3::Y * (h + w * 0.5),
                r,
                16,
                mat,
            );
        }
        m.ball(p + 9.9 * Vec3::Y, 0.35, 20, 4);
        m.beam(p + 8. * Vec3::Y, dial(side * PI / 2., 7.4, 0.), 0.27, 12, 1);
        for i in 0..12 {
            let a = i as f32 * TAU / 12.;
            let stem = p + 0.54 * vec3(a.sin(), 0., a.cos());
            m.beam(stem + Vec3::Y * 1.6, stem + Vec3::Y * 7.8, 0.048, 6, 1)
        }
    }
    // Dais beneath the suspended sphere, with concentric steps.
    for i in 0..6 {
        let i = i as f32;
        let p = vec3(0., i * 0.20, 3.);
        m.beam(
            p - 0.35 * Vec3::Y,
            p,
            4.05 - i * 0.34,
            96,
            if i == 5.0 { 1 } else { 2 },
        );
        m.beam(
            p,
            p + Vec3::Y * 0.029,
            4.07 - i * 0.34,
            96,
            if i == 5.0 { 7 } else { 5 },
        );
    }
}

fn coast(m: &mut Mesh) {
    let mut state = 3151164u32;
    let mut rand = || {
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        (state >> 8) as f32 / 16777216.
    };
    // Broken basalt stacks and receding headlands. Keep the solar corridor clear.
    for side in [-1., 1.] {
        for k in 0..24 {
            let center = vec3(side * (26. + rand() * 84.), 0., rand() * 162. - 51.);
            let height = if k < 8 {
                3. + rand() * 7.
            } else {
                5. + rand() * 20.
            };
            let radius = 5. + rand() * 9.;
            for _ in 0..32 {
                let a = rand() * TAU;
                let t = rand().sqrt();
                let base = center + t * radius * vec3(a.sin(), 0., a.cos()) - 4. * Vec3::Y;
                let top = base
                    + vec3(
                        rand() * 1.4,
                        height * (1.12 - t * t) * (0.55 + 0.55 * rand()) + 4.,
                        rand(),
                    );
                let r = 0.6 + rand() * 2.6;
                let mut foot = [Vec3::ZERO; 7];
                let mut crown = foot;
                for i in 0..7 {
                    let a = i as f32 * TAU / 7. + rand() * 0.28;
                    let v = vec3(a.sin(), 0., a.cos()) * r;
                    foot[i] = base + v * 1.22;
                    crown[i] = top + v * (0.5 + rand() * 0.46) - Vec3::Y * rand() * 1.45;
                }
                for i in 0..7 {
                    let j = (i + 1) % 7;
                    m.quad(foot[i], foot[j], crown[j], crown[i], 3);
                    m.tri(crown[i], crown[j], top, 3);
                }
            }
        }
    }
}

pub fn generate() -> Mesh {
    let mut m = Mesh::default();
    orrery(&mut m);
    coast(&mut m);
    crate::arcade::build(&mut m);
    m
}
