//! Дороги за городом (G-06): от каждой деревни съезд на шоссе и своя дорога к объездной, а между соседними деревнями
//! полевые колеи. Поэтому, когда шоссе закрыто, в город остаётся второй путь.
//!
//! Дороги прокладываются по готовой местности: после деревень, леса и части. Сначала ищется самый дешёвый путь по сетке
//! 4×4 блока (подъём, вода, поле и густой лес стоят дороже, дома, часть, озёра и реку не пересечь), потом линия
//! сглаживается и ложится на землю: в склоне срезается выемка, через ручей встаёт мост или насыпной брод, через рельсы переезд.
use crate::army::Base;
use crate::autos::{Auto, Model, State};
use crate::city::*;
use crate::roads::*;
use std::{cmp::Reverse, collections::BinaryHeap};
use world::*;

/// Деревни: как называются и куда ведёт дорога.
pub(crate) const VILLAGES: [(&str, &str); 8] = [
    ("Ольховка", "Ольховку"),
    ("Берёзовка", "Берёзовку"),
    ("Сосновка", "Сосновку"),
    ("Заречье", "Заречье"),
    ("Малинино", "Малинино"),
    ("Лисьи Горки", "Лисьи Горки"),
    ("Дубрава", "Дубраву"),
    ("Тихий Хутор", "Тихий Хутор"),
];

/// Сторона клетки поиска, блоков, и сколько их поперёк мира.
const K: i32 = 4;
const N: i32 = NX / K;
/// Клетка, через которую дороги нет.
const SHUT: u32 = 0;
/// Круче этого дорога не поднимается: блок на три шага.
const RISE: f32 = 0.34;
/// На сколько блоков от края дороги правится склон.
const BANK: f32 = 11.0;
/// Шоссе с обочиной и местом до деревьев.
const VERGE: i32 = 6;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Make {
    /// Отсыпанная гравием, на ручье мост.
    Gravel,
    /// Две колеи с травой посередине, на ручье брод.
    Ruts,
}
impl Make {
    fn half(self) -> f32 {
        if self == Make::Gravel { 1.9 } else { 1.7 }
    }
}

struct Lane {
    line: Vec<[f32; 2]>,
    make: Make,
}

/// Местность глазами дорожника.
struct Land {
    /// По блокам: дорогу класть нельзя.
    ban: Vec<bool>,
    /// По блокам: здесь уже лежит дорога.
    lane: Vec<bool>,
    /// По клеткам поиска: цена шага.
    cost: Vec<u32>,
    /// То же у самой деревни: здесь можно пройти впритирку к забору и обочине.
    tight: Vec<u32>,
    /// По клеткам поиска: здесь можно влиться в шоссе; в объездную, с доплатой за близость к шоссе.
    gate: Vec<bool>,
    ring: Vec<Option<u32>>,
}

fn at(x: i32, z: i32) -> usize {
    (z * NX + x) as usize
}
fn node(x: i32, z: i32) -> usize {
    (z / K * N + x / K) as usize
}
/// Середина клетки поиска.
fn spot(i: usize) -> [f32; 2] {
    let i = i as i32;
    [(i % N * K + K / 2) as f32, (i / N * K + K / 2) as f32]
}
fn soil(b: B) -> bool {
    matches!(b, B::Grass | B::Moss | B::Dirt | B::Sand | B::Gravel)
}

/// Самый дешёвый путь из одной из точек from до клетки, где goal не None; число в goal — доплата за такой конец.
fn seek(land: &Land, from: &[(i32, i32)], goal: impl Fn(usize) -> Option<u32>) -> Option<Vec<usize>> {
    let mut best = vec![u32::MAX; land.cost.len()];
    let mut back = vec![usize::MAX; land.cost.len()];
    let price = |n: usize| {
        let (x, z) = (n as i32 % N, n as i32 / N);
        let yard = from.iter().any(|f| (f.0 / K - x).abs().max((f.1 / K - z).abs()) <= 8);
        if land.cost[n] == SHUT && yard { land.tight[n] } else { land.cost[n] }
    };
    let mut q = BinaryHeap::new();
    for &(x, z) in from {
        best[node(x, z)] = 0;
        q.push(Reverse((0, node(x, z))));
    }
    let mut end: Option<(u32, usize)> = None;
    while let Some(Reverse((d, i))) = q.pop() {
        if end.is_some_and(|e| e.0 <= d) {
            break;
        }
        if d > best[i] {
            continue;
        }
        if d > 0 && let Some(more) = goal(i) && end.is_none_or(|e| d + more < e.0) {
            end = Some((d + more, i));
        }
        // Из закрытой клетки дальше не идут: это конец пути. Начало пути стоит у самой деревни и закрытым не считается.
        if d > 0 && price(i) == SHUT {
            continue;
        }
        let (x, z) = (i as i32 % N, i as i32 / N);
        for (a, b) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
            let (x, z) = (x + a, z + b);
            if !(0..N).contains(&x) || !(0..N).contains(&z) {
                continue;
            }
            // Наискось мимо закрытой клетки нельзя: там угол забора.
            if a != 0 && b != 0 && [i as i32 + a, i as i32 + b * N].iter().any(|k| price(*k as usize) == SHUT) {
                continue;
            }
            let n = (z * N + x) as usize;
            let step = match price(n) {
                SHUT if goal(n).is_some() => 10,
                SHUT => continue,
                c => c,
            };
            let d = d + if a != 0 && b != 0 { step * 14 / 10 } else { step };
            if d < best[n] {
                best[n] = d;
                back[n] = i;
                q.push(Reverse((d, n)));
            }
        }
    }
    let mut path = vec![end?.1];
    while back[path[path.len() - 1]] != usize::MAX {
        path.push(back[path[path.len() - 1]]);
    }
    path.reverse();
    Some(path)
}

