//! Гладкие детали для мебели и отделки: бруски со скруглёнными рёбрами, трубки, натянутые ткани.
//! Деталь чертится в осях клетки: спиной к стене z = 0, лицом к z = 1, потом поворачивается вместе с клеткой.
use crate::blocks::L;
use world::V3;

/// Чем покрыта деталь.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ink {
    /// Текстура ложится по размеру, волокно вдоль высоты.
    Tex(L),
    /// То же, волокно поперёк.
    Side(L),
    /// Рисунок на всю грань.
    Whole(L),
    /// Ровная краска: номер клетки слоя `Swatch`.
    Flat(usize),
    /// Картинка: номер клетки слоя `Art`.
    Art(usize),
    /// Белёсый слой под краской: слой и номер краски. Дальше то же поперёк волокна и рисунком на всю грань.
    Dyed(L, usize),
    DyedSide(L, usize),
    DyedWhole(L, usize),
}
impl Ink {
    /// Та же деталь волокном поперёк.
    pub fn across(self) -> Ink {
        match self {
            Ink::Tex(l) => Ink::Side(l),
            Ink::Dyed(l, d) => Ink::DyedSide(l, d),
            i => i,
        }
    }
}

/// Номер краски едет в развёртке: v сдвинут на столько повторов рисунка за каждую краску. Рисунку целый сдвиг не виден,
/// шейдер по нему находит краску. Число то же, что в block.wesl.
pub const DYE: f32 = 32.0;
/// На сколько сдвинуть v под эту краску.
fn dyed(paint: usize) -> f32 {
    (paint + 1) as f32 * DYE
}
/// Спрятать краску в готовую развёртку: сами координаты подтягиваются к нулю.
pub fn tinted(uv: &mut [[f32; 2]; 4], paint: usize) {
    let low = uv.iter().map(|v| v[1]).fold(f32::MAX, f32::min).floor() + 8.0;
    uv.iter_mut().for_each(|v| v[1] += dyed(paint) - low);
}

/// Место на рисунке во всю грань, чуть отступив от края: за краем начинается другая сторона рисунка, и по шву на ходу бежала пунктирная полоска.
pub fn whole(v: f32) -> f32 {
    0.004 + 0.992 * v
}

/// Чем отделано: слой и краска для белёсого слоя (номер + 1, 0 — как есть).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Coat {
    pub layer: L,
    pub dye: u8,
}
impl Coat {
    pub const fn raw(layer: L) -> Self {
        Coat { layer, dye: 0 }
    }
    pub const fn of(layer: L, paint: usize) -> Self {
        Coat { layer, dye: paint as u8 + 1 }
    }
    pub fn ink(self) -> Ink {
        if self.dye == 0 { Ink::Tex(self.layer) } else { Ink::Dyed(self.layer, self.dye as usize - 1) }
    }
}
impl From<L> for Coat {
    fn from(l: L) -> Self {
        Coat::raw(l)
    }
}

/// Кусок поверхности: углы против часовой стрелки с лица.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quad {
    pub at: [V3; 4],
    pub normal: [V3; 4],
    pub uv: [[f32; 2]; 4],
    pub layer: L,
    /// Во сколько раз светлее обычного.
    pub gain: f32,
}

/// Грани, которых не видно: их пропускают. Порядок сторон как у `DIRS`.
pub const RIGHT: u8 = 1;
pub const LEFT: u8 = 2;
pub const TOP: u8 = 4;
pub const DOWN: u8 = 8;
pub const FRONT: u8 = 16;
pub const BACK: u8 = 32;

pub fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub fn unit(a: V3) -> V3 {
    let l = dot(a, a).sqrt().max(1e-6);
    a.map(|v| v / l)
}

/// Куда смотрит натянутая поверхность.
#[derive(Clone, Copy)]
pub enum Out {
    /// Прочь от точки.
    From(V3),
    /// К точке: изнанка чаши.
    Into(V3),
    /// В эту сторону.
    To(V3),
}

/// Насколько подробно лепить. Очертания, краски и рисунок у всех ступеней одни: издали реже грани у круглого, рёбра острые
/// и нет того, что тоньше точки экрана.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Grade {
    /// Издали: какую ширину, м, оттуда уже не различить.
    Far(f32),
    Plain,
    /// «Подробные» модели вблизи.
    Rich,
}
impl Grade {
    /// Через комнату и через улицу. Точка экрана в 1440 строк на 12 м — полтора сантиметра, на 36 м — четыре.
    pub const ROOM: Grade = Grade::Far(0.018);
    pub const STREET: Grade = Grade::Far(0.036);
}
/// Тонкое пропадает, только если оно ещё и короткое, во столько раз длиннее своей неразличимой ширины: ручки и петли исчезают, антенна и трос остаются.
const SHORT: f32 = 4.0;

