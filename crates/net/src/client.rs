//! Клиентская сторона: опрашивается из кадра, ничего не ждёт. Держит связь, свою копию мира,
//! предсказание своего движения и состояние для рисования.
use crate::far::{Code, Dialed, Door, Eye, Far, Route};
use crate::letter::{Outbox, Posting};
use crate::link::{HEAD, Link, TIMEOUT};
use crate::proto::*;
use crate::server::{Hosting, Server, Stats, UDP, city_print};
use crate::wire::{HERE, Udp, Wire, pipe};
use crate::{DT, SIGHT};
use citygen::City;
use save::report::Reject;
use sim::{Air, Breed, Drop as Lying, Fire, Input, Item, Made, Pile, Player, Rules, Setup, Size, Summary, Takeoff, Trap, foresee};
use std::collections::{BTreeMap, VecDeque};
use std::io;
use std::net::SocketAddr;
use std::str::FromStr;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use world::*;

/// Вход не удался, если сервер молчит столько.
const KNOCK: Duration = Duration::from_secs(5);
/// Столько клиент сам пытается вернуться в партию после обрыва.
const RETURN: Duration = Duration::from_secs(120);
/// Расхождение предсказания больше этого не сглаживается: игрока переставили.
const JUMP: f32 = 2.0;
/// Ввод приходит к серверу за столько тиков до исполнения.
const AHEAD: f32 = 0.3;
/// По стольким последним снимкам видно, насколько неровно идёт ввод.
const LEADS: usize = 60;
/// Больше этого чужие движения из-за рывков связи не задерживаем, секунды.
const SPARE: f32 = 0.15;
/// Столько снимков опоздало подряд — это уже не рывок, а новая задержка.
const TARDY: u32 = 15;
/// Байт потока рядом с вводом.
const ROOM: usize = 200;
/// Сколько сообщений хранить в `view().me.log`.
const LOG: usize = 30;

/// Что происходит со связью.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    /// Стучится в лобби.
    Joining,
    Lobby,
    /// Строит город и ждёт остальных.
    Building,
    Playing,
    /// Связь пропала во время партии, клиент возвращается сам. Картинка стоит.
    Returning,
    /// Всё кончено, причину покажи игроку. Этот `Client` больше не нужен.
    Lost(Why),
}

/// События лобби и связи по порядку.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum News {
    Joined(String),
    Left(String),
    /// Старт сорвался, все снова в лобби: почему.
    Cancelled(String),
    /// Партия началась (или вы в неё вернулись).
    Began,
    Lost(Why),
}

/// Куда возвращаться: по адресу в своей сети или по коду через интернет.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    Near(SocketAddr),
    Far(Code),
}
/// Пропуск на своё место: сохрани строкой (`to_string`) и верни через `Client::rejoin`, если игра упала.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ticket {
    pub to: Place,
    pub token: u64,
}
impl Ticket {
    /// Адрес в своей сети. None — пропуск через интернет.
    pub fn near(&self) -> Option<SocketAddr> {
        if let Place::Near(a) = self.to { Some(a) } else { None }
    }
}
impl std::fmt::Display for Ticket {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match &self.to {
            Place::Near(a) => write!(f, "{a}/{:016x}", self.token),
            Place::Far(c) => write!(f, "{c}/{:016x}", self.token),
        }
    }
}
impl FromStr for Ticket {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        let bad = || format!("не пропуск: {s}");
        let (a, t) = s.trim().split_once('/').ok_or_else(bad)?;
        let to = a.parse().map(Place::Near).or_else(|_| a.parse().map(Place::Far)).map_err(|_| bad())?;
        Ok(Ticket { to, token: u64::from_str_radix(t, 16).map_err(|_| bad())? })
    }
}

/// Другой игрок.
pub struct Mate {
    /// Номер игрока в партии.
    pub k: usize,
    pub name: String,
    /// На связи.
    pub here: bool,
    /// Место, взгляд, поза, сон, здоровье, оружие, замах, натяжение лука, убитые. Остальные поля чужого игрока не передаются.
    pub player: Player,
}

/// Тело для рисования.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BodyView {
    /// Постоянный номер тела.
    pub id: u16,
    pub p: V3,
    pub yaw: f32,
    /// Блоков в секунду и фаза шага, как `Body::walk`.
    pub speed: f32,
    pub walk: f32,
    pub alive: bool,
    /// Гонится за кем-то.
    pub chase: bool,
    /// Проверяет место.
    pub look: bool,
    /// Сколько секунд идёт замах (удар через полсекунды) и сколько тело оглушено; 0 — нет.
    pub hit: f32,
    pub stun: f32,
    /// Ломает преграду.
    pub breaking: bool,
    pub breed: Breed,
    pub lame: bool,
    pub asleep: bool,
    /// Притаилось в засаде: молчит.
    pub hush: bool,
}

/// Брошенная вещь или стрела в полёте.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flying {
    pub p: V3,
    pub v: V3,
    pub item: Item,
}

