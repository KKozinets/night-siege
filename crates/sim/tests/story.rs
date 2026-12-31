//! Побег на самолёте: вещи, полоса, осада и взлёт, одному и вместе.
use citygen::Need;
use sim::*;
use world::*;

const DT: f32 = 0.05;

fn party(n: usize) -> Game {
    party_on(5, n)
}
/// Партия на n человек без зомби.
fn party_on(seed: u64, n: usize) -> Game {
    let mut g = Game::new(seed);
    (1..n).for_each(|_| { g.join().unwrap(); });
    g.horde.bodies.clear();
    g
}
/// Поставить человека на клетку и повернуть к точке.
fn face(g: &mut Game, k: usize, from: V3, to: V3) {
    let p = &mut g.players[k];
    p.p = from;
    p.vy = 0.0;
    let e = p.eye();
    let d = [to[0] - e[0], to[1] - e[1], to[2] - e[2]];
    p.yaw = math::atan2(-d[0], -d[2]);
    p.pitch = math::atan2(d[1], math::hypot(d[0], d[2]));
}
/// Держать E всем, кому велено, secs секунд.
fn hold(g: &mut Game, who: &[usize], secs: f32) {
    for _ in 0..(secs / DT).ceil() as usize {
        let i: Vec<Input> = (0..g.players.len()).map(|k| Input { hold: who.contains(&k), ..Input::idle(&g.players[k]) }).collect();
        g.step(DT, &i);
    }
}
fn press(g: &mut Game, who: &[usize]) {
    let i: Vec<Input> = (0..g.players.len()).map(|k| Input { press: who.contains(&k), hold: who.contains(&k), ..Input::idle(&g.players[k]) }).collect();
    g.step(DT, &i);
    hold(g, &[], 0.2);
}
/// К мотору, лицом к корпусу. side — с какой стороны.
fn at_plane(g: &mut Game, k: usize) {
    let s = g.c.field.stand;
    let (mut from, hull) = (mid(s), g.c.field.hull.iter().copied().filter(|c| c[1] == G + 1).min_by_key(|c| (c[0] - s[0]).abs() + (c[2] - s[2]).abs()).unwrap());
    // Стоящие рядом не мешают друг другу смотреть.
    let along = if hull[0] == s[0] { 0 } else { 2 };
    from[along] += k as f32 * 0.2;
    from[1] = s[1] as f32;
    let mut to = mid(hull);
    to[1] += 0.5;
    face(g, k, from, to);
}
/// К вещи номер i на полосе.
fn at_junk(g: &mut Game, k: usize, i: usize, side: i32) {
    let r = g.c.field.junk[i].r;
    let c = if side > 0 { [r.x1 + 1, G + 1, r.z0] } else { [r.x0 - 1, G + 1, r.z0] };
    let to = [if side > 0 { r.x1 } else { r.x0 } as f32 + 0.5, G as f32 + 1.5, r.z0 as f32 + 0.5];
    face(g, k, [c[0] as f32 + 0.5, c[1] as f32, c[2] as f32 + 0.5], to);
}
fn give(g: &mut Game, k: usize, i: Item, n: u32) {
    g.players[k].put(i, n, None);
}
/// Самолёт готов и полоса чистая.
fn ready(g: &mut Game) {
    let all: Vec<u32> = g.rules.story.needs.iter().map(|n| n.1).collect();
    g.story.fitted = all;
    for i in 0..g.c.field.junk.len() {
        g.story.cleared[i] = true;
        let r = g.c.field.junk[i].r;
        (r.x0..=r.x1).for_each(|x| (r.z0..=r.z1).for_each(|z| g.c.w.set([x, G + 1, z], B::Air)));
    }
    assert_eq!(g.stage(), Stage::Ready);
}

/// У каждого с самого начала письмо со списком, а всё нужное лежит на полу и отмечено на карте.
#[test]
fn everything_is_known_from_the_start() {
    let g = party(2);
    for p in &g.players {
        assert_eq!(p.journal.len(), 1);
        assert!(p.journal[0].0.contains("Лунин"));
    }
    let v = g.story_view().unwrap();
    assert_eq!(v.stage, Stage::Gather);
    for (need, have, all) in &v.needs {
        assert_eq!(*have, 0);
        let n: u32 = g.c.field.relics.iter().filter(|r| r.need == *need).map(|r| r.n).sum();
        assert!(n >= *all, "{need:?}: в городе {n}");
        assert!(v.marks.iter().filter(|m| m.0 == *need).count() >= 2, "{need:?} отмечено меньше двух раз");
    }
}

