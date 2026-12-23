//! Управление пальцами: рычаг слева, взгляд справа, кнопки поверх игры.
//!
//! В партии кнопки нажимают те же клавиши, что и клавиатура, а на экранах палец становится мышью. Поэтому сумка, карта
//! и меню слушают одно и то же на компьютере и на телефоне. Отличаются только макеты: `Fonts::touch`.
use crate::{
    Menu, Phase,
    hud::Cell,
    input::{Controls, DIGITS},
    keys::Action,
    list::Goal,
    menu::Page,
    session::Session,
    shot::Shots,
    ui::*,
};
use bevy::{
    input::{
        ButtonState, InputSystems,
        keyboard::{Key, KeyboardInput},
        mouse::{AccumulatedMouseMotion, MouseButtonInput, MouseScrollUnit, MouseWheel},
        touch::TouchPhase,
    },
    picking::{Pickable, input::PointerInputSettings},
    prelude::*,
    ui::{FocusPolicy, UiGlobalTransform},
    window::WindowEvent,
};
use std::path::PathBuf;

/// Как кнопка на экране называется вместо клавиши.
pub fn name(a: Action) -> &'static str {
    match a {
        Action::Use => "Действие",
        Action::Board => "Доска",
        Action::Reload => "Заряд",
        Action::Strike => "Удар",
        a => a.name(),
    }
}
/// Слова партии, где названа клавиша: под пальцы там кнопка.
pub fn say(s: &str) -> String {
    s.replace("J: читать", "Читать: «Сумка», «Записки»").replace("по кнопке T", "кнопкой «Взрыв»")
}

/// То же, что `input::HELP`, для телефона. Число строк чётное: они стоят в два столбца.
pub const HELP: [(&[&str], &str); 16] = [
    (&["Слева"], "Ведите пальцем: идти. Дальше от круга: бежать"),
    (&["Справа"], "Ведите пальцем: смотреть"),
    (&["Удар"], "Ударить, выстрелить. Не отпуская, можно вести прицел. Лук: держать и отпустить"),
    (&["Действие"], "Открыть, взять. Держать: обыскать, взломать"),
    (&["Прыжок"], "Прыгнуть, перелезть, вверх по лестнице"),
    (&["Сесть"], "Хуже видно, шагов не слышно"),
    (&["Лечь"], "Ползти: видно хуже всего"),
    (&["Заряд"], "Перезарядить, убрать осечку"),
    (&["Доска"], "Прибить доску к двери или окну"),
    (&["Взрыв"], "Взорвать свои заряды"),
    (&["1", "2", "3"], "Холодное, лук, огнестрел. Ещё раз: следующее"),
    (&["4", "5", "6"], "Поесть, попить, лечиться"),
    (&["7"], "Бросить бутылку, камень или гранату"),
    (&["Фонарь"], "Видно вам, видно и вас"),
    (&["Сумка"], "Вещи, раны, записки, сон. Вещь можно перетащить вправо: на землю или в мусор"),
    (&["Карта"], "Двумя пальцами: ближе и дальше"),
];

