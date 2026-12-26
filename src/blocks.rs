//! Как выглядит каждый блок: слои текстур, формы мебели, дверей и прочего, что не занимает клетку целиком.
use world::*;

/// Слой массива текстур. Рисует их `textures`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
#[repr(u8)]
pub enum L {
    Grass,
    GrassSide,
    Dirt,
    Sand,
    Water,
    Asphalt,
    /// Разметка вдоль X и вдоль Z.
    MarkX,
    MarkZ,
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
    PaperA,
    PaperB,
    PaperC,
    PaperD,
    /// Стены подъездов и ванных: крашеный низ, белёный верх не различаем.
    Paint,
    Ceiling,
    Glass,
    DoorLow,
    DoorTop,
    LockLow,
    LockTop,
    PlankLow,
    PlankTop,
    Ladder,
    Rail,
    Gravel,
    Fence,
    Bark,
    LogEnd,
    Leaves,
    Crop,
    Burnt,
    Slime,
    Cloth,
    Wax,
    Flame,
    Moss,
    Pine,
    Snow,
    Sheet,
    Blanket,
    Sofa,
    Screen,
    Plastic,
    Enamel,
    CarA,
    CarB,
    CarC,
    CarD,
    CarGlass,
    Tire,
    HeadLight,
    TailLight,
    FridgeFront,
    CabinetFront,
    WardrobeFront,
    MedFront,
    Books,
    Crate,
    LockerFront,
    /// Доски на окне: волокно вдоль, по два гвоздя на доску.
    Board,
    BrickW,
    StuccoR,
    StuccoB,
    PanelT,
    Carpet,
    Parquet,
    Lino,
    StuccoY,
    Clinker,
    Siding,
    Paver,
    Granite,
    Hedge,
    /// Конфорки сверху и дверца духовки.
    Hob,
    Oven,
    // Комнаты: обои, крашеный низ с белёным верхом, плитка, вагонка, сруб, голая штукатурка.
    PaperE,
    PaperF,
    PaperG,
    PaperH,
    PaperI,
    PaperJ,
    DadoG,
    DadoB,
    DadoT,
    TileW,
    TileB,
    Lining,
    LogIn,
    Plaster,
    /// Клетки с картинами, часами, листками: номера — в `decor`.
    Art,
    SofaB,
    SofaC,
    BlanketB,
    BlanketC,
    DrapeA,
    DrapeB,
    /// Ковёр на стене.
    Rug,
    /// Светлый и тёмный шпон.
    Veneer,
    VeneerD,
    CabinetB,
    WardrobeB,
    /// Картонная коробка.
    Carton,
    /// Крашеные доски и лепнина, оцинкованная жесть, бортовой камень.
    Trim,
    Tin,
    Kerb,
    /// Белая, чёрная, бежевая и жёлтая краска машин, горелое железо, лист надписей.
    CarE,
    CarF,
    CarG,
    CarH,
    CarSoot,
    Livery,
    /// Заборы на всю клетку и цветы клумбы.
    Iron,
    Picket,
    Profile,
    Bloom,
    /// Нутро открытого шкафа и холодильника: пустое и с остатком вещей.
    Hollow,
    Leftover,
    Cold,
    ColdLeft,
    /// Обитая железом дверь.
    SteelLow,
    SteelTop,
    /// Решётка на окне.
    Grille,
    /// Клетки ровной краски: номера — в `decor`. Сразу за ним слои, которые шейдер красит этими красками.
    Swatch,
    // Белёсые слои под краску: рисунок свой, цвет у каждой квартиры свой. От `Swatch` до качающихся.
    /// Обивка: рогожка, велюр, кожа, клетка.
    Weave,
    Velvet,
    Hide,
    Check,
    /// Обои: штоф, широкая полоса, крупные листья, семидесятые, крашеная стена валиком.
    Damask,
    Stripe,
    Leafy,
    Disco,
    Rolled,
    /// Дерево, эмаль фасадов, камень.
    Oak,
    Gloss,
    Marble,
    /// Полы: широкая доска, ёлочка, узорная плитка. Стены: плитка кабанчиком.
    Plank,
    Herring,
    Mosaic,
    Metro,
    /// Ковёр на полу с каймой.
    Kilim,
    /// Филёнчатая дверь.
    PanelLow,
    PanelTop,
    // Дальше только то, что качается на ветру: шейдер узнаёт эти слои по номеру. Новые неподвижные слои — выше.
    /// Пучок травы, ветка листьев, ветка хвои.
    Tuft,
    Sprig,
    Twig,
}
pub const LAYERS: usize = L::Twig as usize + 1;

/// Все слои по порядку номеров: номер уходит в вершины.
pub const ALL: [L; LAYERS] = {
    use L::*;
    [
        Grass, GrassSide, Dirt, Sand, Water, Asphalt, MarkX, MarkZ, Walk, Concrete, Panel, PanelB, Brick, BrickY, Stucco, StuccoG, Wood, WoodD, Roof, RoofR, Metal, Floor, Tile, PaperA, PaperB, PaperC, PaperD, Paint, Ceiling, Glass,
        DoorLow, DoorTop, LockLow, LockTop, PlankLow, PlankTop, Ladder, Rail, Gravel, Fence, Bark, LogEnd, Leaves, Crop, Burnt, Slime, Cloth, Wax, Flame, Moss, Pine, Snow, Sheet, Blanket, Sofa, Screen, Plastic, Enamel, CarA, CarB, CarC,
        CarD, CarGlass, Tire, HeadLight, TailLight, FridgeFront, CabinetFront, WardrobeFront, MedFront, Books, Crate, LockerFront, Board, BrickW, StuccoR, StuccoB, PanelT, Carpet, Parquet, Lino, StuccoY, Clinker, Siding, Paver, Granite, Hedge, Hob, Oven, PaperE, PaperF, PaperG, PaperH, PaperI, PaperJ, DadoG, DadoB, DadoT, TileW, TileB, Lining, LogIn, Plaster, Art, SofaB, SofaC, BlanketB, BlanketC, DrapeA, DrapeB, Rug, Veneer, VeneerD, CabinetB, WardrobeB, Carton, Trim, Tin, Kerb,
        CarE, CarF, CarG, CarH, CarSoot, Livery, Iron, Picket, Profile, Bloom, Hollow, Leftover, Cold, ColdLeft, SteelLow, SteelTop, Grille, Swatch,
        Weave, Velvet, Hide, Check, Damask, Stripe, Leafy, Disco, Rolled, Oak, Gloss, Marble, Plank, Herring, Mosaic, Metro, Kilim, PanelLow, PanelTop,
        Tuft, Sprig, Twig,
    ]
};

impl L {
    /// Рисунок на всю грань формы: дверца, экран, корешки книг. Остальные слои тянутся по миру.
    pub fn whole(self) -> bool {
        use L::*;
        matches!(self, DoorLow | DoorTop | LockLow | LockTop | PlankLow | PlankTop | Screen | FridgeFront | CabinetFront | WardrobeFront | MedFront | LockerFront | Crate | Books | HeadLight | TailLight | Flame | Hob | Oven | Swatch | Art | Rug | Kilim | PanelLow | PanelTop | CabinetB | WardrobeB | Carton | Livery | Hollow | Leftover | Cold | ColdLeft | SteelLow | SteelTop)
    }
    /// Слой красит шейдер: сам он белёсый.
    pub fn dyed(self) -> bool {
        self > L::Swatch && self < L::Tuft
    }
    /// Сколько блоков накрывает один повтор текстуры.
    pub fn span(self) -> f32 {
        use L::*;
        match self {
            GrassSide | MarkX | MarkZ | Rail | Glass | Fence | Iron | Picket | Profile | Bloom | Ladder | LogEnd | Board | Grille | Tuft | Sprig | Twig => 1.0,
            Grass | Dirt | Sand | Asphalt | Water | Snow | Moss | Burnt | Slime => 4.0,
            _ => 2.0,
        }
    }
}