/// Срезает углы ломаной и расставляет точки через блок.
fn round(points: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let mut v = points.to_vec();
    for _ in 0..3 {
        let mut new = vec![v[0]];
        for p in v.windows(2) {
            let cut = |t: f32| [p[0][0] + (p[1][0] - p[0][0]) * t, p[0][1] + (p[1][1] - p[0][1]) * t];
            new.extend([cut(0.25), cut(0.75)]);
        }
        new.push(v[v.len() - 1]);
        v = new;
    }
    let mut out = vec![v[0]];
    for p in v.windows(2) {
        let n = gap(p[0], p[1]).ceil().max(1.0);
        out.extend((1..=n as i32).map(|k| k as f32 / n).map(|t| [p[0][0] + (p[1][0] - p[0][0]) * t, p[0][1] + (p[1][1] - p[0][1]) * t]));
    }
    out.dedup_by(|a, b| gap(*a, *b) < 0.3);
    out
}

fn closest(p: [f32; 2], line: &[[f32; 2]]) -> [f32; 2] {
    line.iter().copied().min_by(|a, b| gap(p, *a).total_cmp(&gap(p, *b))).unwrap_or(p)
}

/// Деревня есть, если в ней встал хоть один дом: бывает, что всё место заняла вода.
fn lived(places: &[Place], f: &Rect, i: usize) -> bool {
    places.iter().any(|p| f.has(p.r.x0, p.r.z0) && p.name.contains(VILLAGES[i % 8].0))
}

impl City {
    /// Прокладывает все дороги за городом. Случай у них свой: остальной город от них не меняется.
    pub(crate) fn lanes(&mut self, farms: &[Rect], base: &Base) {
        self.apart(77, 41, |c| c.lay_lanes(farms, base));
    }

    fn lay_lanes(&mut self, farms: &[Rect], base: &Base) {
        let mut land = self.survey(farms, base);
        let ring: Vec<[f32; 2]> = self.plan.roads.iter().filter(|r| r.name == "Объездная").flat_map(|r| r.line.iter().copied()).collect();
        let g = [self.gates[0][0], self.gates[1][0], self.gates[2][2], self.gates[3][2]];
        // Откуда из деревни выезжают: концы её улицы.
        let homes: Vec<(Vec<(i32, i32)>, Vec<[f32; 2]>)> = farms.iter().enumerate().map(|(i, f)| if lived(&self.places, f, i) { self.main_street(f) } else { (vec![], vec![]) }).collect();
        let mut all: Vec<Lane> = vec![];
        let mut stops = vec![];
        for (i, (ends, street)) in homes.iter().enumerate() {
            if ends.is_empty() {
                continue;
            }
            // У хутора улицы ещё нет, а деревенскую могла перебить вода: тогда половины соединяет мост.
            if farms[i].w() <= 40 || street.iter().any(|p| self.wet(p[0] as i32, p[1] as i32, 1)) {
                self.draw_lane(&mut land, &Lane { line: street.clone(), make: Make::Gravel });
            }
            // Съезд на шоссе.
            let Some(path) = seek(&land, ends, |n| land.gate[n].then_some(0)) else { continue };
            let last = spot(path[path.len() - 1]);
            // Ближайшая ось: север и юг стоят вдоль z, запад и восток вдоль x.
            let axes = [[g[0] as f32 + 0.5, last[1]], [g[1] as f32 + 0.5, last[1]], [last[0], g[2] as f32 + 0.5], [last[0], g[3] as f32 + 0.5]];
            let c = C as f32;
            let end = axes.into_iter().zip([last[1] < c, last[1] > c, last[0] < c, last[0] > c]).filter(|a| a.1).map(|a| a.0).min_by(|a, b| gap(last, *a).total_cmp(&gap(last, *b))).unwrap_or(last);
            let line = self.shape(&land, &path[..path.len() - 1], ends, street, end);
            stops.push((i, end, line[line.len().saturating_sub(12)]));
            self.draw_lane(&mut land, &Lane { line: line.clone(), make: Make::Gravel });
            self.enroll(format!("Дорога на {}", VILLAGES[i % 8].1), &line);
            all.push(Lane { line, make: Make::Gravel });
        }
        // Своя дорога в город, в стороне от шоссе. Влиться в соседнюю можно, но только если до объездной ещё далеко.
        let spurs = all.len();
        for (i, (ends, street)) in homes.iter().enumerate() {
            if ends.is_empty() {
                continue;
            }
            let own: Vec<bool> = self.nodes(&all[spurs..]);
            let mut ways = land.ring.clone();
            // Бывает, что деревня зажата между рекой и шоссе: тогда своя дорога уходит с шоссе сразу за околицей.
            // Когда рядом ещё и часть, съезд дальше.
            let fork = [12, 24, 36, 44, 52, 60, 84, 108].map(|far| self.outskirts(&farms[i], g, far));
            let mut roots = vec![(ends.clone(), street.clone())];
            roots.extend(fork.map(|(axis, sides)| (sides.to_vec(), vec![[axis.0 as f32 + 0.5, axis.1 as f32 + 0.5]])));
            let Some((ends, street)) = roots.iter().find(|r| seek(&land, &r.0, |n| ways[n].or(own[n].then_some(500))).is_some()) else { continue };
            for _ in 0..60 {
                let Some(path) = seek(&land, ends, |n| ways[n].or(own[n].then_some(500))) else { break };
                let last = path[path.len() - 1];
                let from = spot(path[path.len().saturating_sub(2)]);
                let end = if ways[last].is_some() { closest(from, &ring) } else { all[spurs..].iter().map(|l| closest(from, &l.line)).min_by(|a, b| gap(from, *a).total_cmp(&gap(from, *b))).unwrap_or(from) };
                if ways[last].is_some() && !self.mouth(from, end) {
                    // На тротуаре фонарь или лавка: въезд будет рядом.
                    ways[last] = None;
                    continue;
                }
                let line = self.shape(&land, &path[..path.len() - 1], ends, street, end);
                self.draw_lane(&mut land, &Lane { line: line.clone(), make: Make::Gravel });
                self.enroll(format!("Дорога на {}", VILLAGES[i % 8].1), &line);
                all.push(Lane { line, make: Make::Gravel });
                break;
            }
        }
        // Полевые колеи между соседями: только туда, где дойти можно, не переходя реку и шоссе.
        let main = all.len();
        for i in 0..farms.len() {
            for k in i + 1..farms.len() {
                let mid = |f: &Rect| [(f.x0 + f.x1) as f32 * 0.5, (f.z0 + f.z1) as f32 * 0.5];
                if homes[i].0.is_empty() || homes[k].0.is_empty() || gap(mid(&farms[i]), mid(&farms[k])) > 560.0 {
                    continue;
                }
                let goal: Vec<usize> = homes[k].0.iter().map(|&(x, z)| node(x, z)).collect();
                let Some(path) = seek(&land, &homes[i].0, |n| goal.contains(&n).then_some(0)) else { continue };
                // Почти весь путь идёт по готовым дорогам: новая не нужна.
                let known = self.nodes(&all);
                if path.iter().filter(|n| !known[**n]).count() < 24 {
                    continue;
                }
                let last = spot(path[path.len() - 1]);
                let end = homes[k].0.iter().map(|&(x, z)| [x as f32 + 0.5, z as f32 + 0.5]).min_by(|a, b| gap(last, *a).total_cmp(&gap(last, *b))).unwrap_or(last);
                let line = self.shape(&land, &path[..path.len() - 1], &homes[i].0, &homes[i].1, end);
                self.draw_lane(&mut land, &Lane { line: line.clone(), make: Make::Ruts });
                self.enroll("Полевая дорога".into(), &line);
                all.push(Lane { line, make: Make::Ruts });
            }
        }
        for (i, end, from) in stops {
            self.junction(&land, i, end, from, g);
        }
        for lane in &all[spurs..main] {
            self.wayside(&land, lane);
        }
    }

