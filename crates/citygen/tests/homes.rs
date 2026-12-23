//! Дома и квартиры не повторяют друг друга (B-01, B-02, B-03), и в каждой квартире есть где спать.
use citygen::*;
use std::collections::BTreeMap;
use world::*;

const SIDES: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

/// Клетки квартиры за дверью: та сторона, откуда не выйти на лестницу, к чужим дверям и на улицу. None, если такой нет.
fn inside_of(c: &City, door: Cell) -> Option<Vec<Cell>> {
    // Балконы и эркеры выступают из дома не дальше трёх клеток.
    let house = c.places[c.place_at(door)?].r;
    let out = |a: Cell| a[0] < house.x0 - 3 || a[0] > house.x1 + 3 || a[2] < house.z0 - 3 || a[2] > house.z1 + 3;
    let mut best: Option<Vec<Cell>> = None;
    for (dx, dz) in SIDES {
        let from = [door[0] + dx, door[1], door[2] + dz];
        if !c.w.stand(from) {
            continue;
        }
        let mut seen = std::collections::BTreeSet::from([door, from]);
        let (mut q, mut hall) = (vec![from], false);
        while let Some(a) = q.pop() {
            for (x, z) in SIDES {
                let n = [a[0] + x, a[1], a[2] + z];
                hall |= matches!(c.w.get(n), B::Stair) || n != door && c.flats.contains_key(&n) || out(n) && c.w.stand(n);
                if c.w.stand(n) && seen.len() < 400 && seen.insert(n) {
                    q.push(n);
                }
            }
        }
        seen.remove(&door);
        if !hall && best.as_ref().is_none_or(|b| seen.len() < b.len()) {
            best = Some(seen.into_iter().collect());
        }
    }
    best
}

/// Доля самого частого среди всех.
fn top(m: &BTreeMap<u64, usize>) -> f32 {
    *m.values().max().unwrap_or(&0) as f32 / m.values().sum::<usize>().max(1) as f32
}

/// Стены, полы и окна прямоугольника без привязки к месту.
fn print(c: &City, r: Rect, y0: i32, y1: i32, take: impl Fn(Cell, B) -> bool) -> u64 {
    let mut d = Digest::default();
    for y in y0..=y1 {
        for z in r.z0..=r.z1 {
            for x in r.x0..=r.x1 {
                let b = c.w.get([x, y, z]);
                if take([x, y, z], b) {
                    d.put(((y - y0) as u64) << 40 | ((z - r.z0) as u64) << 24 | ((x - r.x0) as u64) << 8 | b as u64);
                }
            }
        }
    }
    d.value()
}

struct Stat {
    flats: usize,
    beds: usize,
    /// Дома на одну семью и сколько из них без кровати.
    families: usize,
    sleepy: usize,
    plans: BTreeMap<u64, usize>,
    fronts: BTreeMap<u64, usize>,
    /// Квартиры по размеру и числу дверей, дома по размеру, этажам и стене.
    kinds: BTreeMap<u64, usize>,
    houses: BTreeMap<u64, usize>,
}

fn stat(seed: u64) -> Stat {
    let c = City::new(seed);
    let (mut beds, mut flats, mut plans, mut kinds) = (0, 0, BTreeMap::new(), BTreeMap::new());
    let (mut families, mut sleepy) = (0, 0);
    for door in c.flats.keys() {
        let Some(v) = inside_of(&c, *door) else {
            // Дом на одну семью: за дверью своя лестница, спальни на любом этаже.
            let p = &c.places[c.place_at(*door).expect("квартира в здании")];
            if c.flats.keys().filter(|d| p.r.has(d[0], d[2])).count() == 1 {
                let bed = (1..=1 + p.floors * FLOOR).map(|y| c.w.level(p.r.x0, p.r.z0) + y).any(|y| (p.r.z0..=p.r.z1).any(|z| (p.r.x0..=p.r.x1).any(|x| c.w.get([x, y, z]) == B::Bed)));
                families += 1;
                sleepy += usize::from(!bed);
            }
            continue;
        };
        flats += 1;
        let near = |a: &Cell| SIDES.iter().any(|(x, z)| c.w.get([a[0] + x, a[1], a[2] + z]) == B::Bed);
        beds += usize::from(v.iter().any(near));
        let fold = |f: fn(i32, i32) -> i32, k: usize| v.iter().map(|a| a[k]).reduce(f).unwrap_or(0);
        let r = Rect::new(fold(i32::min, 0) - 1, fold(i32::min, 2) - 1, fold(i32::max, 0) + 1, fold(i32::max, 2) + 1);
        let doors = (r.x0..=r.x1).flat_map(|x| (r.z0..=r.z1).map(move |z| [x, door[1], z])).filter(|a| matches!(c.w.get(*a), B::Door | B::Locked)).count();
        *kinds.entry((r.w().min(r.d()) * 10_000 + r.w().max(r.d()) * 100) as u64 + doors as u64).or_insert(0) += 1;
        // Планировка: стены и двери без мебели.
        *plans.entry(print(&c, r, door[1], door[1], |_, b| matches!(b, B::Wallpaper | B::Door | B::Locked) || b.floor())).or_insert(0) += 1;
    }
    let (mut fronts, mut houses) = (BTreeMap::new(), BTreeMap::new());
    for p in c.places.iter().filter(|p| p.kind == Kind::Flat) {
        let g = c.w.level(p.r.x0, p.r.z0);
        let edge = |a: Cell| a[0] == p.r.x0 || a[0] == p.r.x1 || a[2] == p.r.z0 || a[2] == p.r.z1;
        // Двери и доски у одинаковых домов разные: сравниваем только отделку, окна и размеры.
        let skin = |a: Cell, b: B| edge(a) && !matches!(b, B::Air | B::Door | B::Locked | B::Boards | B::Burnt | B::Slime);
        *fronts.entry(print(&c, p.r, g + 1, g + p.floors * FLOOR, skin)).or_insert(0) += 1;
        let (w, d) = (p.r.w().min(p.r.d()), p.r.w().max(p.r.d()));
        let wall = c.w.get([p.r.x0, g + 1 + (p.floors - 1) * FLOOR, p.r.z0]);
        *houses.entry(((w * 100 + d) * 100 + p.floors) as u64 * 1000 + wall as u64).or_insert(0) += 1;
    }
    Stat { flats, beds, families, sleepy, plans, fronts, kinds, houses }
}

