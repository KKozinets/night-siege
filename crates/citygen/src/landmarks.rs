//! Большие приметные места: стадион, бассейн, луна-парк, пожарная часть, паркинг, театр, телевышка, автовокзал.
//! Каждое строится один-два раза на город, у каждого свой силуэт и свой повод зайти.
use crate::autos::*;
use crate::city::*;
use crate::houses::*;
use crate::rooms::*;
use lang::base;
use world::*;

impl City {
    /// Закрашивает землю участка.
    fn floor_of(&mut self, p: Pen, a: (i32, i32), b: (i32, i32), with: B) {
        for u in a.0..=b.0 {
            for v in a.1..=b.1 {
                self.put(p, u, G, v, with);
            }
        }
    }
    /// Столб из одинаковых блоков.
    fn pole(&mut self, p: Pen, (u, v): (i32, i32), y0: i32, y1: i32, b: B) {
        for y in y0..=y1 {
            self.put(p, u, y, v, b);
        }
    }
    /// Коробка со стенами и плоской крышей: h — высота внутри. Отделка: стена, карниз, пол.
    pub(crate) fn case(&mut self, p: Pen, a: (i32, i32), b: (i32, i32), h: i32, (wall, trim, floor): (B, B, B)) {
        for u in a.0..=b.0 {
            for v in a.1..=b.1 {
                let edge = u == a.0 || u == b.0 || v == a.1 || v == b.1;
                self.put(p, u, G, v, floor);
                for y in 1..=h {
                    self.put(p, u, G + y, v, if !edge { B::Air } else if y == h { trim } else { wall });
                }
                self.put(p, u, G + h + 1, v, if edge { trim } else { B::Roof });
            }
        }
    }

    /// Стадион: поле с разметкой, дорожка, трибуны по длинным сторонам, мачты с прожекторами.
    pub(crate) fn stadium(&mut self, p: Pen, lot: Rect, face: u8, (w, d): (i32, i32)) {
        self.build(lot);
        let y = G + 1;
        let (mu, mv) = (w / 2, d / 2);
        // Ворота посередине поля: от штанги до штанги.
        let goal = ((d - 1) / 2 - 2, d / 2 + 2);
        for u in 0..w {
            for v in 0..d {
                let gate = (u == 0 || u == w - 1) && (v - mv).abs() < 2 || (v == 0 || v == d - 1) && (u - mu).abs() < 2;
                let rim = u == 0 || u == w - 1 || v == 0 || v == d - 1;
                let field = (9..w - 9).contains(&u) && (10..d - 10).contains(&v);
                let track = (6..w - 6).contains(&u) && (7..d - 7).contains(&v);
                // Кромка поля, середина, штрафные и круг в центре.
                let side = (u - 9).min(w - 10 - u);
                let area = side <= 5 && (goal.0 - 1..=goal.1 + 1).contains(&v) && (side == 5 || v == goal.0 - 1 || v == goal.1 + 1);
                let (a, b, r) = ((u - mu).abs(), (2 * v - goal.0 - goal.1).abs(), 7 - d % 2);
                let round = b == r && a <= 1 || b == r - 2 && a == 2 || b <= r - 4 && a == 3;
                let line = field && (side == 0 || v == 10 || v == d - 11 || u == mu || area || round);
                self.put(p, u, G, v, if line { B::Chalk } else if field { B::Grass } else if track { B::StuccoR } else { B::Paver });
                if rim && !gate {
                    self.put(p, u, y, v, B::Fence);
                    self.put(p, u, y + 1, v, B::Fence);
                }
            }
        }
        // Трибуны: ряд за рядом выше, посередине проход на поле.
        for far in [false, true] {
            for i in 0..4 {
                let v = if far { d - 6 + i } else { 5 - i };
                for u in 5..w - 5 {
                    if (u - mu).abs() < 2 {
                        continue;
                    }
                    for h in 0..i {
                        self.put(p, u, y + h, v, B::Concrete);
                    }
                    if u % 7 != 0 && self.r.chance(0.9) {
                        self.put(p, u, y + i, v, B::Bench);
                    }
                }
            }
        }
        for (u, s) in [(9, 1), (w - 10, -1)] {
            // Ворота.
            for v in [goal.0, goal.1] {
                self.pole(p, (u, v), y, y + 2, B::Post);
            }
            for v in goal.0..=goal.1 {
                self.put(p, u, y + 2, v, B::Post);
                (y..y + 2).for_each(|y| self.put(p, u - s, y, v, B::Fence));
            }
        }
        for (u, v) in [(3, 3), (w - 4, 3), (3, d - 4), (w - 4, d - 4)] {
            self.pole(p, (u, v), y, y + 12, B::Metal);
            for a in -1..=1 {
                self.put(p, u + a, y + 13, v, B::Metal);
                self.put(p, u + a, y + 14, v, B::Lamp);
            }
        }
        // Раздевалка у ворот.
        let hut = p.rect((1, mv + 3), (5, mv + 6));
        self.shed(hut, face, B::BrickW, Kind::School);
        self.sign(lot, face, Kind::Yard, 1, base!("place.stadium"));
    }

