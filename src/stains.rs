//! Что остаётся на земле после боя: капли за раненым, брызги под ударом, гильзы у стрелявшего.
//! По крови и гильзам людей находит улей, поэтому игрок должен видеть, какой след оставил.
//! Пятна и гильзы рисует клиент по событиям партии: в сохранение и по сети они не идут.
use crate::{
    Phase,
    bodies::sky_at,
    effects::News,
    hands::Moves,
    look::{ModelSkin, tag},
    player::Eye,
    sculpt::noise,
    session::Session,
    shapes::{Block, Ink, Solid, Stuff, model},
};
use bevy::{camera::visibility::VisibilityRange, light::NotShadowCaster, prelude::*};
use sim::Item;
use std::{collections::VecDeque, f32::consts::TAU};
use world::{B, Fx, Rng, World, cell};

/// Больше на земле не держим: самое старое пропадает первым.
const SPOTS: usize = 420;
const CASES: usize = 260;
/// Дальше этого капля меньше точки экрана.
const FAR: f32 = 38.0;
const SHAPES: usize = 5;

#[derive(Resource)]
struct Kit {
    spots: [Handle<Mesh>; SHAPES],
    /// Пистолетная, винтовочная, от ружья.
    cases: [Handle<Mesh>; 3],
    r: Rng,
}
/// Лежит на земле. Хранит клетку под собой: выбили пол, и следа нет.
#[derive(Component)]
struct Lying;
#[derive(Resource, Default)]
struct Ground {
    spots: VecDeque<(Entity, [i32; 3])>,
    cases: VecDeque<(Entity, [i32; 3])>,
    /// Чья очередь проверить пол.
    turn: usize,
}

/// Пятно радиусом около единицы: неровный край и несколько капель рядом. Последнее — одна капля.
fn spot(k: usize) -> Solid {
    const SIDES: u32 = 24;
    let mut s = Solid::default();
    let ink = Ink::new([0.040, 0.002, 0.002], Stuff::Wet).rough(0.3);
    let mut blob = |at: Vec2, size: f32, seed: f32| {
        let base = s.push(Vec3::new(at.x, 0.0, at.y), Vec3::Y, ink);
        for i in 0..SIDES {
            let (y, x) = (i as f32 / SIDES as f32 * TAU).sin_cos();
            // Плавный край: на частых зубцах пятно похоже на кленовый лист.
            let r = size * (0.62 + 0.55 * noise(Vec3::new(x * 0.9 + seed * 7.0, y * 0.9, 0.5)) + 0.10 * noise(Vec3::new(x * 2.6, y * 2.6, seed)));
            // Край чуть ниже середины: пятно не выглядит наклейкой.
            s.push(Vec3::new(at.x + x * r, -0.004, at.y + y * r), Vec3::Y, ink.dim(0.62));
        }
        for i in 0..SIDES {
            s.tri(base, base + 1 + i, base + 1 + (i + 1) % SIDES);
        }
    };
    if k + 1 == SHAPES {
        blob(Vec2::ZERO, 0.9, 3.0);
        return s;
    }
    blob(Vec2::ZERO, 0.8, k as f32);
    let mut r = Rng::new(40 + k as u64);
    for i in 0..4 + 2 * k {
        let (y, x) = (r.f() * TAU).sin_cos();
        blob(Vec2::new(x, y) * (1.0 + 1.1 * r.f()), 0.07 + 0.16 * r.f() * r.f(), 10.0 + i as f32);
    }
    s
}

/// Гильза лежит вдоль X: донце, стенка и тёмное горло. Размеры в метрах.
fn case(k: usize) -> Mesh {
    let brass = Ink::new([0.50, 0.33, 0.11], Stuff::Steel).rough(0.34);
    let (long, wide, wall) = [(0.019, 0.0099, brass), (0.039, 0.0105, brass), (0.058, 0.0205, Ink::new([0.33, 0.035, 0.025], Stuff::Paint))][k];
    let r = wide / 2.0;
    let mut all = vec![
        Block::new([-long / 2.0 + wide * 0.12, r, 0.0], [wide * 0.24, wide * 1.1, wide * 1.1], brass).tube(0),
        Block::new([0.0, r, 0.0], [long, wide, wide], wall).tube(0),
        Block::new([long / 2.0, r, 0.0], [0.0006, wide * 0.8, wide * 0.8], Ink::new([0.02, 0.018, 0.015], Stuff::Steel).rough(0.8)).tube(0),
    ];
    if k == 2 {
        all[0] = Block::new([-long / 2.0 + 0.007, r, 0.0], [0.014, wide * 1.08, wide * 1.08], brass).tube(0);
    }
    model(&all)
}
/// Какая гильза у оружия. Револьвер и обрез держат их в себе до перезарядки, у лука их нет.
fn shell(i: Option<Item>) -> Option<usize> {
    match i? {
        Item::Pistol | Item::Pistol45 => Some(0),
        Item::Carbine | Item::Rifle | Item::MachineGun => Some(1),
        Item::Shotgun => Some(2),
        _ => None,
    }
}

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    commands.insert_resource(Kit { spots: std::array::from_fn(|k| meshes.add(spot(k).mesh())), cases: std::array::from_fn(|k| meshes.add(case(k))), r: Rng::new(9) });
}

