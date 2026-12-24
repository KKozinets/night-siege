//! Тела улья и другие игроки: скелет из одиннадцати частей, походка, погоня, удар, отдача от раны, падение.
//! Лепит части `figure`, здесь только движение.
use crate::{
    Phase,
    blocks::full,
    figure::{self, ARM, BLIND, FRESH, GRIP, HEAVY, HIP, HURT, LEG, LODS, NECK, PARTS, PEOPLE, POLICE, Part, ROT, SETS, SHARP, SOLDIER, SHOULDER, SPINE, THIGH},
    look::{ModelSkin, tag},
    session::{Session, melee},
};
use bevy::{light::NotShadowCaster, mesh::MeshTag, platform::collections::HashMap, prelude::*};
use sim::{ALL_ITEMS, BREEDS, Breed, Item};
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use world::{NY, cell};

/// Дальше этого тел не рисуем: фигурка меньше нескольких точек и тонет в тумане.
const FAR: f32 = 170.0;
/// Ближе — подробные части, дальше — простые, ещё дальше — самые простые.
const NEAR: f32 = 20.0;
const AWAY: f32 = 45.0;
/// Какие части нужны на этом расстоянии. was — какие сейчас: обратно меняем с запасом, чтобы не мигали.
fn lod(far: f32, was: usize) -> usize {
    [NEAR, AWAY].iter().enumerate().filter(|(k, edge)| far >= **edge + if was <= *k { 3.0 } else { 0.0 }).count()
}
/// С этого номера идут фигуры проверочного снимка.
const SHOW: u32 = 1 << 20;
/// От колена до подошвы.
const SHIN: f32 = HIP - THIGH;

/// Кого изображает фигура.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Who {
    Body(u32),
    Person(usize),
}

/// Собранная фигура: части и плавные величины.
struct Figure {
    root: Entity,
    parts: [Entity; PARTS],
    held: Entity,
    /// Лужа крови под убитым: появляется, когда тело легло, и растекается.
    pool: Option<Entity>,
    spill: f32,
    weapon: Option<Item>,
    set: usize,
    /// Какие сейчас части: 0 — самые подробные.
    lod: usize,
    /// Высота ног и сдвиг земли под ними в прошлом кадре.
    foot: Option<(f32, f32)>,
    /// Ранение прошлого кадра: вспышка бывает один раз.
    hit: bool,
    flash: f32,
    /// Сколько неба видно, и к чему это число идёт.
    sky: f32,
    sky_to: f32,
    mark: u32,
    m: Motion,
}

/// Плавные величины движения: от кадра к кадру их ведёт `pose`.
#[derive(Clone)]
struct Motion {
    /// Место в прошлом кадре: шаг считается по пройденному пути, поэтому ноги не скользят.
    was: Vec3,
    phase: f32,
    /// Поворот тела догоняет настоящий, и как быстро оно сейчас вертится.
    yaw: f32,
    turn: f32,
    /// Куда ноги идут относительно плеч: боком или спиной вперёд тело переступает, а не скользит.
    side: f32,
    /// Куда повёрнута голова относительно тела: вбок и вверх.
    look: Vec2,
    /// Размах шага, поднятые руки, падение, присед: 0..1.
    stride: f32,
    reach: f32,
    fall: f32,
    low: f32,
    /// Конец удара и отдача от раны, гаснут сами.
    follow: f32,
    jolt: f32,
    blow: f32,
    /// Висит на лестнице и переваливается через подоконник, 0..1, и пройденная по лестнице высота.
    hang: f32,
    over: f32,
    rise: f32,
    /// Фаза партии в прошлом кадре и сколько ещё ломают.
    walk: f32,
    pound: f32,
    /// Кадров с появления: первые позы ставим сразу, иначе старые трупы падали бы заново.
    age: u32,
}
impl Motion {
    fn new(at: Vec3, phase: f32) -> Self {
        Motion { was: at, phase, yaw: f32::NAN, turn: 0.0, side: 0.0, look: Vec2::ZERO, stride: 0.0, reach: 0.0, fall: 0.0, low: 0.0, follow: 0.0, jolt: 0.0, blow: 0.0, hang: 0.0, over: 0.0, rise: 0.0, walk: phase, pound: 0.0, age: 0 }
    }
}

#[derive(Resource)]
struct Wardrobe {
    /// Наряд, подробность, часть.
    sets: Vec<[[Handle<Mesh>; PARTS]; LODS]>,
    /// Оружие в руке, по номеру предмета.
    arms: Vec<Option<Handle<Mesh>>>,
    pools: [Handle<Mesh>; 3],
}

#[derive(Resource, Default)]
struct Crowd {
    all: HashMap<Who, Figure>,
}

/// Проверочный снимок: все наряды и движения рядами перед глазами. В игре его нет.
#[derive(Resource, Default)]
pub struct Parade(pub u8, pub Option<Strobe>);
/// С этого числа в `Parade` — виды зомби в ряд: что они делают, прибавляется к нему.
pub const KINDS: u8 = 3;

/// Раскадровка: одно тело в десять разных мгновений одного движения, стоит рядом с самим собой.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strobe {
    /// None — человек.
    breed: Option<Breed>,
    act: What,
    /// Как повёрнуто к глазам, радианы: 0 — лицом, четверть круга — боком.
    turn: f32,
    /// Первое мгновение и сколько между соседними, секунды.
    from: f32,
    gap: f32,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum What {
    Walk,
    Chase,
    /// Стоит секунду и срывается с места.
    Start,
    /// На второй секунде добегает и бьёт.
    Stop,
    /// На второй секунде поворачивает направо, назад, идёт боком.
    Turn,
    Back,
    Side,
}
impl Strobe {
    /// `fresh,chase,90,1.0,0.07`: кто, что делает, поворот в градусах, первое мгновение, промежуток.
    pub fn named(v: &str) -> Option<Self> {
        let [who, act, turn, from, gap] = v.split(',').collect::<Vec<_>>().try_into().ok()?;
        let breed = if who == "man" { None } else { Some(BREEDS.into_iter().find(|b| format!("{b:?}").to_lowercase() == who)?) };
        let act = [("walk", What::Walk), ("chase", What::Chase), ("start", What::Start), ("stop", What::Stop), ("turn", What::Turn), ("back", What::Back), ("side", What::Side)].into_iter().find(|a| a.0 == act)?.1;
        Some(Strobe { breed, act, turn: turn.parse::<f32>().ok()?.to_radians(), from: from.parse().ok()?, gap: gap.parse().ok()? })
    }
}

/// Движение проверочной фигуры по секундам, как его показывает партия.
struct Act {
    what: What,
    /// С какой скоростью идёт и на какой секунде застыть.
    pace: f32,
    until: f32,
}
impl Act {
    /// Поза на этой секунде. end — поза в последнее мгновение, там фигура и стоит.
    fn at(&self, t: f32, end: &Pose) -> Pose {
        let (far, _, _) = self.path(self.until, end);
        let (way, yaw, speed) = self.path(t, end);
        let home = Quat::from_rotation_y(end.yaw);
        let blow = if self.what == What::Stop && (2.0..2.5).contains(&t) { (t - 2.0) * 2.0 } else { 0.0 };
        Pose { at: end.at + home * Vec3::new(way.x - far.x, 0.0, way.y - far.y), yaw: end.yaw + yaw, speed, blow, time: end.time + t, ..*end }
    }
    /// Пройденное от начала, поворот и скорость. Партия идёт шагами по тридцатой секунды, скорость клиент сглаживает.
    fn path(&self, t: f32, end: &Pose) -> (Vec2, f32, f32) {
        let (mut at, mut was, mut yaw, mut speed) = (Vec2::ZERO, Vec2::ZERO, 0.0f32, 0.0f32);
        let ticks = t * 30.0;
        for k in 0..=ticks as u32 {
            was = at;
            let now = k as f32 / 30.0;
            let late = now >= 2.0;
            let go = match self.what {
                What::Start => now >= 1.0,
                What::Stop => !late,
                _ => true,
            };
            let to = match self.what {
                What::Turn if late => -FRAC_PI_2,
                What::Back if late => PI,
                What::Side if late => -0.9,
                _ => 0.0,
            };
            // Боком лицо остаётся на жертве.
            let face = if self.what == What::Side { 0.0 } else { to };
            yaw += (face - yaw).clamp(-9.0 / 30.0, 9.0 / 30.0);
            let v = if go { self.pace } else { 0.0 };
            speed += (v - speed) * if end.alive { 1.0 } else { 0.28 };
            at += Vec2::new(-to.sin(), -to.cos()) * v / 30.0;
        }
        (was + (at - was) * ticks.fract(), yaw, speed)
    }
}

