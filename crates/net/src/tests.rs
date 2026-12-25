//! Сервер и клиенты в одном процессе через 127.0.0.1 и через память. Порты случайные, у каждого ожидания есть предел.
use crate::find::PORTS;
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

mod story;

const WAIT: f32 = 60.0;

type Job = Box<dyn FnOnce(&mut Game) + Send>;
/// Доступ к игре на сервере: задания исполняет «разум» после очередного тика.
#[derive(Clone, Default)]
struct Inside(Arc<Mutex<Vec<Job>>>);
impl Inside {
    fn hosting(&self, name: &str, seed: u64) -> Hosting {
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
        let setup = sim::Setup::new(seed, &Rules::standard());
        Hosting { name: name.into(), setup, same_city: true, secret: Some(0), port: Some(0), mind: Some(mind), ..Default::default() }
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
    cs.windows(2).all(|p| p[0].city().unwrap().w.same(&p[1].city().unwrap().w))
}

/// Партия на двоих: старт рядом, ходьба видна другому, мир одинаков, нажатия исполняются ровно один раз.
fn two_players(seed: u64, faults: Option<Faults>) {
    let inside = Inside::default();
    let s = Server::start(inside.hosting("двое", seed)).unwrap();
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
        v.me.has(Item::Bottle) == 40 && v.me.journal.len() == 2 && cs.iter().all(|c| c.city().unwrap().w.get([339, 60, 329]) == B::Brick)
    });
    assert!(cs[0].view().me.log.iter().any(|l| l.1 == "проверка связи"));
    assert!(cs[1].view().me.log.iter().all(|l| l.1 != "проверка связи"), "чужие сообщения не приходят");
    assert_eq!(cs[1].view().me.journal.len(), 1, "письмо лётчика и ничего чужого");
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

