use glam::{Mat4, Quat, Vec2, Vec3};
fn smooth(v: f32) -> f32 {
    let x = v.clamp(0., 1.);
    x * x * (3. - 2. * x)
}
fn mat(frame: &[f32], j: usize) -> Mat4 {
    Mat4::from_cols_slice(&frame[j * 16..])
}
fn put(m: &mut [f32], j: usize, x: Mat4) {
    m[j * 16..][..16].copy_from_slice(&x.to_cols_array());
}
fn angle(a: Vec2) -> f32 {
    a.y.atan2(a.x)
}
fn wrap(a: f32) -> f32 {
    a.sin().atan2(a.cos())
}
pub fn transition(old: &[f32], m: &mut [f32], t: f32) {
    for j in 0..57 {
        let a = mat(old, j);
        let b = mat(m, j);
        let q = Quat::from_mat4(&a)
            .normalize()
            .slerp(Quat::from_mat4(&b).normalize(), t);
        let x = a.w_axis.lerp(b.w_axis, t).truncate();
        put(m, j, Mat4::from_rotation_translation(q, x));
    }
}
pub fn muzzle(short: bool) -> Vec3 {
    if short {
        Vec3::new(0.002, 0.5, 0.558)
    } else {
        Vec3::new(0.018, 0.48, 0.494)
    }
}
// Keep the radius and ulna coupled. Project the requested point into the
// reachable annulus of a bent elbow; never translate a paw away from its wrist.
pub fn solve(
    m: &mut [f32],
    idle: &[f32],
    short: bool,
    clip: &str,
    t: f32,
    variant: usize,
    aim: [f32; 2],
) {
    let up = clip == "reach";
    let strike = matches!(clip, "reach" | "swat" | "catch");
    let planted = matches!(
        clip,
        "idle"
            | "look"
            | "sniff"
            | "arch"
            | "nuzzle"
            | "focus"
            | "flick"
            | "eager"
            | "rub"
            | "eat"
            | "drink"
            | "recoil"
            | "belly"
    );
    if !strike && !planted && clip != "groom" {
        return;
    }
    let (sn, cs) = m[912].sin_cos();
    let (st, ct) = m[913].sin_cos();
    let r = Vec3::new(sn, 0., cs);
    let u = Vec3::new(cs * st, ct, -sn * st);
    let axis = r.cross(u).normalize();
    let proj = |v: Vec3| Vec2::new(112. * v.dot(r) - 12., 112. * v.dot(u));
    let rotate = |a: f32| Mat4::from_axis_angle(axis, a);
    let stroke = |c: f32, width: f32| smooth(1. - (t - c).abs() / width);
    if up {
        let lean = smooth(t / 0.4) * smooth((1. - t) / 0.36);
        let pivot = r * (-0.12);
        let tilt = Mat4::from_translation(pivot)
            * rotate(-lean * ((aim[0] - 26.) * 0.006).clamp(0.02, 0.105))
            * Mat4::from_translation(-pivot);
        for j in 0..57 {
            put(m, j, tilt * mat(m, j));
        }
    }
    for near in [true, false] {
        let (side, root, elbow, wrist, tip) = if near {
            (
                23,
                Vec3::new(-0.0682, 0.3504, 0.3574),
                Vec3::new(-0.0643, 0.2022, 0.3105),
                Vec3::new(-0.0604, 0.0851, 0.334),
                if short {
                    Vec3::new(-0.057, 0.026, 0.405)
                } else {
                    Vec3::new(-0.065, 0.019, 0.376)
                },
            )
        } else {
            (
                17,
                Vec3::new(0.0684, 0.3504, 0.3535),
                Vec3::new(0.0606, 0.2022, 0.2949),
                Vec3::new(0.0528, 0.0851, 0.3144),
                if short {
                    Vec3::new(0.064, 0.025, 0.394)
                } else {
                    Vec3::new(0.057, 0.017, 0.352)
                },
            )
        };
        let e0 = mat(idle, side + 1).transform_point3(elbow);
        let w0 = mat(idle, side + 2).transform_point3(wrist);
        let p0 = mat(idle, side + if short { 3 } else { 4 }).transform_point3(tip);
        let shoulder0 = mat(idle, side).transform_point3(root);
        let mut shoulder = mat(m, side).transform_point3(root);
        if clip == "groom" {
            let extension = (proj(shoulder).y - 112. * m[920] - 37.).clamp(0., 9.);
            shoulder -= u * (extension / 112.);
        }
        let s = proj(shoulder);
        let arm = proj(e0) - proj(shoulder0);
        let forearm = proj(w0) - proj(e0);
        let palm = proj(p0) - proj(w0);
        let a = arm.length();
        let b = forearm.length();
        // Reach from the shoulder to the pad, with a coupled carpus. Solving
        // the wrist independently allowed it to fold back over the forearm.
        let floor = 112. * m[920].max(0.);
        let rest = Vec2::new(
            if near {
                if short {
                    27.
                } else {
                    25.
                }
            } else if short {
                36.
            } else {
                34.
            },
            if near { 2.8 } else { 3.9 },
        );
        let mut goal = rest;
        let mut bend = wrap(angle(palm) - angle(forearm));
        if clip == "groom" {
            let sit = smooth(t * 6.) * smooth((1. - t) * 6.);
            let grounded = Vec2::new(s.x + if near { 2. } else { 7. }, floor + 2.6);
            goal = rest.lerp(grounded, sit);
            if near {
                let lift = smooth((t - 0.155) / 0.17) * smooth((0.87 - t) / 0.18);
                let lick = (t * std::f32::consts::TAU * (5. + (variant % 3) as f32)).sin();
                let wipe = stroke(0.52, 0.12).max(if variant % 2 == 1 {
                    stroke(0.685, 0.095)
                } else {
                    0.
                });
                let nose = proj(mat(m, 55).transform_point3(muzzle(short)));
                let cheek = Vec2::new(
                    (nose.x - s.x + 2.8 - 4.2 * wipe).clamp(14., 24.),
                    (nose.y - s.y - 2.7 + 1.6 * lick + 8. * wipe).clamp(3., 21.),
                );
                // First fold forward, then lift. Never cut through the chest.
                goal = goal.lerp(s + cheek, lift) + Vec2::X * (47. * lift * (1. - lift));
                bend += (0.18 + wipe * 0.23 - bend) * lift;
            }
        } else if strike && (up || near) {
            let v = variant % 5;
            let peak = [0.485, 0.56, 0.405, 0.47, 0.53][v];
            let delay = if near { 0. } else { 0.09 };
            let lift = smooth((t - delay) / 0.30) * smooth((1. - t) / 0.32);
            let tap = |c: f32, attack: f32, release: f32| {
                smooth((t - c + attack) / attack) * smooth((c + release - t) / release)
            };
            let drive = tap(
                peak + delay,
                [0.205, 0.29, 0.17, 0.22, 0.17][v],
                [0.20, 0.15, 0.14, 0.27, 0.22][v],
            );
            let repeat = if v == 2 {
                tap(0.655 + delay, 0.14, 0.14) * 0.84
            } else {
                0.
            };
            let beat = drive.max(repeat);
            let low = clip == "catch";
            let height = if up {
                aim[1].clamp(61., 103.)
            } else if low {
                aim[1].clamp(3., 27.)
            } else {
                aim[1].clamp(25., 60.)
            };
            let cock = Vec2::new(
                [14., 20., 16., 12., 16.][v],
                if low {
                    -13.
                } else {
                    [-17., -11., -15., -21., -12.][v]
                },
            );
            let target = Vec2::new(
                (aim[0] - s.x).clamp(15., 40.),
                (height - s.y + 2.1).clamp(-31., if low { -5. } else { 17. }),
            );
            let before = stroke(peak - 0.135, 0.135);
            let after = stroke(peak + 0.15, 0.15);
            let swing = Vec2::new(
                [1., -5., 0., 4., -4.][v] * before + [4., -5., 1., -4., 2.][v] * after,
                [5., 7., 3., -4., 5.][v] * before - [6., 3., 2., 8., 5.][v] * after,
            );
            let path = if near {
                cock.lerp(target, beat) + swing
            } else {
                // Opposite paw balances the rise, then closes after the lead.
                Vec2::new(16., -21.).lerp(
                    Vec2::new(22. + v as f32, [-15., -8., -13., -18., -5.][v]),
                    beat,
                )
            };
            let mut offset = (rest - proj(shoulder0)).lerp(path, lift);
            offset.y = offset.y.max(3.2 - s.y);
            goal = s + offset;
            let curl = if low {
                -0.22
            } else {
                -0.72 + 0.46 * beat - 0.15 * after
            };
            bend += (curl - bend) * lift;
        } else if matches!(clip, "eat" | "drink") {
            goal.x = if near { 20. } else { 23. };
        }
        let lower_chain = Vec2::new(b, 0.) + Vec2::from_angle(bend) * palm.length();
        let length = lower_chain.length();
        let end = goal - s;
        let d = end
            .length()
            .clamp(0.395 * (a + length), 0.977 * (a + length));
        let flex = ((a * a + d * d - length * length) / (2. * a * d))
            .clamp(-1., 1.)
            .acos();
        let upper = angle(end) - flex;
        let lower =
            angle(end.normalize_or_zero() * d - Vec2::from_angle(upper) * a) - angle(lower_chain);
        let palm_angle = lower + bend;
        let ra = rotate(wrap(upper - angle(arm)));
        let rb = rotate(wrap(lower - angle(forearm)));
        let rc = rotate(wrap(palm_angle - angle(palm)));
        let e = shoulder + ra.transform_vector3(e0 - shoulder0);
        let w = e + rb.transform_vector3(w0 - e0);
        let pivot = |p: Vec3, q: Vec3, rot: Mat4| {
            Mat4::from_translation(p) * rot * Mat4::from_translation(-q)
        };
        put(m, side, pivot(shoulder, shoulder0, ra) * mat(idle, side));
        put(m, side + 1, pivot(e, e0, rb) * mat(idle, side + 1));
        for j in side + 2..=side + 4 {
            put(m, j, pivot(w, w0, rc) * mat(idle, j))
        }
    }
}