/// Фонарик другого игрока.
#[derive(Component)]
struct Lamp(usize);

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    // Лепка всех нарядов занимает доли секунды, если разложить её по ядрам.
    // Телефону хватает одного наряда на особый вид: каждый — это лишние мегабайты.
    let twin = |k: usize| crate::canvas::phone() && (HURT..PEOPLE).contains(&k) && (k - HURT) % 2 == 1;
    let done: Vec<_> = std::thread::scope(|s| {
        let jobs: Vec<_> = (0..SETS).filter(|&k| !twin(k)).map(|k| s.spawn(move || figure::body(k).map(|parts| parts.map(|p| p.mesh())))).collect();
        jobs.into_iter().map(|j| j.join().expect("лепка фигур")).collect()
    });
    let mut done = done.into_iter();
    let mut sets: Vec<[[Handle<Mesh>; PARTS]; LODS]> = vec![];
    for k in 0..SETS {
        let set = if twin(k) { sets[k - 1].clone() } else { done.next().expect("наряд слеплен").map(|parts| parts.map(|m| meshes.add(m))) };
        sets.push(set);
    }
    commands.insert_resource(Wardrobe {
        sets,
        pools: [0.0, 1.0, 2.0].map(|k| meshes.add(figure::pool(k).mesh())),
        arms: ALL_ITEMS.iter().map(|i| crate::arms::weapon(*i).map(|b| meshes.add(crate::shapes::model(&b)))).collect(),
    });
}

/// Наряд тела с этим номером.
fn attire(i: u32, breed: Breed) -> usize {
    match breed {
        Breed::Plain => i as usize * 7 % ROT,
        Breed::Police => POLICE + i as usize % 2,
        Breed::Soldier => SOLDIER + i as usize % 2,
        Breed::Hurt => HURT + i as usize % 2,
        Breed::Fresh => FRESH + i as usize % 2,
        Breed::Heavy => HEAVY + i as usize % 2,
        Breed::Blind => BLIND + i as usize % 2,
        Breed::Sharp => SHARP + i as usize % 2,
    }
}

/// Чем походка вида отличается от обычной: по ней его узнают раньше, чем разглядят одежду.
struct Gait {
    /// Волочит ногу: 1 — тащит её за собой. None — у каждого своя хромота.
    limp: Option<f32>,
    /// Сутулость и наклон головы. None — у каждого свои.
    hunch: Option<f32>,
    tilt: Option<f32>,
    /// Во сколько раз сильнее его валит с боку на бок и длиннее ли шаг.
    roll: f32,
    step: f32,
    /// Насколько расставлены ноги и отведены руки.
    wide: f32,
    /// Рост, толщина и на сколько выше сидит голова.
    tall: f32,
    girth: f32,
    neck: f32,
}
fn gait(b: Breed) -> Gait {
    let plain = Gait { limp: None, hunch: None, tilt: None, roll: 1.0, step: 1.0, wide: 0.0, tall: 1.0, girth: 1.0, neck: 0.0 };
    match b {
        Breed::Plain | Breed::Police | Breed::Soldier => plain,
        Breed::Hurt => Gait { limp: Some(1.0), hunch: Some(0.8), tilt: Some(0.4), roll: 1.7, step: 0.72, ..plain },
        // Держится прямо и на бегу работает руками, как живой.
        Breed::Fresh => Gait { limp: Some(0.0), hunch: Some(0.02), tilt: Some(0.0), roll: 0.4, step: 1.1, ..plain },
        // Идёт вразвалку.
        Breed::Heavy => Gait { limp: Some(0.0), hunch: Some(0.16), tilt: Some(0.0), roll: 2.6, step: 0.95, wide: 1.0, tall: 1.09, girth: 1.2, neck: -0.035 },
        Breed::Blind => Gait { limp: Some(0.1), hunch: Some(0.1), tilt: Some(0.5), step: 0.8, ..plain },
        // Стоит столбом и водит головой.
        Breed::Sharp => Gait { limp: Some(0.0), hunch: Some(-0.04), tilt: Some(0.0), roll: 0.5, step: 1.15, tall: 1.11, girth: 0.92, neck: 0.05, ..plain },
    }
}

fn spawn(commands: &mut Commands, w: &Wardrobe, skin: &ModelSkin, who: Who, breed: Breed, at: Vec3, phase: f32) -> Figure {
    let (set, person) = match who {
        Who::Body(i) => (attire(i, breed), None),
        Who::Person(k) => (PEOPLE + k % (SETS - PEOPLE), Some(k)),
    };
    let parts: [Entity; PARTS] = std::array::from_fn(|k| commands.spawn((Mesh3d(w.sets[set][LODS - 1][k].clone()), MeshMaterial3d(skin.0.clone()), MeshTag::default(), Transform::default())).id());
    use Part::*;
    let id = |p: Part| parts[p as usize];
    for (up, down) in [(Pelvis, Chest), (Chest, Head), (Chest, ArmL), (Chest, ArmR), (ArmL, ForeL), (ArmR, ForeR), (ThighL, ShinL), (ThighR, ShinR), (Pelvis, ThighL), (Pelvis, ThighR)] {
        commands.entity(id(up)).add_child(id(down));
    }
    if let Some(k) = person {
        let lamp = commands.spawn((Lamp(k), SpotLight { color: Color::srgb(1.0, 0.93, 0.8), intensity: 0.0, range: 36.0, inner_angle: 0.16, outer_angle: 0.46, ..default() }, Transform::from_xyz(0.0, 0.12, -0.2))).id();
        commands.entity(id(Head)).add_child(lamp);
    }
    let held = commands.spawn((Transform::default(), Visibility::Hidden)).id();
    commands.entity(id(ForeR)).add_child(held);
    let root = commands.spawn((Transform::default(), Visibility::default())).add_child(id(Pelvis)).id();
    Figure { root, parts, held, pool: None, spill: 0.0, weapon: None, set, lod: LODS - 1, foot: None, hit: false, flash: 0.0, sky: -1.0, sky_to: 1.0, mark: u32::MAX, m: Motion::new(at, phase) }
}

/// Что фигура делает сейчас.
struct Pose {
    at: Vec3,
    yaw: f32,
    /// Наклон взгляда вверх.
    pitch: f32,
    /// Метров в секунду.
    speed: f32,
    /// Тянется к человеку.
    reach: bool,
    /// Лицо того, за кем гонится.
    prey: Option<Vec3>,
    /// Лежит: мёртвый, спящий или ползущий.
    flat: bool,
    crawl: bool,
    /// Замах 0..1.
    blow: f32,
    /// Фаза шага от партии: растёт на месте, когда тело ломает дверь.
    walk: f32,
    crouch: bool,
    stun: bool,
    alive: bool,
    breed: Breed,
    /// Нога перебита.
    lame: bool,
    /// Спит стоя: голова на груди, не качается.
    asleep: bool,
    /// Куда повёрнута стена с лестницей, на которой висит.
    rung: Option<f32>,
    /// Перелезает подоконник или забор.
    ledge: bool,
    gun: bool,
    armed: bool,
    seed: u32,
    time: f32,
}

