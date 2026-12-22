//! Дома снаружи и по этажам: отделка, окна, крыши, балконы, где лестница и сколько квартир на площадке.
//!
//! Дом описывает `Look`: из чего стены, какой рисунок окон, что с поясами, балконами и крышей. Внутри этаж делит `Split`:
//! лестница сбоку или посередине, от одной до четырёх квартир. Подъезды одного длинного дома строятся с одним `Look`.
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
    /// Мансарда: почти целый этаж под крышей.
    Mansard,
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

impl Look {
    pub fn new(r: &mut Rng, era: Era) -> Self {
        use {Balcony as Bc, Panes as P, Skin as S, Top as T};
        // Стена, первый этаж, отделка: сочетания, которые бывают на самом деле.
        let paints: &[(B, B, B)] = match era {
            Era::Rent => &[(B::BrickY, B::Concrete, B::Stucco), (B::Stucco, B::StuccoR, B::BrickW), (B::StuccoB, B::Concrete, B::BrickW), (B::StuccoR, B::Concrete, B::Stucco), (B::StuccoG, B::Concrete, B::BrickW), (B::Brick, B::Concrete, B::BrickW), (B::Brick, B::Brick, B::BrickY), (B::StuccoY, B::Granite, B::BrickW), (B::StuccoY, B::Concrete, B::Stucco), (B::Clinker, B::Granite, B::BrickY)],
            Era::Stalin => &[(B::StuccoY, B::Granite, B::BrickW), (B::Stucco, B::Concrete, B::BrickW), (B::BrickY, B::Concrete, B::BrickW), (B::StuccoR, B::Concrete, B::Stucco), (B::BrickY, B::StuccoR, B::Stucco)],
            Era::Old => &[(B::Brick, B::Brick, B::BrickW), (B::BrickY, B::Brick, B::Brick), (B::Stucco, B::Brick, B::BrickW), (B::StuccoB, B::Brick, B::BrickW), (B::StuccoG, B::Stucco, B::Stucco), (B::StuccoR, B::Brick, B::Stucco), (B::Wood, B::Brick, B::WoodD), (B::StuccoY, B::Brick, B::BrickW), (B::Clinker, B::Clinker, B::BrickY)],
            Era::Barrack => &[(B::Wood, B::Wood, B::WoodD), (B::WoodD, B::WoodD, B::Wood), (B::Stucco, B::Stucco, B::WoodD), (B::StuccoG, B::StuccoG, B::WoodD), (B::Siding, B::Brick, B::WoodD), (B::StuccoY, B::StuccoY, B::WoodD)],
            Era::Khrush => &[(B::BrickW, B::BrickW, B::Brick), (B::Brick, B::Brick, B::BrickW), (B::Panel, B::Concrete, B::PanelB), (B::BrickW, B::Concrete, B::StuccoB), (B::PanelT, B::Concrete, B::Panel)],
            Era::Panel => &[(B::Panel, B::Concrete, B::PanelB), (B::PanelB, B::Concrete, B::Panel), (B::PanelT, B::Concrete, B::BrickW), (B::Panel, B::Panel, B::StuccoR), (B::Panel, B::PanelT, B::StuccoB), (B::PanelT, B::PanelT, B::StuccoR), (B::Panel, B::Concrete, B::StuccoG), (B::PanelB, B::Panel, B::StuccoY), (B::Panel, B::Concrete, B::Clinker)],
            Era::Tower => &[(B::BrickY, B::Concrete, B::Brick), (B::Brick, B::Concrete, B::BrickY), (B::BrickW, B::Concrete, B::StuccoB), (B::PanelT, B::Concrete, B::StuccoR), (B::Panel, B::PanelT, B::StuccoB), (B::BrickW, B::Brick, B::Brick), (B::Clinker, B::Granite, B::Stucco), (B::StuccoY, B::Clinker, B::Clinker)],
            Era::Manor => &[(B::Siding, B::Brick, B::BrickW), (B::Clinker, B::Granite, B::BrickW), (B::StuccoY, B::Brick, B::WoodD), (B::Brick, B::Brick, B::BrickW), (B::BrickY, B::Concrete, B::Brick), (B::BrickW, B::Brick, B::Brick), (B::Stucco, B::Brick, B::WoodD), (B::StuccoR, B::Concrete, B::BrickW), (B::StuccoB, B::BrickW, B::BrickW)],
        };
        let (wall, base, trim) = r.pick(paints);
        let panes = r.pick(match era {
            Era::Rent => &[P::Pair, P::Narrow, P::Mixed, P::Wide][..],
            Era::Stalin => &[P::Pair, P::Mixed, P::Narrow],
            Era::Old => &[P::Pair, P::Small, P::Narrow, P::Mixed],
            Era::Barrack => &[P::Small, P::Pair, P::Mixed],
            Era::Khrush => &[P::Grid, P::Pair, P::Mixed],
            Era::Panel => &[P::Wide, P::Grid, P::Pair, P::Mixed],
            Era::Tower => &[P::Wide, P::Mixed, P::Narrow, P::Pair],
            Era::Manor => &[P::Wide, P::Mixed, P::Small, P::Pair],
        });
        let skin = r.pick(match era {
            Era::Rent => &[S::Belts, S::Strips, S::Corners, S::Crown, S::Aprons][..],
            Era::Stalin => &[S::WideBelts, S::Corners, S::Crown],
            Era::Old => &[S::Plain, S::Belts, S::Corners, S::Crown],
            Era::Barrack => &[S::Plain, S::Belts, S::Corners],
            Era::Khrush => &[S::Plain, S::Aprons, S::Strips, S::Belts],
            Era::Panel => &[S::Aprons, S::Strips, S::Belts, S::WideBelts, S::Zebra, S::Plain],
            Era::Tower => &[S::Strips, S::Belts, S::Crown, S::Corners, S::Aprons],
            Era::Manor => &[S::Plain, S::Corners, S::Belts, S::Crown],
        });
        let top = r.pick(match era {
            Era::Rent => &[T::Cornice, T::Mansard, T::Hip, T::Flat, T::Gable][..],
            Era::Stalin => &[T::Cornice, T::Cornice, T::Hip],
            Era::Old => &[T::Gable, T::Hip, T::Flat, T::Cornice, T::Gable],
            Era::Barrack => &[T::Gable, T::Hip],
            Era::Khrush => &[T::Flat, T::Flat, T::Gable],
            Era::Panel | Era::Tower => &[T::Flat, T::Cornice],
            Era::Manor => &[T::Gable, T::Hip, T::Mansard, T::Cornice],
        });
        let balcony = r.pick(match era {
            Era::Rent => &[Bc::Short, Bc::None, Bc::Stagger][..],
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
        });
        Look { wall, base, trim, panes, skin, top, tiles: r.pick(&[B::RoofR, B::Roof, B::RoofR, B::Metal]), balcony, back: r.chance(0.5) || oriel, oriel }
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

/// Как идут марши лестницы.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Climb {
    /// От входа вглубь.
    Ahead,
    /// Из глубины ко входу.
    Back,
    /// Через этаж у разных стен, посередине проход.
    Turns,
}

/// Как этаж делится на квартиры.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub(crate) enum Split {
    /// По квартире во всю глубину с каждой стороны от лестницы.
    Two,
    /// Одна сторона разрезана пополам: окна на улицу или во двор.
    Three,
    Four,
    /// Две у лестницы и одна поперёк всего дома сзади.
    Tee,
}

