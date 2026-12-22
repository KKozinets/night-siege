//! Поиск пути по графу клеток.
use crate::*;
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

impl Horde {
    /// A* по графу клеток; None, если не хватило бюджета на этот шаг.
    pub(crate) fn path(&mut self, nav: &Nav, a: u32, b: u32) -> Option<Vec<u32>> {
        if a == b {
            return Some(vec![]);
        }
        let goal = nav.cells[b as usize];
        let h = |c: Cell| ((c[0] - goal[0]).abs() + (c[2] - goal[2]).abs() + (c[1] - goal[1]).abs() * 2) as u32;
        let mut came: Map<u32, (u32, u32)> = Map::default();
        let mut q = BinaryHeap::new();
        came.insert(a, (a, 0));
        q.push((std::cmp::Reverse(h(nav.cells[a as usize])), a));
        while let Some((_, c)) = q.pop() {
            if c == b {
                let mut out = vec![b];
                let mut k = b;
                while came[&k].0 != a {
                    k = came[&k].0;
                    out.push(k);
                }
                return Some(out);
            }
            self.budget -= 1;
            if self.budget < -60_000 {
                return None;
            }
            let g = came[&c].1 + 1;
            for n in nav.near[c as usize] {
                if n != NONE && came.get(&n).is_none_or(|o| g < o.1) {
                    came.insert(n, (c, g));
                    q.push((std::cmp::Reverse(g + h(nav.cells[n as usize])), n));
                }
            }
        }
        None
    }
}
