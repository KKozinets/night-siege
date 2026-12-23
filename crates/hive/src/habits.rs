//! Привычки человека: где он прячется и часто ли шумит впустую. Улей меняет по ним тактику в пределах партии (U-11).
//! Сюда попадает только то, что передали тела, как и в карту знаний.
use crate::know::{Heard, Knowledge};
use citygen::Kind;
use serde::{Deserialize, Serialize};
use world::*;

/// Сколько последних встреч помнить.
const KEEP: usize = 12;
/// Столько секунд после шума человека ещё могут там найти.
const TRUTH: f32 = 90.0;
/// После стольких пустых шумов улей понимает, что его водят за нос. Пока не умеет хитрить сам, верит ушам дольше.
const FOOLED: u32 = 2;
const NAIVE: u32 = 3;
/// Замечен там же через столько секунд — значит, вернулся.
const AGAIN: f32 = 200.0;
/// Столько раз возвращался в дом — он там живёт; на улицу — он там ходит.
const HOME: u32 = 3;
const USUAL: u32 = 3;
/// Столько секунд улей помнит место, куда человек больше не приходит.
const FADED: f32 = 3000.0;
/// Встречи на улице ближе этого — одно место.
const CORNER: f32 = 30.0;
/// Через столько секунд без новых пустых шумов один забывается: город шумит и сам, и вечно не верить ушам нельзя.
const FORGET: f32 = 240.0;

/// Где улей замечал человека.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Lair {
    Street,
    Cellar,
    Ground,
    Upper,
    Roof,
}

#[derive(Default, Serialize, Deserialize)]
pub struct Habits {
    met: Vec<(Lair, Option<Kind>)>,
    /// Громкий шум, который ещё не объяснён.
    open: Option<Heard>,
    /// Сколько раз на месте шума никого не было. Настоящая встреча у места шума снимает подозрение.
    pub empty: u32,
    /// Когда это число менялось.
    since: f32,
    /// Куда человек возвращается: здание или место на улице, сколько раз там бывал и когда последний.
    homes: Vec<(usize, u32, f32)>,
    roads: Vec<(Cell, u32, f32)>,
    /// Сколько раз ушёл из дома, где его видели, в соседний, не выходя на улицу.
    pub slips: u32,
}

impl Habits {
    pub(crate) fn meet(&mut self, k: Option<(Kind, i32)>, at: Cell, t: f32) {
        let floor = (at[1] - G - 1).div_euclid(FLOOR);
        let lair = match k {
            None => Lair::Street,
            Some(_) if floor < 0 => Lair::Cellar,
            Some((_, floors)) if floor >= floors.max(1) => Lair::Roof,
            Some(_) if floor == 0 => Lair::Ground,
            Some(_) => Lair::Upper,
        };
        self.met.push((lair, k.map(|k| k.0)));
        if self.met.len() > KEEP {
            self.met.remove(0);
        }
        if self.open.take_if(|o| t - o.t < TRUTH && dist(mid(o.at), mid(at)) < 40.0).is_some() {
            self.empty = self.empty.saturating_sub(1);
        }
    }

    /// Человека заметили в этом доме.
    pub(crate) fn home(&mut self, site: usize, t: f32) {
        again(&mut self.homes, |h| *h == site, site, t);
    }
    /// Человека заметили на улице.
    pub(crate) fn road(&mut self, at: Cell, t: f32) {
        again(&mut self.roads, |r| dist(mid(*r), mid(at)) < CORNER, at, t);
    }
    /// Дом, в котором он живёт: сюда он возвращался чаще всего.
    pub fn den(&self, t: f32) -> Option<usize> {
        usual(&self.homes, HOME, t)
    }
    /// Место на улице, где он ходит снова и снова.
    pub fn path(&self, t: f32) -> Option<Cell> {
        usual(&self.roads, USUAL, t)
    }

    pub(crate) fn noise(&mut self, h: Heard) {
        self.open = Some(h);
    }

    /// Дом обыскан: если шумели в нём и никого не встретили, это была приманка.
    pub(crate) fn checked(&mut self, site: usize, t: f32) {
        if self.open.take_if(|o| o.site == site).is_some() {
            self.empty += 1;
            self.since = t;
        }
    }

    pub(crate) fn fade(&mut self, t: f32) {
        if self.empty > 0 && t - self.since > FORGET {
            self.empty -= 1;
            self.since = t;
        }
    }

    /// Шуму больше не верят. skill — ступень умения.
    pub fn fooled(&self, skill: u32) -> bool {
        self.empty >= if skill >= crate::skill::TRICK { FOOLED } else { NAIVE }
    }

