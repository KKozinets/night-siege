//! Ещё пять планировок квартиры, кроме тех, что чертит `rooms`: блок удобств у входа, четыре комнаты по кругу, коридор
//! углом, узкие кладовые вдоль коридора и студия с простенком.
//!
//! Оси те же: s — от входной двери вглубь, t — поперёк. Если чертёж не ложится в площадь (срезанный угол, мало места),
//! остаётся анфилада `suite`. Недостающие двери пробивает `mend`.
use crate::city::*;
use crate::rooms::*;

/// Какие из этих планировок годятся площади: номера для `other_plan`, повторами — чаще.
pub(crate) fn more((len, wide): (i32, i32), t0: i32, shared: bool) -> Vec<i32> {
    let mut out = vec![];
    if shared {
        return out;
    }
    if len >= 8 && wide >= 7 {
        out.extend([6, 6, 6]);
    }
    if len >= 8 && wide >= 8 {
        out.extend([7, 7]);
    }
    if len >= 9 && wide >= 9 && !(3..wide - 3).contains(&t0) {
        out.extend([8, 8, 8]);
    }
    if len >= 8 && wide >= 10 && [3, 4].iter().any(|k| t0 == k + 1 || t0 == wide - 2 - k) {
        out.extend([9, 9, 9]);
    }
    if len >= 7 && wide >= 7 && len * wide <= 80 {
        out.extend([10, 10]);
    }
    out
}

impl City {
    pub(crate) fn other_plan(&mut self, n: i32, p: Pen, y: i32, ax: Axes, size: (i32, i32), t0: i32, e: Entry) -> Vec<Room> {
        let made = match n {
            6 => self.core_block(p, y, ax, size, t0, e),
            7 => self.four_round(p, y, ax, size, t0, e),
            8 => self.corner(p, y, ax, size, t0, e),
            9 => self.band(p, y, ax, size, t0, e),
            _ => self.nib(p, y, ax, size, t0, e),
        };
        made.unwrap_or_else(|| self.suite(p, y, ax.rect(0, 0, size.0 - 1, size.1 - 1), e))
    }

    /// Все клетки прямоугольника чертежа свободны: срезанный угол дома сюда не заходит.
    fn blank(&self, p: Pen, y: i32, ax: Axes, (s0, t0): (i32, i32), (s1, t1): (i32, i32)) -> bool {
        (s0..=s1).all(|s| (t0..=t1).all(|t| self.void(p, y, ax.at(s, t))))
    }
    /// Дверь в стене между двумя комнатами: w — клетка стены в осях чертежа, d — в сторону второй комнаты.
    fn link(&mut self, p: Pen, y: i32, ax: Axes, (a, b): (&mut Room, &mut Room), can: &[(i32, i32)], d: (i32, i32), arch: bool) -> bool {
        let good: Vec<(i32, i32)> = can.iter().copied().filter(|w| self.void(p, y, ax.at(w.0 - d.0, w.1 - d.1)) && self.void(p, y, ax.at(w.0 + d.0, w.1 + d.1))).collect();
        if good.is_empty() {
            return false;
        }
        let w = self.r.pick(&good);
        self.way(p, y, ax.at(w.0, w.1), arch);
        a.keep.push(ax.at(w.0 - d.0, w.1 - d.1));
        b.keep.push(ax.at(w.0 + d.0, w.1 + d.1));
        true
    }
    /// Стена поперёк или вдоль чертежа.
    fn cross_wall(&mut self, p: Pen, y: i32, ax: Axes, a: (i32, i32), b: (i32, i32)) {
        for s in a.0..=b.0 {
            for t in a.1..=b.1 {
                self.partition(p, y, ax.at(s, t));
            }
        }
    }
    /// Место стены: в простенке между окнами, если такое есть.
    fn best_cut(&mut self, from: i32, to: i32, ok: impl Fn(i32) -> bool) -> Option<i32> {
        let all: Vec<i32> = (from..=to).collect();
        let good: Vec<i32> = all.iter().copied().filter(|k| ok(*k)).collect();
        if all.is_empty() { None } else { Some(self.r.pick(if good.is_empty() { &all } else { &good })) }
    }