/// Стороны куба: +X -X +Y -Y +Z -Z.
pub const DIRS: [Cell; 6] = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];
/// Стороны света по порядку поворотов: +Z +X -Z -X.
pub use world::TURNS;

/// Непрозрачный куб целиком: закрывает грани соседей и не пропускает свет.
pub fn full(b: B) -> bool {
    use B::*;
    matches!(
        b,
        Grass | Dirt | Sand | Asphalt | Mark | Walk | Concrete | Panel | PanelB | Brick | BrickY | Stucco | StuccoG | Wood | WoodD | Roof | RoofR | Metal | Floor | Tile | Wallpaper | Rail | Gravel | Log | Burnt | Slime | Cloth | Moss | Snow | BrickW | StuccoR | StuccoB | PanelT | Carpet | Parquet | Lino | StuccoY | Clinker | Siding | Paver | Granite | Hedge | Chalk | Bricked
    )
}
/// Куб с дырявой текстурой.
pub fn leafy(b: B) -> bool {
    matches!(b, B::Leaves | B::Pine)
}
/// Рисуется отдельной формой, а не кубом.
pub fn shaped(b: B) -> bool {
    !full(b) && !leafy(b) && !matches!(b, B::Air | B::Water)
}
/// Видно ли форму снаружи дома, даже если над ней крыша.
pub fn outer(b: B) -> bool {
    is_door(b) || pane(b) || b.rail() || matches!(b, B::Profile | B::Welded | B::Rope)
}
/// Проходит ли свет.
pub fn lets_light(b: B) -> bool {
    !full(b) && !matches!(b, B::Door | B::Locked | B::Boards | B::Steel | B::SteelLocked | B::Welded)
}
/// Яркость собственного света: 0..=12.
pub fn lamp(b: B) -> u8 {
    match b {
        B::Candle => 10,
        B::Slime => 3,
        _ => 0,
    }
}

/// Стена дома снаружи и изнутри выглядит по-разному, хотя блок один.
pub fn facade(b: B) -> bool {
    matches!(b, B::Panel | B::PanelB | B::Brick | B::BrickY | B::Stucco | B::StuccoG | B::BrickW | B::StuccoR | B::StuccoB | B::PanelT | B::StuccoY | B::Clinker | B::Siding)
}

/// Одинокий блок другой отделки в простенке между окнами выглядит щитом, который повесили мимо проёма.
/// Рисуем его той же стеной, что над ним и под ним. Если рядом вдоль стены такая же отделка, это пояс, и он остаётся.
fn wall(b: B, at: Cell, get: &impl Fn(Cell) -> B) -> B {
    let (up, down) = (get(add(at, [0, 1, 0])), get(add(at, [0, -1, 0])));
    let belt = || TURNS.iter().any(|d| get(add(at, *d)) == b);
    if facade(b) && up != b && up == down && facade(up) && !belt() { up } else { b }
}

/// Столб, а не дерево: сбоку подходит стена из другого материала или сверху на него опирается кровля.
pub fn post(at: Cell, get: &impl Fn(Cell) -> B) -> bool {
    let top = (1..=6).map(|n| get(add(at, [0, n, 0]))).find(|b| *b != B::Log);
    if top.is_some_and(|b| full(b) && !leafy(b)) {
        return true;
    }
    let stem = |s: i32| (0..3).map(move |n| add(at, [0, n * s, 0])).take_while(|c| get(*c) == B::Log);
    stem(1).chain(stem(-1)).any(|c| TURNS.iter().any(|d| matches!(get(add(c, *d)), B::Wood | B::WoodD | B::Siding | B::Glass) || facade(get(add(c, *d)))))
}

/// Во что пожар, улей и огород в квартире превращают пол.
pub fn wreck(b: B) -> bool {
    matches!(b, B::Slime | B::Burnt | B::Dirt)
}
/// Пол под клеткой, если она в помещении: над ней есть потолок, под ней настелен пол.
pub fn indoors(c: Cell, get: &impl Fn(Cell) -> B) -> Option<B> {
    let roof = (1..=FLOOR).map(|d| get([c[0], c[1] + d, c[2]])).any(|b| b.floor() || wreck(b) || matches!(b, B::Roof | B::RoofR | B::WoodD));
    let below = |c: Cell| (1..=FLOOR).map(|d| get([c[0], c[1] - d, c[2]])).find(|b| full(*b) || *b == B::Ladder);
    // Над люком с лестницей пол тот же, что рядом.
    let floor = below(c).filter(|b| *b != B::Ladder).or_else(|| TURNS.iter().filter_map(|d| below(add(c, *d))).find(|b| b.floor()))?;
    // Выгоревший или заросший пол: стены всё равно в обоях, а каких, видно по уцелевшему полу рядом.
    let floor = if wreck(floor) {
        let d = (1..=FLOOR).find(|d| full(get([c[0], c[1] - d, c[2]]))).unwrap_or(1);
        (0..9).map(|k| get([c[0] + k % 3 - 1, c[1] - d, c[2] + k / 3 - 1])).find(|b| b.floor()).unwrap_or(B::Floor)
    } else {
        floor
    };
    (roof && floor.floor()).then_some(floor)
}

/// Клетка в зале выше обычного этажа: там стены не оклеивают.
fn lofty(c: Cell, get: &impl Fn(Cell) -> B) -> bool {
    let run = |s: i32| (1..=12).find(|d| full(get([c[0], c[1] + d * s, c[2]])));
    matches!((run(1), run(-1)), (Some(u), Some(d)) if u + d > FLOOR + 1)
}

/// Слой грани куба в клетке `at`.
pub fn face(b: B, dir: usize, at: Cell, get: &impl Fn(Cell) -> B) -> L {
    let (up, down) = (dir == 2, dir == 3);
    let b = wall(b, at, get);
    // Обои зависят от этажа и от пола: в квартирах с разным полом они разные.
    let paper = |y: i32, floor: B| {
        let k = match floor {
            B::Parquet => 1,
            B::Lino => 2,
            _ => 0,
        };
        [L::PaperA, L::PaperB, L::PaperC, L::PaperD][(((y - G - 1).div_euclid(FLOOR) * 7 + k) & 3) as usize]
    };
    let floor = if !up && !down && (facade(b) || matches!(b, B::Wallpaper | B::Concrete)) { indoors(add(at, DIRS[dir]), get) } else { None };
    let hall = (floor.is_some() || b == B::Wallpaper) && !up && !down && lofty(add(at, DIRS[dir]), get);
    if (facade(b) || b == B::Concrete) && !hall {
        match floor {
            Some(B::Tile) => return L::Paint,
            Some(f) => return paper(at[1], f),
            None => {}
        }
    }
    match b {
        B::Grass | B::Chalk if up => L::Grass,
        B::Grass | B::Chalk if down => L::Dirt,
        B::Grass | B::Chalk => L::GrassSide,
        B::Dirt => L::Dirt,
        B::Sand => L::Sand,
        B::Asphalt => L::Asphalt,
        B::Mark if up => {
            let along = |s: Cell| get([at[0] + s[0], at[1], at[2] + s[2]]) == B::Mark;
            if along([0, 0, 1]) || along([0, 0, -1]) { L::MarkZ } else { L::MarkX }
        }
        B::Mark => L::Asphalt,
        B::Walk => L::Walk,
        B::Concrete => L::Concrete,
        B::Panel => L::Panel,
        B::PanelB => L::PanelB,
        B::Brick => L::Brick,
        B::BrickY => L::BrickY,
        B::Stucco => L::Stucco,
        B::StuccoG => L::StuccoG,
        B::BrickW => L::BrickW,
        B::StuccoR => L::StuccoR,
        B::StuccoB => L::StuccoB,
        B::PanelT => L::PanelT,
        // Край перекрытия у лестницы и в проломе: плита, а не плитка на боку.
        B::Floor | B::Tile | B::Carpet | B::Parquet | B::Lino if !up => L::Ceiling,
        B::Carpet => L::Carpet,
        B::Parquet => L::Parquet,
        B::Lino => L::Lino,
        B::StuccoY => L::StuccoY,
        B::Clinker => L::Clinker,
        B::Siding => L::Siding,
        B::Paver => L::Paver,
        B::Granite => L::Granite,
        B::Hedge => L::Hedge,
        B::Wood => L::Wood,
        B::WoodD => L::WoodD,
        B::Roof if down => L::Ceiling,
        // Торец плоской крыши — та же стена, что под ним, а не метровая полоса рубероида.
        B::Roof if !up && facade(get(add(at, [0, -1, 0]))) && !full(get(add(at, [0, 1, 0]))) => face(get(add(at, [0, -1, 0])), dir, add(at, [0, -1, 0]), get),
        B::Roof => L::Roof,
        B::RoofR => L::RoofR,
        B::Metal => L::Metal,
        B::Floor => L::Floor,
        B::Tile => L::Tile,
        B::Wallpaper => if floor == Some(B::Tile) || hall { L::Paint } else { paper(at[1], floor.unwrap_or(B::Floor)) },
        B::Rail if up => L::Rail,
        B::Rail | B::Gravel => L::Gravel,
        B::Log if up || down => L::LogEnd,
        // Столб в стене или у стены обшит доской, кора бывает только у дерева и поленницы.
        B::Log if post(at, get) => L::WoodD,
        B::Log => L::Bark,
        B::Leaves => L::Leaves,
        B::Pine => L::Pine,
        B::Burnt => L::Burnt,
        B::Slime => L::Slime,
        B::Cloth => L::Cloth,
        B::Moss => L::Moss,
        B::Snow => L::Snow,
        B::Water => L::Water,
        // Проём заложили другим кирпичом: заплату видно на любой стене.
        B::Bricked if DIRS.iter().any(|d| get(add(at, *d)) == B::BrickW) => L::Brick,
        B::Bricked => L::BrickW,
        _ => L::Concrete,
    }
}

