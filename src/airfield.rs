//! Аэродром части в партии: борт 41 на стоянке, хлам на полосе и как его убирают, генератор и прожекторы.
//! Где что стоит, решает `citygen::Field`, что уже сделано — `sim::StoryView`. Всё это отдельные сущности, а не куски города:
//! вещи едут, самолёт взлетает. Модель самолёта — `plane`, хлама — `litter`, звук — `din`.
use crate::{
    Phase,
    cars,
    chunks::TINT,
    din::{Din, Hum, RADIAL, Thuds},
    dust::{Puff, Puffs, Shade},
    hull::{mesh, rod},
    litter::{Go, Part, coast, dirt, noise_of, parts, pose, trash},
    look::{Looks, ModelSkin, tag},
    plane::{Plane, Pose},
    player::Eye,
    session::{Person, Session},
    shapes::{Block, Ink, Solid, Stuff, solid},
};
use bevy::{
    asset::RenderAssetUsages,
    light::NotShadowCaster,
    mesh::{Indices, PrimitiveTopology, VertexAttributeValues},
    prelude::*,
};
use citygen::{Auto, Junk, Litter, Model, Need, State};
use sim::{Item, Stage, StoryView};
use std::f32::consts::{FRAC_PI_2, PI};
use world::{Cell, G, Rng};

/// Дальше этого хлам не рисуем: в тумане от него несколько точек.
const FAR: f32 = 190.0;

/// Всё, что поставил этот модуль: убирается вместе с партией.
#[derive(Component)]
struct Kept;
/// Самолёт на стоянке. Финальная сцена забирает его себе: вставляет `Directed` и дальше меняет `Plane` сама.
#[derive(Component)]
pub struct Parked;
#[derive(Component)]
pub struct Directed;
/// Полная канистра у колеса, по счёту.
#[derive(Component)]
struct Can(u32);
/// Прожектор на мачте и его стекло.
#[derive(Component)]
struct Flood;
#[derive(Component)]
struct Lens;
#[derive(Component)]
struct Genset;

/// Одна вещь на полосе: где она сейчас и как едет.
struct Thing {
    kind: Junk,
    root: Entity,
    parts: Vec<(Entity, Part)>,
    /// Место вещи до уборки, +X к обочине.
    base: Transform,
    /// Путь до обочины и какая его доля проходит в руках.
    way: f32,
    far: f32,
    walk: bool,
    /// Доля работы на экране догоняет настоящую.
    done: f32,
    /// Пройдено метров, скорость, сколько секунд её тянут.
    x: f32,
    v: f32,
    heave: f32,
    /// Отпустили: сколько секунд катится сама и откуда.
    free: Option<(f32, f32)>,
    /// Обходит человека, который стоит на пути, м вдоль полосы.
    dodge: f32,
    /// Встала окончательно.
    rest: bool,
    puff: f32,
    /// Где ещё не бывало этой вещи, остаётся чистый бетон, а за ней — след.
    mark: Entity,
}
#[derive(Resource, Default)]
struct Strip {
    list: Vec<Thing>,
    r: Option<Rng>,
    /// Сводка уже приходила: дальше всё, что убирают, видно в движении.
    known: bool,
}
impl Strip {
    fn dice(&mut self) -> &mut Rng {
        self.r.get_or_insert_with(|| Rng::new(17))
    }
}

/// Поворот, при котором +X смотрит вдоль (x, z).
fn along(x: f32, z: f32) -> Quat {
    Quat::from_rotation_y((-z).atan2(x))
}
fn on(c: Cell) -> Vec3 {
    Vec3::new(c[0] as f32 + 0.5, c[1] as f32, c[2] as f32 + 0.5)
}

/// Где стоит самолёт: нос к полосе, колёса под мотором.
pub fn stand(f: &citygen::Field) -> (Vec3, f32) {
    let (c, side) = f.plane;
    let (ahead, yaw) = [(Vec3::NEG_Z, 0.0), (Vec3::Z, PI), (Vec3::NEG_X, FRAC_PI_2), (Vec3::X, -FRAC_PI_2)][side as usize % 4];
    // Середина корпуса — на краю клетки, от неё до колёс ещё почти три метра.
    (on(c) + ahead * 2.4, yaw)
}

