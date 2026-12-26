//! Места, по которым узнают город: церковь, кинотеатр, рынок, стройка, котельная, водонапорная башня, кладбище,
//! и то, чем заняты дворы: площадки, стоянки, гаражи, бельевые верёвки, киоски и остановки.
use crate::city::*;
use crate::houses::{Era, Look};
use crate::roads::*;
use crate::rooms::*;
use world::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Sight {
    Church,
    Cinema,
    Bazaar,
    /// Недостроенный дом с краном.
    Site,
    Boiler,
    WaterTower,
    Graves,
    Stadium,
    Pool,
    Fair,
    FireHouse,
    Parking,
    Theatre,
    TvTower,
    BusStation,
    Hotel,
    Library,
}
impl Sight {
    /// Ширина и глубина участка.
    pub fn size(self, r: &mut Rng) -> (i32, i32) {
        match self {
            Sight::Church => (13, 25),
            Sight::Cinema => (r.range(20, 27), 22),
            Sight::Bazaar => (r.range(22, 31), 18),
            Sight::Site => (r.range(24, 33), 21),
            Sight::Boiler => crate::shops::heat_size(),
            Sight::WaterTower => (9, 9),
            Sight::Graves => (r.range(20, 31), r.range(18, 25)),
            Sight::Stadium => (r.range(38, 47), 32),
            Sight::Pool => (r.range(24, 29), 20),
            Sight::Fair => (r.range(34, 39), 26),
            Sight::FireHouse => (r.range(22, 26), 14),
            Sight::Parking => (r.range(24, 31), 20),
            Sight::Theatre => (r.range(10, 13) * 2 + 1, 30),
            Sight::TvTower => (11, 11),
            Sight::BusStation => (r.range(26, 33), 24),
            Sight::Hotel => crate::stay::hotel_size(),
            Sight::Library => (r.range(11, 14) * 2 + 1, 17),
        }
    }
}

/// Что стоит во дворе.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Yard {
    Playground,
    Court,
    Parking,
    Boxes,
    Washing,
    Bins,
    Arbour,
    /// Разбитый по дорожкам цветник с лавками.
    Garden,
    /// Свалка: лом, доски, старая мебель.
    Dump,
}

impl City {
    /// Ставит примечательное место на участок и даёт ему имя.
    pub(crate) fn sight(&mut self, s: Sight, lot: Rect, face: u8) {
        let p = Pen::new(lot, face);
        let (w, d) = if face < 2 { (lot.w(), lot.d()) } else { (lot.d(), lot.w()) };
        match s {
            Sight::Church => self.church(p, lot, face, w),
            Sight::Cinema => self.cinema(p, lot, face, (w, d)),
            Sight::Bazaar => self.bazaar(p, lot, face, (w, d)),
            Sight::Site => self.unfinished(p, lot, face, (w, d)),
            Sight::Boiler => {
                let hall = p.rect((0, 0), (w - 6, d - 1));
                let look = Look { wall: B::Brick, base: B::Brick, trim: B::BrickW, ..Look::new(&mut self.r, Era::Khrush) };
                self.heat(p, look);
                self.sign(hall, face, Kind::Factory, 1, "котельная");
                // Труба с поясами.
                let h = self.r.range(24, 34);
                for y in 1..h {
                    for u in w - 4..w - 1 {
                        for v in 5..8 {
                            self.put(p, u, G + y, v, if y % 9 > 6 { B::BrickW } else { B::Brick });
                        }
                    }
                }
                self.build(lot);
            }
            Sight::WaterTower => self.water_tower(p, lot, face),
            Sight::Graves => self.graves(p, (w, d)),
            Sight::Stadium => self.stadium(p, lot, face, (w, d)),
            Sight::Pool => self.pool(p, lot, face, (w, d)),
            Sight::Fair => self.fair(p, lot, face, (w, d)),
            Sight::FireHouse => self.fire_house(p, lot, face, (w, d)),
            Sight::Parking => self.parking(p, lot, face, (w, d)),
            Sight::Theatre => self.theatre(p, lot, face, (w, d)),
            Sight::TvTower => self.tv_tower(p, lot, face),
            Sight::BusStation => self.bus_station(p, lot, face, (w, d)),
            Sight::Hotel => self.hotel(p, lot, face, w),
            Sight::Library => self.library(p, lot, face, (w, d)),
        }
    }

