//! Чьи это комнаты: кресла, пианино, коляски и прочая обстановка без ящиков поверх мебели, которую расставил `rooms`.
//!
//! У половины квартир есть занятие (`Soul`): у музыканта пианино и гитара, у швеи машина и гладильная доска, в семье
//! с младенцем кроватка. Занятие видно по нескольким комнатам сразу, поэтому две соседние квартиры не похожи.
//! Обыскивать здесь нечего: добыча и число ящиков в городе от этих вещей не меняются. Случайные числа свои (`aside`),
//! поэтому новая вещь не сдвигает остальной город.
use crate::city::*;
use crate::rooms::*;
use world::*;

const SIDES: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

/// Чем занимались жильцы.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Soul {
    Music,
    Sewing,
    Sport,
    Painter,
    /// Комнатные цветы.
    Green,
    Baby,
    Fish,
    /// Собрали чемоданы и не уехали.
    Leaving,
    /// Пожилые люди: кресло, торшер, часы.
    Old,
    Student,
    Cyclist,
}
impl Soul {
    /// Что добавить в комнату: вещь и шанс.
    fn wants(self, role: Role) -> &'static [(B, f32)] {
        use Role::*;
        let main = matches!(role, Living | Salon | Single | Studio | Lodger);
        let bed = matches!(role, Sleep | Single | Studio | Lodger);
        match self {
            Soul::Music if main => &[(B::Piano, 0.8), (B::Guitar, 0.7)],
            Soul::Music if matches!(role, Kids | Study) => &[(B::Guitar, 0.9), (B::Piano, 0.3)],
            Soul::Sewing if main => &[(B::Sewing, 1.0), (B::Ironing, 0.8)],
            Soul::Sewing if role == Sleep => &[(B::Ironing, 0.5), (B::Vanity, 0.6)],
            Soul::Sport if matches!(role, Sleep | Kids | Study) => &[(B::Trainer, 0.8)],
            Soul::Sport if main => &[(B::Trainer, 0.8)],
            Soul::Sport if role == Hall => &[(B::Bike, 0.5)],
            Soul::Painter if main || matches!(role, Study | Kids) => &[(B::Easel, 1.0), (B::Easel, 0.4)],
            Soul::Green if matches!(role, Bath | Pantry) => &[],
            Soul::Green => &[(B::Plant, 1.0), (B::Plant, 0.6), (B::Plant, 0.3)],
            Soul::Baby if bed => &[(B::Crib, 1.0), (B::Toys, 0.7)],
            Soul::Baby if main || role == Kids => &[(B::Toys, 0.9)],
            Soul::Baby if role == Bath => &[(B::Washer, 0.7), (B::Laundry, 0.9)],
            Soul::Fish if main || role == Study => &[(B::Aquarium, 1.0), (B::Aquarium, 0.3)],
            Soul::Leaving if role == Hall || bed => &[(B::Bags, 1.0), (B::Bags, 0.4)],
            Soul::Leaving if main => &[(B::Bags, 0.6)],
            Soul::Old if main => &[(B::Armchair, 0.9), (B::Clock, 0.7), (B::Torchere, 0.7), (B::Plant, 0.4)],
            Soul::Old if role == Sleep => &[(B::Sewing, 0.3), (B::Armchair, 0.4)],
            Soul::Student if bed || matches!(role, Kids | Study) => &[(B::Desk, 1.0), (B::Guitar, 0.25)],
            Soul::Cyclist if role == Hall => &[(B::Bike, 1.0), (B::Bike, 0.3)],
            Soul::Cyclist if main || role == Pantry => &[(B::Bike, 0.6), (B::Tyres, 0.15)],
            _ => &[],
        }
    }
}

/// Нужна глухая стена во весь рост: окно за вещью закрылось бы или она повисла бы в проёме.
fn hung(b: B) -> bool {
    b.high() || matches!(b, B::Hanger | B::Vanity | B::Hearth | B::Easel | B::Piano | B::Aquarium)
}

