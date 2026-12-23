//! Мир передаётся по сети сидом, поэтому на любой машине один сид обязан дать тот же мир до блока.
//! Эталонные хеши печатает этот же тест с переменной PRINT_HASHES.
use world::Digest;

const HASHES: [u64; 20] = [
    0xb21c707c9b7f54a9,
    0xd22e68c2ec7e0406,
    0x5629a893530a963b,
    0x40d7aa3e7e6818f0,
    0x1b91ab6247aab792,
    0x634b15a4e4534e81,
    0xb8f386f79bda8636,
    0x05c7c2b077b100ed,
    0x5d37ab3b9145e35f,
    0x7644d9ae98cb12cb,
    0x606db789b5b155ba,
    0x539b2137d81db2cb,
    0xcd995210bf4053b6,
    0x386642707fb152a1,
    0x66d2af06e823980f,
    0x776bdb56b2e4743d,
    0xfa8d6cf6e191f1c3,
    0xc81f19a212c81dfe,
    0xca4880c7c0997a80,
    0x74039c909c26ad37,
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
