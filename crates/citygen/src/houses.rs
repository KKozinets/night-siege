//! Из чего дома складываются: отделка, окна, балконы, магазины, подвалы; избушки, школы, залы и сараи.
//!
//! Дом описывает `Look`: из чего стены, какой рисунок окон, что с поясами, балконами и крышей. Многоэтажный дом собирает
//! `section`, частный — `villa`, крыши кладёт `roofs`. Подъезды одного длинного дома строятся с одним `Look`.
use crate::city::*;
use crate::rooms::*;
use world::*;

/// Рисунок окон: какие столбцы фасада застеклены.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub(crate) enum Panes {
    /// Парами.
    Pair,
    /// Широкие, в три блока.
    Wide,
    /// Узкие, через простенок.
    Narrow,
    /// Почти сплошные.
    Grid,
    /// Одиночные.
    Small,
    /// Широкое и узкое по очереди.
    Mixed,
}
impl Panes {
    pub fn at(self, k: i32, len: i32) -> bool {
        k > 0 && k < len - 1 && match self {
            Panes::Pair => matches!(k % 4, 1 | 2),
            Panes::Wide => matches!(k % 5, 1..=3),
            Panes::Narrow => k % 2 == 1,
            Panes::Grid => k % 3 != 0,
            Panes::Small => k % 4 == 2,
            Panes::Mixed => matches!(k % 6, 1 | 2 | 4),
        }
    }
}

/// Отделка поверх стены.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub(crate) enum Skin {
    Plain,
    /// Пояс по каждому перекрытию.
    Belts,
    /// Пояс через два этажа.
    WideBelts,
    /// Вертикальные полосы в простенках.
    Strips,
    /// Вставки под окнами.
    Aprons,
    /// Другой цвет у верхнего этажа.
    Crown,
    /// Углы.
    Corners,
    /// Этажи через один.
    Zebra,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub(crate) enum Top {
    Flat,
    /// Плоская с карнизом.
    Cornice,
    Gable,
    Hip,
    /// Мансарда: скат ломаный, круто снизу, полого сверху.
    Mansard,
    /// Щипцом к улице: конёк идёт вглубь.
    Across,
    /// Односкатная, ниже к улице.
    Shed,
}

/// Балконы: где они и какие.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub(crate) enum Balcony {
    None,
    /// Во всю ширину квартиры.
    Long,
    /// В три блока.
    Short,
    /// Через этаж.
    Stagger,
    /// Застеклённые вперемежку с открытыми.
    Glazed,
}

/// Облик дома.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub(crate) struct Look {
    pub wall: B,
    /// Первый этаж.
    pub base: B,
    pub trim: B,
    pub panes: Panes,
    pub skin: Skin,
    pub top: Top,
    pub tiles: B,
    pub balcony: Balcony,
    /// Балконы со двора, а не на улицу.
    pub back: bool,
    /// Эркеры со второго этажа до крыши.
    pub oriel: bool,
    /// Пологая крыша: блок вверх на два вбок.
    pub soft: bool,
}

/// Столбец стены: окна, простенок между ними или глухая стена, где окон нет совсем.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Bay {
    Pane,
    Pier,
    Blind,
}

/// Торец подъезда. Когда квартал застроен целиком, в торцах, к которым никто не примкнул, прорезают окна.
#[derive(Clone, Copy)]
pub(crate) struct Side {
    pub p: Pen,
    /// Столбец стены, шаг наружу, глубина дома.
    pub u: i32,
    pub out: i32,
    pub d: i32,
    pub floors: i32,
    pub look: Look,
}

/// Чей это облик: у каждого времени свои материалы и приёмы.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Era {
    /// Доходный дом в центре.
    Rent,
    /// Сталинский дом с карнизом.
    Stalin,
    Old,
    /// Деревянный барак.
    Barrack,
    /// Пятиэтажка.
    Khrush,
    Panel,
    /// Кирпичная или облицованная башня.
    Tower,
    /// Коттедж.
    Manor,
}

