//! Дождь, гроза и туман на экране и на слух. Погоду ведёт партия, здесь её только показывают.
use crate::{
    Phase,
    echo::{Clip, RATE, Room, Wall, pack},
    effects::News,
    look::{BlockMaterial, Looks},
    player::Eye,
    quality::Quality,
    session::Session,
    settings::{Group, Settings},
    shot::Shots,
};
use bevy::{
    asset::RenderAssetUsages,
    audio::{AudioSinkPlayback, PlaybackMode, SpatialScale, Volume},
    camera::visibility::NoFrustumCulling,
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::{Indices, PrimitiveTopology, VertexAttributeValues},
    prelude::*,
};
use std::f32::consts::TAU;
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
struct Peals([[Handle<Clip>; 2]; 3]);

/// Верх самого высокого блока в столбце, который останавливает каплю.
pub fn floor(w: &World, x: i32, z: i32) -> f32 {
    let col = w.column(x, z);
    (0..NY as usize).rev().find(|y| sim::sheds(col[*y]) || col[*y] == B::Water).map_or(0.0, |y| y as f32 + 1.0 - if col[y] == B::Water { crate::shore::SUNK } else { 0.0 })
}

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>, mut clips: ResMut<Assets<Clip>>) {
    let most = DROPS[1];
    let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0f32; 3]; most * 4])
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0f32, 1.0, 0.0]; most * 4])
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[1.0f32; 4]; most * 4])
        .with_inserted_indices(Indices::U32((0..most as u32).flat_map(|k| [0, 1, 2, 2, 1, 3].map(|i| k * 4 + i)).collect()));
    let look = StandardMaterial { base_color: Color::NONE, alpha_mode: AlphaMode::Blend, unlit: true, cull_mode: None, fog_enabled: false, ..default() };
    commands.spawn((Shower { drops: vec![], r: Rng::new(8) }, Mesh3d(meshes.add(mesh)), MeshMaterial3d(mats.add(look)), Transform::default(), Visibility::Hidden, NoFrustumCulling, NotShadowCaster, NotShadowReceiver));

    let mut add = |s: &[f32]| clips.add(Clip { s: pack(s), wall: None, room: Room::OPEN });
    let hiss = patter();
    for inside in [false, true] {
        let s = if inside { add(&behind(&hiss)) } else { add(&hiss) };
        commands.spawn((Patter { inside, now: 0.0 }, AudioPlayer(s), PlaybackSettings { mode: PlaybackMode::Loop, volume: Volume::SILENT, ..default() }));
    }
    commands.insert_resource(Peals([0, 1, 2].map(|k| {
        let s = thunder(k);
        [add(&s), add(&behind(&s))]
    })));
}

fn loudest(mut s: Vec<f32>) -> Vec<f32> {
    let peak = s.iter().fold(1e-6f32, |a, v| a.max(v.abs()));
    s.iter_mut().for_each(|v| *v *= 0.9 / peak);
    s
}
/// То же из-под крыши: одни низы, зато громкость прежняя.
fn behind(s: &[f32]) -> Vec<f32> {
    let mut w = Wall::new(420.0);
    loudest(s.iter().map(|v| w.step(*v)).collect())
}
/// Сглаживание: пропускает то, что ниже частоты f.
fn low(was: &mut f32, v: f32, f: f32) -> f32 {
    *was += (v - *was) * (TAU * f / RATE as f32).min(1.0);
    *was
}

/// Шум дождя петлёй: ровный шелест и редкие близкие капли.
fn patter() -> Vec<f32> {
    let (n, fade) = (RATE as usize * 6, RATE as usize / 2);
    let mut r = Rng::new(31);
    let (mut a, mut b, mut c) = (0.0, 0.0, 0.0);
    let mut out: Vec<f32> = (0..n + fade)
        .map(|_| {
            let v = low(&mut a, r.f() * 2.0 - 1.0, 5200.0);
            let body = low(&mut b, v, 700.0);
            (v - body) * 0.5 + low(&mut c, body, 380.0) * 1.1
        })
        .collect();
    for _ in 0..420 {
        // Капля о железо или лист: короткий глухой щелчок.
        let (at, f, k) = (r.range(0, n as i32) as usize, 900.0 + r.f() * 2600.0, 0.10 + r.f().powi(3) * 0.5);
        for i in 0..RATE as usize / 60 {
            let t = i as f32 / RATE as f32;
            out[at + i] += (TAU * f * t).sin() * (-t * 330.0).exp() * k;
        }
    }
    // Концы петли накладываются друг на друга, шва не слышно.
    loudest((0..n).map(|i| if i < fade { let k = i as f32 / fade as f32; out[i] * k.sqrt() + out[n + i] * (1.0 - k).sqrt() } else { out[i] }).collect())
}

