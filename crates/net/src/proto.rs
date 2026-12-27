//! Протокол: что лежит в пакетах и как сжаты числа.
//!
//! Пакет: «NS», версия протокола (2 байта), дальше `Packet` в записи postcard. Всё, что пришло
//! из сети, недоверенное: длина пакета и сообщений ограничена, числа проверяются здесь, а углы и
//! вектор движения передаются целыми, поэтому NaN и бесконечность в ввод попасть не могут.
use crate::far::Fail;
pub use citygen::GEN;
use save::report::Reject;
use serde::{Deserialize, Serialize};
use sim::{Act, Air, BREEDS, Blow, Breed, Drop, Fire, Health, Input, Item, Job, MAX_PLAYERS, Pile, Player, Rules, Setup, Size, Sleep, StoryView, Summary, Takeoff, Trap};
use std::collections::hash_map::RandomState;
use std::f32::consts::{FRAC_PI_2, TAU};
use std::hash::{BuildHasher, Hasher};
use std::sync::LazyLock;
use world::*;

/// Версия протокола. Поднимай при любом изменении типов этого файла.
pub const PROTO: u16 = 17;

/// Самый большой пакет: проходит без разбиения через любую домашнюю сеть.
pub const MTU: usize = 1200;
/// Самое длинное сообщение потока от сервера и от клиента.
pub const MAX_MSG: usize = 16 * 1024;
pub const MAX_ASK: usize = PIECE + 8;
/// Байт отчёта об ошибке в одной просьбе.
pub const PIECE: usize = 512;
/// Сколько тиков ввода клиент держит без подтверждения.
pub const MAX_PENDING: usize = 64;
/// Долей тика в `Body::Moves::seen`.
pub const SEEN: f64 = 8.0;
/// Долей тика в `State::lead`.
pub const EARLY: f32 = 16.0;
/// Записей в одном сообщении об изменении мира.
pub const MAX_BLOCKS: usize = 1000;
/// Вещей в одном сообщении: каждая до 60 байт.
pub const MAX_THINGS: usize = 200;
/// Ячеек в одном сообщении: в каждой до двадцати вещей со своим состоянием.
pub const MAX_PILES: usize = 12;

const MAGIC: [u8; 2] = *b"NS";

#[derive(Serialize, Deserialize, Debug)]
pub enum Packet {
    // Первые четыре вида понимают все версии: их порядок и поля не менять.
    /// «Кто здесь?» — ищет лобби.
    Find,
    Lobby(Lobby),
    Hello(Hello),
    Refuse { nonce: u64, why: Why },
    Welcome { nonce: u64, key: u64, token: u64 },
    Data(Data),
    Bye { key: u64, why: Why },
    /// «Где моё место?» — игрок с этим постоянным номером ищет партию, в которой уже играл.
    Seek { id: u64 },
    /// Его место свободно в партии с этим номером лобби.
    Yours { lobby: u64 },
}
const HELLO: u8 = 2;

/// Объявление лобби.
#[derive(Serialize, Deserialize, Debug)]
pub struct Lobby {
    pub id: u64,
    pub name: String,
    pub players: u8,
    pub max: u8,
    /// Можно войти: партия ещё не идёт.
    pub open: bool,
    pub gen_version: u32,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct Hello {
    /// Отличает повтор того же входа от нового.
    pub nonce: u64,
    pub name: String,
    /// Постоянный номер игрока на его компьютере: по нему он узнаётся в продолженной партии.
    pub id: u64,
    /// Жетон прошлого входа: вернуться на своё место.
    pub token: Option<u64>,
    pub gen_version: u32,
    /// Сверка данных игры (data/*.ron).
    pub rules: u64,
}

/// Почему не пустили или отключили. Новые причины — только в конец: отказ читают все версии.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Why {
    Version,
    Generator,
    Rules,
    Full,
    Started,
    World,
    Slow,
    Closed,
    Silent,
    Broken,
    Left,
    Crashed,
    Start,
    /// По коду через интернет не войти. Сервер такого не шлёт: до него дело не дошло.
    Code(Fail),
}
impl std::fmt::Display for Why {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(match self {
            Why::Code(why) => return why.fmt(f),
            Why::Version => "Разные версии игры. Обновите игру у всех до одной версии",
            Why::Generator => "Разные версии генератора города. Обновите игру у всех до одной версии",
            Why::Rules => "У вас другая сборка игры. Поставьте такую же, как у создателя",
            Why::Full => "В лобби нет мест",
            Why::Started => "Партия уже идёт, новых игроков в неё не берут",
            Why::World => "Город построился не таким, как у создателя. Поставьте у всех одну версию игры",
            Why::Slow => "Город строился слишком долго. Войдите в лобби ещё раз",
            Why::Closed => "Создатель закрыл партию",
            Why::Silent => "Сервер не отвечает. Проверьте сеть и разрешение в брандмауэре Windows",
            Why::Broken => "Пришли повреждённые данные, связь прервана. Войдите ещё раз",
            Why::Left => "Вы вышли из партии",
            Why::Crashed => "Партия остановилась из-за ошибки. Создатель может продолжить её с последнего сохранения",
            Why::Start => "Город не построился, партия не началась. Выберите другой номер города",
        })
    }
}

