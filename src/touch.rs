//! Управление пальцами: рычаг слева, взгляд справа, кнопки поверх игры.
//!
//! В партии кнопки нажимают те же клавиши, что и клавиатура, а на экранах палец становится мышью. Поэтому сумка, карта
//! и меню слушают одно и то же на компьютере и на телефоне. Отличаются только макеты: `Fonts::touch`.
use crate::{
    Menu, Phase,
    belt::{Grip, QUICK},
    hud::Cell,
    icons::{Glyph, Icons},
    input::{Controls, DIGITS},
    keys::Action,
    list::Goal,
    menu::Page,
    session::{Me, Session, melee},
    settings::Settings,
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
        Action::Way => "Способ",
        Action::Reload => "Заряд",
        Action::Strike => "Удар",
        a => a.name(),
    }
}
/// Знак на кнопке с таким названием. Подсказки и страница управления показывают его же.
pub fn mark(name: &str) -> Option<Glyph> {
    Some(match name {
        "Удар" => Glyph::Fist,
        "Выстрел" => Glyph::Aim,
        "Прицел" => Glyph::Sight,
        "Действие" => Glyph::Hand,
        "Прыжок" => Glyph::Jump,
        "Сесть" => Glyph::Crouch,
        "Лечь" => Glyph::Prone,
        "Заряд" => Glyph::Reload,
        "Доска" => Glyph::Board,
        "Взрыв" => Glyph::Blast,
        "Фонарь" => Glyph::Lamp,
        "Сумка" => Glyph::Pack,
        "Карта" => Glyph::Chart,
        "Пауза" => Glyph::Pause,
        "Способ" => Glyph::Swap,
        _ => return None,
    })
}
/// Слова партии, где названа клавиша: под пальцы там кнопка.
pub fn say(s: &str) -> String {
    s.replace("J: читать", "Читать: «Сумка», «Записки»").replace("по кнопке T", "кнопкой «Взрыв»")
}

