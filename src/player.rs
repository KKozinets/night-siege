//! Глаза и руки игрока: камера между шагами партии, фонарик, руки с оружием и их движения.
use crate::{
    Phase,
    arms::{support, weapon},
    bodies::sky_at,
    figure,
    input::Controls,
    look::{ModelSkin, tag},
    props::flying,
    sculpt::Lumps,
    session::{Session, melee},
    shapes::{Ink, Solid, Stuff, model, solid},
};
use bevy::{
    core_pipeline::tonemapping::Tonemapping,
    light::NotShadowCaster,
    mesh::MeshTag,
    prelude::*,
    render::view::ColorGrading,
};
use sim::{ALL_ITEMS, Item};
use std::f32::consts::PI;

/// Камера игрока.
#[derive(Component)]
pub struct Eye;
#[derive(Component)]
struct Torch;
/// Модель предмета в руке: какой вещи она принадлежит, None — кулаки.
#[derive(Component)]
struct Held(Option<Item>);
#[derive(Component)]
struct Hand;
/// Стрела на натянутой тетиве.
#[derive(Component)]
struct Nock;

/// Плавность камеры: шаг на ступеньку и приседание не дёргают взгляд.
#[derive(Resource, Default)]
pub struct Rig {
    /// Насколько глаза отстают по высоте после шага на ступеньку.
    lag: f32,
    /// Высота ног в прошлом кадре и сдвиг нарисованной земли под ними.
    feet: Option<(f32, f32)>,
    /// Насколько глаза ниже роста стоя.
    low: f32,
    bob: f32,
    time: f32,
    /// Насколько глаза отведены от пожарной лестницы.
    off: Vec3,
}

/// На лестнице тело прижато к стене, и глаза оказались бы между перекладинами и кладкой.
/// Отводит их внутри той же клетки, чтобы лестница была перед лицом.
fn aside(p: [f32; 3], get: &impl Fn(world::Cell) -> world::B) -> Vec3 {
    let Some(c) = [STAND, 0.1].map(|y| world::cell([p[0], p[1] + y, p[2]])).into_iter().find(|c| get(*c) == world::B::Ladder) else { return Vec3::ZERO };
    let d = world::TURNS[crate::blocks::ladder(c, get)];
    let n = if d[0] == 0 { 2 } else { 0 };
    let sign = d[n] as f32;
    // Расстояние от стены за лестницей.
    let far = if sign > 0.0 { p[n] - c[n] as f32 } else { (c[n] + 1) as f32 - p[n] };
    Vec3::new(d[0] as f32, 0.0, d[2] as f32) * (0.78 - far).max(0.0)
}

/// Высота глаз стоя, сидя и лёжа, как в `sim::Player::eye`.
pub const STAND: f32 = 1.62;
pub const SIT: f32 = 1.05;
pub const LIE: f32 = 0.45;

/// Как оружие стоит перед глазами в покое.
fn rest(i: Option<Item>) -> Transform {
    let Some(i) = i else { return Transform::from_xyz(0.17, -0.27, -0.36) };
    if melee(i) {
        // Клинок поднят вперёд и чуть внутрь.
        let long = matches!(i, Item::Sledge | Item::Bat | Item::Axe);
        let at = if long { Vec3::new(0.19, -0.31, -0.42) } else { Vec3::new(0.24, -0.25, -0.42) };
        return Transform::from_translation(at).with_rotation(Quat::from_euler(EulerRot::YXZ, 0.32, if long { 0.95 } else { 0.72 }, 0.12));
    }
    if matches!(i, Item::SportBow | Item::CompoundBow) {
        return Transform::from_xyz(0.13, -0.16, -0.52).with_rotation(Quat::from_euler(EulerRot::YXZ, 0.06, 0.02, -0.42));
    }
    let two = support(i).is_some();
    Transform::from_translation(if two { Vec3::new(0.15, -0.205, -0.31) + if matches!(i, Item::Shotgun | Item::Carbine) { Vec3::new(0.01, -0.01, -0.13) } else { Vec3::ZERO } } else { Vec3::new(0.12, -0.18, -0.50) }).with_rotation(Quat::from_euler(EulerRot::YXZ, 0.045, 0.02, 0.0))
}

