//! Сервер и два клиента по UDP в настоящем времени. Раз в секунду сервер кладёт рядом слепок своей партии, клиенты
//! сравнивают с ним всё, что показывают игроку. Разница на пути по сети проходит сама, ошибка — та, что держится.
use crate::director::{Director, Score};
use crate::{Args, memory};
use hive::Mind;
use net::*;
use save::{Blocks, Meta, pack, unpack};
use sim::scout::Style;
use sim::{Fire, Game, Player, Rules, Setup, Trap};
use std::collections::BTreeMap;
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use world::*;

/// Столько сверок подряд разница должна держаться, чтобы считаться ошибкой.
const HOLD: u32 = 6;
/// Дальше тело сверять незачем: на границе видимости оно то есть, то нет.
const SEEN: f32 = 130.0;

/// Партия глазами сервера.
struct Truth {
    n: u32,
    time: f32,
    day: u32,
    edits: BTreeMap<Cell, B>,
    opened: Set<Cell>,
    /// Обысканные, где что-то осталось, и вынесенные до игроков.
    kept: Set<Cell>,
    bare: Set<Cell>,
    parts: Vec<u32>,
    drops: Vec<sim::Drop>,
    traps: Vec<Trap>,
    fires: Vec<Fire>,
    players: Vec<Player>,
    /// Место, живо ли, спит ли город (тогда тела на экране отстают сильнее).
    bodies: Vec<(V3, bool)>,
    asleep: bool,
}

#[derive(Default)]
struct Shared {
    truth: Mutex<Option<Arc<Truth>>>,
    score: Mutex<Score>,
    file: Mutex<Option<Vec<u8>>>,
    mind: Mutex<Option<Mind>>,
    /// Самая долгая запись партии и её размер.
    saving: Mutex<(Duration, usize)>,
    status: [Mutex<Status>; 2],
    cut: [AtomicBool; 2],
    restart: AtomicBool,
    stop: AtomicBool,
}
#[derive(Default, Clone)]
struct Status {
    phase: String,
    k: usize,
    hp: f32,
    bodies: usize,
    traffic: Traffic,
    /// Самая полная секунда, байт.
    peak: u64,
    /// Сверок сделано, ошибки, возвращений в партию, самое долгое, начатых партий.
    looks: u32,
    bad: Vec<String>,
    backs: u32,
    longest: f32,
    games: u32,
    slow: u32,
}
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Кабель, который можно выдернуть.
struct Cable(Box<dyn Wire>, Arc<Shared>, usize);
impl Wire for Cable {
    fn send(&mut self, to: SocketAddr, data: &[u8]) {
        if !self.1.cut[self.2].load(Relaxed) {
            self.0.send(to, data);
        }
    }
    fn recv(&mut self) -> Option<(SocketAddr, Vec<u8>)> {
        let got = self.0.recv()?;
        (!self.1.cut[self.2].load(Relaxed)).then_some(got)
    }
}

fn truth(g: &Game, n: u32) -> Truth {
    Truth {
        n,
        time: g.time,
        day: g.day,
        edits: g.c.w.edits.iter().map(|c| (*c, g.c.w.get(*c))).collect(),
        opened: g.opened.clone(),
        kept: g.opened.iter().filter(|c| g.kept(**c)).copied().collect(),
        bare: g.c.boxes.iter().map(|b| b.0).filter(|c| g.bare(*c)).collect(),
        parts: g.parts.clone(),
        drops: g.drops.clone(),
        traps: g.traps.iter().map(|t| Trap { t: 0.0, ..*t }).collect(),
        fires: g.fires.iter().map(|f| Fire { t: 0.0, ..*f }).collect(),
        players: g.players.clone(),
        bodies: g.horde.bodies.iter().map(|b| (b.p, b.alive())).collect(),
        asleep: g.all_asleep(),
    }
}

fn write(s: &Shared, g: &Game, seats: &[Seat]) {
    let t = Instant::now();
    let blocks = lock(&s.mind).as_ref().map(|m| ("hive".to_string(), m.store())).into_iter().collect::<Blocks>();
    match pack(g, &Meta { seats: seats.to_vec(), ..Meta::new(g, "", 0) }, &blocks) {
        Ok(b) => {
            let mut most = lock(&s.saving);
            *most = (most.0.max(t.elapsed()), b.len());
            *lock(&s.file) = Some(b);
        }
        Err(e) => println!("ОШИБКА: партия не сохранилась: {e}"),
    }
}

