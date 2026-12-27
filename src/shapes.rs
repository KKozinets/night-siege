//! Модели из простых тел: бруски со снятой фаской, трубки, шары. Из них собраны оружие и вещи.
//! Живые фигуры лепит `sculpt`. Цвет, вещество и место точки лежат в вершинах, материал `look::ModelMaterial` один на всех.
use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};
use std::f32::consts::TAU;

/// Из чего сделано: шейдер по номеру рисует плетение, царапины, волокно и блеск.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Stuff {
    Paint,
    Cloth,
    Flesh,
    Steel,
    Wood,
    Rubber,
    /// Мокрое: кровь, глаза, слизистая.
    Wet,
    /// Лицо живого и лицо мёртвого: черты рисует шейдер.
    Face,
    Dead,
    Hair,
    /// Ткань на живом: без грязи и глубоких заломов, которые шейдер рисует на мертвецах.
    Neat,
}

/// Краска точки: цвет в линейном пространстве, вещество, шероховатость.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Ink {
    pub color: [f32; 3],
    pub stuff: Stuff,
    pub rough: f32,
}
impl Ink {
    pub const fn new(color: [f32; 3], stuff: Stuff) -> Self {
        let rough = match stuff {
            Stuff::Paint => 0.62,
            Stuff::Cloth | Stuff::Neat => 0.95,
            Stuff::Flesh => 0.6,
            Stuff::Steel => 0.38,
            Stuff::Wood => 0.68,
            Stuff::Rubber => 0.8,
            Stuff::Wet => 0.16,
            Stuff::Face => 0.55,
            Stuff::Dead => 0.62,
            Stuff::Hair => 0.7,
        };
        Ink { color, stuff, rough }
    }
    pub const fn rough(self, rough: f32) -> Self {
        Ink { rough, ..self }
    }
    pub fn dim(self, k: f32) -> Self {
        Ink { color: self.color.map(|v| v * k), ..self }
    }
}
impl From<[f32; 3]> for Ink {
    fn from(c: [f32; 3]) -> Self {
        Ink::new(c, Stuff::Paint)
    }
}

