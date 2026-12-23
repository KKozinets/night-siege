//! Приказы разума: проверка и превращение в задание стаи.
//! Приказы модели и встроенного разума проходят через один и тот же код (`command`).
use crate::brief::SQ;
use citygen::{City, Rect};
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
    /// Окружить, но один выход оставить свободным и спрятаться напротив него.
    Trap,
    Split,
    Merge,
}
/// Имена дел в ответе разума и по-русски для журнала.
const ACTS: [(Act, &str, &str); 8] = [
    (Act::Go, "go", "идти"),
    (Act::Search, "search", "обыскать"),
    (Act::Guard, "guard", "сторожить"),
    (Act::Ambush, "ambush", "засада"),
    (Act::Surround, "surround", "окружить"),
    (Act::Trap, "trap", "запереть со щелью"),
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

/// Место без лишних пробелов, русские буквы вместо похожих латинских.
pub(crate) fn latin(at: &str) -> String {
    at.trim().to_uppercase().chars().map(|c| match c { 'А' => 'A', 'В' => 'B', 'С' => 'C', 'Е' => 'E', 'М' => 'M', 'Н' => 'H', 'Д' => 'D', 'Р' => 'P', c => c }).collect()
}
/// Место из приказа или вопроса: здание «12», квадрат «C4», мост «M2», точка «130,210». Как назвать, середина, номер здания с нуля.
pub(crate) fn target(at: &str, bridges: &[Cell], house: impl Fn(usize) -> Option<Rect>) -> Result<(String, Cell, Option<usize>), String> {
    let at = latin(at);
    if let Some(b) = at.strip_prefix('M').and_then(|n| n.trim().parse::<usize>().ok()) {
        return Ok((format!("мост M{b}"), *b.checked_sub(1).and_then(|b| bridges.get(b)).ok_or("такого моста нет")?, None));
    }
    if let Some((x, z)) = at.split_once(',') {
        let f = |s: &str| s.trim().parse::<i32>().map_err(|_| "точка не понята");
        let (x, z) = (f(x)?, f(z)?);
        if !inside([x, G + 1, z]) {
            return Err("точка за краем карты".into());
        }
        return Ok((format!("точка {x},{z}"), [x, G + 1, z], None));
    }
    if let Ok(n) = at.parse::<usize>() {
        let r = n.checked_sub(1).and_then(house).ok_or("такого здания нет")?;
        return Ok((format!("здание {n}"), [(r.x0 + r.x1) / 2, G + 1, (r.z0 + r.z1) / 2], Some(n - 1)));
    }
    match at.as_bytes() {
        &[a @ b'A'..=b'H', n @ b'1'..=b'8'] => Ok((format!("квадрат {at}"), [(a - b'A') as i32 * SQ + SQ / 2, G + 1, (n - b'1') as i32 * SQ + SQ / 2], None)),
        _ => Err(format!("место «{at}» не понято")),
    }
}

/// Проверить приказ, понять место, превратить в задание.
pub fn command(g: &mut Game, o: &Order) -> Result<String, String> {
    let k = usize::try_from(o.pack - 1).ok().filter(|&k| k < g.horde.groups.len() && g.horde.felt(k) > 0).ok_or("такой стаи нет")?;
    if o.act == Act::Split {
        if g.horde.felt(k) < 2 {
            return Err("делить некого".into());
        }
        let new = g.horde.split(k);
        return Ok(format!("стая {} разделилась, новая стая {}", k + 1, new + 1));
    }
    if o.act == Act::Merge {
        let to = o.place.trim().parse::<usize>().ok().and_then(|n| n.checked_sub(1)).filter(|&t| t < g.horde.groups.len() && t != k && g.horde.felt(t) > 0).ok_or("не к кому присоединять")?;
        g.horde.merge(k, to);
        return Ok(format!("стая {} влилась в {}", k + 1, to + 1));
    }
    let (label, center, place) = target(&o.place, &g.c.bridges, |n| g.c.places.get(n).map(|p| p.r))?;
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
            let mut left = rooms(g, place, center, o.floor);
            if left.is_empty() && o.floor.is_some() {
                // Этаж назван мимо: обходят весь дом, а не отказываются от него.
                left = rooms(g, place, center, None);
            }
            if left.is_empty() {
                return Err("там нечего обыскивать".into());
            }
            let r = ring(g, 2);
            (Task::Search { total: left.len(), left }, if r.is_empty() { around(&g.nav, node, 24, 4) } else { r })
        }
        Act::Surround => {
            // Сначала выходы, потом кольцо; соседние в списке места далеко друг от друга, поэтому и трое закроют дом с трёх сторон.
            let mut spots: Vec<u32> = place.map_or(vec![], |p| ways(&g.c, &g.nav, g.c.places[p].r)).into_iter().map(|e| e.post).filter(|&n| g.main(n)).collect();
            spots.extend(apart(&ring(g, 3)));
            // Два выхода рядом сторожат с одного места, и одно тело: двое встали бы друг в друга.
            let mut seen = HashSet::new();
            spots.retain(|n| seen.insert(*n));
            (Task::Surround, if spots.is_empty() { around(&g.nav, node, 24, 12) } else { spots })
        }
        Act::Trap => {
            let p = place.ok_or("ловушку ставят только у здания")?;
            let (spots, hide) = snare(g, g.c.places[p].r, &ring(g, 3)).ok_or("напротив выходов негде спрятаться")?;
            (Task::Trap { hide }, spots)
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

/// На сколько клеток от свободного выхода прячется засада и насколько кольцо от него отступает.
const HIDE: std::ops::Range<f32> = 11.0..32.0;
const GAP: f32 = 15.0;
/// Места для ловушки: свободным остаётся выход, напротив которого лучше всего спрятаться, остальные закрыты.
/// Сначала посты, потом где прятаться.
fn snare(g: &Game, r: Rect, ring: &[u32]) -> Option<(Vec<u32>, Vec<u32>)> {
    let cells = &g.nav.cells;
    let exits: Vec<Exit> = ways(&g.c, &g.nav, r).into_iter().filter(|e| g.main(e.post)).collect();
    let lairs = |e: &Exit| -> Vec<u32> {
        let door = [mid(e.at)[0], e.at[1] as f32 + 1.6, mid(e.at)[2]];
        let hidden = |n: &u32| {
            let c = cells[*n as usize];
            let far = crate::know::flat(mid(c), mid(e.at));
            HIDE.contains(&far) && c[1] == G + 1 && !r.has(c[0], c[2]) && g.main(*n) && !g.c.w.sees(door, [mid(c)[0], c[1] as f32 + 1.5, mid(c)[2]])
        };
        around(&g.nav, e.post, 160, 5).into_iter().filter(hidden).take(6).collect()
    };
    let (gap, lairs) = exits.iter().enumerate().map(|(i, e)| (i, lairs(e))).filter(|l| l.1.len() >= 3).max_by_key(|(i, l)| (l.len(), std::cmp::Reverse(*i)))?;
    let door = mid(exits[gap].at);
    let away = |n: &u32| crate::know::flat(mid(cells[*n as usize]), door) > GAP;
    let posts = exits.iter().enumerate().filter(|(i, _)| *i != gap).map(|(_, e)| e.post).chain(apart(ring)).filter(away);
    let mut seen = HashSet::new();
    let posts: Vec<u32> = posts.filter(|n| seen.insert(*n)).collect();
    (!posts.is_empty()).then_some((posts, lairs))
}

/// Выход дома на улицу.
#[derive(Clone, Copy, Debug)]
pub struct Exit {
    /// Дверь, клетка за проломом или низ лестницы.
    pub at: Cell,
    pub what: &'static str,
    /// Где встать, чтобы отсюда не вышли: на земле, в двух шагах. Подвал сторожат у верха спуска.
    pub post: u32,
}
fn gate(b: B) -> bool {
    b.door()
}
fn roofed(w: &World, c: Cell, to: i32) -> bool {
    (c[1] + 2..=to).any(|y| w.get([c[0], y, c[2]]).solid())
}
/// Клетка двора или улицы: траншея у подвала и крыльцо под козырьком тоже. Правило то же, что в `citygen::Outside`.
pub(crate) fn yard(w: &World, c: Cell) -> bool {
    let under = w.get([c[0], c[1] - 1, c[2]]);
    if gate(w.get(c)) || w.get(c) == B::Ladder || under == B::Ladder {
        return false;
    }
    if c[1] <= G {
        return !roofed(w, c, G);
    }
    let room = under.floor() || matches!(under, B::Roof | B::Slime | B::Burnt) || under == B::Concrete && c[1] == G + 1;
    !room || !roofed(w, c, c[1] + 16)
}
/// На столько клеток за стены дома выходит примерка: дальше уже улица.
const RIM: i32 = 6;
/// Выходы дома: двери, в том числе на крыльце, спуски в подвал, проломы, ворота рампы, выбитые окна, лестницы по стене.
/// Двор обходят от улицы, не заходя под крышу; всё, куда из него есть шаг внутрь, — выход.
pub fn ways(c: &City, nav: &Nav, r: Rect) -> Vec<Exit> {
    let w = &c.w;
    let big = Rect::new(r.x0 - RIM, r.z0 - RIM, r.x1 + RIM, r.z1 + RIM);
    let fits = |c: Cell| big.has(c[0], c[2]) && (G - 4..=G + 5).contains(&c[1]);
    let rim = (big.x0..=big.x1).flat_map(|x| [(x, big.z0), (x, big.z1)]).chain((big.z0..=big.z1).flat_map(|z| [(big.x0, z), (big.x1, z)]));
    let mut q: Vec<u32> = rim.filter_map(|(x, z)| nav.at([x, G + 1, z])).filter(|&n| yard(w, nav.cells[n as usize])).collect();
    let mut out: HashSet<u32> = q.iter().copied().collect();
    let mut found: Vec<(u32, u32)> = vec![];
    while let Some(o) = q.pop() {
        for n in nav.near[o as usize].into_iter().filter(|&n| n != NONE) {
            let to = nav.cells[n as usize];
            if out.contains(&n) || !fits(to) {
                continue;
            }
            if yard(w, to) {
                out.insert(n);
                q.push(n);
                continue;
            }
            found.push((n, o));
            if gate(w.get(to)) {
                // Калитка в заборе: за ней двор под открытым небом, обход идёт дальше.
                for m in nav.near[n as usize].into_iter().filter(|&m| m != NONE) {
                    let c = nav.cells[m as usize];
                    if fits(c) && yard(w, c) && !roofed(w, c, c[1] + 16) && out.insert(m) {
                        q.push(m);
                    }
                }
            }
        }
    }
    let mut all: Vec<(u8, Cell, u32, &'static str)> = vec![];
    for (n, o) in found {
        let (at, from) = (nav.cells[n as usize], nav.cells[o as usize]);
        // Дверь соседнего дома не наша; крыльцо и тамбур бывают за чертой участка.
        let near = at[0] >= r.x0 - 3 && at[0] <= r.x1 + 3 && at[2] >= r.z0 - 3 && at[2] <= r.z1 + 3;
        if !near || !r.has(at[0], at[2]) && c.place_at(at).is_some() {
            continue;
        }
        let b = w.get(at);
        let (rank, what) = if b == B::Ladder {
            if !(1..4).all(|h| w.get([at[0], at[1] + h, at[2]]) == B::Ladder) {
                continue;
            }
            (2, "пожарная лестница")
        } else if gate(b) {
            // По обе стороны двор: это калитка.
            if nav.near[n as usize].iter().all(|m| *m == NONE || out.contains(m)) {
                continue;
            }
            match b {
                _ if at[1] <= G => (1, "спуск в подвал"),
                B::SteelLocked => (3, "железная дверь"),
                B::Locked => (3, "запертая дверь"),
                B::Boards => (3, "заколоченная дверь"),
                _ => (0, "дверь"),
            }
        } else if from[1] <= G {
            (1, "спуск в подвал")
        } else if from[1] > at[1] && r.has(from[0], from[2]) {
            (1, "выбитое окно")
        } else {
            (0, "пролом")
        };
        all.push((rank, at, o, what));
    }
    // Сперва то, через что выйти проще. Створки одной двери и вся ширина одного пролома — один выход.
    all.sort_unstable_by_key(|e| (e.0, e.1, e.2));
    let (mut exits, mut taken): (Vec<Exit>, Vec<(Cell, &str)>) = (vec![], vec![]);
    for (_, at, o, what) in all {
        let twin = taken.iter().any(|(c, w)| *w == what && (c[0] - at[0]).abs() + (c[2] - at[2]).abs() <= 1 && (c[1] - at[1]).abs() <= 1);
        taken.push((at, what));
        if !twin {
            exits.push(Exit { at, what, post: post(nav, &out, o, at) });
        }
    }
    exits
}
/// Место у выхода: ближайшая клетка на земле не ближе двух шагов, из равных — та, что дальше от двери.
fn post(nav: &Nav, out: &HashSet<u32>, o: u32, door: Cell) -> u32 {
    let (mut line, mut seen, mut k) = (vec![(o, 0)], HashSet::from([o]), 0);
    // Шаги, расстояние до двери, клетка.
    let mut best: Option<(i32, i32, u32)> = None;
    while let Some(&(n, d)) = line.get(k) {
        k += 1;
        if d > best.map_or(14, |b| b.0) {
            break;
        }
        let c = nav.cells[n as usize];
        let far = (c[0] - door[0]).pow(2) + (c[2] - door[2]).pow(2);
        if d >= 2 && c[1] == G + 1 && best.is_none_or(|b| (far, n) > (b.1, b.2)) {
            best = Some((d, far, n));
        }
        for m in nav.near[n as usize] {
            if m != NONE && out.contains(&m) && seen.insert(m) {
                line.push((m, d + 1));
            }
        }
    }
    best.map_or(o, |b| b.2)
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
            // Снизу вверх по каждой высоте: пол бывает и на цоколе, и в полуподвале. Этаж считается по полу, подвал ниже первого.
            for y in (G - 7..NY - 1).filter(|y| floor.is_none_or(|n| ((y - G - 1).div_euclid(FLOOR) + 1) as i64 == n)) {
                for z in p.r.z0..=p.r.z1 {
                    for x in p.r.x0..=p.r.x1 {
                        let Some(n) = g.nav.at([x, y, z]).filter(|&n| g.main(n) && !seen.contains(&n) && !door(g, n) && !g.c.w.rung([x, y, z])) else { continue };
                        // Смотреть лучше не из угла, а с середины.
                        let at = room(g, n, GLANCE / 2).into_iter().filter(|m| glance(g, m.0, n)).max_by_key(|&(m, d)| (g.nav.near[m as usize].iter().filter(|k| **k != NONE).count(), d, m)).map_or(n, |m| m.0);
                        left.push(at);
                        // Что за шкафом или за углом, отсюда не видно: туда заглянут отдельно.
                        seen.extend(room(g, at, GLANCE).into_iter().map(|m| m.0).filter(|&m| glance(g, at, m)));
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
    gate(g.c.w.get(g.nav.cells[n as usize]))
}
/// Стоя в клетке a, видно того, кто присел в клетке b.
fn glance(g: &Game, a: u32, b: u32) -> bool {
    let (a, b) = (mid(g.nav.cells[a as usize]), mid(g.nav.cells[b as usize]));
    g.c.w.sees([a[0], a[1] + 1.6, a[2]], [b[0], b[1] + 0.8, b[2]])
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

#[cfg(test)]
mod tests {
    use super::*;
    use sim::{Input, Mode};

    const DT: f32 = 1.0 / 20.0;

    /// Дома в два этажа и выше и угол в глубине дома, куда человек забился: рядом меньше всего свободных клеток.
    fn hideouts(g: &Game, n: usize) -> Vec<(usize, u32)> {
        let all: Vec<(usize, u32)> = (0..g.c.places.len()).filter(|&p| (2..=5).contains(&g.c.places[p].floors)).filter_map(|p| {
            let cells = rooms(g, Some(p), [0; 3], Some(2));
            let walls = |m: u32| g.nav.near[m as usize].iter().filter(|k| **k != NONE).count();
            let hide = cells.into_iter().flat_map(|c| room(g, c, GLANCE)).map(|m| m.0).filter(|&m| g.roofed(g.nav.cells[m as usize])).min_by_key(|&m| (walls(m), m))?;
            Some((p, hide))
        }).collect();
        let step = (all.len() / n).max(1);
        all.into_iter().step_by(step).take(n).collect()
    }

    /// Стая, посланная обыскать дом, находит того, кто тихо сидит в углу на втором этаже: комнаты обходят все, а не толпятся у двери.
    #[test]
    fn search_finds_the_hidden() {
        let (mut found, mut late) = (0, vec![]);
        for seed in [2, 5] {
            let spots = hideouts(&Game::new(seed), 5);
            assert_eq!(spots.len(), 5, "сид {seed}: мало домов");
            for (house, hide) in spots {
                let mut g = Game::new(seed);
                (g.players[0].asleep, g.players[0].p) = (None, mid(g.nav.cells[hide as usize]));
                // Одна полная стая у самого дома, остальных нет.
                let k = (0..g.horde.groups.len()).find(|&k| g.horde.count(k) >= horde::PER).expect("большая стая");
                g.horde.bodies.retain(|b| b.group == k);
                command(&mut g, &Order::new(k, Act::Search, format!("{}", house + 1))).expect("дом обыскивают");
                let start = g.horde.groups[k].spots.clone();
                for i in 0..g.horde.bodies.len() {
                    let n = start[i * 3 % start.len()];
                    g.horde.put(i, mid(g.nav.cells[n as usize]), n, 0);
                    let b = &mut g.horde.bodies[i];
                    (b.mode, b.target, b.aware, b.sees) = (Mode::Duty, None, 0.0, false);
                }
                let calm = Input { crouch: true, ..Input::idle(&g.players[0]) };
                let mut t = 0.0;
                while t < 300.0 && g.horde.hunting(0) == 0 {
                    g.step(DT, &[calm]);
                    g.fx.clear();
                    t += DT;
                }
                if t < 300.0 { found += 1 } else { late.push((seed, house + 1, g.nav.cells[hide as usize])) }
            }
        }
        println!("нашли {found} из 10, не нашли {late:?}");
        assert!(found >= 8, "обыск не находит спрятавшегося: {late:?}");
    }
}
