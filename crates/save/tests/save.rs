use horde::{Mode, Task, around};
use save::{Blocks, Error, Meta, pack, unpack};
use sim::bot::{Bot, Drive};
use sim::*;
use world::*;

const DT: f32 = 1.0 / 30.0;

fn start(seed: u64) -> Game {
    let r = Rules::standard();
    let mut g = Game::start(Setup::new(seed, &r), r).expect("настройки подходят");
    g.join();
    g
}
/// Охота со всех концов города: стаи идут к людям издалека, часть обыскивает дом.
fn hunt(g: &mut Game) {
    let at = g.nav.snap(cell(g.players[0].p)).expect("игрок стоит на земле");
    for k in 0..g.horde.groups.len() {
        let spots = around(&g.nav, at, 24, 3);
        let task = if k % 3 == 0 { Task::Search { total: spots.len(), left: spots.clone() } } else { Task::Go };
        g.horde.order(&mut g.rng, k, task, format!("к человеку, стая {}", k + 1), spots, None);
    }
}
/// Боты думают по партии g; тот же ввод потом получает и загруженная.
struct Team([Bot; 2]);
impl Team {
    fn inputs(&mut self, g: &Game) -> Vec<Input> {
        self.0.iter_mut().enumerate().map(|(k, b)| match b.drive(g, k, DT) {
            Drive::Step(i) | Drive::Lift(i) => i,
            Drive::Skip => Input::idle(&g.players[k]),
        }).collect()
    }
    fn play(&mut self, g: &mut Game, secs: f64) {
        let till = g.lived + secs;
        while g.lived < till && g.end.is_none() {
            let i = self.inputs(g);
            g.step(DT, &i);
            g.fx.clear();
        }
    }
}
fn team() -> Team {
    Team([Bot::new(), Bot::new()])
}
/// Разбить ближайшее к игроку окно: игрок становится перед ним и бьёт.
fn smash(g: &mut Game) {
    let p = g.players[0].p;
    let at = (0..g.nav.cells.len()).filter(|&n| g.links[n] != FAR).map(|n| g.nav.cells[n]).filter(|c| {
        let w = &g.c.w;
        if w.get(*c) != B::Air || w.get([c[0], c[1] + 1, c[2]]) != B::Air {
            return false;
        }
        let up = |y: i32| w.get([c[0] + 1, c[1] + y, c[2]]);
        // Окно в рост: в проём можно встать.
        up(1) == B::Glass && ((up(0) == B::Glass && up(-1).solid() && up(2).solid()) || (up(2) == B::Glass && up(0).solid()))
    }).min_by_key(|c| (dist(mid(*c), p) * 10.0) as i32).expect("в городе есть окна");
    let was = g.nav.cells.len();
    g.players[0].p = mid(at);
    g.step(DT, &[Input { yaw: -std::f32::consts::FRAC_PI_2, attack: true, ..Default::default() }]);
    // Замах долетает не сразу.
    while g.players[0].blow.is_some() {
        g.step(DT, &[Input { yaw: -std::f32::consts::FRAC_PI_2, ..Default::default() }]);
    }
    assert!(g.nav.cells.len() > was, "окно разбито, в граф добавлена клетка");
}
fn bytes(g: &Game) -> Vec<u8> {
    pack(g, &Meta::new(g, "тест", 7), &Blocks::new()).expect("партия сохраняется")
}
fn load(b: &[u8]) -> Game {
    unpack(b, Rules::standard()).expect("партия загружается").0
}

/// Главная проверка P-04: загруженная партия — та же самая и дальше идёт так же.
fn same_after_load(mut g: Game, mut team: Team, what: &str) {
    let file = bytes(&g);
    let mut l = load(&file);
    assert_eq!(l.digest(), g.digest(), "{what}: сверка после загрузки");
    assert!(l.c.w.same(&g.c.w), "{what}: блоки города");
    assert!(l.nav.cells == g.nav.cells && l.nav.near == g.nav.near && l.links == g.links, "{what}: граф путей");
    assert!(bytes(&l) == file, "{what}: повторное сохранение загруженной партии отличается");
    for n in 0..900 {
        let i = team.inputs(&g);
        g.step(DT, &i);
        l.step(DT, &i);
        assert_eq!(l.fx, g.fx, "{what}: шаг {n} после загрузки");
        g.fx.clear();
        l.fx.clear();
    }
    assert!(bytes(&l) == bytes(&g), "{what}: через 30 секунд партии разошлись");
}

