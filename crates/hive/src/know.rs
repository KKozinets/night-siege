//! Карта знаний улья: где может быть каждый человек, что обыскано и когда, где следы и трупы.
//!
//! О каждом человеке улей держит вероятности: по клеткам улиц 16 × 16 и по зданиям. Раз в секунду они растекаются
//! не быстрее бега человека (через реку только по мостам или вплавь, медленно), тают там, где смотрят тела и где
//! прошёл обыск, и стягиваются к месту, откуда пришла весть. Настоящего положения людей здесь нет: на вход идут
//! только события и собственные тела (`View`). Всё считается по игровому времени и одинаково на любой машине.
use crate::habits::{Habits, passages};
use crate::view::View;
use citygen::{City, Kind, Rect};
use horde::{Event, Task};
use serde::{Deserialize, Serialize};
use world::*;

/// Сторона клетки карты.
pub const STEP: i32 = 16;
const N: usize = (NX / STEP) as usize;
/// Клеток в секунду: бег и плавание человека. Быстрее вероятность не растекается.
pub const RUN: f32 = 5.6;
const SWIM: f32 = 1.9;
/// Столько секунд после потери человек скорее всего бежит туда же, куда уходил.
const FLEE: f32 = 20.0;
const NEVER: f32 = f32::INFINITY;
/// Соседи клетки: восток, запад, юг, север.
const SIDES: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

/// Здание глазами улья.
pub struct Site {
    pub r: Rect,
    pub kind: Kind,
    pub floors: i32,
    /// Сколько внутри места: площадь на этажи, в тысячах клеток.
    pub size: f32,
    /// Насколько сюда тянет человека: в магазинах и больницах еда, вода и бинты.
    pub lure: f32,
    /// Клетки карты вокруг.
    around: Vec<usize>,
}
impl Site {
    pub fn mid(&self) -> V3 {
        [(self.r.x0 + self.r.x1) as f32 / 2.0, (G + 1) as f32, (self.r.z0 + self.r.z1) as f32 / 2.0]
    }
    /// Сколько клеток от точки до стены здания; 0 внутри.
    pub fn gap(&self, p: V3) -> f32 {
        let x = (self.r.x0 as f32 - p[0]).max(p[0] - self.r.x1 as f32).max(0.0);
        let z = (self.r.z0 as f32 - p[2]).max(p[2] - self.r.z1 as f32).max(0.0);
        math::hypot(x, z)
    }
}

/// Последнее, что улей видел своими глазами: когда, где, куда человек уходил.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Contact {
    pub t: f32,
    pub at: Cell,
    pub dir: [f32; 2],
    /// Видно ли его и сейчас.
    pub now: bool,
}

/// Где может быть один человек. Сумма out и inn равна единице.
#[derive(Serialize, Deserialize)]
pub struct Field {
    /// На улице, по клеткам карты.
    pub out: Vec<f32>,
    /// Внутри зданий.
    pub inn: Vec<f32>,
    /// Раньше какого времени человек сюда не попал бы даже бегом.
    reach: Vec<f32>,
    pub seen: Option<Contact>,
    /// Когда о нём была последняя весть: видели, слышали, нашли след.
    pub news: f32,
}

/// Отметка на карте: след, труп, шум.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Mark {
    pub t: f32,
    pub at: Cell,
    pub what: String,
}

/// Громкий звук изнутри здания: по нему ясен дом, а если слышали близко, то и этаж.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Heard {
    pub t: f32,
    pub site: usize,
    pub at: Cell,
}

/// Как в отметках назван шум: остальное — следы и трупы.
pub(crate) const NOISE: &str = "шум";
/// Дальше стольких клеток ошибки уже не ясно, в каком доме шумели.
const SURE: f32 = 7.0;
/// Нашли в соседнем доме не позже чем через столько секунд — туда он ушёл, не выходя на улицу.
const SLIP: f32 = 240.0;
/// С такой вероятности шум в доме улей приписывает человеку, а не городу.
const SELF: f32 = 0.2;
/// При такой вероятности встретить человека рядом с шумом улей верит ему наполовину.
const CITY: f32 = 0.01;

