//! Доски на окнах и дверях в настоящем доме: как их ставят, снимают и как стая их выламывает.
use sim::*;
use world::{B, Cell, NONE, V3, cell, dist, math, mid};

const DT: f32 = 0.05;

fn look(e: V3, p: V3) -> Input {
    let v = [p[0] - e[0], p[1] - e[1], p[2] - e[2]];
    Input { yaw: math::atan2(-v[0], -v[2]), pitch: math::atan2(v[1], math::hypot(v[0], v[2])), ..Default::default() }
}

/// Дом, где внутрь можно попасть только через одно окно первого этажа. Игрок внутри у окна.
struct House {
    g: Game,
    win: Cell,
    /// Клетка снаружи напротив окна.
    outside: Cell,
}
/// Кто живёт рядом с домом.
#[derive(Clone, Copy, PartialEq)]
enum Near {
    /// Поблизости никого: успеть заколотить и снять доски.
    Quiet,
    /// Стае есть кому прийти.
    Pack,
}
/// Сколько тел дойдёт до клетки за 70 шагов: погоня видит дорогу не дальше 90.
fn neighbours(g: &Game, c: Cell) -> usize {
    let steps = g.nav.field(g.nav.at(c).expect("клетка в графе"), 70);
    g.horde.bodies.iter().filter(|b| dist(b.p, mid(c)) < 70.0 && g.nav.snap(cell(b.p)).is_some_and(|n| steps[n as usize] != world::FAR)).count()
}
fn house(near: Near) -> House {
    let mut g = Game::new(5);
    // Спящие в этом доме проснулись бы от молотка.
    g.horde.sleepers.clear();
    let floor = world::G + 1;
    // Окно, с одной стороны которого комната, с другой улица.
    let mut found = None;
    'all: for p in &g.c.places {
        // В ратуше, школе и магазине есть внутренние ходы, которые закрыть нечем.
        if !matches!(p.kind, citygen::Kind::Flat | citygen::Kind::Village) {
            continue;
        }
        // Стая придёт снаружи, поэтому внутри никого быть не должно.
        if g.horde.bodies.iter().any(|b| p.r.has(cell(b.p)[0], cell(b.p)[2])) {
            continue;
        }
        for x in p.r.x0..=p.r.x1 {
            for z in p.r.z0..=p.r.z1 {
                for y in floor..floor + 3 {
                    let c = [x, y, z];
                    if g.c.w.get(c) != B::Glass || g.c.w.get([x, y - 1, z]) == B::Glass || !g.c.w.get([x, y - 1, z]).solid() || g.c.w.get([x, y + 1, z]) != B::Glass {
                        continue;
                    }
                    for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                        let step = |s: i32| (-1..=1).map(|h| [x + dx * s, y + h, z + dz * s]).find_map(|c| g.nav.at(c).filter(|n| g.main(*n)).map(|_| c));
                        if let (Some(a), Some(b)) = (step(1), step(-1))
                            && p.r.has(a[0], a[2])
                            && !p.r.has(b[0], b[2])
                            && g.roofed(a)
                            && !g.roofed(b)
                            && if near == Near::Pack { neighbours(&g, b) >= 8 } else { neighbours(&g, b) == 0 }
                        {
                            found = Some((c, a, b, p.r));
                            break 'all;
                        }
                    }
                }
            }
        }
    }
    let (win, inside, outside, r) = found.expect("в городе есть дом с окном на улицу");
    // Остальные входы закрыты наглухо.
    let shut = |g: &mut Game, c: Cell| {
        g.c.w.set(c, B::Brick);
        if let Some(n) = g.nav.at(c) {
            let near = std::sync::Arc::make_mut(&mut g.nav.near);
            for m in near[n as usize] {
                if m != NONE {
                    for l in &mut near[m as usize] {
                        if *l == n {
                            *l = NONE;
                        }
                    }
                }
            }
            near[n as usize] = [NONE; world::WAYS];
        }
    };
    for x in r.x0..=r.x1 {
        for z in r.z0..=r.z1 {
            let edge = x == r.x0 || x == r.x1 || z == r.z0 || z == r.z1;
            // Подвал тоже закрыт.
            for y in 1..floor + 4 {
                let c = [x, y, z];
                if [x, z] == [win[0], win[2]] {
                    continue;
                }
                match g.c.w.get(c) {
                    B::Glass => g.c.w.set(c, B::Brick),
                    b if edge && b.pass() => shut(&mut g, c),
                    _ => {}
                }
            }
        }
    }
    g.players[0].p = mid(inside);
    House { g, win, outside }
}
fn press(g: &mut Game, i: Input, secs: f32) {
    g.step(DT, &[i]);
    let end = g.time + secs;
    while g.time < end && g.end.is_none() {
        g.step(DT, &[Input { board: false, press: false, attack: false, ..i }]);
    }
}
fn at_window(h: &House) -> Input {
    look(h.g.players[0].eye(), [h.win[0] as f32 + 0.5, h.win[1] as f32 + 0.6, h.win[2] as f32 + 0.5])
}
fn board(h: &mut House, n: u32) {
    h.g.players[0].put(Item::Boards, n, None);
    for _ in 0..n {
        let i = at_window(h);
        press(&mut h.g, Input { board: true, ..i }, 3.3);
    }
}
/// Стая бежит на игрока. Возвращает, за сколько секунд от подхода первое тело влезло в окно.
fn siege(h: &mut House, max: f32) -> Option<f32> {
    let g = &mut h.g;
    // Ближайшие восемь тел, остальные спят далеко.
    let mut ids: Vec<usize> = (0..g.horde.bodies.len()).filter(|&i| !g.horde.bodies[i].asleep).collect();
    let o = mid(h.outside);
    ids.sort_by(|a, b| dist(g.horde.bodies[*a].p, o).total_cmp(&dist(g.horde.bodies[*b].p, o)));
    // Тяжёлое тело ломает быстрее, раненое медленнее: доску меряем обычными.
    ids[..8].iter().for_each(|i| g.horde.bodies[*i].breed = Breed::Plain);
    let t0 = g.time;
    let mut came = None;
    while g.time - t0 < max {
        for i in &ids[..8] {
            let b = &mut g.horde.bodies[*i];
            if b.alive() && b.mode != Mode::Chase {
                b.mode = Mode::Chase;
                b.target = Some(0);
            }
            // Знают, где человек: иначе на каждом шаге теряли бы его за стеной.
            b.sees = true;
        }
        // Проверяем доски, а не здоровье.
        g.players[0].hp = 1000.0;
        g.step(DT, &[Input::default()]);
        assert!(g.end.is_none(), "партия кончилась раньше осады: {:?} {:?} {:?} {:?}", g.end, g.players[0].p, g.players[0].log, h.win);
        g.events.clear();
        // Считаем от момента, когда первое тело оказалось у окна.
        if came.is_none() && ids[..8].iter().any(|i| dist(g.horde.bodies[*i].p, o) < 2.0) {
            came = Some(g.time);
        }
        if g.horde.bodies.iter().any(|b| b.alive() && cell(b.p) == h.win) {
            return Some(g.time - came.unwrap_or(g.time));
        }
    }
    None
}

