//! То, что видно за карантинной стеной: поля, леса, деревни у шоссе, река дальше своим руслом и холмы на горизонте.
//!
//! Мир партии кончается у стены, ходить сюда нельзя, поэтому всё это одна картинка: земля сеткой, которая вдали крупнее, лес
//! сплошным пологом, отдельные деревья ближе к стене. Собирается один раз за партию в фоне из того, что подходит к краю:
//! воды и ворот. Есть при дальности от 512 м, а в финальной сцене на любом наборе: на слабом проще и ближе.
use crate::{Phase, blocks::L, chunks, finale::Film, look::Looks, mesher::Buf, player::Eye, quality::Quality, session::Session};
use bevy::{
    camera::primitives::Aabb,
    light::NotShadowCaster,
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, futures::check_ready},
};
use citygen::City;
use std::{collections::BTreeMap, f32::consts::{PI, TAU}};
use world::{B, G, NX, V3};

/// Сторона мира партии, м.
const SIDE: f32 = NX as f32;
/// Уровень земли у стены: на волос ниже улиц, чтобы на стыке не спорить с ними.
const LAND: f32 = (G + 1) as f32 - 0.02;
/// Зеркало реки, то же, что в `shore`.
const POND: f32 = G as f32 - crate::shore::SUNK;
/// Кольца земли: сторона клетки и докуда от края мира, м. Каждая граница делится на клетку следующего кольца.
const RINGS: [(i32, i32); 5] = [(4, 64), (8, 192), (16, 512), (32, 1536), (64, 5120)];
/// Дальше этого взгляд не идёт.
pub const FAR: f32 = 9000.0;
/// Сторона куска, который рисуется или не рисуется целиком, м.
const PART: f32 = 1024.0;
/// Поля и рощи складываются из таких квадратов, м.
const LOT: i32 = 64;
/// На таком расстоянии от стены деревья ещё отбрасывают тень, а до такого стоят ветками, как в городе.
const SHADED: f32 = 110.0;
const BOUGHS: f32 = 260.0;
/// На слабом наборе лес в финале кончается на таком расстоянии от стены, дальше поля в дымке.
const PLAIN: f32 = 1300.0;

