//! Сравнение улья без разума и со встроенным разумом на многих сидах (U-10).
//! trial <первый сид> <сколько сидов> <минут> <потоков> [1 — осторожный выживший: бежит и прячется]
use hive::Mind;
use sim::Aim;
use hive::play::{Outcome, Play};
use sim::Aim;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

struct Row {
    seed: u64,
    smart: bool,
    fate: Outcome,
    time: f32,
    first: Option<f32>,
    chases: usize,
    kills: u32,
}

fn play(seed: u64, smart: bool, careful: bool, secs: f32) -> Row {
    let mut p = Play::new(seed, Aim::Hold);
    if careful {
        p = p.careful();
    }
    if smart {
        p.mind = Some(Mind::new(&p.g));
    }
    while p.g.time < secs && p.g.end.is_none() {
        p.step();
        p.g.events.clear();
        p.g.fx.clear();
    }
    Row { seed, smart, fate: p.outcome(), time: p.g.time, first: p.chases.first().copied(), chases: p.chases.len(), kills: p.g.kills() }
}

fn main() {
    let a: Vec<u64> = std::env::args().skip(1).map(|v| v.parse().expect("все аргументы — целые числа")).collect();
    let arg = |i: usize, d: u64| a.get(i).copied().unwrap_or(d);
    let (from, count, mins, threads) = (arg(0, 1), arg(1, 12), arg(2, 20), arg(3, 3));
    let jobs: Vec<(u64, bool)> = (from..from + count).flat_map(|s| [(s, false), (s, true)]).collect();
    let (next, rows) = (AtomicUsize::new(0), Mutex::new(vec![]));
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                while let Some(&(seed, smart)) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let r = play(seed, smart, arg(4, 0) > 0, mins as f32 * 60.0);
                    rows.lock().expect("другой поток не падал").push(r);
                }
            });
        }
    });
    let mut rows = rows.into_inner().expect("потоки закончили");
    rows.sort_by_key(|r| (r.seed, r.smart));
    println!("сид | разум | итог | время, с | первая погоня, с | погонь | убито тел");
    for r in &rows {
        let first = r.first.map_or("нет".into(), |t| format!("{t:.0}"));
        println!("{} | {} | {} | {:.0} | {first} | {} | {}", r.seed, if r.smart { "встроенный" } else { "нет" }, r.fate.name(), r.time, r.chases, r.kills);
    }
    for smart in [false, true] {
        let mine: Vec<&Row> = rows.iter().filter(|r| r.smart == smart).collect();
        let part = |f: Outcome| mine.iter().filter(|r| r.fate == f).count();
        let mut caught: Vec<f32> = mine.iter().filter(|r| r.fate == Outcome::Caught).map(|r| r.time).collect();
        caught.sort_by(f32::total_cmp);
        println!(
            "{}: схвачен {} из {}, сбежал {}, умер сам {}, жив {}; медиана времени поимки {} с; погонь в среднем {:.1}",
            if smart { "встроенный разум" } else { "без разума" },
            part(Outcome::Caught),
            mine.len(),
            part(Outcome::Escaped),
            part(Outcome::Died),
            part(Outcome::Alive),
            caught.get(caught.len() / 2).map_or("—".into(), |t| format!("{t:.0}")),
            mine.iter().map(|r| r.chases).sum::<usize>() as f32 / mine.len().max(1) as f32
        );
    }
}
