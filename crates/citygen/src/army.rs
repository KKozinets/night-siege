//! Войсковая часть за городом: одна на город, у шоссе. Забор с проломом и калиткой, КПП, штаб, плац, казарма, ангар с техникой,
//! столовая, палатки, контейнеры и обвалованная оружейная с двумя запертыми дверями.
//!
//! Чертёж один, 70 на 54: u вдоль забора с воротами, v вглубь. Город поворачивает его к своему шоссе и бывает, что отражает.
use crate::city::*;
use crate::houses::*;
use crate::rooms::*;
use world::*;

/// Номер части: он на вывеске, в записках и в имени места.
pub const UNIT: &str = "41872";
pub(crate) const W: i32 = 70;
pub(crate) const D: i32 = 54;
/// Ворота: первый и последний столбец проезда.
pub(crate) const GATE: (i32, i32) = (33, 36);
/// Пролом в дальнем заборе и калитка в боковом.
pub(crate) const HOLE: (i32, i32) = (42, 44);
const WICKET: i32 = 39;
/// Шоссе по номеру ворот карантинной стены: какое оно, «на ... шоссе».
const WAYS: [&str; 4] = ["Северном", "Южном", "Западном", "Восточном"];

/// Место под часть, выбранное до того, как лягут озёра и холмы.
pub(crate) struct Base {
    /// Вся территория вместе с забором.
    pub r: Rect,
    /// Подъезд от шоссе до ворот.
    pub road: Rect,
    /// Стоянка за дальним забором и взлётная полоса за ней, см. field.rs.
    pub apron: Rect,
    pub strip: Rect,
    pub(crate) p: Pen,
    /// Номер шоссе и справа ли часть, если ехать из города.
    way: usize,
    right: bool,
    pub(crate) r0: Rng,
}
impl Base {
    pub(crate) fn road_name(&self) -> &'static str {
        WAYS[self.way]
    }
    pub(crate) fn way(&self) -> usize {
        self.way
    }
    /// Территория, подъезд, стоянка и полоса: земля под ними ровная, и ничего чужого там нет.
    pub fn lands(&self) -> [Rect; 4] {
        [self.r, self.road, self.apron, self.strip]
    }
    /// Клетка на территории, на подъезде, на лётном поле или ближе gap к ним.
    pub fn near(&self, x: i32, z: i32, gap: i32) -> bool {
        self.lands().iter().any(|r| x >= r.x0 - gap && x <= r.x1 + gap && z >= r.z0 - gap && z <= r.z1 + gap)
    }
}

/// Стороны чертежа: куда смотрит здание, стоящее лицом к (du, dv).
pub(crate) fn toward(p: Pen, (du, dv): (i32, i32)) -> u8 {
    let (a, b) = (p.at(0, 0), p.at(du, dv));
    match (b.0 - a.0, b.1 - a.1) {
        (0, -1) => 0,
        (0, 1) => 1,
        (-1, 0) => 2,
        _ => 3,
    }
}