    fn church(&mut self, p: Pen, lot: Rect, face: u8, w: i32) {
        self.build(lot);
        let (wall, trim, tiles) = self.r.pick(&[(B::BrickW, B::StuccoB, B::StuccoB), (B::StuccoB, B::BrickW, B::Metal), (B::Brick, B::BrickW, B::Metal), (B::Stucco, B::BrickW, B::StuccoG)]);
        let y = G + 1;
        // Неф: v с 6 по 24, высотой в два этажа.
        let (u0, u1, v0, v1) = (1, w - 2, 6, 24);
        for u in u0..=u1 {
            for v in v0..=v1 {
                let edge = u == u0 || u == u1 || v == v0 || v == v1;
                self.put(p, u, G, v, B::Tile);
                for h in 0..8 {
                    let glass = (u == u0 || u == u1) && v % 4 == 1 && (2..6).contains(&h);
                    self.put(p, u, y + h, v, if glass { B::Glass } else if edge { if h == 7 || v % 4 == 3 { trim } else { wall } } else { B::Air });
                }
            }
        }
        // Двускатная кровля вдоль нефа.
        let n = u1 - u0;
        for u in u0 - 1..=u1 + 1 {
            let i = (u - u0 + 1).min(u1 + 1 - u);
            for v in v0..=v1 {
                self.put(p, u, y + 7 + i.min(n), v, tiles);
                if v == v0 || v == v1 {
                    (8..7 + i).for_each(|h| self.put(p, u, y + h, v, wall));
                }
            }
        }
        // Барабан и купол над серединой.
        let (mu, mv) = (w / 2, 15);
        for h in 10..24 {
            let k: i32 = match h {
                ..=16 => 2,
                17..=19 => 3,
                20 => 2,
                21 => 1,
                _ => 0,
            };
            for a in -k..=k {
                for b in -k..=k {
                    let round = a.abs() + b.abs() > k + 1 && k > 1;
                    let skin = a.abs() == k || b.abs() == k || a.abs() + b.abs() == k + 1;
                    if round || !skin {
                        continue;
                    }
                    let glass = h < 16 && h > 13 && (a == 0 || b == 0);
                    self.put(p, mu + a, y + h, mv + b, if glass { B::Glass } else if h <= 16 { wall } else { tiles });
                }
            }
        }
        self.put(p, mu, y + 24, mv, B::Cross);
        // Колокольня над входом, внутри лестница до звонницы.
        for h in 0..18 {
            for a in -2..=2i32 {
                for v in 1..=5 {
                    let edge = a.abs() == 2 || v == 1 || v == 5;
                    let open = (12..15).contains(&h) && (a == 0 || v == 3 || a.abs() == 1 && edge && v != 2 && v != 4);
                    let b = if h == 11 || h == 17 { trim } else if edge && !open { wall } else { B::Air };
                    self.put(p, mu + a, y + h, v, b);
                }
            }
        }
        for h in 0..=11 {
            self.put(p, mu - 1, y + h, 2, B::Ladder);
        }
        for a in -2..=2 {
            for v in 1..=5 {
                self.put(p, mu + a, G, v, B::Tile);
            }
        }
        for (h, k) in [(18, 2i32), (19, 1), (20, 1), (21, 0), (22, 0)] {
            for a in -k..=k {
                for b in -k..=k {
                    self.put(p, mu + a, y + h, 3 + b, tiles);
                }
            }
        }
        self.put(p, mu, y + 23, 3, B::Cross);
        self.door(p, mu, y, 1);
        // Из-под колокольни в неф: стена колокольни и стена нефа.
        self.way_through(p, mu, y, 5);
        self.door(p, mu, y, 6);
        // Лавки двумя рядами, свечи, у восточной стены алтарь.
        for v in (9..20).step_by(2) {
            for u in u0 + 2..u1 - 1 {
                if (u - mu).abs() > 1 && self.r.chance(0.85) {
                    self.put(p, u, y, v, B::Bench);
                }
            }
        }
        for u in [mu - 1, mu, mu + 1] {
            self.put(p, u, y, 22, B::Table);
        }
        for u in [mu - 3, mu + 3] {
            self.put(p, u, y, 22, B::Candle);
        }
        self.loot(p, u0 + 1, y, 23, B::Cabinet, Kind::Yard);
        self.loot(p, u1 - 1, y, 23, B::Crate, Kind::Yard);
        self.loot(p, mu + 1, y + 12, 4, B::Crate, Kind::Yard);
        self.sign(lot, face, Kind::Yard, 1, "церковь");
    }
    fn way_through(&mut self, p: Pen, u: i32, y: i32, v: i32) {
        self.put(p, u, y, v, B::Air);
        self.put(p, u, y + 1, v, B::Air);
    }