/// Всё, что нужно нарисовать в этом кадре. Обновляется в `Client::poll`.
pub struct View {
    /// Номер своего игрока.
    pub k: usize,
    /// Свой игрок: место сглажено между тиками, взгляд прямо из ввода. Здесь же раны, `act`, `log`, `journal`, сумка.
    /// Имена, вес, подписи и «поможет ли» считай с `Client::rules`: они уже с поправкой на сложность.
    pub me: Player,
    pub others: Vec<Mate>,
    /// Тела не дальше `SIGHT`.
    pub bodies: Vec<BodyView>,
    /// Брошенное, в том числе лежащая граната или хлопушка, и стрелы.
    pub bottles: Vec<Flying>,
    pub shafts: Vec<Flying>,
    /// Вещи на земле, ловушки и огонь. Время `t` у ловушек и огня не передаётся.
    pub drops: Vec<Lying>,
    pub traps: Vec<Trap>,
    pub fires: Vec<Fire>,
    /// Секунд с начала партии (сроки вещей, `log`), прожитое время для экрана и часы 0..24.
    /// Когда спят все, они идут быстрее.
    pub time: f32,
    pub lived: f64,
    pub clock: f32,
    /// Какой идёт день, с первого.
    pub day: u32,
    /// Свет: 1 днём, 0 глубокой ночью.
    pub sun: f32,
    /// Насколько свой игрок заметен улью, как `Game::visible`.
    pub visible: f32,
    /// Тучи, дождь и туман, от 0 до 1.
    pub air: Air,
    pub hint: Option<String>,
    /// Итог, когда партия кончилась.
    pub summary: Option<Summary>,
    /// Идёт финальная сцена. Между письмами сервера её секунды считает сам клиент.
    pub flight: Option<Takeoff>,
    /// Обысканные ящики.
    pub opened: Set<Cell>,
    /// Вынесенные до игроков и обысканные, где что-то осталось.
    pub bare: Set<Cell>,
    pub kept: Set<Cell>,
    /// Растёт, когда меняется любой из трёх списков.
    pub stock: u32,
    /// Детали в машине по порядку `Rules::car`.
    pub parts: Vec<u32>,
    /// Сводка сюжета. None, если партия не про самолёт.
    pub story: Option<sim::StoryView>,
}
impl View {
    fn new(k: usize, me: Player) -> Self {
        View {
            k,
            me,
            others: vec![],
            bodies: vec![],
            bottles: vec![],
            shafts: vec![],
            drops: vec![],
            traps: vec![],
            fires: vec![],
            time: 0.0,
            lived: 0.0,
            clock: 9.0,
            day: 1,
            sun: 1.0,
            visible: 1.0,
            air: Air::default(),
            hint: None,
            summary: None,
            flight: None,
            opened: Set::default(),
            bare: Set::default(),
            kept: Set::default(),
            stock: 0,
            parts: vec![],
            story: None,
        }
    }
}

/// Трафик и качество связи.
#[derive(Clone, Copy, Default, Debug)]
pub struct Traffic {
    /// Байт с заголовками UDP и IP.
    pub sent: u64,
    pub got: u64,
    /// Задержка туда и обратно, секунды (с ожиданием тика).
    pub rtt: f32,
    /// Сколько нажатие ждёт, пока его исполнят и ответ вернётся, секунды.
    pub wait: f32,
    /// Сверок предсказания, из них с расхождением больше сантиметра, самое большое расхождение.
    pub checks: u32,
    pub fixes: u32,
    /// Все расхождения вместе, метры.
    pub slid: f32,
    pub worst: f32,
}

/// Последние положения того, кто движется не сам.
struct Track<T> {
    /// Время сервера и состояние, по возрастанию.
    at: VecDeque<(f64, T)>,
    lag: f32,
}
impl<T: Copy> Track<T> {
    fn new() -> Self {
        Track { at: VecDeque::new(), lag: -1.0 }
    }
    fn add(&mut self, t: f64, s: T) {
        if self.at.back().is_none_or(|b| b.0 < t) {
            self.at.push_back((t, s));
            if self.at.len() > 16 {
                self.at.pop_front();
            }
        }
    }
    /// Соседние состояния для показа и доля пути между ними.
    fn pick(&mut self, now: f64, lag: f32, dt: f32) -> Option<(T, T, f32)> {
        // Задержка меняется плавно, иначе тело дёргалось бы на границе расстояний.
        self.lag = if self.lag < 0.0 { lag } else { self.lag + (lag - self.lag).clamp(-dt * 0.3, dt * 0.3) };
        let t = now - self.lag as f64;
        while self.at.len() > 1 && self.at[1].0 <= t {
            self.at.pop_front();
        }
        let a = *self.at.front()?;
        let b = *self.at.get(1).unwrap_or(&a);
        let part = if b.0 > a.0 { ((t - a.0) / (b.0 - a.0)).clamp(0.0, 1.0) as f32 } else { 0.0 };
        Some((a.1, b.1, part))
    }
}
struct Ghost {
    track: Track<BodyState>,
    view: BodyView,
}

/// Построенный мир, его сид и размер.
struct Built {
    seed: u64,
    size: Size,
    hash: u64,
    city: Box<City>,
}

/// Участник партии: создатель, вошедший или одиночный игрок.
pub struct Client {
    wire: Box<dyn Wire>,
    /// Сервер в этой же программе: у создателя и в одиночной игре.
    server: Option<Server>,
    /// Вошли по коду: что с этой связью.
    far: Option<Eye>,
    /// Одиночная игра: готовность и старт сами.
    solo: bool,
    name: String,
    /// Постоянный номер игрока.
    id: u64,
    /// Данные игры как в файлах и они же с поправкой на настройки партии.
    base: Rules,
    rules: Rules,
    setup: Setup,
    /// Число, по которому узнаётся ответ на наш вход.
    nonce: u64,
    to: SocketAddr,
    token: Option<u64>,
    link: Option<Link>,
    key: u64,
    phase: Phase,
    /// С какого времени фаза и когда последний раз отправляли.
    since: Instant,
    sent: Instant,
    knocked: Option<Instant>,
    members: Vec<Member>,
    /// Лобби собирает продолжение сохранённой партии.
    saved: bool,
    host: usize,
    you: usize,
    job: Option<(u64, JoinHandle<Built>)>,
    built: Option<Built>,
    // Предсказание
    pred: Player,
    /// Ячейки, как их знает сервер: своё перекладывание предсказано уже в `pred`.
    cells: Vec<Option<Pile>>,
    prev: V3,
    /// Сдвиг глаз (`Player::lift`) на том же тике, что и `prev`.
    rise: f32,
    /// Остаток сглаживаемого расхождения.
    off: V3,
    acc: f32,
    /// Ввод, накопленный с прошлого тика: короткое нажатие между тиками не теряется.
    held: Input,
    moves: VecDeque<(u32, Move)>,
    next: u32,
    /// За сколько тиков до исполнения приходил к серверу недавний ввод, если пересчитать на нынешние часы.
    leads: VecDeque<f32>,
    /// Последний тик ввода, исполненный сервером.
    acked: u32,
    paused: bool,
    /// Куда человек смотрит в начале партии: поворот и наклон.
    look: [f32; 2],
    // Чужие движения
    tick: u32,
    epoch: Instant,
    /// Время сервера минус наше.
    shift: Option<f64>,
    /// Насколько позже обычного показывать чужие движения из-за рывков связи, секунды: сколько нужно и сколько есть.
    spare: f32,
    hold: f32,
    /// Сколько снимков подряд опоздало.
    tardy: u32,
    mates: Vec<Track<MateState>>,
    ghosts: BTreeMap<u16, Ghost>,
    /// Брошенное и стрелы из последнего снимка.
    flights: [Vec<Flight>; 2],
    view: View,
    /// Итог, который ждёт после финальной сцены.
    fate: Option<Summary>,
    /// Связи больше нет и не будет, но сцену или итог ещё смотрят.
    alone: bool,
    /// Сумка этой партии уже пришла. После возвращения её присылают заново.
    packed: bool,
    /// Ячейки пришли целиком; человеку их отдаст ближайший снимок.
    came: bool,
    fx: Vec<(Fx, V3)>,
    news: Vec<News>,
    traffic: Traffic,
    /// Отчёт об ошибке в пути и чем кончился прошлый.
    report: Option<Outbox>,
    posted: Option<Result<(), Reject>>,
}

