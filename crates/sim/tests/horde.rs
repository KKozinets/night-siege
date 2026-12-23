//! Как ходят тела: бродят, а не стоят кучей, в погоне расходятся и отстают от бегущего.
use sim::*;
use world::*;

const DT: f32 = 1.0 / 30.0;

fn run(g: &mut Game, secs: f32, i: Input) {
    for _ in 0..(secs / DT) as usize {
        g.step(DT, &[i]);
        g.events.clear();
        g.fx.clear();
    }
}
/// Человек далеко и никого не тревожит.
fn away(g: &mut Game) {
    g.players[0].asleep = None;
    let i = Input::idle(&g.players[0]);
    run(g, 0.1, i);
}

/// За несколько минут стаи расходятся: у тела редко кто-то стоит вплотную, а многие в каждый момент идут.
#[test]
fn idle_bodies_wander() {
    let mut g = Game::new(2);
    away(&mut g);
    let from: Vec<V3> = g.horde.bodies.iter().map(|b| b.p).collect();
    let (mut walking, mut close, mut all) = (0, 0, 0);
    for _ in 0..12 {
        let i = Input { crouch: true, ..Input::idle(&g.players[0]) };
        run(&mut g, 15.0, i);
        let on: Vec<&Body> = g.horde.bodies.iter().filter(|b| b.alive()).collect();
        for b in &on {
            all += 1;
            walking += usize::from(b.speed > 0.0);
            close += usize::from(on.iter().any(|o| !std::ptr::eq(*o, *b) && dist(o.p, b.p) < 1.2));
        }
    }
    let (walking, close) = (walking as f32 / all as f32, close as f32 / all as f32);
    // Жильцы больниц, вокзала и других людных мест никуда не уходят по замыслу: считаем уличных.
    let street = || g.horde.bodies.iter().zip(&from).filter(|(b, _)| !g.horde.groups[b.group].lair);
    let moved = street().filter(|(b, p)| dist(b.p, **p) > 10.0).count() as f32 / street().count() as f32;
    println!("идут {walking:.2}, вплотную {close:.2}, ушли дальше десяти клеток {moved:.2}");
    assert!((0.3..0.9).contains(&walking), "идут {walking}");
    assert!(close < 0.15, "вплотную {close}");
    assert!(moved > 0.6, "ушли {moved}");
}

/// Открытое место: перекрёсток или площадь, вокруг которых далеко видно и можно бежать по прямой.
/// За спиной тоже чисто: оттуда гонятся, и забор между телом и человеком увёл бы погоню в обход.
fn field(g: &Game) -> (Cell, f32) {
    let long = |c: Cell, d: (i32, i32)| (-6..70).all(|k| (-4..=4).all(|s| {
        let p = [c[0] + d.0 * k + d.1 * s, c[1], c[2] + d.1 * k + d.0 * s];
        g.c.w.get(p) == B::Air && g.c.w.get([p[0], p[1] + 1, p[2]]) == B::Air && g.nav.at(p).is_some()
    }));
    for z in (200..820).step_by(3) {
        for x in (200..820).step_by(3) {
            let c = [x, g.c.w.level(x, z) + 1, z];
            for (d, yaw) in [((1, 0), -std::f32::consts::FRAC_PI_2), ((-1, 0), std::f32::consts::FRAC_PI_2), ((0, 1), std::f32::consts::PI), ((0, -1), 0.0)] {
                if long(c, d) {
                    return (c, yaw);
                }
            }
        }
    }
    panic!("нет места");
}

/// Бегом от погони уходят, шагом нет: тело не теряет человека, а отрыв растёт еле-еле.
#[test]
fn runner_outruns_walker_does_not() {
    let gap = |go: bool, seed: u64| {
        let mut g = Game::new(seed);
        let (c, yaw) = field(&g);
        g.horde.bodies.truncate(1);
        g.players[0].p = mid(c);
        let back = [c[0] as f32 + 0.5 + math::sin(yaw) * 4.0, c[1] as f32, c[2] as f32 + 0.5 + math::cos(yaw) * 4.0];
        let n = g.nav.snap(cell(back)).unwrap();
        g.horde.put(0, mid(g.nav.cells[n as usize]), n, 0);
        // Речь об обычном теле: раненое отстаёт и от идущего.
        g.horde.bodies[0].breed = Breed::Plain;
        run(&mut g, 9.0, Input { yaw, go: [0.0, 1.0], run: go, ..Default::default() });
        (dist(g.horde.bodies[0].p, g.players[0].p), g.horde.bodies[0].mode == Mode::Chase)
    };
    for seed in [1, 2, 4, 6, 8] {
        let (far, near) = (gap(true, seed), gap(false, seed));
        println!("сид {seed}: бегом {far:?}, шагом {near:?}");
        assert!(far.0 > 25.0, "сид {seed}, бегом: отрыв {}", far.0);
        assert!(near.0 < 13.0 && near.1, "сид {seed}, шагом: {near:?}");
    }
}

