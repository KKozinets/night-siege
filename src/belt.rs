//! Нижний ряд: девять ячеек, вещи из которых берут цифрой, колесом или пальцем.
//!
//! В первые пять кладут что угодно из сумки, найденное оружие встаёт в свободную само. Остальные четыре сами выбирают,
//! чем поесть, попить, лечиться и что бросить, но и в них можно положить своё.
//! Партия о ряде не знает: он у каждого свой и лежит файлом в папке игры вместе с номером города, для которого его собрали.
use sim::{ALL_ITEMS, Item, Player, Rules};
use std::path::PathBuf;

pub const QUICK: usize = 9;
/// Столько первых ячеек пустые, пока в них ничего не положили.
pub const OWN: usize = 5;
pub const EAT: usize = 5;
pub const DRINK: usize = 6;
pub const HEAL: usize = 7;
pub const TOSS: usize = 8;

/// Что в ячейке. Повторное нажатие на бросок берёт следующее, поэтому `press` и `show` бывают разными.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quick {
    pub press: Item,
    pub show: Item,
    pub n: u32,
    /// Оружие: его перебирает колесо.
    pub arm: bool,
    /// Сейчас от неё есть толк: лекарство без раны лежит тусклым.
    pub ready: bool,
}
impl Quick {
    #[cfg(test)]
    pub fn one(i: Item) -> Self {
        Quick { press: i, show: i, n: 1, arm: false, ready: true }
    }
}

/// Куда что положили. Вещь, которая кончилась, помнит своё место, пока его не займут.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Belt {
    pins: [Option<Item>; QUICK],
    /// Оружие, которое убрали из ряда: само оно не вернётся.
    off: Vec<Item>,
    /// Номер города, если ряд надо хранить.
    seed: Option<u64>,
}

/// Есть ли вещи что делать в ряду: ею бьют, её едят, ставят, бросают, заряжают.
pub fn fits(i: Item, r: &Rules) -> bool {
    r.weapon(i).is_some() || r.rounds[i as usize].is_some() || r.bombs.throws.contains_key(&i) || r.bombs.traps.contains_key(&i) || r.item(i).secs > 0.0 || matches!(i, Item::Silencer | Item::Rope)
}

fn file() -> PathBuf {
    save::home().join("row.txt")
}

impl Belt {
    /// Ряд для этого города: такой, каким его оставили.
    pub fn load(seed: Option<u64>) -> Self {
        let old = std::fs::read_to_string(file()).ok().and_then(|t| Self::parse(&t)).filter(|b| b.seed == seed);
        old.unwrap_or(Belt { seed, ..Belt::default() })
    }
    /// Первая строка — город, вторая — ячейки, третья — убранное оружие.
    fn parse(text: &str) -> Option<Self> {
        let item = |s: &str| ALL_ITEMS.into_iter().find(|i| format!("{i:?}") == s);
        let mut lines = text.lines();
        let seed = Some(lines.next()?.trim().parse().ok()?);
        let mut b = Belt { seed, ..Belt::default() };
        for (to, s) in b.pins.iter_mut().zip(lines.next()?.split(',')) {
            *to = item(s.trim());
        }
        // Правленный руками файл не положит одну вещь дважды.
        for k in 1..QUICK {
            if b.pins[..k].contains(&b.pins[k]) {
                b.pins[k] = None;
            }
        }
        b.off = lines.next().unwrap_or_default().split(',').filter_map(|s| item(s.trim())).collect();
        Some(b)
    }
    fn text(&self) -> Option<String> {
        let pins = self.pins.map(|p| p.map_or("-".into(), |i| format!("{i:?}")));
        let off: Vec<_> = self.off.iter().map(|i| format!("{i:?}")).collect();
        Some(format!("{}\n{}\n{}\n", self.seed?, pins.join(","), off.join(",")))
    }
    fn keep(&self) {
        let Some(text) = self.text().filter(|_| !cfg!(test)) else { return };
        if let Err(e) = std::fs::create_dir_all(save::home()).and_then(|()| std::fs::write(file(), text)) {
            bevy::log::warn!("{}: {e}", file().display());
        }
    }

