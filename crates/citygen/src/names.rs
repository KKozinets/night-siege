//! Имена улиц и домов на языке игрока.
//!
//! В состоянии города имя всегда русское, `base!`: по нему дом узнают генератор и сверка, а у всех игроков
//! партии оно должно совпадать. Перевод появляется только там, где имя показывают: на карте, табличке, в записке
//! и в докладе улью. Все слова лежат в lang/<язык>/city.txt.
use crate::City;
use lang::{Key, List, code, key, list, read};

/// Имя места: «школа, Садовая 7к2».
pub fn place(name: &str) -> String {
    read(&place_code(name))
}
/// Улица и номер: «Садовая 7к2».
pub fn address(name: &str) -> String {
    read(&address_code(name))
}
/// Улица, переулок или деревня.
pub fn street(name: &str) -> String {
    read(&street_code(name))
}
/// Номер дома с корпусом.
pub(crate) fn number(no: &str) -> String {
    read(&number_code(no))
}

/// Слово ключом. Чего нет в списке, остаётся как есть.
fn word(all: List, w: &str) -> String {
    all.keys().find(|k| k.base() == w).map_or_else(|| w.into(), |k| k.code(&[]))
}
/// Имя места для записки: ключами, чтобы каждый прочёл её на своём языке.
pub fn place_code(name: &str) -> String {
    let what = |w| if w == unit() { code!("place.army", n = crate::UNIT) } else { word(list!("place"), w) };
    let Some((w, rest)) = name.split_once(", ") else { return what(name) };
    match house(rest) {
        Some((s, no)) => code!("address.full", what = what(w), street = street_code(s), no = number_code(no)),
        None => code!("address.bare", what = what(w), street = street_code(rest)),
    }
}
pub(crate) fn address_code(name: &str) -> String {
    let rest = name.split_once(", ").map_or(name, |n| n.1);
    house(rest).map_or_else(|| street_code(rest), |(s, no)| code!("address.house", street = street_code(s), no = number_code(no)))
}
/// Улица отдельно от номера дома.
pub(crate) fn house(rest: &str) -> Option<(&str, &str)> {
    rest.rsplit_once(' ').filter(|r| r.1.starts_with(|c: char| c.is_ascii_digit()))
}
fn street_code(name: &str) -> String {
    if let Some(k) = list!("street").keys().find(|k| k.base() == name) {
        return k.code(&[]);
    }
    // «2-й Банный переулок»: номер есть, только если имена кончились.
    let Some((rest, kind)) = name.rsplit_once(' ') else { return name.into() };
    let kind = word(list!("street.kind"), kind);
    let lane = |w| word(list!("street.lane"), w);
    match rest.split_once("-й ") {
        Some((n, w)) => code!("street.nth", n, name = lane(w), kind),
        None => code!("street.side", name = lane(rest), kind),
    }
}
fn number_code(no: &str) -> String {
    no.split_once('к').map_or_else(|| no.into(), |(n, k)| code!("address.block", n, k))
}

/// Имя переулка для состояния города: n — который круг по списку имён.
pub(crate) fn lane(name: Key, kind: &str, n: usize) -> String {
    if n == 0 { format!("{} {kind}", name.base()) } else { format!("{}-й {} {kind}", n + 1, name.base()) }
}
/// Имя дома для состояния, пока без номера.
pub(crate) fn plain(what: &str, street: &str) -> String {
    format!("{what}, {street}")
}
pub(crate) fn unit() -> String {
    lang::fill(key!("place.army", n).base(), &[("n", &crate::UNIT)])
}

impl City {
    /// Как назвать место игроку.
    pub fn called(&self, i: usize) -> String {
        place(&self.places[i].name)
    }
    /// Адрес здания для записки, без слова, что это: «Садовая 17».
    pub(crate) fn address(&self, i: usize) -> String {
        address_code(&self.places[i].name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lang::base;
    use std::collections::BTreeSet;

    /// Все имена города разбираются на известные слова, и по-русски из них складывается то же самое.
    #[test]
    fn every_name_is_known() {
        let words = |g: lang::List| g.keys().map(|k| k.base().to_string()).collect::<BTreeSet<_>>();
        let (places, streets) = (words(list!("place")), words(list!("street")));
        let (lanes, kinds) = (words(list!("street.lane")), words(list!("street.kind")));
        for seed in [1, 2, 7] {
            let c = City::new(seed);
            for p in &c.places {
                assert_eq!(place(&p.name), p.name, "сид {seed}");
                let Some((what, rest)) = p.name.split_once(", ") else {
                    assert_eq!(p.name, unit(), "сид {seed}: место без улицы");
                    continue;
                };
                assert!(places.contains(what), "сид {seed}: «{what}» нет в группе place");
                assert!(rest.ends_with(|c: char| c.is_ascii_digit()) || streets.contains(rest), "сид {seed}: {rest}");
            }
            for r in &c.plan.roads {
                assert_eq!(street(&r.name), r.name, "сид {seed}");
                let side = r.name.rsplit_once(' ').is_some_and(|(a, k)| kinds.contains(k) && lanes.contains(a.split_once("-й ").map_or(a, |a| a.1)));
                assert!(side || streets.contains(&r.name), "сид {seed}: улицы «{}» нет в lang/ru/city.txt", r.name);
            }
        }
    }

    /// Перевод ищет слово по русскому, поэтому двух одинаковых быть не должно.
    #[test]
    fn names_differ() {
        for g in [list!("place"), list!("street")] {
            let mut seen = BTreeSet::new();
            for k in g.keys() {
                assert!(seen.insert(k.base()), "дважды «{}»", k.base());
            }
        }
    }

    #[test]
    fn addresses_come_apart() {
        assert_eq!(address("школа, 2-й Банный переулок 7к2"), "2-й Банный переулок 7к2");
        assert_eq!(address("избушка в лесу, опушка 3"), "опушка 3");
        assert_eq!(address("развалины, Садовая"), "Садовая");
        assert_eq!(house("Соборная площадь"), None);
        assert_eq!(base!("place.hut"), "избушка в лесу");
    }
}