#[test]
fn new_party_survives_loading() {
    same_after_load(start(1), team(), "начало");
}

/// Сохранение посреди охоты: стаи в пути, поля шагов недосчитаны, окна разбиты.
#[test]
fn hunt_survives_loading() {
    let (mut g, mut t) = (start(2), team());
    t.play(&mut g, 20.0);
    hunt(&mut g);
    t.play(&mut g, 1.5);
    smash(&mut g);
    t.play(&mut g, 0.5);
    same_after_load(g, t, "охота началась");
}

/// Люди ждут там, где начали: боты ушли бы в дом, и погоня зависела бы от того, какой дом стоит рядом.
#[test]
fn chase_survives_loading() {
    let (mut g, t) = (start(5), team());
    hunt(&mut g);
    smash(&mut g);
    for _ in 0..600 {
        for _ in 0..15 {
            g.step(DT, &[]);
        }
        g.fx.clear();
        // Раненых держим на ногах, чтобы погоня не кончилась раньше сохранения.
        g.players.iter_mut().for_each(|p| {
            p.hp = 100.0;
            p.health.germ = p.health.germ.min(50.0);
        });
        if g.horde.bodies.iter().filter(|b| b.mode == Mode::Chase).count() > 3 {
            break;
        }
    }
    assert!(g.horde.hunted() > 3, "за людьми гонятся {} тел на {:.0} с, конец: {:?}", g.horde.hunted(), g.lived, g.end);
    same_after_load(g, t, "погоня");
}

/// Полторы сотни стай идут издалека через весь город, а в нём тем временем открывают двери и бьют окна. Файл от этого
/// не растёт ни в одном городе: в длинной партии он доходил до 56 МБ.
#[test]
fn drifting_packs_keep_the_file_small() {
    let one = |seed: u64| {
        let (mut g, mut t) = (start(seed), team());
        let at = g.nav.snap(cell(g.players[0].p)).expect("игрок стоит на земле");
        for k in 0..g.horde.groups.len() {
            let spots = around(&g.nav, at, 24, 3);
            g.horde.order(&mut g.rng, k, Task::Rest, String::new(), spots, None);
        }
        // Раненых держим на ногах: упавший окна не разобьёт.
        for _ in 0..60 {
            g.players.iter_mut().for_each(|p| p.hp = 100.0);
            t.play(&mut g, 1.0);
        }
        smash(&mut g);
        t.play(&mut g, 70.0);
        let kb = bytes(&g).len() / 1024;
        println!("сид {seed}: файл {kb} КБ");
        assert!(kb < 1024, "сид {seed}: файл {kb} КБ");
        same_after_load(g, t, "стаи бродят");
    };
    std::thread::scope(|s| [2, 7, 11].into_iter().for_each(|seed| _ = s.spawn(move || one(seed))));
}

/// Стрелы в воздухе, огонь, ловушки, доски на окне, заряженное оружие.
#[test]
fn weapons_survive_loading() {
    let mut g = start(3);
    smash(&mut g);
    let p = g.players[0].p;
    g.players[0].put(Item::Boards, 1, None);
    let look = Input { yaw: -std::f32::consts::FRAC_PI_2, ..Default::default() };
    g.step(DT, &[Input { board: true, ..look }]);
    for _ in 0..100 {
        g.step(DT, &[look]);
    }
    // Здесь же лежит прочность дверей, которые ломают тела: целая доска одна.
    let whole = g.rules.needs.boards.hp;
    assert_eq!(g.boards.values().filter(|hp| **hp == whole).count(), 1, "окно заколочено");
    g.players[0].put(Item::Pistol, 1, Some(Thing { load: 5, round: Some(Item::Ammo), muffler: Some(0.4), ..Thing::new(Item::Pistol) }));
    g.shafts.push(Shaft { p: [p[0], p[1] + 5.0, p[2]], v: [3.0, 4.0, 0.0], item: Item::Arrow, damage: 40.0, stealth: 0.7, by: 0 });
    g.fires.push(Fire { p, t: 9.0, by: 1 });
    g.traps.push(Trap { item: Item::Alarm, p, by: 0, t: 12.0 });
    g.bottles.push(Bottle { p: [p[0], p[1] + 1.0, p[2]], v: [1.0, 2.0, 0.0], item: Item::Grenade, fuse: 3.0, pops: 0, by: 0 });
    g.fx.clear();
    same_after_load(g, team(), "оружие и ловушки");
}

