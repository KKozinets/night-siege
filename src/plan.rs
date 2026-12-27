//! План города для карты: вид сверху, нарисованный с самих блоков мира, и места для названий улиц.
//! Ничего не знает о городе заранее: улицы, вода и дома видны по тому, что стоит в каждом столбце.
use citygen::{City, Way};
use world::{B, G, NX, NY, NZ};

/// Точек картинки на блок.
const FINE: usize = 2;
/// Сторона картинки.
pub const SIDE: usize = NX as usize * FINE;
const _: () = assert!(NX == NZ);
/// Столбцов в мире по одной оси.
const N: usize = NX as usize;
/// Постройка меньше стольких столбцов — столб или фонарь, на плане её нет.
const SPECK: usize = 10;

type Rgb = [f32; 3];
const YARD: Rgb = [201.0, 188.0, 157.0];
const GRASS: Rgb = [178.0, 178.0, 137.0];
const FIELD: Rgb = [203.0, 184.0, 120.0];
const TREE: Rgb = [134.0, 143.0, 101.0];
const WATER: Rgb = [121.0, 146.0, 154.0];
const WALK: Rgb = [214.0, 203.0, 176.0];
const ROAD: Rgb = [235.0, 226.0, 203.0];
const TRACK: Rgb = [226.0, 211.0, 176.0];
const RAIL: Rgb = [92.0, 82.0, 66.0];
const HOUSE: Rgb = [146.0, 121.0, 97.0];
const TOWER: Rgb = [104.0, 80.0, 62.0];
const LINE: Rgb = [58.0, 48.0, 37.0];

/// Что видно на земле.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Ground {
    Yard,
    Grass,
    Field,
    Water,
    Walk,
    Road,
    Rail,
}

/// Блок, из которого сделана земля. Всё остальное на ней стоит.
fn ground(b: B) -> Option<Ground> {
    Some(match b {
        B::Grass | B::Chalk | B::Moss => Ground::Grass,
        B::Dirt | B::Sand | B::Gravel => Ground::Yard,
        B::Water => Ground::Water,
        B::Asphalt | B::Mark => Ground::Road,
        B::Walk => Ground::Walk,
        B::Rail => Ground::Rail,
        _ => return None,
    })
}
/// То, что растёт или висит: домом не считается.
fn light(b: B) -> bool {
    matches!(b, B::Air | B::Leaves | B::Pine | B::Log | B::Fence | B::Iron | B::Picket | B::Profile | B::Flowers | B::Hedge | B::Post | B::Lamp | B::Ladder | B::Rope | B::Candle | B::Crop)
}

/// Столбец мира сверху.
#[derive(Clone, Copy)]
struct Column {
    ground: Ground,
    /// Высота земли и постройки над ней.
    level: u8,
    height: u8,
    tree: bool,
    /// Грунтовая дорога. По блокам её не отличить от голой земли.
    track: bool,
}

fn column(c: &City, x: i32, z: i32) -> Column {
    let (mut tree, mut crop, mut top) = (false, false, None);
    for y in (0..NY).rev() {
        let b = c.w.get([x, y, z]);
        if let Some(mut g) = ground(b) {
            let height = top.map_or(0, |t| t - y);
            // Настил над водой — мост.
            if g == Ground::Water && height > 0 {
                return Column { ground: Ground::Walk, level: G as u8, height: 0, tree, track: false };
            }
            if crop && height == 0 {
                g = Ground::Field;
            }
            return Column { ground: g, level: y as u8, height: height as u8, tree: tree && height == 0, track: false };
        }
        tree |= matches!(b, B::Leaves | B::Pine);
        crop |= b == B::Crop;
        if !light(b) && top.is_none() {
            top = Some(y);
        }
    }
    Column { ground: Ground::Yard, level: G as u8, height: 0, tree, track: false }
}

/// Ниже этого — машина, скамейка, куча: на плане остаётся земля.
const TALL: u8 = 3;

