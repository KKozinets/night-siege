//! Сторона создателя: туннель Cloudflare без отдельной программы cloudflared.
//!
//! Так же, как cloudflared с протоколом http2: взять пропуск у `api.trycloudflare.com`, самому подключиться к краю
//! по TLS, а дальше роли меняются — край шлёт запросы, мы отвечаем. Первый запрос, управляющий: в нём мы называемся
//! пропуском (`capnp`). Остальные — гости: WebSocket или обычная страница, если ссылку открыли в браузере.
use super::capnp::{self, Answer, Pass};
use super::web::{DIAL, Stream, connect};
use super::{Route, lock};
use base64::prelude::{BASE64_STANDARD, BASE64_STANDARD_NO_PAD, Engine};
use bytes::Bytes;
use h2::server::SendResponse;
use h2::{Ping, RecvStream};
use http::{Request, Response, StatusCode};
use serde::Deserialize;
use std::sync::Mutex;
use std::time::Duration;
use tokio::time::{sleep, timeout};
use tokio_tungstenite::tungstenite::handshake::derive_accept_key;

const KIND: &str = "cf-cloudflared-proxy-connection-upgrade";
/// Страница и отказ короткие, а запросы к нам — только заголовки.
const HEADERS: u32 = 32 * 1024;

/// Почему не вышло.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Trouble {
    /// До Cloudflare не дозвонились.
    Away,
    /// Cloudflare просит подождать: слишком много туннелей с этого адреса.
    Busy,
    /// Пропуск больше не действует: нужен новый туннель, а с ним и новый код.
    Expired,
    /// Отказ словами Cloudflare.
    Refused(String),
}

/// Выданный туннель: пропуск и имя узла в интернете.
#[derive(Clone, Debug)]
pub struct Tunnel {
    pub pass: Pass,
    pub host: String,
}

#[derive(Deserialize)]
struct Issued {
    #[serde(default)]
    success: bool,
    result: Option<Given>,
    #[serde(default)]
    errors: Vec<Fault>,
}
#[derive(Deserialize)]
struct Given {
    id: String,
    hostname: String,
    account_tag: String,
    secret: String,
}
#[derive(Deserialize)]
struct Fault {
    #[serde(default)]
    message: String,
}

/// Попросить туннель. Ждёт ответа сети, поэтому зовут в отдельном потоке.
pub fn ask(api: &str) -> Result<Tunnel, Trouble> {
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(DIAL * 2)).http_status_as_error(false).build().into();
    let user = concat!("night-siege/", env!("CARGO_PKG_VERSION"));
    let mut r = agent.post(api).header("Content-Type", "application/json").header("User-Agent", user).send_empty().map_err(|_| Trouble::Away)?;
    let status = r.status().as_u16();
    if status == 429 {
        return Err(Trouble::Busy);
    }
    let body = r.body_mut().with_config().limit(1 << 20).read_to_string().map_err(|_| Trouble::Away)?;
    issued(status, &body)
}
fn issued(status: u16, body: &str) -> Result<Tunnel, Trouble> {
    let odd = || Trouble::Refused(format!("ответ {status}"));
    let r: Issued = serde_json::from_str(body).map_err(|_| odd())?;
    if let Some(e) = r.errors.into_iter().find(|e| !e.message.is_empty()) {
        return Err(Trouble::Refused(e.message.chars().take(200).collect()));
    }
    let g = r.result.filter(|_| r.success && (200..300).contains(&status)).ok_or_else(odd)?;
    let hex: Vec<u8> = g.id.bytes().filter(|b| *b != b'-').collect();
    let id = std::str::from_utf8(&hex).ok().and_then(|h| u128::from_str_radix(h, 16).ok()).ok_or_else(odd)?;
    let secret = BASE64_STANDARD.decode(&g.secret).map_err(|_| odd())?;
    // Пропуск уходит обратно одним сообщением, длинного не бывает.
    if hex.len() != 32 || secret.len() > 256 || g.account_tag.len() > 256 {
        return Err(odd());
    }
    Ok(Tunnel { pass: Pass { account: g.account_tag, secret, tunnel: id.to_be_bytes() }, host: g.hostname })
}