/// Пропущенное при сохранении — постоянная часть: после загрузки она считается по городу заново.
#[derive(Serialize, Deserialize)]
pub struct Knowledge {
    /// Насколько быстро человек проходит в соседнюю клетку: секунд на переход, NEVER — никак.
    #[serde(skip)]
    cross: Vec<[f32; 4]>,
    #[serde(skip)]
    pub sites: Vec<Site>,
    /// Куда из здания можно уйти, не выходя на улицу: соседнее здание и клетка за проходом.
    #[serde(skip)]
    pub links: Vec<Vec<(usize, Cell)>>,
    /// Здания вокруг клетки карты.
    #[serde(skip)]
    near: Vec<Vec<usize>>,
    /// От и до скольких клеток по каждой оси тянется город.
    #[serde(skip)]
    pub(crate) town: std::ops::Range<i32>,
    pub fields: Vec<Field>,
    /// Когда здание обыскали целиком.
    pub searched: Vec<Option<f32>>,
    pub marks: Vec<Mark>,
    /// Последний громкий звук изнутри дома: когда, в каком здании и где там.
    pub heard: Option<Heard>,
    pub habits: Habits,
    /// Доля необысканного по стаям на прошлом шаге: здание и остаток.
    left: Vec<Option<(usize, f32)>>,
    pub(crate) t: f32,
}

fn slot(x: i32, z: i32) -> usize {
    ((z / STEP).clamp(0, N as i32 - 1) as usize) * N + (x / STEP).clamp(0, N as i32 - 1) as usize
}
/// Середина клетки карты.
pub fn center(k: usize) -> V3 {
    [((k % N) as i32 * STEP + STEP / 2) as f32, (G + 1) as f32, ((k / N) as i32 * STEP + STEP / 2) as f32]
}
fn side(k: usize, d: usize) -> Option<usize> {
    let (x, z) = ((k % N) as i32 + SIDES[d].0, (k / N) as i32 + SIDES[d].1);
    ((0..N as i32).contains(&x) && (0..N as i32).contains(&z)).then_some(z as usize * N + x as usize)
}

impl Knowledge {
    pub fn new(c: &City, nav: &Nav) -> Self {
        let sites: Vec<Site> = c
            .places
            .iter()
            .map(|p| {
                let lure = match p.kind {
                    Kind::Hospital | Kind::Market | Kind::Mall => 3.0,
                    Kind::Shop | Kind::Grain => 2.5,
                    Kind::Police | Kind::Army | Kind::Gas | Kind::Garage | Kind::Service | Kind::Station | Kind::Bank => 1.6,
                    Kind::Factory | Kind::Yard => 0.6,
                    _ => 1.0,
                };
                let (a, b) = ((p.r.x0 - 4) / STEP, (p.r.z0 - 4) / STEP);
                let around = (b..=(p.r.z1 + 4) / STEP).flat_map(|z| (a..=(p.r.x1 + 4) / STEP).map(move |x| slot(x * STEP, z * STEP))).collect();
                Site { r: p.r, kind: p.kind, floors: p.floors, size: (p.r.w() * p.r.d() * p.floors.max(1)) as f32 / 1000.0, lure, around }
            })
            .collect();
        // Сколько пешеходных переходов между соседними клетками карты. Выбитые за партию окна не в счёт:
        // карта после загрузки должна получиться той же, что в начале.
        let mut links = vec![[0u32; 4]; N * N];
        for (i, a) in nav.cells[..nav.base()].iter().enumerate() {
            for (d, &n) in nav.near[i][..4].iter().enumerate() {
                if (n as usize) < nav.base() {
                    let b = nav.cells[n as usize];
                    if slot(a[0], a[2]) != slot(b[0], b[2]) {
                        links[slot(a[0], a[2])][d] += 1;
                    }
                }
            }
        }
        // Вода между клетками: вплавь можно, но медленно.
        let wet = |k: usize| {
            let m = center(k);
            (0..STEP).any(|i| c.w.get([m[0] as i32 - STEP / 2 + i, G, m[2] as i32]) == B::Water)
        };
        let wet: Vec<bool> = (0..N * N).map(wet).collect();
        let cross = (0..N * N)
            .map(|k| {
                std::array::from_fn(|d| match side(k, d) {
                    // Узкий проход замедляет, широкая улица нет.
                    Some(_) if links[k][d] >= 3 => STEP as f32 / RUN,
                    Some(_) if links[k][d] > 0 => STEP as f32 / RUN * 2.0,
                    Some(n) if wet[k] || wet[n] => STEP as f32 / SWIM,
                    _ => NEVER,
                })
            })
            .collect();
        let mut near = vec![vec![]; N * N];
        for (i, s) in sites.iter().enumerate() {
            for &k in &s.around {
                near[k].push(i);
            }
        }
        let searched = vec![None; sites.len()];
        let mut k = Knowledge { cross, sites, links: vec![], near, town: c.size.lo()..c.size.hi(), fields: vec![], searched, marks: vec![], heard: None, habits: Habits::default(), left: vec![], t: 0.0 };
        k.links = passages(&k, nav);
        k
    }

