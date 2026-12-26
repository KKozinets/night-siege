//! Общий мир: блоки, лучи, граф путей, случайные числа и события для графики и звука.
//! Ничего не знает о графике. Этим крейтом пользуются все остальные, поэтому правки сюда
//! вносятся отдельными небольшими PR; список блоков `B` только дополняется в конце.
pub mod ground;
pub mod math;
mod store;

use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::hash::BuildHasherDefault;
use std::sync::Arc;

pub const NX: i32 = 1024;
pub const NZ: i32 = 1024;
pub const NY: i32 = 72;
/// Верхний твёрдый слой улиц: ходят по G + 1.
pub const G: i32 = 8;
/// Высота этажа вместе с перекрытием.
pub const FLOOR: i32 = 4;
/// Четыре стороны: вперёд по Z, вправо по X и обратно.
pub const TURNS: [Cell; 4] = [[0, 0, 1], [1, 0, 0], [0, 0, -1], [-1, 0, 0]];
/// Как стоит дверь: true — стена с проёмом идёт вдоль X. Обе половины створки считаются вместе, даже если над
/// соседней стеной уже окно. Решётка и забор держат створку наравне со стеной, соседняя створка и стекло слабее.
pub fn leaf_along_x(c: Cell, get: &impl Fn(Cell) -> B) -> bool {
    let at = |d: Cell, h: i32| get([c[0] + d[0], c[1] + d[1] + h, c[2] + d[2]]);
    let half = [1, -1].into_iter().find(|h| at([0; 3], *h).door());
    let hold = |b: B| match b {
        b if b.partition() || b.bearing() || b.rail() || b.floor() || b == B::Bricked => 2,
        b if b.door() || matches!(b, B::Glass | B::Grate | B::Planks | B::Sash) => 1,
        _ => 0,
    };
    let n = |d: Cell| hold(at(d, 0)) + half.map_or(0, |h| hold(at(d, h)));
    n(TURNS[1]) + n(TURNS[3]) >= n(TURNS[0]) + n(TURNS[2])
}
pub const FAR: u16 = u16::MAX;
pub const NONE: u32 = u32::MAX;

pub type Cell = [i32; 3];
pub type V3 = [f32; 3];

