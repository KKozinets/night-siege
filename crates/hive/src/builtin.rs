//! Встроенный разум: стратегия на правилах и карте вероятностей, без модели.
//!
//! Видит то же, что и модель (карту знаний и свои стаи), и отдаёт такие же приказы: их проверяет тот же код.
//! Стая, получившая дело, доводит его до конца; забрать её можно только ради заметно более важного,
//! поэтому стаи не мечутся туда-сюда. Решения зависят только от игрового времени и состояния.
use crate::brief::spot;
use crate::know::{Field, Knowledge, center, flat};
use crate::orders::{Act, MAX, Order, Reply};
use crate::view::{Pack, View};
use serde::{Deserialize, Serialize};
use world::*;

/// Важность дел. Стаю отрывают от прежнего дела, если новое важнее хотя бы на SWITCH.
const RING: f32 = 100.0;
const STORM: f32 = 95.0;
const MEET: f32 = 90.0;
const NEARBY: f32 = 85.0;
/// Дом, из которого донёсся громкий звук: это мог быть и брошенный камень, но проверить надо.
const HEARD: f32 = 80.0;
/// Машина, которую человек чинит: он к ней вернётся.
const CAR: f32 = 75.0;
const GATE: f32 = 70.0;
const SEARCH: f32 = 40.0;
const AMBUSH: f32 = 30.0;
const BRIDGE: f32 = 25.0;
const PATROL: f32 = 10.0;
const SWITCH: f32 = 30.0;
/// С какой доли послушных стай улей делает больше, чем окружить дом и войти: закрывает соседние дома и мосты.
/// В первые сутки человеку есть куда уйти.
const WIDE: f32 = 0.3;
/// Столько секунд после последней встречи держат в осаде дом, который ещё не обыскали целиком: дорога до него занимает минуту-две.
const SIEGE: f32 = 270.0;
/// Раньше этого стаю с дела не снимают, что бы ни случилось.
const SETTLE: f32 = 12.0;
/// Столько секунд контакт считается горячим: человека ищут там, где видели.
const HOT: f32 = 90.0;
/// Столько секунд после последней вести улей ищет активно, потом больше сторожит.
const WARM: f32 = 300.0;
/// Столько секунд улей помнит, что машину чинят.
const REPAIR: f32 = 900.0;
/// Реже этого тела не говорят.
const BREATH: f32 = 40.0;
/// На столько клеток вбок от беглеца заходят клещи.
const JAWS: f32 = 45.0;
/// Ближе этого друг к другу две стаи не сторожат.
const POST: f32 = 50.0;
/// Клеток в секунду у идущей стаи.
const PACE: f32 = 2.5;

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
enum Goal {
    /// Обыскать здание.
    Site(usize),
    /// Кольцо вокруг здания.
    Ring(usize),
    /// Перехватить у точки.
    Meet(Cell),
    Bridge(usize),
    Ambush(usize),
    Patrol(Cell),
    /// Засада у машины.
    Car,
    /// Приказ модели: пусть стая сперва дойдёт.
    Other,
}

#[derive(Serialize, Deserialize)]
struct Plan {
    order: Order,
    goal: Goal,
    value: f32,
    since: f32,
    until: f32,
}

/// Дело, на которое нужны стаи.
struct Need {
    goal: Goal,
    value: f32,
    /// Сколько стай.
    want: usize,
    /// Дальше этого стаю не гонят: не успеет.
    far: f32,
    /// На сколько секунд.
    hold: f32,
}

#[derive(Default, Serialize, Deserialize)]
pub struct Builtin {
    /// По номеру стаи: чем занята по решению встроенного разума.
    plans: Vec<Option<Plan>>,
    /// Последний свой приказ каждой стае: по нему видно чужие.
    mine: Vec<Option<Order>>,
    /// Куда послать не вышло (туда не дойти): больше не пробуем.
    bad: Vec<Goal>,
    /// Когда тела говорили в последний раз и о чём.
    said: Option<(f32, Topic)>,
}

