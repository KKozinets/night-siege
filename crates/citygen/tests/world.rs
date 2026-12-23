//! Мир передаётся по сети сидом, поэтому на любой машине один сид обязан дать тот же мир до блока.
//! Эталонные хеши печатает этот же тест с переменной PRINT_HASHES.
use world::Digest;

const HASHES: [u64; 20] = [
    0x06636fb31fa0c9ef,
    0xdf3330dc81145575,
    0x9477eef32ab2d343,
    0x0e29a63d189e8739,
    0xd36e1eb21b58ca2c,
    0x1563da5051e9cab6,
    0x25554f8ffa782e10,
    0xf20c55c4d08fd435,
    0xd9e72b6ffe2b7f88,
    0xce0446afdeeab9ea,
    0xb5dd3e80d9747bc9,
    0xef1f0eed680d5422,
    0x418f62279aa146db,
    0xcca82555bd98ba0a,
    0x10cdf408a37ed467,
    0x56a7dee3096f312c,
    0x2378c047312eda3a,
    0x167633642bc5e639,
    0x0e9b2f0c7b13741e,
    0xa64475cab8ea61d6,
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
