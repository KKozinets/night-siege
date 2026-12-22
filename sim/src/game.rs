//! Игра: выживший, тела улья с рефлексами, вещи, шум. Стратегию улья решает агент (hive.rs), здесь её нет.
use crate::city::*;
use crate::hive::Event;
use crate::world::*;
use std::collections::{BinaryHeap, HashMap, HashSet, VecDeque};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[repr(u8)]
pub enum Item {
    Can,
    Water,
    Bandage,
    Medkit,
    Bottle,
    Boards,
    Knife,
    Axe,
    Pistol,
    Ammo,
    Key,
    Battery,
    Fuel,
    Pick,
}
pub const ITEMS: usize = 14;
pub const ALL_ITEMS: [Item; ITEMS] = {
    use Item::*;
    [Can, Water, Bandage, Medkit, Bottle, Boards, Knife, Axe, Pistol, Ammo, Key, Battery, Fuel, Pick]
};
impl Item {
    pub fn name(self) -> &'static str {
        ["Консервы", "Вода", "Бинт", "Аптечка", "Пустая бутылка", "Доски", "Нож", "Топор", "Пистолет", "Патроны", "Ключи от машины", "Аккумулятор", "Канистра бензина", "Отмычка"][self as usize]
    }
}

#[derive(Clone, Copy, Default)]
pub struct Input {
    /// Вправо и вперёд, от -1 до 1.
    pub go: [f32; 2],
    pub yaw: f32,
    pub pitch: f32,
    pub run: bool,
    pub crouch: bool,
    pub jump: bool,
    /// Удерживается «использовать».
    pub hold: bool,
    pub press: bool,
    pub attack: bool,
    pub throw: bool,
    pub board: bool,
    pub light: bool,
    pub item: Option<Item>,
}

pub struct Player {
    pub p: V3,
    pub vy: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub ground: bool,
    pub crouch: bool,
    pub running: bool,
    pub moving: bool,
    pub wet: bool,
    pub light: bool,
    pub hp: f32,
    pub food: f32,
    pub water: f32,
    pub stamina: f32,
    pub bag: [u32; ITEMS],
    pub weapon: Option<Item>,
    /// Сколько ещё секунд пахнет ульем.
    pub slime: f32,
    pub swing: f32,
    pub hurt: f32,
    step: f32,
}
impl Player {
    pub fn eye(&self) -> V3 {
        [self.p[0], self.p[1] + if self.crouch { 1.05 } else { 1.62 }, self.p[2]]
    }
    pub fn dir(&self) -> V3 {
        let (s, c) = self.yaw.sin_cos();
        let (ps, pc) = self.pitch.sin_cos();
        [-s * pc, ps, -c * pc]
    }
    pub fn has(&self, i: Item) -> u32 {
        self.bag[i as usize]
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    Duty,
    /// Проверяет место, где что-то услышал или потерял человека.
    Look { at: u32, t: f32, lost: bool },
    Chase,
    Dead,
}

pub struct Body {
    pub p: V3,
    pub yaw: f32,
    pub hp: f32,
    pub group: usize,
    pub mode: Mode,
    /// 0..1 насколько уверен, что видит человека.
    pub aware: f32,
    /// Секунды до передачи увиденного всему улью.
    pub sending: f32,
    pub told: bool,
    pub stun: f32,
    pub hit: f32,
    pub walk: f32,
    pub speed: f32,
    pub since: f32,
    pub sees: bool,
    node: u32,
    path: Vec<u32>,
    want: Option<u32>,
    rest: f32,
    off: [f32; 2],
    turn: f32,
}
impl Body {
    pub fn alive(&self) -> bool {
        self.mode != Mode::Dead
    }
}

#[derive(Clone, Debug)]
pub enum Task {
    Rest,
    Go,
    Search { left: Vec<u32>, total: usize },
    Guard,
    Ambush,
    Surround,
}
impl Task {
    pub fn name(&self) -> &'static str {
        match self {
            Task::Rest => "ждёт приказа",
            Task::Go => "идёт",
            Task::Search { .. } => "обыскивает",
            Task::Guard => "сторожит",
            Task::Ambush => "в засаде",
            Task::Surround => "окружает",
        }
    }
}

pub struct Group {
    pub task: Task,
    pub what: String,
    pub spots: Vec<u32>,
    pub place: Option<usize>,
    pub arrived: bool,
    /// Шаги до цели приказа из любой точки города: по ним стая идёт издалека.
    flow: Vec<u16>,
    wave: VecDeque<u32>,
}
impl Group {
    pub fn new(task: Task, what: String, spots: Vec<u32>, place: Option<usize>, arrived: bool) -> Self {
        Group { task, what, spots, place, arrived, flow: vec![], wave: VecDeque::new() }
    }
}

pub struct Bottle {
    pub p: V3,
    pub v: V3,
}

/// Для звука и вспышек в графике.
#[derive(Clone, Copy, Debug, PartialEq)]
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
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum End {
    Won,
    Taken,
}

pub struct Game {
    pub c: City,
    pub nav: Nav,
    pub me: Player,
    pub bodies: Vec<Body>,
    pub groups: Vec<Group>,
    pub loot: HashMap<Cell, Vec<Item>>,
    pub opened: HashSet<Cell>,
    /// Двери, которые открыл человек. Улей свои закрывает.
    pub doors: Vec<Cell>,
    hive_doors: Vec<(Cell, f32)>,
    pub boards: HashMap<Cell, f32>,
    pub bottles: Vec<Bottle>,
    pub events: Vec<Event>,
    pub fx: Vec<(Fx, V3)>,
    pub log: VecDeque<(f32, String)>,
    /// Действие, которое держат: клетка, что, сколько уже, сколько надо.
    pub act: Option<(Cell, &'static str, f32, f32)>,
    pub time: f32,
    /// Часы: 0..24.
    pub clock: f32,
    pub parts: [u32; 3],
    pub engine: f32,
    pub end: Option<End>,
    pub seen_at: V3,
    pub seen_t: f32,
    pub seen_dir: [f32; 2],
    pub key_at: (usize, i32),
    pub kills: u32,
    /// Прочитанные записки и места, о которых в них сказано.
    pub journal: Vec<(String, Option<Cell>)>,
    /// Шаги от старта: чего здесь нет, туда не дойти.
    pub links: Vec<u16>,
    field: Vec<u16>,
    field_at: u32,
    field_t: f32,
    noise_t: f32,
    budget: i32,
    pub rng: Rng,
}

pub const GROUPS: usize = 56;
pub const PER: usize = 8;
/// Секунд на игровой час.
pub const HOUR: f32 = 50.0;
/// Что нужно машине: ключи, аккумулятор, канистры.
pub const NEED: [(Item, u32); 3] = [(Item::Key, 1), (Item::Battery, 1), (Item::Fuel, 2)];

fn turn_to(a: f32, b: f32, max: f32) -> f32 {
    let mut d = (b - a) % std::f32::consts::TAU;
    if d > std::f32::consts::PI {
        d -= std::f32::consts::TAU
    }
    if d < -std::f32::consts::PI {
        d += std::f32::consts::TAU
    }
    a + d.clamp(-max, max)
}
fn yaw_to(a: V3, b: V3) -> f32 {
    (-(b[0] - a[0])).atan2(-(b[2] - a[2]))
}

impl Game {
    pub fn new(seed: u64) -> Self {
        let c = City::new(seed);
        let nav = Nav::new(&c.w);
        let mut rng = Rng::new(seed ^ 0xBEE);
        let me = Player {
            p: mid(c.start),
            vy: 0.0,
            yaw: 0.0,
            pitch: 0.0,
            ground: true,
            crouch: false,
            running: false,
            moving: false,
            wet: false,
            light: false,
            hp: 100.0,
            food: 75.0,
            water: 60.0,
            stamina: 100.0,
            bag: [0; ITEMS],
            weapon: None,
            slime: 0.0,
            swing: 0.0,
            hurt: 0.0,
            step: 0.0,
        };
        let mut g = Game {
            nav,
            me,
            bodies: vec![],
            groups: vec![],
            loot: HashMap::new(),
            opened: HashSet::new(),
            doors: vec![],
            hive_doors: vec![],
            boards: HashMap::new(),
            bottles: vec![],
            events: vec![],
            fx: vec![],
            log: VecDeque::new(),
            act: None,
            time: 0.0,
            clock: 9.0,
            parts: [0; 3],
            engine: 0.0,
            end: None,
            seen_at: [0.0; 3],
            seen_t: -999.0,
            seen_dir: [0.0; 2],
            key_at: (0, 0),
            kills: 0,
            journal: vec![],
            links: vec![],
            field: vec![],
            field_at: NONE,
            field_t: 0.0,
            noise_t: 0.0,
            budget: 0,
            rng: rng.clone(),
            c,
        };
        g.links = g.nav.field(g.nav.snap(g.c.start).unwrap_or(0), FAR - 1);
        g.fill(&mut rng);
        g.populate(&mut rng);
        g.rng = rng;
        g
    }

