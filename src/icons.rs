//! Картинки интерфейса. Предметы сняты с их же моделей: один ракурс, один свет. Знаки состояния — силуэты
//! на сетке 48×48. Всё считается один раз при запуске.
use crate::{
    arms::weapon,
    props::blocks,
    shapes::{Block, Ink, Stuff, solid},
    textures::{fbm, step},
};
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use sim::{ALL_ITEMS, Item};
use std::f32::consts::{PI, TAU};

/// Сторона картинки предмета, точек.
const SIDE: usize = 224;
/// Точек на клетку сетки знака и поле вокруг неё под тень, клеток.
const FINE: usize = 3;
pub const PAD: f32 = 4.0;
const SIGN: usize = (48 + 2 * PAD as usize) * FINE;
/// Кадров кольца действия и глаза.
pub const RING: usize = 48;
pub const LIDS: usize = 8;
/// Срезанный угол бирки, точек.
pub const CUT: f32 = 36.0;

const DARK: [f32; 3] = [20.0, 17.0, 13.0];
const BONE: [f32; 3] = [233.0, 225.0, 207.0];

/// Знак состояния.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Glyph {
    Heart,
    Food,
    Water,
    Stamina,
    Blood,
    Fracture,
    Burn,
    Germ,
    Poison,
    Illness,
    Cold,
    Tired,
    Load,
    Slime,
    Note,
    Fist,
    Aim,
    Sight,
    Hand,
    Jump,
    Stand,
    Crouch,
    Prone,
    Reload,
    Board,
    Blast,
    Lamp,
    Chart,
    Pack,
    Pause,
    Swap,
}
use Glyph::*;
pub const GLYPHS: [Glyph; 31] = [Heart, Food, Water, Stamina, Blood, Fracture, Burn, Germ, Poison, Illness, Cold, Tired, Load, Slime, Note, Fist, Aim, Sight, Hand, Jump, Stand, Crouch, Prone, Reload, Board, Blast, Lamp, Chart, Pack, Pause, Swap];