/// Радиан перехвата рук на блок высоты: ступени через полблока.
const CLIMB_TURN: f32 = PI;
fn mix(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}

/// Метров за два шага: на бегу шаг длиннее.
fn pair(run: f32, step: f32) -> f32 {
    (1.35 + 1.0 * run) * step
}
/// Мах бедра от 1 вперёд до -1 назад. Опорная нога уходит назад ровно с той скоростью, с какой идёт тело, и по земле не скользит.
fn sweep(phase: f32) -> f32 {
    let u = phase.rem_euclid(TAU);
    if (FRAC_PI_2..=PI + FRAC_PI_2).contains(&u) { 1.0 - 2.0 * (u - FRAC_PI_2) / PI } else { u.sin() }
}

/// Повороты суставов и место таза над ногами.
struct Joints {
    turn: [Quat; PARTS],
    hip: f32,
    /// Поворот ружья в кисти, чтобы ствол смотрел туда же, куда глаза.
    gun: Option<Quat>,
}

/// Своё случайное число тела по номеру свойства, 0..1.
fn trait_of(seed: u32, k: u32) -> f32 {
    let h = (seed.wrapping_mul(0x9E37_79B1) ^ k.wrapping_mul(0x85EB_CA77)).wrapping_mul(0x2C1B_3C6D);
    ((h ^ (h >> 15)) & 0xFFFF) as f32 / 65535.0
}

/// Плечо и предплечье, чтобы кисть пришла в точку to от плеча. Локоть уходит в сторону pole.
fn arm_to(to: Vec3, pole: Vec3) -> (Quat, Quat) {
    let len = to.length().clamp(0.12, ARM + GRIP - 0.01);
    let dir = to.normalize_or(Vec3::NEG_Y);
    let a = ((ARM * ARM + len * len - GRIP * GRIP) / (2.0 * ARM * len)).clamp(-1.0, 1.0).acos();
    let side = (pole - dir * pole.dot(dir)).normalize_or(Vec3::X);
    let elbow = (dir * a.cos() + side * a.sin()) * ARM;
    // Предплечье сгибается вокруг X, поэтому ось X плеча смотрит поперёк сгиба.
    let frame = |down: Vec3, x: Vec3| {
        let y = -down.normalize_or(Vec3::NEG_Y);
        let x = (x - y * x.dot(y)).normalize_or(Vec3::X);
        Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y)))
    };
    let x = side.cross(dir).normalize_or(Vec3::X);
    let x = if x.x < 0.0 { -x } else { x };
    let (up, low) = (frame(elbow, x), frame(dir * len - elbow, x));
    (up, up.inverse() * low)
}

