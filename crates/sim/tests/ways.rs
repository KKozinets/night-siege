//! Способы войти (B-06…B-11): каждый из data/ways.ron работает в настоящем городе, у каждого своё время, шум и инструмент.
use sim::*;
use world::{B, Cell, G, NONE, V3, World, cell, dist, math, mid};

const DT: f32 = 0.05;
const SIDES: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

fn game(seed: u64) -> Game {
    let mut g = Game::new(seed);
    // Способы проверяются без погони: тела ставят отдельно там, где они нужны.
    g.horde.bodies.clear();
    g.horde.sleepers.clear();
    g
}
fn look(g: &Game, p: V3) -> Input {
    let e = g.players[0].eye();
    let v = [p[0] - e[0], p[1] - e[1], p[2] - e[2]];
    Input { yaw: math::atan2(-v[0], -v[2]), pitch: math::atan2(v[1], math::hypot(v[0], v[2])), ..Default::default() }
}
fn mid_of(c: Cell, y: f32) -> V3 {
    [c[0] as f32 + 0.5, c[1] as f32 + y, c[2] as f32 + 0.5]
}
/// Держать кнопку secs секунд; разовые нажатия — только на первом шаге.
fn act(g: &mut Game, i: Input, secs: f32) {
    g.step(DT, &[i]);
    let end = g.time + secs;
    while g.time < end {
        g.players[0].hp = 100.0;
        g.step(DT, &[Input { press: false, board: false, switch: false, item: None, trigger: false, attack: false, ..i }]);
    }
}
/// Навести взгляд и дать партии один шаг: подсказка и преграда считаются по взгляду.
fn aim(g: &mut Game, p: V3) -> Input {
    let i = look(g, p);
    g.step(DT, &[i]);
    look(g, p)
}
fn stand(g: &mut Game, c: Cell) {
    g.players[0].p = mid(c);
    g.players[0].vy = 0.0;
    g.players[0].act = None;
}
/// Дверь квартиры такого вида и клетки по обе стороны: снаружи и внутри.
fn flat(g: &Game, b: B) -> (Cell, Cell, Cell) {
    let mut all: Vec<Cell> = g.c.flats.keys().copied().filter(|d| g.c.w.get(*d) == b).collect();
    all.sort_unstable();
    for d in all {
        for (x, z) in SIDES {
            let (hall, home) = ([d[0] + x, d[1], d[2] + z], [d[0] - x, d[1], d[2] - z]);
            let empty = |c: Cell| g.c.w.stand(c) && g.c.w.get(c) == B::Air;
            // Снаружи площадка подъезда: пол из плитки, внутри жилой пол.
            let tile = |c: Cell| g.c.w.get([c[0], c[1] - 1, c[2]]) == B::Tile;
            // Пролом к соседям или дверь на балкон мешают понять, с какой стороны квартира.
            if empty(hall) && empty(home) && tile(hall) && !tile(home) && g.c.sides(d, |c| g.roofed(c)) == Some((home, hall)) {
                return (d, hall, home);
            }
        }
    }
    panic!("в городе нет двери {b:?}");
}
fn n_of(g: &Game, gate: Gate, by: By) -> usize {
    g.rules.ways.list.iter().position(|w| w.gates.contains(&gate) && w.by == by).expect("способ описан в ways.ron")
}
/// Открыть этим способом: выбрать его кнопкой, держать, сколько положено, и ни на миг меньше.
fn force(g: &mut Game, at: Cell, y: f32, gate: Gate, by: By) {
    let n = n_of(g, gate, by);
    let p = mid_of(at, y);
    let i = aim(g, p);
    assert_eq!(g.gate(0), Some((at, gate)), "{:?}", g.hint(0));
    let all = g.ways(0, at, gate);
    assert!(all.contains(&n), "{gate:?} {by:?} недоступен: {all:?}");
    for _ in 0..all.len() {
        if g.way(0, &all) != Some(n) {
            act(g, Input { switch: true, ..i }, 0.1);
        }
    }
    assert_eq!(g.way(0, &all), Some(n));
    let hint = g.hint(0).unwrap();
    assert!(hint.contains(&g.rules.ways.list[n].how), "{hint}");
    let (secs, was) = (g.rules.ways.list[n].secs, g.c.w.get(at));
    act(g, Input { hold: true, ..i }, secs - 0.3);
    assert_eq!(g.c.w.get(at), was, "{gate:?} {by:?} быстрее, чем {secs} с");
    act(g, Input { hold: true, ..i }, 0.6);
    assert_ne!(g.c.w.get(at), was, "{gate:?} {by:?} не сработал за {secs} с");
}

#[test]
fn every_tool_opens_a_wooden_door() {
    let mut g = game(5);
    let (door, hall, _) = flat(&g, B::Locked);
    for (by, ajar) in [(By::Tool(Item::Pick), false), (By::Tool(Item::Crowbar), false), (By::Tool(Item::Sledge), true), (By::Tool(Item::Axe), true), (By::Hands, true)] {
        g.c.w.set_door(door, B::Locked);
        if let By::Tool(i) = by {
            g.players[0].put(i, 1, None);
        }
        stand(&mut g, hall);
        force(&mut g, door, 1.0, Gate::Lock, by);
        assert_eq!(g.c.w.get(door), if ajar { B::DoorOpen } else { B::Door }, "{by:?}");
        // Выломанная дверь остаётся открытой, и улей может это заметить.
        assert_eq!(g.horde.traces.doors.contains(&door), ajar);
        g.horde.traces.doors.clear();
    }
    // У способов разное время и разный шум, силой всегда громче.
    let of = |by: By| &g.rules.ways.list[n_of(&g, Gate::Lock, by)];
    let (pick, bar, sledge, hands) = (of(By::Tool(Item::Pick)), of(By::Tool(Item::Crowbar)), of(By::Tool(Item::Sledge)), of(By::Hands));
    assert!(pick.noise < bar.noise && bar.noise < sledge.noise && sledge.secs < bar.secs && bar.secs < hands.secs);
}

