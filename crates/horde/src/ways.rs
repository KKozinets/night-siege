//! Как войти и как выйти: выходы дома и проходы в ограде.
use crate::*;
use citygen::Rect;
use std::collections::HashSet;

/// Выход дома на улицу.
#[derive(Clone, Copy, Debug)]
pub struct Exit {
    /// Дверь, клетка за проломом или низ лестницы.
    pub at: Cell,
    pub what: &'static str,
    /// Где встать, чтобы отсюда не вышли: на земле, в двух шагах. Подвал сторожат у верха спуска.
    pub post: u32,
}
pub fn gate(b: B) -> bool {
    b.door()
}
fn roofed(w: &World, c: Cell, to: i32) -> bool {
    (c[1] + 2..=to).any(|y| w.get([c[0], y, c[2]]).solid())
}
/// Клетка двора или улицы: траншея у подвала и крыльцо под козырьком тоже. Правило то же, что в `citygen::Outside`.
pub fn outdoor(w: &World, c: Cell) -> bool {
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
    let mut q: Vec<u32> = rim.filter_map(|(x, z)| nav.at([x, G + 1, z])).filter(|&n| outdoor(w, nav.cells[n as usize])).collect();
    let mut out: HashSet<u32> = q.iter().copied().collect();
    let mut found: Vec<(u32, u32)> = vec![];
    while let Some(o) = q.pop() {
        for n in nav.near[o as usize].into_iter().filter(|&n| n != NONE) {
            let to = nav.cells[n as usize];
            if out.contains(&n) || !fits(to) {
                continue;
            }
            if outdoor(w, to) {
                out.insert(n);
                q.push(n);
                continue;
            }
            found.push((n, o));
            if gate(w.get(to)) {
                // Калитка в заборе: за ней двор под открытым небом, обход идёт дальше.
                for m in nav.near[n as usize].into_iter().filter(|&m| m != NONE) {
                    let c = nav.cells[m as usize];
                    if fits(c) && outdoor(w, c) && !roofed(w, c, c[1] + 16) && out.insert(m) {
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

/// Проход в ограде места: клетки прохода внутри черты и место снаружи напротив него.
pub(crate) struct Breach {
    pub cells: Vec<u32>,
    pub post: u32,
}
/// Проходы через черту участка: ворота, калитка, пролом. Соседние клетки одного прохода вместе, широкий проход первым.
/// Пусто, если ограды нет и почти вся черта открыта.
pub(crate) fn breaches(nav: &Nav, links: &[u16], r: Rect) -> Vec<Breach> {
    let rim = (r.x0..=r.x1).flat_map(|x| [(x, r.z0), (x, r.z1)]).chain((r.z0 + 1..r.z1).flat_map(|z| [(r.x0, z), (r.x1, z)]));
    let mut open: Vec<(u32, u32)> = vec![];
    for (x, z) in rim {
        for y in G - 1..=G + 3 {
            let Some(n) = nav.at([x, y, z]) else { continue };
            open.extend(nav.near[n as usize].into_iter().filter(|&m| m != NONE && links.get(m as usize).is_some_and(|&l| l != FAR)).find(|&m| !r.has(nav.cells[m as usize][0], nav.cells[m as usize][2])).map(|m| (n, m)));
        }
    }
    if open.len() as i32 > (r.w() + r.d()) * 3 / 2 {
        return vec![];
    }
    open.sort_unstable();
    let mut out = vec![];
    while let Some(first) = open.pop() {
        let mut part = vec![first];
        let mut k = 0;
        while k < part.len() {
            let a = nav.cells[part[k].0 as usize];
            k += 1;
            open.retain(|e| {
                let b = nav.cells[e.0 as usize];
                let near = (0..3).all(|i| (a[i] - b[i]).abs() <= 1);
                if near {
                    part.push(*e);
                }
                !near
            });
        }
        part.sort_unstable();
        // Напротив середины прохода, в двух шагах от него.
        let mut post = part[part.len() / 2].1;
        let from = mid(nav.cells[part[part.len() / 2].0 as usize]);
        for _ in 0..2 {
            let far = |n: u32| dist(mid(nav.cells[n as usize]), from);
            let next = nav.near[post as usize].into_iter().filter(|&m| m != NONE && !r.has(nav.cells[m as usize][0], nav.cells[m as usize][2])).max_by(|&a, &b| far(a).total_cmp(&far(b)).then(b.cmp(&a)));
            post = next.filter(|&n| far(n) > far(post)).unwrap_or(post);
        }
        out.push(Breach { cells: part.into_iter().map(|e| e.0).collect(), post });
    }
    out.sort_by_key(|b| (std::cmp::Reverse(b.cells.len()), b.cells[0]));
    out
}

/// Проходы внутрь места для штурма: клетка прохода и место снаружи. У огороженного места это ворота и проломы, у дома двери.
pub fn gates(c: &City, nav: &Nav, links: &[u16], place: usize) -> Vec<Gate> {
    let r = c.places[place].r;
    let mut all: Vec<Gate> = breaches(nav, links, r).into_iter().map(|b| Gate { at: b.cells[b.cells.len() / 2], post: b.post }).collect();
    if all.len() < 2 || c.places[place].kind != citygen::Kind::Army {
        let main = |n: u32| links.get(n as usize).is_some_and(|&l| l != FAR);
        let doors: Vec<Gate> = ways(c, nav, r).into_iter().filter_map(|e| nav.at(e.at).map(|at| Gate { at, post: e.post })).filter(|g| main(g.post) && main(g.at)).collect();
        if !doors.is_empty() {
            all = doors;
        }
    }
    all
}

/// Места для засады: под крышей или за стеной, откуда не видно ни одного входа, но до входа рукой подать.
/// doors — входы, near — откуда искать. Мест выходит до n, не ближе двух клеток друг к другу.
pub fn lurk(w: &World, nav: &Nav, near: u32, doors: &[u32], n: usize) -> Vec<u32> {
    let eyes: Vec<V3> = doors.iter().map(|&d| nav.cells[d as usize]).map(|c| [c[0] as f32 + 0.5, c[1] as f32 + 1.6, c[2] as f32 + 0.5]).collect();
    let mut out: Vec<u32> = vec![];
    let mut spare: Vec<u32> = vec![];
    for &m in &around(nav, near, 700, 1) {
        let c = nav.cells[m as usize];
        if out.len() >= n {
            break;
        }
        if w.get(c) != B::Air || out.iter().chain(&spare).any(|&o| dist(mid(nav.cells[o as usize]), mid(c)) < 2.0) {
            continue;
        }
        let head = [c[0] as f32 + 0.5, c[1] as f32 + 1.5, c[2] as f32 + 0.5];
        // Проход занимать нельзя: сквозь него идут.
        let narrow = nav.near[m as usize][..4].iter().filter(|k| **k != NONE).count() < 2;
        if !narrow && eyes.iter().all(|&e| dist(e, head) > 1.5 && !w.sees(e, head)) {
            out.push(m);
        } else if spare.len() < n {
            spare.push(m);
        }
    }
    // Пустой зал без углов: спрятаться негде, стоят как придётся.
    let left = n.saturating_sub(out.len());
    if out.len() < n / 3 { out.extend(spare.into_iter().take(left)) }
    out
}

/// Подножие лестницы дома: последняя клетка нижнего этажа на пути от входа наверх.
pub fn stair(nav: &Nav, r: Rect, door: u32) -> Option<u32> {
    let base = nav.cells[door as usize][1];
    let (mut from, mut q): (Map<u32, u32>, std::collections::VecDeque<u32>) = (Map::default(), [door].into());
    from.insert(door, door);
    while let Some(n) = q.pop_front() {
        let c = nav.cells[n as usize];
        if c[1] >= base + FLOOR {
            let mut k = n;
            while nav.cells[k as usize][1] > base && k != door {
                k = from[&k];
            }
            return Some(k);
        }
        if from.len() > 4000 {
            break;
        }
        for m in nav.near[n as usize].into_iter().filter(|&m| m != NONE) {
            let c = nav.cells[m as usize];
            if r.has(c[0], c[2]) && c[1] >= base - 1 && !from.contains_key(&m) {
                from.insert(m, n);
                q.push_back(m);
            }
        }
    }
    None
}
