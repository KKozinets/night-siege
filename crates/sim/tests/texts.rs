//! Слова игры: данные ссылаются на то, что в языковых файлах есть.
use lang::{Key, list};
use sim::{ALL_ITEMS, Rules};

/// Логова и виды тел в horde.ron ищут здание по началу русского имени: переименованное здание они бы потеряли.
#[test]
fn horde_knows_the_buildings() {
    let r = Rules::standard();
    for name in r.horde.lairs.iter().map(|l| &l.name).chain(r.horde.breeds.haunts.iter().map(|h| &h.name)) {
        assert!(list!("place").keys().any(|k| k.base().starts_with(name.as_str())), "«{name}» из horde.ron нет в группе place");
    }
}

/// У каждой вещи есть имя, форма для «снять» и «взять» и строка на бирке.
#[test]
fn items_are_named() {
    for i in ALL_ITEMS {
        for group in ["item", "item.take"] {
            assert!(Key::find(&format!("{group}.{i:?}")).is_some(), "{i:?}: нет ключа в группе {group}");
        }
    }
}