/// Тип блока. Номера идут в сохранения и в сверку состояния, поэтому новые блоки добавляются только в конец.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[repr(u8)]
pub enum B {
    Air,
    Grass,
    Dirt,
    Sand,
    Water,
    Asphalt,
    Mark,
    Walk,
    Concrete,
    Panel,
    PanelB,
    Brick,
    BrickY,
    Stucco,
    StuccoG,
    Wood,
    WoodD,
    Roof,
    RoofR,
    Metal,
    Floor,
    Tile,
    Wallpaper,
    Glass,
    Door,
    DoorOpen,
    /// Заперта на замок.
    Locked,
    Ladder,
    Rail,
    Gravel,
    Stair,
    Fence,
    Log,
    Leaves,
    Crop,
    Burnt,
    Slime,
    Cloth,
    Candle,
    Moss,
    Pine,
    Snow,
    // Мебель
    Bed,
    Sofa,
    Table,
    Tv,
    Bath,
    CarBody,
    CarGlass,
    // Можно обыскать
    Fridge,
    Cabinet,
    Wardrobe,
    MedBox,
    Shelf,
    Crate,
    Locker,
    Trunk,
    Boards,
    /// Доски на окне. На двери — `Boards`.
    Planks,
    /// Белый силикатный кирпич.
    BrickW,
    /// Терракотовая и голубая штукатурка.
    StuccoR,
    StuccoB,
    /// Панель, облицованная мелкой плиткой.
    PanelT,
    /// Пол под ковром.
    Carpet,
    Stove,
    Sink,
    Toilet,
    Chair,
    Bench,
    /// Могильный крест.
    Cross,
    Parquet,
    Lino,
    /// Охристая штукатурка, тёмный клинкер, сайдинг.
    StuccoY,
    Clinker,
    Siding,
    /// Брусчатка и гранит площадей и парадных лестниц.
    Paver,
    Granite,
    /// Стриженый куст кубом.
    Hedge,
    /// Столб фонаря или знака и фонарь на нём. Света в городе нет.
    Post,
    Lamp,
    /// Урна.
    Bin,
    /// Заборы: кованая решётка, штакетник, лист профнастила.
    Iron,
    Picket,
    Profile,
    /// Клумба: по ней ходят.
    Flowers,
    /// Газон спортивного поля с белой линией разметки.
    Chalk,
    /// Железная дверь: закрыта, распахнута, заперта на замок. Плечом и топором её не взять.
    Steel,
    SteelOpen,
    SteelLocked,
    /// Дверь, заваренная листом железа, и проём, заложенный кирпичом: откроет только взрывчатка.
    Welded,
    Bricked,
    /// Шкаф, которым подпёрли дверь. Тела его сдвигают, человек тоже.
    Prop,
    /// Коврик у двери: под ним бывает ключ.
    Mat,
    /// Почтовые ящики подъезда.
    Mail,
    /// Тело жильца. Его можно обыскать.
    Remains,
    /// Вода по щиколотку на полу затопленной квартиры.
    Puddle,
    /// Распахнутая створка окна.
    Sash,
    /// Верёвка, спущенная с крыши. По ней лазит только человек.
    Rope,
    /// Окно за решёткой: видно насквозь, но ни человек, ни тело не пролезет, пока решётку не выломают.
    Grate,
    // Обстановка, которую нельзя обыскать. Рисует её `src/pieces.rs`, расставляет `citygen::dwellers`.
    /// Дом: кресло, письменный стол, тумбочка, стиральная машина, пианино на две клетки, растение в кадке, торшер,
    /// вешалка с одеждой, детская кроватка, игрушки, трюмо, камин, печь-голландка, велосипед на две клетки, тренажёр,
    /// аквариум, напольные часы, швейная машина, гладильная доска, чемоданы, мольберт, гитара, бельё в корзине, бойлер.
    Armchair,
    Desk,
    Nightstand,
    Washer,
    Piano,
    Plant,
    Torchere,
    Hanger,
    Crib,
    Toys,
    Vanity,
    Hearth,
    Kiln,
    Bike,
    Trainer,
    Aquarium,
    Clock,
    Sewing,
    Ironing,
    Bags,
    Easel,
    Guitar,
    Laundry,
    Boiler,
    /// Магазины и учреждения: касса, морозильный ларь, торговый автомат, кулер, копир, капельница, кресло-каталка, ширма,
    /// каталка на две клетки.
    Till,
    Freezer,
    Vending,
    Cooler,
    Copier,
    Drip,
    Wheelchair,
    Divider,
    Gurney,
    /// Цеха и гаражи: бочка, мешки, станок, покрышки, газовые баллоны.
    Barrel,
    Sacks,
    Lathe,
    Tyres,
    Cylinders,
    /// Улица: таксофон, почтовый ящик, мусорный бак, качалка на пружине, теннисный стол на две клетки, вазон с цветами.
    Booth,
    Postbox,
    Dumpster,
    Rocker,
    PingPong,
    Planter,
    /// Пустой торговый стеллаж: соседние складываются в ряд.
    Gondola,
    /// Перекладина турника.
    Crossbar,
}

