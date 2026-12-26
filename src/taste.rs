//! Чем живут хозяева: у каждой квартиры свой ремонт, общий для всех её комнат.
//!
//! Город об этом ничего не знает: стиль выводится из того, что в нём уже есть, — кто жил, какой достаток у квартала, какой
//! пол. Поэтому у всех в партии одна и та же квартира выглядит одинаково, а генератор и сверка города не меняются.
//! Считается один раз по нетронутому городу: снесённая стена не переклеивает обои.
use crate::blocks::L;
use crate::decor::paint::*;
use crate::kit::Coat;
use citygen::{City, Kind, Rect, Size, Theme};
use std::collections::HashMap;
use world::*;

/// Ремонт.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord, Default)]
pub enum Look {
    /// Запущенная: голая лампочка, драные обои, что подобрали, на том и сидят.
    Shabby,
    /// Бабушкина: полировка, ковры, цветастые обои, салфетки.
    #[default]
    Granny,
    /// Дачная: крашеное дерево, вагонка, половики.
    Rural,
    /// Девяностые: белые обои под покраску, кожаный диван, стекло и хром.
    Euro,
    /// Светлая: белые стены, берёза, серая ткань.
    Nordic,
    /// Кирпич, чёрный металл, тёмный дуб, рыжая кожа.
    Loft,
    /// Богатая старая: штоф, резьба, стёганый диван, латунь.
    Classic,
    /// Богатая новая: глухие фасады без ручек, камень, низкая мебель.
    Sleek,
}
pub const LOOKS: [Look; 8] = [Look::Shabby, Look::Granny, Look::Rural, Look::Euro, Look::Nordic, Look::Loft, Look::Classic, Look::Sleek];