impl City {
    /// Делает f со своими случайными числами: остальной город от этого не меняется.
    fn aside(&mut self, salt: i32, f: impl FnOnce(&mut City)) {
        let own = Rng::new(self.r.0 ^ 0xD3E1 ^ (salt as u64) << 20);
        let keep = std::mem::replace(&mut self.r, own);
        f(self);
        self.r = keep;
    }

    /// Сколько клеток комнаты ещё свободно.
    pub(crate) fn spare_cells(&self, p: Pen, y: i32, rm: &Room) -> i32 {
        (rm.r.x0..=rm.r.x1).flat_map(|u| (rm.r.z0..=rm.r.z1).map(move |v| (u, v))).filter(|&(u, v)| rm.has((u, v)) && self.look(p, u, y, v) == B::Air && self.indoor(p, y, (u, v))).count() as i32
    }

    /// Ставит вещь к стене, если комната остаётся просторной. by — рядом с чем ей место.
    pub(crate) fn arrange(&mut self, p: Pen, y: i32, rm: &Room, b: B, by: Option<B>) -> bool {
        let (area, free) = (rm.area(), self.spare_cells(p, y, rm));
        let two = matches!(b, B::Piano | B::Bike | B::Gurney);
        // Свободной остаётся больше половины комнаты.
        if free - 1 - i32::from(two) < area * 11 / 20 {
            return false;
        }
        let r = rm.r;
        // За спиной стена: у высоких вещей и на уровне глаз.
        let wall = |c: &City, s: (i32, i32), d: (i32, i32)| {
            let at = |h: i32| c.look(p, s.0 + d.0, y + h, s.1 + d.1);
            let firm = |b: B| b == B::Wallpaper || b.bearing() || b.planking();
            firm(at(0)) && (!hung(b) || firm(at(1)))
        };
        // За углом не должно быть окна: вещь повернётся к нему спиной.
        let blind = |c: &City, s: (i32, i32)| hung(b) && c.window(p, y, s);
        if two {
            let mut can: Vec<[(i32, i32); 2]> = vec![];
            for s in Self::rim(rm) {
                for (d, sides) in [((1, 0), [(0, 1), (0, -1)]), ((0, 1), [(1, 0), (-1, 0)])] {
                    let n = (s.0 + d.0, s.1 + d.1);
                    if r.has(n.0, n.1) && !blind(self, s) && !blind(self, n) && sides.iter().any(|w| wall(self, s, *w) && wall(self, n, *w)) {
                        can.push([s, n]);
                    }
                }
            }
            if self.first(p, y, rm, b, can.clone()) {
                let at = can.into_iter().flatten().find(|s| b == B::Piano && self.look(p, s.0, y, s.1) == b);
                at.into_iter().for_each(|s| self.seat(p, y, rm, s));
                return true;
            }
            return false;
        }
        let mut can: Vec<(i32, i32)> = Self::rim(rm).into_iter().filter(|&s| self.look(p, s.0, y, s.1) == B::Air && !blind(self, s) && SIDES.iter().any(|d| wall(self, s, *d))).collect();
        if let Some(n) = by {
            can.retain(|s| SIDES.iter().any(|d| self.look(p, s.0 + d.0, y, s.1 + d.1) == n));
        }
        // Цветок, торшер и часы — в угол, если он свободен.
        let corner = |s: &(i32, i32)| (s.0 == r.x0 || s.0 == r.x1) && (s.1 == r.z0 || s.1 == r.z1);
        if matches!(b, B::Plant | B::Torchere | B::Clock | B::Kiln | B::Laundry | B::Guitar) && can.iter().any(corner) && self.r.chance(0.8) {
            let rest: Vec<(i32, i32)> = can.iter().copied().filter(|s| !corner(s)).collect();
            can.retain(corner);
            return self.stand_at(p, y, rm, b, can) || self.stand_at(p, y, rm, b, rest);
        }
        self.stand_at(p, y, rm, b, can)
    }
    fn stand_at(&mut self, p: Pen, y: i32, rm: &Room, b: B, mut can: Vec<(i32, i32)>) -> bool {
        while !can.is_empty() {
            let i = self.r.range(0, can.len() as i32) as usize;
            let s = can.swap_remove(i);
            if self.fits(p, y, rm, &[s], b) {
                self.set(p, y, s, b, Kind::Flat);
                if b == B::Desk {
                    self.seat(p, y, rm, s);
                }
                return true;
            }
        }
        false
    }

