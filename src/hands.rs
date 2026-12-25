//! Руки и оружие от первого лица: как лежат в покое, как бьют, стреляют, перезаряжают и держатся за лестницу.
//! Всё считается в осях камеры: x вправо, y вверх, вперёд −z. Удар долетает в тот же миг, когда партия наносит урон,
//! и вытягивается ровно до цели, а мимо проносится во всю длину: по картинке видно, достал или нет.
use crate::{
    Phase,
    arms::{PARTS, Part, length, muffler, muzzle, parts, port, round, sights, support},
    bodies::{rung, sky_at},
    effects::News,
    figure,
    input::Controls,
    look::{ModelSkin, tag},
    motion::{Blend, Soft, Spring, part, path, poses, soft},
    player::{Eye, Rig},
    props::flying,
    sculpt::Lumps,
    session::{Session, melee},
    shapes::{Block, Ink, Solid, Stuff, model, solid},
    usage::{self, Thing},
};
use bevy::{light::NotShadowCaster, mesh::MeshTag, prelude::*};
use sim::{ALL_ITEMS, Item, Job, Touch};
use std::f32::consts::{PI, TAU};
use world::{B, Fx, cell};

/// Руки уже стоят по местам этого кадра: вспышка и гильза берут их отсюда.
#[derive(SystemSet, Clone, PartialEq, Eq, Hash, Debug)]
pub struct Placed;
/// Всё, что держится у камеры.
#[derive(Component)]
pub struct Hand;
/// Любая сетка рук: под крышей они темнеют вместе.
#[derive(Component)]
struct Own;
#[derive(Component)]
struct Held(Item, Part);
#[derive(Component)]
struct Palm(usize, usize);
#[derive(Component)]
struct Fore(usize);
#[derive(Component)]
struct Upper(usize);
/// Еда, бутылка, бинт: то, чем заняты руки без оружия.
#[derive(Component)]
struct Good(Thing);
/// Мелочь, которая бывает в руках: глушитель, патрон дробовика и револьвера, стрела, две половины тетивы.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum Bit {
    Muffler,
    Shell,
    Bullet,
    Arrow,
    Cord(bool),
}

// Модели

const SKIN: Ink = Ink::new([0.46, 0.265, 0.18], Stuff::Flesh);
const GLOVE: Ink = Ink::new([0.034, 0.030, 0.026], Stuff::Cloth);
const SEAM: Ink = Ink::new([0.075, 0.064, 0.05], Stuff::Cloth);
const SLEEVE: Ink = Ink::new([0.060, 0.068, 0.045], Stuff::Cloth);
/// Насколько согнуты пальцы: раскрытая ладонь, свободная, на цевье, на рукояти, кулак.
const OPEN: f32 = 0.35;
const LOOSE: f32 = 0.75;
const HOLD: f32 = 1.05;
const GRIP: f32 = 1.35;
const FIST: f32 = 2.0;
/// Кисть вылеплена в стольких положениях от раскрытой до кулака: пальцы сжимаются постепенно, а не сменяются разом.
const LEVELS: usize = 9;
fn level(curl: f32) -> usize {
    ((curl - OPEN) / (FIST - OPEN) * (LEVELS - 1) as f32).round().clamp(0.0, (LEVELS - 1) as f32) as usize
}
/// Середина рукояти, зажатой в правой ладони, в осях кисти из `figure::hand`; у левой x другого знака.
const PALM: Vec3 = Vec3::new(-0.027, -0.322, 0.0);
const WRIST: Vec3 = Vec3::new(0.0, -0.212, 0.0);
/// Предплечье от запястья до локтя и плечо.
const FORE: f32 = 0.27;
const UPPER: f32 = 0.30;
/// Где плечи относительно глаз.
const SHOULDER: Vec3 = Vec3::new(0.21, -0.33, 0.06);

pub fn sign(k: usize) -> f32 {
    if k == 0 { -1.0 } else { 1.0 }
}
fn palm(k: usize) -> Vec3 {
    Vec3::new(PALM.x * sign(k), PALM.y, 0.0)
}
/// Кисть в перчатке без пальцев, рукоять в нуле.
fn hand_model(k: usize, level: usize) -> Solid {
    let s = sign(k);
    let mut l = Lumps::new(3.0 + s);
    l.crisp = true;
    figure::hand(&mut l, s, SKIN, OPEN + (FIST - OPEN) * level as f32 / (LEVELS - 1) as f32, false);
    // Костяшки и подушка большого пальца: без них кулак выглядит варежкой.
    for f in 0..4 {
        l.ball([s * 0.009, -0.322, -0.03 + f as f32 * 0.0195], [0.0085, 0.011, 0.0088], 0.006, SKIN);
    }
    l.ball([-s * 0.012, -0.272, -0.026], [0.013, 0.024, 0.016], 0.01, SKIN);
    l.dye([0.0, -0.268, 0.002], [0.05, 0.05, 0.056], GLOVE);
    // Кант по краю перчатки и ремешок на запястье.
    l.dye_slab([0.0, -0.3125, 0.0], [0.04, 0.0028, 0.05], SEAM);
    l.dye_slab([s * 0.02, -0.232, 0.0], [0.02, 0.008, 0.05], SEAM);
    l.mesh(0.0046).moved(Transform::from_translation(-palm(k)))
}
/// Предплечье: запястье в нуле, локоть на +Z. Рукав подвёрнут.
fn fore_model() -> Solid {
    let mut l = Lumps::new(10.0);
    l.crisp = true;
    l.fold = 0.0045;
    let p = |z: f32| [0.0, 0.0, z];
    l.rod(p(0.0), p(0.05), 0.0235, 0.029, 0.0, GLOVE);
    l.rod(p(0.02), p(0.075), 0.0275, 0.031, 0.002, SKIN);
    // Подвёрнутая манжета в два слоя.
    l.rod(p(0.072), p(0.10), 0.0405, 0.043, 0.002, SLEEVE.dim(0.78));
    l.rod(p(0.088), p(0.112), 0.043, 0.044, 0.002, SLEEVE.dim(0.9));
    l.rod(p(0.10), p(FORE), 0.0385, 0.050, 0.01, SLEEVE);
    l.mesh(0.0075)
}
/// Плечо от локтя на +Z. Длиннее настоящего: конец всегда за краем экрана.
fn upper_model() -> Solid {
    let mut l = Lumps::new(12.0);
    l.fold = 0.005;
    l.rod([0.0; 3], [0.0, 0.0, 0.55], 0.051, 0.072, 0.0, SLEEVE);
    l.mesh(0.011)
}

/// Где кисть: середина ладони, поворот, как согнуты пальцы.
#[derive(Clone, Copy, Debug)]
pub struct Fist {
    pub at: Vec3,
    pub turn: Quat,
    pub curl: f32,
}
impl Fist {
    /// fingers — куда смотрят костяшки, thumb — где большой палец.
    pub fn new(at: Vec3, fingers: Vec3, thumb: Vec3, curl: f32) -> Self {
        let f = fingers.normalize();
        let t = (thumb - f * thumb.dot(f)).normalize();
        Fist { at, turn: Quat::from_mat3(&Mat3::from_cols(f.cross(t), -f, -t)), curl }
    }
    fn mix(self, o: Fist, k: f32) -> Self {
        Fist { at: self.at.lerp(o.at, k), turn: self.turn.slerp(o.turn, k), curl: self.curl + (o.curl - self.curl) * k }
    }
    /// Кисть поворачивается вокруг рукояти вслед за локтем: иначе запястье ломается под прямым углом.
    fn ease(self, to: Vec3) -> Self {
        let axis = self.turn * Vec3::Z;
        let flat = |v: Vec3| (v - axis * v.dot(axis)).normalize_or(Vec3::Y);
        let (a, b) = (flat(self.turn * Vec3::Y), flat(to - self.at));
        let angle = a.cross(b).dot(axis).atan2(a.dot(b)).clamp(-0.95, 0.95);
        let lean = (self.turn * Vec3::Y).cross((to - self.at).normalize_or(Vec3::Y));
        let turn = Quat::from_axis_angle(axis, angle) * self.turn;
        // И немного вдоль неё: рукоять ложится в ладонь наискось.
        let side = (turn * Vec3::Y).cross(axis).normalize_or(Vec3::X);
        Fist { turn: Quat::from_axis_angle(side, lean.dot(side).clamp(-0.38, 0.38)) * turn, ..self }
    }
    fn on(self, t: &Transform) -> Self {
        Fist { at: t.transform_point(self.at), turn: t.rotation * self.turn, curl: self.curl }
    }
}

/// Двумя ли руками держат.
fn both(i: Item) -> bool {
    matches!(i, Item::Sledge | Item::Bat | Item::Axe)
}
fn bow(i: Item) -> bool {
    matches!(i, Item::SportBow | Item::CompoundBow)
}

