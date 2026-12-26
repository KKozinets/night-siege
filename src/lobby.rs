//! Связь с сервером до начала партии и экраны игры по сети: поиск лобби, адрес руками, сбор игроков (M-01…M-03).
//! Одиночная партия идёт тем же путём, только без экранов.
use crate::{
    Phase,
    input::Controls,
    keeper::{self, Shared, label},
    menu::{Menu, Page, fields, low},
    session::Session,
    ui::*,
};
use bevy::{
    clipboard::Clipboard,
    input_focus::{FocusCause, InputFocus, tab_navigation::TabIndex},
    prelude::*,
    text::{EditableText, EditableTextFilter, FontWeight, TextCursorStyle, TextEdit},
    ui::{InteractionDisabled, UiGlobalTransform},
    ui_widgets::TextInput,
};
use net::far::{Code, Door};
use net::{Client, Finder, Found, Hosting, MAX_PLAYERS, Member, News, Ticket};
use save::{Meta, Shelf};
use sim::{Input, Rules, Setup};
use std::{
    net::SocketAddr,
    path::PathBuf,
};

/// Сколько секунд ждать ответа по введённому адресу, прежде чем сказать, что там пусто.
const PATIENCE: f32 = 4.0;
/// Правый столбец лобби, настройки партии: под мышь и под пальцы.
const RIGHT: [f32; 2] = [860.0, 640.0];

/// Связь, пока партия не на экране, и поиск лобби.
#[derive(Resource)]
pub struct Lobby {
    pub client: Option<Client>,
    solo: bool,
    /// Партия открыта из сохранения: если не выйдет, вернуться к списку.
    loaded: bool,
    finder: Option<Finder>,
    /// Адрес, который ввели, и сколько его ждут.
    asked: Option<(String, f32)>,
    /// Кто ответил по введённому адресу: строка для экрана поиска.
    answer: String,
    /// Имя, под которым игрока видят остальные.
    name: String,
    /// Постоянный номер игрока: по нему он получает своего человека в продолженной партии.
    id: u64,
    /// Настройки, о которых сервер уже знает.
    told: Option<Setup>,
    /// Последнее событие лобби: кто пришёл, кто ушёл, почему сорвался старт.
    news: String,
    /// Пропуск на своё место в партии, из которой выбросило.
    ticket: Option<Ticket>,
    /// Куда сохраняются партии, которые он создаёт.
    shelf: Shelf,
    /// Что сервер на этом компьютере говорит создателю.
    pub report: Shared,
    /// Ссылка скопирована: сколько секунд об этом ещё говорить.
    copied: f32,
    /// Вход через интернет для проверочных снимков.
    pub posed: Option<Door>,
}

fn file(name: &str) -> PathBuf {
    save::home().join(name)
}
/// Имя и пропуск — удобство: без папки игры они просто не запомнятся.
fn keep(name: &str, text: &str) {
    let path = file(name);
    if let Err(e) = std::fs::create_dir_all(save::home()).and_then(|()| std::fs::write(&path, text)) {
        warn!("{}: {e}", path.display());
    }
}

/// Номер игрока придумывается один раз на этом компьютере.
fn identity() -> u64 {
    let old = std::fs::read_to_string(file("player.txt")).ok().and_then(|t| u64::from_str_radix(t.trim(), 16).ok());
    old.unwrap_or_else(|| {
        let id = net::random();
        keep("player.txt", &format!("{id:016x}"));
        id
    })
}

impl Lobby {
    pub fn new() -> Self {
        let name = std::fs::read_to_string(file("name.txt")).ok().or_else(|| std::env::var("USERNAME").ok()).unwrap_or_default();
        let ticket = std::fs::read_to_string(file("ticket.txt")).ok().and_then(|t| t.parse().ok());
        Lobby { client: None, solo: false, loaded: false, finder: None, asked: None, answer: String::new(), name: name.trim().chars().take(24).collect(), id: identity(), told: None, news: String::new(), ticket, shelf: Shelf::default(), report: default(), copied: 0.0, posed: None }
    }
    fn begin(&mut self, c: std::io::Result<Client>, solo: bool) -> Result<(), String> {
        // Прошлая связь закрывается раньше, чем начнётся новая.
        self.client = None;
        self.client = Some(c.map_err(|e| format!("Не получилось открыть сеть: {e}"))?.known_as(self.id));
        (self.solo, self.loaded, self.told, self.finder, self.asked) = (solo, false, None, None, None);
        self.news.clear();
        Ok(())
    }
    /// Партия на одного.
    pub fn solo(&mut self, setup: Setup) -> Result<(), String> {
        setup.check(&Rules::standard())?;
        self.begin(Client::solo(&self.name, self.hosting(setup, false, None)), true)
    }
    /// Продолжить партию из сохранения. Сетевая сначала собирает прежних игроков в лобби.
    pub fn load(&mut self, slot: String, meta: Meta) -> Result<(), String> {
        let lan = !meta.seats.is_empty();
        let hosting = self.hosting(meta.setup, lan, Some((slot, meta)));
        self.begin(if lan { Client::host(&self.name, hosting) } else { Client::solo(&self.name, hosting) }, !lan)?;
        self.loaded = true;
        Ok(())
    }
    pub fn host(&mut self, setup: Setup) -> Result<(), String> {
        self.begin(Client::host(&self.name, self.hosting(setup, true, None)), false)
    }
    fn hosting(&self, setup: Setup, lan: bool, load: Option<(String, Meta)>) -> Hosting {
        keeper::hosting(&self.name, setup, lan, load, self.shelf.clone(), &self.report)
    }
    pub fn join(&mut self, addr: SocketAddr) -> Result<(), String> {
        self.guest();
        self.begin(Client::join(addr, &self.name, Rules::standard()), false)
    }
    /// Войти по коду, который прислал создатель.
    fn call(&mut self, code: &Code) -> Result<(), String> {
        self.guest();
        self.begin(Client::call(code, &self.name, Rules::standard()), false)
    }
    /// Попросить код для друга из другой сети.
    pub fn invite(&self) {
        if let Some(c) = &self.client {
            c.invite();
        }
    }
    /// Под каким именем игрок шлёт отчёты об ошибках и где они лежат: рядом с сохранениями.
    pub fn signed(&self) -> (String, PathBuf) {
        (self.name.clone(), self.shelf.beside(keeper::REPORTS))
    }
    pub fn door(&self) -> Door {
        self.posed.clone().unwrap_or_else(|| self.client.as_ref().map_or(Door::Shut, Client::door))
    }
    /// Записать партию, которую держим, не выходя из неё.
    pub fn save(&self) {
        keeper::lock(&self.report).ask = true;
    }
    /// Скопировать ссылку для друга.
    pub fn copy(&mut self, door: &Door, clip: &mut Clipboard) {
        if let Door::Open(c) | Door::Lost(c) = door {
            let link = c.link();
            // На телефоне буфер обмена есть только у `Game.java`.
            if crate::touch::copy(&link) || clip.set_text(link).is_ok() {
                self.copied = 3.0;
            }
        }
    }
    /// Чужую партию хранит её создатель: слова своего сервера о прошлой партии к ней не относятся.
    fn guest(&self) {
        *keeper::lock(&self.report) = default();
    }
    /// На своё место в партии, которая ещё идёт.
    pub fn rejoin(&mut self) -> Result<(), String> {
        let Some(t) = self.ticket.clone() else { return Ok(()) };
        self.guest();
        self.begin(Client::rejoin(&t, &self.name, Rules::standard()), false)
    }
    /// Уйти самому. Из лобби возвращаться некуда, а в партию, которая без нас идёт дальше, можно попробовать ещё раз.
    pub fn leave(&mut self) {
        if self.client.take().is_some_and(|c| c.phase() == net::Phase::Lobby) {
            self.forget();
        }
    }
    /// Последняя партия — на одного.
    pub fn alone(&self) -> bool {
        self.solo
    }
    pub fn forget(&mut self) {
        if self.ticket.take().is_some() {
            _ = std::fs::remove_file(file("ticket.txt"));
        }
    }
    /// Партия началась: запомнить место на случай, если игра упадёт.
    fn remember(&mut self) {
        self.ticket = self.client.as_ref().and_then(Client::ticket);
        if let Some(t) = &self.ticket {
            keep("ticket.txt", &t.to_string());
        }
    }
    /// Искать и по этому адресу.
    fn ask(&mut self, address: &str) -> Result<(), String> {
        if let Some(f) = &mut self.finder {
            f.ask(address)?;
            self.asked = Some((address.trim().into(), 0.0));
            self.answer.clear();
        }
        Ok(())
    }
    pub fn ready(&mut self) {
        if let Some(c) = &mut self.client {
            let on = c.members().get(c.my_index()).is_some_and(|m| m.ready);
            c.ready(!on);
        }
    }
    pub fn start(&mut self) {
        if let Some(c) = &mut self.client {
            c.start();
        }
    }
}

