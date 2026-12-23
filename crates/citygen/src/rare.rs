//! Здания, которые есть не в каждом городе: музей, цирк, элеватор, бизнес-центр и следственный изолятор.
use crate::city::*;
use crate::civic::*;
use crate::rooms::*;
use world::*;

impl City {
    /// Музей: ротонда с куполом и балконом, по бокам залы, под левым хранилище с выходом во двор.
    pub(crate) fn museum(&mut self, p: Pen, (w, d): (i32, i32)) -> i32 {
        let k = Kind::Museum;
        let (y, low) = (G + 1, G - 3);
        let (wall, trim) = self.r.pick(&[(B::StuccoY, B::BrickW), (B::Stucco, B::BrickW), (B::StuccoR, B::BrickW)]);
        let (e, back, m, mv) = (w - 1, d - 1, w / 2, 10);
        self.case(p, (0, 3), (e, back), 5, (wall, trim, B::Parquet));
        for u in (2..e).step_by(3) {
            if (u - m).abs() > 6 {
                self.solid(p, (u, 3), (u, 3), (y + 1, y + 3), B::Glass);
            }
        }
        // Ротонда: барабан выше крыши, над ним купол.
        for a in -7..=7i32 {
            for b in -7..=7i32 {
                let r = a * a + b * b;
                if r > 42 {
                    continue;
                }
                let skin = r > 30;
                for h in 0..10 {
                    let pane = skin && h > 6 && h < 9 && (a + b) % 3 == 0;
                    self.put(p, m + a, y + h, mv + b, if !skin { B::Air } else if h == 9 || h == 5 { trim } else if pane { B::Glass } else { wall });
                }
                self.put(p, m + a, G, mv + b, B::Granite);
                // Балкон под куполом на высоте крыши.
                if !skin && r > 11 {
                    self.put(p, m + a, y + 5, mv + b, B::Parquet);
                    if r <= 16 {
                        self.put(p, m + a, y + 6, mv + b, B::Fence);
                    }
                }
                for h in 0..=6 {
                    let q = r + h * h;
                    if (30..=46).contains(&q) {
                        self.put(p, m + a, y + 10 + h, mv + b, B::StuccoG);
                    }
                }
            }
        }
        self.solid(p, (m, mv), (m, mv), (y + 16, y + 18), B::Metal);
        for (u, v, du, dv) in [(m - 6, mv, 0, 1), (m + 6, mv, 0, 1), (m, mv + 6, 1, 0), (m, mv - 6, 1, 0)] {
            self.opening(p, (u - du, v - dv), (u + du, v + dv), y, 3);
        }
        self.door(p, m - 6, y + 6, mv);
        self.solid(p, (m + 3, mv - 4), (m + 3, mv - 4), (y, y + 5), B::Ladder);
        // Портик.
        self.solid(p, (m - 6, 0), (m + 6, 2), (G, G), B::Granite);
        for u in (m - 6..=m + 6).step_by(3) {
            self.solid(p, (u, 1), (u, 1), (y, y + 5), trim);
        }
        self.solid(p, (m - 6, 0), (m + 6, 3), (y + 6, y + 7), trim);
        for i in 1..=2 {
            self.solid(p, (m - 6 + i * 2, 0), (m + 6 - i * 2, 3), (y + 7 + i, y + 7 + i), trim);
        }
        self.solid(p, (m - 1, 3), (m + 1, 4), (y, y + 2), B::Air);
        for u in m - 1..=m + 1 {
            self.door(p, u, y, 3);
        }
        // Мамонт в правом зале.
        for u in [24, 27] {
            for v in [8, 10] {
                self.solid(p, (u, v), (u, v), (y, y + 1), B::BrickW);
            }
        }
        self.solid(p, (23, 9), (28, 9), (y + 2, y + 2), B::BrickW);
        for u in [24, 26, 28] {
            self.solid(p, (u, 8), (u, 10), (y + 2, y + 2), B::BrickW);
        }
        self.solid(p, (22, 9), (22, 9), (y + 1, y + 3), B::BrickW);
        for v in [8, 10] {
            self.solid(p, (22, v), (22, v), (y, y), B::BrickW);
        }
        // Витрины: стекло на тумбе.
        for (u, v) in [(3, 6), (6, 6), (3, 10), (6, 10), (25, 5), (25, 14), (28, 14), (m, mv)] {
            self.put(p, u, y, v, B::WoodD);
            self.put(p, u, y + 1, v, if u == m { B::Granite } else { B::Glass });
        }
        // Над лестницей в хранилище и на её верхней ступени мебели нет.
        let left = Room::new(Rect::new(1, 4, 7, back - 1), vec![(7, 10), (4, back - 1), (4, 4), (1, 13), (1, 14), (1, 15), (1, 16)]);
        self.goods(p, y, &left, &[B::Cabinet, B::Shelf, B::Wardrobe, B::Cabinet, B::Bench], k);
        let right = Room::new(Rect::new(23, 4, e - 1, back - 1), vec![(23, 11), (23, 4)]);
        self.goods(p, y, &right, &[B::Shelf, B::Cabinet, B::Bench, B::Shelf], k);
        self.entry(p, e, y, 12, 0.5);
        self.door(p, m, y, back);
        // Хранилище под левым залом.
        self.below(p, (0, 3), (8, back), (B::Concrete, B::Concrete));
        self.upstairs(p, (1, 13), (0, 1));
        self.solid(p, (2, 13), (2, 15), (y, y), B::Fence);
        let store = Room::new(Rect::new(1, 4, 7, back - 1), vec![(1, 12), (7, back - 1), (2, 12)]);
        self.shelves(p, low, store.clone(), k);
        self.goods(p, low, &store, &[B::Crate, B::Crate, B::Wardrobe, B::Crate], k);
        self.descend(p, (11, back + 1), (-1, 0));
        self.entry(p, 7, low, back, 0.4);
        self.solid(p, (27, back + 1), (27, back + 1), (y, y + 6), B::Ladder);
        self.board(p, Civic::Museum, (m, -1), y + 7, (0, -1));
        1
    }

