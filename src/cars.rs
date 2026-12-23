//! Легковая машина из гладких поверхностей: кузов по сечениям, салон со стойками, колёса, фары.
//! Занимает 2 на 4 блока от угла багажника, нос смотрит на +Z или +X.
use crate::blocks::{L, Patch};
use std::f32::consts::TAU;
use world::V3;

/// Точки сетки на ряд сечений; нормали усредняются по соседним граням, поэтому кузов круглится.
type Rows = Vec<Vec<V3>>;

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn unit(a: V3) -> V3 {
    let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt().max(1e-6);
    a.map(|v| v / l)
}

#[derive(Default)]
struct Shop {
    all: Vec<Patch>,
}
impl Shop {
    /// Плоский лист: углы против часовой стрелки с лица.
    fn flat(&mut self, at: [V3; 4], layer: L) {
        let n = unit(cross(sub(at[1], at[0]), sub(at[2], at[0])));
        self.all.push(Patch { at, normal: [n; 4], layer });
    }
    /// Натянуть поверхность на ряды точек. paint выбирает слой куска по номеру ряда и места в нём.
    fn skin(&mut self, rows: &Rows, paint: impl Fn(usize, usize) -> Option<L>) {
        let (n, m) = (rows.len(), rows[0].len());
        let mut normal = vec![vec![[0.0f32; 3]; m]; n];
        for i in 0..n - 1 {
            for j in 0..m - 1 {
                let k = cross(sub(rows[i][j + 1], rows[i][j]), sub(rows[i + 1][j], rows[i][j]));
                for (a, b) in [(i, j), (i, j + 1), (i + 1, j + 1), (i + 1, j)] {
                    (0..3).for_each(|x| normal[a][b][x] += k[x]);
                }
            }
        }
        for i in 0..n - 1 {
            for j in 0..m - 1 {
                if let Some(layer) = paint(i, j) {
                    let q = [(i, j), (i, j + 1), (i + 1, j + 1), (i + 1, j)];
                    self.all.push(Patch { at: q.map(|(a, b)| rows[a][b]), normal: q.map(|(a, b)| unit(normal[a][b])), layer });
                }
            }
        }
    }
    fn slab(&mut self, lo: V3, hi: V3, layer: L) {
        let p = |x: usize, y: usize, z: usize| [[lo[0], hi[0]][x], [lo[1], hi[1]][y], [lo[2], hi[2]][z]];
        for q in [
            [p(1, 0, 1), p(1, 0, 0), p(1, 1, 0), p(1, 1, 1)],
            [p(0, 0, 0), p(0, 0, 1), p(0, 1, 1), p(0, 1, 0)],
            [p(0, 1, 1), p(1, 1, 1), p(1, 1, 0), p(0, 1, 0)],
            [p(0, 0, 0), p(1, 0, 0), p(1, 0, 1), p(0, 0, 1)],
            [p(0, 0, 1), p(1, 0, 1), p(1, 1, 1), p(0, 1, 1)],
            [p(1, 0, 0), p(0, 0, 0), p(0, 1, 0), p(1, 1, 0)],
        ] {
            self.flat(q, layer);
        }
    }
    /// Диск или кольцо колеса: s — в какую сторону смотрит, r0 — внутренний радиус.
    fn ring(&mut self, x: f32, y: f32, z: f32, s: f32, r0: f32, r1: f32, layer: L) {
        const SIDES: usize = 14;
        for k in 0..SIDES {
            let at = |k: usize, r: f32| {
                let (a, b) = (k as f32 / SIDES as f32 * TAU).sin_cos();
                [x, (y + a * r).max(0.0), z - s * b * r]
            };
            self.flat([at(k, r0), at(k, r1), at(k + 1, r1), at(k + 1, r0)], layer);
        }
    }
    fn wheel(&mut self, x: f32, z: f32, s: f32, flat: bool) {
        const SIDES: usize = 14;
        let (r, y) = (0.29, if flat { 0.24 } else { 0.29 });
        let point = |k: usize, x: f32| {
            let (a, b) = (k as f32 / SIDES as f32 * TAU).sin_cos();
            ([x, (y + a * r).max(0.0), z - s * b * r], [0.0, a, -s * b])
        };
        // Тёмная арка чуть больше колеса.
        self.ring(x - s * 0.028, y + 0.02, z, s, 0.0, r + 0.075, L::Plastic);
        for k in 0..SIDES {
            let ((a, na), (b, nb)) = (point(k, x), point(k + 1, x));
            let ((c, _), (d, _)) = (point(k + 1, x - s * 0.16), point(k, x - s * 0.16));
            self.all.push(Patch { at: [a, d, c, b], normal: [na, na, nb, nb], layer: L::Tire });
        }
        self.ring(x, y, z, s, 0.185, r, L::Tire);
        self.ring(x - s * 0.012, y, z, s, 0.05, 0.185, L::Enamel);
        self.ring(x + s * 0.006, y, z, s, 0.0, 0.06, L::Metal);
    }
}