/// Силуэт: что нарисовано и что из этого вырезано.
fn outline(g: Glyph) -> (&'static str, &'static str) {
    match g {
        Heart => ("M24 44 6 26C0 19 3 7 14 6c5 0 8 3 10 6 2-3 5-6 10-6 11 1 14 13 8 20z", ""),
        // Банка.
        Food => ("M8 8c0-6 32-6 32 0v32c0 6-32 6-32 0z", ""),
        Water => ("M24 3c8 11 14 18 14 27a14 14 0 0 1-28 0C10 21 16 14 24 3z", ""),
        Stamina => ("M28 3 9 27h12l-3 18 21-26H26z", ""),
        Blood => ("M16 3c5 7 9 12 9 18a9 9 0 0 1-18 0c0-6 4-11 9-18zM34 20c4 6 8 10 8 15a8 8 0 0 1-16 0c0-5 4-9 8-15z", ""),
        Fracture => ("M9 32 19 22 22 26 20 29 16 39zM39 16 29 26 26 22 28 19 32 9zM3 34a5 5 0 0 1 10 0a5 5 0 0 1-10 0zM9 40a5 5 0 0 1 10 0a5 5 0 0 1-10 0zM35 14a5 5 0 0 1 10 0a5 5 0 0 1-10 0zM29 8a5 5 0 0 1 10 0a5 5 0 0 1-10 0z", ""),
        Burn => ("M25 3c2 8 13 14 13 27a14 14 0 0 1-28 0c0-7 4-11 6-16 2 3 3 5 3 8 4-5 6-11 6-19z", ""),
        Germ => ("M22 3h4v42h-4zM3 22h42v4H3zM10 7l31 31-3 3L7 10zM38 7l3 3L10 41l-3-3zM12 24a12 12 0 0 1 24 0a12 12 0 0 1-24 0z", "M17 20a3 3 0 0 1 6 0a3 3 0 0 1-6 0zM25 27a3 3 0 0 1 6 0a3 3 0 0 1-6 0z"),
        // Череп.
        Poison => ("M24 4C13 4 6 11 6 21c0 6 3 10 8 12v10h20V33c5-2 8-6 8-12C42 11 35 4 24 4z", "M12 22a4.5 4.5 0 0 1 9 0a4.5 4.5 0 0 1-9 0zM27 22a4.5 4.5 0 0 1 9 0a4.5 4.5 0 0 1-9 0zM22.5 35h3v8h-3z"),
        // Градусник.
        Illness => ("M18 9a6 6 0 0 1 12 0v19a10 10 0 1 1-12 0z", "M22.5 11h3v15h-3z"),
        Cold => ("M22 3h4v8l5-4 2 3-7 6v6l5-3 1-9 4 1-1 6 7-4 2 3-7 4 6 2-1 4-9-3-5 3 5 3 9-3 1 4-6 2 7 4-2 3-7-4 1 6-4 1-1-9-5-3v6l7 6-2 3-5-4v8h-4v-8l-5 4-2-3 7-6v-6l-5 3-1 9-4-1 1-6-7 4-2-3 7-4-6-2 1-4 9 3 5-3-5-3-9 3-1-4 6-2-7-4 2-3 7 4-1-6 4-1 1 9 5 3v-6l-7-6 2-3 5 4z", ""),
        // Месяц.
        Tired => ("M29 4a20 20 0 1 0 14 29a17 17 0 0 1-14-29z", ""),
        // Гиря.
        Load => ("M12 19h24l8 25H4zM15 13a9 9 0 0 1 18 0a9 9 0 0 1-18 0z", "M20 13a4 4 0 0 1 8 0a4 4 0 0 1-8 0z"),
        Slime => ("M14 5c5 6-5 12 0 19c5 7-5 12 0 19h-6c-5-7 5-12 0-19c-5-7 5-13 0-19zM27 5c5 6-5 12 0 19c5 7-5 12 0 19h-6c-5-7 5-12 0-19c-5-7 5-13 0-19zM40 5c5 6-5 12 0 19c5 7-5 12 0 19h-6c-5-7 5-12 0-19c-5-7 5-13 0-19z", ""),
        Note => ("M9 4h21l9 9v31H9z", "M15 19h18v3H15zM15 27h18v3H15zM15 35h11v3H15z"),
        // Дальше кнопки под пальцы. Кулак: костяшки и сжатая ладонь с большим пальцем.
        Fist => ("M6 15.75a3.75 3.75 0 0 1 7.5 0V27h-7.5zM14.5 12.75a3.75 3.75 0 0 1 7.5 0V27h-7.5zM23 12.75a3.75 3.75 0 0 1 7.5 0V27h-7.5zM31.5 15.0a3.0 3.0 0 0 1 6 0V24h-6zM6 28h33v6c0 6-4 10-10 10H16C10 44 6 40 6 34z", "M22 34h18v2.5H22z"),
        Aim => ("M8 24a16 16 0 0 1 32 0a16 16 0 0 1-32 0zM22 2h4v10h-4zM22 36h4v10h-4zM2 22h10v4H2zM36 22h10v4H36z", "M12 24a12 12 0 0 1 24 0a12 12 0 0 1-24 0z"),
        // Целик с прорезью и мушка в ней.
        Sight => ("M3 16h11v14h20V16h11v24H3zM21 7h6v20h-6z", ""),
        // Раскрытая ладонь.
        Hand => ("M13 12.5a2.5 2.5 0 0 1 5 0V27h-5zM19.4 6.5a2.5 2.5 0 0 1 5 0V27h-5zM25.8 8.5a2.5 2.5 0 0 1 5 0V27h-5zM32.2 14.4a2.4 2.4 0 0 1 4.8 0V27h-4.8zM13 24h24v9c0 7-4 12-12 12-6 0-9-2-12-7L5 27c-2-3 2-6 5-4l3 4z", ""),
        Jump => ("M19 9a5 5 0 0 1 10 0a5 5 0 0 1-10 0zM6 5l4-2 9 13h10L38 3l4 2-10 16v7l8 4-3 9-5-1 2-5-10-4-10 4 2 5-5 1-3-9 8-4v-7zM12 44h24v3H12z", ""),
        Stand => ("M19 7a5 5 0 0 1 10 0a5 5 0 0 1-10 0zM16 14h16l1 15h-4l-1 16h-3V31h-2v14h-3l-1-16h-4z", ""),
        Crouch => ("M25 11a5 5 0 0 1 10 0a5 5 0 0 1-10 0zM18 18h12l5 9h6v4h-9l-4-5-3 5h11l1 14h-5l-1-9H18l-6 9H7l5-12z", ""),
        Prone => ("M35 23a5 5 0 0 1 10 0a5 5 0 0 1-10 0zM3 33l16-3 13-4 5 4 6 4v4H33l-3-3-8 3H3z", ""),
        Reload => ("M24 5a19 19 0 1 0 19 19h-6a13 13 0 1 1-13-13zM24 0l12 8-12 8z", ""),
        // Две доски на гвоздях.
        Board => ("M3 13 45 7v11L3 24zM3 27 45 31v11L3 38z", "M8 17.5a1.7 1.7 0 0 1 3.4 0a1.7 1.7 0 0 1-3.4 0zM36.5 13.5a1.7 1.7 0 0 1 3.4 0a1.7 1.7 0 0 1-3.4 0zM8 33a1.7 1.7 0 0 1 3.4 0a1.7 1.7 0 0 1-3.4 0zM36.5 36a1.7 1.7 0 0 1 3.4 0a1.7 1.7 0 0 1-3.4 0z"),
        // Вспышка.
        Blast => ("M24.0 2.0 28.1 12.7 38.1 7.1 34.4 18.0 45.7 20.2 35.8 26.1 43.1 35.0 31.7 33.2 31.5 44.7 24.0 36.0 16.5 44.7 16.3 33.2 4.9 35.0 12.2 26.1 2.3 20.2 13.6 18.0 9.9 7.1 19.9 12.7z", ""),
        // Фонарик и луч.
        Lamp => ("M3 19h20l8-7v24l-8-7H3zM36 22h9v4h-9zM35 14l7-5 2 3-7 5zM35 34l2-3 7 5-2 3z", "M10 22.5h7v3h-7z"),
        Chart => ("M4 10 16 5v33L4 43zM18 5 30 10v33L18 38zM32 10 44 5v33L32 43z", ""),
        // Рюкзак.
        Pack => ("M17 10V7c0-4 14-4 14 0v3h-3V8h-8v2zM11 20c0-7 4-10 13-10 9 0 13 3 13 10v24H11zM5 28h4v14H7c-1 0-2-1-2-2zM39 28h4v12c0 1-1 2-2 2h-2z", "M16 27h16v2.5H16zM16 34h16v2.5H16z"),
        Pause => ("M13 8h8v32h-8zM27 8h8v32h-8z", ""),
        // Другой способ: стрелки навстречу.
        Swap => ("M4 13h26V5l15 11-15 11v-8H4zM44 29H18v-8L3 32l15 11v-8h26z", ""),
    }
}