/// Связь в меню и на экране загрузки: принять, ответить, перейти дальше.
pub fn drive(mut l: ResMut<Lobby>, mut menu: ResMut<Menu>, time: Res<Time<Real>>, phase: Res<State<Phase>>, mut next: ResMut<NextState<Phase>>) {
    let l = &mut *l;
    let Some(c) = &mut l.client else { return };
    let was = c.phase();
    let [yaw, pitch] = c.look();
    c.poll(time.delta_secs(), &Input { yaw, pitch, ..Input::default() });
    if l.solo && c.phase() == net::Phase::Playing && c.view().time > 0.0 {
        // Партия ждёт, пока её не видно: дорисовываются краски и дома.
        c.pause(true);
    }
    for n in c.take_news() {
        match n {
            News::Joined(who) if l.told.is_some() => l.news = format!("{who} теперь в лобби"),
            News::Left(who) => l.news = format!("{who} больше не в лобби"),
            // Готовность сброшена у всех, создатель снова готов сам.
            News::Cancelled(why) => (l.news, l.told) = (why, None),
            _ => {}
        }
    }
    let now = c.phase();
    match now {
        net::Phase::Lost(why) => {
            // Почему не началась одиночная партия, сказано в новостях: лобби у неё нет.
            menu.error = Some(match why {
                net::Why::Start => std::mem::take(&mut l.news),
                net::Why::Silent if c.far().is_some() => "Создатель не отвечает. Проверьте интернет у себя и у него и войдите ещё раз".into(),
                _ => why.to_string(),
            });
            menu.page = if !l.solo { Page::Net } else if l.loaded { Page::Saves } else { Page::New };
            l.client = None;
            if *phase.get() == Phase::Loading {
                next.set(Phase::Menu);
            }
        }
        net::Phase::Lobby if !l.solo => {
            if was == net::Phase::Building || *phase.get() == Phase::Loading {
                next.set(Phase::Menu);
            }
            menu.page = Page::Lobby;
            if c.leads() {
                match l.told {
                    // Настройки, с которыми открыто лобби, или новый город после конца партии.
                    None => {
                        menu.setup = *c.setup();
                        // Создателю нажимать «Готов» незачем: он сам начинает партию.
                        c.ready(true);
                    }
                    Some(t) if t != menu.setup && c.can_choose() => menu.error = c.choose(menu.setup).err(),
                    _ => {}
                }
                l.told = Some(menu.setup);
            } else if !c.members().is_empty() {
                l.told = Some(*c.setup());
            }
        }
        net::Phase::Building | net::Phase::Playing if *phase.get() == Phase::Menu => {
            // На экране загрузки номер того города, который строится, а не того, что был в своём меню.
            menu.setup = *c.setup();
            next.set(Phase::Loading);
        }
        _ => {}
    }
}

/// Кадр партии: отдать нажатое, забрать новое. Отсюда же возвращение в лобби и потеря связи.
pub fn play(mut s: ResMut<Session>, mut c: ResMut<Controls>, time: Res<Time<Real>>, mut next: ResMut<NextState<Phase>>) {
    let dt = time.delta_secs();
    let i = c.take(dt);
    s.step(dt, i);
    // Для разбора жалоб: RUST_LOG=night_siege=debug пишет, где игрок и что ему предлагают.
    let (v, p) = (s.now(), &s.now().people[s.me()]);
    debug!("место {:.2},{:.2},{:.2} взгляд {:.3},{:.3} здоровье {:.0} оружие {:?} действие {:?} подсказка {:?}", p.p[0], p.p[1], p.p[2], p.yaw, p.pitch, v.me.hp, p.weapon, v.me.act.as_ref().map(|a| a.1), v.me.hint);
    if !matches!(s.phase(), net::Phase::Playing | net::Phase::Returning) {
        next.set(Phase::Menu);
    }
}

/// Почему партия кончилась для гостя и как в неё вернуться. `over` — уже показан итог, возвращаться некуда.
fn farewell(why: net::Why, over: bool) -> String {
    match why {
        net::Why::Closed if !over => "Создатель закрыл партию. Когда он её продолжит, войдите в его лобби: вещи и место останутся за вами".into(),
        net::Why::Silent if !over => "Создатель не отвечает две минуты. Когда он снова откроет партию, войдите в его лобби: место осталось за вами".into(),
        _ => why.to_string(),
    }
}

/// Партия ушла с экрана. Если все собираются снова, связь остаётся, иначе закрывается.
fn back(world: &mut World) {
    let Some(s) = world.remove_resource::<Session>() else { return };
    let over = s.now().summary.is_some();
    let Some(mut c) = s.into_client() else { return };
    // Кто ушёл и вернулся за партию, в лобби уже не новость.
    c.take_news();
    let phase = c.phase();
    let mut l = world.resource_mut::<Lobby>();
    match phase {
        net::Phase::Lobby | net::Phase::Building => {
            (l.client, l.told) = (Some(c), None);
            l.forget();
            l.news.clear();
            world.resource_mut::<Menu>().page = Page::Lobby;
        }
        net::Phase::Lost(why) => {
            let solo = l.solo;
            // Место в партии ждёт, только если пропала связь.
            if why != net::Why::Silent {
                l.forget();
            }
            let mut m = world.resource_mut::<Menu>();
            m.error = Some(farewell(why, over));
            m.page = if solo { Page::New } else { Page::Net };
        }
        _ => l.forget(),
    }
}

/// Город построен, и первый снимок пришёл: забрать партию на экран.
pub fn arrived(l: &mut Lobby) -> Option<Session> {
    let ok = |c: &Client| c.settled() && c.city().is_some();
    if !l.client.as_ref().is_some_and(ok) {
        return None;
    }
    l.remember();
    l.client.take().map(Session::net)
}

/// Поле ввода.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum Field {
    Name,
    Address,
}
/// Части экранов, которые собираются заново, когда меняется содержимое.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum Body {
    /// Найденные лобби.
    List,
    /// Последняя сохранённая партия по сети.
    Resume,
    /// Игроки в лобби.
    Mates,
    /// Настройки глазами гостя.
    Terms,
    /// Кнопки лобби и подсказка, чего ждём.
    Doors,
    Title,
}
/// Настройки, которые крутит создатель.
#[derive(Component)]
pub struct Mine;
/// Последняя новость или ошибка.
#[derive(Component)]
pub struct Notice;

