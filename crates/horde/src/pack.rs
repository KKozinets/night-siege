//! Стаи и их задания: приказ, движение издалека, донесение о выполнении.
use crate::*;
use citygen::Rect;
use std::collections::VecDeque;
use std::sync::Arc;

/// Через столько секунд после выполнения приказ забывается, если нового нет.
const STALE: f32 = 300.0;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Task {
    Rest,
    Go,
    Search { left: Vec<u32>, total: usize },
    Guard,
    Ambush,
    Surround,
    /// Окружить, но один выход оставить свободным: `spots` стаи — посты у остальных выходов и кольцо, hide — где прятаться напротив свободного.
    Trap { hide: Vec<u32> },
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
            Task::Trap { .. } => "ставит ловушку",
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
    /// Живёт в этом здании с начала партии (`Tuning::lairs`): разум её не трогает.
    pub lair: bool,
    /// Как стая исполняет приказ. None — просто идёт и делает.
    pub plan: Option<Plan>,
    /// Только что кончила обыск: пора решить, кто останется.
    pub(crate) searched: bool,
    /// После обыска в доме кто-то остался.
    pub(crate) left: bool,
    /// Отошла из драки и ещё не вернулась.
    pub(crate) flee: Option<Flee>,
    /// Секунд, пока засада не прячется: она уже бросилась или её обстреляли.
    pub(crate) roused: f32,
    /// Секунд до следующей приметы тихой засады.
    pub(crate) omen: f32,
    /// Кто-то из стаи стоит и ждёт, пока до него досчитают дорогу.
    pub(crate) wait: bool,
    /// Секунд до того, как стая без приказа пойдёт дальше.
    pub(crate) drift: f32,
    /// Шаги до цели приказа из любой точки города: по ним стая идёт издалека.
    /// Город целиком в каждой стае, поэтому сохраняется отдельно и коротко: `Horde::flows`.
    #[serde(skip)]
    pub(crate) flow: Arc<Vec<u16>>,
    #[serde(skip)]
    pub(crate) wave: VecDeque<u32>,
    /// Сколько клеток обход уже обработал.
    #[serde(skip)]
    pub(crate) done: u32,
}
impl Group {
    pub fn new(task: Task, what: String, spots: Vec<u32>, place: Option<usize>, arrived: bool) -> Self {
        Group { task, what, spots, place, arrived, lair: false, plan: None, searched: false, left: false, flee: None, roused: 0.0, omen: 8.0, wait: false, drift: DRIFT, flow: Arc::default(), wave: VecDeque::new(), done: 0 }
    }
}

/// Приказ разума, каким его получил улей. По этим записям партия повторяется без самого разума.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Order {
    Task { g: usize, task: Task, what: String, spots: Vec<u32>, place: Option<usize> },
    Split { k: usize },
    Merge { k: usize, to: usize },
    /// Улей научился новому.
    Learn(Crafts),
    /// Как исполнять приказ, который стая только что получила.
    Plan { g: usize, plan: Plan },
}

/// Место у самолёта, через которое не ходят те, кто собирается вокруг него.
pub(crate) fn aside(city: &City) -> Rect {
    const ASIDE: i32 = 22;
    let p = city.field.plane.0;
    Rect { x0: p[0] - ASIDE, z0: p[2] - ASIDE, x1: p[0] + ASIDE, z1: p[2] + ASIDE }
}
/// Шагов за вход в клетку: запертую дверь стая обходит.
pub(crate) fn toll(w: &World, nav: &Nav, n: u32, shun: Option<Rect>) -> u16 {
    let c = nav.cells[n as usize];
    if shut(w.get(c)) { 60 } else if shun.is_some_and(|r| r.has(c[0], c[2])) { 8 } else { 1 }
}

/// Один шаг обхода от цели: из клетки c в соседние. Так считают маршруты и `Horde::waves`, и сохранение, когда восстанавливает их.
pub(crate) fn flood(w: &World, nav: &Nav, c: u32, shun: Option<Rect>, flow: &mut [u16], wave: &mut VecDeque<u32>) {
    let at = flow[c as usize];
    for n in nav.near[c as usize] {
        // Дешевле шага не войти: почти все соседи уже посчитаны, и смотреть, что там за блок, незачем.
        if n == NONE || flow.get(n as usize).is_none_or(|&v| v <= at.saturating_add(1)) {
            continue;
        }
        let k = at.saturating_add(toll(w, nav, n, shun));
        // Через дом дошли раньше, а в обход вышло короче: шаги пересчитываются.
        if k < flow[n as usize] && leads(nav, n, c) {
            flow[n as usize] = k;
            wave.push_back(n);
        }
    }
}

