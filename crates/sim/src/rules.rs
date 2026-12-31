//! Данные игры из data/*.ron: предметы, оружие, потребности, шум, добыча, поведение улья.
//! Файлы встроены в программу при сборке; `Rules::load` читает их из папки, чтобы подбирать баланс без пересборки.
use crate::Aim;
use crate::{By, DIFFICULTIES, Difficulty, Gate, HOUR, Hurt, Item, Part, Setup, Sky};
use citygen::{Kind, Theme};
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap};
use std::hash::Hash;
use std::path::Path;
use world::{B, Fx};

#[derive(Deserialize, Clone, Debug)]
pub struct ItemSpec {
    pub name: String,
    #[serde(default = "one")]
    pub pack: u32,
    #[serde(default)]
    pub food: f32,
    #[serde(default)]
    pub water: f32,
    #[serde(default)]
    pub hp: f32,
    #[serde(default)]
    pub empty: Option<Item>,
    #[serde(default)]
    pub kg: f32,
    #[serde(default)]
    pub l: f32,
    /// Сколько секунд длится использование.
    #[serde(default)]
    pub secs: f32,
    /// Через сколько игровых часов от начала партии портится; 0 — не портится.
    #[serde(default)]
    pub fresh: f32,
    /// На сколько раз хватает целой; 0 — не расходуется по частям.
    #[serde(default)]
    pub uses: u32,
    /// Варят на горелке с бутылкой воды.
    #[serde(default)]
    pub cook: bool,
    /// Сырая вода: может отравить.
    #[serde(default)]
    pub raw: bool,
    /// Сколько ран перевязывает и какие.
    #[serde(default)]
    pub dress: u32,
    #[serde(default)]
    pub treats: Vec<Hurt>,
    #[serde(default)]
    pub tie: f32,
    #[serde(default)]
    pub germ: f32,
    #[serde(default)]
    pub illness: f32,
    #[serde(default)]
    pub poison_cure: f32,
    #[serde(default)]
    pub numb: f32,
    /// Одежда: сколько градусов греет.
    #[serde(default)]
    pub warm: f32,
    /// Сумка: сколько литров добавляет.
    #[serde(default)]
    pub room: f32,
}
fn one() -> u32 {
    1
}
impl ItemSpec {
    pub fn eaten(&self) -> bool {
        self.food > 0.0 || self.water > 0.0
    }
    pub fn medicine(&self) -> bool {
        self.dress > 0 || self.tie > 0.0 || self.germ > 0.0 || self.poison_cure > 0.0 || self.numb > 0.0
    }
}

