//! Небо, солнце, луна и туман по часам партии.
use crate::{Phase, mesher::S, player::Eye, quality::Quality, session::Session, weather::{Gloom, Painted}};
use bevy::{
    asset::embedded_asset,
    camera::Exposure,
    light::{CascadeShadowConfigBuilder, DirectionalLightShadowMap, FogVolume, NotShadowCaster, NotShadowReceiver, VolumetricFog, VolumetricLight},
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
    shader::ShaderRef,
};
use std::f32::consts::PI;

/// То же, что `Sky` в `shaders/heaven.wesl`.
#[derive(Clone, Copy, Default, Debug, ShaderType)]
pub struct SkyParams {
    zenith: Vec4,
    horizon: Vec4,
    sun: Vec4,
    moon: Vec4,
    glow: Vec4,
    /// Тучи, туман, дождь.
    pub air: Vec4,
}
impl SkyParams {
    /// Все числа подряд, в порядке `heaven.wesl`.
    pub fn rows(&self) -> [Vec4; 6] {
        [self.zenith, self.horizon, self.sun, self.moon, self.glow, self.air]
    }
    /// Разницы на глаз нет.
    pub fn near(&self, b: &SkyParams) -> bool {
        self.rows().into_iter().zip(b.rows()).all(|(a, b)| (a - b).abs().cmple(Vec4::splat(0.0015) + b.abs() * 0.004).all())
    }
}

/// Небо этого кадра для тех, кто его отражает.
#[derive(Resource, Default)]
pub struct Heaven {
    pub sky: SkyParams,
    /// Свет на ровной земле под открытым небом, в тех же единицах, что цвета неба.
    pub light: Vec3,
}

#[derive(Asset, AsBindGroup, TypePath, Clone)]
struct SkyMaterial {
    #[uniform(0)]
    p: SkyParams,
    /// Рисовать после домов: закрытое ими небо не считается.
    last: bool,
}
impl Material for SkyMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://night_siege/shaders/sky.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        if self.last { AlphaMode::Blend } else { AlphaMode::Opaque }
    }
    // Среди прозрачного небо самое дальнее: стёкла и вода ложатся поверх него.
    fn depth_bias(&self) -> f32 {
        if self.last { -1.0e5 } else { 0.0 }
    }
}

#[derive(Component)]
struct Dome(Handle<SkyMaterial>);
/// Единственный направленный свет: днём солнце, ночью луна. Меняются местами, когда оба погашены.
#[derive(Component)]
struct Beam;

/// Воздух с пылью вокруг игрока: в нём видны лучи.
#[derive(Component)]
struct Haze;

/// Во сколько раз пыль реже, чем нужно для той же яркости лучей при обычном свете.
const THIN: f32 = 0.25;

/// Освещение на данный час.
#[derive(Clone, Copy, Debug)]
struct Hour {
    sun: Vec3,
    moon: Vec3,
    /// Сила солнца и луны, 0..1.
    day: f32,
    night: f32,
    /// Заря: 1, когда солнце у горизонта.
    dusk: f32,
}

fn hour(clock: f32) -> Hour {
    // Солнце над горизонтом с 5 до 21:30, как в расчёте видимости у партии.
    let t = (clock - 5.0) / 16.5;
    let arc = |t: f32| Vec3::new((PI * t).cos(), (PI * t).sin() * 0.9, 0.42).normalize();
    let up = (PI * t).sin();
    let day = if (0.0..1.0).contains(&t) { (up * 3.2).clamp(0.0, 1.0) } else { 0.0 };
    let m = ((clock - 21.0).rem_euclid(24.0)) / 8.5;
    let night = if m < 1.0 { ((PI * m).sin() * 4.0).clamp(0.0, 1.0) } else { 0.0 };
    // Под горизонтом сумерки гаснут за полчаса.
    let low = if (0.0..1.0).contains(&t) { 1.0 - (up / 0.45).clamp(0.0, 1.0) } else { (1.0 - (-t).max(t - 1.0) * 16.5 / 0.8).clamp(0.0, 1.0) };
    Hour { sun: arc(t), moon: arc(m.clamp(0.0, 1.0)), day, night, dusk: low }
}

