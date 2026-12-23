//! Встроенный разум: стратегия на правилах и карте вероятностей, без модели.
//!
//! Видит то же, что и модель (карту знаний и свои стаи), и отдаёт такие же приказы: их проверяет тот же код.
//!
//! Как он думает: вести о человеке открывают замысел (`Scheme`) в несколько шагов — штурм, измор, ловушку, облаву, —
//! замысел и рефлексы стратегии называют дела (`Need`), а дела достаются ближайшим стаям. Какие замыслы ему доступны, решает день (`skill`),
//! какой из них он выберет — нрав, прошлые удачи и то, что он узнал о человеке. О замысле стаи говорят вслух: по словам и по тому,
//! где они стоят, его можно разгадать.
//!
//! Стая, получившая дело, доводит его до конца; забрать её можно только ради заметно более важного,
//! поэтому стаи не мечутся туда-сюда. Решения зависят только от игрового времени и состояния.
use crate::brief::spot;
use crate::habits::Lair;
use crate::know::{Contact, Field, Knowledge, STEP, center, flat};
use crate::orders::{Act, Order, Reply};
use crate::skill::{self, Ploy, Record, Temper};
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
/// Больше приказов за одну мысль не отдаёт: остальные стаи получат их следующим ходом, и кадр не дёргается.
const BATCH: usize = 10;
/// Реже этого тела не говорят.
const BREATH: f32 = 40.0;
/// На столько клеток вбок от беглеца заходят клещи.
const JAWS: f32 = 45.0;
/// Ближе этого друг к другу две стаи не сторожат.
const POST: f32 = 50.0;
/// Дольше этого стаи не ждут, пока соберутся остальные.
const MUSTER: f32 = 90.0;
/// Дольше этого один замысел не тянется.
const LONG: f32 = 420.0;
/// Столько секунд стаи делают вид, что ушли.
const AWAY: f32 = 110.0;
/// Облава: на сколько клеток впереди ждёт засада, насколько широко идут загонщики.
const AHEAD: f32 = 70.0;
const BELT: f32 = 45.0;
/// Чаще к убежищу ночью не ходят.
const RAID: f32 = 700.0;
/// Свежим считается след, найденный не раньше.
const FRESH: f32 = 60.0;
/// Квартал прочёсывают столько секунд, потом переходят к другому; на обысканный дом столько же не возвращаются.
const COMB: f32 = 300.0;
const STALE: f32 = 900.0;
/// Через столько секунд тишины улей ищет настойчивее.
const BORED: f32 = 240.0;
/// Клеток в секунду у идущей стаи.
const PACE: f32 = 2.5;

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub(crate) enum Goal {
    /// Обыскать здание.
    Site(usize),
    /// Кольцо вокруг здания.
    Ring(usize),
    /// Кольцо с одним свободным выходом, напротив которого засада.
    Trap(usize),
    /// Перехватить у точки.
    Meet(Cell),
    Bridge(usize),
    Ambush(usize),
    /// Засада под открытым небом.
    Lurk(Cell),
    Patrol(Cell),
    /// Сбор у самолёта с этой стороны света и приступ.
    Muster(u8),
    Rush,
    /// Засада у машины.
    Car,
    /// Приказ модели: пусть стая сперва дойдёт.
    Other,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct Plan {
    order: Order,
    pub goal: Goal,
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

/// Замысел в работе.
#[derive(Clone, Serialize, Deserialize)]
struct Scheme {
    ploy: Ploy,
    /// На кого.
    who: usize,
    /// О каком доме речь; у облавы — дом, где ждёт засада.
    site: Option<usize>,
    /// Откуда начали и куда гонят.
    at: Cell,
    dir: [f32; 2],
    /// Шаг замысла и когда он начался.
    step: u8,
    since: f32,
    born: f32,
    /// Об этом шаге уже сказали вслух.
    told: bool,
}
impl Scheme {
    fn siege(&self) -> bool {
        matches!(self.ploy, Ploy::Storm | Ploy::Hold | Ploy::Trap | Ploy::Den)
    }
    fn next(&mut self, t: f32) {
        (self.step, self.since, self.told) = (self.step + 1, t, false);
    }
}

#[derive(Default, Serialize, Deserialize)]
pub struct Builtin {
    /// По номеру стаи: чем занята по решению встроенного разума.
    pub(crate) plans: Vec<Option<Plan>>,
    /// Последний свой приказ каждой стае: по нему видно чужие.
    mine: Vec<Option<Order>>,
    /// Куда послать не вышло (туда не дойти): больше не пробуем.
    pub(crate) bad: Vec<Goal>,
    /// Когда тела говорили в последний раз и о чём.
    said: Option<(f32, Topic)>,
    /// Сид партии: от него нрав и причуды.
    seed: u64,
    pub temper: Temper,
    schemes: Vec<Scheme>,
    pub record: Record,
    /// До этого времени стаи не ищут, а собираются: человеку дают перевести дух.
    calm: f32,
    /// Квартал, который прочёсывают, и с какого времени.
    comb: Option<(usize, f32)>,
    /// Засады, где никого не дождались, и когда туда можно снова.
    cold: Vec<(usize, f32)>,
    /// Когда в последний раз ходили ночью к убежищу.
    raid: Option<f32>,
    /// Приступ к самолёту.
    pub(crate) rush: Option<crate::rush::Rush>,
    /// По номеру человека: весть, после которой уже гнали или притворялись.
    used: Vec<f32>,
}

/// О чём говорят тела рядом с человеком.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
enum Topic {
    Seen,
    Lost,
    Inside(i32),
    Lure,
    Car,
    /// Шаг замысла.
    Plan,
    /// Собираются.
    Calm,
    Road,
}

/// Стороны света: облава идёт в одну из них. x растёт на восток, z на юг.
pub(crate) const WINDS: [([f32; 2], &str); 4] = [([0.0, -1.0], "на север"), ([1.0, 0.0], "на восток"), ([0.0, 1.0], "на юг"), ([-1.0, 0.0], "на запад")];

impl Builtin {
    pub fn new(seed: u64) -> Self {
        Builtin { seed, temper: Temper::of(seed), ..Default::default() }
    }

    /// Решить, что делать. jobs — последний принятый приказ каждой стае. Чужой приказ, который стая ещё выполняет, не перебивается без нужды:
    /// иначе при каждом сбое связи стаи поворачивали бы на полпути.
    pub fn think(&mut self, v: &View, k: &Knowledge, jobs: &[Option<Order>]) -> Reply {
        // Номера вразброс, чтобы послушные стаи были по всему городу; со временем к ним добавляются остальные.
        let packs: Vec<Pack> = v.packs().into_iter().filter(|p| !v.horde.groups[p.g].lair && (p.g * 7 % 10) as f32 + 0.5 <= v.share * 10.0).collect();
        self.plans.resize_with(v.horde.groups.len(), || None);
        self.mine.resize(v.horde.groups.len(), None);
        if let Some(r) = self.assault(v) {
            return r;
        }
        self.forget(v, k, jobs);
        self.follow(v, k);
        self.plot(v, k);
        let mut out = vec![];
        let mut why = vec![];
        self.gather(v, &packs, &mut out);
        let mut needs = self.pursuit(v, k, &mut why);
        needs.extend(self.scheme(v, k, &mut why));
        needs.extend(self.clues(v, k, &mut why));
        needs.extend(self.standing(v, k, &mut why));
        needs.sort_by(|a, b| b.value.total_cmp(&a.value));
        let fit = if v.skill >= skill::TRICK { kinds(v) } else { vec![] };
        for n in needs {
            if self.bad.contains(&n.goal) {
                continue;
            }
            self.assign(v, k, &packs, &fit, &n, &mut out);
        }
        self.sweep(v, k, &packs, &mut out, &mut why);
        let voice = self.speak(v, k);
        Reply { voice, thought: why.join("; "), orders: out.into_iter().map(Ok).collect(), ..Default::default() }
    }

    /// Бросить все дела и замыслы.
    pub(crate) fn drop_all(&mut self) {
        self.schemes.clear();
        self.plans.iter_mut().for_each(|p| *p = None);
    }

    /// Какой замысел сейчас в работе, для отладки и дневника.
    pub fn plans(&self) -> impl Iterator<Item = (Ploy, u8)> + '_ {
        self.schemes.iter().map(|s| (s.ploy, s.step))
    }

    /// Загруженные планы ссылаются на здания и мосты этого города.
    pub(crate) fn fits(&self, sites: usize, bridges: usize) -> bool {
        self.plans.iter().flatten().map(|p| &p.goal).chain(&self.bad).all(|g| match *g {
            Goal::Site(i) | Goal::Ring(i) | Goal::Trap(i) | Goal::Ambush(i) => i < sites,
            Goal::Bridge(i) => i < bridges,
            Goal::Meet(_) | Goal::Lurk(_) | Goal::Patrol(_) | Goal::Muster(_) | Goal::Rush | Goal::Car | Goal::Other => true,
        }) && self.schemes.iter().filter_map(|s| s.site).chain(self.cold.iter().map(|c| c.0)).all(|i| i < sites)
    }

    /// Приказ не принят: дело вычёркивается.
    pub(crate) fn refused(&mut self, o: &Order) {
        let plan = usize::try_from(o.pack - 1).ok().and_then(|g| self.plans.get_mut(g));
        if let Some(p) = plan.and_then(|p| p.take_if(|p| p.order == *o)) {
            // Ловушку у этого дома не поставить: человека возьмут измором.
            if let Goal::Trap(h) = p.goal {
                self.schemes.iter_mut().filter(|s| s.ploy == Ploy::Trap && s.site == Some(h)).for_each(|s| s.ploy = Ploy::Hold);
            }
            self.bad.push(p.goal);
        }
    }

    /// Планы, которые выполнены, устарели или заменены чужим приказом.
    fn forget(&mut self, v: &View, k: &Knowledge, jobs: &[Option<Order>]) {
        let hot: Vec<_> = k.fields.iter().zip(&v.taken).filter(|(_, t)| !**t).filter_map(|(f, _)| f.seen).filter(|s| v.time - s.t < SIEGE).collect();
        let kept: Vec<usize> = self.schemes.iter().filter(|s| s.siege()).filter_map(|s| s.site).collect();
        self.cold.retain(|c| c.1 > v.time);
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
                Goal::Ring(s) | Goal::Trap(s) => !kept.contains(&s) && v.time - p.since > SETTLE && k.heard.is_none_or(|h| h.site != s || v.time - h.t > HOT || k.searched[s].is_some_and(|t| t > h.t)) && !hot.iter().any(|h| k.sites[s].gap(mid(h.at)) < 25.0 && k.searched[s].is_none_or(|t| t < h.t)),
                Goal::Meet(c) => v.time - p.since > SETTLE && !hot.iter().any(|h| h.now && flat(mid(h.at), mid(c)) < 60.0),
                _ => false,
            };
            if done || v.time > p.until || job != Some(&p.order) {
                if let Goal::Ambush(i) = p.goal {
                    self.cold.push((i, v.time + STALE));
                }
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

    /// Стаи, посланные за этим, уже на месте?
    fn ready(&self, v: &View, goal: impl Fn(Goal) -> bool) -> usize {
        self.plans.iter().enumerate().filter(|(g, p)| p.as_ref().is_some_and(|p| goal(p.goal)) && v.horde.groups[*g].arrived).count()
    }

    /// Шаги замыслов: пора ли дальше и не кончился ли какой-то.
    fn follow(&mut self, v: &View, k: &Knowledge) {
        for mut s in std::mem::take(&mut self.schemes) {
            let age = v.time - s.since;
            let seen = k.fields.get(s.who).and_then(|f| f.seen);
            // Встреча уже после начала: замысел её и ждал.
            let met = seen.filter(|c| c.t > s.born + SETTLE);
            let over = if v.taken.get(s.who).is_none_or(|t| *t) {
                Some(true)
            } else if v.time - s.born > LONG {
                Some(false)
            } else if let Some(h) = s.site.filter(|_| s.siege()) {
                match met {
                    Some(c) if k.site_at(c.at) != Some(h) => Some(k.sites[h].gap(mid(c.at)) < AHEAD / 2.0),
                    _ if k.searched[h].is_some_and(|t| t > s.born && seen.is_none_or(|c| t > c.t)) => Some(met.is_some()),
                    _ => None,
                }
            } else if met.is_some() {
                Some(true)
            } else {
                let done = if s.ploy == Ploy::Fake { age > AWAY } else { s.step > 0 && self.belt(&s, k).is_empty() };
                done.then_some(false)
            };
            if let Some(hit) = over {
                self.record.close(s.ploy, hit);
                // Не нашли и больше придумать нечего: собраться и дать человеку выйти самому.
                if !hit && (!s.siege() || s.ploy == Ploy::Den || v.skill < skill::DRIVE) {
                    self.calm = v.time + rest(v.skill);
                }
                continue;
            }
            let go = match (s.ploy, s.step, s.site) {
                (Ploy::Hold, 0, Some(h)) => self.ready(v, |g| g == Goal::Ring(h)) > 0 || age > MUSTER,
                (Ploy::Hold, 1, _) => age > self.temper.patience(),
                (Ploy::Trap, 0, Some(h)) => self.ready(v, |g| g == Goal::Trap(h)) > 0 || age > MUSTER,
                (Ploy::Den, 0, _) => self.ready(v, |g| matches!(g, Goal::Lurk(_))) > 1 || age > MUSTER * 1.5,
                (Ploy::Den, 1, Some(h)) => self.ready(v, |g| g == Goal::Ring(h)) > 0 || age > MUSTER,
                (Ploy::Drive, 0, _) => self.ready(v, |g| g == fore(&s)) > 0 || age > MUSTER,
                _ => false,
            };
            if go {
                s.next(v.time);
            }
            self.schemes.push(s);
        }
    }

    /// Новые замыслы: по самой свежей вести о каждом человеке, а если вестей нет — по тому, где он обычно ночует.
    fn plot(&mut self, v: &View, k: &Knowledge) {
        let most = if v.skill >= skill::PAIR { 2 } else { 1 };
        if v.skill < skill::RING {
            return;
        }
        let mut news: Vec<(usize, Contact)> = k.fields.iter().enumerate().filter(|(n, _)| !v.taken[*n]).filter_map(|(n, f)| f.seen.map(|s| (n, s))).filter(|s| v.time - s.1.t < SIEGE).collect();
        news.sort_by(|a, b| b.1.t.total_cmp(&a.1.t).then(a.0.cmp(&b.0)));
        self.used.resize(k.fields.len(), f32::NEG_INFINITY);
        for (who, c) in news {
            if self.schemes.len() >= most || self.schemes.iter().any(|s| s.who == who) {
                continue;
            }
            let house = k.site_at(c.at);
            let roof = k.habits.lair() == Some(Lair::Roof);
            let new = |ploy, site, dir| Scheme { ploy, who, site, at: c.at, dir, step: 0, since: v.time, born: v.time, told: false };
            let can = |o: &[(Ploy, f32)]| -> Vec<(Ploy, f32)> { o.iter().copied().filter(|o| o.0.from() <= v.skill).collect() };
            if let Some(h) = house.filter(|&h| k.searched[h].is_none_or(|t| t < c.t)) {
                let slips = k.habits.slips > 0;
                let big = k.sites[h].size > 4.0;
                let fits = can(&[
                    (Ploy::Storm, if roof { 0.7 } else { 1.0 }),
                    // Кто ходит из дома в дом, того не переждать; кто сидит на крыше, спустится сам.
                    (Ploy::Hold, if slips { 0.6 } else if roof { 1.5 } else { 1.0 }),
                    (Ploy::Trap, if self.bad.contains(&Goal::Trap(h)) { 0.0 } else if big { 0.6 } else { 1.0 }),
                ]);
                if let Some(p) = self.record.choose(self.seed, self.temper, &fits) {
                    self.schemes.push(new(p, Some(h), [0.0; 2]));
                }
                continue;
            }
            // Погоня ещё идёт или по этой вести уже ходили.
            if c.now || self.used[who] >= c.t || house.is_none() && v.time - c.t < 20.0 {
                continue;
            }
            let drive = heading(v, k, who, &c);
            let fits = can(&[(Ploy::Drive, if drive.is_some() { 1.0 } else { 0.0 }), (Ploy::Fake, if house.is_some() { 1.0 } else { 0.0 })]);
            let first = self.record.choose(self.seed, self.temper, &fits);
            let both = first.is_some() && most > 1 && house.is_some() && drive.is_some() && self.schemes.is_empty();
            for p in [Ploy::Drive, Ploy::Fake].into_iter().filter(|p| both || first == Some(*p)) {
                self.used[who] = c.t;
                self.schemes.push(match (p, &drive) {
                    (Ploy::Drive, Some((dir, site))) => new(p, *site, *dir),
                    _ => new(Ploy::Fake, house, [0.0; 2]),
                });
            }
        }
        // Темно или льёт, а человека давно не видели: пора к нему домой.
        let quiet = k.fields.iter().zip(&v.taken).filter(|(_, t)| !**t).all(|(f, _)| f.seen.is_none_or(|s| v.time - s.t > WARM));
        if v.skill < skill::RECALL || !quiet || !self.schemes.is_empty() || v.sun > 0.3 && v.murk < 0.5 || self.raid.is_some_and(|t| v.time - t < RAID) {
            return;
        }
        let who = (0..k.fields.len()).find(|&n| !v.taken[n]);
        if let (Some(who), Some(h)) = (who, k.habits.den(v.time)) {
            self.raid = Some(v.time);
            self.schemes.push(Scheme { ploy: Ploy::Den, who, site: Some(h), at: cell(k.sites[h].mid()), dir: [0.0; 2], step: 0, since: v.time, born: v.time, told: false });
        }
    }

    /// Дома, которые загонщикам осталось обыскать, от ближних к дальним.
    fn belt(&self, s: &Scheme, k: &Knowledge) -> Vec<usize> {
        let mut all: Vec<(f32, usize)> = k
            .sites
            .iter()
            .enumerate()
            .filter(|(i, _)| Some(*i) != s.site && k.searched[*i].is_none_or(|t| t < s.born) && !self.bad.contains(&Goal::Site(*i)))
            .map(|(i, h)| (along(s.at, s.dir, h.mid()), i))
            .filter(|(p, _)| (-25.0..AHEAD - 10.0).contains(&p[0]) && p[1].abs() < BELT)
            .map(|(p, i)| (p[0], i))
            .collect();
        all.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        all.into_iter().map(|a| a.1).collect()
    }

    /// Дела замыслов.
    fn scheme(&self, v: &View, k: &Knowledge, why: &mut Vec<String>) -> Vec<Need> {
        let mut needs = vec![];
        let need = |goal, value, want, far, hold| Need { goal, value, want, far, hold };
        for s in &self.schemes {
            why.push(match (s.site, s.siege()) {
                (Some(h), true) => format!("{}, шаг {}: здание {}", s.ploy.name(), s.step + 1, h + 1),
                _ if s.ploy == Ploy::Drive => format!("{} {}, шаг {}", s.ploy.name(), wind(s.dir), s.step + 1),
                _ => s.ploy.name().into(),
            });
            if let Some(h) = s.site.filter(|_| s.siege()) {
                let wide = usize::from(k.sites[h].r.w().max(k.sites[h].r.d()) > 45);
                let more = usize::from(v.skill >= skill::TRICK);
                let storm = need(Goal::Site(h), STORM, 1 + more, 220.0, 240.0);
                let ring = need(Goal::Ring(h), RING, 1 + wide, 220.0, 180.0);
                match (s.ploy, s.step) {
                    (Ploy::Hold, 0 | 1) => needs.push(Need { want: 1 + wide + more, ..ring }),
                    (Ploy::Trap, n) => {
                        needs.push(need(Goal::Trap(h), RING, 1 + wide, 220.0, 240.0));
                        needs.extend((n > 0).then_some(storm));
                    }
                    // Сходятся с разных сторон и ждут за соседними домами: рано подойти — спугнуть.
                    (Ploy::Den, 0) => needs.extend(WINDS.iter().map(|(d, _)| need(Goal::Lurk(ahead(cell(k.sites[h].mid()), *d, 50.0)), GATE + 2.0, 1, 450.0, 240.0))),
                    (Ploy::Den, 1) => needs.push(Need { want: 2 + wide, ..ring }),
                    (Ploy::Den, _) => needs.extend([Need { want: 2 + wide, ..ring }, Need { want: 2, ..storm }]),
                    _ => needs.extend([ring, storm]),
                }
                // Через подвал или по крышам он уйдёт в соседний дом, пока ломают дверь этого.
                let next = if k.habits.slips > 0 { 3 } else { usize::from(v.skill >= skill::DRIVE) + usize::from(v.skill >= skill::RECALL) };
                needs.extend(k.links[h].iter().take(next).map(|&(n, _)| need(Goal::Ring(n), NEARBY, 1, 160.0, 90.0)));
            } else if let (Ploy::Fake, Some(h)) = (s.ploy, s.site) {
                // Стаи расходятся на виду, а одна остаётся и молчит.
                needs.push(need(Goal::Ambush(h), NEARBY + 2.0, 1, 90.0, AWAY + 30.0));
                needs.extend(WINDS.iter().step_by(1 + usize::from(k.sites[h].r.w() % 2 == 0)).take(2).map(|(d, _)| need(Goal::Patrol(ahead(s.at, *d, 90.0)), NEARBY, 1, 120.0, AWAY)));
            } else {
                needs.push(need(fore(s), NEARBY + 3.0, 1 + usize::from(v.skill >= skill::RECALL), 260.0, 300.0));
                if s.step > 0 {
                    needs.extend(self.belt(s, k).into_iter().take(2 + usize::from(v.skill >= skill::PAIR)).map(|i| need(Goal::Site(i), NEARBY + 1.0, 1, 200.0, 240.0)));
                }
            }
        }
        needs
    }

    /// Дела вокруг людей, которых недавно видели, помимо замыслов.
    fn pursuit(&self, v: &View, k: &Knowledge, why: &mut Vec<String>) -> Vec<Need> {
        let mut needs = vec![];
        let from = |s: u32| usize::from(v.skill >= s);
        for (n, f) in k.fields.iter().enumerate() {
            let Some(s) = f.seen.filter(|s| !v.taken[n] && v.time - s.t < SIEGE) else { continue };
            let (at, age) = (mid(s.at), v.time - s.t);
            if v.time < self.calm && age > HOT {
                continue;
            }
            let who = if k.fields.len() > 1 { format!("человек {}", n + 1) } else { "человек".into() };
            why.push(if s.now { format!("видим: {who} — {}", spot(v.c, s.at)) } else { format!("{who} пропал {} с назад: {}, ищем рядом", age as i32, spot(v.c, s.at)) });
            let shut = k.site_at(s.at).filter(|&h| k.searched[h].is_none_or(|t| t < s.t));
            if age >= HOT && shut.is_none() {
                continue;
            }
            let mine = self.schemes.iter().find(|s| s.who == n).map(|s| s.ploy);
            match shut {
                // Домом занят замысел.
                Some(h) if self.schemes.iter().any(|s| s.siege() && s.site == Some(h)) => {}
                Some(h) => {
                    needs.push(Need { goal: Goal::Ring(h), value: RING, want: from(skill::RING), far: 220.0, hold: 120.0 });
                    needs.push(Need { goal: Goal::Site(h), value: STORM, want: 1, far: 220.0, hold: 240.0 });
                }
                // Пока не умеет думать наперёд, идёт туда, где видел.
                None if age < 30.0 && v.skill < skill::DRIVE => needs.push(Need { goal: Goal::Meet([s.at[0], G + 1, s.at[2]]), value: MEET, want: 1, far: 160.0, hold: 45.0 }),
                None if age < 30.0 => {
                    // Наперерез: туда, где он будет, если не свернёт.
                    let go = |i: usize, m: i32| (at[i * 2] + s.dir[i] * 6.0).clamp(8.0, (m - 9) as f32) as i32;
                    needs.push(Need { goal: Goal::Meet([go(0, NX), G + 1, go(1, NZ)]), value: MEET, want: 1, far: 160.0, hold: 45.0 });
                    // Клещи: ещё две стаи отрезают боковые улицы, пока погоня идёт сзади.
                    let l = math::hypot(s.dir[0], s.dir[1]);
                    if v.skill >= skill::TRICK && l > 0.4 {
                        for w in [-JAWS, JAWS] {
                            let p = |i: usize, m: i32| (at[i * 2] + s.dir[i] * 3.0 + [-s.dir[1], s.dir[0]][i] / l * w).clamp(8.0, (m - 9) as f32) as i32;
                            needs.push(Need { goal: Goal::Meet([p(0, NX), G + 1, p(1, NZ)]), value: NEARBY, want: 1, far: 130.0, hold: 45.0 });
                        }
                    }
                }
                None => {}
            }
            // Делают вид, что ушли: рядом никто не ищет.
            if mine == Some(Ploy::Fake) {
                continue;
            }
            // Дом обыскан, а его там нет: он в соседних. Облава и так идёт по ним.
            if let Some(h) = k.site_at(s.at).filter(|&h| !s.now && mine != Some(Ploy::Drive) && k.searched[h].is_some_and(|t| t > s.t)) {
                needs.extend(k.next_door(h, s.t, 45.0).into_iter().take(1 + from(skill::DRIVE)).map(|i| Need { goal: Goal::Site(i), value: NEARBY, want: 1, far: 220.0, hold: 240.0 }));
            }
            if !s.now && mine != Some(Ploy::Drive) {
                // Куда он вероятнее всего спрятался.
                for (i, _) in top(&f.inn, 1 + from(skill::RING) + from(skill::TRICK) + from(skill::PAIR)).into_iter().filter(|&(i, p)| p > 0.03 && k.sites[i].gap(at) < 200.0) {
                    needs.push(Need { goal: Goal::Site(i), value: NEARBY, want: 1, far: 260.0, hold: 240.0 });
                }
            }
            // Река держит его на этом берегу, если закрыть мосты.
            let mut gates: Vec<(f32, usize)> = v.c.bridges.iter().enumerate().map(|(i, b)| (flat(at, mid(*b)), i)).filter(|b| b.0 < 320.0).collect();
            gates.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            for (_, i) in gates.into_iter().take(2 * from(skill::DRIVE)) {
                needs.push(Need { goal: Goal::Bridge(i), value: GATE, want: 1, far: 320.0, hold: HOT });
            }
        }
        if let Some(h) = k.heard.filter(|h| v.time - h.t < HOT) {
            if k.searched[h.site].is_none_or(|t| t < h.t) {
                if k.habits.fooled(v.skill) {
                    // Приманка: дом проверит одна стая и только если стоит рядом, остальные ждут того, кто бросил, у соседних домов.
                    why.push(format!("шумят {}-й раз впустую: {}, ждём вокруг", k.habits.empty + 1, spot(v.c, h.at)));
                    needs.push(Need { goal: Goal::Site(h.site), value: SEARCH, want: 1, far: 60.0, hold: 180.0 });
                    needs.extend(k.next_door(h.site, h.t, 60.0).into_iter().take(2).map(|i| Need { goal: Goal::Ambush(i), value: HEARD, want: 1, far: 160.0, hold: 120.0 }));
                    return needs;
                }
                why.push(format!("шумели: {}", spot(v.c, h.at)));
                needs.push(Need { goal: Goal::Ring(h.site), value: HEARD, want: from(skill::RING), far: 160.0, hold: 90.0 });
                needs.push(Need { goal: Goal::Site(h.site), value: HEARD, want: 1, far: 160.0, hold: 180.0 });
            } else if v.time - h.t < 90.0 {
                needs.extend(k.next_door(h.site, h.t, 30.0).into_iter().take(2 * from(skill::RING)).map(|i| Need { goal: Goal::Site(i), value: SEARCH, want: 1, far: 160.0, hold: 180.0 }));
            }
        }
        needs
    }

    /// Свежий след или найденный труп: проверить дом рядом, а потом и соседний.
    fn clues(&self, v: &View, k: &Knowledge, why: &mut Vec<String>) -> Vec<Need> {
        let hot = k.fields.iter().filter_map(|f| f.seen).any(|s| v.time - s.t < HOT);
        if v.skill < skill::RING || hot || v.time < self.calm {
            return vec![];
        }
        let Some(m) = k.marks.iter().rev().take_while(|m| v.time - m.t < FRESH).find(|m| m.what != crate::know::NOISE) else { return vec![] };
        let at = mid(m.at);
        let house = k.site_at(m.at).or_else(|| (0..k.sites.len()).map(|i| (k.sites[i].gap(at), i)).filter(|s| s.0 < 20.0).min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1))).map(|s| s.1));
        let Some(h) = house else { return vec![] };
        why.push(format!("нашли {}: {}, проверяем", m.what, spot(v.c, m.at)));
        let next = k.next_door(h, m.t, 40.0).into_iter().take(usize::from(v.skill >= skill::DRIVE));
        std::iter::once(h).filter(|&h| k.searched[h].is_none_or(|t| t < m.t)).chain(next).map(|i| Need { goal: Goal::Site(i), value: HEARD - 5.0, want: 1, far: 160.0, hold: 180.0 }).collect()
    }

    /// Постоянные дела: мосты, машина и засады там, куда человека приведут голод, жажда, раны и привычка.
    fn standing(&self, v: &View, k: &Knowledge, why: &mut Vec<String>) -> Vec<Need> {
        let mut needs: Vec<Need> = (0..v.c.bridges.len()).map(|i| Need { goal: Goal::Bridge(i), value: BRIDGE, want: 1, far: 400.0, hold: 240.0 }).collect();
        if repaired(v, k) {
            why.push("он чинит машину и вернётся к ней: ждём там".into());
            needs.push(Need { goal: Goal::Car, value: CAR, want: 1 + (v.share > 0.5) as usize, far: 500.0, hold: 300.0 });
        }
        if let Some(c) = k.habits.path(v.time).filter(|_| v.skill >= skill::RECALL) {
            why.push(format!("он часто ходит мимо точки {},{}: ждём там", c[0], c[2]));
            needs.push(Need { goal: Goal::Lurk([c[0], G + 1, c[2]]), value: AMBUSH + 5.0, want: 1, far: 400.0, hold: 240.0 });
        }
        let free = |n: &usize| !v.taken[*n];
        // Где недавно ждали зря, туда пока не возвращаются.
        let warm = |i: usize| if self.cold.iter().any(|c| c.0 == i) { 0.15 } else { 1.0 };
        let pull: Vec<f32> = k.sites.iter().enumerate().map(|(i, s)| if s.lure < 2.0 { 0.0 } else { warm(i) * s.lure * k.habits.taste(s.kind) * (0..k.fields.len()).filter(free).map(|n| 0.002 + k.within(&k.fields[n], s.mid(), 150.0)).sum::<f32>() }).collect();
        // Засад не больше трети послушных стай: остальные ищут.
        let most = (2 + v.skill as usize).min(6);
        for (i, _) in top(&pull, most).into_iter().filter(|t| t.1 > 0.0) {
            needs.push(Need { goal: Goal::Ambush(i), value: AMBUSH, want: 1, far: 400.0, hold: 240.0 });
        }
        needs
    }

    /// Поставить на дело ближайшие стаи, которых можно взять.
    fn assign(&mut self, v: &View, k: &Knowledge, packs: &[Pack], fit: &[[f32; 3]], n: &Need, out: &mut Vec<Order>) {
        let at = target(v, k, n.goal);
        // Кто уже занят этим делом: перехват считается тем же, если точка сдвинулась недалеко.
        let same = |g: Goal| match (g, n.goal) {
            (Goal::Meet(a), Goal::Meet(b)) | (Goal::Lurk(a), Goal::Lurk(b)) | (Goal::Patrol(a), Goal::Patrol(b)) => flat(mid(a), mid(b)) < 30.0,
            (a, b) => a == b,
        };
        // Подходящая стая успеет и с более дальнего места: тяжёлые ломают двери, свежие бегут наперерез, слепые и зоркие сторожат.
        let role = match n.goal {
            Goal::Site(_) => Some(0),
            Goal::Meet(_) => Some(1),
            Goal::Ambush(_) | Goal::Lurk(_) | Goal::Bridge(_) => Some(2),
            _ => None,
        };
        let skilled = |g: usize| role.and_then(|r| fit.get(g).map(|f| 1.0 - 0.4 * f[r])).unwrap_or(1.0);
        let mut have = 0;
        for p in self.plans.iter_mut().flatten().filter(|p| same(p.goal)) {
            have += 1;
            if n.value > p.value {
                p.value = n.value;
                p.until = p.until.max(v.time + n.hold);
            }
        }
        while have < n.want && out.len() < BATCH {
            let best = packs
                .iter()
                .filter(|p| p.n > 2 && p.chase * 3 < p.n)
                .filter(|p| self.plans[p.g].as_ref().is_none_or(|o| o.value + SWITCH <= n.value && v.time - o.since > SETTLE))
                .map(|p| (route(v, p.at, at), p))
                .filter(|p| p.0 < n.far)
                .map(|(way, p)| (way * skilled(p.g), p))
                .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.g.cmp(&b.1.g)));
            let Some((_, p)) = best else { return };
            self.give(v, k, p, n.goal, n.value, n.hold, out);
            have += 1;
        }
    }

    /// Свободные стаи: часть обыскивает самые вероятные здания, остальные сторожат там, где человек может пройти.
    fn sweep(&mut self, v: &View, k: &Knowledge, packs: &[Pack], out: &mut Vec<Order>, why: &mut Vec<String>) {
        let live: Vec<_> = k.fields.iter().enumerate().filter(|(n, _)| !v.taken[*n]).map(|(_, f)| f).collect();
        let fresh = live.iter().any(|f| f.news > 0.0 && v.time - f.news < WARM);
        // Ночью на улице никого не разглядеть, поэтому больше стай идёт по домам.
        // След остыл — улей отступает и даёт человеку выйти самому: иначе после погони негде перевести дух.
        let rest = live.iter().any(|f| f.seen.is_some_and(|s| (HOT..WARM).contains(&(v.time - s.t)) && f.news <= s.t));
        let calm = v.time < self.calm;
        // Чем дольше тишина, тем больше стай ищет: спокойные минуты кончаются.
        let quiet = v.time - live.iter().map(|f| f.news).fold(self.calm, f32::max);
        let eager = 1 + usize::from(fresh) + usize::from(v.sun < 0.3) + usize::from(quiet > BORED) + usize::from(quiet > BORED * 2.0);
        let most = if rest || calm { 0 } else { (packs.len() * eager / 6).max(1) };
        let mut searching = self.plans.iter().flatten().filter(|p| matches!(p.goal, Goal::Site(_))).count();
        let mut inn: Vec<f32> = (0..k.sites.len()).map(|i| live.iter().map(|f| f.inn[i]).sum::<f32>() * k.habits.taste(k.sites[i].kind)).collect();
        // Обысканный недавно дом подождёт.
        for (i, p) in inn.iter_mut().enumerate() {
            if k.searched[i].is_some_and(|t| v.time - t < STALE) {
                *p *= 0.3;
            }
        }
        // Ищут не вразброс, а квартал за кварталом: видно, куда улей придёт следующим.
        if most > 0 {
            let square = |i: usize| square_of(k.sites[i].mid());
            if self.comb.is_none_or(|(_, t)| v.time - t > COMB) {
                let mut sum = vec![0.0f32; 64];
                (0..inn.len()).for_each(|i| sum[square(i)] += inn[i]);
                if let Some((q, _)) = self.comb {
                    sum[q] = 0.0;
                }
                self.comb = top(&sum, 1).first().map(|t| (t.0, v.time));
            }
            if let Some((q, _)) = self.comb {
                (0..inn.len()).filter(|&i| square(i) == q).for_each(|i| inn[i] *= 5.0);
                if why.is_empty() {
                    let c = q as i32;
                    why.push(format!("прочёсываем квадрат {}", crate::brief::square(c % 8 * crate::brief::SQ, c / 8 * crate::brief::SQ)));
                }
            }
        }
        let mut spots = posts(&live);
        // Отходят подальше от места, где упустили.
        if calm {
            why.push("упустили, собираемся".into());
            for s in live.iter().filter_map(|f| f.seen) {
                spots.retain(|p| flat(p.1, mid(s.at)) > AHEAD);
            }
        }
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
            if self.plans[p.g].is_some() || out.len() >= BATCH {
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
        let lured = k.heard.is_some_and(|h| v.time - h.t < 30.0) && k.habits.fooled(v.skill);
        let topic = match last {
            Some(s) if s.now => match k.site_at(s.at) {
                Some(_) => Topic::Inside((s.at[1] - G - 1).div_euclid(FLOOR) + 1),
                None => Topic::Seen,
            },
            _ if lured => Topic::Lure,
            Some(_) if v.time < self.calm => Topic::Calm,
            // Пустой дом они оставляют молча. Сказали, что уходят, — значит, кто-то остался.
            Some(_) => Topic::Lost,
            None if repaired(v, k) => Topic::Car,
            None if v.skill >= skill::RECALL && k.habits.path(v.time).is_some() => Topic::Road,
            None => Topic::Lost,
        };
        // О новом шаге замысла говорят сразу, остальное не чаще, чем раз в BREATH. Пока человека не видно, замысел повторяют: первый раз рядом могло никого не быть.
        let now = last.is_some_and(|c| c.now);
        // Стоят у дверей или делают вид, что ушли: слова о погоне и обыске были бы неправдой.
        let still = self.schemes.iter().any(|s| s.ploy == Ploy::Fake || s.ploy == Ploy::Hold && s.step < 2);
        let said = self.said;
        let ready = |gap: f32| said.is_none_or(|(t, _)| v.time - t >= gap);
        if let Some(s) = self.schemes.iter_mut().find(|s| (!s.told || !now || still) && hint(s, k).is_some()) {
            if !ready(if s.told { BREATH } else { SETTLE }) {
                return String::new();
            }
            s.told = true;
            let all = hint(s, k).unwrap_or_default();
            self.said = Some((v.time, Topic::Plan));
            return all[v.time as usize % all.len()].clone();
        }
        if still || last.is_none() && topic == Topic::Lost || !ready(BREATH) || said.is_some_and(|(_, old)| old == topic) {
            return String::new();
        }
        self.said = Some((v.time, topic));
        let pick = |all: &[&str]| all[v.time as usize % all.len()].to_string();
        match topic {
            // Говорят только то, что делают: перехватывать и обходить улей учится не сразу.
            Topic::Seen if v.skill < skill::DRIVE => pick(&["Мы тебя видим.", "Вот он. Идём к нему.", "Стой там. Мы уже идём."]),
            Topic::Seen if v.skill < skill::TRICK => pick(&["Мы тебя видим. Впереди тоже мы.", "Беги. На соседней улице нас больше."]),
            Topic::Seen => pick(&["Мы тебя видим. Впереди тоже мы.", "Беги. На соседней улице нас больше.", "Вот он. Обходим с двух сторон."]),
            Topic::Lost => pick(&["Он где-то рядом. Проверяем двери.", "Только что был здесь. Далеко не ушёл.", "Ищем в соседних домах."]),
            Topic::Inside(n) if n < 1 => pick(&["Он в подвале. Закрываем выходы.", "Внизу кто-то дышит. Спускаемся."]),
            Topic::Inside(n) => match n {
                1 if v.skill < skill::RING => pick(&["Он внутри. Входим.", "Он на первом этаже."]),
                1 => pick(&["Он внутри. Встаём у дверей.", "Он на первом этаже. Окна тоже держим."]),
                2 => "Он на втором этаже. Поднимаемся.".into(),
                3 => "Он на третьем этаже. Поднимаемся.".into(),
                _ => pick(&["Он наверху. Лестница наша.", "Он высоко забрался. Подождём и внизу."]),
            },
            Topic::Lure => pick(&["Опять бутылка. Мы туда больше не ходим.", "Шумит там, а сам стоит в другом месте."]),
            Topic::Car => pick(&["Мы нашли твою машину. Приходи.", "Капот ещё тёплый от рук. Подождём у машины."]),
            Topic::Calm => pick(&["Потеряли. Собираемся.", "Отойдём и посчитаем своих."]),
            Topic::Road => pick(&["Он всегда ходит этой улицей.", "Здесь он проходил уже трижды. Стоим."]),
            Topic::Plan => String::new(),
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
            Goal::Trap(i) => Order::new(g, Act::Trap, site(i)),
            Goal::Lurk(c) => Order::new(g, Act::Ambush, point(c)),
            Goal::Ambush(i) => Order::new(g, Act::Ambush, site(i)),
            Goal::Bridge(i) => Order::new(g, Act::Guard, format!("M{}", i + 1)),
            Goal::Meet(c) => Order::new(g, Act::Go, point(c)),
            Goal::Patrol(c) => Order::new(g, Act::Guard, point(c)),
            Goal::Car => Order::new(g, Act::Ambush, point(v.prize.unwrap_or(v.c.car))),
            // Их раздаёт `assault`.
            Goal::Muster(_) | Goal::Rush | Goal::Other => return,
        };
        // Время на дорогу не входит в срок дела.
        let way = route(v, p.at, target(v, k, goal)) / PACE;
        self.put(v, goal, order, value, hold + way, out);
    }
    pub(crate) fn put(&mut self, v: &View, goal: Goal, order: Order, value: f32, hold: f32, out: &mut Vec<Order>) {
        let g = order.pack as usize - 1;
        self.mine[g] = Some(order.clone());
        self.plans[g] = Some(Plan { order: order.clone(), goal, value, since: v.time, until: v.time + hold });
        out.push(order);
    }
}