    /// Кинотеатр: колонны, фойе, зал с рядами кресел и экраном.
    fn cinema(&mut self, p: Pen, lot: Rect, face: u8, (w, d): (i32, i32)) {
        self.build(lot);
        let y = G + 1;
        let (wall, trim) = self.r.pick(&[(B::Stucco, B::BrickW), (B::StuccoR, B::BrickW), (B::Concrete, B::StuccoB), (B::PanelT, B::StuccoR)]);
        let h = 8;
        for u in 0..w {
            for v in 0..d {
                self.put(p, u, G, v, if v < 3 { B::Walk } else if v < 8 { B::Tile } else { B::Carpet });
                let edge = u == 0 || u == w - 1 || v == 3 || v == d - 1;
                for k in 0..h {
                    let b = if v < 3 {
                        if v == 0 && u % 4 == 1 && k < h - 1 || k == h - 1 { trim } else { B::Air }
                    } else if v == 3 && k < 5 && u % 4 != 1 {
                        B::Glass
                    } else if edge {
                        wall
                    } else if v == 8 {
                        B::Wallpaper
                    } else if v == d - 3 && (2..6).contains(&k) && (3..w - 3).contains(&u) {
                        // Экран.
                        B::BrickW
                    } else {
                        B::Air
                    };
                    self.put(p, u, y + k, v, b);
                }
                self.put(p, u, y + h, v, if edge || v == 0 { trim } else { B::Roof });
            }
        }
        self.door(p, w / 2, y, 3);
        self.door(p, w / 2 + 1, y, 3);
        for u in [3, w - 4] {
            self.door(p, u, y, 8);
        }
        self.door(p, 2, y, d - 1);
        let foyer = Room::new(Rect::new(1, 4, w - 2, 7), vec![(w / 2, 4), (w / 2 + 1, 4), (3, 7), (w - 4, 7)]);
        for b in [B::Bench, B::Bench, B::Fridge, B::Cabinet, B::Sofa] {
            if b != B::Sofa {
                self.wallside(p, y, &foyer, b, Kind::Shop);
            }
        }
        // Проходы у стен и посередине.
        for v in (10..d - 4).step_by(2) {
            for u in 3..w - 3 {
                if (u - w / 2).abs() > 1 && self.r.chance(0.9) {
                    self.put(p, u, y, v, B::Chair);
                }
            }
        }
        self.loot(p, w - 2, y, d - 2, B::Crate, Kind::School);
        self.sign(lot, face, Kind::School, 1, "кинотеатр");
    }

    /// Рынок под открытым небом: ряды прилавков с навесами.
    fn bazaar(&mut self, p: Pen, lot: Rect, face: u8, (w, d): (i32, i32)) {
        self.build(lot);
        for u in 0..w {
            for v in 0..d {
                self.put(p, u, G, v, if (u + v) % 7 == 0 { B::Gravel } else { B::Asphalt });
                let edge = u == 0 || u == w - 1 || v == 0 || v == d - 1;
                if edge && !(v == 0 && (u - w / 2).abs() < 3) && !(v == d - 1 && (u - w / 3).abs() < 2) {
                    self.put(p, u, G + 1, v, B::Fence);
                }
            }
        }
        let cloth = [B::Cloth, B::StuccoB, B::RoofR];
        for v in (3..d - 3).step_by(5) {
            let mut u = 2;
            while u + 4 < w - 2 {
                if self.r.chance(0.86) {
                    let top = self.r.pick(&cloth);
                    for a in 0..4 {
                        for b in 0..3 {
                            self.put(p, u + a, G + 4, v + b, top);
                            if (a == 0 || a == 3) && b != 1 {
                                (1..4).for_each(|h| self.put(p, u + a, G + h, v + b, B::Fence));
                            }
                        }
                    }
                    for a in 1..3 {
                        if self.r.chance(0.4) { self.loot(p, u + a, G + 1, v, B::Shelf, Kind::Market) } else { self.put(p, u + a, G + 1, v, B::Table) }
                    }
                }
                u += 5;
            }
        }
        self.sign(lot, face, Kind::Market, 1, "рынок");
    }