#[derive(Deserialize)]
struct Items {
    items: HashMap<Item, ItemSpec>,
    car: Vec<(Item, u32)>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Weapon {
    pub reach: f32,
    pub damage: f32,
    pub cooldown: f32,
    /// Холодное: секунд от начала замаха до касания.
    #[serde(default)]
    pub lead: f32,
    #[serde(default)]
    pub aim: f32,
    #[serde(default)]
    pub stamina: f32,
    #[serde(default)]
    pub ammo: Vec<Item>,
    #[serde(default)]
    pub wear: f32,
    #[serde(default)]
    pub stealth: f32,
    #[serde(default)]
    pub thud: f32,
    /// Холодное: во сколько раз дольше обычного тело приходит в себя после удара.
    #[serde(default = "whole")]
    pub daze: f32,
    #[serde(default)]
    pub mag: u32,
    #[serde(default)]
    pub reload: f32,
    #[serde(default)]
    pub single: bool,
    #[serde(default)]
    pub spread: f32,
    #[serde(default)]
    pub kick: f32,
    /// За сколько секунд оружие поднимают к глазам и во сколько раз меньше тогда разброс и увод ствола.
    #[serde(default)]
    pub raise: f32,
    #[serde(default = "whole")]
    pub steady: f32,
    #[serde(default)]
    pub jam: f32,
    #[serde(default)]
    pub muffle: bool,
    #[serde(default)]
    pub speed: f32,
    #[serde(default)]
    pub draw: f32,
    #[serde(default)]
    pub sound: Option<Sound>,
}

impl Weapon {
    pub fn melee(&self) -> bool {
        self.ammo.is_empty()
    }
    /// Огнестрел: слышен далеко, улей узнаёт, что человек вооружён.
    pub fn gun(&self) -> bool {
        !self.melee() && self.speed <= 0.0
    }
}

/// Патрон.
#[derive(Deserialize, Clone, Debug)]
pub struct Round {
    #[serde(default = "whole")]
    pub damage: f32,
    #[serde(default = "one")]
    pub pellets: u32,
    #[serde(default)]
    pub spread: f32,
    pub near: f32,
}
fn whole() -> f32 {
    1.0
}
/// Множители урона по месту попадания.
#[derive(Deserialize, Clone, Debug)]
pub struct Zones {
    pub head: f32,
    pub head_melee: f32,
    pub leg: f32,
    pub leg_stun: f32,
    /// Насколько хромает тело, которому снесли в ногу всё здоровье: 1 — нога волочится. От меньшего урона меньше.
    pub leg_lame: f32,
    pub back: f32,
}
#[derive(Deserialize, Clone, Debug)]
pub struct ArrowBreak {
    pub body: f32,
    pub wall: f32,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Debug)]
pub struct Blast {
    pub radius: f32,
    pub damage: f32,
    /// В таком радиусе рушатся стены, вылетают железные двери, сварка и кладка.
    #[serde(default)]
    pub breach: f32,
}
#[derive(Deserialize, Clone, Copy, PartialEq, Debug)]
pub enum Throw {
    Shatter,
    Knock,
    Pop { fuse: f32, times: u32 },
    Burn,
    Fuse { secs: f32, blast: Blast },
}
#[derive(Deserialize, Clone, Copy, PartialEq, Debug)]
pub enum TrapKind {
    Jaws { damage: f32, hold: f32 },
    Mine { reach: f32, blast: Blast },
    Remote { range: f32, blast: Blast },
    Clock { delay: f32, rings: f32, sound: Sound },
    Tank { blast: Blast },
    Siren { reach: f32, rest: f32 },
}
#[derive(Deserialize, Clone, Copy, PartialEq, Debug)]
pub struct TrapSpec {
    pub secs: f32,
    pub kind: TrapKind,
}
#[derive(Deserialize, Clone, Debug)]
pub struct Flame {
    pub radius: f32,
    pub secs: f32,
    pub body: f32,
    pub player: f32,
}
#[derive(Deserialize, Clone, Debug)]
pub struct Bombs {
    pub throw_speed: f32,
    pub throws: BTreeMap<Item, Throw>,
    pub hit: f32,
    pub fire: Flame,
    pub traps: BTreeMap<Item, TrapSpec>,
}

/// Способ войти: смысл полей описан в data/ways.ron.
#[derive(Deserialize, Clone, Debug)]
pub struct Way {
    pub gates: Vec<Gate>,
    pub by: By,
    pub how: String,
    pub secs: f32,
    pub noise: f32,
    #[serde(default = "knock")]
    pub sound: Sound,
    #[serde(default)]
    pub knock: bool,
    #[serde(default)]
    pub breaks: f32,
    #[serde(default)]
    pub open: bool,
}

fn knock() -> Sound {
    Sound::Knock
}
#[derive(Deserialize, Clone, Debug)]
pub struct PropRules {
    pub secs: f32,
    pub reach: i32,
}
#[derive(Deserialize, Clone, Debug)]
pub struct RopeRules {
    pub secs: f32,
    pub coil: f32,
    pub len: i32,
}
#[derive(Deserialize, Clone, Debug)]
pub struct Ways {
    #[serde(rename = "ways")]
    pub list: Vec<Way>,
    pub loose: f32,
    pub prop: PropRules,
    pub rope: RopeRules,
    pub mat: f32,
    pub splash: f32,
}

