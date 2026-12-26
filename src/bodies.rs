//! Тела улья и другие игроки: скелет из одиннадцати частей и стоп, походка, погоня, удар, отдача от раны, падение.
//! Лепит части `figure`, здесь только движение.
use crate::{
    Phase,
    acting::{self, Busy, Show},
    blocks::full,
    figure::{self, ARM, BLIND, BODY, CALF, FRESH, HEAVY, HIP, HURT, LEG, LODS, NECK, PARTS, PEOPLE, POLICE, Part, ROT, SETS, SHARP, SOLDIER, SHOULDER, SPINE, THIGH},
    grasp::{self, Fist, Swing},
    look::{ModelSkin, tag},
    motion::Blend,
    palms::{self, Pose as Fingers, WRIST},
    session::{Session, melee},
    shapes::{Solid, Stuff},
    usage::{self, Thing},
};
use bevy::{
    camera::visibility::RenderLayers,
    light::NotShadowCaster,
    mesh::MeshTag,
    platform::collections::HashMap,
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, block_on},
};
use sim::{ALL_ITEMS, BREEDS, Breed, Item};
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use world::{NY, cell};

/// Дальше этого тел не рисуем: фигурка меньше нескольких точек и тонет в тумане.
const FAR: f32 = 170.0;
/// Докуда хватает каждой ступени частей, кроме последней. Счёт такой: на экране в 1600 строк ребро треугольника следующей ступени
/// на её ближнем краю — полторы-две точки. Мельче точки треугольники не видны, а стоят как видные.
const STEPS: [f32; LODS - 1] = [11.0, 18.0, 45.0];
/// Во сколько раз дальше считается тело на «Низком»: самые подробные части там до пяти метров, а не до одиннадцати.
/// Экраны у таких машин меньше, и треугольник в пару точек на них всё ещё гладкий.
const THRIFT: f32 = 2.2;
/// Раз в сколько кадров шевелим тело, которого никто не видит.
const REST: u32 = 5;
/// Какие части нужны на этом расстоянии. was — какие сейчас: обратно меняем с запасом, чтобы не мигали.
fn lod(far: f32, was: usize) -> usize {
    STEPS.iter().enumerate().filter(|(k, edge)| far >= **edge + if was <= *k { 3.0 } else { 0.0 }).count()
}
/// Слой теневых двойников: камера его не видит, а солнце, луна и фонарик видят.
const SHADE: usize = 1;
/// Слои источников с тенями: и всё обычное, и двойники.
pub fn lit() -> RenderLayers {
    RenderLayers::from_layers(&[0, SHADE])
}
/// С этого номера идут фигуры проверочного снимка.
const SHOW: u32 = 1 << 20;
/// От колена до подошвы.
const SHIN: f32 = HIP - THIGH;
/// Щиколотка над подошвой, носок и каблук от неё вперёд и назад.
const ANKLE: f32 = SHIN - CALF;
const TOE: f32 = 0.14;
const HEEL: f32 = 0.055;
/// Нога почти прямая: дальше щиколотка от таза не уходит.
const REACH: f32 = 0.795;

/// Кого изображает фигура.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Who {
    Body(u32),
    Person(usize),
}

/// До этой ступени стопы отдельные.
const FEET: usize = 2;

/// Собранная фигура: части и плавные величины.
struct Figure {
    root: Entity,
    parts: [Entity; BODY],
    /// Стопы есть только у ближних фигур.
    feet: Option<[Entity; 2]>,
    /// Кто отбрасывает тень за самую подробную ступень: та же фигура из частей попроще. Иначе каждая карта теней рисовала бы сотни тысяч
    /// граней, которых в тени не разглядеть.
    shade: Option<[Entity; PARTS]>,
    /// Место, где труп улёгся и больше не меняется: позу ему заново не считаем.
    still: Option<[f32; 3]>,
    held: Entity,
    /// Кисти людей: отдельно от предплечья, чтобы гнулись запястья. Рядом — какая сетка сейчас стоит.
    palms: Option<[(Entity, Handle<Mesh>); 2]>,
    /// Еда, бинт и прочее, что видно в руках кроме оружия.
    goods: Vec<(Thing, Entity)>,
    /// Лужа крови под убитым: появляется, когда тело легло, и растекается.
    pool: Option<Entity>,
    spill: f32,
    /// Мягкое тёмное пятно под ногами, когда теней нет: без него фигура висит над землёй.
    spot: Option<Entity>,
    /// Время, на которое поза отстала, пока тела никто не видел.
    owed: f32,
    rest: bool,
    weapon: Option<Item>,
    set: usize,
    /// Какие сейчас части: 0 — самые подробные.
    lod: usize,
    /// Стоит вплотную, части от `figure::rich`.
    close: bool,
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
    feet: [Foot; 2],
    /// Скорость, с которой фигура идёт по экрану, м/с.
    vel: Vec2,
    /// То же числом: на развороте оно до нуля не падает.
    pace: f32,
    /// Насколько путь идёт вверх или вниз: 1 — ступени.
    slope: f32,
    /// Насколько это бег, а не шаг, 0..1.
    run: f32,
    /// Высота таза, на какую ногу перенесён вес (1 — левая), разбег рук и толчок вперёд от резкой остановки.
    hip: f32,
    sway: f32,
    swing: f32,
    push: f32,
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
    /// Руки человека: насколько каждая занята делом, а не висит, где сейчас кисть и вещь, какой по счёту удар и сколько он длится.
    busy: [f32; 2],
    fists: [Option<Fist>; 2],
    wrists: [Blend; 2],
    tool: Option<Transform>,
    pass: Blend,
    count: usize,
    /// Оружие поднято к глазам, 0..1; отдача выстрела; сколько оставалось до следующего в прошлом кадре.
    raise: f32,
    kick: f32,
    left: f32,
    /// Кадров с появления: первые позы ставим сразу, иначе старые трупы падали бы заново.
    age: u32,
}
/// Стопа. Пока она на земле, её место в мире не меняется: тело проходит над ней.
#[derive(Clone, Copy, Default)]
struct Foot {
    /// Точка подошвы под щиколоткой, место в мире.
    at: Vec3,
    /// Откуда и с каким наклоном оторвалась.
    from: Vec3,
    tip: f32,
    /// Сколько переноса пройдено, 0..1. None — стоит.
    air: Option<f32>,
    /// Свой перенос в этом шаге уже был.
    done: bool,
    yaw: f32,
    /// Наклон стопы: меньше нуля — пятка поднята, больше — носок.
    pitch: f32,
}

impl Motion {
    fn new(at: Vec3, phase: f32) -> Self {
        Motion { was: at, phase, feet: [Foot::default(); 2], vel: Vec2::ZERO, pace: 0.0, slope: 0.0, run: 0.0, hip: HIP, sway: 0.0, swing: 0.0, push: 0.0, yaw: f32::NAN, turn: 0.0, side: 0.0, look: Vec2::ZERO, stride: 0.0, reach: 0.0, fall: 0.0, low: 0.0, follow: 0.0, jolt: 0.0, blow: 0.0, hang: 0.0, over: 0.0, rise: 0.0, walk: phase, pound: 0.0, busy: [0.0; 2], fists: [None; 2], wrists: default(), tool: None, pass: default(), count: 0, raise: 0.0, kick: 0.0, left: 0.0, age: 0 }
    }
}

#[derive(Resource)]
struct Wardrobe {
    /// Наряд, подробность, часть.
    sets: Vec<[[Handle<Mesh>; PARTS]; LODS]>,
    /// Оружие в руке, по номеру предмета.
    arms: Vec<Option<Handle<Mesh>>>,
    /// Вещи в руках: еда, бутылка, бинт.
    goods: HashMap<Thing, Handle<Mesh>>,
    pools: [Handle<Mesh>; 3],
    spot: (Handle<Mesh>, Handle<StandardMaterial>),
}

/// Кисти людей. Слеплены один раз, а в каждую нужную позу сгибаются, когда она впервые понадобилась.
#[derive(Resource)]
struct Palms {
    clay: [(Solid, Vec<([u16; 4], [f32; 4])>); 2],
    ready: Vec<(usize, usize, Fingers, Handle<Mesh>)>,
}
/// Больше разных поз кисти не нужно: дальше берётся ближайшая.
const POSES: usize = 120;
impl Palms {
    fn ask(&mut self, set: usize, k: usize, pose: &Fingers, meshes: &mut Assets<Mesh>) -> Handle<Mesh> {
        let far = |p: &Fingers| p.0.iter().zip(&pose.0).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
        let best = self.ready.iter().filter(|r| (r.0, r.1) == (set, k)).map(|r| (far(&r.2), &r.3)).min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((d, m)) = best && (d < 0.22 || self.ready.len() >= POSES) {
            return m.clone();
        }
        let mut s = palms::posed(k, &self.clay[k], pose);
        let skin = figure::skin(set);
        for i in s.ink.iter_mut().filter(|i| i.stuff == Stuff::Flesh) {
            i.color = std::array::from_fn(|c| i.color[c] * skin[c] / grasp::SKIN.color[c]);
        }
        let m = meshes.add(s.raw());
        self.ready.push((set, k, *pose, m.clone()));
        m
    }
}

#[derive(Resource, Default)]
struct Crowd {
    all: HashMap<Who, Figure>,
}

/// Ближе этого фигура лепится заново со складками, веками и волосами, только «Подробные» модели.
const CLOSE: f32 = 7.0;
/// Сколько таких разом, ближние первыми: у каждой около двухсот тысяч граней.
const FEW: usize = 6;
/// Наряды вплотную: лепятся в фоне, когда впервые понадобились, и остаются.
#[derive(Resource, Default)]
struct Close {
    ready: HashMap<usize, Vec<Handle<Mesh>>>,
    jobs: HashMap<usize, Vec<Task<Mesh>>>,
}
impl Close {
    fn ask(&mut self, set: usize, meshes: &mut Assets<Mesh>) -> Option<&Vec<Handle<Mesh>>> {
        if !self.ready.contains_key(&set) {
            if self.jobs.get(&set).is_some_and(|j| j.iter().all(Task::is_finished)) {
                let done = self.jobs.remove(&set).into_iter().flatten().map(|t| meshes.add(block_on(t))).collect();
                self.ready.insert(set, done);
            } else if self.jobs.is_empty() {
                let pool = AsyncComputeTaskPool::get();
                self.jobs.insert(set, figure::ALL.map(|p| pool.spawn(async move { figure::rich::part(set, p).mesh() })).into());
            }
        }
        self.ready.get(&set)
    }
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
    /// Идёт на глаза по настоящей земле, ступеням или склону, мгновения стоят там, где были.
    Climb,
}
impl Strobe {
    /// `fresh,chase,90,1.0,0.07`: кто, что делает, поворот в градусах, первое мгновение, промежуток.
    pub fn named(v: &str) -> Option<Self> {
        let [who, act, turn, from, gap] = v.split(',').collect::<Vec<_>>().try_into().ok()?;
        let breed = if who == "man" { None } else { Some(BREEDS.into_iter().find(|b| format!("{b:?}").to_lowercase() == who)?) };
        let act = [("walk", What::Walk), ("chase", What::Chase), ("start", What::Start), ("stop", What::Stop), ("turn", What::Turn), ("back", What::Back), ("side", What::Side), ("climb", What::Climb)].into_iter().find(|a| a.0 == act)?.1;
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
    /// Идёт прямо и застывает на этой доле двух шагов.
    fn stroll(pace: f32, step: f32, part: f32) -> Option<Self> {
        (pace > 0.0).then(|| Act { what: What::Walk, pace, until: 2.0 + part * pair(pace, step) / pace })
    }
    /// Поза на этой секунде. end — поза в последнее мгновение, там фигура и стоит.
    fn at(&self, t: f32, end: &Pose) -> Pose {
        let far = self.path(self.until).0;
        let (way, yaw) = self.path(t);
        let home = Quat::from_rotation_y(end.yaw);
        let blow = if self.what == What::Stop && (2.0..2.5).contains(&t) { (t - 2.0) * if end.alive { 4.0 } else { 2.0 } } else { end.blow };
        Pose { at: end.at + home * Vec3::new(way.x - far.x, 0.0, way.y - far.y), yaw: end.yaw + yaw, blow, time: end.time + t, ..*end }
    }
    /// Пройденное от начала и поворот. Партия идёт шагами по тридцатой секунды.
    fn path(&self, t: f32) -> (Vec2, f32) {
        let (mut at, mut was, mut yaw) = (Vec2::ZERO, Vec2::ZERO, 0.0f32);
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
            at += Vec2::new(-to.sin(), -to.cos()) * v / 30.0;
        }
        (was + (at - was) * ticks.fract(), yaw)
    }
}