impl Client {
    /// Одиночная игра: сервер в этой же программе, без сети и лобби.
    pub fn solo(name: &str, hosting: Hosting) -> io::Result<Self> {
        Self::with_server(name, hosting, false)
    }
    /// Создать лобби в локальной сети и войти в него создателем.
    pub fn host(name: &str, hosting: Hosting) -> io::Result<Self> {
        Self::with_server(name, hosting, true)
    }
    fn with_server(name: &str, hosting: Hosting, lan: bool) -> io::Result<Self> {
        let (a, b) = pipe();
        let rules = hosting.rules.clone();
        let server = Server::launch(hosting, Some(b), lan)?;
        let mut c = Self::new(Box::new(a), HERE, name, rules, None);
        c.server = Some(server);
        c.solo = !lan;
        Ok(c)
    }
    /// Войти в найденное лобби (`Found::addr`).
    pub fn join(addr: SocketAddr, name: &str, rules: Rules) -> io::Result<Self> {
        Ok(Self::new(Box::new(Udp::bind([0])?), addr, name, rules, None))
    }
    /// Войти по коду через интернет. Соединение поднимается само, до этого `phase` стоит на `Joining`.
    pub fn call(code: &Code, name: &str, rules: Rules) -> io::Result<Self> {
        Ok(Self::through(Far::dial(code, Route::default())?, name, rules, None))
    }
    /// То же по готовому проводу.
    pub fn through(far: Far, name: &str, rules: Rules, token: Option<u64>) -> Self {
        let eye = far.eye();
        let mut c = Self::new(Box::new(far), HERE, name, rules, token);
        c.far = Some(eye);
        c
    }
    /// Вернуться на своё место в идущей партии, например после падения игры.
    pub fn rejoin(ticket: &Ticket, name: &str, rules: Rules) -> io::Result<Self> {
        let token = Some(ticket.token);
        Ok(match &ticket.to {
            Place::Near(a) => Self::new(Box::new(Udp::bind([0])?), *a, name, rules, token),
            Place::Far(c) => Self::through(Far::dial(c, Route::default())?, name, rules, token),
        })
    }
    /// Поверх своего провода: имитатор плохой сети (`Noisy`), другой транспорт.
    pub fn over(wire: Box<dyn Wire>, addr: SocketAddr, name: &str, rules: Rules, token: Option<u64>) -> Self {
        Self::new(wire, addr, name, rules, token)
    }

    fn new(wire: Box<dyn Wire>, to: SocketAddr, name: &str, rules: Rules, token: Option<u64>) -> Self {
        let now = Instant::now();
        let me = Player::new([0.0; 3], &rules);
        Client {
            wire,
            server: None,
            far: None,
            solo: false,
            name: clean_name(name, "Игрок"),
            nonce: random(),
            id: random(),
            setup: Setup::new(0, &rules),
            base: rules.clone(),
            rules,
            to,
            token,
            link: None,
            key: 0,
            phase: Phase::Joining,
            since: now,
            sent: now,
            knocked: None,
            members: vec![],
            saved: false,
            host: 0,
            you: 0,
            job: None,
            built: None,
            pred: me.clone(),
            cells: vec![],
            prev: [0.0; 3],
            rise: 0.0,
            off: [0.0; 3],
            acc: 0.0,
            held: Input::default(),
            moves: VecDeque::new(),
            next: 1,
            leads: VecDeque::new(),
            acked: 0,
            paused: false,
            look: [0.0; 2],
            tick: 0,
            epoch: now,
            shift: None,
            spare: 0.0,
            hold: 0.0,
            tardy: 0,
            mates: vec![],
            ghosts: BTreeMap::new(),
            flights: [vec![], vec![]],
            view: View::new(0, me),
            fate: None,
            alone: false,
            packed: false,
            came: false,
            fx: vec![],
            news: vec![],
            traffic: Traffic::default(),
            report: None,
            posted: None,
        }
    }

    /// Представиться постоянным номером этого компьютера: по нему игрок получает своего человека в продолженной
    /// партии и возвращается в идущую. Зови до первого `poll`.
    pub fn known_as(mut self, id: u64) -> Self {
        self.id = id;
        self
    }

    // Лобби

