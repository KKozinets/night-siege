//! Собеседник через интернет и два пути к нему: прямой UDP и поток через туннель.
//!
//! Каждая сторона сама решает, каким путём слать, и принимает с обоих. Прямой путь считается рабочим, пока на пробные
//! пакеты приходит ответ; две секунды тишины — и пакеты снова идут через туннель. Пакеты прямого пути зашифрованы
//! ключом, который создатель прислал через туннель: чужой в них ничего не прочтёт и своего не подсунет.
use super::lock;
use super::socks::{Socks, useful};
use aws_lc_rs::aead::{Aad, CHACHA20_POLY1305, LessSafeKey, Nonce, UnboundKey};
use std::collections::VecDeque;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::mpsc::UnboundedSender;

/// Пакетов в очереди к игре: если их не читают, новые пропадают, как в UDP.
const BOX: usize = 1024;
/// Прямой путь молчит столько — идём через туннель.
const QUIET: Duration = Duration::from_secs(2);
/// Сколько подряд стучаться навстречу, когда узнали новые адреса, и как часто пробовать снова.
const KNOCKS: Duration = Duration::from_secs(10);
const AGAIN: Duration = Duration::from_secs(20);
/// Адресов собеседника, по которым стучимся.
const SPOTS: usize = 12;

/// Первый байт сообщения туннеля.
const PACKET: u8 = 0;
const ACK: u8 = 1;
const SPOT: u8 = 2;
const HELLO: u8 = 3;
const MOVED: u8 = 4;
/// Первый байт под шифром на прямом пути, кроме PACKET и MOVED.
const PING: u8 = 5;
const PONG: u8 = 6;

/// Номер гостя и ключ прямого пути. Создатель придумывает, гость получает через туннель.
#[derive(Clone, Copy)]
pub struct Pact {
    pub id: u32,
    pub key: [u8; 32],
}
impl Pact {
    pub fn new() -> Self {
        let (mut id, mut key) = ([0; 4], [0; 32]);
        super::fill(&mut id);
        super::fill(&mut key);
        Pact { id: u32::from_le_bytes(id), key }
    }
}

/// Шифр одной связи. Номер пакета не повторяется, поэтому не повторяется и шифр.
struct Seal {
    pact: Pact,
    key: LessSafeKey,
    host: bool,
    sent: u64,
    /// Самый большой принятый номер и какие из 64 перед ним уже были.
    top: u64,
    seen: u64,
}
impl Seal {
    fn new(pact: Pact, host: bool) -> Self {
        let key = UnboundKey::new(&CHACHA20_POLY1305, &pact.key).expect("длина ключа верна");
        Seal { pact, key: LessSafeKey::new(key), host, sent: 0, top: 0, seen: 0 }
    }
    fn nonce(host: bool, n: u64) -> Nonce {
        let mut b = [0; 12];
        b[0] = host as u8;
        b[4..].copy_from_slice(&n.to_le_bytes());
        Nonce::assume_unique_for_key(b)
    }
    /// Номер гостя, номер пакета, дальше под шифром вид и содержимое.
    fn wrap(&mut self, kind: u8, data: &[u8]) -> Vec<u8> {
        self.sent += 1;
        let head = [&self.pact.id.to_le_bytes()[..], &self.sent.to_le_bytes()].concat();
        let mut body = Vec::with_capacity(data.len() + 17);
        body.push(kind);
        body.extend(data);
        self.key.seal_in_place_append_tag(Self::nonce(self.host, self.sent), Aad::from(self.pact.id.to_le_bytes()), &mut body).expect("пакет короткий");
        [head, body].concat()
    }
    /// None — чужой, испорченный или повторённый пакет.
    fn open(&mut self, b: &[u8]) -> Option<(u8, Vec<u8>)> {
        let n = u64::from_le_bytes(*b.get(4..)?.first_chunk()?);
        let old = self.top.saturating_sub(n);
        if n == 0 || (n <= self.top && (old >= 64 || self.seen >> old & 1 == 1)) {
            return None;
        }
        let mut body = b[12..].to_vec();
        let len = self.key.open_in_place(Self::nonce(!self.host, n), Aad::from(self.pact.id.to_le_bytes()), &mut body).ok()?.len();
        body.truncate(len);
        if n > self.top {
            self.seen = self.seen.checked_shl((n - self.top).min(64) as u32).unwrap_or(0) | 1;
            self.top = n;
        } else {
            self.seen |= 1 << old;
        }
        let kind = (!body.is_empty()).then(|| body.remove(0))?;
        Some((kind, body))
    }
}
/// Чей это пакет.
pub fn whose(b: &[u8]) -> Option<u32> {
    b.first_chunk().map(|c| u32::from_le_bytes(*c))
}

