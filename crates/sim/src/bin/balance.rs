//! Баланс без графики.
//! `balance loot <сидов>` — что лежит в городе и как редко.
//! `balance find <сидов> <вещь> [папка]` — сколько ящиков обыскать до первой такой вещи, начав в случайном доме. Вещь по имени в коде, например Backpack. Папка — свои data/*.ron вместо встроенных.
//! `balance live <сидов> <суток>` — сколько проживают осторожный и рисковый боты, что находят и от чего гибнут.
//! С переменными ONLY=<сид> и TRACE=1 печатает дневник одной партии.
use citygen::Kind;
use sim::scout::{Scout, Style};
use sim::*;

const DAY: f32 = 24.0 * HOUR;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let num = |i: usize, d: u64| a.get(i).map_or(d, |s| s.parse().unwrap_or_else(|_| panic!("аргумент {i} должен быть числом")));
    match a.get(1).map(String::as_str) {
        Some("loot") => loot(num(2, 4)),
        Some("find") => find(num(2, 8), a.get(3).map_or("Backpack", String::as_str), a.get(4).map(String::as_str)),
        Some("live") => live(num(2, 8), num(3, 10) as f32),
        _ => println!("balance loot <сидов> | balance find <сидов> <вещь> [папка] | balance live <сидов> <суток>"),
    }
}

/// Считает на каждом сиде в своём потоке, не больше четырёх сразу.
fn each<T: Send>(seeds: u64, f: impl Fn(u64) -> T + Sync) -> Vec<T> {
    let next = std::sync::atomic::AtomicU64::new(1);
    let out = std::sync::Mutex::new(vec![]);
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                loop {
                    let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if k > seeds {
                        return;
                    }
                    let r = f(k);
                    out.lock().expect("список итогов").push((k, r));
                }
            });
        }
    });
    let mut v = out.into_inner().expect("список итогов");
    v.sort_by_key(|x| x.0);
    v.into_iter().map(|x| x.1).collect()
}

/// Места, где оружию положено лежать: полиция, войсковая часть и тайники (L-05).
fn armed(k: Kind, t: citygen::Theme) -> bool {
    matches!(k, Kind::Police | Kind::Army) || t == citygen::Theme::Stash
}