/// Сервер с разумом улья, постановщиком и автосохранением, как у создателя партии в игре.
fn hosting(s: &Arc<Shared>, a: &Args, port: u16, file: Option<Vec<u8>>) -> Hosting {
    let (rules, plain) = (Rules::standard(), a.plain);
    let mut setup = Setup::new(a.seed, &rules);
    let memory: Arc<Mutex<Option<Vec<u8>>>> = Arc::default();
    // Когда записали в прошлый раз: загруженную партию сразу писать снова незачем.
    let mut saved = 0.0;
    let resume = file.map(|b| {
        let meta = save::meta(&b).expect("сохранение читается");
        (setup, saved) = (meta.setup, meta.lived);
        let memory = memory.clone();
        let open = move |r: Rules| {
            let (g, _, blocks) = unpack(&b, r).map_err(|e| e.to_string())?;
            *lock(&memory) = blocks.get("hive").cloned();
            Ok(g)
        };
        Resume { seats: meta.seats, open: Arc::new(open) }
    });
    let shared = s.clone();
    let mind: MakeMind = Box::new(move |g| {
        let old = lock(&memory).take();
        *lock(&shared.mind) = Some(old.map_or_else(|| Mind::new(g), |b| Mind::restore(g, None, &b).expect("память улья подходит")));
        *lock(&shared.truth) = None;
        let (s, mut director, mut n) = (shared.clone(), Director::new(*lock(&shared.score)), 0u32);
        Box::new(move |g| {
            if let Some(m) = &mut *lock(&s.mind) {
                m.tick(g);
            }
            if !plain {
                director.step(g);
                *lock(&s.score) = director.score;
            }
            n += 1;
            if n.is_multiple_of(HZ) {
                *lock(&s.truth) = Some(Arc::new(truth(g, n)));
            }
        })
    });
    let shared = s.clone();
    let keep: Keep = Box::new(move |g, seats, stop| {
        if g.lived < saved {
            saved = 0.0;
        }
        if g.end.is_none() && (stop || g.lived - saved > save::AUTO_EVERY) {
            saved = g.lived;
            write(&shared, g, seats);
        }
    });
    Hosting { name: "long".into(), setup, rules, port: Some(port), mind: Some(mind), resume, keep: Some(keep), ..Default::default() }
}

/// Чем экран игрока отличается от партии на сервере.
fn differ(c: &Client, t: &Truth) -> Vec<String> {
    let (v, mut out) = (c.view(), vec![]);
    let Some(me) = t.players.get(v.k) else { return vec!["номер игрока".into()] };
    let w = &c.city().expect("город построен").w;
    out.extend(t.edits.iter().filter(|(at, b)| w.get(**at) != **b).map(|(at, b)| format!("блок {at:?}: {:?} вместо {b:?}", w.get(*at))));
    out.extend(w.edits.iter().filter(|at| !t.edits.contains_key(*at)).map(|at| format!("лишняя правка {at:?}")));
    let mut say = |bad: bool, what: &str| {
        if bad {
            out.push(what.into());
        }
    };
    say(v.opened != t.opened, "обысканные ящики");
    say(v.kept != t.kept, "остатки в ящиках");
    // Список приходит один раз; обысканный ящик вынесенным уже не считается.
    say(v.bare.iter().filter(|c| !v.opened.contains(*c)).copied().collect::<Set<Cell>>() != t.bare, "вынесенные ящики");
    say(v.parts != t.parts, "детали машины");
    say(v.drops != t.drops, "вещи на земле");
    say(v.traps != t.traps, "ловушки");
    say(v.fires != t.fires, "огонь");
    say(v.day != t.day, "день");
    say(v.me.bag != me.bag || v.me.weapon != me.weapon, "сумка");
    say(v.me.things != me.things, "состояние вещей");
    say(v.me.journal.len() != me.journal.len(), "записки");
    say((v.me.hp - me.hp).abs() > 15.0, "здоровье");
    say((v.me.food - me.food).abs() > 5.0 || (v.me.water - me.water).abs() > 5.0, "еда и вода");
    say(v.me.fallen.is_some() != me.fallen.is_some() || v.me.down != me.down, "лежит или нет");
    say(dist(v.me.p, me.p) > 8.0, "своё место");
    for o in &v.others {
        let p = &t.players[o.k];
        say(o.here != p.away.is_none(), "товарищ на связи");
        if o.here && p.away.is_none() {
            say(dist(o.player.p, p.p) > 8.0, "место товарища");
            say(o.player.weapon != p.weapon, "оружие товарища");
            say(o.player.fallen.is_some() != p.fallen.is_some(), "товарищ лежит");
        }
    }
    if !t.asleep {
        let shown: BTreeMap<usize, &BodyView> = v.bodies.iter().map(|b| (b.id as usize, b)).collect();
        for (i, (p, alive)) in t.bodies.iter().enumerate() {
            match shown.get(&i) {
                None if dist(*p, me.p) < SEEN => out.push(format!("тела {i} нет на экране")),
                Some(b) if b.alive != *alive => out.push(format!("тело {i} живо: {}", b.alive)),
                Some(b) if dist(b.p, *p) > 7.0 => out.push(format!("тело {i} не там")),
                _ => {}
            }
        }
    }
    out
}

