//! Машина вблизи на «Подробных» моделях: гладкий кузов с вырезанными арками, фары с отражателем, колёса с дисками, салон за стёклами.
//! Обводы те же, что у `Body`, поэтому дальняя ступень сменяется этой незаметно.
use super::*;
use std::f32::consts::PI;

/// Зазор между шиной и аркой.
const GAP: f32 = 0.055;
/// Отступ передней и задней стенки от обвода: по нему скругляется ребро.
const EDGE: f32 = 0.026;

/// Кузов для ближней ступени: у низких носов есть место под фары, у пикапа борта — часть кузова.
pub fn body(m: Model) -> Body {
    let b = super::body(m);
    let hull: &'static [[f32; 7]] = match m {
        Model::Hatch => &[
            [0.22, 0.38, 0.74, 0.78, 0.72, 0.72, 0.84],
            [0.32, 0.31, 0.80, 0.84, 0.78, 0.76, 0.91],
            [1.20, 0.27, 0.83, 0.88, 0.80, 0.78, 0.92],
            [2.00, 0.27, 0.83, 0.88, 0.80, 0.78, 0.92],
            [2.90, 0.28, 0.83, 0.87, 0.79, 0.76, 0.90],
            [3.50, 0.30, 0.80, 0.84, 0.74, 0.70, 0.81],
            [3.72, 0.33, 0.76, 0.80, 0.70, 0.645, 0.74],
            [3.80, 0.38, 0.71, 0.75, 0.65, 0.61, 0.69],
        ],
        Model::Limo => &[
            [0.05, 0.40, 0.70, 0.76, 0.62, 0.66, 0.80],
            [0.16, 0.30, 0.82, 0.88, 0.74, 0.76, 0.90],
            [0.50, 0.25, 0.86, 0.92, 0.78, 0.79, 0.94],
            [1.20, 0.23, 0.88, 0.94, 0.80, 0.80, 0.93],
            [2.40, 0.23, 0.88, 0.94, 0.80, 0.79, 0.91],
            [3.40, 0.23, 0.88, 0.94, 0.79, 0.77, 0.89],
            [4.20, 0.24, 0.87, 0.92, 0.76, 0.73, 0.84],
            [4.70, 0.27, 0.84, 0.88, 0.72, 0.68, 0.77],
            [4.87, 0.31, 0.78, 0.82, 0.68, 0.635, 0.715],
            [4.93, 0.37, 0.73, 0.77, 0.63, 0.60, 0.67],
        ],
        Model::Pickup => &[
            [0.08, 0.44, 0.80, 0.86, 0.82, 0.90, 1.00],
            [0.18, 0.40, 0.84, 0.90, 0.84, 0.92, 1.02],
            [1.95, 0.40, 0.84, 0.91, 0.84, 0.92, 1.03],
            [3.70, 0.40, 0.84, 0.91, 0.84, 0.92, 1.03],
            [4.60, 0.42, 0.82, 0.88, 0.80, 0.86, 0.96],
            [4.86, 0.48, 0.76, 0.81, 0.74, 0.78, 0.88],
        ],
        _ => b.hull,
    };
    Body { hull, ..*b }
}

/// Гладкая поверхность кузова по сечениям `Body::hull`.
pub struct Skin {
    hull: &'static [[f32; 7]],
    /// Наклоны каждого числа сечения: кривая не выходит за соседние значения.
    slope: Vec<[f32; 7]>,
    /// Середины колёс, у которых есть арка.
    axles: Vec<f32>,
    wheel: f32,
}
/// Сколько полос у борта, у плеча и на крышке до середины.
const SIDE: usize = 7;
const SHOULDER: usize = 5;
const LID: usize = 3;

impl Skin {
    pub fn new(b: &Body) -> Self {
        let (h, n) = (b.hull, b.hull.len());
        let rate = |i: usize, k: usize| (h[i + 1][k] - h[i][k]) / (h[i + 1][0] - h[i][0]);
        let slope = (0..n)
            .map(|i| {
                std::array::from_fn(|k| match i {
                    0 => rate(0, k),
                    _ if i == n - 1 => rate(n - 2, k),
                    _ => {
                        let (a, b) = (rate(i - 1, k), rate(i, k));
                        if a * b <= 0.0 { 0.0 } else { 2.0 * a * b / (a + b) }
                    }
                })
            })
            .collect();
        Skin { hull: h, slope, axles: b.axles.into_iter().filter(|z| *z > h[0][0]).collect(), wheel: b.wheel }
    }
    fn ends(&self) -> [f32; 2] {
        [self.hull[0][0], self.hull[self.hull.len() - 1][0]]
    }
    /// Полуширина посередине.
    pub fn wide(&self) -> f32 {
        self.hull[self.hull.len() / 2][3]
    }
    fn arch(&self) -> f32 {
        self.wheel + GAP
    }
    /// Сечение в глубине z.
    fn row(&self, z: f32) -> [f32; 7] {
        let i = self.hull.iter().rposition(|r| r[0] <= z).unwrap_or(0).min(self.hull.len() - 2);
        let (a, b, p, q) = (&self.hull[i], &self.hull[i + 1], &self.slope[i], &self.slope[i + 1]);
        let w = b[0] - a[0];
        let t = ((z - a[0]) / w).clamp(0.0, 1.0);
        let (t2, t3) = (t * t, t * t * t);
        std::array::from_fn(|k| if k == 0 { z } else { a[k] * (2.0 * t3 - 3.0 * t2 + 1.0) + p[k] * w * (t3 - 2.0 * t2 + t) + b[k] * (3.0 * t2 - 2.0 * t3) + q[k] * w * (t3 - t2) })
    }
    /// Вынос борта на высоте y.
    fn side(r: &[f32; 7], y: f32) -> f32 {
        let [_, low, wb, ws, _, ys, _] = *r;
        let belly = (low + ys) * 0.5 + 0.05;
        if y < belly { ws - (ws - wb + 0.012) * ((belly - y) / (belly - low)).min(1.0).powi(2) } else { ws - 0.015 * ((y - belly) / (ys - belly)).powi(2) }
    }
    /// Вынос борта в точке: и на плече тоже.
    pub fn out(&self, z: f32, y: f32) -> f32 {
        let r = self.row(z);
        if y <= r[5] {
            return Skin::side(&r, y);
        }
        let (mut a, mut b) = (0.0, 1.0);
        for _ in 0..12 {
            let t = (a + b) * 0.5;
            if Skin::curl(&r, t)[1] < y { a = t } else { b = t }
        }
        Skin::curl(&r, a)[0]
    }
    /// Плечо от борта к крышке: t от 0 до 1.
    fn curl(r: &[f32; 7], t: f32) -> [f32; 2] {
        let [_, _, _, ws, wt, ys, yt] = *r;
        let (a, d) = ([ws - 0.015, ys], [wt - 0.06, yt]);
        let (b, c) = ([a[0] - 0.004, ys + (yt - ys) * 0.62], [d[0] + (a[0] - d[0]) * 0.6, yt - 0.004]);
        let s = 1.0 - t;
        std::array::from_fn(|k| a[k] * s * s * s + 3.0 * b[k] * s * s * t + 3.0 * c[k] * s * t * t + d[k] * t * t * t)
    }
    /// Точка сечения: номер полосы, низ борта в этом месте.
    fn point(&self, z: f32, j: usize, foot: f32) -> [f32; 2] {
        let r = self.row(z);
        if j <= SIDE {
            let y = foot + (r[5] - foot) * j as f32 / SIDE as f32;
            return [Skin::side(&r, y), y];
        }
        if j <= SIDE + SHOULDER {
            return Skin::curl(&r, (j - SIDE) as f32 / SHOULDER as f32);
        }
        let x = 1.0 - (j - SIDE - SHOULDER) as f32 / LID as f32;
        [(r[4] - 0.06) * x, r[6] + 0.016 * (1.0 - x * x)]
    }
    /// Наружная нормаль там же.
    fn normal(&self, z: f32, j: usize, foot: f32) -> V3 {
        const E: f32 = 0.012;
        let [z0, z1] = self.ends();
        let (a, b) = ((z - E).max(z0), (z + E).min(z1));
        let (p, q) = (self.point(a, j, foot), self.point(b, j, foot));
        let along = [q[0] - p[0], q[1] - p[1], b - a];
        let (lo, hi) = (self.point(z, j.saturating_sub(1), foot), self.point(z, (j + 1).min(SIDE + SHOULDER + LID), foot));
        unit(cross(along, [lo[0] - hi[0], lo[1] - hi[1], 0.0]))
    }
    /// Низ борта: порог или край арки.
    fn foot(&self, z: f32) -> f32 {
        let (low, r) = (self.row(z)[1], self.arch());
        self.axles.iter().filter(|a| (z - **a).abs() < r).map(|a| self.wheel + (r * r - (z - a).powi(2)).sqrt()).fold(low, f32::max)
    }
    /// Углы арки, начиная от порога: их синусы и косинусы.
    fn sweep(&self, axle: f32) -> Vec<[f32; 2]> {
        const N: usize = 16;
        let r = self.arch();
        let low = self.row(axle)[1].max(self.wheel - r * 0.9);
        let from = ((low - self.wheel) / r).max(0.0).asin();
        (0..=N).map(|k| (from + (PI - 2.0 * from) * k as f32 / N as f32).sin_cos()).map(|(s, c)| [s, c]).collect()
    }
    /// Столбцы сетки: глубина и низ борта. У краёв арки их по два на одной глубине.
    fn columns(&self, extra: &[f32]) -> Vec<[f32; 2]> {
        let ([z0, z1], r) = (self.ends(), self.arch());
        let free = |z: f32| self.axles.iter().all(|a| (z - a).abs() > r + 0.02);
        let n = ((z1 - z0) / 0.19) as usize;
        let mut v: Vec<[f32; 2]> = (0..=n).map(|i| z0 + (z1 - z0) * i as f32 / n as f32).chain(self.hull.iter().map(|h| h[0])).chain(extra.iter().copied()).filter(|z| free(*z)).map(|z| [z, self.row(z)[1]]).collect();
        // Проёмы режут кузов и над колесом.
        v.extend(extra.iter().filter(|z| !free(**z)).map(|z| [*z, self.foot(*z)]));
        for a in &self.axles {
            let all = self.sweep(*a);
            v.extend(all.iter().map(|[s, c]| [a - r * c, self.wheel + r * s]));
            for c in [all[0][1], -all[0][1]] {
                let z = a - r * c;
                v.push([z, self.row(z)[1]]);
            }
        }
        let middle = |z: f32| self.axles.iter().map(|a| (z - a).abs()).fold(f32::MAX, f32::min) < r * 0.98;
        // На краю арки сначала идёт низкий столбец, внутри неё — наоборот.
        let ahead = |z: f32| self.axles.iter().any(|a| z < *a && a - z < r + 0.01);
        v.sort_by(|p, q| p[0].total_cmp(&q[0]).then(if ahead(p[0]) { p[1].total_cmp(&q[1]) } else { q[1].total_cmp(&p[1]) }));
        v.dedup_by(|b, a| (a[0] - b[0]).abs() < 0.004 && (middle(a[0]) || (a[1] - b[1]).abs() < 0.004));
        v
    }
}