/// Сетка сгоревшей машины из тех же кусков, что у машин в городе. Лежит вдоль X, начало посередине на земле.
fn wreck(look: u8) -> Mesh {
    let a = Auto { at: [i32::from(look), 0, i32::from(look) * 3], model: if look.is_multiple_of(2) { Model::Sedan } else { Model::Wagon }, state: State::Burnt, paint: look % citygen::PAINTS, along: false, flip: look & 4 != 0, yaw: 0 };
    let (mut pos, mut normal, mut uv, mut tint, mut index) = (vec![], vec![], vec![], vec![], vec![]);
    for q in cars::car(&a, if look & 8 != 0 { crate::home::Mark::Bare } else { crate::home::Mark::Shut }, cars::Lod::Full, false) {
        let k = pos.len() as u32;
        for i in 0..4 {
            let p = q.at[i];
            pos.push([p[0] - 2.0, p[1], p[2] - 1.0]);
            normal.push(q.normal[i]);
            uv.push(q.uv[i]);
            // Открытое небо, ламп нет, под днищем темнее.
            tint.push([255, 0, (255.0 * (0.4 + 0.6 * (p[1] / 0.6).min(1.0))) as u8, q.layer as u8]);
        }
        index.extend([0, 1, 2, 0, 2, 3].map(|i| i + k));
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normal)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_attribute(TINT, VertexAttributeValues::Unorm8x4(tint))
        .with_inserted_indices(Indices::U32(index))
}

/// Генератор на полозьях: кожух с жалюзи, щиток, труба, бак.
fn genset() -> Solid {
    let paint = Ink::new([0.30, 0.20, 0.03], Stuff::Paint).rough(0.7);
    let dark = Ink::new([0.025, 0.025, 0.025], Stuff::Paint).rough(0.8);
    let steel = Ink::new([0.25, 0.25, 0.26], Stuff::Steel);
    let b = |x: f32, y: f32, z: f32, s: [f32; 3], i: Ink| Block::new([x, y, z], s, i);
    let mut v = vec![b(0.0, 0.66, 0.0, [1.70, 0.86, 0.78], paint).bevel(0.05), b(0.0, 1.12, 0.0, [1.30, 0.10, 0.60], paint.dim(0.85)).bevel(0.04)];
    for z in [-0.32, 0.32] {
        v.push(b(0.0, 0.11, z, [1.95, 0.10, 0.09], dark));
        for x in [-0.7, 0.7] {
            v.push(b(x, 0.20, z, [0.10, 0.12, 0.09], dark));
        }
        for k in 0..8 {
            v.push(b(0.38, 0.40 + k as f32 * 0.065, z * 1.235, [0.72, 0.022, 0.02], dark));
        }
    }
    // Щиток с приборами и рубильником на обеих длинных сторонах.
    for s in [-1.0f32, 1.0] {
        v.push(b(-0.48, 0.80, s * 0.40, [0.52, 0.38, 0.025], dark));
        for x in [-0.62, -0.48, -0.34] {
            v.push(b(x, 0.88, s * 0.416, [0.10, 0.10, 0.012], Ink::new([0.5, 0.5, 0.45], Stuff::Paint)).tube(2));
        }
        v.push(b(-0.48, 0.71, s * 0.43, [0.045, 0.13, 0.045], Ink::new([0.4, 0.03, 0.02], Stuff::Paint)));
    }
    v.push(rod(Vec3::new(0.62, 1.10, 0.12), Vec3::new(0.62, 1.52, 0.12), 0.09, steel.dim(0.5)));
    v.push(rod(Vec3::new(0.62, 1.50, 0.12), Vec3::new(0.78, 1.60, 0.12), 0.09, steel.dim(0.5)));
    v.push(b(-0.35, 1.19, 0.0, [0.12, 0.05, 0.12], dark).tube(1));
    solid(&v)
}
/// Голова прожектора: два ящика со стёклами на поворотной раме, светят на −Z.
fn flood() -> Solid {
    let dark = Ink::new([0.05, 0.052, 0.05], Stuff::Paint).rough(0.7);
    let mut v = vec![Block::new([0.0, -0.18, 0.10], [1.25, 0.06, 0.06], dark), Block::new([0.0, -0.32, 0.10], [0.08, 0.30, 0.08], dark)];
    for x in [-0.36, 0.36] {
        v.push(Block::new([x, 0.08, 0.05], [0.56, 0.44, 0.20], dark).bevel(0.03));
        v.push(Block::new([x, 0.33, -0.10], [0.58, 0.02, 0.24], dark));
        for k in 0..5 {
            v.push(Block::new([x - 0.2 + k as f32 * 0.1, 0.08, 0.17], [0.015, 0.36, 0.06], dark));
        }
    }
    solid(&v)
}