/// То же, что `input::HELP`, для телефона. Число строк чётное: они стоят в два столбца.
pub const HELP: [(&[&str], &str); 16] = [
    (&["Слева"], "Ведите пальцем: идти. Дальше от круга: бежать"),
    (&["Справа"], "Ведите пальцем: смотреть"),
    (&["Удар", "Выстрел"], "Не отпуская, можно вести прицел. Лук: держать и отпустить"),
    (&["Прицел"], "Поднять оружие к глазам: точнее, но идёте медленнее. Ещё раз: опустить"),
    (&["Действие"], "Открыть, взять. Держать: обыскать, взломать"),
    (&["Прыжок"], "Та же кнопка, когда рядом нечего открыть и взять: прыгнуть, перелезть, вверх по лестнице"),
    (&["Сесть"], "Хуже видно, шагов не слышно. Ещё раз: встать"),
    (&["Лечь"], "Держать ту же кнопку: ползти, видно хуже всего"),
    (&["Заряд"], "Нажмите на число патронов: перезарядить, убрать осечку"),
    (&["Доска", "Способ"], "Прибить доску. Открыть запертое другим способом"),
    (&["Взрыв"], "Взорвать свои заряды"),
    (&["Пауза"], "Сохранить, настройки, выйти"),
    (&["Внизу"], "Нажмите ячейку: вещь в руках. Ещё раз: съесть, выпить, бросить"),
    (&["Фонарь"], "Видно вам, видно и вас"),
    (&["Сумка"], "Вещи, раны, записки, сон. Вещь перетаскивают в другую ячейку, вниз в ряд или вправо: на землю и в мусор"),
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
    Strike,
    /// Есть что открыть или взять — действие, иначе прыжок. Что именно, решается, когда палец коснулся.
    Smart,
    /// Касание: пригнуться или встать. Держать: лечь.
    Pose,
    /// Касание поднимает оружие к глазам, ещё одно опускает.
    Aim,
    /// Закрыть сумку и лечь: пока экран открыт, партия клавиш не слышит.
    Sleep,
}
/// Когда кнопка нужна.
#[derive(Clone, Copy, PartialEq, Debug)]
enum When {
    Always,
    Gun,
    Board,
    /// Запертое берут не одним способом.
    Way,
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
        matches!(self, When::Always | When::Gun | When::Board | When::Way | When::Charge)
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
impl Pad {
    /// Знак без рамки: верхний ряд и патроны.
    fn bare(&self) -> bool {
        self.when.play() && (self.top || self.act == Act::Key(KeyCode::KeyR))
    }
    /// Место с поправкой на размер кнопок: справа, снизу или сверху, ширина и высота. Растут от угла, где лежит большой палец.
    fn place(&self, k: f32) -> [f32; 4] {
        let (at, size) = (self.at, self.size);
        if !self.when.play() || self.bare() {
            return [at.0, at.1, size.0, size.1];
        }
        [40.0 + (at.0 - 40.0) * k, 110.0 + (at.1 - 110.0) * k, size.0 * k, size.1 * k]
    }
}
/// Кнопка в верхнем ряду.
const fn upper(act: Act, label: &'static str, right: f32, width: f32, when: When) -> Pad {
    Pad { act, label, at: (right, 16.0), top: true, size: (width, 84.0), when }
}
/// Под большим пальцем три кнопки: удар, действие и поза. Редкое — в верхнем ряду, сон и записки — в сумке.
const PADS: [Pad; 17] = [
    pad(Act::Strike, "Удар", 40.0, 124.0, 172.0, When::Always),
    pad(Act::Smart, "Действие", 246.0, 110.0, 128.0, When::Always),
    pad(Act::Pose, "Сесть", 230.0, 246.0, 108.0, When::Always),
    Pad { act: Act::Key(KeyCode::KeyR), label: "Заряд", at: (24.0, 10.0), top: false, size: (212.0, 96.0), when: When::Gun },
    // Эти появляются, только когда для них есть дело.
    pad(Act::Aim, "Прицел", 24.0, 318.0, 108.0, When::Gun),
    pad(Act::Key(KeyCode::KeyB), "Доска", 140.0, 336.0, 108.0, When::Board),
    pad(Act::Key(KeyCode::KeyX), "Способ", 248.0, 384.0, 108.0, When::Way),
    pad(Act::Key(KeyCode::KeyT), "Взрыв", 352.0, 298.0, 108.0, When::Charge),
    upper(Act::Key(KeyCode::Escape), "Пауза", 20.0, 88.0, When::Always),
    upper(Act::Key(KeyCode::Tab), "Сумка", 116.0, 88.0, When::Always),
    upper(Act::Key(KeyCode::KeyM), "Карта", 212.0, 88.0, When::Always),
    upper(Act::Key(KeyCode::KeyF), "Фонарь", 308.0, 88.0, When::Always),
    upper(Act::Key(KeyCode::Escape), "Закрыть", 24.0, 190.0, When::Sheet),
    upper(Act::Key(KeyCode::KeyJ), "Записки", 230.0, 190.0, When::Bag),
    upper(Act::Sleep, "Спать", 436.0, 170.0, When::Bag),
    upper(Act::Key(KeyCode::Escape), "Назад", 24.0, 190.0, When::Page),
    upper(Act::Key(KeyCode::Escape), "Отменить", 24.0, 190.0, When::Loading),
];

#[derive(Component)]
struct Shown(usize);
/// Знак на кнопке: подложка с тенью или заливка.
#[derive(Component)]
struct Face(usize, bool);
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
    /// Палец на финальной сцене: пока его держат, это просьба её пропустить.
    Skip,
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
    /// На кнопке действия — клавиша, которую она держит, на кнопке позы — поза до касания.
    key: Option<KeyCode>,
}

