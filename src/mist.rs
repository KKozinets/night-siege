//! Воздух набора «Ультра»: карта объёмных облаков, туман слоями и свет в нём.
//!
//! Туман кладут сами материалы: в стандартный шейдер Bevy дописана ветка `veil` из `shaders/heaven.wesl`, она включается
//! видом тумана `Atmospheric`, которым больше никто не пользуется. Поэтому туман ложится и на стёкла, и на дым, и на воду.
//! Лучи солнца, фонарик в тумане и завеса дождя — отдельный проход в половину размера, `shaders/mist.wesl`.
//! Облака считает `shaders/clouds.wesl` в карту на полушарие, по нескольку строк за кадр.
use crate::{Phase, player::Eye, quality::Quality, session::Session, shot::Shots, sky::Heaven, weather::{Gloom, Painted}};
use bevy::{
    asset::{RenderAssetUsages, embedded_asset, load_embedded_asset},
    camera::Camera3dDepthTextureUsage,
    core_pipeline::{FullscreenShader, schedule::{Core3d, Core3dSystems}},
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    pbr::{MeshPipelineSystems, MeshPipelineViewLayoutKey, MeshPipelineViewLayouts, MeshViewBindGroup, ViewKeyCache},
    prelude::*,
    render::{
        Render, RenderApp, RenderStartup, RenderSystems,
        camera::ExtractedCamera,
        diagnostic::RecordDiagnostics,
        extract_component::{ExtractComponent, ExtractComponentPlugin},
        extract_resource::{ExtractResource, ExtractResourcePlugin},
        render_asset::RenderAssets,
        render_resource::{
            binding_types::{sampler, texture_2d, texture_3d, texture_depth_2d, texture_storage_2d_array, uniform_buffer},
            *,
        },
        renderer::{RenderContext, RenderDevice, RenderQueue, ViewQuery},
        texture::{CachedTexture, GpuImage, TextureCache},
        view::{ExtractedView, ViewDepthStencilTexture, ViewTarget},
    },
    shader::{Shader, Source},
    tasks::{AsyncComputeTaskPool, Task, futures::check_ready},
};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use world::{NX, NY, NZ, World};

/// Сторона карты облаков, точек. Считается она долями: доля — восемь строк на полкарты.
const CHART: u32 = 2048;
const PARTS: u32 = CHART / 8 * 2;
/// Секунд, за которые один слой карты сменяет другой.
pub const FADE: f32 = 6.0;
/// Ветер на высоте облаков, м/с.
pub const DRIFT: Vec2 = Vec2::new(5.5, 2.3);
/// Сторона карты крыш вокруг глаз, клеток.
pub const ROOFS: usize = 128;
pub const LAMPS: usize = 4;

#[derive(Clone, Copy, Default, ShaderType)]
pub struct Lamp {
    at: Vec4,
    way: Vec4,
    color: Vec4,
}
/// То же, что `Mist` в `shaders/mist.wesl`.
#[derive(Clone, Copy, Default, ShaderType)]
struct MistParams {
    air: Vec4,
    more: Vec4,
    rain: Vec4,
    wind: Vec4,
    lamps: [Lamp; LAMPS],
}
/// То же, что `Cloud` в `shaders/clouds.wesl`.
#[derive(Clone, Copy, Default, ShaderType)]
struct CloudParams {
    sun: Vec4,
    air: Vec4,
    job: UVec4,
}
/// Висит на камере, пока включено «Ультра».
#[derive(Component, Clone, Default, ExtractComponent)]
#[extract_app(RenderApp)]
pub struct Mist {
    p: MistParams,
    cloud: CloudParams,
    /// Номер куска карты, который пора посчитать. Ноль — работы нет.
    job: u32,
    /// Сколько в нём долей.
    parts: u32,
}
/// Последний посчитанный кусок: пока видеокарта не взяла один, следующий не даём.
static DONE: AtomicU32 = AtomicU32::new(0);

/// Картинки, которые делят небо, туман и дождь.
#[derive(Resource, Clone, ExtractResource)]
#[extract_app(RenderApp)]
pub struct Fabric {
    pub noise: Handle<Image>,
    pub clouds: Handle<Image>,
    pub roofs: Handle<Image>,
}

