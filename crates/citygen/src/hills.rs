//! Рельеф внутри города (G-05): верхний город и нижний, склоны улиц, овраг, лестницы и подпорные стены.
//!
//! Город строится на ровном месте, а рельеф ложится последним: каждый столбец целиком поднимается на свою высоту
//! (`World::level`). Поэтому дома, мебель и записки о холмах не знают.
//!
//! Высоты считает одна функция: сначала задумка, где город выше, а где ниже, потом самая высокая поверхность, которая
//! нигде не выше задумки и нигде не круче позволенного. Дом с отмосткой, машина и куча хлама стоят ровно, улица
//! поднимается полого, двор круче, пешеходная улица и кромка верхнего города круче всего. У реки, у объездной и у
//! рельсов высоты нет, поэтому мосты, шоссе и всё за городом рельефа не замечают.
use crate::city::*;
use crate::roads::*;
use world::*;

/// Долей высоты в одной клетке.
const UNIT: u16 = 60;
/// Насколько соседние клетки могут разойтись: улица, переулок, двор, лестница и откос.
const ROAD: u16 = UNIT / 5;
const LANE: u16 = UNIT / 4;
const YARD: u16 = UNIT / 3;
const STEEP: u16 = UNIT;
/// Самый высокий холм.
const TOP: f32 = 11.0;
/// Половина ширины оврага и его глубина.
const GULLY: f32 = 8.5;
const DEEP: i32 = 6;
/// Стена ставится там, где откос не ниже этого.
const WALL: i32 = 3;
const SIDES: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

fn at(x: i32, z: i32) -> usize {
    (z * NX + x) as usize
}

/// Что стоит в столбце ровного города.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Load {
    /// Земля, покрытие, трава, забор, одинокий столб.
    Bare,
    /// Машина, лавка, куча: стоит ровно, но сама по себе.
    Thing,
    /// Дом, подвал, вода: ровно вместе с клеткой вокруг.
    House,
    /// Крона или фонарь над пустой землёй: держится за свой ствол.
    Crown,
}

/// Растёт или стоит столбиком: земля под ним может идти уступом.
fn light(b: B) -> bool {
    matches!(b, B::Air | B::Leaves | B::Pine | B::Log | B::Fence | B::Iron | B::Picket | B::Profile | B::Hedge | B::Flowers | B::Crop | B::Post | B::Lamp | B::Candle)
}
fn soil(b: B) -> bool {
    matches!(b, B::Dirt | B::Sand | B::Concrete | B::Grass | B::Moss)
}
fn load(c: &[B; NY as usize], built: bool) -> Load {
    let g = G as usize;
    if built || c[1..g].iter().any(|b| !soil(*b)) || c[g].pass() || c[g] == B::Water {
        return Load::House;
    }
    let up = &c[g + 1..];
    match up.iter().rposition(|b| !light(*b)) {
        Some(y) if y >= 3 => Load::House,
        Some(_) => Load::Thing,
        None if up[0] == B::Air && up.iter().any(|b| *b != B::Air) => Load::Crown,
        None => Load::Bare,
    }
}

/// Задуманный овраг: ось от верхнего края города к реке.
#[derive(Clone, Default)]
pub(crate) struct Gully {
    pub line: Vec<[f32; 2]>,
    /// Расстояние до оси для клеток оврага, у остальных бесконечность. Пусто — оврага нет.
    pub off: Vec<f32>,
}
impl Gully {
    pub fn has(&self, x: i32, z: i32) -> bool {
        inside([x, 0, z]) && self.off.get(at(x, z)).is_some_and(|d| *d < GULLY)
    }
}

