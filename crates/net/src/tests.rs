//! Сервер и клиенты в одном процессе через 127.0.0.1 и через память. Порты случайные, у каждого ожидания есть предел.
use crate::link::Link;
use crate::proto::*;
use crate::wire::{HERE, Noisy};
use crate::*;
use sim::{Game, Item, Rules};
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use world::*;

const WAIT: f32 = 60.0;

type Job = Box<dyn FnOnce(&mut Game) + Send>;
/// Доступ к игре на сервере: задания исполняет «разум» после очередного тика.
#[derive(Clone, Default)]
struct Inside(Arc<Mutex<Vec<Job>>>);
impl Inside {
    fn setup(&self, name: &str, seed: u64) -> Setup {
        let jobs = self.0.clone();
        let mind: MakeMind = Box::new(move |_| {
            let jobs = jobs.clone();
            Box::new(move |g| {
                g.events.clear();
                // Замок отпускается до заданий: задание может оставить следующее.
                let now = std::mem::take(&mut *jobs.lock().unwrap());
                now.into_iter().for_each(|j| j(g));
            })
        });
        Setup { name: name.into(), seed: Some(seed), port: Some(0), mind: Some(mind), ..Default::default() }
    }
    /// Без ожидания: партия может ещё не идти.
    fn later(&self, f: impl FnOnce(&mut Game) + Send + 'static) {
        self.0.lock().unwrap().push(Box::new(f));
    }
    fn ask<R: Send + 'static>(&self, f: impl FnOnce(&mut Game) -> R + Send + 'static) -> R {
        let (tx, rx) = channel();
        self.later(move |g| tx.send(f(g)).unwrap());
        rx.recv_timeout(Duration::from_secs(30)).expect("сервер исполняет задания")
    }
}

