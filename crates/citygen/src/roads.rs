//! Дорожная сеть и кварталы: плоский план города до того, как в мир лёг хоть один блок.
//!
//! Порядок такой. Сначала магистрали: объездная вокруг города, набережные вдоль реки, продольные улицы, которые
//! повторяют изгибы реки всё слабее к окраине, поперечные с мостами, вокруг центральной площади — лучи и бульварное
//! кольцо. Потом каждый большой кусок между ними делится улицами поперёк своей длинной стороны, пока кварталы не станут
//! такими, как положено району; в частном секторе внутрь квартала заходят тупики. Поэтому решётки нигде нет.
use crate::city::*;
use std::hash::Hash;
use world::*;

/// Вид улицы: от него зависят ширина, покрытие и что стоит вдоль неё.
#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
pub enum Way {
    /// Проспект с зелёной разделительной полосой.
    Avenue,
    Street,
    /// Набережная: проезд, а со стороны реки широкий променад с парапетом.
    Bank,
    /// Пешеходная улица.
    Foot,
    /// Однополосный переулок.
    Lane,
    /// Грунтовка частного сектора.
    Dirt,
}
pub const WAYS: [Way; 6] = [Way::Avenue, Way::Street, Way::Bank, Way::Foot, Way::Lane, Way::Dirt];
impl Way {
    pub fn name(self) -> &'static str {
        ["проспект", "улица", "набережная", "пешеходная", "переулок", "грунтовка"][self as usize]
    }
    /// Половина ширины проезжей части и ширина тротуара.
    fn size(self) -> (f32, f32) {
        [(6.5, 2.5), (3.5, 2.0), (3.0, 2.0), (3.6, 0.0), (2.0, 1.0), (2.1, 0.0)][self as usize]
    }
}

/// Мост через реку в городе.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Bridge {
    Road,
    Rail,
    Foot,
    /// Середина рухнула в воду: ни пройти, ни проехать.
    Broken,
}
impl Bridge {
    pub fn name(self) -> &'static str {
        ["автомобильный", "железнодорожный", "пешеходный", "разрушенный"][self as usize]
    }
}

#[derive(Clone, Debug)]
pub struct Road {
    pub way: Way,
    pub name: String,
    /// Ось улицы: точки (x, z) через блок-другой.
    pub line: Vec<[f32; 2]>,
    /// Магистраль: идёт через весь город, а не внутри квартала.
    pub main: bool,
    /// Над водой становится мостом, остальные улицы у воды кончаются.
    pub bridge: Option<Bridge>,
}
impl Road {
    pub fn len(&self) -> f32 {
        self.line.windows(2).map(|p| gap(p[0], p[1])).sum()
    }
    pub fn is_empty(&self) -> bool {
        self.line.len() < 2
    }
    /// Насколько ось уходит от прямой между концами.
    pub fn bend(&self) -> f32 {
        let (a, b) = (self.line[0], self.line[self.line.len() - 1]);
        self.line.iter().map(|p| off(*p, a, b).0).fold(0.0, f32::max)
    }
}

/// Квартал: часть города между улицами.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Block {
    pub id: u16,
    pub r: Rect,
    pub area: i32,
    pub mid: (i32, i32),
}

/// Что лежит в клетке плана.
#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord, Default)]
pub(crate) enum Part {
    #[default]
    None,
    Walk,
    /// Ось дороги: разметка, разделительная полоса.
    Axis,
    Road,
    Square,
}

#[derive(Clone, Default)]
pub(crate) struct Plan {
    pub roads: Vec<Road>,
    pub part: Vec<Part>,
    /// Номер улицы, которой принадлежит клетка.
    pub owner: Vec<u16>,
    /// Расстояние до оси этой улицы и путь вдоль неё.
    pub side: Vec<(f32, f32)>,
    /// Внутри объездной.
    pub inner: Vec<bool>,
    /// Номер квартала; NOWHERE — не квартал.
    pub zone: Vec<u16>,
    pub blocks: Vec<Block>,
    /// Середина и радиус центральной площади.
    pub square: ([f32; 2], f32),
}
pub(crate) const NOWHERE: u16 = u16::MAX;
/// Радиус бульварного кольца в обычном городе.
pub(crate) const RING: f32 = 104.0;
/// Полоса между рекой и осью набережной.
const QUAY: f32 = 8.5;

