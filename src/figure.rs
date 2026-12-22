//! Как выглядят тела улья и люди: части тела от сустава до сустава, одежда, лица, раны.
//! Фигура смотрит на −Z, начало каждой части — её сустав, конечности висят вниз.
use crate::{
    sculpt::{Lumps, noise},
    shapes::{Ink, Solid, Stuff},
};
use bevy::math::Vec3;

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
}
pub const PARTS: usize = Part::ShinR as usize + 1;
pub const ALL: [Part; PARTS] = {
    use Part::*;
    [Pelvis, Chest, Head, ArmL, ArmR, ForeL, ForeR, ThighL, ThighR, ShinL, ShinR]
};

/// Размеры скелета, метры.
pub const HIP: f32 = 0.90;
pub const THIGH: f32 = 0.42;
pub const SPINE: f32 = 0.13;
pub const NECK: f32 = 0.42;
pub const SHOULDER: [f32; 2] = [0.178, 0.338];
pub const ARM: f32 = 0.28;
pub const LEG: f32 = 0.09;
/// Середина кулака от локтя.
pub const GRIP: f32 = 0.315;

type C = [f32; 3];
const BLOOD: Ink = Ink::new([0.085, 0.005, 0.004], Stuff::Wet).rough(0.3);
const DRY: Ink = Ink::new([0.055, 0.010, 0.007], Stuff::Cloth);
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
    Scarf(C),
    Cap(C),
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
    /// Рюкзак выжившего.
    Pack(C),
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
}

const fn dress(skin: C, top: C, sleeve: Sleeve, legs: C, shoes: Option<C>, hair: (Hair, C), over: Over, slim: f32, alive: bool, seed: f32) -> Dress {
    Dress { skin, top, sleeve, legs, shoes, hair, over, slim, alive, seed }
}

/// Сколько нарядов у тел; дальше в списке люди.
pub const ROT: usize = 8;
const ALL_DRESS: [Dress; ROT + 4] = [
    // Служащий.
    dress([0.27, 0.29, 0.20], [0.46, 0.45, 0.40], Sleeve::Long, [0.035, 0.036, 0.042], Some([0.03, 0.02, 0.015]), (Hair::Short, [0.03, 0.022, 0.016]), Over::Tie([0.12, 0.012, 0.012]), 1.0, false, 1.0),
    // Спортивный костюм.
    dress([0.30, 0.28, 0.21], [0.018, 0.03, 0.075], Sleeve::Long, [0.018, 0.03, 0.075], Some([0.35, 0.34, 0.32]), (Hair::Short, [0.10, 0.07, 0.035]), Over::Stripes([0.42, 0.42, 0.40]), 1.02, false, 2.0),
    // Дорожник.
    dress([0.23, 0.24, 0.17], [0.045, 0.06, 0.09], Sleeve::Long, [0.045, 0.055, 0.075], Some([0.045, 0.03, 0.018]), (Hair::Bald, [0.0; 3]), Over::Vest, 1.1, false, 3.0),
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
    // Люди.
    dress([0.50, 0.29, 0.20], [0.075, 0.085, 0.05], Sleeve::Long, [0.045, 0.05, 0.065], Some([0.045, 0.028, 0.016]), (Hair::Short, [0.045, 0.027, 0.016]), Over::Pack([0.11, 0.085, 0.04]), 1.0, true, 9.0),
    dress([0.45, 0.26, 0.17], [0.12, 0.034, 0.024], Sleeve::Long, [0.055, 0.05, 0.042], Some([0.03, 0.025, 0.02]), (Hair::Cap([0.03, 0.035, 0.03]), [0.02, 0.015, 0.01]), Over::Pack([0.04, 0.05, 0.035]), 1.03, true, 10.0),
    dress([0.56, 0.36, 0.26], [0.042, 0.066, 0.10], Sleeve::Long, [0.07, 0.06, 0.042], Some([0.06, 0.04, 0.024]), (Hair::Long, [0.20, 0.115, 0.045]), Over::Pack([0.15, 0.05, 0.03]), 0.92, true, 11.0),
    dress([0.31, 0.17, 0.10], [0.135, 0.105, 0.045], Sleeve::Long, [0.035, 0.035, 0.04], Some([0.02, 0.02, 0.02]), (Hair::Bald, [0.0; 3]), Over::Pack([0.06, 0.06, 0.055]), 1.06, true, 12.0),
];
pub const SETS: usize = ALL_DRESS.len();

