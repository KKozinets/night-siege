//! Как выглядят тела улья и люди: части тела от сустава до сустава, одежда, лица, раны.
//! Фигура смотрит на −Z, начало каждой части — её сустав, конечности висят вниз.
use crate::{
    sculpt::{Lumps, noise},
    shapes::{Ink, Solid, Stuff},
};
use bevy::math::Vec3;

pub mod rich;

/// Части фигуры. Правые и левые разные: раны не симметричны.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(usize)]
pub enum Part {
    Pelvis,
    Chest,
    Head,
    ArmL,
    ArmR,
    ForeL,
    ForeR,
    ThighL,
    ThighR,
    ShinL,
    ShinR,
    /// Стопы отдельны только вблизи: поодаль ботинок сидит на голени.
    FootL,
    FootR,
}
pub const PARTS: usize = Part::FootR as usize + 1;
/// Частей без стоп.
pub const BODY: usize = Part::FootL as usize;
pub const ALL: [Part; PARTS] = {
    use Part::*;
    [Pelvis, Chest, Head, ArmL, ArmR, ForeL, ForeR, ThighL, ThighR, ShinL, ShinR, FootL, FootR]
};

/// Размеры скелета, метры.
pub const HIP: f32 = 0.90;
pub const THIGH: f32 = 0.42;
/// От колена до щиколотки. Ниже стопа.
pub const CALF: f32 = 0.40;
pub const SPINE: f32 = 0.13;
pub const NECK: f32 = 0.42;
pub const SHOULDER: [f32; 2] = [0.178, 0.338];
pub const ARM: f32 = 0.28;
pub const LEG: f32 = 0.09;

type C = [f32; 3];
const BLOOD: Ink = Ink::new([0.058, 0.006, 0.004], Stuff::Wet).rough(0.3);
const DRY: Ink = Ink::new([0.028, 0.007, 0.006], Stuff::Cloth);
const MEAT: Ink = Ink::new([0.17, 0.018, 0.014], Stuff::Wet).rough(0.25);
const BONE: Ink = Ink::new([0.42, 0.35, 0.24], Stuff::Flesh);
const PIT: Ink = Ink::new([0.012, 0.004, 0.004], Stuff::Wet).rough(0.5);
const SOLE: Ink = Ink::new([0.018, 0.017, 0.016], Stuff::Rubber);

#[derive(Clone, Copy, PartialEq)]
enum Sleeve {
    None,
    Short,
    Long,
}
#[derive(Clone, Copy, PartialEq)]
enum Hair {
    Bald,
    Short,
    Long,
    /// Собраны в хвост.
    Tail,
    Scarf(C),
    Cap(C),
    /// Каска: солдатская или строительная.
    Helmet(C),
    /// Фуражка с красным околышем.
    Peak(C),
    Ushanka(C),
}
/// Что надето поверх.
#[derive(Clone, Copy, PartialEq)]
enum Over {
    Nothing,
    /// Рубашка с галстуком.
    Tie(C),
    /// Полосы спортивного костюма.
    Stripes(C),
    /// Жилет дорожника с полосами.
    Vest,
    /// Голый торс: рёбра видны.
    Bare,
    /// Длинная рубаха до середины бедра.
    Gown,
    Hood,
    /// Бронежилет с подсумками.
    Armor(C),
    /// Распахнутый халат или пальто поверх одежды.
    Coat(C),
    /// Пуховик.
    Puffer,
    /// Рюкзак выжившего.
    Pack(C),
    /// Фартук мясника от груди до колен.
    Apron(C),
}
#[derive(Clone, Copy)]
struct Dress {
    skin: C,
    top: C,
    sleeve: Sleeve,
    legs: C,
    shoes: Option<C>,
    hair: (Hair, C),
    over: Over,
    slim: f32,
    alive: bool,
    seed: f32,
    /// Живот: на сколько метров выдаётся вперёд.
    belly: f32,
    /// Окровавленная повязка на глазах.
    blind: bool,
    /// Правая нога, на которую не наступить.
    leg: Leg,
}
/// Что с правой ногой.
#[derive(Clone, Copy, PartialEq)]
enum Leg {
    Whole,
    /// Гипс от колена до стопы.
    Cast,
    /// Разодрана до кости.
    Torn,
}

const fn dress(skin: C, top: C, sleeve: Sleeve, legs: C, shoes: Option<C>, hair: (Hair, C), over: Over, slim: f32, alive: bool, seed: f32) -> Dress {
    Dress { skin, top, sleeve, legs, shoes, hair, over, slim, alive, seed, belly: 0.0, blind: false, leg: Leg::Whole }
}
impl Dress {
    const fn fat(self, belly: f32) -> Self {
        Dress { belly, ..self }
    }
    const fn bound(self) -> Self {
        Dress { blind: true, ..self }
    }
    const fn lame(self, leg: Leg) -> Self {
        Dress { leg, ..self }
    }
}