/// Взрыв вскрыл заложенную кладовую: место, куда раньше было не попасть, помнит и загруженная партия.
#[test]
fn breached_cellar_survives_loading() {
    let mut g = start(3);
    let door = *g.c.sealed.iter().find(|d| g.c.w.get(**d) == B::Bricked).expect("в городе есть заложенная кладовая");
    let far = |g: &Game| g.links.iter().filter(|l| **l == FAR).count();
    let was = far(&g);
    g.traps.push(Trap { item: Item::GasTank, p: mid(door), by: 0, t: 0.0 });
    g.fires.push(Fire { p: mid(door), t: 5.0, by: 0 });
    for _ in 0..60 {
        g.step(DT, &[Input::default()]);
    }
    assert!(g.c.w.get(door) == B::Air && far(&g) < was, "кладку пробило: {:?}", g.c.w.get(door));
    g.fx.clear();
    same_after_load(g, team(), "вскрытая кладовая");
}

#[test]
fn layout_is_recorded() {
    let now = format!("версия {}\n{}", save::VERSION, save::layout());
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("layout.txt");
    if std::env::var("UPDATE_LAYOUT").is_ok() {
        std::fs::write(&path, &now).expect("layout.txt записан");
        return;
    }
    let old = std::fs::read_to_string(&path).expect("layout.txt есть").replace('\r', "");
    let (a, b): (Vec<&str>, Vec<&str>) = (old.lines().collect(), now.lines().collect());
    let gone: Vec<_> = a.iter().filter(|l| !b.contains(l)).collect();
    let new: Vec<_> = b.iter().filter(|l| !a.contains(l)).collect();
    assert!(
        old == now,
        "состояние партии изменилось, старые сохранения больше не откроются.\nбыло:  {gone:#?}\nстало: {new:#?}\n\
         Если так и задумано: UPDATE_LAYOUT=1 cargo test --release -p save layout, и закоммить crates/save/layout.txt"
    );
}

#[test]
fn bad_files_are_refused() {
    let g = start(3);
    let good = bytes(&g);
    let err = |b: &[u8]| unpack(b, Rules::standard()).err().expect("файл не должен открыться");
    assert_eq!(err(b"hello"), Error::Foreign);
    assert_eq!(err(&[]), Error::Foreign);
    let mut b = good.clone();
    b[8] ^= 1;
    assert_eq!(err(&b), Error::Version);
    let mut b = good.clone();
    b[12] ^= 1;
    assert_eq!(err(&b), Error::Version, "другая раскладка");
    assert!(matches!(err(&good[..good.len() - 1]), Error::Broken(_)));
    let mut b = good.clone();
    let mid = b.len() / 2;
    b[mid] ^= 4;
    assert!(matches!(err(&b), Error::Broken(_)));
}

/// Партия поменяла в городе то, что сохранение считает постоянным: лучше отказаться, чем потерять.
#[test]
fn unknown_change_is_not_lost_silently() {
    let mut g = start(3);
    let at = g.c.start;
    g.c.flats.insert(at, 999);
    let r = pack(&g, &Meta::new(&g, "", 0), &Blocks::new());
    assert!(matches!(r, Err(Error::Unknown(_))));
}

#[test]
fn blocks_and_meta_come_back() {
    let r = Rules::standard();
    let g = Game::start(Setup { day: 45.0, density: 0.5, difficulty: Difficulty::Hard, aim: sim::Aim::Car, ..Setup::new(9, &r) }, r).unwrap();
    let mut blocks = Blocks::new();
    blocks.insert("hive".into(), vec![1, 2, 3]);
    let file = pack(&g, &Meta::new(&g, "Перед больницей", 77), &blocks).unwrap();
    let (l, m, b) = unpack(&file, Rules::standard()).unwrap();
    assert_eq!((l.setup, b), (g.setup, blocks));
    assert_eq!(m, save::meta(&file).unwrap());
    assert_eq!((m.name.as_str(), m.at, m.players), ("Перед больницей", 77, 1));
    assert_eq!(l.rules.needs.hunger, g.rules.needs.hunger, "сложность применяется один раз");
}