/// Кусок формы: брусок внутри клетки. Лицо смотрит на +Z, потом брусок поворачивают.
#[derive(Clone, Copy)]
pub struct Piece {
    pub lo: V3,
    pub hi: V3,
    pub faces: [L; 6],
}
fn brick(lo: V3, hi: V3, l: L) -> Piece {
    Piece { lo, hi, faces: [l; 6] }
}
impl Piece {
    fn front(mut self, l: L) -> Self {
        self.faces[4] = l;
        self
    }
    fn back(mut self, l: L) -> Self {
        self.faces[5] = l;
        self
    }
    fn top(mut self, l: L) -> Self {
        self.faces[2] = l;
        self
    }
    /// Лежит ли грань dir бруска p внутри этого бруска: тогда её не видно.
    pub fn hides(&self, p: &Piece, dir: usize) -> bool {
        const E: f32 = 1e-4;
        let n = dir / 2;
        let inside = if dir.is_multiple_of(2) { self.lo[n] <= p.hi[n] + E && self.hi[n] > p.hi[n] + E } else { self.hi[n] >= p.lo[n] - E && self.lo[n] < p.lo[n] - E };
        inside && (0..3).filter(|&i| i != n).all(|i| self.lo[i] <= p.lo[i] + E && self.hi[i] >= p.hi[i] - E)
    }
    /// Повернуть на k четвертей вокруг середины клетки: лицо с +Z уходит на `TURNS[k]`.
    pub fn turn(self, k: usize) -> Self {
        let mut p = self;
        for _ in 0..k {
            let (lo, hi, f) = (p.lo, p.hi, p.faces);
            p.lo = [lo[2], lo[1], 1.0 - hi[0]];
            p.hi = [hi[2], hi[1], 1.0 - lo[0]];
            p.faces = [f[4], f[5], f[2], f[3], f[1], f[0]];
        }
        p
    }
}

/// Плоскость с прозрачностью внутри клетки: решётка, стекло, колосья. Видна с обеих сторон.
#[derive(Clone, Copy)]
pub struct Sheet {
    /// Нижние углы, высота вверх.
    pub a: [f32; 2],
    pub b: [f32; 2],
    pub y: [f32; 2],
    pub layer: L,
}

/// Форма блока: бруски и плоскости.
#[derive(Default)]
pub struct Shape {
    pub pieces: Vec<Piece>,
    pub sheets: Vec<Sheet>,
}

pub fn add(c: Cell, d: Cell) -> Cell {
    [c[0] + d[0], c[1] + d[1], c[2] + d[2]]
}
pub fn hash(c: Cell) -> u32 {
    let h = (c[0] as u32).wrapping_mul(0x9E37_79B1) ^ (c[1] as u32).wrapping_mul(0x85EB_CA77) ^ (c[2] as u32).wrapping_mul(0xC2B2_AE3D);
    (h ^ (h >> 15)).wrapping_mul(0x27D4_EB2F) >> 8
}

/// Соседи по линии из клеток: забору, побелке. По диагонали — только где угол не занят.
pub fn chain(c: Cell, get: &impl Fn(Cell) -> B, on: fn(B) -> bool) -> Vec<Cell> {
    let on = |x: i32, z: i32| on(get(add(c, [x, 0, z])));
    (0..9).map(|k| [k % 3 - 1, k / 3 - 1]).filter(|&[x, z]| (x, z) != (0, 0) && on(x, z) && (x == 0 || z == 0 || !on(x, 0) && !on(0, z))).map(|[x, z]| add(c, [x, 0, z])).collect()
}
/// Точка линии в клетке, от её угла. Лесенка и дуга из клеток выпрямляются в плавную линию,
/// длинные прямые, углы между ними и развилки стоят посередине клеток.
pub fn bend(c: Cell, get: &impl Fn(Cell) -> B, on: fn(B) -> bool) -> [f32; 2] {
    const REACH: usize = 3;
    // Прямая сторона площадки длиннее любой прямой части дуги.
    const SIDE: i32 = 5;
    let run = |d: Cell| (1..SIDE).take_while(|n| on(get([c[0] + d[0] * n, c[1], c[2] + d[2] * n]))).count() as i32;
    if [[1, 0, 0], [0, 0, 1]].iter().any(|d| run(*d) + run([-d[0], 0, -d[2]]) + 1 >= SIDE) {
        return [0.5; 2];
    }
    let &[a, b] = &chain(c, get, on)[..] else { return [0.5; 2] };
    // Идём по линии в обе стороны, пока она не ветвится.
    let walk = |from: Cell| {
        let (mut path, mut last) = (vec![from], c);
        while path.len() < REACH {
            let now = path[path.len() - 1];
            let next: Vec<Cell> = chain(now, get, on).into_iter().filter(|n| *n != last).collect();
            let [n] = next[..] else { break };
            last = now;
            path.push(n);
        }
        path
    };
    let (p, q) = (walk(a), walk(b));
    let n = p.len().min(q.len());
    let (mut sum, mut all) = ([0.0; 2], (n + 1) as f32);
    for i in 0..n {
        let w = (n - i) as f32;
        for m in [p[i], q[i]] {
            sum = [sum[0] + (m[0] - c[0]) as f32 * w, sum[1] + (m[2] - c[2]) as f32 * w];
        }
        all += 2.0 * w;
    }
    sum.map(|v| 0.5 + v / all)
}
/// Забор любого вида.
pub fn fencing(b: B) -> bool {
    b.rail() || b == B::Profile
}
/// Забор, который идёт лесенкой: плоскости от точки в клетке к серединам до соседних и столб. None — забор прямой.
fn slanting(b: B, c: Cell, get: &impl Fn(Cell) -> B) -> Option<Shape> {
    if TURNS.iter().any(|d| full(get(add(c, *d)))) {
        return None;
    }
    let near = chain(c, get, fencing);
    let p = bend(c, get, fencing);
    let ends: Vec<[f32; 2]> = near.iter().map(|n| {
        let q = if TURNS.iter().any(|d| full(get(add(*n, *d)))) { [0.5; 2] } else { bend(*n, get, fencing) };
        [((n[0] - c[0]) as f32 + q[0] + p[0]) / 2.0, ((n[2] - c[2]) as f32 + q[1] + p[1]) / 2.0]
    }).collect();
    let straight = |n: &Cell, e: &[f32; 2]| (n[0] == c[0] || n[2] == c[2]) && (e[0] - 0.5).abs().min((e[1] - 0.5).abs()) < 1e-3;
    if p == [0.5; 2] && near.iter().zip(&ends).all(|(n, e)| straight(n, e)) {
        return None;
    }
    let (layer, post) = match b {
        B::Iron => (L::Iron, L::Metal),
        B::Picket => (L::Picket, L::WoodD),
        B::Profile => (L::Profile, L::Metal),
        _ => (L::Fence, L::Metal),
    };
    let mut s = Shape::default();
    s.sheets.extend(ends.iter().map(|e| Sheet { a: p, b: *e, y: [0.0, 1.0], layer }));
    if (c[0] + c[2]) & 1 == 0 || near.len() != 2 {
        s.pieces.push(brick([p[0] - 0.05, 0.0, p[1] - 0.05], [p[0] + 0.05, 1.0, p[1] + 0.05], post));
    }
    Some(s)
}