/// Разные люди ставят разные вещи в один и тот же миг: ничего не пропало и не удвоилось.
#[test]
fn two_people_fit_things_at_once() {
    let mut g = party(3);
    give(&mut g, 0, Item::Magneto, 1);
    give(&mut g, 1, Item::Battery, 1);
    give(&mut g, 2, Item::Fuel, 2);
    (0..3).for_each(|k| at_plane(&mut g, k));
    press(&mut g, &[0, 1, 2]);
    assert_eq!(g.story.fitted, [1, 1, 2]);
    assert!(g.players.iter().all(|p| [Item::Magneto, Item::Battery, Item::Fuel].iter().all(|&i| p.has(i) == 0)));
    // Двое принесли по две канистры, не хватает одной: лишние остались у людей.
    give(&mut g, 0, Item::Fuel, 2);
    give(&mut g, 1, Item::Fuel, 2);
    press(&mut g, &[0, 1]);
    assert_eq!(g.story.fitted, [1, 1, 3]);
    assert_eq!(g.players[0].has(Item::Fuel) + g.players[1].has(Item::Fuel), 3);
    assert_eq!(g.stage(), Stage::Clear);
    // Меток на карте больше нет: искать нечего.
    assert!(g.story_view().unwrap().marks.is_empty());
}

/// Каждую вещь на полосе убирают руками, вдвоём сразу две; одну и ту же вдвоём не убрать дважды.
#[test]
fn runway_is_cleared_piece_by_piece() {
    let mut g = party(2);
    let n = g.c.field.junk.len();
    assert!(n >= 10);
    at_junk(&mut g, 0, 0, 1);
    at_junk(&mut g, 1, 0, -1);
    // С тяжёлой вещью идут не быстрее шага, поэтому ждём саму вещь, а не её секунды.
    let pull = |g: &mut Game, all: &[usize]| {
        for _ in 0..200 {
            if all.iter().all(|&i| g.story.cleared[i]) {
                break;
            }
            hold(g, &[0, 1], 0.1);
        }
    };
    pull(&mut g, &[0]);
    assert_eq!(g.story.cleared.iter().filter(|c| **c).count(), 1, "вещь убрана один раз");
    for i in (1..n).step_by(2) {
        at_junk(&mut g, 0, i, 1);
        if i + 1 < n {
            at_junk(&mut g, 1, i + 1, -1);
        }
        hold(&mut g, &[], 0.1);
        // Снова лицом: руки отпускали вещь.
        at_junk(&mut g, 0, i, 1);
        let both = [i, i + 1];
        pull(&mut g, if i + 1 < n { &both[..] } else { &both[..1] });
    }
    assert!(g.story.cleared.iter().all(|c| *c), "{:?}", g.story.cleared);
    let r = g.c.field.junk.iter().map(|j| j.r).collect::<Vec<_>>();
    assert!(r.iter().all(|r| g.c.w.get([r.x0, G + 1, r.z0]) == B::Air && g.nav.at([r.x0, G + 1, r.z0]).is_some()));
}

/// Сколько секунд каждый из who держит E, пока вещь i не окажется на обочине.
fn haul(g: &mut Game, who: &[usize], i: usize) -> f32 {
    let from = g.time;
    while !g.story.cleared[i] && g.time - from < 30.0 {
        hold(g, who, DT);
    }
    assert!(g.story.cleared[i], "вещь {i} {:?} не убрана: {:.2}", g.c.field.junk[i], g.story.hauled[i]);
    g.time - from
}
/// Все вещи на полосе по одной: номер каждого вида, первый по списку.
fn kinds(g: &Game) -> Vec<usize> {
    let all = &g.c.field.junk;
    (0..all.len()).filter(|&i| all[..i].iter().all(|j| j.kind != all[i].kind)).collect()
}

