//! Хлам на полосе: из чего он сделан и как его убирают. Каждая вещь — несколько частей, и каждая едет по-своему:
//! бочка катится, мачту тянут за конец, чемодан летит кувырком. Ставит и двигает части `airfield`.
//!
//! Свои оси вещи: начало посередине её места на земле, +X — в сторону обочины, куда её оттащат, Z — вдоль полосы.
use crate::{
    hull::{bar, lid, rod, skin, spin, Cell},
    sculpt::{Lumps, noise},
    shapes::{Block, Ink, Solid, Stuff, solid},
};
use bevy::prelude::*;
use citygen::{Junk, Litter};
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use world::Rng;

/// Как часть движется.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Go {
    /// Катится на боку, радиус.
    Roll(f32),
    /// Бочка: тоже катится, но набок не валится.
    Drum(f32),
    /// Её тянут за дальний конец: он приподнят на столько метров, остальное скребёт по земле. Половина длины.
    Drag { lift: f32, half: f32 },
    /// Едет по земле рывками.
    Push,
    /// Отброшена: летит на такую высоту и кувыркается столько полных оборотов.
    Toss { high: f32, spins: f32 },
}

pub struct Part {
    pub solid: Solid,
    /// Где часть лежит до уборки, в осях вещи.
    pub rest: Transform,
    pub go: Go,
    /// Трогается позже остальных на такую долю пути и ложится чуть в стороне.
    pub late: f32,
    pub aside: Vec3,
    /// Насколько повернётся вокруг вертикали к концу.
    pub twist: f32,
}
impl Part {
    fn new(solid: Solid, rest: Transform, go: Go) -> Self {
        Part { solid, rest, go, late: 0.0, aside: Vec3::ZERO, twist: 0.0 }
    }
    fn late(self, late: f32) -> Self {
        Part { late, ..self }
    }
    fn aside(self, x: f32, z: f32, twist: f32) -> Self {
        Part { aside: Vec3::new(x, 0.0, z), twist, ..self }
    }
}

/// Что слышно, пока вещь движется, и чем она ложится.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Noise {
    /// Железо по бетону: кузов, ёж, мачта.
    Scrape,
    /// Гулкая бочка.
    Drum,
    /// Дерево: ящики, катушка.
    Timber,
    /// Тонкий лист гремит и визжит.
    Tin,
    /// Ветки шуршат.
    Leaves,
    /// Мягкое: покрышки, чемоданы.
    Soft,
}
pub fn noise_of(k: Junk) -> Noise {
    match k {
        Junk::Car | Junk::Hedgehog | Junk::Mast => Noise::Scrape,
        Junk::Barrel => Noise::Drum,
        Junk::Spool | Junk::Crates => Noise::Timber,
        Junk::Sheet => Noise::Tin,
        Junk::Birch => Noise::Leaves,
        Junk::Tires | Junk::Bags => Noise::Soft,
    }
}
/// Сколько пыли поднимает и ржавая ли она.
pub fn dirt(k: Junk) -> (f32, bool) {
    match k {
        Junk::Car => (1.0, true),
        Junk::Hedgehog | Junk::Mast => (0.8, true),
        Junk::Sheet => (0.7, true),
        Junk::Crates | Junk::Birch => (0.8, false),
        Junk::Spool => (0.6, false),
        Junk::Barrel => (0.4, true),
        Junk::Tires | Junk::Bags => (0.35, false),
    }
}
/// За сколько секунд вещь останавливается сама, когда её отпустили.
pub fn coast(k: Junk) -> f32 {
    match k {
        Junk::Barrel => 2.0,
        Junk::Spool => 2.2,
        Junk::Tires => 1.9,
        Junk::Car => 1.2,
        Junk::Bags => 1.0,
        Junk::Crates => 0.8,
        _ => 0.55,
    }
}

// ---------- Краски ----------

const RUST: Ink = Ink::new([0.115, 0.048, 0.022], Stuff::Steel).rough(0.85);
const RAIL: Ink = Ink::new([0.10, 0.062, 0.042], Stuff::Steel).rough(0.75);
const STEEL: Ink = Ink::new([0.30, 0.31, 0.32], Stuff::Steel);
const DARK: Ink = Ink::new([0.022, 0.021, 0.020], Stuff::Paint).rough(0.85);
const RED: Ink = Ink::new([0.30, 0.035, 0.022], Stuff::Paint).rough(0.7);
const WHITE: Ink = Ink::new([0.50, 0.49, 0.45], Stuff::Paint).rough(0.7);
const PINE: Ink = Ink::new([0.30, 0.19, 0.095], Stuff::Wood);
const OLD: Ink = Ink::new([0.19, 0.155, 0.115], Stuff::Wood);
const ARMY: Ink = Ink::new([0.075, 0.092, 0.045], Stuff::Wood);
const TYRE: Ink = Ink::new([0.028, 0.028, 0.030], Stuff::Rubber);
const BARK: Ink = Ink::new([0.52, 0.50, 0.45], Stuff::Wood).rough(0.9);
const TWIG: Ink = Ink::new([0.055, 0.036, 0.026], Stuff::Wood).rough(0.9);
const ZINC: Ink = Ink::new([0.36, 0.38, 0.39], Stuff::Steel).rough(0.55);
const CLOTH: Ink = Ink::new([0.42, 0.10, 0.035], Stuff::Cloth);

fn at(x: f32, y: f32, z: f32) -> Transform {
    Transform::from_xyz(x, y, z)
}
fn turned(x: f32, y: f32, z: f32, yaw: f32) -> Transform {
    at(x, y, z).with_rotation(Quat::from_rotation_y(yaw))
}
fn mix(a: Ink, b: Ink, t: f32) -> Ink {
    Ink { color: std::array::from_fn(|k| a.color[k] + (b.color[k] - a.color[k]) * t), ..a }
}

// ---------- Вещи ----------

/// Части вещи. Машину рисуют `cars`, здесь её нет: см. `airfield`.
pub fn parts(l: &Litter) -> Vec<Part> {
    let mut r = Rng::new(u64::from(l.look) * 7919 + l.kind as u64 * 131 + 5);
    match l.kind {
        Junk::Car => vec![],
        Junk::Barrel => barrel(&mut r),
        Junk::Spool => spool(&mut r),
        Junk::Hedgehog => hedgehog(&mut r),
        Junk::Mast => mast(&mut r),
        Junk::Crates => crates(&mut r),
        Junk::Tires => tires(&mut r),
        Junk::Sheet => sheet(&mut r),
        Junk::Birch => birch(&mut r),
        Junk::Bags => bags(&mut r),
    }
}