    /// Раскладывает вещи. Нужное для побега есть всегда.
    fn fill(&mut self, r: &mut Rng) {
        use Item::*;
        for &(at, kind, theme) in &self.c.boxes {
            let b = self.c.w.get(at);
            let table: &[(Item, f32)] = match (b, kind) {
                (B::Fridge, _) => &[(Can, 0.5), (Water, 0.45), (Can, 0.15)],
                (B::Cabinet, Kind::Hospital) => &[(Bandage, 0.5), (Medkit, 0.15)],
                (B::Cabinet, _) => &[(Can, 0.3), (Bottle, 0.35), (Knife, 0.12), (Water, 0.12)],
                (B::MedBox, Kind::Hospital) => &[(Medkit, 0.45), (Bandage, 0.6)],
                (B::MedBox, _) => &[(Bandage, 0.45), (Medkit, 0.06)],
                (B::Wardrobe, _) => &[(Bandage, 0.12), (Ammo, 0.06), (Pistol, 0.02), (Boards, 0.1)],
                (B::Locker, Kind::Police) => &[(Pistol, 0.45), (Ammo, 0.8), (Ammo, 0.5)],
                (B::Locker, Kind::Gas) => &[(Fuel, 1.0), (Fuel, 0.4)],
                (B::Locker, Kind::Garage) => &[(Battery, 0.45), (Fuel, 0.2), (Axe, 0.2)],
                (B::Shelf, Kind::Garage) => &[(Boards, 0.6), (Axe, 0.2), (Bottle, 0.3)],
                (B::Shelf, Kind::Market | Kind::Shop) => &[(Can, 0.35), (Water, 0.35), (Bottle, 0.2)],
                (B::Shelf, _) => &[(Bottle, 0.25), (Bandage, 0.06)],
                (B::Crate, Kind::Factory) => &[(Boards, 0.4), (Axe, 0.06), (Fuel, 0.04)],
                (B::Crate, _) => &[(Boards, 0.3), (Bottle, 0.3), (Axe, 0.05)],
                (B::Trunk, _) => &[(Water, 0.2), (Boards, 0.12), (Fuel, 0.12), (Axe, 0.08), (Bandage, 0.1)],
                _ => &[],
            };
            let extra: &[(Item, f32)] = match (theme, b) {
                (Theme::Doctor, B::MedBox | B::Cabinet) => &[(Medkit, 0.4), (Bandage, 0.6)],
                (Theme::Hunter, B::Locker) => &[(Pistol, 0.6), (Ammo, 1.0), (Ammo, 0.6), (Knife, 0.6)],
                (Theme::Hoarder, B::Shelf | B::Crate | B::Fridge) => &[(Can, 0.8), (Water, 0.8), (Can, 0.5)],
                (Theme::Master, B::Crate | B::Cabinet | B::Shelf) => &[(Pick, 0.6), (Boards, 0.7), (Axe, 0.35), (Battery, 0.03)],
                (Theme::Stash, _) => &[(Medkit, 0.6), (Pistol, 0.3), (Ammo, 0.7), (Can, 0.9), (Water, 0.9), (Pick, 0.6), (Fuel, 0.12), (Battery, 0.06), (Axe, 0.3)],
                (Theme::Parts, _) => &[(Fuel, 0.7), (Battery, 0.5), (Axe, 0.4)],
                (Theme::Drunk, B::Fridge | B::Cabinet | B::Shelf) => &[(Bottle, 0.8), (Bottle, 0.6)],
                _ => &[],
            };
            let poor = if theme == Theme::Robbed { 0.2 } else { 1.0 };
            let mut v: Vec<Item> = table.iter().map(|t| (t.0, t.1 * poor)).chain(extra.iter().copied()).filter(|t| r.chance(t.1)).map(|t| t.0).collect();
            if matches!(kind, Kind::Flat | Kind::Yard | Kind::Garage) && r.chance(0.05) {
                v.push(Pick);
            }
            self.loot.insert(at, v);
        }
        // Ключи в квартире на том же берегу, не в стартовом доме.
        let s = self.c.start;
        let bank = |c: &City, x: i32, z: i32| x < c.river_x(z);
        let home = self.c.place_at(s);
        let can: Vec<Cell> = self
            .c
            .boxes
            .iter()
            .map(|b| b.0)
            .filter(|b| {
                let d = (b[0] - s[0]).abs() + (b[2] - s[2]).abs();
                self.c.w.get(*b) == B::Wardrobe && (60..230).contains(&d) && bank(&self.c, b[0], b[2]) == bank(&self.c, s[0], s[2]) && self.c.place_at(*b) != home
            })
            .collect();
        let k = if can.is_empty() { self.c.boxes[0].0 } else { r.pick(&can) };
        self.loot.get_mut(&k).unwrap().push(Key);
        self.key_at = (self.c.place_at(k).unwrap_or(0), (k[1] - G - 1) / FLOOR + 1);
        for (item, kinds, n) in [(Battery, [Kind::Garage, Kind::Garage], 5), (Fuel, [Kind::Gas, Kind::Garage], 8)] {
            let spots: Vec<Cell> = self.c.boxes.iter().filter(|b| kinds.contains(&b.1)).map(|b| b.0).collect();
            let have = spots.iter().filter(|s| self.loot[*s].contains(&item)).count();
            for _ in have..n {
                if !spots.is_empty() {
                    self.loot.get_mut(&r.pick(&spots)).unwrap().push(item);
                }
            }
        }
        // Немного еды рядом со стартом.
        let mut near: Vec<Cell> = self.c.boxes.iter().map(|b| b.0).collect();
        near.sort_by_key(|b| (b[0] - s[0]).pow(2) + (b[2] - s[2]).pow(2) + (b[1] - s[1]).pow(2) * 9);
        for (b, i) in near.iter().zip([Water, Can, Knife, Pick, Bottle, Boards]) {
            self.loot.get_mut(b).unwrap().push(i);
        }
    }

