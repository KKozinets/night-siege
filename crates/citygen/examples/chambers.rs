//! Не тесно ли в домах: площади комнат, самые маленькие, сколько квартир и многоэтажек.
//! chambers <с какого сида> <по какой> [слово из названия: показать самые тесные комнаты таких зданий]
use citygen::*;
use std::collections::BTreeMap;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (from, to): (u64, u64) = (a[1].parse().unwrap(), a[2].parse().unwrap());
    let all: Vec<(u64, City)> = std::thread::scope(|s| (from..=to).map(|n| s.spawn(move || (n, City::new(n)))).collect::<Vec<_>>().into_iter().map(|t| t.join().unwrap()).collect());
    let n = all.len() as f32;
    // Название без адреса: комнат, меньше 7, меньше 12, сумма площадей; зданий.
    let mut by: BTreeMap<String, [usize; 5]> = BTreeMap::new();
    let mut bars = [0usize; 8];
    // Доля свободного пола: до 40%, до 50%, до 60%, до 70%, больше.
    let mut loose = [0usize; 5];
    let (mut flats, mut boxes, mut blocks, mut homes, mut spare, mut cells) = (0, 0, 0, 0, 0.0, 0.0);
    for (seed, c) in &all {
        flats += c.flats.len();
        boxes += c.boxes.len();
        blocks += c.places.iter().filter(|p| p.kind == Kind::Flat).count();
        homes += c.places.iter().filter(|p| p.kind == Kind::Village).count();
        let name = |i: usize| c.places[i].name.split(',').next().unwrap().to_string();
        for (i, _) in c.places.iter().enumerate() {
            by.entry(name(i)).or_default()[4] += 1;
        }
        for q in chambers(c).iter().filter(|q| !q.stairs) {
            let p = &c.places[q.place];
            let e = by.entry(name(q.place)).or_default();
            e[0] += 1;
            e[1] += usize::from(q.area < 7);
            e[2] += usize::from(q.area < ROOMY);
            e[3] += q.area as usize;
            if matches!(p.kind, Kind::Flat | Kind::Village) {
                bars[[5, 7, 9, 12, 16, 24, 40].iter().position(|k| q.area < *k).unwrap_or(7)] += 1;
                loose[[40, 50, 60, 70].iter().position(|k| q.free * 100 < k * q.area).unwrap_or(4)] += 1;
                spare += q.free as f32;
                cells += q.area as f32;
            }
            if q.area < ROOMY && a.get(3).is_some_and(|w| p.name.starts_with(w.as_str())) {
                println!("сид {seed}: {} клеток, {}×{}, {:?}, {}", q.area, q.long, q.short, q.at, p.name);
            }
        }
    }
    let rooms: usize = bars.iter().sum();
    println!("на город: квартир и домов {:.0}, многоэтажек {:.0}, частных домов {:.0}, ящиков {:.0}, комнат в жилье {:.0}, свободно пола {:.0}%", flats as f32 / n, blocks as f32 / n, homes as f32 / n, boxes as f32 / n, rooms as f32 / n, spare * 100.0 / cells);
    println!("комнаты жилья по площади: {}", ["до 4", "5–6", "7–8", "9–11", "12–15", "16–23", "24–39", "40 и больше"].iter().zip(bars).map(|(k, v)| format!("{k}: {:.1}%", v as f32 * 100.0 / rooms as f32)).collect::<Vec<_>>().join(", "));
    println!("комнаты жилья по свободному полу: {}", ["до 40%", "до 50%", "до 60%", "до 70%", "больше"].iter().zip(loose).map(|(k, v)| format!("{k}: {:.1}%", v as f32 * 100.0 / rooms as f32)).collect::<Vec<_>>().join(", "));
    println!("{:>28} {:>7} {:>7} {:>6} {:>6} {:>8}", "здание", "штук", "комнат", "<7", "<12", "средняя");
    for (k, v) in by.iter().filter(|(_, v)| v[0] > 0) {
        println!("{k:>28} {:>7.1} {:>7.1} {:>6.1} {:>6.1} {:>8.1}", v[4] as f32 / n, v[0] as f32 / n, v[1] as f32 / n, v[2] as f32 / n, v[3] as f32 / v[0] as f32);
    }
}