/// Облака на карте: какие слои видны и когда сняты.
#[derive(Resource, Default)]
pub struct Vane {
    /// Слой, который уходит, который приходит, который считается.
    pub order: [u32; 3],
    /// Когда сняты слои.
    pub taken: [f32; 3],
    /// Начало перехода между первыми двумя.
    pub began: f32,
    /// Когда облака появились в первый раз.
    pub since: f32,
    row: u32,
    sent: u32,
    shot: CloudParams,
    /// Слой сейчас считается, и считается ли он одним куском.
    busy: bool,
    whole: bool,
    ready: bool,
}
impl Vane {
    /// Есть что показывать.
    pub fn ready(&self) -> bool {
        self.ready
    }
}

/// Объёмный шум, который повторяется без шва: r — клубы, g, b, a — ячейки всё мельче.
fn puffs(n: usize) -> Vec<u8> {
    fn dice(p: IVec3, m: i32) -> Vec3 {
        let q = p.rem_euclid(IVec3::splat(m)).as_uvec3();
        let mut h = q.x.wrapping_mul(0x9E37_79B1) ^ q.y.wrapping_mul(0x85EB_CA77) ^ q.z.wrapping_mul(0xC2B2_AE3D) ^ (m as u32).wrapping_mul(0x27D4_EB2F);
        let mut next = || {
            h ^= h >> 15;
            h = h.wrapping_mul(0x2C1B_3C6D);
            h ^= h >> 12;
            h = h.wrapping_mul(0x297A_2D39);
            h ^= h >> 15;
            (h & 0xFFFF) as f32 / 65535.0
        };
        Vec3::new(next(), next(), next())
    }
    // Близость к ближайшей из рассыпанных точек: выпуклые комки.
    let cells = |p: Vec3, m: i32| {
        let q = p * m as f32;
        let c = q.floor().as_ivec3();
        let mut near = 1.0f32;
        for z in -1..=1 {
            for y in -1..=1 {
                for x in -1..=1 {
                    let o = c + IVec3::new(x, y, z);
                    near = near.min((o.as_vec3() + dice(o, m)).distance_squared(q));
                }
            }
        }
        1.0 - near.sqrt()
    };
    let soft = |p: Vec3, m: i32| {
        let q = p * m as f32;
        let c = q.floor();
        let f = q - c;
        let t = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
        let at = |x: i32, y: i32, z: i32| {
            let o = IVec3::new(x, y, z);
            (dice(c.as_ivec3() + o, m) * 2.0 - 1.0).dot(f - o.as_vec3())
        };
        let mix = |a: f32, b: f32, k: f32| a + (b - a) * k;
        let line = |y, z| mix(at(0, y, z), at(1, y, z), t.x);
        mix(mix(line(0, 0), line(1, 0), t.y), mix(line(0, 1), line(1, 1), t.y), t.z)
    };
    let mut out = vec![0u8; n * n * n * 4];
    let threads = 6;
    std::thread::scope(|s| {
        for (k, part) in out.chunks_mut((n * n * 4) * n.div_ceil(threads)).enumerate() {
            s.spawn(move || {
                for (i, v) in part.chunks_mut(4).enumerate() {
                    let i = i + k * n * n * n.div_ceil(threads);
                    let p = (Vec3::new((i % n) as f32, (i / n % n) as f32, (i / n / n) as f32) + 0.5) / n as f32;
                    let w = [4, 8, 16, 32].map(|m| cells(p, m));
                    let fbm = (soft(p, 4) + soft(p, 8) * 0.5 + soft(p, 16) * 0.25 + soft(p, 32) * 0.12) * 0.62 + 0.5;
                    let billow = w[0] * 0.625 + w[1] * 0.25 + w[2] * 0.125;
                    let body = (fbm + (billow - 0.45) * 0.62).clamp(0.0, 1.0);
                    let c = [body, billow, w[1] * 0.625 + w[2] * 0.25 + w[3] * 0.125, w[2] * 0.7 + w[3] * 0.3];
                    v.copy_from_slice(&c.map(|c| (c.clamp(0.0, 1.0) * 255.0) as u8));
                }
            });
        }
    });
    out
}

