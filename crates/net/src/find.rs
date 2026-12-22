//! Поиск лобби в локальной сети без ввода адреса.
//!
//! Работает в обе стороны сразу. Создатель раз в секунду рассылает объявление, а ищущий раз в
//! секунду спрашивает «кто здесь?», и сервер отвечает ему лично. Второе нужно из-за брандмауэра
//! Windows: ответ на свой вопрос он пропускает, даже если игроку не разрешили входящие
//! соединения, а чужое объявление без разрешения — нет.
//!
//! Вопрос и объявление уходят на широковещательный адрес каждой сетевой карты: общий адрес
//! 255.255.255.255 Windows отправляет только через основную.
use crate::proto::*;
use crate::wire::{Udp, Wire};
use std::io;
use std::net::{Ipv4Addr, SocketAddr};
use std::ops::RangeInclusive;
use std::time::{Duration, Instant};

/// Порты серверов: на одном компьютере их может быть несколько.
pub const PORTS: RangeInclusive<u16> = 47800..=47807;
/// Порты, на которых ищущие слушают объявления.
pub const EARS: RangeInclusive<u16> = 47810..=47815;
/// Лобби молчит столько — его больше нет.
const GONE: Duration = Duration::from_millis(3500);

/// Адреса, по которым слышно всех соседей: широковещательный каждой карты с IPv4 и этот же компьютер.
pub fn networks() -> Vec<Ipv4Addr> {
    let mut all = vec![Ipv4Addr::LOCALHOST, Ipv4Addr::BROADCAST];
    // Список карт получить не удалось — остаётся общий адрес.
    for i in if_addrs::get_if_addrs().unwrap_or_default() {
        if let if_addrs::IfAddr::V4(a) = i.addr
            && !a.ip.is_loopback() {
                let net = Ipv4Addr::from_bits(a.ip.to_bits() | !a.netmask.to_bits());
                if net != a.ip && !all.contains(&net) {
                    all.push(net);
                }
            }
    }
    all
}

/// Лобби в списке.
#[derive(Clone, Debug)]
pub struct Found {
    pub id: u64,
    pub name: String,
    pub addr: SocketAddr,
    pub players: u8,
    pub max: u8,
    /// Партия ещё не началась.
    pub open: bool,
    /// Версия игры та же.
    pub same_version: bool,
    seen: Instant,
    /// Когда последний раз отвечал именно `addr`.
    heard: Instant,
}
impl Found {
    pub fn can_join(&self) -> bool {
        self.open && self.same_version && self.players < self.max
    }
}

/// Ищет лобби, пока существует. Вызывай `poll` в каждом кадре экрана поиска.
pub struct Finder {
    wire: Udp,
    list: Vec<Found>,
    nets: Vec<Ipv4Addr>,
    asked: Option<Instant>,
}
impl Finder {
    pub fn new() -> io::Result<Self> {
        Ok(Finder { wire: Udp::bind(EARS)?, list: vec![], nets: vec![], asked: None })
    }

    /// Лобби, которые слышно сейчас, по имени. Не ждёт.
    pub fn poll(&mut self) -> &[Found] {
        let now = Instant::now();
        if self.asked.is_none_or(|t| now - t > Duration::from_secs(1)) {
            self.asked = Some(now);
            self.nets = networks();
            let b = pack(&Packet::Find);
            for net in &self.nets {
                for port in PORTS {
                    self.wire.send((*net, port).into(), &b);
                }
            }
        }
        for _ in 0..256 {
            let Some((addr, b)) = self.wire.recv() else { break };
            let (l, same) = match unpack(&b) {
                Got::Ours(Packet::Lobby(l)) => (l, true),
                Got::Foreign { packet: Some(Packet::Lobby(l)), .. } => (l, false),
                _ => continue,
            };
            self.hear(l, same, addr, now);
        }
        self.list.retain(|f| now - f.seen < GONE);
        &self.list
    }

    fn hear(&mut self, l: Lobby, same: bool, addr: SocketAddr, now: Instant) {
        let old = self.list.iter().position(|f| f.id == l.id).map(|k| self.list.swap_remove(k));
        // Одно лобби слышно с нескольких карт. Адрес не прыгает, пока прежний отвечает.
        let (addr, heard) = match &old {
            Some(o) if o.addr != addr && now - o.heard < GONE / 2 => (o.addr, o.heard),
            _ => (addr, now),
        };
        // Имя пришло из сети: одна строка без управляющих знаков.
        let name = clean_name(&l.name, "Без имени");
        let same = same && l.gen_version == GEN;
        if self.list.len() < 64 {
            self.list.push(Found { id: l.id, name, addr, players: l.players, max: l.max, open: l.open, same_version: same, seen: now, heard });
            self.list.sort_by(|a, b| (&a.name, a.id).cmp(&(&b.name, b.id)));
        }
    }
}
