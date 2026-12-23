//! Предметы: список, вещи со своим состоянием (износ, срок годности) и сумка с весом и объёмом.
use crate::rules::Rules;
use crate::{Game, Player};
use serde::{Deserialize, Serialize};
use world::{Rng, V3};

macro_rules! items {
    ($($name:ident),* $(,)?) => {
        /// Номера идут в сохранения и в сверку состояния: новые предметы добавляются только в конец.
        #[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        #[repr(u8)]
        pub enum Item {
            $($name),*
        }
        pub const ALL_ITEMS: [Item; ITEMS] = [$(Item::$name),*];
        pub const ITEMS: usize = [$(stringify!($name)),*].len();
        const ABOUT: [Option<lang::Key>; ITEMS] = [$(lang::Key::find(concat!("about.", stringify!($name)))),*];
    };
}
items! {
    Can, Water, Bandage, Medkit, Bottle, Boards, Knife, Axe, Pistol, Ammo, Key, Battery, Fuel, Pick,
    // Еда и вода
    Grain, Rusk, Bread, Sausage, RawWater, Burner, Tablets,
    // Лекарства
    Tourniquet, Splint, Antibiotic, Painkiller, Charcoal,
    // Одежда и сумки
    Jacket, SleepBag, Backpack, Vest,
    // Ближний бой
    Bat, Crowbar, Machete, Sledge,
    // Луки, арбалет, огнестрел и чем их заряжают
    SportBow, CompoundBow, Crossbow, Arrow, Bolt,
    Pistol45, Revolver, Shotgun, Sawnoff, Carbine, Rifle, MachineGun,
    Ammo45, Buck, Slug, Ammo545, Ammo762, Silencer,
    // Метательное и ловушки
    Stone, Firecracker, Molotov, Grenade,
    Tripwire, Snare, Charge, Alarm, Boombox, GasTank, Siren,
}

impl Item {
    /// Зачем вещь нужна и чем опасна: строка бирки. Пусто, если сказать нечего.
    pub fn about(self) -> &'static str {
        ABOUT[self as usize].map_or("", |k| k.text())
    }
}

/// Вещь, у которой есть своё состояние: еда портится, газ в горелке кончается, оружие изнашивается.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Thing {
    pub item: Item,
    /// Сколько осталось от целого: 1 — новая, 0 — кончилась.
    pub wear: f32,
    /// Время партии, после которого еда испорчена. У непортящегося — `f32::MAX`.
    pub until: f32,
    /// Сколько патронов в оружии и каких.
    pub load: u32,
    pub round: Option<Item>,
    pub jammed: bool,
    /// Надетый глушитель: сколько от него осталось.
    pub muffler: Option<f32>,
}
impl Thing {
    /// Целая и свежая.
    pub fn new(item: Item) -> Self {
        Thing { item, wear: 1.0, until: f32::MAX, load: 0, round: None, jammed: false, muffler: None }
    }
    pub fn rotten(&self, time: f32) -> bool {
        time > self.until
    }
}

/// Вещи на земле: выброшенные, не влезшие, оставшиеся от выбывшего товарища.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Drop {
    pub p: V3,
    pub item: Item,
    pub n: u32,
    pub thing: Option<Thing>,
}

impl Rules {
    /// Каждая штука хранится со своим состоянием.
    pub fn tracked(&self, i: Item) -> bool {
        let s = self.item(i);
        s.fresh > 0.0 || s.uses > 0 || self.weapon(i).is_some_and(|w| w.wear > 0.0)
    }
}

