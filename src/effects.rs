//! Вспышки, искры, огонь, дым, осколки и свет по событиям партии.
use crate::{Phase, hands::Moves, player::Eye, session::Session};
use bevy::{
    asset::RenderAssetUsages,
    light::NotShadowCaster,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use std::f32::consts::TAU;
use world::{B, Fx, Rng, V3, cell};

/// События за кадр: их читают и звук, и вспышки, поэтому забирает их одна система.
#[derive(Resource, Default)]
pub struct News(pub Vec<(Fx, V3)>);

pub fn drain(mut s: ResMut<Session>, mut n: ResMut<News>) {
    n.0 = s.take_fx();
}

/// Из чего кубик.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Stuff {
    Flame,
    Ember,
    Smoke,
    Blood,
    Shard,
    Chip,
    /// Пыль и крошка того, во что попали: камень, земля, дерево.
    Dust,
    Grit,
    Brass,
}
const STUFF: [Stuff; 9] = [Stuff::Flame, Stuff::Ember, Stuff::Smoke, Stuff::Blood, Stuff::Shard, Stuff::Chip, Stuff::Dust, Stuff::Grit, Stuff::Brass];

/// Летящий кубик.
#[derive(Component)]
struct Mote {
    v: Vec3,
    /// Тянет вниз, у пламени и дыма вверх.
    fall: f32,
    t: f32,
    life: f32,
    size: f32,
    /// Во сколько раз вырастет к концу; у огня и осколков меньше единицы.
    grow: f32,
    /// Дым всегда повёрнут к глазам и к концу тает.
    smoke: bool,
    /// Кувырок, радиан в секунду.
    spin: Vec3,
}
/// Вспышка у дула живёт два-три кадра.
#[derive(Component)]
struct Star(f32);
/// Гаснущий свет.
#[derive(Component)]
struct Flash {
    t: f32,
    life: f32,
    power: f32,
}
/// Свет горящего места, по номеру в списке. Языки пламени — его дети.
#[derive(Component)]
struct Blaze;
/// Язык пламени: где растёт, ширина и высота, своя фаза дрожания.
#[derive(Component)]
struct Tongue {
    at: Vec3,
    size: Vec2,
    phase: f32,
}
impl Tongue {
    /// Как язык стоит сейчас. Два несогласных колебания: пламя дрожит, но не мигает разом.
    fn sway(&self, time: f32) -> Transform {
        let a = time * 9.0 + self.phase;
        let high = 0.78 + 0.16 * a.sin() + 0.12 * (a * 2.3 + 1.0).sin();
        Transform::from_translation(self.at)
            .with_rotation(Quat::from_euler(EulerRot::XYZ, 0.12 * (a * 0.7).sin(), self.phase, 0.12 * (a * 0.9).cos()))
            .with_scale(Vec3::new(self.size.x, self.size.y * high, self.size.x))
    }
}
/// Языков на одно горящее место и радиус круга, где они стоят.
const TONGUES: usize = 46;
const SPREAD: f32 = 2.1;

/// Больше кубиков сразу не держим.
const CROWD: usize = 700;

#[derive(Resource)]
struct Kit {
    drop: Handle<Mesh>,
    chip: Handle<Mesh>,
    tongue: Handle<Mesh>,
    puff: Handle<Mesh>,
    looks: [Handle<StandardMaterial>; 9],
    star: Handle<Mesh>,
    case: Handle<Mesh>,
    r: Rng,
}

/// Россыпь кубиков из точки.
struct Burst {
    stuff: Stuff,
    n: usize,
    /// Разлёт и подъём.
    speed: f32,
    up: f32,
    fall: f32,
    life: f32,
    size: f32,
    grow: f32,
}