/// Как кисти держат оружие, в его осях: левая и правая. Кулаки держат каждая себя.
fn grips(i: Item) -> [Option<Fist>; 2] {
    if melee(i) {
        let (y, near, far) = match i {
            Item::Axe => (0.046, 0.12, -0.06),
            Item::Sledge => (0.05, 0.13, -0.14),
            Item::Bat => (0.03, 0.115, 0.01),
            _ => (0.031, 0.0, -0.035),
        };
        let grip = |z: f32| Fist::new(Vec3::new(0.0, y, z), Vec3::NEG_Y, Vec3::NEG_Z, GRIP);
        return [both(i).then(|| grip(near)), Some(grip(far))];
    }
    if bow(i) {
        // Лук держит левая, тетиву — правая.
        return [Some(Fist::new(Vec3::new(0.0, -0.01, 0.0), Vec3::NEG_Z, Vec3::Y, GRIP)), Some(Fist::new(Vec3::new(0.012, 0.0, 0.10), Vec3::new(-0.55, 0.1, -0.83), Vec3::Y, HOLD))];
    }
    let tilt = Quat::from_rotation_x(-0.24);
    // У дробовика и карабина нет отдельной рукояти: кисть лежит на шейке приклада.
    let right = if matches!(i, Item::Shotgun | Item::Carbine) { Fist::new(Vec3::new(0.004, 0.036, 0.072), Vec3::new(-0.40, 0.10, -0.91), Vec3::new(-0.1, 0.80, -0.60), GRIP) } else { Fist::new(Vec3::new(0.0, 0.0, 0.004), tilt * Vec3::NEG_Z, tilt * Vec3::Y, GRIP) };
    let left = match support(i) {
        Some(p) => Fist::new(Vec3::from(p) + Vec3::Y * 0.004, Vec3::new(0.94, 0.34, 0.0), Vec3::NEG_Z, HOLD),
        // Пистолет обнимает и вторая ладонь.
        None => Fist::new(Vec3::new(-0.012, -0.012, 0.0), tilt * Vec3::new(0.35, 0.0, -0.94), tilt * Vec3::Y, GRIP),
    };
    [Some(left), Some(right)]
}

