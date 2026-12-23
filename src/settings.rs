//! Экран настроек, один для главного меню и паузы: звук и графика.
//! Громкости живут здесь и хранятся в `settings.txt` в папке игры, графика — в `quality`.
use crate::{
    keeper::Head,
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
            Group::All => "Общая громкость",
            Group::Steps => "Шаги",
            Group::Things => "Оружие и вещи",
            Group::Horde => "Зомби",
            Group::Air => "Ветер, птицы, фон",
            Group::Music => "Музыка",
        }
    }
}

#[derive(Resource, Clone, PartialEq, Debug)]
pub struct Settings {
    sound: [i32; GROUPS.len()],
    /// Эту ручку только что крутили: звук сыграет образец.
    pub sample: Option<Group>,
}
impl Default for Settings {
    fn default() -> Self {
        Settings { sound: [MOST; GROUPS.len()], sample: None }
    }
}

fn file() -> PathBuf {
    save::home().join("settings.txt")
}

impl Settings {
    /// Для съёмки и замеров: игра идёт сама, слушать её некому.
    pub fn silent() -> Self {
        Settings { sound: [0; GROUPS.len()], sample: None }
    }
    pub fn load() -> Self {
        std::fs::read_to_string(file()).map(|t| Self::parse(&t)).unwrap_or_default()
    }
    /// Незнакомые и испорченные строки пропускаются: остальные настройки из-за них не теряются.
    fn parse(text: &str) -> Self {
        let mut s = Self::default();
        for (k, v) in text.lines().filter_map(|l| l.split_once('=')) {
            if let (Some(g), Ok(v)) = (GROUPS.iter().position(|g| g.key() == k.trim()), v.trim().parse::<i32>()) {
                s.sound[g] = v.clamp(0, MOST);
            }
        }
        s
    }
    fn text(&self) -> String {
        GROUPS.iter().map(|g| format!("{}={}\n", g.key(), self.sound[*g as usize])).collect()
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
    fn shown(&self, g: Group) -> String {
        match self.sound[g as usize] {
            0 => "Выкл".into(),
            v => format!("{v}%"),
        }
    }
}

/// Значение рядом с ручкой.
#[derive(Component)]
enum Value {
    Sound(Group),
    Graphic(Opt),
    Mind,
}

/// Лист вкладки на телефоне: false — звук, true — графика.
#[derive(Component)]
struct Leaf(bool);
/// Какая вкладка открыта.
#[derive(Resource, Default)]
struct Open(bool);

/// Содержимое экрана настроек: слева звук, справа графика. Под пальцами это две вкладки.
pub fn sheet(p: &mut ChildSpawnerCommands, f: &Fonts) {
    p.spawn(title(f, "НАСТРОЙКИ"));
    if f.touch {
        p.spawn(Node { column_gap: px(48), ..at(360.0, 16.0) }).with_children(|p| {
            for (t, graphic) in [("Звук", false), ("Графика", true)] {
                p.spawn(item(f, t, 36.0, Press::Tab(graphic)));
            }
        });
    }
    let list = |p: &mut ChildSpawnerCommands, graphic: bool, left: f32, head: &str, rows: &mut dyn FnMut(&mut ChildSpawnerCommands)| {
        if f.touch {
            // Запас снизу: на загнутом углу экрана до последней строки не дотянуться.
            page(p, f, Node { width: px(1344), flex_direction: FlexDirection::Column, row_gap: px(12), ..at(f.left(), f.body()) }, Leaf(graphic), rows);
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
    list(p, false, LEFT, "Звук", &mut |p| {
        for g in GROUPS {
            p.spawn(line()).with_children(|p| {
                name(p, 220.0, g.name());
                steps(p, f, Value::Sound(g), f.pick(150.0, 260.0), Press::Volume(g, -1), Press::Volume(g, 1));
            });
        }
        // На телефоне модель не запустить.
        if !f.touch {
            p.spawn((Node { margin: UiRect::new(Val::ZERO, Val::ZERO, px(26), px(4)), ..default() }, children![stencil(f, "Кто думает за зомби", 32.0, 500, BONE)]));
            p.spawn(row(34.0)).with_children(|p| {
                for (t, h) in [("Игра", Head::Own), ("Своя модель", Head::Local), ("Claude", Head::Claude)] {
                    p.spawn(item(f, t, 30.0, Press::Think(h)));
                }
            });
            p.spawn(Node { max_width: px(520), ..default() }).with_child((Value::Mind, text(f, "", 22.0, DIM)));
            p.spawn(Node { max_width: px(520), ..default() }).with_child(text(f, "Выбор действует со следующей партии", 22.0, DIM));
        }
    });
    list(p, true, 760.0, "Графика", &mut |p| {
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
    p.spawn(crate::menu::low(f)).with_children(|p| escape(p, f, "Назад"));
}

fn turn(e: On<Activate>, all: Query<&Press>, mut open: ResMut<Open>) {
    if let Ok(Press::Tab(graphic)) = all.get(e.entity) {
        open.0 = *graphic;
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
            Value::Graphic(o) => o.values()[quality.get(o)].into(),
            Value::Mind => l.bypass_change_detection().thinker(),
        };
        if t.0 != new {
            t.0 = new;
        }
    }
}

pub fn plugin(app: &mut App) {
    app.insert_resource(Settings::load()).init_resource::<Open>().add_systems(Update, (write, tabs)).add_observer(turn);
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
        let odd = Settings::parse("sound=700\r\nsound.steps = 30\nчто-то\nsound.air=тихо\nnew.key=5");
        assert_eq!(odd.sound, [100, 30, 100, 100, 100, 100]);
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
