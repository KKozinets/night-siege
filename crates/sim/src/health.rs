//! Раны по частям тела, заражение, отравление, болезнь и чем их лечат. Числа в data/health.ron.
use lang::{Key, code, key, t};
use crate::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[repr(u8)]
pub enum Part {
    Head,
    Chest,
    Belly,
    ArmL,
    ArmR,
    LegL,
    LegR,
}
impl Part {
    pub fn name(self) -> Key {
        [key!("body.head"), key!("body.chest"), key!("body.belly"), key!("body.arm_l"), key!("body.arm_r"), key!("body.leg_l"), key!("body.leg_r")][self as usize]
    }
    pub fn limb(self) -> bool {
        self as u8 >= Part::ArmL as u8
    }
    pub fn leg(self) -> bool {
        matches!(self, Part::LegL | Part::LegR)
    }
    pub fn arm(self) -> bool {
        matches!(self, Part::ArmL | Part::ArmR)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[repr(u8)]
pub enum Hurt {
    /// Кровоточит, пока не перевязан.
    Cut,
    /// Не срастается без шины.
    Fracture,
    /// Проходит сам.
    Bruise,
    Burn,
}
impl Hurt {
    pub fn name(self) -> Key {
        [key!("hurt.cut"), key!("hurt.fracture"), key!("hurt.bruise"), key!("hurt.burn")][self as usize]
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Wound {
    pub part: Part,
    pub kind: Hurt,
    /// Тяжесть от 0 до 1; на нуле рана зажила.
    pub size: f32,
    /// Перевязана, а перелом — в шине.
    pub dressed: bool,
    /// Сколько ещё секунд жгут держит кровь.
    pub tied: f32,
}
impl Wound {
    pub fn bleeds(&self) -> bool {
        self.kind == Hurt::Cut && !self.dressed && self.tied <= 0.0
    }
    /// Строка для интерфейса: «перелом, левая нога, в шине».
    pub fn label(&self) -> String {
        let state = match self.kind {
            Hurt::Cut if self.dressed => t!("injury.dressed"),
            Hurt::Cut if self.tied > 0.0 => t!("injury.tied"),
            Hurt::Cut => t!("injury.bleeds"),
            Hurt::Fracture if self.dressed => t!("injury.splint"),
            Hurt::Burn if self.dressed => t!("injury.burn_dressed"),
            _ => return t!("injury.plain", kind = self.kind.name().text(), part = self.part.name().text()),
        };
        t!("injury.state", kind = self.kind.name().text(), part = self.part.name().text(), state)
    }
}

/// От чего убывает здоровье. Последняя причина остаётся в итоге партии.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Cause {
    Horde,
    Blood,
    Fall,
    Thirst,
    Hunger,
    Infection,
    Poison,
    Illness,
    Cold,
    Fire,
    Blast,
}
impl Cause {
    pub fn name(self) -> Key {
        [key!("cause.horde"), key!("cause.blood"), key!("cause.fall"), key!("cause.thirst"), key!("cause.hunger"), key!("cause.germ"), key!("cause.poison"), key!("cause.illness"), key!("cause.cold"), key!("cause.fire"), key!("cause.blast")][self as usize]
    }
}

/// Состояние тела, кроме запаса здоровья `Player::hp`. Все шкалы от 0 до 100, 0 — здоров.
#[derive(Clone, Default, Debug, Serialize, Deserialize)]
pub struct Health {
    pub wounds: Vec<Wound>,
    /// Заражение от улья: растёт само, на 100 человек теряет сознание.
    pub germ: f32,
    pub poison: f32,
    pub illness: f32,
    /// Сколько секунд ещё действует обезболивающее.
    pub numb: f32,
    pub cause: Option<Cause>,
}
impl Health {
    pub fn pain(&self) -> f32 {
        if self.numb > 0.0 {
            return 0.0;
        }
        self.wounds.iter().map(|w| w.size * if w.kind == Hurt::Fracture { 60.0 } else { 30.0 } * if w.dressed { 0.4 } else { 1.0 }).sum::<f32>().min(100.0)
    }
    pub fn bleeding(&self) -> bool {
        self.wounds.iter().any(Wound::bleeds)
    }
    fn broken(&self, f: impl Fn(Part) -> bool) -> Option<bool> {
        self.wounds.iter().filter(|w| w.kind == Hurt::Fracture && f(w.part)).map(|w| w.dressed).min()
    }
    /// Можно ли бежать: на сломанной ноге нельзя.
    pub fn can_run(&self) -> bool {
        self.broken(Part::leg).is_none()
    }
    /// Скорость ходьбы от состояния ног.
    pub fn pace(&self) -> f32 {
        let hurt: f32 = self.wounds.iter().filter(|w| w.part.leg() && w.kind != Hurt::Fracture).map(|w| w.size * 0.25).sum();
        let hurt = if self.numb > 0.0 { hurt * 0.3 } else { hurt };
        (1.0 - hurt).max(0.6) * match self.broken(Part::leg) {
            None => 1.0,
            Some(true) => 0.7,
            Some(false) => 0.4,
        }
    }
    /// Сила удара и твёрдость руки: 1 — руки целы.
    pub fn grip(&self) -> f32 {
        let hurt = self.pain() * 0.003;
        (1.0 - hurt).max(0.7) * match self.broken(Part::arm) {
            None => 1.0,
            Some(true) => 0.75,
            Some(false) => 0.5,
        }
    }
}

impl Player {
    /// Поможет ли это лекарство сейчас.
    pub fn helps(&self, i: Item, r: &Rules) -> bool {
        let (s, h) = (r.item(i), &self.health);
        (s.dress > 0 && h.wounds.iter().any(|w| !w.dressed && s.treats.contains(&w.kind)))
            || (s.tie > 0.0 && h.wounds.iter().any(|w| w.bleeds() && w.part.limb()))
            || (s.germ > 0.0 && h.germ > 0.0)
            || (s.illness > 0.0 && h.illness > 5.0)
            || (s.poison_cure > 0.0 && h.poison > 0.0)
            || (s.numb > 0.0 && h.pain() > 0.0)
            || (s.hp > 0.0 && self.hp < 95.0)
    }
}

impl Game {
    /// Отнять здоровье и запомнить причину.
    pub fn harm(&mut self, k: usize, d: f32, why: Cause) {
        let me = &mut self.players[k];
        me.hp -= d;
        me.health.cause = Some(why);
    }
    pub(crate) fn wound(&mut self, k: usize, part: Part, kind: Hurt, size: f32) {
        let w = &mut self.players[k].health.wounds;
        // Второй ушиб или порез того же места делает хуже старый, а не добавляет новый.
        if let Some(o) = w.iter_mut().find(|o| o.part == part && o.kind == kind) {
            o.size = (o.size.max(size) + o.size.min(size) * 0.5).min(1.0);
            o.dressed = false;
            return;
        }
        w.push(Wound { part, kind, size: size.min(1.0), dressed: false, tied: 0.0 });
    }

    /// Удар тела улья: куда пришёлся, что повредил, занёс ли заразу.
    pub(crate) fn bitten(&mut self, k: usize, d: f32) {
        let b = self.rules.health.bite.clone();
        let mut x = self.rng.f() * b.parts.iter().map(|p| p.1).sum::<f32>();
        let mut part = b.parts[0].0;
        for (p, w) in &b.parts {
            part = *p;
            x -= w;
            if x <= 0.0 {
                break;
            }
        }
        let armor = if self.players[k].warm(&self.rules) > 0.0 && part != Part::Head { b.cloth } else { 1.0 };
        let d = d * if part == Part::Head { b.head } else { 1.0 };
        self.harm(k, d, Cause::Horde);
        self.players[k].hurt = 1.0;
        let size = b.size.0 + self.rng.f() * (b.size.1 - b.size.0);
        let was = self.players[k].health.bleeding();
        if self.rng.chance(b.cut * armor) {
            self.wound(k, part, Hurt::Cut, size);
            if self.rng.chance(b.infect) {
                let h = &mut self.players[k].health;
                if h.germ <= 0.0 {
                    h.germ = b.dose;
                    self.say(k, code!("say.infected"));
                } else {
                    h.germ += b.dose;
                }
            }
        } else if part.limb() && self.rng.chance(b.fracture) {
            self.wound(k, part, Hurt::Fracture, 1.0);
            self.say(k, code!("say.fracture", part = part.name().code(&[])));
        } else {
            self.wound(k, part, Hurt::Bruise, size);
        }
        if !was && self.players[k].health.bleeding() {
            self.say(k, code!("say.bleeding", part = part.name().code(&[])));
        }
    }

    /// Падение: урон уже посчитан по скорости, здесь ноги.
    pub(crate) fn fell(&mut self, k: usize, d: f32) {
        self.hurt(k, d);
        self.players[k].health.cause = Some(Cause::Fall);
        let h = &self.rules.health;
        let (from, per) = (h.fall_from, h.fall_break);
        let leg = if self.rng.chance(0.5) { Part::LegL } else { Part::LegR };
        if d > from && self.rng.chance((d - from) * per) {
            self.wound(k, leg, Hurt::Fracture, 1.0);
            self.say(k, code!("say.fracture", part = leg.name().code(&[])));
        } else {
            self.wound(k, leg, Hurt::Bruise, (d / 40.0).min(1.0));
        }
    }

    /// Течение ран и болезней за шаг.
    pub(crate) fn ail(&mut self, k: usize, dt: f32) {
        let r = self.rules.health.clone();
        let me = &self.players[k];
        // Во сне и в покое заживает быстрее.
        let calm = if me.asleep.is_some() { r.asleep } else if me.moving { 1.0 } else { r.still };
        let fed = me.food > 0.0 && me.water > 0.0;
        let heal = dt * calm * if fed { 1.0 } else { 0.3 };
        let (mut blood, mut burn, mut dirty) = (0.0, 0.0, 0.0);
        let h = &mut self.players[k].health;
        for w in &mut h.wounds {
            w.tied = (w.tied - dt).max(0.0);
            let t = match w.kind {
                Hurt::Cut => &r.cut,
                Hurt::Fracture => &r.fracture,
                Hurt::Bruise => &r.bruise,
                Hurt::Burn => &r.burn,
            };
            if w.bleeds() {
                blood += w.size * r.blood;
            }
            if w.kind == Hurt::Burn && !w.dressed {
                burn += w.size * r.burn_hp;
            }
            if matches!(w.kind, Hurt::Cut | Hurt::Burn) && !w.dressed {
                dirty += w.size * r.dirty;
            }
            w.size -= heal * if w.dressed { t.dressed } else { t.bare };
        }
        h.wounds.retain(|w| w.size > 0.0);
        h.numb = (h.numb - dt).max(0.0);
        if h.germ > 0.0 {
            h.germ = (h.germ + r.germ * dt).min(100.0);
        }
        h.illness = (h.illness + dirty * dt - heal * r.illness_fade).clamp(0.0, 100.0);
        h.poison = (h.poison - dt * r.poison_fade).max(0.0);
        let (germ, poison, illness) = (h.germ, h.poison, h.illness);
        if blood > 0.0 {
            // Капли на полу: по ним приходят тела. В воде следа нет.
            if !self.players[k].wet {
                let at = cell(self.players[k].p);
                self.horde.traces.leave(Clue::Blood, at, self.time);
            }
            self.harm(k, blood * dt, Cause::Blood);
        }
        if burn > 0.0 {
            self.harm(k, burn * dt, Cause::Fire);
        }
        if poison > 0.0 {
            self.harm(k, dt * r.poison_hp * poison / 100.0, Cause::Poison);
            let me = &mut self.players[k];
            me.water = (me.water - dt * r.poison_water * poison / 100.0).max(0.0);
        }
        if illness > r.illness_bad {
            self.harm(k, dt * r.illness_hp, Cause::Illness);
        }
        if germ >= 100.0 {
            self.harm(k, 1000.0, Cause::Infection);
        }
    }

    /// Поможет ли это лекарство сейчас. Если нет, его не тратят.
    pub fn helps(&self, k: usize, i: Item) -> bool {
        self.players[k].helps(i, &self.rules)
    }

    /// Действие лекарства, когда время лечения прошло.
    pub(crate) fn cure(&mut self, k: usize, i: Item) {
        let s = self.rules.item(i).clone();
        let me = &mut self.players[k];
        me.hp = (me.hp + s.hp).min(100.0);
        let h = &mut me.health;
        // Сначала то, что кровит сильнее.
        for _ in 0..s.dress {
            let w = h.wounds.iter_mut().filter(|w| !w.dressed && s.treats.contains(&w.kind)).max_by(|a, b| a.bleeds().cmp(&b.bleeds()).then(a.size.total_cmp(&b.size)));
            let Some(w) = w else { break };
            w.dressed = true;
        }
        if s.tie > 0.0
            && let Some(w) = h.wounds.iter_mut().filter(|w| w.bleeds() && w.part.limb()).max_by(|a, b| a.size.total_cmp(&b.size))
        {
            w.tied = s.tie;
        }
        let was = h.germ;
        h.germ = (h.germ - s.germ).max(0.0);
        h.illness = (h.illness - s.illness).max(0.0);
        h.poison = (h.poison - s.poison_cure).max(0.0);
        h.numb = h.numb.max(s.numb);
        let now = h.germ;
        if was > 0.0 && s.germ > 0.0 {
            self.say(k, if now > 0.0 { code!("say.germ_less") } else { code!("say.germ_gone") });
        }
    }
}
