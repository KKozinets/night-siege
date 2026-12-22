//! Мир передаётся по сети сидом, поэтому на любой машине один сид обязан дать тот же мир до блока.
//! Эталонные хеши печатает этот же тест с переменной PRINT_HASHES.
use world::Digest;

const HASHES: [u64; 20] = [
    0x1b9280c14ebf17c0,
    0xe6a662e70032c5e5,
    0x0a4199b9a665b5a4,
    0x7f3b48e87b914922,
    0x743da6c43aff68d6,
    0x42b19221b13428a4,
    0xf5fcef9a1ecb0939,
    0x195500dcd21f233b,
    0x6b824fcca6522695,
    0xcb89d3e2d00fece7,
    0x5690ba40a4906aeb,
    0x6d6baf56961c4f7b,
    0x21688397529b8834,
    0xf644b61601812a27,
    0x7b0a9771e70b0993,
    0x7118a5cd02bdb882,
    0xd09d90ef4b1c190a,
    0x4f736ca3089ae5c8,
    0x1590a4fab09dd0ef,
    0x0e4d418cc3405fa9,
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
