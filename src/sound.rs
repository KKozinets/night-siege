//! Звуки партии. Все они — записи (`tape.rs`), код решает, какая прозвучит, откуда, как громко и что её глушит.
use crate::{
    Phase,
    echo::{Clip, RATE, Room, pack},
    effects::{News, metal},
    hands::{Cue, Moves},
    keeper,
    player::Eye,
    session::{Session, View, Walker, melee},
    settings::{Group, Settings},
    tape, voice,
};
use bevy::{
    audio::{AddAudioSource, AudioSinkPlayback, PlaybackMode, SpatialScale, Volume},
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, futures::check_ready},
    window::AppLifecycle,
};
use sim::{Breed, Item};
use std::{cell::Cell, f32::consts::TAU, sync::Arc};
use world::{B, Fx, Rng, World, cell};

/// Тише этого звук не запускаем: его всё равно закроет ветер.
const FAINT: f32 = 0.012;
/// Во сколько раз тише звук за каждой следующей стеной. Первая ещё и глушит верха.
const WALL: f32 = 0.55;
/// Во сколько раз свои шаги тише чужих: к своим человек не прислушивается.
const OWN: f32 = 0.85;
/// Сколько тел шагает каждое своим шагом. Остальных слышно общим топотом.
const FEET: usize = 9;
/// Сколько звуков идёт разом. Дальше тихие уже не запускаем: в толпе их не слышно, а процессор занят.
const VOICES: usize = 40;
/// Дальше этого выстрел слышен только раскатом.
const DISTANT: f32 = 75.0;

