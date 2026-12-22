//! Рекорды: лучшие партии на этом компьютере. Файл текстовый, records.ron.
//! Рекорды переживают обновления игры: новым полям `Summary`, `Fate` и `Setup` нужен `#[serde(default)]`,
//! иначе старая таблица не прочитается.
use crate::Error;
use crate::shelf::{home, write_whole};
use serde::{Deserialize, Serialize};
use sim::{End, Setup, Summary};
use std::path::{Path, PathBuf};

/// Сколько партий помнит таблица при одних настройках.
pub const TOP: usize = 10;

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Entry {
    /// Когда партия кончилась: секунды с начала 1970 года.
    pub at: u64,
    pub summary: Summary,
}

/// Чем партия стала для таблицы.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Place {
    /// Место с первого; None — в таблицу не попала.
    pub rank: Option<usize>,
    /// Лучший прежний результат при тех же настройках, секунды.
    pub before: Option<f64>,
}
impl Place {
    /// Новый рекорд.
    pub fn best(self) -> bool {
        self.rank == Some(1)
    }
}

#[derive(Default, Debug)]
pub struct Records {
    list: Vec<Entry>,
}

/// Сравнивать честно только партии с одинаковыми настройками и числом людей; сид — это просто другой город.
fn alike(a: (&Setup, usize), b: (&Setup, usize)) -> bool {
    Setup { seed: b.0.seed, ..*a.0 } == *b.0 && a.1 == b.1
}
/// Чем больше, тем лучше: продержаться дольше, а в «Побеге» — уехать, и быстрее.
fn score(s: &Summary) -> (bool, f64) {
    if s.end == End::Won { (true, -s.lived) } else { (false, s.lived) }
}
fn order(a: &Summary, b: &Summary) -> std::cmp::Ordering {
    let (a, b) = (score(a), score(b));
    b.0.cmp(&a.0).then(b.1.total_cmp(&a.1))
}

impl Records {
    pub fn path() -> PathBuf {
        home().join("records.ron")
    }

    /// Нет файла — таблица пустая. Испорченный файл — ошибка: молча начать с нуля значит стереть рекорды.
    pub fn load(path: &Path) -> Result<Self, Error> {
        match std::fs::read_to_string(path) {
            Ok(t) => ron::from_str(&t).map(|list| Records { list }).map_err(|e| Error::Broken(e.to_string())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Records::default()),
            Err(e) => Err(Error::Io(e.to_string())),
        }
    }

    pub fn save(&self, path: &Path) -> Result<(), Error> {
        let text = ron::ser::to_string_pretty(&self.list, ron::ser::PrettyConfig::default()).map_err(|e| Error::Broken(e.to_string()))?;
        write_whole(path, text.as_bytes(), None)
    }

    /// Таблица для этих настроек, лучшие сверху.
    pub fn top(&self, setup: &Setup, players: usize) -> Vec<&Entry> {
        self.list.iter().filter(|e| alike((&e.summary.setup, e.summary.players.len()), (setup, players))).collect()
    }

    /// Записать итог партии. В одном городе хранится только лучший результат:
    /// партия, доигранная заново с сохранения, не занимает вторую строку.
    pub fn add(&mut self, s: Summary, at: u64) -> Place {
        let key = (s.setup, s.players.len());
        let before = self.top(&key.0, key.1).first().map(|e| e.summary.lived);
        let same = |e: &Entry| alike((&e.summary.setup, e.summary.players.len()), (&key.0, key.1));
        let city = |e: &Entry| same(e) && e.summary.setup.seed == key.0.seed;
        if self.list.iter().any(|e| city(e) && order(&e.summary, &s).is_le()) {
            return Place { rank: None, before };
        }
        self.list.retain(|e| !city(e));
        self.list.push(Entry { at, summary: s });
        self.list.sort_by(|a, b| order(&a.summary, &b.summary).then(a.at.cmp(&b.at)));
        let mut n = 0;
        let mut rank = None;
        self.list.retain(|e| {
            if !same(e) {
                return true;
            }
            n += 1;
            if city(e) {
                rank = Some(n).filter(|&n| n <= TOP);
            }
            n <= TOP
        });
        Place { rank, before }
    }
}
