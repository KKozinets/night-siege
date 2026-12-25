//! Оружие, стрелы, метательное и ловушки на площадке с одним или несколькими телами.
use sim::*;
use world::{B, V3, dist, math, mid};

const DT: f32 = 0.05;

fn run(g: &mut Game, secs: f32, i: Input) {
    let end = g.time + secs;
    while g.time < end && g.end.is_none() {
        g.step(DT, &[i]);
        g.fx.clear();
        g.players[0].hp = 100.0;
        g.players[0].stamina = 100.0;
    }
}
fn give(g: &mut Game, it: Item, n: u32) {
    for _ in 0..n {
        let t = g.rules.tracked(it).then(|| Thing::new(it));
        g.players[0].put(it, 1, t);
    }
}
/// Крыша мира: ровная площадка под открытым небом, игрок в середине, тела на заданных местах и не двигаются.
fn field(at: &[(f32, f32)]) -> Game {
    let mut g = Game::new(5);
    let c = [g.c.start[0], world::NY - 12, g.c.start[2]];
    for x in -30..=30 {
        for z in -30..=30 {
            g.c.w.set([c[0] + x, c[1] - 1, c[2] + z], B::Concrete);
            for y in 0..11 {
                g.c.w.set([c[0] + x, c[1] + y, c[2] + z], B::Air);
            }
        }
    }
    g.players[0].p = mid(c);
    g.horde.bodies.truncate(at.len());
    for (b, (x, z)) in g.horde.bodies.iter_mut().zip(at) {
        b.p = [c[0] as f32 + 0.5 + x, c[1] as f32, c[2] as f32 + 0.5 + z];
        b.stun = 1e6;
        // Первые тела города бывают и полицейскими: броня сбила бы счёт пуль.
        (b.breed, b.hp) = (Breed::Plain, g.rules.horde.breeds.plain.hp);
        // Спиной к игроку: он стоит с юга.
        b.yaw = 0.0;
    }
    // Карманы пусты: вещи каждая проверка даёт сама.
    let me = &mut g.players[0];
    me.strip();
    me.put(Item::Jacket, 1, None);
    g
}
/// Взгляд на точку на высоте h над ногами тела.
fn aim(g: &Game, i: usize, h: f32) -> Input {
    let (e, p) = (g.players[0].eye(), g.horde.bodies[i].p);
    look(e, [p[0], p[1] + h, p[2]])
}
fn look(e: V3, p: V3) -> Input {
    let v = [p[0] - e[0], p[1] - e[1], p[2] - e[2]];
    Input { yaw: math::atan2(-v[0], -v[2]), pitch: math::atan2(v[1], math::hypot(v[0], v[2])), ..Default::default() }
}
fn armed(g: &mut Game, w: Item, ammo: Item, n: u32) {
    give(g, w, 1);
    give(g, ammo, n);
    g.players[0].wield(w, None);
    g.players[0].swing = 0.0;
    run(g, 0.1, Input::default());
    g.step(DT, &[Input { reload: true, ..Default::default() }]);
    run(g, 8.0, Input::default());
}
fn hit(g: &mut Game, i: Input) {
    g.step(DT, &[i]);
    g.step(DT, &[Input { attack: true, ..i }]);
}
/// Удар холодным: от нажатия до касания проходит замах.
fn blow(g: &mut Game, i: Input) {
    hit(g, i);
    while g.players[0].blow.is_some() {
        g.step(DT, &[i]);
    }
}
fn load(g: &Game) -> u32 {
    g.players[0].armed().map_or(0, |t| t.load)
}

