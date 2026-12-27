//! Сервер партии: лобби, постройка мира, 30 тиков в секунду, рассылка состояния.
//! Живёт в своём потоке и всё решает сам; игроки присылают только ввод и просьбы.
use crate::far::{Gate, GateWire};
use crate::letter::{Inbox, Letter, Mail};
use crate::link::{HEAD, Link, TIMEOUT};
use crate::proto::*;
use crate::wire::{Pipe, Udp, Wire};
use crate::{DT, HZ, SIGHT, find};
use citygen::City;
use save::Seat;
use save::report::Reject;
use sim::{Body as Ghoul, Drop as Lying, Fire, Game, Input, Item, MAX_PLAYERS, Mode, Pile, Rules, Trap, lands};
use std::collections::VecDeque;
use std::io;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use world::*;

const TICK: Duration = Duration::from_nanos(1_000_000_000 / HZ as u64);
const BUDGET: Duration = Duration::from_millis(10);
/// Сколько ждать постройку мира у самого медленного.
const BUILD: Duration = Duration::from_secs(180);
/// Тиков ввода про запас. Лишние старые тики без нажатий пропускаются, чтобы управление не отставало.
const QUEUE: usize = 4;
/// После стольких тиков без ввода человек останавливается.
const LOST: i8 = 8;
/// Тело не изменилось и отправлено столько раз — дальше раз в секунду.
const REPEATS: u8 = 3;
/// На сколько блоков дальше SIGHT шлют тело, которое клиент уже видит. Клиент показывает до SIGHT + 10.
const EDGE: f32 = 8.0;
/// Удары и выстрелы засчитываются по телам, какими их видел игрок. Задержка сети больше этой не прощается (M-05), тиков.
const REWIND: f64 = 6.0;
/// Сколько прошлых мест тел помнить, тиков: REWIND и самая долгая задержка показа.
const PAST: usize = 20;
/// Пакетов потока за тик сверх обычного.
const EXTRA: usize = 8;
/// Партию без единого игрока на связи сервер держит столько.
const ABANDONED: Duration = Duration::from_secs(600);
/// Сколько ждать сервер при закрытии: за это время партия успевает сохраниться и на медленный диск.
const CLOSE: Duration = Duration::from_secs(4);
/// Объявление лобби: в лобби раз в секунду, во время партии реже.
const CALL: Duration = Duration::from_secs(1);
/// Отчёт об ошибке с одного места — не чаще.
const MAIL: Duration = Duration::from_secs(20);

/// Разум улья: вызывается после каждого тика, забирает `Game::events` и раздаёт приказы стаям.
pub type Mind = Box<dyn FnMut(&mut Game) + Send>;
/// Создаёт разум к началу партии. Для крейта hive:
/// `Box::new(|g| { let mut m = Mind::new(связь, g); Box::new(move |g| m.tick(g)) })`.
pub type MakeMind = Box<dyn FnMut(&Game) -> Mind + Send>;
/// Готовая партия вместо новой: продолжение с сохранения.
#[derive(Clone)]
pub struct Resume {
    /// Места из сохранения по номерам игроков. Пусто — партия на одного.
    pub seats: Vec<Seat>,
    /// Прочитать партию. Ошибка — готовый текст для экрана. Зовётся ещё раз, если старт сорвался.
    pub open: Arc<dyn Fn(Rules) -> Result<Game, String> + Send + Sync>,
}
/// Хранит партию: вызывается каждый тик, даже если партия стоит, а с true — когда она встала (одиночная на паузе или сервер
/// закрывается посреди игры) и сохранить надо сейчас. Места — чтобы после загрузки каждый получил своего человека.
pub type Keep = Box<dyn FnMut(&Game, &[Seat], bool) + Send>;

/// Какую партию держать и как.
pub struct Hosting {
    /// Название лобби.
    pub name: String,
    /// Настройки первой партии. В лобби их меняет создатель (`Client::choose`).
    pub setup: sim::Setup,
    /// Следующая партия в том же городе. Иначе после конца партии сид новый.
    pub same_city: bool,
    /// Чем раскладка вещей и тел отличается от той, что клиент может посчитать из сида. None — у каждой партии своя случайная.
    /// Клиентам не отправлять. Some нужен проверкам, которым важна одна и та же раскладка.
    pub secret: Option<u64>,
    pub rules: Rules,
    /// None — порт из общего списка, по которому лобби находят; Some(0) — любой свободный.
    pub port: Option<u16>,
    /// None — улей живёт рефлексами тел.
    pub mind: Option<MakeMind>,
    /// Первая партия — эта. `setup` должен быть её же.
    pub resume: Option<Resume>,
    pub keep: Option<Keep>,
    /// Куда складывать отчёты об ошибках от гостей. None — отказывать.
    pub mail: Option<Mail>,
}
impl Default for Hosting {
    /// Обычные настройки в случайном городе.
    fn default() -> Self {
        let rules = Rules::standard();
        Hosting { name: String::new(), setup: sim::Setup::new(random(), &rules), same_city: false, secret: None, rules, port: None, mind: None, resume: None, keep: None, mail: None }
    }
}

/// Замеры сервера с начала последней партии.
#[derive(Clone, Copy, Default, Debug)]
pub struct Stats {
    pub ticks: u32,
    /// Время тика целиком: приём, шаг игры, рассылка.
    pub tick_avg: Duration,
    pub tick_max: Duration,
    /// Тиков дольше бюджета в 10 мс (T-02) и дольше самого тика: на таких все видят рывок.
    pub heavy: u32,
    pub late: u32,
    /// Из него шаг игры с разумом улья, остальное — сеть.
    pub step_avg: Duration,
    /// Байт отправлено и принято по местам игроков, с заголовками UDP и IP.
    pub sent: [u64; MAX_PLAYERS],
    pub got: [u64; MAX_PLAYERS],
    /// Самая загруженная секунда: байт одному игроку.
    pub peak: u64,
    pub players: u8,
    pub playing: bool,
}

