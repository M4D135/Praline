// Réseau récurrent de préférences. Une mise à jour par conséquence observée.
// Les scores sont des utilités relatives, pas des probabilités cliniques.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
pub const ACTIONS: [&str; 14] = [
    "Explorer",
    "Marcher",
    "Observer",
    "Se reposer",
    "Jouer",
    "Se blottir",
    "S’écarter",
    "Protester",
    "Manger",
    "Boire",
    "Se rouler",
    "Se frotter",
    "Réclamer",
    "Faire sa toilette",
];
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Act {
    Explore,
    Walk,
    Look,
    Sleep,
    Play,
    Cuddle,
    Leave,
    Hiss,
    Eat,
    Drink,
    Roll,
    Rub,
    Ask,
    Groom,
}
use Act::*;
impl Act {
    pub fn label(self) -> &'static str {
        ACTIONS[self as usize]
    }
}
pub const TRAITS: [&str; 6] = [
    "Curiosité",
    "Sociabilité",
    "Instinct de jeu",
    "Patience",
    "Audace",
    "Gourmandise",
];
pub const SIGNALS: [&str; 8] = [
    "Faim",
    "Soif",
    "Énergie",
    "Confiance",
    "Agacement",
    "Nouveauté",
    "Proximité",
    "Intérêt appris",
];
pub const H: usize = 1024;
const LINKS: usize = 16;
// One self-connection, local links and long-range recurrent links.
fn source(i: usize, k: usize) -> usize {
    (i + [
        0, 1, 1023, 7, 1017, 31, 993, 32, 992, 97, 927, 211, 813, 383, 641, 512,
    ][k])
        % H
}
pub const CUES: [&str; 15] = [
    "head", "back", "belly", "tail", "pointer", "laser", "yarn", "feather", "food", "water",
    "mint", "edge", "floor", "rest", "lift",
];
const N: usize = 14;
const A: usize = ACTIONS.len();
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Record {
    pub n: u64,
    pub time: f64,
    pub cue: String,
    pub before: f32,
    pub after: f32,
    pub reward: f32,
    pub error: f32,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Experience {
    pub input: [f32; N],
    previous: Vec<f32>,
    action: usize,
    reward: f32,
    #[serde(default = "unlabelled")]
    cue: usize,
}
#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Brain {
    pub decisions: u64,
    pub traits: [f32; 6],
    pub embeddings: Vec<Vec<f32>>,
    pub records: Vec<Record>,
    pub weights: BTreeMap<String, f32>,
    pub count: u64,
    pub attempts: u64,
    pub contacts: u64,
    pub last: Option<String>,
    pub change: f32,
    pub context: Vec<f32>,
    pub input: Vec<[f32; N]>,
    pub recurrent: Vec<Vec<f32>>,
    pub output: Vec<Vec<f32>>,
    replay: Vec<Experience>,
    pub error: f32,
    pub reward: f32,
    pub steps: u64,
    #[serde(skip)]
    pub fatigue: [f32; A],
    #[serde(skip)]
    pub signals: [f32; N],
    #[serde(skip)]
    pub ranked: Vec<(Act, f32)>,
    #[serde(skip)]
    pub history: Vec<f32>,
    #[serde(skip)]
    pub reason: String,
    #[serde(skip)]
    pub decision: Option<Act>,
    #[serde(skip)]
    pub pending: Option<(String, Experience)>,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Needs {
    pub food: f32,
    pub water: f32,
    pub cooldown: f32,
    pub memory: Brain,
}
impl Default for Needs {
    fn default() -> Self {
        Self {
            food: 0.55,
            water: 0.64,
            cooldown: 0.,
            memory: Brain::default(),
        }
    }
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Cat {
    pub needs: Needs,
    pub energy: f32,
    pub trust: f32,
    pub stimulation: f32,
    pub date: f64,
    pub paused: bool,
}
impl Default for Cat {
    fn default() -> Self {
        Self {
            needs: Needs::default(),
            energy: 0.94,
            trust: 0.3,
            stimulation: 0.,
            date: 0.,
            paused: false,
        }
    }
}
pub fn now() -> f64 {
    std::time::UNIX_EPOCH
        .elapsed()
        .unwrap_or_default()
        .as_secs_f64()
}
pub fn cue_name(c: &str) -> &str {
    match c {
        "head" => "Tête",
        "back" => "Dos",
        "belly" => "Ventre",
        "tail" => "Queue",
        "pointer" => "Pointeur",
        "laser" => "Laser",
        "yarn" => "Pelote",
        "feather" => "Plume",
        "food" => "Repas",
        "water" => "Eau",
        "mint" => "Cataire",
        "edge" => "Rebords",
        "floor" => "Au sol",
        "rest" => "Repos",
        "lift" => "Portage",
        _ => "Promenade",
    }
}
fn dot(x: &[f32], y: &[f32]) -> f32 {
    x.iter().zip(y).map(|(a, b)| a * b).sum()
}
// Earlier versions stored an unlabeled replay. Do not assign those samples
// to the first stimulus (head strokes) when migrating.
fn unlabelled() -> usize {
    CUES.len()
}
impl Brain {
    pub fn init(&mut self, seed: u64, activity: f32, affection: f32, play: f32) {
        let existing = self.traits.iter().any(|&v| v > 0.);
        if existing
            && self.context.len() == H
            && self.input.len() == H
            && self.recurrent.len() == H
            && self.recurrent.iter().all(|r| r.len() == LINKS)
            && self.output.len() == A
            && self.embeddings.len() == 15
            && self
                .output
                .iter()
                .chain(&self.embeddings)
                .all(|r| r.len() == H)
            && self.replay.iter().all(|e| e.previous.len() == H)
        {
            return;
        }
        let old = std::mem::take(&mut self.output);
        let old_input = std::mem::take(&mut self.input);
        let old_recurrent = std::mem::take(&mut self.recurrent);
        self.embeddings = vec![vec![0.; H]; 15];
        self.context.resize(H, 0.);
        self.input = vec![[0.; N]; H];
        self.recurrent = vec![vec![0.; LINKS]; H];
        self.output = vec![vec![0.; H]; A];
        for e in &mut self.replay {
            e.previous.resize(H, 0.)
        }
        let mut rng = fastrand::Rng::with_seed(seed);
        if !existing {
            for (t, b) in self
                .traits
                .iter_mut()
                .zip([activity, affection, play, affection, activity, 1.])
            {
                *t = (0.54 + (b - 1.) * 0.85 + (rng.f32() - 0.5) * 0.63).clamp(0.06, 0.96)
            }
        }
        for row in &mut self.embeddings {
            for v in row {
                *v = (rng.f32() - 0.5) * 0.27
            }
        }
        for i in 0..H {
            for w in &mut self.input[i] {
                *w = (rng.f32() - 0.5) * 0.36
            }
            self.input[i][i % N] += if i < N { 0.85 } else { 0.29 };
            for w in &mut self.recurrent[i] {
                *w = (rng.f32() - 0.5) * 0.14
            }
            self.recurrent[i][0] += 0.31;
        }
        // Initial preferences break ties before the first experience.
        for row in &mut self.output {
            for w in row {
                *w = (rng.f32() - 0.5) * 0.012
            }
        }
        for (a, i, v) in [
            (Explore, 5, 0.86),
            (Explore, 8, 0.65),
            (Walk, 2, 0.42),
            (Look, 6, 0.41),
            (Sleep, 2, -1.25),
            (Play, 10, 0.9),
            (Play, 6, 0.6),
            (Cuddle, 3, 0.7),
            (Cuddle, 9, 0.9),
            (Leave, 4, 0.9),
            (Hiss, 11, -0.65),
            (Hiss, 4, 1.1),
            (Eat, 0, 1.1),
            (Drink, 1, 1.1),
            (Roll, 10, 0.9),
            (Rub, 9, 0.56),
            (Ask, 0, 0.6),
            (Ask, 1, 0.72),
            (Groom, 2, -0.75),
        ] {
            self.output[a as usize][i] += v;
        }
        // Migrate a saved 12-unit network without resetting its learned cues or temperament.
        if existing && old.len() == A {
            for (i, &row) in old_input.iter().take(12).enumerate() {
                self.input[i] = row;
                for k in 0..LINKS {
                    if let Some(w) = old_recurrent.get(i).and_then(|r| r.get(source(i, k))) {
                        self.recurrent[i][k] = *w;
                    }
                }
            }
            for (dst, src) in self.output.iter_mut().zip(old) {
                for (i, v) in src.into_iter().take(12).enumerate() {
                    dst[i] = v
                }
            }
        }
    }
    fn hidden(&self, e: &Experience) -> Vec<f32> {
        (0..H)
            .map(|i| {
                let memory = self.recurrent[i]
                    .iter()
                    .enumerate()
                    .map(|(k, w)| e.previous[source(i, k)] * w)
                    .sum::<f32>();
                (dot(&self.input[i], &e.input)
                    + memory
                    + self.embeddings.get(e.cue).map_or(0., |v| v[i]))
                .tanh()
            })
            .collect()
    }
    pub fn affinity(&self, cue: &str) -> f32 {
        self.weights.get(cue).copied().unwrap_or(0.).tanh()
    }
    fn train(&mut self, e: &Experience) -> f32 {
        if e.action >= A || e.cue > CUES.len() {
            return 0.;
        }
        let h = self.hidden(e);
        let out = &mut self.output[e.action];
        let pred = dot(out, &h).tanh();
        let err = (e.reward - pred) * (1. - pred * pred);
        for i in 0..H {
            let d = 0.012 * err * out[i] * (1. - h[i] * h[i]);
            if let Some(row) = self.embeddings.get_mut(e.cue) {
                row[i] = (row[i] + 2. * d).clamp(-0.75, 0.75);
            }
            for (w, x) in self.input[i].iter_mut().zip(e.input) {
                *w = (*w + d * x).clamp(-1.6, 1.6)
            }
            for (k, w) in self.recurrent[i].iter_mut().enumerate() {
                *w = (*w + 0.28 * d * e.previous[source(i, k)]).clamp(-0.45, 0.45)
            }
            out[i] = (out[i] + 0.00115 * err * h[i]).clamp(-1.6, 1.6);
        }
        self.steps += 1;
        e.reward - pred
    }
    pub fn learn(&mut self, reward: f32) {
        let Some((cue, mut e)) = self.pending.take() else {
            return;
        };
        let r = reward.clamp(-1., 1.);
        e.reward = r;
        let before = self.affinity(&cue);
        let w = self.weights.entry(cue.clone()).or_default();
        *w = (*w + 0.32 * (r - before)).clamp(-1.8, 1.8);
        self.change = self.affinity(&cue) - before;
        self.reward = r;
        self.error = self.train(&e);
        if self.records.len() >= 1024 {
            self.records.remove(0);
        }
        self.records.push(Record {
            n: self.count + 1,
            time: now(),
            cue: cue.clone(),
            before,
            after: self.affinity(&cue),
            reward: r,
            error: self.error,
        });
        if matches!(cue.as_str(), "pointer" | "laser" | "feather" | "yarn") {
            self.attempts += 1;
            self.contacts += u64::from(r > 0.)
        }
        self.last = Some(cue);
        self.count += 1;
        if self.replay.len() >= 96 {
            self.replay.remove(0);
        }
        self.replay.push(e);
    }
    pub fn consolidate(&mut self) {
        let n = self.replay.len();
        if n == 0 {
            return;
        }
        for _ in 0..n.min(6) {
            let e = self.replay[fastrand::usize(..n)].clone();
            self.train(&e);
        }
    }
}
impl Cat {
    pub fn restore(&mut self, seed: u64, traits: [f32; 3]) {
        self.needs
            .memory
            .init(seed, traits[0], traits[1], traits[2]);
        let elapsed = if self.date > 0. && !self.paused {
            (now() - self.date).clamp(0., 28800.) as f32
        } else {
            0.
        };
        self.tick(elapsed, 0., true);
        let b = &mut self.needs.memory;
        b.signals[..5].copy_from_slice(&[
            1. - self.needs.food,
            1. - self.needs.water,
            self.energy,
            self.trust,
            self.stimulation.min(1.),
        ]);
    }
    pub fn tick(&mut self, dt: f32, effort: f32, sleep: bool) {
        let d = dt * (1. + effort * 0.55);
        self.needs.food = (self.needs.food - d / 21600.).max(0.);
        self.needs.water = (self.needs.water - d / 14400.).max(0.);
        self.needs.cooldown = (self.needs.cooldown - dt).max(0.);
        self.energy = (self.energy
            + dt * if sleep {
                if dt > 60. {
                    1. / 3600.
                } else {
                    0.056
                }
            } else {
                0.002 - effort * 0.017
            })
        .clamp(0., 1.);
        self.stimulation = (self.stimulation - dt * 0.046).max(0.);
    }
    pub fn choose(&mut self, cue: &str, novelty: f32, near: f32, allowed: &[Act]) -> Act {
        let b = &mut self.needs.memory;
        let pref = b.affinity(cue);
        let f = 1. - self.needs.food;
        let w = 1. - self.needs.water;
        let [cur, social, play, patience, bold, appetite] = b.traits;
        let load = self.stimulation.min(1.);
        let x = [
            f,
            w,
            self.energy,
            self.trust,
            load,
            novelty,
            near,
            pref,
            cur,
            social,
            play,
            patience,
            bold,
            appetite,
        ];
        let mut e = Experience {
            cue: CUES.iter().position(|&n| n == cue).unwrap_or(12),
            previous: b.context.clone(),
            input: x.map(|v| 2. * v - 1.),
            ..Default::default()
        };
        e.input[7] = pref;
        let h = b.hidden(&e);
        b.context = h.clone();
        b.signals = x;
        let mut ranked = Vec::new();
        for &a in allowed {
            let prior = match a {
                Explore => 1.2 * novelty + cur + bold * 0.6 + self.energy * 0.8 - 0.65 + pref,
                Walk => 0.48 + self.energy * 0.56,
                Look => 0.38 + cur * 0.5,
                Sleep => 2.2 - 3. * self.energy,
                Play => play + near + self.energy * 0.7 + pref - 0.85 - load,
                Cuddle => {
                    0.57 + social
                        + self.trust
                        + pref
                        + if cue == "head" {
                            0.64
                        } else if cue == "back" {
                            0.28
                        } else {
                            -0.83
                        }
                        - 1.75 * load
                }
                Leave => 0.35 + 0.65 * load - 0.4 * pref,
                Hiss => {
                    2.55 * load - patience - 0.62 * pref + if cue == "tail" { 0.38 } else { -0.25 }
                }
                Eat => 1.22 + 1.55 * f + appetite + pref,
                Drink => 1.25 + 1.9 * w + pref,
                Roll => play + bold + pref,
                Rub => social + cur * 0.4,
                Ask => 1.8 * f.max(w) + appetite * 0.35 + pref * 0.42 - 0.8,
                Groom => 0.9 - self.energy * 0.67,
            };
            let habituation = if matches!(cue, "floor" | "edge" | "rest") {
                b.fatigue[a as usize]
            } else {
                0.
            };
            let score = prior + 0.87 * dot(&b.output[a as usize], &h).tanh() - habituation;
            ranked.push((a, score));
        }
        ranked.sort_by(|a, b| b.1.total_cmp(&a.1));
        let action = ranked[0].0;
        e.action = action as usize;
        b.decisions += 1;
        for inhibit in &mut b.fatigue {
            *inhibit *= 0.54
        }
        b.fatigue[e.action] += if matches!(action, Explore | Sleep) {
            0.52
        } else {
            0.88
        };
        b.ranked = ranked;
        b.reason = cue.to_string();
        b.decision = Some(action);
        b.pending = Some((cue.into(), e));
        if b.history.len() >= 50 {
            b.history.remove(0);
        }
        b.history
            .push(h.iter().map(|v| v.abs()).sum::<f32>() / H as f32);
        action
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn cat(seed: u64) -> Cat {
        let mut c = Cat::default();
        c.restore(seed, [1.; 3]);
        c
    }
    #[test]
    fn migrate_legacy() {
        let mut original = cat(42);
        original.choose("water", 0.6, 0.8, &[Drink, Look]);
        original.needs.memory.learn(0.65);
        let mut v = serde_json::to_value(&original).unwrap();
        let b = &mut v["needs"]["memory"];
        for k in ["input", "context", "recurrent"] {
            b[k].as_array_mut().unwrap().truncate(12)
        }
        for k in ["output", "recurrent"] {
            for r in b[k].as_array_mut().unwrap() {
                r.as_array_mut().unwrap().truncate(12)
            }
        }
        b["replay"][0]["previous"]
            .as_array_mut()
            .unwrap()
            .truncate(12);
        b["replay"][0].as_object_mut().unwrap().remove("cue");
        b.as_object_mut().unwrap().remove("embeddings");
        let mut c: Cat = serde_json::from_value(v).unwrap();
        c.restore(9, [1.; 3]);
        let m = &mut c.needs.memory;
        assert_eq!(m.context.len(), H);
        assert_eq!(m.count, 1);
        assert_eq!(m.traits, original.needs.memory.traits);
        assert_eq!(m.weights, original.needs.memory.weights);
        let head = m.embeddings[0].clone();
        m.consolidate();
        assert_eq!(m.embeddings[0], head);
    }
    #[test]
    fn individual() {
        let a = cat(1);
        let b = cat(2);
        assert_ne!(a.needs.memory.traits, b.needs.memory.traits);
    }
    #[test]
    fn preference_changes_decision() {
        let mut yes = cat(42);
        let mut no = yes.clone();
        let original = yes.needs.memory.input.clone();
        let ask = |c: &mut Cat| c.choose("laser", 0., 0.58, &[Play, Look]);
        for _ in 0..15 {
            ask(&mut yes);
            ask(&mut no);
            yes.needs.memory.learn(1.);
            no.needs.memory.learn(-1.);
        }
        assert_ne!(original, yes.needs.memory.input);
        assert_ne!(yes.needs.memory.embeddings, no.needs.memory.embeddings);
        let mut restored: Cat = serde_json::from_slice(&serde_json::to_vec(&yes).unwrap()).unwrap();
        assert_eq!(ask(&mut restored), Play);
        let mut other: Cat = serde_json::from_slice(&serde_json::to_vec(&no).unwrap()).unwrap();
        assert_eq!(ask(&mut other), Look);
        assert_eq!(restored.needs.memory.records.len(), 15);
        assert_eq!(restored.needs.memory.context.len(), 1024);
        assert_eq!(restored.needs.memory.count, 15);
        restored.needs.memory.consolidate();
        assert_eq!(restored.needs.memory.steps, 21);
        assert_eq!(restored.needs.memory.count, 15);
    }
    #[test]
    fn stops_when_annoyed() {
        let mut c = cat(40);
        let touch = |c: &mut Cat| c.choose("head", 0., 1., &[Cuddle, Leave, Hiss]);
        assert_eq!(touch(&mut c), Cuddle);
        c.stimulation = 1.;
        assert_ne!(touch(&mut c), Cuddle);
    }
}
