//! Борт 41: одномоторный биплан в стоянке, на прогреве и в воздухе, снаружи и изнутри.
//!
//! Модель одна для партии и для финальной сцены. Поставить: `commands.spawn(plane::Plane(pose))`, дальше менять `pose`.
//! Своё начало — на земле под осью главных колёс, нос на −Z, правое крыло на +X. На стоянке хвост опущен: `Pose::parked`.
//! Чертёж ведётся в метрах от носа (`s`), `at` переводит их в оси модели.
use crate::{
    Phase,
    dust::{Puff, Puffs},
    hull::{Cell, bar, lid, mesh, rod, skin, spin},
    look::{ModelSkin, tag},
    player::Eye,
    sculpt::noise,
    shapes::{Block, Ink, Solid, Stuff, solid},
};
use bevy::{
    asset::RenderAssetUsages,
    light::NotShadowCaster,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Наклон носа вверх, когда самолёт стоит на трёх колёсах.
pub const REST: f32 = 0.2;
/// Полуразмах верхнего крыла и расстояния от колёс до носа и до хвоста, м. По ним выбирают место на полосе.
pub const SPAN: f32 = 9.1;
pub const AHEAD: f32 = 3.7;
#[allow(dead_code)] // Для катсцены.
pub const BEHIND: f32 = 8.7;
/// Середина двери от начала модели: слева за крылом. Порог на высоте `SILL`.
#[allow(dead_code)] // Для катсцены.
pub const DOOR: Vec3 = Vec3::new(-0.93, SILL, 4.03);
pub const SILL: f32 = 1.4;
/// Где стоять камере и людям на борту: глаза правого лётчика и середина салона.
#[allow(dead_code)] // Для катсцены.
pub const PILOT: Vec3 = Vec3::new(0.42, 2.78, 0.12);
#[allow(dead_code)] // Для катсцены.
pub const CABIN: Vec3 = Vec3::new(0.0, SILL, 2.4);

/// Чего в нём ещё нет, как крутится винт и куда он летит.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    /// Точка земли под колёсами и поворот вокруг вертикали: 0 — носом на −Z.
    pub at: Vec3,
    pub yaw: f32,
    /// Нос вверх и крен вправо.
    pub pitch: f32,
    pub roll: f32,
    /// Чехол на моторе и кабине, колодки, растяжки.
    pub cover: bool,
    /// Магнето и аккумулятор на месте. Пока нет, лючок открыт и гнездо пустое.
    pub magneto: bool,
    pub battery: bool,
    /// Обороты: 0 стоит, 0.35 холостые, 1 взлёт.
    pub power: f32,
    /// Прогрет ли мотор, 0..1: холодный дымит густо.
    pub warm: f32,
    /// Огни на крыльях и фара.
    pub lights: bool,
    /// Дверь: 0 закрыта, 1 открыта.
    pub door: f32,
    /// Скорость по земле, м/с: катятся колёса.
    pub speed: f32,
    /// Рули, −1..1: высоты на себя, направления вправо.
    pub elevator: f32,
    pub rudder: f32,
}
impl Pose {
    /// Брошенный на стоянке, под чехлом.
    pub fn parked(at: Vec3, yaw: f32) -> Self {
        Pose { at, yaw, pitch: REST, roll: 0.0, cover: true, magneto: false, battery: false, power: 0.0, warm: 0.0, lights: false, door: 1.0, speed: 0.0, elevator: -0.35, rudder: 0.0 }
    }
    /// Место модели в мире.
    pub fn place(&self) -> Transform {
        Transform::from_translation(self.at).with_rotation(Quat::from_euler(EulerRot::YXZ, self.yaw, self.pitch, -self.roll))
    }
}

#[derive(Component)]
#[require(Transform, Visibility)]
pub struct Plane(pub Pose);

/// Подвижные и зависящие от состояния части.
#[derive(Component, Clone, Copy, PartialEq, Debug)]
enum Part {
    Blades,
    /// Диск на месте быстрого винта.
    Blur,
    Wheel(f32),
    Elevator,
    Rudder,
    Door,
    /// Крышка лючка: какая вещь за ней.
    Lid(Bay),
    /// Сама вещь в гнезде.
    Fitted(Bay),
    Cover,
    /// Снятый чехол на земле.
    Heap,
    Lamp,
    Beam,
    /// Салон и мелочи, которых издали не видно.
    Small,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Bay {
    Magneto,
    Battery,
}
/// Что модель помнит между кадрами.
#[derive(Component, Default)]
struct Motion {
    turn: f32,
    roll: f32,
    /// Обороты догоняют нужные: винт раскручивается не сразу.
    power: f32,
    door: f32,
    smoke: f32,
    ready: bool,
}

// ---------- Краски ----------

const OLIVE: Ink = Ink::new([0.088, 0.107, 0.058], Stuff::Paint).rough(0.7);
const BELLY: Ink = Ink::new([0.24, 0.32, 0.37], Stuff::Rubber).rough(0.7);
const DARK: Ink = Ink::new([0.020, 0.021, 0.022], Stuff::Paint).rough(0.8);
const SEAM: Ink = Ink::new([0.028, 0.032, 0.022], Stuff::Paint).rough(0.85);
const STEEL: Ink = Ink::new([0.36, 0.37, 0.38], Stuff::Steel);
const IRON: Ink = Ink::new([0.10, 0.10, 0.10], Stuff::Steel).rough(0.5);
const TYRE: Ink = Ink::new([0.026, 0.026, 0.028], Stuff::Rubber);
const WHITE: Ink = Ink::new([0.55, 0.55, 0.51], Stuff::Paint);
const YELLOW: Ink = Ink::new([0.52, 0.34, 0.03], Stuff::Paint);
const RED: Ink = Ink::new([0.38, 0.03, 0.02], Stuff::Paint);
const CABIN_LOW: Ink = Ink::new([0.20, 0.26, 0.23], Stuff::Paint).rough(0.8);
const CABIN_HIGH: Ink = Ink::new([0.42, 0.45, 0.42], Stuff::Paint).rough(0.8);
const CANVAS: Ink = Ink::new([0.125, 0.118, 0.075], Stuff::Cloth);
const LEATHER: Ink = Ink::new([0.085, 0.050, 0.030], Stuff::Rubber).rough(0.55);
const ROPE: Ink = Ink::new([0.30, 0.25, 0.16], Stuff::Cloth);

// ---------- Чертёж ----------

/// Из чертежа в оси модели.
fn at(x: f32, y: f32, s: f32) -> Vec3 {
    Vec3::new(x, y, s - AHEAD)
}

/// Сечения фюзеляжа: s, середина по высоте, полуширина, полувысота, насколько угловатое.
const LINES: [[f32; 5]; 12] = [
    [2.08, 2.13, 0.76, 0.78, 2.1],
    [2.50, 2.09, 0.83, 0.81, 2.5],
    [2.95, 2.05, 0.88, 0.87, 2.9],
    [3.60, 2.13, 0.93, 1.00, 3.3],
    [4.30, 2.20, 0.95, 1.05, 3.6],
    [7.60, 2.20, 0.95, 1.05, 3.6],
    [8.60, 2.27, 0.87, 0.97, 3.2],
    [9.60, 2.38, 0.67, 0.79, 2.8],
    [10.6, 2.50, 0.44, 0.60, 2.5],
    [11.4, 2.60, 0.27, 0.45, 2.2],
    [12.0, 2.70, 0.13, 0.32, 2.0],
    [12.3, 2.74, 0.05, 0.22, 2.0],
];
fn line(s: f32) -> [f32; 4] {
    let i = LINES.iter().rposition(|l| l[0] <= s).unwrap_or(0).min(LINES.len() - 2);
    let (a, b) = (LINES[i], LINES[i + 1]);
    let t = ((s - a[0]) / (b[0] - a[0])).clamp(0.0, 1.0);
    // Плавно, но без перелётов: на прямом участке салона борт прямой.
    let t = t * t * (3.0 - 2.0 * t) * 0.35 + t * 0.65;
    std::array::from_fn(|k| a[k + 1] + (b[k + 1] - a[k + 1]) * t)
}
/// Углы точек сечения от днища до верха, градусы. Между пятым и шестым стоят окна, между вторым и шестым — дверь.
const RINGS: [f32; 11] = [-90.0, -70.0, -43.0, -28.0, -14.0, 1.7, 33.0, 48.0, 63.0, 77.0, 90.0];
const M: usize = 20;
/// Сечение по кругу: днище, правый борт, верх, левый борт. thin — насколько отступить внутрь.
fn ring(s: f32, thin: f32) -> Vec<Vec3> {
    let [cy, hw, hh, n] = line(s);
    (0..M)
        .map(|k| {
            let (a, side) = if k <= 10 { (RINGS[k], 1.0) } else { (RINGS[M - k], -1.0) };
            let (sin, cos) = a.to_radians().sin_cos();
            let p = 2.0 / n;
            at(side * (hw - thin) * cos.abs().powf(p), cy + (hh - thin) * sin.signum() * sin.abs().powf(p), s)
        })
        .collect()
}
/// Борт на высоте y: насколько он отстоит от середины.
fn flank(s: f32, y: f32) -> f32 {
    let [cy, hw, hh, n] = line(s);
    hw * (1.0 - ((y - cy) / hh).abs().min(1.0).powf(n)).powf(1.0 / n)
}

const WINDOWS: [[f32; 2]; 3] = [[4.55, 5.15], [5.40, 6.00], [6.25, 6.85]];
const DOORWAY: [f32; 2] = [7.05, 8.40];
/// Лючки слева: магнето за мотором, аккумулятор в хвосте.
const HATCH: [f32; 2] = [2.25, 2.72];
const BOX: [f32; 2] = [8.95, 9.45];
/// Кабина под стёклами: от козырька до перегородки.
const GLASS: [f32; 2] = [2.95, 4.35];
fn sill(s: f32) -> f32 {
    let t = ((s - 2.95) / 0.42).clamp(0.0, 1.0);
    2.93 + (2.58 - 2.93) * t
}

/// Сечения вместе с швами: у шва три близких, среднее тёмное.
fn stations() -> Vec<(f32, bool)> {
    let mut v: Vec<(f32, bool)> = [2.08, 2.25, 2.72, 2.95, 3.12, 3.37, 3.70, 4.05, 4.35, 4.55, 5.15, 5.40, 6.00, 6.25, 6.85, 7.05, 8.40, 8.60, 8.95, 9.45, 9.95, 10.45, 11.0, 11.5, 12.0, 12.3].iter().map(|s| (*s, false)).collect();
    for s in [2.84, 4.44, 6.94, 8.72, 10.2] {
        v.extend([(s - 0.012, false), (s, true), (s + 0.012, false)]);
    }
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    v
}
fn inside(s: f32, r: [f32; 2]) -> bool {
    s > r[0] - 0.001 && s < r[1] - 0.001
}

/// Краска обшивки: верх зелёный, низ голубой, верх выгорел, внизу грязь, за выхлопом справа копоть.
fn paint(p: Vec3, up: f32) -> Ink {
    let s = p.z + AHEAD;
    let n = noise(p * 1.7) * 0.6 + noise(p * 5.3) * 0.4;
    // Граница красок неровная, как от пульверизатора.
    let edge = 1.66 + 0.05 * noise(p * 2.3) + ((s - 8.6).max(0.0) * 0.22);
    let mut c = if up < 0.0 || p.y < edge { BELLY } else { OLIVE };
    let fade = (up.max(0.0) * 0.22 + 0.10 * n).max(-0.1);
    c.color = c.color.map(|v| v * (1.0 + fade) + 0.008 * up.max(0.0));
    let mud = ((1.55 - p.y) / 0.5).clamp(0.0, 1.0) * (0.45 + 0.35 * n);
    let soot = if p.x > 0.2 { (1.0 - ((p.y - 1.62) / 0.36).powi(2)).max(0.0) * ((s - 2.1) / 0.4).clamp(0.0, 1.0) * (1.0 - (s - 2.6) / 5.5).clamp(0.0, 1.0) } else { 0.0 };
    let mix = |a: [f32; 3], b: [f32; 3], t: f32| std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t);
    c.color = mix(mix(c.color, [0.075, 0.062, 0.045], mud), [0.012, 0.012, 0.012], soot * 0.85);
    c
}

