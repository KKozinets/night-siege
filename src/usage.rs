//! Руки за едой, питьём и лечением: где кисти, вещь и крышка в каждый миг дела. Рисует это `hands`.
//! Оси камеры: x вправо, y вверх, вперёд −z. Рот — чуть ниже и ближе нижнего края экрана.
use crate::{
    arms,
    grasp::{Fist, sign},
    motion::{part, path, poses},
    props,
    shapes::{Block, Ink, Stuff},
};
use bevy::prelude::*;
use sim::Item;
use std::f32::consts::{PI, TAU};

/// Чего нет в обычных моделях или что двигается отдельно.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Thing {
    Body(Item),
    /// Пробка бутылки, крышка банки.
    Lid(Item),
    Spoon,
    Pill,
    /// Намотанное на предплечье и полоса, которая тянется к рулону. true — жгут.
    Sleeve(bool),
    Strip(bool),
}

/// Как едят, пьют и лечатся.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Way {
    Drink,
    Spoon,
    Bite,
    Swallow,
    Wrap,
    /// Держат одной и возятся другой.
    Tinker,
}
fn way(i: Item) -> Way {
    use Item::*;
    match i {
        Water | RawWater => Way::Drink,
        Can => Way::Spoon,
        Bread | Sausage | Rusk => Way::Bite,
        Antibiotic | Painkiller | Charcoal => Way::Swallow,
        Bandage | Medkit | Tourniquet | Splint => Way::Wrap,
        _ => Way::Tinker,
    }
}
const ALL: [Item; 16] = [Item::Water, Item::RawWater, Item::Can, Item::Bread, Item::Sausage, Item::Rusk, Item::Antibiotic, Item::Painkiller, Item::Charcoal, Item::Bandage, Item::Medkit, Item::Tourniquet, Item::Splint, Item::Burner, Item::Grain, Item::Tablets];
/// Что бросают: в руке это видно, а дела с этим нет.
const THROWN: [Item; 5] = [Item::Bottle, Item::Stone, Item::Firecracker, Item::Molotov, Item::Grenade];

const GAUZE: Ink = Ink::new([0.66, 0.64, 0.58], Stuff::Cloth);
const ORANGE: Ink = Ink::new([0.62, 0.22, 0.03], Stuff::Cloth);
const STEEL: Ink = Ink::new([0.42, 0.43, 0.45], Stuff::Steel);

/// Модели для рук. Бутылка и банка разобраны на тело и крышку.
pub fn models() -> Vec<(Thing, Vec<Block>)> {
    let b = Block::new;
    let mut v = vec![];
    for i in ALL {
        let mut all = props::blocks(i);
        match way(i) {
            Way::Drink => {
                v.push((Thing::Lid(i), all.extract_if(.., |b| b.part == props::LID).collect()));
                // Тёмное горлышко под пробкой.
                all.push(b([0.0, 0.2355, 0.0], [0.024, 0.002, 0.024], Ink::new([0.02, 0.03, 0.035], Stuff::Paint)).tube(1));
            }
            Way::Spoon => {
                v.push((Thing::Lid(i), all.extract_if(.., |b| b.part == props::LID).map(|b| b.lift(0.0015)).collect()));
                // Под крышкой тушёнка.
                all.push(b([0.0, 0.1154, 0.0], [0.089, 0.0014, 0.089], Ink::new([0.085, 0.032, 0.016], Stuff::Wet)).tube(1));
            }
            // Хлеб и колбаса без отрезанных кусков рядом, сухарь один.
            Way::Bite if i == Item::Rusk => {
                let (crust, crumb) = (Ink::new([0.36, 0.18, 0.06], Stuff::Paint).rough(0.95), Ink::new([0.52, 0.32, 0.13], Stuff::Paint).rough(0.95));
                all = vec![b([0.0, 0.0, 0.0], [0.11, 0.024, 0.062], crust).bevel(0.009), b([0.0, 0.002, 0.0], [0.098, 0.0245, 0.05], crumb).bevel(0.006)];
            }
            Way::Bite => all.retain(|b| b.part != props::ASIDE),
            _ => {}
        }
        v.push((Thing::Body(i), all));
    }
    v.extend(THROWN.map(|i| (Thing::Body(i), props::blocks(i).into_iter().filter(|b| b.part != props::ASIDE).collect())));
    // Остальное только носят: то, что лежит рядом с вещью, в руку не берут.
    for i in sim::ALL_ITEMS {
        if !ALL.contains(&i) && !THROWN.contains(&i) && !i.arm() && carry(i).is_some() {
            v.push((Thing::Body(i), props::blocks(i).into_iter().filter(|b| b.part != props::ASIDE).collect()));
        }
    }
    v.push((Thing::Spoon, vec![b([0.0, 0.0, -0.045], [0.007, 0.0035, 0.10], STEEL).bevel(0.0012), b([0.0, 0.0, -0.115], [0.005, 0.004, 0.05], STEEL).bevel(0.0012), b([0.0, -0.003, -0.155], [0.028, 0.010, 0.042], STEEL).ball()]));
    v.push((Thing::Pill, vec![b([0.0; 3], [0.013, 0.009, 0.013], Ink::new([0.66, 0.65, 0.6], Stuff::Paint)).ball(), b([0.014, 0.001, 0.007], [0.013, 0.009, 0.013], Ink::new([0.66, 0.65, 0.6], Stuff::Paint)).ball()]));
    for (tight, ink) in [(false, GAUZE), (true, ORANGE)] {
        // Витки внахлёст: каждый чуть повёрнут, длина рукава 1.
        let turns = (0..7).map(|k| b([0.0, 0.0, (k as f32 + 0.5) / 7.0 - 0.5], [0.112 + 0.004 * (k % 2) as f32, 0.112 + 0.004 * (k % 2) as f32, 0.17], ink.dim([1.0, 0.9, 0.96][k % 3])).tube(2));
        v.push((Thing::Sleeve(tight), turns.collect()));
        v.push((Thing::Strip(tight), vec![b([0.0, 0.0, -0.5], [0.055, 0.0025, 1.0], ink.dim(0.95))]));
    }
    if !crate::canvas::phone() {
        v.iter_mut().for_each(|m| m.1.iter_mut().for_each(|b| *b = b.round()));
    }
    v
}