fn joints(f: &Motion, p: &Pose) -> Joints {
    use Part::*;
    let r = |k: u32| trait_of(p.seed, k);
    let mut t = [Quat::IDENTITY; PARTS];
    let mut hold = None;
    let rx = Quat::from_rotation_x;
    let up = 1.0 - f.fall;
    let run = f.stride * ((p.speed - 2.2) / 2.5).clamp(0.0, 1.0);
    // Мёртвые волочат ногу, сутулятся и держат голову набок. Живые идут ровно.
    let own = gait(p.breed);
    let (limp, hunch, tilt) = if p.alive { (0.0, 0.0, 0.0) } else { (own.limp.unwrap_or((r(1) - 0.35).max(0.0) * 1.1), own.hunch.unwrap_or(0.12 + 0.28 * r(2)), own.tilt.unwrap_or((r(3) - 0.5) * 0.7)) };
    let limp = if p.lame { limp.max(0.85) } else { limp };
    // У раненых разодрана правая.
    let bad = if r(4) < 0.5 && p.breed != Breed::Hurt { 0 } else { 1 };
    let sway = (p.time * (0.9 + 0.5 * r(5)) + r(6) * TAU).sin() * if p.asleep { 0.15 } else { 1.0 };
    let calm = 1.0 - f.stride;
    // Стоят по-разному: кто-то уронил голову на грудь, кто-то задрал её вверх, остальные смотрят перед собой.
    let idle = if p.alive || p.stun { 0.0 } else { calm * (1.0 - f.reach) * up };
    let (hunch, gape) = match r(31) {
        _ if p.asleep => (hunch + 0.30, -0.75),
        _ if own.hunch.is_some() => (hunch, 0.0),
        a if a < 0.35 => (hunch + 0.30 * idle, -0.42 * idle),
        a if a < 0.52 => (hunch, 0.55 * idle),
        _ => (hunch, 0.0),
    };
    // Мёртвых на каждом шаге валит в сторону опорной ноги, на повороте все клонятся внутрь.
    let roll = if p.alive { 0.05 } else { (0.05 + 0.09 * r(33)) * own.roll } * f.phase.sin() * f.stride + f.turn * 0.035 * (0.3 + run);

    // Ноги: одна в полшага от другой. Опорная почти прямая, переносимая сгибается.
    let wide = pair(run, if p.alive { 1.0 } else { own.step }) / 3.45;
    let mut sole = [0.0f32; 2];
    let mut legs = [(0.0f32, 0.0f32); 2];
    for k in 0..2 {
        let phase = f.phase + if k == 0 { 0.0 } else { PI };
        let weak = if k == bad { limp } else { 0.0 };
        let thigh = f.stride * (sweep(phase) * wide * (1.0 - 0.55 * weak) + 0.10 + 0.18 * run) + f.low * if k == 0 { 1.35 } else { 0.75 } + if p.alive || k != bad { 0.0 } else { 0.42 * f.follow * calm };
        let lift = phase.cos().max(0.0).powf(0.8);
        let bend = 0.07 + 0.05 * hunch + f.stride * (lift * (0.62 + 0.85 * run) * (1.0 - 0.75 * weak) + 0.10 + 0.22 * run) + f.low * if k == 0 { 1.55 } else { 1.75 } + f.jolt * 0.25 + if p.alive || k != bad { 0.0 } else { 0.5 * f.follow * calm };
        // Больная нога не сгибается и тащится сзади.
        let drag = (weak - 0.7).max(0.0) / 0.3 * f.stride;
        let (thigh, bend) = (mix(thigh, thigh * 0.45 - 0.30, drag), mix(bend, 0.12, drag));
        // На лестнице колени по очереди идут вверх, на подоконник закидывают одну ногу.
        let up = (f.rise * CLIMB_TURN + if k == 0 { 0.0 } else { PI }).sin() * 0.5 + 0.5;
        let (thigh, bend) = (mix(thigh, 0.45 + 0.95 * up, f.hang), mix(bend, 0.75 + 0.85 * up, f.hang));
        let (thigh, bend) = (mix(thigh, if k == bad { -0.35 } else { 1.75 }, f.over), mix(bend, if k == bad { 0.5 } else { 1.9 }, f.over));
        legs[k] = (thigh, bend);
        sole[k] = THIGH * thigh.cos() + SHIN * (thigh - bend).cos();
    }
    // Таз на такой высоте, чтобы нижняя подошва касалась земли; при беге есть миг полёта.
    let hip = sole[0].max(sole[1]) + run * 0.05 * (f.phase * 2.0).cos().abs();
    let drop = limp * f.stride * 0.09 * (f.phase + if bad == 0 { PI } else { 0.0 }).sin();

    let twist = f.phase.sin() * f.stride * (0.10 + 0.10 * run);
    let lean = 0.05 * f.stride + 0.16 * run + hunch * 0.5 + 0.35 * f.low + 1.0 * f.over - 0.42 * f.jolt - if p.stun { 0.12 } else { 0.0 };
    let strike = f.follow;
    let wind = p.blow * (1.0 - f.follow);
    t[Pelvis as usize] = Quat::from_euler(EulerRot::YXZ, (twist + 0.6 * f.side) * up, (-lean * 0.45) * up, (drop + roll + sway * 0.02 * calm) * up);
    let breath = (p.time * 1.7 + r(7) * TAU).sin() * 0.018;
    let side = if r(8) < 0.5 { -1.0 } else { 1.0 };
    // Слепое поворачивает к звуку ухо, зоркое водит головой из стороны в сторону с остановками.
    let scan = match p.breed {
        Breed::Blind => 0.55 * (p.time * 0.8 + r(6) * TAU).sin().signum() * (p.time * 0.8 + r(6) * TAU).sin().abs().powf(0.4),
        Breed::Sharp => 1.05 * ((p.time * 0.9 + r(6) * TAU).sin() * 1.8).clamp(-1.0, 1.0),
        _ => 0.0,
    } * (1.0 - f.reach) * if p.alive || p.stun || p.asleep { 0.0 } else { 1.0 };
    t[Chest as usize] = Quat::from_euler(EulerRot::YXZ, (-2.0 * twist - 0.6 * f.side + side * (0.35 * wind - 0.55 * strike) + 0.4 * f.jolt * side) * up, (-lean * 0.75 - hunch * 0.35 + 0.22 * wind - 0.42 * strike + breath) * up, (-drop * 1.5 - roll * 0.6 + sway * 0.03 * calm + tilt * 0.12) * up) * Quat::from_rotation_y(f.look.x * 0.25 * up);
    let nod = if p.alive { p.pitch * 0.8 + lean * 0.9 } else { lean * 1.1 + hunch * 0.35 + 0.05 * (f.phase * 2.0).sin() * f.stride + 0.3 * f.jolt };
    // Изредка голова дёргается.
    let tic = if p.alive || p.reach || p.asleep { 0.0 } else { ((p.time * 0.37 + r(9) * 9.0).fract() * 14.0 - 13.0).max(0.0) * 0.35 * (p.time * 31.0).sin() };
    t[Head as usize] = Quat::from_euler(EulerRot::YXZ, (sway * 0.12 * calm * if p.alive { 0.4 } else { 1.0 } + tic + scan + f.look.x * 0.75) * up, (nod + gape + f.look.y) * up, tilt * (1.0 - 0.7 * f.reach) * up);

    for k in 0..2 {
        let s = if k == 0 { -1.0f32 } else { 1.0 };
        let (thigh, bend) = legs[k];
        // Пелвис наклонён, ноги нет.
        let level = t[Pelvis as usize].inverse();
        t[ThighL as usize + k] = level.slerp(Quat::IDENTITY, f.fall) * Quat::from_rotation_y(f.side * up) * Quat::from_euler(EulerRot::ZXY, s * (0.03 + 0.07 * f.low + 0.10 * own.wide + 0.22 * f.hang), thigh * up, -s * 0.06);
        t[ShinL as usize + k] = rx(-bend * up);

        // Руки: болтаются в такт противоположной ноге, у погони вытянуты вперёд вразнобой.
        let swing = -(f.phase + if k == 0 { 0.0 } else { PI }).sin() * f.stride;
        let lame = if p.alive { 0.0 } else { r(10 + k as u32) };
        // У свежего руки ходят в такт, как у живого.
        let quick = p.alive || p.breed == Breed::Fresh;
        let lame = if quick { 0.0 } else { lame };
        let hang = Quat::from_euler(EulerRot::ZXY, s * (0.10 + 0.08 * lame + 0.10 * run + 0.30 * own.wide), swing * (0.32 + 0.45 * run) * (1.0 - 0.6 * lame) + hunch * 0.5 + if p.alive { 0.06 } else { 0.12 }, 0.0);
        let elbow = 0.22 + 0.5 * lame * hunch * 2.0 + run * if quick { 1.15 } else { 0.3 } + 0.12 * swing.max(0.0);
        let first = if (side > 0.0) == (k == 1) { 1.0 } else { 0.0 };
        let paw = (p.time * (2.3 + r(12)) + k as f32 * 2.1 + r(13) * TAU).sin();
        let high = 1.28 - 0.38 * lame + 0.13 * paw + lean * 0.8;
        // Удар: замах вверх и назад, затем обе руки падают, одна раньше другой.
        let hit = wind * (0.75 + 0.45 * first) - strike * (0.75 + 0.35 * first);
        let claw = Quat::from_euler(EulerRot::ZXY, s * (0.06 + 0.16 * lame), high + hit, -s * 0.12);
        let grab = 0.42 + 0.35 * lame + 0.12 * paw + 0.75 * wind - 0.25 * strike;
        let (mut a, mut b) = (hang.slerp(claw, f.reach), elbow + (grab - elbow) * f.reach);
        if p.alive && !p.gun {
            // Удар человека: рука с оружием идёт сверху вниз.
            let (w, h) = (wind * if k == 1 { 1.0 } else { 0.25 }, strike * if k == 1 { 1.0 } else { 0.2 });
            a = a.slerp(Quat::from_euler(EulerRot::ZXY, s * 0.35, 2.3 * w + 0.75 * h, 0.0), (w + h).min(1.0));
            b += 0.9 * w - 0.1 * h + if p.armed && k == 1 { 0.55 } else { 0.0 };
        }
        if p.breed == Breed::Blind && !p.alive && !p.asleep {
            // Идёт на ощупь: руки перед собой, ладони водят по сторонам.
            let feel = (p.time * 1.4 + k as f32 * 2.2 + r(13) * TAU).sin();
            let on = (0.35 + 0.65 * f.stride) * (1.0 - f.reach);
            a = a.slerp(Quat::from_euler(EulerRot::ZXY, s * (0.10 + 0.22 * feel), 0.95 + 0.16 * feel, 0.0), on);
            b += (0.55 - b) * on;
        }
        if p.breed == Breed::Hurt && !p.alive && k == 0 {
            // Прижимает руку к боку, хватает только другой.
            let on = 1.0 - 0.6 * wind.max(strike);
            a = a.slerp(Quat::from_euler(EulerRot::ZXY, 0.12, 0.42, -0.75), on);
            b += (1.75 - b) * on;
        }
        if f.hang > 0.0 {
            // Руки перехватывают ступени: одна вверху, другая у груди.
            let high = (f.rise * CLIMB_TURN + if k == 0 { PI } else { 0.0 }).sin() * 0.5 + 0.5;
            a = a.slerp(Quat::from_euler(EulerRot::ZXY, s * 0.12, 1.25 + 1.25 * high, 0.0), f.hang);
            b += (1.35 - 0.95 * high - b) * f.hang;
        }
        if f.over > 0.0 {
            // Обе ладони на подоконнике.
            a = a.slerp(Quat::from_euler(EulerRot::ZXY, s * 0.28, 1.15, 0.0), f.over);
            b += (0.35 - b) * f.over;
        }
        t[ArmL as usize + k] = a.slerp(Quat::IDENTITY, f.fall);
        t[ForeL as usize + k] = rx(b * up);
        if p.gun && up > 0.5 && f.hang < 0.5 {
            // Ружьё у плеча: правая кисть на рукояти, левая на цевье.
            let aim = Quat::from_rotation_x(p.pitch + lean * 0.75);
            let chest = Vec3::new(s * SHOULDER[0], SHOULDER[1], 0.0);
            let to = if k == 1 { Vec3::new(0.10, 0.27, -0.30) } else { Vec3::new(0.06, 0.29, -0.52) };
            let to = aim * (to - Vec3::Y * 0.3) + Vec3::Y * 0.3 - chest;
            let (u, l) = arm_to(to, Vec3::new(s * 0.6, -1.0, 0.1));
            (t[ArmL as usize + k], t[ForeL as usize + k]) = (u, l);
            if k == 1 {
                hold = Some((u * l).inverse() * aim);
            }
        }
    }

    if f.fall > 0.0 {
        // Лежащий: руки и ноги раскинуты по земле, каждый по-своему.
        let mut lay = |p: Part, q: Quat| t[p as usize] = t[p as usize].slerp(q, f.fall);
        let rz = Quat::from_rotation_z;
        let back = r(14) < 0.5;
        if p.crawl {
            let pull = f.phase.sin();
            lay(Head, rx(1.0 + p.pitch * 0.5));
            for (k, s) in [-1.0f32, 1.0].into_iter().enumerate() {
                let m = if k == 0 { pull } else { -pull };
                lay([ArmL, ArmR][k], Quat::from_euler(EulerRot::ZXY, s * (2.0 + 0.45 * m), 0.25, 0.0));
                lay([ForeL, ForeR][k], rz(s * (0.9 - 0.35 * m)));
                lay([ThighL, ThighR][k], Quat::from_euler(EulerRot::ZXY, s * (0.25 - 0.25 * m), 0.0, 0.0));
                lay([ShinL, ShinR][k], rz(-s * (0.35 - 0.3 * m)));
            }
        } else {
            lay(Pelvis, rz((r(15) - 0.5) * 0.3));
            lay(Chest, Quat::from_euler(EulerRot::YXZ, (r(16) - 0.5) * 0.4, 0.0, (r(17) - 0.5) * 0.5));
            lay(Head, Quat::from_euler(EulerRot::YXZ, (r(18) - 0.5) * 2.0, if back { 0.12 } else { 0.25 }, (r(19) - 0.5) * 0.5));
            for (k, s) in [-1.0f32, 1.0].into_iter().enumerate() {
                let q = |j: u32| r(20 + j * 2 + k as u32);
                lay([ArmL, ArmR][k], Quat::from_euler(EulerRot::ZXY, s * (0.25 + 2.1 * q(0)), if back { -0.12 } else { 0.12 }, 0.0));
                lay([ForeL, ForeR][k], rz(s * (q(1) - 0.35) * 1.7));
                lay([ThighL, ThighR][k], Quat::from_euler(EulerRot::ZXY, s * (0.05 + 0.5 * q(2)), 0.0, s * 0.35));
                lay([ShinL, ShinR][k], rz(-s * q(3) * 1.1));
            }
        }
    }
    Joints { turn: t, hip, gun: hold }
}

