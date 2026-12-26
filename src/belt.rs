//! Нижний ряд на экране: первые ячейки человека (`sim::ROW`). Что в выбранной, то и в руках. Здесь же слова о том,
//! чем руки заняты сами.
use lang::{low, t};
use sim::{Item, Player, ROW, Rules};

/// Ячеек в нижнем ряду, как цифр на клавиатуре.
pub const QUICK: usize = ROW;

/// Что лежит в ячейке ряда.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Quick {
    pub item: Item,
    pub n: u32,
    /// Лекарство сейчас поможет; остальное всегда готово.
    pub ready: bool,
    pub rotten: bool,
}
impl Quick {
    #[cfg(test)]
    pub fn one(item: Item) -> Self {
        Quick { item, n: 1, ready: true, rotten: false }
    }
}
pub fn row(p: &Player, r: &Rules, time: f32) -> [Option<Quick>; QUICK] {
    std::array::from_fn(|c| {
        let q = p.pile(c)?;
        Some(Quick { item: q.item, n: q.n, ready: !r.item(q.item).medicine() || p.helps(q.item, r), rotten: !q.things.is_empty() && q.things.iter().all(|t| t.rotten(time)) })
    })
}

/// Что сделает кнопка удара с тем, что в руках.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Grip {
    /// Ударит или выстрелит; пустая рука и то, чем не пользуются, бьют кулаком.
    #[default]
    Hit,
    /// Съест, выпьет, применит, поставит.
    Use,
    Throw,
}
pub fn grip(i: Option<Item>, r: &Rules) -> Grip {
    match i {
        Some(i) if r.bombs.throws.contains_key(&i) => Grip::Throw,
        Some(i) if !i.arm() && (r.item(i).secs > 0.0 || r.bombs.traps.contains_key(&i) || i == Item::Rope) => Grip::Use,
        _ => Grip::Hit,
    }
}

/// Соседняя ячейка ряда, по кругу.
pub fn next(c: u8, up: bool) -> u8 {
    (c + if up { QUICK as u8 - 1 } else { 1 }) % QUICK as u8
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
        Water | RawWater => t!("using.water"),
        Can => t!("using.can"),
        Rusk => t!("using.rusk"),
        Bread => t!("using.bread"),
        Sausage => t!("using.sausage"),
        Grain => t!("using.grain"),
        Burner => t!("using.burner"),
        Tablets => t!("using.tablets"),
        Bandage => t!("using.bandage"),
        Medkit => t!("using.medkit"),
        Tourniquet => t!("using.tourniquet"),
        Splint => t!("using.splint"),
        Antibiotic => t!("using.antibiotic"),
        Painkiller => t!("using.painkiller"),
        Charcoal => t!("using.charcoal"),
        _ => return t!("using.place", name = low(r.item(i).name.text())),
    }
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::ALL_ITEMS;

    /// Колесо проходит все ячейки подряд в обе стороны, и пустые тоже.
    #[test]
    fn wheel_goes_through_every_cell() {
        let go = |up: bool| std::iter::successors(Some(0), |c| Some(next(*c, up))).take(QUICK + 1).collect::<Vec<u8>>();
        assert_eq!(go(false), [0, 1, 2, 3, 4, 5, 6, 7, 8, 0]);
        assert_eq!(go(true), [0, 8, 7, 6, 5, 4, 3, 2, 1, 0]);
    }

    #[test]
    fn hands_know_what_to_do() {
        let r = Rules::standard();
        for (i, want) in [(None, Grip::Hit), (Some(Item::Knife), Grip::Hit), (Some(Item::Ammo), Grip::Hit), (Some(Item::Water), Grip::Use), (Some(Item::Bandage), Grip::Use), (Some(Item::Snare), Grip::Use), (Some(Item::Rope), Grip::Use), (Some(Item::Bottle), Grip::Throw), (Some(Item::Grenade), Grip::Throw)] {
            assert_eq!(grip(i, &r), want, "{i:?}");
        }
    }

    /// Для всего, что используют временем, есть слова.
    #[test]
    fn every_use_is_named() {
        let r = Rules::standard();
        for i in ALL_ITEMS.into_iter().filter(|i| r.item(*i).secs > 0.0) {
            assert!(!words(i, &r).starts_with("Ставите"), "{i:?}");
        }
        assert!(doing(sim::Job::Search, 1.0, 2.0, &r).is_none());
        let d = doing(sim::Job::Use(Item::Bandage), 1.5, 6.0, &r).unwrap();
        assert_eq!((d.part, d.left, d.still), (0.25, 4.5, true));
    }
}