    pub fn phase(&self) -> Phase {
        self.phase
    }
    /// Партию можно показывать: пришли и первый снимок, и сумка. Раньше сумка пуста, а люди стоят в углу карты.
    pub fn settled(&self) -> bool {
        self.phase == Phase::Playing && self.view.time > 0.0 && self.packed
    }
    /// Связь пропала: сколько секунд ещё ждём сервер.
    pub fn patience(&self) -> f32 {
        if self.phase == Phase::Returning { RETURN.saturating_sub(self.since.elapsed()).as_secs_f32() } else { 0.0 }
    }
    /// Игроки лобби и партии по номерам.
    pub fn members(&self) -> &[Member] {
        &self.members
    }
    /// Номер создателя и свой номер в `members`.
    pub fn host_index(&self) -> usize {
        self.host
    }
    pub fn my_index(&self) -> usize {
        self.you
    }
    /// Настройки партии: в лобби — какими их видят все, в партии — с какими она идёт.
    pub fn setup(&self) -> &Setup {
        &self.setup
    }
    /// Вы создали это лобби, и партия ещё не началась.
    pub fn leads(&self) -> bool {
        self.phase == Phase::Lobby && self.host == self.you && !self.members.is_empty()
    }
    /// Лобби собирает продолжение сохранённой партии: места ждут прежних игроков, настройки те же.
    pub fn saved(&self) -> bool {
        self.saved
    }
    /// Настройки можно менять: вы создатель, и партия новая.
    pub fn can_choose(&self) -> bool {
        self.leads() && !self.saved
    }
    /// Поменять настройки партии. Готовность остальных сбрасывается: они соглашались на другие.
    /// Границы — в `rules().modes`, другой город — другой `seed`. Ошибка — готовый текст для экрана.
    pub fn choose(&mut self, setup: Setup) -> Result<(), String> {
        if !self.can_choose() {
            return Err("Настройки меняет создатель, пока новая партия не началась".into());
        }
        setup.check(&self.base)?;
        if setup != self.setup {
            self.setup = setup;
            self.ask(&Ask::Setup(setup));
        }
        Ok(())
    }
    /// Цель партии словами.
    pub fn goal(&self) -> &str {
        self.base.modes.goal(self.setup.aim)
    }
    /// Кнопка «Готов».
    pub fn ready(&mut self, on: bool) {
        self.ask(&Ask::Ready(on));
    }
    /// Кнопку «Начать» можно нажать: вы создатель и все, кто в лобби, готовы.
    pub fn can_start(&self) -> bool {
        self.leads() && self.members.iter().filter(|m| m.here).all(|m| m.ready)
    }
    /// Кнопка «Начать».
    pub fn start(&mut self) {
        if self.can_start() {
            self.ask(&Ask::Start);
        }
    }
    /// После конца партии создатель собирает всех снова в лобби с теми же настройками и новым городом.
    /// В одиночной игре сразу новая партия.
    pub fn again(&mut self) {
        self.ask(&Ask::Again);
    }
    /// Пауза; действует, пока в партии один человек.
    pub fn pause(&mut self, on: bool) {
        if self.members.len() == 1 && on != self.paused {
            self.paused = on;
            self.ask(&Ask::Pause(on));
        }
    }
    /// События с прошлого вызова.
    pub fn take_news(&mut self) -> Vec<News> {
        std::mem::take(&mut self.news)
    }
    /// Пропуск для возвращения; None, пока не вошли или сервер в этой же программе.
    pub fn ticket(&self) -> Option<Ticket> {
        let to = self.far.as_ref().map_or(Place::Near(self.to), |f| Place::Far(f.code()));
        self.token.filter(|_| self.server.is_none()).map(|token| Ticket { to, token })
    }

    // Интернет

    /// Попросить у Cloudflare код, по которому входят через интернет. Может только создатель; что вышло, говорит `door`.
    pub fn invite(&self) {
        self.invite_by(Route::default());
    }
    pub fn invite_by(&self, route: Route) {
        if let Some(s) = self.server.as_ref().filter(|_| !self.solo) {
            s.gate().open(route);
        }
    }
    /// Код создателя или почему его нет.
    pub fn door(&self) -> Door {
        self.server.as_ref().map_or(Door::Shut, |s| s.gate().door())
    }
    /// Вошли по коду через интернет.
    pub fn far(&self) -> Option<&Eye> {
        self.far.as_ref()
    }

    // Отчёт об ошибке

    /// Сервер в этой же программе: отчёты и сохранения лежат на этом компьютере.
    pub fn hosts(&self) -> bool {
        self.server.is_some()
    }
    /// Отправить создателю отчёт (`save::report::Report::pack`). Прошлый, если ещё в пути, бросается.
    pub fn report(&mut self, data: Vec<u8>) {
        (self.report, self.posted) = (Some(Outbox::new(data)), None);
    }
    /// Что с отчётом. Конец говорится один раз.
    pub fn posting(&mut self) -> Option<Posting> {
        self.posted.take().map(Posting::Done).or(self.report.as_ref().map(|r| Posting::Going(r.part())))
    }

    // Партия

    /// Куда смотреть, пока партия не на экране и взгляд ещё не за игроком: с этого он и начнёт.
    pub fn look(&self) -> [f32; 2] {
        self.look
    }
    /// Состояние для рисования.
    pub fn view(&self) -> &View {
        &self.view
    }
    /// Город с пришедшими изменениями. None, пока не построен.
    pub fn city(&self) -> Option<&City> {
        self.built.as_ref().map(|b| &*b.city)
    }
    /// Сид построенного города.
    pub fn seed(&self) -> Option<u64> {
        self.built.as_ref().map(|b| b.seed)
    }
    /// Блоки, изменённые с прошлого вызова (`World::dirty`).
    pub fn take_dirty(&mut self) -> Vec<Cell> {
        self.built.as_mut().map(|b| std::mem::take(&mut b.city.w.dirty)).unwrap_or_default()
    }
    /// Звуки и вспышки с прошлого вызова.
    pub fn take_fx(&mut self) -> Vec<(Fx, V3)> {
        std::mem::take(&mut self.fx)
    }
    /// Данные игры; в партии — с поправкой на её сложность и длину суток.
    pub fn rules(&self) -> &Rules {
        &self.rules
    }
    /// Блок, на который смотрит игрок, в пределах руки: для рамки вокруг него.
    pub fn target(&self) -> Option<Cell> {
        let me = &self.view.me;
        self.city()?.w.ray(me.eye(), me.dir(), 3.0, B::grab).map(|t| t.0)
    }
    pub fn traffic(&self) -> Traffic {
        Traffic { rtt: self.link.as_ref().map_or(0.0, |l| l.rtt), ..self.traffic }
    }
    /// Замеры сервера, если он в этой же программе.
    pub fn server_stats(&self) -> Option<Stats> {
        self.server.as_ref().map(|s| s.stats())
    }
    /// Порт своего лобби.
    pub fn server_port(&self) -> Option<u16> {
        self.server.as_ref().map(|s| s.port())
    }

    /// Раз в кадр: принять, предсказать, отправить, подготовить `view`. dt — длина кадра в секундах.
    /// Одноразовые нажатия (jump, press, throw, board, item, sleep, drop, scrap, reload, trigger) ставь только
    /// в кадре нажатия, остальное, в том числе attack, — пока держат кнопку.
    pub fn poll(&mut self, dt: f32, input: &Input) {
        if let Phase::Lost(_) = self.phase {
            return;
        }
        let dt = if dt.is_finite() { dt.clamp(0.0, 0.25) } else { 0.0 };
        let now = Instant::now();
        for _ in 0..1024 {
            let Some((at, from, b)) = self.wire.recv_at() else { break };
            self.packet(from, &b, at);
            if let Phase::Lost(_) = self.phase {
                return;
            }
        }
        self.watch(now);
        self.build();
        let mut fresh = false;
        if self.phase == Phase::Playing && !self.paused {
            fresh = self.advance(dt, input);
        }
        self.film(dt, input);
        self.transmit(now, fresh);
        if self.phase == Phase::Playing {
            self.show(now, dt, input);
        }
    }

