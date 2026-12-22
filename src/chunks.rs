//! Чанки вокруг игрока: какие строить, какие перестроить после изменения блоков, какие убрать.
//! Сетки собираются в фоне, в главном потоке только снимается копия блоков и ставятся готовые сетки.
use crate::{
    Phase,
    look::Looks,
    quality::Quality,
    mesher::{Buf, Detail, LEVELS, PAD, Region, S, build},
    session::Session,
};
use bevy::{
    asset::RenderAssetUsages,
    camera::primitives::Aabb,
    light::NotShadowCaster,
    mesh::{Indices, MeshVertexAttribute, PrimitiveTopology, VertexAttributeValues, VertexFormat},
    platform::collections::{HashMap, HashSet},
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, futures::check_ready},
};
use std::time::Instant;
use world::{NX, NZ};

/// До скольких чанков строить со всей мебелью и плавным светом. Дальше сетки проще.
const FINE: i32 = 4;
/// Сколько столбов чанков ставить за кадр: больше — заметны рывки.
const PER_FRAME: usize = 6;

/// Слой и свет в вершине по байту вместо чисел с плавающей точкой: сетки города втрое легче.
const TINT: MeshVertexAttribute = MeshVertexAttribute { format: VertexFormat::Unorm8x4, ..Mesh::ATTRIBUTE_COLOR };

type Key = (i32, i32);
/// Видов сеток в чанке: сплошное, дырявое, прозрачное, трава.
const KINDS: usize = 4;
type Ready = [[Option<(Mesh, Aabb)>; KINDS]; LEVELS];

/// Столб чанков: сущности по высоте и виду сетки.
#[derive(Default)]
struct Column {
    parts: [[Option<Entity>; KINDS]; LEVELS],
    detail: Detail,
}

struct Job {
    key: Key,
    detail: Detail,
    task: Task<(Ready, Built)>,
}
/// Цена одного столба: время сборки и число граней.
struct Built {
    secs: f32,
    quads: usize,
}

#[derive(Resource, Default)]
pub struct Chunks {
    done: HashMap<Key, Column>,
    jobs: Vec<Job>,
    stale: HashSet<Key>,
    /// Для отчёта в журнал: сколько столбов собрано, сколько времени и граней.
    built: usize,
    secs: f32,
    worst: f32,
    quads: usize,
}

impl Chunks {
    /// Всё в пределах видимости построено и нет ждущих перестройки.
    pub fn settled(&self) -> bool {
        self.jobs.is_empty() && self.stale.is_empty() && !self.done.is_empty()
    }
    pub fn report(&self) -> String {
        let n = self.built.max(1);
        format!("столбов {}, чанков {}, сборка столба в среднем {:.1} мс, худшая {:.1} мс, граней {}", self.built, self.built * LEVELS, self.secs * 1000.0 / n as f32, self.worst * 1000.0, self.quads)
    }
}

/// Столбы, которые меняются вместе с блоком: свет расходится на `PAD` клеток.
fn touched(x: i32, z: i32) -> impl Iterator<Item = Key> {
    let span = |v: i32| (v - PAD).div_euclid(S)..=(v + PAD).div_euclid(S);
    span(x).flat_map(move |a| span(z).map(move |b| (a, b)))
}

fn mesh(b: Buf) -> Option<(Mesh, Aabb)> {
    if b.is_empty() {
        return None;
    }
    let (lo, hi) = b.pos.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| (lo.min(Vec3::from(*p)), hi.max(Vec3::from(*p))));
    let m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, b.pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, b.normal)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, b.uv)
        .with_inserted_attribute(TINT, VertexAttributeValues::Unorm8x4(b.tint))
        .with_inserted_indices(Indices::U32(b.index));
    Some((m, Aabb::from_min_max(lo, hi)))
}

fn compute(r: Region, detail: Detail) -> (Ready, Built) {
    let t = Instant::now();
    let m = build(&r, detail);
    let quads = m.iter().map(|m| m.solid.quads() + m.cut.quads() + m.clear.quads() + m.grass.quads()).sum();
    let ready = m.map(|m| [mesh(m.solid), mesh(m.cut), mesh(m.clear), mesh(m.grass)]);
    (ready, Built { secs: t.elapsed().as_secs_f32(), quads })
}

fn place(commands: &mut Commands, meshes: &mut Assets<Mesh>, looks: &Looks, col: &mut Column, key: Key, ready: Ready) {
    for (level, kinds) in ready.into_iter().enumerate() {
        for (kind, m) in kinds.into_iter().enumerate() {
            let slot = &mut col.parts[level][kind];
            let Some((m, aabb)) = m else {
                if let Some(e) = slot.take() {
                    commands.entity(e).despawn();
                }
                continue;
            };
            let m = Mesh3d(meshes.add(m));
            if let Some(e) = *slot {
                commands.entity(e).insert((m, aabb));
                continue;
            }
            let look = [&looks.solid, &looks.cut, &looks.clear, &looks.cut][kind].clone();
            let at = Transform::from_xyz((key.0 * S) as f32, (level as i32 * S) as f32, (key.1 * S) as f32);
            let mut e = commands.spawn((m, aabb, MeshMaterial3d(look), at));
            if kind >= 2 {
                e.insert(NotShadowCaster);
            }
            *slot = Some(e.id());
        }
    }
}