/// Куда поставить фигуру и её части.
struct Placed {
    root: Transform,
    parts: [Transform; PARTS],
    gun: Option<Quat>,
}

fn pose(f: &mut Motion, p: &mut Pose, dt: f32) -> Placed {
    f.age = f.age.saturating_add(1);
    let fresh = f.age <= 2;
    let ease = |a: &mut f32, b: f32, k: f32| *a += (b - *a) * if fresh { 1.0 } else { 1.0 - (-k * dt).exp() };
    let own = if p.alive { gait(Breed::Plain) } else { gait(p.breed) };
    // На лестнице считается высота, а не шаги, и лицо повёрнуто к стене.
    if let Some(to) = p.rung {
        f.rise = if fresh { p.at.y } else { f.rise + (p.at.y - f.was.y).clamp(-0.5, 0.5) } % TAU;
        (p.yaw, p.reach) = (to, false);
    }
    ease(&mut f.hang, f32::from(u8::from(p.rung.is_some() && !p.flat)), 7.0);
    ease(&mut f.over, f32::from(u8::from(p.ledge && !p.flat)), 7.0);
    // Путь за кадр крутит фазу шага: полный цикл — два шага.
    let gone = Vec2::new(p.at.x - f.was.x, p.at.z - f.was.z);
    let way = gone.length();
    f.was = p.at;
    let mut back = 1.0;
    let mut side = 0.0;
    if way > 0.25 * dt && way < 1.5 && !p.flat && !f.yaw.is_nan() {
        side = ((-gone.x).atan2(-gone.y) - f.yaw + PI).rem_euclid(TAU) - PI;
        // Пятится: таз разворачивается в другую сторону, шаги идут назад.
        if side.abs() > 1.85 {
            side -= PI * side.signum();
            back = -1.0;
        }
    }
    ease(&mut f.side, side.clamp(-1.3, 1.3), 9.0);
    let run = ((p.speed - 2.2) / 2.5).clamp(0.0, 1.0);
    if way < 1.5 {
        f.phase = (f.phase + back * way * TAU / (pair(run, own.step) * f.stride.max(0.35)) * if p.crawl { 1.6 } else { 1.0 }).rem_euclid(TAU);
    }
    // Ломает дверь: бьёт в неё руками, пока не поддастся.
    f.pound = if p.walk > f.walk + 1e-4 && way < 0.002 { 0.3 } else { f.pound - dt };
    f.walk = p.walk;
    if f.pound > 0.0 && !p.flat {
        (p.reach, p.blow) = (true, ((p.walk / 5.0).fract() * 1.35).min(1.0));
    }
    if f.yaw.is_nan() {
        f.yaw = p.yaw;
    }
    // Тело доворачивается, а не прыгает на новый угол; на месте при этом переступает.
    let off = (p.yaw - f.yaw + PI).rem_euclid(TAU) - PI;
    let step = off * if fresh { 1.0 } else { 1.0 - (-dt * if p.alive { 24.0 } else { 9.0 }).exp() };
    f.yaw += step;
    let rate = if fresh || dt <= 0.0 { 0.0 } else { (step / dt).clamp(-4.0, 4.0) };
    ease(&mut f.turn, rate, 8.0);
    if !p.flat {
        f.phase = (f.phase + step.abs() * 1.4) % TAU;
    }
    let shuffle = if p.flat { 0.0 } else { (f.turn.abs() * 0.3).min(0.5) };
    // Голова следит за жертвой.
    let look = p.prey.map_or(Vec2::ZERO, |e| {
        let d = Quat::from_rotation_y(-f.yaw) * (e - p.at - Vec3::Y * 1.6);
        Vec2::new((-d.x).atan2(-d.z).clamp(-1.2, 1.2), d.y.atan2(d.xz().length()).clamp(-0.6, 0.7))
    });
    ease(&mut f.look.x, look.x, 7.0);
    ease(&mut f.look.y, look.y, 7.0);
    ease(&mut f.stride, (p.speed / 0.9).clamp(0.0, 1.0).max(shuffle), 8.0);
    ease(&mut f.reach, f32::from(u8::from(p.reach)), 4.0);
    ease(&mut f.low, f32::from(u8::from(p.crouch)), 10.0);
    // Падают с разгоном: сначала подкашиваются ноги.
    let to = f32::from(u8::from(p.flat));
    if to > f.fall && !p.crawl { f.fall = if fresh { 1.0 } else { (f.fall + dt * (0.7 + 5.0 * f.fall)).min(1.0) } } else { ease(&mut f.fall, to, 7.0) }
    if p.blow < f.blow - 0.2 {
        f.follow = 1.0;
    }
    f.blow = p.blow;
    f.follow = (f.follow - dt * 3.2).max(0.0);
    f.jolt *= (-6.0 * dt).exp();

    let j = joints(f, p);
    // Нечётные падают ничком. Тело ложится серединой на прежнее место.
    let face_down = p.crawl || trait_of(p.seed, 14) >= 0.5;
    let back = if face_down { -1.0 } else { 1.0 };
    // Падая, тело ещё и доворачивается.
    let turn = Quat::from_rotation_y(f.yaw + if p.alive { 0.0 } else { (trait_of(p.seed, 34) - 0.5) * 1.1 * f.fall });
    // Рост у всех разный.
    let tall = own.tall * if p.alive { 1.0 } else if p.breed == Breed::Plain { 0.93 + 0.14 * trait_of(p.seed, 35) } else { 0.97 + 0.06 * trait_of(p.seed, 35) };
    // Сначала оседает на колени, потом валится.
    let sink = (f.fall * (1.0 - f.fall) * 4.0) * 0.22;
    let shift = turn * Vec3::new(0.0, 0.125 * f.fall, back * -0.85 * f.fall);
    let root = Transform::from_translation(p.at + shift).with_rotation(turn * Quat::from_rotation_x(back * FRAC_PI_2 * f.fall)).with_scale(Vec3::new(tall * own.girth, tall, tall * own.girth));
    let place = |k: usize| -> Vec3 {
        use figure::ALL;
        match ALL[k] {
            // Удар бросает мёртвого вперёд.
            Part::Pelvis => Vec3::new(0.0, j.hip * (1.0 - f.fall) + HIP * f.fall - sink, if p.alive { 0.0 } else { -0.16 * f.follow * (1.0 - f.fall) }),
            Part::Chest => Vec3::Y * SPINE,
            Part::Head => Vec3::new(0.0, NECK + own.neck, -0.008),
            Part::ArmL | Part::ArmR => Vec3::new(if ALL[k] == Part::ArmL { -SHOULDER[0] } else { SHOULDER[0] }, SHOULDER[1], 0.0),
            Part::ForeL | Part::ForeR => Vec3::Y * -ARM,
            Part::ThighL | Part::ThighR => Vec3::X * if ALL[k] == Part::ThighL { -LEG } else { LEG },
            Part::ShinL | Part::ShinR => Vec3::Y * -THIGH,
        }
    };
    Placed { root, parts: std::array::from_fn(|k| Transform::from_translation(place(k)).with_rotation(j.turn[k])), gun: j.gun }
}

