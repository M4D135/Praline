// The ginger shorthair has its own shoulder weights and cervical profile.
// All dimensions are in bind space except screen travel, in desktop points.
use super::{
    carpus, contact_phase, fore_duty, fore_origin, mat, pads, put, shift, smooth, Mat4, Vec3, PI,
    TAU,
};
use crate::limbs::blend::Blend;
use glam::Quat;

fn moving(clip: &str) -> bool {
    matches!(clip, "walk" | "stalk" | "run" | "sprint")
}

pub(super) fn balance(m: &mut [f32], clip: &str, t: f32) {
    let fast = matches!(clip, "run" | "sprint");
    let low = clip == "stalk";
    let p = TAU * t;
    let withers = Vec3::new(0., 0.401, 0.322);
    let bind = Vec3::new(0.002, 0.518, 0.458);
    let base = mat(m, 15).transform_point3(withers);
    // Counter the pitching trunk with the cervical chain. The walking head
    // rises twice per cycle, a little later than the withers. Lateral motion
    // only repeats once. Keep the neck length fixed as the pitch changes.
    let rise = if fast {
        0.418 + 0.009 * (p - 2.46).cos() + 0.36 * (base.y - 0.37)
    } else if low {
        0.352 + 0.004 * (2. * p - 0.81).cos()
    } else {
        0.435 + 0.009 * (2. * p - 0.92).cos()
    };
    let length = if fast { 0.162 } else { 0.153 };
    let dy = (rise - base.y).clamp(-0.094, 0.115);
    let axis = Quat::from_rotation_y(0.052 * (p - 0.56).sin());
    let poll = base + axis * Vec3::new(0., dy, (length * length - dy * dy).sqrt());
    let nod = if fast {
        0.018 * (p - 1.6).cos()
    } else {
        0.023 * (2. * p - 1.).cos()
    };
    let q = Quat::from_rotation_z(0.026 * (p - 0.72).sin())
        * Quat::from_rotation_x(nod)
        * Quat::from_mat4(&mat(m, 55)).normalize();
    put(m, 55, Mat4::from_rotation_translation(q, poll - q * bind));
    // The cervical rings rotate about the dorsal contour. Following only
    // the poll would make the skin double back at peak spinal flexion.
    let back = Vec3::new(0., 0.493, 0.206);
    let occiput = Vec3::new(0., 0.564, 0.352);
    let start = mat(m, 13).transform_point3(back);
    let end = mat(m, 55).transform_point3(occiput);
    let rotation = Quat::from_rotation_arc((occiput - back).normalize(), (end - start).normalize());
    let top = Vec3::new(0., 0.514, 0.265);
    let target = start.lerp(end, 0.392) + Vec3::Y * 0.004;
    put(
        m,
        56,
        Mat4::from_rotation_translation(rotation, target - rotation * top),
    );
}

pub(super) struct Foreleg {
    pub travel: f32,
    pub lift: f32,
    pub outward: f32,
    pub curl: f32,
    pub shoulder: Vec3,
}

impl Foreleg {
    pub fn new(t: f32, i: usize, fast: bool, low: bool, span: f32, swing: f32) -> Self {
        let u = contact_phase(t, i, fast);
        let sign = if i == 3 { -1. } else { 1. };
        let (sin, cos) = (PI * swing).sin_cos();
        let fold = sin * sin;
        // Extension starts at the carpus. Roll the digits forward only after
        // the elbow passes beneath the shoulder, then flatten them to land.
        let reach = smooth((swing - 0.45) / 0.31) * smooth((1. - swing) / 0.24);
        let (travel, lift, curl) = if fast {
            (
                -fold * (0.031 - 0.039 * cos) + 0.047 * reach,
                1.4 * fold + 2.65 * reach,
                fold * (1.3 + 0.97 * cos) * smooth((1. - swing) / 0.39) - 0.51 * reach,
            )
        } else {
            // Soften peak recovery speed without changing the support
            // trajectory or the velocity at either end of the swing.
            let quintic = swing.powi(3) * (10. + swing * (6. * swing - 15.));
            (
                0.76 * (smooth(swing) - quintic) - 0.014 * fold,
                fold * if low { 0.6 } else { 1.1 },
                fold * (1.11 + 0.45 * cos) * smooth((1. - swing) / 0.27),
            )
        };
        // Protract the blade before the toes clear the floor. A separate
        // clock keeps it from racing ahead with the swinging foot.
        let (end, amplitude) = if fast {
            (0.34, 7.4)
        } else if low {
            (0.665, 5.9)
        } else {
            (0.594, 7.1)
        };
        let a = (u + if fast { 0.07 } else { 0.037 }).fract();
        let f = if a < end {
            a / end
        } else {
            (1. - a) / (1. - end)
        };
        let scale = (span / if fast { 133. } else { 56. }).clamp(0.3, 1.08);
        let glide = amplitude * (PI * f).cos() * scale;
        let time = u / if fast { 0.21 } else { 0.36 };
        let load = (PI * time.min(1.)).sin().powi(2);
        let push = smooth((u - 0.34) / 0.28) * smooth((1. - u) / 0.32);
        let extension = if fast {
            0.009
        } else if low {
            0.004
        } else {
            0.023 - 0.019 * push
        };
        let advance = if fast {
            0.006 - 0.014 * reach
        } else {
            0.018 - 0.017 * push
        };
        Self {
            travel: travel * span,
            lift,
            curl,
            outward: sign * fold * if fast { 0.016 } else { 0.009 },
            shoulder: Vec3::new(
                sign * (0.008 * fold - 0.003 * load),
                extension + 0.007 * fold - 0.009 * load,
                advance + glide / 112.,
            ),
        }
    }
}

