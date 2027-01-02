// Keyframes and interruptions both use anatomical pivots. A matrix translation
// alone is not a joint trajectory when a leg is rotating about the shoulder.
use super::{face_other_way, joint_pivot, mat, put, Mat4, Quat, Vec3};

fn same_side(q: Quat, reference: Quat) -> Quat {
    if q.dot(reference) < 0. {
        -q
    } else {
        q
    }
}

fn ease(t: f32) -> f32 {
    let u = t.clamp(0., 1.);
    u * u * u * (10. + u * (6. * u - 15.))
}

// Cubic interpolation in pivot space, with hemisphere-aligned unit rotations.
// Bound tangents at the edges of a take: never read into an adjacent variant.
pub fn sample(m: &mut [f32], poses: &[f32], count: usize, phase: f32) {
    let i = phase.floor() as usize;
    let key = |i: usize| &poses[i.min(count - 1) * 928..][..928];
    let a = key(i);
    let b = key(i + 1);
    let t = phase.fract();
    if t == 0. {
        m[..928].copy_from_slice(a);
        return;
    }
    let before = key(i.saturating_sub(1));
    let after = key(i + 2);
    let h = t * t * (3. - 2. * t);
    let u = 0.5 * t * (1. - t) * (1. - t);
    let v = 0.5 * t * t * (t - 1.);
    for j in 0..57 {
        let pivot = joint_pivot(j);
        let point = |pose: &[f32]| {
            let bone = mat(pose, j);
            (
                bone.transform_point3(pivot),
                Quat::from_mat4(&bone).normalize(),
            )
        };
        let (p0, r0) = point(before);
        let (p1, r1) = point(a);
        let (p2, r2) = point(b);
        let (p3, r3) = point(after);
        let r2 = same_side(r2, r1);
        let r =
            (r1 * (1. - h) + r2 * h + (r2 - same_side(r0, r1)) * u + (same_side(r3, r2) - r1) * v)
                .normalize();
        let p = p1.lerp(p2, h) + (p2 - p0) * u + (p3 - p1) * v;
        put(m, j, Mat4::from_rotation_translation(r, p - r * pivot));
    }
    for k in 912..928 {
        // Includes binary controls and floor contact. Never overshoot a key.
        let x = a[k] + (b[k] - a[k]) * h + (b[k] - before[k]) * u + (after[k] - a[k]) * v;
        m[k] = x.clamp(a[k].min(b[k]), a[k].max(b[k]));
    }
}

fn span(from: &str, to: &str) -> f32 {
    match (from, to) {
        ("", _) => 0.,
        (_, "land") => 0.094,
        (_, "jump" | "bound" | "fall") => 0.113,
        (_, "lift" | "held" | "reach") => 0.135,
        ("reach" | "swat" | "catch", "launch") => 0.195,
        (_, "swat" | "catch" | "launch" | "run" | "sprint") => 0.138,
        ("sleep" | "loaf" | "curl" | "nest" | "settle", _)
        | (_, "sleep" | "loaf" | "curl" | "nest" | "settle") => 0.38,
        (_, "groom" | "wriggle" | "embrace" | "arch" | "nuzzle" | "rub") => 0.295,
        (_, "walk" | "stalk" | "turn") => 0.175,
        _ => 0.211,
    }
}

#[derive(Default, Clone, Copy)]
struct Velocity {
    linear: Vec3,
    angular: Vec3,
}

pub struct Blend {
    source: [f32; 928],
    previous: [f32; 928],
    speed: [Velocity; 57],
    interval: f32,
    duration: f32,
    elapsed: f32,
}

impl Default for Blend {
    fn default() -> Self {
        Self {
            source: [0.; 928],
            previous: [0.; 928],
            speed: [Velocity::default(); 57],
            interval: 0.,
            duration: 0.,
            elapsed: 0.,
        }
    }
}

