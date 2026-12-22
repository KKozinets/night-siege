//! Тела улья, другие игроки и летящие бутылки: простые фигуры из брусков, шаг, удар, падение, вспышка.
use crate::{
    Phase,
    blocks::full,
    player::{before, between},
    session::{Session, Walker},
    shapes::{Block, model},
};
use bevy::{
    asset::RenderAssetUsages,
    platform::collections::HashMap,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use world::{NY, cell};

/// Дальше этого тел не рисуем: фигурка меньше нескольких точек и тонет в тумане.
const FAR: f32 = 170.0;
/// Высота таза и плеч.
const HIP: f32 = 0.84;
const NECK: f32 = 0.6;

/// Кого изображает фигура.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Who {
    Body(u32),
    Person(usize),
}

/// Собранная фигура: суставы и плавные величины.
struct Figure {
    root: Entity,
    torso: Entity,
    head: Entity,
    arms: [Entity; 2],
    legs: [Entity; 2],
    /// Все сетки фигуры: им меняют материал.
    skin: [Entity; 6],
    look: usize,
    /// Размах шага, поднятые руки, падение: 0..1.
    stride: f32,
    reach: f32,
    fall: f32,
    hp: f32,
    flash: f32,
    /// Кадров с появления: первые позы ставим сразу, иначе старые трупы падали бы заново.
    age: u32,
}

#[derive(Resource)]
struct Wardrobe {
    /// Туловище, голова, рука, нога для каждого наряда.
    sets: Vec<[Handle<Mesh>; 4]>,
    /// Под небом и под крышей, обычный и вспышка.
    looks: [Handle<StandardMaterial>; 4],
    bottle: Handle<Mesh>,
    glass: Handle<StandardMaterial>,
}
/// Нарядов у тел, остальные у людей.
const ROT: usize = 5;

#[derive(Resource, Default)]
struct Crowd {
    all: HashMap<Who, Figure>,
    bottles: Vec<Entity>,
}

/// Фонарик другого игрока.
#[derive(Component)]
struct Lamp(usize);