    /// Пока о человеке ничего не известно, он может быть в любом доме города.
    fn anywhere(&self) -> Field {
        let mut f = Field { out: vec![0.0; N * N], inn: self.sites.iter().map(|s| s.size.min(6.0) * s.lure).collect(), reach: vec![0.0; N * N], seen: None, news: 0.0 };
        for (k, o) in f.out.iter_mut().enumerate() {
            let m = center(k);
            *o = if self.town.contains(&(m[0] as i32)) && self.town.contains(&(m[2] as i32)) { 0.1 } else { 0.0 };
        }
        f.scale();
        f
    }

    /// Здание, внутри которого точка.
    pub fn site_at(&self, c: Cell) -> Option<usize> {
        self.near[slot(c[0], c[2])].iter().copied().find(|&i| self.sites[i].r.has(c[0], c[2]))
    }

    /// Соседние дома, от ближних к дальним, которые после времени t ещё не обыскивали.
    pub fn next_door(&self, site: usize, t: f32, r: f32) -> Vec<usize> {
        let p = self.sites[site].mid();
        let mut all: Vec<(f32, usize)> = self.sites.iter().enumerate().filter(|&(i, _)| i != site && self.searched[i].is_none_or(|s| s < t)).map(|(i, s)| (s.gap(p), i)).filter(|s| s.0 < r).collect();
        all.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        all.into_iter().map(|s| s.1).collect()
    }

    /// Вероятность, что этот человек не дальше r клеток от точки.
    pub fn within(&self, f: &Field, p: V3, r: f32) -> f32 {
        let out: f32 = (0..N * N).filter(|&k| f.out[k] > 0.0 && flat(center(k), p) < r).map(|k| f.out[k]).sum();
        let inn: f32 = self.sites.iter().zip(&f.inn).filter(|(s, v)| **v > 0.0 && s.gap(p) < r).map(|(_, v)| v).sum();
        out + inn
    }

    /// Новые события и новое время. floors — на каком одном этаже идёт обыск стаи, если приказан этаж.
    pub fn update(&mut self, v: &View, events: &[Event], floors: &[Option<i64>]) {
        while self.fields.len() < v.taken.len() {
            let f = self.anywhere();
            self.fields.push(f);
        }
        for e in events {
            self.learn(v, e, floors);
        }
        for k in 0..self.fields.len() {
            let s = v.horde.seen[k];
            if v.time - s.t < 1.0 {
                self.point(k, cell(s.at), s.t);
                self.fields[k].seen = Some(Contact { t: s.t, at: cell(s.at), dir: s.dir, now: true });
            } else if let Some(c) = &mut self.fields[k].seen {
                c.now = v.time - c.t < 3.0;
            }
        }
        while self.t + 1.0 <= v.time {
            self.t += 1.0;
            for k in 0..self.fields.len() {
                if !v.taken[k] {
                    self.spread(k);
                    self.look(v, k);
                    self.fields[k].scale();
                }
            }
            self.search(v, floors);
            self.habits.fade(self.t);
        }
    }