/// Сколько нарядов у обычных тел; дальше в списке полицейские, военные, особые виды и люди.
pub const ROT: usize = 13;
pub const POLICE: usize = ROT;
pub const SOLDIER: usize = POLICE + 2;
pub const HURT: usize = SOLDIER + 2;
pub const FRESH: usize = HURT + 2;
pub const HEAVY: usize = FRESH + 2;
pub const BLIND: usize = HEAVY + 2;
pub const SHARP: usize = BLIND + 2;
pub const PEOPLE: usize = SHARP + 2;
const ALL_DRESS: [Dress; PEOPLE + 4] = [
    // Служащий.
    dress([0.27, 0.29, 0.20], [0.46, 0.45, 0.40], Sleeve::Long, [0.035, 0.036, 0.042], Some([0.03, 0.02, 0.015]), (Hair::Short, [0.03, 0.022, 0.016]), Over::Tie([0.12, 0.012, 0.012]), 1.0, false, 1.0),
    // Спортивный костюм.
    dress([0.30, 0.28, 0.21], [0.018, 0.03, 0.075], Sleeve::Long, [0.018, 0.03, 0.075], Some([0.35, 0.34, 0.32]), (Hair::Short, [0.10, 0.07, 0.035]), Over::Stripes([0.42, 0.42, 0.40]), 1.02, false, 2.0),
    // Дорожник.
    dress([0.23, 0.24, 0.17], [0.045, 0.06, 0.09], Sleeve::Long, [0.045, 0.055, 0.075], Some([0.045, 0.03, 0.018]), (Hair::Bald, [0.05, 0.035, 0.02]), Over::Vest, 1.1, false, 3.0),
    // Без рубахи.
    dress([0.29, 0.29, 0.22], [0.0; 3], Sleeve::None, [0.06, 0.062, 0.05], None, (Hair::Short, [0.02, 0.016, 0.012]), Over::Bare, 0.88, false, 4.0),
    // Больной в рубахе.
    dress([0.31, 0.32, 0.27], [0.24, 0.32, 0.33], Sleeve::Short, [0.29, 0.29, 0.22], None, (Hair::Long, [0.07, 0.045, 0.025]), Over::Gown, 0.9, false, 5.0),
    // Подросток в толстовке.
    dress([0.25, 0.27, 0.19], [0.13, 0.022, 0.018], Sleeve::Long, [0.05, 0.065, 0.10], Some([0.16, 0.15, 0.14]), (Hair::Short, [0.03, 0.02, 0.01]), Over::Hood, 0.94, false, 6.0),
    // Женщина в платке и кофте.
    dress([0.29, 0.27, 0.21], [0.11, 0.055, 0.075], Sleeve::Long, [0.03, 0.026, 0.024], Some([0.025, 0.02, 0.018]), (Hair::Scarf([0.30, 0.075, 0.05]), [0.0; 3]), Over::Gown, 1.04, false, 7.0),
    // Майка и джинсы.
    dress([0.26, 0.28, 0.21], [0.10, 0.12, 0.065], Sleeve::Short, [0.04, 0.055, 0.095], Some([0.05, 0.035, 0.022]), (Hair::Long, [0.022, 0.018, 0.014]), Over::Nothing, 0.98, false, 8.0),
    // Врач.
    dress([0.30, 0.30, 0.23], [0.10, 0.20, 0.21], Sleeve::Long, [0.09, 0.18, 0.19], Some([0.40, 0.39, 0.36]), (Hair::Short, [0.06, 0.055, 0.05]), Over::Coat([0.48, 0.48, 0.45]), 0.98, false, 13.0),
    // Женщина в пуховике.
    dress([0.31, 0.30, 0.24], [0.26, 0.045, 0.09], Sleeve::Long, [0.022, 0.022, 0.028], Some([0.03, 0.026, 0.024]), (Hair::Tail, [0.13, 0.075, 0.03]), Over::Puffer, 0.92, false, 12.0),
    // Строитель.
    dress([0.25, 0.26, 0.18], [0.16, 0.135, 0.085], Sleeve::Long, [0.045, 0.055, 0.075], Some([0.055, 0.035, 0.02]), (Hair::Helmet([0.52, 0.34, 0.03]), [0.04, 0.03, 0.02]), Over::Nothing, 1.08, false, 15.0),
    // Старик в ушанке.
    dress([0.30, 0.29, 0.23], [0.065, 0.058, 0.046], Sleeve::Long, [0.03, 0.03, 0.032], Some([0.028, 0.025, 0.022]), (Hair::Ushanka([0.045, 0.045, 0.05]), [0.34, 0.33, 0.30]), Over::Nothing, 0.96, false, 14.0),
    // Повар.
    dress([0.28, 0.29, 0.22], [0.44, 0.43, 0.39], Sleeve::Short, [0.05, 0.05, 0.055], Some([0.05, 0.05, 0.05]), (Hair::Cap([0.46, 0.45, 0.42]), [0.03, 0.02, 0.015]), Over::Gown, 1.12, false, 16.0),
    // Постовой в фуражке и бронежилете.
    dress([0.26, 0.27, 0.19], [0.030, 0.036, 0.058], Sleeve::Long, [0.022, 0.026, 0.042], Some([0.018, 0.016, 0.014]), (Hair::Peak([0.024, 0.029, 0.047]), [0.035, 0.025, 0.018]), Over::Armor([0.016, 0.018, 0.026]), 1.06, false, 11.0),
    // Патрульный в кепке, рубашка с коротким рукавом.
    dress([0.29, 0.28, 0.21], [0.16, 0.20, 0.27], Sleeve::Short, [0.022, 0.026, 0.042], Some([0.018, 0.016, 0.014]), (Hair::Cap([0.020, 0.024, 0.040]), [0.06, 0.04, 0.025]), Over::Armor([0.018, 0.021, 0.030]), 1.0, false, 18.0),
    // Солдат из оцепления.
    dress([0.27, 0.28, 0.20], [0.060, 0.070, 0.038], Sleeve::Long, [0.055, 0.064, 0.036], Some([0.02, 0.018, 0.015]), (Hair::Helmet([0.045, 0.055, 0.03]), [0.03, 0.02, 0.014]), Over::Armor([0.035, 0.042, 0.026]), 1.05, false, 10.0),
    // Солдат из караула: другое лицо, выгоревшая форма.
    dress([0.30, 0.27, 0.20], [0.095, 0.088, 0.055], Sleeve::Long, [0.088, 0.082, 0.052], Some([0.05, 0.036, 0.022]), (Hair::Helmet([0.075, 0.075, 0.045]), [0.05, 0.035, 0.02]), Over::Armor([0.055, 0.056, 0.034]), 1.1, false, 17.0),
    // Раненые: больной с гипсом и рабочий, которому разодрали ногу.
    dress([0.30, 0.31, 0.25], [0.36, 0.40, 0.42], Sleeve::Short, [0.30, 0.31, 0.25], None, (Hair::Short, [0.09, 0.08, 0.07]), Over::Gown, 0.92, false, 26.0).lame(Leg::Cast),
    dress([0.27, 0.27, 0.19], [0.085, 0.075, 0.060], Sleeve::Long, [0.060, 0.058, 0.055], Some([0.04, 0.028, 0.018]), (Hair::Bald, [0.05, 0.04, 0.03]), Over::Nothing, 0.98, false, 27.0).lame(Leg::Torn),
    // Свежие: кожа ещё живого цвета, одежда целая и яркая.
    dress([0.46, 0.33, 0.26], [0.56, 0.55, 0.52], Sleeve::Short, [0.045, 0.075, 0.15], Some([0.42, 0.41, 0.39]), (Hair::Short, [0.12, 0.075, 0.035]), Over::Nothing, 0.95, false, 29.0),
    dress([0.49, 0.36, 0.29], [0.50, 0.17, 0.02], Sleeve::Long, [0.016, 0.017, 0.022], Some([0.40, 0.42, 0.10]), (Hair::Tail, [0.035, 0.022, 0.014]), Over::Stripes([0.50, 0.49, 0.46]), 0.92, false, 33.0),
    // Тяжёлые: мясник и грузчик.
    dress([0.29, 0.27, 0.21], [0.10, 0.125, 0.17], Sleeve::Short, [0.040, 0.042, 0.050], Some([0.022, 0.021, 0.02]), (Hair::Bald, [0.03, 0.02, 0.015]), Over::Apron([0.50, 0.48, 0.43]), 1.14, false, 30.0).fat(0.10),
    dress([0.26, 0.26, 0.19], [0.055, 0.070, 0.100], Sleeve::Long, [0.055, 0.070, 0.100], Some([0.03, 0.022, 0.016]), (Hair::Short, [0.035, 0.025, 0.018]), Over::Nothing, 1.16, false, 31.0).fat(0.085),
    // Слепые: повязка на глазах видна издалека.
    dress([0.30, 0.30, 0.24], [0.075, 0.10, 0.085], Sleeve::Long, [0.045, 0.042, 0.038], Some([0.035, 0.03, 0.025]), (Hair::Short, [0.16, 0.15, 0.14]), Over::Nothing, 0.95, false, 34.0).bound(),
    dress([0.28, 0.29, 0.22], [0.21, 0.17, 0.12], Sleeve::Long, [0.030, 0.034, 0.045], Some([0.05, 0.04, 0.03]), (Hair::Long, [0.045, 0.03, 0.02]), Over::Hood, 0.97, false, 37.0).bound(),
    // Зоркие: худые, в длинных пальто.
    dress([0.34, 0.34, 0.30], [0.030, 0.030, 0.034], Sleeve::Long, [0.020, 0.020, 0.024], Some([0.015, 0.014, 0.014]), (Hair::Bald, [0.03, 0.02, 0.015]), Over::Coat([0.026, 0.027, 0.032]), 0.86, false, 38.0),
    dress([0.33, 0.33, 0.29], [0.12, 0.11, 0.10], Sleeve::Long, [0.030, 0.027, 0.024], Some([0.02, 0.018, 0.016]), (Hair::Bald, [0.03, 0.02, 0.015]), Over::Coat([0.20, 0.155, 0.095]), 0.86, false, 41.0),
    // Люди.
    dress([0.50, 0.29, 0.20], [0.075, 0.085, 0.05], Sleeve::Long, [0.045, 0.05, 0.065], Some([0.045, 0.028, 0.016]), (Hair::Short, [0.045, 0.027, 0.016]), Over::Pack([0.11, 0.085, 0.04]), 1.0, true, 20.0),
    dress([0.45, 0.26, 0.17], [0.12, 0.034, 0.024], Sleeve::Long, [0.055, 0.05, 0.042], Some([0.03, 0.025, 0.02]), (Hair::Cap([0.03, 0.035, 0.03]), [0.02, 0.015, 0.01]), Over::Pack([0.04, 0.05, 0.035]), 1.03, true, 21.0),
    dress([0.56, 0.36, 0.26], [0.042, 0.066, 0.10], Sleeve::Long, [0.07, 0.06, 0.042], Some([0.06, 0.04, 0.024]), (Hair::Long, [0.20, 0.115, 0.045]), Over::Pack([0.15, 0.05, 0.03]), 0.92, true, 22.0),
    dress([0.31, 0.17, 0.10], [0.135, 0.105, 0.045], Sleeve::Long, [0.035, 0.035, 0.04], Some([0.02, 0.02, 0.02]), (Hair::Bald, [0.02, 0.015, 0.012]), Over::Pack([0.06, 0.06, 0.055]), 1.06, true, 23.0),
];
pub const SETS: usize = ALL_DRESS.len();
/// Цвет кожи наряда.
pub fn skin(set: usize) -> [f32; 3] {
    ALL_DRESS[set].skin
}

impl Dress {
    fn skin(&self) -> Ink {
        Ink::new(self.skin, Stuff::Flesh)
    }
    fn top(&self) -> Ink {
        if self.over == Over::Bare { self.skin() } else { Ink::new(self.top, Stuff::Cloth) }
    }
    /// Рукава: у халата они его цвета.
    fn cuff(&self) -> Ink {
        if let Over::Coat(c) = self.over { Ink::new(c, Stuff::Cloth) } else { self.top() }
    }
    fn legs(&self) -> Ink {
        Ink::new(self.legs, if self.legs == self.skin { Stuff::Flesh } else { Stuff::Cloth })
    }
    /// whole — голень вместе с ботинком.
    fn part(&self, p: Part, whole: bool) -> Lumps {
        let mut l = Lumps::new(self.seed * 13.7 + p as usize as f32);
        self.fill(&mut l, p, whole);
        l
    }
    /// Одежда живого чистая: своё вещество для шейдера.
    fn neat(&self, mut s: Solid) -> Solid {
        if self.alive {
            s.ink.iter_mut().filter(|i| i.stuff == Stuff::Cloth).for_each(|i| i.stuff = Stuff::Neat);
        }
        s
    }
    fn fill(&self, l: &mut Lumps, p: Part, whole: bool) {
        l.fold = if self.alive { 0.0024 } else { 0.0045 };
        match p {
            Part::Pelvis => self.pelvis(l),
            Part::Chest => self.chest(l),
            Part::Head => self.head(l),
            Part::ArmL | Part::ArmR => self.arm(l, if p == Part::ArmL { -1.0 } else { 1.0 }),
            Part::ForeL | Part::ForeR => self.fore(l, if p == Part::ForeL { -1.0 } else { 1.0 }),
            Part::ThighL | Part::ThighR => self.thigh(l, if p == Part::ThighL { -1.0 } else { 1.0 }),
            Part::ShinL | Part::ShinR => {
                let s = if p == Part::ShinL { -1.0 } else { 1.0 };
                self.shin(l, s);
                if whole {
                    self.foot(l, s, 0.0);
                }
            }
            Part::FootL | Part::FootR => self.foot(l, if p == Part::FootL { -1.0 } else { 1.0 }, CALF),
        }
    }

