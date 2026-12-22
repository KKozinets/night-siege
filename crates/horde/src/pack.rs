//! Стаи и их задания: приказ, движение издалека, донесение о выполнении.
use crate::*;
use std::collections::VecDeque;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Task {
    Rest,
    Go,
    Search { left: Vec<u32>, total: usize },
    Guard,
    Ambush,
    Surround,
}
impl Task {
    pub fn name(&self) -> &'static str {
        match self {
            Task::Rest => "ждёт приказа",
            Task::Go => "идёт",
            Task::Search { .. } => "обыскивает",
            Task::Guard => "сторожит",
            Task::Ambush => "в засаде",
            Task::Surround => "окружает",
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct Group {
    pub task: Task,
    /// Куда послана, словами для разума: «здание 12, этаж 2».
    pub what: String,
    pub spots: Vec<u32>,
    pub place: Option<usize>,
    /// Приказ выполнен, разуму сообщено.
    pub arrived: bool,
    /// Шаги до цели приказа из любой точки города: по ним стая идёт издалека.
    /// Город целиком в каждой стае, поэтому сохраняется отдельно и коротко: `Horde::flows`.
    #[serde(skip)]
    pub(crate) flow: Vec<u16>,
    #[serde(skip)]
    pub(crate) wave: VecDeque<u32>,
}
impl Group {
    pub fn new(task: Task, what: String, spots: Vec<u32>, place: Option<usize>, arrived: bool) -> Self {
        Group { task, what, spots, place, arrived, flow: vec![], wave: VecDeque::new() }
    }
}

/// Приказ разума, каким его получил улей. По этим записям партия повторяется без самого разума.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Order {
    Task { g: usize, task: Task, what: String, spots: Vec<u32>, place: Option<usize> },
    Split { k: usize },
    Merge { k: usize, to: usize },
}

impl Horde {
    /// Выполнить приказ из записи. Ошибка — такого приказа в этой партии быть не могло, запись испорчена.
    pub fn obey(&mut self, nav: &Nav, city: &City, rng: &mut Rng, o: Order) -> Result<(), String> {
        let (n, cells) = (self.groups.len(), nav.cells.len());
        let fits = match &o {
            Order::Task { g, task, spots, place, .. } => {
                let left = if let Task::Search { left, .. } = task { &left[..] } else { &[] };
                *g < n && spots.iter().chain(left).all(|&s| (s as usize) < cells) && place.is_none_or(|p| p < city.places.len())
            }
            Order::Split { k } => *k < n,
            Order::Merge { k, to } => *k < n && *to < n,
        };
        if !fits {
            return Err("приказ не подходит к этой партии".into());
        }
        match o {
            Order::Task { g, task, what, spots, place } => self.order(rng, g, task, what, spots, place),
            Order::Split { k } => {
                self.split(k);
            }
            Order::Merge { k, to } => self.merge(k, to),
        }
        Ok(())
    }

    /// Новый приказ стае. Тела без дела сразу берутся за него.
    pub fn order(&mut self, rng: &mut Rng, g: usize, task: Task, what: String, spots: Vec<u32>, place: Option<usize>) {
        self.said.push(Order::Task { g, task: task.clone(), what: what.clone(), spots: spots.clone(), place });
        self.groups[g] = Group::new(task, what, spots, place, false);
        for b in self.bodies.iter_mut().filter(|b| b.group == g && b.mode == Mode::Duty) {
            b.path.clear();
            b.want = None;
            b.rest = rng.f() * 0.6;
        }
    }

    /// Половина живых тел стаи k уходит в новую стаю. Возвращает её номер.
    pub fn split(&mut self, k: usize) -> usize {
        self.said.push(Order::Split { k });
        let new = self.groups.len();
        let half: Vec<usize> = (0..self.bodies.len()).filter(|&i| self.bodies[i].group == k && self.bodies[i].alive()).step_by(2).collect();
        for i in half {
            self.bodies[i].group = new;
        }
        let o = &self.groups[k];
        let n = Group::new(Task::Guard, String::new(), o.spots.clone(), o.place, true);
        self.groups.push(n);
        new
    }

    /// Все тела стаи k переходят в стаю to.
    pub fn merge(&mut self, k: usize, to: usize) {
        self.said.push(Order::Merge { k, to });
        self.bodies.iter_mut().filter(|b| b.group == k).for_each(|b| b.group = to);
    }

    /// Стая выполнила приказ: сообщить разуму один раз.
    pub fn progress(&mut self, events: &mut Vec<Event>, nav: &Nav) {
        for g in 0..self.groups.len() {
            if self.groups[g].arrived || self.count(g) == 0 {
                continue;
            }
            let busy = self.bodies.iter().any(|b| b.group == g && b.alive() && b.mode != Mode::Duty);
            let mine: Vec<&Body> = self.bodies.iter().filter(|b| b.group == g && b.alive()).collect();
            let still = mine.iter().filter(|b| b.path.is_empty() && b.want.is_none()).count() * 3 >= mine.len() * 2;
            let done = match &self.groups[g].task {
                Task::Search { left, .. } => left.is_empty() && still && !busy,
                _ => {
                    let c = self.groups[g].spots.first().map(|&n| mid(nav.cells[n as usize]));
                    c.is_some_and(|c| mine.iter().filter(|b| dist(b.p, c) < 26.0).count() * 3 >= mine.len() * 2) && still
                }
            };
            if done {
                self.groups[g].arrived = true;
                let what = self.groups[g].what.clone();
                let search = matches!(self.groups[g].task, Task::Search { .. });
                events.push(Event::Done { g, what, search, place: self.groups[g].place });
                if search {
                    self.groups[g].task = Task::Guard;
                }
            }
        }
    }

    /// Маршруты стай считаются понемногу, чтобы игра не дёргалась. Вызывать в начале шага.
    pub fn waves(&mut self, nav: &Nav) {
        let mut left = 90_000;
        for g in &mut self.groups {
            while left > 0 {
                let Some(c) = g.wave.pop_front() else { break };
                left -= 1;
                let k = g.flow[c as usize] + 1;
                for n in nav.near[c as usize] {
                    if n != NONE && g.flow.get(n as usize) == Some(&FAR) {
                        g.flow[n as usize] = k;
                        g.wave.push_back(n);
                    }
                }
            }
        }
    }
}