/// Стена за лестницей, на которой держится стоящий в p: куда к ней повернуться. None — стоит на полу.
/// Лестница висит спиной к ближайшему целому блоку, как в `blocks`.
fn rung(w: &world::World, p: Vec3) -> Option<f32> {
    let c = cell(p.into());
    if !w.rung(c) || w.get([c[0], c[1] - 1, c[2]]).solid() && p.y - (c[1] as f32) < 0.05 {
        return None;
    }
    let wall = |y: i32| [(0, -1), (-1, 0), (0, 1), (1, 0)].into_iter().find(|d| full(w.get([c[0] + d.0, y, c[2] + d.1])));
    let (x, z) = wall(c[1]).or_else(|| wall(c[1] - 1))?;
    Some((-x as f32).atan2(-z as f32))
}

/// Тело на подоконнике или уже заносит на него ногу.
fn over(w: &world::World, p: Vec3, yaw: f32) -> bool {
    let ahead = Quat::from_rotation_y(yaw) * Vec3::NEG_Z;
    // Лезут поперёк, а смотреть тело может и чуть вбок.
    let way = if ahead.x.abs() > ahead.z.abs() { [ahead.x.signum() as i32, 0] } else { [0, ahead.z.signum() as i32] };
    let next = p + ahead * 0.45;
    [p, next].into_iter().any(|p| {
        let c = cell(p.into());
        sim::ledge(w, [c[0], (p.y + 0.5).floor() as i32, c[2]], way) || sim::ledge(w, [c[0], (p.y + 0.3).floor() as i32 + 1, c[2]], way)
    })
}

/// Сколько неба видно из места: под открытым небом 1, у окна и двери меньше, в глубине дома почти ничего.
pub fn sky_at(s: &Session, p: Vec3) -> f32 {
    let c = cell(p.into());
    let get = |d: [i32; 3]| s.world().get([c[0] + d[0], c[1] + d[1], c[2] + d[2]]);
    let roofed = |x: i32, z: i32| (2..NY - c[1]).any(|y| full(get([x, y, z])));
    if !roofed(0, 0) {
        return 1.0;
    }
    let mut best: f32 = 0.3;
    for (x, z) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, 1), (1, -1), (-1, -1)] {
        for d in 1..=7 {
            if full(get([x * d, 1, z * d])) {
                break;
            }
            if !roofed(x * d, z * d) {
                best = best.max(1.0 - d as f32 * 0.11);
                break;
            }
        }
    }
    best
}

