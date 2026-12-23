//! Не застревает ли человек-программа: seek <первый сид> <сколько> <секунд>. Пишет места, где он минуту простоял без толку.
use sim::scout::{Scout, Style};
use sim::*;
fn main() {
    let a: Vec<u64> = std::env::args().skip(1).map(|v| v.parse().expect("число")).collect();
    let rules = Rules::standard();
    let next = std::sync::atomic::AtomicU64::new(a[0]);
    std::thread::scope(|s| {
        for _ in 0..6 {
            s.spawn(|| loop {
                let seed = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if seed >= a[0] + a[1] {
                    return;
                }
                let mut g = Game::start(Setup { density: 0.25, ..Setup::new(seed, &rules) }, rules.clone()).expect("город");
                let mut bot = Scout::new(if seed.is_multiple_of(2) { Style::Bold } else { Style::Careful });
                let mut was = (g.players[0].p, 0, 0.0, false);
                while g.time < a[2] as f32 && g.end.is_none() {
                    let i = bot.drive(&g, 0, 0.05);
                    g.step(0.05, &[i]);
                    g.fx.clear();
                    g.events.clear();
                    let me = &g.players[0];
                    if world::dist(me.p, was.0) > 1.5 || g.opened.len() != was.1 || me.asleep.is_some() {
                        was = (me.p, g.opened.len(), g.time, false);
                    } else if g.time - was.2 > 60.0 && !was.3 {
                        was.3 = true;
                        println!("сид {seed} {:.0} с {:?} {} ввод go {:?} hold {} press {} attack {} crouch {} item {:?}, дело {:?}, цель {:?}, рядом {:?}", g.time, me.p, bot.plan(), i.go, i.hold, i.press, i.attack, i.crouch, i.item, me.act, g.target(0), g.horde.bodies.iter().filter(|b| b.alive() && world::dist(b.p, me.p) < 9.0).map(|b| (b.p, b.mode)).collect::<Vec<_>>());
                    }
                }
                println!("сид {seed}: {:.0} с, ящиков {}", g.time, g.opened.len());
            });
        }
    });
}
