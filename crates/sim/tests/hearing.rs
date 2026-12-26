//! Слух улья на сценах с известным ответом (N-01, Z-04, Z-05), шумы самого города (N-04) и следы (Z-06).
use horde::Env;
use sim::*;
use world::*;

const DT: f32 = 1.0 / 30.0;
/// Угол расчищенного места, там стоит дом.
const X: i32 = 400;
const Z: i32 = 400;
/// Дом 21 на 13, шесть этажей. Лестничная клетка — левые пять клеток, справа на каждом этаже одна квартира за дверью.
const W: i32 = 20;
const D: i32 = 12;
/// Стена между лестницей и квартирой.
const HALL: i32 = 6;

fn floor(n: i32) -> i32 {
    G + 1 + n * FLOOR
}
fn at(x: i32, y: i32, z: i32) -> V3 {
    mid([X + x, y, Z + z])
}
/// Дверь квартиры на этаже n.
fn door(n: i32) -> Cell {
    [X + HALL, floor(n), Z + 6]
}
/// Окно квартиры на этаже n, выходит на улицу справа.
fn window(n: i32) -> Cell {
    [X + W, floor(n) + 1, Z + 6]
}

/// Пустырь, на нём дом с закрытыми дверями и окнами. Людей рядом нет.
fn house() -> Game {
    let mut g = Game::new(3);
    let w = &mut g.c.w;
    for x in X - 60..X + 100 {
        for z in Z - 40..Z + 50 {
            w.set([x, G, z], B::Asphalt);
            (G + 1..NY).for_each(|y| w.set([x, y, z], B::Air));
        }
    }
    for n in 0..6 {
        for x in 0..=W {
            for z in 0..=D {
                let wall = x == 0 || x == W || z == 0 || z == D || x == HALL;
                (0..3).filter(|_| wall).for_each(|y| w.set([X + x, floor(n) + y, Z + z], B::Panel));
                // Лестничный пролёт насквозь.
                let well = n < 5 && (1..HALL).contains(&x) && (1..5).contains(&z);
                w.set([X + x, floor(n) + 3, Z + z], if well { B::Air } else { B::Concrete });
            }
        }
        w.set_door(door(n), B::Door);
        (0..2).for_each(|y| w.set([window(n)[0], window(n)[1] + y, window(n)[2]], B::Glass));
    }
    // Подъезд.
    w.set_door([X, G + 1, Z + 8], B::Door);
    g.players[0].p = [12.5, 60.0, 12.5];
    g
}

fn left(g: &mut Game, from: V3, r: f32, to: V3) -> f32 {
    let Game { horde, c, rules, .. } = g;
    horde.loudness(&c.w, &rules.horde, from, r, to)
}

#[test]
fn open_ground_keeps_the_radius_from_the_data() {
    let mut g = house();
    for s in [Sound::Steps, Sound::Stomp, Sound::Hammer, Sound::Window, Sound::Siren] {
        let r = g.rules.sound(s).radius;
        let from = at(-55, G + 1, 30);
        let to = |d: f32| [from[0] + d, from[1], from[2]];
        assert!(left(&mut g, from, r, to(r - 1.0)) > 0.0, "{s:?}: в {} клетках не слышно", r - 1.0);
        assert_eq!(left(&mut g, from, r, to(r + 1.0)), 0.0, "{s:?}: слышно дальше радиуса");
    }
}

/// N-01: шум на четвёртом этаже за закрытой дверью слышен на лестнице, но не на улице в тридцати клетках.
#[test]
fn closed_flat_is_heard_on_the_stairs_and_not_down_the_street() {
    let mut g = house();
    let r = g.rules.sound(Sound::Window).radius;
    let room = at(10, floor(3), 6);
    let (stairs, street) = (at(3, floor(3), 7), at(W + 30, G + 1, 6));
    let shut = left(&mut g, room, r, stairs);
    assert!(shut > 3.0, "на лестнице осталось {shut}");
    assert_eq!(left(&mut g, room, r, street), 0.0, "слышно на улице");
    g.c.w.set_door(door(3), B::DoorOpen);
    let open = left(&mut g, room, r, stairs);
    assert!(open > shut + 5.0, "открытая дверь: {open}, закрытая: {shut}");
}

