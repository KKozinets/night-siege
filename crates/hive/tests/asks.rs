//! Вопросы модели о городе (U-09): в ответах только то, что улей узнал сам (U-02), и ответы верны.
use hive::*;
use horde::{Event, Task};
use serde_json::json;
use sim::*;
use std::time::Instant;
use world::*;

const DT: f32 = 1.0 / 30.0;

fn game(seed: u64, at: V3) -> Game {
    let mut g = Game::new(seed);
    g.players[0].p = at;
    g
}
fn ask(d: &Desk, tool: &str, args: serde_json::Value) -> String {
    d.answer(tool, &args).unwrap_or_else(|e| panic!("{tool} {args}: {e}"))
}
fn sight(at: Cell) -> Event {
    Event::Sight { who: 0, g: 0, at, slime: false, gun: false }
}
/// Всё, что модель может узнать вопросами: каждый квадрат, каждое здание, дороги между мостами, стаями и домами.
fn everything(d: &Desk, houses: usize, bridges: usize) -> Vec<String> {
    let squares = (0..64).map(|q| ask(d, "houses", json!({ "square": square(q % 8 * SQ, q / 8 * SQ) })));
    let each = (1..=houses).map(|n| ask(d, "house", json!({ "number": n })));
    let ends: Vec<String> = (1..=bridges).map(|b| format!("M{b}")).chain((1..=houses).step_by(97).map(|n| n.to_string())).chain(["P1".into(), "C4".into()]).collect();
    let roads = ends.windows(2).map(|w| d.answer("route", &json!({ "from": w[0], "to": w[1] })).unwrap_or_else(|e| e));
    squares.chain(each).chain(roads).collect()
}

/// U-02: люди в разных концах города, один заколотил дверь и выбил окно в своём доме. Тела ничего не видели — ответы на любые вопросы одинаковы.
#[test]
fn answers_do_not_give_the_human_away() {
    let c = game(4, [12.5, 60.0, 12.5]).c;
    let home = |x: i32| c.places.iter().position(|p| p.floors > 1 && (p.r.x0 - x).abs() < 60 && (300..600).contains(&p.r.z0)).expect("дом");
    let homes = [home(260), home(740)];
    let mid = |home: usize| { let r = c.places[home].r; [(r.x0 + r.x1) as f32 / 2.0, 60.0, (r.z0 + r.z1) as f32 / 2.0] };
    let play = |home: usize, trace: bool| {
        let mut g = game(4, [0.0; 3]);
        // Человека над крышей видно и с улицы, поэтому у обоих домов в обеих партиях никого нет.
        g.horde.bodies.retain(|b| homes.iter().all(|h| math::hypot(b.p[0] - mid(*h)[0], b.p[2] - mid(*h)[2]) > 90.0));
        // Человек над крышей своего дома: оттуда его не видно и не слышно.
        let r = g.c.places[home].r;
        let at = mid(home);
        g.players[0].p = at;
        // Вдали от человека тела ходят крупными шагами и оказываются на долю клетки в стороне. Здесь сравнивается разум, поэтому шаг у всех один.
        g.rules.horde.away = f32::INFINITY;
        let mut m = Mind::new(&g);
        for n in 0..900 {
            g.players[0].p = at;
            g.step(DT, &[]);
            if n == 300 {
                g.events.push(Event::Noise { what: "звон".into(), g: 0, at: [500, G + 1, 400], near: false, quiet: false, err: 5.0 });
            }
            assert!(g.events.iter().all(|e| !matches!(e, Event::Sight { .. } | Event::Trace { .. })), "человека заметили, сравнивать нечего");
            m.tick(&mut g);
        }
        // Дом меняется в самом конце: иначе тела сами наткнутся на доски, и это уже честная весть.
        let exits = |g: &Game| ways(&g.c, &g.nav, r).iter().map(|e| (e.what, e.at)).collect::<Vec<_>>();
        let was = exits(&g);
        if trace {
            let door = ways(&g.c, &g.nav, r)[0].at;
            g.c.w.set(door, B::Boards);
            let glass = (r.x0 - 1..=r.x1 + 1).flat_map(|x| (r.z0 - 1..=r.z1 + 1).flat_map(move |z| (G + 1..G + 4).map(move |y| [x, y, z]))).find(|c| g.c.w.get(*c) == B::Glass).expect("окно на первом этаже");
            g.c.w.set(glass, B::Air);
            let new = g.nav.open(&g.c.w, glass).len();
            g.links.extend(std::iter::repeat_n(FAR, new));
        }
        assert_eq!(was != exits(&g), trace, "заколоченная дверь не изменила дом, проверять нечего");
        everything(&m.desk(&g), g.c.places.len(), g.c.bridges.len())
    };
    let (a, b) = (play(homes[0], true), play(homes[1], false));
    for (a, b) in a.iter().zip(&b) {
        assert_eq!(a, b, "ответ зависит от настоящего места человека");
    }
    assert!(a.len() == b.len() && a.len() > 64 + c.places.len());
    let long = a.iter().map(|s| s.chars().count()).max().unwrap_or(0);
    println!("ответов {}, самый длинный {long} знаков\n{}\n{}\n{}", a.len(), a[27], a[64 + 111], a[64 + c.places.len() + 1]);
    assert!(long < 3500);
}

