//! Донесение разуму: события, карта вероятностей, здания вокруг важных мест, стаи, что вышло из прошлых приказов.
use lang::t;
use crate::brief::{compass, house, spot, square};
use crate::builtin::top;
use crate::orders::ways;
use crate::know::{Knowledge, center};
use crate::view::View;
use horde::{Event, Task};
use world::*;

/// Больше событий в одно донесение не помещается: старые уже на карте знаний.
const EVENTS: usize = 16;
/// Сколько зданий назвать: самых вероятных и соседних с последними вестями.
const LIKELY: usize = 12;
const AROUND: usize = 12;

/// Что добавить к карте знаний: память самого разума.
pub struct Memory<'a> {
    pub n: u32,
    /// Сколько секунд прошло с прошлого донесения.
    pub passed: Option<f32>,
    pub notes: &'a str,
    /// Приказы, которые не приняты, с причиной.
    pub refused: &'a [String],
}

pub fn report(v: &View, k: &Knowledge, events: &[(f32, Event)], m: &Memory) -> String {
    let ago = |t: f32| (v.time - t).max(0.0) as i32;
    let many = v.taken.len() > 1;
    // В партии на одного «человек» без номера.
    let who = |k: usize| if many { format!(" {}", k + 1) } else { String::new() };
    let part = if v.sun > 0.6 {
        t!("report.light")
    } else if v.sun > 0.1 {
        t!("report.dusk")
    } else {
        t!("report.dark")
    };
    let mut s = t!("report.head", n = m.n, h = format_args!("{:02}", v.clock as i32), m = format_args!("{:02}", (v.clock.fract() * 60.0) as i32), part);
    if let Some(p) = m.passed {
        s += &t!("report.passed", s = p as i32);
    }
    s += t!("report.events");
    if events.is_empty() {
        s += t!("report.quiet");
    }
    for (t, e) in &events[events.len().saturating_sub(EVENTS)..] {
        s += &t!("report.event", s = ago(*t), what = event(v, e, &who));
    }
    for (n, f) in k.fields.iter().enumerate() {
        s += &t!("report.human", who = who(n));
        s += &match f.seen {
            _ if v.taken[n] => t!("report.caught").into(),
            None => t!("report.unseen").into(),
            Some(c) if c.now => t!("report.seen_now", spot = spot(v.c, c.at), n = v.horde.hunting(n)),
            Some(c) => t!("report.seen_ago", s = ago(c.t), spot = spot(v.c, c.at), went = compass(c.dir)),
        };
        if v.taken[n] {
            continue;
        }
        let mut squares = vec![0.0f32; 64];
        for (i, p) in f.out.iter().enumerate() {
            let c = center(i);
            squares[(c[2] as i32 / 128 * 8 + c[0] as i32 / 128) as usize] += p;
        }
        for (i, p) in f.inn.iter().enumerate() {
            let c = k.sites[i].mid();
            squares[(c[2] as i32 / 128 * 8 + c[0] as i32 / 128) as usize] += p;
        }
        s += t!("report.squares");
        for (q, p) in top(&squares, 6).into_iter().filter(|q| q.1 > 0.01) {
            s += &format!(" {} {:.0}%", square(q as i32 % 8 * 128, q as i32 / 8 * 128), p * 100.0);
        }
        s += t!("report.houses");
        for (i, p) in top(&f.inn, LIKELY).into_iter().filter(|q| q.1 > 0.003) {
            s += &format!("\n  {:.1}%: {}{}", p * 100.0, house(v.c, i), k.searched[i].map(|t| t!("report.searched", s = ago(t))).unwrap_or_default());
        }
    }
    let habits = k.habits.text();
    if !habits.is_empty() {
        s += &t!("report.habits", habits);
    }
    // Здания рядом с последними вестями: чтобы было куда послать стаю.
    let mut spots: Vec<Cell> = k.fields.iter().filter_map(|f| f.seen).filter(|c| v.time - c.t < 180.0).map(|c| c.at).collect();
    spots.extend(k.marks.iter().rev().filter(|m| v.time - m.t < 90.0).take(3).map(|m| m.at));
    let mut near: Vec<(f32, usize)> = k.sites.iter().enumerate().map(|(i, h)| (spots.iter().map(|c| h.gap(mid(*c))).fold(f32::INFINITY, f32::min), i)).filter(|h| h.0 < 70.0).collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    if !near.is_empty() {
        s += t!("report.near");
        for (d, i) in near.into_iter().take(AROUND) {
            s += &t!("report.near_house", house = house(v.c, i), d = d as i32);
        }
    }
    // Дом, где его видели или слышали: чем закрыть выходы.
    let mut shut: Vec<usize> = k.fields.iter().filter_map(|f| f.seen).filter(|c| v.time - c.t < 180.0).filter_map(|c| k.site_at(c.at)).collect();
    shut.extend(k.heard.filter(|h| v.time - h.t < 120.0).map(|h| h.site));
    shut.sort_unstable();
    shut.dedup();
    for i in shut.into_iter().take(3) {
        let all: Vec<String> = ways(v.c, v.nav, k.sites[i].r).into_iter().take(10).map(|e| format!("{} {},{}", e.what, e.at[0], e.at[2])).collect();
        if !all.is_empty() {
            s += &t!("report.exits", n = i + 1, exits = all.join("; "));
        }
        if !k.links[i].is_empty() {
            let next: Vec<String> = k.links[i].iter().map(|(n, c)| t!("spot.linked", n = n + 1, way = if c[1] < G { t!("spot.cellar") } else { t!("spot.roof") })).collect();
            s += &t!("report.links", houses = next.join("; "));
        }
    }
    s += t!("report.packs");
    for p in v.packs() {
        let gr = &v.horde.groups[p.g];
        let mut what = gr.task.name().to_string();
        if !gr.what.is_empty() {
            what += &format!(" {}", gr.what);
        }
        if let Task::Search { left, total } = &gr.task {
            what += &t!("report.search_left", n = left.len() * 100 / (*total).max(1));
        } else if !gr.arrived {
            what += t!("report.on_way");
        } else if gr.lair {
            what += t!("report.lives_here");
        }
        if p.chase > 0 {
            what = t!("report.chasing", n = p.chase);
        } else if p.look > 0 {
            what += &t!("report.checking", n = p.look);
        }
        let (x, z) = (p.at[0] as i32, p.at[2] as i32);
        s += &format!("\n{}: {}, {} {x},{z}, {what}", p.g + 1, p.n, square(x, z));
    }
    let mut done: Vec<(f32, usize)> = k.searched.iter().enumerate().filter_map(|(i, t)| t.map(|t| (t, i))).collect();
    done.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    if !done.is_empty() {
        s += t!("report.empty");
        s += &done.iter().take(14).map(|(t, i)| t!("report.empty_house", n = i + 1, s = ago(*t))).collect::<Vec<_>>().join("; ");
    }
    if !m.refused.is_empty() {
        s += &t!("report.refused", orders = m.refused.join("; "));
    }
    s += &t!("report.notes", notes = if m.notes.is_empty() { t!("report.no_notes") } else { m.notes });
    s
}

