//! Кисти и хват: как вылеплены руки, за что они держат каждое оружие, как им бьют и как его заряжают.
//! Здесь только места и повороты в осях камеры: x вправо, y вверх, вперёд −z. По кадрам их расставляет `hands`.
use crate::{
    arms::{sights, support},
    motion::{part, path, poses},
    palms::{PALM, PINCH, Pose, WRIST, pinched, seat},
    sculpt::{Crease, Lumps},
    session::melee,
    shapes::{Ink, Solid, Stuff},
};
use bevy::prelude::*;
use sim::Item;
use std::f32::consts::PI;

// Модели

pub const SKIN: Ink = Ink::new([0.46, 0.265, 0.18], Stuff::Flesh);
pub const SLEEVE: Ink = Ink::new([0.060, 0.068, 0.045], Stuff::Cloth);
/// Насколько согнуты пальцы свободной руки: раскрытая ладонь, расслабленная, полусогнутая, на рукояти, кулак.
pub const OPEN: f32 = 0.35;
pub const LOOSE: f32 = 0.75;
pub const HOLD: f32 = 1.05;
pub const GRIP: f32 = 1.35;
pub const FIST: f32 = 2.0;
/// Предплечье от запястья до локтя и плечо.
pub const FORE: f32 = 0.27;
pub const UPPER: f32 = 0.30;
/// Где плечи относительно глаз.
pub const SHOULDER: Vec3 = Vec3::new(0.23, -0.31, 0.10);

pub fn sign(k: usize) -> f32 {
    if k == 0 { -1.0 } else { 1.0 }
}
/// Середина рукояти, зажатой в ладони k, в осях кисти.
pub fn palm(k: usize) -> Vec3 {
    Vec3::new(PALM.x * sign(k), PALM.y, 0.0)
}
/// Рукав от запястья к локтю на +Z: подвёрнут, дальше свободный, у локтя собран в складки.
pub fn fore_model() -> Solid {
    let mut l = Lumps::new(10.0);
    l.crisp = true;
    l.fold = 0.0045;
    let p = |z: f32| [0.0, 0.0, z];
    l.rod(p(0.085), p(0.118), 0.0435, 0.0455, 0.0, SLEEVE.dim(0.80));
    l.rod(p(0.116), p(0.20), 0.0425, 0.050, 0.004, SLEEVE);
    l.rod(p(0.20), p(FORE), 0.050, 0.055, 0.012, SLEEVE);
    // Рукав полый: в манжете темно, рука выходит из неё, а не вырастает.
    l.chop([0.0, 0.0, 0.0], [0.1, 0.1, 0.078], SLEEVE.dim(0.7));
    l.cut(p(0.070), [0.0375, 0.0375, 0.034], 0.003, SLEEVE.dim(0.35));
    l.creases = vec![
        Crease::Ring { at: Vec3::new(0.0, 0.0, 0.235), axis: Vec3::Z, inner: Vec3::Y, len: 0.075, depth: 0.0080, pitch: 0.030 },
        Crease::Ring { at: Vec3::new(0.0, 0.0, 0.135), axis: Vec3::Z, inner: Vec3::NEG_X, len: 0.030, depth: 0.0050, pitch: 0.022 },
    ];
    l.mesh(0.0055)
}
/// Куда уходит локоть правой: вбок и вниз, предплечье входит в кадр из угла.
pub const POLE: Vec3 = Vec3::new(0.75, -0.70, 0.25);
/// Плечо от локтя на +Z. Длиннее настоящего: конец всегда за краем экрана.
pub fn upper_model() -> Solid {
    let mut l = Lumps::new(12.0);
    l.crisp = true;
    l.fold = 0.005;
    l.rod([0.0; 3], [0.0, 0.0, 0.55], 0.054, 0.072, 0.0, SLEEVE);
    l.creases = vec![Crease::Ring { at: Vec3::new(0.0, 0.0, 0.03), axis: Vec3::Z, inner: Vec3::Y, len: 0.08, depth: 0.0080, pitch: 0.032 }];
    l.mesh(0.009)
}

/// Где кисть: середина ладони, поворот, как согнуты пальцы.
#[derive(Clone, Copy, Debug)]
pub struct Fist {
    pub at: Vec3,
    pub turn: Quat,
    pub pose: Pose,
}
impl Fist {
    /// fingers — куда смотрят костяшки, thumb — где большой палец.
    pub fn new(at: Vec3, fingers: Vec3, thumb: Vec3, pose: impl Into<Pose>) -> Self {
        let f = fingers.normalize();
        let t = (thumb - f * thumb.dot(f)).normalize();
        Fist { at, turn: Quat::from_mat3(&Mat3::from_cols(f.cross(t), -f, -t)), pose: pose.into() }
    }
    pub fn mix(self, o: Fist, k: f32) -> Self {
        Fist { at: self.at.lerp(o.at, k), turn: self.turn.slerp(o.turn, k), pose: self.pose.mix(o.pose, k) }
    }
    /// Кисть доворачивается вокруг рукояти вслед за локтем, не больше чем на turn: иначе запястье ломается под прямым углом.
    pub fn ease(self, to: Vec3, turn: f32) -> Self {
        let axis = self.turn * Vec3::Z;
        let flat = |v: Vec3| (v - axis * v.dot(axis)).normalize_or(Vec3::Y);
        let (a, b) = (flat(self.turn * Vec3::Y), flat(to - self.at));
        let angle = a.cross(b).dot(axis).atan2(a.dot(b)).clamp(-turn, turn);
        let lean = (self.turn * Vec3::Y).cross((to - self.at).normalize_or(Vec3::Y));
        let turned = Quat::from_axis_angle(axis, angle) * self.turn;
        // И немного вдоль неё: рукоять ложится в ладонь наискось.
        let side = (turned * Vec3::Y).cross(axis).normalize_or(Vec3::X);
        Fist { turn: Quat::from_axis_angle(side, lean.dot(side).clamp(-0.50, 0.50)) * turned, ..self }
    }
    pub fn on(self, t: &Transform) -> Self {
        Fist { at: t.transform_point(self.at), turn: t.rotation * self.turn, pose: self.pose }
    }
}

