//! Разум улья: карта знаний, стратегия, донесения и приказы.
//!
//! Тела и их рефлексы живут в крейте `horde`, правила игры — в `sim`. Здесь решают, куда послать стаи.
//! Решает либо модель (`Model`), либо встроенный разум (`Builtin`): оба видят одно и то же и отдают одинаковые приказы.
//! Встроенный разум работает, когда модели нет, когда она отказала и пока она не ответит снова.
mod asks;
mod brief;
mod builtin;
mod habits;
mod know;
mod link;
mod models;
mod orders;
mod plane;
pub mod play;
mod report;
pub mod skill;
mod view;

pub use asks::{Desk, tools};
pub use brief::{SQ, briefing, spot, square};
pub use builtin::Builtin;
pub use habits::{Habits, Lair};
pub use know::{Contact, Field, Heard, Knowledge, Mark, RUN, STEP, Site, center, flat};
pub use link::{Answer, Files, Limit, Model, Spend, Usage};
pub use models::{Claude, Local, PORTS};
pub use orders::{Act, Exit, Order, Reply, command, schema, ways};
pub use report::{Memory, report};
pub use view::{Pack, View};

use asks::{CALM, HURRY, Town};
use horde::Event;
use link::Line;
use serde::{Deserialize, Serialize};
use sim::Game;
use std::sync::Arc;

/// Срочное донесение не чаще: не больше 600 запросов в час при любой активности (U-06).
const URGENT: f32 = 6.0;
/// В тишине донесение раз в столько секунд; если несколько стай ждут дела — раньше.
const QUIET: f32 = 45.0;
const IDLE: f32 = 30.0;
/// После стольких отказов подряд модель только проверяют раз в PROBE секунд.
const FAILS: u32 = 3;
const PROBE: f32 = 60.0;
/// Встроенный разум ничего не стоит, но и ему незачем думать каждый кадр.
const LOCAL_URGENT: f32 = 2.0;
const LOCAL_QUIET: f32 = 8.0;

/// Всё, кроме связи, попадает в сохранение (`store`): после загрузки улей помнит то же и решает так же.
#[derive(Serialize, Deserialize)]
pub struct Mind {
    pub know: Knowledge,
    pub builtin: Builtin,
    #[serde(skip)]
    line: Option<Line>,
    pub thought: String,
    pub notes: String,
    pub voice: Option<String>,
    /// Улей научился новому приёму: это нужно сказать всем игрокам, где бы они ни были.
    pub lesson: Option<String>,
    /// Ступень умения, о которой уже сказано.
    skill: u32,
    /// Кто принял последнее решение.
    pub author: String,
    /// Не пусто, если модель не отвечает или её нельзя больше спрашивать.
    pub error: String,
    pub limit: Limit,
    spend: Spend,
    /// Отказов подряд.
    pub fails: u32,
    /// Сколько ходов сделала модель и сколько встроенный разум.
    pub turns: (u32, u32),
    /// Сколько игровых секунд модель думала в последний раз.
    pub took: f32,
    /// Принятые приказы последнего хода, словами.
    pub orders: Vec<String>,
    /// Последний принятый приказ каждой стае.
    jobs: Vec<Option<Order>>,
    /// Самолёт заведён: пока мотор работает, все стаи идут к нему, остальные замыслы ждут.
    rush: Option<plane::Rush>,
    /// Непринятые приказы с причиной: модель увидит их в следующем донесении.
    refused: Vec<String>,
    /// События, о которых модель ещё не знает. sent — сколько из них ушло в донесении, на которое ждём ответ.
    events: Vec<(f32, Event)>,
    sent: usize,
    /// Донесение ушло, ответа ещё нет.
    asked: bool,
    /// О чём модель спросила перед последним ответом. На ход игры не влияет и не сохраняется.
    #[serde(skip)]
    pub questions: Vec<String>,
    /// Сколько лишних запросов на это ушло.
    #[serde(skip)]
    more: u32,
    /// План города для ответов.
    #[serde(skip)]
    town: Option<Arc<Town>>,
    /// Есть срочное для модели и для встроенного разума.
    urgent: (bool, bool),
    /// Когда ушло последнее донесение и когда думал встроенный разум.
    last: Option<f32>,
    thinking: Option<f32>,
    n: u32,
}

