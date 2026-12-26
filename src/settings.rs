//! Экран настроек, один для главного меню и паузы: звук, управление и графика.
//! Громкости и управление живут здесь и хранятся в `settings.txt` в папке игры, графика — в `quality`.
use lang::t;
use crate::{
    keys::Keys,
    quality::{Opt, Quality},
    rig::{Fitted, Known},
    ui::*,
};
use bevy::{prelude::*, ui::InteractionDisabled, ui_widgets::Activate};
use std::path::PathBuf;

/// Ручка громкости. Общая действует на все остальные.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group {
    All,
    Steps,
    Things,
    Horde,
    Air,
    Music,
}
const GROUPS: [Group; 6] = [Group::All, Group::Steps, Group::Things, Group::Horde, Group::Air, Group::Music];
/// Шаг ручки и её предел, проценты.
const STEP: i32 = 10;
const MOST: i32 = 100;

impl Group {
    /// Имя строки в файле.
    fn key(self) -> &'static str {
        match self {
            Group::All => "sound",
            Group::Steps => "sound.steps",
            Group::Things => "sound.things",
            Group::Horde => "sound.horde",
            Group::Air => "sound.air",
            Group::Music => "sound.music",
        }
    }
    fn name(self) -> &'static str {
        match self {
            Group::All => t!("set.all"),
            Group::Steps => t!("set.steps"),
            Group::Things => t!("set.things"),
            Group::Horde => t!("set.horde"),
            Group::Air => t!("set.air"),
            Group::Music => t!("set.music"),
        }
    }
}

/// Ручка управления.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Knob {
    /// Скорость поворота мышью и пальцем: на одном компьютере играют и так, и так.
    Mouse,
    Finger,
    /// Взгляд вверх и вниз наоборот.
    Invert,
    /// Подсказки первых минут.
    Hints,
    /// Кнопки под пальцы: руки и телефоны разные.
    Buttons,
}
const KNOBS: [Knob; 5] = [Knob::Mouse, Knob::Finger, Knob::Invert, Knob::Hints, Knob::Buttons];
/// Обычная скорость поворота и её края, проценты.
const USUAL: i32 = 100;
const SLOW: i32 = 10;
const FAST: i32 = 300;
/// Мельче этого в кнопку не попасть, крупнее они не помещаются справа.
const SIZES: [i32; 2] = [80, 130];

impl Knob {
    /// Имя строки в файле.
    fn key(self) -> &'static str {
        match self {
            Knob::Mouse => "mouse",
            Knob::Finger => "finger",
            Knob::Invert => "invert",
            Knob::Hints => "hints",
            Knob::Buttons => "buttons",
        }
    }
    fn name(self) -> &'static str {
        match self {
            Knob::Mouse => t!("set.mouse"),
            Knob::Finger => t!("set.finger"),
            Knob::Invert => t!("set.invert"),
            Knob::Hints => t!("set.hints"),
            Knob::Buttons => t!("set.buttons"),
        }
    }
    /// Скорость, а не переключатель.
    fn speed(self) -> bool {
        matches!(self, Knob::Mouse | Knob::Finger)
    }
    fn fit(self, v: i32) -> i32 {
        match self {
            _ if self.speed() => v.clamp(SLOW, FAST),
            Knob::Buttons => v.clamp(SIZES[0], SIZES[1]),
            _ => v.clamp(0, 1),
        }
    }
    /// Соседняя ступень. На медленной мыши десять процентов — это много, поэтому внизу шаг мельче.
    fn step(self, v: i32, by: i32) -> i32 {
        let size = match v {
            _ if self == Knob::Buttons => 10,
            _ if !self.speed() => 1,
            _ if v < 50 || v == 50 && by < 0 => 5,
            _ if v < 200 || v == 200 && by < 0 => 10,
            _ => 25,
        };
        self.fit(v + by * size)
    }
}