/// Бочка на 200 литров: два зига, закатанные края, пробки, вмятина, ржавчина снизу.
fn drum(paint: Ink, seed: f32) -> Solid {
    const R: f32 = 0.29;
    const H: f32 = 0.44;
    let mut s = Solid::default();
    let mut line = vec![(-H + 0.02, 0.02), (-H + 0.02, R - 0.02), (-H, R - 0.005), (-H, R + 0.006), (-H + 0.03, R + 0.004), (-H + 0.04, R - 0.008)];
    for z in [-0.15, 0.15] {
        line.extend([(z - 0.05, R - 0.008), (z - 0.02, R + 0.008), (z, R + 0.012), (z + 0.02, R + 0.008), (z + 0.05, R - 0.008)]);
        if z < 0.0 {
            line.push((0.0, R - 0.010));
        }
    }
    line.extend([(H - 0.04, R - 0.008), (H - 0.03, R + 0.004), (H, R + 0.006), (H, R - 0.005), (H - 0.02, R - 0.02), (H - 0.02, 0.02)]);
    let dent = |z: f32, a: f32| {
        let d = ((z - 0.05) / 0.22).powi(2) + (((a - seed * 1.3).rem_euclid(TAU) - PI) / 0.55).powi(2);
        -0.055 * (-d).exp() + 0.006 * noise(Vec3::new(a.cos() * 3.0, a.sin() * 3.0, z * 5.0 + seed))
    };
    spin(&mut s, 24, &line, Transform::IDENTITY, dent, |_| paint);
    // Ржавчина пятнами: краска точки зависит от места.
    for (p, i) in s.at.iter().zip(s.ink.iter_mut()) {
        let n = noise(*p * 6.0 + seed) * 0.6 + noise(*p * 17.0 + seed) * 0.4 + (p.z.abs() / H).powi(6) * 0.5;
        *i = if n > 0.28 { RUST } else { mix(*i, RUST, (n * 0.8).clamp(0.0, 0.4)) };
    }
    s.add(&solid(&[Block::new([0.13, 0.10, H - 0.012], [0.075, 0.075, 0.03], DARK).tube(2), Block::new([-0.14, -0.08, H - 0.012], [0.045, 0.045, 0.03], DARK).tube(2)]));
    s
}
fn barrel(r: &mut Rng) -> Vec<Part> {
    let paint = r.pick(&[Ink::new([0.05, 0.10, 0.20], Stuff::Paint), RED, Ink::new([0.09, 0.12, 0.05], Stuff::Paint), Ink::new([0.42, 0.28, 0.03], Stuff::Paint)]);
    let other = r.pick(&[RUST, Ink::new([0.05, 0.10, 0.20], Stuff::Paint), Ink::new([0.26, 0.26, 0.24], Stuff::Paint)]);
    vec![
        Part::new(drum(paint, r.f() * 5.0), turned(0.0, 0.30, 0.0, r.f() * 0.5 - 0.25), Go::Drum(0.30)).aside(0.0, 0.0, r.f() * 0.9 - 0.45),
        Part::new(drum(other, r.f() * 5.0), turned(-0.55, 0.30, 0.85, 0.5 + r.f() * 0.4), Go::Drum(0.30)).late(0.08).aside(0.30, 0.25, -0.5),
        Part::new(drum(paint, r.f() * 5.0), turned(0.45, 0.30, -0.95, -0.7 + r.f() * 0.3), Go::Drum(0.30)).late(0.04).aside(-0.35, -0.2, 0.7),
    ]
}

/// Катушка от кабеля, стоит на ребре: щёки из досок, барабан, обрывок кабеля.
fn spool(r: &mut Rng) -> Vec<Part> {
    const R: f32 = 0.82;
    let mut s = Solid::default();
    for side in [-1.0f32, 1.0] {
        let z = side * 0.42;
        // Щека: доски через щели, обод из полосы, каждая доска обрезана по кругу.
        for k in 0..9 {
            let x = (k as f32 - 4.0) * 0.18;
            let ink = OLD.dim(0.85 + 0.3 * r.f());
            // Концы доски опилены по дуге.
            let arc: Vec<Vec2> = (0..=4).map(|i| x - 0.085 + 0.17 * i as f32 / 4.0).map(|x| Vec2::new(x, (R * R - x * x).max(0.0).sqrt() - 0.012)).collect();
            let edge: Vec<Vec2> = arc.iter().copied().chain(arc.iter().rev().map(|p| Vec2::new(p.x, -p.y))).collect();
            let face = |d: f32| edge.iter().map(|p| p.extend(z + d)).collect::<Vec<Vec3>>();
            let (a, b) = (face(-0.0225), face(0.0225));
            lid(&mut s, &a, Vec3::NEG_Z, ink);
            lid(&mut s, &b, Vec3::Z, ink);
            skin(&mut s, &[a, b], true, 1.0, |_, _, _| ink.dim(0.8), |_, _| Cell::Skin);
        }
        for y in [-0.36, 0.36] {
            s.add(&solid(&[Block::new([0.0, y, z + side * 0.04], [1.25, 0.15, 0.035], OLD.dim(0.8))]));
        }
        let hoop: Vec<Vec<Vec3>> = [-0.03f32, 0.03].iter().map(|d| (0..28).map(|k| { let a = k as f32 / 28.0 * TAU; Vec3::new(a.cos() * R, a.sin() * R, z + d) }).collect()).collect();
        skin(&mut s, &hoop, true, -1.0, |_, _, _| RUST, |_, _| Cell::Skin);
        let inner: Vec<Vec<Vec3>> = [-0.03f32, 0.03].iter().map(|d| (0..28).map(|k| { let a = k as f32 / 28.0 * TAU; Vec3::new(a.cos() * (R - 0.015), a.sin() * (R - 0.015), z + d) }).collect()).collect();
        skin(&mut s, &inner, true, 1.0, |_, _, _| RUST, |_, _| Cell::Skin);
        let mut v = vec![Block::new([0.0, 0.0, z + side * 0.055], [0.26, 0.26, 0.02], RUST).tube(2), Block::new([0.0, 0.0, z + side * 0.062], [0.12, 0.12, 0.02], DARK).tube(2)];
        for k in 0..6 {
            let a = k as f32 / 6.0 * TAU + 0.3;
            v.push(Block::new([a.cos() * 0.42, a.sin() * 0.42, z + side * 0.06], [0.05, 0.05, 0.03], RUST).tube(2));
        }
        s.add(&solid(&v));
    }
    // Барабан из планок и несколько витков кабеля.
    spin(&mut s, 18, &[(-0.40, 0.36), (0.40, 0.36)], Transform::IDENTITY, |_, _| 0.0, |_| OLD.dim(0.7));
    let turns: Vec<(f32, f32)> = (0..=20).map(|i| (-0.36 + i as f32 * 0.021, 0.39 + if i % 2 == 0 { 0.0 } else { 0.042 })).collect();
    spin(&mut s, 18, &turns, Transform::IDENTITY, |_, _| 0.0, |_| TYRE);
    vec![Part::new(s, turned(0.0, R, 0.0, 0.12 * (r.f() - 0.5)), Go::Roll(R)).aside(0.0, 0.0, 0.35 * (r.f() - 0.5))]
}

