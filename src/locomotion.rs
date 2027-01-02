// Support and recovery on the two FERRO armatures.
// All dimensions are in bind space except screen travel, in desktop points.
use super::{
    carpus, contact_phase, fore_duty, fore_origin, mat, pads, put, shift, smooth, Mat4, Vec3, PI,
    TAU,
};
use crate::limbs::blend::Blend;
use glam::Quat;

// Dimensionless deviations from the armature used by the Blender exporter.
// Read once when selecting a cat. The step clock still follows actual travel.
#[derive(Clone, Copy, Default)]
pub struct Form {
    pub intent: super::Intent,
    neck: f32,
    chest: f32,
    legs: f32,
}
impl Form {
    pub fn for_cat(id: &str) -> Self {
        let Some(row) = include_str!("../Morphology.tsv")
            .lines()
            .find(|line| line.split_once('\t').is_some_and(|(key, _)| key == id))
        else {
            return Self::default();
        };
        let delta = |i| {
            let value = row
                .split_whitespace()
                .nth(i)
                .and_then(|n| n.parse::<f32>().ok());
            (value.unwrap_or(1.) - 1.).clamp(-0.4, 0.3)
        };
        Self {
            intent: Default::default(),
            neck: delta(6),
            chest: delta(7),
            legs: delta(9),
        }
    }
    pub(super) fn height(self) -> f32 {
        0.028 * self.legs - 0.012 * self.chest
    }
}

fn moving(clip: &str) -> bool {
    matches!(clip, "walk" | "stalk" | "run" | "sprint")
}

