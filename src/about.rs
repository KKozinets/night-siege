//! Что написано на бирке вещи и что сделает щелчок по ней прямо сейчас.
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
        Part::Head => "голову",
        Part::Chest => "грудь",
        Part::Belly => "живот",
        Part::ArmL => "левую руку",
        Part::ArmR => "правую руку",
        Part::LegL => "левую ногу",
        Part::LegR => "правую ногу",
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
        return is("Взять в руки", true);
    }
    if r.rounds[i as usize].is_some() {
        let fits = p.weapon.and_then(|w| r.weapon(w)).is_some_and(|w| w.mag > 0 && w.ammo.contains(&i));
        return is("Зарядить", fits);
    }
    if r.bombs.throws.contains_key(&i) {
        return is("Взять в руки, чтобы бросить", true).filter(|_| p.held().is_none_or(|h| h.item != i));
    }
    if r.bombs.traps.contains_key(&i) {
        return is("Поставить под ноги", true);
    }
    let water = p.has(Item::RawWater) > 0;
    match i {
        Item::Silencer => is(if p.armed().is_some_and(|t| t.muffler.is_some()) { "Снять глушитель" } else { "Надеть на оружие" }, p.weapon.and_then(|w| r.weapon(w)).is_some_and(|w| w.muffle)),
        Item::Burner => is(if water { "Вскипятить воду" } else { "Вскипятить: нет сырой воды" }, water),
        Item::Tablets => is(if water { "Обеззаразить воду" } else { "Обеззаразить: нет сырой воды" }, water),
        Item::Bandage | Item::Medkit => match wound {
            Some(w) => Some(Deed { text: format!("Перевязать {w}"), ready: true }),
            None => is(if i == Item::Medkit { "Подлечиться" } else { "Перевязать" }, helps),
        },
        Item::Splint => wound.map_or_else(|| is("Наложить шину", false), |w| Some(Deed { text: format!("Наложить шину на {w}"), ready: true })),
        Item::Tourniquet => wound.map_or_else(|| is("Перетянуть", false), |w| Some(Deed { text: format!("Перетянуть {w}"), ready: true })),
        Item::Painkiller => is("Заглушить боль", helps),
        Item::Antibiotic | Item::Charcoal => is("Принять", helps),
        _ if s.secs <= 0.0 => None,
        // Чего не хватает, сказано сразу: по серой кнопке этого не понять.
        _ if s.cook => match (p.has(Item::Burner) > 0, water || p.has(Item::Water) > 0) {
            (true, true) => is("Сварить", true),
            (false, true) => is("Сварить: нет горелки", false),
            (true, false) => is("Сварить: нет воды", false),
            (false, false) => is("Сварить: нет горелки и воды", false),
        },
        _ => {
            let bad = p.next(i, time).is_some_and(|t| t.rotten(time));
            let what = if s.water > s.food { "Выпить" } else { "Съесть" };
            Some(Deed { text: format!("{what}{}", if bad { " испорченное" } else { "" }), ready: true })
        }
    }
}