    fn populate(&mut self, r: &mut Rng) {
        let s = self.me.p;
        for g in 0..GROUPS {
            let nest = self.c.nests.get(g * 3).filter(|n| g < 12 && dist(mid(**n), s) > 60.0).and_then(|n| self.nav.at(*n)).filter(|&n| self.main(n));
            let at = loop {
                if let Some(n) = nest {
                    break n;
                }
                let c = if g % 8 == 7 { [r.range(20, NX - 20), G + 1, r.range(20, NZ - 20)] } else { [r.range(A, E), G + 1, r.range(A, E)] };
                if let Some(n) = self.nav.at(c).filter(|&n| self.main(n)) {
                    if dist(mid(c), s) > 45.0 && self.groups.iter().all(|o| o.spots.first().is_none_or(|&q| dist(mid(self.nav.cells[q as usize]), mid(c)) > 40.0)) {
                        break n;
                    }
                }
            };
            let spots = self.around(at, PER * 3, 1);
            for k in 0..PER {
                let n = spots[(k * 3) % spots.len()];
                self.bodies.push(Body {
                    p: mid(self.nav.cells[n as usize]),
                    yaw: r.f() * 6.28,
                    hp: 60.0,
                    group: g,
                    mode: Mode::Duty,
                    aware: 0.0,
                    sending: 0.0,
                    told: false,
                    stun: 0.0,
                    hit: 0.0,
                    walk: r.f() * 6.0,
                    speed: 0.0,
                    since: 0.0,
                    sees: false,
                    node: n,
                    path: vec![],
                    want: None,
                    rest: r.f() * 5.0,
                    off: [r.f() * 0.5 - 0.25, r.f() * 0.5 - 0.25],
                    turn: r.f() * 6.28,
                });
            }
            self.groups.push(Group::new(if nest.is_some() { Task::Ambush } else { Task::Rest }, String::new(), spots, None, true));
        }
    }

    /// Клетки вокруг места: обход графа вширь.
    pub fn around(&self, at: u32, n: usize, skip: usize) -> Vec<u32> {
        let (mut q, mut seen, mut out) = (VecDeque::from([at]), HashSet::from([at]), vec![]);
        while let Some(c) = q.pop_front() {
            out.push(c);
            if out.len() >= n * skip {
                break;
            }
            for m in self.nav.near[c as usize] {
                if m != NONE && seen.insert(m) {
                    q.push_back(m);
                }
            }
        }
        out.into_iter().step_by(skip).collect()
    }

    pub fn say(&mut self, s: impl Into<String>) {
        self.log.push_back((self.time, s.into()));
        if self.log.len() > 6 {
            self.log.pop_front();
        }
    }
    pub fn event(&mut self, e: Event) {
        self.events.push(e);
    }
    pub fn count(&self, g: usize) -> usize {
        self.bodies.iter().filter(|b| b.group == g && b.alive()).count()
    }
    pub fn node_of(&self, i: usize) -> Cell {
        self.nav.cells[self.bodies[i].node as usize]
    }
    /// 1 днём, 0 глубокой ночью.
    pub fn sun(&self) -> f32 {
        let h = self.clock;
        ((h - 5.0) / 2.0).clamp(0.0, 1.0).min(((21.5 - h) / 2.0).clamp(0.0, 1.0))
    }
    pub fn hunted(&self) -> usize {
        self.bodies.iter().filter(|b| b.mode == Mode::Chase).count()
    }

    pub fn step(&mut self, dt: f32, i: &Input) {
        if self.end.is_some() {
            return;
        }
        let dt = dt.min(0.05);
        self.time += dt;
        self.clock = (self.clock + dt / HOUR) % 24.0;
        self.budget = 70_000;
        self.waves();
        self.player(dt, i);
        self.hands(dt, i);
        self.flying(dt);
        self.hive_bodies(dt);
        self.hive_doors.iter_mut().for_each(|d| d.1 -= dt);
        while let Some(k) = self.hive_doors.iter().position(|d| d.1 <= 0.0) {
            let (c, _) = self.hive_doors.swap_remove(k);
            let busy = dist(mid(c), self.me.p) < 1.3 || self.bodies.iter().any(|b| b.alive() && dist(b.p, mid(c)) < 1.1);
            if busy {
                self.hive_doors.push((c, 0.5));
            } else if self.c.w.get(c) == B::DoorOpen {
                self.swing_door(c, B::Door);
            }
        }
        if self.me.hp <= 0.0 {
            self.end = Some(End::Taken);
        }
    }

    // ---------- Выживший ----------

    fn hits(&self, p: V3) -> bool {
        let h = if self.me.crouch { 1.25 } else { 1.75 };
        let lo = cell([p[0] - 0.3, p[1] + 0.001, p[2] - 0.3]);
        let hi = cell([p[0] + 0.3, p[1] + h, p[2] + 0.3]);
        (lo[0]..=hi[0]).any(|x| (lo[1]..=hi[1]).any(|y| (lo[2]..=hi[2]).any(|z| self.c.w.get([x, y, z]).solid())))
    }

    fn player(&mut self, dt: f32, i: &Input) {
        self.me.yaw = i.yaw;
        self.me.pitch = i.pitch;
        self.me.light = i.light;
        if self.me.crouch && !i.crouch {
            self.me.crouch = false;
            if self.hits(self.me.p) {
                self.me.crouch = true;
            }
        } else {
            self.me.crouch = i.crouch;
        }
        let wet = self.c.w.get(cell([self.me.p[0], self.me.p[1] + 0.6, self.me.p[2]])) == B::Water;
        self.me.wet = wet;
        let len = (i.go[0].powi(2) + i.go[1].powi(2)).sqrt();
        let busy = self.act.is_some();
        self.me.moving = len > 0.1 && !busy;
        let load = 1.0 - 0.14 * self.me.has(Item::Battery).min(1) as f32 - 0.07 * self.me.has(Item::Fuel).min(3) as f32;
        self.me.running = self.me.moving && i.run && !self.me.crouch && !wet && self.me.stamina > 1.0;
        let speed = load * if wet { 1.9 } else if self.me.crouch { 1.6 } else if self.me.running { 5.6 } else { 3.2 };
        let use_up = if self.me.running { -8.0 } else if wet { -3.0 } else if self.me.moving { 7.0 } else { 14.0 };
        self.me.stamina = (self.me.stamina + use_up * dt).clamp(0.0, 100.0);
        if self.me.moving {
            let (s, c) = i.yaw.sin_cos();
            let (r, f) = (i.go[0] / len.max(1.0), i.go[1] / len.max(1.0));
            let v = [(c * r - s * f) * speed * dt, (-s * r - c * f) * speed * dt];
            for a in 0..2 {
                let k = a * 2;
                let mut n = self.me.p;
                n[k] += v[a];
                if !self.hits(n) {
                    self.me.p = n;
                } else if self.me.ground || wet {
                    // На ступеньку заходит сам.
                    n[1] = (n[1] + 0.02).floor() + 1.0;
                    let mut up = self.me.p;
                    up[1] = n[1];
                    if !self.hits(n) && !self.hits(up) {
                        self.me.p = n;
                    }
                }
            }
            self.me.step += speed * dt;
            if self.me.step > if self.me.running { 2.6 } else { 1.9 } {
                self.me.step = 0.0;
                if self.me.ground && !self.me.crouch {
                    self.fx.push((Fx::Step, self.me.p));
                }
                if self.me.running {
                    self.noise(self.me.p, 14.0, "топот");
                } else if !self.me.crouch {
                    self.noise(self.me.p, 5.0, "шаги");
                }
            }
        }
        let at = cell([self.me.p[0], self.me.p[1] + 0.5, self.me.p[2]]);
        let climb = [[0, 0, 0], [0, -1, 0]].iter().any(|o| self.c.w.get([at[0] + o[0], at[1] + o[1], at[2] + o[2]]) == B::Ladder);
        if climb && !wet {
            // По лестнице: вперёд и взгляд вверх поднимают, взгляд вниз опускает.
            let up = if i.go[1] > 0.1 && !busy { if self.me.pitch > -0.45 { 2.8 } else { -2.8 } } else if i.jump { 2.8 } else if i.go[1] < -0.1 && !self.me.ground { -2.8 } else { 0.0 };
            self.me.vy = up;
        } else if wet {
            let head = self.c.w.get(cell([self.me.p[0], self.me.p[1] + 1.35, self.me.p[2]])) == B::Water;
            self.me.vy += ((if head { 2.2 } else { -0.4 }) - self.me.vy) * (dt * 4.0).min(1.0);
        } else {
            if i.jump && self.me.ground && !self.me.crouch && self.me.stamina > 8.0 {
                self.me.vy = 7.4;
                self.me.stamina -= 6.0;
            }
            self.me.vy = (self.me.vy - 22.0 * dt).max(-30.0);
        }
        let mut n = self.me.p;
        n[1] += self.me.vy * dt;
        self.me.ground = false;
        if self.hits(n) {
            if self.me.vy < 0.0 {
                self.me.ground = true;
                n[1] = n[1].ceil();
                if !self.hits(n) {
                    self.me.p = n;
                }
                if self.me.vy < -13.0 {
                    self.hurt((-self.me.vy - 13.0) * 7.0);
                    self.noise(self.me.p, 12.0, "удар о землю");
                }
            }
            self.me.vy = 0.0;
        } else {
            self.me.p = n;
        }
        // Голод, жажда, лечение покоем.
        self.me.food = (self.me.food - dt * 0.085).max(0.0);
        self.me.water = (self.me.water - dt * if self.me.running { 0.2 } else { 0.12 }).max(0.0);
        for v in [self.me.food, self.me.water] {
            if v <= 0.0 {
                self.me.hp -= dt * 0.6;
            }
        }
        if self.me.food > 40.0 && self.me.water > 40.0 {
            self.me.hp = (self.me.hp + dt * 0.12).min(100.0);
        }
        self.me.slime = (self.me.slime - dt * if wet { 20.0 } else { 1.0 }).max(0.0);
        self.me.swing = (self.me.swing - dt).max(0.0);
        self.me.hurt = (self.me.hurt - dt * 1.5).max(0.0);
    }

