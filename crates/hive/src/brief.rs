//! Постоянная часть запроса к модели: правила охоты и карта города. За партию не меняется, поэтому модель держит её в кэше.
//!
//! Всех зданий здесь нет, только больницы, магазины и подобные им: остальные здания донесение называет само,
//! вокруг вероятных мест и последних вестей. Об остальных модель спрашивает сама, если умеет (`asks`). Здесь об этом ни слова:
//! модели без инструментов такое обещание только собьёт с толку, а остальным всё сказано в описании инструментов.
use lang::t;
use citygen::{City, Kind};
use world::*;

/// Сторона квадрата карты в клетках.
pub const SQ: i32 = 128;
pub fn square(x: i32, z: i32) -> String {
    format!("{}{}", (b'A' + (x / SQ).clamp(0, 7) as u8) as char, (z / SQ).clamp(0, 7) + 1)
}
pub(crate) fn compass(d: [f32; 2]) -> &'static str {
    if math::hypot(d[0], d[1]) < 0.4 {
        return t!("went.nowhere");
    }
    let a = (math::atan2(d[0], -d[1]).to_degrees() + 382.5) % 360.0;
    [t!("went.n"), t!("went.ne"), t!("went.e"), t!("went.se"), t!("went.s"), t!("went.sw"), t!("went.w"), t!("went.nw")][(a / 45.0) as usize % 8]
}
/// Место словами для разума: квадрат, здание, этаж.
pub fn spot(c: &City, at: Cell) -> String {
    let sq = square(at[0], at[2]);
    match c.place_at(at) {
        Some(k) => t!("spot.inside", sq, n = k + 1, name = c.called(k), floor = (at[1] - G - 1).max(0) / FLOOR + 1),
        None => t!("spot.outside", sq, x = at[0], z = at[2]),
    }
}
/// Здание одной строкой: номер, название, квадрат, этажи.
pub(crate) fn house(c: &City, i: usize) -> String {
    let p = &c.places[i];
    t!("spot.house", n = i + 1, name = c.called(i), square = square((p.r.x0 + p.r.x1) / 2, (p.r.z0 + p.r.z1) / 2), floors = p.floors)
}

/// Постоянная часть запроса. people — сколько людей в партии, escape — режим «Побег».
pub fn briefing(c: &City, people: usize, escape: bool) -> String {
    let mut s = String::from(t!("brief.who"));
    s += &hunt(people, escape);
    s += "\n";
    s += &t!("brief.rules", hope = if escape { t!("brief.hope_escape") } else { t!("brief.hope_survive") });
    s += &t!("brief.map", nx = NX, nz = NZ, sq = SQ);
    for z in 0..8 {
        s += "\n";
        for x in 0..8 {
            s += &format!("{}{} {}; ", (b'A' + x as u8) as char, z + 1, c.district(x * SQ + SQ / 2, z * SQ + SQ / 2));
        }
    }
    s += t!("brief.river");
    for z in 0..8 {
        s += &t!("brief.river_at", z = z * SQ + SQ / 2, x = c.river_x(z * SQ + SQ / 2));
    }
    s += t!("brief.bridges");
    for (i, b) in c.bridges.iter().enumerate() {
        s += &t!("brief.bridge", n = i + 1, square = square(b[0], b[2]), x = b[0], z = b[2]);
    }
    s += t!("brief.gates");
    for w in &c.gates {
        s += &t!("brief.gate", x = w[0].clamp(8, NX - 9), z = w[2].clamp(8, NZ - 9));
    }
    s += t!("brief.shops");
    // Войсковая часть стоит в списке последней: называем её первой, чтобы она не выпала из шестидесяти.
    let goods = |army: bool| c.places.iter().enumerate().filter(move |(_, p)| if army { p.kind == Kind::Army } else { matches!(p.kind, Kind::Hospital | Kind::Market | Kind::Shop | Kind::Police | Kind::Gas | Kind::Mall | Kind::Station | Kind::Bank | Kind::Service | Kind::Grain) });
    for (i, _) in goods(true).chain(goods(false)).take(60) {
        s += &format!("\n{}", house(c, i));
    }
    s += t!("brief.rest");
    s
}

/// Сколько людей осталось и что с ними делать.
fn hunt(n: usize, escape: bool) -> String {
    let hurry = if escape { t!("brief.hurry") } else { "" };
    if n == 1 {
        t!("brief.goal_one", hurry)
    } else {
        t!("brief.goal_many", n, hurry)
    }
}