impl City {
    /// Место под овраг: полоса, которую кварталы обойдут, а улицы пересекут насыпями. Есть не в каждом городе.
    pub(crate) fn gully(&self, plan: &Plan) -> Gully {
        let mut r = Rng::new(self.r.0 ^ 0x6_0117);
        if !r.chance(0.6) {
            return Gully::default();
        }
        let (lo, hi, k) = (self.size.lo(), self.size.hi(), self.size.scale());
        for _ in 0..24 {
            let west = r.chance(0.5);
            let (z0, z1) = (r.range(lo + 90, hi - 90) as f32, r.range(lo + 90, hi - 90) as f32);
            let mouth = self.river[z1 as usize] as f32 + if west { -(RW as f32) - 24.0 } else { RW as f32 + 24.0 };
            let head = if west { lo as f32 + 46.0 } else { hi as f32 - 46.0 };
            if (mouth - head).abs() < 110.0 * k || (z1 - z0).abs() > (mouth - head).abs() * 0.8 {
                continue;
            }
            let (p, wave) = (r.f() * 6.3, 7.0 + r.f() * 9.0);
            let n = ((mouth - head).abs() / 2.0) as i32;
            let line: Vec<[f32; 2]> = (0..=n)
                .map(|i| {
                    let t = i as f32 / n as f32;
                    [head + (mouth - head) * t, z0 + (z1 - z0) * t + wave * (math::sin(t * 9.0 + p) - math::sin(p)) * (4.0 * t * (1.0 - t)).min(1.0)]
                })
                .collect();
            // Подальше от площади и бульварного кольца, и чтобы место было в городе и на суше.
            let core = self.core;
            let clear = line.iter().all(|q| {
                let (x, z) = (q[0] as i32, q[1] as i32);
                gap(*q, [core.0 as f32, core.1 as f32]) > (RING + 22.0) * k && plan.inner(x, z) && !self.wet(x, z, 20)
            });
            // Вдоль улицы овраг не идёт, только поперёк.
            let along = line.iter().filter(|q| plan.part(q[0] as i32, q[1] as i32) != Part::None).count();
            if !clear || along * 4 > line.len() {
                continue;
            }
            let mut off = vec![f32::MAX; (NX * NZ) as usize];
            let n = GULLY.ceil() as i32 + 1;
            for q in &line {
                for z in q[1] as i32 - n..=q[1] as i32 + n {
                    for x in q[0] as i32 - n..=q[0] as i32 + n {
                        let d = gap([x as f32 + 0.5, z as f32 + 0.5], *q);
                        off[at(x, z)] = off[at(x, z)].min(d);
                    }
                }
            }
            return Gully { line, off };
        }
        Gully::default()
    }

    /// По склонам оврага растут деревья.
    pub(crate) fn thicket(&mut self) {
        let own = Rng::new(self.r.0 ^ 0x7E_E5);
        let keep = std::mem::replace(&mut self.r, own);
        for q in self.gully.line.clone().iter().step_by(2) {
            if !self.r.chance(0.5) {
                continue;
            }
            let (x, z) = (q[0] as i32 + self.r.range(-7, 8), q[1] as i32 + self.r.range(-7, 8));
            // Посередине оврага тропа.
            if self.gully.has(x, z) && self.gully.off[at(x, z)] > 3.0 && self.free(Rect::new(x - 1, z - 1, x + 1, z + 1)) && self.plan.part(x, z) == Part::None {
                self.tree(x, z);
            }
        }
        self.r = keep;
    }

