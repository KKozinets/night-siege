use sim::bot::{Bot, Drive};
use sim::*;

#[test]
fn rules_load() {
    let r = Rules::standard();
    assert_eq!(r.items.len(), ITEMS);
    assert!(r.locks.last().unwrap().tool.is_none());
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data");
    assert!(Rules::load(&dir).is_ok());
}

/// Партия на двоих с ботами: две копии с одинаковыми входами дают одно и то же состояние.
/// Так будет работать сеть: у всех один сид и одни входы.
#[test]
fn coop_is_deterministic() {
    let play = || {
        let mut g = Game::new(5);
        assert_eq!(g.join(), Some(1));
        let mut bots = [Bot::new(), Bot::new()];
        for _ in 0..900 {
            let mut inputs = vec![];
            for (k, b) in bots.iter_mut().enumerate() {
                inputs.push(match b.drive(&g, k, 1.0 / 30.0) {
                    Drive::Step(i) | Drive::Lift(i) => i,
                    Drive::Skip => Input::idle(&g.players[k]),
                });
            }
            g.step(1.0 / 30.0, &inputs);
            g.events.clear();
            g.fx.clear();
        }
        g.digest()
    };
    assert_eq!(play(), play());
}

#[test]
fn at_most_four_players() {
    let mut g = Game::new(2);
    for k in 1..MAX_PLAYERS {
        assert_eq!(g.join(), Some(k));
    }
    assert_eq!(g.join(), None);
    let start = g.players[0].p;
    assert!(g.players.iter().all(|p| world::dist(p.p, start) < 12.0), "все появляются рядом со стартом");
}
