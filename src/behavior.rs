// Long, reproducible tests run explicitly with --ignored. Never load a live cat.
use super::*;
use crate::{
    art::{self, Actor, Profile},
    brain::Act,
};
use std::path::Path;
const ROOT: &str = ".build/data";
fn profiles() -> Vec<Profile> {
    art::catalog(Path::new(ROOT)).unwrap()
}
fn cat(p: &Profile, seed: u64) -> Cat {
    let mut c = Cat::default();
    c.restore(seed, [p.activity, p.affection, p.play]);
    c
}
fn start(c: Cat, size: f32) -> Life {
    Life::new(
        c,
        Settings {
            size,
            ..Default::default()
        },
        Rect::new(0., 35., 1710., 989.),
    )
}

#[test]
#[ignore = "90 profils, 5 jours, données de studio"]
fn days() {
    fastrand::seed(5100);
    let list = profiles();
    let mut events = std::collections::BTreeMap::new();
    let (mut decisions, mut learned, mut steps, mut frames, mut reloads, mut delayed) =
        (0, 0, 0, 0, 0, 0);
    for (i, p) in list.iter().enumerate() {
        let mut c = cat(p, i as u64 + 41);
        for day in 0..5 {
            let n = (i + day) % 3;
            let hz = [30, 60, 120][n];
            let mut l = start(c, [1., 1.6, 2.25][(i + 2 * day) % 3]);
            let mut last = "";
            let mut first_perch = false;
            let mut groom = -40.;
            for frame in 0..600 * hz {
                let sec = frame / hz;
                if frame % (hz / 2) == 0 {
                    let mut edges = vec![
                        Edge {
                            x: 250.,
                            end: 1340.,
                            y: 838.,
                        },
                        Edge {
                            x: 870.,
                            end: 1460.,
                            y: 660.,
                        },
                        Edge {
                            x: 590.,
                            end: 1060.,
                            y: 521.,
                        },
                    ];
                    if sec % 89 >= 61 {
                        edges.remove(0);
                    }
                    if sec % 89 >= 79 {
                        edges.clear();
                    }
                    l.scan(l.area, edges);
                }
                if frame % hz == 0 {
                    match sec {
                        23 => l.offer("food", p.body == "Roux"),
                        52 => l.offer("water", p.body == "Roux"),
                        245 => l.offer("mint", p.body == "Roux"),
                        390 => l.call_from_panel(Rect::new(320., 200., 484., 602.)),
                        _ => (),
                    }
                }
                if frame % (hz * 85) == hz * 36 && !l.airborne() {
                    let hand = [l.x + 30. * l.cfg.size * l.dir, l.y - 52. * l.cfg.size];
                    l.touch(Some(hand), true, [32., 56.]);
                    l.touch(None, false, [0.; 2]);
                }
                l.update(1. / hz as f32);
                frames += 1;
                if !l.airborne() {
                    assert!(
                        (l.y - l.ground.y).abs() < 0.1 && l.ground.supports(l.x, 0.),
                        "{} {day} {frame} {} {} {} {:?}",
                        p.id,
                        l.active.clip,
                        l.x,
                        l.y,
                        l.ground
                    );
                    assert!(l.ground == l.floor || l.edges.contains(&l.ground));
                }
                if l.active.clip != last {
                    last = l.active.clip;
                    *events.entry(last).or_insert(0_u64) += 1;
                    if last == "groom" {
                        assert!(l.tick - groom >= 27.99);
                        groom = l.tick;
                    }
                }
                if l.ground != l.floor && !first_perch {
                    first_perch = true;
                    if sec > 22 {
                        delayed += 1;
                    }
                }
            }
            assert!(first_perch, "{} jour {day}", p.id);
            let b = &l.cat.needs.memory;
            assert!(b.context.iter().all(|v| v.is_finite() && v.abs() <= 1.));
            assert!(b.records.len() <= 1024 && b.steps >= b.count);
            // Fast-forward a night off exactly as a regular restore does.
            l.cat.date = crate::brain::now() - 23. * 3600.;
            let bytes = serde_json::to_vec(&l.cat).unwrap();
            c = serde_json::from_slice(&bytes).unwrap();
            c.restore(999, [p.activity, p.affection, p.play]);
            let r = &c.needs.memory;
            assert_eq!(r.count, b.count);
            assert_eq!(r.steps, b.steps);
            assert_eq!(r.weights, b.weights);
            assert_eq!(r.traits, b.traits);
            assert_eq!(r.output, b.output);
            assert_eq!(r.recurrent, b.recurrent);
            assert_eq!(r.input, b.input);
            assert_eq!(r.embeddings, b.embeddings);
            reloads += 1;
        }
        let b = c.needs.memory;
        decisions += b.decisions;
        learned += b.count;
        steps += b.steps;
    }
    println!("{} profils × 5 jours × 10 min actifs, 30/60/120 Hz, trois tailles, {frames} images simulées, {reloads} rechargements, {delayed} premiers sauts après 22 s",list.len());
    println!(
        "{decisions} décisions, {learned} observations, {steps} mises à jour. Séquences {events:?}"
    );
}
#[test]
#[ignore = "catalogue entier"]
fn touch_and_memory() {
    fastrand::seed(5101);
    let mut strokes = 0;
    let mut relaxed = 0;
    let mut warns = 0;
    let mut before = 0;
    let mut after = 0;
    let mut reverse = 0;
    for (i, p) in profiles().iter().enumerate() {
        let mut l = start(cat(p, 41 + i as u64), 1.6);
        for _ in 0..30 {
            l.tick += 4.;
            l.cat.tick(4., 0., false);
            l.pet("head", 28., 0);
            strokes += 1;
            assert!(!matches!(
                l.active.clip,
                "swat" | "reach" | "catch" | "recoil"
            ));
            relaxed += usize::from(l.cat.needs.memory.decision == Some(Cuddle));
        }
        let mut a = cat(p, 41 + i as u64);
        let mut counter = a.clone();
        let decision = |c: &mut Cat| c.choose("laser", 0., 0.58, &[Play, Look]) == Act::Play;
        before += usize::from(decision(&mut a));
        for _ in 0..20 {
            decision(&mut a);
            a.needs.memory.learn(0.82);
            decision(&mut counter);
            counter.needs.memory.learn(-0.82);
        }
        after += usize::from(decision(&mut a));
        reverse += usize::from(decision(&mut counter));
        for _ in 0..7 {
            l.tick += 1.3;
            l.cat.tick(1.3, 0., false);
            l.pet("tail", 300., 3);
            if l.active.clip == "recoil" {
                warns += 1;
                break;
            }
        }
    }
    println!("{strokes} caresses douces, {relaxed} acceptées, aucune griffe. {warns} profils protestent après insistance sur la queue.");
    println!("Choix de jouer au laser avant {before}, après retours positifs {after}, après retours négatifs {reverse}");
    assert!(after > before && before > reverse);
}
#[cfg(target_os = "macos")]
#[test]
#[ignore = "rendu FERRO Metal"]
fn moving_pointer() {
    fastrand::seed(5102);
    let lib = Path::new(".build/target/release/libpraline_ferro.dylib");
    for p in profiles().iter().take(2) {
        let mut actor = Actor::load(Path::new(ROOT), lib, p).unwrap();
        let mut player = cat(p, 119);
        let mut outcomes = [(0, 0); 3];
        for i in 0..54 {
            let n = i % 3;
            let size = [1., 1.6, 2.25][(i / 3) % 3];
            let hz = [30, 60, 120][(i / 9) % 3];
            let mut l = start(player, size);
            l.dir = if i % 2 == 0 { 1. } else { -1. };
            let tx = l.x + size * l.dir * 47.;
            let ty = l.y - size * [12., 40., 83.][n];
            let old = l.cat.needs.memory.attempts;
            let hit = l.cat.needs.memory.contacts;
            l.pursue([tx, ty], true);
            let dt = 1. / hz as f32;
            for k in 0..(hz * 4) {
                let t = k as f32 * dt;
                let point = [
                    tx + size * 5. * (4.5 * t).sin(),
                    ty + size * 3. * (3.2 * t).sin(),
                ];
                l.pointer(point, false, dt);
                l.update(dt);
                let (clip, phase) = l.pose();
                l.aim = l.aim_now();
                actor.frame(clip, phase, l.variant, dt, l.aim);
                l.contact(actor.paw, actor.sweep);
                if l.cat.needs.memory.attempts != old || l.cat.needs.memory.pending.is_none() {
                    break;
                }
            }
            let b = &l.cat.needs.memory;
            outcomes[n].0 += b.contacts - hit;
            outcomes[n].1 += b.attempts - old;
            player = l.cat;
            player.tick(6., 0., false);
        }
        println!(
            "{} · cible mobile, 18 appels par hauteur (contacts, essais) {outcomes:?}",
            p.id
        );
        for (hits, tries) in outcomes {
            assert!(tries >= 14 && hits * 4 >= tries * 3);
        }
    }
}