fn dress(skin: [f32; 3], top: [f32; 3], legs: [f32; 3], hair: [f32; 3], alive: bool) -> [Mesh; 4] {
    let dark = |c: [f32; 3], k: f32| c.map(|v| v * k);
    let blood = [0.10, 0.008, 0.006];
    let mut torso = vec![
        Block::new([0.0, 0.32, 0.0], [0.42, 0.56, 0.23], top),
        Block::new([0.0, 0.03, 0.0], [0.38, 0.12, 0.22], legs),
        Block::new([0.0, 0.1, -0.002], [0.4, 0.035, 0.235], [0.02, 0.014, 0.01]),
        // Воротник и застёжка.
        Block::new([0.0, 0.59, 0.0], [0.17, 0.05, 0.17], skin),
        Block::new([0.0, 0.33, -0.118], [0.03, 0.44, 0.012], dark(top, 0.55)),
    ];
    let mut head = vec![
        Block::new([0.0, 0.17, 0.0], [0.23, 0.27, 0.25], skin),
        Block::new([0.0, 0.29, 0.02], [0.25, 0.08, 0.27], hair),
        Block::new([0.0, 0.2, 0.115], [0.245, 0.2, 0.05], hair),
        Block::new([0.0, 0.145, -0.135], [0.045, 0.06, 0.03], dark(skin, 0.9)),
        Block::new([0.0, 0.075, -0.124], [0.11, 0.022, 0.01], dark(skin, 0.35)),
    ];
    for x in [-0.058, 0.058] {
        head.push(Block::new([x, 0.195, -0.124], [0.06, 0.042, 0.01], if alive { [0.6, 0.58, 0.54] } else { [0.012, 0.01, 0.01] }));
        head.push(Block::new([x, 0.195, -0.13], [0.022, 0.024, 0.008], if alive { [0.03, 0.02, 0.012] } else { [0.75, 0.6, 0.18] }));
    }
    let mut arm = vec![
        Block::new([0.0, -0.17, 0.0], [0.13, 0.38, 0.14], top),
        Block::new([0.0, -0.45, 0.0], [0.095, 0.22, 0.1], if alive { top } else { skin }),
        Block::new([0.0, -0.61, 0.0], [0.085, 0.12, 0.1], skin),
    ];
    let mut leg = vec![Block::new([0.0, -0.38, 0.0], [0.165, 0.72, 0.18], legs), Block::new([0.0, -0.785, -0.03], [0.17, 0.11, 0.27], [0.03, 0.025, 0.02])];
    if alive {
        // Рюкзак выжившего.
        torso.push(Block::new([0.0, 0.34, 0.2], [0.34, 0.42, 0.17], [0.13, 0.11, 0.05]));
        torso.push(Block::new([0.0, 0.24, 0.3], [0.24, 0.16, 0.06], [0.10, 0.085, 0.04]));
        torso.push(Block::new([0.0, 0.58, 0.19], [0.36, 0.09, 0.1], [0.16, 0.05, 0.04]));
    } else {
        // Рваньё: дыры в одежде и засохшая кровь.
        torso.push(Block::new([0.08, 0.25, -0.115], [0.14, 0.13, 0.012], blood));
        torso.push(Block::new([-0.13, 0.12, -0.112], [0.1, 0.1, 0.012], skin));
        head.push(Block::new([0.0, 0.05, -0.125], [0.12, 0.05, 0.012], blood));
        arm.push(Block::new([0.0, -0.66, -0.02], [0.088, 0.04, 0.08], blood));
        leg.push(Block::new([0.0, -0.4, -0.087], [0.11, 0.12, 0.012], skin));
    }
    [&torso, &head, &arm, &leg].map(|b| model(b))
}

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>) {
    let rot = [
        ([0.24, 0.27, 0.19], [0.09, 0.10, 0.13], [0.05, 0.055, 0.075], [0.04, 0.03, 0.02]),
        ([0.28, 0.26, 0.20], [0.22, 0.05, 0.035], [0.05, 0.045, 0.04], [0.09, 0.07, 0.04]),
        ([0.21, 0.25, 0.20], [0.24, 0.22, 0.17], [0.09, 0.07, 0.045], [0.02, 0.02, 0.02]),
        ([0.27, 0.28, 0.22], [0.05, 0.11, 0.06], [0.07, 0.07, 0.08], [0.14, 0.13, 0.12]),
        ([0.23, 0.24, 0.17], [0.13, 0.09, 0.05], [0.03, 0.035, 0.05], [0.06, 0.035, 0.02]),
    ];
    let alive = [
        ([0.52, 0.33, 0.23], [0.10, 0.12, 0.09], [0.05, 0.06, 0.09], [0.05, 0.03, 0.02]),
        ([0.45, 0.28, 0.19], [0.30, 0.07, 0.03], [0.06, 0.055, 0.05], [0.02, 0.015, 0.01]),
        ([0.58, 0.40, 0.29], [0.04, 0.12, 0.28], [0.08, 0.07, 0.05], [0.25, 0.16, 0.06]),
        ([0.35, 0.20, 0.12], [0.35, 0.26, 0.05], [0.04, 0.04, 0.045], [0.01, 0.01, 0.01]),
    ];
    let sets = rot.iter().map(|c| (c, false)).chain(alive.iter().map(|c| (c, true))).map(|(c, a)| dress(c.0, c.1, c.2, c.3, a).map(|m| meshes.add(m))).collect();
    // Под крышей неба меньше: рассеянный свет гасит затенение из одной точки.
    let shade = images.add(Image::new(Extent3d { width: 1, height: 1, depth_or_array_layers: 1 }, TextureDimension::D2, vec![70, 70, 70, 255], TextureFormat::Rgba8Unorm, RenderAssetUsages::RENDER_WORLD));
    let looks = [(false, false), (true, false), (false, true), (true, true)].map(|(roof, flash)| {
        mats.add(StandardMaterial {
            perceptual_roughness: 0.92,
            reflectance: 0.2,
            occlusion_texture: roof.then(|| shade.clone()),
            emissive: if flash { LinearRgba::rgb(900.0, 90.0, 50.0) } else { LinearRgba::BLACK },
            ..default()
        })
    });
    commands.insert_resource(Wardrobe {
        sets,
        looks,
        bottle: meshes.add(model(&[Block::new([0.0, -0.04, 0.0], [0.075, 0.17, 0.075], [0.03, 0.12, 0.05]), Block::new([0.0, 0.09, 0.0], [0.03, 0.1, 0.03], [0.03, 0.12, 0.05])])),
        glass: mats.add(StandardMaterial { perceptual_roughness: 0.1, ..default() }),
    });
}

