//! Гроза и ливень набора «Ультра»: ветвистая молния, зарницы за горизонтом и капли, которые ставит видеокарта.
//! Погоду и вспышку считает `weather`, здесь только то, чего нет на остальных наборах.
use crate::{Phase, effects::News, mist::{Fabric, LAMPS, Lamp, ROOFS, lamps}, player::Eye, quality::Quality, shot::Shots, weather::{Gloom, Painted, WIND}};
use bevy::{
    asset::{RenderAssetUsages, embedded_asset},
    camera::visibility::NoFrustumCulling,
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError},
    shader::ShaderRef,
};
use std::f32::consts::TAU;
use world::{Fx, Rng};

/// Летящих капель, всплесков и струек с карнизов: по два треугольника на каждую.
const COUNT: [u32; 3] = [26_000, 9_000, 3 * 60 * 60];
/// Высота туч, из которых бьёт молния.
const CEILING: f32 = 520.0;

/// То же, что `Shower` в `shaders/rain.wesl`.
#[derive(Clone, Copy, Default, ShaderType)]
struct Shower {
    color: Vec4,
    wind: Vec4,
    count: Vec4,
    lamps: [Lamp; LAMPS],
}
#[derive(Asset, AsBindGroup, TypePath, Clone)]
struct RainMaterial {
    #[uniform(0)]
    p: Shower,
    #[texture(1, sample_type = "float", filterable = false, visibility(vertex, fragment))]
    roofs: Handle<Image>,
}
impl Material for RainMaterial {
    fn vertex_shader() -> ShaderRef {
        "embedded://night_siege/shaders/rain.wesl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "embedded://night_siege/shaders/rain.wesl".into()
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
    fn specialize(_: &MaterialPipeline, d: &mut RenderPipelineDescriptor, layout: &MeshVertexBufferLayoutRef, _: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        d.primitive.cull_mode = None;
        d.vertex.buffers = vec![layout.0.get_layout(&[Mesh::ATTRIBUTE_POSITION.at_shader_location(0)])?];
        Ok(())
    }
}
#[derive(Component)]
struct Pour;

/// Молния, пока она видна.
#[derive(Component)]
struct Bolt(Handle<StandardMaterial>);

/// Одна ветка: её точки, толщина у начала и у конца, м.
struct Limb {
    line: Vec<Vec3>,
    wide: (f32, f32),
}
/// Ломаная от a до b: каждый отрезок ломается посередине, пока звенья не станут короткими.
fn jag(a: Vec3, b: Vec3, bend: f32, r: &mut Rng) -> Vec<Vec3> {
    let mut line = vec![a, b];
    let mut off = a.distance(b) * bend;
    for _ in 0..((a.distance(b) / 6.0).max(1.0).log2().ceil() as u32) {
        line = line.windows(2).flat_map(|w| [w[0], (w[0] + w[1]) * 0.5 + (Vec3::new(r.f(), r.f(), r.f()) - 0.5) * off]).chain([b]).collect();
        off *= 0.52;
    }
    line
}
/// Ствол от туч до земли и ветки, которые не дотянулись.
fn tree(foot: Vec3, r: &mut Rng) -> Vec<Limb> {
    let a = r.f() * TAU;
    let top = (foot + Vec3::new(a.cos(), 0.0, a.sin()) * 130.0 * r.f()).with_y(CEILING);
    let trunk = jag(top, foot, 0.22, r);
    let n = trunk.len();
    let mut out = vec![];
    for _ in 0..7 {
        let k = (n as f32 * (0.06 + 0.74 * r.f())) as usize;
        let from = trunk[k];
        let way = (trunk[(k + n / 10).min(n - 1)] - from).normalize_or(Vec3::NEG_Y);
        let side = (Vec3::new(r.f() - 0.5, -0.12, r.f() - 0.5).normalize_or(Vec3::X) * 0.95 + way).normalize();
        let long = (from.y - foot.y) * (0.22 + 0.34 * r.f());
        let to = from + side * long;
        let limb = jag(from, to.with_y(to.y.max(foot.y + 25.0)), 0.24, r);
        // На ветке бывает свой отросток.
        let m = limb.len() / 2;
        let twig = limb[m] + (side + Vec3::new(r.f() - 0.5, -0.4, r.f() - 0.5) * 1.6).normalize() * long * 0.4;
        out.push(Limb { line: jag(limb[m], twig.with_y(twig.y.max(foot.y + 15.0)), 0.26, r), wide: (0.22, 0.05) });
        out.push(Limb { line: limb, wide: (0.40, 0.07) });
    }
    out.push(Limb { line: trunk, wide: (0.95, 0.62) });
    out
}
/// Ленты лицом к глазам: яркая середина и тающие края.
fn ribbon(limbs: &[Limb], eye: Vec3) -> Mesh {
    let (mut points, mut colors, mut turns) = (vec![], vec![], vec![]);
    for l in limbs {
        let n = l.line.len();
        for (halo, power) in [(5.5, 0.045), (1.0, 1.0)] {
            let start = points.len() as u32;
            for (i, p) in l.line.iter().enumerate() {
                let along = l.line[(i + 1).min(n - 1)] - l.line[i.max(1) - 1];
                let own = l.wide.0 + (l.wide.1 - l.wide.0) * i as f32 / (n - 1) as f32;
                // Издалека нить не тоньше точки экрана.
                let side = along.cross(*p - eye).normalize_or(Vec3::X) * (own * 0.5).max(p.distance(eye) * 0.0009) * halo;
                let bright = power * own.min(1.0);
                points.extend([*p - side, *p, *p + side].map(<[f32; 3]>::from));
                colors.extend([0.0, bright, 0.0].map(|a| [a, a, a, 1.0f32]));
                if i > 0 {
                    let c = start + i as u32 * 3;
                    turns.extend([c - 3, c - 2, c, c, c - 2, c + 1, c - 2, c - 1, c + 1, c + 1, c - 1, c + 2]);
                }
            }
        }
    }
    let normals = vec![[0.0f32, 1.0, 0.0]; points.len()];
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points).with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals).with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors).with_inserted_indices(Indices::U32(turns))
}

