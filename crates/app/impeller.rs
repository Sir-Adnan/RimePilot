//! Orthographic projection of a swept impeller. Bake once during compilation.
//! The low-frequency, stationary lighting is applied by the Slint housing.
use std::f32::consts::TAU;

const SIDE: usize = 384;
const VANES: f32 = 23.;

// Height across one curved vane in cylindrical coordinates. Leave a narrow
// opening between tips and roll the leading edge down to catch the light.
fn height(r: f32, u: f32) -> f32 {
    let chord = r * TAU / VANES;
    chord * (0.46 * u + 0.19 * (u * TAU * 0.5).sin() - 0.09 * u.powi(18)) + 0.04 * r
}

fn light(x: f32, y: f32) -> f32 {
    let r = x.hypot(y);
    if r > 0.854 {
        return 0.;
    }
    if !(0.21..0.83).contains(&r) {
        return 0.075;
    }
    let pitch = TAU / VANES;
    let u = ((y.atan2(x) - 0.98 * r * r) / pitch).rem_euclid(1.) / 0.91;
    if u > 1. {
        return 0.065;
    }
    // Normal of z(r,theta) in the radial, tangential and axial basis.
    let du = (height(r, u + 0.001) - height(r, u - 0.001)) * 500. / (pitch * 0.91);
    let dr = (height(r + 0.001, u) - height(r - 0.001, u)) * 500. - du * 1.96 * r;
    let normal = (-dr, -du / r, 1.);
    let len = (1. + normal.0 * normal.0 + normal.1 * normal.1).sqrt();
    let diffuse = ((0.28 * normal.0 + 0.6 * normal.1 + 0.75) / len).max(0.);
    let specular = ((-0.25 * normal.0 + 0.25 * normal.1 + 0.935) / len).clamp(0., 1.).powi(24);
    let occlusion = ((r - 0.2) * 5.).clamp(0., 1.) * ((0.86 - r) * 14.).clamp(0., 1.);
    // A rolled lip catches a thin highlight. Attenuate the underside
    // where each vane passes under its neighbour, before supersampling.
    let lip = (1. - ((u - 0.925) * 16.).abs()).max(0.).powi(2);
    let shadow = 1. - 0.44 * (1. - u).powi(5);
    (0.067 + occlusion * shadow * (0.43 * diffuse + 0.43 * specular + 0.12 * u + 0.32 * lip)).min(1.)
}

pub fn bake() -> Vec<u8> {
    let mut out = Vec::with_capacity(SIDE * SIDE * 4);
    for y in 0..SIDE {
        for x in 0..SIDE {
            let at = |i: usize, s: usize| (i as f32 + (s as f32 + 0.5) / 3.) * (2. / SIDE as f32) - 1.;
            let mut l = 0.;
            let mut a = 0.;
            for i in 0..9 {
                let v = light(at(x, i % 3), at(y, i / 3));
                l += v;
                if v > 0. {
                    a += 1.;
                }
            }
            for c in [188., 210., 245.] {
                out.push((c * l / 9.) as u8);
            }
            out.push((255. * a / 9.) as u8);
        }
    }
    out
}