    // Связь

    pub(crate) fn ask(&mut self, a: &Ask) {
        if let Some(l) = &mut self.link {
            l.push(a);
        }
    }

    /// Секунды финальной сцены. Они идут и без связи: город и итог у каждого уже есть.
    fn film(&mut self, dt: f32, input: &Input) {
        let lost = self.alone || self.phase == Phase::Returning;
        let (false, true, Some(f)) = (self.paused, lost || self.phase == Phase::Playing, &mut self.view.flight) else { return };
        f.t = (f.t + dt).min(f.length());
        if !lost || self.view.summary.is_some() {
            return;
        }
        let k = self.view.k;
        if self.alone && !f.voted(k) {
            f.skip[k] = if input.hold { f.skip[k].max(0.0) + dt } else { 0.0 };
        }
        if f.t >= f.length() || self.alone && f.voted(k) {
            f.t = f.length();
            self.view.summary = self.fate.clone();
        }
    }
    /// Партия решена: идёт финальная сцена или показан итог. Связь для этого больше не нужна.
    fn decided(&self) -> bool {
        self.view.summary.is_some() || self.view.flight.is_some() && self.fate.is_some()
    }
    /// Создателя больше нет, но сцену и итог досматривают.
    pub fn alone(&self) -> bool {
        self.alone
    }

    fn lose(&mut self, why: Why) {
        if matches!(self.phase, Phase::Playing | Phase::Returning) && self.decided() && why != Why::World {
            (self.phase, self.link, self.alone) = (Phase::Playing, None, true);
            return;
        }
        self.phase = Phase::Lost(why);
        self.news.push(News::Lost(why));
        self.link = None;
        self.job = None;
        if self.report.take().is_some() {
            self.posted = Some(Err(Reject::Lost));
        }
    }

    fn packet(&mut self, from: SocketAddr, b: &[u8], now: Instant) {
        // Ответить могут и с другой сетевой карты сервера, поэтому свой пакет узнаётся по числу, а не по адресу.
        let seeking = self.link.is_none();
        match unpack(b) {
            Got::Foreign { .. } if seeking && from == self.to => self.lose(Why::Version),
            Got::Ours(Packet::Welcome { nonce, key, token }) if seeking && nonce == self.nonce => {
                self.key = key;
                self.token = Some(token);
                self.link = Some(Link::new(key, now));
                if let Some(r) = &mut self.report {
                    r.restart();
                }
                self.moves.clear();
                self.next = 1;
                self.tick = 0;
                if self.phase == Phase::Joining {
                    self.set(Phase::Lobby, now);
                }
            }
            Got::Ours(Packet::Refuse { nonce, why }) if seeking && nonce == self.nonce => self.lose(why),
            Got::Ours(Packet::Bye { key, why }) if !seeking && key == self.key => {
                // Сервер счёл нас пропавшими: пробуем вернуться.
                if why == Why::Silent && matches!(self.phase, Phase::Playing | Phase::Returning) { self.dropped(now) } else { self.lose(why) }
            }
            Got::Ours(Packet::Data(d)) if d.key == self.key => {
                let Some(l) = &mut self.link else { return };
                self.traffic.got += b.len() as u64 + UDP;
                if l.take(now, &d).is_err() {
                    return self.lose(Why::Broken);
                }
                loop {
                    match self.link.as_mut().map_or(Ok(None), |l| l.read::<Msg>(MAX_MSG)) {
                        Ok(Some(m)) => self.message(m, now),
                        Ok(None) => break,
                        Err(_) => return self.lose(Why::Broken),
                    }
                }
                if let Body::State(s) = d.body
                    && self.phase == Phase::Playing {
                        self.state(&s, now);
                    }
            }
            _ => {}
        }
    }

    fn set(&mut self, p: Phase, now: Instant) {
        if self.phase != p {
            self.phase = p;
            self.since = now;
        }
    }

    /// Связь пропала: во время партии возвращаемся по жетону, иначе всё.
    fn dropped(&mut self, now: Instant) {
        if matches!(self.phase, Phase::Playing | Phase::Returning) && self.token.is_some() {
            self.link = None;
            self.knocked = None;
            self.nonce = random();
            self.set(Phase::Returning, now);
        } else {
            self.lose(Why::Silent);
        }
    }

    fn watch(&mut self, now: Instant) {
        if self.alone {
            return;
        }
        if self.server.as_ref().is_some_and(|s| !s.alive()) {
            return self.lose(Why::Crashed);
        }
        match &self.link {
            Some(l) if now.saturating_duration_since(l.seen) > TIMEOUT => self.dropped(now),
            Some(_) => {}
            None => {
                if self.phase == Phase::Joining {
                    match self.far.as_ref().map(Eye::state) {
                        Some(Dialed::Trying) => self.since = now,
                        Some(Dialed::Failed(f)) => return self.lose(Why::Code(f)),
                        _ => {}
                    }
                }
                let limit = if self.phase == Phase::Joining { KNOCK } else { RETURN };
                if now - self.since > limit {
                    return self.lose(Why::Silent);
                }
                if self.knocked.is_none_or(|t| now - t > Duration::from_millis(250)) {
                    self.knocked = Some(now);
                    let h = Hello { nonce: self.nonce, name: self.name.clone(), id: self.id, token: self.token, gen_version: GEN, rules: self.base.print };
                    self.wire.send(self.to, &pack(&Packet::Hello(h)));
                }
            }
        }
    }