/// Поток через туннель. Он надёжный, поэтому в плохой сети не теряет, а копит. Старые снимки игре не нужны: когда
/// собеседник давно не подтверждал полученное, новые пакеты пропускаются, пока поток не рассосётся.
struct Pipe {
    next: u16,
    /// Отправленное без подтверждения: номер и когда.
    out: VecDeque<(u16, Instant)>,
    /// Обычная задержка туда и обратно. None — ещё не измеряли.
    trip: Option<f32>,
    got: u16,
    /// С какого времени собеседник ждёт подтверждения.
    owe: Option<Instant>,
}
impl Pipe {
    fn new() -> Self {
        Pipe { next: 0, out: VecDeque::new(), trip: None, got: 0, owe: None }
    }
    fn stuck(&self, now: Instant) -> bool {
        let limit = self.trip.map_or(1.0, |t| (t * 2.0 + 0.15).clamp(0.25, 1.5));
        self.out.front().is_some_and(|o| (now - o.1).as_secs_f32() > limit)
    }
    fn pack(&mut self, now: Instant, data: &[u8]) -> Vec<u8> {
        self.next = self.next.wrapping_add(1);
        self.out.push_back((self.next, now));
        self.owe = None;
        [&[PACKET][..], &self.next.to_le_bytes(), &self.got.to_le_bytes(), data].concat()
    }
    fn ack(&mut self) -> Vec<u8> {
        self.owe = None;
        [&[ACK][..], &self.got.to_le_bytes()].concat()
    }
    fn acked(&mut self, now: Instant, n: u16) {
        // Подтверждение того, чего не слали, ничего не меняет.
        let Some(k) = self.out.iter().rposition(|o| o.0 == n) else { return };
        if let Some((_, at)) = self.out.drain(..=k).next_back() {
            let t = (now - at).as_secs_f32();
            // Быстрые ответы запоминаются сразу, медленные понемногу: так видна дорога без затора.
            self.trip = Some(self.trip.map_or(t, |o| if t < o { t } else { o + (t - o) * 0.02 }));
        }
    }
}

struct Direct {
    to: SocketAddr,
    trip: f32,
    heard: Instant,
}

struct Inner {
    seal: Option<Seal>,
    inbox: VecDeque<(Instant, Vec<u8>)>,
    /// Соединение через туннель: какое по счёту и куда ему писать.
    tube: Option<(u32, UnboundedSender<Vec<u8>>)>,
    count: u32,
    pipe: Pipe,
    told: u32,
    spots: Vec<SocketAddr>,
    direct: Option<Direct>,
    /// До какого времени стучимся часто, когда стучались последний раз.
    until: Instant,
    knocked: Option<Instant>,
    /// Когда последний раз слышали собеседника любым путём.
    heard: Instant,
    /// Создатель сменил код.
    moved: Option<String>,
    born: Instant,
}

pub struct Peer {
    host: bool,
    socks: Arc<Socks>,
    inner: Mutex<Inner>,
    /// Пакетов ушло прямо и через туннель, пропущено из-за затора.
    pub ways: [AtomicU32; 3],
}

impl Peer {
    pub fn new(host: bool, pact: Option<Pact>, socks: Arc<Socks>) -> Self {
        let now = Instant::now();
        let inner = Inner {
            seal: pact.map(|p| Seal::new(p, host)),
            inbox: VecDeque::new(),
            tube: None,
            count: 0,
            pipe: Pipe::new(),
            told: 0,
            spots: vec![],
            direct: None,
            until: now,
            knocked: None,
            heard: now,
            moved: None,
            born: now,
        };
        Peer { host, socks, inner: Mutex::new(inner), ways: Default::default() }
    }

    /// Новое соединение через туннель вместо прежнего. Возвращает его номер.
    pub fn attach(&self, out: UnboundedSender<Vec<u8>>) -> u32 {
        let mut i = lock(&self.inner);
        if let Some(p) = i.seal.as_ref().filter(|_| self.host).map(|s| s.pact) {
            _ = out.send([&[HELLO][..], &p.id.to_le_bytes(), &p.key].concat());
        }
        i.count += 1;
        i.pipe = Pipe::new();
        i.told = 0;
        i.heard = Instant::now();
        i.tube = Some((i.count, out));
        i.count
    }
    /// Соединение кончилось. Если его уже сменило новое, ничего не меняется.
    pub fn detach(&self, n: u32) {
        let mut i = lock(&self.inner);
        i.tube.take_if(|t| t.0 == n);
    }
    pub fn current(&self, n: u32) -> bool {
        lock(&self.inner).tube.as_ref().is_some_and(|t| t.0 == n)
    }

