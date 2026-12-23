//! Последняя осада: мотор самолёта греется, через несколько минут человек улетит, и улей бросает туда всех, кто есть.
//!
//! О самолёте улей знает сразу (`View::engine`), о людях по-прежнему только то, что видят тела. Число тел от дня не зависит,
//! от него зависит, как они идут: 1 — каждый ближней дорогой; 2 — с двух сторон; 3 — собираются в темноте и входят вместе;
//! 4 — сначала гасят прожекторы, а тяжёлые идут первыми, им и ломать доски; 5 и 6 — со всех сторон сразу, и часть остаётся снаружи,
//! чтобы отрезать дорогу назад. Дальние подходят потоком: пока одни собираются, другие ещё в пути.
use crate::builtin::{Builtin, Goal, WINDS, ahead, kinds};
use crate::know::flat;
use crate::orders::{Act, Order, Reply};
use crate::skill;
use crate::view::{Engine, Pack, View};
use serde::{Deserialize, Serialize};
use world::*;

/// На сколько клеток от самолёта собираются.
const OUT: f32 = 45.0;
/// Ближе этого собираться поздно: идут прямо.
const NEAR: f32 = 30.0;
/// Столько тел хватает для удара, и дольше стольких секунд собравшиеся не ждут.
const ENOUGH: usize = 28;
const WAIT: f32 = 55.0;
/// Когда мотору осталось греться меньше, никто уже не ждёт.
const LAST: f32 = 80.0;
/// Столько секунд ещё идут на звук, которого больше нет.
const ECHO: f32 = 60.0;
/// Приказов за одну мысль: улей большой, и все разом не поворачивают.
const CALL: usize = 20;
const VALUE: f32 = 200.0;
/// Реже этого вслух не говорят (Z-10).
const BREATH: f32 = 20.0;

#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Rush {
    /// Когда мотор слышали в последний раз и когда был последний удар.
    heard: f32,
    strike: f32,
    strikes: u32,
    /// Что уже сказано вслух и когда.
    said: Option<Word>,
    spoke: f32,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
enum Word {
    Come,
    Gather,
    Dark,
    Strike,
}

