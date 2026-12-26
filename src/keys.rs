//! Какая клавиша что делает. Игра спрашивает не клавишу, а действие: `ButtonInput<Action>`.
//!
//! Каждый кадр `translate` переводит нажатия клавиатуры и мыши в действия по выбору игрока из `Settings::keys`.
//! Меняют клавиши на странице «Управление»: щелчок по клавише, затем новая. Клавиша, которая уже занята, переходит
//! к новому действию, а прежнему достаётся освободившаяся: двух одинаковых и действий без клавиши не бывает.
//! Под пальцами клавиши всегда обычные: их нажимают кнопки на экране, см. `touch`.
use lang::{Word::{self, Same, Of}, key, t};
use crate::{
    Phase,
    input::Captured,
    menu::{Menu, Page},
    belt::QUICK,
    session::Session,
    settings::Settings,
    ui::*,
};
use bevy::{input::InputSystems, picking::hover::Hovered, prelude::*, ui::UiSystems, ui_widgets::Button};

/// Что можно назначить на клавишу.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Action {
    Ahead,
    Left,
    Back,
    Right,
    Run,
    Crouch,
    Crawl,
    Jump,
    Use,
    Board,
    Way,
    Light,
    Sleep,
    Look,
    Strike,
    Aim,
    Throw,
    Reload,
    Blast,
    Slot1,
    Slot2,
    Slot3,
    Slot4,
    Slot5,
    Slot6,
    Slot7,
    Slot8,
    Slot9,
    Bag,
    Drop,
    Journal,
    Map,
    List,
}
use Action::*;

/// Клавиши ячеек нижнего ряда по порядку.
pub const SLOTS: [Action; QUICK] = [Slot1, Slot2, Slot3, Slot4, Slot5, Slot6, Slot7, Slot8, Slot9];

/// Клавиша или кнопка мыши.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Bind {
    Key(KeyCode),
    Mouse(MouseButton),
}
use Bind::{Key, Mouse};

const N: usize = List as usize + 1;
/// Действия по порядку перечисления: имя в файле, название для игрока, обычная клавиша.
const ALL: [(Action, &str, lang::Key, Bind); N] = [
    (Ahead, "ahead", key!("act.ahead"), Key(KeyCode::KeyW)),
    (Left, "left", key!("act.left"), Key(KeyCode::KeyA)),
    (Back, "back", key!("act.back"), Key(KeyCode::KeyS)),
    (Right, "right", key!("act.right"), Key(KeyCode::KeyD)),
    (Run, "run", key!("act.run"), Key(KeyCode::ShiftLeft)),
    (Crouch, "crouch", key!("act.crouch"), Key(KeyCode::ControlLeft)),
    (Crawl, "crawl", key!("act.crawl"), Key(KeyCode::KeyC)),
    (Jump, "jump", key!("act.jump"), Key(KeyCode::Space)),
    (Use, "use", key!("act.use"), Key(KeyCode::KeyE)),
    (Board, "board", key!("act.board"), Key(KeyCode::KeyB)),
    (Way, "way", key!("act.way"), Key(KeyCode::KeyX)),
    (Light, "light", key!("act.light"), Key(KeyCode::KeyF)),
    (Sleep, "sleep", key!("act.sleep"), Key(KeyCode::KeyZ)),
    (Look, "look", key!("act.look"), Key(KeyCode::KeyQ)),
    (Strike, "strike", key!("act.strike"), Mouse(MouseButton::Left)),
    (Aim, "aim", key!("act.aim"), Mouse(MouseButton::Right)),
    (Throw, "throw", key!("act.throw"), Key(KeyCode::KeyV)),
    (Reload, "reload", key!("act.reload"), Key(KeyCode::KeyR)),
    (Blast, "blast", key!("act.blast"), Key(KeyCode::KeyT)),
    (Slot1, "slot1", key!("act.slot1"), Key(KeyCode::Digit1)),
    (Slot2, "slot2", key!("act.slot2"), Key(KeyCode::Digit2)),
    (Slot3, "slot3", key!("act.slot3"), Key(KeyCode::Digit3)),
    (Slot4, "slot4", key!("act.slot4"), Key(KeyCode::Digit4)),
    (Slot5, "slot5", key!("act.slot5"), Key(KeyCode::Digit5)),
    (Slot6, "slot6", key!("act.slot6"), Key(KeyCode::Digit6)),
    (Slot7, "slot7", key!("act.slot7"), Key(KeyCode::Digit7)),
    (Slot8, "slot8", key!("act.slot8"), Key(KeyCode::Digit8)),
    (Slot9, "slot9", key!("act.slot9"), Key(KeyCode::Digit9)),
    (Bag, "bag", key!("act.bag"), Key(KeyCode::Tab)),
    (Drop, "drop", key!("act.drop"), Key(KeyCode::KeyG)),
    (Journal, "journal", key!("act.journal"), Key(KeyCode::KeyJ)),
    (Map, "map", key!("act.map"), Key(KeyCode::KeyM)),
    (List, "list", key!("act.list"), Key(KeyCode::KeyL)),
];

