//! Лучи по сетке блоков: отражения в воде, лужах, стекле и железе на самых высоких настройках.
//!
//! Весь город лежит в видеопамяти объёмной текстурой, байт на клетку, и лучи идут прямо по ней (`shaders/trace.wesl`).
//! При входе в партию её собирает фоновый поток и отправляет по куску за кадр, потом уходят только изменённые блоки.
//! Лужи и мокрый блеск рисует отдельный проход поверх города (`shaders/wet.wesl`), воду и стёкла — их материалы.
//! Свет, отражённый стенами и землёй, копится в ещё одной объёмной текстуре, по нескольку срезов за кадр (`shaders/glow.wesl`).
//! Без трассировки ничего этого нет: у материалов на месте сетки точка.
use crate::{
    Phase,
    blocks::{ALL, L, LAYERS, face, full, leafy, lets_light},
    look::{BlockMaterial, Looks, ModelMaterial, ModelSkin},
    mist::{Fabric, Vane},
    player::Eye,
    quality::Quality,
    session::Session,
    sky::{Heaven, SkyParams},
    water::WaterMaterial,
    weather::{Gloom, Painted},
};
use bevy::{
    asset::{RenderAssetUsages, embedded_asset, load_embedded_asset},
    core_pipeline::{FullscreenShader, core_3d::main_opaque_pass_3d, schedule::{Core3d, Core3dSystems}},
    pbr::{MeshPipelineSystems, MeshPipelineViewLayoutKey, MeshPipelineViewLayouts, MeshViewBindGroup, ViewKeyCache, main_transmissive_pass_3d},
    prelude::*,
    render::{
        ExtractSchedule, MainWorld, Render, RenderApp, RenderStartup, RenderSystems,
        diagnostic::RecordDiagnostics,
        extract_component::{ExtractComponent, ExtractComponentPlugin},
        render_asset::RenderAssets,
        render_resource::{binding_types as kind, *},
        renderer::{RenderContext, RenderDevice, RenderQueue, ViewQuery},
        texture::{CachedTexture, GpuImage, TextureCache},
        view::{ExtractedView, ViewTarget},
    },
    shader::{ShaderDefVal, load_shader_library},
    tasks::AsyncComputeTaskPool,
};
use citygen::{Auto, State};
use std::{collections::HashMap, sync::{Arc, Mutex, atomic::{AtomicU32, Ordering}, mpsc::{Receiver, channel}}};
use world::{B, Cell, NX, NY, NZ, World};

/// Строка сетки над миром: высота, с которой в столбце открыто небо.
const TOP: usize = NY as usize;
/// Высота текстуры: мир и строка неба, кратно самому крупному кубу.
const TALL: usize = 80;
/// Уменьшенных копий вместе с самой сеткой: последняя — кубы 16³.
const LEVELS: u32 = 5;
/// Сторона куска, который уходит за раз.
const SLAB: usize = 16;
/// Кусков за кадр: 1,5 МБ каждый.
const PER_FRAME: usize = 2;
/// С этого номера в сетке идут кузова машин по краскам, последний — горелый.
const CARS: u8 = 200;

/// Объём отражённого света: кубы по 4 м, шесть сторон друг над другом. Числа те же, что в `trace.wesl`.
const GLOW: [u32; 3] = [NX as u32 / 4, 20 * 6, NZ as u32 / 4];
/// Срезов отражённого света за кадр: пока он не готов и потом. На улице он меняется медленно, и круга в 256 кадров хватает.
const SLICES: [u32; 2] = [16, 1];
/// Свет в комнатах: клетки по метру вокруг глаз, шесть сторон друг над другом. Лежит в той же текстуре справа от дальнего.
const NEAR: [u32; 3] = [64, 24 * 6, 64];
/// Срезов ближнего света за кадр: после рывка (вход, загрузка, снимок) и обычно. Круг идёт полсекунды.
const LAPS: [u32; 2] = [16, 2];
/// Сколько кругов нужно, чтобы свет в комнате устоялся.
const CALM: u32 = 8;
/// Сколько прошлых кругов помнит ближний свет: обычно и сразу после того, как рядом открыли дверь или разбили окно.
/// Первое число меньше `AGES` в `trace.wesl`.
const MEMORY: [f32; 2] = [60.0, 6.0];
/// Рядом — это ближе стольких клеток, а новый свет приходит за столько кругов.
const ROUND: i32 = 24;
const FRESH: u32 = 10;
/// Доля нового круга в дальнем свете, когда он устоялся.
const TRICKLE: f32 = 0.06;
/// На столько клеток глаза за кадр сами не уходят: это рывок.
const LEAP: i32 = 12;

/// С такой вспышки свет считается молнией.
const FLASH: f32 = 0.02;

