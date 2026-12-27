//! Человек там, куда зомби трудно или нельзя добраться: сколько стоит шаг партии, когда вокруг собралась толпа.
//! stuck <сид> <мест> — печатает самые дорогие места.
use horde::{Task, around};
use sim::*;
use std::time::Instant;
use world::*;

const DT: f32 = 1.0 / 30.0;

fn main() {
    let a: Vec<u64> = std::env::args().skip(1).map(|v| v.parse().expect("число")).collect();
    let (seed, want) = (a.first().copied().unwrap_or(1), a.get(1).copied().unwrap_or(12) as usize);
    let base = Game::new(seed);
    // Места, где человек может стоять, но дороги туда нет, и для сравнения обычные комнаты и крыши.
    let mut r = Rng::new(seed);
    let near = |c: &Cell| (c[0] - base.c.start[0]).abs() + (c[2] - base.c.start[2]).abs() < 260;
    let cells: Vec<u32> = (0..base.nav.cells.len() as u32).filter(|&n| near(&base.nav.cells[n as usize])).collect();
    let (off, on): (Vec<u32>, Vec<u32>) = cells.into_iter().partition(|&n| !base.main(n));
    let pick = |from: &[u32], r: &mut Rng| from[r.range(0, from.len() as i32) as usize];
    let spots: Vec<(u32, &str)> = (0..want).map(|k| if k % 4 == 3 { (pick(&on, &mut r), "обычное") } else { (pick(&off, &mut r), "остров") }).collect();
    let mut rows = vec![];
    for (n, kind) in spots {
        let c = base.nav.cells[n as usize];
        let mut g = Game::new(seed);
        let goal = g.nav.snap(c).expect("место на графе");
        for k in 0..12.min(g.horde.groups.len()) {
            g.horde.order(&mut g.rng, k, Task::Go, String::new(), around(&g.nav, goal, 24, 3), None);
        }
        // Толпа уже рядом: первые стаи стоят на улице вокруг места.
        let round: Vec<u32> = (0..g.nav.cells.len() as u32).filter(|&m| g.main(m) && dist(mid(g.nav.cells[m as usize]), mid(c)) < 24.0).step_by(7).collect();
        if round.is_empty() {
            continue;
        }
        for i in 0..84.min(g.horde.bodies.len()) {
            let m = round[i * 13 % round.len()];
            g.horde.put(i, mid(g.nav.cells[m as usize]), m, 0);
        }
        let (mut all, mut chase) = (vec![], 0);
        for k in 0..900 {
            let p = &mut g.players[0];
            (p.p, p.hp, p.health) = (mid(c), 1000.0, Health::default());
            if k % 60 == 0 {
                g.sound(mid(c), Sound::Shot);
            }
            let t = Instant::now();
            g.step(DT, &[]);
            all.push(t.elapsed().as_secs_f32() * 1e3);
            chase += g.horde.hunted();
            g.events.clear();
            g.fx.clear();
        }
        let mean = all.iter().sum::<f32>() / all.len() as f32;
        all.sort_by(f32::total_cmp);
        rows.push((mean, all[all.len() * 99 / 100], all[all.len() - 1], chase / all.len(), c, kind, g.c.w.get([c[0], c[1] - 1, c[2]])));
    }
    rows.sort_by(|a, b| b.0.total_cmp(&a.0));
    println!("сид {seed}: среднее мс | 99 из 100 | худший | гонится | место");
    for (m, p, w, h, c, kind, under) in rows {
        println!("{m:.2} | {p:.2} | {w:.2} | {h} | {c:?} {kind} на {under:?}");
    }
}