/// Подобранные друг к другу отделка и мебель. У стиля их несколько, квартире достаётся один.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Set {
    /// Стены гостиной, спальни, кухни и прихожей.
    pub walls: [Coat; 4],
    /// Стены санузла: выше роста — побелка.
    pub bath: Coat,
    /// Панель по низу стен гостиной и спальни.
    pub panel: Option<Coat>,
    /// Одна стена другая.
    pub accent: Option<Coat>,
    /// Полы: сухой и мокрый.
    pub floor: Coat,
    pub wet: Coat,
    pub ceiling: Coat,
    /// Краска наличников и плинтусов.
    pub trim: usize,
    /// Внутренние двери. None — прежние дощатые.
    pub door: Option<usize>,
    /// Мебель: корпус, вторая отделка, обивка, вторая ткань.
    pub wood: Coat,
    pub pale: Coat,
    pub cloth: Coat,
    pub second: Coat,
    pub drape: Coat,
    pub rug: Coat,
    /// Кухня: фасады и столешница.
    pub front: Coat,
    pub top: Coat,
    /// Ручки, ножки, карнизы.
    pub metal: usize,
}
const fn c(l: L, paint: usize) -> Coat {
    Coat::of(l, paint)
}
const fn r(l: L) -> Coat {
    Coat::raw(l)
}
use L::*;
const LIME: Coat = r(Ceiling);
/// Наборы по стилям, порядок как у `LOOKS`.
const SETS: [[Set; 4]; 8] = [
    // Запущенная: каждая комната в своём, что осталось от прежних хозяев.
    [
        Set { walls: [r(PaperE), r(Plaster), r(DadoG), r(DadoT)], bath: r(DadoB), panel: None, accent: None, floor: r(Floor), wet: r(Lino), ceiling: LIME, trim: BROWN, door: None, wood: r(WoodD), pale: r(Veneer), cloth: r(Sofa), second: r(SofaB), drape: r(Sheet), rug: r(Rug), front: r(Veneer), top: r(Lino), metal: DARK },
        Set { walls: [r(PaperB), r(PaperF), r(DadoB), r(Plaster)], bath: r(DadoG), panel: None, accent: None, floor: r(Lino), wet: r(Tile), ceiling: LIME, trim: WHITE, door: None, wood: r(VeneerD), pale: r(WoodD), cloth: r(SofaB), second: r(SofaC), drape: r(Blanket), rug: r(Rug), front: c(Gloss, MINT), top: r(Veneer), metal: IRON },
        Set { walls: [r(Plaster), r(PaperC), r(DadoT), r(PaperA)], bath: r(TileW), panel: None, accent: None, floor: c(Plank, BROWN), wet: r(Lino), ceiling: LIME, trim: CREAM, door: None, wood: r(Veneer), pale: r(VeneerD), cloth: r(SofaC), second: r(Sofa), drape: r(Sheet), rug: r(Rug), front: c(Gloss, CREAM), top: r(Ceiling), metal: GREY },
        Set { walls: [r(DadoT), r(PaperA), r(Plaster), r(PaperE)], bath: r(DadoT), panel: None, accent: None, floor: r(Floor), wet: r(Tile), ceiling: LIME, trim: BROWN, door: None, wood: r(WoodD), pale: r(VeneerD), cloth: c(Weave, OLIVE), second: r(SofaB), drape: r(BlanketB), rug: r(Rug), front: r(VeneerD), top: r(Veneer), metal: DARK },
    ],
    // Бабушкина.
    [
        Set { walls: [r(PaperD), r(PaperF), r(PaperB), r(PaperE)], bath: r(TileB), panel: None, accent: None, floor: r(Parquet), wet: r(Tile), ceiling: LIME, trim: WHITE, door: None, wood: r(VeneerD), pale: r(Veneer), cloth: r(SofaB), second: c(Velvet, WINE), drape: r(DrapeA), rug: r(Rug), front: r(Veneer), top: r(Granite), metal: BRASS },
        Set { walls: [c(Disco, OCHRE), r(PaperA), c(Disco, SAND), r(PaperG)], bath: r(TileW), panel: None, accent: None, floor: r(Parquet), wet: r(Lino), ceiling: LIME, trim: CREAM, door: None, wood: c(Oak, CHERRY), pale: c(Oak, AMBERWOOD), cloth: c(Velvet, OCHRE), second: r(SofaB), drape: r(DrapeB), rug: c(Kilim, WINE), front: c(Gloss, CREAM), top: r(Veneer), metal: BRASS },
        Set { walls: [c(Damask, SAGE), c(Stripe, ROSE), r(PaperF), r(PaperA)], bath: r(DadoB), panel: None, accent: None, floor: r(Lino), wet: r(Tile), ceiling: LIME, trim: WHITE, door: None, wood: c(Oak, WALNUT), pale: c(Oak, OAK), cloth: c(Velvet, EMERALD), second: c(Velvet, OCHRE), drape: r(DrapeA), rug: r(Rug), front: c(Gloss, SKY), top: r(Ceiling), metal: BRASS },
        Set { walls: [r(PaperI), r(PaperD), r(PaperE), r(PaperJ)], bath: r(TileB), panel: None, accent: None, floor: r(Parquet), wet: r(Tile), ceiling: LIME, trim: BROWN, door: None, wood: r(VeneerD), pale: c(Oak, CHERRY), cloth: c(Velvet, WINE), second: r(SofaC), drape: c(Velvet, WINE), rug: r(Rug), front: r(VeneerD), top: r(Veneer), metal: BRASS },
    ],
    // Дачная.
    [
        Set { walls: [r(Lining), r(Lining), c(Rolled, SAGE), r(Lining)], bath: r(Lining), panel: None, accent: None, floor: c(Plank, CHERRY), wet: c(Plank, CHERRY), ceiling: LIME, trim: WHITE, door: Some(WHITE), wood: c(Oak, AMBERWOOD), pale: c(Gloss, CREAM), cloth: c(Check, WINE), second: c(Check, NAVY), drape: r(DrapeB), rug: c(Kilim, NAVY), front: c(Gloss, SAGE), top: c(Oak, AMBERWOOD), metal: DARK },
        Set { walls: [r(LogIn), r(LogIn), r(Lining), r(LogIn)], bath: r(Lining), panel: None, accent: None, floor: c(Plank, AMBERWOOD), wet: c(Plank, AMBERWOOD), ceiling: LIME, trim: HONEY, door: None, wood: c(Oak, AMBERWOOD), pale: c(Oak, WALNUT), cloth: c(Check, SAGE), second: c(Weave, RUST), drape: c(Check, WINE), rug: c(Kilim, RUST), front: r(WoodD), top: c(Oak, WALNUT), metal: BLACK },
        Set { walls: [c(Rolled, ICE), c(Leafy, SAGE), c(Rolled, IVORY), c(Rolled, ICE)], bath: c(Gloss, ICE), panel: Some(c(Gloss, WHITE)), accent: None, floor: c(Plank, SLATE), wet: r(Tile), ceiling: LIME, trim: WHITE, door: Some(SNOW), wood: c(Gloss, SNOW), pale: c(Oak, OAK), cloth: c(Check, SLATE), second: c(Weave, SAND), drape: r(DrapeB), rug: c(Kilim, SLATE), front: c(Gloss, ICE), top: c(Oak, OAK), metal: BRASS },
        Set { walls: [c(Stripe, SAND), r(PaperF), r(PaperB), r(Lining)], bath: r(DadoG), panel: Some(r(Lining)), accent: None, floor: c(Plank, WALNUT), wet: r(Tile), ceiling: LIME, trim: HONEY, door: Some(CREAM), wood: c(Oak, WALNUT), pale: c(Gloss, SAGE), cloth: c(Check, RUST), second: c(Check, OCHRE), drape: c(Weave, SAND), rug: c(Kilim, GREEN), front: c(Gloss, CREAM), top: c(Oak, WALNUT), metal: BLACK },
    ],
    // Девяностые.
    [
        Set { walls: [c(Rolled, PEACH), c(Stripe, IVORY), c(Rolled, IVORY), c(Rolled, SAND)], bath: r(TileB), panel: None, accent: None, floor: c(Plank, AMBERWOOD), wet: c(Mosaic, SAND), ceiling: LIME, trim: WHITE, door: Some(SNOW), wood: c(Oak, CHERRY), pale: c(Gloss, BLACK), cloth: c(Hide, BLACK), second: c(Hide, BLACK), drape: c(Weave, IVORY), rug: c(Kilim, SAND), front: c(Oak, CHERRY), top: c(Marble, SAND), metal: CHROME },
        Set { walls: [c(Rolled, IVORY), c(Rolled, ROSE), r(TileW), c(Stripe, SAND)], bath: c(Marble, PEACH), panel: None, accent: Some(c(Leafy, OCHRE)), floor: c(Plank, OAK), wet: c(Mosaic, ROSE), ceiling: LIME, trim: WHITE, door: Some(HONEY), wood: c(Oak, AMBERWOOD), pale: c(Gloss, WHITE), cloth: c(Hide, WINE), second: c(Hide, IVORY), drape: c(Weave, ROSE), rug: c(Kilim, PLUM), front: c(Gloss, NAVY), top: c(Marble, GREY), metal: CHROME },
        Set { walls: [c(Stripe, ICE), c(Rolled, ICE), c(Rolled, IVORY), c(Rolled, ICE)], bath: c(Metro, SKY), panel: None, accent: None, floor: c(Plank, AMBERWOOD), wet: c(Mosaic, SLATE), ceiling: LIME, trim: WHITE, door: Some(WHITE), wood: c(Gloss, BLACK), pale: c(Gloss, GREY), cloth: c(Hide, IVORY), second: c(Velvet, NAVY), drape: c(Velvet, NAVY), rug: c(Kilim, NAVY), front: c(Gloss, WHITE), top: c(Marble, COAL), metal: CHROME },
        Set { walls: [c(Rolled, SAND), c(Damask, PEACH), c(Rolled, PEACH), c(Damask, SAND)], bath: r(TileW), panel: None, accent: None, floor: c(Plank, WALNUT), wet: r(Tile), ceiling: LIME, trim: HONEY, door: Some(AMBERWOOD), wood: c(Oak, AMBERWOOD), pale: c(Oak, CHERRY), cloth: c(Velvet, RUST), second: c(Hide, COGNAC), drape: c(Damask, OCHRE), rug: c(Kilim, WINE), front: c(Oak, AMBERWOOD), top: r(Granite), metal: BRASS },
    ],
    // Светлая.
    [
        Set { walls: [c(Rolled, SNOW), c(Rolled, SAGE), c(Rolled, SNOW), c(Rolled, SNOW)], bath: c(Metro, SNOW), panel: None, accent: Some(c(Leafy, SAGE)), floor: c(Plank, OAK), wet: c(Mosaic, SLATE), ceiling: LIME, trim: WHITE, door: Some(SNOW), wood: c(Oak, OAK), pale: c(Gloss, SNOW), cloth: c(Weave, GREY), second: c(Weave, OCHRE), drape: c(Weave, IVORY), rug: c(Kilim, GREY), front: c(Gloss, SNOW), top: c(Oak, OAK), metal: BLACK },
        Set { walls: [c(Rolled, ICE), c(Rolled, SNOW), c(Rolled, SNOW), c(Rolled, ICE)], bath: c(Metro, SNOW), panel: None, accent: Some(c(Rolled, SLATE)), floor: c(Plank, ASH), wet: c(Mosaic, NAVY), ceiling: LIME, trim: WHITE, door: Some(SNOW), wood: c(Gloss, SNOW), pale: c(Oak, OAK), cloth: c(Weave, SLATE), second: c(Weave, IVORY), drape: c(Weave, SNOW), rug: c(Kilim, SLATE), front: c(Gloss, SLATE), top: c(Oak, OAK), metal: BLACK },
        Set { walls: [c(Rolled, LINEN), c(Rolled, LILAC), c(Rolled, SNOW), c(Rolled, LINEN)], bath: c(Metro, SAGE), panel: None, accent: None, floor: c(Herring, OAK), wet: c(Mosaic, SAGE), ceiling: LIME, trim: SNOW, door: Some(SNOW), wood: c(Oak, ASH), pale: c(Gloss, SNOW), cloth: c(Weave, SAGE), second: c(Weave, ROSE), drape: c(Weave, LINEN), rug: c(Kilim, SAGE), front: c(Oak, OAK), top: c(Marble, SNOW), metal: BRASS },
        Set { walls: [c(Rolled, SNOW), c(Stripe, ICE), c(Metro, SNOW), c(Rolled, SNOW)], bath: c(Metro, ICE), panel: None, accent: Some(c(Rolled, OCHRE)), floor: c(Plank, SNOW), wet: c(Mosaic, COAL), ceiling: LIME, trim: WHITE, door: Some(ICE), wood: c(Oak, OAK), pale: c(Gloss, ICE), cloth: c(Weave, IVORY), second: c(Weave, RUST), drape: c(Weave, OCHRE), rug: c(Kilim, RUST), front: c(Gloss, SAGE), top: c(Oak, AMBERWOOD), metal: BLACK },
    ],
    // Кирпич и металл.
    [
        Set { walls: [r(Brick), c(Rolled, COAL), r(Brick), c(Rolled, LINEN)], bath: c(Metro, COAL), panel: None, accent: None, floor: c(Plank, WALNUT), wet: r(Concrete), ceiling: r(Concrete), trim: BLACK, door: Some(COAL), wood: c(Oak, WALNUT), pale: c(Gloss, BLACK), cloth: c(Hide, COGNAC), second: c(Weave, COAL), drape: c(Weave, COAL), rug: c(Kilim, RUST), front: c(Gloss, COAL), top: c(Oak, WALNUT), metal: BLACK },
        Set { walls: [r(BrickW), r(BrickW), c(Metro, SNOW), r(BrickW)], bath: c(Metro, SNOW), panel: None, accent: Some(c(Rolled, PETROL)), floor: c(Plank, ASH), wet: c(Mosaic, COAL), ceiling: r(Concrete), trim: BLACK, door: Some(BLACK), wood: c(Oak, WENGE), pale: c(Oak, ASH), cloth: c(Hide, COAL), second: c(Hide, COGNAC), drape: c(Weave, SLATE), rug: c(Kilim, COAL), front: c(Oak, WENGE), top: r(Concrete), metal: BLACK },
        Set { walls: [r(Concrete), r(Brick), r(Concrete), r(Concrete)], bath: c(Metro, EMERALD), panel: None, accent: Some(r(Brick)), floor: c(Herring, WALNUT), wet: r(Concrete), ceiling: LIME, trim: COAL, door: Some(WALNUT), wood: c(Oak, AMBERWOOD), pale: c(Gloss, COAL), cloth: c(Hide, RUST), second: c(Velvet, EMERALD), drape: c(Weave, LINEN), rug: c(Kilim, EMERALD), front: c(Gloss, EMERALD), top: c(Oak, AMBERWOOD), metal: BRASS },
        Set { walls: [c(Rolled, COAL), c(Rolled, SLATE), r(BrickW), r(Brick)], bath: r(Concrete), panel: None, accent: Some(r(BrickW)), floor: c(Plank, WENGE), wet: c(Mosaic, ASH), ceiling: r(Concrete), trim: BLACK, door: Some(WENGE), wood: c(Oak, OAK), pale: c(Gloss, BLACK), cloth: c(Weave, COAL), second: c(Hide, COGNAC), drape: c(Weave, RUST), rug: c(Kilim, OCHRE), front: c(Oak, OAK), top: r(Concrete), metal: BLACK },
    ],
    // Богатая старая.
    [
        Set { walls: [c(Damask, EMERALD), c(Damask, IVORY), c(Rolled, IVORY), c(Damask, EMERALD)], bath: c(Marble, IVORY), panel: Some(c(Oak, CHERRY)), accent: None, floor: c(Herring, AMBERWOOD), wet: c(Mosaic, COAL), ceiling: LIME, trim: CHERRY, door: Some(CHERRY), wood: c(Oak, CHERRY), pale: c(Oak, WALNUT), cloth: c(Velvet, WINE), second: c(Velvet, OCHRE), drape: c(Velvet, WINE), rug: r(Rug), front: c(Oak, CHERRY), top: c(Marble, IVORY), metal: BRASS },
        Set { walls: [c(Damask, IVORY), c(Stripe, ICE), c(Rolled, ICE), c(Stripe, IVORY)], bath: c(Marble, SNOW), panel: Some(c(Gloss, IVORY)), accent: None, floor: c(Herring, OAK), wet: c(Mosaic, SAND), ceiling: LIME, trim: IVORY, door: Some(IVORY), wood: c(Gloss, IVORY), pale: c(Oak, OAK), cloth: c(Velvet, PETROL), second: c(Damask, OCHRE), drape: c(Velvet, PETROL), rug: c(Kilim, PETROL), front: c(Gloss, IVORY), top: c(Marble, SNOW), metal: BRASS },
        Set { walls: [c(Damask, PLUM), c(Damask, ROSE), c(Rolled, IVORY), c(Rolled, PLUM)], bath: c(Marble, ROSE), panel: Some(c(Oak, WALNUT)), accent: None, floor: c(Herring, WALNUT), wet: c(Marble, IVORY), ceiling: LIME, trim: WALNUT, door: Some(WALNUT), wood: c(Oak, WALNUT), pale: c(Oak, CHERRY), cloth: c(Velvet, OCHRE), second: c(Velvet, PLUM), drape: c(Damask, OCHRE), rug: r(Rug), front: c(Oak, WALNUT), top: c(Marble, EMERALD), metal: BRASS },
        Set { walls: [c(Stripe, PETROL), c(Damask, SAGE), c(Rolled, SAGE), c(Damask, PETROL)], bath: c(Metro, IVORY), panel: Some(c(Gloss, SNOW)), accent: None, floor: c(Herring, CHERRY), wet: c(Mosaic, PETROL), ceiling: LIME, trim: SNOW, door: Some(SNOW), wood: c(Oak, WENGE), pale: c(Gloss, SNOW), cloth: c(Velvet, EMERALD), second: c(Velvet, IVORY), drape: c(Velvet, EMERALD), rug: c(Kilim, WINE), front: c(Gloss, PETROL), top: c(Marble, SNOW), metal: BRASS },
    ],
    // Богатая новая.
    [
        Set { walls: [c(Rolled, LINEN), c(Rolled, SLATE), c(Rolled, LINEN), c(Rolled, LINEN)], bath: c(Marble, COAL), panel: None, accent: Some(c(Oak, WALNUT)), floor: c(Marble, IVORY), wet: c(Marble, IVORY), ceiling: LIME, trim: SNOW, door: Some(WENGE), wood: c(Oak, WENGE), pale: c(Gloss, SNOW), cloth: c(Weave, IVORY), second: c(Velvet, COAL), drape: c(Weave, SNOW), rug: c(Kilim, LINEN), front: c(Gloss, SNOW), top: c(Marble, COAL), metal: BLACK },
        Set { walls: [c(Rolled, COAL), c(Rolled, COAL), c(Rolled, SLATE), c(Rolled, COAL)], bath: c(Marble, SLATE), panel: None, accent: Some(c(Marble, IVORY)), floor: c(Plank, ASH), wet: r(Concrete), ceiling: LIME, trim: BLACK, door: Some(COAL), wood: c(Gloss, COAL), pale: c(Oak, OAK), cloth: c(Velvet, SLATE), second: c(Velvet, OCHRE), drape: c(Weave, GREY), rug: c(Kilim, GREY), front: c(Gloss, COAL), top: c(Marble, SNOW), metal: BRASS },
        Set { walls: [c(Rolled, SNOW), c(Rolled, LINEN), c(Rolled, SNOW), c(Rolled, SNOW)], bath: c(Marble, SNOW), panel: None, accent: Some(c(Rolled, EMERALD)), floor: c(Herring, OAK), wet: c(Marble, SNOW), ceiling: LIME, trim: SNOW, door: Some(SNOW), wood: c(Oak, WALNUT), pale: c(Gloss, SNOW), cloth: c(Velvet, EMERALD), second: c(Weave, IVORY), drape: c(Weave, IVORY), rug: c(Kilim, IVORY), front: c(Oak, WALNUT), top: c(Marble, SNOW), metal: BRASS },
        Set { walls: [c(Rolled, GREY), c(Rolled, ROSE), c(Rolled, GREY), c(Rolled, GREY)], bath: c(Metro, GREY), panel: None, accent: Some(c(Oak, WENGE)), floor: c(Plank, WENGE), wet: c(Marble, COAL), ceiling: LIME, trim: WHITE, door: Some(GREY), wood: c(Gloss, SNOW), pale: c(Oak, WENGE), cloth: c(Weave, COAL), second: c(Velvet, PLUM), drape: c(Weave, COAL), rug: c(Kilim, COAL), front: c(Oak, WENGE), top: c(Marble, COAL), metal: CHROME },
    ],
];