/// Насколько кисть вправе повернуться на том, что держит: на круглой рукояти свободно, на пистолетной чуть-чуть.
pub fn play(i: Item) -> f32 {
    if melee(i) { 0.45 } else { 0.20 }
}

/// Двумя ли руками держат.
pub fn both(i: Item) -> bool {
    matches!(i, Item::Sledge | Item::Bat | Item::Axe)
}
pub fn bow(i: Item) -> bool {
    matches!(i, Item::SportBow | Item::CompoundBow)
}

/// Рукоять в кулаке: середина и сечение. fingers и thumb — как у `Fist::new`, half — полутолщина поперёк ладони и вдоль пальцев.
pub fn clench(k: usize, middle: Vec3, fingers: Vec3, thumb: Vec3, half: [f32; 2], round: f32) -> Fist {
    let f = Fist::new(middle, fingers, thumb, Pose::around(half.into(), round));
    let off = (PALM - seat(half[0])) * Vec3::new(sign(k), 1.0, 1.0);
    Fist { at: middle + f.turn * off, ..f }
}
/// Мелочь в щепоти: point — где она, остальное как у `Fist::new`.
pub fn nip(k: usize, point: Vec3, fingers: Vec3, thumb: Vec3) -> Fist {
    let f = Fist::new(point, fingers, thumb, PINCH);
    Fist { at: point - f.turn * ((pinched() - PALM) * Vec3::new(sign(k), 1.0, 1.0)), ..f }
}
/// Указательный палец: вытянут вдоль рамы, пока не стреляют, и на спуске.
pub const ALONG: [f32; 4] = [0.06, 0.12, 0.08, -0.10];
pub const TRIGGER: [f32; 4] = [0.14, 1.28, 0.36, -0.15];

/// Как кисти держат оружие, в его осях: левая и правая. Кулаки держат каждая себя.
pub fn grips(i: Item) -> [Option<Fist>; 2] {
    static ALL: std::sync::LazyLock<Vec<[Option<Fist>; 2]>> = std::sync::LazyLock::new(|| sim::ALL_ITEMS.iter().map(|i| hold(*i)).collect());
    ALL[i as usize]
}
fn hold(i: Item) -> [Option<Fist>; 2] {
    let v = Vec3::new;
    if melee(i) {
        // Середина рукояти, места кистей, сечение, скругление и насколько кисть довёрнута вокруг рукояти.
        let (y, near, far, half, round, roll) = match i {
            Item::Axe => (0.047, 0.115, -0.09, [0.0125, 0.0185], 0.012, 0.35),
            Item::Sledge => (0.05, 0.13, -0.14, [0.0165, 0.0205], 0.0165, 0.35),
            Item::Bat => (0.03, 0.095, -0.005, [0.0175, 0.0175], 0.0175, 0.35),
            Item::Crowbar => (0.03, 0.0, 0.0, [0.0120, 0.0120], 0.012, 0.35),
            Item::Machete => (0.027, 0.0, -0.040, [0.0150, 0.0225], 0.013, 0.40),
            _ => (0.0295, 0.0, -0.047, [0.0112, 0.0152], 0.010, 0.40),
        };
        // Пястье идёт от обуха к лезвию наискось: ладонь прикрывает обух, пальцы — лезвийную сторону.
        let grip = |k: usize, z: f32| clench(k, v(0.0, y, z), Quat::from_rotation_z(-roll * sign(k)) * Vec3::NEG_Y, Vec3::NEG_Z, half, round);
        return [both(i).then(|| grip(0, near)), Some(grip(1, far))];
    }
    if bow(i) {
        // Лук держит левая, тетиву тянут три пальца правой.
        let string = Pose::new([[0.42, 1.15, 0.55, 0.05], [0.46, 1.10, 0.55, 0.0], [0.50, 1.15, 0.55, -0.02], [0.95, 1.30, 0.60, -0.08]], [0.45, 0.70, 0.5, 0.30, 0.30]);
        return [Some(clench(0, v(0.0, -0.01, 0.005), Vec3::NEG_Z, Vec3::Y, [0.017, 0.023], 0.014)), Some(Fist::new(v(0.012, 0.0, 0.10), v(-0.55, 0.1, -0.83), Vec3::Y, string))];
    }
    let tilt = Quat::from_rotation_x(-0.24);
    // У дробовика и карабина нет отдельной рукояти: кисть лежит на шейке приклада.
    let right = if matches!(i, Item::Shotgun | Item::Carbine) {
        clench(1, v(0.0, if i == Item::Shotgun { 0.050 } else { 0.052 }, 0.070), v(-0.22, -0.30, -0.93), v(-0.1, 0.86, -0.50), [0.0155, 0.023], 0.014)
    } else {
        let deep = if matches!(i, Item::Pistol45) { 0.025 } else { 0.0225 };
        clench(1, v(0.0, -0.004, 0.004), tilt * Vec3::NEG_Z, tilt * Vec3::Y, [0.0165, deep], 0.010)
    };
    // Большой палец перекинут на левый бок рукояти и смотрит вперёд.
    let right = Fist { pose: right.pose.press([0.0165, 0.0225].into(), 0.010, [0.92, 1.30, 0.45, 0.45, 0.10]), ..right };
    let left = match support(i) {
        Some(p) => {
            // Цевьё лежит на ладони снизу, пальцы заходят на правый бок, большой — на левый.
            let half = match i {
                Item::Rifle => [0.0215, 0.0225],
                Item::Shotgun => [0.0220, 0.0230],
                Item::Sawnoff => [0.0150, 0.0250],
                _ => [0.0215, 0.0215],
            };
            clench(0, Vec3::from(p) + Vec3::Y * half[0], v(0.97, 0.10, -0.22), v(0.22, 0.0, -0.97), half, 0.012)
        }
        // Вторая ладонь обнимает пистолет поверх пальцев правой, большие пальцы лежат вдоль рамы.
        None => {
            let f = clench(0, v(0.004, -0.018, -0.008), tilt * v(0.42, -0.10, -0.90), tilt * Vec3::Y, [0.0300, 0.0330], 0.022);
            Fist { pose: f.pose.with_thumb([0.42, 0.50, 0.40, 0.15, 0.10]), ..f }
        }
    };
    [Some(left), Some(Fist { pose: right.pose.with_index(ALONG), ..right })]
}