impl City {
    /// Ищет место у одного из шоссе, как можно ближе к нему. Если деревни заняли всё, лишняя деревня уступает.
    pub(crate) fn army_site(&self, water: &[bool], farms: &mut Vec<Rect>) -> Base {
        let mut r = Rng::new(self.r.0 ^ 0x41872);
        let (lo, hi) = (self.size.lo() - 14, self.size.hi() + 14);
        for strict in [true, false] {
            for off in [16, 20, 26, 34, 44, 56, 70, 86] {
                let mut can = vec![];
                for (k, g) in self.gates.iter().enumerate() {
                    for side in [-1, 1] {
                        for s in (16..NX - 16 - W).step_by(3) {
                            // Вдоль шоссе от стены до города, поперёк — от обочины вглубь.
                            let s = if k % 2 == 1 { NX - s - W } else { s };
                            let g = if k < 2 { g[0] } else { g[2] };
                            let (a, b) = if side < 0 { (g - off - D + 1, g - off) } else { (g + off, g + off + D - 1) };
                            let (q, face) = if k < 2 { (Rect::new(a, s, b, s + W - 1), if side < 0 { 3 } else { 2 }) } else { (Rect::new(s, a, s + W - 1, b), if side < 0 { 1 } else { 0 }) };
                            let town = q.x1 > lo && q.x0 < hi && q.z1 > lo && q.z0 < hi;
                            // Своя половина шоссе: напротив ворот должна быть именно эта дорога.
                            let mine = if k % 2 == 0 { s + W < C } else { s > C };
                            if town || !mine || q.x0 < 14 || q.z0 < 14 || q.x1 > NX - 15 || q.z1 > NZ - 15 {
                                continue;
                            }
                            let p = Pen::new(q, face);
                            let road = p.rect((GATE.0, 5 - off), (GATE.1, -1));
                            let (apron, strip) = crate::field::lands(p, k, self.size);
                            if [apron, strip].iter().any(|r| r.x0 < 14 || r.z0 < 14 || r.x1 > NX - 15 || r.z1 > NZ - 15) {
                                continue;
                            }
                            let dry = [(q, 9), (apron, 6), (strip, 6)].iter().all(|(q, gap)| (q.z0 - gap..=q.z1 + gap).step_by(3).all(|z| (q.x0 - gap..=q.x1 + gap).step_by(3).all(|x| !inside([x, G, z]) || !water[(z * NX + x) as usize])));
                            let farm = |q: Rect, gap: i32| farms.iter().any(|f| q.x1 + gap > f.x0 && q.x0 - gap < f.x1 && q.z1 + gap > f.z0 && q.z0 - gap < f.z1);
                            if dry && !(strict && (farm(q, 8) || farm(road, 4) || farm(apron, 4) || farm(strip, 6))) {
                                // Едут от города: у северного и восточного шоссе плюс справа, у южного и западного слева.
                                can.push((q, road, face, k, (side > 0) == (k == 0 || k == 3)));
                            }
                        }
                    }
                }
                if !can.is_empty() {
                    let (q, road, face, way, right) = r.pick(&can);
                    let p = Pen::new(q, face);
                    let p = if r.chance(0.5) { p.mirror(W) } else { p };
                    let (apron, strip) = crate::field::lands(p, way, self.size);
                    let hits = |q: &Rect, gap: i32, f: &Rect| q.x1 + gap > f.x0 && q.x0 - gap < f.x1 && q.z1 + gap > f.z0 && q.z0 - gap < f.z1;
                    farms.retain(|f| ![(q, 8), (road, 4), (apron, 4), (strip, 6)].iter().any(|(q, gap)| hits(q, *gap, f)));
                    return Base { r: q, road, apron, strip, p, way, right, r0: r };
                }
            }
        }
        unreachable!("у четырёх шоссе всегда есть сухое место под часть")
    }

    /// Строит часть. Случай у неё свой: от того, что стоит на базе, остальной город не меняется.
    pub(crate) fn army(&mut self, b: &Base) {
        let main = std::mem::replace(&mut self.r, b.r0.clone());
        let p = b.p;
        self.grounds(p, b);
        self.wall_around(p);
        self.gatehouse(p);
        // Штаб лицом к плацу.
        let r = p.rect((6, 6), (28, 17));
        let wall = self.r.pick(&[B::StuccoY, B::BrickW, B::Stucco]);
        let look = Look { wall, base: wall, trim: if wall == B::BrickW { B::Brick } else { B::BrickW }, panes: Panes::Pair, skin: Skin::Belts, top: Top::Flat, tiles: B::Roof, balcony: Balcony::None, back: false, oriel: false, soft: false };
        self.build(r);
        self.staff(Pen::new(r, toward(p, (0, 1))), look);
        self.barracks(p, look);
        self.hangar(p);
        self.canteen(p, wall);
        self.tents(p);
        self.armory(p);
        for u in [39, 43] {
            self.container(p, u);
        }
        // Вышки по углам: лестница изнутри, наверху ящик часового.
        for (u, v, back) in [(1, 1, false), (65, 1, false), (1, 49, true), (65, 49, true)] {
            self.watchtower(p, (u, v), back);
        }
        self.btr(p, (34, 25));
        for u in [8, 14, 21, 27] {
            let (x, z) = p.at(u, 3);
            self.tree(x, z);
        }
        // Табличка на заборе слева от ворот, посередине плиты.
        let (x, z) = p.at(27, -1);
        self.fittings.push((Fitting::Sign, [x, G + 1, z], toward(p, (0, -1))));
        self.places.push(Place { r: b.r, kind: Kind::Army, floors: 2, name: format!("войсковая часть {UNIT}") });
        self.airfield(b);
        self.r = main;
    }

