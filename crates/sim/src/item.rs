//! Предметы: список, вещи со своим состоянием (износ, срок годности) и сумка с весом и объёмом.
use crate::rules::Rules;
use crate::{Game, Input, Job, Player};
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
    // Чтобы войти тихо
    Tape, Rope,
    Magneto,
}

impl Item {
    /// Оружие: его держат в руках, и каждое лежит в своей ячейке.
    pub fn arm(self) -> bool {
        use Item::*;
        matches!(self, Knife | Machete | Bat | Crowbar | Axe | Sledge | SportBow | CompoundBow | Crossbow | Pistol | Pistol45 | Revolver | Shotgun | Sawnoff | Carbine | Rifle | MachineGun)
    }
    /// Сколько штук ложится в одну ячейку.
    pub fn stack(self) -> u32 {
        use Item::*;
        match self {
            _ if self.arm() => 1,
            Jacket | Backpack | Vest => 1,
            Bread | Sausage | Burner | Tablets | Tape | Silencer => 20,
            _ => 999,
        }
    }
}

/// Ячеек в нижнем ряду: из них вещь берут в руки. Это первые ячейки игрока, дальше идёт сумка.
pub const ROW: usize = 9;
/// Дальше этой ячейки вещь не переложить. Сколько вещей унести, решают вес и объём.
pub const CELLS: usize = 200;

