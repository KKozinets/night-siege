//! Решётка на окне (B-09): голыми руками не снять, монтировкой можно, и после неё остаётся обычное окно.
use sim::*;
use world::{B, Cell, G, mid};

const DT: f32 = 0.05;

/// Игрок на улице перед зарешёченным окном, вокруг никого.
fn at_grate() -> (Game, Cell, Input) {
    let mut g = Game::new(3);
    let (c, d) = {
        let dirs = [(1, 0), (-1, 0), (0, 1), (0, -1)];
        let near = |c: Cell| g.horde.bodies.iter().any(|b| world::dist(b.p, mid(c)) < 45.0);
        g.c.w.blocks().filter(|(c, b)| *b == B::Grate && c[1] == G + 2 && !near(*c) && !g.unlatched(*c)).find_map(|(c, _)| {
            dirs.into_iter().find(|(x, z)| {
                let free = |s: i32, y: i32| g.c.w.get([c[0] + x * s, y, c[2] + z * s]) == B::Air;
                let stand = [c[0] + x, G + 1, c[2] + z];
                (1..=2).all(|s| (1..=3).all(|h| free(s, G + h))) && !g.roofed(stand) && g.nav.at(stand).is_some()
            }).map(|d| (c, d))
        }).expect("в городе есть решётка, к которой можно подойти")
    };
    let p = &mut g.players[0];
    p.p = [c[0] as f32 + 0.5 + d.0 as f32 * 1.3, (G + 1) as f32, c[2] as f32 + 0.5 + d.1 as f32 * 1.3];
    let e = p.eye();
    let v = [c[0] as f32 + 0.5 - e[0], c[1] as f32 + 0.5 - e[1], c[2] as f32 + 0.5 - e[2]];
    let i = Input { yaw: world::math::atan2(-v[0], -v[2]), pitch: world::math::atan2(v[1], world::math::hypot(v[0], v[2])), hold: true, ..Default::default() };
    g.step(DT, &[Input { hold: false, ..i }]);
    (g, c, i)
}
fn hold(g: &mut Game, i: Input, secs: f32) {
    (0..(secs / DT) as i32).for_each(|_| { g.step(DT, &[i]); });
}

#[test]
fn a_grate_needs_a_tool() {
    let (mut g, c, i) = at_grate();
    g.players[0].strip();
    assert_eq!(g.hint(0).map(|h| lang::read(&h)).as_deref(), Some("Окно за решёткой. Нужна монтировка или кувалда"));
    hold(&mut g, i, 12.0);
    assert_eq!(g.c.w.get(c), B::Grate, "руками решётку не снять");

    g.players[0].put(Item::Crowbar, 1, None);
    assert_eq!(g.hint(0).map(|h| lang::read(&h)).as_deref(), Some("Окно за решёткой. Держите E: выломать монтировкой, будет шумно"));
    let all = g.grate_at(0).unwrap();
    assert!(all.len() >= 2 && all.contains(&c));
    let secs = g.rules.ways.list.iter().find(|w| w.gates.contains(&Gate::Bars)).unwrap().secs;
    hold(&mut g, i, secs - 1.0);
    assert_eq!(g.c.w.get(c), B::Grate, "раньше времени не поддаётся");
    hold(&mut g, i, 1.5);
    assert!(all.iter().all(|c| g.c.w.get(*c) == B::Glass), "за решёткой обычное окно");
    assert!(g.hint(0).map(|h| lang::read(&h)).is_some_and(|h| h.contains("разбить окно")));
}
