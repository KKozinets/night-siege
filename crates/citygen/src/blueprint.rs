//! Чертежи общественных зданий буквами: у больницы, участка, школы и магазина свой план, а не общий коридор с комнатами.
//!
//! Строка чертежа — ряд клеток вдоль фасада, первая строка выходит на улицу. Что значат знаки:
//! `#` стена, `=` окно, `*` стекло от пола до потолка, `:` перегородка, `!` решётка, пробел — улица, `.` пол, `~` пола нет;
//! `+` дверь, `?` дверь, которая бывает заперта, `&` железная дверь, `$` железная дверь на замке, `%` проём без двери;
//! `,` окно раздачи, `-` перила, `|` прилавок до пояса, `>` `<` `^` `_` ступени вверх вправо, влево, к улице и от неё.
//! Большая буква — имя комнаты: чем её обставить, говорит `Use`. Малые буквы — вещи на своих местах (`thing`).
//! Стены общие для всех городов, а обстановка, назначение части комнат, отделка и зеркало у каждого здания свои.
use crate::autos::{Auto, Model, State};
use crate::city::*;
use crate::houses::*;
use crate::rooms::*;
use world::*;

const SIDES: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

/// Этаж чертежа.
pub(crate) type Sheet = &'static [&'static str];

/// Здание: чертежи этажей, облик и назначение комнат.
pub(crate) struct Draft<'a> {
    pub low: Option<Sheet>,
    pub floors: Vec<Sheet>,
    pub look: Look,
    pub kind: Kind,
    /// Пол там, где назначение комнаты не требует другого.
    pub floor: B,
    /// Буква и этаж (-1 подвал): чем обставить.
    pub uses: &'a dyn Fn(char, i32, &mut Rng) -> Use,
    /// Клетка за задней стеной, где до крыши стоит пожарная лестница.
    pub ladder: Option<(i32, i32)>,
}

/// Назначение помещения.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Use {
    /// Коридор, где стоят только лавки и цветы.
    Rest,
    /// Проход вдоль палат: каталка, кресло.
    Passage,
    /// Где ждут: лавки, автомат, цветы.
    Wait,
    Office,
    /// Кабинет начальника.
    Chief,
    /// Стол, вокруг стулья.
    Council,
    /// Склад: полки и ящики.
    Store,
    /// Большая кухня столовой.
    Galley,
    Dining,
    /// Гардероб: ряды вешалок.
    Cloaks,
    Toilets,
    Archive,
    Laundry,
    // Больница.
    Ward,
    /// Палата, где лежат под капельницами.
    Intensive,
    Surgery,
    Doctor,
    Procedure,
    Pharmacy,
    Xray,
    Morgue,
    Lab,
    /// Пост сестры.
    Nurse,
    // Полиция.
    Duty,
    Cell,
    Armory,
    Briefing,
    Bullpen,
    Questioning,
    Lockers,
    Evidence,
    Garage,
    // Школа, институт, сад.
    Class,
    Gym,
    Assembly,
    Library,
    Workshop,
    /// Чертёжные доски рядами.
    Drawing,
    Teachers,
    Play,
    Nap,
    Lecture,
    // Жильё на время.
    Bunk,
    Wash,
    Lounge,
    /// Общая кухня на этаж.
    Cookery,
    /// Бар при гостинице.
    Bar,
    /// Гостиничный номер без своей кухни.
    Suite,
    // Торговля и склады.
    Stalls,
    /// Лавки вдоль стен.
    Booths,
    Cold,
    Machines,
    Signals,
    /// Карта на столе, стулья вокруг.
    Maps,
}

/// Обстановка: пол, коек не больше, столов и стульев у каждого, ящики и вещи вдоль стен с их шансами.
struct Kit {
    floor: B,
    beds: i32,
    tables: (i32, i32),
    goods: &'static [(B, f32)],
    things: &'static [(B, f32)],
}
const fn kit(floor: B, beds: i32, tables: (i32, i32), goods: &'static [(B, f32)], things: &'static [(B, f32)]) -> Kit {
    Kit { floor, beds, tables, goods, things }
}