/// Ключ из-под коврика: бирка, запись в журнале, дверь открывается и запирается за собой.
#[test]
fn key_from_under_the_mat() {
    let mut g = game(5);
    let mut mats: Vec<(Cell, Cell)> = g.keys.iter().filter(|(at, _)| g.c.w.get(**at) == B::Mat).map(|(at, d)| (*at, d[0])).collect();
    mats.sort_unstable();
    let (mat, door, back) = mats
        .into_iter()
        .find_map(|(m, d)| {
            // Шаг назад от коврика, чтобы на него можно было посмотреть.
            let b = [2 * m[0] - d[0], m[1], 2 * m[2] - d[2]];
            (g.c.w.stand(b) && g.c.w.get(b) == B::Air).then_some((m, d, b))
        })
        .expect("ключ под ковриком есть");
    stand(&mut g, back);
    let i = aim(&mut g, mid_of(mat, 0.0));
    assert_eq!(g.hint(0).as_deref(), Some("Держите E: посмотреть под ковриком"));
    act(&mut g, Input { hold: true, ..i }, 1.2);
    assert_eq!((g.c.w.get(mat), &g.players[0].keys[..]), (B::Air, &[door][..]));
    let n = g.c.flats[&door];
    assert!(g.players[0].journal.iter().any(|j| j.0.contains(&format!("«{n}»")) && j.1 == Some(door)), "{:?}", g.players[0].journal);
    stand(&mut g, mat);
    let gate = if g.c.w.get(door) == B::SteelLocked { Gate::Steel } else { Gate::Lock };
    force(&mut g, door, 1.0, gate, By::Key);
    let i = aim(&mut g, mid_of(door, 1.0));
    act(&mut g, Input { press: true, ..i }, 0.2);
    assert!(g.c.w.get(door).ajar());
    assert!(g.c.w.get(door).opened() == g.c.w.get(door));
    let p = mid_of(door, 1.0);
    let i = aim(&mut g, p);
    if g.gate(0).is_none() && g.target(0).is_some_and(|t| t.1.ajar()) {
        assert_eq!(g.hint(0).as_deref(), Some("E: закрыть на ключ"));
        act(&mut g, Input { press: true, ..i }, 0.2);
        assert!(g.c.w.get(door).locked());
    }
}

/// Ключи в ящиках: у соседей, в почте, у тела, в багажнике. Нашёл один раз — второй раз его там нет.
#[test]
fn keys_lie_in_boxes() {
    let mut g = game(5);
    let mut all: Vec<(Cell, Vec<Cell>)> = g.keys.iter().filter(|(at, _)| g.c.w.get(**at).loot()).map(|(a, d)| (*a, d.clone())).collect();
    all.sort();
    let mut seen = std::collections::BTreeSet::new();
    for (at, doors) in all {
        let b = g.c.w.get(at);
        if !matches!(b, B::Mail | B::Remains) || seen.contains(&b) {
            continue;
        }
        let Some(by) = SIDES.iter().map(|(x, z)| [at[0] + x, at[1], at[2] + z]).find(|c| g.c.w.stand(*c) && g.c.w.get(*c) == B::Air) else { continue };
        stand(&mut g, by);
        let i = aim(&mut g, mid_of(at, 0.4));
        assert!(g.hint(0).is_some_and(|h| h.contains(b.name())), "{b:?}: {:?}", g.hint(0));
        let had = g.players[0].journal.len();
        let search = g.rules.loot.search;
        act(&mut g, Input { hold: true, ..i }, search + 0.3);
        assert!(doors.iter().all(|d| g.players[0].keys.contains(d)), "{b:?}");
        assert!(g.players[0].journal.len() > had);
        let had = g.players[0].journal.len();
        act(&mut g, Input { hold: true, ..i }, search + 0.3);
        assert_eq!(g.players[0].journal.len(), had, "ключ нашёлся дважды");
        seen.insert(b);
    }
    assert_eq!(seen.len(), 2, "проверены почта и тело: {seen:?}");
}

/// К оружейной в участке ключа нет, поэтому подсказка про него молчит.
#[test]
fn police_armoury_asks_for_a_pick() {
    let mut g = game(5);
    let r = g.c.police().expect("участок есть").r;
    let door = (r.x0..=r.x1).flat_map(|x| (r.z0..=r.z1).map(move |z| [x, G + 1, z])).find(|c| g.c.w.get(*c) == B::SteelLocked).expect("оружейная заперта");
    let hints: Vec<String> = world::TURNS.iter().filter_map(|t| {
        let at = [door[0] + t[0], door[1], door[2] + t[2]];
        g.c.w.stand(at).then(|| {
            stand(&mut g, at);
            aim(&mut g, mid_of(door, 1.0));
            g.hint(0).unwrap_or_default()
        })
    }).collect();
    assert!(hints.iter().any(|h| h.contains("Нужна отмычка, иначе только взрывчатка")), "{hints:?}");
}

#[test]
fn iron_door_needs_a_key_a_pick_or_a_charge() {
    let mut g = game(5);
    let (door, hall, _) = flat(&g, B::SteelLocked);
    stand(&mut g, hall);
    // С топором, кувалдой и монтировкой делать нечего, и это видно заранее.
    for i in [Item::Axe, Item::Sledge, Item::Crowbar] {
        g.players[0].put(i, 1, None);
    }
    let i = aim(&mut g, mid_of(door, 1.0));
    let hint = g.hint(0).unwrap();
    assert!(hint.contains("Нужен ключ или отмычка") && hint.contains("взрывчатка"), "{hint}");
    act(&mut g, Input { hold: true, ..i }, 15.0);
    assert_eq!(g.c.w.get(door), B::SteelLocked);
    g.players[0].put(Item::Pick, 1, None);
    force(&mut g, door, 1.0, Gate::Steel, By::Tool(Item::Pick));
    assert_eq!(g.c.w.get(door), B::Steel);
    // Заперли снова: открывает заряд.
    g.c.w.set_door(door, B::SteelLocked);
    charge(&mut g, hall);
    assert_eq!(g.c.w.get(door), B::SteelOpen);
}
/// Поставить заряд в этой клетке, отойти и взорвать.
fn charge(g: &mut Game, at: Cell) {
    stand(g, at);
    g.players[0].put(Item::Charge, 1, None);
    let i = Input { yaw: g.players[0].yaw, ..Default::default() };
    act(g, Input { item: Some(Item::Charge), ..i }, 5.3);
    assert_eq!(g.traps.len(), 1, "заряд стоит");
    let home = g.c.start;
    stand(g, home);
    // Пульт достаёт на 150 клеток, поэтому на время проверки связь без ограничений.
    let spec = g.rules.bombs.traps.get_mut(&Item::Charge).unwrap();
    if let sim::rules::TrapKind::Remote { range, .. } = &mut spec.kind {
        *range = 1e9;
    }
    act(g, Input { trigger: true, ..i }, 0.2);
    assert!(g.traps.is_empty(), "заряд взорвался");
}