    /// Асфальт, плац с разметкой, подъезд, фонари вдоль дороги.
    fn grounds(&mut self, p: Pen, b: &Base) {
        let paint = |c: &mut City, a: (i32, i32), z: (i32, i32), with: B| (a.0..=z.0).for_each(|u| (a.1..=z.1).for_each(|v| c.put(p, u, G, v, with)));
        paint(self, (0, 0), (W - 1, D - 1), B::Grass);
        // Главная дорога, перед ангаром, к палаткам, к казарме и складам, дорожки к дверям.
        for (a, z) in [((33, 0), (36, 40)), ((37, 6), (41, 20)), ((37, 21), (66, 23)), ((1, 38), (66, 40)), ((38, 41), (46, 42))] {
            paint(self, a, z, B::Asphalt);
        }
        for (a, z) in [((16, 18), (18, 19)), ((46, 24), (48, 25)), ((19, 41), (21, 41)), ((54, 41), (56, 41)), ((39, 5), (41, 5)), ((29, 11), (32, 12))] {
            paint(self, a, z, B::Walk);
        }
        paint(self, (6, 20), (30, 37), B::Asphalt);
        for u in 8..=28 {
            for v in [23, 34] {
                self.put(p, u, G, v, B::Mark);
            }
        }
        for v in (25..=32).step_by(2) {
            for u in (9..=27).step_by(6) {
                self.put(p, u, G, v, B::Mark);
            }
        }
        // Трибуна сбоку от плаца и флагшток перед штабом.
        for v in 26..=32 {
            for u in 3..=4 {
                self.put(p, u, G + 1, v, B::Concrete);
            }
            self.put(p, 3, G + 2, v, B::Fence);
        }
        self.put(p, 11, G + 1, 19, B::Concrete);
        for y in 2..=11 {
            self.put(p, 11, G + y, 19, B::Post);
        }
        // Подъезд с бетонными блоками вразбежку, чтобы не разгонялись.
        let far = b.road.w().max(b.road.d());
        for v in -far..0 {
            for u in GATE.0 - 1..=GATE.1 + 1 {
                self.put(p, u, G, v, if (GATE.0..=GATE.1).contains(&u) { B::Asphalt } else { B::Gravel });
            }
        }
        for (v, u) in [(-4, 33), (-7, 35), (-10, 33)] {
            for u in u..=u + 1 {
                self.put(p, u, G + 1, v, B::Concrete);
            }
        }
        for (u, v) in [(32, 7), (32, 20), (32, 33), (58, 24), (47, 41), (24, 41), (8, 41)] {
            let (x, z) = p.at(u, v);
            self.lantern(x, z, 6);
        }
    }

    /// Плиты в два блока, по верху колючка на стойках. Пролом завален обломками, калитка не заперта.
    fn wall_around(&mut self, p: Pen) {
        for u in 0..W {
            for v in 0..D {
                let front = v == 0 || v == D - 1;
                if !(front || u == 0 || u == W - 1) || v == 0 && (GATE.0 - 1..=44).contains(&u) || v == D - 1 && (HOLE.0..=HOLE.1).contains(&u) {
                    continue;
                }
                let post = if front { u % 6 == 0 || u == W - 1 } else { v % 6 == 0 };
                for h in 1..=3 {
                    self.put(p, u, G + h, v, if post { B::Concrete } else if h == 3 { B::Fence } else { B::Panel });
                }
            }
        }
        self.door(p, 0, G + 1, WICKET);
        self.put(p, 0, G + 3, WICKET, B::Concrete);
        // Плиту вытолкнули наружу: обломки лежат по обе стороны, края неровные.
        for (u, v, h) in [(41, D - 1, 1), (45, D - 1, 2), (42, D, 1), (44, D + 1, 1), (41, D - 2, 1), (45, D, 1)] {
            for y in 1..=3 {
                self.put(p, u, G + y, v, if y <= h { B::Concrete } else { B::Air });
            }
        }
        for u in HOLE.0..=HOLE.1 {
            self.put(p, u, G, D - 1, B::Gravel);
        }
        // Ворота: одна створка закрыта, другая распахнута внутрь.
        for u in [GATE.0 - 1, GATE.1 + 1] {
            for y in 1..=4 {
                self.put(p, u, G + y, 0, if y == 4 { B::BrickW } else { B::Brick });
            }
        }
        for y in 1..=3 {
            for (u, v) in [(33, 0), (34, 0), (37, 1), (37, 2)] {
                self.put(p, u, G + y, v, B::Metal);
            }
        }
    }