/// Человека видели, он ушёл невидимым: в ответе остаётся старое место.
#[test]
fn house_answer_tells_what_bodies_told() {
    let mut g = game(3, [12.5, 60.0, 12.5]);
    let mut m = Mind::new(&g);
    m.tick(&mut g);
    let house = m.know.sites.iter().position(|s| s.floors > 2 && s.r.x0 > 300 && s.r.z0 > 300).expect("дом в городе");
    let mut at = cell(m.know.sites[house].mid());
    at[1] += FLOOR;
    let about = |m: &mut Mind, g: &Game| ask(&m.desk(g), "house", json!({ "number": house + 1 }));
    let was = about(&mut m, &g);
    assert!(was.contains("Ещё не обыскивали") && was.contains("Выходы по плану города: ") && !was.contains("Видели"), "{was}");
    g.events.push(sight(at));
    g.events.push(Event::Trace { g: 0, at, what: "вскрытый ящик".into() });
    m.tick(&mut g);
    let now = about(&mut m, &g);
    assert!(now.contains("Видим здесь человека сейчас, этаж 2") && now.contains("вскрытый ящик, этаж 2"), "{now}");
    g.time += 40.0;
    g.events.push(Event::Done { g: 0, what: String::new(), search: true, place: Some(house) });
    m.tick(&mut g);
    let later = about(&mut m, &g);
    assert!(later.contains("Видели здесь человека 40 с назад, этаж 2") && later.contains("Обыскали 0 с назад"), "{later}");
    println!("{later}");
}

/// Непонятный вопрос не роняет разговор: модель читает, что не так.
#[test]
fn wrong_questions_get_a_reason() {
    let mut g = game(3, [12.5, 60.0, 12.5]);
    let mut m = Mind::new(&g);
    m.tick(&mut g);
    let d = m.desk(&g);
    for (tool, args, why) in [
        ("houses", json!({ "square": "Z9" }), "не понят"),
        ("houses", json!({ "square": "M1" }), "не понят"),
        ("houses", json!({}), "не понят"),
        ("house", json!({ "number": 0 }), "нет"),
        ("house", json!({ "number": 99999 }), "нет"),
        ("house", json!({ "number": "аптека" }), "нет"),
        ("house", json!([1, 2]), "нет"),
        ("route", json!({ "from": "P999", "to": "C4" }), "стаи"),
        ("route", json!({ "from": "M1", "to": "M99" }), "моста нет"),
        ("route", json!({ "from": "M1", "to": "5000,1" }), "за краем"),
        ("players", json!({}), "такого вопроса нет"),
    ] {
        let e = d.answer(tool, &args).expect_err("должен быть отказ");
        assert!(e.contains(why), "{tool} {args}: {e}");
    }
    // Число строкой, маленькая и русская буква — не ошибка.
    assert!(d.answer("house", &json!({ "number": "12" })).is_ok());
    assert!(d.answer("houses", &json!({ "square": "с4" })).is_ok_and(|a| a.starts_with("Квадрат C4")));
}