#[derive(Clone, Copy, PartialEq)]
// Блок копируют при лепке, а живут они доли секунды: место внутри дешевле отдельной памяти.
#[allow(clippy::large_enum_variant)]
enum Form {
    /// Брусок с фаской такой ширины.
    Bar(f32),
    /// Трубка вдоль оси 0..3; во сколько раз дальний конец толще ближнего.
    Tube(usize, f32),
    Ball,
    /// Гладкое тело по сечениям вдоль Z: z, низ, верх, полуширина внизу и вверху, скругление. Место и поворот — от начала модели.
    Loft(&'static [[f32; 6]]),
    /// Вырезано из листа по контуру: z, y и радиус угла, контур замкнут. Толщина по X, затем фаска.
    Cut(&'static [[f32; 3]], f32),
    /// Точёное вокруг оси 0..3: место на оси и радиус. На изломах снята узкая фаска.
    Lathe(usize, &'static [[f32; 2]]),
    /// Гнутый пруток: точки и толщина в каждой, сколько их, замкнут ли. У плоского ширина всегда по X.
    Wire([[f32; 4]; WIRE], usize, bool, bool),
}
/// Больше точек у прутка не бывает.
pub const WIRE: usize = 14;

/// Простое тело: середина, размер по осям, поворот, краска.
#[derive(Clone, Copy)]
pub struct Block {
    at: Vec3,
    size: Vec3,
    turn: Quat,
    form: Form,
    ink: Ink,
    /// Круглое без видимых граней: у того, что держат перед глазами.
    round: bool,
    /// Какой части оружия принадлежит, см. `arms::Part`.
    pub part: u8,
}
impl Block {
    pub fn new(at: [f32; 3], size: [f32; 3], ink: impl Into<Ink>) -> Self {
        let size = Vec3::from(size);
        Block { at: at.into(), size, turn: Quat::IDENTITY, form: Form::Bar((size.min_element() * 0.22).min(0.012)), ink: ink.into(), round: false, part: 0 }
    }
    /// Тело по сечениям вдоль Z, см. `Form::Loft`.
    pub fn loft(rows: &'static [[f32; 6]], ink: impl Into<Ink>) -> Self {
        Block { at: Vec3::ZERO, size: Vec3::ONE, turn: Quat::IDENTITY, form: Form::Loft(rows), ink: ink.into(), round: false, part: 0 }
    }
    /// Деталь из листа толщиной `wide`, см. `Form::Cut`.
    pub fn cut(rows: &'static [[f32; 3]], wide: f32, ink: impl Into<Ink>) -> Self {
        Block { size: Vec3::new(wide, 1.0, 1.0), form: Form::Cut(rows, (wide * 0.16).min(0.0022)), ..Block::loft(&[], ink) }
    }
    /// Точёное тело вокруг оси, см. `Form::Lathe`.
    pub fn lathe(axis: usize, rows: &'static [[f32; 2]], ink: impl Into<Ink>) -> Self {
        Block { form: Form::Lathe(axis, rows), ..Block::loft(&[], ink) }
    }
    /// Круглый пруток плавно через точки; четвёртое число — во сколько раз он толще в этом месте.
    pub fn wire(way: &[[f32; 4]], d: f32, ink: impl Into<Ink>) -> Self {
        let n = way.len().min(WIRE);
        Block { size: Vec3::new(d, d, 1.0), form: Form::Wire(std::array::from_fn(|i| way[i.min(n - 1)]), n, false, true), ..Block::loft(&[], ink) }
    }
    /// То же плоской полосой: ширина по X и толщина.
    pub fn strip(way: &[[f32; 4]], [wide, thick]: [f32; 2], ink: impl Into<Ink>) -> Self {
        let mut b = Block::wire(way, 1.0, ink);
        b.size = Vec3::new(wide, thick, 1.0);
        if let Form::Wire(.., round) = &mut b.form {
            *round = false;
        }
        b
    }
    /// Кольцо из прутка: последняя точка снова соединяется с первой.
    pub fn joined(mut self) -> Self {
        if let Form::Wire(_, _, shut, _) = &mut self.form {
            *shut = true;
        }
        self
    }
    /// Растянуть точёное или вырезанное.
    pub fn grown(mut self, k: [f32; 3]) -> Self {
        self.size *= Vec3::from(k);
        self
    }
    /// Перенести начало.
    pub fn at(mut self, at: [f32; 3]) -> Self {
        self.at = at.into();
        self
    }
    pub fn lift(mut self, y: f32) -> Self {
        self.at.y += y;
        self
    }
    pub fn part(mut self, k: u8) -> Self {
        self.part = k;
        self
    }
    /// Больше граней у трубок и шаров.
    pub fn round(mut self) -> Self {
        self.round = true;
        self
    }
    /// Круглая вдоль оси 0..3.
    pub fn tube(mut self, axis: usize) -> Self {
        self.form = Form::Tube(axis, 1.0);
        self
    }
    /// Круглая и сходящаяся: дальний конец толще ближнего в k раз.
    pub fn cone(mut self, axis: usize, k: f32) -> Self {
        self.form = Form::Tube(axis, k);
        self
    }
    pub fn ball(mut self) -> Self {
        self.form = Form::Ball;
        self
    }
    /// Повернуть вокруг своей середины.
    pub fn turn(mut self, q: Quat) -> Self {
        self.turn = q * self.turn;
        self
    }
    pub fn tip(self, axis: usize, a: f32) -> Self {
        self.turn(Quat::from_axis_angle([Vec3::X, Vec3::Y, Vec3::Z][axis], a))
    }
    pub fn bevel(mut self, r: f32) -> Self {
        self.form = match self.form {
            Form::Cut(rows, _) => Form::Cut(rows, r),
            _ => Form::Bar(r),
        };
        self
    }
}

/// Готовая модель: вершины с нормалями и красками.
#[derive(Default, Clone)]
pub struct Solid {
    pub at: Vec<Vec3>,
    pub normal: Vec<Vec3>,
    pub ink: Vec<Ink>,
    pub index: Vec<u32>,
}
impl Solid {
    pub fn push(&mut self, p: Vec3, n: Vec3, ink: Ink) -> u32 {
        self.at.push(p);
        self.normal.push(n);
        self.ink.push(ink);
        self.at.len() as u32 - 1
    }
    /// Треугольник, повёрнутый лицом туда, куда смотрят его нормали.
    pub fn tri(&mut self, a: u32, b: u32, c: u32) {
        let [p, q, r] = [a, b, c].map(|i| self.at[i as usize]);
        let out = (q - p).cross(r - p);
        if out.length_squared() < 1e-16 {
            return;
        }
        let n = self.normal[a as usize] + self.normal[b as usize] + self.normal[c as usize];
        self.index.extend(if out.dot(n) >= 0.0 { [a, b, c] } else { [a, c, b] });
    }
    pub fn quad(&mut self, q: [u32; 4]) {
        self.tri(q[0], q[1], q[2]);
        self.tri(q[0], q[2], q[3]);
    }

    pub fn block(&mut self, b: &Block) {
        let put = |s: &mut Self, p: Vec3, n: Vec3, k: f32| s.push(b.at + b.turn * p, (b.turn * n).normalize_or(Vec3::Y), b.ink.dim(k));
        match b.form {
            Form::Bar(r) => {
                let half = b.size * 0.5;
                let r = r.min(half.min_element() * 0.9);
                // У каждого угла по вершине на каждую из трёх граней, между ними фаски.
                let sign = |c: usize, a: usize| if c >> a & 1 == 1 { 1.0 } else { -1.0 };
                let v: [[u32; 3]; 8] = std::array::from_fn(|c| {
                    std::array::from_fn(|f| {
                        let p = Vec3::from_array(std::array::from_fn(|a| sign(c, a) * (half[a] - if a == f { 0.0 } else { r })));
                        let mut n = Vec3::ZERO;
                        n[f] = sign(c, f);
                        // Низ темнее верха: форма читается и в тени.
                        put(self, p, n, 0.9 + 0.1 * (b.turn * p).y.signum())
                    })
                });
                for f in 0..3 {
                    let (u, w) = ((f + 1) % 3, (f + 2) % 3);
                    for side in 0..2 {
                        let c = |a: usize, b: usize| side << f | a << u | b << w;
                        self.quad([v[c(0, 0)][f], v[c(1, 0)][f], v[c(1, 1)][f], v[c(0, 1)][f]]);
                        // Фаска вдоль оси f между гранями u и w.
                        let e = |a: usize, b: usize| a << f | side << u | b << w;
                        for b in 0..2 {
                            self.quad([v[e(0, b)][u], v[e(1, b)][u], v[e(1, b)][w], v[e(0, b)][w]]);
                        }
                    }
                }
                for c in v {
                    self.tri(c[0], c[1], c[2]);
                }
            }
            Form::Tube(axis, k) => {
                let (u, w) = ((axis + 1) % 3, (axis + 2) % 3);
                let (ru, rw, half) = (b.size[u] * 0.5, b.size[w] * 0.5, b.size[axis] * 0.5);
                let thick = ru.max(rw);
                let sides = if thick < 0.012 { 5 } else if thick < 0.03 { 7 } else if thick < 0.07 { 9 } else if thick < 0.25 { 12 } else { 16 };
                let sides = if !b.round { sides } else if thick < 0.006 { 8 } else if thick < 0.012 { 12 } else { 20 };
                let lip = (thick * 0.25).min(half * 0.5).min(0.01);
                // Торец, фаска, стенка, фаска, торец.
                let rings = [(-half, 1.0, 0.8, -1.0), (-half, 1.0, 0.86, -0.7), (-half + lip, 1.0, 1.0, 0.0), (half - lip, k, 1.0, 0.0), (half, k, 0.86, 0.7), (half, k, 0.8, 1.0)];
                let mut old: Vec<u32> = vec![];
                for (z, grow, r, lean) in rings {
                    let ring: Vec<u32> = (0..sides)
                        .map(|i| {
                            let (s, c) = (i as f32 / sides as f32 * TAU).sin_cos();
                            let (mut p, mut n) = (Vec3::ZERO, Vec3::ZERO);
                            let shrink = 1.0 - (1.0 - r) * (lip / thick.max(1e-5) * 5.0).min(1.0);
                            (p[axis], p[u], p[w]) = (z, c * ru * grow * shrink, s * rw * grow * shrink);
                            let flat = 1.0 - f32::abs(lean);
                            (n[axis], n[u], n[w]) = (lean, c * flat * rw.max(1e-4), s * flat * ru.max(1e-4));
                            if flat > 0.0 {
                                let len = (n[u] * n[u] + n[w] * n[w]).sqrt();
                                (n[u], n[w]) = (n[u] / len * flat, n[w] / len * flat);
                            }
                            put(self, p, n, 1.0)
                        })
                        .collect();
                    for i in 0..old.len() {
                        let j = (i + 1) % sides;
                        self.quad([old[i], old[j], ring[j], ring[i]]);
                    }
                    if f32::abs(lean) == 1.0 {
                        for i in 1..sides - 1 {
                            self.tri(ring[0], ring[i], ring[i + 1]);
                        }
                    }
                    old = ring;
                }
            }
            Form::Loft(rows) => {
                const N: usize = 16;
                // Скруглённый прямоугольник против часовой стрелки, по четыре точки на угол, вместе с направлением наружу.
                let ring = |[z, y0, y1, w0, w1, r]: [f32; 6]| -> [(Vec3, Vec3); N] {
                    std::array::from_fn(|i| {
                        let (q, t) = (i / 4, (i % 4) as f32 / 3.0);
                        let (sx, up) = ([1.0, 1.0, -1.0, -1.0][q], q == 1 || q == 2);
                        let w = if up { w1 } else { w0 };
                        let r = r.min(w).min((y1 - y0) * 0.5);
                        let (s, c) = ((q as f32 - 1.0 + t) * TAU / 4.0).sin_cos();
                        (Vec3::new(sx * (w - r) + c * r, if up { y1 - r } else { y0 + r } + s * r, z), Vec3::new(c, s, 0.0))
                    })
                };
                let all: Vec<[(Vec3, Vec3); N]> = rows.iter().map(|r| ring(*r)).collect();
                let ids: Vec<Vec<u32>> = (0..all.len())
                    .map(|i| {
                        let (a, c) = (&all[i.saturating_sub(1)], &all[(i + 1).min(all.len() - 1)]);
                        (0..N)
                            .map(|j| {
                                let (p, n) = all[i][j];
                                // Наклон вдоль тела и по кругу вместе дают нормаль.
                                let along = c[j].0 - a[j].0;
                                let n = (n - along * n.dot(along) / along.length_squared().max(1e-12)).normalize_or(n);
                                put(self, p, n, 0.92 + 0.08 * n.y)
                            })
                            .collect()
                    })
                    .collect();
                for w in ids.windows(2) {
                    for j in 0..N {
                        let k = (j + 1) % N;
                        self.quad([w[0][j], w[0][k], w[1][k], w[1][j]]);
                    }
                }
                for (row, other) in [(&all[0], &all[1]), (&all[all.len() - 1], &all[all.len() - 2])] {
                    let n = Vec3::Z * (row[0].0.z - other[0].0.z).signum();
                    let cap: Vec<u32> = row.iter().map(|(p, _)| put(self, *p, n, 0.95)).collect();
                    for j in 1..N - 1 {
                        self.tri(cap[0], cap[j], cap[j + 1]);
                    }
                }
            }
            Form::Cut(rows, r) => {
                let edge: Vec<Edge> = outline(rows, b.round).into_iter().map(|e| Edge { at: e.at * b.size.zy(), ..e }).collect();
                let half = b.size.x * 0.5;
                let r = r.min(half * 0.9);
                let side = |s: &mut Self, x: f32| {
                    // Стенка, фаска и щека; у стёртого металла кромка светлее.
                    let worn = if b.ink.stuff == Stuff::Steel { 1.25 } else { 1.06 };
                    let wall: Vec<u32> = edge.iter().map(|e| put(s, Vec3::new(x * (half - r), e.at.y, e.at.x), Vec3::new(0.0, e.out.y, e.out.x), 0.92 + 0.08 * e.out.y)).collect();
                    let rim: Vec<u32> = edge.iter().map(|e| put(s, Vec3::new(x * (half - r * 0.35), e.at.y - e.miter.y * r * 0.35, e.at.x - e.miter.x * r * 0.35), Vec3::new(x, e.out.y, e.out.x), worn)).collect();
                    let cheek: Vec<u32> = edge.iter().map(|e| put(s, Vec3::new(x * half, e.at.y - e.miter.y * r, e.at.x - e.miter.x * r), Vec3::X * x, 1.0)).collect();
                    (wall, rim, cheek)
                };
                let (a, c) = (side(self, -1.0), side(self, 1.0));
                let flat: Vec<Vec2> = edge.iter().map(|e| e.at - e.miter * r).collect();
                let n = edge.len();
                for i in 0..n {
                    let j = (i + 1) % n;
                    self.quad([a.0[i], a.0[j], c.0[j], c.0[i]]);
                    for (w, m, k) in [&a, &c] {
                        self.quad([w[i], w[j], m[j], m[i]]);
                        self.quad([m[i], m[j], k[j], k[i]]);
                    }
                }
                for [i, j, k] in ears(&flat) {
                    self.tri(a.2[i], a.2[j], a.2[k]);
                    self.tri(c.2[i], c.2[j], c.2[k]);
                }
            }
            Form::Lathe(axis, rows) => {
                let (u, w) = ((axis + 1) % 3, (axis + 2) % 3);
                let thick = rows.iter().fold(0.0f32, |a, r| a.max(r[1])) * b.size[u].max(b.size[w]);
                let sides = match (b.round, thick) {
                    (true, t) if t < 0.008 => 12,
                    (true, t) if t < 0.03 => 24,
                    (true, _) => 36,
                    (false, t) if t < 0.008 => 7,
                    (false, t) if t < 0.03 => 12,
                    (false, _) => 18,
                };
                let line: Vec<Vec2> = rows.iter().map(|r| Vec2::from(*r)).collect();
                let way = |i: usize| (line[i + 1] - line[i]).normalize_or(Vec2::X);
                let out = |d: Vec2| Vec2::new(-d.y, d.x);
                // Точка на оси и её нормаль: на изломе две, между ними фаска.
                let mut ring: Vec<(Vec2, Vec2)> = vec![];
                for i in 0..line.len() {
                    if i == 0 || i + 1 == line.len() {
                        ring.push((line[i], out(way(if i == 0 { 0 } else { i - 1 }))));
                        continue;
                    }
                    let (d, e) = (way(i - 1), way(i));
                    if d.dot(e) > 0.86 {
                        ring.push((line[i], out((d + e).normalize_or(e))));
                    } else {
                        let r = |k: usize| ((line[k + 1] - line[k]).length() * 0.3).min(0.0012);
                        ring.push((line[i] - d * r(i - 1), out(d)));
                        ring.push((line[i] + e * r(i), out(e)));
                    }
                }
                let mut old: Vec<u32> = vec![];
                for (p, n) in ring {
                    let new: Vec<u32> = (0..sides)
                        .map(|i| {
                            let (s, c) = (i as f32 / sides as f32 * TAU).sin_cos();
                            let (mut q, mut m) = (Vec3::ZERO, Vec3::ZERO);
                            (q[axis], q[u], q[w]) = (p.x * b.size[axis], c * p.y * b.size[u], s * p.y * b.size[w]);
                            (m[axis], m[u], m[w]) = (n.x / b.size[axis], c * n.y / b.size[u], s * n.y / b.size[w]);
                            put(self, q, m, 1.0)
                        })
                        .collect();
                    for i in 0..old.len() {
                        let j = (i + 1) % sides;
                        self.quad([old[i], old[j], new[j], new[i]]);
                    }
                    old = new;
                }
                // Открытый конец закрыт плоско.
                for (r, way) in [(rows[0], -1.0), (rows[rows.len() - 1], 1.0)] {
                    if r[1] > 1e-5 {
                        let cap: Vec<u32> = (0..sides)
                            .map(|i| {
                                let (s, c) = (i as f32 / sides as f32 * TAU).sin_cos();
                                let (mut q, mut m) = (Vec3::ZERO, Vec3::ZERO);
                                (q[axis], q[u], q[w]) = (r[0] * b.size[axis], c * r[1] * b.size[u], s * r[1] * b.size[w]);
                                m[axis] = way;
                                put(self, q, m, 0.96)
                            })
                            .collect();
                        for i in 1..sides - 1 {
                            self.tri(cap[0], cap[i], cap[i + 1]);
                        }
                    }
                }
            }
            Form::Wire(way, n, shut, round) => {
                let (wide, thick) = (b.size.x * 0.5, b.size.y * 0.5);
                let fine = if b.round { 4 } else { 2 };
                let at = |i: i32| Vec4::from(way[if shut { i.rem_euclid(n as i32) } else { i.clamp(0, n as i32 - 1) } as usize]);
                let spans = if shut { n } else { n - 1 };
                let mut line: Vec<Vec4> = vec![];
                for i in 0..spans as i32 {
                    let [a, c, d, e] = [at(i - 1), at(i), at(i + 1), at(i + 2)];
                    for k in 0..fine {
                        let t = k as f32 / fine as f32;
                        line.push(0.5 * (2.0 * c + (d - a) * t + (2.0 * a - 5.0 * c + 4.0 * d - e) * t * t + (3.0 * c - a - 3.0 * d + e) * t * t * t));
                    }
                }
                if !shut {
                    line.push(at(n as i32 - 1));
                }
                let m = line.len();
                let along = |i: usize| {
                    let (a, c) = if shut { ((i + m - 1) % m, (i + 1) % m) } else { (i.saturating_sub(1), (i + 1).min(m - 1)) };
                    (line[c].truncate() - line[a].truncate()).normalize_or(Vec3::Z)
                };
                // Сечение: круг или полоса со снятыми углами.
                let sides = if !round { 8 } else if b.round { if wide < 0.004 { 8 } else { 14 } } else if wide < 0.006 { 5 } else { 8 };
                let shape: Vec<(Vec2, Vec2)> = (0..sides)
                    .map(|i| {
                        if round {
                            let (s, c) = (i as f32 / sides as f32 * TAU).sin_cos();
                            return (Vec2::new(c * wide, s * wide), Vec2::new(c, s));
                        }
                        let r = wide.min(thick) * 0.4;
                        let (x, y) = ([1.0, 1.0, -1.0, -1.0][i / 2], [-1.0, 1.0, 1.0, -1.0][i / 2]);
                        // Две точки на угол: одна на боковой стороне, другая на верхней или нижней.
                        if matches!(i, 1 | 2 | 5 | 6) { (Vec2::new(x * wide, y * (thick - r)), Vec2::X * x) } else { (Vec2::new(x * (wide - r), y * thick), Vec2::Y * y) }
                    })
                    .collect();
                let mut side = if round { along(0).any_orthonormal_vector() } else { Vec3::X };
                let first = side;
                let mut rings: Vec<Vec<u32>> = vec![];
                for i in 0..m {
                    let d = along(i);
                    side = if round { (side - d * side.dot(d)).normalize_or(d.any_orthonormal_vector()) } else { Vec3::X };
                    let up = d.cross(side);
                    let k = line[i].w;
                    rings.push(shape.iter().map(|(p, n)| put(self, line[i].truncate() + (side * p.x + up * p.y) * k, side * n.x + up * n.y, 1.0)).collect());
                }
                // У кольца рамка могла провернуться: начало следующего круга ищем ближайшее.
                let slip = if shut && round {
                    let d = along(0);
                    let last = (side - d * side.dot(d)).normalize_or(first);
                    let a = first.dot(d.cross(last)).atan2(first.dot(last));
                    (a / TAU * sides as f32).round() as i32
                } else {
                    0
                };
                for i in 0..if shut { m } else { m - 1 } {
                    let j = (i + 1) % m;
                    let move_by = if j == 0 { -slip } else { 0 };
                    let pick = |k: usize| rings[j][(k as i32 + move_by).rem_euclid(sides as i32) as usize];
                    for k in 0..sides {
                        let l = (k + 1) % sides;
                        self.quad([rings[i][k], rings[i][l], pick(l), pick(k)]);
                    }
                }
                if !shut {
                    for (r, d) in [(0, -along(0)), (m - 1, along(m - 1))] {
                        let cap: Vec<u32> = rings[r].iter().map(|i| *i as usize).collect::<Vec<_>>().into_iter().map(|i| self.push(self.at[i], (b.turn * d).normalize_or(Vec3::Y), self.ink[i])).collect();
                        for k in 1..sides - 1 {
                            self.tri(cap[0], cap[k], cap[k + 1]);
                        }
                    }
                }
            }
            Form::Ball => {
                let (rows, cols) = if b.round { (16, 28) } else { (8, 12) };
                let mut old: Vec<u32> = vec![];
                for r in 0..=rows {
                    let (sr, cr) = (r as f32 / rows as f32 * TAU / 2.0).sin_cos();
                    let ring: Vec<u32> = (0..cols)
                        .map(|i| {
                            let (s, c) = (i as f32 / cols as f32 * TAU).sin_cos();
                            let n = Vec3::new(c * sr, cr, s * sr);
                            put(self, n * b.size * 0.5, n / b.size.max(Vec3::splat(1e-4)), 1.0)
                        })
                        .collect();
                    for i in 0..old.len() {
                        let j = (i + 1) % cols;
                        self.quad([old[i], old[j], ring[j], ring[i]]);
                    }
                    old = ring;
                }
            }
        }
    }

    pub fn add(&mut self, o: &Solid) {
        let k = self.at.len() as u32;
        self.at.extend(&o.at);
        self.normal.extend(&o.normal);
        self.ink.extend(&o.ink);
        self.index.extend(o.index.iter().map(|i| i + k));
    }
    pub fn moved(mut self, t: Transform) -> Solid {
        self.at.iter_mut().for_each(|p| *p = t.transform_point(*p));
        self.normal.iter_mut().for_each(|n| *n = t.rotation * *n);
        self
    }

    /// Сетка для материала моделей: место точки уходит в развёртку, вещество рядом с ним, шероховатость в четвёртый канал цвета.
    pub fn mesh(&self) -> Mesh {
        self.parted().raw()
    }
    /// Вещество внутри треугольника одно: на границе точки удваиваются, иначе между тканью и кожей проступали бы чужие вещества.
    pub fn parted(&self) -> Solid {
        let mut s = self.clone();
        let mut twins = std::collections::BTreeMap::<(u32, u8), u32>::new();
        for t in s.index.chunks_mut(3) {
            let kind = |i: u32| self.ink[i as usize].stuff;
            let main = if kind(t[1]) == kind(t[2]) { kind(t[1]) } else { kind(t[0]) };
            for i in t {
                if kind(*i) != main {
                    *i = *twins.entry((*i, main as u8)).or_insert_with(|| {
                        let k = *i as usize;
                        s.at.push(self.at[k]);
                        s.normal.push(self.normal[k]);
                        s.ink.push(Ink { stuff: main, ..self.ink[k] });
                        s.at.len() as u32 - 1
                    });
                }
            }
        }
        s
    }
    pub fn raw(&self) -> Mesh {
        let color: Vec<[f32; 4]> = self.ink.iter().map(|i| [i.color[0], i.color[1], i.color[2], i.rough]).collect();
        let uv: Vec<[f32; 2]> = self.at.iter().map(|p| [p.x, p.y]).collect();
        let more: Vec<[f32; 2]> = self.at.iter().zip(&self.ink).map(|(p, i)| [p.z, i.stuff as u8 as f32]).collect();
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.at.clone())
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normal.clone())
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, more)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, color)
            .with_inserted_indices(Indices::U32(self.index.clone()))
    }
}

