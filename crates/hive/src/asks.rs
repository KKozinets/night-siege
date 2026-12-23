//! Вопросы модели: здания квадрата, что известно о здании, дорога (U-09).
//!
//! Отвечает снимок: карта знаний в ту секунду, когда ушло донесение, и план города, каким он был до партии.
//! Самой игры здесь нет, поэтому и настоящему месту человека взяться неоткуда (U-02). По той же причине выходы и дороги
//! берутся из нетронутого города: заколоченная дверь или выбитое окно выдали бы дом, который тела ещё не видели.
use crate::brief::{house, square};
use crate::know::{Contact, Heard, Knowledge, Mark, RUN, flat};
use crate::link::{Limit, Usage};
use crate::orders::{latin, target, ways, yard};
use crate::view::{Pack, View};
use citygen::{City, Rect};
use serde_json::{Value, json};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};
use world::*;

/// Вопросов за один круг. На лишние приходит отказ.
const AT_ONCE: usize = 4;
/// Кругов вопросов на одно донесение: каждый стоит секунд, а приказы устаревают.
pub(crate) const CALM: u32 = 2;
pub(crate) const HURRY: u32 = 1;
/// Больше зданий квадрата не называем.
const HOUSES: usize = 40;
/// Стаи не дальше стольких клеток от здания считаются стоящими рядом.
const CLOSE: f32 = 60.0;

/// Что можно спросить: имя, пояснение, схема параметров. Постоянно всю партию, поэтому лежит в кэше вместе с брифом.
pub fn tools() -> [(&'static str, &'static str, Value); 3] {
    let args = |fields: Value| {
        let names: Vec<String> = fields.as_object().map(|f| f.keys().cloned().collect()).unwrap_or_default();
        json!({ "type": "object", "properties": fields, "required": names, "additionalProperties": false })
    };
    let text = |d: &str| json!({ "type": "string", "description": d });
    [
        (
            "houses",
            "Все здания квадрата: номер, название, этажи, вероятность, что человек там, и когда обыскивали. Спрашивай, если стаю надо послать в квадрат, а его зданий нет в донесении. Каждый круг вопросов стоит нескольких секунд, поэтому спрашивай, только когда без ответа не выбрать приказ, и всё нужное сразу.",
            args(json!({ "square": text("Квадрат, например C4") })),
        ),
        (
            "house",
            "Что улей знает об одном здании: вероятность, обыск, кого и что там видели и слышали, выходы по плану города, проходы в соседние дома, стаи рядом. Спрашивай перед осадой дома, выходов которого нет в донесении.",
            args(json!({ "number": { "type": "integer", "description": "Номер здания" } })),
        ),
        (
            "route",
            "Дорога тел по улицам: сколько идти, через какие мосты и квадраты, и за сколько её пробежит человек. Спрашивай, чтобы выбрать, какая стая успеет раньше.",
            args(json!({ "from": text("Откуда: стая P3, здание 12, квадрат C4, мост M2 или точка 130,210"), "to": text("Куда, так же") })),
        ),
    ]
}

/// План города до партии. Улицы и выходы считаются один раз, пока модель думает над первым донесением, в стороне от игры.
pub(crate) struct Town {
    seed: u64,
    size: citygen::Size,
    houses: Vec<House>,
    bridges: Vec<Cell>,
    /// Клеток в секунду: стая в дороге и в погоне.
    pace: [f32; 2],
    plan: OnceLock<Streets>,
}
struct House {
    /// Номер, название, квадрат и этажи, как в донесении.
    line: String,
    r: Rect,
    district: &'static str,
    links: Vec<String>,
    /// Высота улицы у дома.
    level: i32,
}
impl Town {
    pub fn new(seed: u64, v: &View, k: &Knowledge, pace: [f32; 2]) -> Self {
        let houses = v.c.places.iter().enumerate().map(|(i, p)| House {
            line: house(v.c, i),
            r: p.r,
            district: v.c.district((p.r.x0 + p.r.x1) / 2, (p.r.z0 + p.r.z1) / 2),
            links: k.links[i].iter().map(|(n, c)| format!("здание {} ({})", n + 1, if c[1] < v.c.w.level(c[0], c[2]) { "подвал" } else { "верхом" })).collect(),
            level: v.c.w.level(p.r.x0, p.r.z0),
        });
        Town { seed, size: v.c.size, houses: houses.collect(), bridges: v.c.bridges.clone(), pace, plan: OnceLock::new() }
    }
    fn plan(&self) -> &Streets {
        self.plan.get_or_init(|| Streets::new(&City::shared(self.seed, self.size)))
    }
}

