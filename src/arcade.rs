//! A salt-weathered winter garden. All dimensions are in metres.
use crate::mesh::Mesh;
use glam::{vec3 as v, Vec3};
use std::f32::consts::{PI, TAU};

const IRON: u32 = 0;
const BRASS: u32 = 1;
const STONE: u32 = 2;
const SLATE: u32 = 3;
const LIGHT: u32 = 4;
const COPPER: u32 = 5;
const PATINA: u32 = 6;
const X: Vec3 = Vec3::X;
const Y: Vec3 = Vec3::Y;
const Z: Vec3 = Vec3::Z;

const PIER: f32 = 10.40;
const SPRING: f32 = 7.18;
const PITCH: f32 = 5.;
const BAYS: i32 = 8;

pub fn build(mesh: &mut Mesh) {
    for s in [-1., 1.] {
        for i in 0..=BAYS {
            let z = -30. + i as f32 * PITCH;
            let ruin = if s < 0. { i >= 7 } else { i >= 6 };
            column(mesh, s, z, ruin);
            if i < BAYS {
                let middle = z + 0.5 * PITCH;
                promenade(mesh, s, middle, i);
                arcade(mesh, s, middle, ruin, i);
            }
        }
    }
    for i in 0..4 {
        let z = -30. + PITCH * i as f32;
        vault(mesh, z, i);
    }
}

// Turn a moulding from a list of (height, radius, material of outgoing face).
// The ends seat against the neighbouring parts.
fn turned(m: &mut Mesh, c: Vec3, n: usize, profile: &[(f32, f32, u32)]) {
    let radial = |i: usize| {
        let (sin, cos) = (TAU * (i % n) as f32 / n as f32).sin_cos();
        v(cos, 0., sin)
    };
    for i in 0..n {
        let (u, w) = (radial(i), radial(i + 1));
        for p in profile.windows(2) {
            let (h, r, mat) = p[0];
            let (k, t, _) = p[1];
            let a = c + h * Y;
            let b = c + k * Y;
            m.quad(a + r * u, b + t * u, b + t * w, a + r * w, mat);
        }
    }
}

// Rectangular-section curved bar. Each station is a pair of edge positions.
// Sweep as a continuous web so joints do not produce internal caps or cracks.
fn web(m: &mut Mesh, count: i32, d: Vec3, mat: u32, section: impl Fn(f32) -> (Vec3, Vec3)) {
    let (mut a, mut b) = section(0.);
    m.quad(a - d, a + d, b + d, b - d, mat);
    for i in 1..=count {
        let (p, q) = section(i as f32 / count as f32);
        m.quad(a - d, b - d, q - d, p - d, mat);
        m.quad(a + d, p + d, q + d, b + d, mat);
        m.quad(a - d, p - d, p + d, a + d, mat);
        m.quad(b - d, b + d, q + d, q - d, mat);
        (a, b) = (p, q);
    }
    m.quad(a - d, b - d, b + d, a + d, mat);
}

fn lantern(m: &mut Mesh, c: Vec3, scale: f32) {
    let p = |h: f32| c + Y * h * scale;
    let r = scale;
    // Milk glass, flared brass foot and a vented copper rain cap.
    let profile = [
        (-0.69, 0.02, BRASS),
        (-0.49, 0.10, COPPER),
        (-0.46, 0.19, BRASS),
        (-0.40, 0.19, IRON),
        (-0.32, 0.12, LIGHT),
        (-0.25, 0.21, LIGHT),
        (0.16, 0.27, LIGHT),
        (0.24, 0.23, BRASS),
        (0.24, 0.34, BRASS),
        (0.29, 0.34, PATINA),
        (0.43, 0.15, COPPER),
        (0.53, 0.10, BRASS),
        (0.55, 0.13, BRASS),
        (0.58, 0.13, IRON),
        (0.64, 0.02, IRON),
    ];
    turned(m, c, 12, &profile.map(|(h, t, mat)| (h * r, t * r, mat)));
    m.ball(p(-0.66), 0.065 * r, 8, BRASS);
    for i in 0..6 {
        let (sin, cos) = (i as f32 * TAU / 6.).sin_cos();
        let d = v(cos, 0., sin) * r;
        m.beam(p(-0.44) + d * 0.17, p(0.26) + d * 0.30, 0.019 * r, 5, IRON);
    }
}