pub(super) fn balance(m: &mut [f32], clip: &str, t: f32, form: Form) {
    let short = m[914] < 0.;
    let fast = matches!(clip, "run" | "sprint");
    let low = clip == "stalk";
    let p = TAU * t;
    let intent = if clip == "walk" {
        form.intent
    } else {
        super::Intent::Roam
    };
    let [_, _, _, _, _, chest, head, pitch] = intent.parameters();
    let clock = m[937];
    // An investigatory sweep spans multiple steps. It must not be
    // phase-locked to either paw or reset at the stride boundary.
    let (scan, dip) = match intent {
        super::Intent::Inspect => (-0.19 * (clock * 2.9).sin(), 0.022 * (clock * 4.3).sin()),
        super::Intent::Withdraw => (-0.44 * (0.5 + 0.5 * (clock * 3.1).cos()), 0.),
        super::Intent::Greet => (
            -0.17 + 0.06 * (clock * 3.7).sin(),
            0.008 * (clock * 3.5).sin(),
        ),
        _ => (0., 0.),
    };
    for (j, w) in [
        (12, 0.22),
        (13, 0.46),
        (14, 0.82),
        (15, 1.),
        (16, 1.),
        (22, 1.),
        (48, 0.46),
        (49, 0.46),
    ] {
        shift(m, j, Vec3::Y * chest * w);
    }
    let withers = Vec3::new(0., 0.401, 0.322);
    let bind = if short {
        Vec3::new(0.002, 0.518, 0.458)
    } else {
        Vec3::new(0.018, 0.503, 0.407)
    };
    let base = mat(m, 15).transform_point3(withers);
    // Counter the pitching trunk with the cervical chain. The walking head
    // rises twice per cycle, a little later than the withers. Lateral motion
    // only repeats once. Keep the neck length fixed as the pitch changes.
    let rise = if fast {
        0.352 + 0.032 * (p - 3.2).cos() + 0.65 * (base.y - 0.37)
    } else if low {
        0.307 + 0.004 * (2. * p - 0.81).cos()
    } else {
        0.405 + 0.006 * (2. * p - 0.92).cos()
    };
    let rise = rise + head + dip + form.height() + if short { 0. } else { 0.009 };
    let length =
        (if fast { 0.162 } else { 0.153 }) + 0.044 * form.neck - if short { 0. } else { 0.012 };
    let dy = (rise - base.y).clamp(-0.094, 0.115);
    let axis = Quat::from_rotation_y(0.052 * (p - 0.56).sin() + 0.37 * scan);
    let poll = base + axis * Vec3::new(0., dy, (length * length - dy * dy).sqrt());
    let nod = if fast {
        0.044 * (p - 0.27).cos()
    } else {
        0.023 * (2. * p - 1.).cos()
    };
    let q = Quat::from_rotation_z(0.026 * (p - 0.72).sin())
        * Quat::from_rotation_y(0.024 * (p - 0.83).sin() + scan)
        * Quat::from_rotation_x(nod + pitch + if low { 0.057 } else { 0.019 })
        * Quat::from_mat4(&mat(m, 55)).normalize();
    put(m, 55, Mat4::from_rotation_translation(q, poll - q * bind));
    // The cervical rings rotate about the dorsal contour. Following only
    // the poll would make the skin double back at peak spinal flexion.
    let back = Vec3::new(0., 0.493, 0.206);
    let occiput = if short {
        Vec3::new(0., 0.564, 0.352)
    } else {
        Vec3::new(0., 0.543, 0.309)
    };
    let start = mat(m, 13).transform_point3(back);
    let end = mat(m, 55).transform_point3(occiput);
    let rotation = Quat::from_rotation_arc((occiput - back).normalize(), (end - start).normalize());
    let top = back.lerp(occiput, 0.392);
    let arch = 0.001 + 0.016 * (start.y - end.y).max(0.);
    let target = start.lerp(end, 0.392) + Vec3::Y * arch;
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
    pub fn new(t: f32, i: usize, fast: bool, low: bool, span: f32, swing: f32, form: Form) -> Self {
        let u = contact_phase(t, i, fast);
        let sign = if i == 3 { -1. } else { 1. };
        let (sin, cos) = (PI * swing).sin_cos();
        let fold = sin * sin;
        // Extension starts at the carpus. Roll the digits forward only after
        // the elbow passes beneath the shoulder, then flatten them to land.
        // The leading carpus opens a little later than the trailing one.
        // This leaves a shared interval of extension in the second flight.
        let reach = smooth((swing - 0.44) / 0.31)
            * smooth((1. - swing) / if i == 3 { 0.219 } else { 0.28 });
        let (travel, lift, curl) = if fast {
            (
                -fold * (0.031 - 0.039 * cos) + 0.046 * reach,
                1.65 * fold + 5.15 * reach,
                fold * (1.3 + 0.97 * cos) * smooth((1. - swing) / 0.39) - 0.304 * reach,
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
            (form.intent.parameters()[2] - 0.041, 6.8)
        };
        let a = (u + if fast { 0.07 } else { 0.037 }).fract();
        let f = if a < end {
            a / end
        } else {
            (1. - a) / (1. - end)
        };
        let scale = (span / if fast { 133. } else { 56. }).clamp(0.3, 1.08);
        let glide = amplitude * (PI * f).cos() * scale * (1. + 0.42 * form.legs);
        let time = u / if fast { 0.21 } else { 0.36 };
        let load = (PI * time.min(1.)).sin().powi(2);
        let push = smooth((u - 0.34) / 0.28) * smooth((1. - u) / 0.32);
        let extension = if fast {
            0.009
        } else if low {
            0.004
        } else {
            0.019 - 0.016 * push
        };
        let advance = if fast {
            0.006 - 0.057 * reach
        } else {
            0.012 - 0.015 * push
        };
        Self {
            travel: travel * span,
            lift: lift * (1. + form.legs),
            curl: curl * (1. + 0.34 * form.legs),
            outward: sign * fold * if fast { 0.016 } else { 0.009 },
            shoulder: Vec3::new(
                sign * (0.008 * fold - 0.003 * load),
                extension + 0.007 * fold - 0.008 * load + form.height(),
                advance + glide / 112.,
            ),
        }
    }
}

#[derive(Default)]
pub struct Transfer {
    connected: bool,
    long: bool,
    first_step: Option<usize>,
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

    pub fn begin(
        &mut self,
        blend: &mut Blend,
        from: &str,
        to: &str,
        dt: f32,
        stride: f32,
        intent: super::Intent,
    ) {
        *self = Self::default();
        if from.is_empty() || dt > 0.15 || !(moving(from) || moving(to)) {
            return;
        }
        self.long = blend.start_pose()[914] > 0.;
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
        if moving(from) && matches!(to, "idle" | "look" | "focus" | "sniff") {
            let priority = |i: usize| {
                let (j, pad) = pads(!self.long)[i];
                let p = mat(blend.start_pose(), j).transform_point3(pad);
                // Swinging foot first, otherwise bring the trailing foot forward.
                3. * p.y - p.z
            };
            self.first_step = Some(if priority(2) >= priority(3) { 2 } else { 3 });
            blend.extend(0.33);
        }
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
        let duty = if to == "walk" {
            intent.parameters()[2]
        } else {
            fore_duty(fast, to == "stalk")
        };
        for i in [2, 3] {
            let (j, pad) = pads(!self.long)[i];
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
                let (joint, sole) = pads(!self.long)[free];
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
            let (j, pad) = pads(!self.long)[p.i];
            let weight = smooth(1. - (travel - p.release) / p.fade);
            let bias = p.bias * weight / (112. * cs);
            (j, pad, mat(m, j).transform_point3(pad), bias)
        });
        let steps = self.first_step.map(|first| {
            [first, 5 - first].map(|i| {
                let (j, pad) = pads(!self.long)[i];
                let start = mat(blend.start_pose(), j);
                let end = mat(m, j);
                let a = start.transform_point3(pad);
                let b = end.transform_point3(pad);
                let u = blend.progress();
                // Each pad gets its own support interval. A paw still in
                // flight at the cut can start lowering immediately.
                let airborne = smooth((a.y - b.y - 0.014) / 0.05);
                let delay = if i == first {
                    0.
                } else {
                    0.48 * (1. - airborne)
                };
                let phase = if i == first {
                    u / 0.55
                } else {
                    (u - delay) / (1. - delay)
                };
                let f = smooth(phase);
                let lift = smooth(((a.z - b.z).abs() - 0.009) / 0.056)
                    * (1. - airborne)
                    * 4.
                    * f
                    * (1. - f);
                let pos = a.lerp(b, f) + Vec3::Y * 0.042 * lift;
                let q = Quat::from_rotation_x(0.49 * lift)
                    * Quat::from_mat4(&start)
                        .normalize()
                        .slerp(Quat::from_mat4(&end).normalize(), f);
                (j, Mat4::from_rotation_translation(q, pos - q * pad))
            })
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
            for k in hand_bones(j, self.long) {
                shift(m, k, d);
            }
        }
        if let Some((i, amount)) = self.recovery {
            let (j, pad) = pads(!self.long)[i];
            let pivot = mat(m, j).transform_point3(pad);
            let arc = amount * 4. * f * (1. - f);
            let lift = Vec3::new(0., 0.062, 0.071 * (1. - 2. * f)) * arc;
            let turn = Mat4::from_translation(pivot + lift)
                * Mat4::from_rotation_x(arc * 0.84)
                * Mat4::from_translation(-pivot);
            for k in hand_bones(j, self.long) {
                put(m, k, turn * mat(m, k));
            }
        }
        if let Some(steps) = steps {
            for (j, hand) in steps {
                for k in hand_bones(j, self.long) {
                    put(m, k, hand);
                }
            }
        }
        for (j, pad) in pads(!self.long).into_iter().skip(2) {
            reconnect(m, j, pad, !self.long);
        }
    }
}

// Keep even sub-degree rotations near the bind direction. Rounding
// those to identity can leave a measurable gap at the wrist.
pub(crate) fn link(a: Vec3, b: Vec3, c: Vec3, d: Vec3) -> Mat4 {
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
fn reconnect(m: &mut [f32], j: usize, pad: Vec3, short: bool) {
    let upper = j - if short { 3 } else { 4 };
    let sign = pad.x.signum();
    let root = Vec3::new(sign * 0.068, 0.34, 0.342);
    let elbow = if short {
        Vec3::new(sign * 0.066, 0.208, 0.346)
    } else {
        Vec3::new(sign * 0.066, 0.184, 0.305)
    };
    let wrist = carpus(short, pad.x);
    let a = root.distance(elbow);
    let b = elbow.distance(wrist);
    let top = mat(m, upper).transform_point3(root);
    let hand = mat(m, j).transform_point3(wrist);
    let axis = (hand - top).normalize_or(-Vec3::Y);
    let d = hand
        .distance(top)
        .clamp((a - b).abs() + 0.001, (a + b) * 0.996);
    let shoulder = hand - axis * d;
    let h = (a * a + d * d - b * b) / (2. * d);
    let side = Vec3::X.cross(axis).normalize_or(-Vec3::Z);
    let hinge = shoulder + axis * h + side * (a * a - h * h).max(0.).sqrt();
    put(m, upper, link(root, elbow, shoulder, hinge));
    let forearm = link(elbow, wrist, hinge, hand);
    put(m, upper + 1, forearm);
    if short {
        put(m, upper + 2, forearm);
    }
}

fn hand_bones(j: usize, long: bool) -> std::ops::RangeInclusive<usize> {
    if long {
        j - 2..=j
    } else {
        j..=j + 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::limbs::{gait, Accent};

    fn pose(short: bool, clip: &str, phase: f32, span: f32) -> [f32; 944] {
        let mut m = [0.; 944];
        for i in 0..57 {
            put(&mut m, i, Mat4::IDENTITY);
        }
        m[912] = 0.29;
        m[913] = 0.06;
        m[914] = if short { -0.875 } else { 0.875 };
        gait::posture(&mut m, clip, phase);
        gait::place_profile(
            &mut m,
            short,
            clip,
            phase,
            span,
            Accent::default(),
            Form::default(),
        );
        m
    }

    fn print(m: &[f32], i: usize) -> f32 {
        let (j, pad) = pads(m[914] < 0.)[i];
        let p = mat(m, j).transform_point3(pad);
        112. * (m[912].sin() * p.x + m[912].cos() * p.z) - m[921] * 0.5
    }

    fn check_arms(m: &[f32]) {
        let short = m[914] < 0.;
        for (j, pad) in pads(short).into_iter().skip(2) {
            let elbow = if short {
                Vec3::new(pad.x.signum() * 0.066, 0.208, 0.346)
            } else {
                Vec3::new(pad.x.signum() * 0.066, 0.184, 0.305)
            };
            let wrist = carpus(short, pad.x);
            let at = |i, p| mat(m, i).transform_point3(p);
            let upper = j - if short { 3 } else { 4 };
            assert!(at(upper, elbow).distance(at(upper + 1, elbow)) < 0.00001);
            assert!(at(upper + 1, wrist).distance(at(j, wrist)) < 0.00001);
            if short {
                assert!(mat(m, j - 2).abs_diff_eq(mat(m, j - 1), 0.00001));
            }
            for k in hand_bones(j, !short) {
                assert!(mat(m, k).abs_diff_eq(mat(m, j), 0.00001));
            }
        }
    }

    #[test]
    fn breed_proportions_keep_both_armatures_connected() {
        let compact = Form::for_cat("MKS");
        let tall = Form::for_cat("ABY");
        assert!(compact.legs < tall.legs);
        for short in [false, true] {
            for form in [compact, tall] {
                for (clip, stride) in [
                    ("stalk", 61.),
                    ("walk", 64.),
                    ("run", 149.),
                    ("sprint", 158.),
                ] {
                    for k in 0..=120 {
                        let t = k as f32 / 120.;
                        let mut m = pose(short, clip, t, stride);
                        gait::posture(&mut m, clip, t);
                        gait::place_profile(
                            &mut m,
                            short,
                            clip,
                            t,
                            stride,
                            Accent::default(),
                            form,
                        );
                        assert!(m.iter().all(|v| v.is_finite()));
                        check_arms(&m);
                    }
                }
            }
        }
    }

    #[test]
    fn extended_flight_has_clearance_between_drive_and_landing() {
        for short in [false, true] {
            for clip in ["run", "sprint"] {
                let mut extended = 0;
                for k in 0..=200 {
                    let t = k as f32 / 200.;
                    let m = pose(short, clip, t, 133.);
                    let pads = pads(short).map(|(j, v)| mat(&m, j).transform_point3(v));
                    if pads.iter().all(|p| p.y > 0.058)
                        && pads[0].z.max(pads[1].z) < -0.22
                        && pads[2].z.min(pads[3].z) > 0.53
                    {
                        extended += 1;
                    }
                }
                assert!(extended >= 8, "{clip} {short}: {extended}");
            }
        }
    }

    #[test]
    fn braking_avoids_dragging_both_paws_at_once() {
        for short in [true, false] {
            let mut last = pose(short, "walk", 0.26, 63.);
            let mut blend = Blend::default();
            let mut transfer = Transfer::default();
            blend.begin(&last, "walk", "idle");
            transfer.begin(
                &mut blend,
                "walk",
                "idle",
                1. / 120.,
                0.,
                Default::default(),
            );
            let first = transfer.first_step.unwrap();
            let (j, pad) = pads(short)[5 - first];
            let plant = mat(&last, j).transform_point3(pad);
            let goal = pose(short, "idle", 0., 0.);
            let mut held = 0;
            for _ in 0..42 {
                let mut m = goal;
                let f = blend.advance(&last, 1. / 120.);
                transfer.apply(&blend, &mut m, 0., f);
                if blend.progress() < 0.42 {
                    assert!(plant.distance(mat(&m, j).transform_point3(pad)) < 0.00001);
                    held += 1;
                }
                check_arms(&m);
                last = m;
            }
            assert!(held >= 15);
            for (j, _) in pads(short).into_iter().skip(2) {
                assert!(mat(&last, j).abs_diff_eq(mat(&goal, j), 0.00001));
            }
        }
    }

    #[test]
    fn loaded_print_survives_acceleration_braking_and_interruptions() {
        for short in [true, false] {
            for hz in [30_f32, 60., 120.] {
                let dt = 1. / hz;
                let mut last = pose(short, "idle", 0., 0.);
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
                    transfer.begin(&mut blend, from, to, dt, span, Default::default());
                    let anchor = transfer
                        .planted
                        .as_ref()
                        .map(|p| (p.i, print(&last, p.i), p.release));
                    anchors += usize::from(anchor.is_some());
                    let frames = (duration * hz).round() as usize;
                    for k in 0..=frames {
                        let travel = smooth(k as f32 / frames as f32)
                            * if duration < 0.2 { 0.09 } else { 1. };
                        let phase = transfer.phase(travel);
                        let f = blend.advance(&last, dt);
                        let mut m = pose(short, to, phase, span);
                        transfer.apply(&blend, &mut m, travel, f);
                        check_arms(&m);
                        if let Some((i, origin, release)) = anchor {
                            if travel < release {
                                let slip = print(&m, i) + span * travel - origin;
                                assert!(
                                    slip.abs() < 0.001,
                                    "{hz} Hz {from} -> {to} {k} slip {slip}"
                                );
                            }
                        }
                        last = m;
                    }
                    from = to;
                }
                assert!(anchors >= 4);
            }
        }
    }

    #[test]
    fn cervical_span_and_fold_remain_continuous_across_strides() {
        for (clip, stride) in [
            ("walk", 64.),
            ("stalk", 61.),
            ("run", 149.),
            ("sprint", 158.),
        ] {
            let fast = matches!(clip, "run" | "sprint");
            let first = pose(true, clip, 0., stride);
            let mut previous = first;
            for k in 1..=480 {
                let t = k as f32 / 480.;
                let m = pose(true, clip, t, stride);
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
                    let (j, pad) = pads(m[914] < 0.)[i];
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
