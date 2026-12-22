//! Проверка города: время, проходимость, снимок сверху и разрез этажа.
use citygen::*;
use world::*;
use std::io::Write;
fn col(b: B) -> [u8; 3] {
    let h = (b as u32).wrapping_mul(2654435761);
    match b {
        B::Air => [255, 255, 255],
        B::Grass => [96, 150, 70], B::Water => [60, 110, 180], B::Asphalt => [70, 70, 75], B::Mark => [220, 220, 220],
        B::Walk => [160, 160, 160], B::Sand => [215, 200, 140], B::Leaves => [40, 100, 40], B::Dirt => [120, 85, 50],
        B::Door | B::DoorOpen => [230, 120, 20], B::Glass => [150, 210, 240], B::Stair => [255, 0, 200], B::Floor => [230, 215, 190], B::Tile => [220, 235, 240],
        B::Fence => [130, 90, 40],
        b if b.loot() => [220, 0, 0],
        _ => [(h >> 8) as u8 / 2 + 40, (h >> 16) as u8 / 2 + 40, (h >> 24) as u8 / 2 + 40],
    }
}
fn main() {
    let dir = std::env::args().nth(1).unwrap_or(".".into());
    for seed in 1..=6u64 {
        let t = std::time::Instant::now();
        let c = City::new(seed);
        let t1 = t.elapsed();
        let n = Nav::new(&c.w);
        let t2 = t.elapsed();
        let s = n.snap(c.start).unwrap();
        let f = n.field(s, FAR - 1);
        let t3 = t.elapsed();
        let inner: Vec<_> = (0..n.cells.len()).filter(|&i| matches!(c.w.get([n.cells[i][0], n.cells[i][1] - 1, n.cells[i][2]]), B::Floor | B::Tile)).collect();
        let lost = inner.iter().filter(|&&i| f[i] == FAR).count();
        let mut why = std::collections::BTreeMap::new();
        for &i in inner.iter().filter(|&&i| f[i] == FAR) { let q = n.cells[i]; let k = c.place_at(q); *why.entry((k, (q[1] - G - 1) / FLOOR)).or_insert((0, q)) = (why.get(&(k, (q[1] - G - 1) / FLOOR)).map_or(0, |x| x.0) + 1, q); }
        for (k, v) in why.iter().take(6) { let p = k.0.map(|k| &c.places[k]); println!("   нет пути: {:?} этаж {} клеток {} пример {:?}", p.map(|p| (&p.name, p.r)), k.1, v.0, v.1); }
        let cellar = (0..n.cells.len()).filter(|&i| n.cells[i][1] < G - 1 && c.w.get([n.cells[i][0], n.cells[i][1] - 1, n.cells[i][2]]) == B::Concrete); let (a, b) = cellar.fold((0, 0), |s, i| (s.0 + 1, s.1 + (f[i] == FAR) as i32)); println!("   подвал: {a} клеток, недоступно {b}");
        let boxes = c.boxes.iter().filter(|(b, ..)| [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(x, z)| (-1..=0).any(|y| n.at([b[0] + x, b[1] + y, b[2] + z]).is_some_and(|i| f[i as usize] != FAR)))).count();
        let mut flats: Vec<usize> = c.places.iter().map(|p| c.flats.keys().filter(|k| p.r.has(k[0], k[2])).count()).collect(); flats.sort(); let locked = c.flats.keys().filter(|k| c.w.get(**k) == B::Locked).count(); println!("  квартир {}, заперто {locked}, в крупнейших домах {:?}", c.flats.len(), &flats[flats.len() - 4..]);
        let car = n.snap(c.car).map_or(FAR, |i| f[i as usize]);
        let mut kinds = std::collections::BTreeMap::new();
        c.places.iter().for_each(|p| *kinds.entry(format!("{:?}", p.kind)).or_insert(0) += 1);
        let stale = c.boxes.iter().filter(|(b, ..)| !c.w.get(*b).loot()).count();
        println!("seed {seed}: город {t1:?}, граф {:?}, поле {:?}; клеток {}, внутри {} недоступно {lost}; ящиков {} доступно {boxes} затёрто {stale}; мостов {}; до машины {car}; {kinds:?}", t2 - t1, t3 - t2, n.cells.len(), inner.len(), c.boxes.len(), c.bridges.len());
        if seed <= 2 {
            for (name, lvl) in [("top", None), ("f1", Some(G + 1)), ("f2", Some(G + 1 + FLOOR)), ("sub", Some(G - 2))] {
                let mut o = std::fs::File::create(format!("{dir}/{name}{seed}.ppm")).unwrap();
                let k = 1;
                writeln!(o, "P6 {} {} 255", NX * k, NZ * k).unwrap();
                let mut buf = vec![];
                for pz in 0..NZ * k {
                    for px in 0..NX * k {
                        let (x, z) = (px / k, pz / k);
                        let top = lvl.unwrap_or(NY - 1);
                        let y = (0..=top).rev().find(|&y| c.w.get([x, y, z]) != B::Air).unwrap_or(0);
                        let q = col(c.w.get([x, y, z]));
                        let m = if lvl.is_none() { 0.75 + 0.25 * ((y - G) as f32 / 36.0).clamp(0.0, 1.0) } else if y < top { 0.9 } else { 1.0 };
                        buf.extend(q.map(|v| (v as f32 * m) as u8));
                    }
                }
                o.write_all(&buf).unwrap();
            }
        }
    }
}
