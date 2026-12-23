//! Сетка воды. Поверхность нарезана по клеткам: в углах лежат глубина, расстояние до берега и свет, по ним шейдер
//! (`shaders/water.wesl`) красит воду, гонит волны и пену. На ход партии сетка не влияет: уровень воды решают блоки.
use crate::{
    blocks::*,
    mesher::{Buf, ChunkMesh, Detail, Light, Region, S, SKY},
};
use world::*;

/// Поверхность ниже верха клетки: берег выше воды. То же число в `water.wesl` и `water.rs`.
pub const SUNK: f32 = 0.12;
/// По стольку клеток в каждую сторону от угла смотрим, где берег: из ступенек блоков выходит плавная линия.
const REACH: i32 = 3;
/// Дальше этой глубины дна не видно.
const DEEPEST: i32 = 8;
/// Сторона большой плитки вдали от берега, клеток.
const TILE: i32 = 4;
/// Меньше стольких клеток воды вокруг — лужа или чаша фонтана: ни волн, ни прибоя. Больше второго числа — река или озеро.
const OPEN: [f32; 2] = [45.0, 110.0];

/// Вода, над которой нет воды.
fn top(r: &Region, c: Cell) -> bool {
    r.get(c) == B::Water && r.get([c[0], c[1] + 1, c[2]]) != B::Water
}
/// Заходит ли поверхность в клетку. Сваю и перила вода обтекает, а под целый блок берега идёт на одну клетку:
/// там её не видно, зато при срезанном береге нет щели.
fn covers(r: &Region, c: Cell) -> bool {
    top(r, c) || !matches!(r.get(c), B::Air | B::Water) && (-1..=1).any(|a| (-1..=1).any(|b| top(r, [c[0] + a, c[1], c[2] + b])))
}
/// Сделано людьми: у такой стенки глубоко сразу и песка нет.
fn built(b: B) -> bool {
    full(b) && !matches!(b, B::Sand | B::Dirt | B::Grass | B::Moss | B::Snow | B::Gravel | B::Burnt)
}
/// Мокрая клетка: сама вода или то, что стоит в ней и не закрывает её целиком.
fn wet(r: &Region, c: Cell) -> bool {
    let b = r.get(c);
    b == B::Water || b != B::Air && !full(b) && covers(r, c)
}
/// Сколько воды под поверхностью в клетке.
fn depth(r: &Region, c: Cell) -> f32 {
    (0..DEEPEST).take_while(|d| c[1] >= *d && !full(r.get([c[0], c[1] - d, c[2]]))).count() as f32
}

/// Угол поверхности: глубина, расстояние до берега (в воде больше нуля), свет неба и ламп, простор, доля живого берега.
struct Knot {
    uv: [f32; 2],
    tint: [u8; 4],
}

/// Суммы по прямоугольникам: сколько клеток воды на слое y вокруг чанка.
struct Spread {
    sum: Vec<i32>,
    x: i32,
    z: i32,
    n: i32,
}
/// Запас вокруг чанка, чтобы соседние чанки насчитали в общем углу одно и то же.
const EDGE: i32 = 9;
impl Spread {
    fn new(r: &Region, y: i32) -> Self {
        let n = S + EDGE * 2;
        let (x, z) = (r.x - EDGE, r.z - EDGE);
        let mut sum = vec![0; ((n + 1) * (n + 1)) as usize];
        let at = |a: i32, b: i32| (b * (n + 1) + a) as usize;
        for b in 0..n {
            for a in 0..n {
                sum[at(a + 1, b + 1)] = i32::from(wet(r, [x + a, y, z + b])) + sum[at(a, b + 1)] + sum[at(a + 1, b)] - sum[at(a, b)];
            }
        }
        Spread { sum, x, z, n }
    }
    /// Клеток воды в квадрате со стороной 2k вокруг угла клеток.
    fn around(&self, x: i32, z: i32, k: i32) -> i32 {
        let (a, b) = (x - self.x, z - self.z);
        let at = |a: i32, b: i32| self.sum[(b.clamp(0, self.n) * (self.n + 1) + a.clamp(0, self.n)) as usize];
        at(a + k, b + k) - at(a - k, b + k) - at(a + k, b - k) + at(a - k, b - k)
    }
}

