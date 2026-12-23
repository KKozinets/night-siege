//! Тел в улье не прибавляется, новые стаи приходят только взамен убитых (P-01).
use sim::*;
use world::*;

const DT: f32 = 1.0 / 30.0;

fn game(density: f32) -> Game {
    let rules = Rules::standard();
    Game::start(Setup { density, ..Setup::new(3, &rules) }, rules).expect("настройки подходят")
}
/// Прожить secs секунд, проверяя каждую новую стаю.
fn live(g: &mut Game, secs: f64) -> usize {
    let (till, mut packs) = (g.lived + secs, 0);
    let near = g.rules.horde.growth.near;
    while g.lived < till {
        let was = g.horde.bodies.len();
        // Человек только ждёт: рана или заражение кончили бы партию, и время в ней встало бы.
        (g.players[0].hp, g.players[0].health) = (1000.0, Health::default());
        g.step(DT, &[]);
        assert!(g.end.is_none(), "партия кончилась на {:.0}-й секунде: {:?}", g.lived, g.players[0].health.cause);
        // Спящие рядом с человеком тоже становятся телами, но они здесь не новые.
        let new = || g.horde.bodies[was..].iter().filter(|b| !b.asleep);
        for b in new() {
            let me = &g.players[0];
            assert!(dist(b.p, me.p) >= near, "стая появилась в {} клетках", dist(b.p, me.p));
            assert!(!g.c.w.sees(me.eye(), [b.p[0], b.p[1] + 1.6, b.p[2]]), "стая появилась на глазах");
            assert!(g.c.nests.iter().chain(&g.c.gates).any(|n| dist(mid(*n), b.p) < 40.0), "стая не из гнезда и не от ворот: {:?}", b.p);
        }
        packs += new().count() / horde::PER;
    }
    packs
}

/// Убить столько стай, сколько просят: тела умирают вдали от человека, новые придут взамен.
fn thin(g: &mut Game, packs: usize) {
    let mut left = packs * horde::PER;
    for b in g.horde.bodies.iter_mut().filter(|b| b.alive()) {
        if left == 0 {
            break;
        }
        (b.mode, b.hp) = (horde::Mode::Dead, 0.0);
        left -= 1;
    }
    assert_eq!(left, 0);
}

#[test]
fn nobody_comes_while_all_are_alive() {
    let mut g = game(1.0);
    let every = g.rules.horde.growth.every as f64;
    assert_eq!(live(&mut g, every * 4.0 + 5.0), 0);
}

#[test]
fn packs_replace_the_dead_and_density_speeds_them_up() {
    let (mut a, mut b) = (game(1.0), game(2.0));
    let every = a.rules.horde.growth.every as f64;
    thin(&mut a, 8);
    thin(&mut b, 8);
    assert_eq!(live(&mut a, every * 4.0 + 5.0), 4);
    assert_eq!(live(&mut b, every * 2.0 + 5.0), 4);
}

#[test]
fn replacement_stops_at_the_first_count() {
    let mut g = game(1.0);
    let every = g.rules.horde.growth.every as f64;
    thin(&mut g, 1);
    assert_eq!(live(&mut g, every * 4.0), 1);
}