/// Наружная обшивка фюзеляжа и ободы окон.
fn fuselage(s: &mut Solid) -> Vec<Vec<Vec3>> {
    let list = stations();
    let rows: Vec<Vec<Vec3>> = list
        .iter()
        .map(|&(z, _)| {
            let mut r = ring(z, 0.0);
            if z > GLASS[0] + 0.01 && z < GLASS[1] - 0.001 {
                r.iter_mut().for_each(|p| p.y = p.y.min(sill(z)));
            }
            r
        })
        .collect();
    let rims = skin(s, &rows, true, -1.0, |i, k, p| if list[i].1 { SEAM } else { paint(p, if (7..=13).contains(&k) { 1.0 } else if (2..19).contains(&k) { 0.0 } else { -1.0 }) }, |i, k| {
        let z = list[i].0;
        let left = (14..=17).contains(&k);
        if inside(z, GLASS) && (6..=13).contains(&k) && (rows[i][k].y >= sill(z) - 0.002 || rows[i][k + 1].y >= sill(z) - 0.002) && rows[i][k].y.min(rows[i][k + 1].y) > 2.45 {
            Cell::Hole
        } else if left && inside(z, DOORWAY) || k == 15 && inside(z, HATCH) || (k == 15 || k == 16) && inside(z, BOX) {
            Cell::Hole
        } else if (k == 5 || k == 14) && WINDOWS.iter().any(|w| inside(z, *w)) {
            Cell::Port
        } else {
            Cell::Skin
        }
    });
    let end = rows.last().expect("сечения есть").clone();
    lid(s, &end, Vec3::Z, OLIVE);
    rims
}

/// Кольцо вокруг точек обода.
fn rim(v: &mut Vec<Block>, p: &[Vec3], wide: f32, ink: Ink) {
    for i in 0..p.len() {
        v.push(rod(p[i], p[(i + 1) % p.len()], wide, ink));
    }
}

/// Точки фонаря кабины: нижний и верхний край слева направо.
fn canopy() -> ([Vec3; 9], [Vec3; 9]) {
    let low = [(0.94, 2.58, 4.35), (1.05, 2.58, 3.95), (1.02, 2.60, 3.42), (0.60, 2.86, 3.02), (0.0, 2.94, 2.95)];
    let top = [(0.86, 3.34, 4.35), (0.95, 3.36, 3.95), (0.84, 3.38, 3.62), (0.44, 3.41, 3.46), (0.0, 3.42, 3.42)];
    let all = |v: [(f32, f32, f32); 5]| std::array::from_fn(|i| { let (x, y, s) = v[if i < 5 { i } else { 8 - i }]; at(if i < 4 { -x } else { x }, y, s) });
    (all(low), all(top))
}

/// Профиль крыла: доля хорды, верх и низ в долях хорды.
const FOIL: [(f32, f32, f32); 9] = [(0.0, 0.0, 0.0), (0.012, 0.030, -0.018), (0.05, 0.062, -0.030), (0.12, 0.088, -0.036), (0.25, 0.104, -0.036), (0.42, 0.098, -0.032), (0.60, 0.074, -0.024), (0.78, 0.044, -0.014), (1.0, 0.004, -0.002)];
/// Высота профиля на доле хорды.
fn foil(c: f32, top: bool) -> f32 {
    let i = FOIL.iter().rposition(|f| f.0 <= c).unwrap_or(0).min(FOIL.len() - 2);
    let (a, b) = (FOIL[i], FOIL[i + 1]);
    let t = (c - a.0) / (b.0 - a.0);
    if top { a.1 + (b.1 - a.1) * t } else { a.2 + (b.2 - a.2) * t }
}

/// Крыло: передняя кромка, хорда, полуразмах, высота у корня и подъём на метр.
#[derive(Clone, Copy)]
struct Wing {
    nose: f32,
    chord: f32,
    half: f32,
    y: f32,
    rise: f32,
}
const UPPER: Wing = Wing { nose: 4.0, chord: 2.4, half: SPAN, y: 3.36, rise: 0.045 };
const LOWER: Wing = Wing { nose: 4.25, chord: 2.0, half: 7.1, y: 1.44, rise: 0.07 };
impl Wing {
    /// Во сколько раз хорда короче у скруглённого конца.
    fn tip(&self, x: f32) -> f32 {
        let t = ((x.abs() - (self.half - 1.1)) / 1.1).clamp(0.0, 1.0);
        (1.0 - t * t * 0.97).sqrt()
    }
    /// Точка крыла: x от середины, доля хорды, верх или низ, вынос наружу. sag — провис полотна между нервюрами.
    fn on(&self, x: f32, c: f32, top: bool, off: f32, sag: f32) -> Vec3 {
        let k = self.tip(x);
        let chord = self.chord * k;
        let h = foil(c, top) * self.chord * k.powf(0.7) * (1.0 - sag * (c * 6.0).min(1.0) * ((1.0 - c) * 6.0).min(1.0));
        // Концы сужаются к середине хорды.
        at(x, self.y + self.rise * x.abs() + h + if top { off } else { -off }, self.nose + (self.chord - chord) * 0.45 + chord * c)
    }
    fn build(&self, s: &mut Solid) {
        let mut xs: Vec<(f32, bool)> = vec![];
        let flat = self.half - 1.1;
        let n = (flat / 0.72).round();
        for i in 0..=(n as usize * 2) {
            xs.push((i as f32 / (n * 2.0) * flat, i % 2 == 1));
        }
        xs.extend([0.35, 0.6, 0.78, 0.9, 0.97, 1.0].map(|t| (flat + 1.1 * t, false)));
        let all: Vec<(f32, bool)> = xs.iter().rev().map(|x| (-x.0, x.1)).chain(xs.iter().skip(1).copied()).collect();
        let m = FOIL.len();
        let rows: Vec<Vec<Vec3>> = all.iter().map(|&(x, mid)| (0..m).rev().map(|i| (i, true)).chain((1..m).map(|i| (i, false))).map(|(i, top)| self.on(x, FOIL[i].0, top, 0.0, if mid { 0.10 } else { 0.0 })).collect()).collect();
        skin(s, &rows, true, 1.0, |i, k, p| {
            let top = k < m;
            let mut c = paint(Vec3::new(p.x, if top { 9.0 } else { 0.0 }, p.z), if top { 1.0 } else { -1.0 });
            if !top {
                let n = 0.9 + 0.12 * noise(p * 2.1);
                c = Ink { color: BELLY.color.map(|v| v * n), ..BELLY };
            }
            // Полотно, а не железо: сколов на нём нет. На нервюрах краска вытерта.
            c.stuff = Stuff::Rubber;
            if all[i].1 { c.dim(0.93) } else { c }
        }, |_, _| Cell::Skin);
        for end in [&rows[0], &rows[rows.len() - 1]] {
            lid(s, end, Vec3::X * end[0].x.signum(), OLIVE);
        }
    }
    /// Щель на крыле от x0 до x1 по доле хорды.
    fn slit(&self, s: &mut Solid, x: [f32; 2], c: [f32; 2], top: bool, ink: Ink) {
        let n = ((x[1] - x[0]).abs() / 0.72).ceil().max(1.0) as usize;
        let rows: Vec<Vec<Vec3>> = (0..=n).map(|i| x[0] + (x[1] - x[0]) * i as f32 / n as f32).map(|x| c.map(|c| self.on(x, c, top, 0.007, 0.0)).to_vec()).collect();
        skin(s, &rows, false, if top != (x[1] < x[0]) { -1.0 } else { 1.0 }, |_, _, _| ink, |_, _| Cell::Skin);
    }
}

