//! Фигуры вплотную, только «Подробные» модели: складки у суставов, воротники и пуговицы, веки, жилы, пряди волос.
//! Комки те же, что у ближней ступени, поэтому силуэт при смене ступени не прыгает.
use super::*;
use crate::sculpt::Crease;

/// Наряд вплотную, часть за частью.
pub fn part(set: usize, p: Part) -> Solid {
    let d = &ALL_DRESS[set];
    let mut l = Lumps::new(d.seed * 13.7 + p as usize as f32);
    l.crisp = true;
    d.fill(&mut l, p, false);
    d.creases(&mut l, p);
    let s = side(p);
    match p {
        Part::Head => d.features(&mut l),
        Part::Chest => d.trim_chest(&mut l),
        Part::Pelvis => d.trim_pelvis(&mut l),
        Part::ArmL | Part::ArmR => d.trim_arm(&mut l, s),
        Part::ForeL | Part::ForeR => d.trim_fore(&mut l, s),
        Part::ThighL | Part::ThighR => {}
        // Штанина у колена накрывает сустав.
        Part::ShinL | Part::ShinR => {
            l.ball([0.0, -0.012, -0.004], [0.0625 * d.slim, 0.075, 0.0655 * d.slim], 0.03, d.legs());
        }
        Part::FootL | Part::FootR => d.trim_foot(&mut l),
    }
    let mut solid = l.mesh(match p {
        Part::Head => 0.0036,
        Part::ForeL | Part::ForeR => 0.0048,
        Part::FootL | Part::FootR => 0.0062,
        Part::Chest => 0.0074,
        _ => 0.0088,
    });
    if p == Part::Head {
        d.strands(&mut solid);
    }
    d.neat(solid)
}

fn side(p: Part) -> f32 {
    if matches!(p, Part::ArmL | Part::ForeL | Part::ThighL | Part::ShinL | Part::FootL) { -1.0 } else { 1.0 }
}

impl Dress {
    /// Где ткань этого наряда мнётся.
    fn creases(&self, l: &mut Lumps, p: Part) {
        let s = side(p);
        let mut ring = |at: C, axis: C, inner: C, len: f32, depth: f32, pitch: f32| l.creases.push(Crease::Ring { at: at.into(), axis: Vec3::from(axis).normalize(), inner: Vec3::from(inner).normalize(), len, depth, pitch });
        let (up, front, back) = ([0.0, 1.0, 0.0], [0.0, 0.0, -1.0], [0.0, 0.0, 1.0]);
        // Пуховик и бронежилет держат форму.
        let k = match self.over {
            Over::Puffer => 0.35,
            Over::Armor(_) => 0.7,
            Over::Gown => 1.1,
            _ => 1.0,
        };
        match p {
            Part::ArmL | Part::ArmR => {
                ring([0.0, -ARM, 0.0], up, front, 0.10, 0.011 * k, 0.046);
                ring([0.0, -0.05, 0.0], [s * 0.35, 1.0, 0.0], [-s, 0.0, 0.0], 0.055, 0.008 * k, 0.048);
            }
            Part::ForeL | Part::ForeR => {
                ring([0.0, 0.0, 0.0], up, front, 0.085, 0.011 * k, 0.046);
                ring([0.0, -0.19, 0.0], [0.15, 1.0, 0.2], [-s, 0.0, 0.0], 0.055, 0.009 * k, 0.034);
            }
            Part::ThighL | Part::ThighR => {
                ring([0.0, -0.04, 0.0], [s * 0.5, 1.0, -0.3], [-s, 0.0, -0.5], 0.085, 0.012, 0.058);
                ring([0.0, -THIGH, 0.0], [0.0, 1.0, 0.15], back, 0.12, 0.012, 0.056);
            }
            Part::ShinL | Part::ShinR => {
                ring([0.0, 0.0, 0.0], [0.0, 1.0, -0.15], back, 0.10, 0.012, 0.056);
                ring([0.0, -0.355, 0.0], [0.1 * s, 1.0, 0.25], front, 0.085, 0.013, 0.044);
            }
            Part::Pelvis => {
                ring([0.0, 0.075, 0.0], [0.08, 1.0, 0.1], [s, 0.0, 0.0], 0.055, 0.009 * k, 0.055);
                ring([0.0, -0.07, -0.04], [0.0, 1.0, 0.35], front, 0.05, 0.009, 0.050);
                if matches!(self.over, Over::Gown | Over::Coat(_) | Over::Apron(_)) {
                    l.creases.push(Crease::Drape { top: 0.04, len: 0.26, n: 11.0, depth: 0.017 });
                }
            }
            Part::Chest => {
                // На живом куртка сидит ровно, мнётся только у пояса и под мышкой.
                let k = if self.alive { k * 0.55 } else { k };
                ring([0.0, 0.015, 0.0], [-0.06, 1.0, 0.08], [1.0, 0.0, 0.0], 0.075, 0.011 * k, 0.058);
                for s in [-1.0, 1.0] {
                    ring([s * 0.125, 0.235, -0.02], [s * 0.8, 0.65, 0.12], [0.0, -1.0, 0.0], 0.07, 0.010 * k, 0.050);
                }
            }
            _ => {}
        }
    }

