use glam::{vec3, Vec3};

#[derive(Clone, Copy)]
pub struct Camera {
    pub eye: Vec3,
    pub forward: Vec3,
    pub right: Vec3,
    pub tan: f32,
    pub shot: u32,
}

pub fn at(t: f32) -> Camera {
    // Each shot has its own dolly, eye line, vertical field of view and roll.
    let shot = ((t / 8.) as u32).min(6);
    let u = ((t - shot as f32 * 8.) / 8.).clamp(0., 1.);
    let s = u * u * (3. - 2. * u);
    let q = u * 0.74 + s * 0.26;
    let (eye, target, deg, roll) = match shot {
        0 => (
            vec3(-3.45 + 3.23 * q, 9.6 - 7.55 * q, -35. + 14. * q),
            vec3(0., 4.3 + 2.0 * q, 3.),
            57. - 13. * q,
            0.039 - 0.039 * s,
        ),
        1 => (
            vec3(6.9 - 1.5 * q, 0.46 + 0.46 * q, -19. + 12. * q),
            vec3(2.7 - 2.9 * q, 2.15 + 2.25 * q, 2.8),
            48. + 4. * q,
            -0.025 + 0.03 * s,
        ),
        2 => (
            vec3(-7.6 + 1.9 * q, 4.3 + 6.7 * q, -4.1 - 1.2 * q),
            vec3(-3.45 + 2.2 * q, 7.55 + 1.35 * q, 3.),
            50. - 5. * q,
            0.09 - 0.12 * s,
        ),
        3 => (
            vec3(5.75 - 5.75 * s, 10.5 - 2.5 * s, -8.4 - 5.9 * q),
            vec3(0., 8., 3.),
            43. + 10. * s,
            -0.11 + 0.11 * s,
        ),
        4 => (
            vec3(-0.1 * q, 8. - 4.3 * s, -13.8 - 5.1 * q),
            vec3(0., 8. - 1.4 * q, 3.),
            52. - 5. * q,
            0.,
        ),
        5 => {
            let a = -0.98 + 1.48 * q;
            (
                vec3(10.5 * a.sin(), 12.5 + 6.4 * q, 3. - 10.5 * a.cos()),
                vec3(0., 6.3 - 1.5 * q, 3.),
                64. + 4. * q,
                0.045 * s - 0.02,
            )
        }
        _ => (
            vec3(1.1 - 1.1 * s, 1.8 + 5.6 * q, -16.5 - 32.5 * q),
            vec3(0., 6.4 + 0.65 * q, 3.),
            47. + 6. * s,
            0.,
        ),
    };
    let forward = (target - eye).normalize();
    let x = Vec3::Y.cross(forward).normalize();
    let right = x * roll.cos() + forward.cross(x) * roll.sin();
    Camera {
        eye,
        forward,
        right,
        tan: (deg * std::f32::consts::PI / 360.).tan(),
        shot,
    }
}
fn radical(mut i: u32, base: u32) -> f32 {
    let mut f = 1.;
    let mut v = 0.;
    while i != 0 {
        f /= base as f32;
        v += f * (i % base) as f32;
        i /= base;
    }
    v - 0.5
}
pub fn constants(w: u32, h: u32, t: f32, prev: Option<f32>, frame: u32) -> [f32; 32] {
    let c = at(t);
    let p = at(prev.unwrap_or(t));
    let reset = prev.is_none() || c.shot != p.shot || (t - prev.unwrap_or(t)).abs() > 0.14;
    let j = frame % 16 + 1;
    let mut data = [0.; 32];
    for (i, a) in [
        [w as f32, h as f32, t, frame as f32],
        c.eye.extend(c.tan).to_array(),
        c.forward.extend(radical(j, 2)).to_array(),
        c.right.extend(radical(j, 3)).to_array(),
        p.eye.extend(p.tan).to_array(),
        p.forward.extend(if reset { 1. } else { 0. }).to_array(),
        p.right.extend(c.shot as f32).to_array(),
        [0.; 4],
    ]
    .iter()
    .enumerate()
    {
        data[i * 4..i * 4 + 4].copy_from_slice(a)
    }
    data
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn camera_is_finite_and_resets_at_cuts() {
        for i in 0u32..(56 * 60) {
            let t = i as f32 / 60.;
            let c = at(t);
            assert!(c.eye.is_finite() && c.right.is_normalized() && c.forward.is_normalized());
            assert!(c.right.dot(c.forward).abs() < 0.0001);
            let data = constants(1920, 1080, t, i.checked_sub(1).map(|v| v as f32 / 60.), i);
            assert_eq!(data[23] != 0., i % 480 == 0);
        }
    }
}
