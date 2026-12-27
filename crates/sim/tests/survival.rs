//! Выживание: потребности, раны, лечение, сон, сумка. Каждая проверка ставит игрока в известное состояние.
use sim::*;
use std::sync::OnceLock;
use world::{B, Cell, FLOOR, G, mid};

const DT: f32 = 0.05;
const DAY: f32 = HOUR * 24.0;

/// Партия без улья: проверяем человека, а не везение. Город строится один раз на поток тестов.
fn quiet() -> Game {
    let mut g = Game::new(5);
    g.horde.bodies.clear();
    // Вещи, которые сюжет разложил у самолёта, счёту не мешают.
    g.drops.clear();
    // Карманы пусты: вещи каждая проверка даёт сама.
    for p in &mut g.players {
        p.strip();
    }
    // И новые стаи не приходят: за трое суток они нашли бы человека раньше болезни.
    g.rules.horde.growth.every = f32::INFINITY;
    g
}
fn run(g: &mut Game, secs: f32, i: Input) {
    let end = g.time + secs;
    while g.time < end && g.end.is_none() {
        g.step(DT, &[i]);
        g.fx.clear();
        g.events.clear();
    }
}
/// Один раз нажать и ждать.
fn press(g: &mut Game, i: Input, secs: f32) {
    g.step(DT, &[i]);
    run(g, secs, Input::default());
}
fn use_item(g: &mut Game, it: Item, secs: f32) {
    press(g, Input { item: Some(it), ..Default::default() }, secs);
}
fn give(g: &mut Game, it: Item, n: u32) {
    for _ in 0..n {
        let tracked = g.rules.tracked(it).then(|| Thing::new(it));
        g.players[0].put(it, 1, tracked);
    }
}
fn log(g: &Game) -> String {
    g.players[0].log.iter().map(|l| l.1.clone()).collect::<Vec<_>>().join(" | ")
}
/// Держит всё, кроме проверяемого, в норме.
fn keep(g: &mut Game, food: bool, water: bool, tired: bool) {
    let me = &mut g.players[0];
    if food {
        me.food = 80.0
    }
    if water {
        me.water = 80.0
    }
    if tired {
        me.tired = 5.0
    }
}
/// Сутки до смерти при одной незакрытой потребности.
fn days_without(food: bool, water: bool) -> (f32, Option<Cause>) {
    let mut g = quiet();
    g.players[0].food = 100.0;
    g.players[0].water = 100.0;
    g.players[0].put(Item::Jacket, 1, None);
    while g.end.is_none() && g.time < DAY * 15.0 {
        // Улей растёт и за десять суток нашёл бы человека: новые стаи убираем тоже.
        g.horde.bodies.clear();
        keep(&mut g, food, water, true);
        run(&mut g, 20.0, Input::default());
    }
    (g.time / DAY, g.players[0].health.cause)
}

#[test]
fn thirst_kills_in_three_days_and_hunger_in_ten() {
    let (a, b) = std::thread::scope(|s| {
        let a = s.spawn(|| days_without(true, false));
        let b = s.spawn(|| days_without(false, true));
        (a.join().unwrap(), b.join().unwrap())
    });
    assert_eq!(a.1, Some(Cause::Thirst));
    assert!((2.7..3.4).contains(&a.0), "без воды {} суток", a.0);
    assert_eq!(b.1, Some(Cause::Hunger));
    assert!((9.0..11.0).contains(&b.0), "без еды {} суток", b.0);
}

#[test]
fn two_days_awake_end_in_a_faint() {
    let mut g = quiet();
    let mut fell = None;
    while g.time < DAY * 3.0 && fell.is_none() {
        keep(&mut g, true, true, false);
        run(&mut g, 5.0, Input::default());
        fell = g.players[0].asleep.map(|s| (g.time / DAY, s.faint));
    }
    let (day, faint) = fell.expect("уснул сам");
    assert!(faint && (1.7..2.1).contains(&day), "обморок на {day} сутки");
    // Нажатие не будит, пока не отлежится.
    press(&mut g, Input { press: true, ..Default::default() }, 0.1);
    assert!(g.players[0].asleep.is_some());
}

