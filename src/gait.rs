// Distances in desktop points at 1x. The contact phase is driven by actual
// travel, including acceleration and braking. Right-handed bind space: +Z nose.
#[path = "locomotion.rs"]
pub mod locomotion;
use super::{mat, put, smooth, Accent, Mat4, Vec3};
use std::f32::consts::{PI, TAU};

// Freeze the decision at departure. Reclassifying each frame would
// change the number of cycles while a foot is bearing weight.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Intent {
    #[default]
    Roam,
    Inspect,
    Approach,
    Greet,
    Hurry,
    Withdraw,
    Drowsy,
}
impl Intent {
    // Speed ratio, stride in points, fraction in stance, rear-to-front
    // delay, clearance ratio, sternum height, poll height, nose pitch.
    // Animation controls, not clinical or breed-specific measurements.
    fn parameters(self) -> [f32; 8] {
        match self {
            Self::Roam => [1., 63., 0.635, 0.195, 0.85, 0., 0., 0.],
            Self::Inspect => [0.73, 49., 0.693, 0.226, 0.71, -0.017, -0.053, 0.23],
            Self::Approach => [0.81, 52., 0.707, 0.247, 0.59, -0.033, -0.062, 0.06],
            Self::Greet => [1.09, 58., 0.609, 0.18, 1.08, 0.009, 0.057, -0.15],
            Self::Hurry => [1.21, 64., 0.572, 0.206, 0.93, -0.009, -0.012, 0.045],
            Self::Withdraw => [1.08, 54., 0.618, 0.238, 0.74, -0.029, -0.023, 0.],
            Self::Drowsy => [0.63, 46., 0.726, 0.215, 0.61, -0.018, -0.032, 0.112],
        }
    }
    pub fn speed(self) -> f32 {
        self.parameters()[0]
    }
    pub fn stride(self, distance: f32, clip: &str) -> (f32, f32) {
        if clip != "walk" || self == Self::Roam {
            return stride(distance, clip);
        }
        let wanted = self.parameters()[1];
        let cycles = (distance / wanted)
            .round()
            .max((distance / 64.).ceil())
            .max(1.);
        (cycles, distance / cycles)
    }
    fn foot(self, t: f32, i: usize, low: bool) -> (f32, f32, f32) {
        let p = self.parameters();
        let delay = if low { 0.255 } else { p[3] };
        let u = contact_phase(t + if i < 2 { delay - 0.195 } else { 0. }, i, false);
        let duty = if low {
            fore_duty(false, true)
        } else {
            p[2] - if i < 2 { 0.025 } else { 0. }
        };
        recovery(u, duty)
    }
}

