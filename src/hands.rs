//! Руки и оружие от первого лица: как лежат в покое, как бьют, стреляют, перезаряжают и держатся за лестницу.
//! Всё считается в осях камеры: x вправо, y вверх, вперёд −z. Удар долетает в тот же миг, когда партия наносит урон,
//! и вытягивается ровно до цели, а мимо проносится во всю длину: по картинке видно, достал или нет.
use crate::{
    Phase,
    arms::{PARTS, Part, length, muffler, muzzle, parts, port, round},
    bodies::{rung, sky_at},
    effects::News,
    grasp::*,
    input::Controls,
    look::{ModelSkin, tag},
    motion::{Blend, Soft, Spring, part, soft},
    palms::{self, Pose, WRIST},
    player::{Eye, Rig},
    props::flying,
    session::{Session, melee},
    shapes::{Block, Ink, Stuff, model, solid},
    usage::{self, Thing},
};
use bevy::{
    camera::visibility::NoFrustumCulling,
    light::NotShadowCaster,
    mesh::{
        MeshTag,
        skinning::{SkinnedMesh, SkinnedMeshInverseBindposes},
    },
    prelude::*,
};
use sim::{ALL_ITEMS, Item, Job, Touch};
use std::f32::consts::{PI, TAU};
use world::{B, Fx, cell};

/// Руки уже стоят по местам этого кадра: вспышка и гильза берут их отсюда.
#[derive(SystemSet, Clone, PartialEq, Eq, Hash, Debug)]
pub struct Placed;
/// Всё, что держится у камеры.
#[derive(Component)]
pub struct Hand;
/// Любая сетка рук: под крышей они темнеют вместе.
#[derive(Component)]
struct Own;
#[derive(Component)]
struct Held(Item, Part);
#[derive(Component)]
struct Palm(usize);
/// Косточка кисти: чья рука и номер, см. `palms::skeleton`.
#[derive(Component)]
struct Bone(usize, usize);
#[derive(Component)]
struct Fore(usize);
#[derive(Component)]
struct Upper(usize);
/// Еда, бутылка, бинт: то, чем заняты руки без оружия.
#[derive(Component)]
struct Good(Thing);
/// Мелочь, которая бывает в руках: глушитель, патрон дробовика и револьвера, стрела, две половины тетивы.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum Bit {
    Muffler,
    Shell,
    Bullet,
    Arrow,
    Cord(bool),
}

// Лестница

/// Перекладины через четверть блока, первая на этой высоте; стоят на столько от середины клетки к стене. См. `B::Ladder` в `blocks`.
const RUNG: (f32, f32, f32) = (0.25, 0.1175, 0.175);
/// За что держатся: точка на оси лестницы или верёвки на высоте ног, сторона стены, верёвка ли это.
#[derive(Clone, Copy)]
pub struct Climb {
    axis: Vec3,
    wall: Vec3,
    rope: bool,
}
pub fn climb(w: &world::World, p: Vec3, look: Vec3) -> Option<Climb> {
    let c = cell((p + Vec3::Y * 0.5).into());
    let middle = |c: world::Cell| Vec3::new(c[0] as f32 + 0.5, p.y, c[2] as f32 + 0.5);
    if w.get(c) == B::Rope || w.get(cell(p.into())) == B::Rope {
        if w.get([c[0], (p.y - 0.1).floor() as i32, c[2]]).solid() {
            return None;
        }
        return Some(Climb { axis: middle(c), wall: Vec3::new(look.x, 0.0, look.z).normalize_or(Vec3::NEG_Z), rope: true });
    }
    rung(w, p)?;
    // Стена та же, у которой лестница нарисована.
    let at = [0.1, 1.0, -0.5].map(|y| cell([p.x, p.y + y, p.z])).into_iter().find(|c| w.get(*c) == B::Ladder)?;
    let d = world::TURNS[(crate::blocks::ladder(at, &|c| w.get(c)) + 2) % 4];
    let wall = Vec3::new(d[0] as f32, 0.0, d[2] as f32);
    Some(Climb { axis: middle(cell(p.into())) + wall * RUNG.2, wall, rope: false })
}
impl Climb {
    /// Где кисть k держится за перекладину n.
    fn grip(&self, k: usize, n: i32) -> Vec3 {
        let side = self.wall.cross(Vec3::Y) * if self.rope { 0.0 } else { sign(k) * 0.165 };
        Vec3::new(self.axis.x, n as f32 * RUNG.0 + RUNG.1, self.axis.z) + side
    }
    fn fist(&self, k: usize, at: Vec3) -> Fist {
        let side = self.wall.cross(Vec3::Y) * sign(k);
        if self.rope { Fist::new(at, self.wall * 0.8 - side * 0.6, Vec3::Y, GRIP) } else { Fist::new(at, Vec3::Y * 0.75 + self.wall * 0.66, -side, GRIP) }
    }
}
/// Рука на лестнице: за какую перекладину держится или к какой тянется.
#[derive(Clone, Copy, Default)]
struct Reach {
    n: i32,
    from: Vec3,
    /// 1 — уже держится.
    t: f32,
}

// Движения

