// Seated grooming. The paw provides a surface for the tongue. It only
// travels past the nose when sweeping the cheek and ear.
use super::{gait::hind_landmarks, mat, put, smooth, Accent};
use glam::{EulerRot, Mat4, Quat, Vec2, Vec3};

pub(super) struct Wash {
    pub sit: f32,
    pub paw: f32,
    pub sweep: f32,
    pub brush: f32,
    pub lean: f32,
    pub lick: f32,
    pub mode: usize,
}
impl Wash {
    pub fn new(t: f32, variant: usize, accent: Accent) -> Self {
        let v = variant % 5;
        let gate =
            |a: f32, b: f32, c: f32, d: f32| smooth((t - a) / (b - a)) * smooth((d - t) / (d - c));
        let sit = gate(0., 0.166, 0.834, 1.);
        let lean = gate(0.106, 0.32, 0.688, 0.913);
        let paw = if v < 2 {
            gate(0.149, 0.302, 0.742, 0.883)
        } else {
            0.
        };
        let late = accent.side * 0.018;
        let wipe = |start: f32| {
            gate(
                start + late,
                start + 0.052 + late,
                start + 0.066 + late,
                start + 0.154 + late,
            )
        };
        let sweep = if v < 2 {
            wipe(0.414).max(if v == 1 { wipe(0.634) } else { 0. })
        } else {
            0.
        };
        let brush = if v < 2 {
            wipe(0.452).max(if v == 1 { wipe(0.672) } else { 0. })
        } else {
            0.
        };
        let cycle = t * std::f32::consts::TAU * (10.3 + accent.tilt * 1.6)
            + 0.59 * (t * 19.).sin()
            + 0.28 * (t * 34. + accent.side).cos();
        let licking = gate(0.274, 0.31, 0.706, 0.765)
            * (1. - sweep.max(brush))
            * (1. - gate(0.495, 0.51, 0.536, 0.56));
        let lick = licking * (0.5 - 0.5 * cycle.cos()).powi(2);
        Self {
            sit,
            paw,
            sweep,
            brush,
            lean,
            lick,
            mode: v,
        }
    }
    pub fn foot(&self, near: bool, rest: Vec2, s: Vec2, floor: f32) -> (Vec2, f32) {
        let wide = if self.mode >= 3 { 3. } else { 0. };
        let plant = Vec2::new(
            if near { 10. + wide } else { 16. + 0.34 * wide },
            floor + 2.55,
        );
        let base = (rest + Vec2::Y * floor).lerp(plant, self.sit);
        if !near || self.paw == 0. {
            return (base, 0.48);
        }
        // Hold the wrist below the chin. The returning stroke travels
        // down and forward from the ear rather than retracing its ascent.
        let goal = Vec2::new(
            s.x + 19.7 - 5.2 * self.sweep + 3.1 * self.brush - 0.62 * self.lick,
            floor + 24.3 + 19.5 * self.sweep - 3. * self.brush + 0.51 * self.lick,
        );
        let arc = self.paw * (1. - self.paw);
        (
            base.lerp(goal, self.paw) + Vec2::X * (14. * arc),
            0.48 - self.paw * (0.79 - 0.26 * self.sweep + 0.08 * self.brush),
        )
    }
    pub fn apply(&self, m: &mut [f32], short: bool, t: f32) {
        let deep = self.mode >= 3;
        let face = self.mode < 2;
        let w = self.lean;
        if w == 0. {
            return;
        }
        let pulse = (t * 12. + 0.41 * (t * 14.).sin()).sin();
        if deep {
            if self.mode == 4 {
                seat(m, short, smooth(w / 0.94));
                hind_leg(m, short, w, pulse);
            } else {
                seat(m, short, smooth(w / 0.8));
            }
        }
        let pivot = mat(m, 12).transform_point3(Vec3::new(0., 0.37, 0.092));
        let bow = if face {
            0.26
        } else if deep {
            0.51
        } else {
            0.31
        };
        let twist = if deep {
            -0.85
        } else if face {
            -0.085 - 0.085 * self.sweep
        } else {
            -0.34
        };
        for (i, k) in [
            (12, 0.26),
            (13, 0.5),
            (14, 0.65),
            (15, 0.81),
            (16, 0.9),
            (17, 0.9),
            (22, 0.9),
            (23, 0.9),
            (56, 1.),
            (55, 1.),
        ] {
            let rot = Mat4::from_rotation_y(twist * k * w) * Mat4::from_rotation_x(bow * k * w);
            let d = Vec3::new(
                if deep {
                    0.051
                } else if face {
                    0.019 * self.paw
                } else {
                    0.
                },
                if face {
                    -0.047 - 0.006 * self.lick
                } else {
                    -0.059
                },
                if deep { -0.043 } else { 0. },
            ) * w
                * k;
            let x = Mat4::from_translation(pivot + d) * rot * Mat4::from_translation(-pivot);
            put(m, i, x * mat(m, i));
        }
        if deep {
            // Fold the breastbone in under the crown as the head crosses
            // the front leg. The shoulder girdle stays above the carpi.
            let origin = mat(m, 15).transform_point3(Vec3::new(0., 0.38, 0.269));
            for (j, f) in [(13, 0.28), (14, 0.55), (15, 1.), (16, 0.55), (22, 0.55)] {
                let turn = Mat4::from_translation(origin - Vec3::Z * (0.048 * f * w))
                    * Mat4::from_rotation_y(-0.94 * f * w)
                    * Mat4::from_translation(-origin);
                put(m, j, turn * mat(m, j));
            }
        }
        let lick = self.lick;
        let (target, yaw, pitch, roll) = match self.mode {
            0 | 1 => (
                Vec3::new(
                    -0.14 - 0.013 * self.brush,
                    0.482 + 0.025 * self.sweep - 0.006 * self.brush,
                    0.421 + 0.016 * self.brush,
                ),
                -0.46 - 0.25 * self.sweep + 0.12 * self.brush,
                1.11 - 0.19 * self.sweep,
                0.13 + 0.26 * self.brush,
            ),
            2 => {
                // Reach around the outside of the shoulder. The muzzle
                // follows the upper arm, leaving room for the folded neck.
                let shoulder = mat(m, 23).transform_point3(Vec3::new(-0.068, 0.34, 0.342));
                let coat = if short { 0.046 } else { 0.061 };
                let offset = Vec3::new(-coat, -0.039 + 0.014 * pulse, 0.062 + 0.014 * pulse);
                (shoulder + offset, -1.91 + 0.13 * pulse, 0.94, 0.17)
            }
            3 => (
                mat(m, 12).transform_point3(Vec3::new(-0.19, 0.379, 0.182))
                    + Vec3::new(-0.049, 0.021 * pulse, 0.046),
                -2.18,
                0.66,
                -0.19,
            ),
            _ => {
                // Follow the inside of the raised thigh instead of aiming
                // for a stationary point as the hindquarter rolls.
                let (hip, knee, _) = hind_landmarks(short, -1.);
                let inner = mat(m, 7).transform_point3(hip.lerp(knee, 0.52 + 0.09 * pulse));
                (inner + Vec3::new(-0.11, 0.033, 0.131), -2.26, 0.83, -0.12)
            }
        };
        let mouth = super::muzzle(short);
        let q = Quat::from_euler(
            EulerRot::YXZ,
            yaw,
            pitch + 0.125 * lick,
            roll + 0.073 * pulse,
        );
        let tip = target
            + if self.mode == 2 {
                Vec3::new(0.012, -0.016, -0.025) * lick
            } else {
                Vec3::new(0., -0.029, 0.012) * lick
            };
        let head = mat(m, 55);
        let new_rot = Quat::from_mat4(&head).normalize().slerp(q, w);
        let moved = head.transform_point3(mouth).lerp(tip, w);

        let neck = mat(m, 56);
        let neck_point = Vec3::new(0., 0.449, 0.374);
        let coupling = if deep {
            0.56
        } else if face {
            0.57 + 0.054 * self.brush
        } else {
            0.55
        };
        let mut start = Quat::from_mat4(&neck).normalize();
        let mut root = neck.transform_point3(neck_point);
        if deep {
            let chest = mat(m, 15);
            start = start.slerp(Quat::from_mat4(&chest).normalize(), w);
            root = root.lerp(chest.transform_point3(neck_point), w);
        }
        let halfway = start.slerp(new_rot, coupling * w);
        let joint = root.lerp(moved + new_rot * (neck_point - mouth), coupling * w);
        put(
            m,
            56,
            Mat4::from_rotation_translation(halfway, joint - halfway * neck_point),
        );
        put(
            m,
            55,
            Mat4::from_rotation_translation(new_rot, moved - new_rot * mouth),
        );
        m[918] = w * (0.42 + 0.32 * lick + 0.23 * self.sweep);
        m[936] = lick;
        m[942] = 0.79 * lick;
    }
}
fn haunch(short: bool) -> Vec3 {
    if short {
        Vec3::new(0.06, 0.247, -0.099)
    } else {
        Vec3::new(0.06, 0.248, -0.156)
    }
}

