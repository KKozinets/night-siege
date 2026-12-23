//! Сколько стоит кадр улья при разном числе тел (D1, Z-01).
//! bench <тел> <тел> ... — без аргументов 448, 1000 и 2000.
use hive::Mind;
use horde::{PER, Task, around};
use sim::*;
use std::time::{Duration, Instant};
use world::*;

const DT: f32 = 1.0 / 30.0;
/// Столько шагов стаи сходятся к человеку до начала замера осады: по дороге они почти ничего не стоят.
const GATHER: usize = 3600;

#[derive(Clone, Copy, PartialEq)]
enum Scene {
    /// Стаи стоят без приказов, человек далеко.
    Quiet,
    /// Встроенный разум гоняет стаи по городу.
    Mind,
    /// Все стаи идут к человеку на улице и нападают.
    Siege,
    /// То же, а в соседнем доме трижды в секунду топают и раз в секунду стреляют: звук расходится по комнатам.
    Noise,
}

fn main() {
    let mut sizes: Vec<usize> = std::env::args().skip(1).map(|v| v.parse().expect("число тел")).collect();
    if sizes.is_empty() {
        sizes = vec![448, 1000, 2000];
    }
    println!("тел | сцена | кадр в среднем, мс | 99 из 100 не дольше | худший | из них разум: в среднем, худший | гонится тел");
    for n in sizes {
        for (scene, name) in [(Scene::Quiet, "тишина"), (Scene::Mind, "разум"), (Scene::Siege, "осада"), (Scene::Noise, "осада и шум в доме")] {
            let (mut all, mut mind, hunted) = play(n, scene);
            let ms = |d: Duration| d.as_secs_f64() * 1000.0;
            let mean = |v: &[Duration]| ms(v.iter().sum::<Duration>()) / v.len() as f64;
            let (a, m) = (mean(&all), mean(&mind));
            all.sort();
            mind.sort();
            println!("{n} | {name} | {a:.2} | {:.2} | {:.2} | {m:.2}, {:.2} | {hunted}", ms(all[all.len() * 99 / 100]), ms(all[all.len() - 1]), ms(mind[mind.len() - 1]));
        }
    }
}

/// На сколько клетка выше улицы.
fn high(w: &World, c: Cell) -> i32 {
    c[1] - w.level(c[0], c[2])
}

/// Минута партии: время каждого кадра, время разума в нём и сколько тел в среднем гналось за человеком.
fn play(bodies: usize, scene: Scene) -> (Vec<Duration>, Vec<Duration>, usize) {
    let mut rules = Rules::standard();
    rules.modes.density.max = 100.0;
    let density = bodies.div_ceil(PER) as f32 / horde::GROUPS as f32;
    let mut g = Game::start(Setup { density, ..Setup::new(1, &rules) }, rules).expect("настройки подходят");
    let street = around(&g.nav, g.nav.snap(cell(g.players[0].p)).expect("старт стоит на земле"), 3000, 1).into_iter().find(|&n| high(&g.c.w, g.nav.cells[n as usize]) == 1 && g.c.place_at(g.nav.cells[n as usize]).is_none()).expect("рядом есть улица");
    let siege = matches!(scene, Scene::Siege | Scene::Noise);
    let at = if siege { mid(g.nav.cells[street as usize]) } else { [12.5, 40.0, 12.5] };
    if siege {
        for k in 0..g.horde.groups.len() {
            g.horde.order(&mut g.rng, k, Task::Go, String::new(), around(&g.nav, street, 24, 3), None);
        }
    }
    let mut mind = (scene == Scene::Mind).then(|| Mind::new(&g));
    // Комната на верхнем этаже ближайшего многоэтажного дома.
    let room = (0..g.nav.cells.len()).map(|n| g.nav.cells[n]).filter(|&c| high(&g.c.w, c) == 1 + 2 * FLOOR && g.roofed(c) && g.c.w.get(c) == B::Air).map(mid).min_by(|a, b| dist(*a, at).total_cmp(&dist(*b, at))).expect("рядом есть дом");
    let (mut all, mut thought, mut hunted) = (vec![], vec![], 0);
    let gather = if siege { GATHER } else { 0 };
    for k in 0..gather + 1800 {
        g.players[0].p = at;
        // Человек стоит под ударами и не умирает: с его смертью партия кончается и мерить нечего.
        g.players[0].hp = 1000.0;
        g.players[0].health = Health::default();
        let t = Instant::now();
        if scene == Scene::Noise && k % 10 == 0 {
            g.sound(room, if k % 30 == 0 { Sound::Shot } else { Sound::Stomp });
        }
        g.step(DT, &[]);
        let a = t.elapsed();
        if let Some(m) = &mut mind {
            m.tick(&mut g);
        }
        g.events.clear();
        g.fx.clear();
        if k < gather {
            continue;
        }
        hunted += g.horde.hunted();
        all.push(t.elapsed());
        thought.push(t.elapsed() - a);
    }
    assert!(g.end.is_none(), "партия кончилась посреди замера: {:?}", g.end);
    let mean = hunted / all.len();
    (all, thought, mean)
}
