// Sagittal and lateral bends share an inextensible centreline. In bind
// space +Z points towards the nose, +Y away from the ground.
use super::{mat, put, Mat4, Quat, Vec3};
use std::f32::consts::{PI, TAU};

const STEPS: usize = 24;
const LENGTH: f32 = 0.476;
const HEIGHT: f32 = 0.401;
const SACRUM: f32 = -0.085;
const WITHERS: f32 = 0.322;
struct Back {
    line: [Vec3; STEPS + 1],
    roll: f32,
}

impl Back {
    fn stride(clip: &str, t: f32) -> Self {
        let p = TAU * t;
        let fast = matches!(clip, "run" | "sprint");
        let low = clip == "stalk";
        // At collection the hind feet pass under the belly. Extension
        // peaks in suspension, just before the first forefoot lands.
        let fold = 0.5 - 0.5 * (p + 1.10).cos();
        let (hip, pitch, flex, sway, roll) = if fast {
            let amp = if clip == "sprint" { 0.709 } else { 0.633 };
            (
                Vec3::new(
                    0.,
                    0.376 + 0.041 * (p - 0.18).cos() + 0.014 * (2. * p + 1.57).cos(),
                    -0.118 + 0.048 * fold,
                ),
                // The forequarters drop under the impact, then the hind
                // drive lifts the chest before the extended flight.
                0.156 * (p - 1.24).sin() - 0.071,
                -0.099 + amp * fold,
                0.035 * p.sin(),
                0.032 * (p + 0.44).sin(),
            )
        } else {
            // Alternating support on the two girdles, with a much smaller
            // vertical excursion at the base of the neck during stalking.
            let beat = 2. * p;
            (
                Vec3::new(
                    -0.012 * p.sin(),
                    if low { 0.36 } else { 0.389 } - 0.011 * (beat - 0.83).cos(),
                    -0.121,
                ),
                (if low { -0.103 } else { -0.041 }) + 0.039 * (beat - 0.56).cos(),
                0.061 + 0.041 * (beat + 0.53).sin(),
                0.101 * (p + 0.29).sin(),
                0.073 * (p - 0.28).sin(),
            )
        };
        let mut line = [hip; STEPS + 1];
        for i in 0..STEPS {
            let s = (i as f32 + 0.5) / STEPS as f32;
            // Small inflections at the sacrum and behind the withers.
            // Most bending takes place in the loin, not at the neck.
            let slope = pitch + flex * (PI * s).cos() - 0.043 * (TAU * s).cos();
            let yaw = sway * (0.45 - (TAU * s).cos());
            let (sy, cy) = yaw.sin_cos();
            let (sh, ch) = slope.sin_cos();
            line[i + 1] = line[i] + Vec3::new(sy * ch, sh, cy * ch) * (LENGTH / STEPS as f32);
        }
        Self { line, roll }
    }
    fn at(&self, z: f32) -> Mat4 {
        let s = (z - SACRUM) / (WITHERS - SACRUM);
        let u = s * STEPS as f32;
        let k = (u as usize).min(STEPS - 1);
        let centre = self.line[k].lerp(self.line[k + 1], u - k as f32);
        let tangent = (self.line[(k + 3).min(STEPS)] - self.line[k.saturating_sub(2)]).normalize();
        let q = Quat::from_rotation_arc(Vec3::Z, tangent)
            * Quat::from_rotation_z(self.roll * (1. - 2. * s));
        Mat4::from_rotation_translation(q, centre - q * Vec3::new(0., HEIGHT, z))
    }
}

pub fn pose(m: &mut [f32], clip: &str, t: f32) {
    let path = Back::stride(clip, t);
    let fast = matches!(clip, "run" | "sprint");
    let low = clip == "stalk";
    let p = TAU * t;

    let croup = path.at(-0.027);
    for (j, z) in [
        (0, -0.064),
        (12, 0.12),
        (13, 0.221),
        (14, 0.268),
        (15, 0.305),
        (16, 0.297),
        (22, 0.297),
        (48, 0.156),
        (49, 0.15),
    ] {
        put(m, j, path.at(z));
    }
    put(m, 1, croup);
    // The cervical chain has its own pitch: keep the poll a fixed distance
    // from the thorax and counter-rotate the skull to steady the eyes.
    let short = m[914] < 0.;
    let head = if short {
        Vec3::new(0.002, 0.518, 0.458)
    } else {
        Vec3::new(0.018, 0.503, 0.407)
    };
    let base = path.line[STEPS];
    let pitch = if fast {
        0.128 - 0.113 * (p - 1.28).cos()
    } else if low {
        0.025 + 0.023 * (2. * p).sin()
    } else {
        0.316 + 0.042 * (2. * p + 1.7).sin()
    };
    let length = if short { 0.132 } else { 0.126 };
    let axis = Quat::from_rotation_y(0.04 * p.sin()) * Quat::from_rotation_x(-pitch);
    let poll = base + axis * Vec3::Z * length;
    let q = Quat::IDENTITY.slerp(Quat::from_mat4(&mat(m, 55)).normalize(), 0.55)
        * Quat::from_rotation_x(0.034);
    let skull = Mat4::from_rotation_translation(q, poll - q * head);
    put(m, 55, skull);
    let joint = Vec3::new(0., 0.435, 0.366);
    let neck = Quat::from_mat4(&mat(m, 15)).slerp(q, 0.61);
    let mid = mat(m, 15)
        .transform_point3(joint)
        .lerp(skull.transform_point3(joint), 0.49);
    put(
        m,
        56,
        Mat4::from_rotation_translation(neck, mid - neck * joint),
    );
}

#[test]
fn arc_length_and_neck_hold_while_the_back_flexes() {
    for clip in ["walk", "stalk", "run", "sprint"] {
        let mut min = f32::MAX;
        let mut max = 0f32;
        let mut arch = 0f32;
        for i in 0..=500 {
            let t = i as f32 / 500.;
            let path = Back::stride(clip, t);
            let line = path.line;
            let length = line.windows(2).map(|p| p[0].distance(p[1])).sum::<f32>();
            assert!((length - LENGTH).abs() < 0.00001);
            let chord = line[STEPS].distance(line[0]);
            min = min.min(chord);
            max = max.max(chord);
            arch = arch.max(line[STEPS / 2].y - 0.5 * (line[0].y + line[STEPS].y));
            for short in [false, true] {
                let mut m = [0.; 928];
                put(&mut m, 55, Mat4::IDENTITY);
                m[914] = if short { -0.875 } else { 0.875 };
                pose(&mut m, clip, t);
                let (pivot, neck) = if short {
                    (Vec3::new(0.002, 0.518, 0.458), 0.132)
                } else {
                    (Vec3::new(0.018, 0.503, 0.407), 0.126)
                };
                let actual = mat(&m, 55).transform_point3(pivot).distance(line[STEPS]);
                assert!((neck - actual).abs() < 0.00001);
            }
        }
        eprintln!(
            "{clip} · corde {:.2}–{:.2} pt · arche max {:.2} pt",
            min * 112.,
            max * 112.,
            arch * 112.
        );
        if matches!(clip, "run" | "sprint") {
            assert!((max - min) > 0.03 && arch > 0.065);
        } else {
            assert!((max - min) < 0.01 && arch < 0.022);
        }
        for (a, b) in Back::stride(clip, 0.)
            .line
            .iter()
            .zip(Back::stride(clip, 1.).line)
        {
            assert!(a.distance(b) < 0.00001);
        }
    }
}
