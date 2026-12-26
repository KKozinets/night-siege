//! Проверка сети без графики: участник партии с ботом вместо человека.
//!
//! net-check find                    показать лобби в локальной сети
//! net-check host --players 2        создать лобби, дождаться двоих, начать и играть
//! net-check join                    найти лобби, войти, нажать «Готов» и играть
//! net-check rejoin <пропуск>        вернуться в партию после обрыва
//! net-check solo                    одиночная игра через память
//!
//! Ключи: --name имя, --secs секунд игры, --lobby часть названия,
//! --seed сид, --day минут в сутках, --density плотность улья, если партию создаёте вы,
//! --at адрес компьютера с лобби, если само не нашлось,
//! --players сколько ждать, если создатель вы (на отдельном сервере это первый вошедший),
//! --id постоянный номер игрока (для продолжения партии),
//! --save файл, куда записать партию в конце, --load файл, с которого её продолжить, если создатель вы,
//! --far файл: создателю — попросить код для входа через интернет и записать его сюда, --code код — войти по нему,
//! --direct 0 не пробовать прямой путь мимо Cloudflare, --wait сколько секунд создателю ждать людей.
//! --loss процент потерь, --lag задержка в одну сторону в мс.
use net::*;
use sim::{Game, Rules};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

struct Args {
    name: String,
    secs: f32,
    seed: Option<u64>,
    day: Option<f32>,
    density: Option<f32>,
    lobby: String,
    at: Option<String>,
    players: usize,
    id: u64,
    save: Option<PathBuf>,
    load: Option<PathBuf>,
    faults: Faults,
    far: Option<PathBuf>,
    code: Option<String>,
    route: far::Route,
    wait: u64,
}

/// Записать партию, когда сервер закрывается.
fn keep(path: PathBuf) -> Keep {
    Box::new(move |g: &Game, seats: &[Seat], stop| {
        if stop {
            let meta = save::Meta { seats: seats.to_vec(), ..save::Meta::new(g, "", save::now()) };
            let r = save::pack(g, &meta, &save::Blocks::new()).map_err(|e| e.to_string()).and_then(|b| std::fs::write(&path, b).map_err(|e| e.to_string()));
            println!("сохранение: {}", r.map_or_else(|e| e, |()| path.display().to_string()));
        }
    })
}
fn load(path: &PathBuf) -> Result<(sim::Setup, Resume), String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let meta = save::meta(&bytes).map_err(|e| e.to_string())?;
    println!("сохранение: день {}, прожито {}, места {:?}", meta.day, sim::span(meta.lived), meta.seats.iter().map(|s| &s.name).collect::<Vec<_>>());
    let open = move |r: Rules| save::unpack(&bytes, r).map(|l| l.0).map_err(|e| e.to_string());
    Ok((meta.setup, Resume { seats: meta.seats, open: Arc::new(open) }))
}

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let what = args.next().unwrap_or("find".into());
    let ticket = if what == "rejoin" { Some(args.next().ok_or("нужен пропуск")?.parse::<Ticket>()?) } else { None };
    let mut a = Args { name: "Проверка".into(), secs: 60.0, seed: None, day: None, density: None, lobby: String::new(), at: None, players: 2, id: random(), save: None, load: None, faults: Faults::default(), far: None, code: None, route: far::Route::default(), wait: 120 };
    while let Some(k) = args.next() {
        let v = args.next().ok_or(format!("после {k} нужно значение"))?;
        let num = || v.parse::<f32>().map_err(|_| format!("{k}: {v} — не число"));
        match k.as_str() {
            "--name" => a.name = v,
            "--secs" => a.secs = num()?,
            "--seed" => a.seed = Some(v.parse().map_err(|_| format!("{v} — не сид"))?),
            "--day" => a.day = Some(num()?),
            "--density" => a.density = Some(num()?),
            "--lobby" => a.lobby = v,
            "--at" => a.at = Some(v),
            "--players" => a.players = num()? as usize,
            "--id" => a.id = v.parse().map_err(|_| format!("{v} — не номер"))?,
            "--save" => a.save = Some(v.into()),
            "--load" => a.load = Some(v.into()),
            "--far" => a.far = Some(v.into()),
            "--code" => a.code = Some(v),
            "--direct" => a.route.direct = num()? > 0.0,
            "--wait" => a.wait = num()? as u64,
            "--loss" => a.faults.loss = num()? / 100.0,
            "--lag" => {
                a.faults.lag = Duration::from_secs_f32(num()?.max(0.0) / 1000.0);
                a.faults.jitter = a.faults.lag / 5;
            }
            _ => return Err(format!("неизвестный ключ {k}")),
        }
    }
    let io = |e: std::io::Error| e.to_string();
    let mut hosting = Hosting::default();
    let s = &mut hosting.setup;
    s.seed = a.seed.unwrap_or(s.seed);
    s.day = a.day.unwrap_or(s.day);
    s.density = a.density.unwrap_or(s.density);
    hosting.keep = a.save.clone().map(keep);
    if let Some(p) = &a.load {
        let (setup, resume) = load(p)?;
        (hosting.setup, hosting.resume) = (setup, Some(resume));
    }
    let client = match what.as_str() {
        "find" => return find(&a, 5.0).map(|_| ()),
        "host" => Client::host(&a.name, hosting).map_err(io)?,
        "solo" => {
            a.players = 1;
            Client::solo(&a.name, hosting).map_err(io)?
        }
        "join" if a.code.is_some() => call(&a, &a.code.as_deref().unwrap_or_default().parse()?, None)?,
        "join" => enter(&a, find(&a, 15.0)?.ok_or("подходящего лобби не слышно")?.addr, None)?,
        "rejoin" => ticket.map_or(Err("нужен пропуск".into()), |t| match &t.to {
            Place::Near(at) => enter(&a, *at, Some(t.token)),
            Place::Far(c) => call(&a, c, Some(t.token)),
        })?,
        _ => return Err("что делать: find, host, join, rejoin, solo".into()),
    };
    play(client.known_as(a.id), &a)
}