/// Дома по столбцам: высота, 0 — дома нет. Столбы и фонари выброшены.
fn houses(all: &[Column]) -> Vec<u8> {
    let mut h: Vec<u8> = all.iter().map(|c| if c.height >= TALL { c.height } else { 0 }).collect();
    let mut seen = vec![false; h.len()];
    let mut part = vec![];
    for i in 0..h.len() {
        if h[i] == 0 || seen[i] {
            continue;
        }
        part.clear();
        part.push(i);
        seen[i] = true;
        let mut k = 0;
        while let Some(&at) = part.get(k) {
            k += 1;
            let (x, z) = (at % N, at / N);
            for (ok, to) in [(x > 0, at.wrapping_sub(1)), (x + 1 < N, at + 1), (z > 0, at.wrapping_sub(N)), (z + 1 < N, at + N)] {
                if ok && h[to] > 0 && !seen[to] {
                    seen[to] = true;
                    part.push(to);
                }
            }
        }
        if part.len() < SPECK {
            part.iter().for_each(|k| h[*k] = 0);
        }
    }
    h
}

/// Доля соседей, где это есть: край получается плавным, а не по клеткам.
fn soft(all: &[Column], is: impl Fn(&Column) -> bool) -> Vec<f32> {
    let one: Vec<f32> = all.iter().map(|c| f32::from(u8::from(is(c)))).collect();
    let mut out = vec![0.0; one.len()];
    for z in 0..N {
        for x in 0..N {
            let mut sum = 0.0;
            for (dz, kz) in [(0, 1.0), (1, 2.0), (2, 1.0)] {
                for (dx, kx) in [(0, 1.0), (1, 2.0), (2, 1.0)] {
                    let (a, b) = ((x + dx).saturating_sub(1).min(N - 1), (z + dz).saturating_sub(1).min(N - 1));
                    sum += one[b * N + a] * kx * kz;
                }
            }
            out[z * N + x] = sum / 16.0;
        }
    }
    out
}
/// Значение между серединами столбцов.
fn between(v: &[f32], x: f32, z: f32) -> f32 {
    let (x, z) = ((x - 0.5).clamp(0.0, N as f32 - 1.001), (z - 0.5).clamp(0.0, N as f32 - 1.001));
    let (i, j) = (x as usize, z as usize);
    let (a, b) = (x - i as f32, z - j as f32);
    let at = |i: usize, j: usize| v[j * N + i];
    (at(i, j) * (1.0 - a) + at(i + 1, j) * a) * (1.0 - b) + (at(i, j + 1) * (1.0 - a) + at(i + 1, j + 1) * a) * b
}
fn mix(a: Rgb, b: Rgb, k: f32) -> Rgb {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)
}
/// Ноль до a, единица после b.
fn step(a: f32, b: f32, x: f32) -> f32 {
    ((x - a) / (b - a)).clamp(0.0, 1.0)
}

