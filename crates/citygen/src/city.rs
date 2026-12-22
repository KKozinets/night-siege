//! Случайный город: сетка улиц, река с мостами, районы, дома с комнатами и мебелью.
use world::*;


#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, serde::Deserialize)]
pub enum Kind {
    Flat,
    Shop,
    Village,
    Hospital,
    Police,
    School,
    Market,
    Factory,
    Garage,
    Gas,
    Car,
    Yard,
}

/// Кто жил в квартире: от этого зависит мебель и добыча.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, serde::Deserialize)]
pub enum Theme {
    Plain,
    Doctor,
    Hunter,
    Hoarder,
    Master,
    Drunk,
    Robbed,
    /// Чей-то тайник.
    Stash,
    /// Железный шкаф с деталями для машины.
    Parts,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum District {
    Center,
    Old,
    Panel,
    Village,
    Industry,
    Park,
    Hamlet,
}
impl District {
    pub fn name(self) -> &'static str {
        ["Центр", "Старый город", "Панельный район", "Частный сектор", "Промзона", "Парк", "Деревня"][self as usize]
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Rect {
    pub x0: i32,
    pub z0: i32,
    pub x1: i32,
    pub z1: i32,
}
impl Rect {
    pub fn new(x0: i32, z0: i32, x1: i32, z1: i32) -> Self {
        Rect { x0, z0, x1, z1 }
    }
    pub fn has(&self, x: i32, z: i32) -> bool {
        x >= self.x0 && x <= self.x1 && z >= self.z0 && z <= self.z1
    }
    pub fn w(&self) -> i32 {
        self.x1 - self.x0 + 1
    }
    pub fn d(&self) -> i32 {
        self.z1 - self.z0 + 1
    }
}

/// Здание, которое улей и карта называют по имени.
#[derive(Clone, Debug)]
pub struct Place {
    pub r: Rect,
    pub kind: Kind,
    pub floors: i32,
    pub name: String,
}

pub struct City {
    pub w: World,
    pub boxes: Vec<(Cell, Kind, Theme)>,
    /// Входные двери квартир: номер.
    pub flats: Map<Cell, u32>,
    pub places: Vec<Place>,
    pub blocks: Vec<(Rect, District)>,
    /// Середины мостов.
    pub bridges: Vec<Cell>,
    pub start: Cell,
    pub car: Cell,
    /// Записки в ящиках: текст и место, о котором речь.
    pub notes: Map<Cell, (String, Option<Cell>)>,
    pub nests: Vec<Cell>,
    /// Ворота в карантинной стене на концах шоссе.
    pub gates: Vec<Cell>,
    river: Vec<i32>,
    /// Расстояние до воды, не больше 60; 0 в воде.
    shore: Vec<u8>,
    /// Столбцы под зданиями и балконами: туда не растёт листва.
    built: Vec<bool>,
    core: (i32, i32),
    theme: Theme,
    pub(crate) r: Rng,
}

/// Чертёж здания: u вдоль фасада, v вглубь от улицы.
#[derive(Clone, Copy)]
struct Pen {
    x: i32,
    z: i32,
    face: u8,
}
impl Pen {
    /// face: 0 фасад на север, 1 юг, 2 запад, 3 восток.
    fn new(r: Rect, face: u8) -> Self {
        let (x, z) = match face {
            0 => (r.x0, r.z0),
            1 => (r.x1, r.z1),
            2 => (r.x0, r.z1),
            _ => (r.x1, r.z0),
        };
        Pen { x, z, face }
    }
    fn at(self, u: i32, v: i32) -> (i32, i32) {
        match self.face {
            0 => (self.x + u, self.z + v),
            1 => (self.x - u, self.z - v),
            2 => (self.x + v, self.z - u),
            _ => (self.x - v, self.z + u),
        }
    }
    fn rect(self, a: (i32, i32), b: (i32, i32)) -> Rect {
        let (p, q) = (self.at(a.0, a.1), self.at(b.0, b.1));
        Rect::new(p.0.min(q.0), p.1.min(q.1), p.0.max(q.0), p.1.max(q.1))
    }
}

/// Комната в координатах чертежа и клетки у дверей, которые нельзя загораживать.
#[derive(Clone)]
struct Room {
    r: Rect,
    keep: Vec<(i32, i32)>,
}

/// Город занимает середину мира, вокруг леса и деревни.
pub const A: i32 = 192;
pub const E: i32 = NX - 192;
/// Половина ширины реки.
const RW: i32 = 10;

const STREETS: [&str; 32] = [
    "Садовая", "Речная", "Заводская", "Школьная", "Лесная", "Мира", "Северная", "Кирпичная", "Полевая", "Вокзальная", "Озёрная", "Солнечная", "Южная", "Почтовая", "Тихая", "Набережная",
    "Парковая", "Весенняя", "Цветочная", "Рабочая", "Новая", "Старая", "Зелёная", "Морская", "Горная", "Луговая", "Пушкина", "Гагарина", "Ленина", "Чехова", "Гоголя", "Космонавтов",
];

impl City {
    pub fn new(seed: u64) -> Self {
        let r = Rng::new(seed);
        let w = World::empty();
        let mut c = City { w, boxes: vec![], flats: Map::default(), places: vec![], blocks: vec![], bridges: vec![], start: [0; 3], car: [0; 3], notes: Map::default(), nests: vec![], gates: vec![], river: vec![], shore: vec![], built: vec![false; (NX * NZ) as usize], core: (0, 0), theme: Theme::Plain, r };
        let (xs, zs) = (c.cuts(), c.cuts());
        let farms = c.ground(&xs, &zs);
        c.streets(xs, zs);
        c.country(&farms);
        c.number_flats();
        c.stories();
        c.finish();
        c
    }

    fn put(&mut self, p: Pen, u: i32, y: i32, v: i32, b: B) {
        let (x, z) = p.at(u, v);
        self.w.put(x, y, z, b);
    }
    fn look(&self, p: Pen, u: i32, y: i32, v: i32) -> B {
        let (x, z) = p.at(u, v);
        self.w.get([x, y, z])
    }
    fn loot(&mut self, p: Pen, u: i32, y: i32, v: i32, b: B, k: Kind) {
        let (x, z) = p.at(u, v);
        self.w.put(x, y, z, b);
        self.boxes.push(([x, y, z], k, self.theme));
    }
    fn wet(&self, x: i32, z: i32, gap: i32) -> bool {
        let i = z.clamp(0, NZ - 1) * NX + x.clamp(0, NX - 1);
        self.shore[i as usize] as i32 <= gap.max(0)
    }
    /// Здание заняло участок.
    fn build(&mut self, r: Rect) {
        for z in r.z0.max(0)..=r.z1.min(NZ - 1) {
            for x in r.x0.max(0)..=r.x1.min(NX - 1) {
                self.built[(z * NX + x) as usize] = true;
            }
        }
    }
    fn roofed(&self, x: i32, z: i32) -> bool {
        inside([x, 0, z]) && self.built[(z * NX + x) as usize]
    }
    /// Место свободно от реки и построек.
    fn free(&self, r: Rect) -> bool {
        r.x0 > 5 && r.z0 > 5 && r.x1 < NX - 6 && r.z1 < NZ - 6 && (r.z0..=r.z1).all(|z| (r.x0..=r.x1).all(|x| !self.wet(x, z, 4) && self.w.get([x, G + 1, z]) == B::Air && self.w.get([x, G, z]) != B::Air))
    }