    /// Загруженные привычки ссылаются на здания этого города.
    pub(crate) fn fits(&self, sites: usize) -> bool {
        self.homes.iter().all(|h| h.0 < sites) && self.open.is_none_or(|h| h.site < sites)
    }

    /// Во сколько раз охотнее он прячется в таких зданиях, чем в прочих.
    pub fn taste(&self, kind: Kind) -> f32 {
        1.0 + 0.35 * self.met.iter().filter(|m| m.1 == Some(kind)).count().min(4) as f32
    }

    /// Любимое место: туда он уходил в половине встреч, а встреч было хотя бы три.
    pub fn lair(&self) -> Option<Lair> {
        let count = |l: Lair| self.met.iter().filter(|m| m.0 == l).count();
        [Lair::Cellar, Lair::Roof, Lair::Upper].into_iter().find(|&l| self.met.len() >= 3 && count(l) * 2 >= self.met.len())
    }

    /// Для донесения и журнала.
    pub fn text(&self) -> String {
        let mut all = vec![];
        match self.lair() {
            Some(Lair::Cellar) => all.push("чаще всего прячется в подвалах".to_string()),
            Some(Lair::Roof) => all.push("чаще всего уходит на крыши".into()),
            Some(Lair::Upper) => all.push("чаще всего прячется на верхних этажах".into()),
            _ => {}
        }
        if let Some((site, n, _)) = self.homes.iter().filter(|h| h.1 >= HOME).max_by_key(|h| h.1) {
            all.push(format!("возвращается в здание {}, раз {n}", site + 1));
        }
        if let Some((at, n, _)) = self.roads.iter().filter(|r| r.1 >= USUAL).max_by_key(|r| r.1) {
            all.push(format!("ходит мимо точки {},{}, раз {n}", at[0], at[2]));
        }
        if self.slips > 0 {
            all.push(format!("уходит из дома в дом подвалом или по крыше, раз {}", self.slips));
        }
        if self.empty >= FOOLED {
            all.push(format!("шумит нарочно, пустых шумов {}", self.empty));
        }
        all.join("; ")
    }
}

/// Ещё одна встреча в этом месте. Подряд идущие не считаются: он там сидел, а не вернулся.
fn again<T>(all: &mut Vec<(T, u32, f32)>, same: impl Fn(&T) -> bool, new: T, t: f32) {
    match all.iter_mut().find(|a| same(&a.0)) {
        Some(a) => {
            a.1 += u32::from(t - a.2 > AGAIN);
            a.2 = t;
        }
        None => {
            if all.len() >= 24 {
                let old = (0..all.len()).min_by(|&a, &b| all[a].2.total_cmp(&all[b].2)).unwrap_or(0);
                all.remove(old);
            }
            all.push((new, 1, t));
        }
    }
}
fn usual<T: Copy>(all: &[(T, u32, f32)], n: u32, t: f32) -> Option<T> {
    all.iter().filter(|a| a.1 >= n && t - a.2 < FADED).max_by(|a, b| a.1.cmp(&b.1).then(a.2.total_cmp(&b.2))).map(|a| a.0)
}

/// Проходы из дома в дом, минуя улицу: общие подвалы, проломы в стенах, доски между крышами.
/// По зданию — соседнее здание и клетка сразу за проходом.
pub(crate) fn passages(k: &Knowledge, nav: &Nav) -> Vec<Vec<(usize, Cell)>> {
    let mut out: Vec<Vec<(usize, Cell)>> = vec![vec![]; k.sites.len()];
    // С доски между крышами дома не видно: идём по ней, пока не начнётся следующий.
    const PLANK: usize = 10;
    let high = |c: Cell| c[1] != G + 1;
    for (i, &c) in nav.cells[..nav.base()].iter().enumerate().filter(|(_, c)| high(**c)) {
        let Some(from) = k.site_at(c) else { continue };
        for (d, &n) in nav.near[i][..4].iter().enumerate() {
            let (mut n, mut left) = (n, PLANK);
            while (n as usize) < nav.base() && left > 0 {
                let to = nav.cells[n as usize];
                if !high(to) {
                    break;
                }
                if let Some(s) = k.site_at(to) {
                    if s != from && !out[from].iter().any(|p| p.0 == s) {
                        out[from].push((s, to));
                    }
                    break;
                }
                (n, left) = (nav.near[n as usize][d], left - 1);
            }
        }
    }
    out
}
