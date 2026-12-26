//! Общее для всех экранов: краски, шрифты, клавиша в рамке, пункты меню, списки с прокруткой.
//! Размеры даны для экрана высотой 1080 точек, на другом всё растёт и сжимается вместе с ним.
//! Для пальцев свой макет, 720 точек по высоте: точка на телефоне — примерно полпункта, кнопка под палец — `TAP`.
use crate::{
    Menu, Phase, Quit,
    icons::{Glyph, Icons, PAD},
    input::{Controls, Order},
    keys::{Action, Keys, Rebind},
    lobby::{Lobby, Seek, save_name},
    menu::Page,
    quality::{Opt, Quality},
    session::Session,
    settings::{Group, Knob, Settings, Tab},
};
use bevy::{
    clipboard::Clipboard,
    input::mouse::{MouseScrollUnit, MouseWheel},
    picking::hover::Hovered,
    post_process::dof::{DepthOfField, DepthOfFieldMode},
    prelude::*,
    text::{FontWeight, LineHeight},
    ui::InteractionDisabled,
    ui_widgets::{Activate, Button},
};
use sim::{Difficulty, Item, Size};
use std::net::SocketAddr;

pub const BONE: Color = Color::srgb(0.914, 0.882, 0.812);
pub const DIM: Color = Color::srgb(0.659, 0.624, 0.549);
pub const INK: Color = Color::srgb(0.102, 0.094, 0.078);
/// Единственный акцент: выбранное и то, чего мало.
pub const RUST: Color = Color::srgb(0.851, 0.467, 0.169);
/// Только опасность: заливка и надпись.
pub const RED: Color = Color::srgb(0.824, 0.227, 0.165);
pub const ALARM: Color = Color::srgb(0.937, 0.416, 0.341);
/// Ниже — шкала тела напоминает о себе; ещё ниже — опасность.
pub const LOW: f32 = 40.0;
pub const DANGER: f32 = 20.0;
/// Затемнение мира под открытым экраном. Прозрачность складывается в линейном свете, поэтому число кажется большим.
pub const VEIL: Color = Color::srgba(0.035, 0.031, 0.026, 0.94);
/// Насколько темна полоса под надписью поверх мира. Меньше — и на траве в полдень её не прочесть.
pub const PLATE: f32 = 0.85;
/// Поле экрана слева, верх заголовка и верх содержимого.
pub const LEFT: f32 = 120.0;
pub const TOP: f32 = 84.0;
pub const BODY: f32 = 192.0;
/// Обычный текст и пункт меню.
pub const TEXT: f32 = 26.0;
pub const ITEM: f32 = 42.0;
/// Кнопка под палец: 48 dp, около 9 мм. Мельче `SMALL` надписи на телефоне не читаются: это 14 sp.
pub const TAP: f32 = 88.0;
const SMALL: f32 = 28.0;

#[derive(Resource)]
pub struct Fonts {
    /// Трафарет: заголовки, числа, клавиши.
    pub head: Handle<Font>,
    pub text: Handle<Font>,
    /// Почерк записок.
    pub hand: Handle<Font>,
    /// Играют пальцами: надписи и кнопки крупнее, клавиши не упоминаются. Ставит `touch::plugin`.
    pub touch: bool,
}
impl Fonts {
    /// Значение для мыши или для пальцев.
    pub fn pick<T>(&self, mouse: T, finger: T) -> T {
        if self.touch { finger } else { mouse }
    }
    fn size(&self, s: f32) -> f32 {
        if self.touch { s.max(SMALL) } else { s }
    }
    /// Поле экрана слева и верх содержимого.
    pub fn left(&self) -> f32 {
        self.pick(LEFT, 48.0)
    }
    pub fn body(&self) -> f32 {
        self.pick(BODY, 116.0)
    }
}
impl FromWorld for Fonts {
    fn from_world(w: &mut World) -> Self {
        let mut f = w.resource_mut::<Assets<Font>>();
        // Во встроенном шрифте Bevy нет кириллицы. Шрифты зашиты в программу и не зависят от папки запуска.
        let mut add = |b: &[u8]| f.add(Font::from_bytes(b.to_vec()));
        Fonts {
            head: add(include_bytes!("../assets/fonts/Oswald.ttf")),
            text: add(include_bytes!("../assets/fonts/RobotoCondensed.ttf")),
            hand: add(include_bytes!("../assets/fonts/Caveat.ttf")),
            touch: false,
        }
    }
}