impl B {
    /// Обстановка без ящиков: из `pieces.rs`.
    pub fn thing(self) -> bool {
        (B::Armchair as u8..=B::Crossbar as u8).contains(&(self as u8))
    }
    /// Любая мебель и утварь: на неё можно залезть, но это не пол.
    pub fn furniture(self) -> bool {
        self.thing() || self.loot() || matches!(self, B::Bed | B::Sofa | B::Table | B::Chair | B::Bench | B::Tv | B::Stove | B::Sink | B::Toilet | B::Bath)
    }
    /// Вещь в две клетки высотой.
    pub fn high(self) -> bool {
        matches!(self, B::Kiln | B::Clock | B::Vending | B::Divider | B::Booth | B::Boiler)
    }
    /// Сквозь блок проходят тела. Дверь они открывают сами.
    pub fn pass(self) -> bool {
        matches!(self, B::Air | B::Door | B::DoorOpen | B::Crop | B::Locked | B::Boards | B::Planks | B::Ladder | B::Candle | B::Flowers | B::Steel | B::SteelOpen | B::SteelLocked | B::Prop | B::Mat | B::Puddle | B::Sash | B::Rope)
    }
    /// Блок останавливает игрока.
    pub fn solid(self) -> bool {
        !matches!(self, B::Air | B::DoorOpen | B::Crop | B::Water | B::Ladder | B::Candle | B::Flowers | B::SteelOpen | B::Mat | B::Puddle | B::Sash | B::Rope)
    }
    /// Сквозь блок видно.
    pub fn clear(self) -> bool {
        matches!(self, B::Air | B::DoorOpen | B::Glass | B::Water | B::CarGlass | B::Fence | B::Ladder | B::Candle | B::Crop | B::Chair | B::Bench | B::Cross | B::Post | B::Lamp | B::Bin | B::Iron | B::Picket | B::Flowers | B::SteelOpen | B::Mat | B::Remains | B::Puddle | B::Sash | B::Rope | B::Grate)
            || matches!(self, B::Torchere | B::Crib | B::Toys | B::Bike | B::Trainer | B::Ironing | B::Bags | B::Easel | B::Guitar | B::Laundry | B::Drip | B::Wheelchair | B::Rocker | B::PingPong | B::Crossbar)
    }
    /// Ветви с листвой или хвоей: голову, руку и пулю они не держат.
    pub fn leafy(self) -> bool {
        matches!(self, B::Leaves | B::Pine)
    }
    /// Решётчатый забор: сквозь него видно, стреляют и достают руками.
    pub fn rail(self) -> bool {
        matches!(self, B::Fence | B::Iron | B::Picket)
    }
    /// Настеленный пол жилой комнаты или кабинета.
    pub fn floor(self) -> bool {
        matches!(self, B::Floor | B::Tile | B::Carpet | B::Parquet | B::Lino)
    }
    /// Дверь в любом виде: створка в два блока высотой.
    pub fn door(self) -> bool {
        matches!(self, B::Door | B::DoorOpen | B::Locked | B::Boards | B::Steel | B::SteelOpen | B::SteelLocked)
    }
    /// Распахнутая дверь.
    pub fn ajar(self) -> bool {
        matches!(self, B::DoorOpen | B::SteelOpen)
    }
    /// Дверь закрыта, но не заперта: её открывают рукой.
    pub fn latched(self) -> bool {
        matches!(self, B::Door | B::Steel)
    }
    /// Дверь заперта на замок.
    pub fn locked(self) -> bool {
        matches!(self, B::Locked | B::SteelLocked)
    }
    /// Проём, который откроет только взрывчатка.
    pub fn sealed(self) -> bool {
        matches!(self, B::Welded | B::Bricked)
    }
    /// Та же дверь распахнутой, закрытой и запертой. Остальные блоки не меняются.
    pub fn opened(self) -> B {
        match self {
            B::Door | B::Locked | B::Boards => B::DoorOpen,
            B::Steel | B::SteelLocked => B::SteelOpen,
            b => b,
        }
    }
    pub fn closed(self) -> B {
        match self {
            B::DoorOpen | B::Locked => B::Door,
            B::SteelOpen | B::SteelLocked => B::Steel,
            b => b,
        }
    }
    pub fn bolted(self) -> B {
        match self {
            B::Door | B::DoorOpen => B::Locked,
            B::Steel | B::SteelOpen => B::SteelLocked,
            b => b,
        }
    }
    /// За этот блок цепляется рука и взгляд игрока. Воздух, посевы, лестницу и то, что лежит на полу, луч пропускает.
    pub fn grab(self) -> bool {
        !matches!(self, B::Air | B::Water | B::Ladder | B::Crop | B::Flowers | B::Mat | B::Puddle | B::Rope)
    }
    /// По этому лезут вверх и вниз. Тела лазят только по лестницам.
    pub fn grip(self) -> bool {
        matches!(self, B::Ladder | B::Rope)
    }
    /// Дощатая стена: её берут и топор, и кувалда.
    pub fn planking(self) -> bool {
        matches!(self, B::Wood | B::WoodD | B::Siding)
    }
    /// Перегородка: её пробивает кувалда.
    pub fn partition(self) -> bool {
        self == B::Wallpaper || self.planking()
    }
    /// Несущая стена: её берёт только взрывчатка.
    pub fn bearing(self) -> bool {
        use B::*;
        matches!(self, Panel | PanelB | PanelT | Brick | BrickY | BrickW | Clinker | Stucco | StuccoG | StuccoR | StuccoB | StuccoY | Granite | Concrete | Burnt | Log | Metal)
    }
    pub fn loot(self) -> bool {
        matches!(self, B::Fridge | B::Cabinet | B::Wardrobe | B::MedBox | B::Shelf | B::Crate | B::Locker | B::Trunk | B::Mail | B::Remains)
    }
    pub fn name(self) -> &'static str {
        match self {
            B::Fridge => "холодильник",
            B::Cabinet => "шкафчик",
            B::Wardrobe => "шкаф",
            B::MedBox => "аптечку",
            B::Shelf => "полку",
            B::Crate => "ящик",
            B::Locker => "железный шкаф",
            B::Trunk => "багажник",
            B::Mail => "почтовые ящики",
            B::Remains => "тело",
            _ => "",
        }
    }
}