fn bursts(f: Fx) -> &'static [Burst] {
    const fn b(stuff: Stuff, n: usize, speed: f32, up: f32, fall: f32, life: f32, size: f32, grow: f32) -> Burst {
        Burst { stuff, n, speed, up, fall, life, size, grow }
    }
    match f {
        Fx::Shot => const { &[b(Stuff::Smoke, 3, 0.35, 0.3, -0.4, 0.7, 0.05, 4.0)] },
        Fx::Pop => const { &[b(Stuff::Flame, 6, 3.0, 1.0, 4.0, 0.15, 0.05, 0.3), b(Stuff::Smoke, 2, 0.4, 0.5, -0.4, 0.9, 0.08, 4.0)] },
        Fx::Blast => const { &[b(Stuff::Flame, 60, 9.0, 3.0, 3.0, 0.45, 0.45, 0.3), b(Stuff::Ember, 40, 12.0, 6.0, 14.0, 1.1, 0.08, 0.3), b(Stuff::Smoke, 34, 3.0, 2.0, -1.2, 2.6, 0.5, 3.0)] },
        Fx::Fire => const { &[b(Stuff::Flame, 20, 3.0, 2.0, 4.0, 0.5, 0.2, 0.2)] },
        Fx::Glass => const { &[b(Stuff::Shard, 16, 1.8, 0.6, 12.0, 0.8, 0.045, 1.0)] },
        Fx::Hit => const { &[b(Stuff::Blood, 9, 1.6, 0.8, 11.0, 0.6, 0.045, 0.7)] },
        Fx::Hurt => const { &[b(Stuff::Blood, 6, 1.2, 0.6, 11.0, 0.5, 0.04, 0.7)] },
        Fx::Boards => const { &[b(Stuff::Chip, 9, 1.7, 0.8, 11.0, 0.7, 0.05, 1.0)] },
        Fx::Trap => const { &[b(Stuff::Ember, 5, 1.6, 1.0, 9.0, 0.25, 0.025, 0.4)] },
        // Пыль и куски обвалившейся стены.
        Fx::Rubble => const { &[b(Stuff::Smoke, 14, 1.6, 0.4, 0.5, 2.2, 0.35, 2.2), b(Stuff::Chip, 24, 1.4, 0.2, 12.0, 1.1, 0.09, 1.0)] },
        Fx::Step | Fx::Door | Fx::Swing | Fx::Loot | Fx::Spotted | Fx::Engine | Fx::Drink | Fx::Bow | Fx::Reload | Fx::Click | Fx::Alarm | Fx::Thunder | Fx::Dog | Fx::Dishes | Fx::Clang | Fx::Hum | Fx::Crack | Fx::Creak | Fx::Knock | Fx::Chip | Fx::Drip => &[],
    }
}