/// Работающий сервер. Останавливается, когда его выбрасывают.
pub struct Server {
    stop: Arc<AtomicBool>,
    stats: Arc<Mutex<Stats>>,
    thread: Option<JoinHandle<()>>,
    port: u16,
    gate: Gate,
}
impl Server {
    /// Сервер для локальной сети. Создатель партии — первый вошедший.
    pub fn start(hosting: Hosting) -> io::Result<Self> {
        Self::launch(hosting, None, true)
    }
    /// here — игрок в этой же программе, он и создатель. lan — принимать других по сети.
    pub(crate) fn launch(hosting: Hosting, here: Option<Pipe>, lan: bool) -> io::Result<Self> {
        hosting.setup.check(&hosting.rules).map_err(io::Error::other)?;
        let mut wires: Vec<Box<dyn Wire>> = vec![];
        let local = here.is_some();
        if let Some(p) = here {
            wires.push(Box::new(p));
        }
        let (mut port, gate) = (0, Gate::default());
        if lan {
            // Вход через интернет закрыт, пока создатель не попросит код. Последним стоит UDP: на него опирается `call`.
            wires.push(Box::new(GateWire(gate.clone())));
            let udp = Udp::bind(hosting.port.map_or_else(|| find::PORTS.collect(), |p| vec![p]))?;
            port = udp.port()?;
            wires.push(Box::new(udp));
        }
        let (stop, stats) = (Arc::new(AtomicBool::new(false)), Arc::new(Mutex::new(Stats::default())));
        let now = Instant::now();
        let mut host = Host {
            id: random(),
            hosting,
            wires,
            local,
            lan,
            slots: vec![],
            stage: Stage::Lobby,
            paused: false,
            dozed: false,
            alone: now,
            nets: vec![],
            called: None,
            stats: Stats::default(),
            second: (now, [0; MAX_PLAYERS]),
            share: stats.clone(),
            mail: channel(),
        };
        host.vacate();
        let flag = stop.clone();
        let thread = std::thread::Builder::new().name("партия".into()).spawn(move || host.run(&flag))?;
        Ok(Server { stop, stats, thread: Some(thread), port, gate })
    }
    /// Порт UDP; 0 — сервер только для этой программы.
    pub fn port(&self) -> u16 {
        self.port
    }
    /// Вход через интернет: `open` просит код.
    pub fn gate(&self) -> &Gate {
        &self.gate
    }
    pub fn stats(&self) -> Stats {
        *self.stats.lock().unwrap_or_else(|e| e.into_inner())
    }
    /// Поток сервера жив.
    pub fn alive(&self) -> bool {
        self.thread.as_ref().is_some_and(|t| !t.is_finished())
    }
}
impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        // Поток прощается с игроками, сохраняет партию и выходит. Дольше ждать нельзя: разум улья мог
        // застрять, а это закрытие игры. Тогда поток закончится сам, когда разум ответит.
        let t0 = Instant::now();
        while self.alive() && t0.elapsed() < CLOSE {
            std::thread::sleep(Duration::from_millis(2));
        }
    }
}

/// Адрес клиента: номер провода и адрес в нём.
type From = (usize, SocketAddr);

/// Что клиенту уже отправлено и что от него пришло. Живёт, пока он на связи.
struct Conn {
    from: From,
    key: u64,
    nonce: u64,
    link: Link,
    sent: Instant,
    /// Мир сверен, партия идёт у него на экране.
    live: bool,
    /// Ввод: последний принятый номер, очередь, последний исполненный.
    got: u32,
    queue: VecDeque<(u32, Move, Instant)>,
    done: u32,
    /// За сколько тиков до исполнения пришёл последний ввод.
    early: f32,
    /// Время сервера на экране игрока минус номер его тика ввода, в тиках.
    behind: f64,
    last: Move,
    late: i8,
    /// Сколько тиков человек шёл без ввода: столько опоздавших шагов уже сделано за него.
    owed: u8,
    /// Отправленное, чтобы не повторять.
    hint: Option<String>,
    cells: Vec<Option<Pile>>,
    drops: Vec<Lying>,
    traps: Vec<Trap>,
    fires: Vec<Fire>,
    notes: usize,
    bodies: Vec<Sent>,
    /// Отчёт об ошибке, который ещё идёт.
    inbox: Inbox,
}
/// Тело в последнем снимке этому клиенту.
#[derive(Clone, Copy, Default)]
struct Sent {
    /// 0 — клиент о теле не знает.
    tick: u32,
    data: [u8; BODY],
    same: u8,
}

impl Conn {
    fn new(from: From, nonce: u64, now: Instant) -> Self {
        let key = random();
        Conn {
            from,
            key,
            nonce,
            link: Link::new(key, now),
            sent: now,
            live: false,
            got: 0,
            queue: VecDeque::new(),
            done: 0,
            early: 0.0,
            behind: 0.0,
            last: Move::default(),
            late: 0,
            owed: 0,
            hint: None,
            cells: vec![],
            drops: vec![],
            traps: vec![],
            fires: vec![],
            notes: 0,
            bodies: vec![],
            inbox: Inbox::default(),
        }
    }

    /// Новые тики ввода. Повторы отсеиваются по номеру.
    fn moves(&mut self, first: u32, seen: u32, list: &[Move], at: Instant) {
        self.behind = seen as f64 / SEEN - (first as f64 + list.len() as f64 - 1.0);
        for (i, m) in list.iter().take(MAX_PENDING).enumerate() {
            let n = first.saturating_add(i as u32);
            if n > self.got {
                self.got = n;
                self.queue.push_back((n, *m, at));
            }
        }
    }

    /// Ввод на этот тик: ровно один шаг, сколько бы пакетов ни пришло, поэтому ускориться нельзя.
    fn input(&mut self) -> Input {
        // Опоздавшие шаги, которые сервер уже сделал за него. Иначе он прошёл бы их дважды, а очередь так и осталась бы длинной. Нажатия не пропадают.
        let extra = skips(self.owed, self.queue.iter().map(|m| &m.1));
        if let Some(m) = self.queue.drain(..extra).next_back() {
            self.done = m.0;
        }
        self.owed -= extra as u8;
        while self.queue.len() > QUEUE && (self.queue[0].1.idle(&self.queue[1].1) || self.queue.len() > MAX_PENDING) {
            self.done = self.queue[0].0;
            self.queue.pop_front();
        }
        if let Some((n, m, at)) = self.queue.pop_front() {
            self.early = at.elapsed().as_secs_f32() / DT;
            self.done = n;
            self.last = m;
            self.late = 0;
            if m.rests() {
                // Стоит: догонять больше нечего.
                self.owed = 0;
            }
        } else {
            // Ввод опоздал: человек продолжает идти, но нажатия не повторяются.
            self.late = (self.late + 1).min(LOST);
            self.owed = (self.owed + u8::from(self.late < LOST)).min(LOST as u8);
            self.last = if self.late < LOST { self.last.again() } else { self.last.still() };
        }
        self.last.input()
    }
}

/// Место в партии. Номер места — номер игрока.
struct Slot {
    name: String,
    /// Постоянный номер игрока.
    id: u64,
    token: u64,
    ready: bool,
    built: Option<u64>,
    /// None — отключился, но место за ним.
    conn: Option<Conn>,
    /// Последние сообщения игроку: нужны, если он вернётся.
    log: VecDeque<(f32, String)>,
    /// Когда с этого места пришёл последний отчёт об ошибке.
    mailed: Option<Instant>,
}
impl Slot {
    fn new(name: String, id: u64, conn: Option<Conn>) -> Self {
        Slot { name, id, token: random(), ready: false, built: None, conn, log: VecDeque::new(), mailed: None }
    }
    fn here(&self) -> bool {
        self.conn.is_some()
    }
    /// Видит партию на экране.
    fn live(&self) -> bool {
        self.conn.as_ref().is_some_and(|c| c.live)
    }
}