/// Гром вдали: треск не доходит, накаты долгие и глухие.
fn far(r: &mut Rng) -> Vec<f32> {
    let waves: Vec<[f32; 4]> = (0..9).map(|k| [k as f32 * 0.85 + r.f() * 0.7, 0.35 + r.f() * 0.65, 0.7 + r.f() * 0.9, 0.25 + r.f() * 0.5]).collect();
    let (mut a, mut b, mut c) = (0.0, 0.0, 0.0);
    let long = 11.0;
    (0..(RATE as f32 * long) as usize)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            // Каждый накат сначала нарастает: звук идёт от всей длины молнии, а не из одной точки.
            let roar: f32 = waves.iter().filter(|w| t > w[0]).map(|w| ((t - w[0]) / w[3]).min(1.0).powi(2) * (-(t - w[0]) * w[2]).exp() * w[1]).sum();
            let x = low(&mut a, r.f() * 2.0 - 1.0, 210.0 - 9.0 * t);
            let deep = low(&mut b, x, 95.0);
            (low(&mut c, deep, 60.0) * 2.4 + deep) * roar * ((long - t) / 3.0).min(1.0)
        })
        .collect()
}
/// Гром рядом: воздух рвётся, потом удар низов, дома возвращают его эхом, и он уходит раскатом.
fn close(r: &mut Rng) -> Vec<f32> {
    let n = RATE as usize * 8;
    let at = |t: f32| (t * RATE as f32) as usize;
    let mut dry = vec![0.0f32; n];
    // Щелчки всё гуще и громче до самого удара.
    let hit = 0.20 + r.f() * 0.12;
    for k in 0..26 {
        let k = k as f32 / 26.0;
        let (from, power, die, tone) = (at(hit * (1.0 - (1.0 - k).powf(1.6)) + r.f() * 0.012), 0.25 + 0.55 * k * r.f().sqrt(), 110.0 + r.f() * 160.0, 1100.0 + r.f() * 2600.0);
        let (mut a, mut b) = (0.0, 0.0);
        for i in 0..at(0.045) {
            let v = low(&mut a, r.f() * 2.0 - 1.0, tone);
            dry[from + i] += (v - low(&mut b, v, 420.0)) * power * (-(i as f32 / RATE as f32) * die).exp() * 2.6;
        }
    }
    // Удар: шум на всех частотах и толчок, который сползает с 92 до 34 Гц.
    let (mut a, mut b, mut turn) = (0.0, 0.0, 0.0);
    for i in 0..n - at(hit) {
        let t = i as f32 / RATE as f32;
        turn += (34.0 + 58.0 * (-t * 5.5).exp()) / RATE as f32;
        let rise = (t / 0.004).min(1.0);
        let bang = low(&mut a, r.f() * 2.0 - 1.0, 300.0 + 2600.0 * (-t * 16.0).exp());
        let roll = low(&mut b, bang, 140.0) * (-t * 0.75).exp() * (1.6 + (t * 7.3).sin() * (t * 3.1 + 1.0).sin()) * 2.6;
        dry[at(hit) + i] += rise * (bang * (-t * 6.5).exp() * 1.9 + (TAU * turn).sin() * (-t * 2.3).exp() * 1.25 + roll);
    }
    // Эхо от домов: каждое глуше прежнего.
    let mut out = dry.clone();
    for (wait, gain, tone) in [(0.31, 0.42, 1300.0), (0.58, 0.34, 800.0), (0.97, 0.27, 480.0), (1.52, 0.20, 300.0)] {
        let (from, mut a) = (at(wait + r.f() * 0.06), 0.0);
        for i in from..n {
            out[i] += low(&mut a, dry[i - from], tone) * gain;
        }
    }
    // Пики мягко прижаты: удар плотный, а не один щелчок в тишине.
    out.iter().enumerate().map(|(i, v)| (v * 1.15).tanh() * ((n - i) as f32 / RATE as f32 / 2.5).min(1.0)).collect()
}
fn thunder(take: usize) -> Vec<f32> {
    let r = &mut Rng::new(90 + take as u64);
    loudest(if take == 2 { far(r) } else { close(r) })
}

