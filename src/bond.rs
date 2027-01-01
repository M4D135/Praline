// Long-timescale part of the controller. Four populations remember
// positive and aversive touch, company and isolation on different clocks.
// The 1,024 fast units also train on these signals during experience replay.
use serde::{Deserialize, Serialize};
pub const SLOW: usize = 256;
const HOUR: f64 = 3600.;
#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Bond {
    pub state: Vec<f32>,
    pub condition: f64,
    absence: f64,
    spacing: f64,
    quiet: f64,
    pub encounters: u64,
    pub history: Vec<[f32; 3]>,
}
impl Bond {
    pub fn init(&mut self) {
        if self.state.is_empty() {
            self.spacing = 600.;
        }
        self.state.resize(SLOW, 0.);
        self.condition = self.condition.clamp(-1., 1.);
    }
    fn channel(&self, k: usize) -> f32 {
        self.state.iter().skip(k).step_by(4).sum::<f32>() / (SLOW / 4) as f32
    }
    pub fn axes(&self) -> [f32; 2] {
        let [comfort, fear, company, isolation] = std::array::from_fn(|k| self.channel(k));
        [
            (1.85 * comfort - 2.85 * fear - 2.23 * isolation).tanh(),
            (2.12 * company - 1.11 * fear - 2.05 * isolation).tanh(),
        ]
    }
    pub fn shape(&self) -> &'static str {
        match self.condition {
            x if x < -0.78 => "Très maigre",
            x if x < -0.3 => "Mince",
            x if x > 0.78 => "Obèse",
            x if x > 0.3 => "Rond",
            _ => "Équilibré",
        }
    }
    pub fn temperament(&self) -> &'static str {
        let [safe, bond] = self.axes();
        if safe < -0.73 {
            "Sauvage et fuyant"
        } else if safe < -0.32 {
            "Sur ses gardes"
        } else if bond > 0.8 {
            "Très dépendant"
        } else if bond < -0.38 {
            "Solitaire"
        } else if safe > 0.48 {
            "Doux et avenant"
        } else {
            "En confiance"
        }
    }
    fn sample(&mut self) {
        let [safe, contact] = self.axes();
        let current = [safe, contact, self.condition as f32];
        if self
            .history
            .last()
            .is_none_or(|old| current.iter().zip(old).any(|(a, b)| (a - b).abs() > 0.012))
        {
            if self.history.len() >= 96 {
                self.history.remove(0);
            }
            self.history.push(current)
        }
    }
    // Each unit integrates evidence with a distinct retention time and
    // sensitivity. Transient arousal and long-term trust do not share a timer.
    fn integrate(&mut self, stimulus: [f32; 4], duration: f32, context: &[f32]) {
        for (i, s) in self.state.iter_mut().enumerate() {
            let bank = i % 4;
            let rate = 0.58 + 1.27 * ((i * 73 % 257) as f32 / 256.);
            let feature = context.get(i * 4).copied().unwrap_or(0.);
            let drive = stimulus[bank] * (1. + 0.26 * feature);
            let target = (drive + 0.35 * (*s)).tanh();
            let step = 1. - (-duration * rate).exp();
            *s += step * (target - *s);
        }
        self.sample()
    }
    pub fn outcome(&mut self, kind: &str, reward: f32, context: &[f32]) {
        let touch = matches!(kind, "head" | "back" | "tail" | "belly" | "lift");
        let care = matches!(kind, "food" | "water" | "mint");
        let harm = matches!(kind, "lost" | "fall") || touch && reward < 0.;
        let play = matches!(kind, "laser" | "yarn" | "feather" | "pointer");
        if !(touch || care || harm || play) || reward == 0. {
            return;
        }
        let spaced = (self.spacing / 600.).min(1.) as f32;
        let need = if self.absence > HOUR * 3. { 1. } else { spaced };
        self.spacing = 0.;
        if reward > 0. {
            self.absence = 0.;
        }
        let affection = reward.max(0.)
            * if touch {
                1.25
            } else if care {
                0.72
            } else {
                0.52
            };
        let alarm = if harm { (-reward * 2.7).max(0.) } else { 0. };
        let proximity = if touch {
            1.35
        } else if play {
            0.88
        } else {
            -0.32
        };
        let evidence = if harm { 0.05 } else { 0.0007 + 0.105 * need };
        self.integrate(
            [affection, alarm, proximity * reward.max(0.), 0.],
            evidence,
            context,
        );
        self.encounters += 1;
    }
    pub fn elapse(&mut self, secs: f64) {
        self.spacing += secs;
        let before = self.absence;
        self.absence += secs;
        // Only extended unattended periods contribute abandonment evidence.
        self.quiet += (self.absence - 24. * HOUR).max(0.) - (before - 24. * HOUR).max(0.);
        if self.quiet >= HOUR {
            let hours = (self.quiet / HOUR).floor();
            self.quiet -= hours * HOUR;
            for _ in 0..(hours as usize).min(24 * 30) {
                self.integrate([0., 0.35, 0., 1.24], 0.01, &[]);
            }
        }
    }
    pub fn burn(&mut self, seconds: f64, fullness: f32) {
        let empty = (seconds - f64::from(fullness) * 21600.).max(0.);
        self.condition = (self.condition - empty / (70. * HOUR)).clamp(-1., 1.);
    }
    pub fn ingest(&mut self, level: &mut f32, portion: f32) {
        let excess = (*level + portion - 1.).max(0.);
        *level = (*level + portion).min(1.);
        let restore = (-self.condition).max(0.) * f64::from(portion) * 0.30;
        self.condition = (self.condition + restore + f64::from(excess) * 0.24).clamp(-1., 1.);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brain::{Act::*, Cat};
    #[test]
    fn meals_count_only_the_portion_eaten() {
        let mut hungry = Bond::default();
        hungry.burn(100. * HOUR, 1.);
        assert_eq!(hungry.condition, -1.);
        let mut level = 0.;
        hungry.ingest(&mut level, 0.5);
        assert!(hungry.condition > -1. && hungry.condition < -0.75);
        let mut fed = Bond::default();
        let mut full = 1.;
        for _ in 0..20 {
            fed.ingest(&mut full, 0.5);
        }
        assert_eq!(fed.condition, 1.);
        fed.burn(12. * HOUR, full);
        assert!(fed.condition < 1.);
    }

    #[test]
    fn contrasting_histories_diverge_and_can_recover() {
        let mut count = [0; 4];
        for seed in 0..90 {
            let mut cat = Cat::default();
            cat.restore(seed, [1.; 3]);
            let mut shy = cat.clone();
            let mut alone = cat.clone();
            let mut timid = cat.clone();
            let mut frozen = cat.clone();
            frozen.paused = true;
            frozen.date = crate::brain::now() - 15. * 86400.;
            frozen.restore(seed, [1.; 3]);
            assert_eq!(frozen.bond.axes(), [0.; 2]);
            shy.date = crate::brain::now() - 10. * 86400.;
            shy.restore(seed, [1.; 3]);
            assert_eq!(shy.bond.shape(), "Très maigre");
            assert!(shy.bond.axes()[0] < -0.8);
            for _ in 0..36 {
                for (p, cue, act, reward) in [
                    (&mut cat, "head", Cuddle, 0.75),
                    (&mut alone, "food", Eat, 0.8),
                    (&mut timid, "tail", Leave, -0.65),
                ] {
                    p.tick(1800., 0., true);
                    p.choose(cue, 0.8, 1., &[act]);
                    p.learn(reward);
                }
            }
            assert!(cat.bond.axes()[1] > 0.8 && alone.bond.axes()[1] < -0.35);
            let decision = |c: &mut Cat| c.choose("head", 1., 1., &[Cuddle, Leave]);
            count[0] += usize::from(decision(&mut cat) == Cuddle);
            count[1] += usize::from(decision(&mut shy) == Leave);
            count[2] += usize::from(decision(&mut timid) == Leave);
            for _ in 0..50 {
                shy.choose("water", 0.8, 1., &[Drink]);
                shy.learn(0.82);
            }
            assert!(shy.bond.axes()[0] < -0.56, "spam");
            for i in 0..48 {
                shy.tick(1800., 0., true);
                let (cue, act) = if i % 2 == 0 {
                    ("food", Eat)
                } else {
                    ("feather", Play)
                };
                shy.choose(cue, 0.8, 1., &[act]);
                shy.learn(0.8);
            }
            count[3] += usize::from(decision(&mut shy) == Cuddle);
            if seed == 0 {
                let restored: Cat =
                    serde_json::from_slice(&serde_json::to_vec(&shy).unwrap()).unwrap();
                assert_eq!(shy.bond.axes(), restored.bond.axes());
                assert_eq!(shy.bond.history.len(), restored.bond.history.len());
            }
        }
        eprintln!("90 paires · contact accepté / fuite après absence / fuite après insistance / retour au contact {count:?}");
        assert!(count.iter().all(|n| *n >= 80));
    }
}