/// Обещанное время дороги сходится с тем, за сколько стая доходит на самом деле.
#[test]
fn route_time_is_true() {
    let (mut told, mut all, mut good) = (vec![], 0, 0);
    for seed in [3, 5] {
        let mut g = game(seed, [12.5, 60.0, 12.5]);
        let mut m = Mind::new(&g);
        m.tick(&mut g);
        let packs = View::new(&g).packs();
        for (i, p) in packs.iter().filter(|p| !g.horde.groups[p.g].lair).step_by(6).take(5).enumerate() {
            let goal = g.c.places.iter().map(|h| [(h.r.x0 + h.r.x1) / 2, G + 1, h.r.z1 + 4]).filter(|c| (120.0..260.0).contains(&flat(mid(*c), p.at))).nth(i * 3).expect("дом неподалёку");
            let place = format!("{},{}", goal[0], goal[2]);
            let Ok(road) = m.desk(&g).answer("route", &json!({ "from": format!("P{}", p.g + 1), "to": place })) else { continue };
            let secs: f32 = road.split("примерно за ").nth(1).and_then(|s| s.split(' ').next()).and_then(|s| s.parse().ok()).expect("время в ответе");
            let Some(n) = g.nav.snap(goal).filter(|&n| g.main(n)) else { continue };
            told.push((seed, p.g, n, secs, road));
        }
        for t in told.iter().filter(|t| t.0 == seed) {
            g.horde.order(&mut g.rng, t.1, Task::Go, String::new(), horde::around(&g.nav, t.2, 24, 3), None);
        }
        let start = g.time;
        let mut came = std::collections::BTreeMap::new();
        while g.time - start < 400.0 {
            g.players[0].p = [12.5, 60.0, 12.5];
            g.step(DT, &[]);
            for t in told.iter().filter(|t| t.0 == seed) {
                let at = mid(g.nav.cells[t.2 as usize]);
                if g.horde.bodies.iter().any(|b| b.group == t.1 && b.alive() && dist(b.p, at) < 8.0) {
                    came.entry(t.1).or_insert(g.time - start);
                }
            }
        }
        for t in told.iter().filter(|t| t.0 == seed) {
            let real = came.get(&t.1).copied().unwrap_or(f32::INFINITY);
            println!("сид {seed}, обещано {} с, дошли за {real:.0}. {}", t.3, t.4);
            all += 1;
            good += (0.7..1.35).contains(&(real / t.3)) as usize;
        }
    }
    // Стая иногда собирается с разных концов квартала и приходит позже.
    assert!(all >= 6 && good * 4 >= all * 3, "время сошлось у {good} стай из {all}");
}

/// Снимок для ответов делается в кадре игры, поэтому он дешёвый; план города считается в потоке модели.
#[test]
fn desk_is_cheap_for_the_frame() {
    let mut g = game(3, [12.5, 60.0, 12.5]);
    let mut m = Mind::new(&g);
    m.tick(&mut g);
    let t = Instant::now();
    let d = m.desk(&g);
    let first = t.elapsed();
    let t = Instant::now();
    let n = 50;
    for _ in 0..n {
        std::hint::black_box(m.desk(&g));
    }
    let each = t.elapsed() / n;
    let t = Instant::now();
    ask(&d, "house", json!({ "number": 1 }));
    let plan = t.elapsed();
    let t = Instant::now();
    ask(&d, "route", json!({ "from": "M1", "to": "B2" }));
    println!("первый снимок {first:?}, следующие {each:?}, план города {plan:?}, дорога {:?}", t.elapsed());
    assert!(each.as_micros() < 2000, "снимок тормозит кадр: {each:?}");
}
