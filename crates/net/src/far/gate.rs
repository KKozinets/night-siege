//! Вход через интернет у создателя: туннель, код и гости, которые по нему пришли. Для сервера партии это `Wire`.
use super::edge::{self, Call, Porter, Trouble, Tunnel};
use super::peer::{Pact, Peer, whose};
use super::socks::Socks;
use super::web::{connect, limits, talk};
use super::{Code, Route, code, lock, spawn};
use crate::wire::Wire;
use http::StatusCode;
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::{Notify, Semaphore, mpsc, watch};
use tokio::time::{sleep, timeout};
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::protocol::Role;

/// Заголовок наших отказов. Без него отказал сам Cloudflare.
pub const MARK: &str = "x-night-siege";
/// Гостей помним не больше стольких: трое играют, остальные места на тех, кто вошёл заново.
const GUESTS: usize = 8;
/// О госте, которого не слышно столько, забываем. Место в партии держит сервер, а не мы.
const FORGET: Duration = Duration::from_secs(300);
/// Неверных кодов одновременно и сколько ждёт ответа каждый: вместе это восемь попыток в секунду на весь интернет.
const WRONG: usize = 8;
const WAIT: Duration = Duration::from_secs(1);
/// Без связи с краем дольше этого берём новый туннель.
const STALE: Duration = Duration::from_secs(120);

/// Что показать создателю.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub enum Door {
    /// Партия видна только в своей сети.
    #[default]
    Shut,
    /// Просим у Cloudflare код.
    Opening,
    Open(Code),
    /// Связь с Cloudflare пропала, восстанавливаем её. Код пока прежний.
    Lost(Code),
    /// Не вышло: готовый текст для экрана.
    Broken(String),
}

struct Guest {
    /// Номер, который гость придумал себе сам: по нему узнаём его после обрыва.
    me: u64,
    /// Каким адресом он выглядит для сервера партии.
    at: SocketAddr,
    peer: Arc<Peer>,
}

#[derive(Default)]
struct Run {
    stop: Option<watch::Sender<bool>>,
    thread: Option<JoinHandle<()>>,
}

pub struct Hall {
    state: Mutex<Door>,
    guests: Mutex<Vec<Guest>>,
    count: AtomicU32,
    run: Mutex<Run>,
}
/// Ручка входа: открыть, закрыть, узнать код.
#[derive(Clone)]
pub struct Gate(Arc<Hall>);
impl Default for Gate {
    fn default() -> Self {
        Gate(Arc::new(Hall { state: Mutex::default(), guests: Mutex::default(), count: AtomicU32::new(0), run: Mutex::default() }))
    }
}
impl Gate {
    pub fn door(&self) -> Door {
        lock(&self.0.state).clone()
    }
    /// Попросить код. Пока он есть или уже просим, ничего не делает.
    pub fn open(&self, route: Route) {
        if !matches!(self.door(), Door::Shut | Door::Broken(_)) {
            return;
        }
        self.close();
        *lock(&self.0.state) = Door::Opening;
        let (stop, ear) = watch::channel(false);
        let hall = self.0.clone();
        let mut run = lock(&self.0.run);
        match spawn(move || work(hall, route, ear)) {
            Ok(t) => *run = Run { stop: Some(stop), thread: Some(t) },
            Err(e) => *lock(&self.0.state) = Door::Broken(format!("Не получилось открыть сеть: {e}")),
        }
    }
    /// Убрать код: по нему больше не войти, а кто вошёл, теряет связь.
    pub fn close(&self) {
        let run = std::mem::take(&mut *lock(&self.0.run));
        if let Some(s) = run.stop {
            _ = s.send(true);
        }
        // Поток дошлёт прощания и выйдет.
        let t0 = Instant::now();
        while run.thread.as_ref().is_some_and(|t| !t.is_finished()) && t0.elapsed() < Duration::from_secs(1) {
            std::thread::sleep(Duration::from_millis(2));
        }
        lock(&self.0.guests).clear();
        *lock(&self.0.state) = Door::Shut;
    }
    /// Сколько гостей на связи и у скольких из них прямой путь.
    pub fn guests(&self) -> (usize, usize) {
        let g = lock(&self.0.guests);
        let on = |g: &&Guest| g.peer.silence() < Duration::from_secs(8);
        (g.iter().filter(on).count(), g.iter().filter(on).filter(|g| g.peer.straight()).count())
    }
}