    fn learn(&mut self, v: &View, e: &Event, floors: &[Option<i64>]) {
        let t = v.time;
        let mut mark = |at: Cell, what: &str| {
            self.marks.push(Mark { t, at, what: what.into() });
            if self.marks.len() > 40 {
                self.marks.remove(0);
            }
        };
        match e {
            Event::Sight { who, at, .. } => {
                let site = self.site_at(*at);
                let was = self.fields[*who].seen.filter(|s| t - s.t < SLIP).and_then(|s| self.site_at(s.at));
                if let (Some(a), Some(b)) = (was, site) {
                    self.habits.slips += u32::from(self.links[a].iter().any(|l| l.0 == b));
                }
                self.point(*who, *at, t);
                self.fields[*who].seen = Some(Contact { t, at: *at, dir: [0.0; 2], now: true });
                self.habits.meet(site.map(|i| (self.sites[i].kind, self.sites[i].floors)), *at, t);
                match site {
                    Some(i) => self.habits.home(i, t),
                    None => self.habits.road(*at, t),
                }
            }
            Event::Lost { who, at, dir } => {
                self.point(*who, *at, t);
                self.fields[*who].seen = Some(Contact { t, at: *at, dir: *dir, now: false });
            }
            // Громкий звук мог быть и приманкой, поэтому верят ему не до конца.
            Event::Noise { quiet, at, err, .. } => {
                if !quiet {
                    mark(*at, NOISE);
                    if let Some(site) = self.site_at(*at).filter(|_| *err <= SURE) {
                        let h = Heard { t, site, at: *at };
                        self.heard = Some(h);
                        self.habits.noise(h);
                    }
                }
                // Мог шуметь и сам город. Чем меньше шансов, что человек успел туда дойти, тем меньше веры.
                let r = err + 12.0;
                // Шаги в доме, где он и так скорее всего: он там живёт.
                if let Some(i) = self.site_at(*at).filter(|&i| *err <= SURE && self.fields.iter().any(|f| f.inn[i] > SELF)) {
                    self.habits.home(i, t);
                }
                let there = self.fields.iter().map(|f| self.within(f, mid(*at), r + 40.0)).fold(0.0, f32::max);
                self.hint(t, *at, r, if *quiet { 0.6 } else { 0.8 } * there / (there + CITY));
            }
            Event::Motor { at, on } => {
                if *on {
                    mark(*at, "завели самолёт");
                    self.hint(t, *at, 12.0, 0.9);
                }
            }
            // Когда человек оставил след, неизвестно: он мог уйти далеко.
            Event::Trace { at, what, .. } => {
                mark(*at, what);
                self.hint(t, *at, 60.0, 0.5);
            }
            Event::Silent { at, .. } => {
                mark(*at, "здесь убили тело");
                self.hint(t, *at, 12.0, 0.9);
            }
            Event::Corpse { at, age, .. } => {
                mark(*at, "труп нашего тела");
                self.hint(t, *at, (age * 3.0).clamp(12.0, 150.0), if *age < 40.0 { 0.85 } else { 0.5 });
            }
            Event::Done { search: true, place: Some(p), g, .. } if floors.get(*g).copied().flatten().is_none() => {
                self.searched[*p] = Some(t);
                self.habits.checked(*p, t);
            }
            Event::Done { .. } | Event::Fled { .. } => {}
        }
    }

    /// Человека k видно здесь.
    fn point(&mut self, k: usize, at: Cell, t: f32) {
        let inside = self.site_at(at);
        let f = &mut self.fields[k];
        f.out.fill(0.0);
        f.inn.fill(0.0);
        f.reach.fill(NEVER);
        let s = slot(at[0], at[2]);
        f.reach[s] = t;
        f.news = t;
        match inside {
            Some(i) => {
                f.inn[i] = 0.9;
                f.out[s] = 0.1;
            }
            None => f.out[s] = 1.0,
        }
    }