/// Всё, что видно в этот миг.
#[derive(Default)]
pub struct Play {
    pub hands: [Option<Fist>; 2],
    pub things: Vec<(Thing, Transform)>,
    /// Насколько запрокинута голова, радиан.
    pub nod: f32,
}

/// Кисть обхватила круглую вещь толщиной 2r: ось вещи вдоль большого пальца, ладонь прижата к её боку.
fn clasp(k: usize, middle: Vec3, r: f32, knuckles: Vec3, thumb: Vec3) -> Fist {
    let f = Fist::new(middle, knuckles, thumb, (1.55 - r * 17.0).clamp(0.45, 1.5));
    let palm = f.turn * Vec3::X * -sign(k);
    Fist { at: middle - palm * (r - 0.014).max(0.0), ..f }
}
/// Вещь стоит вдоль up, повёрнута к глазам лицом.
fn upright(at: Vec3, up: Vec3) -> Transform {
    Transform::from_translation(at).with_rotation(Quat::from_rotation_arc(Vec3::Y, up.normalize()))
}
fn at<const N: usize>(t: f32, k: [(f32, [f32; 3]); N]) -> Vec3 {
    path(t, &k).into()
}
/// Рот.
const LIPS: Vec3 = Vec3::new(0.0, -0.135, -0.035);
/// Бросают ли эту вещь.
pub fn thrown(i: Item) -> bool {
    THROWN.contains(&i)
}
/// Вещь из выбранной ячейки в правой руке: кисть, тело вещи, на месте ли крышка. None — для такой вещи модели в руке нет.
pub fn carry(i: Item) -> Option<(Fist, Transform, bool)> {
    use Item::*;
    let knuckles = Vec3::new(-0.62, 0.05, -0.78);
    let up = Vec3::new(-0.10, 0.96, 0.20).normalize();
    // Вещь стоит в кулаке: середина хвата, сколько от неё до дна модели, радиус, размер.
    let stand = |c: [f32; 3], low: f32, r: f32, size: f32| {
        let c = Vec3::from(c);
        (clasp(1, c, r, knuckles, up), Transform { scale: Vec3::splat(size), ..upright(c - up * low, up) })
    };
    // Лежачая модель поставлена на торец: её ось вдоль z и середина на высоте high, хвостом влево.
    let roll = |c: [f32; 3], high: f32, r: f32, size: f32| {
        let c = Vec3::from(c);
        let q = Quat::from_rotation_arc(Vec3::Z, up) * Quat::from_rotation_z(PI);
        (clasp(1, c, r, knuckles, up), Transform { translation: c - q * Vec3::Y * high * size, rotation: q, scale: Vec3::splat(size) })
    };
    let (fist, body) = match i {
        Water | RawWater | Bottle | Molotov => stand([0.20, -0.235, -0.45], 0.095, 0.044, 1.0),
        Can => stand([0.19, -0.205, -0.43], 0.05, 0.051, 1.0),
        Burner | Grain => stand([0.19, -0.215, -0.44], 0.05, 0.056, 0.85),
        Grenade => stand([0.18, -0.19, -0.42], 0.045, 0.037, 1.0),
        Stone => stand([0.18, -0.19, -0.42], 0.025, 0.036, 1.0),
        Bandage => roll([0.18, -0.185, -0.41], 0.046, 0.041, 0.9),
        Firecracker => roll([0.18, -0.185, -0.41], 0.015, 0.040, 1.0),
        Bread | Sausage | Rusk => {
            let p = bite(i, 0.0);
            let off = Vec3::new(0.075, -0.03, -0.05);
            let (h, t) = (p.hands[1]?, p.things[0].1);
            (Fist { at: h.at + off, ..h }, Transform { translation: t.translation + off, ..t })
        }
        Antibiotic | Painkiller | Charcoal | Tablets => {
            let c = Vec3::new(0.14, -0.17, -0.40);
            (Fist::new(c + Vec3::new(0.045, 0.0, 0.004), Vec3::new(-0.82, 0.10, -0.50), Vec3::new(-0.15, 0.95, 0.20), 0.85), Transform::from_translation(c).with_rotation(Quat::from_euler(EulerRot::ZXY, 0.0, 0.9, -0.25)))
        }
        // Чемоданчик висит на ручке, крестом к глазам.
        Medkit => {
            let (c, size) = (Vec3::new(0.17, -0.17, -0.50), 0.75);
            let q = Quat::from_rotation_y(0.18) * Quat::from_mat3(&Mat3::from_cols(Vec3::NEG_X, Vec3::Z, Vec3::Y));
            (clasp(1, c, 0.014, Vec3::new(0.0, -0.25, -0.97), Vec3::NEG_X), Transform { translation: c - q * Vec3::new(0.0, 0.046, 0.128) * size, rotation: q, scale: Vec3::splat(size) })
        }
        // Жгут держат за бок кольца, шину — за середину.
        Tourniquet => {
            let c = Vec3::new(0.18, -0.18, -0.42);
            let q = Quat::from_mat3(&Mat3::from_cols(Vec3::NEG_X, Vec3::Z, Vec3::Y));
            (clasp(1, c, 0.018, knuckles, up), Transform::from_translation(c - q * Vec3::new(-0.075, 0.02, 0.0)).with_rotation(q))
        }
        Splint => {
            let c = Vec3::new(0.18, -0.20, -0.44);
            let q = Quat::from_mat3(&Mat3::from_cols(up, up.any_orthonormal_vector(), up.cross(up.any_orthonormal_vector())));
            (clasp(1, c, 0.030, knuckles, up), Transform { translation: c, rotation: q, scale: Vec3::splat(0.6) })
        }
        // Коробка на ладони, большой палец сверху.
        Ammo | Ammo45 | Ammo545 | Ammo762 | Buck | Slug | Charge | Tripwire | Magneto => {
            let size = if i == Magneto { 0.72 } else { 0.9 };
            let c = Vec3::new(0.15, if i == Magneto { -0.23 } else { -0.18 }, -0.43);
            let wide = match i {
                Magneto => 0.075,
                Charge => 0.060,
                Tripwire => 0.050,
                Buck | Slug => 0.052,
                _ => 0.042,
            };
            (Fist::new(c + Vec3::new(wide, -0.012, 0.004), Vec3::new(-0.82, 0.02, -0.50), Vec3::new(-0.15, 0.95, 0.20), 0.70), Transform { scale: Vec3::splat(size), ..Transform::from_translation(c - Vec3::Y * 0.030).with_rotation(Quat::from_euler(EulerRot::YXZ, -0.25, 0.55, 0.0)) })
        }
        Tape => stand([0.18, -0.19, -0.42], 0.024, 0.052, 0.82),
        Alarm => stand([0.18, -0.20, -0.42], 0.083, 0.050, 0.80),
        Siren => stand([0.18, -0.21, -0.43], 0.045, 0.048, 0.85),
        // Длинное держат стоймя.
        Arrow | Bolt | Silencer | Boards => {
            let (r, slide, size) = match i {
                Arrow => (0.024, 0.10, 0.9),
                Bolt => (0.026, 0.05, 1.0),
                Silencer => (0.022, 0.035, 1.0),
                _ => (0.046, 0.20, 0.72),
            };
            let c = Vec3::new(0.19, -0.21, -0.44);
            let lean = Vec3::new(-0.24, 0.94, -0.10).normalize();
            let side = lean.cross(Vec3::Z).normalize();
            let q = Quat::from_mat3(&Mat3::from_cols(lean, side.cross(lean), side));
            // Стрелы в кулаке собраны в пучок.
            let scale = Vec3::new(size, size, if matches!(i, Arrow | Bolt) { size * 0.5 } else { size });
            (clasp(1, c, r, knuckles, lean), Transform { translation: c + lean * slide - q * Vec3::Y * r * 0.6, rotation: q, scale })
        }
        // Мелочь держат щепотью за ушко.
        Key | Pick => {
            let c = Vec3::new(0.13, -0.15, -0.40);
            let q = Quat::from_mat3(&Mat3::from_cols(Vec3::new(-0.45, 0.89, 0.0), Vec3::new(0.0, 0.0, 1.0), Vec3::new(0.89, 0.45, 0.0)));
            (crate::grasp::nip(1, c, Vec3::new(-0.72, 0.42, -0.55), Vec3::new(-0.55, 0.62, 0.56)), Transform::from_translation(c - q * Vec3::new(-0.030, 0.008, 0.0)).with_rotation(q))
        }
        // Висит на ручке, лицом к глазам.
        Fuel | Battery | Boombox | GasTank | Backpack | SleepBag => {
            let (grip, r, size) = match i {
                Fuel => (Vec3::new(0.050, 0.426, 0.0), 0.018, 0.80),
                Battery => (Vec3::new(0.0, 0.232, 0.0), 0.012, 0.80),
                Boombox => (Vec3::new(0.0, 0.293, 0.0), 0.014, 0.75),
                GasTank => (Vec3::new(0.0, 0.512, 0.088), 0.012, 0.75),
                Backpack => (Vec3::new(0.0, 0.508, -0.03), 0.010, 0.80),
                _ => (Vec3::new(0.0, 0.238, 0.0), 0.010, 0.80),
            };
            let c = Vec3::new(0.13, -0.165, -0.54);
            let q = Quat::from_rotation_y(0.25);
            (clasp(1, c, r, Vec3::new(0.0, -0.25, -0.97), Vec3::NEG_X), Transform { translation: c - q * grip * size, rotation: q, scale: Vec3::splat(size) })
        }
        // Одежду держат за ворот, бухту и капкан — за край.
        Jacket | Vest | Rope | Snare => {
            let (grip, r, size) = match i {
                Jacket => (Vec3::new(0.0, 0.055, -0.235), 0.024, 0.75),
                Vest => (Vec3::new(0.0, 0.030, -0.290), 0.018, 0.80),
                Rope => (Vec3::new(0.170, 0.064, 0.0), 0.034, 0.80),
                _ => (Vec3::new(0.205, 0.012, 0.0), 0.016, 0.80),
            };
            let c = Vec3::new(0.12, -0.14, -0.53);
            let q = Quat::from_rotation_y(0.18) * if matches!(i, Jacket | Vest) { Quat::from_mat3(&Mat3::from_cols(Vec3::X, Vec3::Z, Vec3::NEG_Y)) } else { Quat::from_mat3(&Mat3::from_cols(Vec3::Y, Vec3::Z, Vec3::X)) };
            (clasp(1, c, r, Vec3::new(0.0, -0.25, -0.97), Vec3::NEG_X), Transform { translation: c - q * grip * size, rotation: q, scale: Vec3::splat(size) })
        }
        _ => return None,
    };
    Some((fist, body, matches!(way(i), Way::Drink | Way::Spoon)))
}
/// Отсюда руки приходят и сюда уходят: за нижним краем экрана.
const BELOW: [Vec3; 2] = [Vec3::new(-0.26, -0.62, -0.26), Vec3::new(0.28, -0.60, -0.24)];

