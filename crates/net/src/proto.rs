//! Протокол: что лежит в пакетах и как сжаты числа.
//!
//! Пакет: «NS», версия протокола (2 байта), дальше `Packet` в записи postcard. Всё, что пришло
//! из сети, недоверенное: длина пакета и сообщений ограничена, числа проверяются здесь, а углы и
//! вектор движения передаются целыми, поэтому NaN и бесконечность в ввод попасть не могут.
use serde::{Deserialize, Serialize};
use sim::{ALL_ITEMS, Act, Input, Item, Job, MAX_PLAYERS, Player};
use std::collections::hash_map::RandomState;
use std::f32::consts::{FRAC_PI_2, TAU};
use std::hash::{BuildHasher, Hasher};
use std::sync::LazyLock;
use world::*;

/// Версия протокола. Поднимай при любом изменении типов этого файла.
pub const PROTO: u16 = 1;
/// Версия генератора города. Поднимай, когда меняются эталоны в crates/citygen/tests/world.rs:
/// тогда игрок со старой сборкой получит понятный отказ сразу, а не после постройки мира.
pub const GEN: u32 = 1;

/// Самый большой пакет: проходит без разбиения через любую домашнюю сеть.
pub const MTU: usize = 1200;
/// Самое длинное сообщение потока от сервера и от клиента.
pub const MAX_MSG: usize = 16 * 1024;
pub const MAX_ASK: usize = 64;
/// Сколько тиков ввода клиент держит без подтверждения.
pub const MAX_PENDING: usize = 64;
/// Записей в одном сообщении об изменении мира.
pub const MAX_BLOCKS: usize = 1000;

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
}
impl std::fmt::Display for Why {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(match self {
            Why::Version => "Разные версии игры. Обновите игру у всех до одной версии",
            Why::Generator => "Разные версии генератора города. Обновите игру у всех до одной версии",
            Why::Rules => "Отличаются данные игры (файлы data/*.ron)",
            Why::Full => "В лобби нет мест",
            Why::Started => "Партия уже идёт, войти можно только в лобби",
            Why::World => "Город построился не таким, как у создателя партии. Проверьте, что версия игры у всех одна",
            Why::Slow => "Город строился слишком долго",
            Why::Closed => "Создатель закрыл партию",
            Why::Silent => "Сервер не отвечает. Проверьте сеть и разрешение в брандмауэре Windows",
            Why::Broken => "Пришли повреждённые данные",
            Why::Left => "Вы вышли из партии",
            Why::Crashed => "Сервер партии остановился из-за ошибки",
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
    /// Все неподтверждённые тики ввода подряд, первый с номером `first`.
    Moves { first: u32, list: Vec<Move> },
    State(Box<State>),
}

/// Ввод одного тика.
#[derive(Serialize, Deserialize, Clone, Copy, Default, Debug, PartialEq)]
pub struct Move {
    go: [i8; 2],
    yaw: u16,
    pitch: i16,
    keys: u16,
    item: Option<u8>,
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
const ONCE: u16 = JUMP | PRESS | ATTACK | THROW | BOARD;

impl Move {
    pub fn new(i: &Input) -> Self {
        let bit = |on: bool, b: u16| if on { b } else { 0 };
        let len = math::hypot(i.go[0], i.go[1]).max(1.0);
        Move {
            // Приведение NaN к целому даёт 0.
            go: i.go.map(|v| (v / len * 127.0).round() as i8),
            yaw: ((i.yaw / TAU).rem_euclid(1.0) * 65536.0) as u32 as u16,
            pitch: (i.pitch.clamp(-FRAC_PI_2, FRAC_PI_2) / FRAC_PI_2 * 32767.0) as i16,
            keys: bit(i.run, RUN) | bit(i.crouch, CROUCH) | bit(i.hold, HOLD) | bit(i.light, LIGHT) | bit(i.jump, JUMP) | bit(i.press, PRESS) | bit(i.attack, ATTACK) | bit(i.throw, THROW) | bit(i.board, BOARD),
            item: i.item.map(|i| i as u8),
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
            item: self.item.and_then(item),
        }
    }
    /// В этом тике есть одноразовое нажатие: пропускать его нельзя.
    pub fn once(&self) -> bool {
        self.keys & ONCE != 0 || self.item.is_some()
    }
    /// То же самое без одноразовых нажатий: чем заменить опоздавший ввод.
    pub fn again(self) -> Self {
        Move { keys: self.keys & !ONCE, item: None, ..self }
    }
    /// Стоять, где стоял: связи нет слишком долго.
    pub fn still(self) -> Self {
        Move { go: [0; 2], keys: self.keys & (CROUCH | LIGHT), item: None, ..self }
    }
}

/// Снимок для одного игрока.
#[derive(Serialize, Deserialize, Debug)]
pub struct State {
    pub tick: u32,
    /// Последний исполненный тик ввода этого игрока.
    pub ack: u32,
    /// Сколько его тиков ещё ждёт; меньше нуля — ввод опаздывает.
    pub lead: i8,
    pub time: f32,
    pub clock: f32,
    /// Свет 0..1 и насколько этот игрок заметен: считает сервер, чтобы формула была одна.
    pub sun: f32,
    pub visible: f32,
    pub me: Me,
    pub mates: Vec<MateState>,
    pub bottles: Vec<BottleState>,
    /// Тела подряд, по `BODY` байт.
    pub bodies: Vec<u8>,
}

/// Свой игрок без сжатия: клиент досчитывает от него свой ввод и должен получить те же числа.
#[derive(Serialize, Deserialize, Debug)]
pub struct Me {
    p: V3,
    vy: f32,
    /// Здоровье, еда, вода, силы, слизь, замах, вспышка боли, путь до звука шага.
    v: [f32; 8],
    flags: u8,
    kills: u32,
    act: Option<ActState>,
}
#[derive(Serialize, Deserialize, Debug)]
struct ActState {
    at: u32,
    job: u8,
    done: f32,
    need: f32,
}

fn flags(p: &Player, here: bool) -> u8 {
    [p.ground, p.crouch, p.running, p.moving, p.wet, p.light, p.down, here].iter().enumerate().map(|(i, b)| (*b as u8) << i).sum()
}
fn set_flags(p: &mut Player, f: u8) -> bool {
    let on = |i: u8| f >> i & 1 == 1;
    (p.ground, p.crouch, p.running, p.moving, p.wet, p.light, p.down) = (on(0), on(1), on(2), on(3), on(4), on(5), on(6));
    on(7)
}

impl Me {
    pub fn new(p: &Player) -> Self {
        Me {
            p: p.p,
            vy: p.vy,
            v: [p.hp, p.food, p.water, p.stamina, p.slime, p.swing, p.hurt, p.step],
            flags: flags(p, true),
            kills: p.kills,
            act: p.act.map(|a| ActState { at: idx(a.at) as u32, job: job_code(a.job), done: a.done, need: a.need }),
        }
    }
    pub fn put(&self, p: &mut Player) {
        p.p = self.p;
        p.vy = self.vy;
        [p.hp, p.food, p.water, p.stamina, p.slime, p.swing, p.hurt, p.step] = self.v;
        set_flags(p, self.flags);
        p.kills = self.kills;
        p.act = self.act.as_ref().and_then(|a| Some(Act { at: place(a.at)?, job: job(a.job), done: a.done, need: a.need }));
    }
}

/// Действия по номерам: сначала простые, потом способы открыть замок.
const JOBS: [Job; 4] = [Job::StartCar, Job::Unboard, Job::Search, Job::Smear];
fn job_code(j: Job) -> u8 {
    match j {
        Job::Lock(k) => (JOBS.len() + k) as u8,
        j => JOBS.iter().position(|x| *x == j).expect("простое действие есть в списке") as u8,
    }
}
fn job(n: u8) -> Job {
    let n = n as usize;
    JOBS.get(n).copied().unwrap_or_else(|| Job::Lock(n - JOBS.len()))
}

/// Другой игрок.
#[derive(Serialize, Deserialize, Clone, Copy, Debug)]
pub struct MateState {
    pub k: u8,
    p: Point,
    yaw: u8,
    pitch: i8,
    flags: u8,
    hp: u8,
    swing: u8,
    weapon: Option<u8>,
    kills: u32,
}
impl MateState {
    pub fn new(k: usize, p: &Player, here: bool) -> Self {
        MateState {
            k: k as u8,
            p: point(p.p),
            yaw: angle(p.yaw),
            pitch: (p.pitch / FRAC_PI_2 * 127.0) as i8,
            flags: flags(p, here),
            hp: p.hp.clamp(0.0, 100.0).ceil() as u8,
            swing: (p.swing * 50.0) as u8,
            weapon: p.weapon.map(|w| w as u8),
            kills: p.kills,
        }
    }
    /// Переносит состояние в игрока, отвечает, на связи ли он.
    pub fn put(&self, p: &mut Player) -> bool {
        p.p = spot(self.p);
        p.yaw = turn(self.yaw);
        p.pitch = self.pitch as f32 / 127.0 * FRAC_PI_2;
        p.hp = self.hp as f32;
        p.swing = self.swing as f32 / 50.0;
        p.weapon = self.weapon.and_then(item);
        p.kills = self.kills;
        set_flags(p, self.flags)
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug)]
pub struct BottleState {
    p: Point,
    /// См/с.
    v: [i16; 3],
}
impl BottleState {
    pub fn new(b: &sim::Bottle) -> Self {
        BottleState { p: point(b.p), v: b.v.map(|v| (v * 100.0) as i16) }
    }
    /// Место и скорость.
    pub fn get(&self) -> (V3, V3) {
        (spot(self.p), self.v.map(|v| v as f32 / 100.0))
    }
}

/// Байт на тело в снимке.
pub const BODY: usize = 9;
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
        b
    }
    pub fn unpack(b: &[u8; BODY]) -> Self {
        let v = |i: usize| u16::from_le_bytes([b[i * 2], b[i * 2 + 1]]);
        let (id, y) = (v(0), v(2));
        let bit = |n: u16| y >> n & 1 == 1;
        BodyState { id: id & 0x3FFF, mode: (id >> 14) as u8, p: spot([v(1), y & 0x1FFF, v(3)]), yaw: turn(b[8]), hit: bit(13), stun: bit(14), breaking: bit(15) }
    }
}

/// Сообщения сервера в надёжном потоке.
#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub enum Msg {
    /// Список лобби целиком, при каждом изменении. open — партия ещё не началась.
    Roster { host: u8, you: u8, open: bool, list: Vec<Member> },
    /// Построить мир.
    Load { seed: u64 },
    /// Старт не состоялся, все снова в лобби.
    Cancel(String),
    /// Партия идёт, вы игрок с этим номером. Дальше приходит всё, что изменилось с начала.
    Begin { k: u8, names: Vec<String> },
    Blocks(Vec<(u32, u8)>),
    Opened(Vec<u32>),
    Parts(Vec<u32>),
    Bag { bag: Vec<u32>, weapon: Option<u8> },
    Hint(Option<String>),
    Say(f32, String),
    Note(String, Option<u32>),
    Fx(Vec<(u8, Point)>),
    End { won: bool },
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Member {
    pub name: String,
    pub ready: bool,
    /// Мир построен и сверен.
    pub built: bool,
}

/// Просьбы клиента в надёжном потоке.
#[derive(Serialize, Deserialize, Debug)]
pub enum Ask {
    Ready(bool),
    Start,
    /// Мир из этого сида построен, вот его хеш.
    Built { seed: u64, hash: u64 },
    /// После конца партии: снова в лобби тем же составом.
    Again,
    /// Действует, пока в партии один человек.
    Pause(bool),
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
pub fn item(n: u8) -> Option<Item> {
    ALL_ITEMS.get(n as usize).copied()
}

const FX: [Fx; 12] = [Fx::Step, Fx::Door, Fx::Glass, Fx::Shot, Fx::Swing, Fx::Hit, Fx::Hurt, Fx::Loot, Fx::Boards, Fx::Spotted, Fx::Engine, Fx::Drink];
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

/// Сверка данных игры: предсказание движения сходится только с одинаковыми.
pub fn rules_hash(r: &sim::Rules) -> u64 {
    let mut d = Digest::default();
    format!("{r:?}").bytes().for_each(|b| d.put(b as u64));
    d.value()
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

const _: () = assert!(MAX_PLAYERS <= u8::MAX as usize);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_is_always_sane() {
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1e30, -7.0] {
            let i = Move::new(&Input { go: [bad, bad], yaw: bad, pitch: bad, ..Default::default() }).input();
            assert!(i.yaw.is_finite() && i.pitch.abs() <= 1.571 && math::hypot(i.go[0], i.go[1]) <= 1.0001, "{bad}: {i:?}");
        }
        // Любые байты в ввода дают допустимый ввод.
        let i = Move { go: [-128, 127], yaw: 65535, pitch: i16::MIN, keys: u16::MAX, item: Some(255) }.input();
        assert!(math::hypot(i.go[0], i.go[1]) <= 1.0001 && i.pitch >= -1.571 && i.item.is_none());
        // Квантование устойчиво: повторное сжатие ничего не меняет.
        let m = Move::new(&Input { go: [0.6, -0.8], yaw: 2.5, pitch: -0.3, press: true, item: Some(Item::Can), ..Default::default() });
        assert!(m.once() && !m.again().once());
        assert_eq!(m.input().item, Some(Item::Can));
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
        for j in [Job::StartCar, Job::Unboard, Job::Search, Job::Smear, Job::Lock(0), Job::Lock(3)] {
            assert_eq!(job(job_code(j)), j);
        }
        let b = BodyState { id: 2000, p: [1000.5, 71.0, 3.25], yaw: 0.0, mode: 2, hit: true, stun: false, breaking: true };
        assert_eq!(BodyState::unpack(&b.pack()), b);
    }

    #[test]
    fn junk_does_not_panic() {
        let mut r = Rng::new(7);
        let good = pack(&Packet::Data(Data { key: 1, stamp: 2, echo: 3, held: 4, at: 5, ack: 6, chunk: vec![7; 40], body: Body::Moves { first: 1, list: vec![Move::default(); 5] } }));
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
