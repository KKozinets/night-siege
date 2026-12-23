//! Проходит сюжет «Самолёт» ботом от первой секунды до взлёта и меряет каждый этап.
//! story <первый сид> <сколько сидов> [--people 1] [--style bold|careful] [--calm] [--days 6] [--size 0..2] [--walls] [--lamps] [--stock секунд] [--threads 4] [--log] [--saves] [--leave секунда] [--data папка]
//! --siege 1 — начать с осады в этот день: всё собрано, в руках автомат, --rounds 150 патронов; --circle — в осаде не стоять у винта, а водить толпу вокруг.
//! story <первый сид> <сколько> --check — только места: есть ли всё из списка и дойти ли до него. Полминуты на 60 сидов.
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
    /// Сохраняться и загружаться при каждом новом этапе и раз в минуту.
    saves: bool,
    /// На какой секунде второй человек отключится: и вещи, и дела остаются остальным.
    leave: f32,
    size: citygen::Size,
    /// С какого дня начать сразу с осады, 0 — вся партия.
    siege: u32,
    rounds: u32,
    circle: bool,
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
    broken: bool,
}

/// Всё собрано, полоса чистая: человек у самолёта с тем, что лежит в оружейной, утро такого дня.
fn besiege(g: &mut Game, day: u32, rounds: u32) {
    let motor = g.c.field.stand;
    g.story.fitted = g.rules.story.needs.iter().map(|n| n.1).collect();
    g.story.cleared.iter_mut().for_each(|c| *c = true);
    g.time += (day - 1) as f32 * DAY;
    g.day = day;
    for p in &mut g.players {
        p.p = [motor[0] as f32 + 0.5, motor[1] as f32, motor[2] as f32 + 0.5];
        for (i, n) in [(Item::Rifle, 1), (Item::Ammo545, rounds), (Item::Machete, 1), (Item::Medkit, 2), (Item::Bandage, 5), (Item::Vest, 1)] {
            p.put(i, n, matches!(i, Item::Rifle | Item::Machete).then(|| Thing::new(i)));
        }
    }
}