const SKIN: Ink = Ink::new([0.46, 0.265, 0.18], Stuff::Flesh);
const GLOVE: Ink = Ink::new([0.034, 0.030, 0.026], Stuff::Cloth);
const SLEEVE: Ink = Ink::new([0.060, 0.068, 0.045], Stuff::Cloth);
/// Рука, которая держит рукоять в точке at. s: −1 левая, 1 правая; fingers — куда смотрят костяшки, thumb — где большой палец,
/// elbow — направление от запястья к локтю. Всё в осях оружия.
fn arm(s: f32, at: Vec3, fingers: Vec3, thumb: Vec3, elbow: Vec3, curl: f32) -> Solid {
    let mut l = Lumps::new(3.0 + s);
    figure::hand(&mut l, s, SKIN, curl, false);
    // Перчатка без пальцев.
    l.dye([0.0, -0.272, 0.002], [0.05, 0.053, 0.053], GLOVE);
    let thumb = (thumb - fingers * thumb.dot(fingers)).normalize();
    let turn = Quat::from_mat3(&Mat3::from_cols(fingers.cross(thumb), -fingers, -thumb));
    // Рукоять лежит у основания пальцев.
    let palm = Vec3::new(-s * 0.027, -0.322, 0.0);
    let mut all = l.mesh(0.0055).moved(Transform::from_translation(at - turn * palm).with_rotation(turn));
    let wrist = at + turn * (Vec3::new(0.0, -0.212, 0.0) - palm);
    let p = |k: f32| (wrist + elbow.normalize() * k).to_array();
    let mut l = Lumps::new(9.0 + s);
    l.fold = 0.004;
    l.rod(p(-0.012), p(0.06), 0.0275, 0.03, 0.0, GLOVE);
    // Подвёрнутая манжета.
    l.rod(p(0.034), p(0.058), 0.0385, 0.041, 0.002, SLEEVE.dim(0.8));
    l.rod(p(0.045), p(0.46), 0.035, 0.056, 0.01, SLEEVE);
    all.add(&l.mesh(0.0085));
    all
}

