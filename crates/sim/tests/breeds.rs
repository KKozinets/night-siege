//! Виды зомби (Z-02): чем они отличаются в игре и где их встретишь.
use sim::*;
use world::*;

const DT: f32 = 1.0 / 30.0;

fn run(g: &mut Game, secs: f32, i: Input) {
    for _ in 0..(secs / DT) as usize {
        g.step(DT, &[i]);
        g.events.clear();
        g.fx.clear();
    }
}
fn give(g: &mut Game, it: Item, n: u32) {
    for _ in 0..n {
        let t = g.rules.tracked(it).then(|| Thing::new(it));
        g.players[0].put(it, 1, t);
    }
}
/// Прямая ровная улица без препятствий: от клетки в сторону yaw, шесть клеток сзади и сорок впереди.
fn street(g: &Game) -> (Cell, f32) {
    let long = |c: Cell, d: (i32, i32)| (-6..40).all(|k| (-2..=2).all(|s| {
        let p = [c[0] + d.0 * k + d.1 * s, c[1], c[2] + d.1 * k + d.0 * s];
        g.c.w.get(p) == B::Air && g.c.w.get([p[0], p[1] + 1, p[2]]) == B::Air && g.nav.at(p).is_some()
    }));
    let turns = [((1, 0), -std::f32::consts::FRAC_PI_2), ((-1, 0), std::f32::consts::FRAC_PI_2), ((0, 1), std::f32::consts::PI), ((0, -1), 0.0)];
    (200..820).step_by(3).flat_map(|z| (200..820).step_by(3).map(move |x| [x, G + 1, z])).find_map(|c| turns.into_iter().find(|t| long(c, t.0)).map(|t| (c, t.1))).expect("в городе есть прямая улица")
}
/// Партия с одним телом этого вида. Оно в far клетках от человека: перед ним, если far больше нуля, и позади, если меньше.
fn duel(breed: Breed, far: f32) -> (Game, f32) {
    let mut g = Game::new(2);
    let (c, yaw) = street(&g);
    g.clock = 13.0;
    g.horde.bodies.truncate(1);
    g.players[0].p = mid(c);
    let at = [c[0] as f32 + 0.5 - math::sin(yaw) * far, c[1] as f32, c[2] as f32 + 0.5 - math::cos(yaw) * far];
    let n = g.nav.snap(cell(at)).expect("клетка улицы");
    let p = mid(g.nav.cells[n as usize]);
    g.horde.put(0, p, n, 0);
    let b = &mut g.horde.bodies[0];
    (b.breed, b.hp) = (breed, g.rules.horde.breeds.of(breed).hp);
    // Лицом к человеку.
    b.yaw = yaw + if far > 0.0 { std::f32::consts::PI } else { 0.0 };
    (g, yaw)
}
/// То же, но тело человека ещё не заметило и стоит на месте.
fn unaware(breed: Breed, far: f32) -> (Game, f32) {
    let (mut g, yaw) = duel(breed, far);
    let b = &mut g.horde.bodies[0];
    (b.mode, b.target, b.aware, b.sees) = (Mode::Duty, None, 0.0, false);
    (g, yaw)
}
/// Держать тело на месте лицом к человеку и смотреть, заметит ли оно его за secs секунд.
fn notices(breed: Breed, hour: f32, far: f32, secs: f32, input: Input) -> bool {
    let (mut g, yaw) = unaware(breed, far);
    g.clock = hour;
    let p = g.horde.bodies[0].p;
    for _ in 0..(secs / DT) as usize {
        let me = g.players[0].p;
        g.step(DT, &[Input { yaw, ..input }]);
        // Человек топчется на месте: важно, как он двигается, а не куда ушёл.
        g.players[0].p = me;
        let b = &mut g.horde.bodies[0];
        if b.mode == Mode::Chase {
            return true;
        }
        (b.p, b.yaw, b.mode) = (p, yaw + std::f32::consts::PI, Mode::Duty);
    }
    false
}

/// Раненый отстаёт и от идущего шагом, свежий догоняет идущего, но не бегущего, пока у того есть силы.
#[test]
fn slow_and_fast() {
    let gap = |breed, fast| {
        let (mut g, yaw) = duel(breed, -5.0);
        run(&mut g, 6.0, Input { yaw, go: [0.0, 1.0], run: fast, ..Default::default() });
        dist(g.horde.bodies[0].p, g.players[0].p)
    };
    let (hurt, plain, heavy, fresh, ran) = (gap(Breed::Hurt, false), gap(Breed::Plain, false), gap(Breed::Heavy, false), gap(Breed::Fresh, false), gap(Breed::Fresh, true));
    println!("отрыв через 6 с с пяти клеток. шагом: от раненого {hurt:.1}, тяжёлого {heavy:.1}, обычного {plain:.1}, свежего {fresh:.1}; бегом от свежего {ran:.1}");
    assert!(hurt > plain + 4.0 && heavy > plain + 1.0);
    assert!(fresh < 2.5, "от свежего ушли шагом: {fresh}");
    assert!(ran > 7.0, "от свежего не убежать: {ran}");
}

