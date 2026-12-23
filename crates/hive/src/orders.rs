//! Приказы разума: проверка и превращение в задание стаи.
//! Приказы модели и встроенного разума проходят через один и тот же код (`command`).
use crate::brief::SQ;
use citygen::Rect;
use horde::{Task, around};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sim::Game;
use std::collections::HashSet;
use world::*;

/// Больше приказов за один ход не исполняется.
pub const MAX: usize = 30;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Act {
    Go,
    Search,
    Guard,
    Ambush,
    Surround,
    Split,
    Merge,
}
/// Имена дел в ответе разума и по-русски для журнала.
const ACTS: [(Act, &str, &str); 7] = [
    (Act::Go, "go", "идти"),
    (Act::Search, "search", "обыскать"),
    (Act::Guard, "guard", "сторожить"),
    (Act::Ambush, "ambush", "засада"),
    (Act::Surround, "surround", "окружить"),
    (Act::Split, "split", "разделить"),
    (Act::Merge, "merge", "слить"),
];
impl Act {
    pub fn name(self) -> &'static str {
        ACTS.iter().find(|a| a.0 == self).map_or("", |a| a.2)
    }
}

/// Приказ одной стае.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Order {
    /// Номер стаи, с единицы, как в донесении.
    pub pack: i64,
    pub act: Act,
    /// Здание «12», квадрат «C4», мост «M2», точка «130,210», для слияния — номер стаи.
    pub place: String,
    pub floor: Option<i64>,
}
impl Order {
    pub fn new(g: usize, act: Act, place: impl Into<String>) -> Self {
        Order { pack: g as i64 + 1, act, place: place.into(), floor: None }
    }
    /// Приказ из ответа модели. Ошибка — словами, их модель увидит в следующем донесении.
    pub fn parse(v: &Value) -> Result<Self, String> {
        #[derive(Deserialize)]
        struct Raw {
            pack: i64,
            act: String,
            place: Option<String>,
            floor: Option<i64>,
        }
        let r = Raw::deserialize(v).map_err(|e| format!("приказ не понят: {e}"))?;
        // Регистр букв в перечислении модель иногда меняет.
        let act = r.act.trim().to_lowercase();
        let act = ACTS.iter().find(|a| a.1 == act).map(|a| a.0).ok_or(format!("дело «{act}» не понято"))?;
        Ok(Order { pack: r.pack, act, place: r.place.unwrap_or_default(), floor: r.floor })
    }
    pub fn text(&self) -> String {
        let floor = self.floor.map(|f| format!(", этаж {f}")).unwrap_or_default();
        format!("стая {} {} {}{floor}", self.pack, self.act.name(), self.place)
    }
}

/// Ответ разума целиком.
#[derive(Clone, Default, Debug)]
pub struct Reply {
    pub thought: String,
    pub notes: String,
    pub voice: String,
    pub orders: Vec<Result<Order, String>>,
}
impl Reply {
    /// Ответ модели: ровно один объект JSON по схеме `schema`.
    pub fn parse(text: &str) -> Result<Self, String> {
        #[derive(Deserialize)]
        struct Raw {
            thought: String,
            notes: String,
            voice: String,
            orders: Vec<Value>,
        }
        let r: Raw = serde_json::from_str(text.trim()).map_err(|e| format!("ответ не по схеме: {e}"))?;
        let cut = |s: String, n: usize| s.trim().chars().take(n).collect::<String>();
        Ok(Reply {
            thought: cut(r.thought, 600),
            notes: cut(r.notes, 1500),
            voice: cut(r.voice, 160),
            orders: r.orders.iter().map(|v| Order::parse(v).map_err(|e| format!("{v}: {e}"))).collect(),
        })
    }
}

/// Схема ответа для моделей. Имена полей латиницей: так они проходят у любого сервера и стоят меньше токенов.
pub fn schema() -> Value {
    let text = |d: &str| json!({ "type": "string", "description": d });
    json!({
        "type": "object",
        "properties": {
            "thought": text("Коротко: где человек вероятнее всего, почему и что делаю"),
            "notes": text("Всё, что надо помнить дальше. Заменяет прошлые заметки"),
            "orders": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": {
                        "pack": { "type": "integer", "description": "Номер стаи" },
                        "act": { "type": "string", "enum": ACTS.iter().map(|a| a.1).collect::<Vec<_>>() },
                        "place": text("Здание 12, квадрат C4, мост M2, точка 130,210; для merge номер стаи; для split пустая строка"),
                        "floor": { "type": ["integer", "null"], "description": "Этаж для search или null" }
                    },
                    "required": ["pack", "act", "place", "floor"],
                    "additionalProperties": false
                }
            },
            "voice": text("Фраза, которую скажут тела рядом с человеком, или пустая строка")
        },
        "required": ["thought", "notes", "orders", "voice"],
        "additionalProperties": false
    })
}

