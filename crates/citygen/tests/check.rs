//! Всё, что задумано доступным, доступно: валидатор на сидах 1–20 не находит ни одной ошибки.
//! И сам валидатор замечает испорченный город.
use citygen::*;
use world::*;

/// Сиды делятся на три потока: город занимает 75 МБ, а строится и проверяется около секунды.
fn each_seed(f: impl Fn(u64) + Sync) {
    std::thread::scope(|s| {
        for k in 1..=3 {
            let f = &f;
            s.spawn(move || (k..=20).step_by(3).for_each(f));
        }
    });
}

#[test]
fn everything_is_reachable_on_seeds_1_to_20() {
    each_seed(|seed| {
        let c = City::new(seed);
        let r = check(&c, &Nav::new(&c.w));
        assert!(r.ok(), "сид {seed}:\n{r}");
        // Счётчики не пусты: проверка действительно смотрела на город.
        assert!(r.boxes.all > 7_000 && r.rooms.all > 80_000 && r.cellars.all > 10_000 && r.flats.all > 500, "сид {seed}:\n{r}");
    });
}

/// P-03: небольшой и большой города тоже целые, и в каждом есть всё, без чего партии нет.
#[test]
fn every_size_is_whole() {
    std::thread::scope(|s| {
        for size in [Size::Small, Size::Large] {
            s.spawn(move || {
                // В маленьких городах 206 и 223 почти нет невысоких домов: магнето там не лежало нигде.
                for seed in (1..=4).chain([206, 223].into_iter().filter(|_| size == Size::Small)) {
                    let c = City::sized(seed, size);
                    let r = check(&c, &Nav::new(&c.w));
                    assert!(r.ok(), "{size:?}, сид {seed}:\n{r}");
                    for kind in [Kind::Hospital, Kind::Police, Kind::Army, Kind::Station, Kind::Market, Kind::School] {
                        assert!(c.places.iter().any(|p| p.kind == kind), "{size:?}, сид {seed}: нет {kind:?}");
                    }
                    assert!(c.bridges.len() >= 3 && c.gates.len() == 4, "{size:?}, сид {seed}: мостов {}", c.bridges.len());
                    let edge = (0..NX).filter(|&x| (0..NZ).step_by(7).any(|z| c.quarter(x, z).is_some())).fold((NX, 0), |m, x| (m.0.min(x), m.1.max(x)));
                    assert!(edge.0 >= size.lo() && edge.1 <= size.hi() && edge.1 - edge.0 > size.side() * 3 / 4, "{size:?}, сид {seed}: {edge:?}");
                }
            });
        }
    });
}

#[test]
fn check_sees_broken_city() {
    let mut c = City::new(1);
    let look = |c: &City| check(c, &Nav::new(&c.w));
    assert!(look(&c).ok());
    // Ящик затёрт, а записка осталась.
    let note = c.notes.keys().copied().min().expect("записки есть");
    let old = c.w.get(note);
    c.w.set(note, B::Concrete);
    let r = look(&c);
    assert!(r.boxes.lost.iter().any(|m| m.at == note && m.why == Why::Stale));
    assert_eq!(r.stray_notes, [note]);
    c.w.set(note, old);
    // Дверь квартиры замурована: пропала квартира и всё, что за ней.
    let door = c.flats.keys().copied().filter(|d| c.w.get(*d) == B::Locked && d[1] == G + 1 + FLOOR).min().expect("запертые квартиры есть");
    let had = c.w.get(door);
    for y in 0..2 {
        c.w.set([door[0], door[1] + y, door[2]], B::Concrete);
    }
    assert!(look(&c).flats.lost.iter().any(|m| m.at == door && m.why == Why::Stale));
    c.w.set_door(door, had);
    // Два одинаковых номера в доме.
    let (a, b) = {
        let mut same: Vec<Cell> = c.flats.keys().copied().filter(|d| c.place_at(*d) == c.place_at(door)).collect();
        same.sort_unstable();
        (same[0], same[1])
    };
    let n = c.flats[&a];
    c.flats.insert(b, n);
    assert_eq!(look(&c).repeats, [(c.place_at(door).expect("квартира в здании"), n)]);
}

/// Отсидеться там, куда улей не достанет, почти негде: на крыши есть лестницы, на карантинную стену не забраться.
#[test]
fn few_havens_from_the_horde() {
    each_seed(|seed| {
        let mut c = City::new(seed);
        let glass: Vec<Cell> = c.w.blocks().filter(|(_, b)| *b == B::Glass).map(|(at, _)| at).collect();
        glass.into_iter().for_each(|[x, y, z]| c.w.put(x, y, z, B::Air));
        let all = havens(&c, &Nav::new(&c.w));
        let sum: usize = all.iter().map(|h| h.1).sum();
        let big = all.first().copied().unwrap_or(([0; 3], 0));
        println!("сид {seed}: {sum} клеток, больше всего {big:?}");
        assert!(sum < 4_000 && big.1 < 900, "сид {seed}: {sum} клеток, больше всего {big:?}");
    });
}

/// История квартиры не вылезает из дома: свечи, грядки и тайники жильцов не стоят посреди улицы.
#[test]
fn stories_stay_indoors() {
    each_seed(|seed| {
        let c = City::new(seed);
        // Колодец с тайником бывает во дворе, свеча там под землёй.
        let out = |at: Cell| at[1] > G && !c.places.iter().any(|p| (p.r.x0 - 3..=p.r.x1 + 3).contains(&at[0]) && (p.r.z0 - 3..=p.r.z1 + 3).contains(&at[2]));
        let lost: Vec<Cell> = c.w.blocks().filter(|(at, b)| *b == B::Candle && out(*at)).map(|(at, _)| at).collect();
        assert!(lost.is_empty(), "сид {seed}: свечи на улице {lost:?}");
        let lost: Vec<Cell> = c.boxes.iter().filter(|b| b.1 == Kind::Flat && matches!(b.2, Theme::Stash | Theme::Hoarder | Theme::Doctor) && out(b.0)).map(|b| b.0).collect();
        assert!(lost.is_empty(), "сид {seed}: тайники на улице {lost:?}");
    });
}