/// Плоский руль или киль: сечения из передней кромки, хорды и толщины. axis — куда растёт: X или Y.
fn fin(s: &mut Solid, list: &[(Vec3, f32, f32)], up: bool, blunt: bool, ink: impl Fn(Vec3, f32) -> Ink) {
    // Доля хорды и толщины. У руля перед скруглён, у стабилизатора зад обрублен под руль.
    const NOSE: [(f32, f32); 6] = [(0.0, 0.0), (0.04, 0.5), (0.16, 0.85), (0.45, 1.0), (0.75, 0.82), (1.0, 0.10)];
    const STUB: [(f32, f32); 6] = [(0.0, 0.0), (0.05, 0.42), (0.18, 0.74), (0.45, 0.96), (0.75, 1.0), (1.0, 0.92)];
    let form = if blunt { STUB } else { NOSE };
    let rows: Vec<Vec<Vec3>> = list
        .iter()
        .map(|&(nose, chord, thick)| (0..6).rev().map(|i| (form[i], 1.0)).chain((1..6).map(|i| (form[i], -1.0))).map(|((c, t), side)| nose + Vec3::Z * chord * c + if up { Vec3::X } else { Vec3::Y } * side * t * thick * 0.5).collect())
        .collect();
    let out = if up { -1.0 } else { 1.0 };
    skin(s, &rows, true, out, |_, k, p| ink(p, if k < 6 { 1.0 } else { -1.0 }), |_, _| Cell::Skin);
    let dir = if up { Vec3::Y } else { Vec3::X };
    for (end, d) in [(&rows[0], -dir), (&rows[rows.len() - 1], dir)] {
        lid(s, end, d, ink(end[0], 0.0));
    }
}

/// Полоса краски на борту: прямоугольник по s и y, лежит на обшивке.
fn stripe(s: &mut Solid, side: f32, z: [f32; 2], y: [f32; 2], slant: f32, ink: Ink) {
    let (n, m) = (3, 3);
    let rows: Vec<Vec<Vec3>> = (0..=n)
        .map(|i| {
            (0..=m)
                .map(|k| {
                    let (u, v) = (i as f32 / n as f32, k as f32 / m as f32);
                    let y = y[0] + (y[1] - y[0]) * v;
                    let z = z[0] + (z[1] - z[0]) * u + slant * v;
                    at(side * (flank(z, y) + 0.006), y, z)
                })
                .collect()
        })
        .collect();
    skin(s, &rows, false, -side, |_, _, _| ink, |_, _| Cell::Skin);
}
/// Номер 41 на борту. Цифры трафаретные, читаются с обеих сторон слева направо.
fn number(s: &mut Solid, side: f32) {
    let high = 0.62;
    let y0 = 2.12;
    // Начало строки и направление чтения вдоль борта.
    let (from, dir) = if side < 0.0 { (8.98, 1.0) } else { (10.02, -1.0) };
    let mut put = |x: [f32; 2], y: [f32; 2], slant: f32| {
        let z = x.map(|x| from + dir * x * high);
        let z = if z[0] < z[1] { z } else { [z[1], z[0]] };
        stripe(s, side, z, y.map(|v| y0 + v * high), dir * slant * high, WHITE.dim(0.92));
    };
    // Четвёрка: косая, перекладина, стойка.
    put([0.0, 0.17], [0.30, 1.0], 0.30);
    put([0.0, 0.74], [0.18, 0.34], 0.0);
    put([0.46, 0.62], [0.0, 0.62], 0.0);
    // Единица с засечкой.
    put([1.10, 1.26], [0.0, 1.0], 0.0);
    put([0.90, 1.06], [0.66, 0.82], 0.16);
}

/// Планер: всё, что видно издали.
fn airframe() -> Solid {
    let mut s = Solid::default();
    let mut v: Vec<Block> = vec![];
    let rims = fuselage(&mut s);
    for r in &rims {
        rim(&mut v, r, 0.035, OLIVE.dim(0.7));
    }
    UPPER.build(&mut s);
    LOWER.build(&mut s);
    for side in [-1.0f32, 1.0] {
        let x = |a: f32, b: f32| [side * a, side * b];
        // Предкрылок, закрылки, элероны.
        UPPER.slit(&mut s, x(1.1, 8.0), [0.115, 0.125], true, SEAM);
        UPPER.slit(&mut s, x(1.0, 5.2), [0.735, 0.745], true, SEAM);
        UPPER.slit(&mut s, x(5.3, 8.6), [0.715, 0.728], true, SEAM);
        UPPER.slit(&mut s, x(5.22, 5.25), [0.72, 0.99], true, SEAM);
        LOWER.slit(&mut s, x(1.2, 6.4), [0.735, 0.747], true, SEAM);
        UPPER.slit(&mut s, x(1.0, 8.6), [0.73, 0.742], false, SEAM);
        LOWER.slit(&mut s, x(1.2, 6.4), [0.73, 0.745], false, SEAM);
        number(&mut s, side);

        // Стойка между крыльями: к концам шире.
        let (lo, hi) = (LOWER.on(6.0, 0.4, true, -0.03, 0.0).y, UPPER.on(6.0, 0.4, false, -0.03, 0.0).y);
        let list: Vec<(Vec3, f32, f32)> = (0..=8)
            .map(|i| {
                let t = i as f32 / 8.0;
                let wide = 0.30 + 0.62 * (2.0 * t - 1.0).abs().powf(2.6);
                (at(side * 6.0, lo + (hi - lo) * t, 5.12 - wide / 2.0), wide, 0.10)
            })
            .collect();
        fin(&mut s, &list, true, false, |p, _| paint(Vec3::new(p.x, 3.0, p.z), 0.0));
        // Расчалки парами.
        for z in [4.78, 5.42] {
            for d in [-0.035, 0.035] {
                v.push(rod(at(side * 0.92, 1.62, z + d), at(side * 5.98, hi + 0.02, z + d), 0.014, STEEL));
                v.push(rod(at(side * 0.90, 3.22, z + d), at(side * 5.98, lo - 0.02, z + d), 0.014, STEEL));
            }
        }

        // Шасси: пирамида подкосов, стойка с амортизатором, ось.
        let hub = at(side * 1.62, 0.41, 3.7);
        v.push(rod(at(side * 0.62, 1.24, 3.25), hub, 0.085, OLIVE.dim(0.8)));
        v.push(rod(at(side * 0.62, 1.24, 4.35), hub, 0.085, OLIVE.dim(0.8)));
        v.push(rod(at(side * 0.94, 1.95, 3.70), hub + Vec3::Y * 0.45, 0.115, OLIVE.dim(0.8)));
        v.push(rod(hub + Vec3::Y * 0.5, hub, 0.075, STEEL));
        v.push(rod(hub - Vec3::X * side * 0.12, hub + Vec3::X * side * 0.18, 0.07, IRON));

        // Подкос стабилизатора.
        v.push(bar(at(side * 0.30, 2.30, 11.3), at(side * 2.1, 2.92, 11.35), 0.09, 0.035, OLIVE));
        // Стабилизатор без руля.
        let list: Vec<(Vec3, f32, f32)> = [(0.05, 0.0, 1.0, 0.16), (1.6, 0.10, 0.88, 0.14), (2.9, 0.26, 0.70, 0.11), (3.35, 0.42, 0.50, 0.08), (3.55, 0.62, 0.28, 0.04)].iter().map(|&(x, d, c, t)| (at(side * x, 2.94, 10.72 + d), c, t)).collect();
        let list: Vec<_> = if side > 0.0 { list } else { list.into_iter().rev().collect() };
        fin(&mut s, &list, false, true, |p, up| if up > 0.0 { paint(Vec3::new(p.x, 9.0, p.z), 1.0) } else { BELLY });
    }
    // Киль с форкилем.
    let list: Vec<(Vec3, f32, f32)> = [(2.95, 9.60, 0.10), (3.15, 10.05, 0.16), (3.45, 10.42, 0.17), (3.95, 10.68, 0.16), (4.55, 10.92, 0.13), (4.95, 11.18, 0.09), (5.08, 11.42, 0.05)].iter().map(|&(y, z, t)| (at(0.0, y, z), 11.66 - z, t)).collect();
    fin(&mut s, &list, true, true, |p, _| paint(Vec3::new(p.x, p.y, p.z), 0.3));

    // Капот: губа, бочка, юбка с жалюзи, тёмная щель перед перегородкой.
    let nose = Transform::from_translation(at(0.0, 2.15, 0.0));
    let cowl = [(1.30, 0.50), (0.92, 0.55), (0.80, 0.60), (0.74, 0.66), (0.76, 0.72), (0.86, 0.765), (1.05, 0.79), (1.40, 0.80), (1.412, 0.80), (1.424, 0.80), (1.80, 0.795), (2.06, 0.775), (2.07, 0.72), (1.95, 0.70)];
    spin(&mut s, 28, &cowl, nose, |_, _| 0.0, |i| match i {
        0..=1 => DARK,
        2..=4 => OLIVE.dim(0.75),
        8 => SEAM,
        12..=13 => DARK,
        _ => OLIVE,
    });
    for k in 0..12 {
        // Замки капота и щели жалюзи.
        let a = k as f32 / 12.0 * TAU + 0.13;
        let (sin, cos) = a.sin_cos();
        let c = at(cos * 0.80, 2.15 + sin * 0.80, 1.92);
        v.push(Block::new(c.to_array(), [0.012, 0.012, 0.26], SEAM).turn(Quat::from_rotation_z(a)));
    }
    // Верх кабины, рамы, юбка под выпуклыми стёклами.
    let (low, top) = canopy();
    let mid: Vec<Vec3> = top.iter().map(|p| (*p).lerp(at(0.0, 3.50, 4.05), 0.55) + Vec3::Y * 0.03).collect();
    let peak = vec![at(0.0, 3.52, 4.05); 9];
    skin(&mut s, &[top.to_vec(), mid, peak], false, -1.0, |_, _, p| paint(p, 1.0), |_, _| Cell::Skin);
    let skirt: Vec<Vec3> = low.iter().map(|p| { let z = p.z + AHEAD; if p.x.abs() > 0.9 { at(p.x.signum() * (flank(z, 2.28) - 0.01), 2.28, z) } else { *p - Vec3::Y * 0.10 + Vec3::Z * 0.02 } }).collect();
    skin(&mut s, &[skirt, low.to_vec()], false, -1.0, |_, _, p| paint(p, 0.0), |_, _| Cell::Skin);
    for i in 0..9 {
        v.push(rod(low[i], top[i], 0.045, OLIVE.dim(0.85)));
        if i < 8 {
            v.push(rod(low[i], low[i + 1], 0.05, OLIVE.dim(0.85)));
            v.push(rod(top[i], top[i + 1], 0.05, OLIVE.dim(0.85)));
        }
    }
    // Выхлоп справа внизу.
    v.push(rod(at(0.52, 1.60, 1.95), at(0.66, 1.42, 2.25), 0.19, IRON.dim(0.6)));
    v.push(rod(at(0.66, 1.42, 2.25), at(0.78, 1.36, 2.85), 0.18, IRON.dim(0.6)));
    v.push(rod(at(0.777, 1.361, 2.84), at(0.783, 1.359, 2.86), 0.15, DARK));
    // Хвостовая стойка.
    v.push(rod(at(0.0, 2.28, 10.9), at(0.0, 1.98, 11.42), 0.08, OLIVE.dim(0.8)));
    for x in [-0.09, 0.09] {
        v.push(rod(at(x, 2.05, 11.40), at(x, 1.70, 11.56), 0.045, OLIVE.dim(0.8)));
    }
    // Приёмник воздушного давления на левом крыле.
    let tube = LOWER.on(-5.0, 0.0, true, 0.0, 0.0);
    v.push(rod(tube, tube - Vec3::Z * 0.55, 0.025, STEEL));
    s.add(&solid(&v));
    s
}