    fn transmit(&mut self, now: Instant, fresh: bool) {
        let Some(l) = &mut self.link else { return };
        if !fresh && !l.wants(now) && now - self.sent < Duration::from_millis(100) {
            return;
        }
        // Не чаще тиков: иначе на 144 кадрах в секунду каждый кадр повторял бы неподтверждённое.
        if !fresh && now - self.sent < Duration::from_millis(25) {
            return;
        }
        self.sent = now;
        let list: Vec<Move> = self.moves.iter().map(|m| m.1).collect();
        let seen = self.shift.map_or(0.0, |s| (now - self.epoch).as_secs_f64() + s - self.hold as f64) / DT as f64 * SEEN;
        let body = self.moves.front().map_or(Body::None, |m| Body::Moves { first: m.0, seen: seen as u32, list });
        // Просьбы короткие, ввод за 64 тика тоже влезает рядом. Отчёт берёт место, которое ввод оставил.
        let room = self.report.as_mut().map_or(ROOM, |r| {
            r.feed(l);
            let taken = postcard::to_stdvec(&body).map_or(MTU, |b| b.len());
            (MTU - HEAD).saturating_sub(taken).max(ROOM)
        });
        let b = l.wrap(now, room, |_| body);
        self.traffic.sent += b.len() as u64 + UDP;
        self.wire.send(self.to, &b);
    }

    // Мир

    fn build(&mut self) {
        if let Some((seed, _)) = self.job.take_if(|j| j.1.is_finished()).and_then(|(seed, j)| Some((seed, self.built = Some(j.join().ok()?)))) {
            self.built_ask(seed);
        } else if self.phase == Phase::Building && self.job.is_none() && self.built.is_none() {
            // Поток постройки упал.
            self.lose(Why::World);
        }
    }
    fn built_ask(&mut self, seed: u64) {
        if let Some(hash) = self.built.as_ref().filter(|b| b.seed == seed).map(|b| b.hash) {
            self.ask(&Ask::Built { seed, hash });
        }
    }

    fn message(&mut self, m: Msg, now: Instant) {
        let v = &mut self.view;
        match m {
            Msg::Roster { host, you, open, saved, list } => {
                self.saved = saved;
                for (a, b, make) in [(&list, &self.members, News::Joined as fn(String) -> News), (&self.members, &list, News::Left)] {
                    let new = a.iter().filter(|m| m.here && b.iter().all(|o| !o.here || o.name != m.name)).map(|m| make(m.name.clone()));
                    self.news.extend(new);
                }
                (self.host, self.you, self.members) = (host as usize, you as usize, list);
                if open {
                    // Мир прошлой партии изменён, для новой он не годится.
                    self.job = None;
                    self.built = None;
                    self.paused = false;
                    self.set(Phase::Lobby, now);
                    if self.solo {
                        match self.members.get(self.you) {
                            Some(m) if !m.ready => self.ask(&Ask::Ready(true)),
                            _ => self.ask(&Ask::Start),
                        }
                    }
                }
            }
            Msg::Setup(s) => self.setup = s,
            Msg::Report(r) => {
                if self.report.take().is_some() {
                    self.posted = Some(r);
                }
            }
            Msg::Load { seed, size } => {
                if self.phase != Phase::Returning {
                    self.set(Phase::Building, now);
                }
                if self.built.as_ref().is_some_and(|b| (b.seed, b.size) == (seed, size)) {
                    // Вернулись в ту же партию: мир уже есть, сервер пришлёт все изменения заново.
                    self.built_ask(seed);
                } else if self.job.as_ref().is_none_or(|j| j.0 != seed) {
                    self.built = None;
                    let work = move || {
                        let city = Box::new(City::shared(seed, size));
                        Built { seed, size, hash: city_print(&city), city }
                    };
                    self.job = Some((seed, std::thread::spawn(work)));
                }
            }
            Msg::Cancel(text) => {
                self.news.push(News::Cancelled(text));
                if self.solo {
                    // Лобби, где об этом можно сказать, нет, а сам старт повторять незачем: выйдет то же.
                    self.lose(Why::Start);
                }
            }
            Msg::Begin { k, names, look } => {
                self.look = look;
                self.rules = self.base.clone();
                self.rules.tune(&self.setup);
                let me = Player::new([0.0; 3], &self.rules);
                let stock = v.stock + 1;
                *v = View { stock, ..View::new(k as usize, me.clone()) };
                self.fate = None;
                self.pred = me;
                self.cells.clear();
                (self.packed, self.came) = (false, false);
                v.others = names.into_iter().enumerate().filter(|n| n.0 != v.k).map(|(k, name)| Mate { k, name, here: true, player: Player::new([0.0; 3], &self.rules) }).collect();
                self.mates = v.others.iter().map(|_| Track::new()).collect();
                self.ghosts.clear();
                self.flights = [vec![], vec![]];
                self.shift = None;
                (self.spare, self.hold) = (0.0, 0.0);
                self.acc = 0.0;
                (self.leads, self.acked) = (VecDeque::new(), 0);
                self.held = Input::default();
                self.news.push(News::Began);
                self.set(Phase::Playing, now);
                // Паузу могли снять или поставить, пока связи не было.
                if self.members.len() == 1 {
                    self.ask(&Ask::Pause(self.paused));
                }
            }
            Msg::Blocks(list) => {
                if let Some(b) = &mut self.built {
                    for (i, n) in list {
                        if let (Some(c), Some(n)) = (place(i), block(n)) {
                            b.city.w.set(c, n);
                        }
                    }
                }
            }
            Msg::Opened(list) => {
                v.opened.extend(list.into_iter().filter_map(place));
                v.stock += 1;
            }
            Msg::Bare(bits) => {
                let boxes = self.built.iter().flat_map(|b| &b.city.boxes);
                v.bare = boxes.enumerate().filter(|(i, _)| bits.get(i / 8).is_some_and(|b| b >> (i % 8) & 1 == 1)).map(|b| b.1.0).collect();
                v.stock += 1;
            }
            Msg::Kept(list) => {
                v.kept = list.into_iter().filter_map(place).collect();
                v.stock += 1;
            }
            Msg::Parts(p) => v.parts = p,
            Msg::Story(s) => v.story = s,
            Msg::Cells { part, more } => {
                part.apply(&mut self.cells);
                self.came = !more;
            }
            Msg::Drops(p) => p.apply(&mut v.drops),
            Msg::Traps(p) => p.apply(&mut v.traps),
            Msg::Fires(p) => p.apply(&mut v.fires),
            Msg::Hint(h) => v.hint = h,
            Msg::Say(t, s) => {
                v.me.log.push_back((t, s));
                if v.me.log.len() > LOG {
                    v.me.log.pop_front();
                }
            }
            Msg::Note(text, at) => v.me.journal.push((text, at.and_then(place))),
            Msg::Fx(list) => self.fx.extend(list.into_iter().filter_map(|(n, p)| Some((fx(n)?, spot(p))))),
            // Первый итог приходит вместе со сценой, показывать его рано.
            Msg::End(s) if v.flight.is_some() && self.fate.is_none() => self.fate = Some(s),
            Msg::End(s) => v.summary = Some(s),
            // Часы сцены идут и сами. Сообщение опаздывает на дорогу, поэтому назад отступаем понемногу, а вперёд сразу.
            Msg::Takeoff(f) => {
                let own = v.flight.map(|w| w.t).filter(|t| *t > f.t && *t - f.t < 2.0);
                v.flight = Some(Takeoff { t: own.map_or(f.t, |t| t + (f.t - t) * 0.3), ..f });
            }
        }
    }

