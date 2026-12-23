//! Мир передаётся по сети сидом, поэтому на любой машине один сид обязан дать тот же мир до блока.
//! Эталонные хеши печатает этот же тест с переменной PRINT_HASHES.
use world::Digest;

const HASHES: [u64; 20] = [
    0x8a1c0d016bba9728,
    0xdb0b366333712c94,
    0x11bd9e5579256af7,
    0xc108ad105d47f2d4,
    0xb66871c0fa887f02,
    0x1c1356cc3a935504,
    0x3659b46cc8a028dd,
    0x5508ea16453fbef1,
    0x353ceeca21f97950,
    0x6c5446a82053435e,
    0x23bbb708738d3d57,
    0x184c7bb4bd141780,
    0xde8ba30dafa4924d,
    0x26dbe23c19978dd2,
    0xd6fd52e9eaffd659,
    0x8ef257e82d12cc7b,
    0xa4265bbd1ce78b02,
    0x602ec580599dc761,
    0xfe7c2b00227ea77a,
    0x73c5150a68137ea3,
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
