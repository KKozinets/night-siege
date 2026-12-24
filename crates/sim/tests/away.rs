//! Человек, которого сейчас нет в партии: город его не замечает, а вернётся он таким же.
use sim::*;
use world::*;

const DT: f32 = 0.05;

fn two() -> Game {
    let mut g = Game::new(5);
    g.join().unwrap();
    // Карманы пусты: вещи каждая проверка даёт сама.
    for p in &mut g.players {
        p.bag.fill(0);
        p.things.clear();
        p.weapon = None;
    }
    g
}
fn run(g: &mut Game, secs: f32) {
    for _ in 0..(secs / DT) as usize {
        g.step(DT, &[]);
        g.events.clear();
        g.fx.clear();
    }
}

/// Стая стоит вокруг ушедшего и не трогает его, голод не растёт, вещи целы.
#[test]
fn nobody_touches_the_absent() {
    let mut g = two();
    // Второй далеко, чтобы стая не ушла к нему.
    let far = (0..g.nav.cells.len() as u32).find(|n| g.main(*n) && dist(mid(g.nav.cells[*n as usize]), g.players[1].p) > 300.0).unwrap();
    g.players[0].p = mid(g.nav.cells[far as usize]);
    let me = g.players[1].p;
    let n = g.nav.snap(cell(me)).unwrap();
    g.horde.bodies.truncate(8);
    g.players[1].put(Item::Can, 3, None);
    (0..8).for_each(|k| g.horde.put(k, me, n, 0));
    g.leave(1, false);
    let was = g.players[1].clone();
    run(&mut g, 30.0);
    let now = &g.players[1];
    assert_eq!((now.p, now.hp, now.food, now.water, now.tired, now.has(Item::Can)), (was.p, was.hp, was.food, was.water, was.tired, 3));
    assert_eq!(g.horde.hunting(1), 0);
    // Вернулся — снова виден и голоден.
    g.horde.bodies.truncate(1);
    g.horde.bodies[0].p = [me[0] + 200.0, me[1], me[2]];
    g.back(1);
    run(&mut g, 5.0);
    assert!(g.players[1].up() && g.players[1].food < was.food);
}

/// Место заложили, пока человека не было: он встаёт рядом, а не в стене.
#[test]
fn comes_back_beside_a_wall() {
    let mut g = two();
    g.horde.bodies.clear();
    g.leave(1, false);
    let c = cell(g.players[1].p);
    for x in -1..=1 {
        for z in -1..=1 {
            (0..2).for_each(|y| g.c.w.set([c[0] + x, c[1] + y, c[2] + z], B::Brick));
        }
    }
    g.back(1);
    let p = g.players[1].p;
    assert!((0..2).all(|y| !g.c.w.get([cell(p)[0], cell(p)[1] + y, cell(p)[2]]).solid()), "{p:?}");
}

/// Последний на ногах упал, а товарищ только что потерял связь: партия ждёт его, но не вечно.
#[test]
fn party_waits_for_the_dropped() {
    let mut g = two();
    g.horde.bodies.clear();
    g.leave(1, true);
    g.harm(0, 1000.0, Cause::Horde);
    run(&mut g, 5.0);
    assert!(g.end.is_none() && g.players[0].fallen.is_some());
    g.back(1);
    run(&mut g, 1.0);
    assert!(g.end.is_none() && g.players[1].up(), "вернулся и играет");
    g.leave(1, true);
    let wait = g.rules.health.revive.wait;
    run(&mut g, wait + 1.0);
    let s = g.summary().expect("не дождались");
    assert_eq!((s.players[0].cause, s.players[1].cause), (Some(Cause::Horde), None), "ушедший не погиб");
}

/// Не зашёл с самого начала: партия кончается, как у одного.
#[test]
fn party_does_not_wait_for_the_missing() {
    let mut g = two();
    g.horde.bodies.clear();
    g.leave(1, false);
    g.harm(0, 1000.0, Cause::Horde);
    run(&mut g, 0.2);
    assert!(g.end.is_some());
}
