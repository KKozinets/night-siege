//! Соединение двух сторон: надёжный поток сообщений поверх пакетов, которые могут пропасть.
//!
//! Поток — это байты по порядку, как в TCP: в каждом пакете едет кусок с его местом и отметка,
//! сколько байтов собеседника уже получено. Пакеты идут 30 раз в секунду в обе стороны, поэтому
//! короткий хвост потока просто едет в каждом пакете, пока его не подтвердят: потеря стоит один тик.
//! Длинный хвост (вход в идущую партию) идёт окнами и повторяется с места, где застрял.
use crate::proto::*;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// Хвост такой длины целиком едет в каждом пакете.
const SHORT: usize = 400;
/// Собеседник молчит столько — связи нет.
pub const TIMEOUT: Duration = Duration::from_secs(8);
/// Столько неподтверждённых байтов значит, что собеседник сломан.
const LIMIT: usize = 4 << 20;
/// Место под всё, кроме куска потока и тела пакета.
pub const HEAD: usize = 48;

/// Собеседник прислал то, чего в протоколе не бывает.
#[derive(Debug, PartialEq, Eq)]
pub struct Broken;

pub struct Link {
    key: u64,
    /// Неподтверждённые байты; base — место первого, next — докуда уже отправлено.
    out: VecDeque<u8>,
    base: u32,
    next: u32,
    /// Когда подтверждение последний раз сдвинулось.
    moved: Instant,
    /// Полученные, но не разобранные байты; got — место после последнего.
    inb: Vec<u8>,
    got: u32,
    /// Собеседник ждёт подтверждения.
    pub owes: bool,
    born: Instant,
    echo: (u16, Instant),
    /// Задержка туда и обратно, секунды.
    pub rtt: f32,
    pub seen: Instant,
}

impl Link {
    pub fn new(key: u64, now: Instant) -> Self {
        Link { key, out: VecDeque::new(), base: 0, next: 0, moved: now, inb: vec![], got: 0, owes: true, born: now, echo: (0, now), rtt: 0.05, seen: now }
    }

    /// Поставить сообщение в поток.
    pub fn push(&mut self, m: &impl Serialize) {
        let b = postcard::to_stdvec(m).expect("запись в память");
        debug_assert!(b.len() <= MAX_MSG, "сообщение длиннее предела");
        self.out.extend((b.len() as u16).to_le_bytes());
        self.out.extend(b);
    }

    /// Сколько байт потока ещё не подтверждено.
    pub fn waiting(&self) -> usize {
        self.out.len()
    }

    /// Есть зачем отправить пакет, не дожидаясь срока.
    pub fn wants(&self, now: Instant) -> bool {
        self.owes || (self.out.len() <= SHORT && !self.out.is_empty()) || self.more(now)
    }
    /// Длинный поток: кроме обычного пакета этого тика нужны ещё.
    pub fn more(&self, now: Instant) -> bool {
        self.out.len() > SHORT && (((self.next - self.base) as usize) < self.out.len() || self.stuck(now))
    }
    fn stuck(&self, now: Instant) -> bool {
        self.next > self.base && now - self.moved > Duration::from_secs_f32((self.rtt * 1.5).clamp(0.1, 1.0))
    }

    /// Пакет: кусок потока не длиннее room байт и то, что поедет вместе с ним.
    pub fn wrap(&mut self, now: Instant, room: usize, body: impl FnOnce(usize) -> Body) -> Vec<u8> {
        if self.out.len() <= SHORT || self.stuck(now) {
            self.next = self.base;
        }
        if self.next == self.base {
            self.moved = now;
        }
        let skip = (self.next - self.base) as usize;
        let chunk: Vec<u8> = self.out.iter().skip(skip).take(room.min(MTU - HEAD)).copied().collect();
        let at = self.next;
        self.next += chunk.len() as u32;
        self.owes = false;
        let left = MTU - HEAD - chunk.len();
        let ms = |t: Instant| (t - self.born).as_millis() as u16;
        pack(&Packet::Data(Data {
            key: self.key,
            stamp: ms(now),
            echo: self.echo.0,
            held: (now - self.echo.1).as_millis().min(255) as u8,
            at,
            ack: self.got,
            chunk,
            body: body(left),
        }))
    }