    /// Стул перед столом или пианино: с той стороны, где напротив стена.
    fn seat(&mut self, p: Pen, y: i32, rm: &Room, s: (i32, i32)) {
        for d in SIDES {
            let (front, back) = ((s.0 + d.0, s.1 + d.1), self.look(p, s.0 - d.0, y, s.1 - d.1));
            if (back == B::Wallpaper || back.bearing() || back.planking()) && self.fits(p, y, rm, &[front], B::Chair) {
                return self.put(p, front.0, y, front.1, B::Chair);
            }
        }
    }
    /// Чем занят ряд, где обыскивать нечего: в магазине пустой стеллаж, на складе бочки, мешки и доски.
    pub(crate) fn leftover(kind: Kind, (u, v): (i32, i32)) -> B {
        match (kind, (u * 7 + v * 13 + u * v * 3).rem_euclid(8)) {
            (Kind::Factory | Kind::Grain, 0..=2) => B::Sacks,
            (Kind::Factory, 3 | 4) => B::Barrel,
            (Kind::Factory, 5) => B::Tyres,
            (Kind::Factory | Kind::Grain, _) => B::Wood,
            _ => B::Gondola,
        }
    }

    /// Обживает квартиру: общие вещи по комнатам и занятие хозяев.
    pub(crate) fn settle_in(&mut self, p: Pen, y: i32, rooms: &[Room], taste: Taste, kind: Kind) {
        self.aside(y, |c| c.live(p, y, rooms, taste, kind));
    }
    fn live(&mut self, p: Pen, y: i32, rooms: &[Room], taste: Taste, kind: Kind) {
        use Role::*;
        let robbed = self.theme == Theme::Robbed;
        let (poor, luxe, old) = (matches!(taste, Taste::Poor), taste == Taste::Luxe, taste == Taste::Soviet);
        if taste == Taste::Bare {
            // Ремонт: в комнатах пусто, разве что чьи-то сумки.
            if let Some(rm) = rooms.iter().max_by_key(|r| r.r.w() * r.r.d()).filter(|_| self.r.chance(0.3)) {
                self.arrange(p, y, rm, B::Bags, None);
            }
            return;
        }
        let soul = self.r.chance(if robbed { 0.3 } else { 0.62 }).then(|| {
            self.r.pick(match taste {
                Taste::Poor => &[Soul::Leaving, Soul::Leaving, Soul::Old, Soul::Baby, Soul::Cyclist, Soul::Sewing, Soul::Green, Soul::Music][..],
                Taste::Soviet => &[Soul::Old, Soul::Old, Soul::Sewing, Soul::Green, Soul::Music, Soul::Baby, Soul::Leaving, Soul::Fish, Soul::Student, Soul::Painter],
                Taste::Luxe => &[Soul::Music, Soul::Music, Soul::Sport, Soul::Painter, Soul::Green, Soul::Fish, Soul::Baby, Soul::Student, Soul::Leaving],
                _ => &[Soul::Student, Soul::Student, Soul::Sport, Soul::Baby, Soul::Cyclist, Soul::Music, Soul::Green, Soul::Leaving, Soul::Fish, Soul::Painter],
            })
        });
        // Печь одна на дом, камин в гостиной богатого: им место нужно раньше всего.
        let main = rooms.iter().filter(|r| matches!(r.role, Living | Salon | Single | Studio | Kitchen)).max_by_key(|r| r.r.w() * r.r.d());
        if let Some(rm) = main {
            let heat = match (kind, taste) {
                (_, Taste::Luxe) if rm.role != Kitchen => (B::Hearth, if kind == Kind::Village { 0.75 } else { 0.35 }),
                (Kind::Village, Taste::Modern) => (B::Hearth, 0.3),
                (Kind::Village, _) => (B::Kiln, 0.7),
                (_, Taste::Poor) => (B::Kiln, 0.15),
                (_, Taste::Soviet) => (B::Kiln, 0.08),
                _ => (B::Hearth, 0.0),
            };
            if self.r.chance(heat.1) {
                self.arrange(p, y, rm, heat.0, None);
            }
        }
        // Занятие видно не во всех комнатах сразу: вещи одного рода не повторяются по всей квартире.
        let mut had: Vec<B> = vec![];
        for rm in rooms {
            for &(b, k) in soul.map_or(&[][..], |s| s.wants(rm.role)) {
                let again = had.iter().filter(|h| **h == b).count();
                if again < if b == B::Plant { 5 } else if matches!(b, B::Desk | B::Easel | B::Bags | B::Toys) { 2 } else { 1 } && self.r.chance(k) && self.arrange(p, y, rm, b, None) {
                    had.push(b);
                }
            }
        }
        for rm in rooms {
            let (area, wash) = (rm.r.w() * rm.r.d(), had.contains(&B::Washer));
            let list: &[(B, f32, Option<B>)] = match rm.role {
                Hall => &[(B::Hanger, 0.75, None), (B::Bike, 0.07, None), (B::Bags, 0.08, None), (B::Plant, 0.06, None)],
                Bath => &[(B::Washer, if poor { 0.15 } else if wash { 0.0 } else { 0.5 }, None), (B::Laundry, 0.35, None), (B::Boiler, 0.22, None)],
                Kitchen => &[(B::Washer, if wash || poor { 0.0 } else { 0.18 }, None), (B::Plant, 0.15, None), (B::Boiler, 0.08, None)],
                Living | Salon if luxe => &[(B::Armchair, 0.8, None), (B::Armchair, 0.5, None), (B::Torchere, 0.6, None), (B::Plant, 0.6, None), (B::Clock, 0.25, None), (B::Piano, 0.12, None), (B::Aquarium, 0.1, None)],
                Living | Salon if old => &[(B::Armchair, 0.7, None), (B::Torchere, 0.45, None), (B::Plant, 0.35, None), (B::Clock, 0.12, None), (B::Piano, 0.06, None), (B::Desk, 0.15, None)],
                Living | Salon if poor => &[(B::Armchair, 0.35, None), (B::Bags, 0.12, None), (B::Laundry, 0.12, None)],
                Living | Salon => &[(B::Armchair, 0.6, None), (B::Plant, 0.45, None), (B::Torchere, 0.4, None), (B::Desk, 0.2, None), (B::Guitar, 0.06, None), (B::Aquarium, 0.05, None)],
                Sleep if poor => &[(B::Bags, 0.2, None), (B::Laundry, 0.2, None), (B::Hanger, 0.3, None)],
                Sleep => &[(B::Nightstand, 0.85, Some(B::Bed)), (B::Nightstand, 0.35, Some(B::Bed)), (B::Vanity, 0.35, None), (B::Armchair, 0.15, None), (B::Plant, 0.15, None), (B::Ironing, 0.1, None), (B::Laundry, 0.1, None)],
                Kids => &[(B::Desk, 0.5, None), (B::Toys, 0.75, None), (B::Bike, 0.08, None), (B::Guitar, 0.08, None), (B::Nightstand, 0.25, Some(B::Bed))],
                Study => &[(B::Desk, 0.9, None), (B::Armchair, 0.5, None), (B::Torchere, 0.3, None), (B::Plant, 0.3, None)],
                Pantry => &[(B::Bags, 0.35, None), (B::Laundry, 0.3, None), (B::Ironing, 0.25, None), (B::Bike, 0.12, None), (B::Sacks, 0.15, None)],
                Single | Studio | Lodger => &[(B::Nightstand, 0.35, Some(B::Bed)), (B::Armchair, 0.35, None), (B::Hanger, 0.35, None), (B::Desk, 0.2, None), (B::Plant, 0.2, None), (B::Torchere, 0.15, None), (B::Laundry, 0.08, None)],
            };
            // В большой комнате вещей больше, но не всё сразу.
            let mut left = 1 + area / 8;
            for &(b, k, by) in list {
                let same = had.iter().filter(|h| **h == b).count();
                if left > 0 && same < 3 && self.r.chance(if robbed { k * 0.5 } else { k }) && self.arrange(p, y, rm, b, by) {
                    had.push(b);
                    left -= 1;
                }
            }
        }
    }

