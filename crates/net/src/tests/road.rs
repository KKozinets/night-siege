//! Партия, в которую вошли по коду: тот же сервер и те же клиенты, а между ними туннель. Край Cloudflare здесь подставной,
//! с задержкой, разбросом и потерями; настоящий проверяет `.github/workflows/far.yml`.
use super::story::{clear_strip, hull};
use super::*;
use crate::far::fake::{Fake, Road};
use crate::far::{Code, Door, Far, Route};
use sim::Stage;

/// Полтораста миллисекунд туда и обратно, как между странами, и заторы от потерь.
const ABROAD: Road = Road { lag: Duration::from_millis(35), jitter: Duration::from_millis(12), loss: 0.01 };
const NAMES: [&str; 4] = ["Аня", "Боря", "Вера", "Глеб"];

fn code(c: &mut Client) -> Code {
    let t0 = Instant::now();
    loop {
        c.poll(0.01, &Input::default());
        if let Door::Open(code) = c.door() {
            return code;
        }
        assert!(t0.elapsed().as_secs() < 30, "кода нет: {:?}", c.door());
        std::thread::sleep(Duration::from_millis(5));
    }
}
fn caller(c: &Code, route: &Route, k: usize, token: Option<u64>) -> Client {
    Client::through(Far::dial(c, route.clone()).unwrap(), NAMES[k], Rules::standard(), token).known_as(k as u64 + 1)
}
/// Создатель с кодом и гости, все в городе. Номер клиента равен номеру человека.
fn party(f: &Fake, route: &Route, name: &str, seed: u64, n: usize) -> (Inside, Vec<Client>) {
    let inside = Inside::default();
    let mut cs = vec![Client::host(NAMES[0], inside.hosting(name, seed)).unwrap().known_as(1)];
    assert_eq!(cs[0].door(), Door::Shut, "без просьбы лобби в интернет не выходит");
    cs[0].invite_by(route.clone());
    let c = code(&mut cs[0]);
    assert_eq!(f.made(), 1);
    for k in 1..n {
        cs.push(caller(&c, route, k, None));
        wait(&mut cs, "гость вошёл", |cs| cs[k].phase() == Phase::Lobby && cs[0].members().len() == k + 1);
    }
    begin(&mut cs);
    inside.ask(|g| g.horde.bodies.clear());
    (inside, cs)
}
fn cans(cs: &[Client]) -> Vec<u32> {
    cs.iter().map(|c| c.view().me.has(Item::Can)).collect()
}

/// Четверо через туннель: ходят, видят одно и то же, переживают обрыв у Cloudflare и возвращаются по пропуску.
#[test]
fn four_players_through_the_tunnel() {
    let f = Fake::new(ABROAD);
    let (inside, mut cs) = party(&f, &f.route, "через туннель", 2, 4);
    inside.ask(|g| {
        for (k, p) in g.players.iter_mut().enumerate() {
            p.strip();
            p.put(Item::Can, 3 + k as u32, None);
        }
        (100..700).for_each(|x| g.c.w.set([x, 65, 70], B::Brick));
    });
    wait(&mut cs, "вещи и блоки дошли", |cs| cans(cs) == [3, 4, 5, 6] && cs.iter().all(|c| c.city().unwrap().w.get([699, 65, 70]) == B::Brick));
    let from = cs[3].view().me.p;
    let mut far = 0f32;
    for yaw in [0.0, 1.6, 3.1, 4.7] {
        spin(&mut cs, 0.6, |k| Input { go: [0.0, (k == 3) as u8 as f32], yaw, ..Default::default() }, |cs| {
            far = far.max(dist(cs[3].view().me.p, from));
            false
        });
    }
    let t = cs[3].traffic();
    println!("задержка {:.0} мс, сверок {}, поправок {}, худшая {:.2}, {:?}", t.rtt * 1e3, t.checks, t.fixes, t.worst, cs[3].far().unwrap().ways());
    assert!(far > 0.8 && t.fixes * 4 < t.checks, "управление живое: {far}, {t:?}");
    wait(&mut cs, "место одинаково у всех", |cs| dist(cs[3].view().me.p, cs[1].view().others.iter().find(|o| o.k == 3).unwrap().player.p) < 0.1);

    // Cloudflare пропал на десять секунд.
    f.dark(true);
    wait(&mut cs, "гости ждут", |cs| cs[1..].iter().all(|c| c.phase() == Phase::Returning) && matches!(cs[0].door(), Door::Lost(_)));
    assert_eq!(cs[0].phase(), Phase::Playing, "создатель играет дальше");
    f.dark(false);
    wait(&mut cs, "все вернулись сами", |cs| cs.iter().all(|c| c.settled()) && cans(cs) == [3, 4, 5, 6]);

    // У гостя закрылась игра: возвращается по пропуску из файла.
    let ticket = cs[1].ticket().unwrap().to_string();
    drop(cs.remove(1));
    wait(&mut cs, "уход замечен", |cs| cs[0].view().others.iter().any(|o| !o.here));
    let Ticket { to: Place::Far(c), token } = ticket.parse().unwrap() else { panic!("{ticket}") };
    cs.insert(1, caller(&c, &f.route, 1, Some(token)));
    wait(&mut cs, "вернулся на своё место", |cs| cs[1].settled() && cans(cs) == [3, 4, 5, 6]);

    // Новому человеку в идущей партии отвечает сам сервер.
    let mut late = [caller(&c, &f.route, 0, None).known_as(99)];
    wait(&mut late, "партия уже идёт", |l| l[0].phase() == Phase::Lost(Why::Started));
    let bad = Code { secret: "222222".into(), ..c.clone() };
    let mut thief = [caller(&bad, &f.route, 0, None)];
    wait(&mut thief, "чужой не вошёл", |l| l[0].phase() == Phase::Lost(Why::Code(crate::far::Fail::Wrong)));

    drop(cs.remove(0));
    wait(&mut cs, "партия закрыта", |cs| all_in(cs, Phase::Lost(Why::Closed)));
}

