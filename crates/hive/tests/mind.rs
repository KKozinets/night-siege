//! Встроенный разум: знает только то, что передали тела, повторяется на том же сиде и не мечется.
use hive::*;
use horde::{Event, Task};
use sim::*;
use world::*;

const DT: f32 = 1.0 / 30.0;

fn game(seed: u64, at: V3) -> Game {
    let mut g = Game::new(seed);
    g.players[0].p = at;
    g
}
fn told(v: &View, k: &Knowledge) -> String {
    report(v, k, &[], &Memory { n: 1, passed: None, notes: "", refused: &[] })
}
/// Карта знаний без тел на улицах: ничто не мешает вероятности растекаться.
fn empty() -> (Game, Knowledge) {
    let mut g = game(3, [12.5, 9.0, 12.5]);
    g.horde.bodies.iter_mut().for_each(|b| b.p = [8.5, 60.0, 8.5]);
    let k = Knowledge::new(&g.c, &g.nav);
    (g, k)
}
fn sight(at: Cell) -> Event {
    Event::Sight { who: 0, g: 0, at, slime: false, gun: false }
}

/// U-02: человек стоит в разных концах карты, тела его не видели и не слышали — улей думает и делает одно и то же.
#[test]
fn hive_does_not_know_where_the_human_is() {
    let play = |at: V3| {
        let mut g = game(4, at);
        // Вдали от человека тела ходят крупными шагами и оказываются на долю клетки в стороне. Здесь сравнивается разум, поэтому шаг у всех один.
        g.rules.horde.away = f32::INFINITY;
        let mut m = Mind::new(&g);
        let mut all = vec![];
        for n in 0..1800 {
            g.players[0].p = at;
            g.step(DT, &[]);
            if n == 900 {
                g.events.push(Event::Noise { what: "звон".into(), g: 0, at: [500, G + 1, 400], near: false, quiet: false, err: 5.0 });
            }
            assert!(g.events.iter().all(|e| !matches!(e, Event::Sight { .. })), "человека увидели, сравнивать нечего");
            m.tick(&mut g);
            all.push(m.orders.clone());
        }
        let mut d = Digest::default();
        m.know.digest(&mut d);
        (all, told(&View::new(&g), &m.know), d.value())
    };
    let (a, b) = (play([12.5, 40.0, 12.5]), play([1010.5, 40.0, 700.5]));
    assert!(a.0.iter().any(|o| !o.is_empty()), "разум ничего не приказал");
    assert_eq!(a.0, b.0, "приказы зависят от настоящего места человека");
    assert_eq!(a.1, b.1, "донесение зависит от настоящего места человека");
    assert_eq!(a.2, b.2, "карта знаний зависит от настоящего места человека");
}

#[test]
fn probability_never_outruns_a_human() {
    let (mut g, mut k) = empty();
    let at = [500, G + 1, 500];
    k.update(&View::new(&g), &[sight(at)], &[]);
    for t in 1..=60 {
        g.time = t as f32;
        k.update(&View::new(&g), &[], &[]);
        let f = &k.fields[0];
        let sum: f32 = f.out.iter().chain(&f.inn).sum();
        assert!((sum - 1.0).abs() < 1e-3, "вероятность не сходится: {sum}");
        let far = RUN * t as f32 * 1.42 + STEP as f32 * 2.0;
        for (i, p) in f.out.iter().enumerate() {
            assert!(*p == 0.0 || flat(center(i), mid(at)) <= far, "через {t} с человек не мог оказаться в {:?}", center(i));
        }
    }
    let near = k.within(&k.fields[0], mid(at), 60.0);
    assert!((0.05..0.999).contains(&near), "за минуту вероятность не растеклась или улетела: {near}");
}