/// Партия и сверка её города.
type Built = (Game, u64);
struct Party {
    game: Box<Game>,
    seed: u64,
    hash: u64,
    tick: u32,
    opened: Set<u32>,
    /// Вынесенные до игроков и обысканные не до конца, как в `Msg::Bare` и `Msg::Kept`.
    bare: Vec<u8>,
    kept: Vec<u32>,
    parts: Vec<u32>,
    story: Option<sim::StoryView>,
    mind: Option<Mind>,
    /// Фаза шага и место тел в прошлом тике: ноги идут, а тело стоит — ломает преграду.
    walk: Vec<(f32, V3)>,
    /// Места тел в конце прошлых тиков, последние в конце.
    past: VecDeque<Vec<V3>>,
    breaking: Vec<bool>,
    ended: bool,
    /// На какой секунде сцены и со сколькими просьбами её пропустить клиенты знают о ней.
    flight: Option<(f32, usize)>,
    seats: Vec<Seat>,
}
/// Своя программа шлёт пакеты не реже десяти раз в секунду. Дольше этого молчит только свёрнутая.
const HUSH: Duration = Duration::from_secs(1);
/// Столько тиков партия считается только что начатой.
const FRESH: u32 = 2 * crate::HZ;

// Стадия на сервер одна, её размер ничего не стоит.
#[allow(clippy::large_enum_variant)]
enum Stage {
    Lobby,
    Building { job: Option<JoinHandle<Result<Built, String>>>, game: Option<Box<Built>>, seed: u64, since: Instant },
    Play(Party),
}

struct Host {
    hosting: Hosting,
    id: u64,
    wires: Vec<Box<dyn Wire>>,
    /// Первый провод — игрок в этой же программе.
    local: bool,
    lan: bool,
    slots: Vec<Slot>,
    stage: Stage,
    paused: bool,
    /// Игрок в этой же программе молчит: окно свёрнуто или телефон заблокирован. Одиночная партия его ждёт.
    dozed: bool,
    /// Когда последний раз кто-то был на связи.
    alone: Instant,
    nets: Vec<std::net::Ipv4Addr>,
    called: Option<Instant>,
    stats: Stats,
    second: (Instant, [u64; MAX_PLAYERS]),
    share: Arc<Mutex<Stats>>,
    /// Чем кончилась запись отчёта и чьё это соединение.
    mail: (Sender<Mailed>, Receiver<Mailed>),
}
type Mailed = (u64, Result<(), Reject>);

impl Host {
    fn run(mut self, stop: &AtomicBool) {
        let mut next = Instant::now();
        while !stop.load(Ordering::Relaxed) {
            let now = Instant::now();
            self.receive();
            self.mailed();
            self.silent(now);
            self.advance(now);
            // Шаг партии — тоже ожидание: ответ должен знать, сколько пакет пролежал на самом деле.
            self.flush(Instant::now());
            self.measure(now);
            self.call(now);
            next += TICK;
            let now = Instant::now();
            if now > next + TICK * 5 {
                // Компьютер спал или не успевает: не догоняем рывком.
                next = now;
            }
            std::thread::sleep(next.saturating_duration_since(now));
        }
        for k in 0..self.slots.len() {
            self.bye(k, Why::Closed);
        }
        self.keep();
    }
    fn keep(&mut self) {
        if let (Stage::Play(p), Some(f)) = (&self.stage, &mut self.hosting.keep)
            && !p.ended
        {
            f(&p.game, &p.seats, true);
        }
    }

    // Приём

    fn receive(&mut self) {
        for w in 0..self.wires.len() {
            // Поток мусора не должен останавливать партию: за тик разбирается не больше этого.
            for _ in 0..1024 {
                let Some((at, addr, b)) = self.wires[w].recv_at() else { break };
                self.packet((w, addr), &b, at);
            }
            if self.local && !self.slots.iter().any(|s| s.conn.as_ref().is_some_and(|c| c.from.0 == 0)) {
                // Создатель входит первым.
                return;
            }
        }
    }

    fn packet(&mut self, from: From, b: &[u8], now: Instant) {
        let p = match unpack(b) {
            Got::Ours(p) => p,
            Got::Foreign { packet: Some(Packet::Find), .. } => Packet::Find,
            Got::Foreign { hello: true, .. } => return self.send(from, &Packet::Refuse { nonce: 0, why: Why::Version }),
            _ => return,
        };
        match p {
            Packet::Find if self.lan => {
                let l = self.lobby();
                self.send(from, &l);
            }
            Packet::Seek { id } if self.lan && self.slots.iter().any(|s| s.id == id && !s.here()) => {
                self.send(from, &Packet::Yours { lobby: self.id });
            }
            Packet::Hello(h) => match self.hello(from, &h, now) {
                Ok(k) => {
                    let s = &self.slots[k];
                    let key = s.conn.as_ref().map_or(0, |c| c.key);
                    self.send(from, &Packet::Welcome { nonce: h.nonce, key, token: s.token });
                }
                Err(why) => self.send(from, &Packet::Refuse { nonce: h.nonce, why }),
            },
            Packet::Data(d) => {
                let Some(k) = self.find(d.key) else { return };
                self.stats.got[k] += b.len() as u64 + UDP;
                if self.data(k, from, d, now).is_err() {
                    self.leave(k, Some(Why::Broken));
                }
            }
            Packet::Bye { key, .. } => {
                if let Some(k) = self.find(key) {
                    self.leave(k, None);
                }
            }
            _ => {}
        }
    }

    fn find(&self, key: u64) -> Option<usize> {
        self.slots.iter().position(|s| s.conn.as_ref().is_some_and(|c| c.key == key))
    }

    /// Свободное место, на котором этот человек уже играл. В идущую партию пускает только постоянный номер,
    /// в лобби хватит и имени: компьютер мог смениться.
    fn own_seat(&self, from: From, id: u64, name: &str) -> Option<usize> {
        let free = |f: &dyn Fn(&Slot) -> bool| self.slots.iter().position(|s| !s.here() && f(s));
        let lobby = matches!(self.stage, Stage::Lobby);
        // Две игры на одном компьютере делят номер, их различает имя.
        free(&|s| s.id == id && s.name == name)
            .or_else(|| free(&|s| s.id == id))
            .or_else(|| free(&|s| lobby && s.name == name))
            // Партия сохранена на этом компьютере, создатель в ней первый.
            .or_else(|| free(&|_| lobby && self.local && from.0 == 0))
    }

