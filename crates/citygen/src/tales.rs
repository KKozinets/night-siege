//! Записки горожан. У каждого рода историй своя стопка текстов, и в одном городе ни один текст не повторяется:
//! кому текста не хватило, тот записки не оставил.
//!
//! Сами тексты и правила для них (Q-10) лежат в lang/ru/notes.txt.
use lang::{List, list};
use world::{Cell, Rng};

/// Род истории: о чём записка и что стоит в этом месте.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Tale {
    /// Ящик в подвале жилого дома. Туда ведут лестница и вход со двора.
    Cellar,
    /// Палатка, ящик и свеча на плоской крыше.
    Roof,
    /// Выгоревший этаж: железный шкаф уцелел, в полу дыра.
    Fire,
    /// Заколоченная квартира с двумя ящиками.
    Flat,
    /// То же в доме на одну семью, дверь не заколочена.
    House,
    /// Гнездо на этаже жилого дома, там же два ящика.
    Nest,
    /// Гнездо в школе, больнице, театре.
    Ward,
    /// Грядки на полу, ящик и полка с припасами.
    Garden,
    /// Пять свечей и ящик с лекарствами у тех, кто мажется слизью.
    Cult,
    /// Люк в полу деревенского дома, под ним погреб с ящиком.
    Hatch,
    /// Такой же люк в церкви, кинотеатре, водонапорной башне.
    Vault,
    /// И в магазине, на рынке, на заправке.
    Store,
    /// Сухой колодец у дома, внизу камера с ящиком.
    Well,
    /// Два железных шкафа охотника.
    Hunter,
    /// Койки, свечи и два ящика на верхнем этаже школы или больницы.
    Shelter,
    /// Железные шкафы полиции, перенесённые на другой этаж.
    Armory,
    /// Что врачи поняли про улей.
    Doctor,
    /// Два ящика с инструментом и железный шкаф с деталями.
    Workshop,
    // Дальше истории из `clues`.
    /// Квартира, где лечили соседей: две койки, аптечка, ящик.
    Nurse,
    /// Квартира, куда один человек снёс добро со всего дома.
    Thief,
    /// Комната, заколоченная изнутри квартиры: тот, кто в ней, остался там.
    Sealed,
    /// Радист слышал госпиталь. Место — госпиталь, адрес — дом возле него.
    RadioCamp,
    /// Радист слышал пост на улице или у моста.
    RadioPost,
    /// Переехали в квартиру другого дома: адрес, квартира и этаж нового места.
    Moved,
    /// Уехали в деревню или на дачу за город.
    Dacha,
    /// Машина у дома, в багажнике собранные вещи.
    Trunk,
    /// Могила во дворе, рядом ящик.
    Grave,
    /// Накрытый стол: последний общий ужин.
    Feast,
    /// Из окна видно дом с гнездом: его адрес и этаж.
    Watch,
    /// Товар вывезли из магазина в гараж.
    Depot,
    /// Пролом между квартирами одного этажа.
    Breach,
    /// Пролом в соседний дом: его адрес, этаж.
    Passage,
    /// Доска между крышами.
    Plank,
    /// Один мост рухнул, другой цел: дома возле них.
    Crossing,
    /// Самогонщик в частном доме.
    Still,
    /// Детей увели из школы в библиотеку.
    Lesson,
    /// Солдат ушёл с поста в лесную избушку.
    Deserter,
    /// На крыше выложено SOS.
    Signal,
    // Места из `events`: записка на самом месте и письмо в доме неподалёку.
    Post,
    ByPost,
    Cordon,
    ByCordon,
    Barricade,
    ByBarricade,
    Camp,
    ByCamp,
    Ruin,
    ByRuin,
}
const ALL: [Tale; 48] = [
    Tale::Cellar, Tale::Roof, Tale::Fire, Tale::Flat, Tale::House, Tale::Nest, Tale::Ward, Tale::Garden, Tale::Cult, Tale::Hatch, Tale::Vault, Tale::Store, Tale::Well, Tale::Hunter, Tale::Shelter, Tale::Armory, Tale::Doctor, Tale::Workshop,
    Tale::Nurse, Tale::Thief, Tale::Sealed, Tale::RadioCamp, Tale::RadioPost, Tale::Moved, Tale::Dacha, Tale::Trunk, Tale::Grave, Tale::Feast, Tale::Watch, Tale::Depot, Tale::Breach, Tale::Passage, Tale::Plank, Tale::Crossing, Tale::Still, Tale::Lesson, Tale::Deserter, Tale::Signal,
    Tale::Post, Tale::ByPost, Tale::Cordon, Tale::ByCordon, Tale::Barricade, Tale::ByBarricade, Tale::Camp, Tale::ByCamp, Tale::Ruin, Tale::ByRuin,
];

/// Числа для текста: этаж, квартира, день.
#[derive(Clone, Copy, Default, Debug)]
pub(crate) struct Facts {
    pub floor: i32,
    pub flat: u32,
    pub day: i32,
}

