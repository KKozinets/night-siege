//! Мир передаётся по сети сидом, поэтому на любой машине один сид обязан дать тот же мир до блока.
//! Эталонные хеши печатает этот же тест с переменной PRINT_HASHES.
use world::Digest;

const HASHES: [u64; 20] = [
    0x330aeb5c3a93a3d5,
    0x9fa9e98e172cb91a,
    0x71c09aafe5d95b2e,
    0xb50ceb0fb2942c75,
    0xe725104e24572735,
    0x7bda4fc0946cf28c,
    0x6a68cd51900d7555,
    0xa1d02cc0d2722bdd,
    0x70e0c11a47b93db1,
    0x23051687f98aab3a,
    0xe57efa42b665a74a,
    0xf119dd4db67fa431,
    0x5a2386af0cc4f2c9,
    0x97d8a30de3f0ddd9,
    0xc73abe3df7072f3a,
    0xb0e0acd4c4469e47,
    0x8d4b4fd372159227,
    0xd1211dbece204d36,
    0xaebc95a318ea0b05,
    0xb29639135cd0df7a,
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