#[test]
fn head_kills_body_does_not_leg_slows() {
    let mut g = field(&[(0.0, -8.0)]);
    armed(&mut g, Item::Pistol, Item::Ammo, 60);
    let (mut dead, mut shots) = (0, 0);
    while shots < 30 {
        g.horde.bodies[0].hp = 60.0;
        g.horde.bodies[0].mode = Mode::Duty;
        g.players[0].kick = 0.0;
        if load(&g) == 0 {
            g.step(DT, &[Input { reload: true, ..Default::default() }]);
            run(&mut g, 3.0, Input::default());
        }
        let i = aim(&g, 0, 1.6);
        hit(&mut g, Input { crouch: false, ..i });
        // Считаем попадания в голову: пуля может уйти мимо.
        if g.horde.bodies[0].hp < 60.0 {
            shots += 1;
            dead += u32::from(!g.horde.bodies[0].alive());
        } else {
            give(&mut g, Item::Ammo, 1);
        }
        run(&mut g, 0.4, i);
    }
    assert!(dead >= 27, "в голову: убито {dead} из {shots}");

    // Нога тонкая: с восьми блоков разброс уводит мимо каждую восьмую пулю. Каждая попавшая сбивает с ног, но не убивает.
    // Площадки нет в графе путей: пока идёт перезарядка, тело держим оглушённым, иначе оно уйдёт сквозь неё на землю.
    let spot = [g.players[0].p[0], g.players[0].p[1], g.players[0].p[2] - 8.0];
    g.horde.bodies[0].stun = 1e6;
    armed(&mut g, Item::Pistol, Item::Ammo, 40);
    let (mut legs, mut tries) = (0, 0);
    while legs < 10 && tries < 60 {
        if load(&g) == 0 || g.players[0].armed().is_some_and(|t| t.jammed) {
            g.horde.bodies[0].stun = 1e6;
            g.step(DT, &[Input { reload: true, ..Default::default() }]);
            run(&mut g, 3.0, Input::default());
        }
        let b = &mut g.horde.bodies[0];
        (b.p, b.hp, b.mode, b.stun) = (spot, 60.0, Mode::Duty, 0.0);
        g.players[0].kick = 0.0;
        let i = aim(&g, 0, 0.4);
        hit(&mut g, i);
        tries += 1;
        let b = &g.horde.bodies[0];
        if b.hp < 60.0 {
            legs += 1;
            assert!(b.alive() && b.stun > 1.0, "нога: hp {}, оглушён {}", b.hp, b.stun);
        }
        run(&mut g, 0.4, i);
    }
    assert!(tries <= 15, "в ногу: {legs} из {tries}");
}

#[test]
fn rounds_fit_only_their_guns() {
    let r = Rules::standard();
    let guns: Vec<Item> = ALL_ITEMS.into_iter().filter(|i| r.weapon(*i).is_some_and(|w| !w.melee())).collect();
    assert_eq!(guns.len(), 11);
    for g in &guns {
        for a in &r.weapon(*g).unwrap().ammo {
            let shaft = matches!(a, Item::Arrow | Item::Bolt);
            assert!(shaft || r.rounds[*a as usize].is_some(), "{g:?} заряжают {a:?}");
        }
    }
    let mut g = field(&[]);
    armed(&mut g, Item::Pistol, Item::Ammo45, 10);
    assert_eq!(load(&g), 0);
    assert_eq!(g.players[0].has(Item::Ammo45), 10);
    give(&mut g, Item::Ammo, 5);
    g.step(DT, &[Input { reload: true, ..Default::default() }]);
    run(&mut g, 4.0, Input::default());
    assert_eq!((load(&g), g.players[0].has(Item::Ammo)), (5, 0), "патроны считаются поштучно");
}

#[test]
fn shotgun_loads_one_by_one_and_swaps_shells() {
    let mut g = field(&[]);
    armed(&mut g, Item::Shotgun, Item::Buck, 3);
    assert_eq!((load(&g), g.players[0].has(Item::Buck)), (2, 1));
    give(&mut g, Item::Slug, 2);
    g.step(DT, &[Input { item: Some(Item::Slug), ..Default::default() }]);
    run(&mut g, 4.0, Input::default());
    let me = &g.players[0];
    assert_eq!((me.armed().unwrap().round, load(&g), me.has(Item::Buck), me.has(Item::Slug)), (Some(Item::Slug), 2, 3, 0));
}