#[derive(Resource)]
pub struct Icons {
    /// По номеру предмета.
    items: Vec<Handle<Image>>,
    /// Тёмная подложка с тенью и белый силуэт по номеру знака.
    base: Vec<Handle<Image>>,
    fill: Vec<Handle<Image>>,
    /// Полоса из `RING` кадров: сколько круга пройдено.
    pub ring: Handle<Image>,
    /// Полоса из `LIDS` кадров: от щёлки до открытого глаза.
    pub eye: Handle<Image>,
    /// Иней по краям экрана, тяжёлое веко, тетрадный лист, складская бирка.
    pub frost: Handle<Image>,
    pub lid: Handle<Image>,
    pub paper: Handle<Image>,
    pub tag: Handle<Image>,
}
impl Icons {
    pub fn item(&self, i: Item) -> Handle<Image> {
        self.items[i as usize].clone()
    }
    pub fn base(&self, g: Glyph) -> Handle<Image> {
        self.base[g as usize].clone()
    }
    pub fn fill(&self, g: Glyph) -> Handle<Image> {
        self.fill[g as usize].clone()
    }
}
/// Кадр из полосы квадратных кадров.
pub fn frame(k: usize) -> Rect {
    Rect::new((k * SIGN) as f32, 0.0, ((k + 1) * SIGN) as f32, SIGN as f32)
}

fn image(w: usize, h: usize, px: Vec<[u8; 4]>) -> Image {
    Image::new(Extent3d { width: w as u32, height: h as u32, depth_or_array_layers: 1 }, TextureDimension::D2, px.concat(), TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default())
}
fn srgb(c: f32) -> u8 {
    (c.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0).round() as u8
}

