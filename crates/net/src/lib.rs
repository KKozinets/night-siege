//! Сеть: протокол, сервер партии, лобби по локальной сети и клиентская сторона для графики.
//!
//! Партию считает только сервер (`Server`): он держит `sim::Game`, 30 раз в секунду берёт ввод
//! игроков и рассылает состояние. Мир не передаётся: каждый строит его из сида и сверяет хеш,
//! дальше приходят изменённые блоки. Одиночная игра — тот же сервер в своём потоке внутри
//! программы, пакеты идут через память.
//! Свой игрок ходит сразу: клиент считает его той же `sim::foresee`, что сервер, и сверяет с ответом.
//! Раны, голод, вещи и всё случайное решает сервер.
//!
//! Клиент на Bevy работает только с `Client` и `Finder`, оба опрашиваются раз в кадр и не ждут:
//!
//! ```no_run
//! use net::{Client, Hosting, Phase};
//! let mut c = Client::solo("Аня", Hosting::default()).expect("поток сервера");
//! // В каждом кадре:
//! let (dt, input) = (1.0 / 60.0, sim::Input::default());
//! c.poll(dt, &input);
//! if c.phase() == Phase::Playing {
//!     for cell in c.take_dirty() { /* перестроить кусок мира вокруг cell по c.city() */ }
//!     for (fx, at) in c.take_fx() { /* звук */ }
//!     let v = c.view(); // v.me, v.others, v.bodies, v.drops, v.hint, v.clock, v.summary
//! }
//! ```
//!
//! # Почему свой транспорт, а не библиотека
//!
//! Нужны три вещи: ввод и снимки, которые можно терять; надёжный поток событий; один и тот же
//! путь для UDP и для памяти. TCP вместе с UDP дал бы два соединения на игрока и отдельный путь для
//! одиночной игры. renet и quinn приносят шифрование, жетоны подключения или асинхронный рантайм,
//! а поиск лобби, выдачу мест и возвращение в партию всё равно писать самим.
//! Здесь надёжный поток едет в тех же пакетах, что ввод и снимки (`link`, около 150 строк):
//! 30 пакетов в секунду идут всегда, поэтому потерянное просто попадает в следующий пакет.
//! В домашней сети шифрования нет. Игра через интернет (`far`) — ещё один провод под тем же протоколом, и он
//! шифрует всё: туннель Cloudflare идёт поверх TLS, прямой путь закрыт своим ключом.
mod client;
pub mod far;
mod find;
mod letter;
mod link;
mod proto;
mod puppet;
mod server;
#[cfg(test)]
mod tests;
mod wire;

pub use client::{BodyView, Client, Flying, Mate, News, Phase, Place, Ticket, Traffic, View};
pub use find::{Finder, Found, addresses};
pub use letter::{Letter, Mail, Posting};
pub use proto::{GEN, Member, PROTO, Why, random};
pub use puppet::{Medic, Puppet};
pub use save::{Seat, report::Reject};
pub use server::{Hosting, Keep, MakeMind, Mind, Resume, Server, Stats};
pub use sim::{Input, MAX_PLAYERS};
pub use wire::{Faults, Noisy, Udp, Wire, pipe};

/// Тиков партии в секунду и длина тика.
pub const HZ: u32 = 30;
pub const DT: f32 = 1.0 / HZ as f32;
/// Дальше этого расстояния тела игроку не сообщаются.
pub const SIGHT: f32 = 150.0;