    fn pelvis(&self, l: &mut Lumps) {
        let (w, legs, top) = (self.slim, self.legs(), self.top());
        l.ball([0.0, -0.01, 0.0], [0.155 * w, 0.12, 0.115 * w], 0.0, legs);
        for x in [-0.07, 0.07] {
            l.ball([x, -0.035, 0.045], [0.085 * w, 0.085, 0.08 * w], 0.04, legs);
        }
        let belt = Ink::new([0.025, 0.016, 0.010], Stuff::Rubber);
        match self.over {
            Over::Bare => {
                l.ball([0.0, 0.11, 0.0], [0.13 * w, 0.12, 0.09], 0.05, top);
                l.slab([0.0, 0.055, 0.0], [0.15 * w, 0.016, 0.108 * w], 0.016, 0.01, legs);
            }
            Over::Coat(c) => {
                let coat = Ink::new(c, Stuff::Cloth);
                l.ball([0.0, 0.1, 0.0], [0.142 * w, 0.13, 0.104], 0.03, top);
                l.rod([0.0, 0.1, 0.004], [0.0, -0.26, 0.01], 0.156 * w, 0.2, 0.004, coat);
                l.chop([0.0, -0.42, 0.0], [0.4, 0.2, 0.4], coat).rag(if self.alive { 0.0 } else { 0.03 });
                l.cut([0.0, -0.24, 0.0], [0.17, 0.2, 0.17], 0.01, coat.dim(0.4));
                // Полы разошлись, под ними одежда.
                l.chop([0.0, -0.1, -0.2], [0.045, 0.4, 0.115], coat.dim(0.6));
                l.ball([0.0, 0.08, -0.005], [0.14 * w, 0.14, 0.108], 0.0, top);
                l.ball([0.0, -0.03, -0.005], [0.14 * w, 0.09, 0.11], 0.0, legs);
                if l.crisp {
                    for s in [-1.0, 1.0] {
                        l.dye_slab([s * 0.30, -0.05, 0.0], [0.253, 0.3, 0.3], coat);
                    }
                }
            }
            Over::Puffer => {
                l.ball([0.0, 0.1, 0.0], [0.146 * w, 0.14, 0.108 * w], 0.02, top);
                for y in [0.075, -0.005] {
                    l.slab([0.0, y, 0.0], [0.176 * w, 0.046, 0.14 * w], 0.045, 0.006, top);
                }
            }
            Over::Gown => {
                // Подол до середины бедра, просторный: ноги его не протыкают.
                l.ball([0.0, 0.1, 0.0], [0.15 * w, 0.13, 0.11], 0.04, top);
                l.rod([0.0, 0.06, 0.0], [0.0, -0.24, 0.0], 0.15 * w, 0.205, 0.03, top).rag(if self.alive { 0.0 } else { 0.006 });
                l.chop([0.0, -0.4, 0.0], [0.4, 0.2, 0.4], top).rag(0.035);
                l.cut([0.0, -0.24, 0.0], [0.165, 0.17, 0.165], 0.01, top.dim(0.4));
            }
            Over::Tie(_) => {
                l.ball([0.0, 0.11, 0.0], [0.142 * w, 0.12, 0.104], 0.03, top);
                l.slab([0.0, 0.045, 0.0], [0.156 * w, 0.017, 0.118 * w], 0.015, 0.004, belt);
                l.slab([0.0, 0.045, -0.118 * w], [0.02, 0.015, 0.006], 0.003, 0.0, Ink::new([0.4, 0.36, 0.25], Stuff::Steel));
            }
            _ => {
                // Рубаха навыпуск.
                l.ball([0.0, 0.1, 0.0], [0.146 * w, 0.14, 0.108 * w], 0.02, top);
                l.slab([0.0, 0.0, 0.006], [0.164 * w, 0.12, 0.124 * w], 0.085, 0.03, top);
                // Подол ровный у живых и рваный у мёртвых.
                l.chop([0.0, -0.145, 0.0], [0.4, 0.07, 0.4], top).rag(if self.alive { 0.003 } else { 0.013 });
                for x in [-0.07, 0.07] {
                    l.ball([x, -0.05, 0.03], [0.08 * w, 0.09, 0.088 * w], 0.004, legs);
                }
            }
        }
        if self.belly > 0.0 {
            l.ball([0.0, 0.10, -0.045 - self.belly * 0.45], [0.150 * w, 0.135, 0.075 + self.belly * 0.6], 0.04, top);
            l.ball([0.0, 0.10, 0.02], [0.165 * w, 0.12, 0.12], 0.04, top);
        }
        if let Over::Apron(c) = self.over {
            // Облегает живот, под ним полотнище свисает до колен.
            let cloth = Ink::new(c, Stuff::Cloth);
            l.dye_slab([0.0, 0.10, -0.2], [0.135 * w, 0.16, 0.19], cloth);
            l.slab([0.0, -0.12, -0.112 - self.belly * 0.25], [0.125 * w, 0.20, 0.022], 0.02, 0.05, cloth).tip(-0.10, 0.0, 0.0);
            l.dye([0.03, -0.10, -0.2], [0.10, 0.15, 0.13], DRY).rag(0.07);
            l.dye([-0.04, 0.05, -0.2], [0.06, 0.08, 0.12], BLOOD).rag(0.05);
        }
        if !self.alive && self.over != Over::Bare {
            l.dye([0.09, 0.05, -0.1], [0.08, 0.11, 0.08], DRY).rag(0.05);
        }
    }