    /// Рельеф и вода. Возвращает участки деревень вдоль шоссе.
    fn ground(&mut self, xs: &[i32], zs: &[i32]) -> Vec<Rect> {
        let base = self.r.range(NX * 2 / 5, NX * 3 / 5) as f32;
        let p: Vec<f32> = (0..12).map(|_| self.r.f() * 6.3).collect();
        self.river = (0..NZ).map(|z| (base + 38.0 * math::sin(z as f32 * 0.011 + p[0]) + 7.0 * math::sin(z as f32 * 0.043 + p[1])) as i32).collect();
        let mut water = vec![false; (NX * NZ) as usize];
        let at = |x: i32, z: i32| (z * NX + x) as usize;
        for z in 0..NZ {
            for x in 0..NX {
                water[at(x, z)] = (x - self.river[z as usize]).abs() <= RW;
            }
        }
        // Ручей впадает в реку за городом, с севера или с юга.
        let north = self.r.chance(0.5);
        let bz = if north { self.r.range(70, 130) } else { self.r.range(NZ - 130, NZ - 70) } as f32;
        let left = self.r.chance(0.5);
        let mut creek = vec![];
        for x in 0..NX {
            let z = (bz + 26.0 * math::sin(x as f32 * 0.013 + p[2]) + 6.0 * math::sin(x as f32 * 0.051 + p[3])) as i32;
            if (x < self.river[z as usize]) == left {
                (z - 3..=z + 3).for_each(|z| water[at(x, z)] = true);
                creek.push((x, z));
            }
        }
        // Шоссе: улицы, которые продолжаются до карантинной стены.
        let mid = |v: &[i32], r: &mut Rng| v[r.range(2, v.len() as i32 - 2) as usize];
        let (hx, hz) = ([mid(xs, &mut self.r), mid(xs, &mut self.r)], [mid(zs, &mut self.r), mid(zs, &mut self.r)]);
        self.gates = vec![[hx[0] + 3, G + 1, 1], [hx[1] + 3, G + 1, NZ - 2], [1, G + 1, hz[0] + 3], [NX - 2, G + 1, hz[1] + 3]];
        // Деревни и хутора у шоссе.
        let mut farms: Vec<Rect> = vec![];
        for (k, g) in self.gates.clone().into_iter().enumerate() {
            for side in [-1, 1] {
                let d = self.r.range(48, 118);
                let (w, h) = if self.r.chance(0.7) { (self.r.range(58, 90), 46) } else { (30, 24) };
                let (cx, cz) = match k {
                    0 => (g[0] + side * (w / 2 + 8), d),
                    1 => (g[0] + side * (w / 2 + 8), NZ - d),
                    2 => (d, g[2] + side * (h / 2 + 8)),
                    _ => (NX - d, g[2] + side * (h / 2 + 8)),
                };
                farms.push(Rect::new(cx - w / 2, cz - h / 2, cx + w / 2, cz + h / 2));
            }
        }
        // Озёра с неровным берегом, подальше от деревень и шоссе.
        let mut lakes = 0;
        for _ in 0..300 {
            let (x, z, r) = (self.r.range(40, NX - 40), self.r.range(40, NZ - 40), self.r.range(14, 34));
            let out = x + r + 14 < A || x - r - 14 > E || z + r + 14 < A || z - r - 14 > E;
            let road = hx.iter().any(|h| (h + 3 - x).abs() < r + 16) || hz.iter().any(|h| (h + 3 - z).abs() < r + 16);
            let farm = farms.iter().any(|f| x + r + 8 > f.x0 && x - r - 8 < f.x1 && z + r + 8 > f.z0 && z - r - 8 < f.z1);
            if !out || road || farm || lakes >= 7 {
                continue;
            }
            lakes += 1;
            for dx in -r..=r {
                for dz in -r..=r {
                    let a = math::atan2(dz as f32, dx as f32);
                    let e = r as f32 * (0.78 + 0.13 * math::sin(a * 3.0 + p[4]) + 0.09 * math::sin(a * 5.0 + p[5]));
                    if ((dx * dx + dz * dz) as f32).sqrt() < e && (2..NX - 2).contains(&(x + dx)) && (2..NZ - 2).contains(&(z + dz)) {
                        water[at(x + dx, z + dz)] = true;
                    }
                }
            }
        }
        self.shore = spread_from(&water, 60);
        let dry: Vec<bool> = water.iter().map(|w| !w).collect();
        let deep = spread_from(&dry, 12);
        // Холмы поднимаются там, где далеко до города, дорог, деревень и воды.
        let mut flat = vec![false; (NX * NZ) as usize];
        for z in 0..NZ {
            for x in 0..NX {
                let city = (A - 3..=E + 3).contains(&x) && (A - 3..=E + 3).contains(&z);
                let road = (z < C && (x - hx[0] - 3).abs() < 9) || (z > C && (x - hx[1] - 3).abs() < 9) || (x < C && (z - hz[0] - 3).abs() < 9) || (x > C && (z - hz[1] - 3).abs() < 9);
                flat[at(x, z)] = city || road || water[at(x, z)] || farms.iter().any(|f| x >= f.x0 - 3 && x <= f.x1 + 3 && z >= f.z0 - 3 && z <= f.z1 + 3) || x < 6 || z < 6 || x > NX - 7 || z > NZ - 7;
            }
        }
        let far = spread_from(&flat, 90);
        for z in 0..NZ {
            for x in 0..NX {
                let i = at(x, z);
                let (a, b) = (x as f32, z as f32);
                let hill = 7.0 + 6.0 * math::sin(a * 0.031 + p[6]) * math::cos(b * 0.027 + p[7]) + 5.0 * math::sin(a * 0.013 - b * 0.017 + p[8]) + 1.5 * math::sin(a * 0.09 + b * 0.07 + p[9]);
                let h = G + (hill.max(0.0)).min((far[i] as f32 - 2.0).max(0.0) * 0.45) as i32;
                let d = self.shore[i] as i32;
                for y in 0..=h.max(G) {
                    let b = if d == 0 {
                        let bed = G - 2 - deep[i] as i32 / 3;
                        if y <= bed { B::Sand } else if y < G { B::Water } else { B::Air }
                    } else if d == 1 {
                        if y == G { B::Air } else { B::Sand }
                    } else if d <= 3 && h == G {
                        B::Sand
                    } else if y == h {
                        if h > G + 13 { B::Moss } else { B::Grass }
                    } else if y < h - 4 && y > G {
                        B::Concrete
                    } else {
                        B::Dirt
                    };
                    self.w.put(x, y, z, b);
                }
                // Карантинная стена вокруг области.
                if x < 2 || z < 2 || x >= NX - 2 || z >= NZ - 2 {
                    for y in G..=G + 8 {
                        self.w.put(x, y, z, B::Concrete);
                    }
                }
            }
        }
        // Шоссе до стены, мосты через ручей, ворота из решётки.
        for (k, g) in self.gates.clone().into_iter().enumerate() {
            let len = A + 8;
            for s in 0..len {
                for t in -4..=4i32 {
                    let (x, z) = match k {
                        0 => (g[0] + t, s),
                        1 => (g[0] + t, NZ - 1 - s),
                        2 => (s, g[2] + t),
                        _ => (NX - 1 - s, g[2] + t),
                    };
                    let over = self.shore[at(x, z)] <= 1;
                    self.w.put(x, G, z, if t.abs() == 4 { if over { B::Concrete } else { B::Gravel } } else if t == 0 && s % 6 < 3 { B::Mark } else { B::Asphalt });
                    if over && t.abs() == 4 {
                        self.w.put(x, G + 1, z, B::Fence);
                    }
                    if s < 2 && t.abs() < 4 {
                        for y in 1..=8 {
                            self.w.put(x, G + y, z, if s == 0 && y < 5 { B::Fence } else if y > 5 { B::Concrete } else { B::Air });
                        }
                    }
                }
            }
        }
        // Мостки через ручей: без них берег за ручьём отрезан от города.
        for k in 1..=3 {
            let (x, z) = creek[creek.len() * k / 4];
            for x in x - 1..=x + 1 {
                for z in z - 16..=z + 16 {
                    if self.shore[at(x, z)] <= 1 {
                        self.w.put(x, G, z, B::WoodD);
                    }
                }
            }
        }
        farms
    }

    /// Всё за чертой города: деревни, поля, лес, избушки.
    fn country(&mut self, farms: &[Rect]) {
        let names = ["Ольховка", "Берёзовка", "Сосновка", "Заречье", "Малинино", "Лисьи Горки", "Дубрава", "Тихий Хутор"];
        for (i, f) in farms.iter().enumerate() {
            self.blocks.push((*f, District::Hamlet));
            if f.w() > 40 {
                // Улица посередине, дома по обе стороны.
                for x in f.x0..=f.x1 {
                    let m = (f.z0 + f.z1) / 2;
                    for z in m - 1..=m + 1 {
                        if !self.wet(x, z, 3) && self.w.get([x, G + 1, z]) == B::Air {
                            self.w.put(x, G, z, B::Gravel);
                        }
                    }
                }
                let m = (f.z0 + f.z1) / 2;
                self.lots(Rect::new(f.x0, f.z0, f.x1, m - 2), 1, names[i % 8]);
                self.lots(Rect::new(f.x0, m + 2, f.x1, f.z1), 0, names[i % 8]);
            } else {
                self.lots(Rect::new(f.x0, f.z0, f.x0 + 17, f.z1), 0, names[i % 8]);
            }
        }
        // Поля рядом с деревнями.
        for f in farms {
            for (x0, x1) in [(f.x0 - 34, f.x0 - 6), (f.x1 + 6, f.x1 + 34)] {
                for x in x0.max(4)..x1.min(NX - 4) {
                    for z in f.z0..=f.z1 {
                        let t = self.ground_at(x, z);
                        if self.w.get([x, t, z]) == B::Grass && self.w.get([x, t + 1, z]) == B::Air && (!(A - 4..=E + 4).contains(&x) || !(A - 4..=E + 4).contains(&z)) {
                            self.w.put(x, t, z, B::Dirt);
                            if x % 2 == 0 && self.r.chance(0.8) {
                                self.w.put(x, t + 1, z, B::Crop);
                            }
                        }
                    }
                }
            }
        }
        // Избушки в лесу: охотник, лесник, дача.
        let mut huts = 0;
        for _ in 0..4000 {
            if huts >= 14 {
                break;
            }
            let (x, z) = (self.r.range(12, NX - 26), self.r.range(12, NZ - 26));
            let r = Rect::new(x, z, x + self.r.range(8, 11), z + self.r.range(8, 10));
            let near = Rect::new(r.x0 - 3, r.z0 - 3, r.x1 + 3, r.z1 + 3);
            if (x > A - 16 && x < E + 4 && z > A - 16 && z < E + 4) || !self.free(near) || (near.x0..=near.x1).any(|x| (near.z0..=near.z1).any(|z| self.w.get([x, G, z]) != B::Grass)) {
                continue;
            }
            huts += 1;
            let wall = self.r.pick(&[B::Wood, B::WoodD]);
            let face = self.r.range(0, 4) as u8;
            self.cottage(r, face, wall);
            self.name(r, Kind::Village, 1, "избушка в лесу", "опушка");
        }
        // Лес: густота меняется пятнами, на холмах ели.
        let p = [self.r.f() * 6.3, self.r.f() * 6.3];
        for z in (4..NZ - 6).step_by(3) {
            for x in (4..NX - 6).step_by(3) {
                if x > A - 10 && x < E + 10 && z > A - 10 && z < E + 10 {
                    continue;
                }
                let thick = 0.36 + 0.3 * math::sin(x as f32 * 0.021 + p[0]) * math::cos(z as f32 * 0.024 + p[1]);
                if !self.r.chance(thick) {
                    continue;
                }
                let (x, z) = (x + self.r.range(0, 3), z + self.r.range(0, 3));
                let t = self.ground_at(x, z);
                let clear = (-1..=1).all(|a| (-1..=1).all(|b| self.w.get([x + a, t + 1, z + b]).pass() && !matches!(self.w.get([x + a, t + 3, z + b]), B::Log)));
                if !matches!(self.w.get([x, t, z]), B::Grass | B::Moss) || !clear || self.wet(x, z, 2) || self.by_door(x, t + 1, z, 2) {
                    continue;
                }
                // Нижние ветви ели шире и ниже: у входа и у забора растёт только лиственное.
                let fence = (-3..=3).any(|a| (-3..=3).any(|b| self.w.get([x + a, t + 1, z + b]) == B::Fence));
                if self.r.chance(0.35 + (t - G) as f32 * 0.04) && !fence && !self.by_door(x, t + 1, z, 5) { self.pine(x, t, z) } else { self.tree_at(x, t, z) }
            }
        }
    }
    /// Рядом дверь, спуск или колодец: дерево их перегородит.
    pub(crate) fn by_door(&self, x: i32, y: i32, z: i32, r: i32) -> bool {
        (-r..=r).any(|a| (-r..=r).any(|b| matches!(self.w.get([x + a, y, z + b]), B::Door | B::Locked | B::Stair | B::Ladder)))
    }
    fn ground_at(&self, x: i32, z: i32) -> i32 {
        (G..G + 24).rev().find(|&y| matches!(self.w.get([x, y, z]), B::Grass | B::Moss | B::Dirt | B::Sand | B::Gravel | B::Asphalt | B::Mark)).unwrap_or(G)
    }
    fn pine(&mut self, x: i32, t: i32, z: i32) {
        let h = self.r.range(6, 11);
        for y in 1..h {
            self.w.put(x, t + y, z, B::Log);
        }
        // Под ветвями можно пройти: иначе частый ельник становится стеной.
        for y in 3..=h + 1 {
            let k = if y > h - 1 { 0 } else { ((h - y) / 2 % 3 + (h - y) / 4).clamp(1, 3) };
            for a in -k..=k {
                for b in -k..=k {
                    if a.abs() + b.abs() <= k + (k > 1) as i32 && self.w.get([x + a, t + y, z + b]) == B::Air && !self.roofed(x + a, z + b) {
                        self.w.put(x + a, t + y, z + b, B::Pine);
                    }
                }
            }
        }
    }