fn loot(seeds: u64) {
    // Всего ящиков, ящиков вне оружейных мест, штук каждой вещи всего и вне этих мест, пустых.
    let rows = each(seeds, |seed| {
        let g = Game::new(seed);
        let (mut all, mut out) = ([0.0f32; ITEMS], [0.0f32; ITEMS]);
        let (mut boxes, mut empty) = (0, 0);
        let mut kinds: Vec<(String, u32)> = vec![];
        // Стволы по местам: оружейная части, остальная часть, участки полиции, тайники, всё прочее. И сколько их в каждом участке.
        let mut guns = [0u32; 5];
        let posts: Vec<usize> = g.c.places.iter().filter(|p| p.kind == Kind::Police).map(|p| g.loot.iter().filter(|(c, _)| p.r.has(c[0], c[2])).map(|(_, v)| v.iter().filter(|i| g.rules.weapon(**i).is_some_and(|w| w.gun())).count()).sum()).collect();
        for (c, k, t) in &g.c.boxes {
            let v = &g.loot[c];
            let at = match k {
                Kind::Army if g.c.w.get(*c) == world::B::Locker => 0,
                Kind::Army => 1,
                _ if g.c.place_at(*c).is_some_and(|i| g.c.places[i].kind == Kind::Police) => 2,
                _ if *t == citygen::Theme::Stash => 3,
                _ => 4,
            };
            guns[at] += v.iter().filter(|i| g.rules.weapon(**i).is_some_and(|w| w.gun())).count() as u32;
            empty += u32::from(v.is_empty());
            let name = format!("{k:?}/{:?}", g.c.w.get(*c));
            match kinds.iter_mut().find(|x| x.0 == name) {
                Some(x) => x.1 += 1,
                None => kinds.push((name, 1)),
            }
            for i in v {
                all[*i as usize] += (g.rules.item(*i).pack as f32 + 1.0) / 2.0;
                if !armed(*k, *t) {
                    out[*i as usize] += (g.rules.item(*i).pack as f32 + 1.0) / 2.0;
                }
            }
            boxes += u32::from(!armed(*k, *t));
        }
        (g.c.boxes.len() as u32, boxes, empty, all, out, kinds, guns, posts)
    });
    let n = rows.len() as f32;
    let avg = |f: &dyn Fn(usize) -> f32| (0..rows.len()).map(f).sum::<f32>() / n;
    let total = avg(&|r| rows[r].0 as f32);
    let plain = avg(&|r| rows[r].1 as f32);
    println!("ящиков {total:.0}, вне оружейных мест {plain:.0}, пустых {:.0}%", avg(&|r| rows[r].2 as f32) / total * 100.0);
    println!("{:<24} {:>8} {:>12} {:>14}", "вещь", "в городе", "вне оружейных", "ящиков на штуку");
    let r = Rules::standard();
    for i in ALL_ITEMS {
        let all = avg(&|k| rows[k].3[i as usize]);
        let out = avg(&|k| rows[k].4[i as usize]);
        println!("{:<24} {all:>8.1} {out:>12.1} {:>14.0}", r.item(i).name.base(), plain / out.max(0.01));
    }
    let sum = |f: &dyn Fn(Item) -> bool, col: usize| ALL_ITEMS.into_iter().filter(|i| f(*i)).map(|i| avg(&|k| if col == 0 { rows[k].3[i as usize] } else { rows[k].4[i as usize] })).sum::<f32>();
    let gun = |i: Item| r.weapon(i).is_some_and(|w| w.gun());
    let round = |i: Item| r.rounds[i as usize].is_some();
    println!("патронов всего {:.0}, вне оружейных мест один на {:.0} ящиков", sum(&round, 0), plain / sum(&round, 1));
    println!("огнестрела всего {:.1}, вне оружейных мест {:.1}, автоматов и пулемётов {:.1}", sum(&gun, 0), sum(&gun, 1), sum(&|i| matches!(i, Item::Rifle | Item::MachineGun), 0));
    println!("стволов на город: оружейная {:.1}, остальная часть {:.1}, полиция {:.1} (участков {:.1}), тайники {:.1}, прочий город {:.1}", avg(&|k| rows[k].6[0] as f32), avg(&|k| rows[k].6[1] as f32), avg(&|k| rows[k].6[2] as f32), avg(&|k| rows[k].7.len() as f32), avg(&|k| rows[k].6[3] as f32), avg(&|k| rows[k].6[4] as f32));
    println!("по сидам:\n{}", rows.iter().map(|r| format!("{:?}, участки {:?}", r.6, r.7)).collect::<Vec<_>>().join("\n"));
    let mut kinds: Vec<(String, u32)> = rows[0].5.clone();
    kinds.sort_by_key(|k| std::cmp::Reverse(k.1));
    println!("ящики на сиде 1: {}", kinds.iter().map(|k| format!("{} {}", k.0, k.1)).collect::<Vec<_>>().join(", "));
}