/// Стена, первый этаж, отделка: сочетания, которые бывают на самом деле. rich — достаток квартала. В бедном отделку
/// не обновляли: голая панель, силикатный кирпич, доска. В богатом цоколь из гранита и свежая штукатурка.
fn paints(era: Era, rich: u8) -> &'static [(B, B, B)] {
    match (era, rich) {
        (Era::Rent, 0) => &[(B::Brick, B::Concrete, B::BrickY), (B::Brick, B::Brick, B::Concrete), (B::BrickY, B::Concrete, B::Brick), (B::StuccoR, B::Concrete, B::Brick), (B::Stucco, B::Brick, B::Brick), (B::StuccoG, B::Brick, B::Concrete), (B::BrickW, B::Concrete, B::Brick)],
        (Era::Rent, 2) => &[(B::StuccoY, B::Granite, B::BrickW), (B::Stucco, B::Granite, B::BrickW), (B::StuccoB, B::Granite, B::BrickW), (B::Clinker, B::Granite, B::BrickY), (B::BrickY, B::Granite, B::Stucco), (B::StuccoG, B::Granite, B::BrickW), (B::BrickW, B::Granite, B::StuccoY), (B::StuccoR, B::Granite, B::BrickW)],
        (Era::Rent, _) => &[(B::BrickY, B::Concrete, B::Stucco), (B::Stucco, B::StuccoR, B::BrickW), (B::StuccoB, B::Concrete, B::BrickW), (B::StuccoR, B::Concrete, B::Stucco), (B::StuccoG, B::Concrete, B::BrickW), (B::Brick, B::Concrete, B::BrickW), (B::Brick, B::Brick, B::BrickY), (B::StuccoY, B::Granite, B::BrickW), (B::StuccoY, B::Concrete, B::Stucco), (B::Clinker, B::Granite, B::BrickY)],
        (Era::Stalin, 0) => &[(B::BrickY, B::Concrete, B::Brick), (B::Stucco, B::Concrete, B::Concrete), (B::StuccoR, B::Concrete, B::Brick)],
        (Era::Stalin, 2) => &[(B::StuccoY, B::Granite, B::BrickW), (B::Stucco, B::Granite, B::BrickW), (B::BrickY, B::Granite, B::BrickW), (B::StuccoR, B::Granite, B::Stucco)],
        (Era::Stalin, _) => &[(B::StuccoY, B::Granite, B::BrickW), (B::Stucco, B::Concrete, B::BrickW), (B::BrickY, B::Concrete, B::BrickW), (B::StuccoR, B::Concrete, B::Stucco), (B::BrickY, B::StuccoR, B::Stucco)],
        (Era::Old, 0) => &[(B::Brick, B::Brick, B::Concrete), (B::Brick, B::Concrete, B::Brick), (B::Stucco, B::Brick, B::Brick), (B::StuccoG, B::Concrete, B::Concrete), (B::StuccoR, B::Brick, B::Brick), (B::Wood, B::Brick, B::WoodD), (B::WoodD, B::Brick, B::Wood), (B::BrickW, B::Concrete, B::Brick)],
        (Era::Old, 2) => &[(B::StuccoY, B::Granite, B::BrickW), (B::StuccoB, B::Granite, B::BrickW), (B::Clinker, B::Granite, B::BrickY), (B::BrickW, B::Clinker, B::Clinker), (B::StuccoG, B::Granite, B::BrickW), (B::Stucco, B::Clinker, B::Clinker), (B::BrickY, B::Granite, B::BrickW)],
        (Era::Old, _) => &[(B::Brick, B::Brick, B::BrickW), (B::BrickY, B::Brick, B::Brick), (B::Stucco, B::Brick, B::BrickW), (B::StuccoB, B::Brick, B::BrickW), (B::StuccoG, B::Stucco, B::Stucco), (B::StuccoR, B::Brick, B::Stucco), (B::Wood, B::Brick, B::WoodD), (B::StuccoY, B::Brick, B::BrickW), (B::Clinker, B::Clinker, B::BrickY)],
        (Era::Barrack, 0) => &[(B::Wood, B::Wood, B::WoodD), (B::WoodD, B::WoodD, B::WoodD), (B::WoodD, B::WoodD, B::Wood), (B::Stucco, B::Stucco, B::WoodD), (B::StuccoG, B::StuccoG, B::WoodD)],
        (Era::Barrack, _) => &[(B::Wood, B::Wood, B::WoodD), (B::WoodD, B::WoodD, B::Wood), (B::Stucco, B::Stucco, B::WoodD), (B::StuccoG, B::StuccoG, B::WoodD), (B::Siding, B::Brick, B::WoodD), (B::StuccoY, B::StuccoY, B::WoodD)],
        (Era::Khrush, 0) => &[(B::BrickW, B::Concrete, B::Concrete), (B::Panel, B::Concrete, B::Concrete), (B::Brick, B::Concrete, B::Concrete), (B::PanelT, B::Concrete, B::Concrete), (B::Panel, B::Panel, B::PanelB)],
        (Era::Khrush, 2) => &[(B::BrickW, B::Granite, B::StuccoB), (B::StuccoY, B::Granite, B::BrickW), (B::Stucco, B::Clinker, B::BrickW), (B::StuccoG, B::Granite, B::BrickW), (B::BrickW, B::Clinker, B::Clinker)],
        (Era::Khrush, _) => &[(B::BrickW, B::BrickW, B::Brick), (B::Brick, B::Brick, B::BrickW), (B::Panel, B::Concrete, B::PanelB), (B::BrickW, B::Concrete, B::StuccoB), (B::PanelT, B::Concrete, B::Panel)],
        (Era::Panel, 0) => &[(B::Panel, B::Concrete, B::Concrete), (B::PanelB, B::Concrete, B::Concrete), (B::PanelT, B::Concrete, B::Concrete), (B::Panel, B::Concrete, B::PanelB), (B::Panel, B::Panel, B::Concrete), (B::PanelT, B::Concrete, B::Panel)],
        (Era::Panel, 2) => &[(B::StuccoY, B::Granite, B::BrickW), (B::BrickW, B::Clinker, B::StuccoY), (B::StuccoB, B::Granite, B::BrickW), (B::PanelT, B::Granite, B::BrickW), (B::Stucco, B::Clinker, B::Clinker), (B::BrickY, B::Granite, B::Clinker), (B::BrickW, B::Granite, B::StuccoG)],
        (Era::Panel, _) => &[(B::Panel, B::Concrete, B::PanelB), (B::PanelB, B::Concrete, B::Panel), (B::PanelT, B::Concrete, B::BrickW), (B::Panel, B::Panel, B::StuccoR), (B::Panel, B::PanelT, B::StuccoB), (B::PanelT, B::PanelT, B::StuccoR), (B::Panel, B::Concrete, B::StuccoG), (B::PanelB, B::Panel, B::StuccoY), (B::Panel, B::Concrete, B::Clinker)],
        (Era::Tower, 0) => &[(B::Panel, B::Concrete, B::PanelB), (B::BrickW, B::Concrete, B::Brick), (B::PanelT, B::Concrete, B::Concrete), (B::Brick, B::Concrete, B::Concrete), (B::PanelB, B::Concrete, B::Panel)],
        (Era::Tower, 2) => &[(B::Clinker, B::Granite, B::Stucco), (B::BrickW, B::Granite, B::Clinker), (B::StuccoY, B::Clinker, B::Clinker), (B::BrickY, B::Granite, B::BrickW), (B::Stucco, B::Granite, B::Clinker), (B::BrickW, B::Clinker, B::StuccoB)],
        (Era::Tower, _) => &[(B::BrickY, B::Concrete, B::Brick), (B::Brick, B::Concrete, B::BrickY), (B::BrickW, B::Concrete, B::StuccoB), (B::PanelT, B::Concrete, B::StuccoR), (B::Panel, B::PanelT, B::StuccoB), (B::BrickW, B::Brick, B::Brick), (B::Clinker, B::Granite, B::Stucco), (B::StuccoY, B::Clinker, B::Clinker)],
        (Era::Manor, 0) => &[(B::BrickW, B::Brick, B::Concrete), (B::Stucco, B::Concrete, B::WoodD), (B::Siding, B::Concrete, B::WoodD), (B::StuccoG, B::Brick, B::WoodD), (B::Brick, B::Brick, B::Concrete)],
        (Era::Manor, 2) => &[(B::Clinker, B::Granite, B::BrickW), (B::BrickY, B::Granite, B::BrickW), (B::StuccoY, B::Granite, B::BrickW), (B::Stucco, B::Granite, B::Clinker), (B::BrickW, B::Clinker, B::Clinker), (B::Brick, B::Granite, B::BrickW), (B::StuccoB, B::Granite, B::BrickW)],
        (Era::Manor, _) => &[(B::Siding, B::Brick, B::BrickW), (B::Clinker, B::Granite, B::BrickW), (B::StuccoY, B::Brick, B::WoodD), (B::Brick, B::Brick, B::BrickW), (B::BrickY, B::Concrete, B::Brick), (B::BrickW, B::Brick, B::Brick), (B::Stucco, B::Brick, B::WoodD), (B::StuccoR, B::Concrete, B::BrickW), (B::StuccoB, B::BrickW, B::BrickW)],
    }
}