/// Улицы одним слоем: у каждого столбца города, в какие четыре стороны из него есть шаг.
struct Streets {
    open: Vec<u8>,
    /// Выходы каждого здания словами.
    exits: Vec<String>,
}
const SIDES: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
fn column(x: i32, z: i32) -> usize {
    (z * NX + x) as usize
}
impl Streets {
    fn new(c: &City) -> Self {
        let nav = Nav::new(&c.w);
        let at = |n: u32| column(nav.cells[n as usize][0], nav.cells[n as usize][2]);
        let street = |n: u32| {
            let [x, y, z] = nav.cells[n as usize];
            (-1..=5).contains(&(y - c.w.level(x, z))) && yard(&c.w, [x, y, z])
        };
        let mut node = vec![NONE; (NX * NZ) as usize];
        let mut q: Vec<u32> = c.bridges.iter().filter_map(|b| nav.snap(*b)).filter(|&n| street(n)).collect();
        q.iter().for_each(|&n| node[at(n)] = n);
        let mut k = 0;
        while let Some(&n) = q.get(k) {
            k += 1;
            for &m in nav.near[n as usize][..4].iter().filter(|m| **m != NONE) {
                if node[at(m)] == NONE && street(m) {
                    node[at(m)] = m;
                    q.push(m);
                }
            }
        }
        let mut open = vec![0; node.len()];
        for n in q {
            for (d, &m) in nav.near[n as usize][..4].iter().enumerate() {
                if m != NONE && node[at(m)] == m {
                    open[at(n)] |= 1 << d;
                }
            }
        }
        let exits = c.places.iter().map(|p| ways(c, &nav, p.r).iter().take(10).map(|e| format!("{} {},{}", e.what, e.at[0], e.at[2])).collect::<Vec<_>>().join("; ")).collect();
        Streets { open, exits }
    }

    /// Столбцы улицы у места: вплотную к стенам здания или ближайшие к точке.
    fn beside(&self, r: Rect) -> Vec<usize> {
        for gap in 1..30 {
            let (x0, z0, x1, z1) = ((r.x0 - gap).max(0), (r.z0 - gap).max(0), (r.x1 + gap).min(NX - 1), (r.z1 + gap).min(NZ - 1));
            let rim = (x0..=x1).flat_map(|x| [(x, z0), (x, z1)]).chain((z0..=z1).flat_map(|z| [(x0, z), (x1, z)]));
            let all: Vec<usize> = rim.map(|(x, z)| column(x, z)).filter(|&k| self.open[k] != 0).collect();
            if !all.is_empty() {
                return all;
            }
        }
        vec![]
    }

    /// Кратчайшая дорога, от конца к началу. Обе стороны — столбцы рядом с местом.
    fn path(&self, from: &[usize], to: &[usize]) -> Option<Vec<usize>> {
        const START: u8 = 4;
        const NEW: u8 = 5;
        let mut came = vec![NEW; self.open.len()];
        let mut goal = vec![false; self.open.len()];
        to.iter().for_each(|&k| goal[k] = true);
        from.iter().for_each(|&k| came[k] = START);
        let (mut q, mut i) = (from.to_vec(), 0);
        while let Some(&k) = q.get(i) {
            i += 1;
            if goal[k] {
                let (mut k, mut out) = (k, vec![k]);
                while came[k] != START {
                    let (x, z) = SIDES[came[k] as usize];
                    k = (k as i32 - x - z * NX) as usize;
                    out.push(k);
                }
                return Some(out);
            }
            for (d, (x, z)) in SIDES.iter().enumerate().filter(|(d, _)| self.open[k] & 1 << d != 0) {
                let n = (k as i32 + x + z * NX) as usize;
                if came[n] == NEW {
                    came[n] = d as u8;
                    q.push(n);
                }
            }
        }
        None
    }
}