#[test]
fn sleep_runs_time_faster_and_restores() {
    let mut g = quiet();
    g.clock = 22.0;
    g.players[0].tired = 40.0;
    g.step(DT, &[Input { sleep: true, ..Default::default() }]);
    assert!(g.players[0].asleep.is_some(), "{}", log(&g));
    let (t, mut calls) = (g.time, 0);
    while g.players[0].asleep.is_some() {
        g.step(DT, &[Input::default()]);
        calls += 1;
        assert!(calls < 20_000, "не проснулся");
    }
    let fast = (g.time - t) / (calls as f32 * DT);
    assert!((10.0..=20.0).contains(&fast), "время шло в {fast} раз быстрее");
    assert!(g.players[0].tired < 1.0 && g.sun() > 0.0, "проснулся в {} с усталостью {}", g.clock, g.players[0].tired);
}

#[test]
fn one_sleeper_of_two_does_not_speed_time() {
    let mut g = quiet();
    g.join().unwrap();
    g.players[0].tired = 60.0;
    g.players[1].tired = 60.0;
    let bed = Input { sleep: true, ..Default::default() };
    g.step(DT, &[bed, Input::default()]);
    let t = g.time;
    g.step(DT, &[Input::default(); 2]);
    assert!((g.time - t - DT).abs() < 1e-3, "товарищ на страже, время обычное");
    g.step(DT, &[Input::default(), bed]);
    let t = g.time;
    g.step(DT, &[Input::default(); 2]);
    assert!(g.time - t > DT * 10.0, "спят оба, время быстрее");
}

#[test]
fn absent_mate_does_not_hold_the_night() {
    let mut g = quiet();
    g.join().unwrap();
    g.players[0].tired = 60.0;
    g.leave(1, false);
    g.step(DT, &[Input { sleep: true, ..Default::default() }, Input::default()]);
    let t = g.time;
    g.step(DT, &[Input::default(); 2]);
    assert!(g.time - t > DT * 10.0, "ушедшего ждать не надо, время идёт быстрее");
}

#[test]
fn near_noise_wakes_and_far_does_not() {
    let mut woke = (0, 0);
    let mut g = quiet();
    for _ in 0..40 {
        for near in [true, false] {
            g.players[0].asleep = Some(Sleep { t: 5.0, faint: false, rest: 1.0 });
            let p = g.players[0].p;
            g.noise(if near { [p[0] + 3.0, p[1], p[2]] } else { [p[0] + 200.0, p[1], p[2]] }, Sound::Window, 24.0);
            let up = u32::from(g.players[0].asleep.is_none());
            if near { woke.0 += up } else { woke.1 += up }
        }
    }
    assert!(woke.0 > 25 && woke.1 == 0, "рядом разбудило {} раз из 40, далеко {}", woke.0, woke.1);
}

fn cut(g: &mut Game, part: Part) {
    g.players[0].health.wounds.push(Wound { part, kind: Hurt::Cut, size: 0.7, dressed: false, tied: 0.0 });
}

#[test]
fn blood_flows_until_bandaged() {
    let mut g = quiet();
    cut(&mut g, Part::ArmL);
    run(&mut g, 20.0, Input::default());
    let hp = g.players[0].hp;
    assert!(hp < 97.0, "кровь идёт: {hp}");
    // Без бинта нажатие ничего не даёт, с ним перевязка занимает время.
    give(&mut g, Item::Bandage, 1);
    use_item(&mut g, Item::Bandage, 3.0);
    assert!(g.players[0].health.bleeding(), "перевязка ещё не кончилась");
    run(&mut g, 4.0, Input::default());
    assert!(!g.players[0].health.bleeding() && g.players[0].has(Item::Bandage) == 0);
    let hp = g.players[0].hp;
    run(&mut g, 20.0, Input::default());
    assert!(g.players[0].hp >= hp);
}

