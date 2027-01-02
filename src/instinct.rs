// Gestures that transfer weight between supports. Coordinates are in the
// rig's rest space. The pointer is a target, never a translation of the hand.
use super::{blend, gait, mat, put, smooth, transition_joint, Accent, Mat4, Vec3};

fn pulse(t: f32, start: f32, peak: f32, end: f32) -> f32 {
    smooth((t - start) / (peak - start)) * smooth((end - t) / (end - peak))
}

pub(crate) fn sight(m: &mut [f32], aim: [f32; 2], amount: f32) {
    // Aim the face independently of the striking shoulder. Preserve some
    // of the original tilt, but don't look up when the paw leaves the ground.
    let axis = mat(m, 55).transform_vector3(Vec3::Z).normalize_or(Vec3::Z);
    let pivot = mat(m, 55).transform_point3(Vec3::new(0., 0.477, 0.42));
    let yaw = (-0.13 - axis.x.atan2(axis.z)).clamp(-0.74, 0.82);
    let pitch = axis.y.clamp(-1., 1.).asin() - ((aim[1] - 52.) / 106.).clamp(-0.36, 0.31);
    for (j, k) in [(55, amount), (56, amount * 0.46)] {
        let q = Mat4::from_rotation_x(pitch * k) * Mat4::from_rotation_y(yaw * k);
        let turn = Mat4::from_translation(pivot) * q * Mat4::from_translation(-pivot);
        put(m, j, turn * mat(m, j));
    }
}

pub(super) fn bat(m: &mut [f32], short: bool, t: f32, v: usize, aim: [f32; 2], a: Accent) {
    let v = v % 5;
    let peak = [0.49, 0.555, 0.39, 0.48, 0.525][v] + 0.016 * a.side;
    let attack = [0.155, 0.215, 0.15, 0.17, 0.14][v] * a.pace;
    let tap = pulse(
        t,
        peak - attack,
        peak,
        peak + [0.19, 0.16, 0.135, 0.255, 0.165][v],
    );
    let second = if v == 2 {
        pulse(t, 0.502, 0.645, 0.785)
    } else {
        0.
    };
    let reach = tap + 0.93 * second;
    let weight = smooth(t / 0.25) * smooth((1. - t) / 0.31);
    let push = pulse(t, 0.11, peak - 0.032, 0.875) + 0.23 * second;
    let load = pulse(t, 0., 0.147, 0.36);
    let down = ((53. - aim[1]) / 34.).clamp(0., 1.);
    let chest = Vec3::new(
        0.019 * weight,
        -0.021 * load - 0.011 * down * weight,
        0.028 * push - 0.014 * load,
    );
    // Keep the hind prints under the pelvis. Pass the shift through the
    // ribs to the far shoulder before freeing the near foreleg.
    for (j, k) in [
        (12, 0.23),
        (13, 0.53),
        (14, 0.86),
        (15, 1.),
        (16, 1.),
        (17, 1.),
        (22, 1.),
        (23, 1.),
        (55, 0.9),
        (56, 0.86),
    ] {
        put(m, j, Mat4::from_translation(chest * k) * mat(m, j));
    }
    sight(m, aim, 0.92);
    m[919] = 0.91;
    gait::place(m, short, "swat", t, 0., a);
    let (sn, cs) = m[912].sin_cos();
    let (st, ct) = m[913].sin_cos();
    let right = Vec3::new(sn, 0., cs);
    let up = Vec3::new(cs * st, ct, -sn * st);
    let pad = gait::pads(short)[3].1;
    let wrist = gait::carpus(short, pad.x);
    let elbow = Vec3::new(
        -0.066,
        if short { 0.208 } else { 0.184 },
        if short { 0.346 } else { 0.305 },
    );
    let root = Vec3::new(-0.068, 0.34, 0.342);
    let raised = smooth((t - 0.066) / 0.277) * smooth((0.968 - t) / 0.25);
    let sweep = pulse(t, peak, peak + 0.122, 0.86);
    let arc = pulse(t, peak - 0.235, peak - 0.087, peak);
    let x = 22.2 + raised * ([10., 14., 11., 8., 12.][v] + 1.6 * a.side - 4.1 * sweep);
    let y = 0.99
        + raised
            * ([22., 20., 21., 23., 17.][v] - 5.5 * down + arc * [6., 2., 4., 8., -2.][v]
                - 3.4 * sweep);
    let aim_x = aim[0].clamp(33., 61.);
    let aim_y = aim[1].clamp(24., 58.);
    let x = x + (aim_x - x + 2.) * reach;
    let aim_y = aim_y - 1.6;
    let y = y + (aim_y - y) * reach;
    // Curl inward, briefly open over the target, then gather underneath
    // along a lower arc. The wrist follows the pad, never a second elbow.
    let flex = raised * (0.64 + 0.28 * sweep) - reach * (0.82 + 0.15 * down);
    let hand = Mat4::from_rotation_y(raised * (0.12 - 0.32 * sweep)) * Mat4::from_rotation_x(flex);
    let mut paw = Vec3::new(-0.065 - 0.024 * raised, 0., 0.);
    paw.z = ((x + 12. + 0.5 * m[921]) / 112. - right.dot(paw)) / cs;
    paw.y = (m[920] + y / 112. - up.dot(paw)) / ct;
    let mut hinge = paw + hand.transform_vector3(wrist - pad);
    let shoulder = mat(m, 23).transform_point3(root) - Vec3::Z * (0.037 * reach);
    let upper = root.distance(elbow);
    let lower = elbow.distance(wrist);
    // A close pointer must not reverse the elbow when the wrist
    // passes the shoulder line. Leave room for a visible forearm.
    hinge.z = hinge.z.max(shoulder.z + 0.065 * raised);
    let d = hinge - shoulder;
    hinge = shoulder + d.clamp_length_max(upper + lower + 0.028);
    let (base, mid) = gait::joint(shoulder, hinge, upper, lower, 1.);
    put(m, 23, gait::locomotion::link(root, elbow, base, mid));
    let radius = gait::locomotion::link(elbow, wrist, mid, hinge);
    put(m, 24, radius);
    if short {
        put(m, 25, radius);
    }
    let end = Mat4::from_translation(hinge) * hand * Mat4::from_translation(-wrist);
    for j in if short { 26 } else { 25 }..=27 {
        put(m, j, end);
    }
}