    pub fn hurt(&mut self, d: f32) {
        self.me.hp -= d;
        self.me.hurt = 1.0;
        self.fx.push((Fx::Hurt, self.me.p));
    }

    pub fn target(&self) -> Option<(Cell, B)> {
        let (c, _, _) = self.c.w.ray(self.me.eye(), self.me.dir(), 3.0, |b| !matches!(b, B::Air | B::Water | B::Crop))?;
        Some((c, self.c.w.get(c)))
    }
    pub fn at_car(&self, c: Cell) -> bool {
        let k = self.c.car;
        (0..2).contains(&(c[0] - k[0])) && (0..4).contains(&(c[2] - k[2])) && (0..2).contains(&(c[1] - k[1]))
    }
    /// Нижняя клетка двери.
    fn door_base(&self, c: Cell) -> Cell {
        let d = [c[0], c[1] - 1, c[2]];
        if matches!(self.c.w.get(d), B::Door | B::DoorOpen | B::Boards | B::Locked) { d } else { c }
    }
    fn swing_door(&mut self, c: Cell, b: B) {
        self.c.w.set(c, b);
        self.c.w.set([c[0], c[1] + 1, c[2]], b);
    }
    fn corpse(&self) -> Option<usize> {
        (0..self.bodies.len()).find(|&i| !self.bodies[i].alive() && dist(self.bodies[i].p, self.me.p) < 1.9)
    }

    /// Подсказка, что сделает E.
    pub fn hint(&self) -> Option<String> {
        if let Some((c, b)) = self.target() {
            if self.at_car(c) {
                for (k, (item, n)) in NEED.iter().enumerate() {
                    if self.parts[k] < *n && self.me.has(*item) > 0 {
                        return Some(format!("E: поставить: {}", item.name().to_lowercase()));
                    }
                }
                let lack: Vec<String> = NEED.iter().enumerate().filter(|(k, n)| self.parts[*k] < n.1).map(|(k, n)| format!("{} ({} из {})", n.0.name().to_lowercase(), self.parts[k], n.1)).collect();
                return Some(if lack.is_empty() { "Держите E: завести. Услышит весь квартал".into() } else { format!("Машине нужны: {}", lack.join(", ")) });
            }
            match b {
                B::Door => return Some("E: открыть.  B: заколотить".into()),
                B::DoorOpen => return Some("E: закрыть".into()),
                B::Locked => {
                    let n = self.c.flats.get(&self.door_base(c)).map_or("Дверь".into(), |n| format!("Квартира {n}"));
                    let (how, _, r) = self.lock_way();
                    return Some(format!("{n} заперта. Держите E: {how}{}", if r > 10.0 { ", будет шумно" } else { "" }));
                }
                B::Glass => return Some("Удар: разбить окно, будет шумно".into()),
                B::Boards => return Some("Держите E: снять доски".into()),
                b if b.loot() => {
                    let base = self.box_at(c)?;
                    return Some(if self.opened.contains(&base) { "Пусто".into() } else { format!("Держите E: обыскать {}", b.name()) });
                }
                _ => {}
            }
        }
        if self.me.slime < 5.0 && self.corpse().is_some() {
            return Some("Держите E: измазаться слизью, улей примет за своего".into());
        }
        None
    }
    /// Как открыть замок: способ, секунды, шум.
    fn lock_way(&self) -> (&'static str, f32, f32) {
        if self.me.has(Item::Pick) > 0 {
            ("вскрыть отмычкой", 4.0, 3.0)
        } else if self.me.has(Item::Axe) > 0 {
            ("выломать топором", 2.2, 30.0)
        } else {
            ("выбить плечом", 6.0, 24.0)
        }
    }
    /// Высокая мебель занимает две клетки, вещи лежат в нижней.
    fn box_at(&self, c: Cell) -> Option<Cell> {
        [c, [c[0], c[1] - 1, c[2]]].into_iter().find(|c| self.loot.contains_key(c))
    }

