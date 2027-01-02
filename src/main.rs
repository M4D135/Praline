#![allow(unexpected_cfgs)]
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod affect;
mod art;
mod awake;
#[cfg(target_os = "macos")]
mod ax;
mod bench;
mod bond;
mod brain;
mod depth;
mod desk;
mod gesture;
mod lang;
mod life;
mod limbs;
#[cfg(target_os = "macos")]
mod motion;
#[cfg(target_os = "macos")]
#[path = "mac.rs"]
mod platform;
#[cfg(windows)]
#[path = "windows.rs"]
mod platform;
mod surface;
mod tail;
mod ui;
#[cfg(target_os = "macos")]
mod update;
mod voice;
use art::{Actor, Profile};
use brain::{now, Cat};
use image::{
    imageops::{self, FilterType},
    RgbaImage,
};
use life::{Life, Settings};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use surface::Rect;
use ui::Cmd;
fn home() -> PathBuf {
    #[cfg(target_os = "macos")]
    return PathBuf::from(std::env::var_os("HOME").unwrap())
        .join("Library/Application Support/Praline");
    #[cfg(windows)]
    return PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap()).join("Praline");
}
fn paths() -> (PathBuf, PathBuf) {
    let exe = std::env::current_exe().unwrap();
    #[cfg(target_os = "macos")]
    let (dir, file) = (home().join("Ferro"), "libpraline_ferro.dylib");
    #[cfg(windows)]
    let (dir, file) = (exe.parent().unwrap().join("Ferro"), "praline_ferro.dll");
    if std::env::args().any(|a| a == "--studio") {
        return (PathBuf::from(".build/data"), exe.with_file_name(file));
    }
    (dir.join("data"), dir.join(file))
}
fn save<T: serde::Serialize>(path: &Path, value: &T) -> std::io::Result<()> {
    // Replace complete files only. Keep the last known good generation.
    let temp = path.with_extension("tmp");
    fs::write(&temp, serde_json::to_vec(value)?)?;
    if path.try_exists()? {
        let staged = path.with_extension("previous.tmp");
        if staged.try_exists()? {
            fs::remove_file(&staged)?;
        }
        if fs::hard_link(path, &staged).is_err() {
            fs::copy(path, &staged)?;
        }
        fs::rename(staged, path.with_extension("previous.json"))?;
    }
    fs::rename(temp, path)
}
fn read_cat(path: &Path) -> Result<Option<Cat>, String> {
    let previous = path.with_extension("previous.json");
    match fs::read(path) {
        Ok(v) => match serde_json::from_slice(&v) {
            Ok(c) => Ok(Some(c)),
            Err(e) => {
                let prior = fs::read(previous)
                    .ok()
                    .and_then(|v| serde_json::from_slice(&v).ok())
                    .ok_or_else(|| {
                        format!(
                            "{} {e}",
                            lang::tr("Sauvegarde illisible, conservée intacte.")
                        )
                    })?;
                let damaged = path.with_extension(format!("illisible-{}.json", now().to_bits()));
                fs::rename(path, damaged).map_err(|e| e.to_string())?;
                Ok(Some(prior))
            }
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            if !previous.try_exists().map_err(|e| e.to_string())? {
                return Ok(None);
            }
            let bytes = fs::read(previous).map_err(|e| e.to_string())?;
            serde_json::from_slice(&bytes)
                .map(Some)
                .map_err(|e| e.to_string())
        }
        Err(e) => Err(format!("{} {e}", lang::tr("Sauvegarde inaccessible."))),
    }
}
fn cat_file(id: &str, female: bool) -> PathBuf {
    // Keep every existing profile at the original path, including its backup.
    home().join(format!("{id}{}.json", if female { ".f" } else { "" }))
}
fn persist(l: &mut Life) {
    l.cat.date = now();
    l.cat.paused = l.pause;
    let cat = save(&cat_file(&l.cfg.id, l.cfg.female), &l.cat);
    let prefs = save(&home().join("preferences.json"), &l.cfg);
    l.save_error = match cat.and(prefs) {
        Ok(()) => false,
        Err(e) => {
            eprintln!("Sauvegarde de Praline en attente. {e}");
            true
        }
    };
}
fn load(p: &Profile, female: bool) -> Result<Cat, String> {
    let file = cat_file(&p.id, female);
    let mut c = match read_cat(&file)? {
        Some(c) => c,
        None => {
            #[cfg(target_os = "macos")]
            let initial = (!female)
                .then(|| platform::legacy(&p.id))
                .flatten()
                .and_then(|mut old| {
                    if let Some(obj) = old["needs"]["memory"].as_object_mut() {
                        obj.remove("context");
                        obj.remove("readout");
                    }
                    serde_json::from_value(old).ok()
                });
            #[cfg(target_os = "macos")]
            {
                initial.unwrap_or_default()
            }
            #[cfg(windows)]
            {
                Cat::default()
            }
        }
    };
    c.restore_profile(fastrand::u64(..), [p.activity, p.affection, p.play], female);
    Ok(c)
}
fn settings() -> Settings {
    let mut s: Settings = fs::read(home().join("preferences.json"))
        .ok()
        .and_then(|v| serde_json::from_slice(&v).ok())
        .unwrap_or_default();
    #[cfg(target_os = "macos")]
    {
        if !home().join("preferences.json").exists() {
            s.id = platform::coat().unwrap_or(s.id);
            s.windows = platform::pref("SansFenêtres") == 0;
            s.desktop = platform::desktop_enabled();
            s.inside = false;
            s.size = platform::size();
            s.sound = platform::pref("Silence") == 0;
        }
    }
    if ![1., 1.6, 2.25].contains(&s.size) {
        s.size = 1.6
    }
    s.toy = s.toy.min(3);
    s
}
fn premultiply(img: &mut RgbaImage) {
    for p in img.pixels_mut() {
        let a = p[3] as u16;
        if a < 255 {
            for c in 0..3 {
                p[c] = ((p[c] as u16 * a + 127) / 255) as u8;
            }
        }
    }
}
fn bowls(root: &Path, a: &Actor) -> Vec<RgbaImage> {
    let mut v = vec![];
    for wet in [false, true] {
        let mut b = a.bowl(wet, 1., 0., false);
        imageops::overlay(&mut b, &a.bowl(wet, 1., 0., true), 0, 0);
        v.push(imageops::resize(&b, 188, 126, FilterType::Lanczos3))
    }
    v.push(catnip(
        &image::open(root.join("Jouets/cataire-0.png"))
            .unwrap()
            .into_rgba8(),
    ));
    v
}
// The accessory was exported on a square transparent canvas, with almost
// half the image below its roots. Align the actual leaves to the pad plane.
fn catnip(source: &RgbaImage) -> RgbaImage {
    let (mut x0, mut y0, mut x1, mut y1) = (source.width(), source.height(), 0, 0);
    for (x, y, _) in source.enumerate_pixels().filter(|(_, _, p)| p[3] > 45) {
        x0 = x0.min(x);
        y0 = y0.min(y);
        x1 = x1.max(x);
        y1 = y1.max(y);
    }
    let mut out = RgbaImage::new(144, 72);
    if x0 > x1 || y0 > y1 {
        return out;
    }
    for (x, y, p) in out.enumerate_pixels_mut() {
        let d = ((x as f32 - 72.) / 67.).powi(2) + ((y as f32 - 64.) / 8.).powi(2);
        *p = image::Rgba([26, 38, 19, (111. * (1. - d).max(0.).powi(2)) as u8]);
    }
    let crop = imageops::crop_imm(source, x0, y0, x1 - x0 + 1, y1 - y0 + 1).to_image();
    let leaf = imageops::resize(&crop, 134, 64, FilterType::Lanczos3);
    imageops::overlay(&mut out, &leaf, 5, 2);
    out
}
fn mint_rect(l: &Life, bx: f32, by: f32) -> Rect {
    let press = if matches!(l.active.clip, "nose" | "catch" | "rub") {
        (l.phase * std::f32::consts::PI).sin().powi(2)
    } else {
        0.
    };
    let w = (42. + 3. * press) * l.cfg.size;
    let h = (21. - 5. * press) * l.cfg.size;
    Rect::new(bx - w * 0.5, by - h * 65. / 72., w, h)
}
fn fur(img: &RgbaImage, r: Rect, x: f32, y: f32) -> bool {
    let px = (x - r.x) * 576. / r.w;
    let py = (y - r.y) * 432. / r.h;
    r.contains(x, y)
        && img
            .get_pixel_checked(px as u32, py as u32)
            .is_some_and(|p| p[3] > 72)
}
fn pose(l: &mut Life, a: &mut Actor, dt: f32, pointer: [f32; 2]) -> (RgbaImage, Rect) {
    let s = l.cfg.size;
    let (clip, t) = l.pose();
    l.aim = l.aim_now();
    let warmth =
        0.36 + l.cat.trust * 0.47 + 0.38 * l.cat.needs.memory.traits[1] - 0.45 * l.cat.stimulation;
    a.character(l.cfg.female, warmth, l.cat.bond.condition as f32);
    a.scale = s;
    a.carry.follow(l.held.then_some(pointer[0]), l.dir / s, dt);
    a.stride = l.stride().1;
    a.intent = l.intent;
    a.signals = tail::Signals::live(l);
    a.angle = l.depth.angle(clip, t);
    let mut cat = a.frame(clip, t, l.variant, dt, l.aim);
    l.contact(a.paw, a.sweep);
    if l.held {
        l.x = pointer[0] - a.grip[0] * s * l.dir;
        l.y = pointer[1] + a.grip[1] * s;
    }
    if l.dir < 0. {
        imageops::flip_horizontal_in_place(&mut cat)
    }
    let mut out = cat;
    if !l.held && !matches!(l.active.clip, "jump" | "fall" | "bound") {
        // A soft body shadow plus short contact shadows at the projected pads.
        let resting = matches!(
            clip,
            "loaf" | "sleep" | "curl" | "nest" | "settle" | "wriggle"
        );
        for y in 381..405 {
            for x in 48..528 {
                let u = (x as f32 - 288.) * l.dir / 3.;
                let v = y as f32 - 395.;
                let core = (1. - (u / 49.).powi(2) - (v / 9.).powi(2)).max(0.);
                let mut density = core * core * if resting { 66. } else { 27. };
                for [pad, h] in a.pads {
                    let contact = (1. - ((u - pad + 1.) / 11.).powi(2) - (v / 4.5).powi(2)).max(0.);
                    density += contact * contact * 69. * (1. - h.max(0.) / 6.).max(0.);
                }
                let alpha = density.min(116.) as u8;
                if alpha > 0 {
                    let px = out.get_pixel_mut(x, y);
                    let keep = 255u16 - px[3] as u16;
                    for (dst, src) in
                        px.0.iter_mut()
                            .zip([alpha / 11, alpha / 12, alpha / 12, alpha])
                    {
                        *dst = dst.saturating_add((keep * src as u16 / 255) as u8);
                    }
                }
            }
        }
    }
    if let Some((kind, x, y)) = l.food {
        if kind != "mint" && (l.x - x).abs() < 69. * s {
            let fill = if matches!(clip, "eat" | "drink") {
                1. - t
            } else {
                1.
            };
            let left = (288. + 3. * (x - l.x) / s - 54.).round() as i64;
            let top = (395. + 3. * (y - l.y) / s - 65.).round() as i64;
            let dish = |face| {
                imageops::resize(
                    &a.bowl(kind == "water", fill, l.tick, face),
                    108,
                    72,
                    FilterType::Triangle,
                )
            };
            // Only the dish rectangle intersects the cat. The resolved
            // coat and the contact shadow are already premultiplied.
            let rear = dish(false);
            for (dx, dy, pixel) in rear.enumerate_pixels() {
                let Some(dst) =
                    out.get_pixel_mut_checked((left + dx as i64) as u32, (top + dy as i64) as u32)
                else {
                    continue;
                };
                let keep = 255u16 - dst[3] as u16;
                for (v, b) in dst.0.iter_mut().zip(pixel.0) {
                    *v = v.saturating_add((keep * b as u16 / 255) as u8);
                }
            }
            imageops::overlay(&mut out, &dish(true), left, top);
        }
    }
    let mut y = l.y;
    if clip == "jump" && l.depth.climb.is_some() {
        // Hold the lower front pad against the rim while the pelvis swings up.
        let contact = ((t - 0.31) / 0.23).clamp(0., 1.);
        let pad = (a.pads[2][1].min(a.pads[3][1]) - 1.5).max(0.);
        let offset = (l.active.edge.y + pad * s - l.y) * contact * contact * (3. - 2. * contact);
        y += offset;
    }
    let r = Rect::new(l.x - 96. * s, y - 132. * s, 192. * s, 144. * s);
    if !l.held && l.food.is_none() && l.cfg.windows {
        l.depth.cover(&mut out, r);
    }
    (out, r)
}
fn preview(root: &Path, library: &Path, cats: &[Profile]) -> Result<(), String> {
    fastrand::seed(514);
    fs::create_dir_all("work/ax-fix").map_err(|e| e.to_string())?;
    let mut cat = Cat::default();
    cat.restore(42, [1.05, 1.02, 1.2]);
    let mut l = Life::new(
        cat,
        Settings {
            id: "Roux".into(),
            female: std::env::args().any(|a| a == "--female"),
            ..Default::default()
        },
        Rect::new(0., 35., 1710., 989.),
    );
    let mut ui = ui::Ui::new(root, cats);
    for p in cats.iter().take(if std::env::args().any(|a| a == "--all") {
        cats.len()
    } else {
        2
    }) {
        let mut actor = Actor::load(root, library, p)?;
        let clips = [
            "idle", "eat", "drink", "swat", "turn", "land", "jump", "walk", "loaf",
        ];
        for clip in clips {
            l.active.clip = clip;
            l.phase = 0.46;
            l.food = match clip {
                "eat" | "drink" => Some((
                    if clip == "eat" { "food" } else { "water" },
                    l.x + (if p.body == "Roux" { 48. } else { 44. }) * l.cfg.size,
                    l.y,
                )),
                _ => None,
            };
            let (img, _) = pose(&mut l, &mut actor, 1., [0.; 2]);
            if img.pixels().filter(|p| p[3] > 160).count() < 5000 {
                return Err(format!("{} {clip}", p.id));
            }
            if p.id == p.body {
                img.save(format!("work/ax-fix/{}-{clip}.png", p.id))
                    .unwrap()
            }
        }
        if p.id == "Roux" {
            ui.bowls = bowls(root, &actor);
            ui.portrait(
                cats.iter().position(|c| c.id == p.id).unwrap(),
                &mut actor,
                l.cfg.female,
                l.cat.bond.condition as f32,
            );
        }
        println!("{} · {} rendus", p.id, clips.len());
    }
    l.food = None;
    l.active.clip = "look";
    for _ in 0..7 {
        l.tick += 1.;
        l.pet("head", 0., 0);
        l.cat.stimulation = 0.;
    }
    l.cat.choose(
        "laser",
        0.6,
        0.87,
        &[brain::Act::Play, brain::Act::Look, brain::Act::Leave],
    );
    // Sample data for the offline UI preview only.
    for i in 0..45 {
        let b = &mut l.cat.needs.memory;
        let hit = i % 7 < 5;
        b.stroke_result(i % 3, i % 5, hit);
        b.contacts += u64::from(hit);
        b.attempts += 1;
    }
    l.cat.affect.pulse(7, 0.75, "laser");
    ui.draw(&l, cats, -1);
    assert!(matches!(ui.hit(182., 191.), Some(Cmd::Select(_, false))));
    assert!(matches!(ui.hit(289., 191.), Some(Cmd::Select(_, true))));
    assert!(matches!(ui.hit(380., 442.), Some(Cmd::Feed("mint"))));
    for i in 0..11 {
        ui.tab = i;
        ui.draw(&l, cats, -1)
            .save(format!("work/ax-fix/ui{i}.png"))
            .unwrap()
    }
    ui.tab = 7;
    ui.draw(&l, cats, -1);
    assert!(matches!(ui.hit(195., 75.), Some(Cmd::Tab(9))));
    assert!(matches!(ui.hit(252., 28.), Some(Cmd::Detach)));
    assert!(matches!(ui.hit(352., 575.), Some(Cmd::Mosaic)));
    assert!(matches!(ui.hit(93., 332.), Some(Cmd::Wish(4))));
    ui.floating = true;
    ui.detached = 63;
    ui.emotion = Some(7);
    let mut canvas = ui::Canvas::default();
    for (tab, name) in ui::TABS {
        ui.tab = tab;
        ui.render(&mut canvas, &l, cats, -1);
        assert!(matches!(canvas.hit(tab, 375., 73.), Some(Cmd::Close)));
        assert!(matches!(canvas.hit(tab, 355., 574.), Some(Cmd::AttachAll)));
        if tab == 3 {
            #[cfg(target_os = "macos")]
            {
                assert!(matches!(canvas.hit(3, 224., 175.), Some(Cmd::Space(false))));
                assert!(matches!(canvas.hit(3, 394., 175.), Some(Cmd::Space(true))));
            }
            let y = if cfg!(windows) { 235. } else { 322. };
            assert!(matches!(canvas.hit(3, 404., y), Some(Cmd::Awake)));
        }
        if tab == 9 {
            assert!(matches!(canvas.hit(9, 83., 212.), Some(Cmd::Emotion(7))));
        }
        canvas.img.save(format!("work/ax-fix/{name}.png")).unwrap();
    }
    Ok(())
}
fn run() -> Result<(), String> {
    let (root, library) = paths();
    if !root.join("cats.json").is_file() {
        return Err("Données manquantes. Installe le dossier data dans Praline/Ferro.".into());
    }
    if !library.is_file() && !std::env::args().any(|a| a == "--check-engine") {
        return Err("Bibliothèque manquante. Vérifie le dossier Ferro.".into());
    }
    let cats = art::catalog(&root)?;
    #[cfg(target_os = "macos")]
    if std::env::args().any(|a| a == "--check-engine") {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let lib = exe
            .ancestors()
            .nth(4)
            .ok_or("Paquet invalide")?
            .join("libpraline_ferro.dylib");
        let mut a = Actor::load(&root, &lib, &cats[0])?;
        let frame = a.frame("idle", 0.5, 0, 1., [36., 57.]);
        return if frame.pixels().filter(|p| p[3] > 160).count() > 5000 {
            Ok(())
        } else {
            Err("Rendu vide".into())
        };
    }
    if std::env::args().any(|a| a == "--catnip-reel") {
        return bench::catnip_reel(&root, &library, &cats);
    }
    if std::env::args().any(|a| a == "--reel") {
        return bench::reel(&root, &library, &cats);
    }
    if let Some(dir) = std::env::args().skip_while(|a| a != "--positions").nth(1) {
        for p in cats.iter().take(2) {
            bench::inspect(&root, &library, p, Path::new(&dir))?;
        }
        return Ok(());
    }
    if let Some(dir) = std::env::args().skip_while(|a| a != "--gestures").nth(1) {
        for p in cats.iter().take(2) {
            bench::gestures(&root, &library, p, Path::new(&dir))?;
        }
        return Ok(());
    }
    if let Some(dir) = std::env::args().skip_while(|a| a != "--bench").nth(1) {
        for p in cats.iter().take(2) {
            bench::run(&root, &library, p, Path::new(&dir))?;
        }
        return Ok(());
    }
    if std::env::args().any(|arg| arg == "--preview") {
        return preview(&root, &library, &cats);
    }
    fs::create_dir_all(home()).map_err(|e| e.to_string())?;
    if std::env::args().any(|a| a == "--check-save") {
        let cfg = settings();
        let data = fs::read(cat_file(&cfg.id, cfg.female)).map_err(|e| e.to_string())?;
        let mut c: Cat = serde_json::from_slice(&data).map_err(|e| e.to_string())?;
        let count = c.needs.memory.count;
        c.restore(42, [1.; 3]);
        assert_eq!(count, c.needs.memory.count);
        println!(
            "{} expériences · {} neurones",
            count,
            c.needs.memory.context.len() + c.bond.state.len()
        );
        return Ok(());
    }
    let mut host = platform::Host::new();
    let mut cfg = settings();
    #[cfg(target_os = "macos")]
    host.set_space(cfg.single_space);
    let mut awake = awake::Awake::default();
    if let Err(message) = awake.set(cfg.awake) {
        cfg.awake = false;
        platform::alert(message);
    }
    if std::env::args().any(|a| a == "--outside") {
        cfg.inside = false;
    }
    let mut index = cats.iter().position(|p| p.id == cfg.id).unwrap_or(0);
    cfg.id = cats[index].id.clone();
    let mut a = Actor::load(&root, &library, &cats[index])?;
    let mut l = Life::new(load(&cats[index], cfg.female)?, cfg, host.area);
    let voices = voice::prepare(&root, &home());
    let mut ui = ui::Ui::new(&root, &cats);
    ui.bowls = bowls(&root, &a);
    ui.portrait(index, &mut a, l.cfg.female, l.cat.bond.condition as f32);
    let mut show_brain = std::env::args().any(|a| a == "--show-brain");
    if show_brain {
        ui.tab = 1;
    }
    if std::env::args().any(|a| a == "--show-wants") {
        ui.tab = 7;
        show_brain = true;
    }
    #[cfg(target_os = "macos")]
    if std::env::args().any(|a| a == "--show-settings") {
        ui.tab = 3;
        show_brain = true;
    }
    let mut desk = desk::Desk::new(&l.cfg, host.area, ui.tab);
    let observe = std::env::args().skip_while(|a| a != "--observe").nth(1);
    let mut report = observe
        .as_ref()
        .map(fs::File::create)
        .transpose()
        .map_err(|e| e.to_string())?;
    let mut prior = None;
    #[cfg(target_os = "macos")]
    let mut sensor = motion::Motion::default();
    #[cfg(target_os = "macos")]
    if l.cfg.auto_check && report.is_none() && !std::env::args().any(|a| a == "--studio") {
        ui.updates.start();
    }
    let mut wall_clock = now();
    let mut next_scan = 0.;
    let mut suspended = false;
    #[cfg(windows)]
    let away = false;
    #[cfg(target_os = "macos")]
    let mut away = false;

    let mut next_save = 0.;
    let start = Instant::now();
    let mut previous = 0.;
    let mut old = 0;
    let mut displayed = None::<(Rect, RgbaImage)>;
    let mut pet = false;
    let mut last_count = (0, 0, 0);
    let mut toy_cache = std::collections::BTreeMap::new();
    #[cfg(target_os = "macos")]
    if l.cfg.inside && !ax::trusted() && std::env::args().any(|arg| arg == "--request-ax") {
        platform::prompt()
    }
    loop {
        let t = start.elapsed().as_secs_f32();
        let dt = (t - previous).clamp(0.001, 0.055);
        previous = t;
        let done = platform::pool(|| -> Result<bool, String> {
            #[cfg(target_os = "macos")]
            if let Some(stage) = ui.updates.poll() {
                persist(&mut l);
                if l.save_error {
                    ui.updates
                        .fail("Sauvegarde impossible. Installation annulée.")
                } else {
                    match stage.install() {
                        Ok(()) => return Ok(true),
                        Err(msg) => ui.updates.fail(msg),
                    }
                }
            }
            let (x, y, buttons, toggle) = host.pump();
            let toggle = toggle || std::mem::take(&mut show_brain);
            let down = buttons & !old;
            old = buttons;

            #[cfg(target_os = "macos")]
            if t >= next_scan && platform::session_hidden() {
                if !suspended {
                    host.silence();
                    l.sound = None;
                    if report.is_none() {
                        persist(&mut l);
                    }
                    for i in 0..2 {
                        host.hide(i);
                    }
                    desk.suspend(|i| host.hide(i));
                    pet = false;
                    displayed = None;
                    if l.held {
                        l.put_down()
                    }
                    #[cfg(target_os = "macos")]
                    {
                        sensor = motion::Motion::default();
                    }
                    suspended = true;
                }
                return Ok(false);
            }
            if suspended {
                wall_clock = now();
                if !l.pause && report.is_none() {
                    l.cat.absent((wall_clock - l.cat.date).max(0.));
                }
                desk.invalidate();
                suspended = false;
            }
            #[cfg(target_os = "macos")]
            {
                let elsewhere = l.cfg.single_space && host.elsewhere();
                if elsewhere != away {
                    away = elsewhere;
                    ui.away = away;
                    desk.invalidate();
                    next_scan = 0.;
                    wall_clock = now();
                    if away {
                        host.silence();
                        l.sound = None;
                        pet = false;
                        l.over_cat = false;
                        l.touch(None, false, a.muzzle);
                        if l.held {
                            l.put_down();
                        }
                        displayed = None;
                        sensor = motion::Motion::default();
                    }
                }
            }
            if !away && t >= next_scan {
                let current = now();
                if current - wall_clock > 60. && !l.pause && current - l.cat.date > 60. {
                    l.cat.absent(current - wall_clock);
                }
                wall_clock = current;
                let edges = host.scan(
                    l.cfg.size,
                    l.cfg.windows,
                    l.cfg.inside,
                    l.cfg.desktop,
                    #[cfg(target_os = "macos")]
                    l.active.edge,
                );
                l.depth.refresh(&host.windows);
                l.scan(host.area, edges);
                next_scan = t + if l.depth.climb.is_some() { 0.16 } else { 0.53 };
            }
            let was_dragging = desk.dragging();
            let (consumed, command) =
                desk.input(&mut l.cfg, host.area, [x, y], buttons, down, toggle);
            if down & 1 != 0 && consumed || was_dragging && !desk.dragging() {
                next_save = 0.;
            }
            if let Some((window, r, cmd)) = command {
                match cmd {
                    Cmd::Tab(_)
                    | Cmd::Zoom(_)
                    | Cmd::Detach
                    | Cmd::AttachAll
                    | Cmd::Mosaic
                    | Cmd::Close => {
                        unreachable!()
                    }
                    Cmd::Wish(i) => {
                        ui.wish = (ui.wish != Some(i)).then_some(i);
                        ui.emotion = None;
                    }
                    #[cfg(target_os = "macos")]
                    Cmd::Update => ui.updates.start(),
                    Cmd::History(i) => ui.history(i),
                    Cmd::Preference(i) => ui.preference = Some(i),
                    Cmd::Emotion(i) => {
                        ui.emotion = (ui.emotion != Some(i)).then_some(i);
                    }
                    Cmd::Page(n) => ui.flip(n),
                    Cmd::Pause => {
                        l.pause = !l.pause;
                        if l.pause {
                            host.silence();
                            l.sound = None;
                        }
                    }
                    Cmd::Quit => {
                        if report.is_none() {
                            persist(&mut l);
                            if l.save_error {
                                return Ok(false);
                            }
                        }
                        return Ok(true);
                    }

                    Cmd::Call => l.call_from_panel(r),
                    Cmd::Recall => {
                        l.recall();
                    }
                    Cmd::Select(i, female) => {
                        if index == i && female == l.cfg.female {
                            desk.selected(window);
                            return Ok(false);
                        }
                        let new = Actor::load(&root, &library, &cats[i])?;
                        host.silence();
                        if report.is_none() {
                            persist(&mut l);
                            if l.save_error {
                                return Ok(false);
                            }
                        }
                        index = i;
                        a = new;
                        let mut cfg = l.cfg.clone();
                        cfg.id = cats[i].id.clone();
                        cfg.female = female;
                        let mut next = Life::new(load(&cats[i], female)?, cfg, host.area);
                        next.x = l.x;
                        next.y = l.y;
                        next.ground = l.ground;
                        next.dir = l.dir;
                        next.scan(host.area, l.edges.clone());
                        l = next;
                        ui.portrait(i, &mut a, l.cfg.female, l.cat.bond.condition as f32);
                        l.sound = Some("Miaou");
                        pet = false;
                        host.hide(1);
                        desk.selected(window);
                    }
                    Cmd::Size(s) => {
                        l.cfg.size = s;
                    }
                    Cmd::Feed(c) => {
                        l.offer(c, cats[index].body == "Roux");
                    }
                    #[cfg(target_os = "macos")]
                    Cmd::Grant => {
                        desk.close(window, &mut l.cfg);
                        platform::prompt();
                    }
                    Cmd::Toy(i) => {
                        l.cfg.toy = i;
                        l.ball = [l.x + 70. * l.cfg.size, l.y - 85.];
                        l.speed = [-66., 0.];
                        host.hide(1);
                    }
                    #[cfg(target_os = "macos")]
                    Cmd::Space(single) => {
                        host.set_space(single);
                        l.cfg.single_space = single;
                        ui.away = false;
                        desk.invalidate();
                        next_save = 0.;
                    }
                    Cmd::Awake => {
                        match awake.set(!l.cfg.awake) {
                            Ok(()) => l.cfg.awake ^= true,
                            Err(message) => platform::alert(message),
                        }
                        desk.invalidate();
                    }
                    Cmd::Toggle(k) => match k {
                        5 => l.cfg.auto_check ^= true,
                        0 => l.cfg.desktop ^= true,
                        1 => l.cfg.windows ^= true,
                        2 => {
                            l.cfg.inside ^= true;
                            if l.cfg.inside {
                                platform::prompt()
                            }
                        }
                        #[cfg(target_os = "macos")]
                        4 => {
                            l.cfg.motion ^= true;
                            if l.cfg.motion {
                                motion::request();
                            } else {
                                l.motion_ready = false;
                            }
                        }
                        3 => {
                            l.toggle_sound();
                            if !l.cfg.sound {
                                host.silence();
                            }
                        }
                        _ => (),
                    },
                }
                next_scan = 0.;
            }
            desk.paint(&mut ui, &mut host, &l, &cats, t);
            // Settings stay on all desktops, even while the cat is elsewhere.
            if away {
                if next_save <= t && report.is_none() {
                    persist(&mut l);
                    next_save = t + if l.save_error { 3. } else { 16. };
                }
                return Ok(false);
            }
            let hit = displayed
                .as_ref()
                .is_some_and(|(r, img)| fur(img, *r, x, y));
            if !consumed && hit && down & 2 != 0 {
                l.lift();
                pet = false
            }
            if l.held && buttons & 2 == 0 {
                l.drop()
            }
            if !consumed && hit && down & 1 != 0 {
                pet = true
            }
            if buttons & 1 == 0 {
                pet = false
            }
            l.over_cat = hit;
            l.touch(pet.then_some([x, y]), hit, a.muzzle);
            #[cfg(target_os = "macos")]
            sensor.poll(&mut l, t);
            if !l.pause {
                let point = if !consumed && !l.held && !pet {
                    l.pointer([x, y], buttons != 0, dt)
                } else if consumed && l.cfg.toy == 2 {
                    l.pointer([x, y], false, dt)
                } else {
                    [x, y]
                };
                l.update(dt);
                if let Some(log) = &mut report {
                    use std::io::Write;
                    let info = (
                        l.active.clip,
                        l.variant,
                        host.count,
                        l.ground.y.round() as i32,
                        desk.main().map(|r| (r.x as i32, r.y as i32)),
                        pet,
                    );
                    if prior != Some(info) {
                        #[cfg(target_os = "macos")]
                        let on_ax = host.on_ax(l.ground);
                        #[cfg(windows)]
                        let on_ax = false;
                        let _=writeln!(log,"{t:.2} {} v{} AX={} support={on_ax} hauteur={:.1} accessibles={} panneau={:?} contact={pet}",info.0,info.1,info.2,l.floor.y-l.ground.y,l.reachable,info.4);
                        prior = Some(info);
                    }
                }
                if let Some(name) = l.sound.take().filter(|_| l.cfg.sound) {
                    if name == "Miaou" {
                        host.sound(&voices[l.cfg.female as usize])
                    } else {
                        host.sound(&root.join(format!("Sons/{name}.wav")))
                    }
                }
                let (img, r) = pose(&mut l, &mut a, dt, [x, y]);
                let hit = fur(&img, r, x, y);
                host.paint(0, r, &img, hit || l.held || pet);
                displayed = Some((r, img));
                let s = l.cfg.size;
                if let Some((kind, bx, by)) = l.food {
                    if kind == "mint" {
                        let mut img = ui.bowls[2].clone();
                        premultiply(&mut img);
                        host.paint(1, mint_rect(&l, bx, by), &img, false)
                    } else if (l.x - bx).abs() >= 69. * s {
                        let (mut img, w, h) =
                            (ui.bowls[(kind == "water") as usize].clone(), 36., 24.);
                        premultiply(&mut img);
                        host.paint(
                            1,
                            Rect::new(bx - w * s / 2., by - (h - 7. / 3.) * s, w * s, h * s),
                            &img,
                            false,
                        )
                    } else {
                        host.hide(1)
                    }
                } else if l.cfg.toy != 0 && (!consumed || l.cfg.toy == 2) {
                    let i = l.cfg.toy;
                    let frame = if i == 1 { 0 } else { (t * 22.) as usize % 48 };
                    let img = toy_cache.entry((i, frame)).or_insert_with(|| {
                        if i == 1 {
                            let mut img = RgbaImage::new(96, 96);
                            for (u, v, p) in img.enumerate_pixels_mut() {
                                let d = (u as f32 - 48.).hypot(v as f32 - 48.);
                                let a = (-(d / 16.).powi(2)).exp();
                                *p = image::Rgba([
                                    (255. * a * 2.) as u8,
                                    if d < 6. { 200 } else { 0 },
                                    0,
                                    (255. * a * 2.) as u8,
                                ]);
                            }
                            img
                        } else {
                            let k = if i == 2 { "laine" } else { "plume" };
                            let mut im = image::open(root.join(format!("Jouets/{k}-{frame}.png")))
                                .unwrap()
                                .into_rgba8();
                            premultiply(&mut im);
                            im
                        }
                    });
                    let w = [0., 18., 39., 60.][i] * s;
                    host.paint(
                        1,
                        Rect::new(point[0] - w / 2., point[1] - w / 2., w, w),
                        img,
                        i == 2 && ((x - point[0]).hypot(y - point[1]) < w * 0.4),
                    );
                } else {
                    host.hide(1)
                }
            }
            let b = &l.cat.needs.memory;
            let stamp = (
                b.count,
                b.steps,
                b.techniques
                    .iter()
                    .flatten()
                    .map(|t| t.attempts)
                    .sum::<u64>(),
            );
            if next_save <= t || last_count != stamp {
                if report.is_none() {
                    persist(&mut l);
                }
                last_count = stamp;
                next_save = t + if l.save_error { 3. } else { 16. };
            }
            Ok(false)
        })?;
        if done {
            break;
        }
        let period = if desk.dragging() {
            1. / 60.
        } else if suspended {
            0.6
        } else if away {
            0.08
        } else if l.pause {
            0.045
        } else if pet || l.held || l.over_cat || l.cfg.toy != 0 {
            1. / 60.
        } else if matches!(l.active.clip, "sleep" | "loaf") {
            1. / 12.
        } else if l.active.clip == "idle" {
            1. / 24.
        } else {
            1. / 60.
        };
        std::thread::sleep(Duration::from_secs_f32(
            (period - (start.elapsed().as_secs_f32() - t)).max(0.001),
        ));
    }
    Ok(())
}
fn main() {
    if let Err(e) = platform::pool(run) {
        eprintln!("Praline · {e}");
        if !std::env::args().any(|a| a == "--check-engine") {
            platform::alert(&e);
        }
        std::process::exit(1)
    }
}
