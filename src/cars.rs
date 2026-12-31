//! Брошенные машины из гладких поверхностей: кузов по сечениям, салон со стойками, колёса, фары, надписи.
//! Чертёж: x поперёк, y от земли, z от кормы к носу, левый борт на +X. Какая машина где стоит, решает `citygen::autos`.
use crate::blocks::{L, hash};
use crate::decor::paint::{BLACK, BLUE, BROWN, CHROME, CREAM, DARK, GREY, IRON, MUSTARD, NAVY, OLIVE, RED, SAFE, STEEL, TEAL};
use crate::home::Mark;
use crate::kit::{BACK, DOWN, FRONT, Ink, Kit, LEFT, Out, Quad, RIGHT, TOP, cross, dot, sub, unit};
use citygen::{Auto, Model, State};
use std::f32::consts::TAU;
use world::V3;

mod rich;

/// Насколько подробно рисовать.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Lod {
    /// Только силуэт: за сотню метров.
    Far,
    /// Телефон и слабая видеокарта: без ручек и дворников, колёса грубее.
    Plain,
    Full,
    /// «Подробные» модели в десятке метров: гладкий кузов с арками, фары с отражателем, салон за стёклами.
    Rich,
}

/// Краски в порядке номеров из `citygen::autos`.
const PAINTS: [L; citygen::PAINTS as usize] = [L::CarA, L::CarB, L::CarC, L::CarD, L::CarE, L::CarF, L::CarG, L::CarH];

/// Место на листе надписей, в шестнадцатых долях: лево, верх, право, низ.
type Spot = [f32; 4];
const POLICE: Spot = [0.0, 0.0, 8.0, 2.0];
const AID: Spot = [8.0, 0.0, 16.0, 2.0];
const PHONE: Spot = [0.0, 2.0, 4.0, 4.0];
const CROSS: Spot = [4.0, 2.0, 6.0, 4.0];
const ROUTES: [Spot; 2] = [[6.0, 2.0, 16.0, 4.0], [6.0, 4.0, 16.0, 6.0]];
/// Продукты, мебель, стройматериалы, хлеб.
const GOODS: [Spot; 4] = [[0.0, 6.0, 8.0, 9.0], [8.0, 6.0, 16.0, 9.0], [0.0, 9.0, 8.0, 12.0], [8.0, 9.0, 16.0, 12.0]];

/// Кузов одной модели.
struct Body {
    /// Сечения от кормы к носу: z, низ, полуширина внизу, у плеча и сверху, высота плеча и верха.
    hull: &'static [[f32; 7]],
    belt: f32,
    roof: f32,
    /// Салон у пояса и под крышей: полуширина, корма, нос.
    low: [f32; 3],
    top: [f32; 3],
    /// Боковые стёкла: доли длины салона.
    side: &'static [[f32; 2]],
    /// Есть ли заднее стекло.
    rear: bool,
    axles: [f32; 2],
    wheel: f32,
    /// Передняя дверь: от и до по длине.
    door: [f32; 2],
    /// Круглые фары и хромированные бамперы.
    old: bool,
}

const SEDAN: Body = Body {
    hull: &[
        [0.06, 0.38, 0.72, 0.77, 0.70, 0.70, 0.80],
        [0.13, 0.32, 0.79, 0.83, 0.77, 0.77, 0.88],
        [0.90, 0.28, 0.82, 0.86, 0.80, 0.79, 0.90],
        [2.00, 0.28, 0.82, 0.86, 0.80, 0.79, 0.90],
        [2.95, 0.28, 0.82, 0.86, 0.80, 0.78, 0.89],
        [3.80, 0.30, 0.80, 0.84, 0.78, 0.75, 0.85],
        [3.91, 0.36, 0.75, 0.80, 0.74, 0.70, 0.79],
    ],
    belt: 0.88,
    roof: 1.43,
    low: [0.79, 0.72, 2.92],
    top: [0.70, 0.98, 2.42],
    side: &[[0.07, 0.49], [0.53, 0.94]],
    rear: true,
    axles: [0.76, 3.08],
    wheel: 0.29,
    door: [1.82, 2.68],
    old: true,
};
const HATCH: Body = Body {
    hull: &[
        [0.22, 0.38, 0.74, 0.78, 0.72, 0.72, 0.84],
        [0.32, 0.31, 0.80, 0.84, 0.78, 0.76, 0.91],
        [1.20, 0.27, 0.83, 0.88, 0.80, 0.78, 0.92],
        [2.00, 0.27, 0.83, 0.88, 0.80, 0.78, 0.92],
        [2.90, 0.28, 0.83, 0.87, 0.79, 0.76, 0.90],
        [3.50, 0.30, 0.80, 0.84, 0.72, 0.68, 0.78],
        [3.72, 0.33, 0.74, 0.78, 0.64, 0.58, 0.68],
        [3.80, 0.39, 0.66, 0.70, 0.56, 0.54, 0.61],
    ],
    belt: 0.90,
    roof: 1.45,
    low: [0.79, 0.30, 3.00],
    top: [0.63, 0.62, 2.22],
    side: &[[0.10, 0.44], [0.48, 0.90]],
    rear: true,
    axles: [0.78, 3.02],
    wheel: 0.29,
    door: [1.66, 2.68],
    old: false,
};
const WAGON: Body = Body {
    hull: &[
        [0.05, 0.38, 0.74, 0.79, 0.73, 0.72, 0.82],
        [0.12, 0.32, 0.80, 0.84, 0.78, 0.77, 0.89],
        [1.00, 0.28, 0.83, 0.87, 0.80, 0.79, 0.90],
        [2.00, 0.28, 0.83, 0.87, 0.80, 0.79, 0.90],
        [2.95, 0.28, 0.83, 0.87, 0.80, 0.78, 0.89],
        [3.70, 0.30, 0.81, 0.85, 0.76, 0.73, 0.82],
        [3.93, 0.37, 0.74, 0.79, 0.70, 0.64, 0.73],
    ],
    belt: 0.88,
    roof: 1.45,
    low: [0.79, 0.12, 2.98],
    top: [0.68, 0.26, 2.42],
    side: &[[0.05, 0.30], [0.34, 0.61], [0.65, 0.93]],
    rear: true,
    axles: [0.76, 3.10],
    wheel: 0.29,
    door: [1.92, 2.74],
    old: false,
};
// 3,14 — место задней оси в метрах, а не число π.
#[allow(clippy::approx_constant)]
const JEEP: Body = Body {
    hull: &[
        [0.16, 0.52, 0.78, 0.84, 0.80, 0.94, 1.05],
        [0.22, 0.45, 0.82, 0.89, 0.84, 0.98, 1.10],
        [1.30, 0.43, 0.84, 0.91, 0.85, 1.00, 1.12],
        [2.80, 0.43, 0.84, 0.91, 0.85, 1.00, 1.12],
        [3.70, 0.45, 0.82, 0.90, 0.82, 0.96, 1.07],
        [3.88, 0.50, 0.78, 0.85, 0.79, 0.90, 1.01],
    ],
    belt: 1.10,
    roof: 1.88,
    low: [0.84, 0.20, 2.78],
    top: [0.76, 0.26, 2.42],
    side: &[[0.05, 0.30], [0.34, 0.61], [0.65, 0.93]],
    rear: true,
    // Место заднего колеса в метрах, а не число пи.
    #[allow(clippy::approx_constant)]
    axles: [0.80, 3.14],
    wheel: 0.38,
    door: [1.84, 2.64],
    old: false,
};
const LIMO: Body = Body {
    hull: &[
        [0.05, 0.40, 0.70, 0.76, 0.62, 0.66, 0.80],
        [0.16, 0.30, 0.82, 0.88, 0.74, 0.76, 0.90],
        [0.50, 0.25, 0.86, 0.92, 0.78, 0.79, 0.94],
        [1.20, 0.23, 0.88, 0.94, 0.80, 0.80, 0.93],
        [2.40, 0.23, 0.88, 0.94, 0.80, 0.79, 0.91],
        [3.40, 0.23, 0.88, 0.94, 0.79, 0.77, 0.89],
        [4.20, 0.24, 0.87, 0.92, 0.74, 0.72, 0.83],
        [4.70, 0.27, 0.82, 0.86, 0.66, 0.64, 0.74],
        [4.88, 0.31, 0.72, 0.76, 0.56, 0.56, 0.65],
        [4.94, 0.38, 0.60, 0.64, 0.48, 0.52, 0.58],
    ],
    belt: 0.88,
    roof: 1.39,
    low: [0.79, 0.78, 3.62],
    top: [0.60, 1.42, 2.72],
    side: &[[0.13, 0.49], [0.52, 0.86]],
    rear: true,
    axles: [0.94, 3.92],
    wheel: 0.34,
    door: [2.16, 3.16],
    old: false,
};
const VAN: Body = Body {
    hull: &[
        [0.04, 0.42, 0.86, 0.91, 0.89, 0.95, 1.05],
        [0.10, 0.36, 0.89, 0.93, 0.91, 0.98, 1.09],
        [1.50, 0.34, 0.89, 0.94, 0.92, 0.99, 1.10],
        [3.20, 0.34, 0.89, 0.94, 0.92, 0.99, 1.10],
        [4.20, 0.34, 0.89, 0.93, 0.88, 0.97, 1.08],
        [4.72, 0.37, 0.86, 0.89, 0.80, 0.84, 0.95],
        [4.92, 0.44, 0.78, 0.82, 0.72, 0.72, 0.82],
    ],
    belt: 1.07,
    roof: 2.12,
    low: [0.91, 0.06, 4.38],
    top: [0.82, 0.10, 3.62],
    side: &[[0.76, 0.95]],
    rear: false,
    axles: [1.00, 4.00],
    wheel: 0.33,
    door: [3.24, 4.06],
    old: false,
};
const PICKUP: Body = Body {
    hull: &[
        [0.08, 0.44, 0.80, 0.86, 0.82, 0.56, 0.62],
        [0.90, 0.40, 0.84, 0.90, 0.86, 0.58, 0.64],
        [1.94, 0.40, 0.84, 0.90, 0.86, 0.58, 0.64],
        [1.96, 0.40, 0.84, 0.91, 0.84, 0.92, 1.03],
        [3.70, 0.40, 0.84, 0.91, 0.84, 0.92, 1.03],
        [4.60, 0.42, 0.82, 0.88, 0.80, 0.86, 0.96],
        [4.86, 0.48, 0.76, 0.81, 0.74, 0.78, 0.88],
    ],
    belt: 1.01,
    roof: 1.72,
    low: [0.83, 1.96, 3.86],
    top: [0.72, 2.06, 3.26],
    side: &[[0.06, 0.40], [0.45, 0.88]],
    rear: true,
    axles: [0.98, 4.06],
    wheel: 0.37,
    door: [2.78, 3.62],
    old: false,
};
/// Кабина. Будку и раму рисует `truck`.
const TRUCK: Body = Body {
    hull: &[
        [5.20, 0.52, 1.26, 1.32, 1.28, 1.20, 1.32],
        [5.30, 0.48, 1.30, 1.36, 1.31, 1.22, 1.35],
        [6.40, 0.48, 1.30, 1.36, 1.31, 1.22, 1.35],
        [6.84, 0.48, 1.28, 1.34, 1.28, 1.18, 1.31],
        [6.93, 0.55, 1.22, 1.28, 1.22, 1.10, 1.22],
    ],
    belt: 1.31,
    roof: 2.32,
    low: [1.30, 5.22, 6.86],
    top: [1.18, 5.28, 6.56],
    side: &[[0.30, 0.90]],
    rear: false,
    axles: [1.40, 6.02],
    wheel: 0.46,
    door: [5.72, 6.66],
    old: false,
};
const MINIBUS: Body = Body {
    hull: &[
        [0.04, 0.42, 0.86, 0.91, 0.89, 0.95, 1.05],
        [0.10, 0.36, 0.89, 0.93, 0.91, 0.98, 1.09],
        [2.00, 0.34, 0.89, 0.94, 0.92, 0.99, 1.10],
        [4.20, 0.34, 0.89, 0.94, 0.92, 0.99, 1.10],
        [5.10, 0.34, 0.89, 0.93, 0.88, 0.97, 1.08],
        [5.74, 0.38, 0.85, 0.88, 0.79, 0.83, 0.94],
        [5.93, 0.46, 0.76, 0.80, 0.70, 0.72, 0.81],
    ],
    belt: 1.07,
    roof: 2.22,
    low: [0.91, 0.06, 5.26],
    top: [0.80, 0.10, 4.50],
    side: &[[0.03, 0.18], [0.20, 0.36], [0.38, 0.54], [0.56, 0.72], [0.77, 0.94]],
    rear: true,
    axles: [1.20, 4.86],
    wheel: 0.33,
    door: [3.96, 4.90],
    old: false,
};

fn body(m: Model) -> &'static Body {
    match m {
        Model::Sedan | Model::Police => &SEDAN,
        Model::Hatch => &HATCH,
        Model::Wagon => &WAGON,
        Model::Jeep => &JEEP,
        Model::Limo => &LIMO,
        Model::Van | Model::Ambulance => &VAN,
        Model::Pickup => &PICKUP,
        Model::Truck => &TRUCK,
        Model::Minibus => &MINIBUS,
        Model::Bus => unreachable!("автобус рисует bus"),
    }
}
impl Body {
    /// Сечение посередине кузова.
    fn mid(&self) -> &[f32; 7] {
        &self.hull[self.hull.len() / 2]
    }
    /// Полуширина салона на высоте y.
    fn wall(&self, y: f32) -> f32 {
        self.low[0] + (self.top[0] - self.low[0]) * (y - self.belt) / (self.roof - self.belt)
    }
    /// Проём под крышкой седана по длине.
    fn deck(&self) -> [f32; 2] {
        [self.hull[0][0] + 0.08, self.low[1] - 0.02]
    }
    /// Полуширина и высота верха кузова в глубине z.
    fn lid(&self, z: f32) -> [f32; 2] {
        let i = self.hull.iter().rposition(|r| r[0] <= z).unwrap_or(0).min(self.hull.len() - 2);
        let (a, b) = (&self.hull[i], &self.hull[i + 1]);
        let t = (z - a[0]) / (b[0] - a[0]);
        [a[4] + (b[4] - a[4]) * t - 0.06, a[6] + (b[6] - a[6]) * t]
    }
    /// Проём пятой двери: полуширина между фонарями и порог.
    fn gate(&self) -> [f32; 2] {
        [(self.top[0] - 0.04).min(self.hull[0][3] - 0.18), self.hull[0][1] + 0.16]
    }
    /// Обвод кормы снизу вверх до крыши: вынос, высота, глубина.
    fn stern(&self) -> Vec<V3> {
        let [z, low, wb, ws, wt, ys, yt] = self.hull[0];
        vec![[wb - 0.06, low, z], [wb, low + 0.05, z], [ws, (low + ys) * 0.5 + 0.05, z], [ws - 0.015, ys, z], [wt + 0.03, yt - 0.03, z], [self.low[0], self.belt, self.low[1]], [self.top[0], self.roof, self.top[1]]]
    }
}
/// Большой кузов: свет из задних дверей доходит до дальней стенки.
pub fn roomy(m: Model) -> bool {
    matches!(m, Model::Van | Model::Ambulance | Model::Minibus | Model::Truck)
}

