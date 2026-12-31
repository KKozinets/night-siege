//! Самолёт заведён: волны идут, пока есть кому идти, даже когда каждую убивают целиком и рассказать об этом улью некому.
use hive::Mind;
use sim::*;

const DT: f32 = 0.05;

/// Сколько тел дошло до самолёта за каждые полминуты. Кто дошёл, того сразу убивают.
fn siege(day: u32) -> Vec<usize> {
    let mut g = Game::new(5);
    g.day = day;
    let mut m = Mind::new(&g);
    g.story.fitted = g.rules.story.needs.iter().map(|n| n.1).collect();
    g.story.cleared.iter_mut().for_each(|c| *c = true);
    g.story.motor = true;
    let at = g.c.field.stand;
    g.events.push(Event::Motor { at, on: true });
    let mut out = vec![0; 5];
    let steps = (150.0 / DT) as usize;
    for s in 0..steps {
        // Человек дома, его не замечают: смотрим только на улей.
        (g.players[0].hp, g.players[0].slime) = (100.0, 60.0);
        m.tick(&mut g);
        g.step(DT, &[]);
        g.fx.clear();
        for i in 0..g.horde.bodies.len() {
            if g.horde.bodies[i].alive() && g.to_plane(g.horde.bodies[i].p) < 12.0 {
                let b = &mut g.horde.bodies[i];
                (b.mode, b.missed) = (Mode::Dead, true);
                out[s * 5 / steps] += 1;
            }
        }
    }
    out
}

#[test]
fn waves_keep_coming_after_silent_deaths() {
    let days: Vec<Vec<usize>> = std::thread::scope(|s| [1, 3, 6].map(|d| s.spawn(move || siege(d))).into_iter().map(|j| j.join().unwrap()).collect());
    println!("дошло до самолёта по полуминутам в 1-й, 3-й и 6-й день: {days:?}");
    for d in &days {
        assert!(d[1..].iter().all(|n| *n > 0), "волны прервались: {days:?}");
        assert!(d.iter().sum::<usize>() >= 25, "дошло мало: {days:?}");
    }
}