    /// Вход: повтор того же пакета, возвращение на своё место или новый игрок в лобби.
    fn hello(&mut self, from: From, h: &Hello, now: Instant) -> Result<usize, Why> {
        if let Some(k) = self.slots.iter().position(|s| s.conn.as_ref().is_some_and(|c| c.nonce == h.nonce && c.from == from)) {
            return Ok(k);
        }
        if h.gen_version != GEN {
            return Err(Why::Generator);
        }
        if h.rules != self.hosting.rules.print {
            return Err(Why::Rules);
        }
        let lobby = matches!(self.stage, Stage::Lobby);
        let mut name = clean_name(&h.name, "Игрок");
        if let Some(k) = self.slots.iter().position(|s| Some(s.token) == h.token).or_else(|| self.own_seat(from, h.id, &name)) {
            if lobby {
                self.slots[k].name = self.free_name(name, Some(k));
                self.slots[k].id = h.id;
            }
            let s = &mut self.slots[k];
            s.built = None;
            let mut c = Conn::new(from, h.nonce, now);
            c.link.push(&Msg::Setup(self.hosting.setup));
            if let Stage::Play(Party { seed, .. }) | Stage::Building { seed, .. } = &self.stage {
                c.link.push(&Msg::Load { seed: *seed, size: self.hosting.setup.size });
            }
            s.conn = Some(c);
            self.roster();
            return Ok(k);
        }
        if !lobby {
            return Err(Why::Started);
        }
        if self.slots.len() >= MAX_PLAYERS {
            return Err(Why::Full);
        }
        name = self.free_name(name, None);
        let mut c = Conn::new(from, h.nonce, now);
        c.link.push(&Msg::Setup(self.hosting.setup));
        self.slots.push(Slot::new(name, h.id, Some(c)));
        self.roster();
        Ok(self.slots.len() - 1)
    }

    /// Имя, которого нет у остальных, кроме места own.
    fn free_name(&self, name: String, own: Option<usize>) -> String {
        let busy = |n: &str| self.slots.iter().enumerate().any(|(k, s)| Some(k) != own && s.name == n);
        if busy(&name) { (2..).map(|n| format!("{name} {n}")).find(|n| !busy(n)).expect("свободное имя") } else { name }
    }

    fn data(&mut self, k: usize, from: From, d: Data, now: Instant) -> Result<(), crate::link::Broken> {
        let Some(c) = &mut self.slots[k].conn else { return Ok(()) };
        // Адрес мог смениться (другая сетевая карта): важен ключ.
        c.from = from;
        c.link.take(now, &d)?;
        if let Body::Moves { first, seen, list } = &d.body {
            c.moves(*first, *seen, list, now);
        }
        // Просьба может закрыть соединение, поэтому оно каждый раз берётся заново.
        while let Some(a) = self.slots.get_mut(k).and_then(|s| s.conn.as_mut()).map_or(Ok(None), |c| c.link.read::<Ask>(MAX_ASK))? {
            let again = matches!(a, Ask::Again);
            self.ask(k, a, now);
            if again {
                // Места пересчитаны, под этим номером может быть уже другой игрок.
                break;
            }
        }
        Ok(())
    }

    fn ask(&mut self, k: usize, a: Ask, now: Instant) {
        match a {
            Ask::Ready(on) if matches!(self.stage, Stage::Lobby) => {
                self.slots[k].ready = on;
                self.roster();
            }
            Ask::Setup(setup) if matches!(self.stage, Stage::Lobby) => {
                if k == self.host() && self.hosting.resume.is_none() && setup.check(&self.hosting.rules).is_ok() {
                    self.hosting.setup = setup;
                    self.tell_setup(Some(k));
                    // Соглашались на другие условия.
                    self.slots.iter_mut().enumerate().filter(|s| s.0 != k).for_each(|s| s.1.ready = false);
                    self.roster();
                } else if let Some(c) = &mut self.slots[k].conn {
                    c.link.push(&Msg::Setup(self.hosting.setup));
                }
            }
            Ask::Start if k == self.host() && matches!(self.stage, Stage::Lobby) && self.slots.iter().filter(|s| s.here()).all(|s| s.ready) => self.build(now),
            Ask::Built { seed: s, hash } if self.slots[k].built.is_none() => {
                match &mut self.stage {
                    Stage::Building { seed, .. } if *seed == s => self.slots[k].built = Some(hash),
                    Stage::Play(p) if p.seed == s && p.hash == hash => {
                        self.slots[k].built = Some(hash);
                        enter(p, &mut self.slots, k);
                        self.tell(k, "снова с вами");
                    }
                    Stage::Play(p) if p.seed == s => return self.leave(k, Some(Why::World)),
                    // Ответ на отменённый старт.
                    _ => return,
                }
                self.roster();
            }
            Ask::Again if k == self.host() && matches!(&self.stage, Stage::Play(p) if p.ended) => {
                // Кто не на связи, в новое лобби не попадает.
                self.slots.retain(|s| s.conn.is_some());
                self.next_city();
                self.reset();
            }
            Ask::Pause(on) => {
                // Партию, которую только что открыли, записывать незачем.
                let played = matches!(&self.stage, Stage::Play(p) if p.tick > FRESH);
                if on && !self.paused && self.slots.len() == 1 && played {
                    self.keep();
                }
                self.paused = on;
            }
            Ask::Report { size } => {
                let s = &mut self.slots[k];
                let Some(c) = &mut s.conn else { return };
                let r = if self.hosting.mail.is_none() {
                    Err(Reject::Nobody)
                } else if s.mailed.is_some_and(|t| now.saturating_duration_since(t) < MAIL) {
                    Err(Reject::Often)
                } else {
                    c.inbox.open(size)
                };
                if r.is_err() {
                    c.link.push(&Msg::Report(r));
                }
            }
            Ask::Piece(b) => self.piece(k, &b, now),
            _ => {}
        }
    }

    // Отчёты об ошибках

    fn piece(&mut self, k: usize, b: &[u8], now: Instant) {
        let s = &mut self.slots[k];
        let Some(c) = &mut s.conn else { return };
        let (data, mail) = match (c.inbox.take(b), &self.hosting.mail) {
            (None, _) | (_, None) => return,
            (Some(Err(why)), _) => return c.link.push(&Msg::Report(Err(why))),
            (Some(Ok(data)), Some(mail)) => (data, mail.clone()),
        };
        s.mailed = Some(now);
        let (letter, key, back) = (Letter { from: s.name.clone(), data }, c.key, self.mail.0.clone());
        // Снимок разбирается дольше тика. Гость к концу мог уйти, тогда ответ некому.
        std::thread::spawn(move || _ = back.send((key, mail(letter))));
    }
    fn mailed(&mut self) {
        while let Ok((key, r)) = self.mail.1.try_recv() {
            if let Some(c) = self.find(key).and_then(|k| self.slots[k].conn.as_mut()) {
                c.link.push(&Msg::Report(r));
            }
        }
    }

    // Состав

    fn host(&self) -> usize {
        self.slots.iter().position(|s| s.conn.as_ref().is_some_and(|c| self.local && c.from.0 == 0)).or_else(|| self.slots.iter().position(|s| s.conn.is_some())).unwrap_or(0)
    }

    /// Всем текущий список игроков.
    fn roster(&mut self) {
        let host = self.host() as u8;
        let (open, saved) = (matches!(self.stage, Stage::Lobby), self.hosting.resume.is_some());
        let list: Vec<Member> = self.slots.iter().map(|s| Member { name: s.name.clone(), here: s.here(), ready: s.ready, built: s.built.is_some() }).collect();
        for (k, s) in self.slots.iter_mut().enumerate() {
            if let Some(c) = &mut s.conn {
                c.link.push(&Msg::Roster { host, you: k as u8, open, saved, list: list.clone() });
            }
        }
    }

