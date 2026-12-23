//! Торговый центр с атриумом, банк с хранилищем, автосервис с ямами и баня с котельной в подвале.
use crate::city::*;
use crate::civic::*;
use crate::rooms::*;
use world::*;

impl City {
    /// Торговый центр: три яруса галерей вокруг атриума под стеклянным фонарём, эскалаторы, магазины по бокам, разгрузка сзади.
    pub(crate) fn mall(&mut self, p: Pen, (w, d): (i32, i32)) -> i32 {
        let k = Kind::Mall;
        let floors = 3;
        let (wall, trim, mark) = self.r.pick(&[(B::Siding, B::Concrete, B::StuccoR), (B::PanelB, B::BrickW, B::StuccoY), (B::Concrete, B::BrickW, B::StuccoB)]);
        let skin = move |s: u8, k: i32, _: i32, h: i32| match s {
            0 if k % 6 != 0 && k < w - 1 => B::Glass,
            2 | 3 if h == 1 && k % 9 > 5 => B::Glass,
            _ if k % 6 == 0 => trim,
            _ => wall,
        };
        self.storeys(p, (0, 0), (w - 1, d - 1), floors, (B::Tile, trim), &skin);
        // Атриум: перекрытия вырезаны, по краю ограждение, сверху стеклянный шатёр.
        let (a, b) = ((14, 8), (23, 19));
        self.solid(p, a, b, (G, G), B::Paver);
        for f in 1..=floors {
            self.solid(p, a, b, (G + f * FLOOR, G + f * FLOOR), B::Air);
            if f < floors {
                self.ring(p, (13, 7), (24, 20), (G + 1 + f * FLOOR, G + 1 + f * FLOOR), B::Fence);
            }
        }
        let top = G + floors * FLOOR;
        for i in 0..4 {
            self.ring(p, (a.0 + i, a.1 + i), (b.0 - i, b.1 - i), (top + i, top + i), B::Glass);
            for (u, v) in [(a.0 + i, a.1 + i), (b.0 - i, a.1 + i), (a.0 + i, b.1 - i), (b.0 - i, b.1 - i)] {
                self.put(p, u, top + i, v, B::Metal);
            }
        }
        self.solid(p, (17, 11), (20, 16), (top + 3, top + 3), B::Glass);
        let (y, y1, y2) = (G + 1, G + 1 + FLOOR, G + 1 + 2 * FLOOR);
        // Эскалаторы: с первого яруса на второй сзади, со второго на мостик третьего спереди.
        self.solid(p, (14, 11), (23, 14), (y2 - 1, y2 - 1), B::Tile);
        for v in [11, 14] {
            self.solid(p, (14, v), (23, v), (y2, y2), B::Fence);
        }
        for u in [13, 24] {
            self.opening(p, (u, 12), (u, 13), y2, 1);
        }
        for (us, v, d, y) in [([17, 18], 17, 1, y), ([20, 21], 8, 1, y1)] {
            for u in us {
                self.flight(p, y, (u, v), (0, d));
                for i in 0..3 {
                    self.put(p, u, y + i - 1, v + i, B::Metal);
                }
            }
        }
        self.opening(p, (17, 20), (18, 20), y1, 1);
        self.opening(p, (20, 7), (21, 7), y1, 1);
        self.opening(p, (20, 11), (21, 11), y2, 1);
        for (u, v) in [(15, 9), (22, 9), (15, 14), (22, 14), (22, 18)] {
            self.put(p, u, y, v, B::Hedge);
            self.put(p, u, y, v - 1, B::Bench);
        }
        // Служебная полоса сзади: лестница и склад, в склад ведут ворота со двора.
        for f in 0..floors {
            let y = G + 1 + f * FLOOR;
            self.screen(p, (10, 23), (27, 23), y);
            self.door(p, 12, y, 23);
            self.door(p, 22, y, 23);
        }
        self.shaft(p, (11, d - 4), floors, wall);
        for f in 0..floors {
            let y = G + 1 + f * FLOOR;
            let store = Room::new(Rect::new(18, 24, 26, d - 2), vec![(22, 24), (18, 24), (21, d - 2), (22, d - 2), (23, d - 2)]);
            self.goods(p, y, &store, &[B::Crate, B::Crate, B::Shelf, B::Crate, B::Locker], k);
            // По три магазина с каждой стороны, витрины на галерею.
            for (side, u, (u0, u1)) in [(0, 10, (1, 9)), (1, 27, (28, w - 2))] {
                self.solid(p, (u, 1), (u, d - 2), (y, y + 1), B::Glass);
                self.solid(p, (u, 1), (u, d - 2), (y + 2, y + 2), mark);
                for v in [10, 19] {
                    self.screen(p, (u0, v), (u1, v), y);
                    self.solid(p, (u, v), (u, v), (y, y + 2), trim);
                }
                self.solid(p, (u, 23), (u, d - 2), (y, y + 2), B::Wallpaper);
                let inner = if side == 0 { u1 } else { u0 };
                for (n, v0, v1, door) in [(0, 1, 9, 5), (1, 11, 18, 14), (2, 20, d - 2, 21)] {
                    self.opening(p, (u, door), (u, door + 1), y, 2);
                    let rm = Room::new(Rect::new(u0, v0, u1, v1), vec![(inner, door), (inner, door + 1), (1, 5), (33, d - 2)]);
                    self.boutique(p, y, rm, (f * 2 + side * 3 + n) % 6, f);
                }
            }
        }
        // Входы: двери под порталом, служебная дверь сбоку, ворота разгрузки, пожарная лестница.
        self.solid(p, (13, 0), (24, 0), (y + 3, top + 3), mark);
        self.solid(p, (15, -1), (22, -1), (y + 3, y + 3), B::Metal);
        for u in 17..=20 {
            self.door(p, u, y, 0);
        }
        self.door(p, 0, y, 5);
        self.opening(p, (21, d - 1), (23, d - 1), y, 3);
        self.solid(p, (24, d - 1), (25, d - 1), (y, y + 2), B::Metal);
        self.solid(p, (19, d), (27, d + 1), (G, G), B::Asphalt);
        self.fire_stair(p, 33, d, floors);
        self.board(p, Civic::Mall, (18, -1), y + 9, (0, -1));
        floors
    }
    /// Магазин: чем торговал, решает what. Наверху вместо него кафе.
    fn boutique(&mut self, p: Pen, y: i32, rm: Room, what: i32, f: i32) {
        let k = Kind::Mall;
        match what {
            _ if f == 2 && what < 3 => {
                self.goods(p, y, &rm, &[B::Fridge, B::Stove, B::Sink, B::Cabinet, B::Fridge], k);
                for _ in 0..5 {
                    self.table(p, y, &rm, 2);
                }
            }
            0 => self.shelves(p, y, rm, k),
            // Одежда и обувь.
            1 | 4 => {
                self.goods(p, y, &rm, &[B::Wardrobe, B::Wardrobe, B::Shelf, B::Wardrobe, B::Bench, B::Bench], k);
                self.table(p, y, &rm, 0);
            }
            2 => self.goods(p, y, &rm, &[B::MedBox, B::Shelf, B::MedBox, B::Cabinet, B::Shelf, B::Bench], k),
            // Техника.
            3 => {
                self.goods(p, y, &rm, &[B::Shelf, B::Crate, B::Shelf, B::Crate], k);
                for _ in 0..4 {
                    self.wallside(p, y, &rm, B::Tv, k);
                }
            }
            _ => {
                self.goods(p, y, &rm, &[B::Shelf, B::Shelf, B::Sofa, B::Cabinet, B::Shelf], k);
                self.table(p, y, &rm, 2);
            }
        }
    }