#[derive(Resource, Default)]
struct Hands {
    fingers: Vec<Finger>,
    /// Клавиши, которые нажаты отсюда: чужие не отпускаем.
    keys: Vec<KeyCode>,
    strike: bool,
    /// Оружие у глаз: держится без пальца, пока не коснутся ещё раз.
    aim: bool,
    /// Пригнулись или легли: клавиша остаётся нажатой без пальца.
    pose: Option<KeyCode>,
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

/// Есть ли у клавиши действия дело: партия говорит о нём подсказкой.
/// Кто идёт вперёд на распахнутое окно, тот лезет на подоконник, а не закрывает створку.
fn deed(me: &Me, h: &Hands) -> bool {
    let ahead = h.fingers.iter().any(|f| f.role == Role::Stick && pull(f.at - f.from).0.y > 0.0);
    me.hint.as_ref().is_some_and(|t| t.contains("E: ") && !(ahead && t.starts_with("E: закрыть окно")))
}
/// Что нарисовано на кнопке сейчас.
fn face(p: &Pad, me: Option<&Me>, h: &Hands) -> Option<Glyph> {
    let finger = h.fingers.iter().find(|f| matches!(f.role, Role::Pad(k) if PADS[k].act == p.act)).and_then(|f| f.key);
    Some(match p.act {
        Act::Strike if me.is_some_and(|m| m.weapon.is_some_and(|w| !melee(w))) => Glyph::Aim,
        Act::Strike if me.is_some_and(|m| m.grip != Grip::Hit) => Glyph::Hand,
        // Пока палец держит действие, знак не меняется.
        Act::Smart => if finger.map_or(me.is_some_and(|m| deed(m, h)), |k| k == KeyCode::KeyE) { Glyph::Hand } else { Glyph::Jump },
        Act::Pose if h.pose == Some(KeyCode::KeyC) => Glyph::Prone,
        _ => mark(p.label)?,
    })
}
/// Поза после того, как палец пробыл на кнопке: `was` — до касания, `long` — его держали. Вторую половину решает отпускание.
fn pose(was: Option<KeyCode>, long: bool) -> Option<KeyCode> {
    match (was, long) {
        (_, true) => Some(KeyCode::KeyC),
        (None, false) => Some(KeyCode::ControlLeft),
        (Some(_), false) => None,
    }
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
    mut was: Local<Option<(Phase, Screen, bool, bool)>>,
) {
    let (e, mut window) = window.into_inner();
    // Системной мыши на телефоне нет: окно не должно пытаться передвинуть её вслед за пальцем.
    let window = window.bypass_change_detection();
    let dots = window.scale_factor();
    let mut m = Mouse { e, window, all: &mut all, buttons: &mut buttons };
    let (h, dt) = (&mut *h, time.delta_secs());
    let view = s.as_ref().map(|s| s.now());
    let play = *phase.get() == Phase::Play && *screen == Screen::Game && view.is_some_and(|v| v.summary.is_none());
    let flight = play && view.is_some_and(|v| v.flight.is_some());
    let asleep = play && view.is_some_and(|v| v.me.asleep);
    let mut want: Vec<KeyCode> = vec![];

    // Кнопка «Назад» телефона.
    if typed.read().any(|k| k.state == ButtonState::Pressed && matches!(k.logical_key, Key::BrowserBack | Key::GoBack)) {
        want.push(KeyCode::Escape);
    }
    // Экран сменился под пальцами: старые касания к новому не относятся.
    let now = (*phase.get(), *screen, play, flight);
    if was.replace(now).is_some_and(|w| w != now) {
        if h.fingers.iter().any(|f| f.role.mouse()) {
            m.button(ButtonState::Released);
            h.away = 2;
        }
        h.list = None;
        h.fingers.iter_mut().for_each(|f| f.role = Role::Spent);
        if *phase.get() != Phase::Play {
            h.pose = None;
        }
    }
    // Поднятые пальцы. Быстрое касание успевает прожить один кадр.
    for f in h.fingers.extract_if(.., |f| touches.get_pressed(f.id).is_none()) {
        if f.role.mouse() {
            m.button(ButtonState::Released);
            h.away = 2;
        }
        if matches!(f.role, Role::Pad(k) if PADS[k].act == Act::Pose) && f.time <= HOLD && f.key.is_some() {
            h.pose = pose(f.key, false);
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
            Role::Pad(k) if PADS[k].act == Act::Pose && f.time > HOLD && f.time - dt <= HOLD => h.pose = pose(f.key, true),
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
                        // Список без сдвига в этом же кадре считался бы отпущенным и тут же забывался.
                        pulled = Some(by.y / scale.0);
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
    let mut use_it = false;
    for t in touches.iter_just_pressed() {
        let at = t.start_position();
        let on = |n: &ComputedNode, g: &UiGlobalTransform| !n.is_empty() && n.contains_point(*g, at * dots);
        let pad = pads.iter().find(|p| on(p.1, p.2)).map(|p| p.0.0);
        // Пустая ячейка не кнопка: под ней рычаг и взгляд.
        let cell = cells.iter().find(|c| on(c.1, c.2)).map(|c| c.0.0).filter(|k| *k < QUICK && view.is_some_and(|v| v.me.quick[*k].is_some()));
        let first = !h.fingers.iter().any(|f| f.role.mouse() || matches!(f.role, Role::Scroll | Role::Pinch));
        let mut key = None;
        let role = match (pad, cell) {
            _ if flight => Role::Skip,
            _ if asleep => {
                // Лежащего поднимает то же, что и действие.
                want.push(KeyCode::KeyE);
                Role::Spent
            }
            (Some(k), _) => {
                match PADS[k].act {
                    Act::Smart => key = Some(if view.is_some_and(|v| deed(&v.me, h)) { KeyCode::KeyE } else { KeyCode::Space }),
                    Act::Pose => {
                        key = h.pose;
                        // Пригибаются сразу, а встают, когда ясно, что кнопку не держат.
                        h.pose = h.pose.or(pose(None, false));
                    }
                    Act::Aim => h.aim = !h.aim,
                    _ => {}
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
            // Выбранную ячейку нажимают ещё раз, чтобы съесть, выпить, применить или бросить.
            Role::Cell(k) if view.is_some_and(|v| v.me.hand as usize == k && v.me.grip != Grip::Hit) => use_it = true,
            Role::Cell(k) => want.push(DIGITS[k]),
            _ => {}
        }
        h.fingers.push(Finger { id: t.id(), role, from: at, at, time: 0.0, key });
    }
    // Оружие убрали или экран открыли: прицел сам опускается.
    h.aim &= play && view.is_some_and(|v| v.me.ammo.is_some() && !v.me.down);
    if h.aim != mouse.pressed(MouseButton::Right) {
        if h.aim { mouse.press(MouseButton::Right) } else { mouse.release(MouseButton::Right) }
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
    want.extend(h.fingers.iter().filter(|f| matches!(f.role, Role::Pad(k) if PADS[k].act == Act::Smart)).filter_map(|f| f.key));
    if h.fingers.iter().any(|f| f.role == Role::Skip) {
        want.push(KeyCode::KeyE);
    }
    if h.sleep > 0 {
        h.sleep -= 1;
        if h.sleep == 0 {
            want.push(KeyCode::KeyZ);
        }
    }
    let strike = held(Act::Strike) || use_it;
    if play {
        want.extend(h.pose);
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

fn setup(mut commands: Commands, f: Res<Fonts>, icons: Res<Icons>) {
    let root = commands.spawn((Inset, full(), Pickable::IGNORE, FocusPolicy::Pass)).id();
    for (k, p) in PADS.iter().enumerate() {
        let (edge, w, play) = (px(p.at.1), if p.when.play() { 2 } else { 30 }, p.when.play());
        let node = Node {
            position_type: PositionType::Absolute,
            right: px(p.at.0),
            top: if p.top { edge } else { auto() },
            bottom: if p.top { auto() } else { edge },
            width: px(p.size.0),
            height: px(p.size.1),
            border: if p.bare() { UiRect::ZERO } else { UiRect::all(px(2)) },
            border_radius: if play { BorderRadius::MAX } else { BorderRadius::ZERO },
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            display: Display::None,
            ..default()
        };
        let mut e = commands.spawn((ChildOf(root), Shown(k), Pickable::IGNORE, FocusPolicy::Pass, node, GlobalZIndex(w), BorderColor::all(DIM), BackgroundColor(Color::NONE)));
        match mark(p.label) {
            // Число патронов со своим знаком рисует `hud`.
            _ if p.act == Act::Key(KeyCode::KeyR) => {}
            Some(g) if play => {
                let (node, all) = glyph(if p.top { 50.0 } else { p.size.0 * 0.5 });
                e.with_children(|p| {
                    p.spawn((Face(k, false), Pickable::IGNORE, node, ImageNode::new(icons.base(g)))).with_child((Face(k, true), Pickable::IGNORE, Node { position_type: PositionType::Absolute, ..picture(all) }, ImageNode::new(icons.fill(g))));
                });
            }
            _ => _ = e.with_child((Pickable::IGNORE, stencil(&f, p.label, 28.0, 500, BONE), shade())),
        }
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
    (icons, set, c): (Res<Icons>, Res<Settings>, Res<Controls>),
    mut faces: Query<(&Face, &mut ImageNode, &mut Node), (Without<Shown>, Without<Base>, Without<Knob>)>,
    mut pads: Query<(&Shown, &mut Node, &mut BorderColor, &mut BackgroundColor), (Without<Base>, Without<Knob>)>,
    mut base: Single<&mut Node, (With<Base>, Without<Knob>)>,
    mut knob: Single<&mut Node, (With<Knob>, Without<Base>)>,
) {
    let view = s.as_ref().map(|s| s.now()).filter(|v| *phase.get() == Phase::Play && v.summary.is_none());
    // На финальной сцене кнопок нет: весь экран — просьба её пропустить.
    let play = *screen == Screen::Game && view.is_some_and(|v| !v.me.asleep && v.flight.is_none());
    let open = |all: &[Screen]| view.is_some_and(|v| !v.me.asleep) && all.contains(&screen);
    for (p, mut n, mut line, mut back) in &mut pads {
        let pad = &PADS[p.0];
        let on = match pad.when {
            When::Sheet => open(&[Screen::Bag, Screen::Journal, Screen::Map, Screen::Letter, Screen::List]),
            When::Bag => open(&[Screen::Bag]),
            When::Page => open(&[Screen::Help, Screen::Settings]) || *phase.get() == Phase::Play && *screen == Screen::Report || *phase.get() == Phase::Menu && menu.page != Page::Home,
            When::Loading => *phase.get() == Phase::Loading,
            // Погибший смотрит карту и ставит паузу.
            _ if view.is_some_and(|v| v.me.down) => play && matches!(pad.act, Act::Key(KeyCode::Escape | KeyCode::KeyM)),
            When::Always => play,
            When::Gun => play && view.is_some_and(|v| v.me.ammo.is_some()),
            When::Board => play && view.is_some_and(|v| crate::hud::boarding(&v.me)),
            When::Way => play && view.is_some_and(|v| v.me.hint.as_ref().is_some_and(|h| h.contains("X: "))),
            When::Charge => play && view.is_some_and(|v| v.traps.iter().any(|t| t.0 == sim::Item::Charge)),
        };
        show(&mut n, on);
        let held = h.fingers.iter().any(|f| f.role == Role::Pad(p.0));
        line.set_if_neq(BorderColor::all(if pad.act == Act::Pose && h.pose.is_some() || pad.act == Act::Aim && h.aim { RUST } else if held { BONE } else { BONE.with_alpha(0.6) }));
        back.set_if_neq(BackgroundColor(INK.with_alpha(if held { 0.8 } else if pad.bare() { 0.0 } else { 0.5 })));
        let [right, edge, wide, high] = pad.place(set.buttons()).map(px);
        if n.width != wide || n.right != right {
            (n.right, n.width, n.height) = (right, wide, high);
            *if pad.top { &mut n.top } else { &mut n.bottom } = edge;
        }
    }
    for (Face(k, solid), mut image, mut n) in &mut faces {
        let pad = &PADS[*k];
        let Some(g) = face(pad, view.map(|v| &v.me), &h) else { continue };
        let new = if *solid { icons.fill(g) } else { icons.base(g) };
        if image.image != new {
            image.image = new;
        }
        let on = pad.act == Act::Pose && h.pose.is_some() || pad.act == Act::Aim && h.aim || pad.act == Act::Key(KeyCode::KeyF) && c.light;
        let color = if !solid { Color::WHITE } else if on { RUST } else { BONE };
        if image.color != color {
            image.color = color;
        }
        if !pad.top {
            let (node, all) = glyph(pad.place(set.buttons())[2] * 0.5);
            if n.width != px(all) {
                (n.width, n.height) = (px(all), px(all));
                if !solid {
                    n.margin = node.margin;
                }
            }
        }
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
/// Положить текст в буфер обмена телефона. Ложь — это не телефон.
pub fn copy(s: &str) -> bool {
    post("copy", s)
}
/// Попросить, что в буфере обмена. Ответ заберёт `take_clip`.
pub fn ask_clip() -> bool {
    post("paste", "")
}
pub fn take_clip() -> Option<String> {
    let p = mail()?.join("clip.txt");
    let s = std::fs::read_to_string(&p).ok()?;
    _ = std::fs::remove_file(p);
    Some(s)
}
/// Положить отчёт об ошибке в «Загрузки»: внутренней папки игры на телефоне не видно. false — это не телефон.
pub fn share(p: &std::path::Path) -> bool {
    post("share", &p.display().to_string())
}
/// Письмо для `Game.java`. Появляется целиком: он узнаёт о нём по переименованию.
fn post(what: &str, s: &str) -> bool {
    let Some(m) = mail() else { return false };
    let draft = m.join(format!("{what}.ask.tmp"));
    std::fs::write(&draft, s).and_then(|()| std::fs::rename(&draft, m.join(format!("{what}.ask")))).is_ok()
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
        for size in [0.8, 1.0, 1.3] {
            let rect = |p: &Pad| {
                let [right, edge, wide, high] = p.place(size);
                let low = if p.top { 720.0 - edge - high } else { edge };
                Rect::new(right, low, right + wide, low + high)
            };
            // Быстрые клавиши стоят посередине, на самом узком экране до них от края 390 точек.
            let row = Rect::new(390.0, 0.0, 1050.0, 20.0 + TAP);
            let round = |p: &Pad| p.when.play() && !p.bare();
            let apart = |a: &Pad, b: &Pad| if round(a) && round(b) { rect(a).center().distance(rect(b).center()) >= (rect(a).width() + rect(b).width()) / 2.0 } else { rect(a).intersect(rect(b)).is_empty() };
            for (k, a) in PADS.iter().enumerate() {
                assert!(rect(a).intersect(row).is_empty() && rect(a).size().min_element() >= 84.0, "{} {size}", a.label);
                let together = |b: &&Pad| a.when.play() == b.when.play() && (a.when.play() || matches!((a.when, b.when), (When::Sheet | When::Bag, When::Sheet | When::Bag)));
                for b in PADS[k + 1..].iter().filter(together) {
                    assert!(apart(a, b), "{} и {} {size}", a.label, b.label);
                }
            }
        }
    }

    /// Касание пригибает и поднимает, а если держать, человек ложится из любой позы.
    #[test]
    fn one_button_for_poses() {
        assert_eq!(pose(None, false), Some(KeyCode::ControlLeft));
        assert_eq!([pose(Some(KeyCode::ControlLeft), false), pose(Some(KeyCode::KeyC), false)], [None; 2]);
        assert_eq!([pose(None, true), pose(Some(KeyCode::ControlLeft), true)], [Some(KeyCode::KeyC); 2]);
    }

    /// Настоящие касания доходят до клавиш партии: поза, прыжок и удар под одним большим пальцем.
    #[test]
    fn fingers_press_keys() {
        use bevy::input::{InputPlugin, touch::TouchInput};
        let mut app = App::new();
        app.add_plugins((bevy::state::app::StatesPlugin, InputPlugin)).insert_state(Phase::Play).init_resource::<Screen>().init_resource::<Hands>().init_resource::<UiScale>().init_resource::<Time<Real>>();
        app.add_message::<WindowEvent>().add_message::<CursorMoved>().add_systems(PreUpdate, read.after(InputSystems));
        app.insert_resource(Session::here(sim::Setup::new(3, &sim::Rules::standard())).expect("город").bare());
        let window = app.world_mut().spawn(Window { resolution: (1600, 720).into(), ..default() }).id();
        let spot = |label: &str| Vec2::new(1000.0 + 200.0 * PADS.iter().position(|p| p.label == label).unwrap() as f32, 400.0);
        for (k, p) in PADS.iter().enumerate().take(3) {
            app.world_mut().spawn((Shown(k), ComputedNode { size: Vec2::splat(100.0), ..default() }, UiGlobalTransform::from_translation(spot(p.label))));
        }
        let mut go = |label: &str, phase: Option<TouchPhase>, wait: f32| {
            if let Some(phase) = phase {
                app.world_mut().write_message(TouchInput { phase, position: spot(label), window, force: None, id: 7 });
            }
            app.world_mut().resource_mut::<Time<Real>>().update_with_duration(std::time::Duration::from_secs_f32(wait));
            app.update();
            let keys = app.world().resource::<ButtonInput<KeyCode>>();
            let held = [KeyCode::ControlLeft, KeyCode::KeyC, KeyCode::Space, KeyCode::KeyE].map(|k| keys.pressed(k));
            (held, app.world().resource::<ButtonInput<MouseButton>>().pressed(MouseButton::Left))
        };
        use TouchPhase::{Ended, Started};
        let (none, sit, lie, hop) = ([false; 4], [true, false, false, false], [false, true, false, false], [false, false, true, false]);
        assert_eq!(go("Сесть", None, 0.1).0, none);
        assert_eq!([go("Сесть", Some(Started), 0.02).0, go("Сесть", Some(Ended), 0.1).0, go("Сесть", None, 1.0).0], [sit; 3]);
        assert_eq!([go("Сесть", Some(Started), 0.02).0, go("Сесть", Some(Ended), 0.1).0], [sit, none]);
        go("Сесть", Some(Started), 0.02);
        assert_eq!([go("Сесть", None, 0.5).0, go("Сесть", Some(Ended), 0.1).0, go("Сесть", None, 1.0).0], [lie; 3]);
        assert_eq!([go("Сесть", Some(Started), 0.02).0, go("Сесть", Some(Ended), 0.1).0], [lie, none]);
        assert_eq!([go("Действие", Some(Started), 0.02).0, go("Действие", Some(Ended), 0.1).0], [hop, none]);
        assert_eq!([go("Удар", Some(Started), 0.02).1, go("Удар", Some(Ended), 0.1).1], [true, false]);
    }

    /// Длинный список едет за пальцем с первого же сдвига, в меню и на паузе.
    #[test]
    fn finger_scrolls_the_list() {
        use bevy::input::{InputPlugin, touch::TouchInput};
        for screen in [Screen::Game, Screen::Settings] {
            let mut app = App::new();
            app.add_plugins((bevy::state::app::StatesPlugin, InputPlugin)).insert_state(Phase::Menu).insert_resource(screen).init_resource::<Hands>().init_resource::<UiScale>().init_resource::<Time<Real>>();
            app.add_message::<WindowEvent>().add_message::<CursorMoved>().add_systems(PreUpdate, read.after(InputSystems));
            let window = app.world_mut().spawn(Window { resolution: (1600, 720).into(), ..default() }).id();
            let node = ComputedNode { size: Vec2::new(1000.0, 600.0), content_size: Vec2::new(1000.0, 1200.0), ..default() };
            let list = app.world_mut().spawn((Scroll, ScrollPosition::default(), node, UiGlobalTransform::from_translation(Vec2::new(600.0, 400.0)), InheritedVisibility::VISIBLE)).id();
            let mut go = |phase: TouchPhase, y: f32| {
                app.world_mut().write_message(TouchInput { phase, position: Vec2::new(300.0, y), window, force: None, id: 7 });
                app.world_mut().resource_mut::<Time<Real>>().update_with_duration(std::time::Duration::from_millis(16));
                app.update();
                app.world().get::<ScrollPosition>(list).unwrap().y
            };
            assert_eq!([go(TouchPhase::Started, 600.0), go(TouchPhase::Moved, 580.0), go(TouchPhase::Moved, 500.0)], [0.0, 20.0, 100.0], "{screen:?}");
            // Отпущенный докатывается дальше.
            assert!(go(TouchPhase::Ended, 500.0) > 100.0);
        }
    }

    /// Рядом с дверью кнопка открывает её, без дела прыгает. Начатый обыск знака не меняет.
    #[test]
    fn one_button_for_deed_and_jump() {
        let me = |h: Option<&str>| Me { hint: h.map(Into::into), ..default() };
        let smart = PADS.iter().position(|p| p.act == Act::Smart).unwrap();
        let mut h = Hands::default();
        assert_eq!(face(&PADS[smart], Some(&me(Some("Держите E: обыскать шкаф"))), &h), Some(Glyph::Hand));
        assert_eq!([None, Some("B: заколотить окно"), Some("Нужен ключ")].map(|s| face(&PADS[smart], Some(&me(s)), &h)), [Some(Glyph::Jump); 3]);
        // У распахнутого окна стоящий закрывает створку, а идущий вперёд запрыгивает на подоконник.
        let window = me(Some("E: закрыть окно.  B: заколотить"));
        assert_eq!(face(&PADS[smart], Some(&window), &h), Some(Glyph::Hand));
        h.fingers.push(Finger { id: 2, role: Role::Stick, from: Vec2::new(0.0, 80.0), at: Vec2::ZERO, time: 0.0, key: None });
        assert_eq!(face(&PADS[smart], Some(&window), &h), Some(Glyph::Jump));
        assert_eq!(face(&PADS[smart], Some(&me(Some("E: открыть дверь"))), &h), Some(Glyph::Hand));
        h.fingers.clear();
        h.fingers.push(Finger { id: 1, role: Role::Pad(smart), from: Vec2::ZERO, at: Vec2::ZERO, time: 0.0, key: Some(KeyCode::KeyE) });
        assert_eq!(face(&PADS[smart], Some(&me(None)), &h), Some(Glyph::Hand));
        assert!(PADS.iter().filter(|p| p.when.play()).all(|p| mark(p.label).is_some()));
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
            let keys = s.split(|c: char| !c.is_alphanumeric()).any(|w| matches!(w, "E" | "B" | "R" | "T" | "X" | "G" | "J" | "M" | "F" | "Z" | "Tab" | "Esc" | "ЛКМ" | "ПКМ"));
            assert!(!keys, "{s}");
        }
    }
}
