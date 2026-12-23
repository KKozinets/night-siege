//! Мир передаётся по сети сидом, поэтому на любой машине один сид обязан дать тот же мир до блока.
//! Эталонные хеши печатает этот же тест с переменной PRINT_HASHES.
use world::Digest;

const HASHES: [u64; 20] = [
    0xced349e9d0157c18,
    0x96b290e0904f6f99,
    0xd05eec6f8512681e,
    0xaa524090236d633d,
    0x8548bf8c9bae9659,
    0x5682b86b4b612d53,
    0x44d6fd2d70179f15,
    0xff743645db399b23,
    0x4c2c624e4c57741b,
    0x5a94e326ed9f9c0c,
    0xc3765eac169951c5,
    0x9249140ddc98d747,
    0x108648318abb0c92,
    0x56b1fd0b4046db49,
    0x25796b32f05d169e,
    0x4202cd3a6cdad36c,
    0x551c2790498f6316,
    0x169d3d829732bf18,
    0xcc6d4071c5ede45b,
    0xa982f6882f48b993,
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