/// Что открыто поверх партии.
#[derive(Resource, Default, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    #[default]
    Game,
    Pause,
    Help,
    Settings,
    Bag,
    Journal,
    Map,
    /// Письмо в начале партии и список побега.
    Letter,
    List,
    /// Всё убрано на пару кадров: снимают то, что под паузой.
    Snap,
    /// Отчёт об ошибке.
    Report,
}
impl Screen {
    /// Видна сама игра, поверх неё ничего нет.
    pub fn bare(self) -> bool {
        matches!(self, Screen::Game | Screen::Snap)
    }
}

/// Что делает пункт.
#[derive(Component, Clone, Copy, PartialEq, Debug)]
pub enum Press {
    Resume,
    /// Экран управления и настройки из паузы.
    Help,
    Settings,
    /// Громкость: на ступень тише или громче.
    Volume(Group, i32),
    /// Управление: скорость, инверсия, подсказки. На ступень меньше или больше.
    Knob(Knob, i32),
    /// Сменить клавишу действия, вернуть все обычные.
    Bind(Action),
    Restore,
    /// Графика: на вариант дальше или ближе.
    Graphic(Opt, i32),
    /// Показать или спрятать остальную графику.
    More,
    /// Подобрать графику под железо.
    Fit,
    /// Записать партию с друзьями, не выходя из неё.
    Save,
    /// Выйти в главное меню. Партию создателя при этом сохраняет сервер.
    Leave,
    /// К настройкам новой партии после итога.
    Again,
    Quit,
    /// Страница главного меню.
    Page(Page),
    /// Лобби: создать, зайти, вернуться в партию, искать по адресу, готовность, начать.
    Host,
    Join(SocketAddr),
    Rejoin,
    /// Попросить код для входа через интернет, скопировать ссылку, вставить её у гостя.
    Invite,
    Copy,
    Paste,
    Ask,
    Ready,
    Go,
    /// Собрать всех снова после итога.
    Gather,
    /// Под пальцы: применить выбранную вещь, положить столько штук на землю. Вкладка настроек.
    Apply(usize, Item),
    Lay(usize, Item, u32),
    /// Под пальцы: переложить в нижний ряд или из него в сумку.
    Shelve(usize),
    Tab(Tab),
    /// Ячейка сумки: левая кнопка — главное действие с вещью, правая — выбросить.
    Thing(usize),
    /// Записка по порядку в списке.
    Note(usize),
    /// Отчёт об ошибке: открыть, отправить, показать папку с ними.
    Report,
    Post,
    Folder,
    /// Побег: открыть список, выбрать в нём строку, показать места на карте, раскрыть табличку на карте.
    List,
    Pick(crate::list::Pick),
    Find(crate::quest::What),
    Spot(world::Cell),
    /// Длина суток и число тел: на ступень меньше или больше.
    Day(i32),
    Density(i32),
    Level(Difficulty),
    Size(Size),
    Aim(sim::Aim),
    Seed,
    /// Экранные цифры для номера города. None стирает.
    Digit(Option<char>),
    Start,
    /// Последнее сохранение: true — партии по сети, false — на одного.
    Load(bool),
    /// Сохранение по номеру в списке: открыть; удалить, второе нажатие подтверждает.
    Open(usize),
    Erase(usize),
}
/// Пункт выбран и так: выделен без курсора.
#[derive(Component)]
pub struct Chosen;

/// Список, который листают колесом или пальцем.
#[derive(Component)]
pub struct Scroll;