#[test]
fn walking_or_a_blow_breaks_off_the_bandaging() {
    let mut g = quiet();
    cut(&mut g, Part::Chest);
    give(&mut g, Item::Bandage, 1);
    use_item(&mut g, Item::Bandage, 2.0);
    assert!(g.players[0].act.is_some());
    run(&mut g, 0.2, Input { go: [0.0, 1.0], ..Default::default() });
    assert!(g.players[0].act.is_none() && g.players[0].has(Item::Bandage) == 1, "бинт цел, перевязка прервана");
    use_item(&mut g, Item::Bandage, 2.0);
    g.hurt(0, 5.0);
    run(&mut g, 0.1, Input::default());
    assert!(g.players[0].act.is_none() && g.players[0].has(Item::Bandage) == 1);
}

#[test]
fn tourniquet_holds_only_for_a_while() {
    let mut g = quiet();
    cut(&mut g, Part::LegR);
    give(&mut g, Item::Tourniquet, 1);
    use_item(&mut g, Item::Tourniquet, 3.0);
    assert!(!g.players[0].health.bleeding());
    run(&mut g, 210.0, Input::default());
    assert!(g.players[0].health.bleeding(), "жгут ослаб, рану нужно перевязать");
    // На груди жгут не помогает.
    let mut g = quiet();
    cut(&mut g, Part::Chest);
    give(&mut g, Item::Tourniquet, 1);
    assert!(!g.helps(0, Item::Tourniquet));
}

#[test]
fn broken_leg_needs_a_splint() {
    let mut g = quiet();
    let whole = g.players[0].health.pace();
    g.players[0].health.wounds.push(Wound { part: Part::LegL, kind: Hurt::Fracture, size: 1.0, dressed: false, tied: 0.0 });
    let broken = g.players[0].health.pace();
    assert!(!g.players[0].health.can_run());
    run(&mut g, DAY * 0.2, Input::default());
    assert!(g.players[0].health.wounds[0].size >= 1.0, "без шины не срастается");
    give(&mut g, Item::Splint, 1);
    use_item(&mut g, Item::Splint, 21.0);
    let splinted = g.players[0].health.pace();
    assert!(broken < splinted && splinted < whole);
    run(&mut g, DAY * 0.2, Input::default());
    assert!(g.players[0].health.wounds[0].size < 1.0);
}

#[test]
fn infection_kills_without_antibiotics() {
    let sick = |cure: bool| {
        let mut g = quiet();
        g.players[0].put(Item::Jacket, 1, None);
        g.players[0].health.germ = 6.0;
        while g.end.is_none() && g.time < DAY * 4.0 {
            keep(&mut g, true, true, true);
            run(&mut g, 20.0, Input::default());
            if cure && g.time > DAY && g.players[0].health.germ > 0.0 && g.players[0].act.is_none() {
                give(&mut g, Item::Antibiotic, 1);
                use_item(&mut g, Item::Antibiotic, 4.0);
            }
        }
        (g.time / DAY, g.end, g.players[0].health.cause)
    };
    let (day, end, why) = sick(false);
    assert_eq!((end, why), (Some(End::Taken), Some(Cause::Infection)));
    assert!((2.0..3.0).contains(&day), "без лечения {day} суток");
    assert_eq!(sick(true).1, None);
}

#[test]
fn raw_water_poisons_sometimes_and_boiled_never() {
    let mut g = quiet();
    let mut ill = 0;
    for _ in 0..60 {
        g.players[0].water = 50.0;
        g.players[0].health.poison = 0.0;
        give(&mut g, Item::RawWater, 1);
        use_item(&mut g, Item::RawWater, 3.2);
        ill += u32::from(g.players[0].health.poison > 0.0);
        g.players[0].hp = 100.0;
    }
    assert!((12..36).contains(&ill), "отравился {ill} раз из 60");
    g.players[0].health.poison = 0.0;
    give(&mut g, Item::RawWater, 1);
    give(&mut g, Item::Burner, 1);
    use_item(&mut g, Item::Burner, 9.0);
    let me = &g.players[0];
    assert_eq!((me.has(Item::RawWater), me.has(Item::Water), me.has(Item::Burner)), (0, 1, 1));
    assert!(me.things().any(|t| t.item == Item::Burner && t.wear < 1.0), "газ потрачен");
}