#[derive(Default)]
pub struct Transfer {
    connected: bool,
    offset: f32,
    planted: Option<Print>,
    recovery: Option<(usize, f32)>,
}

struct Print {
    i: usize,
    bias: f32,
    release: f32,
    fade: f32,
}

impl Transfer {
    pub fn phase(&self, t: f32) -> f32 {
        if self.offset == 0. {
            t
        } else {
            (t + self.offset).rem_euclid(1.)
        }
    }

    pub fn begin(&mut self, blend: &mut Blend, from: &str, to: &str, dt: f32, stride: f32) {
        *self = Self::default();
        if from.is_empty() || dt > 0.15 || !(moving(from) || moving(to)) {
            return;
        }
        let grounded = |s| {
            moving(s)
                || matches!(
                    s,
                    "idle"
                        | "look"
                        | "sniff"
                        | "nuzzle"
                        | "focus"
                        | "turn"
                        | "arch"
                        | "land"
                        | "rub"
                        | "eager"
                )
        };
        self.connected = grounded(from) && grounded(to) && to != "land";
        if !self.connected {
            return;
        }
        let fast = matches!(to, "run" | "sprint");
        blend.extend(if fast && from == "stalk" {
            // Uncoil from a crouch over the first part of the bound.
            0.235
        } else if fast {
            0.165
        } else if to == "stalk" {
            0.29
        } else {
            0.22
        });
        if !moving(to) || stride <= 0. {
            return;
        }
        // Choose the new gait's phase by matching a *loaded* paw. Phase
        // zero of a gallop and phase zero of a walk load opposite sides.
        let source = blend.start_pose();
        let (sn, cs) = source[912].sin_cos();
        if cs < 0.75 {
            return;
        }
        let (st, ct) = source[913].sin_cos();
        let duty = fore_duty(fast, to == "stalk");
        for i in [2, 3] {
            let (j, pad) = pads(true)[i];
            let p = mat(source, j).transform_point3(pad);
            let height = Vec3::new(cs * st, ct, -sn * st).dot(p) - source[920];
            if height > 0.021 {
                continue;
            }
            let origin = (sn * p.x + cs * p.z) * 112. - 0.5 * source[921];
            let neutral = fore_origin(i == 3);
            let u = (0.5 * duty + (neutral + 12. - origin) / stride).clamp(0.01, duty - 0.042);
            self.offset = u - contact_phase(0., i, fast);
            let bias = origin - (neutral + 12. + (0.5 * duty - u) * stride);
            self.planted = Some(Print {
                i,
                bias,
                release: duty - u,
                fade: 0.69 * (1. - duty),
            });
            if !fast {
                // A trailing foreleg needs clearance when slowing down.
                // Crossfading two flat feet would sweep the toes through
                // the floor, especially on the first step out of a run.
                let free = 5 - i;
                let (joint, sole) = pads(true)[free];
                let other = mat(source, joint).transform_point3(sole);
                let lag = (p.z - other.z) * 112.;
                let flat = smooth(
                    (0.07 - Vec3::new(cs * st, ct, -sn * st).dot(other) + source[920]) / 0.047,
                );
                let amount = flat * (0.32 + 0.68 * smooth((lag - 8.) / 19.)) * smooth(stride / 48.);
                self.recovery = Some((free, amount));
            }
            break;
        }
    }