    fn cuts(&mut self) -> Vec<i32> {
        let mut v = vec![A + 6];
        loop {
            let left = E - 12 - v[v.len() - 1];
            if left < 48 {
                break;
            }
            let step = self.r.range(42, 60).min(if left < 95 { left / 2 + 2 } else { 99 });
            let n = v[v.len() - 1] + step.max(40);
            if n > E - 14 {
                break;
            }
            v.push(n);
        }
        let end = E - 13;
        if end - v[v.len() - 1] < 34 {
            v.pop();
        }
        v.push(end);
        v
    }

    fn streets(&mut self, xs: Vec<i32>, zs: Vec<i32>) {
        let mut names = STREETS.to_vec();
        for i in (1..names.len()).rev() {
            let j = self.r.range(0, i as i32 + 1) as usize;
            names.swap(i, j);
        }
        // Мосты: не ближе одной улицы друг к другу.
        let inner: Vec<usize> = (1..zs.len() - 1).collect();
        let mut spans: Vec<usize> = inner.iter().copied().step_by(2).collect();
        while spans.len() > 5 {
            let i = self.r.range(0, spans.len() as i32) as usize;
            spans.remove(i);
        }
        // Дороги 7 блоков, по бокам тротуары в 2 блока.
        for (i, &z0) in zs.iter().enumerate() {
            for x in A..E {
                for k in -2..9 {
                    let z = z0 + k;
                    let bridge = spans.contains(&i);
                    if self.wet(x, z, 2) && !bridge {
                        continue;
                    }
                    let b = if !(0..7).contains(&k) { B::Walk } else if k == 3 && x % 6 < 3 { B::Mark } else { B::Asphalt };
                    self.w.put(x, G, z, b);
                    if self.wet(x, z, 1) && (k == -2 || k == 8) {
                        self.w.put(x, G + 1, z, B::Fence);
                    }
                }
            }
            if spans.contains(&i) {
                self.bridges.push([self.river[(z0 + 3) as usize], G + 1, z0 + 3]);
            }
        }
        // Железная дорога вместо одной из окраинных улиц.
        let rail = if self.r.chance(0.5) { 0 } else { zs.len() - 1 };
        for x in A..E {
            for k in -2..9 {
                let z = zs[rail] + k;
                if !self.wet(x, z, 2) {
                    let b = if matches!(k, 1 | 3 | 5 | 7) { B::Rail } else if (0..=8).contains(&k) && x % 2 == 0 { B::WoodD } else { B::Gravel };
                    self.w.put(x, G, z, b);
                }
            }
        }
        for &x0 in &xs {
            for z in A..E {
                for k in -2..9 {
                    let x = x0 + k;
                    let old = self.w.get([x, G, z]);
                    if self.wet(x, z, 2) || matches!(old, B::Asphalt | B::Mark) || (z - zs[rail] >= -2 && z - zs[rail] < 9 && !(0..7).contains(&k)) {
                        continue;
                    }
                    let b = if !(0..7).contains(&k) { B::Walk } else if k == 3 && z % 6 < 3 { B::Mark } else { B::Asphalt };
                    self.w.put(x, G, z, b);
                }
            }
        }
        let west = base_side(&self.river);
        let core = (if west { self.r.range(A + 120, A + 190) } else { self.r.range(E - 190, E - 120) }, self.r.range(A + 230, A + 410));
        self.core = core;
        // На другом берегу промзона, новый жилой район и частный сектор.
        let mill = if core.1 < NZ / 2 { self.r.range(A + 430, A + 520) } else { self.r.range(A + 120, A + 210) };
        let mut all = vec![];
        for (zi, z) in zs.windows(2).enumerate() {
            for (xi, x) in xs.windows(2).enumerate() {
                let r = Rect::new(x[0] + 9, z[0] + 9, x[1] - 3, z[1] - 3);
                let (cx, cz) = ((r.x0 + r.x1) / 2, (r.z0 + r.z1) / 2);
                let rx = self.river[cz as usize];
                let same = (cx < rx) == (core.0 < rx);
                let far = (((cx - core.0).pow(2) + (cz - core.1).pow(2)) as f32).sqrt();
                let d = if (cx - rx).abs() < 17 {
                    District::Park
                } else if same {
                    if far < 105.0 { District::Center } else if far < 170.0 && self.r.chance(0.5) { District::Old } else if self.r.chance(0.1) { District::Park } else { District::Panel }
                } else if ((cz - mill).abs() < 110) && (cx - rx).abs() < 190 && self.r.chance(0.8) {
                    District::Industry
                } else if ((cz - mill).abs() > 240 && (cx - rx).abs() < 150) || self.r.chance(0.1) {
                    District::Panel
                } else {
                    District::Village
                };
                // Соседние кварталы иногда срастаются: улица между ними исчезает.
                if let Some((q, qd, ..)) = all.last_mut().filter(|a: &&mut (Rect, District, &str, &str)| a.0.z0 == r.z0 && a.1 == d && a.0.w() < 60)
                    && d != District::Center && self.r.chance(0.35) {
                        for x in q.x1 + 1..r.x0 {
                            for z in r.z0..=r.z1 {
                                self.w.put(x, G, z, B::Grass);
                            }
                        }
                        q.x1 = r.x1;
                        self.blocks.last_mut().unwrap().0.x1 = r.x1;
                        let _ = qd;
                        continue;
                    }
                all.push((r, d, names[zi % 16], names[16 + xi % 16]));
                self.blocks.push((r, d));
            }
        }
        // Центральная площадь: самый близкий к центру квартал.
        let near = |a: &(Rect, District, &str, &str)| ((a.0.x0 + a.0.x1) / 2 - core.0).abs() + ((a.0.z0 + a.0.z1) / 2 - core.1).abs();
        let square = (0..all.len()).filter(|&i| all[i].1 == District::Center).min_by_key(|&i| near(&all[i]));
        // Каждому району свои важные здания, по одному на квартал.
        let mut special: Map<usize, Vec<Kind>> = Map::default();
        if let Some(q) = square {
            special.insert(q, vec![Kind::Yard]);
        }
        for (k, want) in [
            (Kind::Hospital, District::Center),
            (Kind::Police, District::Center),
            (Kind::Market, District::Panel),
            (Kind::School, District::Panel),
            (Kind::Market, District::Center),
            (Kind::Gas, District::Industry),
            (Kind::Gas, District::Village),
            (Kind::Garage, District::Industry),
            (Kind::Garage, District::Panel),
            (Kind::School, District::Village),
            (Kind::Hospital, District::Panel),
            (Kind::Police, District::Village),
            (Kind::Police, District::Panel),
            (Kind::Market, District::Panel),
            (Kind::Market, District::Village),
            (Kind::Market, District::Old),
            (Kind::School, District::Panel),
            (Kind::School, District::Old),
            (Kind::Gas, District::Panel),
            (Kind::Gas, District::Village),
            (Kind::Garage, District::Industry),
            (Kind::Garage, District::Panel),
            (Kind::Garage, District::Village),
            (Kind::Garage, District::Village),
        ] {
            let mut can: Vec<usize> = (0..all.len()).filter(|&i| all[i].1 == want && !special.contains_key(&i) && self.free(all[i].0)).collect();
            if can.is_empty() {
                can = (0..all.len()).filter(|&i| all[i].1 != District::Park && !special.contains_key(&i) && self.free(all[i].0)).collect();
            }
            if !can.is_empty() {
                let i = self.r.pick(&can);
                special.insert(i, vec![k]);
            }
        }
        for (i, (r, d, sx, sz)) in all.into_iter().enumerate() {
            let street = if self.r.chance(0.5) { sx } else { sz };
            if Some(i) == square {
                self.plaza(r, street);
                continue;
            }
            if let Some(k) = special.get(&i) {
                self.special(r, k[0], street);
            }
            match d {
                District::Center => self.center(r, street),
                District::Old => self.old(r, street),
                District::Panel => self.panel(r, street),
                District::Village => self.village(r, street),
                District::Industry => self.industry(r, street),
                District::Park | District::Hamlet => {}
            }
            self.green(r, d);
        }
        self.wagons(zs[rail]);
        self.cars(&xs, &zs);
    }

    fn name(&mut self, r: Rect, kind: Kind, floors: i32, what: &str, street: &str) {
        let n = self.places.iter().filter(|p| p.name.contains(street)).count() * 2 + 1;
        self.places.push(Place { r, kind, floors, name: format!("{what}, {street} {n}") });
    }

    // ---------- Кварталы ----------

