//! `run` без агента на этих сидах даёт то же состояние, что код до разделения на крейты (сверка снята со старого кода).
//! Заодно проверяет, что партия не зависит от машины: тригонометрия только из `world::math`.
use std::process::Command;

const GOLDEN: [(u64, &str); 6] = [(1, "38bfbac9348ea493"), (2, "90860bed08d764e2"), (3, "d80e50863c237970"), (5, "a610beb3c7f3a119"), (7, "ba677dae701090d4"), (8, "3d5606d14083be1f")];

#[test]
fn run_matches_old_code() {
    for (seed, want) in GOLDEN {
        let out = Command::new(env!("CARGO_BIN_EXE_run")).args([&seed.to_string(), "20", "none"]).output().expect("run запускается");
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(out.status.success(), "сид {seed}: run упал");
        assert!(text.contains(&format!("СВЕРКА {want}")), "сид {seed}: состояние отличается от старого кода\n{text}");
    }
}