    fn hands(&mut self, dt: f32, i: &Input) {
        if let Some(it) = i.item {
            self.consume(it);
        }
        if i.throw && self.me.has(Item::Bottle) > 0 {
            self.me.bag[Item::Bottle as usize] -= 1;
            let d = self.me.dir();
            self.bottles.push(Bottle { p: self.me.eye(), v: [d[0] * 15.0, d[1] * 15.0 + 3.0, d[2] * 15.0] });
            self.fx.push((Fx::Swing, self.me.p));
        }
        if i.attack && self.me.swing <= 0.0 {
            self.attack();
        }
        let t = self.target();
        if i.board {
            if let Some((c, B::Door)) = t {
                if self.me.has(Item::Boards) > 0 {
                    let c = self.door_base(c);
                    self.me.bag[Item::Boards as usize] -= 1;
                    self.swing_door(c, B::Boards);
                    self.boards.insert(c, 40.0);
                    self.fx.push((Fx::Boards, mid(c)));
                    self.noise(mid(c), 16.0, "стук молотка");
                } else {
                    self.say("Нет досок");
                }
            }
        }
        if i.press {
            match t {
                Some((c, B::Door)) => {
                    let c = self.door_base(c);
                    self.swing_door(c, B::DoorOpen);
                    self.doors.push(c);
                    self.fx.push((Fx::Door, mid(c)));
                    self.noise(mid(c), if self.me.crouch { 2.5 } else { 6.0 }, "скрип двери");
                    return;
                }
                Some((c, B::DoorOpen)) => {
                    let c = self.door_base(c);
                    self.swing_door(c, B::Door);
                    self.doors.retain(|d| *d != c);
                    self.hive_doors.retain(|d| d.0 != c);
                    self.fx.push((Fx::Door, mid(c)));
                    return;
                }
                Some((c, _)) if self.at_car(c) => {
                    for (k, (item, n)) in NEED.iter().enumerate() {
                        if self.parts[k] < *n && self.me.has(*item) > 0 {
                            self.me.bag[*item as usize] -= 1;
                            self.parts[k] += 1;
                            self.fx.push((Fx::Loot, self.me.p));
                            self.say(format!("Готово: {}", item.name().to_lowercase()));
                            return;
                        }
                    }
                }
                _ => {}
            }
        }
        // Действия с удержанием.
        let job: Option<(Cell, &'static str, f32)> = if !i.hold {
            None
        } else {
            match t {
                Some((c, _)) if self.at_car(c) => (0..3).all(|k| self.parts[k] >= NEED[k].1).then_some((self.c.car, "Завожу", 18.0)),
                Some((c, B::Locked)) => {
                    let (how, t, _) = self.lock_way();
                    Some((self.door_base(c), how, t))
                }
                Some((c, B::Boards)) => Some((self.door_base(c), "Снимаю доски", 2.5)),
                Some((c, b)) if b.loot() => self.box_at(c).filter(|b| !self.opened.contains(b)).map(|b| (b, "Обыскиваю", 1.3)),
                _ => (self.me.slime < 5.0).then(|| self.corpse()).flatten().map(|b| (cell(self.bodies[b].p), "Мажусь слизью", 2.0)),
            }
        };
        let Some((c, what, need)) = job else {
            self.act = None;
            return;
        };
        let had = self.act.filter(|a| a.0 == c && a.1 == what).map_or(0.0, |a| a.2) + dt;
        self.act = Some((c, what, had, need));
        if what == "Завожу" {
            self.engine += dt;
            if self.engine > 1.0 {
                self.engine = 0.0;
                self.fx.push((Fx::Engine, mid(c)));
                self.noise(mid(c), 95.0, "рёв мотора");
            }
        }
        if what.starts_with("вы") && what != "вскрыть отмычкой" && (had / 1.5) as i32 != ((had - dt) / 1.5) as i32 {
            self.fx.push((Fx::Boards, mid(c)));
            self.noise(mid(c), self.lock_way().2, "удары в дверь");
        }
        if had < need {
            return;
        }
        self.act = None;
        match what {
            "Завожу" => self.end = Some(End::Won),
            "вскрыть отмычкой" => {
                // Отмычка ломается примерно раз в шесть замков.
                if self.rng.chance(0.17) {
                    self.me.bag[Item::Pick as usize] -= 1;
                    self.say("Отмычка сломалась, но замок открыт");
                }
                self.swing_door(c, B::Door);
                self.fx.push((Fx::Door, mid(c)));
            }
            "выломать топором" | "выбить плечом" => {
                self.swing_door(c, B::DoorOpen);
                self.doors.push(c);
                self.fx.push((Fx::Boards, mid(c)));
            }
            "Снимаю доски" => {
                self.boards.remove(&c);
                self.swing_door(c, B::Door);
                self.me.bag[Item::Boards as usize] += 1;
            }
            "Обыскиваю" => {
                self.opened.insert(c);
                self.fx.push((Fx::Loot, mid(c)));
                let got = self.loot.get_mut(&c).map(std::mem::take).unwrap_or_default();
                let note = self.c.notes.remove(&c);
                if got.is_empty() && note.is_none() {
                    self.say("Пусто");
                }
                if let Some(n) = note {
                    self.say("Нашли записку. J: читать");
                    self.journal.push(n);
                }
                for it in got {
                    self.me.bag[it as usize] += if it == Item::Ammo { 6 } else { 1 };
                    if matches!(it, Item::Knife | Item::Axe) && self.me.weapon.is_none() {
                        self.me.weapon = Some(it);
                    }
                    self.say(format!("Нашли: {}", it.name().to_lowercase()));
                }
            }
            _ => {
                self.me.slime = 100.0;
                self.say("От вас пахнет ульем. Не бегайте и не подходите вплотную");
            }
        }
    }

    fn consume(&mut self, it: Item) {
        if self.me.has(it) == 0 {
            return;
        }
        let m = &mut self.me;
        match it {
            Item::Can => m.food = (m.food + 40.0).min(100.0),
            Item::Water => {
                m.water = (m.water + 45.0).min(100.0);
                m.bag[Item::Bottle as usize] += 1;
            }
            Item::Bandage => m.hp = (m.hp + 25.0).min(100.0),
            Item::Medkit => m.hp = (m.hp + 70.0).min(100.0),
            Item::Knife | Item::Axe | Item::Pistol => {
                m.weapon = Some(it);
                return;
            }
            _ => return,
        }
        m.bag[it as usize] -= 1;
        let p = m.p;
        self.fx.push((if matches!(it, Item::Can | Item::Water) { Fx::Drink } else { Fx::Loot }, p));
    }

    fn attack(&mut self) {
        let (o, d) = (self.me.eye(), self.me.dir());
        let gun = self.me.weapon == Some(Item::Pistol) && self.me.has(Item::Ammo) > 0;
        let (reach, dmg, cool) = match self.me.weapon {
            Some(Item::Pistol) if gun => (45.0, 60.0, 0.35),
            Some(Item::Axe) => (2.3, 40.0, 0.75),
            Some(Item::Knife) => (1.9, 25.0, 0.45),
            _ => (1.7, 9.0, 0.5),
        };
        self.me.swing = cool;
        self.fx.push((if gun { Fx::Shot } else { Fx::Swing }, self.me.p));
        if gun {
            self.me.bag[Item::Ammo as usize] -= 1;
            self.noise(self.me.p, 90.0, "выстрел");
        } else {
            self.me.stamina = (self.me.stamina - 7.0).max(0.0);
        }
        let mut best: Option<(f32, usize)> = None;
        for (i, b) in self.bodies.iter().enumerate() {
            if !b.alive() {
                continue;
            }
            let v: V3 = [b.p[0] - o[0], b.p[1] + 1.1 - o[1], b.p[2] - o[2]];
            let along = v[0] * d[0] + v[1] * d[1] + v[2] * d[2];
            let miss = (v.iter().map(|x| x * x).sum::<f32>() - along * along).max(0.0).sqrt();
            if along > 0.0 && along < reach && miss < if gun { 0.55 } else { 0.85 } && best.is_none_or(|x| along < x.0) {
                best = Some((along, i));
            }
        }
        let wall = self.c.w.ray(o, d, reach, |b| b.solid() && b != B::Fence);
        if let Some((along, i)) = best.filter(|b| wall.is_none_or(|w| w.2 > b.0 - 0.4)) {
            let b = &mut self.bodies[i];
            // Со спины, пока тело ничего не заметило.
            let quiet = !gun && b.aware < 0.5 && self.me.weapon.is_some();
            b.hp -= if quiet { 100.0 } else { dmg };
            b.stun = 0.55;
            b.aware = b.aware.max(if quiet { 0.0 } else { 0.8 });
            let (at, dead, g) = (b.p, b.hp <= 0.0, b.group);
            self.fx.push((Fx::Hit, at));
            if dead {
                let told = self.bodies[i].told;
                self.bodies[i].mode = Mode::Dead;
                self.bodies[i].since = self.time;
                self.kills += 1;
                // Улей чувствует потерю, но без точного места, если тело не успело передать.
                self.event(Event::Silent { g, at: cell(at), told });
            }
            let _ = along;
        } else if let Some((c, _, _)) = wall {
            if self.c.w.get(c) == B::Glass {
                self.smash(c);
                self.noise(mid(c), 24.0, "звон стекла");
            }
        }
    }

    /// Окно разбито: теперь через него пролезет и человек, и улей.
    fn smash(&mut self, c: Cell) {
        for y in [c[1] - 1, c[1], c[1] + 1] {
            let k = [c[0], y, c[2]];
            if self.c.w.get(k) == B::Glass {
                self.c.w.set(k, B::Air);
            }
        }
        for _ in self.nav.open(&self.c.w, c) {
            self.links.push(1);
        }
        self.fx.push((Fx::Glass, mid(c)));
    }

