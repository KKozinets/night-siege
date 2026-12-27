//! Отделка помещений: какие где обои, плинтусы, наличники, подоконники, шторы, батареи, лампы, картины.
//!
//! Мир об этом ничего не знает: всё считается из блоков вокруг и координат, поэтому при перестройке чанка ничего не прыгает.
//! Комната — связное пустое место на высоте двух блоков над полом: выше мебели и дверей, там она всегда замкнута стенами.
use crate::blocks::{DIRS, L, TURNS, add, facade, face, full, is_door, leafy, pane, wreck};
use crate::home::{self, suite::Dress};
use crate::kit::*;
use crate::taste::{Look, Owner};
use crate::mesher::{PAD, Region, S};
use world::*;

/// Номера красок слоя `Swatch`.
pub mod paint {
    pub const WHITE: usize = 0;
    pub const CREAM: usize = 1;
    pub const MINT: usize = 2;
    pub const SKY: usize = 3;
    pub const WINE: usize = 4;
    pub const NAVY: usize = 5;
    pub const BLACK: usize = 6;
    pub const GREY: usize = 7;
    pub const CHROME: usize = 8;
    pub const BRASS: usize = 9;
    pub const DARK: usize = 10;
    pub const BROWN: usize = 11;
    pub const HONEY: usize = 12;
    pub const BIRCH: usize = 13;
    pub const BRICK: usize = 14;
    pub const MUSTARD: usize = 15;
    pub const GREEN: usize = 16;
    pub const BOARD: usize = 17;
    pub const PAPER: usize = 18;
    pub const RUBBER: usize = 19;
    pub const IRON: usize = 20;
    pub const CARD: usize = 21;
    pub const RED: usize = 22;
    pub const YELLOW: usize = 23;
    pub const BLUE: usize = 24;
    pub const BOTTLE: usize = 25;
    pub const AMBER: usize = 26;
    pub const MILK: usize = 27;
    pub const TIN: usize = 28;
    pub const PINK: usize = 29;
    pub const TEAL: usize = 30;
    pub const OLIVE: usize = 31;
    pub const STEEL: usize = 32;
    pub const SAFE: usize = 33;
    pub const SCREEN: usize = 34;
    pub const GLASS: usize = 35;
    pub const PILLOW: usize = 39;
    // Краски для белёсых слоёв: дерево, ткани, стены.
    pub const OAK: usize = 40;
    pub const AMBERWOOD: usize = 41;
    pub const WALNUT: usize = 42;
    pub const WENGE: usize = 43;
    pub const ASH: usize = 44;
    pub const CHERRY: usize = 45;
    pub const SAGE: usize = 46;
    pub const ROSE: usize = 47;
    pub const SAND: usize = 48;
    pub const COAL: usize = 49;
    pub const RUST: usize = 50;
    pub const EMERALD: usize = 51;
    pub const PLUM: usize = 52;
    pub const OCHRE: usize = 53;
    pub const ICE: usize = 54;
    pub const LILAC: usize = 55;
    pub const SLATE: usize = 56;
    pub const IVORY: usize = 57;
    pub const PETROL: usize = 58;
    pub const COGNAC: usize = 59;
    pub const LINEN: usize = 60;
    pub const PEACH: usize = 61;
    pub const SNOW: usize = 63;
}
use paint::*;

const W: i32 = S + PAD * 2;
/// Этажей по высоте: пол первого яруса на y = 1, дальше через `FLOOR`.
const TIERS: i32 = NY / FLOOR;
/// Комнаты длиннее этого видны из соседних чанков не целиком: их отделка зависит только от места, а не от размеров.
const SPAN: i32 = 11;
/// Столько клеток кроватей бывает только в казарме: в больничной палате коек не больше четырёх.
const MANY: usize = 10;

/// Сколько отделки строить.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Trim {
    #[default]
    None,
    /// Через улицу: то же, что `Big`, но грубее.
    Plain,
    /// Всё, что видно через комнату: окна, шторы, двери, лампы, батареи, картины, плинтусы — с редкими гранями. С номером этажа — только на нём и
    /// соседних, на остальных как `Plain`: так простой набор обходится без лишних граней в высоких домах.
    Big(Option<i32>),
    /// На этом этаже и на соседних — всё, до выключателей и круглых ручек, на остальных то же, что `Big`.
    Full(i32),
}
impl Trim {
    /// Как лепить то, что не вблизи.
    fn away(self, y: i32) -> Grade {
        match self {
            Trim::Full(_) | Trim::Big(None) => Grade::ROOM,
            Trim::Big(Some(t)) if (tier(y) - t).abs() <= 1 => Grade::ROOM,
            _ => Grade::STREET,
        }
    }
    /// Подробна ли отделка на этой высоте.
    pub fn near(self, y: i32) -> bool {
        matches!(self, Trim::Full(t) if (tier(y) - t).abs() <= 1)
    }
}
/// Номер этажа по высоте.
pub fn tier(y: i32) -> i32 {
    (y - 1).div_euclid(FLOOR)
}

/// Чем занята комната.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Use {
    Hall,
    Bath,
    Kitchen,
    Living,
    Sleep,
    Kids,
    /// Ремонт: обои сняты.
    Bare,
    /// Подъезд.
    Stairs,
    /// Школа, больница, магазин.
    Public,
    Ward,
    Class,
    /// Спальное помещение роты: койки одинаковые, штор нет.
    Barrack,
}

/// Вид комнаты: стены по высоте, краска дверей и окон, плинтус.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Style {
    /// Случайное число комнаты: по нему мебель подбирается в один ряд.
    pub key: u32,
    pub kind: Use,
    /// Чья квартира. None — казённое помещение.
    pub owner: Option<Owner>,
    wall: [Coat; 3],
    /// Одна стена отделана иначе: какая и чем.
    accent: Option<(usize, Coat)>,
    /// Пол и потолок, если они не те, что у самих блоков.
    floor: Option<Coat>,
    top: Option<Coat>,
    /// Посередине лежит ковёр: блоки под ним — тот же пол, что вокруг.
    rug: bool,
    /// Рейка над панелью.
    rail: Option<Coat>,
    /// Краска наличников, подоконников и дверей.
    trim: usize,
    skirt: Option<usize>,
    cornice: bool,
    drape: Option<Coat>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum What {
    /// Окно: сколько столбцов, низ и верх стекла над полом, свисают ли шторы до пола у левого и правого края, есть ли куда их раздвинуть, кончается ли там проём.
    Window { n: i32, lo: i32, hi: i32, down: [bool; 2], wide: [bool; 2], ends: [bool; 2] },
    Heater,
    Lamp(u8, f32, f32),
    Tube(bool),
    /// Картина: клетка слоя `Art`, ширина и высота.
    Frame(usize, f32, f32),
    Clock,
    /// Невыцветшее место от картины и гвоздь.
    Trace,
    Rug,
    /// Ковёр на полу: ширина и глубина в клетках.
    Mat(i32, i32),
    Board(i32),
    Mail,
    Meter,
    /// Труба мусоропровода в углу: справа ли от детали боковая стена.
    Chute(bool),
    /// Выключатель у левого или правого края простенка.
    Switch(bool),
    Socket,
    /// Плитка над кухонным рядом.
    Apron(Coat),
    /// Навесной кухонный шкафчик или вытяжка: что стоит под ним.
    Upper(B),
}
/// Вещь на стене или потолке: клетка пола у стены и куда смотрит стена.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Item {
    c: Cell,
    k: usize,
    what: What,
}

struct Room {
    style: Style,
    items: Vec<Item>,
}

/// Комнаты столба чанков с запасом по краям.
pub struct Rooms {
    label: Vec<u16>,
    /// None — под открытым небом, без отделки.
    list: Vec<Option<Room>>,
}

pub fn hash(c: Cell, s: u32) -> u32 {
    let mut h = (c[0] as u32).wrapping_mul(0x9E37_79B1) ^ (c[1] as u32).wrapping_mul(0x85EB_CA77) ^ (c[2] as u32).wrapping_mul(0xC2B2_AE3D) ^ s.wrapping_mul(0x27D4_EB2F);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    h ^ (h >> 15)
}
/// Нижняя клетка комнаты того этажа, где лежит y.
fn base(y: i32) -> i32 {
    (y - 1).div_euclid(FLOOR) * FLOOR + 1
}
fn along(c: Cell, k: usize, n: i32) -> Cell {
    // Право стены, если смотреть на неё из комнаты, — это право детали: x растёт туда же.
    let d = TURNS[(k + 1) % 4];
    [c[0] + d[0] * n, c[1], c[2] + d[2] * n]
}
/// Клетка стены за спиной.
fn behind(c: Cell, k: usize) -> Cell {
    [c[0] - TURNS[k][0], c[1], c[2] - TURNS[k][2]]
}
fn up(c: Cell, h: i32) -> Cell {
    [c[0], c[1] + h, c[2]]
}
fn tall(b: B) -> bool {
    matches!(b, B::Fridge | B::Wardrobe | B::Shelf | B::Prop | B::Mail)
}
fn wood(b: B) -> bool {
    matches!(b, B::Wood | B::WoodD | B::Log | B::Siding)
}
/// Проём: дверь или арка в перегородке, над ним стена. Над балконной дверью бывает стекло.
fn opening(c: Cell, get: &impl Fn(Cell) -> B) -> bool {
    let (a, b, top) = (get(c), get(up(c, 1)), get(up(c, 2)));
    (full(top) || pane(top)) && (is_door(a) && is_door(b) || a == B::Air && b == B::Air && top == B::Wallpaper)
}
/// Идёт ли стена с проёмом вдоль X.
fn runs_x(c: Cell, get: &impl Fn(Cell) -> B) -> bool {
    if is_door(get(c)) {
        return world::leaf_along_x(c, get);
    }
    let n = |d: Cell| {
        let b = get(add(c, d));
        i32::from(full(b) || pane(b)) * 2 + i32::from(is_door(b))
    };
    n([1, 0, 0]) + n([-1, 0, 0]) >= n([0, 0, 1]) + n([0, 0, -1])
}