/// Дело длится need секунд, идёт now. arm — где окажутся запястье и локоть левой руки с такой кистью.
pub fn play(i: Item, now: f32, need: f32, arm: impl Fn(Fist) -> (Vec3, Vec3)) -> Play {
    // Подняли руки, поработали, опустили.
    let up = part(now, 0.0, 0.42) * part(need - now, 0.0, 0.32);
    let t = ((now - 0.25) / (need - 0.5).max(0.1)).clamp(0.0, 1.0);
    let mut p = match way(i) {
        Way::Drink => drink(i, t),
        Way::Spoon => spoon(i, t),
        Way::Bite => bite(i, t),
        Way::Swallow => swallow(i, t),
        Way::Wrap => wrap(i, t, now, arm),
        Way::Tinker => tinker(i, t, now),
    };
    for k in 0..2 {
        // Рука и то, что в ней, выходят снизу вместе.
        if let Some(h) = &mut p.hands[k] {
            h.at += (BELOW[k] - h.at) * (1.0 - up);
        }
    }
    let off = BELOW[0] * (1.0 - up) * 0.8;
    p.things.iter_mut().for_each(|x| x.1.translation += off);
    p.nod *= up;
    p
}

/// Правая свинчивает пробку, левая запрокидывает бутылку, три глотка.
fn drink(i: Item, t: f32) -> Play {
    // Середина бутылки, куда смотрит горлышко.
    const HIGH: f32 = 0.115;
    let tip = |lean: f32| Vec3::new(0.03, (0.5 * PI + lean).sin(), -(0.5 * PI + lean).cos());
    let sip = |c: f32| (-((t - c) / 0.045).powi(2)).exp();
    let gulp = sip(0.46) + sip(0.61) + sip(0.76);
    let raised = part(t, 0.24, 0.40) * (1.0 - part(t, 0.84, 0.99));
    let lean = 0.10 + (1.42 + 0.10 * gulp + 0.22 * part(t, 0.40, 0.82)) * raised;
    let up = tip(lean);
    let mouth = LIPS - up * (0.236 - HIGH) + Vec3::Y * 0.006 * gulp;
    let low = at(t, [(0.0, [-0.05, -0.20, -0.40]), (0.12, [-0.045, -0.185, -0.385]), (0.24, [-0.05, -0.19, -0.38]), (1.0, [-0.08, -0.24, -0.38])]);
    let middle = low.lerp(mouth, raised);
    let bottle = upright(middle - up * HIGH, up);
    // Стоящую бутылку держат сбоку, у рта — снизу: кисть уходит под неё и не закрывает.
    let left = clasp(0, middle - up * (0.02 + 0.035 * raised), 0.044, Vec3::new(0.62, 0.05, -0.78).lerp(Vec3::new(0.10, 0.97, -0.15), raised), up);
    // Пробка: два поворота кистью, потом уходит вместе с рукой вниз.
    let cap = middle + up * (0.239 - HIGH);
    let twist = path(t, &[(0.0, [0.0]), (0.05, [0.0]), (0.10, [1.1]), (0.13, [0.25]), (0.19, [1.35]), (1.0, [1.35])])[0];
    let away = part(t, 0.18, 0.34);
    let hand = cap + Vec3::new(0.012, 0.012 + 0.03 * (away * PI).sin(), 0.0) + Vec3::new(0.24, -0.34, 0.10) * away;
    let spin = Quat::from_axis_angle(up, -twist);
    let right = Fist::new(hand, spin * Vec3::new(-0.70, -0.42, -0.58), spin * Vec3::new(-0.60, 0.50, 0.55), 1.05);
    let gone = away > 0.95;
    let mut things = vec![(Thing::Body(i), bottle)];
    if !gone {
        let lid = Transform::from_translation(hand - Vec3::new(0.012, 0.012, 0.0) - (spin * up) * 0.239).with_rotation(spin * bottle.rotation);
        things.push((Thing::Lid(i), lid));
    }
    Play { hands: [Some(left), (!gone).then_some(right)], things, nod: 0.05 * raised + 0.008 * gulp }
}

