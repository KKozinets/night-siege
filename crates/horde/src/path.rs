//! Поиск пути по графу клеток.
use crate::*;
use citygen::Rect;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashSet, VecDeque};

/// Клетки вокруг места: обход графа вширь, каждая skip-я из n * skip ближайших.
pub fn around(nav: &Nav, at: u32, n: usize, skip: usize) -> Vec<u32> {
    let (mut q, mut seen, mut out) = (VecDeque::from([at]), HashSet::from([at]), vec![]);
    while let Some(c) = q.pop_front() {
        out.push(c);
        if out.len() >= n * skip {
            break;
        }
        for m in nav.near[c as usize] {
            if m != NONE && seen.insert(m) {
                q.push_back(m);
            }
        }
    }
    out.into_iter().step_by(skip).collect()
}

/// Проём, который придётся ломать: это долго и слышно на всю улицу.
pub(crate) fn shut(b: B) -> bool {
    matches!(b, B::Locked | B::Boards | B::Planks | B::Glass | B::SteelLocked | B::Prop)
}
/// Во сколько шагов обходится такой проём: обойти два квартала быстрее, чем выламывать дверь.
const SHUT: u32 = 24;

/// Клетка на подоконнике или на низком заборе, если идти через неё в сторону d: опора поднимается из пола, а перед ней и за ней ниже.
/// Через такое не идут, а перелезают. По ступеням, наоборот, дальше всегда выше, а на кочку просто наступают.
pub fn ledge(w: &World, c: Cell, d: [i32; 2]) -> bool {
    let low = |s: i32| (-1..=0).all(|y| w.get([c[0] + d[0] * s, c[1] + y, c[2] + d[1] * s]).pass());
    let under = w.get([c[0], c[1] - 1, c[2]]);
    d[0].abs() + d[1].abs() == 1 && under.solid() && !matches!(under, B::Grass | B::Dirt | B::Sand | B::Moss | B::Snow | B::Gravel | B::Stair) && w.get(c).pass() && low(1) && low(-1)
}

/// Есть ли у клетки a шаг в клетку b. Не всякий шаг обратим: со второй ступени лестницы сходят сразу на тротуар,
/// а с тротуара встают только на первую. Поле шагов до цели считают лишь по тем шагам, которые ведут к ней,
/// иначе у подножия лестницы тела стоят: соседние клетки кажутся одинаково далёкими.
pub(crate) fn leads(nav: &Nav, a: u32, b: u32) -> bool {
    nav.near[a as usize].contains(&b)
}

/// Шаги до цели для погони, не дальше max. bar — клетки, через которые не ходят. d — прошлое поле: память под него уже есть, и новую не просят. Запертый проём стоит SHUT шагов: открытую дверь рядом тела предпочтут выламыванию.
pub(crate) fn hound(w: &World, nav: &Nav, goal: u32, max: u16, mut d: Vec<u16>, bar: &[u32]) -> Vec<u16> {
    d.clear();
    d.resize(nav.cells.len(), FAR);
    // Ноль дешевле любого шага, поэтому обход туда не зайдёт.
    bar.iter().for_each(|&n| d[n as usize] = 0);
    let mut q = VecDeque::from([goal]);
    d[goal as usize] = 0;
    while let Some(c) = q.pop_front() {
        let at = d[c as usize];
        for n in nav.near[c as usize] {
            // Дешевле шага не войти: у посчитанных соседей блок не смотрят.
            if n == NONE || d[n as usize] <= at + 1 {
                continue;
            }
            let k = at + if shut(w.get(nav.cells[n as usize])) { SHUT as u16 } else { 1 };
            // Через дверь дошли раньше, а в обход вышло короче: шаги пересчитываются.
            if k <= max && k < d[n as usize] && leads(nav, n, c) {
                d[n as usize] = k;
                q.push_back(n);
            }
        }
    }
    bar.iter().filter(|&&n| n != goal).for_each(|&n| d[n as usize] = FAR);
    d
}

/// Ближайшая к месту клетка, куда улей может дойти. Человек может забраться туда, куда пешком и по лестнице не попасть,
/// например на забор или на скат соседней крыши: тела соберутся под ним.
pub(crate) fn reach(nav: &Nav, links: &[u16], at: Cell) -> Option<u32> {
    let ok = |n: u32| links.get(n as usize).is_some_and(|&l| l != FAR);
    let n = nav.snap(at)?;
    if ok(n) {
        return Some(n);
    }
    let mut best: Option<(i32, u32)> = None;
    for x in -10i32..=10 {
        for z in -10i32..=10 {
            for y in -14..=6 {
                // Высота дешевле: под человеком, а не за стеной соседнего дома.
                let d = (x * x + z * z) * 2 + y * y;
                if best.is_none_or(|b| d < b.0)
                    && let Some(n) = nav.at([at[0] + x, at[1] + y, at[2] + z]).filter(|&n| ok(n))
                {
                    best = Some((d, n));
                }
            }
        }
    }
    Some(best.map_or(n, |b| b.1))
}

/// Как `around`, но под открытым небом и без дверей: здесь стая стоит и бродит.
pub(crate) fn yard(w: &World, nav: &Nav, at: u32, n: usize, skip: usize) -> Vec<u32> {
    let (mut q, mut seen, mut out) = (VecDeque::from([at]), HashSet::from([at]), vec![]);
    while let Some(c) = q.pop_front() {
        out.push(c);
        if out.len() >= n * skip {
            break;
        }
        for m in nav.near[c as usize] {
            if m != NONE && seen.insert(m) && w.get(nav.cells[m as usize]) == B::Air {
                q.push_back(m);
            }
        }
    }
    out.into_iter().step_by(skip).collect()
}