    /// Банк: гранитный портик, операционный зал в два света, под ним хранилище за двойной дверью и подкоп со двора.
    pub(crate) fn bank(&mut self, p: Pen, (w, d): (i32, i32)) -> i32 {
        let k = Kind::Bank;
        let (y, y2, low) = (G + 1, G + 1 + FLOOR, G - 3);
        let trim = self.r.pick(&[B::BrickW, B::Stucco, B::Concrete]);
        let e = w - 1;
        let m = w / 2;
        let skin = move |s: u8, k: i32, f: i32, h: i32| match s {
            0 if k % 4 == 3 && k != m && !(f == 0 && h == 0) && !(f == 1 && h == 2) => B::Glass,
            1..=3 if k % 5 == 3 && h == 1 && f == 1 && !(s == 1 && k > 14) => B::Glass,
            _ => B::Granite,
        };
        self.storeys(p, (0, 3), (e, d - 1), 2, (B::Tile, trim), &skin);
        // Портик во всю ширину.
        self.solid(p, (0, 0), (e, 2), (G, G), B::Granite);
        for u in (1..w).step_by(4) {
            self.solid(p, (u, 1), (u, 1), (y, y + 6), trim);
        }
        self.solid(p, (0, 0), (e, 2), (y + 7, y + 8), trim);
        self.solid(p, (3, 3), (e - 3, 5), (y + 9, y + 9), B::Granite);
        for u in m - 1..=m + 1 {
            self.door(p, u, y, 3);
        }
        self.solid(p, (1, 4), (e - 1, 10), (y + 3, y + 3), B::Air);
        // За стойкой со стеклом кассиры, у них спуск в хранилище.
        self.solid(p, (1, 8), (e - 1, 8), (y, y), B::WoodD);
        self.solid(p, (1, 8), (e - 1, 8), (y + 1, y + 1), B::Glass);
        self.door(p, 19, y, 8);
        self.solid(p, (1, 11), (e - 1, 11), (y, y + 6), B::Wallpaper);
        for u in [3, 6, 12, 15, 18] {
            self.put(p, u, y2 + 1, 11, B::Glass);
        }
        self.door(p, 10, y, 11);
        let hall = Room::new(Rect::new(1, 4, e - 1, 7), vec![(m, 4), (m - 1, 4), (m + 1, 4), (19, 7)]);
        self.goods(p, y, &hall, &[B::Bench, B::Bench, B::Cabinet, B::Bench], k);
        self.table(p, y, &hall, 2);
        self.goods(p, y, &Room::new(Rect::new(8, 9, e - 1, 10), vec![(10, 10), (19, 9), (8, 9), (8, 10)]), &[B::Cabinet, B::Chair, B::Locker, B::Chair], k);
        // Задняя половина: кабинеты, лестница, чёрный ход.
        self.shaft(p, (16, d - 4), 2, B::Granite);
        for q in [y, y2] {
            self.screen(p, (8, 12), (8, d - 2), q);
            self.door(p, 8, q, 13);
            let left = Room::new(Rect::new(1, 12, 7, d - 2), vec![(7, 13), (4, d - 2)]);
            let right = Room::new(Rect::new(9, 12, 14, d - 2), vec![(9, 13), (10, 12), (14, 12), (14, 13), (12, d - 2)]);
            self.goods(p, q, &left, &[B::Locker, B::Cabinet, B::Shelf], k);
            self.table(p, q, &left, 2);
            self.goods(p, q, &right, &[B::Cabinet, B::Shelf, B::Wardrobe], k);
            self.table(p, q, &right, 2);
        }
        self.entry(p, 4, y, d - 1, 0.7);
        self.fire_stair(p, 12, d, 2);
        // Хранилище: две запертые двери подряд, за ними ряды ячеек.
        self.below(p, (0, 3), (e, d - 1), (B::Concrete, B::Tile));
        self.solid(p, (1, 11), (e - 1, 13), (low, G - 1), B::Metal);
        self.opening(p, (14, 12), (14, 12), low, 2);
        for v in [11, 13] {
            self.solid(p, (14, v), (14, v), (low, low + 1), B::Locked);
        }
        self.upstairs(p, (6, 10), (-1, 0));
        self.solid(p, (4, 9), (6, 9), (y, y), B::Fence);
        let lobby = Room::new(Rect::new(1, 4, e - 1, 9), vec![(7, 9), (14, 9)]);
        self.goods(p, low, &lobby, &[B::Table, B::Chair, B::Cabinet, B::Bench], k);
        for u in 1..e {
            for v in [14, d - 2] {
                if (v == 14 && (u - 14).abs() < 2) || (v != 14 && (u - 16).abs() < 2) {
                    continue;
                }
                if self.r.chance(0.3) { self.loot(p, u, low, v, B::Locker, k) } else { self.put(p, u, low, v, B::Metal) }
                self.put(p, u, low + 1, v, B::Metal);
            }
        }
        self.descend(p, (20, d), (-1, 0));
        self.solid(p, (16, d - 1), (16, d - 1), (low, low + 1), B::Boards);
        self.board(p, Civic::Bank, (m, -1), y + 8, (0, -1));
        2
    }

