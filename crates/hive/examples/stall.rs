//! Долгие шаги партии: их видят все, кто играет по сети, как рывок и высокую задержку.
//! stall <сид> <минут> <людей> — играют боты, на каждый шаг дольше 10 мс печатается, что в нём было.
//! Сервер укладывает в 33 мс и шаг, и рассылку.
use hive::Mind;
use sim::scout::{Scout, Style};
use sim::*;
use std::time::{Duration, Instant};

const DT: f32 = 1.0 / 30.0;

fn main() {
    let a: Vec<u64> = std::env::args().skip(1).map(|v| v.parse().expect("число")).collect();
    let get = |k: usize, d: u64| a.get(k).copied().unwrap_or(d);
    let (seed, mins, people) = (get(0, 1), get(1, 20), get(2, 3) as usize);
    let rules = Rules::standard();
    let mut g = Game::start(Setup::new(seed, &rules), rules).expect("обычные настройки подходят");
    while g.players.len() < people {
        g.join().expect("в партии есть место");
    }
    let mut mind = Mind::new(&g);
    let mut bots: Vec<Scout> = (0..people).map(|k| Scout::new(if k % 2 == 0 { Style::Careful } else { Style::Bold })).collect();
    let (mut steps, mut minds) = (vec![], vec![]);
    let (mut shown, mut hunted, mut close) = (0, 0u64, 0u64);
    let mut went = vec![0.0f32; people];
    for n in 0..mins * 60 * 30 {
        // Люди не умирают: с их смертью партия кончается и мерить нечего.
        for p in &mut g.players {
            (p.hp, p.health) = (p.hp.max(60.0), Health::default());
        }
        let all: Vec<Input> = bots.iter_mut().enumerate().map(|(k, b)| b.drive(&g, k, DT)).collect();
        let was: Vec<_> = g.players.iter().map(|p| p.p).collect();
        let t = Instant::now();
        g.step(DT, &all);
        let step = t.elapsed();
        mind.tick(&mut g);
        let total = t.elapsed();
        g.fx.clear();
        for (k, w) in was.iter().enumerate() {
            went[k] += world::dist(*w, g.players[k].p);
        }
        hunted += g.horde.hunted() as u64;
        close += g.horde.bodies.iter().filter(|b| g.players.iter().any(|p| world::dist(b.p, p.p) < 160.0)).count() as u64;
        g.c.w.dirty.clear();
        if total > Duration::from_millis(10) && shown < 40 {
            shown += 1;
            println!("{:>6.1} с: шаг {:.1} мс, разум {:.1} мс, гонится {}", n as f32 * DT, ms(step), ms(total - step), g.horde.hunted());
        }
        steps.push(total);
        minds.push(total - step);
        if g.end.is_some() {
            println!("партия кончилась: {:?}", g.end);
            break;
        }
    }
    let mean = |v: &[Duration]| ms(v.iter().sum::<Duration>()) / v.len() as f64;
    let (a, m) = (mean(&steps), mean(&minds));
    let over = |n: u64| steps.iter().filter(|d| **d > Duration::from_millis(n)).count();
    let (heavy, late) = (over(10), over(33));
    steps.sort();
    minds.sort();
    let n = steps.len() as u64;
    println!("прошли, м {went:.0?}, обыскано {}, тел рядом {}, гонится в среднем {:.1}, день {}", g.opened.len(), close / n, hunted as f64 / n as f64, g.day);
    let at = |q: usize| ms(steps[(steps.len() * q / 1000).min(steps.len() - 1)]);
    println!("сид {seed}, {people} чел., шагов {}: среднее {a:.2} мс, 99% {:.1}, 99,9% {:.1}, худший {:.1}; разум {m:.2}, худший {:.1}; дольше 10 мс {heavy}, дольше 33 мс {late}", steps.len(), at(990), at(999), at(1000), ms(minds[minds.len() - 1]));
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}