#[test]
fn quiet_kill_from_behind_is_not_told() {
    let (mut dead, mut told) = (0, 0);
    // Ближе 1,35 клетки тело чувствует человека и спиной: бить надо с полного замаха.
    let mut g = field(&[(0.0, -1.55)]);
    give(&mut g, Item::Knife, 4);
    g.players[0].wield(Item::Knife, None);
    g.players[0].swing = 0.0;
    let at = g.horde.bodies[0].p;
    for _ in 0..60 {
        // После удара тело приходит в себя и уходит: каждый раз ставим его спиной на то же место.
        let b = &mut g.horde.bodies[0];
        (b.p, b.yaw) = (at, 0.0);
        (b.hp, b.mode, b.aware, b.told, b.stun) = (60.0, Mode::Duty, 0.0, false, 1e6);
        g.events.clear();
        let i = aim(&g, 0, 1.1);
        blow(&mut g, i);
        if !g.horde.bodies[0].alive() {
            dead += 1;
            told += g.events.iter().filter(|e| matches!(e, Event::Silent { told: true, .. })).count();
        }
        run(&mut g, 0.6, Input::default());
    }
    assert!((45..60).contains(&dead), "нож со спины убил {dead} из 60: почти всегда, но не всегда");
    assert_eq!(told, 0);
}

#[test]
fn blades_wear_out() {
    let mut g = field(&[(0.0, -1.3)]);
    give(&mut g, Item::Knife, 1);
    g.players[0].wield(Item::Knife, None);
    g.players[0].swing = 0.0;
    let mut blows = 0;
    while g.players[0].has(Item::Knife) > 0 {
        g.horde.bodies[0].hp = 1000.0;
        g.horde.bodies[0].aware = 1.0;
        let i = aim(&g, 0, 1.1);
        blow(&mut g, i);
        run(&mut g, 0.5, Input::default());
        blows += 1;
        assert!(blows < 500, "нож не сломался");
    }
    assert!((60..120).contains(&blows), "нож выдержал {blows} ударов");
    assert_eq!(g.players[0].weapon, None);
}

#[test]
fn arrows_fly_in_an_arc_and_can_be_picked_up() {
    let mut g = field(&[(0.0, -20.0)]);
    give(&mut g, Item::SportBow, 1);
    give(&mut g, Item::Arrow, 40);
    g.players[0].wield(Item::SportBow, None);
    g.players[0].swing = 0.0;
    let mut hits = 0;
    for _ in 0..20 {
        let b = &mut g.horde.bodies[0];
        (b.hp, b.mode) = (1000.0, Mode::Duty);
        // Поправка на падение стрелы: 20 клеток при скорости 38 — полсекунды.
        let i = aim(&g, 0, 1.1 + 1.36);
        run(&mut g, 1.6, Input { attack: true, ..i });
        run(&mut g, 1.4, i);
        hits += u32::from(g.horde.bodies[0].hp < 1000.0);
    }
    let back: u32 = g.drops.iter().filter(|d| d.item == Item::Arrow).map(|d| d.n).sum();
    assert_eq!(g.players[0].has(Item::Arrow), 20);
    assert!(hits >= 10, "попал {hits} из 20");
    assert!((8..20).contains(&back), "уцелело стрел {back} из 20");
    let r = &g.rules;
    assert!(r.sound(Sound::Bow).radius <= 5.0 && r.sound(Sound::Shot).radius >= 90.0);
}

#[test]
fn silencer_is_quieter_and_burns_out() {
    let heard = |muffled: bool| {
        let mut g = field(&[]);
        armed(&mut g, Item::Pistol, Item::Ammo, 60);
        if muffled {
            give(&mut g, Item::Silencer, 1);
            g.step(DT, &[Input { item: Some(Item::Silencer), ..Default::default() }]);
            assert!(g.players[0].armed().unwrap().muffler.is_some());
        }
        // Спящий товарищ в 60 клетках: слышит только громкий выстрел.
        g.join().unwrap();
        let p = g.players[0].p;
        let far = world::cell([p[0] + 60.0, p[1] - 1.0, p[2]]);
        for x in -1..=1 {
            for z in -1..=1 {
                g.c.w.set([far[0] + x, far[1], far[2] + z], B::Concrete);
            }
        }
        let mut woke = 0;
        for _ in 0..20 {
            g.players[1].p = [p[0] + 60.0, p[1], p[2]];
            g.players[1].asleep = Some(Sleep { t: 1.0, faint: false, rest: 1.0 });
            if load(&g) == 0 {
                g.step(DT, &[Input { reload: true, ..Default::default() }]);
                run(&mut g, 3.0, Input::default());
                g.players[1].p = [p[0] + 60.0, p[1], p[2]];
                g.players[1].asleep = Some(Sleep { t: 1.0, faint: false, rest: 1.0 });
            }
            g.step(DT, &[Input { attack: true, ..Default::default() }]);
            woke += u32::from(g.players[1].asleep.is_none());
            g.players[0].swing = 0.0;
        }
        (woke, g.players[0].armed().unwrap().muffler)
    };
    let (loud, soft) = (heard(false), heard(true));
    assert!(loud.0 > 3 && soft.0 == 0, "без глушителя разбудил {}, с ним {}", loud.0, soft.0);
    assert!(soft.1.unwrap() < 0.75, "глушитель изношен");
}