/// Стая за стоящим человеком приходит с разных сторон, а не одной цепочкой.
/// Один город ничего не доказывает: где-то улица узкая, где-то половина стаи человека не заметила.
#[test]
fn chase_spreads_out() {
    let seen: Vec<(f32, usize)> = (1..7).map(spread).collect();
    println!("ширина и число сторон: {seen:?}");
    assert!(seen.iter().filter(|s| s.0 > 6.0).count() >= 5, "идут цепочкой: {seen:?}");
    assert!(seen.iter().filter(|s| s.1 >= 2).count() >= 5, "подходят с одной стороны: {seen:?}");
}
fn spread(seed: u64) -> (f32, usize) {
    let mut g = Game::new(seed);
    let (c, yaw) = field(&g);
    g.horde.bodies.truncate(12);
    g.players[0].p = mid(c);
    for k in 0..12 {
        let f = 22.0 + (k % 4) as f32;
        let s = (k / 4) as f32 * 1.5 - 1.5;
        let p = [c[0] as f32 + 0.5 - math::sin(yaw) * f + math::cos(yaw) * s, c[1] as f32, c[2] as f32 + 0.5 - math::cos(yaw) * f - math::sin(yaw) * s];
        let n = g.nav.snap(cell(p)).unwrap();
        g.horde.put(k, mid(g.nav.cells[n as usize]), n, 0);
    }
    let me = mid(c);
    let mut wide = 0.0f32;
    let mut sides = std::collections::BTreeSet::new();
    for _ in 0..80 {
        run(&mut g, 0.25, Input { yaw, ..Default::default() });
        // Проверяется, как подходят, а не сколько человек выдержит.
        g.players[0].hp = 100.0;
        g.players[0].health = Health::default();
        for b in &g.horde.bodies {
            let (x, z) = (b.p[0] - me[0], b.p[2] - me[2]);
            wide = wide.max((x * math::cos(yaw) - z * math::sin(yaw)).abs());
            if math::hypot(x, z) < 3.0 {
                sides.insert(((math::atan2(x, z) / std::f32::consts::FRAC_PI_2).round() as i32).rem_euclid(4));
            }
        }
    }
    (wide, sides.len())
}

/// Убитые в замахе не занимают место среди бьющих: остальные продолжают нападать.
#[test]
fn dead_do_not_hold_back_the_living() {
    let mut g = Game::new(3);
    let (c, yaw) = field(&g);
    g.horde.bodies.truncate(3);
    g.players[0].p = mid(c);
    for k in 0..3 {
        let p = [mid(c)[0] + k as f32 - 1.0, c[1] as f32, mid(c)[2] + 1.0];
        let n = g.nav.snap(cell(p)).unwrap();
        g.horde.put(k, mid(g.nav.cells[n as usize]), n, 0);
    }
    for b in &mut g.horde.bodies[..2] {
        (b.mode, b.hit, b.target) = (Mode::Dead, 0.3, Some(0));
    }
    run(&mut g, 6.0, Input { yaw, ..Default::default() });
    assert!(g.players[0].hp < 100.0, "третье тело стоит и смотрит");
}

/// Кто убежал далеко по прямой, того погоня теряет: дальше предела видимости тела не знают, где он.
#[test]
fn far_runner_is_lost() {
    let mut g = Game::new(1);
    let (c, yaw) = field(&g);
    g.horde.bodies.truncate(1);
    g.players[0].p = mid(c);
    let back = [mid(c)[0] + math::sin(yaw) * 4.0, c[1] as f32, mid(c)[2] + math::cos(yaw) * 4.0];
    let n = g.nav.snap(cell(back)).unwrap();
    g.horde.put(0, mid(g.nav.cells[n as usize]), n, 0);
    run(&mut g, 1.0, Input { yaw, ..Default::default() });
    // Сразу за предел видимости: бежать так долго по одной улице негде.
    let far = [mid(c)[0] - math::sin(yaw) * 66.0, c[1] as f32, mid(c)[2] - math::cos(yaw) * 66.0];
    g.players[0].p = far;
    run(&mut g, 6.0, Input { yaw, ..Default::default() });
    assert!(g.horde.bodies[0].mode != Mode::Chase, "погоня видит сквозь весь город");
}