    /// Бассейн: зал с чашей и вышкой, раздевалки за вестибюлем.
    pub(crate) fn pool(&mut self, p: Pen, lot: Rect, face: u8, (w, d): (i32, i32)) {
        self.build(lot);
        let y = G + 1;
        let (wall, trim) = self.r.pick(&[(B::StuccoB, B::BrickW), (B::PanelT, B::StuccoB), (B::BrickW, B::StuccoB)]);
        self.case(p, (0, 0), (w - 1, d - 1), 7, (wall, trim, B::Tile));
        for v in 7..d - 1 {
            for u in [0, w - 1] {
                if v % 4 != 0 {
                    (2..6).for_each(|h| self.put(p, u, G + h, v, B::Glass));
                }
            }
        }
        for u in 1..w - 1 {
            if u % 5 != 0 {
                (2..5).for_each(|h| self.put(p, u, G + h, 0, B::Glass));
            }
            // Световые фонари в кровле.
            if u % 6 < 2 {
                (9..d - 3).for_each(|v| self.put(p, u, G + 8, v, B::Glass));
            }
        }
        // Вестибюль и две раздевалки в ряд.
        let (a, b) = (w / 3, w - 1 - w / 3);
        for h in 0..7 {
            for u in 1..w - 1 {
                self.put(p, u, y + h, 6, if h < 6 { B::Wallpaper } else { trim });
            }
            for v in 1..6 {
                self.put(p, a, y + h, v, B::Wallpaper);
                self.put(p, b, y + h, v, B::Wallpaper);
            }
        }
        let m = (a + b) / 2;
        self.door(p, m, y, 0);
        self.door(p, a, y, 3);
        self.door(p, b, y, 3);
        self.door(p, 2, y, 6);
        self.door(p, w - 3, y, 6);
        for (r, keep) in [(Rect::new(1, 1, a - 1, 5), vec![(a - 1, 3), (2, 5)]), (Rect::new(b + 1, 1, w - 2, 5), vec![(b + 1, 3), (w - 3, 5)])] {
            let rm = Room::new(r, keep);
            for what in [B::Locker, B::Wardrobe, B::Bench, B::Sink, B::Bench, B::Wardrobe] {
                self.wallside(p, y, &rm, what, Kind::School);
            }
        }
        let hall = Room::new(Rect::new(a + 1, 1, b - 1, 5), vec![(m, 1), (a + 1, 3), (b - 1, 3)]);
        for what in [B::Bench, B::Cabinet, B::MedBox] {
            self.wallside(p, y, &hall, what, Kind::Hospital);
        }
        // Чаша: вода стоит вровень с бортом.
        let (u0, u1, v0, v1) = (4, w - 5, 9, d - 4);
        for u in u0 - 1..=u1 + 1 {
            for v in v0 - 1..=v1 + 1 {
                let edge = u < u0 || u > u1 || v < v0 || v > v1;
                for h in G - 2..=G {
                    self.put(p, u, h, v, if edge || h == G - 2 { B::Tile } else { B::Water });
                }
            }
        }
        // Вышка у торца.
        let vm = (v0 + v1) / 2;
        for h in 0..3 {
            self.put(p, w - 3, y + h, vm, B::Concrete);
            self.put(p, w - 3, y + h, vm + 1, B::Ladder);
        }
        for u in u1 - 1..=w - 3 {
            self.put(p, u, y + 3, vm, B::Concrete);
        }
        for v in [9, 11, d - 3] {
            self.put(p, 1, y, v, B::Bench);
        }
        self.sign(lot, face, Kind::School, 1, base!("place.pool"));
    }