/// Язык пламени высотой 1: гранёный лист, внизу жёлтый, кверху красный и прозрачный. Внутри второй, поменьше и ярче.
fn tongue() -> Mesh {
    const SIDES: u32 = 6;
    let (mut pos, mut normal, mut color, mut index) = (vec![], vec![], vec![], vec![]);
    let outer: [(f32, f32, [f32; 4]); 4] = [(0.0, 0.5, [1.5, 0.42, 0.05, 0.25]), (0.18, 0.42, [1.4, 0.3, 0.02, 0.75]), (0.52, 0.2, [1.0, 0.12, 0.01, 0.6]), (1.0, 0.0, [0.6, 0.03, 0.0, 0.0])];
    let inner: [(f32, f32, [f32; 4]); 4] = [(0.0, 0.3, [1.9, 0.95, 0.22, 0.4]), (0.12, 0.24, [1.9, 0.8, 0.13, 0.9]), (0.34, 0.12, [1.6, 0.5, 0.05, 0.7]), (0.62, 0.0, [1.2, 0.2, 0.01, 0.0])];
    for rings in [inner, outer] {
        let base = pos.len() as u32;
        for (y, r, c) in rings {
            for k in 0..SIDES {
                let (s, o) = (k as f32 / SIDES as f32 * TAU).sin_cos();
                pos.push([o * r, y, s * r]);
                normal.push([o, 0.0, s]);
                color.push(c);
            }
        }
        for ring in 0..3 {
            for k in 0..SIDES {
                let (a, b) = (base + ring * SIDES + k, base + ring * SIDES + (k + 1) % SIDES);
                index.extend([a, a + SIDES, b, b, a + SIDES, b + SIDES]);
            }
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normal)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, color)
        .with_inserted_indices(Indices::U32(index))
}
/// Вспышка у дула: пять языков звездой и длинный вперёд, у каждого жёлтая середина и прозрачный край. Дуло в нуле, вперёд −Z.
fn star() -> Mesh {
    let (mut pos, mut color, mut index) = (vec![], vec![], vec![]);
    let mut leaf = |tip: Vec3, side: Vec3| {
        let n = pos.len() as u32;
        for (p, c) in [(Vec3::ZERO, [2.6, 1.9, 0.9, 1.0]), (tip * 0.35 + side, [1.8, 0.8, 0.2, 0.55]), (tip, [1.0, 0.25, 0.03, 0.0]), (tip * 0.35 - side, [1.8, 0.8, 0.2, 0.55])] {
            pos.push(p.to_array());
            color.push(c);
        }
        index.extend([n, n + 1, n + 2, n, n + 2, n + 3]);
    };
    for k in 0..5 {
        let (s, c) = (k as f32 / 5.0 * TAU + 0.3).sin_cos();
        let out = Vec3::new(c, s, 0.0);
        leaf(out * (0.55 + 0.25 * (k % 2) as f32) - Vec3::Z * 0.35, Vec3::new(-s, c, 0.0) * 0.13);
    }
    for side in [Vec3::X, Vec3::Y] {
        leaf(Vec3::NEG_Z * 1.5, side * 0.22);
    }
    let normal = vec![[0.0, 0.0, 1.0]; pos.len()];
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normal)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, color)
        .with_inserted_indices(Indices::U32(index))
}
/// Клуб дыма: круглое пятно, к краям сходит на нет.
pub fn puff() -> Image {
    const N: u32 = 32;
    let data = (0..N * N)
        .flat_map(|i| {
            let d = Vec2::new((i % N) as f32 + 0.5, (i / N) as f32 + 0.5) / N as f32 * 2.0 - 1.0;
            let a = (1.0 - d.length()).clamp(0.0, 1.0);
            [255, 255, 255, (a * a * (3.0 - 2.0 * a) * 255.0) as u8]
        })
        .collect();
    Image::new(Extent3d { width: N, height: N, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default())
}

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>) {
    let soft = images.add(puff());
    let looks = STUFF.map(|s| {
        // Свечение не зависит от экспозиции: больше единицы — ярче белого листа.
        let (color, glow, alpha) = match s {
            // Цвет пламени лежит в вершинах.
            Stuff::Flame => ([1.0; 3], [0.0; 3], 0.99),
            Stuff::Ember => ([1.0, 0.3, 0.05], [2.6, 0.4, 0.03], 1.0),
            Stuff::Smoke => ([0.022, 0.02, 0.019], [0.0; 3], 0.42),
            Stuff::Blood => ([0.12, 0.006, 0.004], [0.0; 3], 1.0),
            Stuff::Shard => ([0.55, 0.65, 0.68], [0.0; 3], 1.0),
            Stuff::Chip => ([0.32, 0.2, 0.09], [0.0; 3], 1.0),
            Stuff::Dust => ([0.30, 0.28, 0.25], [0.0; 3], 0.5),
            Stuff::Grit => ([0.24, 0.225, 0.2], [0.0; 3], 1.0),
            Stuff::Brass => ([0.5, 0.32, 0.1], [0.0; 3], 1.0),
        };
        mats.add(StandardMaterial {
            base_color: Color::linear_rgba(color[0], color[1], color[2], alpha),
            emissive: LinearRgba::rgb(glow[0], glow[1], glow[2]),
            alpha_mode: if alpha < 1.0 { AlphaMode::Blend } else { AlphaMode::Opaque },
            // Дым не красим светом огня: подсвеченный, он выглядит оранжевыми шарами.
            unlit: matches!(s, Stuff::Flame | Stuff::Smoke),
            metallic: if s == Stuff::Brass { 0.8 } else { 0.0 },
            cull_mode: None,
            base_color_texture: matches!(s, Stuff::Smoke | Stuff::Dust).then(|| soft.clone()),
            perceptual_roughness: match s {
                Stuff::Shard => 0.1,
                Stuff::Brass => 0.3,
                _ => 0.9,
            },
            ..default()
        })
    });
    commands.insert_resource(Kit { drop: meshes.add(Sphere::new(0.5).mesh().ico(1).expect("капля")), chip: meshes.add(Cuboid::new(1.6, 0.18, 0.7)), tongue: meshes.add(tongue()), puff: meshes.add(Rectangle::new(1.0, 1.0)), star: meshes.add(star()), case: meshes.add(Cylinder::new(0.5, 2.4).mesh().resolution(7)), looks, r: Rng::new(3) });
}