fn raise(mut commands: Commands, s: Res<Session>, mut strip: ResMut<Strip>, skin: Res<ModelSkin>, looks: Res<Looks>, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>) {
    *strip = Strip::default();
    let f = &s.city().field;
    if f.hull.is_empty() {
        return;
    }
    let rules = sim::Rules::standard();
    let (at, yaw) = stand(f);
    commands.spawn((Kept, Parked, Plane(Pose::parked(at, yaw)))).with_child((Din { what: Hum::Radial, loud: 0.0, pitch: 1.0, reach: 34.0 }, Transform::from_xyz(0.0, 2.1, -2.6)));
    // Канистры встают рядком у левого колеса, под крылом.
    let can = meshes.add(crate::shapes::model(&crate::props::blocks(Item::Fuel)));
    let turn = Quat::from_rotation_y(yaw);
    for k in 0..rules.story.needs.iter().find(|n| n.0 == Need::Fuel).map_or(0, |n| n.1) {
        let p = at + turn * Vec3::new(-2.35 - 0.24 * k as f32, 0.0, -0.35 + 0.07 * (k % 2) as f32);
        commands.spawn((Kept, Can(k), Mesh3d(can.clone()), MeshMaterial3d(skin.0.clone()), tag(0.9, 0.0, 0), Transform::from_translation(p).with_rotation(turn * Quat::from_rotation_y(1.4 + 0.3 * k as f32)), Visibility::Hidden));
    }

    // Генератор и прожекторы.
    if let [a, b, ..] = f.gen_set[..] {
        let d = on(b) - on(a);
        let p = (on(a) + on(b)) * 0.5;
        commands
            .spawn((Kept, Genset, Mesh3d(meshes.add(mesh(&genset(), 1.6))), MeshMaterial3d(skin.0.clone()), tag(1.0, 0.0, 0), Transform::from_translation(p).with_rotation(along(d.x, d.z))))
            .with_child((Din { what: Hum::Diesel, loud: 0.0, pitch: 1.0, reach: 12.0 }, Transform::from_xyz(0.0, 0.7, 0.0)));
    }
    let head = meshes.add(mesh(&flood(), 1.6));
    let pane = meshes.add(Rectangle::new(0.48, 0.36));
    let glass = |on: f32| StandardMaterial { base_color: Color::linear_rgb(0.12, 0.13, 0.13), emissive: LinearRgba::rgb(9.0 * on, 8.6 * on, 7.6 * on), perceptual_roughness: 0.15, ..default() };
    let lit = mats.add(glass(1.0));
    let axis = (on(f.run[0]), on(f.run[1]));
    for (k, m) in f.masts.iter().enumerate() {
        let from = on(*m) + Vec3::Y * 1.42;
        // Светят на полосу и на подход к самолёту: каждый в свою сторону от ближней точки.
        let dir = (axis.1 - axis.0).normalize_or(Vec3::X);
        let near = axis.0 + dir * (from - axis.0).dot(dir);
        let to = near + dir * (if k % 2 == 0 { -1.0 } else { 1.0 }) * 16.0;
        let t = Transform::from_translation(from).looking_at(to, Vec3::Y);
        commands.spawn((Kept, Mesh3d(head.clone()), MeshMaterial3d(skin.0.clone()), tag(1.0, 0.0, 0), t)).with_children(|c| {
            for x in [-0.36, 0.36] {
                c.spawn((Lens, Mesh3d(pane.clone()), MeshMaterial3d(lit.clone()), Transform::from_xyz(x, 0.08, -0.062).with_rotation(Quat::from_rotation_y(PI)), NotShadowCaster, Visibility::Hidden));
            }
            c.spawn((Flood, SpotLight { intensity: 0.0, range: 62.0, outer_angle: 0.62, inner_angle: 0.34, color: Color::srgb(1.0, 0.96, 0.88), ..default() }, Transform::from_xyz(0.0, 0.1, -0.2)));
        });
    }

    // Хлам.
    let scrape = mats.add(StandardMaterial { base_color: Color::linear_rgba(0.012, 0.010, 0.008, 0.34), alpha_mode: AlphaMode::Blend, perceptual_roughness: 1.0, reflectance: 0.0, depth_bias: 4.0, ..default() });
    for l in &f.junk {
        let (thing, root) = lay(&mut commands, l, &rules.story.junk[&l.kind], &skin, &looks, &mut meshes, &scrape);
        commands.entity(root).insert(Kept);
        strip.list.push(thing);
    }
    // Сор вокруг каждой вещи, одной сеткой на всю полосу.
    if let (Some(r), Some(first)) = (f.strip.first(), f.junk.first()) {
        let mut dice = Rng::new(u64::from(first.look) + 91);
        let (w, d) = ((r.x1 - r.x0 + 1) as f32, (r.z1 - r.z0 + 1) as f32);
        let mid = Vec3::new(r.x0 as f32 + w / 2.0, (G + 1) as f32, r.z0 as f32 + d / 2.0);
        let mut all = Solid::default();
        for l in &f.junk {
            let at = Vec3::new((l.r.x0 + l.r.x1 + 1) as f32 / 2.0, mid.y, (l.r.z0 + l.r.z1 + 1) as f32 / 2.0) - mid;
            // Поперёк — по всей ширине, вдоль — рядом с вещью.
            let (at, size) = if w < d { (Vec3::new(0.0, 0.0, at.z), (w * 0.92, 7.0)) } else { (Vec3::new(at.x, 0.0, 0.0), (7.0, d * 0.92)) };
            all.add(&trash(&mut dice, size.0, size.1).moved(Transform::from_translation(at)));
        }
        commands.spawn((Kept, Mesh3d(meshes.add(all.mesh())), MeshMaterial3d(skin.0.clone()), tag(1.0, 0.0, 0), Transform::from_translation(mid), NotShadowCaster));
    }
}