#[test]
fn boards_go_on_and_come_off() {
    let mut h = house(Near::Quiet);
    assert!(h.g.hint(0).is_some() || h.g.window_at(0).is_none());
    board(&mut h, 1);
    assert_eq!(h.g.c.w.get(h.win), B::Planks);
    assert_eq!(h.g.players[0].has(Item::Boards), 0);
    // Снять: доска возвращается, стекло под ней цело.
    let i = at_window(&h);
    press(&mut h.g, Input { hold: true, ..i }, 2.7);
    assert_eq!((h.g.c.w.get(h.win), h.g.players[0].has(Item::Boards)), (B::Glass, 1));
    // Разбить и заколотить выбитое окно.
    press(&mut h.g, Input { attack: true, ..i }, 0.6);
    assert_eq!(h.g.c.w.get(h.win), B::Air);
    press(&mut h.g, Input { board: true, ..i }, 3.3);
    assert_eq!(h.g.c.w.get(h.win), B::Planks);
    press(&mut h.g, Input { hold: true, ..i }, 2.7);
    assert_eq!(h.g.c.w.get(h.win), B::Air, "стекла больше нет");
}

#[test]
fn no_more_than_three_layers() {
    let mut h = house(Near::Quiet);
    board(&mut h, 4);
    let b = h.g.rules.needs.boards.clone();
    assert_eq!(h.g.boards[&h.win], b.hp * b.layers as f32);
    assert_eq!(h.g.players[0].has(Item::Boards), 1);
}

#[test]
fn pack_breaks_the_boards_and_climbs_in() {
    let times: Vec<Option<f32>> = std::thread::scope(|s| {
        let jobs: Vec<_> = [0, 1, 3]
            .into_iter()
            .map(|n| {
                s.spawn(move || {
                    let mut h = house(Near::Pack);
                    board(&mut h, n);
                    let t = siege(&mut h, 240.0);
                    assert_ne!(h.g.c.w.get(h.win), if n > 0 { B::Planks } else { B::Glass }, "окно выбито");
                    // Пробитое окно можно заколотить снова.
                    assert!(h.g.windows.contains_key(&h.win));
                    t
                })
            })
            .collect();
        jobs.into_iter().map(|j| j.join().unwrap()).collect()
    });
    println!("стекло, одна доска, три доски: {times:?}");
    let t: Vec<f32> = times.into_iter().map(|t| t.expect("стая влезла в окно")).collect();
    assert!(t[0] < t[1] && t[1] < t[2], "каждая доска держит дольше: {t:?}");
    assert!((5.0..60.0).contains(&t[1]), "одна доска держит {} с", t[1]);
}

#[test]
fn pounding_wakes_the_sleeper() {
    let mut h = house(Near::Pack);
    board(&mut h, 3);
    h.g.players[0].asleep = Some(Sleep { t: 1.0, faint: false, rest: 1.0 });
    h.g.players[0].tired = 60.0;
    siege(&mut h, 240.0);
    assert!(h.g.players[0].asleep.is_none(), "стук по доскам разбудил");
}