/// U-03: река держит человека, на другой берег быстро только через мост.
#[test]
fn river_holds_the_probability() {
    let (mut g, mut k) = empty();
    let z = (g.c.bridges[0][2] + g.c.bridges[1][2]) / 2;
    let x = g.c.river_x(z);
    k.update(&View::new(&g), &[sight([x - 14, G + 1, z])], &[]);
    // До ближайшего моста 60 клеток: бегом больше десяти секунд. А сама река вплавь — пять.
    g.time = 10.0;
    k.update(&View::new(&g), &[], &[]);
    let over = |k: &Knowledge| k.fields[0].out.iter().enumerate().filter(|(i, _)| center(*i)[0] > (g.c.river_x(center(*i)[2] as i32) + 10) as f32).map(|(_, p)| p).sum::<f32>();
    assert!(over(&k) < 0.05, "за 10 с на другом берегу уже {}", over(&k));
}

#[test]
fn searched_house_is_empty_and_remembered() {
    let (mut g, mut k) = empty();
    let i = 40;
    let p = k.sites[i].mid();
    k.update(&View::new(&g), &[sight(cell(p))], &[]);
    let was = k.fields[0].inn[i];
    assert!(was > 0.5);
    let left = |n: usize| Task::Search { left: vec![0; n], total: 10 };
    g.horde.groups[0].place = Some(i);
    for (t, n) in [(1, 10), (2, 5), (3, 1)] {
        g.time = t as f32;
        g.horde.groups[0].task = left(n);
        k.update(&View::new(&g), &[], &[]);
    }
    assert!(k.fields[0].inn[i] < was * 0.5, "дом обыскан, а вероятность {} из {was}", k.fields[0].inn[i]);
    k.update(&View::new(&g), &[Event::Done { g: 0, what: String::new(), search: true, place: Some(i) }], &[]);
    assert_eq!(k.searched[i], Some(3.0));
}

/// Память старой партии не подошла: улей начинает заново и не застревает на прожитых часах.
#[test]
fn new_mind_joins_an_old_party() {
    let mut g = game(3, [12.5, 40.0, 12.5]);
    g.time = 200_000.0;
    let mut m = Mind::new(&g);
    let t = std::time::Instant::now();
    m.tick(&mut g);
    assert!(t.elapsed().as_secs_f32() < 2.0, "первая мысль заняла {:?}", t.elapsed());
}

/// U-10: дом, где видели человека, окружают и обыскивают, ближний мост закрывают.
#[test]
fn house_with_a_human_is_surrounded_and_searched() {
    let mut g = game(3, [12.5, 40.0, 12.5]);
    // Улей в полной силе: в первые сутки рядом с домом может не быть послушной стаи.
    g.day = 9;
    let mut m = Mind::new(&g);
    m.tick(&mut g);
    let house = m.know.sites.iter().position(|s| s.floors > 2 && s.r.x0 > 300 && s.r.z0 > 300).expect("дом в городе");
    let c = cell(m.know.sites[house].mid());
    // Стаи не снимают с дела сразу, поэтому весть приходит через полминуты.
    g.time += 30.0;
    g.events.push(sight(c));
    m.tick(&mut g);
    let has = |what: &str| m.orders.iter().any(|o| o.contains(&format!("{what} здание {}", house + 1)));
    assert!(has("окружить") && has("обыскать"), "{:?}", m.orders);
}