/// Радиус рычага, точек макета: в поперечнике 2,5 см. Дальше `RUN` радиусов — бег.
const STICK: f32 = 90.0;
const RUN: f32 = 1.35;
const KNOB: f32 = 35.0;
/// Ближе этой доли рычаг не двигает: палец никогда не стоит ровно.
const DEAD: f32 = 0.15;
/// Точек мыши на точку макета: полэкрана телефона поворачивают кругом назад.
const LOOK: f32 = 1.95;
/// Дальше этого касание на экране становится перетаскиванием или прокруткой.
pub const SLACK: f32 = 15.0;
/// Вещь, которую держат столько секунд, едет за пальцем и вверх, и вниз, а не листает сумку.
const HOLD: f32 = 0.35;
/// Во сколько раз за секунду гаснет разгон отпущенного списка (показатель).
const BRAKE: f32 = 3.5;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Act {
    /// Клавиша нажата, пока палец на кнопке.
    Key(KeyCode),
    /// Касание включает, следующее выключает.
    Flip(KeyCode),
    Strike,
    /// Закрыть сумку и лечь: пока экран открыт, партия клавиш не слышит.
    Sleep,
}
/// Когда кнопка нужна.
#[derive(Clone, Copy, PartialEq, Debug)]
enum When {
    Always,
    Gun,
    Board,
    Charge,
    /// Поверх открытой сумки, записок и карты.
    Sheet,
    Bag,
    /// Страница меню, управление и настройки: шаг назад.
    Page,
    /// Пока строится город.
    Loading,
}
impl When {
    /// Кнопки поверх игры, а не открытого экрана.
    fn play(self) -> bool {
        matches!(self, When::Always | When::Gun | When::Board | When::Charge)
    }
}
struct Pad {
    act: Act,
    label: &'static str,
    /// Правый и нижний или, если `top`, верхний отступ.
    at: (f32, f32),
    top: bool,
    size: (f32, f32),
    when: When,
}
const fn pad(act: Act, label: &'static str, right: f32, bottom: f32, size: f32, when: When) -> Pad {
    Pad { act, label, at: (right, bottom), top: false, size: (size, size), when }
}
/// Кнопка в верхнем ряду.
const fn upper(act: Act, label: &'static str, right: f32, width: f32, when: When) -> Pad {
    Pad { act, label, at: (right, 16.0), top: true, size: (width, 84.0), when }
}
/// Частое — под большим пальцем, редкое — в верхнем ряду, сон и записки — в сумке.
const PADS: [Pad; 17] = [
    pad(Act::Strike, "Удар", 36.0, 128.0, 176.0, When::Always),
    pad(Act::Key(KeyCode::KeyE), "Действие", 228.0, 124.0, 128.0, When::Always),
    pad(Act::Key(KeyCode::Space), "Прыжок", 52.0, 320.0, 120.0, When::Always),
    pad(Act::Flip(KeyCode::ControlLeft), "Сесть", 188.0, 316.0, 108.0, When::Always),
    pad(Act::Flip(KeyCode::KeyC), "Лечь", 312.0, 268.0, 108.0, When::Always),
    pad(Act::Key(KeyCode::KeyR), "Заряд", 312.0, 392.0, 108.0, When::Gun),
    pad(Act::Key(KeyCode::KeyB), "Доска", 188.0, 440.0, 108.0, When::Board),
    pad(Act::Key(KeyCode::KeyT), "Взрыв", 52.0, 456.0, 108.0, When::Charge),
    upper(Act::Key(KeyCode::Escape), "Пауза", 24.0, 128.0, When::Always),
    upper(Act::Key(KeyCode::Tab), "Сумка", 164.0, 128.0, When::Always),
    upper(Act::Key(KeyCode::KeyM), "Карта", 304.0, 128.0, When::Always),
    upper(Act::Key(KeyCode::KeyF), "Фонарь", 444.0, 128.0, When::Always),
    upper(Act::Key(KeyCode::Escape), "Закрыть", 24.0, 190.0, When::Sheet),
    upper(Act::Key(KeyCode::KeyJ), "Записки", 230.0, 190.0, When::Bag),
    upper(Act::Sleep, "Спать", 436.0, 170.0, When::Bag),
    upper(Act::Key(KeyCode::Escape), "Назад", 24.0, 190.0, When::Page),
    upper(Act::Key(KeyCode::Escape), "Отменить", 24.0, 190.0, When::Loading),
];

#[derive(Component)]
struct Shown(usize);
/// Круг рычага и палец на нём.
#[derive(Component)]
struct Base;
#[derive(Component)]
struct Knob;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Role {
    Stick,
    Look,
    Pad(usize),
    /// Быстрая клавиша из ряда внизу.
    Cell(usize),
    /// Мышь на открытом экране: пока палец стоит, это щелчок.
    Mouse,
    /// Мышь, которая уже что-то тянет: вещь или карту.
    Drag,
    Scroll,
    /// Второй палец на экране: вместе с первым меняет масштаб.
    Pinch,
    /// Палец остался с прошлого экрана и ничего не значит, пока его не поднимут.
    Spent,
}
impl Role {
    fn mouse(self) -> bool {
        matches!(self, Role::Mouse | Role::Drag)
    }
}
#[derive(Clone, Copy, Debug)]
struct Finger {
    id: u64,
    role: Role,
    from: Vec2,
    at: Vec2,
    time: f32,
}

