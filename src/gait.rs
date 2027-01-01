// Distances in desktop points at 1x. The contact phase is driven by actual
// travel, including acceleration and braking. Right-handed bind space: +Z nose.
use super::{mat, put, smooth, Accent, Mat4, Vec3};
use std::f32::consts::{PI, TAU};

pub fn stride(distance: f32, clip: &str) -> (f32, f32) {
    let (wanted, longest) = match clip {
        "stalk" => (45., 51.),
        "walk" => (58., 64.),
        "sprint" => (143., 158.),
        _ => (133., 149.),
    };
    let cycles = (distance / wanted)
        .round()
        .max((distance / longest).ceil())
        .max(1.);
    (cycles, distance / cycles)
}

pub fn pads(short: bool) -> [(usize, Vec3); 4] {
    if short {
        [
            (5, Vec3::new(0.081, 0.004, -0.072)),
            (10, Vec3::new(-0.077, 0.009, -0.024)),
            (20, Vec3::new(0.064, 0.007, 0.385)),
            (26, Vec3::new(-0.059, 0.009, 0.394)),
        ]
    } else {
        [
            (6, Vec3::new(0.078, 0.005, -0.094)),
            (11, Vec3::new(-0.096, 0.008, -0.023)),
            (21, Vec3::new(0.059, 0.007, 0.348)),
            (27, Vec3::new(-0.065, 0.009, 0.366)),
        ]
    }
}

fn shift(m: &mut [f32], j: usize, d: Vec3) {
    put(m, j, Mat4::from_translation(d) * mat(m, j))
}

// Lengthen the loin where it meets the pelvis. Carry the entire hind limb
// and tail with it. Leave curled poses, the bowl and airborne grips alone.
pub fn posture(m: &mut [f32], clip: &str, t: f32) {
    let walking = matches!(clip, "walk" | "stalk");
    let running = matches!(clip, "run" | "sprint");
    let stride = walking || running;
    let amount = match clip {
        "idle" | "turn" | "look" | "sniff" | "arch" | "nuzzle" | "focus" | "eager" | "rub"
        | "flick" | "recoil" | "walk" | "stalk" => 1.,
        "swat" | "catch" | "run" | "sprint" => 0.65,
        "launch" | "stretch" | "settle" | "lift" | "reach" => smooth(1. - t / 0.48),
        "land" => smooth((t - 0.58) / 0.42),
        "groom" => 0.77 + 0.23 * smooth(1. - t.min(1. - t) / 0.19),
        _ => return,
    };
    let step = TAU * t;
    let rolling = if walking { 1. } else { 0. };
    let sway = rolling * step.sin();
    let bob = rolling * (2. * step + 0.45).cos();
    let hip = Vec3::new(-0.009 * sway, -0.012 + 0.005 * bob, -0.062) * amount;
    for j in (1..=11).chain(50..=54) {
        let w = if (2..=11).contains(&j) { 0. } else { 1. };
        shift(m, j, hip * Vec3::new(w, w, 1.));
    }
    for (j, w) in [
        (12, 0.66),
        (13, 0.3),
        (14, 0.14),
        (15, 0.),
        (16, 0.),
        (22, 0.),
        (48, 0.45),
        (49, 0.45),
    ] {
        let d = Vec3::new(0.009 * sway, -0.018 - 0.005 * bob, -0.005);
        shift(m, j, (d * amount).lerp(hip, w));
    }
    // Place the poll above and ahead of the withers. The head floats a
    // little against the shoulder roll, while the base of the neck follows.
    let drop = if walking {
        0.087
    } else if running {
        0.048
    } else {
        0.076
    };
    let extend = if stride { 0.022 } else { 0.044 };
    let neck = mat(m, 56).transform_point3(Vec3::new(0., 0.43, 0.35));
    for (j, w) in [(55, 1.), (56, 0.67)] {
        let d = Vec3::new(
            0.004 * sway,
            -drop + 0.006 * bob,
            extend + 0.007 * rolling * (2. * step).sin(),
        );
        let lead = if clip == "turn" {
            -0.42 * (PI * t).sin().powi(2)
        } else {
            0.
        };
        let delta = Mat4::from_translation(neck + d * w * amount)
            * Mat4::from_rotation_y(lead * w)
            * Mat4::from_rotation_x(if stride {
                0.053 * w * amount
            } else {
                0.023 * w * amount
            })
            * Mat4::from_translation(-neck);
        put(m, j, delta * mat(m, j));
    }
}