    /// Луна-парк: колесо обозрения, карусель, тир и киоски за оградой.
    pub(crate) fn fair(&mut self, p: Pen, lot: Rect, face: u8, (w, d): (i32, i32)) {
        self.build(lot);
        let y = G + 1;
        for u in 0..w {
            for v in 0..d {
                let walk = (u - w / 2).abs() < 2 || (v - d / 2).abs() < 2;
                self.put(p, u, G, v, if walk { B::Paver } else if (u * 5 + v * 3) % 13 == 0 { B::Dirt } else { B::Gravel });
                if (u == 0 || u == w - 1 || v == 0 || v == d - 1) && !walk {
                    self.put(p, u, y, v, B::Fence);
                }
            }
        }
        // Арка входа.
        for u in [w / 2 - 3, w / 2 + 3] {
            self.pole(p, (u, 0), y, y + 4, B::StuccoR);
        }
        for u in w / 2 - 3..=w / 2 + 3 {
            self.put(p, u, y + 5, 0, if u % 2 == 0 { B::StuccoY } else { B::StuccoR });
        }
        self.wheel(p, 12, d - 7);
        self.carousel(p, w - 8, d - 7);
        // Тир и киоски вдоль ограды.
        let range = p.rect((2, 2), (8, 6));
        self.shed(range, face ^ 1, B::StuccoB, Kind::Police);
        for u in [w - 7, w - 13] {
            if u > w / 2 + 3 {
                let r = p.rect((u, 2), (u + 3, 5));
                self.kiosk(r, face ^ 1);
            }
        }
        for u in [w / 2 - 3, w / 2 + 3] {
            for v in [8, d / 2 + 4] {
                if self.look(p, u, y, v) == B::Air {
                    self.put(p, u, y, v, B::Bench);
                }
            }
        }
        self.sign(lot, face, Kind::Yard, 1, base!("place.funfair"));
    }

    /// Колесо обозрения вдоль фасада: нижняя кабина у земли.
    fn wheel(&mut self, p: Pen, cu: i32, cv: i32) {
        let (y, r) = (G + 1, 9);
        let cy = y + r + 1;
        for k in 0..96 {
            let (s, c) = math::sin_cos(k as f32 * std::f32::consts::TAU / 96.0);
            self.put(p, cu + (c * r as f32).round() as i32, cy + (s * r as f32).round() as i32, cv, B::Metal);
        }
        let paint = [B::StuccoR, B::StuccoY, B::StuccoB, B::StuccoG];
        for k in 0..8 {
            let (s, c) = math::sin_cos((k as f32 - 2.0) * std::f32::consts::FRAC_PI_4);
            for j in 1..r {
                self.put(p, cu + (c * j as f32).round() as i32, cy + (s * j as f32).round() as i32, cv, B::Fence);
            }
            let (u, h) = (cu + (c * r as f32).round() as i32, cy + (s * r as f32).round() as i32);
            for a in -1..=1 {
                for q in [cv - 1, cv + 1] {
                    if h - 1 > G {
                        self.put(p, u + a, h - 1, q, paint[k % 4]);
                    }
                    self.put(p, u + a, h + 1, q, paint[k % 4]);
                }
            }
        }
        for q in [cv - 2, cv + 2] {
            for i in 0..=cy - y {
                let lean = (cy - y - i) / 3;
                for u in [cu - lean, cu + lean] {
                    self.put(p, u, y + i, q, B::Metal);
                }
            }
        }
        for q in cv - 2..=cv + 2 {
            self.put(p, cu, cy, q, B::Metal);
        }
    }

    fn carousel(&mut self, p: Pen, cu: i32, cv: i32) {
        let y = G + 1;
        for a in -5..=5i32 {
            for b in -5..=5i32 {
                let r2 = a * a + b * b;
                if r2 <= 24 {
                    self.put(p, cu + a, G, cv + b, B::WoodD);
                }
                for (h, lim) in [(4, 24), (5, 11), (6, 3)] {
                    if r2 <= lim {
                        self.put(p, cu + a, y + h, cv + b, if (a + b) & 1 == 0 { B::StuccoR } else { B::StuccoY });
                    }
                }
            }
        }
        self.pole(p, (cu, cv), y, y + 4, B::Log);
        for (a, b) in [(3, 0), (-3, 0), (0, 3), (0, -3)] {
            self.pole(p, (cu + a, cv + b), y, y + 3, B::Post);
        }
        for (a, b) in [(2, 2), (-2, 2), (2, -2), (-2, -2)] {
            self.put(p, cu + a, y, cv + b, B::Chair);
        }
    }