fn lay(commands: &mut Commands, l: &Litter, haul: &sim::Haul, skin: &ModelSkin, looks: &Looks, meshes: &mut Assets<Mesh>, scrape: &Handle<StandardMaterial>) -> (Thing, Entity) {
    let mid = Vec3::new((l.r.x0 + l.r.x1 + 1) as f32 / 2.0, (G + 1) as f32, (l.r.z0 + l.r.z1 + 1) as f32 / 2.0);
    let by = Vec3::new(l.by.0 as f32, 0.0, l.by.1 as f32);
    let base = Transform::from_translation(mid).with_rotation(along(by.x, by.z));
    let root = commands.spawn((base, Visibility::default())).id();
    let mut all = vec![];
    if l.kind == Junk::Car {
        let part = Part { solid: Solid::default(), rest: Transform::from_rotation(Quat::from_rotation_y(0.10 * (f32::from(l.look) / 128.0 - 1.0))), go: Go::Push, late: 0.0, aside: Vec3::ZERO, twist: 0.16 * (f32::from(l.look % 16) / 8.0 - 1.0) };
        let e = commands.spawn((Mesh3d(meshes.add(wreck(l.look))), MeshMaterial3d(looks.solid.clone()), pose(&part, 0.0, 1.0, 0.0, 0.0))).id();
        all.push((e, part));
    }
    for p in parts(l) {
        let e = commands.spawn((Mesh3d(meshes.add(mesh(&p.solid, 1.3))), MeshMaterial3d(skin.0.clone()), tag(1.0, 0.0, 0), pose(&p, 0.0, 1.0, 0.0, 0.0))).id();
        all.push((e, p));
    }
    for (e, _) in &all {
        commands.entity(root).add_child(*e);
    }
    // След волочения: две царапины, которые тянутся за вещью.
    let mark = commands.spawn((Transform::from_xyz(0.0, 0.012, 0.0).with_scale(Vec3::new(1e-3, 1.0, 1.0)), Visibility::Hidden)).id();
    if let Some(m) = scratches(l.kind) {
        commands.entity(mark).insert((Mesh3d(meshes.add(m)), MeshMaterial3d(scrape.clone()), NotShadowCaster));
    }
    commands.entity(root).add_child(mark);
    let sound = commands.spawn((Din { what: Hum::Haul(noise_of(l.kind)), loud: 0.0, pitch: 1.0, reach: 11.0 }, Transform::default())).id();
    commands.entity(root).add_child(sound);
    (Thing { kind: l.kind, root, parts: all, base, way: by.length(), far: haul.far, walk: haul.walk, done: 0.0, x: 0.0, v: 0.0, heave: 0.0, free: None, dodge: 0.0, rest: false, puff: 0.0, mark }, root)
}
/// Полоски длиной 1 вдоль X: где вещь касается бетона. None — вещь бетон не царапает.
fn scratches(k: Junk) -> Option<Mesh> {
    let lines: &[(f32, f32)] = match k {
        Junk::Car => &[(-0.68, 0.13), (0.68, 0.13), (0.10, 0.03)],
        Junk::Hedgehog => &[(-0.5, 0.035), (0.2, 0.03), (0.55, 0.04)],
        Junk::Mast => &[(-0.15, 0.03), (0.15, 0.03), (-0.21, 0.02)],
        Junk::Sheet => &[(-0.7, 0.02), (-0.4, 0.02), (0.1, 0.02), (0.6, 0.03)],
        Junk::Crates => &[(-0.72, 0.05), (-0.12, 0.04), (0.16, 0.05), (0.76, 0.04)],
        _ => return None,
    };
    let (mut pos, mut index) = (vec![], vec![]);
    for (z, w) in lines {
        let k = pos.len() as u32;
        pos.extend([[0.0, 0.0, z - w / 2.0], [0.0, 0.0, z + w / 2.0], [1.0, 0.0, z + w / 2.0], [1.0, 0.0, z - w / 2.0]]);
        index.extend([0, 1, 2, 0, 2, 3].map(|i| i + k));
    }
    let n = pos.len();
    Some(Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos).with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0f32, 1.0, 0.0]; n]).with_inserted_indices(Indices::U32(index)))
}