    /// Место на шоссе в far блоках от околицы, со стороны города, и где с него съезжают: по обе стороны.
    fn outskirts(&self, f: &Rect, g: [i32; 4], far: i32) -> ((i32, i32), [(i32, i32); 2]) {
        let (x, z) = ((f.x0 + f.x1) / 2, (f.z0 + f.z1) / 2);
        let by = |k: usize| match k {
            0 => ((g[0], f.z1 + far), [(g[0] - 9, f.z1 + far), (g[0] + 9, f.z1 + far)]),
            1 => ((g[1], f.z0 - far), [(g[1] - 9, f.z0 - far), (g[1] + 9, f.z0 - far)]),
            2 => ((f.x1 + far, g[2]), [(f.x1 + far, g[2] - 9), (f.x1 + far, g[2] + 9)]),
            _ => ((f.x0 - far, g[3]), [(f.x0 - far, g[3] - 9), (f.x0 - far, g[3] + 9)]),
        };
        // Своё шоссе то, что ближе.
        let off = [(z < C, (x - g[0]).abs() - f.w() / 2), (z > C, (x - g[1]).abs() - f.w() / 2), (x < C, (z - g[2]).abs() - f.d() / 2), (x > C, (z - g[3]).abs() - f.d() / 2)];
        by((0..4).filter(|&k| off[k].0).min_by_key(|&k| off[k].1).unwrap_or(0))
    }

    /// Дорога попадает на карту. Номеров домов на ней нет.
    fn enroll(&mut self, name: String, line: &[[f32; 2]]) {
        self.plan.roads.push(Road { way: Way::Dirt, name, line: line.to_vec(), main: false, bridge: None });
    }

    /// Верх земли за городом. Над водой и на мостках — уровень улиц.
    fn land_at(&self, x: i32, z: i32) -> i32 {
        (G..G + 24).rev().find(|&y| soil(self.w.get([x, y, z])) || matches!(self.w.get([x, y, z]), B::Asphalt | B::Mark)).unwrap_or(G)
    }
    /// Землю здесь можно перекроить под дорогу: ни дома, ни мощёного.
    fn natural(&self, x: i32, z: i32) -> bool {
        let y = self.land_at(x, z);
        let low = self.w.get([x, y, z]);
        !self.roofed(x, z) && (soil(low) || matches!(low, B::Rail | B::WoodD | B::Asphalt) || self.wet(x, z, 1)) && matches!(self.w.get([x, y + 1, z]), B::Air | B::Crop | B::Flowers | B::Log | B::Leaves | B::Pine)
    }

