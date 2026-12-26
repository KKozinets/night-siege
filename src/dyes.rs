//! Белёсые слои, которые шейдер красит красками `Swatch`: обивка, обои, дерево, плитка. Рисунок один, а цветов у него
//! столько, сколько красок, поэтому соседние квартиры не повторяют друг друга и память не растёт.
//! Светлое место слоя — это сама краска, тёмное — её тень или рисунок в тон.
use crate::blocks::L;
use crate::textures::{Px, cells, courses, cracks, fbm, fibre, hash, inner, noise, px, rect, slopes, step, swirl};
use std::f32::consts::{PI, TAU};

/// Серое поле яркости k, высоты h и шероховатости r.
fn tone(k: f32, h: f32, r: f32) -> Px {
    px([k.clamp(0.0, 1.0) * 0.93; 3], h, r)
}
/// Дерево под морилку: длинные волны, поры, редкий сучок. n — досок поперёк, 0 — цельный лист.
fn grainy(u: f32, v: f32, s: u32) -> (f32, f32) {
    let wave = fbm(u, v, 2, 3, s) * 0.30;
    let (g, pore) = fibre(u, v, s + 1);
    let ring = ((u * 11.0 + wave * 9.0 + 0.6 * (v * TAU).sin() * wave) * TAU).sin() * 0.5 + 0.5;
    (0.84 + 0.07 * ring + 0.12 * (g - 0.5) - 0.10 * pore, g * 0.0010 - pore * 0.0012)
}

/// Лист от точки o под углом a: 1 внутри, жилка чуть темнее.
fn petal(p: [f32; 2], o: [f32; 2], a: f32, len: f32, wide: f32) -> f32 {
    let (s, c) = a.sin_cos();
    let (x, y) = (p[0] - o[0], p[1] - o[1]);
    // Ось листа — вверх, наклон вправо.
    let (t, w) = ((x * s + y * c) / len, (x * c - y * s).abs());
    if !(0.0..1.0).contains(&t) {
        return 0.0;
    }
    let half = wide * (t.powf(0.75) * PI).sin().max(0.0);
    step(half, half - 0.010, w) * (1.0 - 0.45 * step(0.008, 0.002, w) * step(0.95, 0.6, t))
}
/// Штоф: пальметта в стрельчатой рамке из листьев, ряды через один сдвинуты на половину.
fn palmette(u: f32, v: f32, nu: f32, nv: f32) -> f32 {
    let one = |du: f32, dv: f32| {
        let x = (u * nu + du).rem_euclid(1.0) - 0.5;
        // Клетка выше, чем шире: v вниз, цветок вверх.
        let p = [x.abs(), 0.5 - (v * nv + dv).rem_euclid(1.0)];
        let mut k: f32 = 0.0;
        // Тюльпан: крайние лепестки внизу, средний сверху, между ними тонкий просвет.
        for (a, len, wide) in [(1.35, 0.30, 0.055), (0.78, 0.37, 0.075), (0.0, 0.40, 0.095)] {
            let o = [0.0, -0.12];
            k = k * (1.0 - petal(p, [0.0, -0.14], a, len + 0.05, wide + 0.016).min(1.0).powf(0.3)) + petal(p, o, a, len, wide);
        }
        // Ножка с завитком и бутон снизу.
        k = k.max(petal(p, [0.0, -0.13], PI, 0.20, 0.030));
        k = k.max(petal(p, [0.0, -0.24], 2.2, 0.16, 0.026)).max(petal(p, [0.0, -0.36], 1.3, 0.17, 0.028));
        k
    };
    let mut k = one(0.0, 0.0).max(one(0.5, 0.5));
    // Стебель рамки гнётся между цветками, на нём мелкие листья.
    let (x, y) = (u * nu, v * nv);
    for side in [1.0, -1.0] {
        let mid = 0.25 * (y * TAU).cos() * side;
        let d = ((x - mid - 0.25).rem_euclid(1.0) - 0.5).abs().min(((x - mid + 0.25).rem_euclid(1.0) - 0.5).abs());
        k = k.max(step(0.018, 0.010, d) * 0.8);
        let t = (y * 12.0).fract();
        k = k.max(step(0.040 * (t * PI).sin(), 0.030 * (t * PI).sin(), d) * step(0.0, 0.02, d) * 0.7);
    }
    k
}