fn enter(s: &Arc<Shared>, a: &Args, k: usize, port: u16, token: Option<u64>) -> Client {
    let mut wire: Box<dyn Wire> = Box::new(Udp::bind([0]).expect("свободный порт"));
    if a.lag > 0.0 || a.loss > 0.0 {
        let lag = Duration::from_secs_f32(a.lag / 1000.0);
        wire = Box::new(Noisy::new(wire, Faults { loss: a.loss / 100.0, twice: 0.01, lag, jitter: lag / 5 }, k as u64 + 1));
    }
    Client::over(Box::new(Cable(wire, s.clone(), k)), (Ipv4Addr::LOCALHOST, port).into(), ["Аня", "Боря"][k], Rules::standard(), token).known_as(k as u64 + 1)
}

/// Игрок: клиент, бот и сверка.
fn play(s: &Arc<Shared>, a: &Args, k: usize, port: u16) {
    let mut c = enter(s, a, k, port, None);
    let mut st = Status::default();
    let (mut bot, mut ready, mut lost): (Option<Puppet>, bool, Option<Instant>) = (None, false, None);
    let (mut phase, mut last, mut looked) = (c.phase(), Instant::now(), 0);
    let mut held: BTreeMap<String, u32> = BTreeMap::new();
    let (mut second, mut before) = (Instant::now(), 0);
    let mut ended: Option<Instant> = None;
    while !s.stop.load(Relaxed) {
        if k == 1 && s.restart.swap(false, Relaxed) {
            // Игра закрыта и открыта снова: пропуск тот же, всё остальное с нуля.
            let token = c.ticket().map(|t| t.token);
            drop(c);
            c = enter(s, a, k, port, token);
            (bot, before) = (None, 0);
            lost = Some(Instant::now());
        }
        let dt = last.elapsed().as_secs_f32();
        st.slow += (dt > 0.1) as u32;
        last = Instant::now();
        let input = bot.as_mut().filter(|_| c.phase() == Phase::Playing).map_or_else(Input::default, |b| b.input(&c, dt));
        c.poll(dt, &input);
        for n in c.take_news() {
            match n {
                News::Cancelled(why) => println!("ОШИБКА, игрок {k}: старт сорвался: {why}"),
                News::Began => {
                    held.clear();
                    match lost.take() {
                        Some(t) => (st.backs, st.longest) = (st.backs + 1, st.longest.max(t.elapsed().as_secs_f32())),
                        None => st.games += 1,
                    }
                }
                _ => {}
            }
        }
        if phase != c.phase() {
            phase = c.phase();
            ready = false;
            if matches!(phase, Phase::Returning | Phase::Lost(_)) {
                lost.get_or_insert_with(Instant::now);
            }
        }
        match phase {
            Phase::Lost(why) => {
                st.bad.push(format!("игрок {k} потерял партию: {why}"));
                st.phase = format!("{phase:?}");
                *lock(&s.status[k]) = st;
                return;
            }
            Phase::Lobby => {
                (bot, ended) = (None, None);
                if !ready && !c.members().is_empty() {
                    c.ready(true);
                    ready = true;
                }
                if c.members().iter().filter(|m| m.here).count() == 2 && c.can_start() {
                    c.start();
                }
            }
            Phase::Playing => {
                let dirty = c.take_dirty();
                c.take_fx();
                if bot.is_none() {
                    bot = Puppet::new(*c.setup(), 2).ok().map(|p| p.scout([Style::Careful, Style::Bold][k]));
                    last = Instant::now();
                }
                if let Some(b) = &mut bot {
                    b.changed(dirty);
                }
                if c.view().summary.is_some() && ended.get_or_insert_with(Instant::now).elapsed().as_secs() > 5 {
                    // Просит создатель; у второго игрока просьба ничего не меняет.
                    c.again();
                    ended = Some(Instant::now());
                }
                let t = lock(&s.truth).clone();
                if let Some(t) = t.filter(|t| t.n != looked && c.view().time >= t.time && !s.cut[k].load(Relaxed)) {
                    looked = t.n;
                    // Своя картина мира старше слепка больше чем на две секунды: партия новая или сверять уже поздно.
                    if c.view().time - t.time < 2.0 || t.asleep {
                        st.looks += 1;
                        let now = differ(&c, &t);
                        held.retain(|d, _| now.contains(d));
                        for d in now {
                            let n = held.entry(d.clone()).or_default();
                            *n += 1;
                            if *n == HOLD {
                                println!("РАСХОЖДЕНИЕ, игрок {k}, секунда {:.0}: {d}", t.time);
                                st.bad.push(d);
                            }
                        }
                    }
                }
            }
            _ => {}
        }
        let tr = c.traffic();
        if second.elapsed().as_secs_f32() >= 1.0 {
            (st.peak, before, second) = (st.peak.max(tr.got.saturating_sub(before)), tr.got, Instant::now());
        }
        let v = c.view();
        (st.phase, st.k, st.hp, st.bodies, st.traffic) = (format!("{phase:?}"), v.k, v.me.hp, v.bodies.len(), tr);
        *lock(&s.status[k]) = st.clone();
        std::thread::sleep(Duration::from_millis(16).saturating_sub(last.elapsed()));
    }
}

