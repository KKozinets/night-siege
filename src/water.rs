//! Материал воды и вид из-под неё. Сетку строит `shore`, картинку — `shaders/water.wesl`.
//!
//! Уровней три. Простой набор и телефон: рябь, небо в отражении, пена, без теней и облаков. Обычный: ещё облака, луна и тень
//! от солнца. Если включено «Затенение углов», глубина кадра уже посчитана, и вода отражает и преломляет то, что на экране.
use crate::{Phase, blocks::L, look::Looks, player::Eye, quality::Quality, session::Session, shore::SUNK, sky::{Heaven, SkyParams}, weather::{Gloom, Painted}};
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
}
impl Kind {
    pub fn of(q: &Quality) -> Self {
        Kind { plain: !q.rich(), scene: q.rich() && q.mirror() }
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
    kind: Kind,
}
impl From<&WaterMaterial> for Kind {
    fn from(m: &WaterMaterial) -> Self {
        m.kind
    }
}
impl WaterMaterial {
    pub fn new(details: Handle<Image>, kind: Kind) -> Self {
        WaterMaterial { sky: default(), details, knob: Vec4::new(L::Water as u8 as f32, 1.0, 0.0, 0.0), kind }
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
        for (on, name) in [(kind.plain, "PLAIN"), (kind.scene, "SCENE")] {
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
fn follow(heaven: Res<Heaven>, air: Res<Gloom>, quality: Res<Quality>, looks: Res<Looks>, mut all: ResMut<Assets<WaterMaterial>>) {
    let Some(m) = all.get(&looks.water) else { return };
    let mut sky = heaven.sky;
    sky.air.z = air.rain;
    let wind = 0.75 + 0.2 * air.cloud + 0.55 * air.rain;
    let kind = Kind::of(&quality);
    if m.kind == kind && (m.knob.y - wind).abs() < 0.004 && m.sky.near(&sky) {
        return;
    }
    if let Some(mut m) = all.get_mut(&looks.water) {
        (m.sky, m.kind, m.knob.y) = (sky, kind, wind);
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
