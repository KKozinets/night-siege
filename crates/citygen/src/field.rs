//! Лётное поле войсковой части: стоянка с самолётом за дальним забором и полоса вдоль шоссе, от карантинной стены к городу.
//! Полоса завалена хламом, его растаскивают руками. Здесь же решается, где лежат вещи для самолёта: место каждой видно на карте.
//!
//! Чертёж тот же, что у части (`army`): u вдоль забора, v вглубь. Стоянка 23 на 24, полоса 13 на 160 клеток, у большого города на 96.
use crate::army::*;
use crate::city::*;
use world::*;

/// Стоянка по чертежу: забор слева и справа, от забора части до края полосы. Спереди открыта.
const APRON: [i32; 4] = [46, D, 70, D + 24];
/// Полоса поперёк: от и до.
const STRIP: (i32, i32) = (D + 26, D + 38);
/// Середина самолёта, первая клетка хвоста и последняя мотора.
const AXIS: i32 = 58;
const TAIL: i32 = D + 5;
const NOSE: i32 = D + 18;
const SIDES: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
/// Длиннее полоса не бывает: у небольшого города места больше, чем нужно для разбега.
const LONG: i32 = 160;

/// Что валяется на полосе. Клиент рисует его моделью, под ней невидимые блоки `B::CarBody`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, serde::Serialize, serde::Deserialize)]
pub enum Junk {
    /// Сгоревшая машина тех, кто ехал к самолёту.
    Car,
    /// Катушка от кабеля и бочки: их катят.
    Spool,
    Barrel,
    /// Сварной ёж из рельсов.
    Hedgehog,
    /// Упавшая мачта с ветроуказателем.
    Mast,
    Crates,
    Tires,
    /// Лист профнастила с крыши ангара.
    Sheet,
    /// Сломанная берёза.
    Birch,
    /// Чемоданы семей, которых не забрали.
    Bags,
}
pub const JUNK: [Junk; 10] = [Junk::Car, Junk::Spool, Junk::Barrel, Junk::Hedgehog, Junk::Mast, Junk::Crates, Junk::Tires, Junk::Sheet, Junk::Birch, Junk::Bags];
impl Junk {
    /// Клеток поперёк полосы и вдоль неё.
    pub fn size(self) -> (i32, i32) {
        match self {
            Junk::Car => (4, 2),
            Junk::Spool | Junk::Hedgehog | Junk::Crates => (2, 2),
            Junk::Mast => (7, 1),
            Junk::Birch => (5, 1),
            Junk::Sheet => (3, 2),
            Junk::Barrel | Junk::Tires | Junk::Bags => (1, 1),
        }
    }
}

/// Одна вещь на полосе. Номер в `Field::junk` — её номер в партии.
#[derive(Clone, Copy, Debug, Hash)]
pub struct Litter {
    pub kind: Junk,
    /// Клетки, которые она занимает.
    pub r: Rect,
    /// Куда её оттащат: на обочину, на столько клеток по x и z.
    pub by: (i32, i32),
    /// Свой поворот и помятость каждой вещи.
    pub look: u8,
}

impl Litter {
    /// Клетки на обочине, куда вещь оттащат, и ещё gap вокруг.
    pub fn aside(&self, gap: i32) -> Rect {
        let (r, (x, z)) = (self.r, self.by);
        Rect::new(r.x0 + x - gap, r.z0 + z - gap, r.x1 + x + gap, r.z1 + z + gap)
    }
}

/// Вещь, без которой не взлететь.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, serde::Serialize, serde::Deserialize)]
pub enum Need {
    Magneto,
    Battery,
    Fuel,
}

/// Где лежит вещь, словами для карты.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Room {
    /// Номер квартиры.
    Flat(u32),
    Shed,
    Hangar,
}
#[derive(Clone, Copy, Debug, Hash)]
pub struct Relic {
    pub need: Need,
    pub n: u32,
    /// Клетка, на полу которой она лежит на виду.
    pub at: Cell,
    pub room: Room,
}

