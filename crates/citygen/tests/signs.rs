//! Адреса и надписи (B-02): у дома табличка с его улицей и номером, у магазина вывеска, и всё висит на целой стене.
use citygen::*;
use std::collections::{HashMap, HashSet};
use world::*;

const SEEDS: [u64; 4] = [1, 4, 9, 14];
const OUT: [(i32, i32); 4] = [(0, -1), (0, 1), (-1, 0), (1, 0)];

fn cities(f: impl Fn(u64, City) + Sync) {
    std::thread::scope(|s| SEEDS.iter().for_each(|&k| { let f = &f; s.spawn(move || f(k, City::new(k))); }));
}
/// Клетки перед стеной, которые занимает надпись.
fn cells(f: Fitting, at: Cell, face: u8) -> Vec<Cell> {
    let (w, h) = match f {
        Fitting::Plate(_) => (2, 1),
        Fitting::Shop(_, w) => (w as i32, 1),
        Fitting::Title(_, w, h) => (w as i32, h as i32),
        Fitting::Scrawl(..) => (4, 2),
        _ => return vec![],
    };
    (0..w).flat_map(|k| (0..h).map(move |y| if face < 2 { [at[0] + k, at[1] + y, at[2]] } else { [at[0], at[1] + y, at[2] + k] })).collect()
}

#[test]
fn addresses_are_unique_and_grow_along_the_street() {
    cities(|seed, c| {
        let mut seen = HashSet::new();
        // У военных и у палаток госпиталя номера нет.
        for p in c.places.iter().filter(|p| p.kind != Kind::Army && !p.name.starts_with("полевой госпиталь")) {
            let (street, no) = p.address().unwrap_or_else(|| panic!("сид {seed}: нет адреса: {}", p.name));
            assert!(seen.insert((street.to_string(), no.to_string())), "сид {seed}: два дома с адресом {street} {no}");
        }
        // Соседние номера одной стороны стоят рядом: по улице идут к нужному дому, а не ищут его по всему городу.
        let mut streets: HashMap<&str, Vec<(i32, Rect)>> = HashMap::new();
        for p in &c.places {
            if let Some((s, n)) = p.address().filter(|a| a.0 != "опушка")
                && let Ok(n) = n.parse() {
                    streets.entry(s).or_default().push((n, p.r));
                }
        }
        let (mut near, mut all) = (0, 0);
        for v in streets.values_mut() {
            v.sort_by_key(|p| (p.0 % 2, p.0));
            for w in v.windows(2).filter(|w| w[1].0 == w[0].0 + 2) {
                let (a, b) = (w[0].1, w[1].1);
                let gap = (a.x0 - b.x1).max(b.x0 - a.x1).max(0) + (a.z0 - b.z1).max(b.z0 - a.z1).max(0);
                near += usize::from(gap < 45);
                all += 1;
            }
        }
        println!("сид {seed}: соседних номеров рядом {near} из {all}");
        assert!(near * 100 >= all * 65, "сид {seed}: рядом {near} из {all}");
    });
}

#[test]
fn every_house_has_a_plate_and_every_shop_a_sign() {
    cities(|seed, c| {
        let mut plates = HashSet::new();
        let (mut shops, mut titles, mut nests, mut walls) = (0, 0, 0, 0);
        let mut taken = HashSet::new();
        let mut said = HashSet::new();
        for &(f, at, face) in &c.fittings {
            let (dx, dz) = OUT[face as usize];
            for q in cells(f, at, face) {
                assert!(c.w.get(q) == B::Air && c.w.get([q[0] - dx, q[1], q[2] - dz]).solid(), "сид {seed}: {f:?} у {q:?} не на стене");
                assert!(taken.insert(q), "сид {seed}: {f:?} у {q:?} закрывает другую надпись");
            }
            match f {
                Fitting::Plate(i) => {
                    let r = c.places[i as usize].r;
                    assert!(at[0] >= r.x0 - 4 && at[0] <= r.x1 + 4 && at[2] >= r.z0 - 4 && at[2] <= r.z1 + 4, "сид {seed}: табличка не на своём доме");
                    assert!(plates.insert(i));
                }
                Fitting::Shop(..) => shops += 1,
                Fitting::Title(..) => titles += 1,
                Fitting::Scrawl(n, f) => {
                    assert!(said.insert((n, f > 0)), "сид {seed}: надпись повторилась");
                    if f > 0 { nests += 1 } else { walls += 1 }
                }
                _ => {}
            }
            if !cells(f, at, face).is_empty() {
                let t = c.words(f).unwrap_or_else(|| panic!("сид {seed}: {f:?} без текста"));
                assert!(!t.is_empty() && !t.contains(['{', '}']), "{t}");
            }
        }
        let homes: Vec<usize> = (0..c.places.len()).filter(|&i| !matches!(c.places[i].kind, Kind::Army | Kind::Yard) && !c.places[i].name.contains("опушка")).collect();
        let bare: Vec<&str> = homes.iter().filter(|i| !plates.contains(&(**i as u32))).map(|i| c.places[*i].name.as_str()).collect();
        println!("сид {seed}: домов {}, без таблички {}, магазинов {shops}, названий {titles}, о гнёздах {nests}, прочих надписей {walls}", homes.len(), bare.len());
        println!("  {}", bare.iter().take(12).copied().collect::<Vec<_>>().join("; "));
        assert!(bare.len() * 100 <= homes.len() * 3, "сид {seed}: без таблички {} из {}: {bare:?}", bare.len(), homes.len());
        assert!(shops > 10 && titles > 12 && walls > 15, "сид {seed}: {shops} {titles} {walls}");
    });
}

/// Решётки стоят только на первых этажах, парой клеток, и в доме всегда остаётся окно без решётки.
#[test]
fn bars_leave_a_way_through_a_window() {
    cities(|seed, c| {
        let bars: HashSet<Cell> = c.w.blocks().filter(|(_, b)| *b == B::Grate).map(|b| b.0).collect();
        let mut houses = HashSet::new();
        for &[x, y, z] in &bars {
            let g = c.w.level(x, z);
            assert!(y == g + 2 && bars.contains(&[x, y + 1, z]) || y == g + 3 && bars.contains(&[x, y - 1, z]), "сид {seed}: решётка у {:?}", [x, y, z]);
            houses.extend(c.place_at([x, y, z]));
        }
        println!("сид {seed}: решёток {}, домов с ними {}", bars.len() / 2, houses.len());
        assert!(bars.len() > 300, "сид {seed}: {}", bars.len());
        for i in houses {
            let r = c.places[i].r;
            let free = (r.x0 - 3..=r.x1 + 3).any(|x| (r.z0 - 3..=r.z1 + 3).any(|z| c.w.get([x, c.w.level(x, z) + 2, z]) == B::Glass));
            assert!(free, "сид {seed}: все окна за решётками: {}", c.places[i].name);
        }
    });
}
