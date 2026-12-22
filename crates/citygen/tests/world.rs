//! Мир передаётся по сети сидом, поэтому на любой машине один сид обязан дать тот же мир до блока.
//! Эталонные хеши сняты на Linux; CI проверяет их на Windows и Linux.
use world::Digest;

const HASHES: [u64; 20] = [
    0x53a919c86f0ed066,
    0x5e04fd595f4ce0cf,
    0x53a2225672763fc1,
    0x499f45fd7a296b82,
    0x816b9d4f0b9c725c,
    0x6be4f7f5e1d7d6e7,
    0x167895056030fbfd,
    0x3310b0079fad87ca,
    0xd91943aa37723ab7,
    0x9051da077960ae78,
    0x6a3216db74932878,
    0xc46a26bd8832f846,
    0x335fb7d599c5a351,
    0x3f1d54a62d8d9dee,
    0x877df076e5050d0e,
    0xe8dd7a1e6c716096,
    0xf8b24c6b0972b000,
    0xd4e3b0693502804c,
    0xb0902b890424b86d,
    0xba19deec187ad5dc,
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
