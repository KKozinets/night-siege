//! Охота без графики: выживший-программа против улья.
//! run <seed> <минут> <claude|qwen|none> <ускорение> <hold|escape>
//! hold — продержаться как можно дольше (обычная партия), escape — режим «Побег».
use hive::*;
use sim::bot::{Bot, Drive};
use sim::*;
use std::time::*;
use world::*;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let arg = |i: usize, d: &str| a.get(i).cloned().unwrap_or(d.into());
    let num = |i: usize, d: &str| arg(i, d).parse::<f32>().unwrap_or_else(|_| panic!("аргумент {i} должен быть числом"));
    let seed = arg(1, "1").parse().expect("сид должен быть целым числом");
    let (mins, who, fast) = (num(2, "20"), arg(3, "none"), num(4, "1"));
    let rules = Rules::standard();
    let escape = match arg(5, "hold").as_str() {
        "hold" => false,
        "escape" => true,
        m => panic!("режим {m} неизвестен: hold или escape"),
    };
    let mut g = Game::start(Setup { escape, ..Setup::new(seed, &rules) }, rules).expect("обычные настройки подходят");
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../hive");
    let mut mind = match who.as_str() {
        "claude" => Some(Mind::new(Link::files(dir), &g)),
        "qwen" => Some(Mind::new(Link::Qwen(vec![8099, 8003]), &g)),
        _ => None,
    };
    let mut bot = Bot::new();
    let (mut spent, mut worst, mut steps) = (Duration::ZERO, Duration::ZERO, 0u32);
    let (mut spotted, mut was) = (0, false);
    let t0 = Instant::now();
    let dt = 1.0 / 30.0;
    let mut shown = String::new();
    println!("старт {}", spot(&g, g.c.start));
    if escape {
        println!("машина {}, ключи в здании {} этаж {}", spot(&g, g.c.car), g.key_at.0 + 1, g.key_at.1);
    }
    while g.time < mins * 60.0 && g.end.is_none() {
        let i = match bot.drive(&g, 0, dt) {
            Drive::Step(i) => i,
            Drive::Lift(i) => {
                println!("[{:4.0} с] бот вне путей {:?}", g.time, g.players[0].p);
                g.players[0].p[1] += 1.0;
                g.step(dt, &[i]);
                continue;
            }
            Drive::Skip => continue,
        };
        let t = Instant::now();
        g.step(dt, &[i]);
        if let Some(m) = &mut mind {
            m.tick(&mut g);
            if !m.thought.is_empty() && m.thought != shown {
                shown = m.thought.clone();
                println!("[{:4.0} с] УЛЕЙ думал {:.0} с: {}\n      приказы: {}\n      голос: {}", g.time, m.took, m.thought, m.orders.join("; "), m.voice.take().unwrap_or_default());
            }
        } else {
            for e in std::mem::take(&mut g.events) {
                println!("[{:4.0} с] {e:?}", g.time);
            }
        }
        let e = t.elapsed();
        spent += e;
        worst = worst.max(e);
        steps += 1;
        let me = &g.players[0];
        if (g.horde.hunted() > 0) != was {
            was = !was;
            let at = spot(&g, cell(me.p));
            if was {
                spotted += 1;
                println!("[{:4.0} с] ПОГОНЯ {at}  hp {:.0}", g.time, me.hp);
            } else {
                println!("[{:4.0} с] оторвался {at}  hp {:.0}", g.time, me.hp);
            }
        }
        g.fx.clear();
        while let Some((t, s)) = g.players[0].log.pop_front() {
            println!("[{t:4.0} с] · {s}");
        }
        if mind.is_some() {
            let due = g.time / fast;
            let now = t0.elapsed().as_secs_f32();
            if due > now {
                std::thread::sleep(Duration::from_secs_f32(due - now));
            }
        }
    }
    let me = &g.players[0];
    println!("ПРОДЕРЖАЛСЯ {}, день {}, обыскано ящиков {}", span(g.lived), g.day, g.opened.len());
    println!("СВЕРКА {:016x}", g.digest());
    println!("ИТОГ {:?} за {:.0} с, hp {:.0}, еда {:.0}, вода {:.0}, детали {:?}, погонь {spotted}, убито {}, шаг в среднем {:?}, худший {:?}", g.end, g.time, me.hp, me.food, me.water, g.parts, g.kills(), spent / steps.max(1), worst);
}
