// An approach, a contact and a release. The head can already withdraw
// while the stroke is travelling down the back. Coordinates are in metres.
use super::{mat, put, smooth, Accent, Mat4, Vec3};
use std::f32::consts::TAU;

pub const COUNT: usize = 16;
#[derive(Default)]
pub struct Memory {
    recent: [Option<usize>; 7],
}

impl Memory {
    pub fn choose(&mut self, preferred: usize, back: bool, comfort: f32, speed: f32) -> usize {
        // Cheek, chin, crown, shoulder and soft contact each favour
        // different paths. The learned affinity affects effort, not consent.
        let favoured = match (back, preferred) {
            (true, 3) => [3, 8, 11, 14],
            (true, _) => [6, 9, 10, 12],
            (_, 1) => [1, 5, 12, 15],
            (_, 2) => [2, 7, 9, 13],
            _ => [0, 4, 6, 10],
        };
        let energy = [
            0.6, 0.5, 0.4, 0.67, 0.09, 0.84, 0.7, 0.37, 0.89, 0.8, 0.72, 1., 0.4, 0.31, 0.58, 0.94,
        ];
        let effort = (comfort - 0.44 * speed).clamp(0., 1.);
        let choice = (0..COUNT)
            .filter(|i| !self.recent.contains(&Some(*i)))
            .map(|i| {
                let fit = if favoured.contains(&i) { 1.6 } else { 0. };
                let weight = (fit - 2.7 * (energy[i] - effort).abs()).exp();
                (i, -(1. - fastrand::f32()).ln() / weight)
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap()
            .0;
        self.recent.rotate_right(1);
        self.recent[0] = Some(choice);
        choice
    }
}

pub fn seated(index: usize) -> bool {
    matches!(index, 7 | 12 | 15)
}

pub fn duration(index: usize) -> f32 {
    [
        1.34, 1.56, 1.16, 1.48, 1.74, 1.89, 1.53, 1.98, 1.92, 1.85, 1.64, 2.13, 2.08, 1.69, 1.77,
        1.96,
    ][index % COUNT]
}

pub(super) fn load(index: usize, t: f32, a: Accent) -> f32 {
    let envelope = smooth(t / 0.21) * smooth((1. - t) / 0.31);
    // Transfer the weight before peeling one paw off the floor.
    match index {
        5 | 11 | 15 => envelope * (TAU * t * (if index == 11 { 2.8 } else { 1.7 }) + a.side).sin(),
        6 | 9 => envelope * 0.86,
        8 | 10 => -envelope * 0.89,
        4 | 7 | 13 => 0.,
        _ => a.weight(t),
    }
}

pub(super) fn react(
    m: &mut [f32],
    t: f32,
    index: usize,
    back: bool,
    aim: [f32; 2],
    a: Accent,
) -> (Vec3, (f32, f32, f32)) {
    let curve = |start: f32, peak: f32, hold: f32, end: f32| {
        smooth((t - start) / (peak - start)) * smooth((end - t) / (end - hold))
    };
    let first = curve(0., a.early, 0.43, 0.74);
    let linger = curve(0.13, 0.45 * a.pace, 0.69, 1.);
    let follow = curve(0.39, 0.66 + 0.058 * a.side, 0.78, 1.);
    let contact = curve(0., 0.25, 0.62, 1.);
    let wave = (TAU * t).sin();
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
    let step = load(index, t, a);
    let (p, l, r) = (first, linger, follow);
    // pitch, yaw, roll, reach, chest lift, spinal flexion
    let (pitch, yaw, roll, reach, lift, arch) = match index {
        0 => (-0.09 * l, -0.43 * p, 0.26 * l, 0.037 * p, 0.012 * l, 0.),
        1 => (
            -0.43 * p + 0.09 * l,
            -0.17 * l,
            -0.13 * p,
            0.021 * l,
            0.018 * p,
            0.,
        ),
        2 => (
            0.38 * p - 0.22 * l,
            -0.28 * l,
            0.14 * p,
            0.032 * p,
            -0.018 * p,
            0.018 * l,
        ),
        3 => (
            -0.16 * p,
            -0.64 * l,
            -0.22 * l,
            0.01 * p - 0.026 * l,
            0.,
            0.026 * r,
        ),
        4 => (
            0.15 * p,
            -0.19 * p + 0.10 * wave * l,
            -0.06 * l,
            0.018 * l,
            -0.009 * l,
            0.,
        ),
        // Second chin push with a pause, cheek passing under the palm,
        // ear scratch, rolling the shoulder, forequarter stretch.
        5 => (
            -0.37 * p - 0.43 * r,
            -0.27 * r,
            0.18 * p - 0.17 * r,
            0.028 * (p + r),
            0.012 * (p + r),
            0.,
        ),
        6 => (
            0.24 * p - 0.28 * r,
            -0.55 * p + 0.21 * l,
            0.39 * p - 0.12 * l,
            0.041 * l,
            -0.019 * p,
            0.008 * l,
        ),
        7 => (
            0.18 * l,
            -0.38 * l,
            -0.41 * l + 0.061 * (t * 31.).sin() * l,
            -0.021 * l,
            0.009 * p,
            0.,
        ),
        8 => (
            0.18 * p,
            -0.47 * r,
            -0.26 * p + 0.23 * r,
            -0.028 * p,
            0.016 * wave * contact,
            0.043 * l,
        ),
        9 => (
            0.35 * l,
            -0.12 * p,
            0.13 * r,
            0.047 * l,
            -0.064 * l,
            0.017 * r,
        ),
        // Head butt then rub; knead; turn the jaw out; tuck and blink;
        // ripple towards the hips; look up, shift weight, settle.
        10 => (
            0.23 * p - 0.31 * l,
            0.11 * p - 0.56 * r,
            -0.36 * r,
            0.051 * p - 0.019 * r,
            0.021 * p,
            0.014 * l,
        ),
        11 => (
            0.24 * contact,
            -0.25 * l,
            0.14 * step,
            0.02 * l,
            -0.037 * contact,
            0.029 * l,
        ),
        12 => (
            -0.24 * l,
            -0.35 * p + 0.32 * r,
            0.35 * l,
            0.015 * l,
            0.011 * r,
            0.,
        ),
        13 => (
            0.41 * l,
            -0.12 * l,
            -0.18 * r,
            -0.027 * l,
            -0.023 * l,
            0.023 * l,
        ),
        14 => (
            0.24 * p - 0.18 * l,
            -0.27 * r,
            0.22 * wave * contact,
            0.024 * p,
            0.024 * p,
            0.043 * r,
        ),
        _ => (
            -0.47 * p + 0.29 * r,
            -0.48 * l,
            -0.17 * p + 0.17 * l,
            0.018 * p,
            0.023 * p - 0.036 * r,
            0.017 * l,
        ),
    };
    let sit = if seated(index) {
        curve(0., 0.31, 0.69, 1.)
    } else {
        0.
    };
    let lean = Vec3::new(
        0.018 * step,
        lift + if back {
            0.016 * l * (1. - slide)
        } else {
            -0.009 * p * height
        },
        (0.014 * p + 0.01 * a.echo * r) * a.lean,
    );
    for (j, w, spine) in [
        (12, 0.18, 0.77),
        (13, 0.48, 1.),
        (14, 0.82, 0.58),
        (15, 1., 0.19),
        (16, 0.95, 0.14),
        (17, 0.75, 0.),
        (22, 0.95, 0.14),
        (23, 0.75, 0.),
        (56, 1., 0.),
        (55, 1., 0.),
    ] {
        let d = lean * w + Vec3::Y * spine * arch + Vec3::new(0., -0.049, 0.024) * w * sit;
        put(m, j, Mat4::from_translation(d) * mat(m, j));
    }
    let close = curve(
        0.045,
        a.early * 0.8,
        if matches!(index, 4 | 11 | 13) {
            0.73
        } else {
            a.blink
        },
        0.86,
    );
    m[918] = (close * (0.96 - 0.1 * wave.abs())).max(r * a.echo * 0.97);
    m[916] = 0.18 * curve(0.17, 0.25, 0.32, 0.52) + 0.13 * r * a.echo;
    let shift = Vec3::new(
        -0.013 * p + 0.016 * a.side * r,
        0.012 * l - 0.012 * height * p + 0.012 * r * a.echo - 0.018 * sit,
        reach * a.lean + 0.016 * slide * p + 0.008 * r * a.echo + 0.018 * a.drag * contact,
    );
    let press = a.lean * if back { 0.91 } else { 1. };
    let stroke = a.drag * contact;
    (
        shift,
        (
            (pitch * press + 0.14 * height * p - 0.09 * a.echo * r).clamp(-0.55, 0.53),
            (yaw * press + 0.15 * stroke + 0.12 * slide * l + 0.12 * a.side * r).clamp(-0.73, 0.4),
            roll * a.tilt - 0.111 * stroke + 0.078 * a.side * l - 0.11 * slide * r,
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn same_stroke_changes_the_whole_pose() {
        fastrand::seed(115);
        let mut memory = Memory::default();
        for back in [false, true] {
            let mut used = std::collections::BTreeSet::new();
            for _ in 0..400 {
                let recent = memory.recent;
                let v = memory.choose(0, back, 0.68, 0.12);
                assert!(!recent.contains(&Some(v)));
                used.insert(v);
            }
            assert_eq!(used.len(), COUNT);
            // Remove all random variation: each path must remain distinct.
            let mut paths = std::collections::HashSet::new();
            let a = Accent::sample(&mut fastrand::Rng::with_seed(417), 0.7);
            for v in 0..COUNT {
                let path = [0., 0.31, 0.54, 0.77, 1.].map(|t| {
                    let mut m = [0.; 944];
                    for j in 0..57 {
                        put(&mut m, j, Mat4::IDENTITY);
                    }
                    let (d, (p, y, r)) = react(&mut m, t, v, back, [31., 57.], a);
                    if t == 0. || t == 1. {
                        assert!(d.length() + p.abs() + y.abs() + r.abs() < 0.0001)
                    }
                    [
                        d.z * 112.,
                        p * 12.,
                        y * 12.,
                        r * 12.,
                        mat(&m, 15).w_axis.y * 112.,
                        load(v, t, a) * 3.,
                    ]
                    .map(|x| x.round() as i16)
                });
                assert!(paths.insert(path));
            }
        }
    }
}