/// Фонарик другого игрока.
#[derive(Component)]
struct Lamp(usize);

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>) {
    // Лепка всех нарядов занимает доли секунды, если разложить её по ядрам.
    // Телефону хватает одного наряда на особый вид: каждый — это лишние мегабайты.
    let phone = crate::canvas::phone();
    let clay = [0, 1].map(|k| {
        std::thread::spawn(move || {
            let (mut solid, skin) = palms::model(k, palms::Look { skin: grasp::SKIN, glove: true, bare: false }, if phone { 0.0078 } else { 0.0046 });
            // Кисть кончается у запястья: дальше рукав, и при сгибе из него ничего не должно торчать.
            for v in &mut solid.at {
                let over = (v.y - WRIST.y - 0.004).max(0.0);
                let k = 1.0 / (1.0 + over * 60.0);
                *v = Vec3::new(v.x * k, v.y - over * 0.92, v.z * k);
            }
            (solid, skin)
        })
    });
    let twin = |k: usize| crate::canvas::phone() && (HURT..PEOPLE).contains(&k) && (k - HURT) % 2 == 1;
    let done: Vec<_> = std::thread::scope(|s| {
        let jobs: Vec<_> = (0..SETS).filter(|&k| !twin(k)).map(|k| s.spawn(move || figure::body(k).map(|parts| parts.map(|p| p.mesh())))).collect();
        jobs.into_iter().map(|j| j.join().expect("лепка фигур")).collect()
    });
    let mut done = done.into_iter();
    let mut sets: Vec<[[Handle<Mesh>; PARTS]; LODS]> = vec![];
    for k in 0..SETS {
        let set = if twin(k) { sets[k - 1].clone() } else { done.next().expect("наряд слеплен").map(|parts| parts.map(|m| if m.count_vertices() > 0 { meshes.add(m) } else { default() })) };
        // Телефону вторая ступень не нужна: у него и первая грубее, а память дорога.
        sets.push(if phone { let [a, _, c, d] = set; [a.clone(), a, c, d] } else { set });
    }
    // Тот же вид материала, что у дыма: новых шейдеров телефону не нужно.
    let spot = StandardMaterial { base_color: Color::linear_rgba(0.0, 0.0, 0.0, 0.92), base_color_texture: Some(images.add(crate::effects::puff())), alpha_mode: AlphaMode::Blend, unlit: true, cull_mode: None, perceptual_roughness: 0.9, ..default() };
    commands.insert_resource(Wardrobe {
        sets,
        spot: (meshes.add(Rectangle::new(1.0, 1.0)), mats.add(spot)),
        pools: [0.0, 1.0, 2.0].map(|k| meshes.add(figure::pool(k).mesh())),
        goods: usage::models().into_iter().map(|(t, b)| (t, meshes.add(crate::shapes::model(&b)))).collect(),
        arms: ALL_ITEMS.iter().map(|i| crate::arms::weapon(*i).map(|b| meshes.add(crate::shapes::model(&b)))).collect(),
    });
    commands.insert_resource(Palms { clay: clay.map(|j| j.join().expect("лепка кисти")), ready: vec![] });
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
        Breed::Sharp => Gait { limp: Some(0.0), hunch: Some(-0.04), tilt: Some(0.0), roll: 0.5, step: 1.06, tall: 1.11, girth: 0.92, neck: 0.05, ..plain },
    }
}

fn spawn(commands: &mut Commands, w: &Wardrobe, skin: &ModelSkin, who: Who, breed: Breed, at: Vec3, phase: f32) -> Figure {
    let (set, person) = match who {
        Who::Body(i) => (attire(i, breed), None),
        Who::Person(k) => (PEOPLE + k % (SETS - PEOPLE), Some(k)),
    };
    let parts: [Entity; BODY] = std::array::from_fn(|k| commands.spawn((Mesh3d(w.sets[set][LODS - 1][k].clone()), MeshMaterial3d(skin.0.clone()), MeshTag::default(), Transform::default())).id());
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
    commands.entity(id(Chest)).add_child(held);
    let palms = person.map(|_| {
        [ForeL, ForeR].map(|p| {
            let e = commands.spawn((MeshMaterial3d(skin.0.clone()), MeshTag::default(), Transform::default(), Visibility::default())).id();
            commands.entity(id(p)).add_child(e);
            (e, Handle::default())
        })
    });
    let root = commands.spawn((Transform::default(), Visibility::default())).add_child(id(Pelvis)).id();
    Figure { root, parts, feet: None, shade: None, still: None, held, palms, goods: vec![], pool: None, spill: 0.0, spot: None, owed: 0.0, rest: false, weapon: None, set, lod: LODS - 1, close: false, foot: None, hit: false, flash: 0.0, sky: -1.0, sky_to: 1.0, mark: u32::MAX, m: Motion::new(at, phase) }
}

/// Что фигура делает сейчас.
struct Pose {
    at: Vec3,
    yaw: f32,
    /// Наклон взгляда вверх.
    pitch: f32,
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
    /// Чем заняты руки человека, в осях его глаз, и какая рука держит вещь без точного места.
    show: Show,
    armed: Option<Item>,
    seed: u32,
    time: f32,
}

/// Радиан перехвата рук на блок высоты: ступени через полблока.
const CLIMB_TURN: f32 = PI;
fn mix(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}

/// Метров за два шага: чем быстрее, тем они длиннее, поэтому ноги не семенят.
fn pair(speed: f32, step: f32) -> f32 {
    (0.72 + 0.47 * speed) * step
}
/// Какую долю двух шагов нога стоит на земле. Меньше половины — это бег: между шагами обе ноги в воздухе.
fn duty(speed: f32) -> f32 {
    if speed < 2.6 { 0.64 - 0.1 * (speed - 1.2).max(0.0) } else { (0.5 - 0.11 * (speed - 2.6)).max(0.32) }
}
/// Плавно от 0 до 1.
fn soft(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}
/// Угол по короткой стороне.
fn wrap(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}

/// Бедро и сгиб колена, чтобы щиколотка пришла в точку to от таза. Колено уходит в сторону pole.
fn leg_to(to: Vec3, pole: Vec3) -> (Quat, f32) {
    // Колено распрямляется мягко: у самой прямой ноги малейший сдвиг таза дёргал бы его.
    let (len, near) = (to.length().max(0.2), 0.77);
    let len = if len > near { near + 0.042 * (1.0 - ((near - len) / 0.042).exp()) } else { len };
    let dir = to.normalize_or(Vec3::NEG_Y);
    let a = ((THIGH * THIGH + len * len - CALF * CALF) / (2.0 * THIGH * len)).clamp(-1.0, 1.0).acos();
    let bend = ((len * len - THIGH * THIGH - CALF * CALF) / (2.0 * THIGH * CALF)).clamp(-1.0, 1.0).acos();
    let side = (pole - dir * pole.dot(dir)).normalize_or(Vec3::NEG_Z);
    let y = -(dir * a.cos() + side * a.sin());
    let x = dir.cross(side);
    (Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y))), bend)
}

/// Щиколотка от точки подошвы: на носке пятка поднимается, на пятке поднимается носок.
fn ankle(pitch: f32) -> Vec3 {
    let pivot = Vec3::Z * if pitch < 0.0 { -TOE } else { HEEL };
    pivot + Quat::from_rotation_x(pitch) * (Vec3::Y * ANKLE - pivot)
}

/// Повороты суставов и место таза над ногами.
struct Joints {
    turn: [Quat; PARTS],
    hip: Vec3,
    /// Кисти в осях предплечий.
    palms: [Quat; 2],
    /// Оси глаз и оружие в осях груди.
    eye: Transform,
    tool: Option<Transform>,
}

/// Своё случайное число тела по номеру свойства, 0..1.
fn trait_of(seed: u32, k: u32) -> f32 {
    let h = (seed.wrapping_mul(0x9E37_79B1) ^ k.wrapping_mul(0x85EB_CA77)).wrapping_mul(0x2C1B_3C6D);
    ((h ^ (h >> 15)) & 0xFFFF) as f32 / 65535.0
}