/// Ёж: три куска рельса накрест, косынки и сварка.
fn hedgehog(r: &mut Rng) -> Vec<Part> {
    let mut v = vec![];
    let c = Vec3::Y * 0.62;
    let d = 0.577;
    for (n, dir) in [Vec3::new(d, d, d), Vec3::new(-d, d, d), Vec3::new(0.1, d, -0.81)].into_iter().enumerate() {
        let dir = dir.normalize();
        let (a, b) = (c - dir * 1.02, c + dir * (0.95 + 0.1 * r.f()));
        // Сечение двутавра: подошва, шейка, головка.
        let up = dir.cross(Vec3::Y).normalize().cross(dir);
        for (off, wide, thick) in [(-0.075, 0.14, 0.022), (0.0, 0.022, 0.15), (0.075, 0.085, 0.035)] {
            let turn = Quat::from_mat3(&Mat3::from_cols(up.cross(dir), up, dir));
            let m = (a + b) * 0.5 + up * off + dir * 0.0;
            v.push(Block::new(m.to_array(), [wide, thick, (b - a).length()], RAIL.dim(0.9 + 0.12 * n as f32)).turn(turn));
        }
    }
    for k in 0..3 {
        let a = k as f32 / 3.0 * TAU + 0.4;
        v.push(Block::new((c + Vec3::new(a.cos() * 0.13, 0.05, a.sin() * 0.13)).to_array(), [0.24, 0.24, 0.022], RUST).turn(Quat::from_rotation_y(-a) * Quat::from_rotation_x(0.6)));
    }
    // Обрывок колючки.
    for k in 0..9 {
        let p = |k: i32| { let a = k as f32 * 0.9; c + Vec3::new(a.cos() * (0.34 + 0.03 * k as f32), 0.18 - k as f32 * 0.045, a.sin() * (0.36 + 0.02 * k as f32)) };
        v.push(rod(p(k), p(k + 1), 0.009, STEEL.dim(0.6)));
        v.push(rod(p(k) - Vec3::Y * 0.03, p(k) + Vec3::new(0.02, 0.03, 0.01), 0.006, STEEL.dim(0.6)));
    }
    let s = solid(&v);
    let low = s.at.iter().fold(f32::MAX, |m, p| m.min(p.y));
    vec![Part::new(s, turned(0.0, -low, 0.0, r.f() * TAU), Go::Drag { lift: 0.16, half: 0.8 }).aside(0.0, 0.0, 0.5 * (r.f() - 0.5))]
}

/// Решётчатая мачта: четыре пояса, раскосы, красно-белая, наверху обруч с порванным конусом.
fn mast(r: &mut Rng) -> Vec<Part> {
    let (from, to, w) = (-3.3f32, 2.5f32, 0.15f32);
    let mut v = vec![];
    let n = 12;
    let x = |i: i32| from + (to - from) * i as f32 / n as f32;
    // Мачта погнута: ветер уронил её на середину.
    let bend = |x: f32| Vec3::new(x, 0.22 + 0.10 * (1.0 - ((x + 0.4) / 3.0).powi(2)).max(-0.6), 0.09 * (x * 0.8).sin());
    let paint = |i: i32| if i / 3 % 2 == 0 { RED } else { WHITE };
    let corner = [(w, w), (w, -w), (-w, -w), (-w, w)];
    for i in 0..n {
        let (a, b) = (bend(x(i)), bend(x(i + 1)));
        for (k, (y, z)) in corner.iter().enumerate() {
            let o = Vec3::new(0.0, *y, *z);
            v.push(rod(a + o, b + o, 0.036, paint(i)));
            // Раскосы по четырём граням, через один в другую сторону.
            let (y2, z2) = corner[(k + 1) % 4];
            let q = Vec3::new(0.0, y2, z2);
            let (p1, p2) = if (i + k as i32) % 2 == 0 { (a + o, b + q) } else { (a + q, b + o) };
            v.push(rod(p1, p2, 0.017, paint(i).dim(0.85)));
            v.push(rod(a + o, a + q, 0.017, paint(i).dim(0.85)));
        }
    }
    // Вырванное основание с болтами.
    let foot = bend(from);
    v.push(Block::new(foot.to_array(), [0.03, 0.52, 0.52], RUST));
    for (y, z) in corner {
        v.push(rod(foot + Vec3::new(-0.10, y * 1.4, z * 1.4), foot + Vec3::new(0.05, y * 1.4, z * 1.4), 0.03, RUST));
    }
    // Штырь и обруч ветроуказателя.
    let top = bend(to);
    let tip = top + Vec3::new(0.62, 0.04, 0.0);
    v.push(rod(top, tip, 0.045, STEEL));
    let hoop: Vec<Vec3> = (0..14).map(|k| { let a = k as f32 / 14.0 * TAU; tip + Vec3::new(0.0, a.cos() * 0.24 + 0.02, a.sin() * 0.24 + 0.05) }).collect();
    for k in 0..14 {
        v.push(rod(hoop[k], hoop[(k + 1) % 14], 0.018, STEEL));
    }
    // Заградительный огонь.
    v.push(Block::new((top + Vec3::new(0.05, w + 0.09, 0.0)).to_array(), [0.09, 0.13, 0.09], RED).tube(1));
    let mut s = solid(&v);
    // Конус: полосатая ткань, осела на землю, конец рваный.
    let rows: Vec<Vec<Vec3>> = (0..=9)
        .map(|i| {
            let t = i as f32 / 9.0;
            let wide = 0.24 - 0.10 * t;
            let flat = (t * 2.2).min(1.0) * 0.72;
            let c = tip + Vec3::new(1.35 * t * 0.75, -(tip.y - 0.10) * (t * 1.7).min(1.0), 0.25 * t + 0.20 * (t * 5.0).sin() * t);
            (0..14)
                .map(|k| {
                    let a = k as f32 / 14.0 * TAU;
                    let fold = 1.0 + 0.16 * noise(Vec3::new(a * 2.0, t * 6.0, 3.0));
                    let ragged = if i == 9 { 0.18 * noise(Vec3::new(a * 4.0, 1.0, 8.0)) } else { 0.0 };
                    let p = c + Vec3::new(ragged, a.cos() * wide * (1.0 - flat) * fold, a.sin() * wide * (1.0 + flat * 0.4) * fold);
                    Vec3::new(p.x, p.y.max(0.015 + 0.01 * (k % 2) as f32), p.z)
                })
                .collect()
        })
        .collect();
    let stripe = |i: usize| if (i / 2).is_multiple_of(2) { CLOTH } else { Ink { color: [0.48, 0.46, 0.42], ..CLOTH } };
    skin(&mut s, &rows, true, -1.0, |i, _, _| stripe(i), |_, _| Cell::Skin);
    skin(&mut s, &rows, true, 1.0, |i, _, _| stripe(i).dim(0.6), |_, _| Cell::Skin);
    vec![Part::new(s, turned(0.0, 0.0, 0.0, 0.10 * (r.f() - 0.5)), Go::Drag { lift: 0.55, half: 3.2 }).aside(0.0, 0.0, 0.16 * (r.f() - 0.5))]
}