impl Use {
    fn kit(self) -> Kit {
        use B::*;
        match self {
            Use::Rest => kit(Lino, 0, (0, 0), &[], &[(Plant, 0.9), (Plant, 0.7), (Bench, 0.9), (Bench, 0.6), (Plant, 0.5)]),
            Use::Passage => kit(Lino, 0, (0, 0), &[], &[(Gurney, 0.7), (Wheelchair, 0.6), (Bench, 0.8), (Plant, 0.5)]),
            Use::Wait => kit(Tile, 0, (0, 0), &[], &[(Vending, 0.5), (Plant, 0.8), (Cooler, 0.4), (Plant, 0.4), (Bin, 0.5)]),
            Use::Office => kit(Lino, 0, (0, 0), &[(Cabinet, 0.75), (Shelf, 0.6), (Cabinet, 0.25)], &[(Desk, 1.0), (Desk, 0.5), (Hanger, 0.5), (Copier, 0.2), (Plant, 0.35)]),
            Use::Chief => kit(Parquet, 0, (1, 3), &[(Shelf, 0.9), (Cabinet, 0.9)], &[(Desk, 1.0), (Armchair, 1.0), (Clock, 0.4), (Plant, 0.7), (Hanger, 0.6)]),
            Use::Council => kit(Parquet, 0, (0, 0), &[(Cabinet, 0.4)], &[(Plant, 0.6), (Cooler, 0.4), (Clock, 0.3)]),
            Use::Store => kit(Tile, 0, (0, 0), &[(Shelf, 0.9), (Shelf, 0.6), (Crate, 0.6)], &[(Sacks, 0.4), (Barrel, 0.2)]),
            Use::Galley => kit(Tile, 0, (1, 0), &[(Fridge, 0.9), (Cabinet, 0.7), (Fridge, 0.4), (Shelf, 0.5)], &[(Stove, 1.0), (Stove, 1.0), (Sink, 1.0), (Sink, 0.7), (Sacks, 0.4), (Freezer, 0.5)]),
            Use::Dining => kit(Tile, 0, (0, 0), &[], &[(Plant, 0.6), (Cooler, 0.4)]),
            Use::Cloaks => kit(Lino, 0, (0, 0), &[(Wardrobe, 0.5)], &[]),
            Use::Toilets => kit(Tile, 0, (0, 0), &[], &[(Toilet, 1.0), (Toilet, 1.0), (Toilet, 0.6), (Sink, 1.0), (Sink, 0.8)]),
            Use::Archive => kit(Lino, 0, (0, 0), &[(Shelf, 1.0), (Shelf, 0.6)], &[(Desk, 0.8), (Copier, 0.4)]),
            Use::Laundry => kit(Tile, 0, (1, 0), &[(Shelf, 0.6)], &[(Washer, 1.0), (Washer, 1.0), (Washer, 0.8), (Laundry, 0.9), (Ironing, 0.9), (Laundry, 0.5)]),
            Use::Ward => kit(Lino, 8, (0, 0), &[(MedBox, 1.0), (Cabinet, 0.8), (MedBox, 0.6), (Cabinet, 0.4)], &[(Nightstand, 1.0), (Nightstand, 0.8), (Nightstand, 0.6), (Drip, 0.8), (Drip, 0.4), (Divider, 0.5), (Wheelchair, 0.4), (Sink, 0.7)]),
            Use::Intensive => kit(Tile, 4, (0, 0), &[(MedBox, 1.0), (MedBox, 0.8), (Cabinet, 0.6)], &[(Drip, 1.0), (Drip, 1.0), (Drip, 0.8), (Divider, 0.9), (Divider, 0.7), (Copier, 0.6), (Sink, 0.8)]),
            Use::Surgery => kit(Tile, 0, (0, 0), &[(MedBox, 1.0), (MedBox, 1.0), (Cabinet, 1.0), (Shelf, 0.7)], &[(Drip, 1.0), (Sink, 1.0), (Sink, 0.8), (Cylinders, 0.8), (Copier, 0.6)]),
            Use::Doctor => kit(Lino, 0, (0, 0), &[(MedBox, 0.85), (Shelf, 0.7), (Cabinet, 0.4)], &[(Desk, 1.0), (Gurney, 0.8), (Sink, 0.6), (Hanger, 0.6), (Divider, 0.4), (Plant, 0.3)]),
            Use::Procedure => kit(Tile, 0, (0, 0), &[(MedBox, 1.0), (MedBox, 0.7), (Cabinet, 0.7)], &[(Gurney, 1.0), (Drip, 0.9), (Sink, 1.0), (Divider, 0.6), (Drip, 0.4)]),
            Use::Pharmacy => kit(Tile, 0, (0, 0), &[(MedBox, 1.0), (MedBox, 1.0), (Shelf, 1.0), (Shelf, 0.8), (Cabinet, 0.6)], &[(Freezer, 0.5)]),
            Use::Xray => kit(Tile, 0, (0, 0), &[(Cabinet, 0.6)], &[(Divider, 1.0), (Gurney, 1.0), (Copier, 1.0), (Desk, 0.8)]),
            Use::Morgue => kit(Tile, 0, (0, 0), &[(Cabinet, 0.6)], &[(Gurney, 1.0), (Gurney, 1.0), (Gurney, 0.8), (Freezer, 1.0), (Freezer, 1.0), (Freezer, 0.8), (Sink, 1.0)]),
            Use::Lab => kit(Tile, 0, (2, 1), &[(Shelf, 0.9), (MedBox, 0.6), (Cabinet, 0.8), (Shelf, 0.6)], &[(Sink, 1.0), (Freezer, 0.6), (Cooler, 0.3)]),
            Use::Nurse => kit(Lino, 0, (0, 0), &[(MedBox, 0.9), (Cabinet, 0.7)], &[(Desk, 1.0), (Hanger, 0.4), (Plant, 0.3)]),
            Use::Duty => kit(Lino, 0, (0, 0), &[(Locker, 1.0), (Cabinet, 0.8)], &[(Desk, 1.0), (Desk, 0.8), (Cooler, 0.5), (Copier, 0.4)]),
            Use::Cell => kit(Tile, 1, (0, 0), &[], &[(Toilet, 1.0), (Bench, 0.5)]),
            Use::Armory => kit(Tile, 0, (1, 0), &[(Locker, 1.0), (Locker, 1.0), (Locker, 1.0), (Locker, 0.7)], &[]),
            Use::Briefing => kit(Lino, 0, (0, 0), &[(Cabinet, 0.6)], &[(Plant, 0.5), (Cooler, 0.4)]),
            Use::Bullpen => kit(Lino, 0, (0, 0), &[(Cabinet, 1.0), (Cabinet, 1.0), (Shelf, 0.9), (Cabinet, 0.9), (Shelf, 0.6), (Cabinet, 0.6)], &[(Copier, 0.9), (Cooler, 0.8), (Hanger, 0.8), (Plant, 0.6), (Plant, 0.4)]),
            Use::Questioning => kit(Tile, 0, (1, 2), &[], &[]),
            Use::Lockers => kit(Tile, 0, (0, 0), &[(Wardrobe, 0.7), (Wardrobe, 0.5), (Locker, 0.6)], &[(Bench, 1.0), (Hanger, 0.8), (Sink, 0.6)]),
            Use::Evidence => kit(Lino, 0, (0, 0), &[(Shelf, 1.0), (Shelf, 0.8), (Cabinet, 0.8), (Crate, 0.5)], &[(Desk, 0.8), (Bike, 0.5)]),
            Use::Garage => kit(Tile, 0, (1, 0), &[(Crate, 0.5)], &[(Tyres, 1.0), (Tyres, 0.6), (Barrel, 0.7), (Cylinders, 0.4), (Bike, 0.4)]),
            Use::Class => kit(Lino, 0, (0, 0), &[(Shelf, 1.0), (Shelf, 0.7)], &[(Desk, 1.0), (Plant, 0.7), (Plant, 0.4)]),
            Use::Gym => kit(Parquet, 0, (0, 0), &[(Crate, 0.4)], &[(Bench, 1.0), (Bench, 1.0), (Trainer, 0.6), (Bench, 0.7)]),
            Use::Assembly => kit(Parquet, 0, (0, 0), &[], &[(Piano, 1.0), (Plant, 0.6)]),
            Use::Library => kit(Parquet, 0, (0, 0), &[(Shelf, 1.0), (Shelf, 0.8)], &[(Desk, 1.0), (Plant, 0.7), (Clock, 0.4)]),
            Use::Workshop => kit(Tile, 0, (1, 0), &[(Crate, 0.8), (Shelf, 0.8), (Crate, 0.4)], &[(Lathe, 1.0), (Lathe, 1.0), (Lathe, 0.8), (Cylinders, 0.5), (Barrel, 0.4)]),
            Use::Drawing => kit(Lino, 0, (0, 0), &[(Shelf, 0.9), (Cabinet, 0.5)], &[(Desk, 1.0), (Plant, 0.6)]),
            Use::Teachers => kit(Lino, 0, (1, 4), &[(Shelf, 0.9), (Cabinet, 0.9), (Shelf, 0.4)], &[(Hanger, 1.0), (Desk, 0.9), (Desk, 0.6), (Copier, 0.6), (Plant, 0.6), (Cooler, 0.4)]),
            Use::Play => kit(Carpet, 0, (2, 2), &[(Shelf, 0.9), (Shelf, 0.6)], &[(Toys, 1.0), (Toys, 1.0), (Toys, 0.8), (Easel, 0.5), (Aquarium, 0.4), (Plant, 0.5), (Piano, 0.15)]),
            Use::Nap => kit(Lino, 0, (0, 0), &[(Wardrobe, 0.5)], &[]),
            Use::Lecture => kit(Parquet, 0, (0, 0), &[], &[]),
            Use::Bunk => kit(Lino, 3, (1, 2), &[(Wardrobe, 0.6), (Cabinet, 0.9), (Fridge, 0.4), (Cabinet, 0.6)], &[(Nightstand, 0.8), (Hanger, 0.5), (Bags, 0.4), (Guitar, 0.15)]),
            Use::Wash => kit(Tile, 0, (0, 0), &[], &[(Bath, 1.0), (Bath, 0.8), (Sink, 1.0), (Sink, 0.9), (Toilet, 1.0), (Toilet, 0.8), (Washer, 0.5), (Laundry, 0.4)]),
            Use::Lounge => kit(Carpet, 0, (1, 2), &[(Shelf, 0.5)], &[(Sofa, 1.0), (Armchair, 1.0), (Armchair, 0.8), (Tv, 0.9), (Plant, 0.8), (Torchere, 0.6), (Aquarium, 0.3)]),
            Use::Cookery => kit(Tile, 0, (2, 3), &[(Fridge, 1.0), (Fridge, 0.8), (Cabinet, 0.8)], &[(Stove, 1.0), (Stove, 1.0), (Sink, 1.0), (Sink, 0.8), (Bin, 0.6)]),
            Use::Bar => kit(Carpet, 0, (3, 2), &[(Fridge, 0.8), (Shelf, 0.6), (Cabinet, 0.6)], &[(Sofa, 1.0), (Armchair, 1.0), (Armchair, 0.8), (Plant, 0.9), (Tv, 0.8), (Torchere, 0.6)]),
            Use::Suite => kit(Carpet, 2, (0, 0), &[(Wardrobe, 0.7), (Cabinet, 0.9), (Fridge, 0.5), (Cabinet, 0.2)], &[(Nightstand, 1.0), (Tv, 0.7), (Armchair, 0.5), (Bags, 0.3), (Torchere, 0.4)]),
            Use::Stalls => kit(Tile, 0, (0, 0), &[], &[]),
            Use::Booths => kit(Tile, 0, (0, 0), &[(Shelf, 0.9), (Shelf, 0.9), (Shelf, 0.8), (Shelf, 0.6), (Crate, 0.4)], &[(Table, 1.0), (Table, 0.9), (Table, 0.8), (Table, 0.7)]),
            Use::Cold => kit(Tile, 0, (0, 0), &[(Fridge, 0.9), (Fridge, 0.6), (Crate, 0.4)], &[(Freezer, 1.0), (Freezer, 1.0), (Freezer, 0.8), (Freezer, 0.6)]),
            Use::Machines => kit(Tile, 0, (0, 0), &[(Crate, 0.9), (Crate, 0.8), (Crate, 0.6), (Locker, 0.5)], &[(Barrel, 0.9), (Cylinders, 0.8), (Sacks, 0.6), (Tyres, 0.4)]),
            Use::Signals => kit(Lino, 0, (1, 1), &[(Cabinet, 1.0), (Shelf, 0.7)], &[(Desk, 1.0), (Desk, 1.0), (Desk, 0.7), (Copier, 0.7), (Hanger, 0.4)]),
            Use::Maps => kit(Parquet, 0, (0, 0), &[(Cabinet, 0.9), (Cabinet, 0.7), (Shelf, 0.7)], &[(Hanger, 0.7), (Plant, 0.4)]),
        }
    }
}

