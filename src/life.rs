use crate::{
    brain::{Act::*, Cat},
    surface::*,
};
use serde::{Deserialize, Serialize};
#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Settings {
    pub id: String,
    pub size: f32,
    pub sound: bool,
    pub desktop: bool,
    pub windows: bool,
    pub inside: bool,
    pub toy: usize,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            id: "Maine".into(),
            size: 1.6,
            sound: true,
            desktop: true,
            windows: true,
            inside: false,
            toy: 0,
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
    pub edges: Vec<Edge>,
    pub floor: Edge,
    pub ground: Edge,
    pub x: f32,
    pub y: f32,
    pub dir: f32,
    pub phase: f32,
    pub variant: usize,
    pub sound: Option<&'static str>,
    pub aim: [f32; 2],
    pub tick: f32,
    pub active: Move,
    pub food: Option<(&'static str, f32, f32)>,
    pub held: bool,
    pub ball: [f32; 2],
    pub speed: [f32; 2],
    pending_meal: Option<(&'static str, bool)>,
    prev_distance: Option<[f32; 2]>,
    ball_grabbed: bool,
    queue: std::collections::VecDeque<Move>,
    start: [f32; 2],
    pub pause: bool,
    pub reachable: usize,
    visited: Vec<Edge>,
    next_play: f32,
    next_ask: f32,
    last_pet: f32,
    last_dx: f32,
    flips: u8,
    last_flip: f32,
    hit: bool,
    last_toy: [f32; 2],
    interval: f32,
}
impl Life {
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
            prev_distance: None,
            ball_grabbed: false,
            queue: Default::default(),
            start: [x, floor.y],
            pause: false,
            reachable: 0,
            visited: vec![],
            next_play: 0.,
            next_ask: 25.,
            last_pet: -1.,
            last_dx: 0.,
            flips: 0,
            last_flip: 0.,
            hit: false,
            last_toy: [0., 0.],
            interval: 0.,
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
                self.drop();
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
                "sprint" => 245.,
                "run" => 181.,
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
        let load = 0.36 + 0.24 * effort;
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
        self.food = None;
        self.queue.clear();
        self.cat.needs.memory.pending = None;
        self.hit = false;
    }
    fn next(&mut self) {
        let Some(m) = self.queue.pop_front() else {
            return;
        };
        self.prev_distance = None;
        self.active = m;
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
        if matches!(m.clip, "loaf" | "sleep") {
            self.cat.needs.memory.consolidate()
        }
        if m.clip == "recoil" {
            self.sound = Some("Feulement")
        }
        if matches!(m.clip, "arch" | "nuzzle" | "rub") {
            self.sound = Some("Ronron")
        }
        if m.clip == "eager" {
            self.sound = Some("Miaou")
        }
    }
    pub fn recall(&mut self) {
        self.pause = false;
        self.stop();
        self.pending_meal = None;
        if self.held || self.airborne() {
            self.drop();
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
            self.cat.needs.memory.learn(reward);
            self.cat.stimulation = (self.cat.stimulation + held * 0.044).min(1.3);
        }
        self.held = false;
        self.stop();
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
    pub fn pet(&mut self, cue: &str) {
        if self.held
            || self.pause
            || self.food.is_some()
            || self.airborne()
            || self.tick - self.last_pet < 0.58
        {
            return;
        }
        if matches!(self.active.clip, "sleep" | "loaf") {
            self.cat.stimulation = (self.cat.stimulation + 0.57).min(1.3);
        }
        self.last_pet = self.tick;
        self.stop();
        self.variant = (self.variant + 1 + fastrand::usize(..4)) % 5;
        let old = self.cat.needs.memory.affinity(cue);
        let act = self.cat.choose(cue, 0., 1., &[Cuddle, Leave, Hiss]);
        let p = self.cat.needs.memory.traits[3];
        self.cat.stimulation = (self.cat.stimulation + 0.29 - 0.18 * p
            + if matches!(cue, "belly" | "tail") {
                0.27
            } else {
                0.
            })
        .min(1.3);
        match act {
            Cuddle => {
                self.cat.trust = (self.cat.trust + 0.024).min(1.);
                self.wait(
                    if cue == "head" {
                        "nuzzle"
                    } else if cue == "belly" {
                        "belly"
                    } else {
                        "arch"
                    },
                    1.26 + old * 0.4 + p * 0.46,
                );
                self.cat.needs.memory.learn(0.9)
            }
            Hiss => {
                self.wait("recoil", 0.78);
                self.cat.trust = (self.cat.trust - 0.028).max(0.);
                self.cat.needs.memory.learn(-0.88)
            }
            _ => {
                self.wait("flick", 0.8);
                self.cat.needs.memory.learn(-0.37)
            }
        }
        self.next_play = self.tick + 2.;
        self.next();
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
        let reach = if short { 44. } else { 36. };
        let room = (self.ground.end - self.ground.x) * 0.43;
        let x = (self.x + direction * (204. * s).min(room)).clamp(
            self.ground.x + (35. * s).min(room),
            self.ground.end - (35. * s).min(room),
        );
        let pos = self.ground.at(x - direction * reach * s, s);
        let side = direction;
        self.food = Some((cue, pos + side * reach * s, self.y));
        if cue == "food" {
            self.wait("eager", 0.65 - 0.21 * self.cat.needs.memory.traits[5]);
        }
        if (pos - self.x).abs() <= 4. * s && side != self.dir {
            self.wait("turn", 0.44)
        } else {
            self.walk(pos, if cue == "food" { "sprint" } else { "walk" });
        }
        match act {
            Eat => self.wait("eat", 5.2),
            Drink => self.wait("drink", 6.),
            Roll => {
                self.wait("rub", 1.44);
                self.wait("curl", 1.25);
                self.wait("wriggle", 4.2)
            }
            _ => {
                self.wait("rub", 3.1);
                self.wait("settle", 1.4);
                self.wait("loaf", 4.)
            }
        }
        self.next();
    }
    pub fn airborne(&self) -> bool {
        matches!(
            self.active.clip,
            "jump" | "bound" | "land" | "launch" | "fall"
        )
    }
    pub fn pursue(&mut self, point: [f32; 2], called: bool) {
        if self.held
            || self.pause
            || self.airborne()
            || self.food.is_some()
            || self.tick < self.next_play
            || self.cat.needs.memory.pending.is_some()
                && !matches!(self.active.clip, "loaf" | "sleep")
        {
            return;
        }
        let s = self.cfg.size;
        let dx = (point[0] - self.x) / s;
        let dy = (self.y - point[1]) / s;
        if !(-16.0..140.).contains(&dy) || dx.abs() > if called { 420. } else { 150. } {
            return;
        }
        if matches!(self.active.clip, "loaf" | "sleep") && !called {
            return;
        }
        self.queue.clear();
        let cue = TOYS[self.cfg.toy];
        let affinity = self.cat.needs.memory.affinity(cue);
        let near = if called { 1. } else { 1. - dx.abs() / 280. };
        let chosen = self
            .cat
            .choose(cue, if called { 1. } else { 0.4 }, near, &[Play, Look]);
        self.next_play = self.tick + if self.cfg.toy == 0 { 3.4 } else { 1.55 };
        self.variant = (self.variant + 1 + fastrand::usize(..4)) % 5;
        self.wait("focus", 0.36 - 0.11 * affinity);
        if chosen == Play {
            if dx.abs() > 80. {
                self.walk(
                    point[0] - dx.signum() * 48. * s,
                    if dx.abs() > 174. { "run" } else { "stalk" },
                )
            } else {
                self.turn(point[0])
            }
            if dy > 103. {
                self.wait("reach", 0.89);
                let goal = self.ground.at(point[0] - dx.signum() * 31. * s, s);
                self.wait("launch", 0.33);
                self.push("bound", 0.51, goal, self.ground);
                self.wait("land", 0.29)
            }
            self.wait(
                if dy < 29. {
                    "catch"
                } else if dy > 62. {
                    "reach"
                } else {
                    "swat"
                },
                [0.65, 0.71, 0.87, 0.53, 0.79][self.variant],
            );
        }
        self.next();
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
        if self.tick - self.last_flip > 0.95 {
            self.flips = 0
        }
        if dx.abs() > 3. {
            if dx * self.last_dx < 0. {
                self.flips += 1;
                self.last_flip = self.tick
            }
            self.last_dx = dx
        }
        let called = self.flips >= 3;
        if !down && (called || self.cfg.toy != 0 || dx.hypot(dy) > 4.) {
            self.pursue(point, called);
            if called {
                self.flips = 0
            }
        }
        self.last_toy = point;
        self.aim = [(point[0] - self.x) * self.dir / s, (self.y - point[1]) / s];
        point
    }
    pub fn contact(&mut self, paw: [f32; 2], sweep: crate::art::Sweep) {
        if self.hit || !matches!(self.active.clip, "swat" | "catch" | "reach") || self.phase < 0.18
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
        let mut allowed = vec![Walk, Look, Sleep, Groom];
        if self.ground.end - self.ground.x < 80. * s {
            allowed.retain(|a| *a != Walk);
        }

        if first
            .is_some_and(|e| fresh || self.ground == self.floor || (self.y - e.y).abs() >= 30. * s)
        {
            allowed.push(Explore)
        }
        if self.ground != self.floor {
            allowed.push(Rub);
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
        let b = &self.cat.needs.memory;
        match chosen {
            Explore => self.jump(first.unwrap()),
            Leave => self.jump(self.floor),
            Ask => {
                self.next_ask = self.tick + 245.;
                self.wait("eager", 1.25);
            }
            Sleep => {
                let flat = self.variant.is_multiple_of(2);
                self.wait(if flat { "curl" } else { "settle" }, 1.5);
                self.wait(
                    if flat { "sleep" } else { "loaf" },
                    7.5 + fastrand::f32() * 4.,
                );
                self.wait("stretch", 1.5);
            }
            Groom => self.wait("groom", 5.2),
            Rub => self.wait("rub", 1.86),
            Walk => {
                let side = if self.x > (self.ground.x + self.ground.end) / 2. {
                    -1.
                } else {
                    1.
                };
                let x = self.x + side * (115. + fastrand::f32() * 300.) * s;
                self.walk(
                    x,
                    if b.traits[4] + fastrand::f32() > 1.27 {
                        "run"
                    } else {
                        "walk"
                    },
                );
                self.wait("idle", 0.65);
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
        if chosen != Explore && chosen != Sleep {
            self.cat.needs.memory.pending = None;
        }
        self.variant = (self.variant + 1) % 5;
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
                self.cat.needs.memory.learn(-0.48);
                self.drop();
                return;
            };
            self.ground = edge;
            self.y = edge.y;
            if edge != self.floor {
                self.visited.push(edge);
                if self.visited.len() > 7 {
                    self.visited.remove(0);
                }
            }
        }
        if clip == "land" {
            if let Some((kind, short)) = self.pending_meal.take() {
                self.offer(kind, short);
                return;
            }
        }
        if !self.queue.is_empty() {
            self.next();
            return;
        }
        if let Some((kind, _, _)) = self.food.take() {
            match kind {
                "food" => self.cat.needs.food = 1.,
                "water" => self.cat.needs.water = 1.,
                _ => {
                    self.cat.needs.cooldown = 90.;
                    self.cat.stimulation = 0.;
                }
            }
            self.cat.trust = (self.cat.trust + 0.015).min(1.);
            self.cat.needs.memory.learn(0.87);
        } else if self.cat.needs.memory.decision == Some(Play)
            && matches!(clip, "swat" | "catch" | "reach")
        {
            self.cat
                .needs
                .memory
                .learn(if self.hit { 0.8 } else { -0.27 });
            self.hit = false;
        } else if self.cat.needs.memory.decision == Some(Explore) && clip == "land" {
            self.cat.needs.memory.learn(0.42);
        } else if self.cat.needs.memory.decision == Some(Sleep) && clip == "stretch" {
            self.cat
                .needs
                .memory
                .learn((self.cat.energy - 0.44).clamp(0., 0.55));
        } else {
            self.cat.needs.memory.pending = None
        }
        if clip == "land" && self.ground != self.floor {
            self.wait("sniff", 1.64);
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
        self.interval += dt;
        if self.interval > 40. {
            self.visited.clear();
            self.interval = 0.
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
        self.phase = (self.phase + dt / m.time).min(1.);
        if self.held {
            if clip == "lift" && self.phase >= 1. {
                self.next()
            }
            return;
        }
        let t = self.phase;
        let prev = [self.x, self.y];
        if matches!(clip, "eat" | "drink") {
            let fill = |level: &mut f32| {
                *level += (1. - *level) * (dt / (m.time * (1. - t) + dt)).clamp(0., 1.)
            };
            if clip == "eat" {
                fill(&mut self.cat.needs.food)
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
            self.x = self.start[0] + (m.x - self.start[0]) * f;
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
            self.y = self.start[1] + dy * t - arc * t * (1. - t);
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
                        self.cat
                            .needs
                            .memory
                            .learn(if new_perch { 0.25 } else { 0. });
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
            self.finish()
        }
    }
    pub fn pose(&self) -> (&'static str, f32) {
        let c = self.active.clip;
        let cycles = match c {
            "walk" | "stalk" => ((self.active.x - self.start[0]).abs() / self.cfg.size / 71.)
                .round()
                .max(1.),
            "run" | "sprint" => ((self.active.x - self.start[0]).abs() / self.cfg.size / 119.)
                .round()
                .max(1.),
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
    fn all_meals() {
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
            assert_eq!(c.cat.needs.memory.last.as_deref(), Some(k));
            assert_eq!(c.cat.needs.memory.count, 1);
            if k == "mint" {
                assert!(c.cat.needs.cooldown > 0.)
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
}