/// Ящик из досок: рамы по краям, планки со щелями, верёвочные ручки.
fn crate_box(size: Vec3, wood: Ink, open: bool, r: &mut Rng) -> Solid {
    let h = size * 0.5;
    let mut v = vec![Block::new([0.0; 3], [size.x - 0.06, size.y - 0.06, size.z - 0.06], DARK)];
    let n = (size.y / 0.14).round().max(2.0) as i32;
    let tall = size.y / n as f32;
    for side in [-1.0f32, 1.0] {
        for k in 0..n {
            let y = -h.y + tall * (k as f32 + 0.5);
            let ink = wood.dim(0.8 + 0.4 * r.f());
            v.push(Block::new([0.0, y, side * (h.z - 0.012)], [size.x, tall - 0.012, 0.024], ink));
            v.push(Block::new([side * (h.x - 0.012), y, 0.0], [0.024, tall - 0.012, size.z - 0.05], wood.dim(0.8 + 0.4 * r.f())));
        }
        for e in [-1.0f32, 1.0] {
            v.push(Block::new([e * (h.x - 0.05), 0.0, side * (h.z + 0.012)], [0.09, size.y, 0.026], wood.dim(0.9)));
            // Шляпки гвоздей.
            for y in [-0.3, 0.3] {
                v.push(Block::new([e * (h.x - 0.05), y * size.y, side * (h.z + 0.027)], [0.014, 0.014, 0.006], RUST).tube(2));
            }
        }
        // Ручка.
        let p = |t: f32| Vec3::new(side * (h.x + 0.02 + 0.045 * (t * PI).sin()), 0.06 - 0.07 * (t * PI).sin(), -0.13 + 0.26 * t);
        for k in 0..5 {
            v.push(rod(p(k as f32 / 5.0), p((k + 1) as f32 / 5.0), 0.02, Ink::new([0.28, 0.22, 0.13], Stuff::Cloth)));
        }
    }
    let m = (size.z / 0.15).round().max(2.0) as i32;
    let wide = size.z / m as f32;
    let top: Vec<Block> = (0..m).map(|k| Block::new([0.0, h.y - 0.006, -h.z + wide * (k as f32 + 0.5)], [size.x + 0.02, 0.026, wide - 0.012], wood.dim(0.85 + 0.35 * r.f()))).chain([-1.0, 1.0].map(|e| Block::new([e * (h.x - 0.10), h.y + 0.018, 0.0], [0.09, 0.024, size.z], wood.dim(0.8)))).collect();
    let mut s = solid(&v);
    // Крышку сорвали: лежит наискось.
    let t = if open { Transform::from_xyz(0.10, 0.03, 0.12).with_rotation(Quat::from_rotation_y(0.35) * Quat::from_rotation_x(0.05)) } else { Transform::IDENTITY };
    s.add(&solid(&top).moved(t));
    s
}
fn crates(r: &mut Rng) -> Vec<Part> {
    let (big, small) = (Vec3::new(1.05, 0.56, 0.72), Vec3::new(0.82, 0.38, 0.46));
    vec![
        Part::new(crate_box(big, ARMY, false, r), turned(-0.10, big.y / 2.0, -0.46, 0.10), Go::Push).aside(0.0, -0.05, 0.2),
        Part::new(crate_box(big, PINE, true, r), turned(0.12, big.y / 2.0, 0.42, -0.14), Go::Push).late(0.10).aside(-0.25, 0.12, -0.4),
        // Верхние соскальзывают по дороге.
        Part::new(crate_box(small, PINE, false, r), turned(-0.05, big.y + small.y / 2.0 + 0.03, -0.40, 0.5), Go::Toss { high: 0.28, spins: 0.25 }).late(0.18).aside(0.35, -0.25, 1.1),
        Part::new(crate_box(small, ARMY, true, r), turned(0.80, small.y / 2.0, -0.35, 1.3), Go::Push).aside(0.35, -0.55, 0.5),
        Part::new(crate_box(small, ARMY, false, r), at(-0.62, small.z / 2.0, 1.12).with_rotation(Quat::from_rotation_y(0.7) * Quat::from_rotation_x(FRAC_PI_2)), Go::Toss { high: 0.20, spins: 0.25 }).late(0.06).aside(0.1, 0.35, -0.9),
    ]
}

fn tyre(rim: bool) -> Solid {
    const R: f32 = 0.33;
    let w = 0.10;
    let mut s = Solid::default();
    let line = [(-w * 0.7, R * 0.58), (-w * 1.0, R * 0.74), (-w * 1.02, R * 0.88), (-w * 0.80, R * 0.98), (-w * 0.45, R), (-w * 0.40, R * 0.965), (-w * 0.12, R * 0.965), (-w * 0.08, R), (w * 0.08, R), (w * 0.12, R * 0.965), (w * 0.40, R * 0.965), (w * 0.45, R), (w * 0.80, R * 0.98), (w * 1.02, R * 0.88), (w * 1.0, R * 0.74), (w * 0.7, R * 0.58), (w * 0.55, R * 0.66), (0.0, R * 0.86), (-w * 0.55, R * 0.66), (-w * 0.7, R * 0.58)];
    // Протектор: шашки по кругу.
    spin(&mut s, 26, &line, Transform::IDENTITY, |z, a| if z.abs() > w * 0.38 && z.abs() < w * 0.9 && (a * 13.0 + z * 20.0).sin() > 0.5 { -0.007 } else { 0.0 }, |i| if (5..=10).contains(&i) { TYRE.dim(0.7) } else { TYRE });
    if rim {
        spin(&mut s, 18, &[(-w * 0.7, R * 0.60), (-w * 0.55, R * 0.56), (-w * 0.1, R * 0.50), (-w * 0.1, R * 0.15), (0.0, 0.01)], Transform::IDENTITY, |_, _| 0.0, |_| RUST);
        spin(&mut s, 18, &[(0.0, 0.01), (w * 0.1, R * 0.15), (w * 0.1, R * 0.50), (w * 0.55, R * 0.56), (w * 0.7, R * 0.60)], Transform::IDENTITY, |_, _| 0.0, |_| RUST.dim(0.7));
    }
    s
}
/// Три покрышки: две лежат стопкой, третья прислонена. Все катятся на ребре и ложатся.
fn tires(r: &mut Rng) -> Vec<Part> {
    let flat = |y: f32, x: f32, z: f32| at(x, y, z).with_rotation(Quat::from_rotation_x(FRAC_PI_2));
    vec![
        Part::new(tyre(false), flat(0.10, -0.05, -0.06), Go::Roll(0.33)).late(0.20).aside(-0.35, -0.55, 0.9),
        Part::new(tyre(true), flat(0.30, 0.02, 0.0), Go::Roll(0.33)).late(0.13).aside(0.25, 0.25, -0.5),
        Part::new(tyre(false), flat(0.50, -0.03, -0.03), Go::Roll(0.33)).late(0.06).aside(-0.1, 0.95, -0.7),
        Part::new(tyre(false), at(0.10, 0.31, 0.45).with_rotation(Quat::from_rotation_y(0.1 + 0.2 * r.f()) * Quat::from_rotation_x(-0.32)), Go::Roll(0.33)).aside(0.55, 0.75, 0.3),
        Part::new(tyre(true), flat(0.10, -0.75, 0.55), Go::Roll(0.33)).late(0.10).aside(0.60, -0.95, 0.6),
    ]
}