/// Один убирает любую вещь, с какой бы стороны ни взялся, и она оказывается на обочине. С тяжёлой он идёт сам.
#[test]
fn one_person_hauls_every_kind() {
    let mut g = party(1);
    for i in kinds(&g) {
        for side in [1, -1] {
            (g.story.cleared[i], g.story.hauled[i]) = (false, 0.0);
            let j = g.c.field.junk[i];
            let rule = g.rules.story.junk[&j.kind].clone();
            at_junk(&mut g, 0, i, side);
            let from = g.players[0].p;
            hold(&mut g, &[0], DT);
            let need = g.players[0].act.expect("взялся").need;
            assert!(need >= rule.secs);
            let secs = haul(&mut g, &[0], i) + DT;
            assert!((secs - need).abs() < 0.2, "{:?}, сторона {side}: {secs} вместо {need}", j.kind);
            let went = math::hypot(g.players[0].p[0] - from[0], g.players[0].p[2] - from[2]);
            let far = math::hypot(j.by.0 as f32, j.by.1 as f32) * rule.far;
            assert!(if rule.walk { (went - far).abs() < 0.5 } else { went < 0.1 }, "{:?}, сторона {side}: прошёл {went}, вещь {far}", j.kind);
            // На прежнем месте пусто.
            assert!(g.c.w.get([j.r.x0, G + 1, j.r.z0]) == B::Air && g.junk_at(i).is_none());
            // Вернуть, как было, и взяться с другой стороны.
            for x in j.r.x0..=j.r.x1 {
                for z in j.r.z0..=j.r.z1 {
                    g.c.w.set([x + j.by.0, G + 1, z + j.by.1], B::Air);
                    g.c.w.set([x, G + 1, z], B::CarBody);
                }
            }
        }
    }
}

/// Вдвоём одну вещь убирают вдвое быстрее, и оба идут рядом с ней.
#[test]
fn two_people_haul_twice_as_fast() {
    for i in kinds(&party(1)) {
        let secs = [1, 2].map(|n| {
            let mut g = party(2);
            let r = g.c.field.junk[i].r;
            at_junk(&mut g, 0, i, 1);
            at_junk(&mut g, 1, i, -1);
            let who = [0, 1];
            let secs = haul(&mut g, &who[..n], i);
            if n == 2 {
                let d = g.players[0].p[0] - g.players[1].p[0];
                assert!((d - (r.w() + 1) as f32).abs() < 0.6, "разошлись: {d}");
                assert_eq!(g.story.cleared.iter().filter(|c| **c).count(), 1);
            }
            secs
        });
        assert!((secs[0] / 2.0 - secs[1]).abs() < 0.15, "вещь {i}: {secs:?}");
    }
}

/// Брошенная вещь ждёт там, где её оставили; дотащить её может и другой, и сделанное не пропадает.
#[test]
fn dropped_junk_waits_and_is_resumed() {
    let mut g = party(2);
    let all = kinds(&g);
    for i in all {
        let j = g.c.field.junk[i];
        at_junk(&mut g, 0, i, 1);
        hold(&mut g, &[0], DT);
        let need = g.players[0].act.expect("взялся").need;
        hold(&mut g, &[0], need * 0.5);
        let (part, at) = (g.story.hauled[i], g.junk_at(i).expect("ещё не убрана"));
        assert!((part - 0.5).abs() < 0.15, "{:?}: {part}", j.kind);
        assert_eq!(g.story_view().expect("самолёт").hauled[i], (part * 20.0) as u8);
        // Отошёл: вещь стоит, никто её не держит.
        g.players[0].p = mid(g.c.start);
        hold(&mut g, &[], 5.0);
        assert_eq!((g.story.hauled[i], g.junk_at(i)), (part, Some(at)), "{:?} уехала сама", j.kind);
        // Второй берётся за неё там, где она лежит теперь.
        let near = [at[0] - j.r.w() as f32 / 2.0 - 0.7, at[1], at[2]];
        face(&mut g, 1, near, [at[0], at[1] + 0.4, at[2]]);
        assert!(g.hint(1).is_some_and(|h| h.contains(&g.rules.story.junk[&j.kind].how)), "{:?}: {:?}", j.kind, g.hint(1));
        let rest = haul(&mut g, &[1], i);
        assert!((rest - need * (1.0 - part)).abs() < 0.2, "{:?}: осталось {rest} из {need}, было {part}", j.kind);
        g.players[1].p = mid(g.c.start);
    }
}