#[derive(Resource, Clone, PartialEq, Debug)]
pub struct Settings {
    sound: [i32; GROUPS.len()],
    knobs: [i32; KNOBS.len()],
    /// Язык по порядку `lang::codes`. Действует со следующего запуска: часть экранов собрана при старте.
    lang: usize,
    /// Клавиши на выбор игрока.
    pub keys: Keys,
    /// Эту ручку только что крутили: звук сыграет образец.
    pub sample: Option<Group>,
}
impl Default for Settings {
    fn default() -> Self {
        Settings { sound: [MOST; GROUPS.len()], knobs: [USUAL, USUAL, 0, 1, USUAL], lang: 0, keys: Keys::default(), sample: None }
    }
}

fn file() -> PathBuf {
    save::home().join("settings.txt")
}

impl Settings {
    /// Для съёмки и замеров: игра идёт сама, слушать её некому.
    pub fn silent() -> Self {
        Settings { sound: [0; GROUPS.len()], ..default() }
    }
    pub fn load() -> Self {
        std::fs::read_to_string(file()).map(|t| Self::parse(&t)).unwrap_or_default()
    }
    /// Незнакомые и испорченные строки пропускаются: остальные настройки из-за них не теряются.
    fn parse(text: &str) -> Self {
        let mut s = Self::default();
        for (k, v) in text.lines().filter_map(|l| l.split_once('=')) {
            let (k, v) = (k.trim(), v.trim());
            if let Some(k) = k.strip_prefix("key.") {
                s.keys.read(k, v);
            }
            if k == "lang"
                && let Some(n) = lang::codes().iter().position(|c| *c == v)
            {
                s.lang = n;
            }
            let Ok(v) = v.parse::<i32>() else { continue };
            if let Some(g) = GROUPS.iter().position(|g| g.key() == k) {
                s.sound[g] = v.clamp(0, MOST);
            } else if let Some(n) = KNOBS.into_iter().find(|n| n.key() == k) {
                s.knobs[n as usize] = n.fit(v);
            }
        }
        s
    }
    fn text(&self) -> String {
        let sound = GROUPS.map(|g| (g.key(), self.sound[g as usize]));
        let knobs = KNOBS.map(|k| (k.key(), self.knobs[k as usize]));
        sound.iter().chain(&knobs).map(|(k, v)| format!("{k}={v}\n")).collect::<String>() + &format!("lang={}\n", lang::codes()[self.lang]) + &self.keys.text()
    }
    fn keep(&self) {
        let path = file();
        if let Err(e) = std::fs::create_dir_all(save::home()).and_then(|()| std::fs::write(&path, self.text())) {
            warn!("{}: {e}", path.display());
        }
    }
    /// Во сколько раз менять громкость этих звуков вместе с общей ручкой.
    /// Слух логарифмический: половина ручки должна звучать вдвое тише, а не чуть тише.
    pub fn volume(&self, g: Group) -> f32 {
        let part = |g: Group| (self.sound[g as usize] as f32 / MOST as f32).powi(2);
        if g == Group::All { part(g) } else { part(Group::All) * part(g) }
    }
    pub fn turn(&mut self, g: Group, by: i32) {
        let v = &mut self.sound[g as usize];
        *v = (*v + by * STEP).clamp(0, MOST);
        self.sample = Some(g);
        self.keep();
    }
    /// Подсказывать ли новичку в первые минуты.
    pub fn hints(&self) -> bool {
        self.knobs[Knob::Hints as usize] != 0
    }
    /// Во сколько раз менять поворот вбок и вверх. `touch` — смотрят пальцем.
    pub fn look(&self, touch: bool) -> Vec2 {
        let v = self.knobs[if touch { Knob::Finger } else { Knob::Mouse } as usize] as f32 / USUAL as f32;
        Vec2::new(v, if self.knobs[Knob::Invert as usize] != 0 { -v } else { v })
    }
    /// Во сколько раз крупнее обычного кнопки под пальцы.
    pub fn buttons(&self) -> f32 {
        self.knobs[Knob::Buttons as usize] as f32 / USUAL as f32
    }
    pub fn adjust(&mut self, k: Knob, by: i32) {
        let v = &mut self.knobs[k as usize];
        *v = k.step(*v, by);
        self.keep();
    }
    /// Соседний язык по кругу.
    pub fn speak(&mut self, by: i32) {
        self.lang = (self.lang as i32 + by).rem_euclid(lang::codes().len() as i32) as usize;
        self.keep();
    }
    /// Другие клавиши.
    pub fn rebind(&mut self, to: Keys) {
        self.keys = to;
        self.keep();
    }
    fn set(&self, k: Knob) -> String {
        match self.knobs[k as usize] {
            v if k.speed() || k == Knob::Buttons => format!("{v}%"),
            0 => t!("opt.off").into(),
            _ => t!("opt.on").into(),
        }
    }
    fn shown(&self, g: Group) -> String {
        match self.sound[g as usize] {
            0 => t!("set.mute").into(),
            v => format!("{v}%"),
        }
    }
}

