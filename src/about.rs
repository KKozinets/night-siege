//! Что написано на бирке вещи и что сделает щелчок по ней прямо сейчас.
use lang::t;
use sim::{Hurt, Item, Part, Player, Rules, Wound};

/// Действие по щелчку. `ready` — подействует ли: бесполезное видно, но не выделено.
#[derive(Clone, Debug, PartialEq)]
pub struct Deed {
    pub text: String,
    pub ready: bool,
}

/// Что лечат: винительный падеж.
fn part(p: Part) -> &'static str {
    match p {
        Part::Head => t!("part.head"),
        Part::Chest => t!("part.chest"),
        Part::Belly => t!("part.belly"),
        Part::ArmL => t!("part.arm_l"),
        Part::ArmR => t!("part.arm_r"),
        Part::LegL => t!("part.leg_l"),
        Part::LegR => t!("part.leg_r"),
    }
}

/// Какой ране достанется лекарство. Тот же выбор, что делает партия: сначала кровь, потом самая тяжёлая.
pub fn target<'a>(p: &'a Player, r: &Rules, i: Item) -> Option<&'a Wound> {
    let s = r.item(i);
    let worst = |f: &dyn Fn(&&Wound) -> bool| p.health.wounds.iter().filter(f).max_by(|a, b| a.bleeds().cmp(&b.bleeds()).then(a.size.total_cmp(&b.size)));
    if s.dress > 0 {
        worst(&|w| !w.dressed && s.treats.contains(&w.kind))
    } else if s.tie > 0.0 {
        worst(&|w| w.bleeds() && w.part.limb())
    } else {
        None
    }
}

/// Лекарства для раны, самое подходящее первым.
pub fn cures(w: &Wound) -> &'static [Item] {
    match w.kind {
        _ if w.dressed => &[],
        Hurt::Cut => &[Item::Bandage, Item::Medkit, Item::Tourniquet],
        Hurt::Burn => &[Item::Bandage, Item::Medkit],
        Hurt::Fracture => &[Item::Splint],
        Hurt::Bruise => &[],
    }
}

/// Что сделает щелчок. None — вещь из сумки не используют.
pub fn deed(p: &Player, r: &Rules, i: Item, time: f32, helps: bool) -> Option<Deed> {
    let s = r.item(i);
    let is = |text: &str, ready: bool| Some(Deed { text: text.into(), ready });
    let wound = target(p, r, i).map(|w| part(w.part));
    if r.weapon(i).is_some() {
        return is(t!("deed.wield"), true);
    }
    if r.rounds[i as usize].is_some() {
        let fits = p.weapon.and_then(|w| r.weapon(w)).is_some_and(|w| w.mag > 0 && w.ammo.contains(&i));
        return is(t!("deed.load"), fits);
    }
    if r.bombs.throws.contains_key(&i) {
        return is(t!("deed.pick_throw"), true).filter(|_| p.held().is_none_or(|h| h.item != i));
    }
    if r.bombs.traps.contains_key(&i) {
        return is(t!("deed.place"), true);
    }
    let water = p.has(Item::RawWater) > 0;
    match i {
        Item::Silencer => is(if p.armed().is_some_and(|t| t.muffler.is_some()) { t!("deed.muffler_off") } else { t!("deed.muffler_on") }, p.weapon.and_then(|w| r.weapon(w)).is_some_and(|w| w.muffle)),
        Item::Burner => is(if water { t!("deed.boil") } else { t!("deed.boil_no") }, water),
        Item::Tablets => is(if water { t!("deed.purify") } else { t!("deed.purify_no") }, water),
        Item::Bandage | Item::Medkit => match wound {
            Some(w) => Some(Deed { text: t!("deed.bandage_part", part = w), ready: true }),
            None => is(if i == Item::Medkit { t!("deed.patch_up") } else { t!("deed.bandage") }, helps),
        },
        Item::Splint => wound.map_or_else(|| is(t!("deed.splint"), false), |w| Some(Deed { text: t!("deed.splint_part", part = w), ready: true })),
        Item::Tourniquet => wound.map_or_else(|| is(t!("deed.tie"), false), |w| Some(Deed { text: t!("deed.tie_part", part = w), ready: true })),
        Item::Painkiller => is(t!("deed.numb"), helps),
        Item::Antibiotic | Item::Charcoal => is(t!("deed.take"), helps),
        _ if s.secs <= 0.0 => None,
        // Чего не хватает, сказано сразу: по серой кнопке этого не понять.
        _ if s.cook => match (p.has(Item::Burner) > 0, water || p.has(Item::Water) > 0) {
            (true, true) => is(t!("deed.cook"), true),
            (false, true) => is(t!("deed.cook_no_burner"), false),
            (true, false) => is(t!("deed.cook_no_water"), false),
            (false, false) => is(t!("deed.cook_no_both"), false),
        },
        _ => {
            let bad = p.next(i, time).is_some_and(|t| t.rotten(time));
            let what = if s.water > s.food { t!("deed.drink") } else { t!("deed.eat") };
            Some(Deed { text: if bad { t!("deed.bad", what) } else { what.into() }, ready: true })
        }
    }
}