/// Оружие вместе с руками, одной сеткой.
fn view(i: Option<Item>) -> Solid {
    let back = rest(i).rotation.inverse();
    let mut all = Solid::default();
    // Локти за нижним краем экрана.
    let (right, left) = (back * Vec3::new(0.42, -0.62, 0.66), back * Vec3::new(-0.42, -0.72, 0.52));
    let Some(i) = i else {
        all.add(&arm(1.0, Vec3::ZERO, Vec3::new(-0.1, 0.35, -0.93).normalize(), Vec3::new(-0.35, 0.9, 0.3), right, 2.0));
        all.add(&arm(-1.0, Vec3::new(-0.36, -0.02, 0.0), Vec3::new(0.1, 0.35, -0.93).normalize(), Vec3::new(0.35, 0.9, 0.3), left, 2.0));
        return all;
    };
    all.add(&solid(&weapon(i).unwrap_or_default()));
    if melee(i) {
        let y = match i {
            Item::Axe => 0.046,
            Item::Sledge => 0.05,
            _ => 0.03,
        };
        all.add(&arm(1.0, Vec3::new(0.0, y, -0.03), Vec3::NEG_Y, Vec3::NEG_Z, right, 1.35));
        if matches!(i, Item::Sledge | Item::Bat | Item::Axe) {
            all.add(&arm(-1.0, Vec3::new(0.0, y, 0.09), Vec3::NEG_Y, Vec3::NEG_Z, left, 1.35));
        }
    } else if matches!(i, Item::SportBow | Item::CompoundBow) {
        // Лук держит левая, тетиву — правая.
        all.add(&arm(-1.0, Vec3::new(0.0, -0.01, 0.0), Vec3::NEG_Z, Vec3::Y, left, 1.3));
        all.add(&arm(1.0, Vec3::new(0.012, 0.0, 0.10), Vec3::new(-0.55, 0.1, -0.83).normalize(), Vec3::Y, right, 1.1));
    } else {
        let tilt = Quat::from_rotation_x(-0.24);
        // У дробовика и карабина нет отдельной рукояти: кисть лежит на шейке приклада.
        let (at, turn) = if matches!(i, Item::Shotgun | Item::Carbine) { (Vec3::new(0.0, 0.05, 0.075), Quat::from_rotation_x(-0.75)) } else { (Vec3::new(0.0, 0.0, 0.004), tilt) };
        all.add(&arm(1.0, at, turn * Vec3::NEG_Z, turn * Vec3::Y, right, 1.35));
        match support(i) {
            Some(p) => all.add(&arm(-1.0, Vec3::from(p) + Vec3::Y * 0.004, Vec3::new(0.94, 0.34, 0.0).normalize(), Vec3::NEG_Z, left, 1.0)),
            // Пистолет обнимает и вторая ладонь.
            None => all.add(&arm(-1.0, Vec3::new(-0.012, -0.012, 0.0), tilt * Vec3::new(0.35, 0.0, -0.94).normalize(), tilt * Vec3::Y, left, 1.25)),
        }
    }
    all
}

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, skin: Res<ModelSkin>) {
    let look = MeshMaterial3d(skin.0.clone());
    let hand = commands.spawn((Hand, Transform::default(), Visibility::default())).id();
    let items: Vec<_> = [None].into_iter().chain(ALL_ITEMS.into_iter().filter(|i| weapon(*i).is_some()).map(Some)).collect();
    let made: Vec<_> = std::thread::scope(|s| {
        let jobs: Vec<_> = items.iter().map(|i| s.spawn(move || view(*i).mesh())).collect();
        jobs.into_iter().map(|j| j.join().expect("лепка рук")).collect()
    });
    for (item, mesh) in items.into_iter().zip(made) {
        let m = commands.spawn((Held(item), Mesh3d(meshes.add(mesh)), look.clone(), MeshTag::default(), NotShadowCaster, Visibility::Hidden)).id();
        commands.entity(hand).add_child(m);
    }
    let nock = commands.spawn((Nock, Mesh3d(meshes.add(model(&flying()))), look, MeshTag::default(), NotShadowCaster, Transform::default(), Visibility::Hidden)).id();
    commands.entity(hand).add_child(nock);
    let torch = commands
        .spawn((
            Torch,
            SpotLight { color: Color::srgb(1.0, 0.93, 0.8), intensity: 0.0, range: 42.0, radius: 0.02, inner_angle: 0.08, outer_angle: 0.54, shadow_maps_enabled: true, shadow_depth_bias: 0.03, ..default() },
            // На левом плече: руки и оружие остаются под лучом и не слепят.
            Transform::from_xyz(-0.26, 0.04, 0.05),
        ))
        .id();
    commands
        .spawn((
            Eye,
            Camera3d::default(),
            Projection::Perspective(PerspectiveProjection { near: 0.04, far: 1200.0, ..default() }),
            Tonemapping::TonyMcMapface,
            // Остальное ставит `quality`: свечение, сглаживание, затенение углов, лучи, угол обзора.
            Msaa::Off,
            ColorGrading::default(),
            DistanceFog::default(),
            SpatialListener::new(0.3),
            Transform::default(),
        ))
        .add_children(&[hand, torch]);
}

