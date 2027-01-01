// A small memory for each motor repertoire. No fixed sequence, including
// across changes of posture (the jump slope also uses Life::variant).
#[derive(Default)]
pub struct Variety {
    last: [Option<usize>; 2],
}
impl Variety {
    pub fn pick(&mut self, preferred: usize) -> usize {
        let mut scores = [0.; 5];
        scores[preferred] = 0.86;
        self.weighted(scores)
    }

    pub fn weighted(&mut self, scores: [f32; 5]) -> usize {
        // Exponential races sample in proportion to exp(1.7 * score).
        // Keep all non-recent styles possible, even after a run of misses.
        let v = (0..5)
            .filter(|&i| !self.last.contains(&Some(i)))
            .map(|i| (i, -(1. - fastrand::f32()).ln() * (-1.7 * scores[i]).exp()))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap()
            .0;
        self.last = [Some(v), self.last[0]];
        v
    }
}

#[derive(Default)]
pub struct Stroke {
    last: Option<[f32; 2]>,
    length: f32,
    start: f32,
    pub touching: bool,
}
impl Stroke {
    // Measure the hand in screen space. A breathing cat moving under a
    // motionless hand must never generate new learning events.
    pub fn sample(
        &mut self,
        point: Option<[f32; 2]>,
        now: f32,
        size: f32,
        ready: bool,
    ) -> Option<f32> {
        let prev = self.last;
        self.last = point;
        let Some([x, y]) = point else {
            self.touching = false;
            return None;
        };
        if !self.touching {
            self.touching = true;
            self.start = now;
            self.length = 0.;
            return ready.then_some(0.);
        }
        let [a, b] = prev?;
        let d = (x - a).hypot(y - b) / size;
        if d < 0.08 {
            return None;
        }
        self.length += d.min(18.);
        let elapsed = now - self.start;
        if ready && self.length >= 22. && elapsed >= 0.76 {
            let speed = self.length / elapsed;
            self.start = now;
            self.length = 0.;
            return Some(speed);
        }
        None
    }
}

#[derive(Default)]
pub struct Call {
    origin: Option<[f32; 2]>,
    extreme: f32,
    direction: f32,
    turns: u8,
    changed: f32,
}
impl Call {
    // Count complete horizontal excursions, not individual mouse events.
    // The result should not depend on frame rate or desktop pet size.
    pub fn feed(&mut self, [x, y]: [f32; 2], now: f32) -> bool {
        let [start, line] = self.origin.unwrap_or([x, y]);
        if self.origin.is_none()
            || now - self.changed > 0.86
            || (y - line).abs() > 58.
            || (x - start).abs() > 255.
        {
            *self = Self {
                origin: Some([x, y]),
                extreme: x,
                changed: now,
                ..Default::default()
            };
            return false;
        }
        let d = x - self.extreme;
        if self.direction * d > 0. {
            self.extreme = x;
        } else if d.abs() >= 15. {
            if self.direction != 0. {
                self.turns += 1;
            }
            self.direction = d.signum();
            self.extreme = x;
            self.changed = now;
        }
        if self.turns >= 3 {
            *self = Self::default();
            return true;
        }
        false
    }
}