/// Вскрывает банку за кольцо, потом три ложки.
fn spoon(i: Item, t: f32) -> Play {
    let up = Vec3::new(0.06, 0.88, 0.40).normalize();
    // Банка чуть идёт навстречу ложке.
    let scoop = |c: f32| (-((t - c) / 0.05).powi(2)).exp();
    let dip = scoop(0.38) + scoop(0.71);
    let can = Vec3::new(-0.075, -0.255 + 0.008 * dip, -0.36);
    let body = upright(can, up);
    let left = clasp(0, can + up * 0.05, 0.051, Vec3::new(0.80, -0.05, -0.60), up);
    let top = can + up * 0.122;
    let mut things = vec![(Thing::Body(i), body)];
    // Крышка в руке: пока отгибается, потом внизу, за краем экрана. Там руку с крышкой сменяет рука с ложкой.
    let lid = |pull: f32, away: f32| {
        let hinge = can + up * 0.1225 + body.rotation * Vec3::new(0.0, 0.0, 0.045);
        let turn = Quat::from_axis_angle(body.rotation * Vec3::X, 1.9 * pull);
        let lid = Transform { translation: hinge + turn * (body.translation - hinge) + Vec3::new(0.26, -0.26, 0.10) * away, rotation: turn * body.rotation, scale: Vec3::ONE };
        (lid, lid.transform_point(Vec3::new(0.0, 0.128, -0.02)) + Vec3::new(0.02, 0.012, 0.02))
    };
    let grip = Vec3::new(0.006, -0.008, 0.0);
    let handle = Vec3::new(0.62, 0.50, 0.60);
    let right;
    if t < 0.27 {
        // Тянет кольцо на себя: крышка отгибается и уходит с рукой.
        let (lid, ring) = lid(part(t, 0.06, 0.17), part(t, 0.16, 0.27));
        right = Fist::new(ring, Vec3::new(-0.62, -0.50, -0.60), Vec3::new(-0.62, 0.62, 0.40), 1.2);
        things.push((Thing::Lid(i), lid));
    } else {
        let deep = top - up * 0.018;
        // Ложка: зачерпнул, понёс ко рту, вернулся. Чаша смотрит вверх, пока в ней еда.
        let lips = LIPS - Vec3::Y * 0.035;
        let fly = |s: f32| [(s, deep + Vec3::new(0.0, 0.05, 0.02)), (s + 0.05, deep), (s + 0.10, deep + Vec3::new(0.012, 0.045, 0.0)), (s + 0.19, lips + Vec3::new(0.01, 0.0, -0.05)), (s + 0.235, lips + Vec3::new(0.012, -0.004, -0.04))];
        let mut keys = vec![(0.27, (lid(1.0, 1.0).1 - handle.normalize() * 0.165 - grip).to_array())];
        for s in [0.33, 0.66] {
            keys.extend(fly(s).map(|(t, v)| (t, v.to_array())));
        }
        keys.push((1.0, [0.20, -0.42, -0.24]));
        let bowl = Vec3::from(path(t, &keys));
        // Черенок от чаши вправо, вверх и к себе; у рта он поворачивается вдоль лица.
        let near = (1.0 - (bowl.distance(lips) / 0.27)).clamp(0.0, 1.0);
        let back = handle.lerp(Vec3::new(0.72, -0.34, -0.60), part(near, 0.0, 1.0)).normalize();
        let turn = Transform::IDENTITY.looking_to(-back, Vec3::Y).rotation;
        things.push((Thing::Spoon, Transform::from_translation(bowl + back * 0.155).with_rotation(turn)));
        right = Fist::new(bowl + back * 0.165 + grip, Vec3::new(-0.72, 0.10, -0.55), -back + Vec3::Y * 0.5, 1.35);
    }
    let nod = [0.555, 0.885].map(|c| (-((t - c) / 0.035f32).powi(2)).exp()).iter().sum::<f32>() * -0.02;
    Play { hands: [Some(left), Some(right)], things, nod }
}