#[test]
fn worn_gun_jams_and_reload_clears_it() {
    let mut g = field(&[]);
    armed(&mut g, Item::Pistol, Item::Ammo, 300);
    let mut jams = 0;
    for _ in 0..150 {
        for t in g.players[0].cells.iter_mut().flatten().flat_map(|p| &mut p.things) {
            t.wear = 0.05;
        }
        g.step(DT, &[Input { attack: true, ..Default::default() }]);
        g.players[0].swing = 0.0;
        if g.players[0].armed().unwrap().jammed {
            jams += 1;
            let n = load(&g);
            g.step(DT, &[Input { attack: true, ..Default::default() }]);
            assert_eq!(load(&g), n, "заклинившее не стреляет");
        }
        if g.players[0].armed().unwrap().jammed || load(&g) == 0 {
            g.step(DT, &[Input { reload: true, ..Default::default() }]);
            run(&mut g, 3.0, Input::default());
            assert!(!g.players[0].armed().unwrap().jammed);
        }
    }
    assert!((5..35).contains(&jams), "осечек {jams} из 150");
}

#[test]
fn remote_charge_draws_bodies_to_the_blast_not_to_the_player() {
    // Настоящая улица: заряд в 120 клетках от игрока, тела вокруг живые.
    let mut g = Game::new(5);
    let me = g.players[0].p;
    let spot = (0..g.nav.cells.len()).step_by(97).map(|n| (n, mid(g.nav.cells[n]))).filter(|(n, p)| g.main(*n as u32) && p[1] < 10.0 && (110.0..130.0).contains(&dist(*p, me))).max_by_key(|(_, p)| g.horde.bodies.iter().filter(|b| dist(b.p, *p) < 90.0).count()).unwrap().1;
    g.traps.push(Trap { item: Item::Charge, p: spot, by: 0, t: 0.0 });
    let mean = |g: &Game, ids: &[usize], q: V3| ids.iter().map(|i| dist(g.horde.bodies[*i].p, q)).sum::<f32>() / ids.len() as f32;
    g.step(DT, &[Input { trigger: true, ..Default::default() }]);
    assert!(g.traps.is_empty());
    let ids: Vec<usize> = (0..g.horde.bodies.len()).filter(|i| matches!(g.horde.bodies[*i].mode, Mode::Look { .. })).collect();
    assert!(ids.len() >= 5, "на взрыв пошли {}", ids.len());
    let far = mean(&g, &ids, spot);
    // Полминуты: сначала тела обходят дома, и по прямой взрыв не становится ближе.
    for _ in 0..600 {
        g.step(DT, &[Input::default()]);
    }
    assert!(g.events.iter().any(|e| matches!(e, Event::Noise { what, .. } if what == "взрыв")), "услышавшие передали улью");
    assert!(mean(&g, &ids, spot) < far - 5.0, "тела подошли к взрыву: было {far}, стало {}", mean(&g, &ids, spot));
}

#[test]
fn charge_is_out_of_range_beyond_150() {
    let mut g = field(&[]);
    let p = g.players[0].p;
    g.traps.push(Trap { item: Item::Charge, p: [p[0] + 160.0, p[1], p[2]], by: 0, t: 0.0 });
    g.step(DT, &[Input { trigger: true, ..Default::default() }]);
    assert_eq!(g.traps.len(), 1);
}