    /// Задумка: на сколько клеток город здесь поднялся бы, если бы склоны могли быть любыми.
    fn wish(&self, r: &mut Rng) -> Vec<f32> {
        let p: [f32; 8] = std::array::from_fn(|_| r.f() * 6.3);
        // Верхний город на том берегу, где центр: река подмывает его высокий берег. На другом берегу пологие холмы.
        let high = r.range(8, TOP as i32 + 1) as f32;
        let low = r.range(4, 8) as f32;
        let brow = 58.0 + r.f() * 26.0;
        let (lo, hi) = (self.size.lo(), self.size.hi());
        let west = self.core.0 < self.river[self.core.1 as usize];
        let mut out = vec![0.0; (NX * NZ) as usize];
        for z in lo.max(0)..hi {
            for x in lo..hi {
                let (a, b) = (x as f32, z as f32);
                let far = (x - self.river[z as usize]).abs() as f32;
                let wave = math::sin(b * 0.031 + p[0]) * 14.0 + math::sin(b * 0.013 + a * 0.011 + p[1]) * 16.0;
                let roll = math::sin(a * 0.027 + p[2]) * math::cos(b * 0.023 + p[3]) + 0.5 * math::sin((a + b) * 0.035 + p[4]);
                let h = if (x < self.river[z as usize]) == west {
                    // Терраса у реки, кромка, верхний город.
                    let edge = ((far - brow - wave) / 10.0).clamp(0.0, 1.0);
                    2.0 + (high - 2.0 + roll * 1.6) * edge
                } else {
                    low * (0.6 + 0.55 * roll) + 1.0
                };
                // Склоны оврага высокие, иначе его не видно.
                out[at(x, z)] = h.clamp(0.0, TOP);
            }
        }
        for q in self.gully.line.iter().step_by(6) {
            for z in q[1] as i32 - 34..=q[1] as i32 + 34 {
                for x in q[0] as i32 - 34..=q[0] as i32 + 34 {
                    let d = gap([x as f32, z as f32], *q);
                    if inside([x, 0, z]) && d < 34.0 {
                        let i = at(x, z);
                        out[i] = f32::max(out[i], (DEEP as f32 + 2.0) * ((34.0 - d) / 12.0).min(1.0));
                    }
                }
            }
        }
        out
    }

    /// Поднимает город на холмы. Зовётся последним: дальше все клетки города уже на своей высоте.
    pub(crate) fn hills(&mut self) {
        let n = (NX * NZ) as usize;
        let (lo, hi) = (self.size.lo() - 4, self.size.hi() + 4);
        let mut r = Rng::new(self.r.0 ^ 0x4111);
        let mut wish = self.wish(&mut r);
        let columns: Vec<(i32, i32)> = (lo..hi).flat_map(|z| (lo..hi).map(move |x| (x, z))).collect();

        // Что где стоит.
        let mut kind = vec![Load::Bare; n];
        let mut top = vec![0i32; n];
        for &(x, z) in &columns {
            let c = self.w.column(x, z);
            kind[at(x, z)] = load(&c, self.built[at(x, z)]);
            top[at(x, z)] = c.iter().rposition(|b| *b != B::Air).unwrap_or(0) as i32;
        }
        // Дом стоит ровно вместе с клеткой вокруг: у двери нет ступени, у окна нет земли выше подоконника.
        let mut flat = vec![false; n];
        for &(x, z) in &columns {
            let around = |flat: &mut [bool]| (-1..=1).for_each(|a| (-1..=1).for_each(|b| flat[at(x + a, z + b)] = true));
            match kind[at(x, z)] {
                Load::House => around(&mut flat),
                // К ящику и багажнику подходят по ровному, иначе рука упрётся в землю.
                Load::Thing if (1..4).any(|y| self.w.get([x, G + y, z]).loot()) => around(&mut flat),
                Load::Thing => flat[at(x, z)] = true,
                _ => {}
            }
        }
        for p in &self.places {
            let q = p.r;
            if q.x0 > lo && q.x1 < hi && q.z0 > lo && q.z1 < hi {
                (q.z0 - 1..=q.z1 + 1).for_each(|z| (q.x0 - 1..=q.x1 + 1).for_each(|x| flat[at(x, z)] = true));
            }
        }
        // Где высоты нет и насколько круто можно.
        let mut step = vec![STEEP; n];
        for &(x, z) in &columns {
            let i = at(x, z);
            let road = (self.plan.part[i] != Part::None).then(|| self.plan.roads[self.plan.owner[i] as usize].way);
            let edge = !self.plan.inner(x, z) || self.wet(x, z, 5) || road == Some(Way::Bank);
            if edge {
                wish[i] = 0.0;
            }
            // Самые высокие дома стоят ниже: над крышей ещё нужен воздух.
            wish[i] = wish[i].min((NY - 3 - top[i]).max(0) as f32);
            step[i] = match (self.plan.part[i], road) {
                (Part::None, _) => if self.gully.has(x, z) { UNIT / 6 } else { YARD },
                (Part::Square, _) => ROAD,
                (_, Some(Way::Foot)) => UNIT / 2,
                (_, Some(Way::Lane | Way::Dirt)) => LANE,
                _ => ROAD,
            };
        }
        // Кромка верхнего города: здесь двор обрывается откосом, на нём потом встанут стены.
        for &(x, z) in &columns {
            let i = at(x, z);
            if self.plan.part[i] == Part::None && step[i] == YARD {
                let k = 7;
                let near = [wish[i - k], wish[i + k], wish[i - k * NX as usize], wish[i + k * NX as usize]];
                if near.iter().fold(0.0f32, |m, v| m.max((v - wish[i]).abs())) > 2.4 {
                    step[i] = STEEP;
                }
            }
        }
        let level = settle(&wish, &flat, &step, lo, hi);
        let level = self.dig(level, &flat, lo, hi);
        let (level, walls) = self.shore_up(level, &flat, &kind, lo, hi);
        self.lift(level, &kind, &walls, lo, hi);
    }