/// План города: RGBA по рядам, `SIDE` на `SIDE` точек. Север сверху, как на компасе партии.
pub fn draw(c: &City) -> Vec<u8> {
    let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
    let mut all = vec![Column { ground: Ground::Yard, level: 0, height: 0, tree: false, track: false }; N * N];
    std::thread::scope(|s| {
        let rows = N.div_ceil(cores);
        for (k, part) in all.chunks_mut(rows * N).enumerate() {
            s.spawn(move || part.iter_mut().enumerate().for_each(|(i, to)| *to = column(c, (i % N) as i32, (k * rows + i / N) as i32)));
        }
    });
    for p in c.roads().iter().filter(|r| r.way == Way::Dirt).flat_map(|r| &r.line) {
        let (x, z) = (p[0] as usize, p[1] as usize);
        for i in (z.max(1) - 1..=z + 1).flat_map(|z| (x.max(1) - 1..=x + 1).map(move |x| z * N + x)) {
            all[i].track = !matches!(all[i].ground, Ground::Road | Ground::Rail);
        }
    }
    let all = &all[..];
    let house = houses(all);
    let is = |g: Ground| move |c: &Column| c.ground == g;
    let (grass, field, tree, water, walk, road, rail, track) = std::thread::scope(|s| {
        let jobs = [
            s.spawn(|| soft(all, is(Ground::Grass))),
            s.spawn(|| soft(all, is(Ground::Field))),
            s.spawn(|| soft(all, |c| c.tree)),
            s.spawn(|| soft(all, is(Ground::Water))),
            s.spawn(|| soft(all, |c| matches!(c.ground, Ground::Walk | Ground::Road))),
            s.spawn(|| soft(all, is(Ground::Road))),
            s.spawn(|| soft(all, is(Ground::Rail))),
            s.spawn(|| soft(all, |c| c.track)),
        ];
        jobs.map(|j| j.join().expect("план города")).into()
    });
    // Высота дома на месте точки; за краем мира пусто.
    let tall = |px: i32, pz: i32| {
        let (x, z) = (px.div_euclid(FINE as i32), pz.div_euclid(FINE as i32));
        if (0..NX).contains(&x) && (0..NZ).contains(&z) { house[(z * NX + x) as usize] } else { 0 }
    };
    let point = |px: usize, pz: usize| -> Rgb {
        let (x, z) = ((px as f32 + 0.5) / FINE as f32, (pz as f32 + 0.5) / FINE as f32);
        let on = |v: &[f32]| step(0.3, 0.7, between(v, x, z));
        let mut k = mix(YARD, GRASS, on(&grass));
        k = mix(k, FIELD, on(&field));
        // Склоны: свет с северо-запада.
        let (i, j) = ((px / FINE).clamp(1, N - 2), (pz / FINE).clamp(1, N - 2));
        let level = |i: usize, j: usize| f32::from(all[j * N + i].level);
        let slope = (level(i + 1, j) - level(i - 1, j)) + (level(i, j + 1) - level(i, j - 1));
        let sun = 1.0 + (slope * 0.03).clamp(-0.09, 0.09);
        k = mix(k, TREE, on(&tree) * 0.85);
        let wet = between(&water, x, z);
        k = mix(k, WATER, step(0.4, 0.6, wet));
        // Берег обведён.
        k = mix(k, LINE, (1.0 - (wet - 0.5).abs() * 5.0).max(0.0) * 0.45);
        k = k.map(|v| v * sun);
        k = mix(k, WALK, on(&walk));
        // Просёлок виден и под деревьями: светлая полоса с тонким краем.
        let dirt = between(&track, x, z);
        k = mix(k, LINE, (1.0 - (dirt - 0.42).abs() * 5.0).max(0.0) * 0.2);
        k = mix(k, TRACK, step(0.4, 0.65, dirt));
        let drive = between(&road, x, z);
        k = mix(k, LINE, (1.0 - (drive - 0.42).abs() * 5.0).max(0.0) * 0.22);
        k = mix(k, ROAD, step(0.4, 0.65, drive));
        // Железная дорога: шпалы поперёк видны как пунктир.
        k = mix(k, RAIL, on(&rail) * if ((px + pz) / 5).is_multiple_of(2) { 0.9 } else { 0.35 });
        let (px, pz) = (px as i32, pz as i32);
        let own = tall(px, pz);
        if own > 0 {
            // Крыша тем темнее, чем выше дом, край обведён; уступ виден по светлой и тёмной стороне.
            let edge = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(a, b)| tall(px + a, pz + b) == 0);
            let roof = mix(HOUSE, TOWER, step(4.0, 38.0, f32::from(own)));
            let up = f32::from(own) - f32::from(tall(px - 1, pz - 1).max(1));
            let down = f32::from(own) - f32::from(tall(px + 1, pz + 1).max(1));
            let roof = roof.map(|v| v * (1.0 + 0.10 * step(0.0, 2.0, up) - 0.12 * step(0.0, 2.0, down)));
            return if edge { mix(roof, LINE, 0.75) } else { roof };
        }
        // Тень дома падает на юго-восток: по ней видна высота, и план похож на макет.
        let dark = (1..=16).any(|d| f32::from(tall(px - d, pz - d)) * 0.42 * FINE as f32 >= d as f32);
        if dark { mix(k, LINE, 0.38) } else { k }
    };
    let mut out = vec![255u8; SIDE * SIDE * 4];
    std::thread::scope(|s| {
        let rows = SIDE.div_ceil(cores);
        let point = &point;
        for (k, part) in out.chunks_mut(rows * SIDE * 4).enumerate() {
            s.spawn(move || {
                for (i, to) in part.chunks_exact_mut(4).enumerate() {
                    let c = point(i % SIDE, k * rows + i / SIDE);
                    (0..3).for_each(|n| to[n] = c[n] as u8);
                }
            });
        }
    });
    out
}