#[test]
fn traps_work() {
    // Капкан держит, растяжка взрывается, баллон взрывается от пули.
    let mut g = field(&[(6.0, 0.0), (20.0, 20.0)]);
    let at = g.horde.bodies[0].p;
    g.horde.bodies[0].stun = 0.0;
    g.traps.push(Trap { item: Item::Snare, p: at, by: 0, t: 0.0 });
    g.step(DT, &[Input::default()]);
    assert!(g.horde.bodies[0].stun > 10.0 && g.traps.is_empty());
    assert_eq!(g.drops.last().map(|d| d.item), Some(Item::Snare), "капкан можно забрать");

    let mut g = field(&[(9.0, 0.0), (11.0, 0.0), (20.0, 20.0)]);
    let at = g.horde.bodies[0].p;
    g.traps.push(Trap { item: Item::Tripwire, p: at, by: 0, t: 0.0 });
    g.step(DT, &[Input::default()]);
    assert!(!g.horde.bodies[0].alive() && !g.horde.bodies[1].alive() && g.horde.bodies[2].alive());

    let mut g = field(&[(1.0, -16.0)]);
    armed(&mut g, Item::Carbine, Item::Ammo762, 10);
    let p = g.players[0].p;
    let tank = [p[0], p[1], p[2] - 15.0];
    g.traps.push(Trap { item: Item::GasTank, p: tank, by: 0, t: 0.0 });
    let i = look(g.players[0].eye(), [tank[0], tank[1] + 0.4, tank[2]]);
    hit(&mut g, i);
    assert!(g.traps.is_empty() && !g.horde.bodies[0].alive() && g.fires.len() == 1);
}

#[test]
fn alarm_rings_after_a_delay_and_can_be_placed_by_hand() {
    let mut g = field(&[]);
    give(&mut g, Item::Alarm, 1);
    g.step(DT, &[Input { item: Some(Item::Alarm), ..Default::default() }]);
    run(&mut g, 2.0, Input::default());
    assert_eq!((g.traps.len(), g.players[0].has(Item::Alarm)), (1, 0));
    let mut first = None;
    let t0 = g.time;
    while !g.traps.is_empty() {
        g.step(DT, &[Input::default()]);
        if first.is_none() && g.fx.iter().any(|f| f.0 == world::Fx::Alarm) {
            first = Some(g.time - t0);
        }
        g.fx.clear();
    }
    assert!((27.0..32.0).contains(&first.expect("прозвенел")), "{first:?}");
}

#[test]
fn molotov_burns_and_grenade_waits() {
    let mut g = field(&[(0.0, -9.0)]);
    give(&mut g, Item::Molotov, 1);
    g.step(DT, &[Input { item: Some(Item::Molotov), ..Default::default() }]);
    let i = aim(&g, 0, 1.0);
    g.step(DT, &[Input { throw: true, ..i }]);
    run(&mut g, 5.0, Input::default());
    assert!(!g.horde.bodies[0].alive(), "сгорел: hp {}", g.horde.bodies[0].hp);
    run(&mut g, 12.0, Input::default());
    assert!(g.fires.is_empty(), "огонь погас");

    let mut g = field(&[(0.0, -9.0)]);
    give(&mut g, Item::Grenade, 1);
    g.step(DT, &[Input { item: Some(Item::Grenade), ..Default::default() }]);
    let i = aim(&g, 0, 0.3);
    g.step(DT, &[Input { throw: true, ..i }]);
    run(&mut g, 3.0, Input::default());
    assert!(g.horde.bodies[0].alive() && g.bottles.len() == 1, "ещё не взорвалась");
    run(&mut g, 1.0, Input::default());
    assert!(!g.horde.bodies[0].alive() && g.bottles.is_empty());
}