impl Rooms {
    pub fn new(r: &Region) -> Self {
        let mut all = Rooms { label: vec![0; (W * W * TIERS) as usize], list: vec![] };
        for t in 0..TIERS {
            let y = t * FLOOR + 1;
            for z in r.z - PAD..r.z + S + PAD {
                for x in r.x - PAD..r.x + S + PAD {
                    if Self::slot(r, [x, y, z]).is_some_and(|i| all.label[i] == 0) && Self::open(r, [x, y, z]) {
                        all.flood(r, [x, y, z]);
                    }
                }
            }
        }
        all
    }
    fn slot(r: &Region, c: Cell) -> Option<usize> {
        let (x, z, t) = (c[0] - r.x + PAD, c[2] - r.z + PAD, (c[1] - 1).div_euclid(FLOOR));
        ((0..W).contains(&x) && (0..W).contains(&z) && (0..TIERS).contains(&t)).then(|| ((t * W + z) * W + x) as usize)
    }
    /// Пустое ли место в помещении: внизу пол, наверху потолок или лестничный проём.
    fn open(r: &Region, c: Cell) -> bool {
        let head = r.get(up(c, 2));
        if full(head) || pane(head) || is_door(head) || leafy(head) || head == B::Water {
            return false;
        }
        let stair = |lo: i32, hi: i32| (lo..=hi).any(|h| r.get(up(c, h)) == B::Stair);
        let roof = r.get(up(c, 3));
        let ground = r.get(up(c, -1));
        // Люк с лестницей в полу или в потолке комнату не прерывает.
        // Эркер стоит между двумя плитами из материала фасада.
        let shut = roof == B::Ladder || facade(roof) || roof.floor() || wreck(roof) || wood(roof) || matches!(roof, B::Roof | B::RoofR | B::Concrete);
        let paved = ground == B::Ladder || facade(ground) && facade(roof) || ground.floor() || wreck(ground) && matches!(ground, B::Slime | B::Burnt) || ground == B::Dirt && roof.floor();
        (shut || !full(roof) && stair(0, 2)) && (paved || stair(-4, -1))
    }
    fn flood(&mut self, r: &Region, from: Cell) {
        let id = self.list.len() as u16 + 1;
        let mut cells = vec![from];
        let (mut lo, mut hi) = (from, from);
        self.label[Self::slot(r, from).expect("клетка внутри запаса")] = id;
        let mut k = 0;
        while k < cells.len() {
            for d in TURNS {
                let n = add(cells[k], d);
                let Some(i) = Self::slot(r, n) else {
                    continue;
                };
                if self.label[i] == 0 && Self::open(r, n) {
                    self.label[i] = id;
                    (0..3).for_each(|a| (lo[a], hi[a]) = (lo[a].min(n[a]), hi[a].max(n[a])));
                    cells.push(n);
                }
            }
            k += 1;
        }
        // Спуск в подвал под балконом или карнизом: пола нет ни в одной клетке, а в двух шагах открытое небо. Это улица, а не подъезд.
        let sky = |c: Cell| (c[1]..NY).all(|y| r.get([c[0], y, c[2]]) == B::Air);
        let out = |c: Cell, d: Cell| (1..4).map(|n| up([c[0] + d[0] * n, c[1], c[2] + d[2] * n], 1)).take_while(|c| r.get(*c) == B::Air).any(sky);
        // Балкон под козырьком: с открытым небом рядом не меньше трети его клеток. Дыра в крыше комнаты столько не открывает.
        let edge = cells.iter().filter(|c| TURNS.iter().any(|d| sky(up(add(**c, *d), 1)))).count();
        let porch = edge * 3 >= cells.len();
        if porch || !cells.iter().any(|c| r.get(up(*c, -1)).floor()) && cells.iter().any(|c| TURNS.iter().any(|d| out(*c, *d))) {
            self.list.push(None);
            return;
        }
        let whole = (0..3).all(|a| hi[a] - lo[a] < SPAN);
        let room = if whole { small(r, &cells, lo, hi) } else { large(r, &cells, lo[1]) };
        self.list.push(Some(room));
    }
    fn of(&self, r: &Region, c: Cell) -> Option<&Room> {
        let i = self.label[Self::slot(r, c)?];
        self.list.get((i as usize).wrapping_sub(1))?.as_ref()
    }
    /// Вид комнаты, в которой лежит клетка.
    pub fn style(&self, r: &Region, c: Cell) -> Option<&Style> {
        self.of(r, c).map(|m| &m.style)
    }
    /// Краска внутренней двери. None — дверь прежняя, дощатая.
    pub fn door(&self, r: &Region, c: Cell) -> Option<usize> {
        let foot = [c[0], base(c[1]), c[2]];
        TURNS.iter().filter_map(|d| self.style(r, add(foot, *d))?.owner).min_by_key(|o| o.key)?.set().door
    }
    /// Пол комнаты под свою квартиру. None — такой, какой у блока.
    fn ground(&self, r: &Region, b: B, foot: Cell) -> Option<Coat> {
        if !b.floor() {
            return None;
        }
        // Под дверью пол той комнаты, что нашлась первой.
        let s = self.style(r, foot).or_else(|| TURNS.iter().find_map(|d| self.style(r, add(foot, *d))))?;
        if b == B::Carpet && !s.rug { None } else { s.floor }
    }
    /// Чем оклеена грань стены изнутри. None — это не стена комнаты.
    pub fn coat(&self, r: &Region, b: B, dir: usize, c: Cell) -> Option<Coat> {
        let f = add(c, DIRS[dir]);
        let y = base(f[1]);
        let h = f[1] - y;
        let foot = [f[0], y, f[2]];
        // Проход в толстой стене: комнатой он не считается, но фасаду в нём не место.
        let pass = || {
            let free = |b: B| b == B::Air || is_door(b);
            free(r.get(foot)) && free(r.get(up(foot, 1))) && full(r.get(up(foot, 2))) && TURNS.iter().any(|d| self.style(r, add(foot, *d)).is_some())
        };
        // Пол и потолок эркера — продолжение комнаты.
        if matches!(dir, 2 | 3) && facade(b) && self.style(r, foot).is_some() {
            if dir == 3 {
                return (h == 2).then_some(L::Ceiling.into());
            }
            let near = TURNS.iter().flat_map(|d| (1..4).map(move |n| [c[0] + d[0] * n, c[1], c[2] + d[2] * n])).find(|c| r.get(*c).floor() && self.style(r, up(*c, 1)).is_some());
            if let Some(n) = near.filter(|_| h == 0) {
                return self.ground(r, r.get(n), up(n, 1)).or_else(|| Some(face(r.get(n), 2, n, &|c| r.get(c)).into()));
            }
        }
        if dir == 2 {
            return if h == 0 && facade(b) && pass() { Some(L::Concrete.into()) } else if h == 0 { self.ground(r, b, foot) } else { None };
        }
        // Нижняя сторона перекрытия.
        if dir == 3 && b.floor() {
            return if h == 2 { self.style(r, foot)?.top } else { None };
        }
        // Стена в проёме перекрытия над лестницей.
        if h == 3 {
            return self.style(r, foot).filter(|_| dir != 3 && facade(b) && r.get(f) == B::Air).map(|s| s.wall[2]);
        }
        let door = is_door(r.get(f));
        if !door && dir != 3 && facade(b) && self.style(r, foot).is_none() && h < 2 && pass() {
            return Some(L::Ceiling.into());
        }
        // Проём: откосы белёные, пока на них нет доборов.
        if door && (full(r.get(up(foot, 2))) || pane(r.get(up(foot, 2)))) && !matches!(b, B::Wood | B::WoodD) {
            return TURNS.iter().any(|d| self.style(r, add(foot, *d)).is_some()).then_some(L::Ceiling.into());
        }
        if dir == 3 {
            // Перемычка над аркой и окном раздачи.
            return (b == B::Wallpaper).then_some(L::Ceiling.into());
        }
        let tower = |b: B| matches!(b, B::Wood | B::WoodD) && full(r.get([c[0], y + 2, c[2]])) && full(r.get([c[0], y, c[2]]));
        // Гранитный цоколь изнутри жилья под той же отделкой, что вся стена.
        let plinth = b == B::Granite && self.style(r, foot).is_some_and(|s| s.owner.is_some());
        if !(facade(b) || matches!(b, B::Wallpaper | B::Concrete) || tower(b) || plinth) {
            return None;
        }
        let style = self.style(r, foot).or_else(|| if b == B::Wallpaper { TURNS.iter().find_map(|d| self.style(r, add(foot, *d))) } else { None })?;
        // Акцентная стена смотрит в сторону dir: у стен порядок сторон не тот, что у поворотов.
        Some(style.accent.filter(|a| DIRS[dir] == TURNS[a.0] && h < 3).map_or(style.wall[h as usize], |a| a.1))
    }

    /// Вся отделка чанка: свет для каждой детали берётся из клетки, у которой она стоит.
    /// Мебель стоит всегда, `seen` отвечает, видно ли её здесь.
    pub fn build(&self, r: &Region, level: i32, trim: Trim, seen: impl Fn(Cell) -> bool, mut out: impl FnMut(Cell, Vec<Quad>)) {
        let get = |c: Cell| r.get(c);
        let mine = |c: Cell| (r.x..r.x + S).contains(&c[0]) && (r.z..r.z + S).contains(&c[2]) && c[1].div_euclid(S) == level;
        let grade = |near: bool, y: i32| if !near { trim.away(y) } else if r.models { Grade::Rich } else { Grade::Plain };
        for m in self.list.iter().flatten().filter(|_| trim != Trim::None) {
            for i in m.items.iter().filter(|i| mine(i.c)) {
                let near = trim.near(i.c[1]);
                // Издали не видно только того, что с ладонь.
                if near || !matches!(i.what, What::Switch(_) | What::Socket | What::Trace) {
                    let mut k = Kit::graded(i.k, grade(near, i.c[1]));
                    draw(&mut k, i, &m.style);
                    out(i.c, k.quads);
                }
            }
        }
        for t in 0..TIERS {
            let y = t * FLOOR + 1;
            let near = trim.near(y);
            if y.div_euclid(S) != level {
                continue;
            }
            for z in r.z..r.z + S {
                for x in r.x..r.x + S {
                    let c = [x, y, z];
                    // Мебель не выше двух клеток, лестница — весь этаж.
                    for h in 0..FLOOR {
                        let b = r.get(up(c, h));
                        if home::redone(b) && (near || seen(up(c, h))) {
                            out(up(c, h), home::furnish(b, up(c, h), &get, self.style(r, c).or_else(|| TURNS.iter().find_map(|d| self.style(r, add(c, *d)))), r.mark(up(c, h)), grade(near, y)));
                        }
                    }
                    if trim == Trim::None {
                        continue;
                    }
                    if let Some(s) = self.style(r, c) {
                        self.edges(r, c, s, near, &mut out);
                    } else if let Some(h) = (0..2).find(|h| opening(up(c, *h), &get) && (*h == 0 || full(get(c)) && is_door(get(up(c, 1))))) {
                        // Дверь с крыльца бывает на клетку выше пола.
                        self.casing(r, c, h, near, trim.away(y), &mut out);
                    }
                }
            }
        }
    }