/// Состояние рук: всё гаснет само.
#[derive(Resource)]
pub struct Moves {
    /// Для снимков: который удар и сколько секунд прошло с его начала или с выстрела.
    pub still: Option<(usize, f32)>,
    swing: Option<Swing>,
    /// Какой по счёту удар: замахи чередуются.
    count: usize,
    last: f32,
    blow: f32,
    /// Секунд с последнего выстрела.
    shot: f32,
    kick: Spring,
    twist: Spring,
    /// Медленный увод: очередь поднимает ствол, потом он опускается.
    climb: Soft,
    turn: f32,
    rounds: u32,
    /// Толчок взгляда: наклон, поворот, крен. Прибавляет `player::camera`.
    pub head: Spring,
    /// Насколько запрокинута голова, когда пьют.
    pub nod: f32,
    /// Оружие опущено: заняты делом.
    low: Soft,
    run: Soft,
    load: Soft,
    /// Что в руках на экране: прежнее сначала опускают, потом поднимают новое.
    shown: Option<Item>,
    /// Что было в руках у партии в прошлом кадре.
    weapon: Option<Item>,
    leave: Option<f32>,
    /// Вещь из выбранной ячейки, если это не оружие, и бросают ли её: тогда машет правая.
    carry: Option<Item>,
    right: bool,
    /// Секунд с тех пор, как взяли в руки.
    drawn: f32,
    /// Насколько оружие поднято к глазам: ровный ход и он же сглаженный, по нему прицел и угол обзора.
    raise: f32,
    sight: f32,
    pub aim: f32,
    draw: Soft,
    /// Бросок левой: секунд с начала.
    toss: f32,
    vault: Soft,
    /// Насколько каждая рука на лестнице и за что держится.
    hang: [Soft; 2],
    reach: [Reach; 2],
    /// Что руки сделали в этом кадре: громкость и скорость записи. Играет `sound`, не дожидаясь сервера.
    pub noise: Vec<Cue>,
    /// Только что выстрелили.
    pub fired: bool,
    /// Дело, его доля в этом кадре и в прошлом: по ним слышны магазин и затвор.
    job: Option<Job>,
    done: f32,
    was: f32,
    /// Куда смотрели в прошлом кадре и насколько руки отстают от взгляда.
    look: Vec2,
    lag: Spring,
    /// Руки приседают на приземлении и всплывают в падении.
    heave: Spring,
    feet: f32,
    sky: f32,
    /// Переходы между движениями: оружия и каждой кисти.
    pass: Blend,
    wrists: [Blend; 2],
    fingers: [[Soft; palms::ANGLES]; 2],
    /// Где дуло сейчас, в мире, и только что вылетевшая гильза: место, скорость, размер. Рисует `effects`.
    pub muzzle: Vec3,
    /// Где оружие в осях камеры: для раскадровки.
    pub tool: Transform,
    pub brass: Option<(Vec3, Vec3, f32)>,
}
impl Moves {
    /// Левая рука только что что-то бросила.
    pub fn tossing(&self) -> bool {
        self.toss < TOSS
    }
}
impl Default for Moves {
    fn default() -> Self {
        Moves { still: None, swing: None, count: 0, last: 0.0, blow: 0.0, shot: 9.0, kick: default(), twist: default(), climb: default(), turn: 0.4, rounds: 0, head: default(), nod: 0.0, low: default(), run: default(), load: default(), shown: None, weapon: None, leave: None, carry: None, right: false, drawn: 0.0, raise: 0.0, sight: 0.0, aim: 0.0, draw: default(), toss: 9.0, vault: default(), hang: default(), reach: default(), noise: vec![], fired: false, job: None, done: 0.0, was: 0.0, look: Vec2::ZERO, lag: default(), heave: default(), feet: f32::NAN, sky: 0.0, pass: default(), wrists: default(), fingers: [Pose::curl(LOOSE).0.map(Soft::new); 2], muzzle: Vec3::ZERO, tool: Transform::IDENTITY, brass: None }
    }
}

/// Свои звуки рук.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cue {
    /// Достал оружие.
    Draw(Item),
    Swing(Option<Item>),
    /// Из чего и есть ли глушитель.
    Shot(Option<Item>, bool),
    /// Магазин, затвор: насколько выше обычного щёлкает.
    Click(f32),
    /// Патрон в ружьё и передёрнутое цевьё.
    Shell,
    Pump,
    Rung(f32),
}
/// Сколько длится бросок.
const TOSS: f32 = 0.42;

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut binds: ResMut<Assets<SkinnedMeshInverseBindposes>>, skin: Res<ModelSkin>) {
    let look = MeshMaterial3d(skin.0.clone());
    let hand = commands.spawn((Hand, Transform::default(), Visibility::default())).id();
    let mut made: Vec<(Entity, Handle<Mesh>)> = vec![];
    // Телефону хватает сетки пореже.
    let fine = if crate::canvas::phone() { 0.0048 } else { 0.0030 };
    let (palms, [fore, upper]) = std::thread::scope(|s| {
        let palms = [0, 1].map(|k| s.spawn(move || palms::mesh(k, palms::Look { skin: SKIN, glove: true, bare: true }, fine)));
        let arms = [s.spawn(|| fore_model().mesh()), s.spawn(|| upper_model().mesh())];
        (palms.map(|j| j.join().expect("лепка кисти")), arms.map(|j| meshes.add(j.join().expect("лепка руки"))))
    });
    for (k, mesh) in palms.into_iter().enumerate() {
        let joints: Vec<Entity> = (0..palms::BONES).map(|n| commands.spawn((Bone(k, n), Transform::default(), Visibility::default(), ChildOf(hand))).id()).collect();
        let e = commands.spawn((Palm(k), SkinnedMesh { inverse_bindposes: binds.add(SkinnedMeshInverseBindposes::from(palms::rest_bones(k))), joints }, NoFrustumCulling)).id();
        made.push((e, meshes.add(mesh)));
        made.push((commands.spawn(Fore(k)).id(), fore.clone()));
        made.push((commands.spawn(Upper(k)).id(), upper.clone()));
    }
    for i in ALL_ITEMS {
        let Some(p) = parts(i) else { continue };
        for part in PARTS {
            let own: Vec<Block> = p.iter().filter(|b| b.part == part as u8).copied().collect();
            if !own.is_empty() {
                made.push((commands.spawn(Held(i, part)).id(), meshes.add(solid(&own).mesh())));
            }
        }
    }
    let cord = [Block::new([0.0, 0.0, -0.5], [0.0035, 0.0035, 1.0], Ink::new([0.5, 0.48, 0.42], Stuff::Cloth)).tube(2)];
    for (bit, blocks) in [(Bit::Muffler, muffler()), (Bit::Shell, round(Item::Shotgun)), (Bit::Bullet, round(Item::Revolver)), (Bit::Arrow, flying()), (Bit::Cord(false), cord.to_vec()), (Bit::Cord(true), cord.to_vec())] {
        made.push((commands.spawn(bit).id(), meshes.add(model(&blocks))));
    }
    for (thing, blocks) in usage::models() {
        made.push((commands.spawn(Good(thing)).id(), meshes.add(model(&blocks))));
    }
    for (e, mesh) in made {
        commands.entity(e).insert((Own, Mesh3d(mesh), look.clone(), MeshTag::default(), NotShadowCaster, Transform::default(), Visibility::Hidden, ChildOf(hand)));
    }
}
/// Руки висят на камере: её заводит `player`.
fn attach(mut commands: Commands, hand: Single<Entity, With<Hand>>, eye: Single<Entity, With<Eye>>) {
    commands.entity(*hand).insert(ChildOf(*eye));
}


/// Что где стоит в этом кадре.
struct Scene {
    tool: Transform,
    tool_on: bool,
    /// Кисть и чем она ведётся: сменилось — переход, а не скачок.
    hands: [(Fist, u32); 2],
    shoulders: [Vec3; 2],
    poles: [Vec3; 2],
    slide: Transform,
    slide_on: bool,
    bare: bool,
    mag: Option<Vec3>,
    round: Option<(Bit, Vec3)>,
    muffled: bool,
    /// Лук: натяжение.
    draw: Option<f32>,
    goods: Vec<(Thing, Transform)>,
    /// Нож проворачивается в пальцах, кисть при этом на месте.
    flip: Transform,
}

/// Чем ведётся кисть, к номеру прибавляется предмет.
const PARKED: u32 = 0;
const GRIPS: u32 = 1000;
const RELOADS: u32 = 2000;
const USES: u32 = 3000;
const TOSSES: u32 = 4000;
const SWINGS: u32 = 5000;

