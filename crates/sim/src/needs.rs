//! Голод, жажда, усталость, холод и сон. Числа в data/needs.ron.
use crate::*;

/// Человек спит.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Sleep {
    pub t: f32,
    /// Свалился сам: пока не отлежится, не проснётся по своей воле.
    pub faint: bool,
    /// Насколько хорошо спится: кровать, спальник или пол.
    pub rest: f32,
}

impl Player {
    /// Сколько сил восстанавливается с учётом усталости, холода, заразы и груза.
    pub(crate) fn vigor(&self, r: &Rules) -> f32 {
        let n = &r.needs;
        let tired = ((self.tired - n.sleep.sleepy) / (100.0 - n.sleep.sleepy)).clamp(0.0, 1.0);
        (1.0 - 0.6 * tired) * if self.heat < n.cold.shiver { 0.6 } else { 1.0 } * if self.health.germ > 50.0 { 0.7 } else { 1.0 } * (1.0 - 0.4 * self.over(r))
    }
}

impl Game {
    /// Температура воздуха на улице.
    pub fn outside(&self) -> f32 {
        let c = &self.rules.needs.cold;
        // Теплее всего в 15 часов.
        c.mean + c.swing * math::cos((self.clock - 15.0) / 24.0 * std::f32::consts::TAU)
    }
    pub fn roofed(&self, c: Cell) -> bool {
        (c[1] + 2..(c[1] + 7).min(NY)).any(|y| self.c.w.get([c[0], y, c[2]]).solid())
    }
    /// Сколько градусов чувствует игрок с учётом крыши, одежды, воды и бега.
    pub fn feels(&self, k: usize) -> f32 {
        let (c, me) = (&self.rules.needs.cold, &self.players[k]);
        let bag = if me.asleep.is_some() && me.has(Item::SleepBag) > 0 { c.bag } else { 0.0 };
        self.outside() + if self.roofed(cell(me.p)) { c.roof } else { 0.0 } + me.warm(&self.rules) + if me.running { c.run } else { 0.0 } + bag + me.soaked * c.wet
    }

    /// Расход сил за шаг. Вызывается после движения.
    pub(crate) fn wither(&mut self, k: usize, dt: f32) {
        let n = self.rules.needs.clone();
        let feels = self.feels(k);
        let hurt = &self.rules.health;
        let (feverish, sick) = (self.players[k].health.germ > 50.0, self.players[k].health.illness > hurt.illness_bad);
        let me = &mut self.players[k];
        let asleep = me.asleep.is_some();
        // Вода и еда.
        let cold = me.heat < n.cold.shiver;
        me.food = (me.food - dt * n.hunger * if asleep { n.sleep.thrift } else if cold { 1.4 } else { 1.0 }).max(0.0);
        let thirst = if me.running { n.thirst_run } else { n.thirst } * if feverish { 1.4 } else { 1.0 };
        me.water = (me.water - dt * thirst * if asleep { n.sleep.thrift } else { 1.0 }).max(0.0);
        // Усталость и сон.
        match &mut me.asleep {
            Some(s) => {
                s.t += dt;
                me.tired = (me.tired - dt * n.sleep.restore * s.rest).max(0.0);
            }
            None => me.tired = (me.tired + dt * n.sleep.tire).min(100.0),
        }
        // Температура тела медленно идёт к той, что держит одежда и место.
        me.soaked = if me.wet { 1.0 } else { (me.soaked - dt / n.cold.dry).max(0.0) };
        let want = 36.6 - (n.cold.comfort - feels).max(0.0) * n.cold.chill;
        me.heat += (want - me.heat) * (dt / n.cold.slow).min(1.0);
        let heat = me.heat;
        if heat < n.cold.freeze {
            me.health.illness = (me.health.illness + dt * n.cold.illness).min(100.0);
        }
        let (food, water, tired) = (me.food, me.water, me.tired);
        if water <= 0.0 {
            self.harm(k, dt * n.parch, Cause::Thirst);
        }
        if food <= 0.0 {
            self.harm(k, dt * n.starve, Cause::Hunger);
        }
        if heat < n.cold.freeze {
            self.harm(k, dt * n.cold.hp, Cause::Cold);
        }
        let me = &mut self.players[k];
        if food > n.heal_above && water > n.heal_above && !me.health.bleeding() && !sick {
            me.hp = (me.hp + dt * n.heal * if asleep { 3.0 } else if me.moving { 1.0 } else { 1.5 }).min(100.0);
        }
        self.warn(k, water, food, tired, heat);
        if tired >= 100.0 && self.players[k].asleep.is_none() {
            self.say(k, "Ноги подкосились, вы уснули на месте");
            self.lie_down(k, true);
        }
    }

