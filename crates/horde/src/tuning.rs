//! Числа поведения улья. Сами значения лежат в данных игры (`crates/sim/data/horde.ron`), чтобы подбирать их без пересборки.
use serde::{Deserialize, Serialize};
use citygen::City;
use world::{B, Rng, V3, math};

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
    /// Какой долей стай командует встроенный разум, по дням партии.
    pub minds: Vec<f32>,
    pub lairs: Vec<Lair>,
    /// Дальше этого от всех людей тела считаются крупными шагами. Должно быть больше, чем видит игрок (`net::SIGHT`).
    pub away: f32,
    pub sleep: Sleep,
    pub breeds: Breeds,
    pub doors: Doors,
    /// Слух и следы лежат в своём файле, hearing.ron.
    #[serde(skip)]
    pub hearing: crate::Hearing,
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

/// Спящие в домах сверх стай и жильцов.
#[derive(Deserialize, Clone, Debug)]
pub struct Sleep {
    /// Сколько их на город при обычной плотности. Больше 8000 не ставят.
    pub bodies: usize,
    /// Во сколько раз ближе обычного спящий слышит шаги и шум.
    pub ears: f32,
}

/// Место, где с начала партии много тел.
#[derive(Deserialize, Clone, Debug)]
pub struct Lair {
    /// Начало названия здания.
    pub name: String,
    /// Клеток пола на одно тело.
    pub room: f32,
    /// Все одного вида. Без этого — кто попадётся, как на улице рядом.
    #[serde(default)]
    pub breed: Option<Breed>,
}

/// Вид тела: в форме и броне или с особым телом. Номер идёт в сеть и в сохранения, поэтому новые виды только в конец.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Breed {
    #[default]
    Plain,
    Police,
    Soldier,
    /// Раненое при жизни: еле идёт, волочит ногу.
    Hurt,
    /// Свежее: бежит почти как человек.
    Fresh,
    /// Тяжёлое: медленное, живучее, быстро выламывает двери.
    Heavy,
    /// Слепое: не видит, зато слышит шаги.
    Blind,
    /// Зоркое: видит дальше всех.
    Sharp,
}
/// Все виды по номерам.
pub const BREEDS: [Breed; 8] = [Breed::Plain, Breed::Police, Breed::Soldier, Breed::Hurt, Breed::Fresh, Breed::Heavy, Breed::Blind, Breed::Sharp];

/// Чем вид отличается от другого.
#[derive(Deserialize, Clone, Debug)]
pub struct Make {
    pub hp: f32,
    /// Какая доля урона проходит в голову и в туловище. Ноги не прикрыты ни у кого.
    pub head: f32,
    pub torso: f32,
    /// Урон от его удара.
    pub bite: f32,
    /// Во сколько раз быстрее обычного гонится и ищет. Медленное медленно всегда, быстрое без дела ходит как все: иначе стая рассыпалась бы.
    #[serde(default = "one")]
    pub speed: f32,
    /// Во сколько раз быстрее выламывает двери и окна.
    #[serde(default = "one")]
    pub force: f32,
    /// Во сколько раз дальше видит. 0 — слепое: вместо глаз у него `Human::steps`.
    #[serde(default = "one")]
    pub eyes: f32,
    /// Во сколько раз дальше слышит.
    #[serde(default = "one")]
    pub ears: f32,
    /// Какая доля оглушения от удара до него доходит.
    #[serde(default = "one")]
    pub daze: f32,
}
fn one() -> f32 {
    1.0
}

/// Доля вида среди уличных стай.
#[derive(Deserialize, Clone, Debug)]
pub struct Share {
    pub breed: Breed,
    pub day: f32,
    pub night: f32,
}

/// Рядом с таким зданием этот вид встречается чаще.
#[derive(Deserialize, Clone, Debug)]
pub struct Haunt {
    /// Начало названия здания.
    pub name: String,
    pub breed: Breed,
    /// Во столько раз у самых стен; к расстоянию `Breeds::around` сходит на нет.
    pub times: f32,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Breeds {
    pub plain: Make,
    pub police: Make,
    pub soldier: Make,
    pub hurt: Make,
    pub fresh: Make,
    pub heavy: Make,
    pub blind: Make,
    pub sharp: Make,
    /// Кого сколько среди уличных стай. Остальные обычные.
    pub street: Vec<Share>,
    pub haunts: Vec<Haunt>,
    pub around: f32,
}
impl Breeds {
    pub fn of(&self, b: Breed) -> &Make {
        match b {
            Breed::Plain => &self.plain,
            Breed::Police => &self.police,
            Breed::Soldier => &self.soldier,
            Breed::Hurt => &self.hurt,
            Breed::Fresh => &self.fresh,
            Breed::Heavy => &self.heavy,
            Breed::Blind => &self.blind,
            Breed::Sharp => &self.sharp,
        }
    }
    /// Какая доля стаи у места p придётся на каждый вид из `street`. night — 0 днём, 1 ночью.
    pub fn mix(&self, city: &City, p: V3, night: f32) -> Vec<(Breed, f32)> {
        let mut out: Vec<(Breed, f32)> = self.street.iter().map(|s| (s.breed, s.day + (s.night - s.day) * night)).collect();
        for h in &self.haunts {
            let far = city.places.iter().filter(|o| o.name.starts_with(&h.name)).map(|o| {
                let out = |v: f32, a: i32, b: i32| (a as f32 - v).max(v - b as f32).max(0.0);
                math::hypot(out(p[0], o.r.x0, o.r.x1), out(p[2], o.r.z0, o.r.z1))
            }).fold(f32::INFINITY, f32::min);
            let near = (1.0 - far / self.around).max(0.0);
            if let Some(s) = out.iter_mut().find(|s| s.0 == h.breed) {
                s.1 *= 1.0 + (h.times - 1.0) * near;
            }
        }
        // Обычных не меньше трети: иначе у части или больницы на улице не осталось бы простых горожан.
        let sum: f32 = out.iter().map(|s| s.1).sum();
        if sum > 0.66 {
            out.iter_mut().for_each(|s| s.1 *= 0.66 / sum);
        }
        out
    }
    /// Кто это из такой смеси.
    pub(crate) fn pick(mix: &[(Breed, f32)], r: &mut Rng) -> Breed {
        let mut x = r.f();
        for &(b, k) in mix {
            if x < k {
                return b;
            }
            x -= k;
        }
        Breed::Plain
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
    /// К самолёту, пока ревёт его мотор.
    pub storm: f32,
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
    /// Погоня заразна: свободное тело ближе `help` к человеку бросается помогать, пока за ним гонятся меньше `most`.
    /// Те, кто увидел человека сам, в этот счёт не упираются.
    pub help: f32,
    pub most: usize,
}

/// Пополнение улья (P-01): тел столько же, сколько в начале партии, убитых заменяют новые стаи.
#[derive(Deserialize, Clone, Debug)]
pub struct Growth {
    /// Прожитых секунд на одну новую стаю при обычной плотности.
    pub every: f32,
    /// Ближе этого к людям стаи не появляются.
    pub near: f32,
}

/// Рефлекс стаи: на переданный шум или труп идут ближайшие свободные тела, разум об этом не просят.
#[derive(Deserialize, Clone, Debug)]
pub struct Reflex {
    /// Сколько тел проверяют место, считая тех, кто услышал сам.
    pub bodies: usize,
    /// Дальше этого от места тела остаются при своём деле.
    pub radius: f32,
}