/// Вид блока для луча, те же числа в `trace.wesl`.
#[derive(Clone, Copy, PartialEq)]
enum Sort {
    Pass = 0,
    Cube,
    Leafy,
    Pane,
    Box,
    Flame,
    Pond,
}
/// Как луч видит блок: слои верха и бока, отступ от краёв клетки и высота. Слой 255 — грани нет.
#[derive(Clone, Copy)]
struct Seen {
    sort: Sort,
    top: u8,
    side: u8,
    inset: f32,
    high: f32,
}
fn seen(b: B) -> Seen {
    let of = |sort, l: L, inset: f32, high: f32| Seen { sort, top: l as u8, side: l as u8, inset, high };
    let wood = |inset, high| of(Sort::Box, L::Wood, inset, high);
    let air = |_: Cell| B::Air;
    if full(b) || leafy(b) {
        // У кровли вместо отступа — насколько её нормаль смотрит вверх: нарисована она скатом.
        let slope = if matches!(b, B::Roof | B::RoofR) { 1.5 } else { 0.0 };
        return Seen { sort: if leafy(b) { Sort::Leafy } else { Sort::Cube }, top: face(b, 2, [0, 50, 0], &air) as u8, side: face(b, 4, [0, 50, 0], &air) as u8, inset: slope, high: 1.0 };
    }
    let sheet = |l: L| Seen { sort: Sort::Leafy, top: 255, side: l as u8, inset: 0.0, high: 1.0 };
    match b {
        B::Water => of(Sort::Pond, L::Water, 0.0, 1.0 - crate::shore::SUNK),
        B::Glass | B::Grate => of(Sort::Pane, L::Glass, 0.0, 1.0),
        B::Fence => sheet(L::Fence),
        B::Iron => sheet(L::Iron),
        B::Picket => sheet(L::Picket),
        B::Profile => sheet(L::Profile),
        B::Crop => sheet(L::Crop),
        B::Planks => sheet(L::Board),
        B::Door | B::Locked | B::Boards => of(Sort::Cube, L::WoodD, 0.0, 1.0),
        B::Steel | B::SteelLocked | B::Welded => of(Sort::Cube, L::SteelLow, 0.0, 1.0),
        B::Stair => of(Sort::Box, L::Concrete, 0.0, 0.75),
        B::Post => of(Sort::Box, L::Metal, 0.42, 1.0),
        B::Lamp => of(Sort::Box, L::Metal, 0.3, 0.6),
        B::Candle => of(Sort::Flame, L::Flame, 0.45, 0.25),
        B::CarBody | B::Trunk => of(Sort::Box, L::CarA, 0.04, 0.92),
        B::CarGlass => of(Sort::Box, L::CarGlass, 0.12, 0.55),
        B::Bench | B::Chair | B::Toilet => wood(0.15, 0.5),
        B::Table | B::Desk | B::PingPong => wood(0.05, 0.8),
        B::Bin | B::Barrel | B::Planter | B::Sacks | B::Tyres => of(Sort::Box, L::Concrete, 0.2, 0.7),
        B::Dumpster | B::Postbox | B::Freezer => of(Sort::Box, L::Metal, 0.08, 0.95),
        B::Booth | B::Vending => of(Sort::Box, L::Metal, 0.08, 1.0),
        B::Fridge | B::Wardrobe | B::Shelf | B::Locker | B::Cabinet | B::Crate | B::Gondola | B::Prop => wood(0.05, 1.0),
        B::Bed | B::Sofa | B::Bath | B::Armchair => of(Sort::Box, L::Sheet, 0.05, 0.6),
        _ => of(Sort::Pass, L::Concrete, 0.0, 1.0),
    }
}
/// Номер блока в сетке по номеру блока мира, 0 — луч проходит насквозь.
fn codes() -> [u8; 256] {
    let mut out = [0; 256];
    BLOCKS.iter().filter(|b| seen(**b).sort != Sort::Pass).for_each(|b| out[*b as usize] = *b as u8);
    out
}
/// Все блоки по порядку номеров. Список сверяет тест.
const BLOCKS: &[B] = &{
    use B::*;
    [
        Air, Grass, Dirt, Sand, Water, Asphalt, Mark, Walk, Concrete, Panel, PanelB, Brick, BrickY, Stucco, StuccoG, Wood, WoodD, Roof, RoofR, Metal, Floor, Tile, Wallpaper, Glass, Door, DoorOpen, Locked, Ladder, Rail, Gravel, Stair, Fence, Log, Leaves, Crop, Burnt, Slime, Cloth, Candle, Moss, Pine, Snow, Bed, Sofa, Table, Tv, Bath, CarBody, CarGlass, Fridge, Cabinet, Wardrobe, MedBox, Shelf, Crate, Locker, Trunk, Boards, Planks, BrickW, StuccoR, StuccoB, PanelT, Carpet, Stove, Sink, Toilet, Chair, Bench, Cross, Parquet, Lino, StuccoY, Clinker, Siding, Paver, Granite, Hedge, Post, Lamp, Bin, Iron, Picket, Profile, Flowers, Chalk, Steel, SteelOpen, SteelLocked, Welded, Bricked, Prop, Mat, Mail, Remains, Puddle, Sash, Rope, Grate, Armchair, Desk, Nightstand, Washer, Piano, Plant, Torchere, Hanger, Crib, Toys, Vanity, Hearth, Kiln, Bike, Trainer, Aquarium, Clock, Sewing, Ironing, Bags, Easel, Guitar, Laundry, Boiler, Till, Freezer, Vending, Cooler, Copier, Drip, Wheelchair, Divider, Gurney, Barrel, Sacks, Lathe, Tyres, Cylinders, Booth, Postbox, Dumpster, Rocker, PingPong, Planter, Gondola, Crossbar,
    ]
};

/// Номер в сетке для каждой клетки кузова: по краске, сгоревшие чёрные.
type Hulls = HashMap<Cell, u8>;
fn hulls(cars: &[Auto]) -> Hulls {
    let paint = |a: &Auto| CARS + if a.state == State::Burnt { citygen::PAINTS } else { a.paint % citygen::PAINTS };
    cars.iter().flat_map(|a| a.cells().filter(|c| c.1 != B::CarGlass).map(move |c| (c.0, paint(a)))).collect()
}
fn code(codes: &[u8; 256], cars: &Hulls, b: B, c: Cell) -> u8 {
    if matches!(b, B::CarBody | B::Trunk) { cars.get(&c).copied().unwrap_or(codes[b as usize]) } else { codes[b as usize] }
}

/// Кусок текстуры для отправки.
struct Patch {
    level: u32,
    at: [u32; 3],
    size: [u32; 3],
    data: Vec<u8>,
}

