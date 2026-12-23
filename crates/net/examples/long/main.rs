//! Длинная партия вдвоём без графики: ищет вылеты, расхождения, рост памяти, медленные шаги и лишний трафик.
//!
//! long duet [--mins 45] [--seed 1] [--plain 1] [--lag мс] [--loss %] [--calm 1] [--hurry 1]
//!     Настоящий сервер и два клиента по UDP, время настоящее. За людей играют боты. Раз в пять минут на них идут стаи, раз
//!     в пять минут один падает и второй его поднимает. По ходу рвётся связь, один клиент перезапускается, сервер
//!     «падает» и партия продолжается с сохранения. Раз в секунду клиенты сверяются с сервером.
//!     --plain 1 — никто не помогает: партии идут до гибели и начинаются снова. --calm 1 — без обрывов и падений сервера.
//!     --hurry 1 — все беды подряд, по одной в минуту: хватает --mins 7.
//!     Чтобы увидеть, что память растёт на самом деле, а не осела в аллокаторе: MALLOC_ARENA_MAX=1 MALLOC_MMAP_THRESHOLD_=65536.
//! long alone [--mins 45] [--seed 1] [--count 4]
//!     То же без сети и так быстро, как считает процессор, по партии на поток. Раз в четыре минуты партия сохраняется и
//!     загружается, обе копии идут рядом 10 секунд и должны совпасть до бита. --calm 1 — без сохранений: так видна память самой партии.
//!
//! Окон и звука нет. Перед запуском на своём компьютере задайте NIGHT_SIEGE_LOOPBACK=1.
mod alone;
mod director;
mod duet;

pub struct Args {
    pub mins: f32,
    pub seed: u64,
    pub count: u64,
    pub plain: bool,
    pub calm: bool,
    pub hurry: bool,
    pub lag: f32,
    pub loss: f32,
}

fn main() -> Result<(), String> {
    let mut it = std::env::args().skip(1);
    let what = it.next().unwrap_or_default();
    let mut a = Args { mins: 45.0, seed: 1, count: 4, plain: false, calm: false, hurry: false, lag: 0.0, loss: 0.0 };
    while let Some(k) = it.next() {
        let v: f32 = it.next().and_then(|v| v.parse().ok()).ok_or(format!("после {k} нужно число"))?;
        match k.as_str() {
            "--mins" => a.mins = v,
            "--seed" => a.seed = v as u64,
            "--count" => a.count = v as u64,
            "--plain" => a.plain = v > 0.0,
            "--calm" => a.calm = v > 0.0,
            "--hurry" => a.hurry = v > 0.0,
            "--lag" => a.lag = v,
            "--loss" => a.loss = v,
            _ => return Err(format!("неизвестный ключ {k}")),
        }
    }
    let bad = match what.as_str() {
        "duet" => duet::run(&a)?,
        "alone" => alone::run(&a),
        _ => return Err("что делать: duet или alone".into()),
    };
    if bad == 0 { Ok(()) } else { Err(format!("ошибок: {bad}")) }
}

/// Память процесса, МБ. Только Linux; в других системах 0.
pub fn memory() -> f32 {
    std::fs::read_to_string("/proc/self/statm").ok().and_then(|s| s.split(' ').nth(1)?.parse::<f32>().ok()).map_or(0.0, |pages| pages * 4096.0 / 1e6)
}
