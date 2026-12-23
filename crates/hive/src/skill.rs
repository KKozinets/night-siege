//! Чему улей научился к этому дню (P-01). Тел со временем не прибавляется, прибавляется ума:
//! каждый день встроенный разум получает новый приём, и игрок узнаёт об этом словами.
//!
//! Приём открывает день, а цель для него — то, что улей узнал об этом человеке сам (`Habits`).
//! Сколько стай ему послушно, лежит в данных: `minds` в `crates/sim/data/horde.ron`.

pub use horde::TOP;

/// Ступени умения, по дню партии. Сравнивают номера: `v.skill >= RING`.
/// Первый день: идёт туда, где видел или слышал, одной стаей. С этого дня:
/// окружает дом до обыска, ждёт у выходов, проверяет дом у свежего следа.
pub const RING: u32 = 2;
/// Гонит на засаду, перехватывает, закрывает мосты.
pub const DRIVE: u32 = 3;
/// Оставляет свободный выход, уходит для вида, подбирает тела под дело.
pub const TRICK: u32 = 4;
/// Помнит, где человек ночует и какой улицей ходит.
pub const RECALL: u32 = 5;
/// Ведёт два замысла сразу.
pub const PAIR: u32 = 6;

/// Что сказать игроку, когда улей чему-то научился. Называет приём и чего теперь беречься.
pub fn lesson(skill: u32) -> Option<&'static str> {
    match skill {
        RING => Some("Улей научился окружать: сначала зомби встанут у выходов, потом войдут. Уходите из дома раньше"),
        DRIVE => Some("Улей научился загонять: одни обыскивают дом за домом, другие ждут впереди. Уходите вбок"),
        TRICK => Some("Улей научился ставить ловушки: у свободного выхода могут ждать, а в пустом доме кто-то остаётся"),
        RECALL => Some("Улей запомнил ваши убежища и дороги. Меняйте место ночёвки"),
        PAIR => Some("Улей теперь ведёт две охоты сразу: пока одни стаи у вас на виду, другие заходят с другой стороны"),
        _ => None,
    }
}

/// Нрав улья: выпадает на всю партию и решает, какие замыслы он любит.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, serde::Serialize, serde::Deserialize)]
pub enum Temper {
    /// Ждёт у выходов и сидит в засадах.
    #[default]
    Patient,
    /// Входит сразу и гонит.
    Fierce,
    /// Ставит ловушки и притворяется, что ушёл.
    Sly,
}
impl Temper {
    pub fn of(seed: u64) -> Self {
        [Temper::Patient, Temper::Fierce, Temper::Sly][(mix(seed, 0x7E3) % 3) as usize]
    }
    pub fn name(self) -> &'static str {
        match self {
            Temper::Patient => "терпеливый",
            Temper::Fierce => "напористый",
            Temper::Sly => "хитрый",
        }
    }
    /// Насколько охотно берётся за этот замысел.
    fn likes(self, p: Ploy) -> f32 {
        let [patient, fierce, sly] = match p {
            Ploy::Storm => [0.6, 1.5, 0.7],
            Ploy::Hold => [1.5, 0.5, 0.8],
            Ploy::Trap => [0.9, 0.7, 1.5],
            Ploy::Fake => [1.2, 0.5, 1.5],
            Ploy::Drive => [0.8, 1.5, 1.0],
            Ploy::Den => [1.0, 1.0, 1.0],
        };
        match self {
            Temper::Patient => patient,
            Temper::Fierce => fierce,
            Temper::Sly => sly,
        }
    }
    /// Сколько секунд стоит у выходов, прежде чем войти.
    pub fn patience(self) -> f32 {
        match self {
            Temper::Patient => 120.0,
            Temper::Fierce => 45.0,
            Temper::Sly => 80.0,
        }
    }
}

/// Замысел: что стаи делают вместе в несколько шагов.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, serde::Serialize, serde::Deserialize)]
pub enum Ploy {
    /// Закрыть выходы и сразу войти.
    Storm,
    /// Закрыть выходы и ждать; войти, когда терпение кончится.
    Hold,
    /// Оставить один выход, спрятаться напротив и войти с другой стороны.
    Trap,
    /// Уйти на виду, оставив в доме засаду.
    Fake,
    /// Обыскивать дома с одной стороны, пока впереди ждёт засада.
    Drive,
    /// Ночью сойтись к дому, где человек живёт.
    Den,
}
/// Все замыслы по номерам.
pub const PLOYS: [Ploy; 6] = [Ploy::Storm, Ploy::Hold, Ploy::Trap, Ploy::Fake, Ploy::Drive, Ploy::Den];
impl Ploy {
    pub fn name(self) -> &'static str {
        match self {
            Ploy::Storm => "штурм",
            Ploy::Hold => "измор",
            Ploy::Trap => "ловушка у выхода",
            Ploy::Fake => "ложный уход",
            Ploy::Drive => "облава",
            Ploy::Den => "ночной налёт на убежище",
        }
    }
    /// С какой ступени улей так умеет.
    pub fn from(self) -> u32 {
        match self {
            Ploy::Storm | Ploy::Hold => RING,
            Ploy::Drive => DRIVE,
            Ploy::Trap | Ploy::Fake => TRICK,
            Ploy::Den => RECALL,
        }
    }
}

/// Чем кончались замыслы: улей повторяет то, что сработало, и не ходит дважды подряд одним ходом.
#[derive(Default, Debug, serde::Serialize, serde::Deserialize)]
pub struct Record {
    /// По номеру замысла: сколько раз человека после этого находили и сколько раз нет.
    tries: [(u32, u32); 6],
    /// Последние замыслы, новый в конце.
    past: Vec<Ploy>,
    count: u64,
}
impl Record {
    pub fn close(&mut self, p: Ploy, hit: bool) {
        let t = &mut self.tries[p as usize];
        if hit { t.0 += 1 } else { t.1 += 1 }
    }
    /// Сколько раз за партию улей брался за каждый замысел: удачно и нет.
    pub fn all(&self) -> Vec<(Ploy, u32, u32)> {
        PLOYS.into_iter().map(|p| (p, self.tries[p as usize].0, self.tries[p as usize].1)).filter(|t| t.1 + t.2 > 0).collect()
    }

    /// Выбрать замысел. fit — насколько каждый подходит к месту: 1 — обычно, 0 — нельзя.
    pub fn choose(&mut self, seed: u64, temper: Temper, options: &[(Ploy, f32)]) -> Option<Ploy> {
        self.count += 1;
        let score = |&(p, fit): &(Ploy, f32)| {
            let (hit, miss) = self.tries[p as usize];
            let luck = ((1 + hit) as f32 / (1 + miss) as f32).clamp(0.5, 2.0);
            let stale = match self.past.iter().rev().position(|o| *o == p) {
                Some(0) => 0.45,
                Some(1) => 0.8,
                _ => 1.0,
            };
            let whim = 0.75 + 0.5 * (mix(seed ^ self.count, p as u64) % 1000) as f32 / 1000.0;
            fit * temper.likes(p) * luck * stale * whim
        };
        let best = options.iter().map(|o| (score(o), o.0)).filter(|s| s.0 > 0.0).max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)))?.1;
        self.past.push(best);
        if self.past.len() > 4 {
            self.past.remove(0);
        }
        Some(best)
    }
}

/// Случайное число, одинаковое на любой машине.
fn mix(a: u64, b: u64) -> u64 {
    let h = (a ^ b.wrapping_mul(0x9E37_79B9_7F4A_7C15)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    (h ^ (h >> 31)).wrapping_mul(0x94D0_49BB_1331_11EB) >> 17
}