    /// Недострой: перекрытия на колоннах, стены сложены не везде, рядом кран и вагончик.
    fn unfinished(&mut self, p: Pen, lot: Rect, face: u8, (w, d): (i32, i32)) {
        self.build(lot);
        for u in 0..w {
            for v in 0..d {
                self.put(p, u, G, v, if (u * 3 + v * 5) % 11 < 3 { B::Gravel } else { B::Dirt });
                let edge = u == 0 || u == w - 1 || v == 0 || v == d - 1;
                if edge && !(v == 0 && (u - 4).abs() < 3) {
                    self.put(p, u, G + 1, v, B::Concrete);
                    self.put(p, u, G + 2, v, B::Concrete);
                }
            }
        }
        let floors = self.r.range(3, 8);
        let brick = self.r.pick(&[B::Brick, B::BrickW, B::Panel]);
        let (bw, bd) = (w - 11, 12);
        let q = Pen::new(p.rect((9, 5), (9 + bw - 1, 5 + bd - 1)), face);
        for f in 0..=floors {
            let y = G + 1 + f * FLOOR;
            for u in 0..bw {
                for v in 0..bd {
                    let (eu, ev) = (u == 0 || u == bw - 1, v == 0 || v == bd - 1);
                    self.put(q, u, y - 1, v, B::Concrete);
                    if f == floors {
                        // Арматура торчит из колонн.
                        if u % 5 == 0 && v % 11 == 0 {
                            self.put(q, u, y, v, B::Fence);
                        }
                        continue;
                    }
                    // Чем выше, тем меньше стен.
                    let post = (eu && ev) || u % 5 == 0 && (v % 11 == 0 || v == 6);
                    let laid = (eu || ev) && (u / 5 * 7 + v / 4 * 3 + f * 5) % 9 > f + 1 && !(v == 0 && (1..=3).contains(&u));
                    let gap = (u + v) % 5 == 2;
                    for h in 0..3 {
                        let b = if post { B::Concrete } else if laid && (!gap || h == 0) { brick } else { B::Air };
                        self.put(q, u, y + h, v, b);
                    }
                    if (eu || ev) && !post && !laid && f > 0 && (u + v + f) % 3 == 0 {
                        self.put(q, u, y, v, B::Fence);
                    }
                }
            }
        }
        for f in 0..floors {
            let y = G + 1 + f * FLOOR;
            for i in 1..=3 {
                self.put(q, 1, y - 1 + i, 1 + i, B::Stair);
                self.put(q, 1, y + 3, 1 + i, B::Air);
            }
            // Стройматериалы: ящики, мешки, доски.
            for _ in 0..3 {
                let (u, v) = (self.r.range(5, bw - 1), self.r.range(2, bd - 2));
                let clear = (-1..=1).all(|a| (-1..=1).all(|b| self.look(q, u + a, y, v + b) == B::Air));
                if clear {
                    if self.r.chance(0.6) { self.loot(q, u, y, v, B::Crate, Kind::Factory) } else { self.put(q, u, y, v, brick) }
                }
            }
        }
        // Башенный кран: стрела над домом.
        let top = G + 6 + floors * FLOOR + 4;
        for y in G + 1..=top {
            self.put(p, 4, y, 11, B::Ladder);
            for (a, b) in [(-1, 0), (0, 1)] {
                self.put(p, 4 + a, y, 11 + b, B::Metal);
            }
        }
        for u in 0..w - 3 {
            if u != 4 {
                self.put(p, u, top, 11, B::Metal);
            }
        }
        (1..5).for_each(|k| self.put(p, w - 5, top - k, 11, B::Fence));
        self.shed(p.rect((2, d - 6), (7, d - 3)), face, B::Metal, Kind::Factory);
        let r = p.rect((9, 5), (9 + bw - 1, 5 + bd - 1));
        self.sign(r, face, Kind::Factory, floors, "стройка");
    }