/// Как оружие стоит перед глазами в покое.
pub fn rest(i: Option<Item>) -> Transform {
    let Some(i) = i else { return Transform::from_translation(Vec3::new(0.175, -0.205, -0.42)).with_rotation(pose([-0.12, 0.42, -0.9], [0.45, -0.85, -0.3])) };
    if melee(i) {
        let (at, point, edge) = match i {
            Item::Knife => ([0.215, -0.215, -0.44], [-0.24, 0.84, -0.49], [-0.16, -0.50, -0.85]),
            Item::Machete => ([0.235, -0.245, -0.45], [-0.22, 0.82, -0.53], [-0.20, -0.55, -0.80]),
            Item::Crowbar => ([0.245, -0.245, -0.45], [-0.20, 0.84, -0.50], [-0.18, -0.55, -0.80]),
            Item::Axe => ([0.20, -0.36, -0.46], [0.30, 0.72, -0.62], [-0.45, -0.45, -0.8]),
            Item::Sledge => ([0.16, -0.35, -0.49], [0.42, 0.72, -0.55], [-0.4, -0.4, -0.8]),
            _ => ([0.18, -0.31, -0.47], [0.42, 0.72, -0.55], [-0.3, -0.5, -0.8]),
        };
        return Transform::from_translation(at.into()).with_rotation(pose(point, edge));
    }
    if bow(i) {
        return Transform::from_xyz(-0.02, -0.15, -0.55).with_rotation(Quat::from_euler(EulerRot::YXZ, 0.06, 0.02, -0.42));
    }
    let at = match i {
        Item::Shotgun | Item::Carbine => Vec3::new(0.16, -0.215, -0.44),
        _ if support(i).is_some() => Vec3::new(0.15, -0.205, -0.31),
        _ => Vec3::new(0.12, -0.18, -0.50),
    };
    Transform::from_translation(at).with_rotation(Quat::from_euler(EulerRot::YXZ, 0.045, 0.02, 0.0))
}

/// Поворот оружия: куда смотрит клинок и куда повёрнуто лезвие.
pub fn pose(point: [f32; 3], edge: [f32; 3]) -> Quat {
    let z = -Vec3::from(point).normalize();
    let y = -Vec3::from(edge);
    let x = y.cross(z).normalize();
    Quat::from_mat3(&Mat3::from_cols(x, z.cross(x), z))
}

// Удары

/// Опорное положение: время (−1 начало, 0 касание, 1 конец), место рукояти, куда смотрят клинок и лезвие.
pub type Key = (f32, [f32; 3], [f32; 3], [f32; 3]);
/// Первое и последнее положения — покой, их здесь нет.
pub type Strike = &'static [Key];