    /// Киоск четыре на четыре: face — куда смотрит витрина.
    pub(crate) fn kiosk(&mut self, r: Rect, face: u8) {
        self.build(r);
        let p = Pen::new(r, face);
        let (w, deep) = if face < 2 { (r.w(), r.d()) } else { (r.d(), r.w()) };
        let wall = self.r.pick(&[B::Metal, B::StuccoB, B::StuccoR, B::StuccoG, B::StuccoY]);
        for u in 0..w {
            for v in 0..deep {
                let edge = u == 0 || u == w - 1 || v == 0 || v == deep - 1;
                self.put(p, u, G, v, B::Concrete);
                self.put(p, u, G + 4, v, B::Roof);
                for h in 1..4 {
                    let pane = v == 0 && (1..w - 1).contains(&u) && h > 1;
                    self.put(p, u, G + h, v, if pane { B::Glass } else if edge { wall } else { B::Air });
                }
            }
        }
        self.door(p, 1, G + 1, deep - 1);
        self.loot(p, 2, G + 1, 1, B::Shelf, Kind::Shop);
        self.put(p, 2, G + 2, 1, B::Shelf);
    }

    /// Пожарная часть: гараж на три выезда, каланча со скобами, наверху площадка на весь район.
    pub(crate) fn fire_house(&mut self, p: Pen, lot: Rect, face: u8, (w, d): (i32, i32)) {
        self.build(lot);
        let y = G + 1;
        let (wall, trim) = self.r.pick(&[(B::Brick, B::BrickW), (B::Clinker, B::BrickW), (B::StuccoY, B::BrickW)]);
        let e = w - 7;
        self.case(p, (0, 0), (e, d - 1), 5, (wall, trim, B::Concrete));
        for k in 0..3 {
            // Ворота: одни распахнуты, другие опущены.
            let u = 2 + k * (e - 1) / 3;
            let open = k == 0 || self.r.chance(0.5);
            for a in 0..3 {
                for h in 0..3 {
                    self.put(p, u + a, y + h, 0, if open { B::Air } else { B::Metal });
                }
            }
        }
        let bay = Room::new(Rect::new(1, 1, e - 1, d - 2), vec![(3, 1), (e - 1, 3)]);
        for b in [B::Locker, B::Shelf, B::Crate, B::Shelf, B::Crate, B::Bench] {
            self.wallside(p, y, &bay, b, Kind::Garage);
        }
        // Дежурка сбоку, за ней каланча.
        self.case(p, (e, 0), (w - 1, 7), 3, (wall, trim, B::Lino));
        self.door(p, e, y, 3);
        self.door(p, e + 3, y, 0);
        for v in [2, 5] {
            self.put(p, w - 1, y + 1, v, B::Glass);
        }
        let duty = Room::new(Rect::new(e + 1, 1, w - 2, 6), vec![(e + 1, 3), (e + 3, 1), (e + 3, 6)]);
        self.bed(p, y, &duty, false, false);
        for b in [B::MedBox, B::Cabinet, B::Chair] {
            self.wallside(p, y, &duty, b, Kind::Hospital);
        }
        let h = self.r.range(15, 21);
        let (a, v0) = (e + 1, 7);
        for u in a..=a + 4 {
            for v in v0..=v0 + 4 {
                let edge = u == a || u == a + 4 || v == v0 || v == v0 + 4;
                self.put(p, u, G, v, B::Concrete);
                for k in 0..h {
                    let slit = k % 5 == 3 && (u == a + 2 || v == v0 + 2);
                    self.put(p, u, y + k, v, if !edge { B::Air } else if slit { B::Glass } else if k % 5 == 0 { trim } else { wall });
                }
                self.put(p, u, y + h, v, trim);
                // Площадка под навесом на столбах.
                let post = (u == a || u == a + 4) && (v == v0 || v == v0 + 4);
                for k in 1..4 {
                    self.put(p, u, y + h + k, v, if post { trim } else if edge && k == 1 { B::Fence } else { B::Air });
                }
                self.put(p, u, y + h + 4, v, B::RoofR);
            }
        }
        self.door(p, e + 3, y, 7);
        for k in 0..=h {
            self.put(p, a + 1, y + k, v0 + 3, B::Ladder);
        }
        self.loot(p, a + 3, y + h + 1, v0 + 3, B::Crate, Kind::Police);
        self.sign(lot, face, Kind::Garage, 1, base!("place.fire_station"));
    }

