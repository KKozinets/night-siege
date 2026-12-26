//! Партия целиком: настройки, цель, прожитое время, итог.
//! Границы настроек и уровни сложности лежат в data/modes.ron.
use crate::*;

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug, Default, Serialize, Deserialize)]
pub enum Difficulty {
    Easy,
    #[default]
    Normal,
    Hard,
}
pub const DIFFICULTIES: [Difficulty; 3] = [Difficulty::Easy, Difficulty::Normal, Difficulty::Hard];

/// Настройки партии. Вместе с версией игры и тайной сервера (`Game::start_secret`) полностью задают её начало.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Setup {
    pub seed: u64,
    /// Размер города: на одном сиде города разного размера разные.
    #[serde(default)]
    pub size: Size,
    /// Минут на игровые сутки.
    pub day: f32,
    /// Во сколько раз стай больше обычного.
    pub density: f32,
    pub difficulty: Difficulty,
    /// Чем партия кончается. В рекордах до самолёта этого поля нет: там продержаться.
    #[serde(default = "Aim::old")]
    pub aim: Aim,
}

/// Цель партии.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug, Default, Serialize, Deserialize)]
pub enum Aim {
    /// Улететь на самолёте войсковой части: сюжет, docs/story.md.
    #[default]
    Plane,
    /// Продержаться как можно дольше.
    Hold,
    /// Починить машину и уехать (P-02). Игроку не предлагается.
    Car,
}
impl Aim {
    fn old() -> Self {
        Aim::Hold
    }
}
/// Что игрок выбирает в меню. Машины здесь нет: режим убран, код остался для старых сохранений и проверок.
pub const AIMS: [Aim; 2] = [Aim::Plane, Aim::Hold];

impl Setup {
    /// Обычные настройки на этом сиде.
    pub fn new(seed: u64, r: &Rules) -> Self {
        Setup { seed, size: Size::default(), day: r.modes.day.usual, density: r.modes.density.usual, difficulty: Difficulty::default(), aim: Aim::default() }
    }

    /// Можно ли начать партию с такими настройками. Ошибка — готовый текст для экрана.
    pub fn check(&self, r: &Rules) -> Result<(), String> {
        for (what, v, s) in [("Длина суток в минутах", self.day, &r.modes.day), ("Плотность улья", self.density, &r.modes.density)] {
            // NaN тоже не проходит.
            if !(s.min..=s.max).contains(&v) {
                return Err(format!("{what}: {v}, а можно от {} до {}", s.min, s.max));
            }
        }
        Ok(())
    }

    /// Секунд на игровой час.
    pub fn hour(&self) -> f32 {
        self.day * 60.0 / 24.0
    }

    /// Сколько стай ставить в начале: в большом городе их больше, чтобы на улицах было так же людно.
    pub fn groups(&self) -> usize {
        (horde::GROUPS as f32 * self.density * self.size.share()).round().max(1.0) as usize
    }
}

/// Сверка только что построенного города. Если она совпала, генератор тот же, и город можно не передавать и не хранить.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug, Serialize, Deserialize)]
pub struct Origin {
    pub blocks: u64,
    /// Дома, квартиры, ящики и прочее, что в партии не меняется.
    pub city: u64,
    pub links: u64,
}
impl Origin {
    pub(crate) fn new(c: &City, links: &[u16]) -> Self {
        let mut d = Digest::default();
        c.w.digest(&mut d);
        Origin { blocks: d.value(), city: 0, links: 0 }.fixed(c, links)
    }
    /// Пересчитать всё, кроме блоков: они в партии меняются.
    fn fixed(self, c: &City, links: &[u16]) -> Self {
        let (mut city, mut steps) = (Digest::default(), Digest::default());
        c.digest(&mut city);
        // То, что открылось в партии, повторит `relink` при загрузке.
        links.iter().for_each(|&l| steps.put(if l == crate::ways::LATE { FAR } else { l } as u64));
        Origin { city: city.value(), links: steps.value(), ..self }
    }
}
impl Game {
    /// То, что в партии меняться не должно, не изменилось. Сохранение проверяет это перед записью:
    /// иначе изменение молча потеряется.
    pub fn intact(&self) -> bool {
        self.origin == self.origin.fixed(&self.c, &self.links[..self.nav.base()])
    }
}

/// Как прошла партия для одного человека.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Fate {
    /// Сколько секунд он продержался.
    pub lived: f64,
    pub kills: u32,
    /// Отчего выбыл. None — до конца на ногах.
    pub cause: Option<Cause>,
    /// Улетел на самолёте.
    #[serde(default)]
    pub flown: bool,
}

/// Итог партии для последнего экрана и таблицы рекордов.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Summary {
    pub setup: Setup,
    pub end: End,
    /// Сколько секунд продержался последний из людей.
    pub lived: f64,
    /// На какой день по игровому календарю всё кончилось, счёт с первого.
    pub day: u32,
    pub kills: u32,
    /// Сколько ящиков обыскали все вместе.
    pub searched: usize,
    /// По номеру игрока.
    pub players: Vec<Fate>,
}

impl Game {
    /// Цель партии словами: для меню и первых минут игры.
    pub fn goal(&self) -> &str {
        self.rules.modes.goal(self.setup.aim)
    }

    /// Итог, когда партия кончилась.
    pub fn summary(&self) -> Option<Summary> {
        self.end.map(|e| self.account(e))
    }
    /// Итог, который будет после финальной сцены. Пока она идёт, партия стоит, поэтому он известен с её первой секунды.
    pub fn fate(&self) -> Option<Summary> {
        self.flight.map(|_| self.account(End::Won))
    }
    fn account(&self, end: End) -> Summary {
        Summary {
            setup: self.setup,
            end,
            lived: self.lived,
            day: self.day,
            kills: self.kills(),
            searched: self.opened.len(),
            players: self.players.iter().enumerate().map(|(k, p)| Fate { flown: self.story.flown.get(k).is_some_and(|f| *f), lived: p.fell.unwrap_or(self.lived), kills: p.kills, cause: p.health.cause.filter(|_| p.down) }).collect(),
        }
    }

    /// Ход времени: секунды партии, часы и календарь.
    pub(crate) fn pass(&mut self, dt: f32) {
        self.time += dt;
        self.lived += dt as f64;
        let was = self.clock;
        self.clock = (self.clock + dt / self.setup.hour()) % 24.0;
        if self.clock < was {
            self.day += 1;
        }
    }
}

/// Прожитое время словами: «2 ч 05 мин», «7 мин 09 с», «42 с».
pub fn span(secs: f64) -> String {
    let s = secs.max(0.0) as u64;
    match (s / 3600, s / 60 % 60, s % 60) {
        (0, 0, s) => format!("{s} с"),
        (0, m, s) => format!("{m} мин {s:02} с"),
        (h, m, _) => format!("{h} ч {m:02} мин"),
    }
}