    /// КПП: проходная в линии забора, окно на ворота.
    fn gatehouse(&mut self, p: Pen) {
        let (q, y) = (Pen::new(p.rect((38, 0), (44, 4)), toward(p, (0, -1))), G + 1);
        self.build(p.rect((38, 0), (44, 4)));
        self.case(q, (0, 0), (6, 4), 3, (B::BrickW, B::Brick, B::Tile));
        self.door(q, 3, y, 0);
        self.door(q, 3, y, 4);
        for (u, v) in [(38, 3), (44, 2)] {
            self.put(p, u, y + 1, v, B::Glass);
        }
        let rm = Room::new(Rect::new(1, 1, 5, 3), vec![(3, 1), (3, 2), (3, 3)]);
        for b in [B::Cabinet, B::Table, B::Chair, B::Bench] {
            self.wallside(q, y, &rm, b, Kind::Army);
        }
        self.rungs(p.rect((38, 0), (44, 4)), G + 5);
    }

    /// Казарма: в каждом крыле спальное помещение с койками в два ряда, посередине лестница. Внизу справа каптёрка и умывальная.
    fn barracks(&mut self, p: Pen, look: Look) {
        let r = p.rect((6, 42), (33, 51));
        self.build(r);
        let (w, d) = (28, 10);
        let q = Pen::new(r, toward(p, (0, -1)));
        let pane = |u: i32| u % 2 == 0 && u != 14 && u != 16;
        for f in 0..=2 {
            let y = G + 1 + f * FLOOR;
            for u in 0..w {
                for v in 0..d {
                    let front = v == 0 || v == d - 1;
                    let edge = front || u == 0 || u == w - 1;
                    let side = if front && pane(u) { Bay::Pane } else { Bay::Blind };
                    self.put(q, u, y - 1, v, if edge { look.skin(u, w, f.min(1), -1, 2, side) } else { B::Tile });
                    if f == 2 {
                        continue;
                    }
                    for h in 0..3 {
                        let part = u == 11 || u == 17;
                        self.put(q, u, y + h, v, if side == Bay::Pane && h > 0 && u > 0 && u < w - 1 { B::Glass } else if edge { look.skin(u, w, f, h, 2, side) } else if part { B::Wallpaper } else { B::Air });
                    }
                }
            }
            if f == 2 {
                break;
            }
            self.door(q, 11, y, 4);
            self.door(q, 17, y, 7);
            self.bunks(q, y, (1, 10));
            if f == 1 {
                self.bunks(q, y, (18, 26));
                continue;
            }
            // Каптёрка, за ней умывальная.
            for v in 1..d - 1 {
                for h in 0..3 {
                    self.put(q, 22, y + h, v, B::Wallpaper);
                }
            }
            self.door(q, 22, y, 4);
            let store = Room::new(Rect::new(18, 1, 21, 8), vec![(18, 7), (21, 4)]);
            for b in [B::Wardrobe, B::Shelf, B::Shelf, B::Crate, B::Wardrobe] {
                self.wallside(q, y, &store, b, Kind::Army);
            }
            for v in 1..=4 {
                self.put(q, 26, y, v, B::Sink);
            }
            for v in 6..=8 {
                self.put(q, 26, y, v, B::Toilet);
            }
        }
        // Вход, лестница у стены, скамья в вестибюле.
        self.door(q, 14, G + 1, 0);
        self.flight(q, G + 1, (16, 3), (0, 1));
        self.put(q, 12, G + 1, 7, B::Bench);
        self.put(q, 12, G + 1, 8, B::Bench);
        self.roof(q, (w, d), G + 1 + 2 * FLOOR, Top::Gable, B::Metal, look.wall);
    }
    /// Койки головами к стенам через одну клетку, между ними тумбочки. Часть коек растащили.
    fn bunks(&mut self, q: Pen, y: i32, (a, b): (i32, i32)) {
        for (head, foot) in [(1, 2), (8, 7)] {
            for u in a..=b {
                let bed = u % 2 == 1;
                if bed && self.r.chance(0.88) && !(u == 18 && head == 8) {
                    self.put(q, u, y, head, B::Bed);
                    self.put(q, u, y, foot, B::Bed);
                } else if !bed && self.r.chance(0.45) && (u, head) != (18, 8) {
                    self.loot(q, u, y, head, B::Cabinet, Kind::Army);
                }
            }
        }
    }