pub fn idx(c: Cell) -> usize {
    ((c[2] * NX + c[0]) * NY + c[1]) as usize
}
pub fn inside(c: Cell) -> bool {
    c[0] >= 0 && c[0] < NX && c[1] >= 0 && c[1] < NY && c[2] >= 0 && c[2] < NZ
}
pub fn cell(p: V3) -> Cell {
    p.map(|v| v.floor() as i32)
}
pub fn dist(a: V3, b: V3) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}
pub fn mid(c: Cell) -> V3 {
    [c[0] as f32 + 0.5, c[1] as f32, c[2] as f32 + 0.5]
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Rng(pub u64);
impl Rng {
    pub fn new(seed: u64) -> Self {
        let mut r = Rng(seed.wrapping_mul(0x9E3779B97F4A7C15) | 1);
        (0..8).for_each(|_| {
            r.next();
        });
        r
    }
    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0.wrapping_mul(0x2545F4914F6CDD1D)
    }
    pub fn f(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }
    /// Целое от a до b, b не входит.
    pub fn range(&mut self, a: i32, b: i32) -> i32 {
        a + ((self.next() >> 33) % (b - a).max(1) as u64) as i32
    }
    pub fn chance(&mut self, p: f32) -> bool {
        self.f() < p
    }
    pub fn pick<T: Copy>(&mut self, v: &[T]) -> T {
        v[self.range(0, v.len() as i32) as usize]
    }
}

#[derive(Clone)]
pub struct World {
    b: store::Store,
    /// Изменённые блоки: графика забирает их и перестраивает куски мира.
    pub dirty: Vec<Cell>,
    /// Клетки, которые изменились после постройки города. Сохранение и сеть передают только их.
    pub edits: Set<Cell>,
}