#[derive(Clone, Default, Debug, Hash)]
pub struct Field {
    pub strip: Vec<Rect>,
    pub apron: Vec<Rect>,
    /// Середина самолёта на земле и куда он смотрит: 0 север, 1 юг, 2 запад, 3 восток.
    pub plane: (Cell, u8),
    /// Где стоят у мотора те, кто с ним возится.
    pub stand: Cell,
    /// Клетки корпуса: блоки под моделью самолёта.
    pub hull: Vec<Cell>,
    /// Разбег: откуда и куда, по середине полосы. Первый конец у карантинной стены.
    pub run: [Cell; 2],
    pub junk: Vec<Litter>,
    /// Генератор прожекторов и мачты с ними.
    pub gen_set: Vec<Cell>,
    pub masts: Vec<Cell>,
    /// Ворота и пролом: проёмы, которые можно заложить досками. Нижние клетки каждого.
    pub gaps: Vec<Vec<Cell>>,
    /// Две запертые двери оружейной, нижние клетки.
    pub armory: Vec<Cell>,
    /// Ящики, где лежат ключи от неё: дома у прапорщика Лизуна и в штабе.
    pub keys: Vec<Cell>,
    /// Где у самолёта лежат доски.
    pub planks: Cell,
    pub relics: Vec<Relic>,
    /// Письмо соседа-лётчика: с ним начинается партия. Список и места клиент показывает сам.
    pub letter: String,
}
impl Field {
    /// Блок накрыт моделью самолёта, генератора или хлама, рисовать его не надо.
    pub fn covers(&self, c: Cell) -> bool {
        self.hull.contains(&c) || self.gen_set.contains(&c) || self.litter(c).is_some()
    }
    /// Номер вещи, чей это блок.
    pub fn litter(&self, c: Cell) -> Option<usize> {
        if c[1] != G + 1 { None } else { self.junk.iter().position(|j| j.r.has(c[0], c[2])) }
    }
    /// Проём, в столбце которого эта клетка.
    pub fn gap(&self, c: Cell) -> Option<usize> {
        self.gaps.iter().position(|g| g.iter().any(|b| b[0] == c[0] && b[2] == c[2] && (b[1]..b[1] + 3).contains(&c[1])))
    }
    /// На аэродроме: на стоянке или на полосе, не дальше gap от них.
    pub fn near(&self, c: Cell, gap: i32) -> bool {
        self.strip.iter().chain(&self.apron).any(|r| Rect::new(r.x0 - gap, r.z0 - gap, r.x1 + gap, r.z1 + gap).has(c[0], c[2]))
    }
}

/// Стоянка и полоса для части с этим чертежом у шоссе way. Полоса идёт почти от стены до города.
pub(crate) fn lands(p: Pen, way: usize, size: Size) -> (Rect, Rect) {
    let apron = p.rect((APRON[0], APRON[1]), (APRON[2], APRON[3]));
    let (a, b) = span(p, way, size);
    (apron, p.rect((a, STRIP.0), (b, STRIP.1)))
}
/// Концы полосы по чертежу: у стены и у города.
fn span(p: Pen, way: usize, size: Size) -> (i32, i32) {
    let along = |u: i32| { let c = p.at(u, 0); if way < 2 { c.1 } else { c.0 } };
    let (zero, step) = (along(0), along(1) - along(0));
    let n = if way < 2 { NZ } else { NX };
    let u = |s: i32| ((if way.is_multiple_of(2) { s } else { n - 1 - s }) - zero) * step;
    (u(14), u((size.lo() - 18).min(14 + LONG)))
}

/// Самый короткий обход от старта до самолёта, за который собирают всё нужное. Одну канистру берут уже в части.
fn round(set: &[Relic], from: (i32, i32), goal: (i32, i32), way: &dyn Fn((i32, i32), (i32, i32)) -> i32) -> i32 {
    fn walk(set: &[Relic], at: (i32, i32), goal: (i32, i32), lack: [i32; 3], seen: u32, way: &dyn Fn((i32, i32), (i32, i32)) -> i32) -> i32 {
        if lack.iter().all(|l| *l <= 0) {
            return way(at, goal);
        }
        let mut least = i32::MAX / 2;
        for (k, r) in set.iter().enumerate().filter(|(k, r)| seen >> k & 1 == 0 && lack[r.need as usize] > 0) {
            let (mut rest, to) = (lack, (r.at[0], r.at[2]));
            rest[r.need as usize] -= r.n as i32;
            least = least.min(way(at, to) + walk(set, to, goal, rest, seen | 1 << k, way));
        }
        least
    }
    walk(set, from, goal, [1, 1, 2], 0, way)
}