/// На заборе в два блока от тел не спрятаться: рука достаёт.
#[test]
fn low_perch_is_not_safe() {
    let mut g = Game::new(3);
    let (c, yaw) = field(&g);
    g.horde.bodies.truncate(1);
    for y in 0..2 {
        g.c.w.set([c[0], c[1] + y, c[2]], B::Fence);
    }
    g.players[0].p = [mid(c)[0], c[1] as f32 + 2.0, mid(c)[2]];
    let n = g.nav.snap([c[0] + 3, c[1], c[2]]).unwrap();
    g.horde.put(0, mid(g.nav.cells[n as usize]), n, 0);
    // Тело не сразу поворачивается лицом к забору.
    run(&mut g, 25.0, Input { yaw, ..Default::default() });
    assert!(g.players[0].p[1] > c[1] as f32 + 1.9, "упал с забора");
    let b = &g.horde.bodies[0];
    assert!(g.players[0].hp < 100.0, "тело стоит под забором и не бьёт: человек {:?}, тело {:?} {:?} замах {}", g.players[0].p, b.p, b.mode, b.hit);
}

/// Все связи графа путей двусторонние. Поле шагов считают от человека, а тела идут по нему к человеку: со связью в одну сторону
/// погоня вставала у подножия пожарной лестницы, а человек висел над ней сутками.
#[test]
fn every_step_has_a_way_back() {
    for seed in [3, 8] {
        let g = Game::new(seed);
        let near = |n: u32| g.nav.near[n as usize].into_iter().filter(|m| *m != NONE);
        let odd = (0..g.nav.cells.len() as u32).find_map(|n| near(n).find(|&m| !near(m).any(|k| k == n)).map(|m| (g.nav.cells[n as usize], g.nav.cells[m as usize])));
        assert_eq!(odd, None, "сид {seed}: туда можно, обратно нельзя");
    }
}

/// Крыша с пожарной лестницей — передышка, а не убежище: стая видела, куда человек полез, поднимается следом и достаёт.
#[test]
fn roof_is_not_safe() {
    let mut g = Game::new(3);
    let eye = |c: Cell| [mid(c)[0], c[1] as f32 + 1.6, mid(c)[2]];
    // Лестница на улице у глухой стены: низ, верх, в какой стороне стена и откуда низ видно.
    let (low, top, wall, start) = g.nav.cells.iter().filter(|c| c[1] == g.c.w.level(c[0], c[2]) + 1 && g.c.w.get(**c) == B::Ladder && !g.roofed(**c)).find_map(|&c| {
        let top = (c[1]..NY - 2).take_while(|&y| g.c.w.get([c[0], y, c[2]]) == B::Ladder).last()?;
        let wall = [(1, 0), (-1, 0), (0, 1), (0, -1)].into_iter().find(|d| g.c.w.get([c[0] + d.0, c[1], c[2] + d.1]).solid())?;
        let roof = (1..4).all(|k| g.nav.at([c[0] + wall.0 * k, top, c[2] + wall.1 * k]).is_some());
        let foot = g.nav.field(g.nav.at(c)?, 12);
        let start: Vec<u32> = (0..foot.len()).filter(|&n| (7..12).contains(&foot[n]) && g.nav.cells[n][1] == c[1] && g.c.w.sees(eye(c), eye(g.nav.cells[n]))).map(|n| n as u32).step_by(3).take(4).collect();
        (top - c[1] >= 8 && roof && start.len() == 4).then_some((c, top, wall, start))
    }).expect("в городе есть дом с пожарной лестницей");
    g.players[0].p = mid(low);
    g.horde.bodies.truncate(start.len());
    for (i, &n) in start.iter().enumerate() {
        g.horde.put(i, mid(g.nav.cells[n as usize]), n, 0);
    }
    let yaw = math::atan2(-wall.0 as f32, -wall.1 as f32);
    let mut up = 0.0;
    for t in 0..180 {
        // Лезет, отходит от края и стоит.
        let me = &g.players[0];
        let on = (me.p[0] - mid(low)[0]) * wall.0 as f32 + (me.p[2] - mid(low)[2]) * wall.1 as f32;
        let go = if on < 2.5 { [0.0, 1.0] } else { [0.0; 2] };
        up = me.p[1];
        run(&mut g, 0.5, Input { yaw, go, ..Default::default() });
        if g.players[0].hp < 100.0 {
            println!("поднялся до {up}, крыша {top}, добрались за {} с", t as f32 / 2.0);
            assert!(up >= top as f32 && t > 10, "достали раньше, чем поднялся: высота {up}, крыша {top}");
            return;
        }
    }
    panic!("не поднялись: человек на {up}, крыша {top}, тела {:?}", g.horde.bodies.iter().map(|b| (b.p, b.mode)).collect::<Vec<_>>());
}

