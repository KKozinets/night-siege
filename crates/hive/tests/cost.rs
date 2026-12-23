//! Сколько стоит один приказ: на телефоне разум не должен дёргать кадр.
use hive::*;
use sim::Game;
use std::time::Instant;

#[test]
#[ignore = "замер, а не проверка"]
fn orders_are_cheap() {
    let mut g = Game::new(3);
    let packs: Vec<usize> = (0..g.horde.groups.len()).filter(|&k| !g.horde.groups[k].lair).collect();
    for act in [Act::Search, Act::Surround, Act::Trap, Act::Ambush, Act::Guard, Act::Go] {
        let (mut all, mut bad) = (vec![], 0);
        for p in (0..g.c.places.len()).step_by(5) {
            let t = Instant::now();
            bad += usize::from(command(&mut g, &hive::Order::new(packs[p % packs.len()], act, (p + 1).to_string())).is_err());
            all.push(t.elapsed());
        }
        all.sort();
        println!("{act:?}: обычно {:?}, 9 из 10 до {:?}, худший {:?}, не принято {bad} из {}", all[all.len() / 2], all[all.len() * 9 / 10], all[all.len() - 1], all.len());
    }
    let mut m = Mind::new(&g);
    g.day = 6;
    let t = Instant::now();
    m.tick(&mut g);
    println!("первая мысль {:?}, приказов {}", t.elapsed(), m.orders.len());
}
