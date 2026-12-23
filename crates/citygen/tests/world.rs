//! Мир передаётся по сети сидом, поэтому на любой машине один сид обязан дать тот же мир до блока.
//! Эталонные хеши печатает этот же тест с переменной PRINT_HASHES.
use world::Digest;

const HASHES: [u64; 20] = [
    0x38a0a855ab293b0f,
    0xa22be50b22fd75e7,
    0x1f85ac7e8c1226d9,
    0x445dcfd8288415a3,
    0x5eefd47592fa8cec,
    0x2c7c32c439cac090,
    0xc46bc94cebc7a430,
    0x628c2b15a2140c53,
    0x6f261c402cb834fd,
    0x83f55168e3cfc155,
    0x7367cfaaf5290d67,
    0xf80a62982288ccdb,
    0xed93e5923f8ba3bb,
    0x1042f0597a18261b,
    0x30bf876cfe7ae12d,
    0x1e0c08015c052cab,
    0xf8fe0b7eb8a852f6,
    0x833b030f1ea95e62,
    0xd6ac570293bdbb07,
    0xf90f1bf264b8ed5a,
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
