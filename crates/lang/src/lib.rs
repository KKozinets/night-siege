//! Тексты игры. Лежат в папке lang/, по папке на язык, и зашиваются в программу при сборке: отдельных файлов рядом нет.
//! Как они записаны и как добавить язык, сказано в lang/README.md.
//!
//! ```
//! use lang::{key, list, t};
//! let quit: &str = t!("lang.name");
//! const NAME: lang::Key = key!("lang.name");
//! assert_eq!(NAME.text(), quit);
//! ```
//! Опечатка в ключе или забытая вставка не соберётся. Текст нужен только человеку и модели: на ход партии, сверку
//! и сохранения он не влияет. Где слово всё-таки лежит в состоянии (имена домов и улиц), берут `base!` — оно одно
//! на всех языках, — а показывают через `local`.
use std::fmt::{Display, Write};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

include!(concat!(env!("OUT_DIR"), "/texts.rs"));

static NOW: AtomicUsize = AtomicUsize::new(0);

/// Коды языков: имена папок в lang/. Первый — русский.
pub fn codes() -> &'static [&'static str] {
    &CODES
}
/// Номер выбранного языка в `codes`.
pub fn current() -> usize {
    NOW.load(Relaxed)
}
/// Как язык называет себя сам.
pub fn own_name(n: usize) -> &'static str {
    TEXTS[n][key!("lang.name").0 as usize]
}
/// Выбрать язык. Незнакомый код оставляет прежний.
pub fn choose(code: &str) -> bool {
    let n = CODES.iter().position(|c| *c == code);
    if let Some(n) = n {
        NOW.store(n, Relaxed);
    }
    n.is_some()
}
/// Чего не хватает в переводах. Пусто, если всё на месте.
pub fn problems() -> &'static [&'static str] {
    PROBLEMS
}
/// Все ключи по алфавиту.
pub fn keys() -> &'static [&'static str] {
    &KEYS
}

/// Один текст. Номер верен только в этой сборке: в сохранения и в сеть его не пишут.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub struct Key(u16);

impl Key {
    /// Ключ, если он есть: для таблиц, где текст бывает не у всех. Вставок в таком тексте быть не должно.
    pub const fn find(name: &str) -> Option<Key> {
        let k = seek(name);
        if k < COUNT && same(KEYS[k], name) { Some(Key::of(name, &[])) } else { None }
    }
    /// Ключ, проверенный при сборке: есть ли такой и те ли у него вставки. Обычно его зовут через `t!` и `key!`.
    pub const fn of(name: &str, slots: &[&str]) -> Key {
        let k = seek(name);
        if k == COUNT || !same(KEYS[k], name) {
            panic!("такого ключа нет в lang/ru");
        }
        let want = SLOTS[k];
        assert!(want.len() == slots.len(), "в тексте другое число вставок");
        let mut i = 0;
        while i < slots.len() {
            let mut j = 0;
            while j < want.len() && !same(want[j], slots[i]) {
                j += 1;
            }
            assert!(j < want.len(), "вставки с таким именем в тексте нет");
            i += 1;
        }
        Key(k as u16)
    }
    /// Текст на выбранном языке, вставки как есть.
    pub fn text(self) -> &'static str {
        TEXTS[current()][self.0 as usize]
    }
    /// Русский текст при любом языке.
    pub fn base(self) -> &'static str {
        TEXTS[0][self.0 as usize]
    }
    /// Начало текста до первой вставки: по нему узнают готовую строку.
    pub fn head(self) -> &'static str {
        self.text().split('{').next().unwrap_or_default()
    }
    /// Конец текста после последней вставки.
    pub fn tail(self) -> &'static str {
        self.text().rsplit('}').next().unwrap_or_default()
    }
    /// Текст со вставками.
    pub fn fill(self, with: &[(&str, &dyn Display)]) -> String {
        fill(self.text(), with)
    }
}

/// Подпись: текст по ключу или то, что на всех языках пишут одинаково (E, Esc, 50%).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Word {
    Same(&'static str),
    Of(Key),
}
impl Word {
    pub fn text(self) -> &'static str {
        match self {
            Word::Same(s) => s,
            Word::Of(k) => k.text(),
        }
    }
}

/// Подставить значения вместо `{имён}`. Незнакомое имя остаётся как было.
pub fn fill(text: &str, with: &[(&str, &dyn Display)]) -> String {
    let mut out = String::with_capacity(text.len() + 16);
    let mut rest = text;
    while let Some((head, tail)) = rest.split_once('{') {
        out.push_str(head);
        let Some((name, after)) = tail.split_once('}') else {
            out.push('{');
            rest = tail;
            continue;
        };
        match with.iter().find(|w| w.0 == name) {
            Some(w) => _ = write!(out, "{}", w.1),
            None => _ = write!(out, "{{{name}}}"),
        }
        rest = after;
    }
    out + rest
}

/// Все тексты одной группы: `[группа]` в файле языка вместе с `[группа.подгруппа]`.
#[derive(Clone, Copy, Debug)]
pub struct List {
    from: u16,
    len: u16,
}
impl List {
    pub const fn of(group: &str) -> List {
        let from = seek(group);
        let mut to = from;
        while to < COUNT && within(KEYS[to], group) {
            to += 1;
        }
        assert!(to > from, "такой группы нет в lang/ru");
        List { from: from as u16, len: (to - from) as u16 }
    }
    // Пустой группы не бывает, это проверено в `of`.
    #[allow(clippy::len_without_is_empty)]
    pub const fn len(self) -> usize {
        self.len as usize
    }
    /// Текст по номеру от нуля.
    pub const fn key(self, n: usize) -> Key {
        assert!(n < self.len as usize);
        Key(self.from + n as u16)
    }
    pub fn keys(self) -> impl ExactSizeIterator<Item = Key> + DoubleEndedIterator + Clone {
        (self.from..self.from + self.len).map(Key)
    }
}