/// Место рядом: разброс до reach блоков по земле.
fn near(r: &mut Rng, reach: f32) -> Vec3 {
    Vec3::new(r.f() * 2.0 - 1.0, 0.0, r.f() * 2.0 - 1.0) * reach
}

/// Держит ли это место пятно: сверху пусто, снизу опора, и это не вода.
fn holds(w: &World, p: Vec3) -> bool {
    let c = cell((p + Vec3::Y * 0.2).into());
    let (here, under) = (w.get(c), w.get([c[0], c[1] - 1, c[2]]));
    // Ступени, скаты и ковры сами лежат в клетке: под ногами они, а не блок ниже.
    !matches!(here, B::Water | B::Puddle) && (!here.solid() && (under.solid() || p.y - c[1] as f32 > 0.05)) && !matches!(under, B::Water)
}

/// Положить пятно радиусом size туда, где стоят ноги. Не легло — False.
fn lay(commands: &mut Commands, k: &mut Kit, g: &mut Ground, s: &Session, skin: &ModelSkin, p: Vec3, size: f32, drop: bool) {
    if !holds(s.world(), p) {
        return;
    }
    let mesh = if drop { SHAPES - 1 } else { ((k.r.f() * (SHAPES - 1) as f32) as usize).min(SHAPES - 2) };
    let up = 0.006 + 0.004 * k.r.f();
    let at = Transform::from_translation(p + Vec3::Y * (s.rise(p.into()) + up)).with_rotation(Quat::from_rotation_y(k.r.f() * TAU)).with_scale(Vec3::new(size, 1.0, size * (0.75 + 0.5 * k.r.f())));
    let e = commands.spawn((Lying, Mesh3d(k.spots[mesh].clone()), MeshMaterial3d(skin.0.clone()), tag(sky_at(s, p), 0.0, 0), at, NotShadowCaster, VisibilityRange::abrupt(0.0, FAR))).id();
    keep(commands, &mut g.spots, SPOTS, e, p);
}
fn keep(commands: &mut Commands, all: &mut VecDeque<(Entity, [i32; 3])>, most: usize, e: Entity, p: Vec3) {
    all.push_back((e, cell((p - Vec3::Y * 0.3).into())));
    if all.len() > most
        && let Some((old, _)) = all.pop_front() {
            commands.entity(old).despawn();
        }
}

/// Для снимка: перед игроком дорожка крови, брызги и гильзы.
#[derive(Resource)]
pub struct Sample;
fn sample(mut commands: Commands, s: Res<Session>, skin: Res<ModelSkin>, mut k: ResMut<Kit>, mut g: ResMut<Ground>, mut n: Local<u32>) {
    *n += 1;
    if *n != 2 {
        return;
    }
    let me = &s.now().people[s.me()];
    let turn = Quat::from_rotation_y(me.yaw);
    for i in 0..14 {
        let p = Vec3::from(me.p) + turn * Vec3::new(-0.5 + 0.12 * (i % 2) as f32, 0.0, -0.8 - 0.65 * i as f32) + near(&mut k.r, 0.1);
        let size = 0.035 + 0.05 * k.r.f();
        lay(&mut commands, &mut k, &mut g, &s, &skin, p, size, true);
    }
    for i in 0..8 {
        let p = Vec3::from(me.p) + turn * Vec3::new(0.5, 0.0, -1.9) + near(&mut k.r, 0.6);
        let size = 0.05 + 0.08 * k.r.f();
        lay(&mut commands, &mut k, &mut g, &s, &skin, p, size, false);
        let p = Vec3::from(me.p) + turn * Vec3::new(0.0, 0.0, -1.1) + near(&mut k.r, 0.4);
        drop_case(&mut commands, &mut k, &mut g, &s, &skin, p, i % 3);
    }
}

