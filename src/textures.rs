//! Материалы блоков, нарисованные кодом: цвет, рельеф, шероховатость и свечение каждого слоя.
//! Чужих картинок в игре нет. Каждый слой бесшовный: шум и сетки повторяются на краю.
use crate::{
    blocks::{ALL, L},
    grain, squeeze,
};
use std::sync::atomic::{AtomicUsize, Ordering};
use bevy::{
    asset::RenderAssetUsages,
    image::{CompressedImageFormats, Image, ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor, ImageType},
    render::render_resource::{Extent3d, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureViewDescriptor, TextureViewDimension},
};

/// Уменьшенных копий слоя вместе с ним самим.
fn mips(side: usize) -> usize {
    side.ilog2() as usize + 1
}

/// Точка материала. h — высота рельефа в долях блока, r — шероховатость, a — непрозрачность, glow — свечение.
#[derive(Clone, Copy)]
pub struct Px {
    pub c: Rgb,
    pub h: f32,
    pub r: f32,
    pub a: f32,
    pub glow: f32,
}

pub type Rgb = [f32; 3];

pub fn rgb(hex: u32) -> Rgb {
    [16, 8, 0].map(|s| (hex >> s & 255) as f32 / 255.0)
}
pub fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}
pub fn mul(a: Rgb, k: f32) -> Rgb {
    a.map(|v| v * k)
}
/// Плавная ступень от a до b.
pub fn step(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
pub fn hash(x: i32, y: i32, s: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ s.wrapping_mul(0xC2B2_AE3D);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    ((h ^ (h >> 15)) >> 8) as f32 / (1u32 << 24) as f32
}
thread_local! {
    /// Рисуется слой «Ультра»: круглый шум берёт наклоны, а не высоты в клетках. У того пятна и края выходили
    /// квадратными, на слое в 1024 точки это видно. Прежние слои не меняются.
    static ROUND: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
/// Плавный шум 0..1 с целым числом клеток по сторонам.
pub fn noise(u: f32, v: f32, fu: i32, fv: i32, s: u32) -> f32 {
    if fu == fv && fu < 300 && ROUND.get() {
        return slopes(u, v, fu, fv, s);
    }
    let (x, y) = (u * fu as f32, v * fv as f32);
    let (i, j) = (x.floor() as i32, y.floor() as i32);
    let (tx, ty) = (step(0.0, 1.0, x - i as f32), step(0.0, 1.0, y - j as f32));
    let h = |a: i32, b: i32| hash((i + a).rem_euclid(fu), (j + b).rem_euclid(fv), s);
    let (p, q) = (h(0, 0) + (h(1, 0) - h(0, 0)) * tx, h(0, 1) + (h(1, 1) - h(0, 1)) * tx);
    p + (q - p) * ty
}
/// Шум наклонами с тем же разбросом, что у `noise`: пороги, подобранные под него, годятся и здесь.
pub fn slopes(u: f32, v: f32, fu: i32, fv: i32, s: u32) -> f32 {
    let (x, y) = (u * fu as f32, v * fv as f32);
    let (i, j) = (x.floor() as i32, y.floor() as i32);
    let (fx, fy) = (x - i as f32, y - j as f32);
    let at = |a: i32, b: i32| {
        let h = hash((i + a).rem_euclid(fu), (j + b).rem_euclid(fv), s);
        (h * 2.0 - 1.0) * (fx - a as f32) + ((h * 4096.0).fract() * 2.0 - 1.0) * (fy - b as f32)
    };
    let ease = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (tx, ty) = (ease(fx), ease(fy));
    let (p, q) = (at(0, 0) + (at(1, 0) - at(0, 0)) * tx, at(0, 1) + (at(1, 1) - at(0, 1)) * tx);
    (0.5 + (p + (q - p) * ty) * 1.05).clamp(0.0, 1.0)
}
/// Шум наклонами, 0..1: пятна без прямых сторон, в отличие от `noise`, у которого они тянутся вдоль клеток.
pub fn swirl(u: f32, v: f32, f: i32, s: u32) -> f32 {
    let (x, y) = (u * f as f32, v * f as f32);
    let (i, j) = (x.floor() as i32, y.floor() as i32);
    let (fx, fy) = (x - i as f32, y - j as f32);
    let at = |a: i32, b: i32| {
        let h = hash((i + a).rem_euclid(f), (j + b).rem_euclid(f), s);
        (h * 2.0 - 1.0) * (fx - a as f32) + ((h * 4096.0).fract() * 2.0 - 1.0) * (fy - b as f32)
    };
    let ease = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (tx, ty) = (ease(fx), ease(fy));
    let (p, q) = (at(0, 0) + (at(1, 0) - at(0, 0)) * tx, at(0, 1) + (at(1, 1) - at(0, 1)) * tx);
    (0.5 + (p + (q - p) * ty) * 0.92).clamp(0.0, 1.0)
}
/// Сумма октав шума, 0..1, в среднем 0.5.
pub fn fbm(u: f32, v: f32, f: i32, oct: u32, s: u32) -> f32 {
    let (mut sum, mut amp, mut all) = (0.0, 1.0, 0.0);
    for k in 0..oct {
        sum += noise(u, v, f << k, f << k, s + k * 17) * amp;
        all += amp;
        amp *= 0.55;
    }
    sum / all
}
/// Камешки: расстояние до ближайшего и второго центра, случайное число камня.
fn pebbles(u: f32, v: f32, f: i32, s: u32) -> (f32, f32, f32) {
    let (x, y) = (u * f as f32, v * f as f32);
    let (i, j) = (x.floor() as i32, y.floor() as i32);
    let (mut a, mut b, mut id) = (9.0f32, 9.0f32, 0.0);
    for dj in -1..=1 {
        for di in -1..=1 {
            let (p, q) = ((i + di).rem_euclid(f), (j + dj).rem_euclid(f));
            let (cx, cy) = ((i + di) as f32 + 0.1 + 0.8 * hash(p, q, s), (j + dj) as f32 + 0.1 + 0.8 * hash(p, q, s + 1));
            let d = ((cx - x).powi(2) + (cy - y).powi(2)).sqrt();
            if d < a {
                (b, a, id) = (a, d, hash(p, q, s + 2));
            } else if d < b {
                b = d;
            }
        }
    }
    (a, b, id)
}
/// Плитка неправильных кусков: расстояние до ближайшей и второй середины и число куска. fu, fv — кусков по сторонам.
pub fn cells(u: f32, v: f32, fu: i32, fv: i32, s: u32) -> (f32, f32, f32) {
    let (a, b, id, _) = pair(u, v, fu, fv, s);
    (a, b, id)
}
/// То же и ещё число, общее у двух соседних кусков: одно на всю их границу.
fn pair(u: f32, v: f32, fu: i32, fv: i32, s: u32) -> (f32, f32, f32, f32) {
    let (x, y) = (u * fu as f32, v * fv as f32);
    let (i, j) = (x.floor() as i32, y.floor() as i32);
    let (mut a, mut b, mut id, mut next) = (9.0f32, 9.0f32, 0.0, 0.0);
    // Ближе этого середина соседней клетки не бывает: дальние соседи отсеиваются без счёта.
    let near = |f: f32, d: i32| if d < 0 { f + 0.1 } else if d > 0 { 1.1 - f } else { (0.1 - f).max(f - 0.9).max(0.0) };
    for (di, dj) in [(0, 0), (-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)] {
        let (p, q) = (near(x - i as f32, di), near(y - j as f32, dj));
        if p * p + q * q >= b {
            continue;
        }
        // Одно число на клетку: из него и место середины, и число куска.
        let h = hash((i + di).rem_euclid(fu), (j + dj).rem_euclid(fv), s);
        let (dx, dy) = ((i + di) as f32 + 0.1 + 0.8 * h - x, (j + dj) as f32 + 0.1 + 0.8 * (h * 4096.0).fract() - y);
        let d = dx * dx + dy * dy;
        if d < a {
            (b, next, a, id) = (a, id, d, h);
        } else if d < b {
            (b, next) = (d, h);
        }
    }
    (a.sqrt(), b.sqrt(), (id * 64.0).fract(), ((id + next) * 512.0).fract())
}
/// Трещины по границам кусков, местами: 1 — середина трещины. w — ширина в долях куска, much — какая часть площади потрескалась.
pub fn cracks(u: f32, v: f32, f: i32, w: f32, much: f32, s: u32) -> f32 {
    let on = step(1.0 - much, 1.08 - much, fbm(u, v, 3, 3, s + 40));
    if on <= 0.0 {
        return 0.0;
    }
    let (a, b) = (noise(u, v, f * 4, f * 4, s + 41) - 0.5, noise(u, v, f * 4, f * 4, s + 42) - 0.5);
    // На подробном слое сдвиг меньше: у шума наклонами он круче, и от трещины отрывались колечки.
    let k = if ROUND.get() { 0.24 } else { 0.34 } / f as f32;
    let (d, e, _, edge) = pair(u + a * k, v + b * k, f, f, s + 43);
    // Крупная трещина идёт не по всякой границе, иначе она замыкается в петли. У мелкой сетки границ нет только местами.
    let gone = if f < 24 { 0.46 } else { 0.12 };
    if edge < gone || e - d > w {
        return 0.0;
    }
    // Одна нитка шире другой, и по длине она то расходится, то сходит на нет.
    let wide = w * (0.45 + 0.55 * (edge - gone) / (1.0 - gone)) * (0.35 + 1.1 * noise(u, v, f * 3, f * 3, s + 44)).min(1.0);
    step(wide, wide * 0.25, e - d) * on
}
/// Волокно дерева вдоль V и тёмные поры в нём.
pub fn fibre(u: f32, v: f32, s: u32) -> (f32, f32) {
    let u = u + (noise(u, v, 9, 3, s) - 0.5) * 0.012;
    let g = noise(u, v, 170, 5, s + 1) * 0.45 + noise(u, v, 340, 11, s + 2) * 0.35 + noise(u, v, 512, 26, s + 3) * 0.2;
    (g, step(0.80, 0.93, noise(u, v, 460, 30, s + 4)))
}
/// Кладка: сдвиг ряда на полкирпича. Отдаёт место внутри кирпича 0..1 и его случайное число.
pub fn courses(u: f32, v: f32, nu: i32, nv: i32, shift: f32, s: u32) -> (f32, f32, f32) {
    let y = v * nv as f32;
    let row = y.floor() as i32;
    let x = u * nu as f32 + if row & 1 == 1 { shift } else { 0.0 };
    let col = (x.floor() as i32).rem_euclid(nu);
    (x - x.floor(), y - row as f32, hash(col, row.rem_euclid(nv), s))
}
/// Близость к краю клетки: 0 на шве, 1 внутри. w — ширина шва.
pub fn inner(x: f32, y: f32, wx: f32, wy: f32) -> f32 {
    step(0.0, wx, x.min(1.0 - x)) * step(0.0, wy, y.min(1.0 - y))
}
/// Прямоугольник с мягким краем.
pub fn rect(u: f32, v: f32, r: [f32; 4], soft: f32) -> f32 {
    step(r[0] - soft, r[0] + soft, u) * (1.0 - step(r[2] - soft, r[2] + soft, u)) * step(r[1] - soft, r[1] + soft, v) * (1.0 - step(r[3] - soft, r[3] + soft, v))
}
/// Рябь на воде, м: много волн под разными углами вокруг одного ветра. Числа волн целые, поэтому края сходятся.
fn ripples(u: f32, v: f32) -> f32 {
    let mut h = 0.0;
    for i in 0..22 {
        let k = 3.0 * 1.13f32.powi(i);
        let a = (hash(i, 1, 130) - 0.5) * 2.6 + 1.2;
        let (x, y) = ((k * a.cos()).round(), (k * a.sin()).round());
        let s = ((u * x + v * y + hash(i, 2, 130)) * std::f32::consts::TAU).sin() * 0.5 + 0.5;
        // Гребни острее впадин.
        h += s.powf(1.5) * 0.62 / k.powf(1.15);
    }
    h * 0.5
}
pub fn px(c: Rgb, h: f32, r: f32) -> Px {
    Px { c, h, r, a: 1.0, glow: 0.0 }
}

/// Лист надписей на машинах: `assets/livery.png` набран шрифтом Oswald.
/// sharp — слой той же подробности, что лист, и точки берутся как есть.
pub fn livery(u: f32, v: f32, sharp: bool) -> Rgb {
    static SHEET: std::sync::OnceLock<(usize, Vec<u8>)> = std::sync::OnceLock::new();
    let (side, data) = SHEET.get_or_init(|| {
        let i = Image::from_buffer(include_bytes!("../assets/livery.png"), ImageType::Extension("png"), CompressedImageFormats::NONE, true, ImageSampler::linear(), RenderAssetUsages::MAIN_WORLD).expect("надписи зашиты в программу");
        (i.width() as usize, i.data.expect("картинка только что прочитана"))
    });
    if sharp {
        let i = ((v * *side as f32) as usize * side + (u * *side as f32) as usize) * 4;
        return std::array::from_fn(|j| data[i + j] as f32 / 255.0);
    }
    // Среднее по девяти точкам: слой вдвое мельче листа.
    let at = |v: f32, d: usize| ((v * *side as f32) as usize + d).saturating_sub(1).min(side - 1);
    let mut c = [0.0; 3];
    for k in 0..9 {
        let i = (at(v, k / 3) * side + at(u, k % 3)) * 4;
        (0..3).for_each(|j| c[j] += data[i + j] as f32 / (255.0 * 9.0));
    }
    c
}

/// Доски: вдоль V, n штук по U. Волокна, щели, сучки.
fn planks(u: f32, v: f32, n: i32, a: Rgb, b: Rgb, s: u32) -> Px {
    let x = u * n as f32;
    let k = x.floor() as i32;
    let f = x - k as f32;
    let id = hash(k, 0, s);
    let grain = noise(u, v + id, n * 12, 3, s + 3) * 0.6 + noise(u, v + id, n * 28, 6, s + 4) * 0.4;
    let gap = step(0.0, 0.05, f.min(1.0 - f));
    let c = mix(a, b, grain * 0.7 + id * 0.4);
    px(mul(c, 0.35 + 0.65 * gap), gap * 0.012 + grain * 0.003, 0.75)
}
/// Три доски поперёк окна, как их кладёт форма блока.
fn board(u: f32, v: f32) -> Px {
    let k = (v * 3.0).floor();
    let grain = noise(u, v, 3, 60, 91) * 0.6 + noise(u, v, 7, 120, 92) * 0.4;
    let mut c = mul(mix(rgb(0x85633a), rgb(0xb48f5e), grain), 0.84 + 0.2 * hash(k as i32, 0, 93));
    // Середины досок: верх текстуры — верх клетки.
    let mid = 1.0 - [0.825, 0.495, 0.165][(k as usize).min(2)];
    for x in [0.1, 0.9] {
        if (u - x).powi(2) + (v - mid).powi(2) < 0.0003 {
            c = rgb(0x2a2a2a);
        }
    }
    px(c, grain * 0.004, 0.8)
}
/// Трещина вдоль линии уровня шума: 0 — в ней. Такие линии замыкаются в петли, поэтому на подробных слоях их нет: там `cracks`.
fn rift(w: f32, x: f32) -> f32 {
    if ROUND.get() { 1.0 } else { step(0.0, w, (x - 0.5).abs()) }
}
/// Обои: рисунок поверх бумаги, выцветшие пятна и грязь.
fn paper(u: f32, v: f32, base: Rgb, print: Rgb, k: f32, s: u32) -> Px {
    let worn = fbm(u, v, 3, 4, s);
    let stain = step(0.62, 0.8, fbm(u, v, 2, 3, s + 9));
    let c = mix(mix(base, print, k * (0.6 + 0.4 * worn)), rgb(0x6b5a3c), stain * 0.35);
    px(mul(c, 0.86 + 0.22 * worn), fbm(u, v, 40, 2, s + 5) * 0.001, 0.9)
}
fn plaster(u: f32, v: f32, c: Rgb, s: u32) -> Px {
    let grain = fbm(u, v, 48, 3, s);
    let blot = fbm(u, v, 3, 4, s + 7);
    // Кое-где штукатурка отвалилась и виден серый слой.
    let off = step(0.73, 0.75, fbm(u, v, 5, 5, s + 21));
    let crack = rift(0.012, fbm(u, v, 3, 5, s + 33));
    let col = mix(mul(c, 0.93 + 0.12 * blot), rgb(0x8d8880), off * 0.8);
    px(mul(col, (0.92 + 0.14 * grain) * (0.72 + 0.28 * crack)), grain * 0.004 - off * 0.02 - (1.0 - crack) * 0.006, 0.92)
}
fn concrete(u: f32, v: f32, c: Rgb, s: u32) -> Px {
    let blot = fbm(u, v, 4, 5, s);
    let grain = fbm(u, v, 64, 2, s + 5);
    // Редкие мелкие раковины и следы стыков опалубки.
    let (d, _, id) = pebbles(u, v, 30, s + 11);
    let hole = if id > 0.78 { step(0.08, 0.17, d) } else { 1.0 };
    let streak = noise(u, v, 34, 2, s + 13);
    px(mul(c, (0.84 + 0.22 * blot) * (0.94 + 0.12 * grain) * (0.8 + 0.2 * hole) * (0.95 + 0.08 * streak)), grain * 0.002 + hole * 0.002, 0.9)
}
fn painted(u: f32, v: f32, c: Rgb, s: u32) -> Px {
    let rust = step(0.66, 0.78, fbm(u, v, 5, 4, s));
    let dirt = fbm(u, v, 3, 3, s + 4);
    let mut p = px(mix(mul(c, 0.8 + 0.3 * dirt), rgb(0x6d3b1e), rust * 0.85), 0.002 * rust, 0.35 + 0.5 * rust);
    p.h += 0.001 * noise(u, v, 60, 60, s + 8);
    p
}
fn foliage(u: f32, v: f32, a: Rgb, b: Rgb, f: i32, hole: f32, s: u32) -> Px {
    let (d, e, id) = pebbles(u, v, f, s);
    let (_, _, big) = pebbles(u, v, f / 2, s + 5);
    let vein = step(0.0, 0.35, e - d);
    let mut p = px(mul(mix(a, b, id * 0.8 + big * 0.2), 0.45 + 0.75 * vein), vein * 0.03 + id * 0.02, 0.85);
    // Просветы между листьями.
    p.a = if big * 0.6 + id * 0.4 < hole && d > 0.25 || vein < 0.12 { 0.0 } else { 1.0 };
    p
}
fn grass(u: f32, v: f32, a: Rgb, b: Rgb, s: u32) -> Px {
    let patch = fbm(u, v, 4, 4, s);
    let grain = noise(u, v, 128, 128, s + 3);
    let dry = step(0.56, 0.72, fbm(u, v, 5, 3, s + 6));
    // Лежащие стебли двух размеров, между ними тёмная земля.
    let (lie, id) = stems(u, v, 26, s + 11).max(stems(u, v, 40, s + 17));
    let c = mix(mix(a, b, patch * 0.6 + id * 0.4), rgb(0x8c7f4a), dry * 0.35 + 0.35 * step(0.80, 0.84, (id * 7.0).fract()));
    let soil = mix(mul(a, 0.62), rgb(0x3a3222), 0.35);
    px(mul(mix(soil, c, 0.35 + 0.65 * lie), 0.82 + 0.3 * grain), lie * 0.02 + grain * 0.004, 0.95)
}
/// Стебли, лежащие как попало: насколько точка на стебле и случайное число верхнего из них.
fn stems(u: f32, v: f32, f: i32, s: u32) -> Stem {
    let (x, y) = (u * f as f32, v * f as f32);
    let (i, j) = (x.floor() as i32, y.floor() as i32);
    let mut top = Stem(0.0, 0.0);
    for dj in -1..=1 {
        for di in -1..=1 {
            let (p, q) = ((i + di).rem_euclid(f), (j + dj).rem_euclid(f));
            let id = hash(p, q, s);
            if id < top.1 {
                continue;
            }
            let (px, py) = (x - (i + di) as f32 - hash(p, q, s + 1), y - (j + dj) as f32 - hash(p, q, s + 2));
            let (cx, cy) = (hash(p, q, s + 3) - 0.5, hash(p, q, s + 4) - 0.5);
            let l = (cx * cx + cy * cy).sqrt().max(0.01);
            let (along, off) = ((px * cx + py * cy) / l, (py * cx - px * cy) / l);
            // Стебель чуть изогнут и сходит на нет к концам.
            let t = along / 0.85;
            let wide = 0.13 * (1.0 - t * t);
            let d = (off - 0.12 * t * t).abs();
            if d < wide {
                top = Stem(1.0 - 0.6 * d / wide, id);
            }
        }
    }
    top
}
struct Stem(f32, f32);
impl Stem {
    fn max(self, other: Stem) -> (f32, f32) {
        if self.0 >= other.0 { (self.0, self.1) } else { (other.0 * 0.8, other.1) }
    }
}
/// Дверное полотно на два блока: y от 0 внизу до 2 наверху.
fn door(u: f32, y: f32, c: Rgb, s: u32) -> Px {
    let grain = noise(u, y / 2.0, 60, 5, s);
    let frame = 1.0 - rect(u, y, [0.06, 0.03, 0.94, 1.95], 0.005);
    let mut c = mul(c, 0.8 + 0.3 * grain);
    let mut h = 0.0;
    for r in [[0.2, 0.15, 0.8, 0.8], [0.2, 1.0, 0.8, 1.8]] {
        let (out, inn) = (rect(u, y, r, 0.01), rect(u, y, [r[0] + 0.05, r[1] + 0.05, r[2] - 0.05, r[3] - 0.05], 0.01));
        h += -0.02 * out + 0.015 * inn;
        c = mul(c, 1.0 - 0.3 * (out - inn));
    }
    px(mix(c, mul(c, 0.55), frame), h + frame * 0.01, 0.6)
}
fn handle(p: Px, u: f32, y: f32) -> Px {
    let k = rect(u, y, [0.82, 0.88, 0.9, 1.06], 0.006);
    let knob = rect(u, y, [0.74, 0.96, 0.9, 0.99], 0.006);
    let k = k.max(knob);
    px(mix(p.c, rgb(0xb9b2a0), k), p.h + k * 0.02, p.r + (0.3 - p.r) * k)
}
/// Деревянная дверь, закрытая на врезной замок: накладка со скважиной и глазок.
fn locked(u: f32, y: f32) -> Px {
    let mut p = handle(door(u, y, rgb(0x6f4424), 60), u, y);
    let plate = rect(u, y, [0.8, 1.16, 0.92, 1.34], 0.006);
    let hole = rect(u, y, [0.845, 1.2, 0.875, 1.29], 0.005);
    p.c = mix(mix(p.c, rgb(0xc9c3b0), plate), rgb(0x100e0c), hole);
    p.h += plate * 0.015 - hole * 0.03;
    p.r += (0.3 - p.r) * plate;
    let eye = ((u - 0.5).powi(2) + (y - 1.5).powi(2)).sqrt();
    let (ring, glass) = (step(0.03, 0.024, eye), step(0.017, 0.012, eye));
    p.c = mix(mix(p.c, rgb(0xb9b2a0), ring), rgb(0x100e0c), glass);
    p
}
/// Обитая железом дверь с замком.
fn iron_door(u: f32, y: f32) -> Px {
    let rust = step(0.6, 0.8, fbm(u, y / 2.0, 5, 4, 71));
    let mut p = px(mix(mul(rgb(0x5a4a40), 0.85 + 0.3 * fbm(u, y / 2.0, 4, 4, 70)), rgb(0x7a4526), rust * 0.7), 0.0, 0.5 + 0.3 * rust);
    let frame = 1.0 - rect(u, y, [0.08, 0.05, 0.92, 1.93], 0.005);
    p.c = mul(p.c, 1.0 - 0.35 * frame);
    p.h += frame * 0.012;
    // Заклёпки по краю.
    let (a, b) = ((u * 8.0).fract() - 0.5, (y * 8.0).fract() - 0.5);
    let near = !(0.14..=0.86).contains(&u) || !(0.12..=1.86).contains(&y);
    if near && a * a + b * b < 0.02 {
        p.c = mul(p.c, 1.5);
        p.h += 0.02;
    }
    // Замок с накладкой и скважиной.
    let plate = rect(u, y, [0.74, 0.84, 0.9, 1.12], 0.006);
    let hole = rect(u, y, [0.8, 0.9, 0.84, 0.98], 0.006);
    p.c = mix(mix(p.c, rgb(0xc9c3b0), plate), rgb(0x100e0c), hole);
    p.h += plate * 0.015 - hole * 0.03;
    p.r += (0.3 - p.r) * plate;
    p
}
/// Дверь, заколоченная досками.
fn planked(u: f32, y: f32) -> Px {
    let mut p = mul_px(door(u, y, rgb(0x6b4a30), 60), 0.6);
    for (i, (mid, tilt)) in [(0.3, 0.12), (0.72, -0.1), (1.15, 0.06), (1.62, -0.14)].into_iter().enumerate() {
        let at = mid + (u - 0.5) * tilt;
        let d = (y - at).abs();
        if d < 0.115 {
            let g = noise(u, y / 2.0, 6, 90, 80 + i as u32);
            let mut c = mul(mix(rgb(0xb08a55), rgb(0x7d5a34), g), 0.55 + 0.45 * step(0.115, 0.09, d));
            for x in [0.07, 0.93] {
                if (u - x).powi(2) + (y - at).powi(2) < 0.0004 {
                    c = rgb(0x2a2a2a);
                }
            }
            p = px(c, 0.03 + g * 0.004, 0.85);
        }
    }
    p
}
fn mul_px(mut p: Px, k: f32) -> Px {
    p.c = mul(p.c, k);
    p
}
/// Дверцы шкафа: n штук с ручками.
fn doors(u: f32, v: f32, n: i32, base: Px, knob: f32) -> Px {
    let x = u * n as f32;
    let k = x.floor() as i32;
    let f = x - k as f32;
    let gap = inner(f, v, 0.035, 0.025);
    let (a, b) = (rect(f, v, [0.12, 0.1, 0.88, 0.9], 0.015), rect(f, v, [0.17, 0.14, 0.83, 0.86], 0.015));
    let mut p = mul_px(base, (0.3 + 0.7 * gap) * (1.0 - 0.25 * (a - b)));
    p.h += gap * 0.02 - (a - b) * 0.012;
    let hx = if k % 2 == 0 { 0.9 } else { 0.1 };
    if ((f - hx) / n as f32).abs() < 0.013 && (v - knob).abs() < 0.07 {
        p = px(rgb(0xc8bfa6), p.h + 0.03, 0.3);
    }
    p
}

/// Высота над полом этажа, 0..2 м, по месту на слое: этаж в четыре блока, повтор текстуры в два.
fn elev(v: f32) -> f32 {
    (0.5 - v).rem_euclid(1.0) * 2.0
}
/// Крашеный низ стены с линейкой, выше побелка.
fn dado(u: f32, v: f32, c: Rgb, s: u32) -> Px {
    let h = elev(v);
    let up = step(1.5, 1.506, h);
    let line = step(1.484, 1.488, h) * (1.0 - up);
    let chip = step(0.71, 0.72, fbm(u, v, 7, 5, s)) * (1.0 - up);
    // Внизу краску обтёрли и забрызгали.
    let foot = step(0.45, 0.0, h + 0.25 * fbm(u, v, 6, 3, s + 1));
    let dirt = fbm(u, v, 3, 4, s + 2);
    let lime = mul(rgb(0xbdb9ac), 0.86 + 0.2 * fbm(u, v, 4, 4, s + 3));
    let oil = mix(mul(c, (0.84 + 0.24 * dirt) * (1.0 - 0.3 * foot)), rgb(0xa39d90), chip);
    px(mix(mix(oil, mul(c, 0.5), line), lime, up), -chip * 0.008 + 0.0015 * noise(u, v, 70, 70, s + 4), 0.45 + 0.4 * up + 0.3 * chip)
}
/// Цветок из n лепестков.
fn rosette(a: f32, b: f32, n: f32, r: f32) -> f32 {
    let d = (a * a + b * b).sqrt();
    step(0.02, -0.02, d - r * (0.72 + 0.28 * (b.atan2(a) * n).cos()))
}
/// Почка, лист: вытянутое пятно.
fn bud(a: f32, b: f32, r: f32) -> f32 {
    step(1.1, 0.8, ((a / r).powi(2) * 2.2 + (b / r).powi(2) * 0.8).sqrt())
}
/// Дамасский рисунок: медальоны в шахматном порядке.
fn damask(u: f32, v: f32, nu: i32, nv: i32) -> f32 {
    let t = std::f32::consts::TAU;
    let (x, y) = (u * nu as f32 * t, v * nv as f32 * t);
    let w = x.cos() * y.cos() + 0.45 * (x * 2.0).cos() * (y * 3.0).cos() + 0.3 * (x * 3.0).cos() * y.cos();
    let vein = step(0.0, 0.12, (w - 0.75).abs());
    step(0.32, 0.42, w) * vein + step(0.42, 0.32, (w + 0.95).abs() + 0.2) * 0.5
}
/// Шпон: длинные волокна вдоль V, без досок.
fn veneer(u: f32, v: f32, a: Rgb, b: Rgb, s: u32) -> Px {
    let wave = fbm(u, v, 3, 3, s) * 0.25;
    let g = noise(u + wave, v, 26, 2, s + 1) * 0.5 + noise(u + wave, v, 90, 4, s + 2) * 0.35 + noise(u, v, 256, 10, s + 3) * 0.15;
    let worn = fbm(u, v, 4, 4, s + 4);
    px(mul(mix(a, b, g), 0.86 + 0.2 * worn), g * 0.001, 0.38 + 0.25 * worn)
}

/// Краски клеток слоя `Swatch`: цвет и шероховатость. Номера — `decor::paint`.
pub const SWATCH: [(u32, f32); 64] = [
    (0xcfcdc1, 0.35), (0xd2c6a6, 0.5), (0x93a68e, 0.5), (0x869fad, 0.5), (0x62302e, 0.8), (0x2f3a4e, 0.8), (0x232120, 0.55), (0x868682, 0.5),
    (0xb4b8ba, 0.22), (0xa38647, 0.3), (0x3a281b, 0.6), (0x684730, 0.6), (0xa87f4b, 0.55), (0xbda57c, 0.6), (0x8f4c37, 0.7), (0xa98a3f, 0.7),
    (0x3c4d3e, 0.5), (0x2b4238, 0.75), (0xcfc9b5, 0.9), (0x282828, 0.8), (0xbcb9ac, 0.5), (0x9c7b52, 0.85), (0x8d2d25, 0.5), (0xb89a3c, 0.5),
    (0x365680, 0.5), (0x4e6b4d, 0.15), (0x452d18, 0.15), (0xd9d5c4, 0.25), (0x9a9d9c, 0.3), (0xac837d, 0.8), (0x4d7976, 0.6), (0x67653f, 0.8),
    (0x74777a, 0.35), (0x5a615c, 0.5), (0x1a2523, 0.12), (0x8fa3a4, 0.1), (0x5e4a3a, 0.9), (0x7c6a54, 0.9), (0xa8a294, 0.9), (0xe0ddd0, 0.6),
    (0xd3b184, 0.5), (0xb18345, 0.5), (0x7a5233, 0.5), (0x46332a, 0.5), (0xaea698, 0.5), (0x74382a, 0.5), (0x93a487, 0.8), (0xc0958b, 0.8),
    (0xd4c19c, 0.8), (0x3e4246, 0.8), (0xaf5a35, 0.8), (0x22634f, 0.8), (0x632f42, 0.8), (0xc59634, 0.8), (0xc0ced3, 0.8), (0xa197b5, 0.8),
    (0x667584, 0.8), (0xe8e1ce, 0.8), (0x285a67, 0.8), (0xa66433, 0.6), (0xbfb39f, 0.8), (0xdfb693, 0.8), (0x959359, 0.8), (0xf0eee6, 0.8),
];

/// Клетки слоя `Art`: 0–6 картины и снимки, 7 детский рисунок, 8 часы, 9 отрывной календарь, 10 вышивка, 11 карта, 12 ящики, 13 счётчик, 14 таблица окулиста, 15 зеркало.
fn art(k: usize, u: f32, v: f32) -> Px {
    let s = 200 + k as u32 * 5;
    let n = |f: i32, o: u32| fbm(u, v, f, 4, s + o);
    let mut r = 0.7;
    let c = match k {
        0 => {
            // Озеро, берёзы на берегу.
            let far = 0.44 + 0.05 * noise(u, 0.0, 7, 1, s);
            let mut c = if v < far { mix(rgb(0xb8b79c), rgb(0x8fa3a4), 1.0 - v * 1.8) } else if v < 0.52 { rgb(0x4d5f42) } else if v < 0.76 { mix(rgb(0x6d8a92), rgb(0x9bab9f), n(9, 1)) } else { mix(rgb(0x5f6d3a), rgb(0x8a8246), n(9, 2)) };
            for (x, w) in [(0.16, 0.022), (0.24, 0.015), (0.8, 0.02)] {
                if (u - x - (v - 0.5) * 0.04).abs() < w && v > 0.12 && v < 0.84 {
                    c = if noise(u, v, 6, 26, s + 3) > 0.68 { rgb(0x33302c) } else { rgb(0xd8d5c6) };
                }
                if (u - x).powi(2) * 1.6 + (v - 0.2).powi(2) < 0.02 + 0.02 * n(8, 4) {
                    c = mix(c, mix(rgb(0x9a8a3a), rgb(0x5f7038), n(16, 5)), 0.85);
                }
            }
            c
        }
        1 => {
            // Горы.
            let a = 0.32 + 0.35 * (u - 0.55).abs() + 0.12 * noise(u, 0.0, 9, 1, s);
            let b = 0.62 + 0.16 * noise(u, 0.3, 4, 1, s + 1);
            if v > b { mix(rgb(0x37452f), rgb(0x5c6b3e), n(10, 2)) } else if v > a { mix(rgb(0x5e6a78), rgb(0xd5d6d0), step(0.16, 0.05, v - a) * step(0.35, 0.6, n(8, 3))) } else { mix(rgb(0x9fb2b8), rgb(0xd6c9a6), v * 1.6) }
        }
        2 => {
            // Натюрморт: ваза с сиренью на столе.
            let mut c = if v > 0.74 { mix(rgb(0x6d4a2e), rgb(0x875f3b), n(6, 1)) } else { mix(rgb(0x4a4236), rgb(0x77694f), n(3, 2)) };
            let w = 0.1 + 0.04 * ((v - 0.55) * 9.0).sin();
            if (0.5..0.82).contains(&v) && (u - 0.5).abs() < w {
                c = mix(rgb(0x35556a), rgb(0x8fabb4), step(0.05, 0.0, (u - 0.46).abs()));
            }
            if (u - 0.5).powi(2) * 0.8 + (v - 0.33).powi(2) < 0.045 + 0.02 * n(9, 3) {
                c = if n(20, 4) > 0.53 { rgb(0xa695b3) } else { rgb(0x4f6340) };
            }
            c
        }
        3 | 5 => {
            // Старый снимок: один человек или семья.
            let mut c = mix(rgb(0x8d7c61), rgb(0xb6a585), 1.0 - v + 0.2 * n(4, 1));
            let who: &[(f32, f32, f32)] = if k == 3 { &[(0.5, 0.4, 1.0)] } else { &[(0.3, 0.36, 0.62), (0.64, 0.33, 0.66), (0.47, 0.58, 0.5)] };
            for &(x, y, z) in who {
                let body = ((u - x) / (0.3 * z)).powi(2) + ((v - y - 0.52 * z) / (0.34 * z)).powi(2);
                if body < 1.0 {
                    c = mix(rgb(0x3a3126), rgb(0x57493a), (u - x) * 3.0 + 0.5);
                }
                let head = ((u - x) / (0.115 * z)).powi(2) + ((v - y) / (0.15 * z)).powi(2);
                if head < 1.0 {
                    c = mix(rgb(0xc9b48e), rgb(0x9c8662), (u - x) * 5.0 + 0.4);
                    if v < y - 0.06 * z {
                        c = rgb(0x3d3022);
                    }
                }
            }
            if inner(u, v, 0.1, 0.1) < 0.5 { rgb(0xcfc6ad) } else { c }
        }
        4 => {
            // Море и парусник.
            let mut c = if v < 0.55 { mix(rgb(0x8c9ea3), rgb(0xcdbf9c), v * 1.7) } else { mix(rgb(0x2f4f5c), rgb(0x5f828a), noise(u, v, 6, 30, s)) };
            let (a, b) = (u - 0.56, v - 0.55);
            if (0.0..0.06).contains(&b) && a.abs() < 0.15 - b * 0.8 {
                c = rgb(0x4a3020);
            } else if b < 0.0 && b > -0.32 && (a > 0.01 && a < (b + 0.32) * 0.45 || a < -0.01 && a > -(b + 0.27) * 0.4) {
                c = rgb(0xd9d2ba);
            }
            c
        }
        6 => {
            // Абстракция: прямоугольники.
            let mut c = rgb(0xb9ad92);
            for (q, h) in [([0.12, 0.15, 0.55, 0.5], 0x8f4c37), ([0.42, 0.36, 0.86, 0.66], 0x3f5660), ([0.2, 0.56, 0.5, 0.86], 0xa98a3f), ([0.62, 0.14, 0.8, 0.34], 0x33302c)] {
                c = mix(c, rgb(h), rect(u, v, q, 0.004) * 0.92);
            }
            mul(c, 0.88 + 0.2 * n(24, 1))
        }
        7 => {
            // Детский рисунок: дом, солнце, трава.
            let mut c = rgb(0xd6d0bd);
            let pen = step(0.32, 0.45, noise(u, v, 40, 90, s));
            let mut put = |k: f32, h: u32| c = mix(c, rgb(h), k * (0.5 + 0.5 * pen));
            put(rect(u, v, [0.28, 0.45, 0.68, 0.8], 0.006), 0xa9653f);
            put(step(0.0, 0.01, v - 0.24 - (u - 0.48).abs() * 0.8) * step(0.45, 0.44, v), 0x8d2d25);
            put(rect(u, v, [0.42, 0.54, 0.55, 0.66], 0.005), 0x365680);
            put(step(0.105, 0.1, ((u - 0.82).powi(2) + (v - 0.17).powi(2)).sqrt()), 0xb89a3c);
            put(step(0.79, 0.81, v), 0x4e6b4d);
            c
        }
        8 => {
            // Часы встали без двадцати пяти четыре.
            let (a, b) = (u - 0.5, v - 0.5);
            let d = (a * a + b * b).sqrt();
            let t = (b.atan2(a) / std::f32::consts::TAU * 12.0).rem_euclid(1.0);
            let mark = f32::from(u8::from(t.min(1.0 - t) * d < 0.018)) * step(0.33, 0.34, d) * step(0.42, 0.41, d);
            let hand = |ang: f32, len: f32, w: f32| {
                let (s, c) = ang.sin_cos();
                let (l, o) = (a * s - b * c, a * c + b * s);
                f32::from(u8::from(o.abs() < w && (-0.04..len).contains(&l)))
            };
            let t = std::f32::consts::TAU;
            let ink = mark.max(hand(t * 3.58 / 12.0, 0.2, 0.02)).max(hand(t * 35.0 / 60.0, 0.32, 0.013));
            r = 0.35;
            if d > 0.46 { rgb(0x4a3020) } else { mix(rgb(0xd5d0bf), rgb(0x232120), ink) }
        }
        9 => {
            // Отрывной календарь: 14.
            let c = if v < 0.2 { rgb(0x8d2d25) } else { rgb(0xd6d0bd) };
            let one = rect(u, v, [0.32, 0.32, 0.38, 0.76], 0.004).max(rect(u, v, [0.25, 0.36, 0.36, 0.41], 0.004));
            let four = rect(u, v, [0.66, 0.32, 0.72, 0.76], 0.004).max(rect(u, v, [0.48, 0.56, 0.78, 0.615], 0.004)).max(rect(u, v, [0.48, 0.32, 0.54, 0.6], 0.004));
            mix(c, rgb(0x232120), one.max(four))
        }
        10 => {
            // Вышивка крестом: маки в рамке из уголков.
            let (x, y) = ((u * 40.0).floor() / 40.0 + 0.0125, (v * 40.0).floor() / 40.0 + 0.0125);
            let mut c = rgb(0xcdc5ad);
            for (a, b, z) in [(0.35, 0.36, 0.13), (0.64, 0.3, 0.1), (0.55, 0.52, 0.12)] {
                let d = ((x - a).powi(2) + (y - b).powi(2)).sqrt();
                if (x - a + (y - b) * 0.2).abs() < 0.014 && y > b && y < 0.84 || ((x - a - 0.07).powi(2) * 3.0 + (y - 0.7).powi(2)) < 0.004 {
                    c = rgb(0x4e6b4d);
                }
                if d < z {
                    c = if d < z * 0.3 { rgb(0x232120) } else { mix(rgb(0x8d2d25), rgb(0xac5a45), hash((u * 40.0) as i32, (v * 40.0) as i32, s)) };
                }
            }
            if inner(x, y, 0.07, 0.07) < 0.5 && ((x * 40.0) as i32 + (y * 40.0) as i32) % 4 < 2 {
                c = rgb(0x7a4a30);
            }
            let (a, b) = ((u * 40.0).fract() - 0.5, (v * 40.0).fract() - 0.5);
            mul(c, 0.78 + 0.3 * step(0.2, 0.05, (a.abs() - b.abs()).abs()))
        }
        11 => {
            // Карта: материки и сетка.
            let land = step(0.53, 0.54, fbm(u, v, 3, 5, s + 1));
            let grid = step(0.012, 0.006, ((u * 8.0).fract() - 0.5).abs().min(((v * 6.0).fract() - 0.5).abs()) * 0.5);
            let c = mix(mix(rgb(0x7d9aa5), mix(rgb(0xb7a56f), rgb(0x7f8f5a), n(5, 2)), land), rgb(0x55707c), grid * 0.6);
            if inner(u, v, 0.05, 0.05) < 0.5 { rgb(0xcfc9b5) } else { c }
        }
        12 => {
            // Почтовый ящик: щель, замочек, дырочки.
            let rust = step(0.62, 0.7, n(5, 1));
            let gap = inner(u, v, 0.05, 0.05);
            let slot = rect(u, v, [0.2, 0.18, 0.8, 0.27], 0.01);
            let lock = step(0.045, 0.035, ((u - 0.5).powi(2) + (v - 0.44).powi(2)).sqrt());
            let hole = (0..3).map(|i| step(0.035, 0.025, ((u - 0.38 - 0.12 * i as f32).powi(2) + (v - 0.74).powi(2)).sqrt())).fold(0.0, f32::max);
            r = 0.45;
            mix(mix(mul(mix(rgb(0x4f6d83), rgb(0x6d4128), rust * 0.6), 0.45 + 0.55 * gap), rgb(0x15161a), slot.max(hole)), rgb(0xb4b8ba), lock)
        }
        13 => {
            // Счётчик: окошко с цифрами и диск.
            let mut c = rgb(0x26282a);
            c = mix(c, rgb(0x8fa3a4), rect(u, v, [0.12, 0.1, 0.88, 0.66], 0.01) * 0.5);
            c = mix(c, rgb(0xd0ccbc), rect(u, v, [0.2, 0.2, 0.8, 0.36], 0.005));
            for i in 0..5 {
                let x = 0.24 + 0.11 * i as f32;
                c = mix(c, rgb(0x15161a), rect(u, v, [x, 0.22, x + 0.085, 0.34], 0.004));
            }
            mix(c, rgb(0xb4b8ba), rect(u, v, [0.2, 0.46, 0.8, 0.5], 0.004))
        }
        14 => {
            // Таблица для проверки зрения: кольца с разрывом, книзу мельче.
            let mut c = rgb(0xd6d0bd);
            let (mut y, mut z) = (0.13, 0.085);
            for row in 0..6 {
                let n = row + 1 + row / 2;
                for i in 0..n {
                    let (a, b) = (u - 0.5 - (i as f32 - (n - 1) as f32 * 0.5) * (0.66 / n as f32).min(0.3), v - y);
                    let d = (a * a + b * b).sqrt();
                    let q = (hash(row, i, s) * 3.99) as i32;
                    let (along, off) = [(a, b), (-a, b), (b, a), (-b, a)][q as usize];
                    if d < z && d > z * 0.6 && !(along > 0.0 && off.abs() < z * 0.2) {
                        c = rgb(0x232120);
                    }
                }
                y += z + z * 0.72 + 0.05;
                z *= 0.72;
            }
            c
        }
        _ => {
            // Зеркало: мутное, с пятнами по краю.
            let e = inner(u, v, 0.16, 0.12);
            r = 0.1 + 0.4 * (1.0 - e);
            mix(rgb(0x6f6a5c), mix(rgb(0x6c7b7d), rgb(0xa9b3b0), step(0.35, 0.0, (u + v * 0.5 - 0.7).abs())), 0.5 + 0.5 * e)
        }
    };
    px(mul(c, 0.9 + 0.14 * n(3, 9)), 0.0, r)
}

/// Разметка: белая полоса с потёртостями. t — поперёк дороги.
fn stripe(u: f32, v: f32, t: f32) -> Px {
    let mut p = paint(L::Asphalt, u * 0.25, v * 0.25);
    let worn = step(0.35, 0.55, fbm(u, v, 9, 3, 41));
    let k = step(0.38, 0.4, t) * step(0.62, 0.6, t) * worn;
    p.c = mix(p.c, rgb(0xd8d5c8), k * 0.9);
    p.h += k * 0.002;
    p
}

/// Точка слоя. u вправо, v вниз, обе 0..1.
pub fn paint(l: L, u: f32, v: f32) -> Px {
    match l {
        L::Grass => grass(u, v, rgb(0x3c4f27), rgb(0x647a3e), 1),
        L::Moss => grass(u, v, rgb(0x37502c), rgb(0x5d7a45), 2),
        L::GrassSide => {
            let edge = 0.16 + 0.14 * noise(u, 0.0, 24, 1, 3) + 0.06 * noise(u, 0.0, 64, 1, 4);
            let k = step(edge + 0.02, edge - 0.02, v);
            let (d, g) = (paint(L::Dirt, u * 0.25, v * 0.25), paint(L::Grass, u * 0.25, v * 0.25));
            px(mix(d.c, g.c, k), d.h + k * 0.02, 0.95)
        }
        L::Dirt => {
            let (d, e, id) = pebbles(u, v, 26, 5);
            let stone = if id > 0.7 { step(0.02, 0.2, e - d) } else { 0.0 };
            let f = fbm(u, v, 8, 5, 6);
            px(mix(mix(rgb(0x4a3826), rgb(0x75593b), f), rgb(0x857a6a), stone * 0.6), f * 0.02 + stone * 0.02, 0.97)
        }
        L::Sand => {
            let f = fbm(u, v, 6, 4, 7);
            let wave = ((v * 24.0 + f * 5.0) * std::f32::consts::TAU).sin() * 0.5 + 0.5;
            let g = noise(u, v, 128, 128, 8);
            px(mul(mix(rgb(0xb79c68), rgb(0xd6bd88), f * 0.7 + wave * 0.2), 0.88 + 0.2 * g), wave * 0.012 + g * 0.004, 0.95)
        }
        L::Water => {
            let f = fbm(u, v, 5, 4, 9);
            // Рябь: её наклоны читает water.wesl, цвет слоя идёт на лужи и мелочи.
            let mut p = px(mix(rgb(0x142b28), rgb(0x27433c), f), ripples(u, v), 0.08);
            // Вода мутная: дно в ней едва видно и только у самого берега.
            p.a = 0.955;
            p
        }
        L::Asphalt => {
            let (d, e, id) = pebbles(u, v, 100, 10);
            let stone = step(0.0, 0.3, e - d);
            let blot = fbm(u, v, 4, 4, 11);
            let crack = step(0.0, 0.007, (fbm(u, v, 3, 5, 12) - 0.5).abs());
            let patch = step(0.62, 0.64, fbm(u, v, 2, 3, 13));
            let c = mul(mix(rgb(0x3a3a3c), rgb(0x5e5d5b), id * 0.5 + blot * 0.5), (0.8 + 0.25 * stone) * (1.0 - 0.09 * patch));
            px(mul(c, 0.5 + 0.5 * crack), stone * 0.004 - (1.0 - crack) * 0.02, 0.88)
        }
        L::MarkX => stripe(u, v, v),
        L::MarkZ => stripe(u, v, u),
        L::Walk => {
            // Тротуарная плитка полметра на полметра.
            let (x, y, id) = courses(u, v, 4, 4, 0.0, 14);
            let k = inner(x, y, 0.04, 0.04);
            let f = fbm(u, v, 24, 3, 15);
            let broken = if id > 0.86 { rift(0.03, fbm(u, v, 5, 4, 16)) } else { 1.0 };
            px(mul(mix(rgb(0x4e4c46), rgb(0x99958b), k * broken), 0.72 + 0.2 * f + 0.2 * id), k * 0.014 + f * 0.003 + id * 0.004, 0.9)
        }
        L::Concrete => concrete(u, v, rgb(0x96938c), 17),
        L::Panel | L::PanelB => {
            // Панель 2 на 2 метра: крошка и промазанные чёрным швы.
            let c = if l == L::Panel { rgb(0xa9a59a) } else { rgb(0x848f97) };
            let (d, e, id) = pebbles(u, v, 56, 18);
            // На подробном слое крошку сеет `grain`: здешние куски встали бы под ней мозаикой.
            let stone = if ROUND.get() { 0.4 } else { step(0.0, 0.25, e - d) };
            let seam = inner(u, v, 0.012, 0.012);
            let tar = inner(u, v, 0.03, 0.03);
            let drip = step(0.55, 0.8, noise(u, v, 26, 2, 19)) * (1.0 - v) * 0.12;
            let blot = fbm(u, v, 3, 4, 20);
            let k = (0.92 + 0.1 * blot) * (0.85 + 0.2 * if ROUND.get() { 0.5 } else { id } * stone) * (1.0 - drip);
            px(mul(mix(rgb(0x3a3835), mul(c, k), 0.35 + 0.65 * tar), 0.3 + 0.7 * seam), seam * 0.02 + stone * 0.003, 0.93)
        }
        L::Brick | L::BrickY | L::BrickW | L::Clinker => {
            let (a, b, m) = match l {
                L::Brick => (rgb(0x673629), rgb(0x8c5441), rgb(0x86807a)),
                L::Clinker => (rgb(0x3e2b28), rgb(0x5f443b), rgb(0x6e6963)),
                L::BrickW => (rgb(0x9a968c), rgb(0xb8b4aa), rgb(0x7c7871)),
                _ => (rgb(0x9c8860), rgb(0xb7a47d), rgb(0x8a8578)),
            };
            let (x, y, id) = courses(u, v, 8, 24, 0.5, 21);
            let k = inner(x, y, 0.045, 0.12);
            let f = fbm(u, v, 40, 3, 22);
            let soot = fbm(u, v, 3, 4, 23);
            let c = mix(mul(m, 0.8 + 0.3 * f), mul(mix(a, b, id), 0.72 + 0.4 * f), k);
            px(mul(c, 0.92 + 0.12 * soot), k * 0.016 + f * 0.005, 0.9)
        }
        L::Stucco => plaster(u, v, rgb(0xbcab86), 24),
        L::StuccoG => plaster(u, v, rgb(0x8d9884), 25),
        L::StuccoR => plaster(u, v, rgb(0xb27c66), 102),
        L::StuccoB => plaster(u, v, rgb(0x93a3a8), 103),
        L::StuccoY => plaster(u, v, rgb(0xc09a55), 114),
        L::Siding => {
            // Доски внахлёст: у нижнего края каждой тень.
            let y = (v * 12.0).fract();
            let id = hash((v * 12.0).floor() as i32, 0, 115);
            let lap = step(0.0, 0.12, y) * (1.0 - 0.35 * step(0.86, 1.0, y));
            let dirt = fbm(u, v, 3, 4, 116);
            let peel = step(0.68, 0.72, fbm(u, v, 9, 4, 117));
            let c = mix(mul(rgb(0xa9ad98), 0.86 + 0.16 * dirt + 0.05 * id), rgb(0x7d6a52), peel * 0.8);
            px(mul(c, 0.55 + 0.45 * lap), (1.0 - y) * 0.012, 0.7)
        }
        L::Paver => {
            let (x, y, id) = courses(u, v, 8, 16, 0.5, 118);
            let k = inner(x, y, 0.06, 0.12);
            let f = fbm(u, v, 30, 3, 119);
            let worn = fbm(u, v, 3, 4, 120);
            let c = if id > 0.55 { mix(rgb(0x6f5046), rgb(0x84645a), f) } else { mix(rgb(0x66635e), rgb(0x807c75), f) };
            px(mul(mix(rgb(0x3f3c36), c, k), 0.8 + 0.25 * worn), k * 0.014 + f * 0.003, 0.88)
        }
        L::Granite => {
            let (d, e, id) = pebbles(u, v, 90, 121);
            let fleck = step(0.0, 0.3, e - d);
            let seam = inner(u, (v * 2.0).fract(), 0.008, 0.016);
            let blot = fbm(u, v, 3, 4, 122);
            let c = mix(rgb(0x5d5552), rgb(0x8f857f), id * 0.65 + blot * 0.35);
            px(mul(c, (0.8 + 0.2 * fleck) * (0.45 + 0.55 * seam)), seam * 0.008, 0.45 + 0.2 * blot)
        }
        L::Hedge => {
            let mut p = foliage(u, v, rgb(0x24381d), rgb(0x4a6431), 34, 0.0, 123);
            p.a = 1.0;
            p
        }
        L::PanelT => {
            // Мелкая плитка по панели: местами осыпалась до бетона.
            let (x, y, id) = courses(u, v, 24, 24, 0.0, 104);
            let k = inner(x, y, 0.07, 0.07);
            let gone = step(0.7, 0.72, fbm(u, v, 4, 4, 105));
            let seam = inner(u, v, 0.012, 0.012);
            let c = mix(rgb(0x7a7a74), mul(mix(rgb(0x8fa39c), rgb(0xb9c4b8), id), 0.85 + 0.2 * fbm(u, v, 3, 4, 106)), k * (1.0 - gone));
            px(mul(c, 0.4 + 0.6 * seam), (1.0 - gone) * k * 0.008 + seam * 0.02, 0.75)
        }
        L::Carpet => {
            // Красный ковёр: поле с ромбами, ворс гасит блики.
            let (a, b) = ((u * 4.0).fract() - 0.5, (v * 4.0).fract() - 0.5);
            let r = a.abs() + b.abs();
            let ring = step(0.34, 0.36, r) * step(0.46, 0.44, r);
            let eye = step(0.16, 0.14, r);
            let nap = noise(u, v, 128, 128, 107);
            let c = mix(mix(rgb(0x7a2320), rgb(0xc2a26a), ring), rgb(0x2f3b52), eye);
            px(mul(c, 0.7 + 0.35 * nap), nap * 0.006, 0.98)
        }
        L::Parquet => {
            // Ёлочка из коротких плашек.
            let (i, j) = ((u * 8.0).floor() as i32, (v * 8.0).floor() as i32);
            let (x, y) = ((u * 8.0).fract(), (v * 8.0).fract());
            let turn = (i + j) & 1 == 0;
            let (s, t) = if turn { (x, y) } else { (y, x) };
            let n = (s * 4.0).floor() as i32;
            let id = hash(i * 4 + n, j * 2 + i32::from(turn), 108);
            let grain = noise(if turn { u } else { v }, if turn { v } else { u }, 160, 12, 109);
            let gap = inner((s * 4.0).fract(), t, 0.06, 0.015);
            let worn = fbm(u, v, 4, 3, 110);
            px(mul(mix(rgb(0x7d5330), rgb(0xa97a49), id * 0.7 + grain * 0.3), (0.55 + 0.45 * gap) * (0.82 + 0.25 * worn)), gap * 0.004, 0.55 + 0.25 * worn)
        }
        L::Lino => {
            let (x, y, id) = courses(u, v, 8, 8, 0.0, 111);
            let k = inner(x, y, 0.02, 0.02);
            let (d, e, _) = pebbles(u, v, 70, 112);
            let fleck = step(0.0, 0.2, e - d);
            let worn = fbm(u, v, 3, 4, 113);
            px(mul(mix(rgb(0x7d7460), rgb(0x9b8f72), id * 0.4 + 0.6 * fleck), (0.8 + 0.2 * k) * (0.75 + 0.35 * worn)), k * 0.002, 0.5 + 0.3 * worn)
        }
        L::Hob => {
            let mut p = paint(L::Enamel, u, v);
            for (x, y) in [(0.28, 0.3), (0.72, 0.3), (0.28, 0.72), (0.72, 0.72)] {
                let r = ((u - x).powi(2) + (v - y).powi(2)).sqrt();
                let k = step(0.17, 0.16, r);
                p.c = mix(p.c, mul(rgb(0x2a2826), 0.8 + 0.5 * step(0.4, 0.6, (r * 60.0).sin().abs())), k);
                p.h += k * 0.01;
            }
            p
        }
        L::Oven => {
            let mut p = paint(L::Enamel, u, v);
            let glass = rect(u, v, [0.2, 0.42, 0.8, 0.78], 0.01);
            let bar = rect(u, v, [0.15, 0.3, 0.85, 0.34], 0.006);
            let knobs = (0..5).map(|k| step(0.035, 0.03, ((u - 0.18 - 0.16 * k as f32).powi(2) + (v - 0.14).powi(2)).sqrt())).fold(0.0, f32::max);
            p.c = mix(mix(p.c, rgb(0x15161a), glass), rgb(0x55534f), bar.max(knobs));
            p.h += bar.max(knobs) * 0.02 - glass * 0.01;
            p
        }
        L::Board => board(u, v),
        L::Trim => {
            // Старая масляная краска: потёртая, кое-где до дерева и штукатурки.
            let (blot, grain) = (fbm(u, v, 4, 4, 121), fbm(u, v, 48, 2, 122));
            let peel = step(0.7, 0.74, fbm(u, v, 9, 4, 123));
            px(mix(mul(rgb(0xc2bcab), (0.84 + 0.22 * blot) * (0.95 + 0.1 * grain)), rgb(0x8f8268), peel * 0.6), grain * 0.002 - peel * 0.004, 0.8)
        }
        L::Tin => {
            // Оцинковка: пятна цинка и редкая ржавчина.
            let (blot, spot) = (fbm(u, v, 3, 4, 124), noise(u, v, 14, 14, 125));
            let rust = step(0.55, 0.85, fbm(u, v, 5, 4, 126));
            px(mix(mul(rgb(0x737a7e), 0.8 + 0.22 * blot + 0.1 * spot), rgb(0x6b5443), rust * 0.35), 0.001 * spot, 0.55 + 0.25 * rust)
        }
        L::Kerb => {
            // Бортовой камень метровыми кусками.
            let mut p = concrete(u, v, rgb(0xa29f96), 127);
            let joint = (u * 2.0).fract().min(1.0 - (u * 2.0).fract()).min((v * 2.0).fract().min(1.0 - (v * 2.0).fract()));
            let k = step(0.0, 0.015, joint);
            p.c = mul(p.c, 0.45 + 0.55 * k);
            p.h += k * 0.006;
            p
        }
        L::Wood => planks(u, v, 8, rgb(0x86704f), rgb(0xa68c67), 26),
        L::WoodD => planks(u, v, 8, rgb(0x4d3421), rgb(0x79573a), 27),
        L::Roof => {
            let f = fbm(u, v, 32, 3, 28);
            let blot = fbm(u, v, 3, 4, 29);
            let seam = step(0.0, 0.02, (u * 2.0).fract().min(1.0 - (u * 2.0).fract()));
            px(mul(mix(rgb(0x2f2f31), rgb(0x57554f), blot), (0.8 + 0.3 * f) * (0.7 + 0.3 * seam)), f * 0.006 + (1.0 - seam) * 0.01, 0.92)
        }
        L::RoofR => {
            // Черепица рядами, каждая плитка поднимается к нижнему краю.
            let (x, y, id) = courses(u, v, 8, 8, 0.5, 30);
            let k = inner(x, y, 0.06, 0.03);
            let round = 1.0 - (x - 0.5).powi(2) * 1.6;
            px(mul(mix(rgb(0x7a3322), rgb(0xa5503a), id), (0.4 + 0.6 * k) * (0.6 + 0.4 * y) * round), y * 0.04 * round, 0.8)
        }
        L::Metal => {
            // Профнастил с ржавчиной.
            let rib = ((u * 16.0 * std::f32::consts::TAU).sin() * 1.6).clamp(-1.0, 1.0) * 0.5 + 0.5;
            let mut p = painted(u, v, rgb(0x7d868a), 31);
            // Ржавчина бледная: на ровных скатах яркие пятна повторялись бы заметной сеткой.
            p.c = mul(mix(p.c, rgb(0x777d7e), 0.6), 0.75 + 0.3 * rib);
            p.h += rib * 0.02;
            p
        }
        L::Floor => {
            // Паркет: дощечки со сдвигом рядов.
            let (x, y, id) = courses(v, u, 3, 14, 0.5, 32);
            let k = inner(x, y, 0.008, 0.05);
            let g = noise(u, v + id, 14 * 9, 5, 33);
            let worn = fbm(u, v, 3, 4, 34);
            px(mul(mix(rgb(0x7a4d28), rgb(0xb07f49), id * 0.6 + g * 0.4), (0.35 + 0.65 * k) * (0.75 + 0.35 * worn)), k * 0.006, 0.45 + 0.35 * worn)
        }
        L::Tile => {
            let (x, y, id) = courses(u, v, 6, 6, 0.0, 35);
            let odd = ((u * 6.0) as i32 + (v * 6.0) as i32) & 1;
            let k = inner(x, y, 0.04, 0.04);
            let c = if odd == 1 { rgb(0xb9ab8f) } else { rgb(0x84634a) };
            let dirt = fbm(u, v, 4, 4, 36);
            px(mul(mix(rgb(0x3c352c), c, k), 0.72 + 0.3 * dirt + 0.12 * id), k * 0.008, 0.35 + 0.4 * dirt)
        }
        L::PaperA => {
            // Бежевые: узкие полосы, между ними букетики.
            let s = step(0.86, 0.94, ((u * 10.0).fract() - 0.5).abs() * 2.0);
            let (x, y, id) = courses(u, v, 10, 12, 0.5, 40);
            let (a, b) = (x - 0.5, (y - 0.5) * 0.83);
            let mut p = paper(u, v, rgb(0xc9b993), rgb(0xa89468), s, 41);
            let stem = step(0.03, 0.01, (a + 0.25 * b * b).abs()) * step(-0.02, 0.02, b) * step(0.3, 0.26, b);
            p.c = mix(p.c, rgb(0x66754d), stem.max(bud(a - 0.1, b - 0.16, 0.055)).max(bud(a + 0.1, b - 0.12, 0.05)) * 0.8);
            p.c = mix(p.c, mix(rgb(0x9a5648), rgb(0xb07a5c), id), rosette(a, b + 0.05, 5.0, 0.15) * 0.85);
            p
        }
        L::PaperB => {
            // Зелёная сетка с узелком.
            let (a, b) = ((u * 8.0 + v * 8.0).fract() - 0.5, (u * 8.0 - v * 8.0).rem_euclid(1.0) - 0.5);
            let line = step(0.44, 0.47, a.abs().max(b.abs())) * 0.55;
            let dot = rosette(a, b, 4.0, 0.12);
            paper(u, v, rgb(0x93a384), rgb(0xcfceac), line.max(dot), 43)
        }
        L::PaperC => {
            // Голубые в тонкую полоску.
            let x = (u * 16.0).fract();
            let s = rect(x, 0.5, [0.08, 0.0, 0.42, 1.0], 0.02) * 0.45 + rect(x, 0.5, [0.64, 0.0, 0.70, 1.0], 0.012) + rect(x, 0.5, [0.80, 0.0, 0.86, 1.0], 0.012);
            paper(u, v, rgb(0x93a9b3), rgb(0xd3d8d2), s, 44)
        }
        L::PaperD => paper(u, v, rgb(0xb09383), rgb(0xd0b9a4), damask(u, v, 8, 6), 45),
        L::PaperE => {
            // Семидесятые: круги в кругах.
            let (a, b) = ((u * 10.0).fract() - 0.5, (v * 10.0).fract() - 0.5);
            let r = (a * a + b * b).sqrt();
            let ring = (step(0.46, 0.44, r) - step(0.36, 0.34, r)).max(step(0.2, 0.18, r));
            let mut p = paper(u, v, rgb(0xc4ab7c), rgb(0x9c6b3c), ring, 141);
            p.c = mix(p.c, rgb(0x7a4a30), (step(0.32, 0.3, r) - step(0.24, 0.22, r)).max(0.0) * 0.7);
            p
        }
        L::PaperF => {
            // Светло-жёлтые, веточки врассыпную.
            let (x, y, id) = courses(u, v, 9, 9, 0.5, 142);
            let (s, c) = ((id - 0.5) * 2.4).sin_cos();
            let (a, b) = ((x - 0.5) * c + (y - 0.5) * s, (y - 0.5) * c - (x - 0.5) * s);
            let bow = a + b * b * 0.5;
            let mut k = step(0.022, 0.008, bow.abs()) * step(0.34, 0.32, b.abs());
            for (j, side) in [(-0.22, 1.0), (-0.08, -1.0), (0.06, 1.0), (0.2, -1.0)] {
                k = k.max(bud((bow - side * 0.09) * 0.8 + side * (b - j) * 0.35, b - j, 0.06));
            }
            let mut p = paper(u, v, rgb(0xcfc08f), rgb(0x7b8a57), k, 143);
            p.c = mix(p.c, rgb(0xb1743e), bud(bow, b + 0.36, 0.055) * 0.9);
            p
        }
        L::PaperG => {
            // Под льняную ткань.
            let w = noise(u, v, 12, 220, 144) * 0.5 + noise(u, v, 220, 12, 145) * 0.5;
            let mut p = paper(u, v, rgb(0x9f9a8b), rgb(0xc2bcaa), step(0.35, 0.65, w), 146);
            p.h += w * 0.002;
            p
        }
        L::PaperH => {
            // Детская: кораблики и звёзды.
            let (x, y, _) = courses(u, v, 8, 8, 0.0, 147);
            let odd = ((u * 8.0) as i32 + (v * 8.0) as i32) & 1 == 1;
            let (a, b) = (x - 0.5, y - 0.5);
            let mut p = paper(u, v, rgb(0xa9bcc2), rgb(0xd8dccf), 0.0, 148);
            if odd {
                let hull = step(0.0, 0.02, b - 0.1) * step(0.21, 0.19, b) * step(0.0, 0.02, 0.27 - b * 0.7 - a.abs());
                let sail = step(0.0, 0.015, 0.06 - b) * step(0.0, 0.015, a - 0.015) * step(0.0, 0.015, b + 0.27 - a * 1.3);
                let jib = step(0.0, 0.015, 0.06 - b) * step(0.0, 0.015, -a - 0.015) * step(0.0, 0.015, b + 0.18 + a * 1.3);
                p.c = mix(mix(p.c, rgb(0x9a5648), hull), rgb(0xe2ddca), sail.max(jib));
            } else {
                p.c = mix(p.c, rgb(0xcdb765), rosette(a, b, 5.0, 0.1));
            }
            p
        }
        L::PaperI => {
            // Бордовые с тусклым золотом.
            let s = step(0.9, 0.95, ((u * 6.0).fract() - 0.5).abs() * 2.0);
            paper(u, v, rgb(0x6f3b38), rgb(0xa98656), (damask(u, v, 12, 9) * 0.6).max(s * 0.8), 149)
        }
        L::PaperJ => {
            // Светло-серые, тонкие стебли вверх.
            let mut k: f32 = 0.0;
            for i in 0..8 {
                let r = |j: i32| hash(i, j, 150);
                let x = (i as f32 + 0.5 + (r(0) - 0.5) * 0.5) / 8.0 + 0.012 * ((v + r(1)) * std::f32::consts::TAU).sin();
                let d = (u - x + 0.5).rem_euclid(1.0) - 0.5;
                k = k.max(step(0.0035, 0.0018, d.abs()));
                for j in 0..7 {
                    let q = (j as f32 + r(2 + j)) / 7.0;
                    let e = (v - q + 0.5).rem_euclid(1.0) - 0.5;
                    let side = if j % 2 == 0 { 1.0 } else { -1.0 };
                    k = k.max(bud((d - side * 0.02) * 9.0 + side * e * 5.0, e * 9.0, 0.17) * 0.9);
                }
            }
            paper(u, v, rgb(0xb7b4a8), rgb(0x7d8579), k, 151)
        }
        L::DadoG => dado(u, v, rgb(0x5f7f68), 152),
        L::DadoB => dado(u, v, rgb(0x56788a), 153),
        L::DadoT => dado(u, v, rgb(0x94764c), 154),
        L::TileW | L::TileB => {
            // Плитка выше роста, над ней ряд бордюра и краска.
            let (x, y, id) = courses(u, v, 14, 14, 0.0, 155);
            let h = elev(v);
            let k = inner(x, y, 0.035, 0.035);
            let gone = f32::from(u8::from(hash((u * 14.0) as i32, (v * 14.0) as i32, 156) > 0.975));
            let band = step(1.42, 1.43, h) * step(1.572, 1.571, h);
            let up = step(1.571, 1.573, h);
            let dirt = fbm(u, v, 4, 4, 157);
            let (a, b, trim) = if l == L::TileW { (rgb(0xc4c3b6), rgb(0xd3d1c4), rgb(0x55758a)) } else { (rgb(0x6d9692), rgb(0x83aaa2), rgb(0xc4c1ad)) };
            let c = mix(mix(a, b, id), trim, band * (0.55 + 0.45 * step(0.3, 0.26, ((x - 0.5).powi(2) + (y - 0.5).powi(2)).sqrt())));
            let c = mix(rgb(0x6b655a), c, k * (1.0 - gone));
            let q = paint(L::Ceiling, u, v);
            px(mix(mul(c, 0.8 + 0.25 * dirt), mul(q.c, 0.93), up), (1.0 - up) * k * (1.0 - gone) * 0.006, 0.28 + 0.3 * dirt + up * 0.4)
        }
        L::Lining => {
            // Вагонка: узкие доски стоймя, крашенные лаком.
            let x = u * 20.0;
            let id = hash(x.floor() as i32, 0, 158);
            let groove = step(0.0, 0.1, x.fract().min(1.0 - x.fract()));
            let g = noise(u, v + id, 160, 5, 159) * 0.6 + noise(u, v + id, 320, 9, 160) * 0.4;
            let (d, _, knot) = pebbles(u, v, 9, 161);
            let k = if knot > 0.6 { step(0.09, 0.05, d) } else { 0.0 };
            px(mix(mul(mix(rgb(0x9a7042), rgb(0xc09a63), g * 0.6 + id * 0.4), 0.45 + 0.55 * groove), rgb(0x5b3a20), k * 0.7), groove * 0.008, 0.5)
        }
        L::LogIn => {
            // Сруб изнутри: брёвна, между ними пакля.
            let y = v * 8.0;
            let (row, f) = (y.floor() as i32, y.fract());
            let round = (1.0 - ((f - 0.5) * 2.0).powi(4)).max(0.0);
            let id = hash(row, 0, 162);
            let g = noise(u + id, v, 5, 130, 163) * 0.6 + noise(u + id, v, 11, 260, 164) * 0.4;
            let split = step(0.0, 0.05, (f - 0.45 - 0.2 * id - 0.08 * fbm(u, id, 4, 3, 165)).abs());
            let tow = step(0.045, 0.02, f.min(1.0 - f));
            let c = mul(mix(rgb(0x7a5735), rgb(0xa9845a), g), (0.45 + 0.55 * round) * (0.55 + 0.45 * split));
            px(mix(c, mul(rgb(0x8c8163), 0.6 + 0.6 * noise(u, v, 200, 90, 166)), tow), round * 0.05, 0.8)
        }
        L::Plaster => {
            // Обои сняты: штукатурка, шпаклёвка пятнами, клочья старой бумаги.
            let f = fbm(u, v, 5, 5, 167);
            let filler = step(0.52, 0.58, fbm(u, v, 3, 4, 168)) * 0.6;
            let rag = step(0.655, 0.665, fbm(u, v, 4, 6, 169));
            let trowel = noise(u, v, 6, 40, 174);
            let bare = mix(mul(rgb(0x98928a), 0.8 + 0.35 * f), rgb(0xc2bfb6), filler);
            let c = if rag > 0.0 { mix(bare, mul(paint(L::PaperC, u, v).c, 0.9), rag) } else { bare };
            px(c, f * 0.004 + filler * 0.004 + rag * 0.004 + trowel * 0.002, 0.92)
        }
        L::Paint => {
            let peel = step(0.66, 0.68, fbm(u, v, 5, 5, 46));
            let dirt = fbm(u, v, 3, 4, 47);
            px(mul(mix(rgb(0x7f9c86), rgb(0xb5b0a3), peel), 0.78 + 0.3 * dirt), -peel * 0.01 + 0.002 * noise(u, v, 60, 60, 48), 0.5 + 0.4 * peel)
        }
        L::Ceiling => {
            let f = fbm(u, v, 3, 5, 49);
            let stain = step(0.62, 0.75, fbm(u, v, 2, 4, 50));
            px(mul(mix(rgb(0xc9c5b8), rgb(0x94805a), stain * 0.5), 0.85 + 0.2 * f), 0.002 * noise(u, v, 80, 80, 51), 0.95)
        }
        L::Glass => {
            // Деревянная рама с облупленной краской, середина прозрачная и пыльная.
            let k = 1.0 - rect(u, v, [0.065, 0.065, 0.935, 0.935], 0.006);
            let dust = fbm(u, v, 5, 4, 52);
            let peel = step(0.6, 0.66, fbm(u, v, 12, 3, 53));
            let c = mix(mix(rgb(0x7f949b), rgb(0xa39f8e), dust), mix(rgb(0xb9b4a4), rgb(0x8d7a60), peel * 0.22), k);
            let mut p = px(c, k * 0.03, 0.08 + 0.7 * k);
            p.a = 0.16 + 0.22 * dust * dust + k;
            p
        }
        L::DoorLow => handle(door(u, 1.0 - v, rgb(0x86552f), 60), u, 1.0 - v),
        L::DoorTop => handle(door(u, 2.0 - v, rgb(0x86552f), 60), u, 2.0 - v),
        L::LockLow => locked(u, 1.0 - v),
        L::LockTop => locked(u, 2.0 - v),
        L::SteelLow => iron_door(u, 1.0 - v),
        L::SteelTop => iron_door(u, 2.0 - v),
        L::PlankLow => planked(u, 1.0 - v),
        L::PlankTop => planked(u, 2.0 - v),
        L::Ladder => {
            let rail = u.min(1.0 - u);
            let rung = ((v * 4.0).fract() - 0.5).abs();
            let on = (0.08..0.17).contains(&rail) || rung < 0.12 && rail > 0.08;
            let mut p = painted(u, v, rgb(0x7a7467), 61);
            p.a = f32::from(u8::from(on));
            p.h += (0.12 - rung).max(0.0) * 0.1;
            p
        }
        L::Rail => {
            let mut p = paint(L::Gravel, u * 0.5, v * 0.5);
            let d = (v - 0.5).abs();
            if d < 0.09 {
                let shine = step(0.05, 0.03, d);
                p = px(mix(rgb(0x5a3a26), rgb(0xb8b6b0), shine), 0.1, 0.45 - 0.2 * shine);
            }
            p
        }
        L::Gravel => {
            let (d, e, id) = pebbles(u, v, 22, 62);
            let k = step(0.0, 0.25, e - d);
            px(mul(mix(rgb(0x6d675e), rgb(0xa19a8c), id), 0.35 + 0.75 * k), k * 0.04 + id * 0.02, 0.92)
        }
        L::Fence => {
            let bar = ((u * 6.0).fract() - 0.5).abs() < 0.13;
            let rail = (0.03..0.1).contains(&v) || (0.86..0.92).contains(&v);
            let mut p = painted(u, v, rgb(0x4c5a50), 63);
            p.a = f32::from(u8::from(bar && v > 0.03 || rail));
            p
        }
        L::Iron => {
            // Прутья с пиками, две полосы и кольцо между ними.
            let f = (u * 5.0).fract() - 0.5;
            let tip = if v < 0.12 { 0.16 * (1.0 - (v - 0.07).abs() / 0.07).max(0.0) } else { 0.0 };
            let ring = v > 0.22 && v < 0.42 && ((f * 0.2).powi(2) + (v - 0.32).powi(2)).sqrt() - 0.075 < 0.0 && ((f * 0.2).powi(2) + (v - 0.32).powi(2)).sqrt() > 0.055 && (u * 5.0) as i32 % 2 == 0;
            let bar = f.abs() < 0.10 && v > 0.08 || f.abs() < tip || (0.17..0.22).contains(&v) || (0.42..0.46).contains(&v) || (0.86..0.91).contains(&v);
            let mut p = painted(u, v, rgb(0x23262a), 190);
            p.a = f32::from(u8::from(bar || ring));
            p
        }
        L::Grille => {
            // Сварена из прутка: стойки, две перемычки и ромбы между ними. Повторяется через клетку в обе стороны.
            let f = (u * 4.0).fract() - 0.5;
            let rod = f.abs() < 0.075;
            let tie = (0.05..0.085).contains(&v) || (0.915..0.95).contains(&v);
            let k = (u * 2.0).fract() - 0.5;
            let lozenge = ((k.abs() * 2.0 + (v - 0.5).abs() * 2.6) - 0.62).abs() < 0.05;
            let mut p = painted(u, v, rgb(0x8f8d86), 195);
            p.a = f32::from(u8::from(rod || tie || lozenge));
            p
        }
        L::Picket => {
            // Крашеные рейки с острым верхом, сзади две прожилины.
            let k = (u * 6.0) as i32;
            let f = (u * 6.0).fract() - 0.5;
            let top = 0.04 + 0.05 * hash(k, 0, 191) + f.abs() * 0.16;
            let slat = f.abs() < 0.36 && v > top;
            let rail = (0.24..0.33).contains(&v) || (0.70..0.79).contains(&v);
            let mut p = paint(L::Trim, (u + hash(k, 1, 191)).fract(), v * 0.5);
            p.c = mul(p.c, if slat { 0.78 + 0.22 * hash(k, 2, 191) - 0.25 * step(0.8, 1.0, v) } else { 0.5 });
            p.a = f32::from(u8::from(slat || rail));
            p
        }
        L::Profile => {
            // Гофрированный лист: волна, следы ржавчины от края и от саморезов.
            let w = ((u * 5.0 * std::f32::consts::TAU).sin() * 2.2).clamp(-1.0, 1.0) * 0.5 + 0.5;
            let rust = step(0.52, 0.75, fbm(u, v, 5, 4, 192) + 0.25 * step(0.75, 1.0, v));
            px(mul(mix(rgb(0x6f4a40), rgb(0x6b4a2e), rust * 0.8), (0.72 + 0.3 * w) * (0.9 + 0.2 * fbm(u, v, 3, 3, 193))), w * 0.03, 0.6 + 0.3 * rust)
        }
        L::Bloom => {
            // Кустики: зелень понизу, головки цветов на разной высоте.
            let mut p = px(rgb(0x47602f), 0.0, 0.9);
            p.a = 0.0;
            let y = 1.0 - v;
            for k in 0..16 {
                let r = |j: i32| hash(k, j, 194);
                let (x, tall) = (0.04 + 0.92 * r(0), 0.5 + 0.42 * r(1));
                let d = (u - x - (r(2) - 0.5) * 0.2 * y).abs();
                let leaf = 0.05 * (1.0 - (y / (tall * 0.75)).min(1.0));
                if y < tall && d < 0.008 + leaf {
                    p.c = mul(rgb(0x4b6a33), 0.7 + 0.5 * r(3));
                    p.a = 1.0;
                }
            }
            for k in 0..16 {
                let r = |j: i32| hash(k, j, 194);
                let (x, tall) = (0.04 + 0.92 * r(0) + (r(2) - 0.5) * 0.2 * (0.5 + 0.42 * r(1)), 0.5 + 0.42 * r(1));
                let d = ((u - x).powi(2) + (y - tall).powi(2)).sqrt();
                if d < 0.055 {
                    p.c = if d < 0.018 { rgb(0xc9a23c) } else { mul([rgb(0xb0453f), rgb(0xd9d2c0), rgb(0xa8558a), rgb(0xc98a35)][(r(4) * 3.99) as usize], 0.85 + 0.3 * r(5)) };
                    p.a = 1.0;
                }
            }
            p
        }
        L::Bark => {
            let r = noise(u, v, 24, 5, 64) * 0.6 + noise(u, v, 48, 12, 65) * 0.4;
            let gap = step(0.3, 0.5, r);
            px(mul(mix(rgb(0x2e231a), rgb(0x6e5a45), gap), 0.7 + 0.5 * r), gap * 0.04, 0.95)
        }
        L::LogEnd => {
            let r = ((u - 0.5).powi(2) + (v - 0.5).powi(2)).sqrt();
            let ring = ((r * 26.0 + fbm(u, v, 4, 3, 66) * 1.5) * std::f32::consts::TAU).sin() * 0.5 + 0.5;
            if r > 0.46 { paint(L::Bark, u * 0.5, v * 0.5) } else { px(mix(rgb(0x8c6a42), rgb(0xc09c68), ring), ring * 0.003, 0.85) }
        }
        L::Leaves => foliage(u, v, rgb(0x33521f), rgb(0x7c9640), 24, 0.32, 67),
        L::Pine => foliage(u, v, rgb(0x1c3322), rgb(0x3f5f3a), 30, 0.3, 68),
        L::Crop => {
            // Стебли: у каждого своя высота и наклон.
            let mut p = px(rgb(0x9b8a45), 0.0, 0.9);
            p.a = 0.0;
            for k in 0..26 {
                let (x, h) = (hash(k, 0, 69), 0.45 + 0.55 * hash(k, 1, 69));
                let y = 1.0 - v;
                let d = (u - x - (hash(k, 2, 69) - 0.5) * 0.25 * y * y).abs();
                let w = 0.014 + if y > h - 0.18 { 0.014 } else { 0.0 };
                if y < h && d < w {
                    p.c = mul(mix(rgb(0x5f6b2c), rgb(0xc3a75a), (y / h + hash(k, 3, 69) - 0.4).clamp(0.0, 1.0)), 0.7 + 0.4 * hash(k, 4, 69));
                    p.a = 1.0;
                }
            }
            p
        }
        L::Tuft => {
            // Стебли веером из одного корня: у каждого свой рост, наклон и цвет, часть сухая.
            // Корни на разной высоте, поэтому снизу нет ровного среза.
            let mut p = px(rgb(0x4a6031), 0.0, 0.9);
            p.a = 0.0;
            let y = 1.0 - v;
            for k in 0..30 {
                let r = |j: i32| hash(k, j, 170);
                let out = r(0) - 0.5;
                let (root, foot) = (0.5 + out * 0.42, 0.09 * r(6) + 0.10 * out.abs());
                // Крайние стебли ниже и сильнее отклонены наружу.
                let (tall, lean) = ((0.98 - 0.55 * r(1)) * (1.0 - 0.5 * out.abs()), out * 0.75 + (r(2) - 0.5) * 0.4);
                if y > tall || y < foot {
                    continue;
                }
                let t = (y - foot) / (tall - foot);
                let d = (u - root - lean * (0.3 * t + 0.7 * t * t) * tall * 0.75).abs();
                if d < 0.014 * (1.0 - t).powf(0.6) * (0.55 + 0.45 * (t * 4.0).min(1.0)) + 0.003 {
                    let dry = step(0.74, 0.86, r(3));
                    p.c = mul(mix(mix(rgb(0x33462a), rgb(0x647c42), t * 0.8 + r(4) * 0.2), rgb(0x837a50), dry * 0.6), 0.84 + 0.28 * r(5));
                    p.a = 1.0;
                }
            }
            p
        }
        L::Sprig => {
            // Ветка: прутья веером из середины, на них листья.
            let mut p = px(rgb(0x4c6b28), 0.0, 0.85);
            p.a = 0.0;
            let (x, y) = (u - 0.5, v - 0.5);
            for k in 0..9 {
                let r = |j: i32| hash(k, j, 171);
                let a = (k as f32 + r(0) * 0.8) / 9.0 * std::f32::consts::TAU;
                let (dx, dy) = (a.cos(), a.sin());
                let (along, off) = (x * dx + y * dy, x * -dy + y * dx);
                if along > 0.0 && along < 0.40 && off.abs() < 0.006 {
                    p = px(rgb(0x4a3826), 0.0, 0.95);
                }
                for j in 0..9 {
                    let q = |i: i32| hash(k * 16 + j, i, 172);
                    let side = if j % 2 == 0 { 1.0 } else { -1.0 };
                    // Середина листа и его ось.
                    let at = 0.07 + j as f32 * 0.041;
                    let b = a + side * (0.7 + 0.5 * q(0));
                    let (cx, cy) = (dx * at + b.cos() * 0.045, dy * at + b.sin() * 0.045);
                    let (ex, ey) = (x - cx, y - cy);
                    let (l, w) = (ex * b.cos() + ey * b.sin(), ex * -b.sin() + ey * b.cos());
                    let wide = 0.026 * (1.0 - (l / 0.052).powi(2)).max(0.0);
                    if w.abs() < wide {
                        let vein = step(0.0, 0.004, w.abs());
                        p = px(mul(mix(mix(rgb(0x344c20), rgb(0x718741), q(1)), rgb(0xa08c3c), step(0.86, 0.95, q(2))), (0.62 + 0.38 * vein) * (0.75 + 0.5 * at)), 0.02 * (1.0 - w.abs() / 0.03), 0.7);
                    }
                }
            }
            p
        }
        L::Twig => {
            // Лапа ели: стержень и иглы в обе стороны, книзу веер шире.
            let mut p = px(rgb(0x27412b), 0.0, 0.9);
            p.a = 0.0;
            for k in 0..5 {
                let r = |j: i32| hash(k, j, 173);
                let a = (k as f32 - 2.0) * 0.5 + (r(0) - 0.5) * 0.2;
                let (dx, dy) = (a.sin(), a.cos());
                let (x, y) = (u - 0.5, v - 0.04);
                let (along, off) = (x * dx + y * dy, x * dy - y * dx);
                let long = 0.93 - 0.10 * (k as f32 - 2.0).abs();
                if !(0.0..long).contains(&along) {
                    continue;
                }
                let t = along / long;
                let needle = ((along * 46.0 - off.abs() * 26.0 + r(1)).fract() - 0.5).abs();
                let reach = 0.085 * (1.0 - t).powf(0.5) + 0.015;
                if off.abs() < 0.006 {
                    p = px(rgb(0x3b2c1f), 0.01, 0.95);
                } else if off.abs() < reach && needle < 0.26 {
                    p = px(mul(mix(rgb(0x1a3020), rgb(0x4d7048), t * 0.7 + 0.3 * r(2)), 0.7 + 0.5 * (off.abs() / reach)), 0.01, 0.85);
                }
            }
            p
        }
        L::Burnt => {
            let f = fbm(u, v, 5, 5, 72);
            let (d, e, _) = pebbles(u, v, 28, 73);
            let k = step(0.0, 0.12, e - d);
            let ash = step(0.6, 0.75, fbm(u, v, 7, 4, 74));
            px(mul(mix(mix(rgb(0x141211), rgb(0x33291f), f), rgb(0x77736c), ash * 0.6), 0.5 + 0.5 * k), k * 0.02, 0.95)
        }
        L::Slime => {
            let f = fbm(u, v, 5, 4, 75);
            // Бурая плёнка с тонкими прожилками: живое и мокрое, а не краска.
            let vein = step(0.035, 0.0, (fbm(u, v, 6, 4, 76) - 0.5).abs()) * step(0.35, 0.65, fbm(u, v, 5, 3, 79));
            let mut p = px(mix(mix(rgb(0x33200f), rgb(0x6b5426), f), rgb(0x8a6a34), vein * 0.7), vein * 0.02 + f * 0.05, 0.3);
            p.glow = vein * 0.03;
            p
        }
        L::Cloth => {
            let w = ((u * 128.0 * std::f32::consts::TAU).sin() * (v * 128.0 * std::f32::consts::TAU).sin()) * 0.5 + 0.5;
            let fold = fbm(u, v, 3, 3, 77);
            px(mul(rgb(0x5f6a47), 0.6 + 0.6 * fold + 0.08 * w), fold * 0.06, 0.95)
        }
        L::Wax => px(mul(rgb(0xe0d3b0), 0.85 + 0.2 * fbm(u, v, 6, 3, 78)), 0.0, 0.5),
        L::Flame => {
            let mut p = px(mix(rgb(0xff7a1c), rgb(0xffe9a0), v), 0.0, 1.0);
            p.glow = 1.0;
            p
        }
        L::Snow => {
            let f = fbm(u, v, 6, 4, 79);
            px(mul(rgb(0xe9eef2), 0.88 + 0.14 * f), f * 0.03, 0.8)
        }
        L::Sheet => {
            let fold = fbm(u, v, 5, 4, 81);
            let stain = step(0.6, 0.75, fbm(u, v, 3, 3, 82));
            px(mul(mix(rgb(0xcfc9b8), rgb(0x9b8658), stain * 0.6), 0.75 + 0.35 * fold), fold * 0.05, 0.95)
        }
        L::Blanket => {
            // Клетчатый плед.
            let (a, b) = ((u * 8.0).fract() < 0.4, (v * 8.0).fract() < 0.4);
            let c = match (a, b) {
                (true, true) => rgb(0x5c1f1f),
                (true, _) | (_, true) => rgb(0x85352c),
                _ => rgb(0x9a8a68),
            };
            let f = fbm(u, v, 5, 4, 83);
            px(mul(c, 0.7 + 0.4 * f), f * 0.05, 0.97)
        }
        L::Sofa => {
            let w = noise(u, v, 128, 128, 84);
            let f = fbm(u, v, 4, 4, 85);
            let seam = step(0.0, 0.02, (u * 4.0).fract().min(1.0 - (u * 4.0).fract()));
            px(mul(rgb(0x6d5540), (0.7 + 0.4 * f + 0.15 * w) * (0.6 + 0.4 * seam)), w * 0.004 + seam * 0.02, 0.97)
        }
        L::SofaB => {
            // Гобелен: тусклая зелень с тонкой полосой.
            let w = noise(u, v, 128, 128, 175);
            let f = fbm(u, v, 4, 4, 176);
            let x = (u * 16.0).fract();
            let s = rect(x, 0.5, [0.1, 0.0, 0.2, 1.0], 0.02) * 0.7 + rect(x, 0.5, [0.5, 0.0, 0.8, 1.0], 0.02) * 0.4;
            px(mul(mix(rgb(0x5a5c46), rgb(0x94845c), s), 0.72 + 0.35 * f + 0.15 * w), w * 0.004, 0.97)
        }
        L::SofaC => {
            // Рогожка в мелкую клетку.
            let w = ((u * 96.0 * std::f32::consts::TAU).sin() * (v * 96.0 * std::f32::consts::TAU).sin()) * 0.5 + 0.5;
            let f = fbm(u, v, 4, 4, 177);
            px(mul(mix(rgb(0x4d5a68), rgb(0x76818a), w), 0.75 + 0.4 * f), w * 0.003, 0.96)
        }
        L::BlanketB => {
            // Стёганое синее одеяло.
            let (a, b) = ((u * 10.0 + v * 10.0).fract() - 0.5, (u * 10.0 - v * 10.0).rem_euclid(1.0) - 0.5);
            let puff = (0.5 - a.abs().max(b.abs())) * 2.0;
            let f = fbm(u, v, 5, 4, 178);
            px(mul(rgb(0x52687c), (0.55 + 0.45 * step(0.0, 0.25, puff)) * (0.75 + 0.4 * f)), puff * 0.02 + f * 0.03, 0.95)
        }
        L::BlanketC => {
            // Вязаные квадраты.
            let (x, y, id) = courses(u, v, 8, 8, 0.0, 179);
            let r = (x - 0.5).abs().max((y - 0.5).abs());
            let yarn = noise(u, v, 100, 100, 180);
            let core = mix(rgb(0x9b5b3a), rgb(0x5d6f55), step(0.45, 0.55, id));
            let c = mix(mix(rgb(0xb79c62), core, step(0.3, 0.28, r)), rgb(0x463a32), step(0.42, 0.44, r));
            px(mul(c, 0.7 + 0.4 * yarn), yarn * 0.01, 0.98)
        }
        L::DrapeA => {
            // Плотная штора: охра, крупные листья в тон.
            let w = noise(u, v, 128, 200, 181);
            let f = fbm(u, v, 3, 3, 182);
            px(mul(mix(rgb(0x94703f), rgb(0xb7965c), damask(u, v, 6, 5) * 0.8), 0.74 + 0.2 * w + 0.2 * f), w * 0.002, 0.96)
        }
        L::DrapeB => {
            // Ситец: светлый, в мелкий цветок.
            let (x, y, id) = courses(u, v, 16, 16, 0.5, 183);
            let k = rosette(x - 0.5, y - 0.5, 5.0, 0.2);
            let w = noise(u, v, 160, 160, 184);
            px(mul(mix(rgb(0xc9c2ae), if id > 0.5 { rgb(0x7a8fa0) } else { rgb(0xa9685a) }, k * 0.85), 0.78 + 0.2 * w + 0.15 * fbm(u, v, 3, 3, 185)), w * 0.002, 0.95)
        }
        L::Rug => {
            // Настенный ковёр: кайма, поле, большой медальон.
            let (a, b) = ((u - 0.5).abs() * 2.0, (v - 0.5).abs() * 2.0);
            let e = (1.0 - a).min((1.0 - b) * 0.62);
            let m = a + b * 0.95;
            let (red, gold, navy) = (rgb(0x74251f), rgb(0xb18f56), rgb(0x2c3547));
            let mut c = red;
            c = mix(c, gold, step(0.63, 0.65, m) * step(0.7, 0.68, m));
            c = mix(c, navy, step(0.5, 0.48, m));
            c = mix(c, gold, (step(0.34, 0.32, m) - step(0.24, 0.22, m)).max(0.0));
            let small = damask(u, v, 9, 6);
            c = mix(c, if m > 0.7 { navy } else { red }, small * 0.55 * step(0.24, 0.22, e - 0.1).max(step(0.5, 0.48, m)));
            if e < 0.17 {
                let t = if a > 1.0 - 0.17 && (1.0 - a) < (1.0 - b) * 0.62 { v * 11.0 } else { u * 17.0 };
                let d = ((t.fract() - 0.5).abs() * 2.0 + ((e - 0.09) / 0.06).abs()) * 0.7;
                c = mix(navy, gold, step(0.6, 0.5, d));
            }
            c = mix(c, gold, step(0.165, 0.17, e) * step(0.19, 0.185, e));
            c = mix(c, gold, step(0.022, 0.018, e));
            let nap = noise(u, v, 128, 90, 186);
            px(mul(c, 0.72 + 0.36 * nap), nap * 0.006, 0.98)
        }
        L::Veneer => veneer(u, v, rgb(0x9a6f41), rgb(0xc09a66), 187),
        L::VeneerD => veneer(u, v, rgb(0x46301f), rgb(0x6d4c32), 188),
        L::CabinetB => {
            let mut p = doors(u, v, 2, px(mul(rgb(0xa9b3a4), 0.88 + 0.16 * fbm(u, v, 5, 4, 189)), 0.0, 0.5), 0.3);
            p.c = mix(p.c, rgb(0x857a66), step(0.7, 0.75, fbm(u, v, 11, 4, 190)) * 0.7);
            p
        }
        L::WardrobeB => doors(u, v, 2, veneer(u, v, rgb(0x9a6f41), rgb(0xc09a66), 191), 0.5),
        L::Carton => {
            // Картон: гофра, клапаны заклеены лентой.
            let g = noise(u, v, 90, 4, 192);
            let tape = rect(u, v, [0.42, -0.1, 0.58, 1.1], 0.004);
            let dent = fbm(u, v, 5, 4, 193);
            let edge = inner(u, v, 0.02, 0.02);
            px(mul(mix(mix(rgb(0x94754d), rgb(0xa98a60), g), rgb(0xb7a67f), tape), (0.7 + 0.3 * edge) * (0.8 + 0.3 * dent)), dent * 0.02, 0.85 - tape * 0.35)
        }
        L::Swatch => {
            let i = (v * 8.0) as usize * 8 + (u * 8.0) as usize;
            let (c, r) = SWATCH.get(i).copied().unwrap_or((0x808080, 0.7));
            px(rgb(c), 0.0, r)
        }
        L::Art => {
            let (x, y) = (u * 4.0, v * 4.0);
            art(y as usize * 4 + x as usize, x.fract(), y.fract())
        }
        L::Screen => {
            let k = rect(u, v, [0.08, 0.08, 0.92, 0.8], 0.015);
            let shine = step(0.25, 0.0, (u - v * 0.6 - 0.15).abs());
            px(mix(rgb(0x1f1b18), mix(rgb(0x14201e), rgb(0x3e5452), shine), k), -k * 0.02, 0.6 - 0.5 * k)
        }
        L::Plastic => px(mul(rgb(0x2a2725), 0.85 + 0.3 * fbm(u, v, 8, 3, 86)), 0.001 * noise(u, v, 90, 90, 87), 0.6),
        L::Enamel => {
            let rust = step(0.7, 0.76, fbm(u, v, 5, 4, 88));
            px(mul(mix(rgb(0xdad8cc), rgb(0x7a4a2a), rust), 0.86 + 0.16 * fbm(u, v, 3, 3, 89)), 0.0, 0.22 + 0.5 * rust)
        }
        L::CarA => painted(u, v, rgb(0x8c2f28), 90),
        L::CarB => painted(u, v, rgb(0x2f4f6e), 91),
        L::CarC => painted(u, v, rgb(0xb5b1a3), 92),
        L::CarD => painted(u, v, rgb(0x4f6446), 93),
        L::CarE => painted(u, v, rgb(0xd6d3c8), 104),
        L::CarF => painted(u, v, rgb(0x24262a), 105),
        L::CarG => painted(u, v, rgb(0xb09c74), 106),
        L::CarH => painted(u, v, rgb(0xc99a32), 107),
        L::CarSoot => {
            // Краска выгорела: сажа, рыжее железо и белёсый пепел.
            let (a, b) = (fbm(u, v, 4, 5, 108), fbm(u, v, 9, 4, 109));
            let c = mix(mix(rgb(0x1b1917), rgb(0x5e3a24), step(0.46, 0.66, a)), rgb(0x857c70), step(0.64, 0.8, b) * 0.5);
            px(c, 0.004 * b, 0.95)
        }
        L::Livery => px(mul(livery(u, v, false), 0.8 + 0.25 * fbm(u, v, 9, 4, 110)), 0.0, 0.45),
        L::CarGlass => {
            let f = fbm(u, v, 4, 4, 94);
            px(mix(rgb(0x141a1d), rgb(0x46504f), f * f), 0.0, 0.08 + 0.3 * f)
        }
        L::Tire => px(mul(rgb(0x1c1b1a), 0.8 + 0.4 * noise(u, v, 40, 40, 95)), 0.01 * noise(u, v, 40, 40, 95), 0.95),
        L::HeadLight => px(mix(rgb(0x8d9298), rgb(0xe8ebe6), rect(u, v, [0.12, 0.15, 0.88, 0.85], 0.05)), 0.0, 0.15),
        L::TailLight => px(mix(rgb(0x3b0d0b), rgb(0xa2221a), rect(u, v, [0.1, 0.15, 0.9, 0.85], 0.05)), 0.0, 0.2),
        L::FridgeFront => {
            let mut p = paint(L::Enamel, u, v);
            let seal = inner(u, v, 0.03, 0.02);
            p.c = mul(p.c, 0.45 + 0.55 * seal);
            p.h += seal * 0.01;
            p
        }
        L::Hollow | L::Leftover | L::Cold | L::ColdLeft => {
            // Рама, тень внутри и две полки.
            let edge = 1.0 - rect(u, v, [0.05, 0.04, 0.95, 0.96], 0.008);
            let plank = [0.36, 0.68].iter().map(|y| rect(u, v, [0.05, *y, 0.95, y + 0.03], 0.004)).fold(0.0, f32::max);
            let cold = matches!(l, L::Cold | L::ColdLeft);
            let wood = mul(rgb(if cold { 0xc4c4bb } else { 0x8a6a48 }), 0.8 + 0.4 * fbm(u, v, 5, 3, 121));
            // Под верхом каждого отделения темнее.
            let deep = if cold { 0.36 } else { 0.16 } + 0.2 * ((v - if v < 0.36 { 0.04 } else if v < 0.68 { 0.39 } else { 0.71 }) / 0.3).clamp(0.0, 1.0);
            let mut c = mix(mul(wood, deep), wood, edge.max(plank * 0.75));
            if matches!(l, L::Leftover | L::ColdLeft) {
                for (r, ink) in [([0.14, 0.76, 0.42, 0.95], 0xa8855a), ([0.5, 0.72, 0.57, 0.95], 0x3c5a44), ([0.66, 0.84, 0.76, 0.95], 0x9a9a92), ([0.6, 0.54, 0.8, 0.67], 0x8c3a30)] {
                    c = mix(c, mul(rgb(ink), 0.75), rect(u, v, r, 0.006));
                }
            }
            px(c, edge.max(plank) * 0.03, 0.85)
        }
        L::CabinetFront => doors(u, v, 2, planks(u, v, 6, rgb(0xa58a5e), rgb(0xc7ad7e), 96), 0.3),
        L::WardrobeFront => doors(u, v, 2, planks(u, v, 6, rgb(0x5d3c22), rgb(0x84603c), 97), 0.5),
        L::MedFront => {
            let mut p = paint(L::Enamel, u, v);
            let cross = rect(u, v, [0.42, 0.22, 0.58, 0.78], 0.01).max(rect(u, v, [0.22, 0.42, 0.78, 0.58], 0.01));
            p.c = mul(mix(p.c, rgb(0xb3201c), cross), 0.5 + 0.5 * inner(u, v, 0.05, 0.05));
            p
        }
        L::Books => {
            // Корешки и банки вперемежку.
            let x = u * 9.0;
            let k = x.floor() as i32;
            let f = x - k as f32;
            let tint = [0x7a2f28, 0x2f4a3a, 0x33476b, 0x8a7440, 0x5a3a55, 0xa89a7c][(hash(k, 3, 98) * 5.99) as usize];
            let short = v < 0.35 * hash(k, 4, 98);
            let round = 1.0 - (f - 0.5).powi(2) * 2.4;
            let label = rect(f, v, [0.0, 0.55, 1.0, 0.68], 0.02);
            let c = mul(mix(rgb(tint), rgb(0xcfc29a), label * 0.6), round);
            if short { px(rgb(0x1c140d), -0.03, 0.95) } else { px(c, round * 0.03, 0.8) }
        }
        L::Crate => {
            let p = planks(v, u, 5, rgb(0x8a6838), rgb(0xb8935a), 99);
            let edge = 1.0 - rect(u, v, [0.13, 0.13, 0.87, 0.87], 0.008);
            let diag = step(0.09, 0.075, (u - v).abs());
            let k = edge.max(diag);
            let g = noise(u, v, 40, 40, 100);
            px(mix(mul(p.c, 0.65), mul(rgb(0xa9854e), 0.8 + 0.3 * g), k), p.h + k * 0.03, 0.85)
        }
        L::LockerFront => {
            let mut p = painted(u, v, rgb(0x59655f), 101);
            let k = inner(u, v, 0.06, 0.06);
            let r = ((u - 0.5).powi(2) + (v - 0.45).powi(2)).sqrt();
            let dial = step(0.13, 0.12, r);
            let bar = rect(u, v, [0.7, 0.35, 0.76, 0.6], 0.006);
            p.c = mix(mul(p.c, 0.5 + 0.5 * k), rgb(0xb7b2a2), dial.max(bar) * (0.6 + 0.4 * ((v - 0.45).atan2(u - 0.5) * 12.0).sin().abs()));
            p.h += k * 0.02 + dial.max(bar) * 0.02;
            p
        }
        // Остались белёсые слои под краску.
        l => crate::dyes::paint(l, u, v, false),
    }
}

/// С такой стороны слоя у материалов есть мелкая подробность (`grain`).
const FINE: usize = 1024;

/// Слой целиком со всеми уменьшенными копиями: цвет и свойства. pack — сжать цвет для видеокарты.
fn layer(l: L, side: usize, pack: bool) -> (Vec<u8>, Vec<u8>) {
    let fine = side >= FINE;
    let draw = if fine { grain::rich } else { paint };
    ROUND.set(fine);
    let p: Vec<Px> = (0..side * side).map(|i| draw(l, ((i % side) as f32 + 0.5) / side as f32, ((i / side) as f32 + 0.5) / side as f32)).collect();
    let h = |x: usize, y: usize| p[(y % side) * side + x % side].h;
    // Наклон поверхности: разница высот на расстоянии в две точки.
    let run = 2.0 * l.span() / side as f32;
    let mut col: Vec<[f32; 4]> = p.iter().map(|p| [p.c[0], p.c[1], p.c[2], p.a]).collect();
    let mut data: Vec<[f32; 4]> = (0..side * side)
        .map(|i| {
            let (x, y) = (i % side, i / side);
            // Края рисунка на всю грань не продолжаются с другой стороны.
            let wrap = |a: usize, d: usize| if l.whole() { if d == 1 { (a + 1).min(side - 1) } else { a.saturating_sub(1) } } else { (a + d) % side };
            let sx = (h(wrap(x, side - 1), y) - h(wrap(x, 1), y)) / run;
            let sy = (h(x, wrap(y, side - 1)) - h(x, wrap(y, 1))) / run;
            [(sx * 0.35).clamp(-1.0, 1.0) * 0.5 + 0.5, (sy * 0.35).clamp(-1.0, 1.0) * 0.5 + 0.5, p[i].r, p[i].glow]
        })
        .collect();
    let (mut a, mut b) = (vec![], vec![]);
    let mut n = side;
    for m in 0..mips(side) {
        let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        // Дырявые слои издали не должны редеть.
        let keep = 1.0 + m as f32 * 0.12;
        let all = col.iter().flat_map(|c| [byte(c[0]), byte(c[1]), byte(c[2]), byte(if l == L::Glass || l == L::Water { c[3] } else { c[3] * keep })]);
        if pack { a.extend(squeeze::pack(n, &all.collect::<Vec<u8>>())) } else { a.extend(all) }
        b.extend(data.iter().flat_map(|c| c.map(byte)));
        if n == 1 {
            break;
        }
        let half = n / 2;
        let down = |v: &[[f32; 4]], alpha: bool| -> Vec<[f32; 4]> {
            (0..half * half)
                .map(|i| {
                    let (x, y) = (i % half * 2, i / half * 2);
                    let q = [v[y * n + x], v[y * n + x + 1], v[(y + 1) * n + x], v[(y + 1) * n + x + 1]];
                    // Цвет прозрачных точек в среднее не входит, иначе у листвы тёмная кайма.
                    let w = q.map(|c| if alpha { c[3] + 0.01 } else { 1.0 });
                    let sum: f32 = w.iter().sum();
                    let mut o: [f32; 4] = std::array::from_fn(|k| q.iter().zip(w).map(|(c, w)| c[k] * w).sum::<f32>() / sum);
                    if fine && !alpha {
                        // Мелкие неровности в уменьшенной копии пропадают: вместо них поверхность грубее, иначе вдали рябит.
                        let lost: f32 = (0..2).map(|k| q.iter().map(|c| (c[k] - o[k]).powi(2)).sum::<f32>()).sum();
                        o[2] = (o[2].powi(4) + lost * 2.9).sqrt().sqrt().min(1.0);
                    }
                    if alpha {
                        o[3] = q.iter().map(|c| c[3]).sum::<f32>() / 4.0;
                    }
                    o
                })
                .collect()
        };
        (col, data) = (down(&col, true), down(&data, false));
        n = half;
    }
    (a, b)
}

fn image(side: usize, data: Vec<u8>, format: TextureFormat) -> Image {
    let size = Extent3d { width: side as u32, height: side as u32, depth_or_array_layers: ALL.len() as u32 };
    let mut i = Image::new_uninit(size, TextureDimension::D2, format, RenderAssetUsages::RENDER_WORLD);
    i.texture_descriptor = TextureDescriptor { mip_level_count: mips(side) as u32, usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST, ..i.texture_descriptor };
    i.texture_view_descriptor = Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::D2Array), ..Default::default() });
    i.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 8,
        ..Default::default()
    });
    i.data = Some(data);
    i
}