impl Dress {
    fn skin(&self) -> Ink {
        Ink::new(self.skin, Stuff::Flesh)
    }
    fn top(&self) -> Ink {
        if self.over == Over::Bare { self.skin() } else { Ink::new(self.top, Stuff::Cloth) }
    }
    fn legs(&self) -> Ink {
        Ink::new(self.legs, if self.legs == self.skin { Stuff::Flesh } else { Stuff::Cloth })
    }
    fn part(&self, p: Part) -> Lumps {
        let mut l = Lumps::new(self.seed * 13.7 + p as usize as f32);
        l.fold = if self.alive { 0.0035 } else { 0.0045 };
        match p {
            Part::Pelvis => self.pelvis(&mut l),
            Part::Chest => self.chest(&mut l),
            Part::Head => self.head(&mut l),
            Part::ArmL | Part::ArmR => self.arm(&mut l, if p == Part::ArmL { -1.0 } else { 1.0 }),
            Part::ForeL | Part::ForeR => self.fore(&mut l, if p == Part::ForeL { -1.0 } else { 1.0 }),
            Part::ThighL | Part::ThighR => self.thigh(&mut l, if p == Part::ThighL { -1.0 } else { 1.0 }),
            Part::ShinL | Part::ShinR => self.shin(&mut l, if p == Part::ShinL { -1.0 } else { 1.0 }),
        }
        l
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
                l.chop([0.0, -0.145, 0.0], [0.4, 0.07, 0.4], top).rag(if self.alive { 0.003 } else { 0.03 });
                for x in [-0.07, 0.07] {
                    l.ball([x, -0.05, 0.03], [0.08 * w, 0.09, 0.088 * w], 0.004, legs);
                }
            }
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
        l.rod([0.0, 0.35, 0.012], [0.0, 0.455, -0.012], 0.058 * w, 0.05 * w, 0.03, skin);
        if bare {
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
            l.rod([-0.03, 0.375, 0.02], [0.03, 0.375, 0.02], 0.064, 0.064, 0.012, top);
            l.cut([0.0, 0.43, -0.035], [0.05, 0.06, 0.05], 0.01, skin);
            l.rod([0.0, 0.35, 0.012], [0.0, 0.455, -0.012], 0.054 * w, 0.05 * w, 0.004, skin);
            // Застёжка и карман.
            if !matches!(self.over, Over::Gown | Over::Hood) {
                l.dye_slab([0.0, 0.16, -0.12], [0.004, 0.25, 0.06], top.dim(0.45));
            }
        }
        match self.over {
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
            Over::Pack(c) => {
                let (pack, dark) = (Ink::new(c, Stuff::Cloth), Ink::new(c, Stuff::Cloth).dim(0.55));
                l.slab([0.0, 0.17, 0.195], [0.145, 0.205, 0.085], 0.05, 0.004, pack);
                l.slab([0.0, 0.09, 0.285], [0.1, 0.085, 0.035], 0.028, 0.004, dark);
                l.slab([0.0, 0.335, 0.205], [0.135, 0.045, 0.085], 0.035, 0.004, dark);
                l.rod([-0.17, 0.415, 0.2], [0.17, 0.415, 0.2], 0.05, 0.05, 0.004, Ink::new([0.10, 0.10, 0.075], Stuff::Cloth));
                for s in [-1.0, 1.0] {
                    l.rod([s * 0.1, 0.39, 0.06], [s * 0.1, 0.36, -0.07], 0.018, 0.018, 0.0, dark);
                    l.rod([s * 0.1, 0.36, -0.07], [s * 0.115, 0.15, -0.108], 0.018, 0.017, 0.0, dark);
                    l.rod([s * 0.115, 0.15, -0.108], [s * 0.15, 0.03, 0.04], 0.015, 0.013, 0.0, dark);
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
        let skin = self.skin();
        let dead = !self.alive;
        let thin = if dead { 0.9 } else { 1.0 };
        l.ball([0.0, 0.19, 0.018], [0.076, 0.094, 0.094], 0.0, skin);
        l.ball([0.0, 0.15, -0.02], [0.066, 0.08, 0.07], 0.03, skin);
        // Челюсть: у мёртвых отвисла.
        let jaw = if dead { 0.012 } else { 0.0 };
        l.ball([0.0, 0.078 - jaw, -0.038], [0.045 * thin, 0.03, 0.046], 0.03, skin);
        for s in [-1.0, 1.0] {
            l.rod([s * 0.056, 0.125, 0.005], [s * 0.03, 0.075 - jaw, -0.045], 0.017, 0.016, 0.022, skin);
            l.ball([s * 0.047, 0.128, -0.056], [0.021, 0.014, 0.022], 0.018, skin);
            l.ball([s * 0.076, 0.14, 0.018], [0.009, 0.028, 0.017], 0.006, skin);
            if dead {
                // Впалые щёки и виски.
                l.cut([s * 0.064, 0.098, -0.045], [0.017, 0.022, 0.026], 0.02, skin.dim(0.75));
                l.cut([s * 0.08, 0.185, -0.03], [0.013, 0.022, 0.024], 0.02, skin.dim(0.85));
            }
        }
        l.rod([0.0, 0.03, 0.02], [0.0, 0.1, 0.012], 0.047, 0.047, 0.03, skin);
        // Надбровья и нос.
        l.rod([-0.036, 0.166, -0.074], [0.036, 0.166, -0.074], 0.012, 0.012, 0.018, skin);
        l.rod([0.0, 0.156, -0.082], [0.0, 0.121, -0.099], 0.0075, 0.0115, 0.012, skin);
        for s in [-1.0, 1.0] {
            l.ball([s * 0.01, 0.118, -0.09], [0.0075, 0.007, 0.01], 0.006, skin);
            l.cut([s * 0.0065, 0.112, -0.1], [0.0035, 0.004, 0.006], 0.002, PIT);
            let lid = if dead { Ink::new([0.045, 0.03, 0.03], Stuff::Flesh) } else { skin.dim(0.85) };
            l.cut([s * 0.03, 0.146, -0.091], [0.018, if dead { 0.0125 } else { 0.009 }, 0.018], 0.008, lid);
            let eye = if dead { Ink::new([0.42, 0.40, 0.27], Stuff::Flesh).rough(0.35) } else { Ink::new([0.52, 0.50, 0.46], Stuff::Wet) };
            l.ball([s * 0.03, 0.146, -0.074], [0.0128; 3], 0.0, eye);
            l.dye([s * 0.03, 0.146, -0.088], if dead { [0.0035; 3] } else { [0.0062, 0.0062, 0.01] }, Ink::new(if dead { [0.10, 0.09, 0.05] } else { [0.05, 0.035, 0.02] }, Stuff::Wet));
            if self.alive {
                l.rod([s * 0.016, 0.168, -0.087], [s * 0.044, 0.169, -0.077], 0.0042, 0.003, 0.0, Ink::new(self.hair.1, Stuff::Cloth));
            }
        }
        if dead {
            // Открытый рот с зубами, кровь на подбородке.
            l.cut([0.0, 0.087, -0.084], [0.026, 0.0165, 0.03], 0.006, PIT);
            for k in 0..6 {
                let x = (k as f32 - 2.5) * 0.0078;
                let z = -0.083 + x * x * 14.0;
                if (k + self.seed as i32) % 5 != 0 {
                    l.slab([x, 0.0985, z], [0.0033, 0.006, 0.003], 0.0015, 0.0, BONE.dim(0.9));
                }
                if (k + self.seed as i32) % 4 != 1 {
                    l.slab([x, 0.0745, z + 0.002], [0.0032, 0.0055, 0.003], 0.0015, 0.0, BONE.dim(0.75));
                }
            }
            l.dye([0.004, 0.062, -0.08], [0.034, 0.042, 0.04], BLOOD).rag(0.022);
            if self.seed as i32 % 3 == 0 {
                // Щека сорвана до зубов.
                l.cut([0.045, 0.09, -0.06], [0.02, 0.02, 0.024], 0.004, MEAT).rag(0.012);
            }
            l.dye([-0.05, 0.21, -0.04], [0.03, 0.035, 0.05], Ink::new([0.13, 0.10, 0.075], Stuff::Flesh)).rag(0.03);
        } else {
            let lip = Ink::new([self.skin[0] * 0.85, self.skin[1] * 0.55, self.skin[2] * 0.55], Stuff::Flesh);
            l.rod([-0.018, 0.09, -0.08], [0.018, 0.09, -0.08], 0.0052, 0.0052, 0.006, lip);
            l.cut([0.0, 0.0895, -0.09], [0.021, 0.0014, 0.009], 0.001, lip.dim(0.35));
        }
        let hair = Ink::new(self.hair.1, Stuff::Cloth);
        match self.hair.0 {
            Hair::Bald => {}
            Hair::Short => {
                l.ball([0.0, 0.212, 0.032], [0.081, 0.083, 0.092], 0.004, hair).rag(0.007);
                l.ball([0.0, 0.16, 0.06], [0.074, 0.075, 0.062], 0.004, hair).rag(0.007);
            }
            Hair::Long => {
                l.ball([0.0, 0.212, 0.032], [0.084, 0.085, 0.096], 0.004, hair).rag(0.009);
                l.rod([0.0, 0.17, 0.07], [0.0, 0.03, 0.082], 0.066, 0.052, 0.02, hair).rag(0.012);
                for s in [-1.0, 1.0] {
                    l.rod([s * 0.07, 0.2, 0.0], [s * 0.074, 0.06, 0.02], 0.019, 0.011, 0.01, hair).rag(0.008);
                }
            }
            Hair::Scarf(c) => {
                let cloth = Ink::new(c, Stuff::Cloth);
                l.ball([0.0, 0.2, 0.028], [0.09, 0.1, 0.102], 0.002, cloth);
                l.ball([0.0, 0.12, 0.05], [0.086, 0.1, 0.08], 0.02, cloth);
                for s in [-1.0, 1.0] {
                    l.rod([s * 0.076, 0.17, -0.02], [s * 0.03, 0.045, -0.052], 0.017, 0.014, 0.01, cloth);
                }
                l.ball([0.0, 0.035, -0.06], [0.022, 0.016, 0.016], 0.008, cloth);
                l.cut([0.0, 0.145, -0.12], [0.052, 0.068, 0.06], 0.004, cloth);
            }
            Hair::Cap(c) => {
                l.ball([0.0, 0.16, 0.055], [0.078, 0.07, 0.066], 0.004, hair).rag(0.006);
                let cloth = Ink::new(c, Stuff::Cloth);
                l.ball([0.0, 0.222, 0.016], [0.088, 0.075, 0.1], 0.002, cloth);
                l.slab([0.0, 0.196, 0.016], [0.087, 0.016, 0.098], 0.015, 0.002, cloth.dim(0.7));
            }
        }
    }

    fn arm(&self, l: &mut Lumps, s: f32) {
        let (w, top, skin) = (self.slim, self.top(), self.skin());
        l.ball([0.0, -0.018, 0.0], [0.049 * w, 0.056, 0.05 * w], 0.0, top);
        l.rod([0.0, -0.02, 0.0], [0.0, -ARM, 0.0], 0.046 * w, 0.036 * w, 0.02, skin);
        l.ball([0.0, -0.13, -0.008], [0.043 * w, 0.08, 0.045 * w], 0.03, skin);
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
        let (w, top, skin) = (self.slim, self.top(), self.skin());
        l.ball([0.0, 0.0, 0.006], [0.037 * w, 0.04, 0.038 * w], 0.0, skin);
        l.rod([0.0, 0.0, 0.0], [0.0, -0.22, 0.0], 0.038 * w, 0.026 * w, 0.015, skin);
        l.ball([0.0, -0.07, 0.004], [0.041 * w, 0.075, 0.043 * w], 0.02, skin);
        if self.sleeve == Sleeve::Long {
            let torn = !self.alive && (self.seed as i32 * 2 + s as i32) % 3 == 0;
            let end = if torn { 0.1 } else { 0.215 };
            l.rod([0.0, 0.015, 0.0], [0.0, -end - 0.03, 0.0], 0.05 * w, 0.041 * w, 0.01, top);
            l.chop([0.0, -end - 0.06, 0.0], [0.2, 0.05, 0.2], top).rag(if self.alive { 0.0 } else { 0.03 });
            l.rod([0.0, -end + 0.02, 0.0], [0.0, -0.235, 0.0], 0.032 * w, 0.025 * w, 0.0, skin);
        }
        hand(l, s, skin, if self.alive { 1.15 } else { 0.55 }, !self.alive);
        if !self.alive {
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
        if !self.alive && (self.seed as i32 + s as i32) % 4 == 1 {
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
        l.chop([0.0, -end - 0.06, 0.0], [0.2, 0.05, 0.2], legs).rag(if self.alive { 0.0 } else { 0.03 });
        l.rod([0.0, -end + 0.02, 0.01], [0.0, -0.42, 0.012], 0.038, 0.031, 0.0, skin);
        match self.shoes {
            Some(c) => {
                let shoe = Ink::new(c, Stuff::Rubber).rough(0.55);
                l.rod([0.0, -0.375, 0.012], [0.0, -0.43, 0.012], 0.046, 0.044, 0.01, shoe);
                l.ball([0.0, -0.43, -0.055], [0.044, 0.04, 0.105], 0.03, shoe);
                l.ball([0.0, -0.435, 0.022], [0.041, 0.043, 0.05], 0.02, shoe);
                l.slab([0.0, -0.467, -0.03], [0.045, 0.013, 0.125], 0.012, 0.004, SOLE);
                // Шнурки.
                for k in 0..4 {
                    let z = -0.03 - k as f32 * 0.018;
                    l.rod([-0.018, -0.392 - k as f32 * 0.006, z], [0.018, -0.392 - k as f32 * 0.006, z], 0.0035, 0.0035, 0.0, SOLE.dim(3.0));
                }
            }
            None => {
                l.rod([0.0, -0.41, 0.015], [0.0, -0.452, -0.08], 0.033, 0.024, 0.03, skin);
                l.ball([0.0, -0.445, 0.025], [0.029, 0.03, 0.032], 0.02, skin);
                for k in 0..5 {
                    let x = (k as f32 - 2.0) * 0.0145;
                    l.rod([x * 0.9, -0.462, -0.085], [x, -0.467, -0.118 + (k as f32 - if s < 0.0 { 4.0 } else { 0.0 }).abs() * 0.005], 0.0095, 0.008, 0.005, skin);
                }
                l.dye([0.0, -0.47, -0.03], [0.06, 0.03, 0.14], Ink::new([0.05, 0.04, 0.028], Stuff::Flesh)).rag(0.03);
            }
        }
    }
}

/// Кисть под запястьем. curl — насколько согнуты пальцы, 0 — ладонь прямая, 1.6 — кулак. s: −1 левая, 1 правая.
pub fn hand(l: &mut Lumps, s: f32, skin: Ink, curl: f32, claw: bool) {
    l.rod([0.0, -0.205, 0.0], [0.0, -0.25, 0.0], 0.025, 0.026, 0.012, skin);
    l.slab([0.0, -0.288, 0.0], [0.0145, 0.044, 0.04], 0.013, 0.016, skin);
    let nail = if claw { Ink::new([0.05, 0.04, 0.025], Stuff::Rubber) } else { Ink::new([skin.color[0] * 1.1, skin.color[1] * 1.05, skin.color[2]], Stuff::Flesh).rough(0.35) };
    // Пальцы сгибаются к ладони, она смотрит на тело.
    for k in 0..4 {
        let z = -0.03 + k as f32 * 0.0195;
        let long = [0.036, 0.041, 0.039, 0.031][k];
        let spread = (k as f32 - 1.5) * if claw { 0.14 } else { 0.03 };
        let mut p = [0.0, -0.325, z];
        let mut a = 0.12 + if claw { (k as f32 * 2.3).sin().abs() * 0.3 } else { 0.0 };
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

/// Наряд целиком: части вблизи и вдали.
pub fn body(set: usize) -> [[Solid; PARTS]; 2] {
    let d = &ALL_DRESS[set];
    [false, true].map(|far| {
        ALL.map(|p| {
            let step = match p {
                Part::Head => 0.0075,
                Part::ForeL | Part::ForeR => 0.0072,
                Part::Pelvis | Part::Chest => 0.0125,
                _ => 0.0105,
            };
            d.part(p).mesh(if far { step * 2.3 } else { step })
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Каждая часть не пустая и не вылезает за рост человека; рук и ног хватает на рост 1,8 м.
    #[test]
    fn parts_fit_a_person() {
        for set in 0..SETS {
            for part in &body(set)[1] {
                assert!(part.at.len() > 40);
                assert!(part.at.iter().all(|p| p.abs().max_element() < 0.6));
            }
        }
        let foot = body(0)[0][Part::ShinL as usize].at.iter().fold(9.0f32, |a, p| a.min(p.y));
        assert!((HIP - THIGH + foot).abs() < 0.02, "подошва на {}", HIP - THIGH + foot);
    }
}