/// Чего не хватает у кузова с открытым багажником.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Cut {
    No,
    /// Крышки за задним стеклом.
    Deck,
    /// Пятой двери: виден весь салон.
    Gate,
}

/// Кусок грани кузова от lo до hi по длине. Углы 0 и 3, 1 и 2 лежат на общих рёбрах вдоль машины.
fn slice(q: &Quad, lo: f32, hi: f32) -> Quad {
    let mut o = *q;
    for i in 0..4 {
        let (a, b) = (q.at[i], q.at[3 - i]);
        let t = (if a[2] < b[2] { lo } else { hi } - a[2]) / (b[2] - a[2]);
        o.at[i] = std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t);
        o.uv[i] = std::array::from_fn(|k| q.uv[i][k] + (q.uv[3 - i][k] - q.uv[i][k]) * t);
    }
    o
}

struct Shop {
    k: Kit,
    lod: Lod,
    /// Середина по ширине.
    cx: f32,
    /// Кузов в краске.
    paint: Ink,
    /// Пластик и железки: у сгоревшей в саже.
    trim: Ink,
    glass: Ink,
    /// Стёкла прозрачные, за ними салон.
    see: bool,
    burnt: bool,
    smashed: bool,
    /// Багажник открыт.
    up: bool,
    cut: Cut,
    /// Обвод кузова у ближней ступени: по нему ложатся полосы и швы.
    skin: Option<rich::Skin>,
}
impl Shop {
    /// Надпись: углы от нижнего левого против часовой стрелки, как их видит читающий.
    fn print(&mut self, p: [V3; 4], out: V3, s: Spot) {
        self.k.flat(p, out, Ink::Whole(L::Livery));
        let q = self.k.quads.last_mut().expect("только что добавлен");
        // Чуть отступаем от края: издали соседние надписи не просвечивают.
        let at = |a: f32, b: f32, t: f32| (a + (b - a) * (0.02 + 0.96 * t)) / 16.0;
        q.uv = q.uv.map(|v| [at(s[0], s[2], v[0]), at(s[1], s[3], v[1])]);
    }
    /// Надпись на борту: side ±1, x — вынос от середины у нижнего и верхнего края.
    fn board(&mut self, side: f32, x: [f32; 2], z: [f32; 2], y: [f32; 2], s: Spot) {
        let (a, b) = if side > 0.0 { (z[1], z[0]) } else { (z[0], z[1]) };
        let [lo, hi] = x.map(|x| self.cx + side * x);
        self.print([[lo, y[0], a], [lo, y[0], b], [hi, y[1], b], [hi, y[1], a]], [side, 0.0, 0.0], s);
    }
    /// Надпись спереди (dir 1) или сзади (dir −1).
    fn front(&mut self, dir: f32, half: f32, y: [f32; 2], z: f32, s: Spot) {
        let (a, b) = (self.cx - dir * half, self.cx + dir * half);
        self.print([[a, y[0], z], [b, y[0], z], [b, y[1], z], [a, y[1], z]], [0.0, 0.0, dir], s);
    }
    /// Полоса на борту по длине кузова. Вблизи огибает его и не заходит на арки.
    fn strip(&mut self, side: f32, x: f32, z: [f32; 2], y: [f32; 2], ink: Ink) {
        match &self.skin {
            Some(k) if x > 0.0 => {
                let off = x - k.wide();
                self.band(side, off, z, y, ink);
            }
            _ => self.strip_flat(side, x, z, y, ink),
        }
    }
    fn strip_flat(&mut self, side: f32, x: f32, z: [f32; 2], y: [f32; 2], ink: Ink) {
        let x = self.cx + side * x;
        self.k.flat([[x, y[0], z[0]], [x, y[0], z[1]], [x, y[1], z[1]], [x, y[1], z[0]]], [side, 0.0, 0.0], ink);
    }
    /// Круг лицом вдоль оси axis в сторону dir.
    fn round(&mut self, c: V3, r: f32, n: usize, axis: usize, dir: f32, ink: Ink) {
        let at = |k: usize| {
            let (s, q) = ((k % n) as f32 / n as f32 * TAU).sin_cos();
            let mut p = c;
            p[2 - axis] += q * r;
            p[1] = (p[1] + s * r).max(0.0);
            p
        };
        let mut out = [0.0; 3];
        out[axis] = dir;
        (0..n).step_by(2).for_each(|k| self.k.flat([c, at(k), at(k + 1), at(k + 2)], out, ink));
    }

    /// Кузов ниже окон.
    fn hull(&mut self, b: &Body) {
        let far = self.lod == Lod::Far;
        let n = b.hull.len();
        // Издали хватает концов и середины; у пикапа важна ступень за кабиной.
        let keep = |i: usize| !far || n < 7 || matches!(i, 0 | 2 | 3 | 5) || i + 2 >= n;
        let rows: Vec<Vec<V3>> = b
            .hull
            .iter()
            .enumerate()
            .filter(|(i, _)| keep(*i))
            .map(|(_, &[z, low, wb, ws, wt, ys, yt])| {
                let belly = (low + ys) * 0.5 + 0.05;
                let half: Vec<(f32, f32)> = if far {
                    vec![(wb, low), (ws, belly), (wt, yt)]
                } else {
                    vec![(wb - 0.06, low), (wb, low + 0.05), (ws, belly), (ws - 0.015, ys), (wt + 0.03, yt - 0.03), (wt - 0.06, yt), (0.0, yt + 0.015)]
                };
                let left = half.iter().rev().skip(usize::from(!far)).map(|&(x, y)| [self.cx - x, y, z]);
                half.iter().map(|&(x, y)| [self.cx + x, y, z]).chain(left).collect()
            })
            .collect();
        let mid = [self.cx, 0.6, (b.hull[0][0] + b.hull[n - 1][0]) / 2.0];
        let from = self.k.quads.len();
        self.k.skin(&rows, Out::From(mid), self.paint);
        // Торцы: полосы от борта до борта.
        for (row, dir) in [(&rows[0], -1.0), (&rows[rows.len() - 1], 1.0)] {
            let m = row.len();
            for i in 0..(m - 1) / 2 {
                self.k.flat([row[i], row[i + 1], row[m - 2 - i], row[m - 1 - i]], [0.0, 0.0, dir], self.paint);
            }
        }
        self.carve(b, from);
        if self.see && self.cut != Cut::Gate {
            self.pit(b, from);
        }
        if !far {
            let r = b.mid();
            let from = b.hull[0][0].max(b.axles[0] + b.wheel + 0.1);
            for side in [-1.0, 1.0] {
                self.strip(side, r[2] + 0.022, [from, b.axles[1] - b.wheel - 0.1], [r[1] + 0.02, r[1] + 0.1], self.trim);
            }
        }
    }

    /// Вырезает из кузова проём багажника. from — первая грань кузова: их по двенадцать между сечениями, потом корма.
    fn carve(&mut self, b: &Body, from: usize) {
        let bands = b.hull.len() - 1;
        let mut gone = vec![];
        match self.cut {
            Cut::No => return,
            Cut::Deck => {
                let [z0, z1] = b.deck();
                for i in 0..bands {
                    let (a, c) = (b.hull[i][0], b.hull[i + 1][0]);
                    if c <= z0 || a >= z1 {
                        continue;
                    }
                    for k in [5, 6].map(|j| from + i * 12 + j) {
                        gone.push(k);
                        let q = self.k.quads[k];
                        self.k.quads.extend([(a, z0), (z1, c)].into_iter().filter(|(lo, hi)| hi > lo).map(|(lo, hi)| slice(&q, lo, hi)));
                    }
                }
            }
            Cut::Gate => {
                gone.extend(from + bands * 12..from + bands * 12 + 6);
                for i in (0..bands).filter(|&i| b.hull[i + 1][0] < b.low[2] + 0.05) {
                    gone.extend((4..8).map(|j| from + i * 12 + j));
                    // Подоконник между бортом и стеклом.
                    for side in [-1.0f32, 1.0] {
                        let out = |r: &[f32; 7]| [self.cx + side * (r[4] + 0.03), r[6] - 0.03, r[0]];
                        let sill = |r: &[f32; 7]| [self.cx + side * (b.low[0] - 0.005), b.belt + 0.003, r[0].clamp(b.low[1], b.low[2])];
                        let (r, q) = (&b.hull[i], &b.hull[i + 1]);
                        let p = [out(r), out(q), sill(q), sill(r)];
                        self.k.flat(p, [side * 0.5, 1.0, 0.0], self.paint);
                    }
                }
            }
        }
        let mut k = 0;
        self.k.quads.retain(|_| {
            k += 1;
            !gone.contains(&(k - 1))
        });
    }

    /// Верх кузова под салоном убирает: сквозь стёкла видно пол и сиденья, а не крышку. from — первая грань кузова.
    fn pit(&mut self, b: &Body, from: usize) {
        // Под нижним краем стенок крышка чуть заходит внутрь, иначе видна щель.
        let (z0, z1, half) = (b.low[1] + 0.03, b.low[2] - 0.03, b.low[0]);
        let cx = self.cx;
        let ends = |q: &Quad| (q.at.iter().map(|p| p[2]).fold(f32::MAX, f32::min), q.at.iter().map(|p| p[2]).fold(f32::MIN, f32::max));
        // Крышка — всё, что смотрит вверх и заходит за стенку салона.
        let lid = |q: &Quad| {
            let (lo, hi) = ends(q);
            q.at.iter().any(|p| p[0] - cx < half) && q.at.iter().any(|p| p[0] - cx > -half) && q.at.iter().all(|p| p[1] > b.belt - 0.3) && lo < z1 && hi > z0
        };
        let (mut k, mut cut) = (0, vec![]);
        self.k.quads.retain(|q| {
            k += 1;
            let hit = k > from && lid(q);
            if hit {
                cut.push(*q);
            }
            !hit
        });
        for q in cut {
            let (lo, hi) = ends(&q);
            self.k.quads.extend([(lo, z0), (z1, hi)].into_iter().filter(|(a, b)| b > a).map(|(a, b)| slice(&q, a, b)));
            // Подоконник от плеча до стенки.
            let q = slice(&q, lo.max(z0), hi.min(z1));
            for side in [-1.0f32, 1.0] {
                if q.at.iter().any(|p| (p[0] - cx) * side > half) {
                    let p = q.at.map(|p| if (p[0] - cx) * side < half { [cx + side * (half - 0.005), b.belt + 0.003, p[2]] } else { p });
                    self.k.flat(p, [side * 0.5, 1.0, 0.0], self.paint);
                }
            }
        }
    }

    /// Обивка и пластик внутри: у сгоревшей всё в саже.
    fn inside(&self, ink: Ink) -> Ink {
        if self.burnt { self.trim } else { ink }
    }
    /// Одинаковые куски на обеих стенках, лицом к середине машины. Точки — вынос, высота, глубина.
    fn cheek(&mut self, p: [V3; 4], ink: Ink) {
        for side in [-1.0f32, 1.0] {
            let cx = self.cx;
            self.k.flat(p.map(|p| [cx + side * p[0], p[1], p[2]]), [-side, 0.0, 0.0], ink);
        }
    }

    /// Салон: четыре стенки со стёклами и выпуклая крыша.
    fn cabin(&mut self, b: &Body) {
        let (l, t, cx) = (b.low, b.top, self.cx);
        let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
        // Точка стенки по доле длины и высоты, h — вынос наружу.
        let wall = |k: usize, u: f32, v: f32, h: f32| -> V3 {
            let (w, y) = (mix(l[0], t[0], v), mix(b.belt, b.roof, v));
            let (z0, z1) = (mix(l[1], t[1], v), mix(l[2], t[2], v));
            match k {
                0 => [cx + mix(-w, w, u), y, z0 - h],
                1 => [cx + mix(-w, w, u), y, z1 + h],
                2 => [cx - w - h, y, mix(z0, z1, u)],
                _ => [cx + w + h, y, mix(z0, z1, u)],
            }
        };
        let (paint, trim) = (self.paint, self.trim);
        // Салон виден насквозь: у стоек есть изнанка, стёкла прозрачные, выбитых нет вовсе. Сквозь пятую дверь на стёкла смотрят и изнутри.
        let gate = self.cut == Cut::Gate;
        let (see, near) = (gate || self.see, self.lod > Lod::Far);
        let (lining, empty, smashed) = (self.inside(Ink::Flat(GREY)), self.burnt, self.smashed);
        for k in usize::from(gate)..4 {
            let panes: &[[f32; 2]] = match k {
                0 if !b.rear => &[],
                0 | 1 => &[[0.06, 0.94]],
                _ => b.side,
            };
            let out = [[0.0, 0.3, -1.0], [0.0, 0.3, 1.0], [-1.0, 0.2, 0.0], [1.0, 0.2, 0.0]][k];
            // У разбитой машины вместо лобового стекла дыра.
            let glass = if k == 1 && self.smashed { Ink::Flat(BLACK) } else { self.glass };
            let mut sheet = |u: [f32; 2], v: [f32; 2], h: f32, ink: Ink| {
                let p = |h: f32| [wall(k, u[0], v[0], h), wall(k, u[1], v[0], h), wall(k, u[1], v[1], h), wall(k, u[0], v[1], h)];
                if !see {
                    return self.k.flat(p(h), out, ink);
                }
                let pane = ink == glass;
                if pane && (empty || k == 1 && smashed) {
                    return;
                }
                let (face, back) = if pane { (Ink::Whole(L::Glass), Ink::Whole(L::Glass)) } else { (ink, lining) };
                let from = self.k.quads.len();
                self.k.flat(p(h), out, face);
                if gate || near && !pane {
                    self.k.flat(p(h - 0.02), out.map(|v| -v), back);
                    self.k.quads[from + 1].gain = 0.95;
                }
                if pane {
                    clear(&mut self.k.quads[from..]);
                }
            };
            let (sill, head) = (0.06, 0.92);
            let mut u = 0.0;
            for q in panes {
                sheet([u, q[0]], [0.0, 1.0], 0.0, paint);
                sheet(*q, [0.0, sill], 0.0, trim);
                sheet(*q, [head, 1.0], 0.0, paint);
                sheet([q[0] - 0.01, q[1] + 0.01], [sill - 0.02, head + 0.02], -0.014, glass);
                u = q[1];
            }
            sheet([u, 1.0], [0.0, 1.0], 0.0, paint);
        }
        let steps: &[f32] = match self.lod {
            Lod::Far => &[0.0, 1.0],
            Lod::Plain => &[0.0, 0.2, 0.8, 1.0],
            _ => &[0.0, 0.12, 0.5, 0.88, 1.0],
        };
        let bulge = |t: f32| 1.0 - (2.0 * t - 1.0).powi(4);
        let row = |u: f32| steps.iter().map(|&v| [cx - t[0] + 2.0 * t[0] * v, b.roof - 0.002 + 0.05 * bulge(u) * bulge(v), mix(t[1], t[2], u)]).collect();
        let crown: Vec<Vec<V3>> = steps.iter().map(|&u| row(u)).collect();
        self.k.skin(&crown, Out::To([0.0, 1.0, 0.0]), paint);
    }