fn field(p: &mut ChildSpawnerCommands, f: &Fonts, what: Field, value: &str, width: f32) {
    let (most, allow): (usize, fn(char) -> bool) = match what {
        Field::Name => (24, |c| !c.is_control()),
        // Поле берёт что угодно, а лишнее убирает `neat`: иначе вставка с пробелом на конце пропала бы целиком.
        Field::Address => (400, |_| true),
    };
    p.spawn((
        what,
        TextInput,
        // Без номера в обходе поле не получает клавиатуру и по щелчку.
        TabIndex(0),
        EditableText { max_characters: Some(most), ..EditableText::new(value) },
        EditableTextFilter::new(allow),
        TextLayout::no_wrap(),
        TextFont { font: f.head.clone().into(), font_size: FontSize::Px(32.0), weight: FontWeight(400), ..default() },
        TextColor(BONE),
        TextCursorStyle { color: RUST, selection_color: RUST.with_alpha(0.45), unfocused_selection_color: Color::NONE, ..default() },
        // Под палец поле высотой с кнопку.
        Node { width: px(width), padding: UiRect::axes(px(12), px(f.pick(4.0, 18.0))), border: UiRect::all(px(2)), ..default() },
        BorderColor::all(DIM),
    ));
}
/// Подпись слева и то, что к ней относится.
fn line(p: &mut ChildSpawnerCommands, f: &Fonts, name: &str, fill: impl FnOnce(&mut ChildSpawnerCommands)) {
    p.spawn(Node { align_items: AlignItems::FlexStart, ..row(0.0) }).with_children(|p| {
        p.spawn(Node { width: px(260), flex_shrink: 0.0, padding: UiRect::top(px(8)), ..default() }).with_child(text(f, name, TEXT, DIM));
        fill(p);
    });
}
const HELP: &str = "Код присылает создатель, по нему входят через интернет. Если вы в одной сети, а в списке пусто, введите адрес из его лобби";

/// Страница поиска.
pub fn search(p: &mut ChildSpawnerCommands, f: &Fonts, l: &Lobby) {
    p.spawn(title(f, "ИГРА ПО СЕТИ"));
    if f.touch {
        return search_by_hand(p, f, l);
    }
    p.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(40), ..at(LEFT, BODY) }).with_children(|p| {
        line(p, f, "Ваше имя", |p| field(p, f, Field::Name, &l.name, 420.0));
        line(p, f, "Лобби рядом", |p| {
            p.spawn((Body::List, Node { min_height: px(220), ..column(18.0) }));
        });
        line(p, f, "Код друга", |p| {
            p.spawn(column(12.0)).with_children(|p| {
                p.spawn(row(32.0)).with_children(|p| {
                    field(p, f, Field::Address, "", 660.0);
                    p.spawn(item(f, "Войти", 32.0, Press::Ask));
                });
                p.spawn((text(f, HELP, TEXT, DIM), Node { max_width: px(900), ..default() }));
            });
        });
    });
    p.spawn(low(f)).with_children(|p| {
        p.spawn((Notice, text(f, "", TEXT, ALARM)));
        ways(p, f, l);
        escape(p, f, "Назад");
    });
}
/// Куда зайти без адреса.
fn ways(p: &mut ChildSpawnerCommands, f: &Fonts, l: &Lobby) {
    p.spawn((Body::Resume, row(28.0)));
    if l.ticket.is_some() {
        p.spawn(item(f, "Вернуться в прошлую партию", ITEM, Press::Rejoin));
    }
    primary(p, f, "Создать лобби", Press::Host);
}
/// То же под пальцы. Поля в верхней половине: нижнюю закрывает клавиатура телефона.
fn search_by_hand(p: &mut ChildSpawnerCommands, f: &Fonts, l: &Lobby) {
    p.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(6), width: px(604), ..at(f.left(), f.body() - 8.0) }).with_children(|p| {
        p.spawn(text(f, "Ваше имя", TEXT, DIM));
        field(p, f, Field::Name, &l.name, 568.0);
        p.spawn((text(f, "Код друга", TEXT, DIM), Node { margin: UiRect::top(px(6)), ..default() }));
        field(p, f, Field::Address, "", 568.0);
        p.spawn(row(48.0)).with_children(|p| {
            p.spawn(item(f, "Вставить", 36.0, Press::Paste));
            p.spawn(item(f, "Войти", 36.0, Press::Ask));
        });
        // Ответ сервера важнее пояснения, поэтому стоит выше.
        p.spawn((Notice, text(f, "", TEXT, ALARM), Node { margin: UiRect::top(px(6)), ..default() }));
        p.spawn(text(f, HELP, TEXT, DIM));
    });
    p.spawn(Node { flex_direction: FlexDirection::Column, ..at(720.0, f.body() - 8.0) }).with_children(|p| {
        p.spawn(text(f, "Лобби рядом", TEXT, DIM));
        p.spawn((Body::List, Scroll, Node { width: px(672), height: px(270), overflow: Overflow::scroll_y(), ..column(4.0) }));
    });
    p.spawn(Node { left: px(720), ..low(f) }).with_children(|p| ways(p, f, l));
}

/// Страница, где собираются игроки.
pub fn gathering(p: &mut ChildSpawnerCommands, f: &Fonts, menu: &Menu) {
    let right = f.pick(RIGHT[0], RIGHT[1]);
    p.spawn((Body::Title, at(f.left(), f.pick(TOP - 4.0, 24.0))));
    p.spawn((Body::Mates, Node { flex_direction: FlexDirection::Column, row_gap: px(f.pick(22.0, 6.0)), width: px(f.pick(640.0, 560.0)), ..at(f.left(), f.body()) }));
    page(p, f, Node { flex_direction: FlexDirection::Column, row_gap: px(f.pick(34.0, 8.0)), ..at(right, f.body()) }, Mine, |p| fields(p, f, menu));
    p.spawn((Body::Terms, Node { flex_direction: FlexDirection::Column, row_gap: px(f.pick(22.0, 8.0)), width: px(f.pick(940.0, 750.0)), ..at(right, f.body()) }));
    p.spawn(Node { max_width: f.pick(auto(), px(560)), ..low(f) }).with_children(|p| {
        p.spawn((Notice, text(f, "", TEXT, BONE)));
        p.spawn((Body::Doors, column(26.0)));
        escape(p, f, "Выйти из лобби");
    });
}

/// Что показано сейчас. Пока не поменялось, экран не трогаем: иначе нажатие на пункт терялось бы.
#[derive(Default, PartialEq, Clone)]
struct Shown {
    list: Vec<(String, u8, u8, bool, bool, bool, SocketAddr)>,
    mates: Vec<Member>,
    /// Настройки можно крутить.
    choose: bool,
    host: usize,
    me: usize,
    terms: Option<Setup>,
    start: bool,
    /// Последняя сохранённая партия по сети.
    kept: Option<Meta>,
    /// Вход через интернет и только что скопированная ссылка.
    door: Door,
    copied: bool,
    page: Page,
    /// Экран меню собран заново.
    root: Option<Entity>,
}

