//! Пыль, дым выхлопа и сор, которые тают в воздухе. Клуб — мягкое пятно лицом к глазам.
//! В отличие от `effects`, здесь у клуба есть цвет, прозрачность и ветер от винта.
use crate::{Phase, drown, player::Eye, sky::Heaven};
use bevy::{
    asset::{RenderAssetUsages, embedded_asset},
    light::NotShadowCaster,
    mesh::{MeshTag, MeshVertexBufferLayoutRef},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{AsBindGroup, Extent3d, RenderPipelineDescriptor, SpecializedMeshPipelineError, TextureDimension, TextureFormat},
    shader::ShaderRef,
};
use std::f32::consts::PI;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shade {
    /// Сухая пыль с бетона и земли.
    Dust,
    /// Ржавая труха.
    Rust,
    /// Сизый дым горелого масла.
    Oil,
    Soot,
}
impl Shade {
    /// Какую долю света отдаёт.
    fn tint(self) -> Vec3 {
        [Vec3::new(0.36, 0.31, 0.24), Vec3::new(0.22, 0.10, 0.045), Vec3::new(0.30, 0.32, 0.36), Vec3::new(0.05, 0.05, 0.052)][self as usize]
    }
}
/// Непрозрачность самого густого клуба.
const DENSE: f32 = 0.75;
/// Столько есть и у редкого клуба: слоёв много, и вместе они видны.
const LEAST: f32 = 0.15;
/// Самая большая яркость в метке, то же число в `shaders/smoke.wesl`.
const PEAK: f32 = 4.0;
/// Лампа светит на клуб сбоку: столько от неё остаётся.
const SLANT: f32 = 0.8;