pub fn setup(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let smooth = |mode: ImageAddressMode| ImageSampler::Descriptor(ImageSamplerDescriptor { address_mode_u: mode, address_mode_v: mode, address_mode_w: mode, mag_filter: ImageFilterMode::Linear, min_filter: ImageFilterMode::Linear, ..default() });
    // Пока набор не включён, картинки крошечные.
    let mut noise = Image::new_fill(Extent3d { width: 1, height: 1, depth_or_array_layers: 1 }, TextureDimension::D3, &[128; 4], TextureFormat::Rgba8Unorm, RenderAssetUsages::RENDER_WORLD);
    noise.sampler = smooth(ImageAddressMode::Repeat);
    let clouds = blank(1, smooth(ImageAddressMode::ClampToEdge));
    let mut roofs = Image::new_fill(Extent3d { width: ROOFS as u32, height: ROOFS as u32, depth_or_array_layers: 1 }, TextureDimension::D2, &[0; 8], TextureFormat::Rg32Float, RenderAssetUsages::default());
    roofs.sampler = ImageSampler::nearest();
    commands.insert_resource(Fabric { noise: images.add(noise), clouds: images.add(clouds), roofs: images.add(roofs) });
}
/// Пустая карта облаков: три слоя, в четвёртом числе — чистое небо.
fn blank(side: u32, sampler: ImageSampler) -> Image {
    let mut i = Image::new_uninit(Extent3d { width: side, height: side, depth_or_array_layers: 3 }, TextureDimension::D2, TextureFormat::Rgba16Float, RenderAssetUsages::RENDER_WORLD);
    i.texture_descriptor.usage = TextureUsages::STORAGE_BINDING | TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST;
    i.texture_view_descriptor = Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::D2Array), ..default() });
    i.sampler = sampler;
    i
}

/// Ветка тумана в стандартном шейдере. Правится сам текст, как только он загружен: чужих наборов это не касается.
fn patch(server: Res<AssetServer>, mut shaders: ResMut<Assets<Shader>>, mut job: Local<(Option<Handle<Shader>>, bool)>) {
    if job.1 {
        return;
    }
    let h = job.0.get_or_insert_with(|| server.load("embedded://bevy_pbr/render/pbr_functions.wesl")).clone();
    let Some(old) = shaders.get(&h) else { return };
    job.1 = true;
    let Source::Wesl(text) = &old.source else { return };
    match patched(text) {
        Some(text) => {
            let mut new = Shader::from_wesl(text, old.path.clone());
            (new.shader_defs, new.file_dependencies) = (old.shader_defs.clone(), old.file_dependencies.clone());
            if let Err(e) = shaders.insert(h.id(), new) {
                warn!("туман слоями не включился: {e}");
            }
        }
        None => warn!("туман слоями не включился: в этой версии Bevy другой шейдер"),
    }
}
/// Куда встаёт ветка: сразу после того, как посчитан путь от глаз до точки.
const HOOK: &str = "    let view_to_world = fragment_world_position.xyz - view_world_position.xyz;\n";
fn patched(text: &str) -> Option<String> {
    let text = text.replace("\r\n", "\n");
    let at = text.find("fn apply_fog(")?;
    let at = at + text[at..].find(HOOK)?;
    let (head, tail) = text.split_at(at);
    // Поля обычного тумана значат здесь другое, см. `Weave::fog`.
    let own = "    if fog_params.mode == mesh_view_types::FOG_MODE_ATMOSPHERIC {
        let turn = fog_params.base_color.a * 3.14159265;
        let toward = normalize(vec3(cos(turn), sin(turn) * 0.9, 0.42));
        let sky = night_siege::shaders::heaven::Sky(vec4(fog_params.bi, 5.0), vec4(fog_params.base_color.rgb, 2.0), vec4(toward, 1.0), vec4(0.0), vec4(fog_params.directional_light_color.rgb, 0.0), vec4(0.0));
        let air = night_siege::shaders::heaven::Air(fog_params.be.x, fog_params.be.y, fog_params.be.z, fog_params.directional_light_exponent, fog_params.directional_light_color.a);
        return vec4(night_siege::shaders::heaven::veil(input_color.rgb, view_world_position, fragment_world_position, air, sky, view_bindings::globals.time), input_color.a);
    }
";
    Some(format!("{head}{own}{tail}"))
}