    fn survey(&mut self, farms: &[Rect], base: &Base) -> Land {
        let n = (NX * NZ) as usize;
        let g = [self.gates[0][0], self.gates[1][0], self.gates[2][2], self.gates[3][2]];
        // Расстояние до оси шоссе, если дорога здесь есть.
        let axis = |x: i32, z: i32| [(z < C, x - g[0]), (z > C, x - g[1]), (x < C, z - g[2]), (x > C, z - g[3])].into_iter().filter(|a| a.0).map(|a| a.1.abs()).min().unwrap_or(NX);
        let out = |c: &City, x: i32, z: i32| !c.plan.inner(x, z) && c.plan.part(x, z) == Part::None;
        // Озёра: вода, до берега которой дальше, чем в ручье.
        let dry: Vec<bool> = (0..n as i32).map(|i| !self.wet(i % NX, i / NX, 0)).collect();
        let deep: Vec<bool> = spread_from(&dry, 6).into_iter().map(|d| d > 4).collect();
        let deep = spread_from(&deep, 7);
        // Подъезд к части дорога пересечь может, саму часть нет.
        let grow = |r: &Rect| Rect::new(r.x0 - 3, r.z0 - 3, r.x1 + 3, r.z1 + 3);
        let drive = |x: i32, z: i32| grow(&base.road).has(x, z) && !grow(&base.r).has(x, z);
        let mut ban = vec![false; n];
        let mut high = vec![G as u8; n];
        for z in 0..NZ {
            for x in 0..NX {
                let i = at(x, z);
                ban[i] = !out(self, x, z) || x < 14 || z < 14 || x > NX - 15 || z > NZ - 15 || axis(x, z) <= VERGE || deep[i] < 6 || (x - self.river[z as usize]).abs() <= RW + 3 || base.near(x, z, 3) && !drive(x, z);
                if !ban[i] {
                    high[i] = self.land_at(x, z) as u8;
                    ban[i] = !self.natural(x, z);
                }
            }
        }
        // Участки с домами: от улицы до задней межи. Пустые места в деревне проезжие.
        for f in farms {
            let m = if f.w() > 40 { (f.z0 + f.z1) / 2 } else { f.z0 - 2 };
            for p in self.places.iter().filter(|p| p.kind == Kind::Village && f.has(p.r.x0, p.r.z0)) {
                let (a, b) = if p.r.z0 > m { (m + 2, f.z1 + 1) } else { (f.z0 - 1, m - 2) };
                for z in a..=b {
                    ((p.r.x0 - 3).max(f.x0 - 1)..=(p.r.x1 + 3).min(f.x1 + 1)).filter(|&x| inside([x, 0, z])).for_each(|x| ban[at(x, z)] = true);
                }
            }
        }
        // Дорога гуляет: одни места ей милее других.
        let p: Vec<f32> = (0..4).map(|_| self.r.f() * 6.3).collect();
        let (mut cost, mut gate, mut ring) = (vec![SHUT; (N * N) as usize], vec![false; (N * N) as usize], vec![None; (N * N) as usize]);
        let mut tight = cost.clone();
        let bypass: Vec<bool> = self.plan.roads.iter().map(|r| r.name == "Объездная").collect();
        for cz in 1..N - 1 {
            for cx in 1..N - 1 {
                let (x0, z0, i) = (cx * K, cz * K, (cz * N + cx) as usize);
                let cells = |r: i32| (z0 - r..z0 + K + r).flat_map(move |z| (x0 - r..x0 + K + r).map(move |x| (x, z)));
                let far = cells(0).map(|(x, z)| axis(x, z)).min().unwrap_or(NX);
                gate[i] = far <= 4 && cells(6).all(|(x, z)| out(self, x, z) && !self.wet(x, z, 4)) && cells(1).all(|(x, z)| !base.near(x, z, 3));
                let meets = far > 14 && cells(0).any(|(x, z)| self.plan.part[at(x, z)] == Part::Walk && bypass[self.plan.owner[at(x, z)] as usize]) && cells(3).all(|(x, z)| !self.wet(x, z, 7));
                ring[i] = meets.then_some((40 - far).max(0) as u32 * 8);
                // Обочина шоссе закрыта всем, кроме деревни у самой дороги.
                if cells(0).any(|(x, z)| ban[at(x, z)] && !(5..=VERGE).contains(&axis(x, z))) {
                    continue;
                }
                let (lo, hi) = cells(1).map(|(x, z)| high[at(x, z)]).fold((u8::MAX, 0), |m, h| (m.0.min(h), m.1.max(h)));
                let (x, z) = (x0 as f32, z0 as f32);
                let whim = 1.0 + 0.5 * math::sin(x * 0.037 + p[0] + 1.3 * math::sin(z * 0.021 + p[1])) + 0.5 * math::sin(z * 0.043 + p[2] + 1.3 * math::sin(x * 0.017 + p[3]));
                let count = |f: &dyn Fn(i32, i32) -> bool| cells(0).filter(|&(x, z)| f(x, z)).count() as u32;
                let mut c = 10 + (whim * 8.0) as u32 + (hi - lo) as u32 * 3;
                c += if count(&|x, z| self.wet(x, z, 0)) > 0 { 70 } else { 0 };
                c += count(&|x, z| self.w.get([x, G + 1, z]) == B::Crop || self.w.get([x, G, z]) == B::Dirt);
                c += if count(&|x, z| self.w.get([x, G, z]) == B::Rail) > 0 { 25 } else { 0 };
                // Вплотную к шоссе вторая дорога не нужна.
                c += (34 - far).max(0) as u32 / 3;
                tight[i] = c + 30;
                cost[i] = if cells(1).any(|(x, z)| ban[at(x, z)]) || cells(2).any(|(x, z)| axis(x, z) <= VERGE) { SHUT } else if cells(2).any(|(x, z)| ban[at(x, z)]) { c + 30 } else { c };
            }
        }
        Land { ban, lane: vec![false; n], cost, tight, gate, ring }
    }

    /// Улица деревни и её концы, из которых выезжают.
    fn main_street(&self, f: &Rect) -> (Vec<(i32, i32)>, Vec<[f32; 2]>) {
        let line = |a: i32, b: i32, z: i32| (a..=b).map(|x| [x as f32 + 0.5, z as f32 + 0.5]).collect();
        if f.w() <= 40 {
            // У хутора улицы нет: дорога идёт вдоль калиток.
            let z = f.z0 - 3;
            return (vec![(f.x0 - 4, z), (f.x0 + 21, z)], line(f.x0 - 4, f.x0 + 21, z));
        }
        let z = (f.z0 + f.z1) / 2;
        let on: Vec<i32> = (f.x0..=f.x1).filter(|&x| self.w.get([x, G, z]) == B::Gravel).collect();
        let (Some(&a), Some(&b)) = (on.first(), on.last()) else { return (vec![], vec![]) };
        let mut ends = vec![];
        if a > 24 {
            ends.push((a - if a == f.x0 { 5 } else { 1 }, z));
        }
        if b < NX - 25 {
            ends.push((b + if b == f.x1 { 5 } else { 1 }, z));
        }
        (ends, line(a, b, z))
    }

    /// Клетки поиска, по которым уже идут эти дороги.
    fn nodes(&self, lanes: &[Lane]) -> Vec<bool> {
        let mut v = vec![false; (N * N) as usize];
        for p in lanes.iter().flat_map(|l| &l.line).filter(|p| !self.plan.inner(p[0] as i32, p[1] as i32)) {
            v[node(p[0] as i32, p[1] as i32)] = true;
        }
        v
    }