/// Пакет соединения: служебные поля потока, кусок потока, ввод или снимок.
#[derive(Serialize, Deserialize, Debug)]
pub struct Data {
    pub key: u64,
    /// Время отправки, мс.
    pub stamp: u16,
    /// Последнее время собеседника и сколько оно у нас пролежало: из них задержка сети.
    pub echo: u16,
    pub held: u8,
    /// Место куска в потоке и сколько байтов потока собеседника уже получено.
    pub at: u32,
    pub ack: u32,
    pub chunk: Vec<u8>,
    pub body: Body,
}

#[derive(Serialize, Deserialize, Debug)]
pub enum Body {
    None,
    /// Все неподтверждённые тики ввода подряд, первый с номером `first`. seen — какое время сервера было
    /// на экране при последнем из них, в долях тика `SEEN`.
    Moves { first: u32, seen: u32, list: Vec<Move> },
    State(Box<State>),
}

/// Ввод одного тика.
#[derive(Serialize, Deserialize, Clone, Copy, Default, Debug, PartialEq)]
pub struct Move {
    go: [i8; 2],
    yaw: u16,
    pitch: i16,
    keys: u16,
    /// Предметы едут номером через serde: список растёт в sim, протокол о нём не знает.
    item: Option<Item>,
    drop: Option<(Item, u16)>,
    scrap: Option<(Item, u16)>,
    slot: Option<u8>,
    shift: Option<(u8, u8, u16)>,
    from: Option<u8>,
}
/// Биты `keys`. Те, что в ONCE, срабатывают один раз и не повторяются, если следующий ввод опоздал.
const RUN: u16 = 1;
const CROUCH: u16 = 2;
const HOLD: u16 = 4;
const LIGHT: u16 = 8;
const JUMP: u16 = 16;
const PRESS: u16 = 32;
const ATTACK: u16 = 64;
const THROW: u16 = 128;
const BOARD: u16 = 256;
const CRAWL: u16 = 512;
const SLEEP: u16 = 1024;
const RELOAD: u16 = 2048;
const TRIGGER: u16 = 4096;
const SWITCH: u16 = 8192;
const AIM: u16 = 16384;
const ONCE: u16 = JUMP | PRESS | THROW | BOARD | SLEEP | RELOAD | TRIGGER | SWITCH;

impl Move {
    pub fn new(i: &Input) -> Self {
        // Без «..»: новое поле ввода не должно молча потеряться.
        let Input { go, yaw, pitch, run, crouch, jump, hold, press, attack, throw, board, light, item, slot, shift, from, crawl, sleep, drop, scrap, reload, trigger, switch, aim } = *i;
        let keys = [(run, RUN), (crouch, CROUCH), (hold, HOLD), (light, LIGHT), (jump, JUMP), (press, PRESS), (attack, ATTACK), (throw, THROW), (board, BOARD), (crawl, CRAWL), (sleep, SLEEP), (reload, RELOAD), (trigger, TRIGGER), (switch, SWITCH), (aim, AIM)];
        let len = math::hypot(go[0], go[1]).max(1.0);
        Move {
            // Приведение NaN к целому даёт 0.
            go: go.map(|v| (v / len * 127.0).round() as i8),
            yaw: ((yaw / TAU).rem_euclid(1.0) * 65536.0) as u32 as u16,
            pitch: (pitch.clamp(-FRAC_PI_2, FRAC_PI_2) / FRAC_PI_2 * 32767.0) as i16,
            keys: keys.iter().filter(|k| k.0).map(|k| k.1).sum(),
            item,
            drop: drop.map(|(i, n)| (i, n.min(u16::MAX as u32) as u16)),
            scrap: scrap.map(|(i, n)| (i, n.min(u16::MAX as u32) as u16)),
            slot,
            shift: shift.map(|(a, b, n)| (a, b, n.min(u16::MAX as u32) as u16)),
            from,
        }
    }
    pub fn input(&self) -> Input {
        let on = |b: u16| self.keys & b != 0;
        let go = self.go.map(|v| v as f32 / 127.0);
        let len = math::hypot(go[0], go[1]).max(1.0);
        Input {
            go: go.map(|v| v / len),
            yaw: self.yaw as f32 / 65536.0 * TAU,
            pitch: (self.pitch as f32 / 32767.0).max(-1.0) * FRAC_PI_2,
            run: on(RUN),
            crouch: on(CROUCH),
            jump: on(JUMP),
            hold: on(HOLD),
            press: on(PRESS),
            attack: on(ATTACK),
            throw: on(THROW),
            board: on(BOARD),
            light: on(LIGHT),
            item: self.item,
            slot: self.slot,
            shift: self.shift.map(|(a, b, n)| (a, b, n as u32)),
            from: self.from,
            crawl: on(CRAWL),
            sleep: on(SLEEP),
            drop: self.drop.map(|(i, n)| (i, n as u32)),
            scrap: self.scrap.map(|(i, n)| (i, n as u32)),
            reload: on(RELOAD),
            trigger: on(TRIGGER),
            switch: on(SWITCH),
            aim: on(AIM),
        }
    }
    /// В этом тике есть одноразовое нажатие: пропускать его нельзя.
    pub fn once(&self) -> bool {
        self.keys & ONCE != 0 || self.item.is_some() || self.drop.is_some() || self.scrap.is_some() || self.slot.is_some() || self.shift.is_some()
    }
    /// Стоит на месте.
    pub fn rests(&self) -> bool {
        self.go == [0, 0]
    }
    /// Этот тик можно пропустить, если сразу за ним идёт next: ни одно нажатие не потеряется.
    pub fn idle(&self, next: &Move) -> bool {
        !self.once() && self.keys & ATTACK & !next.keys == 0
    }
    /// То же самое без одноразовых нажатий: чем заменить опоздавший ввод.
    pub fn again(self) -> Self {
        Move { go: self.go, yaw: self.yaw, pitch: self.pitch, keys: self.keys & !ONCE, ..Default::default() }
    }
    /// Стоять, где стоял: связи нет слишком долго.
    pub fn still(self) -> Self {
        Move { yaw: self.yaw, pitch: self.pitch, keys: self.keys & (CROUCH | CRAWL | LIGHT), ..Default::default() }
    }
}