impl Action {
    /// Название для игрока.
    pub fn name(self) -> &'static str {
        ALL[self as usize].2.text()
    }
}

/// Всё, что можно назначить, и как это подписать. Esc всегда закрывает и ставит паузу, Alt и Win забирает Windows.
const BINDS: [(Bind, Word); 87] = {
    use KeyCode::*;
    [
        (Key(KeyA), Same("A")),
        (Key(KeyB), Same("B")),
        (Key(KeyC), Same("C")),
        (Key(KeyD), Same("D")),
        (Key(KeyE), Same("E")),
        (Key(KeyF), Same("F")),
        (Key(KeyG), Same("G")),
        (Key(KeyH), Same("H")),
        (Key(KeyI), Same("I")),
        (Key(KeyJ), Same("J")),
        (Key(KeyK), Same("K")),
        (Key(KeyL), Same("L")),
        (Key(KeyM), Same("M")),
        (Key(KeyN), Same("N")),
        (Key(KeyO), Same("O")),
        (Key(KeyP), Same("P")),
        (Key(KeyQ), Same("Q")),
        (Key(KeyR), Same("R")),
        (Key(KeyS), Same("S")),
        (Key(KeyT), Same("T")),
        (Key(KeyU), Same("U")),
        (Key(KeyV), Same("V")),
        (Key(KeyW), Same("W")),
        (Key(KeyX), Same("X")),
        (Key(KeyY), Same("Y")),
        (Key(KeyZ), Same("Z")),
        (Key(Digit0), Same("0")),
        (Key(Digit1), Same("1")),
        (Key(Digit2), Same("2")),
        (Key(Digit3), Same("3")),
        (Key(Digit4), Same("4")),
        (Key(Digit5), Same("5")),
        (Key(Digit6), Same("6")),
        (Key(Digit7), Same("7")),
        (Key(Digit8), Same("8")),
        (Key(Digit9), Same("9")),
        (Key(Space), Of(key!("key.space"))),
        (Key(Tab), Same("Tab")),
        (Key(Enter), Same("Enter")),
        (Key(Backspace), Same("Backspace")),
        (Key(CapsLock), Same("Caps")),
        (Key(ShiftLeft), Same("Shift")),
        (Key(ShiftRight), Of(key!("key.right_shift"))),
        (Key(ControlLeft), Same("Ctrl")),
        (Key(ControlRight), Of(key!("key.right_ctrl"))),
        (Key(ArrowUp), Of(key!("key.up"))),
        (Key(ArrowDown), Of(key!("key.down"))),
        (Key(ArrowLeft), Of(key!("key.left"))),
        (Key(ArrowRight), Of(key!("key.right"))),
        (Key(Insert), Same("Ins")),
        (Key(Delete), Same("Del")),
        (Key(Home), Same("Home")),
        (Key(End), Same("End")),
        (Key(PageUp), Same("PgUp")),
        (Key(PageDown), Same("PgDn")),
        (Key(Backquote), Same("`")),
        (Key(Minus), Same("-")),
        (Key(Equal), Same("=")),
        (Key(BracketLeft), Same("[")),
        (Key(BracketRight), Same("]")),
        (Key(Backslash), Same("\\")),
        (Key(Semicolon), Same(";")),
        (Key(Quote), Same("'")),
        (Key(Comma), Same(",")),
        (Key(Period), Same(".")),
        (Key(Slash), Same("/")),
        (Key(Numpad0), Same("Num 0")),
        (Key(Numpad1), Same("Num 1")),
        (Key(Numpad2), Same("Num 2")),
        (Key(Numpad3), Same("Num 3")),
        (Key(Numpad4), Same("Num 4")),
        (Key(Numpad5), Same("Num 5")),
        (Key(Numpad6), Same("Num 6")),
        (Key(Numpad7), Same("Num 7")),
        (Key(Numpad8), Same("Num 8")),
        (Key(Numpad9), Same("Num 9")),
        (Key(NumpadAdd), Same("Num +")),
        (Key(NumpadSubtract), Same("Num -")),
        (Key(NumpadMultiply), Same("Num *")),
        (Key(NumpadDivide), Same("Num /")),
        (Key(NumpadDecimal), Same("Num .")),
        (Key(NumpadEnter), Same("Num Enter")),
        (Mouse(MouseButton::Left), Of(key!("ui.lmb"))),
        (Mouse(MouseButton::Right), Of(key!("ui.rmb"))),
        (Mouse(MouseButton::Middle), Of(key!("ui.mmb"))),
        (Mouse(MouseButton::Back), Of(key!("key.mouse_4"))),
        (Mouse(MouseButton::Forward), Of(key!("key.mouse_5"))),
    ]
};