    /// Плинтус и карниз вдоль стен клетки. Тянутся до четырёх клеток, внутри своего чанка.
    fn edges(&self, r: &Region, c: Cell, s: &Style, near: bool, out: &mut impl FnMut(Cell, Vec<Quad>)) {
        if s.skirt.is_none() && !s.cornice && s.rail.is_none() {
            return;
        }
        for k in 0..4 {
            // Плинтус, рейка над панелями и карниз.
            for h in 0..3 {
                let high = h == 2;
                let has = |n: i32| {
                    let p = along(c, k, n);
                    let inner = (r.x..r.x + S).contains(&p[0]) && (r.z..r.z + S).contains(&p[2]);
                    let wall = up(behind(p, k), h);
                    inner && self.style(r, p).is_some_and(|q| q.key == s.key) && full(r.get(wall)) && (!high || full(r.get(up(p, 3)))) && (h != 1 || full(r.get(behind(p, k))))
                };
                let ink = match (h, s.skirt) {
                    (2, _) if s.cornice => Ink::Flat(WHITE),
                    (0, Some(p)) => Ink::Flat(p),
                    (1, _) if let Some(c) = s.rail => c.ink().across(),
                    _ => continue,
                };
                // Куски начинаются от мировой сетки, а не от края чанка: так на стыке всё сходится.
                let place = c[0] * TURNS[(k + 1) % 4][0] + c[2] * TURNS[(k + 1) % 4][2];
                if !has(0) || place.rem_euclid(4) != 0 && has(-1) {
                    continue;
                }
                let n = (1..4 - place.rem_euclid(4)).take_while(|n| has(*n)).count() as f32 + 1.0;
                let mut kit = Kit::new(k);
                if !near {
                    // Издали от каждой планки остаются лицо и полоска сверху или снизу.
                    let (y0, y1, z, up) = [(0.0, 0.10, 0.022, 1.0), (0.965, 1.03, 0.034, 1.0), (2.86, 3.0, 0.07, -1.0)][h as usize];
                    let y = if up > 0.0 { y1 } else { y0 };
                    kit.sheet([0.0, y0], [n, y1], z, ink);
                    kit.flat([[0.0, y, 0.0], [n, y, 0.0], [n, y, z], [0.0, y, z]], [0.0, up, 0.0], ink);
                } else if high {
                    let line = [(0.0, 2.84), (0.035, 2.86), (0.05, 2.91), (0.10, 2.95), (0.13, 3.0)];
                    let rows: Vec<Vec<V3>> = line.iter().map(|&(z, y)| vec![[0.0, y, z], [n, y, z]]).collect();
                    kit.skin(&rows, Out::To([0.0, -1.0, 1.0]), ink);
                } else if h == 1 {
                    let line = [(0.0, 0.965), (0.016, 0.975), (0.020, 0.995), (0.034, 1.005), (0.034, 1.022), (0.0, 1.030)];
                    let rows: Vec<Vec<V3>> = line.iter().map(|&(z, y)| vec![[0.0, y, z], [n, y, z]]).collect();
                    kit.skin(&rows, Out::To([0.0, 0.2, 1.0]), ink);
                } else {
                    let line = [(0.022, 0.0), (0.022, 0.075), (0.008, 0.10)];
                    for (a, b) in line.iter().zip(&line[1..]) {
                        kit.flat([[0.0, a.1, a.0], [n, a.1, a.0], [n, b.1, b.0], [0.0, b.1, b.0]], [0.0, 0.3, 1.0], ink);
                    }
                }
                out(c, kit.quads);
            }
        }
    }

    /// Доборы и наличники дверного проёма, порог.
    fn casing(&self, r: &Region, c: Cell, h: i32, near: bool, away: Grade, out: &mut impl FnMut(Cell, Vec<Quad>)) {
        let get = |c: Cell| r.get(c);
        let turn = usize::from(!runs_x(c, &get));
        let (front, back) = (add(c, TURNS[turn]), behind(c, turn));
        let sides = [self.style(r, front), self.style(r, back)];
        let (c, front, back) = (up(c, h), up(front, h), up(back, h));
        let Some(style) = sides[0].or(sides[1]) else { return };
        let ink = Ink::Flat(style.trim);
        // Снаружи дома отделки нет: доборы доходят только до полотна.
        let (z1, z0) = (if sides[0].is_some() { 1.0 } else { 0.53 }, if sides[1].is_some() { 0.0 } else { 0.47 });
        // Рядом такая же дверь: двустворчатый проём, столба между створками нет.
        let twin = |s: i32| opening(along(c, turn, s), &get);
        let grade = if near { Grade::Plain } else { away };
        let mut kit = Kit::graded(turn, grade);
        let t = 0.02;
        // Со стеклом над дверью проём выше на клетку, а между ними перекладина.
        let glass = pane(get(up(c, 2)));
        let top = if glass { 3.0 } else { 2.0 };
        if !twin(1) {
            kit.flat([[1.0 - t, 0.0, z0], [1.0 - t, 0.0, z1], [1.0 - t, top, z1], [1.0 - t, top, z0]], [-1.0, 0.0, 0.0], ink);
        }
        if !twin(-1) {
            kit.flat([[t, 0.0, z0], [t, 0.0, z1], [t, top, z1], [t, top, z0]], [1.0, 0.0, 0.0], ink);
        }
        kit.flat([[0.0, top - t, z0], [1.0, top - t, z0], [1.0, top - t, z1], [0.0, top - t, z1]], [0.0, -1.0, 0.0], ink);
        if glass {
            kit.slab([0.0, 1.98, 0.42], [1.0, 2.05, 0.58], ink, LEFT | RIGHT);
        }
        if is_door(get(c)) {
            // Порог под полотном.
            let sill = [[0.0, 0.0, 0.41], [0.0, 0.025, 0.44], [0.0, 0.025, 0.56], [0.0, 0.0, 0.59]];
            for (a, b) in sill.iter().zip(&sill[1..]) {
                kit.flat([*a, [1.0, a[1], a[2]], [1.0, b[1], b[2]], *b], [0.0, 1.0, 0.0], Ink::Flat(BROWN));
            }
        }
        for (side, s) in sides.iter().enumerate() {
            let Some(s) = s else { continue };
            // Наличник лежит на стене со стороны комнаты: спиной к проёму.
            let at = if side == 0 { front } else { back };
            let mut k = Kit::graded((turn + side * 2) % 4, grade);
            let ink = Ink::Flat(s.trim);
            let (l, h) = (if side == 0 { -1 } else { 1 }, 0.085);
            // Рядом с балконной дверью окно: наличник кончается у его низа, дальше держаться не за что.
            let high = |s: i32| {
                let n = (0..top as i32).take_while(|n| full(get(up(along(c, turn, s), *n)))).count() as f32;
                (n.min(top - t), if n < top { DOWN | BACK } else { DOWN | BACK | TOP })
            };
            if !twin(l) && high(l).0 > 0.0 {
                let (y, skip) = high(l);
                k.soft([-h + t, 0.0, 0.0], [t, y, 0.024], 0.006, ink, skip);
            }
            if !twin(-l) && high(-l).0 > 0.0 {
                let (y, skip) = high(-l);
                k.soft([1.0 - t, 0.0, 0.0], [1.0 + h - t, y, 0.024], 0.006, ink, skip);
            }
            // Стойка между дверью и окном с торца.
            for (s, x0, x1) in [(l, 0.0, t), (-l, 1.0 - t, 1.0)] {
                let y = high(s).0;
                if !twin(s) && y < top - t {
                    k.sheet([x0, y], [x1, top], 0.001, ink);
                }
            }
            if glass {
                out(at, k.quads);
                continue;
            }
            k.soft([if twin(l) { 0.0 } else { -h + t }, 2.0 - t, 0.0], [if twin(-l) { 1.0 } else { 1.0 + h - t }, 2.0 + h - t, 0.028], 0.006, ink, BACK);
            out(at, k.quads);
        }
        out(c, kit.quads);
    }
}

/// Простенок комнаты: клетка пола и куда смотрит стена.
fn walls<'a>(cells: &'a [Cell], r: &'a Region) -> impl Iterator<Item = (Cell, usize)> + 'a {
    cells.iter().flat_map(|c| (0..4).map(move |k| (*c, k))).filter(|(c, k)| {
        let w = behind(*c, *k);
        full(r.get(w)) || (0..3).any(|h| pane(r.get(up(w, h))))
    })
}
/// Стена без проёмов на всю высоту.
fn solid(r: &Region, c: Cell, k: usize) -> bool {
    (0..3).all(|h| full(r.get(up(behind(c, k), h)))) && !full(r.get(up(c, 2)))
}
/// Есть ли в столбце стены окно и на какой высоте. Выбитое стекло окна не отменяет: проём тот же, пока рядом цело хоть одно.
/// Столбец с балконной дверью — не окно, её отделывает `casing`.
fn glazed(r: &Region, c: Cell, k: usize) -> Option<(i32, i32)> {
    let w = behind(c, k);
    if is_door(r.get(w)) || is_door(r.get(up(w, 1))) {
        return None;
    }
    // Проём столбца: стекло и пустота между подоконником и перемычкой.
    let gap = |w: Cell| {
        let at = |h: i32| r.get(up(w, h));
        let lo = (0..3).find(|h| !full(at(*h)))?;
        let hi = (lo..3).find(|h| full(at(*h))).unwrap_or(3);
        (lo..hi).all(|h| pane(at(h)) || at(h) == B::Air).then_some((lo, hi))
    };
    let glass = |w: Cell| (0..3).any(|h| pane(r.get(up(w, h))));
    if glass(w) {
        let on = |h: &i32| pane(r.get(up(w, *h)));
        return gap(w).filter(|g| g.0 > 0).or_else(|| Some(((0..3).find(on)?, (0..3).rfind(on)? + 1)));
    }
    // Проём от самого пола — это вход, а не выбитое окно.
    let own = gap(w).filter(|g| g.0 > 0)?;
    let near = |s: i32| (1..6).map(|n| along(w, k, n * s)).take_while(|q| gap(*q).is_some_and(|g| g.0 == own.0) && r.get(*q) == r.get(w)).any(glass);
    (near(1) || near(-1)).then_some(own)
}

