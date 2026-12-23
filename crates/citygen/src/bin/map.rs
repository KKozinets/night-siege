//! Проверка города: время, доступность ящиков и комнат, снимки сверху и по этажам.
//! map <папка для снимков или -> <с какого сида> <по какой>. Без ошибок код возврата 0.
use citygen::*;
use std::io::Write;
use std::time::Instant;
use world::*;

fn color(b: B) -> [u8; 3] {
    let h = (b as u32).wrapping_mul(2654435761);
    match b {
        B::Air => [255, 255, 255],
        B::Grass => [96, 150, 70],
        B::Moss => [84, 128, 74],
        B::Water => [60, 110, 180],
        B::Asphalt => [70, 70, 75],
        B::Mark | B::Chalk => [220, 220, 220],
        B::Walk => [160, 160, 160],
        B::Gravel => [140, 128, 112],
        B::Sand => [215, 200, 140],
        B::Dirt => [120, 85, 50],
        B::Leaves => [40, 100, 40],
        B::Pine => [30, 84, 58],
        B::Crop => [150, 160, 60],
        B::Door | B::DoorOpen => [230, 120, 20],
        B::Locked => [180, 60, 20],
        B::Boards => [110, 60, 20],
        B::Glass | B::Grate => [150, 210, 240],
        B::Stair => [255, 0, 200],
        B::Ladder => [200, 0, 255],
        B::Floor => [230, 215, 190],
        B::Tile => [220, 235, 240],
        B::Fence | B::Picket => [130, 90, 40],
        B::Iron => [40, 42, 48],
        B::Profile => [110, 78, 70],
        B::Flowers => [214, 96, 130],
        B::Roof => [112, 116, 124],
        B::RoofR => [158, 74, 58],
        B::Panel => [186, 186, 180],
        B::PanelB => [150, 170, 190],
        B::Brick => [160, 84, 66],
        B::BrickY => [206, 178, 110],
        B::Stucco => [226, 208, 170],
        B::StuccoG => [150, 184, 156],
        B::BrickW => [214, 210, 198],
        B::StuccoR => [190, 118, 94],
        B::StuccoB => [142, 172, 192],
        B::PanelT => [160, 178, 168],
        B::Carpet => [150, 50, 46],
        B::Parquet => [186, 140, 90],
        B::Lino => [168, 156, 128],
        B::StuccoY => [214, 170, 90],
        B::Clinker => [96, 66, 58],
        B::Siding => [176, 184, 158],
        B::Paver => [150, 118, 108],
        B::Granite => [140, 130, 126],
        B::Hedge => [56, 96, 48],
        B::Bed => [40, 60, 220],
        B::Concrete => [128, 128, 126],
        B::Metal => [96, 112, 128],
        B::Wood | B::WoodD | B::Log => [140, 104, 66],
        B::Wallpaper => [170, 150, 150],
        b if b.loot() => [220, 0, 0],
        _ => [(h >> 8) as u8 / 2 + 40, (h >> 16) as u8 / 2 + 40, (h >> 24) as u8 / 2 + 40],
    }
}

/// Снимок сверху; top — срез: всё, что выше, не видно.
fn shot(c: &City, path: &str, top: Option<i32>) -> std::io::Result<()> {
    let mut buf = format!("P6 {NX} {NZ} 255\n").into_bytes();
    let from = top.unwrap_or(NY - 1);
    for z in 0..NZ {
        for x in 0..NX {
            let y = (0..=from).rev().find(|&y| c.w.get([x, y, z]) != B::Air).unwrap_or(0);
            // Сверху видна высота: чем выше, тем светлее. На срезе темнее то, что ниже среза.
            let m = if top.is_none() { 0.72 + 0.28 * ((y - G) as f32 / 40.0).clamp(0.0, 1.0) } else if y < from { 0.9 } else { 1.0 };
            buf.extend(color(c.w.get([x, y, z])).map(|v| (v as f32 * m) as u8));
        }
    }
    std::fs::File::create(path)?.write_all(&buf)
}

fn main() -> std::io::Result<()> {
    let arg = |i: usize, d: &str| std::env::args().nth(i).unwrap_or(d.into());
    let num = |i: usize, d: &str| arg(i, d).parse::<u64>().unwrap_or_else(|_| panic!("аргумент {i} должен быть числом"));
    let (dir, from, to) = (arg(1, "."), num(2, "1"), num(3, "6"));
    let mut bad = vec![];
    for seed in from..=to {
        let t = Instant::now();
        let c = City::new(seed);
        let t1 = t.elapsed();
        let nav = Nav::new(&c.w);
        let t2 = t.elapsed();
        let report = check(&c, &nav);
        let t3 = t.elapsed();
        let mut kinds = std::collections::BTreeMap::new();
        c.places.iter().for_each(|p| *kinds.entry(format!("{:?}", p.kind)).or_insert(0) += 1);
        let locked = c.flats.keys().filter(|k| c.w.get(**k) == B::Locked).count();
        println!("сид {seed}: город {t1:.0?}, граф {:.0?}, проверка {:.0?}; зданий {}, квартир {} (заперто {locked}), ящиков {}; {kinds:?}", t2 - t1, t3 - t2, c.places.len(), c.flats.len(), c.boxes.len());
        let spans: Vec<&str> = c.spans.iter().map(|s| s.1.name()).collect();
        println!("  мосты: {}; {}", spans.len(), spans.join(", "));
        let events: Vec<String> = c.events.iter().map(|(e, at)| format!("{} {at:?}", e.name())).collect();
        println!("  следы катастрофы: {}; {}", events.len(), events.join(", "));
        println!("  записок: {}, из них {} ведут к месту", c.notes.len(), c.notes.values().filter(|n| n.1.is_some()).count());
        print!("{}{report}", streets(&c));
        if !report.ok() {
            bad.push(seed);
        }
        if dir != "-" {
            for (name, top) in [("top", None), ("f1", Some(G + 1)), ("f2", Some(G + 1 + FLOOR)), ("sub", Some(G - 2))] {
                shot(&c, &format!("{dir}/{name}{seed}.ppm"), top)?;
            }
        }
    }
    println!("сидов {}, с ошибками {}: {bad:?}", to + 1 - from, bad.len());
    std::process::exit(!bad.is_empty() as i32)
}