/// Что случится со связью в эту минуту.
fn trouble(minute: u32, hurry: bool) -> Option<&'static str> {
    // Те же беды, но без передышек между ними.
    let minute = if hurry { [0, 0, 4, 17, 10, 8][minute as usize % 6] } else { minute };
    match minute {
        m if m % 12 == 4 => Some("обрыв у игрока 0 на 15 с"),
        m if m % 12 == 8 => Some("обрыв у игрока 1 на 60 с"),
        m if m % 12 == 10 => Some("игрок 1 перезапустил игру"),
        m if m % 20 == 17 => Some("сервер упал, партия продолжается с сохранения"),
        _ => None,
    }
}

pub fn run(a: &Args) -> Result<u32, String> {
    let s = Arc::new(Shared::default());
    let mut server = Some(Server::start(hosting(&s, a, 0, None)).map_err(|e| e.to_string())?);
    let port = server.as_ref().map_or(0, Server::port);
    let bad = std::thread::scope(|scope| {
        let all: Vec<_> = (0..2).map(|k| {
            let s = &s;
            scope.spawn(move || {
                // Вторым входит всегда Боря.
                std::thread::sleep(Duration::from_millis(500 * k as u64));
                play(s, a, k, port);
            })
        }).collect();
        let t0 = Instant::now();
        let (mut old, mut first, mut worst) = ([Traffic::default(); 2], 0.0, Stats::default());
        let mut bad = 0;
        for minute in 1..=a.mins.ceil() as u32 {
            // Полминуты на беду, остальное — спокойно.
            let what = trouble(minute, a.hurry).filter(|_| !a.calm && minute as f32 + 1.0 < a.mins);
            let mut spent = Duration::ZERO;
            if let Some(w) = what {
                println!("-- {w}");
                match w.as_bytes()[..] {
                    _ if w.contains("на 15 с") || w.contains("на 60 с") => {
                        let k = w.contains("игрока 1") as usize;
                        spent = Duration::from_secs(if k == 0 { 15 } else { 60 });
                        s.cut[k].store(true, Relaxed);
                        std::thread::sleep(spent);
                        s.cut[k].store(false, Relaxed);
                    }
                    _ if w.contains("перезапустил") => s.restart.store(true, Relaxed),
                    _ => {
                        // Прощание до клиентов не доходит, как при настоящем падении.
                        s.cut.iter().for_each(|c| c.store(true, Relaxed));
                        drop(server.take());
                        // Что уже летело по плохой сети, тоже пропадает.
                        std::thread::sleep(Duration::from_secs(1));
                        let file = lock(&s.file).clone();
                        s.cut.iter().for_each(|c| c.store(false, Relaxed));
                        match Server::start(hosting(&s, a, port, file)) {
                            Ok(n) => server = Some(n),
                            Err(e) => {
                                println!("ОШИБКА: сервер не поднялся: {e}");
                                bad += 1;
                                break;
                            }
                        }
                    }
                }
            }
            std::thread::sleep(Duration::from_secs(60).min(Duration::from_secs_f32((a.mins - minute as f32 + 1.0) * 60.0)).saturating_sub(spent));
            let st: Vec<Status> = s.status.iter().map(|x| lock(x).clone()).collect();
            let sv = server.as_ref().map(Server::stats).unwrap_or_default();
            (worst.tick_max, worst.heavy, worst.late) = (worst.tick_max.max(sv.tick_max), worst.heavy.max(sv.heavy), worst.late.max(sv.late));
            let mem = memory();
            if minute == 3 {
                first = mem;
            }
            let game = lock(&s.truth).as_ref().map_or(String::new(), |t| format!("день {}, живых тел {} из {}, правок {}, на земле {}{}", t.day, t.bodies.iter().filter(|b| b.1).count(), t.bodies.len(), t.edits.len(), t.drops.len(), if t.asleep { ", все спят" } else { "" }));
            println!("[{:4.1} мин] {game}, {:?}", t0.elapsed().as_secs_f32() / 60.0, *lock(&s.score));
            println!("    сервер: тик {:.2} мс, худший {:.0}, дольше 10 мс {}, дольше 33 мс {} из {}; запись партии до {:.0} мс; память {mem:.0} МБ", sv.tick_avg.as_secs_f32() * 1e3, sv.tick_max.as_secs_f32() * 1e3, sv.heavy, sv.late, sv.ticks, lock(&s.saving).0.as_secs_f32() * 1e3);
            for (k, x) in st.iter().enumerate() {
                let kbit = |a: u64, b: u64| a.saturating_sub(b) as f32 * 8.0 / 1000.0 / 60.0;
                println!("    игрок {k}: {}, hp {:.0}, тел {}, приём {:.0} кбит/с (пик {:.0}), отдача {:.0}, поправок {} из {}, сверок {}, ошибок {}, возвращений {} (до {:.1} с), долгих кадров {}", x.phase, x.hp, x.bodies, kbit(x.traffic.got, old[k].got), x.peak as f32 * 8.0 / 1000.0, kbit(x.traffic.sent, old[k].sent), x.traffic.fixes.saturating_sub(old[k].fixes), x.traffic.checks.saturating_sub(old[k].checks), x.looks, x.bad.len(), x.backs, x.longest, x.slow);
                old[k] = x.traffic;
            }
            if !server.as_ref().is_some_and(Server::alive) || all.iter().any(|t| t.is_finished()) {
                println!("ОШИБКА: сервер или клиент остановился");
                bad += 1;
                break;
            }
        }
        s.stop.store(true, Relaxed);
        for t in all {
            bad += t.join().is_err() as u32;
        }
        let saving = *lock(&s.saving);
        println!("ИТОГ: {:.1} мин, сид {}, {:?}, память на третьей минуте {first:.0} МБ, в конце {:.0}; худший тик {:.0} мс; запись партии до {:.0} мс, {} КБ", t0.elapsed().as_secs_f32() / 60.0, a.seed, *lock(&s.score), memory(), worst.tick_max.as_secs_f32() * 1e3, saving.0.as_secs_f32() * 1e3, saving.1 / 1024);
        for (k, x) in s.status.iter().enumerate() {
            let x = lock(x);
            println!("  игрок {k}: партий {}, возвращений {}, сверок {}, ошибки {:?}", x.games, x.backs, x.looks, x.bad.iter().take(20).collect::<Vec<_>>());
            bad += x.bad.len() as u32;
        }
        bad
    });
    Ok(bad)
}
