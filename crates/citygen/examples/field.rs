//! Аэродром города: полоса, самолёт, хлам. Числа для проверочных снимков: cargo run --release -p citygen --example field -- 1
use citygen::City;

fn main() {
    let seed = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(1);
    let c = City::new(seed);
    let f = &c.field;
    println!("полоса {:?}\nразбег {:?}\nсамолёт {:?}\nгенератор {:?}\nмачты {:?}", f.strip, f.run, f.plane, f.gen_set, f.masts);
    for (i, j) in f.junk.iter().enumerate() {
        println!("{i:2} {:?} x {}..{} z {}..{} к обочине {:?} вид {}", j.kind, j.r.x0, j.r.x1, j.r.z0, j.r.z1, j.by, j.look);
    }
}
