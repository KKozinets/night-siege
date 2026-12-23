//! Особенные здания в партии: у каждого своя добыча, в людных местах сидят тела.
use citygen::{Civic, Kind};
use sim::*;
use std::collections::BTreeMap;
use world::B;

/// Берётся первая подходящая строка таблицы, поэтому общая строка выше частной отменяет частную.
#[test]
fn every_loot_row_can_be_used() {
    let l = &Rules::standard().loot;
    for (i, t) in l.tables.iter().enumerate() {
        let above = |k: Option<Kind>| l.tables[..i].iter().any(|u| u.block == t.block && (u.places.is_empty() || k.is_some_and(|k| u.places.contains(&k))));
        if t.places.is_empty() {
            assert!(!above(None), "строку {i} ({:?}) закрывает строка выше", t.block);
        }
        for &k in &t.places {
            assert!(!above(Some(k)), "строку {i} ({:?} в {k:?}) закрывает строка выше", t.block);
        }
    }
}

/// За чем идут в новое здание, то в нём и есть, а стволов там нет.
#[test]
fn civic_buildings_have_their_own_loot() {
    let mut found: BTreeMap<(&str, Item), usize> = BTreeMap::new();
    let mut guns = 0;
    for seed in 1..=6 {
        let g = Game::new(seed);
        for (at, kind, _) in &g.c.boxes {
            if let Some(c) = Civic::ALL.into_iter().find(|c| c.kind() == *kind) {
                for i in &g.loot[at] {
                    *found.entry((c.name(), *i)).or_insert(0) += 1;
                    guns += usize::from(g.rules.weapon(*i).is_some_and(|w| w.gun()));
                }
            }
        }
    }
    for ((c, i), n) in &found {
        println!("{c}: {i:?} {n}");
    }
    let n = |c: Civic, i: Item| found.get(&(c.name(), i)).copied().unwrap_or(0);
    assert!(n(Civic::Grain, Item::Grain) >= 6, "крупа на элеваторе: {}", n(Civic::Grain, Item::Grain));
    assert!(n(Civic::Mall, Item::Jacket) >= 6 && n(Civic::Mall, Item::Bandage) >= 2);
    assert!(n(Civic::Service, Item::Crowbar) >= 3 && n(Civic::Bank, Item::Can) >= 3 && n(Civic::Post, Item::Can) >= 3);
    assert_eq!(guns, 0, "стволы в особенных зданиях");
}

/// На вокзале, в торговом центре, цирке и изоляторе с начала партии сидят тела, но не больше, чем в больнице.
#[test]
fn crowded_civic_buildings_have_lodgers() {
    for seed in 1..=6 {
        let g = Game::new(seed);
        let of = |i: usize| g.horde.bodies.iter().filter(|b| g.horde.groups[b.group].lair && g.horde.groups[b.group].place == Some(i)).count();
        let line: Vec<String> = g.c.places.iter().enumerate().filter(|(_, p)| p.kind == Kind::Hospital || Civic::ALL.iter().any(|c| c.kind() == p.kind)).map(|(i, p)| format!("{} {}", p.name, of(i))).collect();
        println!("сид {seed}: {}; всего {}", line.join(", "), g.horde.bodies.len());
        for (i, p) in g.c.places.iter().enumerate() {
            if matches!(p.kind, Kind::Station | Kind::Mall | Kind::Circus | Kind::Jail) {
                assert!((8..=75).contains(&of(i)), "сид {seed}: {}, тел {}", p.name, of(i));
            }
        }
    }
}

/// Ящик с инструментом, о котором говорит записка в автосервисе, стоит снаружи.
#[test]
fn service_station_keeps_the_promised_crate() {
    for seed in 1..=6 {
        let c = citygen::City::new(seed);
        let at = c.boxes.iter().find(|b| b.1 == Kind::Service && b.2 == citygen::Theme::Master).unwrap_or_else(|| panic!("сид {seed}: ящика с инструментом нет")).0;
        assert_eq!(c.w.get(at), B::Crate);
        assert!((at[1] + 1..world::NY).all(|y| !c.w.get([at[0], y, at[2]]).solid()), "сид {seed}: ящик под крышей");
    }
}