/// Воздух этого кадра: небо и туман считают его один раз на всех.
#[derive(Clone, Copy, Default, Debug)]
pub struct Weave {
    pub haze: f32,
    pub layer: f32,
    pub top: f32,
    pub start: f32,
}
/// Верхний край густого тумана и утренней дымки в низинах.
const TOP: f32 = 21.0;
const LOW: f32 = 9.6;
impl Weave {
    pub fn new(clock: f32, light: f32, g: &Gloom, start: f32) -> Self {
        // Утром перед восходом туман собирается у земли и к половине девятого тает.
        let dawn = ((clock - 3.0) / 2.2).clamp(0.0, 1.0) * ((8.6 - clock) / 2.6).clamp(0.0, 1.0) * (1.0 - g.cloud);
        let fog = g.fog.sqrt();
        // Днём с крыши видно город до края. В дождь даль съедает пелена, как и раньше, метрах в ста.
        let haze = 0.00035 + 0.00075 * (1.0 - light) + 0.0006 * dawn + 0.0005 * g.cloud + 0.0150 * g.rain + 0.004 * g.fog;
        Weave { haze, layer: 0.016 * dawn * (1.0 - fog) + 0.056 * fog, top: LOW + (TOP - LOW) * fog, start }
    }
    /// Уложить в туман Bevy: этот вид тумана читает только наша ветка шейдера.
    pub fn fog(&self, fog: &mut DistanceFog, edge: Vec3, zenith: Vec3, glow: Vec3, reach: f32, turn: f32) {
        // Прозрачности у тумана нет, на её месте — где солнце на своём пути, 0 — восход, 1 — закат.
        fog.color = Color::linear_rgba(edge.x, edge.y, edge.z, turn);
        fog.directional_light_color = Color::linear_rgba(glow.x, glow.y, glow.z, reach);
        fog.directional_light_exponent = self.start;
        fog.falloff = FogFalloff::Atmospheric { extinction: Vec3::new(self.haze, self.layer, self.top), inscattering: zenith };
    }
    pub fn vec(&self) -> Vec4 {
        Vec4::new(self.haze, self.layer, self.top, self.start)
    }
}

/// Докуда в комнате нет тумана: самый дальний луч, который не вышел на улицу.
pub fn shelter(w: &World, eye: Vec3) -> f32 {
    let c = eye.floor().as_ivec3();
    let open = |x: i32, z: i32, y: i32| roof(w, x, z)[1] <= y as f32 + 0.5;
    if open(c.x, c.z, c.y) {
        return 0.0;
    }
    (0..20)
        .map(|k| {
            let (s, o) = (k as f32 / 20.0 * std::f32::consts::TAU).sin_cos();
            for t in 1..40 {
                let p = (eye + Vec3::new(o, 0.0, s) * t as f32).floor().as_ivec3();
                if open(p.x, p.z, c.y) || crate::blocks::full(w.get([p.x, c.y, p.z])) {
                    return t as f32;
                }
            }
            40.0
        })
        .fold(0.0, f32::max)
}
/// Насколько место закрыто со всех сторон: 1 — комната, 0 — улица. Под навесом и на крыльце крыша есть, а стен нет.
pub fn walls(w: &World, eye: Vec3) -> f32 {
    let c = eye.floor().as_ivec3();
    let open = |x: i32, z: i32, y: i32| roof(w, x, z)[1] <= y as f32 + 0.5;
    if open(c.x, c.z, c.y) {
        return 0.0;
    }
    let shut = (0..24)
        .filter(|k| {
            let (s, o) = (*k as f32 / 24.0 * std::f32::consts::TAU).sin_cos();
            !(1..30)
                .map(|t| (eye + Vec3::new(o, 0.0, s) * t as f32).floor().as_ivec3())
                .find_map(|p| if crate::blocks::full(w.get([p.x, c.y, p.z])) { Some(false) } else { open(p.x, p.z, c.y).then_some(true) })
                .unwrap_or(false)
        })
        .count();
    ((shut as f32 / 24.0 - 0.45) / 0.25).clamp(0.0, 1.0)
}
/// Крыша над клеткой: для дождя и, без листвы, для тумана.
fn roof(w: &World, x: i32, z: i32) -> [f32; 2] {
    if !(0..NX).contains(&x) || !(0..NZ).contains(&z) {
        return [0.0; 2];
    }
    let rain = crate::weather::floor(w, x, z);
    let col = w.column(x, z);
    let solid = (0..NY as usize).rev().find(|y| crate::blocks::full(col[*y])).map_or(0.0, |y| y as f32 + 1.0);
    [rain, solid.min(rain)]
}