impl Player {
    /// Вес всего, что на игроке, в килограммах.
    pub fn kg(&self, r: &Rules) -> f32 {
        crate::ALL_ITEMS.iter().map(|&i| r.item(i).kg * self.has(i) as f32).sum()
    }
    /// Занятый объём в литрах. Надетое (первый рюкзак, куртка) и то, что в руках, места в сумке не занимает.
    pub fn litres(&self, r: &Rules) -> f32 {
        crate::ALL_ITEMS
            .iter()
            .map(|&i| {
                let s = r.item(i);
                let worn = u32::from(s.room > 0.0 || s.warm > 0.0 || self.weapon == Some(i));
                s.l * self.has(i).saturating_sub(worn) as f32
            })
            .sum()
    }
    /// Сколько литров помещается: карманы и надетые сумки.
    pub fn room(&self, r: &Rules) -> f32 {
        r.needs.load.pockets + crate::ALL_ITEMS.iter().filter(|i| self.has(**i) > 0).map(|&i| r.item(i).room).sum::<f32>()
    }
    /// Сколько штук ещё влезет.
    pub fn fits(&self, i: Item, r: &Rules) -> u32 {
        let s = r.item(i);
        // Первую сумку и первую куртку надевают, место для них не нужно.
        let worn = u32::from((s.room > 0.0 || s.warm > 0.0) && self.has(i) == 0);
        if s.l <= 0.0 {
            return u32::MAX;
        }
        let free = self.room(r) - self.litres(r) + if worn > 0 { s.room } else { 0.0 };
        (free / s.l + 1e-3).max(0.0) as u32 + worn
    }
    /// Перегруз: 0 — налегке, 1 — предел.
    pub fn over(&self, r: &Rules) -> f32 {
        let l = &r.needs.load;
        ((self.kg(r) - l.easy) / (l.max - l.easy)).clamp(0.0, 1.0)
    }
    /// Тепло одежды, градусы.
    pub fn warm(&self, r: &Rules) -> f32 {
        crate::ALL_ITEMS.iter().filter(|i| self.has(**i) > 0).map(|&i| r.item(i).warm).sum()
    }

    /// Положить вещь с известным состоянием.
    pub fn put(&mut self, i: Item, n: u32, thing: Option<Thing>) {
        self.bag[i as usize] += n;
        self.things.extend(thing);
    }
    /// Забрать одну штуку. У еды первой идёт та, что испортится раньше, но ещё годна; у прочего — самая изношенная.
    pub fn take(&mut self, i: Item, time: f32) -> Option<Option<Thing>> {
        if self.has(i) == 0 {
            return None;
        }
        self.bag[i as usize] -= 1;
        if self.has(i) == 0 && self.weapon == Some(i) {
            self.weapon = None;
        }
        let k = self.pick_thing(i, time);
        Some(k.map(|k| self.things.remove(k)))
    }
    /// Какую из одинаковых вещей возьмут следующей.
    pub fn pick_thing(&self, i: Item, time: f32) -> Option<usize> {
        (0..self.things.len())
            .filter(|&k| self.things[k].item == i)
            .min_by(|&a, &b| {
                let (a, b) = (&self.things[a], &self.things[b]);
                a.rotten(time).cmp(&b.rotten(time)).then(a.until.total_cmp(&b.until)).then(a.wear.total_cmp(&b.wear))
            })
    }
}

/// Состояние только что найденной вещи.
pub(crate) fn found(i: Item, r: &Rules, rng: &mut Rng) -> Option<Thing> {
    if !r.tracked(i) {
        return None;
    }
    let s = r.item(i);
    let mut t = Thing::new(i);
    if s.fresh > 0.0 {
        // Срок считается от начала партии: холодильники уже не работают.
        t.until = s.fresh * crate::HOUR * (0.6 + 0.8 * rng.f());
    }
    if s.uses > 0 {
        t.wear = rng.range(1, s.uses as i32 + 1) as f32 / s.uses as f32;
    }
    if let Some(w) = r.weapon(i) {
        t.wear = 0.35 + 0.6 * rng.f();
        // В найденном огнестреле иногда остались патроны.
        if w.mag > 1 {
            t.load = rng.range(0, w.mag as i32 / 3 + 1) as u32;
            t.round = w.ammo.first().copied().filter(|_| t.load > 0);
        }
    }
    Some(t)
}

/// «Взять что»: у женского рода меняются прилагательное и первое существительное, остальное как в названии.
pub(crate) fn whom(name: &str) -> String {
    let mut out: Vec<String> = vec![];
    let mut words = name.split(' ');
    for w in words.by_ref() {
        if let Some(s) = w.strip_suffix("ая") {
            out.push(format!("{s}ую"));
            continue;
        }
        out.push(w.strip_suffix('а').map(|s| format!("{s}у")).or_else(|| w.strip_suffix('я').map(|s| format!("{s}ю"))).unwrap_or_else(|| w.into()));
        break;
    }
    out.extend(words.map(Into::into));
    out.join(" ")
}