impl City {
    /// Строит стоянку и полосу. Случай у них свой, как у всей части.
    pub(crate) fn airfield(&mut self, b: &Base) {
        let p = b.p;
        let at = |u: i32, y: i32, v: i32| { let (x, z) = p.at(u, v); [x, y, z] };
        let (wall, town) = span(p, b.way(), self.size);
        let (u0, u1) = (wall.min(town), wall.max(town));
        let mut f = Field { strip: vec![b.strip], apron: vec![b.apron], run: [at(wall, G + 1, (STRIP.0 + STRIP.1) / 2), at(town, G + 1, (STRIP.0 + STRIP.1) / 2)], ..Default::default() };
        // Полоса из асфальта, осевая и пороги белой краской, обочины из гравия.
        for u in u0 - 2..=u1 + 2 {
            for v in STRIP.0 - 2..=STRIP.1 + 2 {
                let edge = !(STRIP.0..=STRIP.1).contains(&v) || u < u0 || u > u1;
                let mid = v == (STRIP.0 + STRIP.1) / 2 && (u - u0) % 12 < 7;
                let start = ((3..8).contains(&(u - u0)) || (3..8).contains(&(u1 - u))) && (v - STRIP.0) % 2 == 1;
                self.put(p, u, G, v, if edge { B::Gravel } else if mid || start { B::Mark } else { B::Asphalt });
            }
        }
        for u in APRON[0]..=APRON[2] {
            for v in APRON[1]..STRIP.0 {
                self.put(p, u, G, v, if (AXIS - 2..=AXIS + 2).contains(&u) && v >= TAIL { B::Concrete } else { B::Asphalt });
            }
        }
        // Дорожка от пролома вдоль забора.
        for u in HOLE.0..APRON[0] {
            for v in D..D + 3 {
                self.put(p, u, G, v, B::Gravel);
            }
        }
        // Сетка по бокам стоянки и калитка из части.
        for v in APRON[1]..APRON[3] {
            for u in [APRON[0], APRON[2]] {
                for h in 1..=3 {
                    self.put(p, u, G + h, v, if (v - APRON[1]) % 6 == 0 { B::Post } else { B::Fence });
                }
            }
        }
        self.door(p, 66, G + 1, D - 1);
        self.put(p, 66, G + 3, D - 1, B::Concrete);
        // Самолёт носом к полосе. Мотор и салон в ширину трёх клеток, хвост в одну, нижнее крыло на уровне груди.
        for v in TAIL..=NOSE {
            let side = if v >= TAIL + 5 { 1 } else { 0 };
            for u in AXIS - side..=AXIS + side {
                for y in G + 1..=G + if v >= TAIL + 5 { 3 } else { 2 } {
                    f.hull.push(at(u, y, v));
                }
            }
        }
        for u in (AXIS - 7..=AXIS - 2).chain(AXIS + 2..=AXIS + 7) {
            for v in NOSE - 6..=NOSE - 5 {
                f.hull.push(at(u, G + 2, v));
            }
        }
        f.plane = (at(AXIS, G + 1, (TAIL + NOSE + 1) / 2), toward(p, (0, 1)));
        f.stand = at(AXIS + 2, G + 1, NOSE - 2);
        f.gen_set = vec![at(48, G + 1, D + 2), at(49, G + 1, D + 2)];
        f.planks = at(51, G + 1, D + 3);
        for c in f.hull.iter().chain(&f.gen_set) {
            self.w.put(c[0], c[1], c[2], B::CarBody);
        }
        for (u, v) in [(48, APRON[3] - 1), (68, APRON[3] - 1), (46, STRIP.1 + 3), (70, STRIP.1 + 3)] {
            let (x, z) = p.at(u, v);
            self.lantern(x, z, 7);
            f.masts.push([x, G + 7, z]);
        }
        // Огни вдоль полосы, низкие.
        for u in (u0..=u1).step_by(18) {
            for v in [STRIP.0 - 2, STRIP.1 + 2] {
                if !(APRON[0] - 1..=APRON[2] + 1).contains(&u) {
                    self.put(p, u, G + 1, v, B::Lamp);
                }
            }
        }
        f.gaps = vec![(GATE.0 + 2..=GATE.1).map(|u| at(u, G + 1, 0)).collect(), (HOLE.0..=HOLE.1).map(|u| at(u, G + 1, D - 1)).collect()];
        let q = Pen::new(p.rect((50, 42), (60, 50)), toward(p, (0, -1)));
        f.armory = [(5, 0), (3, 3)].map(|(u, v)| { let (x, z) = q.at(u, v); [x, G + 1, z] }).into();
        self.litter_strip(p, (u0, u1), &mut f);
        self.field = f;
    }