    fn water_tower(&mut self, p: Pen, lot: Rect, face: u8) {
        self.build(lot);
        let h = self.r.range(13, 20);
        for y in 1..=h + 6 {
            let k: i32 = if y <= h { 1 } else { 3 };
            for a in -k..=k {
                for b in -k..=k {
                    // Бак гранёный: срезанные углы тоже закрыты досками.
                    let skin = a.abs() == k || b.abs() == k || k == 3 && a.abs() == 2 && b.abs() == 2;
                    if (k == 3 && a.abs() + b.abs() > 4) || !(skin || y == h + 1 || y == h + 6) {
                        continue;
                    }
                    let b0 = if y > h { if y == h + 6 { B::RoofR } else { B::WoodD } } else if y % 8 == 0 { B::BrickW } else { B::Brick };
                    self.put(p, 4 + a, G + y, 4 + b, b0);
                }
            }
        }
        // Внутри скобы до бака, бак сухой: в нём кто-то жил.
        for y in 1..=h + 1 {
            self.put(p, 4, G + y, 4, B::Ladder);
        }
        self.door(p, 4, G + 1, 3);
        self.loot(p, 3, G + h + 2, 4, B::Crate, Kind::Yard);
        self.put(p, 4, G + h + 2, 6, B::Bed);
        self.put(p, 5, G + h + 2, 6, B::Candle);
        self.put(p, 1, G + h + 3, 4, B::Glass);
        self.put(p, 7, G + h + 3, 4, B::Glass);
        self.sign(lot, face, Kind::Yard, 1, "водонапорная башня");
    }

    fn graves(&mut self, p: Pen, (w, d): (i32, i32)) {
        for u in 0..w {
            for v in 0..d {
                let edge = u == 0 || u == w - 1 || v == 0 || v == d - 1;
                if edge && !(v == 0 && (u - w / 2).abs() < 2) {
                    self.put(p, u, G + 1, v, B::Fence);
                } else if (u - w / 2).abs() < 1 || v == d / 2 {
                    self.put(p, u, G, v, B::Sand);
                } else if u % 3 == 1 && v % 4 == 1 && !edge && (u - w / 2).abs() > 1 && v != d / 2 + 1 && v != d / 2 - 1 && self.r.chance(0.85) {
                    self.put(p, u, G + 1, v, B::Cross);
                    if v + 1 < d - 1 && v + 1 != d / 2 {
                        self.put(p, u, G, v + 1, B::Dirt);
                    }
                }
            }
        }
    }

    // ---------- Дворы ----------

    /// Чем занят двор квартала. Места берутся там, где после домов осталось пусто.
    pub(crate) fn yards(&mut self, b: &Block, d: District) {
        use Yard::*;
        let list: &[Yard] = match d {
            District::Panel if self.rich == 0 => &[Dump, Boxes, Washing, Bins, Playground, Dump, Boxes, Washing],
            District::Old if self.rich == 0 => &[Dump, Washing, Boxes, Bins, Washing, Dump],
            District::Center if self.rich == 0 => &[Bins, Dump, Washing, Parking],
            District::Panel if self.rich == 2 => &[Garden, Playground, Parking, Arbour, Court, Garden, Playground, Parking],
            District::Old if self.rich == 2 => &[Garden, Arbour, Playground, Garden, Parking],
            District::Center if self.rich == 2 => &[Garden, Parking, Arbour, Garden],
            District::Panel => &[Playground, Court, Parking, Boxes, Washing, Bins, Playground, Arbour, Bins, Parking],
            District::Old => &[Washing, Bins, Arbour, Boxes, Washing, Playground],
            District::Center => &[Parking, Bins, Arbour, Playground],
            District::Park => &[Playground, Court, Arbour, Arbour, Arbour],
            District::Industry => &[Parking, Bins, Parking],
            District::Village | District::Hamlet => &[],
        };
        let n = (b.area / 1100).clamp(1, 7) as usize;
        for k in 0..n.min(list.len()) {
            // Список начинается с разных мест, чтобы соседние дворы не повторялись.
            let what = list[(k + b.id as usize) % list.len()];
            let (w, h) = match what {
                Playground => (8, 7),
                Court => (13, 8),
                Parking => (11, 7),
                Boxes => (self.r.range(3, 6) * 4, 6),
                Washing => (6, 4),
                Bins => (5, 3),
                Arbour => (5, 5),
                Garden => (9, 7),
                Dump => (6, 5),
            };
            for _ in 0..60 {
                let turn = self.r.chance(0.5);
                let (sx, sz) = if turn { (h, w) } else { (w, h) };
                let (x, z) = (self.r.range(b.r.x0, b.r.x1 + 1), self.r.range(b.r.z0, b.r.z1 + 1));
                let lot = Rect::new(x, z, x + sx - 1, z + sz - 1);
                let ring = Rect::new(x - 2, z - 2, x + sx + 1, z + sz + 1);
                if !self.vacant(b.id, ring) || !self.free(ring) || !self.bare(ring) {
                    continue;
                }
                self.take(lot, 0, 0, 0);
                let p = Pen::new(lot, if turn { 2 } else { 0 });
                self.yard(what, p, (w, h));
                break;
            }
        }
        self.roadside(b, d);
        self.courts(b, d);
    }
    /// Ровная земля без спусков в подвал и дверей рядом.
    pub(crate) fn bare(&self, r: Rect) -> bool {
        (r.z0..=r.z1).all(|z| (r.x0..=r.x1).all(|x| matches!(self.w.get([x, G, z]), B::Grass | B::Gravel | B::Walk | B::Dirt | B::Paver) && (2..8).all(|y| self.w.get([x, G + y, z]) == B::Air)))
    }