    /// Ангар под полукруглой крышей: ворота на дорогу, внутри БТР и грузовик.
    fn hangar(&mut self, p: Pen) {
        let r = p.rect((42, 6), (64, 20));
        self.build(r);
        let q = Pen::new(r, toward(p, (-1, 0)));
        let (w, d, y) = (15, 23, G + 1);
        const H: [i32; 15] = [4, 5, 6, 7, 7, 8, 8, 8, 8, 8, 7, 7, 6, 5, 4];
        for u in 0..w {
            let h = H[u as usize];
            for v in 0..d {
                self.put(q, u, G, v, B::Concrete);
                let end = v == 0 || v == d - 1;
                for k in 1..=h {
                    let light = k == h && (5..=9).contains(&u) && v % 7 == 3;
                    // Соседний столбец крыши ниже на ступень: стык закрыт изнутри.
                    let shell = k == h || k == h - 1 && !(5..=9).contains(&u) || u == 0 || u == w - 1;
                    let gate = v == 0 && (5..=10).contains(&u) && k <= 5;
                    let glass = v == d - 1 && (4..=10).contains(&u) && u != 7 && (k == 4 || k == 5) || v == 0 && (5..=9).contains(&u) && k == 6;
                    let b = if light || glass { B::Glass } else if gate { if u == 10 { B::WoodD } else { B::Air } } else if shell || end { B::Metal } else { B::Air };
                    self.put(q, u, G + k, v, b);
                }
            }
        }
        self.door(q, 12, y, d - 1);
        // Лестница на крышу по боковой стене.
        for k in 0..=4 {
            self.put(q, w, y + k, 18, B::Ladder);
        }
        self.btr(q, (3, 9));
        self.truck(q, (9, 7));
        // Имущество роты вдоль стен.
        for (u, v, b) in [(1, 3, B::Crate), (1, 4, B::Crate), (13, 3, B::Shelf), (13, 18, B::Cabinet), (1, 19, B::Crate), (5, 21, B::Crate)] {
            self.loot(q, u, y, v, b, Kind::Army);
            if b == B::Shelf {
                self.put(q, u, y + 1, v, b);
            }
        }
        self.put(q, 13, y, 6, B::Bench);
    }

    /// БТР носом к началу чертежа: 3 на 7.
    fn btr(&mut self, p: Pen, (u, v): (i32, i32)) {
        for a in 0..3 {
            for b in 0..7 {
                let wheel = a != 1 && matches!(b, 1 | 2 | 4 | 5);
                self.put(p, u + a, G + 1, v + b, if wheel { B::Roof } else { B::Cloth });
                if b > 0 {
                    self.put(p, u + a, G + 2, v + b, B::Cloth);
                }
            }
        }
        self.put(p, u + 1, G + 3, v + 3, B::Cloth);
        let (x, z) = p.at(u + 1, v);
        self.fittings.push((Fitting::Btr, [x, G + 1, z], toward(p, (0, -1))));
    }
    /// Грузовик с тентом: 3 на 8, в кузове ящик, залезают сзади.
    fn truck(&mut self, p: Pen, (u, v): (i32, i32)) {
        for a in 0..3 {
            let mid = a == 1;
            for b in 0..8 {
                let wheel = !mid && matches!(b, 1 | 5 | 6);
                self.put(p, u + a, G + 1, v + b, if wheel { B::Roof } else if b < 3 { B::Cloth } else { B::Metal });
                if (1..3).contains(&b) {
                    self.put(p, u + a, G + 2, v + b, if b == 1 || !mid { B::CarGlass } else { B::Cloth });
                    // Капот, стекло, кабина, тент идут ступенями: наверху от роя не отсидеться.
                    if b == 2 {
                        self.put(p, u + a, G + 3, v + b, B::Cloth);
                    }
                } else if b >= 3 {
                    if !mid {
                        self.put(p, u + a, G + 2, v + b, B::WoodD);
                        self.put(p, u + a, G + 3, v + b, B::Cloth);
                    }
                    self.put(p, u + a, G + 4, v + b, B::Cloth);
                }
            }
        }
        self.loot(p, u + 1, G + 2, v + 3, B::Crate, Kind::Army);
        let (x, z) = p.at(u + 1, v);
        self.fittings.push((Fitting::Truck, [x, G + 1, z], toward(p, (0, -1))));
    }

