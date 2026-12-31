//! Что нужно сохранению от улья сверх обычного `Serialize`: большие поля шагов в коротком виде.
use crate::{pack::toll, path::leads, *};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

/// Клеток в куске, который пропускается сразу.
const PART: usize = 4096;

/// Поле шагов стаи до цели приказа в коротком виде. Почти у каждой клетки шаги выводятся из соседних: ближайшая к цели плюс
/// цена входа. Записаны только опоры, у которых это не так: сама цель и места, где в городе с тех пор открыли дверь или
/// разбили окно. Поэтому размер зависит от того, сколько всего открыли, а не от того, как далеко эта перемена сдвинула шаги.
#[derive(Serialize, Deserialize)]
pub struct Flow {
    /// Сколько клеток было в графе, когда обход начался.
    len: u32,
    /// Сколько клеток обход уже обработал.
    done: u32,
    /// Опоры по порядку клеток: сколько пропустить после прошлой и сколько здесь шагов.
    pins: Vec<(u32, u16)>,
    /// Очередь обхода: от этих клеток шаги ещё не разошлись.
    wave: VecDeque<u32>,
}

/// Граф города, каким он нужен полям шагов: один на все стаи.
struct Ground<'a> {
    nav: &'a Nav,
    /// Шагов за вход в каждую клетку.
    tolls: Vec<u16>,
}
impl<'a> Ground<'a> {
    fn new(w: &World, nav: &'a Nav) -> Self {
        Ground { nav, tolls: (0..nav.cells.len() as u32).map(|n| toll(w, nav, n, None)).collect() }
    }
}

/// Множество клеток по биту на каждую.
struct Bits(Vec<u64>);
impl Bits {
    fn new(len: usize, cells: impl IntoIterator<Item = u32>) -> Self {
        let mut b = Bits(vec![0; len.div_ceil(64)]);
        cells.into_iter().for_each(|n| b.0[n as usize / 64] |= 1 << (n % 64));
        b
    }
    fn has(&self, n: u32) -> bool {
        self.0[n as usize / 64] >> (n % 64) & 1 == 1
    }
}

/// Поле шагов одной стаи: чем оно записано у неё самой.
struct Way<'a> {
    flow: &'a [u16],
    wave: &'a VecDeque<u32>,
    done: u32,
}
/// Снимок города и полей шагов. Большие таблицы у него с партией общие, поэтому снять его быстро, а короткий вид по нему
/// считает другой поток, пока партия идёт дальше.
pub struct Trails {
    w: World,
    nav: Nav,
    all: Vec<(Arc<Vec<u16>>, VecDeque<u32>, u32)>,
}
impl Trails {
    /// Поля шагов всех стай для сохранения, по номеру стаи.
    pub fn flows(&self) -> Vec<Option<Flow>> {
        let ground = Ground::new(&self.w, &self.nav);
        spread(self.all.iter().map(|(flow, wave, done)| Way { flow, wave, done: *done }).collect(), |g| Flow::new(&g, &ground))
    }
}

impl Flow {
    fn new(&Way { flow, wave, done }: &Way, ground: &Ground) -> Option<Self> {
        if flow.is_empty() {
            return None;
        }
        let nav = ground.nav;
        let waits = Bits::new(flow.len(), wave.iter().copied());
        let mut pins: Vec<(u32, u16)> = vec![];
        // Обход одной стаи занимает малую часть города, остальное пропускается целыми кусками.
        for (part, row) in flow.chunks(PART).enumerate().filter(|(_, row)| row.iter().any(|&v| v != FAR)) {
            for (i, &v) in row.iter().enumerate().filter(|(_, v)| **v != FAR) {
                let n = part * PART + i;
                let (enter, done) = (ground.tolls[n], !waits.has(n as u32));
                // Сколько вышло бы по соседям. Дальше, чем записано, не важно насколько: это всё равно опора.
                let mut best = FAR;
                for m in nav.near[n] {
                    let Some(&at) = flow.get(m as usize) else { continue };
                    if at == FAR {
                        // Отсюда туда шаги разошлись бы, а записано, что нет: проход открылся позже.
                        if done && v.saturating_add(ground.tolls[m as usize]) != FAR && leads(nav, m, n as u32) {
                            pins.push((m, FAR));
                        }
                        continue;
                    }
                    let k = at.saturating_add(enter);
                    if k < best && k <= v && !waits.has(m) && leads(nav, m, n as u32) {
                        best = k;
                    }
                }
                if best != v {
                    pins.push((n as u32, v));
                }
            }
        }
        pins.sort_unstable();
        pins.dedup();
        let mut next = 0;
        for p in &mut pins {
            (p.0, next) = (p.0 - next, p.0 + 1);
        }
        Some(Flow { len: flow.len() as u32, done, pins, wave: wave.clone() })
    }

