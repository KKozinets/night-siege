//! Брошенные машины: какая где стоит, в каком она виде и какие клетки занимает. Рисует их клиент.
use crate::city::*;
use world::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Model {
    /// Старый угловатый седан.
    Sedan,
    Hatch,
    Wagon,
    Jeep,
    /// Длинный дорогой седан.
    Limo,
    /// Цельнометаллический фургон.
    Van,
    Pickup,
    /// Грузовик с будкой.
    Truck,
    /// Маршрутка.
    Minibus,
    Police,
    Ambulance,
    /// Городской автобус: внутри пусто, двери справа открыты. Ставит его `parks`, у обочины сам не появляется.
    Bus,
}
/// Машины, в которые не войти: у каждой есть багажник.
pub const MODELS: [Model; 11] = [Model::Sedan, Model::Hatch, Model::Wagon, Model::Jeep, Model::Limo, Model::Van, Model::Pickup, Model::Truck, Model::Minibus, Model::Police, Model::Ambulance];

impl Model {
    /// Высота в блоках от кормы к носу. Колонок по длине столько же, сколько клеток.
    pub fn profile(self) -> &'static [i32] {
        use Model::*;
        match self {
            Sedan | Police => &[1, 2, 2, 1],
            Hatch | Wagon | Jeep => &[2, 2, 2, 1],
            Limo => &[1, 2, 2, 1, 1],
            Van | Ambulance => &[2, 2, 2, 2, 1],
            Pickup => &[1, 1, 2, 2, 1],
            Truck => &[3, 3, 3, 3, 3, 2, 2],
            Minibus => &[2, 2, 2, 2, 2, 1],
            Bus => &[3; 11],
        }
    }
    pub fn long(self) -> i32 {
        self.profile().len() as i32
    }
    pub fn wide(self) -> i32 {
        match self {
            Model::Truck => 3,
            Model::Bus => 4,
            _ => 2,
        }
    }
    /// Сквозь верх этой колонки видно улицу.
    fn window(self, l: i32) -> bool {
        match self {
            Model::Truck => false,
            Model::Van | Model::Ambulance => l == 3,
            _ => true,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum State {
    Whole,
    /// Смят перёд.
    Smashed,
    /// Колёса сняли.
    Stripped,
    Burnt,
    DoorOpen,
    /// Крышка багажника или задние двери распахнуты.
    TrunkOpen,
}
pub const STATES: [State; 6] = [State::Whole, State::Smashed, State::Stripped, State::Burnt, State::DoorOpen, State::TrunkOpen];

/// Краски: красная, синяя, серебристая, зелёная, белая, чёрная, бежевая, жёлтая.
pub const PAINTS: u8 = 8;

/// Клетки дверей автобуса от кормы: задняя и передняя.
pub const BUS_DOORS: [i32; 2] = [3, 8];

/// Машина на улице.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub struct Auto {
    /// Угол с меньшими x и z, клетка над землёй.
    pub at: Cell,
    pub model: Model,
    pub state: State,
    pub paint: u8,
    /// Стоит вдоль Z, иначе вдоль X.
    pub along: bool,
    /// Носом в сторону меньших координат.
    pub flip: bool,
    /// Стоит чуть косо, градусов.
    pub yaw: i8,
}
impl Auto {
    /// Сколько клеток занимает по X и Z.
    pub fn size(&self) -> (i32, i32) {
        let (w, l) = (self.model.wide(), self.model.long());
        if self.along { (w, l) } else { (l, w) }
    }
    /// Клетка мира: s поперёк машины, l от кормы к носу, y от земли.
    pub fn cell(&self, s: i32, l: i32, y: i32) -> Cell {
        let (w, n) = (self.model.wide() - 1, self.model.long() - 1);
        let (x, z) = match (self.along, self.flip) {
            (true, false) => (s, l),
            (true, true) => (w - s, n - l),
            (false, false) => (l, w - s),
            (false, true) => (n - l, s),
        };
        [self.at[0] + x, self.at[1] + y, self.at[2] + z]
    }
    /// Блоки машины.
    pub fn cells(&self) -> impl Iterator<Item = (Cell, B)> + '_ {
        (0..self.model.long()).flat_map(move |l| {
            (0..self.model.wide()).flat_map(move |s| {
                (0..self.model.profile()[l as usize]).filter(move |y| self.model != Model::Bus || Self::shell(s, l, *y)).map(move |y| {
                    let b = if self.model == Model::Bus {
                        if y == 1 && !(matches!(s, 0 | 3) && matches!(l, 0 | 10)) { B::CarGlass } else { B::CarBody }
                    } else if (s, l, y) == (0, 0, 0) { B::Trunk } else if y > 0 && self.model.window(l) { B::CarGlass } else { B::CarBody };
                    (self.cell(s, l, y), b)
                })
            })
        })
    }
    /// Стенки и крыша автобуса: без салона и двух дверей справа.
    fn shell(s: i32, l: i32, y: i32) -> bool {
        y == 2 || (matches!(s, 0 | 3) || matches!(l, 0 | 10)) && !(s == 0 && BUS_DOORS.contains(&l))
    }
    pub fn has(&self, c: Cell) -> bool {
        let (w, d) = self.size();
        let (x, y, z) = (c[0] - self.at[0], c[1] - self.at[1], c[2] - self.at[2]);
        (0..w).contains(&x) && (0..d).contains(&z) && (0..3).contains(&y) && self.cells().any(|q| q.0 == c)
    }
}

