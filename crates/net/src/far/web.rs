//! Веб-часть: соединение с краем Cloudflare, WebSocket поверх него и разговор с собеседником.
use super::Route;
use super::peer::Peer;
use bytes::Bytes;
use futures_util::{SinkExt, StreamExt};
use h2::{RecvStream, SendStream};
use std::io;
use std::pin::Pin;
use std::sync::{Arc, LazyLock};
use std::task::{Context, Poll, ready};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::net::TcpStream;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::time::timeout;
use tokio_rustls::TlsConnector;
use tokio_rustls::rustls::pki_types::{CertificateDer, ServerName, pem::PemObject};
use tokio_rustls::rustls::{ClientConfig, RootCertStore, crypto::aws_lc_rs};
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::{Message, protocol::WebSocketConfig};

/// На соединение и рукопожатие, каждое по отдельности.
pub const DIAL: Duration = Duration::from_secs(8);
/// Молчание дольше — соединения больше нет, хотя система об этом ещё не знает.
const DEAD: Duration = Duration::from_secs(12);
/// Так часто пишем, даже если сказать нечего.
const ALIVE: Duration = Duration::from_secs(3);
/// Самое длинное сообщение: пакет игры и наши пять байт. Список адресов короче.
const MOST: usize = 2048;

/// Соединение с TLS или, в проверках, без него.
pub trait Pipe: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Pipe for T {}

/// Корни, которыми подписан край туннелей: у Cloudflare для него свой удостоверяющий центр. Взяты из открытого кода cloudflared.
const EDGE_ROOTS: &[u8] = include_bytes!("edge.pem");

fn tls(edge: bool) -> TlsConnector {
    static BOTH: LazyLock<[TlsConnector; 2]> = LazyLock::new(|| {
        [false, true].map(|edge| {
            let mut roots = RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
            if edge {
                roots.add_parsable_certificates(CertificateDer::pem_slice_iter(EDGE_ROOTS).flatten());
            }
            // Свой поставщик шифров, а не общий на программу: порядок запуска не важен.
            let c = ClientConfig::builder_with_provider(aws_lc_rs::default_provider().into()).with_safe_default_protocol_versions().expect("версии TLS есть");
            TlsConnector::from(Arc::new(c.with_root_certificates(roots).with_no_client_auth()))
        })
    });
    BOTH[edge as usize].clone()
}

/// Соединиться с `to` (узел:порт) и назваться там `name`. edge — туннельный край со своими корнями.
pub async fn connect(route: &Route, to: &str, name: &str, edge: bool) -> io::Result<Box<dyn Pipe>> {
    let late = |_| io::Error::from(io::ErrorKind::TimedOut);
    let mut all: Vec<_> = timeout(DIAL, tokio::net::lookup_host(to)).await.map_err(late)??.collect();
    // IPv6 у многих объявлен, но не работает.
    all.sort_by_key(|a| a.is_ipv6());
    let mut last = io::Error::from(io::ErrorKind::NotFound);
    // Соседние адреса одного края равны: если молчат три, дело не в них.
    for a in all.into_iter().take(3) {
        match timeout(DIAL / 2, TcpStream::connect(a)).await.map_err(late).and_then(|r| r) {
            Ok(tcp) => {
                // Пакеты маленькие и частые: склеивать их нельзя.
                tcp.set_nodelay(true)?;
                if route.plain {
                    return Ok(Box::new(tcp));
                }
                let name = ServerName::try_from(name.to_string()).map_err(io::Error::other)?;
                return Ok(Box::new(timeout(DIAL, tls(edge).connect(name, tcp)).await.map_err(late)??));
            }
            Err(e) => last = e,
        }
    }
    Err(last)
}

/// Две половины потока HTTP/2 как одно соединение.
pub struct Stream {
    pub send: SendStream<Bytes>,
    pub recv: RecvStream,
    /// Пришедшее, что ещё не прочли.
    pub rest: Bytes,
}
fn broken(e: h2::Error) -> io::Error {
    io::Error::other(e)
}
impl AsyncRead for Stream {
    fn poll_read(mut self: Pin<&mut Self>, cx: &mut Context, to: &mut ReadBuf) -> Poll<io::Result<()>> {
        while self.rest.is_empty() {
            match ready!(self.recv.poll_data(cx)) {
                Some(Ok(b)) => {
                    // Место в окне возвращается сразу: читают быстро, а сообщения короткие.
                    self.recv.flow_control().release_capacity(b.len()).map_err(broken)?;
                    self.rest = b;
                }
                Some(Err(e)) => return Poll::Ready(Err(broken(e))),
                None => return Poll::Ready(Ok(())),
            }
        }
        let n = self.rest.len().min(to.remaining());
        to.put_slice(&self.rest.split_to(n));
        Poll::Ready(Ok(()))
    }
}
impl AsyncWrite for Stream {
    fn poll_write(mut self: Pin<&mut Self>, cx: &mut Context, b: &[u8]) -> Poll<io::Result<usize>> {
        if b.is_empty() {
            return Poll::Ready(Ok(0));
        }
        self.send.reserve_capacity(b.len());
        loop {
            let have = self.send.capacity();
            if have > 0 {
                let n = have.min(b.len());
                self.send.send_data(Bytes::copy_from_slice(&b[..n]), false).map_err(broken)?;
                return Poll::Ready(Ok(n));
            }
            match ready!(self.send.poll_capacity(cx)) {
                Some(Ok(_)) => {}
                Some(Err(e)) => return Poll::Ready(Err(broken(e))),
                None => return Poll::Ready(Err(io::ErrorKind::BrokenPipe.into())),
            }
        }
    }
    fn poll_flush(self: Pin<&mut Self>, _: &mut Context) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }
    fn poll_shutdown(mut self: Pin<&mut Self>, _: &mut Context) -> Poll<io::Result<()>> {
        _ = self.send.send_data(Bytes::new(), true);
        Poll::Ready(Ok(()))
    }
}

pub fn limits() -> WebSocketConfig {
    WebSocketConfig::default().max_message_size(Some(MOST)).max_frame_size(Some(MOST)).write_buffer_size(0)
}

/// Соединение кончилось, как бы ни кончилась его задача.
struct Hang<'a>(&'a Peer, u32);
impl Drop for Hang<'_> {
    fn drop(&mut self) {
        self.0.detach(self.1);
    }
}

/// Возить сообщения собеседника, пока соединение живо или его не сменило новое.
pub async fn talk<S: Pipe>(ws: WebSocketStream<S>, peer: &Peer, number: u32, mut out: UnboundedReceiver<Vec<u8>>) {
    let _hang = Hang(peer, number);
    let (mut to, mut from) = ws.split();
    let write = async {
        loop {
            // Соединение прикрыли с нашей стороны — отправитель исчез.
            let m = match timeout(ALIVE, out.recv()).await {
                Ok(Some(b)) => Message::Binary(b.into()),
                Ok(None) => break,
                Err(_) => Message::Ping(Bytes::new()),
            };
            if to.send(m).await.is_err() {
                return;
            }
        }
        _ = timeout(Duration::from_millis(300), to.close()).await;
    };
    let read = async {
        while let Ok(Some(Ok(m))) = timeout(DEAD, from.next()).await {
            let fine = match m {
                Message::Binary(b) => peer.current(number) && peer.frame(&b),
                Message::Close(_) => false,
                _ => true,
            };
            if !fine {
                break;
            }
        }
    };
    tokio::select! {
        () = write => {}
        () = read => {}
    }
}