/// U-11: дважды шумели впустую — на третий шум улей не ломится в дом, а ждёт у соседних.
#[test]
fn hive_stops_falling_for_decoys() {
    let mut g = game(3, [12.5, 40.0, 12.5]);
    // Улей в полной силе: в первые сутки рядом с домом может не быть послушной стаи.
    g.day = 9;
    let mut m = Mind::new(&g);
    m.tick(&mut g);
    let house = m.know.sites.iter().position(|s| s.floors > 2 && s.r.x0 > 300 && s.r.z0 > 300).expect("дом в городе");
    let at = cell(m.know.sites[house].mid());
    let noise = || Event::Noise { what: "звон".into(), g: 0, at, near: true, quiet: false, err: 1.0 };
    let ring = format!("окружить здание {}", house + 1);
    for n in 0..3 {
        g.time += 100.0;
        g.events.push(noise());
        m.tick(&mut g);
        let rings = m.orders.iter().any(|o| o.contains(&ring));
        assert_eq!(m.know.habits.fooled(6), n == 2, "шум {n}");
        assert!(rings == (n < 2) || n == 1, "шум {n}: {:?}", m.orders);
        g.time += 5.0;
        g.events.push(Event::Done { g: 0, what: String::new(), search: true, place: Some(house) });
        m.tick(&mut g);
    }
    // Нашли у места шума — улей снова верит ушам.
    g.time += 100.0;
    g.events.push(noise());
    g.events.push(sight(at));
    m.tick(&mut g);
    assert_eq!(m.know.habits.empty, 2);
}

/// Из дома в дом ходят подвалами и по крышам, и улей об этих проходах знает.
#[test]
fn passages_join_neighbours() {
    let g = Game::new(3);
    let k = Knowledge::new(&g.c, &g.nav);
    let all: Vec<_> = k.links.iter().enumerate().flat_map(|(i, l)| l.iter().map(move |p| (i, p.0, p.1))).collect();
    println!("проходов {}, подвалами {}", all.len(), all.iter().filter(|p| p.2[1] < G).count());
    assert!(!all.is_empty());
    for (a, b, c) in all {
        assert!(a != b && k.sites[b].r.has(c[0], c[2]) && k.sites[a].gap(mid(c)) < 14.0, "проход из {a} в {b} у {c:?}");
    }
}

/// Тела говорят о том, что улей знает, и не повторяют одно и то же.
#[test]
fn hive_speaks_when_it_sees() {
    let mut g = game(3, [12.5, 40.0, 12.5]);
    let mut m = Mind::new(&g);
    m.tick(&mut g);
    assert!(m.voice.take().is_none(), "говорит, когда сказать нечего");
    let house = m.know.sites.iter().position(|s| s.floors > 2).expect("дом");
    let mut c = cell(m.know.sites[house].mid());
    c[1] += FLOOR;
    g.time += 30.0;
    g.events.push(sight(c));
    m.tick(&mut g);
    assert!(m.voice.take().is_some_and(|v| v.contains("втором")));
    g.time += 10.0;
    g.events.push(sight(c));
    m.tick(&mut g);
    assert!(m.voice.take().is_none(), "повторяется");
}

/// В тишине стая получает дело надолго: приказы не перебивают друг друга.
#[test]
fn packs_are_not_thrown_back_and_forth() {
    // В одном городе приказов может быть вдвое меньше, чем в соседнем, поэтому судят по среднему.
    let all: Vec<(f32, i32)> = std::thread::scope(|s| (1..=6).map(|seed| s.spawn(move || orders_of(seed))).collect::<Vec<_>>().into_iter().map(|j| j.join().expect("партия прошла")).collect());
    println!("приказов стае за 4 минуты, в среднем и больше всего: {all:?}");
    let mean = all.iter().map(|a| a.0).sum::<f32>() / all.len() as f32;
    assert!(mean > 0.45, "стаи стоят без дела: {all:?}");
    assert!(all.iter().all(|a| a.1 <= 6 && a.0 < 3.5), "стаи мечутся: {all:?}");
}
/// Сколько приказов за четыре минуты тишины получает стая в среднем и сколько самая занятая.
fn orders_of(seed: u64) -> (f32, i32) {
    let mut g = game(seed, [12.5, 40.0, 12.5]);
    let mut m = Mind::new(&g);
    let mut count = vec![0; 200];
    let mut shown = m.turns;
    for _ in 0..30 * 240 {
        g.players[0].p = [12.5, 40.0, 12.5];
        g.step(DT, &[]);
        m.tick(&mut g);
        if m.turns != shown {
            shown = m.turns;
            for o in &m.orders {
                let k: usize = o.split(' ').nth(1).and_then(|n| n.parse().ok()).expect("номер стаи");
                count[k] += 1;
            }
        }
    }
    let worst = count.iter().max().copied().unwrap_or(0);
    // В начале партии разум командует только частью стай.
    let mean = count.iter().sum::<i32>() as f32 / (g.horde.groups.len() as f32 * g.rules.horde.minds[0]);
    (mean, worst)
}

