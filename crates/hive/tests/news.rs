//! Передача по улью: улей узнаёт только то, что успели передать тела, и с задержкой.
use horde::Env;
use sim::*;
use world::*;

const DT: f32 = 1.0 / 30.0;

/// Партия без человека на сцене: он стоит на краю карты, где нет ни одного тела.
fn scene(seed: u64) -> Game {
    let mut g = Game::new(seed);
    g.players[0].p = [12.5, 60.0, 12.5];
    g
}
fn env<R>(g: &mut Game, f: impl FnOnce(&mut Horde, &mut Env) -> R) -> R {
    let Game { horde, c, nav, links, boards, rng, events, fx, time, rules, .. } = g;
    f(horde, &mut Env { city: c, nav, links, boards, rng, events, fx, time: *time, tune: &rules.horde })
}
/// Шаг мира без людей.
fn step(g: &mut Game) {
    g.time += DT;
    env(g, |h, e| {
        let hits = h.step(e, &[], DT);
        assert!(hits.is_empty());
    });
}
/// Тело и свободное место на улице рядом с ним; остальных тел нет.
fn alone(g: &mut Game, keep: usize) {
    for b in g.horde.bodies.iter_mut().skip(keep) {
        // Живое тело бродит и пришло бы обратно.
        b.mode = Mode::Dead;
    }
}

#[test]
fn quiet_kill_stays_unknown_until_the_corpse_is_found() {
    let mut g = scene(3);
    alone(&mut g, 1);
    let at = g.horde.bodies[0].p;
    let s = env(&mut g, |h, e| h.strike(0, 100.0, true, 1.0, e));
    assert!(s.dead);
    let was = g.horde.felt(0);
    for _ in 0..300 {
        step(&mut g);
    }
    assert!(!g.events.iter().any(|e| matches!(e, Event::Silent { .. } | Event::Corpse { .. })), "никто не видел, а улей знает: {:?}", g.events);
    assert_eq!(g.horde.felt(0), was, "улей считает убитое тело живым");
    // Приходит другое тело, зрячее, и видит труп.
    (g.horde.bodies[9].mode, g.horde.bodies[9].breed) = (Mode::Duty, Breed::Plain);
    g.horde.bodies[9].p = at;
    let t = g.time;
    while !g.events.iter().any(|e| matches!(e, Event::Corpse { .. })) {
        step(&mut g);
        assert!(g.time - t < 5.0, "труп под ногами не заметили");
    }
    assert!(g.time - t >= g.rules.horde.send, "весть дошла раньше, чем тело её передало");
    assert_eq!(g.horde.felt(0), was - 1);
}

#[test]
fn killed_messenger_tells_nothing() {
    let mut g = scene(3);
    alone(&mut g, 1);
    let at = g.horde.bodies[0].p;
    g.sound(at, Sound::Window);
    env(&mut g, |h, e| h.strike(0, 100.0, true, 1.0, e));
    for _ in 0..150 {
        step(&mut g);
    }
    assert!(g.events.is_empty(), "услышал один, его убили, а улей знает: {:?}", g.events);
}

#[test]
fn heard_noise_arrives_late_and_not_exact() {
    let mut g = scene(3);
    // Тело и выстрел на улице: стены между ними глушат по-разному в каждом городе.
    let open = |p: V3| (0..40).all(|y| g.c.w.get([p[0] as i32, p[1] as i32 + y, p[2] as i32]) == B::Air);
    let away = |p: V3| [p[0] + 60.0, p[1], p[2]];
    let k = g.horde.bodies.iter().position(|b| open(b.p) && open(away(b.p))).expect("тело на улице");
    g.horde.bodies.swap(0, k);
    alone(&mut g, 1);
    let at = away(g.horde.bodies[0].p);
    g.sound(at, Sound::Shot);
    assert!(g.events.is_empty(), "улей узнал мгновенно");
    let t = g.time;
    while g.events.is_empty() {
        step(&mut g);
        assert!(g.time - t < 5.0, "выстрел не услышали");
    }
    assert!(g.time - t >= g.rules.horde.send);
    let Event::Noise { at: heard, err, near, .. } = &g.events[0] else { panic!("не шум: {:?}", g.events) };
    assert!(!near && *err > 5.0);
    assert!(dist(mid(*heard), mid(cell(at))) <= err * 1.5, "ошибка больше заявленной");
}

/// U-04: след тоже доходит с задержкой, а если заметившего убили, след остаётся лежать для других.
#[test]
fn trace_survives_its_finder() {
    let mut g = scene(3);
    alone(&mut g, 1);
    let c = cell(g.horde.bodies[0].p);
    g.horde.traces.boxes.push([c[0] + 1, c[1], c[2]]);
    for _ in 0..33 {
        step(&mut g);
    }
    assert!(g.events.is_empty());
    env(&mut g, |h, e| h.strike(0, 100.0, true, 1.0, e));
    for _ in 0..150 {
        step(&mut g);
    }
    assert!(g.events.is_empty(), "передал убитый: {:?}", g.events);
    assert_eq!(g.horde.traces.boxes.len(), 1);
}

/// U-05: разума нет, а на звон стекла в районе стаи тела приходят проверить сами.
#[test]
fn pack_checks_a_broken_window_without_a_mind() {
    let mut g = scene(3);
    let b = g.horde.bodies.iter().find(|b| (190.0..830.0).contains(&b.p[0]) && b.p[1] < 10.0).map(|b| b.p).expect("тело на улице");
    let n = horde::around(&g.nav, g.nav.snap(cell(b)).expect("тело стоит на графе"), 1200, 1);
    // Самое дальнее место, откуда звон ещё доходит до тела так, что оно пойдёт проверить: дома вокруг глушат.
    let r = g.rules.sound(Sound::Window).radius;
    let Game { horde, c, rules, nav, .. } = &mut g;
    let at = n.iter().rev().map(|&n| mid(nav.cells[n as usize])).find(|&at| horde.loudness(&c.w, &rules.horde, at, r, b) > rules.horde.hearing.act.check.from + 1.0).expect("место рядом");
    g.sound(at, Sound::Window);
    let mut best = f32::INFINITY;
    let mut checking = 0;
    for _ in 0..600 {
        step(&mut g);
        checking = checking.max(g.horde.bodies.iter().filter(|b| matches!(b.mode, Mode::Look { .. })).count());
        best = g.horde.bodies.iter().map(|b| dist(b.p, at)).fold(best, f32::min);
    }
    // Кому слышно громко, бегут; остальные проверяют втроём. Больше, чем бежит на громкий звук, не срывается никто.
    let most = g.rules.horde.hearing.act.run.most;
    assert!((2..=most).contains(&checking), "проверяют {checking} тел");
    assert!(best < 6.0, "за 20 с никто не дошёл, ближайший в {best}");
}