impl World {
    pub fn get(&self, c: Cell) -> B {
        if inside(c) { self.b.get(c) } else if c[1] >= NY { B::Air } else { B::Concrete }
    }
    /// Для генератора. В партии блоки меняет только `set`: он помнит изменения.
    pub fn put(&mut self, x: i32, y: i32, z: i32, b: B) {
        if inside([x, y, z]) {
            self.b.set([x, y, z], b);
        }
    }
    /// Дверь в два блока высотой: c — нижний.
    pub fn set_door(&mut self, c: Cell, b: B) {
        self.set(c, b);
        self.set([c[0], c[1] + 1, c[2]], b);
    }
    pub fn set(&mut self, c: Cell, b: B) {
        if inside(c) && self.b.get(c) != b {
            self.b.set(c, b);
            self.dirty.push(c);
            self.edits.insert(c);
        }
    }
    /// Город построен: дальше изменения считаются от этого состояния.
    pub fn settle(&mut self) {
        self.dirty.clear();
        self.edits.clear();
        self.b.pack();
    }
    pub fn stand(&self, c: Cell) -> bool {
        inside(c) && c[1] > 0 && self.get(c).pass() && self.get([c[0], c[1] + 1, c[2]]).pass() && {
            let u = self.get([c[0], c[1] - 1, c[2]]);
            !u.pass() && u != B::Water && u != B::Leaves && u != B::Pine && !matches!(u, B::Fence | B::Iron | B::Picket | B::Profile | B::Post | B::Lamp | B::Hedge)
        }
    }
    /// Здесь держатся за лестницу: сама ступень или место прямо над верхней.
    pub fn rung(&self, c: Cell) -> bool {
        inside(c) && c[1] > 0 && (self.get(c) == B::Ladder || self.get([c[0], c[1] - 1, c[2]]) == B::Ladder)
    }
    /// Клетка графа: здесь стоят или держатся за лестницу.
    fn foot(&self, c: Cell) -> bool {
        self.stand(c) || self.rung(c) && self.get(c).pass() && self.get([c[0], c[1] + 1, c[2]]).pass()
    }
    /// Луч по блокам: попавший блок, пустая клетка перед ним, расстояние.
    pub fn ray(&self, o: V3, d: V3, max: f32, hit: impl Fn(B) -> bool) -> Option<(Cell, Cell, f32)> {
        let mut c = cell(o);
        let step = d.map(|v| if v > 0.0 { 1 } else { -1 });
        let inv = d.map(|v| if v.abs() < 1e-6 { 1e9 } else { 1.0 / v.abs() });
        let mut t: V3 = std::array::from_fn(|i| if step[i] > 0 { (c[i] as f32 + 1.0 - o[i]) * inv[i] } else { (o[i] - c[i] as f32) * inv[i] });
        let (mut prev, mut dist) = (c, 0.0);
        while dist <= max {
            if inside(c) && hit(self.b.get(c)) {
                return Some((c, prev, dist));
            }
            prev = c;
            let i = if t[0] < t[1] && t[0] < t[2] { 0 } else if t[1] < t[2] { 1 } else { 2 };
            dist = t[i];
            c[i] += step[i];
            t[i] += inv[i];
        }
        None
    }
    pub fn sees(&self, a: V3, b: V3) -> bool {
        let l = dist(a, b).max(1e-3);
        let d = std::array::from_fn(|i| (b[i] - a[i]) / l);
        self.ray(a, d, l, |b| !b.clear()).is_none()
    }
}

/// Сколько соседей у клетки графа.
pub const WAYS: usize = 6;

/// Граф клеток, где тело может стоять. Город почти не меняется, поэтому строится один раз. Большие таблицы общие с копиями:
/// копия для сохранения ничего не стоит, а сама таблица копируется, только если граф изменят, пока копия жива.
#[derive(Clone)]
pub struct Nav {
    /// Начало столбца в cells: клетки идут столбцами снизу вверх.
    col: Vec<u32>,
    /// Клетки, появившиеся в разбитых окнах.
    extra: HashMap<Cell, u32>,
    pub cells: Arc<Vec<Cell>>,
    /// Соседи: +X, -X, +Z, -Z, вверх и вниз по лестнице.
    pub near: Arc<Vec<[u32; WAYS]>>,
    /// Сколько клеток было при постройке: дальше идут добавленные.
    base: usize,
    /// Клетки, у которых связи изменились после постройки.
    touched: BTreeSet<u32>,
}

/// Чем граф отличается от построенного по целому городу. Номера клеток те же.
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct NavPatch {
    cells: Vec<Cell>,
    near: Vec<(u32, [u32; WAYS])>,
}