/// Где лежат ключи от квартир: смысл полей описан в data/keys.ron.
#[derive(Deserialize, Clone, Debug)]
pub struct KeyRules {
    pub share: f32,
    pub spots: KeySpots,
    pub sign: f32,
    pub bundle: f32,
}
#[derive(Deserialize, Clone, Debug)]
pub struct KeySpots {
    pub mat: f32,
    pub mail: f32,
    pub neighbour: f32,
    pub body: f32,
    pub trunk: f32,
}

#[derive(Deserialize)]
struct Weapons {
    fists: Weapon,
    weapons: HashMap<Item, Weapon>,
    rounds: HashMap<Item, Round>,
    zones: Zones,
    arrow_break: ArrowBreak,
    muffled: f32,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Start {
    pub hp: f32,
    pub food: f32,
    pub water: f32,
    pub stamina: f32,
    pub tired: f32,
}
#[derive(Deserialize, Clone, Debug)]
pub struct Stamina {
    pub run: f32,
    pub swim: f32,
    pub walk: f32,
    pub rest: f32,
    pub run_min: f32,
    pub jump: f32,
    pub jump_min: f32,
    pub vault: f32,
}
#[derive(Deserialize, Clone, Debug)]
pub struct SleepRules {
    pub tire: f32,
    pub restore: f32,
    pub sleepy: f32,
    pub bed: f32,
    pub bag: f32,
    pub floor: f32,
    pub fast: u32,
    pub hear: f32,
    pub thrift: f32,
}
#[derive(Deserialize, Clone, Debug)]
pub struct Cold {
    pub mean: f32,
    pub swing: f32,
    pub roof: f32,
    pub wet: f32,
    pub run: f32,
    pub bag: f32,
    pub comfort: f32,
    pub chill: f32,
    pub slow: f32,
    pub dry: f32,
    pub shiver: f32,
    pub freeze: f32,
    pub hp: f32,
    pub illness: f32,
}
#[derive(Deserialize, Clone, Debug)]
pub struct Load {
    pub pockets: f32,
    pub easy: f32,
    pub max: f32,
    pub slow: f32,
    pub loud: f32,
}
#[derive(Deserialize, Clone, Debug)]
pub struct BoardRules {
    pub secs: f32,
    pub hp: f32,
    pub layers: u32,
    pub reach: i32,
}
/// Шанс отравиться и насколько сильно.
#[derive(Deserialize, Clone, Debug)]
pub struct Taint {
    pub chance: f32,
    pub dose: f32,
}
#[derive(Deserialize, Clone, Debug)]
pub struct Slime {
    pub smear: f32,
    pub fade: f32,
    pub fade_wet: f32,
}
#[derive(Deserialize, Clone, Debug)]
pub struct Fall {
    pub safe: f32,
    pub damage: f32,
}
#[derive(Deserialize, Clone, Debug)]
pub struct Needs {
    pub start: Start,
    pub hunger: f32,
    pub thirst: f32,
    pub thirst_run: f32,
    pub parch: f32,
    pub starve: f32,
    pub heal: f32,
    pub heal_above: f32,
    pub stamina: Stamina,
    pub sleep: SleepRules,
    pub cold: Cold,
    pub load: Load,
    pub boards: BoardRules,
    pub tap: f32,
    pub sip: f32,
    pub raw: Taint,
    pub rotten: Taint,
    pub slime: Slime,
    pub fall: Fall,
}

/// Удар тела улья.
#[derive(Deserialize, Clone, Debug)]
pub struct Bite {
    pub parts: Vec<(Part, f32)>,
    pub head: f32,
    pub cut: f32,
    pub fracture: f32,
    pub size: (f32, f32),
    pub infect: f32,
    pub dose: f32,
    pub cloth: f32,
}
/// Скорость заживления: перевязано и нет.
#[derive(Deserialize, Clone, Debug)]
pub struct Mend {
    pub dressed: f32,
    pub bare: f32,
}
#[derive(Deserialize, Clone, Debug)]
pub struct Revive {
    pub secs: f32,
    pub work: f32,
    pub bandage: f32,
    pub medkit: f32,
    pub wait: f32,
}
#[derive(Deserialize, Clone, Debug)]
pub struct HealthRules {
    pub bite: Bite,
    pub revive: Revive,
    pub fall_from: f32,
    pub fall_break: f32,
    pub cut: Mend,
    pub fracture: Mend,
    pub bruise: Mend,
    pub burn: Mend,
    pub still: f32,
    pub asleep: f32,
    pub blood: f32,
    pub burn_hp: f32,
    pub dirty: f32,
    pub germ: f32,
    pub illness_fade: f32,
    pub illness_bad: f32,
    pub illness_hp: f32,
    pub poison_fade: f32,
    pub poison_hp: f32,
    pub poison_water: f32,
}

/// Звуки, которые слышит улей.
#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Sound {
    Steps,
    Stomp,
    Fall,
    Door,
    Hammer,
    Window,
    Bottle,
    Engine,
    Shot,
    Knock,
    Pound,
    Rustle,
    Vault,
    Rifle,
    Bow,
    Thud,
    Reload,
    Stone,
    Firecracker,
    Fire,
    Blast,
    Snare,
    Alarm,
    Boombox,
    Siren,
    /// Двигают шкаф.
    Drag,
    /// Радиус у вещи с полосы (story.ron).
    Haul,
    Generator,
    Plane,
}
pub const SOUNDS: [Sound; 29] = [Sound::Steps, Sound::Stomp, Sound::Fall, Sound::Door, Sound::Hammer, Sound::Window, Sound::Bottle, Sound::Engine, Sound::Shot, Sound::Knock, Sound::Pound, Sound::Rustle, Sound::Vault, Sound::Rifle, Sound::Bow, Sound::Thud, Sound::Reload, Sound::Stone, Sound::Firecracker, Sound::Fire, Sound::Blast, Sound::Snare, Sound::Alarm, Sound::Boombox, Sound::Siren, Sound::Drag, Sound::Haul, Sound::Generator, Sound::Plane];

