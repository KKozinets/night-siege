//! Гнёзда UDP прямого пути и адреса, под которыми их видно: свои в сети и внешний, который назвал STUN.
use super::{Route, lock};
use crate::proto::MTU;
use crate::wire::only_here;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, UdpSocket};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

/// Метка всех пакетов STUN (RFC 8489).
const COOKIE: [u8; 4] = [0x21, 0x12, 0xA4, 0x42];
/// Адресов каждого вида: у компьютера с виртуальными картами их десяток, а нужен один.
const EACH: usize = 3;

pub struct Socks {
    v4: Option<UdpSocket>,
    v6: Option<UdpSocket>,
    mine: Mutex<Vec<SocketAddr>>,
    /// Растёт, когда список своих адресов меняется.
    turn: AtomicU32,
    /// Номер нашего вопроса к STUN.
    question: [u8; 12],
}

fn bind(ip: IpAddr) -> Option<UdpSocket> {
    let s = UdpSocket::bind((ip, 0)).ok()?;
    s.set_nonblocking(true).ok()?;
    Some(s)
}

impl Socks {
    pub fn new(route: &Route) -> Self {
        let (a, b): (IpAddr, IpAddr) = if only_here() { (Ipv4Addr::LOCALHOST.into(), Ipv6Addr::LOCALHOST.into()) } else { (Ipv4Addr::UNSPECIFIED.into(), Ipv6Addr::UNSPECIFIED.into()) };
        let mut question = [0; 12];
        super::fill(&mut question);
        // Без UDP игра идёт через туннель, поэтому неудача здесь не ошибка.
        let (v4, v6) = if route.direct { (bind(a), bind(b)) } else { (None, None) };
        let s = Socks { v4, v6, mine: Mutex::default(), turn: AtomicU32::new(0), question };
        s.look();
        s
    }

    /// Свои адреса в сетях, к которым подключены. Сеть могла смениться, поэтому зовут и позже.
    pub fn look(&self) {
        let port = |s: &Option<UdpSocket>| s.as_ref().and_then(|s| s.local_addr().ok()).map(|a| a.port());
        let (v4, v6) = (port(&self.v4), port(&self.v6));
        if only_here() {
            return v4.into_iter().for_each(|p| self.learn((Ipv4Addr::LOCALHOST, p).into()));
        }
        let all = if_addrs::get_if_addrs().unwrap_or_default();
        let ips = |six: bool| all.iter().map(|i| i.ip()).filter(move |ip| ip.is_ipv6() == six && useful(*ip)).take(EACH);
        for (six, port) in [(false, v4), (true, v6)] {
            if let Some(p) = port {
                ips(six).for_each(|ip| self.learn((ip, p).into()));
            }
        }
    }
    fn learn(&self, a: SocketAddr) {
        let mut l = lock(&self.mine);
        if !l.contains(&a) {
            l.push(a);
            // Старые сети забываются: собеседник больше дюжины адресов не возьмёт.
            if l.len() > 12 {
                l.remove(0);
            }
            self.turn.fetch_add(1, Ordering::Relaxed);
        }
    }
    pub fn turn(&self) -> u32 {
        self.turn.load(Ordering::Relaxed)
    }
    pub fn mine(&self) -> Vec<SocketAddr> {
        lock(&self.mine).clone()
    }

    /// Не ушло — то же, что потерялось. Ложь — в эту сторону пути нет вовсе.
    pub fn send(&self, to: SocketAddr, b: &[u8]) -> bool {
        let s = if to.is_ipv4() { &self.v4 } else { &self.v6 };
        s.as_ref().is_some_and(|s| s.send_to(b, to).is_ok_and(|n| n == b.len()))
    }

    /// Спросить STUN, под каким адресом нас видно. Ответ придёт в `listen`.
    pub async fn ask(&self, stun: &str) {
        self.look();
        if self.v4.is_none() {
            return;
        }
        let Ok(list) = tokio::net::lookup_host(stun).await else { return };
        let Some(to) = list.into_iter().find(SocketAddr::is_ipv4) else { return };
        let ask = [&[0, 1, 0, 0][..], &COOKIE, &self.question].concat();
        for wait in [0, 200, 500, 1000] {
            tokio::time::sleep(Duration::from_millis(wait)).await;
            self.send(to, &ask);
        }
    }

