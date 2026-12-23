//! Сколько проживает человек-программа против встроенного разума: ест, пьёт, лечится, спит и прячется.
//! life <первый сид> <сколько сидов> <суток> <потоков>
//! С переменной ONLY=<сид> печатает дневник одной партии осторожного бота.
use hive::Mind;
use world::cell;
use sim::scout::{Scout, Style};
use sim::*;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

const DAY: f32 = 24.0 * HOUR;

struct Row {
    seed: u64,
    days: f32,
    cause: Option<Cause>,
    /// Погони, удары по человеку и обысканные ящики по суткам.
    chases: Vec<u32>,
    hits: u32,
    boxes: usize,
    kills: u32,
    /// Самое долгое время без единой погони, сутки.
    quiet: f32,
}

fn play(seed: u64, style: Style, days: f32, diary: bool) -> Row {
    let env = |k: &str| std::env::var(k).ok().map(|v| v.parse::<f32>().expect("число"));
    let mut rules = Rules::standard();
    let mut setup = Setup::new(seed, &rules);
    if let Some(v) = env("DENSITY") { setup.density = v; }
    if let Some(v) = env("MIND") { rules.horde.growth.mind = v; }
    if let Some(v) = env("FULL") { rules.horde.growth.full = v; }
    if let Some(v) = env("EVERY") { rules.horde.growth.every = v; }
    let mut g = Game::start(setup, rules).expect("настройки подходят");
    if let Some(v) = env("BITE") { g.rules.level.bite = v; }
    let dumb = env("DUMB").is_some();
    let mut mind = Mind::new(&g);
    let mut bot = Scout::new(style);
    let mut r = Row { seed, days: 0.0, cause: None, chases: vec![0; days.ceil() as usize + 1], hits: 0, boxes: 0, kills: 0, quiet: 0.0 };
    let (mut hunted, mut last, mut hp) = (false, 0.0, g.players[0].hp);
    while g.end.is_none() && g.time < days * DAY {
        let i = bot.drive(&g, 0, 0.05);
        g.step(0.05, &[i]);
        if dumb { g.events.clear(); } else { mind.tick(&mut g); }
        g.fx.clear();
        let now = g.horde.hunting(0) > 0;
        if now && !hunted {
            r.chases[(g.time / DAY) as usize] += 1;
            r.quiet = r.quiet.max((g.time - last) / DAY);
        }
        if now {
            last = g.time;
        }
        hunted = now;
        let me = &g.players[0];
        r.hits += u32::from(me.hp < hp - 4.0);
        hp = me.hp;
        if diary && now && i.attack && std::env::var("HITS").is_ok() {
            for b in g.horde.bodies.iter().filter(|b| b.alive() && (0..3).map(|k| (b.p[k] - me.p[k]).powi(2)).sum::<f32>() < 9.0) {
                println!("   удар {:.2}: я {:.2?} yaw {:.2} pitch {:.2}, тело {:.2?} hp {} {:?} замах {} клетка тела {:?} бьёт {:.2} луч {:?} здоровье {:.0}", g.time, me.p, me.yaw, me.pitch, b.p, b.hp, b.mode, me.swing, g.c.w.get(cell(b.p)), b.hit, g.c.w.ray(me.eye(), me.dir(), 1.9, |b| b.solid()).map(|r| (g.c.w.get(r.0), r)), me.hp);
            }
        }
        if diary && now && (g.time * 2.0) as u32 != ((g.time - 0.05) * 2.0) as u32 {
            let mut d: Vec<f32> = g.horde.bodies.iter().filter(|b| b.alive() && b.target == Some(0)).map(|b| (0..3).map(|k| (b.p[k] - me.p[k]).powi(2)).sum::<f32>().sqrt()).collect();
            d.sort_by(f32::total_cmp);
            d.truncate(8);
            println!("  {:.1} с: [{:.1}, {:.1}, {:.1}] здоровье {:.0} силы {:.0}, {}, гонятся {d:.1?}, идёт {:?} бежит {} бьёт {} перед ним {:?} оружие {:?}", g.time, me.p[0], me.p[1], me.p[2], me.hp, me.stamina, bot.plan(), i.go, i.run, i.attack, g.target(0), me.weapon);
        }
        if diary {
            while let Some((t, s)) = g.players[0].log.pop_front() {
                let me = &g.players[0];
                println!("[{:.2} сут, {:4.1} ч] {s} | здоровье {:.0} еда {:.0} вода {:.0} усталость {:.0} погоня {now}", t / DAY, g.clock, me.hp, me.food, me.water, me.tired);
            }
        }
    }
    r.quiet = r.quiet.max((g.time - last) / DAY);
    r.days = g.time / DAY;
    r.cause = if g.end.is_some() { g.players[0].health.cause } else { None };
    (r.boxes, r.kills) = (g.opened.len(), g.kills());
    r
}

fn main() {
    let a: Vec<u64> = std::env::args().skip(1).map(|v| v.parse().expect("все аргументы — целые числа")).collect();
    let arg = |i: usize, d: u64| a.get(i).copied().unwrap_or(d);
    let (from, count, days, threads) = (arg(0, 1), arg(1, 16), arg(2, 6) as f32, arg(3, 6));
    if let Ok(s) = std::env::var("ONLY") {
        let r = play(s.parse().expect("номер сида"), Style::Careful, days, true);
        println!("{:.2} сут, {}", r.days, r.cause.map_or("дожил", Cause::name));
        return;
    }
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
                        let r = play(seed, style, days, false);
                        rows.lock().expect("другой поток не падал").push(r);
                    }
                });
            }
        });
        let mut rows = rows.into_inner().expect("потоки закончили");
        rows.sort_by_key(|r| r.seed);
        println!("== {name}, до {days:.0} суток");
        for r in &rows {
            println!("сид {:3}: {:4.2} сут, {}, погонь {} {:?}, ран {}, без погонь до {:.2} сут, ящиков {}, убито {}", r.seed, r.days, r.cause.map_or("дожил", Cause::name), r.chases.iter().sum::<u32>(), r.chases, r.hits, r.quiet, r.boxes, r.kills);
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