/// О чём говорят тела рядом с человеком.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
enum Topic {
    Seen,
    Lost,
    Inside(i32),
    Lure,
    Car,
    Wait,
}

impl Builtin {
    /// Решить, что делать. jobs — последний принятый приказ каждой стае. Чужой приказ, который стая ещё выполняет, не перебивается без нужды:
    /// иначе при каждом сбое связи стаи поворачивали бы на полпути.
    pub fn think(&mut self, v: &View, k: &Knowledge, jobs: &[Option<Order>]) -> Reply {
        // Номера вразброс, чтобы послушные стаи были по всему городу; со временем к ним добавляются остальные.
        let packs: Vec<Pack> = v.packs().into_iter().filter(|p| !v.horde.groups[p.g].lair && (p.g * 7 % 10) as f32 + 0.5 <= v.share * 10.0).collect();
        self.plans.resize_with(v.horde.groups.len(), || None);
        self.mine.resize(v.horde.groups.len(), None);
        self.forget(v, k, jobs);
        let mut out = vec![];
        let mut why = vec![];
        self.gather(v, &packs, &mut out);
        let mut needs = self.pursuit(v, k, &mut why);
        needs.extend(self.standing(v, k, &mut why));
        needs.sort_by(|a, b| b.value.total_cmp(&a.value));
        for n in needs {
            if self.bad.contains(&n.goal) {
                continue;
            }
            self.assign(v, k, &packs, &n, &mut out);
        }
        self.sweep(v, k, &packs, &mut out);
        if why.is_empty() {
            why.push(if v.sun < 0.3 { "ночь, обыскиваем дома" } else { "тихо, сторожим улицы и обыскиваем дома" }.into());
        }
        let voice = self.speak(v, k);
        Reply { voice, thought: why.join("; "), orders: out.into_iter().map(Ok).collect(), ..Default::default() }
    }

    /// Загруженные планы ссылаются на здания и мосты этого города.
    pub(crate) fn fits(&self, sites: usize, bridges: usize) -> bool {
        self.plans.iter().flatten().map(|p| &p.goal).chain(&self.bad).all(|g| match *g {
            Goal::Site(i) | Goal::Ring(i) | Goal::Ambush(i) => i < sites,
            Goal::Bridge(i) => i < bridges,
            Goal::Meet(_) | Goal::Patrol(_) | Goal::Car | Goal::Other => true,
        })
    }

    /// Приказ не принят: дело вычёркивается.
    pub(crate) fn refused(&mut self, o: &Order) {
        let plan = usize::try_from(o.pack - 1).ok().and_then(|g| self.plans.get_mut(g));
        if let Some(p) = plan.and_then(|p| p.take_if(|p| p.order == *o)) {
            self.bad.push(p.goal);
        }
    }

    /// Планы, которые выполнены, устарели или заменены чужим приказом.
    fn forget(&mut self, v: &View, k: &Knowledge, jobs: &[Option<Order>]) {
        let hot: Vec<_> = k.fields.iter().zip(&v.taken).filter(|(_, t)| !**t).filter_map(|(f, _)| f.seen).filter(|s| v.time - s.t < SIEGE).collect();
        for (g, slot) in self.plans.iter_mut().enumerate() {
            // Стаи больше нет: её дело достанется другой.
            if v.horde.felt(g) == 0 {
                *slot = None;
                continue;
            }
            let job = jobs.get(g).and_then(|j| j.as_ref());
            if job.is_some() && job != self.mine[g].as_ref() {
                let known = slot.as_ref().is_some_and(|p| p.goal == Goal::Other && Some(&p.order) == job);
                if v.horde.groups[g].arrived {
                    *slot = None;
                } else if !known {
                    *slot = job.map(|o| Plan { order: o.clone(), goal: Goal::Other, value: SEARCH, since: v.time, until: f32::INFINITY });
                }
                continue;
            }
            let Some(p) = slot else { continue };
            let done = match p.goal {
                Goal::Site(_) => v.horde.groups[g].arrived,
                // Кольцо и перехват нужны, пока человек рядом.
                Goal::Ring(s) => v.time - p.since > SETTLE && k.heard.is_none_or(|h| h.site != s || v.time - h.t > HOT || k.searched[s].is_some_and(|t| t > h.t)) && !hot.iter().any(|h| k.sites[s].gap(mid(h.at)) < 25.0 && k.searched[s].is_none_or(|t| t < h.t)),
                Goal::Meet(c) => v.time - p.since > SETTLE && !hot.iter().any(|h| h.now && flat(mid(h.at), mid(c)) < 60.0),
                _ => false,
            };
            if done || v.time > p.until || job != Some(&p.order) {
                *slot = None;
            }
        }
    }

