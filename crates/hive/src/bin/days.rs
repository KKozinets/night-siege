//! Как улей умнеет по дням при том же числе тел (P-01, U-10).
//! days <первый сид> <сколько сидов> <минут> <потоков> [scav|careful] [дни, например 1,3,6]
//! Умение держится на одном дне всю партию, часы идут как обычно. scav — бот-мусорщик, careful — осторожный: видит не больше человека, прячется и спит.
//! days tale <сид> <минут> [scav|careful] [с какого дня] — одна партия дневником: что улей задумал, что сказал и где был человек.
//! По каждому дню: какую долю партий улей выиграл, сколько было погонь, какие замыслы пробовал и сколько стоит его мысль.
use hive::Mind;
use hive::skill::{PLOYS, lesson};
use sim::bot::{Bot, Drive};
use sim::scout::{Scout, Style};
use sim::*;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

const DT: f32 = 1.0 / 30.0;

#[derive(Default)]
struct Row {
    caught: bool,
    time: f32,
    chases: u32,
    /// Доля времени, когда кто-то гнался.
    hot: f32,
    tries: [(u32, u32); PLOYS.len()],
    slowest: Duration,
    mind: Duration,
    steps: u32,
    /// Тел в начале и в конце.
    bodies: [usize; 2],
}

enum Man {
    Scav(Bot),
    Careful(Scout),
}
impl Man {
    fn input(&mut self, g: &mut Game) -> Input {
        match self {
            Man::Careful(s) => s.drive(g, 0, DT),
            Man::Scav(b) => loop {
                match b.drive(g, 0, DT) {
                    Drive::Step(i) => break i,
                    Drive::Lift(i) => {
                        g.players[0].p[1] += 1.0;
                        break i;
                    }
                    Drive::Skip => {}
                }
            },
        }
    }
}

fn play(seed: u64, day: u32, careful: bool, secs: f32) -> Row {
    let mut g = Game::new(seed);
    let mut man = if careful { Man::Careful(Scout::new(Style::Careful)) } else { Man::Scav(Bot::new()) };
    g.day = day;
    let mut m = Mind::new(&g);
    let alive = |g: &Game| g.horde.bodies.iter().filter(|b| b.alive()).count();
    let mut r = Row { bodies: [alive(&g); 2], ..Row::default() };
    let mut hunted = false;
    while g.time < secs && g.end.is_none() {
        let i = man.input(&mut g);
        g.step(DT, &[i]);
        g.day = day;
        let t = Instant::now();
        m.tick(&mut g);
        let t = t.elapsed();
        r.mind += t;
        r.slowest = r.slowest.max(t);
        r.steps += 1;
        g.fx.clear();
        let now = g.horde.hunted() > 0;
        r.chases += u32::from(now && !hunted);
        r.hot += if now { DT } else { 0.0 };
        hunted = now;
    }
    r.caught = g.end.is_some();
    r.time = g.time;
    r.hot /= g.time;
    r.bodies[1] = alive(&g);
    for (p, hit, miss) in m.builtin.record.all() {
        r.tries[p as usize] = (hit, miss);
    }
    r
}