/// Как вещество выглядит на портрете: цвет точки с рисунком, сила блика и его острота.
fn grain(ink: &Ink, p: Vec3) -> ([f32; 3], f32, f32) {
    let noise = |f: f32, s: u32| fbm(p.x + p.z * 0.61, p.y + p.z * 0.37, f as i32, 3, s) - 0.5;
    let (k, shine) = match ink.stuff {
        // Нить основы и утка.
        Stuff::Cloth | Stuff::Neat => (1.0 + 0.07 * ((p.x + p.y * 0.3) * 1500.0).sin() * ((p.z + p.y * 0.7) * 1500.0).sin() + noise(26.0, 3) * 0.3, 0.03),
        Stuff::Wood => (1.0 + 0.16 * ((p.z + p.y) * 420.0 + noise(5.0, 5) * 14.0).sin() + noise(40.0, 6) * 0.22, 0.1),
        Stuff::Steel => (1.0 + noise(60.0, 7) * 0.16, 0.95),
        Stuff::Rubber => (1.0, 0.16),
        _ => (1.0 + noise(34.0, 9) * 0.12, 0.42),
    };
    let gloss = (1.0 - ink.rough).clamp(0.02, 0.95);
    (ink.color.map(|c| (c * 1.7 + 0.022).min(1.0) * k), shine * gloss, 4.0 + 90.0 * gloss * gloss)
}