    /// Так строят новостройки: у входа тесная прихожая, по бокам от неё санузел и кухня или кладовая, за ними жилые комнаты.
    fn core_block(&mut self, p: Pen, y: i32, ax: Axes, (len, wide): (i32, i32), t0: i32, e: Entry) -> Option<Vec<Room>> {
        let pier = piers(ax, e);
        let deep = if len >= 10 { self.r.range(3, 5) } else { 3 };
        // По бокам прихожей либо стена дома, либо комната не меньше `ROOMY`.
        let mut can = vec![];
        let side = least(deep);
        for n in least(deep)..=5 {
            for a in (t0 - n + 1).max(0)..=t0 {
                let b = a + n - 1;
                if b < wide && (a == 0 || a > side) && (b == wide - 1 || b < wide - 1 - side) && !(a == 0 && b == wide - 1) {
                    can.push((a, b));
                }
            }
        }
        if can.is_empty() || !self.blank(p, y, ax, (0, 0), (deep, wide - 1)) {
            return None;
        }
        let (a, b) = self.r.pick(&can);
        self.cross_wall(p, y, ax, (deep, 0), (deep, wide - 1));
        let mut hall = Room { role: Role::Hall, ..Room::new(ax.rect(0, a, deep - 1, b), vec![ax.at(0, t0)]) };
        let mut out = vec![];
        for (on, wall, lo, hi, d) in [(a > 0, a - 1, 0, a - 2, -1), (b < wide - 1, b + 1, b + 2, wide - 1, 1)] {
            if !on {
                continue;
            }
            self.cross_wall(p, y, ax, (0, wall), (deep - 1, wall));
            let mut rm = Room::new(ax.rect(0, lo, deep - 1, hi), vec![]);
            let doors: Vec<(i32, i32)> = (0..deep).map(|s| (s, wall)).collect();
            self.link(p, y, ax, (&mut hall, &mut rm), &doors, (0, d), false);
            out.push(rm);
        }
        // Жилые комнаты за стеной: одна или две в ряд, каждая достаёт до прихожей или до соседней.
        let far = Rect::new(deep + 1, 0, len - 1, wide - 1);
        let k = least(len - deep - 1);
        let cut = if wide > 2 * k && (wide >= 11 || self.r.chance(0.6)) { self.best_cut(k, wide - 1 - k, |t| (pier)(false, t)) } else { None };
        let spans: Vec<(i32, i32)> = match cut {
            Some(c) => vec![(0, c - 1), (c + 1, wide - 1)],
            None => vec![(0, wide - 1)],
        };
        if let Some(c) = cut {
            self.cross_wall(p, y, ax, (far.x0, c), (far.x1, c));
        }
        let mut rear: Vec<Room> = spans.iter().map(|s| Room::new(ax.rect(far.x0, s.0, far.x1, s.1), vec![])).collect();
        let mut got = vec![false; rear.len()];
        for (i, s) in spans.iter().enumerate() {
            let doors: Vec<(i32, i32)> = (s.0.max(a)..=s.1.min(b)).map(|t| (deep, t)).collect();
            let arch = self.r.chance(0.2);
            got[i] = self.link(p, y, ax, (&mut hall, &mut rear[i]), &doors, (1, 0), arch);
        }
        if let (Some(c), false) = (cut, got.iter().all(|g| *g)) {
            let doors: Vec<(i32, i32)> = (far.x0..=far.x1).map(|s| (s, c)).collect();
            let (l, r) = rear.split_at_mut(1);
            self.link(p, y, ax, (&mut l[0], &mut r[0]), &doors, (0, 1), false);
        }
        // Длинную комнату делят поперёк: дальняя спальня проходная из ближней.
        if len - deep > 8 {
            let i = self.r.range(0, rear.len() as i32) as usize;
            let (lo, hi) = spans[i];
            let k = least(hi - lo + 1);
            if let Some(c) = self.best_cut(far.x0 + k, far.x1 - k, |s| (pier)(true, s)).filter(|c| rear[i].keep.iter().all(|k| (lo..=hi).all(|t| ax.at(*c, t) != *k))) {
                self.cross_wall(p, y, ax, (c, lo), (c, hi));
                let mut near = Room::new(ax.rect(far.x0, lo, c - 1, hi), vec![]);
                let mut back = Room::new(ax.rect(c + 1, lo, far.x1, hi), vec![]);
                for k in &rear[i].keep {
                    if near.r.has(k.0, k.1) { near.keep.push(*k) } else { back.keep.push(*k) }
                }
                let doors: Vec<(i32, i32)> = (lo..=hi).map(|t| (c, t)).collect();
                self.link(p, y, ax, (&mut near, &mut back), &doors, (1, 0), false);
                rear[i] = near;
                rear.push(back);
            }
        }
        out.extend(rear);
        out.push(hall);
        Some(out)
    }