    /// Новое оружие занимает свободную ячейку. Сначала холодное, потом луки, потом огнестрел.
    pub fn settle(&mut self, p: &Player, r: &Rules) {
        let was = self.clone();
        // Пустая сумка бывает и до того, как партия пришла целиком.
        self.off.retain(|i| p.has(*i) > 0 || p.bag.iter().all(|n| *n == 0));
        let kind = |i: &Item| r.weapon(*i).map_or(0, |w| if w.melee() { 0 } else if w.gun() { 2 } else { 1 });
        let mut new: Vec<Item> = ALL_ITEMS.into_iter().filter(|i| p.has(*i) > 0 && r.weapon(*i).is_some() && !self.pins.contains(&Some(*i)) && !self.off.contains(i)).collect();
        new.sort_by_key(kind);
        for i in new {
            let Some(k) = self.free(p) else { break };
            self.pins[k] = Some(i);
        }
        if *self != was {
            self.keep();
        }
    }
    /// Пустая ячейка, а если таких нет, та, вещь из которой кончилась.
    fn free(&self, p: &Player) -> Option<usize> {
        let own = &self.pins[..OWN];
        own.iter().position(|i| i.is_none()).or_else(|| own.iter().position(|i| i.is_some_and(|i| p.has(i) == 0)))
    }
    pub fn holds(&self, i: Item) -> Option<usize> {
        self.pins.iter().position(|p| *p == Some(i))
    }
    /// Положить в ячейку. Вещь, которая уже в ряду, меняется с той местами, а иначе та переходит в пустую или уходит в сумку.
    pub fn put(&mut self, k: usize, i: Item) {
        let was = self.pins[k].replace(i);
        let from = self.pins.iter().enumerate().position(|(n, p)| n != k && *p == Some(i));
        match from.or_else(|| self.pins[..OWN].iter().position(|p| p.is_none()).filter(|_| k < OWN)) {
            Some(n) => self.pins[n] = was,
            None => self.off.extend(was),
        }
        self.off.retain(|o| *o != i);
        self.keep();
    }
    /// Положить в свободную, а если свободных нет, в последнюю из своих.
    pub fn add(&mut self, i: Item, p: &Player) {
        if self.holds(i).is_none() {
            self.put(self.free(p).unwrap_or(OWN - 1), i);
        }
    }
    /// Убрать из ряда. В сумке вещь остаётся.
    pub fn clear(&mut self, k: usize) {
        self.off.extend(self.pins[k].take());
        self.keep();
    }

    /// Что сейчас в ячейках. Еда — та, что испортится раньше, лекарство — то, что сейчас поможет.
    pub fn show(&self, p: &Player, r: &Rules, time: f32, helps: impl Fn(Item) -> bool) -> [Option<Quick>; QUICK] {
        use Item::*;
        let own = |i: &Item| p.has(*i) > 0;
        let one = |i: Item| Quick { press: i, show: i, n: p.has(i), arm: r.weapon(i).is_some(), ready: !r.item(i).medicine() || helps(i) };
        let fresh = |i: &Item| own(i) && p.pick_thing(*i, time).is_none_or(|k| !p.things[k].rotten(time));
        let cure = [Tourniquet, Bandage, Splint, Antibiotic, Charcoal, Medkit, Painkiller];
        std::array::from_fn(|k| {
            if let Some(i) = self.pins[k].filter(own) {
                return Some(one(i));
            }
            match k {
                EAT => [Bread, Sausage, Can, Rusk].into_iter().find(fresh).map(one),
                DRINK => Some(Water).filter(own).map(one),
                HEAL => cure.into_iter().filter(own).find(|i| helps(*i)).or_else(|| [Bandage, Medkit].into_iter().chain(cure).find(own)).map(one),
                TOSS => {
                    let mine: Vec<Item> = ALL_ITEMS.into_iter().filter(|i| own(i) && r.bombs.throws.contains_key(i)).collect();
                    let show = crate::session::toss(p, r)?;
                    let at = mine.iter().position(|i| *i == show)?;
                    Some(Quick { press: mine[(at + 1) % mine.len()], ..one(show) })
                }
                _ => None,
            }
        })
    }
}

/// Следующее оружие ряда после того, что в руках. Чего в ряду нет, с того начинают сначала.
pub fn next(all: &[Option<Quick>], held: Option<Item>, up: bool) -> Option<Item> {
    let arms: Vec<Item> = all.iter().flatten().filter(|q| q.arm).map(|q| q.show).collect();
    let n = arms.len();
    let to = match held.and_then(|h| arms.iter().position(|i| *i == h)) {
        None => 0,
        Some(k) => (k + if up { n - 1 } else { 1 }) % n,
    };
    arms.get(to).copied()
}