    /// Слушать оба гнезда, пока живёт задача. Всё, кроме ответов STUN, уходит в `take`.
    pub async fn listen(&self, take: impl Fn(SocketAddr, &[u8])) {
        let ear = |s: &Option<UdpSocket>| s.as_ref().and_then(|s| tokio::net::UdpSocket::from_std(s.try_clone().ok()?).ok());
        let (v4, v6) = (ear(&self.v4), ear(&self.v6));
        let hear = async |s: Option<tokio::net::UdpSocket>| {
            let Some(s) = s else { return std::future::pending().await };
            let mut b = [0; MTU + 128];
            loop {
                match s.recv_from(&mut b).await {
                    Ok((n, from)) => match self.answer(&b[..n]) {
                        Some(a) => self.learn(a),
                        None => take(from, &b[..n]),
                    },
                    // Windows так сообщает о закрытом порте на той стороне: это не конец.
                    Err(_) => tokio::time::sleep(Duration::from_millis(1)).await,
                }
            }
        };
        tokio::join!(hear(v4), hear(v6));
    }

    /// Внешний адрес из ответа STUN.
    fn answer(&self, b: &[u8]) -> Option<SocketAddr> {
        if b.get(..2)? != [1, 1] || b.get(4..8)? != COOKIE || b.get(8..20)? != self.question {
            return None;
        }
        let mut at = 20;
        loop {
            let head = b.get(at..at + 4)?;
            let (kind, len) = (u16::from_be_bytes([head[0], head[1]]), u16::from_be_bytes([head[2], head[3]]) as usize);
            let v = b.get(at + 4..at + 4 + len)?;
            // XOR-MAPPED-ADDRESS, IPv4: порт и адрес сложены с меткой, чтобы роутер их не подменил.
            if kind == 0x20 && len == 8 && v[1] == 1 {
                let port = u16::from_be_bytes([v[2] ^ COOKIE[0], v[3] ^ COOKIE[1]]);
                let ip = Ipv4Addr::from([0, 1, 2, 3].map(|i| v[4 + i] ^ COOKIE[i]));
                return Some((ip, port).into());
            }
            at += 4 + len.next_multiple_of(4);
        }
    }
}

/// По этому адресу к нам могут постучаться.
pub fn useful(ip: IpAddr) -> bool {
    if ip.is_unspecified() || ip.is_multicast() || (ip.is_loopback() && !only_here()) {
        return false;
    }
    match ip {
        IpAddr::V4(a) => !a.is_link_local() && !a.is_broadcast(),
        // fe80:: без номера карты бесполезен, а номер у каждого свой.
        IpAddr::V6(a) => a.segments()[0] & 0xffc0 != 0xfe80,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stun_answer_is_read() {
        let s = Socks::new(&Route { direct: false, ..Route::default() });
        // 203.0.113.9:40000 после незнакомого поля длиной 5.
        let (port, ip) = (40000u16.to_be_bytes(), [203, 0, 113, 9]);
        let mut b = [&[1, 1, 0, 24][..], &COOKIE, &s.question, &[0x80, 0x22, 0, 5, 1, 2, 3, 4, 5, 0, 0, 0], &[0, 0x20, 0, 8, 0, 1]].concat();
        b.extend([port[0] ^ COOKIE[0], port[1] ^ COOKIE[1]]);
        b.extend((0..4).map(|i| ip[i] ^ COOKIE[i]));
        assert_eq!(s.answer(&b), Some("203.0.113.9:40000".parse().unwrap()));
        for n in 0..b.len() {
            assert_eq!(s.answer(&b[..n]), None);
        }
        b[9] ^= 1;
        assert_eq!(s.answer(&b), None, "ответ на чужой вопрос");
    }
}
