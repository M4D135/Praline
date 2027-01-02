// A carriage, a lateral sweep and a distal flick are independent signals.
// Keep their time constants independent of both walk phase and render rate.
use crate::{
    brain::{Act, Cat},
    life::Life,
};
use glam::{Mat4, Quat, Vec3};

#[derive(Default, Debug, Clone, Copy)]
pub struct Signals {
    pub greet: f32,
    pub wary: f32,
    pub lash: f32,
    pub watch: f32,
}
impl Signals {
    pub fn from_cat(cat: &Cat, contact: f32, invited: bool) -> Self {
        let [joy, trust, fear, surprise, _, disgust, anger, anticipation] = cat.affect.levels;
        let memory = &cat.needs.memory;
        let wary = (fear * 1.35 + 0.32 * surprise + 0.17 * (0.5 - trust).max(0.)).min(1.);
        let sensitivity = 0.46 + 0.31 * memory.traits[3];
        let load = (cat.stimulation + 0.23 * cat.touch_load - 0.18) / sensitivity;
        let lash = (load.max(0.) + anger * 1.21 + disgust * 0.52).min(1.) * (1. - 0.74 * wary);
        let social =
            if invited || matches!(memory.decision, Some(Act::Ask | Act::Cuddle | Act::Rub)) {
                1.
            } else {
                0.
            };
        let greet = (0.45 * joy
            + (contact + social) * (0.4 + 0.56 * trust + 0.22 * memory.traits[1]))
            .min(1.)
            * (1. - wary)
            * (1. - lash);
        Self {
            greet,
            wary,
            lash,
            watch: (anticipation + 0.4 * surprise).min(1.),
        }
    }
    pub fn live(life: &Life) -> Self {
        let (recent, called) = life.social_context();
        let mut signals = Self::from_cat(&life.cat, recent, called);
        use crate::limbs::gait::Intent;
        if life.active.clip == "walk" {
            match life.intent {
                Intent::Greet => signals.greet = signals.greet.max(0.94 * (1. - signals.wary)),
                Intent::Withdraw => signals.wary = signals.wary.max(0.71),
                Intent::Approach | Intent::Inspect => signals.watch = signals.watch.max(0.84),
                _ => {}
            }
        }
        signals
    }
}