/// Яркость молнии через t секунд после удара: несколько разрядов подряд, между ними она почти гаснет.
pub fn strokes(t: f32) -> f32 {
    [(0.0, 1.0), (0.075, 0.55), (0.17, 0.85), (0.33, 0.45)].iter().filter(|s| t >= s.0).map(|s| s.1 * (-(t - s.0) * 17.0).exp()).fold(0.0, f32::max)
}

fn bolts(mut commands: Commands, (q, g, news): (Res<Quality>, Res<Gloom>, Res<News>), eye: Single<&Transform, With<Eye>>, old: Query<(Entity, &Bolt)>, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>) {
    let hit = news.0.iter().rfind(|f| f.0 == Fx::Thunder && q.grand());
    for (e, b) in &old {
        if hit.is_some() || g.since > 0.6 || !q.grand() {
            commands.entity(e).despawn();
        } else if let Some(mut m) = mats.get_mut(&b.0) {
            // Канал остывает и из белого становится сиреневым.
            let k = g.flash;
            m.base_color = Color::linear_rgb(30.0 * k * k + 3.0 * k, 33.0 * k * k + 4.0 * k, 44.0 * k * k + 9.0 * k);
        }
    }
    let Some(&(_, at)) = hit else { return };
    let mut r = Rng::new(u64::from(at[0].to_bits()) << 32 | u64::from(at[2].to_bits()));
    let limbs = tree(Vec3::from(at), &mut r);
    let look = mats.add(StandardMaterial { base_color: Color::linear_rgb(33.0, 37.0, 53.0), alpha_mode: AlphaMode::Add, unlit: true, cull_mode: None, fog_enabled: false, ..default() });
    commands.spawn((Bolt(look.clone()), Mesh3d(meshes.add(ribbon(&limbs, eye.translation))), MeshMaterial3d(look), Transform::default(), NoFrustumCulling, NotShadowCaster, NotShadowReceiver));
}