/// Высота, с которой в столбце открыто небо.
fn sky_from(col: &[B; NY as usize]) -> u8 {
    col.iter().rposition(|b| !lets_light(*b) && !leafy(*b)).map_or(0, |y| y as u8 + 1)
}
/// Кусок мира толщиной `SLAB` вдоль Z вместе с уменьшенными копиями.
fn slab(w: &World, codes: &[u8; 256], cars: &Hulls, k: usize) -> Vec<Patch> {
    let wide = NX as usize;
    let mut data = vec![0u8; wide * TALL * SLAB];
    for z in 0..SLAB {
        for x in 0..wide {
            let (cx, cz) = (x as i32, (k * SLAB + z) as i32);
            let col = w.column(cx, cz);
            for (y, b) in col.iter().enumerate() {
                data[(z * TALL + y) * wide + x] = code(codes, cars, *b, [cx, y as i32, cz]);
            }
            data[(z * TALL + TOP) * wide + x] = sky_from(&col);
        }
    }
    let mut out = vec![];
    // Строка неба в кубы не попадает.
    let mut fine = data.clone();
    (0..SLAB).for_each(|z| fine[(z * TALL + TOP) * wide..(z + 1) * TALL * wide].fill(0));
    out.push(Patch { level: 0, at: [0, 0, (k * SLAB) as u32], size: [NX as u32, TALL as u32, SLAB as u32], data });
    let (mut nx, mut ny, mut nz) = (wide, TALL, SLAB);
    for level in 1..LEVELS {
        let (mx, my, mz) = (nx / 2, ny / 2, nz / 2);
        let mut next = vec![0u8; mx * my * mz];
        for z in 0..mz * 2 {
            for y in 0..my * 2 {
                let (row, to) = ((z * ny + y) * nx, (z / 2 * my + y / 2) * mx);
                for x in 0..mx * 2 {
                    next[to + x / 2] |= u8::from(fine[row + x] != 0);
                }
            }
        }
        out.push(Patch { level, at: [0, 0, (k * SLAB) as u32 >> level], size: [mx as u32, my as u32, mz as u32], data: next.clone() });
        (fine, nx, ny, nz) = (next, mx, my, mz);
    }
    out
}
/// Правка одного блока: он сам, небо в столбце и кубы вокруг.
fn mend(w: &World, codes: &[u8; 256], cars: &Hulls, c: Cell) -> Vec<Patch> {
    let one = |level: u32, at: [u32; 3], v: u8| Patch { level, at, size: [1; 3], data: vec![v] };
    let at = c.map(|v| v as u32);
    let v = code(codes, cars, w.get(c), c);
    let mut out = vec![one(0, at, v), one(0, [at[0], TOP as u32, at[2]], sky_from(&w.column(c[0], c[2])))];
    for level in 1..LEVELS {
        let n = 1 << level;
        let base = c.map(|v| v >> level << level);
        let any = v != 0 || (0..n * n).any(|k| {
            let col = w.column(base[0] + k % n, base[2] + k / n);
            (base[1]..(base[1] + n).min(NY)).any(|y| codes[col[y as usize] as usize] != 0)
        });
        out.push(one(level, at.map(|v| v >> level), u8::from(any)));
    }
    out
}

/// Обои: надрывы на них рисует шейдер по месту в мире.
fn hung(l: L) -> bool {
    matches!(l, L::PaperA | L::PaperB | L::PaperC | L::PaperD | L::PaperE | L::PaperF | L::PaperG | L::PaperH | L::PaperI | L::PaperJ)
}
/// Держится ли на слое лужа: на асфальте и плитке целиком, на земле и крыше меньше.
fn basin(l: L) -> f32 {
    match l {
        L::Asphalt | L::MarkX | L::MarkZ | L::Walk | L::Paver | L::Granite => 1.0,
        L::Concrete | L::Panel | L::Metal | L::Roof => 0.85,
        L::Dirt | L::Gravel => 0.55,
        L::Kerb => 0.2,
        _ => 0.0,
    }
}
/// Насколько слой блестит краской машины или её стеклом.
fn paint(l: L) -> f32 {
    match l {
        L::CarA | L::CarB | L::CarC | L::CarD | L::CarE | L::CarF | L::CarG | L::CarH => 0.6,
        L::CarGlass => 1.0,
        _ => 0.0,
    }
}

/// Сколько чисел в строке таблицы.
const ROW: usize = 256;
/// Таблица целиком: виды блоков, пустая строка под небо, сколько клеток занимает рисунок слоя.
fn table() -> Vec<Vec4> {
    let mut t = vec![Vec4::ZERO; ROW * 3];
    let cell = |s: Seen| Vec4::new((s.top as u32 | (s.side as u32) << 8) as f32, s.sort as u8 as f32, s.inset, s.high);
    BLOCKS.iter().for_each(|b| t[*b as usize] = cell(seen(*b)));
    let paints = [L::CarA, L::CarB, L::CarC, L::CarD, L::CarE, L::CarF, L::CarG, L::CarH, L::CarSoot];
    for (k, l) in paints.iter().enumerate() {
        t[CARS as usize + k] = cell(Seen { top: *l as u8, side: *l as u8, ..seen(B::CarBody) });
    }
    const { assert!(LAYERS < 255) };
    ALL.iter().enumerate().for_each(|(k, l)| t[ROW * 2 + k] = Vec4::new(l.span(), basin(*l), paint(*l), if matches!(l, L::DrapeA | L::DrapeB) { 2.0 } else { f32::from(hung(*l)) }));
    t
}

/// Сетка города для лучей. Пусто, пока трассировка выключена.
#[derive(Resource, Default)]
pub struct Rays {
    /// Сетка, таблица видов и отражённый свет.
    images: Option<[Handle<Image>; 3]>,
    level: usize,
    codes: Vec<u8>,
    cars: Hulls,
    from: Option<Mutex<Receiver<Vec<Patch>>>>,
    left: usize,
    dirty: Vec<Cell>,
    out: Vec<Patch>,
    facts: Option<Vec<Vec4>>,
    last: Option<(SkyParams, Vec4)>,
    /// Какие слои карты облаков показывать и куда их снесло: по ним ложатся тени облаков.
    drift: [Vec4; 6],
    /// Небо последнего кадра без молнии.
    calm: Option<(SkyParams, Vec4)>,
    /// Который раз свет собирают заново и какой из них уже собран.
    epoch: u32,
    lit: Arc<AtomicU32>,
    /// С какого раза свет относится к этой партии и сколько кадров его ждём.
    first: u32,
    waited: u32,
    /// Клетка глаз, сколько раз они перескочили на новое место и сколько кругов ближнего света с тех пор готово.
    here: IVec3,
    leaps: u32,
    near: Arc<Mutex<(u32, u32)>>,
    /// Сколько раз рядом с глазами менялись блоки, которые видит луч.
    stirs: u32,
}
impl Rays {
    /// Город целиком в видеопамяти, или лучей нет.
    pub fn ready(&self) -> bool {
        self.images.is_none() || self.from.is_some() && self.left == 0
    }
    /// Проверка без видеокарты: дальний отражённый свет там собирается минутами, без него снимок готов сразу.
    fn quick() -> bool {
        cfg!(feature = "dev") && std::env::var_os("NIGHT_SIEGE_QUICK").is_some()
    }
    /// Отражённый свет собран. Его собирает камера, пока она рисует.
    pub fn settled(&self) -> bool {
        // Пока сверкает молния, свет не собирается. Не собрался за полтысячи кадров — обходимся без него.
        self.level < 2 || self.waited > 500 || self.last.is_some_and(|l| l.1.w > FLASH) || (Self::quick() || self.lit.load(Ordering::Relaxed) == self.epoch) && self.laps() >= if Self::quick() { 4 } else { CALM }
    }
    /// Сколько кругов прошёл ближний свет на этом месте.
    fn laps(&self) -> u32 {
        self.near.lock().map_or(CALM, |n| if n.0 == self.leaps { n.1 } else { 0 })
    }
    /// Блоки, которые изменились за кадр.
    pub fn touch(&mut self, cells: &[Cell]) {
        if self.images.is_some() {
            self.dirty.extend(cells);
        }
    }
}