/// Окна комнаты: подряд идущие застеклённые столбцы — одно окно.
fn windows(r: &Region, cells: &[Cell], items: &mut Vec<Item>, heat: bool) {
    let inside = |c: Cell| Rooms::open(r, c);
    for (c, k) in walls(cells, r) {
        let at = |n: i32| {
            let p = along(c, k, n);
            if inside(p) { glazed(r, p, k) } else { None }
        };
        let Some((mut lo, mut hi)) = at(0) else { continue };
        // Длинная витрина делится на куски от мировой сетки: так её края видны из любого чанка.
        let place = c[0] * TURNS[(k + 1) % 4][0] + c[2] * TURNS[(k + 1) % 4][2];
        let cut = |n: i32| (place + n).rem_euclid(6) == 0 && (-6..0).all(|d| at(n + d).is_some());
        if at(-1).is_some() && !cut(0) {
            continue;
        }
        let n = (1..12).take_while(|n| at(*n).is_some() && !cut(*n)).count() as i32 + 1;
        for (a, b) in (0..n).filter_map(at) {
            (lo, hi) = (lo.min(a), hi.max(b));
        }
        let free = |n: i32| inside(along(c, k, n)) && !tall(r.get(up(along(c, k, n), 1)));
        let clear = |n: i32| r.get(along(c, k, n)) == B::Air;
        // За краем окна кладка: на ней держатся доска и карниз. Если там то же стекло, откоса нет.
        let firm = |n: i32| (lo..hi).all(|h| full(r.get(up(behind(along(c, k, n), k), h))));
        let wide = [free(-1) && firm(-1), free(n) && firm(n)];
        let ends = [-1, n].map(|n| at(n).is_none() && (lo..hi).any(|h| r.get(up(behind(along(c, k, n), k), h)) != B::Air));
        let down = [clear(0) && (!wide[0] || clear(-1)), clear(n - 1) && (!wide[1] || clear(n))];
        items.push(Item { c, k, what: What::Window { n, lo, hi, down, wide, ends } });
        let m = along(c, k, (n - 1) / 2);
        if heat && lo > 0 && r.get(m) == B::Air {
            items.push(Item { c: m, k, what: What::Heater });
        }
    }
}

/// Стены по назначению комнаты и достатку квартала. n — номер, который у соседних комнат разный.
/// Где беднее, там чаще крашеный низ с белёным верхом и голая штукатурка, где богаче — штофные обои, лён и плитка.
fn walls_of(kind: Use, n: u32, h: u32, log: bool, rich: u8) -> [L; 3] {
    use L::*;
    let pick = |v: &[L]| v[n as usize % v.len()];
    let one = match kind {
        Use::Bath if rich == 0 => pick(&[DadoB, DadoG, TileW, DadoT, DadoB, DadoG, Plaster]),
        Use::Bath if rich > 1 => pick(&[TileW, TileB]),
        Use::Kitchen if rich == 0 && !log => pick(&[DadoG, PaperF, DadoB, PaperB, DadoT, DadoG, PaperE, DadoB, Plaster]),
        Use::Kitchen if rich > 1 && !log => pick(&[TileW, PaperJ, TileB, PaperG, PaperJ, PaperF]),
        Use::Hall if rich == 0 && !log => pick(&[DadoT, PaperB, DadoG, PaperE, Plaster]),
        Use::Hall if rich > 1 && !log => pick(&[PaperG, PaperI, PaperJ, Lining, PaperD]),
        Use::Sleep | Use::Living if rich == 0 && !log => pick(&[PaperB, PaperF, PaperE, DadoT, PaperA, PaperB, Plaster, PaperC, PaperF, DadoB, PaperE]),
        Use::Sleep if rich > 1 && !log => pick(&[PaperD, PaperJ, PaperI, PaperC, PaperG]),
        Use::Living if rich > 1 && !log => pick(&[PaperI, PaperG, PaperD, PaperJ, PaperI, PaperD, PaperG, Lining]),
        Use::Bare => Plaster,
        Use::Stairs => pick(&[DadoG, DadoB, DadoT]),
        Use::Public | Use::Ward | Use::Class => pick(&[DadoG, DadoB, DadoT, DadoB, DadoG]),
        Use::Barrack => DadoG,
        Use::Bath => pick(&[TileW, TileB, DadoB, TileW, TileB, DadoG, TileW]),
        _ if log && h % 16 < 9 => pick(&[Lining, LogIn, Lining]),
        Use::Kitchen => pick(&[PaperF, DadoB, PaperB, DadoG, PaperG, TileW, PaperE, DadoT, PaperA, TileB, PaperJ]),
        Use::Hall => pick(&[PaperG, PaperA, DadoT, PaperJ, PaperE, Lining, PaperB]),
        Use::Kids => pick(&[PaperH, PaperF, PaperC, PaperH, PaperB]),
        Use::Sleep => pick(&[PaperD, PaperF, PaperC, PaperJ, PaperB, PaperA, PaperI]),
        Use::Living => pick(&[PaperA, PaperE, PaperJ, PaperD, PaperG, PaperI, PaperF, PaperC, PaperB, PaperD, PaperE]),
    };
    let high = if matches!(one, DadoG | DadoB | DadoT | TileW | TileB) { Ceiling } else { one };
    [one, one, high]
}

/// Комната в квартире: отделка общая с остальными её комнатами.
#[cfg(test)]
pub fn lodging(kind: Use, look: Look, key: u32) -> Style {
    owned(kind, key << 7, false, Owner { look, key })
}
fn owned(kind: Use, key: u32, log: bool, o: Owner) -> Style {
    let h = key >> 5;
    let set = o.set();
    let look = o.look;
    let bath = |w: Coat| [w, w, L::Ceiling.into()];
    let main = match kind {
        Use::Bath => set.bath,
        Use::Kitchen => set.walls[2],
        Use::Hall => set.walls[3],
        Use::Sleep => set.walls[1],
        Use::Kids => match look {
            Look::Shabby | Look::Granny | Look::Rural => [L::PaperH, L::PaperF, L::PaperH][h as usize % 3].into(),
            _ => Coat::of([L::Leafy, L::Stripe, L::Disco, L::Rolled][h as usize & 3], [SAGE, ROSE, ICE, LILAC, OCHRE, PEACH][(h >> 2) as usize % 6]),
        },
        _ => set.walls[0],
    };
    // В срубе и барачном доме стены и так деревянные, но новый ремонт их закрывает.
    let main = if log && h % 16 < 9 && matches!(look, Look::Shabby | Look::Granny | Look::Rural) && kind != Use::Bath { [L::Lining, L::LogIn, L::Lining][h as usize / 16 % 3].into() } else { main };
    let tiled = kind == Use::Bath || matches!(main.layer, L::DadoG | L::DadoB | L::DadoT | L::TileW | L::TileB | L::Metro);
    let low = set.panel.filter(|_| matches!(kind, Use::Living | Use::Sleep | Use::Hall));
    let wall = if tiled && main.layer != L::Lining { bath(main) } else { [low.unwrap_or(main), main, main] };
    let trim = set.trim;
    Style {
        key,
        kind,
        owner: Some(o),
        wall,
        accent: set.accent.filter(|_| matches!(kind, Use::Living | Use::Sleep)).map(|a| ((h >> 5) as usize & 3, a)),
        floor: match (kind, look) {
            // В запущенной квартире пол какой был.
            (_, Look::Shabby) => None,
            (Use::Bath | Use::Kitchen, _) => Some(set.wet),
            _ => Some(set.floor),
        },
        // После свежего ремонта потолок крашеный, у остальных побелка в разводах.
        top: match (kind, look) {
            (_, Look::Nordic | Look::Classic | Look::Sleek) if set.ceiling.layer == L::Ceiling => Some(Coat::of(L::Rolled, SNOW)),
            (Use::Bath, _) => None,
            _ => Some(set.ceiling).filter(|t| t.layer != L::Ceiling),
        },
        rug: false,
        rail: low,
        trim,
        skirt: (kind != Use::Bath).then_some(trim),
        cornice: matches!(look, Look::Classic | Look::Euro) && kind != Use::Bath,
        drape: matches!(kind, Use::Living | Use::Sleep | Use::Kids | Use::Kitchen).then_some(set.drape).filter(|_| if look == Look::Shabby { h >> 6 & 3 == 0 } else { h >> 6 & 7 != 0 }),
    }
}

fn style(kind: Use, key: u32, n: u32, log: bool, old: bool, rich: u8, owner: Option<Owner>) -> Style {
    let home = !matches!(kind, Use::Public | Use::Ward | Use::Class | Use::Barrack | Use::Stairs | Use::Bare);
    if let Some(o) = owner.filter(|_| home) {
        return owned(kind, key, log, o);
    }
    let h = key >> 5;
    let wall = walls_of(kind, n, h, log, rich).map(Coat::from);
    let public = matches!(kind, Use::Public | Use::Ward | Use::Class | Use::Barrack | Use::Stairs);
    let trim = if public { [WHITE, BROWN, SKY][h as usize % 3] } else if log { [HONEY, WHITE, BROWN][h as usize % 3] } else { [WHITE, CREAM, BROWN, WHITE, HONEY][h as usize % 5] };
    let tiled = matches!(wall[0].layer, L::TileW | L::TileB);
    Style {
        key,
        kind,
        owner: None,
        accent: None,
        floor: None,
        top: None,
        rug: false,
        rail: None,
        wall,
        trim,
        skirt: (!tiled && kind != Use::Bare).then_some(if public { [BROWN, GREY, DARK][h as usize % 3] } else if trim == WHITE || trim == CREAM { [BROWN, trim, HONEY][(h >> 3) as usize % 3] } else { trim }),
        cornice: !public && (old || rich > 1) && rich > 0 && !log && !matches!(kind, Use::Bath | Use::Bare),
        drape: match kind {
            Use::Living | Use::Sleep | Use::Kids | Use::Kitchen if h >> 6 & 7 != 0 => Some([L::DrapeA, L::DrapeB, L::SofaC, L::DrapeB, L::DrapeA, L::SofaB][(h >> 9) as usize % 6].into()),
            Use::Ward if h >> 6 & 3 != 0 => Some(L::DrapeB.into()),
            _ => None,
        },
    }
}

/// Рядом окно раздачи в перегородке: стол в стене, над ним просвет. Так видно, что это столовая, а не класс.
fn serving(r: &Region, c: Cell) -> bool {
    (0..4).any(|k| {
        let w = behind(c, k);
        r.get(w) == B::Table && r.get(up(w, 1)) == B::Air && r.get(up(w, 2)) == B::Wallpaper
    })
}