/// Мимо слепого проходят, если стоять или красться. Шаги оно слышит дальше, чем обычное, но мимо зоркого не пройти и вдали.
#[test]
fn blind_and_sharp() {
    let (still, walk, creep) = (Input::default(), Input { go: [0.0, 1.0], ..Default::default() }, Input { go: [0.0, 1.0], crouch: true, ..Default::default() });
    assert!(notices(Breed::Plain, 13.0, 7.0, 4.0, still), "обычное не видит человека перед собой");
    assert!(!notices(Breed::Blind, 13.0, 4.0, 8.0, still), "слепое увидело стоящего");
    assert!(!notices(Breed::Blind, 13.0, 4.0, 8.0, creep), "слепое услышало крадущегося");
    assert!(notices(Breed::Blind, 13.0, 5.0, 4.0, walk), "слепое не слышит шагов в пяти клетках");
    assert!(notices(Breed::Blind, 13.0, 1.3, 3.0, still), "слепое не чует человека вплотную");
    // Дальше предела обычных глаз, но в пределах зорких.
    let (mut g, _) = unaware(Breed::Plain, 7.0);
    g.clock = 1.0;
    let far = g.seen_from(0) * 1.3;
    let (plain, sharp) = (notices(Breed::Plain, 1.0, far, 20.0, still), notices(Breed::Sharp, 1.0, far, 20.0, still));
    println!("ночью за {far:.0} клеток: обычное {plain}, зоркое {sharp}");
    assert!(!plain && sharp);
}

/// Слепое в погоне теряет того, кто замер, и находит снова по шагам.
#[test]
fn blind_loses_the_still() {
    let (mut g, yaw) = duel(Breed::Blind, 6.0);
    run(&mut g, 0.5, Input { yaw, ..Default::default() });
    // Человек отошёл вбок и замер: тело идёт туда, где слышало его в последний раз.
    assert!(!g.horde.bodies[0].sees);
    run(&mut g, 4.0, Input { yaw, crouch: true, ..Default::default() });
    let b = &g.horde.bodies[0];
    assert!(b.mode != Mode::Chase || dist(b.p, g.players[0].p) < 1.7, "слепое гонится за тем, кого не слышит: {:?}", b.mode);
}

/// Раненное в ногу тело гонится медленнее, и чем сильнее ранено, тем медленнее. Крупному одной пули мало.
#[test]
fn leg_wounds_slow() {
    let way = |breed, wounds: usize| {
        let (mut g, yaw) = duel(breed, -5.0);
        let k = g.rules.weapon(Item::Pistol).expect("пистолет").damage * g.rules.zones.leg / g.rules.horde.breeds.of(breed).hp * g.rules.zones.leg_lame;
        for _ in 0..wounds {
            g.horde.maim(0, k);
        }
        let from = g.horde.bodies[0].p;
        run(&mut g, 3.0, Input { yaw, go: [0.0, 1.0], ..Default::default() });
        dist(from, g.horde.bodies[0].p) / 3.0
    };
    let all = [Breed::Plain, Breed::Heavy].map(|b| [0, 1, 2].map(|n| way(b, n)));
    println!("клеток в секунду целым, после одной и двух пуль в ногу: обычное {:.1?}, тяжёлое {:.1?}", all[0], all[1]);
    for v in all {
        assert!(v[0] > v[1] && v[1] > v[2]);
    }
    assert!(all[0][1] < all[0][0] * 0.75);
    assert!(all[1][1] > all[1][0] * 0.8);
}

/// Выстрел в ногу доходит до хромоты через обычный урон.
#[test]
fn a_shot_leg_limps() {
    let (mut g, yaw) = duel(Breed::Plain, 4.0);
    give(&mut g, Item::Pistol, 1);
    g.players[0].wield(Item::Pistol, None);
    g.players[0].swing = 0.0;
    g.players[0].cells.iter_mut().flatten().flat_map(|p| &mut p.things).for_each(|t| t.load = 5);
    g.horde.bodies[0].stun = 60.0;
    for _ in 0..40 {
        // В колено: взгляд вниз.
        g.step(DT, &[Input { yaw, pitch: -0.27, attack: true, ..Default::default() }]);
        if g.horde.bodies[0].lame > 0.0 {
            break;
        }
    }
    assert!(g.horde.bodies[0].limps(), "после попадания в ногу не хромает");
}

