//! Ровно столько Cap'n Proto, сколько нужно, чтобы назваться Cloudflare: одно сообщение туда, ответ обратно.
//!
//! Край Cloudflare ждёт вызов `RegistrationServer.registerConnection` из `tunnelrpc.capnp` открытого кода cloudflared.
//! Готовые библиотеки тянут генератор кода и свой способ ждать, а раскладка двух сообщений известна заранее.
//! Ответ пришёл из сети, поэтому каждый указатель проверяется.

/// Чем назваться туннелю. Выдаёт `api.trycloudflare.com`.
#[derive(Clone, Debug)]
pub struct Pass {
    pub account: String,
    pub secret: Vec<u8>,
    pub tunnel: [u8; 16],
}

/// Сообщение в одном куске памяти. Слово — 8 байт.
struct Build {
    b: Vec<u8>,
}
impl Build {
    /// Корень: сразу после его указателя — структура.
    fn new(data: usize, ptrs: usize) -> (Self, usize) {
        let mut m = Build { b: vec![0; 8] };
        let at = m.object(0, data, ptrs);
        (m, at)
    }
    fn words(&mut self, n: usize) -> usize {
        let at = self.b.len() / 8;
        self.b.resize(self.b.len() + n * 8, 0);
        at
    }
    fn put(&mut self, at: usize, b: &[u8]) {
        self.b[at..at + b.len()].copy_from_slice(b);
    }
    /// Новая структура, на которую смотрит указатель в слове `from`.
    fn object(&mut self, from: usize, data: usize, ptrs: usize) -> usize {
        let at = self.words(data + ptrs);
        let far = (at - from - 1) as u32;
        self.put(from * 8, &(far << 2).to_le_bytes());
        self.put(from * 8 + 4, &(data as u16).to_le_bytes());
        self.put(from * 8 + 6, &(ptrs as u16).to_le_bytes());
        at
    }
    fn bytes(&mut self, from: usize, b: &[u8]) {
        let at = self.words(b.len().div_ceil(8));
        let far = (at - from - 1) as u32;
        self.put(from * 8, &(far << 2 | 1).to_le_bytes());
        self.put(from * 8 + 4, &((b.len() as u32) << 3 | 2).to_le_bytes());
        self.put(at * 8, b);
    }
    /// Строка отличается от байтов нулём на конце.
    fn text(&mut self, from: usize, s: &str) {
        self.bytes(from, &[s.as_bytes(), &[0]].concat());
    }
    /// Перед сообщением — сколько в нём кусков и какой длины.
    fn done(self) -> Vec<u8> {
        [&0u32.to_le_bytes()[..], &((self.b.len() / 8) as u32).to_le_bytes(), &self.b].concat()
    }
}

/// `RegistrationServer` в `tunnelrpc.capnp`.
const SERVER: u64 = 0xf716_95ec_7fe8_5497;
/// Виды сообщений `rpc.capnp`.
const CALL: u16 = 2;
const RETURN: u16 = 3;
const FINISH: u16 = 4;
const BOOTSTRAP: u16 = 8;

/// Знакомство и вызов `registerConnection` подряд: ответа на первое ждать не нужно.
/// client — случайный номер этой программы, tries — какая по счёту это попытка.
pub fn register(p: &Pass, client: [u8; 16], tries: u8) -> Vec<u8> {
    let (mut m, root) = Build::new(1, 1);
    m.put(root * 8, &BOOTSTRAP.to_le_bytes());
    m.object(root + 1, 1, 1);
    let mut all = m.done();

    let (mut m, root) = Build::new(1, 1);
    m.put(root * 8, &CALL.to_le_bytes());
    let call = m.object(root + 1, 3, 3);
    m.put(call * 8, &1u32.to_le_bytes());
    m.put(call * 8 + 8, &SERVER.to_le_bytes());
    // Кому: тому, кого вернёт вопрос 0.
    let target = m.object(call + 3, 1, 1);
    m.put(target * 8 + 4, &1u16.to_le_bytes());
    m.object(target + 1, 1, 1);
    let load = m.object(call + 4, 0, 2);
    let args = m.object(load, 1, 3);
    let auth = m.object(args + 1, 0, 2);
    m.text(auth, &p.account);
    m.bytes(auth + 1, &p.secret);
    m.bytes(args + 2, &p.tunnel);
    let options = m.object(args + 3, 1, 2);
    m.put(options * 8 + 2, &[tries]);
    let info = m.object(options + 1, 0, 4);
    m.bytes(info, &client);
    m.text(info + 2, concat!("night-siege ", env!("CARGO_PKG_VERSION")));
    m.text(info + 3, concat!("night-siege_", env!("CARGO_PKG_VERSION")));
    all.extend(m.done());
    all
}