#[derive(Resource, Default)]
struct Hands {
    fingers: Vec<Finger>,
    /// Клавиши, которые нажаты отсюда: чужие не отпускаем.
    keys: Vec<KeyCode>,
    strike: bool,
    flips: Vec<KeyCode>,
    /// Список, который листают, и его скорость, точек макета в секунду.
    list: Option<(Entity, f32)>,
    /// Лечь спать через столько кадров: сначала закроется сумка.
    sleep: u8,
    /// Прошлое расстояние между двумя пальцами.
    wide: Option<f32>,
    /// Через сколько кадров убрать мышь с последнего места, чтобы пункт не остался выделенным.
    away: u8,
}

/// Куда тянут рычаг: направление длиной до 1 и бежать ли.
fn pull(d: Vec2) -> (Vec2, bool) {
    let far = d.length() / STICK;
    if far < DEAD {
        return (Vec2::ZERO, false);
    }
    // Вверх по экрану — вперёд.
    (Vec2::new(d.x, -d.y).normalize() * ((far - DEAD) / (1.0 - DEAD)).min(1.0), far > RUN)
}

/// Чем становится палец, который сдвинулся: `list` — под ним список, который длиннее своего места.
fn moved(screen: Screen, d: Vec2, time: f32, list: bool) -> Role {
    match screen {
        Screen::Map => Role::Drag,
        // Места, куда бросают вещь, справа: вбок её тянут, вверх и вниз листают.
        Screen::Bag if !list || time > HOLD || d.x.abs() > d.y.abs() => Role::Drag,
        _ if list => Role::Scroll,
        _ => Role::Spent,
    }
}

/// Мышь, которой управляет палец. Игра и меню узнают о ней из тех же сообщений, что и о настоящей.
struct Mouse<'a, 'w> {
    e: Entity,
    window: &'a mut Window,
    all: &'a mut MessageWriter<'w, WindowEvent>,
    buttons: &'a mut MessageWriter<'w, MouseButtonInput>,
}
impl Mouse<'_, '_> {
    fn go(&mut self, at: Vec2) {
        self.window.set_cursor_position(Some(at));
        self.all.write(WindowEvent::CursorMoved(CursorMoved { window: self.e, position: at, delta: None }));
    }
    fn leave(&mut self) {
        self.go(Vec2::splat(-10.0));
        self.window.set_cursor_position(None);
    }
    fn button(&mut self, state: ButtonState) {
        let m = MouseButtonInput { button: MouseButton::Left, state, window: self.e };
        self.all.write(WindowEvent::MouseButtonInput(m));
        self.buttons.write(m);
    }
}

