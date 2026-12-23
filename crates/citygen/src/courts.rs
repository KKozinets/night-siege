//! Дворы и тротуары, вторая очередь после `sights::yards`: турники, теннисные столы, голубятня, трансформаторная
//! будка, эстрада, круглый цветник, качалки, а вдоль улиц телефонные будки, ящики для писем и вазоны.
//!
//! Всё под открытым небом и без добычи. Разыгрывается своими числами, поэтому остальной город от этого не меняется.
use crate::city::*;
use crate::roads::Block;
use world::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Court {
    /// Турники, брусья, шведская стенка, покрышки.
    Bars,
    /// Столы для настольного тенниса.
    Tennis,
    Dovecote,
    Substation,
    /// Эстрада с задником и скамейками.
    Stage,
    /// Цветник кругом с дорожкой.
    Rosette,
    /// Качалки и лазалка-башенка.
    Climber,
    /// Стол со скамейками под навесом из виноградных прутьев.
    Pergola,
}
use Court::*;
impl Court {
    fn size(self) -> (i32, i32) {
        match self {
            Bars => (9, 5),
            Tennis => (9, 6),
            Dovecote => (4, 5),
            Substation => (5, 4),
            Stage => (9, 10),
            Rosette => (7, 7),
            Climber => (8, 7),
            Pergola => (8, 4),
        }
    }
}

impl City {
    pub(crate) fn courts(&mut self, b: &Block, d: District) {
        self.apart(b.mid.0 + 3, b.mid.1, |c| {
            let list: &[Court] = match (d, c.rich) {
                (District::Panel, 0) => &[Dovecote, Bars, Substation, Dovecote, Climber],
                (District::Panel, 2) => &[Tennis, Rosette, Climber, Pergola, Bars],
                (District::Panel, _) => &[Bars, Climber, Substation, Dovecote, Tennis, Climber],
                (District::Old, 0) => &[Dovecote, Substation, Dovecote],
                (District::Old, _) => &[Rosette, Pergola, Climber, Dovecote, Substation],
                (District::Center, _) => &[Rosette, Pergola, Substation],
                (District::Park, _) => &[Stage, Tennis, Rosette, Bars, Pergola, Climber],
                (District::Industry, _) => &[Substation],
                _ => &[],
            };
            if !list.is_empty() {
                let first = c.r.range(0, list.len() as i32) as usize;
                let n = (b.area / 1500).clamp(1, 4) as usize;
                for k in 0..n.min(list.len()) {
                    c.court(b, list[(first + k) % list.len()]);
                }
            }
            c.pavement(b, d);
        });
    }

    fn court(&mut self, b: &Block, what: Court) {
        let (w, h) = what.size();
        for _ in 0..50 {
            let turn = self.r.chance(0.5);
            let (sx, sz) = if turn { (h, w) } else { (w, h) };
            let (x, z) = (self.r.range(b.r.x0, b.r.x1 + 1), self.r.range(b.r.z0, b.r.z1 + 1));
            let lot = Rect::new(x, z, x + sx - 1, z + sz - 1);
            let ring = Rect::new(x - 2, z - 2, x + sx + 1, z + sz + 1);
            if self.vacant(b.id, ring) && self.free(ring) && self.bare(ring) {
                self.take(lot, 0, 0, 0);
                let mut p = Pen::new(lot, if turn { 2 } else { 0 });
                if self.r.chance(0.5) {
                    p = p.mirror(w);
                }
                self.lay_court(what, p, (w, h));
                return;
            }
        }
    }