#[derive(Deserialize, Clone, Debug)]
pub struct SoundSpec {
    pub label: String,
    pub radius: f32,
    #[serde(default)]
    pub crouch: Option<f32>,
    #[serde(default)]
    pub quiet: bool,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Table {
    pub block: B,
    #[serde(default)]
    pub places: Vec<Kind>,
    pub items: Vec<(Item, f32)>,
}
#[derive(Deserialize, Clone, Debug)]
pub struct ThemeTable {
    pub theme: Theme,
    #[serde(default)]
    pub blocks: Vec<B>,
    pub items: Vec<(Item, f32)>,
}
#[derive(Deserialize, Clone, Debug)]
pub struct Chance {
    pub places: Vec<Kind>,
    pub chance: f32,
}
#[derive(Deserialize, Clone, Debug)]
pub struct Spread {
    pub item: Item,
    pub places: Vec<Kind>,
    pub count: usize,
}
/// Вещь, которая найдётся в каждом таком здании, если там не нашлось никакого ствола.
#[derive(Deserialize, Clone, Debug)]
pub struct Duty {
    pub item: Item,
    pub block: B,
    pub places: Vec<Kind>,
}
#[derive(Deserialize, Clone, Debug)]
pub struct KeySpot {
    pub block: B,
    pub min: i32,
    pub max: i32,
}
#[derive(Deserialize, Clone, Debug)]
pub struct Loot {
    pub search: f32,
    pub tables: Vec<Table>,
    pub themes: Vec<ThemeTable>,
    pub robbed: f32,
    pub pick: Chance,
    pub spread: Vec<Spread>,
    pub duty: Duty,
    /// Запас главного участка полиции и сколько чего: раскладывается поровну по его железным шкафам.
    pub arsenal: Vec<(Item, u32)>,
    pub key: KeySpot,
    pub start: Vec<Item>,
    /// Что у человека с собой в начале и сколько.
    pub carry: Vec<(Item, u32)>,
}

/// Насколько человек заметен для тел: смысл чисел описан в data/sight.ron.
#[derive(Deserialize, Clone, Debug)]
pub struct Sight {
    pub far: f32,
    pub night: f32,
    pub roof: f32,
    pub dark: f32,
    pub crouch: f32,
    pub prone: f32,
    pub run: f32,
    pub wet: f32,
    pub least: f32,
    pub lamp: Lamp,
}
#[derive(Deserialize, Clone, Debug)]
pub struct Lamp {
    pub far: f32,
    pub vis: f32,
}

/// Где в городе сам собой раздаётся шум.
#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Nook {
    Door,
    /// Целое окно; у высокого дома оно может быть на любом этаже.
    Window,
    /// Кухня, у холодильника.
    Kitchen,
    /// Брошенная машина.
    Car,
    /// Крыша дома.
    Roof,
    /// Дерево.
    Tree,
    /// Улица или двор под открытым небом.
    Yard,
}
/// Шум самого города: смысл чисел описан в data/stray.ron.
#[derive(Deserialize, Clone, Debug)]
pub struct StrayKind {
    pub label: String,
    pub radius: f32,
    pub at: Nook,
    pub fx: Fx,
    pub weight: f32,
    #[serde(default)]
    pub times: Option<(u32, u32)>,
    #[serde(default)]
    pub gap: f32,
    /// Стекло и правда выпадает из окна.
    #[serde(default)]
    pub breaks: bool,
}
#[derive(Deserialize, Clone, Debug)]
pub struct StrayRules {
    pub every: f32,
    pub night: f32,
    pub storm: f32,
    pub kinds: Vec<StrayKind>,
}

