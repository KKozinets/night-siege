//! Поиск лобби в локальной сети без ввода адреса.
//!
//! Работает в обе стороны сразу. Создатель раз в секунду рассылает объявление, а ищущий раз в
//! секунду спрашивает «кто здесь?», и сервер отвечает ему лично. Второе нужно из-за брандмауэра
//! Windows: ответ на свой вопрос он пропускает, даже если игроку не разрешили входящие
//! соединения, а чужое объявление без разрешения — нет.
//!
//! Вопрос и объявление уходят на широковещательный адрес каждой сетевой карты: общий адрес
//! 255.255.255.255 Windows отправляет только через основную.
//!
//! Гостевые сети и некоторые роутеры широковещательные пакеты не пропускают. Тогда создатель называет свой
//! адрес (`addresses`), а ищущий вводит его (`Finder::ask`): вопрос уходит прямо туда.
use crate::proto::*;
use crate::wire::{Udp, Wire, only_here};
use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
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
    if only_here() {
        return vec![Ipv4Addr::LOCALHOST];
    }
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

/// Свои адреса в локальных сетях: их создатель диктует тому, кто не нашёл лобби сам.
pub fn addresses() -> Vec<Ipv4Addr> {
    let mut all: Vec<Ipv4Addr> = if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|i| if let if_addrs::IfAddr::V4(a) = i.addr { Some(a.ip) } else { None })
        // 169.254 Windows выдаёт карте без сети: по нему никто не придёт.
        .filter(|ip| !ip.is_loopback() && !ip.is_link_local())
        .collect();
    // Домашние сети первыми: виртуальные карты обычно на 172.
    all.sort_by_key(|ip| (ip.octets()[0] != 192, ip.octets()[0] != 10, *ip));
    all.dedup();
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
    /// Когда лобби последний раз ответило, что держит ваше место.
    kept: Option<Instant>,
    seen: Instant,
    /// Когда последний раз отвечал именно `addr`.
    heard: Instant,
}
impl Found {
    pub fn can_join(&self) -> bool {
        self.same_version && (self.open && self.players < self.max || self.yours())
    }
    /// Вы уже играли в этой партии, и место за вами: войти можно, даже если она идёт.
    pub fn yours(&self) -> bool {
        self.kept.is_some_and(|t| self.seen.saturating_duration_since(t) < GONE)
    }
}

/// Ищет лобби, пока существует. Вызывай `poll` в каждом кадре экрана поиска.
pub struct Finder {
    wire: Udp,
    list: Vec<Found>,
    nets: Vec<Ipv4Addr>,
    asked: Option<Instant>,
    /// Адреса, введённые руками.
    hosts: Vec<Ipv4Addr>,
    /// Какое лобби откуда ответило: у создателя бывает две сетевые карты, а в списке лобби стоит один раз.
    heard: Vec<(Ipv4Addr, u64)>,
    /// Постоянный номер игрока.
    id: Option<u64>,
}
impl Finder {
    pub fn new() -> io::Result<Self> {
        Ok(Finder { wire: Udp::bind(EARS)?, list: vec![], nets: vec![], asked: None, hosts: vec![], heard: vec![], id: None })
    }
    /// Узнавать ещё и партии, где за игроком с этим номером осталось место (`Client::known_as`).
    pub fn known_as(mut self, id: u64) -> Self {
        self.id = Some(id);
        self
    }
    /// Спрашивать ещё и по этому адресу: найденное там лобби появится в общем списке. Порт не нужен.
    /// Ошибка — готовый текст для экрана.
    pub fn ask(&mut self, address: &str) -> Result<(), String> {
        let ip: Ipv4Addr = address.trim().parse().map_err(|_| "Адрес — четыре числа через точку, например 192.168.1.5".to_string())?;
        if ip.is_unspecified() || ip.is_multicast() {
            return Err("По этому адресу компьютера быть не может".into());
        }
        if !self.hosts.contains(&ip) {
            self.hosts.push(ip);
        }
        // Прежний ответ не в счёт: создатель мог уже уйти.
        self.heard.retain(|h| h.0 != ip);
        self.asked = None;
        Ok(())
    }
    /// Лобби, которое ответило по введённому адресу. В списке оно может стоять под другим адресом.
    pub fn answer(&self, address: &str) -> Option<&Found> {
        let ip: Ipv4Addr = address.trim().parse().ok()?;
        self.heard.iter().find(|h| h.0 == ip).and_then(|h| self.list.iter().find(|f| f.id == h.1))
    }

    /// Лобби, которые слышно сейчас, по имени. Не ждёт.
    pub fn poll(&mut self) -> &[Found] {
        let now = Instant::now();
        if self.asked.is_none_or(|t| now - t > Duration::from_secs(1)) {
            self.asked = Some(now);
            self.nets = networks();
            let all: Vec<Vec<u8>> = [Packet::Find].into_iter().chain(self.id.map(|id| Packet::Seek { id })).map(|p| pack(&p)).collect();
            for net in self.nets.iter().chain(&self.hosts) {
                for port in PORTS {
                    for b in &all {
                        self.wire.send((*net, port).into(), b);
                    }
                }
            }
        }
        for _ in 0..256 {
            let Some((addr, b)) = self.wire.recv() else { break };
            let (l, same) = match unpack(&b) {
                Got::Ours(Packet::Lobby(l)) => (l, true),
                Got::Ours(Packet::Yours { lobby }) => {
                    self.list.iter_mut().filter(|f| f.id == lobby).for_each(|f| f.kept = Some(now));
                    continue;
                }
                Got::Foreign { packet: Some(Packet::Lobby(l)), .. } => (l, false),
                _ => continue,
            };
            self.hear(l, same, addr, now);
        }
        self.list.retain(|f| now - f.seen < GONE);
        &self.list
    }

    fn hear(&mut self, l: Lobby, same: bool, addr: SocketAddr, now: Instant) {
        if let IpAddr::V4(ip) = addr.ip()
            && self.hosts.contains(&ip)
        {
            self.heard.retain(|h| h.0 != ip);
            self.heard.push((ip, l.id));
        }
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
            self.list.push(Found { id: l.id, name, addr, players: l.players, max: l.max, open: l.open, same_version: same, kept: old.and_then(|o| o.kept), seen: now, heard });
            self.list.sort_by(|a, b| (&a.name, a.id).cmp(&(&b.name, b.id)));
        }
    }
}
