//! Срез города вокруг точки: slice <сид> <x> <y> <z>. Четыре высоты от пола до крыши, X — сама точка.
use citygen::*;
use world::*;

fn main() {
    let a: Vec<i32> = std::env::args().skip(1).map(|n| n.parse().unwrap()).collect();
    let c = City::new(a[0] as u64);
    for y in a[2] - 1..=a[2] + 2 {
        println!("y = {y}");
        for z in a[3] - 7..=a[3] + 7 {
            let line: Vec<String> = (a[1] - 7..=a[1] + 7)
                .map(|x| {
                    let b = c.w.get([x, y, z]);
                    let s = if b == B::Air { "··".into() } else { format!("{b:?}").chars().take(2).collect::<String>() };
                    if (x, z) == (a[1], a[3]) { format!("[{s}]") } else { format!(" {s} ") }
                })
                .collect();
            println!("{}", line.concat());
        }
    }
}
