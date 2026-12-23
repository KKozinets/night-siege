//! Чем ходят пакеты: UDP, память (одиночная игра) и имитатор плохой сети поверх любого из них.
use crate::proto::MTU;
use std::collections::VecDeque;
use std::io::{self, ErrorKind};
use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use world::Rng;

/// Ненадёжная доставка пакетов. Оба вызова не ждут. Пакеты могут пропасть, повториться и поменяться местами.
pub trait Wire: Send + Sync {
    fn send(&mut self, to: SocketAddr, data: &[u8]);
    fn recv(&mut self) -> Option<(SocketAddr, Vec<u8>)>;
}

/// Проверки слушают только свой компьютер: иначе брандмауэр Windows показывает окно на каждый новый файл теста.
/// В тестах этого крейта всегда, у собранных программ — с переменной NIGHT_SIEGE_LOOPBACK.
pub fn only_here() -> bool {
    static ONLY: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ONLY.get_or_init(|| cfg!(test) || std::env::var_os("NIGHT_SIEGE_LOOPBACK").is_some())
}

pub struct Udp {
    sock: UdpSocket,
}
impl Udp {
    /// Первый свободный порт из списка, если все заняты — любой. Порт 0 — любой.
    pub fn bind(ports: impl IntoIterator<Item = u16>) -> io::Result<Self> {
        // Порт бывает занят другой программой или закрыт системой: пробуем следующий.
        let ip = if only_here() { Ipv4Addr::LOCALHOST } else { Ipv4Addr::UNSPECIFIED };
        let sock = ports.into_iter().find_map(|p| UdpSocket::bind((ip, p)).ok()).map_or_else(|| UdpSocket::bind((ip, 0)), Ok)?;
        sock.set_nonblocking(true)?;
        sock.set_broadcast(true)?;
        Ok(Udp { sock })
    }
    pub fn port(&self) -> io::Result<u16> {
        Ok(self.sock.local_addr()?.port())
    }
}
impl Wire for Udp {
    fn send(&mut self, to: SocketAddr, data: &[u8]) {
        // Не ушло (карта отключена, буфер полон) — то же, что потерялось в сети.
        let _ = self.sock.send_to(data, to);
    }
    fn recv(&mut self) -> Option<(SocketAddr, Vec<u8>)> {
        let mut buf = [0; MTU + 1];
        // Windows отвечает ошибкой ConnectionReset на приём, если прошлый пакет ушёл на закрытый порт,
        // и ошибкой на пакет длиннее буфера. Это не конец: дальше в очереди лежат обычные пакеты.
        for _ in 0..256 {
            match self.sock.recv_from(&mut buf) {
                Ok((n, from)) => return Some((from, buf[..n].to_vec())),
                Err(e) if e.kind() == ErrorKind::WouldBlock => return None,
                Err(_) => {}
            }
        }
        None
    }
}

type Queue = Arc<Mutex<VecDeque<Vec<u8>>>>;
/// Конец трубы в памяти.
pub struct Pipe {
    out: Queue,
    inb: Queue,
}
/// Адрес собеседника в памяти: настоящих адресов там нет.
pub const HERE: SocketAddr = SocketAddr::new(std::net::IpAddr::V4(Ipv4Addr::UNSPECIFIED), 0);
/// Пакетов в очереди: если собеседник не читает, новые пропадают, как в UDP.
const PIPE: usize = 1024;

/// Два соединённых конца: клиент и сервер в одной программе.
pub fn pipe() -> (Pipe, Pipe) {
    let (a, b) = (Queue::default(), Queue::default());
    (Pipe { out: a.clone(), inb: b.clone() }, Pipe { out: b, inb: a })
}
impl Wire for Pipe {
    fn send(&mut self, _: SocketAddr, data: &[u8]) {
        let mut q = self.out.lock().unwrap_or_else(|e| e.into_inner());
        if q.len() < PIPE {
            q.push_back(data.to_vec());
        }
    }
    fn recv(&mut self) -> Option<(SocketAddr, Vec<u8>)> {
        self.inb.lock().unwrap_or_else(|e| e.into_inner()).pop_front().map(|b| (HERE, b))
    }
}

/// Насколько плоха сеть. Действует на пакеты в обе стороны.
#[derive(Clone, Copy, Debug, Default)]
pub struct Faults {
    /// Доля потерянных и повторённых, 0..1.
    pub loss: f32,
    pub twice: f32,
    /// Задержка в одну сторону и её разброс; из-за разброса пакеты меняются местами.
    pub lag: Duration,
    pub jitter: Duration,
}

/// Имитатор плохой сети: теряет, повторяет, задерживает и переставляет пакеты.
pub struct Noisy {
    inner: Box<dyn Wire>,
    faults: Faults,
    rng: Rng,
    out: Vec<(Instant, SocketAddr, Vec<u8>)>,
    inb: Vec<(Instant, SocketAddr, Vec<u8>)>,
}
impl Noisy {
    pub fn new(inner: Box<dyn Wire>, faults: Faults, seed: u64) -> Self {
        Noisy { inner, faults, rng: Rng::new(seed), out: vec![], inb: vec![] }
    }
    /// Когда дойдут копии пакета.
    fn fate(&mut self) -> Vec<Instant> {
        let copies = if self.rng.chance(self.faults.loss) { 0 } else { 1 + self.rng.chance(self.faults.twice) as usize };
        (0..copies).map(|_| Instant::now() + self.faults.lag + self.faults.jitter.mul_f32(self.rng.f())).collect()
    }
    fn flush(&mut self) {
        let now = Instant::now();
        while let Some(k) = self.out.iter().position(|p| p.0 <= now) {
            let (_, to, b) = self.out.swap_remove(k);
            self.inner.send(to, &b);
        }
    }
}
impl Wire for Noisy {
    fn send(&mut self, to: SocketAddr, data: &[u8]) {
        for t in self.fate() {
            self.out.push((t, to, data.to_vec()));
        }
        self.flush();
    }
    fn recv(&mut self) -> Option<(SocketAddr, Vec<u8>)> {
        self.flush();
        while let Some((from, b)) = self.inner.recv() {
            for t in self.fate() {
                self.inb.push((t, from, b.clone()));
            }
        }
        let now = Instant::now();
        let k = self.inb.iter().position(|p| p.0 <= now)?;
        let (_, from, b) = self.inb.swap_remove(k);
        Some((from, b))
    }
}
