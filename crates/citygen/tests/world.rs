//! Мир передаётся по сети сидом, поэтому на любой машине один сид обязан дать тот же мир до блока.
//! Эталонные хеши печатает этот же тест с переменной PRINT_HASHES.
use world::Digest;

const HASHES: [u64; 20] = [
    0x51a9913ec9ab37c5,
    0xe8d5a67e8e0cf956,
    0x9368cedbc89d6534,
    0x06896c28c76abec4,
    0xb645ee5fe09c22a5,
    0x90b2b6585c3538c0,
    0xdb20dfc56b6878cd,
    0x05b9974571072d54,
    0xebede459378bd0d2,
    0x086672d1faa9e7fa,
    0x2810820f7911b649,
    0x592f21c5582d1b7e,
    0x5c200edbb88a213c,
    0x360f0d6cf555f524,
    0x8596794e88607ba8,
    0xeb927be1a212bcda,
    0x32674f06500a89cc,
    0x31d4dfc8f2d60c76,
    0x3e4d8995e57559d4,
    0xaa6a35416221c45d,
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