/// Портрет предмета: прямоугольная проекция, тёплый свет слева сверху, холодный справа, блики по веществу, тень в щелях.
fn portrait(i: Item) -> Image {
    // Оружие показываем сбоку и кладём по диагонали: так оно занимает весь квадрат. Длинное тоже, иначе от него остаётся полоска.
    let view = match i {
        _ if weapon(i).is_some() => Quat::from_rotation_z(0.55) * Quat::from_rotation_x(0.28) * Quat::from_rotation_y(-0.32 + PI / 2.0),
        Item::Arrow | Item::Bolt | Item::Boards | Item::Splint | Item::Silencer => Quat::from_rotation_z(0.55) * Quat::from_rotation_x(0.75) * Quat::from_rotation_y(-0.25),
        // Лежит на полу: смотрим почти сверху.
        Item::Jacket | Item::Vest | Item::Snare | Item::Key | Item::Pick | Item::Rope | Item::Tourniquet => Quat::from_rotation_x(1.12) * Quat::from_rotation_y(-0.22),
        _ => Quat::from_rotation_x(0.42) * Quat::from_rotation_y(-0.55),
    };
    let all = solid(&blocks(i).into_iter().map(Block::round).collect::<Vec<_>>());
    let (lo, hi) = all.at.iter().map(|p| view * *p).fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(p), b.max(p)));

    const FINE: usize = 3;
    let n = SIDE * FINE;
    // Поле вокруг предмета 8%.
    let scale = n as f32 / ((hi.x - lo.x).max(hi.y - lo.y) * 1.08);
    let mid = (lo + hi) / 2.0;
    // Глубина и номер треугольника с местом внутри него: красим потом, только то, что видно.
    let mut depth = vec![f32::MIN; n * n];
    let mut face = vec![(0u32, 0.0f32, 0.0f32); n * n];
    for (id, t) in all.index.chunks(3).enumerate() {
        let p = [0, 1, 2].map(|k| {
            let q = (view * all.at[t[k] as usize] - mid) * scale;
            Vec3::new(q.x + n as f32 / 2.0, n as f32 / 2.0 - q.y, q.z)
        });
        let (a, b) = p.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(*p), b.max(*p)));
        let (u, v) = (p[1] - p[0], p[2] - p[0]);
        let det = u.x * v.y - u.y * v.x;
        if det.abs() < 1e-4 {
            continue;
        }
        for y in a.y.max(0.0) as usize..(b.y.ceil() as usize).min(n) {
            for x in a.x.max(0.0) as usize..(b.x.ceil() as usize).min(n) {
                let d = Vec2::new(x as f32 + 0.5 - p[0].x, y as f32 + 0.5 - p[0].y);
                let (s, t) = ((d.x * v.y - d.y * v.x) / det, (u.x * d.y - u.y * d.x) / det);
                let z = p[0].z + u.z * s + v.z * t;
                if s >= 0.0 && t >= 0.0 && s + t <= 1.0 && z > depth[y * n + x] {
                    (depth[y * n + x], face[y * n + x]) = (z, (id as u32, s, t));
                }
            }
        }
    }
    let seen = |x: i32, y: i32| (0..n as i32).contains(&x) && (0..n as i32).contains(&y) && depth[y as usize * n + x as usize] > f32::MIN;
    let (warm, cool) = (Vec3::new(-2.0, 4.0, 3.0).normalize(), Vec3::new(3.0, 1.0, 2.0).normalize());
    let half = [warm, cool].map(|l| (l + Vec3::Z).normalize());
    let color = |at: usize, open: f32| {
        let (id, s, t) = face[at];
        let v = [0, 1, 2].map(|k| all.index[id as usize * 3 + k] as usize);
        let mix = |f: &dyn Fn(usize) -> Vec3| f(v[0]) * (1.0 - s - t) + f(v[1]) * s + f(v[2]) * t;
        let normal = (view * mix(&|k| all.normal[k])).normalize_or(Vec3::Z);
        let ink = Ink { color: mix(&|k| Vec3::from(all.ink[k].color)).to_array(), ..all.ink[v[0]] };
        let (base, shine, sharp) = grain(&ink, mix(&|k| all.at[k]));
        let (a, b) = (normal.dot(warm).max(0.0) * 3.5, normal.dot(cool).max(0.0) * 1.15);
        let gleam = [normal.dot(half[0]), normal.dot(half[1])].map(|d| d.max(0.0).powf(sharp) * shine);
        // Скользящий свет по краю отделяет тёмное от тёмного фона.
        let edge = (1.0 - normal.z.max(0.0)).powi(3) * 0.13;
        let up = 0.75 + 0.35 * normal.y;
        std::array::from_fn::<f32, 3, _>(|k| {
            let light = (up + a * [1.0, 0.871, 0.716][k] + b * [0.392, 0.552, 0.745][k]) / PI;
            let gloss = gleam[0] * [0.8, 0.72, 0.6][k] + gleam[1] * [0.16, 0.22, 0.3][k];
            (base[k] * light + gloss) * open + edge * [0.5, 0.6, 0.72][k]
        })
    };
    // Насколько точка открыта: соседи, которые торчат к нам, её затеняют.
    let open = |x: i32, y: i32| {
        let z = depth[y as usize * n + x as usize];
        let mut shut = 0.0;
        for k in 0..16 {
            let (s, c) = (k as f32 * 2.4).sin_cos();
            let r = 5.0 + k as f32 * 2.6;
            let (px, py) = (x + (c * r) as i32, y + (s * r) as i32);
            if seen(px, py) {
                let up = (depth[py as usize * n + px as usize] - z) / r;
                // Далёкое впереди не прижато к точке и тени не даёт.
                shut += step(0.25, 1.4, up) * (1.0 - step(5.0, 14.0, up));
            }
        }
        1.0 - 0.72 * (shut / 9.0f32).min(1.0)
    };
    let around: [(i32, i32); 8] = std::array::from_fn(|k| (k as f32 / 8.0 * TAU).sin_cos()).map(|(s, c)| ((c * 7.0) as i32, (s * 7.0) as i32));
    let mut px = vec![];
    for y in 0..SIDE {
        for x in 0..SIDE {
            // Тонкая полупрозрачная кромка отделяет предмет и от светлых обоев, и от ночи.
            let (mut sum, mut hit, mut rim) = ([0.0; 3], 0.0f32, 0.0f32);
            let mut shade = None;
            for k in 0..FINE * FINE {
                let (fx, fy) = ((x * FINE + k % FINE) as i32, (y * FINE + k / FINE) as i32);
                if seen(fx, fy) {
                    let c = color(fy as usize * n + fx as usize, *shade.get_or_insert_with(|| open(fx, fy)));
                    (0..3).for_each(|i| sum[i] += c[i].min(1.0));
                    hit += 1.0;
                } else {
                    rim += around.iter().filter(|d| seen(fx + d.0, fy + d.1)).count() as f32 / 8.0;
                }
            }
            let a = hit + rim * 0.7;
            px.push([srgb(sum[0] / a.max(1e-3)), srgb(sum[1] / a.max(1e-3)), srgb(sum[2] / a.max(1e-3)), (a / (FINE * FINE) as f32 * 255.0) as u8]);
        }
    }
    image(SIDE, SIDE, px)
}
/// Все портреты сразу, на всех ядрах: по одному они задержали бы запуск.
fn portraits() -> Vec<Image> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let cores = std::thread::available_parallelism().map_or(2, |n| n.get()).min(12);
    let mut all: Vec<(usize, Image)> = std::thread::scope(|s| {
        let hands: Vec<_> = (0..cores).map(|_| s.spawn(|| {
            let mut mine = vec![];
            loop {
                let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(i) = ALL_ITEMS.get(k) else { return mine };
                mine.push((k, portrait(*i)));
            }
        })).collect();
        hands.into_iter().flat_map(|h| h.join().expect("портрет нарисован")).collect()
    });
    all.sort_by_key(|p| p.0);
    all.into_iter().map(|p| p.1).collect()
}