    /// Четыре комнаты по кругу: из каждой двери в две соседние, поэтому от погони уходят не в тупик.
    fn four_round(&mut self, p: Pen, y: i32, ax: Axes, (len, wide): (i32, i32), t0: i32, e: Entry) -> Option<Vec<Room>> {
        let pier = piers(ax, e);
        let s = self.best_cut(3, len - 4, |s| (pier)(true, s))?;
        let t = self.best_cut(3, wide - 4, |t| t != t0 && (pier)(false, t)).filter(|t| *t != t0)?;
        if !self.blank(p, y, ax, (0, 0), (len - 1, wide - 1)) {
            return None;
        }
        self.cross_wall(p, y, ax, (s, 0), (s, wide - 1));
        self.cross_wall(p, y, ax, (0, t), (len - 1, t));
        let (ss, ts) = ([(0, s - 1), (s + 1, len - 1)], [(0, t - 1), (t + 1, wide - 1)]);
        let mut rooms: Vec<Room> = (0..4).map(|k: usize| { let (a, b) = (ss[k >> 1], ts[k & 1]); Room::new(ax.rect(a.0, b.0, a.1, b.1), vec![]) }).collect();
        rooms[usize::from(t0 > t)].keep.push(ax.at(0, t0));
        for k in 0..4 {
            // Пары 0-1, 2-3 через стену вдоль, 0-2, 1-3 через стену поперёк.
            let (i, j) = [(0, 1), (2, 3), (0, 2), (1, 3)][k];
            let doors: Vec<(i32, i32)> = if k < 2 { (ss[k].0..=ss[k].1).map(|s| (s, t)).collect() } else { (ts[k - 2].0..=ts[k - 2].1).map(|t| (s, t)).collect() };
            let arch = self.r.chance(0.35);
            let (l, r) = rooms.split_at_mut(j);
            self.link(p, y, ax, (&mut l[i], &mut r[0]), &doors, if k < 2 { (0, 1) } else { (1, 0) }, arch);
        }
        Some(rooms)
    }

