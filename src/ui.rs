use crate::{
    art::Profile,
    brain::{self, SIGNALS, TRAITS},
    life::Life,
    surface::Rect,
};
use ab_glyph::{point, Font, FontArc, ScaleFont};
use image::{imageops, Rgba, RgbaImage};
use std::path::Path;
pub const W: f32 = 484.;
pub const H: f32 = 602.;
const INK: u32 = 0xf5f6ef;
const SUB: u32 = 0xccd6e0;
const MINT: u32 = 0x75e3ba;
const GOLD: u32 = 0xffbb75;
const BG: u32 = 0x101822;
const CARD: u32 = 0x1c2836;
const RAIL: u32 = 0x314254;
const SKY: u32 = 0x89bfff;
#[derive(Clone, Copy)]
pub enum Cmd {
    Tab(usize),
    History(usize),
    Preference(usize),
    Pause,
    Close,
    Quit,
    Recall,
    Feed(&'static str),
    Select(usize),
    Page(usize),
    Size(f32),
    Toggle(usize),
    Toy(usize),
    #[cfg(target_os = "macos")]
    Grant,
}
pub struct Ui {
    fonts: [FontArc; 2],
    img: RgbaImage,
    buttons: Vec<(Rect, Cmd)>,
    pub tab: usize,
    page: usize,
    older: usize,
    pub preference: Option<usize>,
    portraits: Vec<RgbaImage>,
    pub bowls: Vec<RgbaImage>,
}
fn rgb(c: u32) -> Rgba<u8> {
    Rgba([(c >> 16) as u8, (c >> 8) as u8, c as u8, 255])
}
fn tint(x: u32, y: u32, f: f32) -> u32 {
    let a = rgb(x);
    let b = rgb(y);
    (0..3).fold(0, |v, i| {
        v * 256 + ((1. - f) * a[i] as f32 + f * b[i] as f32) as u32
    })
}
fn small(img: &RgbaImage, w: u32, h: u32) -> RgbaImage {
    imageops::resize(img, w, h, imageops::FilterType::Lanczos3)
}
impl Ui {
    pub fn new(root: &Path, cats: &[Profile]) -> Self {
        #[cfg(target_os = "macos")]
        let fonts = [450., 640.].map(|weight| {
            use ab_glyph::{FontVec, VariableFont};
            let mut f = FontVec::try_from_vec(
                std::fs::read("/System/Library/Fonts/SFNS.ttf").expect("Police système"),
            )
            .unwrap();
            f.set_variation(b"wght", weight);
            FontArc::new(f)
        });
        #[cfg(windows)]
        let files = [
            "C:/Windows/Fonts/segoeui.ttf",
            "C:/Windows/Fonts/segoeuib.ttf",
        ];
        #[cfg(windows)]
        let fonts = files
            .map(|p| FontArc::try_from_vec(std::fs::read(p).expect("Police système")).unwrap());
        let portraits = cats
            .iter()
            .map(|cat| {
                small(
                    &image::open(root.join(format!("Portraits/{}.png", cat.id)))
                        .unwrap()
                        .into_rgba8(),
                    238,
                    178,
                )
            })
            .collect();
        Self {
            fonts,
            img: RgbaImage::new(W as u32 * 2, H as u32 * 2),
            buttons: vec![],
            tab: 0,
            page: 0,
            older: 0,
            preference: None,
            portraits,
            bowls: vec![],
        }
    }
    pub fn hit(&self, x: f32, y: f32) -> Option<Cmd> {
        self.buttons
            .iter()
            .rev()
            .find(|(r, _)| r.contains(x, y))
            .map(|(_, c)| *c)
    }
    pub fn history(&mut self, page: usize) {
        self.older = page;
    }
    pub fn flip(&mut self, n: usize) {
        self.page = n
    }
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, r: i32, col: u32) {
        let c = rgb(col);
        let r = 2 * r.min(w / 2).min(h / 2);
        let glass = matches!(col, CARD | RAIL | BG | MINT) && h > 18;
        for j in 0..h * 2 {
            let d = (r - j).max(j + 1 - 2 * h + r).max(0);
            let inset = r - ((r * r - d * d) as f32).sqrt().round() as i32;
            let fade = 1. - j as f32 / (2 * h) as f32;
            for i in inset..(w * 2 - inset) {
                if let Some(p) = self
                    .img
                    .get_pixel_mut_checked((2 * x + i) as u32, (2 * y + j) as u32)
                {
                    *p = c;
                    if glass {
                        let edge = i == inset || i + 1 == w * 2 - inset || j == 0 || j == 2 * h - 1;
                        let light = (1. - i as f32 / (2 * w) as f32) * fade;
                        let glow = (fade * fade * if col == BG { 9. } else { 15. }
                            + light * 10.
                            + if edge { 27. + 76. * light } else { 0. })
                            as u8;
                        for k in 0..3 {
                            p[k] = p[k].saturating_add(glow)
                        }
                        #[cfg(target_os = "macos")]
                        {
                            p[3] = match col {
                                BG => 160,
                                RAIL => 192,
                                MINT => 239,
                                _ => 154,
                            };
                            for k in 0..3 {
                                p[k] = (p[k] as u16 * p[3] as u16 / 255) as u8
                            }
                        }
                    }
                }
            }
        }
    }
    #[allow(clippy::too_many_arguments)] // A single, explicit call per label.
    fn text(&mut self, x: i32, y: i32, size: i32, c: u32, s: &str, bold: bool, max: i32) {
        let font = &self.fonts[bold as usize];
        let mut scale = size as f32 * 2.19;
        let f = font.as_scaled(scale);
        let width = s.chars().map(|ch| f.h_advance(f.glyph_id(ch))).sum::<f32>();
        if width > max as f32 * 2. {
            scale *= max as f32 * 2. / width
        }
        let f = font.as_scaled(scale);
        let mut pos = point((x * 2) as f32, (y * 2) as f32 + f.ascent());
        for ch in s.chars() {
            let id = f.glyph_id(ch);
            let g = id.with_scale_and_position(scale, pos);
            pos.x += f.h_advance(id);
            if let Some(o) = font.outline_glyph(g) {
                let min = o.px_bounds().min;
                let ink = rgb(c);
                o.draw(|i, j, v| {
                    if let Some(p) = self.img.get_pixel_mut_checked(
                        (min.x as i32 + i as i32) as u32,
                        (min.y as i32 + j as i32) as u32,
                    ) {
                        for k in 0..4 {
                            p[k] = (p[k] as f32 * (1. - v) + ink[k] as f32 * v) as u8
                        }
                    }
                });
            }
        }
    }
    fn btn(&mut self, r: [i32; 4], text: &str, cmd: Cmd, selected: bool) {
        let [x, y, w, h] = r;
        self.rect(x, y, w, h, h / 2, if selected { MINT } else { RAIL });
        let font = self.fonts[1].as_scaled(14. * 2.19);
        let width = text
            .chars()
            .map(|ch| font.h_advance(font.glyph_id(ch)))
            .sum::<f32>()
            * 0.5;
        let offset = ((w as f32 - width) * 0.5).round().max(10.) as i32;
        self.text(
            x + offset,
            y + (h - 16) / 2,
            14,
            if selected { BG } else { INK },
            text,
            true,
            w - 20,
        );
        self.buttons
            .push((Rect::new(x as f32, y as f32, w as f32, h as f32), cmd));
    }
    fn bar(&mut self, x: i32, y: i32, w: i32, label: &str, v: f32, c: u32) {
        self.text(x, y, 14, INK, label, true, w - 48);
        self.text(
            x + w - 42,
            y,
            14,
            c,
            &format!("{:.0} %", 100. * v),
            true,
            44,
        );
        self.rect(x, y + 24, w, 6, 3, RAIL);
        self.rect(x, y + 24, (w as f32 * v.clamp(0., 1.)) as i32, 6, 3, c)
    }
    fn wire(&mut self, x: i32, y: i32, u: i32, v: i32, c: u32) {
        for i in 0..2 * (u - x) {
            let f = i as f32 / (2 * (u - x)) as f32;
            let j = (2. * (v - y) as f32 * f) as i32;
            self.img
                .put_pixel((x * 2 + i) as u32, (y * 2 + j) as u32, rgb(c));
            self.img
                .put_pixel((x * 2 + i) as u32, (y * 2 + j + 1) as u32, rgb(c));
        }
    }
    pub fn draw(&mut self, life: &Life, cats: &[Profile], ax: i32) -> &RgbaImage {
        use Cmd::*;
        #[cfg(windows)]
        let _ = ax;
        self.buttons.clear();
        self.img.fill(0);
        self.rect(0, 0, 484, 602, 25, BG);
        let cat = &life.cat;
        let n = &cat.needs;
        let b = &n.memory;
        let cfg = &life.cfg;
        let id = cats.iter().position(|p| p.id == cfg.id).unwrap_or(0);
        self.text(22, 16, 24, INK, "Praline", true, 95);
        self.rect(122, 27, 8, 8, 4, if life.pause { GOLD } else { MINT });
        self.text(
            137,
            22,
            14,
            SUB,
            if life.pause {
                "En pause"
            } else {
                action(life.active.clip)
            },
            false,
            181,
        );
        self.btn(
            [325, 13, 91, 32],
            if life.pause { "Reprendre" } else { "Pause" },
            Pause,
            false,
        );
        self.btn([425, 13, 38, 32], "×", Close, false);
        for (i, t) in ["Mon chat", "Cerveau", "Caractère", "Réglages"]
            .iter()
            .enumerate()
        {
            self.btn(
                [20 + i as i32 * 112, 58, 107, 34],
                t,
                Tab(i),
                self.tab == i || matches!(self.tab, 5 | 6) && i == 1 || self.tab == 4 && i == 0,
            )
        }
        match self.tab {
            0 => {
                self.rect(20, 107, 443, 118, 16, CARD);
                imageops::overlay(&mut self.img, &self.portraits[id], 54, 239);
                self.buttons
                    .push((Rect::new(21., 108., 440., 116.), Tab(4)));
                self.text(153, 123, 20, INK, &cats[id].title, true, 294);
                self.text(153, 152, 15, SUB, &cats[id].description, false, 281);
                self.btn([153, 179, 161, 31], "Choisir un chat", Tab(4), false);
                self.bar(24, 245, 199, "Satiété", n.food, GOLD);
                self.bar(257, 245, 199, "Hydratation", n.water, SKY);
                self.bar(24, 292, 199, "Énergie", cat.energy, MINT);
                self.bar(257, 292, 199, "Confiance", cat.trust, 0xe5a9df);
                for (i, (k, t)) in [
                    ("food", "Servir un repas"),
                    ("water", "Donner à boire"),
                    ("mint", "Cataire"),
                ]
                .iter()
                .enumerate()
                {
                    let x = 20 + 150 * i as i32;
                    self.rect(x, 349, 143, 118, 12, CARD);
                    self.buttons
                        .push((Rect::new(x as f32, 349., 143., 118.), Feed(k)));
                    if let Some(icon) = self.bowls.get(i) {
                        imageops::overlay(&mut self.img, icon, x as i64 * 2 + 46, 703);
                    }
                    let label = if i == 2 && n.cooldown > 0. {
                        format!("{:.0} s", n.cooldown.ceil())
                    } else {
                        t.to_string()
                    };
                    self.btn([x + 7, 425, 129, 34], &label, Feed(k), false)
                }
                self.text(22, 486, 14, SUB, "JOUET", true, 75);
                for (i, name) in ["Aucun", "Laser", "Pelote", "Plume"].iter().enumerate() {
                    self.btn(
                        [20 + i as i32 * 112, 510, 106, 32],
                        name,
                        Toy(i),
                        cfg.toy == i,
                    )
                }
            }
            1 => {
                self.text(22, 110, 19, INK, "Activité neuronale", true, 221);
                for (i, sample) in b.history.iter().rev().take(17).enumerate() {
                    let v = *sample;
                    let h = (v * 29.).round() as i32;
                    self.rect(
                        295 - i as i32 * 5,
                        130 - h,
                        3,
                        h,
                        1,
                        tint(RAIL, MINT, (v * 1.6).min(1.)),
                    );
                }
                self.text(
                    317,
                    114,
                    13,
                    MINT,
                    &format!("{} décisions", b.decisions),
                    true,
                    143,
                );
                self.rect(20, 143, 443, 236, 14, CARD);
                self.text(34, 156, 12, SUB, "ENTRÉES", true, 114);
                self.text(188, 156, 12, SUB, "1 024 NEURONES", true, 130);
                self.text(345, 156, 12, SUB, "SCORES", true, 103);
                for (i, label) in SIGNALS.iter().enumerate() {
                    let y = 183 + i as i32 * 23;
                    let v = b.signals[i];
                    self.text(33, y, 12, INK, label, false, 81);
                    self.text(
                        118,
                        y,
                        12,
                        if v < 0. { GOLD } else { MINT },
                        &format!("{:.0}", 100. * v),
                        true,
                        32,
                    );
                    self.rect(
                        149,
                        y + 3,
                        7,
                        7,
                        4,
                        tint(RAIL, if v < 0. { GOLD } else { MINT }, v.abs().min(1.)),
                    );
                }
                for (rank, (act, score)) in b.ranked.iter().take(3).enumerate() {
                    let y = 190 + rank as i32 * 60;
                    let c = if rank == 0 { MINT } else { SUB };
                    self.rect(324, y + 9, 8, 8, 4, c);
                    self.text(341, y, 14, c, act.label(), true, 112);
                    self.text(341, y + 19, 13, SUB, &format!("{score:+.2}"), false, 110);
                }
                for (j, &v) in b.context.iter().enumerate() {
                    let x = 161 + (j % 32) as i32 * 5;
                    let y = 186 + (j / 32) as i32 * 5;
                    self.rect(
                        x,
                        y,
                        4,
                        4,
                        2,
                        tint(RAIL, if v < 0. { GOLD } else { MINT }, v.abs().min(1.)),
                    );
                }
                self.text(22, 394, 14, SUB, "Dernier choix", false, 115);
                self.text(
                    142,
                    393,
                    15,
                    INK,
                    &format!(
                        "{}  →  {}",
                        brain::cue_name(&b.reason),
                        b.decision.map(|a| a.label()).unwrap_or("Observation")
                    ),
                    true,
                    314,
                );
                self.text(22, 421, 14, SUB, "Apprentissage", false, 116);
                self.text(
                    142,
                    421,
                    14,
                    INK,
                    &format!("{} expériences  ·  {} mises à jour", b.count, b.steps),
                    true,
                    317,
                );
                self.text(22, 449, 14, SUB, "Dernier effet", false, 113);
                self.text(
                    142,
                    448,
                    14,
                    GOLD,
                    &b.last
                        .as_ref()
                        .map(|v| {
                            format!(
                                "{}  {:+.1} pts   ·   erreur {:+.2}",
                                brain::cue_name(v),
                                b.change * 100.,
                                b.error
                            )
                        })
                        .unwrap_or_else(|| "En attente d’une expérience".into()),
                    true,
                    314,
                );
                self.text(
                    22,
                    482,
                    13,
                    SUB,
                    "Le vert indique une activation positive, l’ambre une négative.",
                    false,
                    435,
                );
                self.btn([22, 508, 215, 32], "Courbe d’apprentissage ›", Tab(5), true);
                self.text(
                    250,
                    516,
                    13,
                    SUB,
                    &format!("{} contacts sur {} tentatives", b.contacts, b.attempts),
                    false,
                    210,
                );
            }
            2 => {
                self.text(22, 110, 20, INK, "Tempérament individuel", true, 340);
                let details = [
                    "Cherche des appuis inexplorés",
                    "Recherche le contact et les caresses",
                    "Poursuit plus volontiers les jouets",
                    "Tolère mieux les gestes répétés",
                    "S’élance plus vite vers une cible",
                    "Réagit plus vivement au repas",
                ];
                for (i, label) in TRAITS.iter().enumerate() {
                    let y = 149 + i as i32 * 52;
                    self.bar(
                        22,
                        y,
                        171,
                        label,
                        b.traits[i],
                        if i % 2 == 0 { GOLD } else { MINT },
                    );
                    self.text(215, y + 5, 13, SUB, details[i], false, 250);
                }
                self.text(22, 467, 14, SUB, "PRÉFÉRENCES APPRISES", true, 280);
                self.btn([313, 458, 150, 29], "Voir l’évolution ›", Tab(6), false);
                let mut prefs = b
                    .weights
                    .keys()
                    .map(|k| (brain::cue_name(k), b.affinity(k)))
                    .collect::<Vec<_>>();
                prefs.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()));
                if prefs.is_empty() {
                    self.text(
                        22,
                        500,
                        14,
                        INK,
                        "Elles apparaîtront après les premières expériences.",
                        false,
                        436,
                    )
                }
                for (i, (name, v)) in prefs.iter().take(3).enumerate() {
                    let x = 22 + 147 * i as i32;
                    self.text(x, 494, 14, INK, name, true, 136);
                    self.text(
                        x,
                        515,
                        15,
                        if *v < 0. { GOLD } else { MINT },
                        &format!("{:+.0} pts", v * 100.),
                        true,
                        126,
                    );
                }
            }
            3 => {
                self.text(21, 113, 15, SUB, "TAILLE DU CHAT", true, 218);
                for (i, (name, s)) in [("Petit", 1.), ("Moyen", 1.6), ("Grand", 2.25)]
                    .iter()
                    .enumerate()
                {
                    self.btn(
                        [20 + 150 * i as i32, 140, 143, 34],
                        name,
                        Size(*s),
                        cfg.size == *s,
                    )
                }
                let rows = [
                    ("Icônes du Bureau", cfg.desktop),
                    ("Rebords des fenêtres", cfg.windows),
                    ("Éléments dans les apps", cfg.inside),
                    ("Sons du chat", cfg.sound),
                ];
                for (i, (label, on)) in rows.iter().enumerate() {
                    let y = 195 + i as i32 * 44;
                    #[cfg(windows)]
                    if i == 0 || i == 2 {
                        continue;
                    }
                    self.text(22, y + 6, 16, INK, label, true, 295);
                    self.btn(
                        [361, y, 100, 32],
                        if *on { "Activé" } else { "Désactivé" },
                        Toggle(i),
                        *on,
                    )
                }
                self.rect(20, 379, 443, 82, 12, CARD);
                #[cfg(target_os = "macos")]
                if ax == -1 {
                    self.btn([33, 390, 217, 27], "Ouvrir Accessibilité", Grant, false)
                } else {
                    self.text(
                        35,
                        393,
                        14,
                        MINT,
                        &if ax == -2 {
                            "Exploration interne désactivée".into()
                        } else {
                            format!("Accès autorisé   ·   {ax} appuis internes")
                        },
                        true,
                        403,
                    )
                }
                #[cfg(windows)]
                self.text(35, 393, 14, MINT, "Rebords des fenêtres", true, 403);
                self.text(
                    35,
                    427,
                    14,
                    INK,
                    &format!(
                        "{} appuis visibles    ·    {} à portée",
                        life.edges.len(),
                        life.reachable
                    ),
                    false,
                    412,
                );
                self.text(
                    23,
                    483,
                    14,
                    SUB,
                    "Clic gauche pour caresser, clic droit pour porter.",
                    false,
                    435,
                );
                self.text(
                    23,
                    509,
                    14,
                    SUB,
                    "Deux allers-retours du pointeur pour l’appeler.",
                    false,
                    435,
                );
            }
            6 => {
                self.text(22, 112, 19, INK, "Préférences apprises", true, 250);
                self.btn([307, 108, 155, 30], "‹ Apprentissage", Tab(5), false);
                let idx = self
                    .preference
                    .or_else(|| {
                        b.last
                            .as_ref()
                            .and_then(|k| brain::CUES.iter().position(|v| v == k))
                    })
                    .unwrap_or(0);
                let cue = brain::CUES[idx];
                let history = b
                    .records
                    .iter()
                    .rev()
                    .filter(|q| q.cue == cue)
                    .take(96)
                    .collect::<Vec<_>>();
                let name = brain::cue_name(cue);
                self.rect(20, 151, 443, 182, 15, CARD);
                self.text(33, 164, 16, INK, name, true, 124);
                let v = b.affinity(cue) * 100.;
                self.text(
                    160,
                    165,
                    14,
                    if v < 0. { GOLD } else { MINT },
                    &format!("{v:+.1} pts"),
                    true,
                    124,
                );
                if let Some(first) = history.last() {
                    self.text(
                        307,
                        165,
                        13,
                        SUB,
                        &format!("{} observations", history.len()),
                        false,
                        145,
                    );
                    for i in 0..3 {
                        self.text(
                            30,
                            194 + i * 44,
                            11,
                            SUB,
                            ["+100", "0", "−100"][i as usize],
                            false,
                            31,
                        );
                        self.rect(64, 201 + i * 44, 376, 1, 1, RAIL)
                    }
                    let mut x0 = 67;
                    let mut y0 = 245 - (44. * first.before).round() as i32;
                    self.rect(x0 - 2, y0 - 2, 4, 4, 2, SKY);
                    for (i, q) in history.iter().rev().enumerate() {
                        let x = 67 + ((i + 1) * 369 / history.len()) as i32;
                        let y = 245 - (44. * q.after).round() as i32;
                        let color = if q.after >= q.before { MINT } else { GOLD };
                        self.wire(x0, y0, x, y, color);
                        self.rect(x - 2, y - 2, 4, 4, 2, color);
                        (x0, y0) = (x, y);
                    }
                    self.text(
                        34,
                        304,
                        13,
                        SUB,
                        &format!(
                            "Départ {:+.1}    ·    Variation {:+.1} pts",
                            100. * first.before,
                            v - 100. * first.before
                        ),
                        true,
                        384,
                    );
                } else {
                    self.text(
                        34,
                        217,
                        14,
                        SUB,
                        "Pas encore d’historique pour cette situation.",
                        false,
                        403,
                    );
                    self.text(
                        34,
                        247,
                        14,
                        SUB,
                        "Sa prochaine expérience ajoutera un point.",
                        false,
                        403,
                    );
                }
                for (i, &c) in brain::CUES.iter().enumerate() {
                    let x = 20 + (i % 3) as i32 * 150;
                    let y = 348 + (i / 3) as i32 * 38;
                    self.btn([x, y, 143, 32], brain::cue_name(c), Preference(i), idx == i);
                }
            }
            5 => {
                self.text(22, 113, 19, INK, "Apprentissage", true, 175);
                self.btn([206, 110, 147, 29], "Préférences ›", Tab(6), false);
                self.btn([362, 110, 101, 29], "‹ Activité", Tab(1), false);
                self.rect(20, 154, 443, 186, 15, CARD);
                let end = b.records.len().saturating_sub(self.older * 96);
                let start = end.saturating_sub(96);
                let samples = &b.records[start..end];
                self.text(35, 166, 14, INK, "Erreur absolue de prédiction", true, 262);
                self.text(
                    306,
                    166,
                    13,
                    SUB,
                    &format!("{} observations", samples.len()),
                    false,
                    145,
                );
                if samples.is_empty() {
                    self.text(
                        38,
                        223,
                        14,
                        SUB,
                        "Chaque nouvelle expérience crée un point ici.",
                        false,
                        390,
                    );
                    self.text(
                        23,
                        370,
                        15,
                        INK,
                        "Les anciens compteurs sont conservés.",
                        true,
                        429,
                    );
                    self.text(
                        23,
                        398,
                        13,
                        SUB,
                        "La courbe commence à la première observation enregistrée.",
                        false,
                        435,
                    );
                } else {
                    for i in 0..3 {
                        self.text(32, 194 + i * 48, 12, SUB, &format!("{}", 2 - i), false, 21);
                        self.rect(51, 201 + i * 48, 388, 1, 1, RAIL)
                    }
                    let mut last = None;
                    for (i, q) in samples.iter().enumerate() {
                        let x = 54 + (i * 378 / (samples.len() - 1).max(1)) as i32;
                        let pos = start + i;
                        let mean = b.records[pos.saturating_sub(7)..=pos]
                            .iter()
                            .map(|a| a.error.abs())
                            .sum::<f32>()
                            / (pos + 1).min(8) as f32;
                        let y = 297 - (mean * 48.) as i32;
                        if let Some((u, v)) = last {
                            self.wire(u, v, x, y, MINT)
                        }
                        last = Some((x, y));
                        self.rect(x - 2, 295 - (q.error.abs() * 48.) as i32, 4, 4, 2, GOLD);
                        self.rect(x - 2, y - 2, 4, 4, 2, MINT);
                    }
                    self.text(34, 311, 12, GOLD, "Erreur observée", true, 133);
                    self.text(164, 311, 12, MINT, "Moyenne sur 8", true, 140);
                    self.text(
                        316,
                        311,
                        12,
                        SUB,
                        &format!("n° {} – {}", samples[0].n, samples.last().unwrap().n),
                        false,
                        127,
                    );
                    self.text(22, 354, 15, INK, "Associations récentes", true, 225);
                    if start > 0 {
                        self.btn(
                            [250, 349, 103, 27],
                            "‹ Avant",
                            History(self.older + 1),
                            false,
                        )
                    }
                    if self.older > 0 {
                        self.btn(
                            [360, 349, 102, 27],
                            "Après ›",
                            History(self.older - 1),
                            false,
                        )
                    }
                    for (i, q) in samples.iter().rev().take(4).enumerate() {
                        let y = 386 + i as i32 * 31;
                        self.text(22, y, 13, SUB, &format!("n° {}", q.n), false, 62);
                        self.text(91, y, 14, INK, brain::cue_name(&q.cue), true, 117);
                        self.text(
                            226,
                            y,
                            14,
                            if q.after > q.before { MINT } else { GOLD },
                            &format!("{:+.1}  →  {:+.1} pts", q.before * 100., q.after * 100.),
                            true,
                            205,
                        );
                    }
                    self.text(
                        22,
                        521,
                        13,
                        SUB,
                        "Une erreur faible indique un résultat proche de la prédiction.",
                        false,
                        443,
                    );
                }
            }
            _ => {
                for (pos, c) in cats.iter().enumerate().skip(self.page * 9).take(9) {
                    let x = 20 + (pos % 3) as i32 * 150;
                    let y = 109 + ((pos / 3) % 3) as i32 * 129;
                    self.rect(x, y, 143, 122, 12, if pos == id { 0x225348 } else { CARD });
                    imageops::overlay(
                        &mut self.img,
                        &self.portraits[pos],
                        (x * 2 + 24) as i64,
                        (y * 2 + 4) as i64,
                    );
                    self.text(x + 9, y + 96, 13, INK, &c.title, true, 126);
                    self.buttons
                        .push((Rect::new(x as f32, y as f32, 143., 122.), Select(pos)));
                }
                let pages = cats.len().div_ceil(9);
                self.btn(
                    [20, 505, 121, 34],
                    "‹ Précédent",
                    Page((self.page + pages - 1) % pages),
                    false,
                );
                self.text(
                    208,
                    513,
                    15,
                    INK,
                    &format!("{} / {}", self.page + 1, pages),
                    true,
                    76,
                );
                self.btn(
                    [345, 505, 117, 34],
                    "Suivant ›",
                    Page((self.page + 1) % pages),
                    false,
                );
            }
        }
        self.rect(21, 551, 441, 1, 0, RAIL);
        self.btn([21, 561, 160, 29], "Rappeler au sol", Recall, false);
        self.btn([368, 561, 93, 29], "Quitter", Quit, false);
        &self.img
    }
}
pub fn action(c: &str) -> &str {
    match c {
        "walk" | "stalk" => "En balade",
        "jump" | "launch" | "land" | "bound" => "En exploration",
        "sleep" | "loaf" | "curl" | "settle" => "Au repos",
        "groom" => "Toilette",
        "look" | "focus" | "sniff" => "Aux aguets",
        "swat" | "catch" | "reach" => "En chasse",
        "eat" => "À table",
        "drink" => "Se désaltère",
        "arch" | "nuzzle" | "rub" => "Câlin",
        "held" | "lift" => "Dans les bras",
        "recoil" | "flick" => "Agacé",
        "run" | "sprint" => "En course",
        "eager" => "Impatient",
        "wriggle" => "En plein jeu",
        _ => "Éveillé",
    }
}
