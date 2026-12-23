use hive::Mind;
use sim::scout::*;
use sim::*;
use std::sync::atomic::*;
use world::*;
fn main() {
    let a: Vec<u64> = std::env::args().skip(1).filter_map(|v| v.parse().ok()).collect();
    let next = AtomicU64::new(a[0]);
    let ok = AtomicU64::new(0);
    std::thread::scope(|s| for _ in 0..4 { s.spawn(|| loop {
        let n = next.fetch_add(1, Ordering::Relaxed);
        if n >= a[0] + a[1] { return }
        ok.fetch_add(one(n, a[2]) as u64, Ordering::Relaxed);
    }); });
    println!("дошли {} из {}", ok.load(Ordering::Relaxed), a[1]);
}
fn one(seed: u64, bold: u64) -> bool {
        let r = Rules::standard();
        let mut g = Game::start(Setup::new(seed, &r), r).unwrap();
        let mut mind = Mind::new(&g);
        let mut b = Scout::new(if bold == 1 { Style::Bold } else { Style::Careful });
        let at = g.c.boxes.iter().find(|b| b.1 == citygen::Kind::Army && b.0[1] == G + 1 && g.c.w.get(b.0) == B::Crate).unwrap().0;
        let at = [at[0] as f32 + 0.5, at[1] as f32 + 0.5, at[2] as f32 + 0.5];
        let far = dist(g.players[0].p, at);
        let t0 = std::time::Instant::now();
        let mut n = 0;
        let mut plan = String::new();
        while g.end.is_none() && g.time < 2400.0 && !(b.there() && dist(g.players[0].p, at) < 5.0) {
            b.send(Some(Errand { at, reach: 2.6, how: How::Stay, hot: false }));
            if g.players[0].up() { plan = b.plan(); }
            let i = b.drive(&g, 0, 0.05);
            g.step(0.05, &[i]);
            mind.tick(&mut g);
            g.fx.clear();
            n += 1;
            if n % 400 == 0 && std::env::args().count() > 4 { let p = &g.players[0]; println!("  {:.0}: {:?} hp {:.0} w {:.0} f {:.0} t {:.0} st {:.0} hunted {} {} lost {}", g.time, cell(p.p), p.hp, p.water, p.food, p.tired, p.stamina, g.horde.hunted(), b.plan(), b.lost); }
        }
        let p = &g.players[0];
        println!("сид {seed}: {far:.0} клеток, {:?} на {:.0} с, дошёл {}, осталось {:.0}, hp {:.0}, убил {}, {plan}, {:?}", p.health.cause, g.time, b.there(), dist(p.p, at), p.hp, p.kills, t0.elapsed());
        g.end.is_none() && b.there()
}