/// Лист профнастила: волна, рваный загнутый угол, дыры от болтов, ржавые потёки.
fn tin(r: &mut Rng, long: f32, wide: f32, curled: f32) -> Solid {
    let (n, m) = (14usize, 56usize);
    let seed = r.f() * 9.0;
    let rows: Vec<Vec<Vec3>> = (0..=n)
        .map(|i| {
            let u = i as f32 / n as f32;
            (0..=m)
                .map(|k| {
                    let v = k as f32 / m as f32;
                    let (x, z) = ((u - 0.5) * long, (v - 0.5) * wide);
                    // Трапеция: полка, скос, полка, скос.
                    let f = (v * 14.0).fract();
                    let wave = if f < 0.32 { 0.0 } else if f < 0.5 { (f - 0.32) / 0.18 } else if f < 0.82 { 1.0 } else { (1.0 - f) / 0.18 } * 0.034;
                    // Угол задран, середина вспучена, край помят.
                    let curl = ((u - 0.62) * 1.9 + (v - 0.55) * 1.1).max(0.0) * curled;
                    let bulge = 0.07 * (u * PI).sin() * (v * PI).sin() + 0.03 * noise(Vec3::new(u * 3.0, v * 3.0, seed));
                    Vec3::new(x - curl * curl * 0.35, 0.012 + wave + bulge.max(0.0) + curl * curl * 0.75, z - curl * curl * 0.12)
                })
                .collect()
        })
        .collect();
    let ink = |i: usize, k: usize, p: Vec3| {
        let f = noise(Vec3::new(p.x * 1.6, p.z * 1.6, seed)) * 0.55 + noise(Vec3::new(p.x * 1.2, p.z * 11.0, seed + 4.0)) * 0.45;
        let edge = if i < 1 || i + 1 > n || !(2..=54).contains(&k) { 0.35 } else { 0.0 };
        if f + edge > 0.30 { RUST } else { mix(ZINC, RUST, ((f + 0.2) * 0.5).clamp(0.0, 0.35)) }
    };
    let mut s = Solid::default();
    let hole = |i: usize, k: usize| if i == 0 && k % 8 == 1 { Cell::Hole } else { Cell::Skin };
    skin(&mut s, &rows, false, -1.0, ink, hole);
    let under: Vec<Vec<Vec3>> = rows.iter().map(|r| r.iter().map(|p| *p - Vec3::Y * 0.006).collect()).collect();
    skin(&mut s, &under, false, 1.0, |i, k, p| ink(i, k, p).dim(0.55), hole);
    s
}
/// Два листа внахлёст и загнутый обрывок.
fn sheet(r: &mut Rng) -> Vec<Part> {
    vec![
        Part::new(tin(r, 2.75, 1.75, 1.0), turned(0.0, 0.05, 0.0, 0.22 * (r.f() - 0.5)), Go::Drag { lift: 0.42, half: 1.35 }).aside(0.0, 0.0, 0.5 * (r.f() - 0.5)),
        Part::new(tin(r, 2.2, 1.3, 0.35), turned(-0.35, 0.0, 0.62, 0.55 + 0.2 * r.f()), Go::Drag { lift: 0.22, half: 1.1 }).late(0.05).aside(0.2, 0.15, -0.35),
        Part::new(tin(r, 1.0, 0.8, 1.5), turned(0.75, 0.0, -1.05, 2.2), Go::Push).late(0.02).aside(0.1, -0.2, 0.8),
    ]
}

