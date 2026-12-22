//! Тригонометрия, одинаковая до бита на любой машине.
//! `f32::sin` и подобные берут функцию из системной библиотеки: у разных версий Windows отличаются последние биты,
//! и партия у игроков расходится. Здесь чистый Rust. Системные функции запрещены в clippy.toml.
pub fn sin(x: f32) -> f32 {
    libm::sinf(x)
}
pub fn cos(x: f32) -> f32 {
    libm::cosf(x)
}
pub fn sin_cos(x: f32) -> (f32, f32) {
    libm::sincosf(x)
}
/// Угол точки (x, y), как `y.atan2(x)`.
pub fn atan2(y: f32, x: f32) -> f32 {
    libm::atan2f(y, x)
}
pub fn hypot(x: f32, y: f32) -> f32 {
    libm::hypotf(x, y)
}