/// Что улей знал в ту секунду, когда ушло донесение.
struct Known {
    time: f32,
    /// По людям на свободе: номер в донесении (пусто, если человек один), вероятности зданий и последняя встреча.
    people: Vec<(String, Vec<f32>, Option<Contact>)>,
    searched: Vec<Option<f32>>,
    marks: Vec<Mark>,
    heard: Option<Heard>,
    /// Стая, её дело и здание, куда она послана.
    packs: Vec<(Pack, &'static str, Option<usize>)>,
}

/// Стол справок на одно донесение: ответы и сколько ещё можно спрашивать.
pub struct Desk {
    town: Arc<Town>,
    known: Known,
    /// Кругов вопросов.
    pub rounds: u32,
    /// Сколько осталось тратить в этой партии.
    pub left: Limit,
}
impl Desk {
    pub(crate) fn new(town: Arc<Town>, v: &View, k: &Knowledge, rounds: u32, left: Limit) -> Self {
        let many = v.taken.len() > 1;
        let free = k.fields.iter().enumerate().filter(|(n, _)| !v.taken[*n]);
        let known = Known {
            time: v.time,
            people: free.map(|(n, f)| (if many { format!(" {}", n + 1) } else { String::new() }, f.inn.clone(), f.seen)).collect(),
            searched: k.searched.clone(),
            marks: k.marks.clone(),
            heard: k.heard,
            packs: v.packs().into_iter().map(|p| (p, v.horde.groups[p.g].task.name(), v.horde.groups[p.g].place)).collect(),
        };
        Desk { town, known, rounds, left }
    }

    /// Ответ на вопрос модели или почему его нет: и то и другое она прочтёт.
    pub fn answer(&self, tool: &str, args: &Value) -> Result<String, String> {
        match tool {
            "houses" => self.houses(&word(args, "square")),
            "house" => self.house(&word(args, "number")),
            "route" => self.route(&word(args, "from"), &word(args, "to")),
            _ => Err(format!("такого вопроса нет: {tool}")),
        }
    }

    fn ago(&self, t: f32) -> i32 {
        (self.known.time - t).max(0.0) as i32
    }
    /// Вероятность по каждому человеку.
    fn odds(&self, i: usize) -> String {
        self.known.people.iter().map(|(who, inn, _)| if who.is_empty() { format!("{:.1}%", inn[i] * 100.0) } else { format!("человек{who} {:.1}%", inn[i] * 100.0) }).collect::<Vec<_>>().join(", ")
    }

    fn houses(&self, q: &str) -> Result<String, String> {
        let (name, at, _) = target(q, &self.town.bridges, |_| None).map_err(|_| format!("квадрат «{q}» не понят, нужен вид C4"))?;
        if !name.starts_with("квадрат") {
            return Err(format!("квадрат «{q}» не понят, нужен вид C4"));
        }
        let q = square(at[0], at[2]);
        let best = |i: usize| self.known.people.iter().map(|p| p.1[i]).fold(0.0, f32::max);
        let mut all: Vec<(f32, usize)> = self.town.houses.iter().enumerate().filter(|(_, h)| square((h.r.x0 + h.r.x1) / 2, (h.r.z0 + h.r.z1) / 2) == q).map(|(i, _)| (best(i), i)).collect();
        if all.is_empty() {
            return Ok(format!("В квадрате {q} зданий нет."));
        }
        all.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let mut s = format!("Квадрат {q}, зданий {}, вероятные первыми:", all.len());
        for &(_, i) in all.iter().take(HOUSES) {
            s += &format!("\n{}: {}", self.town.houses[i].line, self.odds(i));
            if let Some(t) = self.known.searched[i] {
                s += &format!(", обыскано {} с назад", self.ago(t));
            }
        }
        if all.len() > HOUSES {
            s += &format!("\nИ ещё {}, где он менее вероятен.", all.len() - HOUSES);
        }
        Ok(s)
    }

