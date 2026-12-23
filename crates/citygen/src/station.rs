//! Вокзал с платформой, электричкой и переходом под путями и почтамт с часами на башне.
use crate::city::*;
use crate::civic::*;
use crate::roads::Part;
use crate::rooms::*;
use world::*;

/// Участок вокзала: платформа, здание и площадь за ним.
pub(crate) const SIZE: (i32, i32) = (45, 17);

impl City {
    /// Вокзал стоит за путями, фасадом к городу. Место ищется вдоль всей железной дороги.
    pub(crate) fn station(&mut self) {
        let (w, d) = SIZE;
        // Полоса рельсов: от z0 - 2 до z0 + 8 на северном или южном краю города.
        let (lo, hi) = (self.size.lo(), self.size.hi());
        let Some(z0) = [lo + 6, hi - 15].into_iter().find(|z| (lo..hi).filter(|&x| self.w.get([x, G, z + 1]) == B::Rail).count() > 200) else { return };
        let face = u8::from(z0 < C);
        let place = |x: i32| if face == 1 { Rect::new(x, z0 - 2 - d, x + w - 1, z0 - 3) } else { Rect::new(x, z0 + 9, x + w - 1, z0 + 8 + d) };
        // Полосы ближнего к платформе пути.
        let near = if face == 1 { (-6, -3) } else { (-5, -2) };
        let open = |c: &City, r: Rect| (r.z0..=r.z1).all(|z| (r.x0..=r.x1).all(|x| c.plan.part(x, z) == Part::None && c.w.get([x, G + 1, z]) == B::Air));
        let mut can = vec![];
        for x in (lo + 24..hi - 32 - w).step_by(3) {
            let p = Pen::new(place(x), face);
            let all = p.rect((-8, -14), (w + 10, d + 6));
            let dry = (all.x0..=all.x1).all(|x| (all.z0..=all.z1).step_by(5).all(|z| !self.wet(x, z, 5)));
            let bed = p.rect((-2, -11), (w + 6, -1));
            let soil = (bed.z0..=bed.z1).all(|z| (bed.x0..=bed.x1).all(|x| matches!(self.w.get([x, G, z]), B::Grass | B::Dirt | B::Sand | B::Gravel | B::Rail | B::WoodD | B::Concrete)));
            // Выход из перехода за путями и переезд должны быть свободны.
            if !dry || !soil || !open(self, p.rect((19, -14), (30, -9))) || !open(self, p.rect((w + 1, -11), (w + 6, -1))) {
                continue;
            }
            let free = (0..2).filter(|k| open(self, p.rect((3 + k * 16, near.0 - 1), (17 + k * 16, near.1)))).count() as i32;
            can.push((free * 1000 - (x + w / 2 - C).abs() + self.r.range(0, 160), x));
        }
        let Some(&(_, x)) = can.iter().max() else { return };
        let lot = place(x);
        let p = Pen::new(lot, face);
        // Холмы за городом срезаны под площадку, склон поднимается по блоку.
        for u in -10..w + 15 {
            for v in 0..d + 12 {
                let far = (-1 - u).max(u - w - 6).max(v - d).max(0);
                let (x, z) = p.at(u, v);
                if self.w.get([x, G + 1 + far, z]) == B::Air {
                    continue;
                }
                for y in G + 1 + far..NY - 1 {
                    self.w.put(x, y, z, B::Air);
                }
                self.w.put(x, G + far, z, B::Grass);
            }
        }
        self.build(p.rect((-1, 0), (w + 6, d)));
        // Переезд: дорога от площади через пути до Объездной.
        for u in w + 2..=w + 5 {
            for v in (-26..=d).rev() {
                let (x, z) = p.at(u, v);
                if v < 0 && self.plan.part(x, z) != Part::None {
                    break;
                }
                let b = if self.w.get([x, G, z]) == B::Rail { B::Rail } else if (-11..0).contains(&v) { B::WoodD } else { B::Asphalt };
                self.w.put(x, G, z, b);
            }
        }
        for (u, v) in [(w + 1, -12), (w + 6, 1)] {
            self.solid(p, (u, v), (u, v), (G + 1, G + 2), B::Post);
        }
        self.terminal(p, (w, d));
        for k in 0..2 {
            let u = 3 + k * 16;
            // И дальний путь рядом пуст: иначе вагон закроет двери тому, что стоит за ним.
            if open(self, p.rect((u, near.0 - 1), (u + 14, near.1))) {
                self.coach(p, u, near);
            }
        }
        self.sign(lot, face, Kind::Station, 2, Civic::Station.name());
    }