    /// Сообщение остальным об игроке k.
    fn tell(&mut self, k: usize, what: &str) {
        let Stage::Play(p) = &self.stage else { return };
        let m = Msg::Say(p.game.time, format!("{} {what}", self.slots[k].name));
        for (n, s) in self.slots.iter_mut().enumerate() {
            if let Some(c) = s.conn.as_mut().filter(|c| n != k && c.live) {
                c.link.push(&m);
            }
        }
    }

    fn bye(&mut self, k: usize, why: Why) {
        if let Some(c) = self.slots[k].conn.take() {
            // Ответа на прощание никто не ждёт, поэтому три раза; не дошло — клиент сам заметит тишину.
            for _ in 0..3 {
                self.send(c.from, &Packet::Bye { key: c.key, why });
            }
        }
    }

    /// Игрок ушёл или пропал. Место в начатой или сохранённой партии остаётся за ним, он может вернуться.
    fn leave(&mut self, k: usize, why: Option<Why>) {
        match why {
            Some(w) => self.bye(k, w),
            None => self.slots[k].conn = None,
        }
        if matches!(self.stage, Stage::Play(_)) {
            self.slots[k].built = None;
            self.tell(k, "не на связи");
        } else if k < self.saved() {
            (self.slots[k].ready, self.slots[k].built) = (false, None);
        } else {
            self.slots.remove(k);
        }
        self.roster();
    }

    /// Убирает пропавших. Когда не осталось никого, старт отменяется, а начатая партия стоит и ждёт возвращения.
    fn silent(&mut self, now: Instant) {
        // Игрок в этой же программе не пропадает: если кадр завис надолго, партия его дождётся.
        let local = self.local;
        let here = |c: &Conn| local && c.from.0 == 0;
        while let Some(k) = self.slots.iter().position(|s| s.conn.as_ref().is_some_and(|c| !here(c) && now.saturating_duration_since(c.link.seen) > TIMEOUT)) {
            self.leave(k, Some(Why::Silent));
        }
        if self.slots.iter().any(Slot::here) {
            self.alone = now;
            return;
        }
        let over = match &self.stage {
            Stage::Lobby => false,
            Stage::Building { .. } => true,
            Stage::Play(p) => p.ended || now.saturating_duration_since(self.alone) > ABANDONED,
        };
        if over {
            self.vacate();
            self.next_city();
            self.reset();
        }
    }

    /// Мест из сохранения, которое ещё не продолжили: они первые в списке.
    fn saved(&self) -> usize {
        self.hosting.resume.as_ref().map_or(0, |r| r.seats.len())
    }
    /// Никого нет; у сохранённой партии ждут прежние места.
    fn vacate(&mut self) {
        let seats = self.hosting.resume.iter().flat_map(|r| &r.seats);
        self.slots = seats.map(|s| Slot::new(s.name.clone(), s.id, None)).collect();
    }

    /// Настройки партии всем, кроме того, кто их только что прислал.
    fn tell_setup(&mut self, except: Option<usize>) {
        let m = Msg::Setup(self.hosting.setup);
        for (k, s) in self.slots.iter_mut().enumerate() {
            if let Some(c) = s.conn.as_mut().filter(|_| Some(k) != except) {
                c.link.push(&m);
            }
        }
    }
    fn next_city(&mut self) {
        if !self.hosting.same_city && self.hosting.resume.is_none() {
            // Номер города игроки видят и диктуют друг другу, поэтому он короткий.
            self.hosting.setup.seed = random() % 1_000_000;
            self.tell_setup(None);
        }
    }

    /// Снова лобби: готовность сбрасывается.
    fn reset(&mut self) {
        self.stage = Stage::Lobby;
        self.paused = false;
        for s in &mut self.slots {
            (s.ready, s.built) = (false, None);
            s.log.clear();
            if let Some(c) = &mut s.conn {
                c.live = false;
            }
        }
        self.roster();
    }

    // Старт

    fn build(&mut self, now: Instant) {
        let (setup, rules) = (self.hosting.setup, self.hosting.rules.clone());
        let seed = setup.seed;
        let resume = self.hosting.resume.clone();
        let secret = self.hosting.secret.unwrap_or_else(random);
        let job = std::thread::spawn(move || {
            let g = match resume {
                Some(r) => {
                    let g = (r.open)(rules)?;
                    if g.players.len() != r.seats.len().max(1) {
                        return Err("В сохранении другое число игроков".into());
                    }
                    g
                }
                None => Game::start_secret(setup, rules, secret)?,
            };
            let hash = print(g.origin.blocks, g.origin.city);
            Ok((g, hash))
        });
        self.stage = Stage::Building { job: Some(job), game: None, seed, since: now };
        for s in &mut self.slots {
            s.built = None;
            if let Some(c) = &mut s.conn {
                c.link.push(&Msg::Load { seed, size: setup.size });
            }
        }
        self.roster();
    }

    fn cancel(&mut self, text: String) {
        for s in &mut self.slots {
            if let Some(c) = &mut s.conn {
                c.link.push(&Msg::Cancel(text.clone()));
            }
        }
        self.reset();
    }

    fn advance(&mut self, now: Instant) {
        match &mut self.stage {
            Stage::Lobby => {}
            Stage::Building { job, game, since, .. } => {
                if job.as_ref().is_some_and(|j| j.is_finished()) {
                    match job.take().map(|j| j.join()) {
                        Some(Ok(Ok(b))) => *game = Some(Box::new(b)),
                        Some(Ok(Err(why))) => return self.cancel(why),
                        _ => return self.cancel("Не удалось построить город".into()),
                    }
                }
                let late = now.saturating_duration_since(*since) > BUILD;
                let hash = game.as_ref().map(|g| g.1);
                // Кто построил другой мир или не успел, уходит, остальные решают в лобби, начинать ли без него.
                let bad = self.slots.iter().position(|s| s.here() && match (s.built, hash) {
                    (Some(a), Some(b)) => a != b,
                    (None, _) => late,
                    _ => false,
                });
                if let Some(k) = bad {
                    let (name, why) = (self.slots[k].name.clone(), if self.slots[k].built.is_some() { Why::World } else { Why::Slow });
                    self.leave(k, Some(why));
                    let text = if why == Why::World { "город построился другим, версии игры различаются" } else { "город строится слишком долго" };
                    return self.cancel(format!("{name}: {text}"));
                }
                if hash.is_some() && self.slots.iter().filter(|s| s.here()).all(|s| s.built.is_some()) {
                    self.begin();
                }
            }
            Stage::Play(_) => self.play(),
        }
    }

