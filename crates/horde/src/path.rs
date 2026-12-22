//! Поиск пути по графу клеток.
use crate::*;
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
    matches!(b, B::Locked | B::Boards | B::Planks | B::Glass)
}
/// Во сколько шагов обходится такой проём: обойти два квартала быстрее, чем выламывать дверь.
const SHUT: u32 = 24;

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
    pub(crate) fn path(&mut self, w: &World, nav: &Nav, a: u32, b: u32, who: u32) -> Option<Vec<u32>> {
        if a == b {
            return Some(vec![]);
        }
        let goal = nav.cells[b as usize];
        let h = |c: Cell| ((c[0] - goal[0]).abs() + (c[2] - goal[2]).abs() + (c[1] - goal[1]).abs() * 2) as u32 * 5;
        // Шаг стоит от 4 до 7: неровности размером в несколько клеток гнут путь, как гнёт его живой ходок.
        let cost = |c: Cell| {
            let h = ((c[0] >> 2) as u32).wrapping_mul(0x9E37_79B1) ^ ((c[2] >> 2) as u32).wrapping_mul(0x85EB_CA77) ^ who.wrapping_mul(0xC2B2_AE3D);
            4 + ((h ^ (h >> 13)).wrapping_mul(0x2C1B_3C6D) >> 30) + if shut(w.get(c)) { SHUT * 5 } else { 0 }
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
            if self.budget < -60_000 {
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
