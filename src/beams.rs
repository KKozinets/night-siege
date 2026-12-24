//! Лучи солнца в пыльном воздухе. Bevy считает их в каждой точке экрана с дрожащим зерном, а луч — вещь размытая: здесь он
//! считается в половину размера, зерно убирает сглаживание с оглядкой на глубину, и готовое прибавляется к картинке.
//! Пыль та же, `FogVolume` из `sky`. Когда её нет (тучи, туман), не считается ничего.
use bevy::{
    asset::{embedded_asset, load_embedded_asset},
    camera::Camera3dDepthTextureUsage,
    core_pipeline::{FullscreenShader, schedule::{Core3d, Core3dSystems}},
    light::FogVolume,
    pbr::{MeshPipelineSystems, MeshPipelineViewLayoutKey, MeshPipelineViewLayouts, MeshViewBindGroup, ViewKeyCache},
    prelude::*,
    render::{
        Render, RenderApp, RenderStartup, RenderSystems,
        camera::ExtractedCamera,
        diagnostic::RecordDiagnostics,
        extract_component::{ExtractComponent, ExtractComponentPlugin},
        render_resource::{
            binding_types::{texture_2d, texture_depth_2d, uniform_buffer},
            *,
        },
        renderer::{RenderContext, RenderDevice, RenderQueue, ViewQuery},
        texture::{CachedTexture, TextureCache},
        view::{ExtractedView, ViewDepthStencilTexture, ViewTarget},
    },
    shader::Shader,
};

/// Камера, которой видны лучи. То же, что `Beams` в `shaders/beams.wesl`.
#[derive(Component, Clone, Copy, Default, ShaderType, ExtractComponent)]
#[extract_app(RenderApp)]
pub struct Beams {
    /// Воздух с пылью: ящик в мире.
    lo: Vec4,
    hi: Vec4,
    /// Насколько воздух гасит свет на метр, сколько света отдаёт, вытянутость рассеяния вперёд.
    air: Vec4,
}

/// Пыль реже этой глазом не видна.
const NONE: f32 = 1e-6;

fn follow(haze: Query<(&FogVolume, &GlobalTransform)>, mut eyes: Query<(&mut Beams, &mut Camera3d)>) {
    let Some((f, at)) = haze.iter().next() else { return };
    let (mid, half) = (at.translation(), at.scale() * 0.5);
    let gone = f.density_factor * (f.scattering + f.absorption);
    for (mut b, mut c) in &mut eyes {
        // Свет, который дошёл до глаз сквозь ту же пыль, слабее: счёт тот же, что у Bevy.
        let glow = f.density_factor * f.scattering * f.light_intensity * (-gone * half.length()).exp();
        *b = Beams { lo: (mid - half).extend(0.0), hi: (mid + half).extend(0.0), air: Vec4::new(gone, glow, f.scattering_asymmetry, 0.0) };
        let read = c.depth_texture_usages.0 | TextureUsages::TEXTURE_BINDING.bits();
        if c.depth_texture_usages.0 != read {
            c.depth_texture_usages = Camera3dDepthTextureUsage(read);
        }
    }
}

#[derive(Component)]
struct Half([CachedTexture; 2]);
#[derive(Component)]
struct Lines([CachedRenderPipelineId; 3]);
#[derive(Resource)]
struct Loom {
    views: MeshPipelineViewLayouts,
    own: BindGroupLayoutDescriptor,
    screen: FullscreenShader,
    shader: Handle<Shader>,
}
fn init(mut commands: Commands, views: Res<MeshPipelineViewLayouts>, screen: Res<FullscreenShader>, server: Res<AssetServer>) {
    let own = BindGroupLayoutDescriptor::new("лучи", &BindGroupLayoutEntries::sequential(ShaderStages::FRAGMENT, (uniform_buffer::<Beams>(false), texture_depth_2d(), texture_2d(TextureSampleType::Float { filterable: false }))));
    commands.insert_resource(Loom { views: views.clone(), own, screen: screen.clone(), shader: load_embedded_asset!(server.as_ref(), "shaders/beams.wesl") });
}

