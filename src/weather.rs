//! Дождь, гроза и туман на экране и на слух. Погоду ведёт партия, здесь её только показывают.
use crate::{
    Phase,
    echo::{Clip, Room},
    effects::News,
    look::Looks,
    player::Eye,
    quality::Quality,
    session::Session,
    settings::{Group, Settings},
    shot::Shots,
    tape,
};
use bevy::{
    asset::RenderAssetUsages,
    audio::{AudioSinkPlayback, PlaybackMode, SpatialScale, Volume},
    camera::visibility::NoFrustumCulling,
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::{Indices, PrimitiveTopology, VertexAttributeValues},
    prelude::*,
    render::{
        Extract, ExtractSchedule, Render, RenderApp, RenderSystems,
        render_asset::RenderAssets,
        render_resource::{Extent3d, TexelCopyBufferLayout},
        renderer::RenderQueue,
        texture::GpuImage,
    },
    tasks::futures::check_ready,
};
use std::{f32::consts::TAU, sync::Arc};
use world::{B, Fx, NY, Rng, World};

/// Небо и туман этого кадра уже посчитаны.
#[derive(SystemSet, Clone, PartialEq, Eq, Hash, Debug)]
pub struct Painted;

/// Погода для неба, тумана и мостовой.
#[derive(Resource, Default)]
pub struct Gloom {
    pub cloud: f32,
    pub rain: f32,
    pub fog: f32,
    /// Мостовая и крыши намокают быстро, сохнут медленно.
    pub wet: f32,
    /// Насколько закрыто небо, тучами или туманом.
    pub gloom: f32,
    /// Отсвет молнии, 0..1, и откуда она светит.
    pub flash: f32,
    pub from: Vec3,
    /// Зарница за горизонтом: откуда и насколько ярко.
    pub sheet: Vec4,
    /// Секунд с последней молнии.
    pub since: f32,
}

/// Сколько капель вокруг игрока в ливень: на слабых настройках и на прочих.
const DROPS: [usize; 2] = [240, 1000];
/// Дальше стольких метров капель нет: там дождь виден туманом.
const REACH: [f32; 2] = [9.0, 15.0];
/// Скорость падения и снос ветром, м/с.
const FALL: f32 = 13.0;
pub const WIND: Vec2 = Vec2::new(1.6, 0.7);
/// Капля начинает падать на столько выше глаз.
const ABOVE: f32 = 9.0;
/// Дальше стольких метров треска молнии не слышно.
const FAR: f32 = 190.0;
/// Секунд виден всплеск.
const SPLASH: f32 = 0.11;

#[derive(Clone, Copy)]
struct Drop {
    p: Vec3,
    /// Высота того, на что она упадёт.
    floor: f32,
    long: f32,
    /// Сколько ещё виден всплеск. Меньше нуля — капля летит.
    splash: f32,
}
#[derive(Component)]
struct Shower {
    drops: Vec<Drop>,
    r: Rng,
}

/// Раскат грома: сколько ждать, пока звук дойдёт, и сколько потом хранить.
#[derive(Component)]
struct Roll {
    wait: f32,
    left: f32,
    loud: f32,
    /// С какой стороны.
    side: Vec3,
    take: usize,
}
/// Шум дождя: на улице и из-под крыши.
#[derive(Component)]
struct Patter {
    inside: bool,
    now: f32,
}
#[derive(Resource)]
struct Peals {
    coming: Option<tape::Coming>,
    /// Сначала `NEAR` близких ударов, за ними раскаты издалека.
    all: Vec<Arc<[i16]>>,
}
const NEAR: usize = 4;

/// Верх самого высокого блока в столбце, который останавливает каплю.
pub fn floor(w: &World, x: i32, z: i32) -> f32 {
    // За краем карты города нет. Туда вылетает камера финальной сцены.
    if !world::inside([x, 0, z]) {
        return 0.0;
    }
    let col = w.column(x, z);
    (0..NY as usize).rev().find(|y| sim::sheds(col[*y]) || col[*y] == B::Water).map_or(0.0, |y| y as f32 + 1.0 - if col[y] == B::Water { crate::shore::SUNK } else { 0.0 })
}

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>) {
    let most = DROPS[1];
    let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0f32; 3]; most * 4])
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0f32, 1.0, 0.0]; most * 4])
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[1.0f32; 4]; most * 4])
        .with_inserted_indices(Indices::U32((0..most as u32).flat_map(|k| [0, 1, 2, 2, 1, 3].map(|i| k * 4 + i)).collect()));
    let look = StandardMaterial { base_color: Color::NONE, alpha_mode: AlphaMode::Blend, unlit: true, cull_mode: None, fog_enabled: false, ..default() };
    commands.spawn((Shower { drops: vec![], r: Rng::new(8) }, Mesh3d(meshes.add(mesh)), MeshMaterial3d(mats.add(look)), Transform::default(), Visibility::Hidden, NoFrustumCulling, NotShadowCaster, NotShadowReceiver));

    commands.insert_resource(Peals { coming: Some(tape::fetch(&["rain", "roof", "peal", "rumble"])), all: vec![] });
}