    /// Паркинг: открытые этажи на столбах, широкие подъёмы с двух сторон, на этажах брошенные машины.
    pub(crate) fn parking(&mut self, p: Pen, lot: Rect, face: u8, (w, d): (i32, i32)) {
        self.build(lot);
        let floors = self.r.range(3, 6);
        let trim = self.r.pick(&[B::StuccoY, B::StuccoB, B::Concrete, B::StuccoR]);
        for f in 0..=floors {
            let y = G + 1 + f * FLOOR;
            for u in 0..w {
                for v in 0..d {
                    let edge = u == 0 || u == w - 1 || v == 0 || v == d - 1;
                    let post = (u == 0 || u == w - 1 || u % 6 == 0) && (v == 0 || v == d - 1 || v == d / 2);
                    let line = (6..w - 5).contains(&u) && u % 3 == 2 && (v < 6 || v > d - 7);
                    self.put(p, u, y - 1, v, if edge && f > 0 { trim } else if line { B::Mark } else { B::Asphalt });
                    if f < floors && post {
                        self.pole(p, (u, v), y, y + 2, B::Concrete);
                    } else if edge && f > 0 {
                        self.put(p, u, y, v, B::Concrete);
                    }
                }
            }
        }
        for f in 0..floors {
            let y = G + 1 + f * FLOOR;
            for i in 0..3 {
                let (u, v, dv) = if f % 2 == 0 { (1 + i, d / 2 - 4, 1) } else { (w - 4 + i, d / 2 + 4, -1) };
                self.flight(p, y, (u, v), (0, dv));
            }
        }
        for f in 0..=floors {
            let g = G + f * FLOOR;
            for u in (6..w - 7).step_by(3) {
                for v in [1, d - 5] {
                    if self.r.chance(0.28) {
                        let r = p.rect((u, v), (u + 1, v + 3));
                        self.park_at(r.x0, g, r.z0, r.d() > r.w());
                    }
                }
            }
        }
        self.sign(lot, face, Kind::Garage, floors, base!("place.parking"));
    }