    /// Овраг: дно ниже краёв, склоны земляные, под улицей и под домом земля остаётся.
    fn dig(&self, mut level: Vec<u8>, flat: &[bool], lo: i32, hi: i32) -> Vec<u8> {
        if self.gully.off.is_empty() {
            return level;
        }
        let open = |x: i32, z: i32| self.gully.has(x, z) && self.plan.part(x, z) == Part::None && !flat[at(x, z)];
        let shut: Vec<bool> = (0..NX * NZ).map(|i| !open(i % NX, i / NX)).collect();
        let rim = crate::city::spread_from(&shut, 30);
        for z in lo..hi {
            for x in lo..hi {
                let i = at(x, z);
                if rim[i] > 0 {
                    level[i] = level[i].saturating_sub((rim[i] as i32).min(DEEP) as u8);
                }
            }
        }
        // Склон везде такой, что по нему выйдет и человек, и тело.
        for _ in 0..4 {
            for z in lo + 1..hi - 1 {
                for x in lo + 1..hi - 1 {
                    let i = at(x, z);
                    if rim[i] > 0 {
                        let low = SIDES.iter().map(|(a, b)| level[at(x + a, z + b)]).min().unwrap_or(0);
                        level[i] = level[i].min(low + 1);
                    }
                }
            }
        }
        level
    }

    /// Откосы у домов и улиц становятся подпорными стенами, через каждые два десятка клеток остаётся лестница.
    /// Возвращает высоты и клетки, где стоит стена или лежит ступень.
    fn shore_up(&self, mut level: Vec<u8>, flat: &[bool], kind: &[Load], lo: i32, hi: i32) -> (Vec<u8>, Map<u32, Work>) {
        let was = level.clone();
        let mut works: Map<u32, Work> = Map::default();
        let soft = |x: i32, z: i32| self.plan.part(x, z) == Part::None && !flat[at(x, z)] && kind[at(x, z)] == Load::Bare && !self.gully.has(x, z) && self.w.get([x, G + 1, z]) == B::Air;
        for along in [true, false] {
            for v in lo + 2..hi - 2 {
                let mut u = lo + 2;
                while u < hi - 2 {
                    let c = |u: i32| if along { (u, v) } else { (v, u) };
                    let h = |u: i32| was[at(c(u).0, c(u).1)] as i32;
                    // Подъём в одну сторону по клетке на шаг.
                    let sign = h(u + 1) - h(u);
                    let mut e = u;
                    while sign != 0 && e < hi - 3 && h(e + 1) - h(e) == sign {
                        e += 1;
                    }
                    if e - u >= WALL {
                        let slope: Vec<(i32, i32)> = if sign > 0 { (u + 1..e).map(c).collect() } else { (u + 1..e).rev().map(c).collect() };
                        let high = h(u).max(h(e)) as u8;
                        if slope.iter().all(|&(x, z)| soft(x, z) && !works.contains_key(&(at(x, z) as u32))) {
                            let stairs = v.rem_euclid(22) < 3;
                            for &(x, z) in &slope {
                                let i = at(x, z);
                                if stairs {
                                    works.insert(i as u32, Work::Step);
                                } else {
                                    level[i] = high;
                                    works.insert(i as u32, Work::Fill);
                                }
                            }
                        }
                    }
                    u = e.max(u + 1);
                }
            }
        }
        // Щель между стенами засыпается: из неё не выбраться.
        for z in lo + 1..hi - 1 {
            for x in lo + 1..hi - 1 {
                let low = SIDES.iter().map(|(a, b)| level[at(x + a, z + b)]).min().unwrap_or(0);
                if low > level[at(x, z)] + 1 && soft(x, z) {
                    level[at(x, z)] = low;
                    works.insert(at(x, z) as u32, Work::Fill);
                }
            }
        }
        // Где насыпь обрывается, там стена с перилами.
        for (&i, work) in works.iter_mut().filter(|w| *w.1 == Work::Fill) {
            let (x, z) = (i as i32 % NX, i as i32 / NX);
            if SIDES.iter().any(|(a, b)| level[at(x + a, z + b)] + 1 < level[i as usize]) {
                *work = Work::Wall;
            }
        }
        (level, works)
    }

