//! Небо, солнце, луна и туман по часам партии.
use crate::{Phase, mist::{DRIFT, FADE, Fabric, Vane, Weave, shelter, walls}, player::Eye, quality::{HALO, Quality}, session::Session, weather::{Gloom, Painted}};
use bevy::{
    asset::embedded_asset,
    camera::Exposure,
    light::{CascadeShadowConfigBuilder, DirectionalLightShadowMap, FogVolume, NotShadowCaster, NotShadowReceiver, VolumetricFog, VolumetricLight},
    mesh::MeshVertexBufferLayoutRef,
    pbr::{MaterialPipeline, MaterialPipelineKey},
    post_process::bloom::Bloom,
    prelude::*,
    render::{render_resource::{AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError}, view::ColorGrading},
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

/// На сколько ступеней экспозиции глаз открывается в комнате днём: вместе с `indoors` из `shaders/trace.wesl`.
const ROOM: f32 = 2.3;

/// Небо этого кадра для тех, кто его отражает.
#[derive(Resource, Default)]
pub struct Heaven {
    pub sky: SkyParams,
    /// Свет на ровной земле под открытым небом, в тех же единицах, что цвета неба.
    pub light: Vec3,
    /// Свет солнца или луны на грани, повёрнутой прямо к ним, в тех же единицах.
    pub beam: Vec3,
    /// Набор «Ультра»: сколько пыли в воздухе, насколько видны лучи и откуда светит солнце или луна.
    pub dust: f32,
    /// Насколько глаз привык к комнате, в ступенях экспозиции: в самой комнате при полном дне это `ROOM`.
    pub eye: f32,
    pub beams: f32,
    pub toward: Vec3,
    /// Облака и молния для тех, кто отражает небо. Карта облаков — в `mist::Fabric`.
    pub vault: Vault,
}

/// То же, что `Vault` в `shaders/sky.wesl`.
#[derive(Clone, Copy, Default, Debug, PartialEq, ShaderType)]
pub struct Vault {
    band: Vec4,
    wind: Vec4,
    air: Vec4,
    more: Vec4,
    bolt: Vec4,
    sheet: Vec4,
    beam: Vec4,
    phase: Vec4,
}
impl Vault {
    /// То, что нужно теням облаков и отражениям в лужах: слои карты, ветер, сила туч, молния, зарница, свет. Без карты всё нули.
    pub fn drift(&self) -> [Vec4; 6] {
        [self.band, self.wind, self.more, self.bolt, self.sheet, self.beam]
    }
    pub fn near(&self, b: &Vault) -> bool {
        let all = |s: &Vault| [s.air, s.more, s.bolt, s.sheet, s.beam, s.phase];
        self.band == b.band && self.wind == b.wind && all(self).into_iter().zip(all(b)).all(|(a, b)| (a - b).abs().cmple(Vec4::splat(0.0008) + b.abs() * 0.004).all())
    }
}

/// Небо набора «Ультра»: облака с карты, фаза луны, Млечный Путь.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
#[repr(transparent)]
struct Grand(bool);

#[derive(Asset, AsBindGroup, TypePath, Clone)]
#[bind_group_data(Grand)]
struct SkyMaterial {
    #[uniform(0)]
    p: SkyParams,
    #[uniform(1)]
    v: Vault,
    #[texture(2, dimension = "2d_array")]
    #[sampler(3)]
    clouds: Option<Handle<Image>>,
    #[texture(4, dimension = "3d")]
    #[sampler(5)]
    puffs: Option<Handle<Image>>,
    /// Рисовать после домов: закрытое ими небо не считается.
    last: bool,
}
impl From<&SkyMaterial> for Grand {
    fn from(m: &SkyMaterial) -> Self {
        Grand(m.clouds.is_some())
    }
}
impl Material for SkyMaterial {
    fn specialize(_: &MaterialPipeline, d: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, key: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        if let (Grand(true), Some(f)) = (key.bind_group_data, &mut d.fragment) {
            f.shader_defs.push("GRAND".into());
        }
        Ok(())
    }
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
    /// Где солнце на своём пути: 0 — восход, 1 — закат.
    turn: f32,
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
    Hour { turn: t, sun: arc(t), moon: arc(m.clamp(0.0, 1.0)), day, night, dusk: low }
}

/// Цвет и сила солнца на этой высоте, 1 — в полдень. Чем ниже солнце, тем толще воздух на пути луча:
/// синий свет рассеивается раньше красного. y — синус высоты.
fn sunbeam(y: f32) -> (Vec3, f32) {
    let through = |y: f32| {
        let deg = y.clamp(0.0, 1.0).asin().to_degrees();
        // Масса воздуха по Кастену и Янгу, ослабление — молекулы, озон и лёгкая дымка.
        let air = 1.0 / (y.max(0.0) + 0.50572 * (deg + 6.07995).powf(-1.6364));
        (Vec3::new(0.127, 0.217, 0.364) * -air).exp()
    };
    let c = through(y) / through(0.906);
    let power = c.dot(Vec3::new(0.2126, 0.7152, 0.0722));
    // Глаз и на закате подстраивается под свет, поэтому яркость падает мягче, чем у прибора.
    (c / c.max_element(), power.powf(0.7) * (y / 0.04).clamp(0.0, 1.0))
}

fn mix(a: Vec3, b: Vec3, t: f32) -> Vec3 {
    a.lerp(b, t.clamp(0.0, 1.0))
}

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<SkyMaterial>>) {
    let look = mats.add(SkyMaterial { p: default(), v: default(), clouds: None, puffs: None, last: false });
    commands.spawn((
        Dome(look.clone()),
        Mesh3d(meshes.add(Sphere::new(crate::horizon::FAR).mesh().ico(3).expect("сфера неба"))),
        MeshMaterial3d(look),
        // Наизнанку: видно изнутри.
        Transform::from_scale(Vec3::new(-1.0, 1.0, 1.0)),
        NotShadowCaster,
        NotShadowReceiver,
        Visibility::Hidden,
    ));
    commands.spawn((
        Beam,
        crate::bodies::lit(),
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
    if let Some((size, far, steps)) = quality.shadows() {
        map.size = size;
        // Ступени перекрываются наполовину: граница едет вместе с игроком, и мелкие тени на ней тают постепенно, а не пропадают рывком.
        let config = CascadeShadowConfigBuilder { num_cascades: steps, first_cascade_far_bound: if size > 2048 { 14.0 } else { 9.0 }, overlap_proportion: 0.5, maximum_distance: far, ..default() };
        commands.entity(beam.0).insert(config.build());
    }
}

fn update(
    session: Res<Session>,
    quality: Res<Quality>,
    (air, film, vane, fabric, time): (Res<Gloom>, Res<crate::finale::Film>, Res<Vane>, Res<Fabric>, Res<Time>),
    mut dome: Single<(&Dome, &mut Transform, &mut Visibility), Without<Beam>>,
    mut beam: Single<(&mut DirectionalLight, &mut Transform), With<Beam>>,
    mut eye: Single<(&GlobalTransform, &mut DistanceFog, Option<&mut VolumetricFog>), With<Eye>>,
    mut haze: Single<(&mut Transform, &mut FogVolume), (With<Haze>, Without<Beam>, Without<Dome>)>,
    mut mats: ResMut<Assets<SkyMaterial>>,
    mut ambient: ResMut<GlobalAmbientLight>,
    mut heaven: ResMut<Heaven>,
    (mut roof, mut seen_at): (Local<f32>, Local<Vec3>),
) {
    let h = hour(film.clock.unwrap_or(session.now().clock));
    let grand = quality.grand();
    let me = eye.0.translation();
    // Общая светлота: и солнце над горизонтом, и заря.
    let light = (h.day * 0.85 + h.dusk * 0.15).clamp(0.0, 1.0);
    let night = mix(Vec3::new(0.004, 0.006, 0.013), Vec3::new(0.007, 0.010, 0.022), h.night);
    let zenith = mix(night, mix(Vec3::new(0.10, 0.12, 0.24), Vec3::new(0.13, 0.25, 0.47), h.day), light);
    let night_edge = mix(Vec3::new(0.008, 0.010, 0.016), Vec3::new(0.018, 0.024, 0.040), h.night);
    let edge = mix(night_edge, mix(Vec3::new(0.62, 0.34, 0.22), Vec3::new(0.55, 0.61, 0.66), h.day * (1.0 - h.dusk * 0.6)), light.max(h.dusk * 0.7));
    let glow = mix(Vec3::new(1.0, 0.42, 0.14), Vec3::new(1.0, 0.92, 0.76), h.day * (1.0 - h.dusk));
    // На «Ультра» небо синее, а рыжее на заре только у солнца: его прибавляет `dawn` в шейдере.
    let (zenith, edge) = if grand {
        let dim = light.max(h.dusk * 0.45);
        let clear = h.day * (1.0 - h.dusk * 0.8);
        (mix(night, mix(Vec3::new(0.070, 0.105, 0.26), Vec3::new(0.050, 0.170, 0.46), clear), dim), mix(night_edge, mix(Vec3::new(0.30, 0.25, 0.31), Vec3::new(0.48, 0.63, 0.80), clear), dim))
    } else {
        (zenith, edge)
    };

    // Тучи серые и закрывают солнце, в тумане небо не отличить от дали.
    let gray = |v: Vec3| Vec3::splat(v.dot(Vec3::new(0.25, 0.6, 0.15))) * Vec3::new(0.95, 1.0, 1.07);
    let edge = mix(edge, gray(edge) * 0.62, air.cloud * 0.9);
    let edge = mix(edge, gray(edge) * 0.92, air.fog) * if grand { 1.0 - 0.28 * air.rain } else { 1.0 } + Vec3::new(0.5, 0.56, 0.7) * air.flash * if grand { 0.17 } else { 0.36 };
    let zenith = mix(mix(zenith, edge * 0.8, air.cloud * 0.85), edge, if grand { air.fog * 0.5 } else { air.fog });
    // Туман лежит у земли: на «Ультра» с высокой крыши над ним видно чистое небо.
    let sunk = if grand { 1.0 - 0.85 * ((me.y - 20.0) / 14.0).clamp(0.0, 1.0) } else { 1.0 };
    let hidden = air.cloud.max(air.fog * sunk);
    // Сквозь тонкую пелену солнце ещё видно, сквозь толстую тучу теней нет.
    let sunlit = if grand { (-4.5 * hidden.powf(1.3)).exp() } else { 1.0 - 0.9 * hidden };

    let (dome, at, seen) = &mut *dome;
    at.translation = me;
    **seen = Visibility::Visible;
    heaven.sky = SkyParams { zenith: zenith.extend(if quality.rich() { 5.0 } else { 3.0 }), horizon: edge.extend(if grand { 2.0 } else { 1.0 }), sun: h.sun.extend(h.day.max(h.dusk * 0.8) * (1.0 - hidden)), moon: h.moon.extend(h.night * (1.0 - hidden)), glow: glow.extend((1.0 - light * 1.4).max(0.0) * (1.0 - hidden)), air: Vec4::new(air.cloud, air.fog, 0.0, 0.0) };
    // Каждая правка материала заново готовит его для видеокарты, а небо за кадр почти не меняется.
    let reach = film.reach.unwrap_or(quality.sight());
    let start = if !grand { 0.0 } else { shelter(session.world(), me) };
    // Навес над крыльцом — ещё не комната. Ночью глаз привык и без того.
    let room = if quality.trace() < 2 || film.on { 0.0 } else { ROOM * walls(session.world(), me) * ((light - 0.06) / 0.5).clamp(0.0, 1.0) };
    // К свету привыкают быстрее, чем к полутьме. После рывка (вход, загрузка, снимок) привыкать не к чему.
    let pace = if room > heaven.eye { 1.8 } else { 3.5 };
    heaven.eye = if seen_at.distance(me) > 6.0 || time.delta_secs() == 0.0 { room } else { heaven.eye + (room - heaven.eye) * (1.0 - (-pace * time.delta_secs()).exp()) };
    *seen_at = me;
    // Из двери на улицу туман подступает за долю секунды.
    *roof += (start - *roof) * (1.0 - (-6.0 * time.delta_secs()).exp());
    if time.delta_secs() == 0.0 || film.on {
        *roof = start;
    }
    let weave = Weave::new(session.now().clock, light, &air, *roof);
    // Новолуние раз в 29 с половиной дней, партия начинается за несколько дней до полнолуния.
    let age = ((session.now().day as f32 + session.now().clock / 24.0) / 29.53 + 0.38).fract() * 2.0 * PI;
    let phase = Vec3::new(age.sin(), 0.12, -age.cos()).normalize();
    let vault = if grand {
        let (a, b) = (vane.order[0], vane.order[1]);
        let sunny = mix(Vec3::new(1.0, 0.40, 0.16), Vec3::new(1.0, 0.95, 0.86), h.day * (1.0 - h.dusk)) * h.day.max(h.dusk * 0.75) * 1.35;
        let beam = if h.day > 0.0 || h.dusk > 0.05 { sunny } else { Vec3::new(0.62, 0.74, 1.0) * 0.030 * h.night } * (1.0 - 0.75 * air.cloud);
        Vault {
            band: Vec4::new(a as f32, b as f32, vane.began, FADE),
            wind: Vec4::new(vane.taken[a as usize], vane.taken[b as usize], DRIFT.x, DRIFT.y),
            air: weave.vec(),
            more: Vec4::new(reach, air.cloud, if vane.ready() { vane.since } else { f32::MAX }, 0.0),
            bolt: air.from.extend(air.flash),
            sheet: air.sheet,
            beam: beam.extend(0.99982),
            phase: phase.extend((1.0 - 0.6 * h.night * phase.z.max(0.0)) * (1.0 - light)),
        }
    } else {
        Vault::default()
    };
    heaven.vault = vault;
    // Шейдер с облаками собирается сразу, под занавесом: пока его нет, купола в кадре не было бы вовсе.
    // Карта облаков создаётся заново, а материал держит прежнюю: `more.z` меняется, когда она готова, и он берёт новую.
    let look = grand.then(|| fabric.clouds.clone());
    if mats.get(&dome.0).is_some_and(|m| m.last == quality.rich() || m.clouds != look || !m.p.near(&heaven.sky) || !m.v.near(&vault))
        && let Some(mut m) = mats.get_mut(&dome.0) {
            m.last = !quality.rich();
            m.puffs = look.is_some().then(|| fabric.noise.clone());
            (m.p, m.v, m.clouds) = (heaven.sky, vault, look);
        }

    let (beam, dir) = &mut *beam;
    let ray = sunbeam(h.sun.y);
    let (to, lux, color) = if h.day > 0.0 { (h.sun, if grand { 14_500.0 * ray.1 } else { 15_500.0 * h.day }, if grand { mix(ray.0, Vec3::ONE, 0.06) } else { mix(glow, Vec3::ONE, 0.12) }) } else { (h.moon, if grand { 190.0 } else { 120.0 } * h.night, Vec3::new(0.62, 0.74, 1.0)) };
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
    // Небо светит тем сильнее, чем выше солнце. Тонкие облака добавляют рассеянного света, толстые его отнимают.
    let veil = if grand { (0.50 + 0.53 * (h.sun.y.max(0.0) / 0.906).sqrt()) * (1.0 + 1.1 * hidden * (1.0 - hidden) - 0.30 * hidden * hidden) } else { 1.0 - 0.2 * hidden };
    // Ночью глаз привыкает: силуэты видно и без фонарика.
    ambient.brightness = if grand { 50.0 } else { 30.0 } + 1750.0 * light * veil + 650.0 * air.flash;

    // Доля рассеянного света та же, что в шейдерах блоков и воды.
    heaven.beam = Vec3::new(color.x, color.y, color.z) * lux / PI * Exposure::default().exposure();
    heaven.light = (Vec3::new(color.x, color.y, color.z) * lux * to.y.max(0.0) / PI + Vec3::new(sky.x, sky.y, sky.z) / bright * ambient.brightness * 0.46) * Exposure::default().exposure();

    // Пыль в воздухе: гуще на заре, ночью её освещает только луна.
    haze.0.translation = eye.0.translation().with_y(33.0);
    // Пыли мало, а светит она сильно: густая гасила бы даль и всё небо на заре.
    haze.1.density_factor = (0.008 + 0.02 * h.dusk) * (1.0 - hidden) * THIN * if film.on { film.haze } else { 1.0 };
    haze.1.light_tint = Color::WHITE;
    haze.1.light_intensity = 0.5 / THIN;
    if let Some(v) = &mut eye.2 {
        v.ambient_intensity = 0.0;
    }
    let fog = &mut eye.1;
    heaven.toward = if h.day > 0.0 || h.dusk > 0.05 { h.sun.with_y(h.sun.y.max(-0.06)).normalize() } else { h.moon };
    heaven.dust = 0.00035 + 0.0014 * h.dusk * (1.0 - hidden) + 0.0010 * air.rain;
    heaven.beams = 1.0;
    if grand {
        let strong = h.day.max(h.dusk * 0.8) * (1.0 - hidden);
        weave.fog(fog, edge, zenith, glow * strong, reach, h.turn);
        return;
    }
    // У солнца дымка светлее и теплее.
    fog.directional_light_color = Color::linear_rgba(glow.x, glow.y, glow.z, 0.35 * h.day.max(h.dusk * 0.8) * (1.0 - hidden));
    fog.directional_light_exponent = 14.0;
    fog.color = Color::linear_rgb(edge.x, edge.y, edge.z);
    let (start, end) = (reach * (0.10 + 0.14 * light), reach * (0.62 + 0.36 * light));
    // Когда видно до холмов, даль всё равно светлеет с расстоянием, иначе лес на горизонте зелёный, как соседний двор.
    let (start, end) = if reach > 1000.0 && film.reach.is_none() { (start.min(90.0 + 90.0 * light), end.min(1100.0 + 1500.0 * light)) } else { (start, end) };
    // С высоты утренняя дымка начинается сразу, иначе город внизу выглядит макетом.
    let start = if film.reach.is_some() { reach * 0.03 } else { start };
    // Дождь съедает даль, туман оставляет ближний двор: примерно столько же видят и тела.
    let (start, end) = (start * (1.0 - 0.8 * air.rain), end + (end.min(110.0) - end) * air.rain);
    fog.falloff = FogFalloff::Linear { start: start * (1.0 - air.fog), end: end + (end.min(34.0) - end) * air.fog.powf(0.5) };
}

/// Привыкший к комнате глаз видит улицу в окне слепящей, и свет расходится от стекла сиянием.
fn adapt(q: Res<Quality>, film: Res<crate::finale::Film>, heaven: Res<Heaven>, mut eye: Single<(&mut ColorGrading, Option<&mut Bloom>), With<Eye>>) {
    if film.on || q.trace() < 2 {
        return;
    }
    let want = q.lift() + heaven.eye;
    if (eye.0.global.exposure - want).abs() > 0.0005 {
        eye.0.global.exposure = want;
    }
    // При рассеянном свете краски спокойнее, чем на солнце.
    let color = 1.12 - 0.17 * heaven.eye / ROOM;
    if (eye.0.global.post_saturation - color).abs() > 0.0005 {
        eye.0.global.post_saturation = color;
    }
    let shine = HALO + 0.09 * heaven.eye / ROOM;
    if let Some(b) = &mut eye.1 && (b.intensity - shine).abs() > 0.0005 {
        b.intensity = shine;
    }
}

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "shaders/sky.wesl");
    app.init_resource::<Heaven>().add_plugins(MaterialPlugin::<SkyMaterial>::default()).add_systems(Startup, setup).add_systems(Update, shadows).add_systems(Update, (update, adapt).chain().in_set(Painted).after(crate::player::camera).run_if(in_state(Phase::Play)));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Низкое солнце рыжее и слабее, в полдень оно белое и в полную силу.
    #[test]
    fn low_sun_is_red_and_weak() {
        let all = [0.03f32, 0.1, 0.3, 0.6, 0.906].map(sunbeam);
        for w in all.windows(2) {
            assert!(w[0].1 < w[1].1 && w[0].0.z < w[1].0.z && w[0].0.y < w[1].0.y);
        }
        assert!((all[4].1 - 1.0).abs() < 0.001 && all[4].0.min_element() > 0.99);
        assert_eq!(sunbeam(-0.1).1, 0.0);
    }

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
