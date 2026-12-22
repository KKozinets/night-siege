//! Ход улья для Claude: отдать приказы (файл или stdin через «-») и дождаться следующего донесения.
use std::{fs, io::Read, path::Path, time::*};
fn main() {
    let d = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../hive");
    let a: Vec<String> = std::env::args().skip(1).collect();
    if let Some(f) = a.first() {
        let mut t = String::new();
        if f == "-" { std::io::stdin().read_to_string(&mut t).unwrap(); } else { t = fs::read_to_string(f).unwrap(); }
        fs::write(d.join("orders.tmp"), t).unwrap();
        fs::rename(d.join("orders.tmp"), d.join("orders.json")).unwrap();
    }
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(110) {
        let seen = fs::read_to_string(d.join("seen.txt")).unwrap_or_default();
        if let Ok(r) = fs::read_to_string(d.join("report.txt")) {
            let n = r.lines().next().unwrap_or("").to_string();
            if n != seen {
                if seen.is_empty() { println!("{}\n", fs::read_to_string(d.join("briefing.txt")).unwrap_or_default()); }
                fs::write(d.join("seen.txt"), &n).unwrap();
                println!("{}", r.split_once('\n').map_or("", |x| x.1));
                return;
            }
        }
        std::thread::sleep(Duration::from_millis(150));
    }
    println!("НОВЫХ ДОНЕСЕНИЙ НЕТ");
}
