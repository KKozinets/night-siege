//! Крыши. Скат укладывается ступенями с постоянным уклоном: на блок вверх через один блок или через два.
//!
//! Крыша сложного дома складывается из частей (`Part`): у каждой свой прямоугольник и форма, в каждой клетке видна
//! самая высокая. Так сами собой получаются ендовы, щипцы над выступами и слуховые окна.
use crate::city::*;
use crate::houses::*;
use world::*;

/// Часть крыши над прямоугольником чертежа. Свес на блок во все стороны.
#[derive(Clone, Copy)]
pub(crate) struct Part {
    pub r: Rect,
    pub top: Top,
    /// Пологий скат: блок вверх на два вбок.
    pub soft: bool,
    /// На сколько блоков приподнята над общим карнизом: слуховое окно посреди ската.
    pub lift: i32,
}
impl Part {
    pub fn new(r: Rect, top: Top, soft: bool) -> Self {
        Part { r, top, soft, lift: 0 }
    }
    /// Слуховое окно: щипец в три клетки шириной, u — середина, v — его стенка. Скат за ним идёт вглубь до конька mid.
    pub fn dormer(u: i32, v: i32, mid: i32, soft: bool) -> Self {
        let b = if mid > v { (v + if soft { 9 } else { 5 }).min(mid) } else { (v - if soft { 9 } else { 5 }).max(mid) };
        Part { r: Rect::new(u - 1, v.min(b), u + 1, v.max(b)), top: Top::Across, soft: false, lift: if soft { 3 } else { 4 } }
    }
    /// Высота ската над карнизом; None — эта часть сюда не доходит.
    fn rise(&self, u: i32, v: i32) -> Option<i32> {
        let r = self.r;
        let (a, b) = ((u - r.x0 + 1).min(r.x1 - u + 1), (v - r.z0 + 1).min(r.z1 - v + 1));
        let out = i32::from(self.lift > 0);
        if a < out || b < out {
            return None;
        }
        let m = match self.top {
            Top::Gable | Top::Mansard => b,
            Top::Across => a,
            Top::Shed => v - r.z0 + 1,
            _ => a.min(b),
        };
        Some(self.lift + if self.top == Top::Mansard { m.min(4) + (m - 4).max(0) / 2 } else if self.soft || self.top == Top::Shed { m / 2 + 1 } else { m })
    }
    fn edge(&self, u: i32, v: i32) -> bool {
        u == self.r.x0 || u == self.r.x1 || v == self.r.z0 || v == self.r.z1
    }
}