#[test]
fn grain_needs_a_burner_and_water() {
    let mut g = quiet();
    g.players[0].food = 30.0;
    give(&mut g, Item::Grain, 1);
    use_item(&mut g, Item::Grain, 13.0);
    assert_eq!(g.players[0].has(Item::Grain), 1, "сырую крупу не едят");
    give(&mut g, Item::Burner, 1);
    give(&mut g, Item::Water, 1);
    use_item(&mut g, Item::Grain, 13.0);
    let me = &g.players[0];
    assert_eq!((me.has(Item::Grain), me.has(Item::Water), me.has(Item::Bottle)), (0, 0, 1));
    assert!(me.food > 37.0);
}

#[test]
fn bread_goes_bad_and_cans_do_not() {
    let g = quiet();
    let r = &g.rules;
    assert!(r.item(Item::Bread).fresh * HOUR < DAY * 2.0 && r.item(Item::Can).fresh == 0.0);
    let t = Thing { until: DAY, ..Thing::new(Item::Bread) };
    assert!(!t.rotten(DAY * 0.9) && t.rotten(DAY * 1.1));
    assert!(g.label(Item::Bread, Some(&Thing { until: -1.0, ..t })).contains("испорчено"));
}

#[test]
fn night_swim_without_a_jacket_chills() {
    let chilled = |wet: bool, coat: bool| {
        let mut g = quiet();
        g.clock = 2.0;
        g.players[0].soaked = f32::from(u8::from(wet));
        if coat {
            give(&mut g, Item::Jacket, 1);
        }
        let mut low = 40.0f32;
        for _ in 0..30 {
            run(&mut g, 5.0, Input::default());
            low = low.min(g.players[0].heat);
        }
        low
    };
    let (dry, wet, coat) = (chilled(false, false), chilled(true, false), chilled(true, true));
    assert!(wet < dry && wet < coat, "сухой {dry}, мокрый {wet}, мокрый в куртке {coat}");
    let r = Rules::standard();
    assert!(wet < r.needs.cold.shiver && dry > r.needs.cold.shiver);
}

#[test]
fn bag_has_limits() {
    let r = Rules::standard();
    // И без рюкзака место есть: двадцать банок и пять бутылок воды.
    let mut bare = quiet();
    give(&mut bare, Item::Can, 20);
    assert!(bare.players[0].fits(Item::Water, &r) >= 5);
    let mut g = quiet();
    for it in [Item::Backpack, Item::Vest] {
        give(&mut g, it, 1);
    }
    // Рюкзак большой, но не бездонный: с рюкзаком и разгрузкой 100 банок и 100 патронов вместе не унести.
    let cans = g.players[0].fits(Item::Can, &r).min(100);
    give(&mut g, Item::Can, cans);
    let ammo = g.players[0].fits(Item::Ammo, &r);
    assert!(cans < 100 || ammo < 100, "влезло {cans} банок и {ammo} патронов");
    assert!(g.players[0].litres(&r) <= g.players[0].room(&r) + 1e-3);
    // Груз замедляет.
    let light = g.players[0].over(&r);
    give(&mut g, Item::Battery, 1);
    assert!(g.players[0].over(&r) > light);
}

#[test]
fn dropped_things_can_be_picked_up() {
    let mut g = quiet();
    give(&mut g, Item::Bandage, 3);
    press(&mut g, Input { drop: Some((Item::Bandage, 2)), ..Default::default() }, 0.1);
    assert_eq!((g.players[0].has(Item::Bandage), g.drops.len()), (1, 1));
    let (e, q) = (g.players[0].eye(), g.drops[0].p);
    let v = [q[0] - e[0], q[1] + 0.15 - e[1], q[2] - e[2]];
    let look = Input { yaw: world::math::atan2(-v[0], -v[2]), pitch: world::math::atan2(v[1], world::math::hypot(v[0], v[2])), ..Default::default() };
    run(&mut g, 0.1, look);
    assert!(g.hint(0).is_some_and(|h| h.contains("взять")), "{:?}", g.hint(0));
    g.step(DT, &[Input { press: true, ..look }]);
    assert_eq!((g.players[0].has(Item::Bandage), g.drops.len()), (3, 0));
}