/// Погода из партии, отсвет молнии и то, как намокла улица.
pub fn follow(mut commands: Commands, (s, film, q): (Res<Session>, Res<crate::finale::Film>, Res<Quality>), news: Res<News>, time: Res<Time>, still: Option<Res<Shots>>, eye: Single<&Transform, With<Eye>>, looks: Option<Res<Looks>>, mut mats: ResMut<Assets<BlockMaterial>>, mut g: ResMut<Gloom>) {
    // Самолёт уходит под чистым небом, на нём только редкие облака.
    let (dt, air) = (time.delta_secs(), if film.own_sky { sim::Air::default() } else { s.now().air });
    let was = (g.wet, g.gloom, g.rain);
    (g.cloud, g.rain, g.fog) = (air.cloud, air.rain, air.fog);
    g.gloom = air.cloud.max(air.fog);
    // На снимке улица сразу такая, какой станет.
    g.wet = if still.is_some() { (air.rain * 2.0).min(1.0) } else if air.rain > 0.0 { (g.wet + dt / 45.0 * air.rain).min(1.0) } else { (g.wet - dt / 240.0).max(0.0) };
    let step = |v: (f32, f32, f32)| <[f32; 3]>::from(v).map(|v| (v * 24.0).round() / 24.0);
    let now = step((g.wet, g.gloom, g.rain));
    if let Some(looks) = looks.filter(|l| step(was) != now || l.is_changed()) {
        for h in [&looks.solid, &looks.cut, &looks.clear] {
            if let Some(mut m) = mats.get_mut(h) {
                m.extension.weather(now[0], now[1], now[2]);
            }
        }
    }
    // Снимок застаёт молнию в самом начале.
    g.since = if still.is_none() { g.since + dt } else if air.cloud > 0.0 { g.since } else { 9.0 };
    for &(_, at) in news.0.iter().filter(|f| f.0 == Fx::Thunder) {
        let way = Vec3::from(at) - eye.translation;
        let d = way.length();
        (g.since, g.from) = (0.0, (way.with_y(d * 0.8 + 40.0)).normalize());
        // Вблизи гром трещит и бьёт, издалека только катится.
        let k = if d > FAR { 2 } else { at[0].to_bits() as usize % 2 };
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
    // На «Предельном» капли ставит видеокарта, см. `storm`.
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
fn hear(mut commands: Commands, s: Option<Res<Session>>, eye: Single<&Transform, With<Eye>>, set: Res<Settings>, time: Res<Time<Real>>, peals: Res<Peals>, mut loops: Query<(&mut Patter, &mut AudioSink)>, mut rolls: Query<(Entity, &mut Roll)>) {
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
            if r.wait <= 0.0 && volume > 0.0 {
                let kind = PlaybackSettings { mode: PlaybackMode::Once, volume: Volume::Linear(r.loud * volume * if roof > 0.0 { 0.75 } else { 1.0 }), spatial: true, spatial_scale: Some(SpatialScale::new(0.1)), ..default() };
                commands.entity(e).insert((AudioPlayer(peals.0[r.take][usize::from(roof > 0.0)].clone()), kind, Transform::from_translation(me + r.side * 8.0)));
            }
        } else {
            r.left -= dt;
            if r.left <= 0.0 {
                commands.entity(e).despawn();
            }
        }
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
        .add_systems(Update, hear);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Звуки не срываются в хрип и не пустые, петля сходится концами.
    #[test]
    fn weather_sounds_are_sane() {
        for s in [patter(), thunder(0), thunder(1), thunder(2)] {
            let mean = (s.iter().map(|v| v * v).sum::<f32>() / s.len() as f32).sqrt();
            assert!(s.iter().all(|v| v.is_finite() && v.abs() <= 0.91) && (0.03..0.5).contains(&mean), "{mean}");
        }
        let s = patter();
        let jump = s.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
        assert!((s[0] - s[s.len() - 1]).abs() <= jump);
        // Гром низкий: выше 1 кГц в нём почти ничего нет.
        let power = |s: &[f32]| s.iter().map(|v| v * v).sum::<f32>();
        let above = |s: &[f32], f: f32| {
            let mut a = 0.0;
            s.iter().map(|v| (v - low(&mut a, *v, f)).powi(2)).sum::<f32>() / power(s)
        };
        let (near, far) = (thunder(0), thunder(2));
        assert!(above(&near, 1000.0) < 0.12 && above(&far, 1000.0) < 0.02, "{} {}", above(&near, 1000.0), above(&far, 1000.0));
        // Вблизи сначала треск, а удар приходит за первые полсекунды и держится на низах; вдали всё нарастает и дольше.
        let sec = |s: &[f32], a: f32, b: f32| power(&s[(a * RATE as f32) as usize..(b * RATE as f32) as usize]) / power(s);
        assert!(above(&near[..RATE as usize / 6], 1000.0) > 0.12 && above(&near, 150.0) < 0.55, "{} {}", above(&near[..RATE as usize / 6], 1000.0), above(&near, 150.0));
        assert!(sec(&near, 0.0, 1.0) > 0.4 && sec(&far, 0.0, 1.0) < 0.2 && far.len() > near.len(), "{} {}", sec(&near, 0.0, 1.0), sec(&far, 0.0, 1.0));
    }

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
        assert!(!sim::open_sky(&w, [300, 9, 300]) && sim::open_sky(&w, [300, 21, 300]));
    }
}
