//! Куда человек поднимается шагом, а куда только прыжком.
use sim::*;
use world::*;

/// Идти вперёд и больше ничего.
fn ahead() -> Input {
    Input { go: [0.0, 1.0], ..Default::default() }
}

/// Взгляд вдоль стороны d.
fn along(d: Cell) -> f32 {
    math::atan2(-d[0] as f32, -d[2] as f32)
}
fn at(c: Cell) -> V3 {
    [c[0] as f32 + 0.5, c[1] as f32, c[2] as f32 + 0.5]
}
/// Идти так secs секунд. Возвращает самую большую высоту ног.
fn go(me: &mut Player, w: &World, rules: &Rules, dt: f32, i: Input, secs: f32) -> f32 {
    let mut top = me.p[1];
    for _ in 0..(secs / dt) as i32 {
        foresee(me, w, rules, dt, &i, &mut vec![]);
        top = top.max(me.p[1]);
    }
    top
}

/// Балкон на высоте: плита, за перилами пусто.
fn balcony(rail: B) -> World {
    let mut w = World::empty();
    for x in 10..20 {
        for z in 10..14 {
            w.set([x, 20, z], B::Concrete);
        }
        w.set([x, 21, 10], rail);
    }
    w
}

/// К перилам, парапету, забору, мебели и машине подходят вплотную и остаются на полу. Прыжком на них попадают.
#[test]
fn a_railing_takes_a_jump() {
    let rules = Rules::standard();
    for rail in [B::Iron, B::Fence, B::Picket, B::Profile, B::Brick, B::Panel, B::Concrete, B::Granite, B::Metal, B::Roof, B::WoodD, B::Glass, B::Floor, B::Hedge, B::Crate, B::Sofa, B::Table, B::CarBody, B::Barrel] {
        let w = balcony(rail);
        for dt in [1.0 / 30.0, 1.0 / 60.0] {
            for (yaw, run) in [(0.0, false), (0.0, true), (0.6, true), (-0.9, false)] {
                let mut me = Player::new([15.5, 21.0, 12.5], &rules);
                let top = go(&mut me, &w, &rules, dt, Input { yaw, run, ..ahead() }, 1.2);
                assert!(top == 21.0 && me.ground && me.p[2] > 11.29 && me.p[2] < 11.45, "{rail:?}, взгляд {yaw}: поднялся до {top}, стоит {:?}", me.p);
                assert!(hop(&me, &w, yaw), "{rail:?}: бот не видит, что надо прыгнуть");
            }
            let mut me = Player::new([15.5, 21.0, 11.5], &rules);
            go(&mut me, &w, &rules, dt, Input { jump: true, ..ahead() }, dt * 1.5);
            go(&mut me, &w, &rules, dt, ahead(), 0.45);
            assert!(me.p[2] < 11.0, "{rail:?}: прыжком не перебрался, стоит {:?}", me.p);
        }
    }
}

/// Выдохшийся человек всё равно лезет через скамейку на своём пути, хоть боком, хоть прямо. Просто подпрыгнуть сил у него нет.
#[test]
fn the_exhausted_still_climb_over_a_bench() {
    let rules = Rules::standard();
    let w = balcony(B::Bench);
    for go in [[0.0, 1.0], [1.0, 0.0], [-1.0, 0.0], [0.0, -1.0]] {
        // Взгляд такой, чтобы шаг вёл к скамейке.
        let yaw = math::atan2(go[0], go[1]);
        let mut me = Player::new([15.5, 21.0, 11.5], &rules);
        for t in 0..18 {
            me.stamina = 0.0;
            foresee(&mut me, &w, &rules, 1.0 / 30.0, &Input { go, yaw, jump: t < 6, ..Default::default() }, &mut vec![]);
        }
        assert!(me.p[2] < 11.0 && me.stamina >= 0.0, "шаг {go:?}: стоит {:?}", me.p);
    }
    let mut me = Player::new([15.5, 21.0, 12.5], &rules);
    me.stamina = 0.0;
    assert_eq!(go(&mut me, &w, &rules, 1.0 / 30.0, Input { jump: true, ..Default::default() }, 0.2), 21.0);
}

