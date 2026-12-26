//! Материалы города для Bevy: массивы текстур и шейдеры блоков.
use crate::{blocks::L, quality::Quality, water::{Kind, WaterMaterial}};
use bevy::{
    asset::embedded_asset,
    mesh::{MeshTag, MeshVertexBufferLayoutRef},
    pbr::{ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline},
    prelude::*,
    render::render_resource::{AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError},
    shader::ShaderRef,
};

pub type BlockMaterial = ExtendedMaterial<StandardMaterial, BlockLook>;

/// Какой шейдер собирать: простой для слабых видеокарт (одна выборка текстуры, свет без бликов), полный или полный с лучами.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Plain {
    Simple,
    Rich,
    Trace,
    /// Ещё и отражённый свет.
    Glow,
}
fn plain(on: Plain, d: &mut RenderPipelineDescriptor) {
    let names: &[&str] = match on {
        Plain::Simple => &["PLAIN"],
        Plain::Rich => &[],
        Plain::Trace => &["TRACE"],
        Plain::Glow => &["TRACE", "GLOW"],
    };
    if let Some(f) = &mut d.fragment {
        f.shader_defs.extend(names.iter().map(|n| (*n).into()));
    }
}

/// Слой с красками: все слои за ним до качающихся шейдер красит.
const DYED: f32 = L::Swatch as u8 as f32;

/// Добавка к стандартному материалу: массивы текстур и номера особых слоёв.
#[derive(Asset, AsBindGroup, TypePath, Clone)]
#[bind_group_data(Plain)]
pub struct BlockLook {
    #[texture(100, dimension = "2d_array")]
    #[sampler(101)]
    colors: Handle<Image>,
    #[texture(102, dimension = "2d_array")]
    #[sampler(103)]
    details: Handle<Image>,
    #[uniform(104)]
    special: Vec4,
    #[uniform(105)]
    more: Vec4,
    /// x: 1 — с пятнами, потёками и зерном поверх текстур. y, z, w: слои пламени, слизи и коры.
    #[uniform(106)]
    rich: Vec4,
    /// x: насколько мокро на улице, y: насколько небо закрыто тучами или туманом, z: насколько сильно льёт, w: слой красок.
    #[uniform(107)]
    air: Vec4,
    /// Сетка города для лучей и таблица видов, см. `trace`.
    #[texture(120, dimension = "3d", sample_type = "u_int")]
    cells: Handle<Image>,
    #[texture(121, sample_type = "float", filterable = false)]
    facts: Handle<Image>,
    #[texture(122, dimension = "3d")]
    glow: Handle<Image>,
    /// Карта облаков: от них на землю ложится тень.
    #[texture(108, dimension = "2d_array")]
    clouds: Option<Handle<Image>>,
    traced: usize,
}
impl BlockLook {
    pub fn weather(&mut self, wet: f32, gloom: f32, rain: f32) {
        self.air = Vec4::new(wet, gloom, rain, DYED);
    }
    pub fn trace(&mut self, level: usize, [cells, facts, glow]: [Handle<Image>; 3], clouds: &Handle<Image>) {
        (self.traced, self.cells, self.facts, self.glow, self.clouds) = (level, cells, facts, glow, (level > 1).then(|| clouds.clone()));
    }
}
impl From<&BlockLook> for Plain {
    fn from(l: &BlockLook) -> Self {
        match l.traced {
            _ if l.rich.x < 0.5 => Plain::Simple,
            0 => Plain::Rich,
            1 => Plain::Trace,
            _ => Plain::Glow,
        }
    }
}
impl MaterialExtension for BlockLook {
    fn specialize(_: &MaterialExtensionPipeline, d: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, key: MaterialExtensionKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        plain(key.bind_group_data, d);
        Ok(())
    }
    fn vertex_shader() -> ShaderRef {
        "embedded://night_siege/shaders/block_vertex.wesl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "embedded://night_siege/shaders/block.wesl".into()
    }
    fn prepass_vertex_shader() -> ShaderRef {
        "embedded://night_siege/shaders/block_depth.wesl".into()
    }
    fn prepass_fragment_shader() -> ShaderRef {
        "embedded://night_siege/shaders/block_depth.wesl".into()
    }
}

/// Готовые материалы: сплошной, дырявый, прозрачный и вода.
#[derive(Resource)]
pub struct Looks {
    /// Сторона слоя текстуры, точек.
    pub side: usize,
    pub rich: bool,
    pub solid: Handle<BlockMaterial>,
    pub cut: Handle<BlockMaterial>,
    pub clear: Handle<BlockMaterial>,
    pub water: Handle<WaterMaterial>,
    pub colors: Handle<Image>,
    /// Точки на месте сетки для лучей, когда лучей нет.
    pub blank: [Handle<Image>; 3],
}

