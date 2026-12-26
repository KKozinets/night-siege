//! Частные дома, не похожие на соседей: амбар с остеклённым щипцом, дом с плоской крышей и нависающим этажом,
//! дом-шалаш, дом на две семьи, вагончик и недостроенная коробка.
//!
//! Чертёж как в `villa`: u вдоль улицы, v от неё вглубь, крыльцо — перед строкой 0.
use crate::city::*;
use crate::houses::*;
use crate::roofs::*;
use crate::rooms::*;
use crate::villa::Villa;
use world::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Odd {
    /// Щипцом к улице, перед ним общая комната до самой крыши.
    Barn,
    /// Плоская крыша, второй этаж нависает над входом, на первом терраса.
    Modern,
    /// Крыша от самой земли.
    Tent,
    /// Два одинаковых хозяйства под одной крышей.
    Double,
    Wagon,
    /// Стены без крыши и окон.
    Shell,
}
impl Odd {
    fn name(self) -> &'static str {
        match self {
            Odd::Barn => "дом-амбар",
            Odd::Modern => "дом с плоской крышей",
            Odd::Tent => "дом-шалаш",
            Odd::Double => "дом на две семьи",
            Odd::Wagon => "вагончик",
            Odd::Shell => "недостроенный дом",
        }
    }
    /// Дом вдоль улицы и вглубь.
    fn size(self, r: &mut Rng) -> (i32, i32) {
        match self {
            Odd::Barn => (r.range(6, 8) * 2 + 1, r.range(14, 19)),
            Odd::Modern => (r.range(16, 22), r.range(13, 16)),
            Odd::Tent => (r.range(7, 9) * 2 + 1, r.range(12, 16)),
            Odd::Double => (r.range(19, 25), r.range(11, 15)),
            Odd::Wagon => (r.range(10, 14), 5),
            Odd::Shell => (r.range(13, 17), r.range(12, 16)),
        }
    }
}

impl City {
    /// Необычный дом на участке. false — не выпал или не помещается.
    pub(crate) fn odd_house(&mut self, lot: Rect, face: u8, street: &str) -> bool {
        let rich = self.rich.min(2) as usize;
        if !self.r.chance([0.3, 0.35, 0.4][rich]) {
            return false;
        }
        let p = Pen::new(lot, face);
        let (lw, ld) = if face < 2 { (lot.w(), lot.d()) } else { (lot.d(), lot.w()) };
        // Какой дом не встал на участок, тому ищут замену поменьше.
        let fit = (0..4).find_map(|_| {
            let kind = self.r.pick([
                &[Odd::Wagon, Odd::Double, Odd::Wagon, Odd::Shell, Odd::Double, Odd::Tent][..],
                &[Odd::Barn, Odd::Tent, Odd::Double, Odd::Tent, Odd::Shell, Odd::Modern, Odd::Double],
                &[Odd::Barn, Odd::Modern, Odd::Modern, Odd::Barn, Odd::Modern, Odd::Shell],
            ][rich]);
            let (w, d) = kind.size(&mut self.r);
            (w <= lw - 3 && d <= ld - 7).then_some((kind, w, d))
        });
        let Some((kind, w, d)) = fit else { return false };
        let (u0, v0) = (self.r.range(1, lw - w), self.r.range(4, 6));
        let house = Rect::new(u0, v0, u0 + w - 1, v0 + d - 1);
        let r = p.rect((house.x0, house.z0), (house.x1, house.z1));
        self.build(r);
        let mut q = Pen::new(r, face);
        if self.r.chance(0.5) {
            q = q.mirror(w);
        }
        let look = self.odd_look(kind);
        let (floors, door) = match kind {
            Odd::Barn => self.barn(q, (w, d), &look),
            Odd::Modern => self.modern(q, (w, d), &look),
            Odd::Tent => self.tent(q, (w, d), &look),
            Odd::Double => self.double(q, (w, d), &look),
            Odd::Wagon => self.wagon(q, (w, d), &look),
            Odd::Shell => self.brick_box(q, (w, d), &look),
        };
        self.theme = Theme::Plain;
        self.name(r, Kind::Village, floors, kind.name(), street);
        let c = q.at(door, 0);
        let gate = (0..lw).find(|&u| { let q = p.at(u, 0); if face < 2 { q.0 == c.0 } else { q.1 == c.1 } }).unwrap_or(lw / 2).clamp(2, lw - 3);
        let style = if matches!(kind, Odd::Tent | Odd::Wagon | Odd::Shell) { Villa::Dacha } else { Villa::Manor };
        self.lay_lot(&crate::lots::Lot { p, face, w: lw, d: ld, house, gate, car: None, style });
        true
    }