/// Конец для сервера партии. Исчез сервер — закрылся и вход.
pub struct GateWire(pub Gate);
impl Drop for GateWire {
    fn drop(&mut self) {
        self.0.close();
    }
}
impl Wire for GateWire {
    fn send(&mut self, to: SocketAddr, data: &[u8]) {
        if let Some(g) = lock(&self.0.0.guests).iter().find(|g| g.at == to) {
            g.peer.send(data);
        }
    }
    fn recv(&mut self) -> Option<(SocketAddr, Vec<u8>)> {
        self.recv_at().map(|p| (p.1, p.2))
    }
    fn recv_at(&mut self) -> Option<(Instant, SocketAddr, Vec<u8>)> {
        let mut g = lock(&self.0.0.guests);
        let k = g.iter().position(|g| g.peer.waiting())?;
        let got = g[k].peer.recv().map(|(t, b)| (t, g[k].at, b));
        // Следующим отвечает другой: один болтливый гость не заслоняет остальных.
        g[k..].rotate_left(1);
        got
    }
}

/// Отвечает краю. Один на туннель.
#[derive(Clone)]
struct Desk {
    hall: Arc<Hall>,
    socks: Arc<Socks>,
    secret: Arc<str>,
    wrong: Arc<Semaphore>,
    /// Туннель принят краем: сколько раз.
    opened: watch::Sender<u32>,
    /// Пришёл гость: пора узнать свой внешний адрес.
    came: Arc<Notify>,
}
impl Desk {
    /// Место для гостя: прежнее, если он уже был, или новое.
    fn seat(&self, me: u64) -> Option<Arc<Peer>> {
        let mut g = lock(&self.hall.guests);
        if let Some(g) = g.iter().find(|g| g.me == me) {
            return Some(g.peer.clone());
        }
        if g.len() >= GUESTS {
            // Давно молчащий уступает место.
            let k = (0..g.len()).max_by_key(|k| g[*k].peer.silence()).filter(|k| g[*k].peer.silence() > Duration::from_secs(15))?;
            g.remove(k);
        }
        let n = self.hall.count.fetch_add(1, Ordering::Relaxed) + 1;
        // Сеть 240.0.0.0/4 никому не выдают: с настоящим адресом не спутать.
        let at = SocketAddr::from((Ipv4Addr::from_bits(0xF000_0000 | n & 0x0FFF_FFFF), 1));
        let peer = Arc::new(Peer::new(true, Some(Pact::new()), self.socks.clone()));
        g.push(Guest { me, at, peer: peer.clone() });
        Some(peer)
    }
}
impl Porter for Desk {
    async fn guest(self, path: String, call: Call) {
        let mut parts = path.trim_matches('/').split('/');
        if parts.next() != Some(&*self.secret) {
            let Ok(_turn) = self.wrong.try_acquire() else { return call.page(StatusCode::TOO_MANY_REQUESTS, "busy", "") };
            sleep(WAIT).await;
            return call.page(StatusCode::FORBIDDEN, "wrong", "");
        }
        if !call.socket() {
            return call.page(StatusCode::OK, "here", PAGE);
        }
        let Some(me) = parts.next().and_then(|t| u64::from_str_radix(t, 16).ok()) else { return call.page(StatusCode::BAD_REQUEST, "bad", "") };
        let Some(peer) = self.seat(me) else { return call.page(StatusCode::SERVICE_UNAVAILABLE, "full", "") };
        let Some(io) = call.accept() else { return };
        let ws = WebSocketStream::from_raw_socket(io, Role::Server, Some(limits())).await;
        let (to, out) = mpsc::unbounded_channel();
        let n = peer.attach(to);
        self.came.notify_one();
        talk(ws, &peer, n, out).await;
    }
    fn open(&self) {
        self.opened.send_modify(|n| *n += 1);
    }
}

/// Ссылку открыли в браузере.
const PAGE: &str = concat!(
    r#"<!doctype html><html lang="ru"><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>Night Siege</title>"#,
    r#"<style>body{background:#1a1814;color:#e9e1cf;font:20px/1.5 sans-serif;margin:12vh auto;max-width:32em;padding:0 1em}</style>"#,
    r#"<p>Вас зовут в партию Night Siege.<p>Скопируйте эту ссылку, откройте игру, «Игра по сети», вставьте ссылку в поле «Код друга» и нажмите «Войти».</html>"#
);

fn words(t: &Trouble) -> String {
    match t {
        Trouble::Away => "Cloudflare не отвечает. Проверьте интернет и брандмауэр: нужен исходящий порт TCP 7844".into(),
        Trouble::Busy => "Слишком много кодов подряд. Попробуйте через несколько минут".into(),
        Trouble::Expired => "Cloudflare отозвал код. Получите новый".into(),
        Trouble::Refused(s) => format!("Cloudflare не дал код: {s}. Попробуйте ещё раз"),
    }
}