    pub fn apply(&mut self, blend: &Blend, m: &mut [f32], travel: f32, f: f32) {
        if !self.connected {
            return blend.apply(m);
        }
        let (sn, cs) = m[912].sin_cos();
        if self
            .planted
            .as_ref()
            .is_some_and(|p| travel >= p.release + p.fade || cs < 0.75)
        {
            self.planted = None;
        }
        // Keep the new footprint before mixing joint rotations. The gait
        // itself already accounts for the distance travelled during swing.
        let print = self.planted.as_ref().map(|p| {
            let (j, pad) = pads(true)[p.i];
            let weight = smooth(1. - (travel - p.release) / p.fade);
            let bias = p.bias * weight / (112. * cs);
            (j, pad, mat(m, j).transform_point3(pad), bias)
        });
        blend.apply(m);
        if f == 1. && print.is_none() {
            self.connected = false;
            return;
        }
        if let Some((j, pad, target, bias)) = print {
            let error = target - mat(m, j).transform_point3(pad);
            let dz = error.z + sn * error.x / cs + bias;
            let d = Vec3::new(0., sn * m[913].tan(), 1.) * dz;
            for k in j..=j + 1 {
                shift(m, k, d);
            }
        }
        if let Some((i, amount)) = self.recovery {
            let (j, pad) = pads(true)[i];
            let pivot = mat(m, j).transform_point3(pad);
            let arc = amount * 4. * f * (1. - f);
            let lift = Vec3::new(0., 0.062, 0.071 * (1. - 2. * f)) * arc;
            let turn = Mat4::from_translation(pivot + lift)
                * Mat4::from_rotation_x(arc * 0.84)
                * Mat4::from_translation(-pivot);
            for k in j..=j + 1 {
                put(m, k, turn * mat(m, k));
            }
        }
        for (j, pad) in pads(true).into_iter().skip(2) {
            reconnect(m, j, pad);
        }
    }
}

// Keep even sub-degree rotations near the bind direction. Rounding
// those to identity can leave a measurable gap at the wrist.
pub(super) fn link(a: Vec3, b: Vec3, c: Vec3, d: Vec3) -> Mat4 {
    let source = (b - a).normalize();
    let target = (d - c).normalize();
    let w = 1. + source.dot(target);
    if w < 1e-5 {
        return super::map(a, b, c, d);
    }
    let cross = source.cross(target);
    let q = Quat::from_xyzw(cross.x, cross.y, cross.z, w).normalize();
    Mat4::from_rotation_translation(q, c - q * a)
}