#[allow(clippy::too_many_arguments)]
fn read(
    mut h: ResMut<Hands>,
    touches: Res<Touches>,
    scale: Res<UiScale>,
    time: Res<Time<Real>>,
    (phase, mut screen, s): (Res<State<Phase>>, ResMut<Screen>, Option<Res<Session>>),
    window: Single<(Entity, &mut Window)>,
    (pads, cells, goal): (Query<(&Shown, &ComputedNode, &UiGlobalTransform)>, Query<(&Cell, &ComputedNode, &UiGlobalTransform)>, Query<(&ComputedNode, &UiGlobalTransform), With<Goal>>),
    mut lists: Query<(Entity, &mut ScrollPosition, &ComputedNode, &UiGlobalTransform, &InheritedVisibility), With<Scroll>>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    mut motion: ResMut<AccumulatedMouseMotion>,
    (mut all, mut buttons, mut wheel): (MessageWriter<WindowEvent>, MessageWriter<MouseButtonInput>, MessageWriter<MouseWheel>),
    mut typed: MessageReader<KeyboardInput>,
    mut was: Local<Option<(Phase, Screen, bool)>>,
) {
    let (e, mut window) = window.into_inner();
    // Системной мыши на телефоне нет: окно не должно пытаться передвинуть её вслед за пальцем.
    let window = window.bypass_change_detection();
    let dots = window.scale_factor();
    let mut m = Mouse { e, window, all: &mut all, buttons: &mut buttons };
    let (h, dt) = (&mut *h, time.delta_secs());
    let view = s.as_ref().map(|s| s.now());
    let play = *phase.get() == Phase::Play && *screen == Screen::Game && view.is_some_and(|v| v.summary.is_none());
    let asleep = play && view.is_some_and(|v| v.me.asleep);
    let mut want: Vec<KeyCode> = vec![];

    // Кнопка «Назад» телефона.
    if typed.read().any(|k| k.state == ButtonState::Pressed && matches!(k.logical_key, Key::BrowserBack | Key::GoBack)) {
        want.push(KeyCode::Escape);
    }
    // Экран сменился под пальцами: старые касания к новому не относятся.
    let now = (*phase.get(), *screen, play);
    if was.replace(now).is_some_and(|w| w != now) {
        if h.fingers.iter().any(|f| f.role.mouse()) {
            m.button(ButtonState::Released);
            h.away = 2;
        }
        h.list = None;
        h.fingers.iter_mut().for_each(|f| f.role = Role::Spent);
        if *phase.get() != Phase::Play {
            h.flips.clear();
        }
    }
    // Поднятые пальцы. Быстрое касание успевает прожить один кадр.
    for f in h.fingers.extract_if(.., |f| touches.get_pressed(f.id).is_none()) {
        if f.role.mouse() {
            m.button(ButtonState::Released);
            h.away = 2;
        }
    }
    if h.away > 0 && !h.fingers.iter().any(|f| f.role.mouse()) {
        h.away -= 1;
        if h.away == 0 {
            m.leave();
        }
    }
    // Где палец был в прошлом кадре и где сейчас.
    let (mut turn, mut pulled) = (Vec2::ZERO, None);
    for f in &mut h.fingers {
        let to = touches.get_pressed(f.id).map_or(f.at, |t| t.position());
        let by = to - f.at;
        (f.at, f.time) = (to, f.time + dt);
        match f.role {
            // Прицел можно вести, не отпуская удара.
            Role::Look => turn += by,
            Role::Pad(k) if PADS[k].act == Act::Strike => turn += by,
            Role::Mouse if by != Vec2::ZERO => {
                let far = f.at - f.from;
                if far.length() > SLACK * scale.0 {
                    let list = lists.iter().find(|l| l.4.get() && !l.2.is_empty() && l.2.contains_point(*l.3, f.from * dots) && l.2.content_size().y > l.2.size().y + 1.0).map(|l| l.0);
                    f.role = moved(*screen, far, f.time, list.is_some());
                    if f.role != Role::Drag {
                        // Нажатие отменяется: курсор уходит раньше, чем отпускают кнопку.
                        m.leave();
                        m.button(ButtonState::Released);
                    }
                    if f.role == Role::Scroll {
                        h.list = list.map(|l| (l, 0.0));
                    }
                }
                if f.role.mouse() {
                    m.go(to);
                }
            }
            Role::Drag if by != Vec2::ZERO => m.go(to),
            Role::Scroll => pulled = Some(by.y / scale.0),
            _ => {}
        }
    }
    // Список едет за пальцем, а отпущенный докатывается сам. Края ставит `ui::wheel`.
    if let Some((e, speed)) = &mut h.list {
        let by = pulled.unwrap_or(*speed * dt);
        *speed = match pulled {
            Some(by) if dt > 0.0 => *speed + (by / dt - *speed) * 0.4,
            Some(_) => *speed,
            None => *speed * (-BRAKE * dt).exp(),
        };
        match lists.get_mut(*e) {
            Ok(mut l) if pulled.is_some() || speed.abs() > 20.0 => l.1.y -= by,
            _ => h.list = None,
        }
    }
    // Новые касания.
    for t in touches.iter_just_pressed() {
        let at = t.start_position();
        let on = |n: &ComputedNode, g: &UiGlobalTransform| !n.is_empty() && n.contains_point(*g, at * dots);
        let pad = pads.iter().find(|p| on(p.1, p.2)).map(|p| p.0.0);
        let cell = cells.iter().find(|c| on(c.1, c.2)).map(|c| c.0.0);
        let first = !h.fingers.iter().any(|f| f.role.mouse() || matches!(f.role, Role::Scroll | Role::Pinch));
        let role = match (pad, cell) {
            _ if asleep => {
                // Лежащего поднимает то же, что и действие.
                want.push(KeyCode::KeyE);
                Role::Spent
            }
            (Some(k), _) => {
                if let Act::Flip(key) = PADS[k].act {
                    // Сидят или лежат, но не вместе.
                    let had = h.flips.contains(&key);
                    h.flips = if had { vec![] } else { vec![key] };
                }
                if PADS[k].act == Act::Sleep {
                    // Кадр на закрытие сумки, кадр на то, чтобы партия снова слушала клавиши.
                    (*screen, h.sleep) = (Screen::Game, 4);
                }
                Role::Pad(k)
            }
            (_, Some(k)) if play => Role::Cell(k),
            // Строка цели сама и есть кнопка списка.
            _ if play && goal.iter().any(|g| on(g.0, g.1)) => {
                want.push(KeyCode::KeyL);
                Role::Spent
            }
            _ if play && at.x < m.window.width() * 0.42 && !h.fingers.iter().any(|f| f.role == Role::Stick) => Role::Stick,
            _ if play => Role::Look,
            _ if first => {
                h.list = None;
                m.go(at);
                m.button(ButtonState::Pressed);
                Role::Mouse
            }
            _ if *screen == Screen::Map => Role::Pinch,
            _ => Role::Spent,
        };
        // Нажатие ряда — одно на касание.
        match role {
            Role::Cell(6) => mouse.press(MouseButton::Right),
            Role::Cell(k) => want.push(DIGITS[k]),
            _ => {}
        }
        h.fingers.push(Finger { id: t.id(), role, from: at, at, time: 0.0 });
    }
    if !h.fingers.iter().any(|f| f.role == Role::Cell(6)) && mouse.pressed(MouseButton::Right) {
        mouse.release(MouseButton::Right);
    }

    // Два пальца на карте: середина стоит под мышью, расстояние меняет масштаб.
    let pair = h.fingers.iter().find(|f| f.role == Role::Pinch).and_then(|b| Some((h.fingers.iter().find(|f| f.role.mouse())?.at, b.at)));
    if let Some((a, b)) = pair {
        let wide = a.distance(b).max(1.0);
        match h.wide {
            None => m.button(ButtonState::Released),
            Some(old) if old != wide => {
                wheel.write(MouseWheel { unit: MouseScrollUnit::Line, x: 0.0, y: (wide / old).ln() / crate::map::NOTCH.ln(), window: e, phase: TouchPhase::Moved });
            }
            _ => {}
        }
        h.wide = Some(wide);
        m.go((a + b) / 2.0);
    } else {
        h.wide = None;
    }

    // Клавиши под пальцами.
    let held = |act: Act| h.fingers.iter().any(|f| matches!(f.role, Role::Pad(k) if PADS[k].act == act));
    for p in &PADS {
        if let Act::Key(k) = p.act
            && held(p.act)
        {
            want.push(k);
        }
    }
    if h.sleep > 0 {
        h.sleep -= 1;
        if h.sleep == 0 {
            want.push(KeyCode::KeyZ);
        }
    }
    let strike = held(Act::Strike);
    if play {
        want.extend(&h.flips);
        if h.fingers.iter().any(|f| f.role == Role::Stick && pull((f.at - f.from) / scale.0).1) {
            want.push(KeyCode::ShiftLeft);
        }
        motion.delta += turn / scale.0 * LOOK;
    }
    h.keys.iter().filter(|k| !want.contains(k)).for_each(|k| keys.release(*k));
    want.iter().for_each(|k| keys.press(*k));
    h.keys = want;
    if strike {
        mouse.press(MouseButton::Left);
    } else if h.strike {
        mouse.release(MouseButton::Left);
    }
    h.strike = strike;
}

