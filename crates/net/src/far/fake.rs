//! Край Cloudflare для проверок: выдаёт туннели, принимает создателя по HTTP/2 и пускает к нему гостей по WebSocket.
//! Говорит то же, что настоящий, но без TLS и на этом же компьютере. Дорогу до него можно портить.
use super::capnp;
use super::{Route, lock};
use base64::prelude::{BASE64_STANDARD_NO_PAD, Engine};
use bytes::Bytes;
use h2::client::SendRequest;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{mpsc, watch};
use tokio::time::{Instant, sleep, sleep_until};

/// Дорога от каждой стороны до края и обратно.
#[derive(Clone, Copy, Default)]
pub struct Road {
    pub lag: Duration,
    pub jitter: Duration,
    /// Доля кусков, которые потерялись: TCP повторяет их, и всё, что позади, ждёт.
    pub loss: f32,
}

#[derive(Default)]
struct State {
    /// Подключённые туннели по имени узла.
    tunnels: Mutex<HashMap<String, SendRequest<Bytes>>>,
    /// Выданные пропуска, которые ещё в силе.
    valid: Mutex<Vec<String>>,
    made: AtomicU32,
    /// Не принимать никого.
    dark: AtomicBool,
    /// Отвечать на просьбу о туннеле «подождите».
    busy: AtomicBool,
}
pub struct Fake {
    state: Arc<State>,
    /// Каждое изменение рвёт все соединения.
    cut: watch::Sender<u32>,
    pub route: Route,
}

impl Fake {
    pub fn new(road: Road) -> Self {
        let state = Arc::new(State::default());
        let (cut, ear) = watch::channel(0);
        let (tx, rx) = std::sync::mpsc::channel();
        let s = state.clone();
        super::spawn(move || async move {
            let (api, edge, front) = (listen().await, listen().await, listen().await);
            let at = |l: &TcpListener| format!("127.0.0.1:{}", l.local_addr().unwrap().port());
            let route = Route { api: format!("http://{}/tunnel", at(&api)), edges: vec![at(&edge)], front: at(&front), stun: None, direct: false, plain: true };
            tx.send(route).unwrap();
            let each = async |l: TcpListener, kind: u8| {
                loop {
                    let (tcp, _) = l.accept().await.unwrap();
                    if s.dark.load(Ordering::Relaxed) {
                        continue;
                    }
                    let (s, mut ear) = (s.clone(), ear.clone());
                    ear.mark_unchanged();
                    tokio::spawn(async move {
                        let tcp = if kind == 0 { tcp } else { worse(tcp, road).await };
                        let work = async {
                            match kind {
                                0 => issue(tcp, &s).await,
                                1 => host(tcp, &s).await,
                                _ => _ = visit(tcp, &s).await,
                            }
                        };
                        tokio::select! {
                            () = work => {}
                            _ = ear.changed() => {}
                        }
                    });
                }
            };
            tokio::join!(each(api, 0), each(edge, 1), each(front, 2));
        })
        .unwrap();
        Fake { state, cut, route: rx.recv().unwrap() }
    }
    /// Порвать все соединения. Пропуска остаются в силе.
    pub fn cut(&self) {
        self.cut.send_modify(|n| *n += 1);
    }
    /// Край не отвечает.
    pub fn dark(&self, on: bool) {
        self.state.dark.store(on, Ordering::Relaxed);
        self.cut();
    }
    /// Забыть все туннели: старые коды больше не действуют.
    pub fn forget(&self) {
        lock(&self.state.valid).clear();
        self.cut();
    }
    pub fn busy(&self, on: bool) {
        self.state.busy.store(on, Ordering::Relaxed);
    }
    pub fn made(&self) -> u32 {
        self.state.made.load(Ordering::Relaxed)
    }
}

async fn listen() -> TcpListener {
    TcpListener::bind("127.0.0.1:0").await.unwrap()
}

/// Соединение через плохую дорогу: байты приходят по порядку, но с задержкой, а потерянный кусок держит остальные.
async fn worse(tcp: TcpStream, road: Road) -> TcpStream {
    tcp.set_nodelay(true).unwrap();
    if road.lag.is_zero() {
        return tcp;
    }
    let l = listen().await;
    let (near, far) = tokio::join!(TcpStream::connect(l.local_addr().unwrap()), l.accept());
    let (near, far) = (near.unwrap(), far.unwrap().0);
    near.set_nodelay(true).unwrap();
    far.set_nodelay(true).unwrap();
    let (ar, aw) = tcp.into_split();
    let (br, bw) = far.into_split();
    for (mut from, mut to) in [(ar, bw), (br, aw)] {
        let (tx, mut rx) = mpsc::unbounded_channel::<(Instant, Vec<u8>)>();
        tokio::spawn(async move {
            let mut rng = world::Rng::new(crate::random());
            let mut free = Instant::now();
            let mut b = [0; 1400];
            while let Ok(n @ 1..) = from.read(&mut b).await {
                let mut at = Instant::now() + road.lag + road.jitter.mul_f32(rng.f());
                while rng.chance(road.loss) {
                    at += road.lag * 2 + Duration::from_millis(20);
                }
                free = free.max(at);
                _ = tx.send((free, b[..n].to_vec()));
            }
        });
        tokio::spawn(async move {
            while let Some((at, b)) = rx.recv().await {
                sleep_until(at).await;
                if to.write_all(&b).await.is_err() {
                    break;
                }
            }
        });
    }
    near
}

