//! Дома непривычной формы: крестовая башня, двор-колодец с галереями, галерейный дом, таунхаус.
//!
//! Обычный подъезд строит `houses::section`. Здесь у дома другое тело и другой путь наверх: марши у разных стен вокруг
//! шахты лифта, вокруг открытого двора или наружная галерея вместо площадки. Квартиры внутри делит и обставляет `rooms`.
use crate::city::*;
use crate::houses::*;
use crate::rooms::*;
use world::*;

impl City {
    /// Коробка любого очертания: перекрытия, наружные стены с окнами, парапет. foot — занята ли клетка плана.
    /// blind — боковые стены без окон: к ним примкнёт сосед.
    fn mass(&mut self, p: Pen, (w, d): (i32, i32), floors: i32, look: &Look, blind: bool, foot: impl Fn(i32, i32) -> bool) {
        let foot = |u: i32, v: i32| u >= 0 && v >= 0 && u < w && v < d && foot(u, v);
        for f in 0..=floors {
            let y = G + 1 + f * FLOOR;
            for u in 0..w {
                for v in 0..d {
                    if !foot(u, v) {
                        continue;
                    }
                    let out = |a: i32, b: i32| !foot(u + a, v + b);
                    let (x, z) = (out(1, 0) || out(-1, 0), out(0, 1) || out(0, -1));
                    let edge = x || z || [(1, 1), (1, -1), (-1, 1), (-1, -1)].iter().any(|s| out(s.0, s.1));
                    let (k, len) = if z { (u, w) } else { (v, d) };
                    let side = if blind && !z { Bay::Blind } else if x != z && look.panes.at(k, len) { Bay::Pane } else { Bay::Pier };
                    let slab = if edge { look.skin(k, len, f.min(floors - 1), if f == floors { 2 } else { -1 }, floors, side) } else if f == floors { B::Roof } else { B::Floor };
                    self.put(p, u, y - 1, v, slab);
                    if f == floors {
                        if edge {
                            self.put(p, u, y, v, look.wall);
                        }
                        continue;
                    }
                    for h in 0..3 {
                        let b = if !edge { B::Air } else if h > 0 && side == Bay::Pane { B::Glass } else { look.skin(k, len, f, h, floors, side) };
                        self.put(p, u, y + h, v, b);
                    }
                }
            }
        }
    }
    /// Стена внутри дома от a до b в три блока. Наружную не трогает.
    pub(crate) fn inner_wall(&mut self, p: Pen, y: i32, a: (i32, i32), b: (i32, i32)) {
        for u in a.0..=b.0 {
            for v in a.1..=b.1 {
                (0..3).for_each(|h| self.put(p, u, y + h, v, B::Wallpaper));
            }
        }
    }
    /// Подвал одним помещением: ящики и полки вдоль стен. Марш туда начинается с at и идёт вверх в сторону d,
    /// solid — клетки под шахтой лифта, там глухой бетон.
    pub(crate) fn vault(&mut self, p: Pen, r: Rect, (at, d): ((i32, i32), (i32, i32)), solid: Option<Rect>) {
        let y = G - 3;
        for u in r.x0..=r.x1 {
            for v in r.z0..=r.z1 {
                let edge = u == r.x0 || u == r.x1 || v == r.z0 || v == r.z1;
                self.put(p, u, y - 1, v, B::Concrete);
                (0..3).for_each(|h| self.put(p, u, y + h, v, if edge { B::Concrete } else { B::Air }));
                if self.look(p, u, G, v) == B::Air {
                    self.put(p, u, G, v, B::Floor);
                }
            }
        }
        if let Some(s) = solid {
            for u in s.x0..=s.x1 {
                for v in s.z0..=s.z1 {
                    (0..3).for_each(|h| self.put(p, u, y + h, v, B::Concrete));
                }
            }
        }
        self.flight(p, y, at, d);
        // Подход к нижней ступени и проход рядом с маршем.
        let keep = vec![(at.0 - d.0, at.1 - d.1), (at.0 - 1, at.1 - d.1), (at.0 - 1, at.1)];
        // Столбы держат перекрытие.
        let room = Rect::new(r.x0 + 1, r.z0 + 1, r.x1 - 1, r.z1 - 1);
        for u in (room.x0 + 3..room.x1 - 1).step_by(5) {
            for v in (room.z0 + 3..room.z1 - 1).step_by(5) {
                if keep.iter().all(|k| (k.0 - u).abs() + (k.1 - v).abs() > 2) {
                    (0..3).for_each(|h| self.put(p, u, y + h, v, B::Concrete));
                }
            }
        }
        let rm = Room::new(room, keep);
        for _ in 0..(room.w() * room.d() / 16).clamp(3, 9) {
            let b = self.r.pick(&[B::Crate, B::Shelf, B::Crate, B::WoodD]);
            self.wallside(p, y, &rm, b, Kind::Yard);
        }
        // На ящик или доски в углу между двумя полками не взобраться: заваливаем до верха.
        for (u, v) in [(room.x0, room.z0), (room.x0, room.z1), (room.x1, room.z0), (room.x1, room.z1)] {
            let tall = |c: &City, a: i32, b: i32| c.look(p, a, y, b) != B::Air && c.look(p, a, y + 1, b) != B::Air;
            if self.look(p, u, y, v) != B::Air && self.look(p, u, y + 1, v) == B::Air && tall(self, u + if u == room.x0 { 1 } else { -1 }, v) && tall(self, u, v + if v == room.z0 { 1 } else { -1 }) {
                self.put(p, u, y + 1, v, B::WoodD);
            }
        }
    }
    /// Будка над выходом на крышу: стены по краю прямоугольника, крыша, дверь.
    pub(crate) fn booth(&mut self, p: Pen, y: i32, a: (i32, i32), b: (i32, i32), door: (i32, i32), wall: B) {
        for u in a.0..=b.0 {
            for v in a.1..=b.1 {
                if u == a.0 || u == b.0 || v == a.1 || v == b.1 {
                    (0..3).for_each(|h| self.put(p, u, y + h, v, wall));
                }
                self.put(p, u, y + 3, v, B::Roof);
            }
        }
        self.door(p, door.0, y, door.1);
    }
    /// Перегородка между квартирами рядом с серединой, в простенке, если он есть.
    fn cut(&mut self, lo: i32, hi: i32, look: &Look, len: i32) -> i32 {
        let good: Vec<i32> = (lo..=hi).filter(|&u| !look.panes.at(u, len)).collect();
        if good.is_empty() { self.r.range(lo, hi + 1) } else { self.r.pick(&good) }
    }