    /// Театр: портик с фронтоном, фойе, зал с балконом и сцена.
    pub(crate) fn theatre(&mut self, p: Pen, lot: Rect, face: u8, (w, d): (i32, i32)) {
        self.build(lot);
        let y = G + 1;
        let (wall, trim) = self.r.pick(&[(B::StuccoY, B::BrickW), (B::Stucco, B::BrickW), (B::StuccoR, B::BrickW), (B::StuccoG, B::BrickW)]);
        let h = 9;
        self.floor_of(p, (0, 0), (w - 1, 3), B::Granite);
        for u in 0..w {
            for v in 4..d {
                let side = u == 0 || u == w - 1;
                let edge = side || v == 4 || v == d - 1;
                self.put(p, u, G, v, if v < 10 { B::Tile } else { B::Carpet });
                for k in 0..h {
                    let pane = v == 4 && u % 4 == 2 && k != 3 && k != 4 && k < 7 || side && v % 5 == 2 && (1..3).contains(&k);
                    self.put(p, u, y + k, v, if !edge { B::Air } else if pane { B::Glass } else if k == h - 1 || side && v % 5 == 0 { trim } else { wall });
                }
                self.put(p, u, y + h, v, if edge { trim } else { B::Roof });
            }
            // Колонны и фронтон.
            if u % 4 == 0 || u == w - 1 {
                self.pole(p, (u, 1), y, y + 6, B::Granite);
            }
            for v in 0..4 {
                self.put(p, u, y + 7, v, trim);
                let rise = (u.min(w - 1 - u) / 2).min(6);
                for k in 0..=rise {
                    self.put(p, u, y + 8 + k, v, if v == 0 && k < rise { wall } else { trim });
                }
            }
        }
        let m = w / 2;
        for u in [m - 1, m, m + 1] {
            self.door(p, u, y, 4);
            self.put(p, u, y + 2, 4, trim);
        }
        // Стена между фойе и залом, второй ярус над фойе и задними рядами.
        for u in 1..w - 1 {
            for k in 0..h {
                self.put(p, u, y + k, 10, B::Wallpaper);
            }
            for v in 5..15 {
                if v != 10 {
                    self.put(p, u, y + 3, v, if v < 10 { B::Tile } else { B::Carpet });
                }
            }
            self.put(p, u, y + 4, 14, B::Fence);
        }
        for u in [m - 1, m, 3, w - 4] {
            self.door(p, u, y, 10);
        }
        for u in [m - 1, m] {
            self.door(p, u, y + 4, 10);
        }
        // Две лестницы по бокам фойе.
        for u in [1, w - 2] {
            self.flight(p, y, (u, 6), (0, 1));
        }
        let keep = vec![(m, 9), (m - 1, 9), (m, 5), (m - 1, 5), (m + 1, 5), (3, 9), (w - 4, 9), (3, 5), (w - 4, 5)];
        let foyer = Room::new(Rect::new(3, 5, w - 4, 9), keep.clone());
        for b in [B::Bench, B::Wardrobe, B::Bench, B::Cabinet, B::Fridge] {
            self.wallside(p, y, &foyer, b, Kind::School);
        }
        let upper = Room::new(Rect::new(3, 5, w - 4, 9), keep);
        for b in [B::Cabinet, B::Bench, B::Shelf] {
            self.wallside(p, y + 4, &upper, b, Kind::School);
        }
        for v in (12..d - 7).step_by(2) {
            for u in 3..w - 3 {
                if (u - m).abs() > 1 && self.r.chance(0.9) {
                    self.put(p, u, y, v, B::Chair);
                    if v == 12 {
                        self.put(p, u, y + 4, v, B::Chair);
                    }
                }
            }
        }
        // Сцена на блок выше зала, кулисы, за ними реквизит.
        for u in 1..w - 1 {
            for v in d - 6..d - 1 {
                self.put(p, u, y, v, B::Parquet);
            }
            if !(4..w - 4).contains(&u) && u != 2 {
                for k in 1..h - 1 {
                    self.put(p, u, y + k, d - 6, B::Cloth);
                }
            }
        }
        self.put(p, 2, y, d - 7, B::Stair);
        self.loot(p, 1, y + 1, d - 2, B::Wardrobe, Kind::School);
        self.put(p, 1, y + 2, d - 2, B::Wardrobe);
        self.loot(p, w - 2, y + 1, d - 2, B::Crate, Kind::School);
        self.loot(p, w - 3, y + 1, d - 2, B::Crate, Kind::School);
        self.sign(lot, face, Kind::School, 2, base!("place.theatre"));
    }

