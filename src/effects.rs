//! Вспышки, искры, огонь, осколки: короткие кубики и свет по событиям партии.
use crate::{Phase, arms::muzzle, player::Eye, session::Session};
use bevy::{light::NotShadowCaster, prelude::*};
use world::{Fx, Rng, V3};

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
}
const STUFF: [Stuff; 6] = [Stuff::Flame, Stuff::Ember, Stuff::Smoke, Stuff::Blood, Stuff::Shard, Stuff::Chip];

/// Летящий кубик.
#[derive(Component)]
struct Mote {
    v: Vec3,
    /// Тянет вниз, у пламени и дыма вверх.
    fall: f32,
    t: f32,
    life: f32,
    size: Vec3,
    /// Во сколько раз вырастет к концу; у огня и осколков меньше единицы.
    grow: f32,
}
/// Гаснущий свет.
#[derive(Component)]
struct Flash {
    t: f32,
    life: f32,
    power: f32,
}
/// Свет горящего места, по номеру в списке.
#[derive(Component)]
struct Blaze;

/// Больше кубиков сразу не держим.
const CROWD: usize = 700;

#[derive(Resource)]
struct Kit {
    cube: Handle<Mesh>,
    looks: [Handle<StandardMaterial>; 6],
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
        Fx::Shot => const { &[b(Stuff::Flame, 5, 1.2, 0.0, 0.0, 0.06, 0.05, 0.4), b(Stuff::Smoke, 2, 0.3, 0.3, -0.4, 0.6, 0.04, 4.0)] },
        Fx::Pop => const { &[b(Stuff::Flame, 6, 3.0, 1.0, 4.0, 0.15, 0.05, 0.3), b(Stuff::Smoke, 2, 0.4, 0.5, -0.4, 0.9, 0.08, 4.0)] },
        Fx::Blast => const { &[b(Stuff::Flame, 60, 9.0, 3.0, 3.0, 0.45, 0.45, 0.3), b(Stuff::Ember, 40, 12.0, 6.0, 14.0, 1.1, 0.08, 0.3), b(Stuff::Smoke, 34, 3.0, 2.0, -1.2, 2.6, 0.5, 3.0)] },
        Fx::Fire => const { &[b(Stuff::Flame, 20, 3.0, 2.0, 4.0, 0.5, 0.2, 0.2)] },
        Fx::Glass => const { &[b(Stuff::Shard, 16, 1.8, 0.6, 12.0, 0.8, 0.045, 1.0)] },
        Fx::Hit => const { &[b(Stuff::Blood, 9, 1.6, 0.8, 11.0, 0.6, 0.045, 0.7)] },
        Fx::Hurt => const { &[b(Stuff::Blood, 6, 1.2, 0.6, 11.0, 0.5, 0.04, 0.7)] },
        Fx::Boards => const { &[b(Stuff::Chip, 9, 1.7, 0.8, 11.0, 0.7, 0.05, 1.0)] },
        Fx::Trap => const { &[b(Stuff::Ember, 5, 1.6, 1.0, 9.0, 0.25, 0.025, 0.4)] },
        Fx::Step | Fx::Door | Fx::Swing | Fx::Loot | Fx::Spotted | Fx::Engine | Fx::Drink | Fx::Bow | Fx::Reload | Fx::Click | Fx::Alarm => &[],
    }
}

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>) {
    let looks = STUFF.map(|s| {
        // Свечение не зависит от экспозиции: больше единицы — ярче белого листа.
        let (color, glow, alpha) = match s {
            Stuff::Flame => ([1.0, 0.5, 0.1], [1.25, 0.27, 0.02], 1.0),
            Stuff::Ember => ([1.0, 0.3, 0.05], [2.6, 0.4, 0.03], 1.0),
            Stuff::Smoke => ([0.05, 0.05, 0.05], [0.0; 3], 0.24),
            Stuff::Blood => ([0.12, 0.006, 0.004], [0.0; 3], 1.0),
            Stuff::Shard => ([0.55, 0.65, 0.68], [0.0; 3], 1.0),
            Stuff::Chip => ([0.32, 0.2, 0.09], [0.0; 3], 1.0),
        };
        mats.add(StandardMaterial {
            base_color: Color::linear_rgba(color[0], color[1], color[2], alpha),
            emissive: LinearRgba::rgb(glow[0], glow[1], glow[2]),
            alpha_mode: if alpha < 1.0 { AlphaMode::Blend } else { AlphaMode::Opaque },
            perceptual_roughness: if s == Stuff::Shard { 0.1 } else { 0.9 },
            ..default()
        })
    });
    commands.insert_resource(Kit { cube: meshes.add(Cuboid::new(1.0, 1.0, 1.0)), looks, r: Rng::new(3) });
}

