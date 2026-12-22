//! Как ходят тела: бродят, а не стоят кучей, в погоне расходятся и отстают от бегущего.
use sim::*;
use world::*;

const DT: f32 = 1.0 / 30.0;

fn run(g: &mut Game, secs: f32, i: Input) {
    for _ in 0..(secs / DT) as usize {
        g.step(DT, &[i]);
        g.events.clear();
        g.fx.clear();
    }
}
/// Человек далеко и никого не тревожит.
fn away(g: &mut Game) {
    g.players[0].asleep = None;
    let i = Input::idle(&g.players[0]);
    run(g, 0.1, i);
}

/// За несколько минут стаи расходятся: у тела редко кто-то стоит вплотную, а многие в каждый момент идут.
#[test]
fn idle_bodies_wander() {
    let mut g = Game::new(2);
    away(&mut g);
    let from: Vec<V3> = g.horde.bodies.iter().map(|b| b.p).collect();
    let (mut walking, mut close, mut all) = (0, 0, 0);
    for _ in 0..12 {
        let i = Input { crouch: true, ..Input::idle(&g.players[0]) };
        run(&mut g, 15.0, i);
        let on: Vec<&Body> = g.horde.bodies.iter().filter(|b| b.alive()).collect();
        for b in &on {
            all += 1;
            walking += usize::from(b.speed > 0.0);
            close += usize::from(on.iter().any(|o| !std::ptr::eq(*o, *b) && dist(o.p, b.p) < 1.2));
        }
    }
    let (walking, close) = (walking as f32 / all as f32, close as f32 / all as f32);
    let moved = g.horde.bodies.iter().zip(&from).filter(|(b, p)| dist(b.p, **p) > 10.0).count() as f32 / from.len() as f32;
    println!("идут {walking:.2}, вплотную {close:.2}, ушли дальше десяти клеток {moved:.2}");
    assert!((0.3..0.9).contains(&walking), "идут {walking}");
    assert!(close < 0.15, "вплотную {close}");
    assert!(moved > 0.6, "ушли {moved}");
}

/// Открытое место: перекрёсток или площадь, вокруг которых далеко видно и можно бежать по прямой.
fn field(g: &Game) -> (Cell, f32) {
    let long = |c: Cell, d: (i32, i32)| (0..70).all(|k| (-4..=4).all(|s| {
        let p = [c[0] + d.0 * k + d.1 * s, c[1], c[2] + d.1 * k + d.0 * s];
        g.c.w.get(p) == B::Air && g.c.w.get([p[0], p[1] + 1, p[2]]) == B::Air && g.nav.at(p).is_some()
    }));
    for z in (200..820).step_by(3) {
        for x in (200..820).step_by(3) {
            let c = [x, G + 1, z];
            for (d, yaw) in [((1, 0), -std::f32::consts::FRAC_PI_2), ((-1, 0), std::f32::consts::FRAC_PI_2), ((0, 1), std::f32::consts::PI), ((0, -1), 0.0)] {
                if long(c, d) {
                    return (c, yaw);
                }
            }
        }
    }
    panic!("нет места");
}

/// Бегом от погони уходят, шагом нет: тело не теряет человека, а отрыв растёт еле-еле.
#[test]
fn runner_outruns_walker_does_not() {
    let gap = |go: bool, seed: u64| {
        let mut g = Game::new(seed);
        let (c, yaw) = field(&g);
        g.horde.bodies.truncate(1);
        g.players[0].p = mid(c);
        let back = [c[0] as f32 + 0.5 + math::sin(yaw) * 4.0, c[1] as f32, c[2] as f32 + 0.5 + math::cos(yaw) * 4.0];
        let n = g.nav.snap(cell(back)).unwrap();
        g.horde.put(0, mid(g.nav.cells[n as usize]), n, 0);
        run(&mut g, 9.0, Input { yaw, go: [0.0, 1.0], run: go, ..Default::default() });
        (dist(g.horde.bodies[0].p, g.players[0].p), g.horde.bodies[0].mode == Mode::Chase)
    };
    for seed in [1, 2, 4, 6, 8] {
        let (far, near) = (gap(true, seed), gap(false, seed));
        println!("сид {seed}: бегом {far:?}, шагом {near:?}");
        assert!(far.0 > 25.0, "сид {seed}, бегом: отрыв {}", far.0);
        assert!(near.0 < 13.0 && near.1, "сид {seed}, шагом: {near:?}");
    }
}

/// Стая за стоящим человеком приходит с разных сторон, а не одной цепочкой.
/// Один город ничего не доказывает: где-то улица узкая, где-то половина стаи человека не заметила.
#[test]
fn chase_spreads_out() {
    let seen: Vec<(f32, usize)> = (1..7).map(spread).collect();
    println!("ширина и число сторон: {seen:?}");
    assert!(seen.iter().filter(|s| s.0 > 6.0).count() >= 5, "идут цепочкой: {seen:?}");
    assert!(seen.iter().filter(|s| s.1 >= 2).count() >= 5, "подходят с одной стороны: {seen:?}");
}
fn spread(seed: u64) -> (f32, usize) {
    let mut g = Game::new(seed);
    let (c, yaw) = field(&g);
    g.horde.bodies.truncate(12);
    g.players[0].p = mid(c);
    for k in 0..12 {
        let f = 22.0 + (k % 4) as f32;
        let s = (k / 4) as f32 * 1.5 - 1.5;
        let p = [c[0] as f32 + 0.5 - math::sin(yaw) * f + math::cos(yaw) * s, c[1] as f32, c[2] as f32 + 0.5 - math::cos(yaw) * f - math::sin(yaw) * s];
        let n = g.nav.snap(cell(p)).unwrap();
        g.horde.put(k, mid(g.nav.cells[n as usize]), n, 0);
    }
    let me = mid(c);
    let mut wide = 0.0f32;
    let mut sides = std::collections::BTreeSet::new();
    for _ in 0..80 {
        run(&mut g, 0.25, Input { yaw, ..Default::default() });
        // Проверяется, как подходят, а не сколько человек выдержит.
        g.players[0].hp = 100.0;
        g.players[0].health = Health::default();
        for b in &g.horde.bodies {
            let (x, z) = (b.p[0] - me[0], b.p[2] - me[2]);
            wide = wide.max((x * math::cos(yaw) - z * math::sin(yaw)).abs());
            if math::hypot(x, z) < 3.0 {
                sides.insert(((math::atan2(x, z) / std::f32::consts::FRAC_PI_2).round() as i32).rem_euclid(4));
            }
        }
    }
    (wide, sides.len())
}