// The far haunch bears the weight. Fit its projected surface to the contact
// plane as the feet, tapering the displacement towards the shoulders.
fn seat(m: &mut [f32], short: bool, w: f32) {
    let (sn, cs) = m[912].sin_cos();
    let (st, ct) = m[913].sin_cos();
    let up = Vec3::new(cs * st, ct, -sn * st);
    let haunch = mat(m, 2).transform_point3(haunch(short));
    let down = (up.dot(haunch) - m[920] + 0.009).clamp(0., 0.108);
    for (j, weight) in [
        (1, 1.),
        (2, 1.),
        (3, 0.32),
        (7, 1.),
        (8, 0.43),
        (12, 0.58),
        (13, 0.15),
        (48, 0.54),
        (49, 0.54),
    ] {
        put(
            m,
            j,
            Mat4::from_translation(-up * (w * down * weight)) * mat(m, j),
        );
    }
}
// Lift the near thigh as the trunk leans away. Solve in parent order so
// the hock stays connected, including during the transfer of weight.
fn hind_leg(m: &mut [f32], short: bool, w: f32, pulse: f32) {
    let (hip, knee, hock) = hind_landmarks(short, -1.);
    let mut pivot = mat(m, 7).transform_point3(hip);
    // Interpolate relative angles. In world space the shortest arc for
    // the shin takes the ankle through the thigh halfway up.
    let (mut base, mut goal, mut parent) = (Quat::IDENTITY, Quat::IDENTITY, Quat::IDENTITY);
    for (j, at, angle, spread) in [
        (7, hip, -2.58, 0.41 * w),
        (8, knee, -3.57, 0.21),
        (9, hock, -2.92, 0.13),
        (10, Vec3::new(-0.076, 0.043, -0.068), -2.13, 0.08),
        (11, Vec3::new(-0.092, 0.023, -0.037), -2.06, 0.08),
    ] {
        let orig = mat(m, j);
        if j > 7 {
            pivot = mat(m, j - 1).transform_point3(at);
        }
        let rot = Quat::from_rotation_z(spread) * Quat::from_rotation_x(angle + 0.078 * pulse);
        let start = Quat::from_mat4(&orig).normalize();
        let from = base.conjugate() * start;
        let to = goal.conjugate() * rot;
        let q = parent * from.slerp(to, w);
        (base, goal, parent) = (start, rot, q);
        let dest = orig.transform_point3(at).lerp(pivot, smooth(w / 0.55));
        put(m, j, Mat4::from_rotation_translation(q, dest - q * at));
    }
}