fn throw(commands: &mut Commands, k: &mut Kit, b: &Burst, n: usize, at: Vec3, spread: f32) {
    for _ in 0..n {
        let mut r = || k.r.f() * 2.0 - 1.0;
        let way = Vec3::new(r(), r(), r());
        let from = at + Vec3::new(r(), 0.0, r()) * spread;
        let turn = Quat::from_euler(EulerRot::XYZ, r() * 3.0, r() * 3.0, r() * 3.0);
        let mesh = match b.stuff {
            Stuff::Flame => &k.tongue,
            Stuff::Smoke | Stuff::Dust => &k.puff,
            Stuff::Blood | Stuff::Ember | Stuff::Grit => &k.drop,
            Stuff::Chip | Stuff::Shard => &k.chip,
            Stuff::Brass => &k.case,
        };
        let (life, size) = (b.life * (0.8 + 0.4 * r()), b.size * (1.0 + 0.45 * r()));
        commands.spawn((
            Mote { v: way * b.speed + Vec3::Y * b.up, fall: b.fall, t: 0.0, life, size, grow: b.grow, smoke: matches!(b.stuff, Stuff::Smoke | Stuff::Dust), spin: Vec3::ZERO },
            Mesh3d(mesh.clone()),
            MeshMaterial3d(k.looks[b.stuff as usize].clone()),
            Transform::from_translation(from).with_rotation(turn).with_scale(Vec3::splat(size * 0.1)),
            NotShadowCaster,
        ));
    }
}

/// Железо: искрит и звенит.
pub fn metal(b: B) -> bool {
    use B::*;
    matches!(b, Metal | Rail | Fence | CarBody | Fridge | MedBox | Locker | Trunk | Stove | Post | Lamp | Bin | Iron | Profile | Steel | SteelOpen | SteelLocked | Welded | Mail | Grate | Washer | Boiler | Till | Freezer | Vending | Cooler | Copier | Gurney | Barrel | Lathe | Cylinders | Postbox | Dumpster)
}
/// Во что попали: по нему пыль, щепки или искры.
fn debris(b: B) -> &'static [Burst] {
    const fn b_(stuff: Stuff, n: usize, speed: f32, up: f32, fall: f32, life: f32, size: f32, grow: f32) -> Burst {
        Burst { stuff, n, speed, up, fall, life, size, grow }
    }
    match b {
        b if metal(b) => const { &[b_(Stuff::Ember, 7, 2.2, 1.0, 9.0, 0.22, 0.016, 0.4)] },
        b if b.door() || matches!(b, B::Wood | B::WoodD | B::Boards | B::Planks | B::Wardrobe | B::Crate | B::Shelf | B::Chair | B::Bench | B::Prop | B::Log | B::Leaves | B::Pine | B::Table | B::Cabinet | B::Desk | B::Floor | B::Parquet) => const { &[b_(Stuff::Chip, 5, 1.3, 0.7, 11.0, 0.5, 0.022, 1.0), b_(Stuff::Dust, 1, 0.2, 0.2, 0.2, 0.5, 0.10, 2.0)] },
        _ => const { &[b_(Stuff::Grit, 6, 1.3, 0.7, 11.0, 0.5, 0.018, 0.8), b_(Stuff::Dust, 2, 0.3, 0.25, 0.3, 0.7, 0.12, 2.4)] },
    }
}