pub fn camera(s: Res<Session>, c: Res<Controls>, time: Res<Time>, mut rig: ResMut<Rig>, mut eye: Single<&mut Transform, With<Eye>>) {
    let dt = time.delta_secs();
    let now = &s.now().people[s.me()];
    let mut p = Vec3::from(now.p);
    // Ступеньку партия проходит рывком в полблока, глаза поднимаются плавно.
    let lift = s.now().me.lift;
    let was = rig.feet.replace((now.p[1], lift)).unwrap_or((now.p[1], lift));
    let (up, tilt) = (now.p[1] + lift - was.0 - was.1, lift - was.1);
    // На склоне шаг на ступеньку и сдвиг земли гасят друг друга, остаётся только ход по скату.
    if dt > 0.0 && (0.08..1.3).contains(&up.abs()) && up.abs() / dt > 7.0 && (up > 0.0 || tilt.abs() > 0.08) {
        rig.lag -= up;
    }
    p.y += lift;
    rig.lag *= (-14.0 * dt).exp();
    let low = STAND - if now.prone { LIE } else if now.crouch { SIT } else { STAND };
    rig.low += (low - rig.low) * (1.0 - (-12.0 * dt).exp());
    let pace = if !now.moving { 0.0 } else if now.running { 1.0 } else { 0.55 };
    rig.bob += (pace - rig.bob) * (1.0 - (-8.0 * dt).exp());
    rig.time += dt * if now.running { 13.0 } else { 8.5 };
    let bob = rig.bob * 0.035;
    p.y += STAND - rig.low + rig.lag + (rig.time * 1.0).sin().abs() * bob - bob * 0.5;
    let look = Quat::from_euler(EulerRot::YXZ, c.yaw, c.pitch, (rig.time * 0.5).sin() * bob * 0.12);
    let side = look * Vec3::X * (rig.time * 0.5).cos() * bob * 0.6;
    let w = s.world();
    let off = aside(now.p, &|c| w.get(c));
    // Первый кадр камеры ставит глаза сразу.
    rig.off = if dt > 0.0 { rig.off.lerp(off, 1.0 - (-14.0 * dt).exp()) } else { off };
    p += rig.off;
    // Мёртвый смотрит с пола вбок.
    **eye = if now.down { Transform::from_translation(Vec3::from(now.p) + Vec3::Y * (0.35 + lift)).with_rotation(Quat::from_euler(EulerRot::YXZ, c.yaw, c.pitch * 0.3, 1.2)) } else { Transform::from_translation(p + side).with_rotation(look) };
}

fn torch(s: Res<Session>, film: Res<crate::finale::Film>, quality: Res<crate::quality::Quality>, mut light: Single<(&mut SpotLight, &mut Visibility), With<Torch>>) {
    let me = &s.now().people[s.me()];
    let on = me.light && !film.on && !me.down && me.fallen.is_none();
    // Погашенный фонарик прячем: иначе карта его теней рисуется каждый кадр впустую.
    light.1.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
    // Выключенные тени — это и тень от фонарика.
    light.0.shadow_maps_enabled = quality.shadows().is_some();
    light.0.intensity = if on { 1_900_000.0 } else { 0.0 };
}

/// Движения рук: всё гаснет само.
#[derive(Resource, Default)]
pub struct Moves {
    /// Для снимков: удар или отдача остановлены в этой доле.
    pub still: Option<f32>,
    /// Идущий удар или отдача: 0 — начало, 1 — конец.
    blow: f32,
    /// Какой по счёту удар: замахи чередуются.
    count: u32,
    last: f32,
    /// Оружие опущено: только что достали другое, бежим или заняты делом.
    low: f32,
    run: f32,
    shown: Option<Item>,
    /// Куда смотрели в прошлом кадре и насколько руки отстают от взгляда.
    look: Vec2,
    lag: Vec2,
    sky: f32,
}