    fn yard(&mut self, what: Yard, p: Pen, (w, d): (i32, i32)) {
        let y = G + 1;
        match what {
            Yard::Playground => {
                for u in 0..w {
                    for v in 0..d {
                        self.put(p, u, G, v, B::Sand);
                    }
                }
                // Качели, горка, песочница, скамейка.
                for (u, h) in [(1, 0), (1, 1), (1, 2), (2, 2), (3, 2), (4, 2), (4, 1), (4, 0)] {
                    self.put(p, u, y + h, 1, B::Metal);
                }
                let paint = self.r.pick(&[B::StuccoB, B::StuccoR, B::StuccoG]);
                for (u, h) in [(6, 0), (6, 1)] {
                    self.put(p, u, y + h, 4, paint);
                }
                self.put(p, 5, y, 4, B::Stair);
                for u in 1..4 {
                    for v in 3..6 {
                        if u != 2 || v != 4 {
                            self.put(p, u, G, v, B::WoodD);
                        }
                    }
                }
                self.put(p, w - 1, y, 1, B::Bench);
                self.put(p, w - 1, y, 2, B::Bench);
            }
            Yard::Court => {
                // Коробка с сеткой по торцам и воротами.
                for u in 0..w {
                    for v in 0..d {
                        let edge = u == 0 || u == w - 1 || v == 0 || v == d - 1;
                        self.put(p, u, G, v, if u == w / 2 { B::Mark } else { B::Asphalt });
                        if edge && !(v == 0 && (u - w / 2).abs() < 2) {
                            self.put(p, u, y, v, if u % 3 == 0 { B::StuccoB } else { B::WoodD });
                            if u == 0 || u == w - 1 {
                                self.put(p, u, y + 1, v, B::Fence);
                                self.put(p, u, y + 2, v, B::Fence);
                            }
                        }
                    }
                }
            }
            Yard::Parking => {
                for u in 0..w {
                    for v in 0..d {
                        self.put(p, u, G, v, if u % 4 == 0 && v > 1 { B::Mark } else { B::Asphalt });
                    }
                }
                for u in (1..w - 1).step_by(4) {
                    if self.r.chance(0.6) {
                        // Место для машины два на четыре: левый верхний угол в координатах мира.
                        let r = p.rect((u, 2), (u + 1, 5));
                        self.park(r.x0, r.z0, r.d() > r.w(), false);
                    }
                }
            }
            Yard::Boxes => {
                for u in (0..w - 3).step_by(4) {
                    let r = p.rect((u, 0), (u + 3, d - 1));
                    // Ворота на ту сторону, куда смотрит чертёж.
                    let face = if r.d() > r.w() { 0 } else { 2 };
                    let wall = self.r.pick(&[B::Metal, B::Metal, B::Brick, B::Concrete]);
                    self.shed(r, face, wall, Kind::Garage);
                }
            }
            Yard::Washing => {
                for u in [0, w - 1] {
                    for h in 0..2 {
                        self.put(p, u, y + h, 1, B::Metal);
                    }
                }
                for u in 1..w - 1 {
                    // У стоек бельё висит всегда: по нему видно, что это сушилка.
                    if self.r.chance(0.7) || u == 1 || u == w - 2 {
                        self.put(p, u, y + 1, 1, B::Cloth);
                    }
                }
                self.put(p, 1, y, d - 1, B::Bench);
                self.put(p, 2, y, d - 1, B::Bench);
            }
            Yard::Bins => {
                for u in 0..w {
                    for v in 0..d {
                        self.put(p, u, G, v, B::Concrete);
                        if u == 0 || u == w - 1 || v == d - 1 {
                            self.put(p, u, y, v, B::BrickW);
                        }
                    }
                }
                for u in 1..w - 1 {
                    if self.r.chance(0.6) { self.loot(p, u, y, 1, B::Crate, Kind::Yard) } else if self.r.chance(0.5) { self.put(p, u, y, 1, B::Metal) }
                }
            }
            Yard::Garden => {
                // Крест дорожек, в углах цветники за низкой изгородью, посередине фонарь или вазон.
                let (cu, cv) = (w / 2, d / 2);
                for u in 0..w {
                    for v in 0..d {
                        let path = u == cu || v == cv || (u - cu).abs() <= 1 && (v - cv).abs() <= 1;
                        self.put(p, u, G, v, if path { B::Paver } else { B::Grass });
                        let corner = (u == 0 || u == w - 1) && (v == 0 || v == d - 1);
                        if !path {
                            self.put(p, u, y, v, if corner || u == 0 || u == w - 1 { B::Hedge } else { B::Flowers });
                        }
                    }
                }
                let (x, z) = p.at(cu, cv);
                self.lantern(x, z, 3);
                for u in [1, w - 2] {
                    self.put(p, u, y, cv, B::Bench);
                }
            }
            Yard::Dump => {
                for u in 0..w {
                    for v in 0..d {
                        let b = self.r.pick(&[B::Dirt, B::Dirt, B::Dirt, B::Burnt]);
                        self.put(p, u, G, v, b);
                    }
                }
                // Куча посередине: внизу лом, сверху доски. Вокруг остаётся проход.
                for (u, v, h) in [(1, 1, 0), (2, 1, 0), (2, 2, 0), (3, 2, 0), (2, 1, 1), (3, 3, 0)] {
                    let b = self.r.pick(&[B::Metal, B::WoodD, B::Metal, B::Concrete, B::Log]);
                    self.put(p, u, y + h, v, b);
                }
                self.put(p, 1, y, 3, B::Sofa);
                self.put(p, 0, y, 3, B::Sofa);
                if self.r.chance(0.6) { self.loot(p, 4, y, 1, B::Crate, Kind::Yard) } else { self.put(p, 4, y, 1, B::Bin) }
            }
            Yard::Arbour => self.arbour_at(p),
        }
    }
    /// Беседка 5 на 5: четыре столба, крыша, стол и лавки.
    pub(crate) fn arbour(&mut self, r: Rect) {
        self.arbour_at(Pen::new(r, 0));
    }
    fn arbour_at(&mut self, p: Pen) {
        let y = G + 1;
        for u in 0..5 {
            for v in 0..5 {
                self.put(p, u, G, v, B::WoodD);
                self.put(p, u, y + 3, v, B::RoofR);
                if (u == 0 || u == 4) && (v == 0 || v == 4) {
                    (0..3).for_each(|h| self.put(p, u, y + h, v, B::Log));
                }
            }
        }
        self.build(p.rect((0, 0), (4, 4)));
        self.put(p, 2, y, 2, B::Table);
        for (u, v) in [(1, 2), (3, 2), (1, 4), (3, 4)] {
            self.put(p, u, y, v, B::Bench);
        }
    }