fn at(x: i32, z: i32) -> usize {
    (z * NX + x) as usize
}
pub(crate) fn gap(a: [f32; 2], b: [f32; 2]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}
/// Расстояние от точки до отрезка и доля пути вдоль него (может выйти за 0..1).
fn off(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> (f32, f32) {
    let (d, v) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
    let l = d[0] * d[0] + d[1] * d[1];
    let t = if l > 0.0 { (v[0] * d[0] + v[1] * d[1]) / l } else { 0.0 };
    let k = t.clamp(0.0, 1.0);
    (gap(p, [a[0] + d[0] * k, a[1] + d[1] * k]), t)
}

/// Как делить квартал здесь: район решает размер и вид улиц.
#[derive(Clone, Copy)]
pub(crate) struct Cut {
    /// Больше этой площади квартал делится.
    pub area: i32,
    /// И если он длиннее этого.
    pub long: f32,
    /// Чем делится кусок в несколько будущих кварталов и чем — последний раз.
    pub wide: Way,
    pub small: Way,
    /// Внутрь глубокого квартала заходит тупик.
    pub blind: bool,
}

impl Plan {
    pub fn new() -> Self {
        let n = (NX * NZ) as usize;
        Plan { roads: vec![], part: vec![Part::None; n], owner: vec![0; n], side: vec![(0.0, 0.0); n], inner: vec![false; n], zone: vec![NOWHERE; n], blocks: vec![], square: ([0.0; 2], 0.0) }
    }
    /// Город построен: разметка клеток больше не нужна, остаются улицы и кварталы.
    pub fn fold(&mut self) {
        (self.part, self.owner, self.side) = (vec![], vec![], vec![]);
    }
    /// Сверка улиц и кварталов: в партии они не меняются.
    pub fn digest(&self, d: &mut Digest) {
        // Без «..»: см. City::digest. part, owner и side в готовом городе пустые.
        let Plan { roads, part: _, owner: _, side: _, inner, zone, blocks, square } = self;
        for Road { way, name, line, main, bridge } in roads {
            (*way as u8, name, main, bridge).hash(d);
            line.iter().flatten().for_each(|v| d.put(v.to_bits() as u64));
        }
        for Block { id, r, area, mid } in blocks {
            (id, r, area, mid).hash(d);
        }
        [square.0[0], square.0[1], square.1].iter().for_each(|v| d.put(v.to_bits() as u64));
        (inner, zone).hash(d);
    }
    pub fn part(&self, x: i32, z: i32) -> Part {
        if inside([x, 0, z]) { self.part[at(x, z)] } else { Part::None }
    }
    pub fn zone(&self, x: i32, z: i32) -> u16 {
        if inside([x, 0, z]) { self.zone[at(x, z)] } else { NOWHERE }
    }
    pub fn inner(&self, x: i32, z: i32) -> bool {
        inside([x, 0, z]) && self.inner[at(x, z)]
    }

    /// Закрашивает всё внутри замкнутой линии.
    pub fn enclose(&mut self, line: &[[f32; 2]]) {
        for z in 0..NZ {
            let y = z as f32 + 0.5;
            let mut cross: Vec<f32> = (0..line.len())
                .filter_map(|i| {
                    let (a, b) = (line[i], line[(i + 1) % line.len()]);
                    ((a[1] <= y) != (b[1] <= y)).then(|| a[0] + (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]))
                })
                .collect();
            cross.sort_by(f32::total_cmp);
            for p in cross.chunks_exact(2) {
                for x in (p[0].ceil() as i32).max(0)..(p[1].ceil() as i32).min(NX) {
                    self.inner[at(x, z)] = true;
                }
            }
        }
    }

    /// Прокладывает улицу по линии там, где разрешает keep. Разрывы делят её на куски, короткие обрывки пропадают.
    pub fn lay(&mut self, like: &Road, keep: impl Fn(f32, f32) -> bool) {
        let line = &like.line;
        let mut piece: Vec<[f32; 2]> = vec![];
        let mut done = vec![];
        for p in line.windows(2) {
            let n = (gap(p[0], p[1]) / 1.5).ceil().max(1.0);
            for k in 0..n as i32 {
                let t = k as f32 / n;
                let q = [p[0][0] + (p[1][0] - p[0][0]) * t, p[0][1] + (p[1][1] - p[0][1]) * t];
                if keep(q[0], q[1]) {
                    piece.push(q);
                } else {
                    done.push(std::mem::take(&mut piece));
                }
            }
        }
        if let Some(&q) = line.last().filter(|q| keep(q[0], q[1])) {
            piece.push(q);
        }
        done.push(piece);
        for line in done {
            let road = Road { line, ..like.clone() };
            if !road.is_empty() && road.len() >= 10.0 {
                self.draw(&road);
                self.roads.push(road);
            }
        }
    }

    /// Отмечает клетки улицы. Где улицы сходятся, проезжая часть важнее тротуара, а разметка пропадает.
    fn draw(&mut self, road: &Road) {
        let id = self.roads.len() as u16;
        let (half, walk) = road.way.size();
        let all = half + walk;
        // У набережной тротуар со стороны реки шире; лишнее срежет вода.
        let reach = if road.way == Way::Bank { all + 3.0 } else { all };
        let mut near: Map<u32, (f32, f32)> = Map::default();
        let mut cells: Vec<u32> = vec![];
        let mut run = 0.0;
        let last = road.line.len() - 2;
        for (i, p) in road.line.windows(2).enumerate() {
            let (a, b) = (p[0], p[1]);
            let l = gap(a, b);
            let lo = [a[0].min(b[0]) - reach, a[1].min(b[1]) - reach].map(|v| v.floor() as i32);
            let hi = [a[0].max(b[0]) + reach, a[1].max(b[1]) + reach].map(|v| v.ceil() as i32);
            for z in lo[1].max(0)..=hi[1].min(NZ - 1) {
                for x in lo[0].max(0)..=hi[0].min(NX - 1) {
                    let (d, t) = off([x as f32 + 0.5, z as f32 + 0.5], a, b);
                    // Концы прямые: полукруг вылез бы за перекрёсток.
                    if d > reach || (i == 0 && t * l < -1.0) || (i == last && (t - 1.0) * l > 1.0) {
                        continue;
                    }
                    let k = at(x, z) as u32;
                    let new = (d, run + t.clamp(0.0, 1.0) * l);
                    near.entry(k).and_modify(|o| if new.0 < o.0 { *o = new }).or_insert_with(|| {
                        cells.push(k);
                        new
                    });
                }
            }
            run += l;
        }
        for k in cells {
            let (d, s) = near[&k];
            let k = k as usize;
            let axis = d < if road.way == Way::Avenue { 1.0 } else { 0.5 } && matches!(road.way, Way::Avenue | Way::Street);
            let new = if d <= half { if axis { Part::Axis } else { Part::Road } } else { Part::Walk };
            let old = self.part[k];
            if d > all && old != Part::None {
                continue;
            }
            let (part, mine) = match (old, new) {
                (Part::Square, _) => (Part::Square, false),
                (Part::None, n) => (n, true),
                (Part::Walk, Part::Walk) => (Part::Walk, false),
                (Part::Walk, n) => (n, true),
                (o, Part::Walk) => (o, false),
                _ => (Part::Road, road.way < self.roads[self.owner[k] as usize].way),
            };
            self.part[k] = part;
            if mine {
                self.owner[k] = id;
                self.side[k] = (d, s);
            }
        }
    }

    /// Круглое место: площадь или разворот в конце тупика.
    pub fn round(&mut self, c: [f32; 2], r: f32, part: Part, owner: u16) {
        for z in (c[1] - r) as i32..=(c[1] + r) as i32 + 1 {
            for x in (c[0] - r) as i32..=(c[0] + r) as i32 + 1 {
                if inside([x, 0, z]) && gap([x as f32 + 0.5, z as f32 + 0.5], c) <= r {
                    self.part[at(x, z)] = part;
                    self.owner[at(x, z)] = owner;
                    self.side[at(x, z)] = (3.0, 0.0);
                }
            }
        }
    }

    /// Делит город на кварталы. dry — здесь можно строить; cut говорит, как делить кусок с серединой в этой точке.
    pub fn split(&mut self, r: &mut Rng, dry: impl Fn(i32, i32) -> bool, cut: impl Fn(i32, i32) -> Cut, names: &mut Names) {
        let mut seen = vec![false; self.part.len()];
        let all: Vec<u32> = (0..self.part.len()).filter(|&i| self.inner[i] && self.part[i] == Part::None && dry(i as i32 % NX, i as i32 / NX)).map(|i| i as u32).collect();
        let mut todo = parts(&all, &mut seen);
        todo.reverse();
        while let Some(cells) = todo.pop() {
            let shape = Shape::of(&cells);
            let c = cut(shape.mid[0] as i32, shape.mid[1] as i32);
            let area = cells.len() as i32;
            let want = area > c.area || (shape.long > c.long && shape.wide > 24.0);
            if want && self.divide(r, &cells, &shape, if area > c.area * 3 { c.wide } else { c.small }, names) {
                let left: Vec<u32> = cells.iter().copied().filter(|&i| self.part[i as usize] == Part::None).collect();
                let mut new = parts(&left, &mut seen);
                new.reverse();
                todo.extend(new);
                continue;
            }
            let mut cells = cells;
            if c.blind && shape.wide > 58.0 && area > 4000 {
                self.blind(r, &cells, &shape, names);
                cells.retain(|&i| self.part[i as usize] == Part::None);
            }
            // Обрезки у перекрёстков остаются газоном.
            if cells.len() < 250 {
                continue;
            }
            let id = self.blocks.len() as u16;
            let mut b = Rect::new(NX, NZ, 0, 0);
            let mut sum = (0i64, 0i64);
            for &i in &cells {
                let (x, z) = (i as i32 % NX, i as i32 / NX);
                self.zone[i as usize] = id;
                b = Rect::new(b.x0.min(x), b.z0.min(z), b.x1.max(x), b.z1.max(z));
                sum = (sum.0 + x as i64, sum.1 + z as i64);
            }
            let n = cells.len() as i64;
            self.blocks.push(Block { id, r: b, area: n as i32, mid: ((sum.0 / n) as i32, (sum.1 / n) as i32) });
        }
    }

    /// Продолжает луч из точки до проезжей части другой улицы.
    fn hit(&self, from: [f32; 2], dir: [f32; 2]) -> Option<f32> {
        (1..260).map(|k| k as f32).find(|t| self.part((from[0] + dir[0] * t).floor() as i32, (from[1] + dir[1] * t).floor() as i32) > Part::Walk)
    }

    /// Улица поперёк длинной стороны куска, чуть наискось и чуть дугой.
    fn divide(&mut self, r: &mut Rng, cells: &[u32], s: &Shape, way: Way, names: &mut Names) -> bool {
        for _ in 0..8 {
            let shift = (r.f() - 0.5) * 0.22 * s.long;
            let from = [s.mid[0] + s.axis[0] * shift, s.mid[1] + s.axis[1] * shift];
            let (sn, cs) = math::sin_cos((r.f() - 0.5) * 0.42);
            // Поперёк длинной оси, с поворотом до 12 градусов.
            let dir = [-s.axis[1] * cs - s.axis[0] * sn, s.axis[0] * cs - s.axis[1] * sn];
            let (Some(a), Some(b)) = (self.hit(from, dir), self.hit(from, [-dir[0], -dir[1]])) else { continue };
            let left = cells.iter().filter(|&&i| ((i as i32 % NX) as f32 - from[0]) * dir[1] - ((i as i32 / NX) as f32 - from[1]) * dir[0] > 0.0).count();
            if (left.min(cells.len() - left) as f32) < cells.len() as f32 * 0.33 {
                continue;
            }
            let bow = (r.f() - 0.5) * 0.16 * (a + b);
            let line: Vec<[f32; 2]> = (0..=16)
                .map(|k| {
                    let t = k as f32 / 16.0;
                    let (u, h) = (a - (a + b) * t, 4.0 * t * (1.0 - t) * bow);
                    [from[0] + dir[0] * u - dir[1] * h, from[1] + dir[1] * u + dir[0] * h]
                })
                .collect();
            self.lay(&Road { way, name: names.next(way), line, main: false, bridge: None }, |_, _| true);
            return true;
        }
        false
    }

    /// Тупик с разворотом вдоль длинной стороны глубокого квартала.
    fn blind(&mut self, r: &mut Rng, cells: &[u32], s: &Shape, names: &mut Names) {
        let sign = if r.chance(0.5) { 1.0 } else { -1.0 };
        let (sn, cs) = math::sin_cos((r.f() - 0.5) * 0.3);
        let dir = [(s.axis[0] * cs - s.axis[1] * sn) * sign, (s.axis[1] * cs + s.axis[0] * sn) * sign];
        let Some(a) = self.hit(s.mid, dir) else { return };
        let tail = s.long * (0.08 + r.f() * 0.12);
        let end = [s.mid[0] - dir[0] * tail, s.mid[1] - dir[1] * tail];
        if !cells.contains(&(at(end[0] as i32, end[1] as i32) as u32)) {
            return;
        }
        let bow = (r.f() - 0.5) * 14.0;
        let line: Vec<[f32; 2]> = (0..=12)
            .map(|k| {
                let t = k as f32 / 12.0;
                let (u, h) = (a - (a + tail) * t, 4.0 * t * (1.0 - t) * bow);
                [s.mid[0] + dir[0] * u - dir[1] * h, s.mid[1] + dir[1] * u + dir[0] * h]
            })
            .collect();
        let id = self.roads.len() as u16;
        self.lay(&Road { way: Way::Dirt, name: names.blind(), line, main: false, bridge: None }, |_, _| true);
        if self.roads.len() as u16 > id {
            self.round(end, 4.6, Part::Road, id);
        }
    }

    /// Ближайшая улица к точке.
    pub fn nearest(&self, x: i32, z: i32) -> Option<usize> {
        (0..40).find_map(|r: i32| {
            (-r..=r).flat_map(|k| [(k, -r), (k, r), (-r, k), (r, k)]).map(|(a, b)| (x + a, z + b)).find(|&(x, z)| matches!(self.part(x, z), Part::Walk | Part::Axis | Part::Road)).map(|(x, z)| self.owner[at(x, z)] as usize)
        })
    }
}