    /// Предупреждение, когда шкала проходит порог вниз. Одно на порог.
    fn warn(&mut self, k: usize, water: f32, food: f32, tired: f32, heat: f32) {
        let n = &self.rules.needs;
        let bits = [water < 20.0, water <= 0.0, food < 20.0, food <= 0.0, tired > n.sleep.sleepy, tired > 85.0, heat < n.cold.shiver, heat < n.cold.freeze];
        let was = self.players[k].warned;
        let texts = ["Хочется пить", "Воды нет, здоровье уходит", "Хочется есть", "Еды нет, здоровье уходит", "Вы не спали сутки, силы восстанавливаются хуже. Ищите кровать или диван", "Глаза закрываются. Ещё немного, и вы уснёте на ходу", "Вы замёрзли. Нужна крыша или куртка", "Вы коченеете, здоровье уходит"];
        for (b, on) in bits.into_iter().enumerate() {
            if on && was & (1 << b) == 0 {
                self.say(k, texts[b]);
            }
        }
        self.players[k].warned = bits.iter().enumerate().fold(0, |a, (b, on)| a | (u8::from(*on)) << b);
    }

    /// Как спится здесь: рядом с кроватью или диваном, в спальнике, на полу.
    fn bedding(&self, k: usize) -> f32 {
        let (s, me) = (&self.rules.needs.sleep, &self.players[k]);
        let c = cell(me.p);
        let bed = (-1..=1).any(|x| (-1..=1).any(|y| (-1..=1).any(|z| matches!(self.c.w.get([c[0] + x, c[1] + y, c[2] + z]), B::Bed | B::Sofa))));
        if bed { s.bed } else if me.has(Item::SleepBag) > 0 { s.bag } else { s.floor }
    }
    /// Почему сейчас не уснуть. None — можно ложиться.
    pub fn cannot_sleep(&self, k: usize) -> Option<&'static str> {
        let (n, me) = (&self.rules.needs, &self.players[k]);
        if me.tired < n.sleep.tire * self.rules.hour * 4.0 {
            Some("Спать не хочется")
        } else if me.wet || !me.ground {
            Some("Здесь не лечь")
        } else if self.horde.hunting(k) > 0 {
            Some("За вами гонятся")
        } else {
            None
        }
    }
    pub(crate) fn lie_down(&mut self, k: usize, faint: bool) {
        let rest = self.bedding(k);
        let me = &mut self.players[k];
        me.asleep = Some(Sleep { t: 0.0, faint, rest });
        me.act = None;
        me.running = false;
        me.moving = false;
        me.light = false;
    }
    /// Уложить того, кто не на связи, когда остальные спят: иначе он задержал бы им ночь.
    pub fn tuck(&mut self, k: usize) {
        let me = &self.players[k];
        let rest = |m: usize| m == k || !self.players[m].up() || self.players[m].asleep.is_some();
        let others = (0..self.players.len()).any(|m| m != k && self.players[m].asleep.is_some()) && (0..self.players.len()).all(rest);
        if others && me.up() && me.asleep.is_none() && !me.wet && me.ground && self.horde.hunting(k) == 0 {
            self.lie_down(k, false);
        }
    }
    pub fn wake(&mut self, k: usize, why: &str) {
        if self.players[k].asleep.take().is_some() && !why.is_empty() {
            self.say(k, why);
        }
    }

    /// Ход спящего: проснуться самому, от ввода или когда выспался и рассвело.
    pub(crate) fn doze(&mut self, k: usize, i: &Input) {
        let Some(s) = self.players[k].asleep else { return };
        let me = &self.players[k];
        let slept = me.tired <= 0.0 && self.sun() > 0.2;
        let stir = i.press || i.attack || i.jump || i.go[0].abs() + i.go[1].abs() > 0.1;
        if s.faint {
            if me.tired < 85.0 {
                self.wake(k, "Вы пришли в себя");
            }
        } else if slept {
            self.wake(k, "Вы выспались");
        } else if stir && s.t > 0.5 {
            self.wake(k, "");
        } else if me.water <= 0.0 && s.t > self.rules.hour && self.time as i32 % 25 == 0 {
            self.wake(k, "Вас разбудила жажда");
        }
    }
    /// Звук может разбудить: чем ближе к источнику, тем вернее.
    pub(crate) fn stir(&mut self, at: V3, radius: f32, what: &str) {
        for k in 0..self.players.len() {
            let me = &self.players[k];
            if me.asleep.is_none() || me.down {
                continue;
            }
            let d = dist(me.p, at);
            let p = (1.0 - d / (radius * self.rules.needs.sleep.hear)).clamp(0.0, 0.95);
            if p > 0.0 && self.rng.chance(p) {
                self.wake(k, &format!("Вас разбудил звук: {what}"));
            }
        }
    }
    /// Все, кто ещё в игре, спят: время идёт быстрее.
    pub fn all_asleep(&self) -> bool {
        self.players.iter().any(|p| !p.down) && self.players.iter().all(|p| p.down || p.asleep.is_some())
    }
}
