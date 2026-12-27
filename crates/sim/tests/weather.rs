//! Погода: приходит и уходит сама, глушит шаги, прячет человека, мочит, наполняет бутылки.
use sim::*;
use world::*;

const DT: f32 = 1.0 / 30.0;
/// Площадка выше крыш: над ней только небо.
const Y: i32 = 62;

fn party() -> Game {
    let mut g = Game::new(3);
    g.horde.bodies.truncate(1);
    g.drops.clear();
    g.horde.groups.iter_mut().for_each(|g| g.arrived = true);
    for x in 390..=470 {
        for z in 396..=404 {
            g.c.w.set([x, Y, z], B::Concrete);
            (1..6).for_each(|y| g.c.w.set([x, Y + y, z], B::Air));
        }
    }
    g.players[0].p = SPOT;
    g.horde.bodies[0].p = [8.5, 9.0, 8.5];
    g.clock = 12.0;
    g
}
const SPOT: V3 = [400.5, Y as f32 + 1.0, 400.5];

/// Держать погоду такой.
fn hold(g: &mut Game, sky: Sky, air: Air) {
    g.weather.sky = sky;
    g.weather.air = air;
    g.weather.power = air.rain.max(air.fog);
    g.weather.left = 1e9;
}
const POUR: Air = Air { cloud: 1.0, rain: 1.0, fog: 0.0 };
const MURK: Air = Air { cloud: 0.0, rain: 0.0, fog: 1.0 };

fn run(g: &mut Game, secs: f32) {
    for _ in 0..(secs / DT) as u32 {
        g.step(DT, &[Input::default()]);
        g.players[0].p = SPOT;
        (g.players[0].hp, g.players[0].water, g.players[0].food) = (100.0, 80.0, 80.0);
        g.players[0].tired = 5.0;
        g.events.clear();
        g.fx.clear();
    }
}

/// За десять суток бывает всё, больше половины времени сухо, первые часы сухо всегда, а дождя без туч нет.
#[test]
fn weather_comes_and_goes() {
    let mut seen = Set::default();
    let (mut wet, mut all) = (0, 0);
    let mut g = party();
    g.horde.bodies.clear();
    for seed in 1..=4u64 {
        g.weather = Game::new(seed).weather;
        g.time = 0.0;
        for n in 0..(HOUR * 240.0) as usize {
            for _ in 0..20 {
                g.step(0.05, &[Input::default()]);
            }
            let p = &mut g.players[0];
            (p.hp, p.water, p.food, p.tired, p.heat, p.p) = (100.0, 80.0, 80.0, 5.0, 36.6, SPOT);
            p.health = Health::default();
            g.horde.bodies.clear();
            g.events.clear();
            g.fx.clear();
            let a = g.weather.air;
            assert!([a.cloud, a.rain, a.fog].iter().all(|v| (0.0..=1.0).contains(v)));
            assert!(a.rain == 0.0 || a.cloud > 0.6, "дождь без туч: {a:?}");
            assert!(n as f32 > HOUR * 8.0 || a == Air::default(), "непогода в начале партии");
            seen.insert(g.weather.sky as u8);
            wet += (a.rain > 0.1) as usize;
            all += 1;
        }
    }
    assert_eq!(seen.len(), 4);
    let part = wet as f32 / all as f32;
    println!("дождь идёт {:.0}% времени", part * 100.0);
    assert!((0.08..0.4).contains(&part), "дождь идёт {part}");
}

/// Погода не берёт случайных чисел у остальной партии: в сухую и в сырую бросок тот же.
#[test]
fn weather_has_its_own_dice() {
    let (mut a, mut b) = (party(), party());
    a.horde.bodies.clear();
    b.horde.bodies.clear();
    hold(&mut a, Sky::Storm, POUR);
    let mut bolts = 0;
    for _ in 0..3000 {
        for g in [&mut a, &mut b] {
            g.step(DT, &[Input::default()]);
            g.horde.bodies.clear();
        }
        bolts += a.fx.iter().filter(|f| f.0 == Fx::Thunder).count();
        a.fx.clear();
    }
    assert!((3..=11).contains(&bolts), "молний {bolts}");
    assert_eq!(a.rng.0, b.rng.0);
}

