//! Проходит сюжет «Самолёт» ботом от первой секунды до взлёта и меряет каждый этап.
//! story <первый сид> <сколько сидов> [--people 1] [--style bold|careful] [--calm] [--days 6] [--walls] [--lamps] [--stock секунд] [--threads 4] [--log] [--data папка]
//! --calm — без зомби: проверка, что всё нужное есть и до него можно дойти. Код возврата 1, если хоть одна такая партия не долетела.
use hive::Mind;
use sim::pilot::{Pilot, Prep};
use sim::scout::Style;
use sim::*;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use world::*;

const DAY: f32 = 24.0 * HOUR;
const DT: f32 = 0.05;

#[derive(Clone)]
struct Args {
    people: usize,
    style: Style,
    calm: bool,
    days: f32,
    prep: Prep,
    log: bool,
    rules: Rules,
}

struct Row {
    seed: u64,
    /// Когда партия дошла до этапа, секунды; по порядку `STAGES`.
    at: Vec<(Stage, f32)>,
    end: f32,
    flown: usize,
    stalls: u32,
    cause: Option<Cause>,
    place: String,
    plan: String,
    warm: f32,
    left: String,
}

fn stage_name(s: Stage) -> &'static str {
    match s {
        Stage::Gather => "сбор",
        Stage::Clear => "полоса",
        Stage::Ready => "подготовка",
        Stage::Siege => "осада",
        Stage::Board => "посадка",
        Stage::Flown => "взлёт",
    }
}

fn place(g: &Game, k: usize) -> String {
    let c = cell(g.players[k].p);
    if g.c.field.near(c, 3) {
        return format!("аэродром {c:?}");
    }
    let name = g.c.place_at(c).map_or(g.c.district(c[0], c[2]), |i| g.c.places[i].name.as_str());
    format!("{name} {c:?}")
}

fn play(seed: u64, a: &Args) -> Row {
    let mut g = Game::start(Setup::new(seed, &a.rules), a.rules.clone()).expect("обычные настройки подходят");
    for _ in 1..a.people {
        g.join().expect("в партии есть место");
    }
    let mut mind = Mind::new(&g);
    let mut bots: Vec<Pilot> = (0..a.people).map(|_| Pilot::new(a.style, a.prep)).collect();
    let mut r = Row { seed, at: vec![(Stage::Gather, 0.0)], end: 0.0, flown: 0, stalls: 0, cause: None, place: String::new(), plan: String::new(), warm: 0.0, left: String::new() };
    let mut n = 0u32;
    while g.end.is_none() && g.time < a.days * DAY {
        if a.calm {
            g.horde.bodies.iter_mut().for_each(|b| b.mode = Mode::Dead);
        }
        let wants: Vec<_> = bots.iter().map(|b| b.want).collect();
        let all: Vec<Input> = bots
            .iter_mut()
            .enumerate()
            .map(|(k, b)| {
                let mates: Vec<_> = wants.iter().enumerate().map(|(m, w)| w.filter(|_| m != k && g.players[m].up())).collect();
                b.drive(&g, k, DT, &mates)
            })
            .collect();
        if let Some(k) = (0..a.people).rfind(|k| g.players[*k].up()) {
            (r.plan, r.place) = (bots[k].plan(), place(&g, k));
        }
        let was = g.stage();
        g.step(DT, &all);
        if !a.calm {
            mind.tick(&mut g);
        }
        g.events.clear();
        g.fx.clear();
        let now = g.stage();
        r.stalls += u32::from(was == Stage::Siege && now == Stage::Ready);
        if now != was && !r.at.iter().any(|x| x.0 == now) {
            r.at.push((now, g.time));
        }
        n += 1;
        if a.log && n.is_multiple_of(400) {
            for (k, p) in g.players.iter().enumerate() {
                println!("{:5.0} {} {k}: {} hp {:.0} вода {:.0} силы {:.0} груз {:.0}, гонятся {}, {}", g.time, stage_name(now), place(&g, k), p.hp, p.water, p.stamina, p.kg(&g.rules), g.horde.hunted(), bots[k].plan());
            }
        }
    }
    r.end = g.time;
    r.flown = g.story.flown.iter().filter(|f| **f).count();
    r.cause = if r.flown == 0 { g.players[0].health.cause.filter(|_| g.end.is_some()) } else { None };
    r.warm = g.story.warm;
    let v = g.story_view().expect("режим «Самолёт»");
    r.left = format!("поставлено {:?}, на полосе {}", g.story.fitted, v.litter());
    r
}

