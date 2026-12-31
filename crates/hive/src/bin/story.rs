//! Проходит сюжет «Самолёт» ботом от первой секунды до взлёта и меряет каждый этап.
//! story <первый сид> <сколько сидов> [--people 1] [--style bold|careful] [--calm] [--days 6] [--size 0..2] [--walls] [--lamps] [--stock секунд] [--density 1.0] [--level 0..2] [--arm] [--police] [--person] [--threads 4] [--log] [--saves] [--leave секунда] [--data папка]
//! --siege 1 — начать с осады в этот день: всё собрано, в руках автомат, --rounds 150 патронов; --circle — в осаде не стоять у винта, а водить толпу вокруг.
//! story <первый сид> <сколько> --check — только места: есть ли всё из списка и дойти ли до него. Полминуты на 60 сидов.
//! --person — руки и глаза обычного игрока: угол обзора, промахи, задержка (sim::person). Без него бот видит всё и не промахивается.
//! --density — плотность улья, как в меню. --level — сложность: 0 лёгкая, 1 обычная, 2 тяжёлая.
//! --calm — без зомби: проверка, что всё нужное есть и до него можно дойти. Код возврата 1, если хоть одна такая партия не долетела.
use hive::Mind;
use sim::pilot::{Pilot, Prep};
use sim::scout::Style;
use sim::*;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use world::*;

const DAY: f32 = 24.0 * HOUR;
/// Шаг как в настоящей партии: `net::HZ` раз в секунду.
const DT: f32 = 1.0 / 30.0;

#[derive(Clone)]
struct Args {
    people: usize,
    style: Style,
    calm: bool,
    person: bool,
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
    /// Плотность улья: 1 обычная.
    density: f32,
    level: Difficulty,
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
    mob: Mob,
}