    /// Колесо: x — наружная сторона, side ±1. arch — стоит в арке кузова, иначе открыто под рамой.
    fn wheel(&mut self, x: f32, z: f32, side: f32, r: f32, (on, arch, alloy): (bool, bool, bool), rim: Ink) {
        let n = match self.lod {
            Lod::Far => 8,
            Lod::Plain => 10,
            _ => 14,
        };
        let black = Ink::Flat(BLACK);
        let tire = if self.burnt { self.trim } else { Ink::Tex(L::Tire) };
        if self.lod == Lod::Far {
            return match (on, arch) {
                (true, _) => self.round([x, r, z], r, n, 0, side, tire),
                (false, true) => self.round([x - side * 0.02, r, z], r, n, 0, side, black),
                _ => {}
            };
        }
        if arch {
            self.round([x - side * 0.025, r, z], r + 0.07, n, 0, side, black);
        }
        if on {
            // Изнанка колеса: её видно под машиной с другой стороны.
            self.round([x - side * 0.16, r, z], r, n, 0, -side, tire);
        }
        if !on {
            // Осталась ступица.
            return self.round([x - side * 0.015, r, z], r * 0.45, n, 0, side, Ink::Tex(L::Tin));
        }
        let point = |k: usize, x: f32| {
            let (s, c) = (k as f32 / n as f32 * TAU).sin_cos();
            ([x, (r + s * r).max(0.0), z + c * r], [0.0, s, c])
        };
        for k in 0..n {
            let ((a, na), (b, nb)) = (point(k, x), point(k + 1, x));
            let ((c, _), (d, _)) = (point(k + 1, x - side * 0.16), point(k, x - side * 0.16));
            self.k.put([a, b, c, d], [na, nb, nb, na], tire);
            let inner = |p: V3| [x, r + (p[1] - r) * 0.62, z + (p[2] - z) * 0.62];
            self.k.flat([inner(a), a, b, inner(b)], [side, 0.0, 0.0], tire);
        }
        if !self.see {
            self.round([x - side * 0.012, r, z], r * 0.63, n, 0, side, rim);
            return self.round([x + side * 0.004, r, z], r * 0.2, 6, 0, side, self.trim);
        }
        // Тот же диск, что у ближней ступени: литой со спицами или штампованный с колпаком.
        self.round([x - side * 0.012, r, z], r * 0.63, n, 0, side, if alloy { black } else { rim });
        let on = |turn: f32, l: f32, w: f32, d: f32| {
            let (s, c) = (turn * TAU).sin_cos();
            [x + side * d, r + r * (s * l + c * w), z + r * (c * l - s * w)]
        };
        for k in (0..n).filter(|_| alloy) {
            let (a, b) = (k as f32 / n as f32, (k + 1) as f32 / n as f32);
            self.k.flat([on(a, 0.55, 0.0, -0.008), on(b, 0.55, 0.0, -0.008), on(b, 0.65, 0.0, -0.004), on(a, 0.65, 0.0, -0.004)], [side, 0.0, 0.0], rim);
        }
        for k in (0..5).filter(|_| alloy) {
            let a = k as f32 / 5.0 + 0.25;
            self.k.flat([on(a, 0.1, -0.12, -0.006), on(a, 0.1, 0.12, -0.006), on(a, 0.57, 0.1, -0.006), on(a, 0.57, -0.1, -0.006)], [side, 0.0, 0.0], rim);
        }
        self.round([x + side * 0.004, r, z], r * if alloy { 0.18 } else { 0.25 }, 6, 0, side, if alloy { rim } else { self.inside(Ink::Flat(CHROME)) });
    }

    /// Распахнутая створка: петля и край сверху (x, z), низ и верх, сторона краски, верх стекла.
    fn leaf(&mut self, hinge: [f32; 2], edge: [f32; 2], y: [f32; 2], out: V3, window: Option<f32>) {
        let p = |a: [f32; 2], y: f32, h: f32| [a[0] + out[0] * h, y, a[1] + out[2] * h];
        let mut face = |y: [f32; 2], outer: Ink, inner: Ink| {
            for (h, dir, ink) in [(0.025, out, outer), (-0.025, out.map(|v| -v), inner)] {
                self.k.flat([p(hinge, y[0], h), p(edge, y[0], h), p(edge, y[1], h), p(hinge, y[1], h)], dir, ink);
            }
        };
        face(y, self.paint, self.paint);
        if let Some(top) = window {
            // За открытой дверью улица, а не салон: вблизи стекло прозрачное.
            let see = (self.lod > Lod::Far || self.see) && !self.burnt;
            let glass = if see { Ink::Whole(L::Glass) } else { self.glass };
            face([y[1], top], glass, glass);
            if see {
                let n = self.k.quads.len();
                clear(&mut self.k.quads[n - 2..]);
            }
        }
        if self.lod > Lod::Far {
            // Обшивка изнутри. На высокой створке рёбра и штанга замка, на двери водителя карман и подлокотник.
            let at = |t: f32, y: f32, h: f32| p([hinge[0] + (edge[0] - hinge[0]) * t, hinge[1] + (edge[1] - hinge[1]) * t], y, h);
            let (lining, dark, steel) = (self.inside(Ink::Flat(GREY)), self.trim, self.inside(Ink::Flat(STEEL)));
            let mut bar = |t: [f32; 2], y: [f32; 2], h: f32, ink: Ink| {
                self.k.flat([at(t[0], y[0], h), at(t[1], y[0], h), at(t[1], y[1], h), at(t[0], y[1], h)], out.map(|v| -v), ink);
                for (y, dir) in [(y[0], -1.0), (y[1], 1.0)] {
                    self.k.flat([at(t[0], y, h), at(t[1], y, h), at(t[1], y, -0.025), at(t[0], y, -0.025)], [0.0, dir, 0.0], ink);
                }
            };
            let tall = y[1] - y[0];
            bar([0.07, 0.93], [y[0] + 0.06, y[1] - 0.06], -0.034, lining);
            if tall > 1.0 {
                for k in 1..4 {
                    let y = y[0] + tall * k as f32 / 4.0;
                    bar([0.1, 0.9], [y - 0.025, y + 0.025], -0.052, steel);
                }
                bar([0.82, 0.85], [y[0] + 0.02, y[1] - 0.02], -0.07, steel);
                bar([0.74, 0.88], [y[0] + tall * 0.42, y[0] + tall * 0.46], -0.085, dark);
            } else {
                bar([0.15, 0.8], [y[0] + 0.08, y[0] + 0.17], -0.06, dark);
                bar([0.2, 0.75], [y[1] - 0.18, y[1] - 0.13], -0.075, dark);
            }
        }
        // Рёбра полотна и рамы стекла: иначе сбоку видна щель.
        let end = [edge[0] - hinge[0], 0.0, edge[1] - hinge[1]];
        let parts = [Some((y[0], y[1], self.paint)), window.map(|top| (y[1], top, self.trim))];
        for (i, (lo, hi, ink)) in parts.into_iter().flatten().enumerate() {
            for (at, dir) in [(edge, end), (hinge, end.map(|v| -v))] {
                self.k.flat([p(at, lo, 0.025), p(at, lo, -0.025), p(at, hi, -0.025), p(at, hi, 0.025)], dir, ink);
            }
            for (y, dir) in [(lo, -1.0), (hi, 1.0)].into_iter().skip(i) {
                self.k.flat([p(hinge, y, 0.025), p(edge, y, 0.025), p(edge, y, -0.025), p(hinge, y, -0.025)], [0.0, dir, 0.0], ink);
            }
        }
    }
}

/// Прозрачное стекло: середина рисунка, по краю слоя нарисована рама.
fn clear(all: &mut [Quad]) {
    all.iter_mut().for_each(|q| q.uv = q.uv.map(|v| v.map(|t| 0.2 + 0.6 * t)));
}

/// Все куски машины в клетках от угла `Auto::at`. trunk — что видно по багажнику: обыскать можно и сгоревшую, поэтому это не из `Auto::state`.
/// see — стёкла прозрачные на любом расстоянии, как у ступени `Rich`, иначе она сменялась бы тёмными окнами на глазах.
pub fn car(a: &Auto, trunk: Mark, lod: Lod, see: bool) -> Vec<Quad> {
    let up = trunk != Mark::Shut;
    if a.model == Model::Bus {
        return bus(a, lod, see);
    }
    let (fancy, own) = (lod == Lod::Rich, rich::body(a.model));
    let b = if fancy { &own } else { body(a.model) };
    let seed = hash(a.at);
    let (w, long) = (a.model.wide() as f32, a.model.long() as f32);
    let burnt = a.state == State::Burnt;
    let soot = Ink::Tex(L::CarSoot);
    let or = |ink: Ink| if burnt { soot } else { ink };
    let mut s = Shop {
        k: Kit::default(),
        lod,
        cx: w / 2.0,
        paint: or(Ink::Tex(PAINTS[a.paint as usize % PAINTS.len()])),
        trim: or(Ink::Tex(L::Plastic)),
        glass: if burnt { Ink::Flat(BLACK) } else { Ink::Tex(L::CarGlass) },
        see,
        burnt,
        smashed: a.state == State::Smashed,
        up,
        cut: match a.model {
            _ if !up || lod == Lod::Far => Cut::No,
            Model::Sedan | Model::Police | Model::Limo => Cut::Deck,
            Model::Hatch | Model::Wagon | Model::Jeep => Cut::Gate,
            _ => Cut::No,
        },
        skin: fancy.then(|| rich::Skin::new(b)),
    };
    let (cx, near) = (s.cx, lod > Lod::Far);
    let (tail, nose, mid) = (b.hull[0], b.hull[b.hull.len() - 1], *b.mid());
    let wide = mid[3];
    if fancy {
        // У сгоревшей фары выбиты, но дыры на месте.
        let tray = [[-0.755, 0.62, 0.755, 9.0]];
        s.shell(b, [&rich::holes(b), if a.model == Model::Pickup && up { &tray } else { &[] }]);
        s.house(b);
    } else {
        s.hull(b);
        s.cabin(b);
    }
    if (fancy || see) && s.cut != Cut::Gate {
        s.cockpit(b, matches!(a.model, Model::Van | Model::Ambulance | Model::Minibus | Model::Truck));
    }
    let hollow = up && near && matches!(a.model, Model::Van | Model::Ambulance | Model::Minibus);
    if hollow {
        // Задней стенки и перекрытия под окнами нет: сквозь открытые двери виден кузов.
        let (end, over) = (b.hull[2][0] + 0.01, tail[6].min(mid[6]) - 0.05);
        s.k.quads.retain(|q| {
            let all = |f: &dyn Fn(&V3) -> bool| q.at.iter().all(f);
            !(all(&|p| p[2] < 0.13 && p[2] > tail[0] - 0.01) && q.normal.iter().all(|n| n[2] < -0.85) || all(&|p| p[2] < end && p[1] > over && p[1] < mid[6] + 0.02))
        });
    }
    match a.model {
        Model::Truck => truck(&mut s, a, seed),
        Model::Pickup if fancy => rich::tray(&mut s, b, trunk),
        Model::Pickup => bed(&mut s, b, trunk),
        _ => {}
    }

    // Колёса сняли: машина стоит на кирпичах или лежит на днище.
    let off = a.state == State::Stripped;
    let bricks = off && seed & 1 == 0;
    // Колёса при ударе не мнутся.
    let mut rigid = vec![];
    let rim = or(match a.model {
        Model::Limo => Ink::Flat(CHROME),
        _ if b.old => Ink::Tex(L::Enamel),
        _ => Ink::Tex(L::Tin),
    });
    let alloy = matches!(a.model, Model::Limo | Model::Hatch | Model::Jeep);
    for side in [-1.0f32, 1.0] {
        for z in b.axles {
            if fancy {
                // Под рамой грузовика колесо стоит снаружи, в арке — вровень с бортом.
                let x = cx + side * if z > tail[0] { wide - 0.014 } else { wide + 0.045 };
                let from = s.k.quads.len();
                s.tyre(x, z, side, b.wheel, !off, alloy, rim);
                rigid.push(from..s.k.quads.len());
            } else {
                s.wheel(cx + side * (wide + 0.045), z, side, b.wheel, (!off, z > tail[0], alloy), rim);
            }
            if bricks && near {
                // Под рамой грузовика верх кладки открыт.
                let x = cx + side * (wide - 0.3);
                s.k.slab([x - 0.12, 0.0, z - 0.2], [x + 0.12, mid[1] + 0.05, z + 0.2], Ink::Tex(L::Brick), if a.model == Model::Truck { DOWN } else { DOWN | TOP });
            }
        }
    }

    // Бамперы, фары, номера.
    let bar = or(if b.old { Ink::Flat(CHROME) } else { Ink::Tex(L::Plastic) });
    let low = nose[1] - 0.06;
    let truck = a.model == Model::Truck;
    let (back, back_half, back_y) = if truck { (0.05, 1.3, 0.5) } else { (tail[0], tail[3] + 0.03, tail[1] - 0.06) };
    if near && !fancy {
        s.k.soft([cx - nose[3] - 0.03, low, nose[0] - 0.08], [cx + nose[3] + 0.03, low + 0.14, nose[0] + 0.05], 0.02, bar, 0);
        s.k.soft([cx - back_half, back_y, back - 0.04], [cx + back_half, back_y + 0.14, back + 0.08], 0.02, bar, 0);
    }
    if fancy {
        rich::lights(&mut s, a, b, seed);
    } else if !burnt {
        let y = (nose[1] + nose[5]) * 0.5 + 0.06;
        for side in [-1.0f32, 1.0] {
            // У разбитой машины одна фара выбита.
            let lit = !s.smashed || side > 0.0;
            let x = cx + side * (nose[3] - 0.2);
            let lamp = |ink: Ink| if lit { ink } else { Ink::Flat(BLACK) };
            if b.old && near {
                s.round([x, y, nose[0] + 0.012], 0.105, 10, 2, 1.0, Ink::Flat(CHROME));
                s.round([x, y, nose[0] + 0.02], 0.085, 10, 2, 1.0, lamp(Ink::Flat(CREAM)));
            } else {
                s.k.sheet([x - 0.15, y - 0.06], [x + 0.15, y + 0.07], nose[0] + 0.012, lamp(Ink::Whole(L::HeadLight)));
            }
            // У высоких машин задние фонари стоят столбиком по углам.
            let (x, y, half, h) = match a.model {
                Model::Truck => (1.1, 0.74, 0.14, 0.06),
                Model::Jeep => (tail[3] - 0.1, tail[5] - 0.18, 0.06, 0.14),
                Model::Van | Model::Ambulance | Model::Minibus => (tail[3] - 0.055, tail[5] - 0.18, 0.05, 0.14),
                // Между ними проём пятой двери.
                Model::Hatch | Model::Wagon => (tail[3] - 0.1, tail[5] - 0.1, 0.07, 0.1),
                _ => (tail[3] - 0.17, (tail[1] + tail[5]) * 0.5 + 0.08, 0.14, 0.07),
            };
            s.k.sheet_back([cx + side * x - half, y - h], [cx + side * x + half, y + h], back - 0.012, Ink::Whole(L::TailLight));
        }
        if near {
            // Решётка между фарами.
            let half = nose[3] - 0.38;
            s.k.sheet([cx - half, y - 0.07], [cx + half, y + 0.07], nose[0] + 0.01, Ink::Tex(L::Tire));
            if a.model == Model::Limo {
                for i in 0..4 {
                    let y = y - 0.055 + i as f32 * 0.034;
                    s.k.sheet([cx - half, y], [cx + half, y + 0.012], nose[0] + 0.018, Ink::Flat(CHROME));
                }
            }
            let n = seed >> 4 & 15;
            let (x, y) = ((n % 4 * 4) as f32, (12 + n / 4) as f32);
            let plate = [x, y, x + 4.0, y + 1.0];
            s.front(1.0, 0.24, [low + 0.015, low + 0.125], nose[0] + 0.064, plate);
            s.front(-1.0, 0.24, [back_y + 0.015, back_y + 0.125], back - 0.054, plate);
        }
    }
    if fancy {
        rich::details(&mut s, a, b);
    } else if near {
        details(&mut s, a, b);
    }
    if !burnt {
        livery(&mut s, a, b, seed);
    }
    open(&mut s, a, b, trunk);

    let mut all = s.k.quads;
    if a.state == State::Smashed {
        let mut k = 0;
        let (mut parts, still): (Vec<Quad>, Vec<Quad>) = all.into_iter().partition(|_| {
            k += 1;
            !rigid.iter().any(|r| r.contains(&(k - 1)))
        });
        crumple(&mut parts, long, w / 2.0, seed, fancy);
        parts.extend(still);
        all = parts;
    }
    // Без колёс и на сгоревших шинах кузов ниже.
    let sink = match a.state {
        State::Stripped if !bricks => mid[1] - 0.06,
        State::Burnt => b.wheel * 0.3,
        _ => 0.0,
    };
    settle(&mut all, a, sink);
    all
}