    fn center(&mut self, r: Rect, street: &str) {
        let walls = [B::BrickY, B::Stucco, B::Brick, B::StuccoG, B::Concrete];
        for face in 0..4u8 {
            let (len, dep) = if face < 2 { (r.w(), self.r.range(10, 13)) } else { (r.d() - 28, 11) };
            let mut u = self.r.range(0, 3);
            while len - u >= 13 {
                let mut w = self.r.range(13, 20).min(len - u);
                if len - u - w < 13 {
                    w = (len - u).min(21);
                }
                let side = match face {
                    0 => Rect::new(r.x0 + u, r.z0, r.x0 + u + w - 1, r.z0 + dep - 1),
                    1 => Rect::new(r.x0 + u, r.z1 - dep + 1, r.x0 + u + w - 1, r.z1),
                    2 => Rect::new(r.x0, r.z0 + 14 + u, r.x0 + dep - 1, r.z0 + 14 + u + w - 1),
                    _ => Rect::new(r.x1 - dep + 1, r.z0 + 14 + u, r.x1, r.z0 + 14 + u + w - 1),
                };
                if self.free(side) {
                    let far = (side.x0 - self.core.0).abs().max((side.z0 - self.core.1).abs()) / 2;
                    let (f, wall) = (if self.r.chance(0.18) { self.r.range(10, 14) } else { self.r.range(3, 10 - far / 25) }, self.r.pick(&walls));
                    self.section(side, face, f, wall, true);
                    self.name(side, Kind::Flat, f, "дом", street);
                }
                // Между домами иногда проход во двор.
                u += w + if self.r.chance(0.55) { 3 } else { 0 };
            }
        }
        let yard = Rect::new(r.x0 + 13, r.z0 + 14, r.x1 - 13, r.z1 - 14);
        self.junk(yard, 6);
    }

    fn panel(&mut self, r: Rect, street: &str) {
        if r.w() >= 34 && self.r.chance(0.45) {
            let w = self.r.range(34, 47).min(r.w());
            let x = r.x0 + (r.w() - w) / 2;
            let lot = Rect::new(x, r.z0 + 3, x + w - 1, r.z0 + 17);
            if self.free(lot) {
                let (f, wall) = (self.r.range(8, 14), self.r.pick(&[B::Panel, B::PanelB, B::StuccoG]));
                self.corridor(lot, 0, f, wall, Kind::Flat);
                self.name(lot, Kind::Flat, f, "дом-муравейник", street);
                let rest = Rect::new(r.x0, r.z0 + 28, r.x1, r.z1);
                if rest.d() > 11 {
                    self.rows(rest, street);
                }
                self.junk(r, 8);
                return;
            }
        }
        self.rows(r, street);
        self.junk(r, 8);
    }

    /// Ряды панельных домов; подвалы секций одного дома соединены.
    fn rows(&mut self, r: Rect, street: &str) {
        let along = self.r.chance(0.5);
        let (len, deep) = if along { (r.w(), r.d()) } else { (r.d(), r.w()) };
        let mut v = self.r.range(0, 3);
        if len < 13 {
            return;
        }
        while deep - v >= 11 {
            let floors = self.r.pick(&[5, 5, 5, 9, 9]);
            let wall = self.r.pick(&[B::Panel, B::PanelB, B::Brick]);
            let n = len / 13;
            let w = (len / n).min(15);
            // Дом стоит целиком: секции срастаются в одну стену.
            let skip = if n > 2 && self.r.chance(0.35) { self.r.range(0, n) } else { -1 };
            let mut was = false;
            for i in 0..n {
                let (a, b) = (i * w, i * w + w - 1);
                let side = if along { Rect::new(r.x0 + a, r.z0 + v, r.x0 + b, r.z0 + v + 10) } else { Rect::new(r.x0 + v, r.z0 + a, r.x0 + v + 10, r.z0 + b) };
                if i != skip && self.free(side) {
                    self.section(side, if along { 0 } else { 2 }, floors, wall, false);
                    self.name(side, Kind::Flat, floors, "панельный дом", street);
                    if was {
                        for k in -1..=0 {
                            for y in G - 3..G - 1 {
                                let (x, z) = if along { (r.x0 + a + k, r.z0 + v + 9) } else { (r.x0 + v + 9, r.z0 + a + k) };
                                self.w.put(x, y, z, B::Air);
                            }
                        }
                    }
                    was = true;
                } else {
                    was = false;
                }
            }
            v += 11 + self.r.range(9, 14);
        }
    }

    /// Старый город: невысокие дома впритык, между ними переулки в три блока.
    fn old(&mut self, r: Rect, street: &str) {
        for x in r.x0..=r.x1 {
            for z in r.z0..=r.z1 {
                if self.w.get([x, G, z]) == B::Grass && !self.wet(x, z, 4) {
                    self.w.put(x, G, z, B::Gravel);
                }
            }
        }
        let mut z = r.z0;
        while r.z1 - z >= 8 {
            let d = self.r.range(9, 11).min(r.z1 - z + 1);
            let mut x = r.x0 + self.r.range(0, 4);
            while r.x1 - x >= 11 {
                let w = self.r.range(12, 16).min(r.x1 - x + 1);
                let lot = Rect::new(x, z, x + w - 1, z + d - 1);
                if self.free(lot) && !self.r.chance(0.12) {
                    let (f, wall) = (self.r.range(2, 5), self.r.pick(&[B::Brick, B::BrickY, B::Stucco, B::WoodD]));
                    let face = self.r.range(0, 2) as u8;
                    self.section(lot, face, f, wall, f > 2);
                    self.name(lot, Kind::Flat, f, "старый дом", street);
                }
                x += w + if self.r.chance(0.5) { 3 } else { 0 };
            }
            z += d + 4;
        }
        self.junk(r, 5);
    }

    /// Площадь с памятником и ратушей.
    fn plaza(&mut self, r: Rect, street: &str) {
        for x in r.x0..=r.x1 {
            for z in r.z0..=r.z1 {
                if !self.wet(x, z, 3) {
                    self.w.put(x, G, z, if (x + z) % 5 == 0 || (x - z) % 5 == 0 { B::Walk } else { B::Stucco });
                }
            }
        }
        let (cx, w) = ((r.x0 + r.x1) / 2, 28.min(r.w()));
        let hall = Rect::new(cx - w / 2, r.z0, cx - w / 2 + w - 1, r.z0 + 13);
        if self.free(hall) {
            self.corridor(hall, 1, 4, B::BrickY, Kind::School);
            self.name(hall, Kind::School, 4, "ратуша", street);
            for y in 0..14 {
                let k: i32 = if y < 10 { 2 } else { (12 - y).max(0) };
                for x in -k..=k {
                    for z in -k..=k {
                        let edge = x.abs() == k || z.abs() == k;
                        self.w.put(cx + x, G + 18 + y, r.z0 + 6 + z, if y >= 10 { B::RoofR } else if edge && y == 7 && (x == 0 || z == 0) { B::Glass } else if edge { B::BrickY } else { B::Air });
                    }
                }
            }
        }
        let cz = r.z1 - 9;
        for (k, h) in [(3, 1), (2, 2), (1, 5), (0, 9)] {
            for x in -k..=k {
                for z in -k..=k {
                    for y in 1..=h {
                        if self.w.get([cx + x, G + y, cz + z]) == B::Air {
                            self.w.put(cx + x, G + y, cz + z, if h > 6 { B::Metal } else { B::Concrete });
                        }
                    }
                }
            }
        }
        for (x, z) in [(r.x0 + 3, r.z1 - 3), (r.x1 - 3, r.z1 - 3), (r.x0 + 3, r.z1 - 14), (r.x1 - 3, r.z1 - 14)] {
            if self.free(Rect::new(x - 1, z - 1, x + 1, z + 1)) {
                self.tree(x, z);
            }
        }
        self.junk(Rect::new(r.x0 + 2, r.z0 + 16, r.x1 - 2, r.z1), 5);
    }

    fn wagons(&mut self, z: i32) {
        let mut x = A + self.r.range(12, 40);
        while x < E - 24 {
            let row = z + self.r.pick(&[0, 4]);
            let lot = Rect::new(x, row, x + 9, row + 3);
            if self.free(lot) && self.r.chance(0.6) {
                self.shed(lot, self.r.0 as u8 % 2, B::Metal, Kind::Factory);
            }
            x += self.r.range(11, 20);
        }
    }

    fn village(&mut self, r: Rect, street: &str) {
        let m = r.z0 + r.d() / 2 - 1;
        self.lots(Rect::new(r.x0, r.z0, r.x1, m), 0, street);
        self.lots(Rect::new(r.x0, r.z1 - m + r.z0, r.x1, r.z1), 1, street);
    }
    /// Ряд участков; face говорит, куда выходят калитки.
    fn lots(&mut self, r: Rect, face: u8, street: &str) {
        {
            let mut u = 0;
            while r.w() - u >= 14 {
                let mut w = self.r.range(14, 19).min(r.w() - u);
                if r.w() - u - w < 14 {
                    w = r.w() - u;
                }
                let lot = Rect::new(r.x0 + u, r.z0, r.x0 + u + w - 1, r.z1);
                if self.free(lot) {
                    self.homestead(lot, face, street);
                }
                u += w;
            }
        }
    }

    fn homestead(&mut self, lot: Rect, face: u8, street: &str) {
        let p = Pen::new(lot, face);
        let (lw, ld) = (lot.w(), lot.d());
        let gate = self.r.range(3, lw - 3);
        for u in 0..lw {
            for v in 0..ld {
                if (u == 0 || u == lw - 1 || v == 0 || v == ld - 1) && !(v == 0 && (u - gate).abs() <= 1) {
                    self.put(p, u, G + 1, v, B::Fence);
                }
            }
        }
        let (w, d) = (self.r.range(8, 12).min(lw - 3), self.r.range(8, 11).min(ld - 7));
        let (u0, v0) = (self.r.range(1, lw - w), self.r.range(3, 5));
        let r = p.rect((u0, v0), (u0 + w - 1, v0 + d - 1));
        if w >= 11 && d >= 8 && self.r.chance(0.5) {
            self.section(r, face, 2, B::Brick, false);
            self.name(r, Kind::Village, 2, "коттедж", street);
        } else {
            let wall = self.r.pick(&[B::Wood, B::WoodD, B::Brick, B::Stucco]);
            self.cottage(r, face, wall);
            self.name(r, Kind::Village, 1, "дом", street);
        }
        // Дорожка, огород, сарай.
        for v in 0..v0 {
            self.put(p, gate, G, v, B::Sand);
        }
        let back = v0 + d + 2;
        for v in back..ld - 2 {
            for u in 2..lw - 6 {
                if u % 3 != 0 {
                    self.put(p, u, G, v, B::Dirt);
                    if self.r.chance(0.6) {
                        self.put(p, u, G + 1, v, B::Crop);
                    }
                }
            }
        }
        if ld - back >= 4 {
            let s = p.rect((lw - 5, ld - 5), (lw - 2, ld - 2));
            self.shed(s, face, B::WoodD, Kind::Yard);
        }
    }