impl Builtin {
    /// Приступ к самолёту. None — мотора не слышно, улей занят обычной охотой.
    pub(crate) fn assault(&mut self, v: &View) -> Option<Reply> {
        let Some(e) = v.engine else {
            let r = self.rush.as_ref()?;
            if v.time - r.heard < ECHO {
                return Some(Reply { thought: "мотор замолчал, идём туда, где он был".into(), ..Default::default() });
            }
            self.rush = None;
            self.plans.iter_mut().for_each(|p| *p = None);
            return None;
        };
        if self.rush.is_none() {
            // Всё прежнее брошено: другого случая не будет.
            self.drop_all();
            self.rush = Some(Rush { heard: v.time, strike: v.time, strikes: 0, said: None, spoke: f32::NEG_INFINITY });
        }
        let mut r = self.rush.take()?;
        r.heard = v.time;
        let at = mid(e.at);
        // Кто уже гонится, того не отзывают.
        let mut packs: Vec<Pack> = v.packs().into_iter().filter(|p| p.chase * 2 <= p.n).collect();
        packs.sort_by(|a, b| flat(a.at, at).total_cmp(&flat(b.at, at)).then(a.g.cmp(&b.g)));
        let mut out = vec![];
        let ready: Vec<&Pack> = packs.iter().filter(|p| self.at(p.g).is_some_and(|g| matches!(g, Goal::Muster(_))) && v.horde.groups[p.g].arrived).collect();
        let bodies: usize = ready.iter().map(|p| p.n).sum();
        let waits = v.skill >= skill::DRIVE && e.left > LAST;
        let strike = !ready.is_empty() && (!waits || bodies >= ENOUGH || v.time - r.strike > WAIT);
        if strike {
            // Удар: все собравшиеся разом. Снаружи по одной стае на сторону, чтобы назад было не уйти.
            let mut stay = [v.skill < skill::RECALL || !waits; 4];
            for p in &ready {
                let Some(Goal::Muster(side)) = self.at(p.g) else { continue };
                if !std::mem::replace(&mut stay[side as usize], true) {
                    continue;
                }
                self.go(v, p, e.at, &mut out);
            }
            if waits {
                (r.strike, r.strikes) = (v.time, r.strikes + 1);
            }
        }
        // Прожекторы гасят те, кто ближе: остальным легче подойти в темноте.
        let dark = e.lamps.filter(|&c| v.skill >= skill::TRICK && !self.bad.contains(&Goal::Lurk(c)));
        if let Some(c) = dark
            && !self.plans.iter().flatten().any(|p| p.goal == Goal::Lurk(c))
            && let Some(p) = packs.iter().find(|p| !v.horde.groups[p.g].lair || flat(p.at, at) < OUT * 2.0) {
                self.put(v, Goal::Lurk(c), order(p, Act::Go, c), VALUE, f32::INFINITY, &mut out);
            }
        let fit = kinds(v);
        let ours = |g: Option<Goal>| matches!(g, Some(Goal::Rush | Goal::Muster(_) | Goal::Lurk(_)));
        // Гонятся рядом с самолётом — тоже в счёт.
        let mut going: usize = v.packs().iter().filter(|p| ours(self.at(p.g)) || p.chase > 0 && flat(p.at, at) < OUT * 2.0).map(|p| p.n).sum();
        for p in &packs {
            if out.len() >= CALL {
                break;
            }
            if !ours(self.at(p.g)) {
                if going >= e.crowd {
                    continue;
                }
                going += p.n;
            }
            let near = flat(p.at, at) < NEAR;
            match self.at(p.g) {
                Some(Goal::Muster(_)) if waits => {}
                Some(Goal::Rush) => {}
                // Свет погас: теперь к самолёту.
                Some(Goal::Lurk(c)) if dark == Some(c) => {}
                // Уже шли и собираться поздно, или умения собираться ещё нет.
                _ if v.skill < skill::RING || near || v.skill >= skill::DRIVE && !waits => self.go(v, p, e.at, &mut out),
                // Тяжёлые с первого удара впереди: доски ломать им.
                _ if v.skill >= skill::TRICK && r.strikes == 0 && fit[p.g][0] >= 0.3 => self.go(v, p, e.at, &mut out),
                Some(Goal::Muster(_)) => self.go_if_there(v, p, e, &mut out),
                _ => {
                    let side = side(v.skill, p, e.at);
                    // С той стороны не встать: идут прямо.
                    if self.bad.contains(&Goal::Muster(side)) {
                        self.go(v, p, e.at, &mut out);
                        continue;
                    }
                    self.put(v, Goal::Muster(side), order(p, Act::Ambush, ahead(e.at, WINDS[side as usize].0, OUT)), VALUE, f32::INFINITY, &mut out);
                }
            }
        }
        let word = if strike && waits {
            Word::Strike
        } else if dark.is_some() && r.said == Some(Word::Come) {
            Word::Dark
        } else if waits && r.said.is_some() {
            Word::Gather
        } else {
            Word::Come
        };
        let pick = |all: &[&str]| all[v.time as usize % all.len()].to_string();
        let voice = if r.said == Some(word) || v.time - r.spoke < BREATH {
            String::new()
        } else {
            (r.said, r.spoke) = (Some(word), v.time);
            match word {
                Word::Come => pick(&["Мотор. Он хочет улететь. Идём все.", "Мы слышим самолёт. Бросаем всё."]),
                Word::Gather => pick(&["Не по одному. Ждём остальных.", "Стоим в темноте, пока не соберёмся."]),
                Word::Dark => pick(&["Сначала свет. Генератор стучит у самолёта.", "Погасим лампы, потом подойдём."]),
                Word::Strike => pick(&["Собрались. Теперь все сразу.", "Со всех сторон. Пошли."]),
            }
        };
        let thought = format!("самолёт греет мотор, осталось {:.0} с: идут {}, собрались {bodies} тел, ударов {}", e.left, self.plans.iter().flatten().filter(|p| p.goal == Goal::Rush).count(), r.strikes);
        self.rush = Some(r);
        Some(Reply { voice, thought, orders: out.into_iter().map(Ok).collect(), ..Default::default() })
    }

    fn at(&self, g: usize) -> Option<Goal> {
        self.plans.get(g)?.as_ref().map(|p| p.goal)
    }
    fn go(&mut self, v: &View, p: &Pack, at: Cell, out: &mut Vec<Order>) {
        self.put(v, Goal::Rush, order(p, Act::Go, at), VALUE, f32::INFINITY, out);
    }
    /// Дошла до своей стороны — дальше к самолёту, не дожидаясь никого.
    fn go_if_there(&mut self, v: &View, p: &Pack, e: Engine, out: &mut Vec<Order>) {
        if v.horde.groups[p.g].arrived {
            self.go(v, p, e.at, out);
        }
    }
}

fn order(p: &Pack, act: Act, c: Cell) -> Order {
    Order::new(p.g, act, format!("{},{}", c[0], c[2]))
}
/// С какой стороны подойдёт стая: умелый улей раскладывает их поровну, неумелый идёт со своей и с противоположной.
fn side(skill: u32, p: &Pack, at: Cell) -> u8 {
    let d = [p.at[0] - at[0] as f32, p.at[2] - at[2] as f32];
    let own = (0..4u8).max_by(|&a, &b| {
        let dot = |s: u8| WINDS[s as usize].0[0] * d[0] + WINDS[s as usize].0[1] * d[1];
        dot(a).total_cmp(&dot(b))
    }).unwrap_or(0);
    let turn = if skill < skill::DRIVE { (p.g % 2 * 2) as u8 } else if skill < skill::RECALL { (p.g % 3) as u8 } else { (p.g % 4) as u8 };
    (own + turn) % 4
}
