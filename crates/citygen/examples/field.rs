//! Аэродром города: полоса, самолёт, хлам, вещи. Числа для проверочных снимков: cargo run --release -p citygen --example field -- 1 [размер 0..2]
use citygen::{City, SIZES};

fn main() {
    let n = |k: usize, d: u64| std::env::args().nth(k).and_then(|s| s.parse().ok()).unwrap_or(d);
    let c = City::sized(n(1, 1), SIZES[n(2, 1) as usize]);
    let f = &c.field;
    println!("полоса {:?}\nразбег {:?}\nсамолёт {:?}\nгенератор {:?}\nмачты {:?}", f.strip, f.run, f.plane, f.gen_set, f.masts);
    for (i, j) in f.junk.iter().enumerate() {
        println!("{i:2} {:?} x {}..{} z {}..{} к обочине {:?} вид {}", j.kind, j.r.x0, j.r.x1, j.r.z0, j.r.z1, j.by, j.look);
    }
    for r in &f.relics {
        println!("{:?} {} в {:?}, {:?}: {}", r.need, r.n, r.at, r.room, c.place_at(r.at).map_or("не в здании", |i| c.places[i].name.as_str()));
    }
}