// Blending rigid world-space matrices around different pivots can still
// separate the elbow and wrist. Close both links about the planted hand.
fn reconnect(m: &mut [f32], j: usize, pad: Vec3) {
    let sign = pad.x.signum();
    let root = Vec3::new(sign * 0.068, 0.34, 0.342);
    let elbow = Vec3::new(sign * 0.066, 0.208, 0.346);
    let wrist = carpus(true, pad.x);
    let a = root.distance(elbow);
    let b = elbow.distance(wrist);
    let top = mat(m, j - 3).transform_point3(root);
    let hand = mat(m, j).transform_point3(wrist);
    let axis = (hand - top).normalize_or(-Vec3::Y);
    let d = hand
        .distance(top)
        .clamp((a - b).abs() + 0.001, (a + b) * 0.992);
    let shoulder = hand - axis * d;
    let h = (a * a + d * d - b * b) / (2. * d);
    let side = Vec3::X.cross(axis).normalize_or(-Vec3::Z);
    let hinge = shoulder + axis * h + side * (a * a - h * h).max(0.).sqrt();
    put(m, j - 3, link(root, elbow, shoulder, hinge));
    let forearm = link(elbow, wrist, hinge, hand);
    put(m, j - 2, forearm);
    put(m, j - 1, forearm);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::limbs::{gait, Accent};

    fn pose(clip: &str, phase: f32, span: f32) -> [f32; 944] {
        let mut m = [0.; 944];
        for i in 0..57 {
            put(&mut m, i, Mat4::IDENTITY);
        }
        m[912] = 0.29;
        m[913] = 0.06;
        m[914] = -0.875;
        gait::posture(&mut m, clip, phase);
        gait::place_profile(&mut m, true, clip, phase, span, Accent::default(), true);
        m
    }

    fn print(m: &[f32], i: usize) -> f32 {
        let (j, pad) = pads(true)[i];
        let p = mat(m, j).transform_point3(pad);
        112. * (m[912].sin() * p.x + m[912].cos() * p.z) - m[921] * 0.5
    }

    fn check_arms(m: &[f32]) {
        for (j, pad) in pads(true).into_iter().skip(2) {
            let elbow = Vec3::new(pad.x.signum() * 0.066, 0.208, 0.346);
            let wrist = carpus(true, pad.x);
            let at = |i, p| mat(m, i).transform_point3(p);
            assert!(at(j - 3, elbow).distance(at(j - 2, elbow)) < 0.00001);
            assert!(at(j - 1, wrist).distance(at(j, wrist)) < 0.00001);
            assert!(mat(m, j - 2).abs_diff_eq(mat(m, j - 1), 0.00001));
        }
    }

    #[test]
    fn loaded_print_survives_acceleration_braking_and_interruptions() {
        for hz in [30_f32, 60., 120.] {
            let dt = 1. / hz;
            let mut last = pose("idle", 0., 0.);
            let mut blend = Blend::default();
            let mut transfer = Transfer::default();
            let mut from = "idle";
            let mut anchors = 0;
            for (to, span, duration) in [
                ("walk", 58., 0.74),
                ("run", 133., 0.52),
                ("walk", 58., 0.76),
                ("stalk", 45., 0.13),
                ("sprint", 143., 0.45),
                ("idle", 0., 0.35),
            ] {
                blend.begin(&last, from, to);
                transfer.begin(&mut blend, from, to, dt, span);
                let anchor = transfer
                    .planted
                    .as_ref()
                    .map(|p| (p.i, print(&last, p.i), p.release));
                anchors += usize::from(anchor.is_some());
                let frames = (duration * hz).round() as usize;
                for k in 0..=frames {
                    let travel =
                        smooth(k as f32 / frames as f32) * if duration < 0.2 { 0.09 } else { 1. };
                    let phase = transfer.phase(travel);
                    let f = blend.advance(&last, dt);
                    let mut m = pose(to, phase, span);
                    transfer.apply(&blend, &mut m, travel, f);
                    check_arms(&m);
                    if let Some((i, origin, release)) = anchor {
                        if travel < release {
                            let slip = print(&m, i) + span * travel - origin;
                            assert!(slip.abs() < 0.001, "{hz} Hz {from} -> {to} {k} slip {slip}");
                        }
                    }
                    last = m;
                }
                from = to;
            }
            assert!(anchors >= 4);
        }
    }

    #[test]
    fn cervical_span_and_fold_remain_continuous_across_strides() {
        for (clip, stride) in [
            ("walk", 64.),
            ("stalk", 51.),
            ("run", 149.),
            ("sprint", 158.),
        ] {
            let fast = matches!(clip, "run" | "sprint");
            let first = pose(clip, 0., stride);
            let mut previous = first;
            for k in 1..=480 {
                let t = k as f32 / 480.;
                let m = pose(clip, t, stride);
                let withers = mat(&m, 15).transform_point3(Vec3::new(0., 0.401, 0.322));
                let poll = mat(&m, 55).transform_point3(Vec3::new(0.002, 0.518, 0.458));
                let expected = if fast { 0.162 } else { 0.153 };
                assert!((withers.distance(poll) - expected).abs() < 0.00001);
                check_arms(&m);
                for i in [2, 3] {
                    let u = contact_phase(t, i, fast);
                    let step = print(&m, i) - print(&previous, i);
                    if u >= 1. / 480. && u <= fore_duty(fast, clip == "stalk") {
                        assert!((step + stride / 480.).abs() < 0.001);
                    }
                    let (j, pad) = pads(true)[i];
                    let v =
                        mat(&m, j).transform_point3(pad) - mat(&previous, j).transform_point3(pad);
                    assert!(v.length() < 0.007, "{clip} {k} {v:?}");
                }
                previous = m;
            }
            for j in [15, 17, 18, 20, 23, 24, 26, 55, 56] {
                assert!(mat(&first, j).abs_diff_eq(mat(&previous, j), 0.00001));
            }
        }
    }
}