/// Закрытая дверь прячет: шагов за ней не слышно, топот слышно вдвое ближе.
#[test]
fn closing_the_door_hides_steps() {
    let mut g = house();
    let (steps, stomp) = (g.rules.sound(Sound::Steps).radius, g.rules.sound(Sound::Stomp).radius);
    let (room, stairs) = (at(HALL + 2, floor(2), 6), at(HALL - 2, floor(2), 6));
    assert_eq!(left(&mut g, room, steps, stairs), 0.0, "шаги слышно за дверью");
    let shut = left(&mut g, room, stomp, stairs);
    g.c.w.set_door(door(2), B::DoorOpen);
    assert!(left(&mut g, room, steps, stairs) > 0.0, "шагов не слышно и в открытую дверь");
    let open = left(&mut g, room, stomp, stairs);
    assert!(shut > 0.0 && open > shut + 4.0, "топот: дверь закрыта {shut}, открыта {open}");
}

#[test]
fn floors_and_walls_eat_more_than_doors_and_loud_sounds_pass_them() {
    let mut g = house();
    let (stomp, shot) = (g.rules.sound(Sound::Stomp).radius, g.rules.sound(Sound::Shot).radius);
    let room = at(13, floor(2), 6);
    let (below, stairs) = (at(13, floor(1), 6), at(HALL - 3, floor(2), 6));
    assert!(left(&mut g, room, stomp, below) < 2.0, "топот соседа сверху слышно в полную силу");
    // Выстрел в запертой квартире слышит вся лестница, соседи и улица.
    for (p, who) in [(below, "этажом ниже"), (stairs, "на лестнице"), (at(W + 25, G + 1, 6), "на улице под окном"), (at(-25, G + 1, 6), "за домом")] {
        let v = left(&mut g, room, shot, p);
        assert!(v > 5.0 && v < shot, "выстрел {who}: {v}");
    }
    // Через выбитое окно на улицу выходит больше.
    let street = at(W + 20, G + 1, 6);
    let glass = left(&mut g, room, shot, street);
    (0..2).for_each(|y| g.c.w.set([window(2)[0], window(2)[1] + y, window(2)[2]], B::Air));
    assert!(left(&mut g, room, shot, street) > glass + 5.0);
}

/// Звук с улицы в дом идёт через окна и стены, а не мимо них.
#[test]
fn sounds_from_the_street_come_in_through_the_window() {
    let mut g = house();
    let r = g.rules.sound(Sound::Siren).radius;
    let (street, room) = (at(W + 6, G + 1, 6), at(W - 3, floor(0), 6));
    let shut = left(&mut g, street, r, room);
    (0..2).for_each(|y| g.c.w.set([window(0)[0], window(0)[1] + y, window(0)[2]], B::Air));
    let open = left(&mut g, street, r, room);
    assert!(shut > 0.0 && open > shut + 4.0, "окно закрыто {shut}, выбито {open}");
}

// Тела.

fn env<R>(g: &mut Game, f: impl FnOnce(&mut Horde, &mut Env) -> R) -> R {
    let Game { horde, c, nav, links, boards, rng, events, fx, time, rules, .. } = g;
    f(horde, &mut Env { city: c, nav, links, boards, rng, events, fx, time: *time, tune: &rules.horde })
}
/// Город без людей рядом и без своих шумов.
fn still() -> Game {
    still_in(3)
}
fn still_in(seed: u64) -> Game {
    let mut g = Game::new(seed);
    g.players[0].p = [12.5, 60.0, 12.5];
    g.stray = g.stray.silent();
    // Человек далеко, но тело ходит обычным шагом, как рядом с ним.
    g.rules.horde.away = f32::INFINITY;
    g
}
fn step(g: &mut Game) {
    g.time += DT;
    env(g, |h, e| h.step(e, &[], DT));
}
/// Тело на просторной улице; остальные мертвы, кроме первых keep.
fn street(g: &mut Game, keep: usize) -> V3 {
    // Вокруг свободно, и по всей полосе можно пройти: в кювете или за забором тело до места не доберётся.
    let clear = |p: V3| (-12..=12).all(|x| {
        let c = [p[0] as i32 + x, p[1] as i32, p[2] as i32];
        g.nav.at(c).is_some() && (0..30).all(|y| g.c.w.get([c[0], c[1] + y, c[2]]) == B::Air)
    });
    let k = g.horde.bodies.iter().position(|b| b.p[1] < (G + 2) as f32 && clear(b.p)).expect("тело на улице");
    g.horde.bodies.swap(0, k);
    g.horde.bodies.iter_mut().skip(keep).for_each(|b| b.mode = Mode::Dead);
    // Засада и слепые слышат дальше других, а слепые ещё и не видят следов.
    g.horde.bodies.iter_mut().for_each(|b| b.breed = Breed::Plain);
    g.horde.groups.iter_mut().for_each(|g| g.task = Task::Rest);
    g.horde.bodies[0].p
}
fn looks(b: &Body) -> bool {
    matches!(b.mode, Mode::Look { .. })
}