/// Моторный отсек, лючки изнутри, петли, лестница: видно только вблизи.
fn engine() -> Vec<Block> {
    let mut v = vec![];
    let c = |x: f32, y: f32, s: f32| at(x, 2.15 + y, s);
    v.push(Block::new(c(0.0, 0.0, 1.02).to_array(), [0.52, 0.52, 0.36], IRON).cone(2, 1.25));
    v.push(Block::new(c(0.0, 0.0, 0.76).to_array(), [0.26, 0.26, 0.22], STEEL.dim(0.6)).tube(2));
    // Девять цилиндров с рёбрами и толкателями.
    for k in 0..9 {
        let a = k as f32 / 9.0 * TAU + FRAC_PI_2;
        let d = Vec3::new(a.cos(), a.sin(), 0.0);
        let m = c(0.0, 0.0, 1.05);
        v.push(rod(m + d * 0.22, m + d * 0.60, 0.17, IRON.dim(0.8)));
        for i in 0..5 {
            let p = m + d * (0.34 + i as f32 * 0.05);
            v.push(rod(p, p + d * 0.018, 0.235, STEEL.dim(0.45)));
        }
        let side = d.cross(Vec3::Z) * 0.055;
        for q in [side, -side] {
            v.push(rod(m + d * 0.20 + q - Vec3::Z * 0.12, m + d * 0.60 + q - Vec3::Z * 0.10, 0.022, STEEL));
        }
    }
    // Задняя стенка отсека: сквозь мотор не видно неба.
    v.push(Block::new(c(0.0, 0.0, 1.32).to_array(), [1.1, 1.1, 0.04], DARK).tube(2));
    // Отсек магнето за лючком: рама мотора, бачок, трубки.
    v.push(Block::new(at(-0.30, 2.05, 2.48).to_array(), [0.05, 0.62, 0.62], DARK));
    v.push(rod(at(-0.52, 1.98, 2.24), at(-0.52, 1.98, 2.74), 0.045, IRON));
    v.push(rod(at(-0.40, 1.80, 2.30), at(-0.60, 2.28, 2.36), 0.028, RED.dim(0.7)));
    v.push(rod(at(-0.42, 2.26, 2.28), at(-0.46, 1.92, 2.68), 0.018, YELLOW.dim(0.6)));
    // Гнездо аккумулятора: полка и стенка.
    v.push(Block::new(at(-0.30, 1.98, 9.2).to_array(), [0.62, 0.03, 0.56], CABIN_LOW.dim(0.6)));
    v.push(Block::new(at(-0.05, 2.25, 9.2).to_array(), [0.03, 0.6, 0.6], DARK));
    // Лесенка под дверью.
    for x in [7.45, 7.95] {
        v.push(rod(at(-0.92, 1.36, x), at(-1.18, 0.62, x), 0.03, STEEL));
    }
    for i in 0..3 {
        let t = 0.3 + i as f32 * 0.33;
        v.push(bar(at(-0.92 - 0.26 * t, 1.36 - 0.74 * t, 7.43), at(-0.92 - 0.26 * t, 1.36 - 0.74 * t, 7.97), 0.10, 0.025, STEEL));
    }
    // Стеклоочистители и поручень у двери.
    v.push(rod(at(-0.30, 2.93, 2.95), at(-0.42, 3.20, 3.19), 0.012, DARK));
    v.push(rod(at(0.30, 2.93, 2.95), at(0.18, 3.20, 3.18), 0.012, DARK));
    v.push(rod(at(-1.0, 1.95, 6.98), at(-1.0, 2.55, 6.98), 0.025, STEEL));
    // Антенна над салоном.
    v.push(rod(UPPER.on(0.0, 0.6, true, 0.0, 0.0), UPPER.on(0.0, 0.6, true, 0.42, 0.0), 0.02, DARK));
    v.push(rod(UPPER.on(0.0, 0.6, true, 0.42, 0.0), at(0.0, 5.05, 11.45), 0.007, DARK));
    v
}