    /// Автосервис: четыре поста с ямами, на крыше шина в три роста, сбоку контора, перед воротами площадка с машинами.
    pub(crate) fn service(&mut self, p: Pen, (w, d): (i32, i32)) -> i32 {
        let k = Kind::Service;
        let (y, y2) = (G + 1, G + 1 + FLOOR);
        let (wall, trim) = self.r.pick(&[(B::Siding, B::StuccoB), (B::BrickW, B::StuccoR), (B::Concrete, B::StuccoY)]);
        let back = d - 3;
        self.solid(p, (0, 0), (w - 1, 5), (G, G), B::Asphalt);
        self.storeys(p, (0, 6), (20, back), 1, (B::Concrete, trim), &move |s, k, _, h| if s == 1 && k % 4 == 1 && h == 1 { B::Glass } else { wall });
        self.solid(p, (1, 7), (19, 13), (G, G), B::Asphalt);
        for i in 0..4 {
            // Первые ворота всегда настежь, остальные как повезёт.
            let u = 1 + i * 5;
            if i == 0 || self.r.chance(0.55) { self.opening(p, (u, 6), (u + 2, 6), y, 3) } else { self.solid(p, (u, 6), (u + 2, 6), (y, y + 2), B::Metal) }
            // Машина стоит над ямой, в яму сходят сзади.
            if i != 1 && self.r.chance(0.8) {
                let r = p.rect((u + 1, 8), (u + 2, 11));
                self.park(r.x0, r.z0, r.d() > r.w(), false);
            }
            self.solid(p, (u + 1, 8), (u + 1, 13), (G - 2, G - 2), B::Concrete);
            self.solid(p, (u + 1, 8), (u + 1, 13), (G - 1, G), B::Air);
            self.put(p, u + 1, G - 1, 13, B::Stair);
            if i != 0 {
                self.loot(p, u + 1, G - 1, 8, B::Crate, k);
            }
        }
        let shop = Room::new(Rect::new(1, 14, 19, back - 1), vec![(10, back - 1), (2, 14), (7, 14), (12, 14), (17, 14), (19, 14)]);
        self.goods(p, y, &shop, &[B::Locker, B::Shelf, B::Crate, B::Locker, B::Shelf, B::Crate, B::Table], k);
        self.door(p, 10, y, back);
        // Контора в два этажа, со второго выход на крышу постов.
        self.storeys(p, (20, 6), (w - 1, back), 2, (B::Lino, trim), &move |s, k, f, h| if (s == 0 && f == 0 || s == 3 && k < 7) && k % 4 != 0 && h > 0 { B::Glass } else { wall });
        self.shaft(p, (22, back - 3), 2, wall);
        self.door(p, 26, y, 6);
        self.door(p, 20, y, 10);
        self.door(p, 20, y2, 10);
        let desk = Room::new(Rect::new(21, 7, w - 2, 13), vec![(26, 7), (21, 10), (27, 13)]);
        self.goods(p, y, &desk, &[B::Shelf, B::Cabinet, B::Fridge, B::Sofa, B::Bench], k);
        self.table(p, y, &desk, 2);
        self.goods(p, y2, &desk, &[B::Wardrobe, B::Cabinet, B::Locker, B::Sink], k);
        self.bed(p, y2, &desk, false, false);
        self.table(p, y2, &desk, 1);
        // Шина стоит на крыше ребром.
        for a in -4..=4i32 {
            for b in -4..=4i32 {
                let r = a * a + b * b;
                if r <= 18 && (r >= 6 || r <= 1 || a == 0 || b == 0) {
                    self.solid(p, (10 + a, 8), (10 + a, 9), (y2 + 4 + b, y2 + 4 + b), if r >= 6 { B::Burnt } else { B::Metal });
                }
            }
        }
        // Во дворе старые покрышки, у ворот брошенные машины.
        for u in [1, 2, 4, 5, 14, 16] {
            let h = self.r.range(0, 3);
            self.solid(p, (u, d - 1), (u, d - 1), (y, y + h), B::Burnt);
        }
        // Ящик с инструментом взамен аккумулятора, о нём записка.
        let was = std::mem::replace(&mut self.theme, Theme::Master);
        self.loot(p, 7, y, back + 1, B::Crate, k);
        self.theme = was;
        for u in [2, 8, 14] {
            if self.r.chance(0.5) {
                let r = p.rect((u, 2), (u + 3, 3));
                self.park(r.x0, r.z0, r.d() > r.w(), false);
            }
        }
        self.board(p, Civic::Service, (24, 5), y2 + 1, (0, -1));
        2
    }