/// Вещи в одной ячейке, все одинаковые.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Pile {
    pub item: Item,
    pub n: u32,
    /// Состояние каждой штуки, если оно у таких вещей есть; иначе пусто.
    pub things: Vec<Thing>,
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
    /// Порядок, в котором вещи расходуют.
    fn worse(&self, b: &Thing, time: f32) -> std::cmp::Ordering {
        self.rotten(time).cmp(&b.rotten(time)).then(self.until.total_cmp(&b.until)).then(self.wear.total_cmp(&b.wear))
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
    /// Занятые ячейки с их номерами.
    pub fn piles(&self) -> impl DoubleEndedIterator<Item = (usize, &Pile)> {
        self.cells.iter().enumerate().filter_map(|(c, p)| Some((c, p.as_ref()?)))
    }
    pub fn pile(&self, c: usize) -> Option<&Pile> {
        self.cells.get(c)?.as_ref()
    }
    /// Что лежит в выбранной ячейке, оружие или нет.
    pub fn held(&self) -> Option<&Pile> {
        self.pile(self.hand as usize)
    }
    pub fn has(&self, i: Item) -> u32 {
        self.cells.iter().flatten().filter(|p| p.item == i).map(|p| p.n).sum()
    }
    /// Состояние всех вещей, у которых оно есть.
    pub fn things(&self) -> impl Iterator<Item = &Thing> {
        self.cells.iter().flatten().flat_map(|p| &p.things)
    }
    /// По одной ячейке на каждый вид вещей: надевают только первую такую вещь.
    fn kinds(&self) -> impl Iterator<Item = Item> {
        self.piles().filter(|(c, p)| !self.cells[..*c].iter().flatten().any(|q| q.item == p.item)).map(|x| x.1.item)
    }

    /// Вес всего, что на игроке, в килограммах.
    pub fn kg(&self, r: &Rules) -> f32 {
        self.cells.iter().flatten().map(|p| r.item(p.item).kg * p.n as f32).sum()
    }
    /// Самое объёмное оружие нижнего ряда висит на плече и места в сумке не занимает.
    fn slung(&self, r: &Rules) -> f32 {
        self.cells[..ROW.min(self.cells.len())].iter().flatten().filter(|p| p.item.arm()).map(|p| r.item(p.item).l).fold(0.0, f32::max)
    }
    /// Занятый объём в литрах. Надетое (первый рюкзак, куртка) и оружие на плече места в сумке не занимают.
    pub fn litres(&self, r: &Rules) -> f32 {
        let all: f32 = self.cells.iter().flatten().map(|p| r.item(p.item).l * p.n as f32).sum();
        let worn: f32 = self.kinds().map(|i| r.item(i)).filter(|s| s.room > 0.0 || s.warm > 0.0).map(|s| s.l).sum();
        (all - worn - self.slung(r)).max(0.0)
    }
    /// Сколько литров помещается: карманы и надетые сумки.
    pub fn room(&self, r: &Rules) -> f32 {
        r.needs.load.pockets + self.kinds().map(|i| r.item(i).room).sum::<f32>()
    }
    /// Сколько штук ещё влезет.
    pub fn fits(&self, i: Item, r: &Rules) -> u32 {
        let s = r.item(i);
        if s.l <= 0.0 {
            return u32::MAX;
        }
        let free = self.room(r) - self.litres(r);
        // Первую сумку и первую куртку надевают, место для них не нужно. Оружие, для которого есть место в ряду,
        // вешают на плечо вместо того, что меньше.
        let (worn, first) = if (s.room > 0.0 || s.warm > 0.0) && self.has(i) == 0 {
            (true, -s.room)
        } else if i.arm() && self.cells[..ROW].contains(&None) {
            (true, s.l.min(self.slung(r)))
        } else {
            (false, 0.0)
        };
        let count = |free: f32| (free / s.l + 1e-3).max(0.0) as u32;
        if !worn {
            count(free)
        } else if free + 1e-3 < first {
            0
        } else {
            1 + count(free - first)
        }
    }
    /// Перегруз: 0 — налегке, 1 — предел.
    pub fn over(&self, r: &Rules) -> f32 {
        let l = &r.needs.load;
        ((self.kg(r) - l.easy) / (l.max - l.easy)).clamp(0.0, 1.0)
    }
    /// Тепло одежды, градусы.
    pub fn warm(&self, r: &Rules) -> f32 {
        self.kinds().map(|i| r.item(i).warm).sum()
    }

    /// После любой перемены в ячейках: в руках то оружие, что лежит в выбранной.
    fn settle(&mut self) {
        while self.cells.len() > ROW && self.cells.last() == Some(&None) {
            self.cells.pop();
        }
        self.weapon = self.held().map(|p| p.item).filter(|i| i.arm());
    }
    /// Всё своё заменить этим: так приходят ячейки по сети.
    pub fn refill(&mut self, cells: Vec<Option<Pile>>, hand: u8) {
        self.cells = cells;
        if self.cells.len() < ROW {
            self.cells.resize(ROW, None);
        }
        self.hand = hand.min(ROW as u8 - 1);
        self.settle();
    }
    /// Вывернуть карманы.
    pub fn strip(&mut self) {
        self.refill(vec![], 0);
    }

    /// Положить вещи: к таким же, иначе в свободную ячейку. Оружие ложится в нижний ряд, пока там есть место,
    /// остальное в сумку.
    pub fn put(&mut self, i: Item, n: u32, thing: Option<Thing>) {
        let (mut left, mut thing) = (n, thing.or(i.arm().then(|| Thing::new(i))));
        while left > 0 {
            let c = self.cells.iter().position(|p| p.as_ref().is_some_and(|p| p.item == i && p.n < i.stack())).unwrap_or_else(|| self.spot(i));
            let p = self.cells[c].get_or_insert_with(|| Pile { item: i, n: 0, things: vec![] });
            let k = if thing.is_some() { 1 } else { left.min(i.stack() - p.n) };
            p.n += k;
            p.things.extend(thing);
            left -= k;
            thing = thing.filter(|_| i.arm()).map(|_| Thing::new(i));
        }
        self.settle();
    }
    /// Свободная ячейка для такой вещи.
    fn spot(&mut self, i: Item) -> usize {
        let hand = Some(self.hand as usize);
        let row = || (0..ROW).find(|c| self.cells[*c].is_none());
        if let Some(c) = hand.filter(|c| self.cells[*c].is_none()).or_else(row).filter(|_| i.arm()) {
            return c;
        }
        let c = (ROW..self.cells.len()).find(|c| self.cells[*c].is_none()).unwrap_or(self.cells.len());
        self.cells.resize(self.cells.len().max(c + 1), None);
        c
    }
    /// Какую из одинаковых вещей возьмут следующей: ячейка и место в ней. Из выбранной ячейки раньше, чем из прочих,
    /// но оружие в руках последним. У еды первой идёт та, что испортится раньше, но ещё годна; у прочего самая изношенная.
    fn pick(&self, i: Item, time: f32) -> Option<(usize, usize)> {
        let hand = self.hand as usize;
        if !i.arm() && let Some(p) = self.held().filter(|p| p.item == i) {
            return Some((hand, p.worst(time)));
        }
        self.piles()
            .rev()
            .filter(|(_, p)| p.item == i)
            .map(|(c, p)| (c, p.worst(time)))
            .min_by(|&(a, x), &(b, y)| {
                let (p, q) = (self.pile(a).and_then(|p| p.things.get(x)), self.pile(b).and_then(|p| p.things.get(y)));
                (a == hand).cmp(&(b == hand)).then(p.zip(q).map_or(std::cmp::Ordering::Equal, |(p, q)| p.worse(q, time)))
            })
    }
    /// Из какой ячейки её возьмут.
    pub fn source(&self, i: Item, time: f32) -> Option<usize> {
        self.pick(i, time).map(|x| x.0)
    }
    /// Что полетит при броске: то, что в руках, иначе первое метательное с начала ряда.
    pub fn toss(&self, r: &Rules) -> Option<Item> {
        let fly = |p: &Pile| r.bombs.throws.contains_key(&p.item).then_some(p.item);
        self.held().and_then(fly).or_else(|| self.piles().find_map(|x| fly(x.1)))
    }
    /// Куда вещь из этой ячейки перейдёт одним нажатием: из сумки в ряд, из ряда в сумку. К таким же, на свободное место,
    /// а когда ряд полон, вместо того, что в руках.
    pub fn across(&self, c: usize) -> Option<usize> {
        let i = self.pile(c)?.item;
        let (from, to) = if c < ROW { (ROW, self.cells.len()) } else { (0, ROW) };
        let same = (from..to).find(|c| self.pile(*c).is_some_and(|p| p.item == i && p.n < i.stack()));
        let free = || (from..to).find(|c| self.pile(*c).is_none());
        same.or_else(free).or(Some(if c < ROW { to } else { self.hand as usize }))
    }
    pub fn next(&self, i: Item, time: f32) -> Option<&Thing> {
        let (c, k) = self.pick(i, time)?;
        self.pile(c)?.things.get(k)
    }
    /// Штука из этой ячейки, которую возьмут первой.
    pub fn first(&self, c: usize, time: f32) -> Option<&Thing> {
        let p = self.pile(c)?;
        p.things.get(p.worst(time))
    }
    pub(crate) fn next_mut(&mut self, i: Item, time: f32) -> Option<&mut Thing> {
        let (c, k) = self.pick(i, time)?;
        self.cells[c].as_mut()?.things.get_mut(k)
    }
    /// Забрать одну штуку.
    pub fn take(&mut self, i: Item, time: f32) -> Option<Option<Thing>> {
        let (c, k) = self.pick(i, time)?;
        Some(self.pull(c, k))
    }
    /// Забрать одну штуку из этой ячейки, если в ней лежит именно это.
    pub fn take_from(&mut self, c: usize, i: Item, time: f32) -> Option<Option<Thing>> {
        let k = self.pile(c).filter(|p| p.item == i)?.worst(time);
        Some(self.pull(c, k))
    }
    pub(crate) fn take_any(&mut self, i: Item, from: Option<u8>, time: f32) -> Option<Option<Thing>> {
        match from {
            Some(c) => self.take_from(c as usize, i, time),
            None => self.take(i, time),
        }
    }
    fn pull(&mut self, c: usize, k: usize) -> Option<Thing> {
        let p = self.cells[c].as_mut()?;
        p.n -= 1;
        let t = (k < p.things.len()).then(|| p.things.remove(k));
        if p.n == 0 {
            self.cells[c] = None;
        }
        self.settle();
        t
    }

    /// Взяться за ячейку нижнего ряда. Начатое руками при этом бросают.
    pub fn select(&mut self, c: usize) {
        if c >= ROW || c == self.hand as usize {
            return;
        }
        self.hand = c as u8;
        self.settle();
        self.regrip(true);
    }
    /// В руках теперь другое.
    fn regrip(&mut self, all: bool) {
        if self.act.is_some_and(|a| a.job == Job::Reload || all && matches!(a.job, Job::Use(_) | Job::Place(_))) {
            self.act = None;
        }
        self.blow = None;
        (self.draw, self.sight) = (0.0, 0.0);
        self.swing = self.swing.max(0.35);
    }
    /// Взять такую вещь в руки, где бы она ни лежала: из ряда, иначе из сумки в свободную ячейку ряда или вместо того,
    /// что в руках. Из нескольких стволов берут заряженный.
    pub fn wield(&mut self, i: Item, from: Option<usize>) {
        if from.is_none() && self.held().is_some_and(|p| p.item == i) {
            return;
        }
        let is = |c: &usize| self.pile(*c).is_some_and(|p| p.item == i);
        let best = || self.piles().filter(|(_, p)| p.item == i).min_by_key(|(c, p)| (p.things.iter().all(|t| t.load == 0), *c)).map(|x| x.0);
        let Some(c) = from.map_or_else(best, |c| Some(c).filter(is)) else { return };
        if c < ROW {
            return self.select(c);
        }
        let to = (0..ROW).find(|c| self.cells[*c].is_none()).unwrap_or(self.hand as usize);
        self.cells.swap(c, to);
        self.hand = to as u8;
        self.settle();
        self.regrip(true);
    }
    /// Переложить n штук из ячейки в ячейку. Такие же складываются вместе, разные меняются местами. Если после этого сумка
    /// переполнится, всё остаётся как было, и ответ — ложь.
    pub fn shift(&mut self, r: &Rules, from: usize, to: usize, n: u32) -> bool {
        let Some(a) = self.pile(from).filter(|_| from != to && to < CELLS && n > 0).cloned() else { return true };
        let (was, litres) = (self.cells.clone(), self.litres(r));
        self.cells.resize(self.cells.len().max(to + 1), None);
        let n = n.min(a.n);
        let free = self.pile(to).map_or(a.item.stack(), |b| if b.item == a.item { a.item.stack() - b.n } else { 0 });
        if free > 0 {
            let n = n.min(free);
            let src = self.cells[from].as_mut().expect("ячейка занята");
            src.n -= n;
            let moved: Vec<Thing> = src.things.drain(..(n as usize).min(src.things.len())).collect();
            if src.n == 0 {
                self.cells[from] = None;
            }
            let dst = self.cells[to].get_or_insert_with(|| Pile { item: a.item, n: 0, things: vec![] });
            dst.n += n;
            dst.things.extend(moved);
        } else if n == a.n {
            self.cells.swap(from, to);
        } else {
            self.cells = was;
            return true;
        }
        let now = self.litres(r);
        if now > litres + 1e-3 && now > self.room(r) + 1e-3 {
            self.cells = was;
            return false;
        }
        self.settle();
        if [from, to].contains(&(self.hand as usize)) {
            self.regrip(false);
        }
        true
    }
    /// Что человек делает со своими ячейками в этот шаг. Клиент предсказывает это тем же кодом.
    pub(crate) fn sort(&mut self, r: &Rules, i: &Input) -> bool {
        let done = i.shift.is_none_or(|(a, b, n)| self.shift(r, a as usize, b as usize, n));
        if let Some(c) = i.slot {
            self.select(c as usize);
        }
        done
    }
}
impl Pile {
    /// Место самой изношенной или самой несвежей штуки. Испорченная идёт последней.
    fn worst(&self, time: f32) -> usize {
        (0..self.things.len()).min_by(|&a, &b| self.things[a].worse(&self.things[b], time)).unwrap_or(0)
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
        self.gained(k, i, n).0
    }
    /// То же и состояние последней полученной штуки.
    pub(crate) fn gained(&mut self, k: usize, i: Item, n: u32) -> (u32, Option<Thing>) {
        let got = n.min(self.players[k].fits(i, &self.rules));
        let mut last = None;
        for _ in 0..got {
            last = found(i, &self.rules, &mut self.rng);
            self.players[k].put(i, 1, last);
        }
        (n - got, last)
    }