/// Нож: наискось сверху справа, обратный слева и выпад.
pub const KNIFE: [Strike; 3] = [
    &[(-0.42, [0.33, -0.08, -0.33], [0.30, 0.72, -0.62], [-0.75, 0.05, -0.65]), (0.0, [0.17, -0.20, -0.70], [-0.80, 0.42, -0.42], [-0.45, -0.88, -0.02]), (0.22, [-0.24, -0.25, -0.58], [-0.90, -0.10, -0.42], [-0.40, -0.85, 0.35]), (0.42, [-0.20, -0.32, -0.46], [-0.86, 0.12, -0.50], [-0.20, -0.95, 0.10])],
    &[(-0.42, [-0.17, -0.14, -0.36], [-0.85, 0.36, -0.38], [0.45, 0.35, -0.82]), (0.0, [-0.09, -0.21, -0.68], [0.60, 0.64, -0.48], [0.78, -0.62, 0.10]), (0.22, [0.36, -0.17, -0.56], [0.88, 0.12, -0.46], [0.42, -0.60, 0.68]), (0.42, [0.34, -0.24, -0.46], [0.62, 0.35, -0.70], [0.30, -0.85, -0.42])],
    &[(-0.46, [0.24, -0.17, -0.20], [-0.10, 0.10, -0.99], [-0.55, -0.83, 0.0]), (0.0, [0.17, -0.28, -0.76], [-0.36, 0.50, -0.79], [-0.45, -0.82, -0.31]), (0.16, [0.15, -0.29, -0.75], [-0.33, 0.47, -0.82], [0.72, -0.65, -0.34]), (0.45, [0.18, -0.19, -0.44], [-0.16, 0.26, -0.95], [-0.10, -0.95, -0.25])],
];
/// Мачете: рубит с плеча наискось и обратно, шире ножа.
pub const MACHETE: [Strike; 2] = [
    &[(-0.38, [0.30, 0.0, -0.34], [0.48, 0.86, -0.02], [-0.50, 0.10, -0.86]), (0.0, [0.17, -0.24, -0.68], [-0.42, 0.46, -0.78], [-0.72, -0.68, 0.0]), (0.20, [-0.24, -0.36, -0.56], [-0.80, -0.48, -0.36], [-0.40, -0.80, 0.45]), (0.44, [-0.18, -0.40, -0.46], [-0.80, -0.14, -0.56], [-0.2, -0.95, 0.10])],
    &[(-0.38, [-0.20, -0.06, -0.30], [-0.90, 0.42, 0.05], [0.10, 0.45, -0.88]), (0.0, [-0.10, -0.24, -0.68], [0.40, 0.42, -0.81], [0.90, -0.36, 0.25]), (0.20, [0.36, -0.20, -0.54], [0.93, -0.04, -0.34], [0.32, -0.55, 0.77]), (0.44, [0.36, -0.28, -0.46], [0.62, 0.40, -0.66], [0.20, -0.85, -0.48])],
];
/// Бита: с разворота поперёк, потом обратно.
pub const BAT: [Strike; 2] = [
    &[(-0.36, [0.25, -0.16, -0.33], [0.66, 0.74, 0.02], [-0.30, 0.0, -0.95]), (0.0, [0.10, -0.29, -0.62], [-0.22, 0.38, -0.90], [-0.96, -0.10, 0.19]), (0.18, [-0.20, -0.20, -0.52], [-0.74, 0.46, -0.50], [-0.60, -0.30, 0.60]), (0.42, [-0.14, -0.27, -0.46], [-0.36, 0.84, -0.40], [-0.50, -0.45, -0.50])],
    &[(-0.36, [-0.23, -0.15, -0.34], [-0.70, 0.70, 0.02], [0.24, 0.0, -0.97]), (0.0, [-0.04, -0.29, -0.62], [0.20, 0.38, -0.90], [0.96, -0.10, 0.17]), (0.18, [0.30, -0.18, -0.46], [0.95, 0.12, -0.26], [0.26, -0.10, 0.96]), (0.42, [0.30, -0.25, -0.40], [0.78, 0.60, 0.05], [0.0, -0.4, 0.9])],
];
/// Монтировка: сверху крюком и обратным махом.
pub const CROWBAR: [Strike; 2] = [
    &[(-0.36, [0.27, 0.02, -0.33], [0.24, 0.92, 0.30], [-0.15, 0.32, -0.93]), (0.0, [0.15, -0.25, -0.66], [-0.34, 0.45, -0.82], [-0.35, -0.85, -0.32]), (0.20, [-0.04, -0.40, -0.62], [-0.16, -0.70, -0.70], [-0.1, -0.70, 0.70]), (0.46, [0.08, -0.40, -0.50], [-0.24, -0.10, -0.96], [-0.1, -0.98, 0.10])],
    &[(-0.36, [-0.18, 0.0, -0.28], [-0.74, 0.66, 0.10], [0.10, 0.25, -0.96]), (0.0, [-0.08, -0.25, -0.66], [0.36, 0.42, -0.83], [0.80, -0.60, 0.05]), (0.20, [0.34, -0.26, -0.56], [0.86, -0.28, -0.42], [0.25, -0.50, 0.82]), (0.46, [0.34, -0.32, -0.46], [0.56, 0.36, -0.74], [0.1, -0.90, -0.42])],
];
/// Топор: с правого плеча, потом с левого.
pub const AXE: [Strike; 2] = [
    &[(-0.34, [0.22, 0.03, -0.33], [0.42, 0.82, 0.38], [-0.25, 0.42, -0.87]), (0.0, [0.10, -0.31, -0.62], [-0.20, 0.42, -0.88], [-0.45, -0.84, -0.30]), (0.22, [-0.10, -0.40, -0.58], [-0.34, -0.22, -0.91], [-0.35, -0.90, 0.30]), (0.50, [0.02, -0.42, -0.48], [-0.10, 0.30, -0.95], [-0.25, -0.92, -0.26])],
    &[(-0.34, [-0.15, 0.03, -0.34], [-0.46, 0.80, 0.38], [0.25, 0.42, -0.87]), (0.0, [-0.04, -0.31, -0.62], [0.18, 0.42, -0.89], [0.45, -0.84, -0.30]), (0.22, [0.18, -0.44, -0.58], [0.38, -0.70, -0.60], [0.35, -0.55, 0.76]), (0.50, [0.16, -0.44, -0.48], [0.26, -0.16, -0.95], [0.2, -0.95, 0.24])],
];
/// Кувалда: из-за головы вниз, после удара её вес тянет руки к земле.
pub const SLEDGE: [Strike; 1] = [&[(-0.62, [0.18, -0.08, -0.34], [0.34, 0.90, 0.26], [-0.1, 0.30, -0.95]), (-0.30, [0.10, 0.08, -0.30], [0.14, 0.72, 0.68], [-0.05, 0.68, -0.73]), (0.0, [0.06, -0.30, -0.64], [-0.10, 0.36, -0.93], [-0.06, -0.93, -0.36]), (0.16, [0.02, -0.48, -0.66], [0.0, -0.80, -0.60], [0.0, -0.60, 0.80]), (0.45, [0.04, -0.52, -0.58], [0.04, -0.72, -0.69], [0.0, -0.69, 0.72])]];
/// Прикладом: у стреляющего кончились патроны.
pub const BUTT: [Strike; 1] = [&[(-0.40, [0.22, -0.18, -0.16], [0.30, 0.45, -0.84], [0.0, -0.88, -0.47]), (0.0, [0.03, -0.12, -0.72], [0.62, 0.62, -0.48], [0.0, -0.61, -0.79]), (0.30, [0.10, -0.18, -0.46], [0.35, 0.40, -0.85], [0.0, -0.90, -0.42])]];
/// Кулаки: прямой левой, прямой правой, боковой правой. «Клинок» здесь — костяшки, «лезвие» — от большого пальца.
pub const JAB: Strike = &[(-0.40, [-0.20, -0.20, -0.30], [0.10, 0.30, -0.95], [-0.60, -0.80, 0.0]), (0.0, [-0.05, -0.15, -0.98], [0.04, 0.09, -1.0], [-1.0, -0.12, 0.0]), (0.25, [-0.08, -0.15, -0.62], [0.06, 0.18, -0.98], [-0.90, -0.42, 0.0])];
pub const CROSS: Strike = &[(-0.40, [0.24, -0.18, -0.24], [-0.10, 0.25, -0.96], [0.60, -0.80, 0.0]), (0.0, [0.05, -0.15, -1.0], [-0.04, 0.09, -1.0], [1.0, -0.12, 0.0]), (0.25, [0.08, -0.15, -0.62], [-0.06, 0.18, -0.98], [0.90, -0.42, 0.0])];
pub const HOOK: Strike = &[(-0.40, [0.38, -0.16, -0.30], [-0.10, 0.20, -0.97], [0.75, -0.66, 0.0]), (0.0, [0.10, -0.15, -0.84], [-0.80, 0.05, -0.60], [0.55, -0.35, -0.75]), (0.25, [-0.14, -0.14, -0.66], [-0.95, 0.0, -0.30], [0.30, -0.45, -0.84])];