    /// Столовая: зал со столами, раздача, кухня с трубой и своим выходом.
    fn canteen(&mut self, p: Pen, wall: B) {
        let r = p.rect((42, 26), (57, 35));
        self.build(r);
        let (w, d, y) = (16, 10, G + 1);
        let q = Pen::new(r, toward(p, (0, -1)));
        self.case(q, (0, 0), (w - 1, d - 1), 3, (wall, B::Brick, B::Tile));
        for u in 1..w - 1 {
            for v in [0, d - 1] {
                if u < 10 && u % 4 != 0 && u != 5 || v == 0 && (u == 12 || u == 13) {
                    self.put(q, u, y + 1, v, B::Glass);
                    if u < 10 {
                        self.put(q, u, y + 2, v, B::Glass);
                    }
                }
            }
        }
        for v in 1..d - 1 {
            for h in 0..3 {
                let hatch = (2..=4).contains(&v) && h < 2;
                self.put(q, 10, y + h, v, if !hatch { B::Wallpaper } else if h == 0 { B::Table } else { B::Air });
            }
        }
        self.door(q, 5, y, 0);
        self.door(q, 10, y, 6);
        self.door(q, 12, y, d - 1);
        for v in [2, 5, 7] {
            for u in [1, 2, 7, 8] {
                if (u, v) == (8, 5) {
                    continue;
                }
                self.put(q, u, y, v, B::Table);
                if v != 7 && self.r.chance(0.8) {
                    self.put(q, u, y, v + 1, B::Chair);
                }
            }
        }
        for (v, b) in [(1, B::Stove), (2, B::Stove), (3, B::Sink)] {
            self.put(q, 14, y, v, b);
        }
        for (u, v, b) in [(11, 1, B::Fridge), (14, 5, B::Cabinet), (14, 6, B::Shelf), (14, 8, B::Shelf)] {
            self.loot(q, u, y, v, b, Kind::Army);
            if b != B::Cabinet {
                self.put(q, u, y + 1, v, b);
            }
        }
        self.roof(q, (w, d), G + 5, Top::Gable, B::Roof, wall);
        for h in 5..=11 {
            self.put(q, 13, G + h, 2, B::Brick);
        }
        // Лаз на чердак: туда повариха убрала припасы.
        for h in 0..4 {
            self.put(q, 11, y + h, 4, B::Ladder);
        }
        self.loot(q, 4, y + 4, 5, B::Crate, Kind::Army);
    }

    /// Две палатки лазарета: проход насквозь, койки по сторонам.
    fn tents(&mut self, p: Pen) {
        for v0 in [25, 31] {
            let r = p.rect((60, v0), (66, v0 + 4));
            self.build(r);
            for a in 0..7i32 {
                let h = 4 - (a - 3).abs();
                for v in v0..v0 + 5 {
                    self.put(p, 60 + a, G, v, B::Dirt);
                    for k in 1..=h {
                        // Нижний край полога у самой земли, выше скат в один слой.
                        self.put(p, 60 + a, G + k, v, if k == h || k == 1 && h == 2 { B::Cloth } else { B::Air });
                    }
                }
            }
            // Койка вдоль полога, напротив ящик с медикаментами.
            self.put(p, 62, G + 1, v0 + 1, B::Bed);
            self.put(p, 62, G + 1, v0 + 2, B::Bed);
            self.loot(p, 64, G + 1, v0 + 1, B::MedBox, Kind::Army);
            self.loot(p, 64, G + 1, v0 + 3, B::Crate, Kind::Army);
        }
    }

