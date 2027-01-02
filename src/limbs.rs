#[path = "blend.rs"]
pub mod blend;
#[path = "gait.rs"]
pub mod gait;
#[path = "spine.rs"]
mod spine;
#[path = "wash.rs"]
mod wash;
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
// The desktop changes its horizontal flip when a turn completes. Rebase
// the previous skeleton into that view, including near/far limb identity,
// so the first frame of the next action can still be interpolated.
pub fn face_other_way(old: &mut [f32; 928]) {
    let before = *old;
    let flip = Mat4::from_scale(Vec3::new(-1., 1., 1.));
    for j in 0..57 {
        let other = match j {
            2..=6 => j + 5,
            7..=11 => j - 5,
            16..=21 => j + 6,
            22..=27 => j - 6,
            _ => j,
        };
        put(old, j, flip * mat(&before, other) * flip);
    }
    old[912] = std::f32::consts::PI - old[912];
    old[922] = 2. - old[922];
}
fn joint_pivot(j: usize) -> Vec3 {
    let side = if j < 22 { 1. } else { -1. };
    match j {
        17 | 23 => Vec3::new(side * 0.068, 0.34, 0.34),
        18 | 24 => Vec3::new(side * 0.064, 0.201, 0.32),
        19..=21 | 25..=27 => Vec3::new(side * 0.063, 0.035, 0.36),
        0 | 1 => Vec3::new(0., 0.39, -0.032),
        2 | 7 => Vec3::new(if j < 7 { 0.07 } else { -0.07 }, 0.346, -0.056),
        3 | 8 => Vec3::new(if j < 7 { 0.07 } else { -0.07 }, 0.207, 0.002),
        4..=6 | 9..=11 => Vec3::new(if j < 7 { 0.078 } else { -0.078 }, 0.055, -0.067),
        12 => Vec3::new(0., 0.401, 0.12),
        13 | 48 | 49 => Vec3::new(0., 0.37, 0.209),
        14..=16 | 22 => Vec3::new(0., 0.401, 0.305),
        50 => Vec3::new(0., 0.396, -0.242),
        51 => Vec3::new(0., 0.457, -0.315),
        52 => Vec3::new(0., 0.54, -0.411),
        53 => Vec3::new(0., 0.618, -0.485),
        54 => Vec3::new(0.022, 0.568, -0.446),
        55 | 56 => Vec3::new(0., 0.466, 0.394),
        _ => Vec3::ZERO,
    }
}
fn transition_joint(old: &[f32], m: &mut [f32], j: usize, t: f32) {
    let a = mat(old, j);
    let b = mat(m, j);
    let q = Quat::from_mat4(&a)
        .normalize()
        .slerp(Quat::from_mat4(&b).normalize(), t);
    // A rotating joint follows its own pivot through a transition.
    // Lerping the matrix offsets directly made paws and muzzle arc
    // through the chest whenever the rotation changed sharply.
    let pivot = joint_pivot(j);
    let x = a.transform_point3(pivot).lerp(b.transform_point3(pivot), t) - q * pivot;
    put(m, j, Mat4::from_rotation_translation(q, x));
}
// Counter the loss of volume below the jaw. Fit the neck frame to
// the moving segment after the head target and body transition agree.
pub fn support_neck(m: &mut [f32]) {
    let a = Vec3::new(0., 0.370, 0.320);
    let b = Vec3::new(0.002, 0.518, 0.458);
    let shoulder = mat(m, 15).transform_point3(a);
    let poll = mat(m, 55).transform_point3(b);
    let bone = mat(m, 56);
    let q = Quat::from_mat4(&bone).normalize();
    let axis = q * (b - a).normalize();
    let forward = (poll - shoulder).normalize_or(axis);
    let adjust = Quat::from_rotation_arc(axis, forward);
    let rotation = Quat::IDENTITY.slerp(adjust, 0.75) * q;
    let centre = a.lerp(b, 0.43);
    let position = bone
        .transform_point3(centre)
        .lerp(shoulder.lerp(poll, 0.43), 0.72);
    put(
        m,
        56,
        Mat4::from_rotation_translation(rotation, position - rotation * centre),
    );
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
    target: ([f32; 2], Accent),
) {
    if matches!(clip, "launch" | "land" | "jump" | "bound") {
        if matches!(clip, "launch" | "land") {
            gait::spring(m, short, clip, t, target.1);
        }
        gait::flight(m, short, clip, t);
        return;
    }
    if clip == "embrace" {
        cradle(m, short, t, variant, target);
        return;
    }
    let wash = if clip == "groom" {
        let wash = wash::Wash::new(t, variant, target.1);
        wash.apply(m, short, t);
        Some(wash)
    } else {
        None
    };
    let (aim, accent) = target;
    let up = clip == "reach";
    let strike = matches!(clip, "reach" | "swat" | "catch");
    let planted = matches!(clip, "eat" | "drink" | "belly");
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
    if up {
        // With the chest upright, tuck the chin as the paws come up.
        // Look along the target rather than holding a vertical neck.
        let centre = mat(m, 15).transform_point3(Vec3::new(0., 0.38, 0.31));
        let axis = mat(m, 55).transform_point3(Vec3::new(0., 0.52, 0.452)) - centre;
        let load = smooth(t / 0.32) * smooth((1. - t) / 0.31);
        let delta = (-axis.normalize_or_zero() * 0.039 + r * 0.017) * load;
        let anchor = centre + axis;
        let nod = ((aim[1] - 76.) * 0.008).clamp(-0.15, 0.19) * load;
        let head =
            Mat4::from_translation(anchor + delta) * rotate(nod) * Mat4::from_translation(-anchor);
        put(m, 55, head * mat(m, 55));
        put(m, 56, Mat4::from_translation(delta * 0.48) * mat(m, 56));
    }
    if matches!(clip, "swat" | "catch") {
        gait::place(m, short, clip, t, 0., accent);
    }
    for near in [true, false] {
        if !near && matches!(clip, "swat" | "catch") {
            break;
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
        let wrist = if strike || wash.is_some() {
            gait::carpus(short, wrist.x)
        } else {
            wrist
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
            (if near { 25. } else { 30. }) - if short { 0. } else { 0.5 },
            if near { 2.8 } else { 3.5 },
        );
        let mut goal = rest;
        let mut bend = if planted {
            if short {
                0.78
            } else {
                0.59
            }
        } else {
            0.48
        };
        if let Some(wash) = &wash {
            (goal, bend) = wash.foot(near, rest, s, floor);
        } else if strike && (up || near) {
            let v = variant % 5;
            let peak = [0.485, 0.56, 0.405, 0.47, 0.53][v] + 0.019 * accent.side;
            let delay = if near { 0. } else { 0.09 };
            let lift = smooth((t - delay) / 0.30) * smooth((1. - t) / 0.32);
            let tap = |c: f32, attack: f32, release: f32| {
                smooth((t - c + attack) / attack) * smooth((c + release - t) / release)
            };
            let drive = tap(
                peak + delay,
                [0.205, 0.29, 0.17, 0.22, 0.17][v] * accent.pace,
                [0.20, 0.15, 0.14, 0.27, 0.22][v] * (2. - accent.pace),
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
                [14., 20., 16., 12., 16.][v] + 2.4 * accent.side,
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
            // The pads lead in a crescent. At full reach the leading
            // wrist curls down, the opposite paw stays close to the bib.
            let target = if up {
                target + Vec2::new(-3.5, 3.6) * (1. - beat)
            } else {
                target
            };
            let before = stroke(peak - 0.135, 0.135);
            let after = stroke(peak + 0.15, 0.15);
            let swing = Vec2::new(
                [1., -5., 0., 4., -4.][v] * before + [4., -5., 1., -4., 2.][v] * after,
                [5., 7., 3., -4., 5.][v] * before - [6., 3., 2., 8., 5.][v] * after,
            );
            let mut path = if near {
                cock.lerp(target, beat) + swing
            } else {
                // Opposite paw balances the rise, then closes after the lead.
                Vec2::new(16., -21.).lerp(
                    Vec2::new(22. + v as f32, [-15., -8., -13., -18., -5.][v]),
                    beat,
                )
            };
            // The fishing gesture tests just above the surface before
            // gathering a low target towards the chest with a hooked paw.
            if low && v == 3 {
                let test = tap(peak - 0.155, 0.098, 0.071);
                let scoop = tap(peak + 0.14, 0.128, 0.177);
                path = path.lerp(target + Vec2::new(-4., 5.), 0.83 * test);
                path = path.lerp(target + Vec2::new(-14., 3. + 6. * scoop), scoop);
                bend -= 0.31 * scoop;
            }
            if up {
                if near {
                    path.x -= 4. * after;
                    path.y += 3. * before - 5. * after;
                } else {
                    path.x -= 3.5;
                    path.y -= 4. * (1. - beat);
                }
            }
            let mut offset = (rest - proj(shoulder0)).lerp(path, lift);
            offset.y = offset.y.max(3.2 - s.y);
            goal = s + offset;
            let curl = if low {
                -0.44 - if v == 3 { 0.62 * after } else { 0.22 * after }
            } else {
                // Cup the pad over the target, then draw it back in.
                -1.02 + 0.36 * beat - 0.35 * after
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
        let first = if (strike || wash.is_some()) && short {
            // The short-haired mesh splits the radius between two skin groups.
            // Carry both to the same carpus before turning the toes.
            put(m, side + 2, pivot(e, e0, rb) * mat(idle, side + 2));
            side + 3
        } else {
            side + 2
        };
        for j in first..=side + 4 {
            put(m, j, pivot(w, w0, rc) * mat(idle, j))
        }
    }
}

// The front paws spread to catch the lip, then flex at the wrist as
// the weight moves past it. Stagger contact on the two sides.
pub fn grip_sill(m: &mut [f32], t: f32) {
    for (side, sign) in [(17, 1.), (23, -1.)] {
        let at = t + 0.022 * sign;
        let load = smooth((at - 0.18) / 0.31) * smooth((0.93 - at) / 0.32);
        let root = mat(m, side).transform_point3(Vec3::new(0.068 * sign, 0.35, 0.355));
        let wrist = Vec3::new(0.057 * sign, 0.085, 0.324);
        let spread = Mat4::from_translation(root)
            * Mat4::from_rotation_y(0.25 * sign * load)
            * Mat4::from_translation(-root);
        let pivot = mat(m, side + 2).transform_point3(wrist);
        let bend = Mat4::from_translation(pivot)
            * Mat4::from_rotation_x(0.43 * load)
            * Mat4::from_translation(-pivot);
        for j in side..=side + 4 {
            let turn = if j < side + 2 { spread } else { spread * bend };
            put(m, j, turn * mat(m, j));
        }
    }
}

// One sample per gesture, never per frame. A second press can follow a
// prolonged stroke. Its timing, tilt and amplitude vary independently.
#[derive(Clone, Copy, Default)]
pub struct Accent {
    early: f32,
    lean: f32,
    tilt: f32,
    echo: f32,
    side: f32,
    pace: f32,
    blink: f32,
    knead: f32,
}
impl Accent {
    pub fn sample(r: &mut fastrand::Rng, warmth: f32) -> Self {
        Self {
            early: 0.22 + 0.16 * r.f32(),
            lean: 0.56 + 0.35 * warmth + 0.31 * r.f32(),
            tilt: 0.58 + 0.65 * r.f32(),
            echo: if r.f32() < 0.35 + 0.49 * warmth {
                0.44 + 0.53 * r.f32()
            } else {
                0.
            },
            side: 2. * r.f32() - 1.,
            pace: 0.84 + 0.32 * r.f32(),
            blink: 0.38 + 0.31 * r.f32(),
            knead: if r.f32() < 0.18 + 0.52 * warmth {
                r.f32() * 0.43 + 0.56
            } else {
                0.
            },
        }
    }
    fn weight(self, t: f32) -> f32 {
        let fade = smooth(t / 0.18) * smooth((1. - t) / 0.28);
        let step = (t * std::f32::consts::TAU * (1.55 + 0.37 * self.side) + self.tilt).sin();
        self.knead * fade * step
    }
}
// Express affection through the cervical chain and shoulder girdle. These
// are rotations about the current neck, never a camera tilt or face warp.
pub fn expression(m: &mut [f32], clip: &str, t: f32, v: usize, aim: [f32; 2], accent: Accent) {
    gait::posture(m, clip, t);
    let v = v % 5;
    let curve = |start: f32, peak: f32, hold: f32, end: f32| {
        smooth((t - start) / (peak - start)) * smooth((end - t) / (end - hold))
    };
    let push = curve(0., accent.early, 0.45, 0.93 - 0.18 * accent.echo);
    let late = curve(0.09, 0.43 * accent.pace, 0.68, 1.);
    let wave = (t * std::f32::consts::TAU).sin();
    if matches!(clip, "curl" | "sleep" | "wriggle" | "embrace") {
        // The renderer anchors the lowest covered pixel to the surface.
        // Avoid compressing a cheek and wrist into the same flat plane.
        let side = match clip {
            "curl" => smooth(t),
            "embrace" => smooth(t / 0.314) * smooth((1. - t) / 0.241),
            _ => 1.,
        };
        // Transfer weight from the cheek to the flank as the hips turn.
        // Rotate the rig as a whole, keeping the folded paws attached.
        let (sn, cs) = m[912].sin_cos();
        let (st, ct) = m[913].sin_cos();
        let right = Vec3::new(sn, 0., cs);
        let up = Vec3::new(cs * st, ct, -sn * st);
        let lift = if clip == "wriggle" {
            (-2. * t * std::f32::consts::TAU).sin() * (t * std::f32::consts::PI).sin()
        } else {
            0.
        };
        let tilt =
            Mat4::from_axis_angle(right.cross(up).normalize(), side * (0.188 + 0.086 * lift));
        let pivot = mat(m, 15).transform_point3(Vec3::new(0., 0.38, 0.27));
        let shift = Mat4::from_translation(pivot - up * 0.027 * side)
            * tilt
            * Mat4::from_translation(-pivot);
        for j in 0..57 {
            put(m, j, shift * mat(m, j));
        }
        m[920] = 0.005 + 0.018 * side;
    }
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
            let echo = curve(0.46, 0.68 + 0.09 * accent.side, 0.8, 1.) * accent.echo;
            let press = accent.lean * if back { 0.64 } else { 1. };
            let height = if back {
                0.
            } else {
                ((aim[1] - 57.) / 23.).clamp(-1., 1.)
            };
            let slide = if back {
                ((aim[0] + 12.) / 23.).clamp(-1., 1.)
            } else {
                ((aim[0] - 31.) / 20.).clamp(-1., 1.)
            };
            // A stroke towards the tail raises the back. A hand on the
            // cheek draws the chest forward over the supporting forelimb.
            let lean = Vec3::new(
                0.018 * accent.weight(t),
                if back {
                    0.016 * late * (1. - slide)
                } else {
                    -0.013 * push * height
                },
                (0.017 * push + 0.012 * echo) * accent.lean,
            );
            for (bone, k) in [
                (12, 0.22),
                (13, 0.5),
                (14, 0.83),
                (15, 1.),
                (16, 0.95),
                (17, 0.75),
                (22, 0.95),
                (23, 0.75),
                (56, 1.),
                (55, 1.),
            ] {
                put(m, bone, Mat4::from_translation(lean * k) * mat(m, bone));
            }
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
            let close = curve(
                0.045,
                accent.early * 0.8,
                if v == 4 { 0.73 } else { accent.blink },
                0.82,
            );
            m[918] = (close * (0.93 - 0.11 * wave.abs())).max(echo * 0.95);
            m[916] = 0.22 * curve(0.18, 0.27, 0.3, 0.52) + 0.13 * echo;
            shift = Vec3::new(
                -0.013 * push + 0.016 * accent.side * echo,
                0.015 * late - 0.014 * height * push + 0.014 * echo,
                forward * accent.lean + 0.017 * slide * push + 0.019 * echo,
            );
            (
                press * pitch + 0.18 * height * push - 0.17 * echo,
                press * yaw + 0.15 * slide * late + 0.18 * accent.side * echo,
                roll * accent.tilt + 0.105 * accent.side * late - 0.14 * slide * echo,
            )
        }
        "embrace" => {
            let bliss = curve(0.16, 0.41, 0.72, 0.9);
            let cheek = curve(0.34, 0.53, 0.64, 0.82);
            m[918] = bliss * (0.94 + 0.055 * (t * 24.).sin());
            m[943] = 0.;
            shift.y = 0.024 * bliss;
            shift.z = -0.018 * cheek;
            (
                -0.145 * bliss,
                0.129 * accent.side * cheek,
                0.19 * bliss * accent.tilt,
            )
        }
        "eager" => {
            let call = curve(0.07, 0.29, 0.46, 0.76);
            let sniff = curve(0.48, 0.73, 0.79, 1.);
            shift.y = 0.037 * call - 0.017 * sniff;
            shift.z = 0.021 * sniff;
            m[942] = 0.58 * call;
            m[919] = 0.85;
            (
                0.15 * call - 0.10 * sniff,
                0.16 * accent.side * wave,
                0.113 * late * accent.tilt,
            )
        }
        "wriggle" => {
            // Fold both forearms toward the chin, with the far paw trailing.
            // Hip and spine roll in the source clip. Rotate each chain about
            // its elbow so the claws cannot slide away from the wrist.
            let envelope = curve(0., 0.15, 0.85, 1.);
            let phase = t * std::f32::consts::TAU * (3. + accent.pace + v as f32 * 0.31);
            for (j, point, offset) in [
                (24, Vec3::new(-0.0643, 0.2022, 0.3105), 0.),
                (18, Vec3::new(0.0606, 0.2022, 0.2949), 1.83),
            ] {
                let pivot = mat(m, j).transform_point3(point);
                let curl = (0.54 + 0.31 * (phase + offset).sin()) * envelope;
                let delta = Mat4::from_translation(pivot)
                    * Mat4::from_axis_angle(mat(m, j).x_axis.truncate().normalize(), -curl)
                    * Mat4::from_translation(-pivot);
                for part in j..=j + 3 {
                    put(m, part, delta * mat(m, part));
                }
            }
            m[918] = 0.7 * envelope;
            (
                0.18 * envelope * phase.sin(),
                0.20 * wave,
                0.19 * envelope * (phase * 0.54).cos(),
            )
        }
        "focus" | "stalk" => {
            // Listen, sight the target, lower the chin. The pose depends on
            // the target's actual elevation and how close it has come.
            let listen = if clip == "focus" {
                curve(0., 0.24, 0.45, 0.83)
            } else {
                0.
            };
            let sink = if clip == "focus" {
                smooth((t - 0.18) / 0.67)
            } else {
                1.
            };
            let low = ((63. - aim[1]) / 50.).clamp(0., 1.);
            let weight = Vec3::new(
                0.012 * listen * accent.side,
                -0.039 * low * sink,
                0.019 * sink,
            );
            for (bone, k) in [
                (12, 0.18),
                (13, 0.62),
                (14, 0.75),
                (15, 0.9),
                (16, 0.96),
                (22, 0.96),
            ] {
                put(m, bone, Mat4::from_translation(weight * k) * mat(m, bone));
            }
            shift = weight + Vec3::new(0., 0.012 * listen, 0.011 * sink);
            m[919] = 0.86;
            (
                0.057 * low * sink,
                0.061 * listen * accent.side,
                0.14 * listen * accent.side,
            )
        }
        "idle" | "look" | "walk" | "run" | "sprint" | "sniff" | "rub" => {
            let watch = matches!(clip, "focus" | "look" | "idle" | "sniff" | "eager");
            let sway = if watch { 0.13 } else { 0.046 };
            (
                0.043 * wave * accent.lean,
                sway * late * accent.side,
                0.048 * accent.side * wave,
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
        "launch" | "land" | "jump" | "bound" => {
            // A small head counter-rotation anticipates the change of pitch.
            // The arc and the landing frame are entirely driven by physics.
            let nod = if clip == "land" {
                0.072 * push
            } else if clip == "launch" {
                -0.085 * late
            } else {
                -0.063 * wave
            };
            (
                nod * accent.lean,
                0.055 * accent.side * late,
                0.04 * wave * accent.tilt,
            )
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

// Turn the front feet in towards the cheek without a hunting stroke. A
// shoulder rotation followed by one elbow rotation keeps each segment rigid.
fn cradle(m: &mut [f32], short: bool, t: f32, variant: usize, (aim, accent): ([f32; 2], Accent)) {
    let (sn, cs) = m[912].sin_cos();
    let (st, ct) = m[913].sin_cos();
    let right = Vec3::new(sn, 0., cs);
    let up = Vec3::new(cs * st, ct, -sn * st);
    let eye = right.cross(up).normalize();
    let cheek = mat(m, 55).transform_point3(muzzle(short));
    let hand = right * ((aim[0] + 12.) / 112.) + up * (aim[1] / 112.);
    let direction = (hand - cheek)
        .reject_from_normalized(eye)
        .clamp_length_max(0.15);
    let pulse = (t * (23. + variant as f32) + accent.side).sin();
    for (j, sign) in [(23, -1.), (17, 1.)] {
        let delay = if (sign < 0.) == variant.is_multiple_of(2) {
            0.
        } else {
            0.047
        };
        let begin = smooth((t - 0.152 - delay) / 0.237) * smooth((0.904 - t - delay) / 0.19);
        let squeeze = smooth((t - 0.364 - delay) / 0.164) * smooth((0.783 - t) / 0.098);
        let shoulder = mat(m, j).transform_point3(Vec3::new(sign * 0.068, 0.35, 0.355));
        let elbow = mat(m, j + 1).transform_point3(Vec3::new(
            sign * 0.062,
            0.202,
            if sign < 0. { 0.31 } else { 0.295 },
        ));
        let tip = mat(m, j + if short { 3 } else { 4 }).transform_point3(Vec3::new(
            sign * 0.06,
            0.023,
            if short { 0.40 } else { 0.365 },
        ));
        let gap = 0.038 + (1. - squeeze) * 0.041 + 0.007 * pulse;
        let goal = cheek + direction * (1. - squeeze) + up * (gap * sign - 0.032)
            - right * (0.066 + 0.012 * pulse)
            - eye * (0.044 * sign);
        // The pad meets the cheek on the way down and the ground on
        // release. Keep the elbow out to the side of the folded wrist.
        let goal = goal + up * (m[920] + 0.041 - up.dot(goal)).max(0.);
        let a = elbow - shoulder;
        let b = tip - elbow;
        let axis = (goal - shoulder).normalize_or_zero();
        let d = (goal - shoulder).length().clamp(
            (a.length() - b.length()).abs() + 0.028,
            0.955 * (a.length() + b.length()),
        );
        let along = (a.length_squared() - b.length_squared() + d * d) / (2. * d);
        let low = smooth((m[920] + 0.22 - up.dot(shoulder)) / 0.17);
        let pole = (-right - up * (0.61 - 0.83 * low) - eye * (sign * (0.58 + 0.47 * low)))
            .reject_from_normalized(axis)
            .normalize_or_zero();
        let upper = axis * along + pole * (a.length_squared() - along * along).max(0.).sqrt();
        let lower = axis * d - upper;
        let turn = |from: Vec3, to: Vec3| {
            Quat::IDENTITY.slerp(
                Quat::from_rotation_arc(from.normalize(), to.normalize()),
                begin,
            )
        };
        let qa = turn(a, upper);
        let qb = turn(b, lower);
        let root = Mat4::from_translation(shoulder)
            * Mat4::from_quat(qa)
            * Mat4::from_translation(-shoulder);
        put(m, j, root * mat(m, j));
        let wrist = Mat4::from_translation(shoulder + qa * a)
            * Mat4::from_quat(qb)
            * Mat4::from_translation(-elbow);
        for k in j + 1..=j + 4 {
            put(m, k, wrist * mat(m, k));
        }
        let (toe, pad) = gait::pads(short)[if sign < 0. { 3 } else { 2 }];
        let contact = mat(m, toe).transform_point3(pad);
        let overlap = (m[920] + 0.009 - up.dot(contact)).max(0.);
        if overlap > 0. {
            // Flex at the elbow to clear the floor rather than clipping
            // the fingertips or translating a detached hand.
            let hinge = shoulder + qa * a;
            let limb = contact - hinge;
            let flat = limb.reject_from_normalized(up).normalize_or(right);
            let dy = (up.dot(limb) + overlap).min(0.94 * limb.length());
            let clear = up * dy + flat * (limb.length_squared() - dy * dy).max(0.).sqrt();
            let q = Quat::from_rotation_arc(limb.normalize(), clear.normalize());
            let move_arm = Mat4::from_rotation_translation(q, hinge - q * hinge);
            for k in j + 1..=j + 4 {
                put(m, k, move_arm * mat(m, k));
            }
        }
    }
}
