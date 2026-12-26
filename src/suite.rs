//! Мебель по стилю квартиры: мягкая, спальная, столовая. Формы свои у каждого стиля, цвета берутся из набора хозяев.
//! Предмет чертится спиной к стене z = 0, лицом к z = 1, как и в `home`.
use super::*;
use crate::taste::{Look, Owner};

/// Во что одета мебель комнаты.
#[derive(Clone, Copy)]
pub struct Dress {
    /// None — казённая мебель и та, что вне квартир.
    pub look: Option<Look>,
    pub wood: Ink,
    pub pale: Ink,
    pub cloth: Ink,
    pub second: Ink,
    pub front: Ink,
    pub top: Ink,
    pub metal: Ink,
    /// Плитка ванной.
    pub tile: Ink,
    /// Число квартиры и число комнаты: по ним выбирают форму.
    pub home: u32,
    pub set: u32,
}
impl Dress {
    pub fn new(owner: Option<Owner>, set: u32) -> Self {
        let Some(o) = owner else {
            let wood = [L::VeneerD, L::Veneer, L::WoodD][set as usize % 3];
            return Dress {
                look: None,
                wood: Ink::Tex(wood),
                pale: Ink::Tex(L::Veneer),
                cloth: Ink::Tex([L::Sofa, L::SofaB, L::SofaC][set as usize % 3]),
                second: Ink::Tex(L::SofaC),
                front: Ink::Flat(WHITE),
                top: Ink::Tex(L::Ceiling),
                metal: Ink::Flat(CHROME),
                tile: Ink::Tex(L::TileW),
                home: 0,
                set,
            };
        };
        let s = o.set();
        // Гарнитур в комнате один, но в разных комнатах корпус и ткани меняются местами.
        let swap = set & 3 == 0 && o.look != Look::Sleek;
        let (wood, pale) = if swap { (s.pale, s.wood) } else { (s.wood, s.pale) };
        let (cloth, second) = if set >> 2 & 3 == 0 { (s.second, s.cloth) } else { (s.cloth, s.second) };
        Dress { look: Some(o.look), wood: wood.ink(), pale: pale.ink(), cloth: cloth.ink(), second: second.ink(), front: s.front.ink(), top: s.top.ink(), metal: Ink::Flat(s.metal), tile: s.bath.ink(), home: o.key >> 7, set }
    }
    /// Цвет посуды на открытых полках.
    pub fn second_plate(&self, h: u32) -> Ink {
        Ink::Flat([WHITE, CREAM, SKY, WHITE][(h >> 6) as usize & 3])
    }
}

/// Мебель издали и на простом наборе — бруски. Здесь брусок с материалом l красится под хозяев.
pub fn clad(o: Owner, b: B, l: L) -> Option<Coat> {
    let s = o.set();
    let made = matches!(b, B::Bed | B::Sofa | B::Table | B::Chair | B::Tv | B::Cabinet | B::Wardrobe | B::Shelf | B::Armchair | B::Desk | B::Nightstand | B::Vanity | B::Sink);
    match l {
        _ if !made => None,
        L::Sofa | L::SofaB | L::SofaC => Some(s.cloth),
        L::Blanket | L::BlanketB | L::BlanketC => Some(s.second),
        L::Wood | L::WoodD | L::Veneer | L::VeneerD => Some(s.wood),
        L::Ceiling => Some(s.top),
        // Нарисованные дверцы коричневые: на крашеном шкафу вместо них филёнка.
        L::WardrobeFront | L::CabinetFront if s.wood.dye > 0 => Some(Coat { layer: L::PanelLow, dye: s.wood.dye }),
        _ => None,
    }
}

/// Труба по точкам.
pub fn pipe(k: &mut Kit, p: &[V3], r: f32, n: usize, ink: Ink) {
    p.windows(2).for_each(|q| k.rod(q[0], q[1], r, n, ink));
}
/// Набивная подушка: грани гнутся по кругу, а не срезаны фаской.
pub fn pad(k: &mut Kit, lo: V3, hi: V3, power: f32, ink: Ink, skip: u8) {
    let n = if k.fine { 7 } else { 4 };
    let mid: V3 = std::array::from_fn(|i| (lo[i] + hi[i]) / 2.0);
    let half: V3 = std::array::from_fn(|i| (hi[i] - lo[i]) / 2.0);
    let thin = (0..3).min_by(|a, b| half[*a].total_cmp(&half[*b])).unwrap_or(1);
    let point = |q: V3| -> (V3, V3) {
        let len = q.iter().map(|v| v.abs().powf(power)).sum::<f32>().powf(1.0 / power);
        let q = q.map(|v| v / len);
        let puff = 1.0 + 0.10 * (0..3).filter(|i| *i != thin).map(|i| 1.0 - q[i] * q[i]).product::<f32>();
        let at = std::array::from_fn(|i| mid[i] + half[i] * q[i] * if i == thin { puff } else { 1.0 });
        (at, unit(std::array::from_fn(|i| q[i].signum() * q[i].abs().powf(power - 1.0) / half[i])))
    };
    for axis in 0..3 {
        for s in 0..2 {
            if skip >> (axis * 2 + s) & 1 == 1 {
                continue;
            }
            let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
            let step = |i: usize| (i as f32 / n as f32 * std::f32::consts::PI - std::f32::consts::FRAC_PI_2).sin();
            let g = |i: usize, j: usize| {
                let mut q = [0.0; 3];
                (q[axis], q[u], q[v]) = (1.0 - 2.0 * s as f32, step(i), step(j));
                point(q)
            };
            for i in 0..n {
                for j in 0..n {
                    let q = [g(i, j), g(i + 1, j), g(i + 1, j + 1), g(i, j + 1)];
                    k.put(q.map(|v| v.0), q.map(|v| v.1), ink);
                }
            }
        }
    }
}
/// Маленькая декоративная подушка, прислонённая к спинке. a — на сколько четвертей градусной сетки она завалилась.
fn toss(k: &mut Kit, [x, y, z]: V3, size: f32, tilt: f32, ink: Ink) {
    let (s, c) = tilt.sin_cos();
    let n = if k.fine { 6 } else { 4 };
    // Плоскость подушки откинута назад.
    let (up, back) = (0.94, 0.34);
    for side in [1.0f32, -1.0] {
        let rows: Vec<Vec<V3>> = (0..=n).map(|i| {
            let v = i as f32 / n as f32 * 2.0 - 1.0;
            (0..=n).map(|j| {
                let u = j as f32 / n as f32 * 2.0 - 1.0;
                let h = ((1.0 - u.powi(4)) * (1.0 - v.powi(4))).max(0.0).sqrt() * 0.32;
                let (a, b) = (u * (1.0 - 0.10 * (1.0 - v * v)), v * (1.0 - 0.10 * (1.0 - u * u)));
                let (a, b, h) = ((a * c - b * s) * size, (a * s + b * c) * size, h * size * side);
                [x + a, y + size + b * up + h * back, z - b * back + h * up]
            }).collect()
        }).collect();
        k.skin(&rows, Out::To([0.0, back * side, up * side]), ink);
    }
}
/// Плед, перекинутый через край на высоте y: лежит на сиденье и свисает спереди.
fn throw(k: &mut Kit, x: [f32; 2], y: f32, z: [f32; 2], drop: f32, ink: Ink, seed: u32) {
    let s = (seed & 31) as f32;
    let line = [(z[0], 0.0), (z[0] + (z[1] - z[0]) * 0.5, 0.008), (z[1] - 0.03, 0.004), (z[1] + 0.012, -0.03), (z[1] + 0.02, -drop * 0.6), (z[1] + 0.014, -drop)];
    let rows: Vec<Vec<V3>> = line.iter().map(|&(z, h)| {
        (0..=6).map(|j| {
            let t = j as f32 / 6.0;
            let fold = (t * 13.0 + s + z * 6.0).sin() * 0.007;
            [x[0] + (x[1] - x[0]) * t, y + h + 0.012 + if h > -0.02 { fold } else { fold * 0.4 }, z + if h < -0.02 { fold } else { 0.0 }]
        }).collect()
    }).collect();
    k.skin(&rows, Out::To([0.0, 1.0, 1.0]), ink);
}
/// Стёганая на пуговицах поверхность: x вправо, t снизу вверх по линии profile (y, z).
fn tufted(k: &mut Kit, x: [f32; 2], line: &[(f32, f32)], rows: usize, cols: usize, ink: Ink, stud: Ink) {
    let sub = if k.fine { 4 } else { 3 };
    let (n, m) = (rows * sub, cols * sub);
    let at = |t: f32| -> (f32, f32, f32, f32) {
        let f = (t * (line.len() - 1) as f32).clamp(0.0, line.len() as f32 - 1.001);
        let (i, q) = (f as usize, f.fract());
        let (a, b) = (line[i], line[i + 1]);
        let (dy, dz) = (b.0 - a.0, b.1 - a.1);
        let l = dy.hypot(dz).max(1e-4);
        // Наружу: вперёд и поперёк линии.
        (a.0 + dy * q, a.1 + dz * q, -dz / l, dy / l)
    };
    let deep = |t: f32, u: f32| {
        // Ромбы: пуговица в каждом узле шахматной сетки.
        let (a, b) = (t * rows as f32, u * cols as f32);
        let d = ((a + b) * std::f32::consts::PI * 0.5).sin().abs().min(((a - b) * std::f32::consts::PI * 0.5).sin().abs());
        0.034 * d.powf(0.55)
    };
    let grid: Vec<Vec<V3>> = (0..=n).map(|i| {
        let t = i as f32 / n as f32;
        let (y, z, ny, nz) = at(t);
        (0..=m).map(|j| {
            let u = j as f32 / m as f32;
            let h = deep(t, u);
            [x[0] + (x[1] - x[0]) * u, y + ny * h, z + nz * h]
        }).collect()
    }).collect();
    k.skin(&grid, Out::To([0.0, 0.3, 1.0]), ink);
    for i in 1..rows {
        for j in 0..=cols {
            if (i + j) % 2 != 0 || j == 0 || j == cols {
                continue;
            }
            let (y, z, ny, nz) = at(i as f32 / rows as f32);
            let c = [x[0] + (x[1] - x[0]) * j as f32 / cols as f32, y + ny * 0.008, z + nz * 0.008];
            k.lathe(c[0], c[2], &[(0.0, c[1] - 0.011), (0.011, c[1]), (0.0, c[1] + 0.011)], 6, stud);
        }
    }
}
/// Точёная ножка от пола до y.
pub fn turned(k: &mut Kit, x: f32, z: f32, y: f32, r: f32, ink: Ink) {
    let n = if k.fine { 12 } else { 8 };
    k.lathe(x, z, &[(r * 0.55, 0.0), (r * 0.70, y * 0.08), (r * 0.45, y * 0.16), (r * 0.80, y * 0.55), (r, y * 0.78), (r * 0.55, y * 0.86), (r, y * 0.94), (r, y)], n, ink);
}