impl Horde {
    /// Выполнить приказ из записи. Ошибка — такого приказа в этой партии быть не могло, запись испорчена.
    pub fn obey(&mut self, nav: &Nav, city: &City, rng: &mut Rng, o: Order) -> Result<(), String> {
        let (n, cells) = (self.groups.len(), nav.cells.len());
        let fits = match &o {
            Order::Task { g, task, spots, place, .. } => {
                let left = match task {
                    Task::Search { left: more, .. } | Task::Trap { hide: more } => &more[..],
                    _ => &[],
                };
                *g < n && spots.iter().chain(left).all(|&s| (s as usize) < cells) && place.is_none_or(|p| p < city.places.len())
            }
            Order::Split { k } => *k < n,
            Order::Merge { k, to } => *k < n && *to < n,
            Order::Learn(_) => true,
            Order::Plan { g, plan } => *g < n && plan.fits() && plan.cells().iter().all(|&s| (s as usize) < cells),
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
            Order::Learn(c) => self.learn(c),
            Order::Plan { g, plan } => self.plan(&city.w, nav, g, plan),
        }
        Ok(())
    }

    /// Новый приказ стае. Тела без дела сразу берутся за него.
    pub fn order(&mut self, rng: &mut Rng, g: usize, task: Task, what: String, spots: Vec<u32>, place: Option<usize>) {
        self.said.push(Order::Task { g, task: task.clone(), what: what.clone(), spots: spots.clone(), place });
        self.leave_route(g);
        let left = self.groups[g].left;
        self.groups[g] = Group { left, ..Group::new(task, what, spots, place, false) };
        // Кто остался ждать в доме, того новый приказ не касается.
        self.bodies.iter_mut().filter(|b| b.group == g && !matches!(b.part, Role::Stay { .. })).for_each(|b| b.part = Role::Free);
        // На зов мотора бросают и проверку шорохов: кто гонится, тот гонится дальше.
        let all = self.rush;
        for b in self.bodies.iter_mut().filter(|b| b.group == g && !b.asleep && (b.mode == Mode::Duty || all && matches!(b.mode, Mode::Look { .. }))) {
            b.mode = Mode::Duty;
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
            (self.bodies[i].group, self.bodies[i].part) = (new, Role::Free);
        }
        let o = &self.groups[k];
        let n = Group::new(Task::Guard, String::new(), o.spots.clone(), o.place, true);
        self.groups.push(n);
        new
    }

    /// Все тела стаи k переходят в стаю to.
    pub fn merge(&mut self, k: usize, to: usize) {
        self.said.push(Order::Merge { k, to });
        self.bodies.iter_mut().filter(|b| b.group == k).for_each(|b| (b.group, b.part) = (to, Role::Free));
    }

    /// Стаи без приказа не стоят на одном месте: время от времени перебираются на соседнюю улицу.
    /// Каждое тело уходит, когда надоест стоять, поэтому стая тянется вразброд, а не строем.
    pub(crate) fn roam(&mut self, env: &mut Env, dt: f32) {
        for g in 0..self.groups.len() {
            let s = &mut self.groups[g];
            if s.spots.is_empty() {
                continue;
            }
            if !matches!(s.task, Task::Rest) {
                // Засада и кольцо, о которых разум забыл, расходятся. Гнёзда стоят с начала партии: у них нет приказа.
                if s.arrived && !s.what.is_empty() {
                    s.drift -= dt;
                    if s.drift <= 0.0 {
                        (s.task, s.drift) = (Task::Rest, DRIFT * env.rng.f());
                        s.what.clear();
                    }
                }
                continue;
            }
            s.drift -= dt;
            if s.drift > 0.0 {
                continue;
            }
            s.drift = DRIFT * (0.4 + 0.6 * env.rng.f());
            let from = env.nav.cells[s.spots[0] as usize];
            for _ in 0..6 {
                let a = env.rng.f() * std::f32::consts::TAU;
                let d = 18.0 + env.rng.f() * 30.0;
                let to = [from[0] + (math::cos(a) * d) as i32, G + 1, from[2] + (math::sin(a) * d) as i32];
                // На улицу, под открытое небо: в дома улей заходит по делу.
                let Some(n) = env.nav.at(to).filter(|&n| env.links[n as usize] != FAR) else { continue };
                if (2..12).any(|y| env.city.w.get([to[0], to[1] + y, to[2]]).solid()) {
                    continue;
                }
                // Прежний маршрут вёл к старому месту.
                self.leave_route(g);
                self.groups[g].spots = yard(&env.city.w, env.nav, n, PER * 5, SPREAD);
                break;
            }
        }
    }

    /// Чей маршрут ведёт стаю g от клетки a; None — туда ещё не досчитали. Стаи, посланные в одно место, идут по одному маршруту:
    /// его считает и хранит одна из них, иначе осада из полусотни стай считала бы и держала в памяти полсотни одинаковых полей.
    pub(crate) fn route(&mut self, len: usize, g: usize, a: u32) -> Option<usize> {
        let &goal = self.groups[g].spots.first()?;
        let ahead = self.ahead.get(&goal).copied().or_else(|| (0..self.groups.len()).find(|&o| !self.groups[o].flow.is_empty() && self.groups[o].spots.first() == Some(&goal)));
        if let Some(o) = ahead {
            self.ahead.insert(goal, o);
            let s = &mut self.groups[o];
            // Когда обошли всё, что могли, ждать нечего: дороги туда нет, и дальше решает поиск пути.
            if s.flow.get(a as usize).is_some_and(|&v| v != FAR) || s.wave.is_empty() {
                return Some(o);
            }
            s.wait = true;
        } else if self.roads > 0 {
            self.roads -= 1;
            let s = &mut self.groups[g];
            let mut flow = vec![FAR; len];
            flow[goal as usize] = 0;
            s.flow = Arc::new(flow);
            (s.wave, s.done, s.wait) = (VecDeque::from([goal]), 0, true);
            self.ahead.insert(goal, g);
        }
        None
    }

