//! Числа поведения улья. Сами значения лежат в данных игры (`crates/sim/data/horde.ron`), чтобы подбирать их без пересборки.
use serde::{Deserialize, Serialize};
use world::{B, Rng};

#[derive(Deserialize, Clone, Debug)]
pub struct Tuning {
    /// Секунды между тем, как тело что-то заметило, и тем, как об этом узнал улей. Убитое раньше тело не передаст.
    pub send: f32,
    /// С какого расстояния тело замечает след: открытую дверь, выпотрошенный ящик.
    pub trace: f32,
    /// С какого расстояния тело замечает труп сородича.
    pub corpse: f32,
    pub eyes: Eyes,
    pub pace: Pace,
    pub reflex: Reflex,
    pub growth: Growth,
    pub lairs: Vec<Lair>,
    pub breeds: Breeds,
    pub doors: Doors,
}

/// Сколько держит преграда, если её не укрепляли. Тело снимает 2,2 в секунду.
#[derive(Deserialize, Clone, Debug)]
pub struct Doors {
    /// Стекло; запертая дверь; железная дверь на замке; шкаф, которым подпёрли дверь.
    pub glass: f32,
    pub wood: f32,
    pub steel: f32,
    pub prop: f32,
}
impl Doors {
    pub fn of(&self, b: B) -> f32 {
        match b {
            B::Glass => self.glass,
            B::SteelLocked => self.steel,
            B::Prop => self.prop,
            _ => self.wood,
        }
    }
}

/// Место, где с начала партии много тел.
#[derive(Deserialize, Clone, Debug)]
pub struct Lair {
    /// Начало названия здания.
    pub name: String,
    /// Клеток пола на одно тело.
    pub room: f32,
    #[serde(default)]
    pub breed: Breed,
}

/// Кем тело было при жизни: от этого форма, броня и сила.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Breed {
    #[default]
    Plain,
    Police,
    Soldier,
}

/// Чем вид отличается от другого.
#[derive(Deserialize, Clone, Debug)]
pub struct Make {
    pub hp: f32,
    /// Какая доля урона проходит в голову и в туловище. Ноги не прикрыты ни у кого.
    pub head: f32,
    pub torso: f32,
    /// Урон от его удара.
    pub bite: f32,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Breeds {
    pub plain: Make,
    pub police: Make,
    pub soldier: Make,
    /// Доля полицейских и военных среди уличных стай.
    pub street: (f32, f32),
}
impl Breeds {
    pub fn of(&self, b: Breed) -> &Make {
        match b {
            Breed::Plain => &self.plain,
            Breed::Police => &self.police,
            Breed::Soldier => &self.soldier,
        }
    }
    /// Кто встретится на улице.
    pub(crate) fn passer(&self, r: &mut Rng) -> Breed {
        let x = r.f();
        if x < self.street.0 { Breed::Police } else if x < self.street.0 + self.street.1 { Breed::Soldier } else { Breed::Plain }
    }
}

/// Клеток в секунду. Человек идёт 3,2 и бежит 5,6: шагом от погони не уйти, бегом можно.
#[derive(Deserialize, Clone, Debug)]
pub struct Pace {
    /// В погоне.
    pub chase: f32,
    /// К месту, где человека потеряли.
    pub seek: f32,
    /// Проверить шум.
    pub look: f32,
    /// Стая идёт по приказу.
    pub march: f32,
    /// Бродит без дела.
    pub roam: f32,
}

/// Зрение тела. С какого расстояния видно самого человека, считает игра (`Human::far`).
#[derive(Deserialize, Clone, Debug)]
pub struct Eyes {
    /// Половина угла обзора в радианах: обычно и в погоне.
    pub cone: f32,
    pub cone_chase: f32,
    /// В погоне тело держит цель на таком расстоянии в любой темноте.
    pub chase: f32,
    /// Так близко тело чует человека и спиной.
    pub touch: f32,
    /// Скорость узнавания в упор и перед собой, не меньше.
    pub sure: f32,
}

/// Рост улья (P-01): чем дольше живут люди, тем больше тел и тем лучше улей слышит и действует.
#[derive(Deserialize, Clone, Debug)]
pub struct Growth {
    /// Прожитых секунд на одну новую стаю при обычной плотности.
    pub every: f32,
    /// Ближе этого к людям стаи не появляются.
    pub near: f32,
    /// Предел живых тел.
    pub most: usize,
    /// За сколько прожитых секунд улей набирает полную силу.
    pub full: f32,
    /// На какую долю к этому времени острее слух.
    pub hearing: f32,
    /// Какой долей стай командует встроенный разум в начале партии.
    pub mind: f32,
}
impl Growth {
    /// Сила улья: 0 в начале партии, 1 через full секунд.
    pub fn power(&self, lived: f64) -> f32 {
        (lived as f32 / self.full.max(1.0)).min(1.0)
    }
}

/// Рефлекс стаи: на переданный шум или труп идут ближайшие свободные тела, разум об этом не просят.
#[derive(Deserialize, Clone, Debug)]
pub struct Reflex {
    /// Сколько тел проверяют место, считая тех, кто услышал сам.
    pub bodies: usize,
    /// Дальше этого от места тела остаются при своём деле.
    pub radius: f32,
}