    /// Поднимает столбцы и всё, что город помнит о клетках.
    fn lift(&mut self, level: Vec<u8>, kind: &[Load], works: &Map<u32, Work>, lo: i32, hi: i32) {
        let old = self.w.clone();
        for z in lo..hi {
            for x in lo..hi {
                let i = at(x, z);
                let h = level[i] as i32;
                let c = old.column(x, z);
                // Крона поднимается со своим стволом, а не с землёй под ней.
                let up = if kind[i] == Load::Crown { self.stem(&old, &level, x, z).unwrap_or(h) } else { h };
                if h == 0 && up == 0 {
                    continue;
                }
                let split = if kind[i] == Load::Crown { G + 1 } else { NY };
                for y in 0..NY {
                    let from = |h: i32| y - h;
                    let b = if from(h) < 0 {
                        // Насыпь: земля, глубже камень, чтобы её не копали.
                        c[0]
                    } else if from(h) < split {
                        c[from(h) as usize]
                    } else if from(up) >= split {
                        c[from(up).min(NY - 1) as usize]
                    } else {
                        B::Air
                    };
                    self.w.put(x, y, z, b);
                }
            }
        }
        for (&i, work) in works {
            let (x, z) = (i as i32 % NX, i as i32 / NX);
            let h = G + level[i as usize] as i32;
            match work {
                Work::Step => self.w.put(x, h, z, B::Stair),
                Work::Wall => {
                    (G..=h).for_each(|y| self.w.put(x, y, z, B::Concrete));
                    self.w.put(x, h + 1, z, B::Fence);
                }
                Work::Fill => {}
            }
        }
        let rise = |c: Cell| [c[0], c[1] + if inside([c[0], 0, c[2]]) { level[at(c[0], c[2])] as i32 } else { 0 }, c[2]];
        for b in &mut self.boxes {
            b.0 = rise(b.0);
        }
        self.flats = self.flats.iter().map(|(c, n)| (rise(*c), *n)).collect();
        self.notes = std::mem::take(&mut self.notes).into_iter().map(|(c, (text, about))| (rise(c), (text, about.map(rise)))).collect();
        for c in self.bridges.iter_mut().chain(&mut self.nests).chain(&mut self.gates).chain([&mut self.start, &mut self.car]) {
            *c = rise(*c);
        }
        self.spans.iter_mut().for_each(|s| s.0 = rise(s.0));
        self.fittings.iter_mut().for_each(|f| f.1 = rise(f.1));
        self.cars.iter_mut().for_each(|a| a.at = rise(a.at));
        self.events.iter_mut().for_each(|e| e.1 = rise(e.1));
        self.w.raise(level);
    }

    /// Высота земли у ближайшего ствола или столба не дальше трёх клеток.
    fn stem(&self, old: &World, level: &[u8], x: i32, z: i32) -> Option<i32> {
        (0..=3i32).flat_map(|r| (-r..=r).flat_map(move |a| (-r..=r).map(move |b| (a, b))).filter(move |(a, b)| a.abs().max(b.abs()) == r)).find(|(a, b)| matches!(old.get([x + a, G + 1, z + b]), B::Log | B::Post)).map(|(a, b)| level[at(x + a, z + b)] as i32)
    }
}

