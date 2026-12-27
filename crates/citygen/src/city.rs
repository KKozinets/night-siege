//! Город целиком: рельеф и вода, окрестности, дома с комнатами и мебелью, старт и машина.
//! Улицы и кварталы лежат в roads.rs, застройка кварталов в quarters.rs.
use crate::army::Base;
use crate::autos::Auto;
use crate::houses::*;
use crate::roads::*;
use crate::villa::Villa;
use std::{hash::Hash, sync::Mutex};
use world::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, serde::Serialize, serde::Deserialize)]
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
    /// Войсковая часть.
    Army,
    // Особенные здания из civic: у каждого своя добыча.
    Station,
    Mall,
    Bank,
    /// Автосервис.
    Service,
    Post,
    /// Баня.
    Bath,
    Museum,
    Circus,
    /// Элеватор.
    Grain,
    /// Бизнес-центр.
    Office,
    /// Следственный изолятор.
    Jail,
}

/// Кто жил в квартире: от этого зависит мебель и добыча.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, serde::Serialize, serde::Deserialize)]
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
    /// Зажиточная семья: полный холодильник и аптечка.
    Rich,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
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

#[derive(Clone, Copy, Debug, Hash)]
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

/// Вещь, которую не сложить из блоков: клиент рисует её деталями поверх них.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Fitting {
    /// Табличка с названием части. Клетка — перед забором, посередине таблички.
    Sign,
    /// Колёса, башня и фары. Клетка — середина носа машины.
    Btr,
    Truck,
    /// Вывеска здания. Клетка — перед стеной, посередине вывески.
    Board(crate::Civic),
    /// Часы на башне. Клетка — перед стеной, середина циферблата.
    Clock,
    // Всё, что ниже, развешивает `signs`, текст отдаёт `City::words`. Клетка — перед стеной, у надписи с меньшей координатой.
    /// Табличка с улицей и номером, две клетки: номер места.
    Plate(u32),
    /// Вывеска магазина: строка `SHOPS` и длина в клетках.
    Shop(u8, u8),
    /// Название здания над входом: номер места, длина и высота в клетках.
    Title(u32, u8, u8),
    /// Надпись краской, четыре клетки на две: номер текста и этаж гнезда, 0 — надпись не о гнезде.
    Scrawl(u8, u8),
    /// Щит с названием деревни у съезда, пять клеток: номер деревни. Висит на своей доске.
    Village(u8),
}

/// Здание, которое улей и карта называют по имени.
#[derive(Clone, Debug, Hash)]
pub struct Place {
    pub r: Rect,
    pub kind: Kind,
    pub floors: i32,
    pub name: String,
}

#[derive(Clone)]
pub struct City {
    pub w: World,
    pub size: Size,
    pub boxes: Vec<(Cell, Kind, Theme)>,
    /// Входные двери квартир: номер.
    pub flats: Map<Cell, u32>,
    pub places: Vec<Place>,
    pub blocks: Vec<(Rect, District)>,
    /// Достаток кварталов по номерам из blocks: 0 бедный, 1 обычный, 2 богатый.
    pub grade: Vec<u8>,
    /// Середины мостов.
    pub bridges: Vec<Cell>,
    /// Все мосты через реку в городе, и разрушенные тоже: середина и вид. В bridges только целые.
    pub spans: Vec<(Cell, Bridge)>,
    pub start: Cell,
    pub car: Cell,
    /// Записки в ящиках: текст и место, о котором речь.
    pub notes: Map<Cell, (String, Option<Cell>)>,
    pub nests: Vec<Cell>,
    /// По домам: запертые квартиры и места, где может лежать ключ.
    pub hiding: Vec<crate::Hiding>,
    /// Проёмы, которые откроет только взрывчатка.
    pub sealed: Vec<Cell>,
    /// Ящики за ними и за железными дверями на замке: ничего, без чего не обойтись, туда не кладут.
    pub guarded: Set<Cell>,
    /// Ворота в карантинной стене на концах шоссе.
    pub gates: Vec<Cell>,
    /// Что клиент дорисовывает поверх блоков: вещь, её клетка и куда она смотрит (0 север, 1 юг, 2 запад, 3 восток).
    pub fittings: Vec<(Fitting, Cell, u8)>,
    /// Брошенные машины и та, на которой уезжают.
    pub cars: Vec<Auto>,
    /// Следы катастрофы: что случилось и где. Клетка — ящик, который там стоит.
    pub events: Vec<(crate::Event, Cell)>,
    /// Лётное поле войсковой части: самолёт, полоса и всё, что нужно для побега.
    pub field: crate::Field,
    /// Комнаты жилья по назначению: по ним расставляют вещи и проверяют планировки.
    pub rooms: Vec<crate::Chart>,
    pub(crate) river: Vec<i32>,
    /// Расстояние до воды, не больше 60; 0 в воде.
    shore: Vec<u8>,
    /// Столбцы под зданиями и балконами: туда не растёт листва.
    built: Vec<bool>,
    /// Плоский план: улицы и кварталы.
    pub(crate) plan: Plan,
    /// Занято домом, его двором и подходом к двери.
    pub(crate) busy: Vec<bool>,
    /// Магазины без вывесок, пока город строится.
    pub(crate) shops: Vec<crate::signs::Shop>,
    /// Торцы домов, пока город строится.
    pub(crate) sides: Vec<Side>,
    pub(crate) core: (i32, i32),
    /// Сколько парков уже разбито: следующий будет другим.
    pub(crate) parks: i32,
    pub(crate) theme: Theme,
    /// Достаток квартала, который сейчас застраивается.
    pub(crate) rich: u8,
    /// Прошлый частный дом: соседний будет другим.
    pub(crate) last: Villa,
    pub(crate) r: Rng,
}