impl Look {
    /// Облик в обычном квартале.
    pub fn new(r: &mut Rng, era: Era) -> Self {
        Self::of(r, era, 1)
    }
    /// Облик по достатку квартала: 0 бедный, 1 обычный, 2 богатый. Случайных чисел берёт поровну при любом достатке.
    pub fn of(r: &mut Rng, era: Era, rich: u8) -> Self {
        use {Balcony as Bc, Panes as P, Skin as S, Top as T};
        let (wall, base, trim) = r.pick(paints(era, rich));
        let panes = r.pick(match era {
            Era::Khrush | Era::Panel | Era::Tower if rich == 0 => &[P::Pair, P::Narrow, P::Mixed, P::Pair][..],
            Era::Rent => &[P::Pair, P::Narrow, P::Mixed, P::Wide],
            Era::Stalin => &[P::Pair, P::Mixed, P::Narrow],
            Era::Old => &[P::Pair, P::Small, P::Narrow, P::Mixed],
            Era::Barrack => &[P::Small, P::Pair, P::Mixed],
            Era::Khrush => &[P::Grid, P::Pair, P::Mixed],
            Era::Panel => &[P::Wide, P::Grid, P::Pair, P::Mixed],
            Era::Tower => &[P::Wide, P::Mixed, P::Narrow, P::Pair],
            Era::Manor => &[P::Wide, P::Mixed, P::Small, P::Pair],
        });
        let skin = r.pick(match era {
            _ if rich == 0 => &[S::Plain, S::Plain, S::Belts, S::Aprons][..],
            Era::Old | Era::Khrush if rich == 2 => &[S::Belts, S::Corners, S::Crown, S::WideBelts],
            Era::Manor if rich == 2 => &[S::Corners, S::Belts, S::Crown],
            Era::Rent => &[S::Belts, S::Strips, S::Corners, S::Crown, S::Aprons],
            Era::Stalin => &[S::WideBelts, S::Corners, S::Crown],
            Era::Old => &[S::Plain, S::Belts, S::Corners, S::Crown],
            Era::Barrack => &[S::Plain, S::Belts, S::Corners],
            Era::Khrush => &[S::Plain, S::Aprons, S::Strips, S::Belts],
            Era::Panel => &[S::Aprons, S::Strips, S::Belts, S::WideBelts, S::Zebra, S::Plain],
            Era::Tower => &[S::Strips, S::Belts, S::Crown, S::Corners, S::Aprons],
            Era::Manor => &[S::Plain, S::Corners, S::Belts, S::Crown],
        });
        let top = r.pick(match era {
            Era::Rent | Era::Old if rich == 0 => &[T::Gable, T::Flat, T::Gable, T::Hip][..],
            Era::Rent | Era::Old if rich == 2 => &[T::Cornice, T::Mansard, T::Hip, T::Mansard],
            Era::Rent => &[T::Cornice, T::Mansard, T::Hip, T::Flat, T::Gable],
            Era::Stalin => &[T::Cornice, T::Cornice, T::Hip],
            Era::Old => &[T::Gable, T::Hip, T::Flat, T::Cornice, T::Gable],
            Era::Barrack => &[T::Gable, T::Hip],
            Era::Khrush => &[T::Flat, T::Flat, T::Gable],
            Era::Panel | Era::Tower => &[T::Flat, T::Cornice],
            Era::Manor => &[T::Gable, T::Hip, T::Mansard, T::Cornice],
        });
        let balcony = r.pick(match era {
            Era::Khrush | Era::Panel | Era::Tower if rich == 0 => &[Bc::Glazed, Bc::Glazed, Bc::Short, Bc::Long][..],
            Era::Khrush | Era::Panel | Era::Tower if rich == 2 => &[Bc::Glazed, Bc::Long, Bc::Stagger],
            Era::Rent => &[Bc::Short, Bc::None, Bc::Stagger],
            Era::Stalin => &[Bc::Short, Bc::Stagger, Bc::None],
            Era::Old => &[Bc::None, Bc::Short, Bc::None],
            Era::Barrack => &[Bc::None],
            Era::Khrush => &[Bc::Short, Bc::Glazed, Bc::Long],
            Era::Panel => &[Bc::Long, Bc::Glazed, Bc::Stagger, Bc::Short],
            Era::Tower => &[Bc::Glazed, Bc::Long, Bc::Stagger],
            Era::Manor => &[Bc::None, Bc::Long, Bc::Short],
        });
        let oriel = r.chance(match era {
            Era::Rent => 0.45,
            Era::Stalin | Era::Tower => 0.3,
            Era::Panel => 0.12,
            _ => 0.0,
        } * [0.3, 1.0, 1.5][rich.min(2) as usize]);
        // Рваная жесть и шифер против черепицы.
        let tiles: &[B] = match rich {
            0 => &[B::Metal, B::Roof, B::Metal, B::Roof],
            2 => &[B::RoofR, B::Roof, B::RoofR],
            _ => &[B::RoofR, B::Roof, B::RoofR, B::Metal],
        };
        Look { wall, base, trim, panes, skin, top, tiles: r.pick(tiles), balcony, back: r.chance(0.5) || oriel, oriel, soft: r.chance(0.35) }
    }
    /// Под скатом есть чердак.
    pub fn pitched(&self) -> bool {
        !matches!(self.top, Top::Flat | Top::Cornice)
    }

    /// Стена в клетке фасада: k вдоль, f этаж, h высота над полом (-1 — перекрытие). side — что здесь за столбец.
    pub(crate) fn skin(&self, k: i32, len: i32, f: i32, h: i32, floors: i32, side: Bay) -> B {
        let pane = side == Bay::Pane;
        let trim = match self.skin {
            Skin::Plain => false,
            Skin::Belts => h == -1 && f > 0,
            Skin::WideBelts => h == -1 && f > 0 && f % 2 == 1 || h == 2 && f % 2 == 0 && f > 0,
            Skin::Strips => side == Bay::Pier && k > 0 && k < len - 1 && f > 0,
            Skin::Aprons => pane && h <= 0 && f > 0,
            Skin::Crown => f == floors - 1 && floors > 1 && h >= 0,
            Skin::Corners => (k <= 1 || k >= len - 2) && (k == 0 || k == len - 1 || (f * FLOOR + h).rem_euclid(4) < 2),
            Skin::Zebra => f % 2 == 1,
        };
        if trim { self.trim } else if f == 0 && floors > 1 { self.base } else { self.wall }
    }
}

impl City {
    pub(crate) fn door(&mut self, p: Pen, u: i32, y: i32, v: i32) {
        self.put(p, u, y, v, B::Door);
        self.put(p, u, y + 1, v, B::Door);
    }
    pub(crate) fn entry(&mut self, p: Pen, u: i32, y: i32, v: i32, lock: f32) {
        self.door(p, u, y, v);
        if self.r.chance(lock) {
            self.put(p, u, y, v, B::Locked);
            self.put(p, u, y + 1, v, B::Locked);
        }
    }
    /// Лестничный марш: три ступени от at в сторону d и проём над ними. Сходят с него на клетку за верхней ступенью.
    pub(crate) fn flight(&mut self, p: Pen, y: i32, at: (i32, i32), d: (i32, i32)) {
        for i in 0..3 {
            let (u, v) = (at.0 + d.0 * i, at.1 + d.1 * i);
            self.put(p, u, y + i, v, B::Stair);
            self.put(p, u, y + 3, v, B::Air);
        }
    }

