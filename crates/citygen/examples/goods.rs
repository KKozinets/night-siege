//! Сколько ящиков каждого вида в зданиях: goods <сид> <сид>. В среднем на город, по названиям мест.
use citygen::*;
use std::collections::BTreeMap;

fn main() {
    let a: Vec<u64> = std::env::args().skip(1).map(|s| s.parse().unwrap()).collect();
    let mut all: BTreeMap<String, (usize, i32, BTreeMap<String, usize>)> = BTreeMap::new();
    for seed in a[0]..=a[1] {
        let c = City::new(seed);
        let name = |i: usize| c.places[i].name.split(',').next().unwrap_or("").split(" 4").next().unwrap_or("").to_string();
        for (i, p) in c.places.iter().enumerate() {
            let e = all.entry(name(i)).or_default();
            e.0 += 1;
            e.1 += p.r.w() * p.r.d() * p.floors;
        }
        for (at, _, _) in &c.boxes {
            if let Some(i) = c.place_at(*at) {
                *all.entry(name(i)).or_default().2.entry(format!("{:?}", c.w.get(*at))).or_insert(0) += 1;
            }
        }
    }
    let n = (a[1] - a[0] + 1) as f32;
    let mut sum = 0.0;
    for (k, (m, area, v)) in all {
        let total: usize = v.values().sum();
        sum += total as f32 / n;
        let list: Vec<String> = v.iter().map(|(b, k)| format!("{b} {:.1}", *k as f32 / m as f32)).collect();
        println!("{k}: мест {:.1}, этажей на площадь {}, ящиков в одном {:.1}: {}", m as f32 / n, area / m as i32, total as f32 / m as f32, list.join(", "));
    }
    println!("ящиков в городе {sum:.0}");
}