/// Дневник одной партии: дни идут сами, начиная с названного.
fn tale(seed: u64, careful: bool, secs: f32, day: u32) {
    let mut g = Game::new(seed);
    let mut man = if careful { Man::Careful(Scout::new(Style::Careful)) } else { Man::Scav(Bot::new()) };
    g.day = day;
    let mut m = Mind::new(&g);
    println!("нрав улья: {}", m.builtin.temper.name());
    let (mut hunted, mut last, mut plans) = (false, String::new(), vec![]);
    while g.time < secs && g.end.is_none() {
        let i = man.input(&mut g);
        g.step(DT, &[i]);
        m.tick(&mut g);
        g.fx.clear();
        let me = &g.players[0];
        let stamp = format!("[{:5.0} с, день {} {:02}:{:02}]", g.time, g.day, g.clock as i32, (g.clock.fract() * 60.0) as i32);
        let now: Vec<_> = m.builtin.plans().collect();
        if now != plans || !now.is_empty() && !m.orders.is_empty() && m.orders.join("") != last {
            last = m.orders.join("");
            println!("{stamp} ЗАМЫСЕЛ {:?}: {}\n      приказы: {}\n      человек: {}", now, m.thought, m.orders.join("; "), hive::spot(&g.c, world::cell(me.p)));
            plans = now;
        }
        if let Some(v) = m.voice.take() {
            let near = g.horde.bodies.iter().filter(|b| b.alive()).map(|b| world::dist(b.p, me.p)).fold(f32::MAX, f32::min);
            println!("{stamp} ГОЛОС{}: {}", if near < 14.0 { "" } else { " (рядом никого, не слышно)" }, lang::read(&v));
        }
        if let Some(l) = m.lesson.take() {
            println!("{stamp} {}", lang::read(&l));
        }
        let hot = g.horde.hunted() > 0;
        if hot != hunted {
            hunted = hot;
            println!("{stamp} {} {}, здоровье {:.0}", if hot { "ПОГОНЯ" } else { "оторвался" }, hive::spot(&g.c, world::cell(me.p)), me.hp);
        }
    }
    println!("конец: {} на {:.0}-й с, день {}, {:?}; {}", if g.end.is_some() { "погиб" } else { "жив" }, g.time, g.day, g.players[0].health.cause, m.know.habits.text());
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.first().is_some_and(|w| w == "tale") {
        let num = |i: usize, d: u32| a.get(i).map_or(d, |v| v.parse().expect("целое число"));
        return tale(num(1, 1) as u64, a.get(3).is_none_or(|b| b == "careful"), num(2, 60) as f32 * 60.0, num(4, 1));
    }
    let num = |i: usize, d: usize| a.get(i).map_or(d, |v| v.parse().expect("целое число"));
    let (from, count, mins, threads) = (num(0, 1), num(1, 12), num(2, 20), num(3, 4));
    let careful = a.get(4).is_some_and(|b| b == "careful");
    let days: Vec<u32> = a.get(5).map_or((1..=hive::skill::TOP).collect(), |d| d.split(',').map(|n| n.parse().expect("номера дней через запятую")).collect());
    let jobs: Vec<(u32, u64)> = days.iter().flat_map(|&d| (from..from + count).map(move |s| (d, s as u64))).collect();
    let (next, rows) = (AtomicUsize::new(0), Mutex::new(vec![]));
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                while let Some(&(day, seed)) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let r = play(seed, day, careful, mins as f32 * 60.0);
                    rows.lock().expect("другой поток не падал").push((day, r));
                }
            });
        }
    });
    let rows = rows.into_inner().expect("потоки закончили");
    println!("бот {}, по {count} партий по {mins} мин", if careful { "осторожный" } else { "мусорщик" });
    for day in days {
        let mine: Vec<&Row> = rows.iter().filter(|r| r.0 == day).map(|r| &r.1).collect();
        let n = mine.len() as f32;
        let caught = mine.iter().filter(|r| r.caught).count();
        let mut times: Vec<f32> = mine.iter().filter(|r| r.caught).map(|r| r.time).collect();
        times.sort_by(f32::total_cmp);
        let mean = |f: &dyn Fn(&Row) -> f32| mine.iter().map(|r| f(r)).sum::<f32>() / n;
        let ms = |d: Duration| d.as_secs_f32() * 1000.0;
        println!(
            "день {day}: погиб в {caught} из {} ({:.0}%), обычно на {:.0}-й с; погонь {:.1}, гонятся {:.0}% времени; тел {:.0} → {:.0}; мысль {:.3} мс на кадр, худшая {:.1}",
            mine.len(), caught as f32 / n * 100.0, times.get(times.len() / 2).copied().unwrap_or(f32::NAN), mean(&|r| r.chases as f32), mean(&|r| r.hot) * 100.0, mean(&|r| r.bodies[0] as f32), mean(&|r| r.bodies[1] as f32),
            mean(&|r| ms(r.mind) / r.steps as f32), mine.iter().map(|r| ms(r.slowest)).fold(0.0, f32::max)
        );
        let tries: Vec<String> = PLOYS.iter().map(|p| (p, mine.iter().map(|r| r.tries[*p as usize].0).sum::<u32>(), mine.iter().map(|r| r.tries[*p as usize].1).sum::<u32>())).filter(|t| t.1 + t.2 > 0).map(|(p, a, b)| format!("{} {} (нашли {a})", p.name(), a + b)).collect();
        if !tries.is_empty() {
            println!("  замыслы: {}", tries.join(", "));
        }
        if let Some(l) = lesson(day) {
            println!("  {}", l.text());
        }
    }
}