/// Водит толпу вокруг самолёта: бежит туда, где дальше до зубов, но не уходит от мотора. Облепили винт — стреляет.
fn circle(g: &Game, k: usize) -> Input {
    let me = &g.players[k];
    let mut i = Input { yaw: me.yaw, ..Default::default() };
    if me.down {
        return i;
    }
    let foes: Vec<V3> = g.horde.bodies.iter().filter(|b| b.alive() && dist(b.p, me.p) < 30.0).map(|b| b.p).collect();
    let near = foes.iter().map(|f| dist(*f, me.p)).fold(99.0, f32::min);
    let hurt = me.health.bleeding() || me.hp < 45.0;
    if me.act.is_some() && near > 3.0 {
        i.hold = true;
        return i;
    }
    if hurt && near > 6.0 && let Some(it) = [Item::Bandage, Item::Medkit].into_iter().find(|it| me.has(*it) > 0) {
        i.item = Some(it);
        return i;
    }
    // Патроны кончились — мачете: от двоих отобьётся, от толпы уходит.
    let dry = me.has(Item::Ammo545) == 0 && me.things.iter().all(|t| t.item != Item::Rifle || t.load == 0);
    let arm = if dry { Item::Machete } else { Item::Rifle };
    if me.weapon != Some(arm) {
        i.item = Some(arm);
    }
    let e = me.eye();
    if g.stage() == Stage::Ready && near > 5.0 {
        let hull = g.c.field.hull.iter().filter(|c| c[1] == G + 1).map(|c| [c[0] as f32 + 0.5, c[1] as f32 + 0.5, c[2] as f32 + 0.5]).min_by(|a, b| dist(*a, e).total_cmp(&dist(*b, e))).expect("самолёт есть");
        let v = [hull[0] - e[0], hull[1] - e[1], hull[2] - e[2]];
        (i.yaw, i.pitch) = (math::atan2(-v[0], -v[2]), math::atan2(v[1], math::hypot(v[0], v[2])));
        i.hold = true;
        i.go = if dist(hull, e) > 2.2 { [0.0, 1.0] } else { [0.0; 2] };
        return i;
    }
    let left = (1.0 - g.story.warm) * g.rules.story.motor.warm;
    // Пора лететь: к двери напролом.
    let (ring, pull) = if left < 12.0 { (3.0, 2.5) } else { (16.0, 0.35) };
    let free = |p: V3| (0..2).all(|y| !g.c.w.get(cell([p[0], p[1] + y as f32 + 0.1, p[2]])).solid()) && (1..=2).any(|y| g.c.w.get(cell([p[0], p[1] - y as f32 + 0.1, p[2]])).solid());
    let worth = |a: f32| {
        let (dx, dz) = (-math::sin(a), -math::cos(a));
        let mut sum = 0.0;
        for s in 1..=6 {
            let q = [me.p[0] + dx * s as f32, me.p[1], me.p[2] + dz * s as f32];
            if !free(q) {
                return sum - 60.0 / s as f32;
            }
            let d = foes.iter().map(|f| dist(*f, q)).fold(20.0, f32::min);
            sum += d.min(9.0) - (g.to_plane(q) - ring).max(0.0) * pull;
        }
        sum
    };
    let best = (0..24).map(|n| n as f32 * std::f32::consts::TAU / 24.0).max_by(|a, b| worth(*a).total_cmp(&worth(*b))).expect("направления есть");
    // Стреляет в ближнего, а облепили винт — в того, кто у винта, пока до него самого не добежали.
    let sees = |b: &&horde::Body| b.alive() && dist(b.p, me.p) < 25.0 && g.c.w.sees(e, [b.p[0], b.p[1] + 1.5, b.p[2]]);
    let at_hull = g.horde.bodies.iter().filter(sees).min_by(|a, b| {
        let far = |b: &horde::Body| dist(b.p, me.p) + if g.to_plane(b.p) < 2.5 { -12.0 } else { 0.0 };
        far(a).total_cmp(&far(b))
    });
    if me.armed().is_some_and(|t| t.load == 0 || t.jammed) && me.act.is_none() {
        i.reload = true;
    }
    if let Some(b) = at_hull.filter(|_| near > 3.0 && me.armed().is_some_and(|t| t.load > 0 && !t.jammed)) {
        let v = [b.p[0] - e[0], b.p[1] + 1.6 - e[1], b.p[2] - e[2]];
        (i.yaw, i.pitch) = (math::atan2(-v[0], -v[2]), math::atan2(v[1], math::hypot(v[0], v[2])));
        i.attack = me.swing <= 0.0;
        return i;
    }
    let close = foes.iter().filter(|f| dist(**f, me.p) < 4.0).count();
    if (1..=2).contains(&close) && near < 2.2 && dry && let Some(f) = foes.iter().min_by(|a, b| dist(**a, me.p).total_cmp(&dist(**b, me.p))) {
        let v = [f[0] - e[0], f[1] + 1.5 - e[1], f[2] - e[2]];
        (i.yaw, i.pitch) = (math::atan2(-v[0], -v[2]), math::atan2(v[1], math::hypot(v[0], v[2])));
        i.attack = me.swing <= 0.0;
        i.go = [0.0, if near < 1.5 { -1.0 } else { 0.0 }];
        return i;
    }
    i.yaw = best;
    i.go = [0.0, 1.0];
    i.run = (near < 6.0 || left < 12.0) && me.stamina > 5.0;
    i
}