#[allow(clippy::too_many_arguments)]
fn mark(mut commands: Commands, s: Res<Session>, (news, hands, skin): (Res<News>, Res<Moves>, Res<ModelSkin>), eye: Single<&Transform, With<Eye>>, mut k: ResMut<Kit>, mut g: ResMut<Ground>, mut last: Local<Vec3>) {
    let v = s.now();
    let (k, g) = (&mut *k, &mut *g);
    let me = Vec3::from(v.people[s.me()].p);
    for &(f, p) in &news.0 {
        let p = Vec3::from(p);
        if p.distance_squared(eye.translation) > 60.0 * 60.0 {
            continue;
        }
        match f {
            // Кровь капает на каждом шаге, поэтому тот, кто стоит, в луже не тонет.
            Fx::Drip => {
                let at = p + near(&mut k.r, 0.14);
                let size = 0.035 + 0.05 * k.r.f();
                // Упёршись в стену, шагают на месте.
                if last.distance_squared(p) > 0.25 * 0.25 {
                    *last = p;
                    lay(&mut commands, k, g, &s, &skin, at, size, true);
                }
            }
            Fx::Hurt => {
                let at = p + near(&mut k.r, 0.3);
                lay(&mut commands, k, g, &s, &skin, at, 0.07, false);
            }
            Fx::Hit => {
                // Брызги ложатся за телом: туда, куда шёл удар.
                let away = (p - eye.translation).with_y(0.0).normalize_or_zero() * if p.distance(eye.translation) < 30.0 { 0.45 } else { 0.0 };
                for n in 0..2 {
                    let at = p + away * (0.6 + n as f32) + near(&mut k.r, 0.3);
                    let size = 0.05 + 0.08 * k.r.f();
                    lay(&mut commands, k, g, &s, &skin, at, size, false);
                }
            }
            // Чужая гильза: своя вылетает из оружия на глазах и ложится ниже.
            Fx::Shot if p.distance_squared(me) > 0.3 => {
                let who = v.people.iter().min_by(|a, b| Vec3::from(a.p).distance_squared(p).total_cmp(&Vec3::from(b.p).distance_squared(p)));
                if let Some(n) = who.and_then(|w| shell(w.weapon).filter(|_| Vec3::from(w.p).distance_squared(p) < 1.0)) {
                    let side = who.map_or(Vec3::X, |w| Quat::from_rotation_y(w.yaw) * Vec3::X);
                    let at = p + side * 1.1 + near(&mut k.r, 0.5);
                    drop_case(&mut commands, k, g, &s, &skin, at, n);
                }
            }
            _ => {}
        }
    }
    if let (Some((at, way, _)), Some(n)) = (hands.brass, shell(v.me.weapon)) {
        // Летит полсекунды и отскакивает.
        let p = (at + way * 0.55).with_y(me.y) + Vec3::new(k.r.f() - 0.5, 0.0, k.r.f() - 0.5) * 0.5;
        drop_case(&mut commands, k, g, &s, &skin, p, n);
    }
    // Раз в кадр проверяется пол под одним из следов.
    g.turn = g.turn.wrapping_add(1);
    for all in [&mut g.spots, &mut g.cases] {
        if all.is_empty() {
            continue;
        }
        let n = g.turn % all.len();
        if !s.world().get(all[n].1).solid()
            && let Some((e, _)) = all.remove(n) {
                commands.entity(e).despawn();
            }
    }
}
fn drop_case(commands: &mut Commands, k: &mut Kit, g: &mut Ground, s: &Session, skin: &ModelSkin, p: Vec3, n: usize) {
    if !holds(s.world(), p) {
        return;
    }
    let at = Transform::from_translation(p + Vec3::Y * (s.rise(p.into()) + 0.001)).with_rotation(Quat::from_rotation_y(k.r.f() * TAU));
    let e = commands.spawn((Lying, Mesh3d(k.cases[n].clone()), MeshMaterial3d(skin.0.clone()), tag(sky_at(s, p), 0.0, 0), at, NotShadowCaster, VisibilityRange::abrupt(0.0, 16.0))).id();
    keep(commands, &mut g.cases, CASES, e, p);
}

fn clear(mut commands: Commands, all: Query<Entity, With<Lying>>, mut g: ResMut<Ground>) {
    all.iter().for_each(|e| commands.entity(e).despawn());
    *g = default();
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Ground>()
        .add_systems(Startup, setup)
        .add_systems(OnExit(Phase::Play), clear)
        .add_systems(Update, (mark, sample.run_if(resource_exists::<Sample>)).after(crate::hands::Placed).after(crate::effects::drain).run_if(in_state(Phase::Play)));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Пятно лежит лицом вверх и не шире, чем просили, вместе с брызгами.
    #[test]
    fn spots_lie_flat() {
        for k in 0..SHAPES {
            let s = spot(k);
            assert!(s.at.iter().all(|p| p.y <= 0.0 && p.y > -0.01 && p.length() < 2.6), "{k}");
            for t in s.index.chunks(3) {
                let [a, b, c] = [t[0], t[1], t[2]].map(|i| s.at[i as usize]);
                assert!((b - a).cross(c - a).y > 0.0, "{k}: треугольник смотрит вниз");
            }
        }
    }
    /// Гильзы бросает то, что их выбрасывает.
    #[test]
    fn only_ejecting_guns_drop_cases() {
        assert_eq!([Item::Pistol, Item::Rifle, Item::Shotgun].map(|i| shell(Some(i))), [Some(0), Some(1), Some(2)]);
        assert_eq!([Item::Revolver, Item::Sawnoff, Item::SportBow, Item::Knife].map(|i| shell(Some(i))), [None; 4]);
    }
}
