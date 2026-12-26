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
    /// Встроенный разум в полной силе гоняет все стаи по городу.
    Mind,
    /// Все стаи идут к человеку на улице и нападают.
    Siege,
    /// Четверо в разных концах города, за каждым гонится четверть улья, разум в полной силе.
    Four,
    /// То же, а в соседнем доме трижды в секунду топают и раз в секунду стреляют: звук расходится по комнатам.
    Noise,
}

fn main() {
    let mut sizes: Vec<usize> = std::env::args().skip(1).map(|v| v.parse().expect("число тел")).collect();
    if sizes.is_empty() {
        sizes = vec![448, 1000, 2000];
    }
    println!("тел | сцена | кадр в среднем, мс | 99 из 100 не дольше | худший | из них разум: в среднем, худший | гонится тел | маршруты, МБ");
    for n in sizes {
        for (scene, name) in [(Scene::Quiet, "тишина"), (Scene::Mind, "разум"), (Scene::Siege, "осада"), (Scene::Noise, "осада и шум в доме"), (Scene::Four, "четверо")] {
            let (mut all, mut mind, hunted, routes) = play(n, scene);
            let ms = |d: Duration| d.as_secs_f64() * 1000.0;
            let mean = |v: &[Duration]| ms(v.iter().sum::<Duration>()) / v.len() as f64;
            let (a, m) = (mean(&all), mean(&mind));
            all.sort();
            mind.sort();
            println!("{n} | {name} | {a:.2} | {:.2} | {:.2} | {m:.2}, {:.2} | {hunted} | {:.0}", ms(all[all.len() * 99 / 100]), ms(all[all.len() - 1]), ms(mind[mind.len() - 1]), routes as f64 / 1e6);
        }
    }
}

/// Минута партии: время каждого кадра, время разума в нём, сколько тел в среднем гналось за людьми и сколько памяти самое большее заняли маршруты.
fn play(bodies: usize, scene: Scene) -> (Vec<Duration>, Vec<Duration>, usize, usize) {
    let mut rules = Rules::standard();
    rules.modes.density.max = 100.0;
    let density = bodies.div_ceil(PER) as f32 / horde::GROUPS as f32;
    // Спящих всегда столько, сколько просит Z-01.
    rules.horde.sleep.bodies = (8000.0 / density).ceil() as usize;
    let mut g = Game::start(Setup { density, ..Setup::new(1, &rules) }, rules).expect("настройки подходят");
    let street = around(&g.nav, g.nav.snap(cell(g.players[0].p)).expect("старт стоит на земле"), 3000, 1).into_iter().find(|&n| g.nav.cells[n as usize][1] == G + 1 && g.c.place_at(g.nav.cells[n as usize]).is_none()).expect("рядом есть улица");
    let mut at = vec![if matches!(scene, Scene::Siege | Scene::Noise) { mid(g.nav.cells[street as usize]) } else { [12.5, 40.0, 12.5] }];
    if scene == Scene::Four {
        // Улицы в четырёх углах города.
        let quarter = |x: i32, z: i32| {
            let n = (0..60).find_map(|d| g.nav.at([x + d, G + 1, z]).filter(|&n| g.main(n) && g.c.place_at(g.nav.cells[n as usize]).is_none())).expect("в четверти есть улица");
            mid(g.nav.cells[n as usize])
        };
        at = [(330, 330), (640, 330), (330, 640), (640, 640)].map(|(x, z)| quarter(x, z)).to_vec();
        while g.players.len() < at.len() {
            g.join().expect("место в партии есть");
        }
    }
    if matches!(scene, Scene::Siege | Scene::Noise | Scene::Four) {
        for k in 0..g.horde.groups.len() {
            let n = g.nav.snap(cell(at[k % at.len()])).expect("человек стоит на земле");
            g.horde.order(&mut g.rng, k, Task::Go, String::new(), around(&g.nav, n, 24, 3), None);
        }
    }
    if matches!(scene, Scene::Mind | Scene::Four) {
        // День, с которого разум командует наибольшей долей стай.
        g.day = g.rules.horde.minds.len() as u32;
    }
    let mut mind = matches!(scene, Scene::Mind | Scene::Four).then(|| Mind::new(&g));
    let (mut all, mut thought, mut hunted, mut routes) = (vec![], vec![], 0, 0);
    let gather = if matches!(scene, Scene::Siege | Scene::Noise | Scene::Four) { GATHER } else { 0 };
    // Комната на верхнем этаже ближайшего многоэтажного дома.
    let room = (0..g.nav.cells.len()).map(|n| g.nav.cells[n]).filter(|&c| c[1] == G + 1 + 2 * FLOOR && g.roofed(c) && g.c.w.get(c) == B::Air).map(mid).min_by(|a, b| dist(*a, at[0]).total_cmp(&dist(*b, at[0]))).expect("рядом есть дом");
    for k in 0..gather + 1800 {
        // Люди стоят под ударами и не умирают: с их смертью партия кончается и мерить нечего.
        for (p, at) in g.players.iter_mut().zip(&at) {
            (p.p, p.hp, p.health) = (*at, 1000.0, Health::default());
        }
        let t = Instant::now();
        if scene == Scene::Noise && k % 10 == 0 {
            g.sound(room, if k % 30 == 0 { Sound::Shot } else { Sound::Stomp });
        }
        g.step(DT, &[]);
        let a = t.elapsed();
        if let Some(m) = &mut mind {
            m.tick(&mut g);
        }
        if k % 30 == 0 {
            routes = routes.max(g.horde.routes());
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
    (all, thought, mean, routes)
}