/// Обычный текст.
pub fn text(f: &Fonts, s: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (Text::new(s), TextFont { font: f.text.clone().into(), font_size: FontSize::Px(f.size(size)), ..default() }, TextColor(color))
}
/// Заголовок по трафарету, который может перейти на вторую строку. `weight` от 200 до 700.
pub fn head(f: &Fonts, s: impl Into<String>, size: f32, weight: u16, color: Color) -> impl Bundle {
    (Text::new(s), TextFont { font: f.head.clone().into(), font_size: FontSize::Px(f.size(size)), weight: FontWeight(weight), ..default() }, LineHeight::RelativeToFont(1.1), TextColor(color))
}
/// То же одной строкой: число, клавиша, пункт меню.
pub fn stencil(f: &Fonts, s: impl Into<String>, size: f32, weight: u16, color: Color) -> impl Bundle {
    (head(f, s, size, weight, color), TextLayout::no_wrap())
}
/// Написанное рукой.
pub fn written(f: &Fonts, s: impl Into<String>, size: f32) -> impl Bundle {
    (Text::new(s), TextFont { font: f.hand.clone().into(), font_size: FontSize::Px(size), weight: FontWeight(500), ..default() }, TextColor(INK))
}
/// Тень под надписью поверх мира: читается и на светлых обоях, и ночью.
pub fn shade() -> TextShadow {
    TextShadow { offset: Vec2::new(0.0, 2.0), color: Color::srgba(0.0, 0.0, 0.0, 0.75) }
}
pub fn title(f: &Fonts, s: impl Into<String>) -> impl Bundle {
    (at(f.left(), f.pick(TOP - 4.0, 24.0)), children![stencil(f, s, f.pick(58.0, 48.0), 600, BONE)])
}
/// Клавиша в рамке.
pub fn key(f: &Fonts, s: impl Into<String>, color: Color) -> impl Bundle {
    (
        Node { min_width: px(34), height: px(34), padding: UiRect::horizontal(px(7)), border: UiRect::all(px(2)), justify_content: JustifyContent::Center, align_items: AlignItems::Center, flex_shrink: 0.0, ..default() },
        BorderColor::all(color),
        children![(stencil(f, s, 21.0, 500, color), shade())],
    )
}

pub fn at(left: f32, top: f32) -> Node {
    Node { position_type: PositionType::Absolute, left: px(left), top: px(top), ..default() }
}
pub fn column(gap: f32) -> Node {
    Node { flex_direction: FlexDirection::Column, row_gap: px(gap), ..default() }
}
pub fn row(gap: f32) -> Node {
    Node { align_items: AlignItems::Center, column_gap: px(gap), ..default() }
}
/// Картинка-квадрат.
pub fn picture(size: f32) -> Node {
    Node { width: px(size), height: px(size), flex_shrink: 0.0, ..default() }
}
/// Место знака и сторона его картинки. Поле картинки вылезает за отступы, чтобы силуэт встал ровно по сетке.
pub fn glyph(size: f32) -> (Node, f32) {
    let all = size * (48.0 + 2.0 * PAD) / 48.0;
    (Node { margin: UiRect::all(px((size - all) / 2.0)), ..picture(all) }, all)
}
/// На сколько закрашен знак снизу. Низ силуэта на 46-й клетке, верх на второй.
pub fn level(all: f32, v: f32) -> Val {
    px((all * (2.0 + PAD + 44.0 * (v / 100.0).clamp(0.0, 1.0)) / (48.0 + 2.0 * PAD) * 4.0).round() / 4.0)
}
/// Окно, сквозь которое видна закрашенная часть знака.
pub fn window(all: f32, v: f32) -> Node {
    Node { position_type: PositionType::Absolute, left: px(0), bottom: px(0), width: px(all), height: level(all, v), overflow: Overflow::clip(), ..default() }
}
/// Мало — ржавый, опасно мало — красный.
pub fn tone(v: f32) -> Color {
    if v < DANGER {
        RED
    } else if v < LOW {
        RUST
    } else {
        BONE
    }
}