fn picture(size: [u32; 3], dimension: TextureDimension, format: TextureFormat, levels: u32) -> Image {
    let mut i = Image::new_uninit(Extent3d { width: size[0], height: size[1], depth_or_array_layers: size[2] }, dimension, format, RenderAssetUsages::RENDER_WORLD);
    i.texture_descriptor.mip_level_count = levels;
    i.texture_descriptor.usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST;
    i
}
/// Точки вместо сетки и таблицы: материалам без лучей.
pub fn blank(images: &mut Assets<Image>) -> [Handle<Image>; 3] {
    [(TextureDimension::D3, TextureFormat::R8Uint), (TextureDimension::D2, TextureFormat::Rgba32Float), (TextureDimension::D3, TextureFormat::Rgba16Float)].map(|(d, f)| images.add(picture([1; 3], d, f, 1)))
}

/// Завести или убрать сетку по настройке и показать её материалам.
fn dress(quality: Res<Quality>, looks: Option<Res<Looks>>, mut rays: ResMut<Rays>, mut images: ResMut<Assets<Image>>, mut mats: ResMut<Assets<BlockMaterial>>, mut waters: ResMut<Assets<WaterMaterial>>, (skin, mut models): (Res<ModelSkin>, ResMut<Assets<ModelMaterial>>), (fabric, vane, mut drawn): (Res<Fabric>, Res<Vane>, Local<bool>), eyes: Query<(Entity, Has<Mirror>), With<Eye>>, mut commands: Commands) {
    // Карта облаков заведена заново: материалы должны взять новую.
    let fresh = std::mem::replace(&mut *drawn, vane.ready()) != *drawn;
    let level = quality.trace();
    let on = level > 0;
    let changed = level != rays.level;
    if changed {
        *rays = Rays::default();
        if on {
            let mut glow = picture(if level > 1 { [GLOW[0] + NEAR[0], GLOW[1].max(NEAR[1]), GLOW[2]] } else { [1; 3] }, TextureDimension::D3, TextureFormat::Rgba16Float, 1);
            glow.texture_descriptor.usage |= TextureUsages::RENDER_ATTACHMENT;
            let cells = picture([NX as u32, TALL as u32, NZ as u32], TextureDimension::D3, TextureFormat::R8Uint, LEVELS);
            rays.images = Some([cells, picture([ROW as u32, 3, 1], TextureDimension::D2, TextureFormat::Rgba32Float, 1), glow].map(|i| images.add(i)));
            rays.codes = codes().to_vec();
            rays.level = level;
        }
    }
    for (e, has) in &eyes {
        match on && looks.is_some() {
            true if !has => { commands.entity(e).insert(Mirror); }
            false if has => { commands.entity(e).remove::<Mirror>(); }
            _ => {}
        }
    }
    let Some(looks) = looks.filter(|l| changed || fresh || l.is_changed()) else { return };
    let shown = rays.images.as_ref().unwrap_or(&looks.blank).clone();
    for h in [&looks.solid, &looks.cut, &looks.clear] {
        if let Some(mut m) = mats.get_mut(h) {
            m.extension.trace(level, shown.clone(), &fabric.clouds);
        }
    }
    if let Some(mut m) = models.get_mut(&skin.0) {
        m.extension.trace(level, shown.clone(), &fabric.clouds);
    }
    if let Some(mut m) = waters.get_mut(&looks.water) {
        m.trace(on, shown);
    }
}

/// Собрать сетку новой партии, потом отправлять изменения.
fn feed(session: Res<Session>, heaven: Res<Heaven>, air: Res<Gloom>, eye: Single<&GlobalTransform, With<Eye>>, mut rays: ResMut<Rays>) {
    let r = &mut *rays;
    if r.images.is_none() {
        return;
    }
    let here = eye.translation().floor().as_ivec3();
    if (here - r.here).abs().max_element() > LEAP {
        r.leaps += 1;
    }
    r.here = here;
    let codes: [u8; 256] = r.codes.as_slice().try_into().expect("таблица на 256 видов");
    if r.from.is_none() {
        // Копия мира делит с партией общие страницы, поэтому почти ничего не весит.
        let (w, cars) = (session.world().clone(), hulls(&session.city().cars));
        r.cars = cars.clone();
        let (to, from) = channel();
        r.dirty.clear();
        (r.from, r.left) = (Some(Mutex::new(from)), NZ as usize / SLAB);
        AsyncComputeTaskPool::get().spawn(async move { (0..NZ as usize / SLAB).all(|k| to.send(slab(&w, &codes, &cars, k)).is_ok()) }).detach();
        (r.facts, r.last) = (Some(table()), None);
    }
    if r.left > 0 {
        if let Some(from) = r.from.as_ref().and_then(|f| f.lock().ok()) {
            for p in from.try_iter().take(PER_FRAME) {
                r.out.extend(p);
                r.left -= 1;
                if r.left == 0 {
                    r.epoch += 1;
                    r.first = r.epoch;
                }
            }
        }
    } else if !r.dirty.is_empty() {
        r.dirty.sort_unstable();
        r.dirty.dedup();
        let w = session.world();
        if r.dirty.iter().any(|c| (IVec3::from(*c) - here).abs().max_element() < ROUND) {
            r.stirs += 1;
        }
        for c in std::mem::take(&mut r.dirty) {
            r.out.extend(mend(w, &codes, &r.cars, c));
        }
    }
    r.waited = if r.lit.load(Ordering::Relaxed) == r.epoch && r.laps() >= CALM { 0 } else { r.waited + 1 };
    r.drift = heaven.vault.drift();
    let now = (heaven.sky, Vec4::new(air.wet, air.gloom, air.rain, air.flash));
    // Час перевели или проспали ночь: старый свет не годится.
    if r.left == 0 && now.1.w <= FLASH && r.calm.as_ref().is_some_and(|l| l.0.rows().into_iter().zip(now.0.rows()).any(|(a, b)| (a - b).abs().max_element() > 0.12) || (l.1 - now.1).truncate().abs().max_element() > 0.2) {
        r.epoch += 1;
        r.leaps += 1;
    }
    if now.1.w <= FLASH {
        r.calm = Some(now);
    }
    if r.last.as_ref().is_none_or(|l| !l.0.near(&now.0) || (l.1 - now.1).abs().max_element() > 0.002) {
        r.last = Some(now);
    }
}
/// Партия кончилась: следующая соберёт сетку заново.
fn leave(mut rays: ResMut<Rays>) {
    let (images, codes, level) = (rays.images.take(), std::mem::take(&mut rays.codes), rays.level);
    *rays = Rays { images, codes, level, epoch: rays.epoch, lit: rays.lit.clone(), leaps: rays.leaps + 1, near: rays.near.clone(), ..default() };
}