/// Чья комната: стиль и число квартиры, по которому подобраны её цвета.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Default)]
pub struct Owner {
    pub look: Look,
    pub key: u32,
}
impl Owner {
    pub fn set(self) -> &'static Set {
        &SETS[self.look as usize][(self.key >> 4) as usize & 3]
    }
}

/// Кусок комнаты: прямоугольник свободных клеток, пол и хозяин. Комната углом или с мебелью посередине режется на несколько.
#[derive(Clone, Copy, Debug)]
pub struct Den {
    pub r: Rect,
    /// Прямоугольник вокруг всей комнаты.
    #[cfg(test)]
    pub hall: Rect,
    pub y: i32,
    pub owner: Owner,
}
impl Den {
    pub fn has(&self, c: Cell) -> bool {
        self.y == c[1] && self.r.has(c[0], c[2])
    }
}

/// Все комнаты жилья.
#[derive(Default, Debug)]
pub struct Tastes(Vec<Den>);

/// Сколько из ста квартир какого стиля: строки — кто жил, столбцы по порядку `LOOKS`.
fn odds(theme: Theme, rich: u8, country: bool) -> [u32; 8] {
    match (theme, rich) {
        (Theme::Drunk, _) => [80, 12, 8, 0, 0, 0, 0, 0],
        (Theme::Rich, _) => [0, 0, 2, 14, 14, 18, 26, 26],
        (Theme::Doctor, _) => [0, 26, 4, 14, 22, 6, 22, 6],
        (Theme::Hunter, _) => [12, 20, 44, 6, 2, 14, 2, 0],
        (Theme::Hoarder, _) => [28, 56, 12, 2, 0, 0, 2, 0],
        (Theme::Master, _) => [18, 28, 22, 14, 4, 14, 0, 0],
        (_, 0) if country => [28, 26, 42, 4, 0, 0, 0, 0],
        (_, 0) => [40, 36, 12, 10, 2, 0, 0, 0],
        (_, 2) if country => [0, 8, 28, 16, 16, 8, 16, 8],
        (_, 2) => [0, 10, 2, 22, 22, 14, 16, 14],
        _ if country => [8, 28, 44, 10, 6, 2, 2, 0],
        _ => [9, 32, 8, 21, 17, 7, 4, 2],
    }
}
fn pick(odds: &[u32; 8], h: u32) -> Look {
    let mut n = h % odds.iter().sum::<u32>().max(1);
    for (look, k) in LOOKS.into_iter().zip(odds) {
        if n < *k {
            return look;
        }
        n -= k;
    }
    Look::Granny
}