/// Тело вращения вдоль оси axis: точки — вынос в сторону dir и радиус. У каждого куска своя нормаль или общая, если гладко.
pub fn spin(k: &mut Kit, c: V3, axis: usize, dir: f32, line: &[[f32; 2]], n: usize, smooth: bool, ink: Ink) {
    let at = |p: [f32; 2], i: usize| -> V3 {
        let (s, q) = ((i % n) as f32 / n as f32 * TAU).sin_cos();
        let mut v = c;
        v[axis] += dir * p[0];
        v[2 - axis] += q * p[1];
        v[1] = (v[1] + s * p[1]).max(0.0);
        v
    };
    // Наружу — влево от хода линии: линия идёт от края к оси, лицом к dir.
    let lean = |a: [f32; 2], b: [f32; 2]| {
        let (d, r) = (b[0] - a[0], b[1] - a[1]);
        let l = d.hypot(r).max(1e-6);
        [-r / l, d / l]
    };
    let m = line.len();
    let flat: Vec<[f32; 2]> = (0..m - 1).map(|i| lean(line[i], line[i + 1])).collect();
    for i in 0..m - 1 {
        let mean = |a: usize, b: usize| [(flat[a][0] + flat[b][0]) * 0.5, (flat[a][1] + flat[b][1]) * 0.5];
        let (na, nb) = if smooth { (mean(i.max(1) - 1, i), mean(i, (i + 1).min(m - 2))) } else { (flat[i], flat[i]) };
        for j in 0..n {
            let aim = |v: [f32; 2], j: usize| {
                let (s, q) = (j as f32 / n as f32 * TAU).sin_cos();
                let mut o = [0.0; 3];
                o[axis] = dir * v[0];
                o[2 - axis] = q * v[1];
                o[1] = s * v[1];
                unit(o)
            };
            k.put([at(line[i], j), at(line[i], j + 1), at(line[i + 1], j + 1), at(line[i + 1], j)], [aim(na, j), aim(na, j + 1), aim(nb, j + 1), aim(nb, j)], ink);
        }
    }
}

/// Скруглённый прямоугольник: точки против часовой стрелки от правого нижнего угла, по N на угол, и парные точки на наружной рамке.
const TURN: usize = 4;
fn frame([x0, y0, x1, y1]: [f32; 4], r: [f32; 2], [a0, b0, a1, b1]: [f32; 4]) -> Vec<[[f32; 2]; 2]> {
    let mut v = vec![];
    for (q, (cx, cy, ox, oy)) in [(x1 - r[0], y0 + r[1], a1, b0), (x1 - r[0], y1 - r[1], a1, b1), (x0 + r[0], y1 - r[1], a0, b1), (x0 + r[0], y0 + r[1], a0, b0)].into_iter().enumerate() {
        for i in 0..TURN {
            let t = i as f32 / (TURN - 1) as f32;
            let (s, c) = ((q as f32 - 1.0 + t) * PI / 2.0).sin_cos();
            let p = [cx + r[0] * c, cy + r[1] * s];
            // Крайние точки дуги смотрят прямо на рамку, средние — в её угол.
            let first = if q % 2 == 0 { [p[0], oy] } else { [ox, p[1]] };
            let last = if q % 2 == 0 { [ox, p[1]] } else { [p[0], oy] };
            v.push([p, if i == 0 { first } else if i == TURN - 1 { last } else { [ox, oy] }]);
        }
    }
    v
}

impl Shop {
    fn skin(&self) -> &Skin {
        self.skin.as_ref().expect("обвод есть у подробной машины")
    }
    /// Полоса по борту вдоль кузова: огибает его и обрывается у арок. off — насколько выступает.
    pub fn band(&mut self, side: f32, off: f32, [z0, z1]: [f32; 2], [y0, y1]: [f32; 2], ink: Ink) {
        let (k, r) = (self.skin(), self.skin().arch() + 0.012);
        let n = ((z1 - z0) / 0.1).ceil().max(1.0) as usize;
        let mut zs: Vec<f32> = (0..=n).map(|i| z0 + (z1 - z0) * i as f32 / n as f32).collect();
        for a in &k.axles {
            zs.extend([-1.0, -0.98, -0.9, -0.75, -0.5, 0.0, 0.5, 0.75, 0.9, 0.98, 1.0].map(|t| a + r * t).into_iter().filter(|z| (z0..z1).contains(z)));
        }
        zs.sort_by(f32::total_cmp);
        zs.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
        let foot = |z: f32| k.axles.iter().filter(|a| (z - **a).abs() < r).map(|a| k.wheel + (r * r - (z - a).powi(2)).max(0.0).sqrt()).fold(y0, f32::max).min(y1);
        let cx = self.cx;
        let at = |z: f32, y: f32| [cx + side * (k.out(z, y) + off), y, z];
        let mut all = vec![];
        for w in zs.windows(2) {
            let (a, b) = (foot(w[0]), foot(w[1]));
            // Высокая полоса повторяет выпуклость борта.
            let m = if y1 - y0 > 0.05 { 3 } else { 1 };
            for i in 0..m {
                let y = |foot: f32, i: usize| foot + (y1 - foot) * i as f32 / m as f32;
                if y1 - a > 1e-3 || y1 - b > 1e-3 {
                    all.push([at(w[0], y(a, i)), at(w[1], y(b, i)), at(w[1], y(b, i + 1)), at(w[0], y(a, i + 1))]);
                }
            }
        }
        all.into_iter().for_each(|p| self.k.flat(p, [side, 0.0, 0.0], ink));
    }
    /// Щель на кузове: точки — глубина и высота на борту.
    fn seam(&mut self, side: f32, line: &[[f32; 2]], wide: f32, ink: Ink) {
        let cx = self.cx;
        for w in line.windows(2) {
            let d = [w[1][0] - w[0][0], w[1][1] - w[0][1]];
            let l = d[0].hypot(d[1]).max(1e-5);
            let n = (l / 0.12).ceil() as usize;
            let (px, py) = (-d[1] / l * wide * 0.5, d[0] / l * wide * 0.5);
            for i in 0..n {
                let k = self.skin();
                let at = |t: f32, s: f32| {
                    let (z, y) = (w[0][0] + d[0] * t + px * s, w[0][1] + d[1] * t + py * s);
                    [cx + side * (k.out(z, y) + 0.005), y, z]
                };
                let (a, b) = (i as f32 / n as f32, (i + 1) as f32 / n as f32);
                let p = [at(a, -1.0), at(b, -1.0), at(b, 1.0), at(a, 1.0)];
                self.k.flat(p, [side, 0.0, 0.0], ink);
            }
        }
    }
    /// Щель на крышке: точки — вынос и глубина.
    fn crack(&mut self, a: [f32; 2], b: [f32; 2], wide: f32, ink: Ink) {
        let (d, cx) = ([b[0] - a[0], b[1] - a[1]], self.cx);
        let l = d[0].hypot(d[1]).max(1e-5);
        let n = (l / 0.08).ceil() as usize;
        let k = self.skin();
        let top = |x: f32, z: f32| {
            let r = k.row(z);
            let lid = r[4] - 0.06;
            if x.abs() <= lid {
                return r[6] + 0.016 * (1.0 - (x / lid).powi(2)) + 0.005;
            }
            // За краем крышки щель идёт по плечу.
            let (mut a, mut b) = (0.0, 1.0);
            for _ in 0..12 {
                let t = (a + b) * 0.5;
                if Skin::curl(&r, t)[0] > x.abs() { a = t } else { b = t }
            }
            Skin::curl(&r, a)[1] + 0.006
        };
        let at = |t: f32, s: f32| {
            let (x, z) = (a[0] + d[0] * t - d[1] / l * wide * 0.5 * s, a[1] + d[1] * t + d[0] / l * wide * 0.5 * s);
            [cx + x, top(x, z), z]
        };
        let all: Vec<_> = (0..n).map(|i| (i as f32 / n as f32, (i + 1) as f32 / n as f32)).map(|(a, b)| [at(a, -1.0), at(b, -1.0), at(b, 1.0), at(a, 1.0)]).collect();
        all.into_iter().for_each(|p| self.k.flat(p, [0.0, 1.0, 0.0], ink));
    }