fn knot(r: &Region, l: &Light, s: &Spread, y: i32, x: i32, z: i32) -> Knot {
    let near = [[-1, -1], [0, -1], [-1, 0], [0, 0]].map(|d| [x + d[0], y, z + d[1]]);
    let (mut deep, mut n, mut soft, mut hard) = (0.0, 0.0f32, 0.0f32, 0.0f32);
    let (mut sky, mut lamp, mut lit) = (0, 0, 0);
    for c in near {
        if wet(r, c) {
            deep += depth(r, c);
            n += 1.0;
        } else if built(r.get(c)) {
            // У набережной вода глубокая до самой стенки.
            hard += 1.0;
        } else {
            soft += 1.0;
            n += 1.0;
        }
        let up = [c[0], y + 1, c[2]];
        if !full(r.get(up)) {
            let v = l.of(r, up);
            sky += v.0 as u32;
            lamp += v.1 as u32;
            lit += 1;
        }
    }
    let side = (REACH * 2) as f32;
    let shore = (s.around(x, z, REACH) as f32 / (side * side) - 0.5) * side;
    let many = s.around(x, z, 8) as f32;
    let open = ((many - OPEN[0]) / (OPEN[1] - OPEN[0])).clamp(0.0, 1.0);
    let light = |v: u32| if lit == 0 { 0 } else { (v * 20 / lit) as u8 };
    let sky = if lit == 0 { SKY * 20 } else { light(sky) };
    let live = if soft + hard > 0.0 { soft / (soft + hard) } else { 1.0 };
    Knot { uv: [deep / n.max(1.0), shore], tint: [sky, light(lamp), (open * 255.0) as u8, (live * 255.0) as u8] }
}

/// Вода одного чанка. Вблизи по клетке, чтобы гнулась волной, вдали от берега и от глаз плитками по четыре.
/// `lite` — простой набор: волн у него нет, поэтому плитки везде.
pub fn build(r: &Region, l: &Light, level: usize, detail: Detail, lite: bool, m: &mut ChunkMesh) {
    let y0 = level as i32 * S;
    for y in y0..(y0 + S).min(NY) {
        if !(-1..=S).any(|b| (-1..=S).any(|a| r.get([r.x + a, y, r.z + b]) == B::Water)) {
            continue;
        }
        let mut cells = vec![false; (S * S) as usize];
        let at = |a: i32, b: i32| (b * S + a) as usize;
        for b in 0..S {
            for a in 0..S {
                let c = [r.x + a, y, r.z + b];
                cells[at(a, b)] = covers(r, c);
                if r.get(c) == B::Water {
                    walls(r, l, c, y - y0, &mut m.water);
                }
            }
        }
        let s = Spread::new(r, y);
        let coarse = lite || !detail.fine();
        for b in 0..S {
            for a in 0..S {
                if !cells[at(a, b)] {
                    continue;
                }
                // Берег у плитки должен быть дальше, чем достаёт пена.
                let big = coarse && a % TILE == 0 && b % TILE == 0 && s.around(r.x + a + TILE / 2, r.z + b + TILE / 2, TILE / 2 + REACH) == (TILE + REACH * 2).pow(2) && (0..TILE).all(|q| (0..TILE).all(|p| cells[at(a + p, b + q)]));
                let n = if big { TILE } else { 1 };
                for q in 0..n {
                    for p in 0..n {
                        cells[at(a + p, b + q)] = false;
                    }
                }
                let k = [[0, 0], [0, n], [n, n], [n, 0]].map(|d| (d, knot(r, l, &s, y, r.x + a + d[0], r.z + b + d[1])));
                let h = (y - y0 + 1) as f32 - SUNK;
                m.water.quad(k.each_ref().map(|(d, _)| [(a + d[0]) as f32, h, (b + d[1]) as f32]), [0.0, 1.0, 0.0], k.each_ref().map(|k| k.1.uv), k.map(|k| k.1.tint));
            }
        }
    }
}