    /// Поле по опорам: от меньших шагов к большим, опоры не меняются.
    fn restore(self, ground: &Ground) -> Result<(Vec<u16>, VecDeque<u32>, u32), String> {
        let (len, nav) = (self.len as usize, ground.nav);
        if len > nav.cells.len() || self.wave.iter().any(|&n| n >= self.len) {
            return Err("маршрут стаи не подходит к этому городу".into());
        }
        let waits = Bits::new(len, self.wave.iter().copied());
        let mut flow = vec![FAR; len];
        // Клетки по числу шагов.
        let mut rows: Vec<Vec<u32>> = vec![];
        let put = |rows: &mut Vec<Vec<u32>>, n: u32, v: u16| {
            if rows.len() <= v as usize {
                rows.resize_with(v as usize + 1, Vec::new);
            }
            rows[v as usize].push(n);
        };
        let (mut fixed, mut at) = (vec![], 0u32);
        for (skip, v) in self.pins {
            let n = at.checked_add(skip).filter(|&n| n < self.len).ok_or("маршрут стаи испорчен")?;
            at = n + 1;
            fixed.push(n);
            flow[n as usize] = v;
            if v != FAR {
                put(&mut rows, n, v);
            }
        }
        let fixed = Bits::new(len, fixed);
        let mut v = 0;
        while v < rows.len() {
            for c in std::mem::take(&mut rows[v]) {
                if flow[c as usize] as usize != v || waits.has(c) {
                    continue;
                }
                for n in nav.near[c as usize] {
                    if n as usize >= len || fixed.has(n) {
                        continue;
                    }
                    let k = (v as u16).saturating_add(ground.tolls[n as usize]);
                    if k < flow[n as usize] && leads(nav, n, c) {
                        flow[n as usize] = k;
                        put(&mut rows, n, k);
                    }
                }
            }
            v += 1;
        }
        Ok((flow, self.wave, self.done))
    }
}

/// Работа по стаям на всех ядрах: свободный поток берёт следующую. Порядок ответов — порядок стай.
fn spread<T: Send, R: Send>(jobs: Vec<T>, f: impl Fn(T) -> R + Sync) -> Vec<R> {
    let n = std::thread::available_parallelism().map_or(4, |n| n.get());
    let queue = Mutex::new(jobs.into_iter().enumerate());
    let work = || {
        let mut out = vec![];
        loop {
            // Замок отпускается до работы.
            let next = queue.lock().expect("поток не падал, пока держал очередь").next();
            let Some((k, job)) = next else { return out };
            out.push((k, f(job)));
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
    /// Снять поля шагов всех стай, чтобы записать их потом.
    pub fn trails(&self, w: &World, nav: &Nav) -> Trails {
        Trails { w: w.clone(), nav: nav.clone(), all: self.groups.iter().map(|g| (g.flow.clone(), g.wave.clone(), g.done)).collect() }
    }
    /// Поля шагов всех стай сразу, без снимка.
    pub fn flows(&self, w: &World, nav: &Nav) -> Vec<Option<Flow>> {
        let ground = Ground::new(w, nav);
        spread(self.groups.iter().map(|g| Way { flow: &g.flow, wave: &g.wave, done: g.done }).collect(), |g| Flow::new(&g, &ground))
    }

    /// Вернуть поля шагов загруженному улью.
    pub fn set_flows(&mut self, w: &World, nav: &Nav, flows: Vec<Option<Flow>>) -> Result<(), String> {
        if flows.len() != self.groups.len() {
            return Err("маршрутов не столько, сколько стай".into());
        }
        let ground = Ground::new(w, nav);
        let done = spread(flows, |f| f.map(|f| f.restore(&ground)).transpose());
        for (g, r) in self.groups.iter_mut().zip(done) {
            let (flow, wave, done) = r?.unwrap_or_default();
            (g.flow, g.wave, g.done) = (Arc::new(flow), wave, done);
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
        let sleeps = |s: &Sleeper| cell(s.node);
        let chase = |c: &Chase| c.doors.as_ref().is_none_or(|d| d.0 < city.places.len() && d.1.iter().flatten().all(|&n| cell(n)) && c.front.is_none_or(|f| f < d.1.len()));
        let fits = self.sleepers.iter().all(sleeps) && self.dorm.is_none_or(|g| g < self.groups.len()) && self.lamps.iter().all(|l| cell(l.node)) && self.chase.iter().all(chase) && self.seen.len() == humans && self.chase.len() == humans && self.bodies.iter().all(body) && self.groups.iter().all(group);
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