/// Диван, одна клетка. l и r — свободные края: там подлокотник.
pub fn sofa(k: &mut Kit, d: &Dress, l: bool, r: bool, own: u32) -> bool {
    let Some(look) = d.look else { return false };
    let (x0, x1) = (if l { 0.16 } else { 0.0 }, if r { 0.84 } else { 1.0 });
    let side = if r { 0 } else { RIGHT } | if l { 0 } else { LEFT };
    let ends = [(l, 0.0f32, 1.0f32), (r, 1.0, -1.0)];
    match (look, d.home % 3) {
        (Look::Euro, _) => {
            // Кожаный, пухлый: сиденье в два яруса, валик под голову, подлокотники как подушки.
            k.soft([if l { 0.03 } else { 0.0 }, 0.05, 0.08], [if r { 0.97 } else { 1.0 }, 0.26, 0.90], 0.02, d.cloth, side | DOWN);
            pad(k, [x0, 0.22, 0.22], [x1, 0.44, 0.97], 5.0, d.cloth, DOWN);
            pad(k, [x0, 0.40, 0.06], [x1, 0.80, 0.34], 4.0, d.cloth, 0);
            pad(k, [x0 + 0.01, 0.70, 0.02], [x1 - 0.01, 0.95, 0.29], 3.0, d.cloth, 0);
            for (on, x, s) in ends {
                if on {
                    let (a, b) = (x + s * 0.0, x + s * 0.22);
                    pad(k, [a.min(b), 0.05, 0.05], [a.max(b), 0.50, 0.95], 6.0, d.cloth, DOWN);
                    pad(k, [a.min(b) - 0.005, 0.42, 0.03], [a.max(b) + 0.015, 0.64, 0.98], 3.0, d.cloth, 0);
                }
            }
            if own & 3 == 0 {
                toss(k, [0.5, 0.42, 0.50], 0.17, 0.25, d.second);
            }
        }
        (Look::Nordic, f) => {
            // Лёгкий: деревянная рама на конусных ножках, тонкие подлокотники, съёмные подушки с кантом.
            let y = 0.24;
            k.soft([if l { 0.02 } else { 0.0 }, y - 0.05, 0.08], [if r { 0.98 } else { 1.0 }, y, 0.88], 0.012, d.wood, side);
            pad(k, [x0 - if l { 0.06 } else { 0.0 }, y, 0.20], [x1 + if r { 0.06 } else { 0.0 }, y + 0.18, 0.92], 7.0, d.cloth, DOWN);
            pad(k, [x0 - if l { 0.05 } else { -0.01 }, y + 0.13, 0.06], [x1 + if r { 0.05 } else { -0.01 }, 0.86, 0.28], 5.0, d.cloth, 0);
            for (on, x, s) in ends {
                if !on {
                    continue;
                }
                for z in [0.14, 0.80] {
                    k.cone([x + s * 0.05, 0.0, z + (z - 0.47) * 0.10], [x + s * 0.09, y - 0.04, z], 0.013, 0.024, 8, d.wood);
                }
                if f == 0 {
                    // Открытый деревянный подлокотник.
                    for z in [0.14, 0.82] {
                        k.rod([x + s * 0.045, y - 0.03, z], [x + s * 0.045, 0.58, z], 0.018, 7, d.wood);
                    }
                    k.soft([(x + s * 0.01).min(x + s * 0.09), 0.57, 0.08], [(x + s * 0.01).max(x + s * 0.09), 0.605, 0.90], 0.014, d.wood, 0);
                } else {
                    let (a, b) = (x + s * 0.01, x + s * 0.105);
                    pad(k, [a.min(b), y - 0.03, 0.05], [a.max(b), 0.60, 0.92], 7.0, d.cloth, 0);
                }
            }
            if l || own & 1 == 0 {
                toss(k, [if l { 0.34 } else { 0.62 }, 0.42, 0.42], 0.18, if own & 2 == 0 { 0.7 } else { 0.1 }, d.second);
            }
            if r && f != 2 {
                throw(k, [0.38, 0.74], y + 0.185, [0.36, 0.92], 0.30, d.second, own);
            }
        }
        (Look::Loft, _) => {
            // Низкий и глубокий: прямые кожаные подушки, рама и полозья из квадратной трубы.
            let y = 0.20;
            let (a, b) = (if l { 0.03 } else { 0.0 }, if r { 0.97 } else { 1.0 });
            for z in [0.10, 0.88] {
                k.slab([a, y - 0.03, z - 0.015], [b, y, z + 0.015], d.metal, side);
            }
            k.slab([a, y, 0.08], [b, y + 0.035, 0.90], d.wood, side);
            pad(k, [x0 - if l { 0.02 } else { 0.0 }, y + 0.03, 0.24], [x1 + if r { 0.02 } else { 0.0 }, y + 0.21, 0.94], 9.0, d.cloth, DOWN);
            pad(k, [x0 - if l { 0.02 } else { 0.0 }, y + 0.16, 0.07], [x1 + if r { 0.02 } else { 0.0 }, 0.80, 0.29], 7.0, d.cloth, 0);
            for (on, x, s) in ends {
                if on {
                    let (p, q) = (x + s * 0.02, x + s * 0.15);
                    pad(k, [p.min(q), y + 0.03, 0.06], [p.max(q), 0.60, 0.93], 8.0, d.cloth, DOWN);
                    let f = x + s * 0.06;
                    pipe(k, &[[f, y - 0.015, 0.10], [f, 0.012, 0.10], [f, 0.012, 0.88], [f, y - 0.015, 0.88]], 0.013, 4, d.metal);
                }
            }
            if l {
                toss(k, [0.36, 0.40, 0.44], 0.17, 0.5, d.second);
            }
            if r && own & 1 == 0 {
                throw(k, [0.30, 0.78], y + 0.215, [0.34, 0.94], 0.24, d.second, own);
            }
        }
        (Look::Classic, f) => {
            // Стёганый: спинка на пуговицах, подлокотники завитком той же высоты, латунные гвозди.
            let stud = Ink::Flat(BRASS);
            let (a, b) = (if l { 0.06 } else { 0.0 }, if r { 0.94 } else { 1.0 });
            k.soft([a, 0.13, 0.08], [b, 0.30, 0.90], 0.015, d.cloth, side);
            pad(k, [x0 + 0.02 * f32::from(u8::from(l)), 0.28, 0.24], [x1 - 0.02 * f32::from(u8::from(r)), 0.46, 0.93], 6.0, d.cloth, DOWN);
            tufted(k, [x0, x1], &[(0.42, 0.27), (0.58, 0.25), (0.72, 0.20), (0.80, 0.15)], 4, 4, d.cloth, stud);
            // Завиток по верху спинки.
            k.rod([x0, 0.80, 0.10], [x1, 0.80, 0.10], 0.075, if k.fine { 14 } else { 9 }, d.cloth);
            k.slab([x0, 0.28, 0.02], [x1, 0.80, 0.10], d.cloth, TOP | FRONT);
            for (on, x, s) in ends {
                if !on {
                    continue;
                }
                let (p, q) = (x + s * 0.03, x + s * 0.17);
                k.soft([p.min(q), 0.13, 0.03], [p.max(q), 0.76, 0.90], 0.03, d.cloth, DOWN | TOP);
                let c = x + s * 0.095;
                k.rod([c, 0.77, 0.03], [c, 0.77, 0.92], 0.085, if k.fine { 14 } else { 10 }, d.cloth);
                disc_z(k, [c, 0.77, 0.921], 0.082, d.cloth);
                disc_z(k, [c, 0.77, 0.924], 0.022, stud);
                // Ряд гвоздей по переднему краю.
                for i in 0..9 {
                    let y = 0.17 + i as f32 * 0.062;
                    k.lathe(x + s * 0.055, 0.905, &[(0.0, y - 0.008), (0.008, y), (0.0, y + 0.008)], 5, stud);
                }
                for z in [0.12, 0.82] {
                    turned(k, x + s * 0.10, z, 0.14, 0.04, d.wood);
                }
            }
            if f != 0 && (l || own & 1 == 0) {
                toss(k, [if l { 0.36 } else { 0.55 }, 0.44, 0.46], 0.16, 0.75, d.second);
            }
        }
        (Look::Sleek, f) => {
            // Низкий остров: широкое основание парит над цоколем, спинка ниже плеч.
            let (a, b) = (if l { 0.01 } else { 0.0 }, if r { 0.99 } else { 1.0 });
            k.slab([a + 0.06 * f32::from(u8::from(l)), 0.0, 0.12], [b - 0.06 * f32::from(u8::from(r)), 0.07, 0.84], Ink::Flat(BLACK), side | TOP | DOWN);
            k.soft([a, 0.07, 0.04], [b, 0.21, 0.97], 0.02, d.cloth, side);
            let (p, q) = (if l && f != 1 { 0.23 } else { a }, if r { 0.77 } else { b });
            pad(k, [p, 0.19, 0.28], [q, 0.40, 0.98], 9.0, d.cloth, DOWN);
            pad(k, [p, 0.34, 0.05], [q, 0.72, 0.33], 6.0, d.cloth, 0);
            for (on, x, s) in ends {
                // С одной стороны вместо подлокотника открытый край.
                if on && !(f == 1 && s > 0.0) {
                    let (p, q) = (x + s * 0.01, x + s * 0.23);
                    pad(k, [p.min(q), 0.18, 0.04], [p.max(q), 0.54, 0.98], 9.0, d.cloth, DOWN);
                }
            }
            if r {
                toss(k, [0.56, 0.38, 0.48], 0.17, 0.0, d.second);
                toss(k, [0.40, 0.38, 0.52], 0.13, 0.4, d.pale);
            }
        }
        (Look::Rural, 0 | 1) => {
            // Лавка со спинкой из балясин, сверху тюфяк в клетку.
            let y = 0.36;
            k.soft([0.0, y, 0.10], [1.0, y + 0.045, 0.86], 0.012, d.wood, side);
            pad(k, [0.02, y + 0.04, 0.14], [0.98, y + 0.13, 0.85], 6.0, d.cloth, DOWN);
            k.soft([0.0, 0.90, 0.05], [1.0, 0.98, 0.09], 0.014, d.wood, side);
            k.soft([0.0, 0.50, 0.085], [1.0, 0.55, 0.115], 0.011, d.wood, side);
            for i in 0..6 {
                let x = 0.09 + i as f32 * 0.165;
                k.cone([x, 0.54, 0.10], [x, 0.91, 0.07], 0.012, 0.012, 7, d.wood);
            }
            for (on, x, s) in ends {
                if on {
                    let c = x + s * 0.05;
                    for z in [0.13, 0.80] {
                        turned(k, c, z, y, 0.034, d.wood);
                    }
                    k.rod([c, y, 0.10], [c, 0.96, 0.07], 0.024, 7, d.wood);
                    k.cone([c, y + 0.04, 0.80], [c, 0.60, 0.80], 0.020, 0.024, 7, d.wood);
                    k.soft([(c - 0.035).min(c + 0.035), 0.60, 0.08], [c + 0.035, 0.635, 0.88], 0.013, d.wood, 0);
                }
            }
            if l {
                toss(k, [0.34, y + 0.12, 0.34], 0.18, 0.1, d.second);
            }
        }
        (Look::Granny, 0) => {
            // Диван-книжка: полированные боковины, ящик, салфетка на спинке.
            k.slab([0.0, 0.10, 0.10], [1.0, 0.27, 0.88], d.wood, side);
            pad(k, [x0 - if l { 0.08 } else { 0.0 }, 0.26, 0.20], [x1 + if r { 0.08 } else { 0.0 }, 0.44, 0.93], 7.0, d.cloth, DOWN);
            let row = |y: f32, z: f32| vec![[x0 - if l { 0.08 } else { 0.0 }, y, z], [0.5, y, z + 0.012], [x1 + if r { 0.08 } else { 0.0 }, y, z]];
            k.skin(&[row(0.42, 0.25), row(0.60, 0.25), row(0.80, 0.19), row(0.90, 0.13), row(0.92, 0.05), row(0.88, 0.02)], Out::To([0.0, 0.4, 1.0]), d.cloth);
            for (on, x, s) in ends {
                if on {
                    let (p, q) = (x + s * 0.01, x + s * 0.055);
                    k.soft([p.min(q), 0.0, 0.03], [p.max(q), 0.60, 0.92], 0.012, d.wood, DOWN);
                    k.soft([(x + s * 0.0).min(x + s * 0.09), 0.59, 0.02], [(x + s * 0.0).max(x + s * 0.09), 0.62, 0.94], 0.012, d.wood, 0);
                }
            }
            if own & 1 == 0 {
                doily(k, [0.30, 0.70], &[(0.93, 0.06), (0.915, 0.14), (0.80, 0.205), (0.66, 0.255)]);
            }
            if l {
                toss(k, [0.30, 0.42, 0.42], 0.17, 0.78, d.second);
            }
        }
        _ => return false,
    }
    true
}
/// Кружевная салфетка: полотно по линии (y, z) сверху вниз, нижний край зубцами.
fn doily(k: &mut Kit, x: [f32; 2], line: &[(f32, f32)]) {
    let n = 8;
    let rows: Vec<Vec<V3>> = line.iter().enumerate().map(|(i, &(y, z))| {
        (0..=n).map(|j| {
            let t = j as f32 / n as f32;
            let dip = if i + 1 == line.len() { (1.0 - (t * 2.0 - 1.0).abs()) * 0.07 + if j % 2 == 0 { 0.014 } else { 0.0 } } else { 0.0 };
            [x[0] + (x[1] - x[0]) * t, y - dip, z + 0.012 + dip * 0.3]
        }).collect()
    }).collect();
    k.skin(&rows, Out::To([0.0, 0.4, 1.0]), Ink::Dyed(L::Weave, SNOW));
}