/// Вещь, которую в чертеже поставили на своё место.
fn thing(c: char) -> Option<B> {
    Some(match c {
        'a' => B::Armchair,
        'b' => B::Bed,
        'c' => B::Chair,
        'd' => B::Divider,
        'e' => B::Desk,
        'f' => B::Stove,
        'g' => B::Gondola,
        'h' => B::Vending,
        'i' => B::Sink,
        'j' => B::Gurney,
        'k' => B::Cabinet,
        'l' => B::Locker,
        'm' => B::MedBox,
        'n' => B::Bench,
        'o' => B::Sofa,
        'p' => B::Plant,
        'q' => B::Till,
        'r' => B::Fridge,
        's' => B::Shelf,
        't' => B::Table,
        'u' => B::Toilet,
        'v' => B::Bath,
        'w' => B::Wardrobe,
        'x' => B::Crate,
        'y' => B::Hanger,
        'z' => B::Freezer,
        '5' => B::MedBox,
        '1' => B::Boiler,
        '2' => B::Lathe,
        '3' => B::Barrel,
        '4' => B::Sacks,
        _ => return None,
    })
}
/// Ступени: куда поднимаются.
fn rise(c: char) -> Option<(i32, i32)> {
    match c {
        '>' => Some((1, 0)),
        '<' => Some((-1, 0)),
        '^' => Some((0, -1)),
        '_' => Some((0, 1)),
        _ => None,
    }
}