/// Сколько шагов в начале очереди пропустить, если owed уже сделаны без ввода. Сервер и клиент считают одинаково.
pub fn skips<'a>(owed: u8, queue: impl Iterator<Item = &'a Move> + Clone) -> usize {
    queue.clone().zip(queue.skip(1)).take(owed as usize).take_while(|(m, next)| m.idle(next)).count()
}

/// Снимок для одного игрока.
#[derive(Serialize, Deserialize, Debug)]
pub struct State {
    pub tick: u32,
    /// Последний исполненный тик ввода этого игрока.
    pub ack: u32,
    /// За сколько до своего тика пришёл исполненный ввод, в долях тика `EARLY`; меньше нуля — ввод опаздывает.
    pub lead: i8,
    /// Сколько шагов сервер уже сделал за человека, пока ввода не было: столько из неисполненных он пропустит, см. `skips`.
    pub owed: u8,
    pub time: f32,
    pub lived: f64,
    pub clock: f32,
    pub day: u32,
    /// Свет 0..1 и насколько этот игрок заметен: считает сервер, чтобы формула была одна.
    pub sun: f32,
    pub visible: f32,
    /// Тучи, дождь, туман: 255 — в полную силу.
    pub air: [u8; 3],
    pub me: Me,
    pub mates: Vec<MateState>,
    /// Брошенное и стрелы.
    pub bottles: Vec<Flight>,
    pub shafts: Vec<Flight>,
    /// Тела подряд, по `BODY` байт.
    pub bodies: Vec<u8>,
}

impl State {
    pub fn weather(&self) -> Air {
        let [cloud, rain, fog] = self.air.map(|v| v as f32 / 255.0);
        Air { cloud, rain, fog }
    }
}
pub fn air(a: Air) -> [u8; 3] {
    [a.cloud, a.rain, a.fog].map(|v| (v * 255.0).ceil() as u8)
}

/// Свой игрок без сжатия: клиент досчитывает от него свой ввод и должен получить те же числа.
#[derive(Serialize, Deserialize, Debug)]
pub struct Me {
    p: V3,
    lift: f32,
    vy: f32,
    /// Здоровье, еда, вода, силы, слизь, замах, вспышка боли, путь до звука шага, усталость, тепло, мокрая одежда, натяжение лука, увод ствола, поднято ли к глазам.
    v: [f32; 14],
    flags: u16,
    kills: u32,
    act: Option<Act>,
    asleep: Option<Sleep>,
    health: Health,
    fallen: Option<f32>,
    fell: Option<f64>,
    blow: Option<Blow>,
    hand: u8,
}
const HERE: usize = 9;
fn flags(p: &Player, here: bool) -> u16 {
    [p.ground, p.crouch, p.running, p.moving, p.wet, p.light, p.down, p.prone, p.asleep.is_some(), here].iter().enumerate().map(|(i, b)| (*b as u16) << i).sum()
}
fn set_flags(p: &mut Player, f: u16) {
    let on = |i: usize| f >> i & 1 == 1;
    (p.ground, p.crouch, p.running, p.moving, p.wet, p.light, p.down, p.prone) = (on(0), on(1), on(2), on(3), on(4), on(5), on(6), on(7));
    p.away = (!on(HERE)).then_some(0.0);
    p.asleep = on(8).then_some(Sleep { t: 0.0, faint: false, rest: 0.0 });
}