/// Камера с лужами и мокрым блеском.
#[derive(Component, Clone, Copy, ExtractComponent)]
#[extract_app(RenderApp)]
struct Mirror;

/// Что отправить видеокарте.
#[derive(Resource, Default)]
struct Mail {
    out: Vec<Patch>,
    facts: Option<Vec<Vec4>>,
    sky: Option<[Vec4; 15]>,
    /// Сетка, таблица, отражённый свет, краски блоков, карта облаков.
    images: Option<[Handle<Image>; 5]>,
    /// Который раз собирать свет, с какого среза и кому сказать, что собран. 0 — не собирать.
    epoch: u32,
    seen: u32,
    turn: u32,
    lit: Arc<AtomicU32>,
    /// Ближний свет: где глаза, который это рывок и какой уже начат, какой срез на очереди и где были глаза, когда каждый срез рисовали.
    here: IVec3,
    leaps: u32,
    begun: Option<u32>,
    lap: u32,
    drawn: Vec<Option<IVec3>>,
    /// Какая перемена рядом уже учтена и до какого среза спешить за ней.
    stirs: u32,
    hurry: u32,
    near: Arc<Mutex<(u32, u32)>>,
}

fn pull(mut main: ResMut<MainWorld>, mut mail: ResMut<Mail>) {
    let colors = main.get_resource::<Looks>().map(|l| l.colors.clone()).zip(main.get_resource::<Fabric>().map(|f| f.clouds.clone()));
    let Some(mut r) = main.get_resource_mut::<Rays>() else { return };
    let images = r.images.clone().zip(colors).map(|([a, b, c], (d, e))| [a, b, c, d, e]);
    if images != mail.images {
        *mail = Mail { images, ..default() };
    }
    if mail.images.is_none() {
        return;
    }
    let r = &mut *r;
    (mail.epoch, mail.lit) = (if r.level > 1 && r.left == 0 && r.from.is_some() { r.epoch } else { 0 }, r.lit.clone());
    (mail.here, mail.leaps, mail.near) = (r.here, r.leaps, r.near.clone());
    if mail.stirs != r.stirs {
        (mail.stirs, mail.hurry) = (r.stirs, mail.lap + NEAR[2] * FRESH);
    }
    mail.out.append(&mut r.out);
    if r.facts.is_some() {
        mail.facts = r.facts.take();
    }
    if let Some((s, air)) = &r.last {
        let [a, b, c, d, e, f] = s.rows();
        // Пока отражённый свет этой партии не собран целиком, блоки рисуются без него.
        let lit = r.first > 0 && r.lit.load(Ordering::Relaxed) >= r.first;
        mail.sky = Some([a, b, c, d, e, f, *air, Vec4::splat(f32::from(u8::from(lit))), r.here.as_vec3().extend(f32::from(u8::from(r.laps() > 0))), r.drift[0], r.drift[1], r.drift[2], r.drift[3], r.drift[4], r.drift[5]]);
    }
}
fn bytes(v: &[Vec4]) -> Vec<u8> {
    v.iter().flat_map(|v| v.to_array()).flat_map(f32::to_le_bytes).collect()
}
fn push(mut mail: ResMut<Mail>, images: Res<RenderAssets<GpuImage>>, queue: Res<RenderQueue>) {
    let Some([cells, facts, ..]) = mail.images.clone() else { return };
    let (Some(cells), Some(facts)) = (images.get(&cells), images.get(&facts)) else { return };
    let send = |to: &GpuImage, level: u32, [x, y, z]: [u32; 3], size: [u32; 3], texel: u32, data: &[u8]| {
        queue.write_texture(
            TexelCopyTextureInfo { texture: &to.texture, mip_level: level, origin: Origin3d { x, y, z }, aspect: TextureAspect::All },
            data,
            TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(size[0] * texel), rows_per_image: Some(size[1]) },
            Extent3d { width: size[0], height: size[1], depth_or_array_layers: size[2] },
        );
    };
    for p in mail.out.drain(..) {
        send(cells, p.level, p.at, p.size, 1, &p.data);
    }
    if let Some(t) = mail.facts.take() {
        send(facts, 0, [0; 3], [ROW as u32, 3, 1], 16, &bytes(&t));
    }
    if let Some(s) = mail.sky {
        send(facts, 0, [0, 1, 0], [s.len() as u32, 1, 1], 16, &bytes(&s));
    }
}