impl Mind {
    /// Только встроенный разум.
    pub fn new(g: &Game) -> Self {
        let mut know = Knowledge::new(&g.c, &g.nav);
        // В старой партии прошлое неизвестно: догонять все прожитые секунды незачем.
        know.t = (g.time - 60.0).max(0.0).floor();
        Mind {
            know,
            builtin: Builtin::new(g.setup.seed),
            line: None,
            thought: String::new(),
            notes: String::new(),
            voice: None,
            lesson: None,
            skill: View::new(g).skill,
            author: BUILTIN.into(),
            error: String::new(),
            limit: Limit::default(),
            spend: Spend::default(),
            fails: 0,
            turns: (0, 0),
            took: 0.0,
            orders: vec![],
            jobs: vec![],
            rush: None,
            refused: vec![],
            events: vec![],
            sent: 0,
            asked: false,
            questions: vec![],
            more: 0,
            town: None,
            urgent: (false, false),
            last: None,
            thinking: None,
            n: 0,
        }
    }

    /// Улей под управлением модели; встроенный разум остаётся резервом.
    pub fn with_model(g: &Game, model: Box<dyn Model>) -> Self {
        let brief = briefing(&g.c, g.players.len(), g.setup.aim);
        Mind { line: Some(Line::new(model, brief)), ..Self::new(g) }
    }

    /// Память улья для сохранения партии: блок «hive» в `save::Blocks`.
    pub fn store(&self) -> Vec<u8> {
        postcard::to_stdvec(&(FORMAT, self)).expect("память улья — обычные числа и строки")
    }

    /// Улей загруженной партии. model — кто им управляет теперь, None — встроенный разум.
    /// Ответа, которого ждали при сохранении, уже не будет: донесение уйдёт заново.
    pub fn restore(g: &Game, model: Option<Box<dyn Model>>, block: &[u8]) -> Result<Self, String> {
        let bad = |_| "память улья в сохранении испорчена".to_string();
        let (format, rest): (u32, &[u8]) = postcard::take_from_bytes(block).map_err(bad)?;
        if format != FORMAT {
            return Err("память улья сохранена другой версией игры".into());
        }
        let mut m: Mind = postcard::from_bytes(rest).map_err(bad)?;
        m.know.restore(Knowledge::new(&g.c, &g.nav), g.players.len())?;
        if m.jobs.len() > g.horde.groups.len() || !m.builtin.fits(m.know.sites.len(), g.c.bridges.len()) {
            return Err("память улья не подходит к этой партии".into());
        }
        if m.sent > 0 || m.asked {
            (m.sent, m.asked, m.last) = (0, false, None);
        }
        m.line = model.map(|model| Line::new(model, briefing(&g.c, g.players.len(), g.setup.aim)));
        Ok(m)
    }

    /// Claude через API. Без ключа улей ведёт встроенный разум, причина в `error`.
    pub fn claude(g: &Game) -> Self {
        match Claude::from_env() {
            Ok(c) => Self::with_model(g, Box::new(c)),
            Err(error) => Mind { error, ..Self::new(g) },
        }
    }

    /// Расход модели за партию.
    pub fn spend(&self) -> Spend {
        self.spend
    }

    /// Ждём ли ответа модели.
    pub fn waiting(&self) -> bool {
        self.line.as_ref().is_some_and(Line::waiting)
    }

    /// Каждый кадр после шага игры: принять события, исполнить ответ модели, при нужде решить самому, отправить донесение.
    pub fn tick(&mut self, g: &mut Game) {
        let events = std::mem::take(&mut g.events);
        self.jobs.resize(g.horde.groups.len(), None);
        let floors: Vec<Option<i64>> = self.jobs.iter().map(|j| j.as_ref().and_then(|j| j.floor)).collect();
        self.know.update(&View::new(g), &events, &floors);
        for e in &events {
            if let Event::Motor { at, on } = e {
                self.rush = on.then(|| plane::Rush::new(*at, g.time));
            }
        }
        if events.iter().any(Event::urgent) {
            self.urgent = (true, true);
        }
        if self.line.is_some() {
            self.events.extend(events.into_iter().map(|e| (g.time, e)));
        }
        self.listen(g);
        if let Some(mut rush) = self.rush.take() {
            if (g.time * 0.5) as i32 != ((g.time - 0.06) * 0.5) as i32 || self.urgent.1 {
                self.urgent.1 = false;
                let skill = View::new(g).skill;
                rush.think(g, skill, &mut self.jobs);
            }
            self.rush = Some(rush);
            self.tell(g);
            return;
        }
        if self.alone() && due(g.time, self.thinking, if self.urgent.1 { LOCAL_URGENT } else { LOCAL_QUIET }) {
            self.thinking = Some(g.time);
            self.urgent.1 = false;
            let r = self.builtin.think(&View::new(g), &self.know, &self.jobs);
            self.turns.1 += 1;
            let skill = View::new(g).skill;
            if skill > self.skill {
                self.skill = skill;
                self.lesson = skill::lesson(skill).map(Into::into);
            }
            self.author = BUILTIN.into();
            self.obey(g, r);
        }
        self.tell(g);
    }