/// Заваренный гараж и заложенная кладовая: руками никак, заряд открывает, и тогда туда дойдёт и улей.
#[test]
fn sealed_rooms_open_with_a_charge() {
    let mut g = game(5);
    for (kind, word) in [(B::Welded, "заварена"), (B::Bricked, "кирпичом")] {
        let door = *g.c.sealed.iter().find(|d| g.c.w.get(**d) == kind).expect("запечатанное место есть");
        let side = |g: &Game, open: bool| SIDES.iter().map(|(x, z)| [door[0] + x, door[1], door[2] + z]).find(|c| g.nav.at(*c).is_some_and(|n| g.main(n) == open));
        let (out, inn) = (side(&g, true).expect("подход к двери"), side(&g, false).expect("за дверью комната"));
        stand(&mut g, out);
        let i = aim(&mut g, mid_of(door, 1.0));
        let hint = g.hint(0).unwrap();
        assert!(hint.contains(word) && hint.contains("взрывчатка"), "{hint}");
        g.players[0].put(Item::Sledge, 1, None);
        g.players[0].wield(Item::Sledge, None);
        g.players[0].swing = 0.0;
        act(&mut g, Input { hold: true, ..i }, 6.0);
        assert_eq!(g.c.w.get(door), kind);
        charge(&mut g, out);
        assert_eq!(g.c.w.get(door), B::Air);
        assert!(g.main(g.nav.at(inn).unwrap()), "внутрь ведёт дорога и для тел");
        assert!(g.nav.at(door).is_some());
    }
    // Ничего обязательного за железом и кладкой нет.
    assert!(g.c.guarded.iter().all(|b| !g.loot[b].contains(&Item::Key)));
}

/// Окно с улицы: незапертое открывается рукой, запертое тихо выдавливают через скотч, изнутри любое распахивают.
#[test]
fn windows_open_quietly() {
    let mut g = game(5);
    let pane = |w: &World, c: Cell| w.get(c) == B::Glass && w.get([c[0], c[1] + 1, c[2]]) == B::Glass && w.get([c[0], c[1] - 1, c[2]]).solid() && w.get([c[0], c[1] - 1, c[2]]) != B::Glass;
    let (mut free, mut shut) = (None, None);
    let mut places: Vec<_> = g.c.places.iter().map(|p| p.r).collect();
    places.truncate(400);
    for r in places {
        for x in r.x0..=r.x1 {
            for z in r.z0..=r.z1 {
                let c = [x, G + 2, z];
                if !pane(&g.c.w, c) {
                    continue;
                }
                for (a, b) in SIDES {
                    let (out, inn) = ([x + a, G + 1, z + b], [x - a, G + 1, z - b]);
                    let good = g.c.w.stand(out) && g.c.w.get(out) == B::Air && !g.roofed(out) && g.c.w.stand(inn) && g.c.w.get(inn) == B::Air && g.c.w.get([inn[0], G, inn[2]]).floor();
                    if good {
                        *(if g.unlatched(c) { &mut free } else { &mut shut }) = Some((c, out, inn));
                    }
                }
            }
        }
    }
    let (win, out, _) = free.expect("незапертое окно");
    stand(&mut g, out);
    force(&mut g, win, 0.8, Gate::Latch, By::Hands);
    assert_eq!(g.c.w.get(win), B::Sash);
    assert!(g.nav.at(win).is_some(), "в открытое окно лезут и тела");
    let i = aim(&mut g, mid_of(win, 0.8));
    act(&mut g, Input { press: true, ..i }, 0.2);
    assert_eq!(g.c.w.get(win), B::Glass);

    let (win, out, inn) = shut.expect("запертое окно");
    stand(&mut g, out);
    let i = aim(&mut g, mid_of(win, 0.8));
    assert!(g.hint(0).unwrap().starts_with("Удар: разбить окно"), "{:?}", g.hint(0));
    act(&mut g, Input { hold: true, ..i }, 3.0);
    assert_eq!(g.c.w.get(win), B::Glass);
    // Изнутри ручка поворачивается.
    stand(&mut g, inn);
    force(&mut g, win, 0.8, Gate::Latch, By::Hands);
    let i = aim(&mut g, mid_of(win, 0.8));
    act(&mut g, Input { press: true, ..i }, 0.2);
    // Скотч: тише, чем разбить, и одного мотка хватает на несколько окон.
    stand(&mut g, out);
    g.players[0].put(Item::Tape, 1, Some(Thing::new(Item::Tape)));
    force(&mut g, win, 0.8, Gate::Pane, By::Tool(Item::Tape));
    assert_eq!(g.c.w.get(win), B::Air);
    assert_eq!(g.players[0].has(Item::Tape), 1);
    assert!(g.players[0].things().any(|t| t.item == Item::Tape && t.wear < 0.99));
    assert!(g.rules.ways.list[n_of(&g, Gate::Pane, By::Tool(Item::Tape))].noise * 3.0 < g.rules.sound(Sound::Window).radius);
    assert!(!g.fx.iter().any(|f| f.0 == world::Fx::Glass), "звона не было");
}