/// Чертёж здания: u вдоль фасада, v вглубь от улицы.
#[derive(Clone, Copy)]
pub(crate) struct Pen {
    x: i32,
    z: i32,
    face: u8,
    /// Ширина минус один, если чертёж отражён: левое становится правым.
    flip: Option<i32>,
}
impl Pen {
    /// Тот же чертёж в зеркале; w — ширина по фасаду.
    pub(crate) fn mirror(self, w: i32) -> Self {
        Pen { flip: Some(w - 1), ..self }
    }
    /// face: 0 фасад на север, 1 юг, 2 запад, 3 восток.
    pub(crate) fn new(r: Rect, face: u8) -> Self {
        let (x, z) = match face {
            0 => (r.x0, r.z0),
            1 => (r.x1, r.z1),
            2 => (r.x0, r.z1),
            _ => (r.x1, r.z0),
        };
        Pen { x, z, face, flip: None }
    }
    pub(crate) fn at(self, u: i32, v: i32) -> (i32, i32) {
        let u = self.flip.map_or(u, |w| w - u);
        match self.face {
            0 => (self.x + u, self.z + v),
            1 => (self.x - u, self.z - v),
            2 => (self.x + v, self.z - u),
            _ => (self.x - v, self.z + u),
        }
    }
    pub(crate) fn rect(self, a: (i32, i32), b: (i32, i32)) -> Rect {
        let (p, q) = (self.at(a.0, a.1), self.at(b.0, b.1));
        Rect::new(p.0.min(q.0), p.1.min(q.1), p.0.max(q.0), p.1.max(q.1))
    }
}

/// Размер города. Город занимает середину мира, вокруг леса и деревни; мир у всех размеров один.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug, Default, serde::Serialize, serde::Deserialize)]
pub enum Size {
    Small,
    #[default]
    Medium,
    Large,
}
pub const SIZES: [Size; 3] = [Size::Small, Size::Medium, Size::Large];
impl Size {
    /// Сторона города в блоках.
    pub fn side(self) -> i32 {
        [512, 640, 768][self as usize]
    }
    /// Где город начинается и где кончается, и по x, и по z.
    pub fn lo(self) -> i32 {
        C - self.side() / 2
    }
    pub fn hi(self) -> i32 {
        C + self.side() / 2
    }
    /// Во сколько раз город шире обычного. Числа генератора заданы для обычного.
    pub fn scale(self) -> f32 {
        self.side() as f32 / Size::Medium.side() as f32
    }
    /// Длина n обычного города в этом.
    pub(crate) fn fit(self, n: i32) -> i32 {
        n * self.side() / Size::Medium.side()
    }
    /// Во сколько раз больше обычного площадь, а с ней и число зомби.
    pub fn share(self) -> f32 {
        self.scale() * self.scale()
    }
    pub fn name(self) -> &'static str {
        ["Небольшой", "Обычный", "Большой"][self as usize]
    }
}
/// Половина ширины реки.
pub(crate) const RW: i32 = 10;

