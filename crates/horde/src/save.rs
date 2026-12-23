//! Что нужно сохранению от улья сверх обычного `Serialize`: большие поля шагов в коротком виде.
use crate::{pack::toll, *};
use std::collections::VecDeque;
use std::sync::Mutex;

/// Клеток в куске, который сравнивается сразу целиком.
const PART: usize = 4096;

/// Поле шагов стаи до цели приказа. Хранить его целиком нельзя: это миллионы чисел на стаю.
/// Поэтому записано, откуда и докуда дошёл обход; само поле считается заново.
#[derive(Serialize, Deserialize)]
pub struct Flow {
    goal: u32,
    /// Сколько клеток было в графе, когда обход начался.
    len: u32,
    /// Сколько клеток обход уже обработал.
    done: u32,
    /// Где пересчёт отличается: с тех пор в городе разбивали окна и отпирали двери. Одно открытое окно у цели сдвигает
    /// шаги полгорода на одно и то же число, поэтому записаны полосы: сколько клеток пропустить, сколько подряд сдвинуть и на сколько.
    fix: Vec<(u32, u32, i32)>,
    /// Очередь обхода, если пересчёт даёт другую.
    wave: Option<VecDeque<u32>>,
}

/// Шагов за вход в каждую клетку. Обходов десятки, а город один: спрашивать блоки у каждого обхода втрое дольше.
fn tolls(w: &World, nav: &Nav) -> Vec<u16> {
    (0..nav.cells.len() as u32).map(|n| toll(w, nav, n)).collect()
}

impl Flow {
    /// flow — рабочая память: на стаю уходит 2,5 МБ, и заводить её каждый раз заново дольше самого обхода.
    fn new(g: &Group, tolls: &[u16], nav: &Nav, flow: &mut Vec<u16>) -> Option<Self> {
        // Начало обхода — клетка с нулём шагов. У первой точки приказа его искать нельзя: стая без дела меняет точки,
        // а поле остаётся старым, и тогда отличалось бы всё поле.
        let goal = g.flow.iter().position(|&v| v == 0)? as u32;
        let mut f = Flow { goal, len: g.flow.len() as u32, done: g.done, fix: vec![], wave: None };
        let wave = f.count(tolls, nav, flow);
        let mut skip = 0;
        // Почти везде поля совпадают: сравниваются сразу куски.
        for (a, b) in flow.chunks(PART).zip(g.flow.chunks(PART)) {
            if a == b {
                skip += a.len() as u32;
                continue;
            }
            for (a, b) in a.iter().zip(b) {
                let d = *b as i32 - *a as i32;
                match f.fix.last_mut() {
                    _ if d == 0 => skip += 1,
                    Some(r) if skip == 0 && r.2 == d => r.1 += 1,
                    _ => {
                        f.fix.push((skip, 1, d));
                        skip = 0;
                    }
                }
            }
        }
        if wave != g.wave {
            f.wave = Some(g.wave.clone());
        }
        Some(f)
    }

    /// Тот же обход, что в `Horde::waves`.
    fn count(&self, tolls: &[u16], nav: &Nav, flow: &mut Vec<u16>) -> VecDeque<u32> {
        flow.clear();
        flow.resize(self.len as usize, FAR);
        flow[self.goal as usize] = 0;
        let mut wave = VecDeque::from([self.goal]);
        for _ in 0..self.done {
            let Some(c) = wave.pop_front() else { break };
            for n in nav.near[c as usize] {
                if n == NONE {
                    continue;
                }
                let k = flow[c as usize].saturating_add(tolls[n as usize]);
                if flow.get(n as usize).is_some_and(|&v| v > k) {
                    flow[n as usize] = k;
                    wave.push_back(n);
                }
            }
        }
        wave
    }

    fn restore(self, tolls: &[u16], nav: &Nav) -> Result<(Vec<u16>, VecDeque<u32>, u32), String> {
        if self.len as usize > nav.cells.len() || self.goal >= self.len {
            return Err("маршрут стаи не подходит к этому городу".into());
        }
        let mut flow = vec![];
        let wave = self.count(tolls, nav, &mut flow);
        let mut at = 0usize;
        for (skip, len, d) in self.fix {
            let from = at.saturating_add(skip as usize);
            at = from.saturating_add(len as usize);
            for v in flow.get_mut(from..at).ok_or("маршрут стаи испорчен")? {
                *v = (*v as i32).checked_add(d).and_then(|v| u16::try_from(v).ok()).ok_or("маршрут стаи испорчен")?;
            }
        }
        Ok((flow, self.wave.unwrap_or(wave), self.done))
    }
}