// Express affection through the cervical chain and shoulder girdle. These
// are rotations about the current neck, never a camera tilt or face warp.
pub fn expression(m: &mut [f32], clip: &str, t: f32, v: usize, aim: [f32; 2]) {
    let v = v % 5;
    let curve = |start: f32, peak: f32, hold: f32, end: f32| {
        smooth((t - start) / (peak - start)) * smooth((end - t) / (end - hold))
    };
    let push = curve(0., 0.32, 0.49, 0.96);
    let late = curve(0.13, 0.46, 0.67, 1.);
    let wave = (t * std::f32::consts::TAU).sin();
    let mut shift = Vec3::ZERO;
    let (pitch, yaw, roll) = match clip {
        "loaf" | "settle" => {
            let rest = if clip == "loaf" {
                1.
            } else {
                smooth((t - 0.71) / 0.29)
            };
            shift.y = -0.024 * rest;
            shift.z = -0.009 * rest;
            (0.018 * rest, 0., -0.041 * rest)
        }
        "nuzzle" | "arch" => {
            let back = clip == "arch";
            let press = if back { 0.56 } else { 1. };
            let height = if back {
                0.
            } else {
                ((aim[1] - 57.) / 23.).clamp(-1., 1.)
            };
            let slide = if back {
                0.
            } else {
                ((aim[0] - 31.) / 20.).clamp(-1., 1.)
            };
            let (pitch, yaw, roll, forward) = match v {
                // Press the cheek, raise the chin, bow under a palm,
                // look back along the stroke, or settle into a slow blink.
                0 => (-0.09 * late, -0.43 * push, 0.23 * late, 0.035 * push),
                1 => (
                    -0.39 * push + 0.07 * late,
                    -0.17 * late,
                    -0.13 * push,
                    0.022 * late,
                ),
                2 => (
                    0.31 * push - 0.14 * late,
                    -0.28 * late,
                    0.14 * push,
                    0.026 * push,
                ),
                3 => (
                    -0.16 * push,
                    -0.56 * late,
                    -0.20 * late,
                    0.012 * push - 0.018 * late,
                ),
                _ => (
                    0.15 * push,
                    -0.19 * push + 0.10 * wave * late,
                    -0.06 * late,
                    0.018 * late,
                ),
            };
            let close = curve(0.045, 0.24, if v == 4 { 0.68 } else { 0.43 }, 0.87);
            m[918] = close * (0.96 - 0.16 * wave.abs()) + 0.03 * late;
            m[916] = 0.22 * curve(0.18, 0.27, 0.3, 0.52);
            shift = Vec3::new(
                -0.013 * push,
                0.015 * late - 0.008 * height * push,
                forward + 0.012 * slide * push,
            );
            // Follow through along the tail after the head starts moving.
            let hinge = mat(m, 50).transform_point3(Vec3::new(0., 0.39, -0.19));
            for j in 50..=53 {
                let k = (j - 50) as f32;
                let tip = curve(0.06 * k, 0.38 + 0.055 * k, 0.65 + 0.03 * k, 1.);
                let angle = tip
                    * (0.29 + 0.067 * v as f32 + 0.043 * k * wave)
                    * if back { 0.47 } else { 1. };
                let r = Mat4::from_rotation_x(angle);
                put(
                    m,
                    j,
                    Mat4::from_translation(hinge) * r * Mat4::from_translation(-hinge) * mat(m, j),
                );
            }
            (
                press * pitch + 0.085 * height * push,
                press * yaw + 0.08 * slide * late,
                roll,
            )
        }
        "flick" | "recoil" => {
            let strong = clip == "recoil";
            let away = curve(0., if strong { 0.15 } else { 0.31 }, 0.51, 1.);
            m[916] = away * if strong { 1. } else { 0.45 };
            m[918] = 0.71 * curve(0., 0.14, 0.18, 0.4);
            shift.z = -away * if strong { 0.043 } else { 0.016 };
            (0.13 * away, (-0.13 - 0.075 * v as f32) * away, 0.1 * late)
        }
        "groom" => {
            let lick = (t * std::f32::consts::TAU * (5. + (v % 3) as f32)).sin();
            let wash = curve(0.22, 0.34, 0.7, 0.81);
            m[918] = wash * (0.71 + 0.23 * lick);
            shift.y = wash * (-0.017 + 0.009 * lick);
            (wash * 0.05, 0.08 * wash, -0.08 * late)
        }
        "eat" | "drink" => {
            let lean = curve(0., 0.165, 0.83, 1.);
            shift.z = lean * 0.037;
            (0., 0., 0.)
        }
        _ => return,
    };
    let pivot = mat(m, 55).transform_point3(Vec3::new(0., 0.46, 0.38));
    for (j, k) in [(55, 1.), (56, 0.51)] {
        let r = Mat4::from_rotation_y(yaw * k)
            * Mat4::from_rotation_x(pitch * k)
            * Mat4::from_rotation_z(roll * k);
        put(
            m,
            j,
            Mat4::from_translation(pivot + shift * k)
                * r
                * Mat4::from_translation(-pivot)
                * mat(m, j),
        );
    }
}