fn react(mut commands: Commands, s: Res<Session>, news: Res<News>, mut k: ResMut<Kit>, hands: Res<Moves>, eye: Single<&Transform, With<Eye>>, motes: Query<(), With<Mote>>) {
    let me = &s.now().people[s.me()];
    let mut free = CROWD.saturating_sub(motes.iter().len());
    let ahead = eye.rotation * Vec3::NEG_Z;
    if let Some((at, v, size)) = hands.brass {
        let turn = |r: &mut Rng| Vec3::new(r.f() - 0.5, r.f() - 0.5, r.f() - 0.5) * 40.0;
        let spin = turn(&mut k.r);
        commands.spawn((Mote { v: v * (0.85 + 0.3 * k.r.f()), fall: 11.0, t: 0.0, life: 0.9, size, grow: 1.0, smoke: false, spin }, Mesh3d(k.case.clone()), MeshMaterial3d(k.looks[Stuff::Brass as usize].clone()), Transform::from_translation(at).with_rotation(eye.rotation * Quat::from_rotation_x(1.57)).with_scale(Vec3::splat(size)), NotShadowCaster));
    }
    // Свой выстрел виден сразу, как нажали: ответ сервера о нём уже не нужен.
    let own_shot = hands.fired.then_some((Fx::Shot, me.p));
    let mine = |f: &(Fx, V3)| f.0 == Fx::Shot && Vec3::from(f.1).distance_squared(Vec3::from(me.p)) < 0.3;
    for &(f, p) in news.0.iter().filter(|f| !mine(f)).chain(&own_shot) {
        let p = Vec3::from(p);
        let own = p.distance_squared(Vec3::from(me.p)) < 0.3;
        // Своя кровь закрыла бы глаза: рану показывает край экрана.
        if own && f == Fx::Hurt {
            continue;
        }
        // Удар и пуля в стену: точка чуть внутри блока, крошка летит из его поверхности.
        if matches!(f, Fx::Knock | Fx::Chip) {
            let at = p + (eye.translation - p).normalize_or(Vec3::Y) * 0.06;
            for b in debris(s.world().get(cell(p.into()))) {
                let n = (if f == Fx::Knock { b.n } else { b.n.div_ceil(2) + 1 }).min(free);
                free -= n;
                throw(&mut commands, &mut k, b, n, at, 0.0);
            }
            continue;
        }
        let at = match f {
            Fx::Shot if own => hands.muzzle,
            // Чужое дуло: на высоте плеча, куда тот смотрит.
            Fx::Shot => {
                let who = s.now().people.iter().min_by(|a, b| Vec3::from(a.p).distance_squared(p).total_cmp(&Vec3::from(b.p).distance_squared(p)));
                p + Vec3::Y * 1.38 + who.map_or(Vec3::ZERO, |w| Quat::from_euler(EulerRot::YXZ, w.yaw, w.pitch, 0.0) * Vec3::new(0.12, 0.0, -0.95))
            }
            // Кровь там, куда пришёлся взгляд, если удар или выстрел свой.
            Fx::Hit => {
                let body = p + Vec3::Y * (1.15 + s.rise(p.into()));
                let far = (body - eye.translation).dot(ahead);
                let seen = eye.translation + ahead * (far - 0.16);
                if far > 0.2 && seen.xz().distance(body.xz()) < 0.5 && (0.1..1.85).contains(&(seen.y - body.y + 1.15)) { seen - Vec3::Y * s.rise(p.into()) } else { p + Vec3::Y * 1.15 }
            }
            Fx::Hurt => p + Vec3::Y * 1.15,
            Fx::Blast => p + Vec3::Y * 0.5,
            _ => p,
        };
        let at = if own && f == Fx::Shot { at } else { at + Vec3::Y * s.rise(p.into()) };
        for b in bursts(f) {
            let n = b.n.min(free);
            free -= n;
            throw(&mut commands, &mut k, b, n, at, 0.0);
        }
        if f == Fx::Shot {
            // Глушитель гасит пламя почти целиком.
            let quiet = own && s.now().me.muffled;
            let who = if own { eye.rotation } else { s.now().people.iter().min_by(|a, b| Vec3::from(a.p).distance_squared(p).total_cmp(&Vec3::from(b.p).distance_squared(p))).map_or(Quat::IDENTITY, |w| Quat::from_euler(EulerRot::YXZ, w.yaw, w.pitch, 0.0)) };
            let size = if quiet { 0.05 } else { 0.17 } * (0.8 + 0.5 * k.r.f());
            commands.spawn((Star(0.0), Mesh3d(k.star.clone()), MeshMaterial3d(k.looks[Stuff::Flame as usize].clone()), Transform::from_translation(at).with_rotation(who * Quat::from_rotation_z(k.r.f() * TAU)).with_scale(Vec3::splat(size)), NotShadowCaster));
            if quiet {
                continue;
            }
        }
        let light = match f {
            Fx::Shot => Some((1_500_000.0, 24.0, 0.07)),
            Fx::Pop => Some((500_000.0, 14.0, 0.08)),
            Fx::Blast => Some((40_000_000.0, 70.0, 0.4)),
            _ => None,
        };
        if let Some((power, range, life)) = light {
            commands.spawn((Flash { t: 0.0, life, power }, PointLight { intensity: power, range, color: Color::srgb(1.0, 0.72, 0.4), ..default() }, Transform::from_translation(at + Vec3::Y * 0.1)));
        }
    }
}
/// Вспышка гаснет: сперва раскрывается, потом исчезает.
fn blink(mut commands: Commands, time: Res<Time>, mut all: Query<(Entity, &mut Star, &mut Transform)>) {
    for (e, mut s, mut t) in &mut all {
        if s.0 > 0.045 {
            commands.entity(e).despawn();
        } else if s.0 > 0.0 {
            t.scale *= 1.18;
        }
        s.0 += time.delta_secs();
    }
}