impl Blend {
    // Capture what was actually displayed, including unfinished blends,
    // inverse kinematics, gaze, grip and emotional tail motion.
    pub fn begin(&mut self, frame: &[f32], from: &str, to: &str) {
        self.duration = span(from, to);
        self.elapsed = 0.;
        self.source.copy_from_slice(&frame[..928]);
        if from == "turn" && self.source[912] > 2.5 {
            face_other_way(&mut self.source);
            face_other_way(&mut self.previous);
        }
        let valid = (0.001..=0.085).contains(&self.interval);
        for (j, velocity) in self.speed.iter_mut().enumerate() {
            if !valid {
                *velocity = Velocity::default();
                continue;
            }
            let a = mat(&self.previous, j);
            let b = mat(&self.source, j);
            let pivot = joint_pivot(j);
            let r = Quat::from_mat4(&a).normalize();
            let q = same_side(Quat::from_mat4(&b).normalize(), r);
            let spin = (q * r.conjugate()).normalize().to_scaled_axis();
            let speed = (b.transform_point3(pivot) - a.transform_point3(pivot)) / self.interval;
            // Do not carry a falling or twisting foot through its support.
            // Limit the whole continuation to a fraction of a limb length.
            let distal = matches!(j, 4..=6 | 9..=11 | 19..=21 | 25..=27);
            let max: f32 = if distal { 1.12 } else { 0.72 };
            velocity.linear = speed.clamp_length_max(max.min(0.19 / self.duration));
            velocity.angular =
                (spin / self.interval).clamp_length_max(9.0_f32.min(1.38 / self.duration));
        }
    }

    pub fn start_pose(&self) -> &[f32] {
        &self.source
    }

    pub fn extend(&mut self, seconds: f32) {
        self.duration = self.duration.max(seconds);
    }

    pub fn advance(&mut self, last: &[f32], dt: f32) -> f32 {
        // On the first tick of a turn exit, the source has already been
        // mirrored. Keep that same coordinate frame if interrupted again.
        if self.elapsed == 0. && self.duration > 0. {
            self.previous = self.source;
        } else {
            self.previous.copy_from_slice(&last[..928]);
        }
        self.interval = if last[15] == 0. { 0. } else { dt };
        self.elapsed += dt.max(0.);
        if self.duration == 0. {
            1.
        } else {
            ease(self.elapsed / self.duration)
        }
    }

    pub fn progress(&self) -> f32 {
        if self.duration > 0. {
            (self.elapsed / self.duration).min(1.)
        } else {
            1.
        }
    }

    pub fn camera(&self, m: &mut [f32], f: f32) {
        if f >= 1. {
            return;
        }
        for k in [912, 913, 921, 922, 923] {
            m[k] = self.source[k] + (m[k] - self.source[k]) * f;
        }
    }