/// Сечения кузова от хвоста к носу: z, низ, полуширина внизу, у плеча и сверху, высота плеча и верха.
const HULL: [[f32; 7]; 12] = [
    [0.05, 0.36, 0.70, 0.74, 0.62, 0.62, 0.74],
    [0.12, 0.30, 0.80, 0.84, 0.72, 0.70, 0.84],
    [0.30, 0.27, 0.84, 0.88, 0.76, 0.74, 0.90],
    [0.72, 0.26, 0.86, 0.90, 0.78, 0.76, 0.92],
    [1.20, 0.25, 0.87, 0.91, 0.80, 0.77, 0.91],
    [1.90, 0.25, 0.87, 0.91, 0.80, 0.77, 0.90],
    [2.60, 0.25, 0.87, 0.91, 0.79, 0.77, 0.89],
    [2.95, 0.26, 0.86, 0.90, 0.78, 0.75, 0.88],
    [3.40, 0.27, 0.85, 0.89, 0.75, 0.72, 0.83],
    [3.72, 0.28, 0.83, 0.86, 0.71, 0.67, 0.77],
    [3.88, 0.31, 0.78, 0.81, 0.66, 0.61, 0.70],
    [3.95, 0.37, 0.70, 0.73, 0.58, 0.56, 0.63],
];