/// Квартира на этаже: площадь, её дверь на лестницу и шаг внутрь.
#[derive(Clone, Copy)]
struct Unit {
    r: Rect,
    door: (i32, i32),
    dir: (i32, i32),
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

    /// Подъезд жилого дома. lone — дом стоит сам по себе, окна есть и в торцах.
    pub(crate) fn section(&mut self, r: Rect, face: u8, floors: i32, look: &Look, shops: bool, lone: bool) {
        self.build(r);
        let (w, d) = if face < 2 { (r.w(), r.d()) } else { (r.d(), r.w()) };
        let mut p = Pen::new(r, face);
        if self.r.chance(0.5) {
            p = p.mirror(w);
        }
        // Лестница посередине, со сдвигом или у края: тогда квартира на площадке одна, но большая.
        let mid = w / 2 - 1;
        let sloped = !matches!(look.top, Top::Flat | Top::Cornice);
        // Марши: прямо друг над другом, навстречу входу или через этаж у разных стен широкой клетки.
        // На чердак выходят только вглубь дома: у карниза не выпрямиться.
        let climb = {
            let mut can = vec![Climb::Ahead, Climb::Ahead];
            if !sloped {
                can.extend([Climb::Back, Climb::Back]);
            }
            if w >= 17 && d >= 9 && (!sloped || floors % 2 == 1) {
                can.extend([Climb::Turns, Climb::Turns, Climb::Turns]);
            }
            self.r.pick(&can)
        };
        // Последний столбец лестничной клетки, за ним стена.
        let wide = i32::from(climb == Climb::Turns);
        let cu = if mid < 5 || (w <= 14 && self.r.chance(0.8)) { 1 } else if w >= 17 && self.r.chance(0.5) { self.r.range(5, mid + 1) } else { mid };
        // Над лестницей у края вальма слишком низкая: на чердак не выйти.
        let look = &Look { top: if cu == 1 && look.top == Top::Hip { Top::Gable } else { look.top }, ..*look };
        let left = (cu >= 5).then_some((1, cu - 2));
        let ce = cu + 1 + wide;
        let right = (ce + 2, w - 2);
        let mut cuts = vec![Split::Two];
        if d >= 9 {
            cuts.push(Split::Three);
        }
        if d >= 11 {
            cuts.extend([Split::Four, Split::Three]);
        }
        if d >= 12 {
            cuts.extend([Split::Tee, Split::Tee]);
        }
        let cut = self.r.pick(&cuts);
        let tee = if cut == Split::Tee { self.r.range(6, d - 5) } else { 0 };
        // Верхние этажи отступают от двора: на уступе терраса.
        let step = if lone && !sloped && floors >= 5 && d >= 14 && cut != Split::Tee && self.r.chance(0.4) { floors - self.r.range(1, 4) } else { floors + 1 };
        let set = self.r.range(3, 5);
        let full = d;
        let kind = if floors <= 2 && !shops { Kind::Village } else { Kind::Flat };
        let shop = [shops && self.r.chance(0.7), shops && self.r.chance(0.45)];
        // Арка во двор вместо левой квартиры первого этажа.
        let arch = left.filter(|_| floors > 2 && cut != Split::Tee && self.r.chance(0.16)).map(|l| if l.1 - l.0 >= 6 { 3 } else { l.1 });
        let wins = |u: i32| look.panes.at(u, w) && !(cu - 1..=ce + 1).contains(&u);
        let ends = |v: i32| lone && look.panes.at(v, full);
        let pier = |along: bool, k: i32| if along { !wins(k) } else { !ends(k) };
        let bay = |front: bool, u: i32, v: i32| {
            if front {
                if wins(u) || (cut == Split::Tee && v > 0 && look.panes.at(u, w)) { Bay::Pane } else { Bay::Pier }
            } else if !lone {
                Bay::Blind
            } else if ends(v) {
                Bay::Pane
            } else {
                Bay::Pier
            }
        };
        if !lone && floors > 1 {
            self.sides.extend([(0, -1), (w - 1, 1)].map(|(u, out)| Side { p, u, out, d, floors, look: *look }));
        }
        for f in 0..=floors {
            let y = G + 1 + f * FLOOR;
            let d = if f.min(floors - 1) >= step { full - set } else { full };
            let hall = if cut == Split::Tee { tee } else { d - 1 };
            if f == step {
                // Терраса: кровля нижнего этажа с парапетом.
                for u in 0..w {
                    for v in d..full {
                        let edge = u == 0 || u == w - 1 || v == full - 1;
                        self.put(p, u, y - 1, v, if edge { look.trim } else { B::Roof });
                        if edge {
                            self.put(p, u, y, v, look.wall);
                        }
                    }
                }
            }
            for u in 0..w {
                for v in 0..d {
                    let front = v == 0 || v == d - 1;
                    let edge = front || u == 0 || u == w - 1;
                    let (k, len) = if front { (u, w) } else { (v, d) };
                    let side = bay(front, u, v);
                    self.put(p, u, y - 1, v, if edge { look.skin(k, len, f.min(floors - 1), if f == floors { 2 } else { -1 }, floors, side) } else if f < floors { B::Floor } else if matches!(look.top, Top::Flat | Top::Cornice) { B::Roof } else { B::Floor });
                    if f == floors {
                        continue;
                    }
                    let core = (u == cu - 1 || u == ce + 1) && v < hall || (v == hall && (cu - 1..=ce + 1).contains(&u));
                    for h in 0..3 {
                        let pane = h >= 1 && edge && side == Bay::Pane;
                        let b = if pane { B::Glass } else if edge { look.skin(k, len, f, h, floors, side) } else if core { B::Wallpaper } else { B::Air };
                        self.put(p, u, y + h, v, b);
                    }
                }
            }
            if f == floors {
                break;
            }
            if cut != Split::Tee {
                // Окно на лестнице.
                self.put(p, cu, y + 1, d - 1, B::Glass);
            }
            let mut units: Vec<Unit> = vec![];
            for (side, span) in [(0, left), (1, Some(right))] {
                let Some((a, b)) = span.filter(|s| s.1 - s.0 >= 2) else { continue };
                let (wall, dir) = if side == 0 { (cu - 1, (-1, 0)) } else { (ce + 1, (1, 0)) };
                // У двери бывает лестница: ступени и проём занимают v со 2 по 4.
                let door = |c: &mut City, lo: i32, hi: i32| {
                    let can: Vec<i32> = (lo..=hi.min(hall - 1)).filter(|v| (side == 1 && wide == 0) || !(2..=4).contains(v)).collect();
                    (!can.is_empty()).then(|| (wall, c.r.pick(&can)))
                };
                let split = cut == Split::Four || (cut == Split::Three && (side == 1) == (floors % 2 == 0));
                let mut parts = vec![];
                if cut == Split::Tee {
                    parts.push((1, hall - 1));
                } else if split && d >= 9 {
                    let s = if d >= 12 { self.r.range(d / 2 - 1, d / 2 + 1) } else { d / 2 };
                    parts.extend([(1, s - 1), (s + 1, d - 2)]);
                } else {
                    parts.push((1, d - 2));
                }
                // Если к половине не подойти с лестницы, сторона остаётся целой.
                let mut doors: Vec<Option<(i32, i32)>> = vec![];
                for q in &parts {
                    doors.push(door(self, q.0, q.1));
                }
                if doors.iter().any(|d| d.is_none()) {
                    parts = vec![(1, if cut == Split::Tee { hall - 1 } else { d - 2 })];
                    doors = vec![door(self, 5, d - 3)];
                }
                for (q, door) in parts.into_iter().zip(doors) {
                    if q.1 < d - 2 {
                        for u in a..=b {
                            for h in 0..3 {
                                self.put(p, u, y + h, q.1 + 1, B::Wallpaper);
                            }
                        }
                    }
                    if let Some(door) = door {
                        units.push(Unit { r: Rect::new(a, q.0, b, q.1), door, dir });
                    }
                }
            }
            if cut == Split::Tee {
                let u = self.r.range(cu, ce + 1);
                units.push(Unit { r: Rect::new(1, hall + 1, w - 2, d - 2), door: (u, hall), dir: (0, 1) });
            }
            for un in units {
                let side = usize::from(un.r.x0 > cu);
                let mut area = un.r;
                if let Some(n) = arch.filter(|_| f == 0 && side == 0 && area.x0 == 1) {
                    self.archway(p, y, n, d, look.base);
                    if n >= un.r.x1 {
                        continue;
                    }
                    area.x0 = n + 2;
                }
                if f == 0 && shop[side] && area.z0 == 1 && cut != Split::Tee && area.w() >= 3 {
                    self.storefront(p, y, area);
                    continue;
                }
                self.home(p, un.door.0, y, un.door.1);
                let at = (un.door.0 + un.dir.0, un.door.1 + un.dir.1);
                let shared = area.w() * area.d() >= 40 && look.wall != look.trim && matches!(look.top, Top::Gable | Top::Hip | Top::Mansard) && kind == Kind::Flat && self.r.chance(0.35);
                self.dwell(p, y, area, Entry { at, dir: un.dir, pier: &pier, shared }, kind);
                if f > 0 {
                    self.porch(p, y, area, d, f, look);
                }
                if f > 0 && look.oriel && area.z0 == 1 {
                    self.oriel(p, y, area, look);
                }
                // Выход на террасу из задней квартиры.
                if f == step && area.z1 == d - 2 {
                    let open = |c: &City, u: i32, v: i32| (0..2).all(|h| c.look(p, u, y + h, v) == B::Air);
                    let mut can: Vec<i32> = (area.x0..=area.x1).filter(|&u| open(self, u, d - 2)).collect();
                    if can.is_empty() {
                        // Вся стена заставлена: мебель перед дверью убирают.
                        can = (area.x0..=area.x1).filter(|&u| self.look(p, u, y, d - 2) != B::Wallpaper && open(self, u, d - 3)).collect();
                    }
                    if !can.is_empty() {
                        let u = self.r.pick(&can);
                        self.door(p, u, y, d - 1);
                        self.clear_away(p, u, y, d - 2);
                    }
                }
                self.theme = Theme::Plain;
            }
        }
        self.cellar(p, w, d, (cu, ce), arch.is_some());
        // Лестница доходит до крыши или до чердака.
        let attic = sloped;
        let up = floors > 2 || attic;
        for f in -1..floors {
            if f + 1 < floors || up {
                let (at, dir) = match climb {
                    Climb::Ahead => ((cu, 2), (0, 1)),
                    Climb::Back => ((cu, 4), (0, -1)),
                    Climb::Turns if f % 2 == 0 => ((cu, 2), (0, 1)),
                    Climb::Turns => ((ce, 4), (0, -1)),
                };
                self.flight(p, G + 1 + f * FLOOR, at, dir);
            }
        }
        // Дальше всё о крыше, а она начинается там, где кончается верхний этаж.
        let d = if step < floors { full - set } else { full };
        self.entry(p, cu + 1, G + 1, 0, if kind == Kind::Village { 0.3 } else { 0.35 });
        // Козырёк над входом.
        if self.r.chance(0.75) {
            let b = self.r.pick(&[B::Concrete, B::Metal, look.trim]);
            for u in cu..=ce + 1 {
                if self.look(p, u, G + 4, -1) == B::Air {
                    self.put(p, u, G + 4, -1, b);
                }
            }
        }
        let y = G + 1 + floors * FLOOR;
        if attic {
            self.roof(p, (w, d), y, look.top, look.tiles, look.wall);
            // Слуховые окна на оба ската: с крыши есть путь назад.
            for (v, u) in [(3, self.r.range(4, w - 4)), (d - 4, self.r.range(4, w - 4))] {
                if let Some(h) = (y + 2..y + 5).find(|&h| self.look(p, u, h, v) == look.tiles) {
                    self.put(p, u, h, v, B::Glass);
                    self.put(p, u + 1, h, v, B::Glass);
                }
            }
            self.loft(p, (w, d), y, (cu, ce), kind);
            return;
        }
        for u in 0..w {
            for v in 0..d {
                if u == 0 || u == w - 1 || v == 0 || v == d - 1 {
                    self.put(p, u, y, v, look.wall);
                }
            }
        }
        if look.top == Top::Cornice {
            for u in -1..=w {
                for v in [-1, d] {
                    if self.look(p, u, y - 1, v) == B::Air {
                        self.put(p, u, y - 1, v, look.trim);
                        self.over(p, u, v);
                    }
                }
            }
        }
        if floors > 2 && step > floors && self.r.chance(0.6) {
            let u = if self.r.chance(0.5) { 1 } else { w - 2 };
            self.escape(p, u, d, floors);
        }
        if floors > 2 {
            // Будка над лестницей.
            for u in cu - 1..=ce + 1 {
                for v in 0..=6 {
                    let edge = u == cu - 1 || u == ce + 1 || v == 0 || v == 6;
                    for h in 0..3 {
                        if edge {
                            self.put(p, u, y + h, v, look.wall);
                        }
                    }
                    self.put(p, u, y + 3, v, B::Roof);
                }
            }
            self.door(p, cu + 1, y, 6);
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
                    if !s.look.panes.at(v, s.d) || !clear || !inner {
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

    /// Проезд во двор под домом: n клеток от торца, стены по бокам остаются.
    fn archway(&mut self, p: Pen, y: i32, n: i32, d: i32, wall: B) {
        for v in 0..d {
            for u in 1..=n {
                self.put(p, u, y - 1, v, B::Asphalt);
                for h in 0..3 {
                    self.put(p, u, y + h, v, B::Air);
                }
            }
            for h in 0..3 {
                if self.look(p, n + 1, y + h, v) != B::Glass {
                    self.put(p, n + 1, y + h, v, wall);
                }
            }
        }
    }

    /// Магазин, кафе или аптека: витрина и свой вход с улицы.
    pub(crate) fn storefront(&mut self, p: Pen, y: i32, area: Rect) {
        let full = self.r.chance(0.6);
        for u in area.x0..=area.x1 {
            for h in 0..3 {
                let pane = if full { h < 2 } else { h == 1 || h == 2 };
                self.put(p, u, y + h, 0, if pane && (u - area.x0) % 5 != 4 { B::Glass } else { B::Concrete });
            }
            for v in area.z0..=area.z1 {
                self.put(p, u, y - 1, v, B::Tile);
            }
        }
        let u = self.r.range(area.x0, area.x1 + 1);
        self.door(p, u, y, 0);
        self.put(p, u, y + 2, 0, B::Concrete);
        // Навес над витриной.
        if self.r.chance(0.6) {
            for u in area.x0..=area.x1 {
                if self.look(p, u, y + 3, -1) == B::Air {
                    self.put(p, u, y + 3, -1, B::Cloth);
                }
            }
        }
        let rm = Room::new(area, vec![(u, area.z0)]);
        if area.w() * area.d() >= 34 && self.r.chance(0.6) { self.shelves(p, y, rm, Kind::Shop) } else { self.parlour(p, y, rm) }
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

    /// Дверь квартиры: у неё есть жилец, номер и, бывает, замок.
    pub(crate) fn home(&mut self, p: Pen, u: i32, y: i32, v: i32) {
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

    /// Балкон в два блока: ходовая часть и перила. С него можно перескочить на соседний.
    fn balcony(&mut self, p: Pen, y: i32, a: i32, b: i32, d: i32, wall: B, glazed: bool) {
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
            self.put(p, u, y, v + s, if glazed { wall } else { B::Fence });
            if glazed {
                self.put(p, u, y + 1, v + s, B::Glass);
                self.put(p, u, y + 2, v + s, B::Glass);
            }
        }
        let u = self.r.pick(&doors);
        self.door(p, u, y, wv);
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
        if !arch && (a..a + 5).all(|u| (0..2).all(|v| (1..3).all(|h| self.look(p, u, G + h, d + v) == B::Air) && matches!(self.look(p, u, G, d + v), B::Grass | B::Gravel | B::Walk | B::Dirt))) {
            for i in 1..=4 {
                for k in 0..=i {
                    self.put(p, a + i, G - k, d, if k == i { B::Stair } else { B::Air });
                }
            }
            self.entry(p, a + 4, y, d - 1, 0.3);
        }
    }

    // ---------- Крыши ----------

    /// Столбец занят: сюда не растёт листва.
    fn over(&mut self, p: Pen, u: i32, v: i32) {
        self.build(p.rect((u, v), (u, v)));
    }

    /// Скатная крыша над перекрытием; y — первая клетка чердака. Свес на блок во все стороны.
    pub(crate) fn roof(&mut self, p: Pen, (w, d): (i32, i32), y: i32, top: Top, tiles: B, wall: B) {
        for u in -1..=w {
            for v in -1..=d {
                let across = (v + 1).min(d - v);
                let i = match top {
                    Top::Gable => across,
                    Top::Hip => across.min(u + 1).min(w - u),
                    _ => match across.min(u + 1).min(w - u) {
                        0 => 0,
                        1 => 3,
                        _ => 4,
                    },
                };
                let h = y - 1 + i;
                let out = u < 0 || v < 0 || u == w || v == d;
                if out && self.look(p, u, h, v) != B::Air {
                    continue;
                }
                self.put(p, u, h, v, tiles);
                if out {
                    self.over(p, u, v);
                    continue;
                }
                let edge = u == 0 || u == w - 1 || v == 0 || v == d - 1;
                for k in y..h {
                    let b = if !edge {
                        B::Air
                    } else if top == Top::Mansard {
                        // Окна мансарды: по карнизу в них можно залезть.
                        let k0 = if v == 0 || v == d - 1 { u } else { v };
                        if k <= y + 1 && k0 % 4 == 2 { B::Glass } else { tiles }
                    } else if k == y + 1 && v == d / 2 {
                        B::Glass
                    } else {
                        wall
                    };
                    self.put(p, u, k, v, b);
                }
            }
        }
    }

    /// Чердак: хлам жильцов там, где можно выпрямиться.
    pub(crate) fn loft(&mut self, p: Pen, (w, d): (i32, i32), y: i32, (cu, ce): (i32, i32), kind: Kind) {
        let n = self.r.range(1, 4);
        for _ in 0..n * 6 {
            let (u, v) = (self.r.range(2, w - 2), self.r.range(3, d - 3));
            let near = (cu - 1..=ce + 1).contains(&u) && v <= 6;
            let free = (-1..=1).all(|a| (-1..=1).all(|b| (0..2).all(|h| self.look(p, u + a, y + h, v + b) == B::Air)));
            if near || !free {
                continue;
            }
            let b = self.r.pick(&[B::Crate, B::Crate, B::Shelf, B::Wardrobe]);
            self.loot(p, u, y, v, b, kind);
            if b != B::Crate {
                self.put(p, u, y + 1, v, b);
            }
        }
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
            B::Wood => self.r.pick(&[B::WoodD, B::StuccoB, B::StuccoG]),
            B::WoodD => self.r.pick(&[B::Wood, B::StuccoB, B::BrickW]),
            _ => self.r.pick(&[B::BrickW, B::WoodD, B::Brick]),
        };
        let panes = self.r.pick(&[Panes::Small, Panes::Pair, Panes::Mixed, Panes::Wide]);
        // Веранда: передние два ряда застеклены.
        let porch = if d >= 9 && self.r.chance(0.4) { 2 } else { 0 };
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
        self.dwell(p, y, area, Entry { at, dir: (0, 1), pier: &pier, shared: false }, Kind::Village);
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

    /// Школа, больница, полиция, общежитие: коридор вдоль здания и комнаты по бокам.
    pub(crate) fn corridor(&mut self, r: Rect, face: u8, floors: i32, look: &Look, kind: Kind) {
        self.build(r);
        let (w, d) = if face < 2 { (r.w(), r.d()) } else { (r.d(), r.w()) };
        let p = Pen::new(r, face);
        // Коридор не всегда посередине: с одной стороны комнаты глубже.
        let c = d / 2 - 1 + if d >= 15 { self.r.range(-1, 2) } else { 0 };
        let flat = kind == Kind::Flat;
        // Общежитие: по комнате на семью, муравейник: маленькие квартиры.
        let dorm = flat && self.r.chance(0.4);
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
                    let mut n = if !flat { self.r.range(6, 12) } else if dorm { self.r.range(5, 7) } else { self.r.range(7, 14) };
                    if u == 1 {
                        // Дверь первой комнаты — за лестницей.
                        n = n.max(7);
                    }
                    if w - 1 - (u + n) < 6 {
                        n = w - 1 - u;
                    }
                    let mut end = u + n - 2 + (u + n == w - 1) as i32;
                    // Стена комнаты — в простенке.
                    if end + 1 < w - 1 && look.panes.at(end + 1, w) {
                        end += if !look.panes.at(end + 2, w) && end + 2 < w - 6 { 1 } else if !look.panes.at(end, w) && end - u > 5 { -1 } else { 0 };
                    }
                    let du = self.r.range(u.max(5), (end + 1).min(w - 4));
                    if flat {
                        self.home(p, du, y, wv);
                    } else {
                        self.entry(p, du, y, wv, if kind == Kind::Police { 0.3 } else { 0.1 });
                    }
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
                            self.wallside(p, y, &rm, b, kind);
                        }
                    } else if flat {
                        let pier = |along: bool, k: i32| !along || !look.panes.at(k, w);
                        let dir = if v0 == 1 { (0, -1) } else { (0, 1) };
                        self.dwell(p, y, area, Entry { at: (du, near), dir, pier: &pier, shared: false }, kind);
                        if f > 0 {
                            self.porch(p, y, area, d, f, look);
                        }
                    } else {
                        self.office(p, y, Room::new(area, keep), kind);
                    }
                    self.theme = Theme::Plain;
                    u = end + 2;
                }
            }
        }
        self.door(p, w - 1, G + 1, c);
        if !flat || floors < 4 {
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
            if f + 1 < floors {
                self.flight(p, G + 1 + f * FLOOR, (2, c), (1, 0));
            }
        }
    }

    /// Большой зал: магазин, рынок или склад.
    pub(crate) fn hall(&mut self, r: Rect, face: u8, h: i32, wall: B, kind: Kind) {
        self.build(r);
        let p = Pen::new(r, face);
        let (w, d) = if face < 2 { (r.w(), r.d()) } else { (r.d(), r.w()) };
        let trim = self.r.pick(&[B::StuccoB, B::StuccoR, B::BrickW, B::PanelB, wall]);
        // Склад и рынок бывают под скатной крышей.
        let pitched = d >= 12 && kind != Kind::Gas && self.r.chance(0.35);
        for u in 0..w {
            for v in 0..d {
                let edge = u == 0 || u == w - 1 || v == 0 || v == d - 1;
                self.put(p, u, G, v, if kind == Kind::Factory { B::Concrete } else { B::Tile });
                for y in 1..h {
                    let glass = if kind == Kind::Factory { edge && y == h - 2 && (u + v) % 4 != 0 } else { v == 0 && u % 5 != 0 && y < 4 };
                    self.put(p, u, G + y, v, if glass { B::Glass } else if edge { if y >= h - 1 && kind != Kind::Factory { trim } else { wall } } else { B::Air });
                }
                self.put(p, u, G + h, v, if edge { trim } else { B::Roof });
            }
        }
        if pitched {
            self.roof(p, (w, d), G + h + 1, Top::Gable, B::Metal, wall);
        } else if kind == Kind::Factory && w >= 13 && self.r.chance(0.6) {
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
        self.shelves(p, y, Room::new(Rect::new(1, 1, w - 2, d - 2), vec![(m, 1), (m + 1, 1), (2, d - 2)]), kind);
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
    }
}