impl City {
    /// Машины разыгрываются своими числами: новая модель или цвет не меняют остальной город.
    pub(crate) fn apart<T>(&mut self, x: i32, z: i32, f: impl FnOnce(&mut Self) -> T) -> T {
        let own = Rng::new(self.r.0 ^ (x as u64) << 40 ^ (z as u64) << 20);
        let keep = std::mem::replace(&mut self.r, own);
        let v = f(self);
        self.r = keep;
        v
    }
    /// Что за машину бросили в этом месте: не длиннее long клеток.
    pub(crate) fn auto(&mut self, (x, z): (i32, i32), long: i32) -> (Model, State, u8) {
        use Model::*;
        let rich = self.wealth(x, z).min(2) as usize;
        // Сколько таких машин на сотню в бедном, среднем и богатом месте.
        let odds: [(Model, [i32; 3]); 9] = [
            (Sedan, [36, 20, 7]),
            (Hatch, [22, 21, 12]),
            (Wagon, [14, 14, 9]),
            (Jeep, [5, 13, 25]),
            (Limo, [0, 6, 33]),
            (Van, [8, 9, 6]),
            (Pickup, [8, 7, 3]),
            (Truck, [4, 4, 1]),
            (Minibus, [3, 6, 4]),
        ];
        let can: Vec<(Model, i32)> = odds.iter().filter(|o| o.0.long() <= long).map(|o| (o.0, o.1[rich])).collect();
        let mut n = self.r.range(0, can.iter().map(|c| c.1).sum());
        let model = can.iter().find(|c| { n -= c.1; n < 0 }).map_or(Sedan, |c| c.0);
        let state = self.state(rich);
        (model, state, self.colour(model))
    }
    fn state(&mut self, rich: usize) -> State {
        let odds = [[36, 17, 20, 11, 8, 8], [52, 16, 7, 8, 9, 8], [62, 14, 2, 6, 9, 7]][rich];
        let mut n = self.r.range(0, 100);
        STATES.into_iter().zip(odds).find(|o| { n -= o.1; n < 0 }).map_or(State::Whole, |o| o.0)
    }
    fn colour(&mut self, m: Model) -> u8 {
        use Model::*;
        match m {
            Sedan | Hatch | Wagon => self.r.pick(&[0, 1, 2, 3, 4, 6, 6]),
            Jeep | Pickup => self.r.pick(&[1, 2, 3, 5, 0]),
            Limo => self.r.pick(&[5, 5, 2, 1, 4]),
            Van => self.r.pick(&[4, 4, 2, 1]),
            Truck => self.r.pick(&[1, 3, 0, 4]),
            Minibus => self.r.pick(&[7, 7, 4]),
            Police | Ambulance | Bus => 4,
        }
    }

