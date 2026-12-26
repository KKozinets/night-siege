//! Кисть живого человека со скелетом: одна сетка от предплечья до ногтей, пальцы гнутся в суставах.
//! Оси как у `figure`: рука висит вниз, пальцы по −Y, большой палец на −Z, ладонь к телу. Всё ниже — для правой, левая отражена по X.
//! Пальцы сами обхватывают рукоять (`Pose::around`): сгибаются, пока не упрутся в неё или в ладонь.
use crate::{
    sculpt::Lumps,
    shapes::{Ink, Solid, Stuff},
};
use bevy::{
    mesh::{Mesh, VertexAttributeValues},
    prelude::*,
};
use std::f32::consts::FRAC_PI_2;

/// Запястье и середина рукояти, зажатой в ладони.
pub const WRIST: Vec3 = Vec3::new(0.0, -0.212, 0.0);
pub const PALM: Vec3 = Vec3::new(-0.027, -0.3175, 0.0);
/// Где кончается мякоть ладони: на столько от середины кисти до того, что в ней зажато.
const SKIN: f32 = 0.0135;

/// Основания пальцев от указательного к мизинцу, длины трёх звеньев и толщина у основания.
const KNUCKLE: [[f32; 3]; 4] = [[0.003, -0.3165, -0.0315], [0.005, -0.3215, -0.0095], [0.004, -0.3170, 0.0120], [0.000, -0.3080, 0.0318]];
const LONG: [[f32; 3]; 4] = [[0.043, 0.026, 0.0190], [0.048, 0.030, 0.0200], [0.044, 0.028, 0.0195], [0.034, 0.021, 0.0175]];
const THICK: [f32; 4] = [1.0, 1.02, 0.97, 0.86];
/// Радиусы у трёх суставов и на кончике.
const ROUND: [f32; 4] = [0.0102, 0.0091, 0.0082, 0.0073];
/// Большой палец: где сидит на запястье, длины и радиусы.
const ROOT: Vec3 = Vec3::new(-0.007, -0.238, -0.021);
const THUMB: [f32; 3] = [0.046, 0.034, 0.025];
const BROAD: [f32; 4] = [0.0135, 0.0112, 0.0102, 0.0086];

/// Косточек в скелете: предплечье, ладонь, по три на палец, три у большого.
pub const BONES: usize = 17;
/// Чисел в позе: по три сгиба и разводу на палец, пять у большого.
pub const ANGLES: usize = 21;