#[derive(Default)]
pub struct Tail {
    state: Signals,
    clock: f32,
}
impl Tail {
    pub fn pose(
        &mut self,
        m: &mut [f32],
        short: bool,
        clip: &str,
        beat: f32,
        dt: f32,
        signals: Signals,
    ) {
        let s = &mut self.state;
        let follow = |x: &mut f32, y: f32, r: f32| *x += (y - *x) * (1. - (-dt.max(0.) * r).exp());
        let target = match clip {
            "arch" | "nuzzle" | "eager" | "rub" => 0.85 * (1. - signals.wary) * (1. - signals.lash),
            "walk" => 0.38,
            _ => 0.,
        };
        let alert = matches!(clip, "focus" | "stalk" | "catch" | "swat");
        follow(&mut s.greet, signals.greet.max(target), 5.4);
        follow(
            &mut s.lash,
            signals.lash.max(if clip == "recoil" { 1. } else { 0. }),
            9.,
        );
        follow(&mut s.wary, signals.wary, 7.6);
        follow(&mut s.watch, if alert { 1. } else { signals.watch }, 11.);
        self.clock += dt * (0.97 + 0.88 * s.lash + 0.32 * s.watch);
        self.clock = self.clock.rem_euclid(std::f32::consts::TAU * 100.);
        let t = self.clock;
        let hunt = s.watch * (1. - s.wary);
        let warn = s.lash * (1. - s.wary);
        let greet = s.greet * (1. - hunt) * (1. - s.wary) * (1. - warn);
        m[916] = m[916].max(0.52 * s.wary + 0.36 * warn);
        m[919] = m[919].max(0.76 * hunt + 0.23 * s.wary);
        let moving = matches!(clip, "run" | "sprint");
        if !(matches!(
            clip,
            "idle"
                | "walk"
                | "turn"
                | "groom"
                | "arch"
                | "nuzzle"
                | "rub"
                | "look"
                | "eager"
                | "sniff"
                | "flick"
                | "recoil"
                | "focus"
                | "stalk"
                | "swat"
                | "catch"
                | "eat"
                | "drink"
        ) || moving)
        {
            return;
        }
        let matrix = |m: &[f32], j: usize| Mat4::from_cols_slice(&m[16 * j..]);
        let base = if short {
            Vec3::new(0., 0.387, -0.119)
        } else {
            Vec3::new(0., 0.363, -0.111)
        };
        let croup = matrix(m, 1).transform_vector3(-Vec3::Z);
        let mut start = matrix(m, 1).transform_point3(base);
        let rest = if short {
            [
                base,
                Vec3::new(0., 0.396, -0.242),
                Vec3::new(0., 0.457, -0.315),
                Vec3::new(0., 0.54, -0.411),
                Vec3::new(0., 0.618, -0.485),
            ]
        } else {
            [
                base,
                Vec3::new(0., 0.354, -0.22),
                Vec3::new(0., 0.438, -0.311),
                Vec3::new(0., 0.55, -0.365),
                Vec3::new(0.022, 0.568, -0.446),
            ]
        };
        // Propagate waves from sacrum to tip. On the hunt the base stays
        // quiet between small, isolated tip twitches. Fear overrides greeting.
        let mut rotations = [Quat::IDENTITY; 4];
        let mut centers = [Vec3::ZERO; 4];
        for i in 0..4 {
            let k = i as f32 / 3.;
            let phase = t - 0.43 * k;
            let burst = (0.5 + 0.5 * (phase * 2.9 + 1.6 * (phase * 1.2).sin()).cos()).powi(5);
            let twitch = burst * (phase * 19.).sin() * hunt * k * k;
            let rest_angle = [0.08, -0.18, -0.46, 0.36][i]
                + 0.29 * (phase * 1.51).sin()
                + 0.21 * (phase * 3.1).cos() * k;
            let high = [0.78, 1.35, 1.55, 1.97][i] + k * 0.23 * (phase * 2.21).cos();
            let low = [-0.76, -1.02, -0.63, 0.13][i];
            let mut pitch = rest_angle + (high - rest_angle) * greet;
            pitch += (-0.36 + 0.22 * k - pitch) * hunt + 0.64 * twitch;
            pitch += (-0.31 + 0.35 * k * (phase * 6.8).cos() - pitch) * warn;
            pitch += (low - pitch) * s.wary;
            let mut yaw = 0.24 * (phase * 1.77).sin() + 0.16 * k * (phase * 2.87).sin();
            yaw *= 1. - 0.73 * hunt;
            yaw += warn * (0.46 + 0.62 * k) * (phase * 6.78).sin() + 0.31 * twitch;
            yaw += 0.12 * greet * k * (phase * 4.11).sin() + 0.31 * s.wary;
            if matches!(clip, "swat" | "catch") {
                let u = ((beat - 0.104 * k) / 0.89).clamp(0., 1.);
                let dip = (std::f32::consts::PI * u).sin().powi(2);
                pitch -= dip * (0.39 + 0.28 * k);
                yaw += dip * 0.68 * k;
            }
            if moving {
                // Carry the line of the lumbar spine through the tail root.
                // The distal half rises as a counterbalance during collection.
                pitch = 0.05
                    + croup.y * (0.79 - 1.16 * k)
                    + k * (0.14 * (phase * 2.71).sin() + 0.12 * (phase * 5.13).cos());
                yaw = yaw * 0.34 - croup.x * (1. - k);
            }
            // A long tail can cross the left edge of the render surface.
            // Curve towards the far flank in depth instead of re-centring
            // the entire cat on the tip of its tail during a planted step.
            if short || m[940] > 1. {
                let lateral = (m[940] - 0.92).clamp(0., 0.22) * 1.12;
                yaw -= (0.26 + lateral + 0.12 * k) * pitch.cos().max(0.);
            }
            // As the haunches settle, drape the tail onto the floor
            // and curl the end around the nearer flank. One small tip
            // motion survives a pause between licks.
            if clip == "groom" {
                pitch = [-0.64, -0.41, -0.12, 0.07][i] + k * k * 0.076 * (phase * 2.83).sin();
                yaw = [0.06, 0.51, 1.02, 1.94][i] + k * 0.14 * (phase * 2.19).sin();
            }
            let tangent = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(pitch) * (-Vec3::Z);
            let axis = rest[i + 1] - rest[i];
            let mut end = start + axis.length() * tangent;
            let ground = if clip == "groom" {
                if short {
                    0.047
                } else {
                    0.089
                }
            } else {
                0.076
            };
            end.y = end.y.max(m[920] + ground);
            rotations[i] = Quat::from_rotation_arc(axis.normalize(), (end - start).normalize());
            centers[i] = end;
            start = end;
        }
        for i in 0..4 {
            let j = if !short && i == 3 { 54 } else { 50 + i };
            let q = if i < 3 {
                rotations[i].slerp(rotations[i + 1], 0.46)
            } else {
                rotations[i]
            };
            let matrix = Mat4::from_rotation_translation(q, centers[i] - q * rest[i + 1]);
            m[16 * j..16 * j + 16].copy_from_slice(&matrix.to_cols_array());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn discomfort_and_fear_override_welcome() {
        let mut cat = Cat::default();
        cat.affect.levels[1] = 0.91;
        let friendly = Signals::from_cat(&cat, 1., true);
        cat.stimulation = 1.;
        let annoyed = Signals::from_cat(&cat, 1., true);
        cat.affect.levels[2] = 0.94;
        let afraid = Signals::from_cat(&cat, 1., true);
        assert!(friendly.greet > 0.86 && friendly.lash < 0.05);
        assert!(annoyed.lash > 0.95 && annoyed.greet < 0.05);
        assert!(afraid.wary > 0.95 && afraid.lash < 0.3 && afraid.greet < 0.05);
    }
}
