//! Генератор города: улицы вдоль реки и от площади, река с мостами, районы, дома с комнатами и мебелью,
//! истории жильцов (записки, тайники, гнёзда). Выход — `City`: мир из блоков и описание мест.
//!
//! Порядок: `roads` чертит плоский план, `city` кладёт рельеф и окрестности, `quarters` застраивает кварталы,
//! `section` строит многоэтажные дома, `villa` частные, `lots` обставляет их участки и метит стены по достатку, `roofs` крыши, `houses` остальное и отделку, `rooms` и `plans` чертят и обставляют квартиры,
//! `flow` решает, какая комната кухня, а какая ванная, `sense` ищет в готовом городе нелепости вроде ванной у порога,
//! `blueprint` строит общественные здания по чертежам буквами: больницы в `clinic`, полиция в `guard`, школы и ратуша в `learn`, магазины и котельная в `shops`, гостиница, общежитие и штаб в `stay`,
//! `dwellers` обживает комнаты: кресла, пианино, печи и прочее по занятию хозяев,
//! `forms` и `towers` — дома непривычной формы, `sights` и `landmarks` ставят приметные места и занимают дворы,
//! `civic` ставит вокзал, банк и другие особенные здания (чертежи в `station`, `trade` и `rare`),
//! `autos` расставляет брошенные машины, `army` строит за городом войсковую часть, `field` её лётное поле с самолётом, `parks` разбивает парки и ставит всё, что вдоль улиц, `stories` раздаёт домам истории,
//! `lanes` кладёт дороги от деревень в город и между ними,
//! `events` ставит следы катастрофы, `clues` пишет истории, которые ведут из дома в дом, тексты лежат в `tales` и `letters`,
//! `entries` добавляет домам вторые входы по счёту из `exits`, `halls` ставит мебель в пустые холлы и коридоры, `signs` раздаёт адреса и развешивает таблички, вывески и надписи, `locks` запирает двери и готовит места для ключей, `check` проверяет, что до всего можно добраться.
mod army;
mod autos;
mod blueprint;
mod cabins;
mod chambers;
mod check;
mod city;
mod clinic;
mod civic;
mod clues;
mod courts;
mod dwellers;
mod entries;
mod events;
mod exits;
mod field;
mod flow;
mod forms;
mod guard;
mod halls;
mod houses;
mod landmarks;
mod learn;
mod lanes;
mod letters;
mod locks;
mod lots;
mod parks;
mod plans;
mod quarters;
mod rare;
mod roads;
mod roofs;
mod rooms;
mod scenes;
mod section;
mod sense;
mod shops;
mod sights;
mod signs;
mod station;
mod stay;
mod stories;
mod tales;
mod towers;
mod trade;
mod villa;

pub use army::UNIT;
pub use autos::*;
pub use chambers::*;
pub use check::*;
pub use city::*;
pub use civic::Civic;
pub use events::Event;
pub use exits::*;
pub use field::*;
pub use flow::Chart;
pub use locks::{Hiding, Locked};
pub use rooms::{Role, Taste};
pub use sense::oddities;
pub use scenes::{SCENES, Scene};
pub use lanes::{Exit, village_exits};
pub use signs::{SHOPS, Trade};
pub use roads::{Bridge, Road, Streets, WAYS, Way, streets};

/// Версия генератора города. Поднимай, когда меняются эталоны в crates/citygen/tests/world.rs: тогда игрок
/// со старой сборкой и старое сохранение получат понятный отказ сразу, а не после постройки мира.
pub const GEN: u32 = 13;
