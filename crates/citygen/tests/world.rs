//! Мир передаётся по сети сидом, поэтому на любой машине один сид обязан дать тот же мир до блока.
//! Эталонные хеши печатает этот же тест с переменной PRINT_HASHES.
use world::Digest;

const HASHES: [u64; 20] = [
    0x599e4bf5dc1336ef,
    0xf127f53920d0945a,
    0x435abe6d714995ca,
    0x897c9f745bceac8d,
    0xcbab019faea126d0,
    0x81f1549ba8548945,
    0x5fbac9fb3e17853c,
    0x3e697f223e7c5372,
    0xf4ee484ff7d1f217,
    0x1920461ef960e571,
    0x4b1936dde63496dc,
    0x4ab6dbc43d28f0dd,
    0x62491dd7996bd110,
    0xef8b0a89b2d9d967,
    0x925eb64c2c920fdc,
    0xea80bbe7fd54906e,
    0xf90b9d0704fb4a48,
    0x4cea83e96df3db82,
    0xc473766a4e82a44f,
    0x5dda3bcdbb4265a6,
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
