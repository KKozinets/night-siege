//! Взлёт: финальная сцена. Пока она идёт, партия стоит, а бегут только её секунды, поэтому все видят одно и то же,
//! вернувшийся после обрыва попадает на ту же секунду, и сохранение продолжается с неё. После сцены — итог партии.
use crate::*;

/// Такт музыки, секунд: четыре четверти при 126 в минуту. Планы сцены меняются на сильную долю.
pub const BAR: f32 = 240.0 / 126.0;
/// Сколько тактов длится сцена и на сколько она длиннее, если кто-то живой остался на полосе.
pub const BARS: u32 = 35;
pub const STAY: u32 = 4;
/// Столько секунд держат «использовать», чтобы попросить пропустить сцену.
pub const SKIP: f32 = 0.8;

/// Чем для человека кончилась партия.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Seat {
    /// Такого игрока в партии нет.
    #[default]
    None,
    Aboard,
    /// Жив, но остался.
    Stayed,
    Dead,
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Takeoff {
    /// Секунд с начала сцены.
    pub t: f32,
    pub who: [Seat; MAX_PLAYERS],
    /// Сколько секунд каждый держит «использовать». Дойдя до `SKIP`, просьба остаётся. Меньше нуля — клавишу ещё не
    /// отпустили с тех пор, как ею подняли самолёт.
    pub skip: [f32; MAX_PLAYERS],
}
impl Takeoff {
    pub fn new(who: &[Seat]) -> Self {
        Takeoff { t: 0.0, who: std::array::from_fn(|k| who.get(k).copied().unwrap_or_default()), skip: [-1.0; MAX_PLAYERS] }
    }
    /// Остался ли кто-то живой на земле.
    pub fn left(&self) -> bool {
        self.who.contains(&Seat::Stayed)
    }
    pub fn bars(&self) -> u32 {
        BARS + if self.left() { STAY } else { 0 }
    }
    /// Длина сцены, секунд.
    pub fn length(&self) -> f32 {
        self.bars() as f32 * BAR
    }
    pub fn voted(&self, k: usize) -> bool {
        self.skip.get(k).is_some_and(|s| *s >= SKIP)
    }
}

impl Game {
    /// Самолёт пошёл. Кто не на борту и жив, остаётся.
    pub fn depart(&mut self, aboard: impl Fn(usize, &Player) -> bool) {
        let who: Vec<Seat> = self.players.iter().enumerate().map(|(k, p)| if p.down { Seat::Dead } else if aboard(k, p) { Seat::Aboard } else { Seat::Stayed }).collect();
        self.flight = Some(Takeoff::new(&who));
    }

    /// Шаг сцены вместо шага партии. Пропустить её могут только все, кто сейчас на связи, вместе.
    pub(crate) fn fly(&mut self, dt: f32, inputs: &[Input]) {
        let Some(f) = &mut self.flight else { return };
        f.t += dt;
        let here: Vec<usize> = (0..self.players.len()).filter(|k| self.players[*k].away.is_none()).collect();
        let mut all = !here.is_empty();
        for k in here {
            if !f.voted(k) {
                let hold = inputs.get(k).is_some_and(|i| i.hold);
                f.skip[k] = if !hold { 0.0 } else if f.skip[k] < 0.0 { f.skip[k] } else { f.skip[k] + dt };
            }
            all &= f.voted(k);
        }
        if all || f.t >= f.length() {
            f.t = f.length();
            self.end = Some(End::Won);
        }
    }
}