/// Кресло.
pub fn armchair(k: &mut Kit, d: &Dress, own: u32) -> bool {
    let Some(look) = d.look else { return false };
    match look {
        Look::Euro => {
            k.soft([0.14, 0.05, 0.10], [0.86, 0.26, 0.88], 0.02, d.cloth, DOWN);
            pad(k, [0.24, 0.22, 0.22], [0.76, 0.46, 0.94], 5.0, d.cloth, DOWN);
            pad(k, [0.18, 0.40, 0.05], [0.82, 0.78, 0.34], 4.0, d.cloth, 0);
            pad(k, [0.20, 0.68, 0.02], [0.80, 0.96, 0.29], 3.0, d.cloth, 0);
            for x in [0.05, 0.73] {
                pad(k, [x, 0.05, 0.07], [x + 0.22, 0.50, 0.92], 6.0, d.cloth, DOWN);
                pad(k, [x - 0.01, 0.42, 0.05], [x + 0.23, 0.63, 0.95], 3.0, d.cloth, 0);
            }
        }
        Look::Nordic | Look::Granny if look == Look::Nordic || d.home & 1 == 0 => {
            // Раскладное с выгнутой деревянной рамой.
            for x in [0.15, 0.85] {
                pipe(k, &[[x, 0.0, 0.86], [x, 0.56, 0.80], [x, 0.60, 0.72], [x, 0.58, 0.30], [x, 0.46, 0.14], [x, 0.0, 0.06]], 0.021, 7, d.wood);
                k.soft([x - 0.034, 0.585, 0.24], [x + 0.034, 0.615, 0.84], 0.013, d.wood, 0);
                k.rod([x, 0.30, 0.12], [x, 0.36, 0.83], 0.016, 6, d.wood);
            }
            for (y, z) in [(0.355, 0.82), (0.31, 0.14)] {
                k.rod([0.15, y, z], [0.85, y, z], 0.014, 6, d.wood);
            }
            pad(k, [0.19, 0.33, 0.20], [0.81, 0.47, 0.90], 6.0, d.cloth, 0);
            // Спинка откинута: ряды от сиденья к затылку.
            let row = |y: f32, z: f32, w: f32| -> Vec<V3> { (0..=6).map(|i| { let u = i as f32 / 3.0 - 1.0; [0.5 + u * w, y, z + 0.05 * (1.0 - u.powi(4))] }).collect() };
            k.skin(&[row(0.42, 0.27, 0.30), row(0.60, 0.22, 0.31), row(0.82, 0.13, 0.31), row(0.97, 0.06, 0.29), row(1.00, 0.02, 0.27)], Out::To([0.0, 0.3, 1.0]), d.cloth);
            k.skin(&[row(0.42, 0.10, 0.30), row(0.97, -0.05, 0.29), row(1.00, -0.02, 0.27)], Out::To([0.0, 0.0, -1.0]), d.cloth);
            if own & 1 == 0 {
                toss(k, [0.5, 0.45, 0.36], 0.15, 0.1, d.second);
            }
        }
        Look::Loft => {
            // Кожаный мешок на раме из прута.
            for x in [0.14, 0.86] {
                pipe(k, &[[x, 0.012, 0.12], [x, 0.012, 0.86], [x, 0.56, 0.90], [x, 0.60, 0.30], [x, 0.012, 0.12]], 0.013, 5, d.metal);
            }
            k.rod([0.14, 0.012, 0.86], [0.86, 0.012, 0.86], 0.013, 5, d.metal);
            k.rod([0.14, 0.58, 0.60], [0.14, 0.58, 0.62], 0.013, 5, d.metal);
            pad(k, [0.17, 0.26, 0.20], [0.83, 0.44, 0.92], 5.0, d.cloth, 0);
            let row = |y: f32, z: f32| -> Vec<V3> { (0..=6).map(|i| { let u = i as f32 / 3.0 - 1.0; [0.5 + u * 0.33, y, z + 0.06 * (1.0 - u.powi(4))] }).collect() };
            k.skin(&[row(0.36, 0.30), row(0.62, 0.22), row(0.86, 0.10), row(0.90, 0.05)], Out::To([0.0, 0.3, 1.0]), d.cloth);
            k.skin(&[row(0.36, 0.14), row(0.86, 0.0), row(0.90, 0.05)], Out::To([0.0, 0.0, -1.0]), d.cloth);
            for y in [0.50, 0.70] {
                k.rod([0.18, y, 0.28 - (y - 0.36) * 0.36], [0.82, y, 0.28 - (y - 0.36) * 0.36], 0.007, 4, Ink::Flat(DARK));
            }
        }
        Look::Classic => {
            // Вольтеровское: высокая стёганая спинка с ушами.
            k.soft([0.14, 0.16, 0.12], [0.86, 0.32, 0.84], 0.02, d.cloth, 0);
            pad(k, [0.22, 0.30, 0.22], [0.78, 0.46, 0.88], 5.0, d.cloth, DOWN);
            tufted(k, [0.20, 0.80], &[(0.44, 0.27), (0.66, 0.24), (0.90, 0.18), (1.08, 0.11)], 6, 4, d.cloth, Ink::Flat(BRASS));
            k.slab([0.18, 0.30, 0.04], [0.82, 1.07, 0.12], d.cloth, FRONT);
            pipe(k, &[[0.18, 1.02, 0.12], [0.30, 1.10, 0.10], [0.5, 1.13, 0.10], [0.70, 1.10, 0.10], [0.82, 1.02, 0.12]], 0.035, 8, d.cloth);
            for (x, s) in [(0.12, 1.0), (0.88, -1.0f32)] {
                pad(k, [(x - 0.055f32).min(x + 0.055), 0.16, 0.10], [x + 0.055, 0.62, 0.84], 5.0, d.cloth, DOWN);
                k.rod([x, 0.62, 0.14], [x, 0.62, 0.86], 0.062, 10, d.cloth);
                disc_z(k, [x, 0.62, 0.861], 0.060, d.cloth);
                disc_z(k, [x, 0.62, 0.864], 0.018, Ink::Flat(BRASS));
                // Ухо.
                k.soft([(x + s * 0.02).min(x + s * 0.08), 0.62, 0.06], [(x + s * 0.02).max(x + s * 0.08), 1.02, 0.34], 0.026, d.cloth, 0);
                for z in [0.16, 0.80] {
                    turned(k, x + s * 0.05, z, 0.17, 0.036, d.wood);
                }
            }
        }
        Look::Sleek => {
            // Скорлупа на крестовине.
            k.lathe(0.5, 0.52, &[(0.27, 0.0), (0.26, 0.012), (0.03, 0.022), (0.022, 0.24)], 20, d.metal);
            let ring = |r: f32, y: f32, back: f32| -> Vec<V3> {
                (0..=16).map(|i| {
                    let (s, c) = (i as f32 / 16.0 * TAU).sin_cos();
                    // Сзади и по бокам борт выше, впереди сходит на нет.
                    let rise = (0.5 - 0.5 * c).powf(0.8);
                    [0.5 + s * r, y + back * rise, 0.52 + c * r * 0.94]
                }).collect()
            };
            let c = [0.5, 0.55, 0.52];
            k.skin(&[ring(0.06, 0.24, 0.0), ring(0.28, 0.27, 0.02), ring(0.38, 0.38, 0.12), ring(0.41, 0.44, 0.40)], Out::From(c), d.cloth);
            k.skin(&[ring(0.41, 0.44, 0.40), ring(0.38, 0.46, 0.41), ring(0.35, 0.44, 0.38)], Out::To([0.0, 1.0, 0.0]), d.cloth);
            k.skin(&[ring(0.35, 0.44, 0.38), ring(0.32, 0.40, 0.08)], Out::Into(c), d.cloth);
            pad(k, [0.20, 0.30, 0.24], [0.80, 0.47, 0.86], 3.0, d.cloth, DOWN);
            toss(k, [0.5, 0.44, 0.38], 0.15, 0.2, d.second);
        }
        _ => return false,
    }
    true
}