/// Непогода: смысл чисел описан в data/weather.ron.
#[derive(Deserialize, Clone, Debug)]
pub struct Front {
    pub sky: Sky,
    pub weight: f32,
    pub hours: (f32, f32),
    pub power: (f32, f32),
    pub from: (f32, f32),
}
#[derive(Deserialize, Clone, Debug)]
pub struct Drift {
    pub cloud: f32,
    pub rain: f32,
    pub fog: f32,
}
#[derive(Deserialize, Clone, Debug)]
pub struct Veil {
    pub rain: f32,
    pub fog: f32,
    pub near: f32,
}
#[derive(Deserialize, Clone, Debug)]
pub struct Hush {
    pub quiet: f32,
    pub loud: f32,
    pub roof: f32,
}
#[derive(Deserialize, Clone, Debug)]
pub struct Thunder {
    pub every: (f32, f32),
    pub far: (f32, f32),
    pub lasts: f32,
    pub hush: f32,
    pub speed: f32,
}
#[derive(Deserialize, Clone, Debug)]
pub struct Soak {
    pub secs: f32,
    pub most: f32,
    pub chill: f32,
}
#[derive(Deserialize, Clone, Debug)]
pub struct WeatherRules {
    pub first: (f32, f32),
    pub gap: (f32, f32),
    pub fronts: Vec<Front>,
    pub pace: Drift,
    pub sight: Veil,
    pub gloom: f32,
    pub hush: Hush,
    pub thunder: Thunder,
    pub soak: Soak,
    pub fill: f32,
}