impl Bind {
    pub fn name(self) -> &'static str {
        BINDS.iter().find(|b| b.0 == self).map_or("", |b| b.1.text())
    }
    /// Имя в файле.
    fn code(self) -> String {
        match self {
            Key(k) => format!("{k:?}"),
            Mouse(b) => format!("Mouse{b:?}"),
        }
    }
    /// Кнопки, которыми щёлкают по меню.
    pub fn clicks(self) -> bool {
        matches!(self, Mouse(MouseButton::Left | MouseButton::Right))
    }
    fn pressed(self, keys: &ButtonInput<KeyCode>, mouse: &ButtonInput<MouseButton>) -> bool {
        match self {
            Key(k) => keys.pressed(k),
            Mouse(b) => mouse.pressed(b),
        }
    }
    fn just_pressed(self, keys: &ButtonInput<KeyCode>, mouse: &ButtonInput<MouseButton>) -> bool {
        match self {
            Key(k) => keys.just_pressed(k),
            Mouse(b) => mouse.just_pressed(b),
        }
    }
    fn just_released(self, keys: &ButtonInput<KeyCode>, mouse: &ButtonInput<MouseButton>) -> bool {
        match self {
            Key(k) => keys.just_released(k),
            Mouse(b) => mouse.just_released(b),
        }
    }
}

/// Клавиша каждого действия. Одинаковых нет.
#[derive(Clone, PartialEq, Debug)]
pub struct Keys([Bind; N]);
impl Default for Keys {
    fn default() -> Self {
        Keys(ALL.map(|a| a.3))
    }
}
impl Keys {
    pub fn of(&self, a: Action) -> Bind {
        self.0[a as usize]
    }
    /// Как подписать клавишу этого действия.
    pub fn name(&self, a: Action) -> &'static str {
        self.of(a).name()
    }
    /// Назначить клавишу. Если она была занята, прежнее действие получает освободившуюся: его и возвращает.
    pub fn assign(&mut self, a: Action, b: Bind) -> Option<Action> {
        let old = self.of(a);
        let other = ALL.iter().map(|x| x.0).find(|x| *x != a && self.of(*x) == b);
        if let Some(o) = other {
            self.0[o as usize] = old;
        }
        self.0[a as usize] = b;
        other
    }
    /// Строки файла: только то, что отличается от обычного.
    pub fn text(&self) -> String {
        ALL.iter().filter(|a| self.of(a.0) != a.3).map(|a| format!("key.{}={}\n", a.1, self.of(a.0).code())).collect()
    }
    /// Строка файла без `key.`. Незнакомое пропускается, повтор разводит `assign`.
    pub fn read(&mut self, name: &str, code: &str) {
        let action = ALL.iter().find(|a| a.1 == name).map(|a| a.0);
        let bind = BINDS.iter().map(|b| b.0).find(|b| b.code() == code);
        if let (Some(a), Some(b)) = (action, bind) {
            self.assign(a, b);
        }
    }
    /// Слова партии и описания, где названа клавиша: с выбранной вместо обычной.
    pub fn say(&self, s: &str) -> String {
        s.replace(t!("mark.read"), &t!("rebind.read", key = self.name(Journal))).replace(t!("mark.blast"), &t!("rebind.blast", key = self.name(Blast)))
    }
}