impl Tastes {
    /// По нетронутому городу: та же партия могла в нём уже многое сломать.
    pub fn of(seed: u64, size: Size) -> Self {
        Self::new(&City::shared(seed, size))
    }
    pub fn new(city: &City) -> Self {
        let mut out = vec![];
        // Кто жил, записано у каждого ящика.
        let mut who: HashMap<Cell, Theme> = HashMap::new();
        city.boxes.iter().for_each(|(at, _, theme)| {
            who.insert(*at, *theme);
        });
        for p in city.places.iter().filter(|p| matches!(p.kind, Kind::Flat | Kind::Village)) {
            let rich = city.wealth((p.r.x0 + p.r.x1) / 2, (p.r.z0 + p.r.z1) / 2);
            house(city, p.r, p.floors, p.kind == Kind::Village, rich, &who, &mut out);
        }
        Tastes(out)
    }
    /// Комнаты, которые задевают место.
    pub fn near(&self, r: &Rect) -> Vec<Den> {
        self.0.iter().filter(|d| d.r.x0 <= r.x1 && d.r.x1 >= r.x0 && d.r.z0 <= r.z1 && d.r.z1 >= r.z0).copied().collect()
    }
    #[cfg(test)]
    pub fn all(&self) -> &[Den] {
        &self.0
    }
}
/// Хозяин комнаты, где лежит свободная клетка.
pub fn owner(dens: &[Den], c: Cell) -> Option<Owner> {
    dens.iter().find(|d| d.has(c)).map(|d| d.owner)
}
/// Разложить клетки комнаты на прямоугольники: ряды одинаковой ширины подряд срастаются.
fn lay(all: &[i32], w: i32, corner: [i32; 2], mut put: impl FnMut(Rect)) {
    let mut all = all.to_vec();
    all.sort_unstable();
    let mut open: Vec<Rect> = vec![];
    let mut i = 0;
    while i < all.len() {
        let mut j = i;
        while j + 1 < all.len() && all[j + 1] == all[j] + 1 && all[j + 1] % w != 0 {
            j += 1;
        }
        let (a, b, z) = (corner[0] + all[i] % w, corner[0] + all[j] % w, corner[1] + all[i] / w);
        match open.iter_mut().find(|r| r.x0 == a && r.x1 == b && r.z1 == z - 1) {
            Some(r) => r.z1 = z,
            None => open.push(Rect::new(a, z, b, z)),
        }
        i = j + 1;
    }
    open.into_iter().for_each(&mut put);
}