    /// Весть о человеке без имени: шум, след, труп. Относится к тому, кто и так вероятнее всего рядом.
    /// w — насколько ей верят, r — на сколько клеток вокруг он может быть.
    fn hint(&mut self, t: f32, at: Cell, r: f32, w: f32) {
        let p = mid(at);
        let mut best: Option<(f32, usize)> = None;
        for (k, f) in self.fields.iter().enumerate() {
            if f.seen.is_some_and(|s| s.now) {
                continue;
            }
            let v = self.within(f, p, r + 40.0);
            if best.is_none_or(|b| v > b.0) {
                best = Some((v, k));
            }
        }
        let Some((_, k)) = best else { return };
        let out: Vec<(usize, f32)> = (0..N * N).map(|s| (s, flat(center(s), p))).filter(|s| s.1 < r + STEP as f32 / 2.0 && self.cross[s.0].iter().any(|c| *c < NEVER)).map(|(s, d)| (s, 1.0 / (8.0 + d))).collect();
        let inn: Vec<(usize, f32)> = self.sites.iter().enumerate().map(|(i, s)| (i, s.gap(p))).filter(|s| s.1 < r).map(|(i, d)| (i, 3.0 * self.sites[i].lure * self.sites[i].size.clamp(0.3, 3.0) / (8.0 + d))).collect();
        let sum: f32 = out.iter().chain(&inn).map(|v| v.1).sum();
        if sum <= 0.0 {
            return;
        }
        let f = &mut self.fields[k];
        f.out.iter_mut().chain(&mut f.inn).for_each(|v| *v *= 1.0 - w);
        for (s, v) in out {
            f.out[s] += w * v / sum;
            f.reach[s] = f.reach[s].min(t);
        }
        for (i, v) in inn {
            f.inn[i] += w * v / sum;
        }
        f.news = t;
    }

    /// Секунда жизни человека: идёт по улицам, заходит в дома, выходит из них.
    fn spread(&mut self, k: usize) {
        let t = self.t;
        let f = &mut self.fields[k];
        let flee = f.seen.filter(|s| t - s.t < FLEE && math::hypot(s.dir[0], s.dir[1]) > 0.4).map(|s| {
            let l = math::hypot(s.dir[0], s.dir[1]);
            [s.dir[0] / l, s.dir[1] / l]
        });
        let (out, inn) = (f.out.clone(), f.inn.clone());
        for c in 0..N * N {
            let m = out[c];
            if m < 1e-7 {
                continue;
            }
            let mut gone = 0.0;
            for d in 0..4 {
                let cross = self.cross[c][d];
                let Some(n) = side(c, d).filter(|_| cross < NEVER) else { continue };
                let due = f.reach[c] + cross;
                if due > t {
                    continue;
                }
                f.reach[n] = f.reach[n].min(due);
                // За секунду уходит доля, обратная времени перехода; беглец держит направление.
                let bias = flee.map_or(1.0, |v| (1.0 + 1.5 * (v[0] * SIDES[d].0 as f32 + v[1] * SIDES[d].1 as f32)).max(0.1));
                let v = m * 0.3 / cross * bias;
                f.out[n] += v;
                gone += v;
            }
            let lure: f32 = self.near[c].iter().map(|&i| self.sites[i].lure * self.sites[i].size.min(3.0)).sum();
            if lure > 0.0 {
                let enter = m * 0.05;
                for &i in &self.near[c] {
                    f.inn[i] += enter * self.sites[i].lure * self.sites[i].size.min(3.0) / lure;
                }
                gone += enter;
            }
            f.out[c] -= gone;
        }
        for (i, s) in self.sites.iter().enumerate() {
            if inn[i] < 1e-7 {
                continue;
            }
            // Большой дом обыскивают дольше.
            let v = inn[i] / (60.0 + 25.0 * s.floors as f32).min(240.0);
            // Выйти можно только туда, куда человек уже мог дойти: дом не переносит на другую улицу.
            let mut doors = s.around.iter().filter(|&&c| f.reach[c] <= t).count();
            if doors == 0 {
                s.around.iter().for_each(|&c| f.reach[c] = t);
                doors = s.around.len();
            }
            f.inn[i] -= v;
            for &c in s.around.iter().filter(|&&c| f.reach[c] <= t) {
                f.out[c] += v / doors as f32;
            }
        }
    }