/// Строка бирки: зачем вещь нужна и чем опасна. Числа берутся из правил партии.
pub fn about(i: Item, r: &Rules) -> String {
    let s = r.item(i);
    let l = &r.needs.load;
    let text = i.about();
    let mut t = if s.room > 0.0 { t!("about.room", room = format_args!("{:.0}", s.room), pockets = format_args!("{:.0}", l.pockets)) } else { text.to_string() };
    // Лечатся и готовят стоя: время решает, начинать ли сейчас.
    if s.medicine() || s.cook || s.uses > 0 && s.secs > 0.0 {
        t += " ";
        t += &t!("about.takes", s = format_args!("{:.0}", s.secs));
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::ALL_ITEMS;

    #[test]
    fn every_item_is_explained() {
        let r = Rules::standard();
        for i in ALL_ITEMS {
            let t = about(i, &r);
            assert!((12..=120).contains(&t.chars().count()) && t.ends_with('.'), "{i:?}: {t}");
        }
    }

    /// Бинт называет ту рану, которую перевяжет партия: сначала кровящую.
    #[test]
    fn deed_says_what_cooking_lacks() {
        let r = Rules::standard();
        let mut p = Player::new([0.0; 3], &r);
        p.put(Item::Grain, 1, None);
        let say = |p: &Player| deed(p, &r, Item::Grain, 0.0, true).map(|d| (d.text, d.ready));
        assert_eq!(say(&p), Some(("Сварить: нет горелки и воды".into(), false)));
        p.put(Item::Water, 1, None);
        assert_eq!(say(&p), Some(("Сварить: нет горелки".into(), false)));
        p.put(Item::Burner, 1, None);
        assert_eq!(say(&p), Some(("Сварить".into(), true)));
    }
    #[test]
    fn deed_names_the_wound() {
        let r = Rules::standard();
        let mut p = Player::new([0.0; 3], &r);
        p.put(Item::Bandage, 1, None);
        assert_eq!(deed(&p, &r, Item::Bandage, 0.0, false), Some(Deed { text: "Перевязать".into(), ready: false }));
        for (part, kind, dressed) in [(Part::Chest, Hurt::Burn, false), (Part::ArmL, Hurt::Cut, false), (Part::LegR, Hurt::Fracture, false)] {
            p.health.wounds.push(Wound { part, kind, size: 0.5, dressed, tied: 0.0 });
        }
        assert_eq!(deed(&p, &r, Item::Bandage, 0.0, true).unwrap().text, "Перевязать левую руку");
        assert_eq!(deed(&p, &r, Item::Splint, 0.0, true).unwrap().text, "Наложить шину на правую ногу");
    }
}
