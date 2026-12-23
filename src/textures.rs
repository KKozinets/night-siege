//! Материалы блоков, нарисованные кодом: цвет, рельеф, шероховатость и свечение каждого слоя.
//! Чужих картинок в игре нет. Каждый слой бесшовный: шум и сетки повторяются на краю.
use crate::blocks::{ALL, L};
use bevy::{
    asset::RenderAssetUsages,
    image::{Image, ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    render::render_resource::{Extent3d, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureViewDescriptor, TextureViewDimension},
};

/// Уменьшенных копий слоя вместе с ним самим.
fn mips(side: usize) -> usize {
    side.ilog2() as usize + 1
}

/// Точка материала. h — высота рельефа в долях блока, r — шероховатость, a — непрозрачность, glow — свечение.
#[derive(Clone, Copy)]
struct Px {
    c: [f32; 3],
    h: f32,
    r: f32,
    a: f32,
    glow: f32,
}

type Rgb = [f32; 3];

fn rgb(hex: u32) -> Rgb {
    [16, 8, 0].map(|s| (hex >> s & 255) as f32 / 255.0)
}
fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}
fn mul(a: Rgb, k: f32) -> Rgb {
    a.map(|v| v * k)
}
/// Плавная ступень от a до b.
pub fn step(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
fn hash(x: i32, y: i32, s: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ s.wrapping_mul(0xC2B2_AE3D);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    ((h ^ (h >> 15)) >> 8) as f32 / (1u32 << 24) as f32
}
/// Плавный шум 0..1 с целым числом клеток по сторонам.
fn noise(u: f32, v: f32, fu: i32, fv: i32, s: u32) -> f32 {
    let (x, y) = (u * fu as f32, v * fv as f32);
    let (i, j) = (x.floor() as i32, y.floor() as i32);
    let (tx, ty) = (step(0.0, 1.0, x - i as f32), step(0.0, 1.0, y - j as f32));
    let h = |a: i32, b: i32| hash((i + a).rem_euclid(fu), (j + b).rem_euclid(fv), s);
    let (p, q) = (h(0, 0) + (h(1, 0) - h(0, 0)) * tx, h(0, 1) + (h(1, 1) - h(0, 1)) * tx);
    p + (q - p) * ty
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
/// Кладка: сдвиг ряда на полкирпича. Отдаёт место внутри кирпича 0..1 и его случайное число.
fn courses(u: f32, v: f32, nu: i32, nv: i32, shift: f32, s: u32) -> (f32, f32, f32) {
    let y = v * nv as f32;
    let row = y.floor() as i32;
    let x = u * nu as f32 + if row & 1 == 1 { shift } else { 0.0 };
    let col = (x.floor() as i32).rem_euclid(nu);
    (x - x.floor(), y - row as f32, hash(col, row.rem_euclid(nv), s))
}
/// Близость к краю клетки: 0 на шве, 1 внутри. w — ширина шва.
fn inner(x: f32, y: f32, wx: f32, wy: f32) -> f32 {
    step(0.0, wx, x.min(1.0 - x)) * step(0.0, wy, y.min(1.0 - y))
}
/// Прямоугольник с мягким краем.
fn rect(u: f32, v: f32, r: [f32; 4], soft: f32) -> f32 {
    step(r[0] - soft, r[0] + soft, u) * (1.0 - step(r[2] - soft, r[2] + soft, u)) * step(r[1] - soft, r[1] + soft, v) * (1.0 - step(r[3] - soft, r[3] + soft, v))
}
fn px(c: Rgb, h: f32, r: f32) -> Px {
    Px { c, h, r, a: 1.0, glow: 0.0 }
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
    let crack = step(0.0, 0.012, (fbm(u, v, 3, 5, s + 33) - 0.5).abs());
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
    let blade = noise(u, v, 128, 64, s + 3) * 0.5 + noise(u, v, 64, 128, s + 4) * 0.5;
    let dry = step(0.56, 0.72, fbm(u, v, 5, 3, s + 6));
    let c = mix(mix(a, b, patch), rgb(0x8c7f4a), dry * 0.45);
    px(mul(c, 0.55 + 0.75 * blade), blade * 0.02, 0.95)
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
fn paint(l: L, u: f32, v: f32) -> Px {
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
            let mut p = px(mix(rgb(0x142b28), rgb(0x27433c), f), f * 0.03, 0.08);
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
            let broken = if id > 0.86 { step(0.0, 0.03, (fbm(u, v, 5, 4, 16) - 0.5).abs()) } else { 1.0 };
            px(mul(mix(rgb(0x4e4c46), rgb(0x99958b), k * broken), 0.72 + 0.2 * f + 0.2 * id), k * 0.014 + f * 0.003 + id * 0.004, 0.9)
        }
        L::Concrete => concrete(u, v, rgb(0x96938c), 17),
        L::Panel | L::PanelB => {
            // Панель 2 на 2 метра: крошка и промазанные чёрным швы.
            let c = if l == L::Panel { rgb(0xa9a59a) } else { rgb(0x848f97) };
            let (d, e, id) = pebbles(u, v, 56, 18);
            let stone = step(0.0, 0.25, e - d);
            let seam = inner(u, v, 0.012, 0.012);
            let tar = inner(u, v, 0.03, 0.03);
            let drip = step(0.55, 0.8, noise(u, v, 26, 2, 19)) * (1.0 - v) * 0.12;
            let blot = fbm(u, v, 3, 4, 20);
            let k = (0.92 + 0.1 * blot) * (0.85 + 0.2 * id * stone) * (1.0 - drip);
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
            // Бежевые полосы с цветком.
            let s = step(0.44, 0.5, ((u * 10.0).fract() - 0.5).abs() * 2.0) * 0.5;
            let (x, y, _) = courses(u, v, 5, 5, 0.5, 40);
            let (a, b) = (x - 0.5, y - 0.5);
            let r = (a * a + b * b).sqrt();
            let petal = step(0.02, -0.02, r - 0.13 - 0.07 * (b.atan2(a) * 5.0).cos());
            let mut p = paper(u, v, rgb(0xcdb98e), rgb(0xa98d5c), s, 41);
            p.c = mix(p.c, rgb(0x9a4b3c), petal * 0.75);
            p
        }
        L::PaperB => {
            // Зелёные ромбы.
            let (a, b) = ((u * 6.0 + v * 6.0).fract() - 0.5, (u * 6.0 - v * 6.0).rem_euclid(1.0) - 0.5);
            let line = step(0.4, 0.46, a.abs().max(b.abs()));
            let dot = step(0.13, 0.1, (a * a + b * b).sqrt());
            paper(u, v, rgb(0x8fa57c), rgb(0xd5d3a4), line.max(dot), 43)
        }
        L::PaperC => {
            // Голубые в мелкую полоску.
            let s = (u * 32.0 * std::f32::consts::TAU).sin() * 0.5 + 0.5;
            let wide = step(0.6, 0.65, ((u * 4.0).fract() - 0.5).abs() * 2.0);
            paper(u, v, rgb(0x8ea9b8), rgb(0xd9dfdc), s * 0.35 + wide * 0.5, 44)
        }
        L::PaperD => {
            // Розовато-коричневые завитки.
            let w = ((u * 8.0 + (v * 6.0 * std::f32::consts::TAU).sin() * 0.25) * std::f32::consts::TAU).sin();
            paper(u, v, rgb(0xb08a7a), rgb(0xe0c5ae), step(0.55, 0.75, w), 45)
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
        L::LockLow => iron_door(u, 1.0 - v),
        L::LockTop => iron_door(u, 2.0 - v),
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
            // Стебли дугой от корня: у каждого свой рост, наклон и цвет, часть сухая.
            let mut p = px(rgb(0x4a6031), 0.0, 0.9);
            p.a = 0.0;
            let y = 1.0 - v;
            for k in 0..22 {
                let r = |j: i32| hash(k, j, 170);
                let (root, tall, lean) = (0.5 + (r(0) - 0.5) * 0.62, 0.42 + 0.56 * r(1), (r(2) - 0.5) * 0.9);
                if y > tall {
                    continue;
                }
                let t = y / tall;
                let d = (u - root - lean * t * t * tall * 0.75).abs();
                if d < 0.017 * (1.0 - t).powf(0.7) + 0.003 {
                    let dry = step(0.62, 0.8, r(3));
                    p.c = mul(mix(mix(rgb(0x2a3c1b), rgb(0x627a42), t * 0.8 + r(4) * 0.2), rgb(0x8a7c52), dry * 0.85), 0.8 + 0.35 * r(5));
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
            let vein = step(0.06, 0.0, (fbm(u, v, 4, 4, 76) - 0.5).abs());
            let mut p = px(mix(mix(rgb(0x2c2a16), rgb(0x59602a), f), rgb(0x9fae3f), vein * 0.8), vein * 0.05 + f * 0.05, 0.15);
            p.glow = vein * 0.35 + f * 0.08;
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
    }
}

/// Слой целиком со всеми уменьшенными копиями: цвет и свойства.
fn layer(l: L, side: usize) -> (Vec<u8>, Vec<u8>) {
    let p: Vec<Px> = (0..side * side).map(|i| paint(l, ((i % side) as f32 + 0.5) / side as f32, ((i / side) as f32 + 0.5) / side as f32)).collect();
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
        a.extend(col.iter().flat_map(|c| [byte(c[0]), byte(c[1]), byte(c[2]), byte(if l == L::Glass || l == L::Water { c[3] } else { c[3] * keep })]));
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
pub fn paint_all(side: usize) -> (Image, Image) {
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).min(ALL.len());
    let step = ALL.len().div_ceil(threads);
    let parts: Vec<Vec<(Vec<u8>, Vec<u8>)>> = std::thread::scope(|s| {
        let jobs: Vec<_> = ALL.chunks(step).map(|c| s.spawn(move || c.iter().map(|l| layer(*l, side)).collect())).collect();
        jobs.into_iter().map(|j| j.join().expect("рисование текстур")).collect()
    });
    let (mut a, mut b) = (vec![], vec![]);
    for (c, d) in parts.into_iter().flatten() {
        a.extend(c);
        b.extend(d);
    }
    (image(side, a, TextureFormat::Rgba8UnormSrgb), image(side, b, TextureFormat::Rgba8Unorm))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Размер данных совпадает с тем, что ждёт видеокарта: все слои со всеми уменьшенными копиями.
    #[test]
    fn arrays_are_complete() {
        let side = 256;
        let (a, b) = paint_all(side);
        let one: usize = (0..mips(side)).map(|m| (side >> m).pow(2) * 4).sum();
        assert_eq!(a.data.map(|d| d.len()), Some(one * ALL.len()));
        assert_eq!(b.data.map(|d| d.len()), Some(one * ALL.len()));
    }
}
