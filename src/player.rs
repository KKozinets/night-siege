//! Глаза и руки игрока: камера между шагами партии, фонарик, оружие в руке.
use crate::{
    Phase,
    input::Controls,
    session::{Person, Session, View},
    shapes::{Block, model},
};
use bevy::{
    camera::Hdr,
    core_pipeline::tonemapping::Tonemapping,
    light::NotShadowCaster,
    post_process::bloom::Bloom,
    prelude::*,
};
use sim::Item;
use std::f32::consts::PI;
use world::V3;

/// Камера игрока.
#[derive(Component)]
pub struct Eye;
#[derive(Component)]
struct Torch;
/// Модель предмета в руке: какой вещи она принадлежит, None — кулак.
#[derive(Component)]
struct Held(Option<Item>);
#[derive(Component)]
struct Hand;
/// Материал рук: под крышей темнеет вместе с комнатой.
#[derive(Resource)]
struct Glove(Handle<StandardMaterial>);

/// Плавность камеры: шаг на ступеньку и приседание не дёргают взгляд.
#[derive(Resource, Default)]
pub struct Rig {
    /// Насколько глаза отстают по высоте после шага на ступеньку.
    lag: f32,
    /// Последний шаг партии поднял игрока на ступеньку.
    stepped: bool,
    /// Насколько глаза ниже роста стоя.
    low: f32,
    bob: f32,
    time: f32,
}

/// Высота глаз стоя и сидя, как в `sim::Player::eye`.
const STAND: f32 = 1.62;
const SIT: f32 = 1.05;
const LIE: f32 = 0.45;

/// Место между двумя шагами партии.
pub fn between(a: V3, b: V3, t: f32) -> Vec3 {
    let (a, b) = (Vec3::from(a), Vec3::from(b));
    // Перенос на другое место не растягиваем.
    if a.distance_squared(b) > 9.0 { b } else { a.lerp(b, t) }
}
/// Тот же человек шагом раньше.
pub fn before(v: &View, k: usize, now: &Person) -> Person {
    v.people.get(k).copied().unwrap_or(*now)
}

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>) {
    let look = mats.add(StandardMaterial { perceptual_roughness: 0.75, reflectance: 0.3, ..default() });
    commands.insert_resource(Glove(look.clone()));
    let skin = [0.42, 0.25, 0.17];
    let sleeve = [0.055, 0.065, 0.045];
    let (steel, wood, dark) = ([0.30, 0.31, 0.33], [0.20, 0.15, 0.07], [0.03, 0.03, 0.035]);
    let arm = [Block::new([0.0, -0.02, 0.17], [0.085, 0.085, 0.3], sleeve), Block::new([0.0, 0.0, 0.0], [0.075, 0.08, 0.1], skin), Block::new([-0.03, 0.025, -0.03], [0.03, 0.03, 0.07], skin)];
    let with = |more: &[Block]| [&arm[..], more].concat();
    let items = [
        (None, with(&[Block::new([0.0, 0.0, -0.06], [0.08, 0.075, 0.05], skin)])),
        (Some(Item::Knife), with(&[Block::new([0.0, 0.03, -0.06], [0.03, 0.035, 0.12], wood), Block::new([0.0, 0.035, -0.22], [0.008, 0.04, 0.2], steel), Block::new([0.0, 0.03, -0.12], [0.05, 0.05, 0.012], dark)])),
        (Some(Item::Axe), with(&[Block::new([0.0, 0.06, -0.12], [0.035, 0.035, 0.5], wood), Block::new([0.0, 0.03, -0.35], [0.028, 0.17, 0.09], steel), Block::new([0.0, -0.07, -0.35], [0.012, 0.05, 0.12], [0.62, 0.64, 0.66])])),
        (
            Some(Item::Pistol),
            with(&[
                Block::new([0.0, 0.085, -0.08], [0.034, 0.042, 0.22], dark),
                Block::new([0.0, 0.05, -0.05], [0.03, 0.04, 0.14], [0.07, 0.07, 0.075]),
                Block::new([0.0, 0.0, -0.005], [0.03, 0.09, 0.045], wood),
                Block::new([0.0, 0.112, -0.18], [0.006, 0.012, 0.01], steel),
            ]),
        ),
    ];
    let hand = commands.spawn((Hand, Transform::default(), Visibility::default())).id();
    for (item, blocks) in items {
        let m = commands.spawn((Held(item), Mesh3d(meshes.add(model(&blocks))), MeshMaterial3d(look.clone()), NotShadowCaster, Visibility::Hidden)).id();
        commands.entity(hand).add_child(m);
    }
    let torch = commands
        .spawn((
            Torch,
            SpotLight { color: Color::srgb(1.0, 0.93, 0.8), intensity: 0.0, range: 42.0, radius: 0.02, inner_angle: 0.16, outer_angle: 0.46, shadow_maps_enabled: true, shadow_depth_bias: 0.03, ..default() },
            // В левой руке: правая с оружием не попадает в луч и не слепит.
            Transform::from_xyz(-0.24, -0.16, 0.05),
        ))
        .id();
    commands
        .spawn((
            Eye,
            Camera3d::default(),
            Hdr,
            Projection::Perspective(PerspectiveProjection { fov: 1.22, near: 0.04, far: 1200.0, ..default() }),
            Tonemapping::TonyMcMapface,
            Bloom { intensity: 0.09, ..Bloom::NATURAL },
            Msaa::Sample4,
            DistanceFog::default(),
            SpatialListener::new(0.3),
            Transform::default(),
        ))
        .add_children(&[hand, torch]);
}

