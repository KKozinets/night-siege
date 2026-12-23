//! Город не должен сводиться к десятку одинаковых комнат и домов.
use citygen::*;
use std::collections::BTreeSet;
use world::*;

const SEEDS: std::ops::RangeInclusive<u64> = 21..=26;

fn cities<T: Send>(f: impl Fn(u64, City) -> T + Sync) -> Vec<T> {
    std::thread::scope(|s| SEEDS.map(|n| { let f = &f; s.spawn(move || f(n, City::new(n))) }).collect::<Vec<_>>().into_iter().map(|t| t.join().unwrap()).collect())
}

/// Новые дома встречаются в каждом городе, а вместе города показывают их все.
#[test]
fn odd_houses_stand() {
    const NAMES: [&str; 10] = ["круглая башня", "гранёная башня", "дом уступами", "дом-вертушка", "дом-амбар", "дом с плоской крышей", "дом-шалаш", "дом на две семьи", "вагончик", "недостроенный дом"];
    let seen = cities(|n, c| {
        let k: BTreeSet<&str> = NAMES.into_iter().filter(|w| c.places.iter().any(|p| p.name.starts_with(w))).collect();
        assert!(k.len() >= 6, "сид {n}: необычных домов всего {k:?}");
        assert!(c.places.iter().filter(|p| p.kind == Kind::Village && NAMES.iter().any(|w| p.name.starts_with(w))).count() * 2 < c.places.iter().filter(|p| p.kind == Kind::Village).count(), "сид {n}: обычных домов меньше, чем необычных");
        k
    });
    let all: BTreeSet<&str> = seen.into_iter().flatten().collect();
    assert_eq!(all.len(), NAMES.len(), "нигде не нашлось: {:?}", NAMES.iter().filter(|w| !all.contains(*w)).collect::<Vec<_>>());
}

/// Каждая новая вещь где-нибудь да стоит, и под каждой есть пол.
#[test]
fn every_thing_has_its_place() {
    let first = B::Armchair as u8;
    let count = (B::Crossbar as u8 - first + 1) as usize;
    let seen = cities(|n, c| {
        let mut kinds: BTreeSet<u8> = BTreeSet::new();
        for (p, b) in c.w.blocks().filter(|(_, b)| b.thing()) {
            kinds.insert(b as u8);
            let low = c.w.get([p[0], p[1] - 1, p[2]]);
            assert!(low.solid() || low == b || low == B::Post || b == B::Crossbar, "сид {n}: {b:?} висит в воздухе в {p:?} над {low:?}");
        }
        kinds
    });
    let all: BTreeSet<u8> = seen.into_iter().flatten().collect();
    assert_eq!(all.len(), count, "есть только {} видов вещей из {count}", all.len());
}

/// Обстановка не загораживает добычу и не отрезает комнаты: проверяет `check`, здесь только новые дома.
#[test]
fn odd_houses_are_open() {
    for (n, lost) in cities(|n, c| {
        let r = check(&c, &Nav::new(&c.w));
        let odd = ["башня", "дом уступами", "дом-вертушка", "дом-амбар", "дом с плоской", "дом-шалаш", "дом на две", "вагончик", "недостроенный"];
        let lost: Vec<String> = [&r.boxes, &r.cramped, &r.rooms, &r.flats].iter().flat_map(|t| &t.lost).filter_map(|m| m.place.map(|k| format!("{:?} {}", m.at, c.places[k].name))).filter(|m| odd.iter().any(|w| m.contains(w))).collect();
        (n, lost)
    }) {
        assert!(lost.is_empty(), "сид {n}: не попасть в {lost:?}");
    }
}
