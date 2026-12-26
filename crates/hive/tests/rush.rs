//! Последняя осада: мотор завели — улей без сценария бросает к самолёту всех, а как они идут, решает день.
use hive::*;
use sim::{Game, Health};
use std::time::{Duration, Instant};
use world::*;

const DT: f32 = 1.0 / 30.0;

struct Siege {
    /// Сколько тел не дальше 25 клеток от самолёта в конце каждой минуты.
    near: Vec<usize>,
    sent: usize,
    orders: Vec<String>,
    words: Vec<String>,
    mind: Duration,
    /// Стороны, с которых были у самолёта на расстоянии 25–50 клеток.
    sides: [bool; 4],
}

fn siege(seed: u64, day: u32, lamps: bool) -> Siege {
    let mut g = Game::new(seed);
    let mut m = Mind::new(&g);
    let at = mid(g.c.field.stand);
    g.day = day;
    g.story.motor = true;
    let mut s = Siege { near: vec![], sent: 0, orders: vec![], words: vec![], mind: Duration::ZERO, sides: [false; 4] };
    let steps = (g.rules.story.motor.warm / DT) as usize;
    for n in 1..=steps {
        // Человека никто не видит, а мотор не глохнет: смотрим только на то, как идёт улей.
        g.players[0].p = [12.5, 40.0, 12.5];
        (g.players[0].hp, g.players[0].health, g.day) = (1000.0, Health::default(), day);
        (g.story.motor, g.story.choke, g.story.warm) = (true, 0.0, n as f32 / steps as f32);
        g.story.lamps = if lamps && n < steps / 3 { 100.0 } else { 0.0 };
        g.step(DT, &[]);
        let t = Instant::now();
        m.tick(&mut g);
        s.mind = s.mind.max(t.elapsed());
        s.orders.append(&mut m.orders);
        s.words.extend(m.voice.take());
        if n % 300 == 0 {
            for b in g.horde.bodies.iter().filter(|b| b.alive() && (25.0..50.0).contains(&flat(b.p, at))) {
                let d = [b.p[0] - at[0], b.p[2] - at[2]];
                s.sides[if d[0].abs() > d[1].abs() { usize::from(d[0] > 0.0) } else { 2 + usize::from(d[1] > 0.0) }] = true;
            }
        }
        if n % 1800 == 0 {
            s.near.push(g.horde.bodies.iter().filter(|b| b.alive() && flat(b.p, at) < 25.0).count());
        }
    }
    s.sent = m.thought.len();
    // Мотор замолчал: минуту идут на прежний звук, потом снова охотятся.
    g.story.motor = false;
    for _ in 0..30 * 75 {
        g.players[0].p = [12.5, 40.0, 12.5];
        (g.story.motor, g.players[0].hp) = (false, 1000.0);
        g.step(DT, &[]);
        m.tick(&mut g);
    }
    assert!(!m.thought.contains("мотор") && !m.thought.contains("самолёт"), "мотор молчит, а улей всё ещё там: {}", m.thought);
    s
}

#[test]
fn everyone_comes_to_the_plane_and_the_day_decides_how() {
    let all: Vec<(u32, Siege)> = std::thread::scope(|s| {
        let jobs: Vec<_> = [1, 3, 6].map(|day| s.spawn(move || (day, siege(3, day, day > 3)))).into_iter().collect();
        jobs.into_iter().map(|j| j.join().expect("осада прошла")).collect()
    });
    for (day, s) in &all {
        println!("день {day}: у самолёта по минутам {:?}, приказов {}, худшая мысль {:?}, стороны {:?}; {:?}", s.near, s.orders.len(), s.mind, s.sides, s.words);
        // Никого не убивают, поэтому держится столько, сколько ведёт улей: стая приходит целиком, отсюда запас.
        let mob = sim::Rules::standard().story.motor.mob(*day, 1);
        // Кто умеет собираться, вторую минуту ещё ждёт отставших в темноте: приступ смотрят с третьей.
        let from = if s.orders.iter().any(|o| o.contains("засада")) { 2 } else { 1 };
        assert!(s.near[from..].iter().all(|n| (mob / 2..=mob * 2).contains(n)), "день {day}: к самолёту дошли {:?}, а должно быть около {mob}", s.near);
        assert!(!s.words.is_empty());
    }
    let waits = |s: &Siege| s.orders.iter().any(|o| o.contains("засада"));
    assert!(!waits(&all[0].1), "в первый день ещё не умеют собираться");
    assert!(waits(&all[1].1) && waits(&all[2].1));
    assert!(all[2].1.sides.iter().filter(|s| **s).count() >= 3, "на шестой день идут не со всех сторон");
}