    fn chest(&self, l: &mut Lumps) {
        let (w, top, skin) = (self.slim, self.top(), self.skin());
        let bare = self.over == Over::Bare;
        l.ball([0.0, 0.03, -0.005], [if bare { 0.115 } else { 0.138 } * w, 0.16, if bare { 0.08 } else { 0.102 }], 0.0, top);
        l.ball([0.0, 0.2, 0.0], [0.166 * w, 0.2, 0.116], 0.06, top);
        // Плечи покатые: от шеи вниз к суставу.
        for s in [-1.0, 1.0] {
            l.rod([s * 0.03, 0.352, 0.014], [s * 0.158 * w, 0.332, 0.006], 0.056, 0.05, 0.04, top);
        }
        for x in [-0.075, 0.075] {
            l.ball([x * w, 0.25, -0.078], [0.075, 0.058, 0.036], 0.05, top);
            l.ball([x * w, 0.26, 0.085], [0.07, 0.085, 0.034], 0.05, top);
        }
        if bare {
            l.rod([0.0, 0.35, 0.012], [0.0, 0.455, -0.012], 0.058 * w, 0.05 * w, 0.03, skin);
            // Рёбра, ключицы и хребет под кожей.
            for k in 0..6 {
                let y = 0.09 + k as f32 * 0.036;
                let r = 0.155 - (k as f32 - 3.0).abs() * 0.008;
                for s in [-1.0, 1.0] {
                    l.rod([s * 0.03, y - 0.012, -0.102], [s * r * 0.72, y + 0.006, -0.078], 0.0075, 0.0075, 0.012, skin);
                    l.rod([s * r * 0.72, y + 0.006, -0.078], [s * r * 1.02, y + 0.026, 0.0], 0.0075, 0.0075, 0.012, skin);
                }
            }
            for s in [-1.0, 1.0] {
                l.rod([s * 0.02, 0.355, -0.062], [s * 0.14, 0.372, -0.028], 0.011, 0.012, 0.012, skin);
            }
            for k in 0..9 {
                l.ball([0.0, 0.02 + k as f32 * 0.043, 0.112 - (k as f32 - 5.0).powi(2) * 0.0012], [0.013, 0.014, 0.014], 0.014, skin);
            }
        } else {
            // Воротник.
            let ring: [[f32; 3]; 12] = std::array::from_fn(|k| {
                let a = k as f32 * std::f32::consts::TAU / 12.0;
                [a.sin() * 0.062, 0.414 + a.cos() * 0.017, 0.004 + a.cos() * 0.058]
            });
            l.rod([0.0, 0.33, 0.01], [0.0, 0.37, 0.012], 0.064, 0.06, 0.02, top);
            // Вплотную воротник свой, `rich`.
            for k in 0..if l.crisp { 0 } else { 12 } {
                l.rod(ring[k], ring[(k + 1) % 12], 0.0145, 0.0145, 0.004, top.dim(0.82));
            }
            l.rod([0.0, 0.34, 0.01], [0.0, 0.455, -0.012], 0.05 * w.min(1.0), 0.048 * w.min(1.0), 0.0, skin);
            // Застёжка и карман.
            if !matches!(self.over, Over::Gown | Over::Hood) {
                l.dye_slab([0.0, 0.16, -0.12], [0.004, 0.25, 0.06], top.dim(0.45));
            }
        }
        if self.belly > 0.0 {
            // Живот начинается от груди, шея утонула в плечах.
            l.ball([0.0, 0.035, -0.045 - self.belly * 0.45], [0.150 * w, 0.15, 0.075 + self.belly * 0.6], 0.06, top);
            l.ball([0.0, 0.31, 0.055], [0.13 * w, 0.075, 0.075], 0.05, top);
        }
        match self.over {
            Over::Apron(c) => {
                let cloth = Ink::new(c, Stuff::Cloth);
                l.dye_slab([0.0, 0.08, -0.2], [0.135 * w, 0.22, 0.19], cloth);
                for s in [-1.0, 1.0] {
                    l.dye_slab([s * 0.085 * w, 0.36, -0.06], [0.016, 0.12, 0.14], cloth.dim(0.8));
                }
                l.dye([0.05, 0.12, -0.17], [0.10, 0.13, 0.08], DRY).rag(0.07);
            }
            Over::Tie(c) => {
                let tie = Ink::new(c, Stuff::Cloth);
                l.slab([0.0, 0.335, -0.082], [0.016, 0.016, 0.014], 0.008, 0.002, tie);
                l.slab([0.012, 0.2, -0.118], [0.026, 0.125, 0.007], 0.005, 0.002, tie).tip(-0.04, 0.0, 0.07);
            }
            Over::Stripes(c) => {
                let line = Ink::new(c, Stuff::Cloth);
                for s in [-1.0, 1.0] {
                    for k in 0..2 {
                        l.dye_slab([s * (0.115 + k as f32 * 0.024) * w, 0.2, 0.0], [0.0055, 0.3, 0.2], line);
                    }
                }
                l.dye_slab([0.0, 0.16, -0.12], [0.005, 0.25, 0.06], Ink::new([0.3; 3], Stuff::Steel));
            }
            Over::Vest => {
                let vest = Ink::new([0.50, 0.115, 0.012], Stuff::Cloth);
                l.ball([0.0, 0.17, 0.0], [0.178 * w, 0.215, 0.13], 0.01, vest).rag(0.004);
                l.ball([0.0, 0.03, -0.003], [0.152 * w, 0.14, 0.118], 0.02, vest);
                l.dye_slab([0.0, 0.2, -0.14], [0.026, 0.25, 0.08], top);
                let tape = Ink::new([0.45, 0.46, 0.44], Stuff::Paint).rough(0.35);
                for y in [0.045, 0.14] {
                    l.dye_slab([0.0, y, 0.0], [0.3, 0.017, 0.3], tape);
                }
                l.dye_slab([0.0, 0.2, -0.14], [0.026, 0.25, 0.08], top);
            }
            Over::Hood => {
                l.rod([-0.07, 0.36, 0.065], [0.07, 0.36, 0.065], 0.05, 0.05, 0.03, top);
                l.ball([0.0, 0.3, 0.115], [0.09, 0.075, 0.035], 0.03, top);
                for s in [-1.0, 1.0] {
                    l.rod([s * 0.03, 0.33, -0.092], [s * 0.034, 0.2, -0.124], 0.004, 0.004, 0.0, Ink::new([0.4; 3], Stuff::Cloth));
                }
            }
            Over::Armor(c) => {
                let (plate, dark) = (Ink::new(c, Stuff::Cloth), Ink::new(c, Stuff::Cloth).dim(0.6));
                l.slab([0.0, 0.19, -0.004], [0.166 * w, 0.17, 0.138], 0.075, 0.006, plate);
                l.slab([0.0, 0.235, -0.135], [0.1, 0.085, 0.016], 0.014, 0.004, dark);
                for s in [-1.0, 1.0] {
                    l.rod([s * 0.095, 0.385, 0.05], [s * 0.1, 0.35, -0.095], 0.022, 0.022, 0.004, dark);
                }
                for x in [-0.09, 0.0, 0.09] {
                    l.slab([x, 0.075, -0.142], [0.036, 0.05, 0.024], 0.012, 0.0, dark);
                    l.slab([x, 0.108, -0.148], [0.038, 0.014, 0.024], 0.008, 0.0, plate);
                }
            }
            Over::Coat(c) => {
                let coat = Ink::new(c, Stuff::Cloth);
                l.ball([0.0, 0.19, 0.004], [0.176 * w, 0.215, 0.126], 0.012, coat);
                l.ball([0.0, 0.03, 0.002], [0.156 * w, 0.15, 0.114], 0.03, coat);
                if l.crisp {
                    // Под халатом одежда не проступает.
                    for s in [-1.0, 1.0] {
                        l.dye_slab([s * 0.30, 0.10, 0.0], [0.25, 0.34, 0.3], coat);
                    }
                    l.dye_slab([0.0, 0.08, 0.2], [0.1, 0.34, 0.16], coat);
                    l.dye_slab([0.0, 0.10, -0.2], [0.05, 0.25, 0.17], top);
                } else {
                    l.dye([0.0, 0.17, -0.13], [0.05, 0.24, 0.09], top);
                }
                for s in [-1.0, 1.0] {
                    // Лацканы и карман.
                    l.rod([s * 0.052, 0.36, -0.07], [s * 0.052, 0.12, -0.12], 0.016, 0.009, 0.002, coat.dim(0.85));
                }
                l.slab([0.105, 0.2, -0.105], [0.028, 0.03, 0.008], 0.004, 0.002, coat.dim(0.85)).tip(0.0, -0.45, 0.0);
            }
            Over::Puffer => {
                for k in 0..5 {
                    let y = 0.03 + k as f32 * 0.075;
                    let r = [0.17, 0.178, 0.184, 0.18, 0.15][k];
                    l.slab([0.0, y, 0.0], [r * w, 0.043, r * 0.78], 0.042, 0.006, top);
                }
            }
            Over::Pack(c) => {
                let (pack, dark) = (Ink::new(c, Stuff::Cloth), Ink::new(c, Stuff::Cloth).dim(0.55));
                l.slab([0.0, 0.17, 0.195], [0.145, 0.205, 0.085], 0.05, 0.004, pack);
                l.slab([0.0, 0.09, 0.285], [0.1, 0.085, 0.035], 0.028, 0.004, dark);
                l.slab([0.0, 0.335, 0.205], [0.135, 0.045, 0.085], 0.035, 0.004, dark);
                l.rod([-0.17, 0.415, 0.2], [0.17, 0.415, 0.2], 0.05, 0.05, 0.004, Ink::new([0.10, 0.10, 0.075], Stuff::Cloth));
                for s in [-1.0, 1.0] {
                    let way = [[s * 0.1, 0.36, 0.1], [s * 0.1, 0.4, 0.0], [s * 0.1, 0.345, -0.088], [s * 0.102, 0.25, -0.118], [s * 0.118, 0.13, -0.108], [s * 0.152, 0.03, 0.03]];
                    for k in 0..5 {
                        l.rod(way[k], way[k + 1], 0.017, 0.017, 0.0, dark);
                    }
                }
            }
            _ => {}
        }
        if !self.alive {
            // Рваная рана: у одних распорот бок, у других грудь.
            let s = if self.seed as i32 % 2 == 0 { 1.0 } else { -1.0 };
            match self.seed as i32 % 4 {
                0 | 3 => {
                    l.cut([s * 0.09, 0.14, -0.115], [0.055, 0.075, 0.045], 0.012, MEAT).rag(0.02);
                    for k in 0..3 {
                        l.rod([s * 0.04, 0.1 + k as f32 * 0.036, -0.092], [s * 0.135, 0.115 + k as f32 * 0.036, -0.07], 0.0075, 0.007, 0.0, BONE);
                    }
                    l.dye([s * 0.09, 0.05, -0.12], [0.09, 0.14, 0.07], BLOOD).rag(0.05);
                }
                1 => {
                    l.dye([0.0, 0.3, -0.1], [0.1, 0.15, 0.08], DRY).rag(0.05);
                    l.dye([0.02, 0.33, -0.09], [0.045, 0.1, 0.07], BLOOD).rag(0.04);
                }
                _ => {
                    l.dye([s * 0.13, 0.25, -0.03], [0.09, 0.13, 0.13], DRY).rag(0.06);
                    l.cut([s * 0.14, 0.31, -0.04], [0.035, 0.03, 0.035], 0.01, MEAT).rag(0.02);
                }
            }
        }
    }