fn column(m: &mut Mesh, s: f32, z: f32, ruin: bool) {
    let c = v(s * PIER, 0., z);
    let inside = -s * X;
    let p = |h: f32| c + h * Y;
    for (h, w, t, mat) in [
        (1.02, 1.10, 0.22, STONE),
        (1.16, 0.99, 0.08, SLATE),
        (1.48, 0.86, 0.57, STONE),
        (1.78, 0.95, 0.08, STONE),
        (1.86, 1.01, 0.09, SLATE),
        (1.94, 0.94, 0.09, STONE),
    ] {
        m.block(p(h), v(w, t, w), mat);
    }
    turned(
        m,
        c,
        16,
        &[
            (1.98, 0.44, IRON),
            (2.06, 0.44, BRASS),
            (2.10, 0.39, IRON),
            (2.16, 0.37, PATINA),
            (2.22, 0.32, PATINA),
            (2.27, 0.32, BRASS),
            (2.32, 0.34, IRON),
            (2.35, 0.30, IRON),
        ],
    );
    // Tapered, deeply fluted shafts. Alternating facets are the edges of
    // hollow channels cast into the column, not separate intersecting tubes.
    let flute = |i: i32| {
        let (sin, cos) = (TAU * (i % 36) as f32 / 36.).sin_cos();
        let r = if i % 3 == 0 { 0.251 } else { 0.308 };
        v(cos * r, 0., sin * r)
    };
    for i in 0..36 {
        let (a, b) = (flute(i), flute(i + 1));
        m.quad(
            p(2.33) + a,
            p(6.37) + a * 0.82,
            p(6.37) + b * 0.82,
            p(2.33) + b,
            IRON,
        );
    }
    turned(
        m,
        c,
        16,
        &[
            (6.34, 0.28, BRASS),
            (6.41, 0.29, IRON),
            (6.49, 0.27, PATINA),
            (6.58, 0.32, PATINA),
            (6.87, 0.43, IRON),
            (6.93, 0.46, BRASS),
            (6.98, 0.46, IRON),
        ],
    );
    for i in 0..12 {
        let (sin, cos) = (i as f32 * TAU / 12.).sin_cos();
        let d = v(cos, 0., sin);
        let w = v(-sin, 0., cos) * 0.075;
        let a = p(6.50) + d * 0.29;
        let b = p(6.94) + d * 0.47;
        let k = p(6.82) + d * 0.49;
        m.tri(a, k - w, b, BRASS);
        m.tri(a, b, k + w, BRASS);
        m.tri(a, k + w, k - w, PATINA);
        m.tri(b, k - w, k + w, BRASS);
    }
    m.block(p(7.015), v(0.99, 0.10, 0.99), IRON);
    m.block(p(7.103), v(1.11, 0.09, 1.11), BRASS);
    m.block(p(7.164), v(1.03, 0.069, 1.03), IRON);

    // Cantilevered lantern and knee brace on the water side.
    if !ruin || s * z < 0. {
        for h in [3.69, 4.66] {
            m.beam(p(h - 0.065), p(h + 0.065), 0.325, 12, BRASS);
        }
        let a = p(4.66) + inside * 1.24;
        m.beam(p(4.66), a, 0.063, 6, IRON);
        m.beam(p(3.69) + inside * 0.24, a - inside * 0.24, 0.045, 6, IRON);
        m.ball(a, 0.093, 8, BRASS);
        let lamp = a - inside * 0.1;
        m.beam(lamp, lamp - Y * 0.28, 0.029, 6, BRASS);
        lantern(m, lamp - Y * 0.70, 0.75);
    }
    if !ruin {
        // A second, lighter post carries the weather canopy above the walk.
        let q = |h: f32| v(s * 13.45, h, z);
        m.block(q(1.41), v(0.56, 1., 0.56), STONE);
        m.beam(q(1.9), q(7.75), 0.138, 10, PATINA);
        for h in [1.96, 7.42, 7.65] {
            m.beam(q(h - 0.06), q(h + 0.06), 0.205, 10, BRASS);
        }
        m.beam(q(6.46), p(9.39), 0.063, 6, IRON);
        m.beam(q(7.67), p(9.09), 0.105, 6, IRON);
        m.beam(p(7.38), q(7.67), 0.069, 6, IRON);
    }
}