/// Карта крыш идёт за игроком: новые ряды читаются сразу, остальные обновляются по кругу.
fn thatch(s: Res<Session>, q: Res<Quality>, fabric: Res<Fabric>, eye: Single<&Transform, With<Eye>>, mut images: ResMut<Assets<Image>>, mut at: Local<Option<IVec2>>, mut turn: Local<usize>, mut own: Local<Vec<[f32; 2]>>) {
    if !q.grand() {
        *at = None;
        return;
    }
    let n = ROOFS as i32;
    let me = IVec2::new(eye.translation.x.floor() as i32, eye.translation.z.floor() as i32);
    let was = at.replace(me);
    own.resize(ROOFS * ROOFS, [0.0; 2]);
    let corner = me - n / 2;
    let mut changed = false;
    let mut read = |x: i32, z: i32| {
        let v = roof(s.world(), x, z);
        let k = (z.rem_euclid(n) * n + x.rem_euclid(n)) as usize;
        if own[k] != v {
            own[k] = v;
            changed = true;
        }
    };
    let old = was.map(|w| w - n / 2);
    let fresh = old.is_none_or(|o| (o - corner).abs().max_element() > 24);
    *turn = (*turn + 1) % ROOFS;
    for z in 0..n {
        for x in 0..n {
            let p = corner + IVec2::new(x, z);
            // Две строки за кадр: выбитое окно или новая доска попадут на карту за секунду.
            let inside = old.is_some_and(|o| { let q = p - o; q.min_element() >= 0 && q.max_element() < n });
            if fresh || !inside || z == *turn as i32 {
                read(p.x, p.y);
            }
        }
    }
    if changed && let Some(mut i) = images.get_mut(&fabric.roofs) {
        i.data = Some(own.iter().flatten().flat_map(|v| v.to_le_bytes()).collect());
    }
}

/// Ближайшие фонарики и фары, их свет виден в тумане и на каплях.
pub fn lamps(spots: &Query<(&SpotLight, &GlobalTransform, &InheritedVisibility)>, me: Vec3) -> ([Lamp; LAMPS], usize) {
    let mut near: Vec<_> = spots.iter().filter(|s| s.2.get() && s.0.intensity > 0.0).map(|s| (s.1.translation().distance_squared(me), s)).filter(|s| s.0 < 90.0 * 90.0).collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    near.truncate(LAMPS);
    let mut out = [Lamp::default(); LAMPS];
    for (l, (_, (s, t, _))) in out.iter_mut().zip(&near) {
        let c = s.color.to_linear().to_vec3() * s.intensity / (4.0 * std::f32::consts::PI);
        *l = Lamp { at: t.translation().extend(s.range), way: t.forward().as_vec3().extend(s.outer_angle.cos()), color: c.extend(s.inner_angle.cos()) };
    }
    (out, near.len())
}