    /// Кузов ниже окон: борта с арками, капот, крышка багажника, торцы со скруглённым ребром. holes — вырезы в передней и задней стенке.
    pub fn shell(&mut self, b: &Body, holes: [&[[f32; 4]]; 2]) {
        const ALL: usize = SIDE + SHOULDER + LID;
        let cx = self.cx;
        let bed = b.low[1] > 1.5 && b.hull[0][0] < 1.0;
        // Проёмы в верхней крышке: под салоном, багажник, кузов пикапа.
        let mut gone = vec![[b.low[1] + if self.cut == Cut::Gate { -9.0 } else { 0.012 }, b.low[2] - 0.012]];
        if self.cut == Cut::Deck {
            gone.push(b.deck());
        }
        if bed {
            gone.push([if self.up { -9.0 } else { b.hull[0][0] + 0.07 }, b.low[1] + 0.02]);
        }
        let [z0, z1] = self.skin().ends();
        let extra: Vec<f32> = gone.iter().flatten().copied().filter(|z| (z0..z1).contains(z)).collect();
        let k = self.skin.take().expect("обвод есть у подробной машины");
        let cols = k.columns(&extra);
        let points: Vec<Vec<(V3, V3)>> = cols
            .iter()
            .map(|&[z, foot]| {
                (0..=ALL)
                    .map(|j| {
                        let p = k.point(z, j, foot);
                        ([p[0], p[1], z], k.normal(z, j, foot))
                    })
                    .collect()
            })
            .collect();
        for side in [-1.0f32, 1.0] {
            let put = |(p, n): (V3, V3)| ([cx + side * p[0], p[1], p[2]], [side * n[0], n[1], n[2]]);
            for (i, w) in points.windows(2).enumerate() {
                if cols[i + 1][0] - cols[i][0] < 1e-4 {
                    continue;
                }
                let mid = (cols[i][0] + cols[i + 1][0]) * 0.5;
                let open = gone.iter().any(|g| (g[0]..g[1]).contains(&mid));
                for j in 0..if open { SIDE + SHOULDER } else { ALL } {
                    let q = [put(w[0][j]), put(w[1][j]), put(w[1][j + 1]), put(w[0][j + 1])];
                    self.k.put(q.map(|q| q.0), q.map(|q| q.1), self.paint);
                }
                // Подгиб порога.
                if [cols[i], cols[i + 1]].iter().all(|c| (c[1] - k.row(c[0])[1]).abs() < 1e-3) {
                    let (a, b) = (put(w[0][0]).0, put(w[1][0]).0);
                    self.k.flat([a, b, [b[0] - side * 0.09, b[1] + 0.004, b[2]], [a[0] - side * 0.09, a[1] + 0.004, a[2]]], [0.0, -1.0, 0.0], self.trim);
                }
            }
        }
        // Торцы: скругление и плоская стенка внутри него.
        for (e, (dir, holes)) in [(-1.0f32, holes[1]), (1.0, holes[0])].into_iter().enumerate() {
            let edge = if e == 0 { &points[0] } else { &points[points.len() - 1] };
            if e == 0 && self.cut == Cut::Gate {
                continue;
            }
            let zf = edge[0].0[2] + dir * EDGE * 0.7;
            let inset: Vec<V3> = (0..=ALL)
                .map(|j| {
                    let p = edge[j].0;
                    let (a, b) = (edge[j.saturating_sub(1)].0, edge[(j + 1).min(ALL)].0);
                    let t = unit([b[0] - a[0], b[1] - a[1], 0.0]);
                    // Внутрь — влево от хода снизу вверх к середине.
                    [(p[0] - t[1] * EDGE).max(0.0), p[1] + t[0] * EDGE, zf]
                })
                .map(|p| if p[0] < 0.02 { [0.0, p[1], p[2]] } else { p })
                .collect();
            for side in [-1.0f32, 1.0] {
                let put = |p: V3| [cx + side * p[0], p[1], p[2]];
                for j in 0..ALL {
                    // Борт пикапа наверху открыт.
                    if bed && self.up && e == 0 && j >= SIDE + SHOULDER {
                        continue;
                    }
                    let tilt = |n: V3, t: f32| unit([side * n[0] * (1.0 - t), n[1] * (1.0 - t), n[2] * (1.0 - t) + dir * t]);
                    let half = |j: usize| -> V3 {
                        let (p, q) = (edge[j].0, inset[j]);
                        [p[0] + (q[0] - p[0]) * 0.3, p[1] + (q[1] - p[1]) * 0.3, p[2] + (q[2] - p[2]) * 0.72]
                    };
                    let (n, m) = (edge[j].1, edge[j + 1].1);
                    self.k.put([put(edge[j].0), put(edge[j + 1].0), put(half(j + 1)), put(half(j))], [tilt(n, 0.1), tilt(m, 0.1), tilt(m, 0.55), tilt(n, 0.55)], self.paint);
                    self.k.put([put(half(j)), put(half(j + 1)), put(inset[j + 1]), put(inset[j])], [tilt(n, 0.55), tilt(m, 0.55), tilt(m, 1.0), tilt(n, 1.0)], self.paint);
                }
            }
            self.wall(dir, zf, &inset.iter().map(|p| [p[0], p[1]]).collect::<Vec<_>>(), holes);
        }
        // Арки: отбортовка, подкрылок и тёмная глубина за колесом.
        let (r, black) = (k.arch(), Ink::Flat(BLACK));
        for a in &k.axles {
            let all = k.sweep(*a);
            let at = |i: usize, r: f32| [k.wheel + r * all[i][0], a - r * all[i][1]];
            for side in [-1.0f32, 1.0] {
                for i in 0..all.len() - 1 {
                    let (p, q) = (at(i, r), at(i + 1, r));
                    let x = |p: [f32; 2]| k.out(p[1], p[0]);
                    let to = |p: [f32; 2], x: f32| [cx + side * x, p[0], p[1]];
                    let mid = [0.0, k.wheel - (p[0] + q[0]) * 0.5, a - (p[1] + q[1]) * 0.5];
                    // Валик по краю: наружу, вниз и внутрь.
                    let (p2, q2) = (at(i, r + 0.022), at(i + 1, r + 0.022));
                    self.k.flat([to(p, x(p) + 0.009), to(q, x(q) + 0.009), to(q2, x(q2) + 0.009), to(p2, x(p2) + 0.009)], [side, 0.0, 0.0], self.paint);
                    self.k.flat([to(p2, x(p2) + 0.009), to(q2, x(q2) + 0.009), to(at(i + 1, r + 0.03), x(at(i + 1, r + 0.03))), to(at(i, r + 0.03), x(at(i, r + 0.03)))], [side * 0.5, -mid[1], -mid[2]], self.paint);
                    self.k.flat([to(p, x(p) + 0.009), to(q, x(q) + 0.009), to(q, x(q) - 0.03), to(p, x(p) - 0.03)], mid, self.paint);
                    self.k.flat([to(p, x(p) - 0.03), to(q, x(q) - 0.03), to(q, x(q) - 0.24), to(p, x(p) - 0.24)], mid, black);
                    let hub = [k.wheel.min(p[0].min(q[0])), *a];
                    self.k.flat([to(hub, x(p) - 0.235), to(p, x(p) - 0.235), to(q, x(q) - 0.235), to(hub, x(p) - 0.235)], [side, 0.0, 0.0], black);
                }
                // Ниже оси подкрылок закрыт листом до порога.
                let (p, q) = (at(0, r), at(all.len() - 1, r));
                let low = k.row(*a)[1] - 0.03;
                let x = k.out(*a, k.wheel + r) - 0.235;
                self.k.flat([[cx + side * x, low, p[1]], [cx + side * x, low, q[1]], [cx + side * x, q[0], q[1]], [cx + side * x, p[0], p[1]]], [side, 0.0, 0.0], black);
            }
        }
        // Днище: под машину не видно насквозь.
        let mut zs: Vec<f32> = k.hull.iter().map(|h| h[0]).chain(k.axles.iter().flat_map(|a| [a - r, a + r])).collect();
        zs.sort_by(f32::total_cmp);
        for w in zs.windows(2) {
            let (p, q) = (k.row(w[0]), k.row(w[1]));
            let m = (w[0] + w[1]) * 0.5;
            let cut = if k.axles.iter().any(|a| (m - a).abs() < r) { 0.23 } else { 0.08 };
            self.k.flat([[cx - p[2] + cut, p[1] + 0.02, w[0]], [cx + p[2] - cut, p[1] + 0.02, w[0]], [cx + q[2] - cut, q[1] + 0.02, w[1]], [cx - q[2] + cut, q[1] + 0.02, w[1]]], [0.0, -1.0, 0.0], black);
        }
        self.skin = Some(k);
    }

    /// Плоская стенка торца с прямоугольными вырезами. half — полуширина и высота снизу вверх.
    fn wall(&mut self, dir: f32, z: f32, half: &[[f32; 2]], holes: &[[f32; 4]]) {
        let cx = self.cx;
        let (lo, hi) = (half[0][1], half[half.len() - 1][1]);
        let mut ys: Vec<f32> = half.iter().map(|p| p[1]).chain(holes.iter().flat_map(|h| [h[1], h[3]])).filter(|y| (lo..=hi).contains(y)).collect();
        ys.sort_by(f32::total_cmp);
        ys.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
        let wide = |y: f32| {
            let i = half.windows(2).position(|w| y <= w[1][1] + 1e-5).unwrap_or(half.len() - 2);
            let (a, b) = (half[i], half[i + 1]);
            a[0] + (b[0] - a[0]) * if b[1] - a[1] < 1e-6 { 1.0 } else { ((y - a[1]) / (b[1] - a[1])).clamp(0.0, 1.0) }
        };
        for w in ys.windows(2) {
            let mid = (w[0] + w[1]) * 0.5;
            let mut cuts: Vec<[f32; 2]> = holes.iter().filter(|h| (h[1]..h[3]).contains(&mid)).map(|h| [h[0], h[2]]).collect();
            cuts.sort_by(|a, b| a[0].total_cmp(&b[0]));
            let (a, b) = (wide(w[0]), wide(w[1]));
            let mut from = [-a, -b];
            for c in cuts.into_iter().chain([[f32::MAX; 2]]) {
                // Последний кусок тянется до края стенки.
                let to = if c[0] == f32::MAX { [a, b] } else { [c[0]; 2] };
                if to[0] > from[0] + 1e-4 || to[1] > from[1] + 1e-4 {
                    self.k.flat([[cx + from[0], w[0], z], [cx + to[0], w[0], z], [cx + to[1], w[1], z], [cx + from[1], w[1], z]], [0.0, 0.0, dir], self.paint);
                }
                from = [c[1]; 2];
            }
        }
    }