/// Из чертежа в клетки мира: просадка, наклон у обочины и четверть поворота.
fn settle(all: &mut [Quad], a: &Auto, sink: f32) {
    let (w, long) = (a.model.wide() as f32, a.model.long() as f32);
    let (sin, cos) = (a.yaw as f32 * 4.0 / long).to_radians().sin_cos();
    for q in all {
        let turn = |x: f32, z: f32| (x * cos + z * sin, z * cos - x * sin);
        // Поворот вокруг вертикали: обход углов не меняется.
        let place = |x: f32, y: f32, z: f32, w: f32, l: f32| match (a.along, a.flip) {
            (true, false) => [x, y, z],
            (true, true) => [w - x, y, l - z],
            (false, false) => [z, y, w - x],
            (false, true) => [l - z, y, x],
        };
        q.at = q.at.map(|p| {
            let (x, z) = turn(p[0] - w / 2.0, p[2] - long / 2.0);
            place(x + w / 2.0, (p[1] - sink).max(0.0), z + long / 2.0, w, long)
        });
        q.normal = q.normal.map(|n| {
            let (x, z) = turn(n[0], n[2]);
            place(x, n[1], z, 0.0, 0.0)
        });
    }
}

/// Автобус 4 на 11: пустой салон за стёклами, справа две открытые двери. Стенки стоят по краю своих клеток.
fn bus(a: &Auto, lod: Lod, see: bool) -> Vec<Quad> {
    const CX: f32 = 2.0;
    const LONG: f32 = 11.0;
    /// Стенка: изнутри и снаружи, от середины. Верх юбки, низ и верх окон, начало скругления крыши.
    const IN: f32 = 1.86;
    const OUT: f32 = 1.94;
    const SKIRT: f32 = 0.24;
    const BELT: f32 = 1.05;
    const HEAD: f32 = 1.95;
    const EAVE: f32 = 2.56;
    let (near, seed) = (lod > Lod::Far || see, hash(a.at));
    let (paint, dark, light) = (Ink::Tex(PAINTS[a.paint as usize % PAINTS.len()]), Ink::Tex(L::Plastic), Ink::Flat(CREAM));
    let mut s = Shop { k: Kit::default(), lod, cx: CX, paint, trim: dark, glass: Ink::Tex(L::CarGlass), see, burnt: false, smashed: false, up: false, cut: Cut::No, skin: None };
    let (z0, z1) = (0.06, LONG - 0.06);
    let doors = citygen::BUS_DOORS.map(|l| l as f32);

    // Крыша: пояс над окнами и скругление, одним куском от борта до борта.
    let half = [(OUT, HEAD), (OUT, EAVE), (OUT - 0.10, EAVE + 0.20), (OUT - 0.32, EAVE + 0.33), (0.0, EAVE + 0.38)];
    let row = |z: f32| -> Vec<V3> { half.iter().map(|&(x, y)| [CX + x, y, z]).chain(half.iter().rev().skip(1).map(|&(x, y)| [CX - x, y, z])).collect() };
    let rows = [row(z0), row(z1)];
    let m = rows[0].len();
    for i in 0..m - 1 {
        let out = [rows[0][i][0] + rows[0][i + 1][0] - 2.0 * CX, (rows[0][i][1] - EAVE).max(0.0) * 4.0, 0.0];
        s.k.flat([rows[0][i], rows[1][i], rows[1][i + 1], rows[0][i + 1]], out, paint);
    }
    for (row, dir) in [(&rows[0], -1.0), (&rows[1], 1.0)] {
        for i in 0..(m - 1) / 2 {
            s.k.flat([row[i], row[i + 1], row[m - 2 - i], row[m - 1 - i]], [0.0, 0.0, dir], paint);
        }
    }
    s.k.flat([[CX - OUT, HEAD, z0], [CX + OUT, HEAD, z0], [CX + OUT, HEAD, z1], [CX - OUT, HEAD, z1]], [0.0, -1.0, 0.0], light);

    // Борта: справа проёмы дверей. Стойки между окнами стоят на краях клеток.
    for side in [-1.0f32, 1.0] {
        let x = |a: f32, b: f32| if side > 0.0 { (CX + a, CX + b) } else { (CX - b, CX - a) };
        let parts: Vec<[f32; 2]> = if side < 0.0 { vec![[z0, doors[0]], [doors[0] + 1.0, doors[1]], [doors[1] + 1.0, z1]] } else { vec![[z0, z1]] };
        let (lo, hi) = x(IN, OUT);
        for [a, b] in parts {
            s.k.slab([lo, 0.0, a], [hi, SKIRT, b], dark, DOWN | TOP);
            s.k.slab([lo, SKIRT, a], [hi, BELT, b], paint, DOWN);
            if !near {
                let x = CX + side * OUT;
                s.k.flat([[x, BELT, a], [x, BELT, b], [x, HEAD, b], [x, HEAD, a]], [side, 0.0, 0.0], s.glass);
                continue;
            }
            // Окна по клетке, у торцов стойки толще.
            let mut from = a;
            while from < b - 0.01 {
                let to = (from + 1.0).floor().min(b);
                let (l, r) = (if from == z0 { 0.2 } else if from == a { 0.07 } else { 0.04 }, if to == z1 { 0.2 } else if to == b { 0.07 } else { 0.04 });
                s.k.slab([lo, BELT, from], [hi, HEAD, from + l], paint, TOP | DOWN);
                s.k.slab([lo, BELT, to - r], [hi, HEAD, to], paint, TOP | DOWN);
                for (x, dir) in [(OUT - 0.03, side), (IN + 0.03, -side)] {
                    let x = CX + side * x;
                    s.k.flat([[x, BELT, from + l], [x, BELT, to - r], [x, HEAD, to - r], [x, HEAD, from + l]], [dir, 0.0, 0.0], Ink::Tex(L::Glass));
                }
                from = to;
            }
            // Светлая полоса под окнами.
            s.strip(side, OUT + 0.004, [a, b], [BELT - 0.2, BELT - 0.08], light);
        }
        if side < 0.0 && near {
            for z in doors {
                // Створки гармошкой прижаты к краям проёма.
                for (z, d) in [(z + 0.03, 0.05), (z + 0.92, 0.05)] {
                    s.k.slab([CX - OUT, 0.06, z], [CX - 1.44, 0.95, z + d], dark, 0);
                    for (x0, x1) in [(CX - OUT, CX - 1.88), (CX - 1.50, CX - 1.44)] {
                        s.k.slab([x0, 0.95, z], [x1, HEAD - 0.06, z + d], dark, DOWN);
                    }
                    s.k.slab([CX - OUT, HEAD - 0.06, z], [CX - 1.44, HEAD, z + d], dark, 0);
                }
            }
        }
        // Колёса между дверью и кормой, внутри — кожух.
        for z in [1.75, 6.75] {
            if lod == Lod::Rich {
                // Тёмный зазор кольцом вокруг шины и отбортовка в краске.
                let c = [CX + side * (OUT + 0.004), 0.47, z];
                rich::spin(&mut s.k, c, 0, side, &[[0.0, 0.55], [0.0, 0.44]], 32, false, Ink::Flat(BLACK));
                rich::spin(&mut s.k, c, 0, side, &[[0.0, 0.585], [0.016, 0.575], [0.018, 0.55], [0.0, 0.545]], 32, true, paint);
                s.tyre(CX + side * (OUT + 0.05), z, side, 0.47, true, false, Ink::Tex(L::Tin));
            } else {
                s.wheel(CX + side * (OUT + 0.05), z, side, 0.47, (true, true, false), Ink::Tex(L::Tin));
            }
            if near {
                let (lo, hi) = x(1.52, IN);
                s.k.slab([lo, 0.0, z - 0.6], [hi, 0.98, z + 0.6], dark, DOWN | if side > 0.0 { RIGHT } else { LEFT });
            }
        }
    }

    // Торцы: лобовое стекло из двух половин, сзади окно уже.
    for (dir, z, edge) in [(1.0f32, z1, 0.14f32), (-1.0, z0, 0.5)] {
        let (lo, hi) = if dir > 0.0 { (z - 0.08, z) } else { (z, z + 0.08) };
        let skip = LEFT | RIGHT;
        s.k.slab([CX - IN, 0.0, lo], [CX + IN, SKIRT, hi], dark, skip | DOWN | TOP);
        s.k.slab([CX - IN, SKIRT, lo], [CX + IN, BELT, hi], paint, skip | DOWN);
        if !near {
            let p = [[CX - OUT, BELT, z], [CX + OUT, BELT, z], [CX + OUT, HEAD, z], [CX - OUT, HEAD, z]];
            s.k.flat(p, [0.0, 0.0, dir], s.glass);
            // Углы бортов издали не видны, закрываем только сам торец.
            continue;
        }
        for (a, b) in [(-IN, -IN + edge), (-0.04, 0.04), (IN - edge, IN)] {
            s.k.slab([CX + a, BELT, lo], [CX + b, HEAD, hi], paint, TOP | DOWN);
        }
        for (a, b) in [(-IN + edge, -0.04), (0.04, IN - edge)] {
            for (z, d) in [(z - dir * 0.03, dir), (z - dir * 0.05, -dir)] {
                s.k.flat([[CX + a, BELT, z], [CX + b, BELT, z], [CX + b, HEAD, z], [CX + a, HEAD, z]], [0.0, 0.0, d], Ink::Tex(L::Glass));
            }
        }
        // Бампер и номер.
        let (b0, b1) = if dir > 0.0 { (z - 0.02, z + 0.05) } else { (z - 0.05, z + 0.02) };
        s.k.soft([CX - OUT, 0.24, b0], [CX + OUT, 0.42, b1], 0.02, dark, 0);
        let n = seed >> 4 & 15;
        let (x, y) = ((n % 4 * 4) as f32, (12 + n / 4) as f32);
        s.front(dir, 0.26, [0.265, 0.395], z + dir * 0.056, [x, y, x + 4.0, y + 1.0]);
        // Маршрут над стеклом: рамка и лист.
        let half = if dir > 0.0 { 1.05 } else { 0.6 };
        s.k.flat([[CX - half - 0.05, HEAD + 0.13, z + dir * 0.006], [CX + half + 0.05, HEAD + 0.13, z + dir * 0.006], [CX + half + 0.05, HEAD + 0.23 + half * 0.4, z + dir * 0.006], [CX - half - 0.05, HEAD + 0.23 + half * 0.4, z + dir * 0.006]], [0.0, 0.0, dir], Ink::Flat(BLACK));
        s.front(dir, half, [HEAD + 0.18, HEAD + 0.18 + half * 0.4], z + dir * 0.012, ROUTES[(seed >> 9 & 1) as usize]);
    }
    for side in [-1.0f32, 1.0] {
        let x = CX + side * 1.52;
        s.k.sheet([x - 0.2, 0.56], [x + 0.2, 0.74], z1 + 0.012, Ink::Whole(L::HeadLight));
        s.k.sheet_back([x + side * 0.2 - 0.09, 0.5], [x + side * 0.2 + 0.09, 0.88], z0 - 0.012, Ink::Whole(L::TailLight));
    }
    if near {
        // Решётка, дворники, место водителя.
        s.k.sheet([CX - 0.9, 0.58], [CX + 0.9, 0.72], z1 + 0.01, Ink::Tex(L::Tire));
        for x in [-0.95, 0.75] {
            s.k.rod([CX + x, BELT + 0.02, z1 + 0.012], [CX + x + 0.42, BELT + 0.52, z1 + 0.012], 0.011, 4, Ink::Flat(BLACK));
        }
        s.k.slab([CX + 0.35, 0.0, z1 - 0.55], [CX + IN, 0.92, z1 - 0.08], dark, DOWN | FRONT | RIGHT);
        s.k.rod([CX + 1.0, 0.92, z1 - 0.45], [CX + 1.0, 1.06, z1 - 0.62], 0.02, 5, Ink::Flat(BLACK));
        s.k.cone([CX + 1.0, 1.05, z1 - 0.60], [CX + 1.0, 1.07, z1 - 0.63], 0.22, 0.22, 12, Ink::Flat(BLACK));
        // Поручни вдоль салона.
        for x in [-0.95, 0.95] {
            s.k.rod([CX + x, 1.86, 0.4], [CX + x, 1.86, z1 - 1.2], 0.016, 5, Ink::Flat(CHROME));
        }
    }
    let mut all = s.k.quads;
    settle(&mut all, a, 0.0);
    all
}

