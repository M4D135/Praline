use crate::{
    brain::{Act::*, Cat},
    gesture::{Call, Stroke, Variety},
    surface::*,
};
use serde::{Deserialize, Serialize};
#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Settings {
    pub id: String,
    pub female: bool,
    pub size: f32,
    pub sound: bool,
    pub desktop: bool,
    pub windows: bool,
    pub inside: bool,
    pub toy: usize,
    pub motion: bool,
    pub auto_check: bool,
    pub awake: bool,
    pub single_space: bool,
    pub panel: Option<[f32; 2]>,
    pub frames: [Option<[f32; 3]>; 6],
    pub floating: u8,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            id: "Maine".into(),
            female: false,
            size: 1.6,
            sound: true,
            desktop: true,
            windows: true,
            inside: false,
            toy: 0,
            motion: false,
            auto_check: true,
            awake: false,
            single_space: false,
            panel: None,
            frames: [None; 6],
            floating: 0,
        }
    }
}
pub const TOYS: [&str; 4] = ["pointer", "laser", "yarn", "feather"];
#[derive(Clone, Copy, Debug)]
pub struct Move {
    pub clip: &'static str,
    pub time: f32,
    pub x: f32,
    pub edge: Edge,
}
pub struct Life {
    pub cat: Cat,
    pub cfg: Settings,
    pub area: Rect,
    pub depth: crate::depth::Depth,
    pub edges: Vec<Edge>,
    pub floor: Edge,
    pub ground: Edge,
    pub x: f32,
    pub y: f32,
    pub dir: f32,
    pub phase: f32,
    pub variant: usize,
    pub intent: crate::limbs::gait::Intent,
    pub sound: Option<&'static str>,
    pub aim: [f32; 2],
    pub tick: f32,
    pub active: Move,
    pub food: Option<(&'static str, f32, f32)>,
    pub held: bool,
    pub ball: [f32; 2],
    pub speed: [f32; 2],
    pending_meal: Option<(&'static str, bool)>,
    pending_call: Option<Rect>,
    fall_origin: Option<(&'static str, f32)>,
    last_loss: f32,
    prev_distance: Option<[f32; 2]>,
    ball_grabbed: bool,
    queue: std::collections::VecDeque<Move>,
    start: [f32; 2],
    pub pause: bool,
    pub reachable: usize,
    visited: Vec<Edge>,
    next_play: f32,
    next_ask: f32,
    stroke: Stroke,
    styles: [Variety; 6],
    mint_styles: Variety,
    groom_styles: Variety,
    mint_style: usize,
    caresses: crate::limbs::petting::Memory,
    last_pet: f32,
    pleasure: f32,
    last_hug: f32,
    last_call: f32,
    last_reply: f32,
    supper: Variety,
    call: Call,
    next_call: f32,
    call_until: f32,
    invited: bool,
    strikes: [Variety; 3],
    bounce: Option<usize>,
    pointer_ready: bool,
    pub over_cat: bool,
    hit: bool,
    last_toy: [f32; 2],
    next_invite: f32,
    last_notice: f32,
    last_mark: Option<Edge>,
    last_arrival: f32,
    last_groom: f32,
    explore_after: f32,
    last_warning: f32,
    motion_goal: Option<[f32; 2]>,
    last_motion: f32,
    pub save_error: bool,
    #[cfg(target_os = "macos")]
    pub motion_ready: bool,
    #[cfg(any(test, target_os = "macos"))]
    pub motion_count: u64,
}
impl Life {
    pub fn toggle_sound(&mut self) {
        self.cfg.sound ^= true;
        self.sound = None;
    }
    pub fn new(cat: Cat, cfg: Settings, area: Rect) -> Self {
        let floor = Edge {
            x: area.x,
            end: area.right(),
            y: area.bottom(),
        };
        let x = area.x + area.w * 0.57;
        Self {
            cat,
            cfg,
            area,
            edges: vec![],
            depth: Default::default(),
            floor,
            ground: floor,
            x,
            y: floor.y,
            dir: 1.,
            phase: 0.,
            variant: 0,
            sound: None,
            aim: [48., 44.],
            tick: 0.,
            active: Move {
                clip: "idle",
                time: 0.72,
                x,
                edge: floor,
            },
            food: None,
            held: false,
            ball: [x + 180., floor.y - 60.],
            speed: [-145., 0.],
            pending_meal: None,
            pending_call: None,
            fall_origin: None,
            last_loss: -100.,
            prev_distance: None,
            ball_grabbed: false,
            queue: Default::default(),
            start: [x, floor.y],
            pause: false,
            reachable: 0,
            visited: vec![],
            next_play: 0.,
            next_ask: 25.,
            stroke: Stroke::default(),
            styles: Default::default(),
            mint_styles: Default::default(),
            groom_styles: Default::default(),
            mint_style: 0,
            caresses: Default::default(),
            last_pet: -10.,
            intent: Default::default(),
            pleasure: 0.,
            last_hug: -60.,
            last_call: -60.,
            last_reply: -60.,
            supper: Variety::default(),
            call: Call::default(),
            next_call: 0.,
            call_until: 0.,
            invited: false,
            strikes: Default::default(),
            bounce: None,
            pointer_ready: false,
            over_cat: false,
            hit: false,
            last_toy: [0., 0.],
            next_invite: 20.,
            last_notice: -50.,
            last_mark: None,
            last_arrival: -10.,
            last_groom: -60.,
            explore_after: 0.,
            last_warning: -100.,
            motion_goal: None,
            last_motion: -10.,
            save_error: false,
            #[cfg(target_os = "macos")]
            motion_ready: false,
            #[cfg(any(test, target_os = "macos"))]
            motion_count: 0,
        }
    }
    pub fn scan(&mut self, area: Rect, edges: Vec<Edge>) {
        let prev_floor = self.floor;
        self.area = area;
        self.floor = Edge {
            x: area.x,
            end: area.right(),
            y: area.bottom(),
        };
        self.edges = edges;
        let s = self.cfg.size;
        self.reachable = self
            .edges
            .iter()
            .filter(|e| !e.nearby(self.ground) && e.reachable(self.ground, s))
            .count();
        if self.held || self.pause {
            return;
        }
        if self.ground == prev_floor {
            self.ground = self.floor
        }
        self.x = self.floor.at(self.x, s);
        let available = |edge: Edge| {
            std::iter::once(self.floor)
                .chain(self.edges.iter().copied())
                .find(|e| e.nearby(edge))
        };
        if !matches!(self.active.clip, "jump" | "bound" | "fall") {
            if let Some(now) = available(self.ground).filter(|e| e.supports(self.x, 12. * s)) {
                self.ground = now;
                self.y = now.y;
                if matches!(self.active.clip, "walk" | "run" | "sprint" | "stalk")
                    && !now.supports(self.active.x, 20. * s)
                {
                    self.stop();
                    self.wait("look", 0.45);
                    self.next();
                    return;
                }
            } else {
                let origin = self.y;
                // Ignore momentary, unstable AX surfaces and rapid reflow.
                let lost = self.ground != self.floor
                    && self.tick - self.last_arrival > 0.85
                    && self.tick - self.last_loss > 12.;
                self.drop();
                if lost {
                    self.fall_origin = Some(("lost", origin));
                }
                return;
            }
            if self
                .queue
                .iter()
                .any(|m| available(m.edge).is_none_or(|e| !e.supports(m.x, 12. * s)))
                || self.food.is_some_and(|(_, x, y)| {
                    !self.ground.supports(x, 20. * s) || (self.y - y).abs() > 5.
                })
            {
                self.stop();
                self.wait("look", 0.35);
                self.next();
                return;
            }
        }
        let fresh = self
            .edges
            .iter()
            .any(|e| e.reachable(self.ground, s) && !self.visited.iter().any(|v| e.nearby(*v)));
        if self.ground == self.floor
            && !self.stroke.touching
            && self.tick > self.next_call
            && self.tick >= self.explore_after
            && fresh
            && self.food.is_none()
            && self.cat.energy > 0.32
            && self.queue.is_empty()
            && matches!(self.active.clip, "idle" | "look")
            && self.tick - self.last_pet > 1.5
        {
            self.phase = 1.;
        }
    }
    fn push(&mut self, clip: &'static str, time: f32, x: f32, edge: Edge) {
        self.queue.push_back(Move {
            clip,
            time: time.max(0.06),
            x,
            edge,
        })
    }
    fn wait(&mut self, clip: &'static str, d: f32) {
        let (x, e) = self
            .queue
            .back()
            .map(|m| (m.x, m.edge))
            .unwrap_or((self.x, self.ground));
        self.push(clip, d, x, e)
    }
    fn rise(&mut self) {
        match self.active.clip {
            "sleep" => self.wait("uncurl", 1.05),
            "loaf" => self.wait("rise", 0.85),
            _ => (),
        }
    }
    fn turn(&mut self, x: f32) {
        if (x - self.x) * self.dir < -4. {
            self.wait("turn", 0.44)
        }
    }
    fn walk(&mut self, x: f32, clip: &'static str) {
        let s = self.cfg.size;
        let dest = self.ground.at(x, s);
        self.turn(dest);
        let d = (dest - self.x).abs() / s;
        if d > 4. {
            let speed = match clip {
                "sprint" => 358.,
                "run" => 274.,
                "stalk" => 52.,
                _ => 97.,
            };
            self.push(
                clip,
                d / (speed * (0.74 + 0.4 * self.cat.needs.memory.traits[4])) + 0.14,
                dest,
                self.ground,
            )
        }
    }
    fn jump(&mut self, e: Edge) {
        let s = self.cfg.size;
        let dest = e.at(
            self.x
                + if self.x < (e.x + e.end) / 2. {
                    91.
                } else {
                    -91.
                } * s,
            s,
        );
        let dx = (dest - self.x) / s;
        let dy = (self.y - e.y) / s;
        if dx.abs() > 212. {
            self.walk(dest - dx.signum() * 114. * s, "run")
        } else {
            self.turn(dest)
        }
        let effort = (dy.abs() / 305.).min(1.);
        let load = 0.3 + 0.24 * effort + fastrand::f32() * 0.105;
        // Sight the actual edge after the last approach step. A running
        // take-off keeps its momentum. A drop gets a short look down.
        // An invitation already has a look of its own. Only add the
        // assessment when exploring independently or leaving a ledge.
        if dx.abs() <= 212.
            && dy.abs() > 55.
            && self.pending_meal.is_none()
            && matches!(self.cat.needs.memory.decision, Some(Explore | Leave))
            && self.queue.back().is_none_or(|m| m.clip != "look")
        {
            let pause = if dy > 0. { 0.22 + 0.21 * effort } else { 0.19 };
            self.wait("look", pause + 0.16 * fastrand::f32());
        }
        self.wait("launch", load);
        self.push(
            if dy.abs() < 80. { "bound" } else { "jump" },
            0.44 + 0.27 * effort,
            dest,
            e,
        );
        self.wait("land", 0.34 + effort * 0.08);
    }
    fn stop(&mut self) {
        self.pending_call = None;
        self.fall_origin = None;
        self.food = None;
        self.motion_goal = None;
        self.bounce = None;
        self.call_until = 0.;
        self.invited = false;
        self.queue.clear();
        self.cat.needs.memory.pending = None;
        self.hit = false;
    }
    fn next(&mut self) {
        let Some(m) = self.queue.pop_front() else {
            return;
        };
        self.prev_distance = None;
        let interest = self
            .cat
            .needs
            .memory
            .context
            .get(8)
            .copied()
            .unwrap_or_default();
        self.depth.plan(
            m,
            self.queue.front().copied(),
            self.x,
            self.y,
            self.cfg.size,
            interest,
        );
        self.active = m;
        self.intent = self.walk_intent(m.clip);
        if m.clip == "turn" {
            // A quick change of direction during play and a quiet turn
            // before a stroll have different amounts of preparation.
            if !matches!(
                self.queue.front().map(|m| m.clip),
                Some("sprint" | "run" | "focus" | "launch")
            ) {
                self.active.time = 0.63 + 0.14 * (1. - self.cat.energy);
            }
        }
        if m.clip == "walk" {
            self.active.time /= self.intent.speed();
        }
        self.phase = 0.;
        self.start = [self.x, self.y];
        if matches!(m.clip, "jump" | "bound" | "launch" | "land") {
            let target = if m.clip == "launch" {
                self.queue.front().copied().unwrap_or(m)
            } else {
                m
            };
            if m.clip != "land" {
                let d = (self.y - target.edge.y) / self.cfg.size;
                self.variant = if d > 140. {
                    2
                } else if d > 40. {
                    1
                } else if d < -140. {
                    4
                } else if d < -40. {
                    3
                } else {
                    0
                };
            }
        }
        if let ("bound", Some(v)) = (m.clip, self.bounce) {
            self.variant = v;
        }
        if matches!(m.clip, "loaf" | "sleep") {
            self.cat.needs.memory.consolidate()
        }
        if m.clip == "recoil" {
            self.sound = Some("Feulement")
        }
        if matches!(m.clip, "arch" | "nuzzle" | "rub" | "embrace") {
            self.sound = Some("Ronron")
        }
        if self.has_mint() && matches!(m.clip, "wriggle" | "launch") {
            self.cat.affect.pulse(0, 0.91, "mint");
            self.variant = self.mint_style;
        }
        if m.clip == "eager" || self.has_mint() && m.clip == "launch" {
            self.sound = Some("Miaou")
        }
    }
    pub fn recall(&mut self) {
        self.pause = false;
        self.stop();
        self.pending_meal = None;
        if self.held || self.airborne() {
            self.put_down();
            return;
        }
        if self.ground == self.floor {
            self.walk(self.area.w * 0.5, "run")
        } else {
            self.jump(self.floor)
        }
        self.wait("idle", 2.);
        self.next();
    }
    pub fn drop(&mut self) {
        if self.held && self.active.clip == "held" && self.phase * self.active.time > 0.6 {
            let held = self.phase * self.active.time;
            let reward =
                0.36 * self.cat.needs.memory.traits[3] - held * 0.095 - self.cat.stimulation;
            self.cat.learn(reward);
            self.cat.stimulation = (self.cat.stimulation + held * 0.044).min(1.3);
        }
        let cause = if self.held {
            Some(("fall", self.y))
        } else {
            self.fall_origin
        };
        self.held = false;
        self.stop();
        self.fall_origin = cause;
        self.x = self.floor.at(self.x, self.cfg.size);
        let below = self
            .edges
            .iter()
            .filter(|e| e.y >= self.y && e.supports(self.x, 22. * self.cfg.size))
            .min_by(|a, b| a.y.total_cmp(&b.y))
            .copied()
            .unwrap_or(self.floor);
        self.y = self.y.min(below.y);
        let x = below.at(self.x, self.cfg.size);
        self.push(
            "fall",
            ((below.y - self.y) / 1250.).sqrt().max(0.16),
            x,
            below,
        );
        self.wait("land", 0.32);
        self.next()
    }
    pub fn put_down(&mut self) {
        self.held = false;
        self.fall_origin = None;
        self.drop();
    }
    fn react_to_fall(&mut self, cue: &'static str, origin: f32) {
        let height = (self.y - origin) / self.cfg.size;
        let released = cue == "fall";
        let [_, _, _, patience, bold, _] = self.cat.needs.memory.traits;
        let threshold = if released { 92. + 52. * bold } else { 9. };
        if height <= threshold {
            return;
        }
        let memory = (-self.cat.needs.memory.affinity(cue)).max(0.);
        let severity =
            (if released { 0.35 } else { 0.29 } + (height - threshold) / 295. + 0.15 * memory)
                .min(1.);
        let c = &mut self.cat;
        c.affect.pulse(2, severity * (1. - 0.39 * bold), cue);
        c.affect.pulse(3, (severity + 0.29).min(1.), cue);
        c.affect.pulse(6, severity * (1. - 0.44 * patience), cue);
        c.trust = (c.trust - severity * if released { 0.12 } else { 0.052 }).max(0.);
        c.affect.levels[1] = c.trust;
        c.affect.causes[1] = cue.into();
        c.stimulation = (c.stimulation + 0.37 * severity).min(1.2);
        let action = c.choose(cue, severity, 0., &[Leave, Hiss]);
        c.learn(-severity);
        self.last_loss = self.tick;
        self.next_play = self.tick + 4. + 7. * severity;
        self.next_invite = self.tick + 34. + 60. * severity;
        self.variant = self.styles[2].pick(2);
        self.wait(if action == Hiss { "recoil" } else { "flick" }, 0.83);
        let dir = if self.pointer_ready {
            (self.x - self.last_toy[0]).signum()
        } else {
            -self.dir
        };
        self.walk(
            self.x + dir * self.cfg.size * (57. + 62. * severity),
            "walk",
        );
        self.wait("look", 1. + 1.2 * severity);
    }
    pub fn lift(&mut self) {
        self.pause = false;
        self.stop();
        self.held = true;
        let mood = self.cat.choose("lift", 0., 1., &[Cuddle, Leave, Hiss]);
        if mood == Hiss {
            self.sound = Some("Feulement")
        }
        self.wait("lift", if mood == Cuddle { 0.42 } else { 0.26 });
        self.wait("held", 120.);
        self.next();
    }
    pub fn touch(&mut self, hand: Option<[f32; 2]>, on_fur: bool, muzzle: [f32; 2]) {
        let ready = self.tick - self.last_pet >= if self.stroke.touching { 1.13 } else { 0.68 }
            && self.active.clip != "embrace"
            && self.tick - self.last_warning > 4.5
            && !self.pause
            && !self.held
            && (!self.airborne() || self.active.clip == "launch")
            && self.food.is_none();
        let event = self
            .stroke
            .sample(hand, self.tick, self.cfg.size, ready && on_fur);
        let Some([x, y]) = hand else {
            return;
        };
        self.next_play = self.next_play.max(self.tick + 1.25);
        self.last_toy = [x, y];
        self.call = Call::default();
        let u = (x - self.x) * self.dir / self.cfg.size;
        let v = (self.y - y) / self.cfg.size;
        if on_fur {
            self.aim = [u, v];
        }
        let Some(speed) = event else {
            return;
        };
        let front = u >= 14. || ((u - muzzle[0]).hypot(v - muzzle[1]) < 20. && v > 34.);
        let cue = if front {
            "head"
        } else if u < -37. {
            "tail"
        } else if v < 29. {
            "belly"
        } else {
            "back"
        };
        let preferred = if front && v < muzzle[1] - 3. {
            1
        } else if front && v > muzzle[1] + 6. {
            2
        } else if u < 0. {
            3
        } else {
            0
        };
        self.pet(cue, speed, preferred);
    }

    pub fn pet(&mut self, cue: &str, speed: f32, preferred: usize) {
        let disturbed = matches!(self.active.clip, "sleep" | "loaf");
        let sensitive = matches!(cue, "belly" | "tail");
        let rapid = ((speed - 45.) / 230.).clamp(0., 1.);
        let gap = self.tick - self.last_pet;
        self.pleasure *= (-gap.max(0.) / 4.5).exp();
        let repeated = gap < 1.6;
        self.last_pet = self.tick;
        self.stop();
        self.rise();
        let p = self.cat.needs.memory.traits[3];
        let stress = 0.034
            + rapid * 0.135
            + if sensitive { 0.25 } else { 0. }
            + if disturbed { 0.29 } else { 0. }
            + if repeated { 0.053 } else { 0. };
        self.cat.stimulation = (self.cat.stimulation + stress * (1.15 - p * 0.56)).min(1.3);
        let wary = self.cat.affect.wary().max(-self.cat.bond.axes()[0]);
        let calm = wary < 0.31 && !sensitive && self.cat.stimulation < 0.6 && rapid < 0.65;
        let allowed: &[_] =
            if self.cat.stimulation >= 0.91 && (sensitive || rapid > 0.67 || disturbed) {
                &[Leave, Hiss]
            } else {
                &[Cuddle, Leave]
            };
        let act = self.cat.choose(cue, 1. - rapid, 1., allowed);
        self.cat.touch_load = (self.cat.touch_load + 0.116 - 0.032 * p).min(1.3);
        if act == Cuddle && calm && !disturbed {
            self.pleasure += (0.56
                + 0.36 * self.cat.trust
                + 0.27 * self.cat.needs.memory.affinity(cue)
                + 0.25 * self.cat.affect.levels[0]
                + 0.16 * self.cat.bond.axes()[1])
                * (1. - rapid);
        } else {
            self.pleasure = 0.;
        }
        self.variant = if act == Cuddle || calm {
            let comfort = if act == Leave {
                0.05
            } else {
                0.28 + 0.44 * self.cat.trust
                    + 0.25 * self.cat.needs.memory.affinity(cue)
                    + 0.17 * self.pleasure.min(1.)
                    - 0.38 * self.cat.stimulation
            };
            self.caresses
                .choose(preferred, cue != "head", comfort, rapid)
        } else {
            self.styles[2].pick(preferred)
        };
        let v = self.variant;
        let reward = match act {
            Cuddle => {
                self.cat.trust = (self.cat.trust + 0.021 * (1. - rapid)).min(1.);
                if repeated
                    && self.pleasure > 1.82
                    && self.tick - self.last_hug > 15.
                    && self.ground.end - self.ground.x > 91. * self.cfg.size
                {
                    self.last_hug = self.tick;
                    self.pleasure = 0.;
                    self.wait("embrace", 3.3 + 0.62 * p + fastrand::f32() * 0.8);
                } else {
                    let clip = if cue == "head" { "nuzzle" } else { "arch" };
                    self.wait(
                        clip,
                        crate::limbs::petting::duration(v) + 0.24 * p - 0.18 * rapid
                            + 0.38 * fastrand::f32()
                            - 0.15,
                    );
                }
                0.75 - 0.47 * rapid
            }
            Hiss => {
                self.last_warning = self.tick;
                self.wait("recoil", 0.73 + v as f32 * 0.047);
                self.cat.trust = (self.cat.trust - 0.012).max(0.);
                -0.46
            }
            _ => {
                // Declining a quiet contact is not another bad experience.
                self.wait(
                    if calm { "nuzzle" } else { "flick" },
                    0.92 + 0.06 * (v % 5) as f32,
                );
                if wary >= 0.31 {
                    self.walk(self.x - self.dir * 64. * self.cfg.size, "walk");
                    0.
                } else if calm {
                    self.cat.trust = (self.cat.trust + 0.009).min(1.);
                    if self.cat.touch_load > 0.59 {
                        let side = if self.x < (self.ground.x + self.ground.end) * 0.5 {
                            1.
                        } else {
                            -1.
                        };
                        self.walk(self.x + side * 72. * self.cfg.size, "walk");
                    }
                    0.12
                } else {
                    -0.17
                }
            }
        };
        if act == Cuddle || calm {
            self.cat
                .needs
                .drives
                .satisfy(Cuddle, if act == Cuddle { 0.48 } else { 0.19 });
        }
        self.next_invite = self.tick + 60.;
        self.cat.learn(reward);
        self.next_play = self.tick + if self.tick == self.last_hug { 5. } else { 2. };
        self.next();
        if act != Cuddle && self.active.clip == "nuzzle" {
            self.sound = None;
        }
    }
    pub fn has_mint(&self) -> bool {
        matches!(self.food, Some(("mint", ..)))
    }

    fn catnip(&mut self, pos: f32, side: f32, roll: bool) {
        let s = self.cfg.size;
        let [curious, _, play, _, bold, _] = self.cat.needs.memory.traits;
        let lively = self.cat.energy * (0.6 + 0.4 * play);
        let style = self.mint_styles.weighted([
            if roll { 1. } else { 0.3 },
            lively,
            curious,
            if roll { bold } else { 1. },
            play,
        ]);
        self.mint_style = style;
        self.variant = style;
        let edge = self.ground;
        // A low ledge is fine for a roll. Leave space above the ears for a hop.
        let high = (edge.y - self.area.y) / s;
        let can_hop = high > 117.;
        let ahead = edge.at(pos + side * (40. + 27. * bold) * s, s);
        let away = edge.at(pos - side * (82. + 96. * lively) * s, s);
        let burst_first = matches!(style, 1 | 4);
        self.wait("nose", 0.48 + 0.26 * curious);
        if matches!(style, 2..=4) {
            self.wait("catch", 0.48 + 0.21 * (1. - play));
        }
        self.wait("rub", 0.85 + 0.29 * fastrand::f32());
        if !burst_first {
            self.roll_in_mint(lively, pos, side);
        }
        self.wait("alert", 0.18 + 0.31 * fastrand::f32());
        if can_hop {
            self.wait("launch", 0.20 + 0.08 * (1. - bold));
            self.push("bound", 0.42 + 0.085 * fastrand::f32(), ahead, edge);
            self.wait("land", 0.25);
        }
        let start = if can_hop { ahead } else { pos };
        let distance = (start - away).abs() / s;
        if distance > 36. {
            self.wait("turn", 0.32);
            self.push(
                "sprint",
                distance / (245. + 60. * lively) + 0.13,
                away,
                edge,
            );
            self.wait("alert", 0.21 + 0.35 * fastrand::f32());
            if burst_first || style == 2 {
                self.wait("turn", 0.33);
                self.push("run", (pos - away).abs() / s / 208. + 0.12, pos, edge);
            }
        }
        if burst_first {
            self.roll_in_mint(lively, pos, side);
        } else if style == 2 {
            self.wait("nose", 0.68);
        } else if style == 3 && can_hop {
            self.wait("launch", 0.23);
            self.push("bound", 0.39, away, edge);
            self.wait("land", 0.28);
        }
        self.wait("nuzzle", 0.76);
    }
    fn roll_in_mint(&mut self, lively: f32, pos: f32, side: f32) {
        // The chin retracts when the shoulders roll. Move the body into the
        // patch so the cheek keeps brushing the leaves as the paws fold.
        let contact = self
            .ground
            .at(pos + side * 15. * self.cfg.size, self.cfg.size);
        self.push("curl", 0.79, contact, self.ground);
        self.wait("wriggle", 2.80 - 0.76 * lively + 0.29 * fastrand::f32());
        self.push("uncurl", 0.79, pos, self.ground);
    }
    pub fn offer(&mut self, cue: &'static str, short: bool) {
        if self.held || self.food.is_some() || cue == "mint" && self.cat.needs.cooldown > 0. {
            return;
        }
        self.pause = false;
        let s = self.cfg.size;
        if self.airborne() && !(self.active.clip == "land" && self.phase >= 1.) {
            self.pending_meal = Some((cue, short));
            return;
        }
        self.stop();
        if self.ground != self.floor && self.ground.end - self.ground.x < 172. * s {
            self.pending_meal = Some((cue, short));
            self.jump(self.floor);
            self.next();
            return;
        }
        let act = self.cat.choose(
            cue,
            0.8,
            1.,
            match cue {
                "food" => &[Eat, Look],
                "water" => &[Drink, Look],
                _ => &[Roll, Rub],
            },
        );
        self.rise();
        if act == Look {
            self.wait("sniff", 1.3);
            self.next();
            return;
        }
        let direction = if self.x < (self.ground.x + self.ground.end) / 2. {
            1.
        } else {
            -1.
        };
        let reach = if short { 48. } else { 44. };
        let room = (self.ground.end - self.ground.x) * 0.43;
        // Leave about two slow investigative strides before the first sniff.
        // Keep the longer run-up to a meal.
        let distance = if cue == "mint" { 138. } else { 204. };
        let x = (self.x + direction * (distance * s).min(room)).clamp(
            self.ground.x + (35. * s).min(room),
            self.ground.end - (35. * s).min(room),
        );
        let pos = self.ground.at(x - direction * reach * s, s);
        let side = direction;
        self.food = Some((cue, pos + side * reach * s, self.y));
        self.cat.affect.pulse(7, 0.86, cue);
        if cue == "food" {
            let b = &self.cat.needs.memory;
            let gusto = (0.69 * (1. - self.cat.needs.food)
                + 0.29 * b.traits[5]
                + 0.25 * b.affinity(cue)
                + 0.17 * self.cat.affect.levels[0]
                - 0.29 * self.cat.affect.wary())
            .clamp(0., 1.);
            self.variant = self.supper.pick(if gusto > 0.58 { 3 } else { 0 });
            self.wait("eager", 0.95 - 0.42 * gusto);
            if gusto > 0.51 {
                self.cat.affect.pulse(0, 0.42 * gusto, cue);
                self.wait(
                    if self.variant.is_multiple_of(2) {
                        "arch"
                    } else {
                        "alert"
                    },
                    0.52 + 0.23 * fastrand::f32(),
                );
            }
        }
        if (pos - self.x).abs() <= 4. * s && side != self.dir {
            self.wait("turn", 0.44)
        } else {
            let approach = if cue == "food" && (pos - self.x).abs() > 100. * s {
                "sprint"
            } else {
                "walk"
            };
            self.walk(pos, approach);
            if cue != "mint" {
                self.wait("idle", if approach == "sprint" { 0.31 } else { 0.23 });
            }
        }
        match act {
            Eat => {
                self.wait("eat", 5.2);
            }
            Drink => self.wait("drink", 6.),
            Roll | Rub => self.catnip(pos, side, act == Roll),
            _ => unreachable!("unsupported meal"),
        }
        self.next();
    }
    pub fn airborne(&self) -> bool {
        matches!(
            self.active.clip,
            "jump" | "bound" | "land" | "launch" | "fall"
        )
    }
    fn target(&self) -> [f32; 2] {
        [
            (self.last_toy[0] - self.x) * self.dir / self.cfg.size,
            (self.y - self.last_toy[1]) / self.cfg.size,
        ]
    }
    #[cfg(any(test, target_os = "macos"))]
    pub fn notice(&mut self, point: [f32; 2]) {
        if !self.cfg.motion
            || self.over_cat
            || self.cfg.toy != 0
            || self.tick - self.last_motion < 5.
            || self.tick < self.next_play
            || self.pause
            || self.held
            || self.airborne()
            || self.stroke.touching
            || self.food.is_some()
            || self.cat.needs.memory.pending.is_some()
            || !matches!(self.active.clip, "idle" | "look" | "walk" | "sniff" | "run")
        {
            return;
        }
        let s = self.cfg.size;
        let h = (self.y - point[1]) / s;
        if !(0.0..132.).contains(&h) || (point[0] - self.x).abs() > 146. * s {
            return;
        }
        self.last_motion = self.tick;
        self.motion_count += 1;
        self.pursue(point, false);
        self.motion_goal = Some(point);
    }
    // A call is a stimulus, not an order. Sample the margin of the current
    // policy. Ignoring a call preserves the ongoing action and its credit.
    fn accepts_call(&mut self) -> bool {
        if self.tick < self.next_call || self.active.clip == "embrace" {
            return false;
        }
        let previous = self.cat.needs.memory.pending.take();
        let decision = self.cat.needs.memory.decision;
        let act = self.cat.choose("call", 1., 1., &[Play, Look, Leave]);
        let b = &self.cat.needs.memory;
        let margin = b.ranked[0].1 - b.ranked[1].1;
        let social = b.traits[1] + 0.48 * self.cat.bond.axes()[1];
        let joy = self.cat.affect.levels[0];
        let weary = self.cat.affect.wary() + self.cat.stimulation * 0.52;
        let repeated = (-((self.tick - self.last_call) / 13.)).exp();
        let drowsy = match self.active.clip {
            "sleep" => 1.52,
            "loaf" => 0.65,
            "groom" => 0.51,
            _ => 0.,
        };
        let expectation = b.affinity("call");
        let interest = 0.36 * margin.tanh()
            + 0.34 * expectation
            + 0.42 * self.cat.energy
            + 0.23 * social
            + 0.16 * self.cat.needs.drives.company
            + 0.13 * joy
            - 0.8 * weary
            - 0.7 * repeated
            - drowsy;
        self.last_call = self.tick;
        self.next_call = self.tick + 1.6;
        self.call_until = 0.;
        let come = act == Play && fastrand::f32() < interest.clamp(0., 0.96);
        if !come {
            let b = &mut self.cat.needs.memory;
            b.pending = previous;
            b.decision = decision;
            self.next_play = self.next_play.max(self.tick + 2.7);
            return false;
        }
        self.cat.call_trace = b.pending.as_ref().map(|(_, sample)| (sample.clone(), 0.));
        let voice = 0.15 * expectation
            + 0.22 * social
            + 0.21 * joy
            + 0.14 * margin.tanh()
            + 0.13 * self.cat.trust
            - 0.5 * weary;
        if self.tick - self.last_reply > 11. && fastrand::f32() < voice.clamp(0., 0.76) {
            self.last_reply = self.tick;
            self.sound = Some("Miaou");
        }
        true
    }
    pub fn call_from_panel(&mut self, panel: Rect) {
        if self.held || self.food.is_some() || self.pending_meal.is_some() {
            return;
        }
        self.pause = false;
        if self.airborne() && !(self.active.clip == "land" && self.phase >= 1.) {
            self.pending_call = Some(panel);
            return;
        }
        if !self.accepts_call() {
            return;
        }
        self.stop();
        self.next_play = self.tick + 4.;
        self.next_call = self.tick + 1.6;
        let s = self.cfg.size;
        let left = panel.x - self.ground.x;
        let right = self.ground.end - panel.right();
        let pos = if left > right {
            panel.x - 60. * s
        } else {
            panel.right() + 60. * s
        };
        self.rise();
        self.wait("look", 0.33);
        self.walk(pos, "run");
        self.wait("invite", 1.82);
        self.next();
    }
    fn pursue(&mut self, point: [f32; 2], called: bool) {
        if self.held
            || self.pause
            || self.food.is_some()
            || self.stroke.touching
            || self.active.clip == "embrace"
        {
            return;
        }
        if self.airborne() {
            if called {
                self.call_until = self.tick + 2.45;
            }
            return;
        }
        if called && (self.tick < self.next_call || self.tick - self.last_pet < 0.7) {
            return;
        }
        if !called
            && (self.over_cat && self.cfg.toy == 0
                || self.tick < self.next_play
                || self.cat.needs.memory.pending.is_some()
                || matches!(
                    self.active.clip,
                    "loaf" | "sleep" | "turn" | "nuzzle" | "arch" | "recoil" | "flick" | "groom"
                ))
        {
            return;
        }
        let s = self.cfg.size;
        let dx = (point[0] - self.x) / s;
        let dy = (self.y - point[1]) / s;
        if !called && (!(-4.0..140.).contains(&dy) || dx.abs() > 150.) {
            return;
        }
        if called && !self.accepts_call() {
            return;
        }
        let accepted = if called {
            self.cat.needs.memory.pending.take()
        } else {
            None
        };
        self.stop();
        self.cat.needs.memory.pending = accepted;
        if called {
            self.cat.needs.memory.retarget_play(TOYS[self.cfg.toy]);
        }
        self.rise();
        self.last_toy = point;
        if called {
            self.next_call = self.tick + 1.4;
            self.call_until = 0.;
            // If called at another height, approach the closest real support.
            // Re-evaluate the pointer on landing, never climb a blank wall.
            if !(-8.0..140.).contains(&dy) {
                let score = |e: Edge| {
                    ((e.y - point[1]) - 48. * s).abs() + 0.58 * (point[0] - e.at(point[0], s)).abs()
                };
                if let Some(e) = self
                    .edges
                    .iter()
                    .copied()
                    .chain([self.floor])
                    .filter(|e| {
                        !e.nearby(self.ground)
                            && e.reachable(self.ground, s)
                            && score(*e) + 32. * s < score(self.ground)
                    })
                    .min_by(|a, b| score(*a).total_cmp(&score(*b)))
                {
                    self.wait("look", 0.34);
                    self.jump(e);
                    self.call_until = self.tick + 6.;
                    self.next();
                    return;
                }
            }
        }
        let scene = self.tick == self.last_motion && !called;
        let cue = if scene { "motion" } else { TOYS[self.cfg.toy] };
        self.cat
            .affect
            .pulse(7, if called { 0.75 } else { 0.44 }, cue);
        let near = if called { 1. } else { 1. - dx.abs() / 280. };
        let act = if called {
            Play
        } else {
            self.cat.choose(
                cue,
                if scene || self.cfg.toy != 0 {
                    0.86
                } else {
                    0.4
                },
                near,
                &[Play, Look],
            )
        };
        self.next_play = self.tick
            + if act == Look {
                1.3
            } else if self.cfg.toy == 0 {
                3.1
            } else {
                1.45
            };
        self.invited = called || self.cfg.toy != 0;
        self.variant = self.styles[3].pick(if called { 1 } else { 0 });
        self.wait("focus", [0.29, 0.43, 0.33, 0.51, 0.38][self.variant]);
        self.next();
    }
    fn pursue_from_landing(&mut self) {
        self.stop();
        self.invited = true;
        self.next_call = self.tick + 1.4;
        self.cat.choose(TOYS[self.cfg.toy], 1., 1., &[Play, Look]);
        self.wait("focus", 0.39);
        self.next();
    }
    fn track(&mut self, approach: bool) {
        let s = self.cfg.size;
        let [dx, dy] = self.target();
        let play = self.cat.needs.memory.decision == Some(Play);
        let point = self.last_toy;
        if approach && (play || self.invited) && (self.invited || dx.abs() < 170.) {
            let stand_off = if dy > 62. { 38. } else { 47. };
            if dx.abs() > stand_off + 9. {
                let dest = point[0] - (dx * self.dir).signum() * stand_off * s;
                self.walk(
                    dest,
                    if dx.abs() > 170. {
                        "run"
                    } else if self.variant == 1 {
                        "walk"
                    } else {
                        "stalk"
                    },
                );
            } else {
                self.turn(point[0]);
            }
            if !self.queue.is_empty() {
                return;
            }
        }
        // Check the actual target again after the approach. A petting hand
        // or a cursor that has already gone must not receive a blind swipe.
        if play && (23.0..=66.).contains(&dx) && (-3.0..=139.).contains(&dy) {
            let (clip, index) = if dy < 27. {
                ("catch", 0)
            } else if dy > 61. {
                ("reach", 2)
            } else {
                ("swat", 1)
            };
            let mut scores = self.cat.needs.memory.technique_scores(index);
            scores[if self.invited { 2 } else { 4 }] += 0.21;
            self.variant = self.strikes[index].weighted(scores);
            let duration = [0.78, 0.87, 1.04, 0.91, 0.76][self.variant];
            self.wait(
                clip,
                if clip == "reach" {
                    duration + 0.38
                } else {
                    duration
                },
            );
        } else {
            self.cat.needs.memory.pending = None;
            self.wait(
                if self.variant == 2 && dy < 20. {
                    "sniff"
                } else {
                    "look"
                },
                0.8 + 0.1 * self.variant as f32,
            );
        }
    }
    pub fn pointer(&mut self, p: [f32; 2], down: bool, dt: f32) -> [f32; 2] {
        let mut point = p;
        let s = self.cfg.size;
        if self.cfg.toy == 2 {
            let r = 15. * s;
            let last = self.ball;
            self.ball_grabbed =
                down && (self.ball_grabbed || (p[0] - last[0]).hypot(p[1] - last[1]) < r + 18.);
            if self.ball_grabbed {
                self.ball = [
                    p[0].clamp(self.area.x + r, self.area.right() - r),
                    p[1].min(self.floor.y - r),
                ];
                for i in 0..2 {
                    self.speed[i] = ((p[i] - last[i]) / dt.max(0.01)).clamp(-560., 560.)
                }
            } else {
                self.speed[1] += 1350. * dt;
                for i in 0..2 {
                    self.ball[i] += self.speed[i] * dt
                }
                let top = last[1] + r;
                let support = crossing(
                    self.edges.iter().copied().chain([self.floor]),
                    [last[0], top],
                    [self.ball[0], self.ball[1] + r],
                    0.,
                );
                if let Some((e, _)) = support.or_else(|| {
                    (self.ball[1] + r > self.floor.y).then_some((self.floor, self.ball[0]))
                }) {
                    self.ball[1] = e.y - r;
                    self.speed[1] = if self.speed[1] < 72. {
                        0.
                    } else {
                        -0.48 * self.speed[1]
                    };
                    self.speed[0] *= (-1.5 * dt).exp();
                }
                if self.ball[0] < self.area.x + r || self.ball[0] > self.area.right() - r {
                    self.speed[0] *= -0.85;
                    self.ball[0] = self.ball[0].clamp(self.area.x + r, self.area.right() - r)
                }
            }
            point = self.ball;
        } else if self.cfg.toy == 3 {
            point[1] += 25. * s;
            point[0] += (self.tick * 5.).sin() * 9. * s
        }
        let dx = point[0] - self.last_toy[0];
        let dy = point[1] - self.last_toy[1];
        let called = if down {
            self.call = Call::default();
            false
        } else {
            self.call.feed(p, self.tick)
        };
        let deferred = self.call_until > self.tick
            && !self.airborne()
            && !self.queue.iter().any(|m| m.clip == "launch");
        if !down && dx.hypot(dy) > 1. && self.pointer_ready {
            self.last_notice = self.tick;
        }
        if let Some(target) = self.motion_goal {
            if !called && !down {
                self.last_toy = target;
                self.aim = self.target();
                return point;
            }
        }
        if !down
            && (called || deferred || self.cfg.toy != 0 || self.pointer_ready && dx.hypot(dy) > 4.)
        {
            if deferred {
                self.next_call = 0.;
            }
            self.pursue(
                if called || deferred { p } else { point },
                called || deferred,
            );
        }
        self.pointer_ready = true;
        self.last_toy = point;
        self.aim = self.target();
        point
    }
    pub fn aim_now(&self) -> [f32; 2] {
        if let Some(("mint", x, _)) = self.food {
            return [
                ((x - self.x) * self.dir / self.cfg.size).clamp(-58., 58.),
                9.,
            ];
        }
        if matches!(self.active.clip, "look" | "launch") {
            if let Some(step) = self
                .queue
                .iter()
                .take(2)
                .find(|m| matches!(m.clip, "jump" | "bound"))
            {
                let x = (step.x - self.x) * self.dir / self.cfg.size;
                let rise = (self.y - step.edge.y) / self.cfg.size;
                return [x, 47. + (rise * 0.47).clamp(-46., 53.)];
            }
        }
        if self.cat.needs.memory.pending.is_some() && self.cat.needs.memory.decision == Some(Play) {
            self.target()
        } else {
            self.aim
        }
    }
    pub fn contact(&mut self, paw: [f32; 2], sweep: crate::art::Sweep) {
        if self.has_mint()
            || self.hit
            || !matches!(self.pose().0, "swat" | "catch" | "reach")
            || !(0.225..=0.76).contains(&self.phase)
        {
            return;
        }
        let q = glam::Vec2::from_array(paw) - glam::Vec2::from_array(self.aim);
        let prev = self
            .prev_distance
            .replace(q.to_array())
            .map(glam::Vec2::from_array)
            .unwrap_or(q);
        let d = q - prev;
        let radius = if self.cfg.toy == 2 { 15. } else { 7. };
        let fraction = sweep(prev.x, prev.y, d.x, d.y, radius);
        if !self.ball_grabbed && fraction >= 0. {
            self.hit = true;
            if self.cfg.toy == 2 {
                let normal = -(prev + d * fraction).normalize_or_zero();
                let force = if self.active.clip == "catch" {
                    235.
                } else {
                    328.
                };
                self.speed = [
                    self.dir * force * (0.72 + 0.38 * normal.x),
                    (-160. - normal.y * 112.).min(-48.),
                ];
            }
        }
    }
    fn decide(&mut self) {
        let s = self.cfg.size;
        let mut candidates: Vec<_> = self
            .edges
            .iter()
            .filter(|e| !e.nearby(self.ground) && e.reachable(self.ground, s))
            .filter(|e| !self.visited.iter().rev().take(2).any(|v| e.nearby(*v)))
            .copied()
            .collect();
        let seen = |e: Edge| self.visited.iter().any(|v| e.nearby(*v));
        // Prefer substantial changes in height over bouncing back and
        // forth between the border and the controls of the same editor.
        let score = |e: Edge| {
            (e.at(self.x, s) - self.x).abs() * 0.35
                + ((self.y - e.y) - 125. * s).abs()
                + if seen(e) { 1450. } else { 0. }
                + if (self.y - e.y).abs() < 27. * s {
                    285.
                } else {
                    0.
                }
        };
        candidates.sort_by(|&a, &b| score(a).total_cmp(&score(b)));
        let first = candidates.first().copied();
        let fresh = first.is_some_and(|e| !seen(e));
        let mut allowed = vec![Walk, Look, Sleep];
        if self.tick - self.last_groom >= 28. {
            allowed.push(Groom);
        }
        if self.ground.end - self.ground.x < 80. * s {
            allowed.retain(|a| *a != Walk);
        }

        if self.tick >= self.explore_after
            && first.is_some_and(|e| {
                fresh || self.ground == self.floor || (self.y - e.y).abs() >= 30. * s
            })
        {
            allowed.push(Explore)
        }
        let drives = self.cat.needs.drives;
        let familiar = self.last_mark.is_some_and(|e| e.nearby(self.ground));
        if drives.mark > if familiar { 0.82 } else { 0.44 } {
            allowed.push(Rub);
        }
        if self.cat.affect.wary() < 0.24
            && self.tick > self.next_invite
            && drives.company > 0.68 - 0.35 * self.cat.bond.axes()[1]
            && self.cat.stimulation < 0.42
        {
            allowed.push(Cuddle);
        }
        let [dx, dy] = self.target();
        if self.tick > self.next_play
            && !self.over_cat
            && drives.play > 0.66
            && self.tick - self.last_notice < 3.
            && (24.0..142.).contains(&dx.abs())
            && (0.0..118.).contains(&dy)
        {
            allowed.push(Play);
        }
        if self.ground != self.floor && self.tick >= self.explore_after {
            allowed.push(Leave)
        }
        let hungry = self.cat.needs.food < self.cat.needs.water;
        let need = self.cat.needs.food.min(self.cat.needs.water);
        let ask = need < 0.28 && self.tick >= self.next_ask;
        if ask {
            allowed.push(Ask)
        }
        let cue = if fresh {
            "edge"
        } else if ask {
            if hungry {
                "food"
            } else {
                "water"
            }
        } else if self.ground != self.floor {
            "rest"
        } else {
            "floor"
        };
        let chosen = self.cat.choose(
            cue,
            if fresh { 1. } else { fastrand::f32() * 0.38 },
            0.,
            &allowed,
        );
        self.variant = self.styles[4].pick(fastrand::usize(..5));
        let b = &self.cat.needs.memory;
        match chosen {
            Cuddle => {
                self.next_invite = self.tick + 78. - 49. * self.cat.bond.axes()[1];
                if self.pointer_ready && self.tick - self.last_notice < 8. {
                    let dir = (self.last_toy[0] - self.x).signum();
                    let dist = ((self.last_toy[0] - self.x).abs() / s - 32.).clamp(0., 110.);
                    self.walk(self.x + dir * dist * s, "walk")
                }
                self.wait("invite", 2.4);
                self.wait("look", 1.3);
            }
            Play => {
                self.cat.needs.memory.retarget_play(TOYS[self.cfg.toy]);
                self.invited = false;
                self.next_play = self.tick + 3.;
                self.wait("focus", 0.45);
            }
            Explore => self.jump(first.unwrap()),
            Leave => self.jump(self.floor),
            Ask => {
                self.next_ask = self.tick + 245.;
                self.wait("eager", 1.25);
            }
            Sleep => {
                // Step clear of the edge before curling up if there is room.
                let middle = (self.ground.x + self.ground.end) * 0.5;
                if self.x - self.ground.x < 67. * s || self.ground.end - self.x < 67. * s {
                    self.walk(self.x + (middle - self.x).clamp(-76. * s, 76. * s), "walk");
                }
                let flat = self.variant.is_multiple_of(2);
                if flat {
                    self.wait("curl", 2.26 + 0.32 * fastrand::f32());
                } else {
                    self.wait("settle", 1.5);
                }
                self.wait(
                    if flat { "sleep" } else { "loaf" },
                    14. + 35. * (1. - self.cat.energy) + fastrand::f32() * 9.,
                );
                self.wait(if flat { "uncurl" } else { "rise" }, 1.12);
                self.wait("stretch", 1.5);
            }
            Groom => {
                self.last_groom = self.tick;
                self.variant = self.groom_styles.weighted([0.49, 0.38, 0.24, 0.28, 0.12]);
                self.wait("groom", 4.65 + self.variant as f32 * 0.26);
            }
            Rub => {
                if self.ground != self.floor {
                    self.walk(
                        if self.dir > 0. {
                            self.ground.end
                        } else {
                            self.ground.x
                        },
                        "walk",
                    );
                }
                self.wait("sniff", 0.45 + fastrand::f32() * 0.32);
                self.wait("mark", 1.64 + fastrand::f32() * 0.72)
            }
            Walk => {
                let left = self.x - self.ground.x;
                let right = self.ground.end - self.x;
                let side = if left.min(right) > 107. * s && fastrand::f32() < 0.45 {
                    self.dir
                } else if right > left {
                    1.
                } else {
                    -1.
                };
                let x = self.x + side * (115. + fastrand::f32() * 300.) * s;
                let investigate = self.variant < 2 && self.cat.energy > 0.34;
                let rush =
                    self.cat.energy > 0.45 && !investigate && b.traits[4] + fastrand::f32() > 1.27;
                self.walk(x, if rush { "run" } else { "walk" });
                if investigate {
                    self.wait("sniff", 1.17)
                } else {
                    self.wait("idle", 0.65);
                }
            }
            _ => self.wait(
                if self.variant.is_multiple_of(2) {
                    "look"
                } else {
                    "sniff"
                },
                1.44,
            ),
        }
        if !matches!(chosen, Explore | Sleep | Play | Rub) {
            self.cat.needs.memory.pending = None;
        }
        self.next();
    }
    fn finish(&mut self) {
        let clip = self.active.clip;
        if clip == "turn" {
            self.dir *= -1.
        }
        if matches!(clip, "jump" | "bound" | "fall") {
            let planned = self.active.edge;
            let Some(edge) = self
                .edges
                .iter()
                .copied()
                .chain([self.floor])
                .find(|e| e.nearby(planned) && e.supports(self.x, 22. * self.cfg.size))
            else {
                self.cat.learn(-0.48);
                self.drop();
                return;
            };
            self.ground = edge;
            self.last_arrival = self.tick;
            // Observe the new surroundings before another autonomous jump.
            // Direct calls, meals and loss of support remain responsive.
            self.explore_after = self.tick
                + 3.8
                + (1. - self.cat.needs.memory.traits[0]) * 6.
                + fastrand::f32() * 5.;
            self.y = edge.y;
            if edge != self.floor {
                let novel = !self.visited.iter().any(|e| e.nearby(edge));
                self.cat
                    .needs
                    .drives
                    .satisfy(Explore, if novel { 0.48 } else { 0.16 });
                self.visited.push(edge);
                if self.visited.len() > 7 {
                    self.visited.remove(0);
                }
            }
        }
        if clip == "fall" {
            if let Some((cue, origin)) = self.fall_origin.take() {
                self.react_to_fall(cue, origin);
            }
        }
        if clip == "land" {
            if let Some((kind, short)) = self.pending_meal.take() {
                self.offer(kind, short);
                return;
            }
            if let Some(panel) = self.pending_call.take() {
                self.call_from_panel(panel);
                return;
            }
        }
        if clip == "land" && self.cat.affect.wary() > 0.45 {
            self.call_until = 0.;
        }
        if clip == "land" && self.call_until > self.tick {
            self.next_call = 0.;
            self.pursue_from_landing();
            return;
        }
        let playing =
            self.cat.needs.memory.decision == Some(Play) && self.cat.needs.memory.pending.is_some();
        if playing {
            // Count each complete attempt once. A missed reach and a
            // successful rebound are two strokes but one play session.
            if let Some(height) = ["catch", "swat", "reach"]
                .iter()
                .position(|&c| c == self.pose().0)
            {
                self.cat
                    .needs
                    .memory
                    .stroke_result(height, self.variant, self.hit);
            }
        }
        if self.queue.is_empty()
            && (clip == "focus" || playing && matches!(clip, "turn" | "walk" | "stalk" | "run"))
        {
            self.track(clip == "focus");
        }
        if clip == "reach" && playing && !self.hit && self.invited {
            let [x, y] = self.target();
            if (23.0..=57.).contains(&x)
                && (105.0..=139.).contains(&y)
                && self.y - self.area.y > 155. * self.cfg.size
            {
                let dest = self.ground.at(
                    self.last_toy[0] - self.dir * 38. * self.cfg.size,
                    self.cfg.size,
                );
                self.bounce =
                    Some(self.strikes[2].weighted(self.cat.needs.memory.technique_scores(2)));
                self.wait("launch", 0.32);
                self.push("bound", 0.79, dest, self.ground);
                self.wait("land", 0.32);
            }
        }
        if !self.queue.is_empty() {
            self.next();
            return;
        }
        self.motion_goal = None;
        if clip == "mark" {
            self.last_mark = Some(self.ground);
            self.cat.needs.drives.satisfy(Rub, 0.94);
            self.cat.learn(0.38);
        } else if let Some((kind, _, _)) = self.food.take() {
            match kind {
                "food" => {}
                "water" => self.cat.needs.water = 1.,
                _ => {
                    self.cat.needs.cooldown = 90.;
                    self.cat.stimulation = 0.;
                    self.cat.touch_load *= 0.38;
                    self.cat.needs.drives.satisfy(Play, 0.71);
                    self.cat.affect.pulse(0, 0.69, "mint");
                    self.next_play = self.tick + 6.;
                    self.wait("settle", 1.17);
                    self.wait("loaf", 3.9 + fastrand::f32() * 3.);
                    self.wait("rise", 1.05);
                    self.sound = Some("Ronron");
                }
            }
            self.cat.trust = (self.cat.trust + 0.015).min(1.);
            self.cat.learn(0.87);
            if kind == "mint" {
                self.next();
                return;
            }
        } else if playing && (matches!(clip, "swat" | "catch" | "reach") || self.bounce.is_some()) {
            self.cat
                .needs
                .drives
                .satisfy(Play, if self.hit { 0.46 } else { 0.14 });
            self.bounce = None;
            self.cat.learn(if self.hit { 0.8 } else { -0.08 });
            let rest = if self.hit && self.variant.is_multiple_of(2) {
                "sniff"
            } else {
                "look"
            };
            self.hit = false;
            self.next_play = self.tick + if self.cfg.toy == 0 { 1.75 } else { 0.65 };
            self.wait(rest, 0.56 + fastrand::f32() * 0.72);
            self.next();
            return;
        } else if self.cat.needs.memory.decision == Some(Explore) && clip == "land" {
            self.cat.learn(0.42);
        } else if self.cat.needs.memory.decision == Some(Sleep) && clip == "stretch" {
            self.cat.learn((self.cat.energy - 0.44).clamp(0., 0.55));
        } else {
            self.cat.needs.memory.pending = None
        }
        if clip == "land" && self.ground != self.floor {
            self.variant = self.styles[5].pick(1);
            let clip = ["sniff", "look", "idle", "sniff", "look"][self.variant];
            self.wait(clip, 0.87 + fastrand::f32() * 1.23);
            self.next();
            return;
        }
        self.decide();
    }
    pub fn update(&mut self, dt: f32) {
        if self.pause {
            return;
        }
        self.tick += dt;
        if self.tick - self.last_arrival > 17. && !self.visited.is_empty() {
            self.visited.remove(0);
            self.last_arrival = self.tick;
        }
        let m = self.active;
        let clip = m.clip;
        self.cat.tick(
            dt,
            match clip {
                "run" | "sprint" | "jump" | "bound" => 1.,
                "walk" | "stalk" => 0.53,
                _ => 0.,
            },
            matches!(clip, "loaf" | "sleep"),
        );
        let previous_phase = self.phase;
        self.phase = (self.phase + dt / m.time).min(1.);
        if self.held {
            if clip == "lift" && self.phase >= 1. {
                self.next()
            }
            return;
        }
        let t = self.phase;
        let prev = [self.x, self.y];
        if self.has_mint() && matches!(clip, "curl" | "uncurl") {
            self.x = self.start[0] + (m.x - self.start[0]) * t * t * (3. - 2. * t);
        }
        if matches!(clip, "eat" | "drink") {
            let fill = |level: &mut f32| {
                *level += (1. - *level) * (dt / (m.time * (1. - t) + dt)).clamp(0., 1.)
            };
            if clip == "eat" {
                self.cat
                    .bond
                    .ingest(&mut self.cat.needs.food, 0.5 * (t - previous_phase))
            } else {
                fill(&mut self.cat.needs.water)
            }
        }
        if matches!(
            clip,
            "walk" | "run" | "sprint" | "stalk" | "fall" | "jump" | "bound"
        ) {
            let f = if self.airborne() {
                t
            } else {
                let a = (0.105 / m.time).min(0.31);
                if t < a {
                    0.5 * t * t / a / (1. - a)
                } else if t > 1. - a {
                    1. - 0.5 * (1. - t).powi(2) / a / (1. - a)
                } else {
                    (t - a * 0.5) / (1. - a)
                }
            };
            let f = if clip == "jump" && self.depth.climb.is_some() {
                let u = (t / 0.58).min(1.);
                u * u * (3. - 2. * u)
            } else {
                f
            };
            // Pause part way into a stalk, then close the remaining gap.
            // Retiming distance, rather than the feet, preserves all contacts.
            let f = if clip == "stalk" && m.time > 1.1 && matches!(self.variant, 0 | 3) {
                let q = if self.variant == 0 { 0.37 } else { 0.59 };
                let x = ((f - q) * 8.).clamp(-1., 1.);
                let offset = (1. - x * x).powi(3);
                f - 0.123 * x * offset
            } else {
                f
            };
            self.x = self.start[0] + (m.x - self.start[0]) * f;
        }
        if matches!(clip, "walk" | "stalk" | "run" | "sprint") {
            self.cat
                .needs
                .drives
                .satisfy(Walk, (self.x - prev[0]).abs() / (720. * self.cfg.size));
        }
        if matches!(clip, "jump" | "bound" | "fall") {
            let dy = m.edge.y - self.start[1];
            let room = (m.edge.y.min(self.start[1]) - self.area.y - 92. * self.cfg.size).max(0.);
            let h = if clip == "fall" {
                0.
            } else {
                room.min(self.cfg.size * if clip == "bound" { 44. } else { 68. })
            };
            let arc = (((-dy).max(0.) + h).sqrt() + (dy.max(0.) + h).sqrt()).powi(2);
            self.y = if clip == "jump" && self.depth.climb.is_some() {
                self.start[1] + dy * (1. - (1. - t).powi(2))
            } else {
                self.start[1] + dy * t - arc * t * (1. - t)
            };
            self.x = self.floor.at(self.x, self.cfg.size);
            let descending = m.edge.y > self.start[1] + 5.;
            let surfaces = self
                .edges
                .iter()
                .copied()
                .filter(|e| {
                    // When deliberately jumping down, don't catch a higher
                    // lip on the return from the apex.
                    clip == "fall"
                        || (e.nearby(m.edge)
                            || (!e.nearby(self.ground) && (!descending || e.y > self.start[1])))
                })
                .chain([self.floor]);
            if let Some((edge, x)) = crossing(surfaces, prev, [self.x, self.y], 22. * self.cfg.size)
            {
                self.x = x;
                self.y = edge.y;
                if !edge.nearby(m.edge) {
                    if self.cat.needs.memory.decision == Some(Explore) {
                        // A safe intermediate landing is still useful.
                        let new_perch =
                            edge != self.floor && !self.visited.iter().any(|e| e.nearby(edge));
                        self.cat.learn(if new_perch { 0.25 } else { 0. });
                    }
                    self.queue.clear();
                    self.push("land", 0.36, x, edge);
                }
                self.active.edge = edge;
                self.finish();
                return;
            }
        }
        if t >= 1. {
            if self.stroke.touching
                && self.queue.is_empty()
                && !self.airborne()
                && self.food.is_none()
            {
                self.wait("idle", 2.5);
                self.next();
                return;
            }
            self.finish()
        }
    }
    pub fn social_context(&self) -> (f32, bool) {
        let age = (self.tick - self.last_pet).max(0.);
        (
            (0.71 * self.pleasure).min(1.) * (-age / 3.5).exp(),
            self.tick < self.call_until,
        )
    }
    fn walk_intent(&self, clip: &str) -> crate::limbs::gait::Intent {
        use crate::limbs::gait::Intent as I;
        let next = self.queue.front().map(|m| m.clip);
        if clip == "stalk" {
            return I::Approach;
        }
        if clip != "walk" {
            return I::Roam;
        }
        let decision = self.cat.needs.memory.decision;
        if matches!(self.food, Some(("mint", ..))) {
            return I::Inspect;
        }
        if self.food.is_some() || matches!(next, Some("eat" | "drink" | "eager")) {
            return I::Hurry;
        }
        if self.cat.affect.wary() > 0.44 || decision == Some(Leave) {
            return I::Withdraw;
        }
        if self.tick < self.call_until || matches!(next, Some("invite" | "mark")) {
            return I::Greet;
        }
        if matches!(next, Some("focus" | "catch" | "swat")) {
            return I::Approach;
        }
        if next == Some("sniff") {
            return I::Inspect;
        }
        match decision {
            Some(Walk) if self.cat.energy < 0.34 => I::Drowsy,
            Some(Walk)
                if self.cat.needs.drives.play > 0.78 && self.tick - self.last_notice < 3. =>
            {
                I::Approach
            }
            Some(Explore | Look) => I::Inspect,
            Some(Cuddle | Ask | Rub) => I::Greet,
            Some(Play) => I::Approach,
            Some(Sleep) => I::Drowsy,
            Some(Eat | Drink) => I::Hurry,
            _ => I::Roam,
        }
    }
    pub fn stride(&self) -> (f32, f32) {
        self.intent.stride(
            (self.active.x - self.start[0]).abs() / self.cfg.size,
            self.active.clip,
        )
    }
    pub fn pose(&self) -> (&'static str, f32) {
        let c = self.active.clip;
        if c == "nose" {
            // Dip to the leaves, with a much shorter contact than drinking.
            return ("drink", self.phase);
        }
        if c == "alert" {
            return ("eager", self.phase * 0.52);
        }
        if c == "wriggle" {
            let t = self.phase;
            let k = (2. + (self.mint_style % 3) as f32) * std::f32::consts::TAU;
            return (c, t - 0.82 * (k * t).sin() / k);
        }
        if matches!(c, "curl" | "uncurl") && !self.has_mint() {
            return (
                "nest",
                if c == "uncurl" {
                    1. - self.phase
                } else {
                    self.phase
                },
            );
        }
        if matches!(c, "rise" | "uncurl") {
            return (if c == "rise" { "settle" } else { "curl" }, 1. - self.phase);
        }
        if c == "bound" && self.bounce.is_some() {
            return ("reach", self.phase);
        }
        let cycles = match c {
            "walk" | "stalk" | "run" | "sprint" => self.stride().0,
            "sleep" | "loaf" => 3.,
            "held" => 36.,
            _ => 1.,
        };
        let p =
            if matches!(c, "walk" | "run" | "sprint" | "stalk") && self.active.x != self.start[0] {
                ((self.x - self.start[0]) / (self.active.x - self.start[0])).clamp(0., 1.)
            } else {
                self.phase
            };
        let c = match c {
            "mark" => "rub",
            "invite" => "nuzzle",
            _ => c,
        };
        (c, if cycles > 1. { (p * cycles).fract() } else { p })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn pet() -> Life {
        let mut cat = Cat::default();
        cat.restore(19, [1.; 3]);
        Life::new(cat, Settings::default(), Rect::new(0., 35., 1710., 989.))
    }
    #[test]
    fn mute_clears_the_current_sound_and_survives_reload() {
        let mut l = pet();
        l.sound = Some("Ronron");
        l.toggle_sound();
        let cfg: Settings = serde_json::from_slice(&serde_json::to_vec(&l.cfg).unwrap()).unwrap();
        assert!(l.sound.is_none() && !cfg.sound);
        l.sound = Some("Miaou");
        l.toggle_sound();
        assert!(l.sound.is_none() && l.cfg.sound);
    }
    #[test]
    fn jumps_and_drops() {
        for s in [1., 1.6, 2.25] {
            let mut c = pet();
            c.cfg.size = s;
            let r = Edge {
                x: 500.,
                y: 890.,
                end: 1350.,
            };
            c.scan(c.area, vec![r]);
            let mut seen = false;
            for _ in 0..240 {
                c.update(1. / 60.);
                if c.ground == r {
                    seen = true;
                    break;
                }
            }
            assert!(seen);
            c.scan(c.area, vec![]);
            for _ in 0..90 {
                c.update(1. / 60.)
            }
            assert_eq!(c.ground, c.floor);
        }
    }
    #[test]
    fn landing_edge_leads_the_gaze_before_takeoff() {
        for height in [-104., 104.] {
            let mut l = pet();
            l.cat.needs.memory.decision = Some(Explore);
            l.y -= 210.;
            l.ground.y = l.y;
            l.cfg.size = 1.;
            l.dir = 1.;
            let e = Edge {
                x: l.x + 26.,
                end: l.x + 196.,
                y: l.y - height,
            };
            l.jump(e);
            l.next();
            assert_eq!(l.active.clip, "look");
            l.aim = [-64., 47.];
            let fix = l.aim_now();
            assert!(fix[0] > 0. && (fix[1] - 47.) * height > 0.);
            l.next();
            assert_eq!(l.active.clip, "launch");
            assert_eq!(l.aim_now(), fix);
        }
    }
    #[test]
    fn all_meals() {
        for seed in 0..64 {
            fastrand::seed(seed);
            for k in ["food", "water", "mint"] {
                let mut c = pet();
                c.offer(k, true);
                assert!(c.food.is_some());
                for _ in 0..900 {
                    c.update(1. / 60.);
                    if c.food.is_none() {
                        break;
                    }
                }
                assert!(
                    c.food.is_none(),
                    "{k}, seed {seed}, still at {}",
                    c.active.clip
                );
                assert_eq!(c.cat.needs.memory.last.as_deref(), Some(k));
                assert_eq!(c.cat.needs.memory.count, 1);
                if k == "mint" {
                    assert!(c.cat.needs.cooldown > 0.)
                }
            }
        }
    }
    #[test]
    fn stable_during_daily_life() {
        for seed in 1..=12 {
            let mut c = pet();
            c.cat = Cat::default();
            c.cat.restore(seed, [1.; 3]);
            let edge = Edge {
                x: 325.,
                y: 853.,
                end: 1330.,
            };
            for i in 0..3600 {
                if i % 30 == 0 {
                    c.scan(c.area, vec![edge])
                }
                c.update(1. / 60.);
                if !c.airborne() {
                    assert!((c.y - c.ground.y).abs() < 0.5);
                    assert!(c.x >= c.ground.x - 1. && c.x <= c.ground.end + 1.);
                }
            }
            assert!(c.cat.needs.memory.decisions > 4);
            assert!(c.visited.contains(&edge) || c.cat.needs.memory.weights.contains_key("edge"));
        }
    }
    #[test]
    fn new_ledge_catches_fall() {
        let mut c = pet();
        c.y = 360.;
        c.drop();
        let e = Edge {
            x: 800.,
            end: 1200.,
            y: 635.,
        };
        c.scan(c.area, vec![e]);
        for _ in 0..15 {
            c.update(0.052);
            if c.active.clip == "land" {
                break;
            }
        }
        assert_eq!(c.ground, e);
        assert_eq!(c.y, e.y);
    }
    #[test]
    fn no_ghost_support_after_window_moves() {
        let mut c = pet();
        let e = Edge {
            x: 700.,
            end: 1160.,
            y: 825.,
        };
        c.scan(c.area, vec![e]);
        c.jump(e);
        c.next();
        for _ in 0..60 {
            c.update(0.02);
            if c.active.clip == "jump" {
                break;
            }
        }
        assert_eq!(c.active.clip, "jump");
        c.scan(c.area, vec![Edge { end: 820., ..e }]);
        for _ in 0..75 {
            c.update(0.02);
            if c.active.clip == "land" {
                break;
            }
        }
        assert_eq!(c.ground, c.floor);
        assert_eq!(c.y, c.floor.y);
    }
    #[test]
    fn yarn_and_paw_contact_between_frames() {
        let mut c = pet();
        c.cfg.toy = 2;
        let e = Edge {
            x: 600.,
            end: 1170.,
            y: 840.,
        };
        c.scan(c.area, vec![e]);
        c.ball = [780., 786.];
        c.speed = [0., 800.];
        c.pointer([10., 10.], false, 0.05);
        assert_eq!(c.ball[1], e.y - 15. * c.cfg.size);
        assert!(c.speed[1] < 0.);
        c.active.clip = "swat";
        c.phase = 0.3;
        c.aim = [40., 25.];
        extern "C" fn crossing(x: f32, _y: f32, dx: f32, _dy: f32, r: f32) -> f32 {
            assert_eq!(r, 15.);
            if x < 0. && x + dx >= 0. {
                0.15
            } else {
                -1.
            }
        }
        c.contact([10., 25.], crossing);
        assert!(!c.hit);
        c.contact([70., 25.], crossing);
        assert!(c.hit);
    }
    #[test]
    fn call_from_panel_waits_for_a_safe_landing() {
        fastrand::seed(15);
        let mut l = pet();
        let e = Edge {
            x: 310.,
            y: 765.,
            end: 1380.,
        };
        l.scan(l.area, vec![e]);
        l.jump(e);
        l.next();
        for _ in 0..130 {
            if l.active.clip == "jump" {
                break;
            }
            l.update(0.02);
        }
        assert_eq!(l.active.clip, "jump");
        l.call_from_panel(Rect::new(0., 100., 480., 600.));
        assert_eq!(l.active.clip, "jump");
        assert!(l.last_call < 0.);
        for _ in 0..400 {
            l.update(0.02);
            if l.last_call >= 0. {
                break;
            }
            assert_ne!(l.active.clip, "invite");
        }
        // An airborne call is evaluated once on landing, including when
        // the animal elects to ignore it.
        assert_eq!(l.ground, e);
        assert!(l.last_call >= 0.);
        let heard = l.last_call;
        for _ in 0..15 {
            l.update(0.02);
        }
        assert_eq!(l.last_call, heard);
        assert!(l.pending_call.is_none());
    }
    #[test]
    fn motor_feedback_only_counts_finished_strokes() {
        let mut l = pet();
        l.cat.choose("pointer", 1., 1., &[Play]);
        l.wait("swat", 0.8);
        l.next();
        l.update(0.2);
        l.stop();
        assert_eq!(l.cat.needs.memory.techniques[1][0].attempts, 0);
        l.cat.choose("pointer", 1., 1., &[Play]);
        l.wait("swat", 0.8);
        l.next();
        l.hit = true;
        for _ in 0..60 {
            l.update(1. / 60.);
        }
        let b = &l.cat.needs.memory;
        assert_eq!(b.techniques[1][0].attempts, 1);
        assert_eq!(b.techniques[1][0].contacts, 1);
        assert_eq!(b.attempts, 1);
    }
    #[test]
    fn waiting_meal_survives_a_jump() {
        let mut c = pet();
        let e = Edge {
            x: 930.,
            end: 1025.,
            y: 815.,
        };
        c.scan(c.area, vec![e]);
        c.jump(e);
        c.next();
        c.offer("water", true);
        assert!(c.pending_meal.is_some());
        for _ in 0..250 {
            c.update(0.02);
            if c.food.is_some() {
                break;
            }
        }
        assert_eq!(c.ground, c.floor);
        assert!(c.pending_meal.is_none());
        assert_eq!(c.food.map(|f| f.0), Some("water"));
    }
    #[test]
    fn descent_cannot_recapture_a_higher_ledge() {
        let mut c = pet();
        let lower = Edge {
            x: 480.,
            end: 1300.,
            y: 945.,
        };
        let upper = Edge { y: 910., ..lower };
        c.scan(c.area, vec![upper, lower]);
        c.ground = lower;
        c.y = lower.y;
        c.jump(c.floor);
        c.next();
        for _ in 0..120 {
            c.update(0.02);
            if c.active.clip == "land" {
                break;
            }
        }
        assert_eq!(c.ground, c.floor);
    }
    #[test]
    fn interrupted() {
        let mut c = pet();
        c.offer("food", true);
        c.lift();
        c.drop();
        for _ in 0..180 {
            c.update(1. / 60.)
        }
        assert!(c.cat.needs.food < 0.6);
        assert_eq!(c.cat.needs.memory.count, 0);
    }
    #[test]
    fn one_press_is_one_experience_even_if_the_cat_moves() {
        let mut l = pet();
        l.cat.trust = 0.;
        l.cat.needs.memory.weights.insert("head".into(), -1.6);
        let point = [l.x + 30. * l.cfg.size, l.y - 51. * l.cfg.size];
        for _ in 0..360 {
            l.touch(Some(point), true, [38., 57.]);
            l.update(1. / 60.);
            assert!(matches!(l.active.clip, "idle" | "nuzzle"));
        }
        assert_eq!(l.cat.needs.memory.count, 1);
        assert!(l.cat.trust > 0.);
        assert!(l.cat.needs.drives.company < 0.31);
    }
    #[test]
    fn intent_is_fixed_between_departure_and_arrival() {
        use crate::limbs::gait::Intent::*;
        for (decision, expected) in [
            (Some(Explore), Inspect),
            (Some(Play), Approach),
            (Some(Cuddle), Greet),
            (Some(Leave), Withdraw),
            (Some(Eat), Hurry),
            (Some(Sleep), Drowsy),
            (None, Roam),
        ] {
            let mut l = pet();
            l.cat.needs.memory.decision = decision;
            l.walk(l.x + 186. * l.cfg.size, "walk");
            l.next();
            assert_eq!(l.intent, expected);
            let plan = l.stride();
            l.cat.needs.memory.decision = Some(Play);
            l.cat.energy = 0.14;
            l.update(1. / 60.);
            assert_eq!((l.intent, l.stride()), (expected, plan));
        }
    }
    #[test]
    fn gentle_head_strokes_do_not_trigger_paws_or_repeat() {
        fastrand::seed(43);
        let mut l = pet();
        let mut history = vec![];
        for _ in 0..16 {
            l.tick += 2.;
            l.cat.stimulation = 0.;
            l.touch(
                Some([l.x + 31. * l.cfg.size, l.y - 57. * l.cfg.size]),
                true,
                [38., 57.],
            );
            assert_eq!(l.active.clip, "nuzzle");
            assert!(!history.iter().rev().take(2).any(|&v| v == l.variant));
            history.push(l.variant);
            l.touch(None, false, [0.; 2]);
        }
        history.sort();
        history.dedup();
        assert!(history.len() >= 4);
    }
    #[test]
    fn spontaneous_replies_use_mood_and_remember_recent_calls() {
        fastrand::seed(617);
        let mut totals = [[0; 2]; 4];
        for i in 0..128 {
            for (state, total) in totals.iter_mut().enumerate() {
                let mut l = pet();
                l.cat = Cat::default();
                l.cat.restore(i + 100, [1.; 3]);
                l.cat.trust = 0.82;
                l.cat.affect.levels[0] = 0.58;
                match state {
                    1 => {
                        l.cat.affect.levels[2] = 0.91;
                        l.cat.stimulation = 0.74;
                    }
                    2 => {
                        l.last_call = l.tick - 2.1;
                        l.last_reply = l.tick - 2.1;
                    }
                    3 => {
                        l.active.clip = "sleep";
                    }
                    _ => (),
                }
                let before = l.active.clip;
                l.call_from_panel(Rect::new(0., 100., 480., 600.));
                if l.active.clip != before {
                    total[0] += 1;
                    assert!(l.queue.iter().any(|m| m.clip == "invite"));
                } else {
                    assert!(l.sound.is_none());
                }
                total[1] += i32::from(l.sound == Some("Miaou"));
            }
        }
        eprintln!(
            "128 appels par état [vient, miaule] détendu, inquiet, répété, endormi {totals:?}"
        );
        let [[yes, voice], worried, again, sleep] = totals;
        assert!(yes > 64 && yes < 128 && voice > 0 && voice < yes);
        assert!(worried[0] < yes / 2 && again[0] < yes && again[1] == 0 && sleep == [0, 0]);
    }
    #[test]
    fn moving_hand_builds_bliss_without_hunting() {
        fastrand::seed(403);
        let mut l = pet();
        l.cat.trust = 0.96;
        for i in 0..420 {
            let at = [
                l.x + l.cfg.size * (32. + 8. * (i as f32 * 0.103).sin()),
                l.y - l.cfg.size * 55.,
            ];
            l.touch(Some(at), true, [37., 54.]);
            l.update(1. / 60.);
            if l.active.clip == "embrace" {
                break;
            }
            assert!(!matches!(l.active.clip, "reach" | "swat" | "catch"));
        }
        assert_eq!(l.active.clip, "embrace");
        assert_eq!(l.sound, Some("Ronron"));
        let n = l.cat.needs.memory.count;
        for _ in 0..100 {
            l.touch(Some([l.x, l.y]), true, [15., 15.]);
            l.update(1. / 60.);
        }
        assert_eq!(l.cat.needs.memory.count, n);
        assert_eq!(l.active.clip, "embrace");
    }
    #[test]
    fn slow_call_interrupts_autonomy_and_approaches_from_far_away() {
        fastrand::seed(85);
        for hz in [30, 60, 120] {
            let mut l = pet();
            l.next_play = 999.;
            let origin = l.x - 620.;
            for step in 0..hz {
                let x = origin + 32. * (step as f32 * std::f32::consts::TAU * 2. / hz as f32).sin();
                l.pointer([x, l.y - 64.], false, 1. / hz as f32);
                l.update(1. / hz as f32);
            }
            assert!(l.next_call > 1.);
            assert!(l.invited);
            for _ in 0..145 {
                l.pointer([origin, l.y - 64.], false, 1. / 60.);
                l.update(1. / 60.);
            }
            assert!(l.x - origin < 220.);
        }
    }
    #[test]
    fn no_phantom_swipe_after_pointer_leaves() {
        let mut l = pet();
        l.pursue([l.x + 55., l.y - 77.], true);
        for _ in 0..100 {
            l.pointer([10., 70.], false, 0.02);
            l.update(0.02);
            assert!(!matches!(l.active.clip, "swat" | "catch" | "reach"));
        }
    }
    #[test]
    fn bowl_has_a_fixed_center_and_clearance_in_both_directions() {
        for short in [false, true] {
            for size in [1., 1.6, 2.25] {
                for side in [0.12, 0.89] {
                    let mut l = pet();
                    l.cfg.size = size;
                    l.x = l.area.w * side;
                    l.offer("food", short);
                    let (_, cx, _) = l.food.unwrap();
                    for _ in 0..600 {
                        l.update(0.02);
                        if l.food.is_none() {
                            break;
                        }
                        assert_eq!(l.food.unwrap().1, cx);
                        if l.active.clip == "eat" {
                            let gap = (cx - l.x) * l.dir / size;
                            assert!(gap - 16.5 > 23.);
                            assert!((gap - if short { 48. } else { 44. }).abs() < 0.1);
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn mark_is_satisfied_only_on_completion() {
        let mut l = pet();
        l.cat.needs.drives.mark = 0.99;
        l.wait("mark", 0.9);
        l.next();
        l.update(0.4);
        assert!(l.cat.needs.drives.mark > 0.95);
        l.update(0.55);
        assert!(l.cat.needs.drives.mark > 0.95);
        l.cat.tick(22., 0., false);
        assert!(l.cat.needs.drives.mark < 0.29);
        l.cat.tick(60., 0., false);
        assert!(l.cat.needs.drives.mark < 0.34);
        assert_eq!(l.last_mark, Some(l.floor));
    }
    #[test]
    fn screen_target_remains_separate_from_pointer() {
        let mut l = pet();
        let point = [l.x + 76., l.y - 56.];
        l.notice(point);
        assert_eq!(l.motion_count, 0);
        l.cfg.motion = true;
        l.notice(point);
        l.pointer([0., 0.], false, 0.02);
        assert_eq!(l.last_toy, point);
        assert_eq!(l.cat.needs.memory.reason, "motion");
    }
}

#[cfg(test)]
#[path = "behavior.rs"]
mod behavior;

#[test]
fn desktop_scope_is_opt_in_and_survives_a_restart() {
    let mut cfg: Settings = serde_json::from_str(r#"{"desktop":false,"windows":true}"#).unwrap();
    assert!(!cfg.single_space);
    cfg.single_space = true;
    let stored = serde_json::to_vec(&cfg).unwrap();
    let restored: Settings = serde_json::from_slice(&stored).unwrap();
    assert!(restored.single_space && restored.windows && !restored.desktop);
}