    fn trim_arm(&self, l: &mut Lumps, s: f32) {
        let (w, cuff, skin) = (self.slim, self.cuff(), self.skin());
        let shoulder = if self.sleeve == Sleeve::None { skin } else { cuff };
        // Дельта: плечо шире руки, а не сосиска.
        l.ball([s * 0.007, -0.072, 0.0], [0.047 * w, 0.062, 0.053 * w], 0.03, shoulder);
        if self.sleeve != Sleeve::Long {
            l.ball([0.0, -0.16, -0.014], [0.034 * w, 0.065, 0.033 * w], 0.018, skin);
            l.ball([0.0, -0.13, 0.016], [0.031 * w, 0.08, 0.03 * w], 0.018, skin);
            l.ball([s * 0.018, -ARM + 0.012, 0.006], [0.016, 0.018, 0.018], 0.014, skin);
        }
        if self.sleeve == Sleeve::Short {
            // Подшитый край рукава.
            ring(l, 0.0, -0.118, 0.0, 0.0555 * w, 0.0565 * w, 0.0042, cuff.dim(0.88));
        }
    }

    fn trim_fore(&self, l: &mut Lumps, s: f32) {
        let (w, cuff, skin) = (self.slim, self.cuff(), self.skin());
        // Локтевая кость и косточка у запястья.
        l.rod([s * 0.014 * w, -0.03, 0.02], [s * 0.016 * w, -0.2, 0.010], 0.0085, 0.0075, 0.012, skin);
        l.ball([s * 0.0185, -0.222, 0.010], [0.0085, 0.011, 0.0095], 0.007, skin);
        let torn = !self.alive && self.sleeve == Sleeve::Long && (self.seed as i32 * 2 + s as i32) % 3 == 0;
        if self.alive && self.sleeve == Sleeve::Long && !torn && self.over != Over::Puffer {
            ring(l, 0.0, -0.203, 0.0, 0.0405 * w, 0.0405 * w, 0.0062, cuff.dim(0.86));
        }
        if !self.alive {
            // Кисть костлявая: костяшки и сухожилия наружу.
            for k in 0..4 {
                let z = -0.03 + k as f32 * 0.0195;
                l.ball([s * 0.0075, -0.3255, z], [0.0088, 0.0105, 0.0085], 0.0045, skin);
                l.rod([s * 0.011, -0.252, z * 0.42], [s * 0.0125, -0.3178, z], 0.0024, 0.0036, 0.006, skin);
            }
        }
    }

    fn trim_foot(&self, l: &mut Lumps) {
        let Some(c) = self.shoes else { return };
        let at = |x: f32, y: f32, z: f32| [x, y + CALF, z];
        let shoe = Ink::new(c, Stuff::Rubber).rough(0.5);
        // Рант, каблук, жёсткий носок и язычок.
        l.slab(at(0.0, -0.4565, -0.03), [0.0475, 0.0045, 0.1275], 0.004, 0.001, SOLE.dim(1.9));
        l.slab(at(0.0, -0.468, 0.052), [0.041, 0.012, 0.036], 0.006, 0.001, SOLE);
        l.ball(at(0.0, -0.436, -0.108), [0.0405, 0.029, 0.047], 0.008, shoe.dim(0.9));
        l.slab(at(0.0, -0.385, -0.030), [0.021, 0.026, 0.006], 0.006, 0.004, shoe.dim(0.8)).tip(-0.55, 0.0, 0.0);
        ring(l, 0.0, -0.366 + CALF, 0.012, 0.0405, 0.0425, 0.0062, shoe.dim(0.8));
    }