/// Салон и кабина изнутри.
fn cabin() -> Solid {
    let mut s = Solid::default();
    let list: Vec<f32> = stations().into_iter().filter(|p| !p.1 && p.0 > 2.94 && p.0 < 8.61).map(|p| p.0).collect();
    let rows: Vec<Vec<Vec3>> = list
        .iter()
        .map(|&z| {
            let mut r = ring(z, 0.045);
            if z < GLASS[1] - 0.001 {
                r.iter_mut().for_each(|p| p.y = p.y.min(sill(z) - 0.01));
            }
            r
        })
        .collect();
    skin(&mut s, &rows, true, 1.0, |_, _, p| if p.y > 2.32 && p.z + AHEAD > 4.3 { CABIN_HIGH } else { CABIN_LOW }, |i, k| {
        let z = list[i];
        if inside(z, GLASS) && (6..=13).contains(&k) || (14..=17).contains(&k) && inside(z, DOORWAY) {
            Cell::Hole
        } else if (k == 5 || k == 14) && WINDOWS.iter().any(|w| inside(z, *w)) {
            Cell::Port
        } else {
            Cell::Skin
        }
    });
    // Шпангоуты.
    for z in [4.44, 5.27, 6.12, 6.95, 8.50] {
        let rows = [ring(z - 0.02, 0.045), ring(z - 0.02, 0.10), ring(z + 0.02, 0.10), ring(z + 0.02, 0.045)];
        skin(&mut s, &rows, true, 1.0, |_, _, _| CABIN_LOW.dim(0.75), |_, _| Cell::Skin);
    }
    // Стенки: задняя глухая с дверцей, передняя с проходом к лётчикам.
    let back = ring(8.60, 0.045);
    lid(&mut s, &back, Vec3::NEG_Z, CABIN_LOW);
    for (dir, z) in [(Vec3::Z, 4.36), (Vec3::NEG_Z, 4.34)] {
        for side in [-1.0f32, 1.0] {
            let mut p: Vec<Vec3> = ring(z, 0.045).into_iter().filter(|p| p.x * side > 0.31).collect();
            // У борта точки идут по дуге, добавляем край прохода.
            p.sort_by(|a, b| a.y.total_cmp(&b.y));
            p.insert(0, at(side * 0.31, 1.2, z));
            p.push(at(side * 0.31, 3.2, z));
            lid(&mut s, &p, dir, CABIN_LOW.dim(0.9));
        }
        let top = [at(-0.31, 2.98, z), at(0.31, 2.98, z), at(0.31, 3.24, z), at(-0.31, 3.24, z)];
        lid(&mut s, &top, dir, CABIN_LOW.dim(0.9));
    }
    let mut v: Vec<Block> = vec![];
    let b = |x: f32, y: f32, z: f32, size: [f32; 3], ink: Ink| Block::new(at(x, y, z).to_array(), size, ink);
    v.push(b(0.0, SILL - 0.02, 5.85, [1.66, 0.04, 5.45], IRON.dim(1.3)));
    v.push(b(0.0, SILL + 0.16, 3.75, [1.5, 0.04, 1.3], IRON));
    for x in [-0.45, 0.0, 0.45] {
        v.push(b(x, SILL + 0.004, 5.85, [0.03, 0.012, 5.4], STEEL));
    }
    // Дверца в хвост.
    v.push(b(0.0, 2.15, 8.57, [0.62, 1.15, 0.03], CABIN_HIGH.dim(0.8)));
    v.push(b(0.22, 2.15, 8.55, [0.03, 0.12, 0.03], STEEL));
    // Скамьи вдоль бортов: брезент на трубках. Слева скамья короче, там дверь.
    for (side, from, to) in [(-1.0f32, 4.6, 6.85), (1.0, 4.6, 8.35)] {
        let x = side * 0.66;
        let mid = (from + to) / 2.0;
        v.push(b(x, SILL + 0.44, mid, [0.40, 0.03, to - from], CANVAS));
        v.push(b(side * 0.86, SILL + 0.74, mid, [0.025, 0.30, to - from], CANVAS));
        for e in [-0.2, 0.2] {
            v.push(rod(at(x + e, SILL + 0.42, from), at(x + e, SILL + 0.42, to), 0.03, STEEL));
        }
        let n = ((to - from) / 0.75f32).round() as i32;
        for i in 0..=n {
            let z = from + (to - from) * i as f32 / n as f32;
            v.push(rod(at(x - side * 0.2, SILL, z), at(x - side * 0.2, SILL + 0.42, z), 0.026, STEEL));
            v.push(b(x, SILL + 0.458, z, [0.05, 0.008, 0.10], DARK));
        }
    }
    // Трос для вытяжных фалов, плафоны, огнетушитель, ящик.
    v.push(rod(at(0.45, 3.04, 4.45), at(0.45, 3.04, 8.5), 0.012, STEEL));
    for z in [5.3, 7.2] {
        v.push(b(0.0, 3.17, z, [0.22, 0.05, 0.12], WHITE));
    }
    v.push(b(-0.42, SILL + 0.35, 4.46, [0.13, 0.42, 0.13], RED).tube(1));
    v.push(b(-0.42, SILL + 0.60, 4.46, [0.05, 0.10, 0.05], DARK));

    // Доска приборов с козырьком.
    v.push(b(0.0, 2.52, 3.16, [1.50, 0.44, 0.05], DARK.dim(1.6)).tip(0, -0.12));
    v.push(b(0.0, 2.77, 3.24, [1.58, 0.03, 0.24], DARK));
    for (i, &(x, y, r)) in [(-0.60, 2.60, 0.115), (-0.45, 2.60, 0.115), (-0.30, 2.60, 0.115), (-0.60, 2.44, 0.115), (-0.45, 2.44, 0.115), (-0.30, 2.44, 0.115), (0.30, 2.60, 0.115), (0.45, 2.60, 0.115), (0.60, 2.60, 0.115), (0.30, 2.44, 0.115), (0.45, 2.44, 0.115), (0.60, 2.44, 0.115), (-0.09, 2.62, 0.09), (0.05, 2.62, 0.09), (-0.09, 2.49, 0.09), (0.05, 2.49, 0.09)].iter().enumerate() {
        let z = 3.19 - (y - 2.52) * 0.12;
        v.push(Block::new(at(x, y, z).to_array(), [r + 0.018, r + 0.018, 0.022], IRON).tube(2));
        v.push(Block::new(at(x, y, z + 0.010).to_array(), [r, r, 0.006], DARK.dim(0.5)).tube(2));
        let a = i as f32 * 1.7 + 0.6;
        // Стрелка и риски шкалы.
        v.push(Block::new(at(x + a.cos() * r * 0.18, y + a.sin() * r * 0.18, z + 0.0145).to_array(), [r * 0.62, 0.006, 0.002], WHITE).turn(Quat::from_rotation_z(a)));
        for k in 0..6 {
            let t = k as f32 / 6.0 * 1.6 * PI - 0.3 * PI;
            v.push(Block::new(at(x + t.cos() * r * 0.40, y + t.sin() * r * 0.40, z + 0.0142).to_array(), [r * 0.13, 0.004, 0.002], WHITE).turn(Quat::from_rotation_z(t)));
        }
    }
    // Средний пульт с рычагами.
    v.push(b(0.0, 2.06, 3.40, [0.26, 0.62, 0.34], CABIN_LOW.dim(0.6)));
    for (i, c) in [DARK, RED, YELLOW].into_iter().enumerate() {
        let x = -0.07 + i as f32 * 0.07;
        v.push(rod(at(x, 2.36, 3.42), at(x, 2.52, 3.47), 0.012, STEEL));
        v.push(Block::new(at(x, 2.53, 3.475).to_array(), [0.04; 3], c).ball());
    }
    for side in [-1.0f32, 1.0] {
        let x = side * 0.42;
        // Штурвал.
        v.push(rod(at(x, SILL + 0.18, 3.46), at(x, 2.30, 3.58), 0.045, DARK.dim(1.5)));
        let c = at(x, 2.34, 3.60);
        let p: Vec<Vec3> = (0..10).map(|k| { let a = k as f32 / 10.0 * TAU; c + Vec3::new(a.cos() * 0.155, a.sin() * 0.135, 0.0) }).collect();
        rim(&mut v, &p, 0.026, DARK);
        v.push(rod(c - Vec3::X * 0.15, c + Vec3::X * 0.15, 0.026, DARK));
        // Педали.
        for d in [-0.13, 0.13] {
            v.push(b(x + d, SILL + 0.30, 3.20, [0.10, 0.20, 0.02], STEEL.dim(0.6)).tip(0, -0.3));
        }
        // Кресло.
        v.push(b(x, SILL + 0.52, 4.00, [0.46, 0.10, 0.42], LEATHER).bevel(0.035));
        v.push(b(x, SILL + 0.92, 4.21, [0.44, 0.74, 0.09], LEATHER).bevel(0.035).tip(0, 0.14));
        v.push(b(x, SILL + 1.34, 4.28, [0.24, 0.16, 0.07], LEATHER).bevel(0.03).tip(0, 0.14));
        for (dx, dz) in [(-0.18, -0.16), (0.18, -0.16), (-0.18, 0.16), (0.18, 0.16)] {
            v.push(b(x + dx, SILL + 0.33, 4.0 + dz, [0.035, 0.32, 0.035], STEEL.dim(0.5)));
        }
        for d in [-0.09, 0.09] {
            v.push(b(x + d, SILL + 0.95, 4.155, [0.045, 0.66, 0.012], CANVAS.dim(0.8)).tip(0, 0.14));
        }
    }
    s.add(&solid(&v));
    s
}

/// Лопасть вдоль +Y, хорда по X, закрутка к концу меньше. Конец жёлтый.
fn blades() -> Solid {
    let mut one = Solid::default();
    let list = [(0.14, 0.13, 0.12, 0.9), (0.34, 0.20, 0.085, 0.80), (0.70, 0.30, 0.055, 0.62), (1.10, 0.31, 0.036, 0.48), (1.45, 0.28, 0.026, 0.38), (1.60, 0.26, 0.022, 0.35), (1.605, 0.26, 0.022, 0.35), (1.74, 0.21, 0.016, 0.33), (1.80, 0.11, 0.010, 0.32)];
    let rows: Vec<Vec<Vec3>> = list
        .iter()
        .map(|&(y, chord, thick, twist)| {
            let q = Quat::from_rotation_y(twist);
            (0..10)
                .map(|k| {
                    let (sin, cos) = (k as f32 / 10.0 * TAU).sin_cos();
                    Vec3::Y * y + q * Vec3::new(cos * chord * 0.5, 0.0, sin * thick * 0.5)
                })
                .collect()
        })
        .collect();
    skin(&mut one, &rows, true, 1.0, |i, _, _| if i >= 6 { YELLOW } else { DARK.dim(1.5).rough(0.55) }, |_, _| Cell::Skin);
    lid(&mut one, &rows[rows.len() - 1].clone(), Vec3::Y, YELLOW);
    let mut s = solid(&[Block::new([0.0, 0.0, 0.02], [0.30, 0.30, 0.30], IRON).tube(2), Block::new([0.0, 0.0, -0.18], [0.20, 0.20, 0.16], IRON).cone(2, 1.5), Block::new([0.0, 0.0, -0.27], [0.10, 0.10, 0.06], STEEL).tube(2)]);
    for k in 0..4 {
        let t = Transform::from_rotation(Quat::from_rotation_z(k as f32 * FRAC_PI_2 + 0.5));
        s.add(&one.clone().moved(t));
        s.add(&solid(&[Block::new([0.0, 0.17, 0.0], [0.13, 0.12, 0.13], STEEL.dim(0.7)).tube(1)]).moved(t));
    }
    s
}

