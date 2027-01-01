use crate::{
    art::{Actor, Profile},
    brain::Cat,
    life::{Life, Settings},
    pose,
    surface::Rect,
};
use image::{imageops, Rgba, RgbaImage};
use std::time::Instant;
pub fn run(
    root: &std::path::Path,
    lib: &std::path::Path,
    p: &Profile,
    dir: &std::path::Path,
) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let mut a = Actor::load(root, lib, p)?;
    let mut l = Life::new(
        Cat::default(),
        Settings {
            size: 1.,
            id: p.id.clone(),
            ..Default::default()
        },
        Rect::new(0., 0., 1710., 1107.),
    );
    let mut times = vec![];
    for (n, seq) in [
        ["idle", "look", "reach", "swat", "catch"],
        ["walk", "run", "turn", "launch", "land"],
        ["eager", "eat", "arch", "groom", "jump"],
    ]
    .iter()
    .enumerate()
    {
        let mut sheet = RgbaImage::from_pixel(5 * 330, 5 * 230, Rgba([232, 236, 237, 255]));
        for (row, &clip) in seq.iter().enumerate() {
            l.active.clip = clip;
            l.active.time = 1.;
            l.active.x = l.x;
            l.variant = 0;
            l.aim = match clip {
                "reach" => [45., 86.],
                "catch" => [55., 14.],
                _ => [48., 44.],
            };
            l.food = if clip == "eat" {
                Some(("food", l.x + if p.body == "Roux" { 48. } else { 44. }, l.y))
            } else {
                None
            };
            let mut before: Option<(f32, f32)> = None;
            let mut max_step = 0f32;
            let mut total = 0.;
            let mut steps = 0;
            let mut last: Option<Vec<bool>> = None;
            let mut peak = 0f32;
            let mut at = 0;
            for i in 0..=60 {
                l.phase = i as f32 / 60.;
                let tic = Instant::now();
                let (img, _) = pose(&mut l, &mut a, if i == 0 { 1. } else { 1. / 60. }, [0., 0.]);
                times.push(tic.elapsed().as_secs_f32() * 1000.);
                if let Some((x, y)) = before {
                    let d = (a.paw[0] - x).hypot(a.paw[1] - y);
                    max_step = max_step.max(d);
                    total += d;
                    steps += 1;
                }
                before = Some((a.paw[0], a.paw[1]));
                let mask: Vec<bool> = img.pixels().map(|p| p[3] > 120).collect();
                if let Some(old) = last {
                    let n = mask.iter().filter(|&&b| b).count();
                    let delta =
                        mask.iter().zip(old).filter(|(p, q)| **p != *q).count() as f32 / n as f32;
                    if delta > peak {
                        peak = delta;
                        at = i;
                    }
                }
                last = Some(mask);
                if [4, 16, 28, 40, 52].contains(&i) {
                    let x = ((i - 4) / 12) * 330;
                    let y = row as i64 * 230;
                    let small = imageops::resize(&img, 304, 228, imageops::FilterType::Triangle);
                    imageops::overlay(&mut sheet, &small, x + 13, y);
                    for k in 0..320 {
                        sheet.put_pixel(
                            (x + k) as u32,
                            (y + 209) as u32,
                            Rgba([94, 129, 142, 255]),
                        );
                    }
                }
            }
            println!(
                "{} {clip:8} patte max {max_step:.2} moy {:.2} pt silhouette max {:.1}% à {at}/60",
                p.id,
                total / steps as f32,
                peak * 100.
            );
        }
        sheet
            .save(dir.join(format!("{}-{n}.png", p.id)))
            .map_err(|e| e.to_string())?;
    }
    // Include real clip changes. Unlike the independent phase sweeps above,
    // the first frame of a new clip gets a normal 60 Hz simulation tick.
    let mut last = None::<[f32; 2]>;
    l.food = None;
    for (clip, frames) in [
        ("idle", 18),
        ("focus", 22),
        ("reach", 53),
        ("launch", 32),
        ("jump", 40),
        ("land", 23),
        ("look", 24),
        ("nuzzle", 75),
        ("idle", 16),
    ] {
        l.active.clip = clip;
        let mut max_step = 0f32;
        if last.is_none() {
            print!("{} {clip}", p.id);
        }
        for i in 0..frames {
            l.phase = i as f32 / (frames - 1) as f32;
            let _ = pose(&mut l, &mut a, 1. / 60., [0., 0.]);
            if let Some([x, y]) = last {
                let step = (a.paw[0] - x).hypot(a.paw[1] - y);
                if !step.is_finite() {
                    return Err(format!("{} {clip} position non finie", p.id));
                }
                max_step = max_step.max(step);
                if i == 0 {
                    print!("{} vers {clip} · raccord {step:.2} pt", p.id)
                }
            }
            last = Some(a.paw);
        }
        println!(" · pas max {max_step:.2} pt");
    }
    times.sort_by(f32::total_cmp);
    println!(
        "{} {} images · médiane {:.2} ms · p95 {:.2} ms",
        p.id,
        times.len(),
        times[times.len() / 2],
        times[times.len() * 95 / 100]
    );
    Ok(())
}