#[test]
fn raised_thigh_stays_joined_over_the_planted_haunch() {
    for short in [false, true] {
        let mut seated = [0.; 944];
        for i in 0..57 {
            put(&mut seated, i, Mat4::IDENTITY);
        }
        seated[912] = 0.29;
        seated[913] = 0.06;
        seated[920] = 0.194;
        seat(&mut seated, short, 1.);
        let (sn, cs) = seated[912].sin_cos();
        let (st, ct) = seated[913].sin_cos();
        let up = Vec3::new(cs * st, ct, -sn * st);
        let height = mat(&seated, 2).transform_point3(haunch(short)).dot(up) - seated[920];
        assert!((-0.01..=0.).contains(&height));
        let (hip, knee, hock) = hind_landmarks(short, -1.);
        // Start from the folded knee of the seated clip.
        for (j, p, angle) in [(7, hip, -1.037), (8, knee, 0.713)] {
            let pivot = mat(&seated, if j == 7 { 1 } else { 7 }).transform_point3(p);
            let q = Quat::from_rotation_x(angle);
            put(
                &mut seated,
                j,
                Mat4::from_rotation_translation(q, pivot - q * p),
            );
        }
        for pulse in [-1., 0., 1.] {
            let mut m = seated;
            for frame in 0..=60 {
                m = seated;
                hind_leg(&mut m, short, frame as f32 / 60., pulse);
                let thigh = mat(&m, 7).transform_vector3(knee - hip);
                let shin = mat(&m, 8).transform_vector3(hock - knee);
                assert!(thigh.cross(shin).x > 0., "knee inverted at {frame}");
            }
            for (a, b, point) in [(1, 7, hip), (7, 8, knee), (8, 9, hock)] {
                let from = mat(&m, a).transform_point3(point);
                let to = mat(&m, b).transform_point3(point);
                assert!(from.distance(to) < 1e-5);
            }
            assert_eq!(mat(&m, 5), Mat4::IDENTITY);
            assert!(mat(&m, 8).transform_point3(hock).dot(up) > seated[920] + 0.28);
        }
    }
}