/// Поза пальцев, радианы. Для каждого из четырёх: сгиб в трёх суставах и развод в сторону большого.
/// У большого: насколько отведён от ладони, насколько заведён поперёк неё, разворот подушечки, сгиб двух суставов.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose(pub [f32; ANGLES]);
impl Pose {
    pub const fn new(f: [[f32; 4]; 4], t: [f32; 5]) -> Self {
        let mut a = [0.0; ANGLES];
        let mut k = 0;
        while k < 16 {
            a[k] = f[k / 4][k % 4];
            k += 1;
        }
        while k < ANGLES {
            a[k] = t[k - 16];
            k += 1;
        }
        Pose(a)
    }
    fn finger(&self, k: usize) -> [f32; 4] {
        std::array::from_fn(|j| self.0[k * 4 + j])
    }
    fn thumb(&self) -> [f32; 5] {
        std::array::from_fn(|j| self.0[16 + j])
    }
    fn set_finger(&mut self, k: usize, a: [f32; 4]) {
        self.0[k * 4..k * 4 + 4].copy_from_slice(&a);
    }
    pub fn with_thumb(mut self, a: [f32; 5]) -> Self {
        self.0[16..].copy_from_slice(&a);
        self
    }
    /// Указательный отдельно: вдоль рамы или на спуске.
    pub fn with_index(mut self, a: [f32; 4]) -> Self {
        self.set_finger(0, a);
        self
    }
    pub fn mix(self, o: Pose, k: f32) -> Pose {
        Pose(std::array::from_fn(|i| self.0[i] + (o.0[i] - self.0[i]) * k))
    }
    /// Свободная рука: 0,35 — раскрытая ладонь, 0,9 — расслаблена, 2 — кулак.
    pub fn curl(c: f32) -> Pose {
        let c = if c < 0.9 { (c - 0.35) / 0.55 } else { 1.0 + (c - 0.9) / 1.1 };
        if c < 1.0 { OPEN.mix(LOOSE, c.max(0.0)) } else { LOOSE.mix(FIST, (c - 1.0).min(1.0)) }
    }
    /// Пальцы обхватили рукоять с таким сечением: полутолщина поперёк ладони, полуширина вдоль пальцев, скругление.
    /// Середина рукояти там, куда её кладёт `seat`.
    /// Счёт небыстрый, поэтому каждое сечение считается один раз.
    pub fn around(half: Vec2, round: f32) -> Pose {
        static KNOWN: std::sync::Mutex<Vec<([i32; 3], Pose)>> = std::sync::Mutex::new(vec![]);
        let key = [half.x, half.y, round].map(|v| (v * 2000.0).round() as i32);
        let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(k) = known.iter().find(|k| k.0 == key) {
            return k.1;
        }
        let pose = Pose::wrap(half, round);
        known.push((key, pose));
        pose
    }
    fn wrap(half: Vec2, round: f32) -> Pose {
        let c = seat(half.x).truncate();
        let bar = |p: Vec2| {
            let q = (p - c).abs() - half + Vec2::splat(round);
            q.max(Vec2::ZERO).length() + q.max_element().min(0.0) - round
        };
        // Ладонь тоже не пускает: у тонкой рукояти кончики пальцев ложатся на неё.
        let flesh = |p: Vec2, r: f32| p.y > -0.306 && p.x > -SKIN - r + 0.0025;
        let mut pose = LOOSE;
        for k in 0..4 {
            let mut a = [0.05, 0.05, 0.05, [0.10, 0.02, -0.05, -0.14][k]];
            let r: [f32; 4] = ROUND.map(|r| r * THICK[k]);
            let free = |a: [f32; 4]| {
                let j = chain(k, a);
                (0..3).all(|n| (0..=4).all(|t| {
                    let x = t as f32 / 4.0;
                    let p = j[n].lerp(j[n + 1], x).truncate();
                    let r = r[n] + (r[n + 1] - r[n]) * x;
                    bar(p) > r - 0.0012 && (n == 0 || !flesh(p, r))
                }))
            };
            let mut held = [false; 3];
            const MOST: [f32; 3] = [1.55, 1.85, 1.15];
            for _ in 0..200 {
                for j in 0..3 {
                    let mut b = a;
                    b[j] += [0.010, 0.013, 0.008][j];
                    if held[j] || b[j] > MOST[j] || !free(b) {
                        held[j] = true;
                        continue;
                    }
                    a = b;
                }
            }
            pose.set_finger(k, a);
        }
        let wide = ((half.x - 0.010) / 0.020).clamp(0.0, 1.0);
        pose.press(half, round, [0.66 + 0.16 * wide, 1.05 - 0.10 * wide, 0.60, 0.60 - 0.22 * wide, 0.70 - 0.30 * wide])
    }
    /// Большой ложится поверх рукояти и пальцев: ищем позу поближе к calm, где он касается их подушечкой и ничего не протыкает.
    pub fn press(self, half: Vec2, round: f32, calm: [f32; 5]) -> Pose {
        let c = seat(half.x).truncate();
        let bar = |p: Vec2| {
            let q = (p - c).abs() - half + Vec2::splat(round);
            q.max(Vec2::ZERO).length() + q.max_element().min(0.0) - round
        };
        let pose = self;
        let rods: Vec<(Vec3, Vec3, f32)> = (0..4).flat_map(|k| { let j = chain(k, pose.finger(k)); [0, 1, 2].map(|n| (j[n], j[n + 1], (ROUND[n] + ROUND[n + 1]) * 0.5 * THICK[k])) }).collect();
        let gap = |p: Vec3| rods.iter().fold(bar(p.truncate()), |d, (a, b, r)| { let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0); d.min(p.distance(a.lerp(*b, t)) - r) });
        let cost = |a: &[f32; 5]| {
            let (j, q) = (thumb_chain(*a), thumb_turns(*a));
            let mut c = 0.0;
            for n in 1..3 {
                for t in 0..=4 {
                    let t = t as f32 / 4.0;
                    let d = gap(j[n].lerp(j[n + 1], t)) - (BROAD[n] + (BROAD[n + 1] - BROAD[n]) * t);
                    c += (-d).max(0.0).powi(2) * 9.0;
                }
            }
            let pad = j[2].lerp(j[3], 0.65) + q[2] * Vec3::NEG_X * BROAD[3];
            c + gap(pad).powi(2) + a.iter().zip(&calm).map(|(a, b)| (a - b).powi(2)).sum::<f32>() * 6e-6
        };
        let (mut best, mut step) = (calm, 0.24f32);
        let mut low = cost(&best);
        while step > 0.004 {
            let was = low;
            for n in 0..5 {
                for d in [-step, step] {
                    let mut a = best;
                    a[n] = (a[n] + d).clamp([0.30, 0.20, 0.0, -0.15, 0.0][n], [1.05, 1.45, 1.10, 1.0, 1.30][n]);
                    let c = cost(&a);
                    if c < low {
                        (best, low) = (a, c);
                    }
                }
            }
            if low >= was {
                step *= 0.6;
            }
        }
        pose.with_thumb(best)
    }
}
impl From<f32> for Pose {
    fn from(c: f32) -> Pose {
        Pose::curl(c)
    }
}