    fn begin(&mut self) {
        let Stage::Building { game: Some(b), seed, .. } = std::mem::replace(&mut self.stage, Stage::Lobby) else { return };
        let (mut game, hash) = *b;
        // Партия продолжена, следующая будет новой.
        self.hosting.resume = None;
        for (k, s) in self.slots.iter().enumerate().take(game.players.len()) {
            if !s.here() {
                game.leave(k, false);
            }
        }
        // Первый игрок уже есть, новые встают рядом с тем, кто играет.
        while game.players.len() < self.slots.len() && game.join().is_some() {}
        let mind = self.hosting.mind.as_mut().map(|m| m(&game));
        let mut party = Party { seed, hash, tick: 1, opened: Set::default(), bare: bare(&game), kept: vec![], parts: game.parts.clone(), story: game.story_view(), mind, walk: vec![], past: VecDeque::new(), breaking: vec![], ended: false, flight: None, seats: self.slots.iter().map(|s| Seat { name: s.name.clone(), id: s.id }).collect(), game: Box::new(game) };
        for k in 0..self.slots.len() {
            enter(&mut party, &mut self.slots, k);
        }
        self.stats = Stats::default();
        self.stage = Stage::Play(party);
        self.roster();
    }

    // Партия

    fn play(&mut self) {
        let away = |c: &Conn| self.local && c.from.0 == 0 && c.link.seen.elapsed() > HUSH;
        let quiet = self.slots.len() == 1 && self.slots[0].conn.as_ref().is_some_and(away);
        if quiet && !self.dozed && matches!(&self.stage, Stage::Play(p) if p.tick > FRESH) {
            // Свёрнутую игру система может закрыть без предупреждения.
            self.keep();
        }
        self.dozed = quiet;
        let Stage::Play(p) = &mut self.stage else { return };
        p.tick += 1;
        // Кто не на связи, того в городе нет.
        for (k, s) in self.slots.iter().enumerate() {
            match (s.live(), p.game.players[k].away) {
                (false, None) => p.game.leave(k, true),
                (true, Some(_)) => p.game.back(k),
                _ => {}
            }
        }
        let inputs: Vec<Input> = self.slots.iter_mut().zip(&p.game.players).map(|(s, me)| s.conn.as_mut().filter(|c| c.live).map_or_else(|| Input::idle(me), |c| c.input())).collect();
        let alone = !self.slots.iter().any(Slot::live);
        let t0 = Instant::now();
        if !alone && !quiet && !(self.paused && self.slots.len() == 1) {
            #[cfg(feature = "trace")]
            let _span = tracing::info_span!("шаг партии").entered();
            // Время на экране каждого, сколько тиков назад: по нему бьют его руки.
            let ago: Vec<f64> = self.slots.iter().map(|s| s.conn.as_ref().map_or(0.0, |c| (p.tick as f64 - 1.0 - c.done as f64 - c.behind).clamp(0.0, REWIND))).collect();
            let (past, mut now) = (&p.past, Vec::<(usize, V3)>::new());
            p.game.step_around(DT, &inputs, &mut |g, k, before| {
                if !before {
                    for (i, at) in now.drain(..) {
                        g.horde.bodies[i].p = at;
                    }
                } else if inputs[k].attack && g.players[k].swing <= 0.0 || lands(&g.players[k], DT) {
                    now = rewind(g, past, ago[k], g.players[k].p);
                }
            });
            match &mut p.mind {
                Some(m) => m(&mut p.game),
                None => p.game.events.clear(),
            }
        }
        // Партия стоит, а сохранить её всё равно могут попросить.
        if let Some(f) = &mut self.hosting.keep {
            f(&p.game, &p.seats, false);
        }
        self.stats.step_avg = (self.stats.step_avg * self.stats.ticks + t0.elapsed()) / (self.stats.ticks + 1);
        p.news(&mut self.slots);
    }

    // Отправка

    fn send(&mut self, to: From, p: &Packet) {
        self.wires[to.0].send(to.1, &pack(p));
    }

    fn flush(&mut self, now: Instant) {
        for k in 0..self.slots.len() {
            let here: Vec<bool> = self.slots.iter().map(Slot::here).collect();
            let Some(c) = &mut self.slots[k].conn else { continue };
            let mut out = vec![];
            if let (Stage::Play(p), true) = (&self.stage, c.live) {
                out.push(p.snapshot(c, k, &here, now));
            } else if c.link.wants(now) || now.saturating_duration_since(c.sent) > Duration::from_millis(100) {
                out.push(c.link.wrap(now, MTU, |_| Body::None));
            }
            while out.len() <= EXTRA && c.link.more(now) {
                out.push(c.link.wrap(now, MTU, |_| Body::None));
            }
            if out.is_empty() {
                continue;
            }
            c.sent = now;
            let from = c.from;
            for b in out {
                self.stats.sent[k] += b.len() as u64 + UDP;
                self.second.1[k] += b.len() as u64 + UDP;
                self.wires[from.0].send(from.1, &b);
            }
        }
    }

    fn lobby(&self) -> Packet {
        Packet::Lobby(Lobby {
            id: self.id,
            name: self.title(),
            players: self.slots.iter().filter(|s| s.here()).count() as u8,
            max: MAX_PLAYERS as u8,
            open: matches!(self.stage, Stage::Lobby),
            gen_version: GEN,
        })
    }
    fn title(&self) -> String {
        let host = self.slots.get(self.host()).map_or("Свободное лобби".into(), |s| format!("Лобби: {}", s.name));
        clean_name(&self.hosting.name, &host)
    }

    /// Объявляет лобби во все сети: на каждой сетевой карте свой широковещательный адрес.
    fn call(&mut self, now: Instant) {
        let every = if matches!(self.stage, Stage::Lobby) { CALL } else { CALL * 4 };
        if !self.lan || self.called.is_some_and(|t| now - t < every) {
            return;
        }
        self.called = Some(now);
        // Карты перебираются, пока лобби открыто: кабель или Wi-Fi могли подключить позже.
        if matches!(self.stage, Stage::Lobby) || self.nets.is_empty() {
            self.nets = find::networks();
        }
        let b = pack(&self.lobby());
        if let Some(udp) = self.wires.last_mut() {
            for net in &self.nets {
                for port in find::EARS {
                    udp.send((*net, port).into(), &b);
                }
            }
        }
    }

    fn measure(&mut self, now: Instant) {
        if now - self.second.0 >= Duration::from_secs(1) {
            self.stats.peak = self.stats.peak.max(self.second.1.into_iter().max().unwrap_or(0));
            self.second = (now, [0; MAX_PLAYERS]);
        }
        let playing = matches!(self.stage, Stage::Play(_));
        if playing {
            let (s, spent) = (&mut self.stats, now.elapsed());
            s.ticks += 1;
            s.tick_max = s.tick_max.max(spent);
            s.heavy += (spent > BUDGET) as u32;
            s.late += (spent > TICK) as u32;
            s.tick_avg = (s.tick_avg * (s.ticks - 1) + spent) / s.ticks;
        }
        self.stats.players = self.slots.iter().filter(|s| s.here()).count() as u8;
        self.stats.playing = playing;
        *self.share.lock().unwrap_or_else(|e| e.into_inner()) = self.stats;
    }
}

