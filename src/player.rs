//! Глаза игрока: камера между шагами партии и фонарик. Руки и оружие — в `hands`.
use crate::{
    Phase,
    hands::Moves,
    input::Controls,
    motion::Soft,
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
    /// Фаза ходьбы: шаг — половина оборота. Растёт с пройденным, поэтому у стены никто не марширует на месте.
    pub time: f32,
    place: Option<Vec2>,
    pace: Soft,
    /// Угол обзора по высоте сейчас: прицел его сужает. Радианы.
    pub fov: f32,
    /// Насколько глаза отведены от пожарной лестницы.
    off: Vec3,
}

impl Rig {
    /// Тангенс половины угла обзора: по нему место в мире переводят в место на экране.
    pub fn half(&self) -> f32 {
        (if self.fov > 0.0 { self.fov } else { 1.13 } / 2.0).tan()
    }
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

fn setup(mut commands: Commands) {
    let torch = commands
        .spawn((
            Torch,
            crate::bodies::lit(),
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
    // Длина шага та же, по которой партия играет его звук.
    let place = Vec2::new(now.p[0], now.p[2]);
    let gone = rig.place.replace(place).map_or(0.0, |was| was.distance(place));
    // Скорость сглажена: толчок о забор или поправка сервера не сбивают шаг.
    if gone < 1.0 && dt > 0.0 {
        rig.pace.chase(gone / dt, 14.0, dt);
    }
    rig.time = (rig.time + std::f32::consts::PI * rig.pace.x.max(0.0) * dt / if now.running { 2.6 } else { 1.9 }).rem_euclid(std::f32::consts::TAU);
    let bob = rig.bob * 0.035;
    p.y += STAND - rig.low + rig.lag - (rig.time * 2.0).cos() * bob * 0.5;
    let look = Quat::from_euler(EulerRot::YXZ, c.yaw, c.pitch, rig.time.sin() * bob * 0.12);
    let side = look * Vec3::X * rig.time.sin() * bob * 0.6;
    let w = s.world();
    let off = aside(now.p, &|c| w.get(c));
    // Первый кадр камеры ставит глаза сразу.
    rig.off = if dt > 0.0 { rig.off.lerp(off, 1.0 - (-14.0 * dt).exp()) } else { off };
    p += rig.off;
    // Отдача и удар толкают взгляд, но прицел сразу возвращается на место.
    let push = hands.head.at;
    let look = look * Quat::from_euler(EulerRot::YXZ, push.y, push.x + hands.nod, push.z);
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

/// Прицел сужает угол обзора: цель ближе, края уходят. Без прицела он такой, как в настройках.
fn lens(s: Res<Session>, q: Res<crate::quality::Quality>, hands: Res<Moves>, film: Res<crate::finale::Film>, mut rig: ResMut<Rig>, mut eye: Single<&mut Projection, With<Eye>>) {
    let near = 1.0 + (crate::hands::zoom(s.now().me.weapon) - 1.0) * hands.aim;
    let fov = 2.0 * ((q.fov() / 2.0).tan() / near).atan();
    rig.fov = fov;
    if !film.on && matches!(&**eye, Projection::Perspective(p) if p.fov != fov)
        && let Projection::Perspective(p) = &mut **eye
    {
        p.fov = fov;
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Rig>()
        .add_systems(Startup, setup)
        .add_systems(OnEnter(Phase::Play), |mut rig: ResMut<Rig>| *rig = Rig::default())
        .add_systems(Update, ((camera, torch).chain(), lens.after(crate::hands::Placed)).run_if(in_state(Phase::Play)));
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