/// P-04: после загрузки улей помнит то же и решает так же, шаг в шаг.
#[test]
fn saved_mind_goes_on_the_same() {
    let mut a = play::Play::new(10, sim::Aim::Hold);
    a.mind = Some(Mind::new(&a.g));
    let play = |a: &mut play::Play, till: f32| {
        while a.g.time < till {
            a.step();
            assert!(a.g.end.is_none(), "партия кончилась раньше сохранения");
        }
    };
    play(&mut a, 50.0);
    // Посреди погони: восемь ближайших тел бросаются на человека.
    let p = a.g.players[0].p;
    a.g.horde.bodies.sort_by(|x, y| dist(x.p, p).total_cmp(&dist(y.p, p)));
    for b in &mut a.g.horde.bodies[..8] {
        (b.mode, b.target) = (Mode::Chase, Some(0));
    }
    a.g.players[0].hp = 1000.0;
    play(&mut a, 53.0);
    assert!(a.g.horde.bodies.iter().any(|b| b.mode != Mode::Duty));
    let block = a.mind.as_ref().map(Mind::store).expect("разум есть");
    println!("память улья {} КБ, {:.0}-я секунда", block.len() / 1024, a.g.time);
    let blocks = save::Blocks::from([("hive".to_string(), block)]);
    let file = save::pack(&a.g, &save::Meta::new(&a.g, "проверка", 0), &blocks).expect("записано");
    let (mut g, _, blocks) = save::unpack(&file, Rules::standard()).expect("прочитано");
    let mut m = Mind::restore(&g, None, &blocks["hive"]).expect("память подходит");
    let mut b = a.mind.take().expect("разум есть");
    let map = |m: &Mind| {
        let mut d = Digest::default();
        m.know.digest(&mut d);
        d.value()
    };
    let bodies = |g: &Game| {
        let mut d = Digest::default();
        g.horde.digest(&mut d);
        d.value()
    };
    for n in 0..30 * 60 {
        let i = [Input { go: [0.0, 1.0], yaw: n as f32 * 0.01, run: n % 200 < 100, ..Input::default() }];
        a.g.step(DT, &i);
        b.tick(&mut a.g);
        g.step(DT, &i);
        m.tick(&mut g);
        assert_eq!((bodies(&a.g), &b.orders, map(&b)), (bodies(&g), &m.orders, map(&m)), "разошлись через {n} шагов");
    }
    let whole = |g: &Game, m: &Mind| save::pack(g, &save::Meta::new(g, "", 0), &save::Blocks::from([("hive".to_string(), m.store())])).expect("записано");
    assert!(whole(&a.g, &b) == whole(&g, &m), "партии одинаковы, а сохранения разные");
    assert!(Mind::restore(&g, None, &[1, 2, 3]).is_err());
    assert!(Mind::restore(&Game::new(11), None, &blocks["hive"]).is_err(), "память от другого города");
}