/// Кусок в правой руке: поднёс, откусил, отвёл, прожевал. С каждым разом он короче.
fn bite(i: Item, t: f32) -> Play {
    let size = match i {
        Item::Bread => 0.62,
        Item::Sausage => 0.80,
        _ => 0.95,
    };
    // Половина длины и толщина, правый конец модели — тот, что едят.
    let (half, r) = match i {
        Item::Bread => (0.105 * size, 0.045 * size),
        Item::Sausage => (0.10 * size, 0.030 * size),
        _ => (0.05, 0.012),
    };
    let bites = [0.22, 0.50, 0.78];
    let eaten = bites.iter().map(|b| part(t, *b, *b + 0.025)).sum::<f32>();
    let left = 1.0 - 0.24 * eaten;
    // Конец куска: у груди, у рта, чуть рывком в сторону, снова у груди.
    let rest = [0.065, -0.180, -0.37];
    let mouth = [0.012, -0.125, -0.115];
    let mut keys = vec![(0.0, rest)];
    for b in bites {
        keys.extend([(b - 0.03, mouth), (b + 0.02, [mouth[0] + 0.004, mouth[1] - 0.004, mouth[2] + 0.006]), (b + 0.06, [mouth[0] + 0.035, mouth[1] - 0.022, mouth[2] - 0.055]), (b + 0.14, [rest[0], rest[1] + 0.012, rest[2]])]);
    }
    keys.push((1.0, rest));
    let end = Vec3::from(path(t, &keys));
    let near = 1.0 - ((end - Vec3::from(mouth)).length() / 0.25).clamp(0.0, 1.0);
    // Куда смотрит несъеденный конец: у рта от лица, у груди вправо и вниз.
    let tail = Vec3::new(0.75, -0.30, -0.35).lerp(Vec3::new(0.42, -0.42, -0.80), part(near, 0.0, 1.0)).normalize();
    let up = (Vec3::Y - tail * tail.y).normalize();
    // Ось X модели идёт от хвоста к съедаемому концу.
    let turn = Quat::from_mat3(&Mat3::from_cols(-tail, up, (-tail).cross(up)));
    let middle = end + tail * half * left;
    let body = Transform { translation: middle - up * r, rotation: turn, scale: Vec3::new(size * left, size, size) };
    let hold = end + tail * (half * left * 1.35);
    let right = clasp(1, hold, r.max(0.016), Vec3::new(-0.72, 0.45, -0.52), -tail);
    let chew = bites.iter().map(|b| if t > *b { (-(t - *b) * 16.0).exp() * ((t - *b) * 95.0).sin() } else { 0.0 }).sum::<f32>();
    Play { hands: [None, Some(right)], things: vec![(Thing::Body(i), body)], nod: -0.006 * chew }
}

