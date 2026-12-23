//! Экран настроек, один для главного меню и паузы: звук, управление и графика.
//! Громкости и управление живут здесь и хранятся в `settings.txt` в папке игры, графика — в `quality`.
use lang::t;
use crate::{
    keeper::Head,
    keys::Keys,
    lobby::Lobby,
    quality::{Opt, Quality},
    ui::*,
};
use bevy::{prelude::*, ui_widgets::Activate};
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
    Lang,
    Mind,
}

/// Вкладка настроек под пальцами.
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
/// Какая вкладка открыта.
#[derive(Resource, Default)]
pub struct Open(pub Tab);

/// Содержимое экрана настроек: слева звук и управление, справа графика. Под пальцами это три вкладки.
pub fn sheet(p: &mut ChildSpawnerCommands, f: &Fonts) {
    p.spawn(title(f, t!("set.title")));
    if f.touch {
        p.spawn(Node { column_gap: px(48), ..at(360.0, 16.0) }).with_children(|p| {
            for (t, tab) in [(t!("set.sound"), Tab::Sound), (t!("menu.controls"), Tab::Hands), (t!("set.graphics"), Tab::Graphic)] {
                p.spawn(item(f, t, 36.0, Press::Tab(tab)));
            }
        });
    }
    let list = |p: &mut ChildSpawnerCommands, tab: Tab, left: f32, head: &str, rows: &mut dyn FnMut(&mut ChildSpawnerCommands)| {
        if f.touch {
            // Запас снизу: на загнутом углу экрана до последней строки не дотянуться.
            page(p, f, Node { width: px(1344), flex_direction: FlexDirection::Column, row_gap: px(12), ..at(f.left(), f.body()) }, Leaf(tab), rows);
            return;
        }
        // Строки графики должны уместиться на экране без прокрутки.
        p.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(7), ..at(left, BODY - 32.0) }).with_children(|p| {
            p.spawn((Node { margin: UiRect::bottom(px(4)), ..default() }, children![stencil(f, head, 32.0, 500, BONE)]));
            rows(p);
        });
    };
    let line = || Node { flex_shrink: 0.0, ..row(0.0) };
    let name = |p: &mut ChildSpawnerCommands, width: f32, s: &str| {
        p.spawn(Node { width: px(f.pick(width, 400.0)), flex_shrink: 0.0, ..default() }).with_child((text(f, s, TEXT, DIM), TextLayout::no_wrap()));
    };
    let knobs = |p: &mut ChildSpawnerCommands| {
        // Мыши у телефона нет, у компьютера нет пальца.
        for k in KNOBS.into_iter().filter(|k| if f.touch { *k != Knob::Mouse } else { !matches!(k, Knob::Finger | Knob::Buttons) }) {
            p.spawn(line()).with_children(|p| {
                name(p, 220.0, k.name());
                steps(p, f, Value::Knob(k), f.pick(150.0, 260.0), Press::Knob(k, -1), Press::Knob(k, 1));
            });
        }
        // Пока язык один, выбирать не из чего.
        if lang::codes().len() > 1 {
            p.spawn(line()).with_children(|p| {
                name(p, 220.0, t!("set.lang"));
                steps(p, f, Value::Lang, f.pick(150.0, 260.0), Press::Lang(-1), Press::Lang(1));
            });
            p.spawn(Node { max_width: px(520), ..default() }).with_child(text(f, t!("set.lang_note"), 22.0, DIM));
        }
    };
    let head = |p: &mut ChildSpawnerCommands, s: &str| {
        p.spawn((Node { margin: UiRect::new(Val::ZERO, Val::ZERO, px(26), px(4)), ..default() }, children![stencil(f, s, 32.0, 500, BONE)]));
    };
    if f.touch {
        list(p, Tab::Hands, LEFT, "", &mut |p| knobs(p));
    }
    list(p, Tab::Sound, LEFT, t!("set.sound"), &mut |p| {
        for g in GROUPS {
            p.spawn(line()).with_children(|p| {
                name(p, 220.0, g.name());
                steps(p, f, Value::Sound(g), f.pick(150.0, 260.0), Press::Volume(g, -1), Press::Volume(g, 1));
            });
        }
        // На телефоне модель не запустить.
        if !f.touch {
            head(p, t!("menu.controls"));
            knobs(p);
            head(p, t!("set.mind"));
            p.spawn(row(34.0)).with_children(|p| {
                for (t, h) in [(t!("set.mind_own"), Head::Own), (t!("set.mind_local"), Head::Local), ("Claude", Head::Claude)] {
                    p.spawn(item(f, t, 30.0, Press::Think(h)));
                }
            });
            p.spawn(Node { max_width: px(520), ..default() }).with_child((Value::Mind, text(f, "", 22.0, DIM)));
            p.spawn(Node { max_width: px(520), ..default() }).with_child(text(f, t!("set.mind_note"), 22.0, DIM));
        }
    });
    list(p, Tab::Graphic, 760.0, t!("set.graphics"), &mut |p| {
        // Окна и его развёртки на телефоне нет.
        for o in Opt::ALL.into_iter().filter(|o| !f.touch || !matches!(o, Opt::Window | Opt::Sync)) {
            p.spawn(line()).with_children(|p| {
                name(p, 350.0, o.name());
                steps(p, f, Value::Graphic(o), f.pick(230.0, 260.0), Press::Graphic(o, -1), Press::Graphic(o, 1));
                if !o.about().is_empty() {
                    p.spawn(Node { margin: UiRect::left(px(24)), max_width: px(f.pick(380.0, 470.0)), ..default() }).with_child(text(f, o.about().trim_end_matches('.'), 22.0, DIM));
                }
            });
        }
    });
    p.spawn(crate::menu::low(f)).with_children(|p| escape(p, f, t!("menu.back")));
}

fn turn(e: On<Activate>, all: Query<&Press>, mut open: ResMut<Open>) {
    if let Ok(Press::Tab(tab)) = all.get(e.entity) {
        open.0 = *tab;
    }
}
fn tabs(mut commands: Commands, open: Res<Open>, mut leaves: Query<(&Leaf, &mut Node)>, all: Query<(Entity, &Press, Has<Chosen>)>) {
    for (l, mut n) in &mut leaves {
        show(&mut n, l.0 == open.0);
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

fn write(mut commands: Commands, set: Res<Settings>, quality: Res<Quality>, mut l: ResMut<Lobby>, mut all: Query<(&Value, &mut Text)>, heads: Query<(Entity, &Press, Has<Chosen>)>) {
    for (e, p, was) in &heads {
        let Press::Think(h) = *p else { continue };
        if (h == l.brain.head) != was {
            let mut e = commands.entity(e);
            if was { e.remove::<Chosen>() } else { e.insert(Chosen) };
        }
    }
    for (v, mut t) in &mut all {
        let new = match *v {
            Value::Sound(g) => set.shown(g),
            Value::Knob(k) => set.set(k),
            Value::Graphic(o) => o.values()[quality.get(o)].into(),
            Value::Lang => lang::own_name(set.lang).into(),
            Value::Mind => l.bypass_change_detection().thinker(),
        };
        if t.0 != new {
            t.0 = new;
        }
    }
}

pub fn plugin(app: &mut App) {
    let set = Settings::load();
    lang::choose(lang::codes()[set.lang]);
    app.insert_resource(set).init_resource::<Open>().add_systems(Update, (write, tabs)).add_observer(turn);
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