/// Швы дверей, ручки, зеркала, дворники, рейлинги, запаска.
fn details(s: &mut Shop, a: &Auto, b: &Body) {
    let (cx, burnt, trim) = (s.cx, s.burnt, s.trim);
    let (r, wide) = (*b.mid(), b.mid()[3]);
    let chrome = Ink::Flat(CHROME);
    for side in [-1.0f32, 1.0] {
        for z in b.door {
            s.strip(side, wide + 0.006, [z, z + 0.014], [r[1] + 0.12, b.belt - 0.12], Ink::Flat(BLACK));
        }
        if s.lod >= Lod::Full && !burnt {
            s.strip(side, wide + 0.014, [b.door[0] + 0.08, b.door[0] + 0.22], [b.belt - 0.2, b.belt - 0.17], if b.old { chrome } else { Ink::Flat(GREY) });
        }
        if a.model == Model::Limo && !burnt {
            // Хром под стёклами.
            s.strip(side, b.low[0] + 0.012, [b.low[1] + 0.35, b.low[2] - 0.35], [b.belt - 0.005, b.belt + 0.02], chrome);
        }
        let tall = matches!(a.model, Model::Van | Model::Ambulance | Model::Minibus | Model::Truck);
        let (x, y) = (cx + side * (b.low[0] + 0.1), b.belt + 0.04);
        s.k.slab([x - 0.08, y, b.door[1] - 0.03], [x + 0.08, y + if tall { 0.26 } else { 0.11 }, b.door[1] + 0.04], trim, 0);
    }
    if a.model == Model::Jeep && !s.up {
        let c = [cx + 0.1, 1.0, b.hull[0][0] - 0.15];
        let tire = if burnt { trim } else { Ink::Tex(L::Tire) };
        s.k.rod(c, [c[0], c[1], c[2] + 0.15], 0.33, 12, tire);
        s.round(c, 0.33, 12, 2, -1.0, tire);
        s.round([c[0], c[1], c[2] - 0.006], 0.2, 12, 2, -1.0, if burnt { trim } else { Ink::Tex(L::Tin) });
    }
    if s.lod < Lod::Full {
        return;
    }
    if matches!(a.model, Model::Wagon | Model::Jeep) {
        for side in [-1.0f32, 1.0] {
            let x = cx + side * (b.top[0] - 0.1);
            s.k.slab([x - 0.015, b.roof + 0.07, b.top[1] + 0.12], [x + 0.015, b.roof + 0.1, b.top[2] - 0.15], trim, 0);
            for z in [b.top[1] + 0.16, b.top[2] - 0.2] {
                s.k.slab([x - 0.015, b.roof - 0.01, z], [x + 0.015, b.roof + 0.07, z + 0.03], trim, TOP | DOWN);
            }
        }
    }
    if !burnt && !s.smashed {
        // Дворники лежат на лобовом стекле.
        let glass = |y: f32| b.low[2] + (b.top[2] - b.low[2]) * (y - b.belt) / (b.roof - b.belt) + 0.008;
        for x in [-0.45, 0.1] {
            let (a, c) = (b.belt + 0.05, b.belt + 0.13);
            let p = [[cx + x, a, glass(a)], [cx + x + 0.42, c, glass(c)], [cx + x + 0.42, c + 0.015, glass(c + 0.015)], [cx + x, a + 0.015, glass(a + 0.015)]];
            s.k.flat(p, [0.0, 0.3, 1.0], Ink::Flat(BLACK));
        }
    }
}

/// Надписи, полосы и маячки служебных машин, табличка маршрутки, вывеска на фургоне.
fn livery(s: &mut Shop, a: &Auto, b: &Body, seed: u32) {
    let (cx, wide, near) = (s.cx, b.mid()[3], s.lod > Lod::Far);
    // Маячок поперёк крыши: основание и две половины.
    let beacon = |s: &mut Shop, z: f32, half: f32, inks: [usize; 2]| {
        let y = b.roof + 0.03;
        s.k.slab([cx - half, y, z - 0.09], [cx + half, y + 0.05, z + 0.09], Ink::Tex(L::Plastic), DOWN);
        s.k.slab([cx - half, y + 0.05, z - 0.08], [cx - 0.05, y + 0.15, z + 0.08], Ink::Flat(inks[0]), DOWN);
        s.k.slab([cx + 0.05, y + 0.05, z - 0.08], [cx + half, y + 0.15, z + 0.08], Ink::Flat(inks[1]), DOWN);
    };
    // Щит выше пояса повторяет наклон борта.
    let high = |s: &mut Shop, z: [f32; 2], y: [f32; 2], spot: Spot| {
        for side in [-1.0, 1.0] {
            s.board(side, y.map(|y| b.wall(y) + 0.008), z, y, spot);
        }
    };
    match a.model {
        Model::Police => {
            for side in [-1.0, 1.0] {
                s.strip(side, wide + 0.008, [0.2, 3.75], [0.52, 0.72], Ink::Flat(BLUE));
                s.board(side, [wide + 0.016; 2], [1.32, 2.56], [0.45, 0.76], POLICE);
            }
            beacon(s, 1.75, 0.5, [RED, BLUE]);
        }
        Model::Ambulance => {
            for side in [-1.0, 1.0] {
                s.strip(side, wide + 0.012, [0.12, 4.5], [0.72, 0.96], Ink::Flat(RED));
            }
            high(s, [0.8, 3.05], [1.13, 1.69], AID);
            high(s, [0.18, 0.74], [1.13, 1.69], CROSS);
            if !s.up {
                s.front(-1.0, 0.42, [1.35, 1.77], b.low[1] - 0.012, PHONE);
            }
            beacon(s, 3.2, 0.55, [BLUE, BLUE]);
        }
        Model::Minibus => {
            // Короб с маршрутом над лобовым стеклом и табличка у двери справа.
            let r = ROUTES[(seed >> 9 & 1) as usize];
            let (y, z) = (b.roof - 0.02, b.top[2] - 0.04);
            s.k.slab([cx - 0.56, y, z - 0.14], [cx + 0.56, y + 0.23, z], Ink::Flat(MUSTARD), DOWN);
            s.front(1.0, 0.54, [y + 0.01, y + 0.22], z + 0.004, r);
            if near {
                s.board(-1.0, [wide + 0.014; 2], [2.4, 3.7], [0.64, 0.9], r);
            }
        }
        // Белый фургон бывает хлебным или продуктовым.
        Model::Van if a.paint == 4 && seed >> 9 & 1 == 0 => high(s, [0.75, 2.4], [1.16, 1.78], GOODS[if seed >> 10 & 1 == 0 { 0 } else { 3 }]),
        _ => {}
    }
}

/// Рама и будка грузовика.
fn truck(s: &mut Shop, a: &Auto, seed: u32) {
    let (cx, frame, near) = (s.cx, s.trim, s.lod > Lod::Far);
    s.k.slab([cx - 0.5, 0.55, 0.06], [cx + 0.5, 0.86, 5.3], frame, TOP);
    let wall = if s.burnt { frame } else { Ink::Tex(L::CarE) };
    s.k.soft([cx - 1.42, 0.86, 0.06], [cx + 1.42, 2.98, 5.02], if near { 0.03 } else { 0.0 }, wall, if near && s.up { BACK } else { 0 });
    if near {
        // Брызговики и бак под рамой.
        for side in [-1.0f32, 1.0] {
            let x = cx + side * 1.1;
            s.k.slab([x - 0.2, 0.2, 0.62], [x + 0.2, 0.86, 0.65], frame, TOP);
            s.k.slab([x - 0.22, 0.42, 2.7], [x + 0.22, 0.8, 3.9], if s.burnt { frame } else { Ink::Tex(L::Tin) }, 0);
        }
    }
    // Зелёная кабина у военных: на их будках надписей нет.
    if !s.burnt && a.paint != 3 {
        for side in [-1.0, 1.0] {
            s.board(side, [1.432; 2], [0.5, 4.58], [1.2, 2.73], GOODS[(seed >> 9 & 3) as usize]);
        }
    }
    if near && !s.up {
        // Створки и запорные штанги.
        s.k.sheet_back([cx - 0.01, 0.95], [cx + 0.01, 2.9], 0.052, Ink::Flat(BLACK));
        for x in [-0.12, 0.12] {
            s.k.slab([cx + x - 0.015, 0.95, 0.03], [cx + x + 0.015, 2.88, 0.06], Ink::Flat(STEEL), FRONT);
        }
    }
}

/// Кузов пикапа: борта и дно. С открытым багажником задний борт откинут.
fn bed(s: &mut Shop, b: &Body, trunk: Mark) {
    let (cx, ink, down) = (s.cx, s.paint, trunk != Mark::Shut);
    for side in [-1.0f32, 1.0] {
        let x = cx + side * 0.86;
        s.k.slab([x - 0.045, 0.55, 0.08], [x + 0.045, 1.02, 1.97], ink, DOWN | FRONT);
    }
    if down {
        s.k.slab([cx - 0.8, 0.58, -0.4], [cx + 0.8, 0.64, 0.08], ink, FRONT);
    } else {
        s.k.slab([cx - 0.82, 0.55, 0.08], [cx + 0.82, 1.0, 0.15], ink, DOWN | LEFT | RIGHT);
    }
    s.k.flat([[cx - 0.8, 0.67, 0.1], [cx + 0.8, 0.67, 0.1], [cx + 0.8, 0.67, 1.95], [cx - 0.8, 0.67, 1.95]], [0.0, 1.0, 0.0], s.trim);
    if !down || s.lod == Lod::Far {
        return;
    }
    // Рёбра на дне, накладка на откинутом борте, тросики, колёсные арки.
    for i in 0..7 {
        let x = cx - 0.66 + i as f32 * 0.22;
        s.k.slab([x - 0.03, 0.67, 0.12], [x + 0.03, 0.685, 1.94], s.trim, DOWN | FRONT);
    }
    s.k.slab([cx - 0.7, 0.64, -0.34], [cx + 0.7, 0.655, 0.02], s.trim, DOWN);
    for side in [-1.0f32, 1.0] {
        s.k.rod([cx + side * 0.79, 0.94, 0.12], [cx + side * 0.79, 0.65, -0.32], 0.008, 4, s.inside(Ink::Flat(STEEL)));
    }
    arch(s, b, 0.815, 0.67, ink);
    stuff(s, trunk, 0.55, 0.685, [0.2, 1.8]);
}

/// Кожухи колёс внутри: x — стенка, y — пол.
fn arch(s: &mut Shop, b: &Body, x: f32, y: f32, ink: Ink) {
    const N: usize = 5;
    let (cx, r, z, inner) = (s.cx, b.wheel + 0.1, b.axles[0], x - 0.15);
    let from = ((y - b.wheel) / r).clamp(-0.9, 0.9).asin();
    for side in [-1.0f32, 1.0] {
        let at = |k: usize, x: f32| {
            let (sin, cos) = (from + (std::f32::consts::PI - 2.0 * from) * k as f32 / N as f32).sin_cos();
            [cx + side * x, b.wheel + r * sin, z + r * cos]
        };
        for k in 0..N {
            let (p, q) = (at(k, x), at(k + 1, x));
            s.k.flat([p, q, at(k + 1, inner), at(k, inner)], [0.0, (p[1] + q[1]) / 2.0 - b.wheel, (p[2] + q[2]) / 2.0 - z], ink);
        }
        for q in [[0, 1, 4, 5], [1, 2, 3, 4]] {
            s.k.flat(q.map(|k| at(k, inner)), [-side, 0.0, 0.0], ink);
        }
    }
}