#[test]
fn thrown_stone_breaks_a_window_and_stays() {
    let mut g = field(&[]);
    let c = world::cell(g.players[0].p);
    for x in -2..=2 {
        for y in 0..4 {
            g.c.w.set([c[0] + x, c[1] + y, c[2] - 5], B::Glass);
        }
    }
    give(&mut g, Item::Stone, 1);
    g.step(DT, &[Input { item: Some(Item::Stone), ..Default::default() }]);
    g.step(DT, &[Input { throw: true, ..Default::default() }]);
    run(&mut g, 3.0, Input::default());
    assert!((0..4).any(|y| g.c.w.get([c[0], c[1] + y, c[2] - 5]) == B::Air));
    assert!(g.drops.iter().any(|d| d.item == Item::Stone && d.p[2] < c[2] as f32 - 4.0));
}

#[test]
fn guns_are_rare() {
    // L-05: за оружием идут в войсковую часть и в полицию. Кроме них и тайников стволы единицы, автоматов и пулемётов там нет.
    // Автомат в тайнике — находка на несколько городов, четыре города о такой редкости ничего не говорят: считаем двенадцать.
    let sum = std::thread::scope(|s| {
        let jobs: Vec<_> = (1..=3).map(|k| s.spawn(move || (k..=12).step_by(3).map(guns_in_city).fold((0, 0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1, a.2 + b.2)))).collect();
        jobs.into_iter().map(|j| j.join().expect("город проверен")).fold((0, 0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1, a.2 + b.2))
    });
    let (out, auto, chance) = sum;
    println!("за 12 городов вне оружейных мест {out}, автоматов и пулемётов вне части, полиции и тайников {auto}, в тайниках в среднем {chance:.1}");
    assert!((12..=108).contains(&out), "за 12 городов вне оружейных мест {out}");
    assert_eq!(auto, 0, "автоматы и пулемёты вне части, полиции и тайников");
    // Для тайников считаем шанс, а не находки: он не зависит от удачи.
    assert!(chance <= 4.5, "автоматов и пулемётов в тайниках за 12 городов в среднем {chance}");
}
/// Стволы и отдельно автоматы с пулемётами вне части, полиции и тайников и сколько автоматов в среднем лежит в тайниках одного города. Заодно проверяет сами оружейные места.
fn guns_in_city(seed: u64) -> (usize, usize, f32) {
    use citygen::{Kind, Theme};
    let (mut out, mut auto, mut chance) = (0, 0, 0.0);
    let g = Game::new(seed);
    let loud = |i: &Item| matches!(i, Item::Rifle | Item::MachineGun);
    let hoard: f32 = g.rules.loot.themes.iter().filter(|t| t.theme == Theme::Stash).flat_map(|t| &t.items).filter(|t| loud(&t.0)).map(|t| t.1).sum();
    {
        assert!(g.c.police().is_some(), "сид {seed}: нет участка");
        let guns = |c: &world::Cell| g.loot[c].iter().filter(|i| g.rules.weapon(**i).is_some_and(|w| w.gun())).count();
        let inside = |p: &citygen::Place, only: Option<B>| g.c.boxes.iter().map(|b| b.0).filter(|c| p.r.has(c[0], c[2]) && only.is_none_or(|b| g.c.w.get(*c) == b)).collect::<Vec<world::Cell>>();
        for (c, k, t) in &g.c.boxes {
            if !matches!(k, Kind::Police | Kind::Army) {
                if *t == Theme::Stash {
                    chance += hoard;
                } else {
                    auto += g.loot[c].iter().filter(|i| loud(i)).count();
                    out += guns(c);
                }
            }
        }
        for p in g.c.places.iter().filter(|p| p.kind == Kind::Police) {
            let n: usize = inside(p, None).iter().map(guns).sum();
            // В главном участке лежит ещё и запас на нескольких человек, со стволами разных калибров и полутысячей патронов.
            let stock: usize = if g.c.police().is_some_and(|s| std::ptr::eq(s, p)) { g.rules.loot.arsenal.iter().filter(|a| g.rules.weapon(a.0).is_some_and(|w| w.gun())).map(|a| a.1 as usize).sum() } else { 0 };
            assert!((stock.max(1)..=stock + 8).contains(&n), "сид {seed}: {}, стволов {n}", p.name);
            if stock > 0 {
                let ammo = [Item::Ammo, Item::Ammo45, Item::Ammo545, Item::Ammo762, Item::Buck, Item::Slug];
                let rounds: f32 = inside(p, Some(B::Locker)).iter().flat_map(|c| &g.loot[c]).filter(|i| ammo.contains(i)).map(|i| (g.rules.item(*i).pack as f32 + 1.0) / 2.0).sum();
                assert!(stock >= 10 && (450.0..700.0).contains(&rounds), "сид {seed}: в участке патронов {rounds}");
            }
        }
        // Оружейная за двумя дверями богаче всей остальной части: по стволу на шкаф, а в прочих ящиках они случайны.
        let base = g.c.places.iter().find(|p| p.kind == Kind::Army).expect("войсковая часть есть");
        let (all, safe) = (inside(base, None), inside(base, Some(B::Locker)));
        let (n, m): (usize, usize) = (all.iter().map(guns).sum(), safe.iter().map(guns).sum());
        assert!(n >= 4 && m * all.len() > 3 * n * safe.len(), "сид {seed}: в части стволов {n}, в оружейной {m}");
    }
    (out, auto, chance)
}