/// Машина с номером seed: краска, спущенные колёса, разбитые стёкла — свои у каждой.
pub fn car(seed: u32, along: bool) -> Vec<Patch> {
    let paint = [L::CarA, L::CarB, L::CarC, L::CarD][(seed & 3) as usize];
    let mut s = Shop::default();
    let rows: Rows = HULL
        .iter()
        .map(|&[z, low, wb, ws, wt, ys, yt]| {
            let half = [(wb - 0.06, low), (wb, low + 0.05), (ws, (low + ys) * 0.5 + 0.05), (ws - 0.015, ys), (wt + 0.03, yt - 0.025), (wt - 0.08, yt), (0.0, yt + 0.02)];
            let right = half.iter().map(|&(x, y)| [1.0 + x, y, z]);
            let left = half.iter().rev().skip(1).map(|&(x, y)| [1.0 - x, y, z]);
            right.chain(left).collect()
        })
        .collect();
    // Пороги внизу чёрные, остальное в краске.
    let edge = rows[0].len() - 2;
    s.skin(&rows, |_, j| Some(if j == 0 || j == edge { L::Plastic } else { paint }));
    for (row, front) in [(&rows[0], false), (&rows[HULL.len() - 1], true)] {
        let mid = [1.0, 0.5, row[0][2]];
        for j in 0..row.len() - 1 {
            let q = if front { [mid, row[j], row[j + 1], mid] } else { [mid, row[j + 1], row[j], mid] };
            let n = [0.0, 0.0, if front { 1.0 } else { -1.0 }];
            s.all.push(Patch { at: q, normal: [n; 4], layer: paint });
        }
    }
    // Салон: стёкла между стойками, крыша чуть выпуклая.
    let (belt, roof) = (0.885, 1.40);
    let low = [[0.24, belt, 0.62], [1.76, belt, 0.62], [1.76, belt, 2.98], [0.24, belt, 2.98]];
    let top = [[0.40, roof, 1.05], [1.60, roof, 1.05], [1.60, roof, 2.30], [0.40, roof, 2.30]];
    let mix = |a: V3, b: V3, t: f32| -> V3 { std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t) };
    for k in 0..4 {
        let (a, b, c, d) = (low[(k + 1) % 4], low[k], top[k], top[(k + 1) % 4]);
        let side = k == 1 || k == 3;
        // Место на листе: u вдоль низа, v снизу вверх.
        let at = |u: f32, v: f32| mix(mix(a, b, u), mix(d, c, u), v);
        let sheet = |u0: f32, u1: f32, v0: f32, v1: f32| [at(u0, v0), at(u1, v0), at(u1, v1), at(u0, v1)];
        let n = unit(cross(sub(b, a), sub(d, a)));
        let out = |q: [V3; 4], h: f32| q.map(|p| std::array::from_fn(|i| p[i] + n[i] * h));
        let broken = seed >> (4 + k) & 7 == 0;
        s.flat(sheet(0.0, 1.0, 0.0, 1.0), if broken { L::Tire } else { L::CarGlass });
        let w = if side { 0.045 } else { 0.05 };
        for q in [sheet(0.0, w, 0.0, 1.0), sheet(1.0 - w, 1.0, 0.0, 1.0), sheet(0.0, 1.0, 0.93, 1.0)] {
            s.flat(out(q, 0.012), paint);
        }
        s.flat(out(sheet(0.0, 1.0, 0.0, 0.05), 0.014), L::Plastic);
        if side {
            s.flat(out(sheet(0.50, 0.545, 0.0, 1.0), 0.013), paint);
        }
    }
    let crown: Rows = [0.0f32, 0.12, 0.5, 0.88, 1.0]
        .iter()
        .map(|&u| [0.0f32, 0.1, 0.5, 0.9, 1.0].iter().map(|&v| {
            let lift = 0.055 * (1.0 - (2.0 * u - 1.0).powi(4)) * (1.0 - (2.0 * v - 1.0).powi(4));
            [1.62 - 1.24 * v, roof - 0.004 + lift, 1.02 + 1.31 * u]
        }).collect())
        .collect();
    s.skin(&crown, |_, _| Some(paint));

    // Двери, ручки, зеркала.
    for side in [-1.0f32, 1.0] {
        let x = 1.0 + side * 0.905;
        let mut line = |z0: f32, z1: f32, y0: f32, y1: f32, out: f32, l: L| {
            let (a, b) = if side > 0.0 { (z1, z0) } else { (z0, z1) };
            let x = x + side * out;
            s.flat([[x, y0, a], [x, y0, b], [x, y1, b], [x, y1, a]], l);
        };
        for z in [0.98, 1.80, 2.66] {
            line(z, z + 0.012, 0.33, 0.78, 0.008, L::Plastic);
        }
        line(0.98, 2.67, 0.33, 0.345, 0.008, L::Plastic);
        for z in [1.12, 1.94] {
            line(z, z + 0.13, 0.69, 0.715, 0.014, L::Metal);
        }
        let m = 1.0 + side * 0.93;
        s.slab([m - 0.07, 0.9, 2.52], [m + 0.07, 1.0, 2.6], L::Plastic);
    }
    // Бамперы, решётка, фары, номера.
    s.slab([0.17, 0.30, 3.86], [1.83, 0.43, 4.0], L::Plastic);
    s.slab([0.17, 0.30, 0.0], [1.83, 0.43, 0.13], L::Plastic);
    s.slab([0.58, 0.47, 3.90], [1.42, 0.60, 3.965], L::Tire);
    for x in [0.27, 1.40] {
        s.slab([x, 0.48, 3.88], [x + 0.33, 0.62, 3.955], L::HeadLight);
        s.slab([x, 0.54, 0.03], [x + 0.33, 0.69, 0.10], L::TailLight);
    }
    s.slab([0.80, 0.33, 3.99], [1.20, 0.40, 4.005], L::Enamel);
    s.slab([0.80, 0.52, 0.02], [1.20, 0.61, 0.055], L::Enamel);
    // Дворники и антенна.
    s.slab([0.55, 0.9, 2.99], [1.05, 0.905, 3.0], L::Tire);
    for (k, (z, side)) in [(0.78, -1.0f32), (0.78, 1.0), (3.12, -1.0), (3.12, 1.0)].into_iter().enumerate() {
        s.wheel(1.0 + side * 0.93, z, side, seed >> (10 + k) & 3 == 0);
    }
    let mut all = s.all;
    if !along {
        // Поворот на четверть: длина уходит на X. Обход граней при обмене осей разворачивается.
        for p in &mut all {
            p.at.iter_mut().chain(&mut p.normal).for_each(|v| v.swap(0, 2));
            p.at.reverse();
            p.normal.reverse();
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Машина помещается в свои клетки, а лица граней смотрят туда же, куда нормали.
    #[test]
    fn car_fits_and_faces_out() {
        for seed in 0..40 {
            for along in [true, false] {
                let v = car(seed * 7919, along);
                assert!(v.len() < 900);
                for p in &v {
                    for q in p.at {
                        let (w, l) = if along { (q[0], q[2]) } else { (q[2], q[0]) };
                        assert!((-0.01..=2.01).contains(&w) && (-0.01..=4.01).contains(&l) && (0.0..1.6).contains(&q[1]), "{q:?}");
                    }
                    let n = cross(sub(p.at[1], p.at[0]), sub(p.at[2], p.at[0]));
                    let m = p.normal[0];
                    assert!(n[0] * m[0] + n[1] * m[1] + n[2] * m[2] >= -1e-4, "{:?}", p.at);
                }
            }
        }
    }
}