/// Плавный переход между опорными положениями: время, сдвиг, повороты вокруг X, Y, Z.
fn keys(t: f32, k: &[(f32, [f32; 3], [f32; 3])]) -> (Vec3, Quat) {
    let j = k.iter().position(|k| k.0 >= t).unwrap_or(k.len() - 1).max(1);
    let (a, b) = (&k[j - 1], &k[j]);
    let x = ((t - a.0) / (b.0 - a.0)).clamp(0.0, 1.0);
    let x = x * x * (3.0 - 2.0 * x);
    let mix = |a: [f32; 3], b: [f32; 3]| Vec3::from(a).lerp(b.into(), x);
    let r = mix(a.2, b.2);
    (mix(a.1, b.1), Quat::from_euler(EulerRot::YXZ, r.y, r.x, r.z))
}
const SLASH: [(f32, [f32; 3], [f32; 3]); 5] = [(0.0, [0.0; 3], [0.0; 3]), (0.22, [0.10, 0.10, 0.10], [0.45, -0.55, -0.35]), (0.42, [-0.12, 0.02, -0.16], [-0.75, 0.55, 0.55]), (0.58, [-0.30, -0.13, -0.08], [-1.25, 1.05, 0.8]), (1.0, [0.0; 3], [0.0; 3])];
const CHOP: [(f32, [f32; 3], [f32; 3]); 5] = [(0.0, [0.0; 3], [0.0; 3]), (0.26, [-0.04, 0.17, 0.10], [0.85, 0.08, 0.0]), (0.44, [-0.10, 0.02, -0.18], [-0.65, 0.12, 0.05]), (0.60, [-0.12, -0.18, -0.12], [-1.25, 0.12, 0.05]), (1.0, [0.0; 3], [0.0; 3])];
const PUNCH: [(f32, [f32; 3], [f32; 3]); 4] = [(0.0, [0.0; 3], [0.0; 3]), (0.2, [0.03, 0.0, 0.10], [0.1, -0.1, 0.0]), (0.45, [-0.10, 0.12, -0.26], [0.15, 0.25, 0.1]), (1.0, [0.0; 3], [0.0; 3])];

fn hand(s: Res<Session>, (rig, film): (Res<Rig>, Res<crate::finale::Film>), c: Res<Controls>, time: Res<Time>, mut m: ResMut<Moves>, mut hand: Single<&mut Transform, With<Hand>>, mut held: Query<(&Held, &mut Visibility)>, mut nock: Single<(&mut Transform, &mut Visibility), (With<Nock>, Without<Hand>, Without<Held>)>) {
    let (me, now) = (&s.now().people[s.me()], &s.now().me);
    let dt = time.delta_secs();
    let ease = |a: &mut f32, b: f32, k: f32| *a += (b - *a) * (1.0 - (-k * dt).exp());
    // Новое оружие поднимается снизу.
    if m.shown != me.weapon {
        m.shown = me.weapon;
        (m.low, m.blow) = (1.0, 1.0);
    }
    let alive = !me.down && me.fallen.is_none() && !film.on;
    for (h, mut v) in &mut held {
        v.set_if_neq(if h.0 == m.shown && alive { Visibility::Inherited } else { Visibility::Hidden });
    }
    let gun = me.weapon.is_some_and(|w| !melee(w));
    // Новый удар виден по тому, что перезарядка снова выросла.
    if me.swing > m.last + 0.05 {
        m.blow = 0.0;
        m.count += 1;
    }
    m.last = me.swing;
    m.blow = m.still.unwrap_or((m.blow + dt * if gun { 4.5 } else { 2.6 }).min(1.0));
    let busy = now.act.as_ref().map(|a| a.1.clamp(0.0, 1.0));
    ease(&mut m.low, if busy.is_some() { if gun { 0.35 } else { 0.8 } } else { 0.0 }, 9.0);
    ease(&mut m.run, if me.running && me.moving { 1.0 } else { 0.0 }, 8.0);
    // Руки отстают от взгляда и догоняют его.
    let look = Vec2::new(c.yaw, c.pitch);
    let turn = (look - m.look).clamp(Vec2::splat(-0.3), Vec2::splat(0.3));
    m.look = look;
    m.lag = ((m.lag + turn * 0.55) * (-11.0 * dt).exp()).clamp(Vec2::splat(-0.13), Vec2::splat(0.13));

    // Натянутый лук подтягивают к лицу.
    let draw = now.draw;
    nock.0.translation = Vec3::new(0.0, 0.006, -0.2 + 0.16 * draw);
    nock.1.set_if_neq(if draw > 0.0 { Visibility::Inherited } else { Visibility::Hidden });

    let (push, spin) = if gun {
        // Отдача: рывок назад за миг, возврат плавный.
        let k = (-m.blow * 7.0).exp() * (1.0 - (-m.blow * 60.0).exp());
        let heavy = if support(me.weapon.unwrap_or(Item::Pistol)).is_some() { 1.0 } else { 0.7 };
        (Vec3::new(0.0, 0.012, 0.10) * k * heavy, Quat::from_euler(EulerRot::YXZ, 0.02 * k, 0.22 * k * heavy, -0.05 * k))
    } else if me.weapon.is_none() {
        keys(m.blow, &PUNCH)
    } else if matches!(me.weapon, Some(Item::Axe | Item::Sledge)) || m.count.is_multiple_of(2) {
        keys(m.blow, &CHOP)
    } else {
        keys(m.blow, &SLASH)
    };
    let rest = rest(m.shown);
    let step = rig.time * 0.5;
    let bob = Vec3::new(step.cos() * 0.012, (step * 2.0).sin().abs() * -0.014, 0.0) * rig.bob;
    let breath = Vec3::Y * (time.elapsed_secs() * 1.5).sin() * 0.0025;
    // На бегу оружие опущено и повёрнуто поперёк.
    let run = Transform::from_translation(Vec3::new(-0.03, -0.075, 0.05) * m.run + Vec3::new(step.cos() * 0.03, (step * 2.0).cos() * 0.014, 0.0) * m.run).with_rotation(Quat::from_euler(EulerRot::YXZ, 0.55 * m.run, -0.28 * m.run, 0.25 * m.run));
    // Перезарядка: ствол вверх и набок, рука ходит за магазином.
    let load = busy.filter(|_| gun).map_or(0.0, |t| (t * PI).sin().powf(0.6));
    let tool = Quat::from_euler(EulerRot::YXZ, 0.35 * load, 0.42 * load - 0.7 * m.low * (1.0 - load), 0.5 * load);
    let dip = Vec3::new(-0.03 * load, -0.34 * m.low * (1.0 - 0.7 * load) + (busy.unwrap_or(0.0) * 14.0).sin() * 0.012 * load, 0.03 * load);
    let lag = Quat::from_euler(EulerRot::YXZ, -m.lag.x * 0.7, -m.lag.y * 0.7, m.lag.x * 0.5);
    **hand = Transform {
        translation: rest.translation + bob + breath + push + dip + run.translation + Vec3::new(m.lag.x * 0.12, -m.lag.y * 0.10, 0.0) + Vec3::new(-0.04, 0.05, 0.10) * draw,
        rotation: lag * run.rotation * spin * tool * rest.rotation,
        scale: Vec3::ONE,
    };
}