/// Дождь глушит тихое сильнее громкого, под крышей мешает меньше, а раскат грома прячет и выстрел.
#[test]
fn rain_and_thunder_cover_sounds() {
    let mut g = party();
    assert_eq!((g.hush(SPOT, true), g.hush(SPOT, false)), (1.0, 1.0));
    hold(&mut g, Sky::Rain, POUR);
    let (steps, shot) = (g.hush(SPOT, true), g.hush(SPOT, false));
    assert!(steps < 0.6 && shot > steps && shot < 0.9, "{steps} {shot}");
    g.weather.bolt = Some(([SPOT[0] + 170.0, SPOT[1], SPOT[2]], 0.2));
    assert_eq!(g.hush(SPOT, false), shot, "раскат ещё не дошёл");
    g.weather.bolt = Some(([SPOT[0] + 170.0, SPOT[1], SPOT[2]], 1.0));
    assert!(g.hush(SPOT, false) < 0.4);
    g.weather.bolt = None;
    g.c.w.set([400, Y + 5, 400], B::Concrete);
    assert!(g.hush(SPOT, true) > steps + 0.1);

    // С какого расстояния тело слышит топот на улице. Тело отходит по прямой, стен на ней нет.
    let start = mid(g.nav.cells[g.nav.snap(g.c.start).unwrap() as usize]);
    let at = g.nav.cells.iter().copied().find(|c| c[1] == G + 1 && g.links[g.nav.at(*c).unwrap() as usize] < 200 && open_sky(&g.c.w, *c) && dist(mid(*c), start) > 10.0 && (1..=30).all(|d| g.nav.at([c[0] + d, c[1], c[2]]).is_some() && open_sky(&g.c.w, [c[0] + d, c[1], c[2]]))).map(mid).unwrap();
    let mut hears = |air: Air| {
        hold(&mut g, Sky::Rain, air);
        (1..60).take_while(|d| {
            let b = &mut g.horde.bodies[0];
            (b.p, b.mode) = ([at[0] + *d as f32 * 0.5, at[1], at[2]], Mode::Duty);
            g.sound(at, Sound::Stomp);
            g.horde.bodies[0].mode != Mode::Duty
        }).count()
    };
    let (dry, pour) = (hears(Air::default()), hears(POUR));
    assert!(dry > 20 && pour < dry * 8 / 10, "в сухую {dry}, в ливень {pour} полуклеток");
}

/// В ливень и туман человека видно с меньшего расстояния, в том числе в погоне; вблизи погода не спасает.
#[test]
fn murk_shortens_sight() {
    let mut g = party();
    let far = |g: &mut Game, air: Air| {
        hold(g, Sky::Clear, air);
        g.weather.power = 0.0;
        g.step(DT, &[Input::default()]);
        (g.seen_from(0), g.visible(0), g.rules.horde.eyes.chase)
    };
    let (dry, rain, fog) = (far(&mut g, Air::default()), far(&mut g, POUR), far(&mut g, MURK));
    println!("видно с {dry:?}, в ливень {rain:?}, в тумане {fog:?}");
    assert!(rain.0 < dry.0 * 0.75 && fog.0 < rain.0 && fog.0 >= 7.0);
    assert!(rain.1 < dry.1 && fog.1 < rain.1);
    assert!(fog.2 < rain.2 && rain.2 < dry.2 && dry.2 == g.rules.chase);
    // Ползущего ночью и так видно только вплотную.
    g.clock = 0.0;
    g.players[0].prone = true;
    g.weather.air = Air::default();
    let near = g.seen_from(0);
    g.weather.air = MURK;
    assert!(near >= g.seen_from(0) && g.seen_from(0) >= g.rules.sight.least);
}

/// Под дождём одежда мокнет и человек мёрзнет, под крышей сохнет.
#[test]
fn rain_soaks_and_chills() {
    let mut g = party();
    g.horde.bodies.clear();
    run(&mut g, 120.0);
    let dry = g.players[0].heat;
    assert_eq!(g.players[0].soaked, 0.0);
    hold(&mut g, Sky::Rain, POUR);
    run(&mut g, 120.0);
    let me = &g.players[0];
    assert!((me.soaked - g.rules.weather.soak.most).abs() < 0.01 && me.heat < dry - 0.4, "мокрый {} тепло {} было {dry}", me.soaked, me.heat);
    g.c.w.set([400, Y + 5, 400], B::Concrete);
    run(&mut g, 120.0);
    assert!(g.players[0].soaked == 0.0 && g.rained_on(0) == 0.0);
}

/// Пустая бутылка под открытым небом наполняется сырой водой, под крышей и в сухую погоду остаётся пустой.
#[test]
fn rain_fills_bottles_outside() {
    let mut g = party();
    g.horde.bodies.clear();
    g.c.w.set([405, Y + 5, 400], B::Concrete);
    let lay = |g: &mut Game, x: f32| g.drops.push(Drop { p: [x, Y as f32 + 1.0, 400.5], item: Item::Bottle, n: 3, thing: None });
    lay(&mut g, 402.5);
    lay(&mut g, 405.5);
    let hours = g.rules.weather.fill * HOUR;
    run(&mut g, hours * 1.2);
    assert!(g.drops.iter().all(|d| d.item == Item::Bottle) && g.weather.vessels.is_empty());
    hold(&mut g, Sky::Rain, POUR);
    run(&mut g, hours * 0.5);
    assert_eq!(g.weather.vessels.len(), 1);
    // Бутылка, которую поставили позже, наполнится позже.
    lay(&mut g, 408.5);
    run(&mut g, hours * 0.6);
    let of = |g: &Game, x: f32| g.drops.iter().find(|d| d.p[0] == x).map(|d| (d.item, d.n)).unwrap();
    assert_eq!((of(&g, 402.5), of(&g, 405.5), of(&g, 408.5)), ((Item::RawWater, 3), (Item::Bottle, 3), (Item::Bottle, 3)));
    run(&mut g, hours * 0.5);
    assert_eq!(of(&g, 408.5), (Item::RawWater, 3));
    assert!(g.weather.vessels.is_empty());
}
