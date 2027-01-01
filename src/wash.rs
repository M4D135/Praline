// Seated grooming. The paw provides a surface for the tongue. It only
// travels past the nose when sweeping the cheek and ear.
use super::{mat, put, smooth, Accent};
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
            gate(0.17, 0.3, 0.76, 0.856)
        } else {
            0.
        };
        let late = accent.side * 0.014;
        let wipe = |start: f32| {
            gate(
                start + late,
                start + 0.052 + late,
                start + 0.066 + late,
                start + 0.143 + late,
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
        let cycle = t * std::f32::consts::TAU * (10.3 + accent.tilt * 1.6) + 0.36 * (t * 19.).sin();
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
            s.x + 20.5 - 4.7 * self.sweep + 3.1 * self.brush,
            floor + 24. + 21. * self.sweep - 3. * self.brush,
        );
        let arc = self.paw * (1. - self.paw);
        (
            base.lerp(goal, self.paw) + Vec2::X * (24. * arc),
            0.48 - self.paw * (0.58 - 0.12 * self.sweep),
        )
    }
    pub fn apply(&self, m: &mut [f32], short: bool, t: f32) {
        let deep = self.mode >= 3;
        let face = self.mode < 2;
        let w = self.lean;
        if w == 0. {
            return;
        }
        let pulse = (t * 12.).sin();
        let pivot = mat(m, 12).transform_point3(Vec3::new(0., 0.37, 0.092));
        let bow = if face {
            0.26
        } else if deep {
            0.62
        } else {
            0.41
        };
        let twist = if deep { -0.94 } else { -0.09 };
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
                0.,
                if face { -0.043 } else { -0.059 },
                if deep { -0.025 } else { 0. },
            ) * w
                * k;
            let x = Mat4::from_translation(pivot + d) * rot * Mat4::from_translation(-pivot);
            put(m, i, x * mat(m, i));
        }
        let lick = self.lick;
        let (target, yaw, pitch, roll) = match self.mode {
            0 | 1 => (
                Vec3::new(
                    -0.141,
                    0.482 + 0.024 * self.sweep,
                    0.432 + 0.018 * self.brush,
                ),
                -0.46 - 0.31 * self.sweep,
                1.19 - 0.26 * self.sweep,
                0.17 + 0.19 * self.sweep,
            ),
            2 => (Vec3::new(-0.125, 0.442, 0.286), -1.67, 1.18, 0.18),
            3 => (
                Vec3::new(-0.174, 0.425 + 0.02 * pulse, 0.054),
                -2.32,
                0.63,
                -0.23,
            ),
            _ => (Vec3::new(-0.174, 0.361, 0.038), -2.44, 1.04, -0.12),
        };
        let mouth = super::muzzle(short);
        let q = Quat::from_euler(
            EulerRot::YXZ,
            yaw,
            pitch + 0.125 * lick,
            roll + 0.073 * pulse,
        );
        let tip = target + Vec3::new(0., -0.029 * lick, 0.012 * lick);
        let head = mat(m, 55);
        let new_rot = Quat::from_mat4(&head).normalize().slerp(q, w);
        let moved = head.transform_point3(mouth).lerp(tip, w);

        let neck = mat(m, 56);
        let neck_point = Vec3::new(0., 0.449, 0.374);
        let halfway = Quat::from_mat4(&neck).normalize().slerp(new_rot, 0.68 * w);
        let joint = neck
            .transform_point3(neck_point)
            .lerp(moved + new_rot * (neck_point - mouth), 0.68 * w);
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
        if deep {
            // Transfer weight to the grounded haunch while the other leg
            // rises. Keep the standing foot and the shoulder contacts fixed.
            for (j, weight) in [
                (1, 1.),
                (2, 0.79),
                (3, 0.29),
                (7, 1.),
                (8, 0.43),
                (12, 0.61),
                (13, 0.18),
                (48, 0.51),
                (49, 0.51),
            ] {
                put(
                    m,
                    j,
                    Mat4::from_translation(-Vec3::Y * (0.051 * w * weight)) * mat(m, j),
                );
            }
        }
        if self.mode == 4 {
            hind_leg(m, w, pulse);
        }
    }
}
// Lift the near thigh as the trunk leans away. Solve in parent order so
// the hock stays connected, including during the transfer of weight.
fn hind_leg(m: &mut [f32], w: f32, pulse: f32) {
    let hip = Vec3::new(-0.071, 0.369, -0.077);
    let mut pivot = mat(m, 7).transform_point3(hip);
    for (j, at, angle) in [
        (7, hip, -2.94),
        (8, Vec3::new(-0.071, 0.203, -0.051), -2.66),
        (9, Vec3::new(-0.084, 0.118, -0.094), -3.37),
        (10, Vec3::new(-0.076, 0.043, -0.068), -2.14),
        (11, Vec3::new(-0.092, 0.023, -0.037), -2.04),
    ] {
        let orig = mat(m, j);
        if j > 7 {
            pivot = mat(m, j - 1).transform_point3(at);
        }
        let rot = Quat::from_rotation_z(0.26) * Quat::from_rotation_x(angle + 0.078 * pulse);
        let q = Quat::from_mat4(&orig).normalize().slerp(rot, w);
        let dest = orig.transform_point3(at).lerp(pivot, smooth(w / 0.55));
        put(m, j, Mat4::from_rotation_translation(q, dest - q * at));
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