// The cat first folds its legs under the chest, pauses to look around,
// rolls onto a flank and only then rests the head. Reverse to wake.
pub fn nest(m: &mut [f32], poses: &[f32], count: usize, t: f32) {
    let mut prone = [0.; 928];
    let lie = smooth(t / 0.435);
    blend::sample(&mut prone, poses, count, lie * (count - 1) as f32);
    let roll = smooth((t - 0.505) / 0.414);
    if t >= 0.945 {
        return;
    }
    for j in 0..57 {
        let w = match j {
            55 | 56 => smooth((t - 0.557) / 0.388),
            50..=54 => smooth((t - 0.49) / 0.42),
            _ => roll,
        };
        transition_joint(&prone, m, j, w);
    }
    for i in 912..928 {
        m[i] = prone[i] + roll * (m[i] - prone[i]);
    }
}

// Short lag of the pelvis relative to the grip. Integrate the pendulum
// in small steps and reset the velocity between separate pickups.
#[derive(Default)]
pub struct Carry {
    last: Option<f32>,
    angle: f32,
    velocity: f32,
}
impl Carry {
    pub fn follow(&mut self, x: Option<f32>, scale: f32, dt: f32) {
        let (Some(next), Some(prev)) = (x, self.last) else {
            *self = Self {
                last: x,
                ..Default::default()
            };
            return;
        };
        self.last = x;
        let dt = dt.clamp(0.001, 0.06);
        let target = (-(next - prev) * scale / (dt * 2000.)).clamp(-0.31, 0.31);
        let steps = (dt * 120.).ceil() as u32;
        let h = dt / steps as f32;
        for _ in 0..steps {
            self.velocity += (147. * (target - self.angle) - 14. * self.velocity) * h;
            self.angle += self.velocity * h;
        }
    }
    pub fn apply(&self, m: &mut [f32], clip: &str, t: f32, short: bool) {
        let load = if clip == "lift" { smooth(t) } else { 1. };
        let anchor = mat(m, 15).transform_point3(Vec3::new(0., 0.491, 0.316));
        let withers = mat(m, 15).transform_point3(Vec3::new(0., 0.401, 0.322));
        let poll = mat(m, 55).transform_point3(if short {
            Vec3::new(0.002, 0.518, 0.458)
        } else {
            Vec3::new(0.018, 0.503, 0.407)
        });
        let axis = poll - withers;
        let offset = (axis.clamp_length_max(if short { 0.123 } else { 0.113 }) - axis) * load;
        let theta = load * (self.angle + 0.013 * (m[937] * 3.1).sin());
        for j in 0..57 {
            let (share, head) = match j {
                55 => (0.12, 1.),
                56 => (0.45, 0.58),
                50..=54 => (1.18, 0.),
                _ => (1., 0.),
            };
            let transform = Mat4::from_translation(anchor + head * offset)
                * Mat4::from_rotation_x(-theta * share)
                * Mat4::from_translation(-anchor);
            put(m, j, transform * mat(m, j));
        }
    }
}

