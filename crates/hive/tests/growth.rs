//! Улей растёт, пока люди живы (P-01).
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

#[test]
fn packs_keep_coming_and_density_speeds_them_up() {
    let (mut a, mut b) = (game(1.0), game(2.0));
    let every = a.rules.horde.growth.every as f64;
    assert_eq!(live(&mut a, every * 4.0 + 5.0), 4);
    assert_eq!(live(&mut b, every * 2.0 + 5.0), 4);
}

#[test]
fn growth_stops_at_the_limit() {
    let mut g = game(1.0);
    g.rules.horde.growth.most = g.horde.bodies.len() + horde::PER;
    let every = g.rules.horde.growth.every as f64;
    assert_eq!(live(&mut g, every * 4.0), 1);
}

#[test]
fn hearing_sharpens_with_time() {
    let heard = |lived: f64| {
        let mut g = game(1.0);
        g.lived = lived;
        g.step(DT, &[]);
        // Засада и так слышит дальше.
        g.horde.groups.iter_mut().for_each(|g| g.task = horde::Task::Rest);
        let far = g.rules.sound(Sound::Window).radius * 1.2;
        // Тело и звон, между которыми только улица: ни стены, ни дома, ни реки.
        let Game { horde, c, rules, nav, .. } = &mut g;
        let around = |at: V3| [[far, 0.0], [-far, 0.0], [0.0, far], [0.0, -far]].map(|d| [at[0] + d[0], at[1], at[2] + d[1]]);
        let (k, to) = (0..horde.bodies.len())
            .find_map(|k| {
                let at = horde.bodies[k].p;
                around(at).into_iter().find(|p| nav.snap(cell(*p)).is_some() && horde.loudness(&c.w, &rules.horde, *p, 100.0, at) > 99.0 - far).map(|p| (k, p))
            })
            .expect("рядом есть улица");
        g.horde.bodies.swap(0, k);
        // Слепые слышат дальше, свежие реагируют живее: меряем на обычном.
        g.horde.bodies[0].breed = Breed::Plain;
        for b in &mut g.horde.bodies[1..] {
            b.p = [8.5, 9.0, 8.5];
        }
        g.sound(to, Sound::Window);
        matches!(g.horde.bodies[0].mode, Mode::Look { .. })
    };
    assert!(!heard(0.0) && heard(12_000.0));
}