    /// Телевышка: решётчатая мачта со скобами внутри, две остеклённые площадки, у подножия аппаратная.
    pub(crate) fn tv_tower(&mut self, p: Pen, lot: Rect, face: u8) {
        self.build(lot);
        let y = G + 1;
        self.case(p, (0, 0), (10, 10), 3, (B::BrickW, B::Concrete, B::Lino));
        self.door(p, 5, y, 0);
        for (u, v) in [(0, 3), (0, 7), (10, 3), (10, 7)] {
            self.put(p, u, y + 1, v, B::Glass);
        }
        let top = NY - 8;
        let decks = [G + 21, G + 37];
        for h in y..=top {
            for (a, b) in [(-1, -1), (1, -1), (-1, 1), (1, 1)] {
                self.put(p, 5 + a, h, 5 + b, B::Metal);
            }
            if h % 4 == 0 {
                for (a, b) in [(0, -1), (0, 1), (-1, 0), (1, 0)] {
                    self.put(p, 5 + a, h, 5 + b, if h % 8 == 0 { B::BrickW } else { B::RoofR });
                }
            }
            if h <= decks[1] {
                self.put(p, 5, h, 5, B::Ladder);
            }
        }
        for h in top..NY - 1 {
            self.put(p, 5, h, 5, B::Metal);
        }
        for (i, h) in decks.into_iter().enumerate() {
            for a in -4..=4i32 {
                for b in -4..=4i32 {
                    let k = a.abs() + b.abs();
                    if k > 6 {
                        continue;
                    }
                    let (mast, axis) = (a.abs() <= 1 && b.abs() <= 1, (a, b) == (0, 0));
                    let skin = a.abs() == 4 || b.abs() == 4 || k == 6;
                    if !axis {
                        self.put(p, 5 + a, h, 5 + b, B::Concrete);
                    }
                    if !axis || i == 1 {
                        self.put(p, 5 + a, h + 4, 5 + b, B::Roof);
                    }
                    for q in 1..4 {
                        if skin {
                            self.put(p, 5 + a, h + q, 5 + b, if q == 1 { B::StuccoR } else { B::Glass });
                        } else if !mast || a == 0 && b == -1 {
                            self.put(p, 5 + a, h + q, 5 + b, B::Air);
                        }
                    }
                }
            }
            self.loot(p, 2, h + 1, 6, B::Locker, Kind::Police);
            self.loot(p, 7, h + 1, 3, B::Crate, Kind::Factory);
        }
        for q in 0..2 {
            self.put(p, 5, y + q, 4, B::Air);
        }
        let rm = Room::new(Rect::new(1, 1, 9, 3), vec![(5, 1), (5, 3)]);
        for b in [B::Shelf, B::Table, B::Crate] {
            self.wallside(p, y, &rm, b, Kind::Factory);
        }
        self.sign(lot, face, Kind::Factory, 1, base!("place.tv_tower"));
    }

    /// Гостиница: коридоры с номерами, над входом козырёк на столбах.
    fn hotel_porch(&mut self, p: Pen, m: i32, trim: B) {
        for u in m - 3..=m + 3 {
            for v in -2..0 {
                self.put(p, u, G + 4, v, trim);
            }
        }
        for u in [m - 3, m + 3] {
            if self.look(p, u, G + 1, -2) == B::Air {
                self.pole(p, (u, -2), G + 1, G + 3, B::Post);
            }
        }
    }
    pub(crate) fn hotel(&mut self, p: Pen, lot: Rect, face: u8, w: i32) {
        let look = Look { balcony: Balcony::None, oriel: false, top: Top::Flat, ..Look::new(&mut self.r, Era::Stalin) };
        let floors = self.r.range(5, 9);
        self.corridor(lot, face, floors, &look, Kind::Flat);
        self.hotel_porch(p, w / 2, look.trim);
        self.sign(lot, face, Kind::Flat, floors, base!("place.hotel"));
    }

    /// Библиотека: читальный зал в два света, ряды полок, за ним книгохранилище.
    pub(crate) fn library(&mut self, p: Pen, lot: Rect, face: u8, (w, d): (i32, i32)) {
        self.build(lot);
        let y = G + 1;
        let (wall, trim) = self.r.pick(&[(B::BrickY, B::BrickW), (B::Stucco, B::BrickW), (B::Clinker, B::Stucco), (B::StuccoG, B::BrickW)]);
        self.case(p, (0, 2), (w - 1, d - 1), 7, (wall, trim, B::Parquet));
        self.floor_of(p, (0, 0), (w - 1, 1), B::Granite);
        for u in 0..w {
            self.put(p, u, G + 7, 0, trim);
            self.put(p, u, G + 7, 1, trim);
            if u % 4 == 0 {
                self.pole(p, (u, 0), y, y + 5, B::Granite);
            } else if u % 4 == 2 {
                (1..6).for_each(|h| self.put(p, u, G + h, 2, if h == 1 { wall } else { B::Glass }));
            }
        }
        for v in 4..d - 1 {
            if v % 3 != 0 {
                for u in [0, w - 1] {
                    (2..6).for_each(|h| self.put(p, u, G + h, v, B::Glass));
                }
            }
        }
        // Хранилище отгорожено, полки там в два ряда высотой.
        let back = d - 6;
        for u in 1..w - 1 {
            (0..6).for_each(|h| self.put(p, u, y + h, back, B::Wallpaper));
            self.put(p, u, G + 7, back, B::Wallpaper);
        }
        let m = w / 2;
        self.door(p, m, y, 2);
        self.door(p, m + 1, y, 2);
        self.door(p, 3, y, back);
        self.door(p, w - 4, y, d - 1);
        self.shelves(p, y, Room::new(Rect::new(1, back + 1, w - 2, d - 2), vec![(3, back + 1), (w - 4, d - 2)]), Kind::School);
        let hall = Room::new(Rect::new(1, 3, w - 2, back - 1), vec![(m, 3), (m + 1, 3), (3, back - 1)]);
        for b in [B::Shelf, B::Shelf, B::Cabinet, B::Shelf, B::Bench, B::Shelf] {
            self.wallside(p, y, &hall, b, Kind::School);
        }
        for u in (4..w - 4).step_by(4) {
            if (u - m).abs() > 1 && (u - m - 1).abs() > 1 {
                self.put(p, u, y, 6, B::Table);
                self.put(p, u + 1, y, 6, B::Chair);
            }
        }
        self.sign(lot, face, Kind::School, 1, base!("place.library"));
    }