    fn odd_look(&mut self, kind: Odd) -> Look {
        let rich = self.rich.min(2);
        let mut look = Look::of(&mut self.r, Era::Manor, rich);
        look.skin = Skin::Plain;
        (look.wall, look.base, look.trim) = self.r.pick(match kind {
            Odd::Barn => &[(B::WoodD, B::Granite, B::Siding), (B::Metal, B::Concrete, B::Wood), (B::Wood, B::Granite, B::WoodD), (B::BrickW, B::Granite, B::WoodD)][..],
            Odd::Modern => &[(B::BrickW, B::Granite, B::WoodD), (B::Stucco, B::WoodD, B::Granite), (B::Clinker, B::BrickW, B::Wood), (B::Siding, B::Clinker, B::WoodD)],
            Odd::Tent => &[(B::Wood, B::Concrete, B::WoodD), (B::WoodD, B::Granite, B::Wood), (B::Siding, B::Concrete, B::WoodD)],
            Odd::Double => &[(B::BrickY, B::Concrete, B::Brick), (B::Brick, B::Concrete, B::BrickW), (B::Stucco, B::Brick, B::BrickW), (B::Wood, B::Brick, B::Siding)],
            Odd::Wagon => &[(B::Metal, B::Metal, B::Concrete), (B::PanelB, B::Metal, B::Metal), (B::Siding, B::Wood, B::WoodD), (B::PanelT, B::Metal, B::Metal)],
            Odd::Shell => &[(B::Brick, B::Concrete, B::Brick), (B::BrickY, B::Concrete, B::BrickY), (B::Concrete, B::Concrete, B::Concrete)],
        });
        look.panes = self.r.pick(match kind {
            Odd::Modern => &[Panes::Grid, Panes::Wide, Panes::Grid][..],
            Odd::Barn => &[Panes::Wide, Panes::Pair],
            Odd::Wagon => &[Panes::Small, Panes::Pair],
            _ => &[Panes::Pair, Panes::Mixed, Panes::Small],
        });
        look.tiles = self.r.pick(match (kind, rich) {
            (Odd::Barn, _) => &[B::Roof, B::Metal, B::Roof][..],
            (Odd::Tent, 0) => &[B::Roof, B::WoodD, B::Metal],
            (Odd::Tent, _) => &[B::RoofR, B::WoodD, B::Roof, B::RoofR],
            _ => &[B::RoofR, B::Roof, B::Metal],
        });
        look
    }

    /// Этаж-коробка: пол, стены с окнами, воздух внутри. Нижний ряд стен из base.
    fn story(&mut self, p: Pen, r: Rect, y: i32, look: &Look) {
        for u in r.x0..=r.x1 {
            for v in r.z0..=r.z1 {
                let (x, z) = (u == r.x0 || u == r.x1, v == r.z0 || v == r.z1);
                let (k, len) = if z { (u - r.x0, r.w()) } else { (v - r.z0, r.d()) };
                self.put(p, u, y - 1, v, if x || z { look.base } else { B::Floor });
                for h in 0..3 {
                    let b = if !x && !z { B::Air } else if x != z && h > 0 && look.panes.at(k, len) { B::Glass } else { look.wall };
                    self.put(p, u, y + h, v, b);
                }
            }
        }
    }

    /// Потолок над этажом y: внутри доски, по краю стена.
    fn lid(&mut self, p: Pen, r: Rect, y: i32, edge: B, inner: B) {
        for u in r.x0..=r.x1 {
            for v in r.z0..=r.z1 {
                let rim = u == r.x0 || u == r.x1 || v == r.z0 || v == r.z1;
                self.put(p, u, y + 3, v, if rim { edge } else { inner });
            }
        }
    }

    /// Плита перед дверью.
    fn doorstep(&mut self, p: Pen, door: i32, v: i32) {
        for u in door - 1..=door + 1 {
            for k in 1..3 {
                self.put(p, u, G, v - k, B::Granite);
                self.over(p, u, v - k);
            }
        }
    }

