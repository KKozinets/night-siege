//! Настройки игрока: громкости. Экран один для главного меню и паузы, хранится всё в `settings.txt` в папке игры.
use crate::ui::*;
use bevy::prelude::*;
use std::path::PathBuf;

/// Ручка громкости. Общая действует на все остальные.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group {
    All,
    Steps,
    Things,
    Horde,
    Air,
}
const GROUPS: [Group; 5] = [Group::All, Group::Steps, Group::Things, Group::Horde, Group::Air];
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
        }
    }
    fn name(self) -> &'static str {
        match self {
            Group::All => "Общая громкость",
            Group::Steps => "Шаги",
            Group::Things => "Оружие и вещи",
            Group::Horde => "Зомби",
            Group::Air => "Ветер и огонь",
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
struct Value(Group);

/// Содержимое экрана настроек.
pub fn sheet(p: &mut ChildSpawnerCommands, f: &Fonts) {
    p.spawn(title(f, "НАСТРОЙКИ"));
    p.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(22), ..at(LEFT, BODY) }).with_children(|p| {
        p.spawn((Node { margin: UiRect::bottom(px(8)), ..default() }, children![stencil(f, "Звук", 32.0, 500, BONE)]));
        for g in GROUPS {
            p.spawn(row(0.0)).with_children(|p| {
                p.spawn(Node { width: px(260), flex_shrink: 0.0, ..default() }).with_child(text(f, g.name(), TEXT, DIM));
                steps(p, f, Value(g), Press::Volume(g, -1), Press::Volume(g, 1));
            });
        }
    });
    p.spawn(Node { position_type: PositionType::Absolute, left: px(LEFT), bottom: px(TOP), ..row(16.0) }).with_children(|p| {
        p.spawn(key(f, "Esc", DIM));
        p.spawn(text(f, "Назад", TEXT, DIM));
    });
}

fn write(set: Res<Settings>, mut all: Query<(&Value, &mut Text)>) {
    for (v, mut t) in &mut all {
        let new = set.shown(v.0);
        if t.0 != new {
            t.0 = new;
        }
    }
}

pub fn plugin(app: &mut App) {
    app.insert_resource(Settings::load()).add_systems(Update, write);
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
        assert_eq!(odd.sound, [100, 30, 100, 100, 100]);
    }

    #[test]
    fn knobs_multiply() {
        let mut s = Settings::default();
        assert_eq!(s.volume(Group::Horde), 1.0);
        s.sound = [50, 100, 0, 50, 100];
        assert_eq!([Group::Steps, Group::Things, Group::Horde].map(|g| s.volume(g)), [0.25, 0.0, 0.0625]);
        assert_eq!(s.shown(Group::Things), "Выкл");
    }
}
