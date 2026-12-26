//! Круг у человека: погоня встаёт вокруг него, по телу на клетку, а не друг в друге. У запертой двери так же:
//! первые ломают, остальные ждут позади.
//!
//! Места раздаются заново каждый шаг из того, кто где стоит и куда идёт, поэтому в сохранении их нет.
use crate::*;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// С такого числа шагов до человека тело занимает место в круге, а не идёт прямо на него.
pub(crate) const NEAR: u16 = 8;
/// На сколько шагов от цели раздают места и сколько клеток для этого смотрят самое большее.
const DEEP: u8 = 12;
const MOST: usize = 256;
/// Шаг в обход круга во столько раз дешевле, чем место на клетку дальше от человека.
const DETOUR: f32 = 0.2;
/// Больше стольких тел дверь разом не ломают: остальным не подступиться.
const JAM: usize = 3;
/// С такого расстояния тело замахивается.
pub(crate) const REACH: f32 = 1.45;
/// Дотуда от двери до неё достают руки.
const ARM: f32 = 1.6;

/// Место тела у цели погони.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Spot {
    pub cell: u32,
    /// Дверь, которую отсюда ломают.
    pub door: Option<u32>,
}

/// Клетки вокруг цели, откуда к ней можно дойти, не ломая дверей, от ближних к дальним.
struct Patch {
    cells: Vec<u32>,
    /// Насколько место плохое: расстояние до цели, а за углом и дальше.
    rank: Vec<f32>,
    id: Map<u32, u16>,
}

impl Patch {
    /// goal — клетка цели, at — где цель на самом деле. field и past: берутся только клетки, от которых до человека больше past шагов.
    fn new(w: &World, nav: &Nav, goal: u32, at: V3, field: &[u16], past: Option<u16>) -> Self {
        let (mut cells, mut deep, mut id) = (vec![goal], vec![0u8], Map::default());
        id.insert(goal, 0u16);
        let mut k = 0;
        while k < cells.len() && cells.len() < MOST {
            let (c, d) = (cells[k], deep[k]);
            k += 1;
            if d == DEEP {
                break;
            }
            for n in nav.near[c as usize] {
                if n != NONE && !id.contains_key(&n) && leads(nav, n, c) && !shut(w.get(nav.cells[n as usize])) && past.is_none_or(|p| field.get(n as usize).is_some_and(|&f| f != FAR && f > p)) {
                    id.insert(n, cells.len() as u16);
                    cells.push(n);
                    deep.push(d + 1);
                }
            }
        }
        let rank = cells.iter().zip(&deep).map(|(&n, &d)| {
            let c = nav.cells[n as usize];
            // В проёме стоят, только если больше негде: через него идут остальные.
            let door = if w.get(c).ajar() || w.get(c).latched() { 1.0 } else { 0.0 };
            // Откуда человека достают, оттуда и бьют: ближе подходить незачем, и за идущим не забегают вперёд.
            dist(mid(c), at).max(d as f32 * 0.7).max(REACH) + door
        }).collect();
        Patch { cells, rank, id }
    }

    /// Дорога внутри круга, следующий шаг в конце. Мимо стоящих обходят, а если обойти негде, протискиваются.
    fn way(&self, nav: &Nav, from: u32, to: u32, toll: impl Fn(u32) -> u32) -> Option<Vec<u32>> {
        let (a, b) = (*self.id.get(&from)?, *self.id.get(&to)?);
        let mut best = vec![(u32::MAX, a); self.cells.len()];
        best[a as usize].0 = 0;
        let mut q = BinaryHeap::from([(Reverse(0u32), a)]);
        while let Some((Reverse(g), k)) = q.pop() {
            if k == b {
                let (mut out, mut k) = (vec![], b);
                while k != a {
                    out.push(self.cells[k as usize]);
                    k = best[k as usize].1;
                }
                return Some(out);
            }
            if g > best[k as usize].0 {
                continue;
            }
            for n in nav.near[self.cells[k as usize] as usize] {
                let Some(&m) = self.id.get(&n) else { continue };
                let g = g + 1 + toll(n);
                if g < best[m as usize].0 {
                    best[m as usize] = (g, k);
                    q.push((Reverse(g), m));
                }
            }
        }
        None
    }
}