impl Looks {
    pub fn new(colors: Image, details: Image, quality: &Quality, images: &mut Assets<Image>, all: &mut Assets<BlockMaterial>, waters: &mut Assets<WaterMaterial>) -> Self {
        let (side, rich) = (colors.width() as usize, quality.rich());
        let (colors, details, blank) = (images.add(colors), images.add(details), crate::trace::blank(images));
        let water = waters.add(WaterMaterial::new(colors.clone(), details.clone(), blank.clone(), Kind::of(quality)));
        let look = BlockLook { colors: colors.clone(), details, special: [L::Water, L::Glass, L::Asphalt, L::Crop].map(|l| l as u8 as f32).into(), more: [L::Tuft, L::Grass, L::Walk, L::Panel].map(|l| l as u8 as f32).into(), rich: Vec4::new(if rich { 1.0 } else { 0.0 }, L::Flame as u8 as f32, L::Slime as u8 as f32, L::Bark as u8 as f32), air: Vec4::W * DYED, cells: blank[0].clone(), facts: blank[1].clone(), glow: blank[2].clone(), clouds: None, traced: 0 };
        let mut make = |alpha_mode: AlphaMode| all.add(ExtendedMaterial { base: StandardMaterial { alpha_mode, ..default() }, extension: look.clone() });
        Looks { side, rich, solid: make(AlphaMode::Opaque), cut: make(AlphaMode::Mask(0.5)), clear: make(AlphaMode::Blend), water, colors, blank }
    }
}

/// Материал фигур, оружия и вещей: один на всех, различия лежат в вершинах и в метке экземпляра.
pub type ModelMaterial = ExtendedMaterial<StandardMaterial, ModelLook>;
#[derive(Asset, AsBindGroup, TypePath, Clone)]
#[bind_group_data(Plain)]
pub struct ModelLook {
    /// Небо этого кадра и отражённый свет, см. `trace`. Без лучей там точки.
    #[texture(121, sample_type = "float", filterable = false)]
    facts: Handle<Image>,
    #[texture(122, dimension = "3d")]
    glow: Handle<Image>,
    #[texture(108, dimension = "2d_array")]
    clouds: Option<Handle<Image>>,
    lit: bool,
    pub plain: bool,
}
impl ModelLook {
    pub fn trace(&mut self, level: usize, [_, facts, glow]: [Handle<Image>; 3], clouds: &Handle<Image>) {
        (self.lit, self.facts, self.glow, self.clouds) = (level > 1, facts, glow, (level > 1).then(|| clouds.clone()));
    }
}
impl From<&ModelLook> for Plain {
    fn from(l: &ModelLook) -> Self {
        if l.plain { Plain::Simple } else if l.lit { Plain::Glow } else { Plain::Rich }
    }
}
impl MaterialExtension for ModelLook {
    fn specialize(_: &MaterialExtensionPipeline, d: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, key: MaterialExtensionKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        plain(key.bind_group_data, d);
        Ok(())
    }
    fn fragment_shader() -> ShaderRef {
        "embedded://night_siege/shaders/model.wesl".into()
    }
}
#[derive(Resource)]
pub struct ModelSkin(pub Handle<ModelMaterial>);
impl FromWorld for ModelSkin {
    fn from_world(w: &mut World) -> Self {
        let [_, facts, glow] = crate::trace::blank(&mut w.resource_mut::<Assets<Image>>());
        let look = ModelLook { facts, glow, clouds: None, lit: false, plain: false };
        ModelSkin(w.resource_mut::<Assets<ModelMaterial>>().add(ModelMaterial { base: default(), extension: look }))
    }
}
/// Метка экземпляра: сколько неба видно (0..1), вспышка раны (0..1), номер для своего оттенка (0 — без оттенка).
pub fn tag(sky: f32, flash: f32, seed: u8) -> MeshTag {
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u32;
    MeshTag::new(byte(sky) | byte(flash) << 8 | u32::from(seed) << 16)
}
/// Та же метка у вещи, которую ищут: её край светлее, и на полу она не теряется.
pub fn sought(t: MeshTag) -> MeshTag {
    MeshTag::new(t.value | 1 << 24)
}

/// Простые текстуры в настройках делают простыми и фигуры.
fn simple(quality: Res<Quality>, skin: Res<ModelSkin>, mut all: ResMut<Assets<ModelMaterial>>) {
    if all.get(&skin.0).is_some_and(|m| m.extension.plain == quality.rich())
        && let Some(mut m) = all.get_mut(&skin.0) {
            m.extension.plain = !quality.rich();
        }
}

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "shaders/model.wesl");
    embedded_asset!(app, "shaders/block.wesl");
    embedded_asset!(app, "shaders/block_vertex.wesl");
    embedded_asset!(app, "shaders/block_depth.wesl");
    app.add_plugins((MaterialPlugin::<BlockMaterial>::default(), MaterialPlugin::<ModelMaterial>::default())).init_resource::<ModelSkin>().add_systems(Update, simple);
}