    /// Коридор углом: от двери вбок вдоль стены с дверью, потом вглубь вдоль боковой стены. Комнаты внутри угла.
    fn corner(&mut self, p: Pen, y: i32, ax: Axes, (len, wide): (i32, i32), t0: i32, e: Entry) -> Option<Vec<Room>> {
        let pier = piers(ax, e);
        if !self.blank(p, y, ax, (0, 0), (len - 1, wide - 1)) {
            return None;
        }
        // Дальнее колено у стены напротив входа: по пути к нему двери в комнаты. Ширина прохода две клетки.
        let right = t0 < wide / 2;
        let (n, m) = (2, 2);
        let (lo, hi) = if right { (0, wide - m - 2) } else { (m + 1, wide - 1) };
        let wall = if right { wide - m - 1 } else { m };
        self.cross_wall(p, y, ax, (n, lo), (n, hi));
        self.cross_wall(p, y, ax, (n, wall), (len - 1, wall));
        let mut hall = Room { role: Role::Hall, ..Room::new(ax.rect(0, 0, n - 1, wide - 1), vec![ax.at(0, t0)]) };
        let mut arm = Room { role: Role::Hall, ..Room::new(if right { ax.rect(n, wall + 1, len - 1, wide - 1) } else { ax.rect(n, 0, len - 1, wall - 1) }, vec![]) };
        for t in if right { wall + 1..=wide - 1 } else { 0..=wall - 1 } {
            hall.keep.push(ax.at(n - 1, t));
            arm.keep.push(ax.at(n, t));
        }
        let mut out = vec![];
        let parts = segments(&mut self.r, len - n - 1, least(hi - lo + 1), 7, |k| (pier)(true, n + 1 + k));
        for (i, &(a, b)) in parts.iter().enumerate() {
            let (a, b) = (a + n + 1, b + n + 1);
            if i > 0 {
                self.cross_wall(p, y, ax, (a - 1, lo), (a - 1, hi));
            }
            // Широкую полосу режут ещё раз: ближняя к входу часть открывается в первое колено.
            let split = if i == 0 && hi - lo >= 2 * least(b - a + 1) { self.best_cut(lo + least(b - a + 1), hi - least(b - a + 1), |t| (pier)(false, t)) } else { None };
            let sides: Vec<(i32, i32)> = split.map_or(vec![(lo, hi)], |c| vec![(lo, c - 1), (c + 1, hi)]);
            if let Some(c) = split {
                self.cross_wall(p, y, ax, (a, c), (b, c));
            }
            for q in sides {
                let mut rm = Room::new(ax.rect(a, q.0, b, q.1), vec![]);
                let near = if right { q.1 == hi } else { q.0 == lo };
                if near && (i > 0 || self.r.chance(0.5) || split.is_some()) {
                    let doors: Vec<(i32, i32)> = (a..=b).map(|s| (s, wall)).collect();
                    self.link(p, y, ax, (&mut rm, &mut arm), &doors, (0, if right { 1 } else { -1 }), false);
                } else {
                    let doors: Vec<(i32, i32)> = (q.0..=q.1).map(|t| (n, t)).collect();
                    self.link(p, y, ax, (&mut hall, &mut rm), &doors, (1, 0), false);
                }
                out.push(rm);
            }
        }
        out.push(hall);
        out.push(arm);
        Some(out)
    }

    /// По одну сторону коридора неглубокие комнаты в три-четыре клетки (санузел, кухня), по другую — просторные.
    fn band(&mut self, p: Pen, y: i32, ax: Axes, (len, wide): (i32, i32), t0: i32, e: Entry) -> Option<Vec<Room>> {
        let pier = piers(ax, e);
        if !self.blank(p, y, ax, (0, 0), (len - 1, wide - 1)) {
            return None;
        }
        let low = t0 == 4 || t0 == 5;
        // Чертёж считается от узкой стороны.
        let f = |t: i32| if low { t } else { wide - 1 - t };
        let c = f(t0);
        // Коридор в две клетки: вторая со стороны просторных комнат.
        if !(4..=5).contains(&c) || wide - 2 - c < 4 {
            return None;
        }
        let end = if len >= 10 && self.r.chance(0.6) { self.best_cut(len - 5, len - 4, |s| (pier)(true, s)) } else { None };
        let stop = end.unwrap_or(len) - 1;
        let mut hall = Room { role: Role::Hall, ..Room::new(ax.rect(0, f(c).min(f(c + 1)), stop, f(c).max(f(c + 1))), vec![ax.at(0, t0)]) };
        let mut out = vec![];
        if let Some(s) = end {
            self.cross_wall(p, y, ax, (s, 0), (s, wide - 1));
            let mut rm = Room::new(ax.rect(s + 1, 0, len - 1, wide - 1), vec![]);
            let arch = self.r.chance(0.3);
            self.link(p, y, ax, (&mut hall, &mut rm), &[(s, f(c))], (1, 0), arch);
            out.push(rm);
        }
        for (wall, near, far, least, most) in [(c - 1, c - 2, 0, least(c - 1), 6), (c + 2, c + 3, wide - 1, least(wide - 3 - c), 7)] {
            self.cross_wall(p, y, ax, (0, f(wall)), (stop, f(wall)));
            let parts = segments(&mut self.r, stop + 1, least, most, |s| (pier)(true, s));
            for (i, &(a, b)) in parts.iter().enumerate() {
                let (lo, hi) = (f(near).min(f(far)), f(near).max(f(far)));
                if i > 0 {
                    self.cross_wall(p, y, ax, (a - 1, lo), (a - 1, hi));
                }
                let mut rm = Room::new(ax.rect(a, lo, b, hi), vec![]);
                let doors: Vec<(i32, i32)> = (a..=b).map(|s| (s, f(wall))).collect();
                self.link(p, y, ax, (&mut hall, &mut rm), &doors, (0, f(near) - f(wall)), false);
                out.push(rm);
            }
        }
        out.push(hall);
        Some(out)
    }