impl City {
    /// Город обычного размера.
    pub fn new(seed: u64) -> Self {
        City::sized(seed, Size::default())
    }
    pub fn sized(seed: u64, size: Size) -> Self {
        let r = Rng::new(seed);
        let w = World::empty();
        let mut c = City { w, size, boxes: vec![], flats: Map::default(), places: vec![], blocks: vec![], grade: vec![], rich: 1, bridges: vec![], spans: vec![], start: [0; 3], car: [0; 3], notes: Map::default(), nests: vec![], hiding: vec![], sealed: vec![], guarded: Set::default(), gates: vec![], fittings: vec![], cars: vec![], events: vec![], field: crate::Field::default(), rooms: vec![], river: vec![], shore: vec![], built: vec![false; (NX * NZ) as usize], plan: Plan::new(), busy: vec![false; (NX * NZ) as usize], shops: vec![], sides: vec![], core: (0, 0), parks: 0, theme: Theme::Plain, last: Villa::Dacha, r };
        let river = River { base: C as f32 + (c.r.range(NX * 2 / 5, NX * 3 / 5) - C) as f32 * size.scale(), p: [c.r.f() * 6.3, c.r.f() * 6.3] };
        let bones = Bones::new(&mut c.r, &river, size);
        c.plan.enclose(&bones.ring);
        let (farms, base) = c.ground(&river, &bones);
        c.network(bones);
        c.quarters();
        c.country(&farms, &base);
        c.lanes(&farms, &base);
        c.apart(0, 0, City::fleet);
        c.number_houses();
        c.number_flats();
        let (mut told, traces) = c.stories();
        c.army_notes(&base);
        told.extend(c.events());
        told.extend(c.clues(&traces));
        c.letters(told);
        c.entries();
        c.finish();
        c.climbs();
        c.hatches();
        c.ledges();
        c.halls();
        c.bloom();
        c.signs();
        c.bars();
        c.apart(1, 0, City::locks);
        c.relics(&base);
        c.tops();
        c.scenes();
        // Листки, которым не хватило текста.
        c.notes.retain(|_, page| !page.0.is_empty());
        // Разметка стройки больше не нужна.
        (c.built, c.busy) = (vec![], vec![]);
        c.plan.fold();
        c
    }

    /// Готовый город партии. Его строят один раз: сервер и клиент одиночной партии живут в одном процессе
    /// и делят его блоки, своё у каждого только то, что изменилось. Заодно второй старт того же города не ждёт.
    pub fn shared(seed: u64, size: Size) -> Self {
        static LAST: Mutex<Option<((u64, Size), City)>> = Mutex::new(None);
        // Замок держится всю стройку: второй ждёт готового города, а не строит такой же рядом.
        let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((s, c)) = &*last
            && *s == (seed, size) {
                return c.clone();
            }
        // Прошлый город освобождается до стройки нового.
        *last = None;
        let mut c = City::sized(seed, size);
        c.w.settle();
        last.insert(((seed, size), c)).1.clone()
    }

    /// Сверка всего, что в городе постоянно, кроме блоков: у них своя (`World::digest`), и они в партии меняются.
    /// По ней сохранение узнаёт, что генератор изменился или что партия поменяла в городе то, о чём сохранение не знает.
    pub fn digest(&self, d: &mut Digest) {
        // Без «..»: новое поле города заставит решить, постоянное ли оно. Если в партии оно меняется, его надо сохранять в crates/save.
        // built, busy, shops, sides, rich и parks нужны только стройке, дальше их никто не читает. rooms следует из блоков.
        let City { w: _, size, boxes, flats, places, blocks, grade, rich: _, bridges, spans, start, car, notes: _, nests, hiding, sealed, guarded, gates, fittings, cars, events, field, rooms: _, river, shore, built: _, plan, busy: _, shops: _, sides: _, parks: _, core, theme, last: _, r } = self;
        let mut flats: Vec<_> = flats.iter().collect();
        flats.sort();
        (boxes, flats, places, blocks, grade, bridges, spans, start, car).hash(d);
        (nests, gates, fittings, cars, events, field, river, shore, core, theme, r.0).hash(d);
        let mut guarded: Vec<_> = guarded.iter().collect();
        guarded.sort();
        (hiding, sealed, guarded).hash(d);
        plan.digest(d);
        // У обычного города сверка прежняя.
        if *size != Size::default() {
            size.hash(d);
        }
    }