/// Уничтоженного нет ни в сумке, ни на земле. Просят больше, чем есть, — пропадает только своё.
#[test]
fn scrapped_things_are_gone() {
    let mut g = quiet();
    give(&mut g, Item::Bandage, 3);
    give(&mut g, Item::Axe, 1);
    g.players[0].wield(Item::Axe, None);
    g.players[0].swing = 0.0;
    press(&mut g, Input { scrap: Some((Item::Bandage, 2)), ..Default::default() }, 0.1);
    assert_eq!((g.players[0].has(Item::Bandage), g.players[0].has(Item::Axe), g.drops.len()), (1, 1, 0));
    press(&mut g, Input { scrap: Some((Item::Axe, 9)), ..Default::default() }, 0.1);
    assert_eq!((g.players[0].has(Item::Axe), g.players[0].weapon, g.drops.len()), (0, None, 0));
    assert!(g.players[0].things().all(|t| t.item != Item::Axe));
    press(&mut g, Input { scrap: Some((Item::Medkit, 1)), ..Default::default() }, 0.1);
    assert_eq!(g.players[0].has(Item::Bandage), 1);
}

/// Обысканный ящик пуст до конца партии: вещи в городе конечны.
#[test]
fn boxes_never_refill() {
    let mut g = quiet();
    let boxes: Vec<_> = g.loot.keys().copied().collect();
    for c in &boxes {
        g.loot.insert(*c, vec![]);
        g.opened.insert(*c);
    }
    g.players[0].put(Item::Jacket, 1, None);
    for _ in 0..60 {
        keep(&mut g, true, true, true);
        run(&mut g, 20.0, Input::default());
    }
    assert!(g.loot.values().all(Vec::is_empty));
}

/// Вынесенный до игроков ящик не обыскивают: полосы нет, шума и отметки тоже. Полный рядом обыскивается.
#[test]
fn empty_boxes_are_not_searched() {
    for full in [false, true] {
        let mut g = quiet();
        let c = arena(&mut g);
        let b = [c[0], c[1], c[2] - 1];
        g.c.w.set(b, B::Crate);
        g.loot.insert(b, if full { vec![Item::Can] } else { vec![] });
        g.opened.remove(&b);
        assert_eq!(g.bare(b), !full);
        let i = Input { pitch: -0.9, hold: true, ..Default::default() };
        run(&mut g, 0.3, i);
        assert_eq!(g.hint(0).as_deref() == Some("Пусто"), !full, "{:?}", g.hint(0));
        assert_eq!(g.players[0].act.is_some(), full);
        let secs = g.rules.loot.search + 1.0;
        run(&mut g, secs, i);
        assert_eq!(g.opened.contains(&b), full);
    }
}

/// Счётчики и вещи с состоянием не расходятся, что бы игрок ни делал.
#[test]
fn bag_and_things_agree() {
    static R: OnceLock<Rules> = OnceLock::new();
    let r = R.get_or_init(Rules::standard);
    let mut g = quiet();
    let mut rng = world::Rng::new(7);
    for _ in 0..400 {
        let it = rng.pick(&ALL_ITEMS);
        let i = match rng.range(0, 4) {
            0 => {
                if g.players[0].fits(it, r) > 0 {
                    give(&mut g, it, 1);
                }
                Input::default()
            }
            1 => Input { drop: Some((it, 1)), ..Default::default() },
            2 => Input { scrap: Some((it, 1)), ..Default::default() },
            _ => Input { item: Some(it), ..Default::default() },
        };
        press(&mut g, i, 1.0);
        keep(&mut g, true, true, true);
        g.players[0].hp = 100.0;
        for it in ALL_ITEMS.into_iter().filter(|i| r.tracked(*i)) {
            let n = g.players[0].things().filter(|t| t.item == it).count() as u32;
            assert_eq!(n, g.players[0].has(it), "{it:?}");
        }
    }
}