    /// Башня крестом: вокруг лестничного холла четыре крыла, в каждом по квартире с окнами на три стороны.
    /// tee — без переднего крыла: холл выходит прямо на фасад, крыльев три.
    pub(crate) fn cross(&mut self, r: Rect, face: u8, floors: i32, look: &Look, tee: bool) {
        self.build(r);
        let (w, d) = if face < 2 { (r.w(), r.d()) } else { (r.d(), r.w()) };
        let mut p = Pen::new(r, face);
        if self.r.chance(0.5) {
            p = p.mirror(w);
        }
        // Холл девять на девять со стенами, крылья разной длины.
        let wing = |c: &mut City, n: i32| c.r.range((n - 9 - 12).max(7), (n - 9 - 7).min(12) + 1);
        let (u0, v0) = (wing(self, w), if tee { 0 } else { wing(self, d) });
        let (u1, v1) = (u0 + 8, v0 + 8);
        // Переднее и заднее крыло бывают шире холла, каждое по-своему: иначе во всех башнях города одна и та же квартира.
        // У бокового крыла остаётся хотя бы три клетки, где видно, что дом стоит крестом.
        let [near, far] = [(); 2].map(|_| [u0, w - 1 - u1].map(|n| self.r.range(0, (n - 2).min(4))));
        let (near, far) = ((u0 - near[0], u1 + near[1]), (u0 - far[0], u1 + far[1]));
        self.mass(p, (w, d), floors, look, false, |u, v| (v0..=v1).contains(&v) || if v < v0 { near.0 <= u && u <= near.1 } else { far.0 <= u && u <= far.1 });
        let pier = |along: bool, k: i32| !look.panes.at(k, if along { w } else { d });
        let (cu, cv) = (u0 + 4, v0 + 4);
        for f in 0..floors {
            let y = G + 1 + f * FLOOR;
            for (a, b) in [((near.0 + 1, v0), (near.1 - 1, v0)), ((far.0 + 1, v1), (far.1 - 1, v1)), ((u0, v0 + 1), (u0, v1 - 1)), ((u1, v0 + 1), (u1, v1 - 1))] {
                if tee && a.1 == 0 && b.1 == 0 {
                    continue;
                }
                self.inner_wall(p, y, a, b);
            }
            // У боковых стен холла марши: дверь только у площадок.
            let ends = [v0 + 1, v0 + 2, v0 + 6, v0 + 7];
            let arms = [
                (Rect::new(near.0 + 1, 1, near.1 - 1, v0 - 1), (self.r.range(u0 + 2, u1 - 1), v0), (0, -1)),
                (Rect::new(far.0 + 1, v1 + 1, far.1 - 1, d - 2), (self.r.range(u0 + 2, u1 - 1), v1), (0, 1)),
                (Rect::new(1, v0 + 1, u0 - 1, v1 - 1), (u0, self.r.pick(&ends)), (-1, 0)),
                (Rect::new(u1 + 1, v0 + 1, w - 2, v1 - 1), (u1, self.r.pick(&ends)), (1, 0)),
            ];
            if tee && f == 0 {
                self.entry(p, cu, y, 0, 0.2);
            }
            for (i, (area, door, dir)) in arms.into_iter().enumerate() {
                if tee && i == 0 {
                    continue;
                }
                if f == 0 && i == 0 {
                    // Вестибюль: вход с улицы, почтовые ящики, лавки.
                    self.entry(p, cu, y, 0, 0.2);
                    self.door(p, cu, y, v0);
                    let rm = Room::new(area, vec![(cu, 1), (cu, v0 - 1)]);
                    for b in [B::Bench, B::Cabinet, B::Bench, B::Crate] {
                        self.wallside(p, y, &rm, b, Kind::Flat);
                    }
                    for u in area.x0..=area.x1 {
                        (area.z0..=area.z1).for_each(|v| self.put(p, u, y - 1, v, B::Tile));
                    }
                    continue;
                }
                self.home(p, door.0, y, door.1);
                let at = (door.0 + dir.0, door.1 + dir.1);
                self.dwell(p, y, area, Entry { at, dir, pier: &pier, shared: false, inner: false, more: &[] }, Kind::Flat);
                if f > 0 {
                    self.porch(p, y, area, d, f, look);
                }
                self.theme = Theme::Plain;
            }
        }
        // Подвал под холлом и задним крылом.
        self.vault(p, Rect::new(u0, v0, u1, d - 1), ((u1 - 1, v0 + 5), (0, -1)), Some(Rect::new(cu - 1, cv - 1, cu + 1, cv + 1)));
        for f in 0..floors {
            let (at, dir) = if f % 2 == 0 { ((u0 + 1, v0 + 3), (0, 1)) } else { ((u1 - 1, v0 + 5), (0, -1)) };
            self.flight(p, G + 1 + f * FLOOR, at, dir);
        }
        let top = G + 1 + floors * FLOOR;
        self.booth(p, top, (u0, v0), (u1, v1), (cu, v1), look.wall);
        // На крышу каждого крыла своя дверь.
        for (u, v) in [(cu, v0), (u0, v0 + 7), (u1, v0 + 1)] {
            if tee && v == 0 {
                continue;
            }
            self.door(p, u, top, v);
        }
        // Шахта лифта посередине холла: внутри скобы от первого этажа до крыши.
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
        for u in cu - 1..=cu + 1 {
            self.put(p, u, G + 4, -1, look.trim);
        }
    }