    fn industry(&mut self, r: Rect, street: &str) {
        let mut z = r.z0 + 1;
        while r.z1 - z >= 15 {
            let mut x = r.x0 + 1;
            while r.x1 - x >= 17 {
                let w = self.r.range(17, 28).min(r.x1 - x);
                let lot = Rect::new(x, z, x + w - 1, z + 14);
                if self.free(lot) {
                    if self.r.chance(0.6) {
                        let wall = self.r.pick(&[B::Metal, B::Brick, B::Concrete]);
                        self.hall(lot, 0, 6, wall, Kind::Factory);
                        self.name(lot, Kind::Factory, 1, "склад", street);
                    } else {
                        for i in 0..w / 5 {
                            let c = Rect::new(x + i * 5, z + 2, x + i * 5 + 3, z + 9);
                            self.shed(c, self.r.0 as u8 % 2, B::Metal, Kind::Factory);
                        }
                    }
                }
                x += w + 4;
            }
            z += 20;
        }
        self.junk(r, 14);
    }

    fn special(&mut self, r: Rect, k: Kind, street: &str) {
        let (w, d, f, wall, what) = match k {
            Kind::Hospital => (34, 15, 4, B::Stucco, "больница"),
            Kind::Police => (24, 14, 3, B::StuccoG, "полиция"),
            Kind::School => (34, 15, 3, B::BrickY, "школа"),
            Kind::Market => (30, 18, 1, B::Concrete, "супермаркет"),
            Kind::Gas => (12, 8, 1, B::Stucco, "заправка"),
            _ => (24, 7, 1, B::Brick, "гаражи"),
        };
        let w = w.min(r.w());
        let x = (r.x0 + r.x1 - w) / 2;
        let lot = Rect::new(x, r.z0 + 2, x + w - 1, r.z0 + 1 + d);
        if !self.free(lot) {
            return;
        }
        match k {
            Kind::Market => self.hall(lot, 0, 6, wall, k),
            Kind::Gas => {
                for x in r.x0..=r.x1 {
                    for z in r.z0..=(r.z0 + 24).min(r.z1) {
                        self.w.put(x, G, z, B::Asphalt);
                    }
                }
                let shop = Rect::new(lot.x0, lot.z0 + 11, lot.x1, lot.z1 + 11);
                self.hall(shop, 0, 4, wall, k);
                for (x, z) in [(lot.x0, lot.z0), (lot.x1, lot.z0), (lot.x0, lot.z0 + 6), (lot.x1, lot.z0 + 6)] {
                    for y in 1..5 {
                        self.w.put(x, G + y, z, B::Metal);
                    }
                }
                for x in lot.x0 - 1..=lot.x1 + 1 {
                    for z in lot.z0 - 1..=lot.z0 + 7 {
                        self.w.put(x, G + 5, z, B::RoofR);
                    }
                }
                for i in [3, 8] {
                    let c = [lot.x0 + i, G + 1, lot.z0 + 3];
                    self.w.put(c[0], c[1], c[2], B::Locker);
                    self.boxes.push((c, Kind::Gas, self.theme));
                    self.w.put(c[0], c[1] + 1, c[2], B::RoofR);
                }
                self.name(shop, k, 1, what, street);
                return;
            }
            Kind::Garage => {
                for row in 0..2 {
                    for i in 0..w / 6 {
                        let c = Rect::new(lot.x0 + i * 6, lot.z0 + row * 15, lot.x0 + i * 6 + 5, lot.z0 + row * 15 + 7);
                        if self.free(c) {
                            self.shed(c, if row == 0 { 1 } else { 0 }, wall, Kind::Garage);
                        }
                    }
                }
            }
            _ => self.corridor(lot, 0, f, wall, k),
        }
        self.name(lot, k, f, what, street);
    }

    fn green(&mut self, r: Rect, d: District) {
        let n = match d {
            District::Park => r.w() * r.d() / 22,
            District::Village | District::Hamlet => 10,
            District::Panel => 26,
            District::Center | District::Old => 7,
            District::Industry => 3,
        };
        for _ in 0..n {
            let (x, z) = (self.r.range(r.x0 + 1, r.x1), self.r.range(r.z0 + 1, r.z1));
            if self.w.get([x, G, z]) != B::Grass || !self.free(Rect::new(x - 1, z - 1, x + 1, z + 1)) || (1..9).any(|y| self.w.get([x, G + y, z]) != B::Air) {
                continue;
            }
            if !self.by_door(x, G + 1, z, 2) {
                self.tree(x, z);
            }
        }
        if d == District::Park {
            // Дорожки крест-накрест и лавки.
            let (cx, cz) = ((r.x0 + r.x1) / 2, (r.z0 + r.z1) / 2);
            for x in r.x0..=r.x1 {
                for z in r.z0..=r.z1 {
                    if ((x - cx).abs() < 2 || (z - cz).abs() < 2) && self.w.get([x, G, z]) == B::Grass && self.w.get([x, G + 1, z]) == B::Air {
                        self.w.put(x, G, z, B::Sand);
                    }
                }
            }
        }
    }

    fn tree(&mut self, x: i32, z: i32) {
        self.tree_at(x, G, z);
    }
    fn tree_at(&mut self, x: i32, t: i32, z: i32) {
        let h = self.r.range(5, 8);
        for y in 1..=h {
            self.w.put(x, t + y, z, B::Log);
        }
        let s = self.r.range(5, 8);
        for dx in -2..=2i32 {
            for dy in -1..=2i32 {
                for dz in -2..=2i32 {
                    let c = [x + dx, t + h + dy, z + dz];
                    if dx * dx + dy * dy + dz * dz <= s && self.w.get(c) == B::Air && !self.roofed(c[0], c[2]) {
                        self.w.put(c[0], c[1], c[2], B::Leaves);
                    }
                }
            }
        }
    }

    fn junk(&mut self, r: Rect, n: i32) {
        for _ in 0..n {
            if r.w() < 3 || r.d() < 3 {
                return;
            }
            let (x, z) = (self.r.range(r.x0, r.x1), self.r.range(r.z0, r.z1));
            if self.free(Rect::new(x - 1, z - 1, x + 1, z + 1)) {
                self.w.put(x, G + 1, z, B::Crate);
                self.boxes.push(([x, G + 1, z], Kind::Yard, self.theme));
            }
        }
    }

    fn cars(&mut self, xs: &[i32], zs: &[i32]) {
        let mut spots = vec![];
        for &x in xs {
            for _ in 0..18 {
                let k = self.r.pick(&[0, 5]);
                spots.push((x + k, self.r.range(A + 14, E - 20), true));
            }
        }
        for &z in zs {
            for _ in 0..18 {
                let k = self.r.pick(&[0, 5]);
                spots.push((self.r.range(A + 14, E - 20), z + k, false));
            }
        }
        for (x, z, along) in spots {
            self.park(x, z, along, false);
        }
    }

    /// Машина 2 на 4. Возвращает клетку багажника.
    fn park(&mut self, x: i32, z: i32, along: bool, exit: bool) -> Option<Cell> {
        let (w, d) = if along { (2, 4) } else { (4, 2) };
        for a in -1..=w {
            for b in -1..=d {
                if self.wet(x + a, z + b, 3) || self.w.get([x + a, G + 1, z + b]) != B::Air || (!exit && !matches!(self.w.get([x + a, G, z + b]), B::Asphalt | B::Mark | B::Walk)) {
                    return None;
                }
            }
        }
        for a in 0..w {
            for b in 0..d {
                let l = if along { b } else { a };
                self.w.put(x + a, G + 1, z + b, B::CarBody);
                if l == 1 || l == 2 {
                    self.w.put(x + a, G + 2, z + b, B::CarGlass);
                }
            }
        }
        let t = [x, G + 1, z];
        self.w.put(t[0], t[1], t[2], B::Trunk);
        if !exit {
            self.boxes.push((t, Kind::Car, self.theme));
        }
        Some(t)
    }

    // ---------- Здания ----------

    /// Лестница: ряд шагов в столбце a, рядом свободный проход b. pos переводит (ряд, шаг) в (u, v).
    fn stairs(&mut self, p: Pen, y: i32, pos: impl Fn(i32, i32) -> (i32, i32), up: bool) {
        if up {
            for i in 1..=3 {
                let (u, v) = pos(0, i);
                self.put(p, u, y - 1 + i, v, B::Stair);
                self.put(p, u, y + 3, v, B::Air);
            }
        }
    }

    fn door(&mut self, p: Pen, u: i32, y: i32, v: i32) {
        self.put(p, u, y, v, B::Door);
        self.put(p, u, y + 1, v, B::Door);
    }

