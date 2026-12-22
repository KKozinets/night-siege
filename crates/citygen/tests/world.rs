//! Мир передаётся по сети сидом, поэтому на любой машине один сид обязан дать тот же мир до блока.
//! Эталонные хеши печатает этот же тест с переменной PRINT_HASHES.
use world::Digest;

const HASHES: [u64; 20] = [
    0x7fb920969bf97be9,
    0xd2309abf51838e57,
    0xff571b4b892230a1,
    0x232c7ba72255a29a,
    0xee5fa757299d4fa4,
    0x4e8c3068d5eb8655,
    0x8b64731c39dc8996,
    0xce46a5b06986e1df,
    0x9e6384ae235aae58,
    0x228a875e3b683e33,
    0x0a95f0c21c057326,
    0x105f54822f5117ba,
    0x479193c4c47a1676,
    0x81536392f5678e0b,
    0x5d61d2d4e34f67bc,
    0x612b9a28fff6c6dc,
    0x95ea30614fea1430,
    0x6e49b9005747279d,
    0xac2eee795979c97a,
    0x258992a8ef74d1d9,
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