fn find(seeds: u64, name: &str, data: Option<&str>) {
    let item = ALL_ITEMS.into_iter().find(|i| format!("{i:?}") == name).unwrap_or_else(|| panic!("нет вещи {name}"));
    let rules = data.map_or_else(Rules::standard, |d| Rules::load(d.as_ref()).expect("данные из папки"));
    // Штук в городе и номера первого ящика с вещью: из ста разных домов обыскивают ближайшие ящики подряд.
    let rows = each(seeds, |seed| {
        let g = Game::start(Setup::new(seed, &rules), rules.clone()).expect("обычные настройки подходят");
        let boxes: Vec<world::Cell> = g.c.boxes.iter().map(|b| b.0).filter(|b| !g.c.guarded.contains(b)).collect();
        let n: usize = g.loot.values().flatten().filter(|i| **i == item).count();
        let firsts: Vec<usize> = (0..100)
            .map(|k| {
                let s = boxes[k * boxes.len() / 100];
                let mut near = boxes.clone();
                near.sort_by_key(|b| ((b[0] - s[0]).pow(2) + (b[2] - s[2]).pow(2) + (b[1] - s[1]).pow(2) * 9, *b));
                near.iter().position(|b| g.loot[b].contains(&item)).map_or(usize::MAX, |i| i + 1)
            })
            .collect();
        (boxes.len(), n, firsts)
    });
    let k = rows.len();
    let (boxes, n) = (rows.iter().map(|r| r.0).sum::<usize>() / k, rows.iter().map(|r| r.1).sum::<usize>() as f32 / k as f32);
    let mut f: Vec<usize> = rows.iter().flat_map(|r| r.2.iter().copied()).collect();
    f.sort_unstable();
    let by = |n: usize| f.iter().filter(|x| **x <= n).count() as f32 / f.len() as f32 * 100.0;
    println!("{}: {n:.1} на город, один на {:.0} ящиков из {boxes}", rules.item(item).name.base(), boxes as f32 / n.max(0.01));
    println!("первый в половине случаев не дальше {} ящиков; за 30 ящиков находят {:.0}%, за 60 {:.0}%, за 100 {:.0}%", f[f.len() / 2], by(30), by(60), by(100));
    println!("по городам: {:?}", rows.iter().map(|r| r.1).collect::<Vec<_>>());
}

/// Одна партия бота.
struct Life {
    days: f32,
    cause: Option<Cause>,
    /// Найдено еды и воды по суткам, доли дневной нормы.
    food: Vec<f32>,
    water: Vec<f32>,
    boxes: Vec<u32>,
    chases: u32,
    kills: u32,
    /// Набрано из крана и реки, доли дневной нормы за всю жизнь.
    drawn: f32,
    /// Когда нашёл рюкзак, сутки.
    pack: Option<f32>,
}

/// Сколько чего у первого игрока.
fn bag(g: &Game) -> [u32; ITEMS] {
    ALL_ITEMS.map(|i| g.players[0].has(i))
}
fn play(seed: u64, style: Style, days: f32) -> Life {
    let mut g = Game::new(seed);
    let mut bot = Scout::new(style);
    let n = days.ceil() as usize + 1;
    let mut l = Life { days: 0.0, cause: None, food: vec![0.0; n], water: vec![0.0; n], boxes: vec![0; n], chases: 0, kills: 0, drawn: 0.0, pack: None };
    let (eat, drink) = (g.rules.needs.hunger * DAY, g.rules.needs.thirst * DAY);
    let trace = std::env::var("TRACE").is_ok();
    let (mut was, mut hunted) = (bag(&g), false);
    while g.end.is_none() && g.time < days * DAY {
        let i = bot.drive(&g, 0, 0.05);
        let job = g.players[0].act.map(|a| a.job);
        let fill = matches!(job, Some(Job::Fill(_)));
        let clean = matches!(job, Some(Job::Use(Item::Burner | Item::Tablets)));
        g.step(0.05, &[i]);
        g.fx.clear();
        g.events.clear();
        let day = (g.time / DAY) as usize;
        let me = &g.players[0];
        for it in ALL_ITEMS {
            let more = me.has(it).saturating_sub(was[it as usize]) as f32;
            let s = g.rules.item(it);
            if more > 0.0 && fill {
                l.drawn += more * s.water / drink;
            } else if more > 0.0 && clean {
                // Очистка превращает сырую воду в чистую, это не находка.
            } else if more > 0.0 {
                // Испорченное не считается.
                if me.things().filter(|t| t.item == it).last().is_some_and(|t| t.rotten(g.time)) {
                    continue;
                }
                l.food[day] += more * s.food / eat;
                l.water[day] += more * s.water / drink;
            }
        }
        if l.pack.is_none() && me.has(Item::Backpack) > 0 {
            l.pack = Some(g.time / DAY);
        }
        was = bag(&g);
        l.boxes[day] = g.opened.len() as u32 - l.boxes[..day].iter().sum::<u32>();
        let now = g.horde.hunting(0) > 0;
        l.chases += u32::from(now && !hunted);
        hunted = now;
        if trace {
            while let Some((t, s)) = g.players[0].log.pop_front() {
                let s = lang::read(&s);
                let me = &g.players[0];
                println!("[{:.2} сут, {:4.1} ч] {s}  | hp {:.0} еда {:.0} вода {:.0} устал {:.0} погоня {now}", t / DAY, g.clock, me.hp, me.food, me.water, me.tired);
            }
        }
    }
    l.days = g.time / DAY;
    l.cause = if g.end.is_some() { g.players[0].health.cause } else { None };
    l.kills = g.kills();
    l
}

