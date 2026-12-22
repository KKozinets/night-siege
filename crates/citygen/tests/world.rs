//! Мир передаётся по сети сидом, поэтому на любой машине один сид обязан дать тот же мир до блока.
//! Эталонные хеши печатает этот же тест с переменной PRINT_HASHES.
use world::Digest;

const HASHES: [u64; 20] = [
    0x45d6b411b3f526c0,
    0x840a4c7d75bcdc9f,
    0x5647263b3bea6c3f,
    0xe4dbf8d0fce499cd,
    0x6132f764ec5e5fee,
    0xfad692467eed3aaa,
    0xc2ddf16dd55b71c6,
    0x3d9e0ada10b005b0,
    0x10b98a4da9b3f1b7,
    0x7af152300d893dd3,
    0x2e911efc14a736e9,
    0xc6819260fa3bf5d1,
    0xebddb12ba019c2b7,
    0x8d0851b198523a76,
    0x1b03928ce7b809a2,
    0xb54f96abd9646a90,
    0xc47f2cf3c4701c35,
    0xcc90a87d39eeb155,
    0x49c2805a00cd4b4b,
    0x0b1a752cee89ad8a,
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