/// Связные куски из набора клеток. seen — рабочее поле, после вызова снова чистое.
fn parts(cells: &[u32], seen: &mut [bool]) -> Vec<Vec<u32>> {
    // true значит «клетка набора, ещё не разобрана».
    cells.iter().for_each(|&i| seen[i as usize] = true);
    let mut out = vec![];
    for &i in cells {
        if !seen[i as usize] {
            continue;
        }
        seen[i as usize] = false;
        let mut part = vec![i];
        let mut k = 0;
        while k < part.len() {
            let (x, z) = (part[k] as i32 % NX, part[k] as i32 / NX);
            k += 1;
            for (a, b) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let (x, z) = (x + a, z + b);
                if inside([x, 0, z]) && seen[at(x, z)] {
                    seen[at(x, z)] = false;
                    part.push(at(x, z) as u32);
                }
            }
        }
        out.push(part);
    }
    out
}

/// Середина, направление длинной стороны и размеры куска, как у прямоугольника с тем же разбросом клеток.
pub(crate) struct Shape {
    pub mid: [f32; 2],
    pub axis: [f32; 2],
    pub long: f32,
    pub wide: f32,
}
impl Shape {
    fn of(cells: &[u32]) -> Self {
        let n = cells.len() as f64;
        let xz = |i: u32| ((i as i32 % NX) as f64, (i as i32 / NX) as f64);
        let (sx, sz) = cells.iter().fold((0.0, 0.0), |s, &i| (s.0 + xz(i).0, s.1 + xz(i).1));
        let (mx, mz) = (sx / n, sz / n);
        let (mut a, mut b, mut c) = (0.0, 0.0, 0.0);
        for &i in cells {
            let (x, z) = (xz(i).0 - mx, xz(i).1 - mz);
            a += x * x;
            b += x * z;
            c += z * z;
        }
        let (a, b, c) = ((a / n) as f32, (b / n) as f32, (c / n) as f32);
        let (s, k) = math::sin_cos(0.5 * math::atan2(2.0 * b, a - c));
        let d = (((a - c) * 0.5).powi(2) + b * b).sqrt();
        let m = (a + c) * 0.5;
        Shape { mid: [mx as f32 + 0.5, mz as f32 + 0.5], axis: [k, s], long: (12.0 * (m + d)).sqrt(), wide: (12.0 * (m - d).max(0.0)).sqrt() }
    }
}