/// Значение рядом с ручкой.
#[derive(Component)]
enum Value {
    Sound(Group),
    Knob(Knob),
    Graphic(Opt),
    /// Железо и что под него выбрано.
    Rig,
}

/// Вкладка настроек.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Tab {
    #[default]
    Sound,
    Hands,
    Graphic,
}
/// Лист вкладки.
#[derive(Component)]
struct Leaf(Tab);
/// Остальная графика, кроме набора.
#[derive(Component)]
struct Extra;
/// Какая вкладка открыта и раскрыто ли «Дополнительно».
#[derive(Resource, Default)]
pub struct Open(pub Tab, pub bool);

/// Содержимое экрана настроек по вкладкам. `keys` ведёт туда, где меняют клавиши: из меню и с паузы это разные страницы.
pub fn sheet(p: &mut ChildSpawnerCommands, f: &Fonts, keys: Press) {
    p.spawn(title(f, t!("set.title")));
    p.spawn(Node { column_gap: px(48), ..at(f.pick(LEFT + 370.0, 360.0), f.pick(TOP + 12.0, 16.0)) }).with_children(|p| {
        for (t, tab) in [(t!("set.sound"), Tab::Sound), (t!("menu.controls"), Tab::Hands), (t!("set.graphics"), Tab::Graphic)] {
            // Без наименьшей ширины: иначе после короткого слова промежуток больше, чем после длинного.
            p.spawn(item(f, t, 36.0, Press::Tab(tab))).insert(Node { min_height: px(f.pick(0.0, TAP)), align_items: AlignItems::Center, ..default() });
        }
    });
    let list = |p: &mut ChildSpawnerCommands, tab: Tab, rows: &mut dyn FnMut(&mut ChildSpawnerCommands)| {
        // Запас снизу: на загнутом углу экрана до последней строки не дотянуться.
        page(p, f, Node { width: px(f.pick(1680.0, 1344.0)), flex_direction: FlexDirection::Column, row_gap: px(f.pick(16.0, 12.0)), ..at(f.left(), f.body()) }, Leaf(tab), rows);
    };
    let line = || Node { flex_shrink: 0.0, ..row(0.0) };
    let name = |p: &mut ChildSpawnerCommands, s: &str| {
        p.spawn(Node { width: px(f.pick(370.0, 400.0)), flex_shrink: 0.0, ..default() }).with_child((text(f, s, TEXT, DIM), TextLayout::no_wrap()));
    };
    list(p, Tab::Sound, &mut |p| {
        for g in GROUPS {
            p.spawn(line()).with_children(|p| {
                name(p, g.name());
                steps(p, f, Value::Sound(g), f.pick(230.0, 260.0), Press::Volume(g, -1), Press::Volume(g, 1));
            });
        }
    });
    list(p, Tab::Hands, &mut |p| {
        // Мыши у телефона нет, у компьютера нет пальца.
        for k in KNOBS.into_iter().filter(|k| if f.touch { *k != Knob::Mouse } else { !matches!(k, Knob::Finger | Knob::Buttons) }) {
            p.spawn(line()).with_children(|p| {
                name(p, k.name());
                steps(p, f, Value::Knob(k), f.pick(230.0, 260.0), Press::Knob(k, -1), Press::Knob(k, 1));
            });
        }
        if !f.touch {
            p.spawn(Node { margin: UiRect::top(px(18)), ..default() }).with_child(item(f, t!("set.rebind"), 32.0, keys));
        }
    });
    let graphic = |p: &mut ChildSpawnerCommands, all: &mut dyn Iterator<Item = Opt>| {
        for o in all {
            let about = o.about().trim_end_matches('.');
            p.spawn(line()).with_children(|p| {
                name(p, o.name());
                steps(p, f, Value::Graphic(o), f.pick(230.0, 260.0), Press::Graphic(o, -1), Press::Graphic(o, 1));
                if !about.is_empty() {
                    p.spawn(Node { margin: UiRect::left(px(24)), max_width: px(f.pick(900.0, 470.0)), ..default() }).with_child(text(f, about, 24.0, DIM));
                }
            });
        }
    };
    list(p, Tab::Graphic, &mut |p| {
        graphic(p, &mut [Opt::Preset].into_iter());
        p.spawn(Node { margin: UiRect::top(px(18)), flex_shrink: 0.0, ..default() }).with_child(item(f, t!("set.more"), 32.0, Press::More));
        p.spawn((Extra, Node { display: Display::None, flex_shrink: 0.0, ..column(f.pick(16.0, 12.0)) })).with_children(|p| {
            // Окна и его развёртки на телефоне нет.
            graphic(p, &mut Opt::MORE.into_iter().filter(|o| !f.touch || !matches!(o, Opt::Window | Opt::Sync)));
            p.spawn(Node { flex_shrink: 0.0, margin: UiRect::top(px(14)), ..row(28.0) }).with_children(|p| {
                p.spawn(item(f, if f.touch { t!("set.fit_phone") } else { t!("set.fit_pc") }, 32.0, Press::Fit));
                p.spawn(Node { max_width: px(f.pick(1200.0, 860.0)), ..default() }).with_child((Value::Rig, text(f, "", 24.0, DIM)));
            });
        });
    });
    p.spawn(crate::menu::low(f)).with_children(|p| escape(p, f, t!("menu.back")));
}

