//! Руки другого человека: те же движения, что у своих рук, но без тряски взгляда. Всё в осях его глаз, как в `hands`:
//! x вправо, y вверх, вперёд −z. На тело это переносит `bodies`.
use crate::{
    grasp::*,
    palms::WRIST,
    session::melee,
    usage::{self, Thing},
};
use bevy::prelude::*;
use sim::{Item, Job};

/// Чем заняты руки.
#[derive(Clone, Copy, Default)]
pub struct Busy {
    pub weapon: Option<Item>,
    /// Вещь в руке, когда нет оружия.
    pub thing: Option<Item>,
    /// Дело, пройденная доля и сколько секунд оно длится.
    pub act: Option<(Job, f32, f32)>,
    pub swing: Option<Swing>,
    /// Оружие поднято к глазам, 0..1, и насколько натянут лук.
    pub aim: f32,
    pub draw: f32,
}

/// Где руки и то, что в них.
#[derive(Clone, Copy, Default)]
pub struct Show {
    /// None — рука свободна и качается в такт шагу.
    pub hands: [Option<Fist>; 2],
    /// Оружие, если его место задано точно; иначе оно просто в кулаке.
    pub tool: Option<Transform>,
    /// Что ещё видно: бутылка, пробка, бинт.
    pub goods: [Option<(Thing, Transform)>; 4],
    /// Чем ведётся движение: сменилось — переход, а не скачок.
    pub id: u32,
}

fn shoulder(k: usize) -> Vec3 {
    Vec3::new(SHOULDER.x * sign(k), SHOULDER.y, SHOULDER.z)
}
fn pole(k: usize) -> Vec3 {
    Vec3::new(POLE.x * sign(k), POLE.y, POLE.z)
}
fn few(v: impl IntoIterator<Item = (Thing, Transform)>) -> [Option<(Thing, Transform)>; 4] {
    let mut v = v.into_iter();
    std::array::from_fn(|_| v.next())
}