/// Весь экран.
pub fn full() -> Node {
    Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() }
}
/// Что лежит в этом листе, не заходит под вырез камеры. Сам лист закрашен до края.
#[derive(Component)]
pub struct Inset;
/// Вырез камеры: сколько точек окна занято слева, сверху, справа и снизу.
#[derive(Resource, Default, Clone, Copy, PartialEq, Debug)]
pub struct Safe(pub [f32; 4]);

/// Содержимое страницы. Под пальцами оно до низа экрана и листается, под мышью всегда помещается.
pub fn page(p: &mut ChildSpawnerCommands, f: &Fonts, mut n: Node, what: impl Bundle, fill: impl FnOnce(&mut ChildSpawnerCommands)) {
    if f.touch {
        (n.bottom, n.overflow) = (px(0), Overflow::scroll_y());
        n.padding.bottom = px(SPARE);
        p.spawn((what, n, Scroll)).with_children(fill);
    } else {
        p.spawn((what, n)).with_children(fill);
    }
}
/// Рамка кнопки, у которой есть край: «−», «+», цифры.
pub fn framed(node: Node) -> impl Bundle {
    (Node { border: UiRect::all(px(2)), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..node }, BorderColor::all(DIM))
}
/// Пункт меню: одна надпись, под курсором ржавая.
pub fn item(f: &Fonts, label: impl Into<String>, size: f32, p: Press) -> impl Bundle {
    let node = if f.touch { Node { min_width: px(TAP), min_height: px(TAP), flex_shrink: 0.0, align_items: AlignItems::Center, ..default() } } else { Node::default() };
    (p, Button, Hovered::default(), node, children![stencil(f, label, size, 400, BONE)])
}
/// Главный пункт страницы. Под пальцы это кнопка в рамке, как «Назад».
pub fn primary<'a>(p: &'a mut ChildSpawnerCommands, f: &Fonts, label: &str, press: Press) -> EntityCommands<'a> {
    let mut e = p.spawn(item(f, label, ITEM, press));
    if f.touch {
        e.insert(framed(Node { height: px(96), padding: UiRect::horizontal(px(40)), ..default() }));
    }
    e
}
/// Знак с подложкой, размером с букву заголовка.
pub fn badge(p: &mut ChildSpawnerCommands, icons: &Icons, g: Glyph, size: f32) {
    let (node, all) = glyph(size);
    p.spawn((node, ImageNode::new(icons.base(g)))).with_child((Node { position_type: PositionType::Absolute, ..picture(all) }, ImageNode { color: BONE, ..ImageNode::new(icons.fill(g)) }));
}
/// Ступени: меньше, значение, больше. `width` — место под самое длинное значение.
pub fn steps(p: &mut ChildSpawnerCommands, f: &Fonts, value: impl Component, width: f32, less: Press, more: Press) {
    const SIZE: f32 = 32.0;
    p.spawn(row(0.0)).with_children(|p| {
        let side = f.pick(48.0, TAP);
        let square = || framed(Node { width: px(side), height: px(side), ..default() });
        p.spawn(item(f, "−", SIZE, less)).insert(square());
        p.spawn(Node { width: px(width), justify_content: JustifyContent::Center, ..default() }).with_child((value, stencil(f, "", SIZE, 400, BONE)));
        p.spawn(item(f, "+", SIZE, more)).insert(square());
    });
}
/// Клавиша, которая закрывает страницу. Под пальцами для этого есть кнопка «Назад».
pub fn escape(p: &mut ChildSpawnerCommands, f: &Fonts, what: &str) {
    if !f.touch {
        p.spawn(row(16.0)).with_children(|p| {
            p.spawn(key(f, "Esc", DIM));
            p.spawn(text(f, what, TEXT, DIM));
        });
    }
}
/// Цифры номера города для телефона, по шесть в ряд.
pub fn digits(p: &mut ChildSpawnerCommands, f: &Fonts) {
    const GAP: f32 = 8.0;
    p.spawn(Node { max_width: px(6.0 * (TAP + GAP) + 28.0), flex_wrap: FlexWrap::Wrap, row_gap: px(GAP), ..row(GAP) }).with_children(|p| {
        for c in "1234567890".chars().map(Some).chain([None]) {
            let label = c.map_or("Стереть".into(), |c| c.to_string());
            p.spawn(item(f, label, 32.0, Press::Digit(c))).insert(framed(Node { min_width: px(TAP), height: px(TAP), padding: UiRect::horizontal(px(12)), ..default() }));
        }
    });
}
pub fn show(n: &mut Mut<Node>, on: bool) {
    let d = if on { Display::Flex } else { Display::None };
    if n.display != d {
        n.display = d;
    }
}