    /// Баня: предбанник, раздевалка, помывочный зал с бассейном под куполом, парная, в подвале котёл с угольным спуском.
    pub(crate) fn bath(&mut self, p: Pen, (w, d): (i32, i32)) -> i32 {
        let k = Kind::Bath;
        let (y, low) = (G + 1, G - 3);
        let (wall, trim) = self.r.pick(&[(B::Brick, B::BrickW), (B::BrickY, B::Brick), (B::BrickW, B::Brick)]);
        let e = w - 1;
        let back = d - 4;
        self.case(p, (0, 0), (e, back), 5, (wall, trim, B::Tile));
        for u in (2..e).step_by(4) {
            if (u - 12).abs() > 1 {
                self.solid(p, (u, 0), (u, 0), (y + 1, y + 2), B::Glass);
            }
        }
        for v in [7, 9, 12] {
            self.solid(p, (0, v), (0, v), (y + 2, y + 3), B::Glass);
        }
        // Перегородки до потолка.
        for (a, b) in [((1, 5), (e - 1, 5)), ((8, 6), (8, back - 1)), ((18, 6), (18, back - 1)), ((19, 10), (e - 1, 10))] {
            self.solid(p, a, b, (y, y + 4), B::Tile);
        }
        for (u, v) in [(12, 0), (13, 0), (4, 5), (8, 9), (18, 8), (18, 12), (e, 12), (3, back)] {
            self.door(p, u, y, v);
        }
        let lobby = Room::new(Rect::new(1, 1, e - 1, 4), vec![(12, 1), (13, 1), (4, 4)]);
        self.goods(p, y, &lobby, &[B::Bench, B::Cabinet, B::Fridge, B::Bench, B::Shelf], k);
        self.table(p, y, &lobby, 2);
        let locker = Room::new(Rect::new(1, 6, 7, back - 1), vec![(4, 6), (7, 9), (3, back - 1)]);
        self.goods(p, y, &locker, &[B::Wardrobe, B::Bench, B::Wardrobe, B::Bench, B::Cabinet, B::Wardrobe], k);
        // Бассейн посреди зала: вода вровень с полом.
        self.solid(p, (10, 7), (15, 12), (G - 2, G), B::Tile);
        self.solid(p, (11, 8), (14, 11), (G - 1, G), B::Water);
        let wash = Room::new(Rect::new(9, 6, 17, back - 1), vec![(9, 9), (17, 8), (17, 12)]);
        self.goods(p, y, &wash, &[B::Sink, B::Bench, B::Sink, B::Bench, B::Sink, B::Cabinet], k);
        // Парная: полок в две ступени.
        self.solid(p, (19, 6), (e - 1, 9), (G, G), B::Wood);
        self.solid(p, (21, 6), (e - 1, 9), (y, y), B::Wood);
        self.solid(p, (23, 6), (23, 9), (y + 1, y + 1), B::Wood);
        self.put(p, 19, y, 6, B::Stove);
        // Котельная внизу, уголь сыпали со двора.
        self.below(p, (15, 5), (e, back), (B::Concrete, B::Concrete));
        self.upstairs(p, (20, back - 1), (1, 0));
        self.solid(p, (20, 12), (22, 12), (y, y), B::Fence);
        for u in [17, 20] {
            self.solid(p, (u, 7), (u + 1, 8), (low, low + 1), B::Metal);
            self.put(p, u, low, 8, B::Stove);
        }
        let furnace = Room::new(Rect::new(16, 6, e - 1, back - 1), vec![(19, back - 1), (16, back - 1)]);
        self.goods(p, low, &furnace, &[B::Crate, B::Locker, B::Crate, B::Bench], k);
        self.descend(p, (12, back + 1), (1, 0));
        self.door(p, 16, low, back);
        // Купол над бассейном с фонарём, труба котельной.
        let r = 5;
        for a in -r..=r {
            for b in -r..=r {
                for c in 0..=r {
                    let q = a * a + b * b + c * c * 2;
                    if (17..=30).contains(&q) {
                        self.put(p, 12 + a, y + 6 + c, 9 + b, if a == 0 || b == 0 { B::Glass } else { trim });
                    } else if q < 17 && c == 0 {
                        self.put(p, 12 + a, y + 5, 9 + b, B::Air);
                    }
                }
            }
        }
        for h in 0..19 {
            self.ring(p, (20, back + 1), (22, back + 3), (y + h, y + h), if h % 6 > 3 { trim } else { B::Brick });
            self.put(p, 21, y + h, back + 2, B::Burnt);
        }
        self.solid(p, (6, back + 1), (6, back + 1), (y, y + 6), B::Ladder);
        self.board(p, Civic::Bath, (12, -1), y + 4, (0, -1));
        1
    }
}