impl City {
    /// Кровля над перекрытием: y — первая клетка чердака. full — под скатом глухо, чердака нет.
    /// skip — клетки соседней части дома, которая выше: туда скат не заходит.
    pub(crate) fn cap(&mut self, p: Pen, parts: &[Part], y: i32, (tiles, wall): (B, B), full: bool, skip: &dyn Fn(i32, i32) -> bool) {
        let fold = |f: fn(i32, i32) -> i32, k: fn(&Part) -> i32| parts.iter().map(k).reduce(f).unwrap_or(0);
        let r = Rect::new(fold(i32::min, |t| t.r.x0) - 1, fold(i32::min, |t| t.r.z0) - 1, fold(i32::max, |t| t.r.x1) + 1, fold(i32::max, |t| t.r.z1) + 1);
        let foot = |u: i32, v: i32| parts.iter().any(|t| t.r.has(u, v)) && !skip(u, v);
        let high = |u: i32, v: i32, lift: bool| parts.iter().filter(|t| lift || t.lift == 0).filter_map(|t| t.rise(u, v)).max();
        for u in r.x0..=r.x1 {
            for v in r.z0..=r.z1 {
                let Some(i) = high(u, v, true).filter(|_| !skip(u, v)) else { continue };
                let h = y - 1 + i;
                if !foot(u, v) {
                    // Свесы двух крыш в одном столбце не складываются стопкой: остаётся верхний.
                    let mine = |c: &City, k: i32| c.look(p, u, k, v) == tiles;
                    if self.look(p, u, h, v) == B::Air && !(h + 1..h + 3).any(|k| mine(self, k)) {
                        for k in h - 2..h {
                            if mine(self, k) && self.look(p, u, k - 1, v) == B::Air {
                                self.put(p, u, k, v, B::Air);
                            }
                        }
                        self.put(p, u, h, v, tiles);
                        self.over(p, u, v);
                    }
                    continue;
                }
                self.put(p, u, h, v, tiles);
                let (x, z) = (!foot(u - 1, v) || !foot(u + 1, v), !foot(u, v - 1) || !foot(u, v + 1));
                // Стенка слухового окна: между скатом и его крышей.
                let base = high(u, v, false).unwrap_or(0);
                let bay = parts.iter().find(|t| t.lift > 0 && t.rise(u, v) == Some(i) && i > base && t.edge(u, v));
                for k in y..h {
                    let b = if x || z {
                        // Окна чердака там, где над ними ещё хватает стены.
                        if !full && !(x && z) && (k == y + 1 || k == y + 2) && h - k >= 2 && (if x { v } else { u }).rem_euclid(3) != 0 { B::Glass } else { wall }
                    } else if full {
                        wall
                    } else if let Some(t) = bay.filter(|_| k >= y - 1 + base) {
                        // Под стенкой скат продолжается, иначе перед окном дыра.
                        if k == y - 1 + base { tiles } else if u > t.r.x0 && u < t.r.x1 { B::Glass } else { wall }
                    } else {
                        B::Air
                    };
                    self.put(p, u, k, v, b);
                }
            }
        }
    }

    /// Обычная крыша над домом w на d.
    pub(crate) fn roof(&mut self, p: Pen, (w, d): (i32, i32), y: i32, top: Top, tiles: B, wall: B) {
        self.cap(p, &[Part::new(Rect::new(0, 0, w - 1, d - 1), top, d >= 14)], y, (tiles, wall), false, &|_, _| false);
    }

    /// Стёкла в скате на обе стороны: по ним с крыши возвращаются на чердак. y — первая клетка чердака.
    pub(crate) fn skylights(&mut self, p: Pen, r: Rect, y: i32, tiles: B) {
        for (v0, s) in [(r.z0 + 2, 1), (r.z1 - 2, -1)] {
            // Стекло там, где скат поднимается на ступень: с нижней в него шагают.
            let at = |c: &City, u: i32, v: i32| (y - 1..y + 9).rev().find(|&h| c.look(p, u, h, v) != B::Air).filter(|&h| c.look(p, u, h, v) == tiles);
            let mut can = vec![];
            for u in r.x0 + 3..r.x1 - 3 {
                for v in (0..7).map(|k| v0 + k * s) {
                    if let (Some(a), Some(b), Some(c)) = (at(self, u, v - s), at(self, u, v), at(self, u + 1, v)) && b == a + 1 && c == b && b >= y + 2 && self.look(p, u, b - 1, v) == B::Air {
                        can.push((u, v, b));
                    }
                }
            }
            if !can.is_empty() {
                let (u, v, b) = self.r.pick(&can);
                self.put(p, u, b, v, B::Glass);
                self.put(p, u + 1, b, v, B::Glass);
            }
        }
    }

    /// Шатёр башенки: конус вокруг (cu, cv), у вершины круче.
    pub(crate) fn cone(&mut self, p: Pen, (cu, cv): (i32, i32), rad: i32, y: i32, tiles: B) {
        for a in -rad - 1..=rad + 1 {
            for b in -rad - 1..=rad + 1 {
                let k = rad as f32 + 1.6 - ((a * a + b * b) as f32).sqrt();
                if k < 0.0 {
                    continue;
                }
                let (u, v) = (cu + a, cv + b);
                let h = y - 1 + k as i32 + (k as i32 - rad + 1).max(0);
                for k in y - 1..=h {
                    if self.look(p, u, k, v) == B::Air {
                        self.put(p, u, k, v, tiles);
                    }
                }
                self.over(p, u, v);
            }
        }
    }