/// Кто отвечает гостям. `Gate` в игре.
pub trait Porter: Clone + Send + 'static {
    /// Путь запроса и, если это WebSocket, заголовки ответа уже готовы. Ответить можно не сразу.
    fn guest(self, path: String, call: Call) -> impl Future<Output = ()> + Send;
    /// Туннель принят краем.
    fn open(&self);
}

/// Запрос гостя, на который ещё не ответили.
pub struct Call {
    request: Request<RecvStream>,
    respond: SendResponse<Bytes>,
}
impl Call {
    pub fn socket(&self) -> bool {
        self.request.headers().get(KIND).is_some_and(|v| v == "websocket")
    }
    /// Согласиться на WebSocket. None — край уже ушёл.
    pub fn accept(mut self) -> Option<Stream> {
        // Край проверяет ответ на ключ браузера так же, как проверил бы сам браузер.
        let key = self.request.headers().get("sec-websocket-key").map(|k| derive_accept_key(k.as_bytes())).unwrap_or_default();
        let r = answer(StatusCode::OK, &[("Connection", "Upgrade"), ("Upgrade", "websocket"), ("Sec-WebSocket-Accept", &key)]);
        let send = self.respond.send_response(r, false).ok()?;
        Some(Stream { send, recv: self.request.into_body(), rest: Bytes::new() })
    }
    /// Ответить страницей. mark — отказ наш, а не Cloudflare: гость их различает.
    pub fn page(mut self, status: StatusCode, mark: &str, text: &str) {
        let len = text.len().to_string();
        let mut r = answer(status, &[("Content-Type", "text/html; charset=utf-8"), ("Content-Length", &len), ("Cache-Control", "no-store"), (super::gate::MARK, mark)]);
        r.headers_mut().insert("content-length", text.len().into());
        if let Ok(mut s) = self.respond.send_response(r, text.is_empty())
            && !text.is_empty()
        {
            _ = s.send_data(Bytes::copy_from_slice(text.as_bytes()), true);
        }
    }
}

