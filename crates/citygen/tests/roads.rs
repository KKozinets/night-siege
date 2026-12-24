//! Улицы и кварталы не складываются в сетку (G-01, G-02, G-03), мосты и важные здания разные (G-07, G-04) на сидах 1–20.
use citygen::*;

#[test]
fn streets_are_not_a_grid() {
    for seed in 1..=20 {
        let c = City::new(seed);
        let s = streets(&c);
        assert!(s.straight <= 0.5, "сид {seed}: вдоль осей {:.0}%\n{s}", s.straight * 100.0);
        assert!(s.bent >= 3 && s.arms >= 4, "сид {seed}:\n{s}");
        assert!(s.odd >= 0.4 && s.blocks >= 60, "сид {seed}:\n{s}");
        // Все шесть видов улиц на месте, и ни одного вида не пара блоков.
        for way in WAYS {
            assert!(s.ways[way as usize] > 40.0, "сид {seed}: {}\n{s}", way.name());
        }
        // Районы опознаются по плану: все, что есть в списке кварталов, находятся и по клетке.
        for (r, d) in &c.blocks {
            let hit = (r.z0..=r.z1).flat_map(|z| (r.x0..=r.x1).map(move |x| (x, z))).any(|(x, z)| c.district(x, z) == d.name());
            assert!(hit, "сид {seed}: {} {}, {}", d.name(), r.x0, r.z0);
        }
        // Плотность: домов немного, зато они крупные, но город не пустырь. Часть места занимают стадион, парки и другие большие места.
        assert!(c.places.len() > 210 && c.flats.len() > 600 && c.boxes.len() > 7_000, "сид {seed}: зданий {}, квартир {}, ящиков {}", c.places.len(), c.flats.len(), c.boxes.len());
    }
}

#[test]
fn bridges_and_main_buildings_differ_by_seed() {
    let mut sets = std::collections::BTreeSet::new();
    for seed in 1..=20 {
        let c = City::new(seed);
        let n = |k: Bridge| c.spans.iter().filter(|s| s.1 == k).count();
        assert!((3..=7).contains(&c.spans.len()), "сид {seed}: мостов {}", c.spans.len());
        assert!(n(Bridge::Road) >= 1 && n(Bridge::Rail) == 1 && n(Bridge::Foot) >= 1 && n(Bridge::Broken) == 1, "сид {seed}: {:?}", c.spans);
        // Улей получает только те мосты, по которым можно пройти.
        assert_eq!(c.bridges.len(), c.spans.len() - 1);
        let mut set = vec![];
        for k in [Kind::Hospital, Kind::Police, Kind::School, Kind::Market, Kind::Gas, Kind::Garage] {
            let n = c.places.iter().filter(|p| p.kind == k).count();
            assert!(n > 0, "сид {seed}: нет {k:?}");
            set.push(n);
        }
        // Войсковая часть одна, за городом, и к ней ведёт дорога.
        let army: Vec<&Place> = c.places.iter().filter(|p| p.kind == Kind::Army).collect();
        assert_eq!(army.len(), 1, "сид {seed}");
        let r = army[0].r;
        assert!(army[0].name.starts_with("войсковая часть") && r.w().min(r.d()) >= 46 && r.w().max(r.d()) >= 60, "сид {seed}: {} {r:?}", army[0].name);
        let (lo, hi) = (c.size.lo(), c.size.hi());
        assert!(r.x1 < lo || r.x0 > hi || r.z1 < lo || r.z0 > hi, "сид {seed}: часть в городе, {r:?}");
        println!("сид {seed}: часть {r:?}");
        sets.insert(set);
    }
    assert!(sets.len() >= 15, "разных наборов всего {}", sets.len());
}