#[test]
fn own_blast_hurts_the_thrower_but_not_a_mate() {
    let mut g = field(&[]);
    g.join().unwrap();
    let p = g.players[0].p;
    g.players[1].p = [p[0] + 1.0, p[1], p[2]];
    g.traps.push(Trap { item: Item::Charge, p: [p[0], p[1], p[2] + 5.0], by: 0, t: 0.0 });
    g.step(DT, &[Input { trigger: true, ..Default::default() }]);
    assert!(g.players[0].hp < 80.0 && g.players[1].hp > 99.0, "{} и {}", g.players[0].hp, g.players[1].hp);
}

#[test]
fn held_trigger_does_not_restart_reload() {
    let mut g = field(&[]);
    armed(&mut g, Item::Shotgun, Item::Buck, 9);
    let fire = Input { attack: true, ..Default::default() };
    run(&mut g, 2.5, fire);
    g.fx.clear();
    let had = g.players[0].has(Item::Buck);
    run(&mut g, 6.0, fire);
    assert!(g.players[0].has(Item::Buck) < had, "патроны ложатся в ружьё, пока курок зажат");
}

/// Урон приходит вместе с оружием, а не с нажатием, и чем тяжелее оружие, тем позже.
#[test]
fn blow_lands_when_the_weapon_arrives() {
    let mut last = 0;
    for w in [Item::Knife, Item::Bat, Item::Sledge] {
        let mut g = field(&[(0.0, -1.3)]);
        give(&mut g, w, 1);
        g.players[0].wield(w, None);
        g.players[0].swing = 0.0;
        g.horde.bodies[0].hp = 1000.0;
        let i = aim(&g, 0, 1.1);
        hit(&mut g, i);
        assert_eq!(g.horde.bodies[0].hp, 1000.0, "{w:?} только замахнулся");
        let mut n = 0;
        while g.horde.bodies[0].hp == 1000.0 {
            g.step(DT, &[i]);
            n += 1;
            assert!(n < 40, "{w:?} не попал");
        }
        assert!(n > last, "{w:?}: {n} шагов, у прошлого {last}");
        last = n;
    }
    // Отвернулся до касания — промахнулся. Сменил оружие — замах пропал.
    for swap in [false, true] {
        let mut g = field(&[(0.0, -1.3)]);
        give(&mut g, Item::Sledge, 1);
        give(&mut g, Item::Knife, 1);
        g.players[0].wield(Item::Sledge, None);
        g.players[0].swing = 0.0;
        g.horde.bodies[0].hp = 1000.0;
        let i = aim(&g, 0, 1.1);
        hit(&mut g, i);
        let i = if swap { Input { item: Some(Item::Knife), ..i } } else { Input { yaw: i.yaw + 3.0, ..i } };
        run(&mut g, 1.0, i);
        assert_eq!(g.horde.bodies[0].hp, 1000.0);
    }
}