// On release, turn both palms down, open the elbows at slightly different
// times and reach under the chest. Land takes over at the first contact.
pub(super) fn brace(m: &mut [f32], short: bool, t: f32) {
    let link = gait::locomotion::link;
    for (j, sign) in [(17, 1.), (23, -1.)] {
        let root = Vec3::new(sign * 0.068, 0.34, 0.342);
        let elbow = Vec3::new(
            sign * 0.066,
            if short { 0.208 } else { 0.184 },
            if short { 0.346 } else { 0.305 },
        );
        let wrist = gait::carpus(short, sign * 0.061);
        let base = mat(m, j).transform_point3(root);
        let open = smooth((t - 0.12 + sign * 0.065) / 0.69);
        let d = Vec3::new(
            sign * 0.02,
            -0.162 - open * 0.104,
            0.094 - 0.052 * open + sign * 0.019,
        );
        let hinge = base + d;
        let (top, mid) = gait::joint(base, hinge, root.distance(elbow), elbow.distance(wrist), 1.);
        put(m, j, link(root, elbow, top, mid));
        let lower = link(elbow, wrist, mid, hinge);
        put(m, j + 1, lower);
        if short {
            put(m, j + 2, lower);
        }
        let hand = Mat4::from_translation(hinge)
            * Mat4::from_rotation_x(0.69 * (1. - open))
            * Mat4::from_translation(-wrist);
        for k in j + if short { 3 } else { 2 }..=j + 4 {
            put(m, k, hand);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inertia_follows_the_hand_at_all_frame_rates_and_resets() {
        let mut peaks = vec![];
        for hz in [30, 60, 120] {
            let mut c = Carry::default();
            let dt = 1. / hz as f32;
            for i in 0..=hz / 3 {
                c.follow(Some(480. * dt * i as f32), 1., dt);
            }
            assert!((-0.32..-0.18).contains(&c.angle));
            peaks.push(c.angle);
            for _ in 0..hz {
                c.follow(Some(160.), 1., dt);
            }
            assert!(c.angle.abs() < 0.002);
            c.follow(None, 1., dt);
            c.follow(Some(1700.), 1., dt);
            assert_eq!(c.angle, 0.);
        }
        assert!((peaks[0] - peaks[2]).abs() < 0.015);
    }

    #[test]
    fn planted_and_swinging_forelegs_stay_attached() {
        for short in [false, true] {
            for variant in 0..5 {
                for target in [[29., 29.], [47., 40.], [55., 59.], [33., 56.], [65., 37.]] {
                    let mut last = None::<Vec3>;
                    for k in 0..=120 {
                        let mut m = [0.; 944];
                        for j in 0..57 {
                            put(&mut m, j, Mat4::IDENTITY);
                        }
                        m[912] = 0.29;
                        m[920] = 0.007;
                        let mut rng = fastrand::Rng::with_seed(4124 + variant as u64);
                        let a = Accent::sample(&mut rng, 0.79);
                        bat(&mut m, short, k as f32 / 120., variant, target, a);
                        let elbow = Vec3::new(
                            -0.066,
                            if short { 0.208 } else { 0.184 },
                            if short { 0.346 } else { 0.305 },
                        );
                        let wrist = gait::carpus(short, gait::pads(short)[3].1.x);
                        let fore = mat(&m, 24);
                        let carpus = mat(&m, if short { 26 } else { 25 }).transform_point3(wrist);
                        assert!(
                            mat(&m, 23)
                                .transform_point3(elbow)
                                .distance(fore.transform_point3(elbow))
                                < 0.0001
                        );
                        assert!(carpus.distance(fore.transform_point3(wrist)) < 0.0001);
                        if let Some(p) = last {
                            assert!(p.distance(carpus) < 0.065);
                        }
                        last = Some(carpus);
                        let (j, p) = gait::pads(short)[2];
                        assert!(
                            (mat(&m, j).transform_point3(p).y - m[920] - 1.77 / 112.).abs() < 1e-5
                        );
                    }
                }
            }
        }
    }
}