/// Коврик и вещи на полу багажника: half — полуширина между арками, y — пол, z — от порога до спинки.
fn stuff(s: &mut Shop, trunk: Mark, half: f32, y: f32, [z0, z1]: [f32; 2]) {
    let (cx, mid, full) = (s.cx, (z0 + z1) / 2.0, s.lod >= Lod::Full);
    if s.cut != Cut::No {
        // Из обобранной машины коврик вытащили и бросили как попало.
        let (sin, cos) = (if trunk == Mark::Bare { 0.16f32 } else { 0.0 }).sin_cos();
        let (w, d) = (half * 0.94, (z1 - z0) / 2.0 - 0.06);
        let at = |x: f32, z: f32, h: f32| [cx + x * cos + z * sin, y + h, mid + z * cos - x * sin];
        s.k.flat([at(-w, -d, 0.012), at(w, -d, 0.012), at(w, d, 0.012), at(-w, d, 0.012)], [0.0, 1.0, 0.0], s.inside(Ink::Tex(L::Tire)));
        s.k.flat([at(-w, -d, 0.012), at(w, -d, 0.012), at(w, -d, 0.0), at(-w, -d, 0.0)], [0.0, 0.0, -1.0], s.trim);
        for k in 1..if full { 6 } else { 1 } {
            let z = -d + 2.0 * d * k as f32 / 6.0;
            s.k.flat([at(-w + 0.05, z - 0.012, 0.018), at(w - 0.05, z - 0.012, 0.018), at(w - 0.05, z + 0.012, 0.018), at(-w + 0.05, z + 0.012, 0.018)], [0.0, 1.0, 0.0], s.inside(Ink::Flat(DARK)));
        }
    }
    if trunk != Mark::Kept || s.burnt {
        return;
    }
    // Запаска, канистра и дорожная сумка.
    let y = y + 0.012;
    let n = if full { 14 } else { 8 };
    let (x, z) = (cx - half + 0.27, mid + 0.02);
    s.k.lathe(x, z, &[(0.25, y), (0.27, y + 0.04), (0.27, y + 0.12), (0.24, y + 0.16), (0.165, y + 0.165), (0.155, y + 0.11)], n, Ink::Tex(L::Tire));
    s.k.disc([x, y + 0.115, z], 0.16, n, true, Ink::Tex(L::Tin));
    s.k.disc([x, y + 0.13, z], 0.045, 6, true, s.trim);
    let (x, z) = (cx + half - 0.36, z0 + 0.12);
    s.k.soft([x, y, z], [x + 0.34, y + 0.29, z + 0.14], 0.02, Ink::Flat(OLIVE), DOWN);
    s.k.slab([x + 0.09, y + 0.29, z + 0.05], [x + 0.25, y + 0.325, z + 0.08], Ink::Flat(OLIVE), DOWN);
    s.k.rod([x + 0.29, y + 0.28, z + 0.07], [x + 0.31, y + 0.33, z + 0.07], 0.022, 6, Ink::Flat(STEEL));
    let (x, z) = (cx + half - 0.5, (z0 + 0.36).min(z1 - 0.34));
    s.k.soft([x, y, z], [x + 0.48, y + 0.23, z + 0.27], 0.07, Ink::Tex(L::Cloth), DOWN);
    for d in [0.12, 0.34] {
        s.k.soft([x + d, y, z - 0.006], [x + d + 0.035, y + 0.236, z + 0.276], 0.07, Ink::Flat(BROWN), DOWN | LEFT | RIGHT);
    }
}

/// Багажник седана: ниша под крышкой до спинки заднего сиденья.
fn well(s: &mut Shop, b: &Body, trunk: Mark) {
    let ([z0, z1], cx, paint) = (b.deck(), s.cx, s.paint);
    let (x, y, end) = (b.hull[1][4] - 0.02, b.mid()[1] + 0.1, b.axles[0] + 0.34);
    let ([h0, y0], [h1, y1]) = (b.lid(z0), b.lid(z1));
    // Кромка проёма в краске.
    s.cheek([[h0, y0, z0], [h1, y1, z1], [h1, y1 - 0.05, z1], [h0, y0 - 0.05, z0]], paint);
    s.k.sheet([cx - h0, y0 - 0.05], [cx + h0, y0], z0, paint);
    s.k.sheet_back([cx - h1, y1 - 0.05], [cx + h1, y1], z1, paint);
    let from = s.k.quads.len();
    let (felt, board) = (s.inside(Ink::Flat(SAFE)), s.inside(Ink::Flat(GREY)));
    s.k.flat([[cx - x, y, z0], [cx + x, y, z0], [cx + x, y, end], [cx - x, y, end]], [0.0, 1.0, 0.0], felt);
    s.cheek([[x, y, z0], [x, y, end], [x, y1, end], [x, y0 - 0.05, z0]], felt);
    s.k.sheet_back([cx - x, y], [cx + x, y1], end, board);
    s.k.sheet([cx - x, y], [cx + x, y0 - 0.05], z0 - 0.005, board);
    s.k.flat([[cx - x, y1 - 0.02, z1], [cx + x, y1 - 0.02, z1], [cx + x, y1 - 0.02, end], [cx - x, y1 - 0.02, end]], [0.0, -1.0, 0.0], board);
    // Спинка сиденья из двух половин, между ними люк для лыж.
    for (a, c) in [(-x + 0.06, -0.12), (-0.09, 0.09), (0.12, x - 0.06)] {
        s.k.slab([cx + a, y + 0.08, end - 0.025], [cx + c, y1 - 0.07, end], felt, FRONT);
    }
    arch(s, b, x, y, felt);
    stuff(s, trunk, x - 0.16, y, [z0 + 0.04, end - 0.03]);
    s.k.quads[from..].iter_mut().for_each(|q| q.gain = 0.95);
    // Петли крышки.
    for side in [-1.0f32, 1.0] {
        let x = cx + side * (h1 - 0.07);
        s.k.rod([x, y1 - 0.06, z1 - 0.03], [x, y1 + 0.16, z1 - 0.07], 0.012, 4, s.trim);
    }
    flap(s, h0.min(h1) - 0.01, &[[y1 + 0.01, z1], [y0 + 0.01, z0]], 1.25, false);
}

/// Корма с проёмом пятой двери и весь салон за ним.
fn salon(s: &mut Shop, b: &Body, trunk: Mark) {
    let (cx, paint, [half, sill]) = (s.cx, s.paint, b.gate());
    let (z0, head) = (b.hull[0][0], b.roof - 0.06);
    let line = b.stern();
    let at = |y: f32| -> V3 {
        let i = line.iter().rposition(|p| p[1] <= y).unwrap_or(0).min(line.len() - 2);
        let (a, c) = (line[i], line[i + 1]);
        let t = (y - a[1]) / (c[1] - a[1]);
        std::array::from_fn(|k| a[k] + (c[k] - a[k]) * t)
    };
    let mut ys: Vec<f32> = line.iter().map(|p| p[1]).chain([sill, head]).collect();
    ys.sort_by(f32::total_cmp);
    ys.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
    let (low, belt) = (b.mid()[1] + 0.1, b.belt);
    let floor = sill - 0.03;
    let wide = b.low[0] - 0.03;
    // Стенка изнутри: ниже окон прямая, выше повторяет наклон стёкол.
    let wall = |y: f32| if y < belt { wide } else { b.wall(y) - 0.022 };
    let (felt, board, cloth) = (s.inside(Ink::Flat(SAFE)), s.inside(Ink::Flat(GREY)), s.inside(Ink::Tex(L::Sofa)));
    for w in ys.windows(2) {
        let (p, q) = (at(w[0]), at(w[1]));
        if w[1] <= sill + 1e-3 || w[0] >= head - 1e-3 {
            s.k.flat([[cx - p[0], p[1], p[2]], [cx + p[0], p[1], p[2]], [cx + q[0], q[1], q[2]], [cx - q[0], q[1], q[2]]], [0.0, 0.2, -1.0], paint);
            continue;
        }
        for side in [-1.0f32, 1.0] {
            let x = |v: f32| cx + side * v;
            s.k.flat([[x(half), p[1], p[2]], [x(p[0]), p[1], p[2]], [x(q[0]), q[1], q[2]], [x(half), q[1], q[2]]], [0.0, 0.2, -1.0], paint);
        }
        // Откос от кромки проёма к стенке.
        s.cheek([[half, p[1], p[2]], [half, q[1], q[2]], [wall(q[1]), q[1], q[2] + 0.12], [wall(p[1]), p[1], p[2] + 0.12]], board);
        s.k.quads.iter_mut().rev().take(2).for_each(|q| q.gain = 0.95);
    }
    let from = s.k.quads.len();
    let back = z0 + 0.12;
    let seat = b.axles[0] + if b.side.len() == 3 { 0.46 } else { 0.28 };
    let nose = b.low[2];
    let flat = |s: &mut Shop, y: [f32; 2], x: [f32; 2], z: [f32; 2], up: f32, ink: Ink| s.k.flat([[cx - x[0], y[0], z[0]], [cx + x[0], y[0], z[0]], [cx + x[1], y[1], z[1]], [cx - x[1], y[1], z[1]]], [0.0, up, 0.0], ink);
    let (trim, top) = (s.trim, b.top[0] - 0.02);
    flat(s, [sill, floor], [half, wide], [z0, back], 1.0, trim);
    flat(s, [floor; 2], [wide; 2], [back, seat + 0.06], 1.0, felt);
    flat(s, [low; 2], [wide; 2], [seat, nose], 1.0, trim);
    flat(s, [head, b.roof - 0.025], [half, top], [at(head)[2], b.top[1] + 0.08], -1.0, board);
    let sky = s.inside(Ink::Flat(IRON));
    flat(s, [b.roof - 0.025; 2], [top; 2], [b.top[1] + 0.08, b.top[2]], -1.0, sky);
    s.cheek([[wide, floor, back], [wide, floor, seat], [wide, belt, seat], [wide, belt, back]], felt);
    s.cheek([[wide, low, seat], [wide, low, nose], [wide, belt, nose], [wide, belt, seat]], board);
    arch(s, b, wide, floor, felt);
    // Заднее сиденье: спинка из двух частей, сзади обтянута тем же, что пол.
    for (a, c) in [(-wide + 0.02, 0.17), (0.19, wide - 0.02)] {
        s.k.soft([cx + a, low, seat], [cx + c, belt + 0.05, seat + 0.14], 0.03, cloth, DOWN);
        s.k.sheet_back([cx + a + 0.03, floor], [cx + c - 0.03, belt + 0.02], seat - 0.004, felt);
    }
    for x in [-0.42, 0.42] {
        s.k.soft([cx + x - 0.12, belt + 0.07, seat + 0.03], [cx + x + 0.12, belt + 0.2, seat + 0.12], 0.025, cloth, 0);
    }
    s.k.slab([cx - wide + 0.02, low, seat + 0.14], [cx + wide - 0.02, low + 0.26, seat + 0.58], cloth, DOWN | BACK);
    // Передние кресла, торпедо и руль слева.
    let front = b.door[0] + 0.1;
    for x in [-0.38, 0.38] {
        s.k.soft([cx + x - 0.23, low + 0.1, front], [cx + x + 0.23, belt + 0.16, front + 0.13], 0.03, cloth, DOWN);
        s.k.soft([cx + x - 0.12, belt + 0.18, front + 0.02], [cx + x + 0.12, belt + 0.32, front + 0.1], 0.025, cloth, 0);
        s.k.slab([cx + x - 0.23, low, front + 0.13], [cx + x + 0.23, low + 0.28, front + 0.58], cloth, DOWN | BACK);
    }
    s.k.slab([cx - wide, low, nose - 0.34], [cx + wide, belt + 0.012, nose + 0.03], trim, DOWN | FRONT | LEFT | RIGHT);
    let hub = [cx + 0.38, belt, nose - 0.44];
    s.k.cone(hub, [hub[0], hub[1] + 0.012, hub[2] - 0.022], 0.17, 0.17, 10, Ink::Flat(BLACK));
    s.k.rod(hub, [hub[0], hub[1] - 0.06, hub[2] + 0.12], 0.025, 4, Ink::Flat(BLACK));
    stuff(s, trunk, wide - 0.16, floor, [back + 0.02, seat - 0.02]);
    s.k.quads[from..].iter_mut().for_each(|q| q.gain = 0.95);

    // Сама дверь: тот же обвод кормы, повёрнутый вокруг петли над проёмом.
    let [y0, z0] = [b.roof + 0.012, b.top[1] - 0.01];
    let lean = ((z0 - b.low[1]) / (b.roof - belt)).atan();
    let edge = at(b.hull[0][6] - 0.03);
    flap(s, half + 0.015, &[[y0, z0], [belt, b.low[1] - 0.02], [edge[1], edge[2] - 0.02], [sill, edge[2] - 0.02]], std::f32::consts::FRAC_PI_2 + 0.46 - lean, true);
    // Газовые упоры.
    let foot = at(belt + 0.12);
    let (sin, cos) = 0.46f32.sin_cos();
    for side in [-1.0f32, 1.0] {
        let x = cx + side * (half - 0.03);
        s.k.rod([x, foot[1], foot[2] + 0.03], [x, y0 + 0.36 * sin - 0.05, z0 - 0.36 * cos], 0.009, 4, s.inside(Ink::Flat(STEEL)));
    }
}