/// Квартиры одного дома. Комнаты соединены дверями и арками, а входная дверь квартиры их разделяет.
fn house(city: &City, r: Rect, floors: i32, country: bool, rich: u8, who: &HashMap<Cell, Theme>, out: &mut Vec<Den>) {
    let (w, d) = (r.w() + 4, r.d() + 4);
    let cell = |i: i32, y: i32| [r.x0 - 2 + i % w, y, r.z0 - 2 + i / w];
    let hash = |a: u32, s: u32| crate::decor::hash([a as i32, r.x0, r.z0], s);
    // Стили квартир этажом ниже: над ними делаем другие.
    let mut under: Vec<(Rect, Look)> = vec![];
    let whole = pick(&odds(Theme::Plain, rich, true), hash(1, 71));
    for f in -1..floors + 1 {
        let y = G + 1 + f * FLOOR;
        if y < 1 || y + 2 >= NY {
            continue;
        }
        // 0 — не комната, дальше номер комнаты.
        let free = |b: B| !b.door() && !crate::blocks::full(b) && b != B::Glass;
        let open = |p: Cell| {
            let [x, y, z] = p;
            free(city.w.get(p)) && free(city.w.get([x, y + 1, z])) && !crate::blocks::full(city.w.get([x, y + 2, z])) && city.w.get([x, y - 1, z]).floor()
        };
        let mut room = vec![0usize; (w * d) as usize];
        let mut list: Vec<(Rect, Vec<i32>)> = vec![];
        for i in 0..w * d {
            if room[i as usize] != 0 || !open(cell(i, y)) {
                continue;
            }
            let id = list.len() + 1;
            let mut all = vec![i];
            room[i as usize] = id;
            let mut k = 0;
            while k < all.len() {
                for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let (u, v) = (all[k] % w + dx, all[k] / w + dz);
                    let n = v * w + u;
                    if (0..w).contains(&u) && (0..d).contains(&v) && room[n as usize] == 0 && open(cell(n, y)) {
                        room[n as usize] = id;
                        all.push(n);
                    }
                }
                k += 1;
            }
            let at = |k: i32| cell(k, y);
            let b = all.iter().map(|&k| at(k)).fold(Rect::new(i32::MAX, i32::MAX, i32::MIN, i32::MIN), |b, p| Rect::new(b.x0.min(p[0]), b.z0.min(p[2]), b.x1.max(p[0]), b.z1.max(p[2])));
            list.push((b, all));
        }
        // Комнаты по обе стороны внутренней двери или арки — одна квартира.
        let mut group: Vec<usize> = (0..=list.len()).collect();
        fn root(g: &[usize], mut i: usize) -> usize {
            while g[i] != i {
                i = g[i];
            }
            i
        }
        for i in 0..w * d {
            let p = cell(i, y);
            let b = city.w.get(p);
            if room[i as usize] != 0 || !(b.door() || b == B::Air) || city.flats.contains_key(&p) || !city.w.get([p[0], y - 1, p[2]]).floor() && !b.door() {
                continue;
            }
            let near: Vec<usize> = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().filter_map(|(dx, dz)| {
                let (u, v) = (i % w + dx, i / w + dz);
                ((0..w).contains(&u) && (0..d).contains(&v)).then(|| room[(v * w + u) as usize]).filter(|n| *n != 0)
            }).collect();
            for n in near.windows(2) {
                let (a, b) = (root(&group, n[0]), root(&group, n[1]));
                group[a.max(b)] = a.min(b);
            }
        }
        let mut flats: Vec<(usize, Rect, Look)> = vec![];
        let add = |_hall: &Rect, all: &[i32], owner: Owner, out: &mut Vec<Den>| {
            lay(all, w, [r.x0 - 2, r.z0 - 2], |r| out.push(Den { r, #[cfg(test)] hall: *_hall, y, owner }));
        };
        for (n, (b, all)) in list.iter().enumerate() {
            let id = root(&group, n + 1);
            if country {
                add(b, all, Owner { look: whole, key: hash(1, 72) }, out);
                continue;
            }
            let known = flats.iter().find(|f| f.0 == id).map(|f| f.2);
            let key = hash(id as u32 * 64 + (f + 1) as u32, 73);
            let look = known.unwrap_or_else(|| {
                let mine: Vec<&(Rect, Vec<i32>)> = list.iter().enumerate().filter(|(m, _)| root(&group, m + 1) == id).map(|(_, l)| l).collect();
                let theme = mine.iter().flat_map(|l| &l.1).find_map(|&k| who.get(&cell(k, y))).copied().unwrap_or(Theme::Plain);
                let hull = mine.iter().fold(*b, |a, l| Rect::new(a.x0.min(l.0.x0), a.z0.min(l.0.z0), a.x1.max(l.0.x1), a.z1.max(l.0.z1)));
                let table = odds(theme, rich, false);
                // Соседи по площадке и снизу живут иначе, если для хозяев это не единственный вероятный стиль.
                let same = |l: Look| flats.iter().rev().take(3).any(|f| f.2 == l) || under.iter().any(|u| u.1 == l && u.0.x0 <= hull.x1 && u.0.x1 >= hull.x0 && u.0.z0 <= hull.z1 && u.0.z1 >= hull.z0);
                let look = (0..5).map(|k| pick(&table, crate::decor::hash([key as i32, k, 0], 74))).find(|l| !same(*l)).unwrap_or(pick(&table, key));
                flats.push((id, hull, look));
                look
            });
            // Подъезды и площадки тоже попадают сюда, но их отделку выбирает `decor` по лестнице, а не по хозяину.
            add(b, all, Owner { look, key }, out);
        }
        under = flats.into_iter().map(|f| (f.1, f.2)).collect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Стили есть все, бедные и богатые кварталы отличаются, соседи по этажу редко одинаковы.
    #[test]
    fn flats_differ() {
        let city = City::new(5);
        let t = std::time::Instant::now();
        let all = Tastes::new(&city);
        println!("комнат {}, {:?}", all.all().len(), t.elapsed());
        let mut n: HashMap<(u8, Look), std::collections::HashSet<u32>> = HashMap::new();
        for d in all.all() {
            n.entry((city.wealth(d.r.x0, d.r.z0), d.owner.look)).or_default().insert(d.owner.key);
        }
        let mut n: Vec<_> = n.into_iter().map(|(k, v)| (k, v.len())).collect();
        n.sort();
        println!("{n:?}");
        for l in LOOKS {
            assert!(n.iter().filter(|x| x.0.1 == l).map(|x| x.1).sum::<usize>() > 5, "{l:?}");
        }
        let share = |rich: u8, l: &[Look]| n.iter().filter(|x| x.0.0 == rich && l.contains(&x.0.1)).map(|x| x.1).sum::<usize>() as f32 / n.iter().filter(|x| x.0.0 == rich).map(|x| x.1).sum::<usize>() as f32;
        assert!(share(0, &[Look::Shabby]) > 3.0 * share(2, &[Look::Shabby]));
        assert!(share(2, &[Look::Classic, Look::Sleek, Look::Loft]) > 0.3 && share(0, &[Look::Classic, Look::Sleek, Look::Loft]) < 0.08);
    }

    /// SPOTS=сид — откуда снимать квартиры: место глаз у каждой комнаты. FIND=Classic,2 — только такой стиль и достаток.
    #[test]
    fn spots() {
        let Ok(seed) = std::env::var("SPOTS") else { return };
        let city = City::new(seed.parse().expect("SPOTS — сид"));
        let find = std::env::var("FIND").unwrap_or_default();
        let all = Tastes::new(&city);
        let mut seen = std::collections::HashSet::new();
        for d in all.all() {
            let h = d.hall;
            if !seen.insert((h.x0, h.z0, h.x1, h.z1, d.y, d.owner.key)) {
                continue;
            }
            let rich = city.wealth(h.x0, h.z0);
            let near = all.near(&h);
            let mine = |p: Cell| owner(&near, p) == Some(d.owner);
            // Вещь стоит в этой комнате, если рядом её свободная клетка.
            let has = |b: B| (h.x0..=h.x1).flat_map(|x| (h.z0..=h.z1).map(move |z| [x, d.y, z])).filter(|p| city.w.get(*p) == b && crate::blocks::TURNS.iter().any(|t| mine(crate::blocks::add(*p, *t)))).count();
            let room = if has(B::Bath) > 0 { "ванная" } else if has(B::Stove) > 0 { "кухня" } else if has(B::Bed) > 0 { "спальня" } else if has(B::Sofa) > 0 { "гостиная" } else { continue };
            if !find.is_empty() && !find.split(';').any(|f| f == format!("{:?},{rich}", d.owner.look)) {
                continue;
            }
            // Глаза в свободном углу, взгляд в противоположный.
            let mid = [(h.x0 + h.x1 + 1) as f32 * 0.5, (h.z0 + h.z1 + 1) as f32 * 0.5];
            let clear = |x: i32, z: i32| mine([x, d.y, z]) && city.w.get([x, d.y + 1, z]) == B::Air;
            let spot = [(h.x0, h.z0), (h.x1, h.z0), (h.x0, h.z1), (h.x1, h.z1)].into_iter().find(|p| clear(p.0, p.1));
            let Some((x, z)) = spot else { continue };
            let (ex, ez) = (x as f32 + if (x as f32) < mid[0] { 0.3 } else { 0.7 }, z as f32 + if (z as f32) < mid[1] { 0.3 } else { 0.7 });
            let (dx, dz) = (mid[0] - ex, mid[1] - ez);
            println!("SPOT {:?} {rich} {:08x} {room} {}x{} {ex:.1},{},{ez:.1} {dx:.2} {dz:.2}", d.owner.look, d.owner.key, h.w(), h.d(), d.y);
        }
    }
}