impl Thing {
    /// Кадр: story — доля работы 0..1 и убрана ли вещь. Отвечает, легла ли она только что.
    fn step(&mut self, dt: f32, hauled: f32, cleared: bool, people: &[Person]) -> bool {
        if self.rest {
            return false;
        }
        let was = self.x;
        if self.free.is_none() {
            // Доля приходит ступенями по двадцатой: догоняем плавно, пока работа идёт.
            self.done += (hauled - self.done).max(0.0) * (1.0 - (-dt * 9.0).exp());
            let part = if self.walk { self.done } else { self.done * self.done };
            self.x = self.x.max(self.way * self.far * part);
            if cleared {
                self.free = Some((0.0, self.x));
                self.dodge = self.clear_of(people);
            }
        }
        let mut landed = false;
        if let Some((t, from)) = &mut self.free {
            *t += dt;
            let left = ((self.way - *from) / self.way.max(0.01)).max(0.05);
            let k = (*t / (coast(self.kind) * left.sqrt()).max(0.15)).min(1.0);
            self.x = *from + (self.way - *from) * (1.0 - (1.0 - k).powf(2.2));
            if k >= 1.0 {
                (self.x, self.rest, landed) = (self.way, true, true);
            }
        }
        let v = (self.x - was) / dt.max(1e-4);
        self.v += (v - self.v) * (1.0 - (-dt * 14.0).exp());
        self.heave += dt * (self.v / 0.4).min(1.0);
        landed
    }
    /// Кто-то стоит на пути катящейся вещи: она пройдёт сбоку от него.
    fn clear_of(&self, people: &[Person]) -> f32 {
        let half = self.kind.size().1 as f32 / 2.0 + 0.6;
        let back = self.base.compute_affine().inverse();
        for p in people.iter().filter(|p| p.here && !p.down) {
            let q = back.transform_point3(p.p.into());
            if q.x > self.x - 0.3 && q.x < self.way + 1.0 && q.z.abs() < half {
                return -(q.z + 1e-3).signum() * (half - q.z.abs() + 0.5);
            }
        }
        0.0
    }
    /// Сдвиг вбок сейчас: к середине свободного пути полный, у обочины возвращается.
    fn side(&self) -> f32 {
        let from = self.free.map_or(self.x, |f| f.1);
        let u = ((self.x - from) / (self.way - from).max(0.01)).clamp(0.0, 1.0);
        self.dodge * (u * PI).sin()
    }
}