    /// Оружейная: бетонная коробка под земляной насыпью. Железная дверь, за ней решётка со второй дверью.
    fn armory(&mut self, p: Pen) {
        let r = p.rect((50, 42), (60, 50));
        self.build(p.rect((46, 42), (64, 50)));
        // Насыпь с боков и сверху, спереди её держит подпорная стенка.
        for u in 46..=64i32 {
            let h = if u < 50 { u - 45 } else if u > 60 { 65 - u } else { 5 };
            for v in 42..=50 {
                for k in 1..=h {
                    self.put(p, u, G + k, v, if v == 42 || v == 50 { B::Concrete } else if k == h { B::Grass } else { B::Dirt });
                }
            }
        }
        let (q, y) = (Pen::new(r, toward(p, (0, -1))), G + 1);
        for u in 1..=9 {
            for v in 1..=7 {
                self.put(q, u, G, v, B::Concrete);
                for h in 0..3 {
                    self.put(q, u, y + h, v, if v == 3 { B::Fence } else { B::Air });
                }
                self.put(q, u, y + 3, v, B::Concrete);
            }
        }
        for v in 1..8 {
            for h in 0..3 {
                self.put(q, 0, y + h, v, B::Concrete);
                self.put(q, 10, y + h, v, B::Concrete);
            }
        }
        for (u, v) in [(5, 0), (3, 3)] {
            self.put(q, u, y, v, B::Locked);
            self.put(q, u, y + 1, v, B::Locked);
        }
        // Световые колодцы под решёткой: днём видно шкафы и прилавок, пролезть нельзя.
        for (u, v) in [(2, 5), (5, 5), (8, 5), (5, 2)] {
            self.put(q, u, y + 3, v, B::Fence);
            self.put(q, u, y + 4, v, B::Fence);
        }
        // Дежурный выдавал оружие через решётку.
        self.put(q, 7, y, 2, B::Table);
        self.put(q, 7, y, 1, B::Chair);
        self.loot(q, 9, y, 1, B::Cabinet, Kind::Army);
        for (u, v, b) in [(1, 7, B::Locker), (2, 7, B::Locker), (4, 7, B::Locker), (5, 7, B::Locker), (7, 7, B::Locker), (8, 7, B::Locker), (9, 5, B::Crate), (9, 6, B::Crate), (1, 5, B::Shelf)] {
            self.loot(q, u, y, v, b, Kind::Army);
            if b == B::Shelf {
                self.put(q, u, y + 1, v, b);
            }
        }
    }

    /// Морской контейнер: узкий, дверь к дороге.
    fn container(&mut self, p: Pen, u: i32) {
        let r = p.rect((u, 43), (u + 2, 49));
        self.build(r);
        let q = Pen::new(r, toward(p, (0, -1)));
        let wall = B::Metal;
        for a in 0..3 {
            for v in 0..7 {
                self.put(q, a, G, v, B::WoodD);
                for h in 1..=3 {
                    self.put(q, a, G + h, v, if h == 3 || a != 1 || v == 0 || v == 6 { wall } else { B::Air });
                }
            }
        }
        self.door(q, 1, G + 1, 0);
        self.loot(q, 1, G + 1, 5, B::Crate, Kind::Army);
        self.rungs(r, G + 4);
    }

    /// Вышка 4 на 4: стойки, площадка с бортом, крыша. back — лестница с ближней к воротам стороны.
    fn watchtower(&mut self, p: Pen, (u, v): (i32, i32), back: bool) {
        self.build(p.rect((u - 1, v - 1), (u + 4, v + 4)));
        let y = G + 6;
        for a in 0..4 {
            for b in 0..4 {
                let leg = (a == 0 || a == 3) && (b == 0 || b == 3);
                let edge = a == 0 || a == 3 || b == 0 || b == 3;
                for k in G + 1..=y + 3 {
                    if leg {
                        self.put(p, u + a, k, v + b, B::Post);
                    }
                }
                self.put(p, u + a, y, v + b, B::WoodD);
                if edge {
                    self.put(p, u + a, y + 1, v + b, B::WoodD);
                }
                self.put(p, u + a, y + 4, v + b, B::Metal);
            }
        }
        let lv = v + if back { 0 } else { 3 };
        for k in G + 1..=y {
            self.put(p, u + 1, k, lv, B::Ladder);
        }
        self.put(p, u + 1, y + 1, lv, B::Air);
        self.loot(p, u + 2, y + 1, v + if back { 2 } else { 1 }, B::Crate, Kind::Army);
    }

    /// Лестница на плоскую крышу: r — здание, y — где стоят наверху.
    fn rungs(&mut self, r: Rect, y: i32) {
        if let Some((at, back)) = self.foothold(r, y) {
            for h in at[1]..=y {
                self.w.put(at[0], h, at[2], B::Ladder);
            }
            for h in y..=y + 1 {
                self.w.put(back.0, h, back.1, B::Air);
            }
        }
    }