/// Имена улиц: каждая своё, по виду улицы.
pub(crate) struct Names {
    avenues: Vec<&'static str>,
    streets: Vec<&'static str>,
    lanes: Vec<&'static str>,
    given: usize,
}
const AVENUES: [&str; 8] = ["проспект Мира", "проспект Ленина", "проспект Победы", "Московский проспект", "Заводской проспект", "проспект Строителей", "Октябрьский проспект", "проспект Космонавтов"];
const STREETS: [&str; 40] = [
    "Садовая", "Речная", "Заводская", "Школьная", "Лесная", "Мельничная", "Северная", "Кирпичная", "Полевая", "Вокзальная", "Озёрная", "Солнечная", "Южная", "Почтовая", "Тихая", "Базарная", "Парковая", "Весенняя",
    "Цветочная", "Рабочая", "Новая", "Старая", "Зелёная", "Морская", "Горная", "Луговая", "Пушкина", "Гагарина", "Кирова", "Чехова", "Гоголя", "Чкалова", "Больничная", "Соборная", "Кузнечная", "Ткацкая", "Крайняя", "Рябиновая",
    "Восточная", "Западная",
];
const LANES: [&str; 28] = [
    "Глухой", "Банный", "Гончарный", "Сиреневый", "Кривой", "Колодезный", "Вишнёвый", "Малый", "Аптечный", "Почтовый", "Песчаный", "Овражный", "Казачий", "Зимний", "Яблоневый", "Каретный", "Дровяной", "Соляной", "Хлебный", "Столярный",
    "Рыбный", "Мостовой", "Грачёвый", "Тенистый", "Ольховый", "Косой", "Дальний", "Певчий",
];
impl Names {
    pub fn new(r: &mut Rng) -> Self {
        let mut mix = |v: &[&'static str]| {
            let mut v = v.to_vec();
            for i in (1..v.len()).rev() {
                let j = r.range(0, i as i32 + 1) as usize;
                v.swap(i, j);
            }
            v
        };
        Names { avenues: mix(&AVENUES), streets: mix(&STREETS), lanes: mix(&LANES), given: 0 }
    }
    pub fn next(&mut self, way: Way) -> String {
        match way {
            Way::Avenue => self.avenues.pop().unwrap_or("проспект Энтузиастов").into(),
            Way::Lane | Way::Dirt => self.lane(if way == Way::Lane { "переулок" } else { "проезд" }),
            _ => self.streets.pop().map_or_else(|| self.lane("вал"), |s| s.into()),
        }
    }
    pub fn blind(&mut self) -> String {
        self.lane("тупик")
    }
    /// Прилагательные идут по кругу; со второго круга улицы с номером, как в настоящих городах.
    fn lane(&mut self, what: &str) -> String {
        let (k, n) = (self.given % self.lanes.len(), self.given / self.lanes.len());
        self.given += 1;
        if n == 0 { format!("{} {what}", self.lanes[k]) } else { format!("{}-й {} {what}", n + 1, self.lanes[k]) }
    }
}

