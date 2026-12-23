//! Сколько проживает человек-программа против встроенного разума: ест, пьёт, лечится, спит и прячется.
//! life <первый сид> <сколько сидов> <суток> <потоков> <людей в партии>
use hive::Mind;
use sim::scout::{Scout, Style};
use sim::*;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

const DAY: f32 = 24.0 * HOUR;
const DT: f32 = 0.05;

struct Row {
    seed: u64,
    /// Когда упал последний и когда первый.
    days: f32,
    first: f32,
    cause: Option<Cause>,
    /// Погони по суткам, удары по людям и обысканные ящики.
    chases: Vec<u32>,
    hits: u32,
    boxes: usize,
    kills: u32,
    /// Самое долгое время без единой погони, сутки.
    quiet: f32,
}

fn play(seed: u64, style: Style, days: f32, people: usize) -> Row {
    let mut g = Game::new(seed);
    for _ in 1..people {
        g.join().expect("в партии есть место");
    }
    let mut mind = Mind::new(&g);
    let mut bots: Vec<Scout> = (0..people).map(|_| Scout::new(style)).collect();
    let mut r = Row { seed, days: 0.0, first: f32::INFINITY, cause: None, chases: vec![0; days.ceil() as usize + 1], hits: 0, boxes: 0, kills: 0, quiet: 0.0 };
    let (mut hunted, mut last) = (false, 0.0);
    let mut hp: Vec<f32> = g.players.iter().map(|p| p.hp).collect();
    while g.end.is_none() && g.time < days * DAY {
        let all: Vec<Input> = bots.iter_mut().enumerate().map(|(k, b)| b.drive(&g, k, DT)).collect();
        g.step(DT, &all);
        mind.tick(&mut g);
        g.fx.clear();
        let now = g.horde.hunted() > 0;
        if now && !hunted {
            r.chases[(g.time / DAY) as usize] += 1;
            r.quiet = r.quiet.max((g.time - last) / DAY);
        }
        if now {
            last = g.time;
        }
        hunted = now;
        for (p, hp) in g.players.iter().zip(&mut hp) {
            r.hits += u32::from(p.hp < *hp - 4.0);
            *hp = p.hp;
        }
        if g.players.iter().any(|p| !p.up()) {
            r.first = r.first.min(g.time / DAY);
        }
    }
    r.quiet = r.quiet.max((g.time - last) / DAY);
    r.days = g.time / DAY;
    r.first = r.first.min(r.days);
    r.cause = if g.end.is_some() { g.players[0].health.cause } else { None };
    (r.boxes, r.kills) = (g.opened.len(), g.kills());
    r
}

fn main() {
    let a: Vec<u64> = std::env::args().skip(1).map(|v| v.parse().expect("все аргументы — целые числа")).collect();
    let arg = |i: usize, d: u64| a.get(i).copied().unwrap_or(d);
    let (from, count, days, threads, people) = (arg(0, 1), arg(1, 16), arg(2, 6) as f32, arg(3, 2), arg(4, 1) as usize);
    for (style, name) in [(Style::Careful, "осторожный"), (Style::Bold, "рисковый")] {
        let (next, rows) = (AtomicU64::new(from), Mutex::new(vec![]));
        std::thread::scope(|s| {
            for _ in 0..threads {
                s.spawn(|| {
                    loop {
                        let seed = next.fetch_add(1, Ordering::Relaxed);
                        if seed >= from + count {
                            return;
                        }
                        let r = play(seed, style, days, people);
                        rows.lock().expect("другой поток не падал").push(r);
                    }
                });
            }
        });
        let mut rows = rows.into_inner().expect("потоки закончили");
        rows.sort_by_key(|r| r.seed);
        println!("== {name}, людей {people}, до {days:.0} суток");
        for r in &rows {
            let first = if people > 1 { format!(", первый упал на {:.2}", r.first) } else { String::new() };
            println!("сид {:3}: {:4.2} сут{first}, {}, погонь {} {:?}, ран {}, без погонь до {:.2} сут, ящиков {}, убито {}", r.seed, r.days, r.cause.map_or("дожил", Cause::name), r.chases.iter().sum::<u32>(), r.chases, r.hits, r.quiet, r.boxes, r.kills);
        }
        let mut d: Vec<f32> = rows.iter().map(|r| r.days).collect();
        d.sort_by(f32::total_cmp);
        let at = |k: f32| d[((d.len() - 1) as f32 * k) as usize];
        println!("четверть погибает к {:.2} сут, половина к {:.2}, три четверти к {:.2}", at(0.25), at(0.5), at(0.75));
        for t in 1..=days as usize {
            println!("  пережили {t} сут: {:.0}%", d.iter().filter(|x| **x >= t as f32 - 0.01).count() as f32 / d.len() as f32 * 100.0);
        }
        let mut why: Vec<(&str, usize)> = vec![];
        for r in &rows {
            let c = r.cause.map_or("дожил", Cause::name);
            match why.iter_mut().find(|w| w.0 == c) {
                Some(w) => w.1 += 1,
                None => why.push((c, 1)),
            }
        }
        println!("  гибель: {why:?}; ран за партию {:.1}", rows.iter().map(|r| r.hits).sum::<u32>() as f32 / rows.len() as f32);
    }
}