/// Точка контура: где она, куда смотрит стенка и куда сдвигать внутрь на единицу фаски.
struct Edge {
    at: Vec2,
    out: Vec2,
    miter: Vec2,
}
/// Контур против часовой стрелки со скруглёнными углами. На остром углу две точки, у каждой своя нормаль.
fn outline(rows: &[[f32; 3]], fine: bool) -> Vec<Edge> {
    let n = rows.len();
    let area: f32 = (0..n).map(|i| Vec2::new(rows[i][0], rows[i][1]).perp_dot(Vec2::new(rows[(i + 1) % n][0], rows[(i + 1) % n][1]))).sum();
    let at = |i: usize| {
        let r = rows[if area > 0.0 { i % n } else { n - 1 - i % n }];
        (Vec2::new(r[0], r[1]), r[2])
    };
    let mut v = vec![];
    for i in 0..n {
        let ((a, _), (p, r), (c, _)) = (at(i + n - 1), at(i), at(i + 1));
        let (d, e) = ((p - a).normalize_or(Vec2::X), (c - p).normalize_or(Vec2::X));
        let out = |d: Vec2| Vec2::new(d.y, -d.x);
        let turn = d.perp_dot(e).atan2(d.dot(e));
        let half = (turn.abs() * 0.5).tan();
        // Скругление не длиннее половины сторон.
        let back = (r * half).min((p - a).length() * 0.49).min((c - p).length() * 0.49);
        if back < 1e-5 || half < 1e-3 {
            let miter = (out(d) + out(e)) / (1.0 + out(d).dot(out(e))).max(0.25);
            v.extend([out(d), out(e)].map(|o| Edge { at: p, out: o, miter }));
            continue;
        }
        let r = back / half;
        let mid = p - d * back - out(d) * r * turn.signum();
        let steps = (turn.abs() / if fine { 0.28 } else { 0.55 }).ceil().max(1.0) as usize;
        for k in 0..=steps {
            let (s, c) = (turn * k as f32 / steps as f32).sin_cos();
            let o = out(d);
            let o = Vec2::new(o.x * c - o.y * s, o.x * s + o.y * c);
            v.push(Edge { at: mid + o * r * turn.signum(), out: o, miter: o });
        }
    }
    v
}
/// Разрезать многоугольник против часовой стрелки на треугольники, отсекая уши.
fn ears(p: &[Vec2]) -> Vec<[usize; 3]> {
    let mut left: Vec<usize> = (0..p.len()).collect();
    let mut out = vec![];
    while left.len() > 3 {
        let n = left.len();
        let ear = (0..n).find(|i| {
            let [a, b, c] = [left[(i + n - 1) % n], left[*i], left[(i + 1) % n]];
            let area = (p[b] - p[a]).perp_dot(p[c] - p[a]);
            area.abs() < 1e-10 || area > 0.0 && left.iter().all(|k| {
                let q = p[*k];
                if [a, b, c].iter().any(|v| p[*v].distance_squared(q) < 1e-12) {
                    return true;
                }
                [(a, b), (b, c), (c, a)].iter().any(|(s, t)| (p[*t] - p[*s]).perp_dot(q - p[*s]) < 0.0)
            })
        });
        let i = ear.unwrap_or(0);
        out.push([left[(i + n - 1) % n], left[i], left[(i + 1) % n]]);
        left.remove(i);
    }
    if let [a, b, c] = left[..] {
        out.push([a, b, c]);
    }
    out
}