/// Кровать на две клетки, изголовье у z = 0. Рядом может стоять вторая такая же: вместе они двуспальная.
/// twin: справа или слева впритык вторая половина.
pub fn bed(k: &mut Kit, d: &Dress, twin: [bool; 2], h: u32) -> bool {
    let Some(look) = d.look else { return false };
    let (l, r) = (!twin[0], !twin[1]);
    let (x0, x1) = (if l { 0.03 } else { 0.0 }, if r { 0.97 } else { 1.0 });
    let side = if r { 0 } else { RIGHT } | if l { 0 } else { LEFT };
    let sheet = [Ink::Dyed(L::Velvet, SNOW), Ink::Dyed(L::Velvet, IVORY), Ink::Dyed(L::Velvet, ICE), Ink::Tex(L::Sheet)][match look {
        Look::Shabby => 3,
        Look::Rural | Look::Granny => 1,
        _ => (d.home >> 3) as usize % 3,
    }];
    // Верх матраса.
    let top = match (look, d.home % 2) {
        (Look::Shabby, _) => {
            // Матрас на поддонах, скомканное одеяло.
            let w = Ink::Side(L::Wood);
            for i in 0..5 {
                let z = 0.06 + i as f32 * 0.42;
                k.slab([0.02, 0.10, z], [0.98, 0.13, z + 0.22], w, 0);
            }
            for x in [0.04, 0.46, 0.88] {
                k.slab([x, 0.0, 0.05], [x + 0.08, 0.10, 1.95], Ink::Tex(L::Wood), TOP | DOWN);
            }
            k.soft([0.03, 0.13, 0.05], [0.97, 0.29, 1.94], 0.045, Ink::Tex(L::Sheet), DOWN);
            blanket(k, (0.85, 1.90), 0.305, 0.15, Ink::Tex(cover(h)), h >> 5);
            pillow(k, [0.46, 0.27, 0.30], [0.30, 0.12, 0.18], 0.0);
            return true;
        }
        (Look::Granny | Look::Rural, 0) => return false,
        (Look::Granny, _) => {
            // Полированная: гладкие спинки со скруглёнными верхними углами.
            for (z, y) in [(0.02, 0.92), (1.92, 0.58)] {
                k.soft([x0, 0.16, z], [x1, y, z + 0.045], 0.018, d.wood, side);
                k.sheet([x0 + 0.06, 0.30], [x1 - 0.06, y - 0.07], z + 0.047, d.pale);
                for (on, x) in [(l, x0 + 0.05), (r, x1 - 0.05)] {
                    if on {
                        k.cone([x, 0.0, z + 0.022], [x, 0.17, z + 0.022], 0.016, 0.028, 7, d.wood);
                    }
                }
            }
            k.soft([x0, 0.20, 0.06], [x1, 0.34, 1.93], 0.01, d.wood, side | FRONT | BACK);
            0.50
        }
        (Look::Rural, _) => {
            // Точёные столбики с шишками.
            for (z, y) in [(0.05, 1.04), (1.92, 0.74)] {
                for (on, x) in [(l, 0.06), (r, 0.94)] {
                    if on {
                        k.lathe(x, z, &[(0.024, 0.0), (0.034, 0.10), (0.024, 0.20), (0.034, 0.28), (0.034, 0.40), (0.022, 0.46), (0.030, y - 0.14), (0.020, y - 0.10), (0.034, y - 0.05), (0.022, y - 0.01), (0.0, y + 0.01)], 9, d.wood);
                    }
                }
                k.soft([x0 + 0.02, y - 0.20, z - 0.016], [x1 - 0.02, y - 0.12, z + 0.016], 0.012, d.wood, LEFT | RIGHT);
                k.soft([x0 + 0.02, 0.38, z - 0.014], [x1 - 0.02, 0.45, z + 0.014], 0.011, d.wood, LEFT | RIGHT);
                for i in 0..5 {
                    let x = 0.18 + i as f32 * 0.16;
                    k.rod([x, 0.44, z], [x, y - 0.19, z], 0.011, 6, d.wood);
                }
            }
            k.soft([x0 + 0.01, 0.26, 0.06], [x1 - 0.01, 0.38, 1.92], 0.01, d.wood, side | FRONT | BACK);
            0.53
        }
        (Look::Euro, _) => {
            // Корпус из ДСП, глянцевое изголовье волной с хромом.
            k.soft([x0, 0.08, 0.06], [x1, 0.34, 1.96], 0.02, d.wood, side);
            k.slab([x0 + 0.05, 0.0, 0.12], [x1 - 0.05, 0.08, 1.88], Ink::Flat(BLACK), TOP | DOWN);
            let n = 8;
            let edge = |i: usize| { let x = x0 + (x1 - x0) * i as f32 / n as f32; let u = if l && r { x * 2.0 - 1.0 } else if l { x - 1.0 } else { x }; [x, 1.02 - 0.20 * u * u] };
            for i in 0..n {
                let (a, b) = (edge(i), edge(i + 1));
                k.put([[a[0], 0.30, 0.07], [b[0], 0.30, 0.07], [b[0], b[1], 0.07], [a[0], a[1], 0.07]], [[0.0, 0.0, 1.0]; 4], d.wood);
                k.rod([a[0], a[1], 0.045], [b[0], b[1], 0.045], 0.024, 7, d.metal);
            }
            k.slab([x0, 0.30, 0.02], [x1, 0.80, 0.068], d.wood, side | FRONT);
            0.50
        }
        (Look::Nordic, 0) => {
            // Берёзовый каркас, реечная спинка.
            for (on, x) in [(l, 0.06), (r, 0.94)] {
                if on {
                    k.cone([x, 0.0, 0.10], [x, 0.27, 0.13], 0.016, 0.026, 8, d.wood);
                    k.cone([x, 0.0, 1.90], [x, 0.27, 1.86], 0.016, 0.026, 8, d.wood);
                }
            }
            k.soft([x0, 0.22, 0.05], [x1, 0.32, 1.95], 0.014, d.wood, side);
            for i in 0..4 {
                k.soft([x0, 0.50 + i as f32 * 0.115, 0.045 - i as f32 * 0.008], [x1, 0.585 + i as f32 * 0.115, 0.07 - i as f32 * 0.008], 0.011, d.wood, side);
            }
            for (on, x) in [(l, 0.12), (r, 0.88)] {
                if on {
                    k.rod([x, 0.28, 0.05], [x, 0.92, 0.015], 0.018, 6, d.wood);
                }
            }
            0.50
        }
        (Look::Nordic, _) => {
            // Мягкое изголовье и ящики под матрасом.
            k.soft([x0, 0.02, 0.10], [x1, 0.32, 1.95], 0.014, d.wood, side);
            pad(k, [x0 - if l { 0.02 } else { 0.0 }, 0.30, 0.01], [x1 + if r { 0.02 } else { 0.0 }, 0.98, 0.13], 7.0, d.cloth, 0);
            for (on, x, s) in [(l, x0, -1.0f32), (r, x1, 1.0)] {
                for z in [0.24, 1.06] {
                    if on {
                        k.slab([(x + s * 0.012).min(x), 0.06, z], [(x + s * 0.012).max(x), 0.28, z + 0.74], d.pale, 0);
                        k.rod([x + s * 0.02, 0.19, z + 0.30], [x + s * 0.02, 0.19, z + 0.44], 0.007, 5, d.metal);
                    }
                }
            }
            0.50
        }
        (Look::Loft, f) => {
            // Стальная рама; изголовье — доски или труба.
            for (on, x) in [(l, 0.05), (r, 0.95)] {
                if on {
                    for (z, y) in [(0.06, 0.96), (1.94, 0.34)] {
                        k.slab([x - 0.02, 0.0, z - 0.02], [x + 0.02, y, z + 0.02], d.metal, DOWN);
                    }
                }
            }
            for z in [0.04, 1.92] {
                k.slab([x0, 0.27, z], [x1, 0.32, z + 0.04], d.metal, side);
            }
            for (on, x) in [(l, 0.035), (r, 0.935)] {
                if on {
                    k.slab([x, 0.27, 0.06], [x + 0.03, 0.32, 1.94], d.metal, FRONT | BACK);
                }
            }
            if f == 0 {
                for i in 0..4 {
                    k.soft([x0, 0.40 + i as f32 * 0.14, 0.028], [x1, 0.53 + i as f32 * 0.14, 0.055], 0.011, d.wood, side);
                }
            } else {
                k.slab([x0, 0.92, 0.04], [x1, 0.96, 0.08], d.metal, side);
                for i in 0..5 {
                    let x = 0.17 + i as f32 * 0.165;
                    k.rod([x, 0.30, 0.06], [x, 0.93, 0.06], 0.009, 5, d.metal);
                }
            }
            k.slab([x0 + 0.02, 0.30, 0.08], [x1 - 0.02, 0.325, 1.92], d.wood, side);
            0.50
        }
        (Look::Classic, _) => {
            // Высокое стёганое изголовье в резной раме, прикроватная скамья не влезает.
            k.soft([x0, 0.14, 0.08], [x1, 0.36, 1.96], 0.02, d.wood, side);
            k.soft([x0, 0.26, 1.955], [x1, 0.30, 1.975], 0.0, Ink::Flat(BRASS), side);
            for (on, x) in [(l, 0.09), (r, 0.91)] {
                if on {
                    turned(k, x, 0.16, 0.15, 0.045, d.wood);
                    turned(k, x, 1.88, 0.15, 0.045, d.wood);
                }
            }
            tufted(k, [x0 + if l { 0.05 } else { 0.0 }, x1 - if r { 0.05 } else { 0.0 }], &[(0.46, 0.075), (0.70, 0.075), (0.95, 0.07), (1.18, 0.06)], 6, 6, d.cloth, Ink::Flat(BRASS));
            k.slab([x0, 0.30, 0.02], [x1, 1.20, 0.07], d.wood, FRONT | side);
            k.soft([x0, 1.17, 0.01], [x1, 1.25, 0.11], 0.024, d.wood, side);
            for (on, x) in [(l, x0), (r, x1 - 0.06)] {
                if on {
                    k.soft([x, 0.14, 0.01], [x + 0.06, 1.22, 0.11], 0.018, d.wood, DOWN);
                    k.lathe(x + 0.03, 0.06, &[(0.0, 1.24), (0.032, 1.27), (0.030, 1.30), (0.0, 1.33)], 10, Ink::Flat(BRASS));
                }
            }
            0.55
        }
        (Look::Sleek, f) => {
            // Подиум шире матраса, парит; изголовье во всю стену рейкой или мягкими плитами.
            k.slab([x0 + if l { 0.09 } else { 0.0 }, 0.0, 0.14], [x1 - if r { 0.09 } else { 0.0 }, 0.12, 1.82], Ink::Flat(BLACK), side | TOP | DOWN);
            k.soft([if l { 0.0 } else { 0.0 }, 0.12, 0.05], [1.0, 0.26, 1.99], 0.014, d.wood, side);
            if f == 0 {
                k.slab([0.0, 0.26, 0.0], [1.0, 1.06, 0.02], Ink::Flat(BLACK), side | BACK);
                for i in 0..12 {
                    let x = 0.012 + i as f32 / 12.0;
                    k.slab([x, 0.26, 0.02], [x + 0.055, 1.06, 0.05], d.wood, BACK | DOWN);
                }
            } else {
                for (i, (a, b)) in [(0.26, 0.64), (0.65, 1.03)].into_iter().enumerate() {
                    let _ = i;
                    pad(k, [0.0, a, 0.0], [0.5, b, 0.09], 8.0, d.cloth, BACK);
                    pad(k, [0.5, a, 0.0], [1.0, b, 0.09], 8.0, d.cloth, BACK);
                }
            }
            0.44
        }
    };
    // Матрас, простыня и одеяло. У двуспальной они общие: середина не свисает.
    let low = match look {
        Look::Sleek => 0.26,
        _ => 0.31,
    };
    let (a, b) = (if l { 0.055 } else { 0.0 }, if r { 0.945 } else { 1.0 });
    k.soft([a, low, 0.10], [b, top - 0.012, 1.92], 0.035, sheet, side | DOWN);
    // Кожей не укрываются.
    let linen = |i: Ink| if let Ink::Dyed(L::Hide, c) = i { Ink::Dyed(L::Velvet, c) } else { i };
    let cover = match (h >> 7) % 3 {
        0 => linen(d.cloth),
        1 => linen(d.second),
        _ => sheet,
    };
    let from = [0.62, 0.78, 0.98][(h >> 9) as usize % 3];
    quilt(k, [l, r], [from, 1.93], top, if look == Look::Sleek { 0.12 } else { 0.20 }, cover, h);
    // Отворот.
    let n = 6;
    let fold: Vec<Vec<V3>> = (0..5).map(|i| {
        let (s, c) = ((i as f32 / 4.0 - 0.08) * TAU * 0.5).sin_cos();
        (0..=n).map(|j| { let x = j as f32 / n as f32; [a - if l { 0.03 } else { 0.0 } + (b - a + if l { 0.03 } else { 0.0 } + if r { 0.03 } else { 0.0 }) * x, top + s * 0.05 + 0.004 * (x * 11.0).sin(), from + 0.06 - c * 0.085] }).collect()
    }).collect();
    k.skin(&fold, Out::To([0.0, 1.0, -0.2]), sheet);
    // Плед в ногах.
    if matches!(look, Look::Nordic | Look::Loft | Look::Sleek | Look::Classic) {
        quilt(k, [l, r], [1.38, 1.76], top + 0.022, 0.17, linen(if (h >> 7) % 3 == 1 { d.cloth } else { d.second }), h >> 3);
    }
    let lean = 0.10;
    let w = if l && r { 0.32 } else { 0.36 };
    pillow_in(k, [0.5, top - 0.02, 0.33], [w, 0.13, 0.20], lean, sheet);
    if matches!(look, Look::Classic | Look::Sleek | Look::Nordic) {
        toss(k, [0.5 + if h & 1 == 0 { 0.10 } else { -0.10 }, top + 0.02, 0.50], 0.15, 0.0, d.second);
    }
    true
}
/// Одеяло от z.0 до z.1: свисает только с открытых сторон.
fn quilt(k: &mut Kit, open: [bool; 2], z: [f32; 2], y: f32, drop: f32, ink: Ink, seed: u32) {
    let s = (seed & 63) as f32;
    let n = 7;
    let rows: Vec<Vec<V3>> = (0..=n).map(|i| {
        let t = i as f32 / n as f32;
        let z = z[0] + (z[1] - z[0]) * t;
        let hem = drop * (0.88 + 0.12 * (t * 8.0 + s).sin());
        let puff = |x: f32| y + 0.022 + 0.012 * (x * 9.0 + t * 5.0 + s).sin() * (t * 6.0 + s * 0.7).cos();
        let mut v: Vec<V3> = vec![];
        if open[0] {
            v.extend([[0.016 + 0.007 * (t * 15.0 + s).sin(), y - hem, z], [0.020, y - 0.05, z], [0.052, y + 0.012, z]]);
        } else {
            v.push([0.0, puff(0.0), z]);
        }
        v.extend([0.18, 0.34, 0.5, 0.66, 0.82].map(|x| [x, puff(x), z]));
        if open[1] {
            v.extend([[0.948, y + 0.012, z], [0.980, y - 0.05, z], [0.984 - 0.007 * (t * 14.0 + s).sin(), y - hem, z]]);
        } else {
            v.push([1.0, puff(0.0), z]);
        }
        v
    }).collect();
    k.skin(&rows, Out::To([0.0, 1.0, 0.0]), ink);
}
fn pillow_in(k: &mut Kit, c: V3, r: V3, tilt: f32, ink: Ink) {
    let rows: Vec<Vec<V3>> = (0..=6).map(|i| {
        let v = i as f32 / 3.0 - 1.0;
        (0..=6).map(|j| {
            let u = j as f32 / 3.0 - 1.0;
            let h = ((1.0 - u.powi(4)) * (1.0 - v.powi(4))).sqrt();
            let (x, z) = (u * (1.0 - 0.08 * (1.0 - v * v)), v * (1.0 - 0.10 * (1.0 - u * u)));
            [c[0] + x * r[0], c[1] + r[1] * (0.12 + 0.88 * h) + tilt * (1.0 - v) * 0.5, c[2] + z * r[2]]
        }).collect()
    }).collect();
    k.skin(&rows, Out::To([0.0, 1.0, 0.0]), ink);
    k.slab([c[0] - r[0] * 0.94, c[1], c[2] - r[2] * 0.92], [c[0] + r[0] * 0.94, c[1] + r[1] * 0.16, c[2] + r[2] * 0.92], ink, TOP | DOWN);
}