/// Уменьшенные копии подряд, начиная с самой картинки: издали дома и улицы не рябят.
pub fn smaller(mut all: Vec<u8>) -> (Vec<u8>, u32) {
    let (mut from, mut side, mut n) = (0, SIDE, 1);
    while side > SIDE / 8 {
        let half = side / 2;
        for i in 0..half * half {
            let (x, y) = (i % half * 2, i / half * 2);
            for k in 0..4 {
                let at = |dx: usize, dy: usize| u32::from(all[from + ((y + dy) * side + x + dx) * 4 + k]);
                all.push(((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1) + 2) / 4) as u8);
            }
        }
        from += side * side * 4;
        (side, n) = (half, n + 1);
    }
    (all, n)
}

/// Название улицы и её ось.
pub struct Street {
    pub name: String,
    pub main: bool,
    line: Vec<[f32; 2]>,
    /// Путь от начала до каждой точки.
    way: Vec<f32>,
}

/// Надпись на карте: какая улица, середина и поворот по часовой стрелке от востока, чтобы читалось слева направо.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Label {
    pub street: usize,
    pub at: [f32; 2],
    pub turn: f32,
}

/// Улицы, самые важные и длинные первыми.
pub fn streets(c: &City) -> Vec<Street> {
    let mut v: Vec<Street> = c
        .roads()
        .iter()
        .filter(|r| !r.is_empty() && !r.name.is_empty())
        .map(|r| {
            let mut sum = 0.0;
            let way = std::iter::once(0.0).chain(r.line.windows(2).map(|p| {
                sum += (p[1][0] - p[0][0]).hypot(p[1][1] - p[0][1]);
                sum
            }));
            Street { name: r.name.clone(), main: r.main, way: way.collect(), line: r.line.clone() }
        })
        .collect();
    v.sort_by(|a, b| b.main.cmp(&a.main).then(b.long().total_cmp(&a.long())));
    v
}