pub const OPEN: Pose = Pose::new([[0.10, 0.16, 0.10, 0.13], [0.06, 0.14, 0.10, 0.03], [0.09, 0.17, 0.12, -0.07], [0.14, 0.22, 0.14, -0.20]], [0.72, 0.35, 0.35, 0.10, 0.05]);
pub const LOOSE: Pose = Pose::new([[0.38, 0.52, 0.30, 0.07], [0.48, 0.60, 0.34, 0.01], [0.56, 0.66, 0.38, -0.04], [0.60, 0.68, 0.40, -0.12]], [0.60, 0.62, 0.40, 0.28, 0.25]);
pub const FIST: Pose = Pose::new([[1.46, 1.78, 1.00, 0.06], [1.50, 1.80, 1.02, 0.01], [1.50, 1.80, 1.04, -0.04], [1.46, 1.78, 1.05, -0.10]], [0.99, 1.45, 0.90, 0.88, 0.71]);
/// Щепоть: указательный и большой сошлись кончиками, остальные подобраны.
pub const PINCH: Pose = Pose::new([[0.78, 0.86, 0.42, 0.02], [1.02, 1.12, 0.55, 0.0], [1.18, 1.28, 0.62, -0.03], [1.25, 1.34, 0.66, -0.08]], [0.80, 1.02, 0.60, 0.22, 0.32]);
/// Что держат щепотью, в осях правой кисти.
pub fn pinched() -> Vec3 {
    let (f, t) = (chain(0, PINCH.finger(0)), thumb_chain(PINCH.thumb()));
    (f[3] + t[3]) * 0.5
}
/// В этой позе кисть вылеплена: до кулака и до раскрытой ладони от неё одинаково недалеко.
const BIND: Pose = Pose::new([[0.62, 0.80, 0.45, 0.34], [0.64, 0.82, 0.46, 0.10], [0.66, 0.84, 0.47, -0.13], [0.68, 0.84, 0.48, -0.42]], [0.72, 0.62, 0.45, 0.32, 0.36]);

/// Куда ложится середина рукояти такой полутолщины, чтобы она легла на ладонь.
pub fn seat(half: f32) -> Vec3 {
    Vec3::new(-SKIN - half, PALM.y + 0.25 * (half - 0.0135).max(0.0), 0.0)
}

/// Повороты звеньев пальца: −Y звена смотрит к кончику, сгиб — к ладони.
fn turns(k: usize, a: [f32; 4]) -> [Quat; 3] {
    // Согнутые пальцы сходятся к середине ладони, раскрытые веером.
    let tilt = [0.10, 0.02, -0.07, -0.17][k];
    let base = Quat::from_rotation_y(tilt) * Quat::from_rotation_x(a[3] * (1.0 - 0.75 * (a[0] / FRAC_PI_2).clamp(0.0, 1.0)));
    let one = base * Quat::from_rotation_z(-a[0]);
    let two = one * Quat::from_rotation_z(-a[1]);
    [one, two, two * Quat::from_rotation_z(-a[2])]
}
/// Суставы пальца от основания до кончика.
fn chain(k: usize, a: [f32; 4]) -> [Vec3; 4] {
    let q = turns(k, a);
    let mut p = [Vec3::from(KNUCKLE[k]); 4];
    for j in 0..3 {
        p[j + 1] = p[j] + q[j] * Vec3::NEG_Y * LONG[k][j];
    }
    p
}
/// Повороты трёх звеньев большого пальца: −Y к кончику, −X — подушечка.
fn thumb_turns([off, cross, roll, one, two]: [f32; 5]) -> [Quat; 3] {
    let (sc, cc) = cross.sin_cos();
    let out = Vec3::new(-sc, 0.0, -cc);
    let way = (Vec3::NEG_Y * off.cos() + out * off.sin()).normalize();
    let pad = Vec3::new(-cc, 0.0, sc) * roll.cos() - out * roll.sin();
    let pad = (pad - way * pad.dot(way)).normalize();
    let (x, y) = (-pad, -way);
    let a = Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y)));
    let b = a * Quat::from_rotation_z(-one);
    [a, b, b * Quat::from_rotation_z(-two)]
}
fn thumb_chain(a: [f32; 5]) -> [Vec3; 4] {
    let q = thumb_turns(a);
    let mut p = [ROOT; 4];
    for j in 0..3 {
        p[j + 1] = p[j] + q[j] * Vec3::NEG_Y * THUMB[j];
    }
    p
}

