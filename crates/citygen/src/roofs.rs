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