fn hash(x: i32, z: i32, salt: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (z as u32).wrapping_mul(0x85EB_CA77) ^ salt.wrapping_mul(0xC2B2_AE3D);
    h = (h ^ h >> 15).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ h >> 12).wrapping_mul(0x297A_2D39);
    h ^ h >> 15
}
/// Число 0..1 для места.
fn dice(x: i32, z: i32, salt: u32) -> f32 {
    (hash(x, z, salt) & 0xFFFF) as f32 / 65536.0
}
fn smooth(a: f32, b: f32, v: f32) -> f32 {
    let t = ((v - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
/// Плавный шум 0..1 с ячейкой в один.
fn noise(x: f32, z: f32, salt: u32) -> f32 {
    let (i, j) = (x.floor(), z.floor());
    let f = |v: f32| v * v * v * (v * (v * 6.0 - 15.0) + 10.0);
    let (u, v) = (f(x - i), f(z - j));
    let at = |a: i32, b: i32| dice(i as i32 + a, j as i32 + b, salt);
    let row = |b: i32| at(0, b) + (at(1, b) - at(0, b)) * u;
    row(0) + (row(1) - row(0)) * v
}
/// На сколько точка вне мира партии.
fn outside(x: f32, z: f32) -> f32 {
    let side = |v: f32| (-v).max(v - SIDE).max(0.0);
    side(x).hypot(side(z))
}
/// Точка в t метрах за стороной мира, в месте a вдоль неё. Стороны: 0 — z меньше нуля, 1 — z за краем, 2 и 3 — то же по x.
/// Порядок тот же, что у ворот города.
fn beside(side: usize, t: f32, a: f32) -> [f32; 2] {
    [[a, -t], [a, SIDE + t], [-t, a], [SIDE + t, a]][side]
}
/// Обратно: насколько точка за этой стороной и где вдоль неё.
fn along(side: usize, x: f32, z: f32) -> (f32, f32) {
    [(-z, x), (z - SIDE, x), (-x, z), (x - SIDE, z)][side]
}

/// Река или ручей за краем: с какой стороны мира уходит, где и под каким уклоном подошла.
#[derive(Clone, Copy, Debug)]
struct Stream {
    side: usize,
    at: f32,
    slope: f32,
    half: f32,
    salt: f32,
}
impl Stream {
    /// Середина русла в t метрах от края: сперва продолжает уклон, потом петляет.
    fn mid(&self, t: f32) -> f32 {
        self.at + self.slope * 70.0 * (1.0 - (-t / 70.0).exp()) + smooth(20.0, 700.0, t) * (110.0 * (t / 260.0 + self.salt).sin() + 170.0 * (t / 690.0 + self.salt * 2.0).sin())
    }
    /// Половина ширины: дальше от города русло шире, иначе его не видно за полем.
    fn wide(&self, t: f32) -> f32 {
        self.half + (4.0 * smooth(0.0, 60.0, t) + t * 0.02).min(34.0)
    }
    /// Сколько до берега (в воде меньше нуля) и как далеко от края мира. None — точка не с этой стороны.
    fn near(&self, x: f32, z: f32) -> Option<(f32, f32)> {
        let (t, a) = along(self.side, x, z);
        (t >= 0.0).then(|| {
            // Поперёк наклонного русла ближе, чем вдоль края.
            let k = (self.mid(t + 4.0) - self.mid((t - 4.0).max(0.0))) / 8.0;
            ((a - self.mid(t)).abs() / (1.0 + k * k).sqrt() - self.wide(t), t)
        })
    }
}

/// Что подходит к краю мира.
#[derive(Clone, Debug)]
pub struct Rim {
    salt: u32,
    streams: Vec<Stream>,
    /// Шоссе: сторона и место на ней.
    roads: Vec<(usize, f32)>,
}
impl Rim {
    pub fn new(c: &City) -> Self {
        let n = NX;
        let mut streams = vec![];
        for side in 0..4 {
            let wet = |i: i32, k: i32| c.w.get([[i, G - 1, k], [i, G - 1, n - 1 - k], [k, G - 1, i], [n - 1 - k, G - 1, i]][side]) == B::Water;
            // Середина воды на ряду k от края рядом с этим местом.
            let mid = |from: i32, k: i32| -> Option<f32> {
                let run: Vec<i32> = (from - 30..from + 30).filter(|i| (0..n).contains(i) && wet(*i, k)).collect();
                Some((*run.first()? + *run.last()? + 1) as f32 / 2.0)
            };
            let mut i = 0;
            while i < n {
                if !wet(i, 0) {
                    i += 1;
                    continue;
                }
                let end = (i..n).find(|a| !wet(*a, 0)).unwrap_or(n);
                let (at, half) = ((i + end) as f32 / 2.0, (end - i) as f32 / 2.0);
                let slope = mid(at as i32, 12).map_or(0.0, |m| (at - m) / 12.0).clamp(-1.2, 1.2);
                streams.push(Stream { side, at, slope, half, salt: at * 0.37 + side as f32 });
                i = end;
            }
        }
        let roads = c.gates.iter().enumerate().map(|(k, g)| (k, if k < 2 { g[0] } else { g[2] } as f32 + 0.5)).collect();
        Rim { salt: c.gates.iter().flatten().fold(7, |s: u32, v| s.wrapping_mul(31).wrapping_add(*v as u32)), streams, roads }
    }

    /// Прямая сетка полей чуть изогнута: границы и дороги идут не по линейке.
    fn bend(&self, u: f32, v: f32) -> [f32; 2] {
        let k = smooth(0.0, 260.0, outside(u, v));
        let s = (self.salt % 17) as f32;
        [u + k * (26.0 * (v / 290.0 + s).sin() + 8.0 * (v / 97.0).sin()), v + k * (26.0 * (u / 270.0 + s * 0.7).sin() + 8.0 * (u / 103.0 + 2.0).sin())]
    }
    /// Сколько до ближайшей воды и как далеко от края это место.
    fn shore(&self, x: f32, z: f32) -> f32 {
        self.streams.iter().filter_map(|s| s.near(x, z)).map(|n| n.0).fold(f32::MAX, f32::min)
    }
    /// Высота земли: у стены ровно, дальше пологие холмы, на горизонте гряда. Вдоль воды долина.
    fn high(&self, x: f32, z: f32) -> f32 {
        let d = outside(x, z);
        let low = smooth(20.0, 600.0, d) * (26.0 * noise(x / 290.0, z / 290.0, self.salt) + 5.0 * noise(x / 95.0, z / 95.0, self.salt + 1));
        let ridge = smooth(900.0, 3600.0, d) * (30.0 + 190.0 * noise(x / 1150.0, z / 1150.0, self.salt + 2).powf(1.4) + 38.0 * noise(x / 330.0, z / 330.0, self.salt + 3));
        let mut h = LAND + low + ridge;
        for (r, t) in self.streams.iter().filter_map(|s| s.near(x, z)) {
            // Берег пологий, за ним луг, а дно к середине глубже.
            h = LAND + (h - LAND) * smooth(8.0, 150.0 + t * 0.12, r);
            h = h.min(LAND + (r - 3.0) * 0.32).max(LAND - 5.0);
        }
        h
    }
    /// Место узла сетки земли.
    fn node(&self, u: f32, v: f32) -> V3 {
        let [x, z] = self.bend(u, v);
        [x, self.high(x, z), z]
    }
}

/// Кольцо, в котором лежит клетка с точкой (u, v).
fn ring(u: f32, v: f32) -> Option<(i32, i32)> {
    let side = |a: f32| (-a).max(a - SIDE).max(0.0);
    let d = side(u).max(side(v));
    RINGS.into_iter().find(|r| d < r.1 as f32)
}

/// Узел сетки в кольце (сторона клетки s, край на расстоянии e). На стыке колец лишние узлы лежат ровно на отрезке между
/// соседями, поэтому щелей нет.
fn knot(rim: &Rim, u: i32, v: i32, (s, e): (i32, i32)) -> V3 {
    let last = RINGS[RINGS.len() - 1].1 == e;
    let (edge_u, edge_v) = (u == -e || u == NX + e, v == -e || v == NX + e);
    let odd = |a: i32| a.rem_euclid(s * 2) != 0;
    if !last && (edge_u && odd(v) || edge_v && odd(u)) {
        let (a, b) = if edge_u { ((u, v - s), (u, v + s)) } else { ((u - s, v), (u + s, v)) };
        let (p, q) = (rim.node(a.0 as f32, a.1 as f32), rim.node(b.0 as f32, b.1 as f32));
        return std::array::from_fn(|i| (p[i] + q[i]) / 2.0);
    }
    rim.node(u as f32, v as f32)
}
fn cell(rim: &Rim, u: i32, v: i32, r: (i32, i32)) -> [V3; 4] {
    let s = r.0;
    [knot(rim, u, v, r), knot(rim, u, v + s, r), knot(rim, u + s, v + s, r), knot(rim, u + s, v, r)]
}
/// Точка ровно на нарисованной земле: на ней лежат дороги.
fn on(rim: &Rim, u: f32, v: f32) -> Option<V3> {
    let r = ring(u, v)?;
    let s = r.0 as f32;
    let (a, b) = ((u / s).floor(), (v / s).floor());
    let q = cell(rim, a as i32 * r.0, b as i32 * r.0, r);
    let (p, t) = (u / s - a, v / s - b);
    // Те же два треугольника, что рисует `Buf::patch`.
    Some(std::array::from_fn(|i| if t >= p { q[0][i] + (q[1][i] - q[0][i]) * t + (q[2][i] - q[1][i]) * p } else { q[0][i] + (q[3][i] - q[0][i]) * p + (q[2][i] - q[3][i]) * t }))
}

/// Чем занят участок.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Field {
    Meadow,
    Fallow,
    Plough,
    /// Спелая рожь и стерня, вдали: вблизи колосьев не видно.
    Rye,
    /// Лиственный и хвойный лес.
    Wood,
    Pines,
}
impl Field {
    fn wood(self) -> bool {
        matches!(self, Field::Wood | Field::Pines)
    }
    fn layer(self) -> L {
        match self {
            Field::Plough => L::Dirt,
            Field::Fallow => L::Moss,
            Field::Rye => L::Sand,
            _ => L::Grass,
        }
    }
}
/// Участок по квадрату `LOT`: поле тянется на несколько квадратов вдоль или поперёк.
fn field(rim: &Rim, i: i32, j: i32) -> Field {
    let mid = |v: i32| (v * LOT + LOT / 2) as f32;
    let (u, v) = (mid(i), mid(j));
    let d = outside(u, v);
    let trees = noise(u / 620.0, v / 620.0, rim.salt + 5) * 0.75 + noise(u / 170.0, v / 170.0, rim.salt + 6) * 0.25;
    let road = rim.roads.iter().any(|(s, at)| {
        let (t, a) = along(*s, u, v);
        t > 0.0 && (a - at).abs() < LOT as f32 * 1.5
    });
    let [x, z] = rim.bend(u, v);
    let wet = rim.shore(x, z) < LOT as f32 * 0.75;
    // У самой стены чисто: лес там вырублен.
    if d > 70.0 && !road && !wet && trees > 0.56 - 0.10 * smooth(400.0, 2500.0, d) {
        return if noise(u / 480.0, v / 480.0, rim.salt + 7) > 0.52 { Field::Pines } else { Field::Wood };
    }
    if wet || d < 40.0 {
        return Field::Meadow;
    }
    let (a, b) = (i.div_euclid(4), j.div_euclid(4));
    let (i, j) = (i.rem_euclid(4) / 2, j.rem_euclid(4) / 2);
    let strip = if hash(a, b, rim.salt) & 1 == 0 { i } else { j + 2 };
    match dice(a * 5 + strip, b * 7 + strip, rim.salt + 9) {
        r if r < 0.52 => Field::Meadow,
        r if r < 0.66 => Field::Plough,
        r if r < 0.80 && d > 420.0 => Field::Rye,
        _ => Field::Fallow,
    }
}

const SOLID: u8 = 0;
const WATER: u8 = 1;
/// Ветки: те, что отбрасывают тень, и те, что нет.
const TREES: u8 = 2;
const BRUSH: u8 = 3;
/// Куски картинки по месту и виду. Вершины отсчитаны от угла куска.
#[derive(Default)]
struct Parts(BTreeMap<(i32, i32, u8), Buf>);
/// Вершина со всем, что в ней лежит: место, нормаль, развёртка, свет.
type Dot = (V3, V3, [f32; 2], [u8; 4]);
impl Parts {
    fn put(&mut self, kind: u8, q: [Dot; 4]) {
        let mid = |i: usize| ((q[0].0[i] + q[2].0[i]) / 2.0 / PART).floor();
        let (x, z) = (mid(0), mid(2));
        let o = [x * PART, 0.0, z * PART];
        self.0.entry((x as i32, z as i32, kind)).or_default().patch(q.map(|q| std::array::from_fn(|i| q.0[i] - o[i])), q.map(|q| q.1), q.map(|q| q.2), q.map(|q| q.3));
    }
    /// Плоская грань, развёртка по ней самой. Обход против часовой стрелки, если смотреть со стороны n.
    fn flat(&mut self, p: [V3; 4], n: V3, layer: L, sky: u8) {
        let s = layer.span();
        let uv = |p: V3| if n[1].abs() > 0.5 { [p[0] / s, p[2] / s] } else { [(p[0] * n[2].abs() + p[2] * n[0].abs()) / s, -p[1] / s] };
        self.put(SOLID, p.map(|p| (p, n, uv(p), [sky, 0, 255, layer as u8])));
    }
}

/// Развёртка земли. Слой повторяется через четыре метра, и с высоты повтор ложился сеткой вдоль стены: полосы повёрнуты и
/// плавно изогнуты, глазу не за что зацепиться.
fn grain(x: f32, z: f32, span: f32) -> [f32; 2] {
    let (s, c) = 0.47f32.sin_cos();
    let (a, b) = (x * c - z * s, x * s + z * c);
    [(a + 2.6 * (b / 11.0).sin() + 5.0 * (b / 37.0 + 1.0).sin()) / span, (b + 2.6 * (a / 13.0).sin() + 5.0 * (a / 41.0).sin()) / span]
}

fn ground(rim: &Rim, out: &mut Parts) {
    let mut from = 0;
    for r in RINGS {
        let (s, e) = r;
        for v in (-e..NX + e).step_by(s as usize) {
            for u in (-e..NX + e).step_by(s as usize) {
                if (-from..NX + from).contains(&u) && (-from..NX + from).contains(&v) {
                    continue;
                }
                let p = cell(rim, u, v, r);
                let normal = |u: i32, v: i32| -> V3 {
                    let at = |du: i32, dv: i32| Vec3::from(rim.node((u + du) as f32, (v + dv) as f32));
                    (at(0, s) - at(0, -s)).cross(at(s, 0) - at(-s, 0)).normalize_or(Vec3::Y).into()
                };
                let n = [normal(u, v), normal(u, v + s), normal(u + s, v + s), normal(u + s, v)];
                let kind = field(rim, u.div_euclid(LOT), v.div_euclid(LOT));
                let layer = kind.layer();
                out.put(
                    SOLID,
                    std::array::from_fn(|k| {
                        let [x, _, z] = p[k];
                        // Трава где-то гуще, где-то выгорела: пятна в десятки метров.
                        let tone = 0.55 * noise(x / 34.0, z / 34.0, rim.salt + 70) + 0.45 * noise(x / 115.0, z / 115.0, rim.salt + 71);
                        // Под лесом темно, пашня глуше луга.
                        let sky = if kind.wood() { 120.0 } else if kind == Field::Plough { 165.0 } else if kind == Field::Rye { 190.0 } else { 196.0 + 44.0 * tone };
                        (p[k], n[k], grain(x, z, layer.span()), [sky as u8, 0, (150.0 + 105.0 * tone) as u8, layer as u8])
                    }),
                );
            }
        }
        from = e;
    }
}

/// Высота полога над землёй: купола крон вразнобой.
fn canopy(x: f32, z: f32, wide: f32, salt: u32) -> f32 {
    let (i, j) = ((x / wide).floor() as i32, (z / wide).floor() as i32);
    let mut top = 4.0f32;
    for (a, b) in (0..9).map(|k| (i + k % 3 - 1, j + k / 3 - 1)) {
        let at = [(a as f32 + 0.15 + 0.7 * dice(a, b, salt)) * wide, (b as f32 + 0.15 + 0.7 * dice(a, b, salt + 1)) * wide];
        let r = ((x - at[0]).powi(2) + (z - at[1]).powi(2)) / (wide * wide * 0.62);
        top = top.max((8.0 + 5.5 * dice(a, b, salt + 2)) * (1.0 - r * 0.62));
    }
    top
}

/// Опушка неровная: край леса сдвинут туда-сюда, у соседних квадратов одинаково.
fn ragged(rim: &Rim, u: f32, v: f32) -> [f32; 2] {
    let [x, z] = rim.bend(u, v);
    // Мелкая волна только там, где клетка полога мельче неё.
    let fine = 1.0 - smooth(250.0, 900.0, outside(u, v));
    let push = |salt: u32| (noise(u / 28.0, v / 28.0, rim.salt + salt) - 0.5) * 11.0 * fine + (noise(u / 140.0, v / 140.0, rim.salt + salt + 1) - 0.5) * 40.0;
    [x + push(40), z + push(42)]
}

/// Лес сплошным пологом, у опушки стеной до земли. Внутри никто не бывает.
fn woods(rim: &Rim, plain: bool, out: &mut Parts) {
    let (e, n) = (RINGS[RINGS.len() - 1].1 / LOT, NX / LOT);
    for (i, j) in (-e..n + e).flat_map(|j| (-e..n + e).map(move |i| (i, j))) {
        let kind = field(rim, i, j);
        if (0..n).contains(&i) && (0..n).contains(&j) || !kind.wood() {
            continue;
        }
        let (u0, v0) = ((i * LOT) as f32, (j * LOT) as f32);
        let d = outside(u0 + 32.0, v0 + 32.0);
        if plain && d > PLAIN {
            continue;
        }
        let (step, wide) = if plain { if d < 500.0 { (8.0, 11.0) } else { (16.0, 24.0) } } else if d < 420.0 { (4.0, 8.0) } else if d < 1000.0 { (8.0, 12.0) } else if d < 2200.0 { (16.0, 24.0) } else { (32.0, 44.0) };
        let m = (LOT as f32 / step) as i32;
        // Сосны выше.
        let pines = kind == Field::Pines;
        // Листва слоем `Hedge`, он темнее `Leaves`: рядом кроны затеняют сами себя, а здесь теней уже нет.
        let (grow, layer) = if pines { (1.35, L::Pine as u8) } else { (1.0, L::Hedge as u8) };
        let near = |a: i32, b: i32| field(rim, i + a, j + b).wood();
        // Насколько узел у края леса: там полог ниже.
        let open: [bool; 9] = std::array::from_fn(|k| !near(k as i32 % 3 - 1, k as i32 / 3 - 1));
        let top = |u: f32, v: f32| -> V3 {
            let [x, z] = ragged(rim, u, v);
            let (a, b) = (((u - u0) / LOT as f32).clamp(0.0, 1.0), ((v - v0) / LOT as f32).clamp(0.0, 1.0));
            let to = (0..9).filter(|k| open[*k as usize]).map(|k| {
                let (di, dj) = (k % 3 - 1, k / 3 - 1);
                let far = |d: i32, a: f32| if d < 0 { a } else if d > 0 { 1.0 - a } else { 0.0 };
                far(di, a).max(far(dj, b)) * LOT as f32
            });
            // На слабом наборе деревьев перед опушкой мало, и стена леса была бы видна: полог там сходит к земле кустами.
            let edge = smooth(0.0, 15.0, to.fold(99.0, f32::min));
            [x, rim.high(x, z) + canopy(x, z, wide, rim.salt + 20) * grow * if plain { 0.14 + 0.86 * edge } else { 0.62 + 0.38 * edge }, z]
        };
        let point = |a: i32, b: i32| -> Dot {
            let (u, v) = (u0 + a as f32 * step, v0 + b as f32 * step);
            let (p, q) = (top(u, v), step * 0.5);
            let (l, r, f, k) = (top(u - q, v)[1], top(u + q, v)[1], top(u, v - q)[1], top(u, v + q)[1]);
            let h = hash(p[0] as i32, p[2] as i32, 5);
            let lean = [h & 63, h >> 6 & 63].map(|v| (v as f32 / 63.0 - 0.5) * 0.7);
            // В просветах между кронами темнее.
            let deep = (((l + r + f + k) / 4.0 - p[1]).max(0.0) / 3.0).min(1.0);
            // Лес не одного тона: где-то старше, где-то реже.
            let tone = 0.55 + 0.45 * noise(p[0] / 75.0, p[2] / 75.0, rim.salt + 24) + 0.2 * (dice(p[0] as i32, p[2] as i32, 6) - 0.5);
            (p, Vec3::new((l - r) / step + lean[0], 1.0, (f - k) / step + lean[1]).normalize().into(), [p[0] / 2.0, p[2] / 2.0], [(238.0 - 60.0 * deep) as u8, 0, ((240.0 - 130.0 * deep) * tone) as u8, layer])
        };
        let grid: Vec<Dot> = (0..=m).flat_map(|b| (0..=m).map(move |a| (a, b))).map(|(a, b)| point(a, b)).collect();
        let at = |a: i32, b: i32| grid[(b * (m + 1) + a) as usize];
        for (a, b) in (0..m * m).map(|k| (k % m, k / m)) {
            out.put(SOLID, [at(a, b), at(a, b + 1), at(a + 1, b + 1), at(a + 1, b)]);
        }
        for (di, dj) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
            if near(di, dj) {
                continue;
            }
            let n = Vec3::new(di as f32, 0.0, dj as f32);
            let edge = |k: i32| match (di, dj) {
                (-1, _) => at(0, k),
                (1, _) => at(m, m - k),
                (_, -1) => at(m - k, 0),
                _ => at(k, m),
            };
            for k in 0..m {
                let (a, b) = (edge(k), edge(k + 1));
                let uv = |p: V3| [(p[0] + p[2]) / 2.0, -p[1] / 2.0];
                let low = |q: Dot| {
                    let p = [q.0[0], rim.high(q.0[0], q.0[2]) - 2.0, q.0[2]];
                    (p, n.into(), uv(p), [150, 0, 60, layer])
                };
                let high = |q: Dot| (q.0, (n + Vec3::Y * 0.5 + Vec3::from(q.1) * 0.4).normalize().into(), uv(q.0), [215, 0, 150, layer]);
                out.put(SOLID, [low(a), low(b), high(b), high(a)]);
            }
            // Перед опушкой стоят отдельные деревья, стены леса за ними не видно.
            let every = if plain { if d < 420.0 { 8.0 } else { continue } } else if d < BOUGHS { 5.0 } else if d < 1300.0 { 9.0 } else { continue };
            for k in 0..(LOT as f32 / every) as i32 {
                let r = |n: u32| dice(i * 97 + k, j * 89 + di * 3 + dj, rim.salt + 50 + n);
                let (s, o) = ((k as f32 + r(0)) * every, 1.0 - 5.0 * r(1));
                let (u, v) = match (di, dj) {
                    (-1, _) => (u0 + o, v0 + s),
                    (1, _) => (u0 + LOT as f32 - o, v0 + s),
                    (_, -1) => (u0 + s, v0 + o),
                    _ => (u0 + s, v0 + LOT as f32 - o),
                };
                let [x, z] = ragged(rim, u, v);
                tree(out, [x, rim.high(x, z) - 0.3, z], (8.0 + 5.0 * r(2)) * grow, pines, i * 31 + j * 7 + k, if plain { plainer(d) } else { d });
            }
        }
    }
}

/// На слабом наборе ветками стоят только деревья у самой стены: мимо них смотрит камера в кадре с именами.
fn plainer(d: f32) -> f32 {
    if d < 150.0 { d.max(SHADED + 1.0) } else { d + BOUGHS }
}

/// Дерево ветками, как в городе вблизи.
fn boughs(out: &mut Parts, at: V3, size: f32, pine: bool, salt: i32, kind: u8) {
    let count = if pine { 64 } else { 58 };
    for k in 0..count {
        let r = |n: i32| dice(salt * 7 + n, k, 21);
        let turn = k as f32 * 2.4 + r(0);
        let (s, c) = turn.sin_cos();
        let t = (k as f32 + 0.5) / count as f32;
        // Ель сужается кверху, у лиственного ветки по шару, часть — внутри него.
        let (mid, n) = if pine {
            let wide = 0.25 * size * (1.0 - t).powf(0.8) * (0.55 + 0.45 * r(1));
            ([at[0] + c * wide, at[1] + size * (0.17 + 1.02 * t), at[2] + s * wide], Vec3::new(c, 0.7, s))
        } else {
            let (y, deep) = (1.0 - 2.0 * t, 0.62 + 0.38 * r(1).sqrt());
            let flat = (1.0 - y * y).sqrt() * deep;
            ([at[0] + c * flat * size * 0.33, at[1] + size * (0.62 + 0.33 * y * deep), at[2] + s * flat * size * 0.33], Vec3::new(c * flat, y * 0.8 + 0.5, s * flat))
        };
        let n: V3 = n.normalize_or(Vec3::Y).into();
        let half = size * if pine { 0.115 } else { 0.125 } * (0.85 + 0.4 * r(2));
        // Плоскость ветки: у ели лапа свисает наружу, у лиственного стоит как попало.
        let (side, up) = if pine {
            (Vec3::new(-s, 0.0, c), Vec3::new(c, -0.45 - 0.3 * r(3), s).normalize())
        } else {
            let (a, tilt) = (r(3) * TAU, (r(4) - 0.5) * 1.8);
            (Vec3::new(a.cos(), 0.0, a.sin()), Vec3::new(-a.sin() * tilt.sin(), tilt.cos(), a.cos() * tilt.sin()))
        };
        let dot = |a: f32, b: f32| -> Dot {
            let p = Vec3::from(mid) + (side * a + up * b) * half;
            let high = ((p.y - at[1]) / size).clamp(0.2, 1.0);
            (p.into(), n, [(a + 1.0) / 2.0, (1.0 - b) / 2.0], [(170.0 + 70.0 * high) as u8, 0, (60.0 + 185.0 * high) as u8, if pine { L::Twig } else { L::Sprig } as u8])
        };
        let q = [dot(-1.0, -1.0), dot(1.0, -1.0), dot(1.0, 1.0), dot(-1.0, 1.0)];
        out.put(kind, q);
        out.put(kind, [q[1], q[0], q[3], q[2]]);
    }
}

/// Отдельное дерево в d метрах от стены: рядом ветками, вдали крона неровным шаром или конусом.
fn tree(out: &mut Parts, at: V3, size: f32, pine: bool, salt: i32, d: f32) {
    let kind = if d < SHADED { TREES } else if d < BOUGHS { BRUSH } else { SOLID };
    if kind != SOLID {
        boughs(out, at, size, pine, salt, kind);
    }
    let layer = if pine { L::Pine } else { L::Hedge } as u8;
    let (round, rows) = if d < 700.0 { (7, 5) } else { (5, 4) };
    let (foot, tall, wide) = if pine { (0.16 * size, 1.1 * size, 0.24 * size) } else { (0.24 * size, 0.76 * size, 0.36 * size) };
    let point = |a: i32, b: i32| -> Dot {
        let t = b as f32 / rows as f32;
        let r = if b == rows { 0.0 } else if pine { ((1.0 - t) * 1.25).min(1.0) * smooth(-0.05, 0.12, t) } else { (PI * (0.08 + 0.92 * t)).sin().max(0.0).powf(0.75) };
        let r = r * (0.78 + 0.44 * dice(a.rem_euclid(round) + 31 * b, salt, 3)) * wide;
        let turn = (a as f32 + 0.5 * (b & 1) as f32) / round as f32;
        let (s, c) = (turn * TAU).sin_cos();
        let p = [at[0] + c * r, at[1] + foot + t * tall, at[2] + s * r];
        (p, Vec3::new(c, (t - 0.35) * 1.6, s).normalize().into(), [turn * wide * 3.0, -t * tall / 2.0], [(180.0 + 60.0 * t) as u8, 0, (70.0 + 120.0 * t) as u8, layer])
    };
    for (a, b) in (0..rows * round).filter(|_| kind == SOLID).map(|k| (k % round, k / round)) {
        out.put(kind, [point(a + 1, b), point(a, b), point(a, b + 1), point(a + 1, b + 1)]);
    }
    let r = 0.022 * size;
    for k in 0..4 {
        let v = |k: i32, y: f32| -> Dot {
            let (s, c) = (k as f32 * TAU / 4.0).sin_cos();
            ([at[0] + c * r, at[1] + y, at[2] + s * r], [c, 0.0, s], [k as f32 * 0.4, -y / 2.0], [200, 0, 200, L::Bark as u8])
        };
        out.put(kind, [v(k + 1, -0.6), v(k, -0.6), v(k, foot * 1.5), v(k + 1, foot * 1.5)]);
    }
}

/// Одинокие деревья на лугах и ряды по межам.
fn trees(rim: &Rim, plain: bool, out: &mut Parts) {
    const TO: i32 = 1400;
    let to = if plain { 480 } else { TO };
    for (u, v) in (-to..NX + to).step_by(16).flat_map(|v| (-to..NX + to).step_by(16).map(move |u| (u, v))) {
        let (fu, fv) = (u as f32 + 2.0 + 12.0 * dice(u, v, rim.salt + 11), v as f32 + 2.0 + 12.0 * dice(u, v, rim.salt + 12));
        let d = outside(fu, fv);
        if !(14.0..to as f32).contains(&d) {
            continue;
        }
        let (i, j) = (u.div_euclid(LOT), v.div_euclid(LOT));
        let kind = field(rim, i, j);
        if kind.wood() {
            continue;
        }
        // Межа — край квадрата, за которым другое поле. Посадки есть не на каждой.
        let row = |a: i32, b: i32| field(rim, i + a, j + b) != kind && hash(i, j, rim.salt + 2 + a as u32) & 1 == 0;
        let row = u.rem_euclid(LOT) == 0 && row(-1, 0) || v.rem_euclid(LOT) == 0 && row(0, -1);
        let often = if row { 0.62 } else if kind == Field::Meadow { 0.075 } else { 0.006 };
        if dice(u, v, rim.salt + 13) > often * (1.0 - 0.55 * smooth(200.0, TO as f32, d)) {
            continue;
        }
        let [x, z] = rim.bend(fu, fv);
        let road = rim.roads.iter().any(|(s, at)| {
            let (t, a) = along(*s, fu, fv);
            t > 0.0 && (a - at).abs() < 12.0
        });
        if road || rim.shore(x, z) < 6.0 {
            continue;
        }
        let pine = noise(x / 480.0, z / 480.0, rim.salt + 7) > 0.55;
        tree(out, [x, rim.high(x, z) - 0.3, z], 9.0 + 6.0 * dice(u, v, rim.salt + 14), pine, u * 3 + v, if plain { plainer(d) } else { d });
    }
}

/// Обход полосы вдоль стороны: слева направо или наоборот, чтобы лицо было сверху.
fn face_up<T: Copy>(side: usize, q: [T; 4]) -> [T; 4] {
    if matches!(side, 0 | 3) { q } else { [q[1], q[0], q[3], q[2]] }
}

/// Шоссе за воротами и деревни вдоль него.
fn roads(rim: &Rim, out: &mut Parts) {
    for &(side, at) in &rim.roads {
        let mut t = 0.0f32;
        while t < 2600.0 {
            let [u, v] = beside(side, t, at);
            let s = (ring(u, v).map_or(64, |r| r.0) as f32 / 2.0).min(16.0);
            let lift = 0.05 + s * 0.02 + smooth(200.0, 2000.0, t) * 0.9;
            let p = |t: f32, r: f32| {
                let [u, v] = beside(side, t, at + r);
                on(rim, u, v).map_or([0.0; 3], |p| [p[0], p[1] + lift, p[2]])
            };
            for (a, b, layer) in [(-4.6, -3.4, L::Gravel), (-3.4, 3.4, L::Asphalt), (3.4, 4.6, L::Gravel)] {
                out.flat(face_up(side, [p(t, a), p(t, b), p(t + s, b), p(t + s, a)]), [0.0, 1.0, 0.0], layer, 225);
            }
            t += s;
        }
        // Деревня: дома в два ряда лицом к дороге.
        let start = 230.0 + 260.0 * dice(side as i32, 1, rim.salt);
        for (k, s) in (0..11).flat_map(|k| [(k, -1.0f32), (k, 1.0)]) {
            let r = |n: u32| dice(k, side as i32 * 2 + i32::from(s > 0.0), rim.salt + 30 + n);
            let [u, v] = beside(side, start + k as f32 * 24.0 + 6.0 * r(1), at + s * (17.0 + 7.0 * r(2)));
            let [x, z] = rim.bend(u, v);
            if r(0) < 0.22 || rim.shore(x, z) < 14.0 {
                continue;
            }
            let wall = [L::BrickW, L::Siding, L::Wood, L::StuccoY, L::Brick][(r(6) * 5.0) as usize];
            let roof = [L::Tin, L::RoofR, L::Roof][(r(7) * 3.0) as usize];
            house(out, [x, rim.high(x, z), z], [7.0 + 2.0 * r(3), 8.0 + 3.0 * r(4)], (side < 2) ^ (r(5) < 0.3), wall, roof);
        }
    }
}

/// Дом с двускатной крышей. turn — конёк вдоль x.
fn house(out: &mut Parts, o: V3, [w, d]: [f32; 2], turn: bool, wall: L, roof: L) {
    let (w, d) = (w / 2.0, d / 2.0);
    let (eave, top) = (3.1, 3.1 + w * 0.8);
    let way = |x: f32, y: f32, z: f32| -> V3 { if turn { [z, y, -x] } else { [x, y, z] } };
    let at = |x: f32, y: f32, z: f32| -> V3 {
        let p = way(x, y, z);
        std::array::from_fn(|i| p[i] + o[i])
    };
    for s in [-1.0f32, 1.0] {
        // Длинная стена, торец с фронтоном, скат.
        out.flat([at(s * w, -2.0, s * d), at(s * w, -2.0, -s * d), at(s * w, eave, -s * d), at(s * w, eave, s * d)], way(s, 0.0, 0.0), wall, 225);
        out.flat([at(-s * w, -2.0, s * d), at(s * w, -2.0, s * d), at(s * w, eave, s * d), at(-s * w, eave, s * d)], way(0.0, 0.0, s), wall, 235);
        out.flat([at(-s * w, eave, s * d), at(s * w, eave, s * d), at(0.0, top, s * d), at(0.0, top, s * d)], way(0.0, 0.0, s), wall, 235);
        let (x, y, z) = (s * (w + 0.5), eave - 0.4, s * (d + 0.5));
        out.flat([at(x, y, z), at(x, y, -z), at(0.0, top + 0.1, -z), at(0.0, top + 0.1, z)], way(s * 0.62, 0.78, 0.0), roof, 255);
        for k in [-0.5f32, 0.5] {
            let (x, a, b) = (s * (w + 0.04), s * (k * d - 0.55), s * (k * d + 0.55));
            out.flat([at(x, 1.0, b), at(x, 1.0, a), at(x, 2.3, a), at(x, 2.3, b)], way(s, 0.0, 0.0), L::CarGlass, 200);
            let (z, a, b) = (s * (d + 0.04), s * (k * w - 0.5), s * (k * w + 0.5));
            out.flat([at(a, 1.0, z), at(b, 1.0, z), at(b, 2.3, z), at(a, 2.3, z)], way(0.0, 0.0, s), L::CarGlass, 200);
        }
    }
}

/// Точка нарисованной земли под местом (x, z).
fn under(rim: &Rim, x: f32, z: f32) -> Option<V3> {
    let (mut u, mut v) = (x, z);
    for _ in 0..4 {
        let [a, b] = rim.bend(u, v);
        (u, v) = (u + x - a, v + z - b);
    }
    on(rim, u, v)
}

/// Зеркало реки лентой: края спрятаны в берегах. Вдоль воды полоса песка по самой земле.
fn water(rim: &Rim, out: &mut Parts) {
    for s in &rim.streams {
        // Дальше полосу не разглядеть, а клетка земли крупнее её самой.
        let mut t = 0.0f32;
        while t < 760.0 {
            let long = if t < 190.0 { 2.0 } else { 6.0 };
            let line = |t: f32, side: f32, r: f32| {
                let shift = 1.6 * (noise(t / 7.0, side * 9.0, rim.salt + 60) - 0.5) * r.clamp(0.0, 1.0);
                // Поперёк русла, а не вдоль края: на наклонном полоса иначе сузится.
                let k = (s.mid(t + 4.0) - s.mid((t - 4.0).max(0.0))) / 8.0;
                let off = side * (s.wide(t) + r + shift) * (1.0 + k * k).sqrt();
                let [x, z] = beside(s.side, t, s.mid(t) + off);
                under(rim, x, z).map_or([x, POND - 1.0, z], |p| [x, p[1] + 0.05 + t * 0.0006, z])
            };
            for side in [-1.0f32, 1.0] {
                for (a, b) in [(-1.6, 0.2), (0.2, 2.0), (2.0, 3.6)] {
                    let q = [line(t, side, a), line(t, side, b), line(t + long, side, b), line(t + long, side, a)];
                    let q = if side < 0.0 { [q[1], q[0], q[3], q[2]] } else { q };
                    out.flat(face_up(s.side, q), [0.0, 1.0, 0.0], L::Sand, 215);
                }
            }
            t += long;
        }
        let mut t = 0.0f32;
        while t < RINGS[RINGS.len() - 1].1 as f32 - 200.0 {
            let long = 8.0 + t * 0.02;
            let row = |t: f32| {
                [-1.0f32, -0.5, 0.0, 0.5, 1.0].map(|k| -> Dot {
                    let half = s.wide(t) + 7.0;
                    let [x, z] = beside(s.side, t, s.mid(t) + k * half * 1.25);
                    let deep = ((1.0 - k.abs()) * half).min(3.0);
                    ([x, POND, z], [0.0, 1.0, 0.0], [deep, deep], [240, 0, 255, 255])
                })
            };
            let (a, b) = (row(t), row(t + long));
            for k in 0..4 {
                out.put(WATER, face_up(s.side, [a[k], a[k + 1], b[k + 1], b[k]]));
            }
            t += long;
        }
    }
}

/// Вся картинка за стеной.
fn paint(rim: &Rim, plain: bool) -> Parts {
    let mut out = Parts::default();
    ground(rim, &mut out);
    woods(rim, plain, &mut out);
    trees(rim, plain, &mut out);
    roads(rim, &mut out);
    water(rim, &mut out);
    out
}

type Ready = Vec<((i32, i32, u8), (Mesh, Aabb))>;
#[derive(Component)]
struct Beyond;
#[derive(Resource, Default)]
pub struct Horizon {
    task: Option<Task<Ready>>,
    on: bool,
    /// Дальше стольких метров от стены ничего не строится.
    edge: f32,
}
impl Horizon {
    /// Всё, что должно быть видно за стеной, уже собрано.
    pub fn ready(&self) -> bool {
        self.on && self.task.is_none()
    }
}

/// Собрать, когда дальности хватает, чтобы это увидеть, и убрать, когда нет. Финал улетает за стену на любом наборе.
fn build(mut commands: Commands, mut h: ResMut<Horizon>, s: Res<Session>, (q, film): (Res<Quality>, Res<Film>), looks: Res<Looks>, mut meshes: ResMut<Assets<Mesh>>, all: Query<Entity, With<Beyond>>) {
    let far = q.reach() >= chunks::VAST_FROM;
    let want = far || film.on;
    // На полкилометра видна только полоса у самой стены, остальное всё равно в тумане. Финал смотрит дальше любой настройки.
    let edge = if q.sight() < 1000.0 && !film.on { q.sight() } else { f32::MAX };
    if (want, edge) != (h.on, h.edge) {
        *h = Horizon { on: want, edge, task: None };
        all.iter().for_each(|e| commands.entity(e).despawn());
        if want {
            let rim = Rim::new(s.city());
            let plain = !far || !q.rich();
            h.task = Some(AsyncComputeTaskPool::get().spawn(async move {
                let near = |k: &(i32, i32, u8), mut b: Buf| {
                    if edge < f32::MAX {
                        b.keep(|p| outside(k.0 as f32 * PART + p[0], k.1 as f32 * PART + p[2]) < edge);
                    }
                    b
                };
                paint(&rim, plain).0.into_iter().filter_map(|(k, b)| Some((k, chunks::mesh(near(&k, b))?))).collect()
            }));
        }
    }
    let Some(ready) = h.task.as_mut().and_then(check_ready) else { return };
    h.task = None;
    for ((x, z, kind), (m, aabb)) in ready {
        let mut e = commands.spawn((Beyond, Mesh3d(meshes.add(m)), aabb, Transform::from_xyz(x as f32 * PART, 0.0, z as f32 * PART)));
        match kind {
            WATER => e.insert(MeshMaterial3d(looks.water.clone())),
            SOLID => e.insert(MeshMaterial3d(looks.solid.clone())),
            _ => e.insert(MeshMaterial3d(looks.cut.clone())),
        };
        if kind != TREES {
            e.insert(NotShadowCaster);
        }
    }
}
/// Камера видит до самых холмов, а на малой дальности — докуда не всё закрыл туман: что за ним, того не рисуем.
fn look(q: Res<Quality>, film: Res<Film>, mut eye: Single<&mut Projection, With<Eye>>) {
    let far = if film.on || q.sight() > 1000.0 { FAR } else { q.sight() + 16.0 };
    if matches!(&**eye, Projection::Perspective(p) if p.far != far)
        && let Projection::Perspective(p) = &mut **eye
    {
        p.far = far;
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Horizon>().add_systems(Update, (build, look).run_if(in_state(Phase::Play)));
    app.add_systems(OnExit(Phase::Play), |mut commands: Commands, mut h: ResMut<Horizon>, all: Query<Entity, With<Beyond>>| {
        all.iter().for_each(|e| commands.entity(e).despawn());
        *h = Horizon::default();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Картинка за стеной недорогая, грани смотрят наружу, а земля нигде не заходит в город.
    #[test]
    fn beyond_is_light_and_outside() {
        for seed in [2, 5] {
            let c = City::shared(seed, sim::Size::default());
            let t = std::time::Instant::now();
            let rim = Rim::new(&c);
            assert!(rim.streams.len() >= 2, "{:?}", rim.streams);
            let parts = paint(&rim, false);
            let quads: usize = parts.0.values().map(Buf::quads).sum();
            let plain: usize = paint(&rim, true).0.values().map(Buf::quads).sum();
            println!("на слабом наборе граней {plain}");
            assert!(plain < 200_000);
            println!("номер {seed}: граней {quads}, кусков {}, {:.0} мс, вода {:?}", parts.0.len(), t.elapsed().as_secs_f32() * 1000.0, rim.streams);
            assert!(quads < 700_000);
            // Ветки видны с двух сторон, у них лица нет.
            for ((x, z, kind), b) in parts.0.iter().filter(|p| p.0.2 < TREES) {
                let o = Vec3::new(*x as f32 * PART, 0.0, *z as f32 * PART);
                for t in b.index.chunks(3) {
                    let [p, q, r] = [t[0], t[1], t[2]].map(|i| Vec3::from(b.pos[i as usize]));
                    let n = (q - p).cross(r - p).normalize_or_zero();
                    // Нормали полога сглажены: на крутой кроне они отворачиваются от грани, но вниз полог не смотрит.
                    assert!(n.dot(Vec3::from(b.normal[t[0] as usize])) > -0.05 || n.y > 0.0, "вид {kind}: грань наизнанку у {:?}, слой {}", p + o, b.tint[t[0] as usize][3]);
                    let mid = (p + q + r) / 3.0 + o;
                    assert!(outside(mid.x, mid.z) > 0.0 || mid.y < LAND + 0.2, "{mid:?}");
                }
            }
        }
    }

    /// На стыке колец нет ни ступенек, ни щелей: с обеих сторон та же высота.
    #[test]
    fn rings_meet() {
        let rim = Rim::new(&City::shared(5, sim::Size::default()));
        for r in RINGS.windows(2) {
            let e = r[0].1 as f32;
            for k in 0..400 {
                let v = -e + k as f32 * (SIDE + 2.0 * e) / 400.0 + 0.3;
                let (a, b) = (on(&rim, -e + 0.001, v).unwrap(), on(&rim, -e - 0.001, v).unwrap());
                assert!((a[1] - b[1]).abs() < 0.02, "{r:?} {v}: {a:?} {b:?}");
            }
        }
    }
}