    /// Остатки стай присоединяются к соседям: по одному тела легко перебить.
    fn gather(&mut self, v: &View, packs: &[Pack], out: &mut Vec<Order>) {
        let mut taken = vec![];
        for p in packs.iter().filter(|p| p.n <= 2 && p.chase == 0) {
            let to = packs.iter().filter(|o| o.g != p.g && o.n > 2 && o.n <= 12 && !taken.contains(&o.g)).map(|o| (route(v, p.at, o.at), o.g)).filter(|o| o.0 < 120.0).min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            if let Some((_, g)) = to {
                taken.push(g);
                self.plans[p.g] = None;
                out.push(Order::new(p.g, Act::Merge, (g + 1).to_string()));
            }
        }
    }

    /// Дела вокруг людей, которых недавно видели.
    fn pursuit(&self, v: &View, k: &Knowledge, why: &mut Vec<String>) -> Vec<Need> {
        let mut needs = vec![];
        for (n, f) in k.fields.iter().enumerate() {
            let Some(s) = f.seen.filter(|s| !v.taken[n] && v.time - s.t < SIEGE) else { continue };
            let (at, age) = (mid(s.at), v.time - s.t);
            let who = if k.fields.len() > 1 { format!("человек {}", n + 1) } else { "человек".into() };
            why.push(if s.now { format!("видим: {who} — {}", spot(v.c, s.at)) } else { format!("{who} пропал {} с назад: {}, ищем рядом", age as i32, spot(v.c, s.at)) });
            let shut = k.site_at(s.at).filter(|&h| k.searched[h].is_none_or(|t| t < s.t));
            if age >= HOT && shut.is_none() {
                continue;
            }
            match shut {
                Some(h) => {
                    let wide = k.sites[h].r.w().max(k.sites[h].r.d()) > 45;
                    needs.push(Need { goal: Goal::Ring(h), value: RING, want: 1 + wide as usize, far: 220.0, hold: 120.0 });
                    needs.push(Need { goal: Goal::Site(h), value: STORM, want: 1 + (v.share > 0.5) as usize, far: 220.0, hold: 240.0 });
                    // Через подвал или по крышам он уйдёт в соседний дом, пока ломают дверь этого.
                    needs.extend(k.links[h].iter().take((v.share > WIDE) as usize + (v.share > 0.6) as usize).map(|&(n, _)| Need { goal: Goal::Ring(n), value: NEARBY, want: 1, far: 160.0, hold: 90.0 }));
                }
                None if age < 30.0 => {
                    // Наперерез: туда, где он будет, если не свернёт.
                    let go = |i: usize, m: i32| (at[i * 2] + s.dir[i] * 6.0).clamp(8.0, (m - 9) as f32) as i32;
                    needs.push(Need { goal: Goal::Meet([go(0, NX), G + 1, go(1, NZ)]), value: MEET, want: 1, far: 160.0, hold: 45.0 });
                    // Клещи: ещё две стаи отрезают боковые улицы, пока погоня идёт сзади.
                    let l = math::hypot(s.dir[0], s.dir[1]);
                    if v.share > 0.45 && l > 0.4 {
                        for w in [-JAWS, JAWS] {
                            let p = |i: usize, m: i32| (at[i * 2] + s.dir[i] * 3.0 + [-s.dir[1], s.dir[0]][i] / l * w).clamp(8.0, (m - 9) as f32) as i32;
                            needs.push(Need { goal: Goal::Meet([p(0, NX), G + 1, p(1, NZ)]), value: NEARBY, want: 1, far: 130.0, hold: 45.0 });
                        }
                    }
                }
                None => {}
            }
            // Дом обыскан, а его там нет: он в соседних.
            if let Some(h) = k.site_at(s.at).filter(|&h| !s.now && k.searched[h].is_some_and(|t| t > s.t)) {
                // Ложный уход: стаи расходятся на виду, а одна остаётся и молчит.
                needs.push(Need { goal: Goal::Ambush(h), value: NEARBY, want: 1, far: 90.0, hold: 120.0 });
                why.push("обыскали, уходим на виду, одна стая ждёт".into());
                needs.extend(k.next_door(h, s.t, 45.0).into_iter().take((v.share > WIDE) as usize + (v.share * 2.0) as usize).map(|i| Need { goal: Goal::Site(i), value: NEARBY, want: 1, far: 220.0, hold: 240.0 }));
            }
            if !s.now {
                // Куда он вероятнее всего спрятался.
                for (i, _) in top(&f.inn, 1 + (v.share * 3.0) as usize).into_iter().filter(|&(i, p)| p > 0.03 && k.sites[i].gap(at) < 200.0) {
                    needs.push(Need { goal: Goal::Site(i), value: NEARBY, want: 1, far: 260.0, hold: 240.0 });
                }
            }
            // Река держит его на этом берегу, если закрыть мосты.
            let mut gates: Vec<(f32, usize)> = v.c.bridges.iter().enumerate().map(|(i, b)| (flat(at, mid(*b)), i)).filter(|b| b.0 < 320.0).collect();
            gates.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            for (_, i) in gates.into_iter().take(if v.share > WIDE { 2 } else { 0 }) {
                needs.push(Need { goal: Goal::Bridge(i), value: GATE, want: 1, far: 320.0, hold: HOT });
            }
        }
        if let Some(h) = k.heard.filter(|h| v.time - h.t < HOT) {
            if k.searched[h.site].is_none_or(|t| t < h.t) {
                if k.habits.fooled() {
                    // Приманка: дом проверит одна стая и только если стоит рядом, остальные ждут того, кто бросил, у соседних домов.
                    why.push(format!("шумят {}-й раз впустую: {}, ждём вокруг", k.habits.empty + 1, spot(v.c, h.at)));
                    needs.push(Need { goal: Goal::Site(h.site), value: SEARCH, want: 1, far: 60.0, hold: 180.0 });
                    needs.extend(k.next_door(h.site, h.t, 60.0).into_iter().take(2).map(|i| Need { goal: Goal::Ambush(i), value: HEARD, want: 1, far: 160.0, hold: 120.0 }));
                    return needs;
                }
                why.push(format!("шумели: {}", spot(v.c, h.at)));
                needs.push(Need { goal: Goal::Ring(h.site), value: HEARD, want: 1, far: 160.0, hold: 90.0 });
                needs.push(Need { goal: Goal::Site(h.site), value: HEARD, want: 1, far: 160.0, hold: 180.0 });
            } else if v.time - h.t < 90.0 {
                needs.extend(k.next_door(h.site, h.t, 30.0).into_iter().take(2).map(|i| Need { goal: Goal::Site(i), value: SEARCH, want: 1, far: 160.0, hold: 180.0 }));
            }
        }
        needs
    }