/// Что вставить в текст: имя в фигурных скобках и значение.
pub(crate) type Words = Vec<(&'static str, String)>;
/// Листок, на котором ещё писать: где лежит, какого рода история и что в неё вставить.
pub(crate) type Told = Vec<(Cell, Tale, Words)>;
/// След без записки: какая история к нему подходит, из какого дома в какой он ведёт и где он.
pub(crate) type Trace = (Tale, usize, usize, Cell);

impl Facts {
    pub fn words(self) -> Words {
        vec![("floor", self.floor.to_string()), ("flat", self.flat.to_string()), ("day", self.day.to_string())]
    }
}

/// Кому какой текст достался, по порядку `told`; None — записки не будет.
/// Жребий свой, чтобы число текстов не меняло город.
pub(crate) fn deal(seed: u64, told: &Told) -> Vec<Option<String>> {
    let mut r = Rng::new(seed ^ 0x7a1e);
    let mut mix = |n: usize| {
        let mut v: Vec<usize> = (0..n).collect();
        for i in (1..n).rev() {
            v.swap(i, r.range(0, i as i32 + 1) as usize);
        }
        v
    };
    let mut out = vec![None; told.len()];
    for t in ALL {
        let who: Vec<usize> = (0..told.len()).filter(|&k| told[k].1 == t).collect();
        let texts = t.texts();
        // Тасуем и тех, кто пишет: иначе без записок останутся дома в конце списка.
        for (k, n) in mix(who.len()).into_iter().zip(mix(texts.len())) {
            let with: Vec<(&str, &dyn std::fmt::Display)> = told[who[k]].2.iter().map(|(name, v)| (*name, v as _)).collect();
            let text = texts.key(n).fill(&with);
            out[who[k]] = Some(text);
        }
    }
    out
}

impl Tale {
    fn texts(self) -> List {
        match self {
            Tale::Cellar => list!("tale.cellar"),
            Tale::Roof => list!("tale.roof"),
            Tale::Fire => list!("tale.fire"),
            Tale::Flat => list!("tale.flat"),
            Tale::House => list!("tale.house"),
            Tale::Nest => list!("tale.nest"),
            Tale::Ward => list!("tale.ward"),
            Tale::Garden => list!("tale.garden"),
            Tale::Cult => list!("tale.cult"),
            Tale::Hatch => list!("tale.hatch"),
            Tale::Vault => list!("tale.vault"),
            Tale::Store => list!("tale.store"),
            Tale::Well => list!("tale.well"),
            Tale::Hunter => list!("tale.hunter"),
            Tale::Shelter => list!("tale.shelter"),
            Tale::Armory => list!("tale.armory"),
            Tale::Doctor => list!("tale.doctor"),
            Tale::Workshop => list!("tale.workshop"),
            Tale::Nurse => list!("tale.nurse"),
            Tale::Thief => list!("tale.thief"),
            Tale::Sealed => list!("tale.sealed"),
            Tale::RadioCamp => list!("tale.radio_camp"),
            Tale::RadioPost => list!("tale.radio_post"),
            Tale::Moved => list!("tale.moved"),
            Tale::Dacha => list!("tale.dacha"),
            Tale::Trunk => list!("tale.trunk"),
            Tale::Grave => list!("tale.grave"),
            Tale::Feast => list!("tale.feast"),
            Tale::Watch => list!("tale.watch"),
            Tale::Depot => list!("tale.depot"),
            Tale::Breach => list!("tale.breach"),
            Tale::Passage => list!("tale.passage"),
            Tale::Plank => list!("tale.plank"),
            Tale::Crossing => list!("tale.crossing"),
            Tale::Still => list!("tale.still"),
            Tale::Lesson => list!("tale.lesson"),
            Tale::Deserter => list!("tale.deserter"),
            Tale::Signal => list!("tale.signal"),
            Tale::Post => list!("tale.post"),
            Tale::ByPost => list!("tale.by_post"),
            Tale::Cordon => list!("tale.cordon"),
            Tale::ByCordon => list!("tale.by_cordon"),
            Tale::Barricade => list!("tale.barricade"),
            Tale::ByBarricade => list!("tale.by_barricade"),
            Tale::Camp => list!("tale.camp"),
            Tale::ByCamp => list!("tale.by_camp"),
            Tale::Ruin => list!("tale.ruin"),
            Tale::ByRuin => list!("tale.by_ruin"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    /// Q-10: тексты не повторяются, дописаны, и вставки в них известные.
    #[test]
    fn texts_are_whole_and_differ() {
        let names = ["floor", "flat", "day", "address", "car", "fell", "whole"];
        let mut seen = HashSet::new();
        for t in ALL {
            for text in t.texts().keys().map(|k| k.base()) {
                assert!(seen.insert(text), "{t:?}: дважды «{text}»");
                assert!(!text.contains(['\u{2014}', '\u{2013}']), "{t:?}: тире в «{text}»");
                assert!(text.ends_with(['.', '»']), "{t:?}: оборвано «{text}»");
                for word in text.split('{').skip(1) {
                    let name = word.split('}').next().unwrap_or("");
                    assert!(names.contains(&name), "{t:?}: неизвестная вставка {{{name}}}");
                }
            }
        }
    }

    /// G-10: в одном городе встречаются почти все виды историй, а не только написаны.
    #[test]
    fn one_city_has_many_kinds() {
        for seed in [3, 11] {
            let c = crate::City::new(seed);
            // Записку узнают по самому длинному куску текста без вставок.
            let piece = |text: &'static str| text.split(['{', '}']).step_by(2).max_by_key(|s| s.len()).unwrap_or(text);
            let kinds: Vec<Tale> = ALL.into_iter().filter(|t| t.texts().keys().map(|k| k.base()).any(|text| c.notes.values().any(|n| n.0.contains(piece(text))))).collect();
            assert!(kinds.len() >= 40, "сид {seed}: видов {}, нет {:?}", kinds.len(), ALL.iter().filter(|t| !kinds.contains(t)).collect::<Vec<_>>());
        }
    }
}
