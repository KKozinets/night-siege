//! Приёмы стаи в настоящем городе: приказы разума доходят до тел, стаи входят в дома и в войсковую часть.
//! Сами приёмы по одному проверены на ровной площадке в `crates/horde/src/scenes.rs`.
use citygen::Kind;
use hive::{Act, Order, command};
use horde::{Crafts, Plan, Task, gates};
use sim::*;
use world::*;

const DT: f32 = 1.0 / 20.0;

/// Партия, где остались стаи packs, а человек далеко и никого не тревожит.
fn quiet(seed: u64, packs: usize, crafts: Crafts) -> (Game, Vec<usize>) {
    let mut g = Game::new(seed);
    let mut all: Vec<usize> = (0..g.horde.groups.len()).filter(|&k| !g.horde.groups[k].lair && g.horde.count(k) >= horde::PER).collect();
    all.truncate(packs);
    g.horde.bodies.retain(|b| all.contains(&b.group));
    g.horde.learn(crafts);
    g.players[0].asleep = None;
    (g, all)
}
/// Стая k стоит на улице у клетки n.
fn stand(g: &mut Game, k: usize, n: u32) {
    let cells: Vec<u32> = horde::around(&g.nav, n, 80, 1).into_iter().filter(|&m| !g.roofed(g.nav.cells[m as usize]) && g.main(m)).step_by(2).collect();
    let mine: Vec<usize> = (0..g.horde.bodies.len()).filter(|&i| g.horde.bodies[i].group == k).collect();
    for (j, i) in mine.into_iter().enumerate() {
        let m = cells[j % cells.len()];
        g.horde.put(i, mid(g.nav.cells[m as usize]), m, 0);
        let b = &mut g.horde.bodies[i];
        (b.mode, b.target, b.aware, b.sees) = (Mode::Duty, None, 0.0, false);
    }
}
fn step(g: &mut Game) {
    let i = Input { crouch: true, ..Input::idle(&g.players[0]) };
    g.step(DT, &[i]);
    g.players[0].hp = 100.0;
    g.players[0].health = Health::default();
    g.fx.clear();
}
fn each<T: Send>(seeds: &[u64], f: impl Fn(u64) -> T + Sync) -> Vec<T> {
    std::thread::scope(|s| {
        let run: Vec<_> = seeds.iter().map(|&n| s.spawn({ let f = &f; move || f(n) })).collect();
        run.into_iter().map(|r| r.join().expect("сцена")).collect()
    })
}

/// Сколько тел прошло каждым входом.
fn enter(g: &mut Game, place: usize, most: f32) -> (Vec<usize>, Option<f32>) {
    let doors = gates(&g.c, &g.nav, &g.links, place);
    let r = g.c.places[place].r;
    let mut by = vec![0; doors.len()];
    let mut seen = vec![false; g.horde.bodies.len()];
    let mut t = 0.0;
    let mut done = None;
    while t < most && done.is_none() {
        step(g);
        t += DT;
        for (i, s) in seen.iter_mut().enumerate().filter(|s| !*s.1) {
            let c = cell(g.horde.bodies[i].p);
            if r.has(c[0], c[2]) && (g.roofed(c) || g.c.places[place].kind == Kind::Army) {
                let far = |d: usize| dist(mid(g.nav.cells[doors[d].at as usize]), g.horde.bodies[i].p);
                *s = true;
                by[(0..doors.len()).min_by(|&a, &b| far(a).total_cmp(&far(b))).expect("вход")] += 1;
            }
        }
        if g.events.drain(..).any(|e| matches!(e, Event::Done { search: true, .. })) {
            done = Some(t);
        }
    }
    (by, done)
}