async fn work(hall: Arc<Hall>, route: Route, mut stop: watch::Receiver<bool>) {
    let socks = Arc::new(Socks::new(&route));
    let desk = Desk { hall: hall.clone(), socks: socks.clone(), secret: code::secret().into(), wrong: Arc::new(Semaphore::new(WRONG)), opened: watch::Sender::new(0), came: Arc::default() };
    let hear = socks.listen(|from, b| {
        if let Some(id) = whose(b) {
            let peer = lock(&hall.guests).iter().find(|g| g.peer.id() == Some(id)).map(|g| g.peer.clone());
            if let Some(p) = peer {
                p.datagram(from, b);
            }
        }
    });
    let tick = async {
        loop {
            sleep(Duration::from_millis(50)).await;
            let all: Vec<Arc<Peer>> = {
                let mut g = lock(&hall.guests);
                g.retain(|g| g.peer.silence() < FORGET);
                g.iter().map(|g| g.peer.clone()).collect()
            };
            all.iter().for_each(|p| p.tick());
        }
    };
    let find = async {
        loop {
            desk.came.notified().await;
            if let Some(s) = &route.stun {
                socks.ask(s).await;
            }
        }
    };
    let bye = async {
        _ = stop.wait_for(|s| *s).await;
        // Новых не ждём, прощания сервера дойдут: туннель и отправка ещё живы.
        sleep(Duration::from_millis(250)).await;
    };
    tokio::select! {
        () = bye => {}
        () = async { tokio::join!(hear, tick, find); } => {}
        t = tunnels(&route, &desk) => *lock(&hall.state) = Door::Broken(words(&t)),
    }
}

/// Держать туннель открытым. Возвращается, только если первый код получить не вышло.
async fn tunnels(route: &Route, desk: &Desk) -> Trouble {
    let show = |d: Door| *lock(&desk.hall.state) = d;
    let mut client = [0; 16];
    super::fill(&mut client);
    let mut was: Option<Code> = None;
    loop {
        let api = route.api.clone();
        let t = match tokio::task::spawn_blocking(move || edge::ask(&api)).await.unwrap_or(Err(Trouble::Away)) {
            Ok(t) => t,
            Err(t) if was.is_none() => return t,
            // Партия идёт: просим, пока не дадут.
            Err(_) => {
                sleep(Duration::from_secs(10)).await;
                continue;
            }
        };
        let Some(code) = Code::new(&t.host, &desk.secret) else { return Trouble::Refused(format!("незнакомый адрес {}", t.host)) };
        match serve(route, desk, &t, client, &code, was.is_none()).await {
            Ok(()) => was = Some(code),
            Err(t) => return t,
        }
        show(Door::Opening);
    }
}

/// Один туннель от первого подключения до смерти. first — партия ещё закрыта, ошибку надо показать, а не чинить.
async fn serve(route: &Route, desk: &Desk, t: &Tunnel, client: [u8; 16], code: &Code, first: bool) -> Result<(), Trouble> {
    let show = |d: Door| *lock(&desk.hall.state) = d;
    let (mut tries, mut shown, mut down) = (0u8, false, Instant::now());
    let mut opened = desk.opened.subscribe();
    loop {
        opened.mark_unchanged();
        let edge = &route.edges[tries as usize % route.edges.len()];
        let mut up = false;
        let end = {
            let hold = edge::hold(route, edge, t, client, tries, desk.clone());
            let live = async {
                if opened.changed().await.is_err() {
                    return;
                }
                up = true;
                // Туннель принят, но адрес расходится по краю ещё секунду-другую. Код, который пока не работает, не показываем.
                if !shown {
                    for _ in 0..40 {
                        if reach(route, code).await {
                            break;
                        }
                        sleep(Duration::from_millis(500)).await;
                    }
                }
                show(Door::Open(code.clone()));
                if !shown && !first {
                    lock(&desk.hall.guests).iter().for_each(|g| g.peer.tell(&code.to_string()));
                }
                shown = true;
                std::future::pending::<()>().await;
            };
            tokio::select! {
                t = hold => t,
                () = live => Trouble::Away,
            }
        };
        if up {
            (tries, down) = (0, Instant::now());
        }
        if end == Trouble::Expired {
            return if shown || !first { Ok(()) } else { Err(end) };
        }
        // Первый раз человек ждёт перед экраном: двух попыток на каждый край хватит.
        if first && !shown && tries as usize + 1 >= route.edges.len() * 2 {
            return Err(end);
        }
        if shown && down.elapsed() > STALE {
            return Ok(());
        }
        if shown {
            show(Door::Lost(code.clone()));
        }
        tries = tries.saturating_add(1);
        sleep(Duration::from_millis(500 << tries.min(4))).await;
    }
}

/// Открывается ли адрес снаружи. Идём к краю напрямую: серверы имён могли запомнить, что такого имени ещё нет.
async fn reach(route: &Route, code: &Code) -> bool {
    let ask = async {
        let mut io = connect(route, &route.front, &code.host(), false).await.ok()?;
        let q = format!("GET /{} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n\r\n", code.secret, code.host());
        io.write_all(q.as_bytes()).await.ok()?;
        let mut b = [0; 12];
        io.read_exact(&mut b).await.ok()?;
        (&b[9..] == b"200").then_some(())
    };
    timeout(Duration::from_secs(5), ask).await.is_ok_and(|r| r.is_some())
}