    fn house(&self, n: &str) -> Result<String, String> {
        let i = n.parse::<usize>().ok().and_then(|n| n.checked_sub(1)).filter(|&i| i < self.town.houses.len()).ok_or(format!("здания «{n}» нет, номера от 1 до {}", self.town.houses.len()))?;
        let (h, k) = (&self.town.houses[i], &self.known);
        let inside = |c: Cell| h.r.has(c[0], c[2]);
        let floor = |c: Cell| (c[1] - h.level - 1).div_euclid(FLOOR) + 1;
        let mut s = format!("Здание {}, {}, середина {},{}, стены {} на {} кл.", h.line, h.district, (h.r.x0 + h.r.x1) / 2, (h.r.z0 + h.r.z1) / 2, h.r.w(), h.r.d());
        s += &format!("\nВероятность, что человек здесь: {}.", self.odds(i));
        s += &k.searched[i].map_or("\nЕщё не обыскивали.".into(), |t| format!("\nОбыскали {} с назад, было пусто.", self.ago(t)));
        for (who, _, c) in &k.people {
            if let Some(c) = c.filter(|c| inside(c.at)) {
                s += &if c.now { format!("\nВидим здесь человека{who} сейчас, этаж {}.", floor(c.at)) } else { format!("\nВидели здесь человека{who} {} с назад, этаж {}.", self.ago(c.t), floor(c.at)) };
            }
        }
        if let Some(t) = k.heard.filter(|t| t.site == i) {
            s += &format!("\nОтсюда шумели {} с назад, этаж {}.", self.ago(t.t), floor(t.at));
        }
        // Шум уже назван, остались следы и трупы.
        for m in k.marks.iter().rev().filter(|m| inside(m.at) && m.what != "шум").take(4) {
            s += &format!("\n{} с назад: {}, этаж {}.", self.ago(m.t), m.what, floor(m.at));
        }
        let exits = &self.town.plan().exits[i];
        s += &if exits.is_empty() { "\nВыходов на улицу по плану нет.".into() } else { format!("\nВыходы по плану города: {exits}.") };
        if !h.links.is_empty() {
            s += &format!("\nНе выходя на улицу можно попасть в: {}.", h.links.join("; "));
        }
        let gap = |p: V3| flat(p, [(p[0]).clamp(h.r.x0 as f32, h.r.x1 as f32), p[1], (p[2]).clamp(h.r.z0 as f32, h.r.z1 as f32)]);
        let mut near: Vec<_> = k.packs.iter().map(|p| (gap(p.0.at), p)).filter(|(d, p)| *d < CLOSE || p.2 == Some(i)).collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.0.g.cmp(&b.1.0.g)));
        let near: Vec<String> = near.iter().take(6).map(|(d, (p, task, to))| format!("{} ({} тел, до стен {} кл.{})", p.g + 1, p.n, *d as i32, if *to == Some(i) { format!(", приказ: {task} здесь") } else { String::new() })).collect();
        s += &if near.is_empty() { "\nСтай рядом нет.".into() } else { format!("\nСтаи рядом: {}.", near.join("; ")) };
        Ok(s)
    }

    /// Место дороги: как назвать и у каких стен или вокруг какой точки искать улицу.
    fn end(&self, at: &str) -> Result<(String, Rect), String> {
        let name = latin(at);
        let point = |c: Cell| Rect::new(c[0], c[2], c[0], c[2]);
        if let Some(n) = name.strip_prefix('P') {
            let p = n.trim().parse::<usize>().ok().and_then(|n| self.known.packs.iter().find(|p| p.0.g + 1 == n)).ok_or(format!("стаи «{at}» нет"))?;
            return Ok((format!("стая {}", p.0.g + 1), point(cell(p.0.at))));
        }
        let (name, c, house) = target(at, &self.town.bridges, |n| self.town.houses.get(n).map(|h| h.r))?;
        Ok((name, house.map_or(point(c), |h| self.town.houses[h].r)))
    }

    fn route(&self, from: &str, to: &str) -> Result<String, String> {
        let ((a, ra), (b, rb)) = (self.end(from)?, self.end(to)?);
        let plan = self.town.plan();
        let mut path = plan.path(&plan.beside(ra), &plan.beside(rb)).ok_or(format!("{a} — {b}: по улицам туда не дойти"))?;
        path.reverse();
        let (mut squares, mut over): (Vec<String>, Vec<String>) = (vec![], vec![]);
        for k in &path {
            let (x, z) = (*k as i32 % NX, *k as i32 / NX);
            let q = square(x, z);
            if squares.last() != Some(&q) {
                squares.push(q);
            }
            for (i, m) in self.town.bridges.iter().enumerate() {
                let name = format!("M{}", i + 1);
                if (m[0] - x).abs() + (m[2] - z).abs() <= 6 && !over.contains(&name) {
                    over.push(name);
                }
            }
        }
        let steps = path.len() as f32 - 1.0;
        let secs = |v: f32| (steps / v).ceil() as i32;
        let bridge = if over.is_empty() { "мостов на пути нет".into() } else { format!("мосты по дороге: {}", over.join(", ")) };
        Ok(format!("{a} — {b}: {steps} кл., стая дойдёт примерно за {} с, в погоне за {} с, человек добежит за {} с. Квадраты {}, {bridge}.", secs(self.town.pace[0]), secs(self.town.pace[1]), secs(RUN), squares.join(" → ")))
    }
}