/// Ровная площадка 9 на 9 вокруг игрока, пол под ногами.
fn arena(g: &mut Game) -> world::Cell {
    let c = world::cell(g.players[0].p);
    for x in -4..=4 {
        for z in -4..=4 {
            g.c.w.set([c[0] + x, c[1] - 1, c[2] + z], world::B::Concrete);
            for y in 0..5 {
                g.c.w.set([c[0] + x, c[1] + y, c[2] + z], world::B::Air);
            }
        }
    }
    g.players[0].p = world::mid(c);
    c
}

#[test]
fn climbs_two_blocks_but_not_three() {
    for high in [2, 3] {
        let mut g = quiet();
        let c = arena(&mut g);
        for x in -4..=4 {
            for y in 0..high {
                g.c.w.set([c[0] + x, c[1] + y, c[2] - 2], world::B::Fence);
            }
        }
        // Взгляд на север, идёт к забору и прыгает.
        let go = Input { go: [0.0, 1.0], ..Default::default() };
        run(&mut g, 1.0, go);
        for _ in 0..3 {
            g.step(DT, &[Input { jump: true, ..go }]);
            run(&mut g, 2.0, go);
        }
        let over = g.players[0].p[2] < (c[2] - 2) as f32;
        assert_eq!(over, high == 2, "забор {high}, игрок {:?}, забор на {:?}", g.players[0].p, c);
    }
}

#[test]
fn crawls_under_a_low_gap() {
    let pass = |crawl: bool| {
        let mut g = quiet();
        let c = arena(&mut g);
        for x in -4..=4 {
            for y in 1..5 {
                g.c.w.set([c[0] + x, c[1] + y, c[2] - 2], world::B::Brick);
            }
        }
        run(&mut g, 5.0, Input { go: [0.0, 1.0], crawl, crouch: !crawl, ..Default::default() });
        g.players[0].p[2] < (c[2] - 2) as f32
    };
    assert!(pass(true) && !pass(false));
}

/// Кровать видно по подсказке: посмотрел, нажал E, уснул. Днём игра говорит, почему нельзя.
#[test]
fn bed_offers_sleep_on_e() {
    let mut g = quiet();
    let bed = |g: &Game, c: Cell| [(1, 0), (-1, 0), (0, 1), (0, -1)].map(|(x, z)| [c[0] + x, c[1], c[2] + z]).into_iter().find(|b| g.c.w.get(*b) == B::Bed);
    let at = g.nav.cells.iter().copied().find(|c| c[1] == G + 1 + FLOOR && g.c.w.get(*c) == B::Air && bed(&g, *c).is_some()).expect("кровать на втором этаже");
    let b = bed(&g, at).expect("рядом");
    g.players[0].p = mid(at);
    let look = [b[0] as f32 - at[0] as f32, b[2] as f32 - at[2] as f32];
    let i = Input { yaw: world::math::atan2(-look[0], -look[1]), pitch: -0.9, ..Default::default() };
    g.players[0].tired = 0.0;
    run(&mut g, 0.3, i);
    assert_eq!(g.hint(0).as_deref(), Some("Кровать. Спать не хочется"));
    g.step(DT, &[Input { press: true, ..i }]);
    assert!(g.players[0].asleep.is_none());
    g.players[0].tired = 60.0;
    g.step(DT, &[i]);
    assert_eq!(g.hint(0).as_deref(), Some("E: лечь спать"));
    g.step(DT, &[Input { press: true, ..i }]);
    assert!(g.players[0].asleep.is_some_and(|s| !s.faint && s.rest == g.rules.needs.sleep.bed), "{}", log(&g));
}

/// Каждый выходит с ножом в руке, лекарствами, едой и водой, и тот, кто вошёл позже, тоже.
#[test]
fn everyone_starts_with_a_kit() {
    let mut g = Game::new(5);
    g.join().unwrap();
    for p in &g.players {
        assert_eq!(p.weapon, Some(Item::Knife));
        for (i, n) in &g.rules.loot.carry {
            assert_eq!(p.has(*i), *n, "{i:?}");
        }
    }
}