#[test]
fn every_flat_has_a_bed_and_its_own_plan() {
    std::thread::scope(|s| {
        for k in 1..=3 {
            s.spawn(move || {
                for seed in (k..=9).step_by(3) {
                    let s = stat(seed);
                    let beds = s.beds as f32 / s.flats as f32;
                    let line = format!(
                        "сид {seed}: квартир {}, с кроватью {:.1}%, домов на семью {} (без кровати {}), видов по размеру и комнатам {}, самый частый {:.1}%, одинаковых планировок до {:.1}%; домов {}, видов {}, самый частый {:.1}%, одинаковых фасадов до {:.1}%",
                        s.flats,
                        beds * 100.0,
                        s.families,
                        s.sleepy,
                        s.kinds.len(),
                        top(&s.kinds) * 100.0,
                        top(&s.plans) * 100.0,
                        s.houses.values().sum::<usize>(),
                        s.houses.len(),
                        top(&s.houses) * 100.0,
                        top(&s.fronts) * 100.0
                    );
                    println!("{line}");
                    if std::env::var("PRINT_STATS").is_ok() {
                        continue;
                    }
                    assert!(beds > 0.99 && s.sleepy == 0, "{line}");
                    // Видов квартир не меньше, чем домов: в маленьком городе их меньше, но каждый дом добавляет свой.
                    assert!(top(&s.plans) < 0.01 && top(&s.kinds) < 0.06 && s.kinds.len() >= s.houses.values().sum::<usize>(), "{line}");
                    assert!(top(&s.fronts) < 0.05 && top(&s.houses) < 0.05, "{line}");
                }
            });
        }
    });
}

/// Приметные места есть в каждом городе.
#[test]
fn sights_are_in_every_city() {
    for seed in 1..=8 {
        let c = City::new(seed);
        for what in ["церковь", "стройка", "котельная", "рынок", "кинотеатр", "водонапорная башня", "стадион", "театр", "луна-парк", "автовокзал", "паркинг", "бассейн", "пожарная часть", "телевышка", "гостиница", "библиотека"] {
            assert!(c.places.iter().any(|p| p.name.starts_with(what)), "сид {seed}: нет места «{what}»");
        }
    }
}

#[test]
fn parks_are_not_alike() {
    for seed in 1..=20 {
        let c = City::new(seed);
        let kinds = ["сквер", "парк с прудом", "роща", "мемориал", "парк со сценой"];
        let have = kinds.iter().filter(|k| c.places.iter().any(|p| p.name.starts_with(**k))).count();
        assert!(have >= 2, "сид {seed}: видов парков {have}");
        // Дома необычной формы есть в каждом городе.
        let forms = ["дом-колодец", "крестовая башня", "трёхлучевая башня", "галерейный дом", "таунхаус"];
        let have = forms.iter().filter(|k| c.places.iter().any(|p| p.name.starts_with(**k))).count();
        assert!(have >= 3, "сид {seed}: необычных домов {have} вида");
    }
}

/// Вокзал, торговый центр и ещё четыре здания есть в каждом городе, из остальных сид выбирает три. Входов в каждое не меньше двух.
#[test]
fn civic_buildings_depend_on_seed() {
    let mut sets = std::collections::BTreeSet::new();
    for seed in 1..=20 {
        let c = City::new(seed);
        let all = exits(&c);
        let have = |k: Civic| c.places.iter().position(|p| p.kind == k.kind());
        for k in Civic::ALWAYS {
            assert!(have(k).is_some(), "сид {seed}: нет места «{}»", k.name());
        }
        let some: Vec<&str> = Civic::SOME.into_iter().filter(|k| have(*k).is_some()).map(Civic::name).collect();
        assert_eq!(some.len(), 3, "сид {seed}: {some:?}");
        sets.insert(some);
        for k in Civic::ALL {
            if let Some(i) = have(k) {
                assert!(all[i].ways() >= 2, "сид {seed}: «{}», входы {:?}", k.name(), all[i]);
            }
        }
    }
    assert!(sets.len() >= 4, "наборы зданий почти не меняются: {sets:?}");
}
