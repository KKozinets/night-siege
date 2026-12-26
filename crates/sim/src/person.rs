//! Руки и глаза обычного игрока поверх бота (`Scout::person`). Без них бот видит всё вокруг себя, в том числе за спиной,
//! отвечает в тот же кадр и попадает точно в середину тела: по нему баланс выходит легче, чем он есть для человека.
//! Числа подобраны на глаз, не сняты с живых партий. Меняя их, перемерьте базу: `story … --person`.
use crate::*;

/// Половина угла, в котором человек замечает тело, радиан: экран показывает около 90°, и по краям смотрят хуже.
const SIGHT: f32 = 0.8;
/// Ближе этого шаги и хрип слышно со всех сторон, если тело движется.
const HEAR: f32 = 7.0;
/// Заметил — столько секунд, пока поймёт и ответит.
const REACT: f32 = 0.35;
/// Столько помнит, где тело, когда уже не видит его.
const KEEP: f32 = 3.0;
/// На сколько радиан гуляет прицел из стрелкового и холодного и как часто рука поправляется.
const GUN: f32 = 0.035;
const BLADE: f32 = 0.12;
const SETTLE: f32 = 0.3;
/// Между ударами и очередями проходит до стольких лишних секунд.
const LAG: f32 = 0.3;
/// Столько осматривается перед каждым новым делом: где ящик, какая дверь, что на карте.
const PONDER: f32 = 1.5;

pub struct Person {
    /// Когда заметил тело и когда видел его в последний раз.
    known: Map<usize, (f32, f32)>,
    rng: Rng,
    off: [f32; 2],
    settle: f32,
    rest: f32,
    ponder: f32,
}

impl Person {
    pub fn new(seed: u64) -> Self {
        Person { known: Map::default(), rng: Rng::new(seed ^ 0x9E15), off: [0.0; 2], settle: 0.0, rest: 0.0, ponder: 0.0 }
    }

    /// Что видно и слышно сейчас. Зовут раз в кадр, до решений.
    pub fn watch(&mut self, g: &Game, k: usize) {
        let me = &g.players[k];
        let e = me.eye();
        for (i, b) in g.horde.bodies.iter().enumerate() {
            let d = dist(b.p, me.p);
            if !b.alive() || d > 45.0 {
                continue;
            }
            let heard = d < HEAR && b.speed > 0.4;
            let ahead = || {
                let turn = math::atan2(e[0] - b.p[0], e[2] - b.p[2]) - me.yaw;
                math::cos(turn) > math::cos(SIGHT) && g.c.w.sees(e, [b.p[0], b.p[1] + 1.5, b.p[2]])
            };
            if heard || ahead() {
                self.known.entry(i).or_insert((g.time, g.time)).1 = g.time;
            }
        }
        self.known.retain(|_, t| g.time - t.1 < KEEP);
    }
    /// Знает ли человек об этом теле и успел ли ответить. Кто уже бьёт вплотную, того чувствуют и спиной.
    pub fn knows(&self, i: usize, now: f32) -> bool {
        self.known.get(&i).is_some_and(|t| now - t.0 > REACT)
    }
    /// Взялся за новое дело: сперва осмотрится.
    pub fn ponder(&mut self, now: f32) {
        self.ponder = now + PONDER * (0.5 + self.rng.f());
    }

    /// Что получится у человека из того, что задумал бот.
    pub fn hands(&mut self, g: &Game, k: usize, i: &mut Input) {
        let gun = g.players[k].weapon.and_then(|w| g.rules.weapon(w)).is_some_and(|w| w.gun());
        if i.attack {
            if g.time > self.settle {
                self.settle = g.time + SETTLE;
                // Сумма двух равномерных ближе к тому, как рука промахивается, чем одно.
                let far = if gun { GUN } else { BLADE };
                self.off = std::array::from_fn(|_| (self.rng.f() + self.rng.f() - 1.0) * 1.7 * far);
                if self.rng.chance(0.5) {
                    self.rest = g.time + self.rng.f() * LAG;
                }
            }
            i.yaw += self.off[0];
            i.pitch += self.off[1];
            i.attack = g.time > self.rest;
        } else if g.time < self.ponder && self.known.is_empty() {
            i.go = [0.0; 2];
            (i.run, i.jump) = (false, false);
        }
    }
}
