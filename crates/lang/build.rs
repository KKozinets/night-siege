//! Собирает тексты из папки lang/ в таблицу. Главный язык — ru: его ключи задают список, остальные языки равняются на него.
//! Испорченный русский файл останавливает сборку, ошибки перевода складываются в PROBLEMS и ловятся тестом:
//! игра и с недоделанным переводом собирается, а недостающее показывает по-русски.
use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::Path;

const MAIN: &str = "ru";
type Texts = BTreeMap<String, String>;

fn main() {
    let root = Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../lang");
    println!("cargo::rerun-if-changed={}", root.display());
    let mut bad = vec![];
    let ru = read(&root.join(MAIN), &mut bad);
    bad.extend(odd_forms(&ru));
    assert!(bad.is_empty(), "lang/{MAIN}: {}", bad.join("; "));
    let mut others: Vec<(String, Texts)> = vec![];
    for dir in std::fs::read_dir(&root).expect("папка lang").flatten().map(|d| d.path()).filter(|p| p.is_dir() && !p.ends_with(MAIN)) {
        let code = dir.file_name().unwrap().to_string_lossy().into_owned();
        let mut wrong = vec![];
        let t = read(&dir, &mut wrong);
        wrong.extend(ru.keys().filter(|k| !t.contains_key(*k)).map(|k| format!("нет ключа {k}")));
        for (k, v) in &t {
            match ru.get(k) {
                None => wrong.push(format!("лишний ключ {k}")),
                Some(r) if slots(r) != slots(v) => wrong.push(format!("{k}: вставки {:?}, а в русском {:?}", slots(v), slots(r))),
                _ => {}
            }
        }
        wrong.extend(odd_forms(&t));
        bad.extend(wrong.into_iter().map(|w| format!("lang/{code}: {w}")));
        others.push((code, t));
    }
    others.sort_by(|a, b| a.0.cmp(&b.0));

    let mut out = String::new();
    let n = ru.len();
    writeln!(out, "pub const COUNT: usize = {n};").unwrap();
    writeln!(out, "pub static KEYS: [&str; COUNT] = {:?};", ru.keys().collect::<Vec<_>>()).unwrap();
    writeln!(out, "pub static SLOTS: [&[&str]; COUNT] = [").unwrap();
    ru.values().for_each(|v| writeln!(out, "&{:?},", slots(v)).unwrap());
    writeln!(out, "];\npub static CODES: [&str; {}] = {:?};", others.len() + 1, [MAIN].into_iter().chain(others.iter().map(|o| &o.0[..])).collect::<Vec<_>>()).unwrap();
    writeln!(out, "pub static TEXTS: [[&str; COUNT]; {}] = [{:?},", others.len() + 1, ru.values().collect::<Vec<_>>()).unwrap();
    for (_, t) in &others {
        writeln!(out, "{:?},", ru.iter().map(|(k, v)| t.get(k).unwrap_or(v)).collect::<Vec<_>>()).unwrap();
    }
    writeln!(out, "];\npub static PROBLEMS: &[&str] = &{bad:?};").unwrap();
    std::fs::write(Path::new(&std::env::var("OUT_DIR").unwrap()).join("texts.rs"), out).unwrap();
}

/// Все файлы одного языка. Как они записаны, сказано в lang/README.md.
fn read(dir: &Path, bad: &mut Vec<String>) -> Texts {
    let mut all = Texts::new();
    let mut files: Vec<_> = std::fs::read_dir(dir).expect("папка языка").flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "txt")).collect();
    files.sort();
    for f in files {
        let name = f.file_name().unwrap().to_string_lossy().into_owned();
        let text = std::fs::read_to_string(&f).expect("файл языка в UTF-8");
        let text = text.trim_start_matches('\u{feff}');
        let (mut group, mut items, mut last) = (String::new(), BTreeMap::new(), None);
        for (n, line) in text.lines().enumerate() {
            let mut wrong = |what: &str| bad.push(format!("{name}, строка {}: {what}", n + 1));
            let line = line.trim_end();
            if line.is_empty() || line.starts_with('#') {
                last = None;
                continue;
            }
            // Продолжение длинного текста: каждая строка после черты.
            if let Some(more) = line.strip_prefix('|') {
                match last.as_ref().and_then(|k: &String| all.get_mut(k)) {
                    Some(v) => {
                        if !v.is_empty() {
                            v.push('\n');
                        }
                        v.push_str(&clean(more.strip_prefix(' ').unwrap_or(more)));
                    }
                    None => wrong("продолжать нечего"),
                }
                continue;
            }
            if let Some(g) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                group = g.trim().into();
                continue;
            }
            let (key, value) = if let Some(v) = line.strip_prefix("- ") {
                let k: &mut usize = items.entry(group.clone()).or_default();
                *k += 1;
                // Нули впереди держат порядок: ключи лежат по алфавиту.
                (format!("{:03}", *k), v)
            } else if let Some((k, v)) = line.split_once('=') {
                (k.trim().to_string(), v)
            } else {
                wrong("нужно «ключ = текст»");
                continue;
            };
            let key = if group.is_empty() { key } else { format!("{group}.{key}") };
            if !slots_closed(value) {
                wrong("скобка { без пары");
            }
            if all.insert(key.clone(), clean(value.trim())).is_some() {
                wrong(&format!("ключ {key} уже был"));
            }
            last = Some(key);
        }
    }
    all
}

/// Кавычки вокруг текста берегут пробелы по краям, `\n` — новая строка.
fn clean(v: &str) -> String {
    v.strip_prefix('"').and_then(|v| v.strip_suffix('"')).unwrap_or(v).replace("\\n", "\n")
}

/// Имена вставок `{имя}` по алфавиту, без повторов.
fn slots(v: &str) -> Vec<&str> {
    let mut all: Vec<&str> = v.split('{').skip(1).filter_map(|p| p.split_once('}')).map(|p| p.0.split(':').next().unwrap_or(p.0)).collect();
    all.sort_unstable();
    all.dedup();
    all
}
/// Сколько форм у слова при числе, по правилу языка. None: такого правила нет.
fn forms(t: &Texts) -> Option<usize> {
    [("slavic", 3), ("one", 2), ("none", 1)].into_iter().find(|r| t.get("lang.plural").is_some_and(|p| p == r.0)).map(|r| r.1)
}
/// Слова при числе `{n:день|дня|дней}`, где форм не столько, сколько нужно языку.
fn odd_forms(t: &Texts) -> Vec<String> {
    let Some(want) = forms(t) else { return vec!["lang.plural: нужно slavic, one или none".into()] };
    let wrong = |v: &str| v.split('{').skip(1).filter_map(|p| p.split_once('}')?.0.split_once(':')).any(|p| p.1.split('|').count() != want);
    t.iter().filter(|(_, v)| wrong(v)).map(|(k, _)| format!("{k}: форм слова должно быть {want}")).collect()
}
fn slots_closed(v: &str) -> bool {
    v.matches('{').count() == v.matches('}').count()
}
