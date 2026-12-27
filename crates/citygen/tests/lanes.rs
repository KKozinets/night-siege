//! G-06: из каждой деревни два пути в город, по шоссе и по своей дороге, на всех размерах города.
use citygen::*;
use world::*;

/// Сиды от и до берутся из LANES=1-60, без неё проверяются первые шесть.
fn seeds() -> (u64, u64) {
    let s = std::env::var("LANES").unwrap_or("1-6".into());
    let (a, b) = s.split_once('-').expect("LANES=1-60");
    (a.parse().expect("число"), b.parse().expect("число"))
}

#[test]
fn every_village_has_two_ways_to_the_city() {
    let (from, to) = seeds();
    let bad: Vec<String> = std::thread::scope(|s| {
        let jobs: Vec<_> = (0..3)
            .map(|k| {
                s.spawn(move || {
                    let mut bad = vec![];
                    for (n, (seed, size)) in (from..=to).flat_map(|seed| SIZES.map(|size| (seed, size))).enumerate() {
                        if n % 3 != k {
                            continue;
                        }
                        let c = City::sized(seed, size);
                        let nav = Nav::new(&c.w);
                        let all = village_exits(&c, &nav);
                        bad.extend(all.iter().filter(|e| !e.highway || !e.lane && !e.apart).map(|e| format!("сид {seed}, {}: {e:?}", size.name())));
                        if all.len() < 4 {
                            bad.push(format!("сид {seed}, {}: деревень {}", size.name(), all.len()));
                        }
                        let r = check(&c, &nav);
                        if !r.ok() {
                            bad.push(format!("сид {seed}, {}:\n{r}", size.name()));
                        }
                    }
                    bad
                })
            })
            .collect();
        jobs.into_iter().flat_map(|j| j.join().expect("поток")).collect()
    });
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