/// Вытряхнул таблетки в ладонь, закинул в рот, сглотнул.
fn swallow(i: Item, t: f32) -> Play {
    let shake = ((t - 0.12) * 60.0).sin() * part(t, 0.10, 0.16) * (1.0 - part(t, 0.30, 0.36));
    let pour = part(t, 0.05, 0.16) * (1.0 - part(t, 0.34, 0.46));
    let pack = at(t, [(0.0, [-0.11, -0.21, -0.37]), (0.14, [-0.035, -0.145, -0.37]), (0.34, [-0.035, -0.145, -0.37]), (0.55, [-0.16, -0.32, -0.34]), (1.0, [-0.18, -0.36, -0.32])]) + Vec3::Y * 0.007 * shake;
    let turn = Quat::from_euler(EulerRot::ZXY, -pour, 0.9, 0.25);
    let left = Fist::new(pack + Vec3::new(-0.045, 0.0, 0.004), Vec3::new(0.82, 0.10 - 0.5 * pour, -0.50), Vec3::new(0.15, 0.95, 0.20), 0.85);
    // Ладонь лодочкой, потом ко рту.
    let palm = at(t, [(0.0, [0.10, -0.30, -0.34]), (0.12, [0.045, -0.235, -0.355]), (0.38, [0.045, -0.235, -0.355]), (0.60, [0.012, -0.120, -0.10]), (0.68, [0.012, -0.112, -0.085]), (0.92, [0.16, -0.36, -0.30]), (1.0, [0.18, -0.40, -0.28])]);
    let toss = part(t, 0.42, 0.62) * (1.0 - part(t, 0.70, 0.9));
    let right = Fist::new(palm, Vec3::new(-0.80, 0.10 + 0.5 * toss, -0.55 + 0.75 * toss), Vec3::new(0.10, 0.05 + 0.5 * toss, -1.0), 0.42);
    let mut things = vec![(Thing::Body(i), Transform::from_translation(pack).with_rotation(turn))];
    if (0.22..0.66).contains(&t) {
        let cup = right.at + right.turn * Vec3::new(-0.012, 0.0, 0.0);
        things.push((Thing::Pill, Transform::from_translation(cup + Vec3::Y * 0.012)));
    }
    Play { hands: [Some(left), Some(right)], things, nod: 0.07 * part(t, 0.58, 0.68) * (1.0 - part(t, 0.78, 0.94)) }
}