type P = (f32, f32);
/// Замкнутые ломаные из записи контура: M, L, H, V, C, A и Z, большие буквы — от нуля, малые — от прошлой точки.
fn path(s: &str) -> Vec<Vec<P>> {
    let b = s.as_bytes();
    let (mut k, mut cmd, mut out, mut at) = (0, b'M', Vec::<Vec<P>>::new(), (0.0f32, 0.0f32));
    while k < b.len() {
        if b[k].is_ascii_alphabetic() {
            cmd = b[k];
            k += 1;
        }
        if cmd == b'z' {
            at = out.last().map_or(at, |v| v[0]);
            // Следующий контур начнётся со своей буквы.
            cmd = b'M';
            continue;
        }
        let mut num = || {
            while k < b.len() && matches!(b[k], b' ' | b',') {
                k += 1;
            }
            let from = k;
            k += 1;
            while k < b.len() && (b[k].is_ascii_digit() || b[k] == b'.') {
                k += 1;
            }
            s[from..k].parse::<f32>().expect("число в контуре знака")
        };
        let o = if cmd.is_ascii_lowercase() { at } else { (0.0, 0.0) };
        let mut to = |v: P| {
            out.last_mut().expect("контур начинается с M").push(v);
            v
        };
        match cmd.to_ascii_uppercase() {
            b'M' => {
                at = (num() + o.0, num() + o.1);
                out.push(vec![at]);
                // Числа после первой точки — отрезки.
                cmd = b'L';
            }
            b'L' => at = to((num() + o.0, num() + o.1)),
            b'H' => at = to((num() + o.0, at.1)),
            b'V' => at = to((at.0, num() + o.1)),
            b'C' => {
                let p = [at, (num() + o.0, num() + o.1), (num() + o.0, num() + o.1), (num() + o.0, num() + o.1)];
                for i in 1..=12 {
                    let (t, u) = (i as f32 / 12.0, 1.0 - i as f32 / 12.0);
                    let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
                    at = to((0..4).fold((0.0, 0.0), |a, j| (a.0 + p[j].0 * w[j], a.1 + p[j].1 * w[j])));
                }
            }
            b'A' => {
                let (r, _, _, large, sweep) = (num(), num(), num(), num() > 0.0, num() > 0.0);
                let end = (num() + o.0, num() + o.1);
                let (dx, dy) = ((end.0 - at.0) / 2.0, (end.1 - at.1) / 2.0);
                let half = dx.hypot(dy);
                let r = r.max(half);
                let off = (r * r - half * half).max(0.0).sqrt() / half * if large == sweep { -1.0 } else { 1.0 };
                let mid = (at.0 + dx - dy * off, at.1 + dy + dx * off);
                let from = (at.1 - mid.1).atan2(at.0 - mid.0);
                let turn = ((end.1 - mid.1).atan2(end.0 - mid.0) - from).rem_euclid(TAU) - if sweep { 0.0 } else { TAU };
                for i in 1..=18 {
                    let a = from + turn * i as f32 / 18.0;
                    at = to((mid.0 + a.cos() * r, mid.1 + a.sin() * r));
                }
            }
            c => unreachable!("буква {} в контуре знака", c as char),
        }
    }
    out
}

/// Расстояние до края многоугольника, внутри отрицательное.
fn poly(p: P, v: &[P]) -> f32 {
    let (mut d, mut inside) = (f32::MAX, false);
    for k in 0..v.len() {
        let (a, b) = (v[k], v[(k + 1) % v.len()]);
        let (e, q) = ((b.0 - a.0, b.1 - a.1), (p.0 - a.0, p.1 - a.1));
        let t = ((q.0 * e.0 + q.1 * e.1) / (e.0 * e.0 + e.1 * e.1).max(1e-6)).clamp(0.0, 1.0);
        d = d.min((q.0 - e.0 * t).hypot(q.1 - e.1 * t));
        if (a.1 > p.1) != (b.1 > p.1) && p.0 < e.0 * (p.1 - a.1) / e.1 + a.0 {
            inside = !inside;
        }
    }
    if inside { -d } else { d }
}

/// Слой поверх слоя: цвет и непрозрачность.
fn over(a: [f32; 4], c: [f32; 3], k: f32) -> [f32; 4] {
    let out = k + a[3] * (1.0 - k);
    let mix = |i: usize| if out > 0.0 { (c[i] * k + a[i] * a[3] * (1.0 - k)) / out } else { 0.0 };
    [mix(0), mix(1), mix(2), out]
}
fn bytes(c: [f32; 4]) -> [u8; 4] {
    [c[0] as u8, c[1] as u8, c[2] as u8, (c[3] * 255.0) as u8]
}