/// Поза в этот миг.
pub fn show(b: &Busy) -> Show {
    let tag = b.weapon.or(b.thing).map_or(0, |i| i as u32 + 1);
    match b.act {
        // Ест, пьёт, лечится: оружие убрано.
        Some((Job::Use(i), done, need)) => {
            let arm = |f: Fist| {
                let wrist = f.at + f.turn * (WRIST - palm(0));
                (wrist, elbow(shoulder(0), wrist, pole(0)).0)
            };
            let p = usage::play(i, done * need, need, arm);
            return Show { hands: p.hands, tool: None, goods: few(p.things), id: 1000 + i as u32 };
        }
        // Возится с замком, шкафом, доской: обе кисти перед грудью, работают вразнобой.
        Some((job, done, need)) if !matches!(job, Job::Reload | Job::Vault) => {
            let t = done * need;
            let hands = [0, 1].map(|k| {
                let s = sign(k);
                let (a, c) = ((t * 5.3 + k as f32 * 2.0).sin(), (t * 3.1 + k as f32).cos());
                Some(Fist::new(Vec3::new(s * (0.10 + 0.02 * a), -0.34 + 0.025 * c, -0.44 + 0.02 * a), Vec3::new(-0.35 * s, 0.10 + 0.10 * a, -0.9), Vec3::new(-0.7 * s, 0.7, 0.0), LOOSE))
            });
            return Show { hands, tool: None, goods: default(), id: 2000 };
        }
        _ => {}
    }
    let Some(i) = b.weapon else {
        // Кулаки: бьёт одна рука, другая прикрывает лицо.
        if let Some(w) = b.swing {
            let rest = rest(None);
            let hands = [0, 1].map(|k| {
                let guard = Transform::from_xyz(rest.translation.x * sign(k), rest.translation.y, rest.translation.z).with_rotation(pose([-0.12 * sign(k), 0.42, -0.9], [0.45 * sign(k), -0.85, -0.3]));
                let t = if (w.way == 0) == (k == 0) { w.place(None, guard) } else { guard };
                Some(Fist::new(t.translation, t.rotation * Vec3::NEG_Z, t.rotation * Vec3::Y, FIST))
            });
            return Show { hands, tool: None, goods: default(), id: 3000 };
        }
        let Some((i, (mut f, mut t, lid))) = b.thing.and_then(|i| Some((i, usage::carry(i)?))) else { return Show::default() };
        // Со стороны вещь несут ниже, чем её видно своими глазами. Висящее на ручке висит в опущенной руке.
        let off = if f.at.y - t.translation.y > 0.10 { Vec3::new(0.27, -0.72, -0.14) - f.at } else { Vec3::new(0.03, -0.13, 0.03) };
        f.at += off;
        t.translation += off;
        return Show { hands: [None, Some(f)], tool: None, goods: few([(Thing::Body(i), t)].into_iter().chain(lid.then_some((Thing::Lid(i), t)))), id: tag };
    };
    let grips = grips(i);
    let hold = |tool: Transform| grips.map(|g| g.map(|g| g.on(&tool)));
    if let Some(w) = b.swing {
        let tool = relax(i, w.place(Some(i), rest(Some(i))));
        return Show { hands: hold(tool), tool: Some(tool), goods: default(), id: 4000 };
    }
    if melee(i) {
        // Тяжёлое несут в двух руках перед собой, лёгкое — в опущенной правой.
        if !both(i) {
            return Show { id: tag, ..default() };
        }
        let r = rest(Some(i));
        let tool = Transform { translation: Vec3::new(0.10, -0.52, -0.30), rotation: pose([-0.55, 0.72, -0.42], [-0.35, -0.55, -0.75]), ..r };
        return Show { hands: hold(tool), tool: Some(tool), goods: default(), id: tag };
    }
    // Без нужды ствол опущен вниз и влево, к глазам его поднимают, когда целятся.
    let long = crate::arms::support(i).is_some();
    let ready = if bow(i) { Transform::from_xyz(-0.14, -0.42, -0.44).with_rotation(Quat::from_euler(EulerRot::YXZ, 0.25, -0.35, -0.75)) } else if long { Transform::from_xyz(0.13, -0.36, -0.30).with_rotation(Quat::from_euler(EulerRot::YXZ, 0.50, -0.42, 0.10)) } else { Transform::from_xyz(0.05, -0.36, -0.40).with_rotation(Quat::from_euler(EulerRot::YXZ, 0.12, -0.62, 0.0)) };
    let up = b.aim.max(if bow(i) { b.draw } else { 0.0 }).clamp(0.0, 1.0);
    // Приклад у плеча, щека рядом с ним: точно у глаз оружие закрыло бы лицо.
    let mut to = aimed(i);
    if !bow(i) {
        to.translation += if long { Vec3::new(0.035, -0.055, -0.07) } else { Vec3::new(0.0, -0.03, 0.0) };
    }
    let mut tool = Transform::from_translation(ready.translation.lerp(to.translation, up)).with_rotation(ready.rotation.slerp(to.rotation, up));
    if bow(i) {
        // Правая тянет тетиву к щеке, без дела висит вдоль тела.
        let mut hands = hold(tool);
        hands[1] = grips[1].filter(|_| up > 0.05).map(|g| Fist { at: Vec3::new(0.012, 0.0, 0.10 + 0.30 * b.draw), ..g }.on(&tool));
        return Show { hands, tool: Some(tool), goods: default(), id: tag + if up > 0.05 { 5000 } else { 0 } };
    }
    let Some((Job::Reload, done, _)) = b.act else {
        return Show { hands: hold(tool), tool: Some(tool), goods: default(), id: tag };
    };
    // Перезарядка: оружие у груди, левая ходит за магазином или патроном.
    let r = Transform { translation: rest(Some(i)).translation + Vec3::new(-0.03, -0.17, -0.06), ..rest(Some(i)) };
    tool = usage::handling(i, done).map_or(Transform { rotation: Quat::from_euler(EulerRot::YXZ, 0.30, 0.30, 0.40) * r.rotation, ..r }, |h| Transform { translation: r.translation + h.translation, rotation: h.rotation * r.rotation, scale: Vec3::ONE });
    let l = loading(i, done, false);
    let mut hands = hold(tool);
    hands[0] = Some(l.left.on(&tool));
    if let Some(right) = l.right {
        hands[1] = Some(right.on(&tool));
    }
    Show { hands, tool: Some(tool), goods: default(), id: 6000 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::ALL_ITEMS;

    /// Чем бы человек ни был занят, руки достают до вещи, а поза считается без разрывов и пустых чисел.
    #[test]
    fn everything_is_shown() {
        for i in ALL_ITEMS {
            let base = Busy { weapon: i.arm().then_some(i), thing: (!i.arm()).then_some(i), ..default() };
            let mut all = vec![base, Busy { aim: 1.0, draw: 1.0, ..base }];
            if i.arm() && !melee(i) && !bow(i) {
                all.extend((0..=20).map(|k| Busy { act: Some((Job::Reload, k as f32 / 20.0, 2.0)), ..base }));
            }
            if melee(i) {
                all.extend((0..12).map(|k| Busy { swing: Some(Swing { t: k as f32 * 0.05, lead: 0.2, full: 0.6, far: -0.7, ..default() }), ..base }));
            }
            for b in all {
                let s = show(&b);
                for f in s.hands.into_iter().flatten() {
                    assert!(f.at.is_finite() && f.turn.is_normalized() && f.at.length() < 1.3, "{i:?} {f:?}");
                }
                assert!(s.tool.is_none_or(|t| t.translation.is_finite() && t.rotation.is_normalized()), "{i:?}");
                assert!(i.arm() || s.goods[0].is_some(), "{i:?}");
            }
        }
    }
}