/// Левое предплечье поперёк, правая водит вокруг него рулоном.
fn wrap(i: Item, t: f32, now: f32, arm: impl Fn(Fist) -> (Vec3, Vec3)) -> Play {
    let tight = i == Item::Tourniquet;
    let turns = match i {
        Item::Tourniquet => 2.0,
        Item::Splint => 6.0,
        Item::Medkit => 6.0,
        _ => 4.0,
    };
    // Предплечье чуть дышит и поворачивается навстречу виткам.
    let (from, to) = (0.10, 0.84);
    let spin = part(t, from, from + 0.05) * 0.05 + ((t - from) / (to - from)).clamp(0.0, 1.0) * 0.95;
    let angle = spin * turns * TAU;
    let fist = Fist::new(Vec3::new(0.135, -0.135 + 0.004 * angle.sin(), -0.40), Vec3::new(0.93, 0.26, -0.10), Vec3::new(-0.22, 0.90, 0.30), if t > 0.88 { 1.9 } else { 1.45 });
    let (wrist, elbow) = arm(fist);
    let axis = (elbow - wrist).normalize_or(Vec3::NEG_X);
    let (side, high) = axis.any_orthonormal_pair();
    // Начинает у запястья и идёт к локтю.
    let (near, far) = (0.075, 0.075 + if tight { 0.045 } else { 0.105 });
    let along = near + 0.02 + (far - near - 0.02) * spin;
    let r = if tight { 0.075 } else { 0.088 };
    // Отсчёт витка — сверху и к лицу: там рулон хорошо виден.
    let dir = |a: f32| {
        let y = (Vec3::Y - axis * axis.y).normalize_or(high);
        let z = axis.cross(y).normalize_or(side);
        y * a.cos() + z * a.sin()
    };
    let on = wrist + axis * along;
    let out = dir(angle);
    // Подносит рулон, в конце затягивает конец и отпускает.
    let come = part(t, 0.0, from);
    let tug = part(t, to, to + 0.05) * (1.0 - part(t, to + 0.07, 1.0));
    let roll = on + out * (r + 0.05 * tug) + Vec3::new(0.16, -0.20, 0.05) * (1.0 - come) + Vec3::new(0.14, -0.26, 0.08) * part(t, 0.93, 1.0);
    let hold = Fist::new(roll + out * 0.018, (-axis * 0.30 - out * 0.35 + Vec3::new(-0.55, 0.05, -0.55)).normalize(), (axis * 0.8 + out * 0.6).normalize(), 0.95);
    let mut things = vec![];
    let lay = Quat::from_rotation_arc(Vec3::Z, axis);
    if spin > 0.0 {
        let long = (along - near + 0.03).max(0.01);
        let thick = if tight { 0.93 } else { 0.90 + 0.10 * spin };
        things.push((Thing::Sleeve(tight), Transform { translation: wrist + axis * (near - 0.015 + long / 2.0), rotation: lay * Quat::from_rotation_z(angle * 0.08), scale: Vec3::new(thick, thick, long) }));
    }
    if come > 0.9 && t < 0.92 {
        // Полоса сходит с рукава по касательной к рулону.
        let start = on + dir(angle - 0.85) * 0.055;
        let way = roll - start;
        let across = axis;
        let z = -way.normalize_or(Vec3::Z);
        let x = (across - z * across.dot(z)).normalize_or(Vec3::X);
        let turn = Quat::from_mat3(&Mat3::from_cols(x, z.cross(x), z));
        things.push((Thing::Strip(tight), Transform { translation: start, rotation: turn, scale: Vec3::new(1.0, 1.0, way.length()) }));
    }
    if !tight && t < 0.93 {
        let small = 0.78 - 0.22 * spin;
        let q = lay * Quat::from_rotation_z(-angle * 1.6);
        things.push((Thing::Body(Item::Bandage), Transform { translation: roll - q * Vec3::new(0.0, 0.046 * small, 0.0), rotation: q, scale: Vec3::new(small, small, 0.62) }));
    }
    if i == Item::Splint {
        let turn = Quat::from_rotation_arc(Vec3::X, axis);
        things.push((Thing::Body(Item::Splint), Transform { translation: wrist + axis * 0.125 + dir(0.0) * 0.038, rotation: turn, scale: Vec3::new(0.52, 0.8, 0.62) }));
    }
    let _ = now;
    Play { hands: [Some(fist), Some(hold)], things, nod: -0.02 }
}

/// Держит левой, правой возится сверху: горелка, крупа, таблетки для воды.
fn tinker(i: Item, t: f32, now: f32) -> Play {
    let base = Vec3::new(-0.04, -0.285, -0.40);
    let up = Vec3::new(0.05, 0.95, 0.22).normalize();
    let sway = Vec3::new((now * 2.1).sin() * 0.003, (now * 2.9).sin() * 0.003, 0.0);
    let size = if i == Item::Tablets { 1.0 } else { 0.85 };
    let body = Transform { scale: Vec3::splat(size), ..upright(base + sway, up) };
    let left = clasp(0, base + sway + up * if i == Item::Tablets { 0.015 } else { 0.05 }, if i == Item::Tablets { 0.030 } else { 0.056 }, Vec3::new(0.78, -0.05, -0.62), up);
    let a = now * 3.4;
    let high = if i == Item::Tablets { 0.045 } else { 0.165 };
    let hand = base + sway + up * (high + 0.014 * (a * 0.5).sin()) + Vec3::new(0.045 + 0.018 * a.sin(), 0.0, 0.012 * a.cos());
    let right = Fist::new(hand, Vec3::new(-0.72, -0.42, -0.55), Vec3::new(-0.55, 0.55, 0.60), 0.95 + 0.2 * (a * 1.3).sin());
    let _ = t;
    Play { hands: [Some(left), Some(right)], things: vec![(Thing::Body(i), body)], nod: 0.0 }
}