    fn lay_court(&mut self, what: Court, p: Pen, (w, d): (i32, i32)) {
        let y = G + 1;
        let ground = |c: &mut City, r: Rect, b: B| (r.x0..=r.x1).for_each(|u| (r.z0..=r.z1).for_each(|v| c.put(p, u, G, v, b)));
        let all = Rect::new(0, 0, w - 1, d - 1);
        match what {
            Bars => {
                ground(self, all, B::Sand);
                // Турники на разной высоте, у шведской стенки лестница.
                for (a, b, h) in [(0, 2, 2), (4, 6, 3)] {
                    for k in 0..h {
                        self.put(p, a, y + k, 1, B::Post);
                        self.put(p, b, y + k, 1, B::Post);
                    }
                    (a..=b).for_each(|u| self.put(p, u, y + h, 1, B::Crossbar));
                }
                for u in [1, 3] {
                    for v in [3, 4] {
                        self.put(p, u, y, v, B::Post);
                        self.put(p, u, y + 1, v, B::Crossbar);
                    }
                }
                (0..3).for_each(|k| self.put(p, 8, y + k, 1, B::Ladder));
                self.put(p, 6, y, 4, B::Tyres);
                self.put(p, 8, y, 4, B::Bench);
            }
            Tennis => {
                ground(self, all, B::Asphalt);
                for u in [1, 6] {
                    self.put(p, u, y, 2, B::PingPong);
                    self.put(p, u + 1, y, 2, B::PingPong);
                }
                (3..6).for_each(|u| self.put(p, u, y, 5, B::Bench));
            }
            Dovecote => {
                // Будка на сваях, леток затянут сеткой, внутрь по лестнице. Внутри пусто: голубей не осталось.
                let wall = self.r.pick(&[B::StuccoB, B::StuccoG, B::Wood, B::PanelB]);
                for u in 0..4 {
                    for v in 0..4 {
                        let (x, z) = (u == 0 || u == 3, v == 0 || v == 3);
                        if x && z {
                            (0..3).for_each(|k| self.put(p, u, y + k, v, B::Post));
                        }
                        self.put(p, u, y + 3, v, B::WoodD);
                        for k in 0..2 {
                            self.put(p, u, y + 4 + k, v, if !x && !z { B::Air } else if x == z || k == 0 && v != 0 { wall } else { B::Fence });
                        }
                        self.put(p, u, y + 6, v, B::Metal);
                        if !x && !z {
                            self.put(p, u, y + 7, v, B::Metal);
                        }
                    }
                }
                self.door(p, 1, y + 4, 3);
                (0..5).for_each(|k| self.put(p, 1, y + k, 4, B::Ladder));
                self.put(p, 2, y, 1, B::Sacks);
            }
            Substation => {
                // Глухая будка: за дверями железо, входить некуда.
                let wall = self.r.pick(&[B::Brick, B::BrickW, B::BrickY, B::Panel]);
                for u in 0..w {
                    for v in 0..d {
                        for k in 0..4 {
                            self.put(p, u, y + k, v, wall);
                        }
                        self.put(p, u, y + 4, v, B::Roof);
                    }
                }
                for k in 0..2 {
                    self.put(p, 1, y + k, 0, B::Metal);
                    self.put(p, 3, y + k, 0, B::Metal);
                }
                self.put(p, 1, y + 2, 0, B::Grate);
                self.put(p, 3, y + 2, 0, B::Grate);
                for u in [1, 3] {
                    self.put(p, u, y + 5, 2, B::Post);
                }
            }
            Stage => {
                let paint = self.r.pick(&[B::StuccoB, B::StuccoR, B::StuccoG, B::BrickW]);
                for u in 0..w {
                    for v in 6..d {
                        self.put(p, u, y, v, B::WoodD);
                        let back = v == d - 1;
                        if back || (u == 0 || u == w - 1) && v > 7 {
                            (1..5).for_each(|k| self.put(p, u, y + k, v, paint));
                        }
                        if v > 6 {
                            self.put(p, u, y + 5, v, B::Metal);
                        }
                    }
                }
                for u in 3..6 {
                    self.put(p, u, y, 5, B::Stair);
                }
                for v in [0, 2] {
                    for u in [0, 1, 2, 3, 5, 6, 7, 8] {
                        self.put(p, u, y, v, B::Bench);
                    }
                }
            }
            Rosette => {
                for u in 0..w {
                    for v in 0..d {
                        let (a, b) = ((u - 3).abs(), (v - 3).abs());
                        match a * a + b * b {
                            0 => {
                                self.put(p, u, y, v, B::Granite);
                                self.put(p, u, y + 1, v, B::Planter);
                            }
                            1..=2 => self.put(p, u, y, v, B::Flowers),
                            3..=5 => self.put(p, u, G, v, B::Paver),
                            6..=10 => {
                                self.put(p, u, G, v, B::Paver);
                                if a > 0 && b > 0 && a != b {
                                    self.put(p, u, y, v, B::Bench);
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
            Climber => {
                ground(self, all, B::Sand);
                // Башенка: наверх по лестнице, вниз по горке.
                let paint = self.r.pick(&[B::StuccoB, B::StuccoR, B::StuccoG, B::StuccoY]);
                for u in 4..7 {
                    for v in 1..4 {
                        let post = u != 5 && v != 2;
                        if post {
                            (0..5).for_each(|k| self.put(p, u, y + k, v, B::Post));
                        }
                        self.put(p, u, y + 2, v, B::Wood);
                        self.put(p, u, y + 5, v, paint);
                    }
                }
                self.put(p, 5, y + 6, 2, paint);
                (0..3).for_each(|k| self.put(p, 5, y + k, 4, B::Ladder));
                self.put(p, 3, y + 1, 2, B::Stair);
                self.put(p, 3, y, 2, B::Metal);
                self.put(p, 2, y, 2, B::Stair);
                for (u, v) in [(0, 0), (0, 4), (2, 6)] {
                    self.put(p, u, y, v, B::Rocker);
                }
                (5..7).for_each(|u| self.put(p, u, y, 6, B::Bench));
            }
            Pergola => {
                ground(self, all, B::Paver);
                for u in (0..w).step_by(7) {
                    for v in [0, d - 1] {
                        (0..3).for_each(|k| self.put(p, u, y + k, v, B::Post));
                    }
                }
                for u in 0..w {
                    for v in 0..d {
                        if v == 0 || v == d - 1 || u % 2 == 1 {
                            let green = self.r.chance(0.6);
                            self.put(p, u, y + 3, v, if green { B::Hedge } else { B::Wood });
                        }
                    }
                }
                (3..5).for_each(|u| self.put(p, u, y, 1, B::Table));
                (3..5).for_each(|u| self.put(p, u, y, 2, B::Bench));
                self.put(p, 0, y, 1, B::Planter);
                self.put(p, w - 1, y, 2, B::Planter);
            }
        }
    }

    /// Мелочи на тротуаре у края газона, не чаще одной на несколько клеток и не перед дверями.
    fn pavement(&mut self, b: &Block, d: District) {
        let list: &[(B, i32)] = match (d, self.rich) {
            (District::Center, 0) | (District::Old, 0) => &[(B::Booth, 2), (B::Dumpster, 2), (B::Postbox, 1)],
            (District::Center, _) => &[(B::Booth, 2), (B::Postbox, 2), (B::Planter, 6)],
            (District::Old, _) => &[(B::Booth, 1), (B::Postbox, 1), (B::Planter, 3), (B::Dumpster, 1)],
            (District::Panel, _) => &[(B::Booth, 1), (B::Dumpster, 3), (B::Postbox, 1)],
            (District::Village, _) => &[(B::Postbox, 1)],
            _ => return,
        };
        let mut set: Vec<(i32, i32)> = vec![];
        for &(what, n) in list {
            let goal = set.len() + n as usize;
            for _ in 0..n * 40 {
                if set.len() >= goal {
                    break;
                }
                let (x, z) = (self.r.range(b.r.x0 - 1, b.r.x1 + 2), self.r.range(b.r.z0 - 1, b.r.z1 + 2));
                let ground = |c: &City, a: i32, k: i32| c.w.get([x + a, G, z + k]);
                // Вокруг пусто, рядом тротуар, а на самой клетке газон или его край.
                let near = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|k| ground(self, k.0, k.1) == B::Walk);
                let ring = Rect::new(x - 2, z - 2, x + 2, z + 2);
                let fits = near && matches!(ground(self, 0, 0), B::Grass | B::Dirt | B::Gravel) && (ring.z0..=ring.z1).all(|z| (ring.x0..=ring.x1).all(|x| (1..5).all(|k| self.w.get([x, G + k, z]) == B::Air) && !matches!(self.w.get([x, G, z]), B::Air | B::Stair)));
                if !fits || set.iter().any(|s| (s.0 - x).abs() + (s.1 - z).abs() < 9) {
                    continue;
                }
                self.w.put(x, G, z, B::Paver);
                self.w.put(x, G + 1, z, what);
                if what.high() {
                    self.w.put(x, G + 2, z, what);
                }
                // Дом, который встанет здесь позже, не упрётся в неё дверью.
                self.take(ring, 0, 0, 0);
                set.push((x, z));
            }
        }
    }
}
