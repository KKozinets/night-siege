//! Материал воды и вид из-под неё. Сетку строит `shore`, картинку — `shaders/water.wesl`.
//!
//! Уровней три. Простой набор и телефон: рябь, небо в отражении, пена, без теней и облаков. Обычный: ещё облака, луна и тень
//! от солнца. Если включено «Затенение углов», глубина кадра уже посчитана, и вода отражает и преломляет то, что на экране.
use crate::{Phase, blocks::L, look::Looks, player::Eye, quality::Quality, session::Session, shore::SUNK, mist::Fabric, sky::{Heaven, SkyParams, Vault}, weather::{Gloom, Painted}};
use bevy::{
    asset::embedded_asset,
    mesh::MeshVertexBufferLayoutRef,
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError},
    shader::{ShaderRef, load_shader_library},
};
use world::B;

/// Какую из трёх вод собирать.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Kind {
    plain: bool,
    scene: bool,
    /// Чего нет на экране, отражают лучи по сетке блоков.
    trace: bool,
    /// В отражении облака с карты набора «Предельное».
    grand: bool,
}
impl Kind {
    pub fn of(q: &Quality) -> Self {
        Kind { plain: !q.rich(), scene: q.rich() && q.mirror(), trace: q.trace() > 0, grand: q.grand() }
    }
}

#[derive(Asset, AsBindGroup, TypePath, Clone)]
#[bind_group_data(Kind)]
pub struct WaterMaterial {
    #[uniform(0)]
    sky: SkyParams,
    #[texture(1, dimension = "2d_array")]
    #[sampler(2)]
    details: Handle<Image>,
    /// x: слой воды в массиве. y: сила ветра.
    #[uniform(3)]
    knob: Vec4,
    #[uniform(4)]
    vault: Vault,
    #[texture(5, dimension = "2d_array")]
    #[sampler(6)]
    clouds: Option<Handle<Image>>,
    #[texture(100, dimension = "2d_array")]
    #[sampler(101)]
    colors: Handle<Image>,
    #[texture(120, dimension = "3d", sample_type = "u_int")]
    cells: Handle<Image>,
    #[texture(121, sample_type = "float", filterable = false)]
    facts: Handle<Image>,
    kind: Kind,
}
impl From<&WaterMaterial> for Kind {
    fn from(m: &WaterMaterial) -> Self {
        m.kind
    }
}
impl WaterMaterial {
    pub fn new(colors: Handle<Image>, details: Handle<Image>, [cells, facts, _]: [Handle<Image>; 3], kind: Kind) -> Self {
        let kind = Kind { trace: false, ..kind };
        WaterMaterial { sky: default(), vault: default(), clouds: None, details, colors, cells, facts, knob: Vec4::new(L::Water as u8 as f32, 1.0, 0.0, 0.0), kind }
    }
    pub fn trace(&mut self, on: bool, [cells, facts, _]: [Handle<Image>; 3]) {
        (self.kind.trace, self.cells, self.facts) = (on, cells, facts);
    }
}
impl Material for WaterMaterial {
    fn vertex_shader() -> ShaderRef {
        "embedded://night_siege/shaders/water.wesl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "embedded://night_siege/shaders/water.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        if self.kind.scene { AlphaMode::Opaque } else { AlphaMode::Blend }
    }
    fn reads_view_transmission_texture(&self) -> bool {
        self.kind.scene
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
    fn specialize(_: &MaterialPipeline, d: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, key: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        // Из-под воды видна обратная сторона.
        d.primitive.cull_mode = None;
        let kind = key.bind_group_data;
        for (on, name) in [(kind.plain, "PLAIN"), (kind.scene, "SCENE"), (kind.trace, "TRACE"), (kind.grand, "GRAND")] {
            if on {
                d.vertex.shader_defs.push(name.into());
                if let Some(f) = &mut d.fragment {
                    f.shader_defs.push(name.into());
                }
            }
        }
        Ok(())
    }
}

/// Небо и ветер для воды. Материал меняется, только когда разницу видно: каждая правка заново готовит его для видеокарты.
fn follow((heaven, fabric): (Res<Heaven>, Res<Fabric>), air: Res<Gloom>, quality: Res<Quality>, looks: Res<Looks>, mut all: ResMut<Assets<WaterMaterial>>) {
    let Some(m) = all.get(&looks.water) else { return };
    let mut sky = heaven.sky;
    sky.air.z = air.rain;
    let wind = 0.75 + 0.2 * air.cloud + 0.55 * air.rain;
    // Сетку для лучей материалу даёт `trace`, вместе с пометкой.
    let kind = Kind { trace: m.kind.trace, ..Kind::of(&quality) };
    let clouds = kind.grand.then(|| fabric.clouds.clone());
    if m.kind == kind && m.clouds == clouds && (!kind.grand || m.vault.near(&heaven.vault)) && (m.knob.y - wind).abs() < 0.004 && m.sky.near(&sky) {
        return;
    }
    if let Some(mut m) = all.get_mut(&looks.water) {
        (m.sky, m.kind, m.knob.y, m.vault, m.clouds) = (sky, kind, wind, heaven.vault, clouds);
    }
}

/// Глаза под водой: дальше нескольких метров только муть.
fn dive(s: Res<Session>, heaven: Res<Heaven>, eye: Single<(&Transform, &mut DistanceFog), With<Eye>>) {
    let (at, mut fog) = eye.into_inner();
    let p = at.translation;
    let c = p.floor().as_ivec3().to_array();
    let w = s.world();
    let up = w.get([c[0], c[1] + 1, c[2]]) == B::Water;
    if w.get(c) != B::Water || !up && p.y > (c[1] + 1) as f32 - SUNK {
        return;
    }
    let c = Vec3::new(0.016, 0.0215, 0.0155) * 1.7 * heaven.light;
    fog.color = Color::linear_rgb(c.x, c.y, c.z);
    fog.directional_light_color = Color::NONE;
    fog.falloff = FogFalloff::Linear { start: -0.8, end: 10.0 };
}

pub fn plugin(app: &mut App) {
    load_shader_library!(app, "shaders/heaven.wesl");
    embedded_asset!(app, "shaders/water.wesl");
    app.add_plugins(MaterialPlugin::<WaterMaterial>::default()).add_systems(Update, (follow, dive).after(Painted).after(crate::player::camera).run_if(in_state(Phase::Play)));
}