    fn head(&self, l: &mut Lumps) {
        let dead = !self.alive;
        // Глаза, губы и морщины рисует материал лица: сетке такие мелочи не по зубам.
        let skin = Ink::new(self.skin, if dead { Stuff::Dead } else { Stuff::Face });
        // Лица не близнецы: ширина, нос и подбородок у каждого свои.
        let own = |k: f32| (noise(Vec3::new(self.seed * 5.3, k * 7.1, 0.5)) * 1.6).clamp(-1.0, 1.0);
        let (wide, nose, chin) = (1.0 + 0.05 * own(1.0), 1.0 + 0.22 * own(2.0), 1.0 + 0.12 * own(3.0));
        let woman = self.woman();
        let (nose, chin) = if woman { (nose * 0.86, chin * 0.84) } else { (nose, chin) };
        let thin = if dead { 0.9 } else if woman { 0.92 } else { 1.0 };
        l.ball([0.0, 0.196, 0.02], [0.075 * wide, 0.09, 0.094], 0.0, skin);
        l.ball([0.0, 0.155, -0.018], [0.065 * wide, 0.086, 0.068], 0.03, skin);
        // Челюсть: у мёртвых отвисла.
        let jaw = if dead { 0.014 } else { 0.0 };
        l.ball([0.0, 0.08 - jaw, -0.036], [0.044 * thin * wide, 0.03, 0.044], 0.03, skin);
        l.ball([0.0, 0.066 - jaw, -0.067], [0.017 * chin, 0.013, 0.014 * chin], 0.02, skin);
        for s in [-1.0, 1.0] {
            // Угол челюсти: у женщин мягче.
            let edge = if woman { 0.0145 } else { 0.017 };
            l.rod([s * 0.056 * wide * thin, 0.13, 0.005], [s * 0.031 * chin, 0.075 - jaw, -0.045], edge, edge * 0.94, 0.022, skin);
            if dead {
                l.ball([s * 0.046 * wide, 0.136, -0.054], [0.02, 0.013, 0.02], 0.018, skin);
            } else {
                // Щёки живого полные: от скулы ровно сходят к челюсти, без ям.
                l.ball([s * 0.0415 * wide, 0.134, -0.0505], [0.0200, 0.0165, 0.0190], 0.024, skin);
                l.ball([s * 0.0315 * wide, 0.108, -0.0440], [0.0205, 0.0250, 0.0215], 0.026, skin);
            }
            l.ball([s * 0.076 * wide, 0.148, 0.02], [0.009, 0.03, 0.018], 0.005, skin);
            l.cut([s * 0.086 * wide, 0.151, 0.013], [0.006, 0.017, 0.009], 0.004, skin.dim(0.7));
            if dead {
                // Впалые щёки и виски.
                l.cut([s * 0.064, 0.108, -0.045], [0.017, 0.022, 0.026], 0.02, skin.dim(0.75));
                l.cut([s * 0.08, 0.192, -0.03], [0.013, 0.022, 0.024], 0.02, skin.dim(0.85));
            }
        }
        l.rod([0.0, 0.03, 0.02], [0.0, 0.1, 0.012], 0.047, 0.047, 0.03, skin);
        // Надбровья и нос.
        let brow = if woman { 0.0080 } else { 0.0105 };
        l.rod([-0.036, 0.177, -0.072], [0.036, 0.177, -0.072], brow, brow, 0.018, skin);
        l.rod([0.0, 0.168, -0.079], [0.0, 0.129, -0.094 - 0.004 * nose], 0.0062, 0.0098 * nose, 0.012, skin);
        l.ball([0.0, 0.1265, -0.094 - 0.005 * nose], [0.0112 * nose, 0.009, 0.0105], 0.006, skin);
        for s in [-1.0, 1.0] {
            l.ball([s * 0.0105 * nose, 0.1235, -0.087], [0.007, 0.0065, 0.009], 0.006, skin);
            l.cut([s * 0.031, 0.158, -0.093], [0.0185, if dead { 0.0135 } else { 0.011 }, if dead { 0.022 } else { 0.019 }], 0.01, skin);
            l.ball([s * 0.031, 0.1575, if dead { -0.062 } else { -0.0645 }], [0.0135; 3], 0.002, skin);
        }
        let hair = Ink::new(self.hair.1, Stuff::Hair);
        if self.beard() {
            l.ball([0.0, 0.07 - jaw, -0.042], [0.05 * wide, 0.034, 0.05], 0.004, hair).rag(0.007);
            for s in [-1.0, 1.0] {
                l.rod([s * 0.066 * wide, 0.15, 0.0], [s * 0.042, 0.08 - jaw, -0.03], 0.012, 0.02, 0.006, hair).rag(0.006);
                l.rod([s * 0.002, 0.1125, -0.0855], [s * 0.026, 0.098, -0.075], 0.0058, 0.004, 0.003, hair).rag(0.002);
            }
        }
        if dead {
            // Открытый рот с зубами, кровь на подбородке.
            l.cut([0.0, 0.087, -0.084], [0.026, 0.0165, 0.03], 0.006, PIT);
            for k in 0..if l.crisp { 0 } else { 6 } {
                let x = (k as f32 - 2.5) * 0.0078;
                let z = -0.083 + x * x * 14.0;
                if (k + self.seed as i32) % 5 != 0 {
                    l.slab([x, 0.0985, z], [0.0033, 0.006, 0.003], 0.0015, 0.0, BONE.dim(0.9));
                }
                if (k + self.seed as i32) % 4 != 1 {
                    l.slab([x, 0.0745, z + 0.002], [0.0032, 0.0055, 0.003], 0.0015, 0.0, BONE.dim(0.75));
                }
            }
            l.dye([0.004, 0.06, -0.08], [0.03, 0.036, 0.04], BLOOD).rag(0.022);
            if self.seed as i32 % 3 == 0 {
                // Щека сорвана до зубов.
                l.cut([0.045, 0.09, -0.06], [0.02, 0.02, 0.024], 0.004, MEAT).rag(0.012);
            }
        } else {
            // Губы, между ними складка, под ними ямка подбородка.
            let full = if woman { 1.25 } else { 1.0 };
            l.ball([0.0, 0.0985, -0.0755], [0.024, 0.017, 0.0105], 0.012, skin);
            for s in [-1.0, 1.0] {
                l.ball([s * 0.0055, 0.1003, -0.0838], [0.0118, 0.0040 * full, 0.0046 * full], 0.0045, skin);
            }
            l.ball([0.0, 0.0922, -0.0832], [0.0130, 0.0046 * full, 0.0050 * full], 0.0045, skin);
        }
        self.hat(l, hair, jaw);
        if self.blind {
            // Бинт вокруг головы, узел сзади, на глазах проступила кровь.
            let band = Ink::new([0.50, 0.48, 0.42], Stuff::Cloth);
            let ring: [[f32; 3]; 14] = std::array::from_fn(|k| {
                let a = k as f32 * std::f32::consts::TAU / 14.0;
                [a.sin() * 0.079 * wide, 0.163 + a.cos() * 0.010, 0.012 + a.cos() * 0.098]
            });
            for k in 0..14 {
                let (a, b) = (ring[k], ring[(k + 1) % 14]);
                for y in [-0.013, 0.013] {
                    l.rod([a[0], a[1] + y, a[2]], [b[0], b[1] + y, b[2]], 0.0165, 0.0165, 0.004, band);
                }
            }
            l.ball([0.0, 0.170, 0.122], [0.022, 0.018, 0.016], 0.004, band.dim(0.85));
            for s in [-1.0, 1.0] {
                l.rod([s * 0.008, 0.165, 0.128], [s * 0.028, 0.07, 0.125], 0.010, 0.013, 0.003, band.dim(0.85)).rag(0.004);
                l.dye([s * 0.031, 0.160, -0.095], [0.022, 0.019, 0.03], BLOOD).rag(0.012);
                l.dye([s * 0.034, 0.115, -0.08], [0.009, 0.045, 0.03], DRY).rag(0.008);
            }
        }
    }

    /// Лицо мельче, челюсть и надбровья мягче.
    fn woman(&self) -> bool {
        matches!(self.seed as i32, 7 | 12 | 22 | 33)
    }

    fn beard(&self) -> bool {
        matches!(self.seed as i32, 3 | 14 | 20 | 23)
    }

    /// Волосы и головные уборы.
    fn hat(&self, l: &mut Lumps, hair: Ink, jaw: f32) {
        let crop = |l: &mut Lumps| {
            l.ball([0.0, 0.217, 0.029], [0.081, 0.081, 0.093], 0.004, hair).rag(0.005);
            l.ball([0.0, 0.165, 0.06], [0.074, 0.075, 0.06], 0.004, hair).rag(0.005);
        };
        // Из-под шапки волосы видны только сзади.
        let nape = |l: &mut Lumps| {
            l.ball([0.0, 0.16, 0.055], [0.076, 0.07, 0.064], 0.004, hair).rag(0.005);
        };
        match self.hair.0 {
            Hair::Bald => {}
            Hair::Short => {
                crop(l);
                l.ball([0.012, 0.262, -0.03], [0.05, 0.022, 0.04], 0.012, hair).rag(0.006);
            }
            Hair::Long => {
                l.ball([0.0, 0.215, 0.03], [0.084, 0.085, 0.096], 0.004, hair).rag(0.006);
                l.rod([0.0, 0.17, 0.07], [0.0, 0.03, 0.082], 0.066, 0.052, 0.02, hair).rag(0.008);
                for s in [-1.0, 1.0] {
                    l.rod([s * 0.071, 0.21, -0.012], [s * 0.074, 0.06, 0.015], 0.018, 0.011, 0.01, hair).rag(0.006);
                }
            }
            Hair::Tail => {
                crop(l);
                l.ball([0.0, 0.225, 0.118], [0.024, 0.024, 0.02], 0.006, hair);
                l.rod([0.0, 0.215, 0.135], [0.0, 0.07, 0.125], 0.026, 0.014, 0.01, hair).rag(0.007);
                l.ball([0.0, 0.222, 0.114], [0.017, 0.017, 0.017], 0.0, Ink::new([0.2, 0.03, 0.03], Stuff::Cloth));
            }
            Hair::Scarf(c) => {
                let cloth = Ink::new(c, Stuff::Cloth);
                l.ball([0.0, 0.205, 0.028], [0.09, 0.1, 0.102], 0.002, cloth);
                l.ball([0.0, 0.12, 0.05], [0.086, 0.1, 0.08], 0.02, cloth);
                for s in [-1.0, 1.0] {
                    l.rod([s * 0.076, 0.18, -0.02], [s * 0.03, 0.045, -0.052], 0.017, 0.014, 0.01, cloth);
                }
                l.ball([0.0, 0.035, -0.06], [0.022, 0.016, 0.016], 0.008, cloth);
                let skin = Ink::new(self.skin, if self.alive { Stuff::Face } else { Stuff::Dead });
                l.cut([0.0, 0.15, -0.12], [0.052, 0.072, 0.045], 0.004, skin);
            }
            Hair::Cap(c) => {
                nape(l);
                let cloth = Ink::new(c, Stuff::Cloth);
                l.ball([0.0, 0.228, 0.016], [0.088, 0.075, 0.1], 0.002, cloth);
                l.ball([0.0, 0.212, 0.016], [0.093, 0.02, 0.105], 0.004, cloth.dim(0.7));
            }
            Hair::Helmet(c) => {
                nape(l);
                let shell = Ink::new(c, Stuff::Paint).rough(0.7);
                l.ball([0.0, 0.238, 0.018], [0.104, 0.088, 0.118], 0.002, shell);
                l.ball([0.0, 0.207, 0.014], [0.109, 0.011, 0.124], 0.006, shell);
                for s in [-1.0, 1.0] {
                    l.rod([s * 0.079, 0.19, -0.006], [s * 0.04, 0.056 - jaw, -0.05], 0.0055, 0.0055, 0.0, Ink::new([0.03, 0.028, 0.02], Stuff::Cloth));
                }
            }
            Hair::Peak(c) => {
                nape(l);
                let cloth = Ink::new(c, Stuff::Cloth);
                l.ball([0.0, 0.232, 0.016], [0.087, 0.045, 0.1], 0.002, Ink::new([0.16, 0.018, 0.015], Stuff::Cloth));
                l.ball([0.0, 0.264, 0.014], [0.11, 0.024, 0.122], 0.008, cloth);
                l.ball([0.0, 0.212, -0.084], [0.06, 0.006, 0.04], 0.002, Ink::new([0.012, 0.012, 0.013], Stuff::Rubber).rough(0.25)).tip(0.35, 0.0, 0.0);
                l.ball([0.0, 0.246, -0.086], [0.011, 0.013, 0.006], 0.0, Ink::new([0.5, 0.36, 0.12], Stuff::Steel));
            }
            Hair::Ushanka(c) => {
                let fur = Ink::new([0.09, 0.055, 0.03], Stuff::Hair);
                l.ball([0.0, 0.232, 0.02], [0.096, 0.076, 0.106], 0.002, Ink::new(c, Stuff::Cloth));
                l.ball([0.0, 0.162, 0.062], [0.082, 0.07, 0.066], 0.004, fur).rag(0.008);
                l.slab([0.0, 0.232, -0.068], [0.072, 0.032, 0.022], 0.02, 0.006, fur).rag(0.008);
                for s in [-1.0, 1.0] {
                    l.rod([s * 0.086, 0.2, 0.016], [s * 0.08, 0.1, 0.012], 0.023, 0.019, 0.006, fur).rag(0.008);
                }
            }
        }
    }