/// Чем человек занят сам, без кнопки: ест, пьёт, перевязывается, ставит ловушку.
#[derive(Clone, Debug, PartialEq)]
pub struct Doing {
    pub item: Item,
    pub text: String,
    /// Собьётся, если пойти.
    pub still: bool,
    /// Доля сделанного и сколько ещё секунд.
    pub part: f32,
    pub left: f32,
}
pub fn doing(job: sim::Job, done: f32, need: f32, r: &Rules) -> Option<Doing> {
    let (sim::Job::Use(item) | sim::Job::Place(item)) = job else { return None };
    let need = need.max(0.01);
    Some(Doing { item, text: words(item, r), still: !job.mobile(r), part: (done / need).clamp(0.0, 1.0), left: (need - done).max(0.0) })
}
fn words(i: Item, r: &Rules) -> String {
    use Item::*;
    match i {
        Water | RawWater => "Пьёте воду",
        Can => "Едите консервы",
        Rusk => "Едите сухари",
        Bread => "Едите хлеб",
        Sausage => "Едите колбасу",
        Grain => "Варите крупу",
        Burner => "Кипятите воду",
        Tablets => "Обеззараживаете воду",
        Bandage => "Накладываете бинт",
        Medkit => "Лечитесь аптечкой",
        Tourniquet => "Затягиваете жгут",
        Splint => "Накладываете шину",
        Antibiotic => "Принимаете антибиотик",
        Painkiller => "Принимаете обезболивающее",
        Charcoal => "Принимаете уголь",
        _ => return format!("Ставите: {}", r.item(i).name.to_lowercase()),
    }
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::melee;
    use sim::Thing;

    fn man() -> (Player, Rules) {
        let r = Rules::standard();
        (Player::new([0.0; 3], &r), r)
    }
    fn give(p: &mut Player, all: &[Item]) {
        for i in all {
            p.put(*i, 1, Some(Thing::new(*i)));
        }
    }
    fn shown(b: &Belt, p: &Player, r: &Rules) -> [Option<Item>; QUICK] {
        b.show(p, r, 0.0, |_| false).map(|q| q.map(|q| q.show))
    }

    /// Несколько стволов встают в ряд сами, и колесо проходит их все в обе стороны.
    #[test]
    fn wheel_goes_through_every_gun() {
        let (mut p, r) = man();
        let mut b = Belt::default();
        give(&mut p, &[Item::Rifle, Item::Pistol, Item::Knife, Item::Carbine]);
        b.settle(&p, &r);
        assert!(melee(shown(&b, &p, &r)[0].unwrap()));
        let mut seen = vec![];
        for up in [false, false, false, false, true] {
            p.weapon = next(&b.show(&p, &r, 0.0, |_| false), p.weapon, up);
            seen.push(p.weapon.unwrap());
        }
        assert_eq!(seen, [Item::Knife, Item::Pistol, Item::Carbine, Item::Rifle, Item::Carbine]);
        assert_eq!(next(&[None; QUICK], Some(Item::Knife), true), None);
    }

    /// Вещь ложится туда, куда её положили, занятая ячейка меняется местами.
    #[test]
    fn things_lie_where_they_are_put() {
        let (mut p, r) = man();
        let mut b = Belt::default();
        give(&mut p, &[Item::Knife, Item::Pistol, Item::Rifle, Item::Grenade]);
        b.settle(&p, &r);
        b.put(0, Item::Rifle);
        b.put(4, Item::Grenade);
        assert_eq!(shown(&b, &p, &r)[..OWN], [Some(Item::Rifle), Some(Item::Pistol), Some(Item::Knife), None, Some(Item::Grenade)]);
        // Пустая ячейка просто принимает вещь, прежняя освобождается.
        b.put(3, Item::Rifle);
        assert_eq!(shown(&b, &p, &r)[..OWN], [None, Some(Item::Pistol), Some(Item::Knife), Some(Item::Rifle), Some(Item::Grenade)]);
    }

    /// Новая вещь на занятом месте сдвигает прежнюю в пустую ячейку, а когда пустых нет — в сумку, и сама та не вернётся.
    #[test]
    fn newcomer_moves_the_old_one() {
        let (mut p, r) = man();
        let mut b = Belt::default();
        give(&mut p, &[Item::Knife, Item::Pistol, Item::Rifle, Item::Shotgun, Item::Medkit, Item::Grenade]);
        b.settle(&p, &r);
        b.put(0, Item::Medkit);
        assert_eq!((b.holds(Item::Medkit), b.holds(Item::Knife)), (Some(0), Some(4)));
        b.put(4, Item::Grenade);
        b.clear(0);
        b.settle(&p, &r);
        assert_eq!((b.pins[0], b.holds(Item::Knife)), (None, None));
    }

    /// Убранное оружие само не возвращается, а найденное заново встаёт в ряд.
    #[test]
    fn removed_stays_removed() {
        let (mut p, r) = man();
        let mut b = Belt::default();
        give(&mut p, &[Item::Knife, Item::Pistol]);
        b.settle(&p, &r);
        b.clear(1);
        b.settle(&p, &r);
        assert_eq!(shown(&b, &p, &r)[..2], [Some(Item::Knife), None]);
        p.take(Item::Pistol, 0.0);
        b.settle(&p, &r);
        give(&mut p, &[Item::Pistol]);
        b.settle(&p, &r);
        assert_eq!(shown(&b, &p, &r)[1], Some(Item::Pistol));
    }

    /// Кончившаяся вещь помнит место, но уступает его, когда других нет.
    #[test]
    fn empty_place_waits() {
        let (mut p, r) = man();
        let mut b = Belt::default();
        give(&mut p, &[Item::Medkit, Item::Knife, Item::Axe, Item::Bat]);
        b.put(1, Item::Medkit);
        b.settle(&p, &r);
        p.take(Item::Medkit, 0.0);
        give(&mut p, &[Item::Pistol]);
        b.settle(&p, &r);
        assert_eq!((b.holds(Item::Pistol), b.holds(Item::Medkit)), (Some(4), Some(1)));
        give(&mut p, &[Item::Rifle, Item::Shotgun]);
        b.settle(&p, &r);
        assert!(b.pins[1].is_some_and(|i| i != Item::Medkit) && b.pins[..OWN].iter().all(|i| i.is_some_and(|i| p.has(i) > 0)));
    }

    /// Еда не берёт испорченное. Лекарство без раны видно, но тусклое. Своё в ячейке важнее выбранного самой.
    #[test]
    fn smart_places() {
        let (mut p, r) = man();
        let mut b = Belt::default();
        p.put(Item::Bread, 1, Some(Thing { until: 5.0, ..Thing::new(Item::Bread) }));
        p.put(Item::Can, 2, None);
        p.put(Item::Bandage, 1, None);
        let at = |b: &Belt, t: f32, h: bool| b.show(&p, &r, t, |_| h).map(|q| q.map(|q| (q.press, q.n, q.ready)));
        assert_eq!(at(&b, 1.0, false)[OWN..], [Some((Item::Bread, 1, true)), None, Some((Item::Bandage, 1, false)), None]);
        assert_eq!(at(&b, 9.0, true)[OWN..], [Some((Item::Can, 2, true)), None, Some((Item::Bandage, 1, true)), None]);
        b.put(EAT, Item::Can);
        assert_eq!(at(&b, 1.0, true)[EAT], Some((Item::Can, 2, true)));
        b.clear(EAT);
        assert_eq!(at(&b, 1.0, true)[EAT], Some((Item::Bread, 1, true)));
    }

    #[test]
    fn file_keeps_the_row() {
        let mut b = Belt { seed: Some(7), ..Belt::default() };
        b.put(0, Item::Rifle);
        b.put(6, Item::Medkit);
        b.put(2, Item::Knife);
        b.clear(2);
        assert_eq!(Belt::parse(&b.text().unwrap()), Some(b));
        let odd = Belt::parse("3\nRifle,Rifle,Sword,-").unwrap();
        assert_eq!(odd.pins, [Some(Item::Rifle), None, None, None, None, None, None, None, None]);
        assert_eq!((Belt::parse(""), Belt::default().text()), (None, None));
    }

    /// Для всего, что используют временем, есть слова.
    #[test]
    fn every_use_is_named() {
        let r = Rules::standard();
        for i in ALL_ITEMS.into_iter().filter(|i| r.item(*i).secs > 0.0) {
            assert!(!words(i, &r).starts_with("Ставите") && fits(i, &r), "{i:?}");
        }
        assert!(!fits(Item::Backpack, &r) && !fits(Item::Boards, &r));
        assert!(doing(sim::Job::Search, 1.0, 2.0, &r).is_none());
        let d = doing(sim::Job::Use(Item::Bandage), 1.5, 6.0, &r).unwrap();
        assert_eq!((d.part, d.left, d.still), (0.25, 4.5, true));
    }
}
