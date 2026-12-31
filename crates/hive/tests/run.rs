//! `run` без разума улья и со встроенным разумом на этих сидах даёт записанное состояние на любой машине: тригонометрия только из `world::math`.
//! Поведение тел или город изменились намеренно — запусти тест с переменной PRINT_DIGESTS=1 и `--nocapture`, перенеси числа сюда и напиши в PR почему.
use std::process::Command;

const GOLDEN: [(u64, &str, &str); 9] = [
    (1, "none", "1d8903703f3f9ddd"),
    (2, "none", "2d5ff52e12680f95"),
    (3, "none", "887d7dd180d6d009"),
    (5, "none", "1d790c02ca5436fc"),
    (7, "none", "67fc1e7af5ebc567"),
    (8, "none", "03c2ed7181582ca1"),
    (2, "builtin", "67a20ce07beb8105"),
    (4, "builtin", "1c01048030058f6b"),
    (5, "builtin", "aeb63695b7e5ddeb"),
];

fn digest(seed: u64, mind: &str) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_run")).args([&seed.to_string(), "8", mind]).output().expect("run запускается");
    assert!(out.status.success(), "сид {seed}: run упал");
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    text.lines().find_map(|l| l.strip_prefix("СВЕРКА ")).map(str::to_string).unwrap_or_else(|| panic!("сид {seed}: нет строки СВЕРКА\n{text}"))
}

#[test]
fn run_is_the_same_on_any_machine() {
    let got: Vec<String> = std::thread::scope(|s| {
        let jobs: Vec<_> = GOLDEN.iter().map(|&(seed, mind, _)| s.spawn(move || digest(seed, mind))).collect();
        jobs.into_iter().map(|j| j.join().expect("партия прошла")).collect()
    });
    if std::env::var("PRINT_DIGESTS").is_ok() {
        for ((seed, mind, _), d) in GOLDEN.iter().zip(&got) {
            println!("    ({seed}, \"{mind}\", \"{d}\"),");
        }
        return;
    }
    for ((seed, mind, want), d) in GOLDEN.iter().zip(&got) {
        assert_eq!(d, want, "сид {seed}, {mind}: состояние отличается от эталона");
    }
}