/// Партия и память улья через файл сохранения. Повторная запись загруженного должна совпасть до байта.
fn reload(g: &Game, m: &Mind) -> Result<(Game, Mind), String> {
    let file = |g: &Game, m: &Mind| save::pack(g, &save::Meta::new(g, "", 0), &save::Blocks::from([("hive".to_string(), m.store())])).map_err(|e| e.to_string());
    let bytes = file(g, m)?;
    let (l, _, blocks) = save::unpack(&bytes, Rules::standard()).map_err(|e| e.to_string())?;
    let mind = Mind::restore(&l, None, &blocks["hive"]).map_err(|e| format!("{e:?}"))?;
    if l.story != g.story || l.story_view() != g.story_view() {
        return Err(format!("сюжет после загрузки другой: {:?} вместо {:?}", l.story, g.story));
    }
    if file(&l, &mind)? != bytes {
        return Err("повторная запись другая".into());
    }
    Ok((l, mind))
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
    let mut g = Game::start(Setup { size: a.size, ..Setup::new(seed, &a.rules) }, a.rules.clone()).expect("обычные настройки подходят");
    for _ in 1..a.people {
        g.join().expect("в партии есть место");
    }
    if a.siege > 0 {
        besiege(&mut g, a.siege, a.rounds);
    }
    let mut mind = Mind::new(&g);
    let mut bots: Vec<Pilot> = (0..a.people).map(|_| Pilot::new(a.style, a.prep)).collect();
    let mut r = Row { seed, at: vec![(Stage::Gather, 0.0)], end: 0.0, flown: 0, stalls: 0, cause: None, place: String::new(), plan: String::new(), warm: 0.0, left: String::new(), broken: false };
    let (mut n, mut top) = (0u32, 0.0f32);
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
                if a.circle && matches!(g.stage(), Stage::Ready | Stage::Siege | Stage::Board) { circle(&g, k) } else { b.drive(&g, k, DT, &mates) }
            })
            .collect();
        if let Some(k) = (0..a.people).rfind(|k| g.players[*k].up()) {
            (r.plan, r.place) = (bots[k].plan(), place(&g, k));
        }
        let was = g.stage();
        if a.leave > 0.0 && a.people > 1 && g.time >= a.leave && g.players[1].away.is_none() && g.players[1].up() {
            g.leave(1, false);
        }
        g.step(DT, &all);
        if !a.calm {
            mind.tick(&mut g);
        }
        g.events.clear();
        g.fx.clear();
        let now = g.stage();
        top = top.max(g.story.warm);
        r.stalls += u32::from(was == Stage::Siege && now == Stage::Ready);
        if now != was && !r.at.iter().any(|x| x.0 == now) {
            r.at.push((now, g.time));
        }
        n += 1;
        if a.saves && g.end.is_none() && (now != was || n.is_multiple_of(1200)) {
            match reload(&g, &mind) {
                Ok(x) => (g, mind) = x,
                Err(e) => {
                    r.plan = format!("СОХРАНЕНИЕ на {:.0} с, этап {}: {e}", g.time, stage_name(now));
                    r.broken = true;
                    break;
                }
            }
        }
        if a.log && n.is_multiple_of(100) {
            for (k, p) in g.players.iter().enumerate() {
                println!("{:5.0} {} {k}: {} «{}» hp {:.0} вода {:.0} силы {:.0} груз {:.0}, гонятся {}, {}", g.time, stage_name(now), place(&g, k), p.log.back().map_or("", |l| l.1.as_str()), p.hp, p.water, p.stamina, p.kg(&g.rules), g.horde.hunted(), bots[k].plan());
            }
        }
    }
    r.end = g.time;
    r.flown = g.story.flown.iter().filter(|f| **f).count();
    r.cause = if r.flown == 0 { g.players[0].health.cause.filter(|_| g.end.is_some()) } else { None };
    r.warm = top;
    let v = g.story_view().expect("режим «Самолёт»");
    r.left = format!("убито {}, патронов {}, поставлено {:?}, на полосе {}", g.kills(), g.players[0].has(Item::Ammo545), g.story.fitted, v.litter());
    r
}

fn median(mut v: Vec<f32>) -> f32 {
    v.sort_by(f32::total_cmp);
    v.get(v.len() / 2).copied().unwrap_or(f32::NAN)
}