/// Набор деталей одной клетки.
#[derive(Default)]
pub struct Kit {
    pub quads: Vec<Quad>,
    /// Четвертей поворота вокруг середины клетки и сдвиг до поворота.
    pub turn: usize,
    pub at: V3,
    /// Петля: детали поворачиваются вокруг вертикали x, z. Дальше синус и косинус угла, плюс уводит правый край вперёд.
    pub hinge: Option<[f32; 4]>,
    /// «Подробные» модели: подушки пухлые, с кантом.
    pub fine: bool,
    /// Издали: ширина, которой уже не видно, м. Круглое реже, рёбра острые, мелочь пропущена. Вблизи ноль.
    pub far: f32,
}

impl Kit {
    pub fn new(turn: usize) -> Self {
        Kit { turn, ..Default::default() }
    }
    pub fn graded(turn: usize, g: Grade) -> Self {
        Kit { turn, fine: g == Grade::Rich, far: if let Grade::Far(d) = g { d } else { 0.0 }, ..Default::default() }
    }
    /// Сколько граней дать круглому радиуса r.
    fn round(&self, n: usize, r: f32) -> usize {
        // Середина грани отходит от окружности не дальше, чем видно.
        let turn = (1.0 - self.far / r.max(0.001)).clamp(-1.0, 1.0).acos();
        if self.far > 0.0 { n.min((std::f32::consts::PI / turn).ceil().max(3.0) as usize) } else { n }
    }
    fn place(&self, p: V3) -> V3 {
        let mut p: V3 = std::array::from_fn(|i| p[i] + self.at[i]);
        if let Some([x, z, s, c]) = self.hinge {
            let (dx, dz) = (p[0] - x, p[2] - z);
            p = [x + dx * c - dz * s, p[1], z + dx * s + dz * c];
        }
        (0..self.turn).fold(p, |p: V3, _| [p[2], p[1], 1.0 - p[0]])
    }
    fn aim(&self, n: V3) -> V3 {
        let n = self.hinge.map_or(n, |[_, _, s, c]| [n[0] * c - n[2] * s, n[1], n[0] * s + n[2] * c]);
        (0..self.turn).fold(n, |n, _| [n[2], n[1], -n[0]])
    }
    /// Кусок с нормалями в углах. Обход углов выправляется по нормалям. Рисунок на всю грань ждёт углы от нижнего левого.
    pub fn put(&mut self, p: [V3; 4], n: [V3; 4], ink: Ink) {
        let mid = unit(std::array::from_fn(|i| n.iter().map(|n| n[i]).sum()));
        let a = mid.map(f32::abs);
        let flat = |p: V3, side: bool| {
            let v = if a[1] > a[0] && a[1] > a[2] { [p[0], p[2]] } else if a[0] > a[2] { [p[2], -p[1]] } else { [p[0], -p[1]] };
            if side { [v[1], v[0]] } else { v }
        };
        const BOX: [[f32; 2]; 4] = [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]];
        let (layer, uv) = match ink {
            Ink::Tex(l) | Ink::Side(l) | Ink::Dyed(l, _) | Ink::DyedSide(l, _) => (l, p.map(|q| flat(std::array::from_fn(|i| q[i] + self.at[i]), matches!(ink, Ink::Side(_) | Ink::DyedSide(..))).map(|v| v / l.span()))),
            Ink::Whole(l) | Ink::DyedWhole(l, _) => (l, BOX.map(|v| v.map(whole))),
            Ink::Flat(k) => (L::Swatch, [[(k % 8) as f32 / 8.0 + 0.0625, (k / 8) as f32 / 8.0 + 0.0625]; 4]),
            // Чуть отступаем от края клетки: издали соседние картинки не просвечивают.
            Ink::Art(k) => (L::Art, BOX.map(|v| [((k % 4) as f32 + 0.02 + 0.96 * v[0]) / 4.0, ((k / 4) as f32 + 0.02 + 0.96 * v[1]) / 4.0])),
        };
        let uv = if let Ink::Dyed(_, d) | Ink::DyedSide(_, d) | Ink::DyedWhole(_, d) = ink { uv.map(|v: [f32; 2]| [v[0], v[1] + dyed(d)]) } else { uv };
        let q = p.map(|p| self.place(p));
        let m = n.map(|n| self.aim(n));
        // Диагонали четырёхугольника дают его сторону, даже если одна из граней сжалась в точку.
        let turned = dot(cross(sub(p[2], p[0]), sub(p[3], p[1])), mid) < 0.0;
        let o = if turned { [3, 2, 1, 0] } else { [0, 1, 2, 3] };
        self.quads.push(Quad { at: o.map(|i| q[i]), normal: o.map(|i| m[i]), uv: o.map(|i| uv[i]), layer, gain: 1.0 });
    }
    /// Плоский кусок, лицо — в сторону `out`.
    pub fn flat(&mut self, p: [V3; 4], out: V3, ink: Ink) {
        let n = unit(cross(sub(p[2], p[0]), sub(p[3], p[1])));
        let n = if dot(n, out) < 0.0 { n.map(|v| -v) } else { n };
        self.put(p, [n; 4], ink);
    }
    /// Лист лицом к z = 1.
    pub fn sheet(&mut self, lo: [f32; 2], hi: [f32; 2], z: f32, ink: Ink) {
        self.put([[lo[0], lo[1], z], [hi[0], lo[1], z], [hi[0], hi[1], z], [lo[0], hi[1], z]], [[0.0, 0.0, 1.0]; 4], ink);
    }
    /// Лист лицом к z = 0.
    pub fn sheet_back(&mut self, lo: [f32; 2], hi: [f32; 2], z: f32, ink: Ink) {
        self.put([[hi[0], lo[1], z], [lo[0], lo[1], z], [lo[0], hi[1], z], [hi[0], hi[1], z]], [[0.0, 0.0, -1.0]; 4], ink);
    }
    /// Брусок с острыми рёбрами.
    pub fn slab(&mut self, lo: V3, hi: V3, ink: Ink, skip: u8) {
        self.soft(lo, hi, 0.0, ink, skip);
    }
    /// Брусок с рёбрами, скруглёнными на c.
    pub fn soft(&mut self, lo: V3, hi: V3, c: f32, ink: Ink, skip: u8) {
        // Скругление тоньше сантиметра глазу не видно, а граней прибавляет вчетверо.
        let c = if c > (self.far * 3.0).max(0.01) { c } else { 0.0 };
        if (0..3).filter(|&i| hi[i] - lo[i] < self.far).count() > 1 && (0..3).all(|i| hi[i] - lo[i] < self.far * SHORT) {
            return;
        }
        let on = |axis: usize, s: usize| skip >> (axis * 2 + s) & 1 == 0;
        let normal = |axis: usize, s: usize| -> V3 { std::array::from_fn(|i| if i == axis { 1.0 - 2.0 * s as f32 } else { 0.0 }) };
        // Точка на стороне s оси axis. deep — отступить от ребра.
        let end = |axis: usize, s: usize, deep: bool| {
            let v = if s == 0 { hi[axis] } else { lo[axis] };
            if deep && on(axis, s) { v + if s == 0 { -c } else { c } } else { v }
        };
        for axis in 0..3 {
            let (u, v) = [(2, 1), (0, 2), (0, 1)][axis];
            for s in 0..2 {
                if !on(axis, s) {
                    continue;
                }
                let at = |su: usize, sv: usize| {
                    let mut p = [0.0; 3];
                    p[axis] = end(axis, s, false);
                    p[u] = end(u, su, true);
                    p[v] = end(v, sv, true);
                    p
                };
                // Слева направо и снизу вверх, если смотреть с лица.
                let l = usize::from(matches!((axis, s), (0, 1) | (1, _) | (2, 0)));
                let b = usize::from(axis != 1);
                self.put([at(l, b), at(1 - l, b), at(1 - l, 1 - b), at(l, 1 - b)], [normal(axis, s); 4], ink);
            }
        }
        if c <= 0.0 {
            return;
        }
        for (a, b, along) in [(0, 1, 2), (0, 2, 1), (1, 2, 0)] {
            for (sa, sb) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
                if !on(a, sa) || !on(b, sb) {
                    continue;
                }
                let at = |first: bool, s: usize| {
                    let mut p = [0.0; 3];
                    p[a] = end(a, sa, !first);
                    p[b] = end(b, sb, first);
                    p[along] = end(along, s, true);
                    p
                };
                let (na, nb) = (normal(a, sa), normal(b, sb));
                self.put([at(true, 0), at(true, 1), at(false, 1), at(false, 0)], [na, na, nb, nb], ink);
            }
        }
        for k in 0..8usize {
            let s = [k & 1, k >> 1 & 1, k >> 2 & 1];
            if c >= 0.02 && (0..3).all(|i| on(i, s[i])) {
                let at = |face: usize| -> V3 { std::array::from_fn(|i| end(i, s[i], i != face)) };
                self.put([at(0), at(1), at(2), at(2)], [normal(0, s[0]), normal(1, s[1]), normal(2, s[2]), normal(2, s[2])], ink);
            }
        }
    }
    /// Подушка: на «Подробных» моделях пухлая, с кантом по кругу, на остальных — брусок со скруглёнными рёбрами.
    pub fn cushion(&mut self, lo: V3, hi: V3, c: f32, ink: Ink, skip: u8) {
        if !self.fine {
            return self.soft(lo, hi, c, ink, skip);
        }
        const N: usize = 6;
        const P: f32 = 5.0;
        let mid: V3 = std::array::from_fn(|i| (lo[i] + hi[i]) / 2.0);
        let half: V3 = std::array::from_fn(|i| (hi[i] - lo[i]) / 2.0);
        // Тонкая сторона подушки выпукла сильнее всего.
        let thin = (0..3).min_by(|a, b| half[*a].total_cmp(&half[*b])).unwrap_or(1);
        let point = |q: V3| -> (V3, V3) {
            let len = q.iter().map(|v| v.abs().powf(P)).sum::<f32>().powf(1.0 / P);
            let q = q.map(|v| v / len);
            let puff = 1.0 + 0.16 * (0..3).filter(|i| *i != thin).map(|i| 1.0 - q[i] * q[i]).product::<f32>();
            let at = std::array::from_fn(|i| mid[i] + half[i] * q[i] * if i == thin { puff } else { 1.0 });
            // Уклон бока из-за выпуклости: середина подушки выше краёв.
            let n = std::array::from_fn(|i| {
                let edge = q[i].signum() * q[i].abs().powf(P - 1.0) / half[i];
                if i == thin { edge } else { edge + 0.32 * q[i] * half[thin] / half[i] / half[i] }
            });
            (at, unit(n))
        };
        for axis in 0..3 {
            for s in 0..2 {
                if skip >> (axis * 2 + s) & 1 == 1 {
                    continue;
                }
                let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
                // Точки гуще к краям: там поверхность гнётся.
                let step = |i: usize| (i as f32 / N as f32 * std::f32::consts::PI - std::f32::consts::FRAC_PI_2).sin();
                let g = |i: usize, j: usize| {
                    let mut q = [0.0; 3];
                    (q[axis], q[u], q[v]) = (1.0 - 2.0 * s as f32, step(i), step(j));
                    point(q)
                };
                for i in 0..N {
                    for j in 0..N {
                        let q = [g(i, j), g(i + 1, j), g(i + 1, j + 1), g(i, j + 1)];
                        self.put(q.map(|v| v.0), q.map(|v| v.1), ink);
                    }
                }
            }
        }
        let (u, v) = ((thin + 1) % 3, (thin + 2) % 3);
        let ring: Vec<V3> = (0..=20)
            .map(|k| {
                let (sin, cos) = (k as f32 / 20.0 * std::f32::consts::TAU).sin_cos();
                let mut q = [0.0; 3];
                let len = (cos.abs().powf(P) + sin.abs().powf(P)).powf(1.0 / P);
                (q[thin], q[u], q[v]) = (0.72, cos / len, sin / len);
                point(q).0
            })
            .collect();
        ring.windows(2).for_each(|w| self.rod(w[0], w[1], 0.006, 4, ink));
    }
    /// Трубка из n граней. Концы открыты.
    pub fn rod(&mut self, a: V3, b: V3, r: f32, n: usize, ink: Ink) {
        self.cone(a, b, r, r, n, ink);
    }
    /// Трубка с разными радиусами на концах.
    pub fn cone(&mut self, a: V3, b: V3, ra: f32, rb: f32, n: usize, ink: Ink) {
        if ra.max(rb) * 2.0 < self.far && dot(sub(b, a), sub(b, a)) < (self.far * SHORT).powi(2) {
            return;
        }
        let n = self.round(n, ra.max(rb));
        let d = unit(sub(b, a));
        let e = unit(cross(d, if d[1].abs() > 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] }));
        let f = cross(d, e);
        let ring = |k: usize| -> V3 {
            let (s, c) = ((k as f32 + 0.5) / n as f32 * std::f32::consts::TAU).sin_cos();
            std::array::from_fn(|i| e[i] * c + f[i] * s)
        };
        for k in 0..n {
            let (p, q) = (ring(k), ring(k + 1));
            let at = |o: V3, m: V3, r: f32| -> V3 { std::array::from_fn(|i| o[i] + m[i] * r) };
            self.put([at(a, p, ra), at(a, q, ra), at(b, q, rb), at(b, p, rb)], [p, q, q, p], ink);
        }
    }
    /// Круг лицом вверх (`up`) или вниз.
    pub fn disc(&mut self, c: V3, r: f32, n: usize, up: bool, ink: Ink) {
        if r * 2.0 < self.far {
            return;
        }
        // Круг кладётся по две грани сразу: их число чётное.
        let n = self.round(n, r).next_multiple_of(2);
        let y = [0.0, if up { 1.0 } else { -1.0 }, 0.0];
        let at = |k: usize| {
            let (s, q) = ((k % n) as f32 / n as f32 * std::f32::consts::TAU).sin_cos();
            [c[0] + q * r, c[1], c[2] + s * r]
        };
        for k in (0..n).step_by(2) {
            self.put([c, at(k), at(k + 1), at(k + 2)], [y; 4], ink);
        }
    }
    /// Круг лицом к z = 1 с картинкой `Art` на нём: углы картинки за круг не торчат.
    pub fn dial(&mut self, c: V3, r: f32, n: usize, art: usize) {
        let at = |k: usize| {
            let (s, q) = ((k % n) as f32 / n as f32 * std::f32::consts::TAU).sin_cos();
            [c[0] + q * r, c[1] + s * r, c[2]]
        };
        let cell = |p: V3| {
            let v = [0.5 + 0.5 * (p[0] - c[0]) / r, 0.5 - 0.5 * (p[1] - c[1]) / r];
            [((art % 4) as f32 + 0.02 + 0.96 * v[0]) / 4.0, ((art / 4) as f32 + 0.02 + 0.96 * v[1]) / 4.0]
        };
        for k in (0..n).step_by(2) {
            let p = [c, at(k), at(k + 1), at(k + 2)];
            self.put(p, [[0.0, 0.0, 1.0]; 4], Ink::Whole(L::Art));
            if let Some(q) = self.quads.last_mut() {
                // `put` мог развернуть обход: угол узнаём по его месту на целой картинке.
                q.uv = q.uv.map(|v| cell(p[match (v[0] > 0.5, v[1] > 0.5) { (false, true) => 0, (true, true) => 1, (true, false) => 2, _ => 3 }]));
            }
        }
    }
    /// Тело вращения вокруг вертикали: радиус и высота по точкам снизу вверх.
    pub fn lathe(&mut self, x: f32, z: f32, line: &[(f32, f32)], n: usize, ink: Ink) {
        let wide = line.iter().map(|p| p.0).fold(0.0, f32::max);
        if wide * 2.0 < self.far && line.iter().all(|p| (p.1 - line[0].1).abs() < self.far * SHORT) {
            return;
        }
        let n = self.round(n, wide);
        let short;
        let line = if self.far > 0.0 {
            short = plainer(line, (wide * 0.12).clamp(0.006, self.far * 1.1));
            &short
        } else {
            line
        };
        let rows: Vec<Vec<V3>> = line.iter().map(|&(r, y)| (0..=n).map(|k| {
            let (s, c) = (k as f32 / n as f32 * std::f32::consts::TAU).sin_cos();
            [x + c * r, y, z + s * r]
        }).collect()).collect();
        let mid = line.iter().map(|p| p.1).sum::<f32>() / line.len() as f32;
        self.skin(&rows, Out::From([x, mid, z]), ink);
    }
    /// Поверхность по рядам точек с общими нормалями: ткань, подушка.
    pub fn skin(&mut self, rows: &[Vec<V3>], out: Out, ink: Ink) {
        // Издали хватает каждого второго ряда, если форма от этого не меняется: рёбра батареи и складки остаются.
        let thin: Vec<Vec<V3>>;
        let rows = if self.far > 0.0 {
            let once = |r: &[Vec<V3>]| sparse(&flip(&sparse(&flip(r), self.far * 1.1)), self.far * 1.1);
            thin = once(&once(rows));
            &thin
        } else {
            rows
        };
        let (n, m) = (rows.len(), rows[0].len());
        let mut normal = vec![vec![[0.0f32; 3]; m]; n];
        let mut sum = 0.0;
        for i in 0..n - 1 {
            for j in 0..m - 1 {
                let q = [rows[i][j], rows[i][j + 1], rows[i + 1][j + 1], rows[i + 1][j]];
                let k = cross(sub(q[2], q[0]), sub(q[3], q[1]));
                let mid: V3 = std::array::from_fn(|x| q.iter().map(|p| p[x]).sum::<f32>() / 4.0);
                sum += dot(k, match out { Out::From(c) => sub(mid, c), Out::Into(c) => sub(c, mid), Out::To(d) => d });
                for (a, b) in [(i, j), (i, j + 1), (i + 1, j + 1), (i + 1, j)] {
                    (0..3).for_each(|x| normal[a][b][x] += k[x]);
                }
            }
        }
        // Кольцо замкнуто: на стыке нормали общие.
        for i in 0..n {
            if sub(rows[i][0], rows[i][m - 1]).iter().all(|v| v.abs() < 1e-4) && m > 3 {
                let k: V3 = std::array::from_fn(|x| normal[i][0][x] + normal[i][m - 1][x]);
                (normal[i][0], normal[i][m - 1]) = (k, k);
            }
        }
        let s = if sum < 0.0 { -1.0 } else { 1.0 };
        for i in 0..n - 1 {
            for j in 0..m - 1 {
                let q = [(i, j), (i, j + 1), (i + 1, j + 1), (i + 1, j)];
                self.put(q.map(|(a, b)| rows[a][b]), q.map(|(a, b)| unit(normal[a][b].map(|v| v * s))), ink);
            }
        }
    }
}