/// Осада: человека видели в доме — стаи окружают его и соседний, куда ведёт подвал или крыша, и ищут внутри. Через две с половиной минуты у каждого выхода кто-то побывал,
/// в том числе у спуска в подвал и у пожарной лестницы.
#[test]
fn siege_closes_every_way_out() {
    for seed in [2, 3, 5, 7] {
        let mut g = game(seed, [12.5, 40.0, 12.5]);
        // Улей в полной силе: командует всеми стаями.
        g.day = 9;
        let mut m = Mind::new(&g);
        let near = |i: usize| g.horde.bodies.iter().filter(|b| m.know.sites[i].gap(b.p) < 90.0).count();
        let house = (0..m.know.sites.len()).filter(|&i| m.know.sites[i].floors > 1 && !m.know.links[i].is_empty()).max_by_key(|&i| (near(i), i)).expect("дом с проходом к соседу");
        let edge = ways(&g.c, &g.nav, m.know.sites[house].r);
        let at = cell(m.know.sites[house].mid());
        let (mut orders, mut held) = (std::collections::BTreeSet::new(), vec![false; edge.len()]);
        for n in 0..30 * 150 {
            // Из окна его видят снова и снова.
            if n % 600 == 0 {
                g.events.push(sight([at[0], G + 1, at[2]]));
            }
            g.players[0].p = [12.5, 40.0, 12.5];
            g.step(DT, &[]);
            m.tick(&mut g);
            orders.extend(m.orders.iter().cloned());
            for (e, h) in edge.iter().zip(&mut held) {
                *h |= g.horde.bodies.iter().any(|b| b.alive() && dist(b.p, mid(g.nav.cells[e.post as usize])) < 5.0);
            }
        }
        let has = |what: &str, i: usize| orders.iter().any(|o| o.contains(&format!("{what} здание {}", i + 1)));
        // Ловушка тоже держит дом, только один выход у неё свободен нарочно.
        let trap = has("запереть со щелью", house);
        assert!((has("окружить", house) || trap) && has("обыскать", house), "сид {seed}, дом {}: {orders:?}", house + 1);
        assert!(m.know.links[house].iter().any(|l| has("окружить", l.0)), "сид {seed}, дом {}: соседа не закрыли, {orders:?}", house + 1);
        assert!(held.iter().filter(|h| !**h).count() <= usize::from(trap), "сид {seed}, дом {}: выходы {edge:?}, закрыты {held:?}", house + 1);
    }
}

/// Стаи у осаждённого дома не сбиваются в кучу: тела стоят порознь и с разных сторон.
#[test]
fn packs_do_not_clump_at_a_house() {
    let (mut all, mut stacked) = (0, 0);
    for seed in [2, 5, 7, 12] {
        let mut g = game(seed, [12.5, 40.0, 12.5]);
        g.day = 9;
        // Человек убран на край карты, чтобы не мешал, а тела у дома ходят так, как их видел бы игрок рядом.
        g.rules.horde.away = f32::INFINITY;
        let mut m = Mind::new(&g);
        let near = |i: usize| g.horde.bodies.iter().filter(|b| m.know.sites[i].gap(b.p) < 90.0).count();
        let house = (0..m.know.sites.len()).filter(|&i| m.know.sites[i].floors > 1).max_by_key(|&i| (near(i), i)).expect("жилой дом");
        let (at, r) = (m.know.sites[house].mid(), m.know.sites[house].r);
        let mut sides = [0; 4];
        for n in 0..30 * 150 {
            if n % 600 == 0 {
                g.events.push(sight([at[0] as i32, G + 1, at[2] as i32]));
            }
            g.players[0].p = [12.5, 40.0, 12.5];
            g.step(DT, &[]);
            m.tick(&mut g);
            // Сначала сходятся, смотрим на вставших.
            if n < 30 * 90 || n % 150 != 0 {
                continue;
            }
            // Быстрые обгоняют раненых, на миг оказываясь рядом: куча — это те, кто стоит.
            let on: Vec<V3> = g.horde.bodies.iter().filter(|b| b.alive() && b.speed == 0.0 && m.know.sites[house].gap(b.p) < 12.0).map(|b| b.p).collect();
            all += on.len();
            stacked += on.iter().enumerate().filter(|(a, p)| on.iter().enumerate().any(|(b, q)| *a != b && dist(**p, *q) < 0.45)).count();
            for p in &on {
                for (s, out) in [p[0] < r.x0 as f32, p[0] > r.x1 as f32, p[2] < r.z0 as f32, p[2] > r.z1 as f32].into_iter().enumerate() {
                    sides[s] += usize::from(out);
                }
            }
        }
        println!("сид {seed}, дом {}: с четырёх сторон {sides:?}, у дома {all}, друг в друге {stacked}", house + 1);
        // У больницы выходы только с двух сторон: там достаточно закрыть их, стену без дверей не сторожат.
        let mut exits = [false; 4];
        for p in ways(&g.c, &g.nav, r).iter().map(|e| g.nav.cells[e.post as usize]) {
            for (s, out) in [p[0] < r.x0, p[0] > r.x1, p[2] < r.z0, p[2] > r.z1].into_iter().enumerate() {
                exits[s] |= out;
            }
        }
        let closed = exits.contains(&true) && (0..4).all(|s| !exits[s] || sides[s] > 0);
        assert!(closed || sides.iter().filter(|s| **s > 0).count() >= 3, "сид {seed}: дом {} обступили не со всех сторон: {sides:?}", house + 1);
    }
    assert!(all > 200 && stacked * 50 < all, "тела стоят друг в друге: {stacked} из {all}");
}