fn haul(time: Res<Time>, s: Res<Session>, mut strip: ResMut<Strip>, mut puffs: ResMut<Puffs>, mut thuds: ResMut<Thuds>, mut places: Query<(&mut Transform, &mut Visibility), Without<Eye>>, eye: Single<&Transform, With<Eye>>, kids: Query<&Children>, mut dins: Query<&mut Din>) {
    let dt = time.delta_secs();
    let now = s.now();
    let Some(story) = &now.story else { return };
    // Вошли в идущую партию: убранное уже лежит на обочине.
    let begin = !std::mem::replace(&mut strip.known, true);
    let mut dice = std::mem::replace(strip.dice(), Rng::new(1));
    for (i, t) in strip.list.iter_mut().enumerate() {
        let cleared = story.cleared.get(i).is_some_and(|c| *c);
        let hauled = story.hauled.get(i).map_or(0.0, |h| f32::from(*h) / 20.0);
        if begin && t.x == 0.0 && cleared {
            (t.x, t.rest, t.free) = (t.way, true, Some((9.0, t.way)));
        } else if begin {
            t.done = hauled;
        }
        let far = t.base.translation.distance_squared(eye.translation);
        if let Ok((_, mut seen)) = places.get_mut(t.root) {
            seen.set_if_neq(if far < FAR * FAR { Visibility::Inherited } else { Visibility::Hidden });
        }
        let idle = t.rest && t.v == 0.0;
        let landed = t.step(dt, hauled, cleared, &now.people);
        if t.rest && !landed {
            t.v = 0.0;
        }
        if !(idle || !begin && t.v.abs() < 1e-4 && !landed && t.x == 0.0) || begin {
            let side = t.side();
            for (e, p) in &t.parts {
                if let Ok((mut at, _)) = places.get_mut(*e) {
                    let mut q = pose(p, t.x, t.way, t.v, t.heave);
                    q.translation.z += side;
                    *at = q;
                }
            }
            if let Ok((mut at, mut seen)) = places.get_mut(t.mark) {
                // Царапины начинаются под серединой вещи и кончаются под ней же.
                at.scale.x = t.x.max(1e-3);
                seen.set_if_neq(if t.x > 0.3 { Visibility::Inherited } else { Visibility::Hidden });
            }
        }
        // Пыль: чем быстрее едет, тем гуще, летит из-под заднего края.
        let (dust, rusty) = dirt(t.kind);
        let half = t.kind.size().0 as f32 / 2.0;
        let wide = t.kind.size().1 as f32 / 2.0;
        let aside = t.side();
        let base = t.base;
        let mut blow = |v: f32, at: f32, puffs: &mut Puffs, size: f32| {
            let mut r = || dice.f() * 2.0 - 1.0;
            let from = Vec3::new(at + r() * 0.4 * half, 0.10, r() * wide * 0.8 + aside);
            let shade = if rusty && r() > 0.4 { Shade::Rust } else { Shade::Dust };
            puffs.add(Puff { at: base.transform_point(from), v: base.rotation * Vec3::new(v * 0.35 + r() * 0.3, 0.25 + 0.25 * r().abs(), r() * 0.45), drag: 1.8, lift: 0.10, size: 0.22 * size, grow: 0.95 * size, life: 1.5 + 0.7 * r().abs(), shade, thin: 0.42 });
        };
        if t.v > 0.15 && far < 60.0 * 60.0 {
            t.puff += dt * dust * (6.0 + 9.0 * t.v.min(3.0));
            while t.puff >= 1.0 {
                t.puff -= 1.0;
                blow(t.v, t.x - half * 0.7, &mut puffs, 1.0);
            }
        }
        if landed && far < 60.0 * 60.0 {
            for _ in 0..(6.0 + 8.0 * dust) as usize {
                blow(0.8, t.x, &mut puffs, 1.35);
            }
            thuds.add(noise_of(t.kind), t.base.transform_point(Vec3::X * t.x), 0.75);
        }
        // Звук едет вместе с вещью: у стоящей молчит.
        for k in kids.get(t.root).into_iter().flatten() {
            if let Ok(mut d) = dins.get_mut(*k) {
                let to = if t.rest { 0.0 } else { (t.v / 1.6).clamp(0.0, 1.0).sqrt() * 0.8 };
                let next = d.loud + (to - d.loud) * (1.0 - (-dt * if to > d.loud { 18.0 } else { 9.0 }).exp());
                if (next - d.loud).abs() > 1e-4 || d.loud > 0.0 {
                    d.loud = if next < 0.004 { 0.0 } else { next };
                    d.pitch = 0.86 + 0.10 * t.v.min(3.0);
                }
                if let Ok((mut at, _)) = places.get_mut(*k) {
                    at.translation = Vec3::new(t.x, 0.3, 0.0);
                }
            }
        }
    }
    strip.r = Some(dice);
}

