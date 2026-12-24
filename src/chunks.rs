//! Чанки вокруг игрока: какие строить, какие перестроить после изменения блоков, какие убрать.
//! Сетки собираются в фоне, в главном потоке только снимается копия блоков и ставятся готовые сетки.
use crate::{
    Phase,
    decor::{Trim, tier},
    look::Looks,
    quality::Quality,
    mesher::{Buf, Detail, LEVELS, PAD, Region, S, build, home_of},
    finale::Film,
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
use world::{B, NX, NZ};

/// Сколько столбов чанков ставить за кадр: больше — заметны рывки.
const PER_FRAME: usize = 6;
/// И сколько граней: квартал с мебелью весит как десяток пустых, по нескольку таких за кадр видеокарта не проглотит.
const QUADS_PER_FRAME: usize = 60_000;

/// Слой и свет в вершине по байту вместо чисел с плавающей точкой: сетки города втрое легче.
pub const TINT: MeshVertexAttribute = MeshVertexAttribute { format: VertexFormat::Unorm8x4, ..Mesh::ATTRIBUTE_COLOR };

type Key = (i32, i32);
/// Видов сеток в чанке: сплошное, дырявое, прозрачное, трава, вода.
const KINDS: usize = 5;
type Ready = [[Option<(Mesh, Aabb)>; KINDS]; LEVELS];

/// Столб чанков: сущности по высоте и виду сетки.
#[derive(Default)]
struct Column {
    parts: [[Option<Entity>; KINDS]; LEVELS],
    detail: Detail,
    trim: Trim,
}

struct Job {
    key: Key,
    detail: Detail,
    trim: Trim,
    task: Task<(Ready, Built)>,
    /// Собрано, но в этот кадр уже не поместилось.
    ready: Option<(Ready, Built)>,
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
    /// Построен ли этот столб.
    pub fn has(&self, k: (i32, i32)) -> bool {
        self.done.contains_key(&k)
    }
    /// Всё в пределах видимости построено и нет ждущих перестройки.
    pub fn settled(&self) -> bool {
        self.jobs.is_empty() && self.stale.is_empty() && !self.done.is_empty()
    }
    pub fn report(&self) -> String {
        let n = self.built.max(1);
        format!("столбов {}, чанков {}, сборка столба в среднем {:.1} мс, худшая {:.1} мс, граней {}", self.built, self.built * LEVELS, self.secs * 1000.0 / n as f32, self.worst * 1000.0, self.quads)
    }
}

/// С какого расстояния до столба видно мелочи в его комнатах, а простому набору и мебель в их глубине, м. Порог один, чтобы столб перестраивался один раз.
const NEAR: f32 = 12.0;
/// Отошли на столько дальше — лишнее убираем, м.
const SLACK: f32 = 6.0;
/// Квадрат расстояния в чанках, до которого деревья остаются ветками, дальше кроны облаками.
const TREES: i32 = 4;
/// Расстояние по земле до столба чанков.
fn gap(p: [f32; 3], k: Key) -> f32 {
    let side = |v: f32, k: i32| ((k * S) as f32 - v).max(v - ((k + 1) * S) as f32).max(0.0);
    side(p[0], k.0).hypot(side(p[2], k.1))
}
/// Годится ли собранная отделка: now — какая нужна здесь, back — какая ещё терпима, y — высота игрока.
fn fits(got: Trim, now: Trim, back: Trim, y: f32) -> bool {
    match (got, now) {
        // Этаж меняем, когда с него сошли совсем, а не на каждой ступеньке у перекрытия.
        (Trim::Full(t), Trim::Full(_)) => (-1.5..5.5).contains(&(y - (t * world::FLOOR + 1) as f32)),
        (Trim::Full(_), _) => matches!(back, Trim::Full(_)),
        (_, Trim::Full(_)) => false,
        (Trim::Big, Trim::None) => back != Trim::None,
        _ => got == now,
    }
}

/// Столбы, которые меняются вместе с блоком: свет расходится на `PAD` клеток.
fn touched(x: i32, z: i32) -> impl Iterator<Item = Key> {
    let span = |v: i32| (v - PAD).div_euclid(S)..=(v + PAD).div_euclid(S);
    span(x).flat_map(move |a| span(z).map(move |b| (a, b)))
}

pub fn mesh(b: Buf) -> Option<(Mesh, Aabb)> {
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

fn compute(r: Region, detail: Detail, trim: Trim, rich: bool) -> (Ready, Built) {
    let t = Instant::now();
    let m = build(&r, detail, trim, rich);
    let quads = m.iter().map(|m| m.solid.quads() + m.cut.quads() + m.clear.quads() + m.grass.quads() + m.water.quads()).sum();
    let ready = m.map(|m| [mesh(m.solid), mesh(m.cut), mesh(m.clear), mesh(m.grass), mesh(m.water)]);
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
            let at = Transform::from_xyz((key.0 * S) as f32, (level as i32 * S) as f32, (key.1 * S) as f32);
            let mut e = commands.spawn((m, aabb, at));
            match [&looks.solid, &looks.cut, &looks.clear, &looks.cut].get(kind) {
                Some(look) => e.insert(MeshMaterial3d((*look).clone())),
                None => e.insert(MeshMaterial3d(looks.water.clone())),
            };
            if kind >= 2 {
                e.insert(NotShadowCaster);
            }
            *slot = Some(e.id());
        }
    }
}