    /// Постоянные дела: мосты, машина и засады там, куда человека приведут голод, жажда и раны.
    fn standing(&self, v: &View, k: &Knowledge, why: &mut Vec<String>) -> Vec<Need> {
        let mut needs: Vec<Need> = (0..v.c.bridges.len()).map(|i| Need { goal: Goal::Bridge(i), value: BRIDGE, want: 1, far: 400.0, hold: 240.0 }).collect();
        if repaired(v, k) {
            why.push("он чинит машину и вернётся к ней: ждём там".into());
            needs.push(Need { goal: Goal::Car, value: CAR, want: 1 + (v.share > 0.5) as usize, far: 500.0, hold: 300.0 });
        }
        let free = |n: &usize| !v.taken[*n];
        let pull: Vec<f32> = k.sites.iter().map(|s| if s.lure < 2.0 { 0.0 } else { s.lure * k.habits.taste(s.kind) * (0..k.fields.len()).filter(free).map(|n| 0.002 + k.within(&k.fields[n], s.mid(), 150.0)).sum::<f32>() }).collect();
        for (i, _) in top(&pull, 6).into_iter().filter(|t| t.1 > 0.0) {
            needs.push(Need { goal: Goal::Ambush(i), value: AMBUSH, want: 1, far: 400.0, hold: 240.0 });
        }
        needs
    }