    fn trim_pelvis(&self, l: &mut Lumps) {
        let legs = self.legs();
        if self.over == Over::Gown {
            // Подол шире бёдер.
            l.ball([0.0, -0.02, 0.0], [0.190 * self.slim.max(0.96), 0.12, 0.128], 0.06, self.top());
        }
        if !matches!(self.over, Over::Gown | Over::Coat(_)) {
            // Штанины выходят из одних брюк, шва по паху нет.
            for s in [-1.0, 1.0] {
                l.rod([s * 0.070, -0.01, 0.0], [s * 0.089, -0.075, 0.0], 0.090 * self.slim, 0.083 * self.slim, 0.045, legs);
            }
        }
        if self.belly == 0.0 && !matches!(self.over, Over::Coat(_) | Over::Gown | Over::Puffer | Over::Bare | Over::Tie(_) | Over::Apron(_)) && self.buttoned() {
            self.placket(l, -0.07, 0.10);
        }
        if let Over::Tie(_) = self.over {
            // Шлёвки ремня и карманы брюк.
            for x in [-0.10, -0.045, 0.045, 0.10] {
                let z = l.front(x, 0.045);
                l.slab([x, 0.045, z], [0.0065, 0.025, 0.0055], 0.003, 0.0, legs);
            }
            for s in [-1.0, 1.0] {
                let a = [s * 0.095, 0.018, l.front(s * 0.095, 0.018) + 0.001];
                let b = [s * 0.132, -0.06, l.front(s * 0.132, -0.06) + 0.001];
                l.rod(a, b, 0.0035, 0.0035, 0.0, legs.dim(0.5));
            }
        }
    }

    /// Рубашка или куртка на пуговицах.
    fn buttoned(&self) -> bool {
        self.sleeve == Sleeve::Long && !matches!(self.over, Over::Gown | Over::Hood | Over::Stripes(_) | Over::Bare | Over::Puffer | Over::Armor(_))
    }
    /// Планка с пуговицами по самой ткани, от низа до верха.
    fn placket(&self, l: &mut Lumps, from: f32, to: f32) {
        let top = self.top();
        let steps = ((to - from) / 0.03) as usize;
        let at = |l: &Lumps, y: f32| [0.004, y, l.front(0.004, y) + 0.0085];
        let way: Vec<C> = (0..=steps).map(|k| at(l, from + (to - from) * k as f32 / steps as f32)).collect();
        for k in 0..steps {
            l.rod(way[k], way[k + 1], 0.0125, 0.0125, 0.001, top.dim(0.93));
        }
        let button = Ink::new([top.color[0] * 0.4 + 0.08, top.color[1] * 0.4 + 0.075, top.color[2] * 0.4 + 0.065], Stuff::Paint).rough(0.35);
        for k in (1..steps).step_by(3) {
            // Одной пуговицы не хватает.
            if !(k + self.seed as usize).is_multiple_of(4) {
                l.ball([way[k][0], way[k][1], way[k][2] - 0.0128], [0.0062, 0.0062, 0.0028], 0.0, button);
            }
        }
    }