impl Horde {
    /// Тело ещё идёт к другому входу: места у этого ему не нужно.
    fn astray(&self, k: usize, i: usize) -> bool {
        let (c, b) = (&self.chase[k], &self.bodies[i]);
        !c.back.field.is_empty() && b.flank == Some(Side::Left) && c.back.field.get(b.node as usize).is_some_and(|&d| d != FAR && d >= NEAR)
    }
    /// Какие клетки заняты погоней: сначала те, где стоят, потом те, куда уже шагают. В узком месте идут друг за другом, а не друг в друге.
    pub(crate) fn hold(&mut self) {
        self.held.clear();
        let chase = |b: &&Body| b.mode == Mode::Chase;
        for (i, b) in self.bodies.iter().enumerate().filter(|(_, b)| chase(b)) {
            self.held.entry(b.node).or_insert(i);
        }
        for (i, b) in self.bodies.iter().enumerate().filter(|(_, b)| chase(b) && b.speed > 0.0) {
            if let Some(&n) = b.path.last() {
                self.held.entry(n).or_insert(i);
            }
        }
    }

    /// Раздать места погоне, которая уже рядом с человеком или у запертой двери на пути к нему.
    pub(crate) fn rings(&mut self, env: &Env, humans: &[Human]) {
        self.bodies.iter_mut().for_each(|b| b.spot = None);
        let (w, nav) = (&env.city.w, env.nav);
        let mut taken: Set<u32> = Set::default();
        for (k, h) in humans.iter().enumerate() {
            let chase = &self.chase[k];
            if !h.alive || chase.field.is_empty() {
                continue;
            }
            let far = |n: u32| chase.field.get(n as usize).copied().unwrap_or(FAR);
            let pack: Vec<usize> = (0..self.bodies.len()).filter(|&i| self.bodies[i].mode == Mode::Chase && self.bodies[i].target == Some(k) && !self.herds(env, k, i)).collect();
            // Запертые двери, в которые уже упёрлись.
            let mut doors: Vec<u32> = pack.iter().filter_map(|&i| self.bodies[i].path.last().copied()).filter(|&n| far(n) != FAR && shut(w.get(nav.cells[n as usize]))).collect();
            doors.sort_unstable();
            doors.dedup();
            let core = chase.at;
            // Очередь у занятой лестницы тоже стоит на своих местах, иначе внизу все лезли бы в одно тело.
            let mut order: Vec<usize> = pack.iter().copied().filter(|&i| far(self.bodies[i].node) < DEEP as u16).collect();
            order.sort_by_key(|&i| (far(self.bodies[i].node), i));
            let stands: Set<u32> = order.iter().filter(|&&i| self.bodies[i].speed == 0.0).map(|&i| self.bodies[i].node).collect();
            let mut line: Set<u32> = Set::default();
            for &i in &order {
                let n = self.bodies[i].node;
                let Some(m) = nav.near[n as usize].into_iter().filter(|&m| m != NONE && far(m) < far(n)).min_by_key(|&m| (far(m), m)) else { continue };
                let (a, b) = (nav.cells[n as usize], nav.cells[m as usize]);
                if (a[0], a[2]) == (b[0], b[2]) && stands.contains(&m) || line.contains(&m) {
                    line.insert(n);
                }
            }
            let near: Vec<usize> = pack.iter().copied().filter(|&i| (far(self.bodies[i].node) < NEAR || line.contains(&self.bodies[i].node)) && !self.astray(k, i)).collect();
            let mut jobs = vec![];
            if !near.is_empty() {
                jobs.push((Patch::new(w, nav, core, chase.last.unwrap_or(h.p), &[], None), None, near));
            }
            for d in doors {
                let patch = Patch::new(w, nav, d, mid(nav.cells[d as usize]), &chase.field, Some(far(d)));
                // Идёт ли тело к этой двери.
                let through = |i: usize| {
                    if self.astray(k, i) {
                        return self.bodies[i].path.last() == Some(&d);
                    }
                    let mut n = self.bodies[i].node;
                    for _ in 0..=DEEP {
                        let Some(m) = nav.near[n as usize].into_iter().filter(|&m| m != NONE).min_by_key(|&m| (far(m), m)).filter(|&m| far(m) < far(n)) else { return false };
                        if m == d || self.bodies[i].path.last() == Some(&d) {
                            return true;
                        }
                        n = m;
                    }
                    false
                };
                let who = pack.iter().copied().filter(|&i| patch.id.contains_key(&self.bodies[i].node) && through(i)).collect();
                jobs.push((patch, Some(d), who));
            }
            for (patch, door, mut who) in jobs {
                // Место тела — конец его дороги, пока он в круге: кто уже идёт к месту, того не сбивают.
                let claim = |b: &Body| b.path.first().and_then(|n| patch.id.get(n)).or(patch.id.get(&b.node)).copied();
                who.retain(|&i| self.bodies[i].spot.is_none() && patch.id.contains_key(&self.bodies[i].node));
                let rank = |k: Option<u16>| k.map_or(f32::INFINITY, |k| patch.rank[k as usize]);
                who.sort_by(|&a, &b| {
                    // Дверь выламывают те, кто делает это быстрее.
                    let weak = |i: usize| door.is_some() && self.crafts.has(Craft::Roles) && self.bodies[i].breed != Breed::Heavy;
                    let key = |i: usize| (rank(claim(&self.bodies[i])), rank(patch.id.get(&self.bodies[i].node).copied()));
                    let (a, b) = ((key(a), a), (key(b), b));
                    weak(a.1).cmp(&weak(b.1)).then(a.0.0.total_cmp(&b.0.0)).then(a.0.1.total_cmp(&b.0.1)).then(a.1.cmp(&b.1))
                });
                let on = |c: Cell| humans.iter().any(|h| h.alive && (h.p[1] - c[1] as f32).abs() < 1.0 && math::hypot(h.p[0] - c[0] as f32 - 0.5, h.p[2] - c[2] as f32 - 0.5) < 0.6);
                let mut free: Vec<bool> = patch.cells.iter().map(|&n| !taken.contains(&n) && Some(n) != door && !on(nav.cells[n as usize])).collect();
                let mut jam = 0;
                for &i in &who {
                    let Some(from) = claim(&self.bodies[i]) else { continue };
                    let a = nav.cells[patch.cells[from as usize] as usize];
                    let cost = |k: usize| {
                        let c = nav.cells[patch.cells[k] as usize];
                        patch.rank[k] + DETOUR * ((a[0] - c[0]).abs() + (a[1] - c[1]).abs() + (a[2] - c[2]).abs()) as f32
                    };
                    let best = (0..free.len()).filter(|&k| free[k]).min_by(|&x, &y| cost(x).total_cmp(&cost(y)));
                    // Мест не хватило: ждёт, где стоит.
                    let cell = best.map_or(self.bodies[i].node, |k| patch.cells[k]);
                    if let Some(k) = best {
                        free[k] = false;
                    }
                    taken.insert(cell);
                    let d = door.filter(|&d| jam < JAM && dist(mid(nav.cells[cell as usize]), mid(nav.cells[d as usize])) < ARM);
                    jam += usize::from(d.is_some());
                    self.bodies[i].spot = Some(Spot { cell, door: d });
                }
                let mut settled: Map<u32, usize> = who.iter().filter(|&&i| self.bodies[i].spot.is_some_and(|s| s.cell == self.bodies[i].node)).map(|&i| (self.bodies[i].node, i)).collect();
                for &first in &who {
                    let mut i = first;
                    // Дорогу загородил тот, кто уже встал: он уходит на дальнее место, а пришедший занимает его. Так круг у дверей не закупоривает вход.
                    for _ in 0..JAM * 2 {
                        let b = &self.bodies[i];
                        let Some(s) = b.spot.filter(|s| s.cell != b.node) else { break };
                        // Начатый шаг тело доводит до конца: человек идёт, места меняются, и иначе оно топталось бы на месте.
                        let step = b.path.last().copied().filter(|n| nav.near[b.node as usize].contains(n) && !settled.contains_key(n) && patch.id.contains_key(n));
                        if step.is_some() && b.path.first() == Some(&s.cell) {
                            break;
                        }
                        let toll = |n: u32| if on(nav.cells[n as usize]) { 12 } else if settled.contains_key(&n) { 5 } else { 0 };
                        let way = step.and_then(|n| patch.way(nav, n, s.cell, toll).map(|mut p| {
                            p.push(n);
                            p
                        })).or_else(|| patch.way(nav, b.node, s.cell, toll));
                        let Some(mut way) = way else {
                            // Туда отсюда не пройти: остаётся на своём месте.
                            self.bodies[i].spot = Some(Spot { cell: self.bodies[i].node, door: s.door });
                            break;
                        };
                        let Some(k) = way.iter().rposition(|n| settled.contains_key(n)) else {
                            self.bodies[i].path = way;
                            break;
                        };
                        let Some(o) = settled.remove(&way[k]) else { break };
                        way.drain(..k);
                        self.bodies[i].path = way;
                        (self.bodies[i].spot, self.bodies[o].spot) = (self.bodies[o].spot, Some(s));
                        i = o;
                    }
                }
            }
        }
    }
}

/// Стоящее в круге тело подвигается к середине своей клетки, чуть сбоку: ровного строя не видно, и соседа оно не задевает.
pub(crate) fn settle(b: &mut Body, c: Cell, dt: f32) {
    for (a, k) in [(0, 0), (1, 2)] {
        let to = c[k] as f32 + 0.5 + b.off[a] * LANE;
        b.p[k] += (to - b.p[k]).clamp(-dt, dt);
    }
}
/// Во сколько раз своя полоса тела в круге уже, чем на просторе.
pub(crate) const LANE: f32 = 0.5;