fn write(
    mut commands: Commands,
    f: Res<Fonts>,
    mut l: ResMut<Lobby>,
    mut menu: ResMut<Menu>,
    time: Res<Time<Real>>,
    (mouse, touches): (Res<ButtonInput<MouseButton>>, Res<Touches>),
    mut shown: Local<Option<Shown>>,
    bodies: Query<(Entity, &Body)>,
    mut mine: Query<&mut Node, (With<Mine>, Without<Body>)>,
    mut terms: Query<(&Body, &mut Node)>,
    mut notices: Query<(&mut Text, &mut TextColor), With<Notice>>,
) {
    let l = &mut *l;
    // Искать лобби незачем, пока экран поиска закрыт.
    if menu.page != Page::Net {
        l.finder = None;
        l.answer.clear();
    } else if l.finder.is_none() && l.client.is_none() {
        match Finder::new() {
            Ok(f) => l.finder = Some(f.known_as(l.id)),
            Err(e) => menu.error = Some(format!("Поиск лобби не работает: {e}")),
        }
    }
    let found: Vec<Found> = l.finder.as_mut().map(|f| f.poll().to_vec()).unwrap_or_default();
    if let Some((a, t)) = &mut l.asked {
        *t += time.delta_secs();
        if let Some(f) = l.finder.as_ref().and_then(|f| f.answer(a)) {
            l.answer = format!("Лобби «{}» ответило, оно в списке выше", f.name);
            l.asked = None;
        } else if *t > PATIENCE {
            menu.error = Some(format!("По адресу {a} никто не отвечает. Проверьте адрес и что создатель разрешил игру в брандмауэре Windows"));
            l.asked = None;
        }
    }
    let c = l.client.as_ref();
    let host = c.is_some_and(Client::leads);
    let choose = c.is_some_and(Client::can_choose);
    let notice = match &menu.error {
        Some(e) => (e.clone(), ALARM),
        None if menu.page == Page::Lobby => (l.news.clone(), BONE),
        None => (match (c.map(Client::phase), &l.asked) {
            (Some(net::Phase::Joining), _) if c.is_some_and(|c| c.far().is_some()) => "Связываемся с создателем через интернет".into(),
            (Some(net::Phase::Joining), _) => "Заходим в лобби".into(),
            (_, Some((a, _))) => format!("Спрашиваем {a}"),
            _ => l.answer.clone(),
        }, BONE),
    };
    for (mut t, mut color) in &mut notices {
        t.set_if_neq(Text(notice.0.clone()));
        color.set_if_neq(TextColor(notice.1));
    }
    for mut n in &mut mine {
        show(&mut n, choose);
    }
    let kept = menu.latest(true).map(|s| s.1);
    l.copied = (l.copied - time.delta_secs()).max(0.0);
    for (b, mut n) in &mut terms {
        match b {
            Body::Terms => show(&mut n, !choose),
            Body::Resume => show(&mut n, kept.is_some()),
            _ => {}
        }
    }
    let now = Shown {
        list: found.iter().map(|f| (f.name.clone(), f.players, f.max, f.open, f.same_version, f.yours(), f.addr)).collect(),
        mates: c.map(|c| c.members().to_vec()).unwrap_or_default(),
        choose,
        host: c.map_or(0, Client::host_index),
        me: c.map_or(0, Client::my_index),
        terms: c.map(|c| *c.setup()),
        start: c.is_some_and(Client::can_start),
        kept,
        door: l.door(),
        copied: l.copied > 0.0,
        page: menu.page,
        root: bodies.iter().find(|b| *b.1 == Body::List).map(|b| b.0),
    };
    // Пока кнопка нажата, пункты стоят на месте: соседнее лобби, пропавшее в этот миг, отменило бы вход в своё.
    let held = mouse.pressed(MouseButton::Left) || touches.iter().next().is_some();
    if held || shown.as_ref() == Some(&now) {
        return;
    }
    for (e, b) in &bodies {
        commands.entity(e).despawn_children().with_children(|p| match b {
            Body::List => list(p, &f, &found),
            Body::Resume => {
                if let Some(m) = &now.kept {
                    p.spawn(item(&f, "Продолжить партию", ITEM, Press::Load(true)));
                    p.spawn(text(&f, label(m), TEXT, DIM));
                }
            }
            Body::Title => {
                let name = now.mates.get(now.host).map_or(String::new(), |m| m.name.to_uppercase());
                p.spawn(stencil(&f, if name.is_empty() { "ЛОББИ".into() } else { format!("ЛОББИ: {name}") }, f.pick(58.0, 48.0), 600, BONE));
            }
            Body::Mates => mates(p, &f, &now, host),
            Body::Terms => {
                if let Some(c) = c {
                    conditions(p, &f, c);
                }
            }
            Body::Doors => doors(p, &f, &now, host),
        });
    }
    *shown = Some(now);
}

fn list(p: &mut ChildSpawnerCommands, f: &Fonts, found: &[Found]) {
    if found.is_empty() {
        p.spawn(Node { padding: UiRect::top(px(f.pick(8.0, 18.0))), ..default() }).with_child(text(f, "Пока ни одного. Ищем в вашей сети", TEXT, BONE));
        return;
    }
    // Больше на экран не влезет, да и компьютеров в одной сети столько не бывает.
    for l in found.iter().take(6) {
        let note = if !l.same_version {
            "другая версия игры, войти нельзя. Поставьте у всех одну и ту же".into()
        } else if l.yours() {
            if l.open { "ваше место ждёт вас".into() } else { "партия идёт, ваше место свободно".into() }
        } else if !l.open {
            "партия уже идёт".into()
        } else if l.players >= l.max {
            "мест нет".into()
        } else {
            format!("{} из {}", l.players, l.max)
        };
        p.spawn(Node { flex_shrink: 0.0, ..row(28.0) }).with_children(|p| {
            let mut e = p.spawn(item(f, l.name.clone(), 32.0, Press::Join(l.addr)));
            if !f.touch {
                // В короткое имя трудно попасть мышью, а пояснения так стоят столбцом.
                e.insert(Node { min_width: px(200), ..default() });
            }
            if !l.can_join() {
                e.insert(InteractionDisabled);
            }
            p.spawn(text(f, note, TEXT, DIM));
        });
    }
}

fn mates(p: &mut ChildSpawnerCommands, f: &Fonts, s: &Shown, host: bool) {
    for k in 0..MAX_PLAYERS {
        p.spawn(row(28.0)).with_children(|p| match s.mates.get(k) {
            Some(m) if !m.here => {
                p.spawn(stencil(f, m.name.clone(), 32.0, 400, DIM));
                p.spawn(text(f, "ещё не в лобби", TEXT, DIM));
            }
            Some(Member { name, ready, .. }) => {
                p.spawn(stencil(f, name.clone(), 32.0, 400, BONE));
                let note = if k == s.host { "создатель" } else if *ready { "готов" } else { "ещё не готов" };
                p.spawn(text(f, if k == s.me { format!("это вы, {note}") } else { note.into() }, TEXT, if *ready { BONE } else { DIM }));
            }
            None => {
                p.spawn(stencil(f, "Свободно", 32.0, 400, DIM.with_alpha(0.5)));
            }
        });
    }
    if host {
        outside(p, f, s);
        // На телефоне место одно на двоих: код нужнее.
        if f.touch && s.door != Door::Shut {
            return;
        }
        let all = net::addresses();
        p.spawn(Node { margin: UiRect::top(px(f.pick(22.0, 6.0))), ..column(f.pick(8.0, 2.0)) }).with_children(|p| {
            p.spawn(text(f, "Друзья в вашей сети увидят лобби сами. Если нет, пусть введут адрес:", TEXT, DIM));
            if all.is_empty() {
                p.spawn(text(f, f.pick("Этот компьютер не подключён к сети", "Телефон не подключён к сети"), TEXT, ALARM));
            }
            // Лишние адреса дают виртуальные карты; домашний стоит первым.
            for a in all.iter().take(f.pick(2, 1)) {
                p.spawn(stencil(f, a.to_string(), 32.0, 400, BONE));
            }
        });
    }
}