/// Плечо и предплечье, чтобы его точка на расстоянии low от локтя пришла в точку to от плеча. Локоть уходит в сторону pole.
fn arm_to(to: Vec3, pole: Vec3, low: f32) -> (Quat, Quat) {
    let len = to.length().clamp(0.12, ARM + low - 0.004);
    let dir = to.normalize_or(Vec3::NEG_Y);
    let a = ((ARM * ARM + len * len - low * low) / (2.0 * ARM * len)).clamp(-1.0, 1.0).acos();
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

/// tall — рост и толщина фигуры: стопы заданы в мире, а суставы считаются в её мерке.
fn joints(f: &Motion, p: &Pose, tall: Vec3) -> Joints {
    use Part::*;
    let r = |k: u32| trait_of(p.seed, k);
    let mut t = [Quat::IDENTITY; PARTS];
    let mut palm = [Quat::IDENTITY; 2];
    let rx = Quat::from_rotation_x;
    let up = 1.0 - f.fall;
    let run = f.run;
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
    let roll = if p.alive { 0.05 } else { (0.05 + 0.09 * r(33)) * own.roll } * f.sway * f.stride + f.turn * 0.035 * (0.3 + run);

    // На больную ногу припадает.
    let drop = limp * f.stride * 0.13 * if bad == 0 { f.sway.max(0.0) } else { f.sway.min(0.0) };
    // Таз идёт вперёд вместе с ногой, плечи — ему навстречу.
    let twist = f.swing * (0.11 + 0.10 * run);
    let lean = 0.05 * f.stride + 0.16 * run + hunch * 0.5 + 0.35 * f.low + 1.0 * f.over - 0.55 * f.jolt - if p.stun { 0.12 } else { 0.0 } + f.push;
    // Руки падают за четыре кадра, а не за один.
    let fell = soft((1.0 - f.follow) / 0.22);
    // Человек бьёт по часам своего оружия, тело улья — по своему замаху.
    let (strike, wind) = if p.alive { (soft((p.blow * 2.2 - 1.2).clamp(0.0, 1.0)) * soft((2.0 - p.blow).clamp(0.0, 1.0)), soft((p.blow * 2.0).min(1.0)) * (1.0 - soft((p.blow * 2.2 - 1.2).clamp(0.0, 1.0)))) } else { (f.follow * fell, if f.follow > 0.0 { 1.0 - fell } else { p.blow }) };
    t[Pelvis as usize] = Quat::from_euler(EulerRot::YXZ, (twist + 0.6 * f.side) * up, (-lean * 0.45) * up, (drop + roll + sway * 0.02 * calm) * up);
    let breath = (p.time * 1.7 + r(7) * TAU).sin() * 0.018;
    let side = if r(8) < 0.5 { -1.0 } else { 1.0 };
    // Слепое поворачивает к звуку ухо, зоркое водит головой из стороны в сторону с остановками.
    let scan = match p.breed {
        Breed::Blind => 0.55 * (p.time * 0.8 + r(6) * TAU).sin().signum() * (p.time * 0.8 + r(6) * TAU).sin().abs().powf(0.4),
        Breed::Sharp => 1.05 * ((p.time * 0.9 + r(6) * TAU).sin() * 1.8).clamp(-1.0, 1.0),
        _ => 0.0,
    } * (1.0 - f.reach) * if p.alive || p.stun || p.asleep { 0.0 } else { 1.0 };
    t[Chest as usize] = Quat::from_euler(EulerRot::YXZ, (-2.0 * twist - 0.6 * f.side + side * (0.35 * wind - 0.55 * strike) + 0.6 * f.jolt * side) * up, (-lean * 0.75 - hunch * 0.35 + 0.22 * wind - 0.42 * strike + breath) * up, (-drop * 1.5 - roll * 0.6 + sway * 0.03 * calm + tilt * 0.12) * up) * Quat::from_rotation_y(f.look.x * 0.25 * up);
    let nod = if p.alive { p.pitch * 0.8 + lean * 0.9 } else { lean * 1.1 + hunch * 0.35 + 0.9 * (0.86 - f.hip) * f.stride * (1.0 - run) + 0.55 * f.jolt * (1.0 - 0.6 * f.jolt) };
    // Изредка голова дёргается.
    let tic = if p.alive || p.reach || p.asleep { 0.0 } else { ((p.time * 0.37 + r(9) * 9.0).fract() * 14.0 - 13.0).max(0.0) * 0.35 * (p.time * 31.0).sin() };
    t[Head as usize] = Quat::from_euler(EulerRot::YXZ, (sway * 0.12 * calm * if p.alive { 0.4 } else { 1.0 } + tic + scan + f.look.x * 0.75) * up, (nod + gape + f.look.y) * up, tilt * (1.0 - 0.7 * f.reach) * up);

    // Глаза человека в осях груди: корпус качается, а взгляд и ствол смотрят, куда надо. Отдача толкает всё назад.
    let look = (t[Pelvis as usize] * t[Chest as usize]).inverse() * rx(p.pitch + 0.10 * f.kick);
    let eye = Transform::from_translation(Vec3::new(0.0, NECK + 0.150, -0.045) + look * Vec3::new(0.012 * f.swing, 0.0, 0.035 * f.kick + 0.010 * f.swing.abs())).with_rotation(look);

    for k in 0..2 {
        let s = if k == 0 { -1.0f32 } else { 1.0 };
        // Руки: болтаются в такт противоположной ноге, у погони вытянуты вперёд вразнобой.
        let swing = -s * f.swing;
        let lame = if p.alive { 0.0 } else { r(10 + k as u32) };
        // У свежего руки ходят в такт, как у живого.
        let quick = p.alive || p.breed == Breed::Fresh;
        let lame = if quick { 0.0 } else { lame };
        let hang = Quat::from_euler(EulerRot::ZXY, s * (0.10 + 0.08 * lame + 0.10 * run + 0.30 * own.wide), swing * (0.32 + if quick { 0.62 } else { 0.45 } * run) * (1.0 - 0.6 * lame) + hunch * 0.5 + if p.alive { 0.06 } else { 0.12 } - if quick { 0.24 * run } else { 0.0 }, 0.0);
        let elbow = 0.22 + 0.5 * lame * hunch * 2.0 + run * if quick { 1.30 + 0.25 * swing } else { 0.3 } + 0.12 * swing.max(0.0);
        let first = if (side > 0.0) == (k == 1) { 1.0 } else { 0.0 };
        let paw = (p.time * (2.3 + r(12)) + k as f32 * 2.1 + r(13) * TAU).sin();
        let high = 1.28 - 0.38 * lame + 0.13 * paw + lean * 0.8;
        // Удар: замах вверх и назад, затем обе руки падают, одна раньше другой.
        let hit = wind * (0.75 + 0.45 * first) - strike * (0.75 + 0.35 * first);
        let claw = Quat::from_euler(EulerRot::ZXY, s * (0.06 + 0.16 * lame), high + hit, -s * 0.12);
        let grab = 0.42 + 0.35 * lame + 0.12 * paw + 0.75 * wind - 0.25 * strike;
        let (mut a, mut b) = (hang.slerp(claw, f.reach), elbow + (grab - elbow) * f.reach);
        if p.alive && f.busy[k] < 0.5 {
            // Удар человека: оружие уходит за плечо, к касанию рука распрямляется вперёд, потом опускается к другому боку.
            let part = if k == 1 { 1.0 } else { 0.35 };
            b += if p.armed.is_some() && k == 1 { 0.45 } else { 0.0 };
            if p.blow > 0.0 {
                let up = soft((p.blow / 0.55).min(1.0));
                let hit = soft(((p.blow - 0.55) / 0.45).clamp(0.0, 1.0));
                let end = soft((p.blow - 1.0).clamp(0.0, 1.0));
                let on = part * up * (1.0 - end);
                a = a.slerp(Quat::from_euler(EulerRot::ZXY, s * (0.55 - 0.65 * hit), mix(2.75, 1.25, hit) - 0.7 * (end * 3.0).min(1.0), 0.0), on);
                b += (mix(1.55, 0.12, hit) - b) * on;
            }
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
        // Рука занята делом: кисть там, где её держит своя рука от первого лица, плечо и локоть подстраиваются.
        let on = f.busy[k] * (1.0 - f.fall) * (1.0 - f.hang.max(f.over));
        if let Some(h) = f.fists[k].filter(|_| on > 0.001) {
            let turn = eye.rotation * h.turn;
            let wrist = eye.transform_point(h.at) + turn * (WRIST - grasp::palm(k));
            let (u, l) = arm_to(wrist - Vec3::new(s * SHOULDER[0], SHOULDER[1], 0.0), Vec3::new(s * 0.75, -1.0, 0.25), -WRIST.y);
            let mut q = (u * l).inverse() * turn;
            // Дальше этого запястье не гнётся.
            let bend = (q * Vec3::Y).angle_between(Vec3::Y);
            if bend > 1.1 {
                q = Quat::IDENTITY.slerp(Quat::from_rotation_arc(q * Vec3::Y, Vec3::Y), (bend - 1.1) / bend) * q;
            }
            let (a, b) = (ArmL as usize + k, ForeL as usize + k);
            (t[a], t[b], palm[k]) = (t[a].slerp(u, on), t[b].slerp(l, on), palm[k].slerp(q, on));
        }
    }
    // Оружие: там, где его показывает поза, а в опущенной руке — в кулаке.
    let tool = p.armed.map(|i| {
        let k = if grasp::bow(i) { 0 } else { 1 };
        let s = if k == 0 { -1.0 } else { 1.0 };
        let hand = Transform::from_xyz(s * SHOULDER[0], SHOULDER[1], 0.0).with_rotation(t[ArmL as usize + k]) * Transform::from_xyz(0.0, -ARM, 0.0).with_rotation(t[ForeL as usize + k]) * Transform::from_translation(WRIST).with_rotation(palm[k]) * Transform::from_translation(grasp::palm(k) - WRIST);
        let grip = grasp::grips(i)[k].map_or(Transform::IDENTITY, |g| Transform::from_translation(g.at).with_rotation(g.turn));
        let back = grip.rotation.inverse();
        let held = hand * Transform::from_translation(back * -grip.translation).with_rotation(back);
        let on = f.busy[k] * (1.0 - f.fall) * (1.0 - f.hang.max(f.over));
        f.tool.map_or(held, |to| {
            let to = eye * to;
            Transform::from_translation(held.translation.lerp(to.translation, on)).with_rotation(held.rotation.slerp(to.rotation, on))
        })
    });

    // Ноги: стопа стоит там, где её поставили, бедро и колено сгибаются под неё.
    let body = t[Pelvis as usize];
    let local = |k: usize| {
        let foot = &f.feet[k];
        let turn = Quat::from_rotation_y(foot.yaw - f.yaw);
        let to = Quat::from_rotation_y(-f.yaw) * (foot.at - p.at) / tall + turn * ankle(foot.pitch);
        (to, turn)
    };
    let joint = |k: usize| body * Vec3::X * if k == 0 { -LEG } else { LEG };
    // Удар бросает мёртвого вперёд, рана — назад, вес переходит на опорную ногу.
    let shift = Vec3::new(-f.sway * f.stride * (0.02 + 0.012 * own.roll), 0.0, if p.alive { 0.0 } else { -0.16 * strike + 0.17 * f.jolt });
    let mut hip = f.hip;
    let least = hip - 0.14;
    for k in 0..2 {
        let (to, o) = (local(k).0, joint(k) + shift);
        let far = (to.xz() - o.xz()).length_squared();
        // Нога в воздухе таз не держит, но перед касанием и сразу после отрыва он опускается под неё без рывка.
        let slack = f.feet[k].air.map_or(0.0, |s| 1.2 * s.min(1.0 - s));
        hip = hip.min(to.y - o.y + (REACH * REACH - far).max(0.05).sqrt() + slack);
    }
    let sink = f.fall * (1.0 - f.fall) * 0.88;
    let mut seat = shift * (1.0 - f.fall) + Vec3::Y * (mix(hip.max(least), HIP, f.fall) - sink);
    // На лестнице колени по очереди идут вверх, на подоконник закидывают одну ногу.
    let climb = [0, 1].map(|k| {
        let high = (f.rise * CLIMB_TURN + if k == 0 { 0.0 } else { PI }).sin() * 0.5 + 0.5;
        (mix(0.45 + 0.95 * high, if k == bad { -0.35 } else { 1.75 }, f.over), mix(0.75 + 0.85 * high, if k == bad { 0.5 } else { 1.9 }, f.over))
    });
    let off = f.hang.max(f.over);
    if off > 0.0 {
        let sole = climb.map(|(thigh, bend)| THIGH * thigh.cos() + SHIN * (thigh - bend).cos());
        seat.y = mix(seat.y, sole[0].max(sole[1]), off * up);
    }
    for k in 0..2 {
        let s = if k == 0 { -1.0f32 } else { 1.0 };
        let (to, turn) = local(k);
        let (mut thigh, mut bend) = leg_to(to - seat - joint(k), turn * Vec3::new(0.0, -0.3, -1.0));
        let mut foot = turn * rx(f.feet[k].pitch);
        if f.feet[k].air.is_some() {
            // В воздухе носок висит не дальше, чем пускает щиколотка.
            let down = (thigh * rx(-bend)).inverse() * turn * Vec3::Z;
            let shin = down.y.atan2(down.z);
            foot = turn * rx(f.feet[k].pitch.clamp(shin - 0.9, shin + 0.6));
        }
        if off > 0.0 {
            let (a, b) = climb[k];
            thigh = thigh.slerp(Quat::from_euler(EulerRot::ZXY, s * (0.03 + 0.22 * f.hang), a, 0.0), off);
            bend = mix(bend, b, off);
            foot = foot.slerp(thigh * rx(-bend) * rx(-0.15), off);
        }
        t[ThighL as usize + k] = (body.inverse() * thigh).slerp(Quat::IDENTITY, f.fall);
        t[ShinL as usize + k] = rx(-bend * up);
        t[FootL as usize + k] = ((thigh * rx(-bend)).inverse() * foot).slerp(Quat::IDENTITY, f.fall);
    }

    if f.fall > 0.0 {
        // Лежащий: руки и ноги раскинуты по земле, каждый по-своему.
        let mut lay = |p: Part, q: Quat| t[p as usize] = t[p as usize].slerp(q, f.fall);
        let rz = Quat::from_rotation_z;
        let back = r(14) < 0.5;
        // Носки в стороны, у лежащего ничком вытянуты.
        for (k, s) in [-1.0f32, 1.0].into_iter().enumerate() {
            lay([FootL, FootR][k], Quat::from_euler(EulerRot::YXZ, -s * 0.5, if back && !p.crawl { -0.35 } else { -1.15 }, 0.0));
        }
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
    Joints { turn: t, hip: seat, palms: palm, eye, tool }
}

/// Куда поставить фигуру и её части.
struct Placed {
    root: Transform,
    parts: [Transform; PARTS],
    palms: [Transform; 2],
    eye: Transform,
    tool: Option<Transform>,
}

/// Ноги: стоящая стопа держится за землю, другая переносится вперёд, туда, где через мгновение окажется таз.
/// way — пройдено за кадр, ground — высота земли в точке, tall — рост.
fn tread(f: &mut Motion, p: &Pose, way: f32, dt: f32, tall: f32, ground: &dyn Fn(Vec3) -> f32) {
    let own = if p.alive { gait(Breed::Plain) } else { gait(p.breed) };
    let r = |k: u32| trait_of(p.seed, k);
    let limp = if p.alive { 0.0 } else { own.limp.unwrap_or((r(1) - 0.35).max(0.0) * 1.1).max(if p.lame { 0.85 } else { 0.0 }) };
    let bad = if r(4) < 0.5 && p.breed != Breed::Hurt { 0 } else { 1 };
    let (speed, run) = (f.pace, f.run);
    let dir = f.vel / speed.max(0.3);
    let low = 1.0 - 0.25 * f.low;
    let (cycle, duty) = (pair(speed, own.step) * tall * low * (1.0 - 0.42 * f.slope.max(0.0) - 0.55 * (-f.slope).max(0.0)), duty(speed));
    let stand = cycle * duty * soft(speed / 0.5);
    let turn = Quat::from_rotation_y(f.yaw);
    // Опора под тазом в покое: у каждого своя стойка, у присевшего одна нога впереди.
    let rest = |k: usize| {
        let s = if k == 0 { -1.0f32 } else { 1.0 };
        let weak = if k == bad { limp } else { 0.0 };
        let wide = LEG + 0.09 * own.wide + if p.alive { 0.0 } else { 0.015 } + 0.05 * weak - 0.035 * run;
        let ahead = mix(if p.alive { 0.03 * s } else { (r(36) - 0.5) * 0.16 * s } * (1.0 - soft(speed)), if k == 0 { 0.24 } else { -0.16 }, f.low * (1.0 - 0.5 * soft(speed)));
        p.at + turn * Vec3::new(s * wide, 0.0, -ahead) * tall
    };
    let face = |k: usize| {
        let s = if k == 0 { -1.0f32 } else { 1.0 };
        f.yaw + 0.6 * f.side - s * (0.08 + if p.alive { 0.0 } else { 0.16 * r(37 + k as u32) } * (1.0 - run) + if k == bad { 0.25 * limp } else { 0.0 })
    };
    let goal = [rest(0), rest(1)];
    let faces = [face(0), face(1)];
    // Место, откуда идти дальше нельзя: появилась, перескочила, слезла с лестницы.
    let lost = f.age <= 1 || f.hang > 0.5 || f.over > 0.5 || (0..2).any(|k| f.feet[k].at.distance_squared(goal[k]) > 1.9);
    if lost {
        for k in 0..2 {
            f.feet[k] = Foot { at: goal[k], yaw: faces[k], ..default() };
        }
    }
    // Фаза идёт от пройденного пути. На месте она идёт, только пока есть что переставить.
    let mut on = way / cycle;
    let wrong = |f: &Foot, k: usize| f.at.xz().distance(goal[k].xz()) > 0.09 * tall || wrap(f.yaw - faces[k]).abs() > 0.45;
    let still = speed < 0.35;
    let need = [wrong(&f.feet[0], 0), wrong(&f.feet[1], 1)];
    let flying = f.feet.iter().any(|f| f.air.is_some());
    if still {
        on = if flying { on.max(dt * if p.alive { 1.6 } else { 1.15 }) } else if need[0] || need[1] { on.max(dt * 5.0) } else { 0.0 };
    }
    let mut phase = (f.phase / TAU + on).rem_euclid(1.0);
    let part = |phase: f32, k: usize| (phase + 0.5 * k as f32).rem_euclid(1.0);
    if !flying {
        // Стоя готов шагнуть сразу. На ходу отставшая нога не ждёт своей очереди.
        // Свернул — нога, оставшаяся в стороне, тоже отстала.
        let back = |k: usize| {
            let gap = (goal[k] - f.feet[k].at).xz();
            gap.dot(dir).max(gap.length() - 0.12 * tall)
        };
        let late = if back(0) > back(1) { 0 } else { 1 };
        if still && !need[0] && !need[1] {
            phase = duty - 0.03;
        } else if back(late) > (0.62 * tall).min(0.75 * stand + 0.1) && part(phase, late) < duty {
            phase = (duty + 0.5 * late as f32).rem_euclid(1.0);
        }
    }
    f.phase = phase * TAU;
    for k in 0..2 {
        let u = part(phase, k);
        let weak = if k == bad { limp } else { 0.0 };
        let g = goal[k];
        let other = f.feet[1 - k].air.is_some();
        let foot = &mut f.feet[k];
        if u < duty {
            foot.done = false;
        } else if foot.air.is_none() && !foot.done {
            foot.done = true;
            // На месте переступает по одной ноге и только той, что стоит не так.
            if !still || need[k] && !other {
                (foot.air, foot.from, foot.tip) = (Some(0.0), foot.at, foot.pitch);
            }
        }
        // Вверх нога ставится далеко впереди, вниз — прямо под собой.
        let ahead = 0.44 - 0.10 * run + 0.34 * f.slope;
        if let Some(s) = foot.air {
            let left = if u > duty { 1.0 - u + on } else { (1.0 - duty) * (1.0 - s) };
            let s = (s + (1.0 - s) * on / left.max(on).max(1e-5)).min(1.0);
            // Больная нога не забегает вперёд, её подтаскивают.
            let short = (0.4 * weak * stand * (1.0 - f.slope.max(0.0))).min((0.6 * tall - (1.0 - ahead) * stand).max(0.0));
            let lead = dir * (ahead * stand - short + (1.0 - s) * (1.0 - duty) * cycle * soft(speed / 0.5));
            let mut to = g + Vec3::new(lead.x, 0.0, lead.y);
            // На склоне земля впереди выше или ниже той, что под телом.
            to.y = p.at.y + f.slope * (to - p.at).xz().dot(dir);
            to.y = ground(to);
            let high = if p.alive || p.breed == Breed::Fresh { 0.075 } else { 0.05 } * (1.0 - 0.8 * weak) + 0.24 * run;
            let e = soft(s);
            foot.at = foot.from.lerp(to, e) + Vec3::Y * high * tall * (PI * s.powf(0.8)).sin();
            // На ступень нога поднимается раньше, чем идёт вперёд, со ступени опускается позже.
            foot.at.y += (0.45 * (to.y - foot.from.y)).max(0.12 * (foot.from.y - to.y)) * (PI * s).sin();
            foot.yaw += wrap(faces[k] - foot.yaw) * (dt * 14.0).min(1.0);
            let land = (0.20 - 0.10 * run) * (1.0 - weak) * soft(speed);
            foot.pitch = mix(foot.tip, land, soft(s * 1.15)) - (0.55 * run + 0.25 * weak) * (PI * (s / 0.7).min(1.0)).sin();
            foot.air = (s < 1.0).then_some(s);
            if s >= 1.0 {
                foot.at = to;
            }
        }
        if foot.air.is_none() {
            // Тело ушло дальше, чем пускает нога: стопа волочится.
            let gap = (foot.at - g).xz();
            // Назад дальше, чем вперёд и вбок: позади пятка поднята.
            let far = tall * if gap.normalize_or_zero().dot(Vec2::new(-f.yaw.sin(), -f.yaw.cos())) < -0.7 { 0.68 } else { 0.52 };
            if gap.length() > far {
                let to = g.xz() + gap.normalize() * far;
                (foot.at.x, foot.at.z) = (to.x, to.y);
            }
            // Тело вертится над стоящей стопой, пока пускает бедро.
            foot.yaw = faces[k] + wrap(foot.yaw - faces[k]).clamp(-0.9, 0.9);
            // Чем дальше нога позади, тем выше пятка.
            let nose = Quat::from_rotation_y(foot.yaw) * Vec3::NEG_Z;
            let back = -(foot.at - p.at).dot(nose) / tall;
            let to = -(0.75 + 0.2 * run) * soft((back - 0.12) / 0.45);
            foot.pitch += (to - foot.pitch) * (1.0 - (-40.0 * dt).exp());
        }
    }
}

fn pose(f: &mut Motion, p: &mut Pose, dt: f32, ground: &dyn Fn(Vec3) -> f32) -> Placed {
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
    let gone = Vec2::new(p.at.x - f.was.x, p.at.z - f.was.z);
    let way = gone.length();
    let rose = p.at.y - f.was.y;
    f.was = p.at;
    if way >= 1.5 {
        f.feet.iter_mut().for_each(|k| k.at = p.at);
    } else if dt > 0.0 {
        let was = f.vel;
        f.vel += (gone / dt - f.vel) * if f.age <= 2 { 1.0 } else { 1.0 - (-14.0 * dt).exp() };
        f.pace += (way / dt - f.pace) * if f.age <= 2 { 1.0 } else { 1.0 - (-14.0 * dt).exp() };
        ease(&mut f.slope, if way > 0.3 * dt { (rose / way).clamp(-1.0, 1.0) } else { 0.0 }, 6.0);
        // Резко встал — плечи ещё летят вперёд.
        let nose = Vec2::new(-f.yaw.sin(), -f.yaw.cos());
        let slow = if fresh { 0.0 } else { (was - f.vel).dot(nose) / dt };
        ease(&mut f.push, (slow * 0.012).clamp(-0.08, 0.30), 9.0);
    }
    let speed = f.pace;
    ease(&mut f.run, ((speed - 2.2) / 2.0).clamp(0.0, 1.0), 9.0);
    let course = (-f.vel.x).atan2(-f.vel.y);
    // Ломает дверь: бьёт в неё руками, пока не поддастся.
    f.pound = if p.walk > f.walk + 1e-4 && way < 0.002 { 0.3 } else { f.pound - dt };
    f.walk = p.walk;
    if f.pound > 0.0 && !p.flat {
        (p.reach, p.blow) = (true, ((p.walk / 5.0).fract() * 1.35).min(1.0));
    }
    if f.yaw.is_nan() {
        f.yaw = p.yaw;
    }
    // Мёртвый бежит грудью туда, куда несут ноги, а смотрит на жертву. Рядом с ней поворачивается к ней весь.
    let mut face = p.yaw;
    let near = p.prey.map_or(9.0, |e| (e - p.at).xz().length());
    if !p.alive && !p.flat && p.rung.is_none() {
        let off = wrap(course - p.yaw);
        if off.abs() < 2.0 {
            face += off * 0.9 * soft((speed - 0.6) / 1.4) * ((near - 1.0) / 1.5).clamp(0.0, 1.0);
        }
    }
    // Тело доворачивается, а не прыгает на новый угол.
    let off = wrap(face - f.yaw);
    let most = if p.alive { 60.0 } else { 7.5 } * dt;
    let step = if fresh { off } else { (off * (1.0 - (-dt * if p.alive { 24.0 } else { 10.0 }).exp())).clamp(-most, most) };
    f.yaw += step;
    let rate = if fresh || dt <= 0.0 { 0.0 } else { (step / dt).clamp(-4.0, 4.0) };
    ease(&mut f.turn, rate, 8.0);
    // Куда идут ноги относительно плеч. Пятится — таз разворачивается в другую сторону.
    let mut side = if speed > 0.25 && !p.flat { wrap(course - f.yaw) } else { 0.0 };
    if side.abs() > 1.85 {
        side -= PI * side.signum();
    }
    ease(&mut f.side, side.clamp(-1.3, 1.3), 9.0);
    // Голова следит за жертвой.
    let look = p.prey.map_or(Vec2::ZERO, |e| {
        let d = Quat::from_rotation_y(-f.yaw) * (e - p.at - Vec3::Y * 1.6);
        Vec2::new((-d.x).atan2(-d.z).clamp(-1.2, 1.2), d.y.atan2(d.xz().length()).clamp(-0.6, 0.7))
    });
    ease(&mut f.look.x, look.x, 7.0);
    ease(&mut f.look.y, look.y, 7.0);
    ease(&mut f.stride, (speed / 0.9).clamp(0.0, 1.0), 8.0);
    // Свежий на бегу работает руками и вытягивает их, только когда до человека два шага.
    let grab = p.reach && (p.breed != Breed::Fresh || near < 2.6 || p.blow > 0.0 || f.pound > 0.0);
    ease(&mut f.reach, f32::from(u8::from(grab)), if p.breed == Breed::Fresh { 9.0 } else { 4.0 });
    ease(&mut f.low, f32::from(u8::from(p.crouch)), 10.0);
    // Падают с разгоном: сначала подкашиваются ноги.
    let to = f32::from(u8::from(p.flat));
    if to > f.fall && !p.crawl { f.fall = if fresh { 1.0 } else { (f.fall + dt * (0.7 + 5.0 * f.fall)).min(1.0) } } else { ease(&mut f.fall, to, 7.0) }
    if !p.alive && p.blow < f.blow - 0.2 {
        f.follow = 1.0;
    }
    f.blow = p.blow;
    f.follow = (f.follow - dt * 3.2).max(0.0);
    f.jolt *= (-6.0 * dt).exp();

    // Рост у всех разный.
    let tall = own.tall * if p.alive { 1.0 } else if p.breed == Breed::Plain { 0.93 + 0.14 * trait_of(p.seed, 35) } else { 0.97 + 0.06 * trait_of(p.seed, 35) };
    let size = Vec3::new(tall * own.girth, tall, tall * own.girth);
    if p.crawl {
        f.phase = (f.phase + way.min(1.5) * TAU / 0.84) % TAU;
        f.feet.iter_mut().for_each(|k| k.at = p.at);
    } else if p.flat {
        // Падает там, где стоял: ноги больше не шагают.
        f.feet.iter_mut().for_each(|k| k.air = None);
    } else if dt > 0.0 {
        tread(f, p, way.min(1.5), dt, tall, ground);
    }
    let stands = f.feet.map(|k| f32::from(u8::from(k.air.is_none())));
    ease(&mut f.sway, stands[0] - stands[1], 9.0);
    let ahead = f.feet.map(|k| -(Quat::from_rotation_y(-f.yaw) * (k.at - p.at)).z);
    ease(&mut f.swing, ((ahead[1] - ahead[0]) / (0.9 * tall)).clamp(-1.0, 1.0) * (1.0 - f.low), 16.0);
    // Стоит почти прямо, на бегу ниже, в прыжке между шагами чуть выше.
    let hip = mix(if p.alive { 0.893 } else { 0.88 } - 0.015 * f.stride - 0.055 * f.run + if stands == [0.0; 2] { 0.05 * f.run } else { 0.0 }, 0.56, f.low);
    ease(&mut f.hip, hip, 16.0);

    // Кисти и вещь ведёт дело; сменилось — переходят плавно.
    let free = !p.flat && p.rung.is_none();
    for k in 0..2 {
        let to = p.show.hands[k].filter(|_| free);
        ease(&mut f.busy[k], f32::from(u8::from(to.is_some())), if to.is_some() { 14.0 } else { 9.0 });
        if let Some(h) = to {
            if f.busy[k] < 0.05 || f.fists[k].is_none() {
                f.wrists[k].forget();
            }
            let t = f.wrists[k].ease(p.show.id, Transform::from_translation(h.at).with_rotation(h.turn), 0.20, dt);
            f.fists[k] = Some(Fist { at: t.translation, turn: t.rotation, pose: h.pose });
        }
    }
    f.tool = p.show.tool.map(|t| f.pass.ease(p.show.id, t, 0.20, dt));
    f.kick *= (-11.0 * dt).exp();

    let j = joints(f, p, size);
    // Нечётные падают ничком. Тело ложится серединой на прежнее место.
    let face_down = p.crawl || trait_of(p.seed, 14) >= 0.5;
    let back = if face_down { -1.0 } else { 1.0 };
    // Падая, тело ещё и доворачивается.
    let turn = Quat::from_rotation_y(f.yaw + if p.alive { 0.0 } else { (trait_of(p.seed, 34) - 0.5) * 1.1 * f.fall });
    let shift = turn * Vec3::new(0.0, 0.125 * f.fall, back * -0.85 * f.fall);
    let root = Transform::from_translation(p.at + shift).with_rotation(turn * Quat::from_rotation_x(back * FRAC_PI_2 * f.fall)).with_scale(size);
    let place = |k: usize| -> Vec3 {
        use figure::ALL;
        match ALL[k] {
            Part::Pelvis => j.hip,
            Part::Chest => Vec3::Y * SPINE,
            Part::Head => Vec3::new(0.0, NECK + own.neck, -0.008),
            Part::ArmL | Part::ArmR => Vec3::new(if ALL[k] == Part::ArmL { -SHOULDER[0] } else { SHOULDER[0] }, SHOULDER[1], 0.0),
            Part::ForeL | Part::ForeR => Vec3::Y * -ARM,
            Part::ThighL | Part::ThighR => Vec3::X * if ALL[k] == Part::ThighL { -LEG } else { LEG },
            Part::ShinL | Part::ShinR => Vec3::Y * -THIGH,
            Part::FootL | Part::FootR => Vec3::Y * -CALF,
        }
    };
    Placed { root, parts: std::array::from_fn(|k| Transform::from_translation(place(k)).with_rotation(j.turn[k])), palms: j.palms.map(|q| Transform::from_translation(WRIST - q * WRIST).with_rotation(q)), eye: j.eye, tool: j.tool }
}

/// Стена за лестницей, на которой держится стоящий в p: куда к ней повернуться. None — стоит на полу.
/// Лестница висит спиной к ближайшему целому блоку, как в `blocks`.
pub fn rung(w: &world::World, p: Vec3) -> Option<f32> {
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

/// Удар товарища: 0..1 замах, доля от начала до касания, 1..2 — после него. У стреляющего рука не машет.
/// Считается по перезарядке, она приходит по сети, а длину замаха знают правила.
fn swing_of(s: &Session, i: Option<Item>, left: f32) -> f32 {
    if left <= 0.0 || i.is_some_and(|i| !melee(i)) {
        return 0.0;
    }
    let w = s.arm(i);
    let t = (w.cooldown - left).max(0.0);
    if t < w.lead { (t / w.lead).max(0.02) } else { 1.0 + ((t - w.lead) / (w.cooldown - w.lead)).min(1.0) }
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

fn figures(mut commands: Commands, s: Res<Session>, (w, skin, news): (Res<Wardrobe>, Res<ModelSkin>, Res<crate::effects::News>), time: Res<Time>, mut crowd: ResMut<Crowd>, mut places: Query<&mut Transform>, mut lamps: Query<(&Lamp, &mut SpotLight)>, (parade, film, quality): (Res<Parade>, Res<crate::finale::Film>, Res<crate::quality::Quality>), views: Query<&ViewVisibility>, (mut tick, mut close, mut meshes, mut palms): (Local<u32>, ResMut<Close>, ResMut<Assets<Mesh>>, ResMut<Palms>), sight: Single<(&GlobalTransform, &Projection), With<crate::player::Eye>>) {
    let dt = time.delta_secs();
    let now = s.now();
    // В финальной сцене рисуем её людей и толпу, а расстояния считаем от камеры.
    let cast = film.cast.as_ref();
    let (persons, bodies) = cast.map_or((&now.people, &now.bodies), |c| (&c.people, &c.bodies));
    let eye = if cast.is_some() { sight.0.translation() } else { Vec3::from(now.people[s.me()].p) };
    let near = |p: [f32; 3]| Vec3::from(p).distance_squared(eye) < FAR * FAR;
    // В прицеле тело крупнее, как если бы стояло ближе. Мерка — угол обзора в 70 градусов.
    let zoom = if let Projection::Perspective(l) = sight.1 { (l.fov * 0.5).tan() / 0.7 } else { 1.0 };
    // В толпе фигуры тяжелее всего города.
    let thrift = if quality.rich() { 1.0 } else { THRIFT };
    // До какой ступени тень отбрасывает двойник и из каких он частей.
    let (upto, stand_in) = if quality.rich() { (0, 1) } else { (1, 2) };
    let c = &mut *crowd;
    // Новый снимок — новые фигуры.
    let anew = parade.is_changed();
    *tick = tick.wrapping_add(1);
    let flat = quality.shadows().is_none();
    c.all.retain(|who, f| {
        let keep = match *who {
            Who::Body(i) => (if cast.is_some() { bodies.iter().find(|b| b.id == i) } else { now.body(i) }).is_some_and(|b| near(b.p)) || parade.0 > 0 && i >= SHOW && !anew,
            Who::Person(k) => persons.get(k).is_some_and(|p| p.here) || parade.0 > 0 && k >= 90 && !anew,
        };
        if !keep {
            for e in f.pool.into_iter().chain(f.spot) {
                commands.entity(e).despawn();
            }
            commands.entity(f.root).despawn();
        }
        // Тело за спиной или за краем экрана, от которого не видно и тени, шевелим раз в REST кадров: время оно наверстает.
        let far = |i: u32| f.m.age > 2 && !(*tick).wrapping_add(i).is_multiple_of(REST) && !f.parts.iter().chain(f.shade.iter().flatten()).any(|e| views.get(*e).is_ok_and(|v| v.get()));
        f.rest = matches!(*who, Who::Body(i) if i < SHOW && far(i));
        f.owed += dt;
        keep
    });

    // Событие удара приходит с местом ног того, в кого попали.
    let struck = news.0.iter().filter(|f| f.0 == world::Fx::Hit).filter_map(|f| bodies.iter().min_by(|a, b| Vec3::from(a.p).distance_squared(f.1.into()).total_cmp(&Vec3::from(b.p).distance_squared(f.1.into()))).map(|b| Who::Body(b.id))).collect::<Vec<_>>();

    // Самые подробные части — ближайшим. Живой важнее трупа, а уже подробный держит место, пока другой не станет заметно ближе.
    let mut few: Vec<(f32, Who)> = if quality.models() {
        c.all.iter().map(|(w, f)| (f.m.was.distance(eye) * zoom, w, f)).filter(|(d, _, f)| *d < CLOSE + if f.close { 1.5 } else { 0.0 }).map(|(d, w, f)| (d + if f.m.fall > 0.5 { 3.0 } else { 0.0 } - if f.close { 1.5 } else { 0.0 }, *w)).collect()
    } else {
        vec![]
    };
    few.sort_by(|a, b| a.0.total_cmp(&b.0));
    few.truncate(FEW);
    let shadows = !flat;
    let mut show = |who: Who, breed: Breed, mut p: Pose, hit: bool, held: Option<Item>, phase: f32, act: Option<Act>, all: &mut HashMap<Who, Figure>, commands: &mut Commands, places: &mut Query<&mut Transform>| {
        let f = all.entry(who).or_insert_with(|| spawn(commands, &w, &skin, who, breed, p.at, phase));
        let far = p.at.distance(eye) * zoom;
        let need = lod(far * thrift, f.lod);
        let want = need == 0 && few.iter().any(|q| q.1 == who);
        // Изредка всё же проверяем: над трупом могли проломить крышу.
        if f.still == Some(p.at.into()) && need == f.lod && want == f.close && !struck.contains(&who) && !(*tick).wrapping_add(p.seed).is_multiple_of(64) {
            f.owed = 0.0;
            return;
        }
        let home = p.at;
        let dt = std::mem::take(&mut f.owed).max(dt);
        // Ноги на нарисованной земле. Шаг на ступеньку и сдвиг земли гасят друг друга, остальное догоняем плавно.
        let (y, to) = (p.at.y, s.rise(p.at.into()));
        let was = f.foot.unwrap_or((y, to));
        let step = y - was.0;
        let kept = if step.abs() > 0.6 { was.1 - step } else { was.1 };
        let lift = if (kept - to).abs() < 1.2 { to + (kept - to) * (-12.0 * dt).exp() } else { to };
        f.foot = Some((y, lift));
        p.at.y += lift;
        // Каждое попадание видно, даже если тело ещё не пришло в себя после прошлого.
        if hit && !f.hit || struck.contains(&who) {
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
            for e in f.parts.into_iter().chain(f.feet.into_iter().flatten()).chain([f.held]).chain(f.palms.iter().flatten().map(|p| p.0)).chain(f.goods.iter().map(|g| g.1)) {
                commands.entity(e).insert(mark.clone());
            }
        }
        if need != f.lod {
            f.lod = need;
            f.close = false;
            for (k, e) in f.parts.into_iter().enumerate() {
                commands.entity(e).insert(Mesh3d(w.sets[f.set][need][k].clone()));
            }
            // Вблизи у голени нет ботинка, вместо него стопа.
            if need < FEET && let Some(feet) = f.feet {
                for (k, e) in feet.into_iter().enumerate() {
                    commands.entity(e).insert(Mesh3d(w.sets[f.set][need][BODY + k].clone()));
                }
            } else if need < FEET {
                f.feet = Some([0, 1].map(|k| {
                    let foot = commands.spawn((Mesh3d(w.sets[f.set][need][BODY + k].clone()), MeshMaterial3d(skin.0.clone()), mark.clone(), Transform::from_xyz(0.0, -CALF, 0.0))).id();
                    commands.entity(f.parts[Part::ShinL as usize + k]).add_child(foot);
                    foot
                }));
            } else if let Some(feet) = f.feet.take() {
                feet.into_iter().for_each(|e| commands.entity(e).despawn());
            }
            // Двойники — дети своих частей: двигаются с ними и вместе с ними исчезают.
            let own = f.parts.into_iter().chain(f.feet.into_iter().flatten());
            if need <= upto && shadows && f.shade.is_none() {
                let mut all = own.zip(&w.sets[f.set][stand_in]).map(|(e, m)| {
                    let twin = commands.spawn((Mesh3d(m.clone()), MeshMaterial3d(skin.0.clone()), MeshTag::default(), Transform::default(), RenderLayers::layer(SHADE))).id();
                    commands.entity(e).insert(NotShadowCaster).add_child(twin);
                    twin
                });
                f.shade = Some(std::array::from_fn(|_| all.next().expect("двойник у каждой части")));
            } else if need > upto && let Some(twins) = f.shade.take() {
                // Стопы дальше держит следующая ступень, поэтому двойники убираем сами.
                twins.into_iter().for_each(|e| commands.entity(e).try_despawn());
                own.for_each(|e| {
                    commands.entity(e).try_remove::<NotShadowCaster>();
                });
            }
        }
        if want != f.close
            && let Some(set) = if want { close.ask(f.set, &mut meshes).map(Vec::as_slice) } else { Some(&w.sets[f.set][0][..]) }
        {
            f.close = want;
            for (e, m) in f.parts.into_iter().chain(f.feet.into_iter().flatten()).zip(set) {
                commands.entity(e).insert(Mesh3d(m.clone()));
            }
        }
        if f.weapon != held {
            f.weapon = held;
            match held.and_then(|i| Some((i, w.arms[i as usize].clone()?))) {
                Some((_, m)) => {
                    commands.entity(f.held).insert((Mesh3d(m), MeshMaterial3d(skin.0.clone()), Visibility::Inherited));
                }
                None => {
                    commands.entity(f.held).insert(Visibility::Hidden);
                }
            }
        }
        // Каждая стопа ставится на свою ступеньку. Дальним хватает высоты под телом.
        let near = f.lod < FEET;
        let ground = |q: Vec3| {
            if !near {
                return q.y;
            }
            let w = s.world();
            let get = |c| w.get(c);
            // Точка чуть выше пояса: ступень впереди может быть выше той, на которой тело.
            let from = [q.x, q.y + 0.6, q.z];
            let Some(y) = world::ground::surface(&get, from) else { return q.y };
            let stair = world::ground::under(&get, from, 2).is_some_and(|c| w.get(c) == world::B::Stair);
            // На стену и мебель рядом с телом нога не лезет.
            if (y - q.y).abs() > if stair { 1.1 } else { 0.55 } {
                return q.y;
            }
            // Лестница нарисована досками по четверти блока, а её склон идёт через их середины.
            if stair { (y * 4.0).round() / 4.0 } else { y }
        };
        let live = |act: &Act, t: f32| {
            let mut q = act.at(t, &p);
            if act.what == What::Climb {
                // Сначала вниз, потом вверх, пока не найдётся земля.
                let at = q.at;
                let w = s.world();
                q.at.y = (0..6).chain((-5..0).rev()).find_map(|d| world::ground::surface(&|c| w.get(c), [at.x, at.y - d as f32, at.z]).filter(|y| (y - at.y + d as f32).abs() < 1.2)).unwrap_or(at.y);
            }
            q
        };
        // Проверочная фигура проживает своё движение до нужной секунды и застывает.
        if let (Some(act), 0) = (&act, f.m.age) {
            f.m.was = live(act, 0.0).at;
            for k in 0..=(act.until * 60.0) as u32 {
                pose(&mut f.m, &mut live(act, k as f32 / 60.0), 1.0 / 60.0, &ground);
            }
        }
        let placed = match &act {
            Some(act) => pose(&mut f.m, &mut live(act, act.until), 0.0, &ground),
            None => pose(&mut f.m, &mut p, dt, &ground),
        };
        // Неподвижная часть не должна заставлять Bevy пересчитывать всё тело.
        let mut set = |e: Entity, t: Transform| {
            if let Ok(mut place) = places.get_mut(e) {
                place.set_if_neq(t);
            }
        };
        set(f.root, placed.root);
        f.parts.into_iter().chain(f.feet.into_iter().flatten()).zip(placed.parts).for_each(|(e, t)| set(e, t));
        if let Some(t) = placed.tool {
            set(f.held, t);
        }
        if let Some(two) = &mut f.palms {
            for (k, (e, was)) in two.iter_mut().enumerate() {
                set(*e, placed.palms[k]);
                // В опущенной руке пальцы лежат на рукояти, пустая расслаблена.
                let pose = f.m.fists[k].filter(|_| f.m.busy[k] > 0.4).map(|h| h.pose).or_else(|| p.armed.filter(|_| k == 1).and_then(|i| Some(grasp::grips(i)[1]?.pose)));
                let mesh = palms.ask(f.set, k, &pose.unwrap_or(Fingers::curl(grasp::LOOSE)), &mut meshes);
                if mesh != *was {
                    commands.entity(*e).insert(Mesh3d(mesh.clone()));
                    *was = mesh;
                }
            }
            // Еда, бинт, бутылка: по одной сетке на вещь, лишние убираем.
            let shows = f.m.busy[0].max(f.m.busy[1]) > 0.6 && !p.flat && p.rung.is_none();
            let now = p.show.goods.iter().flatten().filter(|_| shows);
            if !now.clone().map(|g| g.0).eq(f.goods.iter().map(|g| g.0)) {
                f.goods.drain(..).for_each(|g| commands.entity(g.1).despawn());
                for (g, _) in now.clone() {
                    let Some(m) = w.goods.get(g) else { continue };
                    let e = commands.spawn((Mesh3d(m.clone()), MeshMaterial3d(skin.0.clone()), mark.clone(), Transform::default())).id();
                    commands.entity(f.parts[Part::Chest as usize]).add_child(e);
                    f.goods.push((*g, e));
                }
            }
            for ((_, e), (_, t)) in f.goods.iter().zip(now) {
                let t = placed.eye * *t;
                match places.get_mut(*e) {
                    Ok(mut place) => *place = t,
                    Err(_) => {
                        commands.entity(*e).insert(t);
                    }
                }
            }
        }
        if flat && f.lod < LODS - 1 && p.rung.is_none() {
            let e = *f.spot.get_or_insert_with(|| commands.spawn((Mesh3d(w.spot.0.clone()), MeshMaterial3d(w.spot.1.clone()), Transform::default(), NotShadowCaster)).id());
            // Под лежащим пятно вытянуто вдоль тела.
            let size = Vec3::new(1.7, 1.5 + 1.2 * f.m.fall, 1.0);
            let place = Transform::from_translation(p.at + Vec3::Y * 0.02).with_rotation(Quat::from_rotation_y(f.m.yaw) * Quat::from_rotation_x(-FRAC_PI_2)).with_scale(size);
            if let Ok(mut t) = places.get_mut(e) {
                t.set_if_neq(place);
            } else {
                commands.entity(e).insert(place);
            }
        } else if let Some(e) = f.spot.take() {
            commands.entity(e).despawn();
        }
        // Кровь растекается секунд десять.
        if p.flat && !p.alive && f.m.fall >= 1.0 && f.spill < 1.0 {
            f.spill = if f.m.age <= 3 { 1.0 } else { (f.spill + dt * 0.1).min(1.0) };
            // Вспышка раны к луже не относится: её метка больше не меняется, и она светилась бы до конца партии.
            let e = *f.pool.get_or_insert_with(|| commands.spawn((Mesh3d(w.pools[p.seed as usize % 3].clone()), MeshMaterial3d(skin.0.clone()), tag(f.sky, 0.0, shade), NotShadowCaster)).id());
            let size = 0.25 + 0.75 * f.spill.sqrt();
            commands.entity(e).insert(Transform::from_translation(p.at + Vec3::Y * 0.008).with_rotation(Quat::from_rotation_y(p.yaw)).with_scale(Vec3::new(size, 1.0, size)));
        }
        let quiet = p.flat && !p.alive && f.m.fall >= 1.0 && f.spill >= 1.0 && f.flash == 0.0 && f.m.jolt < 0.001 && (f.sky - f.sky_to).abs() < 0.003 && (kept - to).abs() < 0.001;
        f.still = quiet.then_some(home.into());
    };

    if let Some(s) = parade.1 {
        let me = &now.people[now.k];
        let ahead = Quat::from_rotation_y(me.yaw);
        for k in 0..10u32 {
            let climb = s.act == What::Climb;
            if climb && k > 5 {
                break;
            }
            let run = s.act != What::Walk && s.gap < 0.5;
            let breed = s.breed.unwrap_or_default();
            let kind = match breed {
                Breed::Hurt => 0.55,
                Breed::Fresh if run => 1.5,
                Breed::Heavy => 0.78,
                _ => 1.0,
            };
            let pace = match s.breed {
                None => if run { 4.4 } else { 1.8 },
                Some(_) => kind * if run { 2.8 } else { 1.15 },
            };
            let off = if climb { Vec3::new([-0.8, 0.8][k as usize % 2], 0.0, pace * s.gap * k as f32 - 8.0) } else { Vec3::new((k as f32 - 4.5) * 1.15, 0.0, -6.0) };
            // Крайние видны под углом: каждую доворачиваем, чтобы все были сняты с одной стороны.
            let yaw = me.yaw + PI + s.turn + if climb { 0.0 } else { off.x.atan2(off.z) - PI * off.x.signum() };
            let p = Pose { at: Vec3::from(me.p) + ahead * off, yaw, pitch: 0.0, reach: run && s.breed.is_some(), prey: None, flat: false, crawl: false, blow: 0.0, walk: 0.0, crouch: false, stun: false, alive: s.breed.is_none(), breed, lame: false, asleep: false, rung: None, ledge: false, show: default(), armed: None, seed: 6, time: 0.0 };
            let who = if s.breed.is_none() { Who::Person(90 + 4 * k as usize) } else { Who::Body(SHOW + 26 * k) };
            show(who, breed, p, false, None, 0.0, Some(Act { what: s.act, pace, until: s.from + s.gap * k as f32 }), &mut c.all, &mut commands, &mut places);
        }
    } else if parade.0 >= KINDS + 8 {
        // Люди за делом, вплотную: оружие, еда, лечение, ноша.
        use sim::Job::{Reload, Use};
        let me = &now.people[s.me()];
        let turn = Quat::from_rotation_y(me.yaw);
        let arm = |i: Item| Busy { weapon: Some(i), ..default() };
        let act = |i: Item, t: f32| Busy { act: Some((Use(i), t, s.secs(i))), ..default() };
        let bear = |i: Item| Busy { thing: Some(i), ..default() };
        let hit = |i: Item, t: f32| Busy { swing: Some(Swing { t, lead: 0.2, full: 0.7, far: -0.7, ..default() }), ..arm(i) };
        let all = match parade.0 - KINDS {
            8 => [Busy { aim: 1.0, ..arm(Item::Rifle) }, Busy { act: Some((Reload, 0.45, 2.5)), ..arm(Item::Rifle) }, act(Item::Water, 0.5), act(Item::Can, 0.6), act(Item::Bandage, 0.5), Busy { draw: 1.0, ..arm(Item::SportBow) }],
            9 => [arm(Item::Knife), arm(Item::Shotgun), bear(Item::Fuel), bear(Item::Bread), bear(Item::Boards), arm(Item::Pistol)],
            _ => [hit(Item::Axe, 0.02), hit(Item::Axe, 0.2), hit(Item::Machete, 0.05), hit(Item::Machete, 0.2), hit(Item::Sledge, 0.1), Busy { weapon: None, ..hit(Item::Knife, 0.2) }],
        };
        for (k, b) in all.into_iter().enumerate() {
            let p = Pose { at: Vec3::from(me.p) + turn * Vec3::new((k as f32 - 2.5) * 0.85, 0.0, -2.1), yaw: me.yaw + PI + 0.45, pitch: 0.0, reach: false, prey: None, flat: false, crawl: false, blow: 0.0, walk: 0.0, crouch: false, stun: false, alive: true, breed: Breed::Plain, lame: false, asleep: false, rung: None, ledge: false, show: acting::show(&b), armed: b.weapon, seed: k as u32, time: k as f32 };
            show(Who::Person(90 + k), Breed::Plain, p, false, b.weapon, 0.0, None, &mut c.all, &mut commands, &mut places);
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
            let yaw = me.yaw + if does == 0 || does >= 6 { PI + 0.3 } else { PI * 0.72 };
            // Вплотную: по четыре тела, видно лица и ткань.
            if does >= 6 && k / 4 != does as usize - 6 {
                continue;
            }
            let row = Vec3::from(me.p) + turn * if does >= 6 { Vec3::new((k as f32 % 4.0 - 1.5) * 0.62, 0.0, -1.3) } else { Vec3::new((k as f32 - 3.5) * 1.25, if does == 4 { 0.4 } else { 0.0 }, -5.2) };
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
                reach: does == 2,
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
                show: default(),
                armed: None,
                seed: 2 * k as u32,
                time: 1.0 + k as f32,
            };
            let pace = [0.0, 1.15, 2.8, 0.0, 0.0, 0.0, 0.0, 0.0][does as usize % 8] * match breed {
                Breed::Hurt => 0.55,
                Breed::Fresh if does == 2 => 1.5,
                Breed::Heavy => 0.78,
                _ => 1.0,
            };
            show(Who::Body(SHOW + 2 * k as u32), breed, p, false, None, 1.1, Act::stroll(pace, gait(breed).step, 0.13 * k as f32), &mut c.all, &mut commands, &mut places);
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
            // Люди показывают хват, прицел, перезарядку, еду и бинт.
            let held = person.then_some([Item::Axe, Item::Rifle, Item::Bat, Item::Shotgun, Item::Machete, Item::Pistol, Item::Crowbar, Item::Carbine][col as usize]).filter(|_| parade.0 == 1);
            let busy = person.then(|| Busy { weapon: held, aim: if col == 3 || col == 5 { 1.0 } else { 0.0 }, act: (col == 7).then_some((sim::Job::Reload, 0.35, 2.5)), swing: (col == 4).then_some(Swing { t: 0.2, lead: 0.2, full: 0.6, far: -0.7, ..default() }), ..default() });
            // Последние в ряду в форме.
            let breed = [Breed::Police, Breed::Police, Breed::Soldier, Breed::Soldier].get((col as usize).wrapping_sub(4)).copied().unwrap_or_default();
            let p = Pose {
                at,
                yaw: me.yaw + if row == 1 || row == 2 { FRAC_PI_2 } else { PI + 0.35 },
                pitch: 0.0,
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
                show: if let Some(b) = busy { acting::show(&b) } else { default() },
                armed: held,
                seed: 7 * k + col,
                time: k as f32,
            };
            let pace = [if col > 5 { 1.8 } else { 0.0 }, 1.3, 2.8, 0.0, 0.0, 0.0, 0.7][row as usize];
            // Номер подобран так, чтобы наряды шли по порядку: 7 · 2 ≡ 1 по модулю 13. Последние в ряду в форме.
            let who = if person { Who::Person(90 + k as usize) } else { Who::Body(SHOW + k * 2 % 13 + 13 * k) };
            show(who, breed, p, false, held, 0.0, Act::stroll(pace, 1.0, col as f32 / 8.0), &mut c.all, &mut commands, &mut places);
        }
    }
    // Глаза живых: на них смотрят те, кто гонится.
    let faces: Vec<Vec3> = if let Some(c) = cast { vec![c.face] } else { now.people.iter().filter(|p| p.here && !p.down).map(|p| Vec3::from(p.p) + Vec3::Y * s.rise(p.p) + Vec3::Y * if p.prone { 0.3 } else if p.crouch { 1.0 } else { 1.6 }).collect() };
    for b in bodies.iter().filter(|b| near(b.p)) {
        if c.all.get(&Who::Body(b.id)).is_some_and(|f| f.rest) {
            continue;
        }
        let p = Pose {
            at: b.p.into(),
            yaw: b.yaw,
            pitch: 0.0,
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
            show: default(),
            armed: None,
            seed: b.id,
            time: now.time,
        };
        show(Who::Body(b.id), b.breed, p, b.hit, None, b.walk, None, &mut c.all, &mut commands, &mut places);
    }
    for (k, b) in persons.iter().enumerate().filter(|(k, p)| (cast.is_some() || *k != s.me()) && p.here) {
        // На лестнице руки заняты перекладинами, оружие убрано.
        let rung = rung(s.world(), b.p.into());
        let eats = matches!(b.act, Some((sim::Job::Use(_), _)));
        let held = b.weapon.filter(|_| rung.is_none() && !eats);
        let mut busy = Busy { weapon: held, thing: b.thing.filter(|_| b.weapon.is_none()), draw: b.draw, ..default() };
        busy.act = b.act.map(|(j, done)| (j, done, if let sim::Job::Use(i) = j { s.secs(i).max(0.5) } else { 3.0 }));
        if let Some(f) = c.all.get_mut(&Who::Person(k)) {
            let m = &mut f.m;
            m.raise = (m.raise + if b.aim { dt / 0.22 } else { -dt / 0.25 }).clamp(0.0, 1.0);
            busy.aim = crate::motion::soft(m.raise);
            let a = s.arm(b.weapon.filter(|i| melee(*i)));
            if b.weapon.is_some_and(|i| !melee(i)) {
                // Выстрел виден по тому, что перезарядка снова выросла.
                if b.swing > m.left + 0.02 && busy.act.is_none() {
                    m.kick = 1.0;
                }
            } else if b.swing > 0.0 {
                let t = (a.cooldown - b.swing).max(0.0);
                m.count += usize::from(b.swing > m.left + 0.02);
                busy.swing = Some(Swing { t, lead: a.lead, full: a.cooldown, way: m.count % grasp::strikes(b.weapon).len(), far: -(a.reach - 0.24 - crate::arms::length(b.weapon)).clamp(0.42, 0.74), ..default() });
            }
            m.left = b.swing;
        }
        let p = Pose {
            at: b.p.into(),
            yaw: b.yaw,
            pitch: b.pitch,
            reach: false,
            prey: None,
            flat: b.down || b.prone,
            crawl: b.prone && !b.down,
            blow: swing_of(&s, b.weapon, b.swing),
            walk: 0.0,
            crouch: b.crouch,
            stun: false,
            alive: true,
            breed: Breed::Plain,
            lame: false,
            asleep: false,
            rung,
            ledge: false,
            show: acting::show(&busy),
            armed: held,
            seed: k as u32,
            time: now.time,
        };
        show(Who::Person(k), Breed::Plain, p, false, held, 0.0, None, &mut c.all, &mut commands, &mut places);
    }
    for (l, mut spot) in &mut lamps {
        let on = now.people.get(l.0).is_some_and(|p| p.light && !p.down);
        spot.intensity = if on { 700_000.0 } else { 0.0 };
    }
}

fn clear(mut commands: Commands, mut crowd: ResMut<Crowd>) {
    for f in crowd.all.drain() {
        commands.entity(f.1.root).despawn();
        for e in f.1.pool.into_iter().chain(f.1.spot) {
            commands.entity(e).despawn();
        }
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Crowd>().init_resource::<Close>()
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
        assert_eq!([5.0, 15.0, 30.0, 100.0].map(|d| lod(d, 3)), [0, 1, 2, 3]);
        assert_eq!([12.0, 19.0, 46.0].map(|d| (lod(d, 0), lod(d, 3))), [(0, 1), (1, 2), (2, 3)]);
    }

    /// Кадр движения: где пятка и носок каждой ноги, где повороты частей, сами плавные величины.
    struct Seen {
        heel: [Vec3; 2],
        toe: [Vec3; 2],
        turn: [Quat; PARTS],
        at: Vec3,
        m: Motion,
    }
    /// Тело вида breed делает своё движение secs секунд, 60 кадров в секунду.
    fn play(breed: Option<Breed>, what: What, pace: f32, secs: f32, seed: u32) -> Vec<Seen> {
        play_on(breed, what, pace, secs, seed, 0.0)
    }
    /// Высота ступеней по четверти блока: slope 1 — вверх, -1 — вниз.
    fn boards(q: Vec3, slope: f32) -> f32 {
        let along = q.dot(Quat::from_rotation_y(0.7) * Vec3::NEG_Z) * slope;
        (along * 4.0).round() / 4.0
    }
    fn play_on(breed: Option<Breed>, what: What, pace: f32, secs: f32, seed: u32, slope: f32) -> Vec<Seen> {
        let act = Act { what, pace, until: secs };
        let alive = breed.is_none();
        let end = Pose { at: Vec3::ZERO, yaw: 0.7, pitch: 0.0, reach: !alive && pace > 2.0, prey: None, flat: false, crawl: false, blow: 0.0, walk: 0.0, crouch: false, stun: false, alive, breed: breed.unwrap_or_default(), lame: false, asleep: false, rung: None, ledge: false, show: default(), armed: None, seed, time: 0.0 };
        let mut m = Motion::new(act.at(0.0, &end).at, 0.0);
        (0..(secs * 60.0) as u32)
            .map(|k| {
                let mut p = act.at(k as f32 / 60.0, &end);
                p.at.y = p.at.dot(Quat::from_rotation_y(0.7) * Vec3::NEG_Z) * slope;
                let placed = pose(&mut m, &mut p, 1.0 / 60.0, &|q| boards(q, slope));
                let down = |k: usize, z: f32| {
                    let chain = [Part::Pelvis as usize, Part::ThighL as usize + k, Part::ShinL as usize + k, Part::FootL as usize + k];
                    placed.root.transform_point(chain.iter().rev().fold(Vec3::new(0.0, -ANKLE, z), |v, &i| placed.parts[i].transform_point(v)))
                };
                Seen { heel: [down(0, HEEL), down(1, HEEL)], toe: [down(0, -TOE), down(1, -TOE)], turn: placed.parts.map(|t| t.rotation), at: p.at, m: m.clone() }
            })
            .collect()
    }
    /// Все, кто ходит, и с какой скоростью: шагом и в погоне.
    fn walkers() -> Vec<(Option<Breed>, f32)> {
        let mut all = vec![(None, 1.8), (None, 4.4), (Some(Breed::Hurt), 0.3)];
        for b in BREEDS {
            let k = match b {
                Breed::Hurt => 0.55,
                Breed::Heavy => 0.78,
                _ => 1.0,
            };
            all.extend([(Some(b), 1.15 * k), (Some(b), if b == Breed::Fresh { 4.6 } else { 2.8 * k })]);
        }
        all
    }

    /// Опорная подошва лежит на земле и не скользит, в переносе носок землю не цепляет.
    #[test]
    fn feet_do_not_slide() {
        for (breed, pace) in walkers() {
            for seed in 0..12 {
                let seen = play(breed, What::Walk, pace, 5.0, seed);
                for w in seen[90..].windows(2) {
                    for k in 0..2 {
                        let (a, b) = (&w[0], &w[1]);
                        let low = b.toe[k].y.min(b.heel[k].y);
                        assert!(low > -0.03, "{breed:?} {pace}: нога {k} ушла в землю на {low}");
                        if a.m.feet[k].air.is_none() && b.m.feet[k].air.is_none() {
                            assert!(low < 0.03, "{breed:?} {pace}: опорная нога {k} висит на {low}");
                            // На плоской стопе не скользит ничего, на носке — носок.
                            let slip = a.toe[k].xz().distance(b.toe[k].xz()).min(a.heel[k].xz().distance(b.heel[k].xz()));
                            assert!(slip < 0.006, "{breed:?} {pace}: опорная нога {k} сдвинулась на {slip}");
                        }
                    }
                }
            }
        }
    }

    /// На лестнице опорная нога стоит на своей ступени и достаёт до неё, вверх и вниз.
    #[test]
    fn feet_keep_to_stairs() {
        for slope in [1.0, -1.0] {
            for (breed, pace) in walkers() {
                let seen = play_on(breed, What::Walk, pace, 4.0, 3, slope);
                for s in &seen[90..] {
                    for k in 0..2 {
                        let foot = &s.m.feet[k];
                        if foot.air.is_none() {
                            assert!((foot.at.y - boards(foot.at, slope)).abs() < 0.13, "{breed:?} {pace} {slope}: нога {k} не на ступени: {} и {}", foot.at.y, boards(foot.at, slope));
                            let gap = s.toe[k].y.min(s.heel[k].y) - foot.at.y;
                            assert!(gap.abs() < 0.12, "{breed:?} {pace} {slope}: нога {k} не достаёт до ступени на {gap}");
                        }
                    }
                }
            }
        }
    }

    /// После остановки обе ноги скоро стоят под телом всей подошвой и больше не шевелятся.
    #[test]
    fn feet_land_after_stop() {
        for (breed, pace) in walkers() {
            for k in 0..12 {
                // Партия останавливает тело на второй секунде, а скорость чуть разная: шаг застаёт его в любой фазе.
                let seen = play(breed, What::Stop, pace * (1.0 + 0.02 * k as f32), 5.0, k);
                let rest = &seen[60 * 7 / 2..];
                for s in rest {
                    for k in 0..2 {
                        let foot = &s.m.feet[k];
                        assert!(foot.air.is_none() && s.toe[k].y.abs() < 0.03 && s.heel[k].y.abs() < 0.03, "{breed:?} {pace}: нога {k} в воздухе, пятка {}, носок {}", s.heel[k].y, s.toe[k].y);
                        assert!(foot.at.distance(s.at) < 0.45, "{breed:?} {pace}: нога {k} осталась в {}", foot.at.distance(s.at));
                        assert!(foot.at.distance(rest[0].m.feet[k].at) < 1e-4);
                    }
                }
            }
        }
    }

    /// Суставы не дёргаются: ни на старте, ни на остановке, ни на повороте ни одна часть не прыгает за кадр.
    #[test]
    fn joints_do_not_snap() {
        for (breed, pace) in walkers() {
            for what in [What::Walk, What::Start, What::Stop, What::Turn, What::Back, What::Side] {
                let seen = play(breed, what, pace, 4.0, 5);
                for (n, w) in seen[3..].windows(2).enumerate() {
                    for k in 0..PARTS {
                        let jump = w[0].turn[k].angle_between(w[1].turn[k]);
// Руки в ударе и должны падать резко.
                        let most = if what == What::Stop && (Part::ArmL as usize..=Part::ForeR as usize).contains(&k) { 0.8 } else { 0.6 };
                        assert!(jump < most, "{breed:?} {pace} {what:?}: часть {k} повернулась на {jump} за кадр {}", n + 4);
                    }
                }
            }
        }
    }

    /// Щиколотка приходит туда, куда поставили стопу, колено смотрит вперёд.
    #[test]
    fn leg_reaches() {
        for to in [Vec3::new(0.05, -0.72, -0.2), Vec3::new(-0.1, -0.6, 0.4), Vec3::new(0.0, -0.5, -0.3)] {
            let (thigh, bend) = leg_to(to, Vec3::NEG_Z);
            let knee = thigh * (Vec3::NEG_Y * THIGH);
            let got = knee + thigh * Quat::from_rotation_x(-bend) * (Vec3::NEG_Y * CALF);
            assert!(got.distance(to) < 0.012 && bend > 0.0, "{to} {got}");
            assert!(knee.z < to.z * THIGH / (THIGH + CALF), "колено выгнулось назад: {knee}");
        }
    }

    /// Кисть приходит в заданную точку, куда бы ни тянулись.
    #[test]
    fn hand_reaches() {
        const LOW: f32 = 0.29;
        for to in [Vec3::new(0.1, -0.1, -0.35), Vec3::new(-0.2, 0.2, -0.3), Vec3::new(0.0, -0.5, 0.05)] {
            let (a, b) = arm_to(to, Vec3::new(0.6, -1.0, 0.1), LOW);
            let got = a * (Vec3::NEG_Y * ARM + b * (Vec3::NEG_Y * LOW));
            assert!(got.distance(to) < 0.01, "{to} {got}");
        }
    }
}