    /// Хлам на полосе: каждая вещь перекрывает свой кусок, вместе они не дают разбежаться, но пройти между ними можно.
    fn litter_strip(&mut self, p: Pen, (u0, u1): (i32, i32), f: &mut Field) {
        use Junk::*;
        let list = [Car, Barrel, Crates, Sheet, Bags, Hedgehog, Birch, Barrel, Tires, Mast, Spool, Bags, Sheet, Hedgehog, Barrel, Crates];
        // На короткой полосе хватит и десятка разных.
        let list = &list[..list.len().min(((u1 - u0 - 28) / 6) as usize)];
        // По порядку вдоль полосы, у каждой свой участок. У порогов чисто: там самолёт разворачивается.
        let room = (u1 - u0 - 28) / list.len() as i32;
        let turn = self.r.range(0, list.len() as i32) as usize;
        for k in 0..list.len() {
            let kind = list[(k + turn) % list.len()];
            let (across, along) = kind.size();
            let mut spot = None;
            for _ in 0..12 {
                let u = u0 + 14 + k as i32 * room + self.r.range(0, (room - along).max(1));
                // Поперёк ближе к середине: там идут колёса.
                let v = STRIP.0 + 1 + self.r.range(0, STRIP.1 - STRIP.0 - across);
                let r = p.rect((u, v), (u + along - 1, v + across - 1));
                // На ту обочину, что ближе, но не к стоянке: там самолёт выезжает. Стоит там забор — на другую.
                let front = (APRON[0] - 6..=APRON[2] + 6).contains(&u);
                let far = front || 2 * v + across > STRIP.0 + STRIP.1;
                // Дальше гравия и низких огней, что стоят на нём.
                let mast = [46, 70].iter().any(|m| (u - 1..=u + along).contains(m));
                let by = |far: bool| {
                    let (a, b) = (p.at(u, v), p.at(u, if far { STRIP.1 + 3 + i32::from(mast) } else { STRIP.0 - 2 - across }));
                    (b.0 - a.0, b.1 - a.1)
                };
                let j = Litter { kind, r, by: by(far), look: 0 };
                spot = [Some(j), (!front).then(|| Litter { by: by(!far), ..j })].into_iter().flatten().find(|j| self.bare_ground(j.aside(0)));
                if spot.is_some() {
                    break;
                }
                spot = Some(j);
            }
            let Some(Litter { r, by, .. }) = spot else { continue };
            let aside = Litter { kind, r, by, look: 0 }.aside(0);
            for x in aside.x0..=aside.x1 {
                for z in aside.z0..=aside.z1 {
                    // Грядки у полосы не препятствие.
                    if self.w.get([x, G + 1, z]) == B::Crop {
                        self.w.put(x, G + 1, z, B::Air);
                    }
                }
            }
            for x in r.x0..=r.x1 {
                for z in r.z0..=r.z1 {
                    self.w.put(x, G + 1, z, B::CarBody);
                }
            }
            f.junk.push(Litter { kind, r, by, look: self.r.range(0, 256) as u8 });
        }
    }

    /// На земле пусто, посевы не в счёт.
    fn bare_ground(&self, r: Rect) -> bool {
        (r.x0..=r.x1).all(|x| (r.z0..=r.z1).all(|z| self.w.get([x, G, z]).solid() && [1, 2].iter().all(|y| matches!(self.w.get([x, G + y, z]), B::Air | B::Crop))))
    }