fn rail(m: &mut Mesh, x: f32, z: f32, width: f32, divisions: usize) {
    let point = |u: f32, y: f32| v(x, y, z + width * (u - 0.5));
    for (h, r, mat) in [
        (1.16, 0.037, IRON),
        (1.81, 0.036, IRON),
        (1.95, 0.053, BRASS),
    ] {
        m.beam(point(0., h), point(1., h), r, 6, mat);
    }
    for j in 0..=divisions {
        let u = j as f32 / divisions as f32;
        let newel = j == 0 || j == divisions;
        let r = if newel { 0.070 } else { 0.031 };
        m.beam(point(u, 0.90), point(u, 1.98), r, 6, IRON);
        if newel {
            m.ball(point(u, 2.05), 0.093, 7, BRASS);
        }
        if j != divisions {
            let mid = u + 0.5 / divisions as f32;
            for d in [-1., 1.] {
                let tip = point(mid + 0.5 * d / divisions as f32, 1.49);
                for h in [1.16, 1.81] {
                    m.beam(point(mid, h), tip, 0.020, 4, PATINA);
                }
            }
        }
    }
}

fn promenade(m: &mut Mesh, s: f32, z: f32, i: i32) {
    m.block(v(s * 11.75, -0.60, z), v(4.30, 2.8, PITCH - 0.008), SLATE);
    // Lay each tread in individual ashlar lengths with staggered joints.
    for j in 0..5 {
        let x = s * (8.16 + 0.32 * j as f32);
        let h = -0.03 + j as f32 * 0.19;
        let n = 3 + j % 2;
        let len = PITCH / n as f32;
        for k in 0..n {
            let t = z - 0.5 * PITCH + len * (k as f32 + 0.5);
            let weather = (i * 17 + j * 7 + k * 5 + if s > 0. { 3 } else { 0 }) % 29;
            let top = if weather == 0 { h - 0.13 } else { h };
            // 318 mm masonry width in world units.
            m.block(
                v(x, (top - 0.63) * 0.5, t),
                v(318.0 / 1000.0, top + 0.63, len - 0.018),
                STONE,
            );
            if weather > 1 {
                m.block(
                    v(x - s * 0.162, top - 0.033, t),
                    v(0.036, 0.062, len - 0.021),
                    STONE,
                );
            }
        }
    }
    for j in 0..4 {
        let t = z + (j as f32 - 1.5) * 1.25;
        for (x, w, mat) in [
            (9.895, 0.58, STONE),
            (10.27, 0.15, COPPER),
            (11.71, 2.70, STONE),
            (13.15, 0.15, COPPER),
            (13.565, 0.65, STONE),
        ] {
            m.block(v(s * x, 0.851, t), v(w, 0.138, 1.236), mat);
        }
    }
    rail(m, 13.51 * s, z, 4.51, 7);
    if i % 3 != 2 {
        for d in [-1., 1.] {
            rail(m, 9.76 * s, z + d * 1.78, 1.33, 2);
        }
    }
}