/// Чертёж этажа, разобранный на клетки.
pub(crate) struct Grid {
    w: i32,
    d: i32,
    cells: Vec<char>,
}
impl Grid {
    pub fn new(s: Sheet) -> Self {
        let rows: Vec<Vec<char>> = s.iter().map(|r| r.chars().collect()).collect();
        let w = rows[0].len();
        for (v, r) in rows.iter().enumerate() {
            assert!(r.len() == w, "строка {v} чертежа длиной {} вместо {w}: «{}»", r.len(), s[v]);
        }
        Grid { w: w as i32, d: rows.len() as i32, cells: rows.concat() }
    }
    /// Ширина по фасаду и глубина.
    pub fn size(s: Sheet) -> (i32, i32) {
        (s[0].chars().count() as i32, s.len() as i32)
    }
    fn at(&self, u: i32, v: i32) -> char {
        if u < 0 || v < 0 || u >= self.w || v >= self.d { ' ' } else { self.cells[(v * self.w + u) as usize] }
    }
    /// Клетка на краю здания: рядом улица.
    fn outer(&self, u: i32, v: i32) -> bool {
        self.at(u, v) != ' ' && (-1..=1).any(|a| (-1..=1).any(|b| self.at(u + a, v + b) == ' '))
    }
    fn open(c: char) -> bool {
        c == '.' || c == '-' || c == '|' || c.is_ascii_alphanumeric()
    }
    fn gate(c: char) -> bool {
        matches!(c, '+' | '?' | '&' | '$' | '%')
    }
    fn all(&self) -> impl Iterator<Item = (i32, i32)> + use<> {
        let w = self.w;
        (0..self.d).flat_map(move |v| (0..w).map(move |u| (u, v)))
    }
}