/// Куда смотрит мебель: спиной к стене, лицом в комнату.
pub fn facing(c: Cell, get: &impl Fn(Cell) -> B) -> usize {
    let score = |k: usize| {
        let (front, back) = (get(add(c, TURNS[k])), get(add(c, TURNS[(k + 2) % 4])));
        i32::from(full(back)) * 2 + i32::from(front == B::Air) - i32::from(full(front)) * 2
    };
    (0..4).max_by_key(|&k| (score(k), 4 - k)).unwrap_or(0)
}
/// Шкаф, которым подпёрли дверь, стоит к ней спиной, коврик лежит вдоль порога. Двери рядом уже нет — спиной к стене.
pub fn braced(c: Cell, get: &impl Fn(Cell) -> B) -> usize {
    let door = |c: Cell| (0..4).find(|&k| is_door(get(add(c, TURNS[(k + 2) % 4]))));
    door(c).or_else(|| door(add(c, [0, -1, 0]))).unwrap_or_else(|| facing(c, get))
}
/// Какой стороной висит лестница: спиной к стене, которая идёт вдоль неё дольше всего. Сторона одна на всю высоту,
/// иначе у угла дома и мимо окон куски лестницы поворачиваются в разные стороны.
pub fn ladder(c: Cell, get: &impl Fn(Cell) -> B) -> usize {
    let on = |y: i32| get([c[0], y, c[2]]) == B::Ladder;
    let low = (0..c[1]).rev().take_while(|&y| on(y)).last().unwrap_or(c[1]);
    let high = (c[1]..world::NY).take_while(|&y| on(y)).last().unwrap_or(c[1]);
    let wall = |k: usize| (low..=high).filter(|&y| full(get(add([c[0], y, c[2]], TURNS[(k + 2) % 4])))).count();
    (0..4).max_by_key(|&k| (wall(k), 4 - k)).unwrap_or(0)
}
/// Дверь и окно стоят вдоль стены. true — стена идёт вдоль X.
pub fn wall_along_x(c: Cell, get: &impl Fn(Cell) -> B, same: impl Fn(B) -> bool) -> bool {
    // Обе половины двери стоят одинаково, даже когда сверху по бокам окна, а не стена.
    let half = [1, -1].map(|y| add(c, [0, y, 0])).into_iter().find(|h| is_door(get(c)) && is_door(get(*h)));
    let n = |d: Cell| {
        let score = |c: Cell| {
            let b = get(add(c, d));
            i32::from(full(b)) * 2 + i32::from(same(b) || pane(b))
        };
        score(c) + half.map_or(0, score)
    };
    n([1, 0, 0]) + n([-1, 0, 0]) >= n([0, 0, 1]) + n([0, 0, -1])
}
/// Оконный проём: стекло, за решёткой тоже, распахнутая рама или доски на нём.
pub fn pane(b: B) -> bool {
    matches!(b, B::Glass | B::Grate | B::Planks | B::Sash)
}
pub fn is_door(b: B) -> bool {
    b.door()
}

/// Длинная мебель на две клетки: ось и какая это половина (0 — изголовье, 1 — хвост). None — стоит одна.
pub fn pair(c: Cell, b: B, get: &impl Fn(Cell) -> B) -> Option<(usize, usize)> {
    [(0, [1, 0, 0]), (2, [0, 0, 1])].into_iter().find_map(|(axis, d)| {
        let m = [-d[0], 0, -d[2]];
        if get(add(c, d)) == b && get(add(c, m)) != b {
            Some((axis, 0))
        } else if get(add(c, m)) == b {
            Some((axis, 1))
        } else {
            None
        }
    })
}

/// Куда поднимается лестница.
pub fn climb(c: Cell, get: &impl Fn(Cell) -> B) -> usize {
    world::ground::climb(get, c)
}