fn spawn(commands: &mut Commands, w: &Wardrobe, who: Who) -> Figure {
    let (set, person) = match who {
        Who::Body(i) => (i as usize * 7 % ROT, None),
        Who::Person(k) => (ROT + k % (w.sets.len() - ROT), Some(k)),
    };
    let [torso_m, head_m, arm_m, leg_m] = &w.sets[set];
    let mut part = |m: &Handle<Mesh>| commands.spawn((Mesh3d(m.clone()), MeshMaterial3d(w.looks[0].clone()), Transform::default())).id();
    let (torso, head) = (part(torso_m), part(head_m));
    let (arms, legs) = ([part(arm_m), part(arm_m)], [part(leg_m), part(leg_m)]);
    commands.entity(torso).add_children(&[head, arms[0], arms[1]]);
    if let Some(k) = person {
        let lamp = commands.spawn((Lamp(k), SpotLight { color: Color::srgb(1.0, 0.93, 0.8), intensity: 0.0, range: 36.0, inner_angle: 0.16, outer_angle: 0.46, ..default() }, Transform::from_xyz(0.0, 0.05, -0.3))).id();
        commands.entity(head).add_child(lamp);
    }
    let root = commands.spawn((Transform::default(), Visibility::default())).add_children(&[torso, legs[0], legs[1]]).id();
    Figure { root, torso, head, arms, legs, skin: [torso, head, arms[0], arms[1], legs[0], legs[1]], look: 0, stride: 0.0, reach: 0.0, fall: 0.0, hp: f32::MAX, flash: 0.0, age: 0 }
}

/// Кратчайший поворот от a к b.
fn turn(a: f32, b: f32, t: f32) -> f32 {
    a + ((b - a + PI).rem_euclid(TAU) - PI) * t
}

/// Что фигура делает сейчас.
struct Pose {
    at: Vec3,
    yaw: f32,
    /// Наклон головы вверх.
    pitch: f32,
    walk: f32,
    /// К чему стремятся размах шага, поднятые руки и падение.
    stride: f32,
    reach: f32,
    /// Лежит: мёртвый, спящий или ползущий.
    flat: bool,
    /// Замах 0..1.
    blow: f32,
    crouch: f32,
    lean: f32,
    seed: usize,
}

