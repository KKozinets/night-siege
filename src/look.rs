//! Материалы города для Bevy: массивы текстур и шейдеры блоков.
use crate::blocks::L;
use bevy::{
    asset::embedded_asset,
    mesh::MeshTag,
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};

pub type BlockMaterial = ExtendedMaterial<StandardMaterial, BlockLook>;

/// Добавка к стандартному материалу: массивы текстур и номера особых слоёв.
#[derive(Asset, AsBindGroup, TypePath, Clone)]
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
    /// x: 1 — с пятнами, потёками и зерном поверх текстур. y: насколько мокро на улице.
    #[uniform(106)]
    rich: Vec4,
}
impl BlockLook {
    pub fn wet(&mut self, k: f32) {
        self.rich.y = k;
    }
}
impl MaterialExtension for BlockLook {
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

/// Готовые материалы: сплошной, дырявый и прозрачный.
#[derive(Resource)]
pub struct Looks {
    /// Сторона слоя текстуры, точек.
    pub side: usize,
    pub rich: bool,
    pub solid: Handle<BlockMaterial>,
    pub cut: Handle<BlockMaterial>,
    pub clear: Handle<BlockMaterial>,
}

impl Looks {
    pub fn new(colors: Image, details: Image, rich: bool, images: &mut Assets<Image>, all: &mut Assets<BlockMaterial>) -> Self {
        let side = colors.width() as usize;
        let look = BlockLook { colors: images.add(colors), details: images.add(details), special: [L::Water, L::Glass, L::Asphalt, L::Crop].map(|l| l as u8 as f32).into(), more: [L::Tuft, L::Grass, L::Walk, L::Panel].map(|l| l as u8 as f32).into(), rich: Vec4::new(if rich { 1.0 } else { 0.0 }, 0.0, 0.0, 0.0) };
        let mut make = |alpha_mode: AlphaMode| all.add(ExtendedMaterial { base: StandardMaterial { alpha_mode, ..default() }, extension: look.clone() });
        Looks { side, rich, solid: make(AlphaMode::Opaque), cut: make(AlphaMode::Mask(0.5)), clear: make(AlphaMode::Blend) }
    }
}

/// Материал фигур, оружия и вещей: один на всех, различия лежат в вершинах и в метке экземпляра.
pub type ModelMaterial = ExtendedMaterial<StandardMaterial, ModelLook>;
#[derive(Asset, AsBindGroup, TypePath, Clone, Default)]
pub struct ModelLook {}
impl MaterialExtension for ModelLook {
    fn fragment_shader() -> ShaderRef {
        "embedded://night_siege/shaders/model.wesl".into()
    }
}
#[derive(Resource)]
pub struct ModelSkin(pub Handle<ModelMaterial>);
impl FromWorld for ModelSkin {
    fn from_world(w: &mut World) -> Self {
        ModelSkin(w.resource_mut::<Assets<ModelMaterial>>().add(ModelMaterial::default()))
    }
}
/// Метка экземпляра: сколько неба видно (0..1), вспышка раны (0..1), номер для своего оттенка (0 — без оттенка).
pub fn tag(sky: f32, flash: f32, seed: u8) -> MeshTag {
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u32;
    MeshTag::new(byte(sky) | byte(flash) << 8 | u32::from(seed) << 16)
}

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "shaders/model.wesl");
    embedded_asset!(app, "shaders/block.wesl");
    embedded_asset!(app, "shaders/block_vertex.wesl");
    embedded_asset!(app, "shaders/block_depth.wesl");
    app.add_plugins((MaterialPlugin::<BlockMaterial>::default(), MaterialPlugin::<ModelMaterial>::default())).init_resource::<ModelSkin>();
}