/// Рычаг двигает плавно, поэтому идёт мимо клавиш.
fn lean(h: Res<Hands>, scale: Res<UiScale>, mut c: ResMut<Controls>) {
    if let Some(f) = h.fingers.iter().find(|f| f.role == Role::Stick) {
        c.lean(pull((f.at - f.from) / scale.0).0.to_array());
    }
}

fn setup(mut commands: Commands, f: Res<Fonts>) {
    let root = commands.spawn((Inset, full(), Pickable::IGNORE, FocusPolicy::Pass)).id();
    for (k, p) in PADS.iter().enumerate() {
        let (edge, w) = (px(p.at.1), if p.when.play() { 2 } else { 30 });
        let node = Node {
            position_type: PositionType::Absolute,
            right: px(p.at.0),
            top: if p.top { edge } else { auto() },
            bottom: if p.top { auto() } else { edge },
            width: px(p.size.0),
            height: px(p.size.1),
            border: UiRect::all(px(2)),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            display: Display::None,
            ..default()
        };
        let size = if p.act == Act::Strike { 40.0 } else { 28.0 };
        commands.spawn((ChildOf(root), Shown(k), Pickable::IGNORE, FocusPolicy::Pass, node, GlobalZIndex(w), BorderColor::all(DIM), BackgroundColor(Color::NONE))).with_child((Pickable::IGNORE, stencil(&f, p.label, size, 500, BONE), shade()));
    }
    let ring = |size: f32| Node { position_type: PositionType::Absolute, width: px(size), height: px(size), border: UiRect::all(px(2)), border_radius: BorderRadius::MAX, display: Display::None, ..default() };
    commands.spawn((Base, Pickable::IGNORE, FocusPolicy::Pass, ring(STICK * 2.0), GlobalZIndex(2), BorderColor::all(BONE.with_alpha(0.45))));
    commands.spawn((Knob, Pickable::IGNORE, FocusPolicy::Pass, ring(KNOB * 2.0), GlobalZIndex(2), BorderColor::all(BONE.with_alpha(0.8)), BackgroundColor(INK.with_alpha(0.4))));
}

