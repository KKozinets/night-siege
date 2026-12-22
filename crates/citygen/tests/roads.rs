//! Улицы и кварталы не складываются в сетку (G-01, G-02, G-03) на сидах 1–20.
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
        // Плотность: город не превратился в пустырь.
        assert!(c.places.len() > 400 && c.flats.len() > 3_000 && c.boxes.len() > 13_000, "сид {seed}: зданий {}, квартир {}, ящиков {}", c.places.len(), c.flats.len(), c.boxes.len());
    }
}