/// Записи готовы: дождь запускается сразу и молчит, пока не пойдёт.
fn load(mut commands: Commands, mut peals: ResMut<Peals>, mut clips: ResMut<Assets<Clip>>) {
    let Some(all) = peals.coming.as_mut().and_then(check_ready) else { return };
    peals.coming = None;
    let mut all = all.into_iter();
    for inside in [false, true] {
        let s = all.next().expect("дождь")[0].clone();
        commands.spawn((Patter { inside, now: 0.0 }, AudioPlayer(clips.add(Clip { s, wall: None, room: Room::OPEN })), PlaybackSettings { mode: PlaybackMode::Loop, volume: Volume::SILENT, ..default() }));
    }
    peals.all = all.flatten().collect();
}

/// Погода из партии, отсвет молнии и то, как намокла улица.
pub fn follow(mut commands: Commands, (s, film, q): (Res<Session>, Res<crate::finale::Film>, Res<Quality>), news: Res<News>, time: Res<Time>, still: Option<Res<Shots>>, eye: Single<&Transform, With<Eye>>, mut g: ResMut<Gloom>) {
    // Самолёт уходит под чистым небом, на нём только редкие облака.
    let (dt, air) = (time.delta_secs(), if film.own_sky { sim::Air::default() } else { s.now().air });
    let still = still.is_some_and(|s| !s.moving());
    (g.cloud, g.rain, g.fog) = (air.cloud, air.rain, air.fog);
    g.gloom = air.cloud.max(air.fog);
    // На снимке улица сразу такая, какой станет.
    g.wet = if still { (air.rain * 2.0).min(1.0) } else if air.rain > 0.0 { (g.wet + dt / 45.0 * air.rain).min(1.0) } else { (g.wet - dt / 240.0).max(0.0) };
    // Снимок застаёт молнию в самом начале.
    g.since = if !still { g.since + dt } else if air.cloud > 0.0 { g.since } else { 9.0 };
    for &(_, at) in news.0.iter().filter(|f| f.0 == Fx::Thunder) {
        let way = Vec3::from(at) - eye.translation;
        let d = way.length();
        (g.since, g.from) = (0.0, (way.with_y(d * 0.8 + 40.0)).normalize());
        // Вблизи гром трещит и бьёт, издалека только катится.
        let dice = (at[0].to_bits() >> 3) as usize;
        let k = if d > FAR { NEAR + dice % 3 } else { dice % NEAR };
        commands.spawn((Roll { wait: d / 340.0, left: 14.0, loud: (1.15 - d / 420.0).clamp(0.4, 1.0), side: way.with_y(0.0).normalize_or(Vec3::X), take: k }, Transform::default()));
    }
    // Вспышка гаснет за треть секунды, один раз слабее повторяется.
    let glow = |t: f32| if t < 0.0 { 0.0 } else { (-t * 11.0).exp() };
    g.flash = if g.since > 1.5 { 0.0 } else if q.grand() { crate::storm::strokes(g.since) } else { glow(g.since).max(0.55 * glow(g.since - 0.38)) };
}