/// Под крышей руки темнеют вместе с комнатой.
fn shade(mut commands: Commands, s: Res<Session>, time: Res<Time>, mut m: ResMut<Moves>, all: Query<(Entity, &MeshTag), Or<(With<Held>, With<Nock>)>>) {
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
    app.init_resource::<Rig>()
        .init_resource::<Moves>()
        .add_systems(Startup, setup)
        .add_systems(OnEnter(Phase::Play), |mut rig: ResMut<Rig>| *rig = Rig::default())
        .add_systems(Update, (camera, torch, hand, shade).chain().run_if(in_state(Phase::Play)));
}

#[cfg(test)]
mod tests {
    use super::*;
    use world::B;

    /// Прижатый к стене на лестнице смотрит на неё снаружи, и глаза не уходят в соседнюю клетку.
    #[test]
    fn eyes_stay_outside_the_ladder() {
        for d in world::TURNS {
            // Лестница в клетке [5, y, 5], стена позади неё.
            let get = |c: world::Cell| if c[0] == 5 && c[2] == 5 { B::Ladder } else if c[0] == 5 - d[0] && c[2] == 5 - d[2] { B::Brick } else { B::Air };
            for far in [0.3, 0.5, 0.9] {
                let p = [5.5 + d[0] as f32 * (far - 0.5), 9.0, 5.5 + d[2] as f32 * (far - 0.5)];
                let e = Vec3::from(p) + aside(p, &get);
                let out = (e.x - 5.5) * d[0] as f32 + (e.z - 5.5) * d[2] as f32 + 0.5;
                assert!((0.77..0.95).contains(&out), "{d:?} {far}: {out}");
            }
        }
        assert_eq!(aside([5.5, 9.0, 5.5], &|_| B::Air), Vec3::ZERO);
    }
}