/// Что сделали с клеткой откоса.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Work {
    /// Клетка стены, сверху перила.
    Wall,
    /// Засыпано за стеной.
    Fill,
    /// Ступень.
    Step,
}

/// Самая высокая поверхность не выше задумки и не круче позволенного; ровные места постоянны.
/// Обход от низких клеток к высоким: высота в долях клетки, соседняя выше не больше чем на шаг круче из двух.
fn settle(wish: &[f32], flat: &[bool], step: &[u16], lo: i32, hi: i32) -> Vec<u8> {
    let n = (NX * NZ) as usize;
    let mut h = vec![u16::MAX; n];
    let mut todo: Vec<Vec<u32>> = vec![vec![]; TOP as usize * UNIT as usize + 1];
    for z in lo..hi {
        for x in lo..hi {
            let edge = x == lo || z == lo || x == hi - 1 || z == hi - 1;
            let v = if edge { 0 } else { (wish[at(x, z)] * UNIT as f32) as u16 };
            h[at(x, z)] = v;
            todo[v as usize].push(at(x, z) as u32);
        }
    }
    for v in 0..todo.len() {
        let mut k = 0;
        while k < todo[v].len() {
            let i = todo[v][k] as usize;
            k += 1;
            if h[i] as usize != v {
                continue;
            }
            let (x, z) = (i as i32 % NX, i as i32 / NX);
            for (a, b) in SIDES.into_iter().chain([(1, 1), (1, -1), (-1, 1), (-1, -1)]) {
                let (p, q) = (x + a, z + b);
                if p < lo || p >= hi || q < lo || q >= hi {
                    continue;
                }
                let j = at(p, q);
                let slant = a != 0 && b != 0;
                let cost = if flat[i] && flat[j] { if slant { continue } else { 0 } } else { step[i].max(step[j]) * if slant { 7 } else { 5 } / 5 };
                let to = v as u16 + cost;
                if to < h[j] {
                    h[j] = to;
                    todo[to as usize].push(j as u32);
                }
            }
        }
    }
    h.into_iter().map(|v| if v == u16::MAX { 0 } else { (v / UNIT) as u8 }).collect()
}

/// Цифры о рельефе: то, что требует G-05.
#[derive(Clone, Copy, Debug, Default)]
pub struct Relief {
    /// Разница между самой высокой и самой низкой улицей города.
    pub drop: i32,
    /// Клеток подпорных стен и ступеней под открытым небом.
    pub walls: usize,
    pub steps: usize,
    /// Клеток земли ниже края оврага на четыре блока и больше.
    pub gully: usize,
}
impl std::fmt::Display for Relief {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "перепад {}, стен {}, ступеней {}, в овраге {}", self.drop, self.walls, self.steps, self.gully)
    }
}
pub fn relief(c: &City) -> Relief {
    let mut out = Relief::default();
    let (mut low, mut high) = (NY, 0);
    for z in c.size.lo()..c.size.hi() {
        for x in c.size.lo()..c.size.hi() {
            let h = c.w.level(x, z);
            let b = c.w.get([x, h, z]);
            if matches!(b, B::Asphalt | B::Mark | B::Walk) {
                (low, high) = (low.min(h), high.max(h));
            }
            let open = c.w.get([x, h + 1, z]);
            out.steps += (b == B::Stair && open == B::Air) as usize;
            out.walls += (b == B::Concrete && open == B::Fence && !c.wet(x, z, 3)) as usize;
            out.gully += (b == B::Grass && SIDES.iter().any(|(a, b)| c.w.level(x + a * 7, z + b * 7) >= h + 4) && SIDES.iter().filter(|(a, b)| c.w.level(x + a * 9, z + b * 9) > h + 2).count() > 1) as usize;
        }
    }
    out.drop = high - low;
    out
}
