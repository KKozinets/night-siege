//! Упавшего товарища можно поднять за минуту.
use sim::*;
use world::{V3, cell, math};

const DT: f32 = 0.05;

fn two() -> Game {
    let mut g = Game::new(5);
    g.horde.bodies.clear();
    g.drops.clear();
    g.join().unwrap();
    // Карманы пусты: вещи каждая проверка даёт сама.
    for p in &mut g.players {
        p.strip();
    }
    // Товарищ рядом там, где комната это позволяет: с какой стороны от старта стена, зависит от города.
    let (p, eye) = (g.players[0].p, g.players[0].eye());
    let free = |q: &V3| {
        let c = cell(*q);
        g.c.w.stand(c) && g.c.w.sees(eye, [q[0], q[1] + 0.3, q[2]])
    };
    let side = [[1.2, 0.0], [-1.2, 0.0], [0.0, 1.2], [0.0, -1.2]].map(|d| [p[0] + d[0], p[1], p[2] + d[1]]).into_iter().find(free);
    g.players[1].p = side.expect("рядом со стартом есть место на двоих");
    g
}
fn run(g: &mut Game, secs: f32, i: Input) {
    let end = g.time + secs;
    while g.time < end && g.end.is_none() {
        g.step(DT, &[i, Input::default()]);
    }
}
fn at_mate(g: &Game) -> Input {
    let (e, p) = (g.players[0].eye(), g.players[1].p);
    let v = [p[0] - e[0], p[1] + 0.3 - e[1], p[2] - e[2]];
    Input { yaw: math::atan2(-v[0], -v[2]), pitch: math::atan2(v[1], math::hypot(v[0], v[2])), ..Default::default() }
}
fn fall(g: &mut Game, k: usize) {
    g.harm(k, 1000.0, Cause::Horde);
    g.step(DT, &[]);
}

#[test]
fn raised_in_time_with_a_bandage() {
    let mut g = two();
    g.players[0].put(Item::Bandage, 1, None);
    g.players[1].put(Item::Can, 2, None);
    g.players[1].health.wounds.push(Wound { part: Part::Chest, kind: Hurt::Cut, size: 0.9, dressed: false, tied: 0.0 });
    fall(&mut g, 1);
    assert!(g.players[1].fallen.is_some() && !g.players[1].down && g.end.is_none());
    assert!(g.drops.is_empty() && g.players[1].has(Item::Can) == 2, "вещи при нём");
    run(&mut g, 50.0, Input::default());
    let i = at_mate(&g);
    run(&mut g, 0.1, i);
    assert!(g.hint(0).map(|h| lang::read(&h)).is_some_and(|h| h.contains("поднять")), "{:?}", g.hint(0).map(|h| lang::read(&h)));
    run(&mut g, 7.0, Input { hold: true, ..i });
    let m = &g.players[1];
    assert!(m.up() && m.hp > 20.0 && m.hp < 40.0 && !m.health.bleeding(), "hp {}", m.hp);
    assert_eq!(g.players[0].has(Item::Bandage), 0);
    run(&mut g, 60.0, Input::default());
    assert!(g.players[1].up());
}

#[test]
fn medkit_gives_more_health_and_nothing_raises_empty_handed() {
    let mut g = two();
    fall(&mut g, 1);
    let i = at_mate(&g);
    run(&mut g, 8.0, Input { hold: true, ..i });
    assert!(g.players[1].fallen.is_some(), "без бинта не поднять");
    g.players[0].put(Item::Medkit, 1, None);
    run(&mut g, 7.0, Input { hold: true, ..i });
    assert!(g.players[1].up() && g.players[1].hp > 45.0);
}

/// Бинт есть только у лежащего: поднимают им, и подсказка не просит искать другой.
#[test]
fn raised_with_his_own_bandage() {
    let mut g = two();
    g.players[1].put(Item::Bandage, 1, None);
    fall(&mut g, 1);
    let i = at_mate(&g);
    run(&mut g, 0.1, i);
    assert!(g.hint(0).map(|h| lang::read(&h)).is_some_and(|h| h.contains("уйдёт бинт упавшего")), "{:?}", g.hint(0).map(|h| lang::read(&h)));
    assert!(g.players[0].log.iter().any(|l| lang::read(&l.1).contains("бинт есть у упавшего")), "{:?}", g.players[0].log);
    run(&mut g, 7.0, Input { hold: true, ..i });
    assert!(g.players[1].up() && g.players[1].hp < 40.0);
    assert_eq!((g.players[0].has(Item::Bandage), g.players[1].has(Item::Bandage)), (0, 0));
}