/// Где косточки в этой позе, оси правой кисти. bend — поворот предплечья относительно кисти.
fn bones(p: &Pose, bend: Quat) -> [Transform; BONES] {
    let mut b = [Transform::IDENTITY; BONES];
    b[0] = Transform::from_translation(WRIST).with_rotation(bend);
    b[1] = Transform::from_translation(WRIST);
    for k in 0..4 {
        let (at, q) = (chain(k, p.finger(k)), turns(k, p.finger(k)));
        for j in 0..3 {
            b[2 + k * 3 + j] = Transform::from_translation(at[j]).with_rotation(q[j]);
        }
    }
    let (at, q) = (thumb_chain(p.thumb()), thumb_turns(p.thumb()));
    for j in 0..3 {
        b[14 + j] = Transform::from_translation(at[j]).with_rotation(q[j]);
    }
    b
}
/// Отражение для левой: поворот по-прежнему поворот.
fn mirror(t: Transform) -> Transform {
    let (v, q) = (t.translation, t.rotation);
    Transform::from_xyz(-v.x, v.y, v.z).with_rotation(Quat::from_xyzw(q.x, -q.y, -q.z, q.w))
}
/// Косточки кисти k (0 — левая) в её осях.
pub fn skeleton(k: usize, p: &Pose, bend: Quat) -> [Transform; BONES] {
    if k == 1 { bones(p, bend) } else { bones(p, Quat::from_xyzw(bend.x, -bend.y, -bend.z, bend.w)).map(mirror) }
}
/// Обратные места косточек вылепленной кисти.
pub fn rest_bones(k: usize) -> Vec<Mat4> {
    skeleton(k, &BIND, Quat::IDENTITY).map(|t| t.to_matrix().inverse()).to_vec()
}

const HIDE: Ink = Ink::new([0.052, 0.036, 0.026], Stuff::Rubber).rough(0.66);
const SEAM: Ink = Ink::new([0.026, 0.019, 0.015], Stuff::Cloth);
const TRIM: Ink = Ink::new([0.034, 0.024, 0.018], Stuff::Rubber).rough(0.72);

/// На какой доле первого звена кончается перчатка.
const CUT: f32 = 0.54;

/// Как одета и какого цвета кисть.
#[derive(Clone, Copy)]
pub struct Look {
    pub skin: Ink,
    /// Перчатки без пальцев.
    pub glove: bool,
    /// Голая рука до локтя.
    pub bare: bool,
}