    pub(crate) fn put(&mut self, p: Pen, u: i32, y: i32, v: i32, b: B) {
        let (x, z) = p.at(u, v);
        self.w.put(x, y, z, b);
    }
    pub(crate) fn look(&self, p: Pen, u: i32, y: i32, v: i32) -> B {
        let (x, z) = p.at(u, v);
        self.w.get([x, y, z])
    }
    pub(crate) fn loot(&mut self, p: Pen, u: i32, y: i32, v: i32, b: B, k: Kind) {
        let (x, z) = p.at(u, v);
        self.w.put(x, y, z, b);
        self.boxes.push(([x, y, z], k, self.theme));
    }
    pub(crate) fn wet(&self, x: i32, z: i32, gap: i32) -> bool {
        let i = z.clamp(0, NZ - 1) * NX + x.clamp(0, NX - 1);
        self.shore[i as usize] as i32 <= gap.max(0)
    }
    /// Здание заняло участок.
    pub(crate) fn build(&mut self, r: Rect) {
        for z in r.z0.max(0)..=r.z1.min(NZ - 1) {
            for x in r.x0.max(0)..=r.x1.min(NX - 1) {
                self.built[(z * NX + x) as usize] = true;
            }
        }
    }
    pub(crate) fn roofed(&self, x: i32, z: i32) -> bool {
        inside([x, 0, z]) && self.built[(z * NX + x) as usize]
    }
    /// Место свободно от реки и построек.
    pub(crate) fn free(&self, r: Rect) -> bool {
        r.x0 > 5 && r.z0 > 5 && r.x1 < NX - 6 && r.z1 < NZ - 6 && (r.z0..=r.z1).all(|z| (r.x0..=r.x1).all(|x| !self.wet(x, z, 4) && self.w.get([x, G + 1, z]) == B::Air && self.w.get([x, G, z]) != B::Air))
    }

    /// Расстояние до города и части: улиц, кварталов, железной дороги, забора. Не больше max.
    fn town(&self, max: u8, base: &Base) -> Vec<u8> {
        let on: Vec<bool> = (0..NX * NZ).map(|i| self.plan.inner[i as usize] || self.plan.part[i as usize] != Part::None || self.w.get([i % NX, G, i / NX]) == B::Rail || base.near(i % NX, i / NX, 0)).collect();
        spread_from(&on, max)
    }