    /// Доходный дом вокруг двора-колодца: квартиры выходят на внутренние галереи, марши через этаж на разных сторонах двора.
    pub(crate) fn atrium(&mut self, r: Rect, face: u8, floors: i32, look: &Look, shops: bool) {
        self.build(r);
        let (w, d) = if face < 2 { (r.w(), r.d()) } else { (r.d(), r.w()) };
        let mut p = Pen::new(r, face);
        if self.r.chance(0.5) {
            p = p.mirror(w);
        }
        self.mass(p, (w, d), floors, look, false, |_, _| true);
        let pier = |along: bool, k: i32| !look.panes.at(k, if along { w } else { d });
        // Марш занимает у боковой стены три клетки посередине.
        let m = d / 2;
        let gate = w / 2 - 1;
        // На улицу квартиры всех этажей делятся одинаково: эркеры встают друг на друга.
        let (street, cut) = (self.cut(10, w - 11, look, w), self.r.chance(0.5));
        for f in 0..floors {
            let y = G + 1 + f * FLOOR;
            for (a, b) in [((1, 6), (w - 2, 6)), ((1, d - 7), (w - 2, d - 7)), ((6, 7), (6, d - 8)), ((w - 7, 7), (w - 7, d - 8))] {
                self.inner_wall(p, y, a, b);
            }
            let mut units: Vec<(Rect, (i32, i32), (i32, i32))> = vec![];
            for back in [false, true] {
                let (v0, v1, line, dir) = if back { (d - 6, d - 2, d - 7, (0, 1)) } else { (1, 5, 6, (0, -1)) };
                if back || f > 0 && !cut {
                    units.push((Rect::new(1, v0, w - 2, v1), (self.r.range(7, w - 7), line), dir));
                    continue;
                }
                let (a, b) = if f == 0 {
                    (gate - 1, gate + 2)
                } else {
                    (street, street)
                };
                self.inner_wall(p, y, (a, v0), (a, v1));
                self.inner_wall(p, y, (b, v0), (b, v1));
                units.push((Rect::new(1, v0, a - 1, v1), (self.r.range(7, a), line), dir));
                units.push((Rect::new(b + 1, v0, w - 2, v1), (self.r.range(b + 1, w - 7), line), dir));
            }
            let sides: Vec<i32> = (7..=d - 8).filter(|v| !(m - 1..=m + 1).contains(v)).collect();
            units.push((Rect::new(1, 7, 5, d - 8), (6, self.r.pick(&sides)), (-1, 0)));
            units.push((Rect::new(w - 6, 7, w - 2, d - 8), (w - 7, self.r.pick(&sides)), (1, 0)));
            for (area, door, dir) in units {
                if f == 0 && area.z0 == 1 && shops && self.r.chance(0.7) {
                    self.storefront(p, y, area, &[], false);
                    continue;
                }
                self.home(p, door.0, y, door.1);
                let at = (door.0 + dir.0, door.1 + dir.1);
                self.dwell(p, y, area, Entry { at, dir, pier: &pier, shared: false, inner: false, more: &[] }, Kind::Flat);
                if f > 0 {
                    self.porch(p, y, area, d, f, look);
                }
                if f > 0 && look.oriel && area.z0 == 1 {
                    self.oriel(p, y, area, look);
                }
                self.theme = Theme::Plain;
            }
            if f == 0 {
                // Подворотня.
                for u in gate..=gate + 1 {
                    for v in 0..=6 {
                        self.put(p, u, y - 1, v, B::Paver);
                        (0..3).for_each(|h| self.put(p, u, y + h, v, B::Air));
                    }
                    self.door(p, u, y, 0);
                    self.put(p, u, y + 2, 0, look.trim);
                }
            }
        }
        // Двор: колодец до неба, перила галерей, внизу брусчатка, дерево и лавки.
        let (cu, cv) = (w / 2, d / 2);
        for f in 0..=floors {
            let y = G + 1 + f * FLOOR;
            for u in 7..=w - 8 {
                for v in 7..=d - 8 {
                    let hole = (10..=w - 11).contains(&u) && (10..=d - 11).contains(&v);
                    let rim = !hole && (9..=w - 10).contains(&u) && (9..=d - 10).contains(&v);
                    if f == 0 {
                        self.put(p, u, y - 1, v, if hole || rim { B::Paver } else { B::Tile });
                    } else if hole {
                        self.put(p, u, y - 1, v, B::Air);
                    } else if rim {
                        self.put(p, u, y - 1, v, look.trim);
                        self.put(p, u, y, v, B::Fence);
                    }
                }
            }
        }
        self.put(p, cu, G, cv, B::Dirt);
        for h in 1..=4 {
            self.put(p, cu, G + h, cv, B::Log);
        }
        for a in -1..=1i32 {
            for b in -1..=1i32 {
                for h in 4..=6 {
                    if (a.abs() + b.abs() + (h == 6) as i32) < 3 && self.look(p, cu + a, G + h, cv + b) == B::Air {
                        self.put(p, cu + a, G + h, cv + b, B::Leaves);
                    }
                }
            }
        }
        for (a, b) in [(-2, 0), (2, 0)] {
            self.put(p, cu + a, G + 1, cv + b, B::Bench);
        }
        let (left, right) = ((7, m - 1), (w - 8, m + 1));
        self.vault(p, Rect::new(6, 6, w - 7, d - 7), (right, (0, -1)), None);
        for f in 0..floors {
            let (at, dir) = if f % 2 == 0 { (left, (0, 1)) } else { (right, (0, -1)) };
            self.flight(p, G + 1 + f * FLOOR, at, dir);
        }
        let top = G + 1 + floors * FLOOR;
        if floors % 2 == 1 {
            self.booth(p, top, (6, m - 3), (9, m + 3), (8, m + 3), look.wall);
        } else {
            self.booth(p, top, (w - 10, m - 3), (w - 7, m + 3), (w - 9, m - 3), look.wall);
        }
    }