    /// Цирк: круглый зал под шатровой крышей, манеж, трибуны амфитеатром, спереди вестибюль, сзади конюшня.
    pub(crate) fn circus(&mut self, p: Pen, (w, d): (i32, i32)) -> i32 {
        let k = Kind::Circus;
        let y = G + 1;
        let (wall, trim, cloth) = self.r.pick(&[(B::BrickW, B::StuccoR, B::StuccoR), (B::StuccoY, B::StuccoB, B::StuccoB), (B::StuccoB, B::BrickW, B::StuccoR)]);
        let (m, mv, rad) = (w / 2, 19, 14);
        for a in -rad..=rad {
            for b in -rad..=rad {
                let r = ((a * a + b * b) as f32).sqrt();
                if r > rad as f32 + 0.45 {
                    continue;
                }
                let (u, v) = (m + a, mv + b);
                let rim = r > rad as f32 - 0.55;
                // Четыре прохода к манежу на уровне земли.
                let way = a.abs() < 2 || b.abs() < 2;
                self.put(p, u, G, v, if r < 5.5 { B::Sand } else { B::Tile });
                self.solid(p, (u, v), (u, v), (y, y + 14), B::Air);
                let sector = ((math::atan2(b as f32, a as f32) + 3.2) * 2.55) as i32;
                if rim {
                    self.solid(p, (u, v), (u, v), (y, y + 7), if sector % 2 == 0 { wall } else { trim });
                    if sector % 2 == 0 {
                        self.solid(p, (u, v), (u, v), (y + 4, y + 5), B::Glass);
                    }
                } else if (5.5..6.5).contains(&r) && !way {
                    self.put(p, u, y, v, trim);
                } else if r >= 7.5 && !way {
                    let h = ((r - 7.5) / 2.0) as i32;
                    if h > 0 {
                        self.solid(p, (u, v), (u, v), (y, y + h - 1), B::WoodD);
                    }
                    if ((r - 7.5) % 2.0) > 1.0 && (a + b) % 5 != 0 {
                        self.put(p, u, y + h, v, B::Chair);
                    }
                }
                // Шатёр: полосы ткани сходятся к маковке.
                let h = ((rad as f32 + 0.45 - r) * 0.55) as i32;
                self.solid(p, (u, v), (u, v), (y + 8 + (h - 1).max(0), y + 8 + h), if sector % 2 == 0 { B::BrickW } else { cloth });
            }
        }
        self.solid(p, (m - 1, mv - 1), (m + 1, mv + 1), (y + 16, y + 17), trim);
        self.solid(p, (m, mv), (m, mv), (y + 18, y + 20), B::Post);
        // Мостик прожекторов под куполом и скобы к нему из левого прохода.
        self.solid(p, (7, mv), (23, mv), (y + 7, y + 7), B::WoodD);
        self.solid(p, (7, mv), (7, mv), (y, y + 7), B::Ladder);
        self.loot(p, 23, y + 8, mv, B::Crate, k);
        // Вестибюль с кассами и гардеробом.
        self.storeys(p, (7, 0), (23, 6), 1, (B::Tile, trim), &move |s, k, _, h| if s == 0 && k % 4 != 0 && h < 2 { B::Glass } else { wall });
        for u in m - 1..=m + 1 {
            self.door(p, u, y, 0);
        }
        self.opening(p, (m - 1, 5), (m + 1, 7), y, 3);
        let foyer = Room::new(Rect::new(8, 1, 22, 5), vec![(m, 1), (m - 1, 1), (m + 1, 1), (m, 5), (m - 1, 5), (m + 1, 5)]);
        self.goods(p, y, &foyer, &[B::Wardrobe, B::Cabinet, B::Fridge, B::Bench, B::Wardrobe, B::Bench], k);
        // Конюшня и гримёрка за манежем.
        self.storeys(p, (6, mv + rad), (24, d - 1), 1, (B::Concrete, trim), &move |s, k, _, h| if s == 1 && k % 4 == 2 && h == 1 { B::Glass } else { wall });
        self.opening(p, (m - 1, mv + rad - 1), (m + 1, mv + rad), y, 3);
        for u in [10, 20] {
            self.screen(p, (u, mv + rad + 1), (u, d - 2), y);
            self.door(p, u, y, mv + rad + 1);
        }
        for (u0, u1, keep, list) in [
            (7, 9, (9, mv + rad + 1), [B::Crate, B::Shelf]),
            (21, 23, (21, mv + rad + 1), [B::Wardrobe, B::Cabinet]),
        ] {
            self.goods(p, y, &Room::new(Rect::new(u0, mv + rad + 1, u1, d - 2), vec![keep]), &list, k);
        }
        self.opening(p, (12, d - 1), (14, d - 1), y, 3);
        self.goods(p, y, &Room::new(Rect::new(11, mv + rad + 1, 19, d - 2), vec![(m, mv + rad + 1), (12, d - 2), (13, d - 2), (14, d - 2), (11, mv + rad + 1), (19, mv + rad + 1)]), &[B::Crate, B::Crate], k);
        // Боковой выход и лестница на шатёр.
        self.opening(p, (w - 2, mv), (w - 2, mv), y, 2);
        self.door(p, w - 1, y, mv);
        self.solid(p, (w, mv + 3), (w, mv + 3), (y, y + 8), B::Ladder);
        self.solid(p, (w - 1, mv + 3), (w - 1, mv + 3), (y, y + 7), wall);
        self.board(p, Civic::Circus, (m, -1), y + 4, (0, -1));
        1
    }