/// В больнице тел много с самого начала, без шума они оттуда не уходят, а у места старта жильцов нет.
#[test]
fn hospital_is_full_and_stays_so() {
    for seed in 1..=4 {
        let mut g = Game::new(seed);
        let start = g.players[0].p;
        let of = |g: &Game, name: &str| -> usize {
            g.horde.bodies.iter().filter(|b| b.alive() && g.c.places.iter().any(|p| p.name.starts_with(name) && p.r.has(cell(b.p)[0], cell(b.p)[2]))).count()
        };
        let (was, police) = (of(&g, "больница"), of(&g, "полиция"));
        println!("сид {seed}: больница {was}, полиция {police}, поликлиники {}, опорные пункты {}, часть {}, стадион {}, вокзал {}, всего тел {}", of(&g, "поликлиника"), of(&g, "опорный пункт"), of(&g, "войсковая часть"), of(&g, "стадион"), of(&g, "автовокзал"), g.horde.bodies.len());
        assert!((35..=140).contains(&was), "сид {seed}: в больнице {was}");
        assert!((6..=40).contains(&police), "сид {seed}: в полиции {police}");
        let groups = &g.horde.groups;
        assert!(g.horde.bodies.iter().filter(|b| groups[b.group].lair).all(|b| dist(b.p, start) >= 39.0));
        for _ in 0..20 * 60 {
            g.step(0.05, &[Input::default()]);
        }
        assert!(of(&g, "больница") * 10 >= was * 9, "сид {seed}: через минуту в больнице {} из {was}", of(&g, "больница"));
    }
}

/// Кто в форме, тот крепче: в туловище и в голову военному нужно больше попаданий, по ногам броня не помогает.
/// В полиции с начала партии сидят полицейские.
#[test]
fn uniforms_are_tougher() {
    let g = Game::new(2);
    let b = &g.rules.horde.breeds;
    let hits = |breed: Breed, zone: Zone, dmg: f32| {
        let m = b.of(breed);
        let part = match zone {
            Zone::Head => g.rules.zones.head * m.head,
            Zone::Torso => m.torso,
            Zone::Leg => g.rules.zones.leg,
        };
        (m.hp / (dmg * part)).ceil()
    };
    let pistol = g.rules.weapon(Item::Pistol).unwrap().damage;
    for z in [Zone::Head, Zone::Torso, Zone::Leg] {
        println!("{z:?}: обычный {}, полицейский {}, военный {}", hits(Breed::Plain, z, pistol), hits(Breed::Police, z, pistol), hits(Breed::Soldier, z, pistol));
    }
    assert!(hits(Breed::Plain, Zone::Torso, pistol) < hits(Breed::Police, Zone::Torso, pistol));
    assert!(hits(Breed::Police, Zone::Torso, pistol) < hits(Breed::Soldier, Zone::Torso, pistol));
    assert!(hits(Breed::Soldier, Zone::Head, pistol) <= 3.0, "военного нельзя убить в голову");
    assert!(b.plain.bite < b.police.bite && b.police.bite < b.soldier.bite);
    let station = g.c.places.iter().position(|p| p.name.starts_with("полиция")).unwrap();
    let in_station: Vec<Breed> = g.horde.bodies.iter().filter(|b| g.horde.groups[b.group].place == Some(station)).map(|b| b.breed).collect();
    assert!(in_station.len() >= 6 && in_station.iter().all(|b| *b == Breed::Police));
    let street = g.horde.bodies.iter().filter(|b| !g.horde.groups[b.group].lair);
    let armed = street.clone().filter(|b| matches!(b.breed, Breed::Police | Breed::Soldier)).count();
    assert!(armed * 5 < street.count(), "на улицах слишком много военных: {armed}");
}