fn figures(mut commands: Commands, s: Res<Session>, (w, skin): (Res<Wardrobe>, Res<ModelSkin>), time: Res<Time>, mut crowd: ResMut<Crowd>, mut places: Query<&mut Transform>, mut lamps: Query<(&Lamp, &mut SpotLight)>, (parade, film): (Res<Parade>, Res<crate::finale::Film>), sight: Single<&GlobalTransform, With<crate::player::Eye>>) {
    let dt = time.delta_secs();
    let now = s.now();
    // В финальной сцене рисуем её людей и толпу, а расстояния считаем от камеры.
    let cast = film.cast.as_ref();
    let (persons, bodies) = cast.map_or((&now.people, &now.bodies), |c| (&c.people, &c.bodies));
    let eye = if cast.is_some() { sight.translation() } else { Vec3::from(now.people[s.me()].p) };
    let near = |p: [f32; 3]| Vec3::from(p).distance_squared(eye) < FAR * FAR;
    let c = &mut *crowd;
    // Новый снимок — новые фигуры.
    let anew = parade.is_changed();
    c.all.retain(|who, f| {
        let keep = match *who {
            Who::Body(i) => (if cast.is_some() { bodies.iter().find(|b| b.id == i) } else { now.body(i) }).is_some_and(|b| near(b.p)) || parade.0 > 0 && i >= SHOW && !anew,
            Who::Person(k) => persons.get(k).is_some_and(|p| p.here) || parade.0 > 0 && k >= 90 && !anew,
        };
        if !keep {
            if let Some(e) = f.pool {
                commands.entity(e).despawn();
            }
            commands.entity(f.root).despawn();
        }
        keep
    });

    let mut show = |who: Who, breed: Breed, mut p: Pose, hit: bool, held: Option<Item>, phase: f32, act: Option<Act>, commands: &mut Commands, places: &mut Query<&mut Transform>| {
        let f = c.all.entry(who).or_insert_with(|| spawn(commands, &w, &skin, who, breed, p.at, phase));
        // Ноги на нарисованной земле. Шаг на ступеньку и сдвиг земли гасят друг друга, остальное догоняем плавно.
        let (y, to) = (p.at.y, s.rise(p.at.into()));
        let was = f.foot.unwrap_or((y, to));
        let step = y - was.0;
        let kept = if step.abs() > 0.6 { was.1 - step } else { was.1 };
        let lift = if (kept - to).abs() < 1.2 { to + (kept - to) * (-12.0 * dt).exp() } else { to };
        f.foot = Some((y, lift));
        p.at.y += lift;
        if hit && !f.hit {
            (f.flash, f.m.jolt) = (1.0, 1.0);
        } else {
            f.flash = (f.flash - dt * 5.0).max(0.0);
        }
        f.hit = hit;
        // Небо над головой проверяем не каждый кадр, у разных тел в разные кадры.
        if f.sky < 0.0 || (f.m.age + p.seed).is_multiple_of(9) {
            f.sky_to = sky_at(&s, p.at);
        }
        f.sky = if f.sky < 0.0 { f.sky_to } else { f.sky + (f.sky_to - f.sky) * (1.0 - (-5.0 * dt).exp()) };
        let shade = match who {
            Who::Body(i) => (trait_of(i, 30) * 254.0) as u8 + 1,
            Who::Person(_) => 0,
        };
        let mark = tag(f.sky, f.flash, shade);
        if f.mark != mark.value {
            f.mark = mark.value;
            for e in f.parts.into_iter().chain([f.held]) {
                commands.entity(e).insert(mark.clone());
            }
        }
        let need = lod(p.at.distance(eye), f.lod);
        if need != f.lod {
            f.lod = need;
            for (k, e) in f.parts.into_iter().enumerate() {
                commands.entity(e).insert(Mesh3d(w.sets[f.set][need][k].clone()));
            }
        }
        if f.weapon != held {
            f.weapon = held;
            match held.and_then(|i| Some((i, w.arms[i as usize].clone()?))) {
                Some((i, m)) => {
                    // Ствол вдоль предплечья, клинок поперёк.
                    let turn = if melee(i) { Quat::from_rotation_x(-0.25) } else { Quat::from_rotation_x(-FRAC_PI_2) };
                    commands.entity(f.held).insert((Mesh3d(m), MeshMaterial3d(skin.0.clone()), Transform::from_xyz(0.0, -GRIP, 0.0).with_rotation(turn), Visibility::Inherited));
                }
                None => {
                    commands.entity(f.held).insert(Visibility::Hidden);
                }
            }
        }
        // Проверочная фигура проживает своё движение до нужной секунды и застывает.
        if let (Some(act), 0) = (&act, f.m.age) {
            f.m.was = act.at(0.0, &p).at;
            for k in 0..=(act.until * 60.0) as u32 {
                pose(&mut f.m, &mut act.at(k as f32 / 60.0, &p), 1.0 / 60.0);
            }
        }
        let placed = match &act {
            Some(act) => pose(&mut f.m, &mut act.at(act.until, &p), 0.0),
            None => pose(&mut f.m, &mut p, dt),
        };
        let mut set = |e: Entity, t: Transform| {
            if let Ok(mut place) = places.get_mut(e) {
                *place = t;
            }
        };
        set(f.root, placed.root);
        f.parts.into_iter().zip(placed.parts).for_each(|(e, t)| set(e, t));
        if let Some(q) = placed.gun {
            set(f.held, Transform::from_xyz(0.0, -GRIP, 0.0).with_rotation(q));
        }
        // Кровь растекается секунд десять.
        if p.flat && !p.alive && f.m.fall >= 1.0 && f.spill < 1.0 {
            f.spill = if f.m.age <= 3 { 1.0 } else { (f.spill + dt * 0.1).min(1.0) };
            let e = *f.pool.get_or_insert_with(|| commands.spawn((Mesh3d(w.pools[p.seed as usize % 3].clone()), MeshMaterial3d(skin.0.clone()), mark.clone(), NotShadowCaster)).id());
            let size = 0.25 + 0.75 * f.spill.sqrt();
            commands.entity(e).insert(Transform::from_translation(p.at + Vec3::Y * 0.008).with_rotation(Quat::from_rotation_y(p.yaw)).with_scale(Vec3::new(size, 1.0, size)));
        }
    };

    if let Some(s) = parade.1 {
        let me = &now.people[now.k];
        let ahead = Quat::from_rotation_y(me.yaw);
        for k in 0..10u32 {
            let off = Vec3::new((k as f32 - 4.5) * 1.15, 0.0, -6.0);
            let run = s.act != What::Walk;
            let breed = s.breed.unwrap_or_default();
            let kind = match breed {
                Breed::Hurt => 0.55,
                Breed::Fresh if run => 1.5,
                Breed::Heavy => 0.78,
                _ => 1.0,
            };
            // Крайние видны под углом: каждую доворачиваем, чтобы все были сняты с одной стороны.
            let yaw = me.yaw + PI + s.turn + off.x.atan2(off.z) - PI * off.x.signum();
            let p = Pose { at: Vec3::from(me.p) + ahead * off, yaw, pitch: 0.0, speed: 0.0, reach: run && s.breed.is_some(), prey: None, flat: false, crawl: false, blow: 0.0, walk: 0.0, crouch: false, stun: false, alive: s.breed.is_none(), breed, lame: false, asleep: false, rung: None, ledge: false, gun: false, armed: false, seed: 6, time: 0.0 };
            let pace = match s.breed {
                None => if run { 4.4 } else { 1.8 },
                Some(_) => kind * if run { 2.8 } else { 1.15 },
            };
            let who = if s.breed.is_none() { Who::Person(90 + 4 * k as usize) } else { Who::Body(SHOW + 26 * k) };
            show(who, breed, p, false, None, 0.0, Some(Act { what: s.act, pace, until: s.from + s.gap * k as f32 }), &mut commands, &mut places);
        }
    } else if parade.0 >= KINDS {
        // Все виды в ряд за одним делом: стоят, идут, гонятся, лезут в окно, висят на лестнице.
        let me = &now.people[s.me()];
        let turn = Quat::from_rotation_y(me.yaw);
        let does = parade.0 - KINDS;
        // Окно и лестница настоящие, если они есть в четырнадцати блоках перед глазами: на окне одно тело, на лестнице одно над другим.
        let w = s.world();
        let ahead = |k: i32, y: i32| cell((Vec3::from(me.p) + turn * Vec3::new(0.0, 0.0, -k as f32) + Vec3::Y * y as f32).into());
        let place = match does {
            3 => (1..14).map(|k| ahead(k, 1)).find(|&c| [[0, 1], [1, 0]].into_iter().any(|d| sim::ledge(w, c, d))),
            4 => (1..14).map(|k| ahead(k, 2)).find(|&c| w.rung(c)),
            _ => None,
        };
        for (k, breed) in BREEDS.into_iter().enumerate() {
            let yaw = me.yaw + if does == 0 { PI + 0.3 } else { PI * 0.72 };
            let row = Vec3::from(me.p) + turn * Vec3::new((k as f32 - 3.5) * 1.25, if does == 4 { 0.4 } else { 0.0 }, -5.2);
            let (at, yaw) = match place {
                Some(c) => (Vec3::new(c[0] as f32 + 0.5, c[1] as f32 + if does == 4 { 2.3 * k as f32 - 1.2 } else { 0.0 }, c[2] as f32 + 0.5), if does == 4 { yaw } else { me.yaw + PI }),
                None => (row, yaw),
            };
            if place.is_some() && if does == 4 { !w.rung(cell(at.into())) } else { k != 4 } {
                continue;
            }
            let p = Pose {
                at,
                yaw,
                pitch: 0.0,
                speed: [0.0, 1.15, 2.8, 1.3, 1.6, 0.0][does as usize % 6] * match breed {
                    Breed::Hurt => 0.55,
                    Breed::Fresh if does == 2 => 1.5,
                    Breed::Heavy => 0.78,
                    _ => 1.0,
                },
                reach: does == 2 && breed != Breed::Fresh,
                prey: None,
                flat: false,
                crawl: false,
                blow: 0.0,
                walk: 0.0,
                crouch: false,
                stun: false,
                alive: false,
                breed,
                lame: false,
                asleep: does == 5,
                rung: if place.is_some() { rung(w, at) } else { (does == 4).then_some(yaw) },
                ledge: does == 3,
                gun: false,
                armed: false,
                seed: 2 * k as u32,
                time: 1.0 + k as f32,
            };
            show(Who::Body(SHOW + 2 * k as u32), breed, p, false, None, 1.1, None, &mut commands, &mut places);
        }
    } else if parade.0 > 0 {
        // Ряды: шаг по фазам, погоня по фазам, удар от замаха до конца, лежащие, люди с оружием.
        let me = &now.people[s.me()];
        let turn = Quat::from_rotation_y(me.yaw);
        for k in 0..40u32 {
            let (place, col) = (k / 8, k % 8);
            // Впереди либо люди, либо два ряда мёртвых, которые стоят и бредут.
            let row = if parade.0 == 2 && place < 2 { 5 + place } else { place };
            let at = Vec3::from(me.p) + turn * Vec3::new((col as f32 - 3.5) * 1.05, 0.0, -3.0 - 1.9 * place as f32);
            let person = row == 0;
            let gun = person && col % 2 == 1;
            // Последние в ряду в форме.
            let breed = [Breed::Police, Breed::Police, Breed::Soldier, Breed::Soldier].get((col as usize).wrapping_sub(4)).copied().unwrap_or_default();
            let p = Pose {
                at,
                yaw: me.yaw + if row == 1 || row == 2 { FRAC_PI_2 } else { PI + 0.35 },
                pitch: 0.0,
                speed: [if col > 5 { 1.8 } else { 0.0 }, 1.3, 4.2, 0.6, 0.0, 0.0, 0.7][row as usize],
                reach: row == 2 || row == 3,
                prey: None,
                flat: row == 4,
                crawl: false,
                blow: if row == 3 { col as f32 / 8.0 } else { 0.0 },
                walk: 0.0,
                crouch: person && col == 2,
                stun: false,
                alive: person,
                breed,
                lame: false,
                asleep: false,
                rung: None,
                ledge: false,
                gun,
                armed: person,
                seed: 7 * k + col,
                time: k as f32,
            };
            // Номер подобран так, чтобы наряды шли по порядку: 7 · 2 ≡ 1 по модулю 13. Последние в ряду в форме.
            let who = if person { Who::Person(90 + k as usize) } else { Who::Body(SHOW + k * 2 % 13 + 13 * k) };
            show(who, breed, p, false, person.then_some([Item::Axe, Item::Rifle, Item::Bat, Item::Shotgun, Item::Machete, Item::Pistol, Item::Crowbar, Item::Carbine][col as usize]), col as f32 * TAU / 8.0, None, &mut commands, &mut places);
        }
    }
    // Глаза живых: на них смотрят те, кто гонится.
    let faces: Vec<Vec3> = if let Some(c) = cast { vec![c.face] } else { now.people.iter().filter(|p| p.here && !p.down).map(|p| Vec3::from(p.p) + Vec3::Y * s.rise(p.p) + Vec3::Y * if p.prone { 0.3 } else if p.crouch { 1.0 } else { 1.6 }).collect() };
    for b in bodies.iter().filter(|b| near(b.p)) {
        let p = Pose {
            at: b.p.into(),
            yaw: b.yaw,
            pitch: 0.0,
            speed: if b.dead { 0.0 } else { b.speed },
            reach: b.hunting && !b.dead,
            prey: if b.hunting && !b.dead { faces.iter().copied().min_by(|p, q| p.distance_squared(b.p.into()).total_cmp(&q.distance_squared(b.p.into()))) } else { None },
            flat: b.dead,
            crawl: false,
            // Замах длится полсекунды.
            blow: if b.windup > 0.0 && !b.dead { (1.0 - b.windup / 0.5).clamp(0.0, 1.0) } else { 0.0 },
            walk: b.walk,
            crouch: false,
            stun: b.stun > 0.0,
            alive: false,
            breed: b.breed,
            lame: b.lame,
            asleep: b.asleep && !b.dead,
            rung: if b.dead { None } else { rung(s.world(), b.p.into()) },
            ledge: !b.dead && b.speed > 0.2 && b.p[1].fract() < 0.98 && over(s.world(), b.p.into(), b.yaw),
            gun: false,
            armed: false,
            seed: b.id,
            time: now.time,
        };
        show(Who::Body(b.id), b.breed, p, b.hit, None, b.walk, None, &mut commands, &mut places);
    }
    for (k, b) in persons.iter().enumerate().filter(|(k, p)| (cast.is_some() || *k != s.me()) && p.here) {
        let p = Pose {
            at: b.p.into(),
            yaw: b.yaw,
            pitch: b.pitch,
            speed: if !b.moving { 0.0 } else if b.running { 4.4 } else { 1.8 },
            reach: false,
            prey: None,
            flat: b.down || b.prone,
            crawl: b.prone && !b.down,
            blow: (b.swing * 2.0).clamp(0.0, 1.0),
            walk: 0.0,
            crouch: b.crouch,
            stun: false,
            alive: true,
            breed: Breed::Plain,
            lame: false,
            asleep: false,
            rung: rung(s.world(), b.p.into()),
            ledge: false,
            gun: b.weapon.is_some_and(|w| !melee(w)),
            armed: b.weapon.is_some(),
            seed: k as u32,
            time: now.time,
        };
        show(Who::Person(k), Breed::Plain, p, false, b.weapon, 0.0, None, &mut commands, &mut places);
    }
    for (l, mut spot) in &mut lamps {
        let on = now.people.get(l.0).is_some_and(|p| p.light && !p.down);
        spot.intensity = if on { 700_000.0 } else { 0.0 };
    }
}

