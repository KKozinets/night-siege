//! `run` без агента повторяем: два запуска на одной машине с одним сидом дают одно состояние.
//!
//! Совпадение со старым кодом до разделения на крейты проверено один раз при переносе
//! (см. docs/next-steps.md). В CI его не сверяем: функции вроде sin и atan2 берутся из системной
//! библиотеки, и на другом процессоре партия расходится в последних битах.
use std::process::Command;

fn digest(seed: u64) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_run")).args([&seed.to_string(), "3", "none"]).output().expect("run запускается");
    assert!(out.status.success(), "сид {seed}: run упал");
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    text.lines().find(|l| l.starts_with("СВЕРКА ")).map(str::to_string).unwrap_or_else(|| panic!("сид {seed}: нет строки СВЕРКА\n{text}"))
}

#[test]
fn run_repeats_exactly() {
    for seed in [2, 5] {
        assert_eq!(digest(seed), digest(seed), "сид {seed}: два запуска разошлись");
    }
}