    /// Вагон электрички: пол вровень с платформой, скамьи у дальней стены, двери к платформе и на другую сторону.
    fn coach(&mut self, p: Pen, u: i32, (v0, v1): (i32, i32)) {
        let y = G + 2;
        self.solid(p, (u, v0), (u + 14, v1), (G + 1, G + 1), B::Metal);
        self.solid(p, (u, v0), (u + 14, v1), (y, y + 2), B::Air);
        self.ring(p, (u, v0), (u + 14, v1), (y, y + 2), B::StuccoG);
        self.solid(p, (u, v0), (u + 14, v1), (y + 3, y + 3), B::Metal);
        for a in 1..14 {
            for v in [v0, v1] {
                self.put(p, u + a, y, v, B::StuccoR);
                if a % 4 != 0 {
                    self.put(p, u + a, y + 1, v, B::Glass);
                }
            }
        }
        for a in [3, 11] {
            self.door(p, u + a, y, v1);
            self.solid(p, (u + a, v1 + 1), (u + a, -1), (G + 1, G + 1), B::Metal);
        }
        // С другой стороны до земли далеко, там подножка.
        if (G + 1..=G + 3).all(|h| self.look(p, u + 7, h, v0 - 1) == B::Air) {
            self.door(p, u + 7, y, v0);
            self.put(p, u + 7, G + 1, v0 - 1, B::Stair);
        }
        for a in [1, 2, 4, 5, 9, 10, 12] {
            self.put(p, u + a, y, v0 + 1, B::Bench);
        }
        for a in [13, 8] {
            let b = self.r.pick(&[B::Crate, B::Crate, B::Cabinet]);
            self.loot(p, u + a, y, v0 + 1, b, Kind::Station);
        }
    }