    fn barn(&mut self, p: Pen, (w, d): (i32, i32), look: &Look) -> (i32, i32) {
        let y = G + 1;
        let all = Rect::new(0, 0, w - 1, d - 1);
        self.story(p, all, y, look);
        let mid = w / 2;
        // Остекление до пола по обе стороны от двери, над ним стекло щипца.
        for u in (2..w - 2).filter(|&u| (u - mid) % 3 != 0) {
            (0..3).for_each(|h| self.put(p, u, y + h, 0, B::Glass));
        }
        self.lid(p, all, y, look.wall, B::Floor);
        // Перегородка поперёк дома: впереди комната до крыши, за ней спальни с чердаком.
        let split = self.r.range(6, 8);
        let pier = |along: bool, k: i32| if along { k == 1 || k == w - 2 } else { !look.panes.at(k, d) };
        self.dwell(p, y, Rect::new(1, 1, w - 2, d - 2), Entry { at: (mid, 1), dir: (0, 1), pier: &pier, shared: false, inner: false, more: &[] }, Kind::Village);
        self.cap(p, &[Part::new(all, Top::Across, false)], y + 4, (look.tiles, look.wall), false, &|_, _| false);
        for u in 1..w - 1 {
            for v in 1..split {
                self.put(p, u, y + 3, v, B::Air);
            }
        }
        for u in 2..w - 2 {
            for h in 3..mid + 2 {
                if self.look(p, u, y + h, 0) == look.wall && (u - mid) % 3 != 0 && self.look(p, u, y + h + 1, 0) != look.tiles {
                    self.put(p, u, y + h, 0, B::Glass);
                }
            }
        }
        // На чердак ведёт приставная лестница.
        let free: Vec<i32> = (2..w - 2).filter(|&u| u != mid && (-1..=1).any(|a| self.look(p, u + a, y, split - 1) == B::Air) && (0..7).all(|h| self.look(p, u, y + h, split - 1) == B::Air) && (0..2).all(|h| self.look(p, u, y + 4 + h, split) == B::Air) && self.look(p, u, y, split - 2) == B::Air).collect();
        if !free.is_empty() {
            let u = self.r.pick(&free);
            (0..4).for_each(|h| self.put(p, u, y + h, split - 1, B::Ladder));
            for _ in 0..2 {
                self.loft(p, Rect::new(1, split - 2, w - 2, d - 1), y + 4, Rect::new(u - 1, split - 1, u + 1, split + 1), Kind::Village);
            }
        }
        self.entry(p, mid, y, 0, 0.3);
        self.doorstep(p, mid, 0);
        (1, mid)
    }

    fn modern(&mut self, p: Pen, (w, d): (i32, i32), look: &Look) -> (i32, i32) {
        // Верхний этаж выдвинут на два блока к улице и короче нижнего на террасу.
        let short = if w >= 16 { self.r.range(4, 6) } else { 0 };
        let (low, high) = (Rect::new(0, 2, w - 1, d - 1), Rect::new(0, 0, w - 1 - short, d - 1));
        let foot = move |f: i32, u: i32, v: i32| match f { 0 => low.has(u, v), 1 => high.has(u, v), _ => false };
        self.stack(p, (w, d), 2, look, false, &foot);
        // Днище нависающей части и столбы под ней.
        for u in high.x0..=high.x1 {
            for v in 0..2 {
                self.put(p, u, G + 4, v, look.trim);
                self.over(p, u, v);
                self.put(p, u, G, v, B::Paver);
            }
        }
        for u in [0, high.x1] {
            (0..3).for_each(|h| self.put(p, u, G + 1 + h, 0, look.trim));
        }
        // Стеклянная стена общей комнаты.
        for u in 5..w - 1 {
            if look.panes.at(u, w) {
                self.put(p, u, G + 1, 2, B::Glass);
            }
        }
        if self.rich == 2 && self.r.chance(0.7) {
            self.theme = Theme::Rich;
        }
        let pier = |along: bool, k: i32| !look.panes.at(k, if along { w } else { d });
        for (f, r) in [(0, low), (1, high)] {
            let y = G + 1 + f * FLOOR;
            self.inner_wall(p, y, (4, r.z0 + 1), (4, d - 2));
            let v = if f == 0 { self.r.range(r.z0 + 1, 5) } else { self.r.pick(&[d - 2, d - 3, 2]) };
            if f == 0 && self.r.chance(0.5) {
                (0..2).for_each(|h| self.put(p, 4, y + h, v, B::Air));
            } else {
                self.door(p, 4, y, v);
            }
            self.level(p, y, Rect::new(5, r.z0 + 1, r.x1 - 1, d - 2), Entry { at: (5, v), dir: (1, 0), pier: &pier, shared: false, inner: true, more: &[] }, f > 0);
        }
        self.flight(p, G + 1, (1, d - 7), (0, 1));
        // Дверь на террасу.
        if short > 0 {
            let y = G + 1 + FLOOR;
            let can: Vec<i32> = (1..d - 1).filter(|&v| (0..2).all(|h| [-1, 1].iter().all(|a| self.look(p, high.x1 + a, y + h, v) == B::Air)) && self.look(p, high.x1 + 1, y - 1, v).solid()).collect();
            if !can.is_empty() {
                let v = self.r.pick(&can);
                self.door(p, high.x1, y, v);
                if v > 4 {
                    self.put(p, w - 2, y, 3, B::Planter);
                }
                if v < d - 4 {
                    self.put(p, w - 2, y, d - 2, B::Bench);
                }
            }
        }
        self.entry(p, 2, G + 1, 2, 0.4);
        (2, 2)
    }