fn live(seeds: u64, days: f32) {
    for (style, name) in [(Style::Careful, "осторожный"), (Style::Bold, "рисковый")] {
        if let Ok(s) = std::env::var("ONLY") {
            let l = play(s.parse().expect("номер сида"), style, days);
            println!("{name}: {:.1} сут, {}", l.days, l.cause.map_or("дожил", |c| c.name().base()));
            continue;
        }
        let v = each(seeds, |s| play(s, style, days));
        println!("== {name}, сидов {seeds}, до {days:.0} суток");
        for (k, l) in v.iter().enumerate() {
            println!("сид {:2}: {:4.1} сут, {}, ящиков {}, погонь {}, убито {}", k + 1, l.days, l.cause.map_or("дожил", |c| c.name().base()), l.boxes.iter().sum::<u32>(), l.chases, l.kills);
        }
        let mut d: Vec<f32> = v.iter().map(|l| l.days).collect();
        d.sort_by(f32::total_cmp);
        println!("медиана {:.1} сут, от {:.1} до {:.1}", d[d.len() / 2], d[0], d[d.len() - 1]);
        // Доли нормы считаются по полным суткам жизни.
        let share = |f: &dyn Fn(&Life) -> &Vec<f32>, from: usize, to: usize| {
            let x: Vec<f32> = v.iter().flat_map(|l| (from..to).filter(|d| (*d as f32 + 1.0) <= l.days).map(|d| f(l)[d])).collect();
            (x.iter().sum::<f32>() / x.len().max(1) as f32 * 100.0, x.len())
        };
        for (from, to) in [(0, 3), (3, 6), (6, 9)] {
            let (f, n) = share(&|l| &l.food, from, to);
            let (w, _) = share(&|l| &l.water, from, to);
            if n > 0 {
                println!("сутки {}–{to}: найдено еды {f:.0}% нормы, воды {w:.0}% (по {n} прожитым суткам)", from + 1);
            }
        }
        println!("рюкзак нашли {} из {}: {}", v.iter().filter(|l| l.pack.is_some()).count(), v.len(), v.iter().filter_map(|l| l.pack).map(|d| format!("{d:.1}")).collect::<Vec<_>>().join(", "));
        println!("из крана и реки в среднем {:.1} дневной нормы воды за жизнь", v.iter().map(|l| l.drawn).sum::<f32>() / v.len() as f32);
        let mut why: Vec<(&str, usize)> = vec![];
        for l in &v {
            let c = l.cause.map_or("дожил", |c| c.name().base());
            match why.iter_mut().find(|w| w.0 == c) {
                Some(w) => w.1 += 1,
                None => why.push((c, 1)),
            }
        }
        why.sort_by_key(|w| std::cmp::Reverse(w.1));
        println!("гибель: {}", why.iter().map(|w| format!("{} {}", w.0, w.1)).collect::<Vec<_>>().join(", "));
    }
}
