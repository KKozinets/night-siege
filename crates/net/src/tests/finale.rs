//! Финальная сцена по сети: все видят одну и ту же секунду, и кто улетел, у всех одинаково, что бы ни случилось с одним из людей.
use super::story::{clear_strip, hull, party};
use super::*;
use sim::{End, Seat, Stage, Takeoff};

/// Мотору осталось греться secs секунд, полоса чистая, всё поставлено, зомби нет.
fn soon(g: &mut Game, secs: f32) {
    g.horde.bodies.clear();
    clear_strip(g);
    g.story.fitted = g.rules.story.needs.iter().map(|n| n.1).collect();
    (g.story.motor, g.story.warm) = (true, 1.0 - secs / g.rules.story.motor.warm);
}
fn flight(c: &Client) -> Option<Takeoff> {
    c.view().flight
}
/// Насколько расходятся секунды сцены у разных людей.
fn apart(cs: &[Client]) -> f32 {
    let t: Vec<f32> = cs.iter().filter_map(flight).map(|f| f.t).collect();
    t.iter().copied().fold(0.0, f32::max) - t.iter().copied().fold(f32::MAX, f32::min)
}

/// Один стоит у самолёта, второй лежит рядом без сил, третий далеко, у четвёртого пропала связь.
fn four_at_takeoff(faults: Option<Faults>) {
    let mut p = party("взлёт", 5, 4, faults);
    let at = p.inside.ask(|g| hull(g, 2));
    p.stand(at);
    p.inside.ask(|g| {
        g.players[1].fallen = Some(90.0);
        g.players[2].p = mid(g.c.start);
        soon(g, 6.0);
    });
    p.cut[3].store(true, Ordering::Relaxed);
    wait(&mut p.cs, "сцена у троих", |cs| cs[..3].iter().all(|c| flight(c).is_some()));
    let who = [Seat::Aboard, Seat::Aboard, Seat::Stayed, Seat::Stayed];
    assert!(p.cs[..3].iter().all(|c| flight(c).unwrap().who == who), "{:?}", flight(&p.cs[0]));
    // Вернувшийся посреди сцены попадает на ту же секунду.
    p.cut[3].store(false, Ordering::Relaxed);
    wait(&mut p.cs, "четвёртый вернулся к сцене", |cs| cs[3].phase() == Phase::Playing && flight(&cs[3]).is_some_and(|f| f.t > 1.0));
    // Занятая машина может на миг задержать сервер или одного из людей. Часы сцены обязаны сойтись сами и секунду держаться вместе.
    let (mut together, mut worst) = (Instant::now(), 0f32);
    let met = spin(&mut p.cs, 15.0, still, |cs| {
        let far = apart(cs);
        worst = worst.max(far);
        if far >= 0.25 {
            together = Instant::now();
        }
        together.elapsed().as_secs_f32() > 1.0
    });
    let real = p.inside.ask(|g| g.flight.unwrap());
    println!("секунды сцены расходились не больше чем на {worst:.3} с, на сервере {:.2}", real.t);
    assert!(met && real.who == who, "не сошлись, расходились на {worst} с");
    assert!(p.cs.iter().all(|c| c.view().story.as_ref().is_some_and(|s| s.stage == Stage::Flown && s.flown == [true, true, false, false])));
    // Трое просят пропустить, четвёртый смотрит: сцена идёт. Попросил и он — итог у всех один.
    spin(&mut p.cs, 2.0, |k| Input { hold: k < 3, ..Default::default() }, |_| false);
    assert!(p.cs.iter().all(|c| c.view().summary.is_none() && (0..4).filter(|k| flight(c).unwrap().voted(*k)).count() == 3), "{:?}", p.cs.iter().map(flight).collect::<Vec<_>>());
    let ok = spin(&mut p.cs, 5.0, |_| Input { hold: true, ..Default::default() }, |cs| cs.iter().all(|c| c.view().summary.is_some()));
    assert!(ok, "итог пришёл всем");
    let sums: Vec<_> = p.cs.iter().map(|c| c.view().summary.clone().unwrap()).collect();
    assert!(sums.iter().all(|s| s == &sums[0] && s.end == End::Won), "{sums:?}");
    assert_eq!(sums[0].players.iter().map(|p| p.flown).collect::<Vec<_>>(), [true, true, false, false]);
}
#[test]
fn finale_is_one_for_four() {
    four_at_takeoff(None);
}
#[test]
fn finale_on_bad_network() {
    four_at_takeoff(Some(Faults { loss: 0.05, twice: 0.05, lag: Duration::from_millis(60), jitter: Duration::from_millis(40) }));
}

/// Создатель вышел посреди сцены: гости досматривают её до конца и видят итог, а не меню. Пропустить её теперь решает каждый сам.
#[test]
fn guests_finish_the_finale_without_the_host() {
    let inside = Inside::default();
    let host = Client::host("Аня", inside.hosting("уходит", 5)).unwrap().known_as(1);
    let port = host.server_port().unwrap();
    let mut cs = vec![host, guest(port, "Боря", 2), guest(port, "Вера", 3)];
    begin(&mut cs);
    inside.ask(|g| {
        let s = mid(g.c.field.stand);
        g.players.iter_mut().for_each(|p| p.p = s);
        soon(g, 2.0);
    });
    wait(&mut cs, "сцена у всех", |cs| cs.iter().all(|c| flight(c).is_some_and(|f| f.t > 1.0)));
    drop(cs.remove(0));
    let was = flight(&cs[0]).unwrap().t;
    spin(&mut cs, 3.0, still, |_| false);
    for c in &cs {
        let f = flight(c).unwrap();
        assert!(c.phase() == Phase::Playing && c.alone() && c.view().summary.is_none(), "{:?}", c.phase());
        assert!(f.t > was + 2.0, "сцена встала на {}", f.t);
    }
    // Боря держит клавишу и видит итог, Вера смотрит дальше.
    let ok = spin(&mut cs, 3.0, |k| Input { hold: k == 0, ..Default::default() }, |cs| cs[0].view().summary.is_some());
    let s = cs[0].view().summary.clone().unwrap();
    assert!(ok && s.end == End::Won && s.players.iter().all(|p| p.flown), "{s:?}");
    assert!(cs[1].view().summary.is_none());
    // Итог никуда не девается, пока на него смотрят.
    spin(&mut cs, 2.0, still, |_| false);
    assert!(cs[0].phase() == Phase::Playing && cs[0].view().summary.is_some());
}