/// Полоса кадров по расстоянию до силуэта: подложка с тенью или белая заливка.
fn stamp(frames: usize, solid: bool, d: impl Fn(usize, P) -> f32) -> Image {
    let edge = |d: f32| (0.5 - d * FINE as f32).clamp(0.0, 1.0);
    let px = (0..SIGN * frames * SIGN).map(|i| {
        let (x, y) = (i % (SIGN * frames), i / (SIGN * frames));
        let (k, p) = (x / SIGN, (((x % SIGN) as f32 + 0.5) / FINE as f32 - PAD, (y as f32 + 0.5) / FINE as f32 - PAD));
        let here = d(k, p);
        if solid {
            return [255, 255, 255, (edge(here) * 255.0) as u8];
        }
        let near = |d: f32, r: f32| (1.0 - d / r).clamp(0.0, 1.0);
        let shadow = (near(here, 1.6) * 0.8).max(near(d(k, (p.0, p.1 - 1.4)), 4.0).powi(2) * 0.55);
        let c = over([0.0; 4], [0.0; 3], shadow);
        let c = over(c, DARK, edge(here) * 0.82);
        bytes(over(c, BONE, edge(here.abs() - 0.7) * 0.3))
    });
    image(SIGN * frames, SIGN, px.collect())
}
fn sign(g: Glyph, solid: bool) -> Image {
    let (add, cut) = outline(g);
    drawn(add, cut, solid)
}
/// Силуэт по контуру: `solid` — белая заливка, которую красят, иначе тёмная подложка с тенью под неё.
pub fn drawn(add: &str, cut: &str, solid: bool) -> Image {
    let (add, cut) = (path(add), path(cut));
    let nearest = |p: P, v: &[Vec<P>]| v.iter().map(|v| poly(p, v)).fold(f32::MAX, f32::min);
    stamp(1, solid, |_, p| nearest(p, &add).max(-nearest(p, &cut)))
}
/// Кольцо действия: тонкая дуга по часовой стрелке от верха.
fn ring() -> Image {
    stamp(RING, true, |k, p| {
        let (x, y) = (p.0 - 24.0, p.1 - 24.0);
        let turn = (x.atan2(-y) / TAU).rem_euclid(1.0);
        let d = (x.hypot(y) - 22.0).abs() - 1.4;
        if turn <= k as f32 / (RING - 1) as f32 { d } else { d.max(1.0) }
    })
}
/// Глаз: миндалина с вырезом вокруг зрачка; чем хуже видно человека, тем уже.
fn eye() -> Image {
    stamp(LIDS, true, |k, p| {
        let open = 0.1 + 0.9 * k as f32 / (LIDS - 1) as f32;
        let (x, y) = (p.0 - 24.0, p.1 - 24.0);
        let lid = 13.0 * open * (1.0 - (x / 21.0).powi(2)).max(0.0);
        let shape = if x.abs() < 21.0 { (y.abs() - lid) * 0.85 } else { (x.abs() - 21.0).hypot(y) };
        let r = x.hypot(y);
        // Белок пустой, край и зрачок сплошные.
        (shape.abs() - 1.5).min((r - 5.5).max(shape))
    })
}

