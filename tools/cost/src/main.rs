#[path = "../../../src/cars.rs"]
#[allow(dead_code)]
mod cars;
#[path = "../../../src/blocks.rs"]
#[allow(dead_code)]
mod blocks;
#[path = "../../../src/decor.rs"]
#[allow(dead_code)]
mod decor;
#[path = "../../../src/home.rs"]
#[allow(dead_code)]
mod home;
#[path = "../../../src/kit.rs"]
#[allow(dead_code)]
mod kit;
#[path = "../../../src/mesher.rs"]
#[allow(dead_code)]
mod mesher;
#[path = "../../../src/relief.rs"]
#[allow(dead_code)]
mod relief;
#[path = "../../../src/shore.rs"]
#[allow(dead_code)]
mod shore;
#[path = "../../../src/trim.rs"]
#[allow(dead_code)]
mod trim;
#[path = "../../searched.rs"]
mod searched;
use mesher::*;
use decor::Trim;
/// Сколько граней строит простой набор вокруг игрока: `cost дальность подробно_d² мебель_м отделка_м`, по умолчанию как в игре.
/// Правила те же, что в `src/chunks.rs`; трава и мелкая отделка у простого набора выключены.
fn main() {
    let a: Vec<f32> = std::env::args().skip(1).map(|v| v.parse().unwrap()).collect();
    let arg = |k: usize, d: f32| a.get(k).copied().unwrap_or(d);
    let (reach, fine, rooms, trims) = (arg(0, 4.0) as i32, arg(1, 2.0) as i32, arg(2, 12.0), arg(3, 12.0));
    let city = citygen::City::shared(3, citygen::Size::default());
    let w = &city.w;
    let marks = searched::marks(&city, 3);
    println!("место | столбов | граней всего | вблизи | вдали | сплошных | дырявых | прозрачных | травы | воды | мс/столб | МБ");
    for (name, x, z) in [("центр", 648, 498), ("жилой", 398, 734), ("окраина", 226, 600)] {
        let me = (x / S, z / S);
        let (mut n, mut near, mut far, mut kinds) = (0, 0, 0, [0usize; 5]);
        let t = std::time::Instant::now();
        for dx in -reach..=reach { for dz in -reach..=reach {
            let d = dx * dx + dz * dz;
            if d > reach * reach { continue; }
            n += 1;
            let (kx, kz) = (me.0 + dx, me.1 + dz);
            let r = Region::cut(w, kx * S, kz * S).graded(&city).with(&city.cars).marked(&marks);
            let gap = { let s = |v: f32, k: i32| ((k * S) as f32 - v).max(v - ((k + 1) * S) as f32).max(0.0); s(x as f32, kx).hypot(s(z as f32, kz)) };
            let detail = if d > fine.max(4) { Detail::Far } else if d > fine { Detail::Trees } else if gap < rooms { Detail::Fine } else { Detail::Mid };
            let trim = if gap < trims { Trim::Big } else { Trim::None };
            let mut sum = 0;
            for m in build(&r, detail, trim, false) {
                let q = [m.solid.quads(), m.cut.quads(), m.clear.quads(), m.grass.quads(), m.water.quads()];
                (0..5).for_each(|i| kinds[i] += q[i]);
                sum += q.iter().sum::<usize>();
            }
            if d > fine { far += sum } else { near += sum }
        } }
        let ms = t.elapsed().as_secs_f32() * 1000.0 / n as f32;
        // 4 вершины по 36 байт и 6 номеров по 4.
        println!("{name} | {n} | {} | {near} | {far} | {} | {} | {} | {} | {} | {ms:.1} | {:.0}", near + far, kinds[0], kinds[1], kinds[2], kinds[3], kinds[4], (near + far) as f32 * 168.0 / 1e6);
    }
}
