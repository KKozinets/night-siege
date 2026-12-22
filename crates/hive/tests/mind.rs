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
    g.time = 14.0;
    k.update(&View::new(&g), &[], &[]);
    let over = |k: &Knowledge| k.fields[0].out.iter().enumerate().filter(|(i, _)| center(*i)[0] > (g.c.river_x(center(*i)[2] as i32) + 10) as f32).map(|(_, p)| p).sum::<f32>();
    assert!(over(&k) < 0.05, "за 14 с на другом берегу уже {}", over(&k));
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

/// U-10: дом, где видели человека, окружают и обыскивают, ближний мост закрывают.
#[test]
fn house_with_a_human_is_surrounded_and_searched() {
    let mut g = game(3, [12.5, 40.0, 12.5]);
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

/// В тишине стая получает дело надолго: приказы не перебивают друг друга.
#[test]
fn packs_are_not_thrown_back_and_forth() {
    let mut g = game(5, [12.5, 40.0, 12.5]);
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
    let mean = count.iter().sum::<i32>() as f32 / g.horde.groups.len() as f32;
    println!("приказов стае за 4 минуты: в среднем {mean}, больше всего {worst}");
    assert!(mean > 0.9, "стаи стоят без дела");
    assert!(worst <= 6 && mean < 3.5, "стаи мечутся: в среднем {mean}, худшая {worst}");
}
