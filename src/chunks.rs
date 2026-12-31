//! Чанки вокруг игрока: какие строить, какие перестроить после изменения блоков, какие убрать.
//! Сетки собираются в фоне, в главном потоке только снимается копия блоков и ставятся готовые сетки.
use crate::{
    Phase,
    decor::{Trim, tier},
    look::Looks,
    measure::{Did, tell},
    player::Eye,
    quality::Quality,
    mesher::{Buf, Detail, LEVELS, PAD, Region, S, VAST, build, home_of, vast},
    film::{Shot, Spot},
    finale::Film,
    session::Session,
    taste::Tastes,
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
use std::{sync::Arc, time::Instant};
use world::{B, NX, NZ, World};

/// Сколько столбов чанков ставить за кадр: больше — заметны рывки.
const PER_FRAME: usize = 6;
/// Сколько граней отправлять в видеопамять за кадр, пока вокруг игрока пусто: под занавесом рывков не видно.
const HASTE: usize = 60_000;
/// И сколько потом, на ходу. Десять тысяч граней — это около миллисекунды рисующего потока, поэтому тяжёлый столб уходит
/// по сетке за кадр, а на место встаёт весь сразу, когда ушла последняя.
const CALM: usize = 12_000;
/// Пусто — это когда нет столба ближе стольких чанков. Опустело — спешим, пока не соберётся всё.
const BARE: i32 = 2;

/// Слой и свет в вершине по байту вместо чисел с плавающей точкой: сетки города втрое легче.
pub const TINT: MeshVertexAttribute = MeshVertexAttribute { format: VertexFormat::Unorm8x4, ..Mesh::ATTRIBUTE_COLOR };

type Key = (i32, i32);
/// Видов сеток в чанке: сплошное, дырявое, прозрачное, трава, вода, два яруса редкой травы.
const KINDS: usize = 7;
/// Ярусы травы «Очень далеко»: вид сетки, с какого расстояния начинает уходить в землю и где её уже не видно, м.
const SODS: [(usize, f32, f32); 3] = [(3, 20.0, 64.0), (5, 48.0, 116.0), (6, 84.0, 180.0)];
/// Выше этого трава не растёт, м.
pub const TALL: f32 = 0.9;
type Ready = [[Option<(Load, Aabb)>; KINDS]; LEVELS];
/// Собранная сетка: ещё у нас или уже в пути в видеопамять. Число — сколько в ней граней.
enum Load {
    Here(Box<Mesh>, usize),
    Sent(Handle<Mesh>),
}
/// Отправить, сколько ещё можно в этот кадр. Отдаёт, всё ли ушло. Одну сетку за кадр отправляет любую, иначе самая большая не ушла бы никогда.
fn send<'a>(list: impl Iterator<Item = &'a mut (Load, Aabb)>, meshes: &mut Assets<Mesh>, sent: &mut usize, most: usize) -> bool {
    for (l, _) in list {
        if let Load::Here(_, n) = l {
            let n = *n;
            if *sent > 0 && *sent + n > most {
                return false;
            }
            *sent += n;
            tell(Did::Meshes, 1);
            tell(Did::Quads, n);
            let Load::Here(m, _) = std::mem::replace(l, Load::Sent(Handle::default())) else { unreachable!() };
            *l = Load::Sent(meshes.add(*m));
        }
    }
    true
}
fn load(b: Buf) -> Option<(Load, Aabb)> {
    let n = b.quads();
    mesh(b).map(|(mut m, aabb)| {
        // Нормаль в четырёх байтах вместо двенадцати: вершина легче на пятую часть, шейдер её разворачивает сам.
        m.compress_normals().expect("нормали есть у каждой сетки");
        (Load::Here(Box::new(m), n), aabb)
    })
}

/// Столбы и плитки этого кадра на местах.
#[derive(SystemSet, Clone, PartialEq, Eq, Hash, Debug)]
pub struct Placed;

/// Столб чанков: сущности по высоте и виду сетки.
#[derive(Default)]
struct Column {
    parts: [[Option<Entity>; KINDS]; LEVELS],
    detail: Detail,
    trim: Trim,
    sod: u8,
    /// Собран посреди плана финальной сцены: ждёт склейки, до неё на этом месте даль.
    late: bool,
}