/// Вокруг стоящего человека толпа встаёт кругом: никто не стоит друг в друге, лишние ждут поодаль.
#[test]
fn crowd_makes_a_ring() {
    let mut all = vec![];
    for seed in 1..7 {
        let mut g = Game::new(seed);
        let (c, yaw) = field(&g);
        let n = 14;
        g.horde.bodies.truncate(n);
        g.players[0].p = mid(c);
        // Все приходят с одной стороны.
        for k in 0..n {
            let p = [mid(c)[0] - math::sin(yaw) * (9.0 + k as f32 * 0.5), c[1] as f32, mid(c)[2] - math::cos(yaw) * (9.0 + k as f32 * 0.5)];
            let n = g.nav.snap(cell(p)).unwrap();
            g.horde.put(k, mid(g.nav.cells[n as usize]), n, 0);
        }
        let (mut stacked, mut looks, mut sides) = (0, 0, std::collections::BTreeSet::new());
        for t in 0..60 {
            run(&mut g, 0.25, Input { yaw, ..Default::default() });
            g.players[0].hp = 100.0;
            g.players[0].health = Health::default();
            if t < 32 {
                continue;
            }
            let near: Vec<V3> = g.horde.bodies.iter().map(|b| b.p).filter(|p| dist(*p, mid(c)) < 5.0).collect();
            looks += near.len();
            stacked += near.iter().enumerate().filter(|(a, p)| near.iter().enumerate().any(|(b, q)| *a != b && dist(**p, *q) < 0.45)).count();
            for p in near.iter().filter(|p| dist(**p, mid(c)) < 2.2) {
                sides.insert(((math::atan2(p[0] - mid(c)[0], p[2] - mid(c)[2]) / std::f32::consts::FRAC_PI_4).round() as i32).rem_euclid(8));
            }
        }
        all.push((sides.len(), stacked as f32 / looks.max(1) as f32));
    }
    println!("сторон из восьми и доля стоящих друг в друге: {all:?}");
    assert!(all.iter().filter(|a| a.0 >= 6).count() >= 5, "подошли с одной стороны: {all:?}");
    assert!(all.iter().filter(|a| a.1 < 0.25).count() >= 5, "стоят друг в друге: {all:?}");
}

/// Человек в комнате с одной запертой дверью: толпа ломает вход, входит друг за другом и расходится по комнате.
#[test]
fn crowd_comes_through_a_door_one_by_one() {
    let (mut all, mut stacked) = (0, 0);
    for seed in [3, 5, 6] {
        let mut g = Game::new(seed);
        // Комната на первом этаже с единственной дверью не у самого человека.
        let (n, door) = (0..g.nav.cells.len() as u32).step_by(7).find_map(|n| {
            let c = g.nav.cells[n as usize];
            if c[1] != g.c.w.level(c[0], c[2]) + 1 || c[0] < 300 || c[2] < 300 || g.c.w.get(c) != B::Air || !g.main(n) || !g.roofed(c) {
                return None;
            }
            let (mut room, mut doors, mut k) = (vec![n], std::collections::BTreeSet::new(), 0);
            while k < room.len() && room.len() <= 40 {
                for m in g.nav.near[room[k] as usize].into_iter().filter(|m| *m != NONE) {
                    if g.c.w.get(g.nav.cells[m as usize]) != B::Air {
                        doors.insert(m);
                    } else if !room.contains(&m) {
                        room.push(m);
                    }
                }
                k += 1;
            }
            let door = g.nav.cells[*doors.first()? as usize];
            ((14..=40).contains(&room.len()) && doors.len() == 1 && g.c.w.get(door) == B::Door && dist(mid(door), mid(c)) > 3.0).then_some((n, door))
        }).expect("комната с одной дверью");
        let me = mid(g.nav.cells[n as usize]);
        let far = g.nav.field(n, 40);
        let from: Vec<u32> = (0..far.len() as u32).filter(|&m| (15..40).contains(&far[m as usize]) && g.main(m)).step_by(3).take(14).collect();
        assert_eq!(from.len(), 14);
        g.c.w.set_door(door, B::Locked);
        (g.players[0].p, g.players[0].asleep) = (me, None);
        g.horde.bodies.truncate(from.len());
        for (k, &m) in from.iter().enumerate() {
            g.horde.put(k, mid(g.nav.cells[m as usize]), m, 0);
        }
        for _ in 0..160 {
            let i = Input::idle(&g.players[0]);
            for _ in 0..8 {
                // Погоня знает, где он, сколько бы ни ломала дверь.
                g.horde.bodies.iter_mut().for_each(|b| (b.sees, b.since) = (true, 0.0));
                g.step(DT, &[i]);
                g.players[0].hp = 100.0;
                g.players[0].health = Health::default();
            }
            let on: Vec<V3> = g.horde.bodies.iter().map(|b| b.p).filter(|p| dist(*p, me) < 12.0).collect();
            all += on.len();
            stacked += on.iter().enumerate().filter(|(a, p)| on.iter().enumerate().any(|(b, q)| *a != b && dist(**p, *q) < 0.45)).count();
        }
        let near = g.horde.bodies.iter().filter(|b| dist(b.p, me) < 7.0).count();
        println!("сид {seed}: у человека {near} из 14, у дома {all}, друг в друге {stacked}");
        assert!(near >= 10, "сид {seed}: внутрь прошли только {near}");
    }
    assert!(stacked * 10 < all, "в дверях стоят друг в друге: {stacked} из {all}");
}