impl Street {
    /// Длина в блоках.
    pub fn long(&self) -> f32 {
        self.way.last().copied().unwrap_or(0.0)
    }
    /// Расстояние от точки до оси.
    pub fn off(&self, x: f32, z: f32) -> f32 {
        self.line.iter().map(|p| (p[0] - x).hypot(p[1] - z)).fold(f32::MAX, f32::min)
    }
    fn at(&self, d: f32) -> [f32; 2] {
        let k = self.way.partition_point(|w| *w < d).clamp(1, self.way.len() - 1);
        let (a, b) = (self.line[k - 1], self.line[k]);
        let t = ((d - self.way[k - 1]) / (self.way[k] - self.way[k - 1]).max(1e-3)).clamp(0.0, 1.0);
        [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
    }
    /// Надпись длиной `wide` блоков с серединой на пути `mid`. None — улица тут кончается или гнётся, и буквы съедут на дома.
    fn write(&self, mid: f32, wide: f32) -> Option<([f32; 2], f32)> {
        if mid < wide * 0.55 || mid > self.long() - wide * 0.55 {
            return None;
        }
        let (a, m, b) = (self.at(mid - wide / 2.0), self.at(mid), self.at(mid + wide / 2.0));
        let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
        let l = dx.hypot(dz);
        let c = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
        let bend = ((m[0] - c[0]) * dz - (m[1] - c[1]) * dx).abs() / l.max(1e-3);
        if l < wide * 0.95 || bend > 2.0 {
            return None;
        }
        let half = std::f32::consts::FRAC_PI_2;
        let turn = dz.atan2(dx);
        let turn = if turn > half { turn - 2.0 * half } else if turn <= -half { turn + 2.0 * half } else { turn };
        Some(([(c[0] + m[0]) / 2.0, (c[1] + m[1]) / 2.0], turn))
    }
}

/// Надписи для карты, где блок занимает `scale` точек: на длинной улице название повторяется, на короткой, куда оно
/// не влезло, его нет. Надписи не задевают друг друга. `letter` и `tall` — ширина буквы и высота строки в точках.
pub fn labels(streets: &[Street], scale: f32, letter: f32, tall: f32) -> Vec<Label> {
    /// Точек между повторами.
    const EVERY: f32 = 460.0;
    let mut out = vec![];
    // Занятые места: точки вдоль уже поставленных надписей.
    let mut busy: Vec<[f32; 2]> = vec![];
    let gap = tall * 1.25 / scale;
    for (street, s) in streets.iter().enumerate() {
        let wide = s.name.chars().count() as f32 * letter / scale;
        let n = (s.long() * scale / EVERY).round().max(1.0);
        let step = s.long() / n;
        for k in 0..n as usize {
            // Ровно посередине мешает перекрёсток или поворот — рядом найдётся место.
            let near = [0.0, 0.12, -0.12, 0.24, -0.24, 0.36, -0.36].into_iter();
            let found = near.filter_map(|d| s.write((k as f32 + 0.5 + d) * step, wide)).find_map(|(at, turn)| {
                let m = (wide / gap * 1.5).ceil().max(1.0) as i32;
                let dots: Vec<[f32; 2]> = (-m..=m).map(|i| i as f32 / m as f32 * wide / 2.0).map(|d| [at[0] + turn.cos() * d, at[1] + turn.sin() * d]).collect();
                dots.iter().all(|p| busy.iter().all(|q| (p[0] - q[0]).hypot(p[1] - q[1]) > gap)).then_some((at, turn, dots))
            });
            if let Some((at, turn, dots)) = found {
                busy.extend(dots);
                out.push(Label { street, at, turn });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn street(line: &[[f32; 2]]) -> Street {
        let mut way = vec![0.0];
        for p in line.windows(2) {
            way.push(way[way.len() - 1] + (p[1][0] - p[0][0]).hypot(p[1][1] - p[0][1]));
        }
        Street { name: "Садовая".into(), main: true, line: line.to_vec(), way }
    }

    /// Название читается слева направо, куда бы ни чертили улицу, и не лезет на поворот и на короткую улицу.
    #[test]
    fn names_are_readable() {
        for line in [[[0.0, 5.0], [300.0, 5.0]], [[300.0, 5.0], [0.0, 5.0]]] {
            let v = labels(&[street(&line)], 1.0, 8.0, 17.0);
            assert_eq!(v, [Label { street: 0, at: [150.0, 5.0], turn: 0.0 }]);
        }
        assert!(labels(&[street(&[[0.0, 0.0], [50.0, 0.0]])], 1.0, 8.0, 17.0).is_empty());
        // Угол посередине: надпись уходит с него на прямую часть.
        let v = labels(&[street(&[[0.0, 0.0], [150.0, 0.0], [150.0, 150.0]])], 1.0, 8.0, 17.0);
        assert!(v.len() == 1 && (v[0].at[1] < 1.0 || v[0].at[0] > 149.0), "{v:?}");
    }

    /// При увеличении надписей больше; две улицы крест-накрест не пишут одно поверх другого.
    #[test]
    fn names_keep_apart() {
        let cross = [street(&[[0.0, 200.0], [400.0, 200.0]]), street(&[[200.0, 0.0], [200.0, 400.0]])];
        let v = labels(&cross, 1.0, 8.0, 17.0);
        assert!(v.len() == 2 && v[1].at[1] != 200.0, "{v:?}");
        assert!(labels(&cross, 4.0, 8.0, 17.0).len() > 4);
    }

    /// На плане настоящего города есть всё: вода, улицы, дома. Копии сходятся по размеру.
    #[test]
    fn city_is_drawn() {
        let c = City::new(3);
        let all = draw(&c);
        assert_eq!(all.len(), SIDE * SIDE * 4);
        let near = |c: Rgb| all.chunks_exact(4).filter(|p| (0..3).all(|k| (f32::from(p[k]) - c[k]).abs() < 14.0)).count() as f32 / (SIDE * SIDE) as f32;
        assert!(near(WATER) > 0.01 && near(ROAD) > 0.03 && near(HOUSE) > 0.01, "{} {} {}", near(WATER), near(ROAD), near(HOUSE));
        let (all, n) = smaller(all);
        assert_eq!(all.len(), (0..n).map(|k| (SIDE >> k).pow(2) * 4).sum::<usize>());
        let s = streets(&c);
        assert!(labels(&s, 1.3, 8.0, 17.0).len() >= 8);
        // Точка на улице — на улице.
        assert!(s[0].off(s[0].at(40.0)[0], s[0].at(40.0)[1]) < 3.0);
    }
}