    /// Автовокзал: зал ожидания с кассами, за ним перроны под навесами.
    pub(crate) fn bus_station(&mut self, p: Pen, lot: Rect, face: u8, (w, d): (i32, i32)) {
        self.build(lot);
        let y = G + 1;
        let (wall, trim) = self.r.pick(&[(B::Concrete, B::StuccoB), (B::PanelT, B::StuccoR), (B::BrickW, B::StuccoY)]);
        self.case(p, (0, 0), (w - 1, 9), 5, (wall, trim, B::Tile));
        for u in 1..w - 1 {
            if u % 6 != 0 {
                for h in 1..4 {
                    self.put(p, u, y + h, 0, B::Glass);
                    self.put(p, u, y + h, 9, B::Glass);
                }
            }
        }
        for u in [w / 2, w / 2 + 1] {
            self.door(p, u, y, 0);
            self.door(p, u, y, 9);
        }
        // Кассы за перегородкой, ряды лавок.
        for v in 1..9 {
            for h in 0..5 {
                self.put(p, 6, y + h, v, if (1..3).contains(&h) && v % 3 == 1 { B::Glass } else { B::Wallpaper });
            }
        }
        self.door(p, 6, y, 5);
        let desk = Room::new(Rect::new(1, 1, 5, 8), vec![(5, 5)]);
        for b in [B::Locker, B::Cabinet, B::Shelf, B::Chair, B::Table] {
            self.wallside(p, y, &desk, b, Kind::Shop);
        }
        for v in [3, 6] {
            for u in 9..w - 3 {
                if (u - w / 2).abs() > 2 && self.r.chance(0.85) {
                    self.put(p, u, y, v, B::Bench);
                }
            }
        }
        self.loot(p, w - 2, y, 1, B::Fridge, Kind::Shop);
        self.put(p, w - 2, y + 1, 1, B::Fridge);
        self.loot(p, w - 2, y, 8, B::Crate, Kind::Yard);
        self.floor_of(p, (0, 10), (w - 1, d - 1), B::Asphalt);
        for v in (12..d - 1).step_by(6) {
            for u in 2..w - 2 {
                for b in 0..2 {
                    self.put(p, u, G, v + b, B::Walk);
                    self.put(p, u, y + 3, v + b, B::Metal);
                }
                if u % 6 == 2 {
                    self.pole(p, (u, v), y, y + 2, B::Post);
                } else if u % 6 == 4 {
                    self.put(p, u, y, v, B::Bench);
                }
            }
        }
        for v in (15..d - 2).step_by(6) {
            for u in (3..w - 6).step_by(7) {
                if self.r.chance(0.5) {
                    let r = p.rect((u, v), (u + 5, v + 1));
                    let (paint, flip, state) = self.apart(r.x0, r.z0, |c| (c.r.pick(&[7, 7, 4]), c.r.chance(0.5), c.r.pick(&[State::Whole, State::Whole, State::DoorOpen, State::Smashed])));
                    self.stand_auto(Auto { at: [r.x0, G + 1, r.z0], model: Model::Minibus, state, paint, along: r.d() > r.w(), flip, yaw: 0 }, false);
                }
            }
        }
        self.sign(lot, face, Kind::Shop, 1, base!("place.bus_station"));
    }
}