/// Проход по лужам.
#[derive(Resource)]
struct Wet {
    views: MeshPipelineViewLayouts,
    layout: BindGroupLayoutDescriptor,
    sampler: Sampler,
    full: FullscreenShader,
    shader: Handle<Shader>,
    glow: Handle<Shader>,
    near: Handle<Shader>,
    /// Срез ближнего света до отправки на место и точка вместо отражённого света там, где он сам рисуется.
    slice: Texture,
    none: TextureView,
}
#[derive(PartialEq, Eq, Hash, Clone)]
struct WetKey {
    view: MeshPipelineViewLayoutKey,
    format: TextureFormat,
    step: &'static str,
}
/// Проходы по порядку: мутные лучи в половинный кадр, растянуть их, собрать кадр. Последние — отражённый свет, дальний и ближний.
const STEPS: [&str; 5] = ["gloss", "stretch", "fragment", "glow", "near"];
#[derive(Component)]
struct WetPipelines([CachedRenderPipelineId; STEPS.len()]);
/// Половинные кадры: лучи и растянутые лучи.
#[derive(Component)]
struct Halves([CachedTexture; 2]);

fn init(mut commands: Commands, views: Res<MeshPipelineViewLayouts>, device: Res<RenderDevice>, full: Res<FullscreenShader>, server: Res<AssetServer>) {
    let layout = BindGroupLayoutDescriptor::new(
        "wet",
        &BindGroupLayoutEntries::with_indices(
            ShaderStages::FRAGMENT,
            (
                (0, kind::texture_2d(TextureSampleType::Float { filterable: true })),
                (1, kind::sampler(SamplerBindingType::Filtering)),
                (2, kind::texture_2d(TextureSampleType::Float { filterable: true })),
                (3, kind::uniform_buffer::<[Vec4; 3]>(false)),
                (100, kind::texture_2d_array(TextureSampleType::Float { filterable: true })),
                (101, kind::sampler(SamplerBindingType::Filtering)),
                (108, kind::texture_2d_array(TextureSampleType::Float { filterable: true })),
                (120, kind::texture_3d(TextureSampleType::Uint)),
                (121, kind::texture_2d(TextureSampleType::Float { filterable: false })),
                (122, kind::texture_3d(TextureSampleType::Float { filterable: true })),
            ),
        ),
    );
    let sampler = device.create_sampler(&SamplerDescriptor { mag_filter: FilterMode::Linear, min_filter: FilterMode::Linear, ..default() });
    let make = |label, size: [u32; 3], dimension, usage| {
        let size = Extent3d { width: size[0], height: size[1], depth_or_array_layers: size[2] };
        device.create_texture(&TextureDescriptor { label: Some(label), size, mip_level_count: 1, sample_count: 1, dimension, format: TextureFormat::Rgba16Float, usage, view_formats: &[] })
    };
    let slice = make("near", [NEAR[0], NEAR[1], 1], TextureDimension::D2, TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC);
    let none = make("no glow", [1; 3], TextureDimension::D3, TextureUsages::TEXTURE_BINDING).create_view(&default());
    commands.insert_resource(Wet {
        views: views.clone(),
        layout,
        sampler,
        full: full.clone(),
        shader: load_embedded_asset!(server.as_ref(), "shaders/wet.wesl"),
        glow: load_embedded_asset!(server.as_ref(), "shaders/glow.wesl"),
        near: load_embedded_asset!(server.as_ref(), "shaders/near.wesl"),
        slice,
        none,
    });
}
impl SpecializedRenderPipeline for Wet {
    type Key = WetKey;
    fn specialize(&self, key: WetKey) -> RenderPipelineDescriptor {
        let (glow, near) = (key.step == "glow", key.step == "near");
        let mut defs: Vec<ShaderDefVal> = vec!["TRACE".into(), "SHADOW_FILTER_METHOD_HARDWARE_2X2".into()];
        match (glow, near) {
            (true, _) => {}
            (_, true) => defs.push("GLOW".into()),
            _ => defs.extend(["WET".into(), "SCENE".into()]),
        }
        // Новый свет подмешивается к старому понемногу.
        let part = BlendComponent { src_factor: BlendFactor::Constant, dst_factor: BlendFactor::OneMinusConstant, operation: BlendOperation::Add };
        let blend = glow.then_some(BlendState { color: part, alpha: part });
        let (shader, entry) = if glow { (self.glow.clone(), "fragment") } else if near { (self.near.clone(), "fragment") } else { (self.shader.clone(), key.step) };
        for (flag, name) in [(MeshPipelineViewLayoutKey::DEPTH_PREPASS, "DEPTH_PREPASS"), (MeshPipelineViewLayoutKey::NORMAL_PREPASS, "NORMAL_PREPASS"), (MeshPipelineViewLayoutKey::DISTANCE_FOG, "DISTANCE_FOG")] {
            if key.view.contains(flag) {
                defs.push(name.into());
            }
        }
        defs.push(ShaderDefVal::UInt("MATERIAL_BIND_GROUP".into(), 1));
        RenderPipelineDescriptor {
            label: Some(format!("wet {}", key.step).into()),
            layout: vec![self.views.get_view_layout(key.view).main_layout, self.layout.clone()],
            vertex: self.full.to_vertex_state(),
            fragment: Some(FragmentState { shader, shader_defs: defs, entry_point: Some(entry.into()), targets: vec![Some(ColorTargetState { format: key.format, blend, write_mask: ColorWrites::ALL })], ..default() }),
            ..default()
        }
    }
}
fn prepare(mut commands: Commands, cache: Res<PipelineCache>, mut all: ResMut<SpecializedRenderPipelines<Wet>>, wet: Res<Wet>, keys: Res<ViewKeyCache>, views: Query<(Entity, &ExtractedView), With<Mirror>>, mut textures: ResMut<TextureCache>, device: Res<RenderDevice>) {
    for (e, view) in &views {
        let Some(key) = keys.get(&view.retained_view_entity) else { continue };
        let view_key = MeshPipelineViewLayoutKey::from(*key);
        if view_key.contains(MeshPipelineViewLayoutKey::DEPTH_PREPASS | MeshPipelineViewLayoutKey::NORMAL_PREPASS) {
            let ids = STEPS.map(|step| all.specialize(&cache, &wet, WetKey { view: view_key, format: if step == "fragment" { view.target_format } else { TextureFormat::Rgba16Float }, step }));
            let size = Extent3d { width: view.viewport.z.div_ceil(2).max(1), height: view.viewport.w.div_ceil(2).max(1), depth_or_array_layers: 1 };
            let halves = ["wet gloss", "wet stretch"].map(|label| {
                let usage = TextureUsages::TEXTURE_BINDING | TextureUsages::RENDER_ATTACHMENT;
                textures.get(&device, TextureDescriptor { label: Some(label), size, mip_level_count: 1, sample_count: 1, dimension: TextureDimension::D2, format: TextureFormat::Rgba16Float, usage, view_formats: &[] })
            });
            commands.entity(e).insert((WetPipelines(ids), Halves(halves)));
        } else {
            commands.entity(e).remove::<WetPipelines>();
        }
    }
}
fn draw(view: ViewQuery<(&ViewTarget, &MeshViewBindGroup, &WetPipelines, &Halves), With<Mirror>>, mut mail: ResMut<Mail>, images: Res<RenderAssets<GpuImage>>, cache: Res<PipelineCache>, wet: Res<Wet>, mut ctx: RenderContext) {
    let (target, group, pipelines, Halves([rays, soft])) = view.into_inner();
    let [Some(gloss), Some(stretch), Some(last), Some(glow), Some(near)] = pipelines.0.map(|id| cache.get_render_pipeline(id)) else { return };
    let Some([Some(cells), Some(facts), Some(light), Some(colors), Some(clouds)]) = mail.images.as_ref().map(|i| i.each_ref().map(|h| images.get(h))) else { return };
    let post = target.post_process_write();
    let notes = ctx.diagnostic_recorder();
    let notes = notes.as_deref();
    if mail.epoch != mail.seen {
        (mail.seen, mail.turn) = (mail.epoch, 0);
    }
    // Молния вспыхивает на миг: этот свет запоминать нельзя.
    if mail.epoch > 0 && mail.sky.is_none_or(|s| s[6].w <= FLASH) {
        let span = notes.time_span(ctx.command_encoder(), "glow");
        let (n, first) = (GLOW[2], mail.turn < GLOW[2]);
        for _ in 0..if Rays::quick() { 0 } else { SLICES[usize::from(!first)] } {
            // Соседние срезы обновляются вразбивку: смена света не идёт полосой.
            let (z, round) = (mail.turn * 89 % n, mail.turn / n);
            let turn = ctx.render_device().create_buffer_with_data(&BufferInitDescriptor { label: Some("glow"), contents: &bytes(&[Vec4::new(z as f32, round as f32, 0.0, 0.0), Vec4::ZERO, Vec4::ZERO]), usage: BufferUsages::UNIFORM });
            let own = ctx.render_device().create_bind_group(
                "glow",
                &cache.get_bind_group_layout(&wet.layout),
                &BindGroupEntries::with_indices(((0, post.source), (1, &wet.sampler), (2, &soft.default_view), (3, turn.as_entire_binding()), (100, &colors.texture_view), (101, &colors.sampler), (108, &clouds.texture_view), (120, &cells.texture_view), (121, &facts.texture_view), (122, &wet.none))),
            );
            let mut pass = ctx.begin_tracked_render_pass(RenderPassDescriptor {
                label: Some("glow"),
                color_attachments: &[Some(RenderPassColorAttachment { view: &light.texture_view, depth_slice: Some(z), resolve_target: None, ops: Operations { load: LoadOp::Load, store: StoreOp::Store } })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            // Первые круги складываются поровну, потом новый подмешивается понемногу.
            let part = (1.0 / (round as f32 + 1.0)).max(TRICKLE);
            // Справа лежит ближний свет.
            pass.set_viewport(0.0, 0.0, GLOW[0] as f32, GLOW[1] as f32, 0.0, 1.0);
            pass.set_render_pipeline(glow);
            pass.set_blend_constant(LinearRgba::gray(part).with_alpha(part));
            pass.set_bind_group(0, &group.main, &group.main_offsets);
            pass.set_bind_group(1, &own, &[]);
            pass.draw(0..3, 0..1);
            drop(pass);
            mail.turn += 1;
            if mail.turn == n {
                mail.lit.store(mail.epoch, Ordering::Relaxed);
            }
        }
        span.end(ctx.command_encoder());
        let span = notes.time_span(ctx.command_encoder(), "near");
        if mail.begun != Some(mail.leaps) {
            (mail.begun, mail.lap, mail.hurry, mail.drawn) = (Some(mail.leaps), 0, 0, vec![None; NEAR[2] as usize]);
        }
        let target = wet.slice.create_view(&default());
        // Дальний свет нужен первым: без него материалы ближним не пользуются.
        for _ in 0..LAPS[usize::from(mail.lap >= NEAR[2] * CALM)] {
            let (z, round) = (mail.lap * 27 % NEAR[2], mail.lap / NEAR[2]);
            let here = mail.here;
            let was = mail.drawn[z as usize].replace(here);
            let memory = MEMORY[usize::from(mail.lap < mail.hurry)];
            let turn = [Vec4::new(z as f32, (round % 4096) as f32, memory, GLOW[0] as f32), here.as_vec3().extend(1.0), was.map_or(Vec4::ZERO, |w| w.as_vec3().extend(1.0))];
            let turn = ctx.render_device().create_buffer_with_data(&BufferInitDescriptor { label: Some("near"), contents: &bytes(&turn), usage: BufferUsages::UNIFORM });
            let own = ctx.render_device().create_bind_group(
                "near",
                &cache.get_bind_group_layout(&wet.layout),
                &BindGroupEntries::with_indices(((0, post.source), (1, &wet.sampler), (2, &soft.default_view), (3, turn.as_entire_binding()), (100, &colors.texture_view), (101, &colors.sampler), (108, &clouds.texture_view), (120, &cells.texture_view), (121, &facts.texture_view), (122, &light.texture_view))),
            );
            let mut pass = ctx.begin_tracked_render_pass(RenderPassDescriptor {
                label: Some("near"),
                color_attachments: &[Some(RenderPassColorAttachment { view: &target, depth_slice: None, resolve_target: None, ops: Operations::default() })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_render_pipeline(near);
            pass.set_bind_group(0, &group.main, &group.main_offsets);
            pass.set_bind_group(1, &own, &[]);
            pass.draw(0..3, 0..1);
            drop(pass);
            ctx.command_encoder().copy_texture_to_texture(
                wet.slice.as_image_copy(),
                TexelCopyTextureInfo { texture: &light.texture, mip_level: 0, origin: Origin3d { x: GLOW[0], y: 0, z }, aspect: TextureAspect::All },
                Extent3d { width: NEAR[0], height: NEAR[1], depth_or_array_layers: 1 },
            );
            mail.lap += 1;
            if mail.lap.is_multiple_of(NEAR[2]) && let Ok(mut n) = mail.near.lock() {
                *n = (mail.leaps, mail.lap / NEAR[2]);
            }
        }
        span.end(ctx.command_encoder());
    }
    let plain = ctx.render_device().create_buffer_with_data(&BufferInitDescriptor { label: Some("wet"), contents: &[0; 48], usage: BufferUsages::UNIFORM });
    let whole = notes.time_span(ctx.command_encoder(), "wet");
    for (pipeline, from, to) in [(gloss, &soft.default_view, &rays.default_view), (stretch, &rays.default_view, &soft.default_view), (last, &soft.default_view, post.destination)] {
        let own = ctx.render_device().create_bind_group(
            "wet",
            &cache.get_bind_group_layout(&wet.layout),
            &BindGroupEntries::with_indices(((0, post.source), (1, &wet.sampler), (2, from), (3, plain.as_entire_binding()), (100, &colors.texture_view), (101, &colors.sampler), (108, &clouds.texture_view), (120, &cells.texture_view), (121, &facts.texture_view), (122, &wet.none))),
        );
        let mut pass = ctx.begin_tracked_render_pass(RenderPassDescriptor {
            label: Some("wet"),
            color_attachments: &[Some(RenderPassColorAttachment { view: to, depth_slice: None, resolve_target: None, ops: Operations::default() })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_render_pipeline(pipeline);
        pass.set_bind_group(0, &group.main, &group.main_offsets);
        pass.set_bind_group(1, &own, &[]);
        pass.draw(0..3, 0..1);
    }
    whole.end(ctx.command_encoder());
}

pub fn plugin(app: &mut App) {
    load_shader_library!(app, "shaders/trace.wesl");
    embedded_asset!(app, "shaders/wet.wesl");
    embedded_asset!(app, "shaders/glow.wesl");
    embedded_asset!(app, "shaders/near.wesl");
    app.init_resource::<Rays>()
        .add_plugins(ExtractComponentPlugin::<Mirror>::default())
        .add_systems(Update, dress)
        .add_systems(Update, feed.after(Painted).after(dress).run_if(in_state(Phase::Play)))
        .add_systems(OnExit(Phase::Play), leave);
    if let Some(r) = app.get_sub_app_mut(RenderApp) {
        r.init_resource::<Mail>()
            .init_resource::<SpecializedRenderPipelines<Wet>>()
            .add_systems(RenderStartup, init.after(MeshPipelineSystems))
            .add_systems(ExtractSchedule, pull)
            .add_systems(Render, (prepare.in_set(RenderSystems::Prepare), push.in_set(RenderSystems::PrepareResources)))
            .add_systems(Core3d, draw.after(main_opaque_pass_3d).before(main_transmissive_pass_3d).in_set(Core3dSystems::MainPass));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Список блоков совпадает с номерами мира, ни один не пропущен, и луч видит каждый полный блок.
    #[test]
    fn blocks_are_in_order() {
        assert!(BLOCKS.iter().enumerate().all(|(k, b)| *b as usize == k));
        assert_eq!(BLOCKS.len(), B::Crossbar as usize + 1);
        let codes = codes();
        assert!(BLOCKS.len() < CARS as usize && BLOCKS.iter().all(|b| !full(*b) || codes[*b as usize] != 0));
    }

    /// Размеры ближнего света в шейдере и здесь одни и те же, а за круг проходит каждый срез.
    #[test]
    fn near_light_matches_the_shader() {
        let text = include_str!("shaders/trace.wesl");
        assert!(text.contains(&format!("const NEAR_X: i32 = {};", NEAR[0])) && text.contains(&format!("const NEAR_Y: i32 = {};", NEAR[1] / 6)) && NEAR[0] == NEAR[2]);
        // Клетка мира ищет своё место по остатку: высота мира делится на высоту объёма.
        assert!(NEAR[0].is_power_of_two() && (NY as u32).is_multiple_of(NEAR[1] / 6) && NEAR[2] <= GLOW[2]);
        let seen: std::collections::HashSet<u32> = (0..NEAR[2]).map(|k| k * 27 % NEAR[2]).collect();
        assert_eq!(seen.len(), NEAR[2] as usize);
        // Возраст клетки помещается в непрозрачность.
        assert!(text.contains("const AGES: f32 = 64.0;") && MEMORY[0] < 64.0);
    }

    /// Правка блока даёт ту же сетку, что и сборка заново.
    #[test]
    fn mending_equals_rebuilding() {
        let mut w = World::empty();
        (0..64).for_each(|x| (0..64).for_each(|z| w.put(x, 0, z, B::Dirt)));
        w.put(20, 30, 20, B::Brick);
        let (codes, cars) = (codes(), Hulls::default());
        let paste = |all: &mut Vec<Vec<u8>>, p: Patch| {
            let (nx, ny) = (NX as usize >> p.level, TALL >> p.level);
            let ([x, y, z], [sx, sy, sz]) = (p.at.map(|v| v as usize), p.size.map(|v| v as usize));
            for (k, row) in p.data.chunks(sx).enumerate() {
                assert!(k < sy * sz);
                let to = ((z + k / sy) * ny + y + k % sy) * nx + x;
                all[p.level as usize][to..to + sx].copy_from_slice(row);
            }
        };
        let build = |w: &World| {
            let mut all: Vec<Vec<u8>> = (0..LEVELS).map(|l| vec![0; (NX as usize >> l) * (TALL >> l) * (64 >> l)]).collect();
            (0..4).flat_map(|k| slab(w, &codes, &cars, k)).for_each(|p| paste(&mut all, p));
            all
        };
        let mut old = build(&w);
        for (c, b) in [([20, 30, 20], B::Air), ([40, 5, 33], B::Glass), ([3, 71, 3], B::Roof), ([7, 0, 7], B::Air)] {
            w.set(c, b);
            mend(&w, &codes, &cars, c).into_iter().for_each(|p| paste(&mut old, p));
        }
        assert!(old == build(&w));
        // Куб 16³ над землёй пуст, на земле занят.
        assert_eq!((old[4][0], old[4][64]), (1, 0));
    }
}
