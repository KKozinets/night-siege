//! Последняя осада: мотор самолёта греется, через пару минут человек улетит, и улей бросает туда всех, кто успеет дойти.
//!
//! О самолёте улей знает сразу (`View::engine`), о людях по-прежнему только то, что видят тела. Стаи сходятся и встают вокруг
//! на виду, а к самолёту идут волнами. Перед самым взлётом бросаются все. Сколько их, от дня не зависит, от него зависит, как они
//! идут: 1 — с той стороны, откуда пришли; 2 — с двух сторон; 3 — со всех сразу; 4 — сначала гасят прожекторы, а тяжёлые идут
//! первыми, им и ломать доски.
use crate::builtin::{Builtin, Goal, kinds};
use crate::know::flat;
use crate::orders::{Act, Order, Reply};
use crate::skill;
use crate::view::{Pack, View};
use serde::{Deserialize, Serialize};
use world::*;

/// Вокруг самолёта столько мест, где собираются стаи.
const POSTS: usize = 12;
/// На сколько клеток от него: первое годное расстояние.
const OUT: [f32; 5] = [40.0, 44.0, 37.0, 48.0, 53.0];
/// Ближе этого собираться поздно: идут прямо.
const NEAR: f32 = 22.0;
/// Одна стая уже стоит — следующей лучше встать за столько клеток дальше.
const ROOM: f32 = 14.0;
/// За один переход по кругу стая минует не больше стольких мест.
const STEP: u8 = 2;
/// Посланные не справились за столько пауз — их больше не считают.
const SPENT: f32 = 1.4;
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
    Last,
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
        let mut out = vec![];
        let posts = posts(v, e.at);
        // Кто уже гонится, того не отзывают.
        let mut packs: Vec<Pack> = v.packs().into_iter().filter(|p| p.chase * 2 <= p.n).collect();
        packs.sort_by(|a, b| flat(a.at, at).total_cmp(&flat(b.at, at)).then(a.g.cmp(&b.g)));
        // Прожекторы гасят те, кто ближе: остальным легче подойти в темноте.
        let dark = e.lamps.filter(|&c| v.skill >= skill::TRICK && !self.bad.contains(&Goal::Lurk(c)));
        if let Some(c) = dark
            && !self.plans.iter().flatten().any(|p| p.goal == Goal::Lurk(c))
            && let Some(p) = packs.iter().find(|p| !v.horde.groups[p.g].lair || flat(p.at, at) < OUT[4] * 2.0) {
                self.put(v, Goal::Lurk(c), order(p, Act::Go, c), VALUE, f32::INFINITY, &mut out);
            }
        let last = e.left <= e.last;
        let ready: Vec<(Pack, u8)> = packs.iter().filter_map(|p| match self.at(p.g) {
            Some(Goal::Muster(s)) if v.horde.groups[p.g].arrived || flat(p.at, at) < OUT[4] + 12.0 => Some((*p, s)),
            _ => None,
        }).collect();
        let bodies: usize = ready.iter().map(|p| p.0.n).sum();
        let mut strike = false;
        if last {
            strike = !ready.is_empty();
            for (p, _) in &ready {
                self.go(v, p, e.at, &mut out);
            }
        } else {
            // Кто ещё идёт к самолёту или гонится рядом с ним. Убитых, о которых никто не донёс, улей узнаёт по молчанию: срок вышел.
            let fresh = |g: usize| self.plans.get(g).and_then(Option::as_ref).is_some_and(|p| p.goal == Goal::Rush && v.time - p.since < e.pause * SPENT);
            let going: usize = v.packs().iter().filter(|p| fresh(p.g) || p.chase > 0 && flat(p.at, at) < OUT[4] * 2.0).map(|p| p.n).sum();
            let wait = if going == 0 { e.pause * 0.6 } else { e.pause };
            if v.time - r.strike > wait && going < e.crowd {
                for p in wave(&ready, e.crowd - going, v.skill, r.strikes, &kinds(v)) {
                    self.go(v, &p, e.at, &mut out);
                    strike = true;
                }
                if strike {
                    (r.strike, r.strikes) = (v.time, r.strikes + 1);
                }
            }
        }
        // Остальные сходятся и встают вокруг, пока есть место.
        let mut near: usize = packs.iter().filter(|p| matches!(self.at(p.g), Some(Goal::Muster(_) | Goal::Rush))).map(|p| p.n).sum();
        let mut held = [0usize; POSTS];
        self.plans.iter().flatten().for_each(|p| if let Goal::Muster(s) = p.goal && let Some(h) = held.get_mut(s as usize) { *h += 1 });
        for p in &packs {
            if out.len() >= CALL {
                break;
            }
            match self.at(p.g) {
                Some(Goal::Muster(s)) => {
                    if !last && v.horde.groups[p.g].arrived && let Some((to, c)) = shift(v.skill, s, &posts, &held, |s| self.bad.contains(&Goal::Muster(s))) {
                        held[s as usize % POSTS] -= 1;
                        held[to as usize] += 1;
                        self.put(v, Goal::Muster(to), order(p, Act::Ambush, c), VALUE, f32::INFINITY, &mut out);
                    }
                    continue;
                }
                Some(Goal::Rush) => continue,
                // Свет погас: теперь к самолёту.
                Some(Goal::Lurk(c)) if dark == Some(c) => continue,
                _ => {}
            }
            let far = flat(p.at, at);
            if near >= e.most && far > OUT[4] {
                break;
            }
            near += p.n;
            let side = side(p, &posts, &held, |s| self.bad.contains(&Goal::Muster(s)));
            match side.filter(|_| far >= NEAR && !(last && far < OUT[4] + 12.0)) {
                Some((s, c)) => {
                    held[s as usize] += 1;
                    self.put(v, Goal::Muster(s), order(p, Act::Ambush, c), VALUE, f32::INFINITY, &mut out);
                }
                // Уже рядом или встать негде: идут прямо.
                None => self.go(v, p, e.at, &mut out),
            }
        }
        let word = if last && strike {
            Word::Last
        } else if strike {
            Word::Strike
        } else if dark.is_some() && r.said == Some(Word::Come) {
            Word::Dark
        } else {
            // О том, что ждут остальных, говорят один раз, до первой волны.
            r.said.map_or(Word::Come, |w| if r.strikes == 0 { Word::Gather } else { w })
        };
        let pick = |all: &[&str]| all[v.time as usize % all.len()].to_string();
        let voice = if r.said == Some(word) || v.time - r.spoke < BREATH && word != Word::Last {
            String::new()
        } else {
            (r.said, r.spoke) = (Some(word), v.time);
            match word {
                Word::Come => pick(&["Мотор. Он хочет улететь. Идём все.", "Мы слышим самолёт. Бросаем всё."]),
                Word::Gather => pick(&["Не по одному. Ждём остальных.", "Стоим и ждём остальных."]),
                Word::Dark => pick(&["Сначала свет. Генератор стучит у самолёта.", "Погасим лампы, потом подойдём."]),
                Word::Strike => pick(&["Первые пошли.", "Эти к мотору. Остальные ждут."]),
                Word::Last => pick(&["Он улетает. Все к самолёту.", "Больше не ждём. Все разом."]),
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
}

fn order(p: &Pack, act: Act, c: Cell) -> Order {
    Order::new(p.g, act, format!("{},{}", c[0], c[2]))
}

/// Где встать вокруг самолёта: под открытым небом и так, чтобы оттуда его было видно. Номер места — направление, по кругу.
fn posts(v: &View, at: Cell) -> Vec<(u8, Cell)> {
    let w = &v.c.w;
    let eye = [at[0] as f32 + 0.5, at[1] as f32 + 1.6, at[2] as f32 + 0.5];
    let fits = |c: Cell| (12..NX - 12).contains(&c[0]) && (12..NZ - 12).contains(&c[2]) && v.nav.at(c).is_some() && !(2..12).any(|y| w.get([c[0], c[1] + y, c[2]]).solid()) && w.sees(eye, [c[0] as f32 + 0.5, c[1] as f32 + 1.6, c[2] as f32 + 0.5]);
    (0..POSTS as u8).filter_map(|s| {
        let (sin, cos) = math::sin_cos(s as f32 * std::f32::consts::TAU / POSTS as f32);
        OUT.iter().map(|d| [(eye[0] + cos * d) as i32, G + 1, (eye[2] + sin * d) as i32]).find(|c| fits(*c)).map(|c| (s, c))
    }).collect()
}
/// Сколько мест по кругу от одного до другого.
fn apart(a: u8, b: u8) -> u8 {
    let d = a.abs_diff(b);
    d.min(POSTS as u8 - d)
}
/// Куда встанет стая: ближе к той стороне, откуда идёт. Не дальше двух мест по кругу, иначе дорога прошла бы мимо самого самолёта.
fn side(p: &Pack, posts: &[(u8, Cell)], held: &[usize; POSTS], bad: impl Fn(u8) -> bool) -> Option<(u8, Cell)> {
    let far = |c: Cell| flat(p.at, mid(c));
    let own = posts.iter().min_by(|a, b| far(a.1).total_cmp(&far(b.1)))?.0;
    let cost = |&(s, c): &(u8, Cell)| held[s as usize] as f32 * ROOM + far(c);
    posts.iter().filter(|x| !bad(x.0) && apart(x.0, own) <= STEP).min_by(|a, b| cost(a).total_cmp(&cost(b))).copied()
}
/// Умелый улей обходит самолёт по кругу: с людного места стая переходит на соседнее, где пусто. Со второй ступени так заходят сбоку,
/// с третьей окружают целиком.
fn shift(skill: u32, s: u8, posts: &[(u8, Cell)], held: &[usize; POSTS], bad: impl Fn(u8) -> bool) -> Option<(u8, Cell)> {
    let gap = if skill >= skill::DRIVE { 2 } else if skill >= skill::RING { 3 } else { return None };
    let load = |s: u8| held[s as usize % POSTS];
    posts.iter().filter(|x| !bad(x.0) && x.0 != s && apart(x.0, s) <= STEP && load(x.0) + gap <= load(s)).min_by_key(|x| (load(x.0), x.0)).copied()
}
/// Кто пойдёт этой волной: на `want` тел. Неумелый улей шлёт тех, кто стоит вместе, со второй ступени с двух сторон, с третьей со всех.
fn wave(ready: &[(Pack, u8)], want: usize, skill: u32, strikes: u32, fit: &[[f32; 3]]) -> Vec<Pack> {
    let at = |s: u8| ready.iter().filter(|p| p.1 == s).map(|p| p.0.n).sum::<usize>();
    let Some(front) = ready.iter().map(|p| p.1).max_by_key(|&s| (at(s), s)) else { return vec![] };
    let mut turn = [0u8; POSTS];
    let mut list: Vec<(u8, usize, Pack)> = ready.iter().enumerate().map(|(i, &(p, s))| {
        let d = apart(s, front);
        let t = &mut turn[s as usize % POSTS];
        *t += 1;
        // Тяжёлые с первого удара впереди: доски ломать им.
        let key = if skill >= skill::TRICK && strikes == 0 && fit[p.g][0] >= 0.3 { 0 } else if skill >= skill::DRIVE { *t } else if skill >= skill::RING { d.min(POSTS as u8 / 2 - d) * 4 + *t } else { d * 4 + *t };
        (key, i, p)
    }).collect();
    list.sort_by_key(|x| (x.0, x.1));
    let mut left = want as i32;
    let mut out = vec![];
    for (_, _, p) in &list {
        if left > 0 && p.n as i32 <= left + 2 {
            left -= p.n as i32;
            out.push(*p);
        }
    }
    if out.is_empty() {
        out.extend(list.iter().map(|x| x.2).min_by_key(|p| p.n));
    }
    out
}
