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
#[path = "../../../src/trim.rs"]
#[allow(dead_code)]
mod trim;
use mesher::*;
use decor::Trim;
fn main() {
    let a: Vec<i32> = std::env::args().skip(1).map(|v| v.parse().unwrap()).collect();
    let (reach, fine) = (a[0], a[1]);
    let w = citygen::City::shared(3).w;
    println!("место | столбов | граней всего | вблизи | вдали | сплошных | дырявых | прозрачных | травы | мс/столб | МБ");
    for (name, x, z) in [("центр", 648, 498), ("жилой", 398, 734), ("окраина", 226, 600)] {
        let me = (x / S, z / S);
        let (mut n, mut near, mut far, mut kinds) = (0, 0, 0, [0usize; 4]);
        let t = std::time::Instant::now();
        for dx in -reach..=reach { for dz in -reach..=reach {
            let d = dx * dx + dz * dz;
            if d > reach * reach { continue; }
            n += 1;
            let (kx, kz) = (me.0 + dx, me.1 + dz);
            let r = Region::cut(&w, kx * S, kz * S);
            let detail = if d <= fine * fine { Detail::Fine } else { Detail::Far };
            let gap = { let s = |v: f32, k: i32| ((k * S) as f32 - v).max(v - ((k + 1) * S) as f32).max(0.0); s(x as f32, kx).hypot(s(z as f32, kz)) };
            let trim = if gap < 12.0 { Trim::Big } else { Trim::None };
            let mut sum = 0;
            for m in build(&r, detail, trim, false) {
                let q = [m.solid.quads(), m.cut.quads(), m.clear.quads(), m.grass.quads()];
                (0..4).for_each(|i| kinds[i] += q[i]);
                sum += q.iter().sum::<usize>();
            }
            if detail == Detail::Far { far += sum } else { near += sum }
        } }
        let ms = t.elapsed().as_secs_f32() * 1000.0 / n as f32;
        // 4 вершины по 36 байт и 6 номеров по 4.
        println!("{name} | {n} | {} | {near} | {far} | {} | {} | {} | {} | {ms:.1} | {:.0}", near + far, kinds[0], kinds[1], kinds[2], kinds[3], (near + far) as f32 * 168.0 / 1e6);
    }
}