    // Предсказание

    /// Тики ввода за этот кадр. Каждый сразу исполняется у себя той же физикой, что на сервере.
    fn advance(&mut self, dt: f32, input: &Input) -> bool {
        let h = &mut self.held;
        // Ячейка относится к той же просьбе, что и вещь.
        let from = if input.item.is_some() || input.drop.is_some() || input.scrap.is_some() { input.from } else { h.from };
        *h = Input {
            jump: h.jump | input.jump,
            press: h.press | input.press,
            attack: h.attack | input.attack,
            throw: h.throw | input.throw,
            board: h.board | input.board,
            item: input.item.or(h.item),
            slot: input.slot.or(h.slot),
            shift: input.shift.or(h.shift),
            from,
            sleep: h.sleep | input.sleep,
            drop: input.drop.or(h.drop),
            scrap: input.scrap.or(h.scrap),
            reload: h.reload | input.reload,
            trigger: h.trigger | input.trigger,
            ..*input
        };
        // Первый снимок ещё не пришёл: непонятно, где стоим.
        if self.tick == 0 {
            return false;
        }
        // Часы клиента чуть ускоряются или замедляются, чтобы ввод приходил к серверу перед самым тиком: лишнее ожидание
        // видно на каждой двери и каждом ударе.
        // Равняемся на худший из недавних: средний прятал бы пакеты, которые едва успели.
        let worst = self.leads.iter().copied().reduce(f32::min).unwrap_or(AHEAD);
        let push = dt * ((AHEAD - worst) * 0.05).clamp(-0.05, 0.05);
        self.leads.iter_mut().for_each(|l| *l += push / DT);
        self.acc += dt + push;
        let mut fresh = false;
        while self.acc >= DT {
            if self.moves.len() >= MAX_PENDING {
                // Связь встала: ждём, нажатия копятся.
                self.acc = 0.0;
                break;
            }
            self.acc -= DT;
            let m = Move::new(&self.held);
            // Удар держат: кадр может быть длиннее тика, и лук не должен выстрелить сам.
            self.held = Input { attack: input.attack, ..Move::new(&self.held).again().input() };
            self.moves.push_back((self.next, m));
            self.next += 1;
            (self.prev, self.rise) = (self.pred.p, self.pred.lift);
            if let Some(b) = &self.built
                && self.view.summary.is_none() && self.view.flight.is_none() {
                    let mut made = vec![];
                    foresee(&mut self.pred, &b.city.w, &self.rules, DT, &m.input(), &mut made);
                    self.fx.extend(made.into_iter().filter_map(|m| if let Made::Step(p) = m { Some((Fx::Step, p)) } else { None }));
                }
            fresh = true;
        }
        fresh
    }

    fn state(&mut self, s: &State, now: Instant) {
        let at = s.tick as f64 * DT as f64;
        let old = s.tick <= self.tick;
        // Тела из опоздавшего пакета ещё пригодятся, остальное уже новее.
        for b in s.bodies.as_chunks::<BODY>().0 {
            let b = BodyState::unpack(b);
            self.ghosts.entry(b.id).or_insert_with(|| Ghost { track: Track::new(), view: ghost(&b) }).track.add(at, b);
        }
        if old {
            return;
        }
        let first = self.tick == 0;
        // Сервер прожил тик без нашего ввода или выбросил лишний: запас у всех следующих изменился на столько же.
        let slip = if self.acked == 0 { 0.0 } else { (s.tick - self.tick) as f32 - s.ack.saturating_sub(self.acked) as f32 };
        self.leads.iter_mut().for_each(|l| *l += slip);
        (self.tick, self.acked) = (s.tick, s.ack);
        // Рывок связи сюда не входит: запас на него сделал бы медленными все нажатия, а не одно.
        if s.lead >= 0 && s.ack > 0 {
            self.leads.push_back(s.lead as f32 / EARLY);
            if self.leads.len() > LEADS {
                self.leads.pop_front();
            }
        }
        let local = (now - self.epoch).as_secs_f64();
        let shift = self.shift.get_or_insert(at - local);
        let miss = at - local - *shift;
        // Часы идут по снимкам, которые пришли вовремя: пачка опоздавших отвела бы их назад, и все на экране замерли бы.
        // Опаздывают все подряд — значит, такой теперь стала связь, и часы идут за ней.
        self.tardy = if miss < -0.01 { self.tardy + 1 } else { 0 };
        if miss.abs() > 0.5 {
            *shift += miss;
            self.spare = 0.0;
        } else {
            *shift += miss * if miss < 0.0 && self.tardy < TARDY { 0.005 } else { 0.05 };
        }
        let v = &mut self.view;
        (v.time, v.lived, v.clock, v.day, v.sun, v.visible, v.air) = (s.time, s.lived, s.clock, s.day, s.sun, s.visible, s.weather());
        self.flights = [s.bottles.clone(), s.shafts.clone()];
        for m in &s.mates {
            if let Some(k) = self.view.others.iter().position(|o| o.k == m.k as usize) {
                self.mates[k].add(at, *m);
            }
        }
        // Сверка: берём ответ сервера и заново исполняем всё, чего он ещё не видел.
        while self.moves.front().is_some_and(|m| m.0 <= s.ack) {
            self.moves.pop_front();
        }
        self.traffic.wait += (self.moves.len() as f32 * DT + self.acc - self.traffic.wait) * 0.05;
        let (was, stood) = (self.pred.p, self.pred.lift);
        if self.came {
            self.pred.cells.clone_from(&self.cells);
            self.packed = true;
        }
        s.me.put(&mut self.pred, &self.rules);
        if let Some(b) = &self.built
            && self.view.summary.is_none() && self.view.flight.is_none() {
                // Шаги, которые сервер сделал за нас, в ответе уже есть.
                // За последним придёт такой же: сервер пропустит и его.
                let next = self.moves.iter().chain(self.moves.back());
                let done = skips(s.owed, next.map(|m| &m.1));
                for (_, m) in self.moves.iter().skip(done) {
                    foresee(&mut self.pred, &b.city.w, &self.rules, DT, &m.input(), &mut vec![]);
                }
            }
        let diff: V3 = std::array::from_fn(|i| was[i] - self.pred.p[i]);
        let miss = dist(was, self.pred.p);
        if first || miss > JUMP {
            (self.prev, self.rise) = (self.pred.p, self.pred.lift);
            self.off = [0.0; 3];
        } else {
            self.rise -= stood - self.pred.lift;
            // Картинка остаётся на месте и плавно съезжает к верному месту.
            for i in 0..3 {
                self.prev[i] -= diff[i];
                self.off[i] += diff[i];
            }
        }
        if !first {
            self.traffic.checks += 1;
            self.traffic.fixes += (miss > 0.01) as u32;
            self.traffic.slid += miss;
            self.traffic.worst = self.traffic.worst.max(miss);
        }
    }