pub fn strikes(i: Option<Item>) -> &'static [Strike] {
    match i {
        None => &[JAB, CROSS, HOOK],
        Some(Item::Knife) => &KNIFE,
        Some(Item::Machete) => &MACHETE,
        Some(Item::Bat) => &BAT,
        Some(Item::Crowbar) => &CROWBAR,
        Some(Item::Axe) => &AXE,
        Some(Item::Sledge) => &SLEDGE,
        _ => &BUTT,
    }
}

/// Положение через t секунд от касания (до него — меньше нуля). Клинок идёт одной дугой через все опорные положения,
/// нигде не останавливаясь: замах, разгон, касание, проводка, возврат. lead и tail — сколько длится до касания и после.
pub fn along(rest: Transform, k: Strike, t: f32, far: f32, lead: f32, tail: f32) -> Transform {
    // Дальность удара: всё, что впереди покоя, подтягивается к цели.
    let hit = k.iter().find(|k| k.0 == 0.0).map_or(-0.8, |k| k.1[2]);
    let stretch = (far - rest.translation.z) / (hit - rest.translation.z);
    let mut way = vec![(-lead, rest)];
    way.extend(k.iter().map(|&(x, at, point, edge)| {
        let z = if at[2] < rest.translation.z { rest.translation.z + (at[2] - rest.translation.z) * stretch } else { at[2] };
        (x * if x < 0.0 { lead } else { tail }, Transform::from_xyz(at[0], at[1], z).with_rotation(pose(point, edge)))
    }));
    way.push((tail, rest));
    poses(t, &way)
}