    /// Обстановка магазинов, палат, кабинетов и цехов.
    pub(crate) fn fit_out(&mut self, p: Pen, y: i32, rm: &Room, kind: Kind) {
        self.aside(y ^ rm.r.x0 << 6, |c| {
            let area = rm.r.w() * rm.r.d();
            let ward = (rm.r.x0..=rm.r.x1).any(|u| (rm.r.z0..=rm.r.z1).any(|v| c.look(p, u, y, v) == B::Bed));
            let list: &[(B, f32)] = match kind {
                Kind::Hospital if ward => &[(B::Drip, 0.7), (B::Divider, 0.35), (B::Wheelchair, 0.25), (B::Drip, 0.3), (B::Gurney, 0.15), (B::Nightstand, 0.5)],
                Kind::Hospital => &[(B::Divider, 0.4), (B::Gurney, 0.35), (B::Desk, 0.3), (B::Wheelchair, 0.2), (B::Hanger, 0.3)],
                Kind::Police => &[(B::Desk, 0.5), (B::Hanger, 0.4), (B::Copier, 0.2), (B::Cooler, 0.2), (B::Plant, 0.15)],
                Kind::Army => &[(B::Desk, 0.4), (B::Hanger, 0.4), (B::Copier, 0.15)],
                Kind::Shop | Kind::Mall if area < 34 => &[(B::Till, 0.9), (B::Plant, 0.3), (B::Vending, 0.25), (B::Cooler, 0.2), (B::Hanger, 0.2)],
                Kind::Shop | Kind::Market | Kind::Gas | Kind::Mall => &[(B::Till, 1.0), (B::Till, 0.4), (B::Freezer, 0.8), (B::Freezer, 0.6), (B::Vending, 0.4), (B::Sacks, 0.2)],
                Kind::Factory => &[(B::Barrel, 0.8), (B::Lathe, 0.6), (B::Sacks, 0.6), (B::Lathe, 0.4), (B::Cylinders, 0.5), (B::Barrel, 0.5), (B::Sacks, 0.4), (B::Tyres, 0.3)],
                Kind::School => &[(B::Plant, 0.45), (B::Desk, 0.35), (B::Piano, 0.06), (B::Copier, 0.06), (B::Hanger, 0.15), (B::Aquarium, 0.04)],
                Kind::Post | Kind::Bank | Kind::Office => &[(B::Desk, 0.8), (B::Copier, 0.4), (B::Cooler, 0.3), (B::Plant, 0.4)],
                _ => &[],
            };
            for &(b, k) in list {
                if c.r.chance(k) {
                    c.arrange(p, y, rm, b, None);
                }
            }
        });
    }

    /// Гараж и сарай: у задней стены рядом с ящиком.
    pub(crate) fn fill_shed(&mut self, p: Pen, r: Rect, kind: Kind, door: (i32, i32)) {
        let y = G + 1;
        self.aside(p.at(0, 0).0 ^ p.at(0, 0).1 << 7, |c| {
            // Ворота гаража бывают в три створки, за каждой свободно.
            let wide = i32::from(kind == Kind::Garage);
            let rm = Room::new(r, (-wide..=wide).map(|a| (door.0 + a, door.1)).collect());
            let list: &[(B, f32)] = match kind {
                Kind::Garage => &[(B::Tyres, 0.6), (B::Barrel, 0.35), (B::Cylinders, 0.2), (B::Bike, 0.2)],
                Kind::Factory => &[(B::Sacks, 0.5), (B::Barrel, 0.5), (B::Cylinders, 0.2)],
                Kind::Yard => &[(B::Bike, 0.3), (B::Sacks, 0.4), (B::Barrel, 0.4)],
                _ => &[],
            };
            for &(b, k) in list {
                if c.r.chance(k) {
                    c.arrange(p, y, &rm, b, None);
                }
            }
        });
    }
}