/// Готовит шум и карту при первом включении, раздаёт работу по кускам.
fn weave(
    mut commands: Commands,
    (q, still, time, phase): (Res<Quality>, Option<Res<Shots>>, Res<Time>, Res<State<Phase>>),
    (g, heaven, fabric): (Res<Gloom>, Res<Heaven>, Res<Fabric>),
    eye: Single<(Entity, &GlobalTransform, &DistanceFog, &mut Camera3d, Option<&mut Mist>), With<Eye>>,
    spots: Query<(&SpotLight, &GlobalTransform, &InheritedVisibility)>,
    mut images: ResMut<Assets<Image>>,
    mut vane: ResMut<Vane>,
    mut task: Local<Option<Task<Vec<u8>>>>,
    mut made: Local<bool>,
) {
    let (e, at, fog, mut lens, mist) = eye.into_inner();
    if !q.grand() || *phase.get() != Phase::Play {
        if mist.is_some() {
            commands.entity(e).remove::<Mist>();
        }
        return;
    }
    const N: usize = 128;
    if !*made && task.is_none() {
        if let Some(mut i) = images.get_mut(&fabric.clouds) {
            let s = i.sampler.clone();
            *i = blank(CHART, s);
        }
        *task = Some(AsyncComputeTaskPool::get().spawn(async { puffs(N) }));
    }
    if let Some(data) = task.as_mut().and_then(check_ready) {
        *task = None;
        *made = true;
        if let Some(mut i) = images.get_mut(&fabric.noise) {
            i.texture_descriptor.size = Extent3d { width: N as u32, height: N as u32, depth_or_array_layers: N as u32 };
            i.data = Some(data);
        }
    }
    let Some(mut m) = mist else {
        // Глубину кадра читает проход с лучами.
        lens.depth_texture_usages = Camera3dDepthTextureUsage::from(TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING);
        commands.entity(e).insert(Mist::default());
        return;
    };
    let now = time.elapsed_secs_wrapped();
    let still = still.is_some_and(|s| !s.moving() || !vane.ready);
    // Под водой туман ставит `water`, и лучей там нет.
    let (FogFalloff::Atmospheric { extinction: air, .. }, true) = (&fog.falloff, *made) else {
        (m.p, m.job) = (default(), 0);
        return;
    };
    let me = at.translation();
    let (lamps, count) = lamps(&spots, me);
    let edge = fog.color.to_linear().to_vec3();
    m.p = MistParams {
        air: Vec4::new(air.x * 0.35, air.y, air.z, fog.directional_light_exponent),
        more: Vec4::new(heaven.dust, now, g.rain, count as f32),
        rain: (edge * 0.85 + 0.004 + Vec3::new(0.30, 0.34, 0.42) * g.flash).extend(ROOFS as f32),
        wind: Vec4::new(1.6, 0.7, heaven.beams, 0.0),
        lamps,
    };

    // Облака: очередной кусок, а если небо сменилось рывком (снимок, загрузка) — вся карта сразу.
    let want = CloudParams { sun: heaven.toward.extend(0.0), air: Vec4::new(g.cloud, DRIFT.x * now, DRIFT.y * now, 0.0), job: UVec4::ZERO };
    if DONE.load(Relaxed) != vane.sent {
        return;
    }
    let jump = !vane.ready || (vane.shot.air.x - g.cloud).abs() > 0.2 || vane.shot.sun.distance(want.sun) > if still { 0.003 } else { 0.2 };
    let mut due = jump && !(vane.busy && vane.whole) && (still || !vane.ready || !vane.busy);
    if vane.busy && vane.row >= PARTS {
        // Слой готов: он приходит, прежний уходит, самый старый пойдёт под новый счёт. После рывка старые слои не нужны.
        let [a, b, c] = vane.order;
        vane.order = if vane.whole { [c, c, (c + 1) % 3] } else { [b, c, a] };
        if !vane.ready {
            // Снимок ждать не должен.
            vane.since = if still { now - 10.0 } else { now };
        }
        (vane.began, vane.ready, vane.busy) = (now, true, false);
    } else if !vane.busy && (now >= vane.began + FADE || now < vane.began) {
        due = true;
    }
    if due {
        // Одним куском — только пока показывать нечего: в игре вся карта разом заметно дёрнула бы кадр.
        let whole = jump && (still || !vane.ready);
        (vane.shot, vane.row, vane.busy, vane.whole) = (want, 0, true, whole);
        let k = vane.order[2] as usize;
        vane.taken[k] = now;
    }
    if vane.busy && vane.row < PARTS {
        // Вся карта сразу заняла бы видеокарту на полсекунды, и драйвер счёл бы её зависшей. Снимку нужно быстрее, чем игре.
        let n = if !vane.whole { 1 } else if still { 64 } else { 4 };
        m.cloud = CloudParams { job: UVec4::new(vane.order[2], vane.row / 2 * 8, vane.row % 2 * CHART / 2, CHART), ..vane.shot };
        m.parts = n;
        vane.row += n;
        vane.sent = vane.sent.wrapping_add(1).max(1);
        m.job = vane.sent;
    }
}