    /// Въезд на объездную свободен: на тротуаре ничего не стоит.
    fn mouth(&self, a: [f32; 2], b: [f32; 2]) -> bool {
        (0..=20).map(|k| k as f32 / 20.0).all(|t| {
            let (x, z) = ((a[0] + (b[0] - a[0]) * t) as i32, (a[1] + (b[1] - a[1]) * t) as i32);
            (-2..=2).all(|i| (-2..=2).all(|k| match self.plan.part(x + i, z + k) {
                Part::None => true,
                // Фонарь и урну дорога сдвинет, машину нет.
                Part::Walk => (1..4).all(|h| matches!(self.w.get([x + i, G + h, z + k]), B::Air | B::Post | B::Lamp | B::Bin | B::Bench | B::Leaves)),
                _ => i.abs().max(k.abs()) > 1 || self.w.get([x + i, G + 1, z + k]) == B::Air,
            }))
        })
    }

    /// Плавная линия по клеткам пути: от улицы деревни до точки end.
    fn shape(&self, land: &Land, path: &[usize], ends: &[(i32, i32)], street: &[[f32; 2]], end: [f32; 2]) -> Vec<[f32; 2]> {
        let first = spot(path[0]);
        let from = ends.iter().map(|&(x, z)| [x as f32 + 0.5, z as f32 + 0.5]).min_by(|a, b| gap(first, *a).total_cmp(&gap(first, *b))).unwrap_or(first);
        // Дорога продолжает улицу, поэтому начинается на ней.
        let root = closest(from, street);
        let mut line = vec![];
        for skip in [5, 4, 3, 2, 1] {
            let mut v = vec![root, from];
            v.extend(path.iter().enumerate().skip(1).filter(|(i, _)| i % skip == 0 || i + 1 == path.len()).map(|(_, &n)| spot(n)));
            v.push(end);
            line = round(&v);
            let last = line.len();
            let clear = |p: &[f32; 2]| (-2..=2).all(|a| (-2..=2).all(|b| {
                let (x, z) = (p[0] as i32 + a, p[1] as i32 + b);
                inside([x, 0, z]) && !land.ban[at(x, z)]
            }));
            // У самой деревни рядом заборы: там дорога хотя бы не идёт сквозь них.
            let open = |p: &[f32; 2]| {
                let (x, z) = (p[0] as i32, p[1] as i32);
                let b = self.w.get([x, self.land_at(x, z) + 1, z]);
                b.pass() || matches!(b, B::Log | B::Leaves | B::Pine | B::Post | B::Lamp | B::Bin | B::Bench)
            };
            if line.iter().all(open) && (last < 28 || line[14..last - 14].iter().all(clear)) {
                break;
            }
        }
        line
    }