/// Как оружие стоит перед глазами в покое.
fn rest(i: Option<Item>) -> Transform {
    let Some(i) = i else { return Transform::from_translation(Vec3::new(0.18, -0.25, -0.40)).with_rotation(pose([-0.12, 0.42, -0.9], [0.45, -0.85, -0.3])) };
    if melee(i) {
        let (at, point, edge) = match i {
            Item::Knife => ([0.235, -0.235, -0.44], [-0.34, 0.50, -0.80], [-0.35, -0.8, -0.45]),
            Item::Machete => ([0.26, -0.27, -0.45], [-0.30, 0.66, -0.69], [-0.3, -0.7, -0.6]),
            Item::Crowbar => ([0.27, -0.27, -0.45], [-0.26, 0.72, -0.64], [-0.2, -0.7, -0.7]),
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
fn pose(point: [f32; 3], edge: [f32; 3]) -> Quat {
    let z = -Vec3::from(point).normalize();
    let y = -Vec3::from(edge);
    let x = y.cross(z).normalize();
    Quat::from_mat3(&Mat3::from_cols(x, z.cross(x), z))
}

// Удары

/// Опорное положение: время (−1 начало, 0 касание, 1 конец), место рукояти, куда смотрят клинок и лезвие.
type Key = (f32, [f32; 3], [f32; 3], [f32; 3]);
/// Первое и последнее положения — покой, их здесь нет.
type Strike = &'static [Key];

/// Нож: наискось сверху справа, обратный слева и выпад.
const KNIFE: [Strike; 3] = [
    &[(-0.42, [0.33, -0.08, -0.33], [0.30, 0.72, -0.62], [-0.75, 0.05, -0.65]), (0.0, [0.17, -0.20, -0.70], [-0.80, 0.42, -0.42], [-0.45, -0.88, -0.02]), (0.22, [-0.24, -0.25, -0.58], [-0.90, -0.10, -0.42], [-0.40, -0.85, 0.35]), (0.42, [-0.20, -0.32, -0.46], [-0.86, 0.12, -0.50], [-0.20, -0.95, 0.10])],
    &[(-0.42, [-0.17, -0.14, -0.36], [-0.85, 0.36, -0.38], [0.45, 0.35, -0.82]), (0.0, [-0.09, -0.21, -0.68], [0.60, 0.64, -0.48], [0.78, -0.62, 0.10]), (0.22, [0.36, -0.17, -0.56], [0.88, 0.12, -0.46], [0.42, -0.60, 0.68]), (0.42, [0.34, -0.24, -0.46], [0.62, 0.35, -0.70], [0.30, -0.85, -0.42])],
    &[(-0.46, [0.24, -0.17, -0.20], [-0.10, 0.10, -0.99], [-0.55, -0.83, 0.0]), (0.0, [0.17, -0.28, -0.76], [-0.36, 0.50, -0.79], [-0.45, -0.82, -0.31]), (0.16, [0.15, -0.29, -0.75], [-0.33, 0.47, -0.82], [0.72, -0.65, -0.34]), (0.45, [0.18, -0.19, -0.44], [-0.16, 0.26, -0.95], [-0.10, -0.95, -0.25])],
];
/// Мачете: рубит с плеча наискось и обратно, шире ножа.
const MACHETE: [Strike; 2] = [
    &[(-0.38, [0.30, 0.0, -0.34], [0.48, 0.86, -0.02], [-0.50, 0.10, -0.86]), (0.0, [0.17, -0.24, -0.68], [-0.42, 0.46, -0.78], [-0.72, -0.68, 0.0]), (0.20, [-0.24, -0.36, -0.56], [-0.80, -0.48, -0.36], [-0.40, -0.80, 0.45]), (0.44, [-0.18, -0.40, -0.46], [-0.80, -0.14, -0.56], [-0.2, -0.95, 0.10])],
    &[(-0.38, [-0.20, -0.06, -0.30], [-0.90, 0.42, 0.05], [0.10, 0.45, -0.88]), (0.0, [-0.10, -0.24, -0.68], [0.40, 0.42, -0.81], [0.90, -0.36, 0.25]), (0.20, [0.36, -0.20, -0.54], [0.93, -0.04, -0.34], [0.32, -0.55, 0.77]), (0.44, [0.36, -0.28, -0.46], [0.62, 0.40, -0.66], [0.20, -0.85, -0.48])],
];
/// Бита: с разворота поперёк, потом обратно.
const BAT: [Strike; 2] = [
    &[(-0.36, [0.25, -0.16, -0.33], [0.66, 0.74, 0.02], [-0.30, 0.0, -0.95]), (0.0, [0.10, -0.29, -0.62], [-0.22, 0.38, -0.90], [-0.96, -0.10, 0.19]), (0.18, [-0.26, -0.18, -0.46], [-0.96, 0.10, -0.24], [-0.24, -0.10, 0.96]), (0.42, [-0.26, -0.24, -0.38], [-0.90, 0.42, 0.10], [0.0, -0.4, 0.9])],
    &[(-0.36, [-0.23, -0.15, -0.34], [-0.70, 0.70, 0.02], [0.24, 0.0, -0.97]), (0.0, [-0.04, -0.29, -0.62], [0.20, 0.38, -0.90], [0.96, -0.10, 0.17]), (0.18, [0.30, -0.18, -0.46], [0.95, 0.12, -0.26], [0.26, -0.10, 0.96]), (0.42, [0.30, -0.25, -0.40], [0.78, 0.60, 0.05], [0.0, -0.4, 0.9])],
];
/// Монтировка: сверху крюком и обратным махом.
const CROWBAR: [Strike; 2] = [
    &[(-0.36, [0.27, 0.02, -0.33], [0.24, 0.92, 0.30], [-0.15, 0.32, -0.93]), (0.0, [0.15, -0.25, -0.66], [-0.34, 0.45, -0.82], [-0.35, -0.85, -0.32]), (0.20, [-0.04, -0.40, -0.62], [-0.16, -0.70, -0.70], [-0.1, -0.70, 0.70]), (0.46, [0.08, -0.40, -0.50], [-0.24, -0.10, -0.96], [-0.1, -0.98, 0.10])],
    &[(-0.36, [-0.18, 0.0, -0.28], [-0.74, 0.66, 0.10], [0.10, 0.25, -0.96]), (0.0, [-0.08, -0.25, -0.66], [0.36, 0.42, -0.83], [0.80, -0.60, 0.05]), (0.20, [0.34, -0.26, -0.56], [0.86, -0.28, -0.42], [0.25, -0.50, 0.82]), (0.46, [0.34, -0.32, -0.46], [0.56, 0.36, -0.74], [0.1, -0.90, -0.42])],
];
/// Топор: с правого плеча, потом с левого.
const AXE: [Strike; 2] = [
    &[(-0.34, [0.22, 0.03, -0.33], [0.42, 0.82, 0.38], [-0.25, 0.42, -0.87]), (0.0, [0.10, -0.31, -0.62], [-0.20, 0.42, -0.88], [-0.45, -0.84, -0.30]), (0.22, [-0.14, -0.44, -0.58], [-0.38, -0.70, -0.60], [-0.35, -0.55, 0.76]), (0.50, [-0.06, -0.44, -0.48], [-0.26, -0.20, -0.94], [-0.2, -0.95, 0.26])],
    &[(-0.34, [-0.15, 0.03, -0.34], [-0.46, 0.80, 0.38], [0.25, 0.42, -0.87]), (0.0, [-0.04, -0.31, -0.62], [0.18, 0.42, -0.89], [0.45, -0.84, -0.30]), (0.22, [0.18, -0.44, -0.58], [0.38, -0.70, -0.60], [0.35, -0.55, 0.76]), (0.50, [0.16, -0.44, -0.48], [0.26, -0.16, -0.95], [0.2, -0.95, 0.24])],
];
/// Кувалда: из-за головы вниз, после удара её вес тянет руки к земле.
const SLEDGE: [Strike; 1] = [&[(-0.62, [0.18, -0.08, -0.34], [0.34, 0.90, 0.26], [-0.1, 0.30, -0.95]), (-0.30, [0.10, 0.08, -0.30], [0.14, 0.72, 0.68], [-0.05, 0.68, -0.73]), (0.0, [0.06, -0.30, -0.64], [-0.10, 0.36, -0.93], [-0.06, -0.93, -0.36]), (0.16, [0.02, -0.48, -0.66], [0.0, -0.80, -0.60], [0.0, -0.60, 0.80]), (0.45, [0.04, -0.52, -0.58], [0.04, -0.72, -0.69], [0.0, -0.69, 0.72])]];
/// Прикладом: у стреляющего кончились патроны.
const BUTT: [Strike; 1] = [&[(-0.40, [0.22, -0.18, -0.16], [0.30, 0.45, -0.84], [0.0, -0.88, -0.47]), (0.0, [0.03, -0.12, -0.72], [0.62, 0.62, -0.48], [0.0, -0.61, -0.79]), (0.30, [0.10, -0.18, -0.46], [0.35, 0.40, -0.85], [0.0, -0.90, -0.42])]];
/// Кулаки: прямой левой, прямой правой, боковой правой. «Клинок» здесь — костяшки, «лезвие» — от большого пальца.
const JAB: Strike = &[(-0.40, [-0.20, -0.20, -0.30], [0.10, 0.30, -0.95], [-0.60, -0.80, 0.0]), (0.0, [-0.05, -0.15, -0.98], [0.04, 0.09, -1.0], [-1.0, -0.12, 0.0]), (0.25, [-0.08, -0.15, -0.62], [0.06, 0.18, -0.98], [-0.90, -0.42, 0.0])];
const CROSS: Strike = &[(-0.40, [0.24, -0.18, -0.24], [-0.10, 0.25, -0.96], [0.60, -0.80, 0.0]), (0.0, [0.05, -0.15, -1.0], [-0.04, 0.09, -1.0], [1.0, -0.12, 0.0]), (0.25, [0.08, -0.15, -0.62], [-0.06, 0.18, -0.98], [0.90, -0.42, 0.0])];
const HOOK: Strike = &[(-0.40, [0.38, -0.16, -0.30], [-0.10, 0.20, -0.97], [0.75, -0.66, 0.0]), (0.0, [0.10, -0.15, -0.84], [-0.80, 0.05, -0.60], [0.55, -0.35, -0.75]), (0.25, [-0.14, -0.14, -0.66], [-0.95, 0.0, -0.30], [0.30, -0.45, -0.84])];

fn strikes(i: Option<Item>) -> &'static [Strike] {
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
fn along(rest: Transform, k: Strike, t: f32, far: f32, lead: f32, tail: f32) -> Transform {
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
enum Met {
    #[default]
    Air,
    Body,
    Wall,
}
#[derive(Clone, Copy, Debug, Default)]
struct Swing {
    /// Секунд с начала.
    t: f32,
    /// Когда касание и когда всё кончится.
    lead: f32,
    full: f32,
    way: usize,
    /// Докуда дошло оружие.
    far: f32,
    met: Met,
    landed: bool,
}
/// Сколько секунд оружие стоит в ране. Тяжёлое вязнет дольше.
fn stuck(i: Option<Item>) -> f32 {
    match i {
        Some(Item::Sledge) => 0.10,
        Some(Item::Axe) => 0.12,
        Some(Item::Bat | Item::Crowbar | Item::Machete) => 0.07,
        _ => 0.045,
    }
}
/// Проходит ли оружие тело насквозь или отскакивает от него.
fn cuts(i: Option<Item>) -> bool {
    matches!(i, Some(Item::Knife | Item::Machete | Item::Sledge))
}
impl Swing {
    fn stop(&self, i: Option<Item>) -> f32 {
        match self.met {
            Met::Air => 0.0,
            Met::Body => stuck(i),
            Met::Wall => 0.03,
        }
    }
    /// Сколько секунд рука возвращается. Чуть дольше самого удара: следующий начинается прямо из проводки, без остановки.
    fn tail(&self, i: Option<Item>) -> f32 {
        ((self.full - self.lead - self.stop(i)) * 1.3).max(0.16)
    }
    fn over(&self, i: Option<Item>) -> f32 {
        self.lead + self.stop(i) + self.tail(i)
    }
    fn place(&self, i: Option<Item>, rest: Transform) -> Transform {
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
struct Recoil {
    back: f32,
    rise: f32,
    rate: f32,
    head: f32,
}
fn recoil(i: Item) -> Recoil {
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
fn travel(i: Item) -> f32 {
    match i {
        Item::Pistol => 0.042,
        Item::Pistol45 => 0.048,
        Item::Shotgun => 0.085,
        Item::Carbine | Item::Rifle | Item::MachineGun => 0.07,
        _ => 0.0,
    }
}
/// Где затвор через t секунд после выстрела, 1 — отведён до конца. У дробовика его передёргивает рука.
fn cycle(i: Item, t: f32) -> f32 {
    if i == Item::Shotgun {
        let x = (t - 0.12) / 0.26;
        return if (0.0..1.0).contains(&x) { (x * PI).sin().powf(0.7) } else { 0.0 };
    }
    let (open, shut) = (0.022, 0.085);
    if t < open { t / open } else { (1.0 - (t - open) / (shut - open)).max(0.0) }
}

// Перезарядка

/// Чем занята левая рука и что сдвинуто, пока оружие заряжают. t — доля дела.
struct Load {
    left: Fist,
    /// Правая отрывается от рукояти, только чтобы дёрнуть затвор длинного оружия: его ручка справа.
    right: Option<Fist>,
    /// Сдвиг магазина от своего места, None — его не видно.
    mag: Option<Vec3>,
    /// Насколько отведён затвор.
    slide: f32,
    /// Патрон в пальцах.
    round: Option<Vec3>,
}
/// Место между опорными точками пути.
fn track(t: f32, k: &[(f32, Vec3)]) -> Vec3 {
    let k: Vec<(f32, [f32; 3])> = k.iter().map(|k| (k.0, k.1.to_array())).collect();
    path(t, &k).into()
}
fn bump(t: f32, from: f32, top: f32, to: f32) -> f32 {
    if t < top { part(t, from, top) } else { 1.0 - part(t, top, to) }
}
fn loading(i: Item, t: f32, jammed: bool) -> Load {
    let [left, right] = grips(i);
    let hold = left.expect("левая рука на оружии");
    let under = |at: Vec3| Fist::new(at, Vec3::new(0.92, 0.38, -0.1), Vec3::NEG_Z, HOLD);
    let over = |at: Vec3| Fist::new(at, Vec3::new(0.92, 0.12, -0.32), Vec3::new(0.0, 0.15, 1.0), HOLD);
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
            Load { right: None, left: under(at + Vec3::new(-0.012, -0.026, 0.03)), mag: Some(Vec3::ZERO), slide: 0.0, round }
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

// Лестница

/// Перекладины через четверть блока, первая на этой высоте; стоят на столько от середины клетки к стене. См. `B::Ladder` в `blocks`.
const RUNG: (f32, f32, f32) = (0.25, 0.1175, 0.175);
/// За что держатся: точка на оси лестницы или верёвки на высоте ног, сторона стены, верёвка ли это.
#[derive(Clone, Copy)]
pub struct Climb {
    axis: Vec3,
    wall: Vec3,
    rope: bool,
}
pub fn climb(w: &world::World, p: Vec3, look: Vec3) -> Option<Climb> {
    let c = cell((p + Vec3::Y * 0.5).into());
    let middle = |c: world::Cell| Vec3::new(c[0] as f32 + 0.5, p.y, c[2] as f32 + 0.5);
    if w.get(c) == B::Rope || w.get(cell(p.into())) == B::Rope {
        if w.get([c[0], (p.y - 0.1).floor() as i32, c[2]]).solid() {
            return None;
        }
        return Some(Climb { axis: middle(c), wall: Vec3::new(look.x, 0.0, look.z).normalize_or(Vec3::NEG_Z), rope: true });
    }
    rung(w, p)?;
    // Стена та же, у которой лестница нарисована.
    let at = [0.1, 1.0, -0.5].map(|y| cell([p.x, p.y + y, p.z])).into_iter().find(|c| w.get(*c) == B::Ladder)?;
    let d = world::TURNS[(crate::blocks::ladder(at, &|c| w.get(c)) + 2) % 4];
    let wall = Vec3::new(d[0] as f32, 0.0, d[2] as f32);
    Some(Climb { axis: middle(cell(p.into())) + wall * RUNG.2, wall, rope: false })
}
impl Climb {
    /// Где кисть k держится за перекладину n.
    fn grip(&self, k: usize, n: i32) -> Vec3 {
        let side = self.wall.cross(Vec3::Y) * if self.rope { 0.0 } else { sign(k) * 0.165 };
        Vec3::new(self.axis.x, n as f32 * RUNG.0 + RUNG.1, self.axis.z) + side
    }
    fn fist(&self, k: usize, at: Vec3) -> Fist {
        let side = self.wall.cross(Vec3::Y) * sign(k);
        if self.rope { Fist::new(at, self.wall * 0.8 - side * 0.6, Vec3::Y, GRIP) } else { Fist::new(at, Vec3::Y * 0.75 + self.wall * 0.66, -side, GRIP) }
    }
}
/// Рука на лестнице: за какую перекладину держится или к какой тянется.
#[derive(Clone, Copy, Default)]
struct Reach {
    n: i32,
    from: Vec3,
    /// 1 — уже держится.
    t: f32,
}

// Движения

/// Состояние рук: всё гаснет само.
#[derive(Resource)]
pub struct Moves {
    /// Для снимков: который удар и сколько секунд прошло с его начала или с выстрела.
    pub still: Option<(usize, f32)>,
    swing: Option<Swing>,
    /// Какой по счёту удар: замахи чередуются.
    count: usize,
    last: f32,
    blow: f32,
    /// Секунд с последнего выстрела.
    shot: f32,
    kick: Spring,
    twist: Spring,
    /// Медленный увод: очередь поднимает ствол, потом он опускается.
    climb: Soft,
    turn: f32,
    rounds: u32,
    /// Толчок взгляда: наклон, поворот, крен. Прибавляет `player::camera`.
    pub head: Spring,
    /// Насколько запрокинута голова, когда пьют.
    pub nod: f32,
    /// Оружие опущено: заняты делом.
    low: Soft,
    run: Soft,
    load: Soft,
    /// Что в руках на экране: прежнее сначала опускают, потом поднимают новое.
    shown: Option<Item>,
    /// Что было в руках у партии в прошлом кадре.
    weapon: Option<Item>,
    leave: Option<f32>,
    /// Вещь из выбранной ячейки, если это не оружие, и бросают ли её: тогда машет правая.
    carry: Option<Item>,
    right: bool,
    /// Секунд с тех пор, как взяли в руки.
    drawn: f32,
    /// Насколько оружие поднято к глазам: ровный ход и он же сглаженный, по нему прицел и угол обзора.
    raise: f32,
    sight: f32,
    pub aim: f32,
    draw: Soft,
    /// Бросок левой: секунд с начала.
    toss: f32,
    vault: Soft,
    /// Насколько каждая рука на лестнице и за что держится.
    hang: [Soft; 2],
    reach: [Reach; 2],
    /// Что руки сделали в этом кадре: громкость и скорость записи. Играет `sound`, не дожидаясь сервера.
    pub noise: Vec<(Cue, f32, f32)>,
    /// Только что выстрелили.
    pub fired: bool,
    /// Дело, его доля в этом кадре и в прошлом: по ним слышны магазин и затвор.
    job: Option<Job>,
    done: f32,
    was: f32,
    /// Куда смотрели в прошлом кадре и насколько руки отстают от взгляда.
    look: Vec2,
    lag: Spring,
    /// Руки приседают на приземлении и всплывают в падении.
    heave: Spring,
    feet: f32,
    sky: f32,
    /// Переходы между движениями: оружия и каждой кисти.
    pass: Blend,
    wrists: [Blend; 2],
    curls: [Soft; 2],
    /// Где дуло сейчас, в мире, и только что вылетевшая гильза: место, скорость, размер. Рисует `effects`.
    pub muzzle: Vec3,
    /// Где оружие в осях камеры: для раскадровки.
    pub tool: Transform,
    pub brass: Option<(Vec3, Vec3, f32)>,
}
impl Moves {
    /// Левая рука только что что-то бросила.
    pub fn tossing(&self) -> bool {
        self.toss < TOSS
    }
}
impl Default for Moves {
    fn default() -> Self {
        Moves { still: None, swing: None, count: 0, last: 0.0, blow: 0.0, shot: 9.0, kick: default(), twist: default(), climb: default(), turn: 0.4, rounds: 0, head: default(), nod: 0.0, low: default(), run: default(), load: default(), shown: None, weapon: None, leave: None, carry: None, right: false, drawn: 0.0, raise: 0.0, sight: 0.0, aim: 0.0, draw: default(), toss: 9.0, vault: default(), hang: default(), reach: default(), noise: vec![], fired: false, job: None, done: 0.0, was: 0.0, look: Vec2::ZERO, lag: default(), heave: default(), feet: f32::NAN, sky: 0.0, pass: default(), wrists: default(), curls: [Soft::new(LOOSE); 2], muzzle: Vec3::ZERO, tool: Transform::IDENTITY, brass: None }
    }
}

/// Свои звуки рук.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cue {
    Swing,
    Shot,
    /// Магазин, затвор, цевьё.
    Click,
    Rung,
}
/// Как звучит оружие: насколько громче и быстрее обычной записи. Лёгкое свистит выше, тяжёлое гудит.
pub fn tone(i: Option<Item>, muffled: bool) -> (f32, f32) {
    if muffled {
        return (0.28, 1.55);
    }
    match i {
        Some(Item::Knife) => (0.75, 1.4),
        Some(Item::Machete) => (0.95, 1.12),
        Some(Item::Bat) => (1.1, 0.85),
        Some(Item::Crowbar) => (1.0, 0.98),
        Some(Item::Axe) => (1.15, 0.78),
        Some(Item::Sledge) => (1.35, 0.58),
        Some(Item::Pistol) => (0.8, 1.22),
        Some(Item::Pistol45) => (0.88, 1.1),
        Some(Item::Revolver) => (0.98, 0.98),
        Some(Item::Shotgun) => (1.1, 0.78),
        Some(Item::Sawnoff) => (1.15, 0.72),
        Some(Item::Carbine) => (1.0, 0.92),
        Some(Item::Rifle) => (0.9, 1.08),
        Some(Item::MachineGun) => (1.0, 0.95),
        _ => (0.7, 1.25),
    }
}

/// Сколько длится бросок.
const TOSS: f32 = 0.42;

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, skin: Res<ModelSkin>) {
    let look = MeshMaterial3d(skin.0.clone());
    let hand = commands.spawn((Hand, Transform::default(), Visibility::default())).id();
    let mut made: Vec<(Entity, Handle<Mesh>)> = vec![];
    let mut shapes: Vec<Solid> = std::thread::scope(|s| {
        let hands: Vec<_> = (0..2).flat_map(|k| (0..LEVELS).map(move |c| (k, c))).map(|(k, c)| s.spawn(move || hand_model(k, c))).collect();
        let arms = [s.spawn(fore_model), s.spawn(upper_model)];
        hands.into_iter().chain(arms).map(|j| j.join().expect("лепка рук")).collect()
    });
    let upper = meshes.add(shapes.pop().expect("плечо").mesh());
    let fore = meshes.add(shapes.pop().expect("предплечье").mesh());
    for k in 0..2 {
        for c in 0..LEVELS {
            made.push((commands.spawn(Palm(k, c)).id(), meshes.add(shapes[k * LEVELS + c].mesh())));
        }
        made.push((commands.spawn(Fore(k)).id(), fore.clone()));
        made.push((commands.spawn(Upper(k)).id(), upper.clone()));
    }
    for i in ALL_ITEMS {
        let Some(p) = parts(i) else { continue };
        for part in PARTS {
            let own: Vec<Block> = p.iter().filter(|b| b.part == part as u8).copied().collect();
            if !own.is_empty() {
                made.push((commands.spawn(Held(i, part)).id(), meshes.add(solid(&own).mesh())));
            }
        }
    }
    let cord = [Block::new([0.0, 0.0, -0.5], [0.0035, 0.0035, 1.0], Ink::new([0.5, 0.48, 0.42], Stuff::Cloth)).tube(2)];
    for (bit, blocks) in [(Bit::Muffler, muffler()), (Bit::Shell, round(Item::Shotgun)), (Bit::Bullet, round(Item::Revolver)), (Bit::Arrow, flying()), (Bit::Cord(false), cord.to_vec()), (Bit::Cord(true), cord.to_vec())] {
        made.push((commands.spawn(bit).id(), meshes.add(model(&blocks))));
    }
    for (thing, blocks) in usage::models() {
        made.push((commands.spawn(Good(thing)).id(), meshes.add(model(&blocks))));
    }
    for (e, mesh) in made {
        commands.entity(e).insert((Own, Mesh3d(mesh), look.clone(), MeshTag::default(), NotShadowCaster, Transform::default(), Visibility::Hidden, ChildOf(hand)));
    }
}
/// Руки висят на камере: её заводит `player`.
fn attach(mut commands: Commands, hand: Single<Entity, With<Hand>>, eye: Single<Entity, With<Eye>>) {
    commands.entity(*hand).insert(ChildOf(*eye));
}

/// Локоть и плечо: рука длиной `FORE` + `UPPER`, если не хватает — плечо подаётся вперёд вместе с корпусом.
fn elbow(shoulder: Vec3, wrist: Vec3, pole: Vec3) -> (Vec3, Vec3) {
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

/// Что где стоит в этом кадре.
struct Scene {
    tool: Transform,
    tool_on: bool,
    /// Кисть и чем она ведётся: сменилось — переход, а не скачок.
    hands: [(Fist, u32); 2],
    shoulders: [Vec3; 2],
    poles: [Vec3; 2],
    slide: Transform,
    slide_on: bool,
    bare: bool,
    mag: Option<Vec3>,
    round: Option<(Bit, Vec3)>,
    muffled: bool,
    /// Лук: натяжение.
    draw: Option<f32>,
    goods: Vec<(Thing, Transform)>,
    /// Нож проворачивается в пальцах, кисть при этом на месте.
    flip: Transform,
}

/// Чем ведётся кисть, к номеру прибавляется предмет.
const PARKED: u32 = 0;
const GRIPS: u32 = 1000;
const RELOADS: u32 = 2000;
const USES: u32 = 3000;
const TOSSES: u32 = 4000;
const SWINGS: u32 = 5000;

/// Кисть, которой нечего делать, — за нижним краем экрана: оттуда она и появляется.
fn parked(k: usize) -> Fist {
    Fist::new(Vec3::new(0.29 * sign(k), -0.60, -0.28), Vec3::new(-0.35 * sign(k), 0.45, -0.80), Vec3::new(-0.7 * sign(k), 0.6, 0.2), LOOSE)
}
/// Сколько секунд прежнее оружие опускают и новое поднимают.
const LEAVE: f32 = 0.13;
const COME: f32 = 0.36;

/// Оружие у глаз: целик и мушка стоят на линии взгляда.
fn aimed(i: Item) -> Transform {
    if bow(i) {
        return Transform::from_xyz(-0.028, -0.075, -0.56).with_rotation(Quat::from_euler(EulerRot::YXZ, 0.0, 0.0, -0.14));
    }
    let s = sights(i);
    let (rear, front) = (Vec3::new(0.0, s.rear[0], s.rear[1]), Vec3::new(0.0, s.front[0], s.front[1]));
    let turn = Quat::from_rotation_arc((front - rear).normalize(), Vec3::NEG_Z);
    Transform::from_translation(Vec3::new(0.0, 0.0, -s.eye) - turn * rear).with_rotation(turn)
}
/// На сколько правая кисть у глаз уходит вниз и назад: у длинного с высоким прикладом она иначе закрывает низ прицела.
fn clear(i: Item) -> Vec3 {
    if matches!(i, Item::Carbine | Item::Rifle | Item::MachineGun) { Vec3::new(0.0, -0.045, 0.05) } else { Vec3::ZERO }
}
/// Во сколько раз приближает взгляд поднятое к глазам оружие.
pub fn zoom(i: Option<Item>) -> f32 {
    match i {
        Some(Item::Carbine | Item::Crossbow) => 1.45,
        Some(Item::Rifle | Item::MachineGun) => 1.35,
        Some(Item::Shotgun | Item::SportBow | Item::CompoundBow) => 1.25,
        _ => 1.18,
    }
}

fn hand(
    s: Res<Session>,
    (rig, film, news): (Res<Rig>, Res<crate::finale::Film>, Res<News>),
    c: Res<Controls>,
    time: Res<Time>,
    mut m: ResMut<Moves>,
    eye: Single<&Transform, (With<Eye>, Without<Own>)>,
    mut own: Query<(&mut Transform, &mut Visibility, (Option<&Held>, Option<&Palm>, Option<&Fore>, Option<&Upper>, Option<&Bit>, Option<&Good>)), With<Own>>,
) {
    let (me, now) = (&s.now().people[s.me()], &s.now().me);
    let m = &mut *m;
    let dt = time.delta_secs();
    let still = m.still.is_some();
    let p = Vec3::from(me.p);
    m.noise.clear();

    // Удар: начало видно по замаху, касание — по тому, что замах кончился.
    let blow = now.blow.unwrap_or(0.0);
    let struck = blow > m.blow + 0.02;
    // Смена оружия тоже занимает руки на миг, но это не выстрел.
    let same = m.weapon == me.weapon;
    m.weapon = me.weapon;
    // Выстрел виден по тому, что перезарядка снова выросла.
    let fired = same && me.weapon.is_some_and(|w| !melee(w)) && now.blow.is_none() && me.swing > m.last + 0.02 && !now.jammed;
    (m.blow, m.last) = (blow, me.swing);

    // Смена оружия: прежнее уходит вниз, новое поднимается. Удар и выстрел ждать не заставляют.
    m.drawn += dt;
    let carry = if me.weapon.is_none() { now.quick.get(now.hand as usize).and_then(|q| Some(q.as_ref()?.item)).filter(|i| usage::carry(*i).is_some()) } else { None };
    if m.shown == me.weapon && m.carry == carry {
        m.leave = None;
    } else {
        let t = m.leave.map_or(0.0, |t| t + dt);
        m.leave = Some(t);
        if t >= LEAVE || still || struck || fired || m.low.x > 0.8 || m.feet.is_nan() {
            (m.shown, m.leave, m.drawn, m.swing, m.shot) = (me.weapon, None, 0.0, None, 9.0);
            m.carry = carry;
            m.load = Soft::default();
            m.pass.forget();
            m.wrists.iter_mut().for_each(Blend::forget);
        }
    }
    let held = m.shown;
    let gun = held.filter(|w| !melee(*w));
    // Пока прежнее уходит, про новое оно ничего не показывает.
    let mine = m.leave.is_none();

    if struck && mine {
        // Насколько дальше последний раз били: удары чередуются, а после паузы начинают с первого.
        m.count = if m.swing.is_some_and(|w| w.t < w.full + 0.7) { m.count + 1 } else { 0 };
        let all = strikes(held).len();
        // Того, кто не ждёт удара, колют: выпад точнее и тише.
        let calm = matches!(s.touch(c.yaw, c.pitch), Some(Touch::Body(i, ..)) if s.now().body(i as u32).is_some_and(|b| !b.hunting && !b.searching));
        let way = if held == Some(Item::Knife) && calm { 2 } else { m.count % all };
        let (gain, speed) = tone(held, false);
        m.noise.push((Cue::Swing, gain, speed));
        m.swing = Some(Swing { lead: blow, full: me.swing.max(blow + 0.15), way, far: 0.0, ..default() });
    }
    let fired = fired && mine;
    m.fired = fired && gun.is_some_and(|i| i != Item::Crossbow);
    if held == Some(Item::Shotgun) && [0.13, 0.30].iter().any(|t| (m.shot..m.shot + dt).contains(t)) {
        m.noise.push((Cue::Click, 1.2, 0.62));
    }
    m.shot += dt;
    m.kick.step(gun.map_or(18.0, |i| recoil(i).rate), dt);
    m.twist.step(gun.map_or(18.0, |i| recoil(i).rate * 0.8), dt);
    m.climb.chase(0.0, 7.0, dt);
    m.head.step(15.0, dt);
    m.brass = None;
    if let Some(i) = gun.filter(|_| fired) {
        let r = recoil(i);
        m.shot = 0.0;
        if m.fired {
            let (gain, speed) = tone(held, now.muffled);
            m.noise.push((Cue::Shot, gain, speed));
        }
        // Ствол уводит вбок не туда-сюда каждым выстрелом, а плавно плавает.
        m.rounds = m.rounds.wrapping_add(1);
        let n = m.rounds as f32;
        m.turn = (m.turn * 0.5 + 0.75 * (n * 1.27).sin() * (n * 0.41 + 0.8).cos()).clamp(-1.0, 1.0);
        // У глаз приклад упёрт в плечо: ствол почти не задирает, оружие только отходит назад.
        let calm = 1.0 - 0.72 * m.aim;
        m.kick.push(Vec3::new(0.004 * m.turn * calm, r.back * 0.08 * calm, r.back * (1.0 - 0.45 * m.aim)), r.rate);
        m.twist.push(Vec3::new(r.rise, 0.18 * r.rise * m.turn, -0.35 * r.rise * m.turn) * calm, r.rate * 0.8);
        m.climb.x += r.rise * 0.22 * calm;
        m.head.push(Vec3::new(r.head, r.head * 0.25 * m.turn, r.head * 0.7 * m.turn), 15.0);
    }
    if let Some((n, t)) = m.still {
        // Снимок: всё остановлено на этой секунде.
        let w = s.arm(held);
        if let Some(i) = gun {
            let r = recoil(i);
            (m.shot, m.kick, m.twist, m.head) = (t, default(), default(), default());
            m.kick.push(Vec3::new(0.004, r.back * 0.08, r.back), r.rate);
            m.twist.push(Vec3::new(r.rise, 0.18 * r.rise, -0.35 * r.rise), r.rate * 0.8);
            m.head.push(Vec3::new(r.head, r.head * 0.25, r.head * 0.7), 15.0);
            m.kick.step(r.rate, t);
            m.twist.step(r.rate * 0.8, t);
            m.head.step(15.0, t);
            m.fired = t < 0.05 && i != Item::Crossbow;
        } else {
            m.swing = Some(Swing { t, lead: w.lead, full: w.cooldown, way: n % strikes(held).len(), ..default() });
        }
        m.drawn = 9.0;
    }
    if let Some(w) = &mut m.swing {
        w.t += if still { 0.0 } else { dt };
        // Пока оружие летит, цель может сдвинуться: рука идёт туда, где она сейчас.
        if !w.landed {
            let reach = s.arm(held.filter(|i| melee(*i))).reach;
            let (met, far) = match s.touch(c.yaw, c.pitch) {
                Some(Touch::Body(_, d, _)) => (Met::Body, d - 0.24),
                Some(Touch::Block(_, d)) => (Met::Wall, d),
                _ => (Met::Air, reach - 0.24),
            };
            // Мимо бьют не на вытянутой руке: иначе рукав закрывает клинок.
            let far = -(far - length(held)).clamp(0.42, if met == Met::Air { 0.82 } else { 1.05 });
            // Прицел прошёл мимо тела — рука не дёргается к новой дальности, а доходит до неё.
            w.far = if w.far == 0.0 { far } else { w.far + (far - w.far) * (1.0 - (-28.0 * dt).exp()) };
            w.met = met;
            if w.t >= w.lead {
                w.landed = true;
                let side = if w.way % 2 == 0 { 1.0 } else { -1.0 };
                let heavy = stuck(held) * 0.12;
                m.head.push(match met {
                    Met::Air => Vec3::new(-0.25, 0.0, 0.35 * side) * heavy,
                    Met::Body => Vec3::new(-1.0, 0.25 * side, 0.9 * side) * heavy,
                    Met::Wall => Vec3::new(0.9, -0.4 * side, -side) * heavy,
                }, 15.0);
            }
        }
        if w.t > w.full + 0.8 {
            m.swing = None;
        }
    }
    let striking = m.swing.filter(|w| w.t < w.over(held));
    if news.0.iter().any(|f| f.0 == Fx::Swing && Vec3::from(f.1).distance_squared(p) < 0.3) && m.swing.is_none() && now.blow.is_none() {
        (m.toss, m.right) = (0.0, m.carry.is_some_and(usage::thrown));
    }
    m.toss += dt;
    // Бросил правой — следующую такую же вещь достаёт снизу.
    if m.right && m.carry.is_some() && (m.toss - dt..m.toss).contains(&TOSS) {
        m.drawn = 0.0;
    }

    // Дело. Партия шагает 30 раз в секунду, а руки идут каждый кадр: долю считаем сами и только сверяем с ней.
    let job = now.job.filter(|_| mine || !matches!(now.job, Some(Job::Reload)));
    let real = now.act.as_ref().map_or(0.0, |a| a.1.clamp(0.0, 1.0));
    let need = now.need.max(0.1);
    let slack = 1.6 / 30.0 / need;
    if job != m.job || real + 0.1 < m.done {
        (m.job, m.done, m.was) = (job, real, real);
    } else {
        m.was = m.done;
        m.done = (m.done + dt / need).clamp(real, real + slack).max(m.done.min(real + slack)).min(1.0);
    }
    let done = m.done;
    let reloading = gun.filter(|_| job == Some(Job::Reload));
    if let Some(i) = reloading {
        // Каждому движению свой щелчок: магазин вышел, сел, затвор лёг на место.
        let beats: &[(f32, f32)] = match i {
            _ if now.jammed => &[(0.38, 0.85), (0.46, 1.0), (0.72, 0.85), (0.80, 1.0)],
            Item::Shotgun | Item::Sawnoff | Item::Revolver => &[(0.60, 0.8)],
            Item::Crossbow => &[(0.50, 0.6), (0.92, 1.1)],
            _ => &[(0.17, 0.95), (0.67, 0.68), (0.89, 0.85), (0.915, 1.05)],
        };
        for (_, speed) in beats.iter().filter(|b| m.was < b.0 && done >= b.0) {
            m.noise.push((Cue::Click, 1.3, *speed));
        }
    }
    let using = if let Some(Job::Use(i)) = job { Some(i) } else { None };
    let vault = job == Some(Job::Vault);
    let on = |b: bool| if b { 1.0 } else { 0.0 };
    m.load.chase(on(reloading.is_some()), 20.0, dt);
    m.low.chase(on(job.is_some() && reloading.is_none()), 17.0, dt);
    m.vault.chase(on(vault), 24.0, dt);
    m.run.chase(on(me.running && me.moving && striking.is_none() && m.shot > 0.5), 13.0, dt);
    // Прицел: ровный ход за столько же секунд, сколько его поднимает партия, сглаженный на краях.
    let up = mine && now.sight > 0.0 && (now.sight >= m.sight || now.sight == 1.0);
    m.sight = now.sight;
    m.raise = (m.raise + if up { dt / s.arm(held).raise.max(0.05) } else { -dt / 0.2 }).clamp(0.0, 1.0);
    m.aim = if gun.is_some() { soft(m.raise) } else { 0.0 };
    let aim = m.aim;
    m.draw.chase(now.draw, if now.draw < m.draw.x { 70.0 } else { 30.0 }, dt);
    let drawn = m.draw.x.clamp(0.0, 1.0);

    // Руки отстают от скорости поворота и догоняют взгляд. Мышь шлёт поворот неровно, пружина это сглаживает.
    let look = Vec2::new(c.yaw, c.pitch);
    let turn = Vec2::new((look.x - m.look.x + PI).rem_euclid(TAU) - PI, look.y - m.look.y);
    let first = m.feet.is_nan();
    m.look = look;
    let speed = if dt > 0.0 && !first { (turn / dt * 0.030).clamp(Vec2::splat(-0.11), Vec2::splat(0.11)) } else { Vec2::ZERO };
    m.lag.chase(speed.extend(0.0), 15.0, dt);
    let lag = m.lag.at.truncate() * (1.0 - 0.75 * aim);
    // В падении руки всплывают, на земле приседают.
    let fall = if dt > 0.0 && !first { ((p.y - m.feet) / dt).clamp(-7.0, 5.0) } else { 0.0 };
    m.feet = p.y;
    m.heave.chase(Vec3::Y * fall * -0.010, 11.0, dt);

    // Лестница: каждая рука держится за свою перекладину, когда та уходит, тянется к следующей.
    let ahead = eye.rotation * Vec3::NEG_Z;
    let ladder = climb(s.world(), p, ahead).filter(|_| !me.down && me.fallen.is_none());
    for k in 0..2 {
        let fights = k == 1 && (striking.is_some() || m.shot < 0.6 || now.draw > 0.0);
        let to = on(ladder.is_some() && !fights);
        if ladder.is_some() && m.hang[k].x < 0.02 {
            // Первый раз берётся за то, что перед грудью; руки идут через две перекладины, в очередь.
            let n = if m.hang[1 - k].x > 0.02 { m.reach[1 - k].n + if m.reach[1 - k].n as f32 * RUNG.0 + RUNG.1 > eye.translation.y { -2 } else { 2 } } else { ((eye.translation.y + 0.2 - RUNG.1) / RUNG.0).round() as i32 };
            m.reach[k] = Reach { n, from: Vec3::ZERO, t: 1.0 };
        }
        if let Some(l) = ladder {
            let r = &mut m.reach[k];
            let y = l.grip(k, r.n).y - eye.translation.y;
            let next = if y < -0.44 { 4 } else if y > 0.62 { -4 } else { 0 };
            if next != 0 && r.t >= 1.0 {
                (r.from, r.t) = (l.grip(k, r.n), 0.0);
                r.n += next;
            }
            if r.t < 1.0 {
                r.t += dt / 0.17;
                if r.t >= 1.0 {
                    m.noise.push((Cue::Rung, 1.0, if k == 0 { 1.0 } else { 1.08 }));
                }
            }
        }
        m.hang[k].chase(to, 22.0, dt);
    }
    let hang = m.hang.map(|h| h.x.clamp(0.0, 1.0));

    // Общее положение: покой, шаг, дыхание, бег, отставание от взгляда.
    let rest = rest(held);
    // Шаг — половина оборота; руки чуть запаздывают за ногами.
    let step = rig.time - 0.45;
    let walk = rig.bob * (1.0 - 0.8 * aim);
    let bob = Vec3::new(step.sin() * 0.013, -(step * 2.0).cos() * 0.0065, 0.0) * walk;
    let t = time.elapsed_secs();
    let breath = Vec3::new((t * 0.8).sin() * 0.0016, (t * 1.5).sin() * 0.0028, 0.0) * (1.0 - 0.7 * aim);
    let run = m.run.x;
    let run = Transform::from_translation(Vec3::new(-0.03, -0.075, 0.05) * run + Vec3::new(step.sin() * 0.030, -(step * 2.0).cos() * 0.014, 0.0) * run).with_rotation(Quat::from_euler(EulerRot::YXZ, (0.55 + 0.05 * step.sin()) * run, -0.28 * run, (0.25 + 0.05 * step.sin()) * run));
    let sway = Quat::from_euler(EulerRot::YXZ, -lag.x * 0.8 + step.sin() * 0.008 * walk, -lag.y * 0.8 - (step * 2.0).cos() * 0.006 * walk, lag.x * 0.6 + step.sin() * 0.016 * walk);
    // Смена оружия: вниз с ускорением, вверх с небольшим перелётом.
    let rise = (m.drawn / COME).clamp(0.0, 1.0);
    let hide = m.leave.map_or((1.0 - rise).powi(2) * (1.0 - 1.5 * rise), |t| (t / LEAVE).clamp(0.0, 1.0).powi(2));
    let low = m.low.x.max(if hang[1] > 0.5 { hang[0] } else { 0.0 });
    let base = Transform {
        translation: bob + breath + run.translation + m.heave.at + Vec3::new(lag.x * 0.14, -lag.y * 0.12, 0.0) + Vec3::NEG_Y * 0.42 * low + Vec3::new(0.03, -0.42, 0.07) * hide,
        rotation: sway * run.rotation * Quat::from_rotation_x(-0.7 * low) * Quat::from_euler(EulerRot::YXZ, 0.25 * hide, -0.75 * hide, -0.30 * hide),
        scale: Vec3::ONE,
    };
    // Поворот идёт вокруг самого оружия, а не вокруг глаз.
    let around = |t: Transform| Transform { translation: t.translation + base.translation, rotation: base.rotation * t.rotation, scale: Vec3::ONE };

    let tag = held.map_or(0, |i| i as u32 + 1);
    let (tool, lead) = if let Some(i) = gun {
        let l = m.load.x.clamp(0.0, 1.0);
        // К глазам оружие идёт дугой снизу.
        let to = aimed(i);
        let ready = Transform::from_translation(rest.translation.lerp(to.translation, aim) - Vec3::Y * 0.022 * (aim * PI).sin()).with_rotation(rest.rotation.slerp(to.rotation, aim));
        let moved = reloading.filter(|_| !now.jammed).and_then(|i| usage::handling(i, done));
        let (yaw, pitch, roll) = match i {
            Item::Pistol | Item::Pistol45 => (0.30, 0.34, 0.50),
            Item::Revolver => (0.10, 0.50, 0.30),
            Item::Shotgun => (0.16, 0.36, 0.62),
            Item::Sawnoff => (0.20, -0.10, 0.22),
            Item::Crossbow => (0.10, -0.42, 0.10),
            _ => (0.30, 0.34, 0.46),
        };
        let t = if let Some(h) = moved {
            Transform { translation: ready.translation + h.translation, rotation: h.rotation * ready.rotation, scale: Vec3::ONE }
        } else {
            // Патрон вошёл, тетиву тянут, затвор дёргают: оружие отвечает на каждое усилие.
            let push = match i {
                _ if reloading.is_none() => Vec3::ZERO,
                _ if now.jammed => Vec3::new(0.0, 0.004, 0.030) * bump(done, 0.22, 0.38, 0.46).max(bump(done, 0.54, 0.72, 0.80)),
                Item::Crossbow => Vec3::new(0.0, -0.030, 0.034) * bump(done, 0.12, 0.48, 0.60) + Vec3::Y * 0.010 * bump(done, 0.86, 0.92, 1.0),
                _ => Vec3::new(0.008, 0.020, -0.012) * bump(done, 0.48, 0.61, 0.85) - Vec3::Y * 0.010 * bump(done, 0.0, 0.25, 0.5),
            };
            let load = Quat::from_euler(EulerRot::YXZ, yaw * l, (pitch + push.z * 2.5 + push.y * 3.0) * l, roll * l);
            Transform { translation: ready.translation + (if matches!(i, Item::Shotgun | Item::Sawnoff | Item::Revolver) { Vec3::new(-0.07, 0.065, 0.0) } else { Vec3::new(-0.05, 0.035, 0.03) }) * l + push, rotation: load * ready.rotation, scale: Vec3::ONE }
        };
        let t = Transform { translation: t.translation + Vec3::new(0.03, 0.04, -0.06) * drawn * (1.0 - aim) + Vec3::Z * 0.02 * drawn * aim, rotation: Quat::from_rotation_z(0.30 * drawn * (1.0 - aim)) * t.rotation, scale: Vec3::ONE };
        // Перезарядка и удар прикладом — отдельные движения.
        let id = tag + if striking.is_some() { SWINGS + 100 * (m.count as u32 % 50) } else if moved.is_some() { RELOADS } else { GRIPS };
        (striking.map_or(t, |w| w.place(held, rest)), id)
    } else {
        let t = striking.filter(|_| held.is_some()).map_or(rest, |w| w.place(held, rest));
        (t, tag + if striking.is_some() { SWINGS + 100 * (m.count as u32 % 50) } else { GRIPS })
    };
    // К касанию переход уже кончился: удар приходится точно туда, куда бьют.
    let quick = striking.map_or(0.20, |w| (w.lead * 0.85).min(0.16));
    let mut tool = if still { tool } else { m.pass.ease(lead, tool, quick, dt) };
    if gun.is_some() {
        tool.translation += m.kick.at;
        let climb = m.climb.x;
        tool.rotation = Quat::from_euler(EulerRot::YXZ, m.twist.at.y, m.twist.at.x + climb, m.twist.at.z) * tool.rotation;
    }
    let tool = around(tool);
    m.tool = tool;

    // Вещь в правой руке, пока рука свободна: за делом, броском и на лестнице её убирают.
    let mut bring = None;
    let mut look = Scene { tool, tool_on: held.is_some() && hang[1] < 0.8 && m.low.x < 0.93, hands: [0, 1].map(|k| (parked(k), PARKED)), shoulders: [0, 1].map(|k| Vec3::new(SHOULDER.x * sign(k), SHOULDER.y, SHOULDER.z)), poles: [Vec3::new(-0.6, -0.9, 0.25), Vec3::new(0.6, -0.9, 0.25)], slide: Transform::IDENTITY, slide_on: true, bare: false, mag: Some(Vec3::ZERO), round: None, muffled: mine && now.muffled, draw: None, goods: vec![], flip: Transform::IDENTITY };
    match held {
        None if striking.is_none() && let Some((i, (f, t, lid))) = m.carry.and_then(|i| Some((i, usage::carry(i)?))) => {
            // Наклоняется вокруг самой вещи, как и оружие.
            let c = f.at;
            let around = |p: Vec3| c + base.translation + base.rotation * (p - c);
            let f = Fist { at: around(f.at), turn: base.rotation * f.turn, ..f };
            let body = Transform { translation: around(t.translation), rotation: base.rotation * t.rotation, ..t };
            look.hands[1] = (f, GRIPS + 500 + i as u32);
            // Где вещь относительно кисти: дальше она идёт за кистью.
            let free = m.low.x < 0.6 && hang[1] < 0.5 && !(m.right && m.toss < TOSS);
            bring = free.then(|| (i, lid, Transform::from_translation(f.at).with_rotation(f.turn).to_matrix().inverse() * body.to_matrix()));
        }
        None => {
            // Кулаки: каждая рука сама по себе, бьёт то одна, то другая.
            let guard = |k: usize| Transform::from_xyz(rest.translation.x * sign(k), rest.translation.y - 0.015 * (1.0 - sign(k)), rest.translation.z + 0.02 * (1.0 - sign(k))).with_rotation(pose([-0.12 * sign(k), 0.42, -0.9], [0.45 * sign(k), -0.85, -0.3]));
            for k in 0..2 {
                let hits = striking.filter(|w| (w.way == 0) == (k == 0));
                // Пока одна рука бьёт, другая прикрывает лицо.
                let cover = striking.filter(|_| hits.is_none()).map_or(0.0, |w| (w.t / w.over(None) * PI).sin().max(0.0));
                let mut t = hits.map_or(guard(k), |w| w.place(held, guard(k)));
                t.translation += Vec3::new(-0.03 * sign(k), 0.04, 0.03) * cover;
                let t = around(t);
                let thumb = t.rotation * Vec3::Y;
                look.hands[k] = (Fist::new(t.translation, t.rotation * Vec3::NEG_Z, thumb, FIST), if hits.is_some() { SWINGS + m.count as u32 % 50 } else { GRIPS });
            }
        }
        Some(i) => {
            let near = [0, 1].map(|k| look.shoulders[k] + look.poles[k].normalize() * 0.22);
            for (k, g) in grips(i).into_iter().enumerate() {
                if let Some(mut g) = g {
                    if k == 1 {
                        g.at += clear(i) * aim * (1.0 - m.load.x.clamp(0.0, 1.0));
                    }
                    let f = g.on(&tool);
                    look.hands[k] = (if melee(i) { f.ease(near[k]) } else { f }, GRIPS + tag);
                }
            }
            let empty = mine && matches!(now.ammo, Some((Some(0), _)));
            let jammed = mine && now.jammed;
            match i {
                Item::Knife | Item::Machete | Item::Crowbar => {
                    // Свободная левая в замахе идёт навстречу, для равновесия.
                    if let Some(w) = striking {
                        let x = (w.t / w.over(held) * PI).sin().max(0.0);
                        let at = Vec3::new(-0.27, -0.46 + 0.20 * x, -0.40);
                        look.hands[0] = (Fist::new(at + base.translation, Vec3::new(0.35, 0.55, -0.75), Vec3::new(0.7, 0.6, 0.2), LOOSE), SWINGS);
                    }
                }
                _ if bow(i) => {
                    let has = matches!(now.ammo, Some((_, n)) if n > 0);
                    look.draw = Some(drawn);
                    look.slide_on = false;
                    // Правая тянет тетиву к щеке; стрелы нет — опущена.
                    let nock = Vec3::new(0.0, 0.0, 0.09 + 0.30 * drawn);
                    let back = grips(i)[1].map(|g| Fist { at: Vec3::new(0.012, 0.0, 0.01) + nock, ..g }.on(&tool));
                    let idle = Fist::new(Vec3::new(0.30, -0.40, -0.36) + base.translation, Vec3::new(-0.3, 0.5, -0.8), Vec3::new(-0.7, 0.6, 0.0), LOOSE);
                    let busy = has && m.shot > 0.35;
                    look.hands[1] = if let Some(b) = back.filter(|_| busy) { (b, GRIPS + tag) } else { (idle, GRIPS) };
                    look.round = busy.then_some((Bit::Arrow, Vec3::new(0.0, 0.006, -0.28 + 0.30 * drawn)));
                }
                _ => {
                    let l = reloading.map(|i| loading(i, done, jammed));
                    let loads = l.is_some();
                    let mut slide = cycle(i, m.shot);
                    // Последний патрон: затвор остаётся позади.
                    if matches!(i, Item::Pistol | Item::Pistol45 | Item::Carbine) && empty && !jammed {
                        slide = 1.0;
                    }
                    if jammed {
                        slide = 0.45;
                    }
                    let ready = !empty;
                    (look.slide_on, look.bare) = (true, false);
                    if i == Item::Crossbow {
                        (look.slide_on, look.bare) = (ready, !ready);
                        look.mag = ready.then_some(Vec3::ZERO);
                    }
                    if let Some(l) = l {
                        look.hands[0] = (l.left.on(&tool), RELOADS + tag);
                        if let Some(r) = l.right {
                            look.hands[1].0 = r.on(&tool);
                        }
                        slide = if done > 0.78 || jammed || i == Item::Shotgun { l.slide } else { slide.max(l.slide) };
                        look.mag = l.mag;
                        look.round = l.round.map(|r| (if i == Item::Revolver { Bit::Bullet } else { Bit::Shell }, r));
                        if i == Item::Crossbow {
                            (look.slide_on, look.bare) = (l.slide > 0.9, l.slide <= 0.9);
                        }
                    }
                    let open = m.load.x.clamp(0.0, 1.0);
                    look.slide = match i {
                        // Барабан проворачивается к следующей каморе, при зарядке откинут влево.
                        Item::Revolver => {
                            let spin = Quat::from_rotation_z(TAU / 6.0 * (1.0 - soft(m.shot / 0.18)));
                            let axis = Vec3::new(0.0, 0.079, 0.0);
                            Transform::from_translation(axis - spin * axis + Vec3::new(-0.044, -0.004, 0.0) * open).with_rotation(spin)
                        }
                        Item::Sawnoff => {
                            let hinge = Vec3::new(0.0, 0.052, -0.095);
                            let q = Quat::from_rotation_x(-0.62 * open);
                            Transform::from_translation(hinge - q * hinge).with_rotation(q)
                        }
                        Item::Crossbow => Transform::IDENTITY,
                        _ => Transform::from_xyz(0.0, 0.0, travel(i) * slide),
                    };
                    if i == Item::Shotgun && !loads {
                        // Цевьё ходит вместе с рукой.
                        if let Some(g) = grips(i)[0] {
                            look.hands[0].0 = Fist { at: g.at + Vec3::Z * travel(i) * slide, ..g }.on(&tool);
                        }
                    }
                    // Дробовик выбрасывает гильзу, когда цевьё дошло назад, остальные — сразу.
                    let out = if i == Item::Shotgun { (m.shot - dt..m.shot).contains(&0.2) } else { fired || still && m.fired };
                    if out && let Some((at, size)) = port(i) {
                        let world = |v: Vec3| eye.transform_point(tool.transform_point(v));
                        let way = eye.rotation * tool.rotation * Vec3::new(1.6 + 0.5 * m.turn, 1.3, 0.35);
                        m.brass = Some((world(at), way, size));
                    }
                    m.muzzle = eye.transform_point(tool.transform_point(muzzle(i) + if now.muffled { Vec3::NEG_Z * 0.155 } else { Vec3::ZERO }));
                }
            }
        }
    }
    // Нож достают с переворотом в пальцах.
    if held == Some(Item::Knife) && m.drawn < 0.46 && striking.is_none() {
        let x = part(m.drawn, 0.06, 0.46);
        let (q, grip) = (Quat::from_rotation_x(TAU * (1.0 - x)), Vec3::new(0.0, 0.031, -0.035));
        look.flip = Transform::from_translation(grip - q * grip).with_rotation(q);
        look.hands[1].0.curl = GRIP - 0.75 * (x * PI).sin();
    }
    // Бросок: левой, а то, что держат в правой, — правой. Из-за плеча вперёд и вниз.
    if m.toss < TOSS {
        let x = m.toss / TOSS;
        let at = track(x, &[(0.0, Vec3::new(-0.24, 0.02, -0.16)), (0.30, Vec3::new(-0.10, 0.02, -0.70)), (0.60, Vec3::new(-0.02, -0.26, -0.62)), (1.0, Vec3::new(-0.24, -0.50, -0.36))]);
        let (k, flip) = if m.right { (1, Vec3::new(-1.0, 1.0, 1.0)) } else { (0, Vec3::ONE) };
        look.hands[k] = (Fist::new(at * flip, Vec3::new(0.05, 0.75 - 1.5 * x, -0.8) * flip, Vec3::new(0.95, 0.2, 0.0) * flip, if x < 0.2 { HOLD } else { OPEN }), TOSSES);
    }
    // Еда, питьё, лечение: оружие опущено, обе руки заняты вещью.
    let mut nod = 0.0;
    // Вещь в руке сначала уходит вниз, как оружие, и только потом начинается дело.
    if let Some(i) = using.filter(|_| bring.is_none()) {
        let (shoulder, pole) = (look.shoulders[0], look.poles[0]);
        let arm = |f: Fist| {
            let wrist = f.at + f.turn * (WRIST - palm(0));
            (wrist, elbow(shoulder, wrist, pole).0)
        };
        let show = usage::play(i, done * need, need, arm);
        let shift = bob + breath + m.heave.at + Vec3::new(lag.x * 0.10, -lag.y * 0.08, 0.0);
        for (k, h) in show.hands.into_iter().enumerate() {
            look.hands[k] = h.map_or((parked(k), PARKED), |h| (Fist { at: h.at + shift, ..h }, USES + i as u32));
        }
        look.goods = show.things.into_iter().map(|(g, t)| (g, Transform { translation: t.translation + shift, ..t })).collect();
        nod = show.nod;
    }
    m.nod += (nod - m.nod) * (1.0 - (-14.0 * dt).exp());
    // Переходы: рука не перескакивает от одного дела к другому. Пальцы сжимаются тоже не разом.
    for k in 0..2 {
        let (f, id) = look.hands[k];
        if !still && !first {
            let t = m.wrists[k].ease(id, Transform::from_translation(f.at).with_rotation(f.turn), if id >= SWINGS { quick } else { 0.18 }, dt);
            look.hands[k].0 = Fist { at: t.translation, turn: t.rotation, curl: m.curls[k].chase(f.curl, 26.0, dt) };
        }
    }
    // Перелезает: ладони ложатся на край и уходят вниз, пока тело поднимается.
    let over = m.vault.x.clamp(0.0, 1.0);
    if over > 0.03 {
        for k in 0..2 {
            let at = Vec3::new(0.21 * sign(k), track(done, &[(0.0, Vec3::Y * 0.05), (0.25, Vec3::Y * -0.06), (1.0, Vec3::Y * -0.62)]).y, -0.52);
            let f = Fist::new(at, Vec3::new(-0.12 * sign(k), 0.12, -1.0), Vec3::new(-sign(k), 0.05, 0.0), OPEN);
            look.hands[k].0 = look.hands[k].0.mix(f, over);
        }
    }
    // Лестница: из мира в оси камеры. Плечи поворачиваются к стене, а не за взглядом.
    let back = eye.rotation.inverse();
    let inside = |v: Vec3| back * (v - eye.translation);
    if let Some(l) = ladder {
        let side = l.wall.cross(Vec3::Y);
        for k in 0..2 {
            let w = hang[k];
            let r = m.reach[k];
            let to = l.grip(k, r.n);
            let x = soft(r.t);
            // В воздухе рука отходит от перекладин и раскрывается.
            let at = if r.t < 1.0 { r.from.lerp(to, x) - l.wall * 0.09 * (x * PI).sin() } else { to };
            let mut f = l.fist(k, at);
            f.at = inside(at);
            f.turn = back * f.turn;
            f.curl -= (GRIP - LOOSE) * (r.t.clamp(0.0, 1.0) * PI).sin();
            look.hands[k].0 = look.hands[k].0.mix(f, w);
            let shoulder = back * (side * sign(k) * 0.20 + Vec3::Y * -0.27 - l.wall * 0.10);
            look.shoulders[k] = look.shoulders[k].lerp(shoulder, w);
            look.poles[k] = look.poles[k].lerp(back * (side * sign(k) * 0.7 - Vec3::Y * 0.8 - l.wall * 0.3), w);
        }
    }

    if let Some((i, lid, rel)) = bring.filter(|_| over < 0.3) {
        let f = look.hands[1].0;
        let t = Transform::from_matrix(Transform::from_translation(f.at).with_rotation(f.turn).to_matrix() * rel);
        look.goods.push((Thing::Body(i), t));
        if lid {
            look.goods.push((Thing::Lid(i), t));
        }
    }

    let alive = !me.down && me.fallen.is_none() && !film.on;
    let arms: [Option<(Fist, Vec3, Vec3, Vec3)>; 2] = std::array::from_fn(|k| {
        let f = look.hands[k].0;
        // Свободная кисть за краем экрана: рисовать её незачем.
        let idle = look.hands[k].1 == PARKED && f.at.y < -0.58;
        let wrist = f.at + f.turn * (WRIST - palm(k));
        let (e, sh) = elbow(look.shoulders[k], wrist, look.poles[k]);
        (alive && !idle).then_some((f, wrist, e, sh))
    });
    let cords = held.filter(|i| bow(*i)).map(|i| {
        let h = if i == Item::SportBow { 0.571 } else { 0.415 };
        let nock = look.tool.transform_point(Vec3::new(0.0, 0.0, 0.09 + 0.30 * look.draw.unwrap_or(0.0)));
        [false, true].map(|up| (nock, look.tool.transform_point(Vec3::new(0.0, if up { h } else { -h }, 0.088))))
    });
    let show = alive && look.tool_on;
    for (mut t, mut v, what) in &mut own {
        let to = match what {
            (Some(Held(i, part)), ..) if show && Some(*i) == held => match part {
                Part::Frame => Some(look.tool * look.flip),
                Part::Slide => look.slide_on.then(|| look.tool * look.slide),
                Part::Mag => look.mag.map(|d| look.tool * Transform::from_translation(d)),
                Part::Bare => look.bare.then_some(look.tool),
            },
            (_, Some(Palm(k, n)), ..) => arms[*k].filter(|a| level(a.0.curl) == *n).map(|a| Transform::from_translation(a.0.at).with_rotation(a.0.turn)),
            (_, _, Some(Fore(k)), ..) => arms[*k].map(|(_, w, e, _)| Transform::from_translation(w).with_rotation(Quat::from_rotation_arc(Vec3::Z, (e - w).normalize_or(Vec3::Z)))),
            (_, _, _, Some(Upper(k)), ..) => arms[*k].map(|(_, _, e, s)| Transform::from_translation(e).with_rotation(Quat::from_rotation_arc(Vec3::Z, (s - e).normalize_or(Vec3::Z)))),
            (.., Some(bit), _) if show => match bit {
                Bit::Muffler => held.filter(|_| look.muffled).map(|i| look.tool * Transform::from_translation(muzzle(i))),
                Bit::Cord(up) => cords.map(|c| c[usize::from(*up)]).map(|(a, b)| Transform::from_translation(a).with_rotation(Quat::from_rotation_arc(Vec3::NEG_Z, (b - a).normalize())).with_scale(Vec3::new(1.0, 1.0, a.distance(b)))),
                _ => look.round.filter(|r| r.0 == *bit).map(|r| look.tool * Transform::from_translation(r.1)),
            },
            (.., Some(Good(g))) if alive => look.goods.iter().find(|x| x.0 == *g).map(|x| x.1),
            _ => None,
        };
        v.set_if_neq(if to.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        if let Some(to) = to {
            *t = to;
        }
    }
}

/// Под крышей руки темнеют вместе с комнатой.
fn shade(mut commands: Commands, s: Res<Session>, time: Res<Time>, mut m: ResMut<Moves>, all: Query<(Entity, &MeshTag), With<Own>>) {
    let to = sky_at(&s, Vec3::from(s.now().people[s.me()].p));
    m.sky += (to - m.sky) * (1.0 - (-5.0 * time.delta_secs()).exp());
    if m.sky == 0.0 || time.delta_secs() == 0.0 {
        m.sky = to;
    }
    let mark = tag(m.sky, 0.0, 0);
    for (e, _) in all.iter().filter(|a| *a.1 != mark) {
        commands.entity(e).insert(mark.clone());
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Moves>()
        .add_systems(Startup, setup)
        .add_systems(PostStartup, attach)
        .add_systems(OnEnter(Phase::Play), |mut m: ResMut<Moves>| *m = Moves { still: m.still, ..default() })
        .add_systems(Update, (hand.in_set(Placed), shade).chain().after(crate::player::camera).after(crate::effects::drain).run_if(in_state(Phase::Play)));
}