/// Сколько секунд прежнее оружие опускают и новое поднимают.
const LEAVE: f32 = 0.13;
const COME: f32 = 0.36;

/// Во сколько раз приближает взгляд поднятое к глазам оружие.
pub fn zoom(i: Option<Item>) -> f32 {
    match i {
        Some(Item::Carbine | Item::Crossbow) => 1.45,
        Some(Item::Rifle | Item::MachineGun) => 1.35,
        Some(Item::Shotgun | Item::SportBow | Item::CompoundBow) => 1.25,
        _ => 1.18,
    }
}

fn hand(
    s: Res<Session>,
    (rig, film, news): (Res<Rig>, Res<crate::finale::Film>, Res<News>),
    c: Res<Controls>,
    time: Res<Time>,
    mut m: ResMut<Moves>,
    eye: Single<&Transform, (With<Eye>, Without<Own>)>,
    mut own: Query<(&mut Transform, &mut Visibility, (Option<&Held>, Option<&Palm>, Option<&Fore>, Option<&Upper>, Option<&Bit>, Option<&Good>)), With<Own>>,
    mut bones: Query<(&mut Transform, &Bone), (Without<Own>, Without<Eye>)>,
) {
    let (me, now) = (&s.now().people[s.me()], &s.now().me);
    let m = &mut *m;
    let dt = time.delta_secs();
    let still = m.still.is_some();
    let p = Vec3::from(me.p);
    m.noise.clear();

    // Удар: начало видно по замаху, касание — по тому, что замах кончился.
    let blow = now.blow.unwrap_or(0.0);
    let struck = blow > m.blow + 0.02;
    // Смена оружия тоже занимает руки на миг, но это не выстрел.
    let same = m.weapon == me.weapon;
    m.weapon = me.weapon;
    // Выстрел виден по тому, что перезарядка снова выросла.
    let fired = same && me.weapon.is_some_and(|w| !melee(w)) && now.blow.is_none() && me.swing > m.last + 0.02 && !now.jammed;
    (m.blow, m.last) = (blow, me.swing);

    // Смена оружия: прежнее уходит вниз, новое поднимается. Удар и выстрел ждать не заставляют.
    m.drawn += dt;
    let carry = if me.weapon.is_none() { now.quick.get(now.hand as usize).and_then(|q| Some(q.as_ref()?.item)).filter(|i| usage::carry(*i).is_some()) } else { None };
    if m.shown == me.weapon && m.carry == carry {
        m.leave = None;
    } else {
        let t = m.leave.map_or(0.0, |t| t + dt);
        m.leave = Some(t);
        if t >= LEAVE || still || struck || fired || m.low.x > 0.8 || m.feet.is_nan() {
            // С чем вошёл в партию, то уже в руках.
            if let (Some(_), Some(i)) = (m.shown, me.weapon) {
                m.noise.push(Cue::Draw(i));
            }
            (m.shown, m.leave, m.drawn, m.swing, m.shot) = (me.weapon, None, 0.0, None, 9.0);
            m.carry = carry;
            m.load = Soft::default();
            m.pass.forget();
            m.wrists.iter_mut().for_each(Blend::forget);
        }
    }
    let held = m.shown;
    let gun = held.filter(|w| !melee(*w));
    // Пока прежнее уходит, про новое оно ничего не показывает.
    let mine = m.leave.is_none();

    if struck && mine {
        // Насколько дальше последний раз били: удары чередуются, а после паузы начинают с первого.
        m.count = if m.swing.is_some_and(|w| w.t < w.full + 0.7) { m.count + 1 } else { 0 };
        let all = strikes(held).len();
        // Того, кто не ждёт удара, колют: выпад точнее и тише.
        let calm = matches!(s.touch(c.yaw, c.pitch), Some(Touch::Body(i, ..)) if s.now().body(i as u32).is_some_and(|b| !b.hunting && !b.searching));
        let way = if held == Some(Item::Knife) && calm { 2 } else { m.count % all };
        m.noise.push(Cue::Swing(held));
        m.swing = Some(Swing { lead: blow, full: me.swing.max(blow + 0.15), way, far: 0.0, ..default() });
    }
    let fired = fired && mine;
    m.fired = fired && gun.is_some_and(|i| i != Item::Crossbow);
    if held == Some(Item::Shotgun) && (m.shot..m.shot + dt).contains(&0.13) {
        m.noise.push(Cue::Pump);
    }
    m.shot += dt;
    m.kick.step(gun.map_or(18.0, |i| recoil(i).rate), dt);
    m.twist.step(gun.map_or(18.0, |i| recoil(i).rate * 0.8), dt);
    m.climb.chase(0.0, 7.0, dt);
    m.head.step(15.0, dt);
    m.brass = None;
    if let Some(i) = gun.filter(|_| fired) {
        let r = recoil(i);
        m.shot = 0.0;
        if m.fired {
            m.noise.push(Cue::Shot(held, now.muffled));
        }
        // Ствол уводит вбок не туда-сюда каждым выстрелом, а плавно плавает.
        m.rounds = m.rounds.wrapping_add(1);
        let n = m.rounds as f32;
        m.turn = (m.turn * 0.5 + 0.75 * (n * 1.27).sin() * (n * 0.41 + 0.8).cos()).clamp(-1.0, 1.0);
        // У глаз приклад упёрт в плечо: ствол почти не задирает, оружие только отходит назад.
        let calm = 1.0 - 0.72 * m.aim;
        m.kick.push(Vec3::new(0.004 * m.turn * calm, r.back * 0.08 * calm, r.back * (1.0 - 0.45 * m.aim)), r.rate);
        m.twist.push(Vec3::new(r.rise, 0.18 * r.rise * m.turn, -0.35 * r.rise * m.turn) * calm, r.rate * 0.8);
        m.climb.x += r.rise * 0.22 * calm;
        m.head.push(Vec3::new(r.head, r.head * 0.25 * m.turn, r.head * 0.7 * m.turn), 15.0);
    }
    if let Some((n, t)) = m.still {
        // Снимок: всё остановлено на этой секунде.
        let w = s.arm(held);
        if let Some(i) = gun {
            let r = recoil(i);
            (m.shot, m.kick, m.twist, m.head) = (t, default(), default(), default());
            m.kick.push(Vec3::new(0.004, r.back * 0.08, r.back), r.rate);
            m.twist.push(Vec3::new(r.rise, 0.18 * r.rise, -0.35 * r.rise), r.rate * 0.8);
            m.head.push(Vec3::new(r.head, r.head * 0.25, r.head * 0.7), 15.0);
            m.kick.step(r.rate, t);
            m.twist.step(r.rate * 0.8, t);
            m.head.step(15.0, t);
            m.fired = t < 0.05 && i != Item::Crossbow;
        } else {
            m.swing = Some(Swing { t, lead: w.lead, full: w.cooldown, way: n % strikes(held).len(), ..default() });
        }
        m.drawn = 9.0;
    }
    if let Some(w) = &mut m.swing {
        w.t += if still { 0.0 } else { dt };
        // Пока оружие летит, цель может сдвинуться: рука идёт туда, где она сейчас.
        if !w.landed {
            let reach = s.arm(held.filter(|i| melee(*i))).reach;
            let (met, far) = match s.touch(c.yaw, c.pitch) {
                Some(Touch::Body(_, d, _)) => (Met::Body, d - 0.24),
                Some(Touch::Block(_, d)) => (Met::Wall, d),
                _ => (Met::Air, reach - 0.24),
            };
            // Мимо бьют не на вытянутой руке: иначе рукав закрывает клинок.
            let far = -(far - length(held)).clamp(0.42, if met == Met::Air { 0.74 } else { 1.0 });
            // Прицел прошёл мимо тела — рука не дёргается к новой дальности, а доходит до неё.
            w.far = if w.far == 0.0 { far } else { w.far + (far - w.far) * (1.0 - (-28.0 * dt).exp()) };
            w.met = met;
            if w.t >= w.lead {
                w.landed = true;
                let side = if w.way % 2 == 0 { 1.0 } else { -1.0 };
                let heavy = stuck(held) * 0.12;
                m.head.push(match met {
                    Met::Air => Vec3::new(-0.25, 0.0, 0.35 * side) * heavy,
                    Met::Body => Vec3::new(-1.0, 0.25 * side, 0.9 * side) * heavy,
                    Met::Wall => Vec3::new(0.9, -0.4 * side, -side) * heavy,
                }, 15.0);
            }
        }
        if w.t > w.full + 0.8 {
            m.swing = None;
        }
    }
    let striking = m.swing.filter(|w| w.t < w.over(held));
    if news.0.iter().any(|f| f.0 == Fx::Swing && Vec3::from(f.1).distance_squared(p) < 0.3) && m.swing.is_none() && now.blow.is_none() {
        (m.toss, m.right) = (0.0, m.carry.is_some_and(usage::thrown));
    }
    m.toss += dt;
    // Бросил правой — следующую такую же вещь достаёт снизу.
    if m.right && m.carry.is_some() && (m.toss - dt..m.toss).contains(&TOSS) {
        m.drawn = 0.0;
    }

    // Дело. Партия шагает 30 раз в секунду, а руки идут каждый кадр: долю считаем сами и только сверяем с ней.
    let job = now.job.filter(|_| mine || !matches!(now.job, Some(Job::Reload)));
    let real = now.act.as_ref().map_or(0.0, |a| a.1.clamp(0.0, 1.0));
    let need = now.need.max(0.1);
    let slack = 1.6 / 30.0 / need;
    if job != m.job || real + 0.1 < m.done {
        (m.job, m.done, m.was) = (job, real, real);
    } else {
        m.was = m.done;
        m.done = (m.done + dt / need).clamp(real, real + slack).max(m.done.min(real + slack)).min(1.0);
    }
    let done = m.done;
    let reloading = gun.filter(|_| job == Some(Job::Reload));
    if let Some(i) = reloading {
        // Каждому движению свой щелчок: магазин вышел, сел, затвор лёг на место.
        let beats: &[(f32, f32)] = match i {
            _ if now.jammed => &[(0.38, 0.85), (0.46, 1.0), (0.72, 0.85), (0.80, 1.0)],
            Item::Shotgun | Item::Sawnoff | Item::Revolver => &[(0.60, 0.8)],
            Item::Crossbow => &[(0.50, 0.6), (0.92, 1.1)],
            _ => &[(0.17, 0.95), (0.67, 0.68), (0.89, 0.85), (0.915, 1.05)],
        };
        for (_, speed) in beats.iter().filter(|b| m.was < b.0 && done >= b.0) {
            m.noise.push(if matches!(i, Item::Shotgun | Item::Sawnoff | Item::Revolver) && !now.jammed { Cue::Shell } else { Cue::Click(*speed) });
        }
    }
    let using = if let Some(Job::Use(i)) = job { Some(i) } else { None };
    let vault = job == Some(Job::Vault);
    let on = |b: bool| if b { 1.0 } else { 0.0 };
    m.load.chase(on(reloading.is_some()), 20.0, dt);
    m.low.chase(on(job.is_some() && reloading.is_none()), 17.0, dt);
    m.vault.chase(on(vault), 24.0, dt);
    m.run.chase(on(me.running && me.moving && striking.is_none() && m.shot > 0.5), 13.0, dt);
    // Прицел: ровный ход за столько же секунд, сколько его поднимает партия, сглаженный на краях.
    let up = mine && now.sight > 0.0 && (now.sight >= m.sight || now.sight == 1.0);
    m.sight = now.sight;
    m.raise = (m.raise + if up { dt / s.arm(held).raise.max(0.05) } else { -dt / 0.2 }).clamp(0.0, 1.0);
    m.aim = if gun.is_some() { soft(m.raise) } else { 0.0 };
    let aim = m.aim;
    m.draw.chase(now.draw, if now.draw < m.draw.x { 70.0 } else { 30.0 }, dt);
    let drawn = m.draw.x.clamp(0.0, 1.0);

    // Руки отстают от скорости поворота и догоняют взгляд. Мышь шлёт поворот неровно, пружина это сглаживает.
    let look = Vec2::new(c.yaw, c.pitch);
    let turn = Vec2::new((look.x - m.look.x + PI).rem_euclid(TAU) - PI, look.y - m.look.y);
    let first = m.feet.is_nan();
    m.look = look;
    let speed = if dt > 0.0 && !first { (turn / dt * 0.030).clamp(Vec2::splat(-0.11), Vec2::splat(0.11)) } else { Vec2::ZERO };
    m.lag.chase(speed.extend(0.0), 15.0, dt);
    let lag = m.lag.at.truncate() * (1.0 - 0.75 * aim);
    // В падении руки всплывают, на земле приседают.
    let fall = if dt > 0.0 && !first { ((p.y - m.feet) / dt).clamp(-7.0, 5.0) } else { 0.0 };
    m.feet = p.y;
    m.heave.chase(Vec3::Y * fall * -0.010, 11.0, dt);

    // Лестница: каждая рука держится за свою перекладину, когда та уходит, тянется к следующей.
    let ahead = eye.rotation * Vec3::NEG_Z;
    let ladder = climb(s.world(), p, ahead).filter(|_| !me.down && me.fallen.is_none());
    for k in 0..2 {
        let fights = k == 1 && (striking.is_some() || m.shot < 0.6 || now.draw > 0.0);
        let to = on(ladder.is_some() && !fights);
        if ladder.is_some() && m.hang[k].x < 0.02 {
            // Первый раз берётся за то, что перед грудью; руки идут через две перекладины, в очередь.
            let n = if m.hang[1 - k].x > 0.02 { m.reach[1 - k].n + if m.reach[1 - k].n as f32 * RUNG.0 + RUNG.1 > eye.translation.y { -2 } else { 2 } } else { ((eye.translation.y + 0.2 - RUNG.1) / RUNG.0).round() as i32 };
            m.reach[k] = Reach { n, from: Vec3::ZERO, t: 1.0 };
        }
        if let Some(l) = ladder {
            let r = &mut m.reach[k];
            let y = l.grip(k, r.n).y - eye.translation.y;
            let next = if y < -0.44 { 4 } else if y > 0.62 { -4 } else { 0 };
            if next != 0 && r.t >= 1.0 {
                (r.from, r.t) = (l.grip(k, r.n), 0.0);
                r.n += next;
            }
            if r.t < 1.0 {
                r.t += dt / 0.17;
                if r.t >= 1.0 {
                    m.noise.push(Cue::Rung(if k == 0 { 1.0 } else { 1.08 }));
                }
            }
        }
        m.hang[k].chase(to, 22.0, dt);
    }
    let hang = m.hang.map(|h| h.x.clamp(0.0, 1.0));

    // Общее положение: покой, шаг, дыхание, бег, отставание от взгляда.
    let rest = rest(held);
    // Шаг — половина оборота; руки чуть запаздывают за ногами.
    let step = rig.time - 0.45;
    let walk = rig.bob * (1.0 - 0.8 * aim);
    let bob = Vec3::new(step.sin() * 0.013, -(step * 2.0).cos() * 0.0065, 0.0) * walk;
    let t = time.elapsed_secs();
    let breath = Vec3::new((t * 0.8).sin() * 0.0016, (t * 1.5).sin() * 0.0028, 0.0) * (1.0 - 0.7 * aim);
    let run = m.run.x;
    let run = Transform::from_translation(Vec3::new(-0.03, -0.075, 0.05) * run + Vec3::new(step.sin() * 0.030, -(step * 2.0).cos() * 0.014, 0.0) * run).with_rotation(Quat::from_euler(EulerRot::YXZ, (0.55 + 0.05 * step.sin()) * run, -0.28 * run, (0.25 + 0.05 * step.sin()) * run));
    let sway = Quat::from_euler(EulerRot::YXZ, -lag.x * 0.8 + step.sin() * 0.008 * walk, -lag.y * 0.8 - (step * 2.0).cos() * 0.006 * walk, lag.x * 0.6 + step.sin() * 0.016 * walk);
    // Смена оружия: вниз с ускорением, вверх с небольшим перелётом.
    let rise = (m.drawn / COME).clamp(0.0, 1.0);
    let hide = m.leave.map_or((1.0 - rise).powi(2) * (1.0 - 1.5 * rise), |t| (t / LEAVE).clamp(0.0, 1.0).powi(2));
    let low = m.low.x.max(if hang[1] > 0.5 { hang[0] } else { 0.0 });
    let base = Transform {
        translation: bob + breath + run.translation + m.heave.at + Vec3::new(lag.x * 0.14, -lag.y * 0.12, 0.0) + Vec3::NEG_Y * 0.42 * low + Vec3::new(0.03, -0.42, 0.07) * hide,
        rotation: sway * run.rotation * Quat::from_rotation_x(-0.7 * low) * Quat::from_euler(EulerRot::YXZ, 0.25 * hide, -0.75 * hide, -0.30 * hide),
        scale: Vec3::ONE,
    };
    // Поворот идёт вокруг самого оружия, а не вокруг глаз.
    let around = |t: Transform| Transform { translation: t.translation + base.translation, rotation: base.rotation * t.rotation, scale: Vec3::ONE };

    let tag = held.map_or(0, |i| i as u32 + 1);
    let (tool, lead) = if let Some(i) = gun {
        let l = m.load.x.clamp(0.0, 1.0);
        // К глазам оружие идёт дугой снизу.
        let to = aimed(i);
        let ready = Transform::from_translation(rest.translation.lerp(to.translation, aim) - Vec3::Y * 0.022 * (aim * PI).sin()).with_rotation(rest.rotation.slerp(to.rotation, aim));
        let moved = reloading.filter(|_| !now.jammed).and_then(|i| usage::handling(i, done));
        let (yaw, pitch, roll) = match i {
            Item::Pistol | Item::Pistol45 => (0.30, 0.34, 0.50),
            Item::Revolver => (0.10, 0.50, 0.30),
            Item::Shotgun => (0.16, 0.36, 0.62),
            Item::Sawnoff => (0.20, -0.10, 0.22),
            Item::Crossbow => (0.10, -0.42, 0.10),
            _ => (0.30, 0.34, 0.46),
        };
        let t = if let Some(h) = moved {
            Transform { translation: ready.translation + h.translation, rotation: h.rotation * ready.rotation, scale: Vec3::ONE }
        } else {
            // Патрон вошёл, тетиву тянут, затвор дёргают: оружие отвечает на каждое усилие.
            let push = match i {
                _ if reloading.is_none() => Vec3::ZERO,
                _ if now.jammed => Vec3::new(0.0, 0.004, 0.030) * bump(done, 0.22, 0.38, 0.46).max(bump(done, 0.54, 0.72, 0.80)),
                Item::Crossbow => Vec3::new(0.0, -0.030, 0.034) * bump(done, 0.12, 0.48, 0.60) + Vec3::Y * 0.010 * bump(done, 0.86, 0.92, 1.0),
                _ => Vec3::new(0.008, 0.020, -0.012) * bump(done, 0.48, 0.61, 0.85) - Vec3::Y * 0.010 * bump(done, 0.0, 0.25, 0.5),
            };
            let load = Quat::from_euler(EulerRot::YXZ, yaw * l, (pitch + push.z * 2.5 + push.y * 3.0) * l, roll * l);
            Transform { translation: ready.translation + (if matches!(i, Item::Shotgun | Item::Sawnoff | Item::Revolver) { Vec3::new(-0.07, 0.065, 0.0) } else { Vec3::new(-0.05, 0.035, 0.03) }) * l + push, rotation: load * ready.rotation, scale: Vec3::ONE }
        };
        let t = Transform { translation: t.translation + Vec3::new(0.03, 0.04, -0.06) * drawn * (1.0 - aim) + Vec3::Z * 0.02 * drawn * aim, rotation: Quat::from_rotation_z(0.30 * drawn * (1.0 - aim)) * t.rotation, scale: Vec3::ONE };
        // Перезарядка и удар прикладом — отдельные движения.
        let id = tag + if striking.is_some() { SWINGS + 100 * (m.count as u32 % 50) } else if moved.is_some() { RELOADS } else { GRIPS };
        (striking.map_or(t, |w| w.place(held, rest)), id)
    } else {
        let t = striking.filter(|_| held.is_some()).map_or(rest, |w| w.place(held, rest));
        (t, tag + if striking.is_some() { SWINGS + 100 * (m.count as u32 % 50) } else { GRIPS })
    };
    // К касанию переход уже кончился: удар приходится точно туда, куда бьют.
    let quick = striking.map_or(0.20, |w| (w.lead * 0.85).min(0.16));
    let mut tool = if still { tool } else { m.pass.ease(lead, tool, quick, dt) };
    if gun.is_some() {
        tool.translation += m.kick.at;
        let climb = m.climb.x;
        tool.rotation = Quat::from_euler(EulerRot::YXZ, m.twist.at.y, m.twist.at.x + climb, m.twist.at.z) * tool.rotation;
    }
    let mut tool = around(tool);
    if let Some(i) = held.filter(|i| melee(*i) || striking.is_some()) {
        tool = relax(i, tool);
    }
    m.tool = tool;

    // Вещь в правой руке, пока рука свободна: за делом, броском и на лестнице её убирают.
    let mut bring = None;
    let mut look = Scene { tool, tool_on: held.is_some() && hang[1] < 0.8 && m.low.x < 0.93, hands: [0, 1].map(|k| (parked(k), PARKED)), shoulders: [0, 1].map(|k| Vec3::new(SHOULDER.x * sign(k), SHOULDER.y, SHOULDER.z)), poles: [0, 1].map(|k| Vec3::new(POLE.x * sign(k), POLE.y, POLE.z)), slide: Transform::IDENTITY, slide_on: true, bare: false, mag: Some(Vec3::ZERO), round: None, muffled: mine && now.muffled, draw: None, goods: vec![], flip: Transform::IDENTITY };
    match held {
        None if striking.is_none() && let Some((i, (f, t, lid))) = m.carry.and_then(|i| Some((i, usage::carry(i)?))) => {
            // Наклоняется вокруг самой вещи, как и оружие.
            let c = f.at;
            let around = |p: Vec3| c + base.translation + base.rotation * (p - c);
            let f = Fist { at: around(f.at), turn: base.rotation * f.turn, ..f };
            let body = Transform { translation: around(t.translation), rotation: base.rotation * t.rotation, ..t };
            look.hands[1] = (f, GRIPS + 500 + i as u32);
            // Где вещь относительно кисти: дальше она идёт за кистью.
            let free = m.low.x < 0.6 && hang[1] < 0.5 && !(m.right && m.toss < TOSS);
            bring = free.then(|| (i, lid, Transform::from_translation(f.at).with_rotation(f.turn).to_matrix().inverse() * body.to_matrix()));
        }
        None => {
            // Кулаки: каждая рука сама по себе, бьёт то одна, то другая.
            let guard = |k: usize| Transform::from_xyz(rest.translation.x * sign(k), rest.translation.y - 0.015 * (1.0 - sign(k)), rest.translation.z + 0.02 * (1.0 - sign(k))).with_rotation(pose([-0.12 * sign(k), 0.42, -0.9], [0.45 * sign(k), -0.85, -0.3]));
            for k in 0..2 {
                let hits = striking.filter(|w| (w.way == 0) == (k == 0));
                // Пока одна рука бьёт, другая прикрывает лицо.
                let cover = striking.filter(|_| hits.is_none()).map_or(0.0, |w| (w.t / w.over(None) * PI).sin().max(0.0));
                let mut t = hits.map_or(guard(k), |w| w.place(held, guard(k)));
                t.translation += Vec3::new(-0.03 * sign(k), 0.04, 0.03) * cover;
                let t = around(t);
                let thumb = t.rotation * Vec3::Y;
                look.hands[k] = (Fist::new(t.translation, t.rotation * Vec3::NEG_Z, thumb, FIST), if hits.is_some() { SWINGS + m.count as u32 % 50 } else { GRIPS });
            }
        }
        Some(i) => {
            for (k, g) in grips(i).into_iter().enumerate() {
                if let Some(mut g) = g {
                    if k == 1 {
                        g.at += clear(i) * aim * (1.0 - m.load.x.clamp(0.0, 1.0));
                        // Палец ложится на спуск, только когда целятся или стреляют.
                        if gun.is_some() && !bow(i) && reloading.is_none() && (aim > 0.4 || m.shot < 1.2) {
                            let pull = (1.0 - m.shot / 0.12).clamp(0.0, 1.0) * 0.22;
                            g.pose = g.pose.with_index([TRIGGER[0], TRIGGER[1] + pull, TRIGGER[2] + pull * 0.5, TRIGGER[3]]);
                        }
                    }
                    let f = g.on(&tool);
                    let near = elbow(look.shoulders[k], f.at + f.turn * (WRIST - palm(k)), look.poles[k]).0;
                    look.hands[k] = (f.ease(near, play(i)), GRIPS + tag);
                }
            }
            let empty = mine && matches!(now.ammo, Some((Some(0), _)));
            let jammed = mine && now.jammed;
            match i {
                Item::Knife | Item::Machete | Item::Crowbar => {
                    // Свободная левая в замахе идёт навстречу, для равновесия.
                    if let Some(w) = striking {
                        let x = (w.t / w.over(held) * PI).sin().max(0.0);
                        let at = Vec3::new(-0.27, -0.46 + 0.20 * x, -0.40);
                        look.hands[0] = (Fist::new(at + base.translation, Vec3::new(0.35, 0.55, -0.75), Vec3::new(0.7, 0.6, 0.2), LOOSE), SWINGS);
                    }
                }
                _ if bow(i) => {
                    let has = matches!(now.ammo, Some((_, n)) if n > 0);
                    look.draw = Some(drawn);
                    look.slide_on = false;
                    // Правая тянет тетиву к щеке; стрелы нет — опущена.
                    let nock = Vec3::new(0.0, 0.0, 0.09 + 0.30 * drawn);
                    let back = grips(i)[1].map(|g| Fist { at: Vec3::new(0.012, 0.0, 0.01) + nock, ..g }.on(&tool));
                    let idle = Fist::new(Vec3::new(0.30, -0.40, -0.36) + base.translation, Vec3::new(-0.3, 0.5, -0.8), Vec3::new(-0.7, 0.6, 0.0), LOOSE);
                    let busy = has && m.shot > 0.35;
                    look.hands[1] = if let Some(b) = back.filter(|_| busy) { (b, GRIPS + tag) } else { (idle, GRIPS) };
                    look.round = busy.then_some((Bit::Arrow, Vec3::new(0.0, 0.006, -0.28 + 0.30 * drawn)));
                }
                _ => {
                    let l = reloading.map(|i| loading(i, done, jammed));
                    let loads = l.is_some();
                    let mut slide = cycle(i, m.shot);
                    // Последний патрон: затвор остаётся позади.
                    if matches!(i, Item::Pistol | Item::Pistol45 | Item::Carbine) && empty && !jammed {
                        slide = 1.0;
                    }
                    if jammed {
                        slide = 0.45;
                    }
                    let ready = !empty;
                    (look.slide_on, look.bare) = (true, false);
                    if i == Item::Crossbow {
                        (look.slide_on, look.bare) = (ready, !ready);
                        look.mag = ready.then_some(Vec3::ZERO);
                    }
                    if let Some(l) = l {
                        look.hands[0] = (l.left.on(&tool), RELOADS + tag);
                        if let Some(r) = l.right {
                            look.hands[1].0 = r.on(&tool);
                        }
                        slide = if done > 0.78 || jammed || i == Item::Shotgun { l.slide } else { slide.max(l.slide) };
                        look.mag = l.mag;
                        look.round = l.round.map(|r| (if i == Item::Revolver { Bit::Bullet } else { Bit::Shell }, r));
                        if i == Item::Crossbow {
                            (look.slide_on, look.bare) = (l.slide > 0.9, l.slide <= 0.9);
                        }
                    }
                    let open = m.load.x.clamp(0.0, 1.0);
                    look.slide = match i {
                        // Барабан проворачивается к следующей каморе, при зарядке откинут влево.
                        Item::Revolver => {
                            let spin = Quat::from_rotation_z(TAU / 6.0 * (1.0 - soft(m.shot / 0.18)));
                            let axis = Vec3::new(0.0, 0.079, 0.0);
                            Transform::from_translation(axis - spin * axis + Vec3::new(-0.044, -0.004, 0.0) * open).with_rotation(spin)
                        }
                        Item::Sawnoff => {
                            let hinge = Vec3::new(0.0, 0.052, -0.095);
                            let q = Quat::from_rotation_x(-0.62 * open);
                            Transform::from_translation(hinge - q * hinge).with_rotation(q)
                        }
                        Item::Crossbow => Transform::IDENTITY,
                        _ => Transform::from_xyz(0.0, 0.0, travel(i) * slide),
                    };
                    if i == Item::Shotgun && !loads {
                        // Цевьё ходит вместе с рукой.
                        if let Some(g) = grips(i)[0] {
                            look.hands[0].0 = Fist { at: g.at + Vec3::Z * travel(i) * slide, ..g }.on(&tool);
                        }
                    }
                    // Дробовик выбрасывает гильзу, когда цевьё дошло назад, остальные — сразу.
                    let out = if i == Item::Shotgun { (m.shot - dt..m.shot).contains(&0.2) } else { fired || still && m.fired };
                    if out && let Some((at, size)) = port(i) {
                        let world = |v: Vec3| eye.transform_point(tool.transform_point(v));
                        let way = eye.rotation * tool.rotation * Vec3::new(1.6 + 0.5 * m.turn, 1.3, 0.35);
                        m.brass = Some((world(at), way, size));
                    }
                    m.muzzle = eye.transform_point(tool.transform_point(muzzle(i) + if now.muffled { Vec3::NEG_Z * 0.155 } else { Vec3::ZERO }));
                }
            }
        }
    }
    // Нож достают с переворотом в пальцах.
    if held == Some(Item::Knife) && m.drawn < 0.46 && striking.is_none() {
        let x = part(m.drawn, 0.06, 0.46);
        let (q, grip) = (Quat::from_rotation_x(TAU * (1.0 - x)), Vec3::new(0.0, 0.031, -0.035));
        look.flip = Transform::from_translation(grip - q * grip).with_rotation(q);
        look.hands[1].0.pose = look.hands[1].0.pose.mix(Pose::curl(LOOSE), 0.6 * (x * PI).sin());
    }
    // Бросок: левой, а то, что держат в правой, — правой. Из-за плеча вперёд и вниз.
    if m.toss < TOSS {
        let x = m.toss / TOSS;
        let at = track(x, &[(0.0, Vec3::new(-0.24, 0.02, -0.16)), (0.30, Vec3::new(-0.10, 0.02, -0.70)), (0.60, Vec3::new(-0.02, -0.26, -0.62)), (1.0, Vec3::new(-0.24, -0.50, -0.36))]);
        let (k, flip) = if m.right { (1, Vec3::new(-1.0, 1.0, 1.0)) } else { (0, Vec3::ONE) };
        look.hands[k] = (Fist::new(at * flip, Vec3::new(0.05, 0.75 - 1.5 * x, -0.8) * flip, Vec3::new(0.95, 0.2, 0.0) * flip, if x < 0.2 { HOLD } else { OPEN }), TOSSES);
    }
    // Еда, питьё, лечение: оружие опущено, обе руки заняты вещью.
    let mut nod = 0.0;
    // Вещь в руке сначала уходит вниз, как оружие, и только потом начинается дело.
    if let Some(i) = using.filter(|_| bring.is_none()) {
        let (shoulder, pole) = (look.shoulders[0], look.poles[0]);
        let arm = |f: Fist| {
            let wrist = f.at + f.turn * (WRIST - palm(0));
            (wrist, elbow(shoulder, wrist, pole).0)
        };
        let show = usage::play(i, done * need, need, arm);
        let shift = bob + breath + m.heave.at + Vec3::new(lag.x * 0.10, -lag.y * 0.08, 0.0);
        for (k, h) in show.hands.into_iter().enumerate() {
            look.hands[k] = h.map_or((parked(k), PARKED), |h| (Fist { at: h.at + shift, ..h }, USES + i as u32));
        }
        look.goods = show.things.into_iter().map(|(g, t)| (g, Transform { translation: t.translation + shift, ..t })).collect();
        nod = show.nod;
    }
    m.nod += (nod - m.nod) * (1.0 - (-14.0 * dt).exp());
    // Переходы: рука не перескакивает от одного дела к другому. Пальцы сжимаются тоже не разом.
    for k in 0..2 {
        let (f, id) = look.hands[k];
        if !still && !first {
            let t = m.wrists[k].ease(id, Transform::from_translation(f.at).with_rotation(f.turn), if id >= SWINGS { quick } else { 0.18 }, dt);
            look.hands[k].0 = Fist { at: t.translation, turn: t.rotation, pose: Pose(std::array::from_fn(|n| m.fingers[k][n].chase(f.pose.0[n], 26.0, dt))) };
        }
    }
    // Перелезает: ладони ложатся на край и уходят вниз, пока тело поднимается.
    let over = m.vault.x.clamp(0.0, 1.0);
    if over > 0.03 {
        for k in 0..2 {
            let at = Vec3::new(0.21 * sign(k), track(done, &[(0.0, Vec3::Y * 0.05), (0.25, Vec3::Y * -0.06), (1.0, Vec3::Y * -0.62)]).y, -0.52);
            let f = Fist::new(at, Vec3::new(-0.12 * sign(k), 0.12, -1.0), Vec3::new(-sign(k), 0.05, 0.0), OPEN);
            look.hands[k].0 = look.hands[k].0.mix(f, over);
        }
    }
    // Лестница: из мира в оси камеры. Плечи поворачиваются к стене, а не за взглядом.
    let back = eye.rotation.inverse();
    let inside = |v: Vec3| back * (v - eye.translation);
    if let Some(l) = ladder {
        let side = l.wall.cross(Vec3::Y);
        for k in 0..2 {
            let w = hang[k];
            let r = m.reach[k];
            let to = l.grip(k, r.n);
            let x = soft(r.t);
            // В воздухе рука отходит от перекладин и раскрывается.
            let at = if r.t < 1.0 { r.from.lerp(to, x) - l.wall * 0.09 * (x * PI).sin() } else { to };
            let mut f = l.fist(k, at);
            f.at = inside(at);
            f.turn = back * f.turn;
            f.pose = f.pose.mix(Pose::curl(LOOSE), (r.t.clamp(0.0, 1.0) * PI).sin());
            look.hands[k].0 = look.hands[k].0.mix(f, w);
            let shoulder = back * (side * sign(k) * 0.20 + Vec3::Y * -0.27 - l.wall * 0.10);
            look.shoulders[k] = look.shoulders[k].lerp(shoulder, w);
            look.poles[k] = look.poles[k].lerp(back * (side * sign(k) * 0.7 - Vec3::Y * 0.8 - l.wall * 0.3), w);
        }
    }

    if let Some((i, lid, rel)) = bring.filter(|_| over < 0.3) {
        let f = look.hands[1].0;
        let t = Transform::from_matrix(Transform::from_translation(f.at).with_rotation(f.turn).to_matrix() * rel);
        look.goods.push((Thing::Body(i), t));
        if lid {
            look.goods.push((Thing::Lid(i), t));
        }
    }

    let alive = !me.down && me.fallen.is_none() && !film.on;
    let arms: [Option<(Fist, Vec3, Vec3, Vec3)>; 2] = std::array::from_fn(|k| {
        let f = look.hands[k].0;
        // Свободная кисть за краем экрана: рисовать её незачем.
        let idle = look.hands[k].1 == PARKED && f.at.y < -0.58;
        let wrist = f.at + f.turn * (WRIST - palm(k));
        let (e, sh) = elbow(look.shoulders[k], wrist, look.poles[k]);
        (alive && !idle).then_some((f, wrist, e, sh))
    });
    let cords = held.filter(|i| bow(*i)).map(|i| {
        let h = if i == Item::SportBow { 0.571 } else { 0.415 };
        let nock = look.tool.transform_point(Vec3::new(0.0, 0.0, 0.09 + 0.30 * look.draw.unwrap_or(0.0)));
        [false, true].map(|up| (nock, look.tool.transform_point(Vec3::new(0.0, if up { h } else { -h }, 0.088))))
    });
    let show = alive && look.tool_on;
    // Предплечье продолжает кисть без скрутки: излом только в запястье.
    let joints = [0, 1].map(|k| {
        arms[k].map(|(f, w, e, _)| {
            let bend = Quat::from_rotation_arc(Vec3::Y, f.turn.inverse() * (e - w).normalize_or(Vec3::Y));
            let root = Transform::from_translation(f.at - f.turn * palm(k)).with_rotation(f.turn);
            palms::skeleton(k, &f.pose, bend).map(|b| root * b)
        })
    });
    for (mut t, Bone(k, n)) in &mut bones {
        if let Some(j) = &joints[*k] {
            *t = j[*n];
        }
    }
    for (mut t, mut v, what) in &mut own {
        let to = match what {
            (Some(Held(i, part)), ..) if show && Some(*i) == held => match part {
                Part::Frame => Some(look.tool * look.flip),
                Part::Slide => look.slide_on.then(|| look.tool * look.slide),
                Part::Mag => look.mag.map(|d| look.tool * Transform::from_translation(d)),
                Part::Bare => look.bare.then_some(look.tool),
            },
            // Место кисти задают косточки, сама сетка только видна или нет.
            (_, Some(Palm(k)), ..) => arms[*k].map(|_| Transform::IDENTITY),
            (_, _, Some(Fore(k)), ..) => arms[*k].map(|(_, w, e, _)| Transform::from_translation(w).with_rotation(Quat::from_rotation_arc(Vec3::Z, (e - w).normalize_or(Vec3::Z)))),
            (_, _, _, Some(Upper(k)), ..) => arms[*k].map(|(_, _, e, s)| Transform::from_translation(e).with_rotation(Quat::from_rotation_arc(Vec3::Z, (s - e).normalize_or(Vec3::Z)))),
            (.., Some(bit), _) if show => match bit {
                Bit::Muffler => held.filter(|_| look.muffled).map(|i| look.tool * Transform::from_translation(muzzle(i))),
                Bit::Cord(up) => cords.map(|c| c[usize::from(*up)]).map(|(a, b)| Transform::from_translation(a).with_rotation(Quat::from_rotation_arc(Vec3::NEG_Z, (b - a).normalize())).with_scale(Vec3::new(1.0, 1.0, a.distance(b)))),
                _ => look.round.filter(|r| r.0 == *bit).map(|r| look.tool * Transform::from_translation(r.1)),
            },
            (.., Some(Good(g))) if alive => look.goods.iter().find(|x| x.0 == *g).map(|x| x.1),
            _ => None,
        };
        v.set_if_neq(if to.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        if let Some(to) = to {
            *t = to;
        }
    }
}

/// Под крышей руки темнеют вместе с комнатой.
fn shade(mut commands: Commands, s: Res<Session>, time: Res<Time>, mut m: ResMut<Moves>, all: Query<(Entity, &MeshTag), With<Own>>) {
    let to = sky_at(&s, Vec3::from(s.now().people[s.me()].p));
    m.sky += (to - m.sky) * (1.0 - (-5.0 * time.delta_secs()).exp());
    if m.sky == 0.0 || time.delta_secs() == 0.0 {
        m.sky = to;
    }
    let mark = tag(m.sky, 0.0, 0);
    for (e, _) in all.iter().filter(|a| *a.1 != mark) {
        commands.entity(e).insert(mark.clone());
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Moves>()
        .add_systems(Startup, setup)
        .add_systems(PostStartup, attach)
        .add_systems(OnEnter(Phase::Play), |mut m: ResMut<Moves>| *m = Moves { still: m.still, ..default() })
        .add_systems(Update, (hand.in_set(Placed), shade).chain().after(crate::player::camera).after(crate::effects::drain).run_if(in_state(Phase::Play)));
}