/// Перегородку пробивает кувалда, несущую стену только заряд.
#[test]
fn walls_give_way() {
    let mut g = game(5);
    let (door, hall, home) = flat(&g, B::Locked);
    // Стена рядом с дверью: сбоку от неё та же площадка и та же квартира.
    let d = [door[0] - hall[0], door[2] - hall[2]];
    let along = [d[1].abs(), d[0].abs()];
    let find = |g: &Game| {
        (1..6).flat_map(|k| [k, -k]).find_map(|k| {
            let at = |c: Cell| [c[0] + along[0] * k, c[1], c[2] + along[1] * k];
            let ok = (0..2).all(|h| g.c.w.get([at(door)[0], door[1] + h, at(door)[2]]) == B::Wallpaper) && g.c.w.stand(at(hall)) && g.c.w.get(at(hall)) == B::Air;
            ok.then(|| (at(door), at(hall), at(home)))
        })
    };
    let (wall, out, _) = find(&g).expect("рядом с дверью перегородка");
    stand(&mut g, out);
    g.players[0].put(Item::Sledge, 1, None);
    g.players[0].select(8);
    aim(&mut g, mid_of(wall, 1.0));
    assert_eq!(g.gate(0), None, "без кувалды в руках стену не предлагают ломать");
    g.players[0].wield(Item::Sledge, None);
    g.players[0].swing = 0.0;
    force(&mut g, wall, 1.0, Gate::Partition, By::Tool(Item::Sledge));
    assert!((0..2).all(|h| g.c.w.get([wall[0], wall[1] + h, wall[2]]) == B::Air));
    assert!(g.nav.at(wall).is_some_and(|n| g.nav.near[n as usize].iter().any(|m| *m != NONE)), "через пролом ведёт дорога");
    // Кирпич и панель кувалде не поддаются.
    for (c, b) in g.c.w.blocks().filter(|(c, b)| c[1] == G + 2 && b.bearing() && !matches!(b, B::Concrete | B::Log | B::Metal | B::Burnt)).collect::<Vec<_>>() {
        let Some((x, z)) = SIDES.iter().find(|(x, z)| { let o = [c[0] + x, G + 1, c[2] + z]; g.c.w.stand(o) && g.c.w.get(o) == B::Air && g.nav.at(o).is_some_and(|n| g.main(n)) && (0..2).all(|h| g.c.w.get([c[0], G + 1 + h, c[2]]) == b) }) else { continue };
        let out = [c[0] + x, G + 1, c[2] + z];
        stand(&mut g, out);
        aim(&mut g, mid_of(c, 0.5));
        assert_eq!(g.gate(0), None);
        charge(&mut g, out);
        assert_eq!(g.c.w.get([c[0], G + 1, c[2]]), B::Air, "заряд пробил {b:?}");
        return;
    }
    panic!("несущей стены не нашлось");
}

/// Дверь, закрытая из проёма, не оказывается внутри человека: его сдвигает на ближнюю сторону. Другого в проёме она не зажимает.
#[test]
fn closing_a_door_never_traps() {
    let mut g = game(5);
    let (door, hall, home) = flat(&g, B::Door);
    let d = [(home[0] - door[0]) as f32, (home[2] - door[2]) as f32];
    let shift = |s: f32| [door[0] as f32 + 0.5 + d[0] * s, door[1] as f32, door[2] as f32 + 0.5 + d[1] * s];
    let mut shut = 0;
    for s in [-0.7, -0.3, 0.0, 0.3, 0.7] {
        // Смотрит на створку сверху вниз и из проёма, и с порога.
        for pitch in [-1.5, -1.2, -0.8, 0.0] {
            for side in [1.0f32, -1.0] {
                g.c.w.set_door(door, B::DoorOpen);
                g.players[0].p = shift(s);
                g.players[0].vy = 0.0;
                let i = Input { yaw: math::atan2(-d[0] * side, -d[1] * side), pitch, ..Default::default() };
                g.step(DT, &[i]);
                g.step(DT, &[Input { press: true, ..i }]);
                if g.c.w.get(door) != B::DoorOpen {
                    shut += 1;
                    let p = g.players[0].p;
                    let to = (p[0] - door[0] as f32 - 0.5) * d[0] + (p[2] - door[2] as f32 - 0.5) * d[1];
                    let off = to.abs();
                    assert!(off > 0.8, "закрылась на человеке: стоял {s}, теперь {off}");
                    assert!(s == 0.0 || (off - s.abs()) < 0.7, "вытолкнуло не на ближнюю сторону: {s} -> {off}");
                    // И он может уйти от двери в ту сторону, где оказался: из середины проёма это любая.
                    let go = Input { yaw: math::atan2(-d[0] * to.signum(), -d[1] * to.signum()), go: [0.0, 1.0], ..Default::default() };
                    (0..4).for_each(|_| g.step(DT, &[go]));
                    assert!(dist(g.players[0].p, p) > 0.2, "застрял у двери: {s}");
                }
            }
        }
    }
    assert!(shut >= 5, "из проёма дверь закрыть не удалось ни разу: {shut}");
    // Товарищ в проёме: дверь остаётся открытой, а закрывающему сказано почему.
    let mate = g.join().expect("место есть");
    g.c.w.set_door(door, B::DoorOpen);
    stand(&mut g, hall);
    g.players[mate].p = shift(0.6);
    let i = look(&g, mid_of(door, 1.0));
    g.step(DT, &[i, Input::default()]);
    g.step(DT, &[Input { press: true, ..i }, Input::default()]);
    assert_eq!(g.c.w.get(door), B::DoorOpen, "дверь закрылась на товарище");
    assert!(g.players[0].log.iter().any(|l| l.1.contains("в проёме стоят")), "{:?}", g.players[0].log);
    stand(&mut g, hall);
    g.players[mate].p = mid(home);
    let i = aim(&mut g, mid_of(door, 1.0));
    g.step(DT, &[Input { press: true, ..i }, Input::default()]);
    assert_eq!(g.c.w.get(door), B::Door, "свободная дверь не закрылась");
}