    fn arm(&self, l: &mut Lumps, s: f32) {
        let (w, top, skin) = (self.slim, self.cuff(), self.skin());
        l.ball([0.0, -0.018, 0.0], [0.049 * w, 0.056, 0.05 * w], 0.0, top);
        if self.sleeve != Sleeve::Long {
            l.rod([0.0, -0.02, 0.0], [0.0, -ARM, 0.0], 0.046 * w, 0.036 * w, 0.02, skin);
            l.ball([0.0, -0.13, -0.008], [0.043 * w, 0.08, 0.045 * w], 0.03, skin);
        }
        let end = match self.sleeve {
            Sleeve::None => 0.0,
            Sleeve::Short => 0.17,
            Sleeve::Long => ARM + 0.02,
        };
        if end > 0.0 {
            l.rod([0.0, -0.022, 0.0], [0.0, -end, 0.0], 0.052 * w, if self.sleeve == Sleeve::Short { 0.058 } else { 0.05 } * w, 0.02, top);
            if self.sleeve == Sleeve::Short {
                l.chop([0.0, -end - 0.045, 0.0], [0.2, 0.05, 0.2], top).rag(0.012);
                l.rod([0.0, -0.1, 0.0], [0.0, -ARM, 0.0], 0.041 * w, 0.036 * w, 0.0, skin);
            }
        }
        if self.over == Over::Puffer {
            for k in 0..4 {
                l.ball([0.0, -0.035 - k as f32 * 0.07, 0.0], [0.066 * w, 0.045, 0.066 * w], 0.006, top);
            }
        }
        if let Over::Stripes(c) = self.over {
            for z in [-0.012, 0.012] {
                l.dye_slab([s * 0.06, -0.14, z], [0.04, 0.2, 0.0045], Ink::new(c, Stuff::Cloth));
            }
        }
        if !self.alive && (self.seed as i32 + s as i32) % 3 == 0 {
            // Дыра в рукаве, под ней укус.
            l.cut([s * 0.045, -0.15, -0.025], [0.026, 0.04, 0.03], 0.006, MEAT).rag(0.014);
            l.dye([s * 0.04, -0.19, -0.02], [0.05, 0.08, 0.05], DRY).rag(0.04);
        }
    }

    fn fore(&self, l: &mut Lumps, s: f32) {
        let (w, top, skin) = (self.slim, self.cuff(), self.skin());
        let torn = !self.alive && self.sleeve == Sleeve::Long && (self.seed as i32 * 2 + s as i32) % 3 == 0;
        let thin = if self.sleeve == Sleeve::Long && !torn { 0.84 } else { 1.0 };
        l.ball([0.0, 0.0, 0.006], [0.037 * w, 0.04, 0.038 * w], 0.0, skin);
        l.rod([0.0, 0.0, 0.0], [0.0, -0.22, 0.0], 0.038 * w * thin, 0.026 * w, 0.015, skin);
        l.ball([0.0, -0.07, 0.004], [0.041 * w * thin, 0.075, 0.043 * w * thin], 0.02, skin);
        if self.sleeve == Sleeve::Long {
            let end = if torn { 0.1 } else { 0.215 };
            l.rod([0.0, 0.015, 0.0], [0.0, -end - 0.03, 0.0], 0.05 * w, 0.041 * w, 0.01, top);
            if self.over == Over::Puffer && !torn {
                for k in 0..3 {
                    l.ball([0.0, -0.02 - k as f32 * 0.068, 0.0], [0.06 * w, 0.043, 0.06 * w], 0.006, top);
                }
            }
            let (deep, rag) = if l.crisp { (0.12, 0.016) } else { (0.05, 0.03) };
            l.chop([0.0, -end - 0.01 - deep, 0.0], [0.2, deep, 0.2], top).rag(if self.alive { 0.0 } else { rag });
            l.rod([0.0, -end + 0.02, 0.0], [0.0, -0.235, 0.0], 0.032 * w, 0.025 * w, 0.0, skin);
        }
        // У людей кисть отдельная, с запястьем: её ставит `bodies`.
        if !self.alive {
            hand(l, s, skin, 0.55, true);
            l.dye([0.0, -0.36, -0.01], [0.05, 0.075, 0.06], BLOOD).rag(0.05);
            l.dye([0.0, -0.15, -0.03], [0.03, 0.06, 0.04], DRY).rag(0.04);
        }
    }

    fn thigh(&self, l: &mut Lumps, s: f32) {
        let (w, legs) = (self.slim, self.legs());
        l.ball([0.0, 0.0, 0.0], [0.084 * w, 0.085, 0.088 * w], 0.0, legs);
        l.rod([0.0, -0.02, 0.0], [0.0, -THIGH, 0.0], 0.083 * w, 0.058 * w, 0.03, legs);
        l.ball([0.0, -THIGH, -0.012], [0.055 * w, 0.06, 0.058 * w], 0.03, legs);
        if let Over::Stripes(c) = self.over {
            for z in [-0.014, 0.014] {
                l.dye_slab([s * 0.09, -0.2, z], [0.06, 0.4, 0.005], Ink::new(c, Stuff::Cloth));
            }
        }
        if self.leg == Leg::Torn && s > 0.0 {
            // Мясо висит, штанина в крови до пояса.
            l.cut([0.035, -0.20, -0.06], [0.050, 0.12, 0.045], 0.008, MEAT).rag(0.022);
            l.rod([0.02, -0.12, -0.035], [0.022, -0.32, -0.035], 0.014, 0.014, 0.0, BONE);
            l.dye([0.02, -0.24, -0.03], [0.12, 0.23, 0.12], BLOOD).rag(0.06);
        } else if !self.alive && (self.seed as i32 + s as i32) % 4 == 1 {
            l.cut([s * 0.03, -0.24, -0.07], [0.034, 0.055, 0.03], 0.006, MEAT).rag(0.018);
            l.dye([s * 0.03, -0.3, -0.06], [0.05, 0.1, 0.06], DRY).rag(0.05);
        }
    }

    fn shin(&self, l: &mut Lumps, s: f32) {
        let (w, legs, skin) = (self.slim, self.legs(), self.skin());
        let bare = self.shoes.is_none();
        l.ball([0.0, 0.0, 0.0], [0.052 * w, 0.055, 0.054 * w], 0.0, legs);
        // Нога под штаниной.
        l.rod([0.0, -0.1, 0.008], [0.0, -0.41, 0.012], 0.047 * w, 0.032, 0.02, skin);
        l.ball([0.0, -0.11, 0.022], [0.045 * w, 0.095, 0.05 * w], 0.03, legs);
        let torn = !self.alive && (self.seed as i32 + s as i32) % 3 == 0;
        let end = if torn { 0.2 } else if bare { 0.33 } else { 0.4 };
        l.rod([0.0, 0.0, 0.0], [0.0, -end - 0.03, 0.008], 0.058 * w, 0.056 * w, 0.02, legs);
        let deep = if l.crisp { 0.12 } else { 0.05 };
        l.chop([0.0, -end - 0.01 - deep, 0.0], [0.2, deep, 0.2], legs).rag(if self.alive { 0.0 } else { 0.03 });
        l.rod([0.0, -end + 0.02, 0.01], [0.0, -0.42, 0.012], 0.038, 0.031, 0.0, skin);
        if s > 0.0 {
            match self.leg {
                Leg::Whole => {}
                Leg::Cast => {
                    let plaster = Ink::new([0.55, 0.54, 0.50], Stuff::Paint).rough(0.95);
                    l.rod([0.0, 0.01, 0.0], [0.0, -0.40, 0.010], 0.071, 0.062, 0.006, plaster).rag(0.003);
                    l.dye([0.03, -0.10, -0.05], [0.05, 0.07, 0.05], DRY).rag(0.04);
                }
                Leg::Torn => {
                    l.dye([0.0, -0.16, 0.0], [0.11, 0.24, 0.11], BLOOD).rag(0.08);
                    l.cut([0.028, -0.15, -0.035], [0.028, 0.07, 0.030], 0.006, MEAT).rag(0.016);
                }
            }
        }
    }