// A gallop has two staggered front and rear contacts separated by
// suspension. Keep the captured folding of the spine between supports.
pub fn gallop(m: &mut [f32], short: bool, t: f32, distance: f32) {
    let (sn, cs) = m[912].sin_cos();
    let (st, ct) = m[913].sin_cos();
    let right = Vec3::new(sn, 0., cs);
    let up = Vec3::new(cs * st, ct, -sn * st);
    // The exported gallop has a free floor (-0.5). Bring the coat
    // compression plane up to the track, keeping flight frames clear.
    m[920] = 0.;
    let distance = if distance > 0. { distance } else { 133. };
    for (i, (digit, pad)) in pads(short).into_iter().enumerate() {
        let half = if i < 2 { 0.1245 } else { 0.118 };
        let u = (t - [0.42, 0.566, 0.056, 0.87][i] - half + 0.5).rem_euclid(1.) - 0.5;
        let off = (u.abs() - half).max(0.);
        let planted = smooth(1. - off / 0.119);
        let point = mat(m, digit).transform_point3(pad);
        let x = [-12., -14., 29., 21.][i] + 12. + 0.5 * m[921] - distance * u;
        let target = if i % 2 == 0 { 1.94 } else { 1.18 };
        let projected = 112. * up.dot(point);
        let clearance = target + smooth(off / 0.128) * 5.5;
        let height = target * planted + projected.max(clearance) * (1. - planted);
        let delta =
            (right * ((x - 112. * right.dot(point)) * planted) + up * (height - projected)) / 112.;
        for (k, w) in [0.04, 0.33, 0.79, 1., 1.].into_iter().enumerate() {
            shift(m, [2, 7, 17, 23][i] + k, delta * w);
        }
    }
}

fn foot(t: f32, i: usize, low: bool) -> (f32, f32, f32) {
    let u = (t - [0.520, 0.020, 0.715, 0.215][i]).rem_euclid(1.);
    let duty = if low {
        0.695
    } else if i >= 2 {
        0.635
    } else {
        0.61
    };
    let swing = ((u - duty) / (1. - duty)).max(0.);
    let lift = (PI * swing).sin().powi(2);
    let transfer = swing * swing * swing * (10. + swing * (6. * swing - 15.));
    (
        duty / 2. - u + transfer,
        lift * (1. + 0.26 * (PI * swing).cos()),
        swing,
    )
}