/// Точка белёсого слоя. fine — слой в 1024 точки, там видно нить и пору.
pub fn paint(l: L, u: f32, v: f32, fine: bool) -> Px {
    let s = 700 + l as u32 * 17;
    // Лёгкая разница по полю: ровная заливка выглядит пластмассой.
    let worn = fbm(u, v, 3, 4, s);
    let soft = 0.93 + 0.12 * worn;
    let dust = if fine { noise(u, v, 512, 512, s + 1) - 0.5 } else { 0.0 };
    match l {
        L::Weave => {
            // Рогожка: толстая нить крест-накрест, местами узелок.
            let n = if fine { 170.0 } else { 100.0 };
            let (x, y) = (u * n, v * n);
            let over = (x.floor() as i32 + y.floor() as i32) & 1 == 0;
            let (a, b) = ((x.fract() * PI).sin(), (y.fract() * PI).sin());
            let top = if over { a } else { b };
            let slub = if over { noise(u, v, n as i32, 12, s + 2) } else { noise(u, v, 12, n as i32, s + 3) };
            tone((0.70 + 0.20 * top + 0.22 * (slub - 0.5)) * soft + 0.07, top * 0.0016 + slub * 0.0008, 0.95)
        }
        L::Velvet => {
            // Велюр: ворс примят пятнами, на заломах светлее.
            let nap = swirl(u, v, 5, s + 2) * 0.6 + swirl(u, v, 13, s + 3) * 0.4;
            let sheen = step(0.25, 0.80, nap);
            let hair = noise(u, v, 256, 256, s + 4);
            tone(0.78 + 0.11 * sheen + 0.08 * (hair - 0.5) + 0.3 * dust * 0.3, hair * 0.0007, 0.80 - 0.10 * sheen)
        }
        L::Hide => {
            // Кожа: мелкая шагрень, заломы, вытертые места.
            let n = if fine { 90 } else { 46 };
            let (d, e, _) = cells(u, v, n, n, s + 2);
            let grain = step(0.0, 0.42, e - d);
            let fold = cracks(u, v, 7, 0.018, 0.5, s + 3);
            let rub = step(0.60, 0.82, fbm(u, v, 4, 4, s + 4));
            tone((0.74 + 0.12 * grain + 0.12 * rub) * soft * (1.0 - 0.30 * fold), grain * 0.0010 - fold * 0.0040, 0.42 + 0.22 * rub)
        }
        L::Check => {
            // Шотландская клетка в тон: широкие полосы и тонкая светлая нитка.
            let band = |t: f32| {
                let x = (t * 4.0).fract();
                rect(x, 0.5, [0.08, 0.0, 0.42, 1.0], 0.004) * 0.5 + rect(x, 0.5, [0.52, 0.0, 0.58, 1.0], 0.003) * 0.8 - rect(x, 0.5, [0.78, 0.0, 0.81, 1.0], 0.003) * 0.9
            };
            let twill = (((u + v) * 180.0).fract() - 0.5).abs() * 2.0;
            let k = band(u) * (0.6 + 0.4 * twill) + band(v) * (1.0 - 0.4 * twill);
            tone((0.90 - 0.26 * k) * soft + 0.05 * (twill - 0.5), twill * 0.0010, 0.96)
        }
        L::Damask => {
            // Штоф: рисунок блестит, поле матовое.
            let k = palmette(u, v, 5.0, 3.0).min(1.0);
            let silk = noise(u, v, 300, 40, s + 2);
            tone((0.75 + 0.17 * k) * soft + 0.04 * (silk - 0.5), k * 0.0008, 0.80 - 0.35 * k)
        }
        L::Stripe => {
            // Широкая полоса через одну и тонкий кант.
            let x = (u * 8.0).fract();
            let k = rect(x, 0.5, [0.0, 0.0, 0.5, 1.0], 0.004);
            let edge = rect(x, 0.5, [0.54, 0.0, 0.565, 1.0], 0.003).max(rect(x, 0.5, [0.935, 0.0, 0.96, 1.0], 0.003));
            tone((0.92 - 0.20 * k - 0.16 * edge) * soft, 0.0, 0.88 - 0.2 * k)
        }
        L::Leafy => {
            // Крупные листья в два слоя: дальний бледнее.
            let mut k: f32 = 0.96;
            for (layer, (n, dark)) in [(4i32, 0.13), (3, 0.27)].into_iter().enumerate() {
                for i in -1..=n {
                    for j in -1..=n {
                        let q = s + 5 + layer as u32 * 3;
                        let (ci, cj) = (i.rem_euclid(n), j.rem_euclid(n));
                        let (cx, cy) = ((i as f32 + 0.2 + 0.6 * hash(ci, cj, q)) / n as f32, (j as f32 + 0.2 + 0.6 * hash(ci, cj, q + 1)) / n as f32);
                        let a = hash(ci, cj, q + 2) * TAU;
                        let (sa, ca) = a.sin_cos();
                        let (dx, dy) = ((u - cx) * n as f32, (v - cy) * n as f32);
                        let (x, y) = (dx * ca + dy * sa, dy * ca - dx * sa);
                        // Лист: ось x от черешка к концу.
                        let t = x + 0.5;
                        if !(0.0..1.0).contains(&t) {
                            continue;
                        }
                        let half = 0.24 * (t * PI).sin().max(0.0).powf(0.8) * (1.0 - 0.25 * t);
                        if y.abs() < half {
                            let rib = step(0.012, 0.004, y.abs()).max(step(0.018, 0.006, ((t - y.abs() * 0.9) * 9.0).fract().min(1.0 - ((t - y.abs() * 0.9) * 9.0).fract()) / 9.0) * 0.6);
                            k = 0.96 - dark - 0.05 * t + 0.13 * rib;
                        }
                    }
                }
            }
            tone(k * soft, 0.0, 0.88)
        }
        L::Disco => {
            // Семидесятые: вложенные скруглённые квадраты.
            let (x, y) = ((u * 6.0).fract() - 0.5, (v * 6.0).fract() - 0.5);
            let d = (x.abs().powi(4) + y.abs().powi(4)).powf(0.25);
            let ring = |a: f32, b: f32| step(a - 0.008, a + 0.008, d) * step(b + 0.008, b - 0.008, d);
            let k = ring(0.36, 0.47) * 0.30 + ring(0.17, 0.27) * 0.42 + step(0.10, 0.08, d) * 0.22;
            tone((0.95 - k) * soft, 0.0, 0.86)
        }
        L::Rolled => {
            // Валик: апельсиновая корка, редкие потёртости.
            let n = if fine { 170 } else { 90 };
            let peel = slopes(u, v, n, n, s + 2);
            let rub = step(0.66, 0.80, fbm(u, v, 5, 4, s + 3));
            tone(0.89 * (0.95 + 0.08 * worn) + 0.05 * (peel - 0.5) - 0.07 * rub, peel * 0.0010, 0.78)
        }
        L::Oak => {
            let (k, h) = grainy(u, v, s);
            tone(k * soft + dust * 0.04, h, 0.46 + 0.16 * worn)
        }
        L::Gloss => {
            // Эмаль: гладко, у краёв и ручек захватано.
            let hand = step(0.64, 0.80, fbm(u, v, 6, 4, s + 2));
            tone(0.93 - 0.06 * hand + 0.02 * worn + dust * 0.02, 0.0, 0.20 + 0.30 * hand)
        }
        L::Marble => {
            // Плиты метр на метр из одного камня: облака, косые жилы и волосяные трещины, у каждой плиты свой кусок.
            let (i, j) = ((u * 2.0).floor() as i32 & 1, (v * 2.0).floor() as i32 & 1);
            let (du, dv) = (hash(i, j, s + 7), hash(i, j, s + 8));
            let (x, y) = (u + du, v + dv);
            let warp = (fbm(x, y, 2, 4, s + 2) - 0.5) * 0.9 + (fbm(x, y, 7, 3, s + 3) - 0.5) * 0.16;
            let ridge = |f: f32, turn: f32, w: f32| {
                let t = ((x + y * turn + warp) * f).rem_euclid(1.0) - 0.5;
                step(w, 0.0, t.abs())
            };
            // Жила то толще, то пропадает.
            let fade = step(0.35, 0.65, fbm(x, y, 5, 3, s + 4));
            let k = ridge(2.0, 1.0, 0.030) * (0.07 + 0.23 * fade) + ridge(2.0, 1.0, 0.16) * 0.07 * fade + ridge(5.0, -2.0, 0.018) * 0.16 * (1.0 - fade) + step(0.40, 0.80, fbm(x, y, 3, 4, s + 5)) * 0.07;
            let seam = ((u * 2.0).fract().min(1.0 - (u * 2.0).fract())).min((v * 2.0).fract().min(1.0 - (v * 2.0).fract()));
            let gap = step(0.0010, 0.0026, seam);
            tone((0.95 - k + dust * 0.03) * (0.72 + 0.28 * gap), (gap - 1.0) * 0.0010, 0.14 + 0.12 * worn)
        }
        L::Plank => {
            // Широкая доска: восемь полос на два метра, стыки вразбежку.
            let x = u * 8.0;
            let row = x.floor() as i32;
            let y = v * 2.0 + hash(row, 0, s + 2);
            let id = hash(row, (y.floor() as i32).rem_euclid(2), s + 3);
            let gap = step(0.0, 0.016, (x.fract()).min(1.0 - x.fract())) * step(0.0, 0.0035, y.fract().min(1.0 - y.fract()));
            let (k, h) = grainy(u * 0.5 + id, v * 0.5 + id * 0.37, s + 4);
            // Повтор слоя: доски с дробным сдвигом берут волокно из своего места.
            tone((k * soft * (0.86 + 0.20 * id)) * (0.50 + 0.50 * gap) + dust * 0.04, h + gap * 0.0020, 0.40 + 0.20 * worn)
        }
        L::Herring => {
            // Ёлочка: плашка один к четырём, соседние ряды смотрят в разные стороны.
            let n = 4.0;
            let (x, y) = (u * n * 4.0, v * n * 4.0);
            let (i, j) = (x.floor() as i32, y.floor() as i32);
            let t = (i - j).rem_euclid(8);
            // Вдоль X лежат клетки 0..4, поперёк — остальные.
            let (along, a, b, id) = if t < 4 {
                (true, (t as f32 + x.fract()) / 4.0, y.fract(), hash((i - t).rem_euclid(16), j.rem_euclid(16), s + 2))
            } else {
                let q = 7 - t;
                (false, (q as f32 + y.fract()) / 4.0, x.fract(), hash(i.rem_euclid(16), (j - q).rem_euclid(16), s + 3))
            };
            let gap = step(0.0, 0.05, b.min(1.0 - b)) * step(0.0, 0.0125, a.min(1.0 - a));
            let (g, pore) = if along { fibre(v + id, u, s + 4) } else { fibre(u + id, v, s + 5) };
            tone((0.70 + 0.22 * id + 0.12 * (g - 0.5) - 0.08 * pore) * soft * (0.48 + 0.52 * gap), gap * 0.0022 + g * 0.0006, 0.36 + 0.22 * worn)
        }
        L::Mosaic => {
            // Метлахская плитка: звезда и ромбы, шов.
            let (x, y) = ((u * 6.0).fract() - 0.5, (v * 6.0).fract() - 0.5);
            let (a, b) = (x.abs(), y.abs());
            let star = step(0.02, -0.02, (a + b).min(a.max(b) * 1.42) - 0.33);
            let core = step(0.01, -0.01, a + b - 0.14);
            let corner = step(0.01, -0.01, (0.5 - a) + (0.5 - b) - 0.17);
            let seam = step(0.0, 0.018, (0.5 - a).min(0.5 - b));
            let id = hash((u * 6.0) as i32, (v * 6.0) as i32, s + 2);
            let k = 0.95 - 0.42 * (star - core).max(0.0) - 0.30 * corner;
            tone((k + 0.05 * (id - 0.5)) * soft * (0.55 + 0.45 * seam), seam * 0.0020, 0.34 + 0.25 * worn)
        }
        L::Metro => {
            // Кабанчик: скошенный кирпичик 25 на 12, шов светлый.
            let (x, y, id) = courses(u, v, 8, 16, 0.5, s + 2);
            let (dx, dy) = (x.min(1.0 - x) * 2.0, y.min(1.0 - y));
            let k = step(0.020, 0.045, dx.min(dy));
            let bevel = step(0.045, 0.17, dx.min(dy));
            let craze = if fine && id > 0.6 { cracks(u, v, 60, 0.05, 0.8, s + 3) * 0.10 } else { 0.0 };
            tone(if k > 0.5 { (0.86 + 0.08 * bevel + 0.06 * (id - 0.5)) * soft - craze } else { 0.66 + 0.1 * worn }, k * 0.002 + bevel * 0.0045, 0.16 + 0.55 * (1.0 - k) + 0.08 * worn)
        }
        L::Kilim => {
            // Ковёр на полу: кайма зубцами, ромбы по полю, ворс.
            let e = u.min(1.0 - u).min(v.min(1.0 - v));
            let tooth = |t: f32, n: f32| ((t * n).fract() - 0.5).abs() * 2.0;
            let mut k = 0.80;
            if e < 0.035 {
                k = 0.42;
            } else if e < 0.13 {
                let t = if u.min(1.0 - u) < v.min(1.0 - v) { v } else { u };
                k = if (e - 0.035) / 0.095 > tooth(t, 14.0) { 0.92 } else { 0.50 };
            } else if e < 0.15 {
                k = 0.42;
            } else {
                // Ткут по нитке, поэтому косые края идут ступеньками.
                let (a, b) = (((u - 0.5).abs() * 72.0).floor() / 72.0, ((v - 0.5).abs() * 72.0).floor() / 72.0);
                let d = (a + b * 0.86) / 0.31;
                k += match d {
                    d if d < 0.16 => 0.14,
                    d if d < 0.30 => -0.36,
                    d if d < 0.42 => 0.12,
                    d if d < 0.50 => -0.26,
                    // Крючки по краю ромба.
                    d if d < 0.72 => if tooth(a - b, 9.0) > 0.55 { -0.20 } else { 0.06 },
                    d if d < 0.80 => -0.36,
                    d if d < 0.87 => 0.14,
                    _ => {
                        // Углы поля и мелкие кресты.
                        let c = (0.35 - a) + (0.35 - b);
                        let (x, y) = ((a * 12.0).fract() - 0.5, (b * 12.0).fract() - 0.5);
                        if c < 0.10 { -0.30 } else if c < 0.14 { 0.14 } else if x.abs().min(y.abs()) < 0.09 && x.abs().max(y.abs()) < 0.26 { -0.24 } else { 0.0 }
                    }
                };
            }
            let nap = noise(u, v, 128, 100, s + 2);
            tone(k * (0.80 + 0.30 * nap) * soft, nap * 0.005, 0.97)
        }
        L::PanelLow | L::PanelTop => {
            // Полотно на две клетки: внизу одна филёнка, вверху две, ручка у края.
            let top = l == L::PanelTop;
            let y = if top { 1.0 - v } else { v };
            let holes: &[[f32; 4]] = if top { &[[0.16, 0.10, 0.84, 0.86]] } else { &[[0.16, 0.16, 0.84, 0.88]] };
            let (mut k, mut h) = (0.92, 0.0);
            for r in holes {
                let r = if top { [r[0], 1.0 - r[3], r[2], 1.0 - r[1]] } else { *r };
                let (out, mid) = (rect(u, v, r, 0.004), rect(u, v, [r[0] + 0.045, r[1] + 0.045, r[2] - 0.045, r[3] - 0.045], 0.004));
                k -= 0.20 * (out - mid) - 0.02 * mid;
                h -= 0.010 * (out - mid);
            }
            let rub = step(0.64, 0.78, fbm(u, y, 5, 4, s + 2));
            let brush = noise(u, v, 200, 8, 720);
            let mut p = tone((k + 0.04 * (brush - 0.5) - 0.06 * rub) * soft * (0.7 + 0.3 * inner(u, 0.5, 0.012, 0.5)), h, 0.42 + 0.2 * rub);
            // Ручка: нажимная, на стыке половин.
            let grip = if top { rect(u, v, [0.82, 0.955, 0.945, 0.985], 0.004).max(rect(u, v, [0.90, 0.90, 0.95, 1.1], 0.004)) } else { rect(u, v, [0.90, -0.1, 0.95, 0.10], 0.004) };
            if grip > 0.0 {
                p.c = [p.c[0] * (1.0 - grip) + 0.62 * grip, p.c[1] * (1.0 - grip) + 0.60 * grip, p.c[2] * (1.0 - grip) + 0.55 * grip];
                p.h += grip * 0.006;
                p.r += (0.25 - p.r) * grip;
            }
            p
        }
        _ => tone(0.9, 0.0, 0.8),
    }
}