/// Комната, которую видно целиком: её стены, назначение и вещи на стенах решаются по всем её клеткам сразу.
fn small(r: &Region, cells: &[Cell], lo: Cell, hi: Cell) -> Room {
    let count = |f: &dyn Fn(B) -> bool| cells.iter().filter(|c| f(r.get(**c))).count();
    let of = |b: B| count(&|x| x == b);
    let tiles = cells.iter().filter(|c| r.get(up(**c, -1)) == B::Tile).count() * 2 > cells.len();
    let stair = cells.iter().any(|c| (-1..3).any(|h| r.get(up(*c, h)) == B::Stair));
    let furnished = count(&|b| !matches!(b, B::Air | B::Stair));
    // Стены вокруг говорят, что это за дом.
    let mut near = [0; 2];
    for (c, k) in walls(cells, r) {
        let b = r.get(up(behind(c, k), 2));
        near[0] += i32::from(wood(b));
        near[1] += i32::from(matches!(b, B::Stucco | B::StuccoG | B::StuccoR | B::StuccoB | B::StuccoY | B::BrickY | B::Clinker));
    }
    let key = hash(lo, 1);
    let area = cells.len();
    let kind = if stair && furnished < 2 {
        Use::Stairs
    } else if of(B::Bath) + of(B::Toilet) > 0 {
        Use::Bath
    } else if of(B::Stove) > 0 {
        if of(B::Bed) + of(B::Sofa) > 0 { Use::Living } else { Use::Kitchen }
    } else if of(B::Bed) >= MANY {
        Use::Barrack
    } else if tiles {
        if of(B::Bed) > 0 { Use::Ward } else if of(B::Table) > 2 && of(B::Fridge) == 0 && !cells.iter().any(|c| serving(r, *c)) { Use::Class } else { Use::Public }
    } else if of(B::WoodD) > 0 || of(B::Crate) > 1 && of(B::Bed) == 0 || of(B::Crate) == 1 && of(B::Table) == 1 && furnished == 2 {
        Use::Bare
    } else if of(B::Bed) > 0 {
        if of(B::Table) > 0 && of(B::Sofa) + of(B::Tv) == 0 && key & 3 != 0 { Use::Kids } else { Use::Sleep }
    } else if of(B::Sofa) + of(B::Tv) + of(B::Table) > 0 || area > 12 {
        Use::Living
    } else {
        Use::Hall
    };
    let tier = (lo[1] - 1) / FLOOR;
    // У комнат через стенку углы отличаются на несколько клеток, поэтому и номера разные. Подъезд одного цвета снизу доверху.
    let n = if kind == Use::Stairs { hash([lo[0], 0, lo[2]], 7) } else { (lo[0] + lo[2] * 3 + tier * 5 + (hash([lo[0] >> 5, 0, lo[2] >> 5], 3) & 63) as i32) as u32 };
    let owner = cells.iter().find_map(|c| r.owner(*c));
    let mut style = style(kind, key, n, near[0] > 1, near[1] > 1 || key & 7 == 0, r.wealth(lo), owner);
    let mut items = vec![];
    // Ковровые блоки посреди комнаты — это ковёр, а не пол: он лежит поверх того же пола.
    let soft = |c: Cell| r.get(up(c, -1)) == B::Carpet;
    if let (Some(a), Some(b)) = (cells.iter().filter(|c| soft(**c)).min(), cells.iter().filter(|c| soft(**c)).max())
        && style.floor.is_some()
        && !cells.iter().all(|c| soft(*c)) {
            style.rug = true;
            let a = [a[0], a[1], cells.iter().filter(|c| soft(**c)).map(|c| c[2]).min().unwrap_or(a[2])];
            items.push(Item { c: a, k: 0, what: What::Mat(b[0] - a[0] + 1, b[2] - a[2] + 1) });
        }
    windows(r, cells, &mut items, true);

    // Лампа посередине: где над головой есть потолок и ничего не висит.
    let mid = [(lo[0] + hi[0] + 1) as f32 * 0.5, (lo[2] + hi[2] + 1) as f32 * 0.5];
    let far = |c: &Cell| ((c[0] as f32 + 0.5 - mid[0]).powi(2) + (c[2] as f32 + 0.5 - mid[1]).powi(2)) * 16.0;
    let above = |c: &&Cell| full(r.get(up(**c, 3))) && r.get(up(**c, 1)) == B::Air;
    if let Some(c) = cells.iter().filter(above).min_by_key(|c| (far(c) as i32, **c)) {
        // Чертёж чуть сдвигаем к настоящей середине, если она на границе клеток.
        let (x, z) = ((mid[0] - c[0] as f32).clamp(0.0, 1.0), (mid[1] - c[2] as f32).clamp(0.0, 1.0));
        let what = match kind {
            Use::Public | Use::Class | Use::Ward | Use::Barrack => What::Tube(hi[0] - lo[0] < hi[2] - lo[2]),
            Use::Stairs | Use::Bare | Use::Hall => What::Lamp(key as u8 % 2, x, z),
            Use::Kitchen | Use::Bath => What::Lamp([0, 1, 2][key as usize % 3], x, z),
            _ => What::Lamp([0, 2, 3, 4, 3, 2, 4][key as usize % 7], x, z),
        };
        if area > 1 {
            items.push(Item { c: *c, k: 0, what });
        }
    }

    // Простенки в случайном, но постоянном порядке: вещи разбирают их по одному.
    let mut free: Vec<(Cell, usize)> = walls(cells, r).filter(|(c, k)| solid(r, *c, *k) && r.get(up(*c, 1)) == B::Air).collect();
    free.sort_by_key(|(c, k)| hash(*c, 11 + *k as u32));
    let low = |c: Cell| r.get(c);
    let door = |c: Cell, k: usize| [-1, 1].into_iter().find(|s| opening(behind(along(c, k, *s), k), &|c| r.get(c)));
    for (c, k) in walls(cells, r) {
        if let Some(s) = door(c, k).filter(|_| solid(r, c, k) && !tall(low(c)) && kind != Use::Bare) {
            items.push(Item { c, k, what: What::Switch(s > 0) });
            // Картину поверх выключателя не вешают.
            free.retain(|f| *f != (c, k));
            break;
        }
    }
    let mut take = |ok: &dyn Fn(Cell, usize) -> bool| free.iter().position(|(c, k)| ok(*c, *k)).map(|i| free.swap_remove(i));
    let mut put = |spot: Option<(Cell, usize)>, what: What| {
        if let Some((c, k)) = spot {
            items.push(Item { c, k, what });
        }
        spot.is_some()
    };
    let h = key >> 9;
    let odds = |s: u32, of: u32, out: u32| hash([key as i32, s as i32, 0], 5) % out < of;
    let plain = |b: B| !matches!(b, B::MedBox | B::Wardrobe | B::Fridge | B::Shelf);
    match kind {
        Use::Living | Use::Sleep | Use::Kids | Use::Hall | Use::Kitchen => {
            // Ковёр висит над кроватью или диваном: на две клетки сразу.
            if matches!(kind, Use::Living | Use::Sleep) && odds(1, 2, 5) && style.owner.is_none_or(|o| o.look <= Look::Rural) {
                let soft = |c: Cell, k: usize| {
                    let n = along(c, k, 1);
                    let b = low(c);
                    matches!(b, B::Bed | B::Sofa) && low(n) == b && solid(r, n, k) && r.get(up(n, 1)) == B::Air
                };
                if let Some((c, k)) = take(&soft) {
                    put(Some((c, k)), What::Rug);
                    take(&|a, b| a == along(c, k, 1) && b == k);
                }
            }
            if kind == Use::Kitchen || kind == Use::Living {
                let range = |b: B| matches!(b, B::Stove | B::Sink | B::Cabinet);
                let tile = style.owner.filter(|o| o.look > Look::Rural).map_or([L::TileW, L::TileB][h as usize & 1].into(), |o| o.set().bath);
                let apron = !matches!(style.wall[0].layer, L::TileW | L::TileB | L::Metro) && odds(2, 4, 5);
                let lived = style.owner.is_some();
                while of(B::Stove) > 0 && (apron || lived) && let Some((c, k)) = take(&|c, _| range(low(c))) {
                    if apron {
                        put(Some((c, k)), What::Apron(tile));
                    }
                    // Навесные шкафчики висят не сплошь.
                    if lived && (low(c) == B::Stove || !hash(c, 57).is_multiple_of(5)) {
                        put(Some((c, k)), What::Upper(low(c)));
                    }
                }
            }
            if odds(3, 1, 3) {
                put(take(&|c, _| plain(low(c))), if kind == Use::Kitchen { What::Clock } else { What::Trace });
            }
            if kind == Use::Hall && odds(4, 1, 2) {
                put(take(&|c, _| low(c) == B::Air), What::Frame(15, 0.44, 0.92));
            }
            let many = match (kind, area) {
                (Use::Hall, _) => 1,
                (Use::Kitchen, _) => 1,
                (_, 0..=9) => 1,
                (_, 10..=20) => 2,
                _ => 3,
            };
            for i in 0..many {
                let q = hash([key as i32, i, 1], 9);
                let (art, w, t) = match (kind, q % 9) {
                    (Use::Kids, 0..=3) => (7, 0.36, 0.3),
                    (Use::Kids, 4 | 5) => (11, 0.9, 0.62),
                    (Use::Kitchen, 0..=3) => (9, 0.17, 0.23),
                    (Use::Kitchen, 4 | 5) => (10, 0.36, 0.36),
                    (_, 0) => (0, 0.8, 0.54),
                    (_, 1) => (1, 0.74, 0.5),
                    (_, 2) => (2, 0.44, 0.56),
                    (_, 3) => (3, 0.28, 0.36),
                    (_, 4) => (4, 0.62, 0.46),
                    (_, 5) => (5, 0.34, 0.27),
                    (_, 6) => (6, 0.56, 0.56),
                    (_, 7) => (10, 0.4, 0.4),
                    _ => (9, 0.17, 0.23),
                };
                if q >> 8 & 3 != 0 {
                    put(take(&|c, _| plain(low(c))), What::Frame(art, w, t));
                }
            }
            if odds(6, 1, 4) && kind == Use::Living {
                put(take(&|c, _| plain(low(c))), What::Clock);
            }
        }
        Use::Bath => {
            put(take(&|c, _| low(c) == B::Sink), What::Frame(15, 0.44, 0.56));
        }
        Use::Class => {
            // Доска там, где вдоль стены есть место.
            let run = |c: Cell, k: usize| (0..4).take_while(|n| {
                let p = along(c, k, *n);
                solid(r, p, k) && r.get(up(p, 1)) == B::Air && plain(low(p)) && Rooms::open(r, p)
            }).count() as i32;
            let best = free_run(cells, r, &run);
            if let Some((c, k, n)) = best.filter(|b| b.2 >= 2) {
                put(Some((c, k)), What::Board(n));
                for i in 0..n {
                    take(&|a, b| a == along(c, k, i) && b == k);
                }
            }
            put(take(&|c, _| plain(low(c))), What::Frame(11, 0.94, 0.66));
            put(take(&|c, _| plain(low(c))), What::Frame(3, 0.36, 0.46));
            put(take(&|c, _| plain(low(c))), What::Clock);
        }
        Use::Barrack => {
            // Карта, часы, календарь.
            put(take(&|c, _| plain(low(c))), What::Frame(11, 0.94, 0.66));
            put(take(&|c, _| plain(low(c))), What::Clock);
            put(take(&|c, _| plain(low(c))), What::Frame(9, 0.17, 0.23));
        }
        Use::Ward | Use::Public => {
            if odds(7, 1, 2) || kind == Use::Ward {
                put(take(&|c, _| plain(low(c))), if of(B::MedBox) > 0 || kind == Use::Ward { What::Frame(14, 0.5, 0.74) } else { What::Clock });
            }
            if odds(8, 1, 3) {
                put(take(&|c, _| plain(low(c))), What::Frame(9, 0.17, 0.23));
            }
        }
        Use::Stairs => {
            // Щиток и ящики есть только в подъезде, а не на лестнице коттеджа.
            let porch = cells.iter().any(|c| (0..NY).filter(|y| r.get([c[0], *y, c[2]]) == B::Stair).count() > 2);
            if porch {
                if let Some((c, k, right)) = chute(r, cells) {
                    take(&|a, b| (a, b) == (c, k));
                    put(Some((c, k)), What::Chute(right));
                }
                put(take(&|c, _| low(c) == B::Air), What::Meter);
            }
            // Ящики, где может лежать ключ, стоят блоком: вторые рядом с ними не вешаем.
            if porch && lo[1] == G + 1 && of(B::Mail) == 0 {
                put(take(&|c, _| low(c) == B::Air), What::Mail);
            }
        }
        Use::Bare => {
            put(take(&|c, _| plain(low(c))), What::Trace);
        }
    }
    if !matches!(kind, Use::Stairs | Use::Bath | Use::Bare) {
        put(take(&|c, _| low(c) == B::Air), What::Socket);
        if area > 14 {
            put(take(&|c, _| low(c) == B::Air), What::Socket);
        }
    }
    Room { style, items }
}
/// Угол подъезда жилого дома, где на всех этажах одна под другой две глухие стены и пусто: там идёт мусоропровод.
/// Выбор не зависит от этажа, иначе труба разорвётся.
fn chute(r: &Region, cells: &[Cell]) -> Option<(Cell, usize, bool)> {
    let foot = |c: Cell, n: i32| [c[0], G + 1 + n * FLOOR, c[2]];
    let top = cells.iter().flat_map(|c| (G + 1..NY).filter(|y| r.get([c[0], *y, c[2]]) == B::Stair)).max()?;
    let floors = (top - G - 1) / FLOOR + 1;
    // В домах ниже четырёх этажей его не ставили.
    if floors < 3 || cells[0][1] <= G || !cells.iter().any(|c| (0..=floors).any(|n| TURNS.iter().any(|d| r.owner(add(foot(*c, n), [d[0] * 2, 0, d[2] * 2])).is_some()))) {
        return None;
    }
    let wall = |c: Cell| (0..3).all(|h| full(r.get(up(c, h))));
    let fits = |c: Cell, k: usize, s: i32| (0..=floors).all(|n| {
        let c = foot(c, n);
        (0..3).all(|h| r.get(up(c, h)) == B::Air) && wall(behind(c, k)) && wall(along(c, k, s))
    });
    cells.iter().flat_map(|c| (0..4).flat_map(move |k| [(*c, k, -1), (*c, k, 1)])).filter(|q| fits(q.0, q.1, q.2)).min_by_key(|q| (hash([q.0[0], 0, q.0[2]], 17), q.1, q.2)).map(|q| (q.0, q.1, q.2 > 0))
}
/// Самый длинный свободный кусок стены.
fn free_run(cells: &[Cell], r: &Region, run: &dyn Fn(Cell, usize) -> i32) -> Option<(Cell, usize, i32)> {
    walls(cells, r).map(|(c, k)| (c, k, run(c, k))).max_by_key(|(c, k, n)| (*n, hash(*c, *k as u32)))
}

