//! Замки и ключи (B-05, B-07, B-08): состояния квартир встречаются все, места для ключа есть в доме и у дома, а к запечатанному
//! не ведёт ничего нужного.
use citygen::*;
use std::collections::BTreeMap;
use world::*;

const SIDES: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

#[test]
fn keys_have_places_near_doors() {
    for seed in [1, 5, 9] {
        let c = City::new(seed);
        let mut n: BTreeMap<&str, usize> = BTreeMap::new();
        for h in &c.hiding {
            let r = c.places[c.place_at(h.locked[0].door).expect("дверь в доме")].r;
            let near = |at: &Cell| (r.x0 - 24..=r.x1 + 24).contains(&at[0]) && (r.z0 - 24..=r.z1 + 24).contains(&at[2]);
            for l in &h.locked {
                assert!(c.w.get(l.door).locked(), "сид {seed}: дверь {:?} не заперта", l.door);
                assert!(l.mat.is_none_or(|m| c.w.get(m) == B::Mat && SIDES.iter().any(|(x, z)| [m[0] + x, m[1], m[2] + z] == l.door)), "сид {seed}: {l:?}");
                *n.entry("коврик").or_insert(0) += usize::from(l.mat.is_some());
            }
            let bodies = h.locked.iter().filter_map(|l| l.body);
            for (what, at) in bodies.map(|b| ("тело", b)).chain(h.mail.map(|m| ("почта", m))).chain(h.keeper.map(|k| ("управдом", k))).chain(h.trunks.iter().map(|t| ("багажник", *t))).chain(h.open.iter().flat_map(|o| o.2.iter().map(|b| ("соседи", *b)))) {
                assert!(near(&at) && c.boxes.iter().any(|b| b.0 == at) && !c.guarded.contains(&at), "сид {seed}: {what} {at:?}");
                *n.entry(what).or_insert(0) += 1;
            }
        }
        println!("сид {seed}: {n:?}");
        for w in ["коврик", "тело", "почта", "управдом", "багажник", "соседи"] {
            assert!(n.get(w).is_some_and(|k| *k > 0), "сид {seed}: {w}: {n:?}");
        }
    }
}

#[test]
fn flats_come_in_every_state() {
    for seed in [2, 7] {
        let c = City::new(seed);
        let inside = |d: &Cell| SIDES.iter().map(|(x, z)| [d[0] + x, d[1], d[2] + z]).collect::<Vec<_>>();
        let mut n: BTreeMap<&str, usize> = BTreeMap::new();
        for d in c.flats.keys() {
            // Вода бывает и за запертой дверью.
            let wet = inside(d).iter().any(|a| c.w.get(*a) == B::Puddle);
            *n.entry("затоплена").or_insert(0) += usize::from(wet);
            let state = match c.w.get(*d) {
                B::SteelLocked | B::Steel => "железная",
                B::Boards => "заколочена",
                B::Locked => "заперта",
                _ if inside(d).iter().any(|a| c.w.get(*a) == B::Prop) => "подпёрта",
                _ if wet => continue,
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