/// Тайна сервера меняет вещи и тела, но не город. С одной тайной партия та же до бита, а сохранение тайны не требует:
/// содержимое ящиков лежит в нём самом.
#[test]
fn secret_changes_boxes_but_not_the_city() {
    let r = Rules::standard();
    let start = |secret| Game::start_secret(Setup::new(4, &r), r.clone(), secret).unwrap();
    let (plain, mut a, b) = (start(0), start(77), start(77));
    assert_eq!(plain.digest(), Game::start(Setup::new(4, &r), r.clone()).unwrap().digest());
    assert_eq!(a.origin, plain.origin);
    assert_eq!((a.digest(), &a.loot, a.key_at), (b.digest(), &b.loot, b.key_at));
    let full = a.loot.values().filter(|v| !v.is_empty()).count();
    let hit = a.loot.iter().filter(|(c, v)| !v.is_empty() && plain.loot[*c] == **v).count();
    assert!(hit * 4 < full, "без тайны угадано {hit} из {full} непустых ящиков");
    let bytes = pack(&a, &Meta::new(&a, "", 0), &Blocks::new()).unwrap();
    let mut l = unpack(&bytes, Rules::standard()).unwrap().0;
    assert_eq!((&a.loot, a.key_at), (&l.loot, l.key_at));
    let mut bots = team();
    a.join();
    l.join();
    for _ in 0..600 {
        let i = bots.inputs(&a);
        a.step(DT, &i);
        l.step(DT, &i);
    }
    assert_eq!(a.digest(), l.digest());
}

/// Партия сохранена посреди сюжета: каждый этап продолжается с той же секунды и идёт так же.
#[test]
fn story_survives_a_save_at_every_stage() {
    let mut g = start(5);
    g.join();
    let again = |g: &Game, what: &str| {
        let mut l = load(&bytes(g));
        assert_eq!((l.stage(), &l.story, l.story_view()), (g.stage(), &g.story, g.story_view()), "{what}");
        assert_eq!(l.digest(), g.digest(), "{what}");
        l.fx.clear();
        l
    };
    // Половина вещей поставлена, половина полосы убрана, ворота заложены.
    g.story.fitted = vec![1, 0, 2];
    let cut = g.c.field.junk.len() / 2;
    let clear = |g: &mut Game, i: usize| {
        let r = g.c.field.junk[i].r;
        g.story.cleared[i] = true;
        (r.x0..=r.x1).for_each(|x| (r.z0..=r.z1).for_each(|z| { let c = [x, G + 1, z]; g.c.w.set(c, B::Air); for _ in g.nav.open(&g.c.w, c) { g.links.push(1); } }));
    };
    (0..cut).for_each(|i| clear(&mut g, i));
    for c in g.c.field.gaps[0].clone() {
        g.c.w.set_door(c, B::Boards);
        g.boards.insert(c, 120.0);
    }
    g.fx.clear();
    again(&g, "сбор");
    g.story.fitted = g.rules.story.needs.iter().map(|n| n.1).collect();
    again(&g, "полоса");
    (cut..g.c.field.junk.len()).for_each(|i| clear(&mut g, i));
    // Мотор заводят по-настоящему, и осада идёт.
    let (s, hull) = (g.c.field.stand, g.c.field.hull.iter().copied().filter(|c| c[1] == G + 1).min_by_key(|c| (c[0] - g.c.field.stand[0]).abs() + (c[2] - g.c.field.stand[2]).abs()).unwrap());
    let (from, to) = (mid(s), mid(hull));
    g.players[0].p = [from[0], s[1] as f32, from[2]];
    let look = Input { yaw: math::atan2(from[0] - to[0], from[2] - to[2]), pitch: -0.6, hold: true, ..Default::default() };
    let mut t = 0.0;
    while !g.story.motor {
        g.step(DT, &[look]);
        t += DT;
        assert!(t < 20.0, "мотор не завёлся: {:?} {:?}", g.stage(), g.players[0].log);
    }
    g.rules.story.motor.jam = 1000;
    let step = |g: &mut Game| {
        g.players.iter_mut().for_each(|p| (p.hp, p.slime) = (100.0, 60.0));
        g.step(DT, &[]);
        g.fx.clear();
        g.events.clear();
        g.horde.progress(&mut vec![], &g.nav);
    };
    for _ in 0..(60.0 / DT) as usize {
        step(&mut g);
    }
    assert_eq!(g.stage(), Stage::Siege);
    let mut l = again(&g, "осада");
    l.rules.story.motor.jam = 1000;
    for _ in 0..(40.0 / DT) as usize {
        step(&mut g);
        step(&mut l);
    }
    assert_eq!(l.digest(), g.digest(), "после загрузки осада пошла иначе");
    g.story.warm = 1.0;
    assert_eq!(again(&g, "посадка").stage(), Stage::Board);
}
