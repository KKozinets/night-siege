//! Глаза игрока: камера между шагами партии и фонарик. Руки и оружие — в `hands`.
use crate::{
    Phase,
    hands::{Moves, climb},
    input::Controls,
    session::Session,
};
use bevy::{core_pipeline::tonemapping::Tonemapping, prelude::*, render::view::ColorGrading};

/// Камера игрока.
#[derive(Component)]
pub struct Eye;
#[derive(Component)]
struct Torch;
/// Плавность камеры: шаг на ступеньку и приседание не дёргают взгляд.
#[derive(Resource, Default)]
pub struct Rig {
    /// Насколько глаза отстают по высоте после шага на ступеньку.
    lag: f32,
    /// Высота ног в прошлом кадре и сдвиг нарисованной земли под ними.
    feet: Option<(f32, f32)>,
    /// Насколько глаза ниже роста стоя.
    low: f32,
    pub bob: f32,
    pub time: f32,
    /// На лестнице глаза чуть отходят от перекладин.
    back: Vec3,
}

/// Высота глаз стоя, сидя и лёжа, как в `sim::Player::eye`.
pub const STAND: f32 = 1.62;
pub const SIT: f32 = 1.05;
pub const LIE: f32 = 0.45;

fn setup(mut commands: Commands) {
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
        .add_child(torch);
}

pub fn camera(s: Res<Session>, c: Res<Controls>, hands: Res<Moves>, time: Res<Time>, mut rig: ResMut<Rig>, mut eye: Single<&mut Transform, With<Eye>>) {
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
    let back = climb(s.world(), now.p.into(), look * Vec3::NEG_Z).map_or(Vec3::ZERO, |l| l.retreat(p));
    rig.back = rig.back.lerp(back, 1.0 - (-10.0 * dt).exp());
    // Отдача и удар толкают взгляд, но прицел сразу возвращается на место.
    let push = hands.head.at;
    let look = look * Quat::from_euler(EulerRot::YXZ, push.y, push.x, push.z);
    p += rig.back;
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

pub fn plugin(app: &mut App) {
    app.init_resource::<Rig>()
        .add_systems(Startup, setup)
        .add_systems(OnEnter(Phase::Play), |mut rig: ResMut<Rig>| *rig = Rig::default())
        .add_systems(Update, (camera, torch).chain().run_if(in_state(Phase::Play)));
}