    /// Галерейный дом: лестница в башенке с краю, к квартирам ведёт открытая галерея со двора.
    pub(crate) fn gallery(&mut self, r: Rect, face: u8, floors: i32, look: &Look) {
        self.build(r);
        let (w, d) = if face < 2 { (r.w(), r.d()) } else { (r.d(), r.w()) };
        let mut p = Pen::new(r, face);
        if self.r.chance(0.5) {
            p = p.mirror(w);
        }
        self.mass(p, (w, d), floors, look, false, |_, _| true);
        let pier = |along: bool, k: i32| !along || !look.panes.at(k, w);
        let (wall, cu) = (d - 4, w - 3);
        for f in 0..floors {
            let y = G + 1 + f * FLOOR;
            self.inner_wall(p, y, (cu - 1, 1), (cu - 1, wall));
            for u in 1..cu - 1 {
                for h in 0..3 {
                    // Окна кухонь смотрят на галерею.
                    self.put(p, u, y + h, wall, if h > 0 && u % 5 == 3 { B::Glass } else { look.wall });
                    let post = u % 6 == 0;
                    self.put(p, u, y + h, d - 1, if post { look.trim } else if h == 0 && f > 0 { B::Fence } else { B::Air });
                }
                for v in wall + 1..d - 1 {
                    self.put(p, u, y - 1, v, B::Concrete);
                }
            }
            let mut a = 1;
            while a < cu - 1 {
                let n = self.r.range(9, 15);
                let mut b = a + n - 1;
                if cu - 2 - b < 9 {
                    b = cu - 2;
                } else {
                    // Стена между квартирами встаёт в простенок.
                    b += (0..3).find(|k| !look.panes.at(b + 1 + k, w)).unwrap_or(0);
                    if cu - 2 - b < 9 {
                        b = cu - 2;
                    }
                }
                if b < cu - 2 {
                    self.inner_wall(p, y, (b + 1, 1), (b + 1, wall - 1));
                    (0..3).for_each(|h| self.put(p, b + 1, y + h, wall, look.wall));
                }
                let u = self.r.range(a, b + 1);
                (1..3).for_each(|h| self.put(p, u, y + h, wall, look.wall));
                self.home(p, u, y, wall);
                self.dwell(p, y, Rect::new(a, 1, b, wall - 1), Entry { at: (u, wall - 1), dir: (0, -1), pier: &pier, shared: false, inner: false, more: &[] }, Kind::Flat);
                if f > 0 && look.balcony != Balcony::None {
                    self.porch(p, y, Rect::new(a, 1, b, wall - 1), d, f, look);
                }
                self.theme = Theme::Plain;
                a = b + 2;
            }
        }
        self.cellar(p, w, d, (cu, cu + 1), true);
        for f in -1..floors {
            self.flight(p, G + 1 + f * FLOOR, (cu, 2), (0, 1));
        }
        self.entry(p, cu + 1, G + 1, 0, 0.2);
        for u in cu..=cu + 2 {
            self.put(p, u, G + 4, -1, look.trim);
        }
        self.booth(p, G + 1 + floors * FLOOR, (cu - 1, 0), (cu + 2, 6), (cu + 1, 6), look.wall);
        self.escape(p, 6, d, floors);
    }