/// Код для друга из другой сети.
fn outside(p: &mut ChildSpawnerCommands, f: &Fonts, s: &Shown) {
    p.spawn(Node { margin: UiRect::top(px(f.pick(26.0, 8.0))), ..column(f.pick(8.0, 2.0)) }).with_children(|p| match &s.door {
        Door::Shut => {
            p.spawn(item(f, "Позвать через интернет", 32.0, Press::Invite));
        }
        Door::Opening => {
            p.spawn(text(f, "Просим код у Cloudflare", TEXT, BONE));
        }
        Door::Open(c) | Door::Lost(c) => {
            p.spawn(text(f, "Код для друга через интернет:", TEXT, DIM));
            p.spawn(head(f, c.to_string(), 30.0, 400, BONE));
            if matches!(s.door, Door::Lost(_)) {
                p.spawn(text(f, "Связь с Cloudflare пропала, восстанавливаем", TEXT, ALARM));
            } else {
                p.spawn(item(f, if s.copied { "Ссылка скопирована" } else { "Скопировать ссылку" }, 32.0, Press::Copy));
            }
        }
        Door::Broken(why) => {
            p.spawn(text(f, why.clone(), TEXT, ALARM));
            p.spawn(item(f, "Попросить код ещё раз", 32.0, Press::Invite));
        }
    });
}

/// Настройки, на которые соглашается гость.
fn conditions(p: &mut ChildSpawnerCommands, f: &Fonts, c: &Client) {
    let s = c.setup();
    let level = c.rules().modes.level(s.difficulty).name.clone();
    for (name, v) in [
        ("Режим", c.rules().modes.aim(s.aim).to_string()),
        ("Сложность", level),
        ("Сутки длятся", format!("{:.0} мин", s.day)),
        ("Зомби в городе", format!("{:.0}%", s.density * 100.0)),
        ("Город", crate::menu::city(s)),
    ] {
        line(p, f, name, |p| {
            p.spawn(stencil(f, v, 32.0, 400, BONE));
        });
    }
    p.spawn(text(f, c.goal(), TEXT, DIM));
}

fn doors(p: &mut ChildSpawnerCommands, f: &Fonts, s: &Shown, host: bool) {
    if host {
        let names = |f: fn(&&Member) -> bool| s.mates.iter().filter(f).map(|m| m.name.as_str()).collect::<Vec<_>>();
        let (wait, gone) = (names(|m| m.here && !m.ready), names(|m| !m.here));
        if !wait.is_empty() {
            p.spawn(text(f, format!("Ещё не готовы: {}", wait.join(", ")), TEXT, DIM));
        }
        if !gone.is_empty() {
            p.spawn(text(f, format!("Можно начать без них: {}. Вещи и место сохранятся, войти можно и посреди партии", gone.join(", ")), TEXT, DIM));
        }
        let mut e = primary(p, f, "Начать", Press::Go);
        if !s.start {
            e.insert(InteractionDisabled);
        }
    } else if let Some(Member { ready, .. }) = s.mates.get(s.me) {
        p.spawn(text(f, if *ready { "Партию начнёт создатель" } else { "Партия начнётся, когда все будут готовы" }, TEXT, DIM));
        primary(p, f, if *ready { "Отменить готовность" } else { "Готов" }, Press::Ready);
    }
}

/// Адрес из того, что набрали или вставили: пробелы, порт и слова вокруг отброшены.
/// На русской раскладке клавиша точки даёт «ю», а точка цифрового блока — запятую.
fn address(s: &str) -> String {
    let dots = s.chars().map(|c| if matches!(c, ',' | 'ю' | 'Ю') { '.' } else { c });
    dots.skip_while(|c| !c.is_ascii_digit()).take_while(|c| c.is_ascii_digit() || *c == '.').take(15).collect()
}

/// Что ввели в поле «Код друга».
#[derive(Debug, PartialEq)]
enum Entry {
    Address(String),
    Code(Code),
}
fn entry(s: &str) -> Result<Entry, String> {
    if s.trim().is_empty() {
        return Err("Введите код, который прислал создатель".into());
    }
    let near = address(s);
    // Номер с точками бывает и в сообщении вокруг ссылки, поэтому слова решают раньше.
    if s.contains(net::far::DOMAIN) || near.parse::<std::net::Ipv4Addr>().is_err() {
        return latin(s).parse().map(Entry::Code);
    }
    Ok(Entry::Address(near))
}
/// Код, набранный на русской раскладке теми же клавишами.
fn latin(s: &str) -> String {
    const RU: &str = "йцукенгшщзфывапролдячсмить";
    const EN: &str = "qwertyuiopasdfghjklzxcvbnm";
    if s.chars().any(|c| c.is_ascii_alphabetic()) {
        return s.into();
    }
    s.to_lowercase().chars().map(|c| RU.chars().position(|r| r == c).and_then(|k| EN.chars().nth(k)).unwrap_or(c)).collect()
}
/// Каким показать введённое: от вставленного сообщения остаётся код, от адреса — числа. То, что ещё набирают, не трогаем.
fn neat(s: &str) -> String {
    if s.contains(net::far::DOMAIN) {
        return s.parse::<Code>().map_or_else(|_| s.into(), |c| c.to_string());
    }
    let near = |c: char| c.is_ascii_digit() || c.is_whitespace() || matches!(c, '.' | ',' | ':' | 'ю' | 'Ю');
    if s.chars().all(near) { address(s) } else { s.trim_start().into() }
}

/// Клавиатура идёт в поле, пока открыт поиск: сразу в адрес, Tab переводит в соседнее поле.
fn aim(menu: Res<Menu>, fonts: Res<Fonts>, keys: Res<ButtonInput<KeyCode>>, mut focus: ResMut<InputFocus>, all: Query<(Entity, &Field)>, mut was: Local<Option<Entity>>) {
    let find = |f: Field| all.iter().find(|x| *x.1 == f).map(|x| x.0);
    let here = focus.get().and_then(|e| all.get(e).ok()).map(|x| *x.1);
    if menu.page != Page::Net {
        *was = None;
        // Спрятанное поле не должно забирать буквы.
        if here.is_some() {
            focus.clear();
        }
        return;
    }
    let first = find(Field::Address);
    let to = if first.is_some() && *was != first {
        *was = first;
        // На телефоне фокус открывает клавиатуру на пол-экрана: её зовут, коснувшись поля.
        first.filter(|_| !fonts.touch)
    } else if keys.just_pressed(KeyCode::Tab) {
        find(if here == Some(Field::Address) { Field::Name } else { Field::Address })
    } else {
        None
    };
    if let Some(e) = to {
        focus.set(e, FocusCause::Navigated);
    }
}

/// Клавиатура телефона. Она открывается, когда поле получает фокус, поэтому касание сначала его снимает: клавиатуру,
/// которую убрали кнопкой «Назад», новое касание поля откроет снова, а касание мимо поля её закроет.
pub fn call(touches: Res<Touches>, window: Single<&Window>, mut focus: ResMut<InputFocus>, all: Query<(Entity, &TextInput, &ComputedNode, &UiGlobalTransform, &InheritedVisibility)>, mut wait: Local<Option<(Option<Entity>, u8)>>) {
    if let Some(t) = touches.iter_just_pressed().next() {
        let at = t.start_position() * window.scale_factor();
        let hit = all.iter().find(|f| f.4.get() && !f.2.is_empty() && f.2.contains_point(*f.3, at)).map(|f| f.0);
        *wait = Some((hit, 3));
    }
    let Some((hit, left)) = &mut *wait else { return };
    *left -= 1;
    if *left > 0 {
        if focus.get().is_some_and(|e| all.contains(e)) {
            focus.clear();
        }
        return;
    }
    if let Some(e) = hit.filter(|e| all.contains(*e)) {
        focus.set(e, FocusCause::Navigated);
    }
    *wait = None;
}
/// Буквы, которых нет на английской раскладке: их `Game.java` передаёт файлами.
pub fn letters(focus: Res<InputFocus>, mut all: Query<&mut EditableText, With<TextInput>>) {
    let Some(mut t) = focus.get().and_then(|e| all.get_mut(e).ok()) else { return };
    for s in crate::touch::typed() {
        t.queue_edit(TextEdit::Insert(s.as_str().into()));
    }
}