/// Заголовки UDP и IP на каждый пакет.
pub const UDP: u64 = 28;

/// Сверка построенного города из `sim::Origin`: у всех игроков должна совпасть.
fn print(blocks: u64, city: u64) -> u64 {
    let mut d = Digest::default();
    d.put(blocks);
    d.put(city);
    d.value()
}
pub fn city_print(c: &City) -> u64 {
    let (mut blocks, mut city) = (Digest::default(), Digest::default());
    c.w.digest(&mut blocks);
    c.digest(&mut city);
    print(blocks.value(), city.value())
}

fn bare(g: &Game) -> Vec<u8> {
    g.c.boxes.chunks(8).map(|l| l.iter().enumerate().fold(0, |b, (i, x)| b | u8::from(g.bare(x.0)) << i)).collect()
}

/// Впускает игрока k в партию: номер, имена и всё, что изменилось с её начала.
fn enter(p: &mut Party, slots: &mut [Slot], k: usize) {
    let names = slots.iter().map(|s| s.name.clone()).collect();
    let log = slots[k].log.clone();
    let Some(c) = &mut slots[k].conn else { return };
    let l = &mut c.link;
    let me = &p.game.players[k];
    // Связь та же, а партия новая: у клиента всё пусто, и прежнее не в счёт. Иначе письмо и сумка новой партии не дошли бы.
    (c.hint, c.notes) = (None, 0);
    (c.cells, c.drops, c.traps, c.fires, c.bodies) = (vec![], vec![], vec![], vec![], vec![]);
    l.push(&Msg::Begin { k: k as u8, names, look: [me.yaw, me.pitch] });
    let blocks: Vec<(u32, u8)> = p.game.c.w.edits.iter().map(|c| (idx(*c) as u32, p.game.c.w.get(*c) as u8)).collect();
    for part in blocks.chunks(MAX_BLOCKS) {
        l.push(&Msg::Blocks(part.to_vec()));
    }
    let opened: Vec<u32> = p.opened.iter().copied().collect();
    for part in opened.chunks(MAX_BLOCKS) {
        l.push(&Msg::Opened(part.to_vec()));
    }
    l.push(&Msg::Bare(p.bare.clone()));
    l.push(&Msg::Kept(p.kept.clone()));
    l.push(&Msg::Parts(p.parts.clone()));
    l.push(&Msg::Story(p.story.clone()));
    for (t, s) in log {
        l.push(&Msg::Say(t, s));
    }
    if let Some(f) = p.game.flight {
        l.push(&Msg::Takeoff(f));
    }
    if let Some(s) = p.game.fate() {
        l.push(&Msg::End(s));
    }
    if let Some(s) = p.game.summary() {
        l.push(&Msg::End(s));
    }
    c.live = true;
}

impl Party {
    /// Что изменилось за тик — в надёжный поток каждому, кому это положено знать.
    fn news(&mut self, slots: &mut [Slot]) {
        let g = &mut *self.game;
        let mut common = vec![];
        let mut dirty = std::mem::take(&mut g.c.w.dirty);
        dirty.sort_unstable();
        dirty.dedup();
        common.extend(dirty.chunks(MAX_BLOCKS).map(|b| Msg::Blocks(b.iter().map(|c| (idx(*c) as u32, g.c.w.get(*c) as u8)).collect())));
        if g.opened.len() != self.opened.len() {
            let new: Vec<u32> = g.opened.iter().map(|c| idx(*c) as u32).filter(|c| !self.opened.contains(c)).collect();
            self.opened.extend(&new);
            common.extend(new.chunks(MAX_BLOCKS).map(|b| Msg::Opened(b.to_vec())));
        }
        // Остаток бывает только в обысканных, а их за партию сотни.
        let mut kept: Vec<u32> = g.opened.iter().filter(|c| g.kept(**c)).map(|c| idx(*c) as u32).collect();
        kept.sort_unstable();
        kept.truncate(MAX_BLOCKS);
        if kept != self.kept {
            self.kept.clone_from(&kept);
            common.push(Msg::Kept(kept));
        }
        if g.parts != self.parts {
            self.parts.clone_from(&g.parts);
            common.push(Msg::Parts(g.parts.clone()));
        }
        // Чужие неполные секунды на клавише никому не нужны, шлём только принятые просьбы.
        if let Some(f) = g.flight.filter(|_| !self.ended) {
            let asked = (0..sim::MAX_PLAYERS).filter(|k| f.voted(*k)).count();
            let first = self.flight.is_none();
            if self.flight.is_none_or(|w| w.1 != asked || f.t - w.0 > 2.0) {
                self.flight = Some((f.t, asked));
                common.push(Msg::Takeoff(f));
            }
            // Итог уходит вместе с началом сцены: кто потеряет создателя, досмотрит её сам.
            if first {
                common.extend(g.fate().map(Msg::End));
            }
        }
        let story = g.story_view();
        if story != self.story {
            self.story.clone_from(&story);
            common.push(Msg::Story(story));
        }
        if let Some(s) = g.summary().filter(|_| !self.ended) {
            self.ended = true;
            common.push(Msg::End(s));
        }
        // Часы ловушки и огня идут каждый тик, рисовать их не нужно.
        let traps: Vec<Trap> = g.traps.iter().map(|t| Trap { t: 0.0, ..*t }).collect();
        let fires: Vec<Fire> = g.fires.iter().map(|f| Fire { t: 0.0, ..*f }).collect();
        let fx = std::mem::take(&mut g.fx);
        for (k, s) in slots.iter_mut().enumerate() {
            let new: Vec<(f32, String)> = g.players[k].log.drain(..).map(|(t, s)| (t, clip(&s, 1000))).collect();
            s.log.extend(new.iter().cloned());
            while s.log.len() > 6 {
                s.log.pop_front();
            }
            let me = &g.players[k];
            let Some(c) = s.conn.as_mut().filter(|c| c.live) else { continue };
            common.iter().for_each(|m| c.link.push(m));
            for (t, s) in new {
                c.link.push(&Msg::Say(t, s));
            }
            for (text, at) in me.journal.iter().skip(c.notes) {
                c.link.push(&Msg::Note(clip(text, 8000), at.map(|c| idx(c) as u32)));
            }
            c.notes = me.journal.len();
            let mut parts = Patch::update(&mut c.cells, &me.cells, MAX_PILES).into_iter().peekable();
            while let Some(part) = parts.next() {
                c.link.push(&Msg::Cells { part, more: parts.peek().is_some() });
            }
            Patch::update(&mut c.drops, &g.drops, MAX_THINGS).into_iter().for_each(|p| c.link.push(&Msg::Drops(p)));
            Patch::update(&mut c.traps, &traps, MAX_THINGS).into_iter().for_each(|p| c.link.push(&Msg::Traps(p)));
            Patch::update(&mut c.fires, &fires, MAX_THINGS).into_iter().for_each(|p| c.link.push(&Msg::Fires(p)));
            // Подсказка меняется с поворотом головы: десяти раз в секунду достаточно.
            if (self.tick as usize + k).is_multiple_of(3) {
                let hint = if !me.up() || me.asleep.is_some() { None } else { g.hint(k).map(|h| clip(&h, 1000)) };
                if hint != c.hint {
                    c.link.push(&Msg::Hint(hint.clone()));
                    c.hint = hint;
                }
            }
            // Свои шаги клиент слышит сразу, из предсказания: место шага — его точные x и z.
            let mut heard: Vec<(f32, u8, Point)> = fx
                .iter()
                .filter(|(f, p)| !(*f == Fx::Step && p[0] == me.p[0] && p[2] == me.p[2]))
                .map(|(f, p)| (dist(*p, me.p), fx_code(*f), point(*p)))
                .filter(|(d, (_, far), _)| d <= far)
                .map(|(d, (n, _), p)| (d, n, p))
                .collect();
            if heard.len() > 24 {
                heard.sort_by(|a, b| a.0.total_cmp(&b.0));
                heard.truncate(24);
            }
            if !heard.is_empty() {
                c.link.push(&Msg::Fx(heard.into_iter().map(|h| (h.1, h.2)).collect()));
            }
        }
        let bodies = &g.horde.bodies;
        self.breaking = bodies.iter().enumerate().map(|(i, b)| self.walk.get(i).is_some_and(|w| w.0 != b.walk && w.1 == b.p)).collect();
        self.walk = bodies.iter().map(|b| (b.walk, b.p)).collect();
        if self.past.len() > PAST {
            self.past.pop_front();
        }
        self.past.push_back(bodies.iter().map(|b| b.p).collect());
    }

