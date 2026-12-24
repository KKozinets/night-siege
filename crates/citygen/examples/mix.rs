//! Насколько город однообразен: какие предметы стоят в квартирах, как часто повторяются наборы, каких домов больше.
//! mix <с какого сида> <по какой>
#![allow(clippy::disallowed_methods)]
use citygen::*;
use std::collections::{BTreeMap, BTreeSet};
use world::*;

/// Клетки комнат за дверью: сторона, откуда не выйти на лестницу и к соседям.
fn inside(c: &City, door: Cell) -> Option<BTreeSet<Cell>> {
    let mut best: Option<BTreeSet<Cell>> = None;
    for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
        let from = [door[0] + dx, door[1], door[2] + dz];
        if !c.w.stand(from) {
            continue;
        }
        let mut seen = BTreeSet::from([door, from]);
        let (mut q, mut hall) = (vec![from], false);
        while let Some(a) = q.pop() {
            for (x, z) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let n = [a[0] + x, a[1], a[2] + z];
                hall |= c.w.get(n) == B::Stair || n != door && c.flats.contains_key(&n);
                if c.w.stand(n) && seen.len() < 400 && seen.insert(n) {
                    q.push(n);
                }
            }
        }
        if !hall && seen.len() < 400 && best.as_ref().is_none_or(|b| seen.len() < b.len()) {
            best = Some(seen);
        }
    }
    best
}

fn main() {
    let a: Vec<u64> = std::env::args().skip(1).filter_map(|s| s.parse().ok()).collect();
    let (mut kinds, mut sets, mut homes): (BTreeMap<String, usize>, BTreeMap<String, usize>, BTreeMap<String, usize>) = Default::default();
    let (mut flats, mut sorts, mut time, mut cells) = (0, 0, 0.0, 0);
    for seed in a[0]..=a[1] {
        let t = std::time::Instant::now();
        let c = City::new(seed);
        time += t.elapsed().as_secs_f32();
        for p in c.places.iter().filter(|p| matches!(p.kind, Kind::Flat | Kind::Village)) {
            *homes.entry(p.name.split(',').next().unwrap().into()).or_default() += 1;
        }
        for door in c.flats.keys() {
            let Some(v) = inside(&c, *door) else { continue };
            let mut have: BTreeSet<Cell> = BTreeSet::new();
            for a in &v {
                have.extend([(1, 0), (-1, 0), (0, 1), (0, -1)].map(|(x, z)| [a[0] + x, a[1], a[2] + z]));
            }
            let wall = |b: B| b.pass() || b.bearing() || b.partition() || matches!(b, B::Glass | B::Grate | B::Wallpaper | B::Air | B::Trunk) || b.door() || b.sealed();
            let list: BTreeSet<String> = have.iter().map(|c0| c.w.get(*c0)).filter(|b| !wall(*b)).map(|b| format!("{b:?}")).collect();
            flats += 1;
            sorts += list.len();
            cells += v.len();
            for b in &list {
                *kinds.entry(b.clone()).or_default() += 1;
            }
            *sets.entry(list.into_iter().collect::<Vec<_>>().join(" ")).or_default() += 1;
        }
    }
    let n = (a[1] - a[0] + 1) as f32;
    println!("городов {n}, строится {:.2} с, квартир {flats}, видов вещей в городе {}, в квартире в среднем {:.1}, клеток {:.0}", time / n, kinds.len(), sorts as f32 / flats as f32, cells as f32 / flats as f32);
    let show = |m: &BTreeMap<String, usize>, k: usize, all: usize| {
        let mut v: Vec<_> = m.iter().collect();
        v.sort_by_key(|q| std::cmp::Reverse(*q.1));
        v.iter().take(k).map(|q| format!("{} {:.1}%", q.0, *q.1 as f32 * 100.0 / all as f32)).collect::<Vec<_>>().join("; ")
    };
    println!("вещи: {}", show(&kinds, 60, flats));
    println!("наборов {}, разных на квартиру {:.2}, самые частые: {}", sets.len(), sets.len() as f32 / flats as f32, show(&sets, 4, flats));
    println!("дома: {}", show(&homes, 40, homes.values().sum()));
}
