//! `run` без разума улья и со встроенным разумом на этих сидах даёт записанное состояние на любой машине: тригонометрия только из `world::math`.
//! Поведение тел или город изменились намеренно — запусти тест с переменной PRINT_DIGESTS=1 и `--nocapture`, перенеси числа сюда и напиши в PR почему.
use std::process::Command;

const GOLDEN: [(u64, &str, &str); 9] = [
    (1, "none", "c16f67d8645f0de7"),
    (2, "none", "d0e8b2534382d937"),
    (3, "none", "8b3e616c0c3752be"),
    (5, "none", "9db76958c1bc987b"),
    (7, "none", "fe308edabe6dedfb"),
    (8, "none", "e87d669976129659"),
    (2, "builtin", "d393f444e0093a2a"),
    (4, "builtin", "6e05295237c0c905"),
    (5, "builtin", "391b85f0b04732e5"),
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
