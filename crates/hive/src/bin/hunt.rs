//! Как улей берёт дом. Человека видели у входа, он спрятался на верхнем этаже и сидит тихо.
//! hunt <первый сид> <сколько сидов> <секунд> <потоков>. По каждому возрасту партии: какую долю выходов закрыли,
//! сколько тел было внутри и вокруг, через сколько нашли.
use hive::Mind;
use horde::Event;
use sim::*;
use world::*;

const DT: f32 = 0.05;
const DAY: f32 = 24.0 * HOUR;

struct Hunt {
    /// Наибольшая доля выходов, закрытых одновременно, и когда у дома стало четыре тела.
    shut: f32,
    ring: Option<f32>,
    /// Когда первое тело вошло, сколько их было внутри и вокруг самое большее.
    inside: Option<f32>,
    most: [usize; 2],
    /// Какую долю комнатных клеток дома тела прошли вплотную.
    seen: f32,
    found: Option<f32>,
}

fn play(seed: u64, day: f32, secs: f32) -> Option<Hunt> {
    let mut g = Game::new(seed);
    g.lived = (day * DAY) as f64 as _;
    let mut m = Mind::new(&g);
    // Дом в несколько этажей, где сейчас никого, но стаи живут в округе.
    let near = |i: usize, far: f32| g.horde.bodies.iter().filter(|b| m.know.sites[i].gap(b.p) < far).count();
    let house = (0..m.know.sites.len()).filter(|&i| (2..=9).contains(&m.know.sites[i].floors) && near(i, 1.0) == 0 && near(i, 130.0) >= 12).min_by_key(|&i| (i * 7919 + seed as usize * 31) % 1009)?;
    let r = m.know.sites[house].r;
    let floors = m.know.sites[house].floors;
    let rooms: Vec<u32> = (0..g.nav.cells.len() as u32)
        .filter(|&n| {
            let c = g.nav.cells[n as usize];
            r.has(c[0], c[2]) && c[1] > G && c[1] <= G + 1 + (floors - 1) * FLOOR && g.main(n) && g.c.w.get(c) == B::Air && g.roofed(c)
        })
        .collect();
    // Прячется в углу: рядом меньше всего свободных клеток.
    let top: Vec<u32> = rooms.iter().copied().filter(|&n| g.nav.cells[n as usize][1] == G + 1 + FLOOR).collect();
    let hide = *top.iter().min_by_key(|&&n| (g.nav.near[n as usize].iter().filter(|m| **m != NONE).count(), (n as usize * 7919) % 1009))?;
    let mut doors: Vec<(Cell, (i32, i32))> = (r.x0..=r.x1).flat_map(|x| [([x, G + 1, r.z0], (0, -1)), ([x, G + 1, r.z1], (0, 1))]).collect();
    doors.extend((r.z0..=r.z1).flat_map(|z| [([r.x0, G + 1, z], (-1, 0)), ([r.x1, G + 1, z], (1, 0))]));
    doors.retain(|e| matches!(g.c.w.get(e.0), B::Door | B::DoorOpen | B::Locked | B::Boards));
    let gate = doors.first()?.0;
    g.players[0].p = mid(g.nav.cells[hide as usize]);
    g.players[0].asleep = None;
    let mut h = Hunt { shut: 0.0, ring: None, inside: None, most: [0; 2], seen: 0.0, found: None };
    let mut trod = vec![false; rooms.len()];
    let calm = Input { crouch: true, ..Input::idle(&g.players[0]) };
    // Партия только началась: улей осматривается, потом человека видят у входа.
    for _ in 0..200 {
        g.step(DT, &[calm]);
        m.tick(&mut g);
    }
    let from = g.time;
    g.events.push(Event::Sight { who: 0, g: 0, at: gate, slime: false, gun: false });
    while g.time - from < secs && g.end.is_none() {
        m.tick(&mut g);
        g.step(DT, &[calm]);
        g.fx.clear();
        let t = g.time - from;
        if (t / DT) as i32 % 10 != 0 {
            continue;
        }
        let on: Vec<V3> = g.horde.bodies.iter().filter(|b| b.alive()).map(|b| b.p).collect();
        let shut = doors.iter().filter(|(c, d)| on.iter().any(|p| dist(*p, mid([c[0] + d.0 * 2, c[1], c[2] + d.1 * 2])) < 5.0)).count();
        h.shut = h.shut.max(shut as f32 / doors.len() as f32);
        let deep = on.iter().filter(|p| r.has(p[0] as i32, p[2] as i32)).count();
        let round = on.iter().filter(|p| m.know.sites[house].gap(**p) < 8.0).count() - deep;
        h.most = [h.most[0].max(deep), h.most[1].max(round)];
        if round >= 4 && h.ring.is_none() { h.ring = Some(t); }
        if deep > 0 && h.inside.is_none() { h.inside = Some(t); }
        for (n, s) in rooms.iter().zip(&mut trod) {
            *s |= on.iter().any(|p| dist(*p, mid(g.nav.cells[*n as usize])) < 3.0);
        }
        if g.horde.hunting(0) > 0 {
            h.found = Some(t);
            break;
        }
    }
    h.seen = trod.iter().filter(|t| **t).count() as f32 / rooms.len() as f32;
    Some(h)
}

fn main() {
    let a: Vec<u64> = std::env::args().skip(1).map(|v| v.parse().expect("все аргументы — целые числа")).collect();
    let arg = |i: usize, d: u64| a.get(i).copied().unwrap_or(d);
    let (from, count, secs, threads) = (arg(0, 1), arg(1, 16), arg(2, 300) as f32, arg(3, 2).max(1));
    for day in [0.3, 1.0, 2.0, 4.0, 8.0] {
        let rows: Vec<Hunt> = std::thread::scope(|s| {
            let jobs: Vec<_> = (0..threads).map(|k| s.spawn(move || (from + k..from + count).step_by(threads as usize).filter_map(|n| play(n, day, secs)).collect::<Vec<_>>())).collect();
            jobs.into_iter().flat_map(|j| j.join().expect("поток не падал")).collect()
        });
        let n = rows.len() as f32;
        let mean = |f: &dyn Fn(&Hunt) -> f32| rows.iter().map(f).sum::<f32>() / n;
        let when = |f: &dyn Fn(&Hunt) -> Option<f32>| {
            let mut v: Vec<f32> = rows.iter().filter_map(f).collect();
            v.sort_by(f32::total_cmp);
            format!("{:.0}% (обычно за {:.0} с)", v.len() as f32 / n * 100.0, v.get(v.len() / 2).copied().unwrap_or(f32::NAN))
        };
        println!("сутки {day}: домов {n}, выходов закрыто {:.0}%, кольцо {}, вошли {}, внутри до {:.1}, вокруг до {:.1}, осмотрено {:.0}%, нашли {}",
            mean(&|h| h.shut) * 100.0, when(&|h| h.ring), when(&|h| h.inside), mean(&|h| h.most[0] as f32), mean(&|h| h.most[1] as f32), mean(&|h| h.seen) * 100.0, when(&|h| h.found));
    }
}