    fn snapshot(&self, c: &mut Conn, k: usize, here: &[bool], now: Instant) -> Vec<u8> {
        let g = &*self.game;
        let me = &g.players[k];
        let mut s = State {
            tick: self.tick,
            ack: c.done,
            lead: (if c.late > 0 { -f32::from(c.late) } else { c.early } * EARLY) as i8,
            owed: c.owed,
            time: g.time,
            lived: g.lived,
            clock: g.clock,
            day: g.day,
            sun: g.sun(),
            visible: g.visible(k),
            air: air(g.weather.air),
            me: Me::new(me),
            mates: g.players.iter().enumerate().filter(|m| m.0 != k).map(|(n, p)| MateState::new(n, p, here.get(n) == Some(&true))).collect(),
            bottles: near(g.bottles.iter().map(|b| (b.p, b.v, b.item)), me.p),
            shafts: near(g.shafts.iter().map(|b| (b.p, b.v, b.item)), me.p),
            bodies: vec![],
        };
        let size = postcard::to_stdvec(&s).expect("запись в память").len();
        let Conn { link, bodies, .. } = c;
        // Поток вперёд, но половина пакета всегда остаётся снимку, а если ему мало, то и больше.
        link.wrap(now, (MTU / 2 - HEAD).min((MTU - HEAD).saturating_sub(size + 2)), |room| {
            s.bodies = self.pick(bodies, me.p, room.saturating_sub(size + 2) / BODY);
            Body::State(Box::new(s))
        })
    }

    /// Тела для снимка: у кого срок обновления просрочен сильнее, тот первый. Не больше max.
    fn pick(&self, sent: &mut Vec<Sent>, me: V3, max: usize) -> Vec<u8> {
        let all = &self.game.horde.bodies;
        sent.resize(all.len(), Sent::default());
        let mut due: Vec<(f32, usize, [u8; BODY])> = vec![];
        for (i, b) in all.iter().enumerate().take(MAX_BODIES) {
            let d = dist(b.p, me);
            // Уже показанное тело уходит с запасом: на самой границе оно то пропадало бы, то прыгало на новое место.
            if d > if sent[i].tick > 0 { SIGHT + EDGE } else { SIGHT } {
                sent[i].tick = 0;
                continue;
            }
            let data = ghoul(i, b, self.breaking.get(i) == Some(&true), self.game.horde.silent(i)).pack();
            let s = &sent[i];
            // Стоящее тело уже известно точно: напоминаем раз в секунду.
            let gap = if data == s.data && s.same >= REPEATS { HZ } else { every(d) };
            let late = if s.tick == 0 { 100.0 } else { (self.tick - s.tick) as f32 / gap as f32 };
            if late >= 1.0 {
                due.push((late, i, data));
            }
        }
        if due.len() > max {
            due.select_nth_unstable_by(max, |a, b| b.0.total_cmp(&a.0));
            due.truncate(max);
        }
        let mut out = Vec::with_capacity(due.len() * BODY);
        for (_, i, data) in due {
            let s = &mut sent[i];
            s.same = if s.data == data && s.tick > 0 { s.same.saturating_add(1) } else { 0 };
            (s.tick, s.data) = (self.tick, data);
            out.extend(data);
        }
        out
    }
}

/// Ставит тела туда, где их видел игрок у места me, у которого экран отстаёт на ago тиков. Возвращает, кого вернуть и куда.
fn rewind(g: &mut Game, past: &VecDeque<Vec<V3>>, ago: f64, me: V3) -> Vec<(usize, V3)> {
    let mut now = vec![];
    for (i, b) in g.horde.bodies.iter_mut().enumerate().filter(|b| b.1.alive()) {
        let d = dist(b.p, me);
        if d > SIGHT {
            continue;
        }
        let back = ago as f32 + delay(d) / DT;
        let at = |n: usize| past.iter().rev().nth(n).and_then(|p| p.get(i)).copied();
        let n = back as usize;
        let (Some(a), Some(c)) = (at(n), at(n + 1)) else { continue };
        // Дальше восьми блоков тело не ходит, его переставили: на экране оно уже на новом месте.
        if dist(a, b.p) > 8.0 || dist(a, c) > 8.0 {
            continue;
        }
        now.push((i, b.p));
        let part = back - n as f32;
        b.p = std::array::from_fn(|x| a[x] + (c[x] - a[x]) * part);
    }
    now
}

/// Ближайшие летящие вещи.
fn near(list: impl Iterator<Item = (V3, V3, Item)>, me: V3) -> Vec<Flight> {
    let mut v: Vec<_> = list.map(|f| (dist(f.0, me), f)).filter(|f| f.0 < SIGHT).collect();
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    v.into_iter().take(MAX_FLIGHTS).map(|(_, (p, v, i))| Flight::new(p, v, i)).collect()
}

/// Тело глазами игрока.
fn ghoul(i: usize, b: &Ghoul, breaking: bool, hush: bool) -> BodyState {
    let mode = match b.mode {
        _ if !b.alive() => 3,
        Mode::Chase => 2,
        Mode::Look { .. } => 1,
        _ => 0,
    };
    BodyState { id: i as u16, p: b.p, yaw: b.yaw, mode, hit: b.hit > 0.0, stun: b.stun > 0.0, breaking, breed: b.breed, lame: b.limps(), asleep: b.asleep, hush }
}