/// Перевести нажатия этого кадра в действия. `game` — курсор у игры. Когда открыт экран, левая и правая кнопки
/// щёлкают по нему и действий не вызывают.
fn read(acts: &mut ButtonInput<Action>, set: &Keys, keys: &ButtonInput<KeyCode>, mouse: &ButtonInput<MouseButton>, game: bool) {
    acts.clear();
    for (a, ..) in ALL {
        let b = set.of(a);
        let on = game || !b.clicks();
        if !on || b.just_released(keys, mouse) || !b.pressed(keys, mouse) && !b.just_pressed(keys, mouse) {
            acts.release(a);
        }
        if on && b.just_pressed(keys, mouse) {
            acts.press(a);
        } else if on && b.pressed(keys, mouse) && !acts.pressed(a) {
            // Клавишу держат ещё с прошлого экрана: действие идёт, но нажатием это не считается.
            acts.press(a);
            acts.clear_just_pressed(a);
        }
        // Нажали и отпустили за один кадр.
        if !b.pressed(keys, mouse) {
            acts.release(a);
        }
    }
}
pub fn translate(mut acts: ResMut<ButtonInput<Action>>, set: Res<Settings>, f: Res<Fonts>, on: Res<Captured>, keys: Res<ButtonInput<KeyCode>>, mouse: Res<ButtonInput<MouseButton>>) {
    let usual;
    let of = if f.touch {
        usual = Keys::default();
        &usual
    } else {
        &set.keys
    };
    read(&mut acts, of, &keys, &mouse, on.0 || f.touch);
}

/// Смена клавиши на странице «Управление».
#[derive(Resource, Default, Debug)]
pub struct Rebind {
    /// Для какого действия ждём клавишу.
    want: Option<Action>,
    /// Щелчок, который это начал, уже отпустили.
    ready: bool,
    /// Новую клавишу ещё держат: пунктов меню она не нажимает.
    mute: bool,
    /// Что вышло.
    said: String,
}
impl Rebind {
    /// Нажатия сейчас не для меню.
    pub fn busy(&self) -> bool {
        self.want.is_some() || self.mute
    }
    pub fn start(&mut self, a: Action) {
        *self = Rebind { want: Some(a), ..default() };
    }
    pub fn forget(&mut self) {
        *self = default();
    }
    /// Один кадр ожидания. `item` — курсор на другом пункте страницы. true — клавиши изменились.
    fn step(&mut self, set: &mut Keys, keys: &mut ButtonInput<KeyCode>, mouse: &ButtonInput<MouseButton>, item: bool) -> bool {
        let still = keys.get_pressed().len() + mouse.get_pressed().len() + keys.get_just_released().len() + mouse.get_just_released().len() == 0;
        if still {
            self.mute = false;
        }
        let Some(a) = self.want else { return false };
        if !self.ready {
            self.ready = still;
            return false;
        }
        if keys.clear_just_pressed(KeyCode::Escape) {
            (self.want, self.mute, self.said) = (None, true, String::new());
            return false;
        }
        // Передумали и щёлкнули по другому пункту: он сработает сам, когда кнопку отпустят.
        if item && mouse.just_pressed(MouseButton::Left) {
            self.forget();
            return false;
        }
        // Alt и Win вместе с другой клавишей — это уже не игре.
        let alien = keys.any_pressed([KeyCode::AltLeft, KeyCode::AltRight, KeyCode::SuperLeft, KeyCode::SuperRight]);
        let Some((b, name)) = BINDS.into_iter().find(|b| b.0.just_pressed(keys, mouse)).filter(|_| !alien) else {
            if keys.get_just_pressed().len() + mouse.get_just_pressed().len() > 0 {
                self.said = t!("rebind.refused").into();
            }
            return false;
        };
        (self.want, self.mute) = (None, true);
        self.said = set.assign(a, b).map_or(String::new(), |o| t!("rebind.swapped", act = a.name(), key = name.text(), old = o.name(), old_key = set.name(o)));
        true
    }
}

