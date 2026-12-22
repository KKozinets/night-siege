//! Повтор записанной партии: совпала ли она с записью и чем кончилась.
//! replay <файл> [секунда] — если указана секунда партии, дойти до неё и показать людей и тела рядом.
use save::{Replay, Verdict};
use sim::{Rules, span};
use world::dist;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let Some(path) = a.get(1) else {
        eprintln!("replay <файл записи> [секунда партии]");
        std::process::exit(2);
    };
    let stop = a.get(2).map(|s| s.parse::<f64>().expect("секунда должна быть числом"));
    let data = std::fs::read(path).expect("файл записи читается");
    let mut r = Replay::open(data, Rules::standard()).unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(1);
    });
    let end = loop {
        if let Some(v) = r.step() {
            break v;
        }
        if stop.is_some_and(|s| r.game.lived >= s) {
            show(&r);
            return;
        }
    };
    show(&r);
    match end {
        Verdict::Same => println!("СОВПАЛО: состояние в конце то же до бита"),
        Verdict::Cut => println!("ЗАПИСЬ ОБРЫВАЕТСЯ, до обрыва всё совпало"),
        Verdict::Differs { step, lived } => {
            println!("РАЗОШЛОСЬ не позже шага {step} ({})", span(lived));
            std::process::exit(1);
        }
    }
}

fn show(r: &Replay) {
    let g = &r.game;
    println!("шаг {}, {}, день {}, {:05.2} ч, конец {:?}", r.steps, span(g.lived), g.day, g.clock, g.end);
    println!("СВЕРКА {:016x}", g.digest());
    for (k, p) in g.players.iter().enumerate() {
        println!("человек {}: {:?}, hp {:.0}, еда {:.0}, вода {:.0}, гонится тел {}", k + 1, p.p, p.hp, p.food, p.water, g.horde.hunting(k));
        for b in g.horde.bodies.iter().filter(|b| b.alive() && dist(b.p, p.p) < 12.0) {
            println!("  тело стаи {} в {:.1}: {:?}, hp {:.0}", b.group + 1, dist(b.p, p.p), b.mode, b.hp);
        }
    }
}