/// Зал или длинный коридор: отдельные места решают сами за себя, целиком его из чанка не видно.
fn large(r: &Region, cells: &[Cell], y: i32) -> Room {
    let key = hash([0, y, 0], 2);
    let style = Style { cornice: false, ..style(Use::Public, key, (y / FLOOR) as u32, false, false, 1, None) };
    let mut items = vec![];
    windows(r, cells, &mut items, false);
    for c in cells {
        if full(r.get(up(*c, 3))) && c[0].rem_euclid(5) == 2 && c[2].rem_euclid(5) == 2 && r.get(up(*c, 1)) == B::Air {
            items.push(Item { c: *c, k: 0, what: What::Tube(true) });
        }
    }
    for (c, k) in walls(cells, r) {
        let h = hash(c, 20 + k as u32);
        if h % 23 < 2 && solid(r, c, k) && r.get(up(c, 1)) == B::Air && r.get(c) == B::Air {
            let what = [What::Clock, What::Frame(9, 0.17, 0.23), What::Socket, What::Socket, What::Frame(1, 0.74, 0.5), What::Socket][(h >> 8) as usize % 6];
            items.push(Item { c, k, what });
        }
    }
    Room { style, items }
}

/// Рисунок листа на стене продолжает рисунок самой стены.
fn hang(k: &mut Kit, i: &Item, gain: f32) {
    let d = TURNS[(i.k + 1) % 4];
    let right = (i.c[0] * d[0] + i.c[2] * d[2] - i32::from(matches!(i.k, 1 | 2))) as f32;
    for q in &mut k.quads {
        // Целые повторы рисунку не видны, а в них лежит краска: сдвигаем только на долю.
        q.uv = q.uv.map(|v| [v[0] + right / q.layer.span(), v[1] - (i.c[1] as f32 / q.layer.span()).fract()]);
        q.gain = gain;
    }
}