    /// Киоски и остановки у красной линии.
    fn roadside(&mut self, b: &Block, d: District) {
        if d == District::Hamlet {
            return;
        }
        let n = self.r.range(0, if d == District::Village { 2 } else { 4 });
        for f in self.fronts(b).into_iter().take(n as usize) {
            let stop = self.r.chance(0.5);
            let (w, deep) = if stop { (5, 2) } else { (4, 4) };
            for _ in 0..12 {
                let i = self.r.range(0, f.run.len() as i32) as usize;
                let Some(lot) = f.lot(i, w, deep, 0, 1) else { continue };
                let ring = Rect::new(lot.x0 - 1, lot.z0 - 1, lot.x1 + 1, lot.z1 + 1);
                if !self.vacant(b.id, lot) || !(ring.z0..=ring.z1).all(|z| (ring.x0..=ring.x1).all(|x| self.w.get([x, G + 1, z]) == B::Air)) || !self.bare(lot) {
                    continue;
                }
                self.take(lot, f.face, 0, 1);
                self.build(lot);
                let p = Pen::new(lot, f.face);
                if stop {
                    for u in 0..w {
                        for v in 0..deep {
                            self.put(p, u, G, v, B::Walk);
                            self.put(p, u, G + 4, v, B::Metal);
                        }
                        for h in 1..4 {
                            self.put(p, u, G + h, deep - 1, if u % 4 == 0 { B::Metal } else { B::Glass });
                        }
                    }
                    self.put(p, 1, G + 1, 0, B::Bench);
                    self.put(p, 2, G + 1, 0, B::Bench);
                } else {
                    self.kiosk(lot, f.face);
                }
                break;
            }
        }
    }