/// Поднятая крышка. line — её обвод в закрытом виде от петли, высота и глубина, turn — на сколько повёрнута, pane — первый кусок со стеклом.
fn flap(s: &mut Shop, half: f32, line: &[[f32; 2]], turn: f32, pane: bool) {
    const THICK: f32 = 0.035;
    let (cx, paint, dark, board) = (s.cx, s.paint, s.trim, s.inside(Ink::Flat(GREY)));
    let (sin, cos) = turn.sin_cos();
    let around = |q: &[f32; 2]| {
        let (y, z) = (q[0] - line[0][0], q[1] - line[0][1]);
        [line[0][0] + y * cos - z * sin, line[0][1] + y * sin + z * cos]
    };
    let p: Vec<[f32; 2]> = line.iter().map(around).collect();
    // Наружная сторона каждого куска, а на сгибе среднее.
    let aim = |i: usize| {
        let (y, z) = (p[i + 1][0] - p[i][0], p[i + 1][1] - p[i][1]);
        let l = y.hypot(z);
        [-z / l, y / l]
    };
    let n = p.len() - 1;
    let out = |i: usize| -> [f32; 2] {
        let (a, b) = (aim(i.saturating_sub(1)), aim(i.min(n - 1)));
        [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5]
    };
    for i in 0..n {
        let (a, c, na, nc, m) = (p[i], p[i + 1], out(i), out(i + 1), aim(i));
        // Место на куске: x поперёк, t вдоль, h внутрь.
        let at = |x: f32, t: f32, h: f32| -> V3 {
            let v: [f32; 2] = std::array::from_fn(|k| a[k] + (c[k] - a[k]) * t - (na[k] + (nc[k] - na[k]) * t) * h);
            [cx + x, v[0], v[1]]
        };
        let (up, down) = ([0.0, m[0], m[1]], [0.0, -m[0], -m[1]]);
        let mut sheet = |x: [f32; 2], t: [f32; 2], h: f32, dir: V3, ink: Ink| s.k.flat([at(x[0], t[0], h), at(x[1], t[0], h), at(x[1], t[1], h), at(x[0], t[1], h)], dir, ink);
        let long = (c[0] - a[0]).hypot(c[1] - a[1]);
        if pane && i == 0 {
            let (x, t0, t1) = (half - 0.07, 0.07 / long, 1.0 - 0.05 / long);
            for (h, dir, ink) in [(0.0, up, paint), (THICK, down, board)] {
                for (x, t) in [([-half, -x], [0.0, 1.0]), ([x, half], [0.0, 1.0]), ([-x, x], [0.0, t0]), ([-x, x], [t1, 1.0])] {
                    sheet(x, t, h, dir, ink);
                }
            }
            if !s.burnt {
                for dir in [up, down] {
                    s.k.flat([at(-x, t0, 0.015), at(x, t0, 0.015), at(x, t1, 0.015), at(-x, t1, 0.015)], dir, Ink::Whole(L::Glass));
                }
                let k = s.k.quads.len() - 2;
                clear(&mut s.k.quads[k..]);
            }
        } else {
            sheet([-half, half], [0.0, 1.0], 0.0, up, paint);
            sheet([-half, half], [0.0, 1.0], THICK, down, paint);
            if long > 0.2 {
                // Обшивка отступает от кромки, на ней ручка и замок.
                let e = 0.05 / long;
                sheet([-half + 0.05, half - 0.05], [e, 1.0 - e], THICK + 0.012, down, board);
                sheet([-half + 0.12, half - 0.12], [0.30, 0.36], THICK + 0.018, down, dark);
                sheet([-0.14, 0.14], [0.62, 0.74], THICK + 0.018, down, dark);
                sheet([-0.045, 0.045], [1.0 - e * 1.6, 1.0 - e * 0.2], THICK + 0.022, down, dark);
            }
        }
        for side in [-1.0f32, 1.0] {
            let x = side * half;
            s.k.flat([at(x, 0.0, 0.0), at(x, 1.0, 0.0), at(x, 1.0, THICK), at(x, 0.0, THICK)], [side, 0.0, 0.0], paint);
        }
        for (t, on, sign) in [(0.0, i == 0, -1.0), (1.0, i + 1 == n, 1.0)] {
            if on {
                let dir = [0.0, (c[0] - a[0]) * sign, (c[1] - a[1]) * sign];
                s.k.flat([at(-half, t, 0.0), at(half, t, 0.0), at(half, t, THICK), at(-half, t, THICK)], dir, paint);
            }
        }
    }
}

/// Рамка вокруг задних дверей: внутренний и наружный край — вынос, низ, верх; `top` — вынос наружного края наверху.
fn rim(s: &mut Shop, z: f32, [[x, y0, y1], [wide, low, high]]: [V3; 2], top: f32) {
    let (cx, ink) = (s.cx, s.paint);
    for side in [-1.0f32, 1.0] {
        s.k.flat([[cx + side * x, low, z], [cx + side * wide, low, z], [cx + side * top.max(x), high, z], [cx + side * x, high, z]], [0.0, 0.0, -1.0], ink);
    }
    for (a, b) in [(low, y0), (y1, high)] {
        s.k.sheet_back([cx - x, a], [cx + x, b], z, ink);
    }
}

/// Кузов изнутри: пол, рёбра на стенках и то, что в нём везли. Свет для него считает `mesher::autos` по `gain`.
fn hold(s: &mut Shop, a: &Auto, trunk: Mark, half: f32, [y0, y1]: [f32; 2], [z0, z1]: [f32; 2]) {
    let (cx, from, seed) = (s.cx, s.k.quads.len(), hash(a.at));
    let or = |ink: Ink| if s.burnt { s.trim } else { ink };
    let (wall, floor, rib) = (or(Ink::Flat(GREY)), or(Ink::Tex(L::WoodD)), or(Ink::Flat(STEEL)));
    let (l, r) = (cx - half, cx + half);
    s.k.flat([[l, y0, z0], [r, y0, z0], [r, y0, z1], [l, y0, z1]], [0.0, 1.0, 0.0], floor);
    s.k.flat([[l, y1, z0], [r, y1, z0], [r, y1, z1], [l, y1, z1]], [0.0, -1.0, 0.0], wall);
    s.k.sheet_back([l, y0], [r, y1], z1, wall);
    for side in [-1.0f32, 1.0] {
        s.strip(-side, -half, [z0, z1], [y0, y1], wall);
        // Рёбра через полметра и доска, чтобы груз не бил в стенку.
        let x = cx + side * half;
        let bar = |t: f32| if side > 0.0 { [x - t, x] } else { [x, x + t] };
        let n = ((z1 - z0) / 0.55) as usize;
        for i in 1..n {
            let z = z0 + (z1 - z0) * i as f32 / n as f32;
            let [a, b] = bar(0.03);
            s.k.slab([a, y0, z - 0.025], [b, y1, z + 0.025], rib, TOP | DOWN | if side > 0.0 { RIGHT } else { LEFT });
        }
        let [a, b] = bar(0.045);
        s.k.slab([a, y0 + 0.5, z0 + 0.03], [b, y0 + 0.62, z1], floor, FRONT | if side > 0.0 { RIGHT } else { LEFT });
    }
    if !s.burnt {
        let box_ = Ink::Whole(L::Carton);
        match a.model {
            Model::Ambulance => {
                // Носилки на колёсах и шкафчик с красным крестом на стенке.
                let (x, z) = (cx + 0.12, z1 - 1.36);
                s.k.slab([x, y0 + 0.42, z], [x + 0.54, y0 + 0.48, z + 1.3], Ink::Flat(STEEL), 0);
                s.k.soft([x + 0.02, y0 + 0.48, z + 0.02], [x + 0.52, y0 + 0.56, z + 1.28], 0.02, Ink::Flat(TEAL), DOWN);
                s.k.soft([x + 0.08, y0 + 0.56, z + 0.95], [x + 0.46, y0 + 0.63, z + 1.24], 0.02, Ink::Flat(CREAM), DOWN);
                for (x, z) in [(x + 0.03, z + 0.12), (x + 0.48, z + 0.12), (x + 0.03, z + 1.12), (x + 0.48, z + 1.12)] {
                    s.k.slab([x, y0, z], [x + 0.03, y0 + 0.42, z + 0.03], Ink::Flat(STEEL), TOP | DOWN);
                }
                s.k.slab([l, y0, z1 - 0.95], [l + 0.34, y0 + 1.0, z1], Ink::Flat(CREAM), LEFT | FRONT | DOWN);
                for (a, b) in [([0.14, 0.62], [0.20, 0.82]), ([0.07, 0.69], [0.27, 0.75])] {
                    s.k.sheet_back([l + a[0], y0 + a[1]], [l + b[0], y0 + b[1]], z1 - 0.956, Ink::Flat(RED));
                }
            }
            Model::Minibus => {
                // Спинки заднего ряда: проём за ними закрыт.
                for i in 0..3 {
                    let w = half * 2.0 / 3.0;
                    let x = l + w * i as f32;
                    s.k.soft([x + 0.03, y0 + 0.1, z1 - 0.62], [x + w - 0.03, y0 + 0.98, z1 - 0.48], 0.03, Ink::Flat(NAVY), 0);
                }
                if trunk != Mark::Empty {
                    s.k.slab([l + 0.1, y0, z0 + 0.45], [l + 0.62, y0 + 0.34, z0 + 0.85], box_, DOWN);
                    s.k.soft([r - 0.62, y0, z0 + 0.4], [r - 0.12, y0 + 0.3, z0 + 0.72], 0.06, Ink::Flat(OLIVE), DOWN);
                }
            }
            // Всё унесли: остался пустой поддон.
            _ if trunk == Mark::Empty => s.k.slab([l + 0.06, y0, z1 - 0.6], [r - 0.06, y0 + 0.13, z1 - 0.03], Ink::Side(L::Wood), DOWN | FRONT),
            _ => {
                // Поддон с коробками у передней стенки, часть рассыпалась к дверям.
                let big = a.model == Model::Truck;
                let (w, deep, high) = if big { (0.62, 0.55, 0.46) } else { (0.46, 0.42, 0.36) };
                let rows = if big { 4 } else { 3 };
                let z = z1 - deep - 0.06;
                s.k.slab([l + 0.06, y0, z - 0.03], [r - 0.06, y0 + 0.13, z1 - 0.03], Ink::Side(L::Wood), DOWN | FRONT);
                for i in 0..rows {
                    let tall = 1 + (seed >> (i * 2) & 3).min(if big { 2 } else { 1 });
                    let x = l + 0.08 + i as f32 * ((half - 0.08) * 2.0 / rows as f32);
                    for j in 0..tall {
                        let (y, d) = (y0 + 0.13 + j as f32 * high, (seed >> (i + j * 3) & 3) as f32 * 0.02);
                        s.k.slab([x, y, z + d], [x + w - 0.04, y + high - 0.01, z + d + deep - 0.06], box_, DOWN | FRONT);
                    }
                }
                let z = z0 + (z1 - z0) * 0.42;
                s.k.slab([r - 0.12 - w, y0, z], [r - 0.12, y0 + high, z + deep], box_, DOWN);
                if big {
                    s.k.slab([r - 0.2 - w * 0.8, y0 + high, z + 0.05], [r - 0.2, y0 + high * 1.8, z + deep - 0.05], box_, DOWN);
                    s.k.slab([l + 0.14, y0, z - 1.0], [l + 0.14 + w, y0 + high, z - 1.0 + deep], box_, DOWN);
                    // Бочка у стенки.
                    s.k.lathe(l + 0.42, z + 0.75, &[(0.27, y0), (0.27, y0 + 0.28), (0.285, y0 + 0.3), (0.27, y0 + 0.32), (0.27, y0 + 0.8), (0.0, y0 + 0.8)], 12, Ink::Flat(BLUE));
                }
            }
        }
    }
    s.k.quads[from..].iter_mut().for_each(|q| q.gain = 0.95);
}

/// Открытые двери и багажники: проём темнеет, створка отходит на петлях.
fn open(s: &mut Shop, a: &Auto, b: &Body, trunk: Mark) {
    let (cx, dark) = (s.cx, Ink::Flat(BLACK));
    let (r, wide) = (*b.mid(), b.mid()[3]);
    if a.state == State::DoorOpen {
        // Водитель сидел слева.
        let ([z0, z1], y0) = (b.door, r[1] + 0.12);
        s.strip(1.0, wide + 0.02, [z0, z1], [y0, b.belt], dark);
        if s.lod > Lod::Far {
            // В проёме видно край сиденья.
            for (z, y) in [([0.08, 0.52], [y0 + 0.12, y0 + 0.27]), ([0.08, 0.22], [y0 + 0.27, b.belt])] {
                s.strip(1.0, wide + 0.026, z.map(|z| z0 + z), y, Ink::Flat(BROWN));
            }
        }
        let (sin, cos) = 0.72f32.sin_cos();
        let (x, len) = (cx + wide + 0.03, z1 - z0);
        s.leaf([x, z1], [x + len * sin, z1 - len * cos], [y0, b.belt], [cos, 0.0, sin], Some(b.belt + (b.roof - b.belt) * 0.85));
    }
    if !s.up {
        return;
    }
    match s.cut {
        Cut::Deck => return well(s, b, trunk),
        Cut::Gate => return salon(s, b, trunk),
        Cut::No => {}
    }
    // Издали крышка из двух листов: краска снаружи, тёмная изнанка.
    let lid = |s: &mut Shop, half: f32, from: [f32; 2], to: [f32; 2], out: V3| {
        for (h, ink) in [(0.02, s.paint), (-0.02, s.trim)] {
            let p = |x: f32, e: [f32; 2]| [cx + x, e[0] + out[1] * h, e[1] + out[2] * h];
            s.k.flat([p(-half, from), p(half, from), p(half, to), p(-half, to)], if h > 0.0 { out } else { out.map(|v| -v) }, ink);
        }
        let p = |x: f32, e: [f32; 2], h: f32| [cx + x, e[0] + out[1] * h, e[1] + out[2] * h];
        let along = [0.0, to[0] - from[0], to[1] - from[1]];
        for (e, dir) in [(to, along), (from, along.map(|v| -v))] {
            s.k.flat([p(-half, e, 0.02), p(half, e, 0.02), p(half, e, -0.02), p(-half, e, -0.02)], dir, s.paint);
        }
        for side in [-1.0f32, 1.0] {
            let x = side * half;
            s.k.flat([p(x, from, 0.02), p(x, to, 0.02), p(x, to, -0.02), p(x, from, -0.02)], [side, 0.0, 0.0], s.paint);
        }
    };
    match a.model {
        Model::Sedan | Model::Police | Model::Limo => {
            // Крышка поднята на петлях у заднего стекла.
            let (z0, z1) = (b.hull[0][0] + 0.08, b.low[1] - 0.02);
            let (y, half) = (b.hull[2][6] + 0.03, b.hull[1][4] - 0.06);
            s.k.flat([[cx - half, y, z0], [cx + half, y, z0], [cx + half, y, z1], [cx - half, y, z1]], [0.0, 1.0, 0.0], dark);
            lid(s, half, [y, z1], [y + 0.62, z1 - 0.16], [0.0, 0.25, 0.97]);
        }
        Model::Pickup => {}
        Model::Van | Model::Ambulance | Model::Minibus | Model::Truck => {
            let (half, y) = if a.model == Model::Truck { (1.38, [0.92, 2.92]) } else { (b.top[0], [b.hull[0][1] + 0.14, b.roof - 0.1]) };
            if s.lod == Lod::Far {
                s.k.sheet_back([cx - half, y[0]], [cx + half, y[1]], 0.02, dark);
            } else if a.model == Model::Truck {
                rim(s, 0.062, [[1.34, 0.96, 2.88], [1.395, 0.885, 2.955]], 1.395);
                hold(s, a, trunk, 1.34, [0.96, 2.88], [0.062, 4.9]);
            } else {
                let (half, low, high) = (b.top[0] - 0.02, b.hull[0][1] + 0.16, b.roof - 0.1);
                rim(s, 0.05, [[half, low, high], [b.low[0] - 0.005, b.hull[0][1] + 0.02, b.roof]], b.top[0]);
                hold(s, a, trunk, half, [low, high], [0.05, b.hull[2][0]]);
            }
            for side in [-1.0f32, 1.0] {
                let x = cx + side * half;
                s.leaf([x, 0.02], [x + side * half * 0.28, 0.02 - half * 0.96], y, [side * 0.96, 0.0, 0.28], None);
            }
        }
        _ => {
            // Пятая дверь поднята над кормой.
            let (half, z) = (b.top[0] - 0.02, b.hull[0][0] - 0.02);
            let sill = b.hull[0][1] + 0.16;
            s.k.sheet_back([cx - half, sill], [cx + half, b.belt], z, dark);
            let (y, z1) = (b.roof - 0.02, b.top[1] - 0.03);
            s.k.flat([[cx - half, b.belt, z], [cx + half, b.belt, z], [cx + half, y, z1], [cx - half, y, z1]], [0.0, 0.2, -1.0], dark);
            lid(s, half, [y + 0.03, b.top[1]], [y + 0.2, b.top[1] - 0.85], [0.0, 0.98, 0.2]);
        }
    }
}