/// Дом, где есть напротив чего спрятаться и с какой стороны войти.
fn house_of(m: &Mind) -> usize {
    m.know.sites.iter().position(|s| (3..8).contains(&s.floors) && s.r.x0 > 300 && s.r.z0 > 300).expect("дом в городе")
}
/// Партия в этот день и всё, что улей приказал и задумал за secs секунд после того, как человека видели в точке at. Настоящий человек далеко.
fn after(seed: u64, day: u32, secs: usize, at: impl Fn(&Mind) -> Cell) -> (Vec<String>, std::collections::BTreeSet<&'static str>, Vec<String>) {
    let mut g = game(seed, [12.5, 40.0, 12.5]);
    let mut m = Mind::new(&g);
    (g.day, g.time) = (day, 30.0);
    let at = at(&m);
    g.events.push(sight(at));
    let (mut orders, mut plans, mut words) = (vec![], std::collections::BTreeSet::new(), vec![]);
    for _ in 0..secs * 30 {
        g.players[0].p = [12.5, 40.0, 12.5];
        (g.players[0].hp, g.players[0].health, g.day) = (1000.0, Health::default(), day);
        g.step(DT, &[]);
        m.tick(&mut g);
        orders.append(&mut m.orders);
        plans.extend(m.builtin.plans().map(|p| p.0.name()));
        words.extend(m.voice.take());
    }
    (orders, plans, words)
}

/// P-01: тел столько же, а приёмы прибавляются: в первый день улей просто входит, со второго окружает, с третьего гонит дальше, когда дом пуст.
#[test]
fn hive_learns_day_by_day() {
    let play = |day| after(3, day, 200, |m| cell(m.know.sites[house_of(m)].mid()));
    let house = house_of(&Mind::new(&Game::new(3))) + 1;
    let has = |o: &[String], what: &str| o.iter().any(|o| o.contains(&format!("{what} здание {house}")));
    let (one, plans, _) = play(1);
    assert!(!has(&one, "окружить") && plans.is_empty(), "первый день: {one:?}, {plans:?}");
    let (two, plans, _) = play(2);
    assert!(has(&two, "окружить") && plans.iter().all(|p| ["штурм", "измор"].contains(p)) && !plans.is_empty(), "второй день: {two:?}, {plans:?}");
    assert!(two.iter().all(|o| !o.contains("мост") || !o.contains("окружить")));
}