#[test]
fn wipes_follow_licks_and_leave_a_supporting_paw() {
    for mode in 0..5 {
        let mut wipes = 0;
        let mut wet = false;
        let mut above = false;
        for i in 0..=200 {
            let w = Wash::new(i as f32 / 200., mode, Accent::default());
            if w.lick > 0.6 {
                wet = true;
            }
            if w.sweep > 0.9 && !above {
                assert!(wet && w.lick < 0.1);
                wipes += 1;
                wet = false;
            }
            above = w.sweep > 0.9;
            if mode >= 2 || i == 0 || i == 200 {
                assert_eq!(w.paw, 0.);
            }
            let rest = Vec2::new(21., 2.55);
            assert!((w.foot(false, rest, Vec2::ZERO, 0.).0.y - 2.55).abs() < 0.01);
        }
        assert_eq!(wipes, [1, 2, 0, 0, 0][mode]);
    }
}

#[test]
fn shoulder_lick_follows_the_moving_forequarter() {
    for short in [false, true] {
        let local = Vec3::new(-0.068, 0.34, 0.342);
        for k in 32..=68 {
            let t = k as f32 / 100.;
            let wash = Wash::new(t, 2, Accent::default());
            let mut last = None;
            for shift in [-0.04, 0.04] {
                let mut m = [0.; 944];
                for j in 0..57 {
                    put(&mut m, j, Mat4::IDENTITY);
                }
                put(&mut m, 23, Mat4::from_translation(Vec3::Z * shift));
                wash.apply(&mut m, short, t);
                let shoulder = mat(&m, 23).transform_point3(local);
                let mouth = mat(&m, 55).transform_point3(super::muzzle(short));
                let gap = mouth - shoulder;
                assert!(gap.x < -0.03 && gap.y < 0. && gap.z > 0.);
                assert!(gap.length() < 0.12);
                if let Some(previous) = last {
                    assert!(gap.distance(previous) < 1e-5);
                }
                last = Some(gap);
            }
        }
    }
}