    /// Поставить на дело ближайшие стаи, которых можно взять.
    fn assign(&mut self, v: &View, k: &Knowledge, packs: &[Pack], n: &Need, out: &mut Vec<Order>) {
        let at = target(v, k, n.goal);
        // Кто уже занят этим делом: перехват считается тем же, если точка сдвинулась недалеко.
        let same = |g: Goal| match (g, n.goal) {
            (Goal::Meet(a), Goal::Meet(b)) => flat(mid(a), mid(b)) < 30.0,
            (a, b) => a == b,
        };
        let mut have = 0;
        for p in self.plans.iter_mut().flatten().filter(|p| same(p.goal)) {
            have += 1;
            if n.value > p.value {
                p.value = n.value;
                p.until = p.until.max(v.time + n.hold);
            }
        }
        while have < n.want && out.len() < MAX {
            let best = packs
                .iter()
                .filter(|p| p.n > 2 && p.chase * 3 < p.n)
                .filter(|p| self.plans[p.g].as_ref().is_none_or(|o| o.value + SWITCH <= n.value && v.time - o.since > SETTLE))
                .map(|p| (route(v, p.at, at), p))
                .filter(|p| p.0 < n.far)
                .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.g.cmp(&b.1.g)));
            let Some((_, p)) = best else { return };
            self.give(v, k, p, n.goal, n.value, n.hold, out);
            have += 1;
        }
    }

    /// Свободные стаи: часть обыскивает самые вероятные здания, остальные сторожат там, где человек может пройти.
    fn sweep(&mut self, v: &View, k: &Knowledge, packs: &[Pack], out: &mut Vec<Order>) {
        let live: Vec<_> = k.fields.iter().enumerate().filter(|(n, _)| !v.taken[*n]).map(|(_, f)| f).collect();
        let fresh = live.iter().any(|f| f.news > 0.0 && v.time - f.news < WARM);
        // Ночью на улице никого не разглядеть, поэтому больше стай идёт по домам.
        // След остыл — улей отступает и даёт человеку выйти самому: иначе после погони негде перевести дух.
        let rest = live.iter().any(|f| f.seen.is_some_and(|s| (HOT..WARM).contains(&(v.time - s.t)) && f.news <= s.t));
        let most = if rest { 0 } else { packs.len() * (1 + fresh as usize + (v.sun < 0.3) as usize) / 6 };
        let mut searching = self.plans.iter().flatten().filter(|p| matches!(p.goal, Goal::Site(_))).count();
        let mut inn: Vec<f32> = (0..k.sites.len()).map(|i| live.iter().map(|f| f.inn[i]).sum::<f32>() * k.habits.taste(k.sites[i].kind)).collect();
        let mut spots = posts(&live);
        for b in &self.bad {
            match *b {
                Goal::Site(i) => inn[i] = 0.0,
                Goal::Patrol(c) => spots.retain(|s| flat(s.1, mid(c)) > POST),
                _ => {}
            }
        }
        for p in self.plans.iter().flatten() {
            match p.goal {
                Goal::Site(i) => inn[i] *= 0.1,
                Goal::Patrol(c) => spots.retain(|s| flat(s.1, mid(c)) > POST),
                _ => {}
            }
        }
        for p in packs.iter().filter(|p| p.n > 2 && p.chase == 0) {
            if self.plans[p.g].is_some() || out.len() >= MAX {
                continue;
            }
            let site = if searching < most {
                (0..inn.len()).map(|i| (inn[i] / (route(v, p.at, k.sites[i].mid()) + 60.0), i)).filter(|s| s.0 > 0.0).max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)))
            } else {
                None
            };
            if let Some((_, i)) = site {
                searching += 1;
                inn[i] *= 0.1;
                self.give(v, k, p, Goal::Site(i), SEARCH, 300.0, out);
                continue;
            }
            let post = spots.iter().enumerate().map(|(n, s)| (s.0 / (route(v, p.at, s.1) + 150.0), n)).max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)));
            if let Some((_, n)) = post {
                let (_, at) = spots.remove(n);
                self.give(v, k, p, Goal::Patrol(cell(at)), PATROL, 180.0, out);
            }
        }
    }

    /// Что скажут тела рядом с человеком. Говорят только о том, что улей знает, поэтому по словам ясно, что он задумал.
    fn speak(&mut self, v: &View, k: &Knowledge) -> String {
        let last = k.fields.iter().zip(&v.taken).filter(|(_, t)| !**t).filter_map(|(f, _)| f.seen).filter(|s| v.time - s.t < HOT).max_by(|a, b| a.t.total_cmp(&b.t));
        let lured = k.heard.is_some_and(|h| v.time - h.t < 30.0) && k.habits.fooled();
        let topic = match last {
            Some(s) if s.now => match k.site_at(s.at) {
                Some(_) => Topic::Inside((s.at[1] - G - 1).div_euclid(FLOOR) + 1),
                None => Topic::Seen,
            },
            _ if lured => Topic::Lure,
            Some(s) if k.site_at(s.at).is_some_and(|h| k.searched[h].is_some_and(|t| t > s.t)) => Topic::Wait,
            Some(_) => Topic::Lost,
            None if repaired(v, k) => Topic::Car,
            None => return String::new(),
        };
        if self.said.is_some_and(|(t, old)| old == topic || v.time - t < BREATH) {
            return String::new();
        }
        self.said = Some((v.time, topic));
        let pick = |all: &[&str]| all[v.time as usize % all.len()].to_string();
        match topic {
            Topic::Seen => pick(&["Мы тебя видим. Впереди тоже мы.", "Беги. На соседней улице нас больше.", "Вот он. Обходим с двух сторон."]),
            Topic::Lost => pick(&["Он где-то рядом. Проверяем двери.", "Только что был здесь. Далеко не ушёл.", "Ищем в соседних домах."]),
            Topic::Inside(n) if n < 1 => pick(&["Он в подвале. Закрываем выходы.", "Внизу кто-то дышит. Спускаемся."]),
            Topic::Inside(n) => match n {
                1 => pick(&["Он внутри. Встаём у дверей.", "Он на первом этаже. Окна тоже держим."]),
                2 => "Он на втором этаже. Поднимаемся.".into(),
                3 => "Он на третьем этаже. Поднимаемся.".into(),
                _ => pick(&["Он наверху. Лестница наша.", "Он высоко забрался. Подождём и внизу."]),
            },
            Topic::Lure => pick(&["Опять бутылка. Мы туда больше не ходим.", "Шумит там, а сам стоит в другом месте."]),
            Topic::Car => pick(&["Мы нашли твою машину. Приходи.", "Капот ещё тёплый от рук. Подождём у машины."]),
            Topic::Wait => pick(&["Здесь пусто. Уходим.", "Никого. Идём дальше."]),
        }
    }

    fn give(&mut self, v: &View, k: &Knowledge, p: &Pack, goal: Goal, value: f32, hold: f32, out: &mut Vec<Order>) {
        let g = p.g;
        let site = |i: usize| (i + 1).to_string();
        let point = |c: Cell| format!("{},{}", c[0], c[2]);
        let order = match goal {
            Goal::Site(i) => {
                // Слышали или видели, на каком этаже: первая стая идёт сразу туда, следующая обходит весь дом.
                let first = !self.plans.iter().flatten().any(|p| p.goal == goal);
                let heard = k.heard.filter(|h| h.site == i && v.time - h.t < 60.0).map(|h| (h.t, h.at));
                let seen = k.fields.iter().filter_map(|f| f.seen).filter(|s| v.time - s.t < 40.0 && k.site_at(s.at) == Some(i)).map(|s| (s.t, s.at));
                let last = seen.chain(heard).filter(|_| first).max_by(|a, b| a.0.total_cmp(&b.0));
                // На крыше обыскивать нечего: туда пойдёт погоня, а стае нужен весь дом.
                let floor = last.map(|(_, at)| (at[1] - G - 1).div_euclid(FLOOR) + 1).filter(|&n| n <= k.sites[i].floors.max(1)).map(i64::from);
                Order { floor, ..Order::new(g, Act::Search, site(i)) }
            }
            Goal::Ring(i) => Order::new(g, Act::Surround, site(i)),
            Goal::Ambush(i) => Order::new(g, Act::Ambush, site(i)),
            Goal::Bridge(i) => Order::new(g, Act::Guard, format!("M{}", i + 1)),
            Goal::Meet(c) => Order::new(g, Act::Go, point(c)),
            Goal::Patrol(c) => Order::new(g, Act::Guard, point(c)),
            Goal::Car => Order::new(g, Act::Ambush, point(v.prize.unwrap_or(v.c.car))),
            Goal::Other => return,
        };
        // Время на дорогу не входит в срок дела.
        let way = route(v, p.at, target(v, k, goal)) / PACE;
        self.mine[g] = Some(order.clone());
        self.plans[g] = Some(Plan { order: order.clone(), goal, value, since: v.time, until: v.time + hold + way });
        out.push(order);
    }
}