    fn trim_chest(&self, l: &mut Lumps) {
        let (w, top, skin) = (self.slim, self.top(), self.skin());
        // Плечо переходит в руку, а не надето на шар сустава.
        let coat = self.cuff();
        for s in [-1.0, 1.0] {
            l.ball([s * 0.158 * w.min(1.06), 0.326, 0.002], [0.050, 0.046, 0.057], 0.05, coat);
            l.rod([s * 0.05, 0.372, 0.018], [s * 0.15 * w.min(1.06), 0.345, 0.010], 0.034, 0.040, 0.05, coat);
        }
        // Шея: кадык, жилы от ушей к ключицам, ямка между ними.
        for s in [-1.0, 1.0] {
            l.rod([s * 0.012, 0.372, -0.046], [s * 0.036, 0.47, -0.012], 0.0075, 0.010, 0.010, skin);
        }
        l.ball([0.0, 0.43, -0.044], [0.0085, 0.013, 0.010], 0.016, skin);
        if self.over == Over::Bare {
            for s in [-1.0, 1.0] {
                l.ball([s * 0.066 * w, 0.252, -0.094], [0.052, 0.034, 0.016], 0.02, skin);
                l.ball([s * 0.075, 0.235, -0.106], [0.0085, 0.0075, 0.005], 0.004, skin.dim(0.55));
                l.ball([s * 0.03, 0.07, -0.082], [0.022, 0.05, 0.012], 0.014, skin);
            }
            l.cut([0.0, 0.03, -0.094], [0.006, 0.008, 0.012], 0.006, skin.dim(0.5));
            return;
        }
        let plain = !matches!(self.over, Over::Gown | Over::Hood | Over::Stripes(_) | Over::Puffer);
        if plain && (self.sleeve == Sleeve::Long || matches!(self.over, Over::Armor(_))) {
            // Отложной воротник: полоса, сложенная вниз вокруг шеи, спереди два острых угла.
            let cloth = top.dim(0.95);
            for s in [-1.0, 1.0] {
                let way = [[0.0, 0.415, 0.068], [s * 0.040, 0.413, 0.054], [s * 0.064, 0.404, 0.012], [s * 0.058, 0.392, -0.030], [s * 0.028, 0.376, -0.066]];
                let drop = [0.026, 0.026, 0.027, 0.030, 0.040];
                for k in 0..4 {
                    let low = |i: usize, t: f32| {
                        let p = way[i];
                        let out = Vec3::new(p[0], 0.0, p[2]).normalize() * 0.011 * t;
                        [p[0] + out.x, p[1] - drop[i] * t, p[2] + out.z]
                    };
                    for t in [0.0, 0.33, 0.66, 1.0] {
                        l.rod(low(k, t), low(k + 1, t), 0.0062, 0.0062, 0.006, cloth);
                    }
                }
                l.rod([s * 0.030, 0.366, -0.072], [s * 0.050, 0.322, -0.103], 0.0135, 0.0040, 0.008, cloth);
                l.rod([s * 0.044, 0.366, -0.060], [s * 0.051, 0.325, -0.100], 0.0110, 0.0040, 0.008, cloth);
            }
        } else {
            // Вязаная горловина.
            ring(l, 0.0, 0.398, 0.0, 0.064, 0.062, 0.0085, top.dim(0.82));
        }
        if self.buttoned() && self.belly == 0.0 && !matches!(self.over, Over::Tie(_) | Over::Vest | Over::Coat(_) | Over::Pack(_)) {
            self.placket(l, 0.0, 0.34);
            // Нагрудные карманы с клапаном.
            for s in [-1.0, 1.0] {
                let (x, y) = (s * 0.078 * w, 0.215);
                let z = l.front(x, y);
                let lean = (l.front(x, y - 0.03) - l.front(x, y + 0.03)) / 0.06;
                let turn = (l.front(x + 0.02, y) - l.front(x - 0.02, y)) / 0.04;
                l.slab([x, y, z + 0.002], [0.034, 0.036, 0.0055], 0.004, 0.0015, top.dim(0.95)).tip(lean.atan(), -turn.atan(), 0.0);
                l.slab([x, y + 0.028, z - 0.001 - lean * 0.028], [0.0355, 0.012, 0.0055], 0.004, 0.0, top.dim(0.88)).tip(lean.atan(), -turn.atan(), 0.0);
            }
        }
    }