/// Капли: каждая падает до крыши или земли под собой, поэтому под навесом и в комнате сухо, а за окном льёт.
fn rain(s: Res<Session>, g: Res<Gloom>, q: Res<Quality>, time: Res<Time>, eye: Single<(&Transform, &DistanceFog), With<Eye>>, mut shower: Single<(&mut Shower, &Mesh3d, &MeshMaterial3d<StandardMaterial>, &mut Transform, &mut Visibility), Without<Eye>>, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>) {
    let (shower, mesh, look, at, seen) = &mut *shower;
    let rich = usize::from(q.rich());
    // На «Ультра» капли ставит видеокарта, см. `storm`.
    let n = if q.grand() { 0 } else { (DROPS[rich] as f32 * g.rain) as usize };
    if n == 0 {
        seen.set_if_neq(Visibility::Hidden);
        shower.drops.clear();
        return;
    }
    seen.set_if_neq(Visibility::Visible);
    let (me, w) = (eye.0.translation, s.world());
    let (dt, reach) = (time.delta_secs().min(0.05), REACH[rich]);
    let Shower { drops, r } = &mut **shower;
    let place = |r: &mut Rng, y: f32| {
        // Ближе к глазам гуще: дальние капли тоньше точки экрана.
        let (a, d) = (r.f() * TAU, 1.3 + r.f().powf(0.7) * reach);
        let p = Vec3::new(me.x + a.cos() * d, y, me.z + a.sin() * d);
        Drop { p, floor: floor(w, p.x.floor() as i32, p.z.floor() as i32), long: 0.35 + r.f() * 0.4, splash: -1.0 }
    };
    let top = me.y + ABOVE;
    while drops.len() < n {
        let y = top - r.f() * ABOVE * 2.0;
        drops.push(place(r, y));
    }
    drops.truncate(n);
    let step = Vec3::new(WIND.x, -FALL, WIND.y);
    let slant = step.normalize();
    for d in drops.iter_mut() {
        if d.splash > 0.0 {
            d.splash -= dt;
            if d.splash <= 0.0 {
                let y = top - r.f() * 1.5;
                *d = place(r, y);
            }
        } else {
            d.p += step * dt;
            if d.p.y <= d.floor {
                (d.p.y, d.splash) = (d.floor + 0.015, SPLASH);
            } else if d.p.y < me.y - ABOVE || d.p.xz().distance_squared(me.xz()) > (reach + 3.0) * (reach + 3.0) {
                let y = top - r.f() * 1.5;
                *d = place(r, y);
            }
        }
    }
    let Some(mut mesh) = meshes.get_mut(&mesh.0) else { return };
    at.translation = me;
    let quads = drops.iter().map(|d| {
        let p = d.p - me;
        if d.splash > 0.0 {
            let k = 1.0 - d.splash / SPLASH;
            let e = 0.03 + 0.07 * k;
            // Капля, залетевшая под крышу вместе с ветром, не видна.
            return ([p + Vec3::new(-e, 0.0, -e), p + Vec3::new(e, 0.0, -e), p + Vec3::new(-e, 0.0, e), p + Vec3::new(e, 0.0, e)], [0.8 * (1.0 - k); 2]);
        }
        let side = slant.cross(p).normalize_or(Vec3::X) * (0.004 + p.length() * 0.0008);
        let tail = p - slant * d.long;
        // Перед самыми глазами капля была бы полосой в полэкрана.
        ([p - side, p + side, tail - side, tail + side], [((p.length() - 0.7) / 1.2).clamp(0.0, 1.0), 0.0])
    });
    let mut points = vec![[0.0f32; 3]; DROPS[1] * 4];
    let mut colors = vec![[0.0f32; 4]; DROPS[1] * 4];
    for (k, (q, a)) in quads.enumerate() {
        for i in 0..4 {
            points[k * 4 + i] = q[i].into();
            colors[k * 4 + i] = [1.0, 1.0, 1.0, a[i / 2]];
        }
    }
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, VertexAttributeValues::Float32x3(points));
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, VertexAttributeValues::Float32x4(colors));
    // Капля светится небом; ночью её видно в луче фонарика и при молнии.
    let lamp = if s.now().people[s.me()].light { 0.05 } else { 0.0 };
    if let Some(mut m) = mats.get_mut(&look.0) {
        let c = eye.1.color.to_linear().to_vec3() * 1.45 + 0.008 + lamp + g.flash * 0.5;
        m.base_color = Color::linear_rgba(c.x, c.y, c.z, 0.5);
    }
}