/// Два массива текстур: цвет с непрозрачностью и свойства (наклон по U и V, шероховатость, свечение).
/// pack — видеокарта понимает BC7, и цвет слоёв в 1024 точки можно сжать: он занимает вчетверо меньше.
pub fn paint_all(side: usize, pack: bool) -> (Image, Image) {
    let pack = pack && side >= FINE;
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).min(ALL.len());
    // Слои по сложности разные: поток берёт следующий, как только закончил свой.
    let next = AtomicUsize::new(0);
    let work = || std::iter::from_fn(|| Some(next.fetch_add(1, Ordering::Relaxed)).filter(|i| *i < ALL.len())).map(|i| (i, layer(ALL[i], side, pack))).collect::<Vec<_>>();
    let mut parts: Vec<(usize, (Vec<u8>, Vec<u8>))> = std::thread::scope(|s| {
        let jobs: Vec<_> = (0..threads).map(|_| s.spawn(work)).collect();
        jobs.into_iter().flat_map(|j| j.join().expect("рисование текстур")).collect()
    });
    parts.sort_by_key(|(i, _)| *i);
    let mut a = Vec::with_capacity(parts.iter().map(|(_, p)| p.0.len()).sum());
    let mut b = Vec::with_capacity(parts.iter().map(|(_, p)| p.1.len()).sum());
    for (_, (c, d)) in parts {
        a.extend(c);
        b.extend(d);
    }
    (image(side, a, if pack { TextureFormat::Bc7RgbaUnormSrgb } else { TextureFormat::Rgba8UnormSrgb }), image(side, b, TextureFormat::Rgba8Unorm))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// LAYERS=папка — слои картинками, чтобы посмотреть глазами: цвет и рядом тот же слой под косым светом.
    /// SIDE=1024 — подробность, ONLY=Grass,Brick — только эти слои.
    #[test]
    fn layers_to_files() {
        let Ok(dir) = std::env::var("LAYERS") else { return };
        let side = std::env::var("SIDE").map_or(256, |v| v.parse().expect("SIDE — число"));
        let only = std::env::var("ONLY").unwrap_or_default();
        let all: Vec<L> = ALL.into_iter().filter(|l| only.is_empty() || only.split(',').any(|n| n == format!("{l:?}"))).collect();
        let next = AtomicUsize::new(0);
        std::thread::scope(|s| {
            for _ in 0..8 {
                s.spawn(|| {
                    while let Some(l) = all.get(next.fetch_add(1, Ordering::Relaxed)) {
                        let (a, b) = layer(*l, side, false);
                        let mut f = format!("P6 {} {side} 255\n", side * 2).into_bytes();
                        for y in 0..side {
                            let at = |x: usize| (y * side + x) * 4;
                            f.extend((0..side).flat_map(|x| if a[at(x) + 3] < 128 { [110, 130, 160] } else { [a[at(x)], a[at(x) + 1], a[at(x) + 2]] }));
                            f.extend((0..side).flat_map(|x| {
                                let [sx, sy] = [0, 1].map(|k| (b[at(x) + k] as f32 / 127.5 - 1.0) * 1.7);
                                let lit = (0.8 + sx * 0.6 - sy * 0.6) / (1.0 + sx * sx + sy * sy).sqrt();
                                if a[at(x) + 3] < 128 { [110, 130, 160] } else { [0, 1, 2].map(|k| (a[at(x) + k] as f32 * lit.max(0.1) * 1.2) as u8) }
                            }));
                        }
                        std::fs::write(format!("{dir}/{l:?}.ppm"), f).expect("запись слоя");
                    }
                });
            }
        });
    }

    /// Сколько рисуются слои самого подробного набора. Запускать отдельно: `--ignored`.
    #[test]
    #[ignore]
    fn fine_layers_are_quick() {
        let t = std::time::Instant::now();
        let (a, b) = paint_all(FINE, true);
        println!("слоёв {}, {:?}, цвет {} МБ, свойства {} МБ", ALL.len(), t.elapsed(), a.data.map_or(0, |d| d.len()) >> 20, b.data.map_or(0, |d| d.len()) >> 20);
        let next = AtomicUsize::new(0);
        let mut slow: Vec<(u128, L)> = std::thread::scope(|s| {
            let jobs: Vec<_> = (0..8).map(|_| s.spawn(|| std::iter::from_fn(|| ALL.get(next.fetch_add(1, Ordering::Relaxed))).map(|l| (std::time::Instant::now(), layer(*l, FINE, true), l)).map(|(t, _, l)| (t.elapsed().as_millis(), *l)).collect::<Vec<_>>())).collect();
            jobs.into_iter().flat_map(|j| j.join().unwrap()).collect()
        });
        slow.sort_by_key(|s| std::cmp::Reverse(s.0));
        println!("самые долгие, мс: {:?}", &slow[..30]);
    }

    /// Размер данных совпадает с тем, что ждёт видеокарта: все слои со всеми уменьшенными копиями.
    #[test]
    fn arrays_are_complete() {
        let side = 256;
        let (a, b) = paint_all(side, true);
        let one: usize = (0..mips(side)).map(|m| (side >> m).pow(2) * 4).sum();
        assert_eq!(a.data.map(|d| d.len()), Some(one * ALL.len()));
        assert_eq!(b.data.map(|d| d.len()), Some(one * ALL.len()));
    }
}
