//! Последняя осада: мотор завели — стаи сходятся и встают вокруг самолёта, идут к нему волнами, а перед взлётом бросаются все.
use hive::*;
use sim::{Game, Health};
use std::time::{Duration, Instant};
use world::*;

const DT: f32 = 1.0 / 30.0;

struct Siege {
    /// Сколько тел не дальше 25 и не дальше 75 клеток от самолёта по десятым прогрева, самое большое за каждую.
    near: [[usize; 2]; 10],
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
    let mut s = Siege { near: [[0; 2]; 10], sent: 0, orders: vec![], words: vec![], mind: Duration::ZERO, sides: [false; 4] };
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
        if n % 30 == 0 {
            let far = |d: f32| g.horde.bodies.iter().filter(|b| b.alive() && !b.asleep && flat(b.p, at) < d).count();
            let t = &mut s.near[(n - 1) * 10 / steps];
            *t = [t[0].max(far(25.0)), t[1].max(far(75.0))];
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
fn the_mass_gathers_in_sight_strikes_in_waves_and_charges_at_the_end() {
    let all: Vec<(u32, Siege)> = std::thread::scope(|s| {
        let jobs: Vec<_> = [1, 3, 6].map(|day| s.spawn(move || (day, siege(3, day, day > 3)))).into_iter().collect();
        jobs.into_iter().map(|j| j.join().expect("осада прошла")).collect()
    });
    for (day, s) in &all {
        println!("день {day}: у самолёта и вокруг {:?}, приказов {}, худшая мысль {:?}, стороны {:?}; {:?}", s.near, s.orders.len(), s.mind, s.sides, s.words);
        assert!(s.orders.iter().any(|o| o.contains("засада")), "день {day}: никто не собирался вокруг");
        // К концу вокруг стоит толпа, а у самолёта до последнего броска только волны.
        assert!(s.near[8][1] >= 40, "день {day}: собрались {:?}", s.near);
        assert!(s.near[4][0] * 2 < s.near[8][1], "день {day}: бросились не волной: {:?}", s.near);
        assert!(s.near[9][0] >= 25, "день {day}: последнего броска нет: {:?}", s.near);
        assert!(!s.words.is_empty());
    }
    let sides = |s: &Siege| s.sides.iter().filter(|s| **s).count();
    assert!(sides(&all[2].1) >= 3, "на шестой день идут не со всех сторон");
}
