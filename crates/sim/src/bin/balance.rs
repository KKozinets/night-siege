//! Баланс без графики. `balance loot <сидов>` — что лежит в городе и как редко.
use citygen::Kind;
use sim::*;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let num = |i: usize, d: u64| a.get(i).map_or(d, |s| s.parse().unwrap_or_else(|_| panic!("аргумент {i} должен быть числом")));
    match a.get(1).map(String::as_str) {
        Some("loot") => loot(num(2, 4)),
        _ => println!("balance loot <сидов>"),
    }
}

/// Считает на каждом сиде в своём потоке, не больше четырёх сразу.
fn each<T: Send>(seeds: u64, f: impl Fn(u64) -> T + Sync) -> Vec<T> {
    let next = std::sync::atomic::AtomicU64::new(1);
    let out = std::sync::Mutex::new(vec![]);
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                loop {
                    let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if k > seeds {
                        return;
                    }
                    let r = f(k);
                    out.lock().expect("список итогов").push((k, r));
                }
            });
        }
    });
    let mut v = out.into_inner().expect("список итогов");
    v.sort_by_key(|x| x.0);
    v.into_iter().map(|x| x.1).collect()
}

/// Места, где оружию положено лежать.
fn armed(k: Kind, t: citygen::Theme) -> bool {
    matches!(k, Kind::Police) || matches!(t, citygen::Theme::Stash | citygen::Theme::Hunter)
}

fn loot(seeds: u64) {
    // Всего ящиков, ящиков вне оружейных мест, штук каждой вещи всего и вне этих мест, пустых.
    let rows = each(seeds, |seed| {
        let g = Game::new(seed);
        let (mut all, mut out) = ([0u32; ITEMS], [0u32; ITEMS]);
        let (mut boxes, mut empty) = (0, 0);
        let mut kinds: Vec<(String, u32)> = vec![];
        for (c, k, t) in &g.c.boxes {
            let v = &g.loot[c];
            empty += u32::from(v.is_empty());
            let name = format!("{k:?}/{:?}", g.c.w.get(*c));
            match kinds.iter_mut().find(|x| x.0 == name) {
                Some(x) => x.1 += 1,
                None => kinds.push((name, 1)),
            }
            for i in v {
                all[*i as usize] += g.rules.item(*i).pack;
                if !armed(*k, *t) {
                    out[*i as usize] += g.rules.item(*i).pack;
                }
            }
            boxes += u32::from(!armed(*k, *t));
        }
        (g.c.boxes.len() as u32, boxes, empty, all, out, kinds)
    });
    let n = rows.len() as f32;
    let avg = |f: &dyn Fn(usize) -> f32| (0..rows.len()).map(f).sum::<f32>() / n;
    let total = avg(&|r| rows[r].0 as f32);
    let plain = avg(&|r| rows[r].1 as f32);
    println!("ящиков {total:.0}, вне полиции, тайников и охотников {plain:.0}, пустых {:.0}%", avg(&|r| rows[r].2 as f32) / total * 100.0);
    println!("{:<24} {:>8} {:>12} {:>14}", "вещь", "в городе", "вне оружейных", "ящиков на штуку");
    let r = Rules::standard();
    for i in ALL_ITEMS {
        let all = avg(&|k| rows[k].3[i as usize] as f32);
        let out = avg(&|k| rows[k].4[i as usize] as f32);
        println!("{:<24} {all:>8.1} {out:>12.1} {:>14.0}", r.item(i).name, plain / out.max(0.01));
    }
    let mut kinds: Vec<(String, u32)> = rows[0].5.clone();
    kinds.sort_by_key(|k| std::cmp::Reverse(k.1));
    println!("ящики на сиде 1: {}", kinds.iter().map(|k| format!("{} {}", k.0, k.1)).collect::<Vec<_>>().join(", "));
}