impl Nav {
    pub fn new(w: &World) -> Self {
        // Восемь полос мира считаются параллельно.
        let strips = 8;
        let parts: Vec<(Vec<u32>, Vec<Cell>)> = std::thread::scope(|s| {
            let jobs: Vec<_> = (0..strips)
                .map(|k| {
                    s.spawn(move || {
                        let (mut n, mut cells) = (vec![], vec![]);
                        for z in NZ / strips * k..NZ / strips * (k + 1) {
                            for x in 0..NX {
                                n.push(cells.len() as u32);
                                for y in 1..NY - 1 {
                                    if w.foot([x, y, z]) {
                                        cells.push([x, y, z]);
                                    }
                                }
                            }
                        }
                        (n, cells)
                    })
                })
                .collect();
            jobs.into_iter().map(|j| j.join().unwrap()).collect()
        });
        let (mut col, mut cells) = (vec![], vec![]);
        for (n, c) in parts {
            let base = cells.len() as u32;
            col.extend(n.into_iter().map(|v| v + base));
            cells.extend(c);
        }
        col.push(cells.len() as u32);
        let mut nav = Nav { col, extra: Default::default(), base: cells.len(), cells: Arc::new(cells), near: Arc::default(), touched: Default::default() };
        let (n, r) = (nav.cells.len(), &nav);
        let near: Vec<[u32; WAYS]> = std::thread::scope(|s| {
            let jobs: Vec<_> = (0..8).map(|k| s.spawn(move || r.cells[n * k / 8..n * (k + 1) / 8].iter().map(|&c| r.links(w, c)).collect::<Vec<_>>())).collect();
            jobs.into_iter().flat_map(|j| j.join().unwrap()).collect()
        });
        nav.near = Arc::new(near);
        nav
    }
    /// Клетка сбоку, куда из этой делают шаг: ровно, на ступень вверх или вниз. Сначала туда, где стоят, и только потом на перекладину:
    /// лестница над лестничным маршем иначе перехватит шаг с этажа на ступеньку.
    fn step(&self, w: &World, c: Cell, (dx, dz): (i32, i32)) -> Option<u32> {
        let at = |firm: bool| {
            [0, 1, -1].into_iter().find_map(|dy| {
                let n = [c[0] + dx, c[1] + dy, c[2] + dz];
                // Вверх можно шагнуть, если над головой свободно у нижней из двух клеток.
                let low = if dy > 0 { c } else { n };
                self.at(n).filter(|_| (!firm || w.stand(n)) && (dy == 0 || w.get([low[0], low[1] + 2, low[2]]).pass()))
            })
        };
        at(true).or_else(|| at(false))
    }
    fn links(&self, w: &World, c: Cell) -> [u32; WAYS] {
        // По лестнице; нижняя перекладина бывает на клетку выше пола, до неё дотягиваются.
        let rung = |dy: i32| {
            let n = [c[0], c[1] + dy, c[2]];
            if w.rung(if dy > 0 { n } else { c }) { self.at(n).unwrap_or(NONE) } else { NONE }
        };
        // Связь есть, только если тем же шагом можно вернуться. Поле шагов считают от цели, а идут по нему обратно:
        // с перекладины вбок и вниз была связь в одну сторону, и погоня вставала у подножия лестницы.
        let [east, west, south, north] =
            [(1, 0), (-1, 0), (0, 1), (0, -1)].map(|(dx, dz)| self.step(w, c, (dx, dz)).filter(|&n| self.step(w, self.cells[n as usize], (-dx, -dz)).is_some_and(|b| self.cells[b as usize] == c)).unwrap_or(NONE));
        [east, west, south, north, rung(1), rung(-1)]
    }
    /// Блок исчез (разбили окно): добавить новые клетки и связи. Возвращает новые клетки.
    pub fn open(&mut self, w: &World, at: Cell) -> Vec<u32> {
        let mut new = vec![];
        for y in at[1] - 1..=at[1] + 1 {
            let c = [at[0], y, at[2]];
            if inside(c) && self.at(c).is_none() && w.foot(c) {
                let n = self.cells.len() as u32;
                self.extra.insert(c, n);
                new.push(n);
                Arc::make_mut(&mut self.cells).push(c);
                Arc::make_mut(&mut self.near).push([NONE; WAYS]);
                self.touched.insert(n);
            }
        }
        for x in -1..=1 {
            for y in -2..=2 {
                for z in -1..=1 {
                    if let Some(n) = self.at([at[0] + x, at[1] + y, at[2] + z]) {
                        let near = self.links(w, self.cells[n as usize]);
                        if self.near[n as usize] != near {
                            Arc::make_mut(&mut self.near)[n as usize] = near;
                            self.touched.insert(n);
                        }
                    }
                }
            }
        }
        new
    }
    /// Число клеток, с которыми граф построен.
    pub fn base(&self) -> usize {
        self.base
    }
    /// Всё, что изменилось после постройки.
    pub fn patch(&self) -> NavPatch {
        // Без «..»: новое поле графа заставит решить, меняется ли оно в партии и нужно ли его сохранять.
        let Nav { col: _, extra: _, cells, near, base, touched } = self;
        NavPatch { cells: cells[*base..].to_vec(), near: touched.iter().map(|&n| (n, near[n as usize])).collect() }
    }
    /// Повторить изменения на только что построенном графе.
    pub fn apply(&mut self, p: NavPatch) -> Result<(), String> {
        let n = self.cells.len() + p.cells.len();
        if self.cells.len() != self.base || p.near.iter().any(|(k, v)| *k as usize >= n || v.iter().any(|&m| m != NONE && m as usize >= n)) {
            return Err("изменения графа путей не подходят к этому городу".into());
        }
        let (cells, near) = (Arc::make_mut(&mut self.cells), Arc::make_mut(&mut self.near));
        for c in p.cells {
            self.extra.insert(c, cells.len() as u32);
            cells.push(c);
            near.push([NONE; WAYS]);
        }
        for (k, v) in p.near {
            near[k as usize] = v;
            self.touched.insert(k);
        }
        Ok(())
    }
    pub fn at(&self, c: Cell) -> Option<u32> {
        if !inside(c) {
            return None;
        }
        let k = (c[2] * NX + c[0]) as usize;
        (self.col[k]..self.col[k + 1]).find(|&i| self.cells[i as usize][1] == c[1]).or_else(|| if self.extra.is_empty() { None } else { self.extra.get(&c).copied() })
    }
    /// Ближайшая клетка графа рядом с местом.
    pub fn snap(&self, c: Cell) -> Option<u32> {
        for r in 0..=4 {
            let mut best: Option<(i32, u32)> = None;
            for x in -r..=r {
                for y in -r..=r {
                    for z in -r..=r {
                        if let Some(n) = self.at([c[0] + x, c[1] + y, c[2] + z]) {
                            let d = x * x + y * y * 3 + z * z;
                            if best.is_none_or(|b| d < b.0) {
                                best = Some((d, n));
                            }
                        }
                    }
                }
            }
            if let Some(b) = best {
                return Some(b.1);
            }
        }
        None
    }
    /// Расстояния в шагах до цели, не дальше max.
    pub fn field(&self, goal: u32, max: u16) -> Vec<u16> {
        let mut d = vec![FAR; self.cells.len()];
        let mut q = VecDeque::from([goal]);
        d[goal as usize] = 0;
        while let Some(c) = q.pop_front() {
            let k = d[c as usize] + 1;
            if k > max {
                break;
            }
            for n in self.near[c as usize] {
                if n != NONE && d[n as usize] == FAR {
                    d[n as usize] = k;
                    q.push_back(n);
                }
            }
        }
        d
    }
}

