//! Дома непрямоугольного очертания: круглая и гранёная башни, дом уступами с террасами, вертушка из четырёх крыльев.
//! Любой из них может стоять на столбах: внизу проход, а подъезд — только холл с лестницей.
//!
//! Посередине холл девять на девять с шахтой лифта, как в крестовой башне (`forms::cross`), вокруг квартиры. Чертёж
//! этажа задаёт функция: занята ли клетка на этом этаже. Срезанные углы квартир дочерчивает `rooms`.
use crate::city::*;
use crate::houses::*;
use crate::rooms::*;
use lang::base;
use world::*;

/// Очертание дома.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Outline {
    Round,
    /// Квадрат со срезанными углами.
    Faceted,
    /// Верхние этажи отступают со всех сторон, кроме задней: на уступах террасы.
    Terraced,
    /// Крылья сдвинуты по кругу.
    Pinwheel,
}
impl Outline {
    pub fn pick(r: &mut Rng) -> Self {
        r.pick(&[Outline::Round, Outline::Round, Outline::Faceted, Outline::Terraced, Outline::Terraced, Outline::Pinwheel])
    }
    /// Участок вдоль и вглубь.
    pub fn size(self, r: &mut Rng) -> (i32, i32) {
        match self {
            Outline::Round => { let n = r.range(12, 14) * 2 + 1; (n, n) }
            Outline::Faceted => { let n = r.range(11, 14) * 2 + 1; (n, n) }
            Outline::Terraced => (r.range(27, 32), r.range(25, 30)),
            Outline::Pinwheel => (r.range(23, 27), r.range(23, 27)),
        }
    }
    pub fn name(self, stilts: bool) -> &'static str {
        match (self, stilts) {
            (Outline::Round, false) => base!("place.round"),
            (Outline::Faceted, false) => base!("place.faceted"),
            (Outline::Terraced, false) => base!("place.terraced"),
            (Outline::Pinwheel, _) => base!("place.pinwheel"),
            (Outline::Round, true) => base!("place.round_stilts"),
            (Outline::Faceted, true) => base!("place.faceted_stilts"),
            (Outline::Terraced, true) => base!("place.terraced_stilts"),
        }
    }
    /// Высота в этажах.
    pub fn floors(self, r: &mut Rng) -> i32 {
        match self {
            Outline::Round | Outline::Faceted => r.range(7, 14),
            Outline::Terraced => r.range(5, 10),
            Outline::Pinwheel => r.range(5, 12),
        }
    }
}

const NEAR: [(i32, i32); 8] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)];

impl City {
    /// Башня необычного очертания у лучшей стороны квартала, если она туда встаёт.
    pub(crate) fn odd_tower(&mut self, b: &crate::roads::Block, odds: f32) {
        self.apart(b.mid.0, b.mid.1, |c| {
            if b.area < 1500 || !c.r.chance(odds) {
                return;
            }
            let form = Outline::pick(&mut c.r);
            let (w, d) = form.size(&mut c.r);
            let Some((lot, face)) = c.best(b, w, d, 3, 12) else { return };
            let (floors, look) = (form.floors(&mut c.r), Look::of(&mut c.r, Era::Tower, c.rich));
            let stilts = form != Outline::Pinwheel && c.r.chance(0.3);
            c.hub(lot, face, floors, &look, form, stilts);
            c.sign(lot, face, Kind::Flat, floors, form.name(stilts));
        });
    }

    /// Коробка, у которой этажи не одинаковы: перекрытия, стены с окнами, крыша и парапет там, где над этажом пусто.
    /// slant — окна есть и на косых стенах.
    pub(crate) fn stack(&mut self, p: Pen, (w, d): (i32, i32), floors: i32, look: &Look, slant: bool, foot: &dyn Fn(i32, i32, i32) -> bool) {
        for f in 0..=floors {
            let y = G + 1 + f * FLOOR;
            for u in 0..w {
                for v in 0..d {
                    let (here, under) = (foot(f, u, v), f > 0 && foot(f - 1, u, v));
                    if !here && !under {
                        continue;
                    }
                    let k = if here { f } else { f - 1 };
                    let out = |a: i32, b: i32| !foot(k, u + a, v + b);
                    let edge = NEAR.iter().any(|n| out(n.0, n.1));
                    let (x, z) = (out(1, 0) || out(-1, 0), out(0, 1) || out(0, -1));
                    let (i, len) = if z { (u, w) } else { (v, d) };
                    // На косой стене окно занимает три клетки лесенки подряд, счёт от её середины.
                    let t = ((2 * u - w + 1).abs() - (2 * v - d + 1).abs()).abs() / 2;
                    let pane = if x != z { look.panes.at(i, len) } else { slant && t % 6 < 3 };
                    let bay = if pane { Bay::Pane } else { Bay::Pier };
                    if !here {
                        // Крыша или терраса нижнего этажа.
                        self.put(p, u, y - 1, v, if edge { look.trim } else { B::Roof });
                        if edge {
                            self.put(p, u, y, v, look.wall);
                        }
                        continue;
                    }
                    self.put(p, u, y - 1, v, if edge { look.skin(i, len, f, -1, floors, bay) } else { B::Floor });
                    for h in 0..3 {
                        let b = if !edge { B::Air } else if h > 0 && bay == Bay::Pane { B::Glass } else { look.skin(i, len, f, h, floors, bay) };
                        self.put(p, u, y + h, v, b);
                    }
                }
            }
        }
    }

