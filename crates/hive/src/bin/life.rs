//! Сколько проживает человек-программа против встроенного разума: ест, пьёт, лечится, спит и прячется.
//! life <первый сид> <сколько сидов> <суток> <потоков> <людей в партии> [--data папка] [--style careful|bold]
//! --data берёт правила из папки с файлами data/*.ron, чтобы сравнивать числа без пересборки.
//! Рядом с долей выживших — границы, в которых она лежит с вероятностью 95%: на 48 партиях это примерно ±14 пунктов.
use hive::Mind;
use world::cell;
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
    /// Где и за каким делом застала смерть.
    place: String,
}

/// Границы доли по Уилсону, 95%.
fn bounds(hit: usize, of: usize) -> (f32, f32) {
    let (n, z) = (of.max(1) as f32, 1.96f32);
    let p = hit as f32 / n;
    let (mid, half) = (p + z * z / (2.0 * n), z * (p * (1.0 - p) / n + z * z / (4.0 * n * n)).sqrt());
    let k = 1.0 + z * z / n;
    (((mid - half) / k).max(0.0), ((mid + half) / k).min(1.0))
}

fn place(g: &Game, k: usize) -> String {
    let c = cell(g.players[k].p);
    let name = g.c.place_at(c).map_or(g.c.district(c[0], c[2]), |i| g.c.places[i].name.as_str());
    format!("{name} {c:?}")
}

fn play(seed: u64, style: Style, days: f32, people: usize, rules: &Rules) -> Row {
    let mut g = Game::start(Setup::new(seed, rules), rules.clone()).expect("обычные настройки подходят");
    for _ in 1..people {
        g.join().expect("в партии есть место");
    }
    let mut mind = Mind::new(&g);
    let mut bots: Vec<Scout> = (0..people).map(|_| Scout::new(style)).collect();
    let mut r = Row { seed, days: 0.0, first: f32::INFINITY, cause: None, chases: vec![0; days.ceil() as usize + 1], hits: 0, boxes: 0, kills: 0, quiet: 0.0, place: String::new() };
    let (mut hunted, mut last) = (false, 0.0);
    let mut plan = String::new();
    let mut hp: Vec<f32> = g.players.iter().map(|p| p.hp).collect();
    while g.end.is_none() && g.time < days * DAY {
        let all: Vec<Input> = bots.iter_mut().enumerate().map(|(k, b)| b.drive(&g, k, DT)).collect();
        if g.players[0].up() {
            plan = bots[0].plan();
        }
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
    r.place = format!("{}; {plan}", place(&g, 0));
    (r.boxes, r.kills) = (g.opened.len(), g.kills());
    r
}

fn main() {
    let mut words: Vec<String> = std::env::args().skip(1).collect();
    let mut flag = |name: &str| words.iter().position(|w| w == name).map(|i| words.drain(i..=i + 1).nth(1).expect("после ключа нужно значение"));
    let rules = flag("--data").map_or_else(Rules::standard, |d| Rules::load(std::path::Path::new(&d)).expect("правила из папки"));
    let only = flag("--style");
    let a: Vec<u64> = words.iter().map(|v| v.parse().expect("все аргументы, кроме ключей, — целые числа")).collect();
    let arg = |i: usize, d: u64| a.get(i).copied().unwrap_or(d);
    let (from, count, days, threads, people) = (arg(0, 1), arg(1, 16), arg(2, 6) as f32, arg(3, 2), arg(4, 1) as usize);
    for (style, name, key) in [(Style::Careful, "осторожный", "careful"), (Style::Bold, "рисковый", "bold")] {
        if only.as_ref().is_some_and(|o| o != key) {
            continue;
        }
        let (next, rows) = (AtomicU64::new(from), Mutex::new(vec![]));
        std::thread::scope(|s| {
            for _ in 0..threads {
                s.spawn(|| {
                    loop {
                        let seed = next.fetch_add(1, Ordering::Relaxed);
                        if seed >= from + count {
                            return;
                        }
                        let r = play(seed, style, days, people, &rules);
                        eprintln!("{name}, сид {seed}: {:.2} сут, {}", r.days, r.cause.map_or("дожил", |c| c.name().base()));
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
            println!("сид {:3}: {:4.2} сут{first}, {}, погонь {} {:?}, ран {}, без погонь до {:.2} сут, ящиков {}, убито {}; {}", r.seed, r.days, r.cause.map_or("дожил", |c| c.name().base()), r.chases.iter().sum::<u32>(), r.chases, r.hits, r.quiet, r.boxes, r.kills, r.place);
        }
        let mut d: Vec<f32> = rows.iter().map(|r| r.days).collect();
        d.sort_by(f32::total_cmp);
        let at = |k: f32| d[((d.len() - 1) as f32 * k) as usize];
        println!("четверть погибает к {:.2} сут, половина к {:.2}, три четверти к {:.2}", at(0.25), at(0.5), at(0.75));
        for t in 1..=days as usize {
            let hit = d.iter().filter(|x| **x >= t as f32 - 0.01).count();
            let (lo, hi) = bounds(hit, d.len());
            println!("  пережили {t} сут: {:.0}% ({:.0}–{:.0})", hit as f32 / d.len() as f32 * 100.0, lo * 100.0, hi * 100.0);
        }
        let mut why: Vec<(&str, usize)> = vec![];
        for r in &rows {
            let c = r.cause.map_or("дожил", |c| c.name().base());
            match why.iter_mut().find(|w| w.0 == c) {
                Some(w) => w.1 += 1,
                None => why.push((c, 1)),
            }
        }
        println!("  гибель: {why:?}; ран за партию {:.1}", rows.iter().map(|r| r.hits).sum::<u32>() as f32 / rows.len() as f32);
    }
}
