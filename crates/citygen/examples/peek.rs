//! Заглянуть в город без игры.
//! peek сид — все места с участками; peek сид слово — только с этим словом в названии;
//! peek сид x y z [полуширина] — три слоя блоков вокруг клетки, буквами.
use world::*;
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let num = |i: usize| a[i].parse::<i32>().expect("нужно число");
    let c = citygen::City::new(num(0) as u64);
    if a.len() < 4 {
        for p in &c.places {
            if a.get(1).is_none_or(|w| p.name.contains(w.as_str())) {
                println!("{} {} {} {} {}", p.r.x0, p.r.z0, p.r.x1, p.r.z1, p.name);
            }
        }
        return;
    }
    let (x, y, z) = (num(1), num(2), num(3));
    let n = if a.len() > 4 { num(4) } else { 6 };
    println!("{:?}", c.place_at([x, y, z]).map(|i| (&c.places[i].name, c.places[i].r)));
    for h in [y - 1, y, y + 1] {
        println!("y={h}");
        for k in z - n..=z + n {
            let row: String = (x - n..=x + n)
                .map(|i| match c.w.get([i, h, k]) {
                    B::Air => " .  ".into(),
                    b => format!("{:<4.3}", format!("{b:?}")),
                })
                .collect();
            println!("{row}");
        }
    }
}