/// Параметр вопроса строкой: числа модели пишут и так и так.
fn word(args: &Value, name: &str) -> String {
    match &args[name] {
        Value::String(s) => s.trim().into(),
        Value::Null => String::new(),
        v => v.to_string(),
    }
}

/// Как быстро и дорого модель отвечала в прошлый раз: по этому решают, есть ли время на вопрос.
#[derive(Clone, Copy, Default)]
pub(crate) struct Habit {
    took: Duration,
    used: Usage,
}
/// Один разговор: донесение, вопросы, приказы. Следит, чтобы всё вместе уложилось в срок и в остаток денег.
pub(crate) struct Talk<'a> {
    pub desk: Option<&'a Desk>,
    habit: &'a mut Habit,
    start: Instant,
    timeout: Duration,
    round: u32,
    sent: u32,
    pub used: Usage,
    pub asked: Vec<String>,
}
impl<'a> Talk<'a> {
    pub fn new(desk: Option<&'a Desk>, habit: &'a mut Habit, timeout: Duration) -> Self {
        Talk { desk, habit, start: Instant::now(), timeout, round: 0, sent: 0, used: Usage::default(), asked: vec![] }
    }
    /// Можно ли ещё спрашивать: после вопроса нужен второй запрос такой же длины, на него должно хватить и времени, и лимита.
    pub fn may_ask(&self) -> bool {
        let Some(d) = self.desk else { return false };
        let u = self.habit.used;
        self.round < d.rounds
            && self.sent + 2 <= d.left.requests
            && self.start.elapsed() + self.habit.took * 2 <= self.timeout
            && self.used.tokens() + u.tokens() * 2 <= d.left.tokens
            && self.used.usd + u.usd * 2.0 <= d.left.usd
    }
    /// Уходит запрос, на который могут ответить вопросом: план города считается, пока модель думает.
    pub fn prepare(&self) {
        if let Some(d) = self.desk.filter(|d| self.sent == 0 && d.town.plan.get().is_none()) {
            let town = d.town.clone();
            std::thread::spawn(move || {
                town.plan();
            });
        }
    }
    /// Сколько осталось до срока. Ошибка — запрос слать уже нельзя.
    pub fn time(&self) -> Result<Duration, String> {
        if self.sent > 0
            && let Some(d) = self.desk
            && (self.sent >= d.left.requests || self.used.tokens() >= d.left.tokens || self.used.usd >= d.left.usd)
        {
            return Err("лимит модели кончился посреди разговора".into());
        }
        self.timeout.checked_sub(self.start.elapsed()).filter(|t| !t.is_zero()).ok_or("модель не ответила вовремя".into())
    }
    /// Запрос ушёл и вернулся. usage — нет, если сервер не ответил.
    pub fn spent(&mut self, took: Duration, usage: Option<Usage>) {
        self.used.more = self.sent;
        self.sent += 1;
        self.habit.took = took;
        if let Some(u) = usage {
            self.habit.used = u;
            self.used.input += u.input;
            self.used.cached += u.cached;
            self.used.output += u.output;
            self.used.usd += u.usd;
        }
    }
    /// Ответы на один круг вопросов, в том же порядке.
    pub fn answer(&mut self, calls: &[(String, Value)]) -> Vec<Result<String, String>> {
        self.round += 1;
        let Some(desk) = self.desk else { return calls.iter().map(|_| Err("спрашивать нельзя".into())).collect() };
        self.asked.extend(calls.iter().take(AT_ONCE).map(|(name, args)| match name.as_str() {
            "houses" => format!("квадрат {}", word(args, "square")),
            "house" => format!("здание {}", word(args, "number")),
            _ => format!("дорога {} → {}", word(args, "from"), word(args, "to")),
        }));
        calls.iter().enumerate().map(|(i, (name, args))| if i < AT_ONCE { desk.answer(name, args) } else { Err(format!("не больше {AT_ONCE} вопросов сразу")) }).collect()
    }
}