impl City {
    /// Строит здание по чертежам. Перо смотрит фасадом на улицу. Возвращает число этажей.
    pub(crate) fn raise_draft(&mut self, p: Pen, d: &Draft) -> i32 {
        let grids: Vec<Grid> = d.floors.iter().map(|s| Grid::new(s)).collect();
        let low = d.low.map(Grid::new);
        let n = grids.len() as i32;
        for (u, v) in grids[0].all().filter(|c| grids[0].at(c.0, c.1) != ' ') {
            self.build(p.rect((u, v), (u, v)));
        }
        if let Some(g) = &low {
            self.sheet(p, d, g, None, -1, n);
        }
        for (f, g) in grids.iter().enumerate() {
            self.sheet(p, d, g, f.checked_sub(1).map(|k| &grids[k]), f as i32, n);
        }
        // Крыша верхнего этажа.
        let top = &grids[grids.len() - 1];
        for (u, v) in top.all().filter(|c| top.at(c.0, c.1) != ' ') {
            self.cover(p, d, top, (u, v), n, n);
        }
        let floors = low.iter().map(|g| (-1, g)).chain(grids.iter().enumerate().map(|(f, g)| (f as i32, g)));
        for (f, g) in floors.clone() {
            self.stairs(p, g, f);
        }
        for (f, g) in floors {
            self.fill_sheet(p, d, g, f);
        }
        if let Some((u, v)) = d.ladder {
            self.escape(p, u, v, n);
        }
        self.cloister(p, &grids[0]);
        n
    }

    /// Двор между крыльями: дорожка от двери, деревья и лавки.
    fn cloister(&mut self, p: Pen, g: &Grid) {
        let (mut trees, mut path) = (vec![], vec![]);
        for (u, v) in g.all().filter(|c| c.1 > 0 && g.at(c.0, c.1) == ' ') {
            if Grid::gate(g.at(u, v - 1)) {
                path.extend((v..g.d).map(|k| (u, k)));
            }
            // До стен не меньше трёх клеток, иначе ветки лезут в окна.
            if u % 4 == 1 && v % 4 == 2 && (-2..=2).all(|a| (-2..=2).all(|b| g.at(u + a, v + b) == ' ')) {
                trees.push((u, v));
            }
        }
        for &(u, v) in &path {
            if self.look(p, u, G, v) == B::Grass {
                self.put(p, u, G, v, B::Paver);
            }
        }
        for (u, v) in trees {
            if self.look(p, u, G + 1, v) != B::Air || path.iter().any(|q| (q.0 - u).abs() < 2) {
                continue;
            }
            if self.r.chance(0.6) {
                let (x, z) = p.at(u, v);
                self.tree(x, z);
            } else if self.r.chance(0.5) {
                self.put(p, u, G + 1, v, B::Bench);
            }
        }
    }

    /// Плита крыши над клеткой нижнего этажа f - 1, по краю парапет.
    fn cover(&mut self, p: Pen, d: &Draft, under: &Grid, (u, v): (i32, i32), f: i32, floors: i32) {
        let y = G + 1 + f * FLOOR;
        let edge = under.outer(u, v);
        self.put(p, u, y - 1, v, if edge { d.look.trim } else { B::Roof });
        if edge && self.look(p, u, y, v) == B::Air {
            self.put(p, u, y, v, d.look.wall);
        }
        let _ = floors;
    }

    fn sheet(&mut self, p: Pen, d: &Draft, g: &Grid, under: Option<&Grid>, f: i32, floors: i32) {
        let y = G + 1 + f * FLOOR;
        let deep = f < 0;
        for (u, v) in g.all() {
            let c = g.at(u, v);
            if c == ' ' {
                if under.is_some_and(|q| q.at(u, v) != ' ') {
                    self.cover(p, d, under.unwrap_or(g), (u, v), f, floors);
                }
                continue;
            }
            let outer = g.outer(u, v);
            let side = g.at(u, v - 1) == ' ' || g.at(u, v + 1) == ' ';
            let (k, len) = if side { (u, g.w) } else { (v, g.d) };
            let bay = if matches!(c, '=' | '*') { Bay::Pane } else { Bay::Pier };
            let skin = |h: i32| if deep { B::Concrete } else { d.look.skin(k, len, f, h, floors, bay) };
            self.put(p, u, y - 1, v, if outer { skin(-1) } else if c == '~' { B::Air } else { d.floor });
            for h in 0..3 {
                let b = match c {
                    '#' => skin(h),
                    '=' if h == 0 => skin(h),
                    '=' | '*' => B::Glass,
                    ':' => B::Wallpaper,
                    '!' => B::Iron,
                    // Над дверью в решётке тоже решётка.
                    '+' | '?' | '&' | '$' if h == 2 && SIDES.iter().any(|s| g.at(u + s.0, v + s.1) == '!') => B::Iron,
                    '+' | '?' | '&' | '$' | '%' if h == 2 => if outer { skin(h) } else { B::Wallpaper },
                    '+' => B::Door,
                    '?' => B::Door,
                    '&' => B::Steel,
                    '$' => B::SteelLocked,
                    ',' => [B::Table, B::Air, B::Wallpaper][h as usize],
                    '-' if h == 0 => B::Iron,
                    '|' if h == 0 => B::Table,
                    _ => B::Air,
                };
                self.put(p, u, y + h, v, b);
            }
            if c == '?' && self.r.chance(0.3) {
                (0..2).for_each(|h| self.put(p, u, y + h, v, B::Locked));
            }
        }
    }