    /// Чердаки дома w на d, куда не ведёт лестница: в них влезают через окно щипца и не могут выйти. В такой чердак
    /// ставят приставную лестницу из комнаты под ним, а если ей нет места, закладывают вместе с окнами. y — первая клетка чердака.
    pub(crate) fn attics(&mut self, p: Pen, (w, d): (i32, i32), y: i32, wall: B, foot: &dyn Fn(i32, i32) -> bool) {
        let bare = |c: &City, u: i32, h: i32, v: i32| c.look(p, u, h, v) == B::Air;
        let free = |c: &City, u: i32, v: i32| foot(u, v) && !c.look(p, u, y - 1, v).pass() && bare(c, u, y, v) && bare(c, u, y + 1, v);
        let mut seen: Set<(i32, i32)> = Set::default();
        for (u, v) in (0..w).flat_map(|u| (0..d).map(move |v| (u, v))) {
            if seen.contains(&(u, v)) || !free(self, u, v) {
                continue;
            }
            seen.insert((u, v));
            let (mut room, mut k) = (vec![(u, v)], 0);
            while k < room.len() {
                for (a, b) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let n = (room[k].0 + a, room[k].1 + b);
                    if free(self, n.0, n.1) && seen.insert(n) {
                        room.push(n);
                    }
                }
                k += 1;
            }
            // Верхняя ступень марша или стремянка: сюда поднимаются из дома.
            if room.iter().any(|&(u, v)| matches!(self.look(p, u, y - 1, v), B::Stair | B::Ladder)) {
                continue;
            }
            let can: Vec<(i32, i32)> = room.iter().copied().filter(|&(u, v)| {
                let (x, z) = p.at(u, v);
                // Под стремянкой пол, а не марш: над ступенями она перехватывала бы дорогу наверх.
                room.len() >= 5 && (y - FLOOR..y - 1).all(|h| bare(self, u, h, v)) && self.w.stand([x, y - FLOOR, z]) && self.spare([x, y - FLOOR, z])
            }).collect();
            if !can.is_empty() {
                let (u, v) = self.r.pick(&can);
                (y - FLOOR..y).for_each(|h| self.put(p, u, h, v, B::Ladder));
                let edge = |f: fn(i32, i32) -> i32, k: fn(&(i32, i32)) -> i32| room.iter().map(k).reduce(f).unwrap_or(0);
                let r = Rect::new(edge(i32::min, |c| c.0) - 1, edge(i32::min, |c| c.1) - 2, edge(i32::max, |c| c.0) + 1, edge(i32::max, |c| c.1) + 2);
                self.loft(p, r, y, Rect::new(u - 1, v - 1, u + 1, v + 1), Kind::Village);
                continue;
            }
            for &(u, v) in &room {
                for (a, b) in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)] {
                    for h in y..y + 12 {
                        match self.look(p, u + a, h, v + b) {
                            B::Glass => self.put(p, u + a, h, v + b, wall),
                            B::Air if (a, b) == (0, 0) => self.put(p, u, h, v, wall),
                            _ if (a, b) == (0, 0) => break,
                            _ => {}
                        }
                    }
                }
            }
        }
    }

    /// Чердак: хлам жильцов там, где можно выпрямиться. near — лестница, у неё пусто.
    pub(crate) fn loft(&mut self, p: Pen, r: Rect, y: i32, near: Rect, kind: Kind) {
        let n = self.r.range(1, 4);
        for _ in 0..n * 6 {
            let (u, v) = (self.r.range(r.x0 + 2, r.x1 - 1), self.r.range(r.z0 + 3, r.z1 - 2));
            let free = (-1..=1).all(|a| (-1..=1).all(|b| (0..2).all(|h| self.look(p, u + a, y + h, v + b) == B::Air) && self.look(p, u + a, y - 1, v + b) != B::Air));
            if near.has(u, v) || !free {
                continue;
            }
            let b = self.r.pick(&[B::Crate, B::Crate, B::Shelf, B::Wardrobe]);
            self.loot(p, u, y, v, b, kind);
            if b != B::Crate {
                self.put(p, u, y + 1, v, b);
            }
        }
    }
}

