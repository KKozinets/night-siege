//! G-09: следы катастрофы есть в каждом городе, у каждого записка, и улицы из-за них приходится обходить.
use citygen::*;
use std::collections::{HashSet, VecDeque};
use world::*;

const SIDES: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

#[test]
fn every_city_has_events_with_notes() {
    for seed in [1, 4, 9, 13] {
        let c = City::new(seed);
        assert!((3..=8).contains(&c.events.len()), "сид {seed}: {:?}", c.events);
        for what in [Event::Post, Event::Cordon, Event::Barricade, Event::Camp] {
            assert!(c.events.iter().any(|e| e.0 == what), "сид {seed}: нет, а должно быть: {}", what.name());
        }
        for (what, at) in &c.events {
            assert!(c.w.get(*at).loot(), "сид {seed}: {} {at:?} без ящика", what.name());
            let about: Vec<Cell> = c.notes.iter().filter(|n| n.1.1 == Some(*at)).map(|n| *n.0).collect();
            assert!(about.contains(at), "сид {seed}: на месте нет записки, {} {at:?}", what.name());
            assert!(about.iter().any(|n| n != at), "сид {seed}: ни одна записка не ведёт сюда, {} {at:?}", what.name());
        }
    }
}

/// Сквозь баррикаду не пройти ни человеку, ни телу: другая сторона улицы становится далеко.
#[test]
fn barricade_makes_a_detour() {
    for seed in [1, 2, 3] {
        let c = City::new(seed);
        for (_, at) in c.events.iter().filter(|e| e.0 == Event::Barricade) {
            // Преграда в два блока высотой не дальше шести клеток от ящика, за ней снова улица. Столб фонаря может стоять дальше неё.
            let wall = |x: i32, z: i32| (1..=2).all(|y| matches!(c.w.get([x, G + y, z]), B::WoodD | B::Wood | B::Metal | B::Sofa | B::Stove | B::Table | B::Post));
            // Преграда тянется поперёк улицы: у одинокого столба фонаря сбоку от ящика соседей нет.
            let row = |x: i32, z: i32, (a, b): (i32, i32)| wall(x, z) && (wall(x + b, z + a) || wall(x - b, z - a));
            // За преградой улица, а не комната: железная стена гаража рядом с ящиком — не баррикада.
            let street = |x: i32, z: i32| c.w.stand([x, G + 1, z]) && (G + 3..NY).all(|y| c.w.get([x, y, z]) == B::Air);
            let far = SIDES.into_iter().filter_map(|(a, b)| (2..=6).find(|k| row(at[0] + a * k, at[2] + b * k, (a, b)) && street(at[0] + a * (k + 1), at[2] + b * (k + 1))).map(|k| (k, (at[0] + a * (k + 1), at[2] + b * (k + 1))))).min().map(|f| f.1);
            let to = far.unwrap_or_else(|| panic!("сид {seed}: у ящика {at:?} нет баррикады"));
            let from = SIDES.map(|(a, b)| (at[0] + a, at[2] + b));
            let (mut seen, mut q) = (HashSet::from(from), VecDeque::from(from.map(|c| (c, 0))));
            let mut steps = None;
            while let Some((p, n)) = q.pop_front() {
                if p == to {
                    steps = Some(n);
                    break;
                }
                for (a, b) in SIDES {
                    let m = (p.0 + a, p.1 + b);
                    let at = [m.0, G + 1, m.1];
                    if n < 260 && c.w.stand(at) && !matches!(c.w.get(at), B::Door | B::Locked | B::Boards) && seen.insert(m) {
                        q.push_back((m, n + 1));
                    }
                }
            }
            let steps = steps.unwrap_or_else(|| panic!("сид {seed}: баррикада у {at:?} отрезала улицу"));
            assert!(steps >= 14, "сид {seed}: обход баррикады у {at:?} всего {steps} шагов");
        }
    }
}