/// Заголовки для гостя край ждёт в одном своём: имена и значения в base64.
fn answer(status: StatusCode, all: &[(&str, &str)]) -> Response<()> {
    let code = |s: &str| BASE64_STANDARD_NO_PAD.encode(s);
    let user: Vec<String> = all.iter().map(|(k, v)| format!("{}:{}", code(k), code(v))).collect();
    Response::builder().status(status).header("cf-cloudflared-response-headers", user.join(";")).header("cf-cloudflared-response-meta", r#"{"src":"origin"}"#).body(()).expect("заголовки верны")
}

/// Держать связь с краем, пока она не оборвётся. Возвращает, отчего оборвалась.
/// tries — какая по счёту попытка подряд; client — случайный номер этой программы.
pub async fn hold(route: &Route, edge: &str, t: &Tunnel, client: [u8; 16], tries: u8, door: impl Porter) -> Trouble {
    let Ok(io) = connect(route, edge, "h2.cftunnel.com", true).await else { return Trouble::Away };
    let mut b = h2::server::Builder::new();
    b.max_concurrent_streams(64).max_header_list_size(HEADERS).initial_window_size(1 << 18).initial_connection_window_size(1 << 20);
    let Ok(Ok(mut h)) = timeout(DIAL, b.handshake::<_, Bytes>(io)).await else { return Trouble::Away };
    let mut pulse = h.ping_pong();
    let beat = async {
        let Some(p) = &mut pulse else { return };
        // Телефон сменил сеть, а система ещё считает старое соединение живым: без пульса ждали бы минуты.
        while let Ok(Ok(_)) = timeout(Duration::from_secs(8), p.ping(Ping::opaque())).await {
            sleep(Duration::from_secs(4)).await;
        }
    };
    let why = Mutex::new(None);
    let serve = async {
        let mut jobs = tokio::task::JoinSet::new();
        // Край молчит после рукопожатия — это не край.
        let mut wait = DIAL;
        loop {
            let next = tokio::select! {
                r = timeout(wait, h.accept()) => r,
                Some(end) = jobs.join_next(), if !jobs.is_empty() => {
                    // Управляющий поток кончился: дальше эта связь бесполезна.
                    match end {
                        Ok(Some(t)) => return *lock(&why) = Some(t),
                        _ => continue,
                    }
                }
            };
            let Ok(Some(Ok((request, mut respond)))) = next else { return };
            wait = Duration::from_secs(1 << 30);
            match request.headers().get(KIND).map(|v| v.as_bytes()) {
                Some(b"control-stream") => {
                    let (pass, door) = (t.pass.clone(), door.clone());
                    jobs.spawn(async move { Some(control(request, respond, &pass, client, tries, door).await) });
                }
                Some(b"update-configuration") => {
                    if let Ok(mut s) = respond.send_response(Response::new(()), false) {
                        _ = s.send_data(Bytes::from_static(b"{\"lastAppliedVersion\":0,\"err\":null}"), true);
                    }
                }
                _ => {
                    let (path, door) = (request.uri().path().to_string(), door.clone());
                    jobs.spawn(async move {
                        door.guest(path, Call { request, respond }).await;
                        None
                    });
                }
            }
        }
    };
    tokio::select! {
        () = serve => {}
        () = beat => {}
    }
    lock(&why).take().unwrap_or(Trouble::Away)
}

/// Управляющий поток: назваться и держать его открытым.
async fn control(request: Request<RecvStream>, mut respond: SendResponse<Bytes>, pass: &Pass, client: [u8; 16], tries: u8, door: impl Porter) -> Trouble {
    let Ok(mut send) = respond.send_response(Response::new(()), false) else { return Trouble::Away };
    if send.send_data(capnp::register(pass, client, tries).into(), false).is_err() {
        return Trouble::Away;
    }
    let (mut recv, mut b, mut said) = (request.into_body(), vec![], false);
    loop {
        let next = if said { Ok(recv.data().await) } else { timeout(DIAL * 2, recv.data()).await };
        let Ok(Some(Ok(d))) = next else { return Trouble::Away };
        _ = recv.flow_control().release_capacity(d.len());
        // После ответа край в этот поток не пишет, а если пишет, нам это не нужно.
        if said {
            continue;
        }
        b.extend(d);
        match capnp::answer(&mut b) {
            Ok(None) => {}
            Ok(Some(Answer::Open(_))) => {
                said = true;
                _ = send.send_data(capnp::finish().into(), false);
                door.open();
            }
            Ok(Some(Answer::Refused { cause, again })) => {
                // Прежняя связь этой же программы ещё числится на том узле: другой узел примет.
                return if again || cause.contains("already connected") || cause.contains("EDUPCONN") { Trouble::Refused(cause) } else { Trouble::Expired };
            }
            Err(()) => return Trouble::Refused("непонятный ответ".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn issued_tunnel_is_read() {
        let ok = r#"{"success":true,"result":{"id":"6ff42ae2-765d-4adf-8112-31c55c1551ef","name":"","hostname":"bold-river.trycloudflare.com","account_tag":"abc","secret":"AQID"},"errors":[]}"#;
        let t = issued(200, ok).unwrap();
        assert_eq!((t.host.as_str(), t.pass.secret.as_slice(), t.pass.tunnel[0], t.pass.tunnel[15]), ("bold-river.trycloudflare.com", &[1, 2, 3][..], 0x6f, 0xef));
        assert_eq!(issued(500, r#"{"success":false,"errors":[{"code":1101,"message":"try later"}]}"#).err(), Some(Trouble::Refused("try later".into())));
        for (status, body) in [(200, "<html>"), (200, "{}"), (503, ok), (200, &*ok.replace("6ff42ae2", "zz"))] {
            assert!(issued(status, body).is_err());
        }
    }

    #[test]
    fn edge_roots_are_whole() {
        use tokio_rustls::rustls::pki_types::{CertificateDer, pem::PemObject};
        assert_eq!(CertificateDer::pem_slice_iter(include_bytes!("edge.pem")).flatten().count(), 3);
    }
}