/// Строка бирки: зачем вещь нужна и чем опасна. Числа берутся из правил партии.
pub fn about(i: Item, r: &Rules) -> String {
    use Item::*;
    let s = r.item(i);
    let l = &r.needs.load;
    let text = match i {
        Can => "Не портятся. Едят холодными.",
        Water => "Чистая. Пустая бутылка останется.",
        Bandage => "Останавливает кровь, закрывает ожог.",
        Medkit => "Закрывает три раны, снимает боль, лечит.",
        Bottle => "Для воды. Если бросить, зомби пойдут на звон.",
        Boards => "Заколотить дверь или окно, до трёх слоёв.",
        Knife => "Быстрый и тихий. Со спины обычно убивает сразу.",
        Machete => "Достаёт дальше ножа, бьёт сильнее.",
        Bat => "Попасть легче, чем топором. Со спины убивает редко.",
        Crowbar => "Отжимает деревянные двери и решётки, шумно.",
        Axe => "Бьёт сильно. Шумно выламывает деревянные двери.",
        Sledge => "Бьёт сильнее всего, но утомляет. Пробивает двери и тонкие стены.",
        SportBow => "Почти бесшумный. Держите кнопку, чтобы натянуть.",
        CompoundBow => "Бьёт дальше и сильнее спортивного, натягивать дольше.",
        Crossbow => "Точный и тихий. Один болт, долгая перезарядка.",
        Arrow => "Для луков. Целые стрелы можно подобрать.",
        Bolt => "Для арбалета. Целые болты можно подобрать.",
        Pistol => "Восемь патронов. Можно надеть глушитель.",
        Pistol45 => "Семь патронов, бьёт сильнее 9 мм. Можно надеть глушитель.",
        Revolver => "Не даёт осечек. Заряжают по одному патрону.",
        Shotgun => "Два ствола. Стреляет дробью и пулями.",
        Sawnoff => "Лёгкий. Годится только вблизи.",
        Carbine => "Точный, бьёт далеко. Очень громкий.",
        Rifle => "Стреляет очередями. Можно надеть глушитель.",
        MachineGun => "Шестьдесят патронов без перезарядки. Очень тяжёлый.",
        Ammo => "Для пистолета 9 мм.",
        Ammo45 => "Для пистолета и револьвера .45.",
        Buck => "Для ружья и обреза. Хороша вблизи.",
        Slug => "Для ружья и обреза. Бьёт дальше дроби.",
        Ammo545 => "Для автомата.",
        Ammo762 => "Для карабина и пулемёта.",
        Silencer => "Глушит выстрел. Со временем прогорает.",
        Stone => "Бросьте, и зомби пойдут на стук.",
        Firecracker => "Хлопают через 3 секунды, зомби сбегаются на шум.",
        Molotov => "Поджигает пол. Вас обожжёт тоже.",
        Grenade => "Взрывается через 3,5 секунды. Выносит двери и окна.",
        Tripwire => "Взрывается, когда её заденет зомби. Вас тоже ранит.",
        Snare => "Держит зомби за ногу. Потом можно забрать.",
        Charge => "Взрывается по кнопке T. Вскрывает заваренные двери и кирпичную кладку.",
        Alarm => "Зазвонит через 30 секунд, зомби пойдут на звук.",
        Boombox => "Заиграет через 20 секунд, зомби пойдут на музыку.",
        GasTank => "Взрывается от пули и огня.",
        Siren => "Воет, когда рядом зомби. Они её тоже слышат.",
        Key => "Не пригодятся: машины не заводятся.",
        Battery | Fuel => "Для самолёта.",
        Magneto => "Для самолёта.",
        Pick => "Тихо вскрывает замки. Иногда ломается.",
        Tape => "Чтобы выдавить стекло без звона. Хватит на четыре окна.",
        Rope => "Спускают с крыши или из окна, по ней можно лазить.",
        Grain => "Самая сытная. Для варки нужны горелка и вода.",
        Rusk => "Не портятся, но сытности мало.",
        Bread => "Портится за пару дней.",
        Sausage => "Сытнее хлеба, портится быстрее.",
        RawWater => "Можно отравиться. Вскипятите или бросьте таблетку.",
        Burner => "Кипятит сырую воду и варит крупу.",
        Tablets => "Одна на бутылку сырой воды.",
        Tourniquet => "На несколько минут останавливает кровь из руки или ноги.",
        Splint => "Без шины перелом не срастётся.",
        Antibiotic => "От заражения и болезни. При сильном заражении нужны две дозы.",
        Painkiller => "Снимает дрожь и хромоту. Раны не лечит.",
        Charcoal => "От отравления.",
        Jacket => "Греет и немного защищает от укусов.",
        SleepBag => "Можно спать на полу.",
        Backpack | Vest => "",
    };
    let mut t = if s.room > 0.0 { format!("Ещё {:.0} л места. Карманы вмещают {:.0} л.", s.room, l.pockets) } else { text.to_string() };
    // Лечатся и готовят стоя: время решает, начинать ли сейчас.
    if s.medicine() || s.cook || s.uses > 0 && s.secs > 0.0 {
        t += &format!(" {:.0} с, стоя на месте.", s.secs);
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