/// Пятно лицом к глазам, цвет и прозрачность ему даёт метка: материал один на все клубы и никогда не меняется.
#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub struct SmokeMaterial {
    #[texture(0)]
    #[sampler(1)]
    pub blot: Handle<Image>,
}
impl Material for SmokeMaterial {
    fn vertex_shader() -> ShaderRef {
        "embedded://night_siege/shaders/smoke.wesl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "embedded://night_siege/shaders/smoke.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
    fn specialize(_: &MaterialPipeline, d: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, _: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        d.primitive.cull_mode = None;
        Ok(())
    }
}
/// Цвет клуба в точке `at` сквозь туман и его непрозрачность. `beam` — сколько в этом цвете от солнца: в тени его не будет.
/// На цвета и прозрачность по семь бит, на долю солнца четыре.
pub fn tag(color: Vec3, beam: Vec3, solid: f32, at: Vec3, eye: Vec3, fog: &DistanceFog) -> MeshTag {
    let clear = drown::clear(eye, at, fog);
    let c = fog.color.to_linear().to_vec3().lerp(color, clear);
    let share = beam.element_sum() * clear / c.element_sum().max(1e-6);
    let c = (c / PEAK).clamp(Vec3::ZERO, Vec3::ONE).map(f32::sqrt);
    let bits = |v: f32, n: u32| (v.clamp(0.0, 1.0) * ((1 << n) - 1) as f32).round() as u32;
    MeshTag::new(bits(c.x, 7) | bits(c.y, 7) << 7 | bits(c.z, 7) << 14 | bits(solid, 7) << 21 | bits(share, 4) << 28)
}
/// Больше клубов сразу не держим.
const CROWD: usize = 260;

#[derive(Component, Clone, Copy, Debug)]
pub struct Puff {
    pub at: Vec3,
    pub v: Vec3,
    /// Как быстро гаснет скорость, 1/с.
    pub drag: f32,
    /// Всплывает, м/с².
    pub lift: f32,
    pub size: f32,
    /// На сколько метров вырастет за жизнь.
    pub grow: f32,
    pub life: f32,
    pub shade: Shade,
    /// Непрозрачность в самом начале, 0..1.
    pub thin: f32,
}
#[derive(Component)]
struct Age(f32, f32);

/// Очередь новых клубов: любая система кладёт, рисует одна.
#[derive(Resource, Default)]
pub struct Puffs(Vec<Puff>);
impl Puffs {
    pub fn add(&mut self, p: Puff) {
        if self.0.len() < CROWD {
            self.0.push(p);
        }
    }
}

#[derive(Resource)]
struct Kit {
    mesh: Handle<Mesh>,
    look: Handle<SmokeMaterial>,
}

/// Рваное пятно: два размера комков, края сходят на нет.
fn blot() -> Image {
    const N: u32 = 64;
    let data = (0..N * N)
        .flat_map(|i| {
            let p = Vec2::new((i % N) as f32 + 0.5, (i / N) as f32 + 0.5) / N as f32 * 2.0 - 1.0;
            let q = Vec3::new(p.x * 2.2, p.y * 2.2, 3.0);
            let lump = crate::sculpt::noise(q) * 0.24 + crate::sculpt::noise(q * 2.6) * 0.13;
            let a = (1.0 - p.length() * 1.05 + lump * (1.0 - p.length()).max(0.0) * 2.0).clamp(0.0, 1.0);
            let shade = (228.0 + lump * 70.0).clamp(0.0, 255.0) as u8;
            [shade, shade, shade, (a * a * (3.0 - 2.0 * a) * 255.0) as u8]
        })
        .collect();
    Image::new(Extent3d { width: N, height: N, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD)
}

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<SmokeMaterial>>, mut images: ResMut<Assets<Image>>) {
    commands.insert_resource(Kit { mesh: meshes.add(Rectangle::new(1.0, 1.0)), look: mats.add(SmokeMaterial { blot: images.add(blot()) }) });
}

/// Свет фонарей, прожекторов и вспышек в точке, в тех же единицах, что `Heaven::light`.
fn lamps(at: Vec3, spots: &[(Vec3, Vec3, f32, f32, f32, Vec3)]) -> Vec3 {
    spots
        .iter()
        .map(|(from, way, range, inner, outer, power)| {
            let to = at - from;
            let d = to.length().max(0.3);
            let edge = ((way.dot(to / d) - outer) / (inner - outer).max(1e-4)).clamp(0.0, 1.0);
            *power * (edge * edge * (1.0 - (d / range).powi(4)).max(0.0).powi(2) / (d * d))
        })
        .sum()
}

fn blow(
    mut commands: Commands,
    (time, kit, heaven, mut new): (Res<Time>, Res<Kit>, Res<Heaven>, ResMut<Puffs>),
    eye: Single<(&Transform, &DistanceFog), (With<Eye>, Without<Age>)>,
    mut all: Query<(Entity, &mut Puff, &mut Age, &mut Transform, &mut MeshTag)>,
    beam: Single<&GlobalTransform, With<DirectionalLight>>,
    (spots, points): (Query<(&SpotLight, &GlobalTransform, &InheritedVisibility)>, Query<(&PointLight, &GlobalTransform, &InheritedVisibility)>),
) {
    if all.is_empty() && new.0.is_empty() {
        return;
    }
    let (eye, fog) = *eye;
    let dt = time.delta_secs();
    let sun = beam.back().as_vec3();
    let calm = (heaven.light - heaven.beam * sun.y.max(0.0)).max(Vec3::ZERO);
    // Сила света лампы, делённая на пи и умноженная на экспозицию: остаётся цвет клуба и расстояние.
    let power = |c: Color, lumens: f32| c.to_linear().to_vec3() * lumens / (4.0 * PI) / PI * bevy::camera::Exposure::default().exposure() * SLANT;
    let lit: Vec<_> = spots
        .iter()
        .filter(|s| s.2.get() && s.0.intensity > 0.0)
        .map(|(l, t, _)| (t.translation(), t.forward().as_vec3(), l.range, l.inner_angle.cos(), l.outer_angle.cos(), power(l.color, l.intensity)))
        .chain(points.iter().filter(|p| p.2.get() && p.0.intensity > 0.0).map(|(l, t, _)| (t.translation(), Vec3::Y, l.range, -2.0, -3.0, power(l.color, l.intensity))))
        .collect();
    let mut n = 0;
    for (e, mut p, mut age, mut t, mut look) in &mut all {
        n += 1;
        age.0 += dt;
        let part = age.0 / p.life;
        if part >= 1.0 {
            commands.entity(e).despawn();
            continue;
        }
        let keep = (-p.drag * dt).exp();
        p.v = p.v * keep + Vec3::Y * p.lift * dt;
        let v = p.v;
        p.at += v * dt;
        // Рождается не сразу полным, тает дольше, чем растёт.
        let solid = (p.thin * (1.0 - part).powf(1.4)).max(LEAST) * (part * 9.0).min((1.0 - part) * 8.0).min(1.0);
        let turn = eye.rotation * Quat::from_rotation_z(age.1 + age.0 * 0.25);
        // Клуб чуть повёрнут вверх, поэтому не темнеет, когда солнце за ним.
        let beam = p.shade.tint() * heaven.beam * (turn * Vec3::new(0.0, 0.6, 0.8)).dot(sun).max(0.0);
        *look = tag(p.shade.tint() * (calm + lamps(p.at, &lit)) + beam, beam, solid * DENSE, p.at, eye.translation, fog);
        *t = Transform::from_translation(p.at).with_rotation(turn).with_scale(Vec3::splat(p.size + p.grow * part.sqrt()));
    }
    for p in new.0.drain(..) {
        n += 1;
        if n > CROWD {
            continue;
        }
        let spin = (p.at.x * 12.9 + p.at.z * 78.2 + p.at.y * 37.7 + n as f32 * 2.4) % std::f32::consts::TAU;
        commands.spawn((p, Age(0.0, spin), Mesh3d(kit.mesh.clone()), MeshMaterial3d(kit.look.clone()), MeshTag::new(0), Queued(p.at), Transform::from_translation(p.at).with_scale(Vec3::splat(p.size)), NotShadowCaster));
    }
}

/// Где клуб стоял, когда его последний раз ставили в очередь прозрачного. Bevy запоминает место в очереди и само его не меняет,
/// и без этого стекло кабины рисовалось бы поверх дыма, который давно его закрыл.
#[derive(Component, Default)]
pub struct Queued(Vec3);
/// Через сколько метров пути место в очереди пора обновить.
const NUDGE: f32 = 0.4;
fn queue(mut all: Query<(&Transform, &mut Queued, &mut Mesh3d), Changed<Transform>>) {
    for (t, mut q, mut m) in &mut all {
        if t.translation.distance_squared(q.0) > NUDGE * NUDGE {
            q.0 = t.translation;
            m.set_changed();
        }
    }
}

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "shaders/smoke.wesl");
    app.add_plugins(MaterialPlugin::<SmokeMaterial>::default()).init_resource::<Puffs>().add_systems(Startup, setup).add_systems(Update, (blow.after(crate::weather::Painted), queue.after(crate::finale::Directed)).chain().run_if(in_state(Phase::Play))).add_systems(OnExit(Phase::Play), |mut c: Commands, all: Query<Entity, With<Puff>>| all.iter().for_each(|e| c.entity(e).despawn()));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Цвет, прозрачность и доля солнца переживают метку, а в тумане клуб становится цвета тумана.
    #[test]
    fn tag_keeps_the_look() {
        let open = |t: MeshTag| {
            let part = |k: u32, n: u32| ((t.value >> k) & ((1 << n) - 1)) as f32 / ((1 << n) - 1) as f32;
            ([0, 7, 14].map(|k| part(k, 7).powi(2) * PEAK), part(21, 7), part(28, 4))
        };
        let near = |a: f32, b: f32| (a - b).abs() < 0.02 + b * 0.05;
        let mut fog = DistanceFog { color: Color::linear_rgb(0.5, 0.5, 0.5), falloff: FogFalloff::Linear { start: 20.0, end: 60.0 }, ..default() };
        let c = Vec3::new(0.3, 0.8, 1.6);
        let ([r, g, b], solid, share) = open(tag(c, c * 0.5, 0.4, Vec3::X * 5.0, Vec3::ZERO, &fog));
        assert!(near(r, 0.3) && near(g, 0.8) && near(b, 1.6) && near(solid, 0.4) && near(share, 0.5), "{r} {g} {b} {solid} {share}");
        let ([r, ..], _, share) = open(tag(c, c, 0.4, Vec3::X * 80.0, Vec3::ZERO, &fog));
        assert!(near(r, 0.5) && share == 0.0);
        // Туман «Ультра» лежит в других полях.
        fog.falloff = FogFalloff::Atmospheric { extinction: Vec3::new(0.0044, 0.056, 21.0), inscattering: Vec3::ZERO };
        fog.directional_light_exponent = 0.0;
        let ([_, g, _], ..) = open(tag(c, c, 0.4, Vec3::new(150.0, 10.0, 0.0), Vec3::new(0.0, 10.7, 0.0), &fog));
        assert!(near(g, 0.5), "{g}");
        assert!(include_str!("shaders/smoke.wesl").contains(&format!("const PEAK: f32 = {PEAK:.1};")));
    }
}