/// Сколько секунд улей приходит в себя после неудачи: чем он умнее, тем короче передышка.
fn rest(skill: u32) -> f32 {
    (220.0 - 25.0 * skill as f32).max(70.0)
}
/// Точка в d клетках отсюда в эту сторону, не за краем карты.
pub(crate) fn ahead(at: Cell, dir: [f32; 2], d: f32) -> Cell {
    let go = |v: i32, k: usize, m: i32| ((v as f32 + dir[k] * d) as i32).clamp(12, m - 13);
    [go(at[0], 0, NX), G + 1, go(at[2], 1, NZ)]
}
/// Насколько точка впереди и насколько сбоку, если идти от at в сторону dir.
fn along(at: Cell, dir: [f32; 2], p: V3) -> [f32; 2] {
    let d = [p[0] - at[0] as f32, p[2] - at[2] as f32];
    [d[0] * dir[0] + d[1] * dir[1], d[1] * dir[0] - d[0] * dir[1]]
}
/// Где ждёт засада облавы.
fn fore(s: &Scheme) -> Goal {
    s.site.map_or(Goal::Lurk(ahead(s.at, s.dir, AHEAD)), Goal::Ambush)
}
pub(crate) fn wind(dir: [f32; 2]) -> &'static str {
    WINDS.iter().find(|w| w.0 == dir).map_or("", |w| w.1)
}
fn square_of(p: V3) -> usize {
    use crate::brief::SQ;
    ((p[2] as i32 / SQ).clamp(0, 7) * 8 + (p[0] as i32 / SQ).clamp(0, 7)) as usize
}