/// Ответ получен, край может о нём забыть.
pub fn finish() -> Vec<u8> {
    let (mut m, root) = Build::new(1, 1);
    m.put(root * 8, &FINISH.to_le_bytes());
    let f = m.object(root + 1, 1, 0);
    m.put(f * 8, &1u32.to_le_bytes());
    m.done()
}

/// Чем кончился вызов.
#[derive(Debug, PartialEq, Eq)]
pub enum Answer {
    /// Туннель принят, вот узел Cloudflare, к которому он подключён.
    Open(String),
    /// Не принят. again — стоит попробовать ещё раз с тем же пропуском.
    Refused { cause: String, again: bool },
}

/// Сообщения длиннее этого край не шлёт.
const MOST: usize = 64 * 1024;

/// Разобрать пришедшее. Забирает из `b` целые сообщения, None — ответа среди них ещё нет.
pub fn answer(b: &mut Vec<u8>) -> Result<Option<Answer>, ()> {
    loop {
        let Some(n) = word(b, 0) else { return Ok(None) };
        let n = n as usize + 1;
        if n > 16 {
            return Err(());
        }
        let head = (4 + n * 4).next_multiple_of(8);
        let mut parts = Vec::with_capacity(n);
        let mut end = head;
        for k in 0..n {
            let Some(len) = word(b, 4 + k * 4) else { return Ok(None) };
            let len = len as usize * 8;
            if end + len > MOST {
                return Err(());
            }
            parts.push(end..end + len);
            end += len;
        }
        if b.len() < end {
            return Ok(None);
        }
        let m: Vec<u8> = b.drain(..end).collect();
        let m = Read { parts: parts.into_iter().map(|r| &m[r]).collect() };
        if let Some(a) = m.reply() {
            return Ok(Some(a));
        }
    }
}
fn word(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

struct Read<'a> {
    parts: Vec<&'a [u8]>,
}
/// Структура: кусок, место, длина данных и число указателей в словах.
#[derive(Clone, Copy)]
struct Obj {
    part: usize,
    at: usize,
    data: usize,
    ptrs: usize,
}
impl Read<'_> {
    fn raw(&self, part: usize, at: usize) -> Option<u64> {
        let b = self.parts.get(part)?.get(at.checked_mul(8)?..)?.first_chunk()?;
        Some(u64::from_le_bytes(*b))
    }
    /// Куда смотрит указатель: кусок, место и само слово. Дальние указатели ведут в другой кусок.
    fn follow(&self, part: usize, at: usize) -> Option<(usize, usize, u64)> {
        let near = |part: usize, at: usize, p: u64| Some((part, usize::try_from(at as i64 + 1 + ((p as u32 as i32) >> 2) as i64).ok()?, p));
        let p = self.raw(part, at)?;
        if p & 3 != 2 {
            return near(part, at, p);
        }
        let (pad, there) = ((p as u32 >> 3) as usize, (p >> 32) as usize);
        let q = self.raw(there, pad)?;
        if p & 4 == 0 {
            return if q & 3 == 2 { None } else { near(there, pad, q) };
        }
        // Двойной: место лежит в первом слове, вид — во втором.
        Some(((q >> 32) as usize, (q as u32 >> 3) as usize, self.raw(there, pad + 1)?))
    }
    fn object(&self, part: usize, at: usize) -> Option<Obj> {
        let (part, at, p) = self.follow(part, at)?;
        let o = Obj { part, at, data: (p >> 32) as u16 as usize, ptrs: (p >> 48) as usize };
        (p != 0 && p & 3 == 0 && (at + o.data + o.ptrs) * 8 <= self.parts.get(part)?.len()).then_some(o)
    }
    fn child(&self, o: Obj, k: usize) -> Option<Obj> {
        if k < o.ptrs { self.object(o.part, o.at + o.data + k) } else { None }
    }
    /// Число в данных структуры. Чего в ней нет, то ноль: так Cap'n Proto обозначает старые версии.
    fn half(&self, o: Obj, k: usize) -> u16 {
        if k / 4 >= o.data { 0 } else { self.raw(o.part, o.at + k / 4).map_or(0, |w| (w >> (k % 4 * 16)) as u16) }
    }
    fn text(&self, o: Obj, k: usize) -> String {
        let find = || {
            let (part, at, p) = (k < o.ptrs).then(|| self.follow(o.part, o.at + o.data + k))??;
            let n = (p >> 35) as usize;
            if p & 3 != 1 || p >> 32 & 7 != 2 {
                return None;
            }
            self.parts.get(part)?.get(at * 8..(at * 8).checked_add(n)?)
        };
        String::from_utf8_lossy(find().unwrap_or(&[])).trim_end_matches('\0').chars().take(300).collect()
    }
    /// Ответ на наш вызов. Прочие сообщения не нужны.
    fn reply(&self) -> Option<Answer> {
        let bad = |cause: &str| Some(Answer::Refused { cause: cause.into(), again: true });
        let root = self.object(0, 0)?;
        let what = self.half(root, 0);
        if what == 1 {
            return Some(Answer::Refused { cause: self.child(root, 0).map_or(String::new(), |e| self.text(e, 0)), again: true });
        }
        let r = self.child(root, 0).filter(|_| what == RETURN)?;
        let id = self.half(r, 0) as u32 | (self.half(r, 1) as u32) << 16;
        match (id, self.half(r, 3)) {
            (_, 1) => Some(Answer::Refused { cause: self.child(r, 0).map_or(String::new(), |e| self.text(e, 0)), again: true }),
            (1, 0) => {
                let Some(result) = self.child(r, 0).and_then(|load| self.child(load, 0)).and_then(|res| self.child(res, 0)) else { return bad("пустой ответ") };
                let Some(inner) = self.child(result, 0) else { return bad("пустой ответ") };
                Some(if self.half(result, 0) == 1 { Answer::Open(self.text(inner, 1)) } else { Answer::Refused { cause: self.text(inner, 0), again: self.half(inner, 4) & 1 == 1 } })
            }
            _ => None,
        }
    }
}

