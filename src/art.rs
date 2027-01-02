use crate::limbs::gait::locomotion::{Form, Transfer};
use glam::{Mat4, Vec3};
use image::RgbaImage;
use serde::Deserialize;
use std::{
    collections::BTreeMap,
    ffi::{c_char, c_void, CString},
    fs,
    path::Path,
};
#[derive(Clone, Deserialize)]
pub struct Profile {
    pub id: String,
    pub title: String,
    pub body: String,
    pub description: String,
    pub activity: f32,
    pub affection: f32,
    pub play: f32,
    color: u32,
    eyes: u32,
    pattern: u32,
}
pub fn catalog(root: &Path) -> Result<Vec<Profile>, String> {
    let cats: Vec<Profile> =
        serde_json::from_slice(&fs::read(root.join("cats.json")).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    if cats.is_empty()
        || cats.iter().any(|c| {
            !c.id.bytes().all(|b| b.is_ascii_alphanumeric())
                || !matches!(c.body.as_str(), "Maine" | "Roux")
        })
    {
        return Err("Catalogue invalide".into());
    }
    Ok(cats)
}
type Scene = *mut c_void;
type Open = unsafe extern "C" fn(*const c_char, *const c_char, *const c_char) -> Scene;
type Draw = unsafe extern "C" fn(Scene, *const f32, *mut u8) -> bool;
pub type Sweep = extern "C" fn(f32, f32, f32, f32, f32) -> f32;
type Follow = extern "C" fn(f32) -> f32;
type End = unsafe extern "C" fn(Scene);
pub struct Actor {
    scene: Scene,
    draw: Draw,
    pub sweep: Sweep,
    pub angle: f32,
    pub scale: f32,
    pub stride: f32,
    pub carry: crate::limbs::instinct::Carry,
    pub intent: crate::limbs::gait::Intent,
    pub signals: crate::tail::Signals,
    tail: crate::tail::Tail,
    follow: Follow,
    release: End,
    _lib: libloading::Library,
    clips: BTreeMap<String, [usize; 3]>,
    poses: Vec<f32>,
    last: String,
    previous_phase: f32,
    motion: crate::limbs::Accent,
    motion_rng: fastrand::Rng,
    warmth: f32,
    target: [f32; 2],
    blend: crate::limbs::blend::Blend,
    transfer: Transfer,
    form: Form,
    rig: Option<crate::limbs::rig::Rig>,
    m: [f32; 944],
    buf: Vec<u8>,
    short: bool,
    pub paw: [f32; 2],
    pub pads: [[f32; 2]; 4],
    pub muzzle: [f32; 2],
    pub grip: [f32; 2],
}
impl Drop for Actor {
    fn drop(&mut self) {
        unsafe { (self.release)(self.scene) }
    }
}
impl Actor {
    pub fn load(root: &Path, library: &Path, p: &Profile) -> Result<Self, String> {
        let get = |name: &str| fs::read(root.join(name)).map_err(|e| format!("{name} · {e}"));
        let clips: BTreeMap<String, [usize; 3]> =
            serde_json::from_slice(&get("motion.json")?).map_err(|e| e.to_string())?;
        let poses: Vec<_> = get(&format!("{}.skel", p.body))?
            .chunks_exact(4)
            .map(|p| f32::from_le_bytes(p.try_into().unwrap()))
            .collect();
        if poses.iter().any(|x| !x.is_finite())
            || clips.values().any(|&[a, b, c]| {
                b == 0 || c == 0 || a.saturating_add(b.saturating_mul(c)) > poses.len() / 928
            })
        {
            return Err("Squelette invalide".into());
        }
        let rig = crate::limbs::rig::Rig::load(root, &p.id, &p.body)?;
        let mut m = [0.; 944];
        let shape = get(&format!("Studio/{}.form", p.id))?;
        if shape.len() < 16 {
            return Err("Profil incomplet".into());
        }
        let morph = |i: usize| f32::from_le_bytes(shape[i * 4..i * 4 + 4].try_into().unwrap());
        for (j, rgb, w) in [(928, p.color, p.pattern), (932, p.eyes, 0)] {
            for i in 0..3 {
                m[j + i] = ((rgb >> (16 - 8 * i)) & 255) as f32 / 255.
            }
            m[j + 3] = w as f32;
        }
        m[938] = (1. - morph(2)) * 0.077;
        m[939] = morph(3);
        m[940] = morph(0);
        m[941] = morph(1);
        unsafe {
            let lib = libloading::Library::new(library).map_err(|e| e.to_string())?;
            let open = *lib
                .get::<Open>(b"praline_open_v1")
                .map_err(|e| e.to_string())?;
            let draw = *lib
                .get::<Draw>(b"praline_draw_v1")
                .map_err(|e| e.to_string())?;
            let sweep = *lib
                .get::<Sweep>(b"praline_sweep_v1")
                .map_err(|e| e.to_string())?;
            let follow = *lib
                .get::<Follow>(b"praline_follow_v1")
                .map_err(|e| e.to_string())?;
            let release = *lib
                .get::<End>(b"praline_release_v1")
                .map_err(|e| e.to_string())?;
            let names =
                [root.to_string_lossy().as_ref(), &p.body, &p.id].map(|s| CString::new(s).unwrap());
            let scene = open(names[0].as_ptr(), names[1].as_ptr(), names[2].as_ptr());
            if scene.is_null() {
                return Err("Initialisation de FERRO impossible".into());
            }
            Ok(Self {
                scene,
                draw,
                sweep,
                angle: 0.,
                scale: 2.25,
                follow,
                release,
                _lib: lib,
                clips,
                poses,
                last: String::new(),
                previous_phase: 0.,
                motion: Default::default(),
                motion_rng: fastrand::Rng::new(),
                stride: 0.,
                carry: Default::default(),
                intent: Default::default(),
                signals: Default::default(),
                tail: Default::default(),
                warmth: 0.6,
                target: [48., 44.],
                blend: Default::default(),
                transfer: Transfer::default(),
                rig,
                form: Form::for_cat(&p.id),
                m,
                buf: vec![0; 768 * 768 * 4],
                short: p.body == "Roux",
                paw: [0.; 2],
                pads: [[0.; 2]; 4],
                muzzle: [0.; 2],
                grip: [0.; 2],
            })
        }
    }
    pub fn character(&mut self, female: bool, warmth: f32, condition: f32) {
        self.m[935] = (if female { -1. } else { 1. }) * (1. + 0.5 * condition.clamp(-1., 1.));
        self.warmth = warmth.clamp(0., 1.);
    }
    pub fn frame(
        &mut self,
        clip: &str,
        t: f32,
        variant: usize,
        dt: f32,
        aim: [f32; 2],
    ) -> RgbaImage {
        let seated = matches!(clip, "arch" | "nuzzle") && crate::limbs::petting::seated(variant);
        let base = match clip {
            _ if seated => "groom",
            "nuzzle" | "swat" => "idle",
            "nest" => "curl",
            "embrace" => "curl",
            "recoil" => "flick",
            _ => clip,
        };
        let [start, count, options] = self.clips[base];
        // The airborne take has a very fast wrist sweep. Distribute that
        // travel across the push, keeping skin, IK and hind load in phase.
        let t = if clip == "launch" {
            t + 0.057
                * (std::f32::consts::TAU * (t - 0.20)).sin()
                * (std::f32::consts::PI * t).sin()
        } else if clip == "reach" {
            // Ease the whole rise, including the IK lift. The paw can
            // still accelerate briefly once the shoulders are upright.
            t - 0.021 * (std::f32::consts::TAU * t).sin()
        } else {
            t
        };
        let restart = t < self.previous_phase
            && matches!(
                clip,
                "arch"
                    | "nuzzle"
                    | "recoil"
                    | "flick"
                    | "belly"
                    | "groom"
                    | "swat"
                    | "catch"
                    | "reach"
                    | "rub"
                    | "embrace"
            );
        self.previous_phase = t;
        if self.last != clip || restart {
            self.motion = crate::limbs::Accent::sample(&mut self.motion_rng, self.warmth);
            self.motion.touch = variant;
            self.blend.begin(&self.m, &self.last, clip);
            self.transfer.begin(
                &mut self.blend,
                &self.last,
                clip,
                dt,
                self.stride,
                self.intent,
            );
            self.last = clip.into();
        }
        let travel = t;
        let t = self.transfer.phase(t);
        let time = if clip == "nest" {
            let roll = ((t - 0.49) / 0.51).clamp(0., 1.);
            0.72 + 0.28 * roll * roll * (3. - 2. * roll)
        } else if seated {
            let u = (t.min(1. - t) / 0.31).clamp(0., 1.);
            0.167 * u * u * (3. - 2. * u)
        } else if clip == "groom" {
            // Use only the sit-down of the source take. The head and paws
            // are choreographed together by the live grooming controller.
            let q = (t.min(1. - t) / 0.19).clamp(0., 1.);
            0.17 * (q - 0.026 * (q * std::f32::consts::TAU).sin())
        } else if clip == "launch" {
            // Let the forelegs leave their support just before the hips
            // extend. Spread the fast wrist sweep over the whole push-off.
            t + 0.173 * (t * std::f32::consts::PI).sin()
        } else if matches!(clip, "run" | "sprint") {
            // Give each change of support more frames, recovering the lost
            // time in suspension. Both ends keep the same phase velocity.
            let k = 2. * std::f32::consts::TAU;
            t - 0.017 * ((k * (t - 0.078)).sin() + (k * 0.078).sin())
        } else if clip == "rebound" {
            t + 0.067 * (t * std::f32::consts::TAU).sin()
        } else if clip == "turn" {
            t + 0.039 * (t * std::f32::consts::TAU).sin()
        } else if clip == "jump" && self.angle != 0. {
            0.88 * t + 0.12 * t * t + 0.044 * (t * std::f32::consts::TAU).sin()
        } else if clip == "reach" {
            // Shorter dwell at maximum extension, slower rise and descent.
            let x = t.clamp(0., 1.);
            x - 0.060 * (x * std::f32::consts::TAU).sin()
                + 0.015 * (2. * x * std::f32::consts::TAU).sin()
        } else {
            t
        };
        let time = if clip == "embrace" {
            let ease = |v: f32| {
                let a = v.clamp(0., 1.);
                a * a * (3. - 2. * a)
            };
            let fall = ease(t / 0.314);
            let rise = ease((1. - t) / 0.241);
            (0.694 + 0.026 * (t * 19. + variant as f32).sin()) * fall * rise
        } else {
            time
        };
        let phase = time.clamp(0., 1.) * (count - 1) as f32;
        let at = (start + variant % options * count) * 928;
        // Do not jump the wrist or the gaze if the pointer crosses the
        // entire desktop between two frames. Collision still uses the real target.
        let follow = (self.follow)(dt);
        let before = self.target[0];
        for (v, w) in self.target.iter_mut().zip(aim) {
            let next = w.clamp(-90., 145.);
            *v += ((next - *v) * follow).clamp(-dt * 380., dt * 380.);
        }
        let aim = self.target;
        if matches!(clip, "arch" | "nuzzle") && dt > 0. {
            // Lean through a long stroke, then roll back towards the hand
            // on reversal. Suppress the initial pointer acquisition.
            let drag = if t < 0.09 {
                0.
            } else {
                ((aim[0] - before) / (dt * 56.)).tanh()
            };
            self.motion.drag += (drag - self.motion.drag) * (1. - (-dt * 11.).exp());
        }
        let f = self.blend.advance(&self.m, dt);
        crate::limbs::blend::sample(&mut self.m, &self.poses[at..], count, phase);
        if clip == "nest" {
            let [start, count, _] = self.clips["settle"];
            crate::limbs::instinct::nest(&mut self.m, &self.poses[start * 928..], count, t);
        }
        self.blend.camera(&mut self.m, f);
        let m = &mut self.m;
        // A continuous clock for the rib cage and ears. It must not reset
        // at a clip boundary or when a walk cycle loops.
        m[937] = (m[937] + dt.max(0.)).rem_euclid(std::f32::consts::TAU * 100.);
        m[927] = if self.scale <= 1.1 {
            1.
        } else if self.scale < 2. {
            2.
        } else {
            0.
        };
        m[936] = m[924];
        m[942] = m[925];
        m[943] = m[926];
        // Camera follows the line of approach, independently of skin
        // interpolation. Retain the same framing on each side of the rim.
        if self.angle != 0. {
            m[912] = 0.29 + self.angle;
            m[923] = 0.86 * (self.angle.abs() / 1.19).min(1.);
        }
        let (sn, cs) = m[912].sin_cos();
        let (st, ct) = m[913].sin_cos();
        let right = Vec3::new(sn, 0., cs);
        let up = Vec3::new(cs * st, ct, -sn * st);
        let bone = |m: &[f32], i: usize| Mat4::from_cols_slice(&m[i * 16..][..16]);
        let foot = if self.short { 26 } else { 27 };
        let tip = if self.short {
            Vec3::new(-0.057, 0.026, 0.405)
        } else {
            Vec3::new(-0.065, 0.019, 0.376)
        };
        let start = self.clips["idle"][0] * 928;
        if clip == "nest" {
            let q = ((t - 0.505) / 0.414).clamp(0., 1.);
            if q > 0. {
                let ground = m[920];
                crate::limbs::expression(m, "curl", q, variant, aim, self.motion);
                let r = q * q * (3. - 2. * q);
                m[920] = ground * (1. - r) + r * m[920] + 0.12 * r * (1. - r);
            }
        } else {
            crate::limbs::expression(m, clip, t, variant, aim, self.motion);
        }
        if matches!(clip, "look" | "idle" | "walk" | "sniff") {
            let clock = m[937];
            let phase = (0.94 * clock + 1.32 * (clock * 0.29).sin() + 2.8).cos();
            let blink = ((phase - 0.987) / 0.013).clamp(0., 1.);
            m[918] = blink * blink;
        }
        if matches!(
            clip,
            "walk"
                | "run"
                | "sprint"
                | "stalk"
                | "idle"
                | "look"
                | "sniff"
                | "arch"
                | "nuzzle"
                | "focus"
                | "flick"
                | "eager"
                | "rub"
                | "recoil"
                | "turn"
        ) {
            self.form.intent = self.intent;
            crate::limbs::gait::place_profile(
                m,
                self.short,
                clip,
                t,
                self.stride,
                self.motion,
                self.form,
            );
        } else {
            crate::limbs::solve(
                m,
                &self.poses[start..],
                self.short,
                clip,
                t,
                variant,
                (aim, self.motion),
            );
        }
        if clip == "jump" && self.angle != 0. {
            crate::limbs::grip_sill(m, t);
        }
        self.tail.pose(m, self.short, clip, t, dt, self.signals);
        if matches!(clip, "look" | "focus" | "stalk") {
            let pivot = bone(m, 55).transform_point3(Vec3::new(0., 0.46, 0.38));
            let tilt = ((aim[1] - 55.) / 180.).clamp(-0.26, 0.25);
            for (i, k) in [(55, 1.), (56, 0.5)] {
                let rot = Mat4::from_rotation_x(-tilt * k);
                let moved = Mat4::from_translation(pivot)
                    * rot
                    * Mat4::from_translation(-pivot)
                    * bone(m, i);
                m[i * 16..][..16].copy_from_slice(&moved.to_cols_array());
            }
        }
        if matches!(clip, "launch" | "jump" | "land") && self.angle.abs() < 0.3 {
            let (goal, weight) = match clip {
                "launch" => (aim, 0.65 + 0.22 * t),
                "jump" => ([52., 73. - 64. * t], 0.87),
                _ => ([52., 12. + 32. * t], 0.87 * (1. - t * t)),
            };
            crate::limbs::instinct::sight(m, goal, weight);
        }
        if matches!(clip, "focus" | "catch") {
            crate::limbs::instinct::sight(
                m,
                aim,
                if clip == "focus" {
                    0.9 * t.min(0.46) / 0.46
                } else {
                    0.84
                },
            );
        }
        if matches!(clip, "lift" | "held") {
            self.carry.apply(m, clip, t, self.short);
        }
        if self.short && !matches!(clip, "walk" | "stalk" | "run" | "sprint") {
            crate::limbs::support_neck(m);
        }
        self.transfer.apply(&self.blend, m, travel, f);
        // Blend in reference space so offsets never accumulate.
        let mut output = *m;
        let m = &mut output;
        let mut pads = crate::limbs::gait::pads(self.short);
        let reference = pads[3].1;
        if let Some(rig) = &self.rig {
            rig.fit(m, &mut pads);
        }
        let tip = tip + pads[3].1 - reference;
        // Through take-off and landing the lowest pad fixes the ground plane.
        // Do not let a strand or a swinging tail act as a fifth leg.
        if matches!(clip, "launch" | "land") {
            let supporting = if clip == "launch" {
                &pads[..2]
            } else {
                &pads[2..]
            };
            let contact = supporting
                .iter()
                .map(|&(i, p)| up.dot(bone(m, i).transform_point3(p)))
                .fold(f32::INFINITY, f32::min);
            // Incoming airborne bones are still below bind zero during
            // the blend. The new floor must follow the actual weighted pad.
            m[920] = contact - 0.007;
        }
        assert!(
            unsafe { (self.draw)(self.scene, m.as_ptr(), self.buf.as_mut_ptr()) },
            "FERRO"
        );
        let (mut x0, mut x1, mut y0, mut y1) = (768i32, 0i32, 768i32, 0i32);
        for (y, line) in self.buf.chunks_exact(768 * 4).enumerate() {
            // Exclude isolated fragments. The old alpha>0 bounds could let a stray
            // triangle at the model origin lift the paws by more than 50 render pixels.
            let mut pixels = line
                .chunks_exact(4)
                .enumerate()
                .filter(|(_, v)| v[3] > 96)
                .map(|(i, _)| i);
            if let Some(x) = pixels.next() {
                if let Some(sixth) = pixels.nth(4) {
                    let last = pixels.next_back().unwrap_or(sixth);
                    x0 = x0.min(x as i32);
                    x1 = x1.max(last as i32);
                    y0 = y0.min(y as i32);
                    y1 = y as i32;
                }
            }
        }
        // Retain antialiasing and the fine ends of whiskers within this guard band.
        x0 = (x0 - 14).max(0);
        x1 = (x1 + 14).min(767);
        y0 = (y0 - 8).max(0);
        let mut out = RgbaImage::new(576, 432);
        if x0 > x1 {
            return out;
        }
        let center = 1. - (1. - m[922]).abs() + m[923];
        let body = 24. + m[921];
        let mut dx = (center * (288 - (x0 + x1) / 2) as f32
            - (1. - center) * 1.5 * (64. + if m[922] > 1. { -body } else { body }))
            as i32;
        // The turning cat pivots on the body. Framing by outer fur made
        // the feet slide sideways at every flick of the tail.
        if clip == "turn" || self.angle != 0. {
            dx = (-96. - 1.5 * body * (cs / 0.29f32.cos()).clamp(-1., 1.)).round() as i32;
        }
        // The extra 14 pixels of transparent gutter should not move the
        // camera during stance. The tail bends in depth to stay in frame.
        if !matches!(clip, "walk" | "stalk" | "run" | "sprint") {
            dx = dx.max(-x0).min(575 - x1);
        }
        let rise = if matches!(clip, "run" | "sprint") {
            (507 - y1).max(0).min((395 - y1 + y0).max(0))
        } else {
            0
        };
        let dy = 395 - y1 - rise;
        let point = |i, v: Vec3| {
            let v = (bone(m, i) * v.extend(1.)).truncate();
            [
                ((96 + dx) as f32 + 336. * right.dot(v)) / 3.,
                ((y1 - 384 + rise) as f32 + 336. * (up.dot(v) - 0.37)) / 3.,
            ]
        };
        self.paw = point(foot, tip);
        self.pads = pads.map(|(i, p)| point(i, p));
        let delta = |j| self.rig.as_ref().map_or(Vec3::ZERO, |r| r.marker(j));
        self.grip = point(15, Vec3::new(0., 0.491, 0.316) + delta(15));
        self.muzzle = point(55, crate::limbs::muzzle(self.short) + delta(47));
        let start = x0.max(-dx);
        let end = (x1 + 1).min(576 - dx);
        for y in y0.max(-dy)..=y1.min(431 - dy) {
            let at = ((y * 768 + start) * 4) as usize;
            let to = (((y + dy) * 576 + start + dx) * 4) as usize;
            let n = ((end - start) * 4) as usize;
            out.as_mut()[to..to + n].copy_from_slice(&self.buf[at..at + n]);
        }
        if clip == "embrace" {
            hand_echo(&mut out, t, self.target, self.pads[2], self.paw);
        }
        out
    }
}

// A small, tinted play cursor rides between the projected paws. The system
// pointer, its events and its click target always stay under user control.
fn hand_echo(out: &mut RgbaImage, t: f32, hand: [f32; 2], far: [f32; 2], near: [f32; 2]) {
    use glam::Vec2;
    let ease = |v: f32| {
        let a = v.clamp(0., 1.);
        a * a * (3. - 2. * a)
    };
    let alpha = ease((t - 0.18) / 0.11) * ease((0.82 - t) / 0.10);
    if alpha <= 0. {
        return;
    }
    let pull = ease((t - 0.215) / 0.22);
    let touch = Vec2::from_array(hand);
    let paws = (Vec2::from_array(far) + Vec2::from_array(near)) * 0.5;
    let p = touch.lerp(paws, pull) + Vec2::Y * (19. * pull * (1. - pull));
    let eye = Vec2::new(288. + 3. * p.x, 395. - 3. * p.y);
    let rotation = Vec2::from_angle(0.27 * pull - 0.14 * (t * 12.).sin());
    let tip = eye - rotation.rotate(Vec2::new(8., 11.));
    for y in (eye.y as i32 - 29)..=(eye.y as i32 + 29) {
        for x in (eye.x as i32 - 29)..=(eye.x as i32 + 29) {
            let v = Vec2::new(rotation.x, -rotation.y).rotate(Vec2::new(x as f32, y as f32) - tip);
            let d = (-v.x)
                .max((0.82 * v.x - 0.58 * v.y).max((v.x - 17.).max(v.y - 23.)))
                .max((v.y - 15.).min(v.x - 6. - (23. - v.y) * 0.46));
            if d > 2.6 {
                continue;
            }
            let Some(pixel) = out.get_pixel_mut_checked(x as u32, y as u32) else {
                continue;
            };
            let opacity = alpha * (2.5 - d).clamp(0., 1.) * 0.94;
            let edge = (d + 0.6).clamp(0., 1.);
            let fill = [62. + v.y * 2., 100. + v.y, 200. + v.y * 1.6, 255.];
            for (dst, src) in pixel.0.iter_mut().zip(fill) {
                *dst = (*dst as f32 * (1. - opacity) + opacity * (src + (255. - src) * edge))
                    .round() as u8;
            }
        }
    }
}
impl Actor {
    pub fn bowl(&self, water: bool, fill: f32, time: f32, front: bool) -> RgbaImage {
        let mut out = RgbaImage::new(288, 192);
        unsafe {
            let draw = self
                ._lib
                .get::<unsafe extern "C" fn(bool, f32, f32, bool, *mut u8)>(b"praline_bowl_v1")
                .unwrap();
            draw(water, fill, time, front, out.as_mut_ptr());
        }
        out
    }
}