impl City {
    /// Пожарная лестница на каждую плоскую крышу, куда нет другого подъёма: человек туда всё равно спрыгнет с соседнего дома,
    /// и без лестницы улей его там не достанет.
    pub(crate) fn climbs(&mut self) {
        for i in 0..self.places.len() {
            let r = self.places[i].r;
            // Высота, на которой стоят над каждым столбцом дома. Крыша плоская, если почти половина на одной.
            let tops: Vec<i32> = (r.z0..=r.z1).flat_map(|z| (r.x0..=r.x1).map(move |x| (x, z))).filter_map(|(x, z)| (G + 4..NY - 3).rev().find(|&y| self.w.get([x, y - 1, z]) != B::Air).filter(|&y| self.w.stand([x, y, z]))).collect();
            let Some((many, y)) = (G + 4..NY - 3).map(|y| (tops.iter().filter(|t| **t == y).count() as i32, y)).max_by_key(|m| (m.0, -m.1)) else { continue };
            if many < 40 || many * 5 < r.w() * r.d() * 2 {
                continue;
            }
            let up = (r.x0 - 1..=r.x1 + 1).any(|x| (r.z0 - 1..=r.z1 + 1).any(|z| (0..=1).any(|h| self.w.get([x, y - h, z]) == B::Ladder || self.w.get([x, y - h - 1, z]) == B::Stair)));
            if !up && let Some((at, back)) = self.foothold(r, y) {
                for h in at[1]..=y {
                    self.w.put(at[0], h, at[2], B::Ladder);
                }
                // Лаз в парапете.
                for h in y..=y + 1 {
                    self.w.put(back.0, h, back.1, B::Air);
                }
            }
        }
    }
    /// Стремянка на чердаке под окном в скате, по одной на дом: разбив стекло, человек открывает дорогу и телам.
    /// Без неё ряд скатных крыш вплотную — большое место, куда улей не поднимется.
    pub(crate) fn hatches(&mut self) {
        for r in self.places.iter().map(|p| p.r).collect::<Vec<_>>() {
            let w = &self.w;
            let under = |x: i32, z: i32| {
                let b = (G + FLOOR + 3..NY - 3).rev().find(|&y| w.get([x, y, z]) != B::Air)?;
                // Стекло лежит в скате, и на него шагают с нижней ступени.
                let step = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(a, c)| w.stand([x + a, b, z + c]) && (b + 2..NY).all(|y| w.get([x + a, y, z + c]) == B::Air));
                let y = (b - 8..b).rev().find(|&y| w.get([x, y, z]) != B::Air)? + 1;
                // Ящик за стремянкой рукой не достать, проход у двери она стеснит.
                let clear = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().all(|(a, c)| {
                    let n = w.get([x + a, y, z + c]);
                    !n.loot() && !matches!(n, B::Door | B::Locked | B::Boards | B::Ladder)
                });
                // На ступенях стремянка перегородила бы марш.
                (w.get([x, b, z]) == B::Glass && step && b - y >= 2 && w.stand([x, y, z]) && w.get([x, y - 1, z]) != B::Stair && clear).then_some((y, b))
            };
            let spot = (r.z0..=r.z1).flat_map(|z| (r.x0..=r.x1).map(move |x| (x, z))).find_map(|(x, z)| under(x, z).map(|h| (x, z, h)));
            if let Some((x, z, (y, b))) = spot {
                (y..b).for_each(|h| self.w.put(x, h, z, B::Ladder));
            }
        }
    }
    /// Обрывки карнизов и щели между домами: на них выпрыгивают из окна соседа, а дальше ни шагнуть, ни спрыгнуть.
    /// Карниз убирают, щель закладывают той же стеной.
    pub(crate) fn ledges(&mut self) {
        const SAFE: i32 = 2 * FLOOR + 1;
        // Крыша застеклённого балкона длиннее обрывка карниза.
        const MANY: usize = 24;
        let opens = |w: &World, c: Cell| inside(c) && (!w.get(c).solid() || matches!(w.get(c), B::Door | B::Locked | B::Boards | B::Planks | B::Glass));
        let fits = |w: &World, c: Cell| opens(w, c) && opens(w, [c[0], c[1] + 1, c[2]]);
        for r in self.places.iter().map(|p| p.r).collect::<Vec<_>>() {
            for (x, z) in (r.x0 - 2..=r.x1 + 2).flat_map(|x| (r.z0 - 2..=r.z1 + 2).map(move |z| (x, z))) {
                for y in G + 1..NY - 3 {
                    let w = &self.w;
                    let hangs = y > G + SAFE + 1 && !w.get([x, y - 1, z]).pass() && w.get([x, y - 2, z]) == B::Air;
                    let walls = [(1, 0), (-1, 0), (0, 1), (0, -1)].map(|(a, b)| w.get([x + a, y, z + b])).into_iter().filter(|b| crate::entries::masonry(*b) && *b != B::Glass).collect::<Vec<_>>();
                    if !(hangs || walls.len() >= 3) || !w.stand([x, y, z]) || w.rung([x, y, z]) {
                        continue;
                    }
                    let mut all = vec![[x, y, z]];
                    let mut k = 0;
                    while k < all.len() && all.len() <= MANY {
                        let c = all[k];
                        k += 1;
                        if w.rung(c) {
                            all.resize(MANY + 1, c);
                            break;
                        }
                        for (a, b) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                            let (n, up) = ([c[0] + a, c[1], c[2] + b], [c[0] + a, c[1] + 1, c[2] + b]);
                            let to = if fits(w, n) {
                                (0..=SAFE).map(|h| [n[0], n[1] - h, n[2]]).take_while(|n| opens(w, *n)).find(|n| w.get([n[0], n[1] - 1, n[2]]).solid() || w.rung(*n))
                            } else {
                                (fits(w, up) && opens(w, [c[0], c[1] + 2, c[2]])).then_some(up)
                            };
                            if let Some(to) = to && !all.contains(&to) {
                                all.push(to);
                            }
                        }
                    }
                    if all.len() <= MANY && hangs {
                        self.w.put(x, y - 1, z, B::Air);
                    } else if all.len() <= 8 && !walls.is_empty() {
                        self.w.put(x, y, z, walls[0]);
                    }
                }
            }
        }
    }
    /// Где поставить лестницу до высоты y: глухая стена от земли, наверху есть куда ступить. Клетка у земли и столбец стены.
    pub(crate) fn foothold(&self, r: Rect, y: i32) -> Option<(Cell, (i32, i32))> {
        let bare = |c: Cell| matches!(self.w.get(c), B::Air | B::Leaves | B::Pine);
        let fits = |x: i32, z: i32, (a, b): (i32, i32)| {
            let wall = |h: i32| self.w.get([x + a, h, z + b]);
            let bottom = (G..y).rev().find(|&h| !bare([x, h, z]))? + 1;
            let ground = self.w.stand([x, bottom, z]) && bottom <= G + 3 && !self.by_door(x, bottom, z, 1);
            let blind = (bottom..y).all(|h| wall(h).solid() && !matches!(wall(h), B::Glass | B::Door | B::Locked | B::Boards | B::Planks) && !wall(h).loot());
            let free = (y..=y + 2).all(|h| bare([x, h, z])) && wall(y + 1).pass() && !wall(y).loot() && self.w.stand([x + 2 * a, y, z + 2 * b]);
            (ground && blind && free).then_some(([x, bottom, z], (x + a, z + b)))
        };
        let along = |n: i32| (2..n - 1).rev();
        along(r.w()).flat_map(|u| [((r.x0 + u, r.z0 - 1), (0, 1)), ((r.x0 + u, r.z1 + 1), (0, -1))]).chain(along(r.d()).flat_map(|u| [((r.x0 - 1, r.z0 + u), (1, 0)), ((r.x1 + 1, r.z0 + u), (-1, 0))])).find_map(|((x, z), side)| fits(x, z, side))
    }
}
