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
                Some(("food", l.x + if p.body == "Roux" { 44. } else { 36. }, l.y))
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