fn pose(f: &mut Figure, p: &Pose, dt: f32, joints: &mut Query<&mut Transform>) {
    f.age = f.age.saturating_add(1);
    let fresh = f.age <= 2;
    let ease = |a: &mut f32, b: f32, k: f32| *a += (b - *a) * if fresh { 1.0 } else { 1.0 - (-k * dt).exp() };
    ease(&mut f.stride, p.stride, 8.0);
    ease(&mut f.reach, p.reach, 5.0);
    ease(&mut f.fall, f32::from(u8::from(p.flat)), 7.0);
    let mut set = |e: Entity, t: Transform| {
        if let Ok(mut j) = joints.get_mut(e) {
            *j = t;
        }
    };
    let up = 1.0 - f.fall;
    let swing = p.walk.sin() * f.stride * up;
    // Лежащие лежат по-разному: на спине или ничком, руки раскинуты.
    let back = if p.seed.is_multiple_of(2) { 1.0 } else { -1.0 };
    let splay = 0.4 + (p.seed % 5) as f32 * 0.2;
    let bounce = p.walk.sin().abs() * f.stride * 0.05 * up;
    let lie = Quat::from_rotation_x(back * FRAC_PI_2 * f.fall);
    let turn = Quat::from_rotation_y(p.yaw);
    // Тело падает вокруг ступней и ложится серединой на прежнее место.
    let shift = turn * Vec3::new(0.0, 0.14 * f.fall, back * -0.85 * f.fall);
    set(f.root, Transform::from_translation(p.at + shift + Vec3::Y * (bounce - 0.3 * p.crouch)).with_rotation(turn * lie));
    set(f.torso, Transform::from_xyz(0.0, HIP, 0.0).with_rotation(Quat::from_euler(EulerRot::YXZ, swing * 0.12, -(p.lean + 0.35 * p.crouch) * up, (p.walk * 0.5).sin() * 0.06 * f.stride * up)));
    set(f.head, Transform::from_xyz(0.0, NECK, 0.0).with_rotation(Quat::from_euler(EulerRot::YXZ, f.fall * back * 0.5, (p.pitch + p.lean * 0.8) * up, (p.seed % 3) as f32 * 0.1 - 0.1)));
    // Удар: рука вверх и резко вниз.
    let raise = f.reach * 1.35 + (p.blow * PI).sin() * 1.1;
    for (k, side) in [-1.0f32, 1.0].into_iter().enumerate() {
        let a = -side * swing * 0.7 * (1.0 - f.reach) + raise * if k == 0 { 0.92 } else { 1.0 };
        let rot = Quat::from_euler(EulerRot::ZXY, side * (0.06 + splay * f.fall * 1.6), a * up, 0.0);
        set(f.arms[k], Transform::from_xyz(side * 0.275, NECK - 0.06, 0.0).with_rotation(rot));
        let bend = side * swing * 0.75 + 0.9 * p.crouch * if k == 0 { 1.0 } else { -0.7 };
        let rot = Quat::from_euler(EulerRot::ZXY, side * splay * 0.35 * f.fall, bend * up, 0.0);
        set(f.legs[k], Transform::from_xyz(side * 0.105, HIP, 0.0).with_rotation(rot));
    }
}

/// Есть ли над головой крыша.
pub fn roofed(s: &Session, p: Vec3) -> bool {
    let c = cell(p.into());
    (c[1] + 2..NY).any(|y| full(s.world().get([c[0], y, c[2]])))
}

