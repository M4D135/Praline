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
// The same order is used by the dashboard and by the slow emotional response.
pub const WISHES: [Act; 8] = [Eat, Drink, Sleep, Cuddle, Play, Walk, Explore, Rub];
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
pub const CUES: [&str; 19] = [
    "head", "back", "belly", "tail", "pointer", "laser", "yarn", "feather", "food", "water",
    "mint", "edge", "floor", "rest", "lift", "motion", "fall", "lost", "call",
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
    // Store the motivation at decision time for replay. Old samples are neutral.
    #[serde(default)]
    motives: [f32; 5],
    #[serde(default)]
    lived: [f32; 3],
    #[serde(default)]
    inputs: [f32; 6],
    #[serde(default)]
    emotions: [f32; 8],
    action: usize,
    reward: f32,
    #[serde(default = "unlabelled")]
    cue: usize,
}
// A compact second readout of the recurrent network. Learn which of the
// five paw paths works in this context, separately for each target height.
// Only completed strokes update these weights, never a cancelled approach.
#[derive(Clone, Serialize, Deserialize, Default)]
pub struct Technique {
    pub attempts: u64,
    pub contacts: u64,
    weights: [f32; 32],
}

#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Brain {
    pub techniques: [[Technique; 5]; 3],
    policy: Vec<[f32; 6]>,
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
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(default)]
pub struct Drives {
    pub company: f32,
    pub play: f32,
    pub wander: f32,
    pub explore: f32,
    pub mark: f32,
    // Amount of satisfaction still being integrated after a real event.
    // These reservoirs persist with the companion across restarts.
    relief: [f32; 5],
}
impl Default for Drives {
    fn default() -> Self {
        Self {
            company: 0.31,
            play: 0.5,
            wander: 0.43,
            explore: 0.64,
            mark: 0.36,
            relief: [0.; 5],
        }
    }
}
impl Drives {
    pub fn satisfy(&mut self, activity: Act, portion: f32) {
        let i = match activity {
            Act::Cuddle => 0,
            Act::Play => 1,
            Act::Walk => 2,
            Act::Explore => 3,
            Act::Rub => 4,
            _ => return,
        };
        let level = [
            self.company,
            self.play,
            self.wander,
            self.explore,
            self.mark,
        ][i];
        self.relief[i] = (self.relief[i] + portion.max(0.) * level).min(level);
    }
    fn tick(&mut self, dt: f32, traits: [f32; 6], asleep: bool) {
        let [cur, social, play, _, bold, _] = traits;
        let rate = if asleep { 0.12 } else { 1. };
        for (i, (drive, period, trait_value)) in [
            (&mut self.company, 720., social),
            (&mut self.play, 510., play),
            (&mut self.wander, 270., bold),
            (&mut self.explore, 420., cur),
            (&mut self.mark, 660., 0.5 * (cur + bold)),
        ]
        .into_iter()
        .enumerate()
        {
            let pending = self.relief[i].min(*drive);
            let remaining = if pending > 0.00001 {
                pending * (-dt / 11.).exp()
            } else {
                0.
            };
            self.relief[i] = remaining;
            *drive = (*drive - (pending - remaining) + dt * rate * (0.5 + trait_value) / period)
                .clamp(0., 1.);
        }
    }
    fn signals(self) -> [f32; 5] {
        [
            self.company,
            self.play,
            self.wander,
            self.explore,
            self.mark,
        ]
        .map(|v| v * 2. - 1.)
    }
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Needs {
    pub drives: Drives,
    pub food: f32,
    pub water: f32,
    pub cooldown: f32,
    pub memory: Brain,
}
impl Default for Needs {
    fn default() -> Self {
        Self {
            drives: Drives::default(),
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
    pub affect: crate::affect::Affect,
    pub bond: crate::bond::Bond,
    pub needs: Needs,
    pub energy: f32,
    pub trust: f32,
    pub stimulation: f32,
    pub touch_load: f32,
    pub date: f64,
    pub paused: bool,
    #[serde(skip)]
    pub call_trace: Option<(Experience, f32)>,
}
impl Default for Cat {
    fn default() -> Self {
        Self {
            needs: Needs::default(),
            affect: Default::default(),
            bond: Default::default(),
            energy: 0.94,
            trust: 0.3,
            stimulation: 0.,
            touch_load: 0.,
            date: 0.,
            paused: false,
            call_trace: None,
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
        "call" => "Appels",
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
        "motion" => "Écran",
        "fall" => "Lâcher",
        "lost" => "Appui perdu",
        "hunger" => "Faim",
        "thirst" => "Soif",
        "tired" => "Fatigue",
        "company" => "Besoin de contact",
        "game" => "Envie de jouer",
        "wander" => "Envie de marcher",
        "explore" => "Curiosité",
        "mark" => "Envie de marquer",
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
    fn motor_input(&self) -> [f32; 32] {
        // Bias plus 31 pools of neurons. Normalize the update so a busy
        // context never counts as several independent experiences.
        let mut x = [0.; 32];
        x[0] = 1.;
        for (i, &v) in self.context.iter().enumerate() {
            x[1 + i % 31] += v;
        }
        for v in &mut x[1..] {
            *v = (*v / 5.75).tanh();
        }
        x
    }
    pub fn technique_scores(&self, height: usize) -> [f32; 5] {
        let x = self.motor_input();
        std::array::from_fn(|i| dot(&self.techniques[height][i].weights, &x).tanh())
    }
    pub fn stroke_result(&mut self, height: usize, style: usize, hit: bool) {
        let x = self.motor_input();
        let t = &mut self.techniques[height][style];
        t.attempts += 1;
        t.contacts += u64::from(hit);
        let target = if hit { 1. } else { -1. };
        let error = target - dot(&t.weights, &x).tanh();
        let scale = 0.26 * error / dot(&x, &x);
        for (w, feature) in t.weights.iter_mut().zip(x) {
            *w = (*w * 0.998 + scale * feature).clamp(-1.5, 1.5);
        }
    }
    pub fn init(&mut self, seed: u64, activity: f32, affection: f32, play: f32) {
        let existing = self.traits.iter().any(|&v| v > 0.);
        // The six skip inputs are learned alongside the recurrent value.
        // Old saves start with neutral gain on the three existing inputs.
        if self.policy.len() != A {
            self.policy = vec![[1., 1., 1., 0., 0., 0.]; A];
            for (a, weights) in [
                (Cuddle, [2.6, 0.84, 0.]),
                (Leave, [-2.2, -0.43, 0.]),
                (Hiss, [-1., 0., 0.]),
                (Play, [0.65, 0.38, -0.3]),
                (Ask, [0.34, 0.9, -0.08]),
                (Sleep, [0., -0.18, 0.25]),
                (Look, [-0.22, 0., 0.]),
                (Eat, [0., 0., -0.22]),
            ] {
                self.policy[a as usize][3..].copy_from_slice(&weights);
            }
        }
        let old_cues = self.embeddings.len();
        if (15..CUES.len()).contains(&old_cues) {
            // Each version used its first unused index for unlabelled samples.
            for e in &mut self.replay {
                if e.cue == old_cues {
                    e.cue = unlabelled();
                }
            }
            self.embeddings.resize_with(CUES.len(), || vec![0.; H]);
        }
        if existing
            && self.context.len() == H
            && self.input.len() == H
            && self.recurrent.len() == H
            && self.recurrent.iter().all(|r| r.len() == LINKS)
            && self.output.len() == A
            && self.embeddings.len() == CUES.len()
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
        self.embeddings = vec![vec![0.; H]; CUES.len()];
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
        // Preserve the initial weights of older profiles. Added stimuli
        // start neutral on both a migrated and a newly seeded brain.
        for row in self.embeddings.iter_mut().take(18) {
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
                    + 0.41 * e.lived[i % 3]
                    + 0.24 * e.motives[i % e.motives.len()]
                    + 0.22 * e.emotions[i % 8]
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
        for (i, (w, input)) in self.policy[e.action].iter_mut().zip(e.inputs).enumerate() {
            let (low, high) = if i < 3 { (0.55, 1.45) } else { (-3., 3.) };
            *w = (*w + 0.009 * err * input.clamp(-1., 1.)).clamp(low, high);
        }
        self.steps += 1;
        e.reward - pred
    }
    pub fn retarget_play(&mut self, cue: &str) {
        let pref = self.affinity(cue);
        if let Some((name, e)) = self.pending.as_mut() {
            *name = cue.into();
            e.cue = CUES.iter().position(|&n| n == cue).unwrap_or(4);
            e.input[7] = pref;
            self.reason = cue.into();
        }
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
        if matches!(
            cue.as_str(),
            "pointer" | "laser" | "feather" | "yarn" | "motion"
        ) {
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
    pub fn wishes(&self) -> [f32; WISHES.len()] {
        let d = self.needs.drives;
        [
            1. - self.needs.food,
            1. - self.needs.water,
            1. - self.energy,
            d.company,
            d.play,
            d.wander,
            d.explore,
            d.mark,
        ]
    }

    // The score also contains an indirect, nonlinear recurrent term. These
    // are only the direct signed contributions, with the current learned gain.
    pub fn emotion_influences(&self, action: Act) -> [f32; 8] {
        let gain = self
            .needs
            .memory
            .policy
            .get(action as usize)
            .map_or(1., |row| row[2]);
        self.affect.components(action).map(|v| gain * v)
    }
    pub fn restore_profile(&mut self, seed: u64, traits: [f32; 3], female: bool) {
        let fresh = self.needs.memory.traits.iter().all(|&x| x == 0.);
        self.restore(seed, traits);
        // Small independent priors for new characters. The breed and each
        // individual's draw remain stronger. Never reapply on reload.
        if fresh {
            let delta = if female {
                [-0.01, -0.035, 0.04, 0.055, -0.07, 0.]
            } else {
                [0.01, 0.035, -0.04, -0.055, 0.07, 0.]
            };
            for (v, d) in self.needs.memory.traits.iter_mut().zip(delta) {
                *v = (*v + d).clamp(0.03, 0.98);
            }
        }
    }
    pub fn restore(&mut self, seed: u64, traits: [f32; 3]) {
        self.needs
            .memory
            .init(seed, traits[0], traits[1], traits[2]);
        self.bond.init();
        let elapsed = if self.date > 0. && !self.paused {
            (now() - self.date).clamp(0., 365. * 86400.)
        } else {
            0.
        };
        if self.affect.causes[1].is_empty() {
            self.affect.levels[1] = self.trust;
        }
        self.absent(elapsed);
        let b = &mut self.needs.memory;
        b.signals[..5].copy_from_slice(&[
            1. - self.needs.food,
            1. - self.needs.water,
            self.energy,
            self.trust,
            self.stimulation.min(1.),
        ]);
    }
    pub fn absent(&mut self, elapsed: f64) {
        let active = elapsed.clamp(0., 28800.);
        self.tick(active as f32, 0., true);
        self.bond.burn(elapsed - active, self.needs.food);
        self.bond.elapse(elapsed - active);
    }
    pub fn tick(&mut self, dt: f32, effort: f32, sleep: bool) {
        if let Some((_, age)) = &mut self.call_trace {
            *age += dt;
            if *age > 12. {
                self.call_trace = None;
            }
        }
        self.needs.drives.tick(dt, self.needs.memory.traits, sleep);
        let d = dt * (1. + effort * 0.55);
        self.bond.elapse(dt as f64);
        self.bond.burn(d as f64, self.needs.food);
        self.needs.food = (self.needs.food - d / 21600.).max(0.);
        self.needs.water = (self.needs.water - d / 14400.).max(0.);
        let unwind = (self.needs.cooldown - 64.).clamp(0., dt);
        self.needs.cooldown = (self.needs.cooldown - dt).max(0.);
        self.energy = (self.energy
            + dt * if sleep {
                if dt > 60. {
                    1. / 3600.
                } else {
                    0.0075
                }
            } else {
                -0.00034 - effort * 0.0036
            })
        .clamp(0., 1.);
        self.stimulation = (self.stimulation - dt * 0.046 - unwind * 0.028).max(0.);
        // A series of gentle strokes can be enough even when none is irritating.
        self.touch_load *= (-dt / 48. - unwind / 30.).exp();
        self.affect.tick(dt, self.trust, self.wishes());
    }
    pub fn learn(&mut self, reward: f32) {
        let b = &mut self.needs.memory;
        if b.pending.is_none() {
            return;
        }
        // A recent approach receives delayed credit for the first real
        // encounter. Keep that association distinct from pointer accuracy
        // and from the immediate reward, which drives the emotions once.
        if b.pending.as_ref().is_some_and(|(cue, _)| {
            matches!(
                cue.as_str(),
                "head"
                    | "back"
                    | "tail"
                    | "belly"
                    | "food"
                    | "water"
                    | "pointer"
                    | "laser"
                    | "yarn"
                    | "feather"
                    | "lift"
                    | "fall"
            )
        }) {
            if let Some((trace, age)) = self.call_trace.take() {
                let current = b.pending.replace(("call".into(), trace));
                b.learn(reward * (1. - age / 18.).max(0.));
                b.pending = current;
            }
        }
        b.learn(reward);
        let cue = b.last.as_deref().unwrap_or("");
        self.bond.outcome(cue, reward, &b.context);
        let state = &mut self.affect;
        state.pulse(3, (b.error.abs() - 0.25).max(0.) * 0.46, cue);
        if reward > 0. {
            state.pulse(0, 0.57 * reward, cue);
            if matches!(cue, "head" | "back" | "food" | "water" | "lift") {
                state.pulse(1, 0.28 * reward, cue);
            }
        } else if matches!(cue, "belly" | "tail" | "head" | "back" | "lift") {
            state.pulse(5, -reward * 0.97, cue);
            state.pulse(6, -reward * 0.64, cue);
        } else {
            state.pulse(4, -reward * 0.61, cue);
        }
    }
    pub fn choose(&mut self, cue: &str, novelty: f32, near: f32, allowed: &[Act]) -> Act {
        let b = &mut self.needs.memory;
        let pref = b.affinity(cue);
        let f = 1. - self.needs.food;
        let w = 1. - self.needs.water;
        let [safe, contact] = self.bond.axes();
        let [cur, social, play, patience, bold, appetite] = b.traits;
        let social = (social + 0.53 * contact).clamp(0., 1.);
        let trust = (self.trust + safe * 0.68).clamp(0., 1.);
        let load = self.stimulation.min(1.);
        let x = [
            f,
            w,
            self.energy,
            trust,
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
        let drives = self.needs.drives;
        let natural =
            matches!(cue, "edge" | "floor" | "rest" | "food" | "water") && allowed.contains(&Sleep);
        let mut e = Experience {
            motives: drives.signals(),
            lived: [safe, contact, self.bond.condition as f32],
            emotions: self.affect.levels,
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
        let mut features = [[0.; 6]; A];
        for &a in allowed {
            let prior = match a {
                Explore => 1.2 * novelty + cur + bold * 0.6 + self.energy * 0.8 - 0.65 + pref,
                Walk => 0.48 + self.energy * 0.56,
                Look => 0.38 + cur * 0.5,
                Sleep => 2.2 - 3. * self.energy,
                Play => {
                    play + near + self.energy * 0.7 + pref - 0.85 - load
                        + (novelty - 0.4).max(0.) * 1.6
                }
                Cuddle => {
                    let safe = matches!(cue, "head" | "back");
                    let comfort =
                        0.24 + 0.31 * social + 0.31 * patience + 0.13 * trust + 0.10 * pref;
                    0.57 + social
                        + trust
                        + if safe {
                            pref * 0.52 + novelty * (1. - load) * 0.45
                                - 10. * (self.touch_load - comfort).max(0.)
                        } else {
                            pref
                        }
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
            let urge = match a {
                Walk if natural => (drives.wander - 0.44) * 1.5,
                Explore if natural => (drives.explore - 0.5) * 1.3,
                Sleep if natural => (0.44 - self.energy).max(0.) * 4.,
                Rub if natural => (drives.mark - 0.65) * 2.5,
                Cuddle if natural => (drives.company - 0.8) * 3.1 + 1.1,
                Play => (drives.play - 0.50) * 1.23,
                Ask => (f.max(w) - 0.65).max(0.) * 3.,
                _ => 0.,
            };
            // Walking off a ledge is distinct from escaping a touch.
            let feeling = if natural && a == Leave {
                0.
            } else {
                self.affect.components(a).iter().sum()
            };
            let row = a as usize;
            features[row] = [prior, urge, feeling, safe, contact, e.lived[2]];
            let score = dot(&b.policy[row], &features[row]) + 0.87 * dot(&b.output[row], &h).tanh()
                - habituation;
            ranked.push((a, score));
        }
        ranked.sort_by(|a, b| b.1.total_cmp(&a.1));
        let action = if natural
            && ranked.len() > 1
            && ranked[0].1 - ranked[1].1 < 0.44
            && (b.decision == Some(ranked[0].0) || fastrand::f32() < 0.24)
        {
            ranked[1].0
        } else {
            ranked[0].0
        };
        e.action = action as usize;
        e.inputs = features[e.action];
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
    fn new_motion_cue_preserves_previous_network_and_replay() {
        let mut original = cat(42);
        original.choose("head", 0.6, 0.8, &[Cuddle, Leave]);
        let b = &mut original.needs.memory;
        b.learn(0.7);
        b.embeddings.truncate(15);
        b.replay[0].cue = 15;
        let mut saved = serde_json::to_value(&original).unwrap();
        saved["needs"]["memory"]
            .as_object_mut()
            .unwrap()
            .remove("techniques");
        saved["needs"]["memory"]["replay"][0]
            .as_object_mut()
            .unwrap()
            .remove("motives");
        let mut restored: Cat = serde_json::from_value(saved).unwrap();
        restored.restore(987, [1.; 3]);
        let b = &mut restored.needs.memory;
        assert_eq!(b.replay[0].cue, unlabelled());
        assert_eq!(b.replay[0].motives, [0.; 5]);
        assert_eq!(b.steps, 1);
        assert_eq!(b.output, original.needs.memory.output);
        assert_eq!(&b.embeddings[..15], &original.needs.memory.embeddings);
        b.consolidate();
        assert_eq!(b.embeddings[15], vec![0.; H]);
        assert_eq!(b.technique_scores(0), [0.; 5]);
    }
    #[test]
    fn learns_strokes_by_context_and_height_and_restores_them() {
        let mut c = cat(41);
        let b = &mut c.needs.memory;
        for _ in 0..8 {
            b.context.fill(0.3);
            b.stroke_result(0, 3, true);
            b.context.fill(-0.3);
            b.stroke_result(0, 3, false);
        }
        assert!(b.technique_scores(0)[3] < -0.5);
        b.context.fill(0.3);
        let restored: Cat = serde_json::from_slice(&serde_json::to_vec(&c).unwrap()).unwrap();
        let b = &restored.needs.memory;
        assert!(b.technique_scores(0)[3] > 0.5);
        assert_eq!(b.technique_scores(0)[2], 0.);
        assert_eq!(b.technique_scores(2), [0.; 5]);
        assert_eq!(b.techniques[0][3].contacts, 8);
        assert_eq!(b.techniques[0][3].attempts, 16);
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

#[cfg(test)]
mod motivation_tests {
    use super::*;
    #[test]
    fn reported_emotion_contributions_are_the_learned_score_term() {
        let mut c = Cat::default();
        c.restore(84, [1.; 3]);
        c.affect.levels = [0.71, 0.63, 0.88, 0.36, 0.18, 0.39, 0.93, 0.49];
        for action in WISHES {
            // Isolate this feature from the recurrent output and other priors.
            let row = action as usize;
            c.needs.memory.output[row].fill(0.);
            c.needs.memory.policy[row] = [0., 0., 1.27, 0., 0., 0.];
            c.choose("pointer", 0.7, 0.8, &[action]);
            let parts = c.emotion_influences(action);
            assert!(parts.iter().any(|v| v.abs() > 0.01));
            let (_, score) = c.needs.memory.ranked[0];
            assert!((parts.iter().sum::<f32>() - score).abs() < 1e-5);
        }
        let v = c.emotion_influences(Cuddle);
        assert!(v[1] > 0. && v[5] < 0.);
        assert!((v[2] + v[6] + 1.27 * 2.45).abs() < 1e-5);
    }

    #[test]
    fn needs_set_bounded_moods_without_fabricating_experiences() {
        let mut c = Cat::default();
        c.restore(100, [1.; 3]);
        c.tick(3., 0., false);
        assert_eq!(c.affect.levels[7], 0.);
        assert_eq!(c.affect.levels[4], 0.);
        c.needs.food = 0.;
        c.needs.drives.company = 1.;
        c.tick(60., 0., false);
        assert_eq!(c.affect.causes[7], "hunger");
        assert_eq!(c.affect.causes[4], "company");
        assert!(c.emotion_influences(Eat)[7] > 0.);
        let mut fine = c.clone();
        c.tick(60., 0., false);
        for _ in 0..3600 {
            fine.tick(1. / 60., 0., false);
        }
        for (i, limit) in [(7, 0.29), (4, 0.16)] {
            assert!(c.affect.levels[i] <= limit);
            assert!((fine.affect.levels[i] - c.affect.levels[i]).abs() < 0.001);
        }
        c.affect.pulse(7, 0.92, "laser");
        c.tick(1., 0., false);
        assert_eq!(c.affect.causes[7], "laser");
        c.needs.food = 1.;
        c.needs.drives = Drives::default();
        c.tick(150., 0., true);
        assert!(c.affect.levels[7] < 0.005 && c.affect.levels[4] < 0.005);
        assert!(c.affect.causes[7].is_empty() && c.affect.causes[4].is_empty());
        assert_eq!(fine.needs.memory.count, 0);
    }

    #[test]
    fn relief_is_gradual_and_survives_restart() {
        let mut d = Drives {
            company: 0.97,
            play: 0.82,
            ..Default::default()
        };
        d.satisfy(Cuddle, 0.68);
        d.satisfy(Play, 0.53);
        let mut fine = d;
        d.tick(1., [0.5; 6], false);
        assert!(d.company > 0.90 && d.play > 0.76);
        let mut d: Drives = serde_json::from_slice(&serde_json::to_vec(&d).unwrap()).unwrap();
        d.tick(29., [0.5; 6], false);
        for _ in 0..1800 {
            fine.tick(1. / 60., [0.5; 6], false);
        }
        assert!((d.company - fine.company).abs() < 0.001 && (d.play - fine.play).abs() < 0.001);
        assert!(d.company < 0.44 && d.play < 0.52);
        d.tick(60., [0.5; 6], false);
        assert!(d.company < 0.49 && d.play < 0.60);
    }
    #[test]
    fn calls_get_one_delayed_outcome_without_fake_hunts() {
        let mut c = Cat::default();
        c.restore(81, [1.; 3]);
        for reward in [0.85, -0.8] {
            c.choose("call", 1., 1., &[Play]);
            c.call_trace = c.needs.memory.pending.take().map(|(_, e)| (e, 0.));
            c.tick(2., 0., false);
            c.choose("head", 1., 1., &[Cuddle]);
            c.learn(reward);
            assert!(c.needs.memory.affinity("call") * reward > 0.);
            assert!(c.call_trace.is_none());
            assert_eq!(c.needs.memory.attempts, 0);
        }
        let mut saved: Cat = serde_json::from_slice(&serde_json::to_vec(&c).unwrap()).unwrap();
        saved.restore(1, [1.; 3]);
        assert_eq!(
            saved.needs.memory.affinity("call"),
            c.needs.memory.affinity("call")
        );
        assert_eq!(saved.needs.memory.count, 4);
        saved.choose("call", 1., 1., &[Play]);
        saved.call_trace = saved.needs.memory.pending.take().map(|(_, e)| (e, 0.));
        saved.tick(13., 0., false);
        assert!(saved.call_trace.is_none());
    }
}