fn clear(mut commands: Commands, mut crowd: ResMut<Crowd>) {
    for f in crowd.all.drain() {
        commands.entity(f.1.root).despawn();
        if let Some(e) = f.1.pool {
            commands.entity(e).despawn();
        }
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Crowd>()
        .init_resource::<Parade>()
        .add_systems(Startup, setup)
        .add_systems(Update, figures.after(crate::player::camera).after(crate::finale::Directed).run_if(in_state(Phase::Play)))
        .add_systems(OnExit(Phase::Play), clear);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// На границе подробность не мигает: чтобы стать проще, надо отойти дальше, чем нужно, чтобы стать подробнее.
    #[test]
    fn detail_does_not_flicker() {
        assert_eq!([5.0, 30.0, 100.0].map(|d| lod(d, 2)), [0, 1, 2]);
        assert_eq!([21.0, 46.0].map(|d| (lod(d, 0), lod(d, 2))), [(0, 1), (1, 2)]);
    }

    /// Кисть приходит в заданную точку, куда бы ни тянулись.
    #[test]
    fn feet_do_not_slide() {
        for run in [0.0f32, 0.5, 1.0] {
            let sole = |phase: f32| (THIGH + SHIN) * (sweep(phase) * pair(run, 1.0) / 3.45 + 0.05).sin();
            // Пройдено за четверть цикла вокруг середины опоры.
            let slip = (sole(PI * 0.75) - sole(PI * 1.25)) / (pair(run, 1.0) / 4.0) - 1.0;
            assert!(slip.abs() < 0.12, "бег {run}: нога уходит на {slip}");
        }
    }
    #[test]
    fn hand_reaches() {
        for to in [Vec3::new(0.1, -0.1, -0.35), Vec3::new(-0.2, 0.2, -0.3), Vec3::new(0.0, -0.5, 0.05)] {
            let (a, b) = arm_to(to, Vec3::new(0.6, -1.0, 0.1));
            let got = a * (Vec3::NEG_Y * ARM + b * (Vec3::NEG_Y * GRIP));
            assert!(got.distance(to) < 0.01, "{to} {got}");
        }
    }
}