pub fn place(m: &mut [f32], short: bool, clip: &str, t: f32, distance: f32, accent: Accent) {
    let moving = matches!(clip, "walk" | "stalk");
    let low = clip == "stalk";
    let turning = clip == "turn";
    let (sn, cs) = m[912].sin_cos();
    let (st, ct) = m[913].sin_cos();
    let right = Vec3::new(sn, 0., cs);
    let up = Vec3::new(cs * st, ct, -sn * st);
    let floor = m[920];
    let span = if moving && distance > 0. {
        distance
    } else if low {
        45.
    } else {
        58.
    };
    for (i, (digit, pad)) in pads(short).into_iter().enumerate() {
        let near = i % 2 == 1;
        let sign = if near { -1. } else { 1. };
        let (step, lift, swing) = if moving {
            foot(t, i, low)
        } else {
            (0., 0., 0.)
        };
        let rise = if low {
            4.7
        } else if i < 2 {
            6.1
        } else {
            8.4
        };
        let x = step * span;
        let h = rise * lift * (span / 42.).clamp(0.43, 1.);
        if i < 2 {
            if moving {
                let p = mat(m, digit).transform_point3(pad);
                let target = if near { -5.6 } else { -1.6 };
                let d = right * ((target + x) / 112. - right.dot(p))
                    + up * (floor + (h + if near { 0.95 } else { 1.72 }) / 112. - up.dot(p));
                for (j, w) in [0.04, 0.32, 0.73, 1., 1.].into_iter().enumerate() {
                    shift(m, 2 + i * 5 + j, d * w)
                }
            }
            continue;
        }
        let j = if near { 23 } else { 17 };
        let pet = if matches!(clip, "arch" | "nuzzle") {
            accent.weight(t)
        } else {
            0.
        };
        let pivot = if turning {
            smooth(1. - (t - if near { 0.3 } else { 0.71 }).abs() / 0.249)
        } else {
            0.
        };
        let light = (-sign * pet).max(0.);
        let y = h + 4.4 * pivot + light * light * 3.1;
        let mut paw = Vec3::new(sign * (0.065 + 0.016 * pivot), 0., 0.328 + 0.021 * pivot);
        if !turning && cs > 0.4 {
            let at = if near { 20.8 } else { 27.2 };
            let dx = 12. + m[921] * 0.5;
            paw.z = ((at + dx + x + 1.4 * light) / 112. - sn * paw.x) / cs;
        }
        paw.y = (floor + (y + if near { 0.99 } else { 1.77 }) / 112. - up.dot(paw)) / ct;
        // A compliant wrist folds just after lift, opens before touchdown.
        // Lock the sole through stance, even when the shoulder overtakes it.
        let curl = lift * (0.85 + 0.52 * (PI * swing).cos());
        let rot = Mat4::from_rotation_x(curl);
        let wrist = Vec3::new(
            pad.x,
            if short { 0.057 } else { 0.045 },
            if short { 0.364 } else { 0.319 },
        );
        let elbow = Vec3::new(
            sign * 0.066,
            if short { 0.208 } else { 0.184 },
            if short { 0.346 } else { 0.305 },
        );
        let root = Vec3::new(sign * 0.068, 0.34, 0.342);
        let carpus = paw + rot.transform_vector3(wrist - pad);
        let upper = (root - elbow).length();
        let lower = (elbow - wrist).length();
        let center = mat(m, j).transform_point3(root);
        let glide = (x * 0.43).clamp(-7.1, 7.1);
        let z = if turning {
            0.334
        } else {
            0.337 + (0.5 * m[921] + glide) / 112.
        };
        let line = if low {
            0.281
        } else if clip == "focus" {
            0.354 - 0.039 * smooth((t - 0.18) / 0.67)
        } else {
            0.354
        };
        let weight = if moving {
            0.006 * sign * (TAU * t).sin()
        } else {
            0.
        };
        let base = Vec3::new(
            sign * 0.068 + pet * 0.011,
            (floor + line + weight) * 0.82 + center.y * 0.18 - 0.009 * pet.abs(),
            z,
        );
        // Keep both segments rigid at full reach by sliding the scapula,
        // never by detaching the foot or stretching the radius.
        let d = carpus - base;
        let a = d.normalize();
        let length = d.length().min((upper + lower) * 0.995);
        let shoulder = carpus - a * length;
        let along = (upper * upper + length * length - lower * lower) / (2. * length);
        let hinge = shoulder
            + a * along
            + Vec3::X.cross(a).normalize() * (upper * upper - along * along).max(0.).sqrt();
        let map = |a: Vec3, b: Vec3, c: Vec3, d: Vec3| {
            Mat4::from_translation(c)
                * Mat4::from_quat(glam::Quat::from_rotation_arc(
                    (b - a).normalize(),
                    (d - c).normalize(),
                ))
                * Mat4::from_translation(-a)
        };
        put(m, j, map(root, elbow, shoulder, hinge));
        put(m, j + 1, map(elbow, wrist, hinge, carpus));
        let hand = Mat4::from_translation(paw) * rot * Mat4::from_translation(-pad);
        if short {
            put(m, j + 2, mat(m, j + 1));
        }
        for k in j + if short { 3 } else { 2 }..=j + 4 {
            put(m, k, hand);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn planted_toes_oppose_the_actual_travel() {
        for clip in ["stalk", "walk"] {
            for distance in [5., 32., 57., 71., 102., 118., 263., 1071.] {
                let (cycles, span) = stride(distance, clip);
                assert!((span * cycles - distance).abs() < 0.001 && span <= 64.);
                for i in 0..4 {
                    let mut planted = None;
                    for k in 0..=500 {
                        let t = k as f32 / 500.;
                        let (x, _, swing) = foot(t, i, clip == "stalk");
                        if swing > 0. {
                            planted = None;
                        } else {
                            let world = (x + t) * span;
                            assert!((world - *planted.get_or_insert(world)).abs() < 0.001);
                        }
                    }
                    let f = |t| foot(t, i, clip == "stalk");
                    assert!((f(0.).0 - f(1.).0).abs() < 0.0001);
                    assert!((f(0.).1 - f(1.).1).abs() < 0.0001);
                }
            }
        }
    }
}