/// Лист: две стороны, согнут по жилке.
fn leaf(s: &mut Solid, at: Vec3, dir: Vec3, up: Vec3, size: f32, ink: Ink) {
    let side = dir.cross(up).normalize_or(Vec3::X) * size * 0.36;
    let (tip, mid) = (at + dir * size, at + dir * size * 0.42);
    for (n, k) in [(up, 1.0), (-up, 0.7)] {
        let n = n.normalize_or(Vec3::Y);
        let v = [at, mid + side + up * size * 0.10, tip, mid - side + up * size * 0.10].map(|p| s.push(p, n, ink.dim(k)));
        s.quad(v);
    }
}
/// Сломанная берёза: белый ствол с чёрными чечевичками, щепа на изломе, ветки с увядшей листвой.
fn birch(r: &mut Rng) -> Vec<Part> {
    let mut s = Solid::default();
    let trunk = |t: f32| Vec3::new(-2.35 + 4.5 * t, 0.15 + 0.10 * (t * 5.0).sin() * t, 0.16 * (t * 3.1).sin());
    let thick = |t: f32| 0.125 * (1.0 - t * 0.78);
    let n = 22;
    let tube = |s: &mut Solid, path: &dyn Fn(f32) -> Vec3, thick: &dyn Fn(f32) -> f32, n: usize, m: usize, ink: &dyn Fn(Vec3, f32, f32) -> Ink| {
        let rows: Vec<Vec<Vec3>> = (0..=n)
            .map(|i| {
                let t = i as f32 / n as f32;
                let d = (path((t + 0.02).min(1.0)) - path((t - 0.02).max(0.0))).normalize_or(Vec3::X);
                let a = d.any_orthonormal_vector();
                let b = d.cross(a);
                (0..m).map(|k| { let q = k as f32 / m as f32 * TAU; path(t) + (a * q.cos() + b * q.sin()) * thick(t) }).collect()
            })
            .collect();
        let m = m as f32;
        skin(s, &rows, true, 1.0, |i, k, p| ink(p, i as f32 / n as f32, k as f32 / m), |_, _| Cell::Skin);
        rows
    };
    let bark = |p: Vec3, t: f32, a: f32| {
        // Поперечные чёрточки и тёмный комель.
        let mark = noise(Vec3::new(p.x * 22.0, a * 7.0, 3.0));
        let old = noise(Vec3::new(p.x * 3.0, a * 5.0, 7.0)) - t * 0.9 + 0.12;
        if mark > 0.48 || old > 0.36 { TWIG.dim(0.6) } else { BARK.dim(0.85 + 0.3 * mark.abs()) }
    };
    let rows = tube(&mut s, &trunk, &thick, n * 3, 12, &bark);
    lid(&mut s, &rows[0].clone(), Vec3::NEG_X, PINE.dim(1.3));
    // Щепа на изломе.
    let mut v = vec![];
    for _ in 0..11 {
        let a = r.f() * TAU;
        let d = Vec3::new(0.0, a.cos(), a.sin()) * 0.10 * r.f();
        v.push(bar(trunk(0.0) + d + Vec3::X * 0.05, trunk(0.0) + d * 1.3 - Vec3::X * (0.12 + 0.24 * r.f()), 0.035, 0.014, PINE.dim(1.1 + 0.4 * r.f())));
    }
    s.add(&solid(&v));
    // Ветки: из второй половины ствола, лежащие снизу примяты к земле.
    for k in 0..19 {
        let t = 0.28 + 0.70 * k as f32 / 18.0;
        let a = k as f32 * 2.4 + r.f();
        let long = (1.25 - t * 0.55) * (0.75 + 0.5 * r.f());
        let from = trunk(t);
        let out = Vec3::new(0.75, a.cos().max(-0.25) * 0.8 + 0.12, a.sin()).normalize();
        let path = |q: f32| {
            let p = from + out * long * q - Vec3::Y * long * 0.38 * q * q;
            Vec3::new(p.x, p.y.max(0.03), p.z)
        };
        tube(&mut s, &path, &|q: f32| 0.026 * (1.0 - q * 0.8) * (1.1 - t * 0.4), 5, 5, &|_, _, _| TWIG);
        for j in 0..5 {
            let q = 0.35 + j as f32 * 0.15;
            let p = path(q);
            let b = r.f() * TAU;
            let d = (out * 0.6 + Vec3::new(b.cos() * 0.7, 0.15 - 0.6 * r.f(), b.sin() * 0.7)).normalize();
            let end = p + d * (0.22 + 0.24 * r.f());
            let end = Vec3::new(end.x, end.y.max(0.02), end.z);
            tube(&mut s, &|w: f32| p.lerp(end, w), &|w: f32| 0.007 * (1.2 - w), 1, 3, &|_, _, _| TWIG);
            for i in 0..11 {
                let w = p.lerp(end, 0.05 + 0.10 * i as f32);
                let c = r.f() * TAU;
                let d = (d + Vec3::new(c.cos(), -0.35, c.sin()) * 0.9).normalize();
                let w = Vec3::new(w.x, w.y.max(0.03), w.z);
                // Желтеет неровно.
                let ink = mix(Ink::new([0.070, 0.105, 0.020], Stuff::Paint).rough(0.8), Ink::new([0.30, 0.20, 0.030], Stuff::Paint), r.f().powi(2));
                leaf(&mut s, w, d, Vec3::new(0.3 * c.sin(), 1.0, 0.3 * c.cos()), 0.10 + 0.05 * r.f(), ink);
            }
        }
    }
    vec![Part::new(s, turned(0.0, 0.0, 0.0, 0.12 * (r.f() - 0.5)), Go::Drag { lift: 0.40, half: 2.3 }).aside(0.0, 0.0, 0.24 * (r.f() - 0.5))]
}

