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
        return if p.weapon == Some(i) { None } else { is("Взять в руки", true) };
    }
    if r.rounds[i as usize].is_some() {
        let fits = p.weapon.and_then(|w| r.weapon(w)).is_some_and(|w| w.mag > 0 && w.ammo.contains(&i));
        return is("Зарядить", fits);
    }
    if r.bombs.throws.contains_key(&i) {
        return if p.toss == i { None } else { is("Бросать это", true) };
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
            let bad = p.pick_thing(i, time).is_some_and(|k| p.things[k].rotten(time));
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
        Bandage => "Останавливает кровь из раны, закрывает ожог.",
        Medkit => "Закрывает три раны, снимает боль и прибавляет здоровья.",
        Bottle => "Разобьётся со звоном, улей пойдёт на звук. В неё набирают воду, на улице её наполнит дождь.",
        Boards => "Одной хватает на слой. Дверь и окно держат до трёх слоёв.",
        Knife => "Быстрый и тихий. Со спины почти всегда убивает с одного удара.",
        Machete => "Достаёт дальше ножа, бьёт сильнее.",
        Bat => "Попасть ей легче, чем топором, но со спины убивает редко.",
        Crowbar => "Почти не ломается. Отжимает деревянные двери, но шумно. Железную не возьмёт.",
        Axe => "Сильный удар. С грохотом выламывает деревянные двери и дощатые стены.",
        Sledge => "Валит с одного-двух ударов и быстро утомляет. Выбивает двери и перегородки между комнатами.",
        SportBow => "Почти бесшумный. Держите кнопку, чтобы натянуть, отпустите, чтобы выстрелить.",
        CompoundBow => "Бьёт дальше и сильнее спортивного, натягивать дольше.",
        Crossbow => "Точный и тихий. Один болт, долгая перезарядка.",
        Arrow => "Для луков. Целые стрелы можно подобрать.",
        Bolt => "Для арбалета. Целые болты можно подобрать.",
        Pistol => "Восемь патронов. Можно надеть глушитель.",
        Pistol45 => "Семь патронов, бьёт сильнее 9 мм. Можно надеть глушитель.",
        Revolver => "Не даёт осечек. Заряжают по одному патрону.",
        Shotgun => "Два ствола. Дробью хорош вблизи, пулей достаёт дальше.",
        Sawnoff => "Помещается в сумку. Дальше комнаты почти бесполезен.",
        Carbine => "Бьёт точно и издалека. Выстрел слышит весь квартал.",
        Rifle => "Стреляет очередями, пока держат кнопку. Можно надеть глушитель.",
        MachineGun => "Шестьдесят патронов без перезарядки. Очень тяжёлый.",
        Ammo => "Для пистолета 9 мм.",
        Ammo45 => "Для пистолета и револьвера .45.",
        Buck => "Для ружья и обреза. Девять дробин, вблизи не промахнуться.",
        Slug => "Для ружья и обреза. Одна тяжёлая пуля, бьёт дальше дроби.",
        Ammo545 => "Для автомата.",
        Ammo762 => "Для карабина и пулемёта.",
        Silencer => "Выстрел слышно почти втрое ближе, чем без него. Со временем прогорает.",
        Stone => "Бросьте в сторону: улей пойдёт на стук.",
        Firecracker => "Хлопают через три секунды после броска. Улей сбегается на шум.",
        Molotov => "Горит на полу и держит проход. Вас обожжёт тоже.",
        Grenade => "Взрывается через три с половиной секунды. Выносит двери и окна.",
        Tripwire => "Взрывается, когда тело задевает проволоку. Вы её не заденете, но взрыв ранит и вас.",
        Snare => "Хватает тело за ногу и держит. Потом капкан можно забрать.",
        Charge => "Взрывается по кнопке T, не дальше полутора сотен шагов. Вскрывает заваренное и заложенное.",
        Alarm => "Зазвонит через полминуты и уведёт улей на звук.",
        Boombox => "Заиграет через двадцать секунд и полторы минуты будет собирать улей на звук.",
        GasTank => "Взрывается от пули и огня. Отойдите подальше.",
        Siren => "Воет, когда рядом проходит тело. Слышно и вам, и улью.",
        Key => "Ни одна машина в городе уже не заведётся.",
        Battery | Fuel => "Нужны самолёту. Несите на аэродром.",
        Magneto => "Без него мотор самолёта не заведётся. Несите на аэродром.",
        Pick => "Вскрывает замки почти без шума, железную дверь втрое дольше. Иногда ломается.",
        Tape => "Клеят на стекло снаружи и выдавливают его без звона. Моток на четыре окна.",
        Rope => "Спускают с края крыши, по ней лазят вверх и вниз. Потом её можно смотать.",
        Grain => "Самая сытная. Варят на горелке, нужна бутылка воды.",
        Rusk => "Не портятся, но сытности мало.",
        Bread => "Черствеет и плесневеет за пару дней.",
        Sausage => "Сытнее хлеба, портится быстрее.",
        RawWater => "Из реки или дождевая. Сырой можно отравиться: вскипятите или бросьте таблетку.",
        Burner => "Кипятит сырую воду и варит крупу.",
        Tablets => "Одна на бутылку сырой воды. Горелка не нужна.",
        Tourniquet => "Держит кровь несколько минут, пока ищете бинт. Только для руки или ноги.",
        Splint => "Без шины перелом не срастётся.",
        Antibiotic => "Снимает заражение и болезнь. Сильное заражение требует второй дозы.",
        Painkiller => "Рука перестаёт дрожать, хромота проходит. Рану не лечит.",
        Charcoal => "От отравления плохой водой и едой.",
        Jacket => "Греет, и прокусить её труднее. Надетая, места не занимает.",
        SleepBag => "С ним можно выспаться на полу и не замёрзнуть.",
        Backpack | Vest => "",
    };
    let mut t = if s.room > 0.0 { format!("Ещё {:.0} л места. Карманы вмещают {:.0} л.", s.room, l.pockets) } else { text.to_string() };
    // Лечатся и готовят стоя: время решает, начинать ли сейчас.
    if s.medicine() || s.cook || s.uses > 0 && s.secs > 0.0 {
        t += &format!(" Займёт {:.0} с, всё это время стойте.", s.secs);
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