/// Крутит кадры клиентов, пока не выполнится условие.
fn spin(cs: &mut [Client], secs: f32, input: impl Fn(usize) -> Input, mut done: impl FnMut(&mut [Client]) -> bool) -> bool {
    let (t0, mut last) = (Instant::now(), Instant::now());
    while t0.elapsed().as_secs_f32() < secs {
        let dt = last.elapsed().as_secs_f32();
        last = Instant::now();
        for (k, c) in cs.iter_mut().enumerate() {
            c.poll(dt, &input(k));
        }
        if done(cs) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    false
}
fn still(_: usize) -> Input {
    Input::default()
}
fn wait(cs: &mut [Client], what: &str, done: impl FnMut(&mut [Client]) -> bool) {
    let ok = spin(cs, WAIT, still, done);
    assert!(ok, "не дождались: {what}; {:?}", cs.iter().map(|c| c.phase()).collect::<Vec<_>>());
}
fn all_in(cs: &[Client], p: Phase) -> bool {
    cs.iter().all(|c| c.phase() == p)
}

fn local(s: &Server) -> SocketAddr {
    (Ipv4Addr::LOCALHOST, s.port()).into()
}
fn udp() -> Box<dyn Wire> {
    Box::new(Udp::bind([0]).unwrap())
}
fn join(s: &Server, name: &str) -> Client {
    Client::join(local(s), name, Rules::standard()).unwrap()
}
/// Лобби, «Готов» у всех, «Начать», первый снимок.
fn begin(cs: &mut [Client]) {
    let n = cs.len();
    wait(cs, "все в лобби", |cs| all_in(cs, Phase::Lobby) && cs.iter().all(|c| c.members().len() == n));
    let host = cs[0].host_index();
    assert!(cs.iter().all(|c| !c.can_start()), "нельзя начать, пока не все готовы");
    cs.iter_mut().for_each(|c| c.ready(true));
    wait(cs, "все готовы", |cs| cs.iter().any(|c| c.can_start()));
    let k = cs.iter().position(|c| c.my_index() == host).unwrap();
    assert!(cs.iter().enumerate().all(|(i, c)| c.can_start() == (i == k)), "начинает только создатель");
    cs[k].start();
    wait(cs, "партия началась", |cs| all_in(cs, Phase::Playing) && cs.iter().all(|c| c.view().time > 0.2));
}
fn same_worlds(cs: &[Client]) -> bool {
    let b = |c: &Client| c.city().map(|c| c.w.b.as_ptr());
    assert!(b(&cs[0]).is_some());
    cs.windows(2).all(|p| p[0].city().unwrap().w.b == p[1].city().unwrap().w.b)
}

/// Партия на двоих: старт рядом, ходьба видна другому, мир одинаков, нажатия исполняются ровно один раз.
fn two_players(seed: u64, faults: Option<Faults>) {
    let inside = Inside::default();
    let s = Server::start(inside.setup("двое", seed)).unwrap();
    let mut cs: Vec<Client> = ["Аня", "Боря"]
        .iter()
        .enumerate()
        .map(|(k, n)| {
            let wire = match faults {
                Some(f) => Box::new(Noisy::new(udp(), f, seed + k as u64)),
                None => udp(),
            };
            Client::over(wire, local(&s), n, Rules::standard(), None)
        })
        .collect();
    begin(&mut cs);
    let who: Vec<usize> = cs.iter().map(|c| c.view().k).collect();
    assert!(dist(cs[0].view().me.p, cs[1].view().me.p) < 12.0, "появляются рядом");
    assert_eq!(cs[0].view().others[0].name, "Боря");

    // Большая правка мира и бутылки в сумку.
    let k = who[0];
    let put = inside.ask(move |g| {
        g.players[k].bag[Item::Bottle as usize] = 40;
        g.say(k, "проверка связи");
        g.players[k].journal.push(("записка".into(), Some([1, 2, 3])));
        let mut n = 0;
        for x in 300..340 {
            for z in 300..330 {
                g.c.w.set([x, 60, z], if (x + z) % 2 == 0 { B::Brick } else { B::Snow });
                n += 1;
            }
        }
        n
    });
    assert_eq!(put, 1200);
    wait(&mut cs, "сумка, журнал и блоки дошли", |cs| {
        let v = cs[0].view();
        v.me.has(Item::Bottle) == 40 && !v.me.journal.is_empty() && cs.iter().all(|c| c.city().unwrap().w.get([339, 60, 329]) == B::Brick)
    });
    assert!(cs[0].view().me.log.iter().any(|l| l.1 == "проверка связи"));
    assert!(cs[1].view().me.log.iter().all(|l| l.1 != "проверка связи"), "чужие сообщения не приходят");
    assert!(cs[1].view().me.journal.is_empty(), "чужие записки не приходят");
    assert!(cs[0].take_dirty().len() >= 1200);

    // Десять бросков в разных кадрах — ровно десять бутылок.
    let mut heard = 0;
    for n in 0..10 {
        let first = std::cell::Cell::new(true);
        spin(&mut cs, 0.12, |k| Input { throw: k == 0 && first.replace(false), pitch: 0.4, yaw: n as f32, ..Default::default() }, |_| false);
        heard += cs[1].take_fx().len();
    }
    wait(&mut cs, "броски дошли", |cs| cs[0].view().me.has(Item::Bottle) <= 30);
    spin(&mut cs, 1.0, still, |_| false);
    assert_eq!(cs[0].view().me.has(Item::Bottle), 30, "нажатие потеряно или повторено");
    assert!(heard > 0, "броски слышно другому");

    // Ходьба: своё движение предсказано, чужое видно.
    let from = cs[0].view().me.p;
    let mut far = 0f32;
    for yaw in [0.0, 1.6, 3.1, 4.7] {
        spin(&mut cs, 0.7, |k| Input { go: [0.0, if k == 0 { 1.0 } else { 0.0 }], yaw, ..Default::default() }, |cs| {
            far = far.max(dist(cs[0].view().me.p, from));
            false
        });
    }
    assert!(far > 0.8, "игрок ходит: {far}");
    wait(&mut cs, "место игрока одинаково у всех", |cs| dist(cs[0].view().me.p, cs[1].view().others[0].player.p) < 0.1);
    let real = inside.ask(move |g| g.players[k].p);
    assert!(dist(real, cs[0].view().me.p) < 0.1, "место на сервере {real:?}, у клиента {:?}", cs[0].view().me.p);
    wait(&mut cs, "миры одинаковы", |cs| same_worlds(cs));
    let t = cs[0].traffic();
    println!("сверок {}, поправок {}, худшая {:.2}, задержка {:.0} мс", t.checks, t.fixes, t.worst, t.rtt * 1e3);
    assert!(t.checks > 60);
    assert!(t.fixes * 4 < t.checks, "предсказание сходится: {t:?}");
}

#[test]
fn two_players_on_udp() {
    two_players(5, None);
}

/// Потери, повторы, задержка 120–200 мс туда и обратно и перестановка пакетов.
#[test]
fn two_players_on_bad_network() {
    two_players(6, Some(Faults { loss: 0.08, twice: 0.1, lag: Duration::from_millis(60), jitter: Duration::from_millis(40) }));
}

/// Самодельный клиент: говорит на том же протоколе, но что хочет.
struct Fake {
    wire: Box<dyn Wire>,
    to: SocketAddr,
    link: Option<Link>,
    key: u64,
    bye: Option<Why>,
    last: Option<State>,
}
impl Fake {
    fn new(s: &Server) -> Self {
        Fake { wire: udp(), to: local(s), link: None, key: 0, bye: None, last: None }
    }
    fn send(&mut self, p: &Packet) {
        self.wire.send(self.to, &pack(p));
    }
    fn hello(&mut self, gen_version: u32) {
        self.send(&Packet::Hello(Hello { nonce: 1, name: "Обманщик".into(), token: None, gen_version, rules: rules_hash(&Rules::standard()) }));
    }
    /// Приём и отправка; возвращает сообщения сервера.
    fn poll(&mut self, body: Body) -> Vec<Msg> {
        let mut out = vec![];
        let now = Instant::now();
        while let Some((_, b)) = self.wire.recv() {
            match unpack(&b) {
                Got::Ours(Packet::Welcome { key, .. }) if self.link.is_none() => (self.key, self.link) = (key, Some(Link::new(key, now))),
                Got::Ours(Packet::Refuse { why, .. } | Packet::Bye { why, .. }) => self.bye = Some(why),
                Got::Ours(Packet::Data(d)) if d.key == self.key => {
                    if let Some(l) = &mut self.link {
                        l.take(now, &d).unwrap();
                        while let Some(m) = l.read(MAX_MSG).unwrap() {
                            out.push(m);
                        }
                    }
                    if let Body::State(s) = d.body {
                        self.last = Some(*s);
                    }
                }
                Got::Foreign { .. } => self.bye = Some(Why::Version),
                _ => {}
            }
        }
        if let Some(l) = &mut self.link {
            let b = l.wrap(now, 200, |_| body);
            self.wire.send(self.to, &b);
        }
        out
    }
    fn refused(&mut self) -> Why {
        for _ in 0..2000 {
            self.poll(Body::None);
            if let Some(w) = self.bye {
                return w;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("отказ не пришёл");
    }
}

/// Четверо играют; пятый, чужая версия, чужие данные и вошедший посреди партии получают понятный отказ; мусор на порт не мешает.
#[test]
fn four_players_and_strangers() {
    let inside = Inside::default();
    let s = Server::start(inside.setup("четверо", 7)).unwrap();
    let mut cs: Vec<Client> = ["Аня", "Боря", "Боря", "\u{7}Вера\n"].iter().map(|n| join(&s, n)).collect();
    wait(&mut cs, "четверо в лобби", |cs| cs.iter().all(|c| c.members().len() == 4));
    let mut names: Vec<&str> = cs[0].members().iter().map(|m| m.name.as_str()).collect();
    names.sort();
    assert_eq!(names, ["Аня", "Боря", "Боря 2", "Вера"]);

    let mut fifth = [join(&s, "Пятый")];
    wait(&mut fifth, "пятому отказано", |c| c[0].phase() == Phase::Lost(Why::Full));
    let mut rules = Rules::standard();
    rules.needs.hunger *= 2.0;
    let mut other = [Client::join(local(&s), "Другие данные", rules).unwrap()];
    wait(&mut other, "отказ из-за данных", |c| c[0].phase() == Phase::Lost(Why::Rules));
    let mut f = Fake::new(&s);
    f.hello(GEN + 1);
    assert_eq!(f.refused(), Why::Generator);
    let mut f = Fake::new(&s);
    let mut old = pack(&Packet::Hello(Hello { nonce: 1, name: String::new(), token: None, gen_version: GEN, rules: 0 }));
    old[2] ^= 0x55;
    f.wire.send(f.to, &old);
    assert_eq!(f.refused(), Why::Version);

    begin(&mut cs);
    let at: Vec<V3> = cs.iter().map(|c| c.view().me.p).collect();
    assert!(at.iter().all(|a| dist(*a, at[0]) < 12.0), "все рядом: {at:?}");
    let mut ks: Vec<usize> = cs.iter().map(|c| c.view().k).collect();
    ks.sort();
    assert_eq!(ks, [0, 1, 2, 3]);
    let mut late = [join(&s, "Опоздавший")];
    wait(&mut late, "посреди партии не войти", |c| c[0].phase() == Phase::Lost(Why::Started));

    // Пять секунд игры под потоком мусора: и случайные байты, и испорченные настоящие пакеты.
    let (mut junk, mut r) = (udp(), Rng::new(1));
    let good = pack(&Packet::Data(Data { key: 1, stamp: 2, echo: 3, held: 4, at: 5, ack: 6, chunk: vec![7; 40], body: Body::Moves { first: 1, list: vec![Move::default(); 9] } }));
    let mut seen: Map<u16, V3> = Map::default();
    let mut last = Instant::now();
    spin(&mut cs, 5.0, |k| Input { go: [0.3, 1.0], yaw: k as f32 * 1.5, run: true, ..Default::default() }, |cs| {
        for _ in 0..20 {
            let mut b = if r.chance(0.5) { good.clone() } else { (0..r.range(0, 1400)).map(|_| r.next() as u8).collect() };
            if !b.is_empty() {
                let k = r.range(0, b.len() as i32) as usize;
                b[k] = r.next() as u8;
            }
            junk.send(local(&s), &b);
        }
        // Тела не дальше предела и двигаются без скачков.
        let v = cs[0].view();
        let dt = last.elapsed().as_secs_f32();
        last = Instant::now();
        for b in &v.bodies {
            assert!(dist(b.p, v.me.p) <= SIGHT + 10.0);
            if let Some(p) = seen.insert(b.id, b.p) {
                assert!(dist(p, b.p) < 0.7 + dt * 15.0, "тело {} прыгнуло на {}", b.id, dist(p, b.p));
            }
        }
        false
    });
    assert!(all_in(&cs, Phase::Playing));
    assert!(!cs[0].view().bodies.is_empty());
    let st = s.stats();
    let secs = st.ticks as f32 * DT;
    let kbit = st.sent.map(|b| b as f32 * 8.0 / 1000.0 / secs);
    println!("кбит/с каждому {kbit:.0?}, пик {} кбит, тик {:?}, из него игра {:?}, худший {:?}", st.peak * 8 / 1000, st.tick_avg, st.step_avg, st.tick_max);
    assert!(kbit.iter().all(|k| (5.0..300.0).contains(k)));
    // Игрок ушёл: партия продолжается, остальные это видят.
    let gone = cs.pop().unwrap().view().k;
    wait(&mut cs, "уход замечен", |cs| cs.iter().all(|c| c.view().others.iter().any(|o| o.k == gone && !o.here)));
}

/// Клиент с другим миром уходит с понятной причиной, остальные возвращаются в лобби и могут начать без него.
/// Потом другой обманщик шлёт впятеро больше ввода, чем положено, и не становится быстрее.
#[test]
fn cheaters() {
    let inside = Inside::default();
    let s = Server::start(inside.setup("обман", 8)).unwrap();
    let mut cs = vec![join(&s, "Аня")];
    wait(&mut cs, "создатель в лобби", |cs| cs[0].phase() == Phase::Lobby);
    let run = |cs: &mut Vec<Client>, right: bool| {
        let mut f = Fake::new(&s);
        f.hello(GEN);
        cs[0].ready(true);
        let (mut started, mut n, mut from) = (false, 0u32, None);
        let t0 = Instant::now();
        while f.bye.is_none() && t0.elapsed().as_secs() < 60 {
            spin(cs, 0.03, still, |_| false);
            // Пять тиков ввода вместо одного, с невозможными числами в углах.
            let list = vec![Move::new(&Input { go: [0.0, 1.0], ..Default::default() }); 5];
            let body = if f.last.is_some() { Body::Moves { first: n * 5 + 1, list } } else { Body::None };
            n += f.last.is_some() as u32;
            let welcome = f.link.is_some();
            for m in f.poll(body) {
                if let Msg::Load { seed } = m {
                    let hash = if right { cs_hash(seed) } else { 1 };
                    f.link.as_mut().unwrap().push(&Ask::Built { seed, hash });
                }
            }
            if !welcome && let Some(l) = &mut f.link {
                l.push(&Ask::Ready(true));
            }
            if !started && cs[0].members().len() == 2 && cs[0].can_start() {
                cs[0].start();
                started = true;
            }
            if let Some(st) = &f.last {
                let (from, t) = *from.get_or_insert_with(|| (me(st), st.time));
                let v = dist(from, me(st)) / (st.time - t).max(0.5);
                assert!(v < 5.7, "обманщик бежит {v} блоков/с");
                if st.time - t > 3.0 {
                    return None;
                }
            }
        }
        f.bye
    };
    fn cs_hash(seed: u64) -> u64 {
        crate::server::world_hash(&citygen::City::new(seed).w)
    }
    fn me(s: &State) -> V3 {
        let mut p = sim::Player::new([0.0; 3], &Rules::standard());
        s.me.put(&mut p);
        p.p
    }
    assert_eq!(run(&mut cs, false), Some(Why::World));
    let mut news = vec![];
    wait(&mut cs, "снова в лобби", |cs| {
        news.extend(cs[0].take_news());
        cs[0].phase() == Phase::Lobby && cs[0].members().len() == 1 && news.iter().any(|n| matches!(n, News::Cancelled(t) if t.contains("Обманщик")))
    });
    assert!(!cs[0].members()[0].ready, "готовность сброшена");
    assert_eq!(run(&mut cs, true), None);
}

/// Провод, который можно перерезать.
struct Cut(Box<dyn Wire>, Arc<AtomicBool>);
impl Wire for Cut {
    fn send(&mut self, to: SocketAddr, data: &[u8]) {
        if !self.1.load(Ordering::Relaxed) {
            self.0.send(to, data);
        }
    }
    fn recv(&mut self) -> Option<(SocketAddr, Vec<u8>)> {
        self.0.recv().filter(|_| !self.1.load(Ordering::Relaxed))
    }
}

/// Игра упала и запущена снова (пропуск), потом пропала сеть (сам): то же место, те же вещи, тот же мир.
#[test]
fn drop_and_return() {
    let inside = Inside::default();
    let s = Server::start(inside.setup("возврат", 2)).unwrap();
    let mut cs = vec![join(&s, "Аня"), join(&s, "Боря")];
    begin(&mut cs);
    let k = cs[1].view().k;
    inside.ask(move |g| {
        g.players[k].bag[Item::Can as usize] = 7;
        g.players[k].journal.push(("до обрыва".into(), None));
    });
    wait(&mut cs, "вещи дошли", |cs| cs[1].view().me.has(Item::Can) == 7);

    let ticket: Ticket = cs[1].ticket().unwrap().to_string().parse().unwrap();
    cs.pop();
    wait(&mut cs, "уход замечен", |cs| !cs[0].view().others[0].here);
    let t = cs[0].view().time;
    let changed = |cs: &Client, x| cs.city().is_some_and(|c| c.w.get([x, 65, 70]) == B::Brick);
    inside.ask(|g| (100..700).for_each(|x| g.c.w.set([x, 65, 70], B::Brick)));
    spin(&mut cs, 1.0, still, |_| false);
    assert!(cs[0].view().time > t + 0.5, "партия идёт без ушедшего");
    let cut = Arc::new(AtomicBool::new(false));
    cs.push(Client::over(Box::new(Cut(udp(), cut.clone())), ticket.addr, "Боря", Rules::standard(), Some(ticket.token)));
    let back = |cs: &mut [Client]| {
        let v = cs[1].view();
        cs[1].phase() == Phase::Playing && v.k == k && v.me.has(Item::Can) == 7 && v.me.journal.len() == 1 && v.time > 0.0
    };
    let t0 = Instant::now();
    wait(&mut cs, "вернулся по пропуску", back);
    println!("вход в идущую партию занял {:?}", t0.elapsed());
    wait(&mut cs, "видит изменения", |cs| changed(&cs[1], 699) && same_worlds(cs));

    cut.store(true, Ordering::Relaxed);
    wait(&mut cs, "обрыв замечен", |cs| cs[1].phase() == Phase::Returning && !cs[0].view().others[0].here);
    inside.ask(|g| (700..900).for_each(|x| g.c.w.set([x, 65, 70], B::Brick)));
    cut.store(false, Ordering::Relaxed);
    wait(&mut cs, "вернулся сам", back);
    wait(&mut cs, "видит новые изменения", |cs| changed(&cs[1], 899) && same_worlds(cs) && cs[0].view().others[0].here);
    // После возвращения управление работает.
    let from = cs[1].view().me.p;
    let mut far = 0f32;
    for yaw in [0.0, 1.6, 3.1, 4.7] {
        spin(&mut cs, 0.5, |k| Input { go: [0.0, k as f32], yaw, ..Default::default() }, |cs| {
            far = far.max(dist(cs[1].view().me.p, from));
            false
        });
    }
    assert!(far > 0.5, "двигается: {far}");
    // Создатель закрыл сервер.
    drop(s);
    wait(&mut cs, "сервер закрыт", |cs| all_in(cs, Phase::Lost(Why::Closed)));
}

/// 2240 движущихся тел вокруг игрока: трафик в пределах M-04, ближние тела обновляются чаще дальних.
#[test]
fn crowd_fits_the_wire() {
    let inside = Inside::default();
    let s = Server::start(inside.setup("толпа", 4)).unwrap();
    let mut cs = vec![join(&s, "Аня"), join(&s, "Боря")];
    begin(&mut cs);
    inside.ask(|g| {
        let start = mid(g.c.start);
        let (mut bodies, mut groups) = (vec![], vec![]);
        for _ in 0..5 {
            let Game { horde, c, nav, links, boards, rng, events, fx, time, .. } = g;
            let shift = groups.len();
            horde.populate(&mut horde::Env { city: c, nav, links, boards, rng, events, fx, time: *time }, start);
            for mut b in horde.bodies.drain(..) {
                b.group += shift;
                bodies.push(b);
            }
            groups.append(&mut horde.groups);
        }
        (g.horde.bodies, g.horde.groups) = (bodies, groups);
    });
    // Каждый тик тела расставляются по кругам от 12 до 140 блоков и идут по ним.
    fn dance(g: &mut Game, inside: Inside, n: u32) {
        let me = g.players[0].p;
        g.players.iter_mut().for_each(|p| p.hp = 100.0);
        for (i, b) in g.horde.bodies.iter_mut().enumerate() {
            let r = 12.0 + (i % 129) as f32;
            let (s, c) = math::sin_cos(i as f32 * 2.4 + n as f32 * DT * 3.0 / r);
            b.p = [me[0] + s * r, 40.0, me[2] + c * r];
        }
        let next = inside.clone();
        inside.later(move |g| dance(g, next, n + 1));
    }
    let next = inside.clone();
    inside.later(move |g| dance(g, next, 0));
    spin(&mut cs, 1.0, still, |_| false);
    let (a, t0) = (s.stats(), Instant::now());
    let (mut near, mut frames) = (0.0, 0);
    spin(&mut cs, 4.0, still, |cs| {
        let v = cs[0].view();
        near += v.bodies.iter().filter(|b| dist(b.p, v.me.p) < 60.0).map(|b| b.speed).sum::<f32>() / v.bodies.iter().filter(|b| dist(b.p, v.me.p) < 60.0).count().max(1) as f32;
        frames += 1;
        false
    });
    let (b, secs) = (s.stats(), t0.elapsed().as_secs_f32());
    let kbit = (b.sent[0] - a.sent[0]) as f32 * 8.0 / 1000.0 / secs;
    println!("тел в снимке {}, {kbit:.0} кбит/с, пик {} кбит, скорость ближних {:.2} вместо 3, тик {:?}, из него игра {:?}, худший {:?}", cs[0].view().bodies.len(), b.peak * 8 / 1000, near / frames as f32, b.tick_avg, b.step_avg, b.tick_max);
    assert!(kbit <= 300.0, "{kbit} кбит/с");
    assert!(cs[0].view().bodies.len() > 2000);
    assert!((near / frames as f32 - 3.0).abs() < 1.0);
}

/// Одиночная игра через память: старт без лобби, пауза, конец и новая партия.
#[test]
fn solo_in_memory() {
    let inside = Inside::default();
    let mut cs = vec![Client::solo("Один", inside.setup("", 3)).unwrap()];
    assert_eq!(cs[0].server_port(), Some(0), "сеть не трогается");
    assert!(cs[0].ticket().is_none());
    wait(&mut cs, "партия началась", |cs| cs[0].phase() == Phase::Playing && cs[0].view().time > 0.3);
    let hint = |cs: &[Client]| cs[0].view().hint.clone();
    cs[0].pause(true);
    spin(&mut cs, 0.3, still, |_| false);
    let t = cs[0].view().time;
    spin(&mut cs, 0.5, still, |_| false);
    assert_eq!(cs[0].view().time, t, "на паузе время стоит");
    cs[0].pause(false);
    wait(&mut cs, "после паузы идёт", |cs| cs[0].view().time > t + 0.3);
    // Дверь перед лицом: подсказка приходит, E открывает ровно один раз.
    let door = inside.ask(|g| {
        let me = g.players[0].p;
        let c = cell(me);
        (0..3).for_each(|y| g.c.w.set([c[0], c[1] + y, c[2] - 2], if y < 2 { B::Door } else { B::Panel }));
        (0..3).for_each(|y| g.c.w.set([c[0], c[1] + y, c[2] - 1], B::Air));
        [c[0], c[1], c[2] - 2]
    });
    wait(&mut cs, "подсказка о двери", |cs| hint(cs).is_some_and(|h| h.contains("открыть")));
    assert!(cs[0].target().is_some());
    let (sun, seen) = inside.ask(|g| (g.sun(), g.visible(0)));
    assert_eq!((cs[0].view().sun, cs[0].view().visible), (sun, seen));
    let first = std::cell::Cell::new(true);
    spin(&mut cs, 1.0, |_| Input { press: first.replace(false), ..Default::default() }, |_| false);
    assert_eq!(cs[0].city().unwrap().w.get(door), B::DoorOpen);
    assert!(cs[0].take_fx().iter().any(|f| f.0 == Fx::Door));

    inside.ask(|g| g.players[0].hp = -5.0);
    wait(&mut cs, "конец партии", |cs| cs[0].view().end == Some(sim::End::Taken) && cs[0].view().me.down);
    cs[0].again();
    wait(&mut cs, "новая партия", |cs| cs[0].phase() == Phase::Playing && cs[0].view().end.is_none() && cs[0].view().time > 0.0 && !cs[0].view().me.down);
    assert_eq!(cs[0].city().unwrap().w.get(door), citygen::City::new(3).w.get(door), "мир новой партии чистый");
}

/// Лобби видно без ввода адреса, по нему можно войти, закрытое исчезает.
#[test]
fn lobby_is_found_and_disappears() {
    let mut host = vec![Client::host("Хозяин", Inside::default().setup("поиск 4815", 1)).unwrap()];
    let mut finder = Finder::new().unwrap();
    let mut found = None;
    wait(&mut host, "лобби найдено", |_| {
        found = finder.poll().iter().find(|f| f.name == "поиск 4815" && f.players == 1).cloned();
        found.is_some()
    });
    let f = found.unwrap();
    assert!(f.can_join() && f.max == 4);
    host.push(Client::join(f.addr, "Гость", Rules::standard()).unwrap());
    wait(&mut host, "гость вошёл, список обновился", |cs| cs[1].members().len() == 2 && finder.poll().iter().any(|l| l.id == f.id && l.players == 2));
    assert_eq!(host[1].host_index(), 0);
    assert!(host[1].my_index() == 1 && host[0].ticket().is_none());
    host.remove(0);
    wait(&mut host, "гость узнал", |cs| cs[0].phase() == Phase::Lost(Why::Closed));
    let t0 = Instant::now();
    while finder.poll().iter().any(|l| l.id == f.id) {
        assert!(t0.elapsed().as_secs() < 20, "закрытое лобби осталось в списке");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Сервера нет: вход заканчивается понятной ошибкой, а не ожиданием. Клиент можно держать в общем состоянии Bevy.
#[test]
fn nobody_answers() {
    fn shared<T: Send + Sync + 'static>(_: &T) {}
    let port = Udp::bind([0]).unwrap().port().unwrap();
    let mut c = [Client::join((Ipv4Addr::LOCALHOST, port).into(), "Аня", Rules::standard()).unwrap()];
    shared(&c[0]);
    shared(&Finder::new().unwrap());
    wait(&mut c, "сервер молчит", |c| c[0].phase() == Phase::Lost(Why::Silent));
    let (a, mut b) = pipe();
    let mut c = [Client::over(Box::new(a), HERE, "Аня", Rules::standard(), None)];
    spin(&mut c, 0.1, still, |_| false);
    assert!(b.recv().is_some());
}