/// Z-05: тихий звук — тело только поворачивается, второй подряд — идёт посмотреть, громкий — бежит.
#[test]
fn reaction_grows_with_loudness() {
    let mut g = still();
    let p = street(&mut g, 1);
    let act = g.rules.horde.hearing.act;
    let from = [p[0] + 10.0, p[1], p[2]];
    let r = |left: f32| 10.2 + left;
    g.noise(from, Sound::Vault, r(act.check.from * 0.5));
    assert!(!looks(&g.horde.bodies[0]), "на шорох уже идёт");
    (0..40).for_each(|_| step(&mut g));
    let b = &g.horde.bodies[0];
    let side = math::sin(b.yaw - math::atan2(-1.0, 0.0)).abs();
    assert!(side < 0.3 && b.speed == 0.0, "не повернулось на звук: {side}");
    assert!(g.events.is_empty(), "о том, что показалось, улью не говорят");
    g.noise(from, Sound::Vault, r(act.check.from * 0.5));
    assert!(looks(&g.horde.bodies[0]), "второй шорох подряд не проверяет");

    let pace = |left: f32| {
        let mut g = still();
        let p = street(&mut g, 1);
        g.noise([p[0] + 10.0, p[1], p[2]], Sound::Window, r(left));
        let mut v = 0.0f32;
        for _ in 0..60 {
            step(&mut g);
            v = v.max(g.horde.bodies[0].speed);
        }
        v
    };
    let (walk, run) = (pace(act.check.from + 2.0), pace(act.run.from + 2.0));
    assert!(walk > 0.0 && run > walk * 1.1, "проверяет {walk}, бежит {run}");
}

/// Тело не знает, кто шумел: на сигнализацию без человека сбегаются те же тела, что на выстрел такой же громкости.
#[test]
fn siren_calls_the_same_bodies_as_a_shot() {
    let who = |s: Sound| {
        let mut g = still();
        let p = street(&mut g, usize::MAX);
        g.noise(p, s, 90.0);
        (0..90).for_each(|_| step(&mut g));
        g.horde.bodies.iter().enumerate().filter(|(_, b)| looks(b)).map(|(i, _)| i).collect::<Vec<_>>()
    };
    let (siren, shot) = (who(Sound::Siren), who(Sound::Shot));
    assert_eq!(siren, shot);
    assert!(shot.len() >= 8, "на выстрел рядом сбежалось {}", shot.len());
}

/// Z-04: чем больше стен, тем хуже понятно, где шумели.
#[test]
fn walls_blur_the_place() {
    let blur = |inside: bool| {
        let mut g = house();
        let n = g.rules.sound(Sound::Shot).radius;
        let from = if inside { at(13, floor(2), 6) } else { at(W + 1, G + 1, 6) };
        (n - left(&mut g, from, n, at(W + 25, G + 1, 6))) * g.rules.horde.hearing.blur
    };
    let (open, walls) = (blur(false), blur(true));
    assert!(walls > open + 1.5, "на открытом месте ошибка {open}, из запертой квартиры {walls}");
}

/// Z-06: каждый след замечают с расстояния из hearing.ron, не дальше, и о нём узнаёт улей.
#[test]
fn every_trace_is_found_and_told() {
    let m = Game::new(3).rules.horde.hearing.marks;
    for (kind, far) in [(Clue::Window, m.window), (Clue::Boards, m.boards), (Clue::Blood, m.blood), (Clue::Shells, m.shells)] {
        for (d, sees) in [(far - 1.0, true), (far + 2.0, false)] {
            let mut g = still();
            let p = street(&mut g, 1);
            let c = cell([p[0] + d, p[1], p[2]]);
            g.horde.traces.leave(kind, c, g.time);
            // Одна проверка за секунду; тело на месте.
            for _ in 0..31 {
                g.horde.bodies[0].p = p;
                step(&mut g);
            }
            assert_eq!(looks(&g.horde.bodies[0]), sees, "{kind:?} в {d} клетках");
            (0..60).filter(|_| sees).for_each(|_| step(&mut g));
            let told = g.events.iter().any(|e| matches!(e, Event::Trace { at, what, .. } if *at == c && what == kind.name()));
            assert_eq!(told, sees, "{kind:?}: весть улью");
            assert_eq!(g.horde.traces.marks.is_empty(), sees, "{kind:?}: найденный след остался лежать");
        }
    }
}