/// То же в настоящем городе: ни у одних перил и ни у одного забора не подбрасывает, с какой стороны ни подойди.
#[test]
fn no_railing_in_town_lifts_anyone() {
    let g = Game::new(5);
    let (w, rules) = (&g.c.w, Rules::standard());
    let rails = [B::Iron, B::Fence, B::Picket, B::Profile, B::Panel, B::PanelB, B::PanelT, B::Brick, B::BrickW, B::BrickY, B::Stucco, B::Concrete, B::Glass];
    let (mut tried, mut high) = (0, 0);
    for (c, b) in w.blocks().filter(|(c, b)| rails.contains(b) && (c[0] + c[1] + c[2]) % 5 == 0) {
        for d in TURNS {
            let from = [c[0] - d[0], c[1], c[2] - d[2]];
            let past = w.get([c[0] + d[0], c[1], c[2] + d[2]]);
            let porch = TURNS.iter().any(|t| w.get([c[0] + t[0], c[1] + 1, c[2] + t[2]]).door());
            let slope = w.get([from[0], from[1] - 1, from[2]]) == b;
            if !inside(from) || !w.stand(from) || w.rung(from) || past.solid() || porch || slope || (1..=2).any(|y| w.get([c[0], c[1] + y, c[2]]).solid()) {
                continue;
            }
            let mut me = Player::new(at(from), &rules);
            let top = go(&mut me, w, &rules, 1.0 / 30.0, Input { yaw: along(d), ..ahead() }, 0.4);
            assert!(top < c[1] as f32 + 0.5, "{b:?} в {c:?}: с {from:?} поднялся до {top}");
            tried += 1;
            high += i32::from(c[1] > G + 4);
        }
    }
    println!("проверено {tried}, из них выше первого этажа {high}");
    assert!(tried > 2000 && high > 500, "проверено {tried}, наверху {high}");
}

/// По всем маршам города поднимаются шагом до самого верха, и на каждое крыльцо у двери тоже.
#[test]
fn stairs_and_porches_need_no_jump() {
    let g = Game::new(5);
    let (w, rules) = (&g.c.w, Rules::standard());
    let stair = |c: Cell| w.get(c) == B::Stair;
    let (mut flights, mut short) = (0, vec![]);
    for (c, _) in w.blocks().filter(|b| b.1 == B::Stair) {
        for d in TURNS {
            // Нижняя ступень: перед ней пол, за ней следующая выше.
            let from = [c[0] - d[0], c[1], c[2] - d[2]];
            let n = (0..).take_while(|n| stair([c[0] + d[0] * n, c[1] + n, c[2] + d[2] * n])).count() as i32;
            if n < 3 || !w.stand(from) || stair([c[0] - d[0], c[1] - 1, c[2] - d[2]]) || w.get(from) != B::Air {
                continue;
            }
            let mut me = Player::new(at(from), &rules);
            let top = go(&mut me, w, &rules, 1.0 / 30.0, Input { yaw: along(d), ..ahead() }, n as f32 * 0.45 + 0.4);
            flights += 1;
            if top < (c[1] + n) as f32 {
                short.push((c, n, top));
            }
        }
    }
    let mut porches = 0;
    // Порог распахнутой двери выше пола: через него переступают.
    let mut hall = World::empty();
    (10..20).for_each(|x| (10..20).for_each(|z| hall.set([x, 20, z], B::Concrete)));
    [(21, B::Brick), (22, B::DoorOpen), (23, B::DoorOpen)].into_iter().for_each(|(y, b)| hall.set([15, y, 15], b));
    assert_eq!(go(&mut Player::new([15.5, 21.0, 16.5], &rules), &hall, &rules, 1.0 / 30.0, ahead(), 0.5), 22.0);
    for (c, _) in w.blocks().filter(|(c, b)| b.door() && c[1] == G + 2 && !w.get([c[0], c[1] - 1, c[2]]).door()) {
        for d in TURNS {
            // Крыльцо в один блок перед дверью, к нему подходят с земли сбоку.
            let deck = [c[0] - d[0], c[1] - 1, c[2] - d[2]];
            let from = [deck[0] + d[2], deck[1], deck[2] + d[0]];
            if !w.get(deck).solid() || w.get(deck) == B::Stair || w.get([deck[0], c[1], deck[2]]) != B::Air || !w.stand([deck[0], c[1], deck[2]]) || !w.stand(from) || w.get(from) != B::Air || w.get([from[0], from[1] + 2, from[2]]).solid() {
                continue;
            }
            let mut me = Player::new(at(from), &rules);
            let top = go(&mut me, w, &rules, 1.0 / 30.0, Input { yaw: along([-d[2], 0, -d[0]]), ..ahead() }, 0.4);
            porches += 1;
            assert!(top >= c[1] as f32, "крыльцо {deck:?} ({:?}): с {from:?} не поднялся", w.get(deck));
        }
    }
    println!("маршей {flights}, не дошёл {}: {:?}, крылец {porches}", short.len(), &short[..short.len().min(5)]);
    assert!(flights > 300 && porches > 20 && short.len() * 100 < flights, "маршей {flights}, не дошёл {short:?}, крылец {porches}");
}