/// Для звука и вспышек в графике.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Fx {
    Step,
    Door,
    Glass,
    Shot,
    Swing,
    Hit,
    Hurt,
    Loot,
    Boards,
    Spotted,
    Engine,
    Drink,
    /// Тетива.
    Bow,
    Reload,
    /// Щелчок вместо выстрела.
    Click,
    Blast,
    Fire,
    Pop,
    Trap,
    Alarm,
    /// Молния: где ударила. Гром доходит позже.
    Thunder,
    // Город шумит сам: собака, посуда, железо, обвал, гудение подстанции, сломанная ветка, скрип качелей.
    Dog,
    Dishes,
    Clang,
    Rubble,
    Hum,
    Crack,
    Creak,
    /// Удар и пуля в стену, землю, мебель. Точка чуть внутри блока.
    Knock,
    Chip,
    /// Раненый шагнул, и на землю упала капля. Без звука.
    Drip,
}

/// Хеш-таблица с одинаковым порядком обхода в любом процессе и на любой машине.
/// Всё состояние игры держим в таких таблицах: иначе повтор партии и сверка по сети расходятся.
pub type Map<K, V> = HashMap<K, V, BuildHasherDefault<Fast>>;
pub type Set<K> = HashSet<K, BuildHasherDefault<Fast>>;