    pub fn send(&self, data: &[u8]) {
        let (now, mut i) = (Instant::now(), lock(&self.inner));
        let i = &mut *i;
        let count = |k: usize| self.ways[k].fetch_add(1, Ordering::Relaxed);
        if let (Some(d), Some(s)) = (&i.direct, &mut i.seal) {
            if self.socks.send(d.to, &s.wrap(PACKET, data)) {
                count(0);
                return;
            }
            // Карта отключилась: ждать двух секунд тишины незачем.
            i.direct = None;
        }
        if let Some((_, out)) = &i.tube {
            if i.pipe.stuck(now) {
                count(2);
                return;
            }
            count(1);
            _ = out.send(i.pipe.pack(now, data));
        }
    }
    /// Пакет и когда он пришёл.
    pub fn recv(&self) -> Option<(Instant, Vec<u8>)> {
        lock(&self.inner).inbox.pop_front()
    }

    pub fn waiting(&self) -> bool {
        !lock(&self.inner).inbox.is_empty()
    }

    /// Сообщение из туннеля. Ложь — такого в протоколе нет, соединение пора закрыть.
    pub fn frame(&self, b: &[u8]) -> bool {
        let now = Instant::now();
        let mut i = lock(&self.inner);
        i.heard = now;
        let num = |at: usize| b.get(at..at + 2).map(|n| u16::from_le_bytes([n[0], n[1]]));
        match b.first() {
            Some(&PACKET) => {
                let (Some(n), Some(ack)) = (num(1), num(3)) else { return false };
                i.pipe.got = n;
                i.pipe.owe.get_or_insert(now);
                i.pipe.acked(now, ack);
                put(&mut i.inbox, b[5..].to_vec());
            }
            Some(&ACK) => {
                let Some(ack) = num(1) else { return false };
                i.pipe.acked(now, ack);
            }
            Some(&SPOT) => {
                let Ok(list) = postcard::from_bytes::<Vec<SocketAddr>>(&b[1..]) else { return false };
                // Прежние адреса собеседника остаются: свежие встают вперёд.
                let fresh: Vec<SocketAddr> = list.into_iter().take(SPOTS).filter(|a| useful(a.ip()) && a.port() > 0 && !i.spots.contains(a)).collect();
                if !fresh.is_empty() {
                    i.spots.splice(0..0, fresh);
                    i.spots.truncate(SPOTS);
                    i.until = now + KNOCKS;
                }
            }
            Some(&HELLO) if !self.host => {
                let (Some(id), Some(key)) = (whose(&b[1..]), b.get(5..).and_then(|k| k.first_chunk::<32>())) else { return false };
                // Тот же договор после обрыва: счёт пакетов продолжается, иначе шифр повторился бы.
                if i.seal.as_ref().is_none_or(|s| s.pact.id != id || s.pact.key != *key) {
                    i.seal = Some(Seal::new(Pact { id, key: *key }, false));
                    i.direct = None;
                }
                i.until = now + KNOCKS;
            }
            Some(&MOVED) if !self.host => i.moved = std::str::from_utf8(&b[1..]).ok().map(String::from),
            // Незнакомый вид — от более новой игры: версии сверит сама игра.
            Some(_) => {}
            None => return false,
        }
        true
    }

    /// Пакет с прямого пути.
    pub fn datagram(&self, from: SocketAddr, b: &[u8]) {
        let now = Instant::now();
        let mut i = lock(&self.inner);
        let i = &mut *i;
        let Some(s) = &mut i.seal else { return };
        let Some((kind, data)) = s.open(b) else { return };
        i.heard = now;
        if let Some(d) = i.direct.as_mut().filter(|d| d.to == from) {
            d.heard = now;
        }
        match kind {
            PACKET => put(&mut i.inbox, data),
            PING => {
                self.socks.send(from, &s.wrap(PONG, &data));
                // Роутер собеседника мог дать ему другой порт, чем видел STUN.
                if !i.spots.contains(&from) {
                    i.spots.insert(0, from);
                    i.spots.truncate(SPOTS);
                    i.until = i.until.max(now + Duration::from_secs(2));
                }
            }
            PONG => {
                let Some(t) = data.first_chunk().map(|c| u32::from_le_bytes(*c)) else { return };
                let trip = ((now - i.born).as_millis() as u32).saturating_sub(t) as f32 / 1000.0;
                match &mut i.direct {
                    Some(d) if d.to == from => d.trip += (trip - d.trip) * 0.2,
                    // Дорога меняется, только если новая заметно короче.
                    Some(d) if trip + 0.015 > d.trip => {}
                    d => *d = Some(Direct { to: from, trip, heard: now }),
                }
            }
            MOVED if !self.host => i.moved = String::from_utf8(data).ok(),
            _ => {}
        }
    }