    /// Положить на землю рядом. Из названной ячейки или откуда найдётся.
    pub(crate) fn drop_item(&mut self, k: usize, i: Item, n: u32, from: Option<u8>) {
        let (p, yaw) = (self.players[k].p, self.players[k].yaw);
        let (s, c) = world::math::sin_cos(yaw);
        let to = [p[0] - s * 0.8, p[1], p[2] - c * 0.8];
        let p = if self.c.w.get(world::cell([to[0], to[1] + 0.1, to[2]])).solid() { p } else { to };
        let mut plain = 0;
        for _ in 0..n {
            match self.players[k].take_any(i, from, self.time) {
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
        let me = &mut self.players[k];
        let p = me.p;
        for pile in me.cells.iter_mut().filter_map(Option::take) {
            if pile.things.is_empty() {
                self.drops.push(Drop { p, item: pile.item, n: pile.n, thing: None });
            }
            self.drops.extend(pile.things.into_iter().map(|t| Drop { p, item: pile.item, n: 1, thing: Some(t) }));
        }
        me.settle();
    }

    /// Вещь на земле, на которую смотрит игрок.
    pub fn looking_at_drop(&self, k: usize) -> Option<usize> {
        let me = &self.players[k];
        let (o, d) = (me.eye(), me.dir());
        let wall = self.c.w.ray(o, d, 3.0, |b| b.solid() && !b.leafy()).map_or(3.0, |r| r.2) + 0.6;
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
            self.note_found(k, d.item, world::cell(d.p));
        }
        self.fx.push((world::Fx::Loot, d.p));
        let name = self.label(d.item, d.thing.as_ref());
        self.say(k, if got > 1 { format!("Взяли: {name}, {got}") } else { format!("Взяли: {name}") });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Список оружия и размеры стопок в коде не расходятся с данными.
    #[test]
    fn stacks_follow_the_rules() {
        let r = Rules::standard();
        for i in crate::ALL_ITEMS {
            assert_eq!(i.arm(), r.weapon(i).is_some(), "{i:?}");
            assert!(!r.tracked(i) || i.stack() <= 20, "{i:?}: стопка со своим состоянием не влезет в сообщение");
        }
    }

    #[test]
    fn names_are_put_in_the_accusative() {
        for (name, want) in [("аптечка", "аптечку"), ("газовая горелка", "газовую горелку"), ("дачная сигнализация", "дачную сигнализацию"), ("канистра бензина", "канистру бензина"), ("бутылка с зажигательной смесью", "бутылку с зажигательной смесью"), ("дробь 12 калибра", "дробь 12 калибра"), ("охотничье ружьё", "охотничье ружьё"), ("болты для арбалета", "болты для арбалета"), ("колбаса (испорчено)", "колбасу (испорчено)")] {
            assert_eq!(whom(name), want);
        }
    }
}