    // Показ

    fn show(&mut self, now: Instant, dt: f32, input: &Input) {
        let v = &mut self.view;
        let k = (self.acc / DT).clamp(0.0, 1.0);
        self.off = self.off.map(|o| o / (1.0 + dt * 12.0));
        // Журнал и сообщения живут только в view.
        let (log, journal) = (std::mem::take(&mut v.me.log), std::mem::take(&mut v.me.journal));
        v.me = self.pred.clone();
        (v.me.log, v.me.journal) = (log, journal);
        v.me.p = std::array::from_fn(|i| self.prev[i] + (self.pred.p[i] - self.prev[i]) * k + self.off[i]);
        // На ступеньке высота ног и сдвиг глаз скачут навстречу друг другу: порознь их показывать нельзя, взгляд дёргается.
        v.me.lift = self.rise + (self.pred.lift - self.rise) * k;
        if !v.me.down {
            (v.me.yaw, v.me.pitch) = (input.yaw, input.pitch);
        }
        let Some(shift) = self.shift else { return };
        let t = (now - self.epoch).as_secs_f64() + shift;
        // Снимков нет дольше, чем прячет обычная задержка показа: чужие движения показываем позже, чтобы они не замирали.
        // Связь наладилась — запас понемногу уходит. Своему серверу в этой же программе он не нужен.
        if self.server.is_none() {
            let need = (t - self.tick as f64 * DT as f64) as f32 - delay(0.0) + 0.01;
            self.spare = (self.spare - dt * 0.01).max(need).clamp(0.0, SPARE);
        }
        self.hold += (self.spare - self.hold).clamp(-dt * 0.1, dt * 0.3);
        // Время, которое сейчас на экране у чужих движений.
        let shown = t - self.hold as f64;
        for (m, track) in v.others.iter_mut().zip(&mut self.mates) {
            let Some((a, b, part)) = track.pick(shown, delay(0.0), dt) else { continue };
            a.put(&mut m.player);
            let (from, yaw) = (m.player.p, m.player.yaw);
            m.here = b.put(&mut m.player);
            m.player.p = mix(from, m.player.p, part);
            m.player.yaw = mix_yaw(yaw, m.player.yaw, part);
        }
        // Тело давно не упоминали: оно ушло за предел видимости.
        self.ghosts.retain(|_, g| g.track.at.back().is_some_and(|b| t - b.0 < 5.0));
        v.bodies.clear();
        for g in self.ghosts.values_mut() {
            let d = dist(g.view.p, v.me.p);
            let lag = delay(d);
            let last = g.track.at.back().map(|b| b.1);
            let (Some((a, b, part)), Some(last)) = (g.track.pick(shown, lag, dt), last) else { continue };
            let p = mix(a.p, b.p, part);
            let moved = math::hypot(p[0] - g.view.p[0], p[2] - g.view.p[2]);
            let (mut walk, mut speed) = (g.view.walk, g.view.speed);
            if moved < 2.0 && dt > 0.0 {
                walk += moved * 2.4;
                speed += (moved / dt - speed) * (dt * 10.0).min(1.0);
            }
            if last.breaking {
                walk += dt * 6.0;
            }
            let grow = |on: bool, t: f32| if on { t + dt.max(0.001) } else { 0.0 };
            // Поза и бой — самые новые, движение — с задержкой.
            g.view = BodyView { p, yaw: mix_yaw(a.yaw, b.yaw, part), walk, speed, hit: grow(last.hit, g.view.hit), stun: grow(last.stun, g.view.stun), ..ghost(&last) };
            if d < SIGHT + 10.0 {
                v.bodies.push(g.view);
            }
        }
        let since = (t - self.tick as f64 * DT as f64).clamp(0.0, 0.2) as f32;
        for (out, list, gravity) in [(&mut v.bottles, &self.flights[0], 16.0), (&mut v.shafts, &self.flights[1], 9.8)] {
            out.clear();
            out.extend(list.iter().map(|f| {
                let (p, v) = f.after(since, gravity);
                Flying { p, v, item: f.item }
            }));
        }
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        if self.link.take().is_some() {
            let b = pack(&Packet::Bye { key: self.key, why: Why::Left });
            for _ in 0..3 {
                self.wire.send(self.to, &b);
            }
        }
    }
}

fn ghost(b: &BodyState) -> BodyView {
    BodyView { id: b.id, p: b.p, yaw: b.yaw, speed: 0.0, walk: 0.0, alive: b.mode != 3, chase: b.mode == 2, look: b.mode == 1, hit: 0.0, stun: 0.0, breaking: b.breaking, breed: b.breed, lame: b.lame, asleep: b.asleep, hush: b.hush }
}

fn mix(a: V3, b: V3, k: f32) -> V3 {
    // Так далеко за один снимок не уйти: это другое место, а не движение. Дальнее тело обновляется раз в треть
    // секунды, а когда все спят, время идёт в 15 раз быстрее, и за это время оно проходит 14 блоков.
    if dist(a, b) > 16.0 { b } else { std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k) }
}
/// Поворот по короткой стороне.
fn mix_yaw(a: f32, b: f32, k: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    a + ((b - a + PI).rem_euclid(TAU) - PI) * k
}