    /// Студия с простенком: кровать отгорожена от кухни стенкой, до которой не достаёт комната. Санузел у входа.
    fn nib(&mut self, p: Pen, y: i32, ax: Axes, (len, wide): (i32, i32), t0: i32, e: Entry) -> Option<Vec<Room>> {
        let pier = piers(ax, e);
        // Санузел в углу подальше от двери.
        let (k, m) = if wide >= 8 { (3, 4) } else { (4, 3) };
        let low = t0 > m;
        if !low && t0 >= wide - 1 - m || !self.blank(p, y, ax, (0, 0), (len - 1, wide - 1)) {
            return None;
        }
        let (a, b, wt) = if low { (0, m - 1, m) } else { (wide - m, wide - 1, wide - m - 1) };
        self.cross_wall(p, y, ax, (k, a), (k, b));
        self.cross_wall(p, y, ax, (0, wt), (k, wt));
        let bath = ax.rect(0, a, k - 1, b);
        let mut rm = Room { not: Some(bath), ..Room::new(ax.rect(0, 0, len - 1, wide - 1), vec![ax.at(0, t0)]) };
        let mut wash = Room::new(bath, vec![]);
        // Дверь санузла в прихожую или в комнату.
        let (side, d) = if self.r.chance(0.5) { ((0..k).map(|s| (s, wt)).collect::<Vec<_>>(), (0, if low { -1 } else { 1 })) } else { ((a..=b).map(|t| (k, t)).collect(), (-1, 0)) };
        self.link(p, y, ax, (&mut rm, &mut wash), &side, d, false);
        // Простенок от боковой стены на треть ширины или больше, проход не уже двух клеток.
        if let Some(s) = self.best_cut((k + 3).min(len - 4), len - 4, |s| (pier)(true, s)).filter(|s| *s >= k + 3) {
            let n = (wide / 2).min(wide - 3).max(1);
            let from = if self.r.chance(0.5) { (0, n - 1) } else { (wide - n, wide - 1) };
            if (from.0..=from.1).all(|t| !rm.keep.contains(&ax.at(s, t))) {
                self.cross_wall(p, y, ax, (s, from.0), (s, from.1));
            }
        }
        Some(vec![wash, rm])
    }
}

/// Простенок в осях чертежа: true — вдоль s.
fn piers<'a>(ax: Axes, e: Entry<'a>) -> impl Fn(bool, i32) -> bool + 'a {
    let (along, across) = (ax.a.0 != 0, ax.b.0 != 0);
    move |deep, k| {
        let c = if deep { ax.at(k, 0) } else { ax.at(0, k) };
        let u = if deep { along } else { across };
        (e.pier)(u, if u { c.0 } else { c.1 })
    }
}