struct Job {
    key: Key,
    detail: Detail,
    trim: Trim,
    sod: u8,
    task: Task<(Ready, Built)>,
    /// Собрано, но в этот кадр уже не поместилось.
    ready: Option<(Ready, Built)>,
    /// Готово и ждёт склейки финальной сцены.
    held: bool,
}
/// Цена одного столба: время сборки и число граней.
struct Built {
    secs: f32,
    quads: usize,
}

/// Плитка дальнего города: несколько столбов одной сеткой. Рядом на её месте стоят подробные столбы, а она спрятана.
#[derive(Default)]
struct Tile {
    parts: [Option<Entity>; 3],
    /// Собрана хотя бы раз.
    built: bool,
    /// Блоки с тех пор изменились.
    old: bool,
    /// Столбы на этом месте нужны подробные.
    close: bool,
    /// Но не сейчас: пока их прячет плитка.
    spare: bool,
    shown: bool,
}
type Laid = [Option<(Load, Aabb)>; 3];
struct Paving {
    key: Key,
    task: Task<(Laid, usize)>,
    ready: Option<(Laid, usize)>,
}

#[derive(Resource, Default)]
pub struct Chunks {
    done: HashMap<Key, Column>,
    tastes: Option<Arc<Tastes>>,
    tiles: HashMap<Key, Tile>,
    paving: Vec<Paving>,
    /// Рядом с игроком всё стоит: новое отправляем понемногу.
    calm: bool,
    /// Скольких плиток вдали ещё нет или они устарели.
    lack: usize,
    /// Граней в плитках.
    far_quads: usize,
    jobs: Vec<Job>,
    stale: HashSet<Key>,
    /// Какой план финальной сцены идёт.
    shot: Option<Shot>,
    /// К этой сцене город уже собран: дальше меняем его только на склейках.
    ripe: bool,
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
    /// Построен и показан.
    pub fn shows(&self, k: (i32, i32)) -> bool {
        self.done.get(&k).is_some_and(|c| !c.late)
    }
    /// Видят ли сейчас этот столб: он есть и не спрятан под плиткой дали.
    fn seen(&self, k: Key) -> bool {
        self.shows(k) && self.tiles.get(&tile_of(k)).is_none_or(|t| !t.shown)
    }
    /// Всё в пределах видимости построено и нет ждущих перестройки.
    pub fn settled(&self) -> bool {
        self.jobs.iter().all(|j| j.held) && self.stale.is_empty() && !self.done.is_empty() && self.lack == 0
    }
    pub fn report(&self) -> String {
        let n = self.built.max(1);
        format!("столбов {}, чанков {}, сборка столба в среднем {:.1} мс, худшая {:.1} мс, граней {}; вдали плиток {}, граней {}", self.built, self.built * LEVELS, self.secs * 1000.0 / n as f32, self.worst * 1000.0, self.quads, self.tiles.values().filter(|t| t.built).count(), self.far_quads)
    }
}

