#[path = "../../../../src/cars.rs"]
#[allow(dead_code)]
mod cars;
#[path = "../../../../src/blocks.rs"]
#[allow(dead_code)]
mod blocks;
#[path = "../../../../src/decor.rs"]
#[allow(dead_code)]
mod decor;
#[path = "../../../../src/home.rs"]
#[allow(dead_code)]
mod home;
#[path = "../../../../src/kit.rs"]
#[allow(dead_code)]
mod kit;
#[path = "../../../../src/mesher.rs"]
#[allow(dead_code)]
mod mesher;
#[path = "../../../../src/relief.rs"]
#[allow(dead_code)]
mod relief;
#[path = "../../../../src/shore.rs"]
#[allow(dead_code)]
mod shore;
#[path = "../../../../src/trim.rs"]
#[allow(dead_code)]
mod trim;
use mesher::*;
use decor::Trim;
fn main() {
    let w = citygen::City::shared(3, citygen::Size::default()).w;
    for (name, x, z) in [("центр", 648, 498), ("жилой", 398, 734), ("окраина", 226, 600)] {
        for detail in [Detail::Far, Detail::Trees, Detail::Mid, Detail::Fine] {
            let mut by: std::collections::BTreeMap<(usize, String), (usize, usize, usize)> = Default::default();
            let mut all = 0;
            for dx in -3..=3 { for dz in -3..=3 {
                let r = Region::cut(&w, (x / S + dx) * S, (z / S + dz) * S);
                for m in build(&r, detail, Trim::None, false) {
                    for (kind, b) in [&m.solid, &m.cut, &m.clear, &m.grass].into_iter().enumerate() {
                        for q in 0..b.quads() {
                            let i = b.index[q * 6] as usize;
                            let t = b.tint[i];
                            let e = by.entry((kind, format!("{:?}", blocks::ALL[t[3] as usize]))).or_default();
                            e.0 += 1;
                            all += 1;
                            if t[0] < 240 { e.1 += 1 }
                            // Площадь
                            let p: Vec<_> = (0..6).map(|k| b.pos[b.index[q * 6 + k] as usize]).collect();
                            let lo: Vec<f32> = (0..3).map(|a| p.iter().map(|p| p[a]).fold(f32::MAX, f32::min)).collect();
                            let hi: Vec<f32> = (0..3).map(|a| p.iter().map(|p| p[a]).fold(f32::MIN, f32::max)).collect();
                            let mut d: Vec<f32> = (0..3).map(|a| hi[a] - lo[a]).collect();
                            d.sort_by(f32::total_cmp);
                            if d[1] < 0.3 { e.2 += 1 }
                        }
                    }
                }
            } }
            let mut v: Vec<_> = by.into_iter().collect();
            v.sort_by_key(|v| std::cmp::Reverse(v.1.0));
            println!("== {name} {detail:?}: {all}");
            for ((k, l), (n, dark, thin)) in v.into_iter().take(22) { println!("  {k} {l}: {n}, в тени {dark}, тонких {thin}"); }
        }
    }
}
