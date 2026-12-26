//! `run` без разума улья и со встроенным разумом на этих сидах даёт записанное состояние на любой машине: тригонометрия только из `world::math`.
//! Поведение тел или город изменились намеренно — запусти тест с переменной PRINT_DIGESTS=1 и `--nocapture`, перенеси числа сюда и напиши в PR почему.
use std::process::Command;

const GOLDEN: [(u64, &str, &str); 9] = [
    (1, "none", "189ec2bb7d8f0dd0"),
    (2, "none", "3e62c3e07d3b0040"),
    (3, "none", "74d98647fd5ce299"),
    (5, "none", "16f3235a9c3b4d61"),
    (7, "none", "84510869f74c2792"),
    (8, "none", "fc4169a6942a56d1"),
    (2, "builtin", "04f2276b7a8c9120"),
    (4, "builtin", "41ba4940474354da"),
    (5, "builtin", "621b4fc6c58a4b94"),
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