/// Во что пришёлся удар.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Met {
    #[default]
    Air,
    Body,
    Wall,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Swing {
    /// Секунд с начала.
    pub t: f32,
    /// Когда касание и когда всё кончится.
    pub lead: f32,
    pub full: f32,
    pub way: usize,
    /// Докуда дошло оружие.
    pub far: f32,
    pub met: Met,
    pub landed: bool,
}
/// Сколько секунд оружие стоит в ране. Тяжёлое вязнет дольше.
pub fn stuck(i: Option<Item>) -> f32 {
    match i {
        Some(Item::Sledge) => 0.10,
        Some(Item::Axe) => 0.12,
        Some(Item::Bat | Item::Crowbar | Item::Machete) => 0.07,
        _ => 0.045,
    }
}
/// Проходит ли оружие тело насквозь или отскакивает от него.
pub fn cuts(i: Option<Item>) -> bool {
    matches!(i, Some(Item::Knife | Item::Machete | Item::Sledge))
}
impl Swing {
    pub fn stop(&self, i: Option<Item>) -> f32 {
        match self.met {
            Met::Air => 0.0,
            Met::Body => stuck(i),
            Met::Wall => 0.03,
        }
    }
    /// Сколько секунд рука возвращается. Чуть дольше самого удара: следующий начинается прямо из проводки, без остановки.
    pub fn tail(&self, i: Option<Item>) -> f32 {
        ((self.full - self.lead - self.stop(i)) * 1.3).max(0.16)
    }
    pub fn over(&self, i: Option<Item>) -> f32 {
        self.lead + self.stop(i) + self.tail(i)
    }
    pub fn place(&self, i: Option<Item>, rest: Transform) -> Transform {
        let k = strikes(i)[self.way];
        let tail = self.tail(i);
        if self.t < self.lead {
            return along(rest, k, self.t - self.lead, self.far, self.lead, tail);
        }
        let (after, stop) = (self.t - self.lead, self.stop(i));
        let hit = along(rest, k, 0.0, self.far, self.lead, tail);
        if after < stop {
            // Встало: мелкая дрожь от удара.
            let shake = (after * 190.0).sin() * 0.006 * (1.0 - after / stop);
            return Transform { translation: hit.translation + Vec3::new(shake, shake * 0.6, 0.012 * after / stop), ..hit };
        }
        if self.met == Met::Air || self.met == Met::Body && cuts(i) {
            return along(rest, k, after - stop, self.far, self.lead, tail);
        }
        // Отскок: немного назад по той же дуге, потом в покой.
        let back = along(rest, k, -0.28 * self.lead, self.far, self.lead, tail);
        let bounce = Transform::from_translation(hit.translation.lerp(back.translation, 0.45)).with_rotation(hit.rotation.slerp(back.rotation, 0.4));
        poses(after - stop, &[(-0.05, hit), (0.0, hit), (0.07, bounce), (tail, rest)])
    }
}

// Отдача

/// Отдача: насколько оружие уходит назад и задирается, как резко возвращается и насколько толкает взгляд.
pub struct Recoil {
    pub back: f32,
    pub rise: f32,
    pub rate: f32,
    pub head: f32,
}
pub fn recoil(i: Item) -> Recoil {
    let (back, rise, rate, head) = match i {
        Item::Pistol => (0.045, 0.16, 26.0, 0.006),
        Item::Pistol45 => (0.055, 0.21, 23.0, 0.009),
        Item::Revolver => (0.060, 0.34, 17.0, 0.013),
        Item::Shotgun => (0.110, 0.20, 15.0, 0.022),
        Item::Sawnoff => (0.120, 0.40, 14.0, 0.028),
        Item::Carbine => (0.080, 0.12, 18.0, 0.014),
        Item::Rifle => (0.032, 0.035, 26.0, 0.0045),
        Item::MachineGun => (0.034, 0.028, 24.0, 0.0055),
        Item::Crossbow => (0.040, 0.05, 18.0, 0.004),
        _ => (0.02, 0.04, 18.0, 0.002),
    };
    Recoil { back, rise, rate, head }
}
/// Насколько отходит затвор.
pub fn travel(i: Item) -> f32 {
    match i {
        Item::Pistol => 0.042,
        Item::Pistol45 => 0.048,
        Item::Shotgun => 0.085,
        Item::Carbine | Item::Rifle | Item::MachineGun => 0.07,
        _ => 0.0,
    }
}
/// Где затвор через t секунд после выстрела, 1 — отведён до конца. У дробовика его передёргивает рука.
pub fn cycle(i: Item, t: f32) -> f32 {
    if i == Item::Shotgun {
        let x = (t - 0.12) / 0.26;
        return if (0.0..1.0).contains(&x) { (x * PI).sin().powf(0.7) } else { 0.0 };
    }
    let (open, shut) = (0.022, 0.085);
    if t < open { t / open } else { (1.0 - (t - open) / (shut - open)).max(0.0) }
}

// Перезарядка