/// Лепит кисть в позе p. Комки отростков: 1–4 пальцы, 5 большой.
pub fn sculpt(l: &mut Lumps, k: usize, p: &Pose, look: Look) {
    let s = if k == 0 { -1.0 } else { 1.0 };
    let at = |v: Vec3| [v.x * s, v.y, v.z];
    let turn = |q: Quat| if s < 0.0 { Quat::from_xyzw(q.x, -q.y, -q.z, q.w) } else { q };
    let skin = look.skin;
    let tone = |r: f32, g: f32, b: f32| Ink { color: [skin.color[0] * r, skin.color[1] * g, skin.color[2] * b], ..skin };
    // Подушечки и суставы румянее, тыльная сторона смуглее.
    let (pink, warm) = (tone(1.04, 0.86, 0.80), tone(0.96, 0.80, 0.74));
    let rim = tone(0.80, 0.66, 0.60);
    l.web = 0.007;
    l.limb = 0;
    let v = |x: f32, y: f32, z: f32| [x * s, y, z];
    let knuckle = KNUCKLE.map(Vec3::from);

    // Запястье плоское, к предплечью шире.
    for z in [-0.0125, 0.0, 0.0125] {
        l.rod(v(0.0, -0.176, z * 1.15), v(0.0005, -0.238, z), 0.0205 - z.abs() * 0.25, 0.0172 - z.abs() * 0.25, 0.012, skin);
    }
    // Косточка на запястье со стороны мизинца.
    l.ball(v(0.0115, -0.200, 0.0185), [0.0075, 0.0095, 0.0080], 0.010, skin);
    // Пястные кости веером и мякоть между ними.
    for (n, c) in knuckle.iter().enumerate() {
        let from = Vec3::new(0.001, -0.232, [-0.0125, -0.0040, 0.0050, 0.0125][n]);
        l.rod(at(from), at(*c + Vec3::new(-0.0035, 0.004, 0.0)), 0.0125, 0.0112 * THICK[n], 0.012, skin);
    }
    l.slab(v(-0.0015, -0.279, 0.0005), [0.0100, 0.040, 0.0335], 0.0095, 0.012, skin);
    // Подушка под мизинцем и валик у основания пальцев.
    l.ball(v(-0.0075, -0.266, 0.0235), [0.0115, 0.034, 0.0135], 0.012, skin);
    for c in &knuckle {
        l.ball(at(*c + Vec3::new(-0.0095, 0.0095, 0.0)), [0.0072, 0.0098, 0.0105], 0.008, skin);
    }
    // Перепонка между большим и указательным.
    let t = thumb_chain(p.thumb());
    l.rod(at(ROOT.lerp(t[1], 0.55)), at(knuckle[0] + Vec3::new(-0.003, 0.028, 0.002)), 0.0075, 0.0080, 0.013, skin);
    // Костяшки и сухожилия к ним.
    for (n, c) in knuckle.iter().enumerate() {
        l.ball(at(*c + Vec3::new(0.0045, 0.0015, 0.0)), [0.0082, 0.0095, 0.0085 * THICK[n]], 0.007, skin);
        l.rod(v(0.0125, -0.246, c.z * 0.42), at(*c + Vec3::new(0.0085, 0.010, 0.0)), 0.0022, 0.0030, 0.0075, skin);
    }

    // Пальцы
    for n in 0..4 {
        l.limb = n as u8 + 1;
        let (j, q) = (chain(n, p.finger(n)), turns(n, p.finger(n)));
        let r = ROUND.map(|r| r * THICK[n]);
        let on = |b: usize, x: f32, y: f32, z: f32| at(j[b] + q[b] * Vec3::new(x, -y, z));
        let long = LONG[n];
        // Начинается глубже костяшки, чтобы сплавиться с ладонью.
        l.rod(at(j[0] + q[0] * Vec3::Y * 0.004), at(j[1]), r[0], r[1], 0.0, skin);
        l.rod(at(j[1]), at(j[2]), r[1], r[2], 0.004, skin);
        l.rod(at(j[2]), at(j[3] - q[2] * Vec3::NEG_Y * 0.004), r[2] * 0.98, r[3], 0.004, skin);
        // Мякоть с внутренней стороны звеньев, между ними складки.
        l.ball(on(0, -0.0032, long[0] * 0.50, 0.0), [r[0] * 0.82, long[0] * 0.42, r[0] * 0.92], 0.006, skin);
        l.ball(on(1, -0.0030, long[1] * 0.50, 0.0), [r[1] * 0.84, long[1] * 0.46, r[1] * 0.95], 0.006, skin);
        l.ball(on(2, -0.0022, long[2] * 0.62, 0.0), [r[3] * 0.92, long[2] * 0.50, r[3] * 0.98], 0.004, pink);
        for b in 1..3 {
            let half = (q[b - 1] * Vec3::X + q[b] * Vec3::X).normalize();
            // Сустав чуть шире самого звена, на тыльной стороне складки кожи.
            l.ball(at(j[b] + half * r[b] * 0.10), [r[b] * 0.99, r[b] * 1.10, r[b] * 1.02], 0.006, skin);
            let back = |d: f32| at(j[b] + half * r[b] * 1.12 + (q[b - 1] * Vec3::NEG_Y + q[b] * Vec3::NEG_Y).normalize() * d);
            l.dye(back(0.0), [0.0024, 0.0062, r[b] * 0.72], warm).face(turn(q[b - 1].slerp(q[b], 0.5)));
            for d in [-0.0030, 0.0, 0.0030] {
                l.dye(back(d), [0.0030, 0.00050, r[b] * 0.60], tone(0.72, 0.60, 0.56)).face(turn(q[b - 1].slerp(q[b], 0.5)));
            }
        }
        // Валик вокруг ногтя, саму пластинку кладёт `nail`.
        let nr = r[3];
        l.ball(on(2, nr * 0.72, long[2] * 0.66, 0.0), [nr * 0.36, long[2] * 0.36, nr * 0.82], 0.002, skin).face(turn(q[2]));
        l.dye(on(2, nr * 1.05, long[2] * 0.70, 0.0), [nr * 0.70, long[2] * 0.44, nr * 0.92], rim).face(turn(q[2]));
        if look.glove {
            // Перчатка кончается на середине первого звена, край подшит.
            let edge = long[0] * CUT;
            l.dye(on(0, 0.0, edge * 0.5 - 0.012, 0.0), [0.030, edge * 0.5 + 0.0127, 0.030], HIDE).flat().face(turn(q[0]));
        }
    }

    // Большой палец
    l.limb = 5;
    let q = thumb_turns(p.thumb());
    let on = |b: usize, x: f32, y: f32, z: f32| at(t[b] + q[b] * Vec3::new(x, -y, z));
    l.rod(at(ROOT), at(t[1]), BROAD[0], BROAD[1], 0.0, skin);
    // Возвышение большого пальца.
    l.ball(on(0, -0.0045, THUMB[0] * 0.42, 0.003), [0.0135, 0.0265, 0.0165], 0.010, skin).face(turn(q[0]));
    l.rod(at(t[1]), at(t[2]), BROAD[1], BROAD[2], 0.004, skin);
    l.ball(at(t[1] + (q[0] * Vec3::X + q[1] * Vec3::X).normalize() * 0.0022), [0.0116; 3], 0.004, skin);
    l.rod(at(t[2]), on(2, 0.0, THUMB[2] - 0.004, 0.0), BROAD[2], BROAD[3], 0.004, skin);
    l.ball(on(2, -0.0030, THUMB[2] * 0.58, 0.0), [BROAD[3] * 0.90, THUMB[2] * 0.50, BROAD[3] * 1.06], 0.004, pink).face(turn(q[2]));
    l.ball(on(1, -0.0030, THUMB[1] * 0.50, 0.0), [BROAD[2] * 0.80, THUMB[1] * 0.36, BROAD[2] * 0.92], 0.004, skin).face(turn(q[1]));
    let half = (q[1] * Vec3::X + q[2] * Vec3::X).normalize();
    let mid = q[1].slerp(q[2], 0.5);
    l.ball(at(t[2] + half * 0.0016), [0.0104, 0.0106, 0.0110], 0.004, skin).face(turn(mid));
    l.dye(at(t[2] + half * 0.0118), [0.0026, 0.0066, 0.0076], warm).face(turn(mid));
    for d in [-0.0034, 0.0, 0.0034] {
        l.dye(at(t[2] + half * 0.0118 + mid * Vec3::NEG_Y * d), [0.0034, 0.00055, 0.0064], tone(0.72, 0.60, 0.56)).face(turn(mid));
    }
    let nr = BROAD[3];
    l.ball(on(2, nr * 0.72, THUMB[2] * 0.62, 0.0), [nr * 0.36, THUMB[2] * 0.36, nr * 0.92], 0.002, skin).face(turn(q[2]));
    l.dye(on(2, nr * 1.05, THUMB[2] * 0.68, 0.0), [nr * 0.70, THUMB[2] * 0.43, nr * 1.0], rim).face(turn(q[2]));
    if look.glove {
        let edge = THUMB[1] * CUT;
        l.dye(at(ROOT.lerp(t[1], 0.5)), [0.03, 0.030, 0.03], HIDE).flat().face(turn(q[0]));
        l.dye(on(1, 0.0, edge * 0.5 - 0.012, 0.0), [0.030, edge * 0.5 + 0.0127, 0.030], HIDE).flat().face(turn(q[1]));
    }

    l.limb = 0;
    if look.bare {
        // Предплечье до рукава: к запястью уже и площе.
        for z in [-0.012, 0.0, 0.012] {
            l.rod(v(0.0, -0.186, z), v(0.001, -0.105, z * 1.2 + 0.002), 0.0195 - z.abs() * 0.2, 0.0265 - z.abs() * 0.3, 0.012, skin);
        }
        // Сухожилия с ладонной стороны.
        for z in [-0.004, 0.005] {
            l.rod(v(-0.0165, -0.216, z), v(-0.0215, -0.150, z), 0.0024, 0.0020, 0.006, skin);
        }
    }
    // Перчатка на ладони: манжета с ремешком, швы вдоль пястных костей.
    l.limb = 0;
    if look.glove {
        l.dye_slab(v(0.0, -0.272, 0.0), [0.05, 0.0625, 0.06], HIDE);
        // Манжета толще кожи и облегает запястье.
        for z in [-0.0125, 0.0, 0.0125] {
            l.rod(v(0.0, -0.2185, z * 1.05), v(0.0004, -0.2370, z), 0.0216 - z.abs() * 0.25, 0.0194 - z.abs() * 0.25, 0.010, HIDE);
        }
        l.dye_slab(v(0.0, -0.150, 0.0), [0.06, 0.0595, 0.06], skin);
        for n in 0..3 {
            let mid = |f: fn(Vec3) -> Vec3| f((knuckle[n] + knuckle[n + 1]) * 0.5);
            l.dye(at(mid(|c| c + Vec3::new(0.012, 0.030, 0.0))), [0.012, 0.030, 0.0007], SEAM);
        }
        // Мягкая накладка на костяшках.
        for (n, c) in knuckle.iter().enumerate() {
            l.ball(at(*c + Vec3::new(0.0088, 0.0045, 0.0)), [0.0046, 0.0125, 0.0092 * THICK[n]], 0.0016, TRIM);
        }
        l.slab(v(0.0165, -0.2245, 0.004), [0.0035, 0.0062, 0.0125], 0.002, 0.0006, HIDE);
    }
}