/// Шкаф к двери: снаружи её не открыть, пока шкаф не сдвинут, изнутри он отходит легко. Тело его опрокидывает, но не сразу.
#[test]
fn wardrobe_holds_the_door() {
    let mut g = game(5);
    let (door, hall, home) = flat(&g, B::Door);
    // Межкомнатные двери рядом не нужны: шкаф двигают к ближней.
    for (x, z) in (-6..=6).flat_map(|x| (-6..=6).map(move |z| (door[0] + x, door[2] + z))).filter(|c| *c != (door[0], door[2])) {
        for y in [door[1], door[1] + 1] {
            if g.c.w.get([x, y, z]) == B::Door && g.c.place_at([x, y, z]) == g.c.place_at(door) {
                g.c.w.set([x, y, z], B::Air);
            }
        }
    }
    // Шкаф ставим сами в трёх шагах от двери: обысканный и пустой.
    let nav = &g.nav;
    let near = nav.field(nav.at(home).unwrap(), 6);
    let mut rooms: Vec<Cell> = (0..nav.cells.len()).filter(|&n| (1..=4).contains(&near[n]) && nav.cells[n][1] == home[1]).map(|n| nav.cells[n]).collect();
    rooms.retain(|c| g.c.w.get(*c) == B::Air && (c[0] - door[0]) * (home[0] - door[0]) + (c[2] - door[2]) * (home[2] - door[2]) > 1 && g.c.w.get([c[0], c[1] - 1, c[2]]).floor());
    let (from, by) = rooms
        .iter()
        .find_map(|c| SIDES.iter().map(|(x, z)| [c[0] + x, c[1], c[2] + z]).find(|n| *n != home && rooms.contains(n) && dist(mid(*n), mid(home)) < dist(mid(*c), mid(home))).map(|n| (*c, n)))
        .expect("в прихожей есть место для шкафа");
    for h in 0..2 {
        g.c.w.set([from[0], from[1] + h, from[2]], B::Wardrobe);
    }
    g.loot.insert(from, vec![Item::Boards]);
    stand(&mut g, by);
    let i = aim(&mut g, mid_of(from, 1.0));
    act(&mut g, Input { board: true, ..i }, 4.0);
    assert_eq!(g.c.w.get(from), B::Wardrobe, "полный шкаф не сдвинуть");
    assert!(g.players[0].log.iter().any(|l| l.1.contains("обыщите")), "{:?}", g.players[0].log);
    g.opened.insert(from);
    g.loot.insert(from, vec![]);
    assert!(g.hint(0).unwrap().contains("B: подпереть им дверь"), "{:?}", g.hint(0));
    act(&mut g, Input { board: true, ..i }, 4.0);
    let now: Vec<Cell> = g.c.w.edits.iter().copied().filter(|c| g.c.w.get(*c) == B::Prop).collect();
    assert_eq!((g.c.w.get(from), g.c.w.get(home)), (B::Air, B::Prop), "дверь {door:?}, шкаф был {from:?}, теперь {now:?}, человек {by:?}");

    // Снаружи: дверь открывается, за ней шкаф.
    stand(&mut g, hall);
    let i = aim(&mut g, mid_of(door, 1.0));
    act(&mut g, Input { press: true, ..i }, 0.2);
    assert!(g.c.w.get(door).ajar());
    stand(&mut g, door);
    force(&mut g, home, 1.0, Gate::Prop, By::Hands);
    assert_ne!(g.c.w.get(home), B::Prop);

    // Тело ломится внутрь и опрокидывает шкаф за время между одной доской и железной дверью.
    for h in 0..2 {
        g.c.w.set([home[0], home[1] + h, home[2]], B::Prop);
        g.c.w.set([door[0], door[1] + h, door[2]], B::Door);
    }
    let all: Vec<Cell> = g.nav.cells.iter().copied().filter(|c| c[1] == home[1] && dist(mid(*c), mid(home)) < 6.0).collect();
    let far = all.into_iter().filter(|c| rooms.contains(c)).max_by(|a, b| dist(mid(*a), mid(home)).total_cmp(&dist(mid(*b), mid(home)))).unwrap();
    stand(&mut g, far);
    let mut other = Game::new(5);
    let mut b = other.horde.bodies.swap_remove(0);
    (b.group, b.breed) = (0, horde::Breed::Plain);
    g.horde.bodies.push(b);
    let n = g.nav.at(hall).unwrap();
    g.horde.put(0, mid(hall), n, 0);
    let t = g.time;
    while g.c.w.get(home) == B::Prop && g.time - t < 60.0 {
        g.players[0].hp = 1000.0;
        let b = &mut g.horde.bodies[0];
        (b.mode, b.target) = (Mode::Chase, Some(0));
        g.step(DT, &[Input::default()]);
        g.events.clear();
    }
    let held = g.time - t;
    println!("шкаф держал {held:.1} с");
    // Сила у каждого тела своя, поэтому границы с запасом.
    assert!((8.0..30.0).contains(&held), "шкаф держал {held} с");
}

/// Верёвка с крыши: спускаются до окон и до земли, потом её сматывают.
#[test]
fn rope_goes_down_the_wall() {
    let mut g = game(5);
    g.players[0].put(Item::Rope, 1, None);
    let mut roofs: Vec<(Cell, f32)> = vec![];
    for p in g.c.places.iter().filter(|p| p.kind == citygen::Kind::Flat && (3..=4).contains(&p.floors)) {
        let y = G + 1 + p.floors * world::FLOOR;
        for x in p.r.x0..=p.r.x1 {
            for z in p.r.z0..=p.r.z1 {
                let c = [x, y, z];
                if g.c.w.stand(c) && g.c.w.get(c) == B::Air && g.nav.at(c).is_some_and(|n| g.main(n)) && g.c.w.get([x, y - 1, z]) == B::Roof {
                    // Под стеной с этой стороны пусто до самой земли.
                    roofs.extend((0..4).filter(|k| { let d = [(0, -1), (-1, 0), (0, 1), (1, 0)][*k as usize]; (1..=2).any(|n| (G + 1..=y).all(|y| g.c.w.get([x + d.0 * n, y, z + d.1 * n]) == B::Air)) }).map(|k| (c, k as f32 * std::f32::consts::FRAC_PI_2)));
                }
            }
        }
    }
    let (at, yaw) = roofs
        .into_iter()
        .find(|(c, yaw)| {
            stand(&mut g, *c);
            g.step(DT, &[Input { yaw: *yaw, ..Default::default() }]);
            g.hint(0).as_deref() == Some("B: спустить верёвку")
        })
        .expect("есть край крыши, откуда спускаются");
    act(&mut g, Input { yaw, board: true, ..Default::default() }, 3.4);
    assert_eq!(g.players[0].has(Item::Rope), 0, "{:?}", g.players[0].log);
    let line: Vec<Cell> = g.c.w.blocks().filter(|b| b.1 == B::Rope).map(|b| b.0).collect();
    let (low, top) = (line.iter().map(|c| c[1]).min().unwrap(), line.iter().map(|c| c[1]).max().unwrap());
    assert!(line.len() as i32 == top - low + 1 && low <= G + 1 && top >= at[1], "{line:?}");
    // Перелезть через парапет и вниз.
    g.players[0].hp = 100.0;
    let mut t = 0.0;
    // Последний блок спрыгивают.
    while cell(g.players[0].p)[1] > low + 1 && t < 30.0 {
        let me = &g.players[0];
        let on = (me.p[0].floor() as i32, me.p[2].floor() as i32) == (line[0][0], line[0][2]);
        let i = if on { Input { yaw, pitch: -1.2, go: [0.0, 1.0], ..Default::default() } } else { let i = look(&g, mid_of([line[0][0], at[1], line[0][2]], 1.6)); Input { pitch: 0.0, go: [0.0, 1.0], jump: g.players[0].ground, ..i } };
        g.step(DT, &[i]);
        t += DT;
    }
    assert!(t < 30.0 && g.players[0].hp > 90.0, "спустился за {t:.0} с, здоровье {}", g.players[0].hp);
    // Наверху верёвку сматывают.
    stand(&mut g, at);
    let i = aim(&mut g, mid_of([line[0][0], top, line[0][2]], 0.1));
    assert_eq!(g.hint(0).as_deref(), Some("Держите E: смотать верёвку"), "{:?}", g.target(0));
    act(&mut g, Input { hold: true, ..i }, 2.3);
    assert_eq!((g.players[0].has(Item::Rope), g.c.w.blocks().filter(|b| b.1 == B::Rope).count()), (1, 0));
}