    /// Секция жилого дома: лестница посередине, по квартире слева и справа на каждом этаже.
    fn section(&mut self, r: Rect, face: u8, floors: i32, wall: B, shops: bool) {
        self.build(r);
        let p = Pen::new(r, face);
        let (w, d) = if face < 2 { (r.w(), r.d()) } else { (r.d(), r.w()) };
        let cu = w / 2 - 1;
        let kind = if floors <= 2 && !shops { Kind::Village } else { Kind::Flat };
        let big = matches!(wall, B::Stucco | B::StuccoG | B::BrickY);
        let shop = shops && self.r.chance(0.6);
        let back = self.r.chance(0.5);
        let balc = [self.r.chance(0.75), self.r.chance(0.75)];
        let accent = self.r.pick(&[B::Stucco, B::BrickY, B::PanelB, wall]);
        for f in 0..=floors {
            let y = G + 1 + f * FLOOR;
            let top = f == floors;
            for u in 0..w {
                for v in 0..d {
                    let edge = u == 0 || u == w - 1 || v == 0 || v == d - 1;
                    self.put(p, u, y - 1, v, if top { if edge { wall } else { B::Roof } } else if edge { wall } else { B::Floor });
                    if top {
                        if edge {
                            self.put(p, u, y, v, wall);
                        }
                        continue;
                    }
                    let core = u == cu - 1 || u == cu + 2;
                    for h in 0..3 {
                        let face_wall = v == 0 || v == d - 1;
                        let glass = face_wall && !core && u > 0 && u < w - 1 && h >= 1 && (big || u % 2 == 1 || u % 4 == 2) && (u % 4 != 3) && u != cu && u != cu + 1;
                        let front = shop && f == 0 && v == 0 && u > 0 && u < cu - 1 && h < 2;
                        let b = if glass || front {
                            B::Glass
                        } else if edge {
                            if face_wall && (u % 4 == 3) && h == 1 { accent } else { wall }
                        } else if core {
                            B::Wallpaper
                        } else {
                            B::Air
                        };
                        self.put(p, u, y + h, v, b);
                    }
                }
            }
            if top {
                break;
            }
            // Окно на лестнице.
            self.put(p, cu, y + 1, d - 1, B::Glass);
            for (side, a, b, du) in [(0, 1, cu - 2, cu - 2), (1, cu + 3, w - 2, cu + 3)] {
                let wall_u = if side == 0 { cu - 1 } else { cu + 2 };
                let mut keep = vec![(du, 5)];
                self.home(p, wall_u, y, 5);
                let area = Rect::new(a, 1, b, d - 2);
                if shop && f == 0 && side == 0 {
                    let u = (a + b) / 2;
                    self.door(p, u, y, 0);
                    keep.push((u, 1));
                    self.shelves(p, y, Room { r: area, keep }, Kind::Shop);
                } else {
                    self.flat(p, y, Room { r: area, keep }, kind);
                    if f > 0 && balc[side] {
                        self.balcony(p, y, a, b, if back { d } else { 0 }, wall);
                    }
                }
                self.theme = Theme::Plain;
            }
        }
        self.cellar(p, w, d, cu);
        // Лестница доходит до крыши.
        let pos = |row: i32, i: i32| (cu + row, 1 + i);
        for f in -1..floors {
            self.stairs(p, G + 1 + f * FLOOR, pos, f + 1 < floors || floors > 2);
        }
        self.entry(p, cu + 1, G + 1, 0, if kind == Kind::Village { 0.3 } else { 0.35 });
        if floors > 2 && self.r.chance(0.6) {
            let u = if self.r.chance(0.5) { 1 } else { w - 2 };
            self.escape(p, u, d, floors);
        }
        if floors > 2 {
            let y = G + 1 + floors * FLOOR;
            for u in cu - 1..=cu + 2 {
                for v in 0..=6 {
                    let edge = u == cu - 1 || u == cu + 2 || v == 0 || v == 6;
                    for h in 0..3 {
                        if edge {
                            self.put(p, u, y + h, v, wall);
                        }
                    }
                    self.put(p, u, y + 3, v, B::Roof);
                }
            }
            self.door(p, cu + 1, y, 6);
        }
    }

    /// Дверь квартиры: у неё есть жилец, номер и, бывает, замок.
    fn home(&mut self, p: Pen, u: i32, y: i32, v: i32) {
        use Theme::*;
        self.theme = self.r.pick(&[Plain, Plain, Plain, Plain, Doctor, Hunter, Hoarder, Master, Drunk, Drunk, Robbed, Robbed]);
        // Ценное чаще под замком, разграбленное всегда открыто.
        let lock = match self.theme {
            Robbed => 0.0,
            Doctor | Hunter | Hoarder => 0.85,
            _ => 0.4,
        };
        self.entry(p, u, y, v, lock);
        let (x, z) = p.at(u, v);
        // Номер ставит number_flats, когда дом готов целиком.
        self.flats.insert([x, y, z], 0);
    }

    /// Номера квартир: в каждом доме свои, с 1, без повторов, снизу вверх по этажам.
    fn number_flats(&mut self) {
        let mut doors: Vec<(Option<usize>, i32, i32, i32)> = self.flats.keys().map(|c| (self.place_at(*c), c[1], c[2], c[0])).collect();
        doors.sort();
        let mut last = None;
        let mut n = 0;
        for (place, y, z, x) in doors {
            if place != last || place.is_none() {
                last = place;
                n = 0;
            }
            n += 1;
            self.flats.insert([x, y, z], n);
        }
    }

    fn entry(&mut self, p: Pen, u: i32, y: i32, v: i32, lock: f32) {
        self.door(p, u, y, v);
        if self.r.chance(lock) {
            self.put(p, u, y, v, B::Locked);
            self.put(p, u, y + 1, v, B::Locked);
        }
    }

    /// Балкон в два блока: ходовая часть и перила. С него можно перескочить на соседний.
    fn balcony(&mut self, p: Pen, y: i32, a: i32, b: i32, d: i32, wall: B) {
        let (inner, wv, s) = if d == 0 { (1, 0, -1) } else { (d - 2, d - 1, 1) };
        let doors: Vec<i32> = (a..=b).filter(|&u| (0..2).all(|h| self.look(p, u, y + h, inner) == B::Air)).collect();
        let v = wv + s;
        if doors.is_empty() || (a..=b).any(|u| (0..2).any(|k| (-1..3).any(|h| self.look(p, u, y + h, v + k * s) != B::Air))) {
            return;
        }
        // Листва не должна забить балкон.
        self.build(p.rect((a, v), (b, v + s)));
        for u in a..=b {
            self.put(p, u, y - 1, v, B::Concrete);
            self.put(p, u, y - 1, v + s, wall);
            self.put(p, u, y, v + s, B::Fence);
        }
        let u = self.r.pick(&doors);
        self.door(p, u, y, wv);
    }

    /// Пожарная лестница на задней стене до крыши.
    fn escape(&mut self, p: Pen, u: i32, d: i32, floors: i32) {
        let top = G + 1 + floors * FLOOR;
        if (1..=top).any(|y| y > G && self.look(p, u, y, d) != B::Air) {
            return;
        }
        for y in G + 1..=top {
            self.put(p, u, y, d, B::Ladder);
        }
        self.put(p, u, top, d - 1, B::Air);
    }

    /// Подвал под домом: кладовки жильцов, вход с лестницы и со двора.
    fn cellar(&mut self, p: Pen, w: i32, d: i32, cu: i32) {
        let y = G - 3;
        for u in 0..w {
            for v in 0..d {
                let edge = u == 0 || u == w - 1 || v == 0 || v == d - 1;
                let core = (u == cu - 1 || u == cu + 2) && v <= 5;
                self.put(p, u, y - 1, v, B::Concrete);
                for h in 0..3 {
                    self.put(p, u, y + h, v, if edge || core { B::Concrete } else { B::Air });
                }
                if self.look(p, u, G, v) == B::Air {
                    self.put(p, u, G, v, B::Floor);
                }
            }
        }
        // Кладовки вдоль передней стены: у каждой своя дверца.
        for (a, b) in [(1, cu - 2), (cu + 3, w - 2)] {
            for u in a..=b {
                for h in 0..3 {
                    self.put(p, u, y + h, 4, B::WoodD);
                }
                if (u - a) % 3 == 2 {
                    for v in 1..4 {
                        for h in 0..3 {
                            self.put(p, u, y + h, v, B::WoodD);
                        }
                    }
                }
            }
            for u in (a..=b).step_by(3) {
                self.entry(p, u, y, 4, 0.4);
                if self.r.chance(0.75) {
                    let b = self.r.pick(&[B::Crate, B::Shelf, B::Crate]);
                    self.loot(p, u, y, 1, b, Kind::Yard);
                }
            }
        }
        // Спуск со двора: траншея из четырёх ступеней вдоль задней стены.
        let a = 2;
        if (a..a + 5).all(|u| (0..2).all(|v| (1..3).all(|h| self.look(p, u, G + h, d + v) == B::Air) && matches!(self.look(p, u, G, d + v), B::Grass | B::Gravel | B::Walk | B::Dirt))) {
            for i in 1..=4 {
                for k in 0..=i {
                    self.put(p, a + i, G - k, d, if k == i { B::Stair } else { B::Air });
                }
            }
            self.entry(p, a + 4, y, d - 1, 0.3);
        }
    }