fn update(mut commands: Commands, mut chunks: ResMut<Chunks>, mut session: ResMut<Session>, mut meshes: ResMut<Assets<Mesh>>, looks: Res<Looks>, quality: Res<Quality>, film: Res<Film>, mut rays: ResMut<crate::trace::Rays>) {
    let (c, reach) = (&mut *chunks, quality.reach());
    // Готовое: ставим по нескольку столбов за кадр.
    let (mut placed, mut quads) = (0, 0);
    c.jobs.retain_mut(|j| {
        if placed >= PER_FRAME {
            return true;
        }
        if j.ready.is_none() {
            j.ready = check_ready(&mut j.task);
        }
        // Предел считаем вместе с самим столбом: два тяжёлых за кадр не ставим, один ставим любой.
        let Some((ready, b)) = j.ready.take_if(|r| placed == 0 || quads + r.1.quads <= QUADS_PER_FRAME) else { return true };
        let col = c.done.entry(j.key).or_default();
        (col.detail, col.trim) = (j.detail, j.trim);
        place(&mut commands, &mut meshes, &looks, col, j.key, ready);
        placed += 1;
        quads += b.quads;
        c.built += 1;
        c.secs += b.secs;
        c.worst = c.worst.max(b.secs);
        c.quads += b.quads;
        false
    });

    let me = session.now().people[session.me()].p;
    let here = ((me[0] as i32).div_euclid(S), (me[2] as i32).div_euclid(S));
    // В финальной сцене город нужен там, где камера сейчас и где она скоро будет. Кругов бывает два, поэтому они меньше.
    let foci: Vec<Key> = if film.on { film.foci.iter().map(|p| ((p.x as i32).div_euclid(S), (p.z as i32).div_euclid(S))).collect() } else { vec![here] };
    let reach = if film.on { reach.min(6) } else { reach };
    let far = |k: &Key| foci.iter().map(|h| (k.0 - h.0).pow(2) + (k.1 - h.1).pow(2)).min().unwrap_or(i32::MAX);
    // Блок мог измениться, пока столб собирается: тогда он соберётся ещё раз.
    let dirty = session.take_dirty();
    rays.touch(&dirty);
    for d in dirty {
        c.stale.extend(touched(d[0], d[2]).filter(|k| c.done.contains_key(k) || c.jobs.iter().any(|j| j.key == *k)));
    }
    // Обысканный ящик света не меняет: перестраиваем один его столб. Машина рисуется в столбе своего угла.
    let marked = session.take_restocked();
    if !marked.is_empty() && !(c.done.is_empty() && c.jobs.is_empty()) {
        let city = session.city();
        for b in marked {
            let k = home_of(if city.w.get(b) == B::Trunk { city.cars.iter().find(|a| a.has(b)).map_or(b, |a| a.at) } else { b });
            if c.done.contains_key(&k) || c.jobs.iter().any(|j| j.key == k) {
                c.stale.insert(k);
            }
        }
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
    let fine = quality.fine();
    let detail = |k: &Key, d: i32, room: f32| match d <= fine {
        _ if lush.is_some_and(|g| d <= g * g) => Detail::Lush,
        true if quality.rich() || gap(me, *k) < room => Detail::Fine,
        true => Detail::Mid,
        false if d <= TREES => Detail::Trees,
        false => Detail::Far,
    };
    // Мелочи в комнатах видны только вблизи и на своём этаже с соседними.
    let level = tier(me[1] as i32);
    let trim = |k: &Key, d: i32, room: f32| match (gap(me, *k) < room, quality.rich()) {
        (true, true) => Trim::Full(level),
        (false, true) if d <= fine => Trim::Big,
        (true, false) => Trim::Big,
        _ => Trim::None,
    };
    // Подошли ближе — нужны подробности, отошли с запасом — лишние убираем.
    for (k, col) in &c.done {
        let d = far(k);
        let back = ((d as f32).sqrt() - 1.0).max(0.0).powi(2) as i32;
        if col.detail < detail(k, d, NEAR) || col.detail > detail(k, back, NEAR + SLACK) || !fits(col.trim, trim(k, d, NEAR), trim(k, back, NEAR + SLACK), me[1]) {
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
    for h in &foci {
        for x in -reach..=reach {
            for z in -reach..=reach {
                let k = (h.0 + x, h.1 + z);
                let on_map = (0..NX / S).contains(&k.0) && (0..NZ / S).contains(&k.1);
                if on_map && x * x + z * z <= reach * reach && !c.done.contains_key(&k) && !busy(&k) {
                    want.push((true, x * x + z * z, k));
                }
            }
        }
    }
    want.sort_unstable();
    want.dedup_by_key(|w| w.2);
    for (_, d, key) in want.into_iter().take(free) {
        c.stale.remove(&key);
        let r = Region::cut(session.world(), key.0 * S, key.1 * S).graded(session.city()).with(&session.city().cars).marked(session.marks());
        let (detail, trim, rich) = (detail(&key, d, NEAR), trim(&key, d, NEAR), quality.trim());
        c.jobs.push(Job { key, detail, trim, task: pool.spawn(async move { compute(r, detail, trim, rich) }), ready: None });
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

    /// На лестнице у перекрытия отделка не перестраивается туда-сюда.
    #[test]
    fn trim_keeps_on_stairs() {
        let full = |t| Trim::Full(t);
        assert!(fits(full(2), full(2), full(2), 9.0) && fits(full(2), full(3), full(3), 13.4) && !fits(full(2), full(3), full(3), 15.0));
        assert!(fits(full(2), Trim::Big, full(2), 9.0) && !fits(full(2), Trim::Big, Trim::Big, 9.0));
        assert!(!fits(Trim::None, Trim::Big, Trim::Big, 9.0) && !fits(Trim::Big, full(2), full(2), 9.0) && fits(Trim::Big, Trim::Big, Trim::Big, 9.0));
        assert!(gap([40.0, 9.0, 10.0], (0, 0)) == 8.0 && gap([10.0, 9.0, 10.0], (0, 0)) == 0.0);
    }
}
