//! Мир передаётся по сети сидом, поэтому на любой машине один сид обязан дать тот же мир до блока.
//! Эталонные хеши печатает этот же тест с переменной PRINT_HASHES.
use world::Digest;

const HASHES: [u64; 20] = [
    0x3910a61de7be31b2,
    0x46bd7695c4f44365,
    0xc36cfade6cb19e97,
    0xab2dd0dfc9f7f2a9,
    0x36389571d6bdc5b5,
    0x3f8f617777fb2714,
    0x0dc68e84768fad3c,
    0xa12d62fd3c62a545,
    0x4a427d8a19de6309,
    0x6c579953a94da9d5,
    0xced595629285672e,
    0x02757dce558a1094,
    0x7d599961bb2ca8a3,
    0x06cdba899c849a07,
    0xf509a20e387c0f8a,
    0x987dc7db8002bbb0,
    0xaf3522a2f0ece004,
    0x3478a42496dcd8d7,
    0xee8a5f85619f1ccb,
    0xcdc942d95ce54efd,
];

fn hash(seed: u64) -> u64 {
    let c = citygen::City::new(seed);
    let mut d = Digest::default();
    c.w.digest(&mut d);
    let mut flats: Vec<_> = c.flats.iter().collect();
    flats.sort();
    for (k, v) in flats {
        d.put(((k[0] as u64) << 40) ^ ((k[1] as u64) << 20) ^ k[2] as u64 ^ ((*v as u64) << 56));
    }
    d.value()
}

#[test]
fn same_world_for_seeds_1_to_20() {
    if std::env::var("PRINT_HASHES").is_ok() {
        for s in 1..=20 {
            println!("{:#018x},", hash(s));
        }
        return;
    }
    for (i, want) in HASHES.iter().enumerate() {
        let seed = i as u64 + 1;
        assert_eq!(hash(seed), *want, "сид {seed}: мир отличается от эталона");
    }
}

#[test]
fn flat_numbers_do_not_repeat_in_a_building() {
    let c = citygen::City::new(3);
    let mut seen = std::collections::HashSet::new();
    for (door, n) in &c.flats {
        if let Some(p) = c.place_at(*door) {
            assert!(seen.insert((p, *n)), "в здании {p} два раза квартира {n}");
        }
    }
}

/// Сервер и клиент одной партии делят город: он такой же, как построенный заново, и правки одного другому не видны.
#[test]
fn shared_city_is_the_same_and_copies_are_apart() {
    let sum = |c: &citygen::City| {
        let mut d = world::Digest::default();
        c.w.digest(&mut d);
        c.digest(&mut d);
        d.value()
    };
    let t = std::time::Instant::now();
    let whole = citygen::City::new(3);
    let built = t.elapsed();
    let mut a = citygen::City::shared(3, citygen::Size::default());
    let t = std::time::Instant::now();
    let b = citygen::City::shared(3, citygen::Size::default());
    println!("постройка {built:?}, копия {:?}, блоки занимают {:.1} МБ", t.elapsed(), a.w.bytes() as f32 / 1e6);
    assert_eq!((sum(&whole), sum(&whole)), (sum(&a), sum(&b)));
    let door = *a.flats.keys().next().expect("в городе есть квартиры");
    a.w.set_door(door, world::B::Air);
    assert!(a.w.get(door) == world::B::Air && b.w.get(door) != world::B::Air);
    assert!(citygen::City::shared(3, citygen::Size::default()).w.same(&whole.w), "правки партии не попали в общий город");
    assert!(a.w.bytes() < 40_000_000, "{} байт", a.w.bytes());
}
