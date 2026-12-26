//! Папка сохранений: запись без риска потерять старое, список, загрузка.
use crate::{Blocks, Error, Meta, Seat, meta, pack, unpack};
use sim::{Game, Rules};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Ячейка автосохранения.
pub const AUTO: &str = "auto";
/// Через сколько секунд партии сохранять самим (M-07).
pub const AUTO_EVERY: f64 = 300.0;

const EXT: &str = "nsave";
/// Прошлая запись той же ячейки.
const OLD: &str = "nsave-old";

#[derive(Clone)]
pub struct Shelf {
    dir: PathBuf,
}

/// Строка в списке сохранений.
#[derive(Clone, PartialEq, Debug)]
pub struct Slot {
    /// Имя ячейки для `read`, `write` и `remove`.
    pub slot: String,
    /// Когда записан файл, секунды с начала 1970 года: у повреждённого сохранения другого времени нет.
    pub at: u64,
    /// Описание или причина, почему сохранение не открыть.
    pub meta: Result<Meta, Error>,
}

/// Загруженная партия.
pub struct Loaded {
    pub game: Game,
    pub meta: Meta,
    pub blocks: Blocks,
    /// Последний файл оказался повреждён, взята предыдущая запись: об этом стоит сказать игроку.
    pub older: bool,
}

/// Папка игры в профиле пользователя Windows. Без профиля — рядом с игрой.
pub fn home() -> PathBuf {
    std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_default().join("Night Siege")
}
/// Секунды с начала 1970 года.
pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn io(e: std::io::Error) -> Error {
    Error::Io(e.to_string())
}

/// Файл не прочитать, поможет прошлая запись. Партию из другой версии игры она не спасёт.
fn spare(e: &Error) -> bool {
    matches!(e, Error::Broken(_) | Error::Foreign | Error::Io(_))
}

/// Записать файл целиком или никак: выключение компьютера посреди записи не портит старый. old — куда скопировать прошлую запись.
pub(crate) fn write_whole(path: &Path, data: &[u8], old: Option<&Path>) -> Result<(), Error> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(io)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let mut f = fs::File::create(&tmp).map_err(io)?;
    f.write_all(data).and_then(|_| f.sync_all()).map_err(io)?;
    drop(f);
    if let Some(old) = old.filter(|_| path.exists()) {
        // Копия, а не перенос: сохранение есть на месте в любой момент, даже если питание пропадёт между строками.
        fs::copy(path, old).map_err(io)?;
    }
    fs::rename(&tmp, path).map_err(io)
}

impl Default for Shelf {
    fn default() -> Self {
        Shelf::at(home().join("saves"))
    }
}

impl Shelf {
    pub fn at(dir: impl Into<PathBuf>) -> Self {
        Shelf { dir: dir.into() }
    }

    /// Папка рядом с сохранениями.
    pub fn beside(&self, name: &str) -> PathBuf {
        self.dir.with_file_name(name)
    }

    fn path(&self, slot: &str, ext: &str) -> Result<PathBuf, Error> {
        // Имя ячейки приходит и из сети: наружу из папки оно выводить не должно.
        if slot.is_empty() || !slot.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            return Err(Error::Io(format!("недопустимое имя ячейки «{slot}»")));
        }
        Ok(self.dir.join(slot).with_extension(ext))
    }

    /// Свободная ячейка для нового сохранения.
    pub fn free(&self) -> String {
        (1..).map(|n| format!("save-{n}")).find(|s| !self.dir.join(s).with_extension(EXT).exists()).expect("номеров хватает")
    }

    /// Сохранить партию. name — подпись, которую видит игрок, seats — места игроков, если партия сетевая.
    pub fn write(&self, slot: &str, g: &Game, name: &str, seats: &[Seat], blocks: &Blocks) -> Result<(), Error> {
        self.store(slot, &pack(g, &Meta { seats: seats.to_vec(), ..Meta::new(g, name, now()) }, blocks)?)
    }
    /// Положить в ячейку готовый файл, см. `Draft::file`.
    pub fn store(&self, slot: &str, data: &[u8]) -> Result<(), Error> {
        let (path, old) = (self.path(slot, EXT)?, self.path(slot, OLD)?);
        // Испорченный файл не должен лечь поверх целой прошлой записи: до конца этой она единственная.
        let whole = fs::read(&path).is_ok_and(|b| crate::meta(&b).is_ok());
        write_whole(&path, data, whole.then_some(old.as_path()))
    }

    pub fn read(&self, slot: &str, rules: Rules) -> Result<Loaded, Error> {
        let open = |ext, rules, older| {
            let data = fs::read(self.path(slot, ext)?).map_err(io)?;
            let (game, meta, blocks) = unpack(&data, rules)?;
            Ok(Loaded { game, meta, blocks, older })
        };
        open(EXT, rules.clone(), false).or_else(|e| if spare(&e) { open(OLD, rules, true).map_err(|_| e) } else { Err(e) })
    }

    /// Все сохранения, новые сверху; те, что не открыть, — в конце.
    pub fn list(&self) -> Result<Vec<Slot>, Error> {
        let dir = match fs::read_dir(&self.dir) {
            Ok(d) => d,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
            Err(e) => return Err(io(e)),
        };
        let mut all = vec![];
        for f in dir {
            let f = f.map_err(io)?;
            let path = f.path();
            if path.extension().is_some_and(|e| e == EXT) {
                let slot = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                let at = f.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
                let about = |p: &Path| fs::read(p).map_err(io).and_then(|b| meta(&b));
                // Испорченную запись при открытии заменит прошлая, поэтому и описание берётся из неё.
                let meta = about(&path).or_else(|e| if spare(&e) { about(&path.with_extension(OLD)).map_err(|_| e) } else { Err(e) });
                // Время записи внутри файла вернее: дата файла меняется при копировании.
                all.push(Slot { slot, at: meta.as_ref().map_or(at, |m| m.at), meta });
            }
        }
        all.sort_by_key(|s| (s.meta.is_err(), std::cmp::Reverse(s.at), s.slot.clone()));
        Ok(all)
    }

    /// Удалить сохранение вместе с прошлой записью.
    pub fn remove(&self, slot: &str) -> Result<(), Error> {
        for ext in [EXT, OLD] {
            match fs::remove_file(self.path(slot, ext)?) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(io(e)),
                _ => {}
            }
        }
        Ok(())
    }
}
