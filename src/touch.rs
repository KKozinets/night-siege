//! Управление пальцами: рычаг слева, взгляд справа, кнопки поверх игры.
//!
//! Остальная игра о пальцах не знает. В партии кнопки нажимают те же клавиши, что и клавиатура, а на экранах
//! палец становится мышью. Поэтому сумка, карта и меню работают без отдельного кода для телефона.
use crate::{
    Menu, Phase,
    hud::Cell,
    input::{Controls, DIGITS},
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

/// Играют пальцами: видны кнопки, а подсказки называют их, а не клавиши.
#[derive(Resource, Clone, Copy)]
pub struct On(pub bool);

/// Как кнопка на экране называется вместо клавиши.
pub fn name(key: &str) -> &str {
    match key {
        "E" => "Действие",
        "B" => "Доска",
        "R" => "Заряд",
        "Tab" => "Сумка",
        "ЛКМ" => "Удар",
        k => k,
    }
}

/// То же, что `input::HELP`, для телефона. Число строк чётное: они стоят в два столбца.
pub const HELP: [(&[&str], &str); 16] = [
    (&["Слева"], "Ведите пальцем: идти. Дальше от круга: бежать"),
    (&["Справа"], "Ведите пальцем: смотреть"),
    (&["Удар"], "Ударить, выстрелить. Лук: держать и отпустить"),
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
    (&["Сумка"], "Коснуться вещи: применить. Держать: прочитать"),
    (&["Карта"], "Двумя пальцами: ближе и дальше"),
    (&["Спать"], "Лечь спать. Во сне коснуться экрана: встать"),
];

/// Радиус рычага, точек макета. Дальше `RUN` радиусов — бег.
const STICK: f32 = 120.0;
const RUN: f32 = 1.35;
/// Ближе этой доли рычаг не двигает: палец никогда не стоит ровно.
const DEAD: f32 = 0.15;
/// Точек мыши на точку макета: полэкрана телефона поворачивают кругом назад.
const LOOK: f32 = 1.3;
/// Дальше этого касание на экране становится перетаскиванием или прокруткой.
const SLACK: f32 = 22.0;
/// Столько секунд держат вещь, чтобы прочитать о ней, а не применить.
const READ: f32 = 0.45;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Act {
    /// Клавиша нажата, пока палец на кнопке.
    Key(KeyCode),
    /// Касание включает, следующее выключает.
    Flip(KeyCode),
    Strike,
}
/// Когда кнопка нужна.
#[derive(Clone, Copy, PartialEq, Debug)]
enum When {
    Always,
    Gun,
    Board,
    Charge,
    /// Поверх открытого экрана и страниц меню.
    Sheet,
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
const fn upper(key: KeyCode, label: &'static str, right: f32, when: When) -> Pad {
    Pad { act: Act::Key(key), label, at: (right, 36.0), top: true, size: (150.0, 84.0), when }
}
const PADS: [Pad; 15] = [
    pad(Act::Strike, "Удар", 70.0, 180.0, 210.0, When::Always),
    pad(Act::Key(KeyCode::Space), "Прыжок", 70.0, 410.0, 150.0, When::Always),
    pad(Act::Key(KeyCode::KeyE), "Действие", 300.0, 180.0, 160.0, When::Always),
    pad(Act::Flip(KeyCode::ControlLeft), "Сесть", 240.0, 410.0, 150.0, When::Always),
    pad(Act::Flip(KeyCode::KeyC), "Лечь", 410.0, 410.0, 150.0, When::Always),
    pad(Act::Key(KeyCode::KeyR), "Заряд", 480.0, 180.0, 130.0, When::Gun),
    pad(Act::Key(KeyCode::KeyB), "Доска", 240.0, 580.0, 130.0, When::Board),
    pad(Act::Key(KeyCode::KeyT), "Взрыв", 70.0, 580.0, 130.0, When::Charge),
    upper(KeyCode::Escape, "Пауза", 40.0, When::Always),
    upper(KeyCode::KeyM, "Карта", 206.0, When::Always),
    upper(KeyCode::KeyJ, "Записки", 372.0, When::Always),
    upper(KeyCode::Tab, "Сумка", 538.0, When::Always),
    upper(KeyCode::KeyF, "Фонарь", 704.0, When::Always),
    upper(KeyCode::KeyZ, "Спать", 870.0, When::Always),
    upper(KeyCode::Escape, "Закрыть", 40.0, When::Sheet),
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
    /// Мышь на открытом экране.
    Mouse,
    Scroll,
    /// Второй палец на экране: вместе с первым меняет масштаб.
    Pinch,
    /// Палец остался с прошлого экрана и ничего не значит, пока его не поднимут.
    Spent,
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
    (phase, screen, s): (Res<State<Phase>>, Res<Screen>, Option<Res<Session>>),
    window: Single<(Entity, &mut Window)>,
    (pads, cells): (Query<(&Shown, &ComputedNode, &UiGlobalTransform)>, Query<(&Cell, &ComputedNode, &UiGlobalTransform)>),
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
        if h.fingers.iter().any(|f| f.role == Role::Mouse) {
            m.button(ButtonState::Released);
            h.away = 2;
        }
        h.fingers.iter_mut().for_each(|f| f.role = Role::Spent);
        if *phase.get() != Phase::Play {
            h.flips.clear();
        }
    }
    // Поднятые пальцы. Быстрое касание успевает прожить один кадр.
    for f in h.fingers.extract_if(.., |f| touches.get_pressed(f.id).is_none()) {
        if f.role == Role::Mouse {
            // Вещь держали, чтобы прочитать о ней: применять её не надо.
            if *screen == Screen::Bag && f.time > READ && f.at.distance(f.from) <= SLACK * scale.0 {
                m.window.set_cursor_position(None);
            }
            m.button(ButtonState::Released);
            h.away = 2;
        }
    }
    if h.away > 0 && !h.fingers.iter().any(|f| f.role == Role::Mouse) {
        h.away -= 1;
        if h.away == 0 {
            m.leave();
        }
    }
    // Где палец был в прошлом кадре и где сейчас.
    let mut turn = Vec2::ZERO;
    for f in &mut h.fingers {
        let to = touches.get_pressed(f.id).map_or(f.at, |t| t.position());
        let by = to - f.at;
        (f.at, f.time) = (to, f.time + dt);
        match f.role {
            // Прицел можно вести, не отпуская удара.
            Role::Look => turn += by,
            Role::Pad(k) if PADS[k].act == Act::Strike => turn += by,
            Role::Mouse if by != Vec2::ZERO => {
                if !matches!(*screen, Screen::Map | Screen::Bag) && f.at.distance(f.from) > SLACK * scale.0 {
                    f.role = Role::Scroll;
                    m.leave();
                    m.button(ButtonState::Released);
                } else {
                    m.go(to);
                }
            }
            Role::Scroll if by.y != 0.0 => {
                wheel.write(MouseWheel { unit: MouseScrollUnit::Pixel, x: 0.0, y: by.y / scale.0, window: e, phase: TouchPhase::Moved });
            }
            _ => {}
        }
    }
    // Новые касания.
    for t in touches.iter_just_pressed() {
        let at = t.start_position();
        let on = |n: &ComputedNode, g: &UiGlobalTransform| !n.is_empty() && n.contains_point(*g, at * dots);
        let pad = pads.iter().find(|p| on(p.1, p.2)).map(|p| p.0.0);
        let cell = cells.iter().find(|c| on(c.1, c.2)).map(|c| c.0.0);
        let first = !h.fingers.iter().any(|f| matches!(f.role, Role::Mouse | Role::Scroll | Role::Pinch));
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
                Role::Pad(k)
            }
            (_, Some(k)) if play => Role::Cell(k),
            _ if play && at.x < m.window.width() * 0.42 && !h.fingers.iter().any(|f| f.role == Role::Stick) => Role::Stick,
            _ if play => Role::Look,
            _ if first => {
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
    let pair = h.fingers.iter().find(|f| f.role == Role::Pinch).and_then(|b| Some((h.fingers.iter().find(|f| f.role == Role::Mouse)?.at, b.at)));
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
    for (k, p) in PADS.iter().enumerate() {
        let (edge, w) = (px(p.at.1), if p.when == When::Sheet { 30 } else { 2 });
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
        commands.spawn((Shown(k), Pickable::IGNORE, FocusPolicy::Pass, node, GlobalZIndex(w), BorderColor::all(DIM), BackgroundColor(Color::NONE))).with_child((Pickable::IGNORE, stencil(&f, p.label, size, 500, BONE), shade()));
    }
    let ring = |size: f32| Node { position_type: PositionType::Absolute, width: px(size), height: px(size), border: UiRect::all(px(2)), border_radius: BorderRadius::MAX, display: Display::None, ..default() };
    commands.spawn((Base, Pickable::IGNORE, FocusPolicy::Pass, ring(STICK * 2.0), GlobalZIndex(2), BorderColor::all(BONE.with_alpha(0.45))));
    commands.spawn((Knob, Pickable::IGNORE, FocusPolicy::Pass, ring(92.0), GlobalZIndex(2), BorderColor::all(BONE.with_alpha(0.8)), BackgroundColor(INK.with_alpha(0.4))));
}

/// Кнопки, которые сейчас к месту, и рычаг под пальцем.
#[allow(clippy::type_complexity)]
fn draw(
    h: Res<Hands>,
    scale: Res<UiScale>,
    window: Single<&Window>,
    (phase, screen, s, menu): (Res<State<Phase>>, Res<Screen>, Option<Res<Session>>, Res<Menu>),
    mut pads: Query<(&Shown, &mut Node, &mut BorderColor, &mut BackgroundColor), (Without<Base>, Without<Knob>)>,
    mut base: Single<&mut Node, (With<Base>, Without<Knob>)>,
    mut knob: Single<&mut Node, (With<Knob>, Without<Base>)>,
) {
    let view = s.as_ref().map(|s| s.now()).filter(|v| *phase.get() == Phase::Play && v.summary.is_none());
    let play = *screen == Screen::Game && view.is_some_and(|v| !v.me.asleep);
    let sheet = view.is_some() && *screen != Screen::Game || *phase.get() == Phase::Loading || *phase.get() == Phase::Menu && menu.page != Page::Home;
    for (p, mut n, mut line, mut back) in &mut pads {
        let pad = &PADS[p.0];
        let on = match pad.when {
            When::Sheet => sheet,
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
    let mid = grip.map_or(Vec2::new(300.0, window.height() / scale.0 - 340.0), |f| f.from / scale.0);
    let tip = mid + grip.map_or(Vec2::ZERO, |f| ((f.at - f.from) / scale.0).clamp_length_max(STICK * RUN));
    let alive = play && view.is_some_and(|v| !v.me.down);
    for (mut n, at, r) in [(base.reborrow(), mid, STICK), (knob.reborrow(), tip, 46.0)] {
        show(&mut n, alive);
        let (left, top) = (px((at.x - r).round()), px((at.y - r).round()));
        if n.left != left || n.top != top {
            (n.left, n.top) = (left, top);
        }
    }
}

/// `on` — играют пальцами. Иначе здесь ничего не работает и не рисуется.
pub fn plugin(on: bool) -> impl Fn(&mut App) {
    move |app| {
        app.insert_resource(On(on));
        if !on {
            return;
        }
        app.init_resource::<Hands>().add_systems(Startup, setup).add_systems(Update, draw);
        if app.world().get_resource::<Shots>().is_none() {
            // Касания превращаются в мышь здесь, иначе каждое нажатие считалось бы дважды.
            app.insert_resource(PointerInputSettings { is_touch_enabled: false, is_mouse_enabled: true })
                .add_systems(PreUpdate, (read.after(InputSystems).before(crate::capture), lean.after(crate::input::gather).before(crate::lobby::play)));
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

    /// Кнопки, которые видны вместе, не перекрывают друг друга и ряд быстрых клавиш.
    #[test]
    fn pads_do_not_overlap() {
        let rect = |p: &Pad| {
            let low = if p.top { 1080.0 - p.at.1 - p.size.1 } else { p.at.1 };
            Rect::new(p.at.0, low, p.at.0 + p.size.0, low + p.size.1)
        };
        for (k, a) in PADS.iter().enumerate() {
            assert!(rect(a).min.y > 160.0, "{}", a.label);
            for b in PADS[k + 1..].iter().filter(|b| b.when != When::Sheet) {
                assert!(rect(a).intersect(rect(b)).is_empty(), "{} и {}", a.label, b.label);
            }
        }
    }
}