/// Присоединившегося перила держат так же, как создателя: ни у него на экране, ни на сервере он сам на них не поднимается.
#[test]
fn a_railing_holds_a_guest() {
    let inside = Inside::default();
    let s = Server::start(inside.hosting("балкон", 5)).unwrap();
    let mut cs = vec![join(&s, "Аня"), join(&s, "Боря")];
    begin(&mut cs);
    let k = cs[1].view().k;
    inside.ask(move |g| {
        for x in 300..320 {
            for z in 300..304 {
                g.c.w.set([x, 60, z], B::Concrete);
            }
            g.c.w.set([x, 61, 300], B::Iron);
        }
        g.players[k].p = [310.5, 61.0, 302.5];
    });
    wait(&mut cs, "гость на балконе", |cs| cs[1].city().unwrap().w.get([319, 61, 300]) == B::Iron && dist(cs[1].view().me.p, [310.5, 61.0, 302.5]) < 0.05);
    let mut top = 0f32;
    let go = |n: usize| Input { go: [0.0, if n == 1 { 1.0 } else { 0.0 }], ..Default::default() };
    spin(&mut cs, 1.5, go, |cs| {
        top = top.max(cs[1].view().me.p[1]);
        false
    });
    let real = inside.ask(move |g| g.players[k].p);
    assert!(top < 61.01 && real[1] == 61.0 && (real[2] - 301.3).abs() < 0.15, "поднялся до {top}, на сервере {real:?}");
    assert!(dist(real, cs[1].view().me.p) < 0.05);
    // Прыжком через перила перебираются.
    let ok = spin(&mut cs, 2.0, |n| Input { jump: n == 1, ..go(n) }, |cs| cs[1].view().me.p[2] < 300.7);
    assert!(ok, "прыжком не перебрался: {:?}", cs[1].view().me.p);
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
        self.send(&Packet::Hello(Hello { nonce: 1, name: "Обманщик".into(), id: 1, token: None, gen_version, rules: Rules::standard().print }));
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
    let s = Server::start(inside.hosting("четверо", 7)).unwrap();
    let mut cs: Vec<Client> = ["Аня", "Боря", "Боря", "\u{7}Вера\n"].iter().map(|n| join(&s, n)).collect();
    wait(&mut cs, "четверо в лобби", |cs| cs.iter().all(|c| c.members().len() == 4));
    let mut names: Vec<&str> = cs[0].members().iter().map(|m| m.name.as_str()).collect();
    names.sort();
    assert_eq!(names, ["Аня", "Боря", "Боря 2", "Вера"]);

    let mut fifth = [join(&s, "Пятый")];
    wait(&mut fifth, "пятому отказано", |c| c[0].phase() == Phase::Lost(Why::Full));
    let mut rules = Rules::standard();
    rules.print ^= 1;
    let mut other = [Client::join(local(&s), "Другие данные", rules).unwrap()];
    wait(&mut other, "отказ из-за данных", |c| c[0].phase() == Phase::Lost(Why::Rules));
    let mut f = Fake::new(&s);
    f.hello(GEN + 1);
    assert_eq!(f.refused(), Why::Generator);
    let mut f = Fake::new(&s);
    let mut old = pack(&Packet::Hello(Hello { nonce: 1, name: String::new(), id: 1, token: None, gen_version: GEN, rules: 0 }));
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
    let good = pack(&Packet::Data(Data { key: 1, stamp: 2, echo: 3, held: 4, at: 5, ack: 6, chunk: vec![7; 40], body: Body::Moves { first: 1, seen: 0, list: vec![Move::default(); 9] } }));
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
    let s = Server::start(inside.hosting("обман", 8)).unwrap();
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
            let body = if f.last.is_some() { Body::Moves { first: n * 5 + 1, seen: u32::MAX, list } } else { Body::None };
            n += f.last.is_some() as u32;
            let welcome = f.link.is_some();
            for m in f.poll(body) {
                if let Msg::Load { seed, .. } = m {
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
        crate::server::city_print(&citygen::City::new(seed))
    }
    fn me(s: &State) -> V3 {
        let r = Rules::standard();
        let mut p = sim::Player::new([0.0; 3], &r);
        s.me.put(&mut p, &r);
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

/// Список побега один на всех: взял один, видят оба, письмо есть у каждого. Кто вернулся после обрыва, видит то же самое.
#[test]
fn list_is_shared() {
    let inside = Inside::default();
    let s = Server::start(inside.hosting("список", 1)).unwrap();
    let mut cs = vec![join(&s, "Аня"), join(&s, "Боря")];
    begin(&mut cs);
    let (a, b) = (cs[0].view().k, cs[1].view().k);
    let letter = cs[0].city().unwrap().field.letter.clone();
    wait(&mut cs, "письмо у обоих", |cs| cs.iter().all(|c| c.view().me.journal.first().is_some_and(|n| n.0 == letter)));

    // Двое берут разные вещи одновременно.
    let relics = cs[0].city().unwrap().field.relics.clone();
    let at = [citygen::Need::Magneto, citygen::Need::Battery].map(|n| relics.iter().position(|r| r.need == n).unwrap());
    let spots = at.map(|i| relics[i].at);
    inside.ask(move |g| {
        g.horde.bodies.clear();
        for (k, c) in [(a, spots[0]), (b, spots[1])] {
            g.players[k].p = [c[0] as f32 + 0.5, c[1] as f32, c[2] as f32 + 0.5];
        }
    });
    let down = |_: usize| Input { pitch: -1.5, press: true, ..Default::default() };
    let both = |c: &Client| c.view().story.as_ref().is_some_and(|v| v.found[at[0]] == Some(a as u8) && v.found[at[1]] == Some(b as u8) && v.held.len() == 2);
    assert!(spin(&mut cs, WAIT, down, |cs| cs.iter().all(both)), "{:?}", cs[0].view().story);
    assert_eq!(cs[0].view().story, cs[1].view().story);

    // Боря пропал: его аккумулятор лежит на земле, и на карте есть его место. Вернулся — список тот же.
    let ticket: Ticket = cs[1].ticket().unwrap().to_string().parse().unwrap();
    cs.pop();
    wait(&mut cs, "вещь осталась в городе", |cs| cs[0].view().story.as_ref().is_some_and(|v| v.held.len() == 1 && v.marks.iter().any(|m| m.0 == citygen::Need::Battery && dist(mid(m.1), mid(spots[1])) < 3.0)));
    cs.push(Client::over(udp(), ticket.addr, "Боря", Rules::standard(), Some(ticket.token)));
    wait(&mut cs, "вернулся к тому же списку", |cs| cs[1].phase() == Phase::Playing && cs[1].view().story.is_some() && cs[1].view().story == cs[0].view().story);
    assert!(cs[1].view().me.journal.first().is_some_and(|n| n.0 == letter));
}

/// Игра упала и запущена снова (пропуск), потом пропала сеть (сам): то же место, те же вещи, тот же мир.
#[test]
fn drop_and_return() {
    let inside = Inside::default();
    let s = Server::start(inside.hosting("возврат", 2)).unwrap();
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
        cs[1].phase() == Phase::Playing && v.k == k && v.me.has(Item::Can) == 7 && v.me.journal.len() == 2 && v.time > 0.0
    };
    let t0 = Instant::now();
    wait(&mut cs, "вернулся по пропуску", back);
    println!("вход в идущую партию занял {:?}", t0.elapsed());
    wait(&mut cs, "видит изменения", |cs| changed(&cs[1], 699) && same_worlds(cs));

    cut.store(true, Ordering::Relaxed);
    wait(&mut cs, "обрыв замечен", |cs| cs[1].phase() == Phase::Returning && !cs[0].view().others[0].here);
    inside.ask(|g| (700..900).for_each(|x| g.c.w.set([x, 65, 70], B::Brick)));
    let left = cs[1].patience();
    assert!(left > 100.0 && left <= 120.0 && cs[0].patience() == 0.0 && !cs[1].settled(), "ждём ещё {left}");
    cut.store(false, Ordering::Relaxed);
    wait(&mut cs, "вернулся сам", |cs| {
        // Показывать нечего, пока не пришла сумка: иначе игра объявит старые вещи находками.
        let v = cs[1].view();
        assert!(!cs[1].settled() || v.me.has(Item::Can) == 7 && v.me.journal.len() == 2, "сумка ещё не пришла");
        cs[1].settled() && back(cs)
    });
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

/// Крупными шагами ходят только те, кого никто не видит.
#[test]
fn far_steps_are_out_of_sight() {
    assert!(Rules::standard().horde.away >= SIGHT + 10.0);
}

/// 2240 движущихся тел вокруг игрока: трафик в пределах M-04, ближние тела обновляются чаще дальних.
#[test]
fn crowd_fits_the_wire() {
    let inside = Inside::default();
    let s = Server::start(inside.hosting("толпа", 4)).unwrap();
    let mut cs = vec![join(&s, "Аня"), join(&s, "Боря")];
    begin(&mut cs);
    inside.ask(|g| {
        let start = mid(g.c.start);
        let (mut bodies, mut groups) = (vec![], vec![]);
        for _ in 0..4 {
            let Game { horde, c, nav, links, boards, rng, events, fx, time, rules, .. } = g;
            let shift = groups.len();
            horde.populate(&mut horde::Env { city: c, nav, links, boards, rng, events, fx, time: *time, tune: &rules.horde }, start, horde::GROUPS);
            for mut b in horde.bodies.drain(..) {
                b.group += shift;
                bodies.push(b);
            }
            groups.append(&mut horde.groups);
        }
        // Жильцы людных мест приходят сверх уличных стай, и от города к городу их число разное.
        bodies.truncate(2240);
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
    // Скорость меряется по часам: рывок загруженной машины не должен валить тест, а настоящая ошибка повторится трижды.
    let steady = (0..3).any(|_| {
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
        // Под нагрузкой соседних тестов сервер может не успевать: тогда и тела идут медленнее.
        let want = 3.0 * (b.ticks - a.ticks) as f32 * DT / secs;
        println!("тел в снимке {}, {kbit:.0} кбит/с, пик {} кбит, скорость ближних {:.2} вместо {want:.2}, тик {:?}, из него игра {:?}, худший {:?}", cs[0].view().bodies.len(), b.peak * 8 / 1000, near / frames as f32, b.tick_avg, b.step_avg, b.tick_max);
        assert!(kbit <= 300.0, "{kbit} кбит/с");
        assert!(cs[0].view().bodies.len() > 2000);
        (near / frames as f32 / want - 1.0).abs() < 0.3
    });
    assert!(steady, "тела идут не с той скоростью");
}

/// Партия, которую можно открыть один раз.
fn once(seats: Vec<Seat>, g: Game) -> Resume {
    let g = Mutex::new(Some(g));
    Resume { seats, open: Arc::new(move |_| g.lock().unwrap().take().ok_or("сохранение открыли дважды".into())) }
}

/// Продолжение с сохранения: игрок видит изменённый мир и своё место. При паузе и закрытии партию зовут сохранить.
#[test]
fn solo_goes_on_from_a_save() {
    let mut old = sim::Game::new(3);
    old.time = 500.0;
    let me = old.players[0].p;
    let c = cell(me);
    let wall = [c[0], c[1] + 1, c[2] - 2];
    old.c.w.set(wall, B::Planks);
    let saved = Arc::new(Mutex::new(vec![]));
    let into = saved.clone();
    let setup = old.setup;
    let keep: Keep = Box::new(move |g, seats, stop| {
        assert_eq!(seats.len(), 1);
        if stop {
            into.lock().unwrap().push(g.time);
        }
    });
    let hosting = Hosting { setup, resume: Some(once(vec![], old)), keep: Some(keep), ..Default::default() };
    let mut cs = vec![Client::solo("Один", hosting).unwrap()];
    wait(&mut cs, "партия продолжилась", |cs| cs[0].phase() == Phase::Playing && cs[0].view().time > 502.5);
    wait(&mut cs, "доска на месте", |cs| cs[0].city().is_some_and(|w| w.w.get(wall) == B::Planks));
    let p = cs[0].view().me.p;
    assert!((p[0] - me[0]).abs() < 0.5 && (p[2] - me[2]).abs() < 0.5, "{p:?} вместо {me:?}");
    cs[0].pause(true);
    spin(&mut cs, 0.3, still, |_| false);
    assert_eq!(saved.lock().unwrap().len(), 1, "сохранено на паузе");
    drop(cs);
    let times = saved.lock().unwrap();
    assert!(times.len() == 2 && times.iter().all(|t| *t > 500.0), "{times:?}");
}

/// Свёрнутая игра не шлёт пакетов: партия сохраняется и стоит, а потом идёт с того же места.
/// Взгляд в начале тот, что был в сохранении.
#[test]
fn solo_waits_for_a_hidden_window() {
    let mut old = sim::Game::new(3);
    (old.time, old.players[0].yaw) = (500.0, 2.0);
    let saved = Arc::new(Mutex::new(vec![]));
    let into = saved.clone();
    let setup = old.setup;
    let keep: Keep = Box::new(move |g, _, stop| {
        if stop {
            into.lock().unwrap().push(g.time);
        }
    });
    let hosting = Hosting { setup, resume: Some(once(vec![], old)), keep: Some(keep), ..Default::default() };
    let mut cs = vec![Client::solo("Один", hosting).unwrap()];
    wait(&mut cs, "партия продолжилась", |cs| cs[0].phase() == Phase::Playing && cs[0].view().time > 502.5);
    assert!((cs[0].look()[0] - 2.0).abs() < 1e-3, "{:?}", cs[0].look());
    let t = cs[0].view().time;
    std::thread::sleep(Duration::from_secs(3));
    let kept = saved.lock().unwrap().clone();
    assert_eq!(kept.len(), 1, "свёрнутая партия сохранена один раз: {kept:?}");
    assert!(kept[0] < t + 1.6, "без игрока прошло {}", kept[0] - t);
    spin(&mut cs, 0.3, still, |_| false);
    let now = cs[0].view().time;
    assert!(now < t + 2.2, "партия шла без игрока: {now} после {t}");
    wait(&mut cs, "идёт дальше", |cs| cs[0].view().time > now + 0.5);
}

/// Одиночная игра через память: старт без лобби, пауза, конец и новая партия.
#[test]
fn solo_in_memory() {
    let inside = Inside::default();
    let mut cs = vec![Client::solo("Один", inside.hosting("", 3)).unwrap()];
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
    // Свои шаги слышны по одному: их предсказывает клиент, а сервер хозяину не повторяет. Идём 3,2 блока в секунду, шаг каждые 1,9.
    cs[0].take_fx();
    let from = cs[0].view().time;
    let mut steps = vec![];
    spin(&mut cs, 6.0, |_| Input { go: [0.0, 1.0], ..Default::default() }, |cs| {
        let (time, me) = (cs[0].view().time, cs[0].view().me.p);
        steps.extend(cs[0].take_fx().into_iter().filter(|f| f.0 == Fx::Step && (0..3).all(|i| (f.1[i] - me[i]).abs() < 1.5)).map(|_| time));
        false
    });
    let want = (cs[0].view().time - from) * 3.2 / 1.9;
    assert!((steps.len() as f32 - want).abs() <= 1.5, "шагов {}, а должно быть {want}: {steps:?}", steps.len());
    assert!(steps.windows(2).all(|w| w[1] - w[0] > 0.4), "два шага сразу: {steps:?}");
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
    wait(&mut cs, "конец партии", |cs| cs[0].view().summary.is_some() && cs[0].view().me.down);
    cs[0].again();
    wait(&mut cs, "новая партия", |cs| cs[0].phase() == Phase::Playing && cs[0].view().summary.is_none() && cs[0].view().time > 0.0 && !cs[0].view().me.down);
    assert_eq!(cs[0].city().unwrap().w.get(door), citygen::City::new(3).w.get(door), "мир новой партии чистый");
}

/// Лобби видно без ввода адреса, по нему можно войти, закрытое исчезает.
#[test]
fn lobby_is_found_and_disappears() {
    let mut host = vec![Client::host("Хозяин", Inside::default().hosting("поиск 4815", 1)).unwrap()];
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

/// Рассылка не дошла: лобби находится по введённому адресу. На 127.0.0.2 рассылка не приходит.
#[test]
fn lobby_is_found_by_address() {
    let ip = Ipv4Addr::new(127, 0, 0, 2);
    let far = PORTS.clone().find_map(|p| std::net::UdpSocket::bind((ip, p)).ok()).expect("все порты заняты");
    far.set_nonblocking(true).unwrap();
    let lobby = || Lobby { id: 77, name: "у соседа".into(), players: 1, max: 4, open: true, gen_version: GEN };
    let mut finder = Finder::new().unwrap();
    for bad in ["", "192.168.1", "дом", "0.0.0.0", "192.168.1.300"] {
        assert!(finder.ask(bad).is_err(), "{bad}");
    }
    let look = |finder: &mut Finder, secs: f32| {
        let (t0, mut b) = (Instant::now(), [0; 2048]);
        while t0.elapsed().as_secs_f32() < secs {
            if let Ok((n, from)) = far.recv_from(&mut b)
                && matches!(unpack(&b[..n]), Got::Ours(Packet::Find))
            {
                far.send_to(&pack(&Packet::Lobby(lobby())), from).unwrap();
            }
            if finder.poll().iter().any(|l| l.id == 77 && l.can_join() && l.addr.ip() == ip) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        false
    };
    assert!(!look(&mut finder, 1.5), "без адреса не слышно");
    finder.ask(" 127.0.0.2 ").unwrap();
    assert!(look(&mut finder, 10.0), "по адресу слышно");
    assert!(finder.answer("127.0.0.2").is_some_and(|l| l.id == 77));
    assert!(finder.answer("127.0.0.9").is_none());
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

/// Настройки выбирает создатель, видят все; смена сбрасывает чужую готовность; партия идёт с ними; новая партия — в новом городе.
#[test]
fn creator_chooses_the_party() {
    let inside = Inside::default();
    let s = Server::start(Hosting { same_city: false, ..inside.hosting("настройки", 11) }).unwrap();
    let mut cs = vec![join(&s, "Аня")];
    wait(&mut cs, "создатель в лобби", |cs| cs[0].can_choose());
    cs.push(join(&s, "Боря"));
    wait(&mut cs, "двое в лобби", |cs| cs.iter().all(|c| c.members().len() == 2));
    assert_eq!(cs[1].setup().seed, 11, "вошедший сразу видит настройки");
    let want = sim::Setup { seed: 12, size: sim::Size::Small, day: 10.0, density: 0.5, difficulty: sim::Difficulty::Hard, aim: sim::Aim::Car };
    assert!(cs[1].choose(want).is_err() && !cs[1].can_choose());
    assert!(cs[0].choose(sim::Setup { density: f32::NAN, ..want }).unwrap_err().contains("Плотность"));
    cs.iter_mut().for_each(|c| c.ready(true));
    wait(&mut cs, "все готовы", |cs| cs[0].can_start());
    cs[0].choose(want).unwrap();
    wait(&mut cs, "настройки дошли, готов только создатель", |cs| cs.iter().all(|c| *c.setup() == want && c.members()[0].ready && !c.members()[1].ready));
    assert!(cs[1].goal().contains("машин"));
    // Мимо проверки в клиенте: сервер сам отказывает и чужому, и невозможному.
    cs[1].ask(&Ask::Setup(sim::Setup { day: 60.0, ..want }));
    cs[0].ask(&Ask::Setup(sim::Setup { day: 1e9, ..want }));
    spin(&mut cs, 0.3, still, |_| false);
    assert!(cs.iter().all(|c| *c.setup() == want));
    begin(&mut cs);
    let (setup, hunger, bodies) = inside.ask(|g| (g.setup, g.rules.needs.hunger, g.horde.groups.iter().filter(|g| !g.lair).count()));
    assert_eq!((setup, bodies), (want, want.groups()));
    for c in &mut cs {
        assert_eq!(c.rules().needs.hunger, hunger, "клиент считает по тем же числам");
        assert_eq!(c.seed(), Some(12));
        assert!(!c.can_choose() && c.choose(want).is_err());
    }
    inside.ask(|g| g.end = Some(sim::End::Won));
    wait(&mut cs, "итог у всех", |cs| cs.iter().all(|c| c.view().summary.as_ref().is_some_and(|s| s.end == sim::End::Won && s.setup == want)));
    cs[0].again();
    wait(&mut cs, "снова лобби, город новый, остальное прежнее", |cs| all_in(cs, Phase::Lobby) && cs.iter().all(|c| c.setup().seed != 12 && sim::Setup { seed: 12, ..*c.setup() } == want));
    assert_eq!(cs[0].setup(), cs[1].setup());
}

/// Вещи всех видов, раны, выброшенное, ловушки, огонь, стрелы и итог доходят такими, какие они на сервере.
#[test]
fn everything_on_screen_arrives() {
    use sim::*;
    let inside = Inside::default();
    let s = Server::start(inside.hosting("вещи", 9)).unwrap();
    let mut cs = vec![join(&s, "Аня"), join(&s, "Боря")];
    begin(&mut cs);
    let k = cs[0].view().k;
    inside.ask(move |g| {
        g.horde.bodies.clear();
        // Стартовый набор второго мешал бы увидеть, что к нему не попало чужое.
        for p in &mut g.players {
            p.bag.fill(0);
            p.things.clear();
            p.weapon = None;
        }
        for i in ALL_ITEMS {
            let t = g.rules.tracked(i).then(|| Thing { wear: 0.5, load: 3, ..Thing::new(i) });
            g.players[k].put(i, 1, t);
        }
        let me = &mut g.players[k];
        // Много вещей со своим состоянием: длинный список идёт частями.
        (0..450).for_each(|n| me.put(Item::Bread, 1, Some(Thing { until: n as f32 + 900.0, ..Thing::new(Item::Bread) })));
        me.weapon = Some(Item::SportBow);
        me.toss = Item::Grenade;
        me.health.wounds.push(Wound { part: Part::ArmL, kind: Hurt::Cut, size: 0.6, dressed: true, tied: 0.0 });
        me.health.germ = 23.0;
        me.tired = 63.0;
        g.traps.push(Trap { item: Item::Alarm, p: me.p, by: k, t: 0.0 });
        g.fires.push(Fire { p: [500.0, 20.0, 500.0], t: 60.0, by: k });
    });
    let same = |v: &View, w: &Player| v.me.bag == w.bag && v.me.things == w.things && v.me.weapon == w.weapon && v.me.toss == w.toss;
    let real = move |inside: &Inside| inside.ask(move |g| g.players[k].clone());
    let was = real(&inside);
    wait(&mut cs, "вещи и раны дошли", |cs| same(cs[0].view(), &was) && cs[1].view().me.things.is_empty() && cs[0].view().me.health.wounds.len() == 1);
    let v = cs[0].view();
    assert!(v.me.health.germ > 22.0 && v.me.tired > 62.0);
    assert!((v.me.kg(cs[0].rules()) - was.kg(cs[0].rules())).abs() < 1e-3);
    assert!(cs[1].view().me.things.is_empty() && cs[1].view().others[0].player.things.is_empty(), "чужая сумка не приходит");
    wait(&mut cs, "ловушку и огонь видят оба", |cs| cs.iter().all(|c| c.view().traps.len() == 1 && c.view().fires.len() == 1 && c.view().traps[0].item == Item::Alarm));

    // Сумка в пределах, иначе лишнее выпадет само.
    inside.ask(move |g| {
        let me = &mut g.players[k];
        me.bag = [0; ITEMS];
        me.things.clear();
        [Item::SportBow, Item::Bread, Item::Bread, Item::Bread, Item::Bread].into_iter().for_each(|i| me.put(i, 1, Some(Thing::new(i))));
    });
    // Выбросить хлеб: одно нажатие — ровно столько штук, видят оба.
    let first = std::cell::Cell::new(true);
    spin(&mut cs, 0.5, |n| Input { drop: (n == 0 && first.replace(false)).then_some((Item::Bread, 3)), ..Default::default() }, |_| false);
    let (now, drops) = (real(&inside), inside.ask(|g| g.drops.clone()));
    assert_eq!(drops.iter().filter(|d| d.item == Item::Bread).count(), 3);
    wait(&mut cs, "выброшенное видят оба", |cs| cs.iter().all(|c| c.view().drops == drops) && same(cs[0].view(), &now));

    // Гость уничтожает последний хлеб: на земле нового не появляется.
    let g = cs[1].my_index();
    inside.ask(move |w| w.players[g].put(Item::Bread, 1, Some(Thing::new(Item::Bread))));
    let guest = std::cell::Cell::new(true);
    spin(&mut cs, 0.5, |n| Input { scrap: (n == 1 && guest.replace(false)).then_some((Item::Bread, 1)), ..Default::default() }, |_| false);
    assert_eq!(inside.ask(move |w| (w.players[g].has(Item::Bread), w.drops.len())), (0, drops.len()));

    // Лук: натягивается, пока держат, и стреляет один раз, когда отпустили.
    let arrows = inside.ask(move |g| {
        g.players[k].act = None;
        g.players[k].put(Item::Arrow, 9, None);
        g.players[k].has(Item::Arrow)
    });
    // Стреляет с улицы в открытое небо: старт бывает и в квартире.
    let yaw = inside.ask(move |g| {
        let near = horde::around(&g.nav, g.nav.snap(g.c.start).expect("старт на земле"), 40_000, 1);
        let mut me = g.players[k].clone();
        me.pitch = 1.0;
        let (at, yaw) = near.into_iter().step_by(40).flat_map(|n| (0..8).map(move |a| (n, a as f32 * 0.8))).find(|&(n, yaw)| {
            (me.p, me.yaw) = (mid(g.nav.cells[n as usize]), yaw);
            g.c.w.ray(me.eye(), me.dir(), 40.0, |b| b != B::Air).is_none()
        }).expect("рядом есть открытое небо");
        let p = mid(g.nav.cells[at as usize]);
        g.players.iter_mut().for_each(|m| m.p = p);
        yaw
    });
    let mut pulled = 0f32;
    spin(&mut cs, 1.0, |n| Input { attack: n == 0, pitch: 1.0, yaw, ..Default::default() }, |cs| {
        pulled = pulled.max(cs[1].view().others[0].player.draw);
        false
    });
    assert_eq!(real(&inside).has(Item::Arrow), arrows, "пока держат, стрела на тетиве");
    assert!(pulled > 0.3 && cs[0].view().me.draw > 0.3, "натяжение видно обоим: {pulled}");
    let mut flew = false;
    let ok = spin(&mut cs, 3.0, |_| Input { pitch: 1.0, yaw, ..Default::default() }, |cs| {
        flew |= cs[1].view().shafts.iter().any(|f| f.item == Item::Arrow && f.v[1] > 0.0);
        flew && cs[0].view().me.has(Item::Arrow) == arrows - 1
    });
    assert!(ok, "стрела в полёте видна другому: {flew}");

    // Один выбыл: его вещи на земле, у второго партия идёт. Потом итог с судьбой каждого.
    inside.ask(move |g| {
        (0..450).for_each(|_| g.players[k].put(Item::Bread, 1, Some(Thing::new(Item::Bread))));
        g.harm(k, 1000.0, Cause::Thirst);
    });
    wait(&mut cs, "первый упал", |cs| cs[0].view().me.fallen.is_some_and(|t| t > 40.0) && cs[1].view().others[0].player.fallen.is_some() && !cs[0].view().me.down);
    // Товарищ не подошёл: минута вышла.
    inside.ask(move |g| g.players[k].fallen = Some(0.1));
    wait(&mut cs, "первый выбыл", |cs| cs[0].view().me.down && cs[0].view().me.fell.is_some() && cs[1].view().others[0].player.down && cs[1].view().drops.len() > 400);
    assert!(cs[1].view().summary.is_none());
    inside.ask(move |g| g.harm(1 - k, 1000.0, Cause::Horde));
    wait(&mut cs, "итог у обоих", |cs| cs.iter().all(|c| c.view().summary.is_some()));
    let sum = cs[0].view().summary.clone().unwrap();
    assert_eq!(sum, inside.ask(|g| g.summary().unwrap()));
    assert_eq!((sum.end, sum.players[k].cause, sum.players[1 - k].cause), (End::Taken, Some(Cause::Thirst), Some(Cause::Horde)));
    assert!((cs[1].view().lived - sum.lived).abs() < 1e-6);
}

/// Спят все: за тик сервера проходит до 15 шагов партии. Время бежит, люди на месте, тела не скачут; нажатие будит один раз.
#[test]
fn sleep_runs_time_and_stays_in_step() {
    let inside = Inside::default();
    let s = Server::start(inside.hosting("сон", 10)).unwrap();
    let mut cs = vec![join(&s, "Аня"), join(&s, "Боря")];
    begin(&mut cs);
    let pace = |cs: &mut Vec<Client>, secs: f32, seen: &mut dyn FnMut(&Client)| {
        let (t0, v0) = (Instant::now(), cs[0].view().time);
        spin(cs, secs, still, |cs| {
            seen(&cs[0]);
            false
        });
        (cs[0].view().time - v0) / t0.elapsed().as_secs_f32()
    };
    inside.ask(|g| {
        g.clock = 22.0;
        g.players.iter_mut().for_each(|p| p.tired = 60.0);
        // Скрип двери не должен будить посреди замера.
        g.rules.needs.sleep.hear = 1e-6;
        // Тела бродят поодаль: спящих в темноте не видят, но на экране они есть.
        let me = g.players[0].p;
        let near: Vec<u32> = (0..g.nav.cells.len() as u32).filter(|n| g.main(*n) && (35.0..60.0).contains(&dist(mid(g.nav.cells[*n as usize]), me))).collect();
        for (i, b) in g.horde.bodies.iter_mut().enumerate().take(60) {
            b.p = mid(g.nav.cells[near[i * 97 % near.len()] as usize]);
        }
    });
    spin(&mut cs, 0.3, still, |_| false);
    let lie = |who: usize| {
        let first = std::cell::Cell::new(true);
        move |k: usize| Input { sleep: k == who && first.replace(false), ..Default::default() }
    };
    spin(&mut cs, 0.4, lie(0), |_| false);
    assert!(cs[0].view().me.asleep.is_some() && cs[1].view().me.asleep.is_none() && cs[1].view().others[0].player.asleep.is_some());
    let one = pace(&mut cs, 1.0, &mut |_| ());
    assert!((0.7..1.4).contains(&one), "спит один, время обычное: {one}");
    let (at, before) = (cs[0].view().me.p, cs[0].traffic());
    spin(&mut cs, 0.4, lie(1), |_| false);
    let mut seen: Map<u16, (V3, Instant)> = Map::default();
    // Сдвиг тела и то, насколько он больше пути, который тело успевает пройти за это время.
    let (mut jump, mut extra) = (0f32, 0f32);
    let all = pace(&mut cs, 2.0, &mut |c| {
        let now = Instant::now();
        for b in &c.view().bodies {
            if let Some((p, t)) = seen.insert(b.id, (b.p, now)) {
                let d = dist(p, b.p);
                jump = jump.max(d);
                extra = extra.max(d - 1.4 * (now - t).as_secs_f32() / DT);
            }
        }
    });
    let st = s.stats();
    println!("во сне время идёт в {all:.1} раза быстрее, худший сдвиг тела за кадр {jump:.2}, сверх пути {extra:.2}, тик {:?}, худший {:?}", st.tick_avg, st.tick_max);
    let fast = cs[0].rules().needs.sleep.fast as f32;
    assert!(all > fast * 0.6 && all < fast * 1.3, "спят все: {all}");
    assert!(cs[0].view().sun < 0.05 && cs[0].view().hint.is_none());
    // Идущее по приказу тело проходит за тик ускоренного времени до 1,4 блока. Там, где обновления становятся реже, на экране
    // может выйти три таких тика сразу, но не больше. Долгий кадр на занятой машине показывает и больший путь, это не скачок.
    assert!(jump > 0.0 && extra < 4.3, "тело сдвинулось на {jump}, из них лишних {extra}");
    let after = cs[0].traffic();
    assert_eq!(after.fixes, before.fixes, "спящий лежит на месте: {after:?}");
    assert!(dist(at, cs[0].view().me.p) < 0.01);
    // Нажатие будит ровно одного, время снова обычное, часы у всех одни.
    let first = std::cell::Cell::new(true);
    spin(&mut cs, 0.4, |k| Input { press: k == 1 && first.replace(false), ..Default::default() }, |_| false);
    assert!(cs[1].view().me.asleep.is_none() && cs[0].view().me.asleep.is_some(), "{:?}", cs.iter().map(|c| (c.view().me.asleep, &c.view().me.log)).collect::<Vec<_>>());
    let one = pace(&mut cs, 1.0, &mut |_| ());
    assert!((0.7..1.4).contains(&one), "проснулся один, время обычное: {one}");
    assert!((cs[0].view().time - cs[1].view().time).abs() < 0.2);
    // Проснувшийся сразу ходит, предсказание сходится.
    let was = cs[1].traffic();
    let from = cs[1].view().me.p;
    let mut far = 0f32;
    for yaw in [0.0, 1.6, 3.1, 4.7] {
        spin(&mut cs, 0.5, |k| Input { go: [0.0, k as f32], yaw, ..Default::default() }, |cs| {
            far = far.max(dist(cs[1].view().me.p, from));
            false
        });
    }
    let t = cs[1].traffic();
    assert!(far > 0.5 && (t.fixes - was.fixes) * 4 < t.checks - was.checks, "прошёл {far}, поправок {} из {}", t.fixes - was.fixes, t.checks - was.checks);
}

/// Игрок с задержкой 150 мс и потерями 2% бьёт туда, где видит идущее тело (M-05). Дальше 200 мс сети удар не отматывается.
#[test]
fn shots_land_where_the_player_sees() {
    let inside = Inside::default();
    let s = Server::start(inside.hosting("выстрел", 13)).unwrap();
    let wire = Noisy::new(udp(), Faults { loss: 0.02, twice: 0.0, lag: Duration::from_millis(65), jitter: Duration::from_millis(15) }, 3);
    let mut cs = vec![Client::over(Box::new(wire), local(&s), "Аня", Rules::standard(), None)];
    begin(&mut cs);
    // Одно тело ходит перед игроком поперёк взгляда со скоростью бега, туда и обратно, на ровном поле.
    fn march(g: &mut Game, inside: Inside, n: u32) {
        let me = g.players[0].p;
        g.players[0].hp = 100.0;
        let x = (n as f32 * DT * 4.0) % 24.0;
        let b = &mut g.horde.bodies[0];
        (b.hp, b.stun, b.hit, b.mode) = (b.hp.max(1.0), 0.0, 0.0, sim::Mode::Duty);
        b.p = [me[0] + if x < 12.0 { x - 6.0 } else { 18.0 - x }, me[1], me[2] - 10.0];
        let next = inside.clone();
        inside.later(move |g| march(g, next, n + 1));
    }
    inside.ask(|g| {
        let c = cell(g.players[0].p);
        for (x, z) in (-9..=9).flat_map(|x| (-13..=3).map(move |z| (x, z))) {
            (0..4).for_each(|y| g.c.w.set([c[0] + x, c[1] + y, c[2] + z], B::Air));
            g.c.w.set([c[0] + x, c[1] - 1, c[2] + z], B::Brick);
        }
        g.horde.bodies.truncate(1);
        g.horde.bodies[0].hp = 1e6;
        g.rules.weapons[Item::Pistol as usize].as_mut().unwrap().spread = 0.0;
        let me = &mut g.players[0];
        me.p = mid(c);
        me.bag = [0; sim::ITEMS];
        me.put(Item::Pistol, 1, Some(sim::Thing { load: 1000, round: Some(Item::Ammo), ..sim::Thing::new(Item::Pistol) }));
        me.weapon = Some(Item::Pistol);
    });
    let next = inside.clone();
    inside.later(move |g| march(g, next, 0));
    wait(&mut cs, "тело и пистолет видны", |cs| cs[0].view().me.weapon == Some(Item::Pistol) && cs[0].view().bodies.len() == 1);
    spin(&mut cs, 1.0, still, |_| false);
    let hp = || inside.ask(|g| g.horde.bodies[0].hp);
    let (mut hits, mut gap) = (0, 0f32);
    const SHOTS: usize = 12;
    for _ in 0..SHOTS {
        let before = hp();
        // Прицел каждый кадр ведёт за телом на экране, спуск в одном кадре.
        let (t0, mut shot) = (Instant::now(), false);
        while t0.elapsed().as_secs_f32() < 0.6 {
            let v = cs[0].view();
            let (e, b) = (v.me.eye(), v.bodies[0].p);
            let d = [b[0] - e[0], b[1] + 1.1 - e[1], b[2] - e[2]];
            let i = Input { yaw: math::atan2(-d[0], -d[2]), pitch: math::atan2(d[1], math::hypot(d[0], d[2])), attack: !shot && t0.elapsed().as_secs_f32() > 0.1, ..Default::default() };
            shot |= i.attack;
            cs[0].poll(0.005, &i);
            std::thread::sleep(Duration::from_millis(5));
        }
        let real = inside.ask(|g| g.horde.bodies[0].p);
        gap = gap.max(dist(real, cs[0].view().bodies[0].p));
        hits += (hp() < before) as usize;
    }
    println!("попаданий {hits} из {SHOTS}, на экране тело отстаёт на {gap:.2} блока, задержка {:.0} мс", cs[0].traffic().rtt * 1e3);
    assert!(gap > 0.45, "без отмотки выстрелы шли бы мимо: {gap}");
    assert!(hits * 10 >= SHOTS * 8, "попаданий {hits} из {SHOTS}");
}

/// Файл сохранения, который пишет `keep`, когда партия встала.
type File = Arc<Mutex<Option<Vec<u8>>>>;
fn keep(into: &File) -> Option<Keep> {
    let into = into.clone();
    Some(Box::new(move |g, seats, stop| {
        if stop {
            let meta = save::Meta { seats: seats.to_vec(), ..save::Meta::new(g, "", 0) };
            *into.lock().unwrap() = Some(save::pack(g, &meta, &save::Blocks::new()).unwrap());
        }
    }))
}
/// Продолжить партию из файла.
fn resume(inside: &Inside, file: &File, port: u16) -> Hosting {
    let bytes = file.lock().unwrap().clone().expect("партия сохранена");
    let meta = save::meta(&bytes).unwrap();
    let open = move |r: Rules| save::unpack(&bytes, r).map(|l| l.0).map_err(|e| e.to_string());
    Hosting { setup: meta.setup, port: Some(port), resume: Some(Resume { seats: meta.seats, open: Arc::new(open) }), keep: keep(file), ..inside.hosting("продолжение", meta.setup.seed) }
}
fn guest(port: u16, name: &str, id: u64) -> Client {
    Client::join((Ipv4Addr::LOCALHOST, port).into(), name, Rules::standard()).unwrap().known_as(id)
}
fn cans(cs: &[Client]) -> Vec<u32> {
    cs.iter().map(|c| c.view().me.has(Item::Can)).collect()
}

/// Сетевая партия сохраняется у создателя, когда он выходит, и продолжается: каждый получает своего человека, в каком бы
/// порядке ни вошли и даже если сменил имя. Кто не зашёл, того нет в городе, но войти он может и позже.
#[test]
fn party_goes_on_from_a_save() {
    let (inside, file) = (Inside::default(), File::default());
    let host = Client::host("Кот", Hosting { keep: keep(&file), ..inside.hosting("первая", 5) }).unwrap().known_as(7);
    let port = host.server_port().unwrap();
    // Вторая игра на том же компьютере: номер и имя те же.
    let mut cs = vec![host];
    wait(&mut cs, "создатель вошёл", |cs| cs[0].phase() == Phase::Lobby);
    for (n, id) in [("Кот", 7), ("Аня", 11), ("Боря", 12)] {
        cs.push(guest(port, n, id));
        let k = cs.len();
        wait(&mut cs, "гость вошёл", |cs| cs[0].members().len() == k);
    }
    begin(&mut cs);
    let at = inside.ask(|g| {
        g.horde.bodies.clear();
        for (k, p) in g.players.iter_mut().enumerate() {
            p.bag[Item::Can as usize] = k as u32 + 1;
            p.journal.push((format!("записка {k}"), None));
            p.food = 80.0;
        }
        g.c.w.set([300, 60, 300], B::Brick);
        g.players.iter().map(|p| p.p).collect::<Vec<_>>()
    });
    wait(&mut cs, "вещи дошли", |cs| cans(cs) == [1, 2, 3, 4]);
    // Создатель вышел: остальные это видят, партия записана.
    cs.remove(0);
    wait(&mut cs, "гости узнали", |cs| all_in(cs, Phase::Lost(Why::Closed)));
    drop(cs);

    let host = Client::host("Кот", resume(&inside, &file, 0)).unwrap().known_as(7);
    let port = host.server_port().unwrap();
    let mut cs = vec![host];
    wait(&mut cs, "создатель вошёл", |cs| cs[0].phase() == Phase::Lobby && cs[0].members().len() == 4);
    assert!(cs[0].saved() && cs[0].leads() && !cs[0].can_choose());
    assert_eq!(cs[0].members().iter().map(|m| (m.name.as_str(), m.here)).collect::<Vec<_>>(), [("Кот", true), ("Кот 2", false), ("Аня", false), ("Боря", false)]);
    // Мест нет: все четыре ждут своих.
    let mut other = [guest(port, "Чужой", 99)];
    wait(&mut other, "чужому отказано", |c| c[0].phase() == Phase::Lost(Why::Full));
    // Боря сменил имя, Аня не пришла.
    cs.push(guest(port, "Борис", 12));
    wait(&mut cs, "Борис вошёл", |cs| cs[0].members()[3].here && cs[0].members()[3].name == "Борис");
    cs.push(guest(port, "Кот", 7));
    wait(&mut cs, "второй Кот вошёл", |cs| cs[0].members()[1].here);
    cs.iter_mut().for_each(|c| c.ready(true));
    wait(&mut cs, "можно начать без Ани", |cs| cs[0].can_start());
    cs[0].start();
    wait(&mut cs, "партия продолжилась", |cs| all_in(cs, Phase::Playing) && cs.iter().all(|c| c.view().time > 0.2) && cans(cs) == [1, 4, 2]);
    assert_eq!(cs.iter().map(|c| c.view().k).collect::<Vec<_>>(), [0, 3, 1]);
    for c in &cs {
        let v = c.view();
        assert_eq!(v.me.journal.len(), 2, "письмо и своя записка");
        assert_eq!(v.me.journal[1], (format!("записка {}", v.k), None));
        assert!(dist(v.me.p, at[v.k]) < 0.5, "{:?} вместо {:?}", v.me.p, at[v.k]);
        assert_eq!(c.city().unwrap().w.get([300, 60, 300]), B::Brick);
        assert!(v.others.iter().all(|o| o.here == (o.k != 2)), "Ани в городе нет");
    }
    spin(&mut cs, 2.0, still, |_| false);
    assert_eq!(inside.ask(|g| g.players[2].food), 80.0, "отсутствующий не голодает");

    // Чужой в идущую партию не войдёт, а Аня находит её в списке и занимает своё место.
    let mut other = [guest(port, "Аня", 99)];
    wait(&mut other, "посреди партии чужому не войти", |c| c[0].phase() == Phase::Lost(Why::Started));
    cs.push(guest(port, "Аня", 11));
    wait(&mut cs, "Аня вернулась", |cs| cs[3].phase() == Phase::Playing && cs[3].view().time > 0.0 && cans(cs) == [1, 4, 2, 3] && cs[0].view().others.iter().all(|o| o.here));
    assert!(dist(cs[3].view().me.p, at[2]) < 0.5);
    // Второе сохранение помнит новое имя.
    drop(cs);
    let meta = save::meta(file.lock().unwrap().as_ref().unwrap()).unwrap();
    assert_eq!(meta.seats.iter().map(|s| (s.name.as_str(), s.id)).collect::<Vec<_>>(), [("Кот", 7), ("Кот 2", 7), ("Аня", 11), ("Борис", 12)]);
}

/// Идущую партию видно в списке как свою только тому, чьё место в ней свободно.
#[test]
fn own_party_is_marked_in_the_list() {
    let inside = Inside::default();
    let mut cs = vec![Client::host("Хозяин", Hosting { port: None, ..inside.hosting("моя 7301", 1) }).unwrap()];
    let port = cs[0].server_port().unwrap();
    cs.push(guest(port, "Аня", 21));
    begin(&mut cs);
    let find = |id| Finder::new().unwrap().known_as(id);
    let mut all = [find(21), find(22)];
    let mut look = |cs: &mut [Client], want: [bool; 2]| {
        wait(cs, "метка в списке", |_| {
            let got = all.each_mut().map(|f| {
                f.poll().iter().find(|f| f.name == "моя 7301").map(|f| (f.can_join(), f.yours()))
            });
            got == want.map(|y| Some((y, y)))
        });
    };
    look(&mut cs, [false, false]);
    cs.pop();
    look(&mut cs, [true, false]);
    cs.push(guest(port, "Аня", 21));
    wait(&mut cs, "вернулась по номеру", |cs| cs[1].phase() == Phase::Playing);
    look(&mut cs, [false, false]);
}

/// Компьютер создателя упал. Он открыл последнее сохранение, и гость, который всё ещё ждёт связи, сам попадает в лобби
/// на своё место. Новый человек в продолженную партию тоже может войти, он появляется рядом с создателем.
#[test]
fn guests_find_the_reopened_party() {
    let (inside, file) = (Inside::default(), File::default());
    let host = Client::host("Хозяин", Hosting { keep: keep(&file), ..inside.hosting("падение", 5) }).unwrap().known_as(1);
    let port = host.server_port().unwrap();
    let cut = Arc::new(AtomicBool::new(false));
    let ann = Client::over(Box::new(Cut(udp(), cut.clone())), (Ipv4Addr::LOCALHOST, port).into(), "Аня", Rules::standard(), None).known_as(2);
    let mut cs = vec![host, ann];
    begin(&mut cs);
    let far = inside.ask(|g| {
        g.horde.bodies.clear();
        g.players[1].bag[Item::Can as usize] = 5;
        // Создатель ушёл далеко от начала.
        let far = (0..g.nav.cells.len() as u32).map(|n| (n, mid(g.nav.cells[n as usize]))).find(|(n, p)| g.main(*n) && dist(*p, g.players[0].p) > 200.0).unwrap().1;
        g.players[0].p = far;
        far
    });
    // Прощание сервера до гостя не доходит.
    cut.store(true, Ordering::Relaxed);
    cs.remove(0);
    wait(&mut cs, "обрыв замечен", |cs| cs[0].phase() == Phase::Returning);
    let host = Client::host("Хозяин", resume(&inside, &file, port)).unwrap().known_as(1);
    assert_eq!(host.server_port(), Some(port));
    cs.insert(0, host);
    wait(&mut cs, "создатель вошёл", |cs| cs[0].phase() == Phase::Lobby);
    cut.store(false, Ordering::Relaxed);
    wait(&mut cs, "гость сам вернулся в лобби", |cs| cs[1].phase() == Phase::Lobby && cs[0].members().iter().all(|m| m.here));
    cs.push(guest(port, "Вера", 3));
    begin(&mut cs);
    // У создателя и у новенькой только то, с чем выходят все.
    let kit = Rules::standard().loot.carry.iter().filter(|c| c.0 == Item::Can).map(|c| c.1).sum::<u32>();
    wait(&mut cs, "своё при своих", |cs| cans(cs) == [kit, 5, kit]);
    assert!(dist(cs[2].view().me.p, far) < 12.0, "новый человек рядом с создателем: {:?}", cs[2].view().me.p);
}

/// Старт сорвался: сохранение не теряется, следующая попытка продолжает ту же партию, а не начинает новую.
#[test]
fn failed_start_keeps_the_save() {
    let inside = Inside::default();
    let mut old = Game::new(3);
    old.time = 700.0;
    let (setup, game, first) = (old.setup, Mutex::new(Some(old)), AtomicBool::new(true));
    let open = move |_| if first.swap(false, Ordering::Relaxed) { Err("диск занят".to_string()) } else { game.lock().unwrap().take().ok_or("нет партии".into()) };
    let seats = vec![Seat { name: "Хозяин".into(), id: 1 }];
    let mut cs = vec![Client::host("Хозяин", Hosting { setup, resume: Some(Resume { seats, open: Arc::new(open) }), ..inside.hosting("срыв", 3) }).unwrap()];
    for want in ["диск занят", ""] {
        wait(&mut cs, "лобби", |cs| cs[0].phase() == Phase::Lobby && !cs[0].members().is_empty() && !cs[0].members()[0].ready);
        cs[0].ready(true);
        wait(&mut cs, "готов", |cs| cs[0].can_start());
        cs[0].start();
        if !want.is_empty() {
            wait(&mut cs, "причина названа", |cs| cs[0].take_news().contains(&News::Cancelled(want.into())));
        }
    }
    wait(&mut cs, "партия продолжена", |cs| cs[0].phase() == Phase::Playing && cs[0].view().time > 700.0);
}

/// Одиночное сохранение не открылось: игрок видит причину, новая партия на его месте не начинается.
#[test]
fn broken_solo_save_does_not_start_a_new_party() {
    let kept = Arc::new(AtomicBool::new(false));
    let k = kept.clone();
    let resume = Resume { seats: vec![], open: Arc::new(|_| Err("Город строится иначе".into())) };
    let mut cs = vec![Client::solo("Один", Hosting { resume: Some(resume), keep: Some(Box::new(move |_, _, _| k.store(true, Ordering::Relaxed))), ..Default::default() }).unwrap()];
    wait(&mut cs, "партия не началась", |cs| cs[0].phase() == Phase::Lost(Why::Start));
    assert!(cs[0].take_news().contains(&News::Cancelled("Город строится иначе".into())));
    spin(&mut cs, 0.5, still, |_| false);
    drop(cs);
    assert!(!kept.load(Ordering::Relaxed), "сохранять нечего");
}

/// Бинт только у упавшего, у товарища пусто: оба видят верные слова, подъём проходит, бинт пропадает из сумки того, кто лежал.
#[test]
fn mate_is_raised_with_his_own_bandage() {
    let inside = Inside::default();
    let s = Server::start(inside.hosting("подъём", 5)).unwrap();
    let mut cs = vec![join(&s, "Аня"), join(&s, "Боря")];
    begin(&mut cs);
    let (k, m) = (cs[0].my_index(), cs[1].my_index());
    // Боря падает там, где Аня стоит, на шаг в сторону, куда хватает места.
    let look = inside.ask(move |g| {
        g.horde.bodies.clear();
        for p in &mut g.players {
            p.bag.fill(0);
            p.things.clear();
            p.weapon = None;
        }
        let (p, eye) = (g.players[k].p, g.players[k].eye());
        let free = |q: &V3| g.c.w.stand(world::cell(*q)) && g.c.w.sees(eye, [q[0], q[1] + 0.3, q[2]]);
        let q = [[1.2, 0.0], [-1.2, 0.0], [0.0, 1.2], [0.0, -1.2]].map(|d| [p[0] + d[0], p[1], p[2] + d[1]]).into_iter().find(free).expect("рядом есть место");
        g.players[m].p = q;
        g.players[m].put(Item::Bandage, 1, None);
        g.harm(m, 1000.0, sim::Cause::Horde);
        let v = [q[0] - eye[0], q[1] + 0.3 - eye[1], q[2] - eye[2]];
        Input { yaw: world::math::atan2(-v[0], -v[2]), pitch: world::math::atan2(v[1], world::math::hypot(v[0], v[2])), ..Default::default() }
    });
    wait(&mut cs, "Боря упал с бинтом", |cs| cs[1].view().me.fallen.is_some() && cs[1].view().me.has(Item::Bandage) == 1);
    let only = |n: usize, i: Input| if n == 0 { i } else { Input::default() };
    let told = spin(&mut cs, 5.0, |n| only(n, look), |cs| cs[0].view().hint.as_deref().is_some_and(|h| h.contains("уйдёт бинт упавшего")));
    assert!(told, "подсказка у Ани: {:?}", cs[0].view().hint);
    let up = spin(&mut cs, 15.0, |n| only(n, Input { hold: true, ..look }), |cs| cs[1].view().me.up() && cs[1].view().me.has(Item::Bandage) == 0 && cs[0].view().others[0].player.fallen.is_none());
    assert!(up, "Боря не поднялся: {:?}", cs[1].view().me.fallen);
    assert_eq!(cs[0].view().me.has(Item::Bandage), 0);
    assert!(inside.ask(move |g| g.players[m].up() && g.players[m].has(Item::Bandage) == 0));
}

/// Создатель погиб, у последнего живого пропала связь: партия его дожидается.
#[test]
fn party_survives_a_dropped_connection() {
    let inside = Inside::default();
    let s = Server::start(inside.hosting("обрыв", 2)).unwrap();
    let cut = Arc::new(AtomicBool::new(false));
    let mut cs = vec![join(&s, "Аня"), Client::over(Box::new(Cut(udp(), cut.clone())), local(&s), "Боря", Rules::standard(), None)];
    begin(&mut cs);
    let k = cs[0].view().k;
    inside.ask(move |g| {
        g.horde.bodies.clear();
        g.harm(k, 1000.0, sim::Cause::Thirst);
    });
    wait(&mut cs, "Аня упала", |cs| cs[0].view().me.fallen.is_some());
    inside.ask(move |g| g.players[k].fallen = Some(0.1));
    wait(&mut cs, "Аня выбыла", |cs| cs[0].view().me.down);
    cut.store(true, Ordering::Relaxed);
    wait(&mut cs, "обрыв замечен", |cs| cs[1].phase() == Phase::Returning && !cs[0].view().others[0].here);
    spin(&mut cs, 1.0, still, |_| false);
    assert!(cs[0].view().summary.is_none(), "партия ждёт Борю");
    cut.store(false, Ordering::Relaxed);
    wait(&mut cs, "Боря вернулся", |cs| cs[1].phase() == Phase::Playing && cs[1].view().time > 0.0 && cs[1].view().me.up());
    assert!(cs[0].view().summary.is_none());
}

/// Содержимое ящиков решает сервер (M-08): по сиду его не вычислить, а приходит оно только тому, кто обыскал.
#[test]
fn boxes_are_a_secret_of_the_server() {
    use sim::Item;
    let inside = Inside::default();
    // До сервера: пока этот поток строит партию, Аня молчит, и сервер через 8 с счёл бы её пропавшей и встал.
    let guess = Game::new(8).loot;
    let s = Server::start(Hosting { secret: None, ..inside.hosting("тайник", 8) }).unwrap();
    let mut cs = vec![join(&s, "Аня")];
    wait(&mut cs, "создатель в лобби", |cs| cs[0].phase() == Phase::Lobby);
    // Второй игрок записывает всё, что ему прислали.
    let mut f = Fake::new(&s);
    let mut heard = String::new();
    f.hello(GEN);
    cs[0].ready(true);
    let (mut asked, mut started) = (false, false);
    // Город строит отдельный поток: пока строит этот, Аня молчала бы, и на занятой машине сервер считал бы её пропавшей.
    let (built, ready) = std::sync::mpsc::channel();
    wait(&mut cs, "партия началась", |cs| {
        for m in f.poll(Body::None) {
            if let Msg::Load { seed, size } = m {
                let built = built.clone();
                std::thread::spawn(move || built.send((seed, crate::server::city_print(&citygen::City::shared(seed, size)))));
            }
            heard += &format!("{m:?}");
        }
        if let Ok((seed, hash)) = ready.try_recv() {
            f.link.as_mut().unwrap().push(&Ask::Built { seed, hash });
        }
        if let Some(l) = f.link.as_mut().filter(|_| !asked) {
            l.push(&Ask::Ready(true));
            asked = true;
        }
        if !started && cs[0].members().len() == 2 && cs[0].can_start() {
            cs[0].start();
            started = true;
        }
        cs[0].phase() == Phase::Playing && f.last.is_some()
    });

    let real = inside.ask(|g| g.loot.clone());
    let same = real.iter().filter(|(c, v)| guess[*c] == **v).count();
    assert_eq!(real.len(), guess.len(), "ящики стоят на тех же местах");
    let full = real.values().filter(|v| !v.is_empty()).count();
    let hit = real.iter().filter(|(c, v)| !v.is_empty() && guess[*c] == **v).count();
    println!("ящиков {}, совпало {same}, из {full} непустых угадано {hit}", real.len());
    assert!(hit * 4 < full, "по сиду угадано {hit} из {full} непустых ящиков");

    // Аня встаёт перед ящиком, где лежит магнитола.
    let k = cs[0].view().k;
    let look = inside.ask(move |g| {
        g.horde.bodies.clear();
        let boxes: Vec<Cell> = g.c.boxes.iter().map(|b| b.0).collect();
        for at in boxes {
            for (x, z) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let c = [at[0] + x, at[1], at[2] + z];
                if !g.c.w.stand(c) || g.c.notes.contains_key(&at) {
                    continue;
                }
                g.players[k].p = mid(c);
                let (e, m) = (g.players[k].eye(), mid(at));
                let v = [m[0] - e[0], m[1] + 0.4 - e[1], m[2] - e[2]];
                (g.players[k].yaw, g.players[k].pitch) = (math::atan2(-v[0], -v[2]), math::atan2(v[1], math::hypot(v[0], v[2])));
                if g.target(k).is_some_and(|t| t.0 == at) {
                    g.loot.insert(at, vec![Item::Boombox]);
                    return Input { yaw: g.players[k].yaw, pitch: g.players[k].pitch, ..Default::default() };
                }
            }
        }
        panic!("ни к одному ящику не подойти");
    });
    let name = cs[0].rules().item(Item::Boombox).name.to_lowercase();
    let told = |s: &str| s.contains("Boombox") || s.to_lowercase().contains(&name);
    spin(&mut cs, 1.0, |_| look, |cs| {
        heard += &format!("{:?}", f.poll(Body::None));
        assert!(!cs[0].view().hint.as_deref().is_some_and(told), "подсказка выдала закрытый ящик: {:?}", cs[0].view().hint);
        false
    });
    assert!(cs[0].view().hint.as_deref().is_some_and(|h| h.contains("обыскать")), "{:?}", cs[0].view().hint);
    let done = spin(&mut cs, WAIT, |_| Input { hold: true, ..look }, |cs| {
        heard += &format!("{:?}", f.poll(Body::None));
        cs[0].view().me.has(Item::Boombox) == 1
    });
    assert!(done, "Аня нашла магнитолу");
    spin(&mut cs, 0.5, still, |_| {
        heard += &format!("{:?}", f.poll(Body::None));
        false
    });
    assert!(heard.contains("Opened([") && !told(&heard), "второй игрок знает, что ящик обыскан, но не что в нём было");
}

/// Вынесенные, обысканные и обысканные не до конца ящики одинаковы у всех, у опоздавшего и после загрузки.
#[test]
fn searched_boxes_look_the_same_to_all() {
    type Seen = [Vec<Cell>; 3];
    fn sorted(l: impl Iterator<Item = Cell>) -> Vec<Cell> {
        let mut v: Vec<Cell> = l.collect();
        v.sort_unstable();
        v
    }
    fn truth(g: &mut Game) -> Seen {
        let all = || g.c.boxes.iter().map(|b| b.0);
        [sorted(all().filter(|c| g.bare(*c))), sorted(all().filter(|c| g.opened.contains(c))), sorted(all().filter(|c| g.kept(*c)))]
    }
    fn seen(c: &Client) -> Seen {
        let v = c.view();
        // Вынесенный ящик, который потом обыскали, рисуется обысканным.
        [sorted(v.bare.iter().filter(|c| !v.opened.contains(*c)).copied()), sorted(v.opened.iter().copied()), sorted(v.kept.iter().copied())]
    }
    let (inside, file) = (Inside::default(), File::default());
    let host = Client::host("Кот", Hosting { keep: keep(&file), ..inside.hosting("первая", 5) }).unwrap().known_as(7);
    let port = host.server_port().unwrap();
    let mut cs = vec![host];
    wait(&mut cs, "создатель вошёл", |cs| cs[0].phase() == Phase::Lobby);
    cs.push(guest(port, "Аня", 11));
    wait(&mut cs, "гость вошёл", |cs| cs[0].members().len() == 2);
    begin(&mut cs);
    let start = inside.ask(|g| {
        g.horde.bodies.clear();
        truth(g)
    });
    assert!(start[0].len() > 1000 && start[1].is_empty() && start[2].is_empty());
    wait(&mut cs, "вынесенные видны", |cs| cs.iter().all(|c| seen(c) == start));
    // Один ящик обыскали до дна, из другого взяли не всё, третий был пуст с самого начала.
    let after = inside.ask(|g| {
        let mut full: Vec<Cell> = g.loot.iter().filter(|l| l.1.len() > 1).map(|l| *l.0).collect();
        full.sort_unstable();
        let bare = *g.loot.keys().filter(|c| g.bare(**c)).min().unwrap();
        g.loot.get_mut(&full[0]).unwrap().clear();
        g.opened.extend([full[0], full[1], bare]);
        truth(g)
    });
    assert_eq!((after[0].len() + 1, after[1].len(), after[2].len()), (start[0].len(), 3, 1));
    wait(&mut cs, "обысканные видны", |cs| cs.iter().all(|c| seen(c) == after));
    cs.remove(0);
    wait(&mut cs, "гость узнал", |cs| all_in(cs, Phase::Lost(Why::Closed)));
    drop(cs);

    let host = Client::host("Кот", resume(&inside, &file, 0)).unwrap().known_as(7);
    let port = host.server_port().unwrap();
    let mut cs = vec![host];
    wait(&mut cs, "создатель вошёл", |cs| cs[0].phase() == Phase::Lobby && cs[0].members().len() == 2);
    cs.push(guest(port, "Аня", 11));
    wait(&mut cs, "гость вернулся", |cs| cs[0].members()[1].here);
    begin(&mut cs);
    wait(&mut cs, "после загрузки всё так же", |cs| cs.iter().all(|c| seen(c) == after));
}

/// Сюжет по сети: письмо есть у каждого, список у всех один, разные люди в один миг ставят разные вещи,
/// а вернувшийся после обрыва видит всё, что сделали без него.
#[test]
fn story_is_one_for_all() {
    let inside = Inside::default();
    let s = Server::start(inside.hosting("сюжет", 5)).unwrap();
    let mut cs = vec![join(&s, "Аня"), join(&s, "Боря"), join(&s, "Вера")];
    begin(&mut cs);
    let first = |c: &Client| c.view().story.clone().map(|v| v.stage);
    wait(&mut cs, "у всех письмо и список", |cs| cs.iter().all(|c| first(c) == Some(sim::Stage::Gather) && c.view().me.journal.first().is_some_and(|n| n.0.contains("Лунин"))));
    // Все трое у мотора, у каждого своё.
    let k: Vec<usize> = cs.iter().map(|c| c.view().k).collect();
    let k2 = k.clone();
    let look = inside.ask(move |g| {
        g.horde.bodies.clear();
        let s = g.c.field.stand;
        let hull = g.c.field.hull.iter().copied().filter(|c| c[1] == world::G + 1).min_by_key(|c| (c[0] - s[0]).abs() + (c[2] - s[2]).abs()).unwrap();
        for (n, item, much) in [(0, Item::Magneto, 1), (1, Item::Battery, 1), (2, Item::Fuel, 3)] {
            let p = &mut g.players[k2[n]];
            p.p = [s[0] as f32 + 0.5, s[1] as f32, s[2] as f32 + 0.5];
            p.put(item, much, None);
        }
        world::math::atan2((s[0] - hull[0]) as f32, (s[2] - hull[2]) as f32)
    });
    let put = |cs: &mut [Client], what: &str, press: &dyn Fn(usize) -> bool, done: &dyn Fn(&[Client]) -> bool| {
        let ok = spin(cs, WAIT, |k| Input { yaw: look, pitch: -0.6, press: press(k), hold: press(k), ..Default::default() }, |cs| done(cs));
        assert!(ok, "не дождались: {what}; {:?}", cs[0].view().story);
    };
    put(&mut cs, "все повернулись", &|_| false, &|cs| cs.iter().all(|c| c.view().time > 1.5));
    put(&mut cs, "всё поставлено", &|_| true, &|cs| cs.iter().all(|c| first(c) == Some(sim::Stage::Clear)));
    for c in &cs {
        let v = c.view();
        assert!(v.story.as_ref().unwrap().needs.iter().all(|n| n.1 == n.2) && [Item::Magneto, Item::Battery, Item::Fuel].iter().all(|&i| v.me.has(i) == 0));
    }
    // Вера пропала, без неё убрали пол-полосы. Вернулась и видит это.
    let ticket: Ticket = cs[2].ticket().unwrap().to_string().parse().unwrap();
    cs.pop();
    inside.ask(|g| (0..6).for_each(|i| g.story.cleared[i] = true));
    wait(&mut cs, "уборка видна", |cs| cs.iter().all(|c| c.view().story.as_ref().is_some_and(|v| v.cleared[5])));
    cs.push(Client::over(udp(), ticket.addr, "Вера", Rules::standard(), Some(ticket.token)));
    wait(&mut cs, "вернувшаяся видит то же", |cs| cs[2].phase() == Phase::Playing && cs[2].view().story == cs[0].view().story);
}