/// Куда гнать: в ту сторону, где он вероятнее всего. Дом на пути, в котором сядет засада; None — дома там нет, ждут на улице.
fn heading(v: &View, k: &Knowledge, who: usize, c: &Contact) -> Option<([f32; 2], Option<usize>)> {
    let f = &k.fields[who];
    let l = math::hypot(c.dir[0], c.dir[1]);
    // Доля вероятности в секторе перед загонщиками.
    let share = |dir: [f32; 2]| -> f32 {
        let inside = |p: V3| {
            let a = along(c.at, dir, p);
            (8.0..AHEAD * 2.0).contains(&a[0]) && a[1].abs() < a[0] + STEP as f32
        };
        let out: f32 = (0..f.out.len()).filter(|&i| f.out[i] > 0.0 && inside(center(i))).map(|i| f.out[i]).sum();
        out + k.sites.iter().zip(&f.inn).filter(|(s, p)| **p > 0.0 && inside(s.mid())).map(|s| s.1).sum::<f32>()
    };
    let best = WINDS
        .iter()
        .filter(|(d, _)| {
            let to = [c.at[0] as f32 + d[0] * AHEAD, c.at[2] as f32 + d[1] * AHEAD];
            // За городом прятаться негде, а на тот берег загонщики пойдут в обход.
            to.iter().all(|p| k.town.contains(&(*p as i32))) && route(v, mid(c.at), [to[0], (G + 1) as f32, to[1]]) < AHEAD * 2.0
        })
        .map(|(d, _)| (share(*d) + if l > 0.4 { 0.3 * (c.dir[0] * d[0] + c.dir[1] * d[1]) / l } else { 0.0 }, *d))
        .reduce(|a, b| if b.0 > a.0 { b } else { a })?
        .1;
    let to = mid(ahead(c.at, best, AHEAD));
    let site = (0..k.sites.len()).map(|i| (k.sites[i].gap(to), i)).filter(|s| s.0 < 25.0).min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1))).map(|s| s.1);
    Some((best, site))
}