fn turn(e: On<Activate>, all: Query<&Press>, mut open: ResMut<Open>) {
    match all.get(e.entity) {
        // Другая вкладка сворачивает лишнее обратно.
        Ok(Press::Tab(tab)) => *open = Open(*tab, false),
        Ok(Press::More) => open.1 = !open.1,
        _ => {}
    }
}
fn tabs(mut commands: Commands, open: Res<Open>, mut leaves: Query<(&Leaf, &mut Node), Without<Extra>>, mut extra: Query<&mut Node, With<Extra>>, all: Query<(Entity, &Press, Has<Chosen>)>) {
    for (l, mut n) in &mut leaves {
        show(&mut n, l.0 == open.0);
    }
    for mut n in &mut extra {
        show(&mut n, open.1);
    }
    for (e, p, was) in &all {
        match *p {
            Press::Tab(t) if (t == open.0) != was => {
                let mut e = commands.entity(e);
                if was { e.remove::<Chosen>() } else { e.insert(Chosen) };
            }
            _ => {}
        }
    }
}

/// «−» и «+» у края тускнеют: дальше крутить некуда.
fn ends(mut commands: Commands, set: Res<Settings>, quality: Res<Quality>, all: Query<(Entity, &Press, Has<InteractionDisabled>)>) {
    for (e, p, was) in &all {
        let last = match *p {
            Press::Volume(g, by) => set.sound[g as usize] == if by < 0 { 0 } else { MOST },
            Press::Knob(k, by) => k.step(set.knobs[k as usize], by) == set.knobs[k as usize],
            Press::Graphic(o, by) => {
                let mut to = *quality;
                to.shift(o, by);
                to.get(o) == quality.get(o)
            }
            _ => continue,
        };
        if last && !was {
            commands.entity(e).insert(InteractionDisabled);
        } else if !last && was {
            commands.entity(e).remove::<InteractionDisabled>();
        }
    }
}