/// С какого расстояния до столба мебель и отделка лепятся с круглыми рёбрами и мелочью, м. Дальше стоят они же, но реже гранями.
/// Простой набор обходится редкими везде, поэтому на подходе у него ничего не меняется.
const NEAR: f32 = 12.0;
/// А отсюда хватает и грубых: в точку экрана здесь помещается сантиметра четыре.
const ACROSS: f32 = 36.0;
/// Отошли на столько дальше — лишнее убираем, м.
const SLACK: f32 = 6.0;
/// Квадрат расстояния в чанках, до которого деревья остаются ветками, дальше кроны облаками.
const TREES: i32 = 4;
/// С такой дальности, в чанках, город за `Quality::near` рисуется плитками. Меньше — одними столбами.
pub const VAST_FROM: i32 = 11;
/// Расстояние по земле до столба чанков.
fn gap(p: [f32; 3], k: Key) -> f32 {
    span(p, k, S)
}
/// То же до квадрата со стороной n.
fn span(p: [f32; 3], k: Key, n: i32) -> f32 {
    let side = |v: f32, k: i32| ((k * n) as f32 - v).max(v - ((k + 1) * n) as f32).max(0.0);
    side(p[0], k.0).hypot(side(p[2], k.1))
}
/// Плитка, в которой стоит столб, и столбы плитки.
fn tile_of(k: Key) -> Key {
    (k.0.div_euclid(VAST), k.1.div_euclid(VAST))
}
fn columns(t: Key) -> impl Iterator<Item = Key> {
    (0..VAST * VAST).map(move |i| (t.0 * VAST + i % VAST, t.1 * VAST + i / VAST))
}
/// Годится ли собранная отделка: now — какая нужна здесь, back — какая ещё терпима, y — высота игрока.
fn fits(got: Trim, now: Trim, back: Trim, y: f32) -> bool {
    let rank = |t: Trim| match t { Trim::None => 0, Trim::Plain => 1, Trim::Big(_) => 2, Trim::Full(_) => 3 };
    match (got, now) {
        // Этаж меняем, когда с него сошли совсем, а не на каждой ступеньке у перекрытия.
        (Trim::Full(t), Trim::Full(_)) | (Trim::Big(Some(t)), Trim::Big(Some(_))) => (-1.5..5.5).contains(&(y - (t * world::FLOOR + 1) as f32)),
        (Trim::Full(_), _) => matches!(back, Trim::Full(_)),
        (_, Trim::Full(_)) => false,
        _ => got == now || rank(got) > rank(now) && rank(back) >= rank(got),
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
    let quads = m.iter().map(|m| m.solid.quads() + m.cut.quads() + m.clear.quads() + m.grass.quads() + m.water.quads() + m.thin.iter().map(Buf::quads).sum::<usize>()).sum();
    let ready = m.map(|m| {
        let [a, b] = m.thin;
        [m.solid, m.cut, m.clear, m.grass, m.water, a, b].map(load)
    });
    (ready, Built { secs: t.elapsed().as_secs_f32(), quads })
}

fn place(commands: &mut Commands, looks: &Looks, col: &mut Column, key: Key, ready: Ready, hide: bool) {
    for (level, kinds) in ready.into_iter().enumerate() {
        for (kind, m) in kinds.into_iter().enumerate() {
            let slot = &mut col.parts[level][kind];
            let Some((Load::Sent(m), aabb)) = m else {
                if let Some(e) = slot.take() {
                    commands.entity(e).despawn();
                }
                continue;
            };
            let m = Mesh3d(m);
            if let Some(e) = *slot {
                commands.entity(e).insert((m, aabb));
                continue;
            }
            let at = Transform::from_xyz((key.0 * S) as f32, (level as i32 * S) as f32, (key.1 * S) as f32);
            let mut e = commands.spawn((m, aabb, at));
            match kind {
                0 => e.insert(MeshMaterial3d(looks.solid.clone())),
                2 => e.insert(MeshMaterial3d(looks.clear.clone())),
                4 => e.insert(MeshMaterial3d(looks.water.clone())),
                _ => e.insert(MeshMaterial3d(looks.cut.clone())),
            };
            if kind >= 2 {
                e.insert(NotShadowCaster);
            }
            if hide {
                e.insert(Visibility::Hidden);
            }
            *slot = Some(e.id());
        }
    }
}

/// Поставить собранную плитку. Пока её не показали, она спрятана.
fn lay(commands: &mut Commands, looks: &Looks, t: &mut Tile, key: Key, laid: Laid) {
    for (kind, (slot, m)) in t.parts.iter_mut().zip(laid).enumerate() {
        let Some((Load::Sent(m), aabb)) = m else {
            if let Some(e) = slot.take() {
                commands.entity(e).despawn();
            }
            continue;
        };
        let m = Mesh3d(m);
        if let Some(e) = *slot {
            commands.entity(e).insert((m, aabb));
            continue;
        }
        let at = Transform::from_xyz((key.0 * VAST * S) as f32, 0.0, (key.1 * VAST * S) as f32);
        let mut e = commands.spawn((m, aabb, at, if t.shown { Visibility::Inherited } else { Visibility::Hidden }));
        match kind {
            0 => e.insert(MeshMaterial3d(looks.solid.clone())),
            1 => e.insert(MeshMaterial3d(looks.cut.clone())),
            _ => e.insert((MeshMaterial3d(looks.water.clone()), NotShadowCaster)),
        };
        *slot = Some(e.id());
    }
    t.built = true;
}

fn update(mut commands: Commands, mut chunks: ResMut<Chunks>, mut session: ResMut<Session>, mut meshes: ResMut<Assets<Mesh>>, looks: Res<Looks>, quality: Res<Quality>, film: Res<Film>, mut rays: ResMut<crate::trace::Rays>) {
    let (c, reach) = (&mut *chunks, quality.reach());
    // В финальной сцене камера летит быстро, и дома менялись бы на глазах. Поэтому всё новое готовится заранее, а на место встаёт
    // на склейке, вместе с новым планом.
    let shot = film.shot.map(|s| s.0).filter(|_| film.on);
    // Первый план выходит из глаз игрока без склейки.
    let cut = shot != c.shot && c.shot.is_some();
    if c.shot.is_none() {
        // Из боя всё вокруг уже стоит. А с сохранения сцена идёт с середины: пока город не собран, прятать нечего.
        c.ripe = shot == Some(Shot::Wheel) && c.calm;
    } else {
        c.ripe |= c.settled();
    }
    c.shot = shot;
    let hold = film.on && !cut && c.ripe;
    if cut {
        for (k, col) in c.done.iter_mut().filter(|c| c.1.late) {
            col.late = false;
            let under = c.tiles.get(&tile_of(*k)).is_some_and(|t| t.shown);
            for e in col.parts.iter().flatten().flatten().filter(|_| !under) {
                commands.entity(*e).insert(Visibility::Inherited);
            }
        }
    }
    // Готовое: отправляем понемногу, ставим по нескольку столбов за кадр.
    let (mut placed, mut sent, most) = (0, 0, if c.calm { CALM } else { HASTE });
    let mut jobs = std::mem::take(&mut c.jobs);
    jobs.retain_mut(|j| {
        if placed >= PER_FRAME && !cut || sent >= most {
            return true;
        }
        if j.ready.is_none() {
            j.ready = check_ready(&mut j.task);
        }
        let Some(r) = &mut j.ready else { return true };
        // Видимый столб меняется только на склейке. В видеопамять он уходит сразу.
        let gone = send(r.0.iter_mut().flatten().flatten(), &mut meshes, &mut sent, most);
        j.held = gone && hold && c.seen(j.key);
        if !gone || j.held {
            return true;
        }
        let Some((ready, b)) = j.ready.take() else { return true };
        let under = c.tiles.get(&tile_of(j.key)).is_some_and(|t| t.shown);
        let late = hold && !c.has(j.key);
        let col = c.done.entry(j.key).or_default();
        (col.detail, col.trim, col.sod, col.late) = (j.detail, j.trim, j.sod, col.late || late);
        let hide = under || col.late;
        place(&mut commands, &looks, col, j.key, ready, hide);
        placed += 1;
        c.built += 1;
        c.secs += b.secs;
        c.worst = c.worst.max(b.secs);
        c.quads += b.quads;
        false
    });
    c.jobs = jobs;
    c.paving.retain_mut(|j| {
        if placed >= PER_FRAME || sent >= most {
            return true;
        }
        if j.ready.is_none() {
            j.ready = check_ready(&mut j.task);
        }
        let Some((laid, n)) = j.ready.take_if(|r| send(r.0.iter_mut().flatten(), &mut meshes, &mut sent, most)) else { return true };
        if let Some(t) = c.tiles.get_mut(&j.key) {
            lay(&mut commands, &looks, t, j.key, laid);
            placed += 1;
            c.far_quads += n;
        }
        false
    });
    tell(Did::Placed, placed);

    let me = session.now().people[session.me()].p;
    let here = ((me[0] as i32).div_euclid(S), (me[2] as i32).div_euclid(S));
    let vast_on = reach >= VAST_FROM;
    // В финальной сцене город нужен там, где камера сейчас и где она скоро будет. Кругов бывает два, поэтому они меньше.
    // С плитками дали виден и так весь город, а подробные места на всю сцену одни и те же.
    let at = |p: &Vec3| ((p.x as i32).div_euclid(S), (p.z as i32).div_euclid(S));
    let foci: Vec<Key> = match film.on {
        true if vast_on => film.stay.iter().map(|s| at(&s.at)).collect(),
        true => film.foci.iter().map(at).collect(),
        false => vec![here],
    };
    let reach = if film.on && !vast_on { reach.min(6) } else { reach };
    let far = |k: &Key| foci.iter().map(|h| (k.0 - h.0).pow(2) + (k.1 - h.1).pow(2)).min().unwrap_or(i32::MAX);
    // Блок мог измениться, пока столб собирается: тогда он соберётся ещё раз.
    let dirty = session.take_dirty();
    rays.touch(&dirty);
    for d in dirty {
        for k in touched(d[0], d[2]) {
            if let Some(t) = c.tiles.get_mut(&tile_of(k)) {
                t.old = true;
            }
        }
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
    let spots = if film.on { film.stay.clone() } else { vec![Spot { at: me.into(), near: quality.near(), now: true }] };
    let whole = if film.on { NX / S } else { reach };
    tiles(&mut commands, c, me, &spots, vast_on.then_some(whole), hold);
    let gone: Vec<Key> = c.done.keys().filter(|_| !hold).filter(|k| if vast_on { c.tiles.get(&tile_of(**k)).is_none_or(|t| t.shown && !t.close) } else { far(k) > (reach + 1).pow(2) }).copied().collect();
    for k in gone {
        for e in c.done.remove(&k).into_iter().flat_map(|c| c.parts).flatten().flatten() {
            commands.entity(e).despawn();
        }
        c.stale.remove(&k);
    }

    // Квадрат расстояния до столба решает, насколько он подробный.
    let lush = quality.grass();
    let fine = quality.fine();
    let detail = |d: i32| match d <= fine {
        _ if lush.is_some_and(|g| d <= g * g) => Detail::Lush,
        true => Detail::Fine,
        false if d <= TREES || vast_on => Detail::Trees,
        false => Detail::Far,
    };
    let meadow = quality.meadow();
    // slack — насколько дальше нужного трава ещё терпима.
    let sod = |k: &Key, slack: f32| if meadow { SODS.map(|s| u8::from(gap(me, *k) < s.2 + slack)) } else { [0; 3] };
    let sod = |k: &Key, slack: f32| sod(k, slack)[0] + sod(k, slack)[2];
    // Мелочи и круглые рёбра в комнатах видны только вблизи и на своём этаже с соседними.
    let level = tier(me[1] as i32);
    // Простой набор лепит всё на шаг грубее.
    let trim = |k: &Key, d: i32, slack: f32| match (gap(me, *k) - slack, quality.whole()) {
        (g, true) if g < NEAR => Trim::Full(level),
        (g, true) if d <= fine && g < ACROSS => Trim::Big(None),
        (g, false) if g < NEAR => Trim::Big(Some(level)),
        _ if d <= fine => Trim::Plain,
        _ => Trim::None,
    };
    // Подошли ближе — нужны подробности, отошли с запасом — лишние убираем.
    for (k, col) in &c.done {
        let d = far(k);
        let back = ((d as f32).sqrt() - 1.0).max(0.0).powi(2) as i32;
        if col.detail < detail(d) || col.detail > detail(back) || col.sod < sod(k, 0.0) || col.sod > sod(k, 24.0) || !fits(col.trim, trim(k, d, 0.0), trim(k, back, SLACK), me[1]) {
            c.stale.insert(*k);
        }
    }

    let on_map = |k: &Key| (0..NX / S).contains(&k.0) && (0..NZ / S).contains(&k.1);
    // Занавес поднимается, когда собрано всё, поэтому до тех пор спешим.
    c.calm = (c.calm || c.settled()) && (film.on || foci.iter().all(|h| (-BARE..=BARE).flat_map(|x| (-BARE..=BARE).map(move |z| (h.0 + x, h.1 + z))).all(|k| !on_map(&k) || c.done.contains_key(&k))));

    let pool = AsyncComputeTaskPool::get();
    let free = (pool.thread_num() * 2).saturating_sub(c.jobs.iter().filter(|j| j.ready.is_none()).count());
    if free == 0 {
        return;
    }
    // Снимок мира один на все столбы этого кадра: город в нём общий, свои только изменённые куски.
    let mut world: Option<Arc<World>> = None;
    // Чей где ремонт, считаем один раз по городу, каким его построили: пробитая стена обоев не меняет.
    let tastes = c.tastes.get_or_insert_with(|| Arc::new(Tastes::of(session.seed(), session.city().size))).clone();
    let tastes = &*tastes;
    let mut plot = |k: Key| {
        let w = world.get_or_insert_with(|| Arc::new(session.world().clone())).clone();
        let mut r = Region::plot(k.0 * S, k.1 * S).graded(session.city()).owned(tastes).with(&session.city().cars).marked(session.marks());
        r.models = quality.models();
        (w, r)
    };
    let busy = |k: &Key| c.jobs.iter().any(|j| j.key == *k);
    // Сначала перестройка того, что уже видно, потом новое по близости.
    let mut want: Vec<(bool, i32, Key)> = c.stale.iter().filter(|k| !busy(k)).map(|k| (false, far(k), *k)).collect();
    if vast_on {
        let near = c.tiles.iter().filter(|t| t.1.close).flat_map(|t| columns(*t.0));
        want.extend(near.filter(|k| !c.done.contains_key(k) && !busy(k)).map(|k| (true, far(&k), k)));
    }
    for h in foci.iter().filter(|_| !vast_on) {
        for x in -reach..=reach {
            for z in -reach..=reach {
                let k = (h.0 + x, h.1 + z);
                if on_map(&k) && x * x + z * z <= reach * reach && !c.done.contains_key(&k) && !busy(&k) {
                    want.push((true, x * x + z * z, k));
                }
            }
        }
    }
    want.sort_unstable();
    want.dedup_by_key(|w| w.2);
    // Даль подождёт: плитки берутся за то, что осталось от ближних столбов.
    let spare = free.saturating_sub(want.len()).min(pool.thread_num() * 2 - c.paving.len().min(pool.thread_num() * 2));
    for (_, d, key) in want.into_iter().take(free) {
        c.stale.remove(&key);
        let (w, mut r) = plot(key);
        // Запас, чтобы пучки появились ещё под землёй.
        let sod = sod(&key, 8.0);
        r.sod = sod;
        let (detail, trim, rich) = (detail(d), trim(&key, d, 0.0), quality.whole());
        tell(Did::Asked, 1);
        c.jobs.push(Job { key, detail, trim, sod, task: pool.spawn(async move { compute(r.fill(&w), detail, trim, rich) }), ready: None, held: false });
    }
    if spare == 0 || c.lack == 0 {
        return;
    }
    let paved = |k: &Key| c.paving.iter().any(|j| j.key == *k);
    let mut todo: Vec<(i32, Key)> = c.tiles.iter().filter(|(k, t)| t.lacks() && !paved(k)).map(|(k, _)| (span(me, *k, S * VAST) as i32, *k)).collect();
    todo.sort_unstable();
    for (_, key) in todo.into_iter().take(spare) {
        if let Some(t) = c.tiles.get_mut(&key) {
            t.old = false;
        }
        let list: Vec<_> = columns(key).map(|k| { let (w, mut r) = plot(k); r.coarse = quality.coarse(); (w, r) }).collect();
        let rich = quality.whole();
        let task = pool.spawn(async move {
            let m = vast(list.into_iter().map(|(w, r)| r.fill(&w)), rich);
            let n = m.iter().map(Buf::quads).sum();
            (m.map(load), n)
        });
        c.paving.push(Paving { key, task, ready: None });
    }
}

/// На сколько трава яруса ушла в землю на расстоянии d, м.
fn sunk((_, from, to): (usize, f32, f32), d: f32) -> f32 {
    let t = ((d - from) / (to - from)).clamp(0.0, 1.0);
    TALL * t * t * (3.0 - 2.0 * t)
}
/// Трава «Очень далеко» редеет без границы: каждый ярус столба опущен и чуть наклонён так, что уходит в землю тем глубже, чем дальше от глаз.
fn sink(chunks: Res<Chunks>, quality: Res<Quality>, eye: Single<&Transform, With<Eye>>, mut all: Query<&mut Transform, Without<Eye>>) {
    let on = quality.meadow();
    if !on && !quality.is_changed() {
        return;
    }
    let me = eye.translation;
    let side = S as f32;
    for (k, col) in &chunks.done {
        for (level, kinds) in col.parts.iter().enumerate() {
            for s in SODS {
                let Some(mut t) = kinds[s.0].and_then(|e| all.get_mut(e).ok()) else { continue };
                let base = Vec3::new(k.0 as f32, level as f32, k.1 as f32) * side;
                let at = |x: f32, z: f32| if on { sunk(s, (base.x + x * side - me.x).hypot(base.z + z * side - me.z)) } else { 0.0 };
                let (a, b, c, d) = (at(0.0, 0.0), at(1.0, 0.0), at(0.0, 1.0), at(1.0, 1.0));
                let (gx, gz) = ((b + d - a - c) / 2.0 / side, (c + d - a - b) / 2.0 / side);
                let low = (a + b + c + d) / 4.0 - (gx + gz) * side / 2.0;
                let want = Transform { translation: base - Vec3::Y * low, rotation: Quat::from_rotation_arc(Vec3::Y, Vec3::new(gx, 1.0, gz).normalize()), scale: Vec3::ONE };
                if want.translation.distance_squared(t.translation) > 1e-6 {
                    *t = want;
                }
            }
        }
    }
}

impl Tile {
    /// Плитку пора собрать: на её месте даль, а сетки нет или она старая.
    fn lacks(&self) -> bool {
        (!self.close || self.spare) && (!self.built || self.old)
    }
}

/// Какие места заняты столбами, а какие плитками. Смена происходит за один кадр, когда новое уже собрано целиком: ни дыр, ни двойных стен.
/// spots — вокруг каких мест город подробный. reach — дальность в чанках, None — плиток нет вовсе.
/// hold — ничего не менять там, где что-то уже видно.
fn tiles(commands: &mut Commands, c: &mut Chunks, me: [f32; 3], spots: &[Spot], reach: Option<i32>, hold: bool) {
    let side = S * VAST;
    // На самой большой дальности виден весь город, из любого угла.
    let edge = reach.map_or(-1.0, |r| if r * S >= NX { f32::MAX } else { (r * S) as f32 });
    for k in (0..(NX / side) * (NZ / side)).map(|i| (i % (NX / side), i / (NX / side))) {
        if span(me, k, side) < edge {
            c.tiles.entry(k).or_default();
        }
    }
    c.lack = 0;
    let done = &mut c.done;
    c.tiles.retain(|k, t| {
        let away = span(me, *k, side);
        if edge < 0.0 || away > edge + side as f32 {
            t.parts.iter().flatten().for_each(|e| commands.entity(*e).despawn());
            // Столбы под ней больше никто не прячет.
            if t.shown {
                show(commands, done, *k, true);
            }
            return false;
        }
        let slack = if t.close { S as f32 } else { 0.0 };
        let within = |s: &Spot| span(s.at.into(), *k, side) < s.near + slack;
        t.close = spots.iter().any(within);
        let now = spots.iter().any(|s| s.now && within(s));
        t.spare = t.close && !now;
        let full = columns(*k).all(|k| done.contains_key(&k));
        let on = t.built && if now { !full } else if t.close { true } else { !(t.old && full) };
        if on != t.shown && !(hold && if t.shown { t.built } else { full }) {
            t.shown = on;
            for e in t.parts.iter().flatten() {
                commands.entity(*e).insert(if on { Visibility::Inherited } else { Visibility::Hidden });
            }
            show(commands, done, *k, !on);
        }
        c.lack += usize::from(t.lacks());
        true
    });
    c.lack += c.paving.len();
}
fn show(commands: &mut Commands, done: &HashMap<Key, Column>, k: Key, on: bool) {
    for e in columns(k).filter_map(|k| done.get(&k)).flat_map(|c| c.parts).flatten().flatten() {
        commands.entity(e).insert(if on { Visibility::Inherited } else { Visibility::Hidden });
    }
}

/// Новая партия — новый город.
fn clear(mut commands: Commands, mut chunks: ResMut<Chunks>) {
    for e in chunks.tiles.drain().flat_map(|(_, t)| t.parts).flatten() {
        commands.entity(e).despawn();
    }
    for e in chunks.done.drain().flat_map(|(_, c)| c.parts).flatten().flatten() {
        commands.entity(e).despawn();
    }
    *chunks = Chunks::default();
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Chunks>().add_systems(Update, (update, sink).chain().in_set(Placed).after(crate::finale::Directed).run_if(in_state(Phase::Play))).add_systems(OnExit(Phase::Play), clear);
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
        let big = Trim::Big(None);
        assert!(fits(full(2), big, full(2), 9.0) && !fits(full(2), big, big, 9.0));
        assert!(!fits(Trim::None, big, big, 9.0) && !fits(big, full(2), full(2), 9.0) && fits(big, big, big, 9.0));
        assert!(fits(big, Trim::Plain, big, 9.0) && !fits(big, Trim::Plain, Trim::Plain, 9.0) && !fits(Trim::Plain, big, big, 9.0));
        let own = |t| Trim::Big(Some(t));
        assert!(fits(own(2), own(2), own(2), 9.0) && fits(own(2), own(3), own(3), 13.4) && !fits(own(2), own(3), own(3), 15.0) && fits(own(2), Trim::Plain, own(2), 9.0));
        assert!(gap([40.0, 9.0, 10.0], (0, 0)) == 8.0 && gap([10.0, 9.0, 10.0], (0, 0)) == 0.0);
    }
}