/// Чем занята левая рука и что сдвинуто, пока оружие заряжают. t — доля дела.
pub struct Load {
    pub left: Fist,
    /// Правая отрывается от рукояти, только чтобы дёрнуть затвор длинного оружия: его ручка справа.
    pub right: Option<Fist>,
    /// Сдвиг магазина от своего места, None — его не видно.
    pub mag: Option<Vec3>,
    /// Насколько отведён затвор.
    pub slide: f32,
    /// Патрон в пальцах.
    pub round: Option<Vec3>,
}
/// Место между опорными точками пути.
pub fn track(t: f32, k: &[(f32, Vec3)]) -> Vec3 {
    let k: Vec<(f32, [f32; 3])> = k.iter().map(|k| (k.0, k.1.to_array())).collect();
    path(t, &k).into()
}
pub fn bump(t: f32, from: f32, top: f32, to: f32) -> f32 {
    if t < top { part(t, from, top) } else { 1.0 - part(t, top, to) }
}
pub fn loading(i: Item, t: f32, jammed: bool) -> Load {
    let [left, right] = grips(i);
    let hold = left.expect("левая рука на оружии");
    // Магазин лежит в ладони, затвор тянут всей кистью сверху.
    let under = |at: Vec3| clench(0, at, Vec3::new(0.92, 0.38, -0.1), Vec3::NEG_Z, [0.0140, 0.0260], 0.006);
    let over = |at: Vec3| clench(0, at, Vec3::new(0.92, 0.12, -0.32), Vec3::new(0.0, 0.15, 1.0), [0.0170, 0.0200], 0.010);
    let bolt = match i {
        Item::Pistol => Vec3::new(0.0, 0.098, 0.0),
        Item::Pistol45 => Vec3::new(0.0, 0.102, 0.002),
        _ => Vec3::new(0.022, 0.108, -0.12),
    };
    // Ручка затвора у длинного: берут сверху и справа, тянут на себя.
    let long = matches!(i, Item::Rifle | Item::Carbine | Item::MachineGun);
    let knob = Vec3::new(0.040, if i == Item::MachineGun { 0.084 } else { 0.092 }, if i == Item::MachineGun { -0.08 } else { -0.118 });
    let rack = |slide: f32| Fist::new(knob + Vec3::new(0.010, 0.004, 0.012 + travel(i) * slide), Vec3::new(-0.62, 0.12, -0.78), Vec3::new(-0.25, 0.92, 0.20), 1.45);
    if jammed && !matches!(i, Item::Crossbow) {
        // Осечка: затвор дёргают дважды.
        let slide = bump(t, 0.22, 0.38, 0.46).max(bump(t, 0.54, 0.72, 0.80));
        let k = bump(t, 0.02, 0.2, 0.22).max(if (0.2..0.84).contains(&t) { 1.0 } else { bump(t, 0.7, 0.84, 1.0) });
        if long {
            return Load { left: hold, right: right.map(|r| r.mix(rack(slide), k)), mag: Some(Vec3::ZERO), slide, round: None };
        }
        return Load { right: None, left: hold.mix(over(bolt + Vec3::Z * travel(i) * slide), k), mag: Some(Vec3::ZERO), slide, round: None };
    }
    let low = Vec3::new(-0.10, -0.34, 0.10);
    match i {
        Item::Shotgun | Item::Sawnoff | Item::Revolver => {
            // По одному: рука ныряет за патроном и вталкивает его. Кисть остаётся на виду.
            let near = Vec3::new(-0.13, -0.19, 0.09);
            let port = match i {
                Item::Shotgun => Vec3::new(0.0, 0.020, -0.075),
                Item::Sawnoff => Vec3::new(0.0125, 0.085, -0.045),
                _ => Vec3::new(-0.052, 0.090, 0.030),
            };
            let at = track(t, &[(0.0, port + near), (0.42, port + Vec3::new(-0.01, if i == Item::Shotgun { -0.05 } else { 0.02 }, 0.05)), (0.56, port), (0.66, port + Vec3::new(0.0, 0.0, -0.012)), (1.0, port + near)]);
            let round = (t < 0.6).then_some(at);
            Load { right: None, left: nip(0, at + Vec3::Z * 0.012, Vec3::new(0.80, 0.52, -0.30), Vec3::new(-0.25, 0.75, -0.60)), mag: Some(Vec3::ZERO), slide: 0.0, round }
        }
        Item::Crossbow => {
            // Тетиву тянут к замку, потом кладут болт.
            let front = Vec3::new(0.0, 0.10, -0.29);
            let lock = Vec3::new(0.0, 0.10, -0.02);
            let at = track(t, &[(0.0, front + Vec3::new(-0.1, -0.1, 0.0)), (0.14, front), (0.50, lock), (0.56, lock), (0.70, lock + low), (0.84, Vec3::new(0.0, 0.11, -0.12)), (0.92, Vec3::new(0.0, 0.10, -0.16)), (1.0, hold.at)]);
            let pulled = ((t - 0.14) / 0.36).clamp(0.0, 1.0);
            Load { right: None, left: if t > 0.94 { hold } else { over(at) }, mag: (t > 0.72).then(|| if t < 0.92 { at - Vec3::new(0.0, 0.10, -0.16) } else { Vec3::ZERO }), slide: pulled, round: None }
        }
        _ => {
            let mag = match i {
                Item::Pistol | Item::Pistol45 => Vec3::new(0.0, -0.062, 0.018),
                Item::Rifle => Vec3::new(0.0, -0.075, -0.155),
                Item::Carbine => Vec3::new(0.0, -0.022, -0.14),
                _ => Vec3::new(-0.03, -0.085, -0.12),
            };
            // Магазин идёт вниз вдоль своей шахты, новый приходит снизу и садится с толчком.
            let drop = Vec3::new(-0.06, -0.36, 0.10);
            let shift = track(t, &[(0.0, Vec3::ZERO), (0.17, Vec3::ZERO), (0.29, drop), (0.35, drop), (0.50, Vec3::new(-0.055, -0.160, 0.050)), (0.60, Vec3::new(-0.01, -0.060, 0.014)), (0.67, Vec3::ZERO), (1.0, Vec3::ZERO)]);
            let reach = under(mag + shift);
            let slide = if travel(i) > 0.0 { bump(t, 0.80, 0.885, 0.918) } else { 0.0 };
            let pull = over(bolt + Vec3::Z * travel(i) * slide);
            let s = |a: f32, b: f32| part(t, a, b);
            if long {
                let left = if t < 0.14 { hold.mix(reach, s(0.0, 0.14)) } else { reach.mix(hold, s(0.68, 0.80)) };
                let right = right.map(|r| r.mix(rack(slide), s(0.70, 0.80) * (1.0 - s(0.92, 1.0))));
                return Load { left, right, mag: Some(shift), slide, round: None };
            }
            let left = if t < 0.14 { hold.mix(reach, s(0.0, 0.14)) } else if t < 0.70 { reach } else if t < 0.90 { reach.mix(pull, s(0.70, 0.79)) } else { pull.mix(hold, s(0.90, 1.0)) };
            Load { left, right: None, mag: Some(shift), slide, round: None }
        }
    }
}