fn write(set: Res<Settings>, quality: Res<Quality>, (known, chosen): (Res<Known>, Res<Fitted>), mut all: Query<(&Value, &mut Text)>) {
    for (v, mut t) in &mut all {
        let new = match *v {
            Value::Sound(g) => set.shown(g),
            Value::Knob(k) => set.set(k),
            Value::Graphic(o) => o.values()[quality.get(o)].into(),
            Value::Rig => chosen.about(known.0.as_ref()),
        };
        if t.0 != new {
            t.0 = new;
        }
    }
}

pub fn plugin(app: &mut App) {
    app.insert_resource(Settings::load()).init_resource::<Open>().add_systems(Update, (write, tabs, ends)).add_observer(turn);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Что записали, то и прочли; чужие строки и мусор остальному не мешают.
    #[test]
    fn file_survives_garbage() {
        let mut s = Settings::default();
        (s.sound[1], s.sound[4]) = (40, 0);
        assert_eq!(Settings::parse(&s.text()), s);
        assert_eq!(Settings::parse("lang=нет такого").lang, 0);
        let odd = Settings::parse("sound=700\r\nsound.steps = 30\nчто-то\nsound.air=тихо\nnew.key=5");
        assert_eq!(odd.sound, [100, 30, 100, 100, 100, 100]);
    }

    /// Ручки управления переживают файл, а испорченное число не уводит их за край.
    #[test]
    fn knobs_are_kept() {
        let mut s = Settings { knobs: [35, 250, 1, 0, 120], ..default() };
        s.keys.read("light", "KeyE");
        assert!(s.keys != Keys::default());
        assert_eq!(Settings::parse(&s.text()), s);
        assert!(!s.hints() && Settings::default().hints());
        assert_eq!((s.look(false), s.look(true)), (Vec2::new(0.35, -0.35), Vec2::new(2.5, -2.5)));
        s = Settings::parse("mouse=0\nfinger=9000\ninvert=7\nhints=-3\nbuttons=5");
        assert_eq!(s.knobs, [SLOW, FAST, 1, 0, SIZES[0]]);
    }

    /// Ступени скорости одни и те же вверх и вниз, до самых краёв.
    #[test]
    fn speed_steps_both_ways() {
        let walk = |by: i32, from: i32| std::iter::successors(Some(from), |v| Some(Knob::Mouse.step(*v, by)).filter(|n| n != v)).collect::<Vec<_>>();
        let (up, mut down) = (walk(1, SLOW), walk(-1, FAST));
        down.reverse();
        assert_eq!(up, down);
        assert!(up.contains(&USUAL) && up.last() == Some(&FAST));
        assert_eq!([Knob::Hints.step(1, 1), Knob::Hints.step(1, -1), Knob::Hints.step(0, -1)], [1, 0, 0]);
    }

    #[test]
    fn knobs_multiply() {
        let mut s = Settings::default();
        assert_eq!(s.volume(Group::Horde), 1.0);
        s.sound = [50, 100, 0, 50, 100, 100];
        assert_eq!([Group::Steps, Group::Things, Group::Horde].map(|g| s.volume(g)), [0.25, 0.0, 0.0625]);
        assert_eq!(s.shown(Group::Things), "Выкл");
    }
}