    fn tent(&mut self, p: Pen, (w, d): (i32, i32), look: &Look) -> (i32, i32) {
        let (y, mid) = (G + 1, w / 2);
        let rise = |u: i32| u.min(w - 1 - u);
        for u in 0..w {
            let h = rise(u);
            for v in 0..d {
                let end = v == 0 || v == d - 1;
                self.put(p, u, y - 1, v, if end || h < 3 { look.base } else { B::Floor });
                for k in 0..h {
                    // Стекло на торцах повторяет уклон крыши.
                    let glass = end && k > 0 && k != 3 && h - k >= 2 && (u - mid) % 3 != 0 && h >= 3;
                    let b = if glass { B::Glass } else if end || h < 3 { look.wall } else if k == 3 { B::Floor } else { B::Air };
                    self.put(p, u, y + k, v, b);
                }
            }
            // Выше головы скат выступает за торцы на блок.
            let out = i32::from(h >= 3);
            for v in -out..d + out {
                self.put(p, u, y + h, v, look.tiles);
                self.over(p, u, v);
            }
        }
        let pier = |along: bool, k: i32| !along || (k - mid) % 3 == 0;
        self.dwell(p, y, Rect::new(3, 1, w - 4, d - 2), Entry { at: (mid, 1), dir: (0, 1), pier: &pier, shared: false, inner: false, more: &[] }, Kind::Village);
        self.entry(p, mid, y, 0, 0.3);
        self.doorstep(p, mid, 0);
        (1, mid)
    }

    fn double(&mut self, p: Pen, (w, d): (i32, i32), look: &Look) -> (i32, i32) {
        let y = G + 1;
        let all = Rect::new(0, 0, w - 1, d - 1);
        self.story(p, all, y, look);
        self.lid(p, all, y, look.wall, B::Floor);
        let mid = w / 2 + self.r.range(-1, 1);
        // Половины красили порознь.
        let other = self.r.pick(&[look.wall, look.trim, look.trim, B::Siding]);
        for u in mid + 1..w {
            for v in 0..d {
                for h in 0..4 {
                    if self.look(p, u, y + h, v) == look.wall {
                        self.put(p, u, y + h, v, other);
                    }
                }
            }
        }
        for v in [0, d - 1] {
            (0..4).for_each(|h| self.put(p, mid, y + h, v, look.wall));
        }
        self.inner_wall(p, y, (mid, 1), (mid, d - 2));
        let pier = |along: bool, k: i32| !look.panes.at(k, if along { w } else { d }) || along && k == mid;
        let doors = [self.r.range(2, 4), w - 1 - self.r.range(2, 4)];
        for (area, door) in [(Rect::new(1, 1, mid - 1, d - 2), doors[0]), (Rect::new(mid + 1, 1, w - 2, d - 2), doors[1])] {
            if self.r.chance(0.2) {
                self.theme = Theme::Drunk;
            }
            self.dwell(p, y, area, Entry { at: (door, 1), dir: (0, 1), pier: &pier, shared: false, inner: false, more: &[] }, Kind::Village);
            self.theme = Theme::Plain;
            self.entry(p, door, y, 0, 0.3);
            self.doorstep(p, door, 0);
        }
        let top = if self.r.chance(0.7) { Top::Gable } else { Top::Hip };
        self.cap(p, &[Part::new(all, top, d >= 12)], y + 4, (look.tiles, look.wall), false, &|_, _| false);
        for u in [mid - 1, mid + 1] {
            if let Some(h) = (y + 4..y + 14).rev().find(|&h| self.look(p, u, h, d / 2 + 1) != B::Air) {
                (1..3).for_each(|k| self.put(p, u, h + k, d / 2 + 1, B::Brick));
            }
        }
        (1, doors[0])
    }