    pub fn apply(&self, m: &mut [f32]) {
        if self.elapsed >= self.duration * 1.22 {
            return;
        }
        let progress = self.elapsed / self.duration;
        // Ears and gaze lead. The base of the tail follows the pelvis,
        // followed by the tip. Use one clock for an entire limb chain.
        for j in 0..57 {
            let length = match j {
                28..=47 | 55 => 0.87,
                56 => 0.94,
                50..=54 => 1.02 + 0.048 * (j - 50) as f32,
                1..=11 => 1.035,
                _ => 1.,
            };
            let t = progress / length;
            if t >= 1. {
                continue;
            }
            let w = ease(t);
            // Quintic Hermite velocity basis. Its derivative is one at
            // launch and zero on arrival, with zero acceleration at both.
            let carry = self.elapsed * (1. - t).powi(3) * (1. + 3. * t);
            let a = mat(&self.source, j);
            let b = mat(m, j);
            let p = joint_pivot(j);
            let speed = self.speed[j];
            let qa = Quat::from_mat4(&a).normalize();
            let qb = Quat::from_mat4(&b).normalize();
            let rot = Quat::from_scaled_axis(speed.angular * carry) * qa.slerp(qb, w);
            let start = a.transform_point3(p);
            let end = b.transform_point3(p);
            let mut pos = start.lerp(end, w) + speed.linear * carry;
            if matches!(j, 4..=6 | 9..=11 | 19..=21 | 25..=27) {
                pos.y = pos.y.max(start.y.min(end.y) - 0.002);
            }
            put(m, j, Mat4::from_rotation_translation(rot, pos - rot * p));
        }
        // The destination may change its own support plane after the
        // camera calculation (curl, sleep, sprint). Blend it exactly once.
        m[920] = self.source[920] + (m[920] - self.source[920]) * ease(progress);
        let f = ease(progress / 0.8);
        for (new, old) in m[916..920].iter_mut().zip(&self.source[916..920]) {
            *new = old + (*new - old) * f;
        }
        for (i, k) in [(936, 924), (942, 925), (943, 926)] {
            m[i] = self.source[k] + (m[i] - self.source[k]) * f;
            m[k] = m[i];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn frame(x: f32, angle: f32) -> [f32; 944] {
        let mut m = [0.; 944];
        let q = Quat::from_rotation_x(angle);
        for j in 0..57 {
            let p = joint_pivot(j);
            put(
                &mut m,
                j,
                Mat4::from_rotation_translation(q, p + Vec3::X * x - q * p),
            );
        }
        m
    }
    fn centre(m: &[f32], j: usize) -> Vec3 {
        mat(m, j).transform_point3(joint_pivot(j))
    }
    #[test]
    fn sample_preserves_rigidity_across_rotation_wrap() {
        let mut poses = vec![];
        for (i, d) in [166_f32, 178., -178., -166.].into_iter().enumerate() {
            poses.extend_from_slice(&frame(i as f32 * 0.02, d.to_radians())[..928]);
        }
        let mut m = frame(0., 0.);
        for step in 0..=96 {
            let t = step as f32 / 32.;
            sample(&mut m, &poses, 4, t);
            for j in 0..57 {
                let b = mat(&m, j);
                assert!((b.determinant() - 1.).abs() < 1e-5);
                assert!(b.transform_vector3(Vec3::Y).y < -0.96);
                if (1.0..=2.).contains(&t) {
                    assert!(centre(&m, j).distance(joint_pivot(j) + Vec3::X * (0.02 * t)) < 1e-5);
                }
            }
        }
    }

    #[test]
    fn interrupted_action_retains_velocity_and_converges_at_all_rates() {
        for hz in [30., 60., 120.] {
            let dt = 1. / hz;
            let mut blend = Blend::default();
            let start = frame(0., 0.);
            let mut moving = frame(0.33 * dt, dt);
            blend.advance(&start, dt);
            blend.begin(&moving, "arch", "nuzzle");
            let mut target = frame(-0.02, -0.4);
            blend.advance(&moving, dt);
            blend.apply(&mut target);
            // The new goal is behind the head. It should still be moving
            // forward just after the interruption, including at 30 Hz.
            assert!(centre(&target, 55).x > centre(&moving, 55).x);
            assert!(mat(&target, 55).transform_vector3(Vec3::Y).z > dt);
            blend.begin(&target, "nuzzle", "groom");
            let mut goal = frame(0.059, 0.3);
            blend.advance(&target, 0.);
            blend.apply(&mut goal);
            assert!(centre(&goal, 26).distance(centre(&target, 26)) < 1e-6);
            moving = goal;
            for _ in 0..(hz / 2.) as usize {
                let mut next = frame(0.059, 0.3);
                blend.advance(&moving, dt);
                blend.apply(&mut next);
                assert!(next.iter().all(|v| v.is_finite()));
                moving = next;
            }
            assert_eq!(moving, frame(0.059, 0.3));
        }
    }

    #[test]
    fn resting_and_grabbing_have_no_instant_cut() {
        for clip in ["sleep", "loaf", "held"] {
            let mut blend = Blend::default();
            let start = frame(0., 0.);
            blend.begin(&start, "walk", clip);
            let mut target = frame(0.19, 1.3);
            target[920] = 0.22;
            target[918] = 1.;
            blend.advance(&start, 1. / 60.);
            blend.apply(&mut target);
            assert!(centre(&target, 26).distance(centre(&start, 26)) < 0.005);
            assert!(target[920] < 0.005 && target[918] < 0.05);
        }
    }
}