/// Кнопки, которые сейчас к месту, и рычаг под пальцем.
#[allow(clippy::type_complexity)]
fn draw(
    h: Res<Hands>,
    scale: Res<UiScale>,
    (window, safe): (Single<&Window>, Res<Safe>),
    (phase, screen, s, menu): (Res<State<Phase>>, Res<Screen>, Option<Res<Session>>, Res<Menu>),
    mut pads: Query<(&Shown, &mut Node, &mut BorderColor, &mut BackgroundColor), (Without<Base>, Without<Knob>)>,
    mut base: Single<&mut Node, (With<Base>, Without<Knob>)>,
    mut knob: Single<&mut Node, (With<Knob>, Without<Base>)>,
) {
    let view = s.as_ref().map(|s| s.now()).filter(|v| *phase.get() == Phase::Play && v.summary.is_none());
    let play = *screen == Screen::Game && view.is_some_and(|v| !v.me.asleep);
    let open = |all: &[Screen]| view.is_some_and(|v| !v.me.asleep) && all.contains(&screen);
    for (p, mut n, mut line, mut back) in &mut pads {
        let pad = &PADS[p.0];
        let on = match pad.when {
            When::Sheet => open(&[Screen::Bag, Screen::Journal, Screen::Map, Screen::Letter, Screen::List]),
            When::Bag => open(&[Screen::Bag]),
            When::Page => open(&[Screen::Help, Screen::Settings]) || *phase.get() == Phase::Menu && menu.page != Page::Home,
            When::Loading => *phase.get() == Phase::Loading,
            // Погибший смотрит карту и ставит паузу.
            _ if view.is_some_and(|v| v.me.down) => play && matches!(pad.act, Act::Key(KeyCode::Escape | KeyCode::KeyM)),
            When::Always => play,
            When::Gun => play && view.is_some_and(|v| v.me.ammo.is_some()),
            When::Board => play && view.is_some_and(|v| v.me.boards && v.me.hint.as_ref().is_some_and(|h| h.contains("B: "))),
            When::Charge => play && view.is_some_and(|v| v.traps.iter().any(|t| t.0 == sim::Item::Charge)),
        };
        show(&mut n, on);
        let held = h.fingers.iter().any(|f| f.role == Role::Pad(p.0));
        let flipped = matches!(pad.act, Act::Flip(k) if h.flips.contains(&k));
        line.set_if_neq(BorderColor::all(if flipped { RUST } else if held { BONE } else { BONE.with_alpha(0.45) }));
        back.set_if_neq(BackgroundColor(INK.with_alpha(if held { 0.8 } else { 0.4 })));
    }
    // Без пальца рычаг стоит там, где его удобно взять.
    let grip = h.fingers.iter().find(|f| f.role == Role::Stick);
    let mid = grip.map_or(Vec2::new(safe.0[0] / scale.0 + 210.0, window.height() / scale.0 - 200.0), |f| f.from / scale.0);
    let tip = mid + grip.map_or(Vec2::ZERO, |f| ((f.at - f.from) / scale.0).clamp_length_max(STICK * RUN));
    let alive = play && view.is_some_and(|v| !v.me.down);
    for (mut n, at, r) in [(base.reborrow(), mid, STICK), (knob.reborrow(), tip, KNOB)] {
        show(&mut n, alive);
        let (left, top) = (px((at.x - r).round()), px((at.y - r).round()));
        if n.left != left || n.top != top {
            (n.left, n.top) = (left, top);
        }
    }
}