/// Картинка на весь экран: цвет и прозрачность по месту от -1 до 1.
fn veil(f: impl Fn(f32, f32) -> [f32; 4]) -> Image {
    const W: usize = 640;
    const H: usize = 360;
    let px = (0..W * H).map(|i| {
        let c = f((i % W) as f32 / W as f32 * 2.0 - 1.0, (i / W) as f32 / H as f32 * 2.0 - 1.0);
        [srgb(c[0]), srgb(c[1]), srgb(c[2]), (c[3].clamp(0.0, 1.0) * 255.0) as u8]
    });
    image(W, H, px.collect())
}
/// Иней: тонкая неровная кромка у самых краёв, середина чистая.
fn frost() -> Image {
    veil(|x, y| {
        // Расстояние до края экрана в долях высоты: кромка одной толщины со всех сторон.
        let d = ((1.0 - x.abs()) * 16.0 / 9.0).min(1.0 - y.abs());
        let (u, v) = (x * 0.5 + 0.5, y * 0.5 + 0.5);
        let teeth = fbm(u, v, 46, 3, 502);
        let k = 1.0 - step(0.0, 0.05 + 0.12 * teeth * teeth, d);
        [0.62, 0.7, 0.76, k * (0.25 + 0.55 * fbm(u, v, 110, 2, 503))]
    })
}
/// Верхнее веко: выгнутая тёмная створка. Нижнее — она же вверх ногами.
fn lid() -> Image {
    veil(|x, y| [0.012, 0.008, 0.007, step(0.6 + 0.4 * x * x, 0.1 + 0.4 * x * x, y)])
}
/// Лист из тетради: потёртости, два сгиба, неровный край.
fn paper() -> Image {
    veil(|x, y| {
        let (u, v) = (x * 0.5 + 0.5, y * 0.5 + 0.5);
        let grain = fbm(u, v, 90, 2, 601) - 0.5;
        let worn = step(0.55, 0.8, fbm(u, v, 5, 4, 602));
        let fold = [x + 0.012, y - 0.01].map(|d| (-(d * 170.0).abs()).exp()).iter().sum::<f32>();
        let k = 1.0 + grain * 0.12 - worn * 0.1 - fold * 0.14;
        let torn = 0.992 - 0.014 * fbm(u, 0.3, 40, 3, 603);
        [0.61 * k, 0.52 * k, 0.345 * k * (1.0 - 0.1 * worn), if y.abs() > torn { 0.0 } else { 1.0 }]
    })
}
/// Складская бирка: картон со срезанными верхними углами. Тянется, углы остаются.
fn tag() -> Image {
    let n = CUT as usize * 3;
    let px = (0..n * n).map(|i| {
        let (x, y) = ((i % n) as f32 + 0.5, (i / n) as f32 + 0.5);
        let d = (CUT - x.min(n as f32 - x) - y) * std::f32::consts::FRAC_1_SQRT_2;
        [205, 191, 159, ((0.5 - d).clamp(0.0, 1.0) * 255.0) as u8]
    });
    image(n, n, px.collect())
}

impl FromWorld for Icons {
    fn from_world(w: &mut World) -> Self {
        let mut a = w.resource_mut::<Assets<Image>>();
        Icons {
            items: portraits().into_iter().map(|p| a.add(p)).collect(),
            base: GLYPHS.map(|g| a.add(sign(g, false))).into(),
            fill: GLYPHS.map(|g| a.add(sign(g, true))).into(),
            ring: a.add(ring()),
            eye: a.add(eye()),
            frost: a.add(frost()),
            lid: a.add(lid()),
            paper: a.add(paper()),
            tag: a.add(tag()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cover(i: &Image) -> f32 {
        let d = i.data.as_ref().unwrap();
        d.iter().skip(3).step_by(4).map(|a| f32::from(*a) / 255.0).sum::<f32>() / (d.len() / 4) as f32
    }

    /// Значок есть у каждого предмета и знака, виден и не залил весь квадрат.
    #[test]
    fn every_icon_is_drawn() {
        let all = portraits();
        for (i, p) in ALL_ITEMS.into_iter().zip(&all) {
            assert!((0.02..0.9).contains(&cover(p)), "{i:?}: {}", cover(p));
        }
        // Лист всех картинок, чтобы посмотреть глазами: ICONS=путь к файлу с сырыми точками.
        if let Ok(to) = std::env::var("ICONS") {
            std::fs::write(to, all.iter().flat_map(|p| p.data.clone().unwrap()).collect::<Vec<u8>>()).unwrap();
        }
        for (k, g) in GLYPHS.into_iter().enumerate() {
            assert_eq!(g as usize, k);
            assert!((0.1..0.7).contains(&cover(&sign(g, true))), "{g:?}: {}", cover(&sign(g, true)));
        }
    }

    /// Контур из образца: полукруг опускается до самого низа капли, фигуры не вылезают за поле картинки.
    #[test]
    fn paths_stay_on_grid() {
        let drop = path(outline(Water).0);
        let low = drop[0].iter().map(|p| p.1).fold(0.0, f32::max);
        assert!((low - 44.0).abs() < 0.1, "{low}");
        for g in GLYPHS {
            for p in path(outline(g).0).concat() {
                assert!((0.0..=48.0).contains(&p.0) && (0.0..=50.0).contains(&p.1), "{g:?}: {p:?}");
            }
        }
    }

    #[test]
    fn ring_fills_up() {
        let i = ring();
        let d = i.data.as_ref().unwrap();
        let part = |k: usize| (0..SIGN * SIGN).filter(|p| d[((p / SIGN) * SIGN * RING + k * SIGN + p % SIGN) * 4 + 3] > 128).count();
        let (none, half, all) = (part(0), part(RING / 2), part(RING - 1));
        assert!(none < 40 && half.abs_diff(all / 2) < all / 10 && all > 2000, "{none} {half} {all}");
    }
}