    /// Дом вокруг холла с лифтом. stilts — первый этаж на столбах.
    pub(crate) fn hub(&mut self, r: Rect, face: u8, floors: i32, look: &Look, form: Outline, stilts: bool) {
        self.build(r);
        let (w, d) = if face < 2 { (r.w(), r.d()) } else { (r.d(), r.w()) };
        let mut p = Pen::new(r, face);
        if self.r.chance(0.5) {
            p = p.mirror(w);
        }
        // Холл: u0..=u1 на v0..=v1 вместе со стенами.
        // У дома уступами он ближе к заднему фасаду: уступы съедают перед.
        let (u0, v0) = ((w - 9) / 2, if form == Outline::Terraced { d - 15 } else { (d - 9) / 2 });
        let (u1, v1) = (u0 + 8, v0 + 8);
        let (cu, cv) = (u0 + 4, v0 + 4);
        // Когда начинаются уступы и на сколько клеток.
        let (first, second) = (self.r.range(2, 4), self.r.range(4, 7));
        let step = |f: i32| if form != Outline::Terraced { 0 } else if f >= second { 5.min(u0.min(v0) - 5) } else if f >= first { 2 } else { 0 };
        let cut = w / 4 + 1;
        let turn = self.r.range(2, 4);
        let plan = move |f: i32, u: i32, v: i32| {
            if u < 0 || v < 0 || u >= w || v >= d {
                return false;
            }
            match form {
                Outline::Round => {
                    let (a, b) = (2 * u - w + 1, 2 * v - d + 1);
                    a * a + b * b <= w * w - w / 2
                }
                Outline::Faceted => u.min(w - 1 - u) + v.min(d - 1 - v) >= cut,
                Outline::Terraced => {
                    let k = step(f);
                    u >= k && u < w - k && v >= k
                }
                Outline::Pinwheel => {
                    // Каждое крыло тянется от своего угла холла в одну сторону.
                    let hall = (u0..=u1).contains(&u) && (v0..=v1).contains(&v);
                    hall || v <= v0 && (u0 - turn - 2..=u1).contains(&u) || v >= v1 && (u0..=u1 + turn + 2).contains(&u) || u <= u0 && (v0..=v1 + turn).contains(&v) || u >= u1 && (v0 - turn..=v1).contains(&v)
                }
            }
        };
        let foot = move |f: i32, u: i32, v: i32| f < floors && if stilts && f == 0 { (u0..=u1).contains(&u) && (v0..=v1).contains(&v) } else { plan(f, u, v) };
        self.stack(p, (w, d), floors, look, matches!(form, Outline::Round | Outline::Faceted), &foot);
        if stilts {
            // Под домом мощёная площадка, опоры по краю и под серединами крыльев.
            for u in 0..w {
                for v in 0..d {
                    if !plan(0, u, v) || foot(0, u, v) {
                        continue;
                    }
                    self.put(p, u, G, v, B::Paver);
                    let rim = NEAR.iter().any(|n| !plan(0, u + n.0, v + n.1));
                    let post = rim && (u + 2 * v).rem_euclid(5) == 0 && (u - cu).abs() > 1;
                    if post {
                        (0..3).for_each(|h| self.put(p, u, G + 1 + h, v, look.base));
                    }
                }
            }
        }
        let pier = |along: bool, k: i32| !look.panes.at(k, if along { w } else { d });
        // Передняя и задняя части изредка делятся на две квартиры, одинаково по всей высоте.
        let split = [0, 1].map(|_| w >= 29 && self.r.chance(0.4));
        for f in 0..floors {
            let y = G + 1 + f * FLOOR;
            // Стены холла, где за ними есть дом.
            for k in 0..9 {
                for (u, v) in [(u0 + k, v0), (u0 + k, v1), (u0, v0 + k), (u1, v0 + k)] {
                    if NEAR.iter().all(|n| foot(f, u + n.0, v + n.1)) {
                        (0..3).for_each(|h| self.put(p, u, y + h, v, B::Wallpaper));
                    }
                }
            }
            if stilts && f == 0 {
                self.entry(p, cu, y, v0, 0.2);
                self.door(p, cu, y, v1);
                continue;
            }
            // Стены боковых квартир продолжают стены холла до фасада, у вертушки — каждая в свою сторону.
            let k = step(f);
            let twist = form == Outline::Pinwheel;
            let mut line: Vec<(i32, i32)> = (1..w - 1).filter(|u| !(u0..=u1).contains(u)).flat_map(|u| [(u, v0), (u, v1)]).collect();
            if twist {
                line.retain(|c| (c.0 < u0) == (c.1 == v0));
                line.extend((v1 + 1..d - 1).map(|v| (u0, v)));
                line.extend((1..v0).map(|v| (u1, v)));
            }
            for (u, v) in line {
                if NEAR.iter().all(|n| foot(f, u + n.0, v + n.1)) {
                    (0..3).for_each(|h| self.put(p, u, y + h, v, B::Wallpaper));
                }
            }
            let ends = [v0 + 1, v0 + 2, v0 + 6, v0 + 7];
            let mut arms: Vec<(Rect, (i32, i32), (i32, i32))> = vec![];
            let wing = [(k + 1, w - 2 - k); 2];
            let wing = if twist { [(1, u1 - 1), (u0 + 1, w - 2)] } else { wing };
            let side = if twist { [(v0 + 1, v1 + turn), (v0 - turn, v1 - 1)] } else { [(v0 + 1, v1 - 1); 2] };
            for (i, (a, b, line, dir)) in [(k + 1, v0 - 1, v0, -1), (v1 + 1, d - 2, v1, 1)].into_iter().enumerate() {
                let (left, right) = wing[i];
                if i == 0 && f == 0 {
                    // Вестибюль посередине, по сторонам квартиры с дверями из него.
                    for u in [cu - 3, cu + 3] {
                        (a..=b).for_each(|v| (0..3).for_each(|h| self.put(p, u, y + h, v, B::Wallpaper)));
                    }
                    self.entry(p, cu, y, 0, 0.2);
                    self.door(p, cu, y, v0);
                    let area = Rect::new(cu - 2, a, cu + 2, b);
                    for u in area.x0..=area.x1 {
                        (area.z0..=area.z1).for_each(|v| self.put(p, u, y - 1, v, B::Tile));
                    }
                    let v = self.r.range(b - 2, b + 1);
                    let rm = Room::new(area, vec![(cu, 1), (cu, v0 - 1), (cu - 2, v), (cu + 2, v)]);
                    for thing in [B::Bench, B::Planter, B::Bench] {
                        self.wallside(p, y, &rm, thing, Kind::Flat);
                    }
                    arms.push((Rect::new(left, a, cu - 4, b), (cu - 3, v), (-1, 0)));
                    arms.push((Rect::new(cu + 4, a, right, b), (cu + 3, v), (1, 0)));
                } else if split[i] {
                    (a..=b).for_each(|v| if NEAR.iter().all(|n| foot(f, cu + n.0, v + n.1)) { (0..3).for_each(|h| self.put(p, cu, y + h, v, B::Wallpaper)) });
                    arms.push((Rect::new(left, a, cu - 1, b), (self.r.range(u0 + 2, cu), line), (0, dir)));
                    arms.push((Rect::new(cu + 1, a, right, b), (self.r.range(cu + 1, u1 - 1), line), (0, dir)));
                } else {
                    arms.push((Rect::new(left, a, right, b), (self.r.range(u0 + 2, u1 - 1), line), (0, dir)));
                }
            }
            arms.push((Rect::new(k + 1, side[0].0, u0 - 1, side[0].1), (u0, self.r.pick(&ends)), (-1, 0)));
            arms.push((Rect::new(u1 + 1, side[1].0, w - 2 - k, side[1].1), (u1, self.r.pick(&ends)), (1, 0)));
            for (area, door, dir) in arms {
                // Крыло вертушки сдвинуто: лишнее отрезаем до занятых клеток.
                let own = |u: i32, v: i32| NEAR.iter().all(|n| foot(f, u + n.0, v + n.1));
                let cells: Vec<(i32, i32)> = (area.x0..=area.x1).flat_map(|u| (area.z0..=area.z1).map(move |v| (u, v))).filter(|c| own(c.0, c.1)).collect();
                let fold = |g: fn(i32, i32) -> i32, h: fn(&(i32, i32)) -> i32| cells.iter().map(h).reduce(g).unwrap_or(0);
                let area = Rect::new(fold(i32::min, |c| c.0), fold(i32::min, |c| c.1), fold(i32::max, |c| c.0), fold(i32::max, |c| c.1));
                let at = (door.0 + dir.0, door.1 + dir.1);
                if cells.len() < 12 || !cells.contains(&at) {
                    continue;
                }
                // Перегородки тянутся на весь прямоугольник квартиры: что вышло за стену дома, возвращаем как было.
                let outside: Vec<[i32; 3]> = (area.x0..=area.x1).flat_map(|u| (area.z0..=area.z1).map(move |v| (u, v))).filter(|c| !foot(f, c.0, c.1)).flat_map(|c| (-1..3).map(move |h| [c.0, y + h, c.1])).collect();
                let was: Vec<B> = outside.iter().map(|q| self.look(p, q[0], q[1], q[2])).collect();
                self.home(p, door.0, y, door.1);
                self.dwell(p, y, area, Entry { at, dir, pier: &pier, shared: false, more: &[] }, Kind::Flat);
                for (q, b) in outside.iter().zip(was) {
                    self.put(p, q[0], q[1], q[2], b);
                }
                self.fill_pockets(p, y, &cells, at);
                // С уступа на террасу выходит передняя квартира.
                if k > step(f - 1).min(k) && f > 0 && area.z0 == k + 1 && dir.1 < 0 {
                    self.terrace_door(p, y, area, k);
                }
                self.theme = Theme::Plain;
            }
        }
        self.vault(p, Rect::new(u0, v0, u1, d - 1), ((u1 - 1, v0 + 5), (0, -1)), Some(Rect::new(cu - 1, cv - 1, cu + 1, cv + 1)));
        for f in 0..floors {
            let (at, dir) = if f % 2 == 0 { ((u0 + 1, v0 + 3), (0, 1)) } else { ((u1 - 1, v0 + 5), (0, -1)) };
            self.flight(p, G + 1 + f * FLOOR, at, dir);
        }
        let top = G + 1 + floors * FLOOR;
        self.booth(p, top, (u0, v0), (u1, v1), (cu, v1), look.wall);
        for (u, v) in [(cu, v0), (u0, v0 + 7), (u1, v0 + 1)] {
            self.door(p, u, top, v);
        }
        for f in 0..=floors {
            let y = G + 1 + f * FLOOR;
            self.inner_wall(p, y, (cu - 1, cv - 1), (cu + 1, cv + 1));
            self.door(p, cu, y, cv - 1);
            for h in 0..if f == floors { 1 } else { FLOOR } {
                self.put(p, cu, y + h, cv, B::Ladder);
            }
            if f == floors {
                self.put(p, cu, y + 1, cv, B::Air);
                self.put(p, cu, y + 2, cv, B::Air);
            }
        }
        if !stilts {
            for u in cu - 1..=cu + 1 {
                self.put(p, u, G + 4, -1, look.trim);
            }
        }
    }

