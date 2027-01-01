// Game state in the same petal order as Origines. The values express recent
// events and decay independently. They are not measurements of animal welfare.
use crate::brain::{Act, WISHES};
use serde::{Deserialize, Serialize};
pub const NAMES: [&str; 8] = [
    "Joie",
    "Confiance",
    "Peur",
    "Surprise",
    "Tristesse",
    "Dégoût",
    "Colère",
    "Anticipation",
];
pub const EFFECTS: [&str; 8] = [
    "Il joue plus volontiers après une réussite.",
    "Il accepte plus facilement les caresses.",
    "Il hésite avant de jouer ou de revenir.",
    "Il observe davantage ce qui vient de changer.",
    "Il privilégie les moments de repos.",
    "Il évite un contact qui l’a dérangé.",
    "Il peut protester ou prendre ses distances.",
    "Il guette la cible et prépare son geste.",
];
#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Affect {
    pub levels: [f32; 8],
    pub causes: [String; 8],
}
impl Affect {
    pub fn strongest(&self) -> usize {
        (0..8)
            .max_by(|&a, &b| self.levels[a].total_cmp(&self.levels[b]))
            .unwrap()
    }
    pub fn wary(&self) -> f32 {
        (self.levels[2] * 0.79 + self.levels[6] * 0.65).min(1.)
    }
    // Inputs to the learned emotion weight in the policy. Keep opposite
    // influences separate, even when they cancel out in the total.
    pub fn components(&self, action: Act) -> [f32; 8] {
        use Act::*;
        let [joy, trust, fear, surprise, sadness, disgust, anger, anticipation] = self.levels;
        let mut v = [0.; 8];
        match action {
            Eat | Drink => {
                v[1] = 0.14 * trust;
                v[2] = -0.29 * fear;
                v[5] = if action == Eat { -0.24 } else { -0.10 } * disgust;
                v[7] = if action == Eat { 0.32 } else { 0.21 } * anticipation;
            }
            Sleep => {
                v[1] = 0.14 * trust;
                v[3] = -0.34 * surprise;
                v[4] = 0.46 * sadness;
                v[7] = -0.18 * anticipation;
            }
            Cuddle => {
                // Split the capped wariness penalty into fear and anger.
                let gain = -2.45 / (0.79 * fear + 0.65 * anger).max(1.);
                v[1] = 0.36 * trust;
                v[2] = gain * 0.79 * fear;
                v[4] = 0.15 * sadness * trust;
                v[5] = -0.86 * disgust;
                v[6] = gain * 0.65 * anger;
            }
            Play => {
                v[0] = 0.34 * joy;
                v[2] = -1.1 * fear;
                v[6] = -anger;
                v[7] = 0.19 * anticipation;
            }
            Walk => {
                v[0] = 0.19 * joy;
                v[2] = -0.25 * fear;
                v[4] = -0.25 * sadness;
                v[7] = 0.12 * anticipation;
            }
            Explore => {
                v[1] = 0.16 * trust;
                v[2] = -0.58 * fear;
                v[3] = 0.21 * surprise;
                v[7] = 0.35 * anticipation;
            }
            Rub => {
                v[0] = 0.18 * joy;
                v[1] = 0.28 * trust;
                v[2] = -0.28 * fear;
                v[5] = -0.35 * disgust;
                v[7] = 0.11 * anticipation;
            }
            Look => {
                v[2] = 0.22 * fear;
                v[3] = 0.45 * surprise;
            }
            Leave => {
                v[2] = 1.43 * fear;
                v[5] = 0.78 * disgust;
                v[6] = 0.6 * anger;
            }
            Hiss => v[6] = 2.25 * anger,
            Ask => v[7] = 0.22 * anticipation,
            Roll | Groom => (),
        }
        v
    }
    pub fn pulse(&mut self, channel: usize, strength: f32, cause: &str) {
        let level = &mut self.levels[channel];
        if strength > 0.04 && strength >= *level * 0.28 {
            self.causes[channel] = cause.into();
        }
        *level += (1. - *level) * strength.clamp(0., 1.);
    }
    pub fn tick(&mut self, dt: f32, trust: f32, wishes: [f32; WISHES.len()]) {
        if dt <= 0. {
            return;
        }
        // A persistent need sets a modest target, never a repeated pulse.
        // Only the strongest need contributes to each baseline.
        let mut targets = [(0., ""); 8];
        targets[1] = (trust, "");
        for (action, level) in WISHES.into_iter().zip(wishes) {
            let (channel, limit, cause) = match action {
                Act::Eat => (7, 0.29, "hunger"),
                Act::Drink => (7, 0.27, "thirst"),
                Act::Sleep => (4, 0.11, "tired"),
                Act::Cuddle => (4, 0.16, "company"),
                Act::Play => (7, 0.23, "game"),
                Act::Walk => (7, 0.12, "wander"),
                Act::Explore => (7, 0.20, "explore"),
                Act::Rub => (7, 0.14, "mark"),
                _ => continue,
            };
            let drive = limit * ((level - 0.70) / 0.30).clamp(0., 1.);
            if drive > targets[channel].0 {
                targets[channel] = (drive, cause);
            }
        }
        let times = [31., 55., 43., 3.8, 29., 24., 67., 5.2];
        for (i, (v, t)) in self.levels.iter_mut().zip(times).enumerate() {
            let (base, cause) = targets[i];
            *v = base + (*v - base) * (-dt / t).exp();
            if (*v - base).abs() < 0.005 || (*v < base && i != 1) {
                let next = if base < 0.005 { "" } else { cause };
                if self.causes[i] != next {
                    next.clone_into(&mut self.causes[i]);
                }
            }
        }
    }
}