    /// Кладёт дорогу на землю.
    fn draw_lane(&mut self, land: &mut Land, lane: &Lane) {
        let (line, half) = (&lane.line, lane.make.half());
        let ground: Vec<f32> = line.iter().map(|p| self.land_at(p[0] as i32, p[1] as i32) as f32).collect();
        let n = line.len();
        // Высота дороги: бугры сглажены, крутое срезано, концы вровень с тем, к чему дорога подходит.
        let mut h: Vec<f32> = (0..n).map(|i| {
            let (a, b) = (i.saturating_sub(3), (i + 4).min(n));
            ground[a..b].iter().sum::<f32>() / (b - a) as f32
        }).collect();
        (h[0], h[n - 1]) = (ground[0], ground[n - 1]);
        (1..n).for_each(|i| h[i] = h[i].min(h[i - 1] + RISE));
        (0..n - 1).rev().for_each(|i| h[i] = h[i].min(h[i + 1] + RISE));
        for i in 0..n {
            h[i] = h[i].max(ground[0] - i as f32 * RISE).max(ground[n - 1] - (n - 1 - i) as f32 * RISE);
        }
        // Ближайшая точка дороги для каждой клетки рядом.
        let mut near: Map<u32, (f32, u32)> = Map::default();
        for (i, p) in line.iter().enumerate() {
            let r = if ground[i] > G as f32 || h[i] > G as f32 { (half + BANK) as i32 } else { 6 };
            let (cx, cz) = (p[0] as i32, p[1] as i32);
            for z in (cz - r).max(0)..=(cz + r).min(NZ - 1) {
                for x in (cx - r).max(0)..=(cx + r).min(NX - 1) {
                    let new = (gap([x as f32 + 0.5, z as f32 + 0.5], *p), i as u32);
                    near.entry(at(x, z) as u32).and_modify(|o| if new.0 < o.0 { *o = new }).or_insert(new);
                }
            }
        }
        let mut cells: Vec<(u32, f32, u32)> = near.into_iter().map(|(k, (d, i))| (k, d, i)).collect();
        cells.sort_unstable_by_key(|c| c.0);
        let own: Vec<bool> = cells.iter().map(|&(k, ..)| {
            let (x, z) = (k as i32 % NX, k as i32 / NX);
            let part = self.plan.part(x, z);
            !land.lane[k as usize] && (part == Part::Walk || part == Part::None && !self.plan.inner(x, z) && self.natural(x, z))
        }).collect();
        let was: Vec<i32> = cells.iter().map(|&(k, ..)| self.land_at(k as i32 % NX, k as i32 / NX)).collect();
        // Сначала склоны и просека, потом полотно: деревья ищутся по старой земле.
        let mut stumps = vec![];
        let mut hill = vec![];
        for (n, &(k, d, i)) in cells.iter().enumerate() {
            let (x, z) = (k as i32 % NX, k as i32 / NX);
            if !own[n] || self.plan.part(x, z) == Part::Walk {
                continue;
            }
            let road = h[i as usize].round() as i32;
            let e = (d - half).max(0.0).ceil() as i32;
            let new = if self.wet(x, z, 1) { G } else { was[n].clamp(road - e, road + e) };
            let moved = new != was[n] && (d <= half || !land.ban[k as usize]);
            if d <= half + 2.5 || moved {
                stumps.push((x, was[n], z));
            }
            if moved {
                hill.push((x, z, was[n], new));
            }
        }
        self.fell(&stumps);
        for (x, z, old, new) in hill {
            let top = self.w.get([x, old, z]);
            let top = if top == B::Moss { B::Moss } else { B::Grass };
            (new + 1..=old + 1).for_each(|y| self.w.put(x, y, z, B::Air));
            (old.min(new - 2)..new).for_each(|y| self.w.put(x, y, z, B::Dirt));
            self.w.put(x, new, z, top);
        }
        for (n, &(k, d, i)) in cells.iter().enumerate() {
            let (x, z) = (k as i32 % NX, k as i32 / NX);
            if !own[n] {
                continue;
            }
            if self.wet(x, z, 1) {
                // Ручей задет только краем дороги: мостки там не нужны.
                let mid = line[i as usize];
                if d > half && !self.wet(mid[0] as i32, mid[1] as i32, 1) {
                    continue;
                }
                self.ferry(lane.make, (x, z), d, i);
                if d <= half {
                    land.lane[k as usize] = true;
                }
                continue;
            }
            let y = if self.plan.part(x, z) == Part::Walk { G } else { self.land_at(x, z) };
            if d > half {
                // Неровный край.
                if d < half + 0.8 && self.w.get([x, y, z]) == B::Grass && self.r.chance(0.35) {
                    self.w.put(x, y, z, B::Dirt);
                    self.w.put(x, y + 1, z, B::Air);
                }
                continue;
            }
            let rails = |c: &City| (-2..=2).any(|a| c.w.get([x, G, z + a]) == B::Rail);
            let b = match (self.w.get([x, y, z]), lane.make) {
                (B::Rail, _) => B::Rail,
                // Подъезд к вокзалу остаётся как был.
                (B::Asphalt, _) => B::Asphalt,
                (B::WoodD | B::Gravel, _) if y == G && rails(self) => B::WoodD,
                _ if self.plan.part(x, z) == Part::Walk => B::Asphalt,
                (_, Make::Gravel) => if self.r.chance(0.1) { B::Dirt } else { B::Gravel },
                (_, Make::Ruts) => if d < 0.6 { B::Grass } else { B::Dirt },
            };
            self.w.put(x, y, z, b);
            if b == B::Asphalt && self.plan.part(x, z) == Part::Walk {
                (1..9).filter(|h| matches!(self.w.get([x, G + h, z]), B::Post | B::Lamp | B::Bin | B::Bench)).collect::<Vec<_>>().into_iter().for_each(|h| self.w.put(x, G + h, z, B::Air));
            }
            for h in 1..=4 {
                if matches!(self.w.get([x, y + h, z]), B::Crop | B::Flowers | B::Leaves | B::Pine) {
                    self.w.put(x, y + h, z, B::Air);
                }
            }
            land.lane[k as usize] = true;
        }
    }

    /// Дорога через ручей: мост с перилами или насыпной брод.
    fn ferry(&mut self, make: Make, (x, z): (i32, i32), d: f32, i: u32) {
        let water = self.wet(x, z, 0);
        // Здесь уже мостки или другой мост.
        if self.w.get([x, G, z]) != B::Air {
            return;
        }
        let bed = (0..G).rev().find(|&y| self.w.get([x, y, z]) == B::Sand).unwrap_or(1);
        if make == Make::Gravel {
            if d > 3.1 {
                return;
            }
            self.w.put(x, G, z, B::WoodD);
            if d > 2.1 {
                self.w.put(x, G + 1, z, B::Fence);
                if water && i.is_multiple_of(4) {
                    (bed + 1..G).for_each(|y| self.w.put(x, y, z, B::Log));
                }
            }
        } else if d <= 2.1 || d <= 3.0 && self.r.chance(0.4) {
            (bed..G).for_each(|y| self.w.put(x, y, z, B::Gravel));
        }
    }

    /// Убирает деревья, растущие в этих клетках (x, высота земли, z), вместе с их листвой.
    fn fell(&mut self, spots: &[(i32, i32, i32)]) {
        let mut gone = vec![];
        for &(x, t, z) in spots {
            let h = (1..14).take_while(|&k| self.w.get([x, t + k, z]) == B::Log).count() as i32;
            // Низкие брёвна — поленница, а не ствол.
            if h >= 4 {
                (1..=h).for_each(|k| self.w.put(x, t + k, z, B::Air));
                gone.push((x, t, z, h));
            }
        }
        // Листва держится, пока рядом есть чей-то ствол.
        for &(x, t, z, h) in &gone {
            for y in t + 2..=t + h + 3 {
                for a in -3..=3 {
                    for b in -3..=3 {
                        let c = [x + a, y, z + b];
                        if matches!(self.w.get(c), B::Leaves | B::Pine) && !(-3..=3).any(|i| (-3..=3).any(|k| (-3..=1).any(|v| self.w.get([c[0] + i, y + v, c[2] + k]) == B::Log))) {
                            self.w.put(c[0], y, c[2], B::Air);
                        }
                    }
                }
            }
        }
    }

    // ---------- Что стоит у дорог ----------

    /// Ровное свободное место: трава на уровне улиц, ни домов, ни дорог.
    fn verge(&self, land: &Land, r: Rect) -> bool {
        (r.z0..=r.z1).all(|z| (r.x0..=r.x1).all(|x| inside([x, 0, z]) && !land.lane[at(x, z)] && self.land_at(x, z) == G && self.natural(x, z) && self.w.get([x, G, z]) != B::Gravel && !self.wet(x, z, 3)))
    }