    /// Лицо: веки, скулы, складки у рта, губы, уши.
    fn features(&self, l: &mut Lumps) {
        let dead = !self.alive;
        let skin = Ink::new(self.skin, if dead { Stuff::Dead } else { Stuff::Face });
        let own = |k: f32| (noise(Vec3::new(self.seed * 5.3, k * 7.1, 0.5)) * 1.6).clamp(-1.0, 1.0);
        let wide = 1.0 + 0.05 * own(1.0);
        let jaw = if dead { 0.014 } else { 0.0 };
        // Шея уходит за ворот: у высоких голова не сидит обрубком на тонком столбике.
        l.rod([0.0, -0.075, 0.010], [0.0, 0.06, 0.016], 0.0445, 0.0465, 0.03, skin);
        for s in [-1.0, 1.0] {
            // Ухо: завиток и мочка.
            let ear: [C; 6] = std::array::from_fn(|k| {
                let a = 0.55 + k as f32 * 0.86;
                [s * (0.083 * wide + 0.003 * (k as f32 * 0.7).sin()), 0.150 + a.cos() * 0.026, 0.017 + a.sin() * 0.0155]
            });
            if !self.covered() {
                for k in 0..5 {
                    l.rod(ear[k], ear[k + 1], 0.0040, 0.0040, 0.002, skin);
                }
            }
            if self.blind {
                continue;
            }
            // Надбровный валик к вискам и скула: у мёртвых кожа обтянула кости, у живых они едва видны.
            let brow = if dead { 0.0075 } else if self.woman() { 0.0040 } else { 0.0062 };
            l.rod([s * 0.012, 0.1735, -0.0815], [s * 0.050 * wide, 0.1765, -0.056], brow, brow * 0.93, 0.012, skin);
            if dead {
                l.rod([s * 0.033, 0.1375, -0.0695], [s * 0.066 * wide, 0.146, -0.022], 0.0092, 0.0066, 0.022, skin);
            }
            // Веки по той же дуге, что рисует материал лица.
            let globe = Vec3::new(s * 0.031, 0.1575, if dead { -0.062 } else { -0.0645 });
            let lid = |t: f32, high: f32| {
                let x = -0.0142 + 0.0284 * t;
                let u = (1.0 - (x / 0.0142) * (x / 0.0142)).max(0.0);
                let q = Vec3::new(s * x, high * u.sqrt().max(u), 0.0);
                let z = -(0.0141f32.powi(2) - q.length_squared()).max(0.0).sqrt();
                (globe + Vec3::new(q.x, q.y, z)).to_array()
            };
            for k in 0..6 {
                let (a, b) = (k as f32 / 6.0, (k + 1) as f32 / 6.0);
                let high = if dead { 0.0080 } else { 0.0070 };
                l.rod(lid(a, high), lid(b, high), 0.0030, 0.0030, 0.0022, skin.dim(0.9));
                l.rod(lid(a, -0.0062), lid(b, -0.0062), 0.0026, 0.0026, 0.0028, skin.dim(0.85));
            }
            // Мешок под глазом и складка от носа ко рту.
            l.rod([s * 0.020, 0.1455, -0.0790], [s * 0.043, 0.1470, -0.0690], 0.0030, 0.0026, 0.006, skin);
            if dead {
                l.rod([s * 0.0150, 0.1225, -0.0790], [s * 0.0310, 0.1005 - jaw * 0.4, -0.0600], 0.0042, 0.0050, 0.015, skin);
            }
            l.cut([s * 0.0060, 0.1185, -0.0930], [0.0036, 0.0030, 0.0055], 0.0015, skin.dim(0.25));
        }
        if dead {
            // Губы усохли и оттянулись от дёсен.
            let gum = Ink::new([0.15, 0.045, 0.040], Stuff::Wet).rough(0.35);
            let lip = Ink::new([self.skin[0] * 0.50, self.skin[1] * 0.30, self.skin[2] * 0.34], Stuff::Flesh).rough(0.45);
            let arc = |t: f32, y: f32, r: f32| {
                let x = -r + 2.0 * r * t;
                [x, y, -0.0845 + x * x * 17.0]
            };
            for k in 0..6 {
                let (a, b) = (k as f32 / 6.0, (k + 1) as f32 / 6.0);
                let bow = |t: f32| 1.0 - (2.0 * t - 1.0) * (2.0 * t - 1.0);
                let ragged = |t: f32| noise(Vec3::new(t * 5.0, self.seed, 1.0)) * 0.0016;
                l.rod(arc(a, 0.0905 + 0.0145 * bow(a) + ragged(a), 0.0255), arc(b, 0.0905 + 0.0145 * bow(b) + ragged(b), 0.0255), 0.0036, 0.0036, 0.003, lip);
                l.rod(arc(a, 0.0840 - 0.0170 * bow(a) + ragged(b), 0.0245), arc(b, 0.0840 - 0.0170 * bow(b) + ragged(a), 0.0245), 0.0038, 0.0038, 0.003, lip);
                l.rod(arc(a, 0.1000, 0.0200), arc(b, 0.1000, 0.0200), 0.0032, 0.0032, 0.0, gum);
                l.rod(arc(a, 0.0715, 0.0190), arc(b, 0.0715, 0.0190), 0.0032, 0.0032, 0.0, gum);
            }
            for k in 0..8 {
                let x = (k as f32 - 3.5) * 0.0059;
                let z = -0.0835 + x * x * 17.0;
                let old = 0.55 + 0.35 * noise(Vec3::new(k as f32 * 3.1, self.seed, 4.0)).abs();
                let bone = Ink::new([0.40 * old, 0.31 * old, 0.17 * old], Stuff::Flesh).rough(0.35);
                if (k + self.seed as i32) % 6 != 0 {
                    l.slab([x, 0.0950, z], [0.0027, 0.0058, 0.0026], 0.0014, 0.0, bone);
                }
                if (k + self.seed as i32) % 5 != 1 {
                    l.slab([x, 0.0765, z + 0.0015], [0.0026, 0.0054, 0.0026], 0.0014, 0.0, bone.dim(0.85));
                }
            }
            // Жилы на шее под челюстью.
            for s in [-1.0, 1.0] {
                l.rod([s * 0.020, 0.0, -0.030], [s * 0.052, 0.105, 0.012], 0.0065, 0.0085, 0.008, skin);
            }
        }
    }