    /// Брошенная машина не длиннее 4 клеток: угол, стоит ли вдоль Z. exit — та, на которой уезжают. Возвращает клетку багажника.
    pub(crate) fn park(&mut self, x: i32, z: i32, along: bool, exit: bool) -> Option<Cell> {
        if exit {
            return self.stand_auto(Auto { at: [x, G + 1, z], model: Model::Sedan, state: State::Whole, paint: 1, along, flip: false, yaw: 0 }, true);
        }
        self.park_at(x, G, z, along)
    }
    /// То же на этаже паркинга: g — слой, на котором стоят колёса.
    pub(crate) fn park_at(&mut self, x: i32, g: i32, z: i32, along: bool) -> Option<Cell> {
        let ((model, state, paint), flip) = self.apart(x, z, |c| (c.auto((x, z), 4), c.r.chance(0.5)));
        self.stand_auto(Auto { at: [x, g + 1, z], model, state, paint, along, flip, yaw: 0 }, false)
    }
    /// Машина у обочины: точка середины, куда едут (вдоль оси и в сторону минуса ли).
    pub(crate) fn park_street(&mut self, (x, z): (f32, f32), along: bool, flip: bool) {
        let ((model, state, paint), back, yaw) = self.apart(x as i32, z as i32, |c| {
            let auto = c.auto((x as i32, z as i32), 7);
            (auto, c.r.chance(0.12), if c.r.chance(0.6) { c.r.range(-5, 6) as i8 } else { 0 })
        });
        // Кто-то развернулся поперёк потока или бросил машину носом назад.
        let flip = flip != back;
        let mut a = Auto { at: [0, G + 1, 0], model, state, paint, along, flip, yaw };
        let (w, d) = a.size();
        (a.at[0], a.at[2]) = ((x - w as f32 / 2.0).round() as i32, (z - d as f32 / 2.0).round() as i32);
        self.stand_auto(a, false);
    }
    /// Ставит машину, если вокруг неё остаётся проход шириной в клетку. Возвращает клетку багажника.
    pub(crate) fn stand_auto(&mut self, a: Auto, exit: bool) -> Option<Cell> {
        let ((w, d), g) = (a.size(), a.at[1] - 1);
        let top = a.model.profile().iter().max().copied().unwrap_or(1);
        for x in a.at[0] - 1..=a.at[0] + w {
            for z in a.at[2] - 1..=a.at[2] + d {
                let road = matches!(self.w.get([x, g, z]), B::Asphalt | B::Mark | B::Walk);
                if self.wet(x, z, 3) || self.w.get([x, g + 1, z]) != B::Air || !exit && !road {
                    return None;
                }
            }
        }
        if a.cells().any(|(c, _)| self.w.get(c) != B::Air || self.w.get([c[0], g + top + 1, c[2]]) != B::Air && g == G) {
            return None;
        }
        for (c, b) in a.cells() {
            self.w.put(c[0], c[1], c[2], b);
        }
        let t = a.cell(0, 0, 0);
        self.cars.push(a);
        if !exit {
            let kind = match a.model {
                Model::Police => Kind::Police,
                Model::Ambulance => Kind::Hospital,
                _ => Kind::Car,
            };
            self.boxes.push((t, kind, self.theme));
        }
        Some(t)
    }