/// Точки по столбцам вместо рядов.
fn flip(rows: &[Vec<V3>]) -> Vec<Vec<V3>> {
    (0..rows[0].len()).map(|j| rows.iter().map(|r| r[j]).collect()).collect()
}
/// Поверхность через ряд, если каждый пропущенный лежит почти посередине между соседними.
fn sparse(rows: &[Vec<V3>], far: f32) -> Vec<Vec<V3>> {
    let n = rows.len();
    let near = |i: usize| rows[i].iter().zip(&rows[i - 1]).zip(&rows[i + 1]).all(|((p, a), b)| {
        let d: V3 = std::array::from_fn(|k| p[k] - (a[k] + b[k]) / 2.0);
        dot(d, d) < far * far
    });
    let keep = |i: &usize| i.is_multiple_of(2) || i + 1 == n || !near(*i);
    (0..n).filter(keep).map(|i| rows[i].clone()).collect()
}
/// Линия без точек, которые отстоят от неё меньше чем на d. Концы на месте.
fn plainer(line: &[(f32, f32)], d: f32) -> Vec<(f32, f32)> {
    let (Some(&a), Some(&b)) = (line.first(), line.last()) else { return vec![] };
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = dx.hypot(dy);
    let off = |p: &(f32, f32)| if len < 1e-5 { (p.0 - a.0).hypot(p.1 - a.1) } else { ((p.0 - a.0) * dy - (p.1 - a.1) * dx).abs() / len };
    let far = (1..line.len().max(1) - 1).max_by(|i, j| off(&line[*i]).total_cmp(&off(&line[*j])));
    match far.filter(|i| off(&line[*i]) > d) {
        Some(i) => {
            let mut v = plainer(&line[..=i], d);
            v.pop();
            v.extend(plainer(&line[i..], d));
            v
        }
        None => vec![a, b],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Лицо каждого куска смотрит туда же, куда его нормали, при любом повороте.
    #[test]
    fn pieces_face_out() {
        for turn in 0..4 {
            let mut k = Kit::new(turn);
            k.hinge = (turn > 1).then_some([0.1, 0.8, 0.8, 0.6]);
            k.soft([0.1, 0.0, 0.2], [0.9, 0.5, 0.8], 0.04, Ink::Tex(L::Wood), DOWN);
            k.rod([0.2, 0.1, 0.2], [0.8, 0.7, 0.3], 0.05, 6, Ink::Flat(3));
            k.lathe(0.5, 0.5, &[(0.1, 0.0), (0.3, 0.2), (0.1, 0.5)], 8, Ink::Flat(3));
            k.disc([0.5, 0.5, 0.5], 0.3, 8, true, Ink::Flat(1));
            assert!(k.quads.len() > 30);
            for q in &k.quads {
                let n = cross(sub(q.at[2], q.at[0]), sub(q.at[3], q.at[1]));
                assert!(q.normal.iter().all(|m| dot(n, *m) >= -1e-5), "{q:?}");
            }
        }
    }
}