    /// Ботинок или босая ступня. up — на сколько начало части ниже колена.
    fn foot(&self, l: &mut Lumps, s: f32, up: f32) {
        let skin = self.skin();
        let at = |x: f32, y: f32, z: f32| [x, y + up, z];
        if self.leg == Leg::Cast && s > 0.0 {
            l.rod(at(0.0, -0.40, 0.012), at(0.0, -0.435, -0.055), 0.058, 0.050, 0.02, Ink::new([0.55, 0.54, 0.50], Stuff::Paint).rough(0.95));
        }
        match self.shoes {
            Some(c) => {
                let shoe = Ink::new(c, Stuff::Rubber).rough(0.55);
                l.rod(at(0.0, -0.375, 0.012), at(0.0, -0.43, 0.012), 0.046, 0.044, 0.01, shoe);
                l.ball(at(0.0, -0.43, -0.055), [0.044, 0.04, 0.105], 0.03, shoe);
                l.ball(at(0.0, -0.435, 0.022), [0.041, 0.043, 0.05], 0.02, shoe);
                l.slab(at(0.0, -0.467, -0.03), [0.045, 0.013, 0.125], 0.012, 0.004, SOLE);
                // Шнурки.
                for k in 0..4 {
                    let (y, z) = (-0.392 - k as f32 * 0.006, -0.03 - k as f32 * 0.018);
                    l.rod(at(-0.018, y, z), at(0.018, y, z), 0.0035, 0.0035, 0.0, SOLE.dim(3.0));
                }
            }
            None => {
                l.ball(at(0.0, -0.405, 0.012), [0.032, 0.034, 0.033], 0.02, skin);
                l.rod(at(0.0, -0.41, 0.015), at(0.0, -0.452, -0.08), 0.033, 0.024, 0.03, skin);
                l.ball(at(0.0, -0.445, 0.025), [0.029, 0.03, 0.032], 0.02, skin);
                for k in 0..5 {
                    let x = (k as f32 - 2.0) * 0.0145;
                    l.rod(at(x * 0.9, -0.462, -0.085), at(x, -0.467, -0.118 + (k as f32 - if s < 0.0 { 4.0 } else { 0.0 }).abs() * 0.005), 0.0095, 0.008, 0.005, skin);
                }
                l.dye(at(0.0, -0.47, -0.03), [0.06, 0.03, 0.14], Ink::new([0.05, 0.04, 0.028], Stuff::Flesh)).rag(0.03);
            }
        }
    }
}

/// Кисть под запястьем. curl — насколько согнуты пальцы, 0 — ладонь прямая, 1.6 — кулак. s: −1 левая, 1 правая.
pub fn hand(l: &mut Lumps, s: f32, skin: Ink, curl: f32, claw: bool) {
    if !claw {
        return palm(l, s, skin, curl);
    }
    l.rod([0.0, -0.205, 0.0], [0.0, -0.25, 0.0], 0.025, 0.026, 0.012, skin);
    l.slab([0.0, -0.288, 0.0], [0.0145, 0.044, 0.04], 0.013, 0.016, skin);
    let nail = Ink::new([0.05, 0.04, 0.025], Stuff::Rubber);
    // Пальцы сгибаются к ладони, она смотрит на тело.
    for k in 0..4 {
        let z = -0.03 + k as f32 * 0.0195;
        let long = [0.036, 0.041, 0.039, 0.031][k];
        let spread = (k as f32 - 1.5) * 0.14;
        let mut p = [0.0, -0.325, z];
        let mut a = 0.12 + (k as f32 * 2.3).sin().abs() * 0.3;
        for j in 0..3 {
            let len = long * [1.0, 0.72, 0.6][j];
            let q = [p[0] - s * a.sin() * len, p[1] - a.cos() * len, p[2] + spread * len];
            let r = [0.0095, 0.0085, 0.0075][j];
            l.rod(p, q, r, r * 0.92, 0.004, skin);
            if j == 2 {
                l.ball([q[0] + s * a.cos() * 0.0045, q[1] - a.sin() * 0.002 - 0.002, q[2]], [0.005, 0.007, 0.0055], 0.001, nail);
            }
            p = q;
            a += curl * [0.75, 0.95, 0.6][j];
        }
    }
    let (b, c) = ([-s * 0.012, -0.295, -0.052], [-s * (0.016 + 0.022 * curl.min(1.0)), -0.328, -0.056 + 0.016 * curl.min(1.0)]);
    l.rod([0.0, -0.262, -0.026], b, 0.0145, 0.0115, 0.01, skin);
    l.rod(b, c, 0.0108, 0.009, 0.004, skin);
}

/// Кисть живого человека: костяшки, сухожилия, подушечки ладони, ногти. Пальцы раздельные.
fn palm(l: &mut Lumps, s: f32, skin: Ink, curl: f32) {
    if !crate::canvas::phone() {
        l.fine = 0.7;
    }
    let nail = Ink::new([skin.color[0] * 1.22, skin.color[1] * 1.2, skin.color[2] * 1.18], Stuff::Flesh).rough(0.3);
    let red = Ink::new([skin.color[0] * 0.98, skin.color[1] * 0.78, skin.color[2] * 0.74], Stuff::Flesh);
    l.rod([0.0, -0.238, 0.0], [0.0, -0.258, 0.0], 0.0235, 0.025, 0.012, skin);
    l.slab([0.0, -0.287, 0.001], [0.0125, 0.042, 0.038], 0.012, 0.018, skin);
    // Подушечки у большого пальца и под мизинцем.
    l.ball([-s * 0.010, -0.282, -0.022], [0.013, 0.027, 0.017], 0.010, skin);
    l.ball([-s * 0.008, -0.284, 0.024], [0.011, 0.030, 0.013], 0.010, skin);
    let z = |k: usize| -0.0305 + k as f32 * 0.0202;
    for k in 0..4 {
        // Сухожилие от запястья к костяшке.
        l.rod([s * 0.010, -0.258, z(k) * 0.45], [s * 0.0125, -0.3175, z(k)], 0.003, 0.0045, 0.009, skin);
    }
    for k in 0..4 {
        let z = z(k);
        let long = [0.037, 0.042, 0.039, 0.030][k];
        let thick = [1.0, 1.04, 1.0, 0.86][k];
        let drop = [0.002, 0.0, 0.002, 0.007][k];
        let mut p = [s * 0.001, -0.325 + drop, z];
        // Согнутые пальцы чуть сходятся к середине ладони.
        let lean = -(k as f32 - 1.4) * 0.05 * curl.min(1.5);
        let mut a = 0.12_f32;
        l.ball([s * 0.0045, p[1] + 0.002, z], [0.0098 * thick, 0.0108, 0.0094 * thick], 0.006, skin);
        for j in 0..3 {
            let len = long * [1.0, 0.70, 0.58][j];
            let q = [p[0] - s * a.sin() * len, p[1] - a.cos() * len, p[2] + lean * len];
            let r = [0.0090, 0.0081, 0.0072][j] * thick;
            l.rod(p, q, r, r * 0.94, 0.0016, skin);
            // Наружу от сгиба: там сустав и ноготь.
            let back = |t: f32, h: f32| [p[0] + (q[0] - p[0]) * t + s * a.cos() * h, p[1] + (q[1] - p[1]) * t - a.sin() * h, p[2] + (q[2] - p[2]) * t];
            if j < 2 {
                let c = back(1.0, r * 0.22);
                l.ball(c, [r * 1.02; 3], 0.003, skin);
                l.dye(back(1.0, r * 1.1), [0.0055; 3], red).rag(0.002);
            } else {
                l.ball(back(0.80, r * 0.80), [0.0024, 0.0068, 0.0050 * thick], 0.0006, nail).tip(0.0, 0.0, -s * a);
            }
            p = q;
            a += curl * [0.75, 0.95, 0.6][j];
        }
    }
    // Большой палец: в кулаке ложится поперёк остальных.
    let bent = (curl - 1.5).clamp(0.0, 0.5) * 2.0;
    let mix = |a: [f32; 3], b: [f32; 3]| std::array::from_fn(|i| a[i] + (b[i] - a[i]) * bent);
    let k = curl.min(1.0);
    let b: [f32; 3] = mix([-s * 0.014, -0.292, -0.051], [-s * 0.030, -0.302, -0.047]);
    let c: [f32; 3] = mix([-s * (0.016 + 0.018 * k), -0.324, -0.058 + 0.012 * k], [-s * 0.043, -0.334, -0.033]);
    let d: [f32; 3] = mix([-s * (0.020 + 0.030 * k), -0.348, -0.055 + 0.022 * k], [-s * 0.045, -0.345, -0.006]);
    l.rod([-s * 0.004, -0.262, -0.026], b, 0.0140, 0.0118, 0.010, skin);
    l.rod(b, c, 0.0108, 0.0098, 0.003, skin);
    l.ball(c, [0.0104; 3], 0.003, skin);
    l.rod(c, d, 0.0098, 0.0082, 0.002, skin);
    let out = if bent > 0.5 { [-s * 0.0072, -0.001, 0.0] } else { [-s * 0.001, -0.002, -0.0070] };
    let at: [f32; 3] = std::array::from_fn(|i| c[i] + (d[i] - c[i]) * 0.72 + out[i]);
    l.ball(at, if bent > 0.5 { [0.0024, 0.0052, 0.0075] } else { [0.0055, 0.0075, 0.0024] }, 0.0006, nail);
}

/// Лужа крови: плоское пятно с неровным краем.
pub fn pool(seed: f32) -> Solid {
    const SIDES: u32 = 40;
    let mut s = Solid::default();
    s.at.push(Vec3::ZERO);
    for ring in [0.8, 1.0f32] {
        for k in 0..SIDES {
            let (y, x) = (k as f32 / SIDES as f32 * std::f32::consts::TAU).sin_cos();
            let r = 0.42 + 0.16 * noise(Vec3::new(x * 1.6 + seed * 9.0, y * 1.6, 0.5)) + 0.05 * noise(Vec3::new(x * 6.0, y * 6.0, seed));
            s.at.push(Vec3::new(x * r * ring * 1.25, if ring == 1.0 { -0.006 } else { 0.0 }, y * r * ring));
        }
    }
    s.normal = vec![Vec3::Y; s.at.len()];
    s.ink = (0..s.at.len()).map(|k| Ink::new([0.05, 0.003, 0.003], Stuff::Wet).rough(0.14).dim(if k as u32 > SIDES { 0.6 } else { 1.0 })).collect();
    for k in 0..SIDES {
        let (a, b) = (1 + k, 1 + (k + 1) % SIDES);
        s.index.extend([0, b, a, a, b, b + SIDES, a, b + SIDES, a + SIDES]);
    }
    s
}

