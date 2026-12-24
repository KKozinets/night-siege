//! Просьба автора от 24.12.2026: нет тесных заставленных комнат, квартиры большие, а многоэтажек не слишком много.
use citygen::*;

#[test]
fn rooms_are_not_cramped() {
    std::thread::scope(|s| {
        for seed in 1..=4 {
            s.spawn(move || {
                let c = City::new(seed);
                let home = |k: Kind| matches!(k, Kind::Flat | Kind::Village);
                let all: Vec<Chamber> = chambers(&c).into_iter().filter(|q| !q.stairs && home(c.places[q.place].kind)).collect();
                let small: Vec<String> = all.iter().filter(|q| q.area < ROOMY).map(|q| format!("{} клеток {:?} {}", q.area, q.at, c.places[q.place].name)).collect();
                let full = all.iter().filter(|q| q.free * 5 < q.area * 2).count();
                let high = c.places.iter().filter(|p| p.kind == Kind::Flat).count();
                println!("сид {seed}: комнат {}, тесных {}, заставленных {full}, многоэтажек {high}, квартир {}", all.len(), small.len(), c.flats.len());
                // Записки, завалы и пожары изредка отгораживают угол комнаты.
                assert!(small.len() * 400 < all.len(), "сид {seed}: тесные комнаты {small:#?}");
                assert!(full * 50 < all.len(), "сид {seed}: заставлено {full} комнат из {}", all.len());
                assert!(high <= 110 && c.flats.len() <= 1500, "сид {seed}: многоэтажек {high}, квартир {}", c.flats.len());
            });
        }
    });
}