/// Чертёж одной вещи.
fn draw(k: &mut Kit, i: &Item, s: &Style) {
    let q = hash(i.c, 31 + i.k as u32);
    match i.what {
        What::Window { n, lo, hi, down, wide, ends } => window(k, s, (n, lo as f32, hi as f32), [down, wide, ends]),
        What::Heater => {
            // Чугунная батарея: рёбра волной, под ней труба.
            let ink = Ink::Flat(if q & 3 == 0 { MINT } else { IRON });
            let m = 8;
            let row = |y: f32, d: f32| -> Vec<V3> {
                (0..=m * 2).map(|j| [0.1 + 0.8 * j as f32 / (m * 2) as f32, y, if j % 2 == 0 { 0.055 } else { 0.055 + d }]).collect()
            };
            k.skin(&[row(0.14, 0.05), row(0.17, 0.09), row(0.66, 0.09), row(0.70, 0.05), row(0.70, 0.0)], Out::To([0.0, 0.3, 1.0]), ink);
            for x in [0.1, 0.9] {
                let e = if x < 0.5 { -1.0 } else { 1.0 };
                k.flat([[x, 0.15, 0.0], [x, 0.15, 0.055], [x, 0.69, 0.055], [x, 0.69, 0.0]], [e, 0.0, 0.0], ink);
            }
            k.rod([0.9, 0.2, 0.05], [1.0, 0.2, 0.05], 0.016, 5, ink);
            k.rod([0.9, 0.64, 0.05], [1.0, 0.64, 0.05], 0.016, 5, ink);
            k.rod([0.985, 0.0, 0.05], [0.985, 0.95, 0.05], 0.016, 5, ink);
        }
        What::Lamp(kind, x, z) => {
            let d = Dress::new(s.owner, s.key >> 7);
            let wet = matches!(s.kind, Use::Bath | Use::Hall);
            if s.kind == Use::Stairs || !home::wet::chandelier(k, &d, x, z, matches!(s.kind, Use::Living), wet) {
                lamp(k, kind, x, z, q);
            }
        }
        What::Upper(b) => home::cases::upper(k, &Dress::new(s.owner, s.key >> 7), b, q),
        What::Tube(turn) => {
            // Плафон с двумя трубками.
            let (a, b) = if turn { ([0.38, 2.92, -0.1], [0.62, 3.0, 1.1]) } else { ([-0.1, 2.92, 0.38], [1.1, 3.0, 0.62]) };
            k.slab(a, b, Ink::Flat(WHITE), TOP);
            for o in [0.44, 0.56] {
                let (p, q) = if turn { ([o, 2.905, -0.06], [o, 2.905, 1.06]) } else { ([-0.06, 2.905, o], [1.06, 2.905, o]) };
                k.rod(p, q, 0.018, 5, Ink::Flat(MILK));
            }
        }
        What::Frame(art, w, h) => {
            // Чуть покосившаяся картина на гвозде, календарь без рамы.
            let (x, y) = (0.5, if h > 0.8 { 1.36 } else if art == 9 { 1.55 } else { 1.62 });
            let t = if art == 14 || art == 7 || q & 7 == 0 { ((q >> 4 & 15) as f32 - 7.5) * 0.006 } else { 0.0 };
            let f = if matches!(art, 9 | 7 | 14) || art == 11 && q & 1 == 0 { 0.0 } else { 0.028 };
            let at = |a: f32, b: f32, z: f32| -> V3 { [x + a - b * t, y + b + a * t, z] };
            let (w, h) = (w * 0.5, h * 0.5);
            let z = if art == 9 { 0.03 } else if f > 0.0 { 0.014 } else { 0.006 };
            k.put([at(-w, -h, z), at(w, -h, z), at(w, h, z), at(-w, h, z)], [[0.0, 0.0, 1.0]; 4], Ink::Art(art));
            if f > 0.0 {
                // Рамы в доме в тон отделке, у бедных какие нашлись.
                let ink = match s.owner {
                    Some(o) if o.look > Look::Rural => [Ink::Flat(o.set().metal), o.set().wood.ink()][(q >> 8) as usize & 1],
                    _ => Ink::Flat([BROWN, DARK, HONEY, BRASS, BLACK, BIRCH][(q >> 8) as usize % 6]),
                };
                let (o, i) = ([w + f, h + f], [w - 0.004, h - 0.004]);
                let c = |s: usize, r: [f32; 2], z: f32| at([-1.0, 1.0, 1.0, -1.0][s] * r[0], [-1.0, -1.0, 1.0, 1.0][s] * r[1], z);
                for s in 0..4 {
                    let e = (s + 1) % 4;
                    k.flat([c(s, o, 0.026), c(e, o, 0.026), c(e, i, 0.018), c(s, i, 0.018)], [0.0, 0.0, 1.0], ink);
                    let n = [[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]][s];
                    k.flat([c(s, o, 0.0), c(e, o, 0.0), c(e, o, 0.026), c(s, o, 0.026)], n, ink);
                }
            } else if art == 9 {
                k.slab([x - w, y - h, 0.0], [x + w, y + h, 0.029], Ink::Flat(PAPER), BACK | FRONT);
            }
        }
        What::Clock => {
            let ink = Ink::Flat([BROWN, WHITE, BLACK][q as usize % 3]);
            let row = |r: f32, z: f32| -> Vec<V3> {
                (0..=12).map(|j| {
                    let (a, b) = (j as f32 / 12.0 * std::f32::consts::TAU).sin_cos();
                    [0.5 + b * r, 1.95 + a * r, z]
                }).collect()
            };
            k.skin(&[row(0.16, 0.0), row(0.16, 0.03), row(0.14, 0.042), row(0.132, 0.03)], Out::To([0.0, 0.0, 1.0]), ink);
            k.dial([0.5, 1.95, 0.02], 0.14, 16, 8);
        }
        What::Trace => {
            // Обои под картиной не выцвели. Лист той же стены чуть светлее.
            let (w, h) = (0.2 + (q >> 3 & 7) as f32 * 0.03, 0.18 + (q >> 6 & 7) as f32 * 0.03);
            k.sheet([0.5 - w, 1.6 - h], [0.5 + w, 1.6 + h], 0.003, s.wall[1].ink());
            hang(k, i, 1.18);
            k.rod([0.5, 1.63 + h, 0.0], [0.5, 1.64 + h, 0.03], 0.004, 4, Ink::Flat(BLACK));
        }
        What::Rug => {
            // Ковёр на стене: верх на гвоздиках, низ чуть отходит.
            let rows: Vec<Vec<V3>> = [0.0, 0.5, 1.0].iter().map(|&t: &f32| (0..=8).map(|j| {
                let x = 0.08 + 1.84 * j as f32 / 8.0;
                [x, 2.26 - 1.3 * t - 0.02 * ((j % 2) as f32) * (1.0 - t), 0.012 + 0.018 * t + 0.008 * ((j as f32) * 1.9).sin() * t]
            }).collect()).collect();
            let (from, far) = (k.quads.len(), std::mem::take(&mut k.far));
            k.skin(&rows, Out::To([0.0, 0.0, 1.0]), Ink::Whole(L::Rug));
            k.far = far;
            // Рисунок один на весь ковёр.
            for (n, q) in k.quads[from..].iter_mut().enumerate() {
                let (row, col) = (n / 8, n % 8);
                let corner = [(row, col), (row, col + 1), (row + 1, col + 1), (row + 1, col)];
                let at = |i: usize| [corner[i].1 as f32 / 8.0, corner[i].0 as f32 / 2.0];
                // Обход мог развернуться: место угла узнаём по высоте и порядку.
                let flip = q.uv[0].iter().all(|v| *v < 0.5);
                q.uv = if flip { [at(3), at(2), at(1), at(0)] } else { [at(0), at(1), at(2), at(3)] };
            }
        }
        What::Mat(w, d) => {
            // Ковёр на полу, край чуть заходит за свои клетки.
            let Some(o) = s.owner else { return };
            let (e, y) = (0.18, 0.014);
            let (w, d) = (w as f32 + e, d as f32 + e);
            let rug = o.set().rug;
            let ink = if rug.dye == 0 { Ink::Whole(rug.layer) } else { Ink::DyedWhole(rug.layer, rug.dye as usize - 1) };
            // Рисунок ковра лежит вдоль длинной стороны.
            let p = [[-e, y, d], [w, y, d], [w, y, -e], [-e, y, -e]];
            let turn = usize::from(d > w);
            k.put(std::array::from_fn(|i| p[(i + turn) % 4]), [[0.0, 1.0, 0.0]; 4], ink);
            for (a, b, n) in [([-e, d], [w, d], [0.0, 0.0, 1.0]), ([-e, -e], [w, -e], [0.0, 0.0, -1.0]), ([-e, -e], [-e, d], [-1.0, 0.0, 0.0]), ([w, -e], [w, d], [1.0, 0.0, 0.0])] {
                k.flat([[a[0], 0.0, a[1]], [b[0], 0.0, b[1]], [b[0], y, b[1]], [a[0], y, a[1]]], n, Ink::Flat(BROWN));
            }
        }
        What::Board(n) => {
            let w = n as f32 - 0.2;
            k.sheet([0.1, 1.0], [0.1 + w, 2.1], 0.03, Ink::Flat(BOARD));
            let ink = Ink::Flat(HONEY);
            k.slab([0.06, 0.96, 0.0], [0.14 + w, 1.0, 0.09], ink, BACK);
            k.slab([0.06, 2.1, 0.0], [0.14 + w, 2.14, 0.04], ink, BACK);
            for x in [0.06, 0.1 + w] {
                k.slab([x, 1.0, 0.0], [x + 0.04, 2.1, 0.04], ink, BACK | TOP | DOWN);
            }
            if k.far == 0.0 {
                // Мел и тряпка на полочке.
                k.slab([0.5, 1.0, 0.045], [0.58, 1.015, 0.06], Ink::Flat(PILLOW), DOWN);
                k.soft([0.9, 1.0, 0.035], [1.06, 1.03, 0.085], 0.01, Ink::Flat(TEAL), DOWN);
            }
        }
        What::Mail => {
            // Два ряда ящиков, один открыт.
            let ink = Ink::Flat(BLUE);
            k.slab([0.02, 1.0, 0.0], [0.98, 1.72, 0.17], ink, BACK);
            for j in 0..6 {
                let (x, y) = (0.035 + (j % 3) as f32 * 0.31, 1.015 + (j / 3) as f32 * 0.35);
                if j == q as usize % 9 {
                    k.sheet([x, y], [x + 0.3, y + 0.34], 0.171, Ink::Flat(BLACK));
                    k.flat([[x, y, 0.17], [x + 0.08, y, 0.42], [x + 0.08, y + 0.34, 0.42], [x, y + 0.34, 0.17]], [1.0, 0.0, 0.0], ink);
                    k.flat([[x, y, 0.17], [x + 0.08, y, 0.42], [x + 0.08, y + 0.34, 0.42], [x, y + 0.34, 0.17]], [-1.0, 0.0, 0.0], ink);
                } else {
                    k.sheet([x, y], [x + 0.3, y + 0.34], 0.174, Ink::Art(12));
                }
            }
        }
        What::Meter => {
            // Щиток на площадке: короб, счётчики, кабель к потолку.
            let ink = Ink::Flat([SAFE, GREY, MINT][q as usize % 3]);
            k.slab([0.16, 1.02, 0.0], [0.84, 1.9, 0.12], ink, BACK);
            for (j, x) in [0.2, 0.52].into_iter().enumerate() {
                k.sheet([x, 1.5], [x + 0.28, 1.86], 0.123, Ink::Art(13));
                for h in 0..3 {
                    k.slab([x + 0.03 + h as f32 * 0.08, 1.16, 0.12], [x + 0.08 + h as f32 * 0.08, 1.28, 0.14], Ink::Flat(if (h + j) % 3 == 0 { RED } else { BLACK }), BACK);
                }
            }
            k.rod([0.5, 1.9, 0.03], [0.5, 3.0, 0.03], 0.018, 5, Ink::Flat(BLACK));
        }
        What::Chute(right) => {
            // Труба от пола до потолка, на стыках муфты, в поясе ковш с ручкой.
            let x = if right { 0.85 } else { 0.15 };
            let ink = Ink::Flat(GREY);
            k.rod([x, 0.0, 0.15], [x, 3.0, 0.15], 0.125, 12, ink);
            for y in [0.0, 1.5, 2.88] {
                k.rod([x, y, 0.15], [x, y + 0.12, 0.15], 0.142, 12, ink);
            }
            k.slab([x - 0.13, 0.82, 0.15], [x + 0.13, 1.16, 0.31], Ink::Flat(SAFE), BACK);
            k.slab([x - 0.06, 1.08, 0.31], [x + 0.06, 1.1, 0.345], Ink::Flat(BLACK), BACK);
        }
        What::Switch(right) => {
            let x = if right { 0.8 } else { 0.2 };
            k.soft([x - 0.04, 1.36, 0.0], [x + 0.04, 1.44, 0.014], 0.005, Ink::Flat(PILLOW), BACK);
            k.flat([[x - 0.015, 1.375, 0.016], [x + 0.015, 1.375, 0.016], [x + 0.015, 1.425, 0.024], [x - 0.015, 1.425, 0.024]], [0.0, 0.0, 1.0], Ink::Flat(WHITE));
        }
        What::Socket => {
            k.soft([0.46, 0.28, 0.0], [0.54, 0.36, 0.014], 0.005, Ink::Flat(PILLOW), BACK);
            for x in [0.485, 0.507] {
                k.sheet([x, 0.315], [x + 0.008, 0.323], 0.016, Ink::Flat(BLACK));
            }
        }
        What::Apron(l) => {
            // Фартук из плитки над столешницей. Рисунок берём из ряда ниже бордюра.
            k.slab([0.0, 0.86, 0.0], [1.0, 1.42, 0.008], l.ink(), BACK | DOWN | LEFT | RIGHT);
            hang(k, i, 1.0);
        }
    }
}