fn event(v: &View, e: &Event, who: &dyn Fn(usize) -> String) -> String {
    match e {
        Event::Sight { who: p, g: k, at, slime, gun } => t!("report.sight", who = who(*p), spot = spot(v.c, *at), pack = k + 1, slime = if *slime { t!("report.slimed") } else { "" }, gun = if *gun { t!("report.armed") } else { "" }),
        Event::Lost { who: p, at, dir } => t!("report.lost", who = who(*p), spot = spot(v.c, *at), went = compass(*dir)),
        Event::Noise { what, at, g: k, near: true, .. } => t!("report.noise_near", what, spot = spot(v.c, *at), pack = k + 1),
        Event::Noise { what, at, g: k, err, .. } if *err <= 7.0 && v.c.place_at(*at).is_some() => t!("report.noise_house", what, spot = spot(v.c, *at), pack = k + 1),
        Event::Noise { what, at, g: k, err, .. } => t!("report.noise_far", what, x = at[0], z = at[2], square = square(at[0], at[2]), err = *err as i32 + 1, pack = k + 1),
        Event::Trace { g: k, at, what } => t!("report.trace", what, spot = spot(v.c, *at), pack = k + 1),
        Event::Silent { g: k, at, .. } => t!("report.killed", pack = k + 1, spot = spot(v.c, *at)),
        Event::Corpse { g: k, at, age } => t!("report.corpse", s = *age as i32 / 10 * 10, spot = spot(v.c, *at), pack = k + 1),
        Event::Done { g: k, what, search, .. } => t!("report.done", pack = k + 1, how = if *search { t!("report.done_search") } else { t!("report.done_go") }, what),
    }
}
