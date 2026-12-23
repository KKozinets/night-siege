//! Сохранение и загрузка партии. Описание для клиента и сервера — docs/saves.md.
//!
//! Файл хранит не город, а сид, сверку города и всё, что в партии изменилось.
//! Новое поле в состоянии игры не может потеряться молча:
//! - поле в `Game`, `City` или `Nav` не даст собрать проект, пока о нём не решат в `state.rs`, `city.rs`, `world`;
//! - поле в любой вложенной структуре меняет раскладку, и падает тест `layout_is_recorded`;
//! - файл с другой раскладкой не читается вообще, а не читается со сдвигом.
mod layout;
mod record;
mod records;
mod shelf;
mod state;

use lang::t;
pub use layout::layout;
pub use record::{Recorder, Replay, Verdict};
pub use records::{Entry, Place, Records, TOP};
pub use shelf::{AUTO, AUTO_EVERY, Loaded, Shelf, Slot, home, now};
pub use state::{Blocks, Meta, Seat, VERSION, meta, pack, unpack};

use std::fmt;

/// Почему сохранение не записалось или не прочиталось. `Display` — готовый текст для игрока.
#[derive(Clone, PartialEq, Debug)]
pub enum Error {
    /// Это не файл игры.
    Foreign,
    /// Файл от другой версии игры.
    Version,
    /// Файл повреждён. Внутри — подробность для журнала.
    Broken(String),
    /// Запись партии сделана с другими данными игры, точного повтора не будет.
    Rules,
    /// Генератор строит по этому сиду другой город.
    City,
    /// Партия изменила то, что сохранение считает постоянным. Ошибка программы, не игрока.
    Unknown(&'static str),
    Io(String),
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Error::Foreign => f.write_str(t!("save.fail.foreign")),
            Error::Version => f.write_str(t!("save.fail.version")),
            Error::Broken(_) => f.write_str(t!("save.fail.broken")),
            Error::Rules => f.write_str(t!("save.fail.rules")),
            Error::City => f.write_str(t!("save.fail.city")),
            Error::Unknown(what) => f.write_str(&t!("save.fail.unknown", what)),
            Error::Io(e) => f.write_str(&t!("save.fail.io", e)),
        }
    }
}
impl std::error::Error for Error {}