/// Форма блока, который не занимает клетку целиком.
/// Обысканный ящик или шкаф простыми брусками: дверцы распахнуты, внутри пусто или остаток вещей (`kept`).
/// `bare` — вынесен до игроков: одной дверцы нет.
pub fn searched(b: B, c: Cell, get: &impl Fn(Cell) -> B, kept: bool, bare: bool) -> Shape {
    let low = get(add(c, [0, -1, 0])) != b;
    let k = facing(if low { c } else { add(c, [0, -1, 0]) }, get);
    let mut s = shape(b, c, get);
    let inside = match (b == B::Fridge, kept) {
        (false, false) => L::Hollow,
        (false, true) => L::Leftover,
        (true, false) => L::Cold,
        (true, true) => L::ColdLeft,
    };
    // Перед дверцей должно быть пусто, иначе она упрётся в соседнюю вещь.
    let clear = get(add(c, TURNS[k])) == B::Air;
    let mut leaf = |lo: V3, hi: V3, l: L| {
        if clear {
            s.pieces.push(brick(lo, hi, l).turn(k));
        }
    };
    let pair = |hi: f32, l: L, leaf: &mut dyn FnMut(V3, V3, L)| {
        leaf([0.02, 0.0, 0.88], [0.05, hi, 1.32], l);
        if !bare {
            leaf([0.95, 0.0, 0.88], [0.98, hi, 1.32], l);
        }
    };
    match b {
        B::Fridge => leaf([0.84, if low { 0.04 } else { 0.0 }, 0.86], [0.92, if low { 1.0 } else { 0.75 }, 1.5], L::Enamel),
        B::Cabinet => pair(0.84, L::Wood, &mut leaf),
        B::Wardrobe => pair(if low { 1.0 } else { 0.92 }, L::WoodD, &mut leaf),
        B::MedBox => leaf([0.15, 0.3, 0.32], [0.18, 0.95, 0.86], L::Enamel),
        B::Locker => leaf([0.84, 0.06, 0.84], [0.9, 0.88, 1.42], L::Metal),
        // Две дверцы ящиков отогнуты.
        B::Mail if !low => {
            leaf([0.1, 0.1, 0.3], [0.13, 0.35, 0.62], L::Metal);
            if !bare {
                leaf([0.52, 0.4, 0.3], [0.55, 0.65, 0.56], L::Metal);
            }
        }
        // Рядом бумажник из кармана.
        B::Remains => s.pieces.push(brick([0.86, 0.0, 0.5], [0.98, 0.02, 0.6], L::Cloth).turn(k)),
        B::Crate if !bare => s.pieces.push(brick([0.95, 0.0, 0.1], [0.99, 0.84, 0.9], L::Wood)),
        _ => {}
    }
    match b {
        // Ручка и щель дверцы ушли вместе с ней.
        B::Fridge => s.pieces = [s.pieces[0]].into_iter().chain(s.pieces.last().copied().filter(|_| clear)).collect(),
        B::Shelf => s.pieces.retain(|p| p.faces[0] != L::Books),
        _ => {}
    }
    match b {
        B::Shelf if kept => s.pieces.push(brick([0.2, 0.06, 0.2], [0.5, 0.3, 0.5], L::Carton).turn(k)),
        B::Shelf | B::Mail | B::Remains => {}
        B::Crate => s.pieces[0].faces[2] = inside,
        _ => {
            let front = brick([0.0; 3], [1.0; 3], L::Wood).front(inside).turn(k).faces;
            for (f, n) in s.pieces[0].faces.iter_mut().zip(front) {
                if n == inside {
                    *f = inside;
                }
            }
        }
    }
    s
}
pub fn shape(b: B, c: Cell, get: &impl Fn(Cell) -> B) -> Shape {
    let mut s = Shape::default();
    let below = get(add(c, [0, -1, 0]));
    let above = get(add(c, [0, 1, 0]));
    // Высокая мебель повёрнута так же, как её нижняя половина.
    let base = if below == b { add(c, [0, -1, 0]) } else { c };
    let (low, tall) = (below != b, below == b || above == b);
    match b {
        B::Door | B::Locked | B::Boards | B::DoorOpen | B::Steel | B::SteelOpen | B::SteelLocked => {
            let top = is_door(below);
            let (l, x) = match (b, top) {
                (B::Locked, true) => (L::LockTop, 0.05),
                (B::Locked, false) => (L::LockLow, 0.05),
                (B::Steel | B::SteelOpen | B::SteelLocked, true) => (L::SteelTop, 0.07),
                (B::Steel | B::SteelOpen | B::SteelLocked, false) => (L::SteelLow, 0.07),
                (B::Boards, true) => (L::PlankTop, 0.09),
                (B::Boards, false) => (L::PlankLow, 0.09),
                (_, true) => (L::DoorTop, 0.05),
                (_, false) => (L::DoorLow, 0.05),
            };
            let along = wall_along_x(c, get, is_door);
            let side = if matches!(b, B::Steel | B::SteelOpen | B::SteelLocked) { L::Metal } else { L::WoodD };
            let leaf = if b.ajar() {
                // Створка распахнута к косяку.
                brick([0.02, 0.0, 0.0], [0.12, 1.0, 1.0], side).turn(1).front(l).back(l).turn(3)
            } else {
                brick([0.0, 0.0, 0.5 - x], [1.0, 1.0, 0.5 + x], side).front(l).back(l)
            };
            s.pieces.push(if along { leaf } else { leaf.turn(1) });
        }
        B::Glass | B::Grate => {
            let y = [0.0, 1.0];
            let along = wall_along_x(c, get, pane);
            let at = |t: f32, layer: L| if along { Sheet { a: [0.0, t], b: [1.0, t], y, layer } } else { Sheet { a: [t, 0.0], b: [t, 1.0], y, layer } };
            s.sheets.push(at(0.5, L::Glass));
            if b == B::Grate {
                // Прутья со стороны улицы: там под стеной нет настеленного пола.
                let room = |d: i32| get(if along { [c[0], world::G, c[2] + d] } else { [c[0] + d, world::G, c[2]] }).floor();
                s.sheets.push(at(if room(1) && !room(-1) { 0.06 } else { 0.94 }, L::Grille));
            }
        }
        B::Sash => {
            // Две створки распахнуты внутрь комнаты, проём пустой.
            let along = wall_along_x(c, get, pane);
            let inside = |k: usize| indoors(add(c, TURNS[k]), get).is_some();
            let far = if along { inside(0) || !inside(2) } else { inside(1) || !inside(3) };
            let (from, to) = if far { (0.5, 1.0) } else { (0.0, 0.5) };
            // Створка одна на всю высоту окна: обвязка сверху и снизу только у крайних клеток, между стёклами тонкий горбылёк.
            let (foot, head) = (if below == b { 0.012 } else { 0.06 }, if above == b { 0.988 } else { 0.94 });
            let (a, e) = (from + 0.012, to - 0.012);
            for (x, w) in [(0.035, 0.02), (0.965, 0.02)] {
                let mut bar = |y: [f32; 2], z: [f32; 2]| {
                    let p = brick([x - w, y[0], z[0]], [x + w, y[1], z[1]], L::Trim);
                    // Поворот вокруг середины клетки: вдоль Z комната остаётся с той же стороны.
                    s.pieces.push(if along { p } else { Piece { lo: [p.lo[2], p.lo[1], p.lo[0]], hi: [p.hi[2], p.hi[1], p.hi[0]], ..p } });
                };
                bar([0.0, 1.0], [a, a + 0.05]);
                bar([0.0, 1.0], [e - 0.05, e]);
                bar([0.0, foot], [a + 0.05, e - 0.05]);
                bar([head, 1.0], [a + 0.05, e - 0.05]);
                let (a, e) = (a + 0.05, e - 0.05);
                s.sheets.push(if along { Sheet { a: [x, a], b: [x, e], y: [foot, head], layer: L::Glass } } else { Sheet { a: [a, x], b: [e, x], y: [foot, head], layer: L::Glass } });
            }
        }
        B::Welded => {
            // Железная дверь, поперёк неё лист, по краю листа — шов.
            let top = below == b;
            let (lo, hi) = if top { (0.0, 0.88) } else { (0.14, 1.0) };
            let l = if top { L::SteelTop } else { L::SteelLow };
            let mut v = vec![brick([0.0, 0.0, 0.44], [1.0, 1.0, 0.56], L::Metal).front(l).back(l)];
            for (a, e) in [(0.40, 0.44), (0.56, 0.60)] {
                v.push(brick([0.06, lo, a], [0.94, hi, e], L::Tin));
                let (a, e) = (a - 0.012, e + 0.012);
                v.extend([0.045, 0.925].map(|x| brick([x, lo, a], [x + 0.03, hi, e], L::CarSoot)));
                let y = if top { hi } else { lo - 0.03 };
                v.push(brick([0.045, y, a], [0.955, y + 0.03, e], L::CarSoot));
            }
            let along = wall_along_x(c, get, |n| n == b);
            s.pieces.extend(v.into_iter().map(|p| if along { p } else { p.turn(1) }));
        }
        B::Prop => {
            let k = braced(c, get);
            s.pieces.push(brick([0.02, 0.0, 0.04], [0.98, if below == b { 0.92 } else { 1.0 }, 0.88], L::WoodD).front(L::WardrobeFront).turn(k));
        }
        B::Mat => s.pieces.push(brick([0.1, 0.0, 0.2], [0.9, 0.03, 0.8], L::Rug).turn(braced(c, get))),
        B::Mail => {
            // Нижняя клетка пустая до пояса: ящики висят на стене.
            let k = facing(base, get);
            s.pieces.push(brick([0.05, if low { 0.7 } else { 0.0 }, 0.0], [0.95, if low { 1.0 } else { 0.75 }, 0.28], L::Metal).turn(k));
            if !low {
                for (x, y) in [(0.1, 0.1), (0.52, 0.1), (0.1, 0.4), (0.52, 0.4)] {
                    s.pieces.push(brick([x, y, 0.28], [x + 0.38, y + 0.25, 0.295], L::CarB).turn(k));
                }
            }
        }
        B::Remains => {
            let k = facing(c, get);
            for (lo, hi, l) in [([0.3, 0.0, 0.03], [0.7, 0.68, 0.3], L::Cloth), ([0.42, 0.68, 0.1], [0.58, 0.8, 0.3], L::CarG), ([0.4, 0.8, 0.09], [0.6, 0.93, 0.31], L::Plastic), ([0.33, 0.0, 0.3], [0.47, 0.17, 0.86], L::CarB), ([0.53, 0.0, 0.3], [0.67, 0.17, 0.86], L::CarB), ([0.33, 0.0, 0.86], [0.47, 0.21, 0.98], L::Plastic), ([0.53, 0.0, 0.86], [0.67, 0.21, 0.98], L::Plastic)] {
                s.pieces.push(brick(lo, hi, l).turn(k));
            }
        }
        B::Rope => {
            s.pieces.push(brick([0.47, 0.0, 0.47], [0.53, 1.0, 0.53], L::Wood));
        }
        B::Planks => {
            // Три доски вразнобой на двух стойках, между ними щели.
            let mut put = |lo: V3, hi: V3, l: L| {
                let p = brick(lo, hi, l);
                s.pieces.push(if wall_along_x(c, get, pane) { p } else { p.turn(1) });
            };
            put([0.06, 0.0, 0.46], [0.14, 1.0, 0.52], L::WoodD);
            put([0.86, 0.0, 0.46], [0.94, 1.0, 0.52], L::WoodD);
            for (k, y) in [0.03, 0.36, 0.69].into_iter().enumerate() {
                let z = 0.40 + ((c[0] + c[1] + c[2]) as usize + k) as f32 % 2.0 * 0.012;
                put([0.0, y, z], [1.0, y + 0.27, z + 0.06], L::Board);
            }
        }
        B::Fence | B::Iron | B::Picket | B::Profile if let Some(line) = slanting(b, c, get) => s = line,
        B::Fence | B::Iron | B::Picket => {
            let layer = match b {
                B::Iron => L::Iron,
                B::Picket => L::Picket,
                _ => L::Fence,
            };
            let link = |d: Cell| {
                let n = get(add(c, d));
                n.rail() || n == B::Profile || full(n)
            };
            let y = [0.0, 1.0];
            let n = TURNS.map(link);
            if n[1] || n[3] || !(n[0] || n[2]) {
                let (a, e) = if n[1] || n[3] { (if n[3] { 0.0 } else { 0.5 }, if n[1] { 1.0 } else { 0.5 }) } else { (0.0, 1.0) };
                s.sheets.push(Sheet { a: [a, 0.5], b: [e, 0.5], y, layer });
            }
            if n[0] || n[2] {
                s.sheets.push(Sheet { a: [0.5, if n[2] { 0.0 } else { 0.5 }], b: [0.5, if n[0] { 1.0 } else { 0.5 }], y, layer });
            }
            // Столб через клетку и на углах.
            if (c[0] + c[2]) & 1 == 0 || (n[0] || n[2]) && (n[1] || n[3]) {
                s.pieces.push(brick([0.44, 0.0, 0.44], [0.56, 1.0, 0.56], if b == B::Picket { L::WoodD } else { L::Metal }));
            }
        }
        B::Profile => {
            let link = TURNS.map(|d| {
                let n = get(add(c, d));
                n.rail() || n == b || full(n)
            });
            let (z, x) = (link[0] || link[2], link[1] || link[3] || !(link[0] || link[2]));
            if x {
                s.pieces.push(brick([if link[3] || !z { 0.0 } else { 0.5 }, 0.0, 0.48], [if link[1] || !z { 1.0 } else { 0.5 }, 1.0, 0.52], L::Profile));
            }
            if z {
                s.pieces.push(brick([0.48, 0.0, if link[2] || !x { 0.0 } else { 0.5 }], [0.52, 1.0, if link[0] || !x { 1.0 } else { 0.5 }], L::Profile));
            }
            // Труба, на которой держится лист.
            if (c[0] + c[2]) & 1 == 0 || x && z {
                s.pieces.push(brick([0.45, 0.0, 0.45], [0.55, 1.0, 0.55], L::Metal));
            }
        }
        B::Flowers => {
            let j = (hash(c) & 15) as f32 / 100.0;
            let y = [0.0, 0.42 + j];
            s.sheets.push(Sheet { a: [0.02 + j, 0.05], b: [0.98, 0.95 - j], y, layer: L::Bloom });
            s.sheets.push(Sheet { a: [0.02, 0.95 - j], b: [0.98 - j, 0.05], y, layer: L::Bloom });
        }
        B::Ladder => {
            // Две стойки и четыре перекладины. Стоит дальше карнизов и отливов, к стене прикреплена скобами.
            let k = ladder(c, get);
            for x in [0.2, 0.75] {
                s.pieces.push(brick([x, 0.0, 0.30], [x + 0.05, 1.0, 0.35], L::Metal).turn(k));
            }
            for y in [0.1, 0.35, 0.6, 0.85] {
                s.pieces.push(brick([0.25, y, 0.31], [0.75, y + 0.035, 0.34], L::Metal).turn(k));
            }
            if c[1] % 3 == 0 && full(get(add(c, TURNS[(k + 2) % 4]))) {
                for x in [0.205, 0.755] {
                    s.pieces.push(brick([x, 0.47, 0.0], [x + 0.04, 0.51, 0.30], L::Metal).turn(k));
                }
            }
        }
        B::Crop => {
            let j = (hash(c) & 15) as f32 / 100.0;
            let y = [0.0, 0.85 + j];
            s.sheets.push(Sheet { a: [0.05 + j, 0.1], b: [0.95, 0.9 - j], y, layer: L::Crop });
            s.sheets.push(Sheet { a: [0.05, 0.9 - j], b: [0.95 - j, 0.1], y, layer: L::Crop });
        }
        B::Candle => {
            s.pieces.push(brick([0.43, 0.0, 0.43], [0.57, 0.22, 0.57], L::Wax));
            s.pieces.push(brick([0.475, 0.22, 0.475], [0.525, 0.32, 0.525], L::Flame));
            s.pieces.push(brick([0.36, 0.0, 0.36], [0.64, 0.03, 0.64], L::Metal));
        }
        B::Stair => {
            let k = climb(c, get);
            for (y, z) in [(0.0, 0.0), (0.25, 0.25), (0.5, 0.5), (0.75, 0.75)] {
                s.pieces.push(brick([0.0, y, z], [1.0, y + 0.25, 1.0], L::Concrete).turn(k));
            }
        }
        B::Bed => {
            let (axis, half) = pair(c, b, get).unwrap_or((9, 0));
            if axis == 9 {
                // Одна клетка — матрас на полу.
                s.pieces.push(brick([0.06, 0.0, 0.03], [0.94, 0.18, 0.97], L::Sheet));
                s.pieces.push(brick([0.04, 0.02, 0.3], [0.96, 0.24, 0.98], L::Blanket));
            } else {
                let mut v = if half == 0 {
                    vec![
                        brick([0.02, 0.0, 0.0], [0.98, 0.95, 0.08], L::WoodD),
                        brick([0.04, 0.12, 0.08], [0.96, 0.32, 1.0], L::WoodD),
                        brick([0.06, 0.32, 0.08], [0.94, 0.5, 1.0], L::Sheet),
                        brick([0.16, 0.5, 0.14], [0.84, 0.62, 0.5], L::Sheet),
                        brick([0.03, 0.3, 0.62], [0.97, 0.56, 1.0], L::Blanket),
                        brick([0.04, 0.0, 0.0], [0.14, 0.12, 0.12], L::WoodD),
                        brick([0.86, 0.0, 0.0], [0.96, 0.12, 0.12], L::WoodD),
                    ]
                } else {
                    vec![
                        brick([0.02, 0.0, 0.92], [0.98, 0.6, 1.0], L::WoodD),
                        brick([0.04, 0.12, 0.0], [0.96, 0.32, 0.92], L::WoodD),
                        brick([0.03, 0.3, 0.0], [0.97, 0.56, 0.92], L::Blanket),
                    ]
                };
                if axis == 0 {
                    v = v.into_iter().map(|p| p.turn(1)).collect();
                }
                s.pieces = v;
            }
        }
        B::Sofa => {
            let p = pair(c, b, get);
            let axis = p.map_or(0, |p| p.0);
            // Спинка у стены поперёк длины.
            let sides = if axis == 0 { [0, 2] } else { [1, 3] };
            let k = sides.into_iter().find(|&k| full(get(add(c, TURNS[(k + 2) % 4])))).unwrap_or(sides[0]);
            s.pieces.push(brick([0.0, 0.1, 0.1], [1.0, 0.42, 0.92], L::Sofa).turn(k));
            s.pieces.push(brick([0.0, 0.1, 0.02], [1.0, 0.88, 0.26], L::Sofa).turn(k));
            // Подлокотник с внешней стороны.
            let end = |s: i32| {
                let right = TURNS[(k + 1) % 4];
                get(add(c, [right[0] * s, 0, right[2] * s])) != b
            };
            if end(1) {
                s.pieces.push(brick([0.86, 0.05, 0.04], [1.0, 0.62, 0.94], L::Sofa).turn(k));
            }
            if end(-1) {
                s.pieces.push(brick([0.0, 0.05, 0.04], [0.14, 0.62, 0.94], L::Sofa).turn(k));
            }
        }
        B::Table => {
            s.pieces.push(brick([0.02, 0.7, 0.02], [0.98, 0.77, 0.98], L::WoodD));
            s.pieces.push(brick([0.1, 0.62, 0.1], [0.9, 0.7, 0.9], L::WoodD));
            for (x, z) in [(0.06, 0.06), (0.86, 0.06), (0.06, 0.86), (0.86, 0.86)] {
                s.pieces.push(brick([x, 0.0, z], [x + 0.08, 0.7, z + 0.08], L::WoodD));
            }
            match hash(c) % 4 {
                0 => s.pieces.push(brick([0.3, 0.77, 0.4], [0.42, 0.9, 0.52], L::Enamel)),
                1 => s.pieces.push(brick([0.45, 0.77, 0.3], [0.75, 0.82, 0.52], L::Books)),
                _ => {}
            }
        }
        B::Tv => {
            let k = facing(c, get);
            s.pieces.push(brick([0.05, 0.0, 0.12], [0.95, 0.42, 0.82], L::WoodD).turn(k));
            s.pieces.push(brick([0.14, 0.42, 0.2], [0.86, 0.98, 0.72], L::Plastic).front(L::Screen).turn(k));
        }
        B::Bath => {
            let (axis, half) = pair(c, b, get).unwrap_or((2, 0));
            let mut v = vec![
                brick([0.04, 0.0, 0.0], [0.96, 0.22, 1.0], L::Enamel),
                brick([0.04, 0.22, 0.0], [0.14, 0.62, 1.0], L::Enamel),
                brick([0.86, 0.22, 0.0], [0.96, 0.62, 1.0], L::Enamel),
            ];
            v.push(if half == 0 { brick([0.14, 0.22, 0.04], [0.86, 0.62, 0.14], L::Enamel) } else { brick([0.14, 0.22, 0.86], [0.86, 0.62, 0.96], L::Enamel) });
            if half == 0 {
                v.push(brick([0.46, 0.62, 0.06], [0.54, 0.82, 0.12], L::Metal));
                v.push(brick([0.46, 0.78, 0.06], [0.54, 0.84, 0.26], L::Metal));
            }
            s.pieces = v.into_iter().map(|p| if axis == 0 { p.turn(1) } else { p }).collect();
        }
        B::Fridge => {
            let k = facing(base, get);
            let hi = if tall && low { 1.0 } else if tall { 0.75 } else { 0.95 };
            s.pieces.push(brick([0.08, if low { 0.04 } else { 0.0 }, 0.05], [0.92, hi, 0.86], L::Enamel).front(L::FridgeFront).turn(k));
            s.pieces.push(brick([0.14, if low { 0.45 } else { 0.1 }, 0.86], [0.19, if low { 0.85 } else { 0.4 }, 0.91], L::Metal).turn(k));
            if !low {
                // Щель между дверцами.
                s.pieces.push(brick([0.08, 0.0, 0.05], [0.92, 0.015, 0.865], L::Plastic).turn(k));
            }
        }
        B::Cabinet => {
            let k = facing(c, get);
            s.pieces.push(brick([0.03, 0.0, 0.05], [0.97, 0.84, 0.88], L::Wood).front(L::CabinetFront).turn(k));
            s.pieces.push(brick([0.0, 0.84, 0.02], [1.0, 0.9, 0.93], L::Ceiling).turn(k));
        }
        B::Wardrobe => {
            let k = facing(base, get);
            let hi = if tall && !low { 0.92 } else { 1.0 };
            s.pieces.push(brick([0.02, 0.0, 0.04], [0.98, hi, 0.88], L::WoodD).front(L::WardrobeFront).turn(k));
        }
        B::MedBox => {
            let k = facing(c, get);
            s.pieces.push(brick([0.15, 0.3, 0.02], [0.85, 0.95, 0.32], L::Enamel).front(L::MedFront).turn(k));
        }
        B::Shelf => {
            let k = facing(base, get);
            s.pieces.push(brick([0.02, 0.0, 0.06], [0.98, 1.0, 0.12], L::WoodD).turn(k));
            for x in [0.02, 0.92] {
                s.pieces.push(brick([x, 0.0, 0.1], [x + 0.06, 1.0, 0.72], L::WoodD).turn(k));
            }
            for y in [0.02, 0.48] {
                s.pieces.push(brick([0.06, y, 0.1], [0.94, y + 0.04, 0.7], L::Wood).turn(k));
                let h = hash([c[0], c[1] * 2 + i32::from(y > 0.1), c[2]]);
                // Совсем пустой бывает только обысканная полка.
                if !h.is_multiple_of(5) || y < 0.1 {
                    let (a, w) = ((h >> 3 & 7) as f32 * 0.04, 0.3 + (h >> 6 & 7) as f32 * 0.05);
                    s.pieces.push(brick([0.1 + a, y + 0.04, 0.16], [(0.1 + a + w).min(0.9), y + 0.36, 0.56], L::Books).front(L::Books).turn(k));
                }
            }
            if !tall || !low {
                s.pieces.push(brick([0.02, 0.96, 0.06], [0.98, 1.0, 0.72], L::WoodD).turn(k));
            }
        }
        B::Crate => {
            s.pieces.push(brick([0.06, 0.0, 0.06], [0.94, 0.86, 0.94], L::Crate).front(L::Crate).back(L::Crate).top(L::Wood));
        }
        B::Locker => {
            let k = facing(c, get);
            s.pieces.push(brick([0.1, 0.0, 0.08], [0.9, 0.92, 0.84], L::Metal).front(L::LockerFront).turn(k));
        }
        B::Stove => {
            let k = facing(c, get);
            s.pieces.push(brick([0.08, 0.0, 0.06], [0.92, 0.88, 0.86], L::Enamel).front(L::Oven).top(L::Hob).turn(k));
            s.pieces.push(brick([0.08, 0.88, 0.04], [0.92, 1.0, 0.08], L::Enamel).turn(k));
        }
        B::Sink => {
            let k = facing(c, get);
            s.pieces.push(brick([0.1, 0.0, 0.08], [0.9, 0.7, 0.72], L::Ceiling).front(L::CabinetFront).turn(k));
            // Чаша: дно и четыре борта.
            s.pieces.push(brick([0.08, 0.7, 0.04], [0.92, 0.74, 0.78], L::Enamel).turn(k));
            for (lo, hi) in [([0.08, 0.74, 0.04], [0.92, 0.86, 0.16]), ([0.08, 0.74, 0.68], [0.92, 0.86, 0.78]), ([0.08, 0.74, 0.16], [0.18, 0.86, 0.68]), ([0.82, 0.74, 0.16], [0.92, 0.86, 0.68])] {
                s.pieces.push(brick(lo, hi, L::Enamel).turn(k));
            }
            s.pieces.push(brick([0.47, 0.86, 0.08], [0.53, 1.0, 0.14], L::Metal).turn(k));
            s.pieces.push(brick([0.47, 0.96, 0.08], [0.53, 1.0, 0.36], L::Metal).turn(k));
        }
        B::Toilet => {
            let k = facing(c, get);
            s.pieces.push(brick([0.36, 0.0, 0.24], [0.64, 0.3, 0.66], L::Enamel).turn(k));
            s.pieces.push(brick([0.3, 0.3, 0.2], [0.7, 0.42, 0.78], L::Enamel).turn(k));
            s.pieces.push(brick([0.28, 0.42, 0.22], [0.72, 0.46, 0.8], L::Plastic).turn(k));
            s.pieces.push(brick([0.26, 0.42, 0.03], [0.74, 0.82, 0.2], L::Enamel).turn(k));
        }
        B::Chair => {
            // Лицом к столу, если он рядом, иначе спиной к стене.
            let k = (0..4).find(|&k| matches!(get(add(c, TURNS[k])), B::Table | B::Desk | B::Piano)).unwrap_or_else(|| facing(c, get));
            s.pieces.push(brick([0.26, 0.42, 0.26], [0.74, 0.48, 0.74], L::WoodD).turn(k));
            s.pieces.push(brick([0.28, 0.72, 0.26], [0.72, 0.94, 0.3], L::WoodD).turn(k));
            for (x, z, h) in [(0.27, 0.26, 0.94), (0.68, 0.26, 0.94), (0.27, 0.68, 0.42), (0.68, 0.68, 0.42)] {
                s.pieces.push(brick([x, 0.0, z], [x + 0.05, h, z + 0.05], L::WoodD).turn(k));
            }
        }
        B::Bench => {
            let k = facing(c, get);
            // Вдоль соседней лавки: сиденья складываются в одну.
            let k = if get(add(c, [1, 0, 0])) == b || get(add(c, [-1, 0, 0])) == b { k & 2 } else if get(add(c, [0, 0, 1])) == b || get(add(c, [0, 0, -1])) == b { k & 2 | 1 } else { k };
            for z in [0.24, 0.44, 0.64] {
                s.pieces.push(brick([0.0, 0.42, z], [1.0, 0.47, z + 0.16], L::Wood).turn(k));
            }
            for y in [0.6, 0.78] {
                s.pieces.push(brick([0.0, y, 0.14], [1.0, y + 0.13, 0.19], L::Wood).turn(k));
            }
            for x in [0.1, 0.8] {
                s.pieces.push(brick([x, 0.0, 0.14], [x + 0.1, 0.42, 0.78], L::Metal).turn(k));
                s.pieces.push(brick([x, 0.42, 0.1], [x + 0.1, 0.9, 0.14], L::Metal).turn(k));
            }
        }
        B::Cross => {
            // Православный: короткая верхняя перекладина, длинная средняя, нижняя.
            let l = if full(below) && !matches!(below, B::Grass | B::Chalk | B::Dirt | B::Sand) { L::Metal } else { L::WoodD };
            s.pieces.push(brick([0.45, 0.0, 0.45], [0.55, 1.0, 0.55], l));
            s.pieces.push(brick([0.36, 0.82, 0.46], [0.64, 0.88, 0.54], l));
            s.pieces.push(brick([0.2, 0.62, 0.46], [0.8, 0.7, 0.54], l));
            s.pieces.push(brick([0.34, 0.3, 0.46], [0.66, 0.36, 0.54], l));
        }
        B::Post => {
            // Перекладина на двух столбах, как у футбольных ворот: лежит по низу клетки.
            let held = |c: Cell| {
                let b = get(add(c, [0, -1, 0]));
                b == B::Post || full(b)
            };
            let beam = TURNS.map(|d| get(add(c, d)) == B::Post && !(held(c) && held(add(c, d))));
            for (k, _) in beam.iter().enumerate().filter(|b| *b.1) {
                s.pieces.push(brick([0.45, 0.0, 0.5], [0.55, 0.1, 1.0], L::Metal).turn(k));
            }
            if beam.contains(&true) {
                if held(c) {
                    s.pieces.push(brick([0.445, 0.0, 0.445], [0.555, 0.105, 0.555], L::Metal));
                }
                return s;
            }
            s.pieces.push(brick([0.45, 0.0, 0.45], [0.55, 1.0, 0.55], L::Metal));
            if low && full(below) {
                // Чугунное основание.
                s.pieces.push(brick([0.36, 0.0, 0.36], [0.64, 0.12, 0.64], L::Metal));
                s.pieces.push(brick([0.41, 0.12, 0.41], [0.59, 0.55, 0.59], L::Metal));
            }
        }
        B::Lamp => {
            // Кронштейн в сторону дороги: от стены и от травы.
            let k = (0..4).find(|&k| matches!(get([c[0] + TURNS[k][0] * 2, G, c[2] + TURNS[k][2] * 2]), B::Asphalt | B::Mark | B::Paver)).unwrap_or(0);
            s.pieces.push(brick([0.46, 0.0, 0.46], [0.54, 0.42, 0.54], L::Metal));
            s.pieces.push(brick([0.46, 0.36, 0.46], [0.54, 0.43, 1.0], L::Metal).turn(k));
            s.pieces.push(brick([0.38, 0.3, 0.62], [0.62, 0.44, 1.0], L::Metal).turn(k));
            s.pieces.push(brick([0.41, 0.25, 0.65], [0.59, 0.3, 0.97], L::Enamel).turn(k));
        }
        B::Bin => {
            for (lo, hi) in [([0.3, 0.05, 0.3], [0.7, 0.62, 0.34]), ([0.3, 0.05, 0.66], [0.7, 0.62, 0.7]), ([0.3, 0.05, 0.34], [0.34, 0.62, 0.66]), ([0.66, 0.05, 0.34], [0.7, 0.62, 0.66]), ([0.3, 0.0, 0.3], [0.7, 0.05, 0.7])] {
                s.pieces.push(brick(lo, hi, L::Metal));
            }
            s.pieces.push(brick([0.34, 0.05, 0.34], [0.66, 0.48, 0.66], L::Plastic));
        }
        // Целые машины рисует `cars`, здесь военная техника из блоков.
        B::Trunk | B::CarBody | B::CarGlass => s.pieces.push(brick([0.0; 3], [1.0; 3], if b == B::CarGlass { L::CarGlass } else { L::CarA })),
        b if b.thing() => s.pieces = crate::home::pieces::far(b, c, get),
        _ => {}
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layers_match_order() {
        assert!(ALL.iter().enumerate().all(|(i, l)| *l as usize == i));
    }

    /// Ступень лежит на нижней: её дна не видно, а верх и передняя сторона остаются.
    #[test]
    fn steps_hide_their_undersides() {
        let up = |c: Cell| if c == [0, 0, 0] || c == [0, 1, 1] { B::Stair } else { B::Air };
        let s = shape(B::Stair, [0, 0, 0], &up);
        let hidden = |dir: usize| s.pieces.iter().filter(|p| s.pieces.iter().any(|q| q.hides(p, dir))).count();
        assert_eq!([0, 1, 2, 3, 4, 5].map(hidden), [0, 0, 0, 3, 0, 0]);
    }

    /// Простенок другой отделки рисуется стеной, а стык двух отделок по высоте остаётся.
    #[test]
    fn lone_block_takes_wall() {
        let lone = |c: Cell| if c == [0, 5, 0] { B::BrickY } else { B::Panel };
        assert_eq!(wall(B::BrickY, [0, 5, 0], &lone), B::Panel);
        let half = |c: Cell| if c[1] < 5 { B::Brick } else { B::Stucco };
        assert_eq!((wall(B::Stucco, [0, 5, 0], &half), wall(B::Brick, [0, 4, 0], &half)), (B::Stucco, B::Brick));
    }

    /// Мебель смотрит от стены, а форма при повороте остаётся внутри клетки.
    #[test]
    fn furniture_faces_room() {
        let wall = |d: Cell| move |c: Cell| if c == d { B::Brick } else if c == [0, 0, 0] { B::Cabinet } else { B::Air };
        for (k, t) in TURNS.iter().enumerate() {
            let back = [-t[0], 0, -t[2]];
            assert_eq!(facing([0, 0, 0], &wall(back)), k);
            let s = shape(B::Cabinet, [0, 0, 0], &wall(back));
            for p in &s.pieces {
                assert!((0..3).all(|i| p.lo[i] >= -1e-5 && p.hi[i] <= 1.0 + 1e-5 && p.lo[i] < p.hi[i]));
            }
            let front = DIRS.iter().position(|d| d == t).unwrap();
            assert_eq!(s.pieces[0].faces[front], L::CabinetFront);
        }
    }
}