    /// Таунхаус: узкий дом на одну семью, внизу кухня и гостиная, наверху спальни, своя лестница и подвал.
    pub(crate) fn townhouse(&mut self, r: Rect, face: u8, floors: i32, look: &Look) {
        self.build(r);
        let (w, d) = if face < 2 { (r.w(), r.d()) } else { (r.d(), r.w()) };
        let mut p = Pen::new(r, face);
        if self.r.chance(0.5) {
            p = p.mirror(w);
        }
        self.mass(p, (w, d), floors, look, true, |_, _| true);
        self.sides.extend([(0, -1), (w - 1, 1)].map(|(u, out)| Side { p, u, out, d, floors, look: *look }));
        let pier = |along: bool, k: i32| !along || !look.panes.at(k, w);
        // Дверь одна на весь дом: в ней номер, жилец и замок.
        self.home(p, 2, G + 1, 0);
        for f in 0..floors {
            let y = G + 1 + f * FLOOR;
            self.inner_wall(p, y, (3, 1), (3, d - 2));
            let v = self.r.range(1, d - 1);
            self.door(p, 3, y, v);
            self.level(p, y, Rect::new(4, 1, w - 2, d - 2), Entry { at: (4, v), dir: (1, 0), pier: &pier, shared: false, inner: true, more: &[] }, f > 0);
            if f > 0 && look.oriel {
                self.oriel(p, y, Rect::new(4, 1, w - 2, d - 2), look);
            } else if f > 0 {
                self.porch(p, y, Rect::new(4, 1, w - 2, d - 2), d, f, look);
            }
        }
        self.theme = Theme::Plain;
        self.cellar(p, w, d, (1, 2), false);
        for f in -1..floors {
            self.flight(p, G + 1 + f * FLOOR, (1, 2), (0, 1));
        }
        let y = G + 1 + floors * FLOOR;
        self.roof(p, (w, d), y, look.top, look.tiles, look.wall);
        self.loft(p, Rect::new(0, 0, w - 1, d - 1), y, Rect::new(0, 0, 3, 6), Kind::Village);
        let (x, z) = p.at(0, 0);
        if self.apart(x, z, |c| c.r.chance(0.7)) {
            self.eave_ladder(p, (1, w - 1), d, y);
        }
        for u in 1..=3 {
            if self.look(p, u, G + 4, -1) == B::Air {
                self.put(p, u, G + 4, -1, look.trim);
            }
        }
    }
}
