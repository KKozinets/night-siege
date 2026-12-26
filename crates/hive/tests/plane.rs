//! Самолёт заведён: улей держит у него постоянный напор, с каждым днём сильнее.
use hive::Mind;
use sim::*;

const DT: f32 = 0.05;

/// Сколько тел у самолёта через 60, 120, 180, 240 секунд и через сколько мотор захлебнулся бы.
fn siege(day: u32) -> Vec<usize> {
    let mut g = Game::new(5);
    g.day = day;
    let mut m = Mind::new(&g);
    g.story.fitted = g.rules.story.needs.iter().map(|n| n.1).collect();
    g.story.cleared.iter_mut().for_each(|c| *c = true);
    g.rules.story.motor.jam = 10_000;
    g.story.motor = true;
    let at = g.c.field.stand;
    g.events.push(Event::Motor { at, on: true });
    let mut out = vec![];
    for s in 1..=4800 {
        // Человек дома, его не замечают: смотрим только на улей.
        (g.players[0].hp, g.players[0].slime) = (100.0, 60.0);
        m.tick(&mut g);
        g.step(DT, &[]);
        g.fx.clear();
        if s % 1200 == 0 {
            out.push(g.horde.bodies.iter().filter(|b| b.alive() && g.to_plane(b.p) < 25.0).count());
        }
    }
    out
}

#[test]
fn steady_crowd_comes_to_the_motor() {
    let days: Vec<Vec<usize>> = std::thread::scope(|s| [1, 3, 6].map(|d| s.spawn(move || siege(d))).into_iter().map(|j| j.join().unwrap()).collect());
    println!("у самолёта через 60, 120, 180 и 240 с в 1-й, 3-й и 6-й день: {days:?}");
    // Меньше — осады нет, намного больше — её не отбить: стая приходит целиком, поэтому запас вдвое.
    let m = Rules::standard().story.motor;
    for (d, n) in [1, 3, 6].into_iter().zip(&days) {
        assert!((m.mob(d, 1) / 2..=m.mob(d, 1) * 2).contains(&n[3]), "день {d}: {days:?}");
    }
}