/// Проверить приказ, понять место, превратить в задание.
pub(crate) fn command(g: &mut Game, o: &Order) -> Result<String, String> {
    let k = usize::try_from(o.pack - 1).ok().filter(|&k| k < g.horde.groups.len() && g.horde.felt(k) > 0).ok_or("такой стаи нет")?;
    // Русские буквы вместо похожих латинских.
    let at: String = o.place.trim().to_uppercase().chars().map(|c| match c { 'А' => 'A', 'В' => 'B', 'С' => 'C', 'Е' => 'E', 'М' => 'M', 'Н' => 'H', 'Д' => 'D', c => c }).collect();
    if o.act == Act::Split {
        if g.horde.felt(k) < 2 {
            return Err("делить некого".into());
        }
        let new = g.horde.split(k);
        return Ok(format!("стая {} разделилась, новая стая {}", k + 1, new + 1));
    }
    if o.act == Act::Merge {
        let to = at.parse::<usize>().ok().and_then(|n| n.checked_sub(1)).filter(|&t| t < g.horde.groups.len() && t != k && g.horde.felt(t) > 0).ok_or("не к кому присоединять")?;
        g.horde.merge(k, to);
        return Ok(format!("стая {} влилась в {}", k + 1, to + 1));
    }
    let mut place = None;
    let (label, center) = if let Some(b) = at.strip_prefix('M').and_then(|n| n.trim().parse::<usize>().ok()) {
        (format!("мост M{b}"), *b.checked_sub(1).and_then(|b| g.c.bridges.get(b)).ok_or("такого моста нет")?)
    } else if let Some((x, z)) = at.split_once(',') {
        let f = |s: &str| s.trim().parse::<i32>().map_err(|_| "точка не понята");
        let (x, z) = (f(x)?, f(z)?);
        if !inside([x, G + 1, z]) {
            return Err("точка за краем карты".into());
        }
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
    let (task, spots) = match o.act {
        Act::Search => {
            let left = rooms(g, place, center, o.floor);
            if left.is_empty() {
                return Err("там нечего обыскивать".into());
            }
            let r = ring(g, 2);
            (Task::Search { total: left.len(), left }, if r.is_empty() { around(&g.nav, node, 24, 4) } else { r })
        }
        Act::Surround => {
            // Сначала выходы, потом кольцо; соседние в списке места далеко друг от друга, поэтому и трое закроют дом с трёх сторон.
            let mut spots = place.map_or(vec![], |p| exits(g, g.c.places[p].r));
            spots.extend(apart(&ring(g, 3)));
            (Task::Surround, if spots.is_empty() { around(&g.nav, node, 24, 12) } else { spots })
        }
        Act::Ambush => (Task::Ambush, around(&g.nav, node, 24, 9)),
        Act::Guard => {
            let r = ring(g, 3);
            (Task::Guard, if r.is_empty() { around(&g.nav, node, 40, 9) } else { r })
        }
        Act::Go | Act::Split | Act::Merge => (Task::Go, around(&g.nav, node, 24, 3)),
    };
    let floor = o.floor.map(|f| format!(", этаж {f}")).unwrap_or_default();
    let say = format!("стая {} {} {label}{floor}", k + 1, o.act.name());
    g.horde.order(&mut g.rng, k, task, format!("{label}{floor}"), spots, place);
    Ok(say)
}

/// Где встать, чтобы из дома не вышли: перед дверями, выбитыми окнами и пожарными лестницами, на два шага от стены.
fn exits(g: &Game, r: Rect) -> Vec<u32> {
    // Рядом с дверью может стоять машина или забор: тогда место подальше.
    ways(&g.c.w, r).into_iter().filter_map(|(c, d, _)| (2..=4).chain([1]).find_map(|n| g.nav.at([c[0] + d.0 * n, c[1], c[2] + d.1 * n]).filter(|&n| g.main(n)))).collect()
}
/// Выходы дома на улицу: клетка в стене, куда ведёт и что это.
pub(crate) fn ways(w: &World, r: Rect) -> Vec<(Cell, (i32, i32), &'static str)> {
    let mut out = vec![];
    let mut look = |c: Cell, d: (i32, i32)| {
        let what = match w.get(c) {
            B::Door | B::DoorOpen => "дверь",
            B::Locked => "запертая дверь",
            B::Boards => "заколоченная дверь",
            B::Air if w.get([c[0], c[1] + 2, c[2]]).solid() => "выбитое окно",
            _ if w.get([c[0] + d.0, c[1], c[2] + d.1]) == B::Ladder => "пожарная лестница",
            _ => return,
        };
        out.push((c, d, what));
    };
    for x in r.x0..=r.x1 {
        look([x, G + 1, r.z0], (0, -1));
        look([x, G + 1, r.z1], (0, 1));
    }
    for z in r.z0..=r.z1 {
        look([r.x0, G + 1, z], (-1, 0));
        look([r.x1, G + 1, z], (1, 0));
    }
    out
}
/// Те же места в другом порядке: каждое следующее далеко от прошлых.
fn apart(v: &[u32]) -> Vec<u32> {
    let n = v.len();
    let far = |a: usize, b: usize| (a.abs_diff(b)).min(n - a.abs_diff(b));
    let mut left: Vec<usize> = (0..n).collect();
    let mut out: Vec<usize> = vec![];
    while !left.is_empty() {
        let k = (0..left.len()).max_by_key(|&k| (out.iter().map(|&o| far(o, left[k])).min().unwrap_or(0), left.len() - k)).unwrap_or(0);
        out.push(left.swap_remove(k));
    }
    out.into_iter().map(|k| v[k]).collect()
}

/// С одной точки осматривают столько шагов вокруг, но не дальше дверей комнаты.
const GLANCE: u32 = 6;

/// Точки, которые надо обойти при обыске: по одной на комнату здания, в длинных комнатах больше, или улицы квадрата.
fn rooms(g: &Game, place: Option<usize>, center: Cell, floor: Option<i64>) -> Vec<u32> {
    let mut seen = HashSet::new();
    let mut left = vec![];
    match place {
        Some(p) => {
            let p = &g.c.places[p];
            // Ниже первого этажа подвалы.
            for f in (-2..(NY - G - 1) / FLOOR).filter(|f| floor.is_none_or(|n| *f as i64 + 1 == n)) {
                for z in p.r.z0..=p.r.z1 {
                    for x in p.r.x0..=p.r.x1 {
                        let Some(n) = g.nav.at([x, G + 1 + f * FLOOR, z]).filter(|&n| g.main(n) && !seen.contains(&n) && !door(g, n)) else { continue };
                        // Смотреть лучше не из угла, а с середины.
                        let at = room(g, n, GLANCE / 2).into_iter().max_by_key(|&(m, d)| (g.nav.near[m as usize].iter().filter(|k| **k != NONE).count(), d, m)).map_or(n, |m| m.0);
                        left.push(at);
                        seen.extend(room(g, at, GLANCE).into_iter().map(|m| m.0));
                        seen.insert(n);
                    }
                }
            }
        }
        None => {
            let (x0, z0, x1, z1) = (center[0] - SQ / 2, center[2] - SQ / 2, center[0] + SQ / 2, center[2] + SQ / 2);
            let houses: Vec<_> = g.c.places.iter().map(|p| p.r).filter(|r| r.x1 >= x0 && r.x0 <= x1 && r.z1 >= z0 && r.z0 <= z1).collect();
            for z in z0..=z1 {
                for x in x0..=x1 {
                    if houses.iter().all(|r| !r.has(x, z))
                        && let Some(n) = g.nav.at([x, G + 1, z]).filter(|&n| g.main(n))
                        && seen.insert(((x / 14) << 16 | (z / 14)) as u32)
                    {
                        left.push(n);
                    }
                }
            }
        }
    }
    left
}

fn door(g: &Game, n: u32) -> bool {
    matches!(g.c.w.get(g.nav.cells[n as usize]), B::Door | B::DoorOpen | B::Locked | B::Boards)
}
/// Клетки вокруг n не дальше far шагов, не проходя через двери, и сколько до них шагов.
fn room(g: &Game, n: u32, far: u32) -> Vec<(u32, u32)> {
    let mut out = vec![(n, 0)];
    let mut k = 0;
    while let Some(&(c, d)) = out.get(k) {
        k += 1;
        if d < far {
            for m in g.nav.near[c as usize] {
                if m != NONE && !door(g, m) && !out.iter().any(|o| o.0 == m) {
                    out.push((m, d + 1));
                }
            }
        }
    }
    out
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