/// Готовая сетка кисти k и к каким косточкам привязана каждая точка.
pub fn model(k: usize, look: Look, step: f32) -> (Solid, Vec<([u16; 4], [f32; 4])>) {
    let mut l = Lumps::new(3.0 + k as f32);
    l.crisp = true;
    sculpt(&mut l, k, &BIND, look);
    let mut solid = l.mesh(step).parted();
    let bind = Binding::new(&l, k);
    let mut skin: Vec<_> = solid.at.iter().map(|p| bind.at(*p)).collect();
    let s = bind.side;
    let flip = |v: Vec3| Vec3::new(v.x * s, v.y, v.z);
    // Мелочь, которой сетка комков не хватает: ногти и подшитые края перчатки.
    for n in 0..5usize {
        let (at, turn, r, long) = if n < 4 { let f = &bind.fingers[n]; (f.0, f.1, ROUND[3] * THICK[n], LONG[n]) } else { (bind.thumb.0, bind.thumb.1, BROAD[3] * 1.06, THUMB) };
        nail(&mut solid, &l, look.skin, |v| flip(at[2] + turn[2] * v), |v| flip(turn[2] * v), r, long[2]);
        skin.resize(solid.at.len(), ([(if n < 4 { 4 + n * 3 } else { 16 }) as u16, 0, 0, 0], [1.0, 0.0, 0.0, 0.0]));
        if look.glove {
            let b = usize::from(n == 4);
            hem(&mut solid, &l, flip(at[b] + turn[b] * Vec3::NEG_Y * long[b] * CUT), flip(turn[b] * Vec3::Y).normalize(), 0.0011);
        }
        skin.extend(solid.at[skin.len()..].iter().map(|p| bind.at(*p)));
    }
    if look.glove {
        hem(&mut solid, &l, flip(Vec3::new(0.0, -0.2115, 0.0)), Vec3::Y, 0.0016);
        skin.extend(solid.at[skin.len()..].iter().map(|p| bind.at(*p)));
    }
    (solid, skin)
}
/// Ноготь: выпуклая пластинка с лункой у корня и светлым краем. place — из осей последнего звена в оси кисти.
fn nail(o: &mut Solid, l: &Lumps, skin: Ink, place: impl Fn(Vec3) -> Vec3, turn: impl Fn(Vec3) -> Vec3, r: f32, long: f32) {
    const N: usize = 8;
    let tone = |m: [f32; 3]| Ink { color: std::array::from_fn(|c| skin.color[c] * m[c]), stuff: Stuff::Rubber, rough: 0.34 };
    let (bed, moon, edge) = (tone([1.10, 1.02, 1.04]), tone([1.26, 1.34, 1.42]), tone([1.36, 1.62, 1.85]));
    let first = o.at.len() as u32;
    for i in 0..=N {
        // От корня к кончику; у корня пластинка закруглена, у кончика чуть шире и загнута.
        let t = i as f32 / N as f32;
        for j in 0..=N {
            let u = j as f32 / N as f32 * 2.0 - 1.0;
            let wide = 0.92 * (1.0 - (1.0 - (t / 0.30).min(1.0)).powi(2) * 0.55).max(0.1);
            let a = u * wide;
            let round = u * u * long * 0.10 * if t < 0.5 { 1.0 - t * 2.0 } else { -(t - 0.5) * 1.6 };
            let y = long * (0.36 + 0.70 * t) + round;
            // Лежит на вылепленном пальце, корень и бока утоплены в кожу, кончик чуть выступает.
            let out = Vec3::new(a.cos(), 0.0, a.sin());
            let mut far = r * 0.6;
            for _ in 0..16 {
                far += (-l.field(place(out * far - Vec3::Y * y.min(long * 0.92)))).clamp(-0.002, 0.004) * 0.8;
            }
            let rise = far + if i == 0 || u.abs() == 1.0 { -0.0010 } else { 0.0007 - 0.0016 * (t - 0.75).max(0.0) };
            let ink = if t > 0.93 { edge } else if t < 0.27 && u.abs() < 0.62 { moon } else { bed };
            o.push(place(out * rise - Vec3::Y * y), turn(Vec3::new(a.cos(), -0.10 - 0.25 * (t - 0.6).max(0.0), a.sin())).normalize(), ink);
        }
    }
    let at = |i: usize, j: usize| first + (i * (N + 1) + j) as u32;
    for i in 0..N {
        for j in 0..N {
            o.quad([at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)]);
        }
    }
}
/// Валик подшитого края вокруг пальца или запястья: ложится точно на вылепленную поверхность.
fn hem(o: &mut Solid, l: &Lumps, c: Vec3, axis: Vec3, thick: f32) {
    const N: usize = 22;
    const M: usize = 7;
    let (u, w) = axis.any_orthonormal_pair();
    let first = o.at.len() as u32;
    for i in 0..N {
        let (y, x) = (i as f32 / N as f32 * std::f32::consts::TAU).sin_cos();
        let out = u * x + w * y;
        let mut far = 0.0;
        for _ in 0..40 {
            far += (-l.field(c + out * far)).max(0.0) * 0.8;
        }
        for j in 0..M {
            let (b, a) = (j as f32 / M as f32 * std::f32::consts::TAU).sin_cos();
            let n = out * a + axis * b;
            o.push(c + out * (far + thick * 0.25) + n * Vec3::ONE * thick, n, TRIM.dim(if (i + j) % 2 == 0 { 0.8 } else { 1.0 }));
        }
    }
    for i in 0..N {
        for j in 0..M {
            let at = |i: usize, j: usize| first + (i % N * M + j % M) as u32;
            o.quad([at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)]);
        }
    }
}
/// Сетка для видеокарты: к обычной модели добавлены косточки.
pub fn mesh(k: usize, look: Look, step: f32) -> Mesh {
    let (solid, skin) = model(k, look, step);
    solid.raw().with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_INDEX, VertexAttributeValues::Uint16x4(skin.iter().map(|s| s.0).collect())).with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, skin.iter().map(|s| s.1).collect::<Vec<_>>())
}