/// Модель из тел.
pub fn solid(blocks: &[Block]) -> Solid {
    let mut s = Solid::default();
    blocks.iter().for_each(|b| s.block(b));
    s
}
pub fn model(blocks: &[Block]) -> Mesh {
    solid(blocks).mesh()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Замкнутая поверхность: каждое ребро встречается в обе стороны поровну, если склеить совпавшие вершины.
    fn closed(s: &Solid) -> bool {
        let key = |i: u32| s.at[i as usize].to_array().map(|v| (v * 1e5).round() as i32);
        let mut edges = std::collections::BTreeMap::<_, i32>::new();
        for t in s.index.chunks(3) {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                let (a, b) = (key(a), key(b));
                if a != b {
                    *edges.entry((a.min(b), a.max(b))).or_default() += if a < b { 1 } else { -1 };
                }
            }
        }
        edges.values().all(|n| *n == 0)
    }

    /// Вырезанное, точёное и гнутое тоже без дыр, и лицо у них снаружи: объём положительный.
    #[test]
    fn shaped_bodies_are_closed() {
        const L: &[[f32; 3]] = &[[0.0, 0.0, 0.01], [0.2, 0.0, 0.0], [0.2, 0.05, 0.01], [0.06, 0.06, 0.02], [0.05, 0.2, 0.005], [0.0, 0.2, 0.0]];
        const POT: &[[f32; 2]] = &[[0.0, 0.0], [0.0, 0.05], [0.1, 0.06], [0.14, 0.02], [0.18, 0.02]];
        let bend = [[0.0, 0.0, 0.0, 1.0], [0.0, 0.05, 0.05, 1.0], [0.0, 0.0, 0.1, 0.5], [0.05, -0.05, 0.05, 1.0]];
        for b in [Block::cut(L, 0.03, [0.5; 3]), Block::lathe(1, POT, [0.5; 3]), Block::wire(&bend, 0.01, [0.5; 3]), Block::wire(&bend, 0.01, [0.5; 3]).joined(), Block::strip(&bend[..3], [0.02, 0.004], [0.5; 3])] {
            for b in [b, b.round()] {
                let s = solid(&[b]);
                assert!(closed(&s));
                let size: f32 = s.index.chunks(3).map(|t| [0, 1, 2].map(|k| s.at[t[k] as usize])).map(|[p, q, r]| p.dot(q.cross(r))).sum();
                assert!(size > 0.0, "{size}");
            }
        }
    }

    #[test]
    fn bodies_are_closed_and_fit() {
        for b in [Block::new([0.0; 3], [0.2, 0.1, 0.3], [0.5; 3]), Block::new([0.0; 3], [0.2, 0.1, 0.3], [0.5; 3]).tube(2), Block::new([0.0; 3], [0.2, 0.1, 0.3], [0.5; 3]).ball(), Block::loft(&[[-0.15, -0.03, 0.02, 0.04, 0.06, 0.01], [0.0, -0.05, 0.05, 0.1, 0.08, 0.02], [0.15, -0.04, 0.05, 0.03, 0.02, 0.005]], [0.5; 3])] {
            let s = solid(&[b]);
            assert!(closed(&s));
            assert!(s.at.iter().all(|p| p.x.abs() <= 0.1001 && p.y.abs() <= 0.0501 && p.z.abs() <= 0.1501));
            // Лицо каждого треугольника смотрит наружу.
            for t in s.index.chunks(3) {
                let [p, q, r] = [0, 1, 2].map(|k| s.at[t[k] as usize]);
                assert!((q - p).cross(r - p).dot(p + q + r) > 0.0);
            }
        }
    }
}
