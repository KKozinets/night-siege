//! Небо, солнце, луна и туман по часам партии.
use crate::{Phase, mesher::S, player::Eye, quality::Quality, session::Session};
use bevy::{
    asset::embedded_asset,
    light::{CascadeShadowConfigBuilder, NotShadowCaster, NotShadowReceiver},
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
    shader::ShaderRef,
};
use std::f32::consts::PI;

#[derive(Clone, Copy, Default, ShaderType)]
struct SkyParams {
    zenith: Vec4,
    horizon: Vec4,
    sun: Vec4,
    moon: Vec4,
    glow: Vec4,
}

#[derive(Asset, AsBindGroup, TypePath, Clone)]
struct SkyMaterial {
    #[uniform(0)]
    p: SkyParams,
}
impl Material for SkyMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://night_siege/shaders/sky.wesl".into()
    }
}

#[derive(Component)]
struct Dome(Handle<SkyMaterial>);
/// Единственный направленный свет: днём солнце, ночью луна. Меняются местами, когда оба погашены.
#[derive(Component)]
struct Beam;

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
    let look = mats.add(SkyMaterial { p: default() });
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
        CascadeShadowConfigBuilder { num_cascades: 4, first_cascade_far_bound: 12.0, maximum_distance: 180.0, ..default() }.build(),
    ));
}

fn update(
    session: Res<Session>,
    quality: Res<Quality>,
    mut dome: Single<(&Dome, &mut Transform, &mut Visibility), Without<Beam>>,
    mut beam: Single<(&mut DirectionalLight, &mut Transform), With<Beam>>,
    mut eye: Single<(&GlobalTransform, &mut DistanceFog), With<Eye>>,
    mut mats: ResMut<Assets<SkyMaterial>>,
    mut ambient: ResMut<GlobalAmbientLight>,
) {
    let h = hour(session.now().clock);
    // Общая светлота: и солнце над горизонтом, и заря.
    let light = (h.day * 0.85 + h.dusk * 0.15).clamp(0.0, 1.0);
    let night = mix(Vec3::new(0.004, 0.006, 0.013), Vec3::new(0.007, 0.010, 0.022), h.night);
    let zenith = mix(night, mix(Vec3::new(0.10, 0.12, 0.24), Vec3::new(0.12, 0.27, 0.58), h.day), light);
    let night_edge = mix(Vec3::new(0.008, 0.010, 0.016), Vec3::new(0.018, 0.024, 0.040), h.night);
    let edge = mix(night_edge, mix(Vec3::new(0.62, 0.34, 0.22), Vec3::new(0.62, 0.70, 0.78), h.day * (1.0 - h.dusk * 0.6)), light.max(h.dusk * 0.7));
    let glow = mix(Vec3::new(1.0, 0.42, 0.14), Vec3::new(1.0, 0.92, 0.76), h.day * (1.0 - h.dusk));

    let (dome, at, seen) = &mut *dome;
    at.translation = eye.0.translation();
    **seen = Visibility::Visible;
    if let Some(mut m) = mats.get_mut(&dome.0) {
        m.p = SkyParams { zenith: zenith.extend(1.0), horizon: edge.extend(1.0), sun: h.sun.extend(h.day.max(h.dusk * 0.8)), moon: h.moon.extend(h.night), glow: glow.extend((1.0 - light * 1.4).max(0.0)) };
    }

    let (beam, dir) = &mut *beam;
    let (to, lux, color) = if h.day > 0.0 { (h.sun, 11_000.0 * h.day, mix(glow, Vec3::ONE, 0.25)) } else { (h.moon, 95.0 * h.night, Vec3::new(0.62, 0.74, 1.0)) };
    dir.look_to(-to, Vec3::Y);
    beam.illuminance = lux;
    beam.color = Color::linear_rgb(color.x, color.y, color.z);

    let sky = mix(zenith, edge, 0.55);
    let bright = sky.max_element().max(1e-4);
    // Свет от стен и земли теплее неба.
    let sky = mix(sky, Vec3::splat(bright), 0.4);
    ambient.color = Color::linear_rgb(sky.x / bright, sky.y / bright, sky.z / bright);
    // Ночью глаз привыкает: силуэты видно и без фонарика.
    ambient.brightness = 30.0 + 2900.0 * light;

    let reach = (quality.reach() * S) as f32;
    let fog = &mut eye.1;
    fog.color = Color::linear_rgb(edge.x, edge.y, edge.z);
    fog.falloff = FogFalloff::Linear { start: reach * (0.12 + 0.2 * light), end: reach * (0.62 + 0.3 * light) };
}

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "shaders/sky.wesl");
    app.add_plugins(MaterialPlugin::<SkyMaterial>::default()).add_systems(Startup, setup).add_systems(Update, update.after(crate::player::camera).run_if(in_state(Phase::Play)));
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