/// Стол. link: с какой стороны вплотную другой стол, порядок как у `TURNS`. Отдаёт высоту столешницы.
pub fn table(k: &mut Kit, d: &Dress, link: [bool; 4], coffee: bool, own: u32) -> Option<f32> {
    let look = d.look?;
    let lone = !link.contains(&true);
    let (z1, x1, z0, x0) = (if link[0] { 1.0 } else { 0.95 }, if link[1] { 1.0 } else { 0.96 }, if link[2] { 0.0 } else { 0.05 }, if link[3] { 0.0 } else { 0.04 });
    let feet: Vec<(f32, f32)> = [(0.09, 0.09, 3, 2), (0.91, 0.09, 1, 2), (0.09, 0.91, 3, 0), (0.91, 0.91, 1, 0)].into_iter().filter(|f| !link[f.2] && !link[f.3]).map(|f| (f.0, f.1)).collect();
    // Журнальный у дивана ниже обеденного.
    let y = if coffee { 0.42 } else { 0.75 };
    let n = if k.fine { 28 } else { 18 };
    match look {
        Look::Shabby => {
            if !lone {
                return None;
            }
            // Дверь или щит на двух ящиках.
            k.slab([0.02, y - 0.05, 0.10], [0.98, y, 0.90], Ink::Side(L::WoodD), 0);
            for x in [0.08, 0.56] {
                k.slab([x, 0.0, 0.18], [x + 0.36, y - 0.05, 0.80], Ink::Side(L::Wood), TOP | DOWN);
            }
        }
        Look::Euro if lone => {
            // Стекло на гнутых хромовых ногах, снизу матовая полка.
            k.lathe(0.5, 0.5, &[(0.44, y - 0.012), (0.46, y - 0.004), (0.455, y), (0.0, y)], n, Ink::Flat(GLASS));
            k.disc([0.5, y - 0.012, 0.5], 0.44, n, false, Ink::Flat(TEAL));
            for i in 0..3 {
                let (s, c) = ((i as f32 / 3.0 + 0.08) * TAU).sin_cos();
                pipe(k, &[[0.5 + c * 0.36, 0.01, 0.5 + s * 0.36], [0.5 + c * 0.20, y * 0.35, 0.5 + s * 0.20], [0.5 + c * 0.20, y * 0.70, 0.5 + s * 0.20], [0.5 + c * 0.32, y - 0.012, 0.5 + s * 0.32]], 0.017, 7, d.metal);
            }
            k.lathe(0.5, 0.5, &[(0.19, y * 0.45), (0.19, y * 0.47), (0.0, y * 0.47)], 14, d.pale);
        }
        Look::Nordic if lone && d.home & 1 == 0 => {
            // Круглый на трёх наклонных ножках.
            k.lathe(0.5, 0.5, &[(0.40, y - 0.028), (0.455, y - 0.012), (0.455, y - 0.004), (0.445, y), (0.0, y)], n, d.pale);
            for i in 0..if coffee { 3 } else { 4 } {
                let (s, c) = ((i as f32 / if coffee { 3.0 } else { 4.0 } + 0.125) * TAU).sin_cos();
                k.cone([0.5 + c * 0.37, 0.0, 0.5 + s * 0.37], [0.5 + c * 0.22, y - 0.02, 0.5 + s * 0.22], 0.014, 0.027, 9, d.wood);
            }
        }
        Look::Nordic => {
            k.soft([x0, y - 0.03, z0], [x1, y, z1], 0.014, d.pale, 0);
            k.slab([x0 + 0.08, y - 0.09, z0 + 0.08], [x1 - 0.08, y - 0.03, z1 - 0.08], d.wood, TOP);
            for (x, z) in feet {
                k.cone([0.5 + (x - 0.5) * 1.06, 0.0, 0.5 + (z - 0.5) * 1.06], [x, y - 0.03, z], 0.015, 0.027, 8, d.wood);
            }
        }
        Look::Loft => {
            // Толстые доски на стальных рамах.
            let w = (z1 - z0) / 4.0;
            for i in 0..4 {
                k.soft([x0, y - 0.05, z0 + w * i as f32 + 0.002], [x1, y - 0.004 * (i % 2) as f32, z0 + w * (i + 1) as f32 - 0.002], 0.011, d.wood.across(), 0);
            }
            for (on, x) in [(!link[3], 0.14), (!link[1], 0.86)] {
                if on {
                    let (a, b) = (0.14, 0.86);
                    pipe(k, &[[x, y - 0.05, a], [x, 0.015, a], [x, 0.015, b], [x, y - 0.05, b]], 0.018, 4, d.metal);
                    if !coffee {
                        k.rod([x, y - 0.06, a], [x, 0.02, b], 0.010, 4, d.metal);
                    }
                }
            }
        }
        Look::Classic if lone => {
            // Круглый на львиной ноге, инкрустация по краю.
            k.lathe(0.5, 0.5, &[(0.42, y - 0.045), (0.455, y - 0.035), (0.47, y - 0.018), (0.455, y - 0.002), (0.44, y), (0.0, y)], n, d.wood);
            k.lathe(0.5, 0.5, &[(0.40, y + 0.001), (0.385, y + 0.001)], n, Ink::Flat(BRASS));
            let t = y / 0.75;
            k.lathe(0.5, 0.5, &[(0.10, 0.16 * t), (0.13, 0.20 * t), (0.07, 0.28 * t), (0.05, 0.34 * t), (0.10, 0.46 * t), (0.085, 0.54 * t), (0.05, 0.60 * t), (0.16, y - 0.05)], if k.fine { 16 } else { 10 }, d.wood);
            for i in 0..4 {
                let (s, c) = ((i as f32 / 4.0 + 0.125) * TAU).sin_cos();
                let at = |r: f32, y: f32| [0.5 + c * r, y, 0.5 + s * r];
                for (a, b, p, q) in [(at(0.07, 0.24 * t), at(0.20, 0.17 * t), 0.040, 0.034), (at(0.20, 0.17 * t), at(0.32, 0.05), 0.034, 0.024), (at(0.32, 0.05), at(0.37, 0.022), 0.024, 0.026)] {
                    k.cone(a, b, p, q, 7, d.wood);
                }
                k.lathe(0.5 + c * 0.37, 0.5 + s * 0.37, &[(0.026, 0.0), (0.032, 0.014), (0.022, 0.034), (0.0, 0.04)], 7, Ink::Flat(BRASS));
            }
        }
        Look::Classic => {
            k.soft([x0, y - 0.04, z0], [x1, y, z1], 0.018, d.wood, 0);
            k.slab([x0 + 0.06, y - 0.14, z0 + 0.06], [x1 - 0.06, y - 0.04, z1 - 0.06], d.wood, TOP);
            feet.into_iter().for_each(|(x, z)| turned(k, x, z, y - 0.04, 0.045, d.wood));
        }
        Look::Sleek if coffee && lone => {
            // Каменный барабан и низкий поднос.
            k.lathe(0.42, 0.44, &[(0.26, 0.0), (0.26, 0.30), (0.25, 0.31), (0.0, 0.31)], n, d.top);
            k.lathe(0.66, 0.66, &[(0.24, y - 0.02), (0.25, y - 0.012), (0.25, y), (0.0, y)], n, d.wood);
            k.lathe(0.66, 0.66, &[(0.17, 0.0), (0.17, 0.010), (0.016, 0.014), (0.016, y - 0.02)], n, d.metal);
        }
        Look::Sleek => {
            // Тонкая плита на глухих щитах.
            k.soft([x0, y - 0.022, z0], [x1, y, z1], 0.0, d.top, 0);
            for (on, x) in [(!link[3], 0.18), (!link[1], 0.76)] {
                if on {
                    k.slab([x, 0.0, 0.20], [x + 0.06, y - 0.022, 0.80], d.wood, TOP | DOWN);
                }
            }
        }
        _ => {
            if !lone && !coffee || d.home % 3 == 0 && !coffee {
                return None;
            }
            // Полированный раскладной: крылья на петлях, прямые ножки с латунным концом.
            k.soft([x0, y - 0.028, z0], [x1, y, z1], 0.013, d.wood.across(), 0);
            k.slab([x0 + 0.10, y - 0.11, z0 + 0.10], [x1 - 0.10, y - 0.028, z1 - 0.10], d.wood, TOP);
            for x in [0.30, 0.70] {
                k.slab([x - 0.0015, y, z0 + 0.01], [x + 0.0015, y + 0.0008, z1 - 0.01], Ink::Flat(DARK), DOWN);
            }
            for (x, z) in feet {
                let (fx, fz) = (0.5 + (x - 0.5) * 1.02, 0.5 + (z - 0.5) * 1.02);
                k.cone([fx, 0.04, fz], [x, y - 0.03, z], 0.014, 0.028, 8, d.wood);
                k.cone([fx, 0.0, fz], [fx, 0.045, fz], 0.012, 0.0145, 8, Ink::Flat(BRASS));
            }
            if coffee || own & 1 == 0 {
                // Салфетка посередине.
                let n = 24;
                let at = |i: usize, r: f32| { let (s, c) = (i as f32 / n as f32 * TAU).sin_cos(); let r = r * if i % 2 == 0 { 1.0 } else { 0.90 }; [0.5 + c * r, y + 0.002, 0.5 + s * r] };
                for i in (0..n).step_by(2) {
                    k.put([[0.5, y + 0.002, 0.5], at(i, 0.24), at(i + 1, 0.24), at(i + 2, 0.24)], [[0.0, 1.0, 0.0]; 4], Ink::Dyed(L::Weave, SNOW));
                }
            }
        }
    }
    Some(y)
}