    /// Рельеф и вода. Возвращает участки деревень вдоль шоссе и место войсковой части.
    fn ground(&mut self, river: &River, bones: &Bones) -> (Vec<Rect>, Base) {
        let (a, e) = (self.size.lo(), self.size.hi());
        let p: Vec<f32> = (0..12).map(|_| self.r.f() * 6.3).collect();
        self.river = (0..NZ).map(|z| river.x(z as f32) as i32).collect();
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
        // Шоссе: магистрали, которые продолжаются до карантинной стены.
        let g = bones.gates;
        let (hx, hz) = ([g[0], g[1]], [g[2], g[3]]);
        self.gates = vec![[hx[0], G + 1, 1], [hx[1], G + 1, NZ - 2], [1, G + 1, hz[0]], [NX - 2, G + 1, hz[1]]];
        // Деревни и хутора у шоссе.
        let mut farms: Vec<Rect> = vec![];
        for (k, g) in self.gates.clone().into_iter().enumerate() {
            for side in [-1, 1] {
                let d = self.r.range(48, (a - 74).max(60));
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
        let base = self.army_site(&water, &mut farms);
        // Озёра с неровным берегом, подальше от деревень, части и шоссе.
        let mut lakes = 0;
        for _ in 0..300 {
            let (x, z, r) = (self.r.range(40, NX - 40), self.r.range(40, NZ - 40), self.r.range(14, 34));
            let out = x + r + 14 < a || x - r - 14 > e || z + r + 14 < a || z - r - 14 > e;
            let road = hx.iter().any(|h| (h - x).abs() < r + 16) || hz.iter().any(|h| (h - z).abs() < r + 16);
            let farm = farms.iter().chain(&base.lands()).any(|f| x + r + 8 > f.x0 && x - r - 8 < f.x1 && z + r + 8 > f.z0 && z - r - 8 < f.z1);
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
                let city = (a - 3..=e + 3).contains(&x) && (a - 3..=e + 3).contains(&z);
                let road = (z < C && (x - hx[0]).abs() < 9) || (z > C && (x - hx[1]).abs() < 9) || (x < C && (z - hz[0]).abs() < 9) || (x > C && (z - hz[1]).abs() < 9);
                flat[at(x, z)] = city || road || water[at(x, z)] || base.near(x, z, 6) || farms.iter().any(|f| x >= f.x0 - 3 && x <= f.x1 + 3 && z >= f.z0 - 3 && z <= f.z1 + 3) || x < 6 || z < 6 || x > NX - 7 || z > NZ - 7;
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
            // До самой объездной.
            let step = |s: i32| [(g[0], s), (g[0], NZ - 1 - s), (s, g[2]), (NX - 1 - s, g[2])][k];
            let len = (0..NX / 2).find(|&s| self.plan.inner(step(s).0, step(s).1)).unwrap_or(a);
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
        (farms, base)
    }

    /// Всё за чертой города: деревни, поля, лес, избушки, войсковая часть.
    fn country(&mut self, farms: &[Rect], base: &Base) {
        let (a, e) = (self.size.lo(), self.size.hi());
        let names = crate::lanes::VILLAGES.map(|v| v.0);
        // Одна деревня из четырёх — дачный посёлок побогаче, ещё в одной почти никого не осталось.
        let shift = self.r.range(0, 4) as usize;
        for (i, f) in farms.iter().enumerate() {
            self.blocks.push((*f, District::Hamlet));
            self.rich = [2, 1, 0, 1][(i + shift) % 4];
            self.grade.push(self.rich);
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
        self.rich = 1;
        // Поля рядом с деревнями.
        for f in farms {
            for (x0, x1) in [(f.x0 - 34, f.x0 - 6), (f.x1 + 6, f.x1 + 34)] {
                for x in x0.max(4)..x1.min(NX - 4) {
                    for z in f.z0..=f.z1 {
                        if base.near(x, z, 6) {
                            continue;
                        }
                        let t = self.ground_at(x, z);
                        if self.w.get([x, t, z]) == B::Grass && self.w.get([x, t + 1, z]) == B::Air && (!(a - 4..=e + 4).contains(&x) || !(a - 4..=e + 4).contains(&z)) {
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
            let r = Rect::new(x, z, x + self.r.range(10, 13), z + self.r.range(9, 12));
            let near = Rect::new(r.x0 - 3, r.z0 - 3, r.x1 + 3, r.z1 + 3);
            if (x > a - 16 && x < e + 4 && z > a - 16 && z < e + 4) || !self.free(near) || (near.x0..=near.x1).any(|x| (near.z0..=near.z1).any(|z| base.near(x, z, 8))) || (near.x0..=near.x1).any(|x| (near.z0..=near.z1).any(|z| self.w.get([x, G, z]) != B::Grass)) {
                continue;
            }
            huts += 1;
            let wall = self.r.pick(&[B::Wood, B::WoodD]);
            let face = self.r.range(0, 4) as u8;
            self.cottage(r, face, wall);
            self.name(r, Kind::Village, 1, "избушка в лесу", "опушка");
        }
        self.army(base);
        // Лес начинается сразу за объездной: густота меняется пятнами, на холмах ели.
        let near = self.town(12, base);
        let p = [self.r.f() * 6.3, self.r.f() * 6.3];
        // У карантинной стены лес вырублен: с ветвей на неё перебирались бы.
        for z in (12..NZ - 14).step_by(3) {
            for x in (12..NX - 14).step_by(3) {
                if near[(z * NX + x) as usize] < 7 {
                    continue;
                }
                let thick = 0.36 + 0.3 * math::sin(x as f32 * 0.021 + p[0]) * math::cos(z as f32 * 0.024 + p[1]);
                if !self.r.chance(thick) {
                    continue;
                }
                let (x, z) = (x + self.r.range(0, 3), z + self.r.range(0, 3));
                // Сюда оттащат хлам с полосы. Над самой полосой ветвей нет.
                if self.field.junk.iter().any(|j| j.aside(2).has(x, z)) || base.near(x, z, 4) {
                    continue;
                }
                let t = self.ground_at(x, z);
                let clear = (-1..=1).all(|a| (-1..=1).all(|b| self.w.get([x + a, t + 1, z + b]).pass() && !matches!(self.w.get([x + a, t + 3, z + b]), B::Log)));
                if !matches!(self.w.get([x, t, z]), B::Grass | B::Moss) || !clear || self.wet(x, z, 2) || self.by_door(x, t + 1, z, 2) {
                    continue;
                }
                // Нижние ветви ели шире и ниже: у входа и у забора растёт только лиственное.
                let fence = (-3..=3).any(|a| (-3..=3).any(|b| matches!(self.w.get([x + a, t + 1, z + b]), B::Fence | B::Iron | B::Picket | B::Profile)));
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

    pub(crate) fn name(&mut self, r: Rect, kind: Kind, floors: i32, what: &str, street: &str) {
        // Номер допишет number_houses, когда на улице появятся все дома.
        self.places.push(Place { r, kind, floors, name: format!("{what}, {street}") });
    }

    /// Ряд участков; face говорит, куда выходят калитки.
    fn lots(&mut self, r: Rect, face: u8, street: &str) {
        {
            let mut u = 0;
            while r.w() - u >= 18 {
                // Чем богаче посёлок, тем шире участки.
                let mut w = [self.r.range(18, 23), self.r.range(20, 26), self.r.range(24, 30)][self.rich.min(2) as usize].min(r.w() - u);
                if r.w() - u - w < 18 {
                    w = (r.w() - u).min(29);
                }
                let lot = Rect::new(r.x0 + u, r.z0, r.x0 + u + w - 1, r.z1);
                if self.free(lot) {
                    self.homestead(lot, face, street);
                }
                u += w;
            }
        }
    }

    /// Участок с частным домом. Какой дом, решают достаток, место и случай, соседи обычно разные.
    pub(crate) fn homestead(&mut self, lot: Rect, face: u8, street: &str) {
        self.apart(lot.x0, lot.z0, |c| c.settle_lot(lot, face, street));
    }
    fn settle_lot(&mut self, lot: Rect, face: u8, street: &str) {
        if self.odd_house(lot, face, street) {
            return;
        }
        let p = Pen::new(lot, face);
        let (lw, ld) = if face < 2 { (lot.w(), lot.d()) } else { (lot.d(), lot.w()) };
        let rich = self.rich.min(2) as usize;
        let mut style = self.r.pick([
            &[Villa::Log, Villa::Log, Villa::Log, Villa::Log, Villa::Dacha, Villa::Dacha, Villa::Brick],
            &[Villa::Log, Villa::Log, Villa::Brick, Villa::Brick, Villa::Manor, Villa::Manor, Villa::Dacha],
            &[Villa::Manor, Villa::Manor, Villa::Manor, Villa::Manor, Villa::Manor, Villa::Brick, Villa::Brick],
        ][rich]);
        if style == self.last {
            style = [[Villa::Log, Villa::Dacha, Villa::Brick, Villa::Dacha], [Villa::Log, Villa::Brick, Villa::Manor, Villa::Dacha], [Villa::Manor, Villa::Brick, Villa::Manor, Villa::Brick]][rich][self.r.range(0, 4) as usize];
        }
        self.last = style;
        let big = i32::from(style == Villa::Manor);
        let (w, d) = match rich {
            0 => (self.r.range(13, 16), self.r.range(11, 14)),
            2 => (self.r.range(17 + big, 23 + big), self.r.range(14, 18)),
            _ => (self.r.range(14 + 2 * big, 20 + big), self.r.range(12 + big, 17)),
        };
        let (w, d) = (w.min(lw - 3), d.min(ld - 7));
        // Богатый дом стоит дальше от улицы, если участок глубокий.
        let far = if rich == 2 { (ld - d - 9).clamp(0, 3) } else { 0 };
        let (u0, v0) = (self.r.range(1, lw - w), self.r.range(4, 6) + far);
        let r = p.rect((u0, v0), (u0 + w - 1, v0 + d - 1));
        let (floors, door, car) = self.villa(r, face, style);
        let what = match style {
            Villa::Log => "деревянный дом",
            Villa::Brick => "дом",
            Villa::Manor => "коттедж",
            Villa::Dacha => "дача",
        };
        self.name(r, Kind::Village, floors, what, street);
        // Калитка напротив крыльца, ворота напротив гаража.
        let ahead = |c: (i32, i32)| (0..lw).find(|&u| { let q = p.at(u, 0); if face < 2 { q.0 == c.0 } else { q.1 == c.1 } }).unwrap_or(lw / 2).clamp(2, lw - 3);
        self.lay_lot(&crate::lots::Lot { p, face, w: lw, d: ld, house: Rect::new(u0, v0, u0 + w - 1, v0 + d - 1), gate: ahead(door), car: car.map(ahead), style });
    }

    pub(crate) fn tree(&mut self, x: i32, z: i32) {
        self.tree_at(x, G, z);
    }
    pub(crate) fn tree_at(&mut self, x: i32, t: i32, z: i32) {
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

    // ---------- Верх лестниц ----------

    /// Последняя ступень каждого марша. Марш в три ступени кончается на блок ниже пола следующего этажа, поэтому крайняя
    /// клетка пола над ним тоже ступень. Для ходьбы ничего не меняется: ступень такой же твёрдый блок.
    fn tops(&mut self) {
        // Коврик, стул или цветы на последней ступени не нужны: они остались бы висеть над ней.
        let minor = |b: B| matches!(b, B::Air | B::Flowers | B::Crop | B::Mat | B::Chair | B::Puddle);
        let mut last = vec![];
        for z in 1..NZ - 1 {
            for x in 1..NX - 1 {
                let col = self.w.column(x, z);
                for y in 1..NY - 3 {
                    if col[y as usize] != B::Stair {
                        continue;
                    }
                    for (d, e) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                        let t = [x + d, y + 1, z + e];
                        let b = self.w.get(t);
                        let ground = b.floor() || ground::soil(b).is_some() || matches!(b, B::Roof | B::RoofR | B::Slime | B::Burnt | B::Wood | B::WoodD | B::Metal);
                        if ground && self.w.get([x - d, y - 1, z - e]) == B::Stair && minor(self.w.get([t[0], t[1] + 1, t[2]])) && self.w.get([t[0], t[1] + 2, t[2]]) == B::Air && !self.notes.contains_key(&[t[0], t[1] + 1, t[2]]) {
                            last.push(t);
                        }
                    }
                }
            }
        }
        for [x, y, z] in last {
            self.w.put(x, y, z, B::Stair);
            self.w.put(x, y + 1, z, B::Air);
            // Под убранным ковриком ключа уже нет.
            self.hiding.iter_mut().flat_map(|h| &mut h.locked).filter(|l| l.mat == Some([x, y + 1, z])).for_each(|l| l.mat = None);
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
        // И не у людного места: рядом с началом партии жильцов нет, и полиция через дорогу стояла бы пустой.
        let crowd: Vec<Rect> = self.places.iter().filter(|p| matches!(p.kind, Kind::Hospital | Kind::Police | Kind::Army | Kind::Station | Kind::Mall | Kind::Circus | Kind::Jail)).map(|p| p.r).collect();
        let gap = |a: &Rect, b: &Rect| ((a.x0 - b.x1).max(b.x0 - a.x1).max(0).pow(2) + (a.z0 - b.z1).max(b.z0 - a.z1).max(0).pow(2)) as f32;
        let calm: Vec<usize> = flats.iter().copied().filter(|&i| crowd.iter().all(|r| gap(&self.places[i].r, r) > 42.0 * 42.0)).collect();
        if !calm.is_empty() {
            flats = calm;
        }
        // Выгоревший этаж не подходит: пола там нет.
        let mut spots = vec![];
        while spots.is_empty() {
            let i = self.r.pick(&flats);
            let (r, f) = (self.places[i].r, self.places[i].floors);
            let y = G + 1 + FLOOR * self.r.range(1, f.min(4));
            for x in r.x0 + 1..r.x1 {
                for z in r.z0 + 1..r.z1 {
                    if self.w.stand([x, y, z]) && self.w.get([x, y, z]) == B::Air && self.w.get([x, y - 1, z]).floor() {
                        spots.push([x, y, z]);
                    }
                }
            }
        }
        // Партия начинается посреди комнаты, а не лицом в шкаф.
        let wide: Vec<Cell> = spots.iter().copied().filter(|c| (-1..=1).all(|x| (-1..=1).all(|z| self.w.get([c[0] + x, c[1], c[2] + z]) == B::Air && self.w.stand([c[0] + x, c[1], c[2] + z])))).collect();
        self.start = self.r.pick(if wide.is_empty() { &spots } else { &wide });
        let s = self.start;
        let side = s[0] < self.river[s[2] as usize];
        // Машина на окраине: не дальше 24 клеток от объездной.
        let out: Vec<bool> = self.plan.inner.iter().map(|i| !i).collect();
        let rim = spread_from(&out, 30);
        let mut best = (0, None);
        for _ in 0..9000 {
            let (lo, hi) = (self.size.lo() + 5, self.size.hi() - 9);
            let (x, z) = (self.r.range(lo, hi), self.r.range(lo, hi));
            let d = (x - s[0]).abs() + (z - s[2]).abs();
            if rim[(z * NX + x) as usize] > 24 || rim[(z * NX + x) as usize] == 0 || self.wet(x, z, 10) || (x < self.river[z as usize]) == side || !matches!(self.w.get([x, G, z]), B::Asphalt | B::Mark) {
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
        // Номер квартала в плане — номер в blocks; деревни идут следом.
        if let Some(q) = self.beside(x, z) {
            return self.blocks[q].1.name();
        }
        if self.plan.inner(x, z) {
            return District::Center.name();
        }
        if self.places.iter().any(|p| p.kind == Kind::Army && p.r.has(x, z)) {
            return "Войсковая часть";
        }
        let near = self.blocks.iter().any(|b| b.1 == District::Hamlet && x > b.0.x0 - 8 && x < b.0.x1 + 8 && z > b.0.z0 - 8 && z < b.0.z1 + 8);
        if near { "Деревня" } else { "Лес" }
    }
    /// Ближайший квартал не дальше 24 клеток: на улице это тот, вдоль которого она идёт. За городом None.
    fn beside(&self, x: i32, z: i32) -> Option<usize> {
        let near = self.size.lo() - 6..=self.size.hi() + 6;
        if !near.contains(&x) || !near.contains(&z) {
            return None;
        }
        (0..=24).find_map(|r: i32| (-r..=r).flat_map(|k| [(k, -r), (k, r), (-r, k), (r, k)]).map(|(a, b)| self.plan.zone(x + a, z + b)).find(|q| *q != NOWHERE)).map(|q| q as usize)
    }
    /// Достаток в точке: 0 бедно, 1 обычно, 2 богато. На улице — как в ближайшем квартале, на шоссе и в лесу обычный.
    pub fn wealth(&self, x: i32, z: i32) -> u8 {
        let hamlet = || self.blocks.iter().position(|b| b.1 == District::Hamlet && Rect::new(b.0.x0 - 8, b.0.z0 - 8, b.0.x1 + 8, b.0.z1 + 8).has(x, z));
        self.beside(x, z).or_else(hamlet).map_or(1, |i| self.grade[i])
    }
    /// Номер квартала в blocks; None на улицах, у воды и за городом.
    pub fn quarter(&self, x: i32, z: i32) -> Option<usize> {
        Some(self.plan.zone(x, z)).filter(|q| *q != NOWHERE).map(|q| q as usize)
    }
    pub fn river_x(&self, z: i32) -> i32 {
        self.river[z.clamp(0, NZ - 1) as usize]
    }
}

/// Расстояние до ближайшей отмеченной клетки обходом вширь, не больше max.
pub(crate) fn spread_from(on: &[bool], max: u8) -> Vec<u8> {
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
pub const C: i32 = NX / 2;