fn figures(
    mut commands: Commands,
    s: Res<Session>,
    w: Res<Wardrobe>,
    time: Res<Time>,
    fixed: Res<Time<Fixed>>,
    mut crowd: ResMut<Crowd>,
    mut joints: Query<&mut Transform>,
    mut lamps: Query<(&Lamp, &mut SpotLight)>,
) {
    let (dt, t) = (time.delta_secs(), fixed.overstep_fraction());
    let (now, was) = (s.now(), s.was());
    let eye = Vec3::from(now.people[s.me()].p);
    let near = |p: [f32; 3]| Vec3::from(p).distance_squared(eye) < FAR * FAR;
    let c = &mut *crowd;
    c.all.retain(|who, f| {
        let keep = match *who {
            Who::Body(i) => now.body(i).is_some_and(|b| near(b.p)),
            Who::Person(k) => k < now.people.len(),
        };
        if !keep {
            commands.entity(f.root).despawn();
        }
        keep
    });

    let mut show = |who: Who, p: Pose, hp: f32, commands: &mut Commands, joints: &mut Query<&mut Transform>| {
        let f = c.all.entry(who).or_insert_with(|| spawn(commands, &w, who));
        // Вспышка, когда здоровье упало.
        f.flash = if hp < f.hp - 0.5 && f.hp < f32::MAX { 1.0 } else { (f.flash - dt * 5.0).max(0.0) };
        f.hp = hp;
        let look = usize::from(roofed(&s, p.at)) + 2 * usize::from(f.flash > 0.25);
        if look != f.look {
            f.look = look;
            for e in f.skin {
                commands.entity(e).insert(MeshMaterial3d(w.looks[look].clone()));
            }
        }
        pose(f, &p, dt, joints);
    };

    for b in now.bodies.iter().filter(|b| near(b.p)) {
        let o: Walker = was.body(b.id).copied().unwrap_or(*b);
        let p = Pose {
            at: between(o.p, b.p, t),
            yaw: turn(o.yaw, b.yaw, t),
            pitch: 0.0,
            walk: o.walk + (b.walk - o.walk) * t,
            stride: (b.speed / 2.2).clamp(0.0, 1.0),
            reach: if b.hunting { 1.0 } else { 0.0 },
            // Замах длится полсекунды.
            blow: if b.windup > 0.0 { 1.0 - b.windup / 0.5 } else { 0.0 },
            crouch: 0.0,
            lean: if b.stun > 0.0 { -0.25 } else { 0.16 },
            seed: b.id as usize,
            flat: b.dead,
        };
        show(Who::Body(b.id), p, b.hp, &mut commands, &mut joints);
    }
    for (k, b) in now.people.iter().enumerate().filter(|(k, _)| *k != s.me()) {
        let o = before(was, k, b);
        let at = between(o.p, b.p, t);
        let p = Pose {
            at,
            yaw: turn(o.yaw, b.yaw, t),
            pitch: b.pitch,
            // Своей фазы шага у людей нет: считаем по пройденному месту.
            walk: (at.x + at.z) * 2.4,
            stride: if !b.moving { 0.0 } else if b.running { 1.0 } else { 0.6 },
            reach: if b.weapon == Some(sim::Item::Pistol) && !b.prone { 1.0 } else { 0.0 },
            blow: (b.swing * 2.0).clamp(0.0, 1.0),
            crouch: f32::from(u8::from(b.crouch)),
            lean: 0.0,
            // Нечётный номер: ползёт лицом вниз.
            seed: k * 2 + 1,
            flat: b.down || b.prone,
        };
        show(Who::Person(k), p, 0.0, &mut commands, &mut joints);
    }
    for (l, mut spot) in &mut lamps {
        let on = now.people.get(l.0).is_some_and(|p| p.light && !p.down);
        spot.intensity = if on { 700_000.0 } else { 0.0 };
    }

    // Бутылки летят по одной-две: проще держать столько же сущностей.
    for e in c.bottles.drain(now.bottles.len().min(c.bottles.len())..) {
        commands.entity(e).despawn();
    }
    for (i, p) in now.bottles.iter().enumerate() {
        let from = was.bottles.get(i).copied().unwrap_or(*p);
        let spin = Quat::from_rotation_x(now.time * 14.0 + i as f32);
        let at = Transform::from_translation(between(from, *p, t)).with_rotation(spin);
        match c.bottles.get(i) {
            Some(e) => {
                if let Ok(mut b) = joints.get_mut(*e) {
                    *b = at;
                }
            }
            None => c.bottles.push(commands.spawn((Mesh3d(w.bottle.clone()), MeshMaterial3d(w.glass.clone()), at)).id()),
        }
    }
}

fn clear(mut commands: Commands, mut crowd: ResMut<Crowd>) {
    for f in crowd.all.drain() {
        commands.entity(f.1.root).despawn();
    }
    for e in crowd.bottles.drain(..) {
        commands.entity(e).despawn();
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Crowd>()
        .add_systems(Startup, setup)
        .add_systems(Update, figures.after(crate::player::camera).run_if(in_state(Phase::Play)))
        .add_systems(OnExit(Phase::Play), clear);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turn_takes_short_way() {
        assert!((turn(0.1, TAU - 0.1, 0.5)).abs() < 1e-5);
        assert!((turn(3.0, -3.0, 0.5) - PI).abs() < 1e-5);
    }
}
