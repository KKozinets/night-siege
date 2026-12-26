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
//!
//! Что пишет ход партии, читают на разных машинах и на разных языках. Поэтому там берут `code!`: он даёт не готовую
//! фразу, а ключ со вставками внутри обычной строки. Такая строка ходит по сети, лежит в сохранении и сверке одинаковой,
//! а словами её делает `read` у того, кто показывает.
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
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Default)]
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
    pub fn name(self) -> &'static str {
        KEYS[self.0 as usize]
    }
    /// Ключ со вставками вместо фразы, см. `read`.
    pub fn code(self, with: &[(&str, &dyn Display)]) -> String {
        let mut out = format!("{OPEN}{}", self.name());
        for (name, v) in with {
            _ = write!(out, "{NEXT}{name}={v}");
        }
        out.push(CLOSE);
        out
    }
    /// То же для середины фразы: с маленькой буквы там, где в языке так пишут.
    pub fn code_low(self) -> String {
        format!("{OPEN}{LOW}{}{CLOSE}", self.name())
    }
    /// Вставка из строки, записанной по этому ключу: `slot("…", "words")`.
    pub fn slot<'a>(self, coded: &'a str, name: &str) -> Option<&'a str> {
        let (mut deep, mut from) = (0, None);
        for (i, c) in coded.char_indices().filter(|_| self.wrote(coded)) {
            match c {
                OPEN => deep += 1,
                NEXT | CLOSE if deep == 1 => {
                    if let Some(from) = from {
                        return Some(&coded[from..i]);
                    }
                    from = coded[i + 1..].strip_prefix(name).filter(|s| c == NEXT && s.starts_with('=')).map(|_| i + name.len() + 2);
                }
                CLOSE => deep -= 1,
                _ => {}
            }
        }
        None
    }
    /// Написана ли строка по этому ключу.
    pub fn wrote(self, coded: &str) -> bool {
        coded.strip_prefix(OPEN).and_then(|s| s.strip_prefix(self.name())).is_some_and(|s| s.starts_with([NEXT, CLOSE]))
    }
}

/// Есть ли в строке хода партии что-то из этих ключей, хоть внутри вставки.
pub fn has(coded: &str, any: &[Key]) -> bool {
    coded.split(OPEN).skip(1).any(|s| any.iter().any(|k| s.strip_prefix(k.name()).is_some_and(|s| s.starts_with([NEXT, CLOSE]))))
}

const OPEN: char = '\u{1}';
const NEXT: char = '\u{2}';
const CLOSE: char = '\u{3}';
const LOW: char = '\u{4}';
/// Глубже вставки во вставках не бывает, а строка могла прийти от чужой программы.
const DEEP: usize = 6;

/// Строка из хода партии на выбранном языке. Обычный текст, например имя игрока, остаётся как есть.
pub fn read(s: &str) -> String {
    Reader { lang: current(), rest: s }.all(0)
}
/// Та же строка по-русски при любом языке.
pub fn read_base(s: &str) -> String {
    Reader { lang: 0, rest: s }.all(0)
}
struct Reader<'a> {
    lang: usize,
    rest: &'a str,
}
impl Reader<'_> {
    /// Читает до конца или до знака, который закрывает вставку.
    fn all(&mut self, deep: usize) -> String {
        let mut out = String::new();
        while let Some(k) = self.rest.find([OPEN, NEXT, CLOSE]) {
            out.push_str(&self.rest[..k]);
            self.rest = &self.rest[k..];
            if !self.rest.starts_with(OPEN) {
                if deep > 0 {
                    return out;
                }
                self.rest = &self.rest[1..];
                continue;
            }
            self.rest = &self.rest[1..];
            let words = self.one(deep + 1);
            if deep < DEEP {
                out.push_str(&words);
            }
        }
        out.push_str(std::mem::take(&mut self.rest));
        out
    }
    /// Ключ и его вставки.
    fn one(&mut self, deep: usize) -> String {
        let end = self.rest.find([OPEN, NEXT, CLOSE]).unwrap_or(self.rest.len());
        let (name, tail) = self.rest.split_at(end);
        self.rest = tail;
        let mut with: Vec<(&str, String)> = vec![];
        while let Some(s) = self.rest.strip_prefix(NEXT) {
            let Some((slot, tail)) = s.split_once('=') else { break };
            self.rest = tail;
            // Слишком глубокое читаем, чтобы не сбиться, но не показываем.
            with.push((slot, if deep > DEEP { self.skip() } else { self.all(deep) }));
        }
        self.rest = self.rest.strip_prefix(CLOSE).unwrap_or(self.rest);
        let (name, low) = name.strip_prefix(LOW).map_or((name, false), |n| (n, true));
        // Ключа нет, если строку писала другая сборка.
        let Ok(k) = KEYS.binary_search(&name) else { return "…".into() };
        let with: Vec<(&str, &dyn Display)> = with.iter().map(|(n, v)| (*n, v as &dyn Display)).collect();
        let text = fill_in(self.lang, TEXTS[self.lang][k], &with);
        if low { low_in(self.lang, &text) } else { text }
    }
    fn skip(&mut self) -> String {
        self.rest = "";
        String::new()
    }
}

