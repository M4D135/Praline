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