/// Что из сводки видно на самолёте.
fn shown(story: &StoryView, was: Pose, time: f32) -> Pose {
    let have = |n: Need| story.needs.iter().find(|x| x.0 == n).is_some_and(|x| x.1 > 0);
    let warm = f32::from(story.warm) / 100.0;
    let choke = f32::from(story.choke) / 100.0;
    // Захлёбывается: обороты проваливаются рывками.
    let cough = if choke > 0.05 { choke * 0.16 * (0.5 + 0.5 * (time * 13.0).sin() * (time * 5.3).sin()).powi(2) } else { 0.0 };
    let power = if story.motor { 0.34 + 0.10 * warm - cough } else { 0.0 };
    Pose { cover: !story.motor && story.needs.iter().all(|n| n.1 == 0), magneto: have(Need::Magneto), battery: have(Need::Battery), power, warm: if choke > 0.2 { warm.min(0.35) } else { warm }, lights: story.motor, door: if story.stage == Stage::Flown { 0.0 } else { 1.0 }, elevator: if story.motor { 0.6 } else { -0.35 }, ..was }
}
fn serve(time: Res<Time>, s: Res<Session>, mut puffs: ResMut<Puffs>, mut plane: Query<(&mut Plane, &Children), (With<Parked>, Without<Directed>)>, taken: Query<&Children, (With<Directed>, Without<Genset>)>, mut dins: Query<&mut Din>, mut cans: Query<(&Can, &mut Visibility), (Without<Lens>, Without<Flood>)>, mut lens: Query<&mut Visibility, With<Lens>>, mut floods: Query<&mut SpotLight, With<Flood>>, gen_set: Query<(&Transform, &Children), With<Genset>>, mut glow: Local<f32>, mut smoke: Local<f32>) {
    let Some(story) = &s.now().story else { return };
    let (t, dt) = (time.elapsed_secs(), time.delta_secs());
    for (mut p, kids) in &mut plane {
        let to = shown(story, p.0, t);
        if p.0 != to {
            p.0 = to;
        }
        for k in kids {
            if let Ok(mut d) = dins.get_mut(*k) {
                // Мотор набирает голос вместе с винтом.
                let turns = (to.power * 27.0 / RADIAL).max(0.3);
                d.pitch += (turns - d.pitch) * (dt * 1.6).min(1.0);
                d.loud += (if to.power > 0.0 { 0.95 } else { 0.0 } - d.loud) * (dt * 2.4).min(1.0);
            }
        }
    }
    // Самолёт забрала финальная сцена: голос мотора теперь у неё.
    for kids in &taken {
        for k in kids {
            if let Ok(mut d) = dins.get_mut(*k) {
                d.loud *= (-dt * 4.0).exp();
            }
        }
    }
    let fuel = story.needs.iter().find(|n| n.0 == Need::Fuel).map_or(0, |n| n.1);
    for (c, mut v) in &mut cans {
        v.set_if_neq(if c.0 < fuel { Visibility::Inherited } else { Visibility::Hidden });
    }
    // Лампы разгораются секунду, у холодного генератора свет подрагивает.
    *glow = (*glow + if story.lamps { dt } else { -dt * 3.0 }).clamp(0.0, 1.0);
    for mut v in &mut lens {
        v.set_if_neq(if *glow > 0.1 { Visibility::Inherited } else { Visibility::Hidden });
    }
    let power = 7_500_000.0 * *glow * *glow * (0.985 + 0.015 * (t * 31.0).sin());
    for mut l in &mut floods {
        if l.intensity != power {
            l.intensity = power;
        }
    }
    for (at, kids) in &gen_set {
        for k in kids {
            if let Ok(mut d) = dins.get_mut(*k) {
                d.loud = 0.55 * *glow;
                d.pitch = 0.6 + 0.4 * *glow;
            }
        }
        *smoke += dt * 7.0 * *glow;
        while *smoke >= 1.0 {
            *smoke -= 1.0;
            puffs.add(Puff { at: at.transform_point(Vec3::new(0.80, 1.62, 0.12)), v: Vec3::new(0.3 * (t * 1.7).sin(), 0.9, 0.3 * (t * 2.3).cos()), drag: 0.8, lift: 0.25, size: 0.12, grow: 0.9, life: 1.6, shade: Shade::Soot, thin: 0.4 });
        }
    }
}

/// Краски города пересобрали: машина на полосе должна взять новые.
fn repaint(looks: Res<Looks>, strip: Res<Strip>, mut mats: Query<&mut MeshMaterial3d<crate::look::BlockMaterial>>) {
    if looks.is_changed() {
        for (e, _) in strip.list.iter().filter(|t| t.kind == Junk::Car).flat_map(|t| &t.parts) {
            if let Ok(mut m) = mats.get_mut(*e) {
                m.0 = looks.solid.clone();
            }
        }
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Strip>()
        .add_systems(OnEnter(Phase::Play), raise)
        .add_systems(Update, (haul, serve, repaint).run_if(in_state(Phase::Play)))
        .add_systems(OnExit(Phase::Play), |mut c: Commands, mut strip: ResMut<Strip>, all: Query<Entity, With<Kept>>| {
            all.iter().for_each(|e| c.entity(e).despawn());
            *strip = Strip::default();
        });
}