    /// Элеватор: шесть силосов под общей плитой, рабочая башня с лестницей, наверху галерея с транспортёром. Угловой силос пробит.
    pub(crate) fn elevator(&mut self, p: Pen, (w, d): (i32, i32)) -> i32 {
        let k = Kind::Grain;
        let y = G + 1;
        let (floors, up) = (7, y + 6 * FLOOR);
        let (wall, trim) = self.r.pick(&[(B::Concrete, B::BrickW), (B::Panel, B::Concrete), (B::PanelB, B::Concrete)]);
        self.solid(p, (0, 0), (w - 1, d - 1), (G, G), B::Concrete);
        for (i, (cu, cv)) in [(4, 4), (11, 4), (18, 4), (4, 11), (11, 11), (18, 11)].into_iter().enumerate() {
            for a in -3..=3i32 {
                for b in -3..=3i32 {
                    let r = a * a + b * b;
                    if r > 13 {
                        continue;
                    }
                    let skin = r > 7;
                    self.solid(p, (cu + a, cv + b), (cu + a, cv + b), (y, up - 2), if skin { wall } else { B::Sand });
                    if skin {
                        for q in (y + 5..up - 2).step_by(6) {
                            self.put(p, cu + a, q, cv + b, trim);
                        }
                    }
                    // В пробитом силосе зерно осело горкой к дальней стенке.
                    if i == 0 && !skin {
                        self.solid(p, (cu + a, cv + b), (cu + a, cv + b), (y + (b + 1).max(0), up - 2), B::Air);
                    }
                }
            }
        }
        // Просветы между силосами залиты бетоном, чтобы между ними не было глухих колодцев.
        for u in [7, 8, 14, 15] {
            self.solid(p, (u, 6), (u, 9), (y, up - 2), wall);
        }
        self.opening(p, (3, 1), (5, 1), y, 3);
        self.opening(p, (3, 2), (5, 2), y, 3);
        for (u, v) in [(2, 0), (6, 0), (6, 1)] {
            self.put(p, u, y, v, wall);
        }
        self.loot(p, 3, y + 1, 5, B::Crate, k);
        self.solid(p, (1, 1), (22, 14), (up - 1, up - 1), B::Concrete);
        self.ring(p, (1, 1), (22, 14), (up, up), trim);
        // Рабочая башня.
        self.storeys(p, (23, 2), (w - 1, 13), floors, (B::Concrete, trim), &move |s, k, f, h| if s != 1 && k % 3 == 2 && h == 1 && (f > 0 || s == 3) { B::Glass } else { wall });
        self.shaft(p, (24, 10), floors, wall);
        for f in 0..floors {
            let y = G + 1 + f * FLOOR;
            // Нория: труба через все этажи.
            self.solid(p, (25, 5), (25, 5), (y, y + 3), B::Metal);
            let rm = Room::new(Rect::new(24, 3, 29, 8), vec![(29, 8), (27, 3), (24, 6), (24, 7)]);
            let list: &[B] = match f {
                0 => &[B::Crate, B::Crate, B::Shelf, B::Bench],
                1 => &[B::Table, B::Chair, B::Cabinet, B::Locker],
                _ => &[B::Crate, B::Crate],
            };
            self.goods(p, y, &rm, list, k);
        }
        self.door(p, 27, y, 2);
        self.entry(p, w - 1, y, 6, 0.4);
        // Галерея над силосами.
        self.solid(p, (1, 5), (22, 10), (up, up + 2), B::Air);
        for v in [5, 10] {
            for u in 1..=22 {
                self.solid(p, (u, v), (u, v), (up, up + 2), if u % 3 == 0 { trim } else { B::Metal });
                if u % 3 != 0 {
                    self.put(p, u, up + 1, v, B::Glass);
                }
            }
        }
        self.solid(p, (1, 5), (1, 10), (up, up + 2), B::Metal);
        self.solid(p, (1, 5), (22, 10), (up + 3, up + 3), B::Metal);
        self.door(p, 23, up, 7);
        self.door(p, 12, up, 5);
        self.door(p, 12, up, 10);
        self.solid(p, (3, 8), (20, 8), (up, up), B::Metal);
        self.opening(p, (12, 8), (12, 8), up, 1);
        for (u, v) in [(4, 6), (17, 9), (8, 9)] {
            self.loot(p, u, up, v, B::Crate, k);
        }
        // Скобы по глухой стенке силоса.
        self.solid(p, (11, d - 1), (11, d - 1), (y, up), B::Ladder);
        self.put(p, 11, up, d - 2, B::Air);
        self.board(p, Civic::Grain, (26, 1), y + 4 * FLOOR + 3, (0, -1));
        floors
    }