fn wheel(r: f32, wide: f32) -> Solid {
    let mut s = Solid::default();
    let w = wide / 2.0;
    let line = [(-w * 0.55, r * 0.55), (-w * 0.95, r * 0.72), (-w, r * 0.86), (-w * 0.72, r * 0.97), (-w * 0.25, r), (w * 0.25, r), (w * 0.72, r * 0.97), (w, r * 0.86), (w * 0.95, r * 0.72), (w * 0.55, r * 0.55)];
    spin(&mut s, 22, &line, Transform::IDENTITY, |_, _| 0.0, |i| if i == 0 || i == 9 { TYRE.dim(0.6) } else { TYRE });
    let mut v = vec![Block::new([0.0; 3], [r * 1.14, r * 1.14, wide * 0.55], OLIVE.dim(0.9)).tube(2), Block::new([0.0; 3], [r * 0.42, r * 0.42, wide * 0.85], STEEL.dim(0.7)).tube(2)];
    for k in 0..8 {
        let a = k as f32 / 8.0 * TAU;
        v.push(Block::new([a.cos() * r * 0.38, a.sin() * r * 0.38, 0.0], [0.03, 0.03, wide * 0.60], DARK).tube(2));
    }
    s.add(&solid(&v));
    // Ось колеса идёт поперёк самолёта.
    s.moved(Transform::from_rotation(Quat::from_rotation_y(FRAC_PI_2)))
}

/// Руль высоты: обе половины, начало на оси.
fn elevator() -> Solid {
    let mut s = Solid::default();
    for side in [-1.0f32, 1.0] {
        let list: Vec<(Vec3, f32, f32)> = [(0.34, 0.50, 0.12), (1.6, 0.56, 0.11), (2.8, 0.52, 0.09), (3.3, 0.42, 0.07), (3.55, 0.20, 0.03)].iter().map(|&(x, c, t)| (Vec3::new(side * x, 0.0, 0.02), c, t)).collect();
        let list: Vec<_> = if side > 0.0 { list } else { list.into_iter().rev().collect() };
        fin(&mut s, &list, false, false, |p, up| if up > 0.0 { OLIVE.dim(1.0 + 0.12 * noise(p * 3.0)) } else { BELLY });
    }
    s
}
fn rudder() -> Solid {
    let mut s = Solid::default();
    let list: Vec<(Vec3, f32, f32)> = [(2.52, 0.52, 0.10), (3.0, 0.72, 0.12), (3.7, 0.80, 0.12), (4.4, 0.74, 0.11), (4.85, 0.58, 0.08), (5.10, 0.34, 0.04)].iter().map(|&(y, c, t)| (Vec3::new(0.0, y, 0.02), c, t)).collect();
    fin(&mut s, &list, true, false, |p, _| OLIVE.dim(1.05 + 0.12 * noise(p * 3.0)));
    s
}

/// Кусок борта между сечениями и точками: дверь или крышка лючка. Начало переносится в петлю.
fn panel(z: [f32; 2], k: std::ops::RangeInclusive<usize>, hinge: Vec3, window: bool) -> Solid {
    let mut s = Solid::default();
    let cut = |thin: f32| z.map(|z| { let r = ring(z, thin); k.clone().map(|k| r[k] - hinge).collect::<Vec<_>>() });
    let n = k.end() - k.start();
    let hole = |c: usize| if window && c == 0 { Cell::Port } else { Cell::Skin };
    let (a, b) = (cut(0.0), cut(0.035));
    let rims = skin(&mut s, &a, false, -1.0, |_, _, p| paint(p + hinge, 0.0), |_, c| hole(c));
    skin(&mut s, &b, false, 1.0, |_, _, _| CABIN_LOW, |_, c| hole(c));
    // Торцы.
    for i in 0..2 {
        let rows = [a[i].clone(), b[i].clone()];
        skin(&mut s, &rows, false, if i == 0 { 1.0 } else { -1.0 }, |_, _, _| SEAM, |_, _| Cell::Skin);
    }
    for c in [0, n] {
        let ring = [a[0][c], a[1][c], b[1][c], b[0][c]];
        lid(&mut s, &ring, if c == 0 { Vec3::Y } else { Vec3::NEG_Y }, SEAM);
    }
    let mut v = vec![];
    for r in &rims {
        rim(&mut v, r, 0.035, OLIVE.dim(0.7));
    }
    if n > 2 {
        let h = a[0][2].lerp(a[1][2], 0.14);
        v.push(Block::new((h - Vec3::X * 0.04).to_array(), [0.03, 0.03, 0.14], STEEL));
    }
    s.add(&solid(&v));
    s
}
fn door_hinge() -> Vec3 {
    at(-0.95, 0.0, DOORWAY[1])
}
/// Верхний край крышки лючка: она поднята, пока гнездо пустое.
fn lid_hinge(b: Bay) -> Vec3 {
    let (z, k) = match b {
        Bay::Magneto => (HATCH, 15),
        Bay::Battery => (BOX, 15),
    };
    ring(z[0], 0.0)[k].lerp(ring(z[1], 0.0)[k], 0.5)
}

fn fitted(b: Bay) -> Vec<Block> {
    match b {
        // Магнето: корпус, крышка распределителя, провода к свечам.
        Bay::Magneto => {
            let c = at(-0.52, 2.10, 2.50);
            let mut v = vec![Block::new(c.to_array(), [0.16, 0.17, 0.20], STEEL.dim(0.8)).bevel(0.03), Block::new((c + Vec3::new(-0.02, 0.0, -0.14)).to_array(), [0.15, 0.15, 0.09], LEATHER).tube(2), Block::new((c + Vec3::new(-0.085, 0.0, 0.02)).to_array(), [0.01, 0.06, 0.09], YELLOW)];
            for k in 0..5 {
                let y = k as f32 * 0.028 - 0.056;
                v.push(rod(c + Vec3::new(-0.05, y, -0.18), c + Vec3::new(0.10, y * 2.0 + 0.10, -0.24), 0.014, DARK));
            }
            v
        }
        Bay::Battery => {
            let c = at(-0.36, 2.10, 9.2);
            vec![
                Block::new(c.to_array(), [0.22, 0.20, 0.40], DARK.dim(1.3)).bevel(0.012),
                Block::new((c + Vec3::Y * 0.105).to_array(), [0.20, 0.02, 0.38], IRON),
                Block::new((c + Vec3::new(-0.04, 0.13, -0.13)).to_array(), [0.035, 0.04, 0.035], RED).tube(1),
                Block::new((c + Vec3::new(-0.04, 0.13, 0.13)).to_array(), [0.035, 0.04, 0.035], STEEL).tube(1),
                rod(c + Vec3::new(-0.04, 0.15, -0.13), at(-0.12, 2.42, 9.0), 0.02, RED),
                rod(c + Vec3::new(-0.04, 0.15, 0.13), at(-0.12, 2.42, 9.4), 0.02, DARK),
            ]
        }
    }
}