/// Ответ края для проверок: туннель принят или отказ.
#[cfg(test)]
pub fn reply(r: Result<&str, (&str, bool)>) -> Vec<u8> {
    let (mut m, root) = Build::new(1, 1);
    m.put(root * 8, &RETURN.to_le_bytes());
    let ret = m.object(root + 1, 2, 1);
    m.put(ret * 8, &1u32.to_le_bytes());
    let load = m.object(ret + 2, 0, 2);
    let res = m.object(load, 0, 1);
    let result = m.object(res, 1, 1);
    match r {
        Ok(place) => {
            m.put(result * 8, &1u16.to_le_bytes());
            let d = m.object(result + 1, 1, 2);
            m.bytes(d + 1, &[7; 16]);
            m.text(d + 2, place);
        }
        Err((cause, again)) => {
            let e = m.object(result + 1, 2, 1);
            m.put(e * 8 + 8, &[again as u8]);
            m.text(e + 2, cause);
        }
    }
    m.done()
}

#[cfg(test)]
mod tests {
    use super::*;
    use world::Rng;

    #[test]
    fn answers_are_read() {
        let mut b = [reply(Ok("sin11")), reply(Err(("Unauthorized: Tunnel not found", false))), reply(Err(("busy", true)))].concat();
        let last = b.pop().unwrap();
        assert_eq!(answer(&mut b), Ok(Some(Answer::Open("sin11".into()))));
        assert_eq!(answer(&mut b), Ok(Some(Answer::Refused { cause: "Unauthorized: Tunnel not found".into(), again: false })));
        assert_eq!(answer(&mut b), Ok(None), "последнее сообщение пришло не целиком");
        b.push(last);
        assert_eq!(answer(&mut b), Ok(Some(Answer::Refused { cause: "busy".into(), again: true })));
        assert!(b.is_empty());
    }

    /// Мусор не роняет разбор и не вешает его.
    #[test]
    fn garbage_is_survived() {
        let mut r = Rng::new(5);
        let good = reply(Ok("sin11"));
        for _ in 0..200_000 {
            let mut b = good.clone();
            for _ in 0..r.range(1, 12) {
                let k = r.range(8, b.len() as i32) as usize;
                b[k] = r.range(0, 256) as u8;
            }
            _ = answer(&mut b);
        }
        for _ in 0..20_000 {
            let mut b: Vec<u8> = (0..r.range(0, 80)).map(|_| r.range(0, 256) as u8 & r.range(0, 256) as u8).collect();
            _ = answer(&mut b);
        }
    }
}
