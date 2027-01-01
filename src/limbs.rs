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
        "idle" | "look" | "sniff" | "arch" | "nuzzle" | "focus" | "flick" | "eager" | "rub"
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
    let lift = smooth(t / 0.34) * smooth((1. - t) / 0.38);
    let contact = [0.49, 0.54, 0.36, 0.42, 0.57][variant % 5];
    let stroke = |c: f32, width: f32| smooth(1. - (t - c).abs() / width);
    let beat = stroke(contact, 0.28).max(if variant == 2 { stroke(0.69, 0.18) } else { 0. });
    for near in [true, false] {
        // Only the far paw bears weight during a wash. The other paw has
        // its own trajectory to the muzzle and must stay free.
        if near && clip == "groom" {
            continue;
        }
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
        let active = strike && (up || near);
        let reach = if active { lift } else { 0. };
        let base = Vec2::new(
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
        let swing = if near { beat } else { stroke(0.56, 0.31) };
        let curl = if near {
            -1.23 + 0.69 * swing
        } else {
            -1.36 + 0.33 * swing
        };
        let mut goal = base;
        if clip == "groom" {
            goal = Vec2::new(s.x + 6., 112. * m[920] + 2.0);
        }
        if active {
            let tuck = if up {
                Vec2::new(if near { 17. } else { 24. }, if near { -18. } else { -23. })
            } else {
                Vec2::new(13., -18.)
            };
            let high = if up {
                (aim[1] - s.y).clamp(-12., 10.)
            } else if clip == "catch" {
                aim[1].clamp(4., 22.) - s.y
            } else {
                (aim[1] - s.y).clamp(-19., 6.)
            };
            let dx = if near {
                (aim[0] - s.x).clamp(17., 35.)
            } else {
                27.
            };
            let target = Vec2::new(dx, if near { high } else { high - 9. });
            let offset = tuck.lerp(target, swing)
                + Vec2::new(if variant.is_multiple_of(2) { 1. } else { -1. } * 2.7, -2.3)
                    * stroke(0.71, 0.18);
            goal = s + (base - proj(shoulder0)).lerp(offset, reach);
        }
        let palm_angle = angle(palm) + wrap(curl - angle(palm)) * reach;
        let to_wrist = goal - s - Vec2::from_angle(palm_angle) * palm.length();
        let d = to_wrist
            .length()
            .clamp((a - b).abs() + 1.5, (a + b) * (0.997 - 0.041 * reach));
        let flex = ((a * a + d * d - b * b) / (2. * a * d))
            .clamp(-1., 1.)
            .acos();
        let upper = angle(to_wrist) - flex;
        let lower = angle(to_wrist.normalize_or_zero() * d - Vec2::from_angle(upper) * a);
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