/// Локоть и плечо: рука длиной `FORE` + `UPPER`. Не хватает — плечо подаётся вперёд вместе с корпусом, а у оружия,
/// прижатого к телу, уходит назад: иначе локоть падал бы под кисть и запястье ломалось.
pub fn elbow(shoulder: Vec3, wrist: Vec3, pole: Vec3) -> (Vec3, Vec3) {
    const NEAR: f32 = 0.50;
    let flat = (wrist - shoulder).truncate().length_squared();
    let back = (NEAR * NEAR - flat).max(0.0).sqrt() + wrist.z - shoulder.z;
    let shoulder = shoulder + Vec3::Z * back.max(0.0);
    let way = wrist - shoulder;
    let len = way.length().max(1e-4);
    let most = (FORE + UPPER) * 0.985;
    let shoulder = if len > most { shoulder + way * ((len - most) / len) } else { shoulder };
    let len = len.clamp(0.08, most);
    let dir = way.normalize_or(Vec3::NEG_Z);
    let a = ((UPPER * UPPER + len * len - FORE * FORE) / (2.0 * UPPER * len)).clamp(-1.0, 1.0);
    let bend = (pole - dir * pole.dot(dir)).normalize_or(Vec3::NEG_Y);
    (shoulder + (dir * a + bend * (1.0 - a * a).sqrt()) * UPPER, shoulder)
}

/// Дальше этого запястья не гнутся, радианы: левое в двуручном хвате свободнее.
const WRISTY: [f32; 2] = [1.05, 0.80];
/// Оружие в замахе поворачивается вслед за руками: насколько запястью не хватило бы гибкости, настолько доворачивается клинок.
/// Поворот идёт вокруг правого кулака, сама кисть остаётся на своей дуге.
pub fn relax(i: Item, tool: Transform) -> Transform {
    let mut tool = tool;
    let g = grips(i);
    for n in 0..8 {
        let mut calm = true;
        for k in [1, 0] {
            let (Some(g), Some(right)) = (g[k], g[1]) else { continue };
            let at = right.on(&tool).at;
            let shoulder = Vec3::new(SHOULDER.x * sign(k), SHOULDER.y, SHOULDER.z);
            let pole = Vec3::new(POLE.x * sign(k), POLE.y, POLE.z);
            let f = g.on(&tool);
            let wrist = |f: &Fist| f.at + f.turn * (WRIST - palm(k));
            let f = f.ease(elbow(shoulder, wrist(&f), pole).0, play(i));
            let w = wrist(&f);
            let (from, to) = (f.turn * Vec3::Y, (elbow(shoulder, w, pole).0 - w).normalize_or(Vec3::Y));
            let over = from.angle_between(to) - WRISTY[k];
            if over > 0.01 {
                calm = false;
                let q = Quat::from_axis_angle(from.cross(to).normalize_or(Vec3::X), over * if n < 4 { 1.0 } else { 0.5 });
                tool = Transform { translation: at + q * (tool.translation - at), rotation: q * tool.rotation, ..tool };
            }
        }
        if calm {
            break;
        }
    }
    tool
}

/// Кисть, которой нечего делать, — за нижним краем экрана: оттуда она и появляется.
pub fn parked(k: usize) -> Fist {
    Fist::new(Vec3::new(0.29 * sign(k), -0.60, -0.28), Vec3::new(-0.35 * sign(k), 0.45, -0.80), Vec3::new(-0.7 * sign(k), 0.6, 0.2), LOOSE)
}

/// Оружие у глаз: целик и мушка стоят на линии взгляда.
pub fn aimed(i: Item) -> Transform {
    if bow(i) {
        return Transform::from_xyz(-0.028, -0.075, -0.56).with_rotation(Quat::from_euler(EulerRot::YXZ, 0.0, 0.0, -0.14));
    }
    let s = sights(i);
    let (rear, front) = (Vec3::new(0.0, s.rear[0], s.rear[1]), Vec3::new(0.0, s.front[0], s.front[1]));
    let turn = Quat::from_rotation_arc((front - rear).normalize(), Vec3::NEG_Z);
    Transform::from_translation(Vec3::new(0.0, 0.0, -s.eye) - turn * rear).with_rotation(turn)
}

/// На сколько правая кисть у глаз уходит вниз и назад: у длинного с высоким прикладом она иначе закрывает низ прицела.
pub fn clear(i: Item) -> Vec3 {
    if matches!(i, Item::Carbine | Item::Rifle | Item::MachineGun) { Vec3::new(0.0, -0.045, 0.05) } else { Vec3::ZERO }
}