fn arcade(m: &mut Mesh, s: f32, z: f32, ruin: bool, i: i32) {
    let c = v(s * PIER, SPRING, z);
    let radial = |u: f32| {
        let (sin, cos) = (PI * u).sin_cos();
        v(0., sin, -cos)
    };
    // Two cast segments per arch. The sea has taken part of the final bays.
    for d in [-1., 1.] {
        let extent = if !ruin {
            0.5
        } else if d * s < 0. {
            0.24
        } else {
            0.13
        };
        let arc = |u: f32| radial(0.5 + d * (0.5 - u * extent));
        let count = (extent * 32.) as i32;
        for (r, w, depth, mat) in [
            (2.13, 0.23, 0.15, IRON),
            (2.08, 0.067, 0.21, PATINA),
            (2.33, 0.06, 0.185, BRASS),
            (2.47, 0.09, 0.14, PATINA),
        ] {
            web(m, count, X * depth, mat, |u| {
                (c + r * arc(u), c + (r + w) * arc(u))
            });
        }
        for k in 0..count {
            let n = arc((k as f32 + 0.5) / count as f32);
            m.beam(c + n * 2.35, c + n * 2.49, 0.036, 5, IRON);
            m.ball(c + n * 2.23 - s * X * 0.146, 0.047, 6, BRASS);
        }
        if !ruin {
            let wheel = c + d * 1.80 * Z + Y * 2.08;
            web(m, 20, X * 0.074, BRASS, |u| {
                let n = radial(u * 2.);
                (wheel + n * 0.43, wheel + n * 0.49)
            });
            for k in 0..8 {
                let n = radial(k as f32 * 0.25);
                m.beam(wheel, wheel + n * 0.46, 0.037, 4, IRON);
            }
            m.beam(wheel - X * 0.13, wheel + X * 0.13, 0.12, 8, PATINA);
            let post = c + d * 2.40 * Z;
            m.beam(post, post + Y * 2.71, 0.11, 6, IRON);
            m.beam(post + Y * 1.12, wheel, 0.065, 5, IRON);
            m.beam(wheel, c + d * Z * 0.84 + Y * 2.65, 0.063, 5, PATINA);
        }
    }
    if ruin {
        return;
    }
    for (h, w, t, mat) in [
        (2.57, 0.44, 0.16, IRON),
        (2.69, 0.50, 0.10, BRASS),
        (2.90, 0.39, 0.33, PATINA),
        (3.08, 0.54, 0.091, COPPER),
        (3.18, 0.64, 0.137, PATINA),
    ] {
        m.block(c + Y * h, v(w, t, PITCH - 0.006), mat);
    }
    for k in 0..13 {
        let dz = (k as f32 - 6.) * PITCH / 13.;
        m.block(c + Y * 2.94 + Z * dz, v(0.49, 0.242, 0.19), IRON);
    }
    // Lean-to in alternating oxidised standing-seam copper. Some panels are missing.
    let a = c + Y * 1.98;
    let b = c + s * X * 3.33 + Y * 0.47;
    m.beam(b - 2.5 * Z, b + 2.5 * Z, 0.115, 8, PATINA);
    for k in 0..8 {
        let t = (k as f32 - 4.) * 0.625;
        let u = Z * t;
        m.beam(a + u, b + u, 0.041, 5, IRON);
        if i < 4 || (i * 3 + k) % 5 > 1 {
            let w = Z * 0.625;
            let mat = if (k + 2 * i) % 7 == 0 { COPPER } else { PATINA };
            m.quad(a + u, a + u + w, b + u + w, b + u, mat);
        }
    }
}

fn vault(m: &mut Mesh, z: f32, i: i32) {
    let point = |u: f32, r: f32| {
        let (sin, cos) = (u * PI).sin_cos();
        v(-(PIER + r) * cos, SPRING + (7.38 + r) * sin, z)
    };
    // Built-up I sections carry the open central truss. The smaller lower
    // chord doubles as a raceway for the pendant lighting.
    for (r, w, depth, mat) in [
        (-0.30, 0.075, 0.25, PATINA),
        (-0.24, 0.24, 0.095, IRON),
        (-0.01, 0.068, 0.19, BRASS),
        (0.73, 0.074, 0.20, IRON),
        (0.79, 0.16, 0.105, PATINA),
        (0.93, 0.09, 0.21, COPPER),
    ] {
        web(m, 48, Z * depth, mat, |u| (point(u, r), point(u, r + w)));
    }
    for j in 0..48 {
        let u = j as f32 / 48.;
        let end = (j + 1) as f32 / 48.;
        let a = point(u, 0.04);
        let b = point(end, 0.04);
        let k = point((u + end) * 0.5, 0.76);
        m.beam(a, k, 0.050, 5, IRON);
        m.beam(b, k, 0.050, 5, IRON);
        if j % 3 == 0 {
            m.beam(a, point(u, 0.78), 0.071, 5, PATINA);
        }
        if i < 3 && j % 2 == 0 {
            let q = point(u, 1.03);
            if i == 2 && matches!(j, 10 | 12 | 18 | 26 | 38) {
                continue;
            }
            let r = if j % 6 == 0 { 0.093 } else { 0.042 };
            m.beam(q, q + Z * PITCH, r, 6, IRON);
            if j % 6 == 0 {
                let next = point(u + 0.125, 1.03);
                m.beam(q, next + Z * PITCH, 0.030, 5, COPPER);
                m.beam(next, q + Z * PITCH, 0.030, 5, COPPER);
            }
        }
    }
    for u in [0.29, 0.71] {
        let top = point(u, -0.27);
        let lamp = top - 4.11 * Y;
        m.beam(top, lamp + Y * 0.65, 0.031, 6, IRON);
        m.ball(top - Y * 0.17, 0.148, 10, BRASS);
        lantern(m, lamp, 1.12);
    }
}