    /// Записки: пять на базе от разных людей и две в городе, которые рассказывают, где она.
    pub(crate) fn army_notes(&mut self, b: &Base) {
        let main = std::mem::replace(&mut self.r, Rng::new(b.r0.0 ^ 7));
        let p = b.p;
        let at = |u: i32, v: i32| { let (x, z) = p.at(u, v); [x, G + 1, z] };
        let (gate, hole, safe) = (at(35, 1), at(43, 51), at(52, 48));
        let (way, side) = (WAYS[b.way], if b.right { "справа" } else { "слева" });
        let safe = self.boxes.iter().map(|x| x.0).filter(|c| p.rect((51, 46), (59, 49)).has(c[0], c[2]) && self.w.get(*c) == B::Locker).min().unwrap_or(safe);
        let list: [((i32, i32), (i32, i32), String, Option<Cell>); 5] = [
            ((38, 0), (44, 4), "Журнал КПП: «05:40. Выпустил два «Урала» с семьями офицеров, за старшего майор Горюнов. 08:30. Водитель вернулся один, пешком: ворота на шоссе заварены. 11:15. У ворот человек сорок из города, просят оружие. Не открыл. 13:00. Упала плита за контейнерами, лезут оттуда. Рядовой Сафин».".into(), Some(hole)),
            ((6, 6), (28, 17), "«Товарищ полковник, прапорщик Лизун унёс ключ от оружейной домой, я кладу сюда второй. Обе двери запер, когда второй взвод перестал откликаться. В шкафах всё по описи, четыре автомата не сданы. Меня укусили в 16:20, дальше без меня. Старший лейтенант Дёмин».".into(), Some(safe)),
            ((42, 26), (57, 35), "«Девочки, из бака не пейте и не варите: после обеда слёг весь первый взвод. Тушёнка в кладовке закрытая, её можно. Я ушла домой пешком, дверь на кухне не запирается. Зина».".into(), None),
            ((6, 42), (33, 51), "«Света, в три ночи нас подняли и раздали по рожку. К утру половина роты лежала с температурой, капитан велел привязывать их к койкам. Я сплю на вышке в дальнем углу: лестница одна, и мне слышно, когда по ней лезут. Паша».".into(), None),
            ((42, 6), (64, 20), "«Жека, БТР мёртвый, аккумулятор сняли и увезли в город, я зря провозился час. Стучать по железу не вздумай, из казармы сразу выходят. Я пошёл к оружейной через контейнеры. Если услышишь выстрелы, уходи без меня. Серый».".into(), None),
        ];
        for (n, (a, z, text, about)) in list.into_iter().enumerate() {
            let r = p.rect(a, z);
            let mut can: Vec<Cell> = self.boxes.iter().map(|b| b.0).filter(|c| r.has(c[0], c[2]) && !self.notes.contains_key(c)).collect();
            can.sort();
            if !can.is_empty() {
                let c = self.r.pick(&can);
                self.notes.insert(c, (text, about));
                // Второй ключ от оружейной лежит вместе с запиской о нём.
                self.field.keys.extend((n == 1).then_some(c));
            }
        }
        // В городе: дежурный в полиции и мальчишка из многоэтажки.
        let find = |c: &mut City, ok: &dyn Fn(&Place) -> bool| {
            let list: Vec<usize> = (0..c.places.len()).filter(|&i| ok(&c.places[i])).collect();
            (!list.is_empty()).then(|| c.r.pick(&list))
        };
        if let Some(i) = find(self, &|p| p.kind == Kind::Police && p.floors > 1) {
            self.note(i, None, format!("Дежурный по отделу Рыков: «Звонил прапорщик Лизун из войсковой части {UNIT}. Оружия полный склад, а держать его некому, просит людей. Послал Гену на «буханке», он не вернулся. Это на {way} шоссе, {side} от дороги, если ехать из города»."), Some(gate));
        }
        if let Some(i) = find(self, &|p| p.kind == Kind::Flat && p.floors >= 4) {
            self.note(i, None, format!("«Мам, я у Лёхи. Он принёс из части ящик тушёнки и говорит, что ворота там открыты. Это {side} от дороги на {way} шоссе, издалека видно вышки. Мы сходим ещё раз и вернёмся к обеду. Дяде Толе не говори. Костя»."), Some(gate));
        }
        self.r = main;
    }
}