    /// Школа, больница, полиция: коридор вдоль здания и кабинеты по бокам.
    fn corridor(&mut self, r: Rect, face: u8, floors: i32, wall: B, kind: Kind) {
        self.build(r);
        let p = Pen::new(r, face);
        let (w, d) = if face < 2 { (r.w(), r.d()) } else { (r.d(), r.w()) };
        let c = d / 2 - 1;
        for f in 0..=floors {
            let y = G + 1 + f * FLOOR;
            for u in 0..w {
                for v in 0..d {
                    let edge = u == 0 || u == w - 1 || v == 0 || v == d - 1;
                    let top = f == floors;
                    self.put(p, u, y - 1, v, if edge { wall } else if top { B::Roof } else { B::Tile });
                    if top {
                        if edge {
                            self.put(p, u, y, v, wall);
                        }
                        continue;
                    }
                    let hall = v == c - 1 || v == c + 2;
                    for h in 0..3 {
                        let glass = (v == 0 || v == d - 1) && u % 3 != 0 && u < w - 1 && h > 0 && (kind != Kind::Flat || u % 6 != 4);
                        self.put(p, u, y + h, v, if glass { B::Glass } else if edge { wall } else if hall { B::Wallpaper } else { B::Air });
                    }
                }
            }
            if f == floors {
                break;
            }
            for (v0, v1, wv, near) in [(1, c - 2, c - 1, c - 2), (c + 3, d - 2, c + 2, c + 3)] {
                let mut u = 1;
                while u < w - 1 {
                    let mut n = self.r.range(6, 9);
                    if w - 1 - (u + n) < 6 {
                        n = w - 1 - u;
                    }
                    let end = u + n - 2 + (u + n == w - 1) as i32;
                    let du = self.r.range(u.max(5), (end + 1).min(w - 4));
                    if kind == Kind::Flat {
                        self.home(p, du, y, wv);
                    } else {
                        self.entry(p, du, y, wv, if kind == Kind::Police { 0.3 } else { 0.1 });
                    }
                    let mut keep = vec![(du, near)];
                    if f == 0 && v0 == 1 && u <= w / 2 && w / 2 <= end {
                        self.door(p, w / 2, y, 0);
                        keep.push((w / 2, 1));
                    }
                    if end + 1 < w - 1 {
                        for v in v0..=v1 {
                            for h in 0..3 {
                                self.put(p, end + 1, y + h, v, B::Wallpaper);
                            }
                        }
                    }
                    let room = Room { r: Rect::new(u, v0, end, v1), keep };
                    if kind == Kind::Flat {
                        self.flat(p, y, room, kind);
                        if f > 0 && self.r.chance(0.7) {
                            self.balcony(p, y, u, end, if v0 == 1 { 0 } else { d }, wall);
                        }
                        self.theme = Theme::Plain;
                    } else {
                        self.office(p, y, room, kind);
                    }
                    u = end + 2;
                }
            }
        }
        self.door(p, w - 1, G + 1, c);
        if kind != Kind::Flat || floors < 4 {
            self.escape(p, w - 3, d, floors);
        } else {
            // Шахта лифта в конце коридора: ствол с лестницей от первого этажа до крыши.
            for y in G + 1..=G + 1 + floors * FLOOR {
                self.put(p, w - 2, y, c + 1, B::Ladder);
                if (y - G - 1) % FLOOR == FLOOR - 1 {
                    self.put(p, w - 3, y, c + 1, wall);
                }
            }
            for f in 0..floors {
                let y = G + 1 + f * FLOOR;
                self.put(p, w - 3, y + 2, c + 1, B::Metal);
                self.put(p, w - 2, y + 2, c, B::Metal);
                self.door(p, w - 3, y, c + 1);
                for h in 0..2 {
                    self.put(p, w - 2, y + h, c, if f == 0 { B::Air } else { B::Metal });
                }
            }
            self.put(p, w - 2, G + 1, c, B::Air);
            self.put(p, w - 2, G + 2, c, B::Air);
            self.escape(p, 3, d, floors);
        }
        for f in 0..floors {
            self.stairs(p, G + 1 + f * FLOOR, |row, i| (1 + i, c + row), f + 1 < floors);
        }
    }

    /// Большой зал: магазин или склад.
    fn hall(&mut self, r: Rect, face: u8, h: i32, wall: B, kind: Kind) {
        self.build(r);
        let p = Pen::new(r, face);
        let (w, d) = if face < 2 { (r.w(), r.d()) } else { (r.d(), r.w()) };
        for u in 0..w {
            for v in 0..d {
                let edge = u == 0 || u == w - 1 || v == 0 || v == d - 1;
                self.put(p, u, G, v, if kind == Kind::Factory { B::Concrete } else { B::Tile });
                for y in 1..h {
                    let glass = if kind == Kind::Factory { edge && y == h - 2 && (u + v) % 4 != 0 } else { v == 0 && u % 5 != 0 && y < 4 };
                    self.put(p, u, G + y, v, if glass { B::Glass } else if edge { wall } else { B::Air });
                }
                self.put(p, u, G + h, v, if edge { wall } else { B::Roof });
            }
        }
        let y = G + 1;
        let m = w / 2;
        self.door(p, m, y, 0);
        self.door(p, m + 1, y, 0);
        self.door(p, 2, y, d - 1);
        self.shelves(p, y, Room { r: Rect::new(1, 1, w - 2, d - 2), keep: vec![(m, 1), (m + 1, 1), (2, d - 2)] }, kind);
    }

    /// Деревенский дом под двускатной крышей.
    fn cottage(&mut self, r: Rect, face: u8, wall: B) {
        self.build(r);
        let p = Pen::new(r, face);
        let (w, d) = if face < 2 { (r.w(), r.d()) } else { (r.d(), r.w()) };
        let y = G + 1;
        let roof = self.r.pick(&[B::RoofR, B::Roof, B::WoodD]);
        for u in 0..w {
            for v in 0..d {
                let edge = u == 0 || u == w - 1 || v == 0 || v == d - 1;
                let corner = (u == 0 || u == w - 1) && (v == 0 || v == d - 1);
                self.put(p, u, G, v, B::Floor);
                for h in 0..3 {
                    let glass = h == 1 && !corner && if v == 0 || v == d - 1 { u % 3 == 2 } else { v % 4 == 2 };
                    let b = if corner && wall == B::Wood { B::Log } else if edge && glass { B::Glass } else if edge { wall } else { B::Air };
                    self.put(p, u, y + h, v, b);
                }
                self.put(p, u, y + 3, v, B::Wood);
            }
        }
        // При нечётной глубине конёк — один ряд посередине.
        for i in 0..=(d + 1) / 2 {
            for u in -1..=w {
                for v in [i - 1, d - i] {
                    if v >= i - 1 && (0..NZ).contains(&p.at(u, v).1) {
                        self.put(p, u, y + 3 + i, v, roof);
                    }
                }
                if u == 0 || u == w - 1 {
                    for v in i..d - i {
                        if self.look(p, u, y + 3 + i, v) == B::Air {
                            self.put(p, u, y + 3 + i, v, wall);
                        }
                    }
                }
            }
        }
        let u = self.r.range(2, w - 2);
        self.door(p, u, y, 0);
        self.flat(p, y, Room { r: Rect::new(1, 1, w - 2, d - 2), keep: vec![(u, 1)] }, Kind::Village);
    }

    /// Сарай, гараж или контейнер с одной дверью.
    fn shed(&mut self, r: Rect, face: u8, wall: B, kind: Kind) {
        self.build(r);
        let p = Pen::new(r, face);
        let (w, d) = if face < 2 { (r.w(), r.d()) } else { (r.d(), r.w()) };
        for u in 0..w {
            for v in 0..d {
                let edge = u == 0 || u == w - 1 || v == 0 || v == d - 1;
                self.put(p, u, G, v, B::Concrete);
                for h in 1..4 {
                    self.put(p, u, G + h, v, if h == 3 { if kind == Kind::Factory { wall } else { B::Roof } } else if edge { wall } else { B::Air });
                }
            }
        }
        self.door(p, w / 2, G + 1, 0);
        let b = if kind == Kind::Garage { B::Locker } else { B::Crate };
        self.loot(p, 1, G + 1, d - 2, b, kind);
        if w > 4 {
            self.loot(p, w - 2, G + 1, d - 2, B::Shelf, kind);
        }
    }

    // ---------- Комнаты ----------

    fn flat(&mut self, p: Pen, y: i32, room: Room, kind: Kind) {
        let mut done: Vec<Room> = vec![];
        let mut todo = vec![room];
        while let Some(rm) = todo.pop() {
            let (w, d) = (rm.r.w(), rm.r.d());
            let wide = w > d || (w == d && self.r.chance(0.5));
            let len = w.max(d);
            let cut: Vec<i32> = (2..len - 2)
                .map(|i| if wide { rm.r.x0 + i } else { rm.r.z0 + i })
                .filter(|&c| rm.keep.iter().all(|k| (if wide { k.0 } else { k.1 }) != c))
                .collect();
            if len < 6 || w * d < 18 || cut.is_empty() {
                done.push(rm);
                continue;
            }
            let c = self.r.pick(&cut);
            let (mut a, mut b) = (rm.clone(), rm.clone());
            let at = if wide { self.r.range(rm.r.z0, rm.r.z1 + 1) } else { self.r.range(rm.r.x0, rm.r.x1 + 1) };
            for i in 0..if wide { d } else { w } {
                for h in 0..3 {
                    let (u, v) = if wide { (c, rm.r.z0 + i) } else { (rm.r.x0 + i, c) };
                    self.put(p, u, y + h, v, B::Wallpaper);
                }
            }
            if wide {
                a.r.x1 = c - 1;
                b.r.x0 = c + 1;
                self.door(p, c, y, at);
                a.keep.push((c - 1, at));
                b.keep.push((c + 1, at));
            } else {
                a.r.z1 = c - 1;
                b.r.z0 = c + 1;
                self.door(p, at, y, c);
                a.keep.push((at, c - 1));
                b.keep.push((at, c + 1));
            }
            a.keep.retain(|k| a.r.has(k.0, k.1));
            b.keep.retain(|k| b.r.has(k.0, k.1));
            todo.push(a);
            todo.push(b);
        }
        done.sort_by_key(|r| r.r.w() * r.r.d());
        let n = done.len();
        for (i, rm) in done.into_iter().enumerate() {
            let role = if n == 1 { 4 } else if i == 0 { 0 } else if i == n - 1 { 2 } else if i == 1 { 1 } else { 3 };
            let set: &[(B, f32)] = match role {
                0 => &[(B::Bath, 1.0), (B::MedBox, 0.7)],
                1 => &[(B::Fridge, 1.0), (B::Cabinet, 1.0), (B::Cabinet, 0.6), (B::Table, 0.8)],
                2 => &[(B::Sofa, 1.0), (B::Tv, 0.8), (B::Shelf, 0.8), (B::Table, 0.5), (B::Wardrobe, 0.4)],
                3 => &[(B::Bed, 1.0), (B::Wardrobe, 0.9), (B::Shelf, 0.3)],
                _ => &[(B::Bed, 1.0), (B::Fridge, 1.0), (B::Cabinet, 0.8), (B::Table, 0.7)],
            };
            if role < 2 {
                for u in rm.r.x0..=rm.r.x1 {
                    for v in rm.r.z0..=rm.r.z1 {
                        self.put(p, u, y - 1, v, B::Tile);
                    }
                }
            }
            let more: &[(B, f32)] = match (self.theme, role) {
                (Theme::Doctor, 0..=2) => &[(B::MedBox, 1.0), (B::MedBox, 0.5)],
                (Theme::Hunter, 2 | 4) => &[(B::Locker, 1.0)],
                (Theme::Hoarder, 1 | 3 | 4) => &[(B::Shelf, 1.0), (B::Shelf, 0.8), (B::Crate, 0.7)],
                (Theme::Master, 2..=4) => &[(B::Crate, 1.0), (B::Crate, 0.6)],
                _ => &[],
            };
            for &(b, chance) in more.iter().chain(set) {
                if self.r.chance(chance * if self.theme == Theme::Robbed { 0.6 } else { 1.0 }) {
                    self.furnish(p, y, &rm, b, kind);
                }
            }
        }
    }