impl Me {
    pub fn new(p: &Player) -> Self {
        Me {
            p: p.p,
            lift: p.lift,
            vy: p.vy,
            v: [p.hp, p.food, p.water, p.stamina, p.slime, p.swing, p.hurt, p.step, p.tired, p.heat, p.soaked, p.draw, p.kick, p.sight],
            flags: flags(p, true),
            kills: p.kills,
            act: p.act,
            asleep: p.asleep,
            health: p.health.clone(),
            fallen: p.fallen,
            fell: p.fell,
            blow: p.blow,
            hand: p.hand,
        }
    }
    pub fn put(&self, p: &mut Player, r: &Rules) {
        p.p = self.p;
        p.lift = self.lift;
        p.vy = self.vy;
        set_flags(p, self.flags);
        [p.hp, p.food, p.water, p.stamina, p.slime, p.swing, p.hurt, p.step, p.tired, p.heat, p.soaked, p.draw, p.kick, p.sight] = self.v;
        p.kills = self.kills;
        // Подпись действия берётся из правил по номеру.
        p.act = self.act.filter(|a| inside(a.at) && !matches!(a.job, Job::Lock(n) if n >= r.ways.list.len()));
        p.asleep = self.asleep;
        p.health.clone_from(&self.health);
        p.fallen = self.fallen;
        p.fell = self.fell;
        p.blow = self.blow;
        let cells = std::mem::take(&mut p.cells);
        p.refill(cells, self.hand);
    }
}

/// Другой игрок.
#[derive(Serialize, Deserialize, Clone, Copy, Debug)]
pub struct MateState {
    pub k: u8,
    p: Point,
    yaw: u8,
    pitch: i8,
    flags: u16,
    hp: u8,
    swing: u8,
    draw: u8,
    weapon: Option<Item>,
    kills: u32,
    /// Лежит: сколько секунд ещё можно поднять.
    fallen: Option<u8>,
    /// Вещь в руке, если это не оружие, и чем занят: дело и сколько его пройдено. По ним рисуются руки.
    thing: Option<Item>,
    act: Option<(Job, u8)>,
}
/// Прицел поднят: у своего игрока он приходит числом, у чужого хватает этого.
const RAISED: usize = 10;
impl MateState {
    pub fn new(k: usize, p: &Player, here: bool) -> Self {
        MateState {
            k: k as u8,
            p: point(p.p),
            yaw: angle(p.yaw),
            pitch: (p.pitch / FRAC_PI_2 * 127.0) as i8,
            flags: flags(p, here) | ((p.sight > 0.0) as u16) << RAISED,
            hp: p.hp.clamp(0.0, 100.0).ceil() as u8,
            swing: (p.swing * 50.0) as u8,
            draw: (p.draw * 100.0) as u8,
            weapon: p.weapon,
            kills: p.kills,
            fallen: p.fallen.map(|t| t.ceil() as u8),
            thing: p.cells.get(p.hand as usize).and_then(|c| Some(c.as_ref()?.item)).filter(|i| !i.arm()),
            // Номера замков и дверей другим ни к чему: со стороны видно только, что человек возится руками.
            act: p.act.map(|a| (if matches!(a.job, Job::Use(_) | Job::Reload | Job::Vault) { a.job } else { Job::Search }, (a.done / a.need.max(0.01) * 250.0).clamp(0.0, 250.0) as u8)),
        }
    }
    /// Переносит состояние в игрока, отвечает, на связи ли он.
    pub fn put(&self, p: &mut Player) -> bool {
        p.p = spot(self.p);
        p.yaw = turn(self.yaw);
        p.pitch = self.pitch as f32 / 127.0 * FRAC_PI_2;
        p.hp = self.hp as f32;
        p.swing = self.swing as f32 / 50.0;
        p.draw = self.draw as f32 / 100.0;
        p.weapon = self.weapon;
        p.kills = self.kills;
        p.fallen = self.fallen.map(f32::from);
        set_flags(p, self.flags);
        p.sight = f32::from(self.flags >> RAISED & 1);
        p.cells = vec![self.thing.map(|item| Pile { item, n: 1, things: vec![] })];
        p.hand = 0;
        p.act = self.act.map(|(job, done)| Act { at: cell(p.p), job, done: done as f32 / 250.0, need: 1.0 });
        self.flags >> HERE & 1 == 1
    }
}

/// Летящая вещь.
#[derive(Serialize, Deserialize, Clone, Copy, Debug)]
pub struct Flight {
    p: Point,
    /// См/с.
    v: [i16; 3],
    pub item: Item,
}
impl Flight {
    pub fn new(p: V3, v: V3, item: Item) -> Self {
        Flight { p: point(p), v: v.map(|v| (v * 100.0) as i16), item }
    }
    /// Место и скорость через t секунд после снимка. Лежащее лежит.
    pub fn after(&self, t: f32, gravity: f32) -> (V3, V3) {
        let (p, v) = (spot(self.p), self.v.map(|v| v as f32 / 100.0));
        if self.v == [0; 3] {
            return (p, v);
        }
        ([p[0] + v[0] * t, p[1] + v[1] * t - gravity / 2.0 * t * t, p[2] + v[2] * t], v)
    }
}

/// Стрел и брошенных вещей в снимке, самых близких.
pub const MAX_FLIGHTS: usize = 6;

/// Байт на тело в снимке.
pub const BODY: usize = 10;
/// Номер тела занимает 14 бит.
pub const MAX_BODIES: usize = 1 << 14;