impl Game {
    /// Название вещи в сумке с пометкой, если она испорчена.
    pub fn label(&self, i: Item, t: Option<&Thing>) -> String {
        let name = self.rules.item(i).name.to_lowercase();
        if t.is_some_and(|t| t.rotten(self.time)) { format!("{name} (испорчено)") } else { name }
    }

    /// Игрок получает вещь. Что не влезло, возвращается.
    pub(crate) fn gain(&mut self, k: usize, i: Item, n: u32) -> u32 {
        let got = n.min(self.players[k].fits(i, &self.rules));
        for _ in 0..got {
            let t = found(i, &self.rules, &mut self.rng);
            self.players[k].put(i, 1, t);
        }
        n - got
    }

    /// Положить на землю рядом.
    pub(crate) fn drop_item(&mut self, k: usize, i: Item, n: u32) {
        let (p, yaw) = (self.players[k].p, self.players[k].yaw);
        let (s, c) = world::math::sin_cos(yaw);
        let to = [p[0] - s * 0.8, p[1], p[2] - c * 0.8];
        let p = if self.c.w.get(world::cell([to[0], to[1] + 0.1, to[2]])).solid() { p } else { to };
        self.spill(k, i, n, p);
    }
    fn spill(&mut self, k: usize, i: Item, n: u32, p: V3) {
        let mut plain = 0;
        for _ in 0..n {
            match self.players[k].take(i, self.time) {
                Some(Some(t)) => self.drops.push(Drop { p, item: i, n: 1, thing: Some(t) }),
                Some(None) => plain += 1,
                None => break,
            }
        }
        if plain > 0 {
            self.drops.push(Drop { p, item: i, n: plain, thing: None });
        }
    }
    /// Выбывший оставляет всё на месте: товарищи могут забрать.
    pub(crate) fn spill_all(&mut self, k: usize) {
        let p = self.players[k].p;
        for i in crate::ALL_ITEMS {
            let n = self.players[k].has(i);
            if n > 0 {
                self.spill(k, i, n, p);
            }
        }
    }

    /// Вещь на земле, на которую смотрит игрок.
    pub fn looking_at_drop(&self, k: usize) -> Option<usize> {
        let me = &self.players[k];
        let (o, d) = (me.eye(), me.dir());
        let wall = self.c.w.ray(o, d, 3.0, |b| b.solid()).map_or(3.0, |r| r.2) + 0.6;
        (0..self.drops.len())
            .filter_map(|n| {
                let q = self.drops[n].p;
                let v = [q[0] - o[0], q[1] + 0.15 - o[1], q[2] - o[2]];
                let along = v[0] * d[0] + v[1] * d[1] + v[2] * d[2];
                let miss = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2] - along * along).max(0.0).sqrt();
                (along > 0.0 && along < wall && miss < 0.45).then_some((miss, n))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
            .map(|x| x.1)
    }
    pub(crate) fn pick_up(&mut self, k: usize, n: usize) {
        let d = self.drops[n];
        let got = d.n.min(self.players[k].fits(d.item, &self.rules));
        if got == 0 {
            self.say(k, "Не влезает, в сумке нет места");
            return;
        }
        self.players[k].put(d.item, got, d.thing);
        self.drops[n].n -= got;
        if self.drops[n].n == 0 {
            self.drops.remove(n);
        }
        self.fx.push((world::Fx::Loot, d.p));
        let name = self.label(d.item, d.thing.as_ref());
        self.say(k, if got > 1 { format!("Взяли: {name}, {got}") } else { format!("Взяли: {name}") });
    }
}

#[cfg(test)]
mod tests {
    use super::whom;

    #[test]
    fn names_are_put_in_the_accusative() {
        for (name, want) in [("аптечка", "аптечку"), ("газовая горелка", "газовую горелку"), ("дачная сигнализация", "дачную сигнализацию"), ("канистра бензина", "канистру бензина"), ("бутылка с зажигательной смесью", "бутылку с зажигательной смесью"), ("дробь 12 калибра", "дробь 12 калибра"), ("охотничье ружьё", "охотничье ружьё"), ("болты для арбалета", "болты для арбалета"), ("колбаса (испорчено)", "колбасу (испорчено)")] {
            assert_eq!(whom(name), want);
        }
    }
}