/// Линия реки и её берегов.
pub(crate) struct River {
    pub base: f32,
    pub p: [f32; 2],
}
impl River {
    pub fn x(&self, z: f32) -> f32 {
        self.base + 38.0 * math::sin(z * 0.011 + self.p[0]) + 7.0 * math::sin(z * 0.043 + self.p[1])
    }
    fn slope(&self, z: f32) -> f32 {
        38.0 * 0.011 * math::cos(z * 0.011 + self.p[0]) + 7.0 * 0.043 * math::cos(z * 0.043 + self.p[1])
    }
    /// Ось набережной на этом берегу: side -1 запад, 1 восток.
    fn quay(&self, z: f32, side: f32) -> f32 {
        let k = self.slope(z);
        self.x(z) + side * (RW as f32 + QUAY * (1.0 + k * k).sqrt())
    }
}

/// Задуманные магистрали: линии ещё не лежат на плане.
pub(crate) struct Draft {
    pub way: Way,
    pub line: Vec<[f32; 2]>,
    /// Не заходит внутрь бульварного кольца.
    pub outer: bool,
    /// Только внутри кольца.
    pub core: bool,
    /// На каком берегу: -1 запад, 1 восток, 0 на обоих.
    pub side: f32,
    pub bridge: Option<Bridge>,
}

