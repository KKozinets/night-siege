//! Приказы разума: разбор JSON-приказа и превращение его в задание стаи.
use crate::brief::SQ;
use horde::{Task, around};
use serde_json::Value;
use sim::Game;
use std::collections::HashSet;
use world::*;

fn number(v: &Value) -> Option<i64> {
    v.as_i64().or_else(|| v.as_str()?.trim().parse().ok())
}

/// Приказ разума одной стае: проверить, понять место, превратить в задание.
pub(crate) fn command(g: &mut Game, o: &Value) -> Result<String, String> {
        let k = number(&o["стая"]).ok_or("нет номера стаи")? - 1;
        if k < 0 || k as usize >= g.horde.groups.len() || g.horde.count(k as usize) == 0 {
            return Err("такой стаи нет".into());
        }
        let k = k as usize;
        let act = o["дело"].as_str().unwrap_or("").to_lowercase();
        let at = match &o["где"] {
            Value::String(s) => s.trim().to_uppercase(),
            v => number(v).map(|n| n.to_string()).unwrap_or_default(),
        };
        // Русские буквы вместо похожих латинских.
        let at: String = at.chars().map(|c| match c { 'А' => 'A', 'В' => 'B', 'С' => 'C', 'Е' => 'E', 'М' => 'M', 'Н' => 'H', 'Д' => 'D', c => c }).collect();
        if act.starts_with("раздел") {
            let n = g.horde.count(k);
            if n < 2 {
                return Err("делить некого".into());
            }
            let new = g.horde.split(k);
            return Ok(format!("стая {} разделилась, новая стая {}", k + 1, new + 1));
        }
        if act.starts_with("сли") {
            let to = at.parse::<usize>().ok().and_then(|n| n.checked_sub(1)).filter(|&t| t < g.horde.groups.len() && t != k && g.horde.count(t) > 0).ok_or("не к кому присоединять")?;
            g.horde.merge(k, to);
            return Ok(format!("стая {} влилась в {}", k + 1, to + 1));
        }
        let mut place = None;
        let (label, center) = if let Some(b) = at.strip_prefix('M').and_then(|n| n.trim().parse::<usize>().ok()) {
            (format!("мост M{b}"), *b.checked_sub(1).and_then(|b| g.c.bridges.get(b)).ok_or("такого моста нет")?)
        } else if let Some((x, z)) = at.split_once(',') {
            let f = |s: &str| s.trim().parse::<i32>().map_err(|_| "точка не понята");
            let (x, z) = (f(x)?, f(z)?);
            (format!("точка {x},{z}"), [x, G + 1, z])
        } else if let Ok(n) = at.parse::<usize>() {
            let p = n.checked_sub(1).and_then(|n| g.c.places.get(n)).ok_or("такого здания нет")?;
            place = Some(n - 1);
            (format!("здание {n}"), [(p.r.x0 + p.r.x1) / 2, G + 1, (p.r.z0 + p.r.z1) / 2])
        } else if at.len() == 2 && (b'A'..=b'H').contains(&at.as_bytes()[0]) && (b'1'..=b'8').contains(&at.as_bytes()[1]) {
            let b = at.as_bytes();
            (format!("квадрат {at}"), [(b[0] - b'A') as i32 * SQ + SQ / 2, G + 1, (b[1] - b'1') as i32 * SQ + SQ / 2])
        } else {
            return Err(format!("место «{at}» не понято"));
        };
        let node = reach(g, center).ok_or("туда не дойти")?;
        let ring = |g: &Game, gap: i32| -> Vec<u32> {
            let Some(p) = place.map(|p| g.c.places[p].r) else { return vec![] };
            let (x0, z0, x1, z1) = (p.x0 - gap, p.z0 - gap, p.x1 + gap, p.z1 + gap);
            let mut line: Vec<Cell> = (x0..x1).map(|x| [x, G + 1, z0]).collect();
            line.extend((z0..z1).map(|z| [x1, G + 1, z]));
            line.extend((x0 + 1..=x1).rev().map(|x| [x, G + 1, z1]));
            line.extend((z0 + 1..=z1).rev().map(|z| [x0, G + 1, z]));
            line.iter().step_by(3).filter_map(|&c| g.nav.at(c).filter(|&n| g.main(n))).collect()
        };
        let (task, spots) = if act.starts_with("обыск") {
            let floor = number(&o["этаж"]);
            let mut seen = HashSet::new();
            let left: Vec<u32> = (0..g.nav.cells.len() as u32)
                .filter(|&n| {
                    let c = g.nav.cells[n as usize];
                    let (fit, step) = match place {
                        Some(p) => (g.c.places[p].r.has(c[0], c[2]) && (c[1] - G - 1) % FLOOR == 0 && floor.is_none_or(|f| (c[1] - G - 1) / FLOOR + 1 == f as i32), 3),
                        None => (c[1] == G + 1 && (c[0] - center[0]).abs() <= SQ / 2 && (c[2] - center[2]).abs() <= SQ / 2 && g.c.place_at(c).is_none(), 14),
                    };
                    fit && g.main(n) && seen.insert((c[0] / step, c[1], c[2] / step))
                })
                .collect();
            if left.is_empty() {
                return Err("там нечего обыскивать".into());
            }
            let r = ring(g, 2);
            (Task::Search { total: left.len(), left }, if r.is_empty() { around(&g.nav, node, 24, 4) } else { r })
        } else if act.starts_with("окруж") {
            let r = ring(g, 3);
            (Task::Surround, if r.is_empty() { around(&g.nav, node, 24, 12) } else { r })
        } else if act.starts_with("засад") {
            (Task::Ambush, around(&g.nav, node, 24, if place.is_some() { 5 } else { 3 }))
        } else if act.starts_with("сторож") {
            let r = ring(g, 3);
            (Task::Guard, if r.is_empty() { around(&g.nav, node, 40, 6) } else { r })
        } else if act.starts_with("идти") || act.starts_with("ид") {
            (Task::Go, around(&g.nav, node, 24, 3))
        } else {
            return Err(format!("дело «{act}» не понято"));
        };
        let floor = number(&o["этаж"]).map(|f| format!(", этаж {f}")).unwrap_or_default();
        let say = format!("стая {} {} {label}{floor}", k + 1, act);
        g.horde.order(&mut g.rng, k, task, format!("{label}{floor}"), spots, place);
        Ok(say)
    }

/// Ближайшая к точке клетка, до которой можно дойти с улиц.
fn reach(g: &Game, c: Cell) -> Option<u32> {
        for r in 0..30i32 {
            for x in -r..=r {
                for z in -r..=r {
                    if x.abs().max(z.abs()) == r {
                        for y in [0, 1, -1] {
                            if let Some(n) = g.nav.at([c[0] + x, c[1] + y, c[2] + z]).filter(|&n| g.main(n)) {
                                return Some(n);
                            }
                        }
                    }
                }
            }
        }
        None
    }