/// С крыши машины спрыгивают, а не проваливаются: пока ноги держит край, глаза остаются наверху, дальше человек падает.
#[test]
fn leaving_a_car_is_a_fall() {
    let mut w = World::empty();
    for x in 0..24 {
        for z in 0..8 {
            w.set([x, 20, z], B::Asphalt);
            for y in 21..23 {
                if (4..8).contains(&x) {
                    w.set([x, y, z], B::CarBody);
                }
            }
        }
    }
    let rules = Rules::standard();
    for (dt, run, hop) in [(DT, false, false), (DT, true, false), (DT, true, true), (1.0 / 60.0, false, false), (1.0 / 60.0, true, true)] {
        let mut me = Player::new([6.5, 23.0, 4.5], &rules);
        let eye = |p: &Player| p.p[1] + p.lift;
        let (mut was, mut left, mut t) = (eye(&me), None, 0.0);
        while t < 3.0 {
            let i = Input { yaw: -std::f32::consts::FRAC_PI_2, go: [0.0, 1.0], run, jump: hop && me.p[0] > 7.5 && me.ground, ..Default::default() };
            walk(&mut me, &w, &rules, dt, &i, &mut vec![]);
            t += dt;
            let now = eye(&me);
            // Быстрее свободного падения с двух блоков и прыжка глаза не опускаются.
            assert!(was - now <= 13.0 * dt, "шаг {dt}, бегом {run}, прыжком {hop}: глаза упали с {was} до {now} у x = {}", me.p[0]);
            if !me.ground && left.is_none() {
                left = Some(t);
            }
            if me.ground && left.is_some() && now < 21.1 {
                break;
            }
            was = now;
        }
        let fall = t - left.expect("сошёл с машины");
        assert!((0.3..1.2).contains(&fall) && (eye(&me) - 21.0).abs() < 0.01, "падал {fall} с, стоит на {}", eye(&me));
    }
}

/// По воде шаги слышно дальше.
#[test]
fn wading_is_loud() {
    let mut g = game(5);
    let wet: Vec<Cell> = g.c.w.blocks().filter(|b| b.1 == B::Puddle).map(|b| b.0).collect();
    let c = wet.iter().copied().find(|c| (1..4).all(|k| wet.contains(&[c[0] + k, c[1], c[2]]))).expect("затопленная комната");
    let mut loud = |c: Cell| {
        stand(&mut g, c);
        let mut out = vec![];
        let yaw = -std::f32::consts::FRAC_PI_2;
        let rules = Rules::standard();
        for _ in 0..12 {
            walk(&mut g.players[0], &g.c.w, &rules, DT, &Input { yaw, go: [0.0, 1.0], ..Default::default() }, &mut out);
        }
        g.players[0].step = 0.0;
        out.iter().filter_map(|m| if let Made::Noise(_, _, r) = m { Some(*r) } else { None }).fold(0.0, f32::max)
    };
    let r = loud(c);
    let steps = Rules::standard();
    assert!((r - steps.sound(Sound::Steps).radius * steps.ways.splash).abs() < 0.01, "шаг по воде слышно на {r}");
}

/// Где лежат ключи, решает тайна партии: города одинаковые, а ключи и записки на дверях разные. Записки говорят правду.
#[test]
fn keys_are_a_secret_of_the_party() {
    for seed in [1, 5] {
        let start = |secret: u64| Game::start_secret(Setup::new(seed, &Rules::standard()), Rules::standard(), secret).unwrap();
        let all = [start(11), start(12)];
        assert!(start(11).keys == all[0].keys && start(11).signs == all[0].signs);
        assert_eq!(all[0].origin, all[1].origin);
        let same = all[0].keys.iter().filter(|(at, d)| all[1].keys.get(*at) == Some(*d)).count();
        assert!(same * 2 < all[0].keys.len(), "сид {seed}: {same} ключей из {} на тех же местах", all[0].keys.len());
        for g in &all {
            let locked = g.c.flats.keys().filter(|d| g.c.w.get(**d).locked()).count();
            let keyed: world::Set<Cell> = g.keys.values().flatten().copied().collect();
            let part = keyed.len() as f32 / locked as f32;
            let of = |b: B| g.keys.keys().filter(|c| g.c.w.get(**c) == b).count();
            println!("сид {seed}: заперто {locked}, с ключом {:.0}%: коврик {}, почта {}, тело {}, багажник {}, всего мест {}, записок {}", part * 100.0, of(B::Mat), of(B::Mail), of(B::Remains), of(B::Trunk), g.keys.len(), g.signs.len());
            assert!((0.3..=0.55).contains(&part), "сид {seed}: ключ есть у {:.0}% запертых квартир", part * 100.0);
            assert!([B::Mat, B::Mail, B::Remains, B::Trunk].iter().all(|b| of(*b) > 0));
            for (at, doors) in &g.keys {
                assert!(!doors.is_empty() && !g.bare(*at) && !g.c.guarded.contains(at));
                assert!(doors.iter().all(|d| g.c.w.get(*d).locked()));
            }
            let texts: std::collections::HashSet<&String> = g.signs.values().collect();
            assert!(texts.len() == g.signs.len() && g.signs.len() >= 6);
            for (door, text) in &g.signs {
                let at: Vec<Cell> = g.keys.iter().filter(|k| k.1.contains(door)).map(|k| *k.0).collect();
                let has = |b: B| at.iter().any(|c| g.c.w.get(*c) == b);
                // Номер соседней квартиры из записки — та, в чьём ящике ключ.
                let flat = text.split(|c: char| !c.is_ascii_digit()).find_map(|n| n.parse::<u32>().ok());
                let said = if let Some(n) = flat {
                    g.c.hiding.iter().flat_map(|h| &h.open).any(|o| o.1 == n && o.2.iter().any(|b| at.contains(b)))
                } else if text.contains("почтов") {
                    has(B::Mail)
                } else if text.contains("багажник") {
                    has(B::Trunk)
                } else if text.contains("ковриком") || text.contains("где всегда") {
                    has(B::Mat)
                } else {
                    has(B::Remains)
                };
                assert!(said, "сид {seed}: записка врёт: {text}");
            }
        }
    }
}