/// Создатель сохранил партию, не выходя из неё: гости по коду этого не замечают и играют дальше. Потом партию открывают с
/// этой записи, код уже другой, и каждый получает своего человека таким, каким он был в ту минуту.
#[test]
fn saved_on_the_go_through_the_tunnel() {
    let f = Fake::new(ABROAD);
    let (inside, file, ask) = (Inside::default(), File::default(), Arc::new(AtomicBool::new(false)));
    let (into, now) = (file.clone(), ask.clone());
    // Как `keeper` у игры: снимок между шагами, файл в другом потоке.
    let keep: Keep = Box::new(move |g, seats, _| {
        if now.swap(false, Ordering::Relaxed) {
            let meta = save::Meta { seats: seats.to_vec(), ..save::Meta::new(g, "", 0) };
            let (draft, into) = (save::Draft::new(g, &meta, &save::Blocks::new()).unwrap(), into.clone());
            std::thread::spawn(move || *into.lock().unwrap() = Some(draft.file().unwrap()));
        }
    });
    let enter = |cs: &mut Vec<Client>, order: [usize; 2]| {
        cs[0].invite_by(f.route.clone());
        let c = code(&mut cs[0]);
        for k in order {
            cs.push(caller(&c, &f.route, k, None));
            wait(cs, "гость вошёл", |cs| cs.last().unwrap().phase() == Phase::Lobby);
        }
        begin(cs);
        c
    };
    let mut cs = vec![Client::host(NAMES[0], Hosting { keep: Some(keep), ..inside.hosting("на ходу", 5) }).unwrap().known_as(1)];
    let first = enter(&mut cs, [1, 2]);
    let give = |n: u32| {
        inside.ask(move |g| {
            g.horde.bodies.clear();
            for (k, p) in g.players.iter_mut().enumerate() {
                p.strip();
                p.put(Item::Can, n + k as u32, None);
            }
        })
    };
    give(3);
    wait(&mut cs, "вещи дошли", |cs| cans(cs) == [3, 4, 5]);
    let at: Vec<V3> = cs.iter().map(|c| c.view().me.p).collect();

    ask.store(true, Ordering::Relaxed);
    let (mut last, mut heard, mut worst) = (cs[1].view().time, Instant::now(), 0f32);
    spin(&mut cs, 3.0, |_| Input { go: [0.0, 1.0], ..Default::default() }, |cs| {
        assert!(all_in(cs, Phase::Playing), "партия не прерывалась");
        if cs[1].view().time > last {
            (last, heard) = (cs[1].view().time, Instant::now());
        }
        worst = worst.max(heard.elapsed().as_secs_f32());
        false
    });
    println!("время у гостя стояло самое большее {:.0} мс", worst * 1e3);
    assert!(worst < 0.4, "партия вставала на {worst} с");
    assert!(file.lock().unwrap().is_some(), "файл записан, пока играют");
    give(20);
    wait(&mut cs, "играли дальше", |cs| cans(cs) == [20, 21, 22]);
    drop(cs);

    let mut cs = vec![Client::host(NAMES[0], resume(&inside, &file, 0)).unwrap().known_as(1)];
    wait(&mut cs, "создатель вошёл", |cs| cs[0].phase() == Phase::Lobby);
    let second = enter(&mut cs, [2, 1]);
    assert_ne!(first, second);
    wait(&mut cs, "у каждого своё", |cs| cans(cs) == [3, 5, 4]);
    for (c, k) in cs.iter().zip([0, 2, 1]) {
        assert_eq!(c.view().k, k);
        assert!(dist(c.view().me.p, at[k]) < 0.5, "{k}: {:?} вместо {:?}", c.view().me.p, at[k]);
    }
}

