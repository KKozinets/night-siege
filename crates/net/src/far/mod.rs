//! Игра через интернет: создатель нажимает кнопку, получает код и отдаёт его другу.
//!
//! Дом почти всегда закрыт снаружи: роутер не пускает того, кого не звали. Поэтому создатель сам выходит наружу и держит
//! связь с Cloudflare (бесплатный Quick Tunnel, без учётной записи), а Cloudflare даёт ей адрес в интернете. Друг
//! приходит на этот адрес обычным защищённым соединением, как браузер на сайт. Ставить никому ничего не нужно:
//! сторона туннеля написана здесь (`edge`), отдельная программа cloudflared не участвует, поэтому создателем может быть и телефон.
//!
//! Через туннель идёт надёжный поток: одна потеря задерживает всё, что за ней. Для игры это хуже UDP, поэтому стороны
//! сразу пробуют и прямой путь (`peer`): узнают свои внешние адреса у STUN-сервера Cloudflare, называют их друг другу
//! через туннель и стучатся навстречу. Вышло — пакеты идут прямо от игрока к игроку, туннель остаётся запасным.
//! Не вышло (строгий NAT у обоих) — вся игра идёт через туннель.
//!
//! Сервер и клиент об этом не знают: для них это ещё один `Wire`.
mod capnp;
mod code;
mod dial;
mod edge;
#[cfg(test)]
pub(crate) mod fake;
mod gate;
mod peer;
mod socks;
#[cfg(test)]
mod tests;
mod web;

pub use code::{Code, DOMAIN};
pub use dial::{Dialed, Eye, Fail, Far};
pub use gate::{Door, Gate};
pub(crate) use gate::GateWire;

/// Куда ходить. Обычная игра берёт `Default`, проверки подставляют свой край вместо Cloudflare.
#[derive(Clone, Debug)]
pub struct Route {
    /// Кто выдаёт туннели.
    pub api: String,
    /// Край Cloudflare: к нему подключается создатель. Второй адрес — на случай, если первый не отвечает.
    pub edges: Vec<String>,
    /// Через кого приходит друг, если имя туннеля ещё не разошлось по серверам имён: на краю Cloudflare любой адрес знает все туннели.
    pub front: String,
    /// STUN: говорит, под каким адресом нас видно снаружи.
    pub stun: Option<String>,
    /// Пробовать прямой путь мимо Cloudflare.
    pub direct: bool,
    /// Без TLS: только для края в проверках.
    pub plain: bool,
}
impl Default for Route {
    fn default() -> Self {
        Route {
            api: "https://api.trycloudflare.com/tunnel".into(),
            edges: vec!["region1.v2.argotunnel.com:7844".into(), "region2.v2.argotunnel.com:7844".into()],
            front: "api.trycloudflare.com:443".into(),
            stun: Some("stun.cloudflare.com:3478".into()),
            direct: true,
            plain: false,
        }
    }
}

/// Случайные байты для тайн и ключей.
fn fill(b: &mut [u8]) {
    // Ошибки здесь не бывает: система без случайных чисел не запустила бы и TLS.
    aws_lc_rs::rand::fill(b).expect("случайные числа системы");
}

/// Свой поток с очередью задач: игра ничего не ждёт, а сеть ждёт много чего сразу.
fn spawn<F: Future<Output = ()>>(work: impl FnOnce() -> F + Send + 'static) -> std::io::Result<std::thread::JoinHandle<()>> {
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
    std::thread::Builder::new().name("интернет".into()).spawn(move || {
        rt.block_on(work());
        // Поиск имени в системе не прерывается: ждать его при выходе незачем.
        rt.shutdown_background();
    })
}

/// Замок не отравляем: упавшая задача не должна ронять партию.
fn lock<T>(m: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}