/// Ключ от оружейной лежит там, где сказано в записке: дома у Лизуна и в штабе. Подходит к обеим дверям.
#[test]
fn armory_keys_are_where_the_note_says() {
    for seed in 1..=6 {
        let mut g = game(seed);
        g.horde.bodies.clear();
        let spots = g.c.field.keys.clone();
        assert_eq!(spots.len(), 2, "сид {seed}: {spots:?}");
        let magneto: Vec<Cell> = g.c.field.relics.iter().filter(|r| matches!(r.room, citygen::Room::Flat(_))).map(|r| r.at).collect();
        assert!(magneto.iter().any(|m| spots.iter().any(|s| m[1] == s[1] && (m[0] - s[0]).abs() + (m[2] - s[2]).abs() < 14)), "сид {seed}: ключ рядом с магнето");
        assert!(spots.iter().any(|s| g.c.notes.get(s).is_some_and(|n| n.0.contains("второй"))), "сид {seed}: записка лежит вместе с ключом");
        for at in spots {
            g.players[0].keys.clear();
            let by = SIDES.iter().map(|(x, z)| [at[0] + x, at[1], at[2] + z]).find(|c| g.c.w.stand(*c) && g.c.w.get(*c) == B::Air).expect("к ящику можно подойти");
            stand(&mut g, by);
            let i = aim(&mut g, mid_of(at, 0.4));
            (0..200).for_each(|_| g.step(0.05, &[Input { hold: true, ..i }]));
            assert!(g.c.field.armory.iter().all(|d| g.players[0].keys.contains(d)), "сид {seed}: ящик {at:?}");
            assert!(g.players[0].journal.iter().any(|n| n.0.contains("«Оружейная»")));
        }
    }
}

/// Бегом вниз по лестнице человек держится ступеней: не летит над ними и не цепляет головой перекрытие.
#[test]
fn running_downstairs_keeps_to_the_steps() {
    let g = game(5);
    let w = &g.c.w;
    let get = |c: Cell| w.get(c);
    let stair = |c: Cell| get(c) == B::Stair;
    // Верхние ступени маршей не короче трёх: ниже по ходу лежат следующие.
    let tops: Vec<(Cell, (i32, i32), i32)> = w
        .blocks()
        .filter(|b| b.1 == B::Stair)
        .filter_map(|(c, _)| {
            let d = SIDES.into_iter().find(|d| stair([c[0] + d.0, c[1] - 1, c[2] + d.1]) && !stair([c[0] - d.0, c[1] + 1, c[2] - d.1]))?;
            let n = (1..).take_while(|n| stair([c[0] + d.0 * n, c[1] - n, c[2] + d.1 * n])).count() as i32 + 1;
            (n >= 3).then_some((c, d, n))
        })
        .collect();
    assert!(tops.len() > 50, "маршей {}", tops.len());
    let rules = Rules::standard();
    let (mut flown, mut stuck, mut jerk) = (0, 0, 0.0f32);
    for (c, d, n) in &tops {
        for dt in [1.0 / 30.0, 1.0 / 60.0] {
            let mut me = Player::new(mid_of([c[0], c[1] + 1, c[2]], 0.0), &rules);
            let yaw = math::atan2(-d.0 as f32, -d.1 as f32);
            let along = |p: &Player| (p.p[0] - c[0] as f32 - 0.5) * d.0 as f32 + (p.p[2] - c[2] as f32 - 0.5) * d.1 as f32;
            let i = Input { yaw, go: [0.0, 1.0], run: true, ..Default::default() };
            let mut was = me.p[1] + me.lift;
            let (mut air, mut slow) = (false, false);
            for k in 0..(3.0 / dt) as i32 {
                let from = along(&me);
                walk(&mut me, w, &rules, dt, &i, &mut vec![]);
                let now = me.p[1] + me.lift;
                if along(&me) > *n as f32 - 1.0 {
                    break;
                }
                if k > 0 {
                    jerk = jerk.max((was - now) / dt);
                }
                was = now;
                air |= !me.ground;
                slow |= along(&me) - from < 5.0 * dt;
            }
            flown += i32::from(air);
            stuck += i32::from(slow);
        }
    }
    // С нижней ступени на пол сходят, а не подпрыгивают: ниже уже были — выше не поднимает.
    let (mut toss, mut floors) = (0.0f32, 0);
    for (c, d, n) in &tops {
        // Дальше должен быть ровный свободный пол, иначе человек поднимается на следующую ступень или упирается.
        if !(0..3).all(|k| w.stand([c[0] + d.0 * (n + k), c[1] - n + 1, c[2] + d.1 * (n + k)])) {
            continue;
        }
        floors += 1;
        for dt in [1.0 / 30.0, 1.0 / 60.0, 1.0 / 144.0] {
            for run in [false, true] {
                let mut me = Player::new(mid_of([c[0] + d.0 * (n - 2), c[1] + 3 - n, c[2] + d.1 * (n - 2)], 0.0), &rules);
                let i = Input { yaw: math::atan2(-d.0 as f32, -d.1 as f32), go: [0.0, 1.0], run, ..Default::default() };
                let mut low = f32::MAX;
                while (me.p[0] - c[0] as f32 - 0.5) * d.0 as f32 + (me.p[2] - c[2] as f32 - 0.5) * d.1 as f32 <= *n as f32 + 1.0 {
                    let was = me.p;
                    walk(&mut me, w, &rules, dt, &i, &mut vec![]);
                    low = low.min(me.p[1] + me.lift);
                    toss = toss.max(me.p[1] + me.lift - low);
                    if me.p == was {
                        break;
                    }
                }
            }
        }
    }
    assert!(floors > 50 && toss < 0.03, "внизу лестницы подбрасывает на {toss}, лестниц {floors}");
    // Вверх глаза поднимаются по скату, а не рывком на блок.
    let mut hop = 0.0f32;
    for (c, d, n) in &tops {
        for dt in [1.0 / 30.0, 1.0 / 60.0] {
            let low = [c[0] + d.0 * (n - 1), c[1] - n + 2, c[2] + d.1 * (n - 1)];
            let mut me = Player::new(mid_of(low, 0.0), &rules);
            let i = Input { yaw: math::atan2(d.0 as f32, d.1 as f32), go: [0.0, 1.0], run: true, ..Default::default() };
            walk(&mut me, w, &rules, dt, &Input { go: [0.0; 2], ..i }, &mut vec![]);
            let mut was = me.p[1] + me.lift;
            for _ in 0..(2.0 / dt) as i32 {
                walk(&mut me, w, &rules, dt, &i, &mut vec![]);
                let now = me.p[1] + me.lift;
                if cell(me.p)[1] > c[1] {
                    break;
                }
                hop = hop.max((now - was).abs() / dt);
                was = now;
            }
        }
    }
    println!("вверх до {hop:.1} блока в секунду");
    assert!(hop < 12.0, "рывок вверх {hop}");
    println!("маршей {}, летел {flown}, упёрся {stuck}, глаза вниз до {jerk:.1} блока в секунду", tops.len());
    assert!(flown == 0 && stuck == 0 && jerk < 12.0, "маршей {}, летел {flown}, упёрся {stuck}, рывок {jerk}", tops.len());
}

