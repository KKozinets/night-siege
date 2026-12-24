//! Спящие в домах (Z-01) и упрощённый расчёт вдали от людей (T-04): игрок не должен заметить ни того, ни другого.
use sim::*;
use world::*;

const DT: f32 = 1.0 / 30.0;
/// Дальше этого игрок тел не видит: `net::SIGHT` и запас.
const SIGHT: f32 = 160.0;

fn sleeping(g: &Game) -> usize {
    g.horde.sleepers.len() + g.horde.bodies.iter().filter(|b| b.asleep).count()
}
/// Партия, где спит столько тел.
fn city(seed: u64, bodies: usize) -> Game {
    let mut rules = Rules::standard();
    rules.horde.sleep.bodies = bodies;
    Game::start(Setup::new(seed, &rules), rules).expect("настройки подходят")
}
fn tick(g: &mut Game, i: Input) {
    g.step(DT, &[i]);
    g.players[0].hp = 100.0;
    g.players[0].health = Health::default();
    g.events.clear();
    g.fx.clear();
}

/// Спят в домах, куда можно дойти, не у начала партии и не там, где живут стаи больниц и участков. Больше 8000 не бывает.
#[test]
fn sleepers_are_in_houses() {
    for seed in 1..=3 {
        let g = city(seed, 8000);
        println!("сид {seed}: спит {}", sleeping(&g));
        assert!(sleeping(&g) > 7000, "сид {seed}: спит {}", sleeping(&g));
        let start = mid(g.c.start);
        for s in &g.horde.sleepers {
            let c = g.nav.cells[s.node as usize];
            let p = g.c.place_at(c).map(|p| g.c.places[p].name.clone());
            assert!(g.main(s.node) && dist(mid(c), start) >= 40.0, "сид {seed}: {c:?}");
            assert!(p.as_ref().is_some_and(|p| !p.starts_with("больница") && !p.starts_with("полиция")), "сид {seed}: {c:?}, {p:?}");
        }
    }
    let mut rules = Rules::standard();
    rules.horde.sleep.bodies = 8000;
    let most = rules.modes.density.max;
    assert!(sleeping(&Game::start(Setup { density: most, ..Setup::new(1, &rules) }, rules).unwrap()) <= 8000);
}

/// Человек пробегает город насквозь. Все, кого он может видеть, движутся плавно, никто не пропадает, а спящие появляются не у него на глазах.
#[test]
fn nobody_jumps_or_pops_up() {
    let mut g = city(2, 8000);
    let all = sleeping(&g);
    let n0 = g.horde.bodies.len();
    // По улицам от края до края: ноги здесь ни при чём, важно, что видно вокруг.
    let to = |x: i32, z: i32| (0..40).find_map(|d| g.nav.at([x + d, G + 1, z]).filter(|&n| g.main(n))).expect("улица");
    let (a, b) = (to(260, 300), to(720, 700));
    let field = g.nav.field(b, FAR - 1);
    let mut road = vec![a];
    while let Some(&n) = road.last().filter(|n| **n != b) {
        road.push(g.nav.near[n as usize].into_iter().filter(|&m| m != NONE).min_by_key(|&m| field[m as usize]).expect("сосед"));
    }
    let (mut new, mut shown, mut fast, mut most) = (0, 0, 0.0f32, 0);
    let mut was: Vec<(V3, bool)> = g.horde.bodies.iter().map(|b| (b.p, b.asleep)).collect();
    let steps = (road.len() as f32 / 5.6 / DT) as usize;
    for k in 0..steps.min(5400) {
        let me = mid(g.nav.cells[road[(k as f32 * DT * 5.6) as usize] as usize]);
        g.players[0].p = me;
        // Все сыты и спокойны: важны только места.
        g.horde.bodies.iter_mut().for_each(|b| b.aware = 0.0);
        let i = Input { crouch: true, ..Input::idle(&g.players[0]) };
        tick(&mut g, i);
        g.players[0].p = me;
        let eye = g.players[0].eye();
        for (i, b) in g.horde.bodies.iter().enumerate() {
            let d = dist(b.p, me);
            let old = was.get(i).copied();
            let here = old.is_none_or(|o| dist(o.0, b.p) > 8.0);
            if here && b.asleep {
                // Новый спящий: место его прежнего хозяина уже никто не видел.
                new += 1;
                assert!(old.is_none_or(|o| o.1 && dist(o.0, me) > SIGHT + 40.0), "тело {i} пропало в {:.0} клетках", dist(old.unwrap().0, me));
                // Человека ставят на дорогу разом, и все, кто рядом, появляются при первой проверке, она раз в восемь шагов.
                shown += usize::from(k >= 8 && g.c.w.sees(eye, [b.p[0], b.p[1] + 1.6, b.p[2]]));
            } else if d < SIGHT {
                let o = old.expect("тело появилось не из спящих").0;
                fast = fast.max(dist(o, b.p) / DT);
            }
        }
        most = most.max(g.horde.bodies.iter().filter(|b| b.asleep).count());
        was = g.horde.bodies.iter().map(|b| (b.p, b.asleep)).collect();
    }
    println!("{:.0} с бега: появилось {new}, на глазах {shown}, самый быстрый {fast:.1} клетки в секунду, тел было {n0}, стало {}, спящих разом не больше {most}", steps as f32 * DT, g.horde.bodies.len());
    assert!(new > 200, "спящие не появляются: {new}");
    assert_eq!(shown, 0, "спящие появляются на глазах");
    // Быстрее всех свежий в погоне: 2,8 × 1,5 с запасом на разницу походки, и ещё ступень вверх.
    assert!(fast < 9.0, "тело прыгнуло: {fast}");
    assert!(sleeping(&g) + 60 > all, "спящие потерялись: было {all}, стало {}", sleeping(&g));
}

