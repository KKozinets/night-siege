//! Мир передаётся по сети сидом, поэтому на любой машине один сид обязан дать тот же мир до блока.
//! Эталонные хеши печатает этот же тест с переменной PRINT_HASHES.
use world::Digest;

const HASHES: [u64; 20] = [
    0x1b432ca4f0a2f52e,
    0xe0c92424d778b4ae,
    0xe61a75cd7c47905c,
    0x8b5cccf48adbe58e,
    0xb4e4113d8b7e4a90,
    0xafdcb6077b15938c,
    0x40b3a98e313ee08a,
    0xebc8d487ac087b89,
    0x5824a8483459c681,
    0xcdd7d6505b978abf,
    0xa4152098d25c2ac2,
    0x9ad81f6a972fc4f7,
    0x58bda32d2f52a44e,
    0x95cdec85dc1bdb54,
    0x4e1fc647d7de0964,
    0x9b54d96d8a9f5d2d,
    0xdea81ebf838b0811,
    0x516a5ee0f675342e,
    0x45dc206d0576214f,
    0x08fd84870ddd57e1,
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
