//! Похоже ли жильё на настоящее: real <сид> <сид>. Печатает нарушения правил из теста `real` и как часто встречается каждая комната.
use citygen::*;
use std::collections::BTreeMap;

fn main() {
    let a: Vec<u64> = std::env::args().skip(1).map(|s| s.parse().unwrap()).collect();
    let (mut bad, mut roles, mut shown) = (BTreeMap::new(), BTreeMap::new(), BTreeMap::new());
    let mut homes = 0;
    for seed in a[0]..=a[1] {
        let c = City::new(seed);
        homes += c.flats.len();
        for r in &c.rooms {
            *roles.entry(r.role).or_insert(0) += 1;
        }
        for (what, at) in oddities(&c) {
            *bad.entry(what).or_insert(0) += 1;
            let n = shown.entry(what).or_insert(0);
            *n += 1;
            if *n <= 6 {
                println!("{seed} @{},{},{} {what} {:?}: {}", at[0], at[1], at[2], c.w.get(at), c.place_at(at).map_or("вне домов", |i| &c.places[i].name));
            }
        }
    }
    println!("квартир с номером {homes}, комнаты {roles:?}\nнарушений {bad:?}");
}
