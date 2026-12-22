//! Данные игры из data/*.ron: предметы, оружие, потребности, шум, добыча, поведение улья.
//! Файлы встроены в программу при сборке; `Rules::load` читает их из папки, чтобы подбирать баланс без пересборки.
use crate::Item;
use citygen::{Kind, Theme};
use serde::Deserialize;
use std::collections::HashMap;
use std::path::Path;
use world::B;

#[derive(Deserialize, Clone, Debug)]
pub struct ItemSpec {
    pub name: String,
    #[serde(default = "one")]
    pub pack: u32,
    #[serde(default)]
    pub food: f32,
    #[serde(default)]
    pub water: f32,
    #[serde(default)]
    pub hp: f32,
    #[serde(default)]
    pub empty: Option<Item>,
    #[serde(default)]
    pub slow: f32,
    #[serde(default)]
    pub slow_max: u32,
}
fn one() -> u32 {
    1
}
impl ItemSpec {
    /// Еда, питьё или лекарство.
    pub fn usable(&self) -> bool {
        self.food > 0.0 || self.water > 0.0 || self.hp > 0.0
    }
}

#[derive(Deserialize)]
struct Items {
    items: HashMap<Item, ItemSpec>,
    car: Vec<(Item, u32)>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Weapon {
    pub reach: f32,
    pub damage: f32,
    pub cooldown: f32,
    pub aim: f32,
    #[serde(default)]
    pub stamina: f32,
    #[serde(default)]
    pub ammo: Option<Item>,
    #[serde(default)]
    pub sound: Option<Sound>,
    #[serde(default)]
    pub equip: bool,
}

/// Способ открыть запертую дверь.
#[derive(Deserialize, Clone, Debug)]
pub struct Lock {
    pub tool: Option<Item>,
    pub how: String,
    pub secs: f32,
    pub noise: f32,
    #[serde(default)]
    pub knock: bool,
    #[serde(default)]
    pub breaks: f32,
    #[serde(default)]
    pub open: bool,
}

#[derive(Deserialize)]
struct Weapons {
    fists: Weapon,
    weapons: HashMap<Item, Weapon>,
    locks: Vec<Lock>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Start {
    pub hp: f32,
    pub food: f32,
    pub water: f32,
    pub stamina: f32,
}
#[derive(Deserialize, Clone, Debug)]
pub struct Stamina {
    pub run: f32,
    pub swim: f32,
    pub walk: f32,
    pub rest: f32,
    pub run_min: f32,
    pub jump: f32,
    pub jump_min: f32,
}
#[derive(Deserialize, Clone, Debug)]
pub struct Slime {
    pub smear: f32,
    pub fade: f32,
    pub fade_wet: f32,
}
#[derive(Deserialize, Clone, Debug)]
pub struct Fall {
    pub safe: f32,
    pub damage: f32,
}
#[derive(Deserialize, Clone, Debug)]
pub struct Needs {
    pub start: Start,
    pub hunger: f32,
    pub thirst: f32,
    pub thirst_run: f32,
    pub starve: f32,
    pub heal: f32,
    pub heal_above: f32,
    pub stamina: Stamina,
    pub slime: Slime,
    pub fall: Fall,
}

/// Звуки, которые слышит улей.
#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Sound {
    Steps,
    Stomp,
    Fall,
    Door,
    Hammer,
    Window,
    Bottle,
    Engine,
    Shot,
    Knock,
}
pub const SOUNDS: [Sound; 10] = [Sound::Steps, Sound::Stomp, Sound::Fall, Sound::Door, Sound::Hammer, Sound::Window, Sound::Bottle, Sound::Engine, Sound::Shot, Sound::Knock];

#[derive(Deserialize, Clone, Debug)]
pub struct SoundSpec {
    pub label: String,
    pub radius: f32,
    #[serde(default)]
    pub crouch: Option<f32>,
    #[serde(default)]
    pub quiet: bool,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Table {
    pub block: B,
    #[serde(default)]
    pub places: Vec<Kind>,
    pub items: Vec<(Item, f32)>,
}
#[derive(Deserialize, Clone, Debug)]
pub struct ThemeTable {
    pub theme: Theme,
    #[serde(default)]
    pub blocks: Vec<B>,
    pub items: Vec<(Item, f32)>,
}
#[derive(Deserialize, Clone, Debug)]
pub struct Chance {
    pub places: Vec<Kind>,
    pub chance: f32,
}
#[derive(Deserialize, Clone, Debug)]
pub struct Spread {
    pub item: Item,
    pub places: Vec<Kind>,
    pub count: usize,
}
#[derive(Deserialize, Clone, Debug)]
pub struct KeySpot {
    pub block: B,
    pub min: i32,
    pub max: i32,
}
#[derive(Deserialize, Clone, Debug)]
pub struct Loot {
    pub tables: Vec<Table>,
    pub themes: Vec<ThemeTable>,
    pub robbed: f32,
    pub pick: Chance,
    pub spread: Vec<Spread>,
    pub key: KeySpot,
    pub start: Vec<Item>,
}

/// Насколько человек заметен для тел: смысл чисел описан в data/sight.ron.
#[derive(Deserialize, Clone, Debug)]
pub struct Sight {
    pub far: f32,
    pub night: f32,
    pub roof: f32,
    pub dark: f32,
    pub crouch: f32,
    pub run: f32,
    pub wet: f32,
    pub least: f32,
    pub lamp: Lamp,
}
#[derive(Deserialize, Clone, Debug)]
pub struct Lamp {
    pub far: f32,
    pub vis: f32,
}

/// Все данные игры.
#[derive(Clone, Debug)]
pub struct Rules {
    /// По номеру предмета.
    pub items: Vec<ItemSpec>,
    /// Что поставить в машину и сколько.
    pub car: Vec<(Item, u32)>,
    pub fists: Weapon,
    /// По номеру предмета; None — не оружие.
    pub weapons: Vec<Option<Weapon>>,
    pub locks: Vec<Lock>,
    pub needs: Needs,
    /// По номеру звука.
    pub sounds: Vec<SoundSpec>,
    pub loot: Loot,
    pub sight: Sight,
    /// Поведение тел улья.
    pub horde: horde::Tuning,
}

const FILES: [(&str, &str); 7] = [
    ("items.ron", include_str!("../data/items.ron")),
    ("weapons.ron", include_str!("../data/weapons.ron")),
    ("needs.ron", include_str!("../data/needs.ron")),
    ("noise.ron", include_str!("../data/noise.ron")),
    ("loot.ron", include_str!("../data/loot.ron")),
    ("sight.ron", include_str!("../data/sight.ron")),
    ("horde.ron", include_str!("../data/horde.ron")),
];

impl Rules {
    /// Данные, встроенные при сборке. Их проверяют тесты, поэтому здесь ошибки не бывает.
    pub fn standard() -> Self {
        Self::parse(|name| Ok(FILES.iter().find(|f| f.0 == name).map(|f| f.1.to_string()).unwrap_or_default())).expect("встроенные данные игры")
    }