    fn flying(&mut self, dt: f32) {
        let mut hit = vec![];
        for b in &mut self.bottles {
            b.v[1] -= 16.0 * dt;
            let l = b.v.iter().map(|v| v * v).sum::<f32>().sqrt();
            let d = b.v.map(|v| v / l);
            if let Some((_, prev, _)) = self.c.w.ray(b.p, d, l * dt, |b| b.solid()) {
                b.p = mid(prev);
                hit.push(b.p);
                b.v = [0.0; 3];
            } else {
                b.p = std::array::from_fn(|i| b.p[i] + b.v[i] * dt);
                if b.p[1] < 1.0 {
                    b.v = [0.0; 3];
                }
            }
        }
        self.bottles.retain(|b| b.v != [0.0; 3]);
        for p in hit {
            self.fx.push((Fx::Glass, p));
            self.noise(p, 26.0, "звон стекла");
        }
    }

    // ---------- Тела улья: только рефлексы ----------

    /// Ближайшие тела идут проверить, остальное решает агент.
    pub fn noise(&mut self, at: V3, r: f32, what: &'static str) {
        let mut near: Vec<(f32, usize)> = vec![];
        for (i, b) in self.bodies.iter().enumerate() {
            let d = dist([b.p[0], at[1], b.p[2]], at) + (b.p[1] - at[1]).abs() * 2.2;
            let k = if matches!(self.groups[b.group].task, Task::Ambush) { 1.4 } else { 1.0 };
            if b.alive() && d < r * k {
                near.push((d, i));
            }
        }
        if near.is_empty() {
            return;
        }
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        let quiet = matches!(what, "шаги" | "скрип двери");
        let Some(n) = self.nav.snap(cell(at)) else { return };
        let mut sent = 0;
        for &(d, i) in &near {
            if sent >= if r > 50.0 { 12 } else { 3 } || (quiet && d > r) {
                break;
            }
            // Слышат направление, а не точное место.
            let blur = (d * 0.12) as i32;
            let c = self.nav.cells[n as usize];
            let k = [c[0] + self.rng.range(-blur, blur + 1), c[1], c[2] + self.rng.range(-blur, blur + 1)];
            let goal = self.nav.snap(k).unwrap_or(n);
            let b = &mut self.bodies[i];
            if b.mode == Mode::Duty || matches!(b.mode, Mode::Look { lost: false, .. }) {
                b.mode = Mode::Look { at: goal, t: 6.0, lost: false };
                b.path.clear();
                b.want = Some(goal);
                b.aware = b.aware.max(0.15);
                sent += 1;
            }
        }
        if self.time - self.noise_t > 4.0 || r > 20.0 {
            self.noise_t = self.time;
            let (d, i) = near[0];
            let g = self.bodies[i].group;
            self.event(Event::Noise { what, at: cell(at), g, near: d < 8.0 });
        }
    }

    /// Насколько заметен человек: темнота, поза, слизь.
    pub fn visible(&self) -> f32 {
        let mut v = if self.me.crouch { 0.45 } else if self.me.running { 1.35 } else { 1.0 };
        let c = cell(self.me.p);
        let roof = (c[1] + 2..(c[1] + 7).min(NY)).any(|y| self.c.w.get([c[0], y, c[2]]).solid());
        let light = (0.22 + 0.78 * self.sun()) * if roof { 0.75 } else { 1.0 };
        v *= if self.me.light { light.max(0.9) } else { light };
        if self.me.wet {
            v *= 0.5;
        }
        v
    }

    /// A* по графу клеток; None, если не хватило бюджета на этот шаг.
    fn path(&mut self, a: u32, b: u32) -> Option<Vec<u32>> {
        if a == b {
            return Some(vec![]);
        }
        let goal = self.nav.cells[b as usize];
        let h = |c: Cell| ((c[0] - goal[0]).abs() + (c[2] - goal[2]).abs() + (c[1] - goal[1]).abs() * 2) as u32;
        let mut came: HashMap<u32, (u32, u32), std::hash::BuildHasherDefault<Fast>> = HashMap::default();
        let mut q = BinaryHeap::new();
        came.insert(a, (a, 0));
        q.push((std::cmp::Reverse(h(self.nav.cells[a as usize])), a));
        while let Some((_, c)) = q.pop() {
            if c == b {
                let mut out = vec![b];
                let mut k = b;
                while came[&k].0 != a {
                    k = came[&k].0;
                    out.push(k);
                }
                return Some(out);
            }
            self.budget -= 1;
            if self.budget < -60_000 {
                return None;
            }
            let g = came[&c].1 + 1;
            for n in self.nav.near[c as usize] {
                if n != NONE && came.get(&n).is_none_or(|o| g < o.1) {
                    came.insert(n, (c, g));
                    q.push((std::cmp::Reverse(g + h(self.nav.cells[n as usize])), n));
                }
            }
        }
        None
    }

    /// Маршруты стай считаются понемногу, чтобы игра не дёргалась.
    fn waves(&mut self) {
        let mut left = 90_000;
        for g in &mut self.groups {
            while left > 0 {
                let Some(c) = g.wave.pop_front() else { break };
                left -= 1;
                let k = g.flow[c as usize] + 1;
                for n in self.nav.near[c as usize] {
                    if n != NONE && g.flow.get(n as usize) == Some(&FAR) {
                        g.flow[n as usize] = k;
                        g.wave.push_back(n);
                    }
                }
            }
        }
    }