/// Вылепленная кисть, согнутая в позу раз и навсегда: у чужих людей косточек нет.
pub fn posed(k: usize, (solid, skin): &(Solid, Vec<([u16; 4], [f32; 4])>), pose: &Pose) -> Solid {
    let m: Vec<Mat4> = skeleton(k, pose, Quat::IDENTITY).iter().zip(rest_bones(k)).map(|(b, r)| b.to_matrix() * r).collect();
    let mut out = solid.clone();
    for (i, (j, w)) in skin.iter().enumerate() {
        let t = (0..4).fold(Mat4::ZERO, |a, n| a + m[j[n] as usize] * w[n]);
        out.at[i] = t.transform_point3(solid.at[i]);
        out.normal[i] = t.transform_vector3(solid.normal[i]).normalize_or(Vec3::Y);
    }
    out
}

/// Чья точка: суставы режут кисть плоскостями, у самого сустава точку тянут обе косточки.
struct Binding<'a> {
    clay: &'a Lumps,
    side: f32,
    fingers: [([Vec3; 4], [Quat; 3]); 4],
    thumb: ([Vec3; 4], [Quat; 3]),
}
fn step(x: f32, h: f32) -> f32 {
    let t = (x / h * 0.5 + 0.5).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
impl<'a> Binding<'a> {
    fn new(clay: &'a Lumps, k: usize) -> Self {
        Binding { clay, side: if k == 0 { -1.0 } else { 1.0 }, fingers: std::array::from_fn(|n| (chain(n, BIND.finger(n)), turns(n, BIND.finger(n)))), thumb: (thumb_chain(BIND.thumb()), thumb_turns(BIND.thumb())) }
    }
    fn at(&self, p: Vec3) -> ([u16; 4], [f32; 4]) {
        let q = Vec3::new(p.x * self.side, p.y, p.z);
        let mut w = [0.0f32; BONES];
        // Большой палец тянет за собой возвышение и перепонку.
        let (at, turn) = &self.thumb;
        let down = |b: usize| turn[b] * Vec3::NEG_Y;
        let far = self.clay.nearest(p, 5..=5).1;
        let near = 1.0 - ((far - 0.001) / 0.016).clamp(0.0, 1.0);
        let whole = step((q - at[0]).dot(down(0)) - 0.004, 0.018) * near * near * (3.0 - 2.0 * near);
        let one = step((q - at[1]).dot((down(0) + down(1)).normalize()), 0.0065);
        let two = step((q - at[2]).dot((down(1) + down(2)).normalize()), 0.0060);
        let far1 = if far < 0.004 { one } else { 0.0 };
        w[14] = whole * (1.0 - far1);
        w[15] = whole * far1 * (1.0 - two);
        w[16] = whole * far1 * two;
        // Остальное — ладонь и пальцы.
        let left = 1.0 - whole;
        let arm = 1.0 - step(-(q.y - WRIST.y) + 0.0, 0.017);
        let (n, gap) = self.clay.nearest(p, 1..=4);
        let n = n as usize - 1;
        let (at, turn) = &self.fingers[n];
        let down = |b: usize| turn[b] * Vec3::NEG_Y;
        let one = step((q - at[0]).dot((Vec3::NEG_Y + down(0)).normalize()), 0.0095) * (1.0 - ((gap - 0.003) / 0.008).clamp(0.0, 1.0));
        let two = if one > 0.99 { step((q - at[1]).dot((down(0) + down(1)).normalize()), 0.0065) } else { 0.0 };
        let three = if two > 0.99 { step((q - at[2]).dot((down(1) + down(2)).normalize()), 0.0055) } else { 0.0 };
        w[0] = left * arm;
        w[1] = left * (1.0 - arm) * (1.0 - one);
        let b = 2 + n * 3;
        w[b] = left * (1.0 - arm) * one * (1.0 - two);
        w[b + 1] = left * (1.0 - arm) * one * two * (1.0 - three);
        w[b + 2] = left * (1.0 - arm) * one * two * three;
        let mut order: Vec<usize> = (0..BONES).collect();
        order.sort_by(|a, b| w[*b].total_cmp(&w[*a]));
        let sum: f32 = order[..4].iter().map(|b| w[*b]).sum();
        (std::array::from_fn(|i| order[i] as u16), std::array::from_fn(|i| w[order[i]] / sum))
    }
}