    /// Бизнес-центр: стеклянная башня. Лестница и шахта лифта со скобами в ядре, на этажах столы, на крыше посадочная площадка.
    pub(crate) fn tower(&mut self, p: Pen, (w, d): (i32, i32)) -> i32 {
        let k = Kind::Office;
        let floors = self.r.range(12, 14);
        let (e, back) = (w - 1, d - 1);
        let (rib, band) = self.r.pick(&[(B::Metal, B::StuccoB), (B::Concrete, B::PanelB), (B::BrickW, B::Clinker)]);
        let skin = move |s: u8, k: i32, _: i32, _: i32| {
            let last = if s < 2 { w - 1 } else { d - 1 };
            if k % 7 == 0 || k == last || s == 1 && (7..=18).contains(&k) { rib } else { B::Glass }
        };
        self.storeys(p, (0, 0), (e, back), floors, (B::Lino, band), &skin);
        self.shaft(p, (8, back - 3), floors, rib);
        // Лифт: две клетки глубиной во всю башню, у стены скобы.
        self.solid(p, (15, 14), (18, back - 1), (G + 1, G + floors * FLOOR), B::Concrete);
        self.solid(p, (16, 15), (17, 16), (G + 1, G + floors * FLOOR - 1), B::Air);
        self.solid(p, (16, 15), (16, 15), (G + 1, G + floors * FLOOR - 1), B::Ladder);
        self.solid(p, (17, 15), (17, 16), (G + 10 * FLOOR, G + 10 * FLOOR + 2), B::Metal);
        for f in 0..floors {
            let y = G + 1 + f * FLOOR;
            self.door(p, 16, y, 14);
            self.screen(p, (1, 13), (6, 13), y);
            self.door(p, 5, y, 13);
            // Кухня и туалет за лестницей, выход на пожарную лестницу там же.
            let nook = Room::new(Rect::new(1, 14, 6, back - 1), vec![(5, 14), (3, back - 1)]);
            self.goods(p, y, &nook, &[B::Sink, B::Toilet], k);
            if f % 3 == 0 {
                self.wallside(p, y, &nook, B::Fridge, k);
            }
            let keep = vec![(13, 12), (5, 12), (16, 12), (16, 13), (10, 1), (11, 1), (19, 13), (13, 11)];
            if f == 0 {
                let hall = Room::new(Rect::new(1, 1, e - 1, 12), keep);
                self.solid(p, (7, 8), (14, 8), (y, y), B::Granite);
                self.goods(p, y, &hall, &[B::Sofa, B::Bench, B::Cabinet, B::Bench, B::Locker], k);
            } else if f % 4 == 2 {
                // Кабинеты начальства: перегородка пополам.
                self.screen(p, (10, 1), (10, 12), y);
                self.opening(p, (10, 9), (10, 10), y, 2);
                for (u0, u1, at) in [(1, 9, (9, 9)), (11, e - 1, (11, 9))] {
                    let rm = Room::new(Rect::new(u0, 1, u1, 12), vec![at, (5, 12), (13, 12), (16, 12)]);
                    self.table(p, y, &rm, 3);
                    self.goods(p, y, &rm, &[B::Cabinet, B::Sofa], k);
                }
            } else {
                // Общий зал: столы рядами.
                for v in [3, 6, 9] {
                    for u in (3..e - 2).step_by(4) {
                        if self.r.chance(0.8) {
                            self.put(p, u, y, v, B::Table);
                            self.put(p, u, y, v + 1, B::Chair);
                            if self.r.chance(0.4) {
                                self.put(p, u + 1, y, v, B::Tv);
                            }
                        }
                    }
                }
                let hall = Room::new(Rect::new(1, 1, e - 1, 12), keep);
                self.goods(p, y, &hall, &[B::Cabinet, B::Bench], k);
                if self.r.chance(0.5) {
                    self.wallside(p, y, &hall, B::Locker, k);
                }
            }
        }
        for u in [10, 11] {
            self.door(p, u, G + 1, 0);
        }
        self.door(p, e, G + 1, 10);
        self.solid(p, (8, -1), (13, -1), (G + 4, G + 4), rib);
        self.fire_stair(p, 3, d, floors);
        // Площадка для вертолёта: круг и буква.
        let top = G + floors * FLOOR;
        for a in -5..=5i32 {
            for b in -5..=5i32 {
                let r = a * a + b * b;
                let letter = b.abs() <= 2 && (a.abs() == 2 || b == 0 && a.abs() < 2);
                if r <= 30 {
                    self.put(p, 10 + a, top, 6 + b, if r >= 21 || letter { B::Mark } else { B::Asphalt });
                }
            }
        }
        self.board(p, Civic::Office, (10, -1), G + 2 * FLOOR, (0, -1));
        floors
    }

