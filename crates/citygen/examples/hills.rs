//! Рельеф: перепад высот по сидам, длина стен и лестниц, есть ли овраг; карта высот в PPM.
//! hills <с какого сида> <по какой> [папка для карт | нет] [размер 0..2] [check]
use citygen::*;
use world::*;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let n = |i: usize, d: u64| a.get(i).and_then(|s| s.parse().ok()).unwrap_or(d);
    let (from, to, size) = (n(1, 1), n(2, 20), SIZES[n(4, 1) as usize]);
    let dir = a.get(3).filter(|s| *s != "нет");
    let full = a.get(5).is_some();
    std::thread::scope(|s| {
        for k in 0..3 {
            s.spawn(move || {
                for seed in (from + k..=to).step_by(3) {
                    let t = std::time::Instant::now();
                    let c = City::sized(seed, size);
                    let secs = t.elapsed().as_secs_f32();
                    let r = relief(&c);
                    let mut line = format!("сид {seed}: {r}; {secs:.1} с");
                    if full {
                        let r = check(&c, &Nav::new(&c.w));
                        line += if r.ok() { "; цел" } else { "; ОШИБКИ" };
                        if !r.ok() {
                            line += &format!("\n{r}");
                        }
                    }
                    println!("{line}");
                    if let Some(d) = dir {
                        let mut out = format!("P6 {} {} 255\n", size.side(), size.side()).into_bytes();
                        for z in size.lo()..size.hi() {
                            for x in size.lo()..size.hi() {
                                let l = c.w.level(x, z);
                                let col = c.w.column(x, z);
                                let y = (0..NY - 1).rev().find(|&y| col[y as usize] != B::Air).unwrap_or(0);
                                let v = 40 + (l - G) * 18;
                                let p = match col[l as usize] {
                                    _ if y > l + 3 && !matches!(col[y as usize], B::Leaves | B::Pine | B::Lamp | B::Post) => [v + 20, v / 2, v / 3],
                                    B::Stair => [255, 255, 0],
                                    B::Water | B::Sand => [30, 60, 160],
                                    _ if col[l as usize + 1] == B::Fence && col[l as usize] == B::Concrete => [255, 60, 255],
                                    B::Asphalt | B::Mark | B::Walk | B::Paver | B::Gravel => [v, v, v + 20],
                                    _ => [v / 2, v, v / 2],
                                };
                                out.extend(p.map(|v| v.clamp(0, 255) as u8));
                            }
                        }
                        std::fs::write(format!("{d}/hills{seed}.ppm"), out).unwrap();
                    }
                }
            });
        }
    });
}