/// Облава: одни обыскивают дома с одной стороны, другие ждут впереди, и об этом говорят вслух.
#[test]
fn drive_has_beaters_and_an_ambush() {
    let mut found = false;
    for seed in [2, 3, 5, 7] {
        let (orders, plans, words) = after(seed, 3, 240, |m| {
            let c = m.know.sites[house_of(m)].mid();
            let r = m.know.sites[house_of(m)].r;
            [c[0] as i32, G + 1, r.z1 + 5]
        });
        if plans.contains("облава") {
            assert!(orders.iter().any(|o| o.contains("засада")) && orders.iter().any(|o| o.contains("обыскать")), "{orders:?}");
            found |= words.iter().any(|w| ["север", "юг", "восток", "запад"].iter().any(|s| w.contains(s)));
        }
    }
    assert!(found, "ни одной облавы со словами о том, куда гонят");
}

/// Ловушка: один выход свободен, рядом с ним никто не стоит, а засада от двери не видна. Остальные выходы закрыты.
#[test]
fn trap_leaves_one_way_out() {
    let mut seen = 0;
    for seed in [2, 3, 5] {
        let mut game = game(seed, [12.5, 40.0, 12.5]);
        let pack = game.horde.groups.iter().position(|o| !o.lair).expect("стая есть");
        for p in (0..game.c.places.len()).step_by(9) {
            let exits = ways(&game.c, &game.nav, game.c.places[p].r);
            if exits.len() < 2 || command(&mut game, &hive::Order::new(pack, hive::Act::Trap, (p + 1).to_string())).is_err() {
                continue;
            }
            let Task::Trap { hide } = game.horde.groups[pack].task.clone() else { panic!("приказ понят иначе") };
            seen += 1;
            let spots = &game.horde.groups[pack].spots;
            let at = |n: u32| mid(game.nav.cells[n as usize]);
            let free: Vec<&Exit> = exits.iter().filter(|e| spots.iter().all(|&s| dist(at(s), mid(e.at)) > 8.0)).collect();
            assert!(!free.is_empty(), "сид {seed}, здание {}: свободного выхода нет", p + 1);
            assert!(free.iter().any(|e| hide.iter().all(|&s| !game.c.w.sees([mid(e.at)[0], e.at[1] as f32 + 1.6, mid(e.at)[2]], [at(s)[0], at(s)[1] + 1.0, at(s)[2]]))), "сид {seed}, здание {}: засаду видно от двери", p + 1);
            if seen % 4 == 0 {
                break;
            }
        }
    }
    println!("ловушек {seen}");
    assert!(seen >= 5);
}

/// Человек трижды возвращался в один дом: на пятый день улей приходит туда ночью сам, без новой вести.
#[test]
fn hive_comes_to_the_den_at_night() {
    let mut g = game(3, [12.5, 40.0, 12.5]);
    let mut m = Mind::new(&g);
    let house = house_of(&m);
    let at = cell(m.know.sites[house].mid());
    for n in 0..3 {
        g.time = 100.0 + n as f32 * 300.0;
        g.events.push(sight(at));
        m.tick(&mut g);
    }
    assert_eq!(m.know.habits.den(g.time), Some(house));
    assert!(m.know.habits.text().contains(&format!("здание {}", house + 1)));
    (g.time, g.clock) = (g.time + 400.0, 1.0);
    let raid = |day: u32, g: &mut Game, m: &mut Mind| {
        let mut all = vec![];
        for _ in 0..30 * 300 {
            g.players[0].p = [12.5, 40.0, 12.5];
            (g.day, g.clock) = (day, 1.0);
            g.step(DT, &[]);
            m.tick(g);
            all.append(&mut m.orders);
        }
        all
    };
    let early = raid(4, &mut g, &mut m);
    assert!(!m.builtin.plans().any(|p| p.0 == skill::Ploy::Den), "на четвёртый день ещё не умеет: {early:?}");
    let late = raid(5, &mut g, &mut m);
    let has = |what: &str| late.iter().any(|o| o.contains(&format!("{what} здание {}", house + 1)));
    assert!(has("окружить") && has("обыскать"), "к убежищу не пришли: {late:?}");
}