/// Подробностей у фигуры: вблизи, в десятке шагов, поодаль и вдали.
pub const LODS: usize = 4;
/// Наряд целиком, от ближней ступени к дальней. Стопы отдельные у первых двух.
pub fn body(set: usize) -> [[Solid; PARTS]; LODS] {
    let d = &ALL_DRESS[set];
    [0, 1, 2, 3].map(|lod| {
        ALL.map(|p| {
            if lod > 1 && matches!(p, Part::FootL | Part::FootR) {
                return Solid::default();
            }
            let neat = |s| d.neat(s);
            if lod == 3 {
                // Дальше полусотни метров треугольник такого размера меньше точки экрана.
                return neat(d.part(p, true).mesh(match p {
                    Part::Head | Part::ForeL | Part::ForeR => 0.03,
                    Part::Pelvis | Part::Chest => 0.05,
                    _ => 0.04,
                }));
            }
            let step = match p {
                Part::Head => 0.0058,
                Part::ForeL | Part::ForeR => 0.0066,
                Part::Pelvis | Part::Chest => 0.0098,
                _ => 0.0092,
            } * if crate::canvas::phone() { 1.35 } else { 1.0 };
            if lod == 1 && crate::canvas::phone() {
                return Solid::default();
            }
            neat(d.part(p, lod > 1).mesh(step * [1.0, 1.5, 2.3][lod]))
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Фигуры картинками за секунды, без игры: `FIGURES=папка SETS=0,3 VIEW=body|face|hand cargo test --release -p night-siege --features dev figures_to_files -- --ignored`.
    #[test]
    #[ignore]
    fn figures_to_files() {
        let Ok(dir) = std::env::var("FIGURES") else { return };
        let old = std::env::var("OLD").is_ok();
        let view = std::env::var("VIEW").unwrap_or("body".into());
        for set in std::env::var("SETS").unwrap_or("0".into()).split(',').map(|k| k.parse::<usize>().unwrap()) {
            let now = std::time::Instant::now();
            let parts: Vec<Solid> = if old { body(set)[0].to_vec() } else { ALL.map(|p| rich::part(set, p)).to_vec() };
            let faces: usize = parts.iter().map(|p| p.index.len() / 3).sum();
            println!("наряд {set}: {faces} граней, {} мс, по частям {:?}", now.elapsed().as_millis(), parts.iter().map(|p| p.index.len() / 3000).collect::<Vec<_>>());
            let place = |p: Part| {
                let s = if matches!(p, Part::ArmL | Part::ForeL | Part::ThighL | Part::ShinL | Part::FootL) { -1.0 } else { 1.0 };
                let (hip, chest) = (HIP, HIP + SPINE);
                Vec3::from(match p {
                    Part::Pelvis => [0.0, hip, 0.0],
                    Part::Chest => [0.0, chest, 0.0],
                    Part::Head => [0.0, chest + NECK, 0.0],
                    Part::ArmL | Part::ArmR => [s * SHOULDER[0], chest + SHOULDER[1], 0.0],
                    Part::ForeL | Part::ForeR => [s * SHOULDER[0], chest + SHOULDER[1] - ARM, 0.0],
                    Part::ThighL | Part::ThighR => [s * LEG, hip, 0.0],
                    Part::ShinL | Part::ShinR => [s * LEG, hip - THIGH, 0.0],
                    Part::FootL | Part::FootR => [s * LEG, hip - THIGH - CALF, 0.0],
                })
            };
            let (w, h, mid, tall, turn) = match view.as_str() {
                "face" => (900usize, 900usize, Vec3::new(0.0, HIP + SPINE + NECK + 0.14, 0.0), 0.36, 0.45f32),
                "hand" => (900, 900, Vec3::new(0.18, 0.80, 0.0), 0.42, 0.9),
                "chest" => (900, 900, Vec3::new(0.0, 1.24, 0.0), 0.62, 0.4),
                _ => (800, 1500, Vec3::new(0.0, 0.90, 0.0), 1.95, 0.4),
            };
            let (sin, cos) = turn.sin_cos();
            // Камера смотрит на лицо: лицо глядит на −Z.
            let see = |v: Vec3| Vec3::new(-(v.x * cos - v.z * sin), v.y, v.x * sin + v.z * cos);
            let mut depth = vec![f32::MAX; w * h];
            let mut out = vec![[0.62f32, 0.66, 0.70]; w * h];
            let sun = Vec3::new(-0.55, 0.65, -0.55).normalize();
            for (p, solid) in ALL.iter().zip(&parts) {
                for t in solid.index.chunks(3) {
                    let v: [(Vec3, Vec3, Ink); 3] = std::array::from_fn(|k| {
                        let i = t[k] as usize;
                        let q = see(solid.at[i] + place(*p) - mid) / tall * h as f32;
                        (Vec3::new(q.x + w as f32 * 0.5, h as f32 * 0.5 - q.y, q.z), see(solid.normal[i]), solid.ink[i])
                    });
                    let area = (v[1].0 - v[0].0).truncate().perp_dot((v[2].0 - v[0].0).truncate());
                    if area.abs() < 1e-6 {
                        continue;
                    }
                    let lo = v[0].0.min(v[1].0).min(v[2].0).floor().max(Vec3::ZERO);
                    let hi = v[0].0.max(v[1].0).max(v[2].0).ceil();
                    for y in lo.y as usize..(hi.y.max(0.0) as usize).min(h) {
                        for x in lo.x as usize..(hi.x.max(0.0) as usize).min(w) {
                            let c = bevy::math::Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                            let e = |a: Vec3, b: Vec3| (b - a).truncate().perp_dot(c - a.truncate()) / area;
                            let k = [e(v[1].0, v[2].0), e(v[2].0, v[0].0), e(v[0].0, v[1].0)];
                            let z = k[0] * v[0].0.z + k[1] * v[1].0.z + k[2] * v[2].0.z;
                            if k.iter().any(|k| *k < 0.0) || z >= depth[y * w + x] {
                                continue;
                            }
                            depth[y * w + x] = z;
                            let n = (v[0].1 * k[0] + v[1].1 * k[1] + v[2].1 * k[2]).normalize_or(Vec3::Y);
                            let light = n.dot(sun).max(0.0) * 2.4 + 0.55 + 0.45 * n.y;
                            out[y * w + x] = std::array::from_fn(|i| (v[0].2.color[i] * k[0] + v[1].2.color[i] * k[1] + v[2].2.color[i] * k[2]) * light);
                        }
                    }
                }
            }
            let mut file = format!("P6\n{w} {h}\n255\n").into_bytes();
            file.extend(out.iter().flatten().map(|c| (c.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0) as u8));
            std::fs::write(format!("{dir}/{view}-{set}{}.ppm", if old { "-old" } else { "" }), file).unwrap();
        }
    }

    /// Наряд вплотную того же размера, что ближняя ступень, и не тяжелее предела.
    #[test]
    fn close_figures_match_near_ones() {
        for set in [0, 8, POLICE, HEAVY, SHARP, PEOPLE] {
            let near = &body(set)[0];
            let mut faces = 0;
            for (k, p) in ALL.into_iter().enumerate() {
                let close = rich::part(set, p);
                faces += close.index.len() / 3;
                assert!(close.at.iter().chain(&close.normal).all(|v| v.is_finite()), "наряд {set}, {p:?}");
                let low = |s: &Solid| s.at.iter().fold(9.0f32, |a, v| a.min(v.y));
                let high = |s: &Solid| s.at.iter().fold(-9.0f32, |a, v| a.max(v.y));
                // Волосы торчат, шея и подол чуть длиннее.
                assert!((low(&close) - low(&near[k])).abs() < 0.13 && (high(&close) - high(&near[k])).abs() < 0.08, "наряд {set}, {p:?}");
            }
            println!("наряд {set}: вплотную {faces}, дальше {:?}", body(set).map(|l| l.iter().map(|p| p.index.len() / 3).sum::<usize>()));
            assert!(faces < 250_000, "наряд {set}: {faces}");
        }
    }

    /// Каждая часть не пустая и не вылезает за рост человека; рук и ног хватает на рост 1,8 м.
    #[test]
    fn parts_fit_a_person() {
        for set in 0..SETS {
            let all = body(set);
            for part in all[2][..BODY].iter().chain(&all[3][..BODY]).chain(&all[0][BODY..]).chain(&all[1]) {
                assert!(part.at.len() > 40);
                assert!(part.at.iter().all(|p| p.abs().max_element() < 0.6));
            }
            let faces = |lod: usize| all[lod].iter().map(|p| p.index.len() / 3).sum::<usize>();
            assert!(faces(3) * 3 < faces(2) && faces(2) * 2 < faces(1) && faces(1) * 2 < faces(0), "наряд {set}: {:?}", [0, 1, 2, 3].map(faces));
        }
        // Подошва на одной высоте и у отдельной стопы, и у голени с ботинком.
        let all = body(0);
        let low = |s: &Solid| s.at.iter().fold(9.0f32, |a, p| a.min(p.y));
        for foot in [low(&all[0][Part::FootL as usize]) - CALF, low(&all[1][Part::FootL as usize]) - CALF, low(&all[2][Part::ShinL as usize])] {
            assert!((HIP - THIGH + foot).abs() < 0.02, "подошва на {}", HIP - THIGH + foot);
        }
    }
}