/// Папка, куда пишет `Game.java`.
fn mail() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(PathBuf::from).filter(|_| cfg!(target_os = "android"))
}
/// Числа выреза из файла: слева, сверху, справа, снизу, точки экрана.
fn edges(s: &str) -> Option<[f32; 4]> {
    s.split_whitespace().map(|v| v.parse().ok()).collect::<Option<Vec<f32>>>()?.try_into().ok()
}
/// Вырез переезжает, когда телефон переворачивают другим боком.
fn notch(time: Res<Time<Real>>, window: Single<&Window>, mut safe: ResMut<Safe>, mut wait: Local<f32>) {
    *wait -= time.delta_secs();
    if *wait > 0.0 {
        return;
    }
    *wait = 0.5;
    if let Some(e) = mail().and_then(|m| std::fs::read_to_string(m.join("insets.txt")).ok()).and_then(|s| edges(&s)) {
        safe.set_if_neq(Safe(e.map(|v| v / window.scale_factor())));
    }
}
/// Набранное на клавиатуре телефона, чего не передать нажатиями клавиш: русские буквы.
pub fn typed() -> Vec<String> {
    let Some(all) = mail().and_then(|m| std::fs::read_dir(m).ok()) else { return vec![] };
    let mut all: Vec<(u32, PathBuf)> = all.flatten().filter_map(|e| Some((e.file_name().to_str()?.strip_prefix("typed-")?.strip_suffix(".txt")?.parse().ok()?, e.path()))).collect();
    all.sort();
    all.iter()
        .filter_map(|(_, p)| {
            let s = std::fs::read_to_string(p).ok();
            _ = std::fs::remove_file(p);
            s
        })
        .collect()
}