    /// Следственный изолятор: глухая стена с вышками, проходная, корпус с камерами в два яруса вокруг пустой середины, подкоп за стену.
    pub(crate) fn jail(&mut self, p: Pen, (w, d): (i32, i32)) -> i32 {
        let k = Kind::Jail;
        let (y, y2, low) = (G + 1, G + 1 + FLOOR, G - 3);
        let (e, back) = (w - 1, d - 1);
        let wall = self.r.pick(&[B::Brick, B::BrickY, B::Panel]);
        self.solid(p, (0, 0), (e, back), (G, G), B::Concrete);
        self.ring(p, (0, 0), (e, back), (y, y + 4), B::Concrete);
        self.ring(p, (0, 0), (e, back), (y + 5, y + 5), B::Fence);
        // Ворота: одна створка настежь. Рядом проходная.
        self.opening(p, (14, 0), (15, 0), y, 4);
        self.solid(p, (16, 0), (17, 0), (y, y + 3), B::Metal);
        self.storeys(p, (18, 0), (27, 7), 1, (B::Lino, B::BrickW), &move |s, k, _, h| if s != 0 && k % 3 == 2 && h == 1 { B::Glass } else { wall });
        self.solid(p, (14, 0), (27, 0), (y + 4, y + 5), B::BrickW);
        self.entry(p, 20, y, 0, 0.5);
        self.door(p, 24, y, 7);
        self.screen(p, (22, 1), (22, 6), y);
        self.door(p, 22, y, 3);
        self.goods(p, y, &Room::new(Rect::new(19, 1, 21, 6), vec![(20, 1), (21, 3)]), &[B::Bench, B::Cabinet], k);
        let duty = Room::new(Rect::new(23, 1, 26, 6), vec![(23, 3), (24, 6)]);
        self.goods(p, y, &duty, &[B::Locker, B::Cabinet, B::MedBox], k);
        self.table(p, y, &duty, 1);
        // Пролом в боковой стене.
        self.opening(p, (0, 19), (0, 20), y, 3);
        self.put(p, 0, y, 21, B::Air);
        self.put(p, 0, y + 1, 21, B::Air);
        // Вышки в двух углах.
        for (u, v) in [(1, 1), (e - 4, back - 4)] {
            self.solid(p, (u, v), (u + 3, v + 3), (y + 6, y + 6), B::WoodD);
            self.ring(p, (u, v), (u + 3, v + 3), (y + 7, y + 7), B::WoodD);
            self.solid(p, (u, v), (u + 3, v + 3), (y + 10, y + 10), B::RoofR);
            for (a, b) in [(0, 0), (3, 0), (0, 3), (3, 3)] {
                self.solid(p, (u + a, v + b), (u + a, v + b), (y, y + 9), B::WoodD);
            }
            self.solid(p, (u + 1, v + 1), (u + 1, v + 1), (y, y + 6), B::Ladder);
            self.loot(p, u + 2, y + 7, v + 2, B::Crate, k);
        }
        // Корпус: камеры вдоль длинных стен, посередине колодец с галереями.
        let (u0, u1, v0, v1) = (6, 30, 11, 27);
        self.storeys(p, (u0, v0), (u1, v1), 2, (B::Concrete, B::BrickW), &move |s, k, _, h| if s < 2 && k % 4 == 2 && h == 2 { B::Fence } else { wall });
        self.solid(p, (u0 + 4, v0 + 7), (u1 - 4, v0 + 9), (y + 3, y + 3), B::Air);
        self.ring(p, (u0 + 3, v0 + 6), (u1 - 3, v0 + 10), (y2, y2), B::Fence);
        self.shaft(p, (23, 24), 2, wall);
        for f in 0..2 {
            let y = G + 1 + f * FLOOR;
            for (row, door, deep, us) in [(0, 15, 12, [7, 11, 15, 19, 23, 27].as_slice()), (1, 23, 26, [7, 11, 15, 19].as_slice())] {
                self.solid(p, (u0 + 1, door), (if row == 0 { u1 - 1 } else { 22 }, door), (y, y + 2), wall);
                let near = if row == 0 { 1 } else { -1 };
                for &u in us {
                    self.solid(p, (u + 3, door - near), (u + 3, deep), (y, y + 2), wall);
                    // Второй этаж открыть не успели.
                    let lock = if f == 0 { 0.15 } else { 0.7 };
                    self.entry(p, u + 1, y, door, lock);
                    let dug = f == 0 && row == 1 && u == 7;
                    if !dug {
                        self.solid(p, (u, deep), (u, deep + near), (y, y), B::Bed);
                    }
                    self.put(p, u + 2, y, deep, B::Toilet);
                    if self.r.chance(0.55) {
                        self.loot(p, u + 2, y, door - near, B::Cabinet, k);
                    }
                }
            }
        }
        // Вход в корпус, хозяйственная дверь, пожарная лестница.
        self.solid(p, (14, 12), (14, 14), (y, y + 2), wall);
        for (u, v) in [(u0, 19), (u1, 19)] {
            self.door(p, u, y, v);
        }
        self.goods(p, y, &Room::new(Rect::new(u0 + 1, 16, u1 - 1, 22), vec![(7, 19), (29, 19), (28, 22), (8, 16), (12, 16), (16, 16), (20, 16), (24, 16), (28, 16), (8, 22), (12, 22), (16, 22), (20, 22)]), &[B::Table, B::Bench, B::Locker], k);
        self.solid(p, (u1 + 1, 17), (u1 + 1, 17), (y, y2 + FLOOR), B::Ladder);
        self.door(p, u1, y2, 17);
        self.put(p, u1, y2 + FLOOR, 17, B::Air);
        // Лаз из первой камеры дальнего ряда: под корпусом и стеной наружу.
        self.solid(p, (6, 25), (8, back + 3), (G - 4, G - 1), B::Dirt);
        self.solid(p, (7, 26), (7, back + 2), (low, low + 1), B::Air);
        self.solid(p, (7, 26), (7, 26), (low, G), B::Ladder);
        self.descend(p, (12, back + 2), (-1, 0));
        self.loot(p, 7, low, 27, B::Crate, k);
        self.solid(p, (8, 27), (8, 28), (low, low + 1), B::Air);
        self.solid(p, (6, 26), (6, 26), (y, y + 2), wall);
        self.board(p, Civic::Jail, (20, -1), y + 5, (0, -1));
        2
    }
}
