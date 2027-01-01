// Game state in the same petal order as Origines. The values express recent
// events and decay independently. They are not measurements of animal welfare.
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
    pub fn pulse(&mut self, channel: usize, strength: f32, cause: &str) {
        let level = &mut self.levels[channel];
        if strength > 0.04 && strength >= *level * 0.28 {
            self.causes[channel] = cause.into();
        }
        *level += (1. - *level) * strength.clamp(0., 1.);
    }
    pub fn tick(&mut self, dt: f32, trust: f32) {
        let times = [31., 55., 43., 3.8, 29., 24., 67., 5.2];
        for (i, (v, t)) in self.levels.iter_mut().zip(times).enumerate() {
            let base = if i == 1 { trust } else { 0. };
            *v = base + (*v - base) * (-dt / t).exp();
            if (*v - base).abs() < 0.005 {
                self.causes[i].clear();
            }
        }
    }
}