/// Через разбитое окно с подоконником влезают прыжком, хотя над проёмом стена.
#[test]
fn a_window_is_climbed_with_a_jump() {
    let rules = Rules::standard();
    let mut w = World::empty();
    for x in 10..20 {
        for z in 5..15 {
            w.set([x, 20, z], B::Concrete);
        }
        for y in 21..26 {
            w.set([x, y, 10], if x == 15 && (22..24).contains(&y) { B::Air } else { B::Brick });
        }
    }
    for (z, d) in [(12.5, [0, 0, -1]), (8.5, [0, 0, 1])] {
        let mut me = Player::new([15.5, 21.0, z], &rules);
        let i = Input { yaw: along(d), ..ahead() };
        assert!(go(&mut me, &w, &rules, 1.0 / 30.0, i, 1.0) == 21.0, "без прыжка поднялся на подоконник");
        go(&mut me, &w, &rules, 1.0 / 30.0, Input { jump: true, ..i }, 0.05);
        go(&mut me, &w, &rules, 1.0 / 30.0, i, 1.5);
        assert!((me.p[2] - 10.5) * (z - 10.5) < -0.8 * (z - 10.5).abs() && me.p[1] == 21.0, "не влез: {:?}", me.p);
    }
}

/// С верха пожарной лестницы шагают через парапет на крышу без прыжка.
#[test]
fn a_ladder_leads_over_the_parapet() {
    let g = Game::new(5);
    let (w, rules) = (&g.c.w, Rules::standard());
    let (mut tried, mut up) = (0, 0);
    for (c, _) in w.blocks().filter(|(c, b)| *b == B::Ladder && w.get([c[0], c[1] - 1, c[2]]) != B::Ladder) {
        let n = (0..).take_while(|n| w.get([c[0], c[1] + n, c[2]]) == B::Ladder).count() as i32;
        let Some(d) = TURNS.into_iter().find(|d| (0..n - 1).all(|k| w.get([c[0] + d[0], c[1] + k, c[2] + d[2]]).solid())).filter(|_| n > 6) else { continue };
        let mut me = Player::new(at(c), &rules);
        go(&mut me, w, &rules, 1.0 / 30.0, Input { yaw: along(d), pitch: 0.5, ..ahead() }, n as f32 / 2.8 + 1.5);
        tried += 1;
        up += i32::from(me.p[1] >= (c[1] + n - 1) as f32 && (me.p[0] - at(c)[0]).abs() + (me.p[2] - at(c)[2]).abs() > 0.6);
    }
    println!("лестниц {tried}, сошёл наверху {up}");
    // Остальные ведут в люк или обрываются.
    assert!(tried > 80 && up * 10 > tried * 6, "лестниц {tried}, сошёл {up}");
}