/// Отметить шаг на ступеньку: по высоте камера догоняет плавно.
fn after_step(s: Res<Session>, mut rig: ResMut<Rig>) {
    let k = s.me();
    let now = &s.now().people[k];
    let up = now.p[1] - before(s.was(), k, now).p[1];
    rig.stepped = (0.45..1.3).contains(&up);
    if rig.stepped {
        rig.lag -= up;
    }
}

pub fn camera(s: Res<Session>, c: Res<Controls>, time: Res<Time>, fixed: Res<Time<Fixed>>, mut rig: ResMut<Rig>, mut eye: Single<&mut Transform, With<Eye>>) {
    let (k, dt) = (s.me(), time.delta_secs());
    let now = &s.now().people[k];
    let was = before(s.was(), k, now);
    let mut p = between(was.p, now.p, fixed.overstep_fraction());
    if rig.stepped {
        p.y = now.p[1];
    }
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
    // Мёртвый смотрит с пола вбок.
    **eye = if now.down { Transform::from_translation(Vec3::from(now.p) + Vec3::Y * 0.35).with_rotation(Quat::from_euler(EulerRot::YXZ, c.yaw, c.pitch * 0.3, 1.2)) } else { Transform::from_translation(p + side).with_rotation(look) };
}

fn torch(s: Res<Session>, mut light: Single<&mut SpotLight, With<Torch>>) {
    let me = &s.now().people[s.me()];
    light.intensity = if me.light && !me.down { 2_400_000.0 } else { 0.0 };
}

fn hand(s: Res<Session>, rig: Res<Rig>, time: Res<Time>, mut hand: Single<&mut Transform, With<Hand>>, mut held: Query<(&Held, &mut Visibility)>, mut blow: Local<(f32, f32)>) {
    let me = &s.now().people[s.me()];
    for (h, mut v) in &mut held {
        let on = h.0 == me.weapon && !me.down;
        v.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
    }
    // Новый удар виден по тому, что перезарядка снова выросла.
    let (last, t) = &mut *blow;
    if me.swing > *last + 0.05 {
        *t = 1.0;
    }
    *last = me.swing;
    *t = (*t - time.delta_secs() * 3.4).max(0.0);
    let gun = me.weapon == Some(Item::Pistol);
    let k = (*t * PI).sin();
    let sway = Vec3::new((rig.time * 0.5).cos() * 0.012, (rig.time).sin().abs() * -0.012, 0.0) * rig.bob;
    let rest = Transform::from_xyz(0.25, -0.27, -0.55).with_rotation(Quat::from_euler(EulerRot::YXZ, 0.08, 0.06, 0.0));
    let turn = if gun { Quat::from_rotation_x(k * 0.35) } else { Quat::from_euler(EulerRot::YXZ, k * 0.75, -k * 0.85, k * 0.3) };
    let push = if gun { Vec3::new(0.0, 0.02, 0.07) } else { Vec3::new(-0.16, 0.05, -0.2) } * k;
    **hand = Transform { translation: rest.translation + sway + push, rotation: rest.rotation * turn, scale: Vec3::splat(0.82) };
}

fn shade(s: Res<Session>, time: Res<Time>, glove: Res<Glove>, mut mats: ResMut<Assets<StandardMaterial>>, mut now: Local<f32>) {
    let to = if crate::bodies::roofed(&s, Vec3::from(s.now().people[s.me()].p)) { 0.35 } else { 1.0 };
    if (*now - to).abs() > 0.005 {
        *now = if *now == 0.0 { to } else { *now + (to - *now) * (1.0 - (-5.0 * time.delta_secs()).exp()) };
        if let Some(mut m) = mats.get_mut(&glove.0) {
            m.base_color = Color::linear_rgb(*now, *now, *now);
        }
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Rig>()
        .add_systems(Startup, setup)
        .add_systems(FixedUpdate, after_step.after(crate::step).run_if(in_state(Phase::Play)))
        .add_systems(Update, (camera, torch, hand, shade).chain().run_if(in_state(Phase::Play)));
}