/// Недавно видели, что машину кто-то чинит.
fn repaired(v: &View, k: &Knowledge) -> bool {
    k.marks.iter().any(|m| Some(m.at) == v.prize && v.time - m.t < REPAIR)
}

/// Где сторожить: места, рядом с которыми человек вероятнее всего на улице, не ближе POST друг к другу.
fn posts(live: &[&Field]) -> Vec<(f32, V3)> {
    let mut out = vec![0.0f32; live.first().map_or(0, |f| f.out.len())];
    for f in live {
        out.iter_mut().zip(&f.out).for_each(|(a, b)| *a += b);
    }
    let mut spots: Vec<(f32, V3)> = vec![];
    for (i, p) in top(&out, 600) {
        let m = center(i);
        if p <= 0.0 || spots.len() >= 40 {
            break;
        }
        match spots.iter_mut().find(|s| flat(s.1, m) <= POST) {
            Some(s) => s.0 += p,
            None => spots.push((p, m)),
        }
    }
    spots
}

/// Куда идти за этим делом.
fn target(v: &View, k: &Knowledge, goal: Goal) -> V3 {
    match goal {
        Goal::Site(i) | Goal::Ring(i) | Goal::Ambush(i) => k.sites[i].mid(),
        Goal::Bridge(i) => mid(v.c.bridges[i]),
        Goal::Car => mid(v.prize.unwrap_or(v.c.car)),
        Goal::Meet(c) | Goal::Patrol(c) => mid(c),
        // У чужого приказа место знает только он сам, путь к нему не нужен.
        Goal::Other => [0.0; 3],
    }
}

/// Сколько клеток идти: тела не плавают, на другой берег путь только через мост.
fn route(v: &View, a: V3, b: V3) -> f32 {
    let bank = |p: V3| p[0] > v.c.river_x(p[2] as i32) as f32;
    if bank(a) == bank(b) || v.c.bridges.is_empty() {
        return flat(a, b);
    }
    v.c.bridges.iter().map(|m| flat(a, mid(*m)) + flat(mid(*m), b)).fold(f32::INFINITY, f32::min)
}

/// n самых больших значений с номерами; при равных — меньший номер.
pub(crate) fn top(v: &[f32], n: usize) -> Vec<(usize, f32)> {
    let mut all: Vec<(usize, f32)> = v.iter().copied().enumerate().collect();
    all.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    all.truncate(n);
    all
}