/// Один спящий в трёх клетках от человека, других тел в городе нет.
fn bed(seed: u64) -> (Game, usize) {
    let mut g = city(seed, 0);
    // Начальная комната бывает тесной: тогда встаём в соседнюю, откуда видно место в трёх клетках.
    let n = g.nav.snap(cell(g.players[0].p)).unwrap();
    let all = horde::around(&g.nav, n, 900, 1);
    let near = all.iter().find_map(|&at| {
        g.players[0].p = mid(g.nav.cells[at as usize]);
        let (me, eye) = (g.players[0].p, g.players[0].eye());
        horde::around(&g.nav, at, 120, 1).into_iter().find(|&m| {
            let p = mid(g.nav.cells[m as usize]);
            (3.0..4.0).contains(&dist(p, me)) && g.c.w.sees([p[0], p[1] + 1.6, p[2]], eye)
        })
    }).expect("место в трёх клетках");
    // Остальные тела убраны, один спящий ждёт рядом.
    g.horde.bodies.clear();
    g.horde.sleepers.push(horde::Sleeper { node: near, yaw: 0.0, breed: Breed::Plain });
    let i = Input { crouch: true, ..Input::idle(&g.players[0]) };
    for _ in 0..10 {
        tick(&mut g, i);
    }
    assert!(g.horde.bodies.len() == 1 && g.horde.bodies[0].asleep, "спящий рядом с человеком не стал телом");
    (g, 0)
}

/// Мимо спящего можно прокрасться и стоять рядом, шаги его будят. Проснувшись, оно гонится и числится в обычной стае.
#[test]
fn steps_wake_silence_does_not() {
    for seed in 1..=3 {
        let (mut g, b) = bed(seed);
        let me = g.players[0].p;
        for n in 0..30 * 20 {
            let i = Input { crouch: true, go: [0.0, f32::from(n % 2 == 0)], ..Input::idle(&g.players[0]) };
            tick(&mut g, i);
            g.players[0].p = me;
        }
        assert!(g.horde.bodies[b].asleep, "сид {seed}: проснулся от крадущегося");
        for _ in 0..30 * 6 {
            let i = Input { run: true, go: [0.0, 1.0], ..Input::idle(&g.players[0]) };
            tick(&mut g, i);
            g.players[0].p = me;
        }
        let b = &g.horde.bodies[b];
        assert!(!b.asleep && b.mode == Mode::Chase, "сид {seed}: не проснулся от топота");
        assert!(!g.horde.groups[b.group].lair, "сид {seed}: проснувшийся остался без стаи");
    }
}

/// Громкий шум рядом будит.
#[test]
fn noise_wakes() {
    let (mut g, b) = bed(1);
    // Звенит там, где стоит человек: до спящего три-четыре клетки и ни одной стены.
    let p = g.players[0].p;
    g.noise(p, Sound::Window, 24.0);
    assert!(!g.horde.bodies[b].asleep, "не проснулся от разбитого окна");
}

/// Стая, посланная через полгорода, приходит за то же время, смотрит на неё кто-то или нет.
#[test]
fn far_packs_walk_as_fast() {
    let walk = |away: f32| {
        let mut g = city(3, 0);
        g.rules.horde.away = away;
        let at = [12.5, 40.0, 12.5];
        let from: Vec<usize> = (0..g.horde.groups.len()).filter(|&k| !g.horde.groups[k].lair && !matches!(g.horde.groups[k].task, Task::Ambush)).collect();
        let goal = g.nav.snap([500, G + 1, 500]).unwrap();
        for &k in &from {
            g.horde.order(&mut g.rng, k, Task::Go, "центр".into(), horde::around(&g.nav, goal, 24, 3), None);
        }
        let c = mid(g.nav.cells[goal as usize]);
        let mut came = vec![];
        for n in 0..30 * 200 {
            g.players[0].p = at;
            let i = Input::idle(&g.players[0]);
            tick(&mut g, i);
            if n % 30 == 0 {
                came.push(g.horde.bodies.iter().filter(|b| from.contains(&b.group) && dist(b.p, c) < 40.0).count());
            }
        }
        came
    };
    let (near, far) = (walk(f32::INFINITY), walk(170.0));
    let half = |v: &[usize]| v.iter().position(|&n| n * 2 > near[near.len() - 1]).unwrap_or(v.len()) as f32;
    println!("половина стай в центре через {} с обычными шагами и через {} с крупными; в конце {} и {}", half(&near), half(&far), near[near.len() - 1], far[far.len() - 1]);
    assert!((half(&far) / half(&near) - 1.0).abs() < 0.15);
}