/// Опорные позы перезарядки: доля дела, сдвиг, повороты вокруг вертикали, поперечной и продольной оси.
type Beat = (f32, [f32; 3], [f32; 3]);
/// Как оружие ходит в руке, пока его заряжают: просело, когда выдернули магазин, подскочило, когда вбили новый,
/// ушло назад вместе с затвором и вперёд за ним.
pub fn handling(i: Item, t: f32) -> Option<Transform> {
    const LONG: &[Beat] = &[
        (0.0, [0.0; 3], [0.0; 3]),
        (0.13, [-0.060, 0.060, 0.020], [0.28, 0.28, 0.44]),
        (0.18, [-0.060, 0.040, 0.026], [0.32, 0.22, 0.50]),
        (0.32, [-0.075, 0.092, 0.004], [0.34, 0.40, 0.62]),
        (0.50, [-0.070, 0.084, 0.006], [0.32, 0.36, 0.58]),
        (0.60, [-0.066, 0.066, 0.014], [0.31, 0.30, 0.54]),
        (0.672, [-0.058, 0.100, 0.014], [0.27, 0.36, 0.44]),
        (0.745, [-0.046, 0.056, 0.022], [0.17, 0.20, 0.24]),
        (0.81, [-0.040, 0.046, 0.012], [0.12, 0.14, 0.16]),
        (0.885, [-0.036, 0.040, 0.050], [0.13, 0.17, 0.12]),
        (0.918, [-0.032, 0.040, -0.004], [0.07, 0.09, 0.10]),
        (1.0, [0.0; 3], [0.0; 3]),
    ];
    const SHORT: &[Beat] = &[
        (0.0, [0.0; 3], [0.0; 3]),
        (0.12, [-0.035, 0.030, 0.045], [0.24, 0.26, 0.42]),
        (0.175, [-0.034, 0.018, 0.050], [0.26, 0.20, 0.50]),
        (0.32, [-0.040, 0.048, 0.055], [0.30, 0.36, 0.62]),
        (0.52, [-0.040, 0.044, 0.055], [0.30, 0.34, 0.58]),
        (0.625, [-0.038, 0.028, 0.058], [0.30, 0.28, 0.52]),
        (0.672, [-0.034, 0.066, 0.050], [0.26, 0.34, 0.40]),
        (0.735, [-0.030, 0.040, 0.055], [0.16, 0.20, 0.12]),
        (0.80, [-0.028, 0.034, 0.050], [0.10, 0.12, -0.10]),
        (0.885, [-0.026, 0.034, 0.082], [0.08, 0.20, -0.14]),
        (0.918, [-0.024, 0.036, 0.022], [0.05, 0.06, -0.08]),
        (1.0, [0.0; 3], [0.0; 3]),
    ];
    let keys = match i {
        Item::Pistol | Item::Pistol45 => SHORT,
        _ if arms::support(i).is_some() && !matches!(i, Item::Shotgun | Item::Sawnoff | Item::Crossbow) => LONG,
        _ => return None,
    };
    let all: Vec<(f32, Transform)> = keys.iter().map(|(t, p, r)| (*t, Transform::from_translation((*p).into()).with_rotation(Quat::from_euler(EulerRot::YXZ, r[0], r[1], r[2])))).collect();
    Some(poses(t, &all))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Всё, что применяют или бросают, видно в руке: кисть рядом с вещью и в кадре.
    #[test]
    fn hands_carry_what_is_used() {
        let r = sim::Rules::standard();
        for i in sim::ALL_ITEMS {
            let need = ALL.contains(&i) || r.bombs.throws.contains_key(&i);
            assert_eq!(carry(i).is_some(), need, "{i:?}");
            if let Some((f, t, _)) = carry(i) {
                assert!(f.at.y > -0.29 && f.at.z < -0.3 && f.at.distance(t.translation) < 0.16, "{i:?}");
            }
        }
    }

    /// У каждой вещи, которую применяют, руки двигаются без скачков и не уходят за край экрана в середине дела.
    #[test]
    fn hands_move_without_jumps() {
        let r = sim::Rules::standard();
        let mut bad = vec![];
        for i in ALL {
            let need = r.item(i).secs;
            assert!(need > 1.0, "{i:?}");
            let arm = |f: Fist| (f.at + f.turn * Vec3::Y * 0.11, f.at + f.turn * Vec3::Y * 0.38);
            let steps = (need * 60.0) as usize;
            let mut was: Option<Play> = None;
            let mut step = [Vec3::ZERO; 2];
            for n in 0..=steps {
                let now = play(i, n as f32 / 60.0, need, arm);
                if let Some(w) = &was {
                    for k in 0..2 {
                        if let (Some(a), Some(b)) = (w.hands[k], now.hands[k]) {
                            // Быстро двигаться можно, но разгон и остановка занимают несколько кадров.
                            let to = b.at - a.at;
                            let jerk = to.distance(step[k]);
                            step[k] = to;
                            if to.length() > 0.08 || jerk > 0.025 {
                                bad.push(format!("{i:?} рука {k}, {:.2} с: {:.3} {jerk:.3}", n as f32 / 60.0, to.length()));
                            }
                        }
                    }
                }
                if n == steps / 2 {
                    assert!(now.hands[1].is_some_and(|h| h.at.y > -0.5 && h.at.z < -0.05) || way(i) == Way::Drink, "{i:?}");
                    assert!(!now.things.is_empty());
                }
                was = Some(now);
            }
        }
        assert!(bad.is_empty(), "{bad:?}");
    }
}
