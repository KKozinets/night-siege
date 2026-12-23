//! Замки и ключи (B-05, B-07, B-08): состояния квартир встречаются все, ключ лежит в доме или у дома, а к запечатанному
//! не ведёт ничего нужного.
use citygen::*;
use std::collections::BTreeMap;
use world::*;

const SIDES: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

#[test]
fn keys_are_near_their_doors() {
    for seed in [1, 5, 9] {
        let c = City::new(seed);
        let locked: Vec<Cell> = c.flats.keys().copied().filter(|d| c.w.get(*d).locked()).collect();
        let keyed: Set<Cell> = c.keys.values().flatten().copied().collect();
        let part = keyed.len() as f32 / locked.len() as f32;
        let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
        for (at, doors) in &c.keys {
            *kinds.entry(format!("{:?}", c.w.get(*at))).or_insert(0) += 1;
            assert!(c.w.get(*at) == B::Mat || c.boxes.iter().any(|b| b.0 == *at), "сид {seed}: ключ {at:?} ни в чём не лежит");
            assert!(!c.guarded.contains(at), "сид {seed}: ключ {at:?} сам под замком");
            for d in doors {
                assert!(c.w.get(*d).locked(), "сид {seed}: ключ от незапертой двери {d:?}");
                let r = c.places[c.place_at(*d).expect("дверь в доме")].r;
                assert!((r.x0 - 24..=r.x1 + 24).contains(&at[0]) && (r.z0 - 24..=r.z1 + 24).contains(&at[2]), "сид {seed}: ключ {at:?} далеко от двери {d:?}");
            }
        }
        println!("сид {seed}: заперто {}, с ключом {:.0}%, где {kinds:?}, записок на дверях {}", locked.len(), part * 100.0, c.signs.len());
        assert!((0.3..=0.5).contains(&part), "сид {seed}: ключ есть у {:.0}% запертых квартир", part * 100.0);
        for b in ["Mat", "Mail", "Remains", "Trunk"] {
            assert!(kinds.contains_key(b), "сид {seed}: ни одного ключа в {b}");
        }
        assert!(kinds.keys().any(|k| !["Mat", "Mail", "Remains", "Trunk"].contains(&k.as_str())), "сид {seed}: ни одного ключа у соседей");
        // Одинаковых записок на дверях нет, и каждая висит на двери, к которой есть ключ.
        let texts: std::collections::HashSet<&String> = c.signs.values().collect();
        assert!(texts.len() == c.signs.len() && c.signs.len() >= 6, "сид {seed}: {:?}", c.signs);
        assert!(c.signs.keys().all(|d| keyed.contains(d)) && c.signs.values().all(|s| !s.contains('{')));
    }
}

#[test]
fn flats_come_in_every_state() {
    for seed in [2, 7] {
        let c = City::new(seed);
        let inside = |d: &Cell| SIDES.iter().map(|(x, z)| [d[0] + x, d[1], d[2] + z]).collect::<Vec<_>>();
        let mut n: BTreeMap<&str, usize> = BTreeMap::new();
        for d in c.flats.keys() {
            let state = match c.w.get(*d) {
                B::SteelLocked | B::Steel => "железная",
                B::Boards => "заколочена",
                B::Locked => "заперта",
                _ if inside(d).iter().any(|a| c.w.get(*a) == B::Prop) => "подпёрта",
                _ if inside(d).iter().any(|a| c.w.get(*a) == B::Puddle) => "затоплена",
                _ => "открыта",
            };
            *n.entry(state).or_insert(0) += 1;
        }
        println!("сид {seed}: {n:?}, запечатано {}", c.sealed.len());
        for s in ["железная", "заколочена", "заперта", "подпёрта", "затоплена", "открыта"] {
            assert!(n.get(s).is_some_and(|k| *k >= 5), "сид {seed}: {s}: {n:?}");
        }
        // Выгоревшие, разграбленные и гнёзда.
        assert!(c.w.blocks().any(|b| b.1 == B::Burnt) && c.boxes.iter().any(|b| b.2 == Theme::Robbed) && !c.nests.is_empty());
        // Запечатанное видно, и внутри есть за чем идти.
        assert!(c.sealed.iter().any(|d| c.w.get(*d) == B::Welded) && c.sealed.iter().any(|d| c.w.get(*d) == B::Bricked), "сид {seed}: {:?}", c.sealed);
        assert!(c.guarded.iter().filter(|b| c.boxes.iter().any(|x| x.0 == **b && x.2 == Theme::Stash)).count() >= c.sealed.len());
        assert!(c.notes.iter().all(|(_, n)| n.1.is_none_or(|a| !c.guarded.contains(&a) || !c.sealed.iter().any(|d| (d[0] - a[0]).abs() + (d[2] - a[2]).abs() < 6 && d[1] == a[1]))));
    }
}