/// Имя из состояния партии на выбранном языке: ищет русский текст в группе. Чего там нет, возвращает как есть.
pub fn local<'a>(group: List, name: &'a str) -> &'a str {
    if current() == 0 { name } else { group.keys().find(|k| k.base() == name).map_or(name, |k| k.text()) }
}

/// Место первого ключа не меньше name.
const fn seek(name: &str) -> usize {
    let (mut from, mut to) = (0, COUNT);
    while from < to {
        let mid = (from + to) / 2;
        if less(KEYS[mid], name) { from = mid + 1 } else { to = mid }
    }
    from
}
const fn less(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let mut i = 0;
    while i < a.len() && i < b.len() {
        if a[i] != b[i] {
            return a[i] < b[i];
        }
        i += 1;
    }
    a.len() < b.len()
}
const fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && !less(a, b) && !less(b, a)
}
/// Ключ лежит в группе или её подгруппе: `группа.имя`.
const fn within(key: &str, group: &str) -> bool {
    let (k, g) = (key.as_bytes(), group.as_bytes());
    if k.len() <= g.len() || k[g.len()] != b'.' {
        return false;
    }
    let mut i = 0;
    while i < g.len() {
        if k[i] != g[i] {
            return false;
        }
        i += 1;
    }
    true
}

/// Текст по ключу: `t!("menu.quit")` — строка, `t!("hint.take", name, n = d.n)` — со вставками.
#[macro_export]
macro_rules! t {
    ($k:expr) => { const { $crate::Key::of($k, &[]) }.text() };
    ($k:expr, $($rest:tt)+) => { $crate::filled!(@ $k; []; $($rest)+,) };
}
#[doc(hidden)]
#[macro_export]
macro_rules! filled {
    (@ $k:expr; [$(($n:ident $e:expr))*]; $(,)?) => {
        const { $crate::Key::of($k, &[$(stringify!($n)),*]) }.fill(&[$((stringify!($n), &$e as &dyn ::std::fmt::Display)),*])
    };
    (@ $k:expr; [$($done:tt)*]; $n:ident = $e:expr, $($rest:tt)*) => { $crate::filled!(@ $k; [$($done)* ($n $e)]; $($rest)*) };
    (@ $k:expr; [$($done:tt)*]; $n:ident, $($rest:tt)*) => { $crate::filled!(@ $k; [$($done)* ($n $n)]; $($rest)*) };
}
/// Ключ для таблиц, `const` и `static`. Вставки, если есть, перечисляются: `key!("scrawl.nest", floor)`.
#[macro_export]
macro_rules! key {
    ($k:expr $(, $n:ident)*) => { const { $crate::Key::of($k, &[$(stringify!($n)),*]) } };
}
/// Все тексты группы.
#[macro_export]
macro_rules! list {
    ($g:expr) => { const { $crate::List::of($g) } };
}
/// Русский текст при любом языке: имена, которые лежат в состоянии партии.
#[macro_export]
macro_rules! base {
    ($k:expr) => { $crate::key!($k).base() };
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Переводы полные, без лишнего и с теми же вставками, что в русском.
    #[test]
    fn translations_are_complete() {
        assert!(problems().is_empty(), "{}", problems().join("\n"));
    }

    /// Интерфейс узнаёт клавиши в подсказках по словам группы `mark`: перевод обязан их сохранить.
    #[test]
    fn marks_stay_in_hints() {
        let marks: Vec<usize> = (0..COUNT).filter(|k| within(KEYS[*k], "mark")).collect();
        for all in &TEXTS[1..] {
            for k in (0..COUNT).filter(|k| ["hint", "say", "about"].iter().any(|g| within(KEYS[*k], g))) {
                for &m in marks.iter().filter(|m| TEXTS[0][k].contains(TEXTS[0][**m])) {
                    assert!(all[k].contains(all[m]), "{}: нет слов {:?} ({})", KEYS[k], all[m], KEYS[m]);
                }
            }
        }
    }

    #[test]
    fn slots_are_filled() {
        assert_eq!(fill("{n} из {max}, {n}", &[("n", &3), ("max", &"пяти")]), "3 из пяти, 3");
        assert_eq!(fill("{кто}? {", &[]), "{кто}? {");
        assert_eq!(fill("без вставок", &[("n", &1)]), "без вставок");
    }

    /// Ни один текст не пуст: пустая строка в файле — забытый перевод.
    #[test]
    fn nothing_is_empty() {
        for (code, all) in CODES.iter().zip(&TEXTS) {
            let empty: Vec<_> = KEYS.iter().zip(all).filter(|t| t.1.trim().is_empty()).map(|t| t.0).collect();
            assert!(empty.is_empty(), "{code}: {empty:?}");
        }
    }

    #[test]
    fn unknown_language_changes_nothing() {
        assert!(!choose("нет такого") && current() == 0);
        assert!(choose("ru") && own_name(0) == "Русский");
    }
}