    fn hive_bodies(&mut self, dt: f32) {
        // Поле расстояний до человека для погони.
        let chased = self.bodies.iter().any(|b| b.mode == Mode::Chase);
        self.field_t -= dt;
        if chased && self.field_t <= 0.0 {
            if let Some(n) = self.nav.snap(cell(self.me.p)) {
                self.field_t = 0.2;
                if n != self.field_at || self.field.is_empty() {
                    self.field = self.nav.field(n, 90);
                    self.field_at = n;
                }
            }
        }
        let vis = self.visible();
        let me = self.me.p;
        let (eye, chest) = (self.me.eye(), [me[0], me[1] + 0.7, me[2]]);
        let (mut any_sees, mut lost_near) = (false, None);
        for i in 0..self.bodies.len() {
            if !self.bodies[i].alive() {
                continue;
            }
            // Зрение: пять раз в секунду и только рядом с человеком.
            let p = self.bodies[i].p;
            let d = dist(p, me);
            self.bodies[i].since += dt;
            if d < 48.0 && self.bodies[i].since > 0.2 {
                let k = self.bodies[i].since;
                self.bodies[i].since = 0.0;
                let from = [p[0], p[1] + 1.6, p[2]];
                let side = turn_to(self.bodies[i].yaw, yaw_to(p, me), 9.0) - self.bodies[i].yaw;
                let chase = self.bodies[i].mode == Mode::Chase;
                let far = if chase { 48.0 } else { 40.0 * vis.clamp(0.3, 1.0) };
                let sees = d < far && (side.abs() < 1.15 || d < 1.6 || (chase && side.abs() < 1.8)) && (self.c.w.sees(from, eye) || self.c.w.sees(from, chest));
                self.bodies[i].sees = sees;
                let mut rate = if sees { vis * (9.0 / d.max(2.0)).min(3.0) } else { -0.25 };
                if sees && self.me.slime > 0.0 && !chase {
                    // Своего улей не разглядывает, пока тот не бежит и не вплотную.
                    rate *= if self.me.running || self.me.swing > 0.0 { 0.8 } else if d < 2.5 { 0.35 } else { 0.03 };
                }
                let b = &mut self.bodies[i];
                b.aware = (b.aware + rate * k).clamp(0.0, 1.3);
                if sees && b.aware > 0.35 && b.mode == Mode::Duty {
                    b.turn = yaw_to(p, me);
                    b.rest = b.rest.max(0.8);
                }
                if b.aware >= 1.0 && !chase {
                    b.mode = Mode::Chase;
                    b.path.clear();
                    b.sending = 1.3;
                    self.fx.push((Fx::Spotted, p));
                }
            }
            if self.bodies[i].mode == Mode::Chase && self.bodies[i].sees && self.bodies[i].stun <= 0.0 {
                self.bodies[i].sending -= dt;
                if self.bodies[i].sending <= 0.0 {
                    any_sees = true;
                    self.bodies[i].told = true;
                }
            }
            if self.bodies[i].mode == Mode::Chase && !self.bodies[i].sees {
                lost_near = Some(i);
            }
            self.act_body(i, dt, d);
        }
        if any_sees {
            let fresh = self.time - self.seen_t;
            if fresh > 0.4 {
                let l = 1.0f32.min(fresh);
                self.seen_dir = [(me[0] - self.seen_at[0]) / l, (me[2] - self.seen_at[2]) / l];
            }
            if fresh > 12.0 {
                let g = self.bodies.iter().find(|b| b.told && b.sees && b.mode == Mode::Chase).map_or(0, |b| b.group);
                self.event(Event::Sight { g, at: cell(me), slime: self.me.slime > 0.0, gun: self.me.weapon == Some(Item::Pistol) });
            }
            if fresh > 0.4 {
                self.seen_at = me;
                self.seen_t = self.time;
            }
            // Кто рядом, бросается помогать: это рефлекс стаи, а не стратегия.
            for b in &mut self.bodies {
                if b.alive() && b.mode != Mode::Chase && dist(b.p, me) < 22.0 {
                    b.mode = Mode::Chase;
                    b.sending = 0.0;
                    b.aware = 1.0;
                    b.path.clear();
                }
            }
        } else if lost_near.is_some() && self.time - self.seen_t > 2.5 && self.bodies.iter().all(|b| b.mode != Mode::Chase || !b.sees) {
            let told = self.bodies.iter().any(|b| b.mode == Mode::Chase && b.told);
            let at = if told { self.seen_at } else { me };
            let n = self.nav.snap(cell(at)).unwrap_or(0);
            let spots = self.around(n, 30, 4);
            let mut k = 0;
            for b in &mut self.bodies {
                if b.mode == Mode::Chase {
                    let goal = spots[k % spots.len()];
                    k += 1;
                    b.mode = Mode::Look { at: goal, t: 9.0, lost: true };
                    b.want = Some(goal);
                    b.path.clear();
                    b.told = false;
                }
            }
            if told {
                self.event(Event::Lost { at: cell(at), dir: self.seen_dir });
                self.seen_t = -999.0;
            }
        }
        self.evidence();
        for i in 0..self.bodies.len() {
            for j in i + 1..self.bodies.len() {
                let (a, b) = (&self.bodies[i], &self.bodies[j]);
                let v = [a.p[0] - b.p[0], a.p[2] - b.p[2]];
                let l = v[0] * v[0] + v[1] * v[1];
                if l < 0.36 && (a.p[1] - b.p[1]).abs() < 1.0 && a.alive() && b.alive() {
                    let l = l.sqrt().max(0.05);
                    for (n, s) in [(i, 1.0), (j, -1.0)] {
                        for a in 0..2 {
                            let o = &mut self.bodies[n].off[a];
                            *o = (*o + s * v[a] / l * dt * 0.8).clamp(-0.3, 0.3);
                        }
                    }
                }
            }
        }
    }

    /// Раз в секунду тела замечают открытые двери и выпотрошенные ящики.
    fn evidence(&mut self) {
        let tick = (self.time * 20.0) as usize;
        for i in (0..self.bodies.len()).filter(|i| (i + tick) % 20 == 0) {
            if !self.bodies[i].alive() {
                continue;
            }
            let p = self.bodies[i].p;
            let from = [p[0], p[1] + 1.6, p[2]];
            let see = |g: &Self, c: Cell| {
                let m = mid(c);
                dist(m, p) < 9.0 && (m[1] - p[1]).abs() < 2.5 && {
                    let l = dist([m[0], m[1] + 0.5, m[2]], from);
                    let d = std::array::from_fn(|a| ([m[0], m[1] + 0.5, m[2]][a] - from[a]) / l);
                    g.c.w.ray(from, d, l - 0.9, |b| !b.clear()).is_none()
                }
            };
            let g = self.bodies[i].group;
            if let Some(k) = (0..self.doors.len()).find(|&k| see(self, self.doors[k])) {
                let c = self.doors.swap_remove(k);
                self.hive_doors.push((c, 3.0));
                self.event(Event::Trace { g, at: c, what: "открытая дверь, улей такие закрывает" });
            }
            if let Some(&c) = self.opened.iter().find(|c| see(self, **c)) {
                self.opened.remove(&c);
                self.event(Event::Trace { g, at: c, what: "выпотрошенный ящик" });
            }
            if self.parts.iter().sum::<u32>() > 0 && see(self, self.c.car) && self.rng.chance(0.2) {
                self.event(Event::Trace { g, at: self.c.car, what: "машина, которую кто-то чинит" });
            }
        }
    }

