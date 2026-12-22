//! Мир передаётся по сети сидом, поэтому на любой машине один сид обязан дать тот же мир до блока.
//! Эталонные хеши печатает этот же тест с переменной PRINT_HASHES.
use world::Digest;

const HASHES: [u64; 20] = [
    0x7c2810011a026651,
    0x7136efca87b5d631,
    0x0f6ef9044e2f8c66,
    0xcb779a6ee2226580,
    0xe5592b840089a77d,
    0x5f92fc111854f55b,
    0xf5664c56dfa5ab8e,
    0x30439eeb4fc696a5,
    0xa24d0d5ea215b133,
    0x7c31057e5ff03bf9,
    0x2b38824eccf342af,
    0x5532aeeb904e6f38,
    0x0a758b887277febc,
    0x0c587f6e856c3555,
    0x2eaacb3e4a71f22a,
    0x076be290598f2b9f,
    0x63e6c2248c15facb,
    0xd033144a14f21f2f,
    0xc481c4222f1e9d21,
    0xd66da929dc7207d4,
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
