//! Партия без сети на всю скорость: шаги, разум, сохранение посреди игры.
use crate::director::Director;
use crate::{Args, memory};
use hive::Mind;
use net::Medic;
use save::{Blocks, Meta, pack, unpack};
use sim::scout::{Scout, Style};
use sim::{Game, Input, Rules, Setup};
use std::time::{Duration, Instant};

const DT: f32 = net::DT;
const HZ: u32 = net::HZ;
/// Раз в столько секунд сохраниться и загрузиться и столько потом идти рядом.
const SAVE: u32 = 240;
const SIDE: u32 = 10;

type Eyes = Vec<(Scout, Medic)>;
fn inputs(eyes: &mut Eyes, g: &Game) -> Vec<Input> {
    eyes.iter_mut().enumerate().map(|(k, (s, m))| if g.players[k].up() { m.drive(g, k, DT).unwrap_or_else(|| s.drive(g, k, DT)) } else { Input::idle(&g.players[k]) }).collect()
}
fn bytes(g: &Game, m: &Mind) -> Vec<u8> {
    let blocks = Blocks::from([("hive".to_string(), m.store())]);
    pack(g, &Meta::new(g, "", 0), &blocks).expect("партия сохраняется")
}
fn load(b: &[u8]) -> (Game, Mind) {
    let (g, _, blocks) = unpack(b, Rules::standard()).expect("партия загружается");
    let m = Mind::restore(&g, None, &blocks["hive"]).expect("память улья подходит");
    (g, m)
}

fn play(seed: u64, a: &Args) -> u32 {
    let r = Rules::standard();
    let mut g = Game::start(Setup::new(seed, &r), r).expect("настройки подходят");
    g.join().expect("место есть");
    let mut mind = Mind::new(&g);
    let mut eyes: Eyes = [Style::Careful, Style::Bold].map(|s| (Scout::new(s), Medic::default())).into();
    let (mut director, mut bad) = (Director::default(), 0);
    // Самые долгие шаги: время, шаг игры, ход разума, спали ли все.
    let mut slow: Vec<(Duration, f32, Duration, Duration, bool)> = vec![];
    let (mut spent, mut heavy, mut late, mut saving, mut size, mut steps) = (Duration::ZERO, 0, 0, Duration::ZERO, 0, 0);
    // Загруженная копия, сколько шагов ей ещё идти рядом.
    let mut twin: Option<(Game, Mind, Director, u32)> = None;
    let total = (a.mins * 60.0) as u32 * HZ;
    for n in 1..=total {
        let i = inputs(&mut eyes, &g);
        let sleeping = g.all_asleep();
        let t0 = Instant::now();
        g.step(DT, &i);
        let t1 = Instant::now();
        mind.tick(&mut g);
        let (step, think) = (t1 - t0, t1.elapsed());
        steps += 1;
        spent += step + think;
        heavy += (step + think > Duration::from_millis(10)) as u32;
        late += (step + think > Duration::from_millis(33)) as u32;
        slow.push((step + think, g.time, step, think, sleeping));
        if slow.len() > 2000 {
            slow.sort_by_key(|s| std::cmp::Reverse(s.0));
            slow.truncate(8);
        }
        if !a.plain {
            director.step(&mut g);
        }
        if let Some((l, m, d, left)) = &mut twin {
            l.step(DT, &i);
            m.tick(l);
            if !a.plain {
                d.step(l);
            }
            if l.fx != g.fx {
                println!("сид {seed}: РАЗОШЛИСЬ после загрузки, секунда {:.1}", g.time);
                (bad, *left) = (bad + 1, 0);
            } else {
                *left -= 1;
                if *left == 0 && bytes(l, m) != bytes(&g, &mind) {
                    println!("сид {seed}: через {SIDE} с после загрузки состояние другое, секунда {:.1}", g.time);
                    bad += 1;
                }
            }
            l.fx.clear();
            if *left == 0 {
                twin = None;
            }
        }
        g.fx.clear();
        g.c.w.dirty.clear();
        if g.end.is_some() {
            println!("сид {seed}: партия кончилась на {:.0} с: {:?}", g.time, g.players[0].health.cause);
            break;
        }
        if n % (SAVE * HZ) == 0 && !a.calm {
            let t = Instant::now();
            let file = bytes(&g, &mind);
            (saving, size) = (saving.max(t.elapsed()), file.len());
            let kb = |b: Vec<u8>| b.len() / 1024;
            let t = Instant::now();
            let flows = g.horde.flows(&g.c.w, &g.nav);
            let ways = t.elapsed();
            println!("сид {seed}: файл {} КБ: дороги стай {} за {:.0} мс (стай {}), улей {}, разум {}", kb(file.clone()), kb(postcard::to_stdvec(&flows).expect("запись в память")), ways.as_secs_f32() * 1e3, flows.iter().flatten().count(), kb(postcard::to_stdvec(&g.horde).expect("запись в память")), kb(mind.store()));
            let (l, m) = load(&file);
            if bytes(&l, &m) != file {
                println!("сид {seed}: повторная запись загруженной партии другая, секунда {:.1}", g.time);
                bad += 1;
            }
            twin = Some((l, m, director.clone(), SIDE * HZ));
        }
        if n % (300 * HZ) == 0 {
            let alive = g.horde.bodies.iter().filter(|b| b.alive()).count();
            println!("сид {seed}: {:4.0} с, день {} {:04.1} ч, тел {alive} из {}, блоков {}, вещей на земле {}, {:?}, дорог стай {}, память {:.0} МБ", g.time, g.day, g.clock, g.horde.bodies.len(), g.c.w.edits.len(), g.drops.len(), director.score, g.horde.flows(&g.c.w, &g.nav).iter().flatten().count(), memory());
        }
    }
    slow.sort_by_key(|s| std::cmp::Reverse(s.0));
    println!("сид {seed}: ИТОГ {:.1} мин, шаг в среднем {:.2} мс, дольше 10 мс {heavy}, дольше 33 мс {late}, запись до {:.0} мс, файл {} КБ, {:?}, ошибок {bad}", g.time / 60.0, spent.as_secs_f32() * 1e3 / steps as f32, saving.as_secs_f32() * 1e3, size / 1024, director.score);
    for (all, at, step, think, sleeping) in slow.iter().take(6) {
        println!("    {:.1} мс на {at:.1} с: шаг {:.1}, разум {:.1}{}", all.as_secs_f32() * 1e3, step.as_secs_f32() * 1e3, think.as_secs_f32() * 1e3, if *sleeping { ", все спят" } else { "" });
    }
    bad
}

pub fn run(a: &Args) -> u32 {
    std::thread::scope(|s| {
        let all: Vec<_> = (a.seed..a.seed + a.count).map(|seed| s.spawn(move || play(seed, a))).collect();
        all.into_iter().map(|t| t.join().unwrap_or(1)).sum()
    })
}