/// Стул. tall — у стола на кухне может стоять табурет.
pub fn chair(k: &mut Kit, d: &Dress, kitchen: bool) -> bool {
    let Some(look) = d.look else { return false };
    let feet = [(0.31f32, 0.29f32), (0.69, 0.29), (0.31, 0.71), (0.69, 0.71)];
    match (look, (d.home >> 2) % 2) {
        (Look::Euro, _) => {
            // Гнутая хромовая труба без задних ножек.
            for (x, s) in [(0.30, 1.0), (0.70, -1.0f32)] {
                pipe(k, &[[x, 0.44, 0.30], [x, 0.44, 0.70], [x, 0.38, 0.75], [x, 0.05, 0.75], [x, 0.012, 0.70], [x, 0.012, 0.24], [x + s * 0.02, 0.012, 0.21]], 0.012, 7, d.metal);
                pipe(k, &[[x, 0.44, 0.31], [x, 0.52, 0.27], [x, 0.92, 0.19]], 0.012, 7, d.metal);
            }
            k.rod([0.31, 0.012, 0.21], [0.69, 0.012, 0.21], 0.012, 7, d.metal);
            pad(k, [0.285, 0.445, 0.29], [0.715, 0.50, 0.75], 6.0, d.cloth, 0);
            back(k, [0.60, 0.94], [0.255, 0.185], 0.20, 0.03, d.cloth);
        }
        (Look::Nordic, 0) => {
            // Скорлупа на буковых ножках.
            for (x, z) in feet {
                k.cone([0.5 + (x - 0.5) * 1.22, 0.0, 0.5 + (z - 0.5) * 1.22], [0.5 + (x - 0.5) * 0.70, 0.42, 0.5 + (z - 0.5) * 0.70], 0.011, 0.018, 8, d.wood);
            }
            k.rod([0.35, 0.30, 0.35], [0.65, 0.30, 0.65], 0.006, 4, Ink::Flat(BLACK));
            k.rod([0.65, 0.30, 0.35], [0.35, 0.30, 0.65], 0.006, 4, Ink::Flat(BLACK));
            shell(k, d.pale);
        }
        (Look::Nordic, _) => {
            // Спинка-перекладина, плетёное сиденье.
            for (x, z) in feet {
                let up = if z < 0.5 { 0.78 } else { 0.42 };
                k.cone([0.5 + (x - 0.5) * 1.08, 0.0, 0.5 + (z - 0.5) * 1.08], [x, up, z - if z < 0.5 { 0.04 } else { 0.0 }], 0.014, 0.018, 8, d.wood);
            }
            let bow: Vec<V3> = (0..=6).map(|i| { let u = i as f32 / 3.0 - 1.0; [0.5 + u * 0.24, 0.78, 0.23 + 0.10 * u * u] }).collect();
            for q in bow.windows(2) {
                k.cone(q[0], q[1], 0.026, 0.026, 7, d.wood);
            }
            k.soft([0.29, 0.415, 0.29], [0.71, 0.455, 0.72], 0.016, d.second, 0);
        }
        (Look::Loft, 0) => {
            // Штампованная сталь.
            for (x, z) in feet {
                k.cone([0.5 + (x - 0.5) * 1.20, 0.0, 0.5 + (z - 0.5) * 1.20], [x, 0.43, z], 0.020, 0.026, 4, d.pale);
            }
            k.soft([0.29, 0.42, 0.29], [0.71, 0.448, 0.72], 0.012, d.pale, 0);
            for x in [0.31, 0.69] {
                pipe(k, &[[x, 0.44, 0.30], [x, 0.80, 0.23], [0.5 + (x - 0.5) * 0.80, 0.86, 0.22]], 0.011, 6, d.pale);
            }
            k.rod([0.348, 0.86, 0.22], [0.652, 0.86, 0.22], 0.011, 6, d.pale);
            k.soft([0.44, 0.44, 0.255], [0.56, 0.855, 0.268], 0.0, d.pale, 0);
        }
        (Look::Loft, _) => {
            // Кожа на стальной раме.
            for x in [0.30, 0.70] {
                pipe(k, &[[x, 0.0, 0.74], [x, 0.44, 0.72], [x, 0.44, 0.29], [x, 0.0, 0.24]], 0.012, 4, d.metal);
                k.rod([x, 0.44, 0.30], [x, 0.90, 0.21], 0.012, 4, d.metal);
            }
            pad(k, [0.29, 0.445, 0.30], [0.71, 0.505, 0.73], 6.0, d.cloth, 0);
            back(k, [0.62, 0.92], [0.26, 0.20], 0.205, 0.025, d.cloth);
        }
        (Look::Classic, _) => {
            // Мягкое сиденье, овальная спинка в раме, гнутые передние ножки.
            for (x, z) in feet {
                if z > 0.5 {
                    pipe(k, &[[0.5 + (x - 0.5) * 1.10, 0.0, 0.76], [0.5 + (x - 0.5) * 1.02, 0.10, 0.70], [0.5 + (x - 0.5) * 1.12, 0.32, 0.73], [x, 0.42, 0.70]], 0.018, 7, d.wood);
                } else {
                    k.cone([x, 0.0, 0.22], [x, 0.44, 0.30], 0.015, 0.022, 7, d.wood);
                }
            }
            k.soft([0.27, 0.38, 0.27], [0.73, 0.44, 0.75], 0.018, d.wood, 0);
            pad(k, [0.285, 0.43, 0.29], [0.715, 0.51, 0.735], 4.0, d.cloth, DOWN);
            let n = 14;
            let ring: Vec<V3> = (0..=n).map(|i| { let (s, c) = (i as f32 / n as f32 * TAU).sin_cos(); let y = 0.79 + s * 0.205; [0.5 + c * 0.175, y, 0.27 - (y - 0.5) * 0.17] }).collect();
            pipe(k, &ring, 0.020, 7, d.wood);
            for i in (0..n).step_by(2) {
                for (out, dz) in [(1.0, 0.018), (-1.0, -0.012)] {
                    let q = [[0.5, 0.79, 0.27 - 0.29 * 0.17 + dz * 1.5], ring[i], ring[i + 1], ring[i + 2]].map(|p| [p[0], p[1], p[2]]);
                    k.put(q, [[0.0, 0.17, out]; 4], d.cloth);
                }
            }
            for x in [0.42, 0.58] {
                k.rod([x, 0.44, 0.29], [x, 0.60, 0.253], 0.014, 6, d.wood);
            }
        }
        (Look::Sleek, _) => {
            // Мягкая чаша на тонкой раме.
            for (x, z) in feet {
                k.cone([0.5 + (x - 0.5) * 1.16, 0.0, 0.5 + (z - 0.5) * 1.16], [x, 0.42, z], 0.009, 0.013, 7, d.metal);
            }
            pad(k, [0.27, 0.41, 0.27], [0.73, 0.52, 0.76], 4.0, d.cloth, 0);
            let row = |y: f32, r: f32| -> Vec<V3> { (0..=8).map(|i| { let a = (i as f32 / 8.0 - 0.5) * 3.4; [0.5 + a.sin() * r, y, 0.53 - a.cos() * r * 1.02] }).collect() };
            k.skin(&[row(0.46, 0.23), row(0.62, 0.26), row(0.80, 0.265)], Out::From([0.5, 0.6, 0.53]), d.cloth);
            k.skin(&[row(0.46, 0.195), row(0.62, 0.215), row(0.80, 0.225)], Out::Into([0.5, 0.6, 0.53]), d.cloth);
            k.skin(&[row(0.80, 0.265), row(0.815, 0.245), row(0.80, 0.225)], Out::To([0.0, 1.0, 0.0]), d.cloth);
        }
        (Look::Rural, _) if !kitchen => {
            // Крашеный, спинка с перекладинами и сердечком не нужна: просто три планки.
            for (x, z) in feet {
                if z < 0.5 { k.cone([x, 0.0, 0.24], [x, 0.98, 0.21], 0.018, 0.018, 7, d.pale) } else { turned(k, x, z, 0.43, 0.026, d.pale) }
            }
            k.soft([0.28, 0.42, 0.25], [0.72, 0.455, 0.75], 0.013, d.pale, 0);
            for y in [0.56, 0.71, 0.86] {
                k.soft([0.31, y, 0.215], [0.69, y + 0.07, 0.238], 0.011, d.pale, LEFT | RIGHT);
            }
            pad(k, [0.30, 0.45, 0.29], [0.70, 0.50, 0.74], 5.0, d.second, DOWN);
        }
        _ => return false,
    }
    true
}
/// Гнутая спинка стула: y от и до, z внизу и вверху, полуширина, толщина.
fn back(k: &mut Kit, y: [f32; 2], z: [f32; 2], w: f32, t: f32, ink: Ink) {
    let row = |i: usize, d: f32| -> Vec<V3> { let q = i as f32 / 3.0; (0..=5).map(|j| { let u = j as f32 / 2.5 - 1.0; [0.5 + u * w, y[0] + (y[1] - y[0]) * q, z[0] + (z[1] - z[0]) * q + d + 0.035 * u * u] }).collect() };
    let face: Vec<Vec<V3>> = (0..4).map(|i| row(i, t)).collect();
    let rear: Vec<Vec<V3>> = (0..4).map(|i| row(i, 0.0)).collect();
    k.skin(&face, Out::To([0.0, 0.0, 1.0]), ink);
    k.skin(&rear, Out::To([0.0, 0.0, -1.0]), ink);
    k.skin(&[row(3, 0.0), row(3, t)], Out::To([0.0, 1.0, 0.0]), ink);
    k.skin(&[row(0, 0.0), row(0, t)], Out::To([0.0, -1.0, 0.0]), ink);
    for j in [0, 5] {
        let (a, b): (Vec<V3>, Vec<V3>) = ((0..4).map(|i| row(i, 0.0)[j]).collect(), (0..4).map(|i| row(i, t)[j]).collect());
        k.skin(&[a, b], Out::To([if j == 0 { -1.0 } else { 1.0 }, 0.0, 0.0]), ink);
    }
}
/// Цельная пластиковая чаша: сиденье переходит в спинку.
fn shell(k: &mut Kit, ink: Ink) {
    let line = [(0.45, 0.76, 0.17), (0.435, 0.70, 0.205), (0.42, 0.52, 0.22), (0.44, 0.36, 0.22), (0.55, 0.285, 0.215), (0.70, 0.25, 0.20), (0.82, 0.225, 0.17), (0.85, 0.22, 0.12)];
    let row = |&(y, z, w): &(f32, f32, f32), d: f32| -> Vec<V3> { (0..=6).map(|j| { let u = j as f32 / 3.0 - 1.0; [0.5 + u * w, y + 0.05 * u.abs().powi(3) - d, z - d * 0.6 + 0.05 * u.abs().powi(3)] }).collect() };
    k.skin(&line.iter().map(|l| row(l, 0.0)).collect::<Vec<_>>(), Out::To([0.0, 0.8, 0.8]), ink);
    k.skin(&line.iter().map(|l| row(l, 0.014)).collect::<Vec<_>>(), Out::To([0.0, -0.8, -0.8]), ink);
}