/// Кто нёс вещь и упал, пропал со связи или бросил её — вещь лежит и видна на карте.
#[test]
fn carried_things_never_vanish() {
    for how in 0..3 {
        let mut g = party(2);
        g.drops.retain(|d| d.item != Item::Magneto);
        give(&mut g, 1, Item::Magneto, 1);
        assert!(g.story_view().unwrap().marks.iter().all(|m| m.0 != Need::Magneto));
        match how {
            0 => g.leave(1, true),
            1 => g.leave(1, false),
            _ => {
                g.harm(1, 1000.0, Cause::Horde);
                hold(&mut g, &[], 200.0);
            }
        }
        let at: Vec<Cell> = g.story_view().unwrap().marks.iter().filter(|m| m.0 == Need::Magneto).map(|m| m.1).collect();
        assert_eq!(at.len(), 1, "способ {how}: {at:?}");
        assert!(dist(mid(at[0]), g.players[1].p) < 4.0);
    }
}

/// Записку, которую нашёл один, читают все, и второй раз она не приходит.
#[test]
fn a_note_is_shared() {
    let mut g = party(3);
    let (&at, _) = g.c.notes.iter().min_by_key(|n| *n.0).unwrap();
    let was: Vec<usize> = g.players.iter().map(|p| p.journal.len()).collect();
    let stand = [[1, 0], [-1, 0], [0, 1], [0, -1]].into_iter().map(|d| [at[0] + d[0], at[1], at[2] + d[1]]).find(|c| g.nav.at(*c).is_some()).unwrap();
    face(&mut g, 1, [stand[0] as f32 + 0.5, stand[1] as f32, stand[2] as f32 + 0.5], mid(at));
    hold(&mut g, &[1], 12.0);
    let now: Vec<usize> = g.players.iter().map(|p| p.journal.len()).collect();
    assert_eq!(now, was.iter().map(|n| n + 1).collect::<Vec<_>>());
    assert!(g.players.iter().all(|p| p.journal.last() == g.players[1].journal.last()));
}

/// Ворота и пролом закладывают досками; сняли или выломали — снова пустой проём, а не дверь.
#[test]
fn gaps_are_boarded() {
    let mut g = party(1);
    give(&mut g, 0, Item::Boards, 2);
    for n in 0..2 {
        let gap = g.c.field.gaps[n].clone();
        let (a, b) = (gap[0], gap[gap.len() - 1]);
        // Встать поперёк проёма в двух клетках.
        let from = if a[0] == b[0] { [a[0] as f32 + 2.5, a[1] as f32, a[2] as f32 + 0.5] } else { [a[0] as f32 + 0.5, a[1] as f32, a[2] as f32 + 2.5] };
        face(&mut g, 0, from, mid(a));
        let mut i = Input::idle(&g.players[0]);
        i.board = true;
        g.step(DT, &[i]);
        let t = g.rules.story.wall.secs;
        hold(&mut g, &[], t + 0.3);
        assert!(g.story_view().unwrap().walled[n], "проём {n}: {:?}", g.players[0].log);
        assert!(gap.iter().all(|c| g.c.w.get(*c) == B::Boards && g.c.w.get([c[0], c[1] + 1, c[2]]) == B::Boards));
    }
}