fn enter(a: &Args, addr: std::net::SocketAddr, token: Option<u64>) -> Result<Client, String> {
    let udp = Udp::bind([0]).map_err(|e| e.to_string())?;
    let f = a.faults;
    let wire: Box<dyn Wire> = if f.loss > 0.0 || !f.lag.is_zero() { Box::new(Noisy::new(Box::new(udp), f, 1)) } else { Box::new(udp) };
    Ok(Client::over(wire, addr, &a.name, Rules::standard(), token))
}

fn call(a: &Args, code: &far::Code, token: Option<u64>) -> Result<Client, String> {
    println!("входим по коду {code}");
    Ok(Client::through(far::Far::dial(code, a.route.clone()).map_err(|e| e.to_string())?, &a.name, Rules::standard(), token))
}

/// Печатает список лобби, когда он меняется; возвращает первое, куда можно войти.
fn find(a: &Args, secs: f32) -> Result<Option<Found>, String> {
    let mut f = Finder::new().map_err(|e| e.to_string())?.known_as(a.id);
    a.at.as_ref().map_or(Ok(()), |ip| f.ask(ip))?;
    let (t0, mut shown) = (Instant::now(), String::new());
    while t0.elapsed().as_secs_f32() < secs {
        let list = f.poll();
        let text: String = list.iter().map(|l| format!("  «{}» {} — {} из {}{}{}\n", l.name, l.addr, l.players, l.max, if l.yours() { ", ваше место свободно" } else if l.open { "" } else { ", партия идёт" }, if l.same_version { "" } else { ", другая версия игры" })).collect();
        if text != shown {
            println!("[{:4.1} с] лобби в сети:\n{}", t0.elapsed().as_secs_f32(), if text.is_empty() { "  никого\n" } else { &text });
            shown = text;
        }
        if let Some(l) = list.iter().find(|l| l.can_join() && l.name.contains(&a.lobby)).filter(|_| secs > 5.0) {
            return Ok(Some(l.clone()));
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    Ok(None)
}

fn play(mut c: Client, a: &Args) -> Result<(), String> {
    let frame = Duration::from_millis(16);
    let (t0, mut last, mut next) = (Instant::now(), Instant::now(), 0.0);
    let (mut bot, mut began, mut phase): (Option<Puppet>, Option<Instant>, _) = (None, None, c.phase());
    let (mut ready, mut started, mut blocks, mut fx, mut before) = (false, false, 0, 0, Traffic::default());
    if let Some(p) = c.server_port().filter(|p| *p > 0) {
        println!("лобби создано, порт UDP {p}");
    }
    if a.far.is_some() {
        c.invite_by(a.route.clone());
    }
    let mut door = far::Door::Shut;
    loop {
        let dt = last.elapsed().as_secs_f32();
        last = Instant::now();
        let input = bot.as_mut().map_or_else(Input::default, |b| b.input(&c, dt));
        c.poll(dt, &input);
        for n in c.take_news() {
            println!("[{:4.1} с] {n:?}", t0.elapsed().as_secs_f32());
            if n == News::Began {
                before = c.traffic();
                began.get_or_insert_with(Instant::now);
                if let Some(t) = c.ticket() {
                    println!("пропуск для возвращения: {t}");
                }
            }
        }
        if phase != c.phase() {
            phase = c.phase();
            println!("[{:4.1} с] {phase:?}", t0.elapsed().as_secs_f32());
        }
        if c.door() != door {
            door = c.door();
            println!("[{:4.1} с] вход через интернет: {door:?}", t0.elapsed().as_secs_f32());
            if let (far::Door::Open(code), Some(f)) = (&door, &a.far) {
                println!("код {code}, ссылка {}", code.link());
                std::fs::write(f, code.to_string()).map_err(|e| e.to_string())?;
            }
            if let far::Door::Broken(why) = &door {
                return Err(why.clone());
            }
        }
        match phase {
            Phase::Lost(why) => return Err(why.to_string()),
            Phase::Lobby => {
                began = None;
                if !ready && !c.members().is_empty() {
                    c.ready(true);
                    ready = true;
                }
                if !started && c.members().iter().filter(|m| m.here).count() >= a.players && c.can_start() {
                    c.start();
                    started = true;
                }
                if t0.elapsed().as_secs() > a.wait {
                    return Err(format!("партия не началась за {} с", a.wait));
                }
            }
            Phase::Playing => {
                let dirty = c.take_dirty();
                blocks += dirty.len();
                fx += c.take_fx().len();
                // Свою копию города бот строит, когда сид уже известен.
                if bot.is_none()
                    && c.seed().is_some() {
                        println!("настройки: {:?}, цель: {}", c.setup(), c.goal());
                        bot = Some(Puppet::new(*c.setup(), c.members().len())?);
                    }
                if let Some(b) = &mut bot {
                    b.changed(dirty);
                }
            }
            _ => {}
        }
        if let Some(b) = began {
            let t = b.elapsed().as_secs_f32();
            let v = c.view();
            if t >= next {
                next = t + 5.0;
                let (n, sec) = (c.traffic(), t.max(0.1));
                let rate = |a: u64, b: u64| (a - b) as f32 * 8.0 / 1000.0 / sec;
                println!(
                    "[игра {t:4.0} с] место {:.1} {:.1} {:.1}, hp {:.0}, банок {}, тел видно {}, ближайший друг {:.1}, блоков {blocks}, звуков {fx}, задержка {:.0} мс, приём {:.0} кбит/с, отдача {:.0} кбит/с, поправок {} из {} (худшая {:.2})",
                    v.me.p[0], v.me.p[1], v.me.p[2], v.me.hp, v.me.has(sim::Item::Can), v.bodies.len(),
                    v.others.iter().map(|o| world::dist(o.player.p, v.me.p)).fold(f32::INFINITY, f32::min),
                    n.rtt * 1e3, rate(n.got, before.got), rate(n.sent, before.sent), n.fixes, n.checks, n.worst
                );
                if let Some(e) = c.far() {
                    let [straight, tunnel, skipped] = e.ways();
                    println!("              {}: пакетов прямо {straight}, через туннель {tunnel}, пропущено {skipped}", if e.straight() { "связь прямая" } else { "связь через Cloudflare" });
                }
                if let Some(s) = c.server_stats() {
                    println!("              сервер: тик в среднем {:.2} мс, худший {:.1} мс, самая полная секунда {:.0} кбит", s.tick_avg.as_secs_f32() * 1e3, s.tick_max.as_secs_f32() * 1e3, s.peak as f32 * 8.0 / 1000.0);
                }
            }
            if t > a.secs || v.summary.is_some() {
                println!("ИТОГ день {}, прожито {}, {:?}, журнал: {:?}", v.day, sim::span(v.lived), v.summary, v.me.log.iter().map(|l| l.1.as_str()).collect::<Vec<_>>());
                return Ok(());
            }
        }
        std::thread::sleep(frame.saturating_sub(last.elapsed()));
    }
}