    fn terminal(&mut self, p: Pen, (w, d): (i32, i32)) {
        let k = Kind::Station;
        let y = G + 1;
        let y2 = y + FLOOR;
        let (wall, trim) = self.r.pick(&[(B::StuccoY, B::BrickW), (B::StuccoG, B::BrickW), (B::StuccoB, B::BrickW), (B::StuccoR, B::BrickW)]);
        let back = d - 4;
        // Платформа на блок выше земли, над ней навес на столбах, за зданием площадь.
        self.solid(p, (0, -1), (w - 1, 3), (G, G), B::Walk);
        self.solid(p, (0, 0), (w - 1, 2), (y, y), B::Concrete);
        self.solid(p, (0, 0), (w - 1, 0), (y, y), B::Paver);
        self.solid(p, (0, 0), (w - 1, 2), (y + 5, y + 5), B::Metal);
        for u in (2..w).step_by(5) {
            self.solid(p, (u, 1), (u, 1), (y + 1, y + 4), B::Post);
            if u % 2 == 0 {
                self.put(p, u + 2, y + 1, 1, B::Bench);
            }
        }
        self.solid(p, (0, back + 1), (w + 1, d), (G, G), B::Asphalt);
        self.solid(p, (14, back + 1), (30, back + 1), (G, G), B::Granite);
        // Крылья в два этажа.
        for a in [0, 30] {
            let skin = move |s: u8, k: i32, f: i32, h: i32| {
                if s < 2 && k % 3 == 1 && k < 14 && h > 0 && !(s == 1 && a == 0 && k < 8) {
                    B::Glass
                } else if h == 2 && f == 0 || k % 14 == 0 {
                    trim
                } else {
                    wall
                }
            };
            self.storeys(p, (a, 4), (a + 14, back), 2, (B::Tile, trim), &skin);
        }
        // Зал в три света: арки окон к путям и к площади, над ними фронтон.
        self.solid(p, (14, 4), (30, back), (G, G), B::Granite);
        self.solid(p, (15, 5), (29, back - 1), (y, y + 10), B::Air);
        for v in [4, back] {
            self.solid(p, (14, v), (30, v), (y, y + 10), wall);
            for u in 15..30 {
                let arch = (u - 15) % 5;
                if arch < 4 {
                    self.solid(p, (u, v), (u, v), (y + 3, if arch == 0 || arch == 3 { y + 6 } else { y + 7 }), B::Glass);
                }
            }
        }
        for u in [14, 30] {
            self.solid(p, (u, 4), (u, back), (y, y + 10), wall);
        }
        self.ring(p, (14, 4), (30, back), (y + 10, y + 10), trim);
        self.solid(p, (14, 4), (30, back), (y + 11, y + 11), B::Metal);
        for i in 1..=3 {
            self.solid(p, (14 + i * 2, 4), (30 - i * 2, back), (y + 11 + i, y + 11 + i), B::Metal);
            for v in [4, back] {
                self.solid(p, (14 + i * 2, v), (30 - i * 2, v), (y + 10 + i, y + 10 + i), trim);
            }
        }
        for v in [4, back] {
            for u in [17, 18, 26, 27] {
                self.door(p, u, y, v);
            }
        }
        // Галерея вдоль задней стены соединяет вторые этажи крыльев.
        self.solid(p, (15, back - 3), (29, back - 1), (y + 3, y + 3), B::Tile);
        self.solid(p, (15, back - 3), (29, back - 3), (y2, y2), B::Fence);
        for u in [14, 30] {
            self.door(p, u, y2, back - 2);
            self.opening(p, (u, 7), (u, 8), y, 2);
        }
        // Подземный переход из зала под путями к Объездной.
        self.solid(p, (20, -14), (23, 9), (G - 4, G - 1), B::Tile);
        self.solid(p, (21, -13), (22, 8), (G - 3, G - 1), B::Air);
        for u in [21, 22] {
            self.upstairs(p, (u, 6), (0, 1));
        }
        self.ring(p, (20, 5), (23, 8), (y, y), B::Fence);
        self.opening(p, (21, 6), (22, 8), y, 1);
        for v in [-14, -11] {
            self.solid(p, (24, v), (27, v), (G - 4, G), B::Concrete);
            self.solid(p, (23, v), (27, v), (y, y), B::Fence);
        }
        for v in [-13, -12] {
            self.descend(p, (28, v), (-1, 0));
            self.opening(p, (23, v), (23, v), G - 3, 3);
            self.put(p, 23, y, v, B::Fence);
        }
        for v in [-9, -4, 1] {
            self.put(p, 21, G - 3, v, B::Bench);
        }
        self.loot(p, 22, G - 3, -7, B::Crate, k);
        self.loot(p, 21, G - 3, -1, B::Crate, k);
        // Скамьи рядами, под галереей буфет и багаж.
        for v in [6, 8] {
            for u in [16, 17, 25, 26, 28] {
                self.put(p, u, y, v, B::Bench);
            }
        }
        for (u, b) in [(15, B::Fridge), (16, B::Shelf), (28, B::Cabinet), (29, B::Crate)] {
            self.loot(p, u, y, back - 1, b, k);
            if matches!(b, B::Fridge | B::Shelf) {
                self.put(p, u, y + 1, back - 1, b);
            }
        }
        // Левое крыло: буфет и лестница, наверху комнаты отдыха.
        self.shaft(p, (1, back - 3), 2, wall);
        self.screen(p, (8, 9), (13, 9), y);
        self.door(p, 11, y, 9);
        self.goods(p, y, &Room::new(Rect::new(8, 10, 13, back - 1), vec![(11, 10)]), &[B::Crate, B::Shelf, B::Locker], k);
        let cafe = Room::new(Rect::new(1, 5, 13, 8), vec![(13, 7), (13, 8), (6, 8), (4, 5), (11, 8)]);
        self.door(p, 4, y, 4);
        self.goods(p, y, &cafe, &[B::Fridge, B::Cabinet, B::Stove, B::Sink], k);
        for _ in 0..3 {
            self.table(p, y, &cafe, 2);
        }
        self.screen(p, (8, 5), (8, back - 1), y2);
        self.door(p, 8, y2, 7);
        let rest = Room::new(Rect::new(1, 5, 7, 8), vec![(7, 7), (6, 8)]);
        for _ in 0..2 {
            self.bed(p, y2, &rest, false, false);
        }
        self.goods(p, y2, &rest, &[B::Wardrobe, B::Cabinet], k);
        let duty = Room::new(Rect::new(9, 5, 13, back - 1), vec![(9, 7), (13, back - 2)]);
        self.goods(p, y2, &duty, &[B::Tv, B::Locker, B::MedBox, B::Cabinet], k);
        self.table(p, y2, &duty, 2);
        // Правое крыло: кассы и камера хранения с воротами на платформу, наверху контора и рация.
        self.screen(p, (36, 5), (36, back - 1), y);
        for v in [6, 9] {
            self.put(p, 36, y + 1, v, B::Glass);
        }
        self.door(p, 36, y, 11);
        let desk = Room::new(Rect::new(31, 5, 35, back - 1), vec![(31, 7), (31, 8), (35, 11)]);
        self.goods(p, y, &desk, &[B::Cabinet, B::Locker, B::Chair, B::Table], k);
        for u in 38..43 {
            for v in [8, 9] {
                if self.r.chance(0.45) { self.loot(p, u, y, v, B::Cabinet, k) } else { self.put(p, u, y, v, B::Metal) }
                self.put(p, u, y + 1, v, B::Metal);
            }
        }
        self.opening(p, (39, 4), (41, 4), y, 3);
        self.goods(p, y, &Room::new(Rect::new(37, 11, 43, back - 1), vec![(37, 11)]), &[B::Crate, B::Shelf, B::Crate], k);
        self.screen(p, (37, 5), (37, back - 1), y2);
        self.door(p, 37, y2, 8);
        let post = Room::new(Rect::new(31, 5, 36, back - 1), vec![(31, back - 2), (36, 8)]);
        self.goods(p, y2, &post, &[B::Shelf, B::Cabinet, B::Bench, B::Wardrobe], k);
        self.table(p, y2, &post, 2);
        let radio = Room::new(Rect::new(38, 5, 43, back - 1), vec![(38, 8), (41, back - 1)]);
        self.goods(p, y2, &radio, &[B::Locker, B::Tv, B::Cabinet, B::Crate], k);
        self.table(p, y2, &radio, 1);
        self.fire_stair(p, 41, back + 1, 2);
        // Башня с часами на стыке зала и левого крыла.
        let top = y + 19;
        self.solid(p, (10, 4), (14, 8), (y + 8, top), wall);
        for q in [y + 8, y + 13, top] {
            self.ring(p, (10, 4), (14, 8), (q, q), trim);
        }
        self.solid(p, (11, 5), (13, 7), (y + 8, top - 1), B::Air);
        self.door(p, 10, y + 8, 6);
        self.solid(p, (11, 5), (13, 7), (y + 12, y + 12), B::WoodD);
        self.solid(p, (13, 7), (13, 7), (y + 8, y + 12), B::Ladder);
        self.loot(p, 11, y + 13, 5, B::Crate, k);
        self.put(p, 13, y + 13, 5, B::Candle);
        for i in 0..3 {
            self.solid(p, (10 + i, 4 + i), (14 - i, 8 - i), (top + 1 + i * 2, top + 2 + i * 2), if i == 2 { B::Metal } else { trim });
        }
        self.solid(p, (12, 6), (12, 6), (top + 7, top + 9), B::Post);
        self.fitting(p, Fitting::Clock, (12, 3), y + 16, (0, -1));
        self.fitting(p, Fitting::Clock, (12, 9), y + 16, (0, 1));
        self.board(p, Civic::Station, (22, 3), y + 9, (0, -1));
        self.board(p, Civic::Station, (22, back + 1), y + 9, (0, 1));
        for u in [3, 9, 34] {
            let r = p.rect((u, back + 2), (u + 3, back + 3));
            if self.r.chance(0.7) {
                self.park(r.x0, r.z0, r.d() > r.w(), false);
            }
        }
    }