/// Название посреди фразы: «Бинт» → «бинт». По-немецки существительные и там с большой.
pub fn low(text: &str) -> String {
    low_in(current(), text)
}
fn low_in(lang: usize, text: &str) -> String {
    if TEXTS[lang][key!("lang.low").0 as usize] == "yes" { text.to_lowercase() } else { text.into() }
}

/// Какую из форм слова взять при числе n: правило языка лежит в `lang.plural`.
fn form(lang: usize, n: &str) -> usize {
    let whole = n.trim_start_matches('-').parse::<u64>();
    match (TEXTS[lang][key!("lang.plural").0 as usize], whole) {
        ("none", _) => 0,
        ("one", Ok(1)) => 0,
        ("one", _) => 1,
        // Русское: 1 день, 2 дня, 5 дней. При дроби «1,5 дня».
        (_, Ok(n)) => match (n % 10, n % 100) {
            (1, k) if k != 11 => 0,
            (2..=4, k) if !(12..=14).contains(&k) => 1,
            _ => 2,
        },
        (_, Err(_)) => 1,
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

/// Подставить значения вместо `{имён}`, а вместо `{имя:день|дня|дней}` — форму слова при этом числе.
/// Незнакомое имя остаётся как было.
pub fn fill(text: &str, with: &[(&str, &dyn Display)]) -> String {
    fill_in(current(), text, with)
}
fn fill_in(lang: usize, text: &str, with: &[(&str, &dyn Display)]) -> String {
    let mut out = String::with_capacity(text.len() + 16);
    let mut rest = text;
    while let Some((head, tail)) = rest.split_once('{') {
        out.push_str(head);
        let Some((name, after)) = tail.split_once('}') else {
            out.push('{');
            rest = tail;
            continue;
        };
        let (slot, forms) = name.split_once(':').map_or((name, None), |(n, f)| (n, Some(f)));
        match (with.iter().find(|w| w.0 == slot), forms) {
            (Some(w), None) => _ = write!(out, "{}", w.1),
            (Some(w), Some(f)) => out.push_str(f.split('|').nth(form(lang, &w.1.to_string())).unwrap_or_default()),
            (None, _) => _ = write!(out, "{{{name}}}"),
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
pub fn local(group: List, name: &str) -> &str {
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
/// Строка для хода партии: ключ со вставками, а не готовая фраза. Записывается так же, как `t!`, читает её `read`.
#[macro_export]
macro_rules! code {
    ($k:expr) => { const { $crate::Key::of($k, &[]) }.code(&[]) };
    ($k:expr, $($rest:tt)+) => { $crate::coded!(@ $k; []; $($rest)+,) };
}
#[doc(hidden)]
#[macro_export]
macro_rules! coded {
    (@ $k:expr; [$(($n:ident $e:expr))*]; $(,)?) => {
        const { $crate::Key::of($k, &[$(stringify!($n)),*]) }.code(&[$((stringify!($n), &$e as &dyn ::std::fmt::Display)),*])
    };
    (@ $k:expr; [$($done:tt)*]; $n:ident = $e:expr, $($rest:tt)*) => { $crate::coded!(@ $k; [$($done)* ($n $e)]; $($rest)*) };
    (@ $k:expr; [$($done:tt)*]; $n:ident, $($rest:tt)*) => { $crate::coded!(@ $k; [$($done)* ($n $n)]; $($rest)*) };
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

    /// Формы слова при числе и запись ключом вместо фразы.
    #[test]
    fn numbers_choose_the_word() {
        let day = |n: &dyn Display| fill("{n} {n:день|дня|дней}", &[("n", n)]);
        assert_eq!([1, 3, 5, 11, 12, 21, 112].map(|n| day(&n)), ["1 день", "3 дня", "5 дней", "11 дней", "12 дней", "21 день", "112 дней"]);
        assert_eq!(day(&"1,5"), "1,5 дня");
    }

    #[test]
    fn coded_text_is_read_back() {
        let name = key!("item.Can").code_low();
        let line = code!("say.found", name = format!("{name}, 2"));
        assert_eq!(read(&line), "Нашли: консервы, 2");
        assert!(key!("say.found", name).wrote(&line) && !key!("say.took", name).wrote(&line));
        assert_eq!(key!("say.hive", words).slot(&code!("say.hive", words = code!("voice.drive_wait", to = "на юг")), "words").map(read).as_deref(), Some("Гоним его на юг. Там уже ждут."));
        assert!(has(&format!("{line}{}", code!("hint.prop")), &[key!("hint.prop")]) && !has(&line, &[key!("hint.prop")]));
        assert_eq!(read(&format!("Аня: {line}.")), "Аня: Нашли: консервы, 2.");
        // Чужое и испорченное не роняет и не зацикливает.
        for bad in ["\u{1}", "\u{1}нет.такого\u{3}", "\u{1}say.found\u{2}name", "\u{3}\u{2}", "\u{1}say.found\u{2}name=\u{1}say.found"] {
            read(bad);
        }
        read(&"\u{1}say.found\u{2}name=".repeat(20_000));
        assert_eq!(read("просто текст"), "просто текст");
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
