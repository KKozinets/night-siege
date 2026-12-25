//! `run` без разума улья и со встроенным разумом на этих сидах даёт записанное состояние на любой машине: тригонометрия только из `world::math`.
//! Поведение тел или город изменились намеренно — запусти тест с переменной PRINT_DIGESTS=1 и `--nocapture`, перенеси числа сюда и напиши в PR почему.
use std::process::Command;

const GOLDEN: [(u64, &str, &str); 9] = [
    (1, "none", "c7afc6096ce0150e"),
    (2, "none", "f9283966597f284d"),
    (3, "none", "2fd1fdfda54df600"),
    (5, "none", "8000548bb4b370af"),
    (7, "none", "feb030d4ef9f598d"),
    (8, "none", "29bfc68e4d8a4e09"),
    (2, "builtin", "676b0caf2a717113"),
    (4, "builtin", "2e4c966df1be1993"),
    (5, "builtin", "4243010e1969f0bd"),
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
