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
    pub(crate) fn path(&mut self, nav: &Nav, a: u32, b: u32) -> Option<Vec<u32>> {
        if a == b {
            return Some(vec![]);
        }
        let goal = nav.cells[b as usize];
        let h = |c: Cell| ((c[0] - goal[0]).abs() + (c[2] - goal[2]).abs() + (c[1] - goal[1]).abs() * 2) as u32;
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
            let g = seen[c as usize].g + 1;
            for n in nav.near[c as usize] {
                if n != NONE && (seen[n as usize].mark != mark || g < seen[n as usize].g) {
                    seen[n as usize] = Step { mark, from: c, g };
                    q.push((Reverse(g + h(nav.cells[n as usize])), n));
                }
            }
        }
        None
    }
}