pub fn listen(mut r: ResMut<Rebind>, mut set: ResMut<Settings>, mut keys: ResMut<ButtonInput<KeyCode>>, mouse: Res<ButtonInput<MouseButton>>, phase: Res<State<Phase>>, screen: Res<Screen>, menu: Res<Menu>, s: Option<Res<Session>>, items: Query<(&Hovered, &Press)>) {
    let open = match phase.get() {
        Phase::Menu => menu.page == Page::Help,
        Phase::Loading => false,
        Phase::Play => *screen == Screen::Help && s.is_some_and(|s| s.now().summary.is_none()),
    };
    if !open {
        if r.busy() || !r.said.is_empty() {
            r.forget();
        }
        return;
    }
    if r.busy() {
        let mut new = set.keys.clone();
        let item = items.iter().any(|(h, p)| h.0 && !matches!(p, Press::Bind(a) if Some(*a) == r.want));
        if r.step(&mut new, &mut keys, &mouse, item) {
            set.rebind(new);
        }
    }
}

/// Рамка с клавишей действия: подпись меняется вместе с выбором.
#[derive(Component)]
pub struct Cap(Action);
pub fn cap(f: &Fonts, a: Action, color: Color) -> impl Bundle {
    (Cap(a), key(f, "", color))
}
/// То же на странице «Управление»: щелчок меняет клавишу.
pub fn button(f: &Fonts, a: Action) -> impl Bundle {
    (Press::Bind(a), Button, Hovered::default(), cap(f, a, BONE))
}

/// Подписи внизу страницы.
#[derive(Component, Clone, Copy)]
enum Line {
    /// Что делать и что вышло.
    Told,
    /// Что сделает Esc.
    Escape,
}
/// «Вернуть обычные клавиши»: виден, когда есть что возвращать.
#[derive(Component)]
struct Restore;

/// Низ страницы «Управление».
pub fn foot(p: &mut ChildSpawnerCommands, f: &Fonts) {
    p.spawn(crate::menu::low(f)).with_children(|p| {
        p.spawn((Line::Told, text(f, "", TEXT, BONE)));
        p.spawn(row(16.0)).with_children(|p| {
            p.spawn(key(f, "Esc", DIM));
            p.spawn((Line::Escape, text(f, "", TEXT, DIM)));
        });
    });
    p.spawn(Node { left: px(LEFT + 840.0), ..crate::menu::low(f) }).with_children(|p| {
        p.spawn(item(f, t!("rebind.restore"), 32.0, Press::Restore)).insert(Restore);
    });
}