/// Скелет города: объездная, центр, магистрали и точки, где в город входят шоссе (север, юг, запад, восток).
pub(crate) struct Bones {
    pub ring: Vec<[f32; 2]>,
    pub core: [f32; 2],
    pub drafts: Vec<Draft>,
    pub gates: [i32; 4],
    /// Железная дорога: севернее или южнее города.
    pub rail: i32,
}

impl Bones {
    pub fn new(r: &mut Rng, river: &River, size: Size) -> Self {
        // Числа ниже заданы для обычного города, в других они растут и убывают вместе со стороной.
        let (a0, e0, k0) = (size.lo(), size.hi(), size.scale());
        // Объездная: скруглённый прямоугольник с неровностями. С одной стороны место железной дороге.
        let north = r.chance(0.5);
        let (top, low) = (a0 as f32 + if north { 22.0 } else { 6.0 }, e0 as f32 - if north { 6.0 } else { 23.0 });
        let rail = if north { a0 + 6 } else { e0 - 15 };
        let (cx, cz, hx, hz) = (C as f32, (top + low) * 0.5, (e0 - a0) as f32 * 0.5 - 6.0, (low - top) * 0.5);
        let p: Vec<f32> = (0..8).map(|_| r.f() * 6.3).collect();
        let ring: Vec<[f32; 2]> = (0..240)
            .map(|i| {
                let a = i as f32 / 240.0 * std::f32::consts::TAU;
                let (s, c) = math::sin_cos(a);
                let k = 1.0 / (c.powi(8) + s.powi(8)).sqrt().sqrt().sqrt() * (0.975 + 0.016 * math::sin(a * 5.0 + p[0]) + 0.009 * math::sin(a * 9.0 + p[1]));
                [cx + c * k * hx, cz + s * k * hz]
            })
            .collect();
        // Центр на том берегу, где просторнее.
        let mean = (a0..e0).step_by(16).map(|z| river.x(z as f32)).sum::<f32>() / ((e0 - a0) / 16) as f32;
        let side = if mean > C as f32 { -1.0 } else { 1.0 };
        let core = [if side < 0.0 { a0 as f32 + 142.0 * k0 + r.f() * 50.0 * k0 } else { e0 as f32 - 142.0 * k0 - r.f() * 50.0 * k0 }, a0 as f32 + 230.0 * k0 + r.f() * 180.0 * k0];
        let mut drafts = vec![];
        let span = |f: &dyn Fn(f32) -> [f32; 2]| -> Vec<[f32; 2]> { (0..=110).map(|k| f(a0 as f32 - 20.0 + k as f32 * (e0 - a0 + 40) as f32 / 110.0)).collect() };
        for s in [-1.0, 1.0] {
            drafts.push(Draft { way: Way::Bank, line: span(&|z| [river.quay(z, s), z]), outer: false, core: false, side: 0.0, bridge: None });
        }
        // Продольные: между набережной и окраиной, чем дальше от реки, тем прямее.
        let edge = |s: f32| if s < 0.0 { a0 as f32 } else { e0 as f32 };
        let long = |s: f32, t: f32, q: f32| move |z: f32| [river.quay(z, s) * (1.0 - t) + edge(s) * t + 9.0 * math::sin(z * 0.019 + q), z];
        let wave = |z: f32| 9.0 * math::sin(z * 0.019 + p[2]);
        let main_t = (core[0] - wave(core[1]) - river.quay(core[1], side)) / (edge(side) - river.quay(core[1], side));
        let mut longs = vec![(side, main_t, p[2])];
        if main_t * (mean - edge(side)).abs() > 190.0 * k0 {
            longs.push((side, main_t * 0.5, p[3]));
        }
        if (mean - edge(-side)).abs() > 230.0 * k0 {
            longs.push((-side, 0.44 + r.f() * 0.14, p[4]));
        }
        for (i, &(s, t, q)) in longs.iter().enumerate() {
            drafts.push(Draft { way: Way::Street, line: span(&long(s, t, q)), outer: i > 0, core: false, side: 0.0, bridge: None });
        }
        // Чем длиннее река в городе, тем больше мостов. Один всегда железнодорожный, один или два пешеходных.
        let length: f32 = (a0..e0).step_by(8).map(|z| gap([river.x(z as f32), z as f32], [river.x(z as f32 + 8.0), z as f32 + 8.0])).sum();
        let few = [4, 5, 6][size as usize];
        let total = (few + ((length - 665.0 * k0) / 25.0).round() as i32 + r.range(0, 2)).clamp(few, few + 2);
        let foot = if total == few || few == 4 { 1 } else { r.range(1, 3) };
        let bridges = (total - 1 - foot) as usize;
        // Поперечные с мостами: общий наклон и общая волна, поэтому они не пересекаются друг с другом.
        let tilt = [-1.0, 1.0].map(|_| (0.1 + r.f() * 0.16) * if r.chance(0.5) { 1.0 } else { -1.0 });
        let step = (low - top) / bridges as f32;
        let mut arms: Vec<f32> = vec![];
        let mut spans: Vec<f32> = (0..bridges).map(|i| top + step * (i as f32 + 0.5) + (r.f() - 0.5) * step * 0.3).collect();
        let hub = (0..bridges).min_by(|&a, &b| (spans[a] - core[1]).abs().total_cmp(&(spans[b] - core[1]).abs())).unwrap_or(0);
        spans[hub] = spans[hub].clamp(core[1] - 45.0, core[1] + 45.0);
        // Рухнул один из автомобильных, но не тот, что ведёт на площадь.
        let broken = (hub + r.range(1, bridges as i32) as usize) % bridges;
        // Пешеходные — посередине между соседними автомобильными.
        let mut gaps: Vec<usize> = (1..bridges).collect();
        for _ in 0..foot {
            let k = gaps.swap_remove(r.range(0, gaps.len() as i32) as usize);
            let z = (spans[k - 1] + spans[k]) * 0.5 + (r.f() - 0.5) * 16.0;
            drafts.push(Draft { way: Way::Foot, line: vec![[river.quay(z, -1.0), z], [river.quay(z, 1.0), z]], outer: false, core: false, side: 0.0, bridge: Some(Bridge::Foot) });
        }
        let mut ends: [Vec<f32>; 2] = [vec![], vec![]];
        for (i, &z0) in spans.iter().enumerate() {
            let x0 = river.x(z0);
            let w = |x: f32| 13.0 * (math::sin((x - x0) * 0.021 + p[5]) - math::sin(p[5]));
            let slope = |x: f32| {
                let s = if x < x0 { -1.0 } else { 1.0 };
                if i == hub && s == side { (core[1] - z0 - w(core[0])) / (core[0] - x0) } else { tilt[(s > 0.0) as usize] + 0.03 * math::sin(i as f32 * 2.4 + p[6]) }
            };
            let line = span(&|x| [x, z0 + slope(x) * (x - x0) + w(x)]);
            if i == hub {
                arms.extend([-60.0, 60.0].map(|d| math::atan2(z0 + slope(core[0]) * (core[0] + d - x0) + w(core[0] + d) - core[1], d)));
            }
            for (k, x) in [a0 as f32 + 12.0, e0 as f32 - 12.0].into_iter().enumerate() {
                ends[k].push(z0 + slope(x) * (x - x0) + w(x));
            }
            drafts.push(Draft { way: if i == hub { Way::Avenue } else { Way::Street }, line, outer: i != hub, core: false, side: 0.0, bridge: Some(if i == broken { Bridge::Broken } else { Bridge::Road }) });
        }
        // Бульварное кольцо и лучи посередине между четырьмя магистралями, которые уже сходятся на площади.
        arms.extend([-60.0, 60.0].map(|d| math::atan2(d, long(side, main_t, p[2])(core[1] + d)[0] - core[0])));
        arms.sort_by(f32::total_cmp);
        let boulevard = (0..=90)
            .map(|i| {
                let a = i as f32 / 90.0 * std::f32::consts::TAU;
                let (s, c) = math::sin_cos(a);
                let k = RING * k0 * (1.0 + 0.05 * math::sin(a * 3.0 + p[7]));
                [core[0] + c * k, core[1] + s * k]
            })
            .collect();
        drafts.push(Draft { way: Way::Street, line: boulevard, outer: false, core: false, side: 0.0, bridge: None });
        let first = r.range(0, 4) as usize;
        for k in 0..4 {
            let next = if k == 3 { arms[0] + std::f32::consts::TAU } else { arms[k + 1] };
            let a = (arms[k] + next) * 0.5 + (r.f() - 0.5) * 0.2;
            let (s, c) = math::sin_cos(a);
            let far = (k + first) % 4 < 2;
            let line = [[core[0], core[1]], [core[0] + c * 600.0, core[1] + s * 600.0]];
            let way = [Way::Avenue, Way::Street, Way::Foot, Way::Lane][(k + first) % 4];
            drafts.push(Draft { way, line: line.to_vec(), outer: false, core: !far, side, bridge: None });
        }
        // Шоссе продолжают магистрали. По дороге к воротам не должно быть реки.
        let dry = |x: f32, north: bool| (0..=a0).all(|k| (river.x(if north { k } else { NZ - k } as f32) - x).abs() > 26.0);
        let mid = |x: f32| x.clamp(a0 as f32 + 110.0 * k0, e0 as f32 - 110.0 * k0);
        let mut port = |north: bool| {
            let z = if north { top } else { low };
            let can: Vec<f32> = longs.iter().map(|&(s, t, q)| mid(long(s, t, q)(z)[0])).filter(|&x| dry(x, north)).collect();
            if can.is_empty() { mid(core[0]) } else { r.pick(&can) }
        };
        let (n, s) = (port(true), port(false));
        let mut port = |k: usize| {
            let can: Vec<f32> = ends[k].iter().copied().filter(|z| (a0 as f32 + 110.0 * k0..e0 as f32 - 110.0 * k0).contains(z)).collect();
            if can.is_empty() { C as f32 } else { r.pick(&can) }
        };
        let (w, e) = (port(0), port(1));
        Bones { ring, core, drafts, gates: [n, s, w, e].map(|v| v as i32), rail }
    }
}