/// Какая доля каждой стаи годится в дело: ломать, догонять, сторожить.
pub(crate) fn kinds(v: &View) -> Vec<[f32; 3]> {
    use horde::Breed;
    let mut all = vec![[0.0f32; 4]; v.horde.groups.len()];
    for b in v.horde.bodies.iter().filter(|b| b.alive()) {
        let a = &mut all[b.group];
        a[3] += 1.0;
        match b.breed {
            Breed::Heavy | Breed::Soldier => a[0] += 1.0,
            Breed::Fresh => a[1] += 1.0,
            Breed::Blind | Breed::Sharp => a[2] += 1.0,
            _ => {}
        }
    }
    all.into_iter().map(|a| [a[0], a[1], a[2]].map(|n| n / a[3].max(1.0))).collect()
}

/// Что говорят об этом шаге замысла. По словам его можно разгадать, а значит, и обойти. None — молчат.
fn hint(s: &Scheme, k: &Knowledge) -> Option<Vec<String>> {
    let say = |v: &[&str]| Some(v.iter().map(|s| s.to_string()).collect());
    match (s.ploy, s.step) {
        (Ploy::Storm, 0) => say(&["Выходы держим. Входим.", "Не ждём остальных. Входим сейчас."]),
        (Ploy::Hold, 1) => say(&["Мы у каждой двери. Внутрь не пойдём, выйдешь сам.", "Стоим тихо. Вода у него кончится раньше."]),
        (Ploy::Hold, 2) => say(&["Не вышел. Тогда войдём.", "Хватит стоять. Идём по этажам."]),
        (Ploy::Trap, 1) => say(&["Одну дверь не трогаем. Пусть идёт к ней.", "Там, где нас не видно, мы тоже есть."]),
        (Ploy::Fake, 0) => say(&["Здесь пусто. Уходим.", "Никого. Идём дальше."]),
        (Ploy::Drive, 1) => {
            let to = wind(s.dir);
            Some(vec![format!("Гоним его {to}. Там уже ждут."), format!("Идём {to}, дом за домом.")])
        }
        (Ploy::Den, 1) => say(&["Он тут ночует. Подходим.", "Мы знаем эту дверь. Он всегда за ней спит."]),
        (Ploy::Den, 2) if k.habits.slips > 0 => say(&["Соседний дом тоже закрыт. Входим."]),
        _ => None,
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
        Goal::Site(i) | Goal::Ring(i) | Goal::Trap(i) | Goal::Ambush(i) => k.sites[i].mid(),
        Goal::Bridge(i) => mid(v.c.bridges[i]),
        Goal::Car => mid(v.prize.unwrap_or(v.c.car)),
        Goal::Meet(c) | Goal::Lurk(c) | Goal::Patrol(c) => mid(c),
        // У чужого приказа место знает только он сам, путь к нему не нужен.
        Goal::Muster(_) | Goal::Rush | Goal::Other => [0.0; 3],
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