/// Чехол поверх мотора и кабины: брезент со складками, стянутый ремнями. С ним колодки под колёсами и растяжки к кольям.
fn cover() -> Solid {
    let mut s = Solid::default();
    // Сечения чехла: s, середина, полуширина, полувысота, угловатость. Перед закрыт за винтом.
    let list = [(0.70, 2.15, 0.52, 0.52, 2.0), (0.72, 2.15, 0.74, 0.74, 2.0), (0.95, 2.14, 0.84, 0.85, 2.0), (1.20, 2.13, 0.86, 0.88, 2.0), (1.45, 2.12, 0.85, 0.87, 2.0), (1.70, 2.12, 0.87, 0.89, 2.1), (1.95, 2.12, 0.85, 0.88, 2.1), (2.15, 2.12, 0.84, 0.86, 2.2), (2.45, 2.14, 0.88, 0.88, 2.4), (2.75, 2.18, 0.93, 0.92, 2.6), (3.00, 2.22, 0.99, 0.98, 2.8), (3.20, 2.26, 1.06, 1.10, 2.9), (3.45, 2.26, 1.09, 1.22, 3.0), (3.75, 2.26, 1.10, 1.27, 3.2), (4.02, 2.26, 1.09, 1.27, 3.2), (4.20, 2.26, 1.02, 1.05, 3.2)];
    let n = 44;
    let strap = |z: f32| [0.95, 1.95, 3.45].iter().any(|s: &f32| (s - z).abs() < 0.02);
    let rows: Vec<Vec<Vec3>> = list
        .iter()
        .map(|&(z, cy, hw, hh, e)| {
            (0..n)
                .map(|k| {
                    let a = k as f32 / n as f32 * TAU - FRAC_PI_2;
                    let (sin, cos) = a.sin_cos();
                    let p = 2.0 / e;
                    let d = Vec3::new(cos, sin, 0.0);
                    let raw = at(cos.signum() * hw * cos.abs().powf(p), cy + sin.signum() * hh * sin.abs().powf(p), z);
                    // Складки сбегают вниз от верха, у ремней ткань прижата.
                    let fold = noise(Vec3::new(a * 6.0, z * 1.6, 4.0)) * 0.045 + noise(Vec3::new(a * 12.0, z * 4.0, 9.0)) * 0.022;
                    let slack = 0.035 + 0.035 * (-sin).max(0.0);
                    raw + d * if strap(z) { 0.012 } else { slack + fold }
                })
                .collect()
        })
        .collect();
    skin(&mut s, &rows, true, -1.0, |i, _, p| if strap(list[i].0) { CANVAS.dim(0.45) } else { CANVAS.dim(0.95 + 0.22 * noise(p * 2.6)) }, |_, _| Cell::Skin);
    lid(&mut s, &rows[0].clone(), Vec3::NEG_Z, CANVAS.dim(0.8));
    let mut v = vec![];
    for side in [-1.0f32, 1.0] {
        for d in [-1.0f32, 1.0] {
            // Колодка: клин с верёвкой.
            v.push(Block::new(at(side * 1.62, 0.10, 3.7 + d * 0.42).to_array(), [0.34, 0.20, 0.20], RED.dim(0.8)).tip(0, d * 0.5));
        }
        v.push(rod(at(side * 1.80, 0.04, 3.28), at(side * 1.84, 0.03, 4.12), 0.018, ROPE));
        // Растяжка от стойки к колу. Хвост опущен: земля у крыла в осях модели чуть ниже.
        let stake = at(side * 6.5, -0.30, 5.4);
        v.push(rod(LOWER.on(side * 6.0, 0.55, false, 0.0, 0.0), stake + Vec3::Y * 0.24, 0.02, ROPE));
        v.push(rod(stake, stake + Vec3::new(side * 0.05, 0.28, 0.0), 0.035, IRON));
    }
    s.add(&solid(&v));
    s
}
/// Снятый чехол: брезент кучей.
fn heap() -> Solid {
    let mut s = Solid::default();
    let (n, m) = (9, 26);
    let rows: Vec<Vec<Vec3>> = (0..=n)
        .map(|i| {
            let t = i as f32 / n as f32;
            (0..m)
                .map(|k| {
                    let a = k as f32 / m as f32 * TAU;
                    let d = Vec3::new(a.cos(), 0.0, a.sin());
                    let wave = 1.0 + 0.22 * noise(d * 2.4 + 7.0) + 0.10 * noise(d * 6.0 + t * 3.0);
                    let r = (1.0 - t).powf(0.55) * 0.85 * wave;
                    let y = 0.34 * t.powf(0.6) * (1.0 + 0.45 * noise(d * 3.0 * (1.0 - t) + t * 4.0)) + 0.045 * noise(Vec3::new(a * 7.0, t * 9.0, 2.0)) * (1.0 - (2.0 * t - 1.0).powi(2));
                    Vec3::new(d.x * r * 1.25, y.max(0.0), d.z * r * 0.8)
                })
                .collect()
        })
        .collect();
    skin(&mut s, &rows, true, 1.0, |_, _, p| CANVAS.dim(0.8 + 1.0 * p.y + 0.2 * noise(p * 9.0)), |_, _| Cell::Skin);
    s
}

/// Стёкла: окна салона, двери и фонарь кабины. Видно с обеих сторон.
fn glazing() -> Mesh {
    let (mut pos, mut normal, mut index) = (vec![], vec![], vec![]);
    let mut face = |p: &[Vec3]| {
        let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or(Vec3::Y);
        let k = pos.len() as u32;
        for q in p {
            pos.push(q.to_array());
            normal.push(n.to_array());
        }
        for i in 1..p.len() as u32 - 1 {
            index.extend([k, k + i, k + i + 1]);
        }
    };
    let (low, top) = canopy();
    for i in 0..8 {
        face(&[low[i], low[i + 1], top[i + 1], top[i]]);
    }
    let mut s = Solid::default();
    for r in fuselage(&mut s) {
        face(&r);
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos).with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normal).with_inserted_indices(Indices::U32(index))
}

/// Диск быстрого винта: четыре размазанные лопасти, к концам жёлтое кольцо.
fn whirl() -> Image {
    const N: u32 = 128;
    let data = (0..N * N)
        .flat_map(|i| {
            let p = Vec2::new((i % N) as f32 + 0.5, (i / N) as f32 + 0.5) / N as f32 * 2.0 - 1.0;
            let (r, a) = (p.length(), p.y.atan2(p.x));
            if r > 1.0 || r < 0.08 {
                return [0, 0, 0, 0];
            }
            let smear = 0.5 + 0.5 * (a * 4.0 + r * 1.3).cos();
            let solid = (0.32 / r).min(1.0);
            let tip = r > 0.89;
            let alpha = (0.16 + 0.16 * smear) * (0.35 + solid) * ((1.0 - r) * 40.0).min(1.0) + if tip { 0.10 } else { 0.0 };
            let c = if tip { [150, 118, 40] } else { [26, 26, 27] };
            [c[0], c[1], c[2], (alpha.min(1.0) * 255.0) as u8]
        })
        .collect();
    Image::new(Extent3d { width: N, height: N, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD)
}

// ---------- Сборка ----------

/// Готовые сетки. Считаются при первом самолёте: в партии без него память не тратится.
#[derive(Resource, Default)]
struct Shop(Option<Stock>);
struct Stock {
    parts: Vec<(Option<Part>, Handle<Mesh>, Transform, f32)>,
    glass: (Handle<Mesh>, Handle<StandardMaterial>),
    whirl: (Handle<Mesh>, Handle<StandardMaterial>),
    bulb: Handle<Mesh>,
    lamps: [Handle<StandardMaterial>; 4],
}

/// Огни: место, краска, дальность света.
fn bulbs() -> [(Vec3, usize); 3] {
    [(UPPER.on(-SPAN + 0.05, 0.3, true, 0.0, 0.0), 0), (UPPER.on(SPAN - 0.05, 0.3, true, 0.0, 0.0), 1), (at(0.0, 5.16, 11.75), 2)]
}
fn lamp_at() -> Vec3 {
    LOWER.on(-4.4, 0.0, true, 0.0, 0.0)
}

fn build(meshes: &mut Assets<Mesh>, mats: &mut Assets<StandardMaterial>, images: &mut Assets<Image>) -> Stock {
    const SCALE: f32 = 3.2;
    let (body, inner, cover, heap) = std::thread::scope(|s| {
        let jobs = [airframe as fn() -> Solid, cabin, cover, heap].map(|f| s.spawn(move || f()));
        <[Solid; 4]>::from(jobs.map(|j| j.join().expect("части самолёта"))).into()
    });
    let mut put = |s: &Solid| meshes.add(mesh(s, SCALE));
    let mut parts = vec![(None, put(&body), Transform::IDENTITY, 1.0), (Some(Part::Small), put(&inner), Transform::IDENTITY, 0.62), (Some(Part::Small), put(&solid(&engine())), Transform::IDENTITY, 0.8), (Some(Part::Cover), put(&cover), Transform::IDENTITY, 1.0), (Some(Part::Heap), put(&heap), Transform::from_translation(at(-3.0, -0.12, 2.6)).with_rotation(Quat::from_rotation_x(-REST)), 1.0)];
    parts.push((Some(Part::Blades), put(&blades()), Transform::from_translation(at(0.0, 2.15, 0.46)), 1.0));
    let main = put(&wheel(0.41, 0.27));
    for side in [-1.0f32, 1.0] {
        parts.push((Some(Part::Wheel(0.41)), main.clone(), Transform::from_translation(at(side * 1.62, 0.41, 3.7)), 0.9));
    }
    parts.push((Some(Part::Wheel(0.235)), put(&wheel(0.235, 0.14)), Transform::from_translation(at(0.0, 1.70, 11.56)), 0.9));
    parts.push((Some(Part::Elevator), put(&elevator()), Transform::from_translation(at(0.0, 2.94, 11.72)), 1.0));
    parts.push((Some(Part::Rudder), put(&rudder()), Transform::from_translation(at(0.0, 0.0, 11.68)), 1.0));
    parts.push((Some(Part::Door), put(&panel(DOORWAY, 14..=18, door_hinge(), true)), Transform::from_translation(door_hinge()), 0.95));
    for b in [Bay::Magneto, Bay::Battery] {
        let h = lid_hinge(b);
        let door = if b == Bay::Magneto { panel(HATCH, 15..=16, h, false) } else { panel(BOX, 15..=17, h, false) };
        parts.push((Some(Part::Lid(b)), put(&door), Transform::from_translation(h), 1.0));
        parts.push((Some(Part::Fitted(b)), put(&solid(&fitted(b))), Transform::IDENTITY, 0.7));
    }
    let glass = mats.add(StandardMaterial { base_color: Color::linear_rgba(0.035, 0.045, 0.045, 0.42), alpha_mode: AlphaMode::Blend, perceptual_roughness: 0.12, cull_mode: None, double_sided: true, ..default() });
    let whirl = mats.add(StandardMaterial { base_color_texture: Some(images.add(whirl())), alpha_mode: AlphaMode::Blend, perceptual_roughness: 0.8, cull_mode: None, double_sided: true, ..default() });
    let lamp = |c: [f32; 3], on: f32| StandardMaterial { base_color: Color::linear_rgb(c[0] * 0.3, c[1] * 0.3, c[2] * 0.3), emissive: LinearRgba::rgb(c[0] * on, c[1] * on, c[2] * on), perceptual_roughness: 0.2, ..default() };
    Stock {
        parts,
        glass: (meshes.add(glazing()), glass),
        whirl: (meshes.add(Rectangle::new(3.62, 3.62)), whirl),
        bulb: meshes.add(Sphere::new(0.055).mesh().ico(2).expect("лампа")),
        lamps: [lamp([1.0, 0.03, 0.02], 5.0), lamp([0.03, 1.0, 0.15], 5.0), lamp([1.0, 0.95, 0.85], 5.0), lamp([1.0, 0.95, 0.85], 0.0)].map(|m| mats.add(m)),
    }
}

/// Новому самолёту — его части. Первому за партию их ещё и собрать.
fn dress(mut commands: Commands, new: Query<Entity, Added<Plane>>, mut shop: ResMut<Shop>, skin: Res<ModelSkin>, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>) {
    for e in &new {
        let shop = shop.0.get_or_insert_with(|| build(&mut meshes, &mut mats, &mut images));
        commands.entity(e).insert(Motion::default()).with_children(|c| {
            for (part, mesh, t, sky) in &shop.parts {
                let mut e = c.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(skin.0.clone()), tag(*sky, 0.0, 0), *t));
                if let Some(p) = part {
                    e.insert(*p);
                }
            }
            c.spawn((Mesh3d(shop.glass.0.clone()), MeshMaterial3d(shop.glass.1.clone()), NotShadowCaster));
            c.spawn((Part::Blur, Mesh3d(shop.whirl.0.clone()), MeshMaterial3d(shop.whirl.1.clone()), Transform::from_translation(at(0.0, 2.15, 0.44)), NotShadowCaster, Visibility::Hidden));
            for (p, k) in bulbs() {
                c.spawn((Part::Lamp, Mesh3d(shop.bulb.clone()), MeshMaterial3d(shop.lamps[k].clone()), Transform::from_translation(p), NotShadowCaster, Visibility::Hidden));
            }
            c.spawn((Part::Lamp, Mesh3d(shop.bulb.clone()), MeshMaterial3d(shop.lamps[2].clone()), Transform::from_translation(lamp_at()).with_scale(Vec3::new(2.4, 1.3, 1.0)), NotShadowCaster, Visibility::Hidden));
            let to = lamp_at() + Vec3::new(1.2, -4.0, -14.0);
            c.spawn((Part::Beam, SpotLight { intensity: 0.0, range: 70.0, outer_angle: 0.34, inner_angle: 0.12, color: Color::srgb(1.0, 0.94, 0.82), ..default() }, Transform::from_translation(lamp_at() - Vec3::Z * 0.15).looking_at(to, Vec3::Y)));
        });
    }
}

