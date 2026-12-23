//! Донесение разуму: события, карта вероятностей, здания вокруг важных мест, стаи, что вышло из прошлых приказов.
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
        "светло"
    } else if v.sun > 0.1 {
        "сумерки"
    } else {
        "темно, тела видят втрое хуже"
    };
    let mut s = format!("ДОНЕСЕНИЕ {}. Время {:02}:{:02}, {part}.", m.n, v.clock as i32, (v.clock.fract() * 60.0) as i32);
    if let Some(p) = m.passed {
        s += &format!(" Прошло {} с.", p as i32);
    }
    s += "\nСОБЫТИЯ:";
    if events.is_empty() {
        s += " тихо.";
    }
    for (t, e) in &events[events.len().saturating_sub(EVENTS)..] {
        s += &format!("\n- {} с назад: {}", ago(*t), event(v, e, &who));
    }
    for (n, f) in k.fields.iter().enumerate() {
        s += &format!("\nЧЕЛОВЕК{}: ", who(n));
        s += &match f.seen {
            _ if v.taken[n] => "схвачен.".into(),
            None => "ещё ни разу не видели.".into(),
            Some(c) if c.now => format!("видим прямо сейчас, {}, гонится тел: {}.", spot(v.c, c.at), v.horde.hunting(n)),
            Some(c) => format!("последний раз видели {} с назад, {}, {}.", ago(c.t), spot(v.c, c.at), compass(c.dir)),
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
        s += " Вероятнее всего в квадратах:";
        for (q, p) in top(&squares, 6).into_iter().filter(|q| q.1 > 0.01) {
            s += &format!(" {} {:.0}%", square(q as i32 % 8 * 128, q as i32 / 8 * 128), p * 100.0);
        }
        s += ". В зданиях:";
        for (i, p) in top(&f.inn, LIKELY).into_iter().filter(|q| q.1 > 0.003) {
            s += &format!("\n  {:.1}%: {}{}", p * 100.0, house(v.c, i), k.searched[i].map(|t| format!(", обыскано {} с назад", ago(t))).unwrap_or_default());
        }
    }
    let habits = k.habits.text();
    if !habits.is_empty() {
        s += &format!("\nПРИВЫЧКИ: {habits}.");
    }
    // Здания рядом с последними вестями: чтобы было куда послать стаю.
    let mut spots: Vec<Cell> = k.fields.iter().filter_map(|f| f.seen).filter(|c| v.time - c.t < 180.0).map(|c| c.at).collect();
    spots.extend(k.marks.iter().rev().filter(|m| v.time - m.t < 90.0).take(3).map(|m| m.at));
    let mut near: Vec<(f32, usize)> = k.sites.iter().enumerate().map(|(i, h)| (spots.iter().map(|c| h.gap(mid(*c))).fold(f32::INFINITY, f32::min), i)).filter(|h| h.0 < 70.0).collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    if !near.is_empty() {
        s += "\nЗДАНИЯ РЯДОМ С ПОСЛЕДНИМИ ВЕСТЯМИ:";
        for (d, i) in near.into_iter().take(AROUND) {
            s += &format!("\n  {}, до места {} кл.", house(v.c, i), d as i32);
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
            s += &format!("\nВЫХОДЫ ЗДАНИЯ {}: {}", i + 1, all.join("; "));
        }
        if !k.links[i].is_empty() {
            let next: Vec<String> = k.links[i].iter().map(|(n, c)| format!("здание {} ({})", n + 1, if c[1] < G { "подвал" } else { "верхом" })).collect();
            s += &format!("\nИЗ НЕГО НЕ ВЫХОДЯ НА УЛИЦУ МОЖНО ПОПАСТЬ В: {}", next.join("; "));
        }
    }
    s += "\nСТАИ (номер: тел, где, что делает):";
    for p in v.packs() {
        let gr = &v.horde.groups[p.g];
        let mut what = gr.task.name().to_string();
        if !gr.what.is_empty() {
            what += &format!(" {}", gr.what);
        }
        if let Task::Search { left, total } = &gr.task {
            what += &format!(", осталось {}%", left.len() * 100 / (*total).max(1));
        } else if !gr.arrived {
            what += ", ещё в пути";
        } else if gr.lair {
            what += ", живёт здесь";
        }
        if p.chase > 0 {
            what = format!("гонится за человеком, {} тел", p.chase);
        } else if p.look > 0 {
            what += &format!(" (проверяют место: {})", p.look);
        }
        let (x, z) = (p.at[0] as i32, p.at[2] as i32);
        s += &format!("\n{}: {}, {} {x},{z}, {what}", p.g + 1, p.n, square(x, z));
    }
    let mut done: Vec<(f32, usize)> = k.searched.iter().enumerate().filter_map(|(i, t)| t.map(|t| (t, i))).collect();
    done.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    if !done.is_empty() {
        s += "\nПУСТО ПРИ ОБЫСКЕ: ";
        s += &done.iter().take(14).map(|(t, i)| format!("здание {} ({} с назад)", i + 1, ago(*t))).collect::<Vec<_>>().join("; ");
    }
    if !m.refused.is_empty() {
        s += &format!("\nНЕ ВЫПОЛНЕНО: {}", m.refused.join("; "));
    }
    s += &format!("\nТВОИ ЗАМЕТКИ: {}", if m.notes.is_empty() { "пока нет" } else { m.notes });
    s
}

fn event(v: &View, e: &Event, who: &dyn Fn(usize) -> String) -> String {
    match e {
        Event::Sight { who: p, g: k, at, slime, gun } => format!("ВИДИМ ЧЕЛОВЕКА{}! {}. Заметила стая {}{}{}", who(*p), spot(v.c, *at), k + 1, if *slime { ", он измазан нашей слизью" } else { "" }, if *gun { ", у него пистолет" } else { "" }),
        Event::Lost { who: p, at, dir } => format!("потеряли человека{} из виду: {}, {}", who(*p), spot(v.c, *at), compass(*dir)),
        Event::Noise { what, at, g: k, near: true, .. } => format!("{what}: {} (рядом стая {})", spot(v.c, *at), k + 1),
        Event::Noise { what, at, g: k, err, .. } if *err <= 7.0 && v.c.place_at(*at).is_some() => format!("{what}, похоже, {} (услышала стая {})", spot(v.c, *at), k + 1),
        Event::Noise { what, at, g: k, err, .. } => format!("{what} примерно у точки {},{} ({}), могли ошибиться на {} кл., услышала стая {}", at[0], at[2], square(at[0], at[2]), *err as i32 + 1, k + 1),
        Event::Trace { g: k, at, what } => format!("след: {what}. {} (стая {})", spot(v.c, *at), k + 1),
        Event::Silent { g: k, at, .. } => format!("тело стаи {} убито человеком: {}", k + 1, spot(v.c, *at)),
        Event::Motor { at, on: true } => format!("люди завели самолёт: {}. Через несколько минут они улетят. Тела у самого корпуса глушат мотор", spot(v.c, *at)),
        Event::Motor { at, on: false } => format!("самолёт заглох: {}", spot(v.c, *at)),
        Event::Corpse { g: k, at, age } => format!("найден труп нашего тела, убит примерно {} с назад: {} (стая {})", *age as i32 / 10 * 10, spot(v.c, *at), k + 1),
        Event::Fled { g: k, at, left } => format!("стая {} отошла из драки: {}, осталось тел {left}. Соберётся и вернётся", k + 1, spot(v.c, *at)),
        Event::Done { g: k, what, search, .. } => format!("стая {} {}: {what}", k + 1, if *search { "обыскала и никого не нашла" } else { "на месте" }),
    }
}