/// Границы настройки и обычное значение.
#[derive(Deserialize, Clone, Debug)]
pub struct Scale {
    pub min: f32,
    pub max: f32,
    pub usual: f32,
}
/// Уровень сложности: насколько умён улей и внимательны тела. Вещей, урона и голода он не меняет.
#[derive(Deserialize, Clone, Debug)]
pub struct Level {
    pub name: String,
    /// Чем ведут себя иначе, словами для экрана создания партии.
    pub about: String,
    /// На какой ступени умения улей начинает и через сколько суток поднимается на следующую (crates/hive/src/skill.rs).
    pub first: u32,
    pub learn: f32,
    /// Во сколько раз больше обычного стай он ведёт сам (`minds`).
    pub minds: f32,
    /// У самолёта: секунд между волнами и за сколько секунд до взлёта бросаются все, кто собрался.
    pub pause: f32,
    pub last: f32,
    /// На сколько секунд раньше бросаются все с каждым следующим человеком.
    pub early: f32,
    /// Погоня: с какого расстояния держит цель, с какого зовут на помощь и сколько тел собирают (`Eyes`).
    pub chase: f32,
    pub help: f32,
    pub most: usize,
    /// Сколько тел идёт проверять шум или труп (`Reflex`).
    pub reflex: usize,
    /// Насколько заметны люди и далеко ли слышен их шум.
    pub notice: f32,
    pub hearing: f32,
}
impl Level {
    /// За сколько секунд до взлёта бросаются все, кто собрался, когда людей столько.
    pub fn charge(&self, people: usize) -> f32 {
        self.last + self.early * (people.max(1) - 1) as f32
    }
    /// Ступень умения улья в такой день.
    pub fn skill(&self, day: u32) -> u32 {
        (self.first + ((day.max(1) - 1) as f32 / self.learn) as u32).clamp(1, horde::TOP)
    }
}
#[derive(Deserialize, Clone, Debug)]
pub struct Modes {
    goals: HashMap<Aim, String>,
    aims: HashMap<Aim, String>,
    pub day: Scale,
    pub density: Scale,
    levels: HashMap<Difficulty, Level>,
}
impl Modes {
    /// Цель партии словами.
    pub fn goal(&self, a: Aim) -> &str {
        &self.goals[&a]
    }
    /// Название режима.
    pub fn aim(&self, a: Aim) -> &str {
        &self.aims[&a]
    }
    pub fn level(&self, d: Difficulty) -> &Level {
        &self.levels[&d]
    }
}

/// Все данные игры.
#[derive(Clone, Debug)]
pub struct Rules {
    /// По номеру предмета.
    pub items: Vec<ItemSpec>,
    /// Что поставить в машину и сколько.
    pub car: Vec<(Item, u32)>,
    pub fists: Weapon,
    /// По номеру предмета; None — не оружие.
    pub weapons: Vec<Option<Weapon>>,
    /// По номеру предмета; None — не патрон.
    pub rounds: Vec<Option<Round>>,
    pub zones: Zones,
    pub arrow_break: ArrowBreak,
    pub muffled: f32,
    pub bombs: Bombs,
    pub ways: Ways,
    pub keys: KeyRules,
    pub needs: Needs,
    pub health: HealthRules,
    /// По номеру звука.
    pub sounds: Vec<SoundSpec>,
    pub loot: Loot,
    pub sight: Sight,
    /// Поведение тел улья.
    pub horde: horde::Tuning,
    /// Шумы самого города.
    pub stray: StrayRules,
    /// Дальность зрения тел в погоне при ясном небе: в `horde` лежит поправленная на погоду.
    pub chase: f32,
    pub weather: WeatherRules,
    pub story: crate::story::StoryRules,
    pub modes: Modes,
    /// Сверка текста файлов данных: повтор партии возможен только с теми же данными.
    pub print: u64,
    /// Уровень сложности этой партии, до её начала — обычный.
    pub level: Level,
    /// Секунд на игровой час в этой партии.
    pub hour: f32,
}