/// Цифры о сети улиц: то, что требуют G-01, G-02 и G-03.
#[derive(Clone, Debug, Default)]
pub struct Streets {
    /// Длина всех улиц и какая её доля идёт вдоль осей (до 7,5 градуса).
    pub length: f32,
    pub straight: f32,
    /// Длина по видам, в порядке WAYS.
    pub ways: [f32; WAYS.len()],
    /// Магистрали длиннее 200, которые уходят от прямой хотя бы на 8 блоков.
    pub bent: usize,
    /// Сколько улиц сходится на центральной площади.
    pub arms: usize,
    /// Тупики.
    pub blind: usize,
    pub blocks: usize,
    /// Доля кварталов, которые не прямоугольники, даже если повернуть.
    pub odd: f32,
}
impl std::fmt::Display for Streets {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let ways: Vec<String> = WAYS.iter().zip(&self.ways).map(|(w, l)| format!("{} {l:.0}", w.name())).collect();
        writeln!(f, "  улицы: {:.0} блоков, вдоль осей {:.0}%, гнутых магистралей {}, на площади сходится {}, тупиков {}; {}", self.length, self.straight * 100.0, self.bent, self.arms, self.blind, ways.join(", "))?;
        writeln!(f, "  кварталы: {}, не прямоугольных {:.0}%", self.blocks, self.odd * 100.0)
    }
}