/// Приказ «штурмовать» в настоящих домах: стая обыскивает дом до конца и чаще всего входит не одной дверью.
#[test]
fn storm_works_in_real_houses() {
    let all = each(&[1, 4, 6], |seed| {
        let (g, _) = quiet(seed, 1, Crafts::ALL);
        let list: Vec<usize> = (0..g.c.places.len()).filter(|&p| g.c.places[p].kind == Kind::Flat && gates(&g.c, &g.nav, &g.links, p).len() >= 2).collect();
        let pick: Vec<usize> = list.iter().copied().step_by((list.len() / 2).max(1)).take(2).collect();
        pick.into_iter().map(|p| {
            let (mut g, k) = quiet(seed, 1, Crafts::ALL);
            let doors = gates(&g.c, &g.nav, &g.links, p);
            stand(&mut g, k[0], doors[0].post);
            command(&mut g, &Order::new(k[0], Act::Storm, format!("{}", p + 1))).expect("дом штурмуют");
            assert!(matches!(g.horde.groups[k[0]].plan, Some(Plan::Storm { .. })));
            let (by, done) = enter(&mut g, p, 420.0);
            (seed, p + 1, g.c.places[p].floors, by, done)
        }).collect::<Vec<_>>()
    }).concat();
    println!("сид, дом, этажей, тел через каждый вход, обыскан за");
    all.iter().for_each(|a| println!("{a:?}"));
    assert!(all.iter().filter(|a| a.4.is_some()).count() * 6 >= all.len() * 5, "дом не обыскали");
    assert!(all.iter().filter(|a| a.3.iter().filter(|n| **n > 0).count() >= 2).count() * 2 >= all.len(), "входят одной дверью");
}

/// Три стаи берут войсковую часть: проходов несколько, и заходят не одним.
#[test]
fn storm_works_on_the_army_base() {
    let all = each(&[2, 3, 5], |seed| {
        let (mut g, k) = quiet(seed, 3, Crafts::ALL);
        let base = g.c.places.iter().position(|p| p.kind == Kind::Army).expect("часть есть");
        let doors = gates(&g.c, &g.nav, &g.links, base);
        for &k in &k {
            stand(&mut g, k, doors[0].post);
            command(&mut g, &Order::new(k, Act::Storm, format!("{}", base + 1))).expect("часть штурмуют");
        }
        let (by, done) = enter(&mut g, base, 150.0);
        (seed, doors.iter().map(|d| g.nav.cells[d.at as usize]).collect::<Vec<_>>(), by, done, g.horde.bodies.len())
    });
    all.iter().for_each(|a| println!("{a:?}"));
    for a in &all {
        assert!(a.1.len() >= 2, "проход один: {a:?}");
        assert!(a.2.iter().filter(|n| **n >= 2).count() >= 2, "зашли одним проходом: {a:?}");
    }
}

/// Чего улей не умеет, то исполняет проще: без приёмов штурм — это обыск, ложный уход — засада, а гнать некого, если никого не видели.
#[test]
fn orders_fall_back_without_the_craft() {
    let (mut g, k) = quiet(3, 1, Crafts::NONE);
    let house = g.c.places.iter().position(|p| p.kind == Kind::Flat).expect("дом");
    let at = format!("{}", house + 1);
    command(&mut g, &Order::new(k[0], Act::Storm, at.clone())).expect("обыск");
    assert!(matches!(g.horde.groups[k[0]].task, Task::Search { .. }) && g.horde.groups[k[0]].plan.is_none());
    command(&mut g, &Order::new(k[0], Act::Feint, at.clone())).expect("засада");
    assert!(matches!(g.horde.groups[k[0]].task, Task::Ambush) && g.horde.groups[k[0]].plan.is_none());
    assert!(command(&mut g, &Order::new(k[0], Act::Drive, at.clone())).is_err());
    g.horde.learn(Crafts::ALL);
    command(&mut g, &Order::new(k[0], Act::Feint, at.clone())).expect("ложный уход");
    assert!(matches!(g.horde.groups[k[0]].plan, Some(Plan::Feint { .. })));
    command(&mut g, &Order::new(k[0], Act::Ambush, at)).expect("засада");
    assert!(matches!(g.horde.groups[k[0]].plan, Some(Plan::Lurk { .. })));
}