const FILES: [(&str, &str); 16] = [
    ("items.ron", include_str!("../data/items.ron")),
    ("weapons.ron", include_str!("../data/weapons.ron")),
    ("ways.ron", include_str!("../data/ways.ron")),
    ("keys.ron", include_str!("../data/keys.ron")),
    ("bombs.ron", include_str!("../data/bombs.ron")),
    ("needs.ron", include_str!("../data/needs.ron")),
    ("health.ron", include_str!("../data/health.ron")),
    ("noise.ron", include_str!("../data/noise.ron")),
    ("loot.ron", include_str!("../data/loot.ron")),
    ("sight.ron", include_str!("../data/sight.ron")),
    ("horde.ron", include_str!("../data/horde.ron")),
    ("modes.ron", include_str!("../data/modes.ron")),
    ("hearing.ron", include_str!("../data/hearing.ron")),
    ("stray.ron", include_str!("../data/stray.ron")),
    ("weather.ron", include_str!("../data/weather.ron")),
    ("story.ron", include_str!("../data/story.ron")),
];

impl Rules {
    /// Данные, встроенные при сборке. Их проверяют тесты, поэтому здесь ошибки не бывает.
    pub fn standard() -> Self {
        Self::parse(|name| Ok(FILES.iter().find(|f| f.0 == name).map(|f| f.1.to_string()).unwrap_or_default())).expect("встроенные данные игры")
    }

    /// Данные из папки с файлами data/*.ron.
    pub fn load(dir: &Path) -> Result<Self, String> {
        Self::parse(|name| std::fs::read_to_string(dir.join(name)).map_err(|e| format!("{name}: {e}")))
    }

    fn parse(read: impl Fn(&str) -> Result<String, String>) -> Result<Self, String> {
        fn get<T: for<'a> Deserialize<'a>>(read: &impl Fn(&str) -> Result<String, String>, name: &str) -> Result<T, String> {
            ron::from_str(&read(name)?).map_err(|e| format!("{name}: {e}"))
        }
        let mut print = world::Digest::default();
        for (name, _) in FILES {
            // Git на Windows меняет концы строк, на данные это не влияет.
            read(name)?.replace('\r', "").hash(&mut print);
        }
        let print = print.value();
        let items: Items = get(&read, "items.ron")?;
        let weapons: Weapons = get(&read, "weapons.ron")?;
        let ways: Ways = get(&read, "ways.ron")?;
        let keys: KeyRules = get(&read, "keys.ron")?;
        let bombs: Bombs = get(&read, "bombs.ron")?;
        let needs: Needs = get(&read, "needs.ron")?;
        let health: HealthRules = get(&read, "health.ron")?;
        if health.bite.parts.is_empty() {
            return Err("health.ron: bite.parts пуст".into());
        }
        let sounds: HashMap<Sound, SoundSpec> = get(&read, "noise.ron")?;
        let loot: Loot = get(&read, "loot.ron")?;
        let sight: Sight = get(&read, "sight.ron")?;
        let horde: horde::Tuning = horde::Tuning { hearing: get(&read, "hearing.ron")?, ..get(&read, "horde.ron")? };
        let stray: StrayRules = get(&read, "stray.ron")?;
        if stray.kinds.is_empty() {
            return Err("stray.ron: kinds пуст".into());
        }
        let modes: Modes = get(&read, "modes.ron")?;
        let weather: WeatherRules = get(&read, "weather.ron")?;
        let story: crate::story::StoryRules = get(&read, "story.ron")?;
        if let Some(j) = citygen::JUNK.iter().find(|j| !story.junk.contains_key(j)) {
            return Err(format!("story.ron: нет {j:?}"));
        }
        if let Some(a) = crate::AIMS.iter().chain([&Aim::Car]).find(|a| !modes.goals.contains_key(a) || !modes.aims.contains_key(a)) {
            return Err(format!("modes.ron: нет режима {a:?}"));
        }
        if let Some(d) = DIFFICULTIES.iter().find(|d| !modes.levels.contains_key(d)) {
            return Err(format!("modes.ron: нет уровня сложности {d:?}"));
        }
        let all = |what: &str, have: usize| if have == crate::ALL_ITEMS.len() { Ok(()) } else { Err(format!("{what}: описаны не все предметы")) };
        all("items.ron", items.items.len())?;
        let mut by_item = vec![];
        for i in crate::ALL_ITEMS {
            by_item.push(items.items[&i].clone());
        }
        let mut list = vec![];
        for s in SOUNDS {
            list.push(sounds.get(&s).cloned().ok_or(format!("noise.ron: нет звука {s:?}"))?);
        }
        if !ways.list.iter().any(|w| w.gates.contains(&Gate::Lock) && w.by == By::Hands) {
            return Err("ways.ron: деревянную дверь должно быть можно открыть и без инструмента".into());
        }
        Ok(Rules {
            items: by_item,
            car: items.car,
            fists: weapons.fists,
            weapons: crate::ALL_ITEMS.iter().map(|i| weapons.weapons.get(i).cloned()).collect(),
            rounds: crate::ALL_ITEMS.iter().map(|i| weapons.rounds.get(i).cloned()).collect(),
            zones: weapons.zones,
            arrow_break: weapons.arrow_break,
            muffled: weapons.muffled,
            bombs,
            ways,
            keys,
            needs,
            health,
            sounds: list,
            loot,
            sight,
            chase: horde.eyes.chase,
            horde,
            stray,
            weather,
            story,
            print,
            level: modes.level(Difficulty::Normal).clone(),
            modes,
            hour: HOUR,
        })
    }