/// Дальность разная: на одном и том же расстоянии одно оружие достаёт, другое нет.
#[test]
fn weapons_reach_differently() {
    let far = |w: Option<Item>| {
        let hits = |d: f32| {
            let mut g = field(&[(0.0, -d)]);
            if let Some(w) = w {
                give(&mut g, w, 1);
            }
            g.horde.bodies[0].hp = 1000.0;
            let i = aim(&g, 0, 1.1);
            blow(&mut g, i);
            g.horde.bodies[0].hp < 1000.0
        };
        let (mut near, mut out) = (1.0, 4.0);
        for _ in 0..6 {
            let d = (near + out) / 2.0;
            if hits(d) { near = d } else { out = d }
        }
        near
    };
    let all: Vec<f32> = [None, Some(Item::Knife), Some(Item::Crowbar), Some(Item::Axe), Some(Item::Bat), Some(Item::Sledge)].into_iter().map(far).collect();
    assert!(all.windows(2).all(|w| w[1] >= w[0] + 0.1), "{all:?}");
    assert!(all[5] > all[0] + 1.2, "{all:?}");
}

/// Прицеливание поднимает оружие не сразу, сужает разброс и увод, замедляет шаг и не даёт бежать. Холодным не целятся.
#[test]
fn aiming_steadies_the_gun() {
    let mut g = Game::new(3);
    g.horde.bodies.clear();
    for i in [Item::Pistol, Item::Pistol45, Item::Revolver, Item::Shotgun, Item::Sawnoff, Item::Carbine, Item::Rifle, Item::MachineGun, Item::Crossbow, Item::SportBow, Item::CompoundBow] {
        let w = g.rules.weapon(i).unwrap().clone();
        let me = &mut g.players[0];
        (me.weapon, me.sight, me.kick, me.act) = (Some(i), 0.0, 0.0, None);
        let hip = me.spread(&w);
        let aim = Input { aim: true, ..Input::idle(me) };
        g.step(DT, &[aim]);
        let part = g.players[0].sight;
        assert!(part > 0.0 && part < 0.5, "{i:?}: сразу у глаз {part}");
        run(&mut g, 0.6, aim);
        let me = &g.players[0];
        assert!(me.sight == 1.0 && me.spread(&w) < hip * 0.65, "{i:?}: разброс {} и {hip}", me.spread(&w));
        // Со стволом у глаз не бегут.
        g.step(DT, &[Input { go: [0.0, 1.0], run: true, ..aim }]);
        assert!(!g.players[0].running && g.players[0].sight == 1.0);
        run(&mut g, 0.3, Input { aim: false, ..aim });
        assert_eq!(g.players[0].sight, 0.0);
    }
    g.players[0].weapon = Some(Item::Knife);
    let aim = Input { aim: true, ..Input::idle(&g.players[0]) };
    run(&mut g, 0.5, aim);
    assert_eq!(g.players[0].sight, 0.0);
}

/// Другое оружие берут, не дожидаясь конца перезарядки, а патроны при этом целы. Еду и питьё смена оружия не прерывает.
#[test]
fn another_weapon_breaks_reloading() {
    let mut g = field(&[]);
    give(&mut g, Item::Pistol, 1);
    give(&mut g, Item::Rifle, 1);
    give(&mut g, Item::Ammo, 20);
    give(&mut g, Item::Water, 1);
    g.players[0].wield(Item::Pistol, None);
    g.players[0].swing = 0.0;
    let take = |i: Item| Input { item: Some(i), ..Default::default() };
    run(&mut g, 0.1, Input::default());
    g.step(DT, &[Input { reload: true, ..Default::default() }]);
    run(&mut g, 0.3, Input::default());
    assert!(g.players[0].act.is_some_and(|a| a.job == Job::Reload));
    // То же самое оружие перезарядку не сбивает.
    g.step(DT, &[take(Item::Pistol)]);
    assert!(g.players[0].act.is_some_and(|a| a.job == Job::Reload));
    g.step(DT, &[take(Item::Rifle)]);
    assert_eq!((g.players[0].weapon, g.players[0].has(Item::Ammo)), (Some(Item::Rifle), 20));
    run(&mut g, 0.5, Input::default());
    g.step(DT, &[take(Item::Water)]);
    g.step(DT, &[take(Item::Pistol)]);
    assert!(g.players[0].act.is_some_and(|a| a.job == Job::Use(Item::Water)) && g.players[0].weapon == Some(Item::Rifle));
}