/// Шум дождя и гром. Под крышей дождь глухой, в подвале его нет.
fn hear(mut commands: Commands, s: Option<Res<Session>>, eye: Single<&Transform, With<Eye>>, set: Res<Settings>, time: Res<Time<Real>>, peals: Res<Peals>, mut clips: ResMut<Assets<Clip>>, mut loops: Query<(&mut Patter, &mut AudioSink)>, mut rolls: Query<(Entity, &mut Roll)>) {
    let dt = time.delta_secs();
    let me = eye.translation;
    let above = |s: &Session| (floor(s.world(), me.x.floor() as i32, me.z.floor() as i32) - me.y).max(0.0);
    let (rain, roof) = s.as_ref().map_or((0.0, 0.0), |s| (s.now().air.rain, above(s)));
    let volume = set.volume(Group::Air);
    for (mut p, mut sink) in &mut loops {
        // Чем больше этажей над головой, тем тише.
        let to = rain.sqrt() * match (roof > 0.0, p.inside) {
            (false, false) => 0.34,
            (true, true) => 0.30 * (1.0 - roof / 16.0).clamp(0.12, 1.0) * if me.y < world::G as f32 + 1.0 { 0.0 } else { 1.0 },
            _ => 0.0,
        };
        p.now += (to - p.now) * (1.0 - (-4.0 * dt).exp());
        sink.set_volume(Volume::Linear(p.now * volume));
    }
    for (e, mut r) in &mut rolls {
        if r.wait > 0.0 {
            r.wait -= dt;
            if r.wait <= 0.0 && volume > 0.0 && let Some(s) = peals.all.get(r.take) {
                let kind = PlaybackSettings { mode: PlaybackMode::Once, volume: Volume::Linear(r.loud * volume * if roof > 0.0 { 0.75 } else { 1.0 }), spatial: true, spatial_scale: Some(SpatialScale::new(0.1)), ..default() };
                commands.entity(e).insert((AudioPlayer(clips.add(Clip { s: s.clone(), wall: (roof > 0.0).then_some(700.0), room: Room::OPEN })), kind, Transform::from_translation(me + r.side * 8.0)));
            }
        } else {
            r.left -= dt;
            if r.left <= 0.0 {
                commands.entity(e).despawn();
            }
        }
    }
}

/// Погода для блоков, когда у набора нет лучей: таблица `facts` тогда из одной точки, она здесь и лежит. С лучами её пишет `trace`.
#[derive(Resource)]
struct Slate(Handle<Image>, Vec4);
fn pull(mut commands: Commands, g: Extract<Res<Gloom>>, looks: Extract<Option<Res<Looks>>>) {
    if let Some(l) = looks.as_ref() {
        commands.insert_resource(Slate(l.blank[1].clone(), Vec4::new(g.wet, g.gloom, g.rain, 0.0)));
    }
}
fn send(slate: Option<Res<Slate>>, images: Res<RenderAssets<GpuImage>>, queue: Res<RenderQueue>) {
    if let Some((s, to)) = slate.and_then(|s| images.get(&s.0).map(|i| (s.1, i))) {
        let data: Vec<u8> = s.to_array().into_iter().flat_map(f32::to_le_bytes).collect();
        queue.write_texture(to.texture.as_image_copy(), &data, TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(16), rows_per_image: None }, Extent3d { width: 1, height: 1, depth_or_array_layers: 1 });
    }
}

fn leave(mut commands: Commands, mut g: ResMut<Gloom>, rolls: Query<Entity, With<Roll>>, mut shower: Single<&mut Visibility, With<Shower>>) {
    *g = Gloom { since: 9.0, ..default() };
    **shower = Visibility::Hidden;
    rolls.iter().for_each(|e| commands.entity(e).despawn());
}

pub fn plugin(app: &mut App) {
    app.insert_resource(Gloom { since: 9.0, ..default() })
        .add_systems(Startup, setup)
        .add_systems(OnExit(Phase::Play), leave)
        .add_systems(Update, (follow.after(crate::effects::drain).before(Painted), rain.after(Painted)).chain().after(crate::player::camera).run_if(in_state(Phase::Play)))
        .add_systems(Update, (hear, load.run_if(|p: Res<Peals>| p.coming.is_some())));
    if let Some(r) = app.get_sub_app_mut(RenderApp) {
        r.add_systems(ExtractSchedule, pull).add_systems(Render, send.in_set(RenderSystems::PrepareResources));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Капля останавливается на крыше, а не на полу под ней; забор её не держит.
    #[test]
    fn rain_stops_at_roofs() {
        let g = sim::Game::new(3);
        let mut w = g.c.w.clone();
        for y in 1..NY {
            w.set([300, y, 300], if y < 9 { B::Concrete } else { B::Air });
        }
        assert_eq!(floor(&w, 300, 300), 9.0);
        w.set([300, 9, 300], B::Fence);
        assert_eq!(floor(&w, 300, 300), 9.0);
        w.set([300, 20, 300], B::Glass);
        assert_eq!(floor(&w, 300, 300), 21.0);
        assert_eq!([floor(&w, -40, 300), floor(&w, 300, world::NZ + 40)], [0.0; 2], "камера за краем карты");
        assert!(!sim::open_sky(&w, [300, 9, 300]) && sim::open_sky(&w, [300, 21, 300]));
    }
}