/// Имя из поля сразу становится именем игрока, рамка поля показывает, куда пойдут буквы.
fn typing(mut l: ResMut<Lobby>, focus: Res<InputFocus>, mut all: Query<(Entity, &Field, &mut EditableText, &mut BorderColor)>) {
    for (e, what, mut t, mut border) in &mut all {
        border.set_if_neq(BorderColor::all(if focus.get() == Some(e) { RUST } else { DIM }));
        if *what == Field::Address {
            let (v, clean) = (t.value().to_string(), neat(&t.value().to_string()));
            if v != clean {
                t.queue_edit(TextEdit::SelectAll);
                t.queue_edit(if clean.is_empty() { TextEdit::Backspace } else { TextEdit::Insert(clean.as_str().into()) });
            }
        }
        if *what == Field::Name {
            let v = t.value().to_string();
            if v != l.name {
                l.name = v;
            }
        }
    }
}

/// Имя записывается, когда страница поиска закрывается или игрок куда-то заходит.
pub fn save_name(l: &Lobby) {
    keep("name.txt", l.name.trim());
}

/// Enter в поле кода и пункт «Войти».
#[derive(Event)]
pub struct Seek;
fn seek(_: On<Seek>, fonts: Res<Fonts>, mut l: ResMut<Lobby>, mut menu: ResMut<Menu>, mut focus: ResMut<InputFocus>, all: Query<(Entity, &Field, &EditableText)>) {
    if let Some((e, _, t)) = all.iter().find(|f| *f.1 == Field::Address) {
        let r = entry(&t.value().to_string());
        // Пока один вход идёт, второй его не обрывает.
        menu.error = match r {
            _ if l.client.is_some() => None,
            Ok(Entry::Address(a)) => l.ask(&a).err(),
            Ok(Entry::Code(c)) => {
                save_name(&l);
                l.call(&c).err()
            }
            Err(e) => Some(e),
        };
        // Щелчок по «Войти» забирает клавиатуру, а ошибку в адресе исправляют сразу. На телефоне фокус закрыл бы ответ клавиатурой.
        if !fonts.touch {
            focus.set(e, FocusCause::Navigated);
        }
    }
}
/// Заменить поле кода тем, что скопировали в другой программе. На телефоне буфер приходит письмом от `Game.java`.
#[derive(Event)]
pub struct Paste;
fn paste(_: On<Paste>, mut all: Query<(&Field, &mut EditableText)>, mut clip: Option<ResMut<Clipboard>>) {
    if crate::touch::ask_clip() {
        return;
    }
    let Some(Ok(s)) = clip.as_mut().and_then(|c| c.fetch_text().poll_result()) else { return };
    fill(&s, &mut all);
}
fn fill(s: &str, all: &mut Query<(&Field, &mut EditableText)>) {
    for (_, mut t) in all.iter_mut().filter(|f| *f.0 == Field::Address) {
        t.queue_edit(TextEdit::SelectAll);
        t.queue_edit(TextEdit::Insert(neat(s).as_str().into()));
    }
}
fn clip(mut all: Query<(&Field, &mut EditableText)>) {
    if let Some(s) = crate::touch::take_clip() {
        fill(&s, &mut all);
    }
}
fn enter(mut commands: Commands, keys: Res<ButtonInput<KeyCode>>, focus: Res<InputFocus>, all: Query<&Field>) {
    if keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter]) && focus.get().and_then(|e| all.get(e).ok()) == Some(&Field::Address) {
        commands.trigger(Seek);
    }
}