/// Тяжёлое выламывает запертую дверь втрое быстрее обычного, раненое дольше.
#[test]
fn heavy_breaks_doors() {
    let hold = |breed, skip: usize| {
        let mut g = Game::new(2);
        // Дверь, перед которой и за которой есть где стоять.
        let sides = |c: Cell| [[1, 0], [0, 1]].into_iter().find_map(|d| Some((g.nav.at([c[0] - d[0], c[1], c[2] - d[1]])?, g.nav.at([c[0] + d[0], c[1], c[2] + d[1]])?)));
        let (door, (a, b)) = g.nav.cells.iter().filter(|c| g.c.w.get(**c) == B::Locked && g.nav.at(**c).is_some()).filter_map(|c| sides(*c).map(|s| (*c, s))).nth(skip)?;
        g.horde.bodies.truncate(1);
        g.players[0].p = mid(g.nav.cells[b as usize]);
        g.horde.put(0, mid(g.nav.cells[a as usize]), a, 0);
        g.horde.bodies[0].breed = breed;
        for n in 0..(30.0 / DT) as usize {
            g.step(DT, &[Input::default()]);
            g.players[0].hp = 100.0;
            if g.c.w.get(door) != B::Locked {
                return Some(n as f32 * DT);
            }
        }
        None
    };
    let skip = (0..40).find(|&k| hold(Breed::Plain, k).is_some()).expect("дверь, которую ломают");
    let [hurt, plain, heavy] = [Breed::Hurt, Breed::Plain, Breed::Heavy].map(|b| hold(b, skip).expect("сломает"));
    println!("дверь держится: против раненого {hurt:.1} с, обычного {plain:.1}, тяжёлого {heavy:.1}");
    assert!(heavy * 2.4 < plain && plain < hurt);
}

/// Кого сколько на улицах, зависит от суток и от зданий рядом. Каждый вид есть в каждом городе, обычных больше всех.
#[test]
fn shares_follow_place_and_hour() {
    let g = Game::new(3);
    let b = &g.rules.horde.breeds;
    let share = |p: V3, night: f32, k: Breed| b.mix(&g.c, p, night).into_iter().find(|s| s.0 == k).expect("вид в смеси").1;
    let wild = [4.0, 9.0, 4.0];
    assert!(share(wild, 1.0, Breed::Blind) > share(wild, 0.0, Breed::Blind));
    assert!(share(wild, 1.0, Breed::Sharp) < share(wild, 0.0, Breed::Sharp));
    let by = |name: &str| {
        let r = g.c.places.iter().find(|p| p.name.starts_with(name)).unwrap_or_else(|| panic!("нет здания: {name}")).r;
        [r.x0 as f32, 9.0, r.z0 as f32]
    };
    assert!(share(by("больница"), 0.0, Breed::Hurt) > share(wild, 0.0, Breed::Hurt) * 1.5);
    assert!(share(by("войсковая часть"), 0.0, Breed::Soldier) > share(wild, 0.0, Breed::Soldier) * 3.0);
    for seed in [1, 2, 3] {
        let g = Game::new(seed);
        let n = BREEDS.map(|k| g.horde.bodies.iter().filter(|b| b.breed == k).count());
        println!("сид {seed}: {:?}", BREEDS.iter().zip(n).collect::<Vec<_>>());
        assert!(n.iter().all(|&n| n >= 3) && n[0] * 5 > g.horde.bodies.len() * 2);
    }
}

/// Через окно тело лезет, а не проходит насквозь: на подоконнике оно идёт вдвое медленнее, чем по полу.
#[test]
fn windows_take_time() {
    let mut g = Game::new(2);
    let c = g.nav.cells.iter().copied().filter(|c| g.c.w.get(*c) == B::Air && c[1] == G + 2).find_map(|c| {
        [[1, 0], [0, 1]].into_iter().filter(|d| ledge(&g.c.w, c, *d)).find_map(|d| Some((c, g.nav.at([c[0] - d[0] * 2, c[1] - 1, c[2] - d[1] * 2])?, g.nav.at([c[0] + d[0] * 2, c[1] - 1, c[2] + d[1] * 2])?)))
    });
    let (c, a, b) = c.expect("в городе есть открытое окно или низкий забор");
    g.horde.bodies.truncate(1);
    g.players[0].p = mid(g.nav.cells[b as usize]);
    g.horde.put(0, mid(g.nav.cells[a as usize]), a, 0);
    let (mut on, mut fast) = (0.0, 0.0f32);
    for _ in 0..(6.0 / DT) as usize {
        g.step(DT, &[Input::default()]);
        g.players[0].hp = 100.0;
        let b = &g.horde.bodies[0];
        if cell([b.p[0], 0.0, b.p[2]]) == [c[0], 0, c[2]] && b.speed > 0.0 {
            on += DT;
            fast = fast.max(b.speed);
        }
    }
    println!("на подоконнике {on:.2} с, не быстрее {fast:.1}");
    assert!(on > 0.6 && fast < 1.4);
}
