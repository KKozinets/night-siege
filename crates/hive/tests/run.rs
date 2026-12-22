//! `run` без разума улья на этих сидах даёт записанное состояние на любой машине: тригонометрия только из `world::math`.
//! Поведение тел или город изменились намеренно — запусти тест с переменной PRINT_DIGESTS=1 и `--nocapture`, перенеси числа сюда и напиши в PR почему.
use std::process::Command;

const GOLDEN: [(u64, &str); 6] = [
    (1, "97c44dcd52d03cad"),
    (2, "2b3f6a63428b618c"),
    (3, "12d02a1467408153"),
    (5, "614a593e4c942385"),
    (7, "045fc2448db4f5f8"),
    (8, "d9ff07445de99117"),
];

fn digest(seed: u64) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_run")).args([&seed.to_string(), "8", "none"]).output().expect("run запускается");
    assert!(out.status.success(), "сид {seed}: run упал");
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    text.lines().find_map(|l| l.strip_prefix("СВЕРКА ")).map(str::to_string).unwrap_or_else(|| panic!("сид {seed}: нет строки СВЕРКА\n{text}"))
}

#[test]
fn run_is_the_same_on_any_machine() {
    let got: Vec<String> = std::thread::scope(|s| {
        let jobs: Vec<_> = GOLDEN.iter().map(|&(seed, _)| s.spawn(move || digest(seed))).collect();
        jobs.into_iter().map(|j| j.join().expect("партия прошла")).collect()
    });
    if std::env::var("PRINT_DIGESTS").is_ok() {
        for ((seed, _), d) in GOLDEN.iter().zip(&got) {
            println!("    ({seed}, \"{d}\"),");
        }
        return;
    }
    for ((seed, want), d) in GOLDEN.iter().zip(&got) {
        assert_eq!(d, want, "сид {seed}: состояние отличается от эталона");
    }
}