/// Чемодан: скруглённый короб, рант, уголки, ремни, ручка. open — раскрыт, вещи наружу.
fn suitcase(size: Vec3, skin_ink: Ink, trim: Ink, open: bool, r: &mut Rng) -> Solid {
    let h = size * 0.5;
    let half = |l: &mut Lumps, y: f32, tall: f32| {
        l.slab([0.0, y, 0.0], [h.x, tall, h.z], 0.045, 0.0, skin_ink);
        for (x, z) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
            l.dye([x * h.x, y, z * h.z], [0.075, tall * 1.5, 0.075], trim);
        }
        for x in [-0.45, 0.45] {
            l.dye_slab([x * h.x, y, 0.0], [0.022, tall * 1.5, h.z * 1.5], trim);
        }
    };
    let mut s = Solid::default();
    let metal = STEEL.dim(0.8);
    if !open {
        let mut l = Lumps::new(1.0);
        half(&mut l, 0.0, h.y);
        s.add(&l.mesh(0.034));
        let mut v = vec![];
        for (y, z) in [(0.0, h.z + 0.002), (0.0, -h.z - 0.002)] {
            v.push(Block::new([0.0, y, z], [size.x * 0.94, 0.016, 0.012], trim.dim(0.7)));
        }
        for x in [-0.45, 0.45] {
            v.push(Block::new([x * h.x, 0.01, h.z + 0.008], [0.045, 0.05, 0.014], metal));
        }
        let p = |t: f32| Vec3::new(-0.09 + 0.18 * t, 0.0, h.z + 0.012 + 0.045 * (t * PI).sin().max(0.0).sqrt());
        v.extend((0..5).map(|k| rod(p(k as f32 / 5.0), p((k + 1) as f32 / 5.0), 0.022, trim)));
        s.add(&solid(&v));
        return s;
    }
    // Раскрыт: две половины, внутри клетчатая подкладка, одежда комком.
    for (side, tilt) in [(1.0f32, 0.0f32), (-1.0, 0.12)] {
        let mut l = Lumps::new(2.0);
        half(&mut l, 0.0, h.y * 0.5);
        l.chop([0.0, h.y * 0.5, 0.0], [h.x - 0.03, h.y * 0.72, h.z - 0.03], Ink::new([0.30, 0.23, 0.15], Stuff::Cloth));
        s.add(&l.mesh(0.034).moved(Transform::from_xyz(0.0, -h.y * 0.5, side * h.z * 1.02).with_rotation(Quat::from_rotation_x(tilt))));
    }
    let mut l = Lumps::new(5.0);
    l.fold = 0.012;
    let inks = [[0.42, 0.40, 0.36], [0.05, 0.09, 0.20], [0.33, 0.05, 0.05], [0.24, 0.27, 0.16]].map(|c| Ink::new(c, Stuff::Cloth));
    for (k, ink) in inks.into_iter().enumerate() {
        let a = k as f32 * 1.7 + r.f();
        l.ball([a.cos() * h.x * 0.45, -h.y * 0.45 + 0.03 * k as f32, a.sin() * h.z * 0.55 + if k == 2 { -h.z } else { h.z * 0.5 }], [0.20, 0.07, 0.15], 0.02, ink).tip(0.2, a, 0.1);
    }
    // Рукав свисает наружу.
    l.rod([h.x * 0.4, 0.0, h.z * 1.2], [h.x * 0.9, -h.y * 0.85, h.z * 2.25], 0.05, 0.04, 0.03, inks[1]);
    s.add(&l.mesh(0.03));
    s
}
fn bags(r: &mut Rng) -> Vec<Part> {
    let brown = Ink::new([0.14, 0.068, 0.030], Stuff::Rubber).rough(0.55);
    let dark = Ink::new([0.045, 0.028, 0.018], Stuff::Rubber).rough(0.5);
    let blue = Ink::new([0.04, 0.075, 0.11], Stuff::Rubber).rough(0.6);
    let tan = Ink::new([0.27, 0.18, 0.09], Stuff::Rubber).rough(0.6);
    let (a, b, c) = (Vec3::new(0.66, 0.21, 0.44), Vec3::new(0.54, 0.18, 0.37), Vec3::new(0.46, 0.17, 0.32));
    let edge = |x: f32, z: f32, h: f32, yaw: f32| at(x, h, z).with_rotation(Quat::from_rotation_y(yaw) * Quat::from_rotation_x(-FRAC_PI_2));
    vec![
        Part::new(suitcase(a, brown, dark, false, r), turned(-0.08, a.y / 2.0, -0.12, 0.3), Go::Toss { high: 0.45, spins: 1.0 }).late(0.12).aside(0.2, -0.30, 0.9),
        Part::new(suitcase(b, blue, tan, true, r), turned(0.12, b.y / 2.0, 0.62, -0.5), Go::Push).late(0.05).aside(-0.35, 0.30, -0.6),
        Part::new(suitcase(c, tan, brown, false, r), at(-0.02, a.y + c.y / 2.0, -0.10).with_rotation(Quat::from_rotation_y(-0.35)), Go::Toss { high: 0.95, spins: 2.0 }).aside(0.6, 0.20, -1.4),
        // Стоит на ребре, как поставили.
        Part::new(suitcase(b, dark, brown, false, r), edge(0.55, -0.70, b.z / 2.0, 0.8), Go::Toss { high: 0.60, spins: 1.0 }).late(0.08).aside(0.1, -0.75, 0.5),
        Part::new(suitcase(a, tan, dark, false, r), turned(-0.70, a.y / 2.0, 0.55, 1.2), Go::Toss { high: 0.35, spins: 1.0 }).late(0.16).aside(-0.4, 0.55, -0.7),
    ]
}

/// Сор вокруг вещи: бумага, листья, щепки, крошка бетона. Самолёту он не мешает и остаётся лежать.
pub fn trash(r: &mut Rng, wide: f32, long: f32) -> Solid {
    let mut s = Solid::default();
    let mut v = vec![];
    for _ in 0..16 {
        let p = Vec3::new((r.f() - 0.5) * wide, 0.008, (r.f() - 0.5) * long);
        let q = Quat::from_rotation_y(r.f() * TAU);
        match r.range(0, 5) {
            0 | 1 => {
                // Лист бумаги, угол загнут ветром.
                let ink = Ink::new([0.46, 0.44, 0.38], Stuff::Paint).rough(0.95).dim(0.75 + 0.25 * r.f());
                let rows: Vec<Vec<Vec3>> = (0..=3).map(|i| (0..=2).map(|k| { let (u, w) = (i as f32 / 3.0, k as f32 / 2.0); p + q * Vec3::new((u - 0.5) * 0.30, 0.10 * (u + w * 0.6 - 0.9).max(0.0).powi(2) + 0.004 * k as f32, (w - 0.5) * 0.21) }).collect()).collect();
                skin(&mut s, &rows, false, -1.0, |_, _, _| ink, |_, _| Cell::Skin);
                skin(&mut s, &rows, false, 1.0, |_, _, _| ink.dim(0.7), |_, _| Cell::Skin);
            }
            2 => {
                for k in 0..6 {
                    let a = k as f32 * 1.9 + r.f();
                    leaf(&mut s, p + Vec3::new(a.cos(), 0.1, a.sin()) * 0.05 * k as f32, Vec3::new(a.sin(), 0.12, a.cos()), Vec3::Y, 0.09, mix(TWIG, Ink::new([0.30, 0.19, 0.03], Stuff::Paint), r.f()));
                }
            }
            3 => v.push(bar(p + q * Vec3::X * 0.22, p - q * Vec3::X * 0.24 + Vec3::Y * 0.01, 0.045, 0.02, OLD.dim(0.8 + 0.5 * r.f()))),
            _ => {
                for k in 0..4 {
                    let a = k as f32 * 2.1 + r.f();
                    let d = 0.03 + 0.05 * r.f();
                    v.push(Block::new((p + Vec3::new(a.cos(), 0.0, a.sin()) * 0.13 * r.f() + Vec3::Y * d * 0.3).to_array(), [d * 1.4, d, d * 1.1], Ink::new([0.26, 0.255, 0.24], Stuff::Paint).rough(0.95)).turn(Quat::from_euler(EulerRot::XYZ, a, r.f() * 3.0, 0.4)));
                }
            }
        }
    }
    s.add(&solid(&v));
    s
}

// ---------- Движение ----------