/// Заголовки HTTP/1.1 до пустой строки.
async fn head(tcp: &mut TcpStream) -> Option<String> {
    let mut b = vec![];
    while !b.ends_with(b"\r\n\r\n") {
        b.push(tcp.read_u8().await.ok().filter(|_| b.len() < 8192)?);
    }
    String::from_utf8(b).ok()
}
fn field<'a>(h: &'a str, name: &str) -> &'a str {
    h.lines().find_map(|l| l.split_once(": ").filter(|p| p.0.eq_ignore_ascii_case(name))).map_or("", |p| p.1)
}

async fn issue(mut tcp: TcpStream, s: &State) {
    let Some(h) = head(&mut tcp).await else { return };
    assert!(h.starts_with("POST /tunnel"), "{h}");
    let (status, body) = if s.busy.load(Ordering::Relaxed) {
        ("429 Too Many Requests", String::new())
    } else {
        let n = s.made.fetch_add(1, Ordering::Relaxed) + 1;
        let host = format!("test-road-{n}.trycloudflare.com");
        lock(&s.valid).push(host.clone());
        // В пропуске лежит имя узла: по нему край узнает, чей это туннель.
        ("200 OK", format!(r#"{{"success":true,"errors":[],"result":{{"id":"00000000-0000-0000-0000-{n:012}","name":"","hostname":"{host}","account_tag":"{host}","secret":"AQID"}}}}"#))
    };
    _ = tcp.write_all(format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes()).await;
}

async fn host(tcp: TcpStream, s: &State) {
    let Ok((mut send, conn)) = h2::client::handshake::<_>(tcp).await else { return };
    let run = async { _ = conn.await };
    let control = async {
        let r = http::Request::builder().uri("http://edge/").header("cf-cloudflared-proxy-connection-upgrade", "control-stream").body(()).unwrap();
        let Ok((answer, mut out)) = send.send_request(r, false) else { return };
        let Ok(answer) = answer.await else { return };
        let mut body = answer.into_body();
        let mut b = vec![];
        // Имя узла лежит в пропуске строкой с нулём на конце.
        let name = loop {
            let Some(Ok(d)) = body.data().await else { return };
            b.extend(d);
            let text = String::from_utf8_lossy(&b).to_string();
            if let Some(k) = text.find("test-road-").filter(|_| b.len() > 200) {
                break text[k..].split('\0').next().unwrap().to_string();
            }
        };
        if !lock(&s.valid).contains(&name) {
            _ = out.send_data(capnp::reply(Err(("Unauthorized: Tunnel not found", false))).into(), false);
            sleep(Duration::from_secs(1)).await;
            return;
        }
        _ = out.send_data(capnp::reply(Ok("sin01")).into(), false);
        lock(&s.tunnels).insert(name, send.clone());
        while let Some(Ok(_)) = body.data().await {}
    };
    tokio::select! {
        () = run => {}
        () = control => {}
    }
}

/// Гость: рукопожатие HTTP/1.1, дальше байты как есть.
async fn visit(mut tcp: TcpStream, s: &State) -> Option<()> {
    let h = head(&mut tcp).await?;
    let path = h.split(' ').nth(1)?.to_string();
    let tunnel = lock(&s.tunnels).get(field(&h, "host")).cloned();
    let mut fail = async |code: &str| _ = tcp.write_all(format!("HTTP/1.1 {code}\r\nContent-Length: 0\r\n\r\n").as_bytes()).await;
    let Some(t) = tunnel else {
        fail("530 No Tunnel").await;
        return Some(());
    };
    let Ok(mut t) = t.ready().await else {
        fail("530 No Tunnel").await;
        return Some(());
    };
    let key = field(&h, "sec-websocket-key").to_string();
    let mut r = http::Request::builder().uri(format!("http://edge{path}"));
    if !key.is_empty() {
        r = r.header("cf-cloudflared-proxy-connection-upgrade", "websocket").header("sec-websocket-key", key.clone());
    }
    let (answer, mut out) = t.send_request(r.body(()).ok()?, key.is_empty()).ok()?;
    let answer = answer.await.ok()?;
    let user: Vec<String> = answer.headers().get("cf-cloudflared-response-headers")?.to_str().ok()?.split(';').map(|p| {
        let (k, v) = p.split_once(':').unwrap();
        let read = |s: &str| String::from_utf8(BASE64_STANDARD_NO_PAD.decode(s).unwrap()).unwrap();
        format!("{}: {}\r\n", read(k), read(v))
    }).collect();
    let good = !key.is_empty() && answer.status() == 200;
    let status = if good { "101 Switching Protocols".to_string() } else { format!("{} Answer", answer.status().as_u16()) };
    tcp.write_all(format!("HTTP/1.1 {status}\r\n{}\r\n", user.concat()).as_bytes()).await.ok()?;
    let mut body = answer.into_body();
    let (mut from, mut to) = tcp.split();
    let up = async {
        let mut b = [0; 4096];
        while let Ok(n @ 1..) = from.read(&mut b).await {
            out.reserve_capacity(n);
            if out.send_data(Bytes::copy_from_slice(&b[..n]), false).is_err() {
                break;
            }
        }
        _ = out.send_data(Bytes::new(), true);
    };
    let down = async {
        while let Some(Ok(d)) = body.data().await {
            _ = body.flow_control().release_capacity(d.len());
            if to.write_all(&d).await.is_err() {
                break;
            }
        }
    };
    if good {
        tokio::select! {
            () = up => {}
            () = down => {}
        }
    } else {
        down.await;
    }
    Some(())
}