/// Тело, как его видит игрок. Уверенность, задание и стая не передаются: это знает только улей.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BodyState {
    pub id: u16,
    pub p: V3,
    pub yaw: f32,
    /// 0 — занято своим, 1 — проверяет место, 2 — гонится, 3 — мертво.
    pub mode: u8,
    /// Замахивается, оглушено, ломает преграду.
    pub hit: bool,
    pub stun: bool,
    pub breaking: bool,
    pub breed: Breed,
    /// Нога перебита: видно, что тело хромает.
    pub lame: bool,
    /// Спит стоя.
    pub asleep: bool,
    /// Притаилось в засаде: ни стона, ни хрипа.
    pub hush: bool,
}
impl BodyState {
    pub fn pack(&self) -> [u8; BODY] {
        let id = self.id | (self.mode as u16) << 14;
        let [x, y, z] = point(self.p);
        let y = y.min(0x1FFF) | (self.hit as u16) << 13 | (self.stun as u16) << 14 | (self.breaking as u16) << 15;
        let mut b = [0; BODY];
        for (i, v) in [id, x, y, z].into_iter().enumerate() {
            b[i * 2..i * 2 + 2].copy_from_slice(&v.to_le_bytes());
        }
        b[8] = angle(self.yaw);
        b[9] = self.breed as u8 | (self.hush as u8) << 5 | (self.asleep as u8) << 6 | (self.lame as u8) << 7;
        b
    }
    pub fn unpack(b: &[u8; BODY]) -> Self {
        let v = |i: usize| u16::from_le_bytes([b[i * 2], b[i * 2 + 1]]);
        let (id, y) = (v(0), v(2));
        let bit = |n: u16| y >> n & 1 == 1;
        BodyState { id: id & 0x3FFF, mode: (id >> 14) as u8, p: spot([v(1), y & 0x1FFF, v(3)]), yaw: turn(b[8]), hit: bit(13), stun: bit(14), breaking: bit(15), breed: BREEDS.get(b[9] as usize & 0x1F).copied().unwrap_or_default(), lame: b[9] >> 7 == 1, asleep: b[9] >> 6 & 1 == 1, hush: b[9] >> 5 & 1 == 1 }
    }
}