/// Половинные картинки прохода.
#[derive(Component)]
struct Half([CachedTexture; 2]);
#[derive(Component)]
struct Lines {
    march: CachedRenderPipelineId,
    blur: CachedRenderPipelineId,
    blend: CachedRenderPipelineId,
}
#[derive(Resource)]
struct Loom {
    views: MeshPipelineViewLayouts,
    own: BindGroupLayoutDescriptor,
    screen: FullscreenShader,
    mist: Handle<Shader>,
    cloud: BindGroupLayoutDescriptor,
    sky: CachedComputePipelineId,
}
fn init(mut commands: Commands, views: Res<MeshPipelineViewLayouts>, screen: Res<FullscreenShader>, server: Res<AssetServer>, cache: Res<PipelineCache>) {
    let own = BindGroupLayoutDescriptor::new(
        "воздух",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (uniform_buffer::<MistParams>(false), texture_depth_2d(), texture_3d(TextureSampleType::Float { filterable: true }), sampler(SamplerBindingType::Filtering), texture_2d(TextureSampleType::Float { filterable: false }), texture_2d(TextureSampleType::Float { filterable: false })),
        ),
    );
    let cloud = BindGroupLayoutDescriptor::new(
        "облака",
        &BindGroupLayoutEntries::sequential(ShaderStages::COMPUTE, (uniform_buffer::<CloudParams>(false), texture_3d(TextureSampleType::Float { filterable: true }), sampler(SamplerBindingType::Filtering), texture_storage_2d_array(TextureFormat::Rgba16Float, StorageTextureAccess::WriteOnly))),
    );
    let sky = cache.queue_compute_pipeline(ComputePipelineDescriptor { label: Some("облака".into()), layout: vec![cloud.clone()], shader: load_embedded_asset!(server.as_ref(), "shaders/clouds.wesl"), entry_point: Some("main".into()), ..default() });
    commands.insert_resource(Loom { views: views.clone(), own, screen: screen.clone(), mist: load_embedded_asset!(server.as_ref(), "shaders/mist.wesl"), cloud, sky });
}
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Key {
    view: MeshPipelineViewLayoutKey,
    /// Куда рисуем; None — половинная картинка.
    target: Option<TextureFormat>,
    blur: bool,
}
const INNER: TextureFormat = TextureFormat::Rgba16Float;
impl SpecializedRenderPipeline for Loom {
    type Key = Key;
    fn specialize(&self, k: Key) -> RenderPipelineDescriptor {
        let add = BlendComponent { src_factor: BlendFactor::One, dst_factor: BlendFactor::One, operation: BlendOperation::Add };
        let keep = BlendComponent { src_factor: BlendFactor::Zero, dst_factor: BlendFactor::One, operation: BlendOperation::Add };
        let entry = if k.target.is_some() { "blend" } else if k.blur { "blur" } else { "march" };
        RenderPipelineDescriptor {
            label: Some(format!("воздух {entry}").into()),
            layout: vec![self.views.get_view_layout(k.view).main_layout, self.own.clone()],
            vertex: self.screen.to_vertex_state(),
            fragment: Some(FragmentState {
                shader: self.mist.clone(),
                shader_defs: vec!["SHADOW_FILTER_METHOD_HARDWARE_2X2".into()],
                entry_point: Some(entry.into()),
                targets: vec![Some(ColorTargetState { format: k.target.unwrap_or(INNER), blend: k.target.map(|_| BlendState { color: add, alpha: keep }), write_mask: ColorWrites::ALL })],
                ..default()
            }),
            ..default()
        }
    }
}
fn prepare(mut commands: Commands, cache: Res<PipelineCache>, loom: Res<Loom>, mut lines: ResMut<SpecializedRenderPipelines<Loom>>, keys: Res<ViewKeyCache>, device: Res<RenderDevice>, mut textures: ResMut<TextureCache>, views: Query<(Entity, &ExtractedView, &ExtractedCamera), With<Mist>>) {
    for (e, view, camera) in &views {
        let (Some(key), Some(size)) = (keys.get(&view.retained_view_entity), camera.physical_viewport_size) else { continue };
        let key = Key { view: (*key).into(), target: None, blur: false };
        let mut make = |k| lines.specialize(&cache, &loom, k);
        let all = Lines { march: make(key), blur: make(Key { blur: true, ..key }), blend: make(Key { target: Some(view.target_format), ..key }) };
        let half = ["воздух 1", "воздух 2"].map(|label| {
            textures.get(&device, TextureDescriptor { label: Some(label), size: Extent3d { width: size.x.div_ceil(2), height: size.y.div_ceil(2), depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: TextureDimension::D2, format: INNER, usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING, view_formats: &[] })
        });
        commands.entity(e).insert((all, Half(half)));
    }
}

/// Кусок карты облаков, до того как небо нарисовано.
fn clouds(view: ViewQuery<&Mist>, loom: Res<Loom>, cache: Res<PipelineCache>, fabric: Res<Fabric>, images: Res<RenderAssets<GpuImage>>, (device, queue): (Res<RenderDevice>, Res<RenderQueue>), mut ctx: RenderContext) {
    let m = view.into_inner();
    if m.job == 0 || m.job == DONE.load(Relaxed) {
        return;
    }
    let (Some(line), Some(noise), Some(chart)) = (cache.get_compute_pipeline(loom.sky), images.get(&fabric.noise), images.get(&fabric.clouds)) else { return };
    if noise.texture_descriptor.size.width == 1 || chart.texture_descriptor.size.width != CHART {
        return;
    }
    let mut u = UniformBuffer::from(m.cloud);
    u.write_buffer(&device, &queue);
    let Some(u) = u.binding() else { return };
    let group = device.create_bind_group("облака", &cache.get_bind_group_layout(&loom.cloud), &BindGroupEntries::sequential((u, &noise.texture_view, &noise.sampler, &chart.texture_view)));
    let diagnostics = ctx.diagnostic_recorder();
    let diagnostics = diagnostics.as_deref();
    let mut pass = ctx.command_encoder().begin_compute_pass(&ComputePassDescriptor { label: Some("облака"), timestamp_writes: None });
    let span = diagnostics.pass_span(&mut pass, "clouds");
    pass.set_pipeline(line);
    pass.set_bind_group(0, &group, &[]);
    pass.dispatch_workgroups(CHART / 8 / if m.parts > 1 { 1 } else { 2 }, m.parts.div_ceil(2), 1);
    span.end(&mut pass);
    drop(pass);
    DONE.store(m.job, Relaxed);
}

/// Лучи в воздухе поверх готовой картинки.
fn glow(view: ViewQuery<(&Mist, &Lines, &Half, &ViewTarget, &ViewDepthStencilTexture, &MeshViewBindGroup)>, loom: Res<Loom>, cache: Res<PipelineCache>, fabric: Res<Fabric>, images: Res<RenderAssets<GpuImage>>, (device, queue): (Res<RenderDevice>, Res<RenderQueue>), mut ctx: RenderContext) {
    let (m, lines, half, target, depth, group) = view.into_inner();
    if m.p.rain.w == 0.0 {
        return;
    }
    let (Some(march), Some(blur), Some(blend), Some(noise), Some(roofs), Some(depth)) = (cache.get_render_pipeline(lines.march), cache.get_render_pipeline(lines.blur), cache.get_render_pipeline(lines.blend), images.get(&fabric.noise), images.get(&fabric.roofs), depth.attachment.depth_stencil_views().depth_only_view()) else { return };
    let mut u = UniformBuffer::from(m.p);
    u.write_buffer(&device, &queue);
    let Some(u) = u.binding() else { return };
    let layout = cache.get_bind_group_layout(&loom.own);
    let diagnostics = ctx.diagnostic_recorder();
    let diagnostics = diagnostics.as_deref();
    let [a, b] = &half.0;
    for (line, to, from, name) in [(march, &a.default_view, &b.default_view, "air_march"), (blur, &b.default_view, &a.default_view, "air_blur"), (blend, target.main_texture_view(), &b.default_view, "air_blend")] {
        let own = device.create_bind_group("воздух", &layout, &BindGroupEntries::sequential((u.clone(), depth, &noise.texture_view, &noise.sampler, &roofs.texture_view, from)));
        let load = if name == "air_blend" { LoadOp::Load } else { LoadOp::Clear(default()) };
        let mut pass = ctx.begin_tracked_render_pass(RenderPassDescriptor { label: Some(name), color_attachments: &[Some(RenderPassColorAttachment { view: to, depth_slice: None, resolve_target: None, ops: Operations { load, store: StoreOp::Store } })], depth_stencil_attachment: None, timestamp_writes: None, occlusion_query_set: None, multiview_mask: None });
        let span = diagnostics.pass_span(&mut pass, name);
        pass.set_render_pipeline(line);
        pass.set_bind_group(0, &group.main, &group.main_offsets);
        pass.set_bind_group(1, &own, &[]);
        pass.draw(0..3, 0..1);
        span.end(&mut pass);
    }
}

pub fn plugin(app: &mut App) {
    // Телефону этот набор недоступен.
    if crate::canvas::phone() {
        app.init_resource::<Vane>().insert_resource(Fabric { noise: default(), clouds: default(), roofs: default() });
        return;
    }
    embedded_asset!(app, "shaders/mist.wesl");
    embedded_asset!(app, "shaders/clouds.wesl");
    app.insert_resource(Vane { order: [0, 1, 2], ..default() })
        .add_plugins((ExtractComponentPlugin::<Mist>::default(), ExtractResourcePlugin::<Fabric>::default()))
        .add_systems(Startup, setup)
        .add_systems(PreUpdate, patch)
        .add_systems(Update, thatch.after(Painted).run_if(in_state(Phase::Play)))
        .add_systems(PostUpdate, weave.after(TransformSystems::Propagate));
    let Some(r) = app.get_sub_app_mut(RenderApp) else { return };
    r.init_resource::<SpecializedRenderPipelines<Loom>>()
        .add_systems(RenderStartup, init.after(MeshPipelineSystems))
        .add_systems(Render, prepare.in_set(RenderSystems::PrepareResources))
        .add_systems(Core3d, (clouds.before(Core3dSystems::Prepass), glow.after(Core3dSystems::MainPass).before(Core3dSystems::EarlyPostProcess)));
}