#[test]
fn disk_recovery_preserves_last_valid_profile() {
    let dir = std::env::temp_dir().join(format!(
        "praline-test-{}-{}",
        std::process::id(),
        fastrand::u64(..)
    ));
    std::fs::create_dir(&dir).unwrap();
    let file = dir.join("Test.json");
    let mut c = Cat::default();
    c.restore(31, [1.; 3]);
    c.choose("laser", 1., 0.9, &[Play]);
    c.needs.memory.learn(0.82);
    c.needs.memory.stroke_result(0, 1, true);
    crate::save(&file, &c).unwrap();
    let other = crate::read_cat(&file).unwrap().unwrap();
    assert_eq!(other.needs.memory.output, c.needs.memory.output);
    c.choose("head", 1., 1., &[Cuddle]);
    c.needs.memory.learn(0.7);
    crate::save(&file, &c).unwrap();
    assert_eq!(
        crate::read_cat(&file).unwrap().unwrap().needs.memory.count,
        2
    );
    std::fs::write(&file, b"{broken").unwrap();
    let previous = crate::read_cat(&file).unwrap().unwrap();
    assert_eq!(previous.needs.memory.count, 1);
    assert_eq!(previous.needs.memory.techniques[0][1].contacts, 1);
    assert_eq!(previous.needs.memory.output, other.needs.memory.output);
    assert!(std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .any(|e| std::fs::read(e.path()).unwrap() == b"{broken"));
    crate::save(&file, &previous).unwrap();
    assert_eq!(
        crate::read_cat(&file).unwrap().unwrap().needs.memory.count,
        1
    );
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
#[ignore = "historique long et inversion de préférence"]
fn retention() {
    fastrand::seed(5103);
    let list = profiles();
    let mut retained = 0;
    let mut changed = 0;
    for (i, p) in list.iter().take(12).enumerate() {
        let mut c = cat(p, 38 + i as u64);
        for _ in 0..18 {
            c.choose("laser", 0., 0.6, &[Play, Look]);
            c.needs.memory.learn(-0.83);
        }
        let affinity = c.needs.memory.affinity("laser");
        for j in 0..1200 {
            let (cue, act, reward) = [
                ("head", Cuddle, 0.68),
                ("edge", Explore, 0.25),
                ("tail", Leave, -0.17),
                ("rest", Sleep, 0.45),
                ("water", Drink, 0.87),
            ][j % 5];
            c.choose(cue, 0.6, 0.82, &[act]);
            c.needs.memory.learn(reward);
            if j % 17 == 0 {
                c.needs.memory.consolidate();
            }
            if j % 100 == 99 {
                c = serde_json::from_slice(&serde_json::to_vec(&c).unwrap()).unwrap();
                c.restore(550, [1.; 3]);
            }
        }
        assert_eq!(c.needs.memory.count, 1218);
        assert_eq!(c.needs.memory.records.len(), 1024);
        assert!(c
            .needs
            .memory
            .records
            .iter()
            .all(|q| q.cue != "laser" && q.error.is_finite()));
        assert_eq!(c.needs.memory.affinity("laser"), affinity);
        retained += usize::from(c.choose("laser", 0., 0.6, &[Play, Look]) == Look);
        for _ in 0..24 {
            c.choose("laser", 0., 0.6, &[Play, Look]);
            c.needs.memory.learn(0.83);
        }
        changed += usize::from(c.choose("laser", 0., 0.6, &[Play, Look]) == Play);
        assert!(c.needs.memory.affinity("laser") > 0.6);
    }
    println!("Sur 12 profils, 12 affinités conservées après 1 200 autres expériences et 12 rechargements, {retained} observent, {changed} jouent après inversion des récompenses.");
    assert!(retained >= 8 && changed >= 8);
}

fn fall_test(size: f32) -> Life {
    let mut c = Cat::default();
    c.restore(31, [1.; 3]);
    start(c, size)
}
fn land(l: &mut Life) {
    for _ in 0..180 {
        l.update(1. / 60.);
        if l.active.clip == "land" {
            return;
        }
    }
    panic!("pas de réception");
}
#[test]
fn fall_feeling_is_persistent_but_fades() {
    for s in [1., 1.6, 2.25] {
        let mut l = fall_test(s);
        let trust = l.cat.trust;
        l.lift();
        l.y -= 320. * s;
        l.drop();
        assert_eq!(l.cat.trust, trust);
        land(&mut l);
        assert!(l.cat.trust < trust);
        let c = &l.cat;
        assert!(c.affect.wary() > 0.6);
        assert_eq!(c.needs.memory.last.as_deref(), Some("fall"));
        assert_eq!(c.needs.memory.count, 1);
        let mut c: Cat = serde_json::from_slice(&serde_json::to_vec(c).unwrap()).unwrap();
        c.restore(14, [1.; 3]);
        assert!(c.affect.wary() > 0.6);
        let mut reloaded = start(c, s);
        reloaded.pet("head", 0., 0);
        assert_eq!(reloaded.cat.needs.memory.decision, Some(Leave));
        reloaded.cat.tick(300., 0., false);
        assert!(reloaded.cat.affect.wary() < 0.02);
        assert!(reloaded.cat.needs.memory.affinity("fall") < 0.);
        reloaded.tick += 300.;
        reloaded.pet("head", 0., 0);
        assert_eq!(reloaded.cat.needs.memory.decision, Some(Cuddle));
    }
}
#[test]
fn accident_is_judged_on_actual_distance_not_release_position() {
    let mut l = fall_test(1.6);
    l.lift();
    l.y -= 600.;
    l.drop();
    let e = Edge {
        x: 450.,
        end: 1300.,
        y: l.y + 42.,
    };
    l.scan(l.area, vec![e]);
    land(&mut l);
    assert_eq!(l.ground, e);
    assert_eq!(l.cat.affect.wary(), 0.);
    assert_eq!(l.cat.needs.memory.count, 0);
    l.tick += 2.;
    l.scan(l.area, vec![]);
    land(&mut l);
    assert_eq!(l.ground, l.floor);
    assert_eq!(l.cat.needs.memory.last.as_deref(), Some("lost"));
    assert!(l.cat.affect.wary() > 0.6);
    for _ in 0..130 {
        l.update(1. / 60.);
    }
    assert_eq!(l.cat.needs.memory.count, 1);
}
#[test]
fn planned_descent_and_locking_the_session_do_not_lower_trust() {
    let mut l = fall_test(1.);
    let e = Edge {
        x: 250.,
        end: 1320.,
        y: 390.,
    };
    l.scan(l.area, vec![e]);
    l.ground = e;
    l.y = e.y;
    l.jump(l.floor);
    l.next();
    land(&mut l);
    l.lift();
    l.y -= 550.;
    l.put_down();
    land(&mut l);
    assert_eq!(l.cat.affect.wary(), 0.);
    assert_eq!(l.cat.needs.memory.count, 0);
}

#[test]
fn catnip_sequence_lands_and_relaxes() {
    fastrand::seed(8042);
    for hz in [30, 60, 120] {
        let mut l = start(
            {
                let mut c = Cat::default();
                c.restore(561, [1.; 3]);
                c
            },
            1.,
        );
        let mut recent = vec![];
        for i in 0..15 {
            let s = [1., 1.6, 2.25][i % 3];
            l.cfg.size = s;
            let edge = if i % 4 == 0 {
                Edge {
                    x: 107.,
                    end: 1507.,
                    y: l.area.y + 103. * s,
                }
            } else {
                l.floor
            };
            let edges = if edge == l.floor { vec![] } else { vec![edge] };
            l.ground = edge;
            l.x = if i % 2 == 0 {
                edge.x + 70. * s
            } else {
                edge.end - 70. * s
            };
            l.y = edge.y;
            l.cat.needs.cooldown = 0.;
            l.cat.stimulation = 0.8;
            let count = l.cat.needs.memory.count;
            l.offer("mint", i % 2 == 0);
            let mut moves = std::collections::BTreeSet::new();
            assert!(l.has_mint());
            assert!(!recent.iter().rev().take(2).any(|&v| v == l.mint_style));
            recent.push(l.mint_style);
            for frame in 0..hz * 17 {
                if frame % (hz / 2) == 0 {
                    l.scan(l.area, edges.clone());
                }
                moves.insert(l.active.clip);
                assert!(edge.supports(l.x, 12. * s));
                assert!(l.y >= l.area.y + 91. * s);
                l.update(1. / hz as f32);
                if !l.has_mint() {
                    break;
                }
            }
            assert!(moves.is_superset(&["wriggle", "nose", "rub", "sprint"].into_iter().collect()));
            assert_eq!(moves.contains("bound"), edge == l.floor);
            assert_eq!(l.cat.needs.memory.count, count + 1);
            assert_eq!(l.cat.needs.memory.last.as_deref(), Some("mint"));
            assert!(l.cat.needs.cooldown > 89.);
            assert_eq!(l.cat.stimulation, 0.);
            assert_eq!(l.active.clip, "settle");
            assert_eq!(l.y, edge.y);
            l.offer("mint", true);
            assert!(l.food.is_none());
            for _ in 0..hz * 2 {
                l.update(1. / hz as f32);
            }
            assert_eq!(l.active.clip, "loaf");
        }
        recent.sort();
        recent.dedup();
        assert_eq!(recent.len(), 5);
    }
}

#[test]
fn independent_characters_remember_their_own_experience() {
    let old: Settings = serde_json::from_str(r#"{"id":"Roux","size":1.6}"#).unwrap();
    assert!(!old.female);
    let mut a = Cat::default();
    let mut b = Cat::default();
    a.restore_profile(91, [1.; 3], false);
    b.restore_profile(91, [1.; 3], true);
    assert_ne!(a.needs.memory.traits, b.needs.memory.traits);
    assert_ne!(
        crate::cat_file(&old.id, true),
        crate::cat_file(&old.id, false)
    );
    a.choose("head", 0.9, 1., &[Cuddle]);
    a.learn(0.7);
    for (mut c, female, expected) in [(a, false, 1), (b, true, 0)] {
        let traits = c.needs.memory.traits;
        c = serde_json::from_slice(&serde_json::to_vec(&c).unwrap()).unwrap();
        c.restore_profile(52, [1.; 3], female);
        assert_eq!(c.needs.memory.count, expected);
        assert_eq!(c.needs.memory.traits, traits);
    }
}
#[test]
fn mint_roots_align_with_floor_at_every_size() {
    let mut src = image::RgbaImage::new(162, 162);
    for y in 35..80 {
        for x in 18..139 {
            src.put_pixel(x, y, image::Rgba([33, 136, 35, 255]));
        }
    }
    let plant = crate::catnip(&src);
    let mut l = start(Cat::default(), 1.);
    let base = plant
        .enumerate_pixels()
        .filter(|(_, _, p)| p[1] > 100 && p[3] > 160)
        .map(|(_, y, _)| y)
        .max()
        .unwrap();
    for size in [1., 1.6, 2.25] {
        l.cfg.size = size;
        for clip in ["nose", "rub", "catch", "sprint", "wriggle"] {
            l.active.clip = clip;
            l.phase = 0.5;
            let r = crate::mint_rect(&l, 275., 832.);
            assert!((r.y + r.h * (base as f32 / plant.height() as f32) - 832.).abs() < 0.5);
        }
    }
}

// Exercise the actual pose solver, without GPU readback or a desktop. Compare
// muzzle trajectories rounded to screen points at three instants, keeping
// the hand at exactly the same spot. This is not a count of authored clips.
#[test]
#[ignore = "deux millions de caresses, squelettes du studio"]
fn repeated_strokes() {
    use crate::limbs::{self, Accent};
    use glam::{Mat4, Vec3};
    let mut rng = fastrand::Rng::with_seed(4402);
    fastrand::seed(4402);
    let clips: std::collections::BTreeMap<String, [usize; 3]> =
        serde_json::from_slice(&std::fs::read(Path::new(ROOT).join("motion.json")).unwrap())
            .unwrap();
    let [start, len, _] = clips["idle"];
    for (name, short) in [("Roux", true), ("Maine", false)] {
        let bytes = std::fs::read(Path::new(ROOT).join(format!("{name}.skel"))).unwrap();
        let pose = |i: usize| {
            let at = 4 * 928 * (start + i);
            std::array::from_fn::<_, 928, _>(|k| {
                f32::from_le_bytes(bytes[at + 4 * k..][..4].try_into().unwrap())
            })
        };

        let samples =
            [0.25, 0.46, 0.74].map(|t| (t, pose((t * (len - 1) as f32).round() as usize)));
        let mut paths = std::collections::HashSet::new();
        let mut worst = 0_f32;
        let mut style = crate::limbs::petting::Memory::default();
        for _ in 0..1_000_000 {
            let variant = style.choose(0, false, 0.74, 0.1);
            let mut accent = Accent::sample(&mut rng, 0.74);
            accent.touch = variant;
            let mut path = [0i16; 6];
            for (i, (t, source)) in samples.iter().enumerate() {
                let mut m = *source;
                let aim = [36., 57.];
                limbs::expression(&mut m, "nuzzle", *t, variant, aim, accent);
                limbs::gait::place(&mut m, short, "nuzzle", *t, 0., accent);
                let (sn, cs) = m[912].sin_cos();
                let (st, ct) = m[913].sin_cos();
                let up = Vec3::new(cs * st, ct, -sn * st);
                let right = Vec3::new(sn, 0., cs);
                let point = |i: usize, v| Mat4::from_cols_slice(&m[16 * i..]).transform_point3(v);
                let muzzle = point(55, limbs::muzzle(short));
                assert!(muzzle.is_finite());
                path[2 * i] = (112. * muzzle.dot(right)).round() as i16;
                path[2 * i + 1] = (112. * muzzle.dot(up)).round() as i16;
                let pads = limbs::gait::pads(short);
                let [far, near] = [pads[2], pads[3]].map(|(i, p)| point(i, p));
                assert!(near.is_finite() && far.is_finite());
                let lift = ((near.dot(up) - m[920]) * 112. - 0.99)
                    .min((far.dot(up) - m[920]) * 112. - 1.77);
                worst = worst.max(lift);
            }
            paths.insert(path);
        }
        println!("{name} · 1 000 000 caresses · {} trajectoires de museau à 1 pt · écart maximal de l’appui {:.3} pt",paths.len(),worst);
        assert!(paths.len() > 1000 && worst < 1.);
    }
}

#[test]
#[cfg(target_os = "macos")]
#[ignore = "Rendu des cinq toilettes avec FERRO"]
fn grooming() {
    fastrand::seed(405);
    let lib = Path::new(".build/target/release/libpraline_ferro.dylib");
    for p in profiles().iter().take(2) {
        let mut a = Actor::load(Path::new(ROOT), lib, p).unwrap();
        for v in 0..5 {
            let mut gap = f32::INFINITY;
            let mut toe = 0_f32;
            let mut floating = 0_f32;
            for step in 0..=50 {
                let t = step as f32 / 50.;
                a.frame("groom", t, v, 0.1, [36., 57.]);
                if (0.32..0.42).contains(&t) {
                    gap = gap.min((a.paw[0] - a.muzzle[0]).hypot(a.paw[1] - a.muzzle[1]));
                }
                if (0.32..0.74).contains(&t) {
                    toe = toe.max(a.pads[1][1]);
                    floating = floating.max(a.pads[2][1].abs());
                }
                if (0.32..0.74).contains(&t) && v >= 2 {
                    assert!(a.pads[3][1].abs() < 3., "appui avant {:?}", a.pads);
                }
            }
            assert!(floating < 3.);
            if v < 2 {
                assert!(gap < 5., "museau trop loin de la patte ({gap})");
            }
            assert_eq!(toe > 38., v == 4);
            eprintln!(
                "{} {v} écart {gap:.2}, talon {toe:.2}, appui {floating:.2}",
                p.id
            );
        }
    }
}

#[test]
#[cfg(target_os = "macos")]
#[ignore = "Rendu des franchissements de fenêtre, deux angles"]
fn window_perch() {
    use image::{imageops, Rgba, RgbaImage};
    use std::io::Write;
    let lib = Path::new(".build/target/release/libpraline_ferro.dylib");
    let dir = Path::new("work/poses");
    std::fs::create_dir_all(dir).unwrap();
    let mut pipe = std::env::var_os("PRALINE_REEL")
        .map(|path| std::fs::OpenOptions::new().write(true).open(path).unwrap());
    fastrand::seed(567);
    for p in profiles().iter().take(2) {
        let mut actor = Actor::load(Path::new(ROOT), lib, p).unwrap();
        for behind in [true, false] {
            let area = Rect::new(0., 0., 384., 448.);
            let mut l = Life::new(
                cat(p, 126),
                Settings {
                    size: 1.55,
                    ..Default::default()
                },
                area,
            );
            let win = Rect::new(40., 207., 310., if behind { 118. } else { 262. });
            let goal = win.ledge();
            l.depth.windows.push(win);
            l.scan(area, vec![goal]);
            l.x = 125.;
            l.dir = 1.;
            l.wait("idle", 0.30);
            l.wait("launch", 0.56);
            l.push("jump", 0.73, 216., goal);
            l.wait("land", 0.57);
            l.wait("idle", 1.3);
            l.next();
            let bg = RgbaImage::from_fn(768, 896, |x, y| {
                let mut color = [220, 230, 246, 255];
                if win.contains(x as f32 / 2., y as f32 / 2.) {
                    color = if y < 461 {
                        [46, 76, 144, 255]
                    } else {
                        [250, 251, 255, 255]
                    };
                    for cx in [110., 132., 154.] {
                        if (x as f32 - cx).hypot(y as f32 - 437.) < 5. {
                            color = [170, 209, 255, 255]
                        }
                    }
                }
                Rgba(color)
            });
            let mut sheet = RgbaImage::new(6 * 192, 4 * 224);
            let mut count = 0;
            for i in 0..162 {
                l.update(1. / 60.);
                let (img, r) = crate::pose(&mut l, &mut actor, 1. / 60., [0.; 2]);
                let mut out = bg.clone();
                let mut im = imageops::resize(
                    &img,
                    (r.w * 2.) as u32,
                    (r.h * 2.) as u32,
                    imageops::FilterType::Triangle,
                );
                for px in im.pixels_mut() {
                    if px[3] > 0 {
                        for k in 0..3 {
                            px[k] = (px[k] as u16 * 255 / px[3] as u16).min(255) as u8;
                        }
                    }
                }
                imageops::overlay(
                    &mut out,
                    &im,
                    (r.x * 2.).round() as i64,
                    (r.y * 2.).round() as i64,
                );
                if let Some(ref mut w) = pipe {
                    w.write_all(out.as_raw()).unwrap();
                }
                if l.active.clip == "jump" {
                    assert_eq!(l.depth.climb.unwrap().behind, behind);
                    count += 1;
                }
                if i % 5 == 0 && (10..130).contains(&i) {
                    let pos = (i - 10) / 5;
                    imageops::replace(
                        &mut sheet,
                        &imageops::resize(&out, 192, 224, imageops::FilterType::Triangle),
                        pos % 6 * 192,
                        pos / 6 * 224,
                    );
                }
            }
            assert!(count >= 40);
            assert_eq!(l.ground, goal);
            sheet
                .save(dir.join(format!(
                    "{}-{}.png",
                    p.id,
                    if behind { "face" } else { "dos" }
                )))
                .unwrap();
        }
    }
}

#[test]
#[cfg(target_os = "macos")]
#[ignore = "Silhouettes extrêmes et appuis FERRO"]
fn body_condition() {
    use image::{imageops, Rgba, RgbaImage};
    let lib = Path::new(".build/target/release/libpraline_ferro.dylib");
    let mut sheet = RgbaImage::from_pixel(3 * 480, 4 * 324, Rgba([232, 236, 237, 255]));
    for (row, p) in profiles().iter().take(2).enumerate() {
        let mut a = Actor::load(Path::new(ROOT), lib, p).unwrap();
        for (i, (clip, t)) in [("idle", 0.5), ("turn", 0.5)].into_iter().enumerate() {
            let mut last = 0;
            for (j, mass) in [-1., 0., 1.].into_iter().enumerate() {
                a.character(false, 0.6, mass);
                let im = a.frame(clip, t, 0, 1., [36., 57.]);
                let area = im.pixels().filter(|p| p[3] > 140).count();
                eprintln!("{} {clip} {mass} {area} {:?}", p.id, a.pads);
                assert!(area > last);
                last = area;
                let small = imageops::resize(&im, 480, 360, imageops::FilterType::Triangle);
                imageops::overlay(
                    &mut sheet,
                    &small,
                    480 * j as i64,
                    (2 * row + i) as i64 * 324 - 15,
                );
            }
        }
    }
    std::fs::create_dir_all("work/poses").unwrap();
    sheet.save("work/poses/Corpulence.png").unwrap();
}

#[test]
#[cfg(target_os = "macos")]
#[ignore = "Vérifie le repli des deux pattes contre la joue sur les deux bases"]
fn embrace() {
    use image::{imageops, Rgba, RgbaImage};
    let lib = Path::new(".build/target/release/libpraline_ferro.dylib");
    let mut sheet = RgbaImage::from_pixel(5 * 336, 4 * 200, Rgba([232, 236, 237, 255]));
    for (row, p) in profiles().iter().take(2).enumerate() {
        let mut actor = Actor::load(Path::new(ROOT), lib, p).unwrap();
        actor.character(false, 0.84, 0.);
        for v in 0..5 {
            let mut closest = 100f32;
            for k in 0..=20 {
                let t = k as f32 / 20.;
                let frame = actor.frame("embrace", t, v, if k == 0 { 1. } else { 0.2 }, [32., 58.]);
                let d = (actor.muzzle[0] - actor.paw[0]).hypot(actor.muzzle[1] - actor.paw[1]);
                assert!(d.is_finite() && frame.pixels().any(|p| p[3] > 160));
                if (10..=13).contains(&k) {
                    closest = closest.min(d);
                }
                if v == 0 && k % 2 == 1 {
                    let thumb = imageops::resize(&frame, 336, 252, imageops::FilterType::Triangle);
                    imageops::overlay(
                        &mut sheet,
                        &thumb,
                        (k / 2 % 5) * 336,
                        (row as i64 * 2 + k / 10) * 200 - 45,
                    );
                }
            }
            eprintln!("{} câlin {v} patte à {closest:.1} pt du museau", p.id);
            assert!(closest < 15.);
        }
    }
    std::fs::create_dir_all("work/poses").unwrap();
    sheet.save("work/poses/Calin.png").unwrap();
}

#[test]
#[cfg(target_os = "macos")]
#[ignore = "Inspection image par image des appuis et des profils"]
fn gait_sheet() {
    use image::{imageops, Rgba, RgbaImage};
    let lib = Path::new(".build/target/release/libpraline_ferro.dylib");
    let cats = profiles();
    let dir = Path::new("work/all");
    std::fs::create_dir_all(dir).unwrap();
    let mut sheet = RgbaImage::from_pixel(5 * 296, 6 * 156, Rgba([232, 236, 237, 255]));
    for (row, id) in ["BEN", "Roux", "Maine", "SIA", "PER", "BSH"]
        .iter()
        .enumerate()
    {
        let p = cats.iter().find(|p| p.id == *id).unwrap();
        let mut a = Actor::load(Path::new(ROOT), lib, p).unwrap();
        a.character(row < 2 || row == 4, 0.6, 0.);
        for (i, (c, t)) in [
            ("idle", 0.4),
            ("turn", 0.32),
            ("look", 0.55),
            ("groom", 0.19),
            ("walk", 0.45),
        ]
        .into_iter()
        .enumerate()
        {
            let im = a.frame(c, t, 0, 1., [48., 55.]);
            if row < 3 {
                im.save(dir.join(format!("{id}-{c}.png"))).unwrap();
            }
            let thumb = imageops::resize(&im, 296, 222, imageops::FilterType::Triangle);
            imageops::overlay(
                &mut sheet,
                &thumb,
                (i * 296) as i64,
                (row * 156) as i64 - 56,
            );
        }
        if row > 2 {
            continue;
        }
        let mut cycles = RgbaImage::from_pixel(5 * 296, 6 * 156, Rgba([234, 236, 237, 255]));
        for (j, c) in ["walk", "stalk", "run"].into_iter().enumerate() {
            a.stride = 0.;
            for k in 0..=50 {
                let t = k as f32 / 50.;
                let im = a.frame(c, t, 0, if k == 0 { 1. } else { 0.012 }, [44., 40.]);

                if row == 1 && std::env::var_os("PRALINE_PHASES").is_some() {
                    im.save(dir.join(format!("Roux-{c}-{k:02}.png"))).unwrap();
                }
                if k % 5 == 0 && k < 50 {
                    let thumb = imageops::resize(&im, 296, 222, imageops::FilterType::Triangle);
                    imageops::overlay(
                        &mut cycles,
                        &thumb,
                        (k / 5 % 5 * 296) as i64,
                        ((j * 2 + k / 25) * 156) as i64 - 56,
                    );
                }
            }
        }
        cycles.save(dir.join(format!("{id}.png"))).unwrap();
    }
    sheet.save(dir.join("Posture.png")).unwrap();
}

#[test]
#[cfg(target_os = "macos")]
#[ignore = "Contrôle des 4 appuis projetés sur tous les profils FERRO"]
fn gait_contacts() {
    let lib = Path::new(".build/target/release/libpraline_ferro.dylib");
    let list = profiles();
    let mut worst = 0f32;
    let mut gap = 0f32;
    let mut checks = 0;
    let mut clipped = 0;
    for (n, p) in list.iter().enumerate() {
        let mut a = Actor::load(Path::new(ROOT), lib, p).unwrap();
        a.scale = [1., 1.6, 2.25][n % 3];
        for (c, clip) in ["walk", "stalk", "run", "sprint"].into_iter().enumerate() {
            a.character((n + c) % 2 == 0, 0.64, [-1., 0., 1.][(n + c) % 3]);
            let stride = crate::limbs::gait::stride(71. + (n * 19 % 171) as f32, clip).1;
            a.stride = stride;
            let mut last = [None; 4];
            for k in 0..=24 {
                let t = k as f32 / 24.;
                let im = a.frame(clip, t, 0, if k == 0 { 1. } else { 0.03 }, [46., 41.]);
                assert!(im.pixels().any(|p| p[3] > 160));
                if (0..432).any(|y| im.get_pixel(0, y)[3] > 110 || im.get_pixel(575, y)[3] > 110) {
                    if k == 0 {
                        eprintln!("Bord {} {clip}", p.id);
                    }
                    clipped += 1;
                }
                let mut lowest = f32::INFINITY;
                for (i, [x, y]) in a.pads.into_iter().enumerate() {
                    let touch = if c == 1 {
                        [0.460, -0.040, 0.715, 0.215]
                    } else if c < 2 {
                        [0.520, 0.020, 0.715, 0.215]
                    } else {
                        [0.285, 0.371, 0.006, 0.884]
                    };
                    let u = (t - touch[i]).rem_euclid(1.);
                    let duty = if c >= 2 {
                        if i < 2 {
                            0.210
                        } else {
                            0.236
                        }
                    } else if c == 1 {
                        0.695
                    } else if i < 2 {
                        0.61
                    } else {
                        0.635
                    };
                    if u > duty {
                        last[i] = None;
                        continue;
                    }
                    let world = x + t * stride;
                    let shift = (world - *last[i].get_or_insert(world)).abs();
                    assert!(
                        shift < 0.7,
                        "{} {clip} phase {t} pad {i} slip {shift}",
                        p.id
                    );
                    lowest = lowest.min(y.abs());
                    worst = worst.max(shift);
                    checks += 1;
                }
                if c >= 2 && lowest.is_infinite() {
                    continue;
                }
                gap = gap.max(lowest);
                assert!(lowest < 2.6, "{} {clip} phase {t} ground {lowest}", p.id);
            }
        }
    }
    assert_eq!(clipped, 0);
    eprintln!(
        "{} profils · {} appuis · dérive maximale {:.3} pt · écart maximal au sol {:.3} pt",
        list.len(),
        checks,
        worst,
        gap
    );
}

// Film the actual pose and contact code against fixed floor markers. A pipe
// is optional, so this remains a transition test on machines without FFmpeg.
#[test]
#[cfg(target_os = "macos")]
#[ignore = "Enchaînements au sol à 60 Hz"]
fn gait_reel() {
    use image::{Rgba, RgbaImage};
    use std::io::Write;
    let lib = Path::new(".build/target/release/libpraline_ferro.dylib");
    let list = profiles();
    let mut pipe = std::env::var_os("PRALINE_REEL_PIPE")
        .map(|path| std::fs::OpenOptions::new().write(true).open(path).unwrap());
    let background = RgbaImage::from_fn(1152, 540, |x, y| {
        let k = ((x as f32 - 708.) / 1024.).powi(2) + ((y as f32 - 271.) / 670.).powi(2);
        if y >= 468 {
            if x % 72 <= 1 && y < 481 {
                Rgba([172, 187, 190, 255])
            } else {
                Rgba([86, 111, 125, 255])
            }
        } else {
            Rgba([
                (250. - k * 74.) as u8,
                (245. - k * 45.) as u8,
                (232. - k * 19.) as u8,
                255,
            ])
        }
    });
    for (n, id) in ["Roux", "BEN", "Maine"].into_iter().enumerate() {
        fastrand::seed(513 + n as u64);
        let p = list.iter().find(|p| p.id == id).unwrap();
        let mut a = Actor::load(Path::new(ROOT), lib, p).unwrap();
        let mut l = start(cat(p, 65), 1.);
        l.cfg.female = n == 1;
        l.x = 92.;
        l.cat.trust = 0.87;
        l.cat.affect.levels[1] = 0.84;
        l.cat.affect.levels[0] = 0.35;
        l.wait("idle", 0.48);
        l.walk(234., "walk");
        l.wait("nuzzle", 1.33);
        l.wait("idle", 0.84);
        l.wait("focus", 0.53);
        l.push("stalk", 1.43, 294., l.floor);
        l.push("catch", 0.96, 294., l.floor);
        l.wait("look", 0.79);
        l.wait("turn", 0.59);
        if n == 1 {
            l.push("run", 1.17, 123., l.floor);
        } else {
            l.push("walk", 1.92, 123., l.floor);
        }
        l.wait("idle", 1.18);
        l.next();
        let mut last = "";
        for _ in 0..880 {
            let clip = l.active.clip;
            if last != clip {
                last = clip;
                if clip == "nuzzle" {
                    l.last_pet = l.tick;
                    l.pleasure = 1.3;
                    l.variant = n;
                }
                if clip == "stalk" || clip == "catch" {
                    l.variant = 3;
                }
                if clip == "idle" && l.dir < 0. {
                    l.cat.stimulation = 0.88;
                }
            }
            let t = l.phase;
            let target = matches!(clip, "focus" | "stalk" | "catch");
            l.aim = if target {
                [341. - l.x, 12. + 5. * (t * 4.).sin()]
            } else {
                [37., 55.]
            };
            let (img, r) = crate::pose(&mut l, &mut a, 1. / 60., [0.; 2]);
            assert!(a.pads.iter().flatten().all(|v| v.is_finite()));
            assert!(img.pixels().any(|p| p[3] > 160));
            if let Some(pipe) = pipe.as_mut() {
                let mut canvas = background.clone();
                let left = (r.x * 3.).round() as i32;
                for (x, y, p) in img.enumerate_pixels().filter(|(_, _, p)| p[3] > 0) {
                    if let Some(dst) =
                        canvas.get_pixel_mut_checked((left + x as i32) as u32, y + 72)
                    {
                        for j in 0..3 {
                            dst[j] = p[j]
                                .saturating_add(((255 - p[3] as u16) * dst[j] as u16 / 255) as u8);
                        }
                    }
                }
                if target && (clip != "catch" || t < 0.58) {
                    let cy = (467. - 3. * l.aim[1]) as i32;
                    for x in 1011i32..1036 {
                        for y in cy - 12..=cy + 12 {
                            let d = (x - 1023).pow(2) + (y - cy).pow(2);
                            if d < 33 {
                                canvas.put_pixel(x as u32, y as u32, Rgba([245, 35, 63, 255]));
                            }
                        }
                    }
                }
                pipe.write_all(canvas.as_raw()).unwrap();
            }
            if l.queue.is_empty() && l.phase > 0.97 {
                break;
            }
            l.update(1. / 60.);
        }
        assert_eq!(l.dir, -1.);
        assert!((l.x - 123.).abs() < 0.1);
    }
}

#[test]
#[cfg(target_os = "macos")]
#[ignore = "Raccords et appuis FERRO pendant la préparation et la réception"]
fn jump_support() {
    let lib = Path::new(".build/target/release/libpraline_ferro.dylib");
    for profile in profiles().iter().take(2) {
        let mut actor = Actor::load(Path::new(ROOT), lib, profile).unwrap();
        for angle in [0., 1.19, -1.19] {
            actor.angle = angle;
            let mut last = None::<[f32; 2]>;
            for (clip, frames) in [("launch", 30), ("jump", 36), ("land", 24)] {
                let mut gap = 0f32;
                let mut step = 0f32;
                for k in 0..=frames {
                    let t = k as f32 / frames as f32;
                    let dt = if k == 0 && clip == "launch" {
                        1.
                    } else {
                        1. / 60.
                    };
                    actor.frame(clip, t, 0, dt, [46., 48.]);
                    if let Some([x, y]) = last {
                        if k == 0 {
                            step = (actor.paw[0] - x).hypot(actor.paw[1] - y);
                        }
                    }
                    last = Some(actor.paw);
                    if clip == "launch" || (clip == "land" && k > 4) {
                        let start = if clip == "land" { 2 } else { 0 };
                        let pad = actor.pads[start][1]
                            .abs()
                            .min(actor.pads[start + 1][1].abs());
                        gap = gap.max(pad);
                    }
                }
                eprintln!(
                    "{} {clip} angle {angle} · appui {gap:.2} pt · raccord {step:.2} pt",
                    profile.id
                );
                assert!(step < 5. && gap < 3.);
            }
        }
    }
}

#[test]
#[cfg(target_os = "macos")]
#[ignore = "Raccords interrompus et départ du saut sur les deux familles FERRO"]
fn pose_interruptions() {
    let lib = Path::new(".build/target/release/libpraline_ferro.dylib");
    fastrand::seed(5678);
    for p in profiles().iter().take(2) {
        let mut a = Actor::load(Path::new(ROOT), lib, p).unwrap();
        let mut last = None::<[[f32; 2]; 3]>;
        let mut launch = 0_f32;
        let mut seam = 0_f32;
        for (clip, frames, stop) in [
            ("idle", 20, 20),
            ("focus", 22, 22),
            ("reach", 53, 53),
            ("launch", 32, 32),
            ("jump", 40, 40),
            ("land", 23, 23),
            ("arch", 75, 29),
            ("nuzzle", 60, 12),
            ("catch", 58, 16),
            ("groom", 180, 38),
            ("loaf", 45, 45),
            ("sleep", 42, 42),
            ("look", 46, 46),
        ] {
            for i in 0..stop {
                let t = i as f32 / (frames - 1) as f32;
                let image = a.frame(clip, t, 0, 1. / 60., [45., 82.]);
                assert!(image.pixels().any(|pixel| pixel[3] > 160));
                let now = [a.paw, a.muzzle, a.grip];
                if let Some(before) = last {
                    for (j, ([x, y], [a, b])) in now.into_iter().zip(before).enumerate() {
                        let d = (x - a).hypot(y - b);
                        assert!(d.is_finite());
                        if i == 0 {
                            seam = seam.max(d);
                            assert!(d < 4., "{} {clip} point {j} déplacé de {d}", p.id);
                        }
                        if j == 0 && clip == "launch" {
                            launch = launch.max(d);
                        }
                    }
                }
                last = Some(now);
            }
        }
        eprintln!("{} raccord max {seam:.2}, impulsion max {launch:.2}", p.id);
        assert!(launch < 8.);
    }
}