    /// Марши: ступень за ступенью вверх, над ними проём в перекрытии.
    fn stairs(&mut self, p: Pen, g: &Grid, f: i32) {
        let y = G + 1 + f * FLOOR;
        for (u, v) in g.all() {
            let c = g.at(u, v);
            let Some(a) = rise(c) else { continue };
            let i = (1..4).take_while(|k| g.at(u - a.0 * k, v - a.1 * k) == c).count() as i32;
            assert!(i < 3, "марш длиннее трёх ступеней: этаж {f}, {u}, {v}");
            self.put(p, u, y + i, v, B::Stair);
            (i + 1..4).for_each(|h| self.put(p, u, y + h, v, B::Air));
            if f < 0 {
                // Под ступенями глухо: туда не заглянуть.
                (0..i).for_each(|h| self.put(p, u, y + h, v, B::Concrete));
            }
        }
    }

    /// Обстановка: сначала то, что нарисовано, потом комнаты по назначению.
    fn fill_sheet(&mut self, p: Pen, d: &Draft, g: &Grid, f: i32) {
        let y = G + 1 + f * FLOOR;
        for (u, v) in g.all() {
            if let Some(b) = thing(g.at(u, v)) {
                // Почти всё давно вынесли: обыскать можно каждую четвёртую полку.
                let b = match b {
                    B::Gondola if self.r.chance(0.24) => B::Shelf,
                    // Аптечка над раковиной есть не в каждой ванной.
                    B::MedBox if g.at(u, v) == '5' && self.r.chance(0.7) => B::Sink,
                    _ => b,
                };
                self.set(p, y, (u, v), b, d.kind);
            }
        }
        for (u, v) in g.all() {
            let c = g.at(u, v);
            if !c.is_ascii_uppercase() {
                continue;
            }
            let what = (d.uses)(c, f, &mut self.r);
            let rm = self.traced(p, y, g, (u, v));
            if matches!(what, Use::Suite | Use::Bunk) && d.kind == Kind::Flat {
                self.tenant();
            }
            self.equip(p, y, &rm, what, d.kind);
            self.theme = Theme::Plain;
        }
        // После мебели и своими числами: остальной город от машины не меняется.
        for (u, v) in g.all().filter(|c| g.at(c.0, c.1) == '6') {
            self.garaged(p, (u, v), d.kind);
        }
    }

    /// Служебная машина в гараже, багажником к стене: от клетки чертежа четыре вправо и две вглубь.
    fn garaged(&mut self, p: Pen, (u, v): (i32, i32), kind: Kind) {
        let r = p.rect((u, v), (u + 3, v + 1));
        let nose = p.at(u, v);
        // Что стояло на её месте и вплотную, вынесли.
        for z in r.z0 - 1..=r.z1 + 1 {
            for x in r.x0 - 1..=r.x1 + 1 {
                (1..4).for_each(|h| self.w.put(x, G + h, z, B::Air));
                self.boxes.retain(|b| b.0 != [x, G + 1, z]);
            }
        }
        let along = r.d() > r.w();
        let state = self.apart(r.x0, r.z0, |c| c.r.pick(&[State::Whole, State::DoorOpen, State::Stripped]));
        let car = Auto { at: [r.x0, G + 1, r.z0], model: Model::Police, state, paint: 4, along, flip: if along { nose.1 == r.z0 } else { nose.0 == r.x0 }, yaw: 0 };
        if let Some(t) = self.stand_auto(car, true) {
            self.boxes.push((t, kind, self.theme));
        }
    }

    /// Комната вокруг буквы: до стен, дверей, решёток и ступеней.
    fn traced(&self, p: Pen, y: i32, g: &Grid, from: (i32, i32)) -> Room {
        let mut cells = vec![from];
        let mut k = 0;
        while k < cells.len() {
            for s in SIDES {
                let n = (cells[k].0 + s.0, cells[k].1 + s.1);
                if Grid::open(g.at(n.0, n.1)) && !cells.contains(&n) {
                    cells.push(n);
                }
            }
            k += 1;
        }
        let fold = |a: fn(i32, i32) -> i32, h: fn(&(i32, i32)) -> i32| cells.iter().map(h).reduce(a).unwrap_or(0);
        let r = Rect::new(fold(i32::min, |c| c.0), fold(i32::min, |c| c.1), fold(i32::max, |c| c.0), fold(i32::max, |c| c.1));
        // У дверей и ступеней вещей не ставят. На середину лестничного проёма этажом выше тоже: пола там уже нет.
        let mut keep: Vec<(i32, i32)> = cells.iter().copied().filter(|c| SIDES.iter().any(|s| { let b = g.at(c.0 + s.0, c.1 + s.1); Grid::gate(b) || rise(b).is_some() || b == '~' || b == ',' })).collect();
        keep.extend(cells.iter().copied().filter(|c| !self.look(p, c.0, y - 1, c.1).solid() || SIDES.iter().any(|s| self.look(p, c.0 + s.0, y - 1, c.1 + s.1) == B::Air && Grid::open(g.at(c.0 + s.0, c.1 + s.1)))));
        // Первой идёт свободная клетка: от неё меряют, цела ли комната.
        keep.sort_by_key(|c| !self.void(p, y, *c));
        if keep.is_empty() {
            keep.push(from);
        }
        let whole = cells.len() as i32 == r.w() * r.d();
        let own = (!whole).then(|| {
            let mut m = vec![false; (r.w() * r.d()) as usize];
            cells.iter().for_each(|c| m[((c.1 - r.z0) * r.w() + c.0 - r.x0) as usize] = true);
            m
        });
        Room { own, ..Room::new(r, keep) }
    }