fn main() {
    let mut words: Vec<String> = std::env::args().skip(1).collect();
    let on = |words: &mut Vec<String>, name: &str| words.iter().position(|w| w == name).map(|i| words.remove(i)).is_some();
    let check = on(&mut words, "--check");
    let saves = on(&mut words, "--saves");
    let (calm, walls, lamps, log) = (on(&mut words, "--calm"), on(&mut words, "--walls"), on(&mut words, "--lamps"), on(&mut words, "--log"));
    let round = on(&mut words, "--circle");
    let mut flag = |name: &str| words.iter().position(|w| w == name).map(|i| words.drain(i..=i + 1).nth(1).expect("после ключа нужно значение"));
    let num = |v: Option<String>, d: f32| v.map_or(d, |v| v.parse().expect("после ключа нужно число"));
    let rules = flag("--data").map_or_else(Rules::standard, |d| Rules::load(std::path::Path::new(&d)).expect("правила из папки"));
    let style = if flag("--style").as_deref() == Some("careful") { Style::Careful } else { Style::Bold };
    let size = citygen::SIZES[num(flag("--size"), 1.0) as usize];
    let a = Args { size, siege: num(flag("--siege"), 0.0) as u32, rounds: num(flag("--rounds"), 150.0) as u32, circle: round, people: num(flag("--people"), 1.0) as usize, style, calm, days: num(flag("--days"), if calm { 2.0 } else { 6.0 }), prep: Prep { walls, lamps, stock: num(flag("--stock"), 0.0) }, log, saves, leave: num(flag("--leave"), 0.0), rules };
    let threads = num(flag("--threads"), 4.0) as usize;
    let pos: Vec<u64> = words.iter().map(|v| v.parse().expect("сиды — целые числа")).collect();
    let (from, count) = (pos.first().copied().unwrap_or(1), pos.get(1).copied().unwrap_or(16));
    let (next, rows) = (AtomicU64::new(from), Mutex::new(vec![]));
    if check {
        let bad = AtomicU64::new(0);
        std::thread::scope(|s| {
            for _ in 0..threads {
                s.spawn(|| {
                    loop {
                        let seed = next.fetch_add(1, Ordering::Relaxed);
                        if seed >= from + count {
                            return;
                        }
                        let g = Game::start(Setup { size: a.size, ..Setup::new(seed, &a.rules) }, a.rules.clone()).expect("обычные настройки подходят");
                        let v = sim::survey::survey(&g);
                        bad.fetch_add(!v.is_empty() as u64, Ordering::Relaxed);
                        v.iter().for_each(|b| println!("сид {seed}: {b}"));
                    }
                });
            }
        });
        let bad = bad.into_inner();
        println!("городов {count}, с ошибками {bad}");
        std::process::exit((bad > 0) as i32);
    }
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
        let what = if r.broken { r.plan.clone() } else if r.flown > 0 { format!("улетели {}", r.flown) } else { format!("{} у «{}», лучший прогрев {:.0}%, {}, {}", r.cause.map_or("не успел", Cause::name), r.place, r.warm * 100.0, r.left, r.plan) };
        println!("сид {:3}: {:4.0} с ({:.2} сут), заглох {}, {}; {what}", r.seed, r.end, r.end / DAY, r.stalls, steps.join(", "));
    }
    let won = rows.iter().filter(|r| r.flown > 0).count();
    println!("улетели {won} из {}", rows.len());
    let all = [Stage::Clear, Stage::Ready, Stage::Siege, Stage::Board, Stage::Flown];
    for s in all {
        let t: Vec<f32> = rows.iter().filter_map(|r| r.at.iter().find(|x| x.0 == s).map(|x| x.1)).collect();
        println!("  до этапа «{}» дошли {}, обычно к {:.0} с", stage_name(s), t.len(), median(t));
    }
    std::process::exit((calm && won < rows.len() || rows.iter().any(|r| r.broken)) as i32);
}