    /// Где стоят тела и никого не видят, человека скорее всего нет.
    fn look(&mut self, v: &View, k: usize) {
        let light = 0.35 + 0.65 * v.sun;
        let f = &mut self.fields[k];
        for b in v.horde.bodies.iter().filter(|b| b.alive() && !b.asleep) {
            let c = cell(b.p);
            let s = slot(c[0], c[2]);
            match self.near[s].iter().copied().find(|&i| self.sites[i].r.has(c[0], c[2])) {
                Some(i) => f.inn[i] *= 1.0 - (0.02 / self.sites[i].size.max(0.3)).min(0.05),
                None => {
                    f.out[s] *= 1.0 - 0.12 * light;
                    for d in 0..4 {
                        if let Some(n) = side(s, d) {
                            f.out[n] *= 1.0 - 0.05 * light;
                        }
                    }
                }
            }
        }
    }

    /// Обыск: чем меньше осталось осмотреть, тем меньше шансов, что человек внутри.
    fn search(&mut self, v: &View, floors: &[Option<i64>]) {
        self.left.resize(v.horde.groups.len(), None);
        for (g, gr) in v.horde.groups.iter().enumerate() {
            let now = match (&gr.task, gr.place) {
                (Task::Search { left, total }, Some(p)) => Some((p, left.len() as f32 / (*total).max(1) as f32)),
                // Обыск закончен: стая осталась сторожить.
                (Task::Guard, Some(p)) if gr.arrived => self.left[g].filter(|l| l.0 == p).map(|_| (p, 0.0)),
                _ => None,
            };
            if let (Some((p, a)), Some((q, b))) = (self.left[g], now)
                && p == q && b < a {
                    // Один этаж из пяти — пятая часть дома.
                    let part = if floors.get(g).copied().flatten().is_some() { 1.0 / self.sites[p].floors.max(1) as f32 } else { 1.0 };
                    let k = 1.0 - part * (1.0 - (b + 0.15) / (a + 0.15));
                    self.fields.iter_mut().for_each(|f| f.inn[p] *= k);
                }
            self.left[g] = now.filter(|n| n.1 > 0.0);
        }
    }

    /// Вернуть загруженной карте постоянную часть. Ошибка — карта от другого города или числа людей.
    pub(crate) fn restore(&mut self, fresh: Knowledge, humans: usize) -> Result<(), String> {
        let n = fresh.sites.len();
        let fits = self.searched.len() == n
            && self.fields.len() <= humans
            && self.fields.iter().all(|f| f.out.len() == N * N && f.reach.len() == N * N && f.inn.len() == n)
            && self.left.iter().flatten().all(|l| l.0 < n)
            && self.habits.fits(n)
            && self.heard.is_none_or(|h| h.site < n);
        if !fits {
            return Err("память улья не подходит к этой партии".into());
        }
        (self.cross, self.sites, self.links, self.near, self.town) = (fresh.cross, fresh.sites, fresh.links, fresh.near, fresh.town);
        Ok(())
    }

    /// Сверка карты знаний.
    pub fn digest(&self, d: &mut Digest) {
        for f in &self.fields {
            f.out.iter().chain(&f.inn).for_each(|v| d.f(*v));
        }
        self.searched.iter().for_each(|s| d.f(s.unwrap_or(-1.0)));
        self.marks.iter().for_each(|m| d.v3(mid(m.at)));
    }
}

impl Field {
    /// Сумма вероятностей снова единица.
    fn scale(&mut self) {
        let sum: f32 = self.out.iter().chain(&self.inn).sum();
        if sum > 1e-9 {
            self.out.iter_mut().chain(&mut self.inn).for_each(|v| *v /= sum);
        }
    }
}

/// Расстояние по плоскости.
pub fn flat(a: V3, b: V3) -> f32 {
    math::hypot(a[0] - b[0], a[2] - b[2])
}