    /// Окна в торцах, которые остались открытыми, когда квартал застроен.
    pub(crate) fn open_sides(&mut self) {
        for s in std::mem::take(&mut self.sides) {
            for f in 0..s.floors {
                let y = G + 1 + f * FLOOR;
                for v in 1..s.d - 1 {
                    let clear = (1..=3).all(|k| (0..3).all(|h| self.look(s.p, s.u + s.out * k, y + h, v) == B::Air));
                    let inner = (1..3).all(|h| self.look(s.p, s.u - s.out, y + h, v) == B::Air);
                    let door = !self.look(s.p, s.u, y, v).solid() || matches!(self.look(s.p, s.u, y, v), B::Door | B::Locked);
                    if !s.look.panes.at(v, s.d) || !clear || !inner || door {
                        continue;
                    }
                    for h in 0..3 {
                        // Пожар и гнёзда ещё впереди: здесь только целая стена.
                        self.put(s.p, s.u, y + h, v, if h > 0 { B::Glass } else { s.look.skin(v, s.d, f, h, s.floors, Bay::Pane) });
                    }
                }
            }
        }
    }

    /// Магазин, кафе или аптека: витрина и свой вход с улицы. more — подсобки за стеной, high — зал в два этажа.
    pub(crate) fn storefront(&mut self, p: Pen, y: i32, area: Rect, more: &[Rect], high: bool) {
        let full = high || self.r.chance(0.6);
        let floor = self.r.pick(&[B::Tile, B::Tile, B::Lino, B::Granite]);
        let open = |c: &City, u: i32| (0..2).all(|h| c.look(p, u, y + h, area.z0) == B::Air) && c.indoor(p, y, (u, area.z0));
        for u in area.x0..=area.x1 {
            for v in area.z0..=area.z1 {
                if self.look(p, u, y - 1, v).floor() {
                    self.put(p, u, y - 1, v, floor);
                }
            }
            // Срезанный угол остаётся стеной.
            if !open(self, u) {
                continue;
            }
            for h in 0..3 {
                let pane = if high { true } else if full { h < 2 } else { h > 0 };
                self.put(p, u, y + h, 0, if pane && (u - area.x0) % 5 != 4 { B::Glass } else { B::Concrete });
            }
        }
        let can: Vec<i32> = (area.x0..=area.x1).filter(|&u| open(self, u)).collect();
        let u = self.r.pick(&can);
        self.door(p, u, y, 0);
        self.put(p, u, y + 2, 0, B::Concrete);
        // Навес над витриной.
        if self.r.chance(0.6) {
            for u in area.x0..=area.x1 {
                if self.look(p, u, y + 3, -1) == B::Air && self.look(p, u, y + 3, 0) != B::Air {
                    self.put(p, u, y + 3, -1, B::Cloth);
                }
            }
        }
        let (door, had) = (u, self.boxes.len());
        let mut keep = vec![(u, area.z0)];
        for q in more {
            // Подсобка: дверь сквозь общую стену.
            let mut can = vec![];
            for u in q.x0..=q.x1 {
                for v in q.z0..=q.z1 {
                    for (a, b) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                        let free = |k: i32| (0..2).all(|h| self.look(p, u + a * k, y + h, v + b * k) == B::Air);
                        if !q.has(u + a, v + b) && area.has(u + 2 * a, v + 2 * b) && free(0) && free(2) && self.look(p, u + a, y, v + b) == B::Wallpaper {
                            can.push(((u, v), (u + a, v + b), (u + 2 * a, v + 2 * b)));
                        }
                    }
                }
            }
            if can.is_empty() {
                for u in q.x0..=q.x1 {
                    (q.z0..=q.z1).for_each(|v| (0..3).for_each(|h| self.put(p, u, y + h, v, B::Wallpaper)));
                }
                continue;
            }
            let (s, w, n) = self.r.pick(&can);
            self.entry(p, w.0, y, w.1, 0.3);
            keep.push(n);
            let rm = Room::new(*q, vec![s]);
            for _ in 0..(q.w() * q.d() / 9).clamp(2, 6) {
                let b = self.r.pick(&[B::Crate, B::Shelf, B::Crate, B::Cabinet, B::Fridge]);
                self.wallside(p, y, &rm, b, Kind::Shop);
            }
        }
        let rm = Room::new(area, keep);
        use crate::signs::{Shop, Trade};
        let (x, z) = p.at(u, 0);
        let trade = if area.w() * area.d() >= 34 && self.r.chance(0.6) {
            self.shelves(p, y, rm, Kind::Shop);
            self.apart(x, z, |c| c.r.pick(&[Trade::Food, Trade::Food, Trade::Food, Trade::Tools, Trade::Clothes]))
        } else {
            match self.parlour(p, y, rm) {
                0 | 1 => self.apart(x, z, |c| c.r.pick(&[Trade::Cafe, Trade::Cafe, Trade::Bar])),
                2 => Trade::Drugs,
                _ => Trade::Hair,
            }
        };
        // На полках то, что обещает вывеска.
        for k in had..self.boxes.len() {
            let (c, kind, theme) = &mut self.boxes[k];
            match trade {
                Trade::Tools => *kind = Kind::Garage,
                Trade::Bar => *theme = Theme::Drunk,
                Trade::Drugs => *kind = Kind::Mall,
                Trade::Clothes => {
                    *kind = Kind::Mall;
                    if self.w.get(*c) == B::Shelf {
                        self.w.put(c[0], c[1], c[2], B::Wardrobe);
                    }
                }
                Trade::Food | Trade::Cafe | Trade::Hair => {}
            }
        }
        self.shops.push(Shop { p, y, span: (area.x0, area.x1), door, trade });
    }

    /// Балкон квартиры, если он положен этому дому и этажу.
    pub(crate) fn porch(&mut self, p: Pen, y: i32, area: Rect, d: i32, f: i32, look: &Look) {
        let faces = [(area.z0 == 1).then_some(0), (area.z1 == d - 2).then_some(d)];
        let side = if look.back { faces[1].or(faces[0]) } else { faces[0].or(faces[1]) };
        let Some(side) = side else { return };
        // На улицу выступают эркеры.
        if look.oriel && side == 0 {
            return;
        }
        // Столбец балконов держится по всей высоте: положение зависит от дома, а не от этажа.
        let short = |k: i32| {
            let n = area.w().min(3);
            let a = area.x0 + (area.w() - n) * k / 2;
            (a, a + n - 1)
        };
        let glazed = self.r.chance(0.55);
        let (span, glass) = match look.balcony {
            Balcony::None => return,
            Balcony::Long => ((area.x0, area.x1), false),
            Balcony::Glazed => ((area.x0, area.x1), glazed),
            Balcony::Short => (short(1), false),
            Balcony::Stagger => {
                if (f + area.x0) % 2 == 0 {
                    return;
                }
                (short(f % 4 / 2 * 2), false)
            }
        };
        self.balcony(p, y, span.0, span.1, side, look.trim, glass);
    }

    /// Убирает мебель из клетки вместе с её ящиком.
    pub(crate) fn clear_away(&mut self, p: Pen, u: i32, y: i32, v: i32) {
        self.put(p, u, y, v, B::Air);
        self.put(p, u, y + 1, v, B::Air);
        let (x, z) = p.at(u, v);
        self.boxes.retain(|b| b.0 != [x, y, z]);
    }

    /// Эркер: три или пять столбцов фасада выступают на блок, комната заходит в выступ.
    pub(crate) fn oriel(&mut self, p: Pen, y: i32, area: Rect, look: &Look) {
        let n = if area.w() >= 5 { 5 } else { area.w() };
        let a = area.x0 + (area.w() - n) / 2;
        let b = a + n - 1;
        let below = |c: &City, u: i32| matches!(c.look(p, u, y - 1, -1), B::Cloth | B::Air) || c.look(p, u, y - 1, -1) == look.trim;
        if n < 3 || (a..=b).any(|u| (-1..4).any(|h| self.look(p, u, y + h, -1) != B::Air && !(h == -1 && below(self, u)))) {
            return;
        }
        self.build(p.rect((a, -1), (b, -1)));
        for u in a..=b {
            self.put(p, u, y - 1, -1, look.trim);
            self.put(p, u, y, -1, look.wall);
            let pane = if u == a || u == b { look.wall } else { B::Glass };
            self.put(p, u, y + 1, -1, pane);
            self.put(p, u, y + 2, -1, pane);
            self.put(p, u, y + 3, -1, look.trim);
            // Напротив перегородки и шкафа стена остаётся.
            if (0..2).all(|h| self.look(p, u, y + h, 1) == B::Air) {
                (0..3).for_each(|h| self.put(p, u, y + h, 0, B::Air));
                let floor = self.look(p, u, y - 1, 1);
                self.put(p, u, y - 1, 0, floor);
            }
        }
    }

    /// Кто здесь жил: от хозяина зависит, что осталось в ящиках.
    pub(crate) fn tenant(&mut self) {
        use Theme::*;
        // Охотников везде поровну: оружие от достатка не зависит.
        self.theme = self.r.pick(&match self.rich {
            0 => [Plain, Plain, Plain, Plain, Plain, Hunter, Master, Drunk, Drunk, Drunk, Drunk, Robbed],
            2 => [Rich, Rich, Rich, Rich, Rich, Hunter, Doctor, Doctor, Hoarder, Plain, Robbed, Robbed],
            _ => [Plain, Plain, Plain, Plain, Doctor, Hunter, Hoarder, Master, Drunk, Drunk, Robbed, Robbed],
        });
    }

    /// Дверь квартиры: у неё есть жилец, номер и, бывает, замок.
    pub(crate) fn home(&mut self, p: Pen, u: i32, y: i32, v: i32) {
        use Theme::*;
        self.tenant();
        // Ценное чаще под замком, разграбленное всегда открыто.
        let lock = match self.theme {
            Robbed => 0.0,
            Doctor | Hunter | Hoarder => 0.85,
            Rich => 0.7,
            _ => 0.4,
        };
        self.entry(p, u, y, v, lock);
        let (x, z) = p.at(u, v);
        // Номер ставит number_flats, когда дом готов целиком.
        self.flats.insert([x, y, z], 0);
    }

    /// Балкон в два блока: ходовая часть и перила. С него можно перескочить на соседний.
    fn balcony(&mut self, p: Pen, y: i32, a: i32, b: i32, d: i32, wall: B, glazed: bool) {
        let (inner, wv, s) = if d == 0 { (1, 0, -1) } else { (d - 2, d - 1, 1) };
        let doors: Vec<i32> = (a..=b).filter(|&u| (0..2).all(|h| self.look(p, u, y + h, inner) == B::Air) && self.indoor(p, y, (u, inner)) && !self.wet_room(p, u, y, inner)).collect();
        let v = wv + s;
        // Крыша застеклённого балкона этажом ниже становится полом: иначе с неё некуда уйти.
        let stacked = (a..=b).all(|u| self.look(p, u, y - 2, v + s) == B::Glass && (0..2).all(|k| self.look(p, u, y - 1, v + k * s).solid()));
        if doors.is_empty() || (a..=b).any(|u| (0..2).any(|k| (if stacked { 0 } else { -1 }..3).any(|h| self.look(p, u, y + h, v + k * s) != B::Air))) {
            return;
        }
        // В бедном доме каждый стеклил балкон сам, чем нашёл.
        let trim = wall;
        let (x, z) = p.at(a, v);
        let wall = if self.rich == 0 && glazed { self.apart(x + y * 7, z, |c| c.r.pick(&[wall, B::Siding, B::WoodD, B::Metal, B::PanelB, B::Wood])) } else { wall };
        // Дверь не в крайнем столбце: по краям балкон закрывают перила. Где иначе нельзя, балкон на столбец шире.
        let inside: Vec<i32> = doors.iter().copied().filter(|u| (a + 1..b).contains(u)).collect();
        let doors = if inside.is_empty() { doors } else { inside };
        let door = self.r.pick(&doors);
        let free = |c: &City, u: i32| (0..2).all(|k| (if stacked { 0 } else { -1 }..3).all(|h| c.look(p, u, y + h, v + k * s) == B::Air)) && (0..2).all(|h| c.look(p, u, y + h, wv).solid());
        let a = if door == a && free(self, a - 1) { a - 1 } else { a };
        let b = if door == b && free(self, b + 1) { b + 1 } else { b };
        // Листва не должна забить балкон.
        self.build(p.rect((a, v), (b, v + s)));
        for u in a..=b {
            self.put(p, u, y - 1, v, B::Concrete);
            self.put(p, u, y - 1, v + s, trim);
            let rail = if glazed { wall } else if self.rich == 2 { B::Iron } else { B::Fence };
            self.put(p, u, y, v + s, rail);
            let end = (u == a || u == b) && u != door;
            if end {
                self.put(p, u, y, v, rail);
            }
            if glazed {
                for v in [Some(v + s), end.then_some(v)].into_iter().flatten() {
                    self.put(p, u, y + 1, v, B::Glass);
                    self.put(p, u, y + 2, v, B::Glass);
                }
                // Крыша над стеклом, если выше нет другого балкона.
                if self.look(p, u, y + 3, v + s) == B::Air {
                    self.put(p, u, y + 3, v + s, wall);
                    self.put(p, u, y + 3, v, wall);
                }
            }
        }
        self.door(p, door, y, wv);
    }

    /// Пожарная лестница на задней стене до крыши.
    pub(crate) fn escape(&mut self, p: Pen, u: i32, d: i32, floors: i32) {
        let top = G + 1 + floors * FLOOR;
        // Карниз лестнице не мешает: в нём прорезан лаз.
        let clear = |c: &City, y: i32| c.look(p, u, y, d) == B::Air || y == top - 1;
        if (G + 1..=top).any(|y| !clear(self, y)) {
            return;
        }
        for y in G + 1..=top {
            self.put(p, u, y, d, B::Ladder);
        }
        self.put(p, u, top, d - 1, B::Air);
    }

    /// Лестница по задней стене на скат: без неё на крыше отсиживаются, а тела туда не поднимутся.
    /// us — среди каких столбцов искать, y — первая клетка чердака.
    pub(crate) fn eave_ladder(&mut self, p: Pen, us: (i32, i32), d: i32, y: i32) {
        // Свес над лестницей прорезан, стена за ней глухая.
        let fits = |c: &City, u: i32| {
            (G + 1..=y + 2).all(|h| c.look(p, u, h, d) == B::Air || h >= y - 1 && c.look(p, u, h + 1, d) == B::Air)
                && (G + 1..y - 1).all(|h| { let b = c.look(p, u, h, d - 1); b.solid() && !matches!(b, B::Glass | B::Door | B::Locked | B::Boards) })
                && c.look(p, u, y, d - 1).solid() && !c.look(p, u, G, d).pass()
                && (y + 1..y + 3).all(|h| c.look(p, u, h, d - 1) == B::Air)
                && { let (x, z) = p.at(u, d); !c.by_door(x, G + 1, z, 1) }
        };
        if let Some(u) = (us.0..us.1).rev().find(|&u| fits(self, u)) {
            (G + 1..=y + 1).for_each(|h| self.put(p, u, h, d, B::Ladder));
        }
    }

    /// Подвал под домом: кладовки жильцов, вход с лестницы и со двора.
    pub(crate) fn cellar(&mut self, p: Pen, w: i32, d: i32, (cu, ce): (i32, i32), arch: bool) {
        let y = G - 3;
        for u in 0..w {
            for v in 0..d {
                let edge = u == 0 || u == w - 1 || v == 0 || v == d - 1;
                let core = (u == cu - 1 || u == ce + 1) && v <= 5;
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
        for (a, b) in [(1, cu - 2), (ce + 2, w - 2)] {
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
        if !arch && (a..a + 5).all(|u| (0..2).all(|v| (1..3).all(|h| self.look(p, u, G + h, d + v) == B::Air) && matches!(self.look(p, u, G, d + v), B::Grass | B::Gravel | B::Walk | B::Dirt | B::Paver))) {
            for i in 1..=4 {
                for k in 0..=i {
                    self.put(p, a + i, G - k, d, if k == i { B::Stair } else { B::Air });
                }
            }
            self.entry(p, a + 4, y, d - 1, 0.3);
        }
    }

    /// Столбец занят: сюда не растёт листва.
    pub(crate) fn over(&mut self, p: Pen, u: i32, v: i32) {
        self.build(p.rect((u, v), (u, v)));
    }

    // ---------- Частные дома ----------

    /// Одноэтажный дом под скатной крышей: изба, кирпичный дом, дача с верандой. Бывает жилой чердак.
    pub(crate) fn cottage(&mut self, r: Rect, face: u8, wall: B) {
        self.build(r);
        let (w, d) = if face < 2 { (r.w(), r.d()) } else { (r.d(), r.w()) };
        let mut p = Pen::new(r, face);
        if self.r.chance(0.5) {
            p = p.mirror(w);
        }
        let y = G + 1;
        let tiles = self.r.pick(&[B::RoofR, B::Roof, B::WoodD, B::Metal, B::RoofR]);
        let trim = match wall {
            B::Wood => self.r.pick(&[B::WoodD, B::Siding, B::Siding]),
            B::WoodD => self.r.pick(&[B::Wood, B::Siding, B::WoodD]),
            _ => self.r.pick(&[B::BrickW, B::WoodD, B::Brick]),
        };
        let panes = self.r.pick(&[Panes::Small, Panes::Pair, Panes::Mixed, Panes::Wide]);
        // Веранда: передние три ряда застеклены.
        let porch = if d >= 11 && self.r.chance(0.5) { 3 } else { 0 };
        let framed = self.r.chance(0.5);
        for u in 0..w {
            for v in 0..d {
                let edge = u == 0 || u == w - 1 || v == 0 || v == d - 1;
                let corner = (u == 0 || u == w - 1) && (v == 0 || v == d - 1);
                self.put(p, u, G, v, B::Floor);
                for h in 0..3 {
                    let ver = porch > 0 && v <= porch;
                    let (k, len) = if v == 0 || v == d - 1 { (u, w) } else { (v, d) };
                    // Высокое окно со стороны веранды, обычные в полтора блока.
                    let glass = !corner && edge && if ver { h >= 1 } else { h == 1 && panes.at(k, len) };
                    let frame = framed && edge && !corner && h == 1 && (panes.at(k - 1, len) || panes.at(k + 1, len));
                    let b = if corner && matches!(wall, B::Wood | B::WoodD) { B::Log } else if glass { B::Glass } else if edge && frame { trim } else if edge { if ver { B::Wood } else { wall } } else if porch > 0 && v == porch + 1 { wall } else { B::Air };
                    self.put(p, u, y + h, v, b);
                }
                self.put(p, u, y + 3, v, B::Wood);
            }
        }
        // Вход: крыльцо, веранда, за ней дверь в дом.
        let u = self.r.range(2, w - 2);
        self.door(p, u, y, 0);
        let mut at = (u, 1);
        if porch > 0 {
            let u = self.r.range(1, w - 1);
            self.door(p, u, y, porch + 1);
            let rm = Room::new(Rect::new(1, 1, w - 2, porch), vec![(at.0, 1), (u, porch)]);
            self.table(p, y, &rm, 2);
            self.wallside(p, y, &rm, B::Crate, Kind::Village);
            at = (u, porch + 2);
        }
        let area = Rect::new(1, at.1, w - 2, d - 2);
        let pier = |along: bool, k: i32| !panes.at(k, if along { w } else { d });
        // Изба: печь посередине. Стоит на стыке, поэтому сначала она, потом комнаты вокруг.
        self.dwell(p, y, area, Entry { at, dir: (0, 1), pier: &pier, shared: false, inner: false, more: &[] }, Kind::Village);
        let top = self.r.pick(&[Top::Gable, Top::Gable, Top::Hip]);
        self.roof(p, (w, d), y + 4, top, tiles, wall);
        if self.r.chance(0.6) {
            // Труба.
            let (u, v) = (self.r.range(2, w - 2), d / 2 - 1);
            for h in 0..=d / 2 + 2 {
                if self.look(p, u, y + 4 + h, v) != B::Air || h > d / 2 - 1 {
                    self.put(p, u, y + 4 + h, v, B::Brick);
                }
            }
        }
        // Лаз на чердак: лестница у стены в комнате.
        if d >= 8 && self.r.chance(0.6) {
            self.hatch(p, area, y, d);
        }
        // Крыльцо.
        for a in u - 1..=u + 1 {
            if self.look(p, a, y + 3, -1) == B::Air {
                self.put(p, a, y + 3, -1, tiles);
            }
        }
    }

    /// Приставная лестница на чердак и что там спрятано. Ставится, если над ней можно выпрямиться и проход цел.
    fn hatch(&mut self, p: Pen, area: Rect, y: i32, d: i32) {
        let mut can = vec![];
        for u in area.x0..=area.x1 {
            for v in area.z0.max(3)..=area.z1.min(d - 4) {
                let (x, z) = p.at(u, v);
                let up = (0..2).all(|h| self.look(p, u, y + 4 + h, v) == B::Air);
                let near = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(a, b)| (0..2).all(|h| self.look(p, u + a, y + 4 + h, v + b) == B::Air));
                if self.look(p, u, y, v) == B::Air && up && near && self.spare([x, y, z]) {
                    can.push((u, v));
                }
            }
        }
        if can.is_empty() {
            return;
        }
        let (u, v) = self.r.pick(&can);
        for h in 0..4 {
            self.put(p, u, y + h, v, B::Ladder);
        }
        for _ in 0..12 {
            let (a, b) = (self.r.range(area.x0 + 1, area.x1), self.r.range(area.z0.max(3), area.z1.min(d - 4) + 1));
            let open = (-1..=1).all(|i| self.look(p, a + i, y + 4, b) == B::Air && self.look(p, a + i, y + 5, b) == B::Air);
            if (a - u).abs() + (b - v).abs() > 1 && open {
                let what = self.r.pick(&[B::Crate, B::Crate, B::Bed]);
                if what == B::Bed { self.put(p, a, y + 4, b, B::Bed) } else { self.loot(p, a, y + 4, b, what, Kind::Village) }
                return;
            }
        }
    }

    // ---------- Общественные здания ----------

    /// Дом-муравейник: длинный коридор и двери маленьких квартир по обе стороны.
    pub(crate) fn corridor(&mut self, r: Rect, face: u8, floors: i32, look: &Look) {
        self.build(r);
        let (w, d) = if face < 2 { (r.w(), r.d()) } else { (r.d(), r.w()) };
        let p = Pen::new(r, face);
        // Коридор не всегда посередине: с одной стороны комнаты глубже.
        let c = d / 2 - 1 + if d >= 15 { self.r.range(-1, 2) } else { 0 };
        let halls = self.r.pick(&[B::Tile, B::Lino, B::Tile]);
        for f in 0..=floors {
            let y = G + 1 + f * FLOOR;
            for u in 0..w {
                for v in 0..d {
                    let front = v == 0 || v == d - 1;
                    let edge = front || u == 0 || u == w - 1;
                    let (k, len) = if front { (u, w) } else { (v, d) };
                    let top = f == floors;
                    let side = if !front { Bay::Blind } else if look.panes.at(u, w) { Bay::Pane } else { Bay::Pier };
                    self.put(p, u, y - 1, v, if edge { look.skin(k, len, f.min(floors - 1), if top { 2 } else { -1 }, floors, side) } else if top { B::Roof } else { halls });
                    if top {
                        if edge {
                            self.put(p, u, y, v, look.wall);
                        }
                        continue;
                    }
                    let hall = v == c - 1 || v == c + 2;
                    for h in 0..3 {
                        let glass = front && look.panes.at(u, w) && h > 0;
                        self.put(p, u, y + h, v, if glass { B::Glass } else if edge { look.skin(k, len, f, h, floors, side) } else if hall { B::Wallpaper } else { B::Air });
                    }
                }
            }
            if f == floors {
                break;
            }
            for (v0, v1, wv, near) in [(1, c - 2, c - 1, c - 2), (c + 3, d - 2, c + 2, c + 3)] {
                let mut u = 1;
                while u < w - 1 {
                    let mut n = self.r.range(11, 17);
                    if u == 1 {
                        // Дверь первой комнаты — за лестницей.
                        n = n.max(7);
                    }
                    if w - 1 - (u + n) < 8 {
                        n = w - 1 - u;
                    }
                    let mut end = u + n - 2 + (u + n == w - 1) as i32;
                    // Стена комнаты — в простенке.
                    if end + 1 < w - 1 && look.panes.at(end + 1, w) {
                        end += if !look.panes.at(end + 2, w) && end + 2 < w - 6 { 1 } else if !look.panes.at(end, w) && end - u > 5 { -1 } else { 0 };
                    }
                    let du = self.r.range(u.max(5), (end + 1).min(w - 4));
                    self.home(p, du, y, wv);
                    let mut keep = vec![(du, near)];
                    // Главный вход в здание проходит через одну из передних комнат: в ней вестибюль.
                    let lobby = f == 0 && v0 == 1 && u <= w / 2 && w / 2 <= end;
                    if lobby {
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
                    let area = Rect::new(u, v0, end, v1);
                    if lobby {
                        let rm = Room::new(area, keep);
                        for b in [B::Bench, B::Bench, B::Cabinet, B::Chair] {
                            self.wallside(p, y, &rm, b, Kind::Flat);
                        }
                    } else {
                        let pier = |along: bool, k: i32| !along || !look.panes.at(k, w);
                        let dir = if v0 == 1 { (0, -1) } else { (0, 1) };
                        self.dwell(p, y, area, Entry { at: (du, near), dir, pier: &pier, shared: false, inner: false, more: &[] }, Kind::Flat);
                        if f > 0 {
                            self.porch(p, y, area, d, f, look);
                        }
                    }
                    self.theme = Theme::Plain;
                    u = end + 2;
                }
            }
        }
        self.door(p, w - 1, G + 1, c);
        self.sides.extend([(0, -1), (w - 1, 1)].map(|(u, out)| Side { p, u, out, d, floors, look: *look }));
        if floors < 4 {
            self.escape(p, w - 3, d, floors);
        } else {
            // Шахта лифта в конце коридора: ствол с лестницей от первого этажа до крыши.
            for y in G + 1..=G + 1 + floors * FLOOR {
                self.put(p, w - 2, y, c + 1, B::Ladder);
                if (y - G - 1) % FLOOR == FLOOR - 1 {
                    self.put(p, w - 3, y, c + 1, look.wall);
                }
            }
            for f in 0..floors {
                let y = G + 1 + f * FLOOR;
                self.put(p, w - 3, y + 2, c + 1, B::Metal);
                self.put(p, w - 2, y + 2, c, B::Metal);
                // Внизу мимо шахты идут к чёрному ходу, поэтому она открыта с двух сторон. Выше стена во всю ширину коридора.
                if f > 0 {
                    self.door(p, w - 3, y, c + 1);
                    (0..3).for_each(|h| self.put(p, w - 3, y + h, c, B::Metal));
                }
                for h in 0..2 {
                    self.put(p, w - 2, y + h, c, if f == 0 { B::Air } else { B::Metal });
                }
            }
            self.put(p, w - 2, G + 1, c, B::Air);
            self.put(p, w - 2, G + 2, c, B::Air);
            self.escape(p, 3, d, floors);
        }
        for f in 0..floors {
            if f + 1 < floors {
                self.flight(p, G + 1 + f * FLOOR, (2, c), (1, 0));
            }
        }
    }

    /// Склад: высокий зал с воротами. Внутри у каждого своё: стеллажи, штабеля, станки или холодильники.
    pub(crate) fn warehouse(&mut self, r: Rect, face: u8, wall: B) {
        self.build(r);
        let (h, kind) = (6, Kind::Factory);
        let p = Pen::new(r, face);
        let (w, d) = if face < 2 { (r.w(), r.d()) } else { (r.d(), r.w()) };
        let trim = self.r.pick(&[B::StuccoB, B::StuccoR, B::BrickW, B::PanelB, wall]);
        let pitched = d >= 12 && self.r.chance(0.35);
        for u in 0..w {
            for v in 0..d {
                let edge = u == 0 || u == w - 1 || v == 0 || v == d - 1;
                self.put(p, u, G, v, B::Concrete);
                for y in 1..h {
                    let glass = edge && y == h - 2 && (u + v) % 4 != 0;
                    self.put(p, u, G + y, v, if glass { B::Glass } else if edge { wall } else { B::Air });
                }
                self.put(p, u, G + h, v, if edge { trim } else { B::Roof });
            }
        }
        if pitched {
            self.roof(p, (w, d), G + h + 1, Top::Gable, B::Metal, wall);
            self.eave_ladder(p, (4, w - 2), d, G + h + 1);
        } else if w >= 13 && self.r.chance(0.6) {
            // Пилообразная крыша цеха: пологий скат и отвесное окно на север.
            for u in 0..w / 6 * 6 {
                let rise = u % 6 / 2 + 1;
                for v in 0..d {
                    for k in 1..=rise {
                        let pane = u % 6 == 5 && k > 1 && v % 4 != 0;
                        self.put(p, u, G + h + k, v, if pane { B::Glass } else if k == rise { B::Metal } else { wall });
                    }
                }
            }
        }
        let y = G + 1;
        let m = w / 2;
        self.door(p, m, y, 0);
        self.door(p, m + 1, y, 0);
        self.door(p, 2, y, d - 1);
        let keep = vec![(m, 1), (m + 1, 1), (2, d - 2)];
        match self.r.range(0, 4) {
            // Во весь зал стеллажи.
            0 => self.shelves(p, y, Room::new(Rect::new(1, 1, w - 2, d - 2), keep), kind),
            // Штабеля на поддонах и будка кладовщика в углу.
            1 => {
                let rm = self.storekeeper(p, (w, d), keep);
                for u in (2..w - 5).step_by(5) {
                    for v in (3..d - 6).step_by(4) {
                        let b = self.r.pick(&[B::Sacks, B::Sacks, B::Barrel, B::Tyres]);
                        for (a, c) in [(0, 0), (1, 0), (2, 0), (0, 1), (1, 1), (2, 1)] {
                            let b = if self.r.chance(0.16) { B::Crate } else { b };
                            self.place(p, y, &rm, (u + a, v + c), b, kind);
                        }
                    }
                }
                for _ in 0..4 {
                    self.wallside(p, y, &rm, B::Crate, kind);
                }
            }
            // Цех: станки вдоль прохода, ящики у стен.
            2 => {
                let rm = self.storekeeper(p, (w, d), keep);
                self.equip(p, y, &rm, crate::blueprint::Use::Workshop, kind);
                for v in [4, d - 5] {
                    for u in (3..w - 3).step_by(3) {
                        self.place(p, y, &rm, (u, v), B::Lathe, kind);
                    }
                }
                for k in 0..11 {
                    if k < 7 || self.r.chance(0.6) {
                        self.wallside(p, y, &rm, B::Crate, kind);
                    }
                }
                self.fit_out(p, y, &rm, kind);
            }
            // Холодильный склад: спереди разгрузка, за перегородкой камеры.
            _ => {
                let v = d / 2 - 1;
                for u in 1..w - 1 {
                    (0..h - 1).for_each(|k| self.put(p, u, y + k, v, B::Tile));
                }
                self.door(p, m, y, v);
                self.door(p, m + 1, y, v);
                let front = Room::new(Rect::new(1, 1, w - 2, v - 1), vec![keep[0], keep[1], (m, v - 1), (m + 1, v - 1)]);
                for (b, n) in [(B::Crate, 5), (B::Sacks, 4), (B::Barrel, 2)] {
                    for _ in 0..n {
                        self.wallside(p, y, &front, b, kind);
                    }
                }
                let cold = Room::new(Rect::new(1, v + 1, w - 2, d - 2), vec![keep[2], (m, v + 1), (m + 1, v + 1)]);
                for u in (2..w - 2).step_by(3) {
                    for k in v + 3..d - 3 {
                        let b = if self.r.chance(0.27) { B::Crate } else { B::Freezer };
                        self.place(p, y, &cold, (u, k), b, kind);
                    }
                }
            }
        }
    }

    /// Будка кладовщика в дальнем углу склада. Возвращает остальной зал.
    fn storekeeper(&mut self, p: Pen, (w, d): (i32, i32), mut keep: Vec<(i32, i32)>) -> Room {
        let y = G + 1;
        let (u, v) = (w - 6, d - 5);
        for k in v..d - 1 {
            (0..3).for_each(|h| self.put(p, u, y + h, k, if h == 1 && k > v + 1 { B::Glass } else { B::Wallpaper }));
        }
        for k in u..w - 1 {
            (0..3).for_each(|h| self.put(p, k, y + h, v, B::Wallpaper));
            (v..d - 1).for_each(|b| self.put(p, k, y + 3, b, B::Wallpaper));
        }
        self.door(p, u + 2, y, v);
        let rm = Room::new(Rect::new(u + 1, v + 1, w - 2, d - 2), vec![(u + 2, v + 1)]);
        for b in [B::Desk, B::Locker, B::Shelf, B::Chair] {
            self.wallside(p, y, &rm, b, Kind::Factory);
        }
        keep.push((u + 2, v - 1));
        let r = Rect::new(1, 1, w - 2, d - 2);
        let own = (r.z0..=r.z1).flat_map(|b| (r.x0..=r.x1).map(move |a| a < u || b < v)).collect();
        Room { own: Some(own), ..Room::new(r, keep) }
    }

    /// Сарай, гараж или контейнер с одной дверью.
    pub(crate) fn shed(&mut self, r: Rect, face: u8, wall: B, kind: Kind) {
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
        self.fill_shed(p, Rect::new(1, 1, w - 2, d - 2), kind, (w / 2, 1));
    }
}