    fn act_body(&mut self, i: usize, dt: f32, d: f32) {
        let b = &mut self.bodies[i];
        b.speed = 0.0;
        if b.hit > 0.0 {
            // Замах: ударит, если человек не отскочил.
            b.hit -= dt;
            if b.hit <= 0.0 && b.stun <= 0.0 && d < 1.75 {
                self.hurt(11.0);
            }
            return;
        }
        if b.stun > 0.0 {
            b.stun -= dt;
            return;
        }
        let run = match b.mode {
            Mode::Chase => {
                b.yaw = turn_to(b.yaw, yaw_to(b.p, self.me.p), dt * 9.0);
                if d < 1.45 && b.sees {
                    b.hit = 0.5;
                    return;
                }
                let k = self.field.get(b.node as usize).copied().unwrap_or(FAR);
                if k == FAR {
                    // Человек недосягаем: идёт к месту, где его видели.
                    if b.path.is_empty() {
                        b.want = self.nav.snap(cell(self.seen_at));
                    }
                } else {
                    let near = self.nav.near[b.node as usize];
                    let next = near.into_iter().filter(|&n| n != NONE).min_by_key(|&n| self.field[n as usize]);
                    b.path.clear();
                    b.want = None;
                    if let Some(n) = next.filter(|&n| self.field[n as usize] < k) {
                        b.path.push(n);
                    }
                }
                4.35
            }
            Mode::Look { at, t, lost } => {
                if b.path.is_empty() && b.want.is_none() {
                    b.yaw += (self.time * 0.9 + i as f32).sin() * dt * 1.8;
                    if t <= 0.0 {
                        b.mode = Mode::Duty;
                        b.rest = 0.5;
                    } else {
                        b.mode = Mode::Look { at, t: t - dt, lost };
                    }
                    return;
                }
                if lost { 4.2 } else { 2.6 }
            }
            Mode::Duty => {
                if b.path.is_empty() && b.want.is_none() {
                    b.rest -= dt;
                    b.yaw = turn_to(b.yaw, b.turn, dt * 2.5);
                    if b.rest <= 0.0 {
                        self.duty(i);
                    }
                    return;
                }
                if matches!(self.groups[b.group].task, Task::Rest | Task::Guard) { 1.4 } else { 2.9 }
            }
            Mode::Dead => return,
        };
        let b = &self.bodies[i];
        if b.path.is_empty() {
            let (a, Some(w)) = (b.node, b.want) else { return };
            let (from, to) = (self.nav.cells[a as usize], self.nav.cells[w as usize]);
            let far = (from[0] - to[0]).abs() + (from[2] - to[2]).abs() > 70;
            if far && b.mode == Mode::Duty {
                let g = b.group;
                if self.groups[g].flow.is_empty() {
                    let s = self.groups[g].spots[0];
                    let mut f = vec![FAR; self.nav.cells.len()];
                    f[s as usize] = 0;
                    self.groups[g].flow = f;
                    self.groups[g].wave = VecDeque::from([s]);
                }
                if self.groups[g].flow.get(a as usize).is_none_or(|&v| v == FAR) && !self.groups[g].wave.is_empty() {
                    return;
                }
                let flow = &self.groups[g].flow;
                let at = |n: u32| flow.get(n as usize).copied().unwrap_or(FAR);
                let (mut k, mut p) = (a, vec![]);
                for _ in 0..14 {
                    let n = self.nav.near[k as usize].into_iter().filter(|&n| n != NONE).min_by_key(|&n| at(n));
                    match n.filter(|&n| at(n) < at(k)) {
                        Some(n) => p.push(n),
                        None => break,
                    }
                    k = p[p.len() - 1];
                }
                if p.len() > 3 {
                    p.reverse();
                    self.bodies[i].path = p;
                    return;
                }
            }
            if self.budget > 0 {
                let r = self.path(a, w);
                let b = &mut self.bodies[i];
                b.want = None;
                b.path = r.unwrap_or_default();
            }
            return;
        }
        // Шаг к следующей клетке.
        let b = &mut self.bodies[i];
        let next = b.path[b.path.len() - 1];
        let c = self.nav.cells[next as usize];
        let block = self.c.w.get(c);
        if matches!(block, B::Boards | B::Locked) {
            b.walk += dt * 6.0;
            let hp = self.boards.entry(c).or_insert(16.0);
            let old = *hp;
            *hp -= dt * 2.2;
            if *hp <= 0.0 {
                self.boards.remove(&c);
                self.swing_door(c, B::DoorOpen);
                self.hive_doors.push((c, 4.0));
                self.fx.push((Fx::Glass, mid(c)));
            } else if (old / 2.0) as i32 != (*hp / 2.0) as i32 {
                self.fx.push((Fx::Boards, mid(c)));
            }
            return;
        }
        if block == B::Door {
            self.swing_door(c, B::DoorOpen);
            self.hive_doors.push((c, 1.6));
            if d < 14.0 {
                self.fx.push((Fx::Door, mid(c)));
            }
        }
        let b = &mut self.bodies[i];
        let door = matches!(block, B::Door | B::DoorOpen);
        let k = if door { 0.0 } else { 1.0 };
        let to = [c[0] as f32 + 0.5 + b.off[0] * k, c[1] as f32, c[2] as f32 + 0.5 + b.off[1] * k];
        let v = [to[0] - b.p[0], to[2] - b.p[2]];
        let l = (v[0] * v[0] + v[1] * v[1]).sqrt();
        let s = run * dt;
        b.speed = run;
        b.walk += s * 2.4;
        if b.mode != Mode::Chase || !b.sees {
            b.yaw = turn_to(b.yaw, (-v[0]).atan2(-v[1]), dt * 8.0);
        }
        if l <= s.max(0.05) {
            b.p = [to[0], b.p[1], to[2]];
            b.node = next;
            b.path.pop();
        } else {
            b.p[0] += v[0] / l * s;
            b.p[2] += v[1] / l * s;
        }
        let dy = to[1] - b.p[1];
        b.p[1] += dy.clamp(-s * 1.6, s * 1.6);
        if b.path.is_empty() {
            b.p[1] = to[1];
        }
    }

    /// Тело без дела берёт следующую точку из задания своей стаи.
    fn duty(&mut self, i: usize) {
        let g = self.bodies[i].group;
        let p = self.bodies[i].p;
        let id = self.bodies[..i].iter().filter(|b| b.group == g).count();
        let spots = self.groups[g].spots.clone();
        if spots.is_empty() {
            self.bodies[i].rest = 3.0;
            return;
        }
        let r = self.rng.f();
        let (goal, rest, turn) = match &mut self.groups[g].task {
            Task::Rest => {
                if r < 0.6 {
                    self.bodies[i].rest = 4.0 + r * 8.0;
                    self.bodies[i].turn = r * 21.0;
                    return;
                }
                (spots[(r * 9973.0) as usize % spots.len()], 5.0 + r * 5.0, r * 21.0)
            }
            Task::Guard => (spots[(r * 9973.0) as usize % spots.len()], 2.0 + r * 4.0, r * 21.0),
            Task::Go => (spots[(id * 3) % spots.len()], 1.0, r * 21.0),
            Task::Ambush | Task::Surround => {
                let s = spots[id * spots.len() / PER.max(id + 1) % spots.len()];
                let c = self.nav.cells[s as usize];
                let place = self.groups[g].place.map(|k| self.c.places[k].r);
                let look = match place {
                    Some(r) if matches!(self.groups[g].task, Task::Surround) => yaw_to(mid(c), [(r.x0 + r.x1) as f32 / 2.0, 0.0, (r.z0 + r.z1) as f32 / 2.0]),
                    _ => r * 21.0,
                };
                if self.bodies[i].node == s {
                    self.bodies[i].rest = 3.0;
                    self.bodies[i].turn = look + r - 0.5;
                    return;
                }
                (s, 0.5, look)
            }
            Task::Search { left, .. } => {
                // Ближайшая неосмотренная точка; этаж важнее расстояния по плоскости.
                let cells = &self.nav.cells;
                let best = left.iter().enumerate().min_by_key(|(_, n)| {
                    let c = cells[**n as usize];
                    ((c[0] as f32 - p[0]).abs() + (c[2] as f32 - p[2]).abs()) as i32 + (c[1] - p[1] as i32).abs() * 5 + ((id as i32 * 7 + **n as i32) % 5)
                });
                match best {
                    Some((k, _)) => (left.swap_remove(k), 0.7, r * 21.0),
                    None => {
                        self.bodies[i].rest = 2.0;
                        return;
                    }
                }
            }
        };
        let b = &mut self.bodies[i];
        b.want = Some(goal);
        b.rest = rest;
        b.turn = turn;
    }

    /// Стая выполнила приказ: сообщить агенту один раз.
    pub fn progress(&mut self) {
        for g in 0..self.groups.len() {
            if self.groups[g].arrived || self.count(g) == 0 {
                continue;
            }
            let busy = self.bodies.iter().any(|b| b.group == g && b.alive() && b.mode != Mode::Duty);
            let mine: Vec<&Body> = self.bodies.iter().filter(|b| b.group == g && b.alive()).collect();
            let still = mine.iter().filter(|b| b.path.is_empty() && b.want.is_none()).count() * 3 >= mine.len() * 2;
            let done = match &self.groups[g].task {
                Task::Search { left, .. } => left.is_empty() && still && !busy,
                _ => {
                    let c = self.groups[g].spots.first().map(|&n| mid(self.nav.cells[n as usize]));
                    c.is_some_and(|c| mine.iter().filter(|b| dist(b.p, c) < 26.0).count() * 3 >= mine.len() * 2) && still
                }
            };
            if done {
                self.groups[g].arrived = true;
                let what = self.groups[g].what.clone();
                let search = matches!(self.groups[g].task, Task::Search { .. });
                self.event(Event::Done { g, what, search });
                if search {
                    self.groups[g].task = Task::Guard;
                }
            }
        }
    }

    pub fn order(&mut self, g: usize, task: Task, what: String, spots: Vec<u32>, place: Option<usize>) {
        self.groups[g] = Group::new(task, what, spots, place, false);
        for b in self.bodies.iter_mut().filter(|b| b.group == g && b.mode == Mode::Duty) {
            b.path.clear();
            b.want = None;
            b.rest = self.rng.f() * 0.6;
        }
    }
}

/// Быстрый хеш для номеров клеток.
#[derive(Default)]
struct Fast(u64);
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
        self.0 = (x as u64).wrapping_mul(0x9E3779B97F4A7C15);
    }
}
