//! Сводка по городам: плотность, необычные дома, новые здания, а с третьим аргументом и проверка проходимости.
//! scan <с какого сида> <по какой> [check | нет] [размер 0..2]
use citygen::*;
use world::Nav;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let n = |i: usize, d: u64| a.get(i).and_then(|s| s.parse().ok()).unwrap_or(d);
    let (from, to, full) = (n(1, 1), n(2, 20), a.get(3).is_some_and(|s| s == "check"));
    let size = SIZES[n(4, 1) as usize];
    std::thread::scope(|s| {
        for k in 0..3 {
            s.spawn(move || {
                for seed in (from + k..=to).step_by(3) {
                    let c = City::sized(seed, size);
                    let count = |names: &[&str]| names.iter().filter(|w| c.places.iter().any(|p| p.name.starts_with(**w))).count();
                    let forms = count(&["дом-колодец", "крестовая башня", "галерейный дом", "таунхаус"]);
                    let parks = count(&["сквер", "парк с прудом", "роща", "мемориал", "парк со сценой"]);
                    let new: Vec<String> = c.places.iter().filter(|p| Civic::ALL.iter().any(|k| k.kind() == p.kind)).map(|p| format!("{:?} {}", p.kind, c.district((p.r.x0 + p.r.x1) / 2, (p.r.z0 + p.r.z1) / 2))).collect();
                    let mut line = format!("сид {seed}: зданий {}, квартир {}, ящиков {}, форм {forms}, парков {parks}; {}", c.places.len(), c.flats.len(), c.boxes.len(), new.join(", "));
                    if full {
                        let r = check(&c, &Nav::new(&c.w));
                        if !r.ok() {
                            line += &format!("\n{r}");
                        }
                    }
                    println!("{line}");
                }
            });
        }
    });
}