/// По холмам глаза идут по скату: ни вверх, ни вниз их не дёргает на ступеньках блоков.
#[test]
fn eyes_glide_over_hills() {
    let g = game(5);
    let w = &g.c.w;
    let get = |c: Cell| w.get(c);
    let rules = Rules::standard();
    let dt = 1.0 / 30.0;
    let spots: Vec<Cell> = w
        .blocks()
        .filter(|(c, b)| matches!(b, B::Grass | B::Dirt | B::Sand | B::Gravel) && world::ground::top(&get, *c) && !world::ground::level_around(&get, *c))
        .map(|b| b.0)
        .enumerate()
        .filter(|(k, _)| k % 37 == 0)
        .map(|c| c.1)
        .collect();
    assert!(spots.len() > 200, "склонов {}", spots.len());
    let (mut steps, mut bad) = (0, vec![]);
    for c in &spots {
        for turn in 0..8 {
            let mut me = Player::new(mid_of([c[0], c[1] + 1, c[2]], 0.0), &rules);
            let i = Input { yaw: turn as f32 * std::f32::consts::TAU / 8.0, go: [0.0, 1.0], run: true, ..Default::default() };
            walk(&mut me, w, &rules, dt, &Input { go: [0.0; 2], ..i }, &mut vec![]);
            let ground = |p: &Player| world::ground::surface(&get, p.p);
            let mut was = (me.p, me.p[1] + me.lift, me.ground, ground(&me));
            for _ in 0..45 {
                walk(&mut me, w, &rules, dt, &i, &mut vec![]);
                let now = me.p[1] + me.lift;
                steps += 1;
                // Бордюры, камни и обрывы — настоящие ступени, их сглаживает камера.
                let real = was.3.zip(ground(&me)).is_none_or(|(a, b)| (a - b).abs() / dt > 6.0) || was.3.is_some_and(|s| (s - was.1).abs() > 0.05);
                if (now - was.1).abs() / dt > 7.0 && !real {
                    bad.push((now - was.1, was.0, was.2, me.p, me.ground));
                }
                was = (me.p, now, me.ground, ground(&me));
            }
        }
    }
    // Остаются углы бордюров: там ступень настоящая, хотя под серединой тела её ещё не видно.
    assert!(bad.len() * 10000 < steps, "рывков {} на {steps} шагов: {:?}", bad.len(), bad[0]);
}

/// На ступень склона под елью человек поднимается с ходу: нижние ветви у головы его не держат.
#[test]
fn branches_do_not_stop_a_climber() {
    let g = game(5);
    let w = &g.c.w;
    let rules = Rules::standard();
    let mut tried = 0;
    for (c, _) in w.blocks().filter(|(c, b)| *b == B::Pine && c[0] > 1 && c[2] > 1 && c[0] < world::NX - 2 && c[2] < world::NZ - 2) {
        // Человек стоит под ветвью, впереди земля на блок выше.
        let feet = [c[0], c[1] - 2, c[2]];
        let ahead = [feet[0], feet[1], feet[2] - 1];
        let up = |d: i32| w.get([ahead[0], ahead[1] + d, ahead[2]]);
        if !w.stand(feet) || up(0) != B::Grass || up(1) != B::Air || !matches!(up(2), B::Air | B::Pine) {
            continue;
        }
        let mut me = Player::new(mid_of(feet, 0.0), &rules);
        let go = Input { go: [0.0, 1.0], ..Default::default() };
        for _ in 0..12 {
            walk(&mut me, w, &rules, 1.0 / 30.0, &go, &mut vec![]);
        }
        assert!(me.p[2] < feet[2] as f32 && me.p[1] > feet[1] as f32 + 0.9, "у {feet:?} не поднялся: {:?}", me.p);
        tried += 1;
    }
    assert!(tried > 100, "склонов под елями {tried}");
}

/// Из квартиры выходят рукой: замок отпирают изнутри тихо, а с площадки та же дверь по-прежнему заперта.
#[test]
fn locks_open_by_hand_from_inside() {
    let mut g = game(5);
    for (b, out) in [(B::Locked, Gate::Lock), (B::SteelLocked, Gate::Steel)] {
        let (door, hall, home) = flat(&g, b);
        stand(&mut g, hall);
        aim(&mut g, mid_of(door, 1.0));
        assert_eq!(g.gate(0), Some((door, out)), "с площадки");
        stand(&mut g, home);
        force(&mut g, door, 1.0, Gate::Bolt, By::Hands);
        assert!(g.c.w.get(door).latched(), "дверь закрыта, но не заперта: {:?}", g.c.w.get(door));
    }
}
