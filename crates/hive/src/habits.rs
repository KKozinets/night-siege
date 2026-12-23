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
/// После стольких пустых шумов улей понимает, что его водят за нос.
const FOOLED: u32 = 2;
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
}

impl Habits {
    /// floor — этаж от улицы, 0 — первый.
    pub(crate) fn meet(&mut self, k: Option<(Kind, i32)>, at: Cell, floor: i32, t: f32) {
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

    /// Шуму больше не верят.
    pub fn fooled(&self) -> bool {
        self.empty >= FOOLED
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
        if self.fooled() {
            all.push(format!("шумит нарочно, пустых шумов {}", self.empty));
        }
        all.join("; ")
    }
}

/// Проходы из дома в дом, минуя улицу: общие подвалы, проломы в стенах, доски между крышами.
/// По зданию — соседнее здание и клетка сразу за проходом.
pub(crate) fn passages(k: &Knowledge, w: &World, nav: &Nav) -> Vec<Vec<(usize, Cell)>> {
    let mut out: Vec<Vec<(usize, Cell)>> = vec![vec![]; k.sites.len()];
    // С доски между крышами дома не видно: идём по ней, пока не начнётся следующий.
    const PLANK: usize = 10;
    let high = |c: Cell| c[1] != w.level(c[0], c[2]) + 1;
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