/// Откосы, подоконник и шторы одного окна. Окно идёт от x = 0 на n клеток вправо, стекло стоит в середине стены.
fn window(k: &mut Kit, s: &Style, (n, lo, hi): (i32, f32, f32), [down, wide, ends]: [[bool; 2]; 3]) {
    let (w, glass) = (n as f32, -0.47);
    let ink = Ink::Flat(if s.trim == BROWN || s.trim == HONEY { s.trim } else { WHITE });
    let lime = Ink::Tex(L::Ceiling);
    // Штукатурка откосов лежит на кладке слоем, у края стены виден её торец.
    const LAYER: f32 = 0.012;
    for (x, e, on) in [(0.0, 1.0, ends[0]), (w, -1.0, ends[1])] {
        if on {
            let g = x + e * LAYER;
            k.flat([[g, lo, glass], [g, lo, 0.0], [g, hi, 0.0], [g, hi, glass]], [e, 0.0, 0.0], lime);
            k.sheet([x.min(g), lo], [x.max(g), hi], 0.0, lime);
            // Окно бывает шире комнаты: сквозь соседнее стекло видно откос с тыла.
            k.flat([[x, lo, glass], [x, lo, 0.0], [x, hi, 0.0], [x, hi, glass]], [-e, 0.0, 0.0], lime);
        }
    }
    k.flat([[0.0, hi - LAYER, glass], [w, hi - LAYER, glass], [w, hi - LAYER, 0.0], [0.0, hi - LAYER, 0.0]], [0.0, -1.0, 0.0], lime);
    k.sheet([0.0, hi - LAYER], [w, hi], 0.0, lime);
    if lo > 0.0 {
        // Доска выступает в комнату и заходит за края проёма.
        let (a, b) = (if wide[0] { -0.05 } else { 0.0 }, if wide[1] { w + 0.05 } else { w });
        k.soft([a, lo - 0.03, 0.0], [b, lo + 0.012, 0.13], 0.012, ink, BACK);
        k.flat([[0.0, lo + 0.012, glass], [w, lo + 0.012, glass], [w, lo + 0.012, 0.0], [0.0, lo + 0.012, 0.0]], [0.0, 1.0, 0.0], ink);
    }
    let h = s.key >> 11;
    let Some(cloth) = s.drape.filter(|_| lo > 0.0) else {
        if matches!(s.kind, Use::Public | Use::Class) && lo > 0.0 && h & 1 == 0 {
            // Жалюзи подняты: стопка планок под потолком.
            for i in 0..7 {
                let y = hi - 0.05 - i as f32 * 0.028;
                k.flat([[0.03, y, -0.10], [w - 0.03, y, -0.10], [w - 0.03, y + 0.018, -0.04], [0.03, y + 0.018, -0.04]], [0.0, -1.0, 0.0], Ink::Flat(PAPER));
            }
            k.slab([0.02, hi - 0.05, -0.12], [w - 0.02, hi - 0.012, -0.02], Ink::Flat(WHITE), TOP | LEFT | RIGHT);
            // С улицы стопка глухая.
            k.sheet_back([0.03, hi - 0.05 - 6.0 * 0.028], [w - 0.03, hi - 0.05], -0.10, Ink::Flat(PAPER));
        }
        return;
    };
    let top = (hi + 0.13).min(2.9);
    let (a, b) = (if wide[0] { -0.3 } else { 0.02 }, if wide[1] { w + 0.3 } else { w - 0.02 });
    let short = s.kind == Use::Kitchen || h & 3 == 0;
    let rod = Ink::Flat([BRASS, BROWN, WHITE][(h >> 2) as usize % 3]);
    k.rod([a, top, 0.17], [b, top, 0.17], 0.013, 5, rod);
    for x in [a + 0.06, b - 0.06] {
        k.slab([x - 0.01, top - 0.01, 0.0], [x + 0.01, top + 0.01, 0.17], rod, BACK | FRONT);
    }
    if a < 0.0 {
        k.soft([a - 0.05, top - 0.024, 0.146], [a, top + 0.024, 0.194], 0.012, rod, 0);
    }
    if b > w {
        k.soft([b, top - 0.024, 0.146], [b + 0.05, top + 0.024, 0.194], 0.012, rod, 0);
    }
    let ink = cloth.ink();
    for (side, x0) in [a, b].into_iter().enumerate() {
        let e = if side == 0 { 1.0 } else { -1.0 };
        let foot = if short || !down[side] { lo + 0.03 } else { 0.03 + (h >> 4 & 1) as f32 * 0.05 };
        // Собрана складками, у пояса перехвачена или висит свободно.
        let tied = h >> 5 & 1 == 0;
        let wide = if n == 1 { 0.40 } else { 0.52 };
        let folds = if k.far > 0.03 { 4 } else { 10 };
        let row = |t: f32| -> Vec<V3> {
            let y = top + (foot - top) * t;
            let pinch = if tied { 1.0 - 0.5 * (-((t - 0.62) * 5.0).powi(2)).exp() } else { 1.0 - 0.12 * t };
            (0..=folds).map(|j| {
                let u = j as f32 / folds as f32;
                let fold = if folds > 4 { (j as f32 * std::f32::consts::PI).cos() * (0.024 + 0.012 * t) } else { 0.0 };
                [x0 + e * u * wide * pinch, y, 0.17 + fold + 0.008 * (u * 17.0 + t * 5.0).sin()]
            }).collect()
        };
        let rows: Vec<Vec<V3>> = [0.0, 0.38, 0.62, 1.0].map(row).into();
        k.skin(&rows, Out::To([0.0, 0.0, 1.0]), ink);
        // Изнанку видно с улицы. Ряды те же, что у лица: иначе между ними остаются щели.
        let rows: Vec<Vec<V3>> = rows.iter().map(|r| r.iter().map(|p| [p[0], p[1], p[2] - 0.004]).collect()).collect();
        k.skin(&rows, Out::To([0.0, 0.0, -1.0]), ink);
    }
    if h >> 7 & 3 == 0 {
        // Ламбрекен: узкая полоса ткани во всю ширину.
        let m = n as usize * if k.far > 0.03 { 2 } else { 6 };
        let row = |y: f32| -> Vec<V3> { (0..=m).map(|j| [a + (b - a) * j as f32 / m as f32, y, 0.21 + if j % 2 == 0 { 0.012 } else { 0.0 }]).collect() };
        k.skin(&[row(top + 0.03), row(top - 0.2)], Out::To([0.0, 0.0, 1.0]), ink);
        k.skin(&[row(top + 0.03), row(top - 0.2)], Out::To([0.0, 0.0, -1.0]), ink);
    }
}

/// Светильник под потолком. Света в городе нет: все погасли.
fn lamp(k: &mut Kit, kind: u8, x: f32, z: f32, q: u32) {
    let wire = Ink::Flat(BLACK);
    let bulb = |k: &mut Kit, x: f32, y: f32, z: f32| {
        k.lathe(x, z, &[(0.0, y - 0.1), (0.028, y - 0.085), (0.034, y - 0.06), (0.018, y - 0.02), (0.016, y)], 6, Ink::Flat(MILK));
        k.rod([x, y, z], [x, y + 0.045, z], 0.019, 6, wire);
    };
    match kind {
        0 => {
            // Лампочка на проводе.
            k.rod([x, 2.5, z], [x, 3.0, z], 0.006, 3, wire);
            bulb(k, x, 2.46, z);
        }
        1 => {
            // Плафон у потолка.
            k.lathe(x, z, &[(0.0, 2.84), (0.09, 2.85), (0.15, 2.89), (0.17, 2.95), (0.17, 3.0)], 10, Ink::Flat(MILK));
        }
        2 => {
            // Абажур с бахромой.
            let c = Ink::Flat([BRICK, MUSTARD, GREEN, PINK][q as usize & 3]);
            k.rod([x, 2.62, z], [x, 3.0, z], 0.007, 3, wire);
            let line = [(0.24, 2.32), (0.23, 2.40), (0.15, 2.56), (0.05, 2.62)];
            k.lathe(x, z, &line, 12, c);
            k.lathe(x, z, &[(0.243, 2.27), (0.243, 2.32)], 12, Ink::Flat(CREAM));
            let mut inner = Kit { far: k.far, ..Kit::new(0) };
            inner.lathe(x, z, &[(0.239, 2.27), (0.235, 2.32), (0.225, 2.40), (0.145, 2.56)], 12, Ink::Flat(CREAM));
            for q in &mut inner.quads {
                q.at.reverse();
                q.normal = [q.normal[3], q.normal[2], q.normal[1], q.normal[0]].map(|n| n.map(|v| -v));
            }
            k.quads.extend(inner.quads);
            bulb(k, x, 2.46, z);
        }
        3 => {
            // Люстра на три или пять рожков.
            let c = Ink::Flat([BRASS, BROWN, CHROME][q as usize % 3]);
            let n = if q >> 4 & 1 == 0 { 3 } else { 5 };
            k.rod([x, 2.5, z], [x, 3.0, z], 0.01, 5, c);
            k.lathe(x, z, &[(0.0, 2.44), (0.03, 2.46), (0.045, 2.5), (0.02, 2.54)], 8, c);
            k.lathe(x, z, &[(0.055, 2.96), (0.055, 3.0)], 8, c);
            for i in 0..n {
                let (s, o) = ((i as f32 / n as f32 + 0.07) * std::f32::consts::TAU).sin_cos();
                let at = |r: f32, y: f32| [x + o * r, y, z + s * r];
                k.rod(at(0.02, 2.49), at(0.17, 2.44), 0.008, 4, c);
                k.rod(at(0.17, 2.44), at(0.25, 2.50), 0.008, 4, c);
                let p = at(0.25, 0.0);
                // Один плафон разбит.
                if i > 0 || q >> 6 & 3 != 0 {
                    k.lathe(p[0], p[2], &[(0.02, 2.5), (0.05, 2.53), (0.062, 2.58), (0.05, 2.63)], 7, Ink::Flat(MILK));
                } else {
                    bulb(k, p[0], 2.6, p[2]);
                }
            }
        }
        _ => {
            // Тарелка на трёх подвесах.
            for i in 0..3 {
                let (s, o) = (i as f32 / 3.0 * std::f32::consts::TAU).sin_cos();
                k.rod([x + o * 0.2, 2.72, z + s * 0.2], [x, 3.0, z], 0.004, 3, Ink::Flat(BRASS));
            }
            k.lathe(x, z, &[(0.0, 2.66), (0.12, 2.67), (0.19, 2.70), (0.215, 2.74)], 12, Ink::Flat(MILK));
            k.lathe(x, z, &[(0.215, 2.74), (0.222, 2.745), (0.222, 2.755)], 12, Ink::Flat(BRASS));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    /// Отделка говорит о достатке: у бедных бывает крашеный низ и голая штукатурка, у богатых их нет.
    #[test]
    fn walls_follow_wealth() {
        let all = |kind: Use, rich: u8| (0..200).map(|n| walls_of(kind, n, 9, false, rich)[0] as u8).collect::<HashSet<u8>>();
        let cheap = |s: &HashSet<u8>| [L::DadoG, L::DadoB, L::DadoT, L::Plaster].iter().any(|l| s.contains(&(*l as u8)));
        for kind in [Use::Living, Use::Sleep, Use::Kitchen, Use::Hall] {
            let [poor, usual, rich] = [0, 1, 2].map(|k| all(kind, k));
            assert!(cheap(&poor) && !cheap(&rich), "{kind:?}");
            assert!(rich.len() > 2 && poor != usual && usual != rich, "{kind:?}");
        }
        assert!(!cheap(&all(Use::Bath, 2)));
    }
}