fn tint(all: Query<(&Hovered, &Press, &Children, Has<Chosen>, Has<InteractionDisabled>)>, mut colors: Query<&mut TextColor>) {
    for (h, p, kids, chosen, off) in &all {
        if matches!(p, Press::Thing(_)) {
            continue;
        }
        if let Some(mut c) = kids.first().and_then(|k| colors.get_mut(*k).ok()) {
            c.set_if_neq(TextColor(if off { DIM.with_alpha(0.5) } else if h.0 || chosen { RUST } else { BONE }));
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn pressed(e: On<Activate>, mut commands: Commands, all: Query<&Press>, mut screen: ResMut<Screen>, mut menu: ResMut<Menu>, mut c: ResMut<Controls>, mut l: ResMut<Lobby>, (mut set, mut quality, mut rebind, mut clip): (ResMut<Settings>, ResMut<Quality>, ResMut<Rebind>, Option<ResMut<Clipboard>>), s: Option<ResMut<Session>>, mut next: ResMut<NextState<Phase>>, mut quit: MessageWriter<Quit>) {
    // Новую клавишу выбирают и мышью: этот щелчок не для пунктов.
    let Some(p) = all.get(e.entity).ok().filter(|_| !rebind.busy()) else { return };
    match *p {
        Press::Resume => *screen = Screen::Game,
        Press::Help => *screen = Screen::Help,
        Press::Settings => *screen = Screen::Settings,
        Press::Volume(g, by) => set.turn(g, by),
        Press::Knob(k, by) => set.adjust(k, by),
        Press::Bind(a) => rebind.start(a),
        Press::Restore => {
            rebind.forget();
            set.rebind(Keys::default());
        }
        Press::Graphic(o, by) => quality.shift(o, by),
        Press::Save => l.save(),
        Press::Leave | Press::Again => {
            menu.shuffle();
            menu.page = if *p == Press::Again { Page::New } else { Page::Home };
            next.set(Phase::Menu);
        }
        Press::Quit => {
            quit.write(Quit::Success);
        }
        Press::Page(to) => (menu.page, menu.error) = (to, None),
        Press::Host => {
            save_name(&l);
            menu.error = l.host(menu.setup).err();
        }
        Press::Join(to) => {
            save_name(&l);
            menu.error = l.join(to).err();
        }
        Press::Rejoin => menu.error = l.rejoin().err(),
        Press::Invite => l.invite(),
        Press::Copy => {
            let door = s.map_or_else(|| l.door(), |s| s.door());
            if let Some(clip) = &mut clip {
                l.copy(&door, clip);
            }
        }
        Press::Paste => commands.trigger(crate::lobby::Paste),
        Press::Ask => commands.trigger(Seek),
        Press::Ready => l.ready(),
        Press::Go => l.start(),
        Press::Gather => {
            if let Some(mut s) = s {
                s.gather();
            }
        }
        Press::List => *screen = Screen::List,
        // Записку, строку списка и метку открывает свой экран, графику подбирает `rig`.
        Press::Note(_) | Press::Tab(_) | Press::More | Press::Fit | Press::Pick(_) | Press::Find(_) | Press::Spot(_) => {}
        Press::Thing(_) => {}
        // Отчётом занят `report`.
        Press::Report | Press::Post | Press::Folder => {}
        Press::Apply(k, i) => c.order(Order::Use(k, i)),
        Press::Lay(k, i, n) => c.order(Order::Lay(k, i, n)),
        Press::Shelve(k) => c.orders(s.and_then(|s| s.across(k))),
        Press::Day(d) => menu.day(d),
        Press::Density(d) => menu.density(d),
        Press::Level(l) => menu.setup.difficulty = l,
        Press::Size(s) => menu.setup.size = s,
        Press::Aim(a) => menu.setup.aim = a,
        Press::Seed => menu.shuffle(),
        Press::Digit(c) => menu.type_in(c.and_then(|c| c.to_digit(10)).map(u64::from)),
        Press::Start => next.set(Phase::Loading),
        Press::Load(lan) => {
            if let Some(s) = menu.latest(lan) {
                resume(s, &mut menu, &mut l, &mut next);
            }
        }
        Press::Open(k) => {
            if let Some((slot, m)) = menu.saves.get(k).and_then(|s| Some((s.slot.clone(), s.meta.clone().ok()?))) {
                resume((slot, m), &mut menu, &mut l, &mut next);
            }
        }
        Press::Erase(k) => menu.erase(k),
    }
}

/// Открыть сохранение.
fn resume((slot, m): (String, save::Meta), menu: &mut Menu, l: &mut Lobby, next: &mut NextState<Phase>) {
    save_name(l);
    menu.setup = m.setup;
    let lan = !m.seats.is_empty();
    menu.error = l.load(slot, m).err();
    // Сетевая партия сначала собирается в лобби.
    if menu.error.is_none() && !lan {
        next.set(Phase::Loading);
    }
}

fn wheel(mut wheel: MessageReader<MouseWheel>, mut lists: Query<(&mut ScrollPosition, &ComputedNode, &InheritedVisibility), With<Scroll>>) {
    let d: f32 = wheel.read().map(|w| if w.unit == MouseScrollUnit::Line { w.y * 61.0 } else { w.y }).sum();
    for (mut pos, node, seen) in &mut lists {
        let max = ((node.content_size().y - node.size().y) * node.inverse_scale_factor()).max(0.0);
        // Закрытый список при следующем открытии стоит с начала.
        let to = if seen.get() { (pos.y - d).clamp(0.0, max) } else { 0.0 };
        if pos.y != to {
            pos.y = to;
        }
    }
}

/// Во сколько раз растянут макет. Для мыши он рассчитан на 1920×1080, и на узком экране решает ширина, иначе сумка не влезет.
/// Для пальцев — 720 точек по высоте и не меньше 1440 по ширине там, где нет выреза камеры.
fn fit(size: Vec2, safe: Safe, touch: bool) -> f32 {
    if !touch {
        return (size.y / 1080.0).min(size.x / 1920.0).max(0.3);
    }
    let [l, t, r, b] = safe.0;
    let to = ((size.y - t - b) / 720.0).min((size.x - l - r) / 1440.0).max(0.2);
    // Окно Android меряется в dp: на планшете кнопки не растут вместе с экраном.
    if cfg!(target_os = "android") { to.min(0.62) } else { to }
}
fn scale(window: Single<&Window>, f: Res<Fonts>, safe: Res<Safe>, mut s: ResMut<UiScale>, mut all: Query<&mut Node, With<Inset>>) {
    let to = fit(window.size(), *safe, f.touch);
    if (s.0 - to).abs() > 1e-4 {
        s.0 = to;
    }
    let [left, top, right, bottom] = safe.0.map(|v| px((v / to).ceil()));
    let edge = UiRect { left, right, top, bottom };
    for mut n in &mut all {
        if n.border != edge {
            n.border = edge;
        }
    }
}

/// Под открытым экраном мир не в фокусе.
fn blur(mut commands: Commands, screen: Res<Screen>, s: Option<Res<Session>>, eye: Single<(Entity, Has<DepthOfField>), With<crate::player::Eye>>, window: Single<&Window>) {
    let want = !screen.bare() || s.is_some_and(|s| s.now().summary.is_some());
    if want && !eye.1 {
        // Всё дальше вытянутой руки расплывается одинаково.
        commands.entity(eye.0).insert(DepthOfField { mode: DepthOfFieldMode::Gaussian, focal_distance: 0.05, aperture_f_stops: 0.02, max_circle_of_confusion_diameter: window.physical_height() as f32 / 24.0, max_depth: 60.0, ..default() });
    } else if !want && eye.1 {
        commands.entity(eye.0).remove::<DepthOfField>();
    }
}

/// Полоса прокрутки: у длинного списка видно, что он продолжается и какая его часть на экране. Списков на странице не больше двух.
#[derive(Component)]
struct Bar(usize);
const BARS: usize = 3;
/// Пустое место под последней строкой страницы на телефоне.
const SPARE: f32 = 24.0;

fn bars(mut commands: Commands) {
    for k in 0..BARS {
        commands.spawn((Bar(k), Pickable::IGNORE, Node { position_type: PositionType::Absolute, width: px(4), display: Display::None, ..default() }, BackgroundColor(DIM), GlobalZIndex(12)));
    }
}
/// Верх и высота ползунка в окне списка такой высоты.
fn thumb(window: f32, content: f32, at: f32) -> (f32, f32) {
    let tall = (window * window / content).clamp(40.0_f32.min(window), window);
    ((window - tall) * (at / (content - window)).clamp(0.0, 1.0), tall)
}
fn slide(lists: Query<(&ScrollPosition, &ComputedNode, &UiGlobalTransform, &InheritedVisibility), With<Scroll>>, mut bars: Query<(&Bar, &mut Node)>) {
    // Запас внизу страницы ещё не продолжение: ради него полосу не показывают.
    let long: Vec<_> = lists.iter().filter(|(_, n, _, seen)| seen.get() && !n.is_empty() && (n.content_size().y - n.size().y) * n.inverse_scale_factor() > SPARE + 4.0).collect();
    for (b, mut node) in &mut bars {
        show(&mut node, b.0 < long.len());
        let Some((pos, n, to, _)) = long.get(b.0) else { continue };
        let k = n.inverse_scale_factor();
        let (size, content) = (n.size() * k, n.content_size().y * k);
        let (top, tall) = thumb(size.y, content, pos.y);
        let corner = to.translation * k - size / 2.0;
        let new = [corner.x + size.x + 8.0, corner.y + top, tall].map(|v| px(v.round()));
        if [node.left, node.top, node.height] != new {
            [node.left, node.top, node.height] = new;
        }
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Fonts>().init_resource::<Safe>().init_resource::<crate::icons::Icons>().init_resource::<Screen>().add_systems(Startup, bars).add_systems(Update, (scale, tint, (wheel, slide).chain(), blur)).add_observer(pressed);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ползунок стоит у верха списка, пока его не листали, и доходит до самого низа.
    #[test]
    fn thumb_reaches_both_ends() {
        assert_eq!(thumb(500.0, 1000.0, 0.0), (0.0, 250.0));
        assert_eq!(thumb(500.0, 1000.0, 500.0), (250.0, 250.0));
        assert_eq!(thumb(500.0, 100_000.0, 99_500.0), (460.0, 40.0));
    }

    /// На телефоне кнопка не меньше 44 dp и текст не меньше 14 sp, под мышью масштаб прежний.
    #[test]
    fn phone_layout_fits_the_finger() {
        assert_eq!(fit(Vec2::new(1920.0, 1080.0), default(), false), 1.0);
        assert_eq!(fit(Vec2::new(1366.0, 768.0), default(), false), 768.0 / 1080.0);
        // Размер экрана и вырез в dp: 2340×1080 при 420 dpi, 2400×1080 при 440, 1600×720 при 320.
        for (w, h, notch) in [(891.0, 411.0, 0.0), (873.0, 393.0, 36.0), (800.0, 360.0, 30.0)] {
            let k = fit(Vec2::new(w, h), Safe([notch, 0.0, 0.0, 0.0]), true);
            assert!(TAP * k >= 44.0 && SMALL * k >= 14.0, "{w}×{h}: палец {}, буквы {}", TAP * k, SMALL * k);
            assert!((w - notch) / k >= 1440.0 && h / k >= 720.0 - 1e-3);
        }
    }
}