/// Прогулка без цели на n шагов: тело держит направление, у стены и иногда просто так сворачивает.
/// Путь, как у A*: следующий шаг в конце. Двери не открывает.
pub(crate) fn stroll(w: &World, nav: &Nav, r: &mut Rng, from: u32, n: usize) -> Vec<u32> {
    // Порядок соседей: +X -X +Z -Z.
    let mut way = r.range(0, 4) as usize;
    let side = r.range(0, 2) as usize;
    let (mut at, mut out) = (from, vec![]);
    let len = n / 2 + r.range(0, n as i32) as usize;
    for _ in 0..len {
        if r.chance(0.16) {
            way = (way + 2 + side) % 4;
        }
        let cross = [(way + 2 + side) % 4, (way + 2 + (side ^ 1)) % 4];
        // Наискось: шаг вбок между шагами вперёд.
        let first = if r.chance(0.3) { cross[0] } else { way };
        let Some(next) = [first, way, cross[0], cross[1]].into_iter().map(|k| nav.near[at as usize][k]).find(|&m| m != NONE && !out.contains(&m) && m != from && w.get(nav.cells[m as usize]) == B::Air) else { break };
        out.push(next);
        at = next;
    }
    out.reverse();
    out
}

/// Память поиска: откуда пришли в клетку и за сколько шагов. mark отличает этот поиск от прошлых, чистить её не нужно.
#[derive(Default)]
pub(crate) struct Maze {
    seen: Vec<Step>,
    mark: u32,
    q: BinaryHeap<(Reverse<u32>, u32)>,
}
#[derive(Clone, Copy, Default)]
struct Step {
    mark: u32,
    from: u32,
    g: u32,
}

impl Horde {
    /// A* по графу клеток; None, если не хватило бюджета на этот шаг.
    /// who — чей это путь: каждому телу свои места кажутся удобнее, поэтому двое к одной цели идут разными дорогами.
    /// shun — место, которое обходят снаружи: перед штурмом через дом к чёрному ходу не идут.
    pub(crate) fn path(&mut self, w: &World, nav: &Nav, a: u32, b: u32, who: u32, shun: Option<Rect>) -> Option<Vec<u32>> {
        if a == b {
            return Some(vec![]);
        }
        let goal = nav.cells[b as usize];
        let h = |c: Cell| ((c[0] - goal[0]).abs() + (c[2] - goal[2]).abs() + (c[1] - goal[1]).abs() * 2) as u32 * 5;
        // Шаг стоит от 4 до 7: неровности размером в несколько клеток гнут путь, как гнёт его живой ходок.
        let cost = |c: Cell| {
            let h = ((c[0] >> 2) as u32).wrapping_mul(0x9E37_79B1) ^ ((c[2] >> 2) as u32).wrapping_mul(0x85EB_CA77) ^ who.wrapping_mul(0xC2B2_AE3D);
            4 + ((h ^ (h >> 13)).wrapping_mul(0x2C1B_3C6D) >> 30) + if shut(w.get(c)) { SHUT * 5 } else { 0 } + if shun.is_some_and(|r| r.has(c[0], c[2])) { 60 } else { 0 }
        };
        let Maze { seen, mark, q } = &mut self.maze;
        if seen.len() < nav.cells.len() || *mark == u32::MAX {
            *mark = 0;
            seen.clear();
            seen.resize(nav.cells.len(), Step::default());
        }
        *mark += 1;
        let mark = *mark;
        q.clear();
        let mut left = 40_000;
        seen[a as usize] = Step { mark, from: a, g: 0 };
        q.push((Reverse(h(nav.cells[a as usize])), a));
        while let Some((_, c)) = q.pop() {
            if c == b {
                let mut out = vec![b];
                let mut k = b;
                while seen[k as usize].from != a {
                    k = seen[k as usize].from;
                    out.push(k);
                }
                return Some(out);
            }
            self.budget -= 1;
            left -= 1;
            // Одно тело не съедает поиск всех остальных: до цели, скорее всего, не дойти.
            if self.budget < -60_000 || left == 0 {
                return None;
            }
            for n in nav.near[c as usize] {
                if n == NONE {
                    continue;
                }
                let g = seen[c as usize].g + cost(nav.cells[n as usize]);
                if seen[n as usize].mark != mark || g < seen[n as usize].g {
                    seen[n as usize] = Step { mark, from: c, g };
                    q.push((Reverse(g + h(nav.cells[n as usize])), n));
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Человек в доме: ближняя дверь заперта, открытая дальше. Погоня идёт к открытой.
    #[test]
    fn open_door_beats_locked_one() {
        let mut w = World::empty();
        for x in 0..40 {
            for z in 0..40 {
                w.put(x, 4, z, B::Concrete);
            }
        }
        // Стена от края до края с двумя проёмами.
        for x in 0..40 {
            for y in 5..8 {
                w.put(x, y, 20, B::Brick);
            }
        }
        for (x, b) in [(10, B::Locked), (18, B::Door)] {
            for y in 5..7 {
                w.put(x, y, 20, b);
            }
        }
        let nav = Nav::new(&w);
        let at = |x, z| nav.at([x, 5, z]).expect("клетка пола");
        let f = hound(&w, &nav, at(10, 23), 90, vec![], &[]);
        // Тело прямо за запертой дверью спускается по полю шагов.
        let mut n = at(10, 17);
        while f[n as usize] > 0 {
            assert!(nav.cells[n as usize] != [10, 5, 20], "ломает запертую дверь");
            n = nav.near[n as usize].into_iter().filter(|&m| m != NONE).min_by_key(|&m| f[m as usize]).expect("сосед");
        }
    }
}