/// Быстрый хеш без случайной соли.
#[derive(Default, Clone, Copy)]
pub struct Fast(u64);
impl std::hash::Hasher for Fast {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, b: &[u8]) {
        for &x in b {
            self.0 = (self.0 ^ x as u64).wrapping_mul(0x100000001b3);
        }
    }
    fn write_u32(&mut self, x: u32) {
        self.0 = (self.0.rotate_left(26) ^ x as u64).wrapping_mul(0x9E3779B97F4A7C15);
    }
    fn write_u64(&mut self, x: u64) {
        self.0 = (self.0.rotate_left(26) ^ x).wrapping_mul(0x9E3779B97F4A7C15);
    }
    fn write_usize(&mut self, x: usize) {
        self.write_u64(x as u64);
    }
}

/// Сверка состояния: FNV-1a по 64-битным словам.
pub struct Digest(u64);
impl Default for Digest {
    fn default() -> Self {
        Digest(0xcbf29ce484222325)
    }
}
/// Через `Hash` в сверку идут целые структуры.
impl std::hash::Hasher for Digest {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, b: &[u8]) {
        for &x in b {
            self.put(x as u64);
        }
    }
}
impl Digest {
    pub fn put(&mut self, v: u64) {
        self.0 = (self.0 ^ v).wrapping_mul(0x100000001b3);
    }
    pub fn f(&mut self, v: f32) {
        self.put(v.to_bits() as u64);
    }
    pub fn v3(&mut self, v: V3) {
        v.into_iter().for_each(|x| self.f(x));
    }
    pub fn value(&self) -> u64 {
        self.0
    }
}

impl World {
    /// Пустой мир, только воздух.
    pub fn empty() -> Self {
        World { b: store::Store::empty(), dirty: vec![], edits: Set::default() }
    }
    /// Все непустые блоки с их местом.
    pub fn digest(&self, d: &mut Digest) {
        for (c, b) in self.blocks() {
            d.put((idx(c) as u64) << 8 | b as u64);
        }
    }
    /// Непустые блоки по порядку номеров `idx`.
    pub fn blocks(&self) -> impl Iterator<Item = (Cell, B)> + '_ {
        (0..NX * NZ).flat_map(|i| {
            let (x, z) = (i % NX, i / NX);
            self.column(x, z).into_iter().enumerate().filter(|(_, b)| *b != B::Air).map(move |(y, b)| ([x, y as i32, z], b))
        })
    }
    /// Столбец блоков снизу вверх. Место внутри мира.
    pub fn column(&self, x: i32, z: i32) -> [B; NY as usize] {
        self.b.column(x, z)
    }
    /// Одинаковы ли все блоки двух миров.
    pub fn same(&self, o: &World) -> bool {
        self.b.same(&o.b)
    }
    /// Сколько байт памяти занимают блоки, вместе с общими для всех копий.
    pub fn bytes(&self) -> usize {
        let (base, own) = self.b.bytes();
        base + own
    }
}