/// Смятый перёд: металл уходит назад и вверх складками. Сдвиг зависит только от места, поэтому кузов не рвётся.
fn crumple(all: &mut [Quad], long: f32, cx: f32, seed: u32, smooth: bool) {
    let from = long * 0.74;
    // Удар пришёлся в один из углов.
    let side = if seed >> 13 & 1 == 0 { 1.0 } else { -1.0 };
    for q in all {
        if q.at.iter().all(|p| p[2] < from) {
            continue;
        }
        let push = |p: V3| {
            let t = ((p[2] - from) / (long - from)).clamp(0.0, 1.0);
            let hit = 0.55 + 0.45 * side * (p[0] - cx).clamp(-1.0, 1.0);
            let fold = (p[2] * 11.0 + p[0] * 3.0).sin() * 0.05 + (p[0] * 8.0 - p[2] * 5.0).sin() * 0.04;
            // Вблизи видно, что между бампером и капотом металл тянется, а не рвётся ступенью.
            let high = if smooth { ((p[1] - 0.3) / 0.6).clamp(0.0, 1.0) } else { f32::from(u8::from(p[1] > 0.55)) };
            let up = 0.24 * t * (1.6 - t) * hit * high;
            [p[0] + fold * 0.5 * t, (p[1] + up + fold * t * 0.7).max(0.0), p[2] - t * t * 0.55 * hit * (1.0 + fold)]
        };
        let was = *q;
        q.at = q.at.map(push);
        if smooth {
            // Нормаль поворачивается вместе с металлом: вмятины гладкие, без граней.
            q.normal = std::array::from_fn(|i| {
                let (p, n) = (was.at[i], was.normal[i]);
                let e = unit(cross(n, if n[1].abs() > 0.8 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] }));
                let f = cross(n, e);
                let slope = |d: V3| sub(push(std::array::from_fn(|k| p[k] + d[k] * 0.004)), push(std::array::from_fn(|k| p[k] - d[k] * 0.004)));
                let m = unit(cross(slope(e), slope(f)));
                if dot(m, m) > 0.5 { m } else { n }
            });
            // На складке нормаль могла уйти за лицо самого куска.
            let k = cross(sub(q.at[2], q.at[0]), sub(q.at[3], q.at[1]));
            if q.normal.iter().any(|n| dot(k, *n) < 0.0) {
                let n = unit(k);
                q.normal = [n; 4];
            }
            continue;
        }
        let n = unit(cross(sub(q.at[2], q.at[0]), sub(q.at[3], q.at[1])));
        if dot(n, n) > 0.5 {
            q.normal = [n; 4];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{car as draw, *};
    use citygen::{MODELS, STATES};

    fn car(a: &Auto, lod: Lod) -> Vec<Quad> {
        seen(a, lod, false)
    }
    fn seen(a: &Auto, lod: Lod, see: bool) -> Vec<Quad> {
        draw(a, if a.state == State::TrunkOpen { Mark::Kept } else { Mark::Shut }, lod, see)
    }
    fn all() -> impl Iterator<Item = Auto> {
        MODELS.into_iter().flat_map(|model| STATES.into_iter().flat_map(move |state| (0..8).map(move |k| Auto { at: [k * 7, 9, k * 13], model, state, paint: k as u8, along: k & 1 == 0, flip: k & 2 == 0, yaw: 0 })))
    }

    /// Закрытая машина не выходит из своих клеток, а кузов достаёт до верха занятых.
    #[test]
    fn car_fits_its_cells() {
        for a in all() {
            let (w, d) = a.size();
            let top = *a.model.profile().iter().max().unwrap() as f32;
            let gap = if matches!(a.state, State::DoorOpen | State::TrunkOpen) { 1.4 } else { 0.12 };
            for (lod, see) in [Lod::Far, Lod::Plain, Lod::Full, Lod::Rich].into_iter().flat_map(|l| [(l, false), (l, true)]) {
                let p: Vec<V3> = seen(&a, lod, see).iter().flat_map(|q| q.at).collect();
                let far = p.iter().find(|p| !((-gap..=w as f32 + gap).contains(&p[0]) && (-gap..=d as f32 + gap).contains(&p[2]) && (0.0..top + 0.5).contains(&p[1])));
                assert!(far.is_none(), "{a:?} {lod:?}: {far:?}");
                let hi = p.iter().map(|p| p[1]).fold(0.0, f32::max);
                assert!(hi > top - 0.85, "{a:?}: высота {hi}");
            }
        }
    }

    /// Лица смотрят наружу, чисел NaN нет, издали граней в несколько раз меньше. Открытых багажников в городе десятки, им дано больше.
    #[test]
    fn faces_and_budget() {
        let (mut most, mut glazed) = ([[0; 4]; 2], [0; 4]);
        for (a, see) in all().flat_map(|a| [(a, false), (a, true)]) {
            for (i, lod) in [Lod::Far, Lod::Plain, Lod::Full, Lod::Rich].into_iter().enumerate() {
                let v = seen(&a, lod, see);
                for q in &v {
                    assert!(q.at.iter().chain(&q.normal).flatten().all(|v| v.is_finite()));
                    let k = cross(sub(q.at[2], q.at[0]), sub(q.at[3], q.at[1]));
                    assert!(q.normal.iter().all(|m| dot(k, *m) >= -2e-2), "{a:?} {lod:?} {q:?}");
                }
                let m = &mut most[usize::from(a.state == State::TrunkOpen)][i];
                if see {
                    glazed[i] = glazed[i].max(v.len());
                    continue;
                }
                *m = v.len().max(*m);
            }
        }
        println!("граней не больше, издали, просто, вблизи, подробные: закрытые {:?}, с открытым багажником {:?}", most[0], most[1]);
        println!("с прозрачными стёклами {glazed:?}");
        let fits = |m: [usize; 4], top: [usize; 4]| (0..4).all(|i| m[i] < top[i]);
        assert!(fits(most[0], [160, 480, 700, 10500]) && fits(most[1], [160, 800, 950, 10500]), "{most:?}");
    }

    /// Стёкла одинаковы на всех ступенях: ни одного тёмного, и за ними есть салон. Выбитых и сгоревших нет нигде.
    #[test]
    fn windows_stay_clear() {
        for a in all() {
            let glass = |lod| seen(&a, lod, true).iter().filter(|q| q.layer == L::Glass).count();
            for lod in [Lod::Far, Lod::Plain, Lod::Full, Lod::Rich] {
                let v = seen(&a, lod, true);
                // У ближней ступени этот слой только на зеркалах.
                assert!(lod == Lod::Rich || v.iter().all(|q| q.layer != L::CarGlass), "{a:?} {lod:?}");
                assert_eq!(glass(lod) > 0, a.model == Model::Bus || a.state != State::Burnt, "{a:?} {lod:?}");
                assert!(a.model == Model::Bus || v.iter().any(|q| q.gain < 1.0), "{a:?} {lod:?}");
                // Лист краски на высоте подоконника закрыл бы салон сверху: у середины машины на уровне пояса сверху пусто.
                let b = body(a.model);
                if a.model != Model::Bus && a.along && !a.flip && a.state == State::Whole {
                    let (x, z) = (a.model.wide() as f32 / 2.0, (b.low[1] + b.low[2]) / 2.0);
                    let over = |q: &&Quad| {
                        let side = |k: usize, f: fn(f32, f32) -> f32| q.at.iter().map(|p| p[k]).reduce(f).unwrap();
                        q.gain == 1.0 && q.normal[0][1] > 0.7 && side(0, f32::min) <= x && side(0, f32::max) >= x && side(2, f32::min) < z && side(2, f32::max) > z && side(1, f32::max) < b.roof - 0.1
                    };
                    assert!(!v.iter().any(|q| over(&q)), "{a:?} {lod:?} {:?}", v.iter().find(over));
                }
            }
        }
    }

    /// Сквозь открытые двери фургона, скорой и минибуса видно нутро: поперёк проёма у самых дверей ничего нет.
    #[test]
    fn doors_open_onto_space() {
        for a in all().filter(|a| roomy(a.model) && a.state == State::TrunkOpen && a.along && !a.flip) {
            for lod in [Lod::Plain, Lod::Full, Lod::Rich] {
                let x = a.size().0 as f32 / 2.0;
                let shut = car(&a, lod).into_iter().find(|q| {
                    let side = |k: usize, f: fn(f32, f32) -> f32| q.at.iter().map(|p| p[k]).reduce(f).unwrap();
                    q.normal[0][2].abs() > 0.85 && side(2, f32::max) < 0.3 && side(2, f32::min) > 0.0 && side(0, f32::min) < x - 0.2 && side(0, f32::max) > x + 0.2 && side(1, f32::max) > 1.15 && side(1, f32::min) < 1.95
                });
                assert!(shut.is_none(), "{a:?} {lod:?}: {shut:?}");
            }
        }
    }

    /// Автобус целиком в своих клетках, лица смотрят наружу, в салоне и в проёмах дверей на высоте человека пусто.
    #[test]
    fn bus_is_hollow() {
        for (along, flip) in [(true, false), (true, true), (false, false), (false, true)] {
            let a = Auto { at: [0, 9, 0], model: Model::Bus, state: State::Whole, paint: 1, along, flip, yaw: 0 };
            let (w, d) = a.size();
            for (lod, most) in [(Lod::Far, 160), (Lod::Plain, 1100), (Lod::Full, 1300), (Lod::Rich, 6000)] {
                let v = car(&a, lod);
                assert!(v.len() < most, "{lod:?}: {}", v.len());
                for q in &v {
                    let k = cross(sub(q.at[2], q.at[0]), sub(q.at[3], q.at[1]));
                    assert!(q.normal.iter().all(|m| dot(k, *m) >= -2e-2), "{lod:?} {q:?}");
                    assert!(q.at.iter().all(|p| (-0.12..=w as f32 + 0.12).contains(&p[0]) && (-0.12..=d as f32 + 0.12).contains(&p[2]) && (0.0..3.0).contains(&p[1])), "{lod:?} {q:?}");
                }
            }
            // Середина прохода и оба дверных проёма.
            let v = car(&a, Lod::Full);
            let free = (1..9).map(|l| a.cell(1, l, 1)).chain(citygen::BUS_DOORS.map(|l| a.cell(0, l, 1)));
            for c in free {
                let mid = [c[0] as f32 + 0.5, 1.4, c[2] as f32 + 0.5];
                assert!(v.iter().all(|q| (0..3).any(|i| q.at.iter().all(|p| p[i] < mid[i] - 0.2) || q.at.iter().all(|p| p[i] > mid[i] + 0.2))), "{along} {flip} {c:?}");
            }
        }
    }

    /// Силуэты моделей различаются даже издали. Полиция и скорая стоят на чужих кузовах, у них своя окраска.
    #[test]
    fn models_differ() {
        let line = |m: Model| {
            let v = car(&Auto { at: [0, 9, 0], model: m, state: State::Whole, paint: 0, along: true, flip: false, yaw: 0 }, Lod::Far);
            let top = |z: f32| v.iter().flat_map(|q| q.at).filter(|p| (p[2] - z).abs() < 0.8).map(|p| (p[1] * 20.0) as i32).max();
            (0..7).map(|z| top(z as f32 + 0.5)).collect::<Vec<_>>()
        };
        let set: std::collections::BTreeSet<_> = MODELS.into_iter().filter(|m| !matches!(m, Model::Police | Model::Ambulance)).map(line).collect();
        assert_eq!(set.len(), 9);
        for m in [Model::Police, Model::Ambulance] {
            let v = car(&Auto { at: [0, 9, 0], model: m, state: State::Whole, paint: 4, along: true, flip: false, yaw: 0 }, Lod::Far);
            assert!(v.iter().filter(|q| q.layer == L::Livery).count() >= 2);
        }
    }

    /// Надпись не зеркальная: на обоих бортах слева направо, как смотрит прохожий.
    #[test]
    fn signs_read_left_to_right() {
        for a in all().filter(|a| a.state == State::Whole) {
            for q in car(&a, Lod::Full).iter().filter(|q| q.layer == L::Livery) {
                // Куда растёт u и куда вниз растёт v: их произведение смотрит внутрь борта.
                let k = (1..4).map(|i| (sub(q.at[i], q.at[0]), q.uv[i][0] - q.uv[0][0], q.uv[i][1] - q.uv[0][1]));
                let along = k.clone().find(|k| k.1.abs() > 1e-4 && k.2.abs() < 1e-6).unwrap();
                let down = k.clone().find(|k| k.2.abs() > 1e-6 && k.1.abs() < 1e-6).unwrap();
                let (u, v) = (along.0.map(|x| x * along.1.signum()), down.0.map(|x| x * down.2.signum()));
                assert!(v[1] < 0.0 && dot(cross(u, v), q.normal[0]) < 0.0, "{a:?}");
            }
        }
    }
}
