//! Приёмы улья: чему стаи научились. Число тел от этого не меняется, меняется то, как они исполняют приказ.
//! Что и когда улей осваивает, решает разум (`Horde::learn`). Без приёмов стаи ведут себя как в первый день.
use serde::{Deserialize, Serialize};

/// Приём стаи. Номер идёт в сохранения и записи, поэтому новые только в конец.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Craft {
    /// Часть погони идёт к другому входу, пока остальные ломятся в ближний.
    Pincer,
    /// Дом обходят этаж за этажом, у лестницы остаётся сторож.
    Rooms,
    /// Засада стоит молча и не на виду, пока человек не зайдёт.
    Hush,
    /// Сначала закрывают выходы, потом входят.
    Seal,
    /// Одни шумят у двери и не торопятся, другие тем временем лезут с другой стороны.
    Knock,
    /// Тяжёлые к дверям, чуткие слушать.
    Roles,
    /// Сначала гасят генератор и прожекторы.
    Lights,
    /// Из безнадёжной драки отходят, собираются и возвращаются.
    Retreat,
    /// Уходят на виду, двое или трое остаются ждать.
    Feint,
    /// Гонят человека туда, где его ждут.
    Drive,
}
pub const CRAFTS: [Craft; 10] = [Craft::Pincer, Craft::Rooms, Craft::Hush, Craft::Seal, Craft::Knock, Craft::Roles, Craft::Lights, Craft::Retreat, Craft::Feint, Craft::Drive];

/// Набор освоенных приёмов.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug, Serialize, Deserialize)]
pub struct Crafts(u16);

/// Ступени по умолчанию: что добавляется на каждой. Нулевая пустая: в первый день улей прост.
const LADDER: [&[Craft]; 6] = [&[], &[Craft::Pincer, Craft::Rooms], &[Craft::Hush, Craft::Seal], &[Craft::Knock, Craft::Roles], &[Craft::Lights, Craft::Retreat], &[Craft::Feint, Craft::Drive]];

impl Crafts {
    pub const NONE: Crafts = Crafts(0);
    pub const ALL: Crafts = Crafts((1 << CRAFTS.len()) - 1);
    /// Последняя ступень: дальше улью учиться нечему.
    pub const TOP: usize = LADDER.len() - 1;

    /// Всё, что улей умеет на ступени n: сама ступень и все до неё.
    pub fn level(n: usize) -> Self {
        LADDER.iter().take(n + 1).flat_map(|l| l.iter()).fold(Self::NONE, |s, &c| s.with(c))
    }
    pub fn has(self, c: Craft) -> bool {
        self.0 >> c as u16 & 1 == 1
    }
    pub fn with(self, c: Craft) -> Self {
        Crafts(self.0 | 1 << c as u16)
    }
    /// Всё, что есть хотя бы в одном наборе.
    pub fn and(self, o: Self) -> Self {
        Crafts(self.0 | o.0)
    }
    pub(crate) fn bits(self) -> u16 {
        self.0
    }
    pub fn is_empty(self) -> bool {
        self.0 == 0
    }
    pub fn iter(self) -> impl Iterator<Item = Craft> {
        CRAFTS.into_iter().filter(move |&c| self.has(c))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Каждая ступень добавляет к прошлой, последняя даёт всё.
    #[test]
    fn ladder_only_adds() {
        assert!(Crafts::level(0).is_empty());
        for n in 1..=Crafts::TOP {
            let (old, new) = (Crafts::level(n - 1), Crafts::level(n));
            assert!(old.iter().all(|c| new.has(c)) && new != old, "ступень {n}");
        }
        assert_eq!(Crafts::level(Crafts::TOP), Crafts::ALL);
        assert_eq!(Crafts::level(99), Crafts::ALL);
        assert_eq!(Crafts::ALL.iter().count(), CRAFTS.len());
    }
}