fn median(mut v: Vec<f32>) -> f32 {
    v.sort_by(f32::total_cmp);
    v.get(v.len() / 2).copied().unwrap_or(f32::NAN)
}

fn main() {
    let mut words: Vec<String> = std::env::args().skip(1).collect();
    let on = |words: &mut Vec<String>, name: &str| words.iter().position(|w| w == name).map(|i| words.remove(i)).is_some();
    let (calm, walls, lamps, log) = (on(&mut words, "--calm"), on(&mut words, "--walls"), on(&mut words, "--lamps"), on(&mut words, "--log"));
    let mut flag = |name: &str| words.iter().position(|w| w == name).map(|i| words.drain(i..=i + 1).nth(1).expect("после ключа нужно значение"));
    let num = |v: Option<String>, d: f32| v.map_or(d, |v| v.parse().expect("после ключа нужно число"));
    let rules = flag("--data").map_or_else(Rules::standard, |d| Rules::load(std::path::Path::new(&d)).expect("правила из папки"));
    let style = if flag("--style").as_deref() == Some("careful") { Style::Careful } else { Style::Bold };
    let a = Args { people: num(flag("--people"), 1.0) as usize, style, calm, days: num(flag("--days"), if calm { 2.0 } else { 6.0 }), prep: Prep { walls, lamps, stock: num(flag("--stock"), 0.0) }, log, rules };
    let threads = num(flag("--threads"), 4.0) as usize;
    let pos: Vec<u64> = words.iter().map(|v| v.parse().expect("сиды — целые числа")).collect();
    let (from, count) = (pos.first().copied().unwrap_or(1), pos.get(1).copied().unwrap_or(16));
    let (next, rows) = (AtomicU64::new(from), Mutex::new(vec![]));
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                loop {
                    let seed = next.fetch_add(1, Ordering::Relaxed);
                    if seed >= from + count {
                        return;
                    }
                    let r = play(seed, &a);
                    rows.lock().expect("другой поток не падал").push(r);
                }
            });
        }
    });
    let mut rows = rows.into_inner().expect("потоки закончили");
    rows.sort_by_key(|r| r.seed);
    println!("== {:?}, людей {}, {:?}{}", a.style, a.people, a.prep, if calm { ", без зомби" } else { "" });
    for r in &rows {
        let steps: Vec<String> = r.at.iter().map(|(s, t)| format!("{} {:.0}", stage_name(*s), t)).collect();
        let what = if r.flown > 0 { format!("улетели {}", r.flown) } else { format!("{} у «{}», прогрев {:.0}%, {}, {}", r.cause.map_or("не успел", Cause::name), r.place, r.warm * 100.0, r.left, r.plan) };
        println!("сид {:3}: {:4.0} с ({:.2} сут), заглох {}, {}; {what}", r.seed, r.end, r.end / DAY, r.stalls, steps.join(", "));
    }
    let won = rows.iter().filter(|r| r.flown > 0).count();
    println!("улетели {won} из {}", rows.len());
    let all = [Stage::Clear, Stage::Ready, Stage::Siege, Stage::Board, Stage::Flown];
    for s in all {
        let t: Vec<f32> = rows.iter().filter_map(|r| r.at.iter().find(|x| x.0 == s).map(|x| x.1)).collect();
        println!("  до этапа «{}» дошли {}, обычно к {:.0} с", stage_name(s), t.len(), median(t));
    }
    std::process::exit((calm && won < rows.len()) as i32);
}