    /// Решает встроенный разум: модели нет, последнее донесение осталось без ответа или кончился лимит партии.
    fn alone(&self) -> bool {
        self.fails > 0 || self.line.as_ref().is_none_or(|l| !l.waiting() && self.limit.reached(&self.spend))
    }

    /// Ответ модели на прошлое донесение.
    fn listen(&mut self, g: &mut Game) {
        let Some(line) = &mut self.line else { return };
        let Some(answer) = line.poll(&mut self.spend) else { return };
        let name = line.name;
        (self.questions, self.more) = (answer.asked, answer.usage.more);
        self.took = g.time - self.last.unwrap_or(g.time);
        match answer.text.and_then(|t| Reply::parse(&t)) {
            Ok(r) => {
                self.error.clear();
                self.fails = 0;
                self.turns.0 += 1;
                self.author = name.into();
                self.events.drain(..self.sent);
                self.refused.clear();
                self.notes = r.notes.clone();
                self.obey(g, r);
            }
            Err(e) => {
                // Донесение отменено, решать будет встроенный разум, и сразу.
                self.fails += 1;
                self.thinking = None;
                self.refused.push(format!("прошлый ответ пропал: {e}"));
                let extra = self.refused.len().saturating_sub(8);
                self.refused.drain(..extra);
                self.error = e;
            }
        }
        self.sent = 0;
        self.asked = false;
    }

    /// Отправить донесение, если пора.
    fn tell(&mut self, g: &Game) {
        let idle = g.horde.groups.iter().filter(|g| g.arrived).count() * 4 > g.horde.groups.len();
        let gap = if self.fails >= FAILS {
            PROBE
        } else if self.urgent.0 {
            // Вопросы — тоже запросы: и с ними в час их выходит не больше 600.
            URGENT * (1 + self.more) as f32
        } else if idle {
            IDLE
        } else {
            QUIET
        };
        // Старое уже на карте знаний, помнить его дословно незачем. Отправленное ждёт ответа и не трогается.
        if self.line.as_ref().is_some_and(|l| !l.waiting()) {
            let extra = self.events.len().saturating_sub(40);
            self.events.drain(..extra);
            self.sent = self.sent.saturating_sub(extra);
        }
        let extra = self.refused.len().saturating_sub(20);
        self.refused.drain(..extra);
        if self.line.as_ref().is_none_or(|l| l.waiting()) || !due(g.time, self.last, gap) {
            return;
        }
        if self.limit.reached(&self.spend) {
            self.error = format!("лимит модели на партию исчерпан: {}", self.spend.text());
            return;
        }
        self.n += 1;
        let memory = Memory { n: self.n, passed: self.last.map(|t| g.time - t), notes: &self.notes, refused: &self.refused };
        let report = report(&View::new(g), &self.know, &self.events, &memory);
        let desk = self.desk(g);
        if let Some(line) = &mut self.line {
            line.send(report, desk);
        }
        self.spend.requests += 1;
        self.sent = self.events.len();
        self.last = Some(g.time);
        self.asked = true;
        self.urgent.0 = false;
    }

    /// Справки к донесению этой секунды: что модель может спросить и сколько на это потратить.
    pub fn desk(&mut self, g: &Game) -> Desk {
        let (v, pace) = (View::new(g), &g.rules.horde.pace);
        let town = self.town.get_or_insert_with(|| Arc::new(Town::new(g.setup.seed, &v, &self.know, [pace.march, pace.chase])));
        // Пришло срочное — на долгие расспросы времени нет.
        let rounds = if self.urgent.0 { HURRY } else { CALM };
        Desk::new(town.clone(), &v, &self.know, rounds, self.limit.left(&self.spend))
    }

    fn obey(&mut self, g: &mut Game, r: Reply) {
        self.thought = r.thought;
        if !r.voice.is_empty() {
            self.voice = Some(r.voice);
        }
        self.orders.clear();
        for o in r.orders.into_iter().take(orders::MAX) {
            let done = o.and_then(|o| orders::command(g, &o).map(|s| (o.clone(), s)).map_err(|e| {
                self.builtin.refused(&o);
                format!("{}: {e}", o.text())
            }));
            match done {
                Ok((o, s)) => {
                    self.jobs.resize(g.horde.groups.len(), None);
                    let g = o.pack as usize - 1;
                    self.jobs[g] = Some(o);
                    self.orders.push(s);
                }
                Err(e) => self.refused.push(e),
            }
        }
        if self.line.is_none() {
            self.refused.clear();
        }
    }
}

const BUILTIN: &str = "встроенный разум";
/// Раскладка памяти в сохранении. Поднимается, когда меняются поля `Mind` и всего вложенного.
const FORMAT: u32 = 5;

fn due(now: f32, last: Option<f32>, gap: f32) -> bool {
    last.is_none_or(|t| now - t >= gap)
}