fn mix(a: Vec3, b: Vec3, t: f32) -> Vec3 {
    a.lerp(b, t.clamp(0.0, 1.0))
}

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<SkyMaterial>>) {
    let look = mats.add(SkyMaterial { p: default(), last: false });
    commands.spawn((
        Dome(look.clone()),
        Mesh3d(meshes.add(Sphere::new(900.0).mesh().ico(3).expect("сфера неба"))),
        MeshMaterial3d(look),
        // Наизнанку: видно изнутри.
        Transform::from_scale(Vec3::new(-1.0, 1.0, 1.0)),
        NotShadowCaster,
        NotShadowReceiver,
        Visibility::Hidden,
    ));
    commands.spawn((
        Beam,
        DirectionalLight { illuminance: 0.0, shadow_maps_enabled: true, shadow_depth_bias: 0.04, shadow_normal_bias: 1.4, ..default() },
        VolumetricLight,
        CascadeShadowConfigBuilder::default().build(),
    ));
    commands.spawn((Haze, FogVolume { density_factor: 0.0, absorption: 0.0, scattering: 0.5, scattering_asymmetry: 0.72, ..default() }, Transform::from_scale(Vec3::new(160.0, 70.0, 160.0))));
}

/// Тени по настройкам: размер карты, дальность, число ступеней.
fn shadows(quality: Res<Quality>, mut map: ResMut<DirectionalLightShadowMap>, mut commands: Commands, mut beam: Single<(Entity, &mut DirectionalLight), With<Beam>>) {
    if !quality.is_changed() {
        return;
    }
    beam.1.shadow_maps_enabled = quality.shadows().is_some();
    if let Some((size, far)) = quality.shadows() {
        map.size = size;
        let config = CascadeShadowConfigBuilder { num_cascades: if size > 1024 { 4 } else { 2 }, first_cascade_far_bound: 9.0, maximum_distance: far, ..default() };
        commands.entity(beam.0).insert(config.build());
    }
}

