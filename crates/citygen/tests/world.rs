//! Мир передаётся по сети сидом, поэтому на любой машине один сид обязан дать тот же мир до блока.
//! Эталонные хеши печатает этот же тест с переменной PRINT_HASHES.
use world::Digest;

const HASHES: [u64; 20] = [
    0xa2d15e77978de9d6,
    0x5cedbf695f14951b,
    0x11bd9e5579256af7,
    0xc108ad105d47f2d4,
    0x043a035099b6b3f0,
    0xc1093e60f91a24d9,
    0xa8f5d764338ae6e0,
    0x0c4b05f65239e312,
    0xc4c13841c8d0ef77,
    0xc128fd6b5fdbee94,
    0x75bfa6cf2b339b66,
    0x184c7bb4bd141780,
    0x5d8b4ef9ac78d8ea,
    0x23a0a6c33980db65,
    0x448740b74bc318fb,
    0x19ae448cd4e4497c,
    0xdf0c82ce851d2be4,
    0x0c5eee292933724e,
    0x3007bc856ffcc775,
    0x2f8f254d13281c6f,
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