fn update(mut commands: Commands, mut chunks: ResMut<Chunks>, mut session: ResMut<Session>, mut meshes: ResMut<Assets<Mesh>>, looks: Res<Looks>, quality: Res<Quality>) {
    let (c, reach) = (&mut *chunks, quality.reach());
    // Готовое: ставим по нескольку столбов за кадр.
    let mut placed = 0;
    c.jobs.retain_mut(|j| {
        if placed >= PER_FRAME {
            return true;
        }
        let Some((ready, b)) = check_ready(&mut j.task) else { return true };
        let col = c.done.entry(j.key).or_default();
        col.detail = j.detail;
        place(&mut commands, &mut meshes, &looks, col, j.key, ready);
        placed += 1;
        c.built += 1;
        c.secs += b.secs;
        c.worst = c.worst.max(b.secs);
        c.quads += b.quads;
        false
    });

    let me = session.now().people[session.me()].p;
    let here = ((me[0] as i32).div_euclid(S), (me[2] as i32).div_euclid(S));
    let far = |k: &Key| (k.0 - here.0).pow(2) + (k.1 - here.1).pow(2);
    // Блок мог измениться, пока столб собирается: тогда он соберётся ещё раз.
    for d in session.take_dirty() {
        c.stale.extend(touched(d[0], d[2]).filter(|k| c.done.contains_key(k) || c.jobs.iter().any(|j| j.key == *k)));
    }
    // Далёкое убираем с запасом в чанк, чтобы на границе не строить туда-сюда.
    let gone: Vec<Key> = c.done.keys().filter(|k| far(k) > (reach + 1).pow(2)).copied().collect();
    for k in gone {
        for e in c.done.remove(&k).into_iter().flat_map(|c| c.parts).flatten().flatten() {
            commands.entity(e).despawn();
        }
        c.stale.remove(&k);
    }

    // Квадрат расстояния до столба решает, насколько он подробный.
    let lush = quality.grass();
    let detail = |d: i32| if lush.is_some_and(|g| d <= g * g) { Detail::Lush } else if d <= FINE.pow(2) { Detail::Fine } else { Detail::Far };
    // Подошли ближе — нужны подробности, отошли с запасом — лишние убираем.
    for (k, col) in &c.done {
        let d = far(k);
        if col.detail < detail(d) || col.detail > detail(((d as f32).sqrt() - 1.0).max(0.0).powi(2) as i32) {
            c.stale.insert(*k);
        }
    }

    let pool = AsyncComputeTaskPool::get();
    let free = (pool.thread_num() * 2).saturating_sub(c.jobs.len());
    if free == 0 {
        return;
    }
    let busy = |k: &Key| c.jobs.iter().any(|j| j.key == *k);
    // Сначала перестройка того, что уже видно, потом новое по близости.
    let mut want: Vec<(bool, i32, Key)> = c.stale.iter().filter(|k| !busy(k)).map(|k| (false, far(k), *k)).collect();
    for x in -reach..=reach {
        for z in -reach..=reach {
            let k = (here.0 + x, here.1 + z);
            let on_map = (0..NX / S).contains(&k.0) && (0..NZ / S).contains(&k.1);
            if on_map && x * x + z * z <= reach * reach && !c.done.contains_key(&k) && !busy(&k) {
                want.push((true, x * x + z * z, k));
            }
        }
    }
    want.sort_unstable();
    for (_, d, key) in want.into_iter().take(free) {
        c.stale.remove(&key);
        let r = Region::cut(session.world(), key.0 * S, key.1 * S);
        let detail = detail(d);
        c.jobs.push(Job { key, detail, task: pool.spawn(async move { compute(r, detail) }) });
    }
}

/// Новая партия — новый город.
fn clear(mut commands: Commands, mut chunks: ResMut<Chunks>) {
    for e in chunks.done.drain().flat_map(|(_, c)| c.parts).flatten().flatten() {
        commands.entity(e).despawn();
    }
    *chunks = Chunks::default();
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Chunks>().add_systems(Update, update.run_if(in_state(Phase::Play))).add_systems(OnExit(Phase::Play), clear);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Блок у границы чанка перестраивает и соседа, в середине — только свой столб.
    #[test]
    fn border_touches_neighbour() {
        assert_eq!(touched(16, 16).collect::<Vec<_>>(), [(0, 0)]);
        assert_eq!(touched(31, 16).collect::<Vec<_>>(), [(0, 0), (1, 0)]);
        assert_eq!(touched(32, 32).count(), 4);
    }
}