    /// Съезд с шоссе: автобусная остановка и щит с названием деревни.
    fn junction(&mut self, land: &Land, village: usize, end: [f32; 2], from: [f32; 2], g: [i32; 4]) {
        let (x, z) = (end[0] as i32, end[1] as i32);
        // Вдоль z идут северное и южное шоссе; side — с какой стороны от него деревня.
        let tall = x == g[0] && z < C || x == g[1] && z > C;
        let side = if tall { (from[0] - end[0]).signum() } else { (from[1] - end[1]).signum() } as i32;
        // Лицом к шоссе.
        let face = match (tall, side > 0) {
            (true, true) => 2,
            (true, false) => 3,
            (false, true) => 0,
            (false, false) => 1,
        };
        // Участок: along блоков от съезда, long вдоль шоссе, в off блоках от оси и глубиной deep.
        let lot = |along: i32, long: i32, off: i32, deep: i32| {
            let (a, b) = if along >= 0 { (along, along + long - 1) } else { (along - long + 1, along) };
            let (c, d) = if side > 0 { (off, off + deep - 1) } else { (-off - deep + 1, -off) };
            if tall { Rect::new(x + c, z + a, x + d, z + b) } else { Rect::new(x + a, z + c, x + b, z + d) }
        };
        let wide = |r: Rect, k: i32| Rect::new(r.x0 - k, r.z0 - k, r.x1 + k, r.z1 + k);
        let clear = |c: &mut City, r: Rect| {
            let r = wide(r, 1);
            let spots: Vec<(i32, i32, i32)> = (r.z0..=r.z1).flat_map(|z| (r.x0..=r.x1).map(move |x| (x, G, z))).collect();
            c.fell(&spots);
            for (x, _, z) in spots {
                (1..5).filter(|h| matches!(c.w.get([x, G + h, z]), B::Leaves | B::Pine | B::Crop | B::Flowers)).collect::<Vec<_>>().into_iter().for_each(|h| c.w.put(x, G + h, z, B::Air));
            }
        };
        let mut free = vec![];
        for s in [1, -1] {
            for k in [5, 7, 10, 14] {
                free.push((s, k * s));
            }
        }
        let stop = free.iter().copied().find(|&(_, k)| self.verge(land, lot(k, 5, 5, 3)));
        if let Some((_, k)) = stop {
            let r = lot(k, 5, 5, 2);
            clear(self, r);
            self.shelter(Pen::new(r, face));
            self.build(r);
        }
        // Щит по другую сторону съезда.
        let board = free.iter().copied().find(|&(s, k)| stop.is_none_or(|o| o.0 != s) && self.verge(land, lot(k, 5, 6, 3)));
        if let Some((_, k)) = board {
            let r = lot(k, 5, 7, 1);
            clear(self, r);
            let p = Pen::new(r, face);
            for u in 0..5 {
                self.put(p, u, G + 2, 0, B::Metal);
                if u % 4 == 0 {
                    self.put(p, u, G + 1, 0, B::Post);
                }
            }
            // Клетка перед щитом, у буквы с меньшей координатой.
            let front = lot(k, 5, 6, 1);
            self.fittings.push((Fitting::Village((village % 8) as u8), [front.x0, G + 2, front.z0], face));
        }
    }

    /// Вдоль дороги в город: столбы с проводами, шлагбаумы у рельсов, брошенная машина.
    fn wayside(&mut self, land: &Land, lane: &Lane) {
        let (line, half) = (&lane.line, lane.make.half());
        let aside = |i: usize, o: f32| {
            let (a, b) = (line[i.saturating_sub(2)], line[(i + 2).min(line.len() - 1)]);
            let l = gap(a, b).max(0.01);
            ((line[i][0] - (b[1] - a[1]) / l * o).floor() as i32, (line[i][1] + (b[0] - a[0]) / l * o).floor() as i32)
        };
        let side = if self.r.chance(0.5) { 1.0 } else { -1.0 };
        // Рельсы: по столбу с поднятым шлагбаумом с обеих сторон, справа по ходу.
        let on = |c: &City, i: usize| (-2..=2).any(|a| c.w.get([line[i][0] as i32, G, line[i][1] as i32 + a]) == B::Rail);
        for i in 3..line.len().saturating_sub(3) {
            let s = match (on(self, i), on(self, i + 1)) {
                (false, true) => 1.0,
                (true, false) => -1.0,
                _ => continue,
            };
            let (x, z) = aside(i, (half + 1.6) * s);
            if self.natural(x, z) && !land.lane[at(x, z)] && self.w.get([x, G + 1, z]) == B::Air {
                self.w.put(x, G + 1, z, B::Post);
                (2..6).for_each(|h| self.w.put(x, G + h, z, B::Fence));
            }
        }
        let mut last = 0;
        for i in 16..line.len().saturating_sub(10) {
            if i - last < 22 {
                continue;
            }
            let (x, z) = aside(i, (half + 1.7) * side);
            if !inside([x, 0, z]) || land.ban[at(x, z)] || land.lane[at(x, z)] || !self.natural(x, z) || self.wet(x, z, 3) {
                continue;
            }
            let y = self.land_at(x, z);
            if on(self, i) || !(1..8).all(|h| self.w.get([x, y + h, z]) == B::Air) || self.by_door(x, y + 1, z, 2) {
                continue;
            }
            last = i;
            (1..7).for_each(|h| self.w.put(x, y + h, z, B::Log));
            // Траверса поперёк дороги.
            let (a, b) = (line[i - 2], line[i + 2]);
            let arm = if (b[0] - a[0]).abs() > (b[1] - a[1]).abs() { (0, 1) } else { (1, 0) };
            for s in [-1, 1] {
                let c = [x + arm.0 * s, y + 6, z + arm.1 * s];
                if self.w.get(c) == B::Air {
                    self.w.put(c[0], c[1], c[2], B::Fence);
                }
            }
        }
        if !self.r.chance(0.6) {
            return;
        }
        for _ in 0..40 {
            let i = self.r.range(20, line.len() as i32 - 20).max(2) as usize;
            if i + 2 >= line.len() {
                return;
            }
            let (x, z) = aside(i, -(half + 0.4) * side);
            let (a, b) = (line[i - 2], line[i + 2]);
            let along = (b[1] - a[1]).abs() > (b[0] - a[0]).abs();
            let model = self.r.pick(&[Model::Sedan, Model::Wagon, Model::Pickup, Model::Hatch]);
            let mut car = Auto { at: [x, G + 1, z], model, state: self.r.pick(&[State::Whole, State::Smashed, State::DoorOpen, State::Stripped, State::Burnt]), paint: self.r.pick(&[0, 1, 2, 3]), along, flip: self.r.chance(0.5), yaw: 0 };
            let (w, d) = car.size();
            (car.at[0], car.at[2]) = (x - w / 2, z - d / 2);
            let r = Rect::new(car.at[0] - 1, car.at[2] - 1, car.at[0] + w, car.at[2] + d);
            let flat = (r.z0..=r.z1).all(|z| (r.x0..=r.x1).all(|x| self.land_at(x, z) == G && self.natural(x, z) && !land.ban[at(x, z)] && self.w.get([x, G, z]) != B::Rail));
            // Край дороги остаётся свободным: машина съехала на обочину.
            if flat && let Some(t) = self.stand_auto(car, true) {
                self.boxes.push((t, Kind::Car, self.theme));
                return;
            }
        }
    }
}