    /// Раскладывает по городу вещи для самолёта. Зовут последним: клетки должны остаться пустыми.
    pub(crate) fn relics(&mut self, b: &Base) {
        let main = std::mem::replace(&mut self.r, Rng::new(b.r0.0 ^ 41));
        let start = self.start;
        let mid_of = |p: &Place| ((p.r.x0 + p.r.x1) / 2, (p.r.z0 + p.r.z1) / 2);
        // Через реку дальше: путь лежит через мост.
        let way = |c: &City, a: (i32, i32), b: (i32, i32)| (a.0 - b.0).abs() + (a.1 - b.1).abs() + if (a.0 < c.river_x(a.1)) == (b.0 < c.river_x(b.1)) { 0 } else { 160 };
        let home = self.place_at(start);
        // Магнето: две квартиры в невысоких домах, прапорщика и техника.
        let mut houses: Vec<usize> = (0..self.places.len())
            .filter(|&i| Some(i) != home && self.places[i].kind == Kind::Flat && (2..=5).contains(&self.places[i].floors) && way(self, mid_of(&self.places[i]), (start[0], start[2])) >= 60)
            .collect();
        // Где невысоких домов мало, годятся нижние этажи высоких: без магнето не улететь.
        let mut tall: Vec<usize> = (0..self.places.len()).filter(|&i| Some(i) != home && self.places[i].kind == Kind::Flat && self.places[i].floors > 5).collect();
        let mut flats: Vec<(Cell, u32, Vec<Cell>)> = vec![];
        while flats.len() < 12 {
            if houses.is_empty() && flats.len() < 4 {
                houses.append(&mut tall);
            }
            if houses.is_empty() {
                break;
            }
            let i = houses.swap_remove(self.r.range(0, houses.len() as i32) as usize);
            let r = self.places[i].r;
            if let Some((_, rooms, n)) = self.flat_of(i, 0).filter(|(d, ..)| self.w.get(*d) == B::Door && d[1] <= G + 1 + 2 * FLOOR) {
                // Балкон тоже за дверью квартиры, но вещь лежит в комнате.
                let inside: Vec<Cell> = rooms.iter().copied().filter(|c| r.has(c[0], c[2])).collect();
                flats.extend(self.on_view(&inside).filter(|at| self.walks_out(*at)).map(|at| (at, n, rooms)));
            }
        }
        // В маленьком городе невысоких домов бывает мало: тогда годятся нижние этажи любых.
        if flats.len() < 2 {
            let used: Vec<u32> = flats.iter().map(|f| f.1).collect();
            let mut doors: Vec<(Cell, u32)> = self.flats.iter().map(|(d, n)| (*d, *n)).filter(|(d, n)| {
                let far = |i: usize| Some(i) != home && self.places[i].kind == Kind::Flat && way(self, mid_of(&self.places[i]), (start[0], start[2])) >= 60;
                self.w.get(*d) == B::Door && (G + 1..=G + 1 + 2 * FLOOR).contains(&d[1]) && !used.contains(n) && self.place_at(*d).is_some_and(far)
            }).collect();
            doors.sort_unstable();
            while flats.len() < 12 && !doors.is_empty() {
                let (d, n) = doors.swap_remove(self.r.range(0, doors.len() as i32) as usize);
                let rooms = self.behind(d);
                if rooms.len() > 5 {
                    let inside: Vec<Cell> = rooms.iter().copied().filter(|c| self.place_at(d).is_some_and(|i| self.places[i].r.has(c[0], c[2]))).collect();
                    flats.extend(self.on_view(&inside).filter(|at| self.walks_out(*at)).map(|at| (at, n, rooms)));
                }
            }
        }
        // Аккумуляторы и бензин: заправки, гаражи и автосервис.
        let mut sheds: Vec<(Cell, Kind)> = vec![];
        for i in 0..self.places.len() {
            let p = &self.places[i];
            let (r, k) = (p.r, p.kind);
            let fits = match k {
                Kind::Gas => p.floors == 1 && p.name.starts_with("заправка"),
                Kind::Garage => p.floors == 1 && p.name.starts_with("гаражи"),
                Kind::Service => true,
                _ => false,
            };
            if fits {
                sheds.extend(self.beside_box(r, G + 1).map(|at| (at, k)));
            }
        }
        // Из многих раскладов берётся тот, где самый короткий обход всего нужного длиннее: вещи расходятся по разным концам города.
        let cans = sheds.len().saturating_sub(2).min(3);
        let each = if cans == 3 { 1 } else { 2 };
        let goal = (self.field.plane.0[0], self.field.plane.0[2]);
        let mut best: Option<(i32, Vec<Relic>, usize)> = None;
        for _ in 0..80 {
            if flats.len() < 2 || cans == 0 {
                break;
            }
            let a = self.r.range(0, flats.len() as i32) as usize;
            let c = (a + self.r.range(1, flats.len() as i32) as usize) % flats.len();
            for k in (1..sheds.len()).rev() {
                let j = self.r.range(0, k as i32 + 1) as usize;
                sheds.swap(k, j);
            }
            let mut set: Vec<Relic> = [a, c].iter().map(|k| Relic { need: Need::Magneto, n: 1, at: flats[*k].0, room: Room::Flat(flats[*k].1) }).collect();
            set.extend(sheds[..2].iter().map(|s| Relic { need: Need::Battery, n: 1, at: s.0, room: Room::Shed }));
            set.extend(sheds[2..2 + cans].iter().map(|s| Relic { need: Need::Fuel, n: each, at: s.0, room: Room::Shed }));
            let spot: Vec<(i32, i32)> = set.iter().map(|r| (r.at[0], r.at[2])).collect();
            let close = (0..spot.len()).flat_map(|i| (0..i).map(move |j| (i, j))).filter(|(i, j)| way(self, spot[*i], spot[*j]) < 90).count() as i32;
            // На заправке скорее бензин, чем аккумулятор.
            let odd = sheds[..2].iter().filter(|s| s.1 == Kind::Gas).count() as i32;
            let score = round(&set, (start[0], start[2]), goal, &|a, b| way(self, a, b)) - 150 * close - 40 * odd;
            if best.as_ref().is_none_or(|b| score > b.0) {
                best = Some((score, set, a));
            }
        }
        let (mut out, first) = best.map_or((vec![], None), |b| (b.1, Some(b.2)));
        // Ключ от оружейной прапорщик унёс домой вместе с магнето: ящик в той же квартире.
        let mut owner = String::new();
        if let Some((at, n, rooms)) = first.map(|k| flats[k].clone()) {
            let far = |c: &Cell| (c[0] - at[0]).abs() + (c[2] - at[2]).abs();
            let key = self.boxes.iter().map(|b| b.0).filter(|b| SIDES.iter().any(|(x, z)| rooms.contains(&[b[0] + x, b[1], b[2] + z]))).min_by_key(|c| (far(c), *c));
            self.field.keys.extend(key);
            owner = self.place_at(at).map_or(String::new(), |i| format!("{}, квартира {n}", self.places[i].name));
        }
        // В части только одна канистра: остальное собирают в городе.
        let hangar = b.p.rect((42, 6), (57, 27));
        out.extend(self.beside_box(hangar, G + 1).map(|at| Relic { need: Need::Fuel, n: 1, at, room: Room::Hangar }));
        self.field.relics = out;
        // Письмо открывается само и потом лежит в записках: числа те же, что в data/story.ron.
        self.field.letter = format!(
            "«Соседи, это Лунин из первого подъезда, чья куртка вечно сохла на перилах.\n\
             Ворота заварили, пешком никто не выйдет. Но в части {UNIT} на {} шоссе стоит «кукурузник», борт 41. Я на таком двадцать лет поля опылял. Он целый, только пустой. Чтобы завести, нужно:\n\
             1. Магнето. Прапорщик Лизун снял его, чтобы не угнали, и унёс домой: {owner}. Запасное дома у нашего техника Бурцева.\n\
             2. Аккумулятор.\n\
             3. Три канистры бензина.\n\
             Всё это в разных концах города, места я отметил на вашей карте. Отметил и полицию: оружие со склада раздать не успели. Полосу завалили хламом, растащите. Мотор грейте пять минут, холодный не потянет, и орёт он на весь город. Подготовьтесь, пока тихо: доски я сложил у самолёта.\n\
             Сам не дойду, сломал ногу на лестнице. Книга лётчика в кабине, там всё просто. Будете пролетать над домом, качните крылом.\n\
             А. Лунин».",
            b.road_name()
        );
        self.r = main;
    }
    /// Главный участок полиции: он один и есть в каждом городе. Там лежит запас оружия, на карте он отмечен.
    pub fn police(&self) -> Option<&Place> {
        self.places.iter().find(|p| p.kind == Kind::Police && p.name.starts_with("полиция"))
    }
    /// Пустая клетка пола под крышей рядом с ящиком: ящики проверены, значит, и сюда дойдут.
    fn beside_box(&mut self, r: Rect, y: i32) -> Option<Cell> {
        let mut can: Vec<Cell> = vec![];
        for (b, ..) in self.boxes.iter().filter(|b| b.0[1] == y && r.has(b.0[0], b.0[2])) {
            for (x, z) in SIDES {
                let c = [b[0] + x, y, b[2] + z];
                if r.has(c[0], c[2]) && self.bare_floor(c) {
                    can.push(c);
                }
            }
        }
        can.sort_unstable();
        can.dedup();
        while !can.is_empty() {
            let k = self.r.range(0, can.len() as i32) as usize;
            let c = can.swap_remove(k);
            if self.walks_out(c) {
                return Some(c);
            }
        }
        None
    }
    /// С этого места выходят под открытое небо, не ломая дверей: за вещью с карты не нужен лом.
    fn walks_out(&self, from: Cell) -> bool {
        let w = &self.w;
        let ok = |c: Cell| w.stand(c) && ![0, 1].iter().any(|y| matches!(w.get([c[0], c[1] + y, c[2]]), B::Locked | B::Boards | B::Planks));
        let (mut q, mut seen) = (vec![from], Set::from_iter([from]));
        let mut k = 0;
        while k < q.len() && k < 6000 {
            let c = q[k];
            k += 1;
            if c[1] <= G + 2 && self.place_at(c).is_none() && (c[1] + 2..NY).all(|y| w.get([c[0], y, c[2]]) == B::Air) {
                return true;
            }
            for (x, z) in SIDES {
                for y in [0, 1, -1] {
                    let n = [c[0] + x, c[1] + y, c[2] + z];
                    // На ступень вверх и вниз — если есть куда поднять голову.
                    let low = if y > 0 { c } else { n };
                    if ok(n) && (y == 0 || w.get([low[0], low[1] + 2, low[2]]).pass()) {
                        if seen.insert(n) {
                            q.push(n);
                        }
                        break;
                    }
                }
            }
        }
        false
    }
    /// Пустой пол с потолком, и рядом нет двери: её створка закрыла бы вещь.
    fn bare_floor(&self, c: Cell) -> bool {
        let w = &self.w;
        let door = SIDES.iter().any(|(x, z)| matches!(w.get([c[0] + x, c[1], c[2] + z]), B::Door | B::DoorOpen | B::Locked | B::Boards));
        w.get(c) == B::Air && w.get([c[0], c[1] + 1, c[2]]) == B::Air && w.get([c[0], c[1] - 1, c[2]]).solid() && !door && (c[1] + 2..c[1] + 6).any(|y| w.get([c[0], y, c[2]]).solid())
    }
    /// Место на полу, которое видно почти из всей квартиры.
    fn on_view(&self, rooms: &[Cell]) -> Option<Cell> {
        let mut best: Option<(usize, Cell)> = None;
        for &c in rooms.iter().filter(|c| self.bare_floor(**c)) {
            let to = [c[0] as f32 + 0.5, c[1] as f32 + 0.3, c[2] as f32 + 0.5];
            let n = rooms.iter().filter(|r| self.w.sees([r[0] as f32 + 0.5, r[1] as f32 + 1.6, r[2] as f32 + 0.5], to)).count();
            if best.is_none_or(|b| (n, c) > b) {
                best = Some((n, c));
            }
        }
        best.map(|b| b.1)
    }
}