    fn wagon(&mut self, p: Pen, (w, d): (i32, i32), look: &Look) -> (i32, i32) {
        // Стоит на блоках, внутрь поднимаются по ступеньке.
        let y = G + 2;
        let all = Rect::new(0, 0, w - 1, d - 1);
        self.story(p, all, y, look);
        for u in 0..w {
            for v in 0..d {
                let rim = u == 0 || u == w - 1 || v == 0 || v == d - 1;
                self.put(p, u, G, v, B::Dirt);
                self.put(p, u, y + 3, v, if rim { look.trim } else { B::Metal });
            }
        }
        let door = self.r.range(2, w - 2);
        if self.r.chance(0.4) {
            self.theme = Theme::Drunk;
        }
        let pier = |along: bool, k: i32| !look.panes.at(k, if along { w } else { d });
        self.dwell(p, y, Rect::new(1, 1, w - 2, d - 2), Entry { at: (door, 1), dir: (0, 1), pier: &pier, shared: false, inner: false, more: &[] }, Kind::Village);
        self.entry(p, door, y, 0, 0.3);
        for u in door - 1..=door + 1 {
            self.put(p, u, G + 1, -1, B::Concrete);
            self.put(p, u, G + 1, -2, B::Stair);
            self.over(p, u, -1);
            self.over(p, u, -2);
        }
        (1, door)
    }

    fn brick_box(&mut self, p: Pen, (w, d): (i32, i32), look: &Look) -> (i32, i32) {
        let y = G + 1;
        let (mid, back) = (self.r.range(5, w - 5), self.r.range(6, d - 4));
        let door = if mid > w / 2 { self.r.range(1, mid - 1) } else { self.r.range(mid + 2, w - 1) };
        // Второй этаж начали с дальнего края: плита над задней частью и два ряда кирпича.
        for u in 0..w {
            for v in 0..d {
                let (x, z) = (u == 0 || u == w - 1, v == 0 || v == d - 1);
                let wall = x || z || v == back || u == mid && v < back;
                let gap = x != z && look.panes.at(if z { u } else { v }, if z { w } else { d });
                self.put(p, u, y - 1, v, B::Concrete);
                for h in 0..3 {
                    self.put(p, u, y + h, v, if wall && !(gap && h > 0) { look.wall } else { B::Air });
                }
                if v >= back {
                    self.put(p, u, y + 3, v, B::Concrete);
                    let rows = if x && z { 3 } else if x || v == d - 1 { self.r.range(0, 3) } else { 0 };
                    (0..rows).for_each(|h| self.put(p, u, y + 4 + h, v, look.wall));
                } else if wall && self.r.chance(0.5) {
                    self.put(p, u, y + 3, v, look.wall);
                }
            }
        }
        // Проёмы без дверей.
        let mut keep = vec![(door, 0)];
        let gap = (self.r.range(1, mid), self.r.range(mid + 1, w - 1));
        for (u, v) in [(door, 0), (mid, self.r.range(1, back)), (gap.0, back), (gap.1, back)] {
            (0..3).for_each(|h| self.put(p, u, y + h, v, B::Air));
            keep.extend([(u - 1, v), (u + 1, v), (u, v - 1), (u, v + 1), (u, v)]);
        }
        // Наверх лазили по приставной лестнице у плиты.
        let can: Vec<i32> = (1..w - 1).filter(|&u| !keep.contains(&(u, back - 1)) && u != mid).collect();
        if !can.is_empty() {
            let u = self.r.pick(&can);
            (0..4).for_each(|h| self.put(p, u, y + h, back - 1, B::Ladder));
            keep.extend([(u, back - 1), (u, back - 2)]);
        }
        for (r, list) in [
            (Rect::new(1, 1, mid - 1, back - 1), [B::Sacks, B::Barrel, B::Crate]),
            (Rect::new(mid + 1, 1, w - 2, back - 1), [B::Sacks, B::Sacks, B::Shelf]),
            (Rect::new(1, back + 1, w - 2, d - 2), [B::Crate, B::Sacks, B::Barrel]),
        ] {
            let rm = Room::new(r, keep.iter().copied().filter(|k| r.has(k.0, k.1)).collect());
            for b in list {
                if self.r.chance(0.7) {
                    self.wallside(p, y, &rm, b, Kind::Yard);
                }
            }
        }
        // Поддоны кирпича перед домом.
        for u in [1, w - 3] {
            if (u - door).abs() > 2 && (0..2).all(|a| self.look(p, u + a, y, -2) == B::Air) {
                for a in 0..2 {
                    self.over(p, u + a, -2);
                    (0..self.r.range(1, 3)).for_each(|h| self.put(p, u + a, y + h, -2, look.wall));
                }
            }
        }
        (1, door)
    }
}