    /// Данные из папки с файлами data/*.ron.
    pub fn load(dir: &Path) -> Result<Self, String> {
        Self::parse(|name| std::fs::read_to_string(dir.join(name)).map_err(|e| format!("{name}: {e}")))
    }

    fn parse(read: impl Fn(&str) -> Result<String, String>) -> Result<Self, String> {
        fn get<T: for<'a> Deserialize<'a>>(read: &impl Fn(&str) -> Result<String, String>, name: &str) -> Result<T, String> {
            ron::from_str(&read(name)?).map_err(|e| format!("{name}: {e}"))
        }
        let items: Items = get(&read, "items.ron")?;
        let weapons: Weapons = get(&read, "weapons.ron")?;
        let needs: Needs = get(&read, "needs.ron")?;
        let sounds: HashMap<Sound, SoundSpec> = get(&read, "noise.ron")?;
        let loot: Loot = get(&read, "loot.ron")?;
        let sight: Sight = get(&read, "sight.ron")?;
        let horde: horde::Tuning = get(&read, "horde.ron")?;
        let all = |what: &str, have: usize| if have == crate::ALL_ITEMS.len() { Ok(()) } else { Err(format!("{what}: описаны не все предметы")) };
        all("items.ron", items.items.len())?;
        let mut by_item = vec![];
        for i in crate::ALL_ITEMS {
            by_item.push(items.items[&i].clone());
        }
        let mut list = vec![];
        for s in SOUNDS {
            list.push(sounds.get(&s).cloned().ok_or(format!("noise.ron: нет звука {s:?}"))?);
        }
        if weapons.locks.last().is_none_or(|l| l.tool.is_some()) {
            return Err("weapons.ron: последний способ открыть замок должен обходиться без инструмента".into());
        }
        Ok(Rules {
            items: by_item,
            car: items.car,
            fists: weapons.fists,
            weapons: crate::ALL_ITEMS.iter().map(|i| weapons.weapons.get(i).cloned()).collect(),
            locks: weapons.locks,
            needs,
            sounds: list,
            loot,
            sight,
            horde,
        })
    }

    pub fn item(&self, i: Item) -> &ItemSpec {
        &self.items[i as usize]
    }
    pub fn weapon(&self, i: Item) -> Option<&Weapon> {
        self.weapons[i as usize].as_ref()
    }
    pub fn sound(&self, s: Sound) -> &SoundSpec {
        &self.sounds[s as usize]
    }
}