/// Частыми слабыми ударами нельзя держать тело оглушённым: между ними оно успевает ударить.
#[test]
fn blows_do_not_lock_a_body() {
    let mut g = Game::new(3);
    let (c, yaw) = field(&g);
    g.horde.bodies.truncate(1);
    g.players[0].p = mid(c);
    let n = g.nav.snap([c[0] + 1, c[1], c[2]]).unwrap();
    g.horde.put(0, mid(g.nav.cells[n as usize]), n, 0);
    g.horde.bodies[0].hp = 1e6;
    let mut hits = 0;
    for _ in 0..60 {
        let Game { horde, c, nav, links, boards, rng, events, fx, time, rules, .. } = &mut g;
        let mut env = horde::Env { city: c, nav, links, boards, rng, events, fx, time: *time, tune: &rules.horde };
        horde.strike(0, 1.0, false, &mut env);
        let hp = g.players[0].hp;
        run(&mut g, 0.2, Input { yaw, ..Default::default() });
        hits += usize::from(g.players[0].hp < hp - 4.0);
        g.players[0].hp = 100.0;
        g.players[0].health = Health::default();
    }
    println!("за 12 секунд избиваемое тело ударило {hits} раз");
    assert!(hits >= 3, "ударов {hits}");
}

/// Человека видно на крыше с улицы: стая находит лестницу дома, поднимается и бьёт.
#[test]
fn pack_climbs_to_a_human_seen_on_a_roof() {
    let mut up = vec![];
    for seed in 1..6 {
        let mut g = Game::new(seed);
        // Плоская крыша с пожарной лестницей: край, откуда видна улица под домом.
        let up_to = |c: Cell| c[1] - g.c.w.level(c[0], c[2]) - 1;
        let spot = g.nav.cells.iter().enumerate().filter(|(n, c)| up_to(**c) >= 2 * FLOOR && g.main(*n as u32) && !g.roofed(**c) && g.c.place_at(**c).is_some_and(|p| up_to(**c) == g.c.places[p].floors * FLOOR)).step_by(37).find_map(|(n, &c)| {
            let f = g.nav.field(n as u32, 85);
            let on = [mid(c)[0], c[1] as f32 + 1.5, mid(c)[2]];
            let street: Vec<u32> = (0..f.len()).filter(|&m| (30..85).contains(&f[m]) && up_to(g.nav.cells[m]) == 0 && !g.roofed(g.nav.cells[m])).map(|m| m as u32).filter(|&m| {
                let q = mid(g.nav.cells[m as usize]);
                dist(q, on) < 30.0 && g.c.w.sees([q[0], q[1] + 1.6, q[2]], on)
            }).step_by(5).take(5).collect();
            (street.len() == 5).then_some((c, street))
        });
        let Some((c, street)) = spot else { continue };
        g.players[0].p = mid(c);
        g.horde.bodies.truncate(5);
        for (k, &n) in street.iter().enumerate() {
            g.horde.put(k, mid(g.nav.cells[n as usize]), n, 0);
        }
        let mut t = 0.0;
        while t < 90.0 && g.players[0].hp > 99.0 {
            run(&mut g, 0.5, Input::default());
            t += 0.5;
        }
        up.push((seed, c[1] - g.c.w.level(c[0], c[2]) - 1, t, g.players[0].hp < 99.0));
    }
    println!("сид, высота крыши, через сколько секунд ударили: {up:?}");
    assert!(up.len() >= 4 && up.iter().filter(|u| u.3).count() * 5 >= up.len() * 4, "на крыше не достают: {up:?}");
}