/// Своё у лежащего уходит первым, даже если это аптечка, а у товарища бинт. Второй раз тратится бинт товарища.
#[test]
fn his_own_things_go_first() {
    let mut g = two();
    g.players[0].put(Item::Bandage, 1, None);
    g.players[1].put(Item::Medkit, 1, None);
    fall(&mut g, 1);
    let i = at_mate(&g);
    run(&mut g, 7.0, Input { hold: true, ..i });
    assert!(g.players[1].up() && g.players[1].hp > 45.0);
    assert_eq!((g.players[0].has(Item::Bandage), g.players[1].has(Item::Medkit)), (1, 0));
    fall(&mut g, 1);
    run(&mut g, 7.0, Input { hold: true, ..i });
    assert!(g.players[1].up());
    assert_eq!(g.players[0].has(Item::Bandage), 0);
}

/// Весь набор для самолёта один человек несёт без штрафа.
#[test]
fn one_carries_everything_for_the_plane() {
    let mut g = two();
    for (need, n) in g.rules.story.needs.clone() {
        g.players[0].put(sim::item_of(need), n, None);
    }
    let me = &g.players[0];
    assert!(me.kg(&g.rules) <= 28.0 + 1e-3 && me.over(&g.rules) == 0.0, "{} кг", me.kg(&g.rules));
}

#[test]
fn too_late_means_death_for_good() {
    let mut g = two();
    g.players[1].put(Item::Can, 2, None);
    fall(&mut g, 1);
    run(&mut g, 59.0, Input::default());
    assert!(!g.players[1].down);
    run(&mut g, 1.5, Input::default());
    assert!(g.players[1].down && g.players[1].fallen.is_none() && g.end.is_none());
    assert!(g.drops.iter().any(|d| d.item == Item::Can && d.n == 2), "вещи на земле");
    g.players[0].put(Item::Bandage, 1, None);
    let i = at_mate(&g);
    run(&mut g, 8.0, Input { hold: true, ..i });
    assert!(g.players[1].down && g.players[0].has(Item::Bandage) == 1);
    fall(&mut g, 0);
    assert_eq!(g.end, Some(End::Taken));
}

#[test]
fn last_one_standing_falls_and_the_party_ends() {
    let mut g = two();
    fall(&mut g, 1);
    fall(&mut g, 0);
    assert_eq!(g.end, Some(End::Taken));
    assert!(g.players.iter().all(|p| p.down && p.fell.is_some()));
}

#[test]
fn alone_there_is_no_minute() {
    let mut g = Game::new(5);
    g.horde.bodies.clear();
    fall(&mut g, 0);
    assert_eq!((g.end, g.players[0].down), (Some(End::Taken), true));
}

#[test]
fn infection_cannot_be_bandaged() {
    let mut g = two();
    g.players[1].health.germ = 99.99;
    run(&mut g, 1.0, Input::default());
    assert!(g.players[1].down && g.end.is_none());
}

#[test]
fn horde_does_not_finish_the_fallen_but_stays() {
    let mut g = Game::new(5);
    g.join().unwrap();
    // Второй стоит далеко и его не видно.
    let b = g.horde.bodies[0].p;
    g.players[1].p = b;
    g.players[1].p[0] += 1.0;
    for k in 0..8 {
        g.horde.bodies[k].mode = Mode::Chase;
        g.horde.bodies[k].target = Some(1);
    }
    fall(&mut g, 1);
    let at = g.players[1].p;
    for _ in 0..300 {
        g.step(DT, &[]);
    }
    let me = &g.players[1];
    assert!(me.fallen.is_some_and(|t| t < 50.0) && !me.down);
    assert!(!g.horde.bodies.iter().any(|b| b.target == Some(1) && b.mode == Mode::Chase), "никто не гонится за лежащим");
    assert!(world::dist(g.horde.bodies[0].p, at) < 4.0, "тело стоит рядом: {:?} и {at:?}", g.horde.bodies[0].p);
}