/// `on` — играют пальцами. Иначе здесь ничего не работает и не рисуется. `left` — вырез слева, для снимков.
pub fn plugin(on: bool, left: f32) -> impl Fn(&mut App) {
    move |app| {
        app.world_mut().resource_mut::<Fonts>().touch = on;
        if !on {
            return;
        }
        app.insert_resource(Safe([left, 0.0, 0.0, 0.0]));
        app.init_resource::<Hands>().add_systems(Startup, setup).add_systems(Update, (notch, draw));
        if app.world().get_resource::<Shots>().is_none() {
            // Касания превращаются в мышь здесь, иначе каждое нажатие считалось бы дважды.
            app.insert_resource(PointerInputSettings { is_touch_enabled: false, is_mouse_enabled: true })
                .add_systems(PreUpdate, (read.after(InputSystems).before(crate::keys::listen), lean.after(crate::input::gather).before(crate::lobby::play)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stick_walks_and_runs() {
        assert_eq!(pull(Vec2::new(5.0, 5.0)), (Vec2::ZERO, false));
        let (go, run) = pull(Vec2::new(0.0, -STICK));
        assert!(!run && go.distance(Vec2::Y) < 1e-5);
        let (go, run) = pull(Vec2::new(STICK * 2.0, 0.0));
        assert!(run && go.distance(Vec2::X) < 1e-5);
        let half = pull(Vec2::new(STICK * 0.5, 0.0)).0.length();
        assert!(half > 0.3 && half < 0.6, "{half}");
    }

    /// Кнопки, которые видны вместе, не перекрывают друг друга и ряд быстрых клавиш, а на палец их хватает.
    #[test]
    fn pads_do_not_overlap() {
        let rect = |p: &Pad| {
            let low = if p.top { 720.0 - p.at.1 - p.size.1 } else { p.at.1 };
            Rect::new(p.at.0, low, p.at.0 + p.size.0, low + p.size.1)
        };
        for (k, a) in PADS.iter().enumerate() {
            assert!(rect(a).min.y > 20.0 + TAP && a.size.0.min(a.size.1) >= 84.0, "{}", a.label);
            let together = |b: &&Pad| a.when.play() == b.when.play() && (a.when.play() || matches!((a.when, b.when), (When::Sheet | When::Bag, When::Sheet | When::Bag)));
            for b in PADS[k + 1..].iter().filter(together) {
                assert!(rect(a).intersect(rect(b)).is_empty(), "{} и {}", a.label, b.label);
            }
        }
    }

    /// Вбок вещь тянут, вверх и вниз листают, а подержав, тянут куда угодно. Короткую сумку листать некуда.
    #[test]
    fn finger_drags_or_scrolls() {
        let (side, down) = (Vec2::new(40.0, 10.0), Vec2::new(5.0, 40.0));
        assert_eq!([moved(Screen::Bag, side, 0.1, true), moved(Screen::Bag, down, 0.1, true)], [Role::Drag, Role::Scroll]);
        assert_eq!([moved(Screen::Bag, down, 0.5, true), moved(Screen::Bag, down, 0.1, false)], [Role::Drag; 2]);
        assert_eq!([moved(Screen::Map, down, 0.1, false), moved(Screen::Settings, side, 0.1, true), moved(Screen::Pause, down, 0.1, false)], [Role::Drag, Role::Scroll, Role::Spent]);
    }

    #[test]
    fn notch_is_read() {
        assert_eq!(edges("96 0 0 12"), Some([96.0, 0.0, 0.0, 12.0]));
        assert_eq!((edges("96 0"), edges("")), (None, None));
    }

    /// Описания вещей и сообщения партии под пальцы не называют клавиш.
    #[test]
    fn words_name_buttons() {
        let r = sim::Rules::standard();
        let all = sim::ALL_ITEMS.map(|i| crate::about::about(i, &r)).into_iter().chain(["Нашли записку. J: читать".into()]);
        for s in all.map(|s| say(&s)) {
            let keys = s.split(|c: char| !c.is_alphanumeric()).any(|w| matches!(w, "E" | "B" | "R" | "T" | "G" | "J" | "M" | "F" | "Z" | "Tab" | "Esc" | "ЛКМ" | "ПКМ"));
            assert!(!keys, "{s}");
        }
    }
}