/// Зарницы: в грозу раз в несколько секунд беззвучно светится туча за городом.
fn sheets(q: Res<Quality>, time: Res<Time>, still: Option<Res<Shots>>, mut g: ResMut<Gloom>, mut next: Local<(f32, f32, Vec3)>, mut r: Local<Option<Rng>>) {
    let r = r.get_or_insert_with(|| Rng::new(77));
    if !q.grand() || g.cloud < 0.6 || g.rain < 0.2 || still.is_some_and(|s| !s.moving()) {
        g.sheet = Vec4::ZERO;
        return;
    }
    let (left, age, way) = &mut *next;
    *left -= time.delta_secs();
    *age += time.delta_secs();
    if *left <= 0.0 {
        let a = r.f() * TAU;
        (*left, *age, *way) = (2.5 + 7.0 * r.f(), 0.0, Vec3::new(a.cos(), 0.12 + 0.2 * r.f(), a.sin()).normalize());
    }
    g.sheet = way.extend(0.55 * strokes(*age).max(0.6 * strokes(*age - 0.45)));
}

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<RainMaterial>>, fabric: Res<Fabric>) {
    // Вершина хранит угол и номер капли, место ей даёт шейдер.
    let n = COUNT.iter().sum::<u32>();
    let points: Vec<[f32; 3]> = (0..n).flat_map(|k| [[-1.0, 0.0], [1.0, 0.0], [-1.0, 1.0], [1.0, 1.0]].map(|c| [c[0], c[1], k as f32])).collect();
    let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points).with_inserted_indices(Indices::U32((0..n).flat_map(|k| [0, 1, 2, 2, 1, 3].map(|i| k * 4 + i)).collect()));
    commands.spawn((Pour, Mesh3d(meshes.add(mesh)), MeshMaterial3d(mats.add(RainMaterial { p: default(), roofs: fabric.roofs.clone() })), Transform::default(), Visibility::Hidden, NoFrustumCulling, NotShadowCaster, NotShadowReceiver));
}

fn pour((q, g): (Res<Quality>, Res<Gloom>), eye: Single<(&Transform, &DistanceFog), (With<Eye>, Without<Pour>)>, spots: Query<(&SpotLight, &GlobalTransform, &InheritedVisibility)>, mut own: Single<(&MeshMaterial3d<RainMaterial>, &mut Transform, &mut Visibility), With<Pour>>, mut mats: ResMut<Assets<RainMaterial>>) {
    let on = q.grand() && g.rain > 0.01;
    own.2.set_if_neq(if on { Visibility::Visible } else { Visibility::Hidden });
    if !on {
        return;
    }
    // Рисуется последним: стоит там же, где глаза.
    own.1.translation = eye.0.translation;
    let Some(mut m) = mats.get_mut(&own.0.0) else { return };
    let (lamps, n) = lamps(&spots, eye.0.translation);
    let c = eye.1.color.to_linear().to_vec3() * 1.35 + 0.004 + Vec3::new(0.42, 0.47, 0.56) * g.flash;
    m.p = Shower { color: c.extend(g.rain), wind: Vec4::new(WIND.x, WIND.y, 13.5, n as f32), count: UVec3::from(COUNT).as_vec3().extend(ROOFS as f32), lamps };
}

fn leave(mut commands: Commands, bolts: Query<Entity, With<Bolt>>, mut own: Single<&mut Visibility, With<Pour>>) {
    bolts.iter().for_each(|e| commands.entity(e).despawn());
    **own = Visibility::Hidden;
}

pub fn plugin(app: &mut App) {
    if crate::canvas::phone() {
        return;
    }
    embedded_asset!(app, "shaders/rain.wesl");
    app.add_plugins(MaterialPlugin::<RainMaterial>::default())
        .add_systems(Startup, setup.after(crate::mist::setup))
        .add_systems(OnExit(Phase::Play), leave)
        .add_systems(Update, (sheets.after(crate::weather::follow).before(Painted), (bolts, pour).after(Painted)).run_if(in_state(Phase::Play)));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Молния идёт от туч до места удара, не уходит под землю, звенья короткие и веток много.
    #[test]
    fn bolt_reaches_the_ground() {
        for seed in 0..20 {
            let foot = Vec3::new(300.0, 9.0, 400.0);
            let limbs = tree(foot, &mut Rng::new(seed));
            let trunk = &limbs.last().unwrap().line;
            assert_eq!(*trunk.last().unwrap(), foot);
            assert!(trunk[0].y == CEILING && limbs.len() == 15);
            assert!(limbs.iter().flat_map(|l| &l.line).all(|p| p.y > 0.0 && p.is_finite()));
            assert!(trunk.windows(2).all(|w| w[0].distance(w[1]) < 40.0));
        }
        // Вспышка короткая: через секунду темно, за первую треть секунды она дрожит.
        assert!(strokes(0.0) == 1.0 && strokes(1.0) < 0.01 && strokes(0.165) < 0.3 && strokes(0.18) > 0.6);
    }
}