/// Пакеты нашли прямой путь. Туннель умер совсем, создатель получил новый код: игра не прерывалась, а пропуск у гостя уже новый.
#[test]
fn direct_way_outlives_the_tunnel() {
    let f = Fake::new(ABROAD);
    let route = Route { direct: true, ..f.route.clone() };
    let (_inside, mut cs) = party(&f, &route, "прямой путь", 3, 2);
    wait(&mut cs, "прямой путь", |cs| cs[1].far().unwrap().straight());
    let old = code(&mut cs[0]);
    f.forget();
    let mut worst = 0f32;
    let mut last = cs[1].view().time;
    let mut heard = Instant::now();
    let ok = spin(&mut cs, 40.0, still, |cs| {
        assert_eq!(cs[1].phase(), Phase::Playing);
        if cs[1].view().time > last {
            last = cs[1].view().time;
            heard = Instant::now();
        }
        worst = worst.max(heard.elapsed().as_secs_f32());
        matches!(cs[0].door(), Door::Open(c) if c != old) && cs[1].far().unwrap().code() != old
    });
    assert!(ok, "новый код не дошёл: {:?}", cs[0].door());
    assert!(worst < 0.5, "партия стояла {worst} с");
    assert_eq!(cs[1].ticket().unwrap().to, Place::Far(code(&mut cs[0])));
}

/// Финал через туннель: мотор прогрелся, все у самолёта, сцена у всех идёт вместе, итог один.
#[test]
fn finale_through_the_tunnel() {
    let f = Fake::new(ABROAD);
    let (inside, mut cs) = party(&f, &f.route, "финал", 5, 3);
    inside.ask(|g| {
        clear_strip(g);
        g.story.fitted = g.rules.story.needs.iter().map(|n| n.1).collect();
        (g.story.motor, g.story.warm, g.story.lamps) = (true, 0.99, 500.0);
        for (k, at) in hull(g, 3).into_iter().enumerate() {
            let c = cell(at);
            let by = [(1, 0), (-1, 0), (0, 1), (0, -1)].map(|(x, z)| [c[0] + x, c[1], c[2] + z]);
            g.players[k].p = by.into_iter().find(|c| g.nav.at(*c).is_some()).map(mid).unwrap();
        }
    });
    let look = inside.ask(|g| {
        let (p, at) = (g.players[0].p, hull(g, 3)[0]);
        let v = [at[0] - p[0], at[1] - p[1] - 1.62, at[2] - p[2]];
        Input { yaw: math::atan2(-v[0], -v[2]), pitch: math::atan2(v[1], math::hypot(v[0], v[2])), hold: true, ..Default::default() }
    });
    let ok = spin(&mut cs, 60.0, |k| if k == 0 { look } else { still(k) }, |cs| cs.iter().all(|c| c.view().flight.is_some()));
    assert!(ok, "взлёт: {:?}", inside.ask(|g| (g.stage(), g.story.warm, g.players.iter().map(|p| p.act).collect::<Vec<_>>())));
    spin(&mut cs, 3.0, still, |_| false);
    let t: Vec<f32> = cs.iter().map(|c| c.view().flight.as_ref().unwrap().t).collect();
    println!("секунды сцены: {t:?}");
    assert!(t.iter().all(|a| (a - t[0]).abs() < 0.4), "сцена идёт у всех вместе: {t:?}");
    // Пропускают вместе.
    let ok = spin(&mut cs, 60.0, |_| Input { hold: true, ..Default::default() }, |cs| cs.iter().all(|c| c.view().summary.is_some()));
    assert!(ok, "итога нет");
    for c in &cs {
        assert_eq!(c.view().story.as_ref().unwrap().stage, Stage::Flown);
        assert!(c.view().summary.as_ref().unwrap().players.iter().all(|p| p.flown));
    }
}
