//! Мир передаётся по сети сидом, поэтому на любой машине один сид обязан дать тот же мир до блока.
//! Эталонные хеши печатает этот же тест с переменной PRINT_HASHES.
use world::Digest;

const HASHES: [u64; 20] = [
    0xf4417df3b5e143a1,
    0xabf26522fca3090e,
    0x1356c269d41dbfee,
    0xea44e8b706d46b84,
    0x18a91670096d86ca,
    0xaebc0fc04cc64876,
    0x9f8f8d437e21f694,
    0xefcf129ca18c9af5,
    0x2e0ea34af3d30d70,
    0x03a5ddf09a4a9534,
    0xf1c8efff4e99c1de,
    0xeff4089b75b419f9,
    0xce660e4bf13d65de,
    0xfa347836c957b3b4,
    0xf913573f165fea6d,
    0xaa93969c64a19fe7,
    0x96ae87b2ecc277b9,
    0x68cf806d07c9d48b,
    0x36ca7fb480afc6d3,
    0xfad6ce605b05a5ce,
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

/// Сервер и клиент одной партии делят город: он такой же, как построенный заново, и правки одного другому не видны.
#[test]
fn shared_city_is_the_same_and_copies_are_apart() {
    let sum = |c: &citygen::City| {
        let mut d = world::Digest::default();
        c.w.digest(&mut d);
        c.digest(&mut d);
        d.value()
    };
    let t = std::time::Instant::now();
    let whole = citygen::City::new(3);
    let built = t.elapsed();
    let mut a = citygen::City::shared(3, citygen::Size::default());
    let t = std::time::Instant::now();
    let b = citygen::City::shared(3, citygen::Size::default());
    println!("постройка {built:?}, копия {:?}, блоки занимают {:.1} МБ", t.elapsed(), a.w.bytes() as f32 / 1e6);
    assert_eq!((sum(&whole), sum(&whole)), (sum(&a), sum(&b)));
    let door = *a.flats.keys().next().expect("в городе есть квартиры");
    a.w.set_door(door, world::B::Air);
    assert!(a.w.get(door) == world::B::Air && b.w.get(door) != world::B::Air);
    assert!(citygen::City::shared(3, citygen::Size::default()).w.same(&whole.w), "правки партии не попали в общий город");
    assert!(a.w.bytes() < 40_000_000, "{} байт", a.w.bytes());
}