    /// Служебные машины у своих зданий: полицейские у участка, скорые у больницы, грузовики у складов и в части.
    pub(crate) fn fleet(&mut self) {
        let list: Vec<(Rect, Model, i32)> = self
            .places
            .iter()
            .filter_map(|p| match p.kind {
                Kind::Police => Some((p.r, Model::Police, 2)),
                Kind::Hospital => Some((p.r, Model::Ambulance, 2)),
                Kind::Factory => Some((p.r, Model::Truck, 1)),
                Kind::Army => Some((p.r, Model::Truck, 2)),
                _ => None,
            })
            .collect();
        for (r, model, n) in list {
            for _ in 0..n {
                let (far, mut best) = (18, None);
                for _ in 0..500 {
                    let (x, z, along) = (self.r.range(r.x0 - far, r.x1 + far), self.r.range(r.z0 - far, r.z1 + far), self.r.chance(0.5));
                    let gap = (r.x0 - x).max(x - r.x1).max(0) + (r.z0 - z).max(z - r.z1).max(0);
                    let road = |c: &City| (0..4).all(|k| matches!(c.w.get([x + if along { k & 1 } else { k }, G, z + if along { k } else { k & 1 }]), B::Asphalt | B::Mark | B::Walk));
                    if best.is_none_or(|b: (i32, _)| gap < b.0) && road(self) {
                        let flip = self.r.chance(0.5);
                        let paint = if model != Model::Truck { 4 } else if r.x0 < self.size.lo() || r.x1 > self.size.hi() || r.z0 < self.size.lo() || r.z1 > self.size.hi() { 3 } else { self.colour(model) };
                        let state = self.r.pick(&[State::Whole, State::Whole, State::DoorOpen, State::TrunkOpen, State::Smashed]);
                        let a = Auto { at: [x, G + 1, z], model, state, paint, along, flip, yaw: 0 };
                        if self.room_for(&a) {
                            best = Some((gap, a));
                        }
                    }
                }
                if let Some((_, a)) = best {
                    self.stand_auto(a, false);
                }
            }
        }
    }
    fn room_for(&self, a: &Auto) -> bool {
        let (w, d) = a.size();
        (a.at[0] - 1..=a.at[0] + w).all(|x| (a.at[2] - 1..=a.at[2] + d).all(|z| self.w.stand([x, G + 1, z]) && matches!(self.w.get([x, G, z]), B::Asphalt | B::Mark | B::Walk) && !self.wet(x, z, 3) && !self.by_door(x, G + 1, z, 1))) && a.cells().all(|(c, _)| (c[1]..G + 5).all(|y| self.w.get([c[0], y, c[2]]) == B::Air))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Клетки машины не повторяются, лежат в своём прямоугольнике, багажник один и стоит у кормы.
    #[test]
    fn cells_fit() {
        for model in MODELS {
            for (along, flip) in [(true, false), (true, true), (false, false), (false, true)] {
                let a = Auto { at: [10, 9, 20], model, state: State::Whole, paint: 0, along, flip, yaw: 0 };
                let (w, d) = a.size();
                let all: Vec<_> = a.cells().collect();
                let set: std::collections::BTreeSet<Cell> = all.iter().map(|c| c.0).collect();
                assert_eq!(set.len(), all.len());
                assert_eq!(all.len() as i32, model.profile().iter().sum::<i32>() * model.wide());
                assert!(set.iter().all(|c| (10..10 + w).contains(&c[0]) && (20..20 + d).contains(&c[2]) && a.has(*c)));
                assert_eq!(all.iter().filter(|c| c.1 == B::Trunk).count(), 1);
            }
        }
    }

    /// В городе есть все виды машин, служебные стоят у своих зданий, у каждой есть багажник.
    #[test]
    fn city_has_all_cars() {
        let mut seen = std::collections::BTreeMap::new();
        for seed in 1..=3 {
            let c = City::new(seed);
            for a in &c.cars {
                *seen.entry(format!("{:?}", a.model)).or_insert(0) += 1;
                assert!(a.cells().all(|(at, b)| c.w.get(at) == b), "сид {seed}: {a:?}");
                if a.model == Model::Bus {
                    // В автобус входят с улицы, двери справа по ходу.
                    assert!(BUS_DOORS.iter().all(|&l| c.w.stand(a.cell(0, l, 0)) && c.w.stand(a.cell(1, l, 0)) && c.w.stand(a.cell(-1, l, 0))), "сид {seed}: {a:?}");
                    continue;
                }
                let t = a.cell(0, 0, 0);
                assert!(c.at_car(t) || c.boxes.iter().any(|b| b.0 == t));
                let near = |k: Kind| c.places.iter().any(|p| p.kind == k && a.at[0] > p.r.x0 - 30 && a.at[0] < p.r.x1 + 30 && a.at[2] > p.r.z0 - 30 && a.at[2] < p.r.z1 + 30);
                assert!(a.model != Model::Police || near(Kind::Police));
                assert!(a.model != Model::Ambulance || near(Kind::Hospital));
            }
            let of = |m: Model| c.cars.iter().filter(|a| a.model == m).count();
            assert!(of(Model::Police) > 0 && of(Model::Ambulance) > 0 && of(Model::Truck) > 1, "сид {seed}");
        }
        println!("{seen:?}");
        assert_eq!(seen.len(), MODELS.len() + 1);
    }
}