/// Где часть, когда вещь прошла x метров из way, а сейчас едет со скоростью v м/с. heave — время, которое её тянут: рывки идут по нему.
pub fn pose(p: &Part, x: f32, way: f32, v: f32, heave: f32) -> Transform {
    let way = way.max(0.01);
    // Своя доля пути: опоздавшие догоняют к концу.
    let u = ((x / way - p.late) / (1.0 - p.late)).clamp(0.0, 1.0);
    let ease = u * u * (3.0 - 2.0 * u);
    let end = way + p.aside.x;
    let mut t = p.rest;
    t.translation.x += u * end;
    t.translation.z += ease * p.aside.z;
    let moving = (v / 1.2).min(1.0) * if u < 1.0 { 1.0 } else { 0.0 };
    match p.go {
        Go::Roll(r) | Go::Drum(r) => {
            // Лежавшее сперва встаёт на ребро, к концу валится на бок.
            let upright = Quat::from_rotation_y(p.rest.rotation.to_euler(EulerRot::YXZ).0 * 0.3);
            let laid = matches!(p.go, Go::Roll(_)) && (p.rest.rotation.mul_vec3(Vec3::Z).y.abs() > 0.5 || p.late > 0.0);
            let up = (u / 0.10).min(1.0);
            let fall = if laid || p.aside.x > 0.5 { ((u - 0.90) / 0.10).clamp(0.0, 1.0).powi(2) } else { 0.0 };
            let stand = p.rest.rotation.slerp(upright, up);
            // Покачивание перед тем, как тронется, и виляние на ходу.
            let rock = if u < 0.10 { (heave * 9.0).sin() * 0.10 * moving } else { 0.0 };
            let turn = Quat::from_rotation_z(-u * end / r + rock);
            let wobble = Quat::from_rotation_x((u * end * 1.3).sin() * 0.07 * (1.0 - fall) * up);
            let lie = Quat::from_rotation_x(FRAC_PI_2 * fall * p.twist.signum());
            t.rotation = Quat::from_rotation_y(p.twist * ease) * lie * wobble * stand * if up >= 1.0 { turn } else { Quat::IDENTITY.slerp(turn, up) };
            let flat = 0.10;
            t.translation.y = if u <= 0.0 { p.rest.translation.y } else { (p.rest.translation.y + (r - p.rest.translation.y) * up) * (1.0 - fall) + flat * fall };
            if !laid && fall == 0.0 {
                t.translation.y = r;
            }
        }
        Go::Drag { lift, half } => {
            // Дальний конец приподнят, пока тянут; рывки идут от шагов.
            let pull = moving * (0.86 + 0.14 * (heave * 7.5).sin());
            let tilt = (lift * pull / (2.0 * half)).asin();
            t.rotation = Quat::from_rotation_y(p.twist * ease + 0.025 * (heave * 3.1).sin() * moving) * Quat::from_rotation_z(tilt) * p.rest.rotation;
            t.translation.y += tilt.sin() * half;
            t.translation.x += 0.05 * (heave * 7.5).sin() * moving;
        }
        Go::Push => {
            let jerk = (heave * 8.0).sin() * moving;
            t.rotation = Quat::from_rotation_y(p.twist * ease) * Quat::from_rotation_z(-0.022 * jerk.max(0.0)) * p.rest.rotation;
            t.translation.x += 0.03 * jerk;
        }
        Go::Toss { high, spins } => {
            // Две дуги: полёт и отскок. Высота сходит с места, где лежала, до земли.
            let low = p.rest.translation.y.min(ground(&p.solid));
            let (hop, base) = if u < 0.72 { let q = u / 0.72; (4.0 * high * q * (1.0 - q), p.rest.translation.y + (low - p.rest.translation.y) * q) } else { let q = (u - 0.72) / 0.28; (4.0 * high * 0.16 * q * (1.0 - q), low) };
            let q = (u / 0.80).min(1.0);
            t.translation.y = base + hop;
            t.rotation = Quat::from_rotation_y(p.twist * ease) * Quat::from_rotation_z(-spins * TAU * q) * p.rest.rotation;
            // Перевернулась на другой бок: угол в землю не уходит.
            t.translation.y = t.translation.y.max(deep(&p.solid, t.rotation) - 0.04);
        }
    }
    t
}
/// На сколько ниже середины уходит повёрнутая часть, по углам её габаритов.
fn deep(s: &Solid, turn: Quat) -> f32 {
    let (lo, hi) = s.at.iter().fold((Vec3::ZERO, Vec3::ZERO), |(a, b), p| (a.min(*p), b.max(*p)));
    (0..8).map(|k| -(turn * Vec3::new(if k & 1 == 0 { lo.x } else { hi.x }, if k & 2 == 0 { lo.y } else { hi.y }, if k & 4 == 0 { lo.z } else { hi.z })).y).fold(0.0, f32::max)
}
/// Высота середины, когда часть лежит на земле плашмя.
fn ground(s: &Solid) -> f32 {
    -s.at.iter().fold(0.0f32, |m, p| m.min(p.y))
}

#[cfg(test)]
mod tests {
    use super::*;
    use citygen::JUNK;

    fn one(kind: Junk, look: u8) -> Litter {
        Litter { kind, r: citygen::Rect { x0: 0, z0: 0, x1: kind.size().0 - 1, z1: kind.size().1 - 1 }, by: (7, 0), look }
    }
    fn low(p: &Part, t: Transform) -> f32 {
        p.solid.at.iter().map(|v| t.transform_point(*v).y).fold(f32::MAX, f32::min)
    }

    /// Вещи стоят на земле до уборки и после, а по дороге не проваливаются и не взлетают.
    #[test]
    fn nothing_sinks() {
        for k in JUNK {
            for look in [0, 77, 200] {
                for (n, p) in parts(&one(k, look)).iter().enumerate() {
                    assert!(p.solid.at.iter().chain(&p.solid.normal).all(|v| v.is_finite()), "{k:?} {n}");
                    // Ветки берёзы продавливают траву.
                    let start = low(p, pose(p, 0.0, 7.0, 0.0, 0.0));
                    assert!((-0.13..0.75).contains(&start), "{k:?} {n}: начало {start}");
                    for i in 0..=40 {
                        let x = 7.0 * i as f32 / 40.0;
                        let y = low(p, pose(p, x, 7.0, 1.5, i as f32 * 0.07));
                        assert!((-0.14..1.6).contains(&y), "{k:?} {n}: {y} на {x}");
                    }
                    let end = low(p, pose(p, 7.0, 7.0, 0.0, 3.0));
                    assert!((-0.13..0.06).contains(&end), "{k:?} {n}: конец {end}");
                }
            }
        }
    }

    /// Движение без скачков: за сотую пути часть проходит меньше трети метра и поворачивается меньше чем на полрадиана.
    #[test]
    fn nothing_jumps() {
        for k in JUNK {
            for (n, p) in parts(&one(k, 9)).iter().enumerate() {
                let mut was = pose(p, 0.0, 7.0, 0.0, 0.0);
                for i in 1..=100 {
                    let now = pose(p, i as f32 * 0.07, 7.0, if i == 100 { 0.0 } else { 1.0 }, i as f32 * 0.02);
                    assert!(now.translation.distance(was.translation) < 0.33, "{k:?} {n} на {i}: {} {}", was.translation, now.translation);
                    was = now;
                }
            }
        }
    }

    /// Весь хлам полосы легче одного чанка с травой.
    #[test]
    fn litter_is_light() {
        for k in JUNK {
            let n: usize = parts(&one(k, 40)).iter().map(|p| p.solid.index.len() / 3).sum();
            println!("{k:?}: {n}");
            assert!(n < 12_500, "{k:?}: {n}");
        }
    }
}
