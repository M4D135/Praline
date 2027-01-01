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
const BLUE: u32 = 0x1558d3;
const LINE: u32 = 0xc6d4ed;
const INK: u32 = 0x182943;
const SUB: u32 = 0x506581;
const MINT: u32 = 0x007862;
const GOLD: u32 = 0xac560e;
const BG: u32 = 0xeff3fc;
const CARD: u32 = 0xffffff;
const RAIL: u32 = 0xd6e1f4;
const COLORS: [u32; 8] = [
    0xffde55, 0xb7e64e, 0x45d98c, 0x72deff, 0x7094ff, 0xd18aec, 0xff6d65, 0xffab47,
];
const SKY: u32 = 0x115bcf;
#[derive(Clone, Copy)]
pub enum Cmd {
    Tab(usize),
    History(usize),
    Preference(usize),
    Emotion(usize),
    Pause,
    Close,
    Quit,
    Recall,
    Call,
    Feed(&'static str),
    Select(usize, bool),
    Page(usize),
    Size(f32),
    Toggle(usize),
    Toy(usize),
    #[cfg(target_os = "macos")]
    Grant,
    #[cfg(target_os = "macos")]
    Update,
}
pub struct Ui {
    fonts: [FontArc; 2],
    img: RgbaImage,
    buttons: Vec<(Rect, Cmd)>,
    pub tab: usize,
    #[cfg(target_os = "macos")]
    pub updates: crate::update::Updates,
    page: usize,
    older: usize,
    pub preference: Option<usize>,
    pub emotion: Option<usize>,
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
pub fn panel(area: Rect, [x, y]: [f32; 2]) -> Rect {
    let ratio = (area.w / W).min(area.h / H).min(1.);
    let (w, h) = (W * ratio, H * ratio);
    Rect::new(
        x.clamp(area.x, (area.right() - w).max(area.x)),
        y.clamp(area.y, (area.bottom() - h).max(area.y)),
        w,
        h,
    )
}
impl Ui {
    pub fn portrait(
        &mut self,
        i: usize,
        actor: &mut crate::art::Actor,
        female: bool,
        condition: f32,
    ) {
        actor.character(female, 0.6, condition);
        let frame = actor.frame("idle", 0.46, 0, 1., [36., 57.]);
        let mut portrait = small(
            &imageops::crop_imm(&frame, 66, 79, 444, 332).to_image(),
            238,
            178,
        );
        // FERRO returns premultiplied RGBA. imageops::overlay expects straight alpha.
        for pixel in portrait.pixels_mut() {
            let a = pixel[3] as u16;
            if a > 0 && a < 255 {
                for c in 0..3 {
                    pixel[c] = (pixel[c] as u16 * 255 / a).min(255) as u8;
                }
            }
        }
        self.portraits[i] = portrait;
    }
    pub fn image(&self) -> &RgbaImage {
        &self.img
    }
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
            #[cfg(target_os = "macos")]
            updates: Default::default(),
            page: 0,
            older: 0,
            preference: None,
            emotion: None,
            portraits,
            bowls: vec![],
        }
    }
    pub fn hit(&self, x: f32, y: f32) -> Option<Cmd> {
        if self.tab == 9 {
            let (dx, dy) = (x - 137., 275. - y);
            if (13.0..=104.).contains(&dx.hypot(dy)) {
                return Some(Cmd::Emotion(
                    ((dx.atan2(dy) / std::f32::consts::FRAC_PI_4).round() as i32).rem_euclid(8)
                        as usize,
                ));
            }
        }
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
        let r = 2 * r.min(w / 2).min(h / 2);
        let c = rgb(col);
        #[cfg(target_os = "macos")]
        let mut c = c;
        #[cfg(target_os = "macos")]
        if col == BG {
            c[3] = 221;
            for k in 0..3 {
                c[k] = (c[k] as u16 * 221 / 255) as u8;
            }
        }
        for j in 0..h * 2 {
            let d = (r - j).max(j + 1 - 2 * h + r).max(0);
            let inset = r - ((r * r - d * d) as f32).sqrt().round() as i32;
            for i in inset..(w * 2 - inset) {
                if let Some(p) = self
                    .img
                    .get_pixel_mut_checked((2 * x + i) as u32, (2 * y + j) as u32)
                {
                    *p = if col == BLUE && h > 18 {
                        rgb(tint(
                            0x075eda,
                            0x5148c7,
                            (i + j) as f32 / (2 * (w + h)) as f32,
                        ))
                    } else if col == CARD
                        && h > 18
                        && (i <= inset + 1 || i >= w * 2 - inset - 2 || j < 2 || j >= 2 * h - 2)
                    {
                        rgb(LINE)
                    } else {
                        c
                    };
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
        let tab = matches!(cmd, Cmd::Tab(_)) && y == 58;
        let toggle = matches!(cmd, Cmd::Toggle(_));
        if tab {
            self.rect(x, y, w, h, 4, if selected { CARD } else { 0xe7edfa });
            if selected {
                self.rect(x + 1, y, w - 2, 2, 1, BLUE);
            }
        } else {
            self.rect(
                x,
                y,
                w,
                h,
                if toggle { 13 } else { 7 },
                match (selected, toggle) {
                    (true, true) => 0xd2f6ec,
                    (true, false) => BLUE,
                    _ => CARD,
                },
            );
        }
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
            if selected {
                if tab {
                    BLUE
                } else if toggle {
                    MINT
                } else {
                    CARD
                }
            } else {
                INK
            },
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
    fn flower(&mut self, x: i32, y: i32, r: i32, levels: &[f32; 8], selected: Option<usize>) {
        for (i, &color) in COLORS.iter().enumerate() {
            let (s, c) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
            let shade = tint(
                0x16202c,
                color,
                if selected == Some(i) { 0.42 } else { 0.20 },
            );
            let light = tint(color, 0xffffff, 0.27);
            let scale = 2. * r as f32;
            for dy in -2 * r..=2 * r {
                for dx in -2 * r..=2 * r {
                    let a = (dx as f32 * s - dy as f32 * c) / scale;
                    if !(0.12..1.).contains(&a) {
                        continue;
                    }
                    let b = (dx as f32 * c + dy as f32 * s).abs() / scale;
                    let width =
                        (a * 0.39).min(0.246 * (1. - ((a - 0.58) / 0.42).powi(2)).max(0.).sqrt());
                    if b >= width {
                        continue;
                    }
                    let v = (a - 0.16) / 0.84;
                    let fill = if v < levels[i] {
                        tint(color, light, 1. - a)
                    } else {
                        shade
                    };
                    let stroke = if selected == Some(i) {
                        light
                    } else {
                        tint(shade, color, 0.64)
                    };
                    let gap = (width - b) * scale;
                    let band = r > 50 && ((v * 3.).fract() < 0.021);
                    let col = if gap < 1.6 || (selected == Some(i) && gap < 3.) {
                        stroke
                    } else if band {
                        tint(fill, BG, 0.45)
                    } else {
                        fill
                    };
                    self.img
                        .put_pixel((2 * x + dx) as u32, (2 * y + dy) as u32, rgb(col));
                }
            }
        }
        let d = (r / 8).max(3);
        self.rect(
            x - d,
            y - d,
            2 * d,
            2 * d,
            d,
            selected.map_or(INK, |i| COLORS[i]),
        );
    }
    fn emotions(&mut self, life: &Life) {
        let a = &life.cat.affect;
        let i = self.emotion.unwrap_or_else(|| a.strongest());
        let color = COLORS[i];
        self.text(22, 109, 20, INK, "Roue de Plutchik", true, 260);
        self.btn([327, 107, 135, 31], "‹ Mon chat", Cmd::Tab(0), false);
        self.rect(20, 151, 443, 252, 16, CARD);
        self.flower(137, 275, 104, &a.levels, Some(i));
        for (j, &name) in crate::affect::NAMES.iter().enumerate() {
            let y = 163 + j as i32 * 29;
            if j == i {
                self.rect(254, y - 1, 198, 27, 9, RAIL);
            }
            self.rect(264, y + 8, 10, 10, 5, COLORS[j]);
            self.text(
                282,
                y + 4,
                15,
                if j == i { INK } else { SUB },
                name,
                j == i,
                111,
            );
            self.text(
                398,
                y + 4,
                14,
                COLORS[j],
                &format!("{:.0} %", 100. * a.levels[j]),
                true,
                50,
            );
            self.buttons
                .push((Rect::new(254., (y - 1) as f32, 198., 27.), Cmd::Emotion(j)));
        }
        self.text(22, 419, 18, color, crate::affect::NAMES[i], true, 139);
        let source = match a.causes[i].as_str() {
            "" if i == 1 => "Lien avec toi",
            "" => "Au repos",
            "fall" => "Lâcher de haut",
            "lost" => "Appui disparu",
            cue => brain::cue_name(cue),
        };
        self.text(
            163,
            422,
            14,
            SUB,
            &format!("Origine  ·  {source}"),
            false,
            296,
        );
        self.text(22, 451, 15, INK, crate::affect::EFFECTS[i], false, 439);
        let b = &life.cat.needs.memory;
        let activity = b
            .context
            .iter()
            .skip(i)
            .step_by(8)
            .map(|v| v.abs())
            .sum::<f32>()
            / 128.;
        self.text(
            22,
            487,
            13,
            SUB,
            "128 neurones associés  ·  dernière décision",
            false,
            311,
        );
        self.text(
            22,
            511,
            14,
            INK,
            &format!("Activation moyenne en valeur absolue   {:.2}", activity),
            true,
            308,
        );
        self.btn([340, 490, 122, 35], "Cerveau ›", Cmd::Tab(1), false);
    }
    pub fn draw(&mut self, life: &Life, cats: &[Profile], ax: i32) -> &RgbaImage {
        use Cmd::*;
        #[cfg(windows)]
        let _ = ax;
        self.buttons.clear();
        self.img.fill(0);
        self.rect(0, 0, 484, 602, 17, BG);
        let cat = &life.cat;
        let n = &cat.needs;
        let b = &n.memory;
        let cfg = &life.cfg;
        let id = cats.iter().position(|p| p.id == cfg.id).unwrap_or(0);
        self.rect(214, 4, 56, 3, 2, LINE);
        self.rect(20, 12, 35, 35, 10, BLUE);
        for (x, y) in [(25, 25), (31, 20), (39, 20), (45, 25)] {
            self.rect(x, y, 5, 7, 2, 0xfefeff);
        }
        self.rect(30, 30, 15, 10, 5, 0xfefeff);
        self.text(64, 17, 21, INK, "Praline", true, 80);
        self.rect(
            144,
            15,
            171,
            28,
            14,
            if life.pause { 0xffecd4 } else { 0xdaf6ef },
        );
        self.rect(154, 26, 6, 6, 3, if life.pause { GOLD } else { MINT });
        self.text(
            166,
            21,
            14,
            if life.pause { GOLD } else { MINT },
            if life.save_error {
                "Échec de sauvegarde"
            } else if life.pause {
                "En pause"
            } else if life.has_mint() {
                match life.active.clip {
                    "wriggle" | "curl" | "uncurl" => "Roulade dans l’herbe",
                    "nose" | "rub" | "walk" | "catch" => "Découvre la cataire",
                    "alert" => "Aux aguets",
                    _ => "Quart d’heure de folie",
                }
            } else if n.cooldown > 64. && matches!(life.active.clip, "loaf" | "settle" | "rise") {
                "Retour au calme"
            } else if life.active.clip == "groom" {
                [
                    "Lave son museau",
                    "Nettoie ses oreilles",
                    "Lèche son poitrail",
                    "Lèche son flanc",
                    "Grande toilette",
                ][life.variant % 5]
            } else if cat.affect.wary() > 0.33 {
                "Méfiant"
            } else {
                action(life.active.clip)
            },
            true,
            141,
        );
        self.btn(
            [325, 13, 91, 32],
            if life.pause { "Reprendre" } else { "Pause" },
            Pause,
            false,
        );
        self.btn([425, 13, 38, 32], "×", Close, false);
        for (i, (tab, t)) in [
            (0, "Mon chat"),
            (7, "Envies"),
            (1, "Cerveau"),
            (2, "Caractère"),
            (3, "Réglages"),
        ]
        .iter()
        .enumerate()
        {
            self.btn(
                [20 + i as i32 * 89, 58, 87, 34],
                t,
                Tab(*tab),
                self.tab == *tab
                    || matches!(self.tab, 5 | 8) && *tab == 1
                    || matches!(self.tab, 6 | 10) && *tab == 2
                    || matches!(self.tab, 4 | 9) && *tab == 0,
            )
        }
        #[cfg(target_os = "macos")]
        if self.updates.available() {
            self.rect(452, 61, 8, 8, 4, 0xe86920);
        }
        match self.tab {
            0 => {
                self.rect(20, 107, 443, 118, 16, CARD);
                imageops::overlay(&mut self.img, &self.portraits[id], 54, 239);
                self.buttons
                    .push((Rect::new(21., 108., 440., 116.), Tab(4)));
                self.text(
                    153,
                    123,
                    20,
                    INK,
                    &format!("{}  ›", cats[id].title),
                    true,
                    195,
                );
                self.text(153, 149, 13, SUB, &cats[id].description, false, 189);
                self.text(
                    153,
                    164,
                    12,
                    BLUE,
                    &format!("{} · {}", cat.bond.shape(), cat.bond.temperament()),
                    true,
                    195,
                );
                self.buttons
                    .push((Rect::new(149., 161., 199., 18.), Tab(10)));
                self.btn([153, 179, 84, 31], "Mâle", Select(id, false), !cfg.female);
                self.btn([242, 179, 97, 31], "Femelle", Select(id, true), cfg.female);
                self.flower(405, 154, 38, &cat.affect.levels, None);
                self.text(369, 197, 14, INK, "Émotions ›", true, 82);
                self.buttons
                    .push((Rect::new(352., 110., 109., 113.), Tab(9)));
                self.bar(24, 245, 199, "Satiété", n.food, GOLD);
                self.bar(257, 245, 199, "Hydratation", n.water, SKY);
                self.bar(24, 292, 199, "Énergie", cat.energy, MINT);
                self.bar(257, 292, 199, "Lien avec toi", cat.trust, 0xa63283);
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
                        imageops::overlay(
                            &mut self.img,
                            icon,
                            x as i64 * 2 + (286 - icon.width() as i64) / 2,
                            703 + (128 - icon.height() as i64) / 2,
                        );
                    }
                    let label = if i == 2 && life.has_mint() {
                        "En cours".to_string()
                    } else if i == 2 && n.cooldown > 0. {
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
            9 => self.emotions(life),
            7 => {
                let d = n.drives;
                self.text(22, 111, 20, INK, "Envies du moment", true, 285);
                self.text(
                    22,
                    145,
                    14,
                    SUB,
                    "Plus la jauge monte, plus ce comportement devient probable.",
                    false,
                    440,
                );
                let items = [
                    ("Manger", 1. - n.food, GOLD, "Il réclame un repas."),
                    ("Boire", 1. - n.water, SKY, "Il cherche sa gamelle d’eau."),
                    (
                        "Dormir",
                        1. - cat.energy,
                        0x6844ca,
                        "Il cherche un endroit calme.",
                    ),
                    (
                        "Être caressé",
                        d.company,
                        0xa63283,
                        "Il vient présenter sa joue.",
                    ),
                    ("Jouer", d.play, GOLD, "Il guette un mouvement."),
                    ("Se balader", d.wander, MINT, "Il se dégourdit les pattes."),
                    (
                        "Explorer",
                        d.explore,
                        SKY,
                        if life.reachable == 0 {
                            "Il attend un appui à portée."
                        } else {
                            "Il cherche un nouveau rebord."
                        },
                    ),
                    (
                        "Marquer",
                        d.mark,
                        0xa63283,
                        "Il frotte sa joue sur un appui.",
                    ),
                ];
                for (i, (label, value, color, desc)) in items.into_iter().enumerate() {
                    let y = 182 + i as i32 * 46;
                    self.bar(22, y, 183, label, value, color);
                    self.text(226, y + 3, 14, SUB, desc, false, 237);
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
                self.text(187, 156, 12, SUB, "1 280 NEURONES", true, 130);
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
                    let c = if Some(*act) == b.decision { MINT } else { SUB };
                    self.rect(324, y + 9, 8, 8, 4, c);
                    self.text(341, y, 14, c, act.label(), true, 112);
                    self.text(341, y + 19, 13, SUB, &format!("{score:+.2}"), false, 110);
                }
                for (j, &v) in b.context.iter().chain(&cat.bond.state).enumerate() {
                    let x = 161 + (j % 32) as i32 * 5;
                    let y = 181 + (j / 32) as i32 * 4 + if j >= 1024 { 6 } else { 0 };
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
                    "1 024 rapides et 256 lents. Vert positif, ambre négatif.",
                    false,
                    435,
                );
                self.btn([22, 508, 215, 32], "Courbe d’apprentissage ›", Tab(5), true);
                self.btn([247, 508, 215, 32], "Gestes de chasse ›", Tab(8), false);
            }
            8 => {
                self.text(22, 111, 20, INK, "Gestes de chasse", true, 280);
                self.btn([346, 108, 116, 30], "‹ Activité", Tab(1), false);
                self.text(
                    22,
                    147,
                    14,
                    SUB,
                    &format!("{} contacts en {} séquences de jeu", b.contacts, b.attempts),
                    false,
                    440,
                );
                self.rect(20, 180, 443, 273, 15, CARD);
                self.text(34, 196, 13, SUB, "Mouvement", true, 109);
                for (col, title) in ["Au sol", "À mi-hauteur", "En hauteur"].iter().enumerate() {
                    let x = 151 + 103 * col as i32;
                    self.text(x, 196, 13, SUB, title, true, 101);
                    for (i, t) in b.techniques[col].iter().enumerate() {
                        let y = 229 + i as i32 * 45;
                        if col == 0 {
                            let name = ["Direct", "Retardé", "Double", "Balayé", "Rapide"][i];
                            self.text(34, y + 3, 15, INK, name, true, 110);
                        }
                        let color = [SKY, MINT, GOLD][col];
                        let value = if t.attempts > 0 {
                            format!("{} / {}", t.contacts, t.attempts)
                        } else {
                            "—".into()
                        };
                        self.text(
                            x,
                            y,
                            14,
                            if t.attempts > 0 { INK } else { SUB },
                            &value,
                            true,
                            92,
                        );
                        self.rect(x, y + 21, 84, 5, 2, RAIL);
                        if t.contacts > 0 {
                            let ratio = t.contacts as f32 / t.attempts as f32;
                            self.rect(x, y + 21, (84. * ratio).round().max(2.) as i32, 5, 2, color);
                        }
                    }
                }
                self.text(
                    23,
                    469,
                    14,
                    INK,
                    "Contacts / essais depuis le début du suivi des gestes",
                    true,
                    437,
                );
                self.text(
                    23,
                    496,
                    14,
                    SUB,
                    "Le chat privilégie les gestes qui ont réussi dans une",
                    false,
                    437,
                );
                self.text(
                    23,
                    517,
                    14,
                    SUB,
                    "situation similaire et continue à en essayer d’autres.",
                    false,
                    437,
                );
            }
            2 => {
                self.text(22, 110, 20, INK, "Tempérament individuel", true, 256);
                self.btn([293, 106, 169, 32], "Vécu et silhouette ›", Tab(10), true);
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
            10 => {
                let bond = &cat.bond;
                let [safe, contact] = bond.axes();
                self.text(22, 109, 20, INK, "Vécu et silhouette", true, 286);
                self.btn([319, 106, 143, 31], "‹ Caractère", Tab(2), false);
                self.rect(20, 148, 443, 120, 12, CARD);
                self.text(35, 161, 19, INK, bond.temperament(), true, 233);
                self.text(
                    293,
                    164,
                    14,
                    SUB,
                    &format!("{} interactions", bond.encounters),
                    true,
                    145,
                );
                self.bar(35, 196, 186, "Sécurité", (safe + 1.) * 0.5, MINT);
                self.bar(249, 196, 196, "Besoin de lien", (contact + 1.) * 0.5, BLUE);
                self.text(
                    35,
                    238,
                    13,
                    SUB,
                    "Le lien va de solitaire à très dépendant.",
                    false,
                    406,
                );
                self.text(
                    22,
                    285,
                    16,
                    INK,
                    &format!("Corpulence  ·  {}", bond.shape()),
                    true,
                    410,
                );
                for i in 0..9 {
                    self.rect(
                        22 + i * 49,
                        316,
                        44,
                        7,
                        3,
                        if i == ((bond.condition + 1.) * 4.).round() as i32 {
                            GOLD
                        } else {
                            LINE
                        },
                    );
                }
                self.text(22, 329, 12, SUB, "Très maigre", false, 100);
                self.text(202, 329, 12, SUB, "Équilibré", false, 78);
                self.text(425, 329, 12, SUB, "Obèse", false, 44);
                self.rect(20, 359, 443, 178, 10, CARD);
                self.text(33, 371, 15, INK, "Mémoire à long terme", true, 260);
                self.text(
                    289,
                    373,
                    12,
                    SUB,
                    &format!(
                        "{} changement{}",
                        bond.history.len(),
                        if bond.history.len() > 1 { "s" } else { "" }
                    ),
                    false,
                    151,
                );
                for j in 0..3 {
                    self.rect(35, 403 + 42 * j, 410, 1, 0, RAIL);
                }
                for (i, color) in [MINT, BLUE, GOLD].into_iter().enumerate() {
                    let dx = 407. / (bond.history.len().saturating_sub(1).max(1) as f32);
                    for (j, pair) in bond.history.windows(2).enumerate() {
                        self.wire(
                            36 + (j as f32 * dx) as i32,
                            445 - (pair[0][i] * 40.) as i32,
                            36 + ((j + 1) as f32 * dx) as i32,
                            445 - (pair[1][i] * 40.) as i32,
                            color,
                        );
                    }
                    self.text(
                        38 + 137 * i as i32,
                        505,
                        13,
                        color,
                        ["Sécurité", "Lien", "Corpulence"][i],
                        true,
                        123,
                    );
                }
                if bond.history.len() < 2 {
                    self.text(
                        46,
                        419,
                        14,
                        SUB,
                        "La courbe se dessinera au fil des expériences.",
                        false,
                        380,
                    );
                }
            }
            3 => {
                self.text(21, 104, 14, SUB, "TAILLE DU CHAT", true, 218);
                for (i, (name, s)) in [("Petit", 1.), ("Moyen", 1.6), ("Grand", 2.25)]
                    .iter()
                    .enumerate()
                {
                    self.btn(
                        [20 + 150 * i as i32, 126, 143, 31],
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
                    #[cfg(target_os = "macos")]
                    ("Mouvements à proximité", cfg.motion),
                ];
                for (i, (label, on)) in rows.iter().enumerate() {
                    let y = 169 + i as i32 * 34;
                    #[cfg(windows)]
                    if i == 0 || i == 2 {
                        continue;
                    }
                    self.text(22, y + 6, 16, INK, label, true, 295);
                    self.btn(
                        [361, y, 100, 28],
                        if *on { "Activé" } else { "Désactivé" },
                        Toggle(i),
                        *on,
                    )
                }
                self.rect(20, 344, 443, 86, 10, CARD);
                #[cfg(target_os = "macos")]
                if ax == -1 && cfg.inside {
                    self.btn([30, 349, 204, 26], "Ouvrir Accessibilité", Grant, false)
                } else {
                    self.text(
                        35,
                        356,
                        14,
                        MINT,
                        &if ax == -2 || !cfg.inside {
                            "Exploration interne désactivée".into()
                        } else {
                            format!("Accès autorisé   ·   {ax} appuis internes")
                        },
                        true,
                        403,
                    )
                }
                #[cfg(windows)]
                self.text(35, 356, 14, MINT, "Rebords des fenêtres", true, 403);
                self.text(
                    35,
                    378,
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
                #[cfg(target_os = "macos")]
                {
                    let info = if !cfg.motion {
                        "Analyse locale de l’écran, sans lecture du texte.".into()
                    } else if !life.motion_ready {
                        "Accès à l’écran requis dans Réglages Système.".into()
                    } else {
                        format!("Écran · {} mouvements remarqués", life.motion_count)
                    };
                    self.text(35, 401, 13, SUB, &info, false, 410);
                    self.rect(20, 439, 443, 104, 10, CARD);
                    self.text(
                        34,
                        448,
                        15,
                        INK,
                        &format!("Mises à jour  ·  Praline {}", crate::update::VERSION),
                        true,
                        255,
                    );
                    self.text(34, 473, 13, SUB, "Vérifier au démarrage", false, 226);
                    self.btn(
                        [318, 462, 130, 27],
                        if cfg.auto_check {
                            "Activé"
                        } else {
                            "Désactivé"
                        },
                        Toggle(5),
                        cfg.auto_check,
                    );
                    let status = if self.updates.message.is_empty() {
                        "Vérification manuelle"
                    } else {
                        &self.updates.message
                    }
                    .to_string();
                    self.text(34, 507, 13, BLUE, &status, true, 236);
                    if let Some(action) = self.updates.button() {
                        self.btn([277, 499, 171, 33], action, Update, true);
                    }
                }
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
                    let x = 20 + (i % 4) as i32 * 112;
                    let y = 344 + (i / 4) as i32 * 40;
                    self.btn([x, y, 106, 34], brain::cue_name(c), Preference(i), idx == i);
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
                    self.rect(x, y, 143, 122, 12, if pos == id { 0xdbf6ed } else { CARD });
                    imageops::overlay(
                        &mut self.img,
                        &self.portraits[pos],
                        (x * 2 + 24) as i64,
                        (y * 2 + 4) as i64,
                    );
                    self.text(x + 9, y + 96, 13, INK, &c.title, true, 126);
                    self.buttons.push((
                        Rect::new(x as f32, y as f32, 143., 122.),
                        Select(pos, cfg.female),
                    ));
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
        self.btn([21, 560, 141, 31], "Rappeler au sol", Recall, false);
        self.btn([170, 560, 87, 31], "Appeler", Call, false);
        self.btn(
            [265, 560, 107, 31],
            if cfg.sound { "Son actif" } else { "Son coupé" },
            Toggle(3),
            cfg.sound,
        );
        self.btn([380, 560, 81, 31], "Quitter", Quit, false);
        &self.img
    }
}
pub fn action(c: &str) -> &str {
    match c {
        "walk" | "stalk" => "En balade",
        "jump" | "launch" | "land" | "bound" => "En exploration",
        "sleep" | "loaf" | "curl" | "settle" => "Au repos",
        "groom" => "Toilette",
        "invite" => "Demande un câlin",
        "embrace" => "Se blottit",
        "mark" => "Marque son territoire",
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