/// Мотор: прогрев, захлёб у винта, повторный запуск и взлёт.
#[test]
fn motor_warms_chokes_and_flies() {
    let mut g = party(2);
    ready(&mut g);
    (0..2).for_each(|k| at_plane(&mut g, k));
    let m = g.rules.story.motor.clone();
    hold(&mut g, &[0], m.start + 0.2);
    assert_eq!(g.stage(), Stage::Siege);
    hold(&mut g, &[], 60.0);
    let warm = g.story.warm;
    assert!((warm - 60.0 / m.warm).abs() < 0.02, "{warm}");
    // Тела у винта глушат мотор: часть прогрева остаётся, и его заводят снова.
    let spot = g.c.field.stand;
    let full = Game::new(5).horde.bodies;
    g.horde.bodies = full.into_iter().take(m.jam).collect();
    g.players.iter_mut().for_each(|p| p.slime = 1e6);
    let had = g.story.warm;
    let n = g.nav.at(spot).unwrap();
    for _ in 0..((m.choke + 1.0) / DT) as usize {
        for i in 0..m.jam {
            g.horde.put(i, mid(spot), n, 0);
            g.horde.bodies[i].stun = 1.0;
        }
        hold(&mut g, &[], DT);
    }
    assert!(!g.story.motor && (g.story.warm - had * m.keep).abs() < 0.03, "{:?}", g.story);
    g.horde.bodies.iter_mut().for_each(|b| b.mode = Mode::Dead);
    (0..2).for_each(|k| at_plane(&mut g, k));
    hold(&mut g, &[1], m.start + 0.2);
    assert!(g.story.motor, "заводит любой");
    // Последняя минута: отсчёт слышат все, а кто далеко, тот знает, сколько бежать.
    let far = mid(g.c.start);
    g.players[1].p = far;
    g.story.warm = 1.0 - 61.0 / m.warm;
    hold(&mut g, &[], 2.0);
    let v = g.story_view().unwrap();
    assert!(v.secs.is_some_and(|s| (57..=60).contains(&s)) && v.far.len() == 1 && v.far[0].0 == 1, "{v:?}");
    for (k, word) in [(0, "Не все здесь"), (1, "до самолёта")] {
        assert!(g.players[k].log.iter().any(|l| l.1.starts_with("До взлёта 60 с") && l.1.contains(word)), "{:?}", g.players[k].log);
    }
    // В ноль взлетает сам, без нажатия: с теми, кто рядом.
    hold(&mut g, &[], 61.0);
    assert!(g.flight.is_some() && g.end.is_none(), "сцена идёт");
    hold(&mut g, &[], 120.0);
    assert_eq!(g.end, Some(End::Won));
    assert_eq!(g.story.flown, [true, false]);
    let s = g.summary().unwrap();
    assert_eq!((s.players[0].flown, s.players[1].flown), (true, false));
}

/// Мотор будит спящих вокруг и не трогает дальних. В последние секунды его уже не заглушить.
#[test]
fn motor_wakes_the_neighbours_and_cannot_be_choked_at_the_end() {
    let mut g = Game::new(5);
    ready(&mut g);
    at_plane(&mut g, 0);
    let (at, m) = (mid(g.c.field.stand), g.rules.story.motor.clone());
    let near = |g: &Game| g.horde.sleepers.iter().filter(|s| dist(mid(g.nav.cells[s.node as usize]), at) < m.wake).count();
    let (was, all, bodies) = (near(&g), g.horde.sleepers.len(), g.horde.bodies.len());
    hold(&mut g, &[0], m.start + 0.2);
    assert!(was > 10 && near(&g) == 0 && g.horde.sleepers.len() + was == all, "{was} из {all}");
    assert!(g.horde.bodies.len() >= bodies + was);
    // Тела висят на винте, но до взлёта секунды.
    let n = g.nav.at(g.c.field.stand).unwrap();
    g.horde.bodies.truncate(m.jam);
    g.players[0].slime = 1e6;
    g.story.warm = 1.0 - (m.sure - 1.0) / m.warm;
    for _ in 0..((m.sure + 1.0) / DT) as usize {
        for i in 0..g.horde.bodies.len() {
            g.horde.put(i, at, n, 0);
            g.horde.bodies[i].stun = 1.0;
        }
        hold(&mut g, &[], DT);
    }
    assert!(g.flight.is_some(), "{:?}", g.story);
}

/// Прогрелся, а у самолёта никого: он ждёт и уходит с первым, кто подошёл.
#[test]
fn plane_waits_for_the_first_one() {
    let mut g = party(1);
    ready(&mut g);
    (g.story.motor, g.story.warm) = (true, 1.0 - 1.0 / g.rules.story.motor.warm);
    hold(&mut g, &[], 3.0);
    assert_eq!((g.end, g.stage()), (None, Stage::Board));
    at_plane(&mut g, 0);
    hold(&mut g, &[], 0.2);
    assert!(g.flight.is_some());
}

/// О запуске и о том, что мотор заглох, улей узнаёт сразу, где бы ни были его тела.
#[test]
fn hive_knows_the_moment_it_starts() {
    let mut g = party(1);
    ready(&mut g);
    at_plane(&mut g, 0);
    let start = g.rules.story.motor.start;
    hold(&mut g, &[0], start + 0.2);
    let told = |g: &Game, on: bool| g.events.iter().any(|e| matches!(e, Event::Motor { at, on: o } if *o == on && *at == g.c.field.stand));
    assert!(told(&g, true) && !told(&g, false));
    g.story.choke = 2.0;
    hold(&mut g, &[], 0.1);
    assert!(told(&g, false) && !g.story.motor);
}

