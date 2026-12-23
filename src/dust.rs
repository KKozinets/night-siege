//! Пыль, дым выхлопа и сор, которые тают в воздухе. Клуб — мягкое пятно лицом к глазам.
//! В отличие от `effects`, здесь у клуба есть цвет, прозрачность и ветер от винта.
use crate::{Phase, player::Eye};
use bevy::{
    asset::RenderAssetUsages,
    light::NotShadowCaster,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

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
const SHADES: usize = 4;
/// Ступеней прозрачности: материал у пятен общий, и тает пятно, переходя на следующий.
const STEPS: usize = 8;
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
    looks: Vec<Handle<StandardMaterial>>,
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

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>) {
    let blot = images.add(blot());
    let mut looks = vec![];
    for c in [[0.36, 0.31, 0.24], [0.22, 0.10, 0.045], [0.30, 0.32, 0.36], [0.05, 0.05, 0.052]] {
        for k in 0..STEPS {
            let a = (k + 1) as f32 / STEPS as f32;
            looks.push(mats.add(StandardMaterial { base_color: Color::linear_rgba(c[0], c[1], c[2], a * 0.75), base_color_texture: Some(blot.clone()), alpha_mode: AlphaMode::Blend, perceptual_roughness: 1.0, reflectance: 0.0, cull_mode: None, double_sided: true, ..default() }));
        }
    }
    // Нормаль вверх: клуб освещён небом, а не темнеет, когда солнце за спиной.
    let mut quad = Mesh::from(Rectangle::new(1.0, 1.0));
    quad.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.6, 0.8]; 4]);
    commands.insert_resource(Kit { mesh: meshes.add(quad), looks });
}

fn blow(mut commands: Commands, time: Res<Time>, kit: Res<Kit>, mut new: ResMut<Puffs>, eye: Single<&Transform, (With<Eye>, Without<Age>)>, mut all: Query<(Entity, &mut Puff, &mut Age, &mut Transform, &mut MeshMaterial3d<StandardMaterial>)>) {
    let dt = time.delta_secs();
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
        let solid = p.thin * (part * 9.0).min(1.0) * (1.0 - part).powf(1.4);
        let step = ((solid * STEPS as f32) as usize).min(STEPS - 1);
        let to = &kit.looks[p.shade as usize * STEPS + step];
        if look.0 != *to {
            look.0 = to.clone();
        }
        *t = Transform::from_translation(p.at).with_rotation(eye.rotation * Quat::from_rotation_z(age.1 + age.0 * 0.25)).with_scale(Vec3::splat(p.size + p.grow * part.sqrt()));
    }
    for p in new.0.drain(..) {
        n += 1;
        if n > CROWD {
            continue;
        }
        let spin = (p.at.x * 12.9 + p.at.z * 78.2 + p.at.y * 37.7 + n as f32 * 2.4) % std::f32::consts::TAU;
        commands.spawn((p, Age(0.0, spin), Mesh3d(kit.mesh.clone()), MeshMaterial3d(kit.looks[p.shade as usize * STEPS].clone()), Transform::from_translation(p.at).with_scale(Vec3::splat(p.size)), NotShadowCaster));
    }
}

pub fn plugin(app: &mut App) {
    const { assert!(Shade::Soot as usize + 1 == SHADES) };
    app.init_resource::<Puffs>().add_systems(Startup, setup).add_systems(Update, blow.run_if(in_state(Phase::Play))).add_systems(OnExit(Phase::Play), |mut c: Commands, all: Query<Entity, With<Puff>>| all.iter().for_each(|e| c.entity(e).despawn()));
}
