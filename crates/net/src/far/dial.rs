//! Вход по коду у гостя: соединение с туннелем создателя, которое после обрыва поднимается само. Для клиента это `Wire`.
use super::gate::MARK;
use super::peer::Peer;
use super::socks::Socks;
use super::web::{DIAL, Pipe, connect, limits, talk};
use super::{Code, Route, lock, spawn};
use crate::wire::{HERE, Wire};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, watch};
use tokio::time::{sleep, timeout};
use tokio_tungstenite::tungstenite::Error;
use tokio_tungstenite::{WebSocketStream, client_async_with_config};

/// Почему по коду не войти.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fail {
    /// Нет дороги до Cloudflare.
    Away,
    /// Такого туннеля нет.
    Gone,
    /// Адрес верный, тайна нет.
    Wrong,
    /// У создателя уже слишком много гостей.
    Full,
    /// Отказал сам Cloudflare, вот код ответа.
    Blocked(u16),
}
impl fmt::Display for Fail {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Fail::Away => f.write_str("Нет связи с Cloudflare. Проверьте интернет на этом устройстве"),
            Fail::Gone => f.write_str("По этому коду никого нет. Попросите прислать новый"),
            Fail::Wrong => f.write_str("Код не подошёл. Сверьте последние шесть знаков"),
            Fail::Full => f.write_str("К создателю уже подключено слишком много людей"),
            Fail::Blocked(n) => write!(f, "Cloudflare не пускает к создателю (ответ {n}). Попробуйте ещё раз через минуту"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dialed {
    Trying,
    /// Соединение есть или было: дальше за связью следит `Client`.
    Ready,
    Failed(Fail),
}

struct Mate {
    peer: Peer,
    state: Mutex<Dialed>,
    code: Mutex<Code>,
}

/// Провод гостя. Живёт, пока его не выбросят.
pub struct Far {
    mate: Arc<Mate>,
    stop: watch::Sender<bool>,
}
impl Far {
    pub fn dial(code: &Code, route: Route) -> std::io::Result<Self> {
        let socks = Arc::new(Socks::new(&route));
        let mate = Arc::new(Mate { peer: Peer::new(false, None, socks.clone()), state: Mutex::new(Dialed::Trying), code: Mutex::new(code.clone()) });
        let (stop, ear) = watch::channel(false);
        let m = mate.clone();
        spawn(move || work(m, socks, route, ear))?;
        Ok(Far { mate, stop })
    }
    /// Что со связью: видно и когда провод уже отдан клиенту.
    pub fn eye(&self) -> Eye {
        Eye(self.mate.clone())
    }
}
/// Что со связью гостя.
#[derive(Clone)]
pub struct Eye(Arc<Mate>);
impl Eye {
    pub fn state(&self) -> Dialed {
        *lock(&self.0.state)
    }
    /// Код мог смениться, пока шла партия.
    pub fn code(&self) -> Code {
        lock(&self.0.code).clone()
    }
    /// Пакеты идут прямо, мимо Cloudflare.
    pub fn straight(&self) -> bool {
        self.0.peer.straight()
    }
    /// Пакетов ушло прямо, через туннель и пропущено из-за затора.
    pub fn ways(&self) -> [u32; 3] {
        std::array::from_fn(|k| self.0.peer.ways[k].load(std::sync::atomic::Ordering::Relaxed))
    }
}
impl Drop for Far {
    fn drop(&mut self) {
        _ = self.stop.send(true);
    }
}
impl Wire for Far {
    fn send(&mut self, _: SocketAddr, data: &[u8]) {
        self.mate.peer.send(data);
    }
    fn recv(&mut self) -> Option<(SocketAddr, Vec<u8>)> {
        self.recv_at().map(|p| (p.1, p.2))
    }
    fn recv_at(&mut self) -> Option<(Instant, SocketAddr, Vec<u8>)> {
        self.mate.peer.recv().map(|(t, b)| (t, HERE, b))
    }
}

async fn work(m: Arc<Mate>, socks: Arc<Socks>, route: Route, mut stop: watch::Receiver<bool>) {
    let tick = async {
        loop {
            sleep(Duration::from_millis(50)).await;
            m.peer.tick();
            if let Some(c) = m.peer.moved().and_then(|c| c.parse().ok()) {
                *lock(&m.code) = c;
            }
        }
    };
    let bye = async {
        _ = stop.wait_for(|s| *s).await;
        sleep(Duration::from_millis(200)).await;
    };
    tokio::select! {
        () = bye => {}
        () = async { tokio::join!(socks.listen(|from, b| m.peer.datagram(from, b)), tick, calls(&m, &socks, &route)); } => {}
    }
}

/// Звонить, пока провод жив.
async fn calls(m: &Mate, socks: &Socks, route: &Route) {
    let me = crate::random();
    let mut misses = 0u32;
    loop {
        let code = lock(&m.code).clone();
        match call(route, &code, me).await {
            Ok(ws) => {
                misses = 0;
                *lock(&m.state) = Dialed::Ready;
                let (to, out) = mpsc::unbounded_channel();
                let n = m.peer.attach(to);
                let find = async {
                    if let Some(s) = &route.stun {
                        socks.ask(s).await;
                    }
                    std::future::pending::<()>().await;
                };
                tokio::select! {
                    () = talk(ws, &m.peer, n, out) => {}
                    () = find => {}
                }
            }
            Err(f) => {
                misses += 1;
                let new = *lock(&m.state) == Dialed::Trying;
                // Туннель создателя мог моргнуть, а имя ещё не разойтись. Остальные отказы от повтора не изменятся.
                if new && (misses >= 3 || !matches!(f, Fail::Away | Fail::Gone)) {
                    *lock(&m.state) = Dialed::Failed(f);
                    // Игра покажет причину и выбросит провод.
                    std::future::pending::<()>().await;
                }
            }
        }
        sleep(Duration::from_millis(500 << misses.min(4))).await;
    }
}

async fn call(route: &Route, code: &Code, me: u64) -> Result<WebSocketStream<Box<dyn Pipe>>, Fail> {
    let host = code.host();
    // Сначала обычным путём, по имени. Имя свежее, и сервер имён его может не знать: тогда к краю напрямую.
    let mut io = if route.plain { None } else { connect(route, &format!("{host}:443"), &host, false).await.ok() };
    if io.is_none() {
        io = connect(route, &route.front, &host, false).await.ok();
    }
    let io = io.ok_or(Fail::Away)?;
    let url = format!("{}://{host}/{}/{me:016x}", if route.plain { "ws" } else { "wss" }, code.secret);
    match timeout(DIAL, client_async_with_config(url, io, Some(limits()))).await {
        Ok(Ok((ws, _))) => Ok(ws),
        Ok(Err(Error::Http(r))) => {
            let ours = r.headers().get(MARK).and_then(|v| v.to_str().ok());
            Err(match (ours, r.status().as_u16()) {
                (Some("wrong"), _) => Fail::Wrong,
                (Some(_), _) => Fail::Full,
                // 530 и 1033 Cloudflare отвечает, когда за адресом никого нет, 404 — когда нет и адреса.
                (None, 404 | 410 | 500..) => Fail::Gone,
                (None, n) => Fail::Blocked(n),
            })
        }
        _ => Err(Fail::Away),
    }
}