fn drift(mut commands: Commands, time: Res<Time>, eye: Single<&Transform, (With<Eye>, Without<Mote>)>, mut motes: Query<(Entity, &mut Mote, &mut Transform)>, mut flashes: Query<(Entity, &mut Flash, &mut PointLight), Without<Mote>>) {
    let dt = time.delta_secs();
    for (e, mut m, mut t) in &mut motes {
        m.t += dt;
        if m.t >= m.life {
            commands.entity(e).despawn();
            continue;
        }
        m.v.y -= m.fall * dt;
        t.translation += m.v * dt;
        if m.spin != Vec3::ZERO {
            t.rotate(Quat::from_scaled_axis(m.spin * dt));
        }
        let part = m.t / m.life;
        let mut size = m.size * (1.0 + (m.grow - 1.0) * part);
        if m.smoke {
            t.rotation = eye.rotation;
            size *= (part * 6.0).min(1.0) * ((1.0 - part) * 2.5).min(1.0);
        }
        t.scale = Vec3::splat(size);
    }
    for (e, mut f, mut l) in &mut flashes {
        f.t += dt;
        if f.t >= f.life {
            commands.entity(e).despawn();
        } else {
            l.intensity = f.power * (1.0 - f.t / f.life).powi(2);
        }
    }
}

/// Огонь на полу: языки пламени по всему кругу, дым и мерцающий свет.
fn burn(mut commands: Commands, s: Res<Session>, time: Res<Time>, mut k: ResMut<Kit>, motes: Query<(), With<Mote>>, mut lights: Query<(Entity, &mut PointLight, &mut Transform), With<Blaze>>, mut tongues: Query<(&Tongue, &ChildOf, &mut Transform), Without<Blaze>>) {
    const SPARK: Burst = Burst { stuff: Stuff::Ember, n: 7, speed: 0.4, up: 1.6, fall: -0.4, life: 0.9, size: 0.03, grow: 0.3 };
    const REEK: Burst = Burst { stuff: Stuff::Smoke, n: 14, speed: 0.3, up: 1.4, fall: -0.2, life: 2.2, size: 0.45, grow: 2.6 };
    let v = s.now();
    let dt = time.delta_secs();
    let mut free = CROWD.saturating_sub(motes.iter().len());
    let mut old = lights.iter_mut();
    for &p in &v.fires {
        let p = Vec3::from(p) + Vec3::Y * s.rise(p);
        for b in [&SPARK, &REEK] {
            let n = ((b.n as f32 * dt + k.r.f()) as usize).min(free);
            free -= n;
            throw(&mut commands, &mut k, b, n, p + Vec3::Y * 0.6, SPREAD * 0.6);
        }
        let intensity = 900_000.0 * (0.8 + 0.2 * (v.time * 17.0).sin() * (v.time * 7.3).cos());
        let at = Transform::from_translation(p + Vec3::Y * 0.9);
        match old.next() {
            Some((e, mut l, mut t)) => {
                (l.intensity, *t) = (intensity, at);
                for (g, _, mut t) in tongues.iter_mut().filter(|t| t.1.parent() == e) {
                    *t = g.sway(v.time);
                }
            }
            None => {
                commands.spawn((Blaze, PointLight { intensity, range: 22.0, color: Color::srgb(1.0, 0.55, 0.2), ..default() }, at, Visibility::default())).with_children(|c| {
                    for _ in 0..TONGUES {
                        // В середине языки выше.
                        let (r, a) = (k.r.f().sqrt(), k.r.f() * TAU);
                        let size = Vec2::new(0.36 + 0.2 * k.r.f(), (1.6 - 0.95 * r) * (0.75 + 0.5 * k.r.f()));
                        let tongue = Tongue { at: Vec3::new(a.cos() * r * SPREAD, -0.9, a.sin() * r * SPREAD), size, phase: k.r.f() * TAU };
                        let at = tongue.sway(v.time);
                        c.spawn((tongue, Mesh3d(k.tongue.clone()), MeshMaterial3d(k.looks[Stuff::Flame as usize].clone()), at, NotShadowCaster));
                    }
                });
            }
        }
    }
    old.for_each(|o| commands.entity(o.0).despawn());
}

fn clear(mut commands: Commands, all: Query<Entity, Or<(With<Mote>, With<Flash>, With<Blaze>, With<Star>)>>) {
    all.iter().for_each(|e| commands.entity(e).despawn());
}

pub fn plugin(app: &mut App) {
    app.init_resource::<News>()
        .add_systems(Startup, setup)
        .add_systems(OnExit(Phase::Play), clear)
        .add_systems(Update, (drain, (blink, react, burn, drift).chain().after(crate::hands::Placed)).after(crate::player::camera).run_if(in_state(Phase::Play)));
}