/// Кто пришёл к самолёту, пока грелся мотор.
#[derive(Default)]
struct Mob {
    /// Номера тел, которые были не дальше 25 клеток от корпуса.
    came: std::collections::HashSet<usize>,
    /// Самое большое число живых разом не дальше 25 и не дальше 70 клеток.
    close: usize,
    wide: usize,
    /// То же по десятым долям прогрева: сколько разом в 25 и в 70 клетках.
    by: [[usize; 2]; 10],
    /// Сколько убили люди с запуска мотора и сколько секунд мотор работал.
    kills: u32,
    secs: f32,
}
impl Mob {
    fn look(&mut self, g: &Game) {
        let at = mid(g.c.field.plane.0);
        let (mut close, mut wide) = (0, 0);
        for (i, b) in g.horde.bodies.iter().enumerate().filter(|(_, b)| b.alive() && !b.asleep) {
            let d = math::hypot(b.p[0] - at[0], b.p[2] - at[2]);
            wide += usize::from(d < 70.0);
            if d < 25.0 {
                close += 1;
                self.came.insert(i);
            }
        }
        (self.close, self.wide) = (self.close.max(close), self.wide.max(wide));
        let by = &mut self.by[((g.story.warm * 10.0) as usize).min(9)];
        *by = [by[0].max(close), by[1].max(wide)];
    }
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

/// Тела в двенадцати клетках: сколько, какие и далеко ли ближнее.
fn close(g: &Game, k: usize) -> String {
    let me = g.players[k].p;
    let near: Vec<_> = g.horde.bodies.iter().filter(|b| b.alive() && dist(b.p, me) < 12.0).collect();
    let of = |b: Breed| near.iter().filter(|x| x.breed == b).count();
    format!("{} (солдат {}, быстрых {}), ближнее {:.1}, погоня {}", near.len(), of(Breed::Soldier), of(Breed::Fresh), near.iter().map(|b| dist(b.p, me)).fold(99.0, f32::min), near.iter().filter(|b| b.mode == Mode::Chase).count())
}

fn play(seed: u64, a: &Args) -> Row {
    let mut g = Game::start(Setup { size: a.size, density: a.density, difficulty: a.level, ..Setup::new(seed, &a.rules) }, a.rules.clone()).expect("обычные настройки подходят");
    for _ in 1..a.people {
        g.join().expect("в партии есть место");
    }
    if a.siege > 0 {
        besiege(&mut g, a.siege, a.rounds);
    }
    let mut mind = Mind::new(&g);
    let mut bots: Vec<Pilot> = (0..a.people).map(|_| Pilot::new(a.style, a.prep)).collect();
    if a.person {
        bots.iter_mut().enumerate().for_each(|(k, b)| b.scout.person = Some(sim::person::Person::new(seed * 4 + k as u64)));
    }
    let mut r = Row { seed, at: vec![(Stage::Gather, 0.0)], end: 0.0, flown: 0, stalls: 0, cause: None, place: String::new(), plan: String::new(), warm: 0.0, left: String::new(), broken: false, mob: Mob::default() };
    let (mut n, mut top) = (0u32, 0.0f32);
    // Где стоит первый и с какого времени: залез туда, куда толпе не добраться, и стоит там сутками.
    let mut perch = (cell(g.players[0].p), 0.0f32);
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
        if cell(g.players[0].p) != perch.0 || g.horde.hunting(0) < 10 {
            perch = (cell(g.players[0].p), g.time);
        } else if g.time - perch.1 > 300.0 {
            r.plan = "сидит там, куда зомби не достают".into();
            break;
        }
        let was = g.stage();
        if a.leave > 0.0 && a.people > 1 && g.time >= a.leave && g.players[1].away.is_none() && g.players[1].up() {
            g.leave(1, false);
        }
        let hp: Vec<f32> = g.players.iter().map(|p| p.hp).collect();
        g.step(DT, &all);
        if !a.calm {
            mind.tick(&mut g);
        }
        g.events.clear();
        g.fx.clear();
        let now = g.stage();
        top = top.max(g.story.warm);
        if now == Stage::Siege {
            if r.mob.secs == 0.0 {
                r.mob.kills = g.kills();
            }
            r.mob.secs += DT;
            if n.is_multiple_of(15) {
                r.mob.look(&g);
            }
        }
        r.stalls += u32::from(was == Stage::Siege && now == Stage::Ready);
        if now != was && !r.at.iter().any(|x| x.0 == now) {
            r.at.push((now, g.time));
        }
        n += 1;
        if a.saves && g.end.is_none() && (now != was || n.is_multiple_of(1800)) {
            match reload(&g, &mind) {
                Ok(x) => (g, mind) = x,
                Err(e) => {
                    r.plan = format!("СОХРАНЕНИЕ на {:.0} с, этап {}: {e}", g.time, stage_name(now));
                    r.broken = true;
                    break;
                }
            }
        }
        if a.log {
            // Каждый удар отдельной строкой: видно, от чего бот гибнет.
            for (k, p) in g.players.iter().enumerate().filter(|(k, p)| hp[*k] - p.hp > 4.0) {
                println!("{:7.1} УДАР {k}: -{:.0}, осталось {:.0}, {}; в руках {:?}, сидит {}, бежит {}, силы {:.0}, дело {:?}, {}; рядом {}", g.time, hp[k] - p.hp, p.hp, place(&g, k), p.weapon, all[k].crouch, all[k].run, p.stamina, p.act.map(|a| a.job), bots[k].plan(), close(&g, k));
            }
        }
        if a.log && n.is_multiple_of(if now == Stage::Gather { 150 } else { 30 }) {
            for (k, p) in g.players.iter().enumerate() {
                println!("{:5.0} {} {k}: {} «{}» hp {:.0} вода {:.0} силы {:.0} груз {:.0} патронов {}, гонятся {}, {}; рядом {}", g.time, stage_name(now), place(&g, k), p.log.back().map_or("", |l| l.1.as_str()), p.hp, p.water, p.stamina, p.kg(&g.rules), p.has(Item::Ammo545), g.horde.hunted(), bots[k].plan(), close(&g, k));
            }
        }
    }
    r.end = g.time;
    r.flown = g.story.flown.iter().filter(|f| **f).count();
    r.cause = if r.flown == 0 { g.players[0].health.cause.filter(|_| g.end.is_some()) } else { None };
    r.warm = top;
    let v = g.story_view().expect("режим «Самолёт»");
    if r.mob.secs > 0.0 {
        r.mob.kills = g.kills() - r.mob.kills;
    }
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
    let (round, arm, police, person) = (on(&mut words, "--circle"), on(&mut words, "--arm"), on(&mut words, "--police"), on(&mut words, "--person"));
    let mut flag = |name: &str| words.iter().position(|w| w == name).map(|i| words.drain(i..=i + 1).nth(1).expect("после ключа нужно значение"));
    let num = |v: Option<String>, d: f32| v.map_or(d, |v| v.parse().expect("после ключа нужно число"));
    let rules = flag("--data").map_or_else(Rules::standard, |d| Rules::load(std::path::Path::new(&d)).expect("правила из папки"));
    let style = if flag("--style").as_deref() == Some("careful") { Style::Careful } else { Style::Bold };
    let size = citygen::SIZES[num(flag("--size"), 1.0) as usize];
    let a = Args { size, siege: num(flag("--siege"), 0.0) as u32, rounds: num(flag("--rounds"), 150.0) as u32, people: num(flag("--people"), 1.0) as usize, style, calm, person, days: num(flag("--days"), if calm { 2.0 } else { 6.0 }), prep: Prep { walls, lamps, stock: num(flag("--stock"), 0.0), arm, circle: round, police }, density: num(flag("--density"), 1.0), level: [Difficulty::Easy, Difficulty::Normal, Difficulty::Hard][num(flag("--level"), 1.0) as usize], log, saves, leave: num(flag("--leave"), 0.0), rules };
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
                    // Долгий замер видно по ходу: какие города уже посчитаны.
                    eprintln!("сид {seed}: {}, {:.0} с", if r.flown > 0 { "улетел" } else { stage_name(r.at.last().expect("этап есть").0) }, r.end);
                    rows.lock().expect("другой поток не падал").push(r);
                }
            });
        }
    });
    let mut rows = rows.into_inner().expect("потоки закончили");
    rows.sort_by_key(|r| r.seed);
    println!("== {:?}{}, людей {}, {:?}{}", a.style, if a.person { ", руки человека" } else { "" }, a.people, a.prep, if calm { ", без зомби" } else { "" });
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
    let sieges: Vec<&Mob> = rows.iter().map(|r| &r.mob).filter(|m| m.secs > 0.0).collect();
    if !sieges.is_empty() {
        let mid = |f: &dyn Fn(&Mob) -> f32| median(sieges.iter().map(|m| f(m)).collect());
        println!("осад {}: мотор работал {:.0} с, до самолёта дошло {:.0}, разом вплотную {:.0}, разом в 70 клетках {:.0}, убито {:.0}", sieges.len(), mid(&|m| m.secs), mid(&|m| m.came.len() as f32), mid(&|m| m.close as f32), mid(&|m| m.wide as f32), mid(&|m| m.kills as f32));
        for (what, k) in [("в 25 клетках", 0), ("в 70 клетках", 1)] {
            println!("  {what} по десятым прогрева: {}", (0..10).map(|n| format!("{:.0}", mid(&|m| m.by[n][k] as f32))).collect::<Vec<_>>().join(" "));
        }
    }
    std::process::exit((calm && won < rows.len() || rows.iter().any(|r| r.broken)) as i32);
}