    /// Ставит вещь в клетку, если комната остаётся проходимой.
    pub(crate) fn place(&mut self, p: Pen, y: i32, rm: &Room, s: (i32, i32), b: B, kind: Kind) -> bool {
        let ok = rm.has(s) && self.fits(p, y, rm, &[s], b);
        if ok {
            self.set(p, y, s, b, kind);
        }
        ok
    }

    pub(crate) fn equip(&mut self, p: Pen, y: i32, rm: &Room, what: Use, kind: Kind) {
        let k = what.kit();
        let r = rm.r;
        for u in r.x0..=r.x1 {
            for v in r.z0..=r.z1 {
                if rm.has((u, v)) && self.look(p, u, y - 1, v).floor() {
                    self.put(p, u, y - 1, v, k.floor);
                }
            }
        }
        let area = rm.area();
        // Вдоль чего идут ряды: вдоль длинной стороны.
        let long = r.w() >= r.d();
        match what {
            // Парты рядами лицом к доске, посередине и по краям проходы.
            Use::Class | Use::Briefing => {
                let seat = if what == Use::Class { B::Table } else { B::Chair };
                let (a0, a1, b0, b1) = if long { (r.x0 + 2, r.x1, r.z0 + 1, r.z1) } else { (r.z0 + 2, r.z1, r.x0 + 1, r.x1) };
                for a in (a0..a1).step_by(if seat == B::Table { 3 } else { 2 }) {
                    for b in b0..b1 {
                        if (b - b0) % 3 == 1 && seat == B::Chair || seat == B::Table && (b - b0) % 2 == 1 || self.r.chance(0.08) {
                            continue;
                        }
                        let at = |a: i32| if long { (a, b) } else { (b, a) };
                        if self.place(p, y, rm, at(a), seat, kind) && seat == B::Table && a < a1 {
                            self.place(p, y, rm, at(a + 1), B::Chair, kind);
                        }
                    }
                }
            }
            // Кресла рядами, проход посередине.
            Use::Assembly | Use::Lecture => {
                let (a0, a1, b0, b1) = if long { (r.x0 + 4, r.x1, r.z0 + 1, r.z1) } else { (r.z0 + 4, r.z1, r.x0 + 1, r.x1) };
                let mid = (b0 + b1) / 2;
                for a in (a0..a1).step_by(2) {
                    for b in (b0..b1).filter(|b| *b != mid) {
                        if self.r.chance(0.93) {
                            self.place(p, y, rm, if long { (a, b) } else { (b, a) }, B::Chair, kind);
                        }
                    }
                }
            }
            Use::Dining => {
                for u in (r.x0 + 1..r.x1).step_by(4) {
                    for v in (r.z0 + 1..r.z1).step_by(3) {
                        if self.place(p, y, rm, (u, v), B::Table, kind) {
                            for s in [(u - 1, v), (u + 1, v)] {
                                if self.r.chance(0.85) {
                                    self.place(p, y, rm, s, B::Chair, kind);
                                }
                            }
                        }
                    }
                }
            }
            Use::Council | Use::Maps => {
                // Длинный стол посередине, стулья по обе стороны.
                let (m, lo, hi) = if long { ((r.z0 + r.z1) / 2, r.x0 + 2, r.x1 - 2) } else { ((r.x0 + r.x1) / 2, r.z0 + 2, r.z1 - 2) };
                for a in lo..=hi {
                    let at = |b: i32| if long { (a, b) } else { (b, a) };
                    if self.place(p, y, rm, at(m), B::Table, kind) {
                        for b in [m - 1, m + 1] {
                            if self.r.chance(0.8) {
                                self.place(p, y, rm, at(b), B::Chair, kind);
                            }
                        }
                    }
                }
            }
            // Столы сотрудников островами по два.
            Use::Bullpen => {
                for u in (r.x0 + 2..r.x1 - 1).step_by(4) {
                    for v in (r.z0 + 1..r.z1).step_by(3) {
                        for (s, c) in [((u, v), (u - 1, v)), ((u + 1, v), (u + 2, v))] {
                            if self.r.chance(0.9) && self.place(p, y, rm, s, B::Desk, kind) {
                                self.place(p, y, rm, c, B::Chair, kind);
                            }
                        }
                    }
                }
            }
            // Стеллажи рядами: обыскать можно те, что ещё не вынесли.
            Use::Library | Use::Archive | Use::Store if area >= 30 => {
                let full = [0.4, 0.4][usize::from(what == Use::Store)];
                let (a0, a1, b0, b1) = if long { (r.x0 + 2, r.x1 - 1, r.z0 + 1, r.z1) } else { (r.z0 + 2, r.z1 - 1, r.x0 + 1, r.x1) };
                for a in (a0..=a1).step_by(3).skip(usize::from(what == Use::Library)) {
                    for b in (b0..b1).filter(|b| (b - b0) % 6 != 4) {
                        let b1 = if self.r.chance(full) { B::Shelf } else { B::Gondola };
                        self.place(p, y, rm, if long { (a, b) } else { (b, a) }, b1, kind);
                    }
                }
            }
            Use::Drawing => {
                for u in (r.x0 + 1..r.x1).step_by(3) {
                    for v in (r.z0 + 2..r.z1).step_by(2) {
                        self.place(p, y, rm, (u, v), B::Easel, kind);
                    }
                }
            }
            // Кроватки рядами.
            Use::Nap => {
                for u in (r.x0..=r.x1).step_by(2) {
                    for v in (r.z0..=r.z1).step_by(2) {
                        if self.r.chance(0.9) {
                            self.place(p, y, rm, (u, v), B::Crib, kind);
                        }
                    }
                }
            }
            Use::Cloaks => {
                for a in (r.x0 + 1..r.x1).step_by(3) {
                    for b in r.z0 + 1..r.z1 {
                        self.place(p, y, rm, (a, b), B::Hanger, kind);
                    }
                }
            }
            Use::Surgery => {
                // Стол под лампой посреди операционной.
                let (u, v) = ((r.x0 + r.x1) / 2, (r.z0 + r.z1) / 2);
                if self.fits(p, y, rm, &[(u, v), (u + 1, v)], B::Gurney) {
                    self.put(p, u, y, v, B::Gurney);
                    self.put(p, u + 1, y, v, B::Gurney);
                }
            }
            Use::Workshop | Use::Machines => {
                // Станки в ряд посреди цеха.
                let (m, lo, hi) = if long { ((r.z0 + r.z1) / 2, r.x0 + 2, r.x1 - 1) } else { ((r.x0 + r.x1) / 2, r.z0 + 2, r.z1 - 1) };
                for a in (lo..hi).step_by(3) {
                    self.place(p, y, rm, if long { (a, m) } else { (m, a) }, B::Lathe, kind);
                }
            }
            Use::Stalls => {
                // Прилавки с проходами между ними: на каких-то ещё лежит товар.
                for u in (r.x0 + 2..r.x1 - 1).step_by(4) {
                    for v in (r.z0 + 1..r.z1).filter(|v| (v - r.z0) % 5 != 0) {
                        let b = if self.r.chance(0.3) { B::Shelf } else if self.r.chance(0.8) { B::Table } else { continue };
                        self.place(p, y, rm, (u, v), b, kind);
                    }
                }
            }
            Use::Wait => {
                for _ in 0..(area / 24).clamp(1, 5) {
                    self.long(p, y, rm, B::Bench);
                }
            }
            _ => {}
        }
        // Койки: сколько влезет, но с проходом.
        for _ in 0..k.beds.min((area / 7).max(1)) {
            self.bed(p, y, rm, false, false);
        }
        for _ in 0..k.tables.0 {
            self.table(p, y, rm, k.tables.1);
        }
        for &(b, odds) in k.goods {
            if self.r.chance(odds) {
                self.wallside(p, y, rm, b, kind);
            }
        }
        for &(b, odds) in k.things {
            if self.r.chance(odds) {
                match b {
                    B::Bench | B::Sofa | B::Bath => _ = self.long(p, y, rm, b),
                    B::Toilet | B::Sink | B::Stove | B::Tv | B::Bin => _ = self.wallside(p, y, rm, b, kind),
                    _ => _ = self.arrange(p, y, rm, b, None),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Чертёж без опечаток: стены снаружи без дыр, вещи не загораживают двери, у ступеней есть куда сойти.
    pub(crate) fn whole(name: &str, floors: &[Sheet]) {
        for (f, s) in floors.iter().enumerate() {
            let g = Grid::new(s);
            for (u, v) in g.all() {
                let c = g.at(u, v);
                let near = |c: &dyn Fn(char) -> bool| SIDES.iter().any(|d| c(g.at(u + d.0, v + d.1)));
                assert!(c != '~' && !Grid::open(c) && c != ':' || !near(&|n| n == ' '), "{name}, этаж {f}: дыра в наружной стене у {u}, {v}");
                assert!(thing(c).is_none() || !near(&Grid::gate), "{name}, этаж {f}: вещь {c} загораживает дверь у {u}, {v}");
                if let Some(a) = rise(c) && rise(g.at(u + a.0, v + a.1)).is_none() {
                    let up = floors.get(f + 1).map(|s| Grid::new(s).at(u + a.0, v + a.1));
                    assert!(up.is_some_and(|c| c == '.' || c == ','), "{name}, этаж {f}: марш у {u}, {v} упирается в {up:?}");
                }
            }
        }
    }

    #[test]
    fn sheets_are_whole() {
        use crate::{clinic, guard, learn::Learn, shops::Shop, stay};
        for l in [Learn::School, Learn::Yard, Learn::Nursery, Learn::Trade, Learn::Uni] {
            whole(&format!("{l:?}"), &l.floors());
        }
        for s in [Shop::Super, Shop::Grocer, Shop::Bazaar, Shop::Hardware, Shop::Pump] {
            whole(&format!("{s:?}"), &s.floors());
        }
        for (name, floors) in clinic::sheets().into_iter().chain(guard::sheets()).chain(stay::sheets()).chain(crate::shops::heat_sheets()).chain(crate::learn::town_sheets()) {
            whole(name, &floors);
        }
    }
}