    // ---------- Участки частных домов ----------

    /// Что ещё есть на участке кроме дома: теплица, баня, поленница, яблони. Клетки в координатах чертежа участка.
    pub(crate) fn plot(&mut self, p: Pen, r: Rect, face: u8) {
        let (w, d) = (r.w(), r.d());
        let y = G + 1;
        let empty = |c: &City, a: (i32, i32), b: (i32, i32)| (a.0..=b.0).all(|u| (a.1..=b.1).all(|v| c.look(p, u, y, v) == B::Air && c.look(p, u, G, v) == B::Grass));
        match self.r.range(0, 5) {
            // Теплица.
            0 if w >= 6 && d >= 5 && empty(self, (r.x0, r.z0), (r.x0 + 5, r.z0 + 4)) => {
                for u in 0..5 {
                    for v in 0..4 {
                        let edge = u == 0 || u == 4 || v == 0 || v == 3;
                        self.put(p, r.x0 + u, G, r.z0 + v, B::Dirt);
                        self.put(p, r.x0 + u, y + 2, r.z0 + v, B::Glass);
                        for h in 0..2 {
                            self.put(p, r.x0 + u, y + h, r.z0 + v, if edge { B::Glass } else if h == 0 { B::Crop } else { B::Air });
                        }
                    }
                }
                self.door(p, r.x0 + 4, y, r.z0 + 1);
                self.build(p.rect((r.x0, r.z0), (r.x0 + 4, r.z0 + 3)));
            }
            // Баня.
            1 | 2 if w >= 6 && d >= 6 && empty(self, (r.x0, r.z0), (r.x0 + 5, r.z0 + 5)) => {
                let b = p.rect((r.x0, r.z0), (r.x0 + 4, r.z0 + 4));
                self.shed(b, face, B::Wood, Kind::Yard);
                self.put(p, r.x0 + 1, y, r.z0 + 1, B::Stove);
                self.put(p, r.x0 + 1, G + 4, r.z0 + 1, B::Brick);
            }
            // Поленница.
            3 if w >= 5 && empty(self, (r.x0, r.z0), (r.x0 + 4, r.z0 + 1)) => {
                for u in 0..4 {
                    (0..2).for_each(|h| self.put(p, r.x0 + u, y + h, r.z0, B::Log));
                }
            }
            _ => {
                for u in (r.x0 + 2..r.x1 - 1).step_by(5) {
                    for v in (r.z0 + 2..r.z1 - 1).step_by(5) {
                        let (x, z) = p.at(u, v);
                        if empty(self, (u - 2, v - 2), (u + 2, v + 2)) && !self.by_door(x, y, z, 3) {
                            self.tree(x, z);
                        }
                    }
                }
            }
        }
    }
}