macro_rules! kinds {
    ($($(#[$doc:meta])* $id:ident $tape:literal $volume:literal $reach:literal $group:ident;)*) => {
        /// Все звуки: имя записи, громкость, на каком расстоянии в блоках он ещё в полную силу и ручка в настройках.
        /// Дальше звук гаснет с квадратом расстояния.
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        enum Kind { $($(#[$doc])* $id),* }
        const ALL: &[Kind] = &[$(Kind::$id),*];
        impl Kind {
            fn tape(self) -> &'static str { match self { $(Kind::$id => $tape),* } }
            fn level(self) -> (f32, f32) { match self { $(Kind::$id => ($volume, $reach)),* } }
            fn group(self) -> Group { match self { $(Kind::$id => Group::$group),* } }
        }
    };
}
kinds! {
    /// Кроссовки по асфальту, бетону, кирпичу.
    Step "step" 0.17 3.0 Steps;
    /// Ботинки и босая нога там же.
    Boot "boot" 0.20 3.5 Steps;
    Bare "bare" 0.12 2.5 Steps;
    Lino "lino" 0.16 3.0 Steps;
    Plank "plank" 0.18 3.5 Steps;
    Rug "rug" 0.10 2.5 Steps;
    Dirt "dirt" 0.14 3.0 Steps;
    /// Трава и листья под ногой: ложится поверх земли.
    Rustle "rustle" 0.10 3.0 Steps;
    Gravel "gravel" 0.16 4.0 Steps;
    Snow "snow" 0.14 3.0 Steps;
    Iron "iron" 0.17 5.0 Steps;
    Splash "splash" 0.17 4.0 Steps;
    /// Нога волочится.
    Drag "drag" 0.22 3.0 Horde;
    /// Свой голос: выдохся после бега.
    Pant "pant" 0.14 2.0 Steps;
    Hurt "hurt" 0.6 5.0 Things;
    Drink "drink" 0.35 3.0 Things;
    Groan "groan" 0.50 6.0 Horde;
    /// Хрип того, кто гонится, рык перед ударом и сиплое дыхание.
    Growl "growl" 0.60 7.0 Horde;
    Snarl "snarl" 0.75 6.0 Horde;
    Wheeze "wheeze" 0.34 4.0 Horde;
    /// Заметило добычу.
    Spotted "spotted" 0.90 18.0 Horde;
    Dying "dying" 0.60 6.0 Horde;
    Fall "fall" 0.60 5.0 Horde;
    Door "open" 0.45 6.0 Things;
    Shut "close" 0.55 6.0 Things;
    /// Железная дверь.
    Gate "gate" 0.60 9.0 Things;
    Glass "glass" 0.80 10.0 Things;
    /// Человек забивает или отрывает доску.
    Nail "nail" 0.60 7.0 Things;
    /// Тело бьётся в дерево и в железо.
    Pound "pound" 0.75 5.0 Horde;
    Clatter "clatter" 0.70 7.0 Horde;
    /// Дверь не выдержала: удар и щепки.
    Crash "crash" 0.90 8.0 Horde;
    Splinter "splinter" 0.55 7.0 Horde;
    Swing "swing" 0.35 3.0 Things;
    /// Удар по телу: сам удар и мокрое поверх него.
    Hit "hit" 0.70 6.0 Things;
    Gore "gore" 0.40 5.0 Things;
    /// Свист лезвия. По телу: укол, рубящий удар, хруст кости.
    Blade "blade" 0.32 3.0 Things;
    Stab "stab" 0.60 5.0 Things;
    Chop "chop" 0.70 6.0 Things;
    Crunch "crunch" 0.45 5.0 Things;
    /// Топор в дереве, клинок о камень и железо.
    Hew "hew" 0.65 7.0 Things;
    Ring "ring" 0.40 7.0 Things;
    Draw "draw" 0.22 2.5 Things;
    /// Удар или пуля в дерево, камень, железо.
    Knock "knock" 0.55 5.0 Things;
    Stone "stone" 0.45 5.0 Things;
    Tink "tink" 0.45 6.0 Things;
    Pistol "pistol" 1.0 40.0 Things;
    Heavy "heavy" 1.0 42.0 Things;
    Revolver "revolver" 1.0 42.0 Things;
    Shotgun "shotgun" 1.2 48.0 Things;
    Sawnoff "sawnoff" 1.2 48.0 Things;
    Carbine "carbine" 1.1 50.0 Things;
    Rifle "rifle" 1.1 50.0 Things;
    Machine "machine" 1.15 55.0 Things;
    Silencer "silencer" 0.35 7.0 Things;
    /// Раскат выстрела за несколько кварталов.
    Distant "distant" 0.55 75.0 Things;
    Brass "brass" 0.10 3.0 Things;
    Magazine "magazine" 0.40 4.0 Things;
    Clack "clack" 0.40 3.0 Things;
    Shell "shell" 0.40 3.0 Things;
    Rack "rack" 0.45 4.0 Things;
    /// Осечка, пустой магазин.
    Dry "dry" 0.40 3.0 Things;
    Bow "bow" 0.45 4.0 Things;
    Loot "loot" 0.35 3.0 Things;
    Engine "truck" 0.90 25.0 Things;
    Blast "blast" 1.3 60.0 Things;
    Ignite "ignite" 0.70 10.0 Things;
    Pop "pop" 0.85 25.0 Things;
    Trap "trap" 0.60 7.0 Things;
    Alarm "alarm" 0.50 14.0 Things;
    /// Магнитола и сигнализация шлют то же событие, что будильник.
    Radio "radio" 0.55 18.0 Things;
    Siren "siren" 0.60 16.0 Things;
    /// Живой фон: днём птицы, ночью сверчки, совы и вой вдали, в домах скрипит и капает.
    Crow "crow" 0.20 22.0 Air;
    Bird "bird" 0.09 14.0 Air;
    Cricket "cricket" 0.05 9.0 Air;
    Howl "howl" 0.16 30.0 Air;
    Owl "owl" 0.14 24.0 Air;
    Creak "creak" 0.14 7.0 Air;
    Drip "drip" 0.12 6.0 Air;
    /// Город шумит сам: лай, посуда, лист железа, обвал, гудение проводов, сломанная ветка.
    Bark "bark" 0.50 16.0 Air;
    Dishes "dishes" 0.45 7.0 Air;
    Clang "clang" 0.55 12.0 Air;
    Rubble "rubble" 0.80 22.0 Air;
    Hum "hum" 0.30 7.0 Air;
    Crack "branch" 0.55 11.0 Air;
    /// Петли. Ветер на улице и свист в щелях, ночные сверчки, костёр, топот и гомон толпы.
    Wind "wind" 0.16 1.0 Air;
    Gust "gust" 0.11 1.0 Air;
    Night "night" 0.05 1.0 Air;
    Fire "fire" 0.55 6.0 Air;
    March "march" 0.50 16.0 Horde;
    Moans "moans" 0.45 18.0 Horde;
}

impl Kind {
    fn of(f: Fx) -> Self {
        match f {
            Fx::Step => Kind::Step,
            Fx::Door => Kind::Door,
            Fx::Glass => Kind::Glass,
            Fx::Shot => Kind::Pistol,
            Fx::Swing => Kind::Swing,
            Fx::Hit => Kind::Hit,
            Fx::Hurt => Kind::Hurt,
            Fx::Loot => Kind::Loot,
            Fx::Boards => Kind::Nail,
            Fx::Spotted => Kind::Spotted,
            Fx::Engine => Kind::Engine,
            Fx::Drink => Kind::Drink,
            Fx::Bow => Kind::Bow,
            Fx::Reload => Kind::Magazine,
            Fx::Click => Kind::Dry,
            Fx::Blast => Kind::Blast,
            Fx::Fire => Kind::Ignite,
            Fx::Pop => Kind::Pop,
            Fx::Trap => Kind::Trap,
            Fx::Alarm => Kind::Alarm,
            // Гром звучит в weather.rs, `play` его пропускает.
            Fx::Thunder => Kind::Blast,
            Fx::Dog => Kind::Bark,
            Fx::Dishes => Kind::Dishes,
            Fx::Clang => Kind::Clang,
            Fx::Rubble => Kind::Rubble,
            Fx::Hum => Kind::Hum,
            Fx::Crack => Kind::Crack,
            Fx::Creak => Kind::Creak,
            // Капля не звучит: `play` её пропускает.
            Fx::Knock | Fx::Chip | Fx::Drip => Kind::Knock,
        }
    }
    /// Голос ствола.
    fn gun(i: Option<Item>) -> Self {
        match i {
            Some(Item::Pistol45) => Kind::Heavy,
            Some(Item::Revolver) => Kind::Revolver,
            Some(Item::Shotgun) => Kind::Shotgun,
            Some(Item::Sawnoff) => Kind::Sawnoff,
            Some(Item::Carbine) => Kind::Carbine,
            Some(Item::Rifle) => Kind::Rifle,
            Some(Item::MachineGun) => Kind::Machine,
            _ => Kind::Pistol,
        }
    }
    /// Чем заряжают это оружие.
    fn load(i: Option<Item>) -> Self {
        if matches!(i, Some(Item::Shotgun | Item::Sawnoff | Item::Revolver)) { Kind::Shell } else { Kind::Magazine }
    }
    fn shot(self) -> bool {
        matches!(self, Kind::Pistol | Kind::Heavy | Kind::Revolver | Kind::Shotgun | Kind::Sawnoff | Kind::Carbine | Kind::Rifle | Kind::Machine)
    }
}

/// Из чего складывается звук удара: что, насколько громко и с какой скоростью играет запись.
type Blow = &'static [(Kind, f32, f32)];
/// Взмах: лезвие свистит, тяжёлое гудит тем ниже, чем оно тяжелее.
fn swish(i: Option<Item>) -> (Kind, f32, f32) {
    match i {
        Some(Item::Knife) => (Kind::Blade, 0.7, 1.25),
        Some(Item::Machete) => (Kind::Blade, 1.1, 0.95),
        Some(Item::Bat) => (Kind::Swing, 1.1, 0.92),
        Some(Item::Crowbar) => (Kind::Swing, 1.0, 1.0),
        Some(Item::Axe) => (Kind::Swing, 1.2, 0.85),
        Some(Item::Sledge) => (Kind::Swing, 1.4, 0.68),
        _ => (Kind::Swing, 0.7, 1.15),
    }
}
/// Удар по телу.
fn wound(i: Option<Item>) -> Blow {
    match i {
        Some(Item::Knife) => &[(Kind::Stab, 1.0, 1.05), (Kind::Gore, 0.5, 1.1)],
        Some(Item::Machete) => &[(Kind::Chop, 1.0, 1.05), (Kind::Gore, 0.8, 1.0)],
        Some(Item::Axe) => &[(Kind::Chop, 1.15, 0.85), (Kind::Crunch, 0.8, 0.9), (Kind::Hit, 0.5, 0.9)],
        // Дерево биты отзывается само.
        Some(Item::Bat) => &[(Kind::Hit, 1.1, 0.96), (Kind::Knock, 0.35, 0.85), (Kind::Crunch, 0.5, 1.0)],
        Some(Item::Crowbar) => &[(Kind::Hit, 1.0, 1.08), (Kind::Tink, 0.25, 0.8), (Kind::Crunch, 0.7, 1.05)],
        Some(Item::Sledge) => &[(Kind::Hit, 1.5, 0.74), (Kind::Crunch, 1.2, 0.82)],
        // Пуля и стрела.
        _ => &[(Kind::Gore, 1.0, 1.0), (Kind::Hit, 0.5, 1.15)],
    }
}
/// Удар или пуля в стену, дверь, вещь: важно, чем бьют и во что попали.
fn bash(i: Option<Item>, b: B) -> Blow {
    let wood = b.door() || ground(b, Shoe::Sneaker).0 == Kind::Plank;
    match (i, metal(b), wood) {
        (Some(Item::Knife), true, _) => &[(Kind::Ring, 0.6, 1.2)],
        (Some(Item::Machete), true, _) => &[(Kind::Ring, 1.0, 0.95)],
        (Some(Item::Axe), true, _) => &[(Kind::Ring, 0.8, 0.75), (Kind::Clatter, 0.6, 1.0)],
        (Some(Item::Bat), true, _) => &[(Kind::Clatter, 0.7, 1.05), (Kind::Knock, 0.6, 0.85)],
        (Some(Item::Crowbar), true, _) => &[(Kind::Clatter, 0.8, 1.1), (Kind::Tink, 1.0, 0.85)],
        (Some(Item::Sledge), true, _) => &[(Kind::Clatter, 1.4, 0.78)],
        (_, true, _) => &[(Kind::Tink, 1.0, 1.0)],
        (Some(Item::Knife), _, true) => &[(Kind::Hew, 0.4, 1.35)],
        (Some(Item::Machete), _, true) => &[(Kind::Hew, 0.8, 1.12)],
        (Some(Item::Axe), _, true) => &[(Kind::Hew, 1.2, 0.92)],
        (Some(Item::Sledge), _, true) => &[(Kind::Pound, 1.2, 0.85), (Kind::Splinter, 0.5, 1.0)],
        (_, _, true) => &[(Kind::Knock, 1.0, 0.95)],
        (Some(Item::Knife), ..) => &[(Kind::Ring, 0.4, 1.3), (Kind::Stone, 0.4, 1.2)],
        (Some(Item::Machete), ..) => &[(Kind::Ring, 0.7, 1.05), (Kind::Stone, 0.6, 1.0)],
        (Some(Item::Axe), ..) => &[(Kind::Ring, 0.6, 0.8), (Kind::Stone, 1.0, 0.85)],
        (Some(Item::Bat), ..) => &[(Kind::Knock, 1.0, 0.85), (Kind::Stone, 0.5, 0.9)],
        (Some(Item::Crowbar), ..) => &[(Kind::Tink, 0.9, 0.85), (Kind::Stone, 0.7, 0.95)],
        (Some(Item::Sledge), ..) => &[(Kind::Stone, 1.5, 0.65), (Kind::Knock, 0.8, 0.6)],
        _ => &[(Kind::Stone, 1.0, 1.0)],
    }
}

/// Во что обут идущий.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Shoe {
    Sneaker,
    Boot,
    Bare,
}
/// Чем звучит шаг по этому полу и что шуршит поверх: трава и листва лежат на земле.
fn ground(b: B, shoe: Shoe) -> (Kind, f32) {
    let hard = match shoe {
        Shoe::Sneaker => Kind::Step,
        Shoe::Boot => Kind::Boot,
        Shoe::Bare => Kind::Bare,
    };
    match b {
        B::Grass | B::Moss => (Kind::Dirt, 0.6),
        B::Leaves | B::Pine | B::Hedge | B::Crop => (Kind::Dirt, 1.5),
        B::Chalk | B::Dirt | B::Sand | B::Slime | B::Remains => (Kind::Dirt, 0.0),
        B::Snow => (Kind::Snow, 0.0),
        B::Gravel | B::Burnt => (Kind::Gravel, 0.0),
        B::Carpet | B::Mat | B::Cloth | B::Bed | B::Sofa => (Kind::Rug, 0.0),
        B::Wood | B::WoodD | B::Floor | B::Parquet | B::Log | B::Table | B::Planks | B::Boards | B::Prop => (Kind::Plank, 0.0),
        B::Lino | B::Tile | B::Bath if shoe == Shoe::Sneaker => (Kind::Lino, 0.0),
        B::Metal | B::Ladder | B::Profile | B::Mail | B::Welded | B::Grate => (Kind::Iron, 0.0),
        B::Water | B::Puddle => (Kind::Splash, 0.0),
        _ => (hard, 0.0),
    }
}
/// Блок под подошвой. В луже важна вода, а не дно.
fn under(w: &World, p: Vec3) -> B {
    let here = w.get(cell(p.into()));
    if matches!(here, B::Water | B::Puddle) { here } else { w.get(cell((p - Vec3::Y * 0.5).into())) }
}

/// Походка: её слышно раньше, чем видно, кто идёт.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Gait {
    shoe: Shoe,
    gain: f32,
    /// Скорость записи: тяжёлый ступает ниже.
    speed: f32,
    /// Насколько слышно, как волочится нога. `limp` — волочится только одна, и ступает она слабо.
    drag: f32,
    limp: bool,
}
fn gait(b: &Walker) -> Gait {
    let (shoe, gain, speed, drag): (_, f32, f32, f32) = match b.breed {
        Breed::Plain => (Shoe::Sneaker, 1.0, 0.95, 0.45),
        Breed::Police => (Shoe::Boot, 1.1, 1.0, 0.3),
        Breed::Soldier => (Shoe::Boot, 1.25, 0.93, 0.2),
        Breed::Hurt => (Shoe::Bare, 0.9, 0.95, 1.1),
        Breed::Fresh => (Shoe::Sneaker, 1.15, 1.04, 0.0),
        Breed::Heavy => (Shoe::Boot, 2.0, 0.72, 0.5),
        Breed::Blind => (Shoe::Bare, 1.0, 0.98, 0.6),
        Breed::Sharp => (Shoe::Sneaker, 0.9, 1.0, 0.15),
    };
    let limp = b.lame || b.breed == Breed::Hurt;
    // Бегущий ноги поднимает.
    let run = b.speed > 3.0;
    Gait { shoe, gain: gain * if run { 1.35 } else { 1.0 }, speed: speed * (0.96 + (b.id * 7 % 9) as f32 * 0.01), drag: if limp { drag.max(1.0) } else if run { 0.0 } else { drag }, limp }
}

/// Громкость по самому громкому месту.
fn even(mut s: Vec<f32>) -> Vec<f32> {
    let peak = s.iter().fold(1e-6f32, |a, v| a.max(v.abs()));
    s.iter_mut().for_each(|v| *v *= 0.92 / peak);
    s
}
/// Варианты одного звука. Стену и комнату к ним добавляет `Clip` при запуске.
#[derive(Default)]
struct Voice {
    /// Пусто, пока запись распаковывается в стороне.
    takes: Vec<Arc<[i16]>>,
    /// Какой вариант звучал последним.
    last: usize,
}
impl Voice {
    /// Любой вариант, кроме прошлого.
    fn next(&mut self, r: &mut Rng) -> Option<Arc<[i16]>> {
        let n = self.takes.len();
        if n > 1 {
            self.last = (self.last + r.range(1, n as i32) as usize) % n;
        }
        self.takes.get(self.last).cloned()
    }
}

#[derive(Resource)]
struct Bank {
    all: Vec<Voice>,
    /// Что ещё распаковывается.
    coming: Vec<(usize, Task<Vec<Arc<[i16]>>>)>,
    r: Rng,
    /// Сколько ещё секунд звучат запущенные звуки.
    busy: Vec<f32>,
    /// Секунд до следующего стона поблизости.
    groan: f32,
    /// Шаги ближних тел: номер и сколько полушагов уже прозвучало.
    paces: Vec<(u32, i32)>,
    /// Где прозвучал свой прошлый шаг.
    trod: Vec3,
    /// Которая нога ступит следующей и шаг, который вот-вот прозвучит: ждать секунд, пол, громкость, скорость записи.
    left: bool,
    stride: Option<(f32, (Kind, f32), f32, f32)>,
    /// Звуки, которые прозвучат чуть позже: ждать секунд, что, где, громкость.
    later: Vec<(f32, Kind, Vec3, f32)>,
    /// Кто замахивается и кто жив: по разнице с прошлым кадром слышны рык и падение.
    raised: Vec<u32>,
    living: Vec<(u32, Vec3)>,
    /// Секунд до следующего звука фона, до сверчка и до вдоха.
    mood: f32,
    cricket: f32,
    pant: f32,
    /// Время последней строки журнала, которую просмотрели в поисках слов улья. `None` — партия только началась.
    heard: Option<f32>,
    /// Фраза, которую сейчас собирают в стороне, потом она же готовая, и рты, которые её скажут.
    speech: Option<(Task<Arc<[i16]>>, Vec<Line>)>,
    chorus: Option<(Arc<[i16]>, Vec<Line>)>,
}

/// Чей рот и когда произнесёт фразу.
struct Line {
    wait: f32,
    id: u32,
    gain: f32,
    speed: f32,
}
/// Звук идёт от этого тела и движется вместе с ним.
#[derive(Component)]
struct Mouth(u32);

/// Сколько ещё секунд хранить разовый звук. Без устройства вывода он не кончается сам и копился бы вечно.
#[derive(Component)]
struct Spent(f32);
impl Spent {
    fn after(c: &Clip) -> Self {
        Spent(c.secs() * 1.3 + 3.0)
    }
}
fn sweep(mut commands: Commands, time: Res<Time<Real>>, mut all: Query<(Entity, &mut Spent)>) {
    for (e, mut s) in &mut all {
        s.0 -= time.delta_secs();
        if s.0 < 0.0 {
            commands.entity(e).try_despawn();
        }
    }
}

/// Свёрнутая игра молчит: система кадров не даёт, а звук идёт сам по себе.
fn hush(mut life: MessageReader<AppLifecycle>, near: Query<&AudioSink>, far: Query<&SpatialAudioSink>) {
    for l in life.read() {
        match l {
            AppLifecycle::WillSuspend | AppLifecycle::Suspended => {
                near.iter().for_each(|s| s.pause());
                far.iter().for_each(|s| s.pause());
            }
            AppLifecycle::WillResume | AppLifecycle::Running => {
                near.iter().for_each(|s| s.play());
                far.iter().for_each(|s| s.play());
            }
            AppLifecycle::Idle => {}
        }
    }
}

/// Петля, которая звучит всегда, меняются только громкость и место.
#[derive(Component)]
struct Loop {
    kind: Kind,
    /// Который из одинаковых: костров рядом бывает несколько.
    slot: usize,
    now: f32,
}
const LOOPS: [(Kind, usize); 8] = [(Kind::Wind, 0), (Kind::Gust, 0), (Kind::Night, 0), (Kind::March, 0), (Kind::Moans, 0), (Kind::Fire, 0), (Kind::Fire, 1), (Kind::Fire, 2)];

fn setup(mut commands: Commands) {
    let pool = AsyncComputeTaskPool::get();
    let coming = ALL.iter().enumerate().map(|(i, k)| (i, pool.spawn(async move { tape::takes(k.tape()) }))).collect();
    let all = ALL.iter().map(|_| Voice::default()).collect();
    commands.insert_resource(Bank { all, coming, r: Rng::new(5), busy: vec![], groan: 3.0, paces: vec![], trod: Vec3::INFINITY, left: false, stride: None, later: vec![], raised: vec![], living: vec![], mood: 4.0, cricket: 0.0, pant: 0.0, heard: None, speech: None, chorus: None });
}
/// Распакованные записи встают на место, петли сразу запускаются.
fn load(mut commands: Commands, mut bank: ResMut<Bank>, mut clips: ResMut<Assets<Clip>>) {
    let bank = &mut *bank;
    let all = &mut bank.all;
    bank.coming.retain_mut(|(i, task)| {
        let Some(takes) = check_ready(task) else { return true };
        for (kind, slot) in LOOPS.into_iter().filter(|l| l.0 == ALL[*i]) {
            let around = matches!(kind, Kind::Wind | Kind::Gust | Kind::Night);
            let clip = Clip { s: takes[0].clone(), wall: None, room: Room::OPEN };
            commands.spawn((Loop { kind, slot, now: 0.0 }, Transform::default(), AudioPlayer(clips.add(clip)), PlaybackSettings { mode: PlaybackMode::Loop, volume: Volume::SILENT, spatial: !around, spatial_scale: Some(SpatialScale::new(1.0 / kind.level().1)), ..default() }));
        }
        all[*i].takes = takes;
        false
    });
}

/// Сколько стен и закрытых дверей между ушами и звуком. Больше трёх считать незачем.
fn walls(w: &World, eye: Vec3, at: Vec3) -> i32 {
    let d = at - eye;
    let far = d.length();
    let (n, inside) = (Cell::new(0), Cell::new(false));
    // Дверь или стена, по которой бьют, сама не преграда: последний блок не в счёт.
    w.ray(eye.into(), (d / far.max(1e-3)).into(), (far - 1.2).max(0.0), |b| {
        let full = !b.clear();
        if full && !inside.replace(full) {
            n.set(n.get() + 1);
        }
        inside.set(full);
        n.get() > 3
    });
    n.get()
}
/// Громкость у ушей: дальше `reach` гаснет с квадратом расстояния, каждая стена убавляет ещё.
fn loud(k: Kind, d: f32, walls: i32) -> f32 {
    let (volume, reach) = k.level();
    volume * (reach / d.max(0.01)).powi(2).min(1.0) * WALL.powi(walls)
}
/// Выше скольки герц не слышно: воздух понемногу съедает верха с расстоянием, стены сразу оставляют один низ.
fn veil(d: f32, walls: i32) -> Option<f32> {
    let air = 17_000.0 / (1.0 + (d / 24.0).powf(1.3));
    let wall = [f32::MAX, 850.0, 480.0, 300.0][walls.clamp(0, 3) as usize];
    Some(air.min(wall)).filter(|f| *f < 13_000.0)
}

/// Всё, что нужно, чтобы звук зазвучал.
struct Ears<'a, 'w, 's> {
    commands: &'a mut Commands<'w, 's>,
    clips: &'a mut Assets<Clip>,
    bank: &'a mut Bank,
    set: &'a Settings,
    world: &'a World,
    eye: Vec3,
}
impl Ears<'_, '_, '_> {
    fn emit(&mut self, k: Kind, at: Vec3) -> bool {
        self.sound(k, at, 1.0, 1.0)
    }
    /// Голос тела: у одного и того же он всегда одной высоты.
    fn say(&mut self, k: Kind, at: Vec3, b: &Walker) -> bool {
        let size = match b.breed {
            Breed::Heavy => 0.76,
            Breed::Fresh | Breed::Sharp => 1.06,
            _ => 0.96,
        };
        self.sound(k, at, 1.0, size * (0.90 + (b.id * 37 % 23) as f32 * 0.009))
    }
    /// Свой звук: звучит в голове, без направления, из комнаты вокруг.
    fn tread(&mut self, k: Kind, gain: f32, speed: f32) {
        let volume = k.level().0 * gain * self.set.volume(k.group());
        if volume > 0.0 && let Some(s) = self.bank.all[k as usize].next(&mut self.bank.r) {
            let clip = Clip { s, wall: None, room: self.room(self.eye) };
            self.launch(clip, volume, speed, None);
        }
    }
    /// Шаг по этому полу: подошва и то, что под ней шуршит.
    fn tread_on(&mut self, (k, rustle): (Kind, f32), gain: f32, speed: f32) {
        self.tread(k, gain, speed);
        if rustle > 0.0 {
            self.tread(Kind::Rustle, gain * rustle, speed);
        }
    }
    fn step_on(&mut self, (k, rustle): (Kind, f32), at: Vec3, gain: f32, speed: f32) {
        if self.sound(k, at, gain, speed) && rustle > 0.0 {
            self.sound(Kind::Rustle, at, gain * rustle, speed);
        }
    }
    /// Удар из нескольких звуков разом.
    fn blow(&mut self, all: Blow, at: Vec3, gain: f32) {
        for &(k, g, speed) in all {
            self.sound(k, at, g * gain, speed);
        }
    }
    fn launch(&mut self, clip: Clip, volume: f32, speed: f32, from: Option<(Vec3, f32)>) {
        self.bank.busy.push(clip.secs() / speed);
        let (at, reach) = from.unwrap_or((self.eye, 1.0));
        self.commands.spawn((
            Spent::after(&clip),
            AudioPlayer(self.clips.add(clip)),
            // Свои звуки идут без направления: источник в голове игрока щёлкал бы между ушами.
            PlaybackSettings { mode: PlaybackMode::Despawn, volume: Volume::Linear(volume), speed, spatial: from.is_some(), spatial_scale: Some(SpatialScale::new(1.0 / reach)), ..default() },
            Transform::from_translation(at),
        ));
    }
    /// Звук фона: преграды не считаются.
    fn free(&mut self, k: Kind, at: Vec3) {
        let bank = &mut *self.bank;
        let (volume, reach) = k.level();
        let volume = volume * (0.5 + bank.r.f() * 0.5) * self.set.volume(k.group());
        let speed = 0.93 + bank.r.f() * 0.14;
        if volume > 0.0 && let Some(s) = bank.all[k as usize].next(&mut bank.r) {
            // Скрип и капель живут в той же комнате, что и слушатель.
            let clip = Clip { s, wall: veil(at.distance(self.eye), 0), room: Room::around(self.world, at) };
            self.launch(clip, volume, speed, Some((at, reach)));
        }
    }
    /// Слышно ли звук. `gain` — насколько он громче обычного, `speed` — во сколько раз быстрее играет запись: у тяжёлого она ниже.
    fn sound(&mut self, k: Kind, at: Vec3, gain: f32, speed: f32) -> bool {
        let d = at.distance(self.eye);
        // За несколько кварталов от выстрела остаётся раскат.
        let (k, speed) = if k.shot() && d > DISTANT { (Kind::Distant, if matches!(k, Kind::Pistol | Kind::Heavy | Kind::Revolver) { 1.15 } else { 0.95 }) } else { (k, speed) };
        let own = d < 2.2;
        let enough = |walls: i32| loud(k, d, walls) * gain >= FAINT;
        if !enough(0) || self.bank.busy.len() >= VOICES && loud(k, d, 0) * gain < 0.15 {
            return false;
        }
        let walls = if own { 0 } else { walls(self.world, self.eye, at) };
        if !enough(walls) {
            return false;
        }
        let (volume, reach) = k.level();
        let volume = volume * gain * WALL.powi((walls - 1).max(0)) * self.set.volume(k.group());
        if volume <= 0.0 {
            return false;
        }
        let bank = &mut *self.bank;
        let speed = speed * (0.95 + bank.r.f() * 0.10);
        let Some(s) = bank.all[k as usize].next(&mut bank.r) else { return false };
        // Отзвук тихого далёкого звука не разобрать, а считать его дорого.
        let room = if loud(k, d, walls) * gain > FAINT * 3.0 { self.room(at) } else { Room::OPEN };
        self.launch(Clip { s, wall: if own { None } else { veil(d, walls) }, room }, volume, speed, (!own).then_some((at, reach)));
        true
    }
    /// Будильник и магнитола: куски записи идут по порядку.
    fn chime(&mut self, k: Kind, at: Vec3) {
        let v = &mut self.bank.all[k as usize];
        let n = v.takes.len().max(1);
        v.last = (v.last + 1) % n;
        let Some(s) = v.takes.get(v.last).cloned() else { return };
        let (d, (volume, reach)) = (at.distance(self.eye), k.level());
        let walls = walls(self.world, self.eye, at);
        let volume = volume * WALL.powi((walls - 1).max(0)) * self.set.volume(k.group());
        if volume > 0.0 && loud(k, d, walls) > FAINT {
            self.launch(Clip { s, wall: veil(d, walls), room: self.room(at) }, volume, 1.0, Some((at, reach)));
        }
    }
    /// Комната, в которой родился звук. Удар по двери рождается внутри неё: слушаем с ближней стороны.
    fn room(&self, at: Vec3) -> Room {
        let full = !self.world.get(cell(at.into())).clear();
        Room::around(self.world, if full { at + (self.eye - at).normalize_or_zero() * 1.2 } else { at })
    }

    /// Фраза улья изо рта этого тела.
    fn speak(&mut self, s: &Arc<[i16]>, line: &Line, at: Vec3) {
        let walls = walls(self.world, self.eye, at);
        // Слова должны доходить и через стену, поэтому она глушит их мягче, чем остальные звуки.
        let volume = VOICE.0 * line.gain * WALL.sqrt().powi(walls) * self.set.volume(Group::Horde);
        if volume <= 0.0 {
            return;
        }
        let clip = Clip { s: s.clone(), wall: [None, Some(1100.0)].get(walls as usize).copied().unwrap_or(Some(600.0)), room: self.room(at) };
        self.commands.spawn((
            Mouth(line.id),
            Spent::after(&clip),
            AudioPlayer(self.clips.add(clip)),
            PlaybackSettings { mode: PlaybackMode::Despawn, volume: Volume::Linear(volume), speed: line.speed, spatial: true, spatial_scale: Some(SpatialScale::new(1.0 / VOICE.1)), ..default() },
            Transform::from_translation(at),
        ));
    }
}

/// Громкость голоса улья и расстояние, на котором он слышен в полную силу.
const VOICE: (f32, f32) = (0.9, 9.0);
/// Откуда идёт голос: рост тела до рта.
const LIPS: Vec3 = Vec3::new(0.0, 1.5, 0.0);

/// Кто скажет фразу: ближайшее живое тело, за ним вразнобой ещё двое, тише и другим голосом.
fn mouths(bodies: &[Walker], eye: Vec3) -> Vec<Line> {
    let mut near: Vec<(f32, u32)> = bodies.iter().filter(|b| !b.dead && !b.asleep && !b.hush).map(|b| (Vec3::from(b.p).distance(eye), b.id)).filter(|b| b.0 < keeper::EARSHOT + 2.0).collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    let voice = |id: u32| 0.94 + (id * 7 % 5) as f32 * 0.03;
    near.iter().zip([(0.0, 1.0), (0.16, 0.4), (0.34, 0.3)]).map(|(b, (wait, gain))| Line { wait, id: b.1, gain, speed: voice(b.1) }).collect()
}

/// Новые слова улья: строка в журнале уже есть, голос собирается в стороне и звучит с места тела.
fn listen(ears: &mut Ears, view: &View, dt: f32) {
    let last = view.me.log.last().map_or(f32::MIN, |l| l.0);
    // Старые слова из загруженной партии повторять незачем.
    let since = *ears.bank.heard.get_or_insert(last);
    if last > since {
        ears.bank.heard = Some(last);
        if let Some(text) = view.me.log.iter().rev().take_while(|l| l.0 > since).find_map(|l| keeper::words(&l.1)) {
            let (text, seed) = (text.to_string(), view.time.to_bits() as u64);
            let task = AsyncComputeTaskPool::get().spawn(async move { pack(&even(voice::speak(&text, seed))) });
            ears.bank.speech = Some((task, mouths(&view.bodies, ears.eye)));
        }
    }
    if let Some(s) = ears.bank.speech.as_mut().and_then(|s| check_ready(&mut s.0)) {
        // Пока говорят, стоны молчат: иначе слов не разобрать.
        ears.bank.groan = ears.bank.groan.max(s.len() as f32 / RATE as f32);
        ears.bank.chorus = ears.bank.speech.take().map(|(_, lines)| (s, lines));
    }
    let Some((s, mut lines)) = ears.bank.chorus.take() else { return };
    lines.iter_mut().for_each(|l| l.wait -= dt);
    for l in lines.extract_if(.., |l| l.wait <= 0.0) {
        if let Some(b) = view.body(l.id).filter(|b| !b.dead) {
            ears.speak(&s, &l, Vec3::from(b.p) + LIPS);
        }
    }
    ears.bank.chorus = (!lines.is_empty()).then_some((s, lines));
}
/// Голос не отстаёт от идущего тела и обрывается вместе с ним.
fn follow(mut commands: Commands, s: Res<Session>, mut all: Query<(Entity, &Mouth, &mut Transform)>) {
    for (e, m, mut t) in &mut all {
        match s.now().body(m.0) {
            Some(b) if !b.dead => t.translation = Vec3::from(b.p) + LIPS,
            Some(_) => commands.entity(e).try_despawn(),
            // Ушло из виду: договорит оттуда, где его слышали.
            None => {}
        }
    }
}

fn play(mut commands: Commands, s: Res<Session>, (news, hands): (Res<News>, Res<Moves>), set: Res<Settings>, mut bank: ResMut<Bank>, mut clips: ResMut<Assets<Clip>>, time: Res<Time>, eye: Single<&Transform, With<Eye>>) {
    let dt = time.delta_secs();
    bank.busy.retain_mut(|t| {
        *t -= dt;
        *t > 0.0
    });
    let mut ears = Ears { commands: &mut commands, clips: &mut clips, bank: &mut bank, set: &set, world: s.world(), eye: eye.translation };
    let (view, eye) = (s.now(), eye.translation);
    let me = view.people[s.me()];
    let alive = || view.bodies.iter().filter(|b| !b.dead && !b.asleep);
    // Свои руки слышно сразу, а не когда ответит сервер.
    for &n in &hands.noise {
        match n {
            Cue::Swing(i) => {
                let (k, gain, speed) = swish(i);
                ears.tread(k, gain, speed);
            }
            Cue::Shot(i, muffled) => {
                ears.tread(if muffled { Kind::Silencer } else { Kind::gun(i) }, 1.0, 1.0);
                // Гильза падает под ноги. У ружья и револьвера она остаётся в стволе.
                if !matches!(i, Some(Item::Shotgun | Item::Sawnoff | Item::Revolver)) {
                    ears.bank.later.push((0.45, Kind::Brass, Vec3::from(me.p), 1.0));
                }
            }
            Cue::Draw(Item::Knife | Item::Machete) => ears.tread(Kind::Draw, 1.0, 1.0),
            Cue::Draw(i) => {
                if !melee(i) {
                    ears.tread(Kind::Clack, 0.7, 0.9);
                }
            }
            Cue::Click(speed) => ears.tread(Kind::Clack, 1.0, speed),
            Cue::Shell => ears.tread(Kind::Shell, 1.0, 1.0),
            Cue::Pump => ears.tread(Kind::Rack, 1.0, 1.0),
            Cue::Rung(speed) => ears.tread(Kind::Iron, 0.7, speed),
        }
    }
    for &(f, q) in news.0.iter().filter(|f| !matches!(f.0, Fx::Thunder | Fx::Drip)) {
        let p = Vec3::from(q);
        let own = p.distance_squared(Vec3::from(me.p)) < 0.3;
        if own && (matches!(f, Fx::Shot | Fx::Reload) || f == Fx::Swing && !hands.tossing()) {
            continue;
        }
        // Чьё оружие: того, кто на этом месте стоит, а для удара и попадания — ближнего к нему человека.
        let whose = || view.people.iter().filter(|a| a.here).min_by(|a, b| Vec3::from(a.p).distance_squared(p).total_cmp(&Vec3::from(b.p).distance_squared(p))).filter(|a| Vec3::from(a.p).distance(p) < 3.2).and_then(|w| w.weapon);
        let (block, up) = (s.world().get(cell(q)), p + Vec3::Y);
        // Что именно звенит, видно по ловушке на этом месте.
        let what = view.traps.iter().find(|t| Vec3::from(t.1).distance_squared(p) < 0.01).map(|t| t.0);
        match f {
            Fx::Shot => {
                ears.sound(Kind::gun(whose()), up, 1.0, 1.0);
            }
            Fx::Reload => {
                ears.emit(Kind::load(whose()), up);
            }
            Fx::Swing => {
                let (k, gain, speed) = swish(whose());
                ears.sound(k, up, gain, speed);
            }
            Fx::Hit => ears.blow(wound(whose().filter(|i| melee(*i))), up, 1.0),
            Fx::Knock => ears.blow(bash(whose().filter(|i| melee(*i)), block), p, 1.0),
            Fx::Chip => ears.blow(bash(None, block), p, 0.6),
            Fx::Door => {
                let iron = matches!(block, B::Steel | B::SteelOpen | B::SteelLocked);
                ears.emit(if iron { Kind::Gate } else if block.ajar() { Kind::Door } else { Kind::Shut }, up);
            }
            // Сигнализация брошенной машины: ни будильника, ни ловушки на этом месте нет.
            Fx::Alarm => match what {
                Some(Item::Boombox) => ears.chime(Kind::Radio, p),
                Some(Item::Siren) | None => {
                    ears.emit(Kind::Siren, up);
                }
                _ => ears.chime(Kind::Alarm, p),
            },
            // Качели слышно через двор, а половицу только в комнате.
            Fx::Creak => {
                ears.sound(Kind::Creak, p, 2.5, 1.0);
            }
            // Выломанная дверь приходит тем же событием, что разбитое стекло.
            Fx::Glass if block.ajar() => {
                ears.emit(Kind::Crash, up);
                ears.emit(if metal(block) { Kind::Clatter } else { Kind::Splinter }, up);
            }
            // Партия шлёт удары тел ровно раз в 0,9 секунды, а живые так не бьют.
            Fx::Boards if alive().any(|b| Vec3::from(b.p).distance_squared(p) < 2.5 * 2.5) => {
                let wait = ears.bank.r.f() * 0.4;
                ears.bank.later.push((wait, if metal(block) { Kind::Clatter } else { Kind::Pound }, up, 1.0));
            }
            Fx::Step => {
                let floor = ground(under(s.world(), p), Shoe::Sneaker);
                let own = p.distance_squared(Vec3::from(me.p)) < 1.0;
                // Упёрся в стену: партия считает шаги, а человек стоит.
                if own && ears.bank.trod.distance_squared(p) < 0.9 * 0.9 {
                    continue;
                }
                if own {
                    ears.bank.trod = p;
                    // Партия шлёт шаги ровно через 1,9 блока. Живой человек не метроном: ноги у него ступают чуть по-разному.
                    let (left, r) = (ears.bank.left, &mut ears.bank.r);
                    let gain = OWN * if me.running { 1.6 } else { 1.0 } * if left { 1.0 } else { 0.88 } * (0.88 + r.f() * 0.24);
                    ears.bank.stride = Some((r.f() * 0.04 + if left { 0.012 } else { 0.0 }, floor, gain, if left { 1.0 } else { 1.04 } * (0.97 + r.f() * 0.06)));
                    ears.bank.left = !left;
                } else {
                    let gain = 1.0 + ears.bank.r.f() * 0.4;
                    ears.step_on(floor, p + Vec3::Y * 0.2, gain, 1.0);
                }
            }
            _ => {
                ears.emit(Kind::of(f), up);
            }
        }
    }
    if let Some((wait, floor, gain, speed)) = ears.bank.stride.take() {
        if wait > dt { ears.bank.stride = Some((wait - dt, floor, gain, speed)) } else { ears.tread_on(floor, gain, speed) }
    }
    // Под итогом партии тела застыли: ни стонов, ни шагов. У финальной сцены свои звуки.
    if view.summary.is_some() || view.flight.is_some() {
        return;
    }
    ears.bank.later.iter_mut().for_each(|l| l.0 -= dt);
    let ripe: Vec<_> = ears.bank.later.extract_if(.., |l| l.0 <= 0.0).collect();
    for (_, k, p, gain) in ripe {
        // Кто бьёт, слышно по голосу.
        if ears.sound(k, p, gain, 1.0) && matches!(k, Kind::Pound | Kind::Clatter) && ears.bank.r.chance(0.2) {
            ears.emit(Kind::Growl, p);
        }
    }
    // Тела поблизости шаркают и стонут: их слышно раньше, чем видно. Засада себя не выдаёт: о ней говорят только скрипы, которые шлёт сам улей.
    let mut near: Vec<(f32, &Walker)> = alive().filter(|b| !b.hush).map(|b| (Vec3::from(b.p).distance(eye), b)).filter(|b| b.0 < 30.0).collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut paces = vec![];
    for (n, &(_, b)) in near.iter().enumerate() {
        let pace = (b.walk / (TAU * 0.5)) as i32;
        if n < FEET && ears.bank.paces.iter().any(|o| o.0 == b.id && o.1 != pace) {
            let (g, p) = (gait(b), Vec3::from(b.p));
            let floor = ground(under(s.world(), p), g.shoe);
            // Больная нога едва касается пола и едет по нему, здоровая ступает за обе.
            let bad = g.limp && pace % 2 == 0;
            let gain = 1.5 * g.gain * if bad { 0.45 } else if g.limp { 1.25 } else { 1.0 } * (0.8 + ears.bank.r.f() * 0.4);
            ears.step_on(floor, p + Vec3::Y * 0.1, gain, g.speed);
            if g.drag > 0.0 && (bad || !g.limp && ears.bank.r.chance(0.55)) && floor.0 != Kind::Splash {
                ears.bank.later.push((0.10, Kind::Drag, p + Vec3::Y * 0.1, g.drag * if floor.0 == Kind::Rug { 0.4 } else { 0.8 }));
            }
        }
        paces.push((b.id, pace));
    }
    ears.bank.paces = paces;
    ears.bank.groan -= dt;
    if ears.bank.groan < 0.0 && !near.is_empty() {
        // Чаще подаёт голос тот, кто ближе.
        let n = near.len().min(12) as f32;
        let b = near[(ears.bank.r.f().powf(1.5) * n) as usize].1;
        // Погоня хрипит чаще, чем стонут те, кто бродит.
        ears.bank.groan = if near.iter().any(|b| b.1.hunting) { 0.6 + ears.bank.r.f() * 1.4 } else { 2.0 + ears.bank.r.f() * 5.0 };
        let k = if b.hunting { Kind::Growl } else if ears.bank.r.chance(0.35) { Kind::Wheeze } else { Kind::Groan };
        ears.say(k, Vec3::from(b.p) + LIPS, b);
    }
    // Рык в начале замаха.
    let raised: Vec<&Walker> = alive().filter(|b| b.windup > 0.0).collect();
    for b in raised.iter().filter(|b| !ears.bank.raised.contains(&b.id)).collect::<Vec<_>>() {
        ears.say(Kind::Snarl, Vec3::from(b.p) + LIPS, b);
    }
    ears.bank.raised = raised.into_iter().map(|b| b.id).collect();
    // Был жив, теперь лежит: последний хрип, потом тело.
    let lost: Vec<_> = ears.bank.living.iter().filter_map(|b| view.body(b.0).filter(|o| o.dead).map(|o| (o, b.1))).collect();
    for (b, p) in lost {
        if ears.bank.r.chance(0.6) {
            ears.say(Kind::Dying, p + LIPS, b);
        }
        ears.bank.later.push((0.3, Kind::Fall, p, if b.breed == Breed::Heavy { 1.5 } else { 1.0 }));
    }
    ears.bank.living = near.iter().map(|b| (b.1.id, Vec3::from(b.1.p))).collect();
    // Своё дыхание после долгого бега.
    ears.bank.pant -= dt;
    if view.me.stamina < 25.0 && !view.me.down && ears.bank.pant < 0.0 {
        ears.bank.pant = 1.05 + view.me.stamina * 0.012;
        ears.tread(Kind::Pant, 1.0, 1.0);
    }
    listen(&mut ears, view, dt);
    mood(&mut ears, view.clock, dt);
}

fn daylight(clock: f32) -> bool {
    (6.0..20.5).contains(&clock.rem_euclid(24.0))
}
/// Есть ли крыша над этим местом.
fn roofed(w: &World, at: Vec3) -> bool {
    w.ray(at.into(), [0.0, 1.0, 0.0], world::NY as f32, |b| !b.clear()).is_some()
}

/// Живой фон вокруг: что слышно, зависит от часа и от крыши над головой.
fn mood(ears: &mut Ears, clock: f32, dt: f32) {
    let day = daylight(clock);
    ears.bank.mood -= dt;
    ears.bank.cricket -= dt;
    if ears.bank.mood > 0.0 && (day || ears.bank.cricket > 0.0) {
        return;
    }
    let roof = roofed(ears.world, ears.eye);
    // Звук приходит со случайной стороны.
    let mut around = |far: f32, up: f32| {
        let a = ears.bank.r.f() * TAU;
        ears.eye + Vec3::new(a.sin() * far, up, a.cos() * far)
    };
    let (near, tree, field) = (around(5.0, 0.8), around(16.0, 7.0), around(26.0, 3.0));
    if !day && ears.bank.cricket <= 0.0 {
        ears.bank.cricket = 7.0 + ears.bank.r.f() * 14.0;
        if !roof {
            ears.emit(Kind::Cricket, tree - Vec3::Y * 7.5);
        }
    }
    if ears.bank.mood <= 0.0 {
        ears.bank.mood = 7.0 + ears.bank.r.f() * 16.0;
        let odd = ears.bank.r.chance(0.5);
        let (k, at) = match (roof, day) {
            (true, _) if ears.eye.y < world::G as f32 + 1.0 || odd && !day => (Kind::Drip, near),
            (true, _) => (Kind::Creak, near),
            (false, true) => if odd { (Kind::Crow, field) } else { (Kind::Bird, tree) },
            (false, false) => if odd { (Kind::Howl, field) } else { (Kind::Owl, tree) },
        };
        // Далёкое слышно и из-за домов: стены на пути к нему не считаем.
        ears.free(k, at);
    }
}

/// Толпа, которую по одному уже не различить: насколько её слышно и с какой стороны. `feet` — считать только идущих.
fn throng(bodies: &[Walker], eye: Vec3, feet: bool) -> (f32, Vec3) {
    let (mut sum, mut side) = (0.0, Vec3::ZERO);
    let mut all: Vec<(f32, Vec3)> = bodies.iter().filter(|b| !b.dead && !b.asleep && !b.hush && (!feet || b.speed > 0.4)).map(|b| (Vec3::from(b.p).distance(eye), Vec3::from(b.p))).filter(|b| b.0 < 80.0).collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    // Ближние звучат каждый за себя.
    for (d, p) in all.into_iter().skip(FEET) {
        let w = 1.0 / (1.0 + (d / 20.0).powi(2));
        sum += w;
        side += (p - eye) / d.max(1.0) * w;
    }
    let swell = 1.0 - (-sum / 25.0f32).exp();
    // Со всех сторон — значит, отовсюду: источник стоит у головы.
    (swell, eye + side / sum.max(0.01) * 6.0)
}

/// Петли: ветер под крышей тише и свистит в щелях, ночью стрекочут сверчки, рядом трещат костры, вдали топчется толпа.
fn hum(s: Option<Res<Session>>, eye: Single<&Transform, (With<Eye>, Without<Loop>)>, set: Res<Settings>, time: Res<Time<Real>>, game: Res<Time<Virtual>>, phase: Res<State<Phase>>, mut all: Query<(&mut Loop, &mut Transform, Option<&mut AudioSink>, Option<&mut SpatialAudioSink>)>) {
    let eye = eye.translation;
    let roof = s.as_ref().is_some_and(|s| roofed(s.world(), eye));
    // В меню слышен только ветер. На паузе и под итогом толпа застыла.
    let live = s.as_ref().filter(|_| *phase.get() == Phase::Play && !game.is_paused());
    let still = live.is_none_or(|s| s.now().summary.is_some() || s.now().flight.is_some());
    let t = time.elapsed_secs();
    // Порывы: три медленные волны, которые почти не сходятся.
    let gust = 0.45 + 0.25 * (t * 0.31).sin() + 0.18 * (t * 0.173 + 1.0).sin() + 0.12 * (t * 0.71 + 2.0).sin();
    let mut fires: Vec<Vec3> = live.as_ref().filter(|_| !still).map_or(vec![], |s| s.now().fires.iter().map(|f| Vec3::from(*f)).collect());
    fires.sort_by(|a, b| a.distance_squared(eye).total_cmp(&b.distance_squared(eye)));
    for (mut l, mut place, near, far) in &mut all {
        let (to, at) = match l.kind {
            Kind::Wind => (if roof { 0.28 } else { 0.7 + 0.5 * gust }, None),
            Kind::Gust => (gust * if roof { 0.75 } else { 0.5 }, None),
            Kind::Night => (live.as_ref().map_or(0.0, |s| if daylight(s.now().clock) || s.now().air.rain > 0.2 { 0.0 } else if roof { 0.12 } else { 1.0 }), None),
            Kind::Fire => fires.get(l.slot).map_or((0.0, None), |f| (1.0, Some(*f))),
            k => live.as_ref().filter(|_| !still).map_or((0.0, None), |s| {
                let (swell, at) = throng(&s.now().bodies, eye, k == Kind::March);
                (swell * if roof { 0.6 } else { 1.0 }, Some(at))
            }),
        };
        // Костёр сменился другим: на новом месте звук нарастает заново.
        if let Some(at) = at {
            if l.kind == Kind::Fire && place.translation.distance_squared(at) > 1.0 {
                l.now = 0.0;
            }
            place.translation = at;
        }
        let pace = if matches!(l.kind, Kind::March | Kind::Moans) { 0.9 } else { 3.0 };
        l.now += (to - l.now) * (1.0 - (-pace * time.delta_secs()).exp());
        let volume = Volume::Linear(l.now * l.kind.level().0 * set.volume(l.kind.group()));
        // Неслышная петля стоит: процессор ей не нужен.
        let idle = l.now < 0.004;
        if let Some(mut s) = near {
            turn(&mut *s, volume, idle);
        }
        if let Some(mut s) = far {
            turn(&mut *s, volume, idle);
        }
    }
}

fn turn(s: &mut impl AudioSinkPlayback, volume: Volume, idle: bool) {
    s.set_volume(volume);
    if idle != s.is_paused() {
        if idle { s.pause() } else { s.play() }
    }
}

/// Пока крутят громкость, звучит образец: слышно, что именно меняется.
fn sample(mut commands: Commands, mut set: ResMut<Settings>, mut clips: ResMut<Assets<Clip>>, bank: Res<Bank>) {
    if set.sample.is_none() {
        return;
    }
    let k = match set.sample.take() {
        Some(Group::Steps) => Kind::Step,
        Some(Group::Horde) => Kind::Groan,
        // Ветер и музыку и так слышно.
        Some(Group::Air | Group::Music) | None => return,
        Some(Group::All | Group::Things) => Kind::Loot,
    };
    let volume = k.level().0 * set.volume(k.group());
    let Some(s) = bank.all[k as usize].takes.first().cloned() else { return };
    let clip = Clip { s, wall: None, room: Room::OPEN };
    commands.spawn((Spent::after(&clip), AudioPlayer(clips.add(clip)), PlaybackSettings { mode: PlaybackMode::Despawn, volume: Volume::Linear(volume), ..default() }));
}

fn begin(mut bank: ResMut<Bank>) {
    (bank.trod, bank.stride, bank.paces, bank.later) = (Vec3::INFINITY, None, vec![], vec![]);
    (bank.raised, bank.living, bank.mood) = (vec![], vec![], 4.0);
    (bank.heard, bank.speech, bank.chorus) = (None, None, None);
}

pub fn plugin(app: &mut App) {
    app.add_audio_source::<Clip>().add_systems(Startup, setup).add_systems(OnEnter(Phase::Play), begin).add_systems(Update, ((play.after(crate::effects::drain), follow).chain().run_if(in_state(Phase::Play)), load.run_if(|b: Res<Bank>| !b.coming.is_empty()), hum, sample, sweep)).add_systems(Last, hush);
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::audio::Decodable;
    use crate::{
        echo::wav,
        session::Stage,
    };

    fn voices(k: Kind) -> Vec<Vec<f32>> {
        tape::takes(k.tape()).iter().map(|t| t.iter().map(|v| *v as f32 / i16::MAX as f32).collect()).collect()
    }
    fn power(s: &[f32]) -> f32 {
        s.iter().map(|v| v * v).sum::<f32>()
    }
    /// То, что записывалось шагами одного человека.
    const FLOORS: [Kind; 12] = [Kind::Step, Kind::Boot, Kind::Bare, Kind::Lino, Kind::Plank, Kind::Rug, Kind::Dirt, Kind::Rustle, Kind::Gravel, Kind::Snow, Kind::Iron, Kind::Splash];

    /// Каждый звук слышен, не хрипит и не обрывается щелчком.
    #[test]
    fn sounds_are_sane() {
        assert!(ALL.iter().enumerate().all(|(i, k)| *k as usize == i));
        std::thread::scope(|t| {
            for part in ALL.chunks(ALL.len().div_ceil(4)) {
                t.spawn(move || {
                    for &k in part {
                        for (i, s) in voices(k).iter().enumerate() {
                            let peak = s.iter().fold(0.0f32, |a, v| a.max(v.abs()));
                            assert!((0.1..=1.0).contains(&peak), "{k:?}{i} пик {peak}");
                            let hard = s.iter().filter(|v| v.abs() > 0.995).count();
                            assert!(hard < 24, "{k:?}{i} хрипит: {hard}");
                            if LOOPS.iter().all(|l| l.0 != k) {
                                assert!(s.last().unwrap().abs() < peak * 0.06, "{k:?}{i} обрывается");
                            } else {
                                let jump = s.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
                                assert!((s[0] - s[s.len() - 1]).abs() <= jump, "{k:?} щёлкает на стыке");
                            }
                        }
                    }
                });
            }
        });
    }

    /// Послушать ушами: SOUNDS=папка cargo test --release -p night-siege sounds_to_files.
    #[test]
    fn sounds_to_files() {
        let Ok(dir) = std::env::var("SOUNDS") else { return };
        let save = |name: &str, s: &[f32]| std::fs::write(format!("{dir}/{name}.wav"), wav(s, 1)).expect("папка для звуков");
        let mut r = Rng::new(5);
        // Одна запись с другой скоростью ложится на дорожку с этой секунды.
        let put = |out: &mut Vec<f32>, at: f32, s: &[f32], gain: f32, speed: f32| {
            let from = (at * RATE as f32) as usize;
            out.resize(out.len().max(from + (s.len() as f32 / speed) as usize + 1), 0.0);
            for (j, v) in out[from..].iter_mut().enumerate().take_while(|(j, _)| (*j as f32 * speed) as usize + 1 < s.len()) {
                let at = j as f32 * speed;
                *v += (s[at as usize] + (s[at as usize + 1] - s[at as usize]) * at.fract()) * gain;
            }
        };
        let bank: Vec<Vec<Vec<f32>>> = ALL.iter().map(|k| voices(*k)).collect();
        let mut pick = |k: Kind| bank[k as usize][r.range(0, bank[k as usize].len() as i32) as usize].clone();
        // Человек идёт по каждой поверхности и бежит: 3,2 блока в секунду, шаг каждые 1,9 блока; 5,6 и 2,6.
        for (name, b) in [("asphalt", B::Asphalt), ("lino", B::Lino), ("wood", B::Parquet), ("rug", B::Carpet), ("grass", B::Grass), ("leaves", B::Leaves), ("dirt", B::Dirt), ("gravel", B::Gravel), ("snow", B::Snow), ("metal", B::Metal), ("water", B::Water)] {
            let ((k, rustle), mut out) = (ground(b, Shoe::Sneaker), vec![]);
            for i in 0..16 {
                let (at, gain) = if i < 8 { (i as f32 * 1.9 / 3.2, 0.8) } else { (4.75 + (i - 8) as f32 * 2.6 / 5.6, 1.3) };
                put(&mut out, at, &pick(k), gain * k.level().0 * 3.0, 1.0);
                if rustle > 0.0 {
                    put(&mut out, at, &pick(Kind::Rustle), gain * rustle * Kind::Rustle.level().0 * 3.0, 1.0);
                }
            }
            save(&format!("walk-{name}"), &out);
        }
        // Все виды мёртвых идут по асфальту.
        let mut out = vec![];
        for (n, breed) in horde_breeds().into_iter().enumerate() {
            let g = gait(&body(n as u32, 0.0, breed));
            for i in 0..5 {
                let (at, bad) = (n as f32 * 4.0 + i as f32 * 0.65, g.limp && i % 2 == 0);
                let k = ground(B::Asphalt, g.shoe).0;
                put(&mut out, at, &pick(k), 0.7 * g.gain * if bad { 0.45 } else { 1.0 }, g.speed);
                if g.drag > 0.0 && (bad || !g.limp && i % 2 == 1) {
                    put(&mut out, at + 0.1, &pick(Kind::Drag), 0.6 * g.drag, 1.0);
                }
            }
        }
        save("walk-dead", &out);
        // Оружие: взмах, тело, дерево, камень, железо. Потом стволы.
        for i in [Item::Knife, Item::Machete, Item::Axe, Item::Bat, Item::Crowbar, Item::Sledge] {
            let mut out = vec![];
            for (n, all) in [wound(Some(i)), bash(Some(i), B::Door), bash(Some(i), B::Brick), bash(Some(i), B::Metal)].into_iter().enumerate() {
                let (k, g, s) = swish(Some(i));
                put(&mut out, n as f32 * 1.6, &pick(k), g * k.level().0, s);
                all.iter().for_each(|&(k, g, s)| put(&mut out, n as f32 * 1.6 + 0.22, &pick(k), g * k.level().0, s));
            }
            save(&format!("arm-{i:?}"), &out);
        }
        let mut out = vec![];
        for (n, i) in [Item::Pistol, Item::Pistol45, Item::Revolver, Item::Shotgun, Item::Sawnoff, Item::Carbine, Item::Rifle, Item::MachineGun].into_iter().enumerate() {
            (0..2).for_each(|j| put(&mut out, n as f32 * 3.0 + j as f32 * 0.8, &pick(Kind::gun(Some(i))), 0.8, 1.0));
        }
        save("guns", &out);
        // Одни и те же шаги, удар в дверь и слова на улице, в квартире, на лестнице и за стеной.
        let mut walk = vec![0.0; RATE as usize * 9];
        (0..6).for_each(|i| put(&mut walk, i as f32 * 0.48, &pick(Kind::Step), 0.35, 1.0));
        put(&mut walk, 3.2, &pick(Kind::Pound), 0.7, 1.0);
        put(&mut walk, 4.6, &even(voice::speak("Он на втором этаже. Поднимаемся.", 7)), 0.8, 1.0);
        for (name, wall, room) in [("street", None, Room::OPEN), ("flat", None, Room::like(2.6, 0.55, 0.15)), ("stairs", None, Room::like(2.8, 1.5, 0.35)), ("wall", veil(4.0, 1), Room::like(2.6, 0.55, 0.15))] {
            save(&format!("scene-{name}"), &Clip { s: pack(&walk), wall, room }.decoder().collect::<Vec<f32>>());
        }
    }

    /// Шаг — короткое касание: через четверть секунды от него почти ничего не остаётся, и среди вариантов нет одинаковых.
    /// Самого низа, как в ударе по двери, в нём нет. С длинным хвостом один человек звучит как толпа в ногу.
    #[test]
    fn steps_are_short_and_differ() {
        for k in FLOORS {
            let all = voices(k);
            assert!(all.len() >= 10, "{k:?}: {}", all.len());
            for (i, s) in all.iter().enumerate() {
                assert!((0.15..0.52).contains(&(s.len() as f32 / RATE as f32)), "{k:?}{i}");
                let tail = power(&s[s.len().min(RATE as usize / 4)..]) / power(s);
                assert!(tail < if matches!(k, Kind::Rustle) { 0.6 } else if matches!(k, Kind::Snow | Kind::Iron | Kind::Splash | Kind::Rug) { 0.25 } else { 0.05 }, "{k:?}{i}: хвост {tail}");
                assert!(all[..i].iter().all(|o| o.iter().zip(s).map(|(a, b)| (a - b).abs()).sum::<f32>() > 10.0), "{k:?}{i} повторяется");
            }
        }
    }

    /// Кто идёт, слышно: полы звучат каждый своим, ботинки не путаются с кроссовками, раненый волочит ногу, тяжёлый ступает ниже.
    #[test]
    fn every_walker_has_a_gait() {
        assert_eq!(ground(B::Asphalt, Shoe::Sneaker).0, Kind::Step);
        assert_eq!(ground(B::Asphalt, Shoe::Boot).0, Kind::Boot);
        assert_eq!(ground(B::Parquet, Shoe::Boot).0, Kind::Plank);
        assert!(ground(B::Leaves, Shoe::Sneaker).1 > ground(B::Grass, Shoe::Sneaker).1 && ground(B::Dirt, Shoe::Sneaker).1 == 0.0);
        let of = |b| gait(&body(1, 0.0, b));
        assert!(of(Breed::Heavy).speed < of(Breed::Plain).speed * 0.85 && of(Breed::Heavy).gain > of(Breed::Plain).gain * 1.5);
        assert!(of(Breed::Hurt).limp && of(Breed::Hurt).drag >= 1.0 && of(Breed::Fresh).drag == 0.0);
        let lame = Walker { lame: true, ..body(1, 0.0, Breed::Soldier) };
        assert!(gait(&lame).limp && gait(&lame).shoe == Shoe::Boot);
    }

    /// У каждого ствола и у каждого холодного оружия свой голос, и по каждому материалу он другой.
    #[test]
    fn every_weapon_sounds_its_own_way() {
        let guns = [Item::Pistol, Item::Pistol45, Item::Revolver, Item::Shotgun, Item::Sawnoff, Item::Carbine, Item::Rifle, Item::MachineGun].map(|i| Kind::gun(Some(i)));
        assert!(guns.iter().enumerate().all(|(i, k)| k.shot() && !guns[..i].contains(k)));
        let arms = [Item::Knife, Item::Machete, Item::Bat, Item::Crowbar, Item::Axe, Item::Sledge].map(Some);
        for (n, a) in arms.iter().enumerate() {
            let mine = [wound(*a), bash(*a, B::Door), bash(*a, B::Brick), bash(*a, B::Metal)];
            assert!(mine.iter().enumerate().all(|(i, m)| !mine[..i].contains(m)), "{a:?}");
            assert!(arms[..n].iter().all(|o| wound(*o) != wound(*a) && swish(*o) != swish(*a)), "{a:?}");
        }
    }

    /// Толпа: вблизи каждый шагает сам, общий топот начинается с десятка и растёт с числом.
    #[test]
    fn a_crowd_swells_with_its_number() {
        let crowd = |n: u32| throng(&(0..n).map(|i| Walker { speed: 1.0, ..body(i, 12.0 + i as f32 * 0.1, Breed::Plain) }).collect::<Vec<_>>(), Vec3::ZERO, true);
        assert_eq!(crowd(FEET as u32).0, 0.0);
        assert!(crowd(60).0 > crowd(20).0 * 2.0 && crowd(300).0 <= 1.0);
        assert!(crowd(60).1.x > 3.0, "толпа справа, и звук справа");
        assert_eq!(throng(&[body(1, 5.0, Breed::Plain); 40], Vec3::ZERO, true).0, 0.0);
    }

    /// Чем дальше и чем больше стен, тем глуше.
    #[test]
    fn far_is_dull() {
        assert_eq!(veil(3.0, 0), None);
        let all = [veil(30.0, 0), veil(80.0, 0), veil(5.0, 1), veil(5.0, 2), veil(5.0, 3)].map(|v| v.unwrap());
        assert!(all.windows(2).all(|w| w[0] > w[1]), "{all:?}");
    }

    fn horde_breeds() -> [Breed; 8] {
        [Breed::Plain, Breed::Police, Breed::Soldier, Breed::Hurt, Breed::Fresh, Breed::Heavy, Breed::Blind, Breed::Sharp]
    }
    fn body(id: u32, x: f32, breed: Breed) -> Walker {
        Walker { id, p: [x, 0.0, 0.0], yaw: 0.0, hit: false, walk: 0.0, speed: 0.0, windup: 0.0, stun: 0.0, hunting: false, searching: false, dead: false, breed, lame: false, asleep: false, hush: false }
    }

    /// Говорят трое ближайших живых: первый в полный голос и сразу, дальние молчат.
    #[test]
    fn the_nearest_body_speaks() {
        let body = |id: u32, x: f32, dead: bool| Walker { id, p: [x, 0.0, 0.0], yaw: 0.0, hit: false, walk: 0.0, speed: 0.0, windup: 0.0, stun: 0.0, hunting: false, searching: false, dead, breed: sim::Breed::Plain, lame: false, asleep: false, hush: id == 6 };
        // Шестой ближе всех, но сидит в засаде.
        let all = [body(6, 2.0, false), body(0, 20.0, false), body(1, 3.0, true), body(2, 9.0, false), body(3, 80.0, false), body(4, 25.0, false), body(5, 12.0, false)];
        let lines = mouths(&all, Vec3::ZERO);
        assert_eq!(lines.iter().map(|l| l.id).collect::<Vec<_>>(), [2, 5, 0]);
        assert!(lines[0].wait == 0.0 && lines[0].gain > lines[1].gain);
        assert!(mouths(&all[4..5], Vec3::ZERO).is_empty());
    }

    /// Вся цепочка в настоящей партии: улей сказал, строка пришла в журнал, голос звучит из ближайшего тела и идёт за ним.
    #[test]
    fn the_hive_is_heard_from_a_body() {
        use bevy::state::app::StatesPlugin;
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default(), bevy::audio::AudioPlugin::default(), StatesPlugin, plugin, crate::music::plugin)).insert_state(Phase::Loading).add_message::<AppLifecycle>();
        let mut s = Session::here(sim::Setup::new(3, &sim::Rules::standard())).expect("город");
        s.stage(&Stage { body: Some(5.0), say: Some("старые слова".into()), ..default() });
        let eye = Vec3::from(s.now().people[0].p) + Vec3::Y * 1.6;
        app.insert_resource(s).insert_resource(Settings::default()).insert_resource(News::default()).init_resource::<crate::finale::Film>().init_resource::<crate::hands::Moves>();
        app.world_mut().spawn((Eye, Transform::from_translation(eye), SpatialListener::new(0.3)));
        app.update();
        app.insert_state(Phase::Play);
        fn turn(app: &mut App, until: impl Fn(&[Vec3]) -> bool) -> Vec<Vec3> {
            let mut now = vec![];
            for _ in 0..400 {
                app.update();
                now = app.world_mut().query_filtered::<&Transform, With<Mouth>>().iter(app.world()).map(|t| t.translation).collect();
                if until(&now) {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            now
        }
        // Что сказано до начала, не повторяется.
        assert!(turn(&mut app, |m| !m.is_empty()).is_empty());
        app.world_mut().resource_mut::<Session>().step(0.05, default());
        app.world_mut().resource_mut::<Session>().stage(&Stage { say: Some("Мы тебя видим.".into()), ..default() });
        let heard = turn(&mut app, |m| !m.is_empty());
        let body = |app: &App, k: usize| Vec3::from(app.world().resource::<Session>().now().bodies[k].p) + LIPS;
        assert!(heard.iter().any(|m| m.distance(body(&app, 0)) < 0.1), "{heard:?} {}", body(&app, 0));
        // Тело отошло, и голос с ним.
        app.world_mut().resource_mut::<Session>().stage(&Stage { body: Some(9.0), ..default() });
        let heard = turn(&mut app, |_| true);
        assert!(heard.iter().any(|m| m.distance(body(&app, 0)) < 0.1), "{heard:?} {}", body(&app, 0));
    }

    /// Удары в соседнем доме не слышны, в своём подъезде слышны.
    #[test]
    fn far_pounding_is_silent() {
        assert!(loud(Kind::Pound, 8.0, 1) > FAINT * 4.0);
        assert!(loud(Kind::Pound, 45.0, 0) < FAINT);
        assert!(loud(Kind::Pound, 30.0, 2) < FAINT);
    }

    #[test]
    fn walls_are_counted_once_each() {
        let mut w = World::empty();
        for y in 0..5 {
            for z in 0..9 {
                // Стена в два блока и ещё одна в один.
                [3, 4, 8].into_iter().for_each(|x| w.put(x, y, z, B::Brick));
            }
        }
        let eye = Vec3::new(1.5, 2.5, 4.5);
        assert_eq!([2.5, 6.5, 11.5].map(|x| walls(&w, eye, Vec3::new(x, 2.5, 4.5))), [0, 1, 2]);
        // По самой стене бьют: она не преграда.
        assert_eq!(walls(&w, eye, Vec3::new(3.5, 2.5, 4.5)), 0);
    }
}