    /// Стае g маршрут больше не нужен. Если по нему ещё идут другие, он переходит к ним.
    fn leave_route(&mut self, g: usize) {
        let s = &mut self.groups[g];
        let (flow, wave, done) = (std::mem::take(&mut s.flow), std::mem::take(&mut s.wave), std::mem::take(&mut s.done));
        let goal = s.spots.first().copied();
        if !flow.is_empty()
            && let Some(o) = self.groups.iter_mut().enumerate().find(|(o, s)| *o != g && !s.arrived && s.flow.is_empty() && s.spots.first().copied() == goal).map(|o| o.1) {
                (o.flow, o.wave, o.done) = (flow, wave, done);
            }
    }

    /// Стая выполнила приказ: сообщить разуму один раз.
    pub fn progress(&mut self, events: &mut Vec<Event>, nav: &Nav) {
        if self.groups.iter().all(|g| g.arrived) {
            return;
        }
        // Всё о стаях за один проход по телам: живых, занятых, стоящих, дошедших до места.
        let mut sum = vec![[0usize; 4]; self.groups.len()];
        for b in self.bodies.iter().filter(|b| b.alive()) {
            let g = &self.groups[b.group];
            if !g.arrived {
                let by = |n: &u32| dist(b.p, mid(nav.cells[*n as usize])) < 26.0;
                // Кольцо вокруг длинного дома больше этого круга: считается ближайшее место кольца.
                let near = if matches!(g.task, Task::Surround | Task::Trap { .. } | Task::Guard) { g.spots.iter().any(by) } else { g.spots.first().is_some_and(by) };
                let s = &mut sum[b.group];
                for (k, is) in [true, b.mode != Mode::Duty, b.path.is_empty() && b.want.is_none(), near].into_iter().enumerate() {
                    s[k] += is as usize;
                }
            }
        }
        for (g, [all, busy, still, near]) in sum.into_iter().enumerate() {
            if self.groups[g].arrived || all == 0 {
                continue;
            }
            let (whole, still) = (still == all, still * 3 >= all * 2);
            // Обыск кончен, когда осмотрена и последняя точка: к ней ещё могут идти.
            let done = match &self.groups[g].task {
                // Штурм ещё не вошёл: осматривать рано.
                Task::Search { .. } if matches!(self.groups[g].plan, Some(Plan::Storm { stage: Stage::Close | Stage::Knock, .. })) => false,
                Task::Search { left, .. } => left.is_empty() && whole && busy == 0,
                Task::Ambush | Task::Surround | Task::Trap { .. } => near * 3 >= all * 2 && still,
                // Эти на месте не стоят, а бродят.
                _ => near * 3 >= all * 2,
            };
            if done {
                self.groups[g].arrived = true;
                self.groups[g].drift = STALE;
                // Дорога больше не нужна: отставшие посчитают её заново, если далеко.
                self.leave_route(g);
                let what = self.groups[g].what.clone();
                let search = matches!(self.groups[g].task, Task::Search { .. });
                events.push(Event::Done { g, what, search, place: self.groups[g].place });
                if matches!(self.groups[g].plan, Some(Plan::Storm { .. })) {
                    self.settle_down(g);
                }
                if search {
                    self.groups[g].searched = true;
                    self.groups[g].task = Task::Guard;
                }
            }
        }
    }

    /// Маршруты стай считаются понемногу, чтобы игра не дёргалась, и только до тех тел, которым они нужны. Вызывать в начале шага.
    /// Запертую дверь стая обходит, а ломает, только если другого пути нет или он длиннее на два квартала.
    pub fn waves(&mut self, city: &City, nav: &Nav) {
        let mut left = 30_000;
        let w = &city.w;
        // Кто идёт встать у самолёта, обходит его стороной.
        let round = self.rush.then(|| aside(city));
        for g in self.groups.iter_mut().filter(|g| g.wait) {
            g.wait = left == 0;
            if g.wait || g.wave.is_empty() {
                continue;
            }
            // Копия поля нужна, только если его как раз записывают в сохранение.
            let flow = Arc::make_mut(&mut g.flow);
            while left > 0 {
                let Some(c) = g.wave.pop_front() else { break };
                left -= 1;
                g.done += 1;
                flood(w, nav, c, round.filter(|_| matches!(g.task, Task::Ambush)), flow, &mut g.wave);
            }
        }
    }
}