fn caps(mut commands: Commands, set: Res<Settings>, r: Res<Rebind>, mut all: Query<(Entity, Ref<Cap>, &Children, &mut BorderColor, Has<Press>, Has<Chosen>)>, mut texts: Query<&mut Text>) {
    let new = set.is_changed() || r.is_changed();
    for (e, c, kids, mut line, press, was) in &mut all {
        if !new && !c.is_added() {
            continue;
        }
        let wait = press && r.want == Some(c.0);
        if let Some(mut t) = kids.first().and_then(|k| texts.get_mut(*k).ok()) {
            t.set_if_neq(Text(if wait { "…" } else { set.keys.name(c.0) }.into()));
        }
        if press {
            line.set_if_neq(BorderColor::all(if wait { RUST } else { BONE }));
        }
        if wait && !was {
            commands.entity(e).insert(Chosen);
        } else if !wait && was {
            commands.entity(e).remove::<Chosen>();
        }
    }
}
fn lines(set: Res<Settings>, r: Res<Rebind>, mut all: Query<(&Line, &mut Text)>, mut back: Query<&mut Node, With<Restore>>) {
    for (l, mut t) in &mut all {
        t.set_if_neq(Text(match (l, r.want) {
            (Line::Told, _) if !r.said.is_empty() => r.said.clone(),
            (Line::Told, Some(a)) => t!("rebind.press", act = a.name()),
            (Line::Told, None) => t!("rebind.how").into(),
            (Line::Escape, Some(a)) => t!("rebind.keep", key = set.keys.name(a)),
            (Line::Escape, None) => t!("menu.back").into(),
        }));
    }
    for mut n in &mut back {
        show(&mut n, set.keys != Keys::default());
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<ButtonInput<Action>>()
        .init_resource::<Rebind>()
        .add_systems(PreUpdate, (listen, translate).chain().after(InputSystems).before(crate::capture))
        .add_systems(PostUpdate, (caps, lines).before(UiSystems::Prepare));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Desk {
        set: Keys,
        acts: ButtonInput<Action>,
        keys: ButtonInput<KeyCode>,
        mouse: ButtonInput<MouseButton>,
        r: Rebind,
    }
    impl Desk {
        /// Кадр: сначала смена клавиш, потом перевод, как в игре.
        fn frame(&mut self) {
            self.r.step(&mut self.set, &mut self.keys, &self.mouse, false);
            read(&mut self.acts, &self.set, &self.keys, &self.mouse, true);
            self.keys.clear();
            self.mouse.clear();
        }
        fn tap(&mut self, b: Bind) {
            match b {
                Key(k) => self.keys.press(k),
                Mouse(b) => self.mouse.press(b),
            }
            self.frame();
            match b {
                Key(k) => self.keys.release(k),
                Mouse(b) => self.mouse.release(b),
            }
            self.frame();
            self.frame();
        }
        fn rebind(&mut self, a: Action, b: Bind) {
            self.r.start(a);
            self.frame();
            self.tap(b);
        }
    }
    fn distinct(k: &Keys) -> bool {
        k.0.iter().enumerate().all(|(n, b)| !k.0[..n].contains(b) && !b.name().is_empty())
    }

    #[test]
    fn tables_agree() {
        assert!(ALL.iter().enumerate().all(|(k, a)| a.0 as usize == k));
        assert!(ALL.iter().enumerate().all(|(k, a)| ALL[..k].iter().all(|b| b.1 != a.1 && b.2 != a.2)));
        assert!(BINDS.iter().enumerate().all(|(k, a)| BINDS[..k].iter().all(|b| b.0 != a.0 && b.1 != a.1 && b.0.code() != a.0.code())));
        assert!(distinct(&Keys::default()));
    }

    /// Занятая клавиша меняется местами: одинаковых не остаётся.
    #[test]
    fn taken_key_is_swapped() {
        let mut d = Desk::default();
        d.rebind(Light, Key(KeyCode::KeyE));
        assert_eq!([Light, Use].map(|a| d.set.name(a)), ["E", "F"]);
        assert_eq!(d.r.said, "«Фонарик» теперь на E, «Открыть, взять» на F");
        d.rebind(Strike, Key(KeyCode::KeyE));
        assert_eq!([Light, Strike].map(|a| d.set.name(a)), ["ЛКМ", "E"]);
        d.rebind(Strike, Key(KeyCode::KeyH));
        assert!(d.r.said.is_empty() && d.set.name(Strike) == "H");
        d.rebind(Strike, Key(KeyCode::KeyH));
        assert!(d.r.said.is_empty() && distinct(&d.set));
    }

    /// Щелчок, который начал смену, клавишей не считается. Esc оставляет прежнюю, и страница его не видит.
    #[test]
    fn waits_for_a_fresh_key() {
        let mut d = Desk::default();
        d.mouse.press(MouseButton::Left);
        d.r.start(Map);
        d.frame();
        assert_eq!(d.set.name(Map), "M");
        d.mouse.release(MouseButton::Left);
        d.frame();
        d.frame();
        d.keys.press(KeyCode::Escape);
        d.r.step(&mut d.set, &mut d.keys, &d.mouse, false);
        assert!(!d.keys.just_pressed(KeyCode::Escape) && d.r.want.is_none() && d.set == Keys::default());
        // Чужую клавишу не берёт и ждёт дальше.
        d = Desk::default();
        d.rebind(Map, Key(KeyCode::SuperLeft));
        assert!(d.r.want == Some(Map) && !d.r.said.is_empty());
        d.tap(Mouse(MouseButton::Back));
        assert_eq!((d.set.name(Map), d.r.busy()), ("Мышь 4", false));
    }

    /// Пока новую кнопку мыши не отпустили, она не нажимает пункт под курсором.
    #[test]
    fn new_button_does_not_click() {
        let mut d = Desk::default();
        d.r.start(Map);
        d.frame();
        d.mouse.press(MouseButton::Left);
        d.frame();
        assert!(d.r.want.is_none() && d.r.busy());
        d.mouse.release(MouseButton::Left);
        d.frame();
        assert!(d.r.busy());
        d.frame();
        assert!(!d.r.busy());
    }

    /// Передумал и щёлкнул по другой клавише: левая кнопка никуда не назначена, щелчок достаётся тому пункту.
    #[test]
    fn click_elsewhere_changes_nothing() {
        let mut d = Desk::default();
        d.r.start(Map);
        d.frame();
        d.mouse.press(MouseButton::Left);
        d.r.step(&mut d.set, &mut d.keys, &d.mouse, true);
        assert!(!d.r.busy() && d.set == Keys::default());
    }

    /// Файл возвращает то же самое. Испорченный или правленный руками не даёт двух одинаковых клавиш.
    #[test]
    fn file_keeps_keys_apart() {
        let mut k = Keys::default();
        assert_eq!(k.text(), "");
        for (a, b) in [(Light, Key(KeyCode::KeyE)), (Use, Mouse(MouseButton::Middle)), (Ahead, Key(KeyCode::ArrowUp)), (Strike, Key(KeyCode::KeyW)), (Map, Key(KeyCode::Tab))] {
            k.assign(a, b);
        }
        let load = |s: &str| {
            let mut k = Keys::default();
            s.lines().filter_map(|l| l.strip_prefix("key.")?.split_once('=')).for_each(|(a, b)| k.read(a, b));
            k
        };
        assert_eq!(load(&k.text()), k);
        let odd = load("key.light=KeyE\nkey.map=KeyE\nkey.fly=KeyQ\nkey.run=Escape\nkey.jump=\nkey.use=KeyE");
        assert!(distinct(&odd));
        assert_eq!((odd.name(Use), odd.name(Run), odd.name(Jump)), ("E", "Shift", "Пробел"));
    }

    /// Нажатие видно один кадр, удержание сколько держат, даже если его начали до смены клавиш или экрана.
    #[test]
    fn actions_follow_keys() {
        let mut d = Desk::default();
        (d.set.0[Jump as usize], d.set.0[Strike as usize]) = (Mouse(MouseButton::Left), Key(KeyCode::Space));
        d.mouse.press(MouseButton::Left);
        d.frame();
        assert!(d.acts.just_pressed(Jump) && d.acts.pressed(Jump) && !d.acts.pressed(Strike));
        d.frame();
        assert!(!d.acts.just_pressed(Jump) && d.acts.pressed(Jump));
        // Открыли сумку: мышь теперь щёлкает по ней. Закрыли, не отпуская: прыжок держится, но не нажат заново.
        read(&mut d.acts, &d.set, &d.keys, &d.mouse, false);
        assert!(!d.acts.pressed(Jump));
        d.frame();
        assert!(d.acts.pressed(Jump) && !d.acts.just_pressed(Jump));
        d.mouse.release(MouseButton::Left);
        d.frame();
        assert!(!d.acts.pressed(Jump));
        // Нажали и отпустили за один кадр.
        d.keys.press(KeyCode::Space);
        d.keys.release(KeyCode::Space);
        d.frame();
        assert!(d.acts.just_pressed(Strike) && !d.acts.pressed(Strike));
    }

    /// Описания вещей и сообщения партии называют выбранные клавиши, а не обычные.
    #[test]
    fn words_name_chosen_keys() {
        let mut k = Keys::default();
        for (n, (a, ..)) in ALL.into_iter().enumerate() {
            // Действий больше, чем клавиш цифрового блока, остальным хватит пунктуации и правого края.
            k.assign(a, BINDS[BINDS.len() - 1 - n].0);
        }
        let r = sim::Rules::standard();
        let all = sim::ALL_ITEMS.map(|i| crate::about::about(i, &r)).into_iter().chain(["Нашли записку. J: читать".into()]);
        let usual: Vec<&str> = ALL.iter().map(|a| a.3.name()).filter(|n| !n.chars().all(|c| c.is_ascii_digit())).collect();
        for s in all.map(|s| k.say(&s)) {
            assert!(!s.split(|c: char| !c.is_alphanumeric()).any(|w| usual.contains(&w)), "{s}");
        }
    }
}