fn throw(commands: &mut Commands, k: &mut Kit, b: &Burst, n: usize, at: Vec3, spread: f32) {
    for _ in 0..n {
        let mut r = || k.r.f() * 2.0 - 1.0;
        let way = Vec3::new(r(), r(), r());
        let from = at + Vec3::new(r(), 0.0, r()) * spread;
        // Языки пламени стоят прямо и вытянуты вверх, остальное кувыркается.
        let flame = b.stuff == Stuff::Flame;
        let turn = if flame { Quat::from_rotation_y(r() * 3.0) } else { Quat::from_euler(EulerRot::XYZ, r() * 3.0, r() * 3.0, r() * 3.0) };
        let (life, size) = (b.life * (0.8 + 0.4 * r()), b.size * (1.0 + 0.45 * r()));
        commands.spawn((
            Mote { v: way * b.speed + Vec3::Y * b.up, fall: b.fall, t: 0.0, life, size: Vec3::new(size, if flame { size * 2.2 } else { size }, size), grow: b.grow },
            Mesh3d(k.cube.clone()),
            MeshMaterial3d(k.looks[b.stuff as usize].clone()),
            Transform::from_translation(from).with_rotation(turn).with_scale(Vec3::splat(size * 0.1)),
            NotShadowCaster,
        ));
    }
}

fn react(mut commands: Commands, s: Res<Session>, news: Res<News>, mut k: ResMut<Kit>, eye: Single<&Transform, With<Eye>>, motes: Query<(), With<Mote>>) {
    let me = &s.now().people[s.me()];
    let mut free = CROWD.saturating_sub(motes.iter().len());
    for &(f, p) in &news.0 {
        let p = Vec3::from(p);
        let own = p.distance_squared(Vec3::from(me.p)) < 0.3;
        // Своя кровь закрыла бы глаза: рану показывает край экрана.
        if own && f == Fx::Hurt {
            continue;
        }
        let at = match f {
            Fx::Shot if own => eye.transform_point(Vec3::new(0.25, -0.18, -0.55 - 0.82 * muzzle(me.weapon))),
            Fx::Shot => p + Vec3::Y * 1.35,
            Fx::Hit | Fx::Hurt => p + Vec3::Y * 1.15,
            Fx::Blast => p + Vec3::Y * 0.5,
            _ => p,
        };
        for b in bursts(f) {
            let n = b.n.min(free);
            free -= n;
            throw(&mut commands, &mut k, b, n, at, 0.0);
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

fn drift(mut commands: Commands, time: Res<Time>, mut motes: Query<(Entity, &mut Mote, &mut Transform)>, mut flashes: Query<(Entity, &mut Flash, &mut PointLight), Without<Mote>>) {
    let dt = time.delta_secs();
    for (e, mut m, mut t) in &mut motes {
        m.t += dt;
        if m.t >= m.life {
            commands.entity(e).despawn();
            continue;
        }
        m.v.y -= m.fall * dt;
        t.translation += m.v * dt;
        t.scale = m.size * (1.0 + (m.grow - 1.0) * m.t / m.life);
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
fn burn(mut commands: Commands, s: Res<Session>, time: Res<Time>, mut k: ResMut<Kit>, motes: Query<(), With<Mote>>, mut lights: Query<(Entity, &mut PointLight, &mut Transform), With<Blaze>>) {
    const TONGUE: Burst = Burst { stuff: Stuff::Flame, n: 150, speed: 0.2, up: 1.2, fall: -1.0, life: 0.6, size: 0.17, grow: 0.15 };
    const REEK: Burst = Burst { stuff: Stuff::Smoke, n: 9, speed: 0.3, up: 1.3, fall: -0.3, life: 1.8, size: 0.2, grow: 1.8 };
    let v = s.now();
    let dt = time.delta_secs();
    let mut free = CROWD.saturating_sub(motes.iter().len());
    let mut old = lights.iter_mut();
    for &(p, left) in &v.fires {
        let p = Vec3::from(p);
        // К концу пламя опадает.
        let power = (left / 4.0).clamp(0.0, 1.0);
        for b in [&TONGUE, &REEK] {
            let n = ((b.n as f32 * dt * power + k.r.f()) as usize).min(free);
            free -= n;
            throw(&mut commands, &mut k, b, n, p + Vec3::Y * 0.15, 1.7);
        }
        let intensity = 900_000.0 * power * (0.8 + 0.2 * (v.time * 17.0).sin() * (v.time * 7.3).cos());
        let at = Transform::from_translation(p + Vec3::Y * 0.9);
        match old.next() {
            Some((_, mut l, mut t)) => (l.intensity, *t) = (intensity, at),
            None => {
                commands.spawn((Blaze, PointLight { intensity, range: 22.0, color: Color::srgb(1.0, 0.55, 0.2), ..default() }, at));
            }
        }
    }
    old.for_each(|o| commands.entity(o.0).despawn());
}

fn clear(mut commands: Commands, all: Query<Entity, Or<(With<Mote>, With<Flash>, With<Blaze>)>>) {
    all.iter().for_each(|e| commands.entity(e).despawn());
}

pub fn plugin(app: &mut App) {
    app.init_resource::<News>()
        .add_systems(Startup, setup)
        .add_systems(OnExit(Phase::Play), clear)
        .add_systems(Update, (drain, react, burn, drift).chain().after(crate::player::camera).run_if(in_state(Phase::Play)));
}
