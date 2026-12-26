//! Двери: каждая стоит в проёме между двумя стенами, поперёк неё проходят, и нарисована она вдоль стены.
//! А в каждую комнату участка можно войти.
//! Другие сиды: `DOORS=1-200 cargo test --release -p citygen --test doors`.
use citygen::*;
use world::*;

fn seeds() -> Vec<u64> {
    let range = std::env::var("DOORS").unwrap_or("1-24".into());
    let (a, b) = range.split_once('-').expect("DOORS=1-24");
    (a.parse().expect("первый сид")..=b.parse().expect("последний сид")).collect()
}
/// Город занимает 75 МБ, поэтому потоков три.
fn each(f: impl Fn(u64) + Sync) {
    let all = seeds();
    std::thread::scope(|s| {
        for k in 0..3 {
            let (f, all) = (&f, &all);
            s.spawn(move || all.iter().skip(k).step_by(3).for_each(|n| f(*n)));
        }
    });
}
fn add(a: Cell, d: Cell) -> Cell {
    [a[0] + d[0], a[1] + d[1], a[2] + d[2]]
}

/// Что не так с дверью. at — её нижняя клетка.
fn fault(w: &World, at: Cell) -> Option<&'static str> {
    let b = w.get(at);
    if w.get(add(at, [0, 1, 0])) != b {
        return Some("половины разные");
    }
    // Створку держит стена или соседняя створка. Выше по бокам бывает окно, в том числе выбитое.
    let held = |d: Cell| { let b = w.get(add(at, d)); b.solid() && !b.loot() || b.door() };
    // За дверью стоят, спускаются на ступень или берутся за лестницу.
    let free = |d: Cell| (-1..=1).any(|y| { let c = add(at, [d[0], y, d[2]]); w.stand(c) || w.get(c) == B::Ladder });
    let [z1, x1, z0, x0] = TURNS;
    let fits = [(true, held(x0) && held(x1), free(z0) && free(z1)), (false, held(z0) && held(z1), free(x0) && free(x1))];
    if !fits.iter().any(|f| f.1) {
        return Some("рядом с дверью нет стены");
    }
    if !fits.iter().any(|f| f.1 && f.2) {
        return Some("дверь ведёт в стену");
    }
    let along = leaf_along_x(at, &|c| w.get(c));
    (!fits.iter().any(|f| f.1 && f.2 && f.0 == along)).then_some("дверь стоит поперёк прохода")
}

#[test]
fn doors_stand_in_their_openings() {
    let lost = std::sync::Mutex::new(vec![]);
    let look = |c: City, what: String| {
        let (mut all, mut bad) = (0, vec![]);
        for (at, b) in c.w.blocks() {
            if (b.door() || b == B::Welded) && c.w.get(add(at, [0, -1, 0])) != b {
                all += 1;
                bad.extend(fault(&c.w, at).map(|why| (at, why, c.place_at(at).map(|p| c.places[p].name.clone()))));
            }
        }
        lost.lock().unwrap().extend(bad.into_iter().map(|b| format!("{what}: {b:?}")));
        assert!(all > 1_000, "{what}: дверей {all}");
    };
    each(|seed| {
        look(City::new(seed), format!("сид {seed}"));
        if seed % 6 == 0 {
            for size in [Size::Small, Size::Large] {
                look(City::sized(seed, size), format!("{size:?}, сид {seed}"));
            }
        }
    });
    let lost = lost.into_inner().unwrap();
    assert!(lost.is_empty(), "негодных дверей {}:\n{}", lost.len(), lost[..lost.len().min(40)].join("\n"));
}

/// В участке без инструментов попадают всюду, кроме оружейной. Она под замком, и другой запертой двери внутри нет.
#[test]
fn police_rooms_open_by_hand() {
    each(|seed| {
        let c = City::new(seed);
        for p in c.places.iter().filter(|p| p.kind == Kind::Police) {
            let w = &c.w;
            let shut = |at: Cell| w.get(at) == B::SteelLocked;
            let inner = |x: i32, z: i32| x > p.r.x0 && x < p.r.x1 && z > p.r.z0 && z < p.r.z1;
            let floors = |f: i32| G + 1 + f * FLOOR;
            // Обход внутри здания: от любой клетки первого этажа ходят по полу, ступеням и дверям.
            let cells: Vec<Cell> = (0..p.floors).flat_map(|f| (p.r.x0..=p.r.x1).flat_map(move |x| (p.r.z0..=p.r.z1).map(move |z| [x, floors(f), z]))).filter(|&a| inner(a[0], a[2]) && w.stand(a) && w.get(add(a, [0, -1, 0])).floor()).collect();
            let vault: Vec<Cell> = (p.r.x0..=p.r.x1).flat_map(|x| (p.r.z0..=p.r.z1).map(move |z| [x, G + 1, z])).filter(|&a| shut(a)).collect();
            assert_eq!(vault.len(), 1, "сид {seed}, {}: железных дверей на замке {vault:?}", p.name);
            let mut seen: std::collections::HashSet<Cell> = Default::default();
            let mut best = 0;
            for &from in &cells {
                if !seen.insert(from) {
                    continue;
                }
                let (mut q, mut k) = (vec![from], 0);
                while k < q.len() {
                    let a = q[k];
                    k += 1;
                    for d in TURNS {
                        for y in [0, 1, -1] {
                            let n = add(a, [d[0], y, d[2]]);
                            if inner(n[0], n[2]) && w.stand(n) && !shut(n) && seen.insert(n) {
                                q.push(n);
                            }
                        }
                    }
                }
                best = best.max(q.iter().filter(|a| w.get(add(**a, [0, -1, 0])).floor()).count());
            }
            // Остаётся только оружейная: не больше двадцати пяти клеток.
            assert!(cells.len() - best <= 25, "сид {seed}, {} {:?}: изнутри не дойти до {} клеток из {}", p.name, p.r, cells.len() - best, cells.len());
        }
    });
}