/// Сообщения сервера в надёжном потоке.
#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub enum Msg {
    /// Список лобби целиком, при каждом изменении. open — партия ещё не началась, saved — будет продолжена
    /// с сохранения, и настройки уже не поменять.
    Roster { host: u8, you: u8, open: bool, saved: bool, list: Vec<Member> },
    /// Настройки партии: при входе и когда создатель их поменял.
    Setup(Setup),
    /// Построить мир. Остальные настройки уже пришли.
    Load { seed: u64, size: Size },
    /// Старт не состоялся, все снова в лобби.
    Cancel(String),
    /// Партия идёт, вы игрок с этим номером. Дальше приходит всё, что изменилось с начала.
    Begin { k: u8, names: Vec<String>, look: [f32; 2] },
    Blocks(Vec<(u32, u8)>),
    Opened(Vec<u32>),
    Parts(Vec<u32>),
    /// Ячейки ряда и сумки. Какая выбрана, говорит снимок.
    /// `more` — у этой перемены есть продолжение.
    Cells { part: Patch<Option<Pile>>, more: bool },
    /// Вещи на земле, ловушки, огонь.
    Drops(Patch<Drop>),
    Traps(Patch<Trap>),
    Fires(Patch<Fire>),
    Hint(Option<String>),
    Say(f32, String),
    Note(String, Option<u32>),
    Fx(Vec<(u8, Point)>),
    End(Summary),
    /// Какие ящики вынесли до игроков: по биту на каждый из `City::boxes`, младшие биты первыми.
    Bare(Vec<u8>),
    /// Все обысканные ящики, где что-то осталось.
    Kept(Vec<u32>),
    /// Идёт финальная сцена: в её начале, при каждой просьбе пропустить и раз в две секунды, чтобы часы сошлись.
    Takeoff(Takeoff),
    /// Сводка сюжета, целиком при каждом изменении.
    Story(Option<StoryView>),
    /// Отчёт об ошибке сохранён у создателя, или почему нет.
    Report(Result<(), Reject>),
}
/// Отличие нового списка от старого: с места at убрать cut записей и вставить put.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Patch<T> {
    at: u32,
    cut: u32,
    put: Vec<T>,
}
impl<T: Clone + PartialEq> Patch<T> {
    /// Чем из old сделать new; old становится new. Длинное отличие — несколькими частями по порядку, в каждой до most записей.
    pub fn update(old: &mut Vec<T>, new: &[T], most: usize) -> Vec<Self> {
        if old == new {
            return vec![];
        }
        let at = old.iter().zip(new).take_while(|(a, b)| a == b).count();
        let tail = old[at..].iter().rev().zip(new[at..].iter().rev()).take_while(|(a, b)| a == b).count();
        let (mut at, mut cut, put) = (at as u32, (old.len() - at - tail) as u32, &new[at..new.len() - tail]);
        let mut out = vec![];
        loop {
            let part = &put[(out.len() * most).min(put.len())..];
            let part = &part[..part.len().min(most)];
            if part.is_empty() && cut == 0 {
                break;
            }
            out.push(Patch { at, cut, put: part.to_vec() });
            (at, cut) = (at + part.len() as u32, 0);
        }
        *old = new.to_vec();
        out
    }
    pub fn apply(self, v: &mut Vec<T>) {
        let at = (self.at as usize).min(v.len());
        let to = at.saturating_add(self.cut as usize).min(v.len());
        v.splice(at..to, self.put);
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Member {
    pub name: String,
    /// На связи. В продолженной партии место ждёт и того, кто ещё не зашёл.
    pub here: bool,
    pub ready: bool,
    /// Мир построен и сверен.
    pub built: bool,
}

/// Просьбы клиента в надёжном потоке.
#[derive(Serialize, Deserialize, Debug)]
pub enum Ask {
    Ready(bool),
    /// Настройки партии, пока все в лобби. Слушаются только создателя.
    Setup(Setup),
    Start,
    /// Мир из этого сида построен, вот его хеш.
    Built { seed: u64, hash: u64 },
    /// После конца партии: снова в лобби тем же составом.
    Again,
    /// Действует, пока в партии один человек.
    Pause(bool),
    /// Отчёт об ошибке такой длины, дальше он идёт кусками.
    Report { size: u32 },
    Piece(Vec<u8>),
}

pub fn pack(p: &Packet) -> Vec<u8> {
    let mut b = Vec::with_capacity(MTU);
    b.extend(MAGIC);
    b.extend(PROTO.to_le_bytes());
    postcard::to_extend(p, b).expect("запись в память")
}

/// Что пришло.
pub enum Got {
    Ours(Packet),
    /// Игра другой версии: стучится в лобби (true) или что-то другое.
    Foreign { hello: bool, packet: Option<Packet> },
    Junk,
}
pub fn unpack(b: &[u8]) -> Got {
    if b.len() > MTU || b.len() < 5 || b[..2] != MAGIC {
        return Got::Junk;
    }
    let packet = exact(&b[4..]);
    if b[2..4] != PROTO.to_le_bytes() {
        return Got::Foreign { hello: b[4] == HELLO, packet: packet.filter(|p| matches!(p, Packet::Find | Packet::Lobby(_))) };
    }
    packet.map_or(Got::Junk, Got::Ours)
}
/// Разбор без лишних байтов в конце.
pub fn exact<T: for<'a> Deserialize<'a>>(b: &[u8]) -> Option<T> {
    postcard::take_from_bytes(b).ok().filter(|r| r.1.is_empty()).map(|r| r.0)
}

/// Точка с шагом 1/64 блока.
pub type Point = [u16; 3];
const STEPS: f32 = 64.0;
const _: () = assert!(NX * STEPS as i32 <= 1 << 16 && NZ * STEPS as i32 <= 1 << 16 && NY * STEPS as i32 <= 1 << 13);
pub fn point(p: V3) -> Point {
    p.map(|v| (v * STEPS).round() as u16)
}
pub fn spot(p: Point) -> V3 {
    p.map(|v| v as f32 / STEPS)
}
fn angle(a: f32) -> u8 {
    ((a / TAU).rem_euclid(1.0) * 256.0).round() as u32 as u8
}
fn turn(a: u8) -> f32 {
    a as f32 / 256.0 * TAU
}

/// Клетка по номеру из `world::idx`.
pub fn place(i: u32) -> Option<Cell> {
    let i = i as i32;
    let c = [i / NY % NX, i % NY, i / NY / NX];
    (i >= 0 && inside(c)).then_some(c)
}
/// Блок по номеру. Список растёт в `world`, поэтому таблица берётся из него самого.
pub fn block(n: u8) -> Option<B> {
    static ALL: LazyLock<Vec<B>> = LazyLock::new(|| (0..=u8::MAX).map_while(|n| postcard::to_stdvec(&(n as u32)).ok().and_then(|b| postcard::from_bytes(&b).ok())).collect());
    ALL.get(n as usize).copied()
}

const FX: [Fx; 31] = [Fx::Step, Fx::Door, Fx::Glass, Fx::Shot, Fx::Swing, Fx::Hit, Fx::Hurt, Fx::Loot, Fx::Boards, Fx::Spotted, Fx::Engine, Fx::Drink, Fx::Bow, Fx::Reload, Fx::Click, Fx::Blast, Fx::Fire, Fx::Pop, Fx::Trap, Fx::Alarm, Fx::Thunder, Fx::Dog, Fx::Dishes, Fx::Clang, Fx::Rubble, Fx::Hum, Fx::Crack, Fx::Creak, Fx::Knock, Fx::Chip, Fx::Drip];
/// Номер звука и как далеко он слышен. Новый `Fx` добавь сюда и в конец списка `FX`.
pub fn fx_code(f: Fx) -> (u8, f32) {
    match f {
        Fx::Step => (0, 40.0),
        Fx::Door => (1, 60.0),
        Fx::Glass => (2, 120.0),
        Fx::Shot => (3, SHOT),
        Fx::Swing => (4, 30.0),
        Fx::Hit => (5, 50.0),
        Fx::Hurt => (6, 50.0),
        Fx::Loot => (7, 30.0),
        Fx::Boards => (8, 100.0),
        Fx::Spotted => (9, 100.0),
        Fx::Engine => (10, SHOT),
        Fx::Drink => (11, 30.0),
        Fx::Bow => (12, 30.0),
        Fx::Reload => (13, 30.0),
        Fx::Click => (14, 20.0),
        Fx::Blast => (15, SHOT),
        Fx::Fire => (16, 60.0),
        Fx::Pop => (17, 120.0),
        Fx::Trap => (18, 50.0),
        Fx::Alarm => (19, 200.0),
        Fx::Dog => (21, 200.0),
        Fx::Dishes => (22, 60.0),
        Fx::Clang => (23, 120.0),
        Fx::Rubble => (24, 250.0),
        Fx::Hum => (25, 60.0),
        Fx::Crack => (26, 100.0),
        Fx::Creak => (27, 60.0),
        Fx::Knock => (28, 30.0),
        Fx::Chip => (29, 40.0),
        Fx::Drip => (30, 40.0),
        // Молнию видно отовсюду.
        Fx::Thunder => (20, 1e9),
    }
}
const SHOT: f32 = 250.0;
pub fn fx(n: u8) -> Option<Fx> {
    FX.get(n as usize).copied()
}

/// Имя игрока или лобби: одна строка разумной длины.
pub fn clean_name(s: &str, empty: &str) -> String {
    let s: String = s.chars().filter(|c| !c.is_control()).take(24).collect();
    if s.trim().is_empty() { empty.into() } else { s.trim().into() }
}
/// Текст не длиннее n байт.
pub fn clip(s: &str, n: usize) -> String {
    s[..s.floor_char_boundary(n)].into()
}

/// Случайное число от системы: соль хеш-таблиц std берётся из её генератора.
pub fn random() -> u64 {
    RandomState::new().build_hasher().finish()
}

/// Раз в сколько тиков слать тело на таком расстоянии. Клиент по этому же числу знает, насколько
/// задержать показ тела, чтобы между двумя снимками было из чего считать движение.
pub fn every(d: f32) -> u32 {
    match d {
        d if d < 32.0 => 1,
        d if d < 64.0 => 3,
        d if d < 100.0 => 6,
        _ => 10,
    }
}

/// Запас показа чужих движений сверх промежутка между снимками, секунды: прячет дрожание сети.
const SLACK: f32 = 0.05;
/// Насколько тело на таком расстоянии показывают позже, чем оно было, секунды. По этому же числу сервер
/// узнаёт, где тело было на экране, когда игрок ударил.
pub fn delay(d: f32) -> f32 {
    every(d) as f32 * crate::DT + SLACK
}

const _: () = assert!(MAX_PLAYERS <= u8::MAX as usize);

#[cfg(test)]
mod tests {
    use super::*;
    use sim::ALL_ITEMS;

    #[test]
    fn input_is_always_sane() {
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1e30, -7.0] {
            let i = Move::new(&Input { go: [bad, bad], yaw: bad, pitch: bad, ..Default::default() }).input();
            assert!(i.yaw.is_finite() && i.pitch.abs() <= 1.571 && math::hypot(i.go[0], i.go[1]) <= 1.0001, "{bad}: {i:?}");
        }
        // Любые байты в ввода дают допустимый ввод.
        let i = Move { go: [-128, 127], yaw: 65535, pitch: i16::MIN, keys: u16::MAX, ..Default::default() }.input();
        assert!(math::hypot(i.go[0], i.go[1]) <= 1.0001 && i.pitch >= -1.571);
        // Квантование устойчиво: повторное сжатие ничего не меняет.
        let m = Move::new(&Input { go: [0.6, -0.8], yaw: 2.5, pitch: -0.3, press: true, item: Some(Item::Can), ..Default::default() });
        assert!(m.once() && !m.again().once());
        assert_eq!(m.input().item, Some(Item::Can));
        // Удержание удара не рвётся, если ввод опоздал, но отпускание и короткое нажатие не теряются.
        let (on, off) = (Move::new(&Input { attack: true, ..Default::default() }), Move::default());
        assert!(on.again().input().attack && !on.still().input().attack);
        assert!(on.idle(&on) && off.idle(&on) && !on.idle(&off));
    }

    /// Каждое поле ввода и каждый предмет доходят целыми; список предметов протокол не знает.
    #[test]
    fn whole_input_arrives() {
        let all = Input { go: [0.0, 1.0], yaw: 0.0, pitch: 0.0, run: true, crouch: true, jump: true, hold: true, press: true, attack: true, throw: true, board: true, light: true, item: None, slot: Some(8), shift: Some((3, 199, 65535)), from: Some(42), crawl: true, sleep: true, drop: None, scrap: None, reload: true, trigger: true, switch: true, aim: true };
        for item in ALL_ITEMS {
            let i = Input { item: Some(item), drop: Some((item, 700)), scrap: Some((item, 65535)), ..all };
            let b = postcard::to_stdvec(&Move::new(&i)).unwrap();
            assert_eq!(exact::<Move>(&b).unwrap().input(), i);
        }
        assert_eq!(Move::new(&all).input(), all);
    }

    #[test]
    fn patches_rebuild_the_list() {
        let mut r = Rng::new(5);
        let (mut new, mut known, mut far): (Vec<u32>, Vec<u32>, Vec<u32>) = (vec![], vec![], vec![]);
        for n in 0..500 {
            for _ in 0..r.range(0, 4) {
                let k = r.range(0, new.len() as i32 + 1) as usize;
                if r.chance(0.5) && k < new.len() {
                    new.remove(k);
                } else {
                    new.insert(k, n);
                }
            }
            if n % 100 == 50 {
                new.extend(0..900);
            }
            let list = Patch::update(&mut known, &new, MAX_THINGS);
            assert!(list.iter().all(|p| p.put.len() <= MAX_THINGS));
            list.into_iter().for_each(|p| p.apply(&mut far));
            assert_eq!((&far, &known), (&new, &new));
        }
        // Чужие числа не роняют.
        Patch { at: u32::MAX, cut: u32::MAX, put: vec![1] }.apply(&mut far);
    }

    /// Самый тяжёлый снимок: ранено всё, что можно, трое товарищей, всё летит. Он обязан влезть в пакет.
    #[test]
    fn worst_state_fits() {
        use sim::{Hurt, Part, Wound};
        let rules = Rules::standard();
        let mut p = Player::new([1000.3, 60.0, 1000.3], &rules);
        for part in [Part::Head, Part::Chest, Part::Belly, Part::ArmL, Part::ArmR, Part::LegL, Part::LegR] {
            for kind in [Hurt::Cut, Hurt::Fracture, Hurt::Bruise, Hurt::Burn] {
                p.health.wounds.push(Wound { part, kind, size: 0.7, dressed: false, tied: 100.0 });
            }
        }
        p.kills = 9999;
        p.fallen = Some(59.0);
        p.fell = Some(1e6);
        p.weapon = Some(Item::Siren);
        p.act = Some(Act { at: [1000, 60, 1000], job: Job::Use(Item::Siren), done: 1.0, need: 2.0 });
        p.asleep = Some(Sleep { t: 1.0, faint: true, rest: 1.0 });
        let f = Flight::new(p.p, [-150.0; 3], Item::Siren);
        let s = State { tick: u32::MAX, ack: u32::MAX, lead: -1, owed: 8, time: 1e5, lived: 1e5, clock: 1.0, day: 300, sun: 1.0, visible: 1.0, air: [255; 3], me: Me::new(&p), mates: vec![MateState::new(3, &p, true); 3], bottles: vec![f; MAX_FLIGHTS], shafts: vec![f; MAX_FLIGHTS], bodies: vec![] };
        let n = postcard::to_stdvec(&s).unwrap().len();
        println!("худший снимок без тел {n} байт");
        assert!(n + crate::link::HEAD + 100 < MTU, "{n} байт");
        let mut q = Player::new([0.0; 3], &rules);
        s.me.put(&mut q, &rules);
        assert_eq!((q.p, q.act, q.asleep, q.health.wounds.len(), q.fell, q.kick), (p.p, p.act, p.asleep, 28, p.fell, p.kick));
    }

    #[test]
    fn numbers_survive() {
        for (n, f) in FX.iter().enumerate() {
            assert_eq!(fx_code(*f).0 as usize, n);
        }
        assert_eq!(block(B::Boards as u8), Some(B::Boards));
        assert_eq!(block(255), None);
        for c in [[0, 0, 0], [1023, 71, 1023], [5, 7, 900]] {
            assert_eq!(place(idx(c) as u32), Some(c));
        }
        assert_eq!(place(u32::MAX), None);
        let b = BodyState { id: 2000, p: [1000.5, 71.0, 3.25], yaw: 0.0, mode: 2, hit: true, stun: false, breaking: true, breed: Breed::Soldier, lame: false, asleep: false, hush: false };
        for breed in BREEDS {
            for n in 0..8 {
                let b = BodyState { breed, lame: n & 1 != 0, asleep: n & 2 != 0, hush: n & 4 != 0, ..b };
                assert_eq!(BodyState::unpack(&b.pack()), b);
            }
        }
    }

    #[test]
    fn junk_does_not_panic() {
        let mut r = Rng::new(7);
        let good = pack(&Packet::Data(Data { key: 1, stamp: 2, echo: 3, held: 4, at: 5, ack: 6, chunk: vec![7; 40], body: Body::Moves { first: 1, seen: 0, list: vec![Move::default(); 5] } }));
        for n in 0..200_000 {
            let mut b: Vec<u8> = if n % 2 == 0 { good.clone() } else { (0..r.range(0, 60)).map(|_| r.next() as u8).collect() };
            for _ in 0..r.range(0, 4) {
                if !b.is_empty() {
                    let k = r.range(0, b.len() as i32) as usize;
                    b[k] = r.next() as u8;
                }
            }
            if n % 2 == 1 && b.len() > 4 {
                b[..2].copy_from_slice(&MAGIC);
                b[2..4].copy_from_slice(&PROTO.to_le_bytes());
            }
            if let Got::Ours(Packet::Data(Data { body: Body::Moves { list, .. }, .. })) = unpack(&b) {
                list.iter().for_each(|m| assert!(m.input().yaw.is_finite()));
            }
            let _ = exact::<Msg>(&b);
            let _ = exact::<Ask>(&b);
        }
    }
}