    /// Служебная часть пришедшего пакета.
    pub fn take(&mut self, now: Instant, d: &Data) -> Result<(), Broken> {
        self.seen = now;
        self.echo = (d.stamp, now);
        let trip = ((now - self.born).as_millis() as u16).wrapping_sub(d.echo).wrapping_sub(d.held as u16);
        // Больше двух секунд — это ответ на давний пакет или начало связи.
        if d.held < 255 && trip < 2000 {
            self.rtt += (trip as f32 / 1000.0 - self.rtt) * 0.1;
        }
        if d.ack > self.base {
            let n = (d.ack - self.base) as usize;
            if n > self.out.len() {
                return Err(Broken);
            }
            self.out.drain(..n);
            self.base = d.ack;
            self.next = self.next.max(self.base);
            self.moved = now;
        }
        if !d.chunk.is_empty() {
            self.owes = true;
            // Кусок впереди дыры не нужен: его повторят.
            if let Some(skip) = self.got.checked_sub(d.at)
                && let Some(new) = d.chunk.get(skip as usize..) {
                    self.inb.extend(new);
                    self.got = self.got.checked_add(new.len() as u32).ok_or(Broken)?;
                }
        }
        if self.out.len() > LIMIT { Err(Broken) } else { Ok(()) }
    }

    /// Следующее целое сообщение не длиннее max байт.
    pub fn read<M: for<'a> Deserialize<'a>>(&mut self, max: usize) -> Result<Option<M>, Broken> {
        let Some(n) = self.inb.first_chunk::<2>() else { return Ok(None) };
        let n = u16::from_le_bytes(*n) as usize;
        if n > max {
            return Err(Broken);
        }
        let Some(b) = self.inb.get(2..2 + n) else { return Ok(None) };
        let m = exact(b).ok_or(Broken)?;
        self.inb.drain(..2 + n);
        Ok(Some(m))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use world::Rng;

    fn data(b: &[u8]) -> Data {
        match unpack(b) {
            Got::Ours(Packet::Data(d)) => d,
            _ => panic!("пакет не разобрался"),
        }
    }

    /// Половина пакетов теряется, треть приходит дважды и не по порядку: сообщения целы и по порядку.
    #[test]
    fn stream_survives_bad_network() {
        let mut r = Rng::new(3);
        let mut now = Instant::now();
        let (mut a, mut b) = (Link::new(1, now), Link::new(1, now));
        let (mut sent, mut read) = (0u32, 0u32);
        let mut air: Vec<(bool, Vec<u8>)> = vec![];
        for tick in 0..6000 {
            now += Duration::from_millis(33);
            // Сначала длинный поток, потом редкие короткие сообщения.
            while sent < 3000 && tick == 0 || (tick % 50 == 7 && sent < 3040) {
                a.push(&(sent, "сообщение".to_string()));
                sent += 1;
                if tick > 0 {
                    break;
                }
            }
            for _ in 0..4 {
                air.push((true, a.wrap(now, MTU, |_| Body::None)));
            }
            air.push((false, b.wrap(now, MTU, |_| Body::None)));
            for _ in 0..air.len() {
                let k = r.range(0, air.len() as i32) as usize;
                let (to_b, p) = air[k].clone();
                if !r.chance(0.3) {
                    air.swap_remove(k);
                }
                if r.chance(0.5) {
                    continue;
                }
                let d = data(&p);
                if to_b { b.take(now, &d) } else { a.take(now, &d) }.unwrap();
                while let Some((n, s)) = b.read::<(u32, String)>(MAX_MSG).unwrap() {
                    assert_eq!((n, s.as_str()), (read, "сообщение"));
                    read += 1;
                }
            }
        }
        assert_eq!(read, 3040);
        assert!(!b.wants(now) || b.owes);
    }

    #[test]
    fn bad_stream_is_an_error() {
        let now = Instant::now();
        let mut l = Link::new(1, now);
        let d = |at, ack, chunk| Data { key: 1, stamp: 0, echo: 0, held: 0, at, ack, chunk, body: Body::None };
        // Подтверждает то, чего не посылали.
        assert_eq!(l.take(now, &d(0, 5, vec![])), Err(Broken));
        // Объявляет сообщение длиннее предела.
        l.take(now, &d(0, 0, vec![255, 255, 1])).unwrap();
        assert!(l.read::<Ask>(MAX_ASK).is_err());
    }
}
