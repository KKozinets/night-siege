use sim::bot::{Bot, Drive};
use sim::*;
use world::{B, Cell, mid};

#[test]
fn rules_load() {
    let r = Rules::standard();
    assert_eq!(r.items.len(), ITEMS);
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

fn setup(seed: u64) -> Setup {
    Setup::new(seed, &Rules::standard())
}
fn start(s: Setup) -> Game {
    Game::start(s, Rules::standard()).expect("настройки подходят")
}
fn has(g: &Game, i: Item) -> bool {
    g.loot.values().any(|v| v.contains(&i))
}

#[test]
fn setup_limits() {
    let r = Rules::standard();
    let s = setup(1);
    assert!(s.check(&r).is_ok());
    assert_eq!(s.aim, Aim::Plane, "обычная партия про самолёт");
    for bad in [Setup { day: 1.0, ..s }, Setup { day: f32::NAN, ..s }, Setup { density: 50.0, ..s }, Setup { density: 0.0, ..s }] {
        assert!(bad.check(&r).is_err(), "{bad:?}");
        assert!(Game::start(bad, r.clone()).is_err());
    }
}

/// Размер города меняет город, и зомби в нём столько же на улицу (P-03).
#[test]
fn size_changes_the_city() {
    let [small, usual, large] = SIZES.map(|size| start(Setup { size, ..setup(5) }));
    let packs = |g: &Game| g.horde.groups.iter().filter(|g| !g.lair).count();
    assert_eq!([packs(&small), packs(&usual), packs(&large)], [26, 40, 58]);
    assert!(small.c.places.len() < usual.c.places.len() && usual.c.places.len() < large.c.places.len());
    assert!(small.origin != usual.origin && usual.origin != large.origin);
}

/// Стаи не ставятся вплотную, поэтому на самой большой плотности место может кончиться: проверяем, что его хватает.
#[test]
fn density_changes_the_horde() {
    let r = Rules::standard();
    let few = start(Setup { density: r.modes.density.min, ..setup(4) });
    let many = start(Setup { density: r.modes.density.max, ..setup(4) });
    // Жильцы больниц и участков не в счёт.
    let packs = |g: &Game| g.horde.groups.iter().filter(|g| !g.lair).count();
    assert_eq!(packs(&few), 10);
    assert_eq!(packs(&many), 80);
    // Восемь стай разной величины — 54 тела.
    assert_eq!(many.horde.bodies.iter().filter(|b| !many.horde.groups[b.group].lair).count(), 80 / 8 * 54);
}

/// Сложность меняет ум и внимательность зомби, а не вещи, урон и голод: просьба автора 26.12.2026.
#[test]
fn difficulty_changes_how_zombies_think() {
    let [easy, normal, hard] = DIFFICULTIES.map(|difficulty| start(Setup { difficulty, ..setup(3) }));
    for g in [&easy, &hard] {
        assert_eq!(g.loot, normal.loot, "вещи одни и те же");
        assert_eq!(g.horde.bodies.len(), normal.horde.bodies.len(), "зомби столько же");
        assert_eq!((g.rules.needs.hunger, g.rules.needs.thirst), (normal.rules.needs.hunger, normal.rules.needs.thirst));
        assert_eq!(g.rules.horde.breeds.plain.bite, normal.rules.horde.breeds.plain.bite);
    }
    for (less, more) in [(&easy, &normal), (&normal, &hard)] {
        let (a, b) = (&less.rules, &more.rules);
        assert!((1..=horde::TOP).all(|d| a.level.skill(d) <= b.level.skill(d)) && a.level.skill(3) < b.level.skill(3), "улей учится не быстрее");
        assert!(a.horde.eyes.chase < b.horde.eyes.chase && a.horde.eyes.help < b.horde.eyes.help && a.horde.eyes.most < b.horde.eyes.most);
        assert!(a.horde.reflex.bodies < b.horde.reflex.bodies && a.horde.minds[0] < b.horde.minds[0]);
    }
}

#[test]
fn escape_is_off_unless_asked() {
    let car = [Item::Key, Item::Battery, Item::Fuel];
    let hold = start(setup(3));
    assert!(car.iter().all(|&i| !has(&hold, i)), "без побега деталей машины в городе нет");
    assert!(hold.players[0].log.iter().any(|l| l.1 == hold.goal()), "цель названа в начале партии");
    let escape = start(Setup { aim: Aim::Car, ..setup(3) });
    assert!(car.iter().all(|&i| has(&escape, i)));
    assert_ne!(hold.goal(), escape.goal());
}

/// Игрок со всеми деталями у машины: в режиме «Побег» уезжает, в обычном машина не заводится.
#[test]
fn car_works_only_in_escape() {
    for escape in [true, false] {
        let mut g = start(Setup { aim: if escape { Aim::Car } else { Aim::Hold }, ..setup(3) });
        g.horde.bodies.clear();
        let (car, need) = (g.c.car, g.rules.car.clone());
        for (i, n) in need {
            g.players[0].put(i, n, None);
        }
        // Встать рядом с машиной и смотреть на неё.
        let at = [car[0] as f32 - 0.8, car[1] as f32, car[2] as f32 + 1.5];
        g.players[0].p = at;
        let look = |press| Input { yaw: -std::f32::consts::FRAC_PI_2, pitch: -0.5, press, hold: true, ..Default::default() };
        g.step(0.03, &[look(false)]);
        assert!(g.target(0).is_some_and(|t| g.at_car(t.0)), "игрок смотрит на машину");
        for n in 0..900 {
            g.step(0.03, &[look(n < 10)]);
        }
        assert_eq!(g.end, escape.then_some(End::Won));
        assert_eq!(g.parts, if escape { vec![1, 1, 2] } else { vec![0, 0, 0] });
    }
}

#[test]
fn party_ends_when_everyone_is_down() {
    let mut g = start(Setup { day: 10.0, ..setup(2) });
    g.join();
    g.horde.bodies.clear();
    let step = |g: &mut Game, secs: f64| {
        let till = g.lived + secs;
        while g.lived < till && g.end.is_none() {
            g.step(0.05, &[]);
        }
    };
    assert!(g.summary().is_none(), "партия ещё идёт");
    step(&mut g, 10.0);
    g.players[1].hp = -5.0;
    step(&mut g, 5.0);
    assert!(g.players[1].fallen.is_some() && !g.players[1].down && g.end.is_none(), "второй упал, минуту его можно поднять");
    // Сутки 10 минут, начало в 9 утра: полночь через 375 с.
    for n in 0..38 {
        assert_eq!(g.players[1].down, n >= 6, "минута вышла: второй умер, первый играет дальше");
        (g.players[0].food, g.players[0].water) = (90.0, 90.0);
        step(&mut g, 10.0);
    }
    assert_eq!(g.day, 2);
    g.players[0].hp = -5.0;
    step(&mut g, 1.0);
    let s = g.summary().expect("партия кончилась");
    assert_eq!((s.end, s.day), (End::Taken, 2));
    assert!((s.lived - 395.0).abs() < 1.0, "{}", s.lived);
    assert_eq!(s.players.iter().filter(|p| p.cause.is_none()).count(), 2, "здоровье отнял тест, а не игра");
    assert!((s.players[1].lived - 70.0).abs() < 0.2, "{}", s.players[1].lived);
    let t = g.lived;
    g.step(0.05, &[]);
    assert_eq!(g.lived, t, "после конца время стоит");
}

#[test]
fn span_in_words() {
    assert_eq!(span(42.9), "42 с");
    assert_eq!(span(429.0), "7 мин 09 с");
    assert_eq!(span(7500.0), "2 ч 05 мин");
}

/// Полная шкала воды уходит за одно и то же число игровых суток, какой бы длины они ни были.
#[test]
fn needs_follow_the_calendar() {
    let left = |day: f32| {
        let mut g = start(Setup { day, ..setup(2) });
        g.horde.bodies.clear();
        for _ in 0..(g.setup.hour() * 6.0 / 0.05) as u32 {
            g.step(0.05, &[]);
        }
        let p = &g.players[0];
        (p.water, p.food, p.tired)
    };
    let (a, b) = (left(20.0), left(60.0));
    assert!((a.0 - b.0).abs() < 0.2 && (a.1 - b.1).abs() < 0.2 && (a.2 - b.2).abs() < 0.2, "{a:?} {b:?}");
    assert!(a.0 < 60.0 && a.2 > 5.0);
}

/// В закрытой шахте с лестницей дверь этажа видна с лестницы: взгляд не упирается в саму лестницу.
#[test]
fn door_opens_from_the_ladder() {
    let mut g = Game::new(5);
    let ladder = |c: Cell| g.c.w.get(c) == B::Ladder && g.c.w.get([c[0], c[1] + 1, c[2]]) == B::Ladder;
    let (at, side) = g
        .nav
        .cells
        .iter()
        .filter(|c| ladder(**c))
        .find_map(|&c| [(1, 0), (-1, 0), (0, 1), (0, -1)].into_iter().find(|s| [0, 1].iter().all(|y| g.c.w.get([c[0] + s.0, c[1] + y, c[2] + s.1]) == B::Door)).map(|s| (c, s)))
        .expect("в городе есть дверь к лестнице на стене");
    g.players[0].p = mid(at);
    g.players[0].pitch = 0.0;
    g.players[0].yaw = world::math::atan2(-side.0 as f32, -side.1 as f32);
    assert_eq!(g.target(0).map(|t| t.1), Some(B::Door), "лестница у {at:?}");
}

/// С верха лестницы шагают на уступ рядом: иначе у бортика крыши или края подвала человек висел бы на месте.
#[test]
fn ladder_top_leads_onto_a_ledge() {
    let mut g = Game::new(5);
    g.horde.bodies.clear();
    let at = world::cell(g.players[0].p);
    // Чистое место: пол, лестница в три блока и рядом стена той же высоты.
    for x in -2..=2 {
        for z in -2..=2 {
            g.c.w.put(at[0] + x, at[1] - 1, at[2] + z, B::Concrete);
            (0..7).for_each(|y| g.c.w.put(at[0] + x, at[1] + y, at[2] + z, if y < 4 && z < 0 { B::Concrete } else { B::Air }));
        }
    }
    (0..3).for_each(|y| g.c.w.put(at[0], at[1] + y, at[2], B::Ladder));
    g.players[0].p = mid(at);
    (0..80).for_each(|_| g.step(0.05, &[Input { go: [0.0, 1.0], ..Default::default() }]));
    let p = g.players[0].p;
    assert!(p[1] >= at[1] as f32 + 4.0 && p[2] < at[2] as f32, "залез на {p:?}, лестница у {at:?}");
}