/// Заложенные ворота выламывают, и проём снова пуст.
#[test]
fn boards_in_a_gap_fall_to_air() {
    let mut g = Game::new(5);
    let c = g.c.field.gaps[1][0];
    for b in g.c.field.gaps[1].clone() {
        g.c.w.set_door(b, B::Boards);
        g.boards.insert(b, 4.0);
    }
    let out = g.nav.snap([c[0], c[1], c[2]]).unwrap();
    let way = g.nav.near[out as usize].into_iter().find(|&n| n != NONE && g.c.w.get(g.nav.cells[n as usize]) == B::Air).unwrap();
    // Тело с одной стороны, человек с другой.
    let from = g.nav.cells[way as usize];
    let to = [2 * c[0] - from[0], c[1], 2 * c[2] - from[2]];
    g.horde.bodies.truncate(1);
    g.horde.put(0, mid(from), way, 0);
    g.players[0].p = [to[0] as f32 + 0.5, to[1] as f32, to[2] as f32 + 0.5];
    g.players[0].hp = 1e6;
    hold(&mut g, &[], 30.0);
    let now: Vec<B> = g.c.field.gaps[1].iter().map(|c| g.c.w.get(*c)).collect();
    assert!(now.contains(&B::Air) && now.iter().all(|b| matches!(b, B::Air | B::Boards)), "{now:?}");
}

/// Генератор прожекторов: улей узнаёт о нём, как только он заработал, а порвав провода, гасит свет. С пятого дня идут к нему сами и без мотора.
#[test]
fn hive_puts_the_lights_out() {
    let run = |day: u32, motor: bool| {
        let mut g = party(1);
        let at = g.c.field.gen_set[0];
        // Стая из четырёх в двух десятках клеток от генератора, на виду у него; человек далеко. Одного мотор мог увести в сторону.
        let mut all = Game::new(5).horde.bodies;
        all.truncate(4);
        g.horde.bodies.append(&mut all);
        let from = horde::around(&g.nav, g.nav.snap(at).unwrap(), 900, 1).into_iter().find(|&n| {
            let (p, q) = (mid(g.nav.cells[n as usize]), mid(at));
            dist(p, q) > 12.0 && g.main(n) && g.c.w.sees([p[0], p[1] + 1.6, p[2]], [q[0] + (p[0] - q[0]) / dist(p, q), q[1] + 0.5, q[2] + (p[2] - q[2]) / dist(p, q)])
        }).unwrap();
        // На шум генератора ближние приходят в любой день, здесь проверяется только свет.
        if !motor {
            g.rules.story.lamps.noise = 0.0;
        }
        let k = g.horde.bodies[0].group;
        for i in 0..4 {
            g.horde.put(i, mid(g.nav.cells[from as usize]), from, k);
            let b = &mut g.horde.bodies[i];
            (b.mode, b.target, b.sees, b.aware) = (horde::Mode::Duty, None, false, 0.0);
        }
        let spots = horde::around(&g.nav, if motor { g.nav.snap(at).unwrap() } else { from }, 6, 2);
        let Game { horde, rng, .. } = &mut g;
        horde.order(rng, k, horde::Task::Go, "сюда".into(), spots, None);
        g.players[0].p = [12.5, 40.0, 12.5];
        (g.day, g.story.lamps, g.story.motor) = (day, 900.0, motor);
        hold(&mut g, &[], 0.2);
        assert!(g.horde.lamps.iter().any(|l| l.at == at), "улей не знает о генераторе");
        for _ in 0..(40.0 / DT) as usize {
            (g.players[0].p, g.players[0].hp, g.day) = ([12.5, 40.0, 12.5], 100.0, day);
            g.step(DT, &[]);
        }
        (g.story.lamps <= 0.0, g.horde.lamps.is_empty(), g.players[0].log.iter().any(|l| l.1.contains("Прожекторы погасли")))
    };
    assert_eq!(run(4, false), (false, false, false), "на четвёртый день сами к свету ещё не идут");
    assert_eq!(run(5, false), (true, true, true));
    assert_eq!(run(1, true), (true, true, true), "при осаде свет рвут и в первый день");
}