/// Бока воды, за которыми воздух: струя, край обрыва.
fn walls(r: &Region, l: &Light, c: Cell, y: i32, out: &mut Buf) {
    let high = if top(r, c) { 1.0 - SUNK } else { 1.0 };
    for d in [[1, 0], [-1, 0], [0, 1], [0, -1]] {
        let f = [c[0] + d[0], c[1], c[2] + d[1]];
        if r.get(f) != B::Air {
            continue;
        }
        let (sky, lamp) = l.of(r, f);
        // Правая и левая стороны, если смотреть снаружи.
        let (n, t) = ([d[0] as f32, d[1] as f32], [d[1] as f32, -d[0] as f32]);
        let mid = [(c[0] - r.x) as f32 + 0.5 + n[0] * 0.5, y as f32, (c[2] - r.z) as f32 + 0.5 + n[1] * 0.5];
        let p = [(-0.5, 0.0), (0.5, 0.0), (0.5, high), (-0.5, high)].map(|(s, h)| [mid[0] + t[0] * s, mid[1] + h, mid[2] + t[1] * s]);
        out.quad(p, [n[0], 0.0, n[1]], [[1.0, 1.0]; 4], [[sky * 20, lamp * 20, 0, 0]; 4]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesher::{build as chunk, tests::region};
    use crate::decor::Trim;

    const LAKE: i32 = 8;
    /// Песок до уровня 8, в нём пруд от x = 10 до 40 глубиной три.
    fn pond(c: Cell) -> B {
        match c[1] {
            y if y > LAKE => B::Air,
            y if (10..40).contains(&c[0]) && y > LAKE - 3 => B::Water,
            _ => B::Sand,
        }
    }
    fn water(f: impl Fn(Cell) -> B, detail: Detail, rich: bool) -> Buf {
        chunk(&region(f), detail, Trim::None, rich).into_iter().next().unwrap().water
    }

    /// Поверхность закрывает всю воду и одну клетку под берегом, плоская и ниже берега.
    #[test]
    fn surface_reaches_under_the_bank() {
        for (detail, rich) in [(Detail::Fine, true), (Detail::Far, true), (Detail::Fine, false)] {
            let m = water(pond, detail, rich);
            let area: f32 = m.pos.chunks(4).map(|q| (q[2][0] - q[0][0]) * (q[2][2] - q[0][2])).sum();
            assert_eq!(area, (32.0 - 9.0) * 32.0);
            assert!(m.pos.iter().all(|p| p[1] == LAKE as f32 + 1.0 - SUNK));
            assert!(m.normal.iter().all(|n| *n == [0.0, 1.0, 0.0]));
        }
        assert!(water(pond, Detail::Far, true).quads() * 2 < water(pond, Detail::Fine, true).quads());
    }

    /// Глубина растёт от берега, а расстояние до него меняет знак ровно на границе песка.
    #[test]
    fn knots_know_the_shore() {
        let m = water(pond, Detail::Fine, true);
        let knot = |x: f32| m.pos.iter().zip(&m.uv).find(|(p, _)| p[0] == x && p[2] == 16.0).map(|k| *k.1).unwrap();
        assert_eq!(knot(10.0), [1.5, 0.0]);
        assert!(knot(12.0)[0] == 3.0 && (knot(12.0)[1] - 2.0).abs() < 1e-4);
        assert!(knot(9.0)[1] < 0.0 && knot(9.0)[0] == 0.0 && knot(20.0) == [3.0, 3.0]);
    }

    /// У каменной стенки глубоко сразу, а в чаше фонтана волн нет.
    #[test]
    fn stone_rim_is_deep_and_calm() {
        let m = water(|c| if c[1] == 8 && (4..9).contains(&c[0]) && (4..9).contains(&c[2]) { B::Water } else if c[1] <= 8 { B::Granite } else { B::Air }, Detail::Fine, true);
        assert_eq!(m.quads(), 49);
        assert!(m.tint.iter().all(|t| t[2] == 0));
        assert!(m.pos.iter().zip(&m.uv).any(|(p, uv)| p[0] == 4.0 && p[2] == 6.0 && uv[0] == 1.0));
    }

    /// Свая не оставляет дыры в воде, а над сухой землёй воды нет.
    #[test]
    fn posts_stand_in_water() {
        let m = water(|c| if c == [20, 8, 16] { B::Post } else { pond(c) }, Detail::Fine, true);
        assert!(m.pos.chunks(4).any(|q| q[0][0] == 20.0 && q[0][2] == 16.0));
        assert!(water(|c| if c[1] <= 8 { B::Sand } else { B::Air }, Detail::Fine, true).is_empty());
    }
}
