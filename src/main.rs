#![allow(unexpected_cfgs)]
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod art;
#[cfg(target_os = "macos")]
mod ax;
mod bench;
mod brain;
mod life;
mod limbs;
#[cfg(target_os = "macos")]
#[path = "mac.rs"]
mod platform;
#[cfg(windows)]
#[path = "windows.rs"]
mod platform;
mod surface;
mod ui;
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
fn save<T: serde::Serialize>(name: &str, value: &T) {
    let path = home().join(name);
    let temp = path.with_extension("tmp");
    if let Ok(data) = serde_json::to_vec(value) {
        if fs::write(&temp, data).is_ok() {
            if let Err(e) = fs::rename(temp, path) {
                eprintln!("Enregistrement {e}")
            }
        }
    }
}
fn persist(l: &mut Life) {
    l.cat.date = now();
    l.cat.paused = l.pause;
    save(&format!("{}.json", l.cfg.id), &l.cat);
    save("preferences.json", &l.cfg)
}
fn load(p: &Profile) -> Result<Cat, String> {
    let file = home().join(format!("{}.json", p.id));
    let mut c: Cat = match fs::read(&file) {
        Ok(v) => serde_json::from_slice(&v)
            .map_err(|e| format!("Sauvegarde {} illisible, conservée intacte. {e}", p.id))?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            #[cfg(target_os = "macos")]
            let initial = platform::legacy(&p.id).and_then(|mut old| {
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
        Err(e) => return Err(format!("Sauvegarde {} inaccessible. {e}", p.id)),
    };
    c.restore(fastrand::u64(..), [p.activity, p.affection, p.play]);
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
            s.inside = platform::pref("ExplorerÉléments") != 0;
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
    v.push(imageops::resize(
        &image::open(root.join("Jouets/cataire-0.png"))
            .unwrap()
            .into_rgba8(),
        149,
        149,
        FilterType::Lanczos3,
    ));
    v
}
fn pose(l: &mut Life, a: &mut Actor, dt: f32, pointer: [f32; 2]) -> (RgbaImage, Rect) {
    let s = l.cfg.size;
    let (clip, t) = l.pose();
    let mut cat = a.frame(clip, t, l.variant, dt, l.aim);
    if matches!(clip, "eat" | "drink") {
        if let Some((_, x, _)) = l.food {
            let target = x - l.dir * l.cfg.size * (a.muzzle[0] + 1.5);
            let f = (dt * 8.).min(1.) * (t * 6.).min(1.);
            l.x = l
                .ground
                .at(l.x + (target - l.x).clamp(-1.6, 1.6) * f, l.cfg.size);
        }
    }
    l.contact(a.paw, a.sweep);
    if l.held {
        l.x = pointer[0] - a.grip[0] * s * l.dir;
        l.y = pointer[1] + a.grip[1] * s;
    }
    if l.dir < 0. {
        imageops::flip_horizontal_in_place(&mut cat)
    }
    let mut out = RgbaImage::new(576, 432);
    if !l.held && !matches!(clip, "jump" | "fall" | "bound") {
        for y in 384..404 {
            for x in 116..460 {
                let d = ((x as f32 - 288.) / 169.).powi(2) + ((y as f32 - 395.) / 9.).powi(2);
                if d < 1. {
                    out.put_pixel(x, y, image::Rgba([29, 25, 24, ((1. - d) * 54.) as u8]))
                }
            }
        }
    }
    let mut front = None;
    if let Some((kind, x, y)) = l.food {
        if kind != "mint" && (l.x - x).abs() < 69. * s {
            let fill = if matches!(clip, "eat" | "drink") {
                1. - t
            } else {
                1.
            };
            let left = (288. + 3. * (x - l.x) / s - 72.) as i64;
            let top = (395. + 3. * (y - l.y) / s - 87.) as i64;
            let dish = |face| {
                imageops::resize(
                    &a.bowl(kind == "water", fill, l.tick, face),
                    144,
                    96,
                    FilterType::Triangle,
                )
            };
            imageops::overlay(&mut out, &dish(false), left, top);
            front = Some((dish(true), left, top));
        }
    }
    // Metal's resolve is already premultiplied. Composite fur over the back half.
    for (d, c) in out.pixels_mut().zip(cat.pixels()) {
        if c[3] == 0 {
            continue;
        }
        let keep = 255 - c[3] as u16;
        for i in 0..4 {
            d[i] = c[i].saturating_add((d[i] as u16 * keep / 255) as u8);
        }
    }
    if let Some((img, x, y)) = front {
        imageops::overlay(&mut out, &img, x, y)
    }
    let r = Rect::new(l.x - 96. * s, l.y - 132. * s, 192. * s, 144. * s);
    (out, r)
}
fn preview(root: &Path, library: &Path, cats: &[Profile]) -> Result<(), String> {
    fs::create_dir_all("work/ax-fix").map_err(|e| e.to_string())?;
    let mut cat = Cat::default();
    cat.restore(42, [1.05, 1.02, 1.2]);
    let mut l = Life::new(
        cat,
        Settings {
            id: "Roux".into(),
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
                    l.x + (if p.body == "Roux" { 44. } else { 36. }) * l.cfg.size,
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
            ui.bowls = bowls(root, &actor)
        }
        println!("{} · {} rendus", p.id, clips.len());
    }
    l.food = None;
    l.active.clip = "look";
    for _ in 0..7 {
        l.tick += 1.;
        l.pet("head");
        l.cat.stimulation = 0.;
    }
    l.cat.choose(
        "laser",
        0.6,
        0.87,
        &[brain::Act::Play, brain::Act::Look, brain::Act::Leave],
    );
    for i in 0..7 {
        ui.tab = i;
        ui.draw(&l, cats, -1)
            .save(format!("work/ax-fix/ui{i}.png"))
            .unwrap()
    }
    Ok(())
}
fn run() -> Result<(), String> {
    let (root, library) = paths();
    let cats = art::catalog(&root)?;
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
        let data = fs::read(home().join(format!("{}.json", cfg.id))).map_err(|e| e.to_string())?;
        let mut c: Cat = serde_json::from_slice(&data).map_err(|e| e.to_string())?;
        let count = c.needs.memory.count;
        c.restore(42, [1.; 3]);
        assert_eq!(count, c.needs.memory.count);
        println!(
            "{} expériences · {} neurones",
            count,
            c.needs.memory.context.len()
        );
        return Ok(());
    }
    let mut host = platform::Host::new();
    let mut cfg = settings();
    let mut index = cats.iter().position(|p| p.id == cfg.id).unwrap_or(0);
    cfg.id = cats[index].id.clone();
    let mut a = Actor::load(&root, &library, &cats[index])?;
    let mut l = Life::new(load(&cats[index])?, cfg, host.area);
    let mut ui = ui::Ui::new(&root, &cats);
    ui.bowls = bowls(&root, &a);
    let mut show_brain = std::env::args().any(|a| a == "--show-brain");
    if show_brain {
        ui.tab = 1;
    }
    let mut menu = None;
    let mut next_scan = 0.;
    let mut suspended = false;
    let mut next_ui = 0.;
    let mut next_save = 0.;
    let start = Instant::now();
    let mut previous = 0.;
    let mut old = 0;
    let mut hit = false;
    let mut pet = false;
    let mut last_count = 0;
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
            let (x, y, buttons, toggle) = host.pump();
            let toggle = toggle || std::mem::take(&mut show_brain);
            let down = buttons & !old;
            old = buttons;

            #[cfg(target_os = "macos")]
            if t >= next_scan && platform::session_hidden() {
                if !suspended {
                    persist(&mut l);
                    for i in 0..3 {
                        host.hide(i);
                    }
                    menu = None;
                    pet = false;
                    hit = false;
                    if l.held {
                        l.drop()
                    }
                    suspended = true;
                }
                return Ok(false);
            }
            if suspended {
                next_ui = 0.;
                suspended = false;
            }
            if t >= next_scan {
                let edges = host.scan(l.cfg.size, l.cfg.windows, l.cfg.inside, l.cfg.desktop);
                l.scan(host.area, edges);
                next_scan = t + 0.53;
            }
            if toggle {
                if menu.is_some() {
                    menu = None;
                    host.hide(2)
                } else {
                    let ar = host.area;
                    let ratio = (ar.h / ui::H).min(ar.w / ui::W).min(1.);
                    let w = ui::W * ratio;
                    let h = ui::H * ratio;
                    let left = (x - w / 2.).clamp(ar.x, (ar.right() - w).max(ar.x));
                    let top = if y < ar.y + ar.h / 2. {
                        ar.y + 9.
                    } else {
                        ar.bottom() - h - 9.
                    };
                    menu = Some(Rect::new(
                        left,
                        top.clamp(ar.y, (ar.bottom() - h).max(ar.y)),
                        w,
                        h,
                    ));
                    next_ui = 0.;
                }
            }
            let mut consumed = toggle;
            if let Some(r) = menu {
                if down != 0 && !toggle {
                    consumed = true;
                    if !r.contains(x, y) {
                        menu = None;
                        host.hide(2);
                    } else if let Some(cmd) =
                        ui.hit((x - r.x) * ui::W / r.w, (y - r.y) * ui::H / r.h)
                    {
                        match cmd {
                            Cmd::Tab(i) => {
                                ui.tab = i;
                                ui.preference = None;
                                ui.history(0)
                            }
                            Cmd::History(i) => ui.history(i),
                            Cmd::Preference(i) => ui.preference = Some(i),
                            Cmd::Page(n) => ui.flip(n),
                            Cmd::Pause => l.pause = !l.pause,
                            Cmd::Quit => {
                                persist(&mut l);
                                return Ok(true);
                            }
                            Cmd::Close => {
                                menu = None;
                                host.hide(2)
                            }
                            Cmd::Recall => {
                                l.recall();
                                menu = None;
                                host.hide(2)
                            }
                            Cmd::Select(i) => {
                                let new = Actor::load(&root, &library, &cats[i])?;
                                persist(&mut l);
                                index = i;
                                a = new;
                                let mut cfg = l.cfg.clone();
                                cfg.id = cats[i].id.clone();
                                l = Life::new(load(&cats[i])?, cfg, host.area);
                                ui.tab = 0;
                            }
                            Cmd::Size(s) => {
                                l.cfg.size = s;
                            }
                            Cmd::Feed(c) => {
                                l.offer(c, cats[index].body == "Roux");
                                menu = None;
                                host.hide(2)
                            }
                            #[cfg(target_os = "macos")]
                            Cmd::Grant => {
                                menu = None;
                                host.hide(2);
                                platform::prompt();
                            }
                            Cmd::Toy(i) => {
                                l.cfg.toy = i;
                                l.ball = [l.x + 70. * l.cfg.size, l.y - 85.];
                                l.speed = [-66., 0.];
                                host.hide(1);
                            }
                            Cmd::Toggle(k) => match k {
                                0 => l.cfg.desktop ^= true,
                                1 => l.cfg.windows ^= true,
                                2 => {
                                    l.cfg.inside ^= true;
                                    if l.cfg.inside {
                                        platform::prompt()
                                    }
                                }
                                _ => l.cfg.sound ^= true,
                            },
                        }
                        next_ui = 0.;
                        next_scan = 0.;
                        next_save = 0.;
                    }
                }
                if menu.is_some() && t >= next_ui {
                    host.paint(2, r, ui.draw(&l, &cats, host.count), true);
                    next_ui = t + 0.16;
                }
            }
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
            if pet && hit {
                let u = (x - l.x) * l.dir / l.cfg.size;
                let v = (l.y - y) / l.cfg.size;
                l.pet(if u > 18. {
                    "head"
                } else if u < -39. {
                    "tail"
                } else if v < 33. {
                    "belly"
                } else {
                    "back"
                });
            }
            if !l.pause {
                if pet {
                    l.aim = [(x - l.x) * l.dir / l.cfg.size, (l.y - y) / l.cfg.size];
                }
                let point = if menu.is_none() && !l.held && !pet {
                    l.pointer([x, y], buttons != 0, dt)
                } else {
                    [x, y]
                };
                l.update(dt);
                if let Some(name) = l.sound.take().filter(|_| l.cfg.sound) {
                    host.sound(&root.join(format!("Sons/{name}.wav")))
                }
                let (img, r) = pose(&mut l, &mut a, dt, [x, y]);
                let px = (x - r.x) * 576. / r.w;
                let py = (y - r.y) * 432. / r.h;
                hit = r.contains(x, y)
                    && img
                        .get_pixel_checked(px as u32, py as u32)
                        .is_some_and(|p| p[3] > 36);
                host.paint(0, r, &img, hit || l.held || pet);
                let s = l.cfg.size;
                if let Some((kind, bx, by)) = l.food {
                    if kind == "mint" || (l.x - bx).abs() >= 69. * s {
                        let (mut img, w, h) = if kind == "mint" {
                            (ui.bowls[2].clone(), 46., 46.)
                        } else {
                            (ui.bowls[(kind == "water") as usize].clone(), 48., 32.)
                        };
                        premultiply(&mut img);
                        host.paint(
                            1,
                            Rect::new(bx - w * s / 2., by - (h - 3.) * s, w * s, h * s),
                            &img,
                            false,
                        )
                    } else {
                        host.hide(1)
                    }
                } else if l.cfg.toy != 0 && menu.is_none() {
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
            if next_save <= t || last_count != l.cat.needs.memory.count {
                persist(&mut l);
                last_count = l.cat.needs.memory.count;
                next_save = t + 16.;
            }
            Ok(false)
        })?;
        if done {
            break;
        }
        let period = if suspended {
            0.6
        } else if l.pause {
            0.045
        } else if matches!(l.active.clip, "sleep" | "loaf") {
            0.05
        } else if l.active.clip == "idle" {
            0.033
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
        platform::alert(&e);
        std::process::exit(1)
    }
}