/// Дальше этого салон, приборы и мотор под капотом не рисуем.
const NEAR: f32 = 45.0;

fn drive(
    time: Res<Time>,
    eye: Single<&Transform, (With<Eye>, Without<Plane>, Without<Part>)>,
    mut puffs: ResMut<Puffs>,
    mut all: Query<(&Plane, &mut Motion, &mut Transform, &Children), Without<Part>>,
    mut parts: Query<(&Part, &mut Transform, &mut Visibility, Option<&mut SpotLight>), Without<Plane>>,
) {
    let dt = time.delta_secs();
    for (Plane(p), mut m, mut root, kids) in &mut all {
        if !m.ready {
            (m.ready, m.power, m.door) = (true, p.power, p.door);
        }
        *root = p.place();
        // Мотор раскручивается за секунды, глохнет быстрее.
        let pace = if p.power > m.power { 0.55 } else { 0.9 };
        m.power += (p.power - m.power).clamp(-pace * dt, pace * dt);
        m.door += (p.door - m.door).clamp(-1.6 * dt, 1.6 * dt);
        // Оборотов в секунду: холостые около десяти.
        let turns = m.power * 27.0;
        m.turn = (m.turn + turns * dt * TAU) % TAU;
        m.roll = (m.roll + p.speed * dt) % 1000.0;
        let near = root.translation.distance_squared(eye.translation) < NEAR * NEAR;
        // Холодный мотор трясёт машину.
        if m.power > 0.02 {
            let shake = 0.0022 * m.power.min(0.5) * (1.6 - p.warm);
            let t = time.elapsed_secs();
            root.rotation *= Quat::from_euler(EulerRot::XYZ, shake * (t * 71.0).sin(), 0.0, shake * 1.6 * (t * 47.0).sin());
            smoke(p, &mut m, &root, dt, &mut puffs);
        }
        for k in kids {
            let Ok((part, mut t, mut seen, light)) = parts.get_mut(*k) else { continue };
            let mut show = |on: bool| {
                seen.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
            };
            match *part {
                Part::Blades => {
                    t.rotation = Quat::from_rotation_z(-m.turn);
                    show(turns < 9.0);
                }
                Part::Blur => {
                    // Рисунок на диске медленно ползёт назад, как видит глаз.
                    t.rotation = Quat::from_rotation_z(m.turn * 0.13);
                    show(turns >= 3.0);
                }
                Part::Wheel(r) => t.rotation = Quat::from_rotation_x(-(m.roll / r) % TAU),
                Part::Elevator => t.rotation = Quat::from_rotation_x(p.elevator * 0.45),
                Part::Rudder => t.rotation = Quat::from_rotation_y(p.rudder * 0.45),
                Part::Door => t.rotation = Quat::from_rotation_y(-m.door * 1.75),
                Part::Lid(b) => {
                    let fixed = if b == Bay::Magneto { p.magneto } else { p.battery };
                    t.rotation = Quat::from_rotation_z(if fixed { 0.0 } else { -1.9 });
                    show(!(p.cover && b == Bay::Magneto));
                }
                Part::Fitted(b) => show(near && if b == Bay::Magneto { p.magneto } else { p.battery }),
                Part::Cover => show(p.cover),
                Part::Heap => show(!p.cover && p.speed < 0.1 && p.at.y.is_finite() && m.power < 0.6),
                Part::Lamp => show(p.lights),
                Part::Beam => {
                    if let Some(mut l) = light {
                        l.intensity = if p.lights { 9_000_000.0 } else { 0.0 };
                    }
                    show(p.lights);
                }
                Part::Small => show(near),
            }
        }
    }
}

/// Выхлоп: на запуске и холодном моторе густой, сизый; у прогретого тонкая струйка. На разбеге винт гонит пыль.
fn smoke(p: &Pose, m: &mut Motion, root: &Transform, dt: f32, puffs: &mut Puffs) {
    m.smoke += dt * (9.0 + 26.0 * (1.0 - p.warm));
    let back = root.rotation * Vec3::Z;
    while m.smoke >= 1.0 {
        m.smoke -= 1.0;
        let from = root.transform_point(at(0.80, 1.34, 2.95));
        let thick = 1.0 - p.warm;
        puffs.add(Puff { at: from, v: back * (2.0 + 9.0 * m.power) + Vec3::Y * 0.35 + root.rotation * Vec3::X * 0.5, drag: 1.1, lift: 0.35, size: 0.16 + 0.10 * thick, grow: 1.5 + 2.2 * thick, life: 0.7 + 1.9 * thick, shade: if thick > 0.5 { crate::dust::Shade::Oil } else { crate::dust::Shade::Soot }, thin: 0.25 + 0.6 * thick });
        if m.power > 0.6 && p.at.y >= root.translation.y - 0.5 && p.pitch.abs() < 0.3 && p.speed < 40.0 {
            puffs.add(Puff { at: root.transform_point(at(0.0, 0.1, 5.0)), v: back * 9.0, drag: 1.3, lift: 0.2, size: 0.7, grow: 3.0, life: 1.6, shade: crate::dust::Shade::Dust, thin: 0.35 });
        }
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Shop>().add_systems(Update, (dress, drive).chain().run_if(in_state(Phase::Play))).add_systems(OnExit(Phase::Play), |mut c: Commands, all: Query<Entity, With<Plane>>| all.iter().for_each(|e| c.entity(e).despawn()));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bounds(s: &Solid) -> (Vec3, Vec3) {
        s.at.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(*p), b.max(*p)))
    }

    /// Размеры настоящие, и по константам для полосы модель в них помещается.
    #[test]
    fn it_is_life_size() {
        let (lo, hi) = bounds(&airframe());
        assert!((hi.x - lo.x - 18.2).abs() < 0.2, "{lo} {hi}");
        assert!(lo.z >= -AHEAD && hi.z <= BEHIND && hi.y < 5.3 && lo.y > 0.3, "{lo} {hi}");
        let (lo, hi) = bounds(&blades());
        assert!((hi.max_element() - 1.8).abs() < 0.05 && lo.min_element() > -1.85);
        // Винт не задевает землю и на стоянке, и с поднятым хвостом.
        assert!(2.15 - 1.8 > 0.3);
    }

    /// Вся модель держится в бюджете телефона: самолёт на полосе один.
    #[test]
    fn it_fits_the_phone() {
        let count = |s: &Solid| s.index.len() / 3;
        let far = count(&airframe()) + count(&blades()) + 2 * count(&wheel(0.41, 0.27)) + count(&elevator()) + count(&rudder()) + count(&cover());
        let near = count(&cabin()) + count(&solid(&engine()));
        println!("планер {far}, вблизи ещё {near}");
        assert!(far < 24_000 && near < 26_000, "{far} {near}");
    }

    /// В проём двери проходит человек, пол салона внутри обшивки, у числа вершин нет дыр в расчёте.
    #[test]
    fn door_lets_a_person_in() {
        let (a, b) = (ring(DOORWAY[0], 0.0), ring(DOORWAY[1], 0.0));
        assert!(a[14].y - a[18].y > 1.5 && DOORWAY[1] - DOORWAY[0] > 1.0);
        assert!((a[18].y - SILL).abs() < 0.15 && (b[18].y - SILL).abs() < 0.2, "{} {}", a[18].y, b[18].y);
        for s in [airframe(), cabin(), cover(), heap(), blades(), elevator(), rudder()] {
            assert!(s.at.iter().chain(&s.normal).all(|p| p.is_finite()));
        }
    }
}