    fn office(&mut self, p: Pen, y: i32, rm: Room, kind: Kind) {
        let set: &[(B, f32)] = match kind {
            Kind::Hospital => &[(B::Bed, 1.0), (B::Bed, 0.8), (B::MedBox, 0.9), (B::Cabinet, 0.5)],
            Kind::Police => &[(B::Table, 1.0), (B::Locker, 0.5), (B::Cabinet, 0.6), (B::Shelf, 0.4)],
            _ => &[(B::Table, 1.0), (B::Table, 1.0), (B::Table, 0.8), (B::Shelf, 0.7), (B::Cabinet, 0.5)],
        };
        for &(b, chance) in set {
            if self.r.chance(chance) {
                self.furnish(p, y, &rm, b, kind);
            }
        }
    }

    fn shelves(&mut self, p: Pen, y: i32, rm: Room, kind: Kind) {
        let r = rm.r;
        for u in (r.x0 + 1..r.x1).step_by(3) {
            for v in r.z0 + 2..r.z1 - 1 {
                if (v - r.z0) % 8 == 7 || rm.keep.contains(&(u, v)) {
                    continue;
                }
                // Почти всё давно вынесли: обыскать можно каждую четвёртую полку.
                if self.r.chance(0.24) {
                    self.loot(p, u, y, v, if kind == Kind::Factory { B::Crate } else { B::Shelf }, kind);
                } else if kind != Kind::Factory || self.r.chance(0.35) {
                    self.put(p, u, y, v, B::Wood);
                }
            }
        }
    }

    /// Ставит мебель к стене так, чтобы комната оставалась проходимой.
    fn furnish(&mut self, p: Pen, y: i32, rm: &Room, b: B, kind: Kind) {
        let r = rm.r;
        for _ in 0..12 {
            let (u, v) = (self.r.range(r.x0, r.x1 + 1), self.r.range(r.z0, r.z1 + 1));
            let wall = u == r.x0 || u == r.x1 || v == r.z0 || v == r.z1;
            let mut spots = vec![(u, v)];
            if matches!(b, B::Bed | B::Sofa | B::Bath) {
                spots.push(if u == r.x0 || u == r.x1 { (u, v + 1) } else { (u + 1, v) });
            }
            let ok = |c: &Self, s: &(i32, i32)| r.has(s.0, s.1) && !rm.keep.contains(s) && c.look(p, s.0, y, s.1) == B::Air;
            if !(wall || b == B::Table) || !spots.iter().all(|s| ok(self, s)) {
                continue;
            }
            // Все свободные клетки по-прежнему связаны.
            let mut open: Vec<(i32, i32)> = (r.x0..=r.x1).flat_map(|a| (r.z0..=r.z1).map(move |c| (a, c))).filter(|s| !spots.contains(s) && self.look(p, s.0, y, s.1) == B::Air).collect();
            let mut q = vec![rm.keep.first().copied().unwrap_or((r.x0, r.z0))];
            open.retain(|s| *s != q[0]);
            while let Some(s) = q.pop() {
                for n in [(1, 0), (-1, 0), (0, 1), (0, -1)].map(|(a, c)| (s.0 + a, s.1 + c)) {
                    if let Some(i) = open.iter().position(|o| *o == n) {
                        open.swap_remove(i);
                        q.push(n);
                    }
                }
            }
            if !open.is_empty() {
                continue;
            }
            // К каждому ящику, новому и прежним, остаётся подход вплотную.
            let side = |s: (i32, i32)| [(1, 0), (-1, 0), (0, 1), (0, -1)].map(|(a, c)| (s.0 + a, s.1 + c));
            let free = |n: &(i32, i32)| r.has(n.0, n.1) && !spots.contains(n) && self.look(p, n.0, y, n.1) == B::Air;
            let shut = |s: (i32, i32)| !side(s).iter().any(free);
            let old = spots.iter().flat_map(|s| side(*s)).filter(|n| r.has(n.0, n.1) && self.look(p, n.0, y, n.1).loot());
            if (b.loot() && shut(spots[0])) || old.into_iter().any(shut) {
                continue;
            }
            let tall = matches!(b, B::Fridge | B::Wardrobe | B::Shelf);
            for s in &spots {
                self.put(p, s.0, y, s.1, b);
                if tall {
                    self.put(p, s.0, y + 1, s.1, b);
                }
            }
            if b.loot() {
                let (x, z) = p.at(u, v);
                self.boxes.push(([x, y, z], kind, self.theme));
            }
            return;
        }
    }

    // ---------- Старт и выход ----------

    fn finish(&mut self) {
        // Начало в многоэтажке подальше от реки, машина у стены на другом берегу.
        let far = |c: &Self, p: &Place| ((p.r.x0 + p.r.x1) / 2 - c.river[p.r.z0 as usize]).abs();
        let mut flats: Vec<usize> = (0..self.places.len()).filter(|&i| self.places[i].kind == Kind::Flat && self.places[i].floors >= 4 && far(self, &self.places[i]) > 30).collect();
        if flats.is_empty() {
            flats = (0..self.places.len()).filter(|&i| self.places[i].floors >= 2).collect();
        }
        // Выгоревший этаж не подходит: пола там нет.
        let mut spots = vec![];
        while spots.is_empty() {
            let i = self.r.pick(&flats);
            let (r, f) = (self.places[i].r, self.places[i].floors);
            let y = G + 1 + FLOOR * self.r.range(1, f.min(4));
            for x in r.x0 + 1..r.x1 {
                for z in r.z0 + 1..r.z1 {
                    if self.w.stand([x, y, z]) && self.w.get([x, y, z]) == B::Air && matches!(self.w.get([x, y - 1, z]), B::Floor | B::Tile) {
                        spots.push([x, y, z]);
                    }
                }
            }
        }
        self.start = self.r.pick(&spots);
        let s = self.start;
        let side = s[0] < self.river[s[2] as usize];
        let mut best = (0, None);
        for _ in 0..9000 {
            let (x, z) = (self.r.range(A + 5, E - 9), self.r.range(A + 5, E - 9));
            let rim = (x - A).min(z - A).min(E - x).min(E - z);
            let d = (x - s[0]).abs() + (z - s[2]).abs();
            if rim > 24 || self.wet(x, z, 10) || (x < self.river[z as usize]) == side || !matches!(self.w.get([x, G, z]), B::Asphalt | B::Mark) {
                continue;
            }
            let clear = (-2..=5).all(|a| (-2..=5).all(|b| self.w.get([x + a, G + 1, z + b]) == B::Air));
            if clear && d > best.0 && d < 2 * NX {
                best = (d, Some((x, z)));
            }
        }
        if let Some((x, z)) = best.1 {
            self.car = self.park(x, z, true, true).unwrap_or([x, G + 1, z]);
        }
    }

    /// Блок принадлежит машине, на которой можно уехать.
    pub fn at_car(&self, c: Cell) -> bool {
        let k = self.car;
        (0..2).contains(&(c[0] - k[0])) && (0..4).contains(&(c[2] - k[2])) && (0..2).contains(&(c[1] - k[1]))
    }
    pub fn place_at(&self, c: Cell) -> Option<usize> {
        self.places.iter().position(|p| p.r.has(c[0], c[2]))
    }
    pub fn district(&self, x: i32, z: i32) -> &'static str {
        if self.wet(x, z, 3) {
            return "Вода";
        }
        if !(A - 6..=E + 6).contains(&x) || !(A - 6..=E + 6).contains(&z) {
            let near = self.blocks.iter().any(|b| b.1 == District::Hamlet && x > b.0.x0 - 8 && x < b.0.x1 + 8 && z > b.0.z0 - 8 && z < b.0.z1 + 8);
            return if near { "Деревня" } else { "Лес" };
        }
        let gap = |r: &Rect| (r.x0 - x).max(x - r.x1).max(0) + (r.z0 - z).max(z - r.z1).max(0);
        self.blocks.iter().min_by_key(|b| gap(&b.0)).map_or("", |b| b.1.name())
    }
    pub fn river_x(&self, z: i32) -> i32 {
        self.river[z.clamp(0, NZ - 1) as usize]
    }
}

/// Расстояние до ближайшей отмеченной клетки обходом вширь, не больше max.
fn spread_from(on: &[bool], max: u8) -> Vec<u8> {
    let mut d: Vec<u8> = on.iter().map(|&w| if w { 0 } else { max }).collect();
    let mut q: std::collections::VecDeque<usize> = (0..on.len()).filter(|&i| on[i]).collect();
    while let Some(i) = q.pop_front() {
        let k = d[i] + 1;
        let (x, z) = (i as i32 % NX, i as i32 / NX);
        for (a, b) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let (x, z) = (x + a, z + b);
            if (0..NX).contains(&x) && (0..NZ).contains(&z) {
                let n = (z * NX + x) as usize;
                if k < d[n] {
                    d[n] = k;
                    q.push_back(n);
                }
            }
        }
    }
    d
}

/// Середина мира.
const C: i32 = NX / 2;

/// На каком берегу больше места для центра.
fn base_side(river: &[i32]) -> bool {
    river.iter().sum::<i32>() / river.len() as i32 > NX / 2
}