    /// Поправка на сложность и длину суток. Делается один раз, в начале партии.
    pub fn tune(&mut self, s: &Setup) {
        let l = self.modes.level(s.difficulty).clone();
        let n = &mut self.needs;
        // То, что идёт сутками, идёт по игровым часам: воды хватает на двое суток, какой бы длины они ни были.
        // Бег, кровь, холод и яд считаются в секундах и от длины суток не зависят.
        let slow = HOUR / s.hour();
        let h = &mut self.health;
        let mend = [&mut h.cut, &mut h.fracture, &mut h.bruise, &mut h.burn].into_iter().flat_map(|m| [&mut m.dressed, &mut m.bare]);
        let days = [&mut n.hunger, &mut n.thirst, &mut n.thirst_run, &mut n.parch, &mut n.starve, &mut n.heal, &mut n.sleep.tire, &mut n.sleep.restore, &mut h.germ, &mut h.illness_fade];
        for v in days.into_iter().chain(mend) {
            *v *= slow;
        }
        n.tap /= slow;
        self.items.iter_mut().for_each(|i| i.fresh /= slow);
        self.hour = s.hour();
        for s in &mut self.sounds {
            s.radius *= l.hearing;
            s.crouch = s.crouch.map(|r| r * l.hearing);
        }
        for n in &mut self.stray.kinds {
            n.radius *= l.hearing;
        }
        for w in &mut self.ways.list {
            w.noise *= l.hearing;
        }
        for w in self.weapons.iter_mut().flatten() {
            w.thud *= l.hearing;
        }
        let e = &mut self.horde.eyes;
        (e.chase, e.help, e.most) = (l.chase, l.help, l.most);
        (self.chase, self.horde.reflex.bodies) = (l.chase, l.reflex);
        self.horde.minds.iter_mut().for_each(|m| *m = (*m * l.minds).min(1.0));
        self.level = l;
    }

    pub fn item(&self, i: Item) -> &ItemSpec {
        &self.items[i as usize]
    }
    pub fn weapon(&self, i: Item) -> Option<&Weapon> {
        self.weapons[i as usize].as_ref()
    }
    pub fn sound(&self, s: Sound) -> &SoundSpec {
        &self.sounds[s as usize]
    }
}