impl City {
    /// Улицы с названиями: для карты.
    pub fn roads(&self) -> &[Road] {
        &self.plan.roads
    }
}

pub fn streets(c: &City) -> Streets {
    let plan = &c.plan;
    let mut s = Streets { blocks: plan.blocks.len(), ..Default::default() };
    let (hub, r) = plan.square;
    let mut along = 0.0;
    for road in &plan.roads {
        s.length += road.len();
        s.ways[road.way as usize] += road.len();
        s.bent += (road.main && road.len() > 200.0 && road.bend() >= 8.0) as usize;
        s.blind += road.name.contains("тупик") as usize;
        // Направление меряется отрезками по десятку блоков, чтобы не ловить дрожь линии.
        for k in (0..road.line.len() - 1).step_by(8) {
            let (a, b) = (road.line[k], road.line[(k + 8).min(road.line.len() - 1)]);
            let d = [(b[0] - a[0]).abs(), (b[1] - a[1]).abs()];
            if d[0].min(d[1]) < d[0].max(d[1]) * 0.1317 {
                along += gap(a, b);
            }
        }
        s.arms += road.line.windows(2).filter(|p| (gap(p[0], hub) < r + 2.0) != (gap(p[1], hub) < r + 2.0)).count();
    }
    s.straight = along / s.length.max(1.0);
    let odd = plan.blocks.iter().filter(|b| plan.odd(b)).count();
    s.odd = odd as f32 / s.blocks.max(1) as f32;
    s
}

impl Plan {
    /// Самый тесный прямоугольник вокруг квартала, под любым углом, заполнен меньше чем на 88%.
    fn odd(&self, b: &Block) -> bool {
        let edge: Vec<[f32; 2]> = (b.r.z0..=b.r.z1)
            .flat_map(|z| (b.r.x0..=b.r.x1).map(move |x| (x, z)))
            .filter(|&(x, z)| self.zone(x, z) == b.id && [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(a, c)| self.zone(x + a, z + c) != b.id))
            .map(|(x, z)| [x as f32, z as f32])
            .collect();
        let tight = (0..30)
            .map(|k| {
                let (s, c) = math::sin_cos(k as f32 * 3.0f32.to_radians());
                let size = [[c, s], [-s, c]].map(|d| {
                    let (lo, hi) = edge.iter().map(|p| p[0] * d[0] + p[1] * d[1]).fold((f32::MAX, f32::MIN), |m, v| (m.0.min(v), m.1.max(v)));
                    hi - lo + 1.0
                });
                size[0] * size[1]
            })
            .fold(f32::MAX, f32::min);
        (b.area as f32) < tight * 0.88
    }
}