/// По каплям крови тело доходит до того, кто ушёл далеко за предел видимости следа.
#[test]
fn blood_leads_to_the_wounded() {
    // Улица в каждом городе своя: где-то след обрывается за углом, но чаще тело доходит.
    let left: Vec<f32> = (3..=5).map(|seed| {
        let mut g = still_in(seed);
        let p = street(&mut g, 1);
        for k in 1..=4 {
            g.horde.traces.leave(Clue::Blood, cell([p[0] + 3.0 * k as f32, p[1], p[2]]), g.time + k as f32);
        }
        let end = [p[0] + 12.0, p[1], p[2]];
        let mut best = f32::INFINITY;
        for _ in 0..1200 {
            step(&mut g);
            best = best.min(dist(g.horde.bodies[0].p, end));
        }
        best
    }).collect();
    assert!(left.iter().filter(|d| **d < 3.0).count() >= 2, "до последнего пятна осталось {left:?}");
}

/// Следы оставляет сам человек: стреляет, истекает кровью, снимает доски, бьёт окно.
#[test]
fn a_human_leaves_traces() {
    let mut g = still();
    let has = |g: &Game, k: Clue| g.horde.traces.marks.iter().any(|m| m.kind == k);
    g.players[0].p = mid(g.c.start);
    g.players[0].health.wounds.push(Wound { part: Part::ArmL, kind: Hurt::Cut, size: 0.7, dressed: false, tied: 0.0 });
    g.step(DT, &[]);
    assert!(has(&g, Clue::Blood), "крови нет");
    assert!(!has(&g, Clue::Window) && !has(&g, Clue::Shells) && !has(&g, Clue::Boards));
}

// Город.

/// N-04: без людей город шумит сам, ночью чаще, и улей ходит это проверять. Одинаково на любой машине.
#[test]
fn the_city_makes_noise_and_the_hive_goes_to_check() {
    let play = |seed: u64, clock: f32| {
        let mut g = Game::new(seed);
        // Втрое чаще, чем в игре: за пять минут видно то же, что за четверть часа.
        g.rules.stray.every /= 3.0;
        let (mut heard, mut went) = (0, 0);
        for _ in 0..6000 {
            g.clock = clock;
            (g.players[0].p, g.players[0].hp) = ([12.5, 60.0, 12.5], 100.0);
            g.step(0.05, &[]);
            g.fx.clear();
            heard += g.events.drain(..).filter(|e| matches!(e, Event::Noise { .. })).count();
            went = went.max(g.horde.bodies.iter().filter(|b| looks(b)).count());
        }
        (heard, went, g.pulse().value())
    };
    // За пять минут в одном городе днём может нашуметь больше, поэтому сравнивают несколько.
    let all = std::thread::scope(|s| {
        let run = |seed: u64, h: f32| s.spawn(move || play(seed, h));
        [(3, 1.0), (3, 1.0), (4, 1.0), (5, 1.0), (3, 12.0), (4, 12.0), (5, 12.0)].map(|(k, h)| run(k, h)).map(|t| t.join().expect("партия"))
    });
    assert_eq!(all[0], all[1], "две одинаковые партии разошлись");
    let sum = |v: &[(usize, usize, u64)]| v.iter().map(|n| n.0).sum::<usize>();
    let (night, day) = (sum(&all[1..4]), sum(&all[4..]));
    println!("вестей о шуме ночью {night}, днём {day}");
    assert!(night > day && day > 0 && all[1..4].iter().all(|n| n.1 >= 2), "{all:?}");
}

/// Каждому шуму из stray.ron в городе находится место, и видов не меньше десяти.
#[test]
fn every_city_noise_has_a_place() {
    let mut g = still();
    g.horde.bodies.iter_mut().for_each(|b| b.mode = Mode::Dead);
    let kinds = g.rules.stray.kinds.clone();
    assert!(kinds.len() >= 10);
    for k in kinds {
        // Из города убраны все шумы, кроме этого.
        g.rules.stray = rules::StrayRules { every: 0.1, night: 1.0, storm: 1.0, kinds: vec![k.clone()] };
        g.stray = Stray::new(7, &g.rules);
        g.fx.clear();
        for _ in 0..60 {
            (g.players[0].p, g.players[0].hp) = ([12.5, 60.0, 12.5], 100.0);
            g.step(0.05, &[]);
        }
        let mut places: Vec<Cell> = g.fx.iter().filter(|f| f.0 == k.fx).map(|f| cell(f.1)).collect();
        places.sort();
        places.dedup();
        assert!(places.len() >= 3, "{}: мест за 3 секунды {}", k.label, places.len());
    }
}
