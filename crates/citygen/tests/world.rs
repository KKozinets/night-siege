//! Мир передаётся по сети сидом, поэтому на любой машине один сид обязан дать тот же мир до блока.
//! Эталонные хеши печатает этот же тест с переменной PRINT_HASHES.
use world::Digest;

const HASHES: [u64; 20] = [
    0xe13d810d35eedcdb,
    0x618149b3d576a50f,
    0x3cf527290a12321d,
    0x3a1606dcc296ddb3,
    0x6b5e932581c4633f,
    0xa47d76b942a781f0,
    0xfb2961db7d612509,
    0x2f1de9c1353ea885,
    0x09fb172bd540de6a,
    0x4cdf7a090519efde,
    0x2912b8349599cc7b,
    0x7b1b739b1615cbca,
    0x4c1f5f9d208cbf1a,
    0x13b53baa560e85a2,
    0xb2c36bc84527826d,
    0x9c07d4d1d6990d3a,
    0x1152750823e7d49b,
    0x3746419cf86a6880,
    0x09c4c01386f6371d,
    0x18824787abe8ee6e,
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