    /// Раз в 50 мс: проверить прямой путь, постучаться, подтвердить полученное, назвать свои адреса.
    pub fn tick(&self) {
        let now = Instant::now();
        let mut i = lock(&self.inner);
        let i = &mut *i;
        if i.direct.take_if(|d| now - d.heard > QUIET).is_some() {
            i.until = now + KNOCKS;
        }
        let since = i.knocked.map_or(Duration::MAX, |t| now - t);
        // Пока друг друга не нашли, время от времени пробуем снова: сеть у кого-то могла смениться.
        if i.direct.is_none() && i.tube.is_some() && now > i.until && since > AGAIN {
            i.until = now + Duration::from_secs(3);
        }
        let (often, pace) = if now < i.until { (true, 200) } else { (false, 1000) };
        if since >= Duration::from_millis(pace)
            && let Some(s) = &mut i.seal
        {
            let t = ((now - i.born).as_millis() as u32).to_le_bytes();
            let one = i.direct.as_ref().map(|d| d.to);
            let all: Vec<SocketAddr> = if often { i.spots.iter().copied().chain(one.filter(|o| !i.spots.contains(o))).collect() } else { one.into_iter().collect() };
            if !all.is_empty() {
                i.knocked = Some(now);
            }
            for to in all {
                self.socks.send(to, &s.wrap(PING, &t));
            }
        }
        if let Some((_, out)) = &i.tube {
            if i.pipe.owe.is_some_and(|t| now - t > Duration::from_millis(40)) {
                _ = out.send(i.pipe.ack());
            }
            let turn = self.socks.turn();
            if turn != i.told {
                i.told = turn;
                let b = postcard::to_stdvec(&self.socks.mine()).expect("запись в память");
                _ = out.send([&[SPOT][..], &b].concat());
            }
        }
    }

    /// Создатель получил новый код: старый туннель умер. Гости с прямым путём узнают новый от него самого.
    pub fn tell(&self, code: &str) {
        let mut i = lock(&self.inner);
        let i = &mut *i;
        if let Some((_, out)) = &i.tube {
            _ = out.send([&[MOVED][..], code.as_bytes()].concat());
        }
        if let (Some(d), Some(s)) = (&i.direct, &mut i.seal) {
            // Повторов нет, поэтому несколько раз.
            for _ in 0..3 {
                self.socks.send(d.to, &s.wrap(MOVED, code.as_bytes()));
            }
        }
    }
    pub fn moved(&self) -> Option<String> {
        lock(&self.inner).moved.take()
    }

    pub fn id(&self) -> Option<u32> {
        lock(&self.inner).seal.as_ref().map(|s| s.pact.id)
    }
    /// Сколько собеседника не слышно ни одним путём.
    pub fn silence(&self) -> Duration {
        lock(&self.inner).heard.elapsed()
    }
    /// Пакеты идут прямо, мимо Cloudflare.
    pub fn straight(&self) -> bool {
        lock(&self.inner).direct.is_some()
    }
}
fn put(q: &mut VecDeque<(Instant, Vec<u8>)>, b: Vec<u8>) {
    if q.len() < BOX {
        q.push_back((Instant::now(), b));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seal_keeps_strangers_out() {
        let p = Pact::new();
        let (mut a, mut b) = (Seal::new(p, true), Seal::new(p, false));
        let first = a.wrap(PACKET, b"one");
        assert_eq!(b.open(&first), Some((PACKET, b"one".to_vec())));
        assert_eq!(b.open(&first), None, "повтор");
        assert_eq!(a.open(&first), None, "свой же пакет, отправленный обратно");
        let mut bad = a.wrap(PACKET, b"two");
        bad[14] ^= 1;
        assert_eq!(b.open(&bad), None);
        assert_eq!(Seal::new(Pact::new(), false).open(&a.wrap(PACKET, b"x")), None, "чужой ключ");
        for n in 0..14 {
            assert_eq!(b.open(&bad[..n]), None);
        }
        // Пакеты меняются местами: каждый принимается один раз.
        let all: Vec<_> = (0..200u8).map(|k| a.wrap(PACKET, &[k])).collect();
        let mut got = 0;
        for k in (0..200).map(|k| k ^ 3) {
            got += b.open(&all[k]).is_some() as u32;
        }
        assert_eq!(got, 200);
        assert!(all.iter().all(|p| b.open(p).is_none()));
    }

    /// Поток не рассасывается — новые пакеты пропускаются; пришло подтверждение — идут снова.
    #[test]
    fn clogged_tunnel_drops_instead_of_queueing() {
        let mut p = Pipe::new();
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        for k in 0..10 {
            p.pack(at(k * 33), b"");
            p.acked(at(k * 33 + 100), p.next);
        }
        assert!((p.trip.unwrap() - 0.1).abs() < 0.01);
        p.pack(at(1000), b"");
        assert!(!p.stuck(at(1300)));
        assert!(p.stuck(at(1400)));
        p.acked(at(1500), 777);
        assert!(p.stuck(at(1500)), "подтверждение того, чего не слали");
        p.acked(at(1500), p.next);
        assert!(!p.stuck(at(1500)));
    }
}