fn update(
    session: Res<Session>,
    quality: Res<Quality>,
    (air, film): (Res<Gloom>, Res<crate::finale::Film>),
    mut dome: Single<(&Dome, &mut Transform, &mut Visibility), Without<Beam>>,
    mut beam: Single<(&mut DirectionalLight, &mut Transform), With<Beam>>,
    mut eye: Single<(&GlobalTransform, &mut DistanceFog, Option<&mut VolumetricFog>), With<Eye>>,
    mut haze: Single<(&mut Transform, &mut FogVolume), (With<Haze>, Without<Beam>, Without<Dome>)>,
    mut mats: ResMut<Assets<SkyMaterial>>,
    mut ambient: ResMut<GlobalAmbientLight>,
    mut heaven: ResMut<Heaven>,
) {
    let h = hour(film.clock.unwrap_or(session.now().clock));
    // Общая светлота: и солнце над горизонтом, и заря.
    let light = (h.day * 0.85 + h.dusk * 0.15).clamp(0.0, 1.0);
    let night = mix(Vec3::new(0.004, 0.006, 0.013), Vec3::new(0.007, 0.010, 0.022), h.night);
    let zenith = mix(night, mix(Vec3::new(0.10, 0.12, 0.24), Vec3::new(0.13, 0.25, 0.47), h.day), light);
    let night_edge = mix(Vec3::new(0.008, 0.010, 0.016), Vec3::new(0.018, 0.024, 0.040), h.night);
    let edge = mix(night_edge, mix(Vec3::new(0.62, 0.34, 0.22), Vec3::new(0.55, 0.61, 0.66), h.day * (1.0 - h.dusk * 0.6)), light.max(h.dusk * 0.7));
    let glow = mix(Vec3::new(1.0, 0.42, 0.14), Vec3::new(1.0, 0.92, 0.76), h.day * (1.0 - h.dusk));

    // Тучи серые и закрывают солнце, в тумане небо не отличить от дали.
    let gray = |v: Vec3| Vec3::splat(v.dot(Vec3::new(0.25, 0.6, 0.15))) * Vec3::new(0.95, 1.0, 1.07);
    let edge = mix(edge, gray(edge) * 0.62, air.cloud * 0.9);
    let edge = mix(edge, gray(edge) * 0.92, air.fog) + Vec3::new(0.5, 0.56, 0.7) * air.flash * 0.36;
    let zenith = mix(mix(zenith, edge * 0.8, air.cloud * 0.85), edge, air.fog);
    let hidden = air.cloud.max(air.fog);
    let sunlit = 1.0 - 0.9 * hidden;

    let (dome, at, seen) = &mut *dome;
    at.translation = eye.0.translation();
    **seen = Visibility::Visible;
    heaven.sky = SkyParams { zenith: zenith.extend(if quality.rich() { 5.0 } else { 3.0 }), horizon: edge.extend(1.0), sun: h.sun.extend(h.day.max(h.dusk * 0.8) * (1.0 - hidden)), moon: h.moon.extend(h.night * (1.0 - hidden)), glow: glow.extend((1.0 - light * 1.4).max(0.0) * (1.0 - hidden)), air: Vec4::new(air.cloud, air.fog, 0.0, 0.0) };
    // Каждая правка материала заново готовит его для видеокарты, а небо за кадр почти не меняется.
    if mats.get(&dome.0).is_some_and(|m| m.last == quality.rich() || !m.p.near(&heaven.sky))
        && let Some(mut m) = mats.get_mut(&dome.0) {
            m.last = !quality.rich();
            m.p = heaven.sky;
        }

    let (beam, dir) = &mut *beam;
    let (to, lux, color) = if h.day > 0.0 { (h.sun, 15_500.0 * h.day, mix(glow, Vec3::ONE, 0.12)) } else { (h.moon, 120.0 * h.night, Vec3::new(0.62, 0.74, 1.0)) };
    let (to, lux, color) = (to, lux * sunlit, mix(color, Vec3::new(0.86, 0.93, 1.0), if h.day > 0.0 { hidden } else { 0.0 }));
    // Молния на миг светит со своей стороны, если она ярче того, что есть.
    let bolt = 6_500.0 * air.flash;
    let (to, lux, color) = if bolt > lux.max(300.0) { (air.from, bolt, Vec3::new(0.78, 0.86, 1.0)) } else { (to, lux, color) };
    dir.look_to(-to, Vec3::Y);
    beam.illuminance = lux;
    beam.color = Color::linear_rgb(color.x, color.y, color.z);

    let sky = mix(zenith, edge, 0.55);
    let bright = sky.max_element().max(1e-4);
    // Свет от стен и земли теплее неба.
    let sky = mix(sky, Vec3::splat(bright), 0.4);
    ambient.color = Color::linear_rgb(sky.x / bright, sky.y / bright, sky.z / bright);
    // Ночью глаз привыкает: силуэты видно и без фонарика.
    ambient.brightness = 30.0 + 1750.0 * light * (1.0 - 0.2 * hidden) + 650.0 * air.flash;

    // Доля рассеянного света та же, что в шейдерах блоков и воды.
    heaven.light = (Vec3::new(color.x, color.y, color.z) * lux * to.y.max(0.0) / PI + Vec3::new(sky.x, sky.y, sky.z) / bright * ambient.brightness * 0.46) * Exposure::default().exposure();

    let reach = film.reach.unwrap_or((quality.reach() * S) as f32);
    // Пыль в воздухе: гуще на заре, ночью её освещает только луна.
    haze.0.translation = eye.0.translation().with_y(33.0);
    // Пыли мало, а светит она сильно: густая гасила бы даль и всё небо на заре.
    haze.1.density_factor = (0.008 + 0.02 * h.dusk) * (1.0 - hidden) * THIN;
    haze.1.light_tint = Color::WHITE;
    haze.1.light_intensity = 0.5 / THIN;
    if let Some(v) = &mut eye.2 {
        v.ambient_intensity = 0.0;
    }
    let fog = &mut eye.1;
    // У солнца дымка светлее и теплее.
    fog.directional_light_color = Color::linear_rgba(glow.x, glow.y, glow.z, 0.35 * h.day.max(h.dusk * 0.8) * (1.0 - hidden));
    fog.directional_light_exponent = 14.0;
    fog.color = Color::linear_rgb(edge.x, edge.y, edge.z);
    let (start, end) = (reach * (0.10 + 0.14 * light), reach * (0.62 + 0.36 * light));
    // С высоты утренняя дымка начинается сразу, иначе город внизу выглядит макетом.
    let start = if film.reach.is_some() { reach * 0.03 } else { start };
    // Дождь съедает даль, туман оставляет ближний двор: примерно столько же видят и тела.
    let (start, end) = (start * (1.0 - 0.8 * air.rain), end + (end.min(110.0) - end) * air.rain);
    fog.falloff = FogFalloff::Linear { start: start * (1.0 - air.fog), end: end + (end.min(34.0) - end) * air.fog.powf(0.5) };
}

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "shaders/sky.wesl");
    app.init_resource::<Heaven>().add_plugins(MaterialPlugin::<SkyMaterial>::default()).add_systems(Startup, setup).add_systems(Update, shadows).add_systems(Update, update.in_set(Painted).after(crate::player::camera).run_if(in_state(Phase::Play)));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Днём светит солнце сверху, глубокой ночью луна, и вместе они не горят.
    #[test]
    fn one_light_at_a_time() {
        for k in 0..240 {
            let h = hour(k as f32 / 10.0);
            assert!(h.day == 0.0 || h.night == 0.0 || h.day < 0.7);
            assert!(h.day == 0.0 || h.sun.y > 0.0);
            assert!(h.night == 0.0 || h.moon.y > 0.0);
        }
        assert!(hour(13.0).day == 1.0 && hour(13.0).sun.y > 0.7);
        assert!(hour(1.0).day == 0.0 && hour(1.0).night > 0.5);
    }
}