/// Посчитать, сгладить, прибавить.
const STEPS: [&str; 3] = ["beams_march", "beams_blur", "beams_blend"];
const INNER: TextureFormat = TextureFormat::Rgba16Float;
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Key {
    view: MeshPipelineViewLayoutKey,
    target: TextureFormat,
    step: usize,
}
impl SpecializedRenderPipeline for Loom {
    type Key = Key;
    fn specialize(&self, k: Key) -> RenderPipelineDescriptor {
        let part = |src_factor, dst_factor| BlendComponent { src_factor, dst_factor, operation: BlendOperation::Add };
        let over = BlendState { color: part(BlendFactor::One, BlendFactor::OneMinusSrcAlpha), alpha: part(BlendFactor::Zero, BlendFactor::One) };
        let last = k.step == 2;
        RenderPipelineDescriptor {
            label: Some(STEPS[k.step].into()),
            layout: vec![self.views.get_view_layout(k.view).main_layout, self.own.clone()],
            vertex: self.screen.to_vertex_state(),
            fragment: Some(FragmentState {
                shader: self.shader.clone(),
                shader_defs: vec!["SHADOW_FILTER_METHOD_HARDWARE_2X2".into()],
                entry_point: Some(["march", "blur", "blend"][k.step].into()),
                targets: vec![Some(ColorTargetState { format: if last { k.target } else { INNER }, blend: last.then_some(over), write_mask: ColorWrites::ALL })],
                ..default()
            }),
            ..default()
        }
    }
}
fn prepare(mut commands: Commands, cache: Res<PipelineCache>, loom: Res<Loom>, mut lines: ResMut<SpecializedRenderPipelines<Loom>>, keys: Res<ViewKeyCache>, device: Res<RenderDevice>, mut textures: ResMut<TextureCache>, views: Query<(Entity, &ExtractedView, &ExtractedCamera), With<Beams>>) {
    for (e, view, camera) in &views {
        let (Some(key), Some(size)) = (keys.get(&view.retained_view_entity), camera.physical_viewport_size) else { continue };
        let all = [0, 1, 2].map(|step| lines.specialize(&cache, &loom, Key { view: (*key).into(), target: view.target_format, step }));
        let half = ["лучи 1", "лучи 2"].map(|label| {
            let size = Extent3d { width: size.x.div_ceil(2), height: size.y.div_ceil(2), depth_or_array_layers: 1 };
            textures.get(&device, TextureDescriptor { label: Some(label), size, mip_level_count: 1, sample_count: 1, dimension: TextureDimension::D2, format: INNER, usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING, view_formats: &[] })
        });
        commands.entity(e).insert((Lines(all), Half(half)));
    }
}

fn draw(view: ViewQuery<(&Beams, &Lines, &Half, &ViewTarget, &ViewDepthStencilTexture, &MeshViewBindGroup)>, loom: Res<Loom>, cache: Res<PipelineCache>, (device, queue): (Res<RenderDevice>, Res<RenderQueue>), mut ctx: RenderContext) {
    let (beams, lines, half, target, depth, group) = view.into_inner();
    if beams.air.y < NONE {
        return;
    }
    let ([Some(march), Some(blur), Some(blend)], Some(depth)) = (lines.0.map(|l| cache.get_render_pipeline(l)), depth.attachment.depth_stencil_views().depth_only_view()) else { return };
    let mut u = UniformBuffer::from(*beams);
    u.write_buffer(&device, &queue);
    let Some(u) = u.binding() else { return };
    let layout = cache.get_bind_group_layout(&loom.own);
    let diagnostics = ctx.diagnostic_recorder();
    let diagnostics = diagnostics.as_deref();
    let [a, b] = &half.0;
    for (k, (line, to, from)) in [(march, &a.default_view, &b.default_view), (blur, &b.default_view, &a.default_view), (blend, target.main_texture_view(), &b.default_view)].into_iter().enumerate() {
        let own = device.create_bind_group("лучи", &layout, &BindGroupEntries::sequential((u.clone(), depth, from)));
        let load = if k == 2 { LoadOp::Load } else { LoadOp::Clear(default()) };
        let mut pass = ctx.begin_tracked_render_pass(RenderPassDescriptor { label: Some(STEPS[k]), color_attachments: &[Some(RenderPassColorAttachment { view: to, depth_slice: None, resolve_target: None, ops: Operations { load, store: StoreOp::Store } })], depth_stencil_attachment: None, timestamp_writes: None, occlusion_query_set: None, multiview_mask: None });
        let span = diagnostics.pass_span(&mut pass, STEPS[k]);
        pass.set_render_pipeline(line);
        pass.set_bind_group(0, &group.main, &group.main_offsets);
        pass.set_bind_group(1, &own, &[]);
        pass.draw(0..3, 0..1);
        span.end(&mut pass);
    }
}

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "shaders/beams.wesl");
    app.add_plugins(ExtractComponentPlugin::<Beams>::default()).add_systems(PostUpdate, follow.after(TransformSystems::Propagate));
    let Some(r) = app.get_sub_app_mut(RenderApp) else { return };
    r.init_resource::<SpecializedRenderPipelines<Loom>>()
        .add_systems(RenderStartup, init.after(MeshPipelineSystems))
        .add_systems(Render, prepare.in_set(RenderSystems::PrepareResources))
        .add_systems(Core3d, draw.after(Core3dSystems::MainPass).before(Core3dSystems::EarlyPostProcess));
}