pub fn gestures(
    root: &std::path::Path,
    lib: &std::path::Path,
    p: &Profile,
    dir: &std::path::Path,
) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let mut a = Actor::load(root, lib, p)?;
    let mut l = Life::new(
        Cat::default(),
        Settings {
            size: 1.,
            id: p.id.clone(),
            ..Default::default()
        },
        Rect::new(0., 0., 1710., 1107.),
    );
    for (clip, goal) in [
        ("catch", [51., 12.]),
        ("swat", [48., 44.]),
        ("reach", [45., 86.]),
        ("nuzzle", [36., 57.]),
        ("arch", [0., 43.]),
        ("groom", [36., 40.]),
        ("eat", [44., 9.]),
    ] {
        let mut sheet = RgbaImage::from_pixel(5 * 278, 5 * 213, Rgba([232, 236, 237, 255]));
        for v in 0..5 {
            l.active.clip = clip;
            l.variant = v;
            l.aim = goal;
            l.food = (clip == "eat").then_some((
                "food",
                l.x + if p.body == "Roux" { 48. } else { 44. },
                l.y,
            ));
            let mut best = f32::MAX;
            let mut covered = 0;
            let mut worst = 0f32;
            let mut old = None::<[f32; 2]>;
            for i in 0..=48 {
                l.phase = i as f32 / 48.;
                let (mut img, _) =
                    pose(&mut l, &mut a, if i == 0 { 1. } else { 1. / 60. }, [0.; 2]);
                let [x, y] = a.paw;
                if (x - goal[0]).hypot(y - goal[1]) < 7.
                    && img.get_pixel((288. + 3. * goal[0]) as u32, (395. - 3. * goal[1]) as u32)[3]
                        > 150
                {
                    covered += 1;
                }
                best = best.min((x - goal[0]).hypot(y - goal[1]));
                if let Some([ox, oy]) = old {
                    worst = worst.max((x - ox).hypot(y - oy));
                }
                old = Some(a.paw);
                if [10, 17, 23, 29, 36].contains(&i) {
                    if matches!(clip, "catch" | "swat" | "reach") {
                        for dx in -7i32..=7 {
                            for dy in -7i32..=7 {
                                if (32..=49).contains(&(dx * dx + dy * dy)) {
                                    img.put_pixel(
                                        (288 + (goal[0] * 3.) as i32 + dx) as u32,
                                        (395 - (goal[1] * 3.) as i32 + dy) as u32,
                                        Rgba([229, 23, 94, 255]),
                                    );
                                }
                            }
                        }
                    }
                    let small = imageops::resize(&img, 278, 209, imageops::FilterType::Triangle);
                    imageops::overlay(&mut sheet, &small, ((i - 9) / 6) * 278, v as i64 * 213);
                    if v == 0 {
                        println!(
                            "{clip} {i} paw {x:.1} {y:.1} nose {:.1} {:.1}",
                            a.muzzle[0], a.muzzle[1]
                        );
                    }
                }
            }
            println!(
                "{} {clip} {v} min {best:.2} step {worst:.2} recouvrement {covered}",
                p.id
            );
        }
        sheet
            .save(dir.join(format!("{}-{clip}.png", p.id)))
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

// Raw RGBA, 576 x 432 at 60 Hz. No desktop content or saved animal is read.
pub fn reel(root: &std::path::Path, lib: &std::path::Path, cats: &[Profile]) -> Result<(), String> {
    use std::io::Write;
    let touch = std::env::args().any(|a| a == "--caresses");
    let female = std::env::args().any(|a| a == "--female");
    fastrand::seed(405 + u64::from(female));
    let mut pipe = std::io::stdout().lock();
    for short in [true, false] {
        if touch && !short {
            break;
        }
        let p = cats
            .iter()
            .find(|p| p.id == if short { "Roux" } else { "Maine" })
            .ok_or("Profil absent")?;
        let mut a = Actor::load(root, lib, p)?;
        let mut l = Life::new(
            Cat::default(),
            Settings {
                size: 1.,
                id: p.id.clone(),
                ..Default::default()
            },
            Rect::new(0., 0., 1710., 1107.),
        );
        l.cfg.female = female;
        l.cat
            .restore_profile(54, [p.activity, p.affection, p.play], female);
        l.cat.trust = 0.82;
        let sequence = if std::env::args().any(|a| a == "--hug") {
            vec![
                ("idle", 18, 0),
                ("nuzzle", 75, 1),
                ("arch", 71, 3),
                ("embrace", 238, if short { 1 } else { 4 }),
                ("idle", 28, 0),
            ]
        } else if std::env::args().any(|a| a == "--wash") {
            let frames = if std::env::args().any(|a| a == "--quick") {
                20
            } else {
                300
            };
            (0..5).map(|v| ("groom", frames, v)).collect()
        } else if touch {
            vec![
                ("idle", 60, 0),
                ("head", 122, 0),
                ("head", 122, 1),
                ("back", 122, 2),
                ("head", 122, 2),
                ("back", 122, 0),
                ("head", 122, 3),
            ]
        } else if short {
            vec![
                ("idle", 30, 0),
                ("focus", 23, 0),
                ("catch", 51, 3),
                ("focus", 19, 0),
                ("swat", 50, 0),
                ("look", 25, 0),
                ("reach", 79, 1),
                ("idle", 21, 0),
                ("nuzzle", 93, 1),
                ("nuzzle", 80, 0),
                ("arch", 94, 3),
                ("idle", 22, 0),
                ("groom", 289, 1),
                ("idle", 25, 0),
                ("eat", 285, 1),
                ("idle", 22, 0),
                ("settle", 90, 0),
                ("loaf", 139, 0),
                ("rise", 67, 0),
                ("stretch", 90, 0),
                ("idle", 17, 0),
            ]
        } else {
            vec![
                ("idle", 26, 0),
                ("focus", 20, 0),
                ("swat", 63, 2),
                ("look", 21, 0),
                ("reach", 75, 3),
                ("idle", 22, 0),
                ("nuzzle", 103, 2),
                ("arch", 92, 0),
                ("idle", 20, 0),
                ("drink", 295, 0),
            ]
        };
        for (clip, n, v) in sequence {
            if !touch {
                l.active.clip = clip;
                l.variant = v;
            } else {
                l.active.time = 2.3;
                l.phase = 0.;
            }
            let feeding = matches!(clip, "eat" | "drink");
            l.food = feeding.then_some((
                if short { "food" } else { "water" },
                l.x + if short { 48. } else { 44. },
                l.y,
            ));
            for i in 0..n {
                let t = i as f32 / (n - 1) as f32;
                if !touch {
                    l.phase = t;
                    l.tick += 1. / 60.;
                }
                let wave = (t * std::f32::consts::PI).sin();
                let petting = matches!(clip, "arch" | "nuzzle" | "head" | "back");
                let target = match clip {
                    "head" => Some([38. - 9. * wave, [56., 50., 61., 57.][v] + 3. * wave]),
                    "back" => Some([8. - 18. * t, 46. + 2. * wave]),
                    "catch" => Some([49. + 3. * wave, 11.]),
                    "swat" => Some([49. - 3. * wave, 39. + 4. * wave]),
                    "reach" => Some([41. + 3. * wave, 81. + 7. * wave]),
                    "nuzzle" => Some([
                        if short { 36. } else { 30. } - wave * 6.,
                        if v == 1 { 53. } else { 63. },
                    ]),
                    "arch" => Some([15. - t * 40., 49. + wave * 3.]),
                    _ => None,
                };
                if touch {
                    let hand = target.map(|[x, y]| [l.x + x, l.y - y]);
                    l.touch(hand, true, a.muzzle);
                    l.update(1. / 60.);
                    if i == 0 {
                        eprintln!(
                            "{clip} -> {} {} {:.2}s",
                            l.active.clip, l.variant, l.active.time
                        );
                    }
                    if i == n - 1 {
                        l.touch(None, false, a.muzzle);
                    }
                } else if clip == "embrace" {
                    l.aim = [36., 55.];
                } else if let Some(q) = target {
                    l.aim = q;
                }
                let (mut img, _) = pose(
                    &mut l,
                    &mut a,
                    if n == 20 { 0.25 } else { 1. / 60. },
                    [0.; 2],
                );
                for (x, y, p) in img.enumerate_pixels_mut() {
                    let k = 1. - p[3] as f32 / 255.;
                    let glow =
                        ((x as f32 - 415.) / 690.).powi(2) + ((y as f32 - 215.) / 530.).powi(2);
                    let bg = if y > 395 {
                        [185., 198., 205.]
                    } else {
                        [244. - glow * 51., 244. - glow * 28., 240. - glow * 12.]
                    };
                    for c in 0..3 {
                        p[c] = (p[c] as f32 + k * bg[c]) as u8;
                    }
                    p[3] = 255;
                }
                if let Some([x, y]) = target {
                    let cx = (288. + 3. * x).round() as u32;
                    let cy = (395. - 3. * y).round() as u32;
                    for j in cy - 13..=cy + 13 {
                        for i in cx - 13..=cx + 13 {
                            let r = (i as f32 - cx as f32).hypot(j as f32 - cy as f32);
                            let px = img.get_pixel_mut(i, j);
                            if petting && (9.5..11.8).contains(&r) {
                                *px = Rgba([255, 255, 255, 255]);
                            }
                            if !petting && r < 5. {
                                *px = Rgba([234, 43, 82, 255]);
                            }
                        }
                    }
                }
                pipe.write_all(img.as_raw()).map_err(|e| e.to_string())?;
            }
        }
    }
    Ok(())
}

// A deterministic, real-time desktop-scale scene. Pipe raw 1152×540 RGBA to an
// encoder. Input goes through the same scheduler, contact points and IK as the app.
pub fn catnip_reel(
    root: &std::path::Path,
    lib: &std::path::Path,
    cats: &[Profile],
) -> Result<(), String> {
    use std::io::Write;
    let mut pipe = std::io::stdout().lock();
    let backdrop = RgbaImage::from_fn(1152, 540, |x, y| {
        let haze =
            (((x as f32 - 744.) / 1070.).powi(2) + ((y as f32 - 282.) / 569.).powi(2)).min(1.);
        if y >= 468 {
            Rgba([132, 155, 168, 255])
        } else {
            Rgba([
                (250. - haze * 68.) as u8,
                (247. - haze * 38.) as u8,
                (236. - haze * 13.) as u8,
                255,
            ])
        }
    });
    let plant = crate::catnip(
        &image::open(root.join("Jouets/cataire-0.png"))
            .map_err(|e| e.to_string())?
            .into_rgba8(),
    );
    for (index, id) in ["Roux", "Maine"].into_iter().enumerate() {
        fastrand::seed(513 + index as u64);
        let p = cats.iter().find(|p| p.id == id).ok_or("Profil absent")?;
        let mut a = Actor::load(root, lib, p)?;
        let female = index == 1;
        let mut c = Cat::default();
        c.restore_profile(25, [p.activity, p.affection, p.play], female);
        c.trust = 0.85;
        let mut l = Life::new(
            c,
            Settings {
                size: 1.,
                female,
                id: p.id.clone(),
                ..Default::default()
            },
            Rect::new(0., 0., 384., 156.),
        );
        l.x = 94.;
        l.offer("mint", p.body == "Roux");
        let mut old = "";
        for i in 0..1100 {
            if l.active.clip == "rise" && !l.has_mint() {
                break;
            }
            if l.active.clip != old {
                old = l.active.clip;
                eprintln!("{id} {i} {old} v{} x={:.1} y={:.1}", l.variant, l.x, l.y);
            }
            let mut canvas = backdrop.clone();
            let (img, r) = pose(&mut l, &mut a, 1. / 60., [0.; 2]);
            let (left, top) = ((r.x * 3.).round() as i32, (r.y * 3.).round() as i32);
            for (x, y, p) in img.enumerate_pixels().filter(|(_, _, p)| p[3] > 0) {
                if let Some(q) =
                    canvas.get_pixel_mut_checked((left + x as i32) as u32, (top + y as i32) as u32)
                {
                    for j in 0..3 {
                        q[j] = p[j].saturating_add(((255 - p[3] as u16) * q[j] as u16 / 255) as u8);
                    }
                }
            }
            if let Some(("mint", x, y)) = l.food {
                let r = crate::mint_rect(&l, x, y);
                let leaves = imageops::resize(
                    &plant,
                    (r.w * 3.).round() as u32,
                    (r.h * 3.).round() as u32,
                    imageops::FilterType::Lanczos3,
                );
                imageops::overlay(
                    &mut canvas,
                    &leaves,
                    (3. * r.x).round() as i64,
                    (3. * r.y).round() as i64,
                );
            }
            pipe.write_all(canvas.as_raw()).map_err(|e| e.to_string())?;
            if !l.has_mint() && l.active.clip == "loaf" && l.phase > 0.36 {
                break;
            }
            l.update(1. / 60.);
        }
        if l.has_mint() || l.cat.needs.cooldown <= 0. {
            return Err(format!("Séquence interrompue pour {id}"));
        }
    }
    Ok(())
}

// Sample every source key, including every procedural wash. Save the two
// neighbouring frames and the offending pose together for visual diagnosis.
pub fn inspect(
    root: &std::path::Path,
    lib: &std::path::Path,
    p: &Profile,
    dir: &std::path::Path,
) -> Result<(), String> {
    use std::io::Write;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let clips: std::collections::BTreeMap<String, [usize; 3]> = serde_json::from_slice(
        &std::fs::read(root.join("motion.json")).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    let mut log = std::io::BufWriter::new(
        std::fs::File::create(dir.join(format!("{}.csv", p.id))).map_err(|e| e.to_string())?,
    );
    writeln!(log, "clip,variant,i,n,silhouette,muzzle,paw,lowest_pad").unwrap();
    fastrand::seed(514);
    let mut a = Actor::load(root, lib, p)?;
    for (name, [_, n, count]) in clips {
        let clip = name.as_str();
        let variants = if matches!(clip, "groom" | "recoil") {
            5
        } else {
            count
        };
        let aim = match clip {
            "reach" => [45., 86.],
            "catch" => [55., 14.],
            _ => [48., 44.],
        };
        let mut sheet =
            RgbaImage::from_pixel(7 * 232, variants as u32 * 174, Rgba([232, 236, 237, 255]));
        for v in 0..variants {
            let mut last = None::<(RgbaImage, [f32; 2], [f32; 2])>;
            let mut peak = 0.;
            for i in 0..n {
                let t = i as f32 / (n - 1) as f32;
                let img = a.frame(clip, t, v, if i == 0 { 1. } else { 1. / 60. }, aim);
                let mut stamp = |j: &RgbaImage, col: i64| {
                    let small = imageops::resize(j, 232, 174, imageops::FilterType::Triangle);
                    if col >= 5 {
                        let blank = RgbaImage::from_pixel(232, 174, Rgba([232, 236, 237, 255]));
                        imageops::replace(&mut sheet, &blank, 232 * col, v as i64 * 174);
                    }
                    imageops::overlay(&mut sheet, &small, 232 * col, v as i64 * 174);
                };
                if i == 0 || i == n / 4 || i == n / 2 || i == 3 * n / 4 || i + 1 == n {
                    stamp(&img, (t * 4.).round() as i64);
                }
                let mut diff = [0.; 3];
                if let Some((old, m, paw)) = &last {
                    let mut area = 0;
                    let mut delta = 0;
                    for (left, right) in old.pixels().zip(img.pixels()) {
                        area += usize::from(right[3] > 120);
                        delta += usize::from((left[3] > 120) != (right[3] > 120));
                    }
                    if area < 500 {
                        return Err(format!("{} {clip} {v} #{i}", p.id));
                    }
                    diff = [
                        100. * delta as f32 / area as f32,
                        (a.muzzle[0] - m[0]).hypot(a.muzzle[1] - m[1]),
                        (a.paw[0] - paw[0]).hypot(a.paw[1] - paw[1]),
                    ];
                    if diff[0] > peak {
                        peak = diff[0];
                        stamp(old, 5);
                        stamp(&img, 6);
                    }
                }
                let low = a.pads.iter().map(|p| p[1]).fold(f32::INFINITY, f32::min);
                writeln!(
                    log,
                    "{clip},{v},{i},{n},{:.2},{:.2},{:.2},{low:.2}",
                    diff[0], diff[1], diff[2]
                )
                .map_err(|e| e.to_string())?;
                last = Some((img, a.muzzle, a.paw));
            }
        }
        sheet
            .save(dir.join(format!("{}-{clip}.png", p.id)))
            .map_err(|e| e.to_string())?;
    }
    log.flush().map_err(|e| e.to_string())
}
