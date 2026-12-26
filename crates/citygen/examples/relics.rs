//! Города, где вещей для самолёта меньше положенного: `relics <размер 0–2> <первый сид> <сколько>`.
fn main() {
    let a: Vec<u64> = std::env::args().skip(1).map(|x| x.parse().expect("число")).collect();
    let [size, first, count] = a[..] else { panic!("нужно: размер 0–2, первый сид, сколько городов") };
    for seed in first..first + count {
        let n = citygen::City::sized(seed, citygen::SIZES[size as usize]).field.relics.len();
        if n < 7 {
            println!("сид {seed}: мест с вещами {n}");
        }
    }
}