pub fn plugin(app: &mut App) {
    app.insert_resource(Lobby::new())
        .add_systems(OnEnter(Phase::Menu), back.before(crate::menu::open))
        .add_systems(Update, (aim, (call, letters, clip).chain().run_if(|f: Res<Fonts>| f.touch), typing, enter, write).chain().run_if(in_state(Phase::Menu)))
        .add_observer(seek)
        .add_observer(paste);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::Action;
    use bevy::state::app::StatesPlugin;
    use std::time::{Duration, Instant};

    #[test]
    fn code_field_takes_codes_and_addresses() {
        let code: Code = "bold-river-table-nine-k7m4qx".parse().unwrap();
        for s in ["bold river table nine k7m4qx", "Заходи https://bold-river-table-nine.trycloudflare.com/k7m4qx", "ищдв-кшмук-ефиду-тшту-л7ь4йч"] {
            assert_eq!(entry(s), Ok(Entry::Code(code.clone())), "{s:?}");
        }
        for s in ["192.168.1.5", " 192,168,1,5 ", "адрес: 192.168.1.5"] {
            assert_eq!(entry(s), Ok(Entry::Address("192.168.1.5".into())), "{s:?}");
        }
        for s in ["", "привет", "192.168"] {
            assert!(entry(s).is_err(), "{s:?}");
        }
        // Набираемое не меняется под пальцами, вставленное сводится к коду.
        for (s, want) in [("bold-ri", "bold-ri"), ("192ю16", "192.16"), ("192.168.1.5:47800", "192.168.1.5"), ("жду: https://bold-river-table-nine.trycloudflare.com/k7m4qx", "bold-river-table-nine-k7m4qx")] {
            assert_eq!(neat(s), want);
            assert_eq!(neat(want), want);
        }
    }

    #[test]
    fn address_is_cleaned() {
        for (typed, want) in [("192.168.1.5", "192.168.1.5"), (" 192.168.1.5\r\n", "192.168.1.5"), ("192ю168,1ю5", "192.168.1.5"), ("адрес: 10.0.0.7:7777", "10.0.0.7"), ("привет", ""), ("192.168.100.100.200", "192.168.100.100")] {
            assert_eq!(address(typed), want, "{typed:?}");
        }
    }

    /// Щелчок по полю отдаёт ему клавиатуру, и набранное доходит до адреса.
    #[test]
    fn field_takes_the_keyboard() {
        use bevy::input_focus::{AcquireFocus, InputFocusPlugin, tab_navigation::acquire_focus_tab_index};
        let mut app = App::new();
        app.add_plugins(InputFocusPlugin).add_observer(acquire_focus_tab_index);
        let window = app.world_mut().spawn((Window::default(), bevy::window::PrimaryWindow)).id();
        let fonts = Fonts { head: default(), text: default(), hand: default(), touch: false };
        let mut q = app.world_mut().query::<(Entity, &Field)>();
        app.world_mut().commands().spawn(Node::default()).with_children(|p| field(p, &fonts, Field::Address, "", 280.0));
        app.world_mut().flush();
        let e = q.single(app.world()).unwrap().0;
        app.world_mut().trigger(AcquireFocus { focused_entity: e, window });
        assert_eq!(app.world().resource::<InputFocus>().get(), Some(e));
    }

    /// После «Найти» клавиатура снова в поле: ошибку в адресе исправляют без лишнего щелчка.
    #[test]
    fn seek_returns_the_keyboard() {
        let mut app = computer("Аня", 1, &Shelf::at(std::env::temp_dir().join("night-siege-seek")));
        let fonts = Fonts { head: default(), text: default(), hand: default(), touch: false };
        app.world_mut().commands().spawn(Node::default()).with_children(|p| field(p, &fonts, Field::Address, "", 280.0));
        app.insert_resource(fonts).init_resource::<InputFocus>().add_observer(seek);
        app.world_mut().flush();
        app.world_mut().trigger(Seek);
        let mut q = app.world_mut().query::<(Entity, &Field)>();
        let e = q.single(app.world()).unwrap().0;
        assert_eq!(app.world().resource::<InputFocus>().get(), Some(e));
    }

    /// Пока кнопка мыши нажата, пункты не пересобираются: иначе нажатие терялось бы.
    #[test]
    fn list_waits_for_the_mouse() {
        let mut app = computer("Аня", 1, &Shelf::at(std::env::temp_dir().join("night-siege-hold")));
        app.insert_resource(Fonts { head: default(), text: default(), hand: default(), touch: false }).init_resource::<ButtonInput<MouseButton>>().init_resource::<Touches>().add_systems(Update, write);
        let list = app.world_mut().spawn((Body::List, Node::default())).id();
        let rows = |app: &App| app.world().get::<Children>(list).map_or(0, |c| c.len());
        app.world_mut().resource_mut::<ButtonInput<MouseButton>>().press(MouseButton::Left);
        app.update();
        assert_eq!(rows(&app), 0);
        app.world_mut().resource_mut::<ButtonInput<MouseButton>>().release(MouseButton::Left);
        app.update();
        assert_eq!(rows(&app), 1);
    }

    #[test]
    fn farewell_tells_how_to_return() {
        for why in [net::Why::Closed, net::Why::Silent] {
            assert!(farewell(why, false).contains("войдите в его лобби"));
            assert_eq!(farewell(why, true), why.to_string());
        }
        assert_eq!(farewell(net::Why::World, false), net::Why::World.to_string());
    }

    /// G доходит до сервера: топор из рук ложится на землю, и в сумке его больше нет.
    #[test]
    fn drop_key_puts_the_axe_down() {
        let rules = Rules::standard();
        let setup = Setup::new(1, &rules);
        let mut g = sim::Game::start(setup, rules).unwrap();
        g.players[0].strip();
        g.players[0].put(sim::Item::Axe, 1, None);
        g.players[0].put(sim::Item::Can, 3, None);
        let once = std::sync::Mutex::new(Some(g));
        let hosting = net::Hosting { setup, resume: Some(net::Resume { seats: vec![], open: std::sync::Arc::new(move |_| once.lock().unwrap().take().ok_or("партию уже забрали".into())) }), ..default() };
        let mut c = Client::solo("Один", hosting).unwrap();
        let t = Instant::now();
        while !(c.phase() == net::Phase::Playing && c.view().time > 0.0 && c.view().me.weapon.is_some()) {
            assert!(t.elapsed() < Duration::from_secs(90), "{:?}", c.phase());
            c.poll(0.016, &Input::default());
            std::thread::sleep(Duration::from_millis(5));
        }
        let mut s = Session::net(c);
        s.step(0.016, Input::default());
        assert_eq!(s.now().me.weapon, Some(sim::Item::Axe));
        let (mut keys, mut ctl) = (ButtonInput::default(), Controls::default());
        keys.press(Action::Drop);
        ctl.feed(&keys, Vec2::ZERO, &s.now().me);
        for _ in 0..30 {
            s.step(0.016, ctl.take(0.016));
            std::thread::sleep(Duration::from_millis(16));
        }
        assert_eq!((s.now().me.weapon, s.now().me.bag[sim::Item::Axe as usize]), (None, 0));
        assert!(s.now().drops.iter().any(|d| d.0 == sim::Item::Axe));
        // Мусор: консервов не остаётся ни в сумке, ни на земле.
        let (can, lying) = (sim::Item::Can as usize, s.now().drops.len());
        assert_eq!(s.now().me.bag[can], 3);
        let from = s.find(sim::Item::Can).unwrap();
        ctl.order(crate::input::Order::Scrap(from, sim::Item::Can, 3));
        for _ in 0..30 {
            s.step(0.016, ctl.take(0.016));
            std::thread::sleep(Duration::from_millis(16));
        }
        assert_eq!((s.now().me.bag[can], s.now().drops.len()), (0, lying));
    }

    /// Клавиши доходят до сервера: человек уходит с места, а после паузы снова идёт.
    #[test]
    fn keys_move_the_player() {
        let setup = Setup::new(1, &Rules::standard());
        let hosting = keeper::hosting("Один", setup, false, None, Shelf::at(std::env::temp_dir().join("night-siege-keys")), &Shared::default());
        let mut c = Client::solo("Один", hosting).unwrap();
        let t = Instant::now();
        while !(c.phase() == net::Phase::Playing && c.view().time > 0.0) {
            assert!(t.elapsed() < Duration::from_secs(90), "{:?}", c.phase());
            c.poll(0.016, &Input::default());
            std::thread::sleep(Duration::from_millis(5));
        }
        let mut s = Session::net(c);
        let mut keys = ButtonInput::default();
        for _ in 0..2 {
            s.pause(true);
            s.step(0.016, Input::default());
            s.pause(false);
            let from = s.now().people[s.me()].p;
            let mut far = 0f32;
            for k in [Action::Ahead, Action::Left, Action::Back, Action::Right] {
                keys.reset_all();
                keys.press(k);
                let mut ctl = Controls::default();
                for _ in 0..50 {
                    ctl.feed(&keys, Vec2::ZERO, &s.now().me);
                    s.step(0.016, ctl.take(0.016));
                    let p = s.now().people[s.me()].p;
                    far = far.max((p[0] - from[0]).hypot(p[2] - from[2]));
                    std::thread::sleep(Duration::from_millis(16));
                }
            }
            assert!(far > 0.8, "сдвинулся на {far}");
        }
    }

    /// Меню одного компьютера без окна: связь, лобби и загрузка, как в игре.
    fn computer(name: &str, id: u64, shelf: &Shelf) -> App {
        let l = Lobby { client: None, solo: false, loaded: false, finder: None, asked: None, answer: String::new(), name: name.into(), id, told: None, news: String::new(), ticket: None, shelf: shelf.clone(), report: default(), copied: 0.0, posed: None };
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin)).insert_state(Phase::Menu).insert_resource(l).insert_resource(Menu::new(5)).add_systems(Update, drive);
        app
    }
    fn client(app: &App) -> &Client {
        app.world().resource::<Lobby>().client.as_ref().expect("связь есть")
    }
    fn until(all: &mut [App], what: &str, done: impl Fn(&[App]) -> bool) {
        let t = Instant::now();
        while !done(all) {
            assert!(t.elapsed() < Duration::from_secs(90), "не дождались: {what}");
            all.iter_mut().for_each(App::update);
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    fn lobby(app: &mut App) -> Mut<'_, Lobby> {
        app.world_mut().resource_mut::<Lobby>()
    }
    fn playing(app: &App) -> bool {
        client(app).phase() == net::Phase::Playing && client(app).view().time > 0.5
    }

    /// Отчёт гостя ложится файлами в папку создателя, рядом с его сохранениями, и создатель узнаёт, от кого он.
    #[test]
    fn report_lands_at_the_host() {
        let dir = std::env::temp_dir().join(format!("night-siege-report-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&dir);
        let mut all = [computer("Аня", 1, &Shelf::at(dir.join("Аня/saves"))), computer("Боря", 2, &Shelf::at(dir.join("Боря/saves")))];
        lobby(&mut all[0]).host(Setup::new(5, &Rules::standard())).unwrap();
        until(&mut all, "создатель в лобби", |a| client(&a[0]).leads());
        let port = client(&all[0]).server_port().unwrap();
        lobby(&mut all[1]).join(([127, 0, 0, 1], port).into()).unwrap();
        until(&mut all, "гость в лобби", |a| client(&a[1]).phase() == net::Phase::Lobby && client(&a[0]).members().len() == 2);
        lobby(&mut all[1]).ready();
        until(&mut all, "все готовы", |a| client(&a[0]).can_start());
        lobby(&mut all[0]).start();
        until(&mut all, "партия идёт", |a| a.iter().all(playing));
        let picture = save::report::picture(1920, 1080, &[120; 1920 * 1080 * 4]).unwrap().jpeg;
        let r = save::report::Report { text: "Дверь не открывается".into(), seed: 5, picture, ..default() };
        lobby(&mut all[1]).client.as_mut().unwrap().report(r.pack());
        until(&mut all, "отчёт дошёл", |a| !keeper::lock(&a[0].world().resource::<Lobby>().report).mail.is_empty());
        let mail = std::mem::take(&mut keeper::lock(&lobby(&mut all[0]).report).mail);
        assert_eq!(mail, [("Боря".to_string(), dir.join("Аня/reports/0001.txt"))]);
        let s = std::fs::read_to_string(&mail[0].1).unwrap();
        assert!(s.contains("От кого: Боря") && s.contains("Дверь не открывается") && mail[0].1.with_extension("jpg").exists(), "{s}");
        let mut end = None;
        for _ in 0..200 {
            all.iter_mut().for_each(App::update);
            std::thread::sleep(Duration::from_millis(5));
            end = lobby(&mut all[1]).client.as_mut().unwrap().posting();
            if matches!(end, Some(net::Posting::Done(_))) {
                break;
            }
        }
        assert_eq!(end, Some(net::Posting::Done(Ok(()))));
        _ = std::fs::remove_dir_all(&dir);
    }

    /// Создатель и гость начинают партию, создатель выходит, потом открывает сохранение, и оба продолжают.
    /// Перед этим старт один раз срывается: файл на месте не оказался, а кнопка «Начать» потом снова работает.
    #[test]
    fn lan_party_is_saved_and_continued() {
        let dir = std::env::temp_dir().join(format!("night-siege-lan-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&dir);
        let shelf = Shelf::at(&dir);
        let pair = || [computer("Аня", 1, &shelf), computer("Боря", 2, &shelf)];
        let meet = |all: &mut [App; 2]| {
            until(all, "создатель в лобби", |a| client(&a[0]).leads());
            let port = client(&all[0]).server_port().unwrap();
            lobby(&mut all[1]).join(([127, 0, 0, 1], port).into()).unwrap();
            until(all, "гость в лобби", |a| client(&a[1]).phase() == net::Phase::Lobby && client(&a[0]).members().iter().filter(|m| m.here).count() == 2);
            assert!(!client(&all[0]).can_start(), "гость ещё не готов");
            lobby(&mut all[1]).ready();
        };
        let mut all = pair();
        let setup = Setup::new(5, &Rules::standard());
        lobby(&mut all[0]).host(setup).unwrap();
        meet(&mut all);
        until(&mut all, "все готовы", |a| client(&a[0]).can_start());
        lobby(&mut all[0]).start();
        until(&mut all, "партия идёт", |a| a.iter().all(|a| playing(a) && client(a).view().time > 3.0));
        assert_eq!(all[1].world().resource::<Menu>().setup, setup, "гость видит номер города, который строится");
        // Сохранили посреди игры: партия идёт дальше у обоих, а из этой записи её можно открыть.
        assert!(shelf.list().unwrap().is_empty());
        let word = |a: &App| keeper::lock(&a.world().resource::<Lobby>().report).save.clone();
        assert_eq!(word(&all[0]), keeper::Saved::Never);
        let (then, spots) = (client(&all[0]).view().time, [0, 1].map(|k| client(&all[k]).view().me.p));
        lobby(&mut all[0]).save();
        until(&mut all, "партия записана", |a| matches!(word(&a[0]), keeper::Saved::At(_)));
        assert_eq!(word(&all[0]).words(), "Сохранено только что");
        let kept = dir.join("kept.nsave");
        std::fs::copy(dir.join("save-1.nsave"), &kept).unwrap();
        until(&mut all, "играют дальше", |a| a.iter().all(|a| playing(a) && client(a).view().time > then + 3.0));
        assert_eq!(shelf.list().unwrap().len(), 2, "второй раз та же ячейка, рядом только наша копия");
        let l = shelf.read("kept", Rules::standard()).unwrap();
        assert!(l.game.time >= then && l.game.time < then + 2.0, "{} и {then}", l.game.time);
        assert_eq!(l.meta.seats.iter().map(|s| (s.name.as_str(), s.id)).collect::<Vec<_>>(), [("Аня", 1), ("Боря", 2)]);
        assert!((0..2).all(|k| (0..3).all(|i| (l.game.players[k].p[i] - spots[k][i]).abs() < 0.5)));
        std::fs::remove_file(&kept).unwrap();
        // Диск не пишет: создатель видит причину, партия не страдает.
        let (home, aside) = (dir.join("save-1.nsave"), dir.join("aside"));
        std::fs::rename(&home, &aside).unwrap();
        std::fs::create_dir(&home).unwrap();
        lobby(&mut all[0]).save();
        until(&mut all, "сказано, почему не вышло", |a| matches!(word(&a[0]), keeper::Saved::Failed(_)));
        assert!(word(&all[0]).words().starts_with("Не сохранилось. ") && all.iter().all(playing));
        std::fs::remove_dir(&home).unwrap();
        std::fs::rename(&aside, &home).unwrap();
        let was = client(&all[1]).view().me.p;
        let t = Instant::now();
        lobby(&mut all[0]).leave();
        println!("выход с сохранением занял {:?}", t.elapsed());
        until(&mut all, "гость вернулся в меню", |a| a[1].world().resource::<Lobby>().client.is_none());
        assert_eq!(all[1].world().resource::<Menu>().error.as_deref(), Some("Создатель закрыл партию"));

        let list = shelf.list().unwrap();
        let (slot, meta) = (list[0].slot.clone(), list[0].meta.clone().unwrap());
        assert_eq!((list.len(), label(&meta)), (1, "Город № 5, день 1, с вами Боря".to_string()));
        let mut all = pair();
        lobby(&mut all[0]).load(slot.clone(), meta).unwrap();
        meet(&mut all);
        until(&mut all, "все готовы", |a| client(&a[0]).can_start());
        let (file, away) = (dir.join(&slot).with_extension("nsave"), dir.join("away"));
        // Прошлой записи тоже нет: иначе открылась бы она.
        std::fs::remove_file(file.with_extension("nsave-old")).unwrap();
        std::fs::rename(&file, &away).unwrap();
        lobby(&mut all[0]).start();
        until(&mut all, "старт сорвался", |a| a[0].world().resource::<Lobby>().news.starts_with("Не удалось открыть"));
        std::fs::rename(&away, &file).unwrap();
        until(&mut all, "гость снова в лобби", |a| client(&a[1]).phase() == net::Phase::Lobby);
        lobby(&mut all[1]).ready();
        until(&mut all, "снова все готовы", |a| client(&a[0]).can_start());
        lobby(&mut all[0]).start();
        until(&mut all, "партия продолжилась", |a| a.iter().all(playing));
        let now = client(&all[1]).view().me.p;
        assert!((0..3).all(|i| (was[i] - now[i]).abs() < 0.5), "{was:?} и {now:?}");
        assert!(client(&all[1]).view().time > 3.0, "время идёт дальше");
        // В титрах у каждого своё имя, а не «Игрок 2».
        let s = Session::net(lobby(&mut all[1]).client.take().unwrap());
        assert_eq!((s.now().name(0), s.now().name(1)), ("Аня".into(), "Боря".into()));
        drop((s, all));
        assert_eq!(shelf.list().unwrap().len(), 1, "та же ячейка");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