/// Работа по стаям на всех ядрах: свободный поток берёт следующую. Порядок ответов — порядок стай. f получает рабочую память потока.
fn spread<T: Send, R: Send>(jobs: Vec<T>, f: impl Fn(T, &mut Vec<u16>) -> R + Sync) -> Vec<R> {
    let n = std::thread::available_parallelism().map_or(4, |n| n.get());
    let queue = Mutex::new(jobs.into_iter().enumerate());
    let work = || {
        let (mut out, mut room) = (vec![], vec![]);
        loop {
            // Замок отпускается до работы.
            let next = queue.lock().expect("поток не падал, пока держал очередь").next();
            let Some((k, job)) = next else { return out };
            out.push((k, f(job, &mut room)));
        }
    };
    let mut all: Vec<(usize, R)> = std::thread::scope(|s| {
        let run: Vec<_> = (0..n).map(|_| s.spawn(work)).collect();
        run.into_iter().flat_map(|r| r.join().expect("расчёт маршрута")).collect()
    });
    all.sort_by_key(|x| x.0);
    all.into_iter().map(|x| x.1).collect()
}

impl Horde {
    /// Поля шагов всех стай для сохранения, по номеру стаи.
    pub fn flows(&self, w: &World, nav: &Nav) -> Vec<Option<Flow>> {
        let tolls = tolls(w, nav);
        spread(self.groups.iter().collect(), |g, room| Flow::new(g, &tolls, nav, room))
    }

    /// Вернуть поля шагов загруженному улью.
    pub fn set_flows(&mut self, w: &World, nav: &Nav, flows: Vec<Option<Flow>>) -> Result<(), String> {
        if flows.len() != self.groups.len() {
            return Err("маршрутов не столько, сколько стай".into());
        }
        let tolls = tolls(w, nav);
        let done = spread(flows, |f, _| f.map(|f| f.restore(&tolls, nav)).transpose());
        for (g, r) in self.groups.iter_mut().zip(done) {
            (g.flow, g.wave, g.done) = r?.unwrap_or_default();
        }
        Ok(())
    }

    /// Все номера клеток, людей, стай и зданий, на которые ссылается улей, существуют. Проверка загруженного файла.
    pub fn check(&self, nav: &Nav, city: &City, humans: usize) -> Result<(), String> {
        let cell = |n: u32| (n as usize) < nav.cells.len();
        let body = |b: &Body| {
            let look = if let Mode::Look { at, .. } = b.mode { cell(at) } else { true };
            look && cell(b.node) && b.path.iter().all(|&n| cell(n)) && b.want.is_none_or(cell) && b.group < self.groups.len() && b.target.is_none_or(|t| t < humans) && match b.part {
                Role::Free => true,
                Role::Post { at, face } | Role::Stay { at, face, .. } => cell(at) && cell(face),
                Role::Team { gate, at } => cell(at) && matches!(&self.groups[b.group].plan, Some(Plan::Storm { gates, .. }) if gate < gates.len()),
            }
        };
        let group = |g: &Group| {
            let left = if let Task::Search { left, .. } = &g.task { left.iter().all(|&n| cell(n)) } else { true };
            left && g.spots.iter().all(|&n| cell(n)) && g.place.is_none_or(|p| p < city.places.len()) && g.plan.as_ref().is_none_or(|p| p.fits() && p.cells().into_iter().all(cell)) && g.flee.is_none_or(|f| cell(f.to) && cell(f.back))
        };
        let chase = |c: &Chase| c.doors.as_ref().is_none_or(|d| d.0 < city.places.len() && d.1.iter().flatten().all(|&n| cell(n)) && c.front.is_none_or(|f| f < d.1.len()));
        let fits = self.lamps.iter().all(|l| cell(l.node)) && self.chase.iter().all(chase) && self.seen.len() == humans && self.chase.len() == humans && self.bodies.iter().all(body) && self.groups.iter().all(group);
        if fits { Ok(()) } else { Err("улей в файле не подходит к этому городу".into()) }
    }
}

/// Поле, где почти везде `FAR`: заполненные клетки, перед каждой — сколько пропущено, и пропуск в конце.
pub(crate) mod sparse {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use world::FAR;

    pub fn serialize<S: Serializer>(v: &[u16], s: S) -> Result<S::Ok, S::Error> {
        let (mut near, mut gap) = (vec![], 0u32);
        for &d in v {
            if d == FAR {
                gap += 1;
            } else {
                near.push((gap, d));
                gap = 0;
            }
        }
        (near, gap).serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<u16>, D::Error> {
        let (near, tail) = <(Vec<(u32, u16)>, u32)>::deserialize(d)?;
        // Поле не длиннее города: испорченный файл не должен занять всю память.
        let len = near.iter().map(|n| n.0 as usize + 1).sum::<usize>() + tail as usize;
        if len > (world::NX * world::NY * world::NZ) as usize {
            return Err(serde::de::Error::custom("поле погони длиннее города"));
        }
        let mut v = Vec::with_capacity(len);
        for (gap, d) in near {
            v.resize(v.len() + gap as usize, FAR);
            v.push(d);
        }
        v.resize(len, FAR);
        Ok(v)
    }
}