    /// Уголки за срезанной стеной, куда не попасть: их закладывают вместе с тем, что там встало.
    fn fill_pockets(&mut self, p: Pen, y: i32, cells: &[(i32, i32)], from: (i32, i32)) {
        let mut seen: Vec<(i32, i32)> = vec![from];
        let mut k = 0;
        while k < seen.len() {
            for d in &NEAR[..4] {
                let n = (seen[k].0 + d.0, seen[k].1 + d.1);
                let b = self.look(p, n.0, y, n.1);
                // Сквозь мебель тоже: угол за шкафом остаётся углом комнаты.
                if cells.contains(&n) && !seen.contains(&n) && b != B::Wallpaper {
                    seen.push(n);
                }
            }
            k += 1;
        }
        let near = |c: &(i32, i32)| NEAR[..4].iter().any(|d| seen.contains(&(c.0 + d.0, c.1 + d.1)));
        for c in cells {
            let b = self.look(p, c.0, y, c.1);
            if b != B::Wallpaper && !b.door() && !seen.contains(c) && !near(c) {
                self.clear_away(p, c.0, y, c.1);
                (0..3).for_each(|h| self.put(p, c.0, y + h, c.1, B::Wallpaper));
            }
        }
    }

    /// Дверь из передней квартиры на террасу под ней.
    fn terrace_door(&mut self, p: Pen, y: i32, area: Rect, wall: i32) {
        let out = |c: &City, u: i32| (0..2).all(|h| c.look(p, u, y + h, wall - 1) == B::Air) && c.look(p, u, y - 1, wall - 1) == B::Roof;
        let mut can: Vec<i32> = (area.x0..=area.x1).filter(|&u| out(self, u) && (0..2).all(|h| self.look(p, u, y + h, wall + 1) == B::Air)).collect();
        if can.is_empty() {
            can = (area.x0..=area.x1).filter(|&u| out(self, u) && self.look(p, u, y, wall + 1) != B::Wallpaper && self.look(p, u, y, wall + 2) == B::Air).collect();
        }
        if !can.is_empty() {
            let u = self.r.pick(&can);
            self.door(p, u, y, wall);
            self.clear_away(p, u, y, wall + 1);
        }
    }
}
