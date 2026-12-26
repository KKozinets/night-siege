//! Приёмы стаи в настоящем городе: приказы разума доходят до тел, стаи входят в дома и в войсковую часть.
//! Сами приёмы по одному проверены на ровной площадке в `crates/horde/src/scenes.rs`.
use citygen::Kind;
use hive::{Act, Order, command};
use horde::{Crafts, Plan, gates};
use sim::*;
use world::*;

const DT: f32 = 1.0 / 20.0;

/// Партия, где остались стаи packs, а человек далеко и никого не тревожит.
fn quiet(seed: u64, packs: usize, crafts: Crafts) -> (Game, Vec<usize>) {
    let mut g = Game::new(seed);
    // Человек далеко, а сроки проверяются такими, какими их увидел бы стоящий рядом.
    g.rules.horde.away = f32::INFINITY;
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

/// Приказ «обыскать» в настоящих домах: стая обыскивает дом до конца и чаще всего входит не одной дверью.
#[test]
fn storm_works_in_real_houses() {
    let run = |crafts: Crafts| each(&[1, 4], |seed| {
        let (g, _) = quiet(seed, 1, crafts);
        let list: Vec<usize> = (0..g.c.places.len()).filter(|&p| g.c.places[p].kind == Kind::Flat && g.c.place_at(g.c.start) != Some(p) && gates(&g.c, &g.nav, &g.links, p).len() >= 2).collect();
        // Дом, где стоит сам человек, не годится: стая бросит обыск ради погони.
        let pick: Vec<usize> = list.iter().copied().step_by((list.len() / 2).max(1)).take(2).collect();
        pick.into_iter().map(|p| {
            let (mut g, k) = quiet(seed, 1, crafts);
            let doors = gates(&g.c, &g.nav, &g.links, p);
            stand(&mut g, k[0], doors[0].post);
            command(&mut g, &Order::new(k[0], Act::Search, format!("{}", p + 1))).expect("дом штурмуют");
            // Восемь тел проходят подъезды по порядку: на этаж уходит не больше минуты, ещё минута на подвал и чердак.
            // Этаж гостиницы вдвое больше обычного, и времени на него нужно вдвое.
            let wide = (g.c.places[p].r.w() * g.c.places[p].r.d()) as f32 / 400.0;
            let most = (g.c.places[p].floors + 1) as f32 * 60.0 * wide.max(1.0);
            let (by, done) = enter(&mut g, p, most);
            let left = if let horde::Task::Search { left, total } = &g.horde.groups[k[0]].task { (left.len(), *total) } else { (0, 0) };
            (seed, p + 1, g.c.places[p].floors, by, done, left)
        }).collect::<Vec<_>>()
    }).concat();
    println!("без приёмов");
    run(Crafts::NONE).iter().for_each(|a| println!("{a:?}"));
    let all = run(Crafts::ALL);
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
            command(&mut g, &Order::new(k, Act::Search, format!("{}", base + 1))).expect("часть штурмуют");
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

/// Без приёмов обыск и засада такие же, как в первый день; научившись, стая получает к тому же приказу план.
#[test]
fn plans_come_with_the_craft() {
    let (mut g, k) = quiet(3, 1, Crafts::NONE);
    let house = g.c.places.iter().position(|p| p.kind == Kind::Flat).expect("дом");
    let order = |g: &mut Game, act: Act| {
        command(g, &Order::new(k[0], act, format!("{}", house + 1))).expect("приказ принят");
        g.horde.groups[k[0]].plan.clone()
    };
    assert!(order(&mut g, Act::Search).is_none() && order(&mut g, Act::Ambush).is_none());
    g.horde.learn(Crafts::ALL);
    assert!(matches!(order(&mut g, Act::Search), Some(Plan::Storm { .. })));
    assert!(matches!(order(&mut g, Act::Ambush), Some(Plan::Lurk { .. })));
}

/// Сохранение посреди штурма и засады, при горящем генераторе: загруженная партия идёт так же.
#[test]
fn plans_survive_loading() {
    // Много разных домов: в одном всё могло сойтись случайно.
    each(&[0, 5, 11, 23, 37, 50], |n| {
        let (mut g, k) = quiet(3, 2, Crafts::ALL);
        let house = (0..g.c.places.len()).filter(|&p| g.c.places[p].kind == Kind::Flat).nth(n as usize).expect("дом");
        let door = gates(&g.c, &g.nav, &g.links, house)[0].post;
        for (&k, act) in k.iter().zip([Act::Search, Act::Ambush]) {
            stand(&mut g, k, door);
            command(&mut g, &Order::new(k, act, format!("{}", house + 1))).expect("приказ принят");
        }
        (g.day, g.story.lamps) = (6, 500.0);
        for _ in 0..60 {
            step(&mut g);
        }
        assert!(k.iter().all(|&k| g.horde.groups[k].plan.is_some()) && g.horde.lamps.len() == 1, "планов нет");
        let file = save::pack(&g, &save::Meta::new(&g, "", 0), &save::Blocks::default()).expect("записано");
        let (mut l, ..) = save::unpack(&file, Rules::standard()).expect("прочитано");
        // Правила берутся не из файла, а здесь сроки изменены.
        l.rules = g.rules.clone();
        let sum = |g: &Game| {
            let mut d = Digest::default();
            g.horde.digest(&mut d);
            d.value()
        };
        for n in 0..1200 {
            step(&mut g);
            step(&mut l);
            assert_eq!(sum(&g), sum(&l), "дом {house}: разошлись через {n} шагов");
        }
    });
}