    /// Уши под убором не видны.
    fn covered(&self) -> bool {
        matches!(self.hair.0, Hair::Scarf(_) | Hair::Ushanka(_) | Hair::Long)
    }

    /// Пряди: узкие ленты поверх шапки волос. Без них волосы — гладкий пластилин.
    fn strands(&self, s: &mut Solid) {
        let hairy: Vec<usize> = (0..s.at.len()).filter(|&k| s.ink[k].stuff == Stuff::Hair).collect();
        if hairy.is_empty() {
            return;
        }
        let (long, count) = match self.hair.0 {
            Hair::Long => (0.090, 1500),
            Hair::Tail => (0.046, 1100),
            Hair::Short => (0.030, 1200),
            Hair::Ushanka(_) => (0.016, 700),
            _ => (0.024, 420),
        };
        let (mess, stray) = if self.alive { (0.20, 0.09) } else { (0.55, 0.20) };
        for k in 0..count {
            let r = |n: f32| noise(Vec3::new(k as f32 * 1.713 + n * 31.7, self.seed * 3.1 + n, k as f32 * 0.379));
            let v = hairy[(k * 7919 + self.seed as usize * 131) % hairy.len()];
            let (at, up) = (s.at[v], s.normal[v]);
            // От макушки во все стороны и вниз, у мёртвых как попало.
            let away = Vec3::new(at.x, 0.0, at.z - 0.03).normalize_or(Vec3::Z);
            let fall = Vec3::new(r(1.0), r(2.0), r(3.0)) * mess + away * 0.5 - Vec3::Y * 0.8;
            let mut d = (fall - up * fall.dot(up)).normalize_or(Vec3::NEG_Y);
            let len = long * (0.65 + 0.6 * r(4.0).abs());
            let half = 0.0011 + 0.0011 * r(5.0).abs();
            let wide = d.cross(up).normalize_or(Vec3::X);
            let tone = s.ink[v].dim(0.85 + 0.75 * r(6.0).abs());
            let mut p = at - up * 0.0015;
            let mut rows = vec![];
            for j in 0..4 {
                let t = j as f32 / 3.0;
                let w = wide * half * (1.0 - 0.85 * t * t);
                let n = (up + d * 0.15).normalize();
                rows.push([s.push(p - w, n, tone.dim(0.7 + 0.4 * t)), s.push(p + w, n, tone.dim(0.7 + 0.4 * t))]);
                // Прядь чуть отстаёт от головы и клонится вниз.
                p += (d + up * (stray * (1.0 - t) + 0.015)).normalize() * len / 3.0;
                d = (d - Vec3::Y * 0.38 - up * 0.10).normalize();
            }
            for j in 0..3 {
                let ([a, b], [c, e]) = (rows[j], rows[j + 1]);
                s.index.extend([a, b, e, a, e, c, a, e, b, a, c, e]);
            }
        }
    }
}

/// Кольцо из прутьев вокруг оси Y: кант, манжета, горловина.
fn ring(l: &mut Lumps, x: f32, y: f32, z: f32, rx: f32, rz: f32, thick: f32, ink: Ink) {
    let at = |k: usize| {
        let (s, c) = (k as f32 / 14.0 * std::f32::consts::TAU).sin_cos();
        [x + s * rx, y, z + c * rz]
    };
    for k in 0..14 {
        l.rod(at(k), at(k + 1), thick, thick, 0.001, ink);
    }
}