pub fn stride(distance: f32, clip: &str) -> (f32, f32) {
    let (wanted, longest) = match clip {
        "stalk" => (57., 61.),
        "walk" => (63., 64.),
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

pub(super) fn carpus(short: bool, x: f32) -> Vec3 {
    if short {
        Vec3::new(x, 0.057, 0.364)
    } else {
        Vec3::new(x, 0.045, 0.319)
    }
}

fn shift(m: &mut [f32], j: usize, d: Vec3) {
    put(m, j, Mat4::from_translation(d) * mat(m, j))
}

// Lengthen the loin where it meets the pelvis. Carry the entire hind limb
// and tail with it. Leave curled poses, the bowl and airborne grips alone.
pub fn posture(m: &mut [f32], clip: &str, t: f32) {
    if matches!(clip, "walk" | "stalk" | "run" | "sprint") {
        return super::spine::pose(m, clip, t);
    }
    let amount = match clip {
        "idle" | "turn" | "look" | "sniff" | "arch" | "nuzzle" | "focus" | "eager" | "rub"
        | "flick" | "recoil" => 1.,
        "swat" | "catch" => 0.65,
        "launch" | "stretch" | "settle" | "lift" | "reach" => smooth(1. - t / 0.48),
        "land" => smooth((t - 0.58) / 0.42),
        "groom" => 0.77 + 0.23 * smooth(1. - t.min(1. - t) / 0.19),
        _ => return,
    };
    let hip = Vec3::new(0., -0.012, -0.062) * amount;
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
        let d = Vec3::new(0., -0.018, -0.005);
        shift(m, j, (d * amount).lerp(hip, w));
    }
    // Place the poll above and ahead of the withers. The head floats a
    // little against the shoulder roll, while the base of the neck follows.
    let neck = mat(m, 56).transform_point3(Vec3::new(0., 0.43, 0.35));
    for (j, w) in [(55, 1.), (56, 0.67)] {
        let d = Vec3::new(0., -0.065, if m[914] < 0. { 0.016 } else { 0.044 });
        let lead = if clip == "turn" {
            -0.56 * smooth(t / 0.34) * smooth((1. - t) / 0.67)
        } else {
            0.
        };
        let delta = Mat4::from_translation(neck + d * w * amount)
            * Mat4::from_rotation_y(lead * w)
            * Mat4::from_rotation_x((0.023 - 0.19 * lead) * w * amount)
            * Mat4::from_translation(-neck);
        put(m, j, delta * mat(m, j));
    }
}

fn contact_phase(t: f32, i: usize, fast: bool) -> f32 {
    let touchdown = if fast {
        [0.285, 0.371, 0.006, 0.884]
    } else {
        [0.520, 0.020, 0.715, 0.215]
    };
    (t - touchdown[i]).rem_euclid(1.)
}

fn fore_duty(fast: bool, low: bool) -> f32 {
    if fast {
        0.236
    } else if low {
        0.695
    } else {
        0.635
    }
}

fn fore_origin(near: bool) -> f32 {
    if near {
        20.8
    } else {
        27.2
    }
}

// Each gallop stride has two pairs of contacts separated by two flights.
// Position and velocity at both ends of a swing match the planted foot.
fn gallop(t: f32, i: usize) -> (f32, f32, f32) {
    let duty = if i < 2 { 0.210 } else { fore_duty(true, false) };
    let u = contact_phase(t, i, true);
    let swing = ((u - duty) / (1. - duty)).max(0.);
    // The tarsus recoils early: the rear pads are already travelling
    // backwards when the forelegs reach full extension.
    let recovery = if i < 2 {
        swing + 0.108 * (PI * swing).sin()
    } else {
        swing
    };
    let lift = (PI * recovery).sin().powi(2);
    // Push back during the first half of recovery, fold under the
    // abdomen in the second. The forelimbs reverse that sequence.
    let sweep = if i < 2 {
        -0.152 - 0.256 * (PI * recovery).cos()
    } else {
        0.111 - 0.201 * (PI * swing).cos()
    };
    (
        duty * 0.5 - u + smooth(swing) + lift * sweep,
        lift * (1. + (if i < 2 { 0.49 } else { -0.47 }) * (PI * swing).cos()),
        swing,
    )
}

// Map a bind-space segment onto the chain without scaling the bone.
fn map(a: Vec3, b: Vec3, c: Vec3, d: Vec3) -> Mat4 {
    let q = glam::Quat::from_rotation_arc((b - a).normalize(), (d - c).normalize());
    Mat4::from_rotation_translation(q, c - q * a)
}

pub(super) fn joint(root: Vec3, distal: Vec3, a: f32, b: f32, bend: f32) -> (Vec3, Vec3) {
    let d = distal - root;
    let axis = d.try_normalize().unwrap_or(-Vec3::Y);
    // Ease into full extension. Hard-clamping reach makes the hinge
    // snap straight on the last frames before landing.
    let span = if bend < 0. {
        // The three-link hind chain already resolved its reach at the hock.
        d.length()
    } else {
        let limit = (a + b) * 0.996;
        let knee = 0.029;
        let deficit = (limit - d.length()).clamp(-knee, knee);
        d.length().min(limit - knee).max((a - b).abs() + 0.001) + knee
            - (deficit + knee).powi(2) / (4. * knee)
    };
    let start = distal - axis * span;
    let along = (a * a + span * span - b * b) / (2. * span);
    let side = Vec3::X.cross(axis).try_normalize().unwrap_or(-Vec3::Z);
    (
        start,
        start + axis * along + side * (bend * (a * a - along * along).max(0.).sqrt()),
    )
}

pub(super) fn hind_landmarks(short: bool, sign: f32) -> (Vec3, Vec3, Vec3) {
    let x = sign * 0.071;
    if short {
        (
            Vec3::new(x, 0.35, -0.05),
            Vec3::new(x, 0.217, 0.025),
            Vec3::new(x, 0.106, if sign > 0. { -0.104 } else { -0.087 }),
        )
    } else {
        (
            Vec3::new(x, 0.352, -0.084),
            Vec3::new(x, 0.183, -0.025),
            Vec3::new(x, 0.102, if sign > 0. { -0.165 } else { -0.142 }),
        )
    }
}

// The knee bends forward and the hock trails behind it. The two sides
// have different rest offsets on the scanned meshes.
fn hind(m: &mut [f32], short: bool, j: usize, pad: Vec3, paw: Vec3, roll: f32, lift: f32) {
    let sign = pad.x.signum();
    let (hip, knee, heel) = hind_landmarks(short, sign);
    let coxa = mat(m, 1).transform_point3(hip);
    // Treat the hock as the third link of the leg. Given a fixed hip
    // and toe, the locus of the ankle is a circle. Restrict its arc to
    // what the femur and tibia can reach without locking or folding back.
    let leg = hip.distance(knee) + knee.distance(heel);
    let ankle = heel - pad;
    // Round off the airborne extremities of the stride in the plane
    // of the floor. The planted part always lies inside this envelope.
    let radius = ankle.y.hypot(ankle.z);
    let tangent = Vec3::new(0., m[912].sin() * m[913].tan(), 1.).normalize();
    let delta = paw - coxa;
    let extent = ((leg * 0.929 + radius).powi(2)
        - delta.reject_from_normalized(tangent).length_squared())
    .max(0.)
    .sqrt();
    let travel = delta.dot(tangent);
    let cushion = (0.085 * smooth(lift * 5.)).min(extent);
    let overshoot = travel.abs() - extent;
    let ease = if overshoot > cushion {
        overshoot
    } else {
        (overshoot + cushion).max(0.).powi(2) / (4. * cushion.max(0.00001))
    };
    let paw = paw - tangent * (ease * travel.signum());
    let chord = coxa - paw;
    let length = chord.y.hypot(chord.z);
    let mid = chord.z.atan2(chord.y) - ankle.z.atan2(ankle.y);
    // Keep an open angle even when the paw swings straight under the hip.
    // The metatarsus tucks in proportion to shortening of the whole leg.
    let available = (leg * 0.98 + radius - length).max(0.);
    let tuck = smooth(available / 0.236);
    let sweep = 0.12 + 0.92 * tuck;
    let bias = (roll - mid + sweep).tanh() * (0.12 + 0.29 * tuck);
    let flex = mid - sweep + bias;
    let foot = Mat4::from_rotation_x(flex);
    let hock = paw + foot.transform_vector3(heel - pad);
    let (top, stifle) = joint(coxa, hock, hip.distance(knee), knee.distance(heel), -1.);
    put(m, j, map(hip, knee, top, stifle));
    put(m, j + 1, map(knee, heel, stifle, hock));
    let lower = Mat4::from_translation(paw) * foot * Mat4::from_translation(-pad);
    // Flatten the toes through support even while the metatarsus rolls.
    let toes = Mat4::from_translation(paw)
        * Mat4::from_rotation_x(lift * (0.26 + 0.48 * flex).clamp(-0.15, 0.87))
        * Mat4::from_translation(-pad);
    put(m, j + 2, lower);
    for k in j + 3..=j + 4 {
        put(m, k, toes);
    }
}

#[cfg(test)]
fn foot(t: f32, i: usize, low: bool) -> (f32, f32, f32) {
    Intent::Roam.foot(t, i, low)
}
fn recovery(u: f32, duty: f32) -> (f32, f32, f32) {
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
    place_profile(m, short, clip, t, distance, accent, Default::default());
}

pub fn place_profile(
    m: &mut [f32],
    short: bool,
    clip: &str,
    t: f32,
    distance: f32,
    accent: Accent,
    form: locomotion::Form,
) {
    let fast = matches!(clip, "run" | "sprint");
    let moving = fast || matches!(clip, "walk" | "stalk");
    if moving {
        locomotion::balance(m, clip, t, form);
    }
    let supporting = matches!(clip, "catch" | "swat");
    let spring = matches!(clip, "launch" | "land");
    if fast {
        m[920] = 0.;
    }
    let low = clip == "stalk";
    let turning = clip == "turn";
    let (sn, cs) = m[912].sin_cos();
    let (st, ct) = m[913].sin_cos();
    let right = Vec3::new(sn, 0., cs);
    let up = Vec3::new(cs * st, ct, -sn * st);
    let floor = m[920];
    let span = if moving && distance > 0. {
        distance
    } else if fast {
        133.
    } else if low {
        57.
    } else {
        63.
    };
    for (i, (_, pad)) in pads(short).into_iter().enumerate() {
        let near = i % 2 == 1;
        let sign = if near { -1. } else { 1. };
        let (step, lift, swing) = if fast {
            gallop(t, i)
        } else if moving {
            form.intent.foot(t, i, low)
        } else {
            (0., 0., 0.)
        };
        let rise = if fast {
            if i < 2 {
                15.7 + 7.3 * (PI * swing).cos()
            } else {
                13.8
            }
        } else if low {
            4.7
        } else if i < 2 {
            6.1
        } else {
            8.4
        };
        let mut x = step * span;
        let rise = if clip == "walk" {
            rise * form.intent.parameters()[4]
        } else {
            rise
        };
        let h = rise * lift * (span / 42.).clamp(0.43, 1.);
        if i < 2 {
            if moving {
                // On a level walk the hind paw lands near the preceding
                // print of the ipsilateral forefoot (direct registration).
                let target = if fast {
                    if near {
                        -17.
                    } else {
                        -12.
                    }
                } else if near {
                    -23.
                } else {
                    -17.
                };
                // In the gathered flight the hinds pass outside the forelimbs.
                // Keep the pad on its projected track as the legs spread.
                let pass = if fast {
                    0.039 * lift * smooth((swing - 0.18) / 0.38)
                } else {
                    0.
                };
                let p = Vec3::new(pad.x + sign * pass, 0., 0.);
                let position = (target + x + 12. + 0.5 * m[921]) / 112.;
                let mut paw = Vec3::new(p.x, 0., (position - right.dot(p)) / cs);
                paw.y = (floor + (h + if near { 0.95 } else { 1.72 }) / 112. - up.dot(paw)) / ct;
                let roll = if fast {
                    (-x / 34.).clamp(-0.18, 1.05) + lift * 0.41
                } else {
                    (-x / 39.).clamp(-0.13, 0.61) + lift * (0.47 + 0.29 * (PI * swing).cos())
                };
                hind(m, short, if near { 7 } else { 2 }, pad, paw, roll, lift);
            }
            continue;
        }
        if supporting && near {
            continue;
        }
        let j = if near { 23 } else { 17 };
        let pet = if matches!(clip, "arch" | "nuzzle") {
            super::petting::load(accent.touch, t, accent)
        } else {
            0.
        };
        let pivot = if turning {
            smooth(1. - (t - if near { 0.3 } else { 0.71 }).abs() / 0.249)
        } else {
            0.
        };
        let light = (-sign * pet).max(0.);
        let knead = matches!(accent.touch, 5 | 11 | 15);
        let reach = if knead { 3.8 } else { 1.4 };
        let mut paw = Vec3::new(sign * (0.065 + 0.027 * pivot), 0., 0.328 + 0.021 * pivot);
        if turning {
            // Step around the planted inside paw, then bring it underneath.
            let turn = (PI * t).sin().powi(2);
            let reach = if near { 0.032 } else { -0.036 };
            paw.z += reach * turn;
            paw.x -= 0.029 * turn;
        }
        let mut y = h + 5.7 * pivot + light * light * if knead { 4.7 } else { 3.1 };
        let fore = moving.then(|| locomotion::Foreleg::new(t, i, fast, low, span, swing, form));
        if let Some(leg) = &fore {
            paw.x += leg.outward;
            x += leg.travel;
            y += leg.lift;
        }
        if !turning && !spring && cs > 0.4 {
            let at = fore_origin(near)
                + if moving {
                    0.
                } else if near {
                    1.4
                } else {
                    -0.75
                };
            let dx = 12. + m[921] * 0.5;
            paw.z = ((at + dx + x + reach * light) / 112. - sn * paw.x) / cs;
        }
        paw.y = (floor + (y + if near { 0.99 } else { 1.77 }) / 112. - up.dot(paw)) / ct;
        // A compliant wrist folds just after lift, opens before touchdown.
        // Lock the sole through stance, even when the shoulder overtakes it.
        let curl = fore.as_ref().map_or(0., |leg| leg.curl);
        let rot = Mat4::from_rotation_y(-0.49 * pivot)
            * Mat4::from_rotation_x(curl + 0.69 * pivot + 0.31 * light);
        let wrist = carpus(short, pad.x);
        let elbow = Vec3::new(
            sign * 0.066,
            if short { 0.208 } else { 0.184 },
            if short { 0.346 } else { 0.305 },
        );
        let root = Vec3::new(sign * 0.068, 0.34, 0.342);
        let carpus = paw + rot.transform_vector3(wrist - pad);
        let upper = (root - elbow).length();
        let lower = (elbow - wrist).length();
        let center = mat(m, if moving { 15 } else { j }).transform_point3(root);
        // The scapula leads the paw. Avoid a sudden reversal of the
        // shoulder when the wrist comes past the sternum.
        let sitting = if matches!(clip, "arch" | "nuzzle") && super::petting::seated(accent.touch) {
            smooth(t.min(1. - t) / 0.31)
        } else {
            0.
        };
        let z = if moving || supporting || spring {
            center.z
        } else if turning {
            0.334 + sign * 0.026 * (TAU * t).sin()
        } else {
            0.337 + 0.5 * m[921] / 112. - 0.047 * sitting
        };
        let line = 0.373 + form.height()
            - if clip == "focus" {
                0.052 * smooth((t - 0.18) / 0.67)
            } else {
                0.
            };
        let weight = if moving {
            0.006 * sign * (TAU * t).sin()
        } else {
            0.
        };
        let base = Vec3::new(
            if moving || supporting || spring {
                center.x
            } else {
                sign * 0.068 + pet * 0.011
            },
            if supporting || spring {
                center.y
            } else if moving {
                center.y + weight + if fast { 0.012 - 0.008 * lift } else { 0.005 }
            } else {
                if matches!(clip, "arch" | "nuzzle") {
                    let chest = mat(m, 15).transform_point3(root);
                    (floor + line) * 0.43 + 0.57 * chest.y + 0.012 * sign * pet
                } else {
                    (floor + line) * 0.82 + center.y * 0.18
                }
            },
            z,
        );
        // Keep both segments rigid at full reach by sliding the scapula,
        // never by detaching the foot or stretching the radius.
        let base = base + fore.map_or(Vec3::ZERO, |leg| leg.shoulder);
        let (shoulder, hinge) = joint(base, carpus, upper, lower, 1.);
        let link = locomotion::link;
        put(m, j, link(root, elbow, shoulder, hinge));
        put(m, j + 1, link(elbow, wrist, hinge, carpus));
        let hand = Mat4::from_translation(paw) * rot * Mat4::from_translation(-pad);
        if short {
            put(m, j + 2, mat(m, j + 1));
        }
        for k in j + if short { 3 } else { 2 }..=j + 4 {
            put(m, k, hand);
        }
    }
}

// A jump exchanges the load between the hind and fore girdles. Move
// the trunk over the fixed feet, then release the departing pair into
// the airborne take. Use a world-up translation even on oblique jumps.
pub fn spring(m: &mut [f32], short: bool, clip: &str, t: f32, accent: Accent) {
    let launch = clip == "launch";
    let (sn, cs) = m[912].sin_cos();
    let (st, ct) = m[913].sin_cos();
    let up = Vec3::new(cs * st, ct, -sn * st);
    let load = if launch {
        smooth((t - 0.054) / 0.416) * smooth((1. - t) / 0.474)
    } else {
        smooth(t / 0.4) * smooth((0.93 - t) / 0.43)
    };
    let pelvis = mat(m, 1).transform_point3(Vec3::new(0., 0.35, -0.05));
    let height = if launch {
        0.355 - 0.129 * load + 0.023 * smooth((t - 0.75) / 0.25)
    } else {
        0.355 + 0.183 * smooth(1. - t / 0.54) - 0.095 * load
    };
    let shoulder = mat(m, 15).transform_point3(Vec3::new(0., 0.34, 0.342));
    let offset = height - up.dot(pelvis);
    // Keep room for the bent elbows between the ground and the chest.
    // The thorax takes the first impact, the pelvis settles a beat later.
    let clearance = 0.212 - up.dot(shoulder);
    let shift_y =
        offset.max(clearance) + (0.041 - (offset - clearance).abs()).max(0.).powi(2) / 0.164;
    // Gather the haunches over the fixed hind prints before driving
    // the trunk forward. On impact the forelegs take the load first.
    let recoil = if launch {
        -0.044 * smooth(t / 0.43) * smooth((0.82 - t) / 0.38)
    } else {
        0.037 * smooth(t / 0.27) * smooth((0.91 - t) / 0.64)
    };
    for j in 0..57 {
        let w = match j {
            55 | 56 => 0.51,
            12..=27 => 0.84,
            _ => 1.,
        };
        shift(m, j, up * shift_y + Vec3::Z * (recoil * w));
    }
    m[920] = -0.009;
    let mut keys = [0.; 928];
    keys.copy_from_slice(&m[..928]);
    let fore = if launch {
        smooth((0.777 - t) / 0.345)
    } else {
        1.
    };
    let rear = if launch {
        1.
    } else {
        smooth((t - 0.20) / 0.31)
    };
    if fore > 0. {
        place(m, short, clip, t, 0., accent);
    }
    if rear > 0. {
        for (i, (_, pad)) in pads(short).into_iter().take(2).enumerate() {
            let mut paw = Vec3::new(pad.x, 0., if i == 0 { -0.148 } else { -0.105 });
            paw.y = (m[920] + if i == 0 { 0.016 } else { 0.009 } - up.dot(paw)) / ct;
            hind(
                m,
                short,
                if i == 0 { 2 } else { 7 },
                pad,
                paw,
                0.12 - 0.32 * load,
                0.,
            );
        }
    }
    // Fade about anatomical pivots; interpolation of offsets alone
    // shortens the upper arm in the take-off frame.
    for (weight, range) in [(fore, 17..28), (rear, 2..12)] {
        if weight > 0. && weight < 1. {
            for j in range {
                super::transition_joint(&keys, m, j, weight);
            }
        }
    }
}

// In a leap the gaze leads the back, then the forearms reach down
// before the hind limbs swing under. Keep the last phalanx on the
// underside of the wrist as the trajectory changes from up to down.
pub fn flight(m: &mut [f32], short: bool, clip: &str, t: f32) {
    let w = match clip {
        "launch" => smooth(t / 0.55),
        "land" => smooth((1. - t) / 0.42),
        _ => 1.,
    };
    let poll = if short {
        Vec3::new(0.002, 0.518, 0.458)
    } else {
        Vec3::new(0.018, 0.503, 0.407)
    };
    let from = mat(m, 15).transform_point3(Vec3::new(0., 0.401, 0.322));
    let offset = mat(m, 55).transform_point3(poll) - from;
    let desired = offset.normalize_or(Vec3::Z).lerp(Vec3::Z, 0.28).normalize()
        * if short { 0.143 } else { 0.118 };
    let d = (desired - offset) * w;
    shift(m, 55, d);
    shift(m, 56, d * 0.57);

    if clip == "land" {
        return;
    }
    let air = if clip == "launch" {
        smooth((t - 0.51) / 0.34)
    } else {
        1.
    };
    if air == 0. {
        return;
    }
    for (j, sign) in [(17, 1.), (23, -1.)] {
        let root = mat(m, j).transform_point3(Vec3::new(sign * 0.068, 0.34, 0.342));
        let phase = if clip == "launch" { 0. } else { t };
        let reach = smooth((phase - 0.34 + 0.039 * sign) / 0.33) * smooth((1. - phase) / 0.3);
        let turn = Mat4::from_translation(root)
            * Mat4::from_rotation_x(reach * (0.296 + 0.065 * sign))
            * Mat4::from_translation(-root);
        for k in j..=j + 4 {
            put(m, k, turn * mat(m, k));
        }
        let elbow = Vec3::new(
            sign * 0.066,
            if short { 0.208 } else { 0.184 },
            if short { 0.346 } else { 0.305 },
        );
        let wrist = carpus(short, sign * 0.061);
        let radius = mat(m, j + 1);
        let hinge = radius.transform_point3(wrist);
        let axis = radius.transform_vector3(wrist - elbow);
        let alpha = axis.y.atan2(axis.z);
        let curl = 0.28 + 0.26 * reach + 0.042 * sign;
        let pitch = (alpha - curl).clamp(-0.72, 0.06);
        let rest = if short { -0.67 } else { -0.45 };
        let hand = Mat4::from_translation(hinge)
            * Mat4::from_rotation_x(rest - pitch)
            * Mat4::from_translation(-wrist);
        for k in j + 2..=j + 4 {
            let original = mat(m, k);
            let aligned = if k == j + 2 && short { radius } else { hand };
            let a = glam::Quat::from_mat4(&original).normalize();
            let b = glam::Quat::from_mat4(&aligned).normalize();
            let q = a.slerp(b, air);
            let p = original.transform_point3(wrist).lerp(hinge, air);
            put(m, k, Mat4::from_rotation_translation(q, p - q * wrist));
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
    #[test]
    fn hips_knees_and_hocks_stay_connected_across_the_stride() {
        for short in [false, true] {
            for (clip, span) in [
                ("walk", 64.),
                ("stalk", 61.),
                ("run", 133.),
                ("sprint", 158.),
            ] {
                let mut m = [0.; 944];
                m[912] = 0.29;
                m[913] = 0.06;
                m[914] = if short { -0.875 } else { 0.875 };
                m[920] = -0.009;
                m[921] = 9.;
                let mut last = [Vec3::ZERO; 6];
                for k in 0..=200 {
                    let t = k as f32 / 200.;
                    put(&mut m, 55, Mat4::IDENTITY);
                    posture(&mut m, clip, t);
                    place(&mut m, short, clip, t, span, Accent::default());
                    let at = |j, p| mat(&m, j).transform_point3(p);
                    for (j, sign) in [(2, 1.), (7, -1.)] {
                        let (hip, knee, heel) = hind_landmarks(short, sign);
                        for (a, b, p) in [(1, j, hip), (j, j + 1, knee), (j + 1, j + 2, heel)] {
                            let gap = at(a, p).distance(at(b, p));
                            assert!(gap < 0.0002, "{clip} {short} t={t} joint {b} gap {gap}");
                        }
                    }
                    for (i, j) in [2, 3, 4, 7, 8, 9].into_iter().enumerate() {
                        let axis = mat(&m, j).transform_vector3(Vec3::Y);
                        if k > 0 {
                            let delta = axis.angle_between(last[i]).to_degrees();
                            assert!(delta < 7., "{clip} {short} t={t} joint {j} change {delta}°");
                        }
                        last[i] = axis;
                    }
                }
            }
        }
    }

    #[test]
    fn striking_paw_is_free_and_the_opposite_pad_bears_weight() {
        for short in [false, true] {
            let mut m = [0.; 944];
            for j in 0..57 {
                put(&mut m, j, Mat4::IDENTITY);
            }
            m[912] = 0.29;
            m[913] = 0.06;
            m[920] = -0.009;
            let (j, p) = pads(short)[2];
            let u = Vec3::new(
                m[912].cos() * m[913].sin(),
                m[913].cos(),
                -m[912].sin() * m[913].sin(),
            );
            for clip in ["swat", "catch"] {
                for k in 0..=30 {
                    let t = k as f32 / 30.;
                    put(&mut m, 17, Mat4::from_translation(Vec3::Y * t * 0.06));
                    place(&mut m, short, clip, t, 0., Accent::default());
                    let gap = (u.dot(mat(&m, j).transform_point3(p)) - m[920]) * 112.;
                    assert!((gap - 1.77).abs() < 0.001);
                    assert_eq!(mat(&m, 23), Mat4::IDENTITY);
                }
            }
        }
    }
}