    /// Почтамт: операционный зал с окошками, сортировка с рампой во двор, наверху телефонная станция, на углу башня с часами и мачтой.
    pub(crate) fn post(&mut self, p: Pen, (w, d): (i32, i32)) -> i32 {
        let k = Kind::Post;
        let y = G + 1;
        let y2 = y + FLOOR;
        let (wall, trim) = self.r.pick(&[(B::StuccoB, B::BrickW), (B::BrickY, B::Stucco), (B::Clinker, B::BrickW)]);
        let back = d - 6;
        let e = w - 1;
        let skin = move |s: u8, k: i32, f: i32, h: i32| match s {
            // Ленты окон во весь фасад.
            0 if k > 6 && k < e && (f == 0 || h == 1) && k % 5 != 1 => B::Glass,
            1 | 2 if k % 4 == 2 && h == 1 && !(s == 1 && k > 18) => B::Glass,
            _ if h == 2 && f == 0 => trim,
            _ => wall,
        };
        self.storeys(p, (0, 0), (e, back), 2, (B::Tile, trim), &skin);
        self.shaft(p, (20, back - 3), 2, wall);
        // Перегородка с окошками, за ней сортировка.
        self.screen(p, (1, 7), (e - 1, 7), y);
        for u in (9..e - 3).step_by(3) {
            self.solid(p, (u, 7), (u + 1, 7), (y + 1, y + 1), B::Glass);
        }
        self.door(p, 3, y, 7);
        for u in [15, 16] {
            self.door(p, u, y, 0);
        }
        self.door(p, e, y, 4);
        // Телефонные кабины у окон.
        self.solid(p, (8, 1), (12, 2), (y, y + 2), B::WoodD);
        for u in [9, 11] {
            self.opening(p, (u, 1), (u, 1), y, 2);
            self.door(p, u, y, 2);
        }
        let hall = Room::new(Rect::new(1, 3, e - 1, 6), vec![(15, 3), (16, 3), (3, 6), (e - 1, 4), (9, 3), (11, 3)]);
        self.goods(p, y, &hall, &[B::Bench, B::Cabinet, B::Bench, B::Cabinet, B::Cabinet, B::Bench], k);
        self.table(p, y, &hall, 1);
        let sort = Room::new(Rect::new(1, 8, 18, back - 1), vec![(3, 8), (18, 8), (18, 9), (5, back - 1), (6, back - 1), (7, back - 1), (12, back - 1)]);
        self.shelves(p, y, sort.clone(), k);
        self.goods(p, y, &sort, &[B::Crate, B::Crate, B::Shelf, B::Crate, B::Crate], k);
        // Ворота во двор подняты, под козырьком почтовый фургон.
        self.opening(p, (5, back), (7, back), y, 3);
        self.solid(p, (3, back + 1), (13, d), (G, G), B::Asphalt);
        self.solid(p, (4, back + 1), (8, back + 2), (y + 3, y + 3), B::Metal);
        self.entry(p, 12, y, back, 0.6);
        let r = p.rect((5, back + 2), (6, back + 5));
        self.park(r.x0, r.z0, r.d() > r.w(), false);
        // Второй этаж: коммутатор и отдел доставки.
        self.screen(p, (13, 1), (13, back - 1), y2);
        self.door(p, 13, y2, 5);
        for u in [3, 6, 9] {
            self.solid(p, (u, 3), (u, 9), (y2, y2 + 1), B::Metal);
            self.opening(p, (u, 6), (u, 6), y2, 2);
        }
        let wire = Room::new(Rect::new(1, 1, 12, back - 1), vec![(12, 5), (3, back - 1)]);
        self.goods(p, y2, &wire, &[B::Locker, B::Cabinet, B::Crate, B::Locker], k);
        let mail = Room::new(Rect::new(14, 1, e - 1, 9), vec![(14, 5), (25, 9)]);
        self.goods(p, y2, &mail, &[B::Shelf, B::Wardrobe, B::Cabinet, B::Crate, B::MedBox], k);
        for _ in 0..2 {
            self.table(p, y2, &mail, 2);
        }
        self.fire_stair(p, 3, back + 1, 2);
        // Башня: дверь с крыши, внутри лестница на площадку под мачтой.
        let (y3, top) = (y2 + FLOOR, y2 + FLOOR + 11);
        self.solid(p, (0, 0), (6, 6), (y3, top), wall);
        self.solid(p, (1, 1), (5, 5), (y3, top - 1), B::Air);
        for q in [y3 + 4, top] {
            self.ring(p, (0, 0), (6, 6), (q, q), trim);
        }
        self.solid(p, (1, 1), (5, 5), (y3 + 4, y3 + 4), B::WoodD);
        self.solid(p, (2, 0), (4, 0), (y3 + 1, y3 + 2), B::Glass);
        self.solid(p, (0, 2), (0, 4), (y3 + 1, y3 + 2), B::Glass);
        self.door(p, 6, y3, 3);
        self.solid(p, (5, 5), (5, 5), (y3, top), B::Ladder);
        self.ring(p, (0, 0), (6, 6), (top + 1, top + 1), B::Fence);
        self.solid(p, (3, 3), (3, 3), (top + 1, top + 12), B::Metal);
        for q in [top + 6, top + 9] {
            self.solid(p, (1, 3), (5, 3), (q, q), B::Metal);
        }
        self.loot(p, 1, y3, 1, B::Locker, k);
        self.put(p, 3, y3, 1, B::Table);
        self.loot(p, 1, y3 + 5, 1, B::Crate, k);
        self.fitting(p, Fitting::Clock, (3, -1), y3 + 8, (0, -1));
        self.fitting(p, Fitting::Clock, (-1, 3), y3 + 8, (-1, 0));
        self.board(p, Civic::Post, (16, -1), y2 + 3, (0, -1));
        2
    }
}
