//! Охота без графики: выживший-программа против улья.
//! run <seed> <минут> <claude|qwen|none> <ускорение>
use sim::{game::*, hive::*, world::*};
use std::time::*;

struct Bot { path: Vec<u32>, goal: u32, stuck: f32, last: V3, bad: std::collections::HashSet<Cell>, hide: f32, press: f32 }

fn next_goal(g: &Game, bot: &Bot) -> Option<(Cell, bool)> {
    let want = |i: Item| g.loot.iter().filter(|(c, v)| v.contains(&i) && !bot.bad.contains(*c)).map(|x| *x.0).min_by_key(|c| (dist(mid(*c), g.me.p) * 10.0) as i32);
    let m = &g.me;
    if m.water < 35.0 && m.has(Item::Water) == 0 { if let Some(c) = want(Item::Water) { return Some((c, false)); } }
    if m.food < 30.0 && m.has(Item::Can) == 0 { if let Some(c) = want(Item::Can) { return Some((c, false)); } }
    if m.weapon.is_none() { if let Some(c) = want(Item::Knife) { return Some((c, false)); } }
    for (k, (i, n)) in NEED.iter().enumerate() { if g.parts[k] + m.has(*i) < *n { return want(*i).map(|c| (c, false)); } }
    Some((g.c.car, true))
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let arg = |i: usize, d: &str| a.get(i).cloned().unwrap_or(d.into());
    let (seed, mins, who, fast) = (arg(1, "1").parse().unwrap(), arg(2, "20").parse::<f32>().unwrap(), arg(3, "none"), arg(4, "1").parse::<f32>().unwrap());
    let mut g = Game::new(seed);
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../hive");
    let mut mind = match who.as_str() { "claude" => Some(Mind::new(Link::Files(dir), &g)), "qwen" => Some(Mind::new(Link::Qwen(vec![8099, 8003]), &g)), _ => None };
    let mut bot = Bot { path: vec![], goal: NONE, stuck: 0.0, last: [0.0; 3], bad: Default::default(), hide: 0.0, press: 0.0 };
    let (mut spent, mut worst, mut steps) = (Duration::ZERO, Duration::ZERO, 0u32);
    let (mut spotted, mut was) = (0, false);
    let t0 = Instant::now();
    let dt = 1.0 / 30.0;
    let mut shown = String::new();
    println!("старт {}, машина {}, ключи в здании {} этаж {}", g.spot(g.c.start), g.spot(g.c.car), g.key_at.0 + 1, g.key_at.1);
    while g.time < mins * 60.0 && g.end.is_none() {
        let mut i = Input { yaw: g.me.yaw, pitch: 0.0, ..Default::default() };
        let danger = g.bodies.iter().filter(|b| b.mode == Mode::Chase && b.alive()).map(|b| dist(b.p, g.me.p)).fold(99.0, f32::min);
        if g.me.food < 40.0 && g.me.has(Item::Can) > 0 { i.item = Some(Item::Can) } else if g.me.water < 50.0 && g.me.has(Item::Water) > 0 { i.item = Some(Item::Water) }
        else if g.me.hp < 60.0 && g.me.has(Item::Medkit) > 0 { i.item = Some(Item::Medkit) } else if g.me.hp < 75.0 && g.me.has(Item::Bandage) > 0 { i.item = Some(Item::Bandage) }
        bot.press -= dt;
        if let Some((c, car)) = next_goal(&g, &bot) {
            let at = [mid(c)[0], c[1] as f32 + 0.5, mid(c)[2]];
            let e = g.me.eye();
            let near = dist(e, at) < 2.6 && g.target().is_some_and(|t| if car { g.at_car(t.0) } else { t.0 == c || t.0 == [c[0], c[1] + 1, c[2]] });
            let aim = |i: &mut Input, p: V3| { let v = [p[0] - e[0], p[1] - e[1], p[2] - e[2]]; i.yaw = (-v[0]).atan2(-v[2]); i.pitch = v[1].atan2((v[0] * v[0] + v[2] * v[2]).sqrt()); };
            let Some(here) = g.nav.snap(cell(g.me.p)) else { println!("[{:4.0} с] бот вне путей {:?}", g.time, g.me.p); g.me.p[1] += 1.0; g.step(dt, &i); continue };
            let goal = [(1, 0), (-1, 0), (0, 1), (0, -1), (2, 0), (0, 4), (-1, 1), (2, 1)].iter().flat_map(|(x, z)| [0, -1].map(|y| [c[0] + x, c[1] + y, c[2] + z])).filter_map(|c| g.nav.at(c)).find(|&n| g.links[n as usize] != FAR);
            let Some(goal) = goal else { bot.bad.insert(c); continue };
            if near || (here == goal && dist(e, at) < 3.0) {
                aim(&mut i, at);
                i.hold = near; i.press = near && bot.press <= 0.0;
                if i.press { bot.press = 0.4 }
                bot.stuck += dt;
                if bot.stuck > 25.0 { bot.bad.insert(c); bot.stuck = 0.0; }
            } else {
                if bot.goal != goal || bot.path.is_empty() || bot.stuck > 2.0 {
                    let f = g.nav.field(goal, FAR - 1);
                    let mut p = vec![]; let mut k = here;
                    while f[k as usize] != 0 && f[k as usize] != FAR { k = *g.nav.near[k as usize].iter().filter(|n| **n != NONE).min_by_key(|n| f[**n as usize]).unwrap(); p.push(k); }
                    p.reverse(); bot.path = p; bot.goal = goal;
                    if bot.stuck > 2.0 { i.jump = true; bot.stuck = 0.0; }
                }
                if let Some(&n) = bot.path.last() {
                    let t = mid(g.nav.cells[n as usize]);
                    aim(&mut i, [t[0], e[1], t[2]]);
                    if (t[0] - g.me.p[0]).abs() + (t[2] - g.me.p[2]).abs() < 0.35 { bot.path.pop(); }
                    i.go = [0.0, 1.0];
                    i.run = danger < 20.0 || (g.me.stamina > 70.0 && bot.path.len() > 80 && g.time as i32 % 3 == 0);
                    if g.target().is_some_and(|t| t.1 == B::Locked) { i.hold = true; i.go = [0.0; 2]; bot.stuck = 0.0; }
                    if g.target().is_some_and(|t| t.1 == B::Door) && bot.press <= 0.0 { i.press = true; bot.press = 0.4; }
                }
                bot.stuck = if dist(bot.last, g.me.p) < 0.02 { bot.stuck + dt } else { 0.0 };
                bot.last = g.me.p;
            }
            if danger < 2.0 && g.me.swing <= 0.0 {
                if let Some(b) = g.bodies.iter().filter(|b| b.alive()).min_by(|a, b| dist(a.p, g.me.p).total_cmp(&dist(b.p, g.me.p))) { let p = b.p; aim(&mut i, [p[0], p[1] + 1.1, p[2]]); i.attack = true; }
            }
        }
        let _ = bot.hide;
        let t = Instant::now();
        g.step(dt, &i);
        if let Some(m) = &mut mind {
            m.tick(&mut g);
            if !m.thought.is_empty() && m.thought != shown {
                shown = m.thought.clone();
                println!("[{:4.0} с] УЛЕЙ думал {:.0} с: {}\n      приказы: {}\n      голос: {}", g.time, m.took, m.thought, m.orders.join("; "), m.voice.take().unwrap_or_default());
            }
        } else { for e in std::mem::take(&mut g.events) { println!("[{:4.0} с] {e:?}", g.time); } }
        let e = t.elapsed(); spent += e; worst = worst.max(e); steps += 1;
        if (g.hunted() > 0) != was { was = !was; if was { spotted += 1; println!("[{:4.0} с] ПОГОНЯ {}  hp {:.0}", g.time, g.spot(cell(g.me.p)), g.me.hp); } else { println!("[{:4.0} с] оторвался {}  hp {:.0}", g.time, g.spot(cell(g.me.p)), g.me.hp); } }
        g.fx.clear();
        while let Some((t, s)) = g.log.pop_front() { println!("[{t:4.0} с] · {s}"); }
        if mind.is_some() { let due = g.time / fast; let now = t0.elapsed().as_secs_f32(); if due > now { std::thread::sleep(Duration::from_secs_f32(due - now)); } }
    }
    println!("ИТОГ {:?} за {:.0} с, hp {:.0}, еда {:.0}, вода {:.0}, детали {:?}, погонь {spotted}, убито {}, шаг в среднем {:?}, худший {:?}", g.end, g.time, g.me.hp, g.me.food, g.me.water, g.parts, g.kills, spent / steps.max(1), worst);
}
