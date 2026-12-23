// Снимок без видеокарты: eye сид папка вид:достаток:номер... вид = центр|старый|панель|частный — квартал, усадьба — один частный дом с участком; или @x,y,z,поворот,наклон
// Только картинка: в партию отсюда ничего не попадает, системная тригонометрия годится.
#![allow(clippy::disallowed_methods, clippy::manual_range_contains)]
use citygen::*;
use std::io::Write;
use world::*;
const W: usize = 640; const H: usize = 400;
fn col(b: B) -> [f32; 3] {
    let h = (b as u32).wrapping_mul(2654435761);
    let c: [i32; 3] = match b {
        B::Grass => [96,140,70], B::Moss => [84,128,74], B::Water => [60,110,180], B::Asphalt => [70,70,75], B::Mark | B::Chalk => [220,220,220], B::Walk => [160,160,160], B::Gravel => [140,128,112], B::Sand => [205,190,140], B::Dirt => [120,85,50],
        B::Leaves => [50,110,45], B::Pine => [30,84,58], B::Crop => [170,170,70], B::Door | B::DoorOpen => [120,70,40], B::Locked => [90,60,50], B::Boards | B::Planks => [140,100,60], B::Glass => [70,95,120], B::Stair => [150,150,150], B::Ladder => [90,90,90],
        B::Floor => [200,170,120], B::Tile => [210,220,220], B::Fence => [120,125,120], B::Roof => [92,96,104], B::RoofR => [158,74,58], B::Panel => [186,186,180], B::PanelB => [150,170,190], B::Brick => [160,84,66], B::BrickY => [206,178,110],
        B::Stucco => [226,208,170], B::StuccoG => [150,184,156], B::BrickW => [214,210,198], B::StuccoR => [190,118,94], B::StuccoB => [142,172,192], B::PanelT => [160,178,168], B::Carpet => [150,50,46], B::Parquet => [186,140,90], B::Lino => [168,156,128],
        B::StuccoY => [214,170,90], B::Clinker => [96,66,58], B::Siding => [176,184,158], B::Paver => [150,118,108], B::Granite => [120,112,110], B::Hedge => [46,92,42], B::Bed => [90,110,160], B::Sofa => [120,70,60], B::Concrete => [138,138,134], B::Metal => [116,128,138],
        B::Wood => [170,125,80], B::WoodD => [112,78,48], B::Log => [120,88,56], B::Wallpaper => [190,175,160], B::Cloth => [120,130,80], B::Bench | B::Table | B::Chair => [140,96,60], B::Post => [60,64,66], B::Bath | B::Toilet | B::Sink | B::Stove | B::Fridge => [225,225,220], B::Crate => [170,130,80], B::CarBody | B::Trunk => [140,50,45], B::CarGlass => [50,60,70],
        b => { let n = format!("{b:?}"); match n.as_str() { "Iron" => [35,36,40], "Picket" => [196,190,170], "Profile" => [96,60,52], "Flowers" => [210,90,120], _ => [(h>>8) as i32 % 128+60,(h>>16) as i32 % 128+60,(h>>24) as i32 % 128+60] } }
    };
    c.map(|v| v as f32 / 255.0)
}
fn hit(b: B, u: f32, v: f32, side: bool) -> bool {
    let n = format!("{b:?}");
    match b {
        B::Air => false,
        B::Fence => side && ((u + v) * 5.0).fract() < 0.22 || side && ((u - v + 4.0) * 5.0).fract() < 0.22 || side && v > 0.94,
        B::Crop => side && v < 0.8 && (u * 7.0).fract() < 0.6,
        B::Post | B::Lamp => (0.35..0.65).contains(&u),
        B::Ladder => side && ((v * 4.0).fract() < 0.25 || u < 0.12 || u > 0.88),
        B::Candle => false,
        B::Bench | B::Chair | B::Table => !side || v < 0.8 && (v > 0.35 || u < 0.15 || u > 0.85),
        _ => match n.as_str() {
            "Iron" => side && ((u * 6.0).fract() < 0.24 || (0.1..0.17).contains(&v) || (0.8..0.87).contains(&v)),
            "Picket" => side && ((u * 5.0).fract() < 0.7 && v < 0.88 || (0.2..0.3).contains(&v) || (0.6..0.7).contains(&v)),
            "Flowers" => side && v < 0.55 && ((u * 5.0) as i32 + (v * 6.0) as i32) % 3 != 0,
            _ => true,
        },
    }
}
fn trace(w: &World, o: V3, d: V3, max: f32) -> Option<(Cell, B, usize, f32, f32, f32)> {
    let mut c = cell(o);
    let step = d.map(|v| if v > 0.0 { 1 } else { -1 });
    let inv = d.map(|v| if v.abs() < 1e-6 { 1e9 } else { 1.0 / v.abs() });
    let mut t: V3 = std::array::from_fn(|i| if step[i] > 0 { (c[i] as f32 + 1.0 - o[i]) * inv[i] } else { (o[i] - c[i] as f32) * inv[i] });
    let (mut dist, mut ax) = (0.0, 1);
    while dist < max {
        if inside(c) { let b = w.get(c); if b != B::Air {
            let p: V3 = std::array::from_fn(|i| o[i] + d[i] * dist - c[i] as f32);
            let (u, v) = match ax { 0 => (p[2], p[1]), 1 => (p[0], p[2]), _ => (p[0], p[1]) };
            if hit(b, u.clamp(0.0, 0.999), v.clamp(0.0, 0.999), ax != 1) { return Some((c, b, ax, dist, u, v)); }
        } } else if c[1] < 0 { return None }
        let i = if t[0] < t[1] && t[0] < t[2] { 0 } else if t[1] < t[2] { 1 } else { 2 };
        dist = t[i]; c[i] += step[i]; t[i] += inv[i]; ax = i;
    }
    None
}
fn shot(w: &World, path: &str, o: V3, yaw: f32, pitch: f32) {
    // Второй набор чисел — для `tools/view at`: там поворот считают от противоположной стороны.
    println!("  {path} @{x:.1},{y:.1},{z:.1},{yaw:.2},{pitch:.2} view {x:.1},{y:.1},{z:.1},{:.2},{pitch:.2}", yaw + std::f32::consts::PI, x = o[0], y = o[1], z = o[2]);
    let mut buf = format!("P6 {W} {H} 255\n").into_bytes();
    let (sy, cy) = yaw.sin_cos(); let (sp, cp) = pitch.sin_cos();
    let sun = { let s: V3 = [0.45, 0.8, -0.4]; let l = (s[0]*s[0]+s[1]*s[1]+s[2]*s[2]).sqrt(); s.map(|v| v / l) };
    for j in 0..H { for i in 0..W {
        let (x, y) = ((i as f32 + 0.5 - W as f32 / 2.0) / H as f32 * 1.35, -(j as f32 + 0.5 - H as f32 / 2.0) / H as f32 * 1.35);
        let f = [sy * cp - x * 0.0, sp, cy * cp]; let r = [cy, 0.0, -sy]; let u = [-sy * sp, cp, -cy * sp];
        let d: V3 = std::array::from_fn(|k| f[k] + r[k] * x + u[k] * y);
        let l = (d[0]*d[0]+d[1]*d[1]+d[2]*d[2]).sqrt(); let d = d.map(|v| v / l);
        let sky = [0.62, 0.72, 0.82];
        let c = match trace(w, o, d, 220.0) { None => sky, Some((c, b, ax, t, u, v)) => {
            let mut k = col(b);
            let n = ((c[0].wrapping_mul(73856093) ^ c[1].wrapping_mul(19349663) ^ c[2].wrapping_mul(83492791)) & 15) as f32 / 15.0;
            let mut m = 0.95 + 0.08 * n;
            if matches!(b, B::Brick | B::BrickY | B::BrickW | B::Clinker) && ((v * 4.0).fract() < 0.12) { m *= 0.88 }
            if matches!(b, B::Siding | B::Wood | B::WoodD) && ax != 1 && ((v * 4.0).fract() < 0.12) { m *= 0.82 }
            if format!("{b:?}") == "Profile" && (u * 5.0).fract() < 0.35 { m *= 0.75 }
            if b == B::Glass && (u < 0.06 || u > 0.94 || v < 0.05 || v > 0.95) { k = [0.85; 3] }
            let nn: f32 = [[-d[0].signum(), 0.0, 0.0], [0.0, -d[1].signum(), 0.0], [0.0, 0.0, -d[2].signum()]][ax].iter().zip(sun).map(|(a, b)| a * b).sum();
            let p: V3 = std::array::from_fn(|i| o[i] + d[i] * (t - 0.02));
            let lit = nn > 0.0 && trace(w, p, sun, 60.0).is_none();
            let s = 0.52 + [0.0, 0.1, 0.04][ax] + if lit { 0.5 * nn } else { 0.0 };
            let fog = (t / 260.0).min(0.6);
            std::array::from_fn(|i| (k[i] * m * s) * (1.0 - fog) + sky[i] * fog)
        } };
        buf.extend(c.map(|v: f32| (v.clamp(0.0, 1.0).powf(0.9) * 255.0) as u8));
    } }
    std::fs::File::create(path).unwrap().write_all(&buf).unwrap();
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let c = City::new(a[1].parse().unwrap());
    for (n, q) in a[3..].iter().enumerate() {
        let name = |s: &str| format!("{}/s{}_{}_{s}.ppm", a[2], a[1], n);
        if let Some(q) = q.strip_prefix('@') {
            let v: Vec<f32> = q.split(',').map(|v| v.parse().unwrap()).collect();
            shot(&c.w, &name("at"), [v[0], v[1], v[2]], v[3], v[4]); continue;
        }
        let q: Vec<&str> = q.split(':').collect();
        let g: u8 = q[1].parse().unwrap(); let k: usize = q[2].parse().unwrap();
        if q[0] == "усадьба" {
            let list: Vec<&Place> = c.places.iter().filter(|p| p.kind == Kind::Village && !p.name.starts_with("таунхаус") && !p.name.starts_with("избушка") && c.wealth((p.r.x0 + p.r.x1) / 2, (p.r.z0 + p.r.z1) / 2) == g).collect();
            let Some(p) = list.get(k) else { println!("{n}: нет такого дома"); continue };
            println!("{n}: {} {:?}", p.name, p.r);
            // Место на высоте забора и крыши сарая, откуда к дому ничего не мешает.
            let m = [(p.r.x0 + p.r.x1) as f32 / 2.0, c.w.level(p.r.x0, p.r.z0) as f32 + 3.0, (p.r.z0 + p.r.z1) as f32 / 2.0];
            let mut best = (f32::MIN, m, 0.0f32);
            for s in 0..48 { let y = s as f32 * std::f32::consts::TAU / 48.0; let o = [m[0] - y.sin() * 25.0, m[1] + 6.0, m[2] - y.cos() * 25.0];
                let sc: f32 = (-5..=5).flat_map(|a| (-3..=0).map(move |b| (a, b))).map(|(a, b)| { let (h, v) = (y + a as f32 * 0.1, b as f32 * 0.14 - 0.08); trace(&c.w, o, [h.sin() * v.cos(), v.sin(), h.cos() * v.cos()], 40.0).map_or(40.0, |t| t.3).min(24.0) }).sum();
                if sc > best.0 { best = (sc, o, y); } }
            shot(&c.w, &name("home"), best.1, best.2, -0.26);
            continue;
        }
        let want = |d: District| match q[0] { "центр" => d == District::Center, "старый" => d == District::Old, "панель" => d == District::Panel, "частный" => d == District::Village, _ => false };
        // Самые большие кварталы нужного вида: сколько жилья внутри.
        let homes = |r: Rect| c.places.iter().filter(|p| matches!(p.kind, Kind::Flat | Kind::Village) && p.r.x0 >= r.x0 && p.r.x1 <= r.x1 && p.r.z0 >= r.z0 && p.r.z1 <= r.z1).collect::<Vec<_>>();
        let mut ids: Vec<usize> = (0..c.blocks.len()).filter(|&i| want(c.blocks[i].1) && c.grade[i] == g).collect();
        ids.sort_by_key(|&i| std::cmp::Reverse(homes(c.blocks[i].0).len()));
        let Some(&id) = ids.get(k) else { println!("{n}: нет такого квартала"); continue };
        let r = c.blocks[id].0; let list = homes(r);
        println!("{n}: квартал {id} {r:?} {}", list.iter().map(|p| format!("{} эт{}", p.name, p.floors)).collect::<Vec<_>>().join("; "));
        // Улица: место, откуда дома видны дальше всего и под углом.
        let mut best = (0.0f32, [0.0; 3], 0.0f32);
        for p in &list { let m = [(p.r.x0 + p.r.x1) as f32 / 2.0, (p.r.z0 + p.r.z1) as f32 / 2.0];
            for s in 0..32 { let y = s as f32 * std::f32::consts::TAU / 32.0; let o = [m[0] - y.sin() * 26.0, 0.0, m[1] - y.cos() * 26.0]; let o = [o[0], c.w.level(o[0] as i32, o[2] as i32) as f32 + 2.9, o[2]];
                let g0 = c.w.get([o[0] as i32, c.w.level(o[0] as i32, o[2] as i32), o[2] as i32]);
                if !matches!(g0, B::Asphalt | B::Walk | B::Mark | B::Gravel) { continue }
                let mut sc = 0.0; for k in -6..=6 { let a = y + k as f32 * 0.11; let t = trace(&c.w, o, [a.sin(), 0.0, a.cos()], 60.0).map_or(60.0, |t| t.3); sc += t.min(26.0); if t < 7.0 { sc -= 40.0 } }
                if sc > best.0 { best = (sc, o, y); } } }
        if best.0 > 0.0 { shot(&c.w, &name("street"), best.1, best.2, 0.10); }
        let (mx, mz) = ((r.x0 + r.x1) as f32 / 2.0, (r.z0 + r.z1) as f32 / 2.0);
        let far = (r.w().max(r.d()) as f32 * 0.75).max(34.0);
        shot(&c.w, &name("air"), [mx + far * 0.6, (G as f32 + far * 0.62).min(NY as f32 + 20.0), mz - far * 0.8], (-0.6f32).atan2(0.8), -0.52);
    }
}