/// Деревня и её пути в город.
#[derive(Clone, Debug)]
pub struct Exit {
    pub village: &'static str,
    /// По шоссе.
    pub highway: bool,
    /// По просёлкам, когда шоссе перекрыто у въезда в город.
    pub lane: bool,
    /// То же, когда шоссе перекрыто сразу за околицей.
    pub apart: bool,
}

/// Проверка G-06: проходят ли по дорогам тела улья из каждой деревни до объездной. Каждый путь считается так,
/// будто другого нет: по шоссе — без просёлков, по просёлкам — с перекрытым шоссе.
pub fn village_exits(c: &City, nav: &Nav) -> Vec<Exit> {
    let g = [c.gates[0][0], c.gates[1][0], c.gates[2][2], c.gates[3][2]];
    let axis = |x: i32, z: i32| [(z < C, x - g[0]), (z > C, x - g[1]), (x < C, z - g[2]), (x > C, z - g[3])].into_iter().filter(|a| a.0).map(|a| a.1.abs()).min().unwrap_or(NX);
    let n = (NX * NZ) as usize;
    let high: Vec<bool> = (0..n as i32).map(|i| axis(i % NX, i / NX) <= 6).collect();
    // Просёлки: съезды на шоссе отдельно, остальные вместе.
    let (mut lanes, mut spurs) = (vec![false; n], vec![false; n]);
    for r in c.plan.roads.iter().filter(|r| r.way == Way::Dirt && !c.plan.inner(r.line[0][0] as i32, r.line[0][1] as i32)) {
        let end = r.line[r.line.len() - 1];
        let on = if axis(end[0] as i32, end[1] as i32) <= 1 { &mut spurs } else { &mut lanes };
        for (i, p) in r.line.iter().enumerate() {
            // На самой объездной бывает брошенная машина: её обходят.
            let k = if i + 8 > r.line.len() { 6 } else { 1 };
            for z in p[1] as i32 - k..=p[1] as i32 + k {
                for x in p[0] as i32 - k..=p[0] as i32 + k {
                    on[at(x, z)] = true;
                }
            }
        }
    }
    let (mut seen, size) = (vec![false; nav.cells.len()], c.size);
    let farms = c.blocks.iter().filter(|b| b.1 == District::Hamlet).map(|b| b.0);
    farms.enumerate().filter(|(i, f)| lived(&c.places, f, *i)).map(|(i, f)| {
        let home = |x: i32, z: i32| (f.x0 - 6..=f.x1 + 6).contains(&x) && (f.z0 - 6..=f.z1 + 6).contains(&z);
        let mut walk = |ok: &dyn Fn(usize) -> bool| {
            seen.fill(false);
            // Сама улица: от неё начинается хотя бы одна дорога.
            let mut q: Vec<u32> = (f.z0 - 6..=f.z1 + 6).flat_map(|z| (f.x0 - 6..=f.x1 + 6).map(move |x| (x, z))).filter(|&(x, z)| inside([x, 0, z]) && (lanes[at(x, z)] || spurs[at(x, z)]) && ok(at(x, z))).filter_map(|(x, z)| nav.at([x, G + 1, z])).collect();
            q.iter().for_each(|&k| seen[k as usize] = true);
            while let Some(k) = q.pop() {
                let [x, _, z] = nav.cells[k as usize];
                if c.plan.inner(x, z) {
                    return true;
                }
                for m in nav.near[k as usize].into_iter().filter(|m| *m != NONE) {
                    let [x, _, z] = nav.cells[m as usize];
                    if !seen[m as usize] && ok(at(x, z)) {
                        seen[m as usize] = true;
                        q.push(m);
                    }
                }
            }
            false
        };
        let xz = |k: usize| (k as i32 % NX, k as i32 / NX);
        Exit {
            village: VILLAGES[i % 8].0,
            highway: walk(&|k| high[k] || spurs[k] || home(xz(k).0, xz(k).1)),
            lane: walk(&|k| if high[k] { !(size.lo() - 40..=size.hi() + 40).contains(&xz(k).0) || !(size.lo() - 40..=size.hi() + 40).contains(&xz(k).1) } else { lanes[k] || spurs[k] || home(xz(k).0, xz(k).1) }),
            apart: walk(&|k| if high[k] { (f.x0 - 18..=f.x1 + 18).contains(&xz(k).0) && (f.z0 - 18..=f.z1 + 18).contains(&xz(k).1) } else { lanes[k] || spurs[k] || home(xz(k).0, xz(k).1) }),
        }
    }).collect()
}