    /// Салон снаружи: стенки с окнами, скруглённые стойки, крыша без острых рёбер.
    pub fn house(&mut self, b: &Body) {
        /// Доля высоты, с которой стенка заворачивает на крышу.
        const EAVE: f32 = 0.94;
        let (l, t, cx) = (b.low, b.top, self.cx);
        let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
        let gate = self.cut == Cut::Gate;
        // Обход салона по кругу: корма, правый борт, нос, левый борт. u идёт по ходу обхода, h — наружу.
        let wall = |k: usize, u: f32, v: f32, h: f32| -> V3 {
            let (w, y) = (mix(l[0], t[0], v), mix(b.belt, b.roof, v));
            let (z0, z1) = (mix(l[1], t[1], v), mix(l[2], t[2], v));
            match k {
                0 => [cx + mix(-w, w, u), y, z0 - h],
                1 => [cx + w + h, y, mix(z0, z1, u)],
                2 => [cx + mix(w, -w, u), y, z1 + h],
                _ => [cx - w - h, y, mix(z1, z0, u)],
            }
        };
        let long = [2.0 * t[0], t[2] - t[1]];
        // Скругление угла, доля стенки. Сзади у машины с пятой дверью угол острый: к нему примыкает проём.
        let round = |k: usize, end: bool| {
            let rear = k == 0 || (k == 1 && !end) || (k == 3 && end);
            (if gate && rear { 0.008 } else { 0.065 }) / long[k % 2]
        };
        let aim: [V3; 4] = std::array::from_fn(|k| {
            let n = unit(cross(sub(wall(k, 1.0, 0.0, 0.0), wall(k, 0.0, 0.0, 0.0)), sub(wall(k, 0.5, 1.0, 0.0), wall(k, 0.5, 0.0, 0.0))));
            let out = [[0.0, 0.0, -1.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [-1.0, 0.0, 0.0]][k];
            if dot(n, out) < 0.0 { n.map(|v| -v) } else { n }
        });
        let (paint, seal, lining) = (self.paint, if self.burnt { self.trim } else { Ink::Flat(BLACK) }, self.inside(Ink::Flat(GREY)));
        for k in usize::from(gate)..4 {
            let n = aim[k];
            let back = n.map(|v| -v);
            let panes: Vec<[f32; 2]> = match k {
                0 if !b.rear => vec![],
                0 | 2 => vec![[0.065, 0.935]],
                1 => b.side.to_vec(),
                _ => b.side.iter().rev().map(|p| [1.0 - p[1], 1.0 - p[0]]).collect(),
            };
            let (u0, u1) = (round(k, false), 1.0 - round(k, true));
            let tall = b.roof - b.belt;
            let sheet = |s: &mut Kit, u: [f32; 2], v: [f32; 2]| {
                s.put([wall(k, u[0], v[0], 0.0), wall(k, u[1], v[0], 0.0), wall(k, u[1], v[1], 0.0), wall(k, u[0], v[1], 0.0)], [n; 4], paint);
                s.put([wall(k, u[0], v[0], -0.03), wall(k, u[1], v[0], -0.03), wall(k, u[1], v[1], -0.03), wall(k, u[0], v[1], -0.03)], [back; 4], lining);
                s.quads.last_mut().expect("только что добавлен").gain = 0.95;
            };
            // Задние двери распахнуты. У пикапа откинут только борт, стенка кабины на месте.
            if k == 0 && self.up && l[1] < 1.5 {
                continue;
            }
            if panes.is_empty() {
                sheet(&mut self.k, [u0, u1], [0.0, EAVE]);
                continue;
            }
            for (i, p) in panes.iter().enumerate() {
                let from = if i == 0 { u0 } else { (panes[i - 1][1] + p[0]) * 0.5 };
                let to = if i + 1 == panes.len() { u1 } else { (p[1] + panes[i + 1][0]) * 0.5 };
                // Глухой борт фургона до окна кабины.
                let from = if p[0] - from > 0.12 {
                    let cut = p[0] - 0.03;
                    sheet(&mut self.k, [from, cut], [0.0, EAVE]);
                    cut
                } else {
                    from
                };
                let pane = [p[0].max(from + 0.004), 0.07, p[1].min(to - 0.004), 0.885];
                let ring = frame(pane, [0.045 / long[k % 2], 0.045 / tall], [from, 0.0, to, EAVE]);
                let m = ring.len();
                let mid = [(pane[0] + pane[2]) * 0.5, (pane[1] + pane[3]) * 0.5];
                // Точка чуть внутри края окна: по ней ложится резинка.
                let shrink = |q: [f32; 2], d: f32| [q[0] - (q[0] - mid[0]).signum() * d / long[k % 2], q[1] - (q[1] - mid[1]).signum() * d / tall];
                for j in 0..m {
                    let (a, c) = (ring[j], ring[(j + 1) % m]);
                    let at = |q: [f32; 2], h: f32| wall(k, q[0], q[1], h);
                    self.k.put([at(a[1], 0.0), at(c[1], 0.0), at(c[0], 0.0), at(a[0], 0.0)], [n; 4], paint);
                    self.k.put([at(a[1], -0.03), at(c[1], -0.03), at(c[0], -0.03), at(a[0], -0.03)], [back; 4], lining);
                    self.k.quads.last_mut().expect("только что добавлен").gain = 0.95;
                    let (a, c) = (a[0], c[0]);
                    self.k.put([at(a, 0.003), at(c, 0.003), at(shrink(c, 0.013), 0.003), at(shrink(a, 0.013), 0.003)], [n; 4], seal);
                    let inward = sub(at(mid, 0.0), at([(a[0] + c[0]) * 0.5, (a[1] + c[1]) * 0.5], 0.0));
                    self.k.flat([at(shrink(a, 0.013), 0.003), at(shrink(c, 0.013), 0.003), at(shrink(c, 0.013), -0.03), at(shrink(a, 0.013), -0.03)], inward, seal);
                }
                let at = |u: f32, v: f32| wall(k, u, v, -0.01);
                if self.smashed && k == 2 {
                    // От лобового стекла остались осколки по краю.
                    for j in 0..m {
                        let (a, c) = (ring[j][0], ring[(j + 1) % m][0]);
                        let deep = 0.12 + 0.35 * (hash([j as i32 * 7, k as i32, 3]) % 100) as f32 / 100.0;
                        let q = [mix(a[0], mid[0], deep), mix(a[1], mid[1], deep)];
                        self.k.put([at(a[0], a[1]), at(c[0], c[1]), at(q[0], q[1]), at(q[0], q[1])], [n; 4], Ink::Whole(L::Glass));
                        let e = self.k.quads.len() - 1;
                        clear(&mut self.k.quads[e..]);
                    }
                } else if !self.burnt {
                    self.k.put([at(pane[0], pane[1]), at(pane[2], pane[1]), at(pane[2], pane[3]), at(pane[0], pane[3])], [n; 4], Ink::Whole(L::Glass));
                    let e = self.k.quads.len() - 1;
                    clear(&mut self.k.quads[e..]);
                }
            }
        }
        // Стойки: дуга от стенки к стенке.
        let arc = |k: usize, i: usize, v: f32| -> V3 {
            let (a, c, b) = (wall(k, 1.0 - round(k, true), v, 0.0), wall(k, 1.0, v, 0.0), wall((k + 1) % 4, round((k + 1) % 4, false), v, 0.0));
            let t = i as f32 / TURN as f32;
            std::array::from_fn(|j| a[j] * (1.0 - t).powi(2) + 2.0 * c[j] * t * (1.0 - t) + b[j] * t * t)
        };
        for k in 0..4 {
            let n = |i: usize| {
                let t = i as f32 / TURN as f32;
                unit(std::array::from_fn(|j| mix(aim[k][j], aim[(k + 1) % 4][j], t)))
            };
            for i in 0..TURN {
                self.k.put([arc(k, i, 0.0), arc(k, i + 1, 0.0), arc(k, i + 1, EAVE), arc(k, i, EAVE)], [n(i), n(i + 1), n(i + 1), n(i)], paint);
            }
            let (a, b) = (arc(k, 0, 0.0), arc(k, TURN, 0.0));
            let (c, d) = (arc(k, TURN, EAVE), arc(k, 0, EAVE));
            let mid = [cx, 0.0, (l[1] + l[2]) * 0.5];
            let inner = |p: V3| [mix(p[0], mid[0], 0.03), p[1], mix(p[2], mid[2], 0.02)];
            self.k.flat([a, b, c, d].map(inner), sub(mid, a), lining);
            self.k.quads.last_mut().expect("только что добавлен").gain = 0.95;
        }
        // Крыша кольцами от стенок к середине.
        let ring = |v: f32| -> Vec<V3> {
            let mut p = vec![];
            for k in 0..4 {
                let (a, b) = (round(k, false), 1.0 - round(k, true));
                p.extend((1..5).map(|i| wall(k, mix(a, b, i as f32 / 5.0), v, 0.0)));
                p.extend((0..=TURN).map(|i| arc(k, i, v)));
            }
            p.push(p[0]);
            p
        };
        let (eave, top, mid) = (ring(EAVE), ring(1.0), [cx, b.roof + 0.05, (t[1] + t[2]) * 0.5]);
        let crown = |p: &V3, s: f32| [mix(mid[0], p[0], s), b.roof + 0.006 + 0.044 * (1.0 - s.powi(4)), mix(mid[2], p[2], s)];
        // Край плоской крыши отступает от стенки.
        let lip: Vec<V3> = top.iter().map(|p| crown(p, 0.93)).collect();
        let bend = |t: f32| -> Vec<V3> { eave.iter().zip(&top).zip(&lip).map(|((a, c), b)| std::array::from_fn(|j| a[j] * (1.0 - t).powi(2) + 2.0 * (c[j] + if j == 1 { 0.004 } else { 0.0 }) * t * (1.0 - t) + b[j] * t * t)).collect() };
        let mut rows = vec![eave.clone(), bend(0.25), bend(0.5), bend(0.75), lip.clone()];
        rows.extend([0.72, 0.45, 0.2, 0.0].map(|s| top.iter().map(|p| crown(p, s)).collect::<Vec<_>>()));
        self.k.skin(&rows, Out::From([mid[0], b.belt, mid[2]]), paint);
    }

    /// То, что видно сквозь стёкла закрытой машины: пол, обивка дверей, кресла, торпедо и руль. Издали то же самое, но реже гранями.
    pub fn cockpit(&mut self, b: &Body, van: bool) {
        self.k.far = match self.lod {
            Lod::Rich => 0.0,
            Lod::Far => 0.09,
            _ => 0.018,
        };
        let (cx, from) = (self.cx, self.k.quads.len());
        let (low, belt, wide, nose) = (b.mid()[1] + 0.1, b.belt, b.low[0] - 0.035, b.low[2]);
        let (board, cloth, trim, dark) = (self.inside(Ink::Flat(GREY)), self.inside(Ink::Tex(L::Sofa)), self.trim, self.inside(Ink::Flat(BLACK)));
        let front = b.door[0] + 0.1;
        // Сзади салон кончается перегородкой или задней стенкой.
        let tail = if van && b.side.len() == 1 { front - 0.12 } else { b.low[1] + 0.03 };
        self.k.flat([[cx - wide, low, tail], [cx + wide, low, tail], [cx + wide, low, nose], [cx - wide, low, nose]], [0.0, 1.0, 0.0], trim);
        self.cheek([[wide, low, tail], [wide, low, nose], [wide, belt + 0.02, nose], [wide, belt + 0.02, tail]], board);
        // Подоконник от обивки до стекла.
        self.cheek([[wide, belt + 0.02, tail], [wide, belt + 0.02, nose], [wide + 0.03, belt + 0.034, nose], [wide + 0.03, belt + 0.034, tail]], trim);
        let head = b.roof - 0.03;
        self.k.flat([[cx - b.top[0] + 0.03, head, tail.max(b.top[1])], [cx + b.top[0] - 0.03, head, tail.max(b.top[1])], [cx + b.top[0] - 0.03, head, b.top[2]], [cx - b.top[0] + 0.03, head, b.top[2]]], [0.0, -1.0, 0.0], board);
        // Подлокотники и карманы на дверях.
        for side in [-1.0f32, 1.0] {
            let x = cx + side * wide;
            let z = b.door;
            let (a, c) = (x - side * 0.05, x);
            self.k.soft([a.min(c), belt - 0.22, z[0] + 0.12], [a.max(c), belt - 0.17, z[1] - 0.2], 0.02, trim, if side > 0.0 { RIGHT } else { LEFT });
        }
        let seat = |s: &mut Shop, x: [f32; 2], z: f32, heads: &[f32]| {
            let base = low + 0.12;
            s.k.soft([cx + x[0], base, z + 0.10], [cx + x[1], base + 0.18, z + 0.58], 0.045, cloth, DOWN);
            // Спинка откинута: два бруска друг над другом.
            s.k.soft([cx + x[0] + 0.01, base + 0.12, z + 0.03], [cx + x[1] - 0.01, belt + 0.02, z + 0.17], 0.045, cloth, DOWN);
            s.k.soft([cx + x[0] + 0.03, belt - 0.04, z], [cx + x[1] - 0.03, belt + 0.18, z + 0.12], 0.045, cloth, DOWN);
            for h in heads {
                s.k.soft([cx + h - 0.12, belt + 0.21, z + 0.01], [cx + h + 0.12, belt + 0.34, z + 0.10], 0.035, cloth, 0);
                for d in [-0.05, 0.05] {
                    s.k.rod([cx + h + d, belt + 0.16, z + 0.055], [cx + h + d, belt + 0.23, z + 0.055], 0.006, 4, Ink::Flat(STEEL));
                }
            }
        };
        let mid = wide * 0.5;
        for x in [-mid, mid] {
            seat(self, [x - 0.24, x + 0.24], front, &[x]);
        }
        if van && b.side.len() == 1 {
            self.k.sheet([cx - wide, low], [cx + wide, belt], tail, board);
            self.k.flat([[cx - wide, belt, tail], [cx + wide, belt, tail], [cx + b.top[0] - 0.02, head, tail], [cx - b.top[0] + 0.02, head, tail]], [0.0, 0.0, 1.0], board);
        } else if van {
            // Маршрутка: ряды до самой кормы, у двери проход.
            let mut z = front - 0.78;
            while z > tail {
                seat(self, [-0.18, wide - 0.03], z, &[0.08, wide - 0.28]);
                z -= 0.78;
            }
        } else {
            let z = (b.axles[0] + if b.side.len() == 3 { 0.46 } else { 0.28 }).max(b.low[1] + 0.12);
            if front - z > 0.5 {
                seat(self, [-wide + 0.03, wide - 0.03], z, &[-mid, mid]);
            }
            // Полка за спинкой.
            self.k.flat([[cx - wide, belt + 0.012, tail - 0.03], [cx + wide, belt + 0.012, tail - 0.03], [cx + wide, belt + 0.012, z.min(front) + 0.02], [cx - wide, belt + 0.012, z.min(front) + 0.02]], [0.0, 1.0, 0.0], dark);
        }
        self.k.soft([cx - wide, belt - 0.3, nose - 0.36], [cx + wide, belt + 0.02, nose + 0.04], 0.05, trim, FRONT | LEFT | RIGHT);
        // Щиток приборов, бардачок, магнитола.
        self.k.soft([cx + 0.18, belt - 0.02, nose - 0.40], [cx + 0.58, belt + 0.075, nose - 0.2], 0.03, dark, DOWN);
        self.k.sheet_back([cx - 0.12, belt - 0.22], [cx + 0.12, belt - 0.05], nose - 0.364, dark);
        self.k.sheet_back([cx - wide + 0.1, belt - 0.25], [cx - 0.2, belt - 0.1], nose - 0.364, dark);
        let hub = [cx + mid, belt - 0.01, nose - 0.46];
        let ring = |a: f32, r: f32| {
            let (s, c) = a.sin_cos();
            [hub[0] + c * r, hub[1] + s * r * 0.86, hub[2] + s * r * 0.5]
        };
        if self.lod > Lod::Far {
            let n = if self.lod == Lod::Rich { 16 } else { 8 };
            for i in 0..n {
                self.k.rod(ring(i as f32 / n as f32 * TAU, 0.175), ring((i + 1) as f32 / n as f32 * TAU, 0.175), 0.013, 5, dark);
            }
            for a in [0.1, PI - 0.1, -PI / 2.0] {
                self.k.rod(hub, ring(a, 0.17), 0.012, 4, dark);
            }
            self.k.rod(hub, [hub[0], hub[1] - 0.05, hub[2] + 0.12], 0.035, 7, dark);
            // Рычаг передач.
            self.k.rod([cx, low, front + 0.62], [cx, low + 0.3, front + 0.56], 0.012, 5, dark);
        }
        self.k.soft([cx - 0.1, b.roof - 0.13, b.top[2] + 0.02], [cx + 0.1, b.roof - 0.07, b.top[2] + 0.045], 0.012, dark, 0);
        self.k.quads[from..].iter_mut().for_each(|q| q.gain = 0.95);
        self.k.far = 0.0;
    }

    /// Колесо вблизи. x — наружная сторона шины, side ±1. alloy — литой диск со спицами, иначе штампованный с колпаком.
    pub fn tyre(&mut self, x: f32, z: f32, side: f32, r: f32, on: bool, alloy: bool, rim: Ink) {
        const N: usize = 32;
        let c = [x, r, z];
        let (black, steel) = (Ink::Flat(BLACK), self.inside(Ink::Flat(STEEL)));
        let nuts = |s: &mut Shop, deep: f32, ring: f32, n: usize, size: f32, ink: Ink| {
            for i in 0..n {
                let (a, q) = (i as f32 / n as f32 * TAU + 0.3).sin_cos();
                spin(&mut s.k, [x, r + a * ring, z + q * ring], 0, side, &[[deep, size], [deep + 0.009, size], [deep + 0.012, size * 0.6], [deep + 0.012, 0.0]], 6, false, ink);
            }
        };
        // Тормозной диск и ступица: их видно и без колеса.
        let rust = if self.burnt { self.trim } else { Ink::Flat(IRON) };
        if !on {
            spin(&mut self.k, c, 0, side, &[[-0.13, r * 0.48], [-0.075, r * 0.48], [-0.075, r * 0.26], [-0.045, r * 0.24], [-0.045, r * 0.1], [-0.03, 0.0]], 24, false, rust);
            return nuts(self, -0.045, r * 0.17, 5, 0.009, steel);
        }
        let tire = if self.burnt { self.trim } else { Ink::Tex(L::Tire) };
        let w = 0.175;
        // Боковина, плечо, протектор с двумя канавками, внутренняя боковина. Счёт от внутреннего края наружу.
        spin(
            &mut self.k,
            c,
            0,
            side,
            &[
                [-w + 0.006, r * 0.64],
                [-w, r * 0.84],
                [-w + 0.008, r * 0.955],
                [-w + 0.028, r * 0.992],
                [-w + 0.056, r],
                [-w + 0.059, r * 0.962],
                [-w + 0.069, r * 0.962],
                [-w + 0.072, r],
                [-0.072, r],
                [-0.069, r * 0.962],
                [-0.059, r * 0.962],
                [-0.056, r],
                [-0.03, r * 0.992],
                [-0.010, r * 0.955],
                [-0.001, r * 0.86],
                [0.0, r * 0.78],
                [-0.005, r * 0.70],
                [-0.014, r * 0.655],
            ],
            N,
            true,
            tire,
        );
        // Грунтозацепы на плече.
        for i in 0..N {
            let at = |t: f32, d: f32, k: f32| {
                let (s, q) = ((i as f32 + t) / N as f32 * TAU).sin_cos();
                [x + side * d, (r + s * r * k).max(0.0), z + q * r * k]
            };
            let (s, q) = ((i as f32 + 0.5) / N as f32 * TAU).sin_cos();
            for (a, b) in [((-0.048, 1.003), (-0.028, 0.999)), ((-0.028, 0.999), (-0.004, 0.955)), ((-0.004, 0.955), (0.0, 0.925))] {
                self.k.flat([at(0.2, a.0, a.1), at(0.8, a.0, a.1), at(0.8, b.0, b.1), at(0.2, b.0, b.1)], [side * 0.6, s, q], tire);
            }
            for (t, d) in [(0.2, -1.0f32), (0.8, 1.0)] {
                self.k.flat([at(t, -0.028, 0.999), at(t, -0.004, 0.955), at(t, -0.012, 0.94), at(t, -0.034, 0.98)], [0.0, q * d, -s * d], tire);
            }
        }
        if alloy {
            // Обод, за ним темнота, тормозной диск и пять спиц.
            spin(&mut self.k, c, 0, side, &[[-0.014, r * 0.665], [-0.004, r * 0.655], [-0.006, r * 0.61], [-0.03, r * 0.585], [-0.1, r * 0.56]], N, true, rim);
            self.round([x - side * 0.1, r, z], r * 0.57, N, 0, side, black);
            spin(&mut self.k, c, 0, side, &[[-0.09, r * 0.44], [-0.09, r * 0.2]], 24, false, rust);
            for i in 0..5 {
                let (s, q) = (i as f32 / 5.0 * TAU + PI / 2.0).sin_cos();
                let at = |l: f32, w: f32, d: f32| [x + side * d, r + r * (s * l + q * w), z + r * (q * l - s * w)];
                for (a, b) in [((0.12, 0.13, -0.018), (0.36, 0.085, -0.010)), ((0.36, 0.085, -0.010), (0.615, 0.115, -0.012))] {
                    // Спица гранёная: ребро посередине, скаты и бока вглубь.
                    for e in [-1.0f32, 1.0] {
                        let mid = [side * 1.4, q * e, -s * e];
                        self.k.flat([at(a.0, 0.0, a.2 + 0.004), at(b.0, 0.0, b.2 + 0.004), at(b.0, b.1 * e, b.2 - 0.006), at(a.0, a.1 * e, a.2 - 0.006)], mid, rim);
                        self.k.flat([at(a.0, a.1 * e, a.2 - 0.006), at(b.0, b.1 * e, b.2 - 0.006), at(b.0, b.1 * e, b.2 - 0.04), at(a.0, a.1 * e, a.2 - 0.04)], [0.0, q * e, -s * e], rim);
                    }
                }
            }
            spin(&mut self.k, c, 0, side, &[[-0.03, r * 0.2], [-0.013, r * 0.19], [-0.008, r * 0.13], [-0.010, r * 0.1], [-0.003, r * 0.09], [0.0, 0.0]], 16, true, rim);
            nuts(self, -0.016, r * 0.155, 5, 0.007, steel);
        } else {
            spin(&mut self.k, c, 0, side, &[[-0.014, r * 0.665], [-0.003, r * 0.655], [-0.005, r * 0.615], [-0.028, r * 0.585], [-0.034, r * 0.50], [-0.022, r * 0.42], [-0.020, r * 0.31]], N, true, rim);
            // Прорези по кругу.
            for i in 0..10 {
                let at = |t: f32, k: f32, d: f32| {
                    let (s, q) = ((i as f32 + t) / 10.0 * TAU).sin_cos();
                    [x + side * d, r + s * r * k, z + q * r * k]
                };
                self.k.flat([at(0.24, 0.56, -0.0285), at(0.76, 0.56, -0.0285), at(0.70, 0.485, -0.031), at(0.30, 0.485, -0.031)], [side, 0.0, 0.0], black);
            }
            let cap = self.inside(Ink::Flat(CHROME));
            spin(&mut self.k, c, 0, side, &[[-0.022, r * 0.27], [-0.004, r * 0.25], [0.008, r * 0.17], [0.012, r * 0.08], [0.012, 0.0]], 20, true, cap);
            nuts(self, -0.022, r * 0.355, if r > 0.42 { 8 } else { 5 }, r * 0.034, steel);
        }
    }

    /// Бампер: гнутый профиль огибает угол кузова. ahead — глубина стенки, dir — куда смотрит.
    fn bumper(&mut self, b: &Body, dir: f32, y: f32, bar: Ink) {
        let k = self.skin();
        let [z0, z1] = k.ends();
        let (end, r) = (if dir > 0.0 { z1 } else { z0 }, k.arch());
        // Бок кончается у арки.
        let near = k.axles.iter().map(|a| ((end - a) * dir).abs() - r - 0.03).fold(0.42, f32::min);
        let x = k.out(end - dir * 0.1, y + 0.1) + 0.004;
        let (cx, turn) = (self.cx, 0.11);
        // Половина обвода сверху: вынос, глубина и куда наружу.
        let mut half: Vec<([f32; 2], [f32; 2])> = vec![];
        for t in [near, near * 0.6] {
            half.push(([k.out(end - dir * t, y + 0.1).max(x - 0.01) + 0.004, end - dir * t], [1.0, 0.0]));
        }
        for i in 0..=5 {
            let (s, c) = (i as f32 / 5.0 * PI / 2.0).sin_cos();
            half.push(([x - turn + turn * c, end - dir * (turn - turn * s)], [c, dir * s]));
        }
        half.push(([x * 0.45, end + dir * 0.012], [0.0, dir]));
        half.push(([0.0, end + dir * 0.016], [0.0, dir]));
        let path: Vec<([f32; 2], [f32; 2])> = half.iter().copied().chain(half.iter().rev().skip(1).map(|(p, n)| ([-p[0], p[1]], [-n[0], n[1]]))).collect();
        let line = [[-0.02, 0.0], [0.024, 0.004], [0.040, 0.020], [0.046, 0.045], [0.046, 0.095], [0.040, 0.120], [0.024, 0.136], [-0.02, 0.14]];
        let lift = |([p, n], q): ([[f32; 2]; 2], [f32; 2])| -> V3 { [cx + p[0] + n[0] * q[0], y + q[1], p[1] + n[1] * q[0]] };
        let rows: Vec<Vec<V3>> = path.iter().map(|(p, n)| line.iter().map(|q| lift(([*p, *n], *q))).collect()).collect();
        let mid = [cx, y + 0.07, end - dir * 0.3];
        self.k.skin(&rows, Out::From(mid), bar);
        for e in [0, rows.len() - 1] {
            for i in 0..3 {
                self.k.flat([rows[e][i], rows[e][i + 1], rows[e][6 - i], rows[e][7 - i]], [0.0, 0.0, -dir], bar);
            }
        }
        // Накладка посередине: резиновая у хрома, выштамповка у пластика.
        let ink = if b.old { self.trim } else { self.inside(Ink::Flat(BLACK)) };
        for w in path.windows(2) {
            let at = |i: usize, o: f32, h: f32| lift(([w[i].0, w[i].1], [o, h]));
            let tall = if b.old { [0.055, 0.085] } else { [0.066, 0.072] };
            let out = [w[0].1[0] + w[1].1[0], 0.0, w[0].1[1] + w[1].1[1]];
            let d = if b.old { 0.054 } else { 0.0475 };
            self.k.flat([at(0, d, tall[0]), at(1, d, tall[0]), at(1, d, tall[1]), at(0, d, tall[1])], out, ink);
            if b.old {
                self.k.flat([at(0, d, tall[1]), at(1, d, tall[1]), at(1, 0.046, tall[1] + 0.004), at(0, 0.046, tall[1] + 0.004)], [out[0] * 0.2, 1.0, out[2] * 0.2], ink);
            }
        }
        if b.old {
            // Клыки.
            for side in [-1.0f32, 1.0] {
                let x = cx + side * 0.36;
                let (a, c) = (end + dir * 0.03, end + dir * 0.078);
                self.k.soft([x - 0.022, y - 0.012, a.min(c)], [x + 0.022, y + 0.158, a.max(c)], 0.015, bar, 0);
            }
        }
    }

    /// Фара в вырезе h: гнутый отражатель, лампа, поворотник с краю и стекло.
    fn lamp(&mut self, h: [f32; 4], z: f32, side: f32, lit: bool, frame: Ink) {
        const DEEP: f32 = 0.075;
        let cx = self.cx;
        let [x0, y0, x1, y1] = h;
        // Ближний к борту кусок — поворотник.
        let cut = 0.26 * (x1 - x0);
        let (a, b) = if side > 0.0 { (x0, x1 - cut) } else { (x0 + cut, x1) };
        let (t0, t1) = if side > 0.0 { (x1 - cut, x1) } else { (x0, x0 + cut) };
        let bowl = |s: &mut Shop, x0: f32, x1: f32, deep: f32, ink: Ink| {
            let rows: Vec<Vec<V3>> = (0..=6)
                .map(|i| {
                    let u = i as f32 / 3.0 - 1.0;
                    (0..=8)
                        .map(|j| {
                            let v = j as f32 / 4.0 - 1.0;
                            let round = (1.0 - u.powi(4)).max(0.0).sqrt() * (1.0 - v.powi(4)).max(0.0).sqrt();
                            [cx + x0 + (x1 - x0) * (v + 1.0) * 0.5, y0 + (y1 - y0) * (u + 1.0) * 0.5, z - deep * round]
                        })
                        .collect()
                })
                .collect();
            s.k.skin(&rows, Out::To([0.0, 0.0, 1.0]), ink);
        };
        let dark = Ink::Flat(BLACK);
        bowl(self, a, b, DEEP, if lit { Ink::Flat(CHROME) } else { dark });
        bowl(self, t0, t1, 0.03, if lit { Ink::Flat(MUSTARD) } else { dark });
        let mid = [cx + (a + b) * 0.5, (y0 + y1) * 0.5, z - DEEP * 0.95];
        if lit {
            spin(&mut self.k, mid, 2, 1.0, &[[0.0, 0.026], [0.02, 0.024], [0.034, 0.014], [0.034, 0.0]], 10, true, Ink::Flat(CREAM));
        }
        // Перегородка и ободок.
        let wall = if side > 0.0 { b } else { a };
        self.k.slab([cx + wall - 0.005, y0, z - 0.03], [cx + wall + 0.005, y1, z + 0.003], frame, BACK | TOP | DOWN);
        self.border(h, z, 0.011, 0.010, frame);
        if lit {
            self.pane(h, z + 0.003);
        }
    }
    /// Рамка вокруг выреза: выступает из стенки на h.
    fn border(&mut self, [x0, y0, x1, y1]: [f32; 4], z: f32, w: f32, h: f32, ink: Ink) {
        let cx = self.cx;
        for (lo, hi) in [([x0 - w, y0 - w], [x1 + w, y0]), ([x0 - w, y1], [x1 + w, y1 + w]), ([x0 - w, y0], [x0, y1]), ([x1, y0], [x1 + w, y1])] {
            self.k.slab([cx + lo[0], lo[1], z - 0.012], [cx + hi[0], hi[1], z + h], ink, BACK);
        }
    }
    fn pane(&mut self, [x0, y0, x1, y1]: [f32; 4], z: f32) {
        self.k.sheet([self.cx + x0, y0], [self.cx + x1, y1], z, Ink::Whole(L::Glass));
        let e = self.k.quads.len() - 1;
        clear(&mut self.k.quads[e..]);
    }
    /// Круглая фара в квадратном вырезе.
    fn round_lamp(&mut self, h: [f32; 4], z: f32, lit: bool) {
        const N: usize = 24;
        let c = [self.cx + (h[0] + h[2]) * 0.5, (h[1] + h[3]) * 0.5, z];
        let (half, r) = ((h[2] - h[0]) * 0.5, (h[2] - h[0]) * 0.5 - 0.004);
        for i in 0..N {
            let at = |i: usize| {
                let (s, q) = (i as f32 / N as f32 * TAU).sin_cos();
                let k = half / s.abs().max(q.abs());
                ([c[0] + q * r, c[1] + s * r, z], [c[0] + q * k, c[1] + s * k, z])
            };
            let (a, b) = (at(i), at(i + 1));
            self.k.flat([a.0, b.0, b.1, a.1], [0.0, 0.0, 1.0], self.paint);
        }
        let (chrome, dark) = (Ink::Flat(CHROME), Ink::Flat(BLACK));
        spin(&mut self.k, c, 2, 1.0, &[[0.0, r + 0.006], [0.018, r + 0.002], [0.024, r - 0.008], [0.018, r - 0.018], [0.002, r - 0.021]], N, true, chrome);
        spin(&mut self.k, c, 2, 1.0, &[[0.004, r - 0.018], [-0.03, r * 0.72], [-0.052, r * 0.42], [-0.06, 0.0]], N, true, if lit { chrome } else { dark });
        if !lit {
            return;
        }
        spin(&mut self.k, [c[0], c[1], z - 0.058], 2, 1.0, &[[0.0, 0.022], [0.03, 0.02], [0.042, 0.011], [0.044, 0.0]], 10, true, Ink::Flat(CREAM));
        let from = self.k.quads.len();
        self.round([c[0], c[1], z + 0.012], r - 0.015, 16, 2, 1.0, Ink::Whole(L::Glass));
        clear(&mut self.k.quads[from..]);
    }
    /// Решётка в вырезе: тёмная глубина, рёбра и рамка.
    fn grille(&mut self, h: [f32; 4], z: f32, old: bool, shine: bool) {
        let cx = self.cx;
        let [x0, y0, x1, y1] = h;
        let (dark, chrome) = (Ink::Flat(BLACK), Ink::Flat(CHROME));
        let bar = if shine || old { chrome } else { self.trim };
        self.k.sheet([cx + x0, y0], [cx + x1, y1], z - 0.05, dark);
        let n = ((y1 - y0) / if shine { 0.03 } else { 0.026 }).round() as usize;
        for i in 1..n {
            let y = y0 + (y1 - y0) * i as f32 / n as f32;
            // Ребро наклонено: верхняя кромка отступает назад.
            self.k.flat([[cx + x0, y - 0.006, z - 0.004], [cx + x1, y - 0.006, z - 0.004], [cx + x1, y + 0.004, z - 0.016], [cx + x0, y + 0.004, z - 0.016]], [0.0, 0.4, 1.0], bar);
            self.k.flat([[cx + x0, y - 0.006, z - 0.004], [cx + x1, y - 0.006, z - 0.004], [cx + x1, y - 0.008, z - 0.02], [cx + x0, y - 0.008, z - 0.02]], [0.0, -1.0, 0.0], bar);
        }
        for i in 1..if old { 8 } else { 4 } {
            let x = cx + x0 + (x1 - x0) * i as f32 / if old { 8.0 } else { 4.0 };
            self.k.slab([x - 0.004, y0, z - 0.03], [x + 0.004, y1, z - 0.012], self.trim, BACK | TOP | DOWN);
        }
        self.border(h, z, 0.010, 0.009, if old || shine { chrome } else { self.trim });
        // Значок без надписи.
        spin(&mut self.k, [cx, (y0 + y1) * 0.5, z - 0.004], 2, 1.0, &[[0.0, 0.034], [0.014, 0.033], [0.017, 0.028], [0.012, 0.026], [0.014, 0.0]], 16, false, chrome);
    }
    /// Задний фонарь: корпус со скосом, стоп-сигнал, поворотник и белое стекло заднего хода.
    fn stop(&mut self, x: f32, y: f32, half: f32, h: f32, z: f32, side: f32) {
        let trim = self.trim;
        self.k.soft([x - half - 0.008, y - h - 0.008, z - 0.012], [x + half + 0.008, y + h + 0.008, z + 0.02], 0.011, trim, FRONT);
        // Длинная сторона делится на три стекла.
        let along = half > h;
        let parts = [([0.0, 0.56], Ink::Whole(L::TailLight)), ([0.58, 0.80], Ink::Flat(MUSTARD)), ([0.82, 1.0], Ink::Flat(CREAM))];
        for (t, ink) in parts {
            let (lo, hi) = if along {
                // Красное стекло ближе к борту.
                let at = |t: f32| x + side * half * (1.0 - 2.0 * t);
                ([at(t[0]).min(at(t[1])), y - h], [at(t[0]).max(at(t[1])), y + h])
            } else {
                ([x - half, y + h * (1.0 - 2.0 * t[1])], [x + half, y + h * (1.0 - 2.0 * t[0])])
            };
            self.k.soft([lo[0], lo[1], z - 0.022], [hi[0], hi[1], z], 0.0, ink, FRONT);
        }
    }
    /// Номер в рамке.
    fn plate(&mut self, dir: f32, y: f32, z: f32, spot: Spot) {
        let (cx, dark) = (self.cx, Ink::Flat(BLACK));
        let (a, b) = (z, z + dir * 0.012);
        self.k.slab([cx - 0.262, y, a.min(b)], [cx + 0.262, y + 0.122, a.max(b)], dark, 0);
        self.front(dir, 0.25, [y + 0.006, y + 0.116], z + dir * 0.0145, spot);
        for x in [-0.18, 0.18] {
            self.round([cx + x, y + 0.061, z + dir * 0.0165], 0.006, 6, 2, dir, Ink::Flat(STEEL));
        }
    }
    /// Зеркало на ножке: гладкий корпус, стекло смотрит назад.
    fn mirror(&mut self, b: &Body, side: f32, tall: bool) {
        let (hx, hy, hz) = if tall { (0.085, 0.14, 0.045) } else { (0.095, 0.06, 0.05) };
        let z = b.door[1] - 0.02;
        let foot = [self.cx + side * (b.low[0] - 0.01), b.belt + 0.05, z];
        let c = [self.cx + side * (b.low[0] + 0.115), b.belt + if tall { 0.2 } else { 0.095 }, z];
        let sq = |v: f32| v.signum() * v.abs().sqrt();
        let rows: Vec<Vec<V3>> = (0..=6)
            .map(|i| {
                let (s, q) = ((i as f32 / 6.0 - 0.5) * PI).sin_cos();
                (0..=12)
                    .map(|j| {
                        let (a, d) = (j as f32 / 12.0 * TAU).sin_cos();
                        // Сзади корпус срезан плоско.
                        let deep = sq(q.max(0.0)) * sq(a) * hz;
                        [c[0] + sq(q.max(0.0)) * sq(d) * hx, c[1] + sq(s) * hy, c[2] + deep.max(-hz * 0.55)]
                    })
                    .collect()
            })
            .collect();
        self.k.skin(&rows, Out::From(c), self.trim);
        let back = c[2] - hz * 0.55 - 0.002;
        let ink = if self.burnt { self.trim } else { Ink::Tex(L::CarGlass) };
        self.k.sheet_back([c[0] - hx * 0.84, c[1] - hy * 0.8], [c[0] + hx * 0.84, c[1] + hy * 0.8], back, ink);
        for y in if tall { vec![-0.06, 0.08] } else { vec![-0.02] } {
            self.k.cone([foot[0], foot[1] + y + if tall { 0.1 } else { 0.0 }, z], [c[0] - side * hx * 0.6, c[1] + y, z], if tall { 0.012 } else { 0.026 }, if tall { 0.012 } else { 0.02 }, 7, self.trim);
        }
    }
}

/// Вырезы в передней стенке: решётка, левая и правая фара.
pub fn holes(b: &Body) -> [[f32; 4]; 3] {
    let nose = b.hull[b.hull.len() - 1];
    let y = ((nose[1] + nose[5]) * 0.5 + 0.06).min(nose[5] - 0.055);
    // Нижняя кромка не заходит за бампер.
    let low = (y - 0.065).max(nose[1] + 0.095);
    let x = nose[3] - 0.2;
    if b.old {
        let h = 0.1;
        return [[-(nose[3] - 0.36), y - 0.07, nose[3] - 0.36, y + 0.07], [-x - h, y - h + 0.005, -x + h, y + h + 0.005], [x - h, y - h + 0.005, x + h, y + h + 0.005]];
    }
    let (a, c, top) = (nose[3] - 0.36, nose[3] - 0.065, y + 0.05);
    [[-(nose[3] - 0.40), low, nose[3] - 0.40, top], [-c, low, -a, top], [a, low, c, top]]
}

/// Бамперы, фары, фонари, номера.
pub fn lights(s: &mut Shop, a: &Auto, b: &Body, seed: u32) {
    let (tail, nose, cx) = (b.hull[0], b.hull[b.hull.len() - 1], s.cx);
    let bar = if s.burnt { s.trim } else if b.old { Ink::Flat(CHROME) } else { Ink::Tex(L::Plastic) };
    let low = nose[1] - 0.06;
    let truck = a.model == Model::Truck;
    let (back, back_y) = if truck { (0.05, 0.5) } else { (tail[0], tail[1] - 0.06) };
    s.bumper(b, 1.0, low, bar);
    if truck {
        s.k.soft([cx - 1.3, back_y, back - 0.04], [cx + 1.3, back_y + 0.14, back + 0.08], 0.03, bar, 0);
    } else {
        s.bumper(b, -1.0, back_y, bar);
    }
    let z = nose[0] + EDGE * 0.7;
    let [mouth, right, left] = holes(b);
    if s.burnt {
        // Фары выгорели, остались дыры.
        for h in [mouth, right, left] {
            s.k.sheet([cx + h[0], h[1]], [cx + h[2], h[3]], z - 0.06, Ink::Flat(BLACK));
            for (p, q) in [([h[0], h[1]], [h[2], h[1]]), ([h[0], h[3]], [h[2], h[3]]), ([h[0], h[1]], [h[0], h[3]]), ([h[2], h[1]], [h[2], h[3]])] {
                let mid = [(h[0] + h[2] - p[0] - q[0]) * 0.5, (h[1] + h[3] - p[1] - q[1]) * 0.5, 0.0];
                s.k.flat([[cx + p[0], p[1], z], [cx + q[0], q[1], z], [cx + q[0], q[1], z - 0.06], [cx + p[0], p[1], z - 0.06]], mid, s.trim);
            }
        }
        return;
    }
    for (side, h) in [(-1.0f32, right), (1.0, left)] {
        // У разбитой машины одна фара выбита.
        let lit = !s.smashed || side > 0.0;
        if b.old {
            s.round_lamp(h, z, lit);
            // Поворотники под фарами, над бампером.
            let x = cx + side * (nose[3] - 0.13);
            s.k.soft([x - 0.05, low + 0.145, z - 0.01], [x + 0.05, low + 0.18, z + 0.014], 0.011, Ink::Flat(MUSTARD), BACK);
        } else {
            s.lamp(h, z, side, lit, if a.model == Model::Limo { Ink::Flat(CHROME) } else { s.trim });
        }
        let (x, y, half, h) = match a.model {
            Model::Truck => (1.1, 0.74, 0.14, 0.06),
            Model::Jeep => (tail[3] - 0.1, tail[5] - 0.18, 0.055, 0.14),
            Model::Van | Model::Ambulance | Model::Minibus => (tail[3] - 0.08, tail[5] - 0.18, 0.042, 0.14),
            Model::Hatch | Model::Wagon => (tail[3] - 0.1, tail[5] - 0.1, 0.055, 0.1),
            _ => (tail[3] - 0.19, (tail[1] + tail[5]) * 0.5 + 0.08, 0.14, 0.06),
        };
        let deep = if s.cut == Cut::Gate || truck { back } else { back - EDGE * 0.7 };
        s.stop(cx + side * x, y, half, h, deep, side);
    }
    s.grille(mouth, z, b.old, a.model == Model::Limo);
    let n = seed >> 4 & 15;
    let (x, y) = ((n % 4 * 4) as f32, (12 + n / 4) as f32);
    let plate = [x, y, x + 4.0, y + 1.0];
    s.plate(1.0, low + 0.008, nose[0] + 0.062 + if b.old { 0.010 } else { 0.0 }, plate);
    s.plate(-1.0, back_y + 0.008, back - if truck { 0.04 } else { 0.062 } - if b.old { 0.010 } else { 0.0 }, plate);
    if !truck {
        // Выхлопная труба: внутри темно.
        let c = [cx - tail[2] * 0.6, tail[1] - 0.045, back + 0.02];
        spin(&mut s.k, c, 2, -1.0, &[[-0.3, 0.021], [0.05, 0.021], [0.052, 0.018], [0.0, 0.017]], 10, false, Ink::Flat(IRON));
        s.round([c[0], c[1], back - 0.0], 0.018, 10, 2, -1.0, Ink::Flat(BLACK));
    }
}

/// Швы, ручки, молдинги, дворники, зеркала, рейлинги.
pub fn details(s: &mut Shop, a: &Auto, b: &Body) {
    let (cx, burnt, trim, r) = (s.cx, s.burnt, s.trim, *b.mid());
    let (black, chrome) = (Ink::Flat(BLACK), s.inside(Ink::Flat(CHROME)));
    let (arch, wide) = (s.skin().arch(), r[3]);
    let front_arch = b.axles[1] - arch;
    let rear_arch = if b.axles[0] > b.hull[0][0] { b.axles[0] + arch } else { b.hull[0][0] + 0.05 };
    let van = matches!(a.model, Model::Van | Model::Ambulance | Model::Minibus);
    let tall = van || a.model == Model::Truck;
    let sill = r[1] + 0.075;
    let [z0, z1] = [b.door[0], b.door[1].min(front_arch - 0.035)];
    let top = |s: &Shop, z: f32| s.skin().row(z)[5] + 0.035;
    for side in [-1.0f32, 1.0] {
        // Передняя дверь. Углы у порога скруглены.
        let (ya, yb) = (top(s, z0), top(s, z1));
        s.seam(side, &[[z0, ya], [z0, sill + 0.05], [z0 + 0.015, sill + 0.015], [z0 + 0.05, sill], [z1 - 0.05, sill], [z1 - 0.015, sill + 0.015], [z1, sill + 0.05], [z1, yb]], 0.008, black);
        // Задняя дверь: у фургонов сдвижная справа, у легковых её кромка обходит арку.
        let four = b.side.len() >= 2 && !tall;
        if four {
            let zr = (z0 - 0.76).max(b.low[1] + 0.12);
            let y = top(s, zr);
            let mut line = vec![[zr, y]];
            let dz = b.axles[0] - zr;
            if dz.abs() < arch {
                line.extend([0.0, 0.33, 0.66, 1.0].map(|t| {
                    let z = zr + (rear_arch + 0.03 - zr) * t;
                    let d = (z - b.axles[0]) / (arch + 0.035);
                    [z, b.wheel + (arch + 0.035) * (1.0 - d * d).max(0.0).sqrt()]
                }));
            } else if zr < rear_arch {
                line.push([zr, r[1] + 0.3]);
            }
            line.push([rear_arch.max(zr) + 0.035, sill + 0.02]);
            line.push([rear_arch.max(zr) + 0.06, sill]);
            line.push([z0, sill]);
            s.seam(side, &line, 0.008, black);
        } else if van && side < 0.0 {
            let zr = (z0 - 1.15).max(rear_arch + 0.05);
            let y = top(s, zr);
            s.seam(side, &[[zr, y], [zr, sill], [z0, sill]], 0.009, black);
            // Направляющая сдвижной двери.
            s.band(side, 0.005, [b.hull[1][0] + 0.2, zr], [r[5] - 0.17, r[5] - 0.145], black);
        }
        // Ручки: тёмная выемка и скоба.
        let y = (b.belt - 0.2).min(r[5] - 0.06);
        let mut knobs = vec![z0 + 0.08];
        if four {
            knobs.push((z0 - 0.62).max(b.low[1] + 0.2));
        }
        for z in knobs {
            let x = s.skin().out(z + 0.07, y);
            s.band(side, 0.003, [z, z + 0.15], [y - 0.022, y + 0.022], black);
            let (p, q) = (cx + side * (x + 0.012), cx + side * (x + 0.032));
            s.k.soft([p.min(q), y - 0.004, z + 0.008], [p.max(q), y + 0.018, z + 0.142], 0.011, if b.old || a.model == Model::Limo { chrome } else { trim }, 0);
            for z in [z + 0.012, z + 0.122] {
                let (p, q) = (cx + side * x, cx + side * (x + 0.02));
                s.k.slab([p.min(q), y - 0.002, z], [p.max(q), y + 0.016, z + 0.016], trim, if side > 0.0 { LEFT } else { RIGHT });
            }
        }
        // Замок и лючок бензобака.
        if side < 0.0 && !tall && a.model != Model::Pickup {
            let (z, y) = ((b.axles[0] - arch - 0.02).max(b.hull[1][0] + 0.12).min(b.axles[0]), r[5] - 0.075);
            let h = 0.055;
            s.seam(side, &[[z - h, y - h], [z + h, y - h], [z + h, y + h], [z - h, y + h], [z - h, y - h]], 0.005, black);
        }
        // Порог и молдинг.
        s.band(side, 0.004, [rear_arch + 0.012, front_arch - 0.012], [r[1] + 0.004, r[1] + 0.06], trim);
        if !matches!(a.model, Model::Police | Model::Ambulance | Model::Minibus | Model::Truck) {
            let y = (r[1] + r[5]) * 0.5 + 0.02;
            let (ink, h) = if b.old || a.model == Model::Limo { (chrome, 0.010) } else { (trim, 0.02) };
            for z in [[rear_arch + 0.035, z0 - 0.012], [z0 + 0.012, z1 - 0.012]] {
                s.band(side, 0.010, z, [y - h, y + h], ink);
                s.band(side, 0.001, z, [y + h, y + h + 0.006], black);
                for z in z {
                    let x = s.skin().out(z, y);
                    let (p, q) = (cx + side * x, cx + side * (x + 0.010));
                    s.k.slab([p.min(q), y - h, z - 0.003], [p.max(q), y + h, z + 0.003], ink, 0);
                }
                // Кромки сверху и снизу: полоса толстая.
                for (y, d) in [(y - h, -1.0), (y + h, 1.0)] {
                    let n = ((z[1] - z[0]) / 0.2).ceil() as usize;
                    for i in 0..n {
                        let [p, q] = [i, i + 1].map(|i| z[0] + (z[1] - z[0]) * i as f32 / n as f32);
                        let x = [s.skin().out(p, y), s.skin().out(q, y)];
                        s.k.flat([[cx + side * x[0], y, p], [cx + side * x[1], y, q], [cx + side * (x[1] + 0.010), y, q], [cx + side * (x[0] + 0.010), y, p]], [0.0, d, 0.0], ink);
                    }
                }
            }
        }
        if a.model == Model::Limo && !burnt {
            s.strip_flat(side, b.low[0] + 0.012, [b.low[1] + 0.35, b.low[2] - 0.35], [b.belt - 0.005, b.belt + 0.02], chrome);
        }
        s.mirror(b, side, tall);
        // Брызговики за задними колёсами.
        if b.axles[0] > b.hull[0][0] {
            let x = cx + side * (wide - 0.11);
            let z = b.axles[0] - arch + 0.012;
            s.k.slab([x - 0.09, 0.09, z], [x + 0.09, r[1] + 0.06, z + 0.012], trim, TOP);
        }
    }
    // Капот: щели по бокам и спереди, решётка у стекла.
    let (za, zb) = (b.low[2] + 0.10, b.hull[b.hull.len() - 1][0] - 0.03);
    if zb - za > 0.2 {
        let half = |s: &Shop, z: f32| s.skin().row(z)[4] - 0.085;
        let (p, q) = (half(s, za), half(s, zb));
        for side in [-1.0f32, 1.0] {
            s.crack([side * p, za], [side * q, zb], 0.007, black);
        }
        s.crack([-p, za], [p, za], 0.007, black);
        s.crack([-q, zb], [q, zb], 0.007, black);
        for i in 0..2 {
            let z = b.low[2] + 0.04 + i as f32 * 0.03;
            s.crack([-p, z], [p, z], 0.018, trim);
        }
    }
    // Крышка багажника у машин с выступом сзади: щели сверху и на задней стенке, замок.
    if s.cut == Cut::No && matches!(a.model, Model::Sedan | Model::Police | Model::Limo) {
        let [d0, d1] = b.deck();
        let half = |s: &Shop, z: f32| s.skin().row(z)[4] - 0.062;
        let (p, q) = (half(s, d0), half(s, d1));
        for side in [-1.0f32, 1.0] {
            s.crack([side * p, d0 - 0.05], [side * q, d1], 0.007, black);
        }
        s.crack([-q, d1], [q, d1], 0.007, black);
    }
    let zt = b.hull[0][0] - EDGE * 0.7 - 0.002;
    if s.cut == Cut::No && a.model != Model::Truck && !(a.model == Model::Pickup && s.up) {
        let t = b.hull[0];
        let line = |s: &mut Shop, a: [f32; 2], c: [f32; 2]| s.k.sheet_back([cx + a[0], a[1]], [cx + c[0], c[1]], zt, black);
        let hatch = matches!(a.model, Model::Hatch | Model::Wagon | Model::Jeep);
        let half = if hatch { b.gate()[0] + 0.006 } else if van { b.top[0] } else { t[4] - 0.062 };
        let y = t[1] + if hatch { 0.15 } else { 0.115 };
        if !(van && s.up) {
            line(s, [-half, y - 0.004], [half, y + 0.004]);
            for x in [-half, half] {
                line(s, [x - 0.004, y], [x + 0.004, t[5]]);
            }
        }
        if van && !s.up {
            // Две створки: щель посередине, петли и ручка.
            let up = |y: f32| b.low[1] + (b.top[1] - b.low[1]) * (y - b.belt) / (b.roof - b.belt);
            line(s, [-0.005, y], [0.005, t[6]]);
            let (lo, hi) = (b.belt, b.roof - 0.1);
            for x in [-half, 0.0, half] {
                let k = if x == 0.0 { 0.0 } else { x * (b.top[0] - 0.03) / half };
                s.k.flat([[cx + x - 0.004, lo, up(lo) - 0.003], [cx + x + 0.004, lo, up(lo) - 0.003], [cx + k + 0.004, hi, up(hi) - 0.003], [cx + k - 0.004, hi, up(hi) - 0.003]], [0.0, 0.0, -1.0], black);
            }
            for side in [-1.0f32, 1.0] {
                for y in [t[1] + 0.25, b.belt - 0.1] {
                    s.k.rod([cx + side * (half + 0.006), y, zt - 0.008], [cx + side * (half + 0.006), y + 0.09, zt - 0.008], 0.012, 6, s.paint);
                }
            }
            s.k.soft([cx + 0.04, b.belt - 0.2, zt - 0.03], [cx + 0.17, b.belt - 0.165, zt - 0.006], 0.011, trim, FRONT);
        } else if !van {
            // Замок под пальцы и ниша над номером.
            spin(&mut s.k, [cx, y + 0.07, zt], 2, -1.0, &[[0.0, 0.019], [0.007, 0.018], [0.009, 0.013], [0.004, 0.012], [0.004, 0.0]], 12, false, chrome);
        }
    }
    if a.model == Model::Jeep && !s.up {
        // Запаска на задней двери.
        let c = [cx + 0.1, 1.0, b.hull[0][0] - 0.02];
        let tire = if burnt { trim } else { Ink::Tex(L::Tire) };
        let rim = if burnt { trim } else { Ink::Tex(L::Tin) };
        spin(&mut s.k, c, 2, -1.0, &[[0.0, 0.20], [0.0, 0.31], [0.02, 0.33], [0.13, 0.33], [0.155, 0.315], [0.165, 0.27], [0.155, 0.215]], 28, true, tire);
        spin(&mut s.k, c, 2, -1.0, &[[0.155, 0.216], [0.15, 0.20], [0.12, 0.185], [0.115, 0.08], [0.13, 0.06], [0.135, 0.0]], 24, true, rim);
        let nut = s.inside(Ink::Flat(STEEL));
        for i in 0..5 {
            let (y, x) = (i as f32 / 5.0 * TAU).sin_cos();
            spin(&mut s.k, [c[0] + x * 0.115, c[1] + y * 0.115, c[2] - 0.112], 2, -1.0, &[[0.0, 0.011], [0.012, 0.011], [0.014, 0.0]], 6, false, nut);
        }
    }
    if matches!(a.model, Model::Wagon | Model::Jeep) {
        for side in [-1.0f32, 1.0] {
            let x = cx + side * (b.top[0] - 0.1);
            let (p, q, y) = (b.top[1] + 0.14, b.top[2] - 0.17, b.roof + 0.09);
            // Дуга рейлинга и две ножки.
            s.k.rod([x, y, p], [x, y, q], 0.013, 8, trim);
            for (z, d) in [(p, -1.0), (q, 1.0)] {
                s.k.cone([x, y, z], [x, b.roof + 0.02, z + d * 0.07], 0.013, 0.02, 8, trim);
            }
            let z = (p + q) * 0.5;
            s.k.rod([x, y, z], [x, b.roof + 0.03, z], 0.014, 7, trim);
        }
    }
    if !burnt && !s.smashed {
        // Дворники: поводок от петли и щётка вдоль стекла.
        let glass = |y: f32| b.low[2] + (b.top[2] - b.low[2]) * (y - b.belt) / (b.roof - b.belt) + 0.012;
        let half = b.low[0];
        for x in [-0.62 * half, 0.05 * half] {
            let at = |dx: f32, dy: f32, h: f32| [cx + x + dx, b.belt + dy, glass(b.belt + dy) + h];
            spin(&mut s.k, at(0.0, 0.02, 0.012), 1, 1.0, &[[0.0, 0.016], [0.012, 0.014], [0.015, 0.0]], 8, true, trim);
            s.k.rod(at(0.0, 0.03, 0.02), at(0.25 * half / 0.79, 0.08, 0.012), 0.006, 5, trim);
            s.k.rod(at(0.02, 0.055, 0.004), at(0.5 * half / 0.79, 0.105, 0.004), 0.006, 4, black);
        }
        // Антенна на крыле.
        if !tall && a.model != Model::Limo {
            let z = b.low[2] + 0.06;
            let r = s.skin().row(z);
            let p = [cx - r[4] + 0.03, r[6] - 0.02, z];
            s.k.cone(p, [p[0], p[1] + 0.03, p[2]], 0.012, 0.007, 7, trim);
            s.k.rod([p[0], p[1] + 0.03, p[2]], [p[0] - 0.02, p[1] + 0.62, p[2] - 0.2], 0.0022, 4, Ink::Flat(STEEL));
        }
    }
}

/// Кузов пикапа изнутри: борта часть кузова, задний борт откидывается.
pub fn tray(s: &mut Shop, b: &Body, trunk: Mark) {
    let (cx, ink, trim, down) = (s.cx, s.paint, s.trim, trunk != Mark::Shut);
    let (x, floor, z0, z1) = (0.775, 0.67, b.hull[0][0] + if down { 0.0 } else { 0.07 }, b.low[1] + 0.02);
    s.cheek([[x, floor, z0], [x, floor, z1], [x, 1.02, z1], [x, 1.02, z0]], ink);
    s.k.flat([[cx - x, floor, z0], [cx + x, floor, z0], [cx + x, floor, z1], [cx - x, floor, z1]], [0.0, 1.0, 0.0], trim);
    s.k.sheet_back([cx - x, floor], [cx + x, 1.04], z1 - 0.005, ink);
    for i in 0..9 {
        let x = cx - 0.68 + i as f32 * 0.17;
        s.k.slab([x - 0.03, floor, z0 + 0.02], [x + 0.03, floor + 0.014, z1 - 0.01], trim, DOWN | FRONT);
    }
    arch(s, b, x, floor, ink);
    if !down {
        s.k.sheet([cx - x, floor], [cx + x, 1.02], z0, ink);
        return;
    }
    s.k.soft([cx - 0.76, 0.58, -0.4], [cx + 0.76, 0.63, b.hull[0][0]], 0.012, ink, FRONT);
    s.k.slab([cx - 0.7, 0.63, -0.34], [cx + 0.7, 0.642, 0.02], trim, DOWN);
    for side in [-1.0f32, 1.0] {
        s.k.rod([cx + side * 0.76, 0.96, 0.12], [cx + side * 0.75, 0.64, -0.32], 0.008, 5, s.inside(Ink::Flat(STEEL)));
    }
    stuff(s, trunk, 0.55, floor + 0.015, [0.2, 1.8]);
}
