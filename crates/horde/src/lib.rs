//! Тела улья: стаи, их задания, зрение, слух, погоня, следы и двери.
//! Здесь только рефлексы и исполнение заданий. Стратегию (куда послать стаю) решает разум в крейте `hive`.
//!
//! С игрой крейт связан узко: игра каждый кадр даёт список людей (`Human`) и окружение (`Env`),
//! улей отвечает событиями для разума, вспышками для графики и ударами по людям.
mod body;
mod craft;
mod crowd;
mod echo;
mod grow;
mod lairs;
mod news;
mod pack;
mod path;
mod plan;
mod peek;
mod ring;
mod save;
#[cfg(test)]
mod scenes;
mod sense;
mod sleep;
mod tuning;
mod ways;

pub use body::{Body, Mode, Side};
pub use craft::{CRAFTS, Craft, Crafts};
pub use echo::{Act, Acts, Hearing, Marks, Muffle};
pub use pack::{Group, Order, Task};
pub use path::{around, ledge};
pub use peek::Whisper;
pub use plan::{Gate, Lamp, Plan, Stage};
use plan::{Flee, Role};
pub use save::{Flow, Trails};
pub use sleep::Sleeper;
pub use ways::{Exit, gate, gates, lurk, outdoor, stair, ways};
pub use tuning::{BREEDS, Breed, Breeds, Eyes, Growth, Lair, Make, Pace, Reflex, Tuning};
use path::{hound, leads, reach, shut, stroll, yard};

use citygen::City;
use news::{News, Note};
use serde::{Deserialize, Serialize};
use world::*;

/// Стай в начале партии при обычной плотности.
pub const GROUPS: usize = 40;
/// Тел в стае.
pub const PER: usize = 8;
/// Каждая такая клетка вокруг стаи — место, где может стоять её тело: 40 мест занимают круг клеток в двенадцать.
pub(crate) const SPREAD: usize = 9;
/// Последняя ступень умения: дальше улей не учится.
pub const TOP: u32 = 6;
/// Не реже чем раз в столько секунд стая без приказа перебирается на соседнюю улицу.
pub(crate) const DRIFT: f32 = 110.0;
/// Кто стоит так близко к подстреленному в толпе у самолёта, тоже срывается с места.
const BESIDE: f32 = 2.5;
/// Сколько секунд тело стоит там, где упал человек.
pub const WATCH: f32 = 25.0;

/// Что улей узнаёт и передаёт разуму. Всё это дошло от тел: чего тела не заметили, того здесь нет.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Event {
    Sight { who: usize, g: usize, at: Cell, slime: bool, gun: bool },
    Lost { who: usize, at: Cell, dir: [f32; 2] },
    /// at — где, как показалось услышавшему: на расстоянии он ошибается, err — насколько клеток может быть мимо.
    Noise { what: String, quiet: bool, at: Cell, g: usize, near: bool, err: f32 },
    Trace { g: usize, at: Cell, what: String },
    /// Тело убили, пока оно передавало, что видит человека (told). Об остальных убитых улей узнаёт по трупам.
    Silent { g: usize, at: Cell, told: bool },
    /// Стая нашла убитое тело. age — сколько секунд назад его убили.
    Corpse { g: usize, at: Cell, age: f32 },
    /// Завели самолёт (on) или он заглох. Это улей узнаёт сразу и весь: мотор слышно всему городу.
    Motor { at: Cell, on: bool },
    /// Стая отошла из драки, которую проигрывала. at — где дрались, left — сколько тел в ней осталось. Соберётся и вернётся сама.
    Fled { g: usize, at: Cell, left: usize },
    /// place — здание из приказа.
    Done { g: usize, what: String, search: bool, place: Option<usize> },
}
impl Event {
    /// Нужно сообщить разуму сразу, а не в плановом донесении.
    pub fn urgent(&self) -> bool {
        match self {
            Event::Done { .. } => false,
            Event::Noise { quiet, .. } => !quiet,
            _ => true,
        }
    }
}

/// Человек глазами улья. Игра собирает это каждый кадр из своих игроков.
#[derive(Clone, Copy, Debug)]
pub struct Human {
    pub p: V3,
    pub eye: V3,
    /// Насколько заметен: темнота, поза, вода (считает игра). От этого зависит, как быстро его узнают.
    pub vis: f32,
    /// С какого расстояния его можно разглядеть, в клетках (считает игра).
    pub far: f32,
    /// Куда смотрят тела: стоящего видно, если открыта голова или грудь; присевший и лежащий показывают только грудь,
    /// поэтому укрытие высотой в клетку их прячет.
    pub aim: [V3; 2],
    /// Измазан слизью: улей принимает за своего.
    pub slime: bool,
    /// Бежит или машет оружием: слизь уже не спасает.
    pub loud: bool,
    /// На сколько клеток слышно его шаги прямо сейчас: 0, если стоит, крадётся или ползёт. По ним человека держат слепые.
    pub steps: f32,
    pub gun: bool,
    pub alive: bool,
    /// Упал, но товарищ ещё может поднять: не трогают, но стоят рядом.
    pub lying: bool,
}

/// Где улей последний раз видел человека.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Sighting {
    pub at: V3,
    pub t: f32,
    pub dir: [f32; 2],
}
impl Default for Sighting {
    fn default() -> Self {
        Sighting { at: [0.0; 3], t: -999.0, dir: [0.0; 2] }
    }
}

/// След, по которому видно, что здесь был человек.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Clue {
    /// Выбитое окно.
    Window,
    /// С двери или окна сняли доски.
    Boards,
    Blood,
    /// Стреляные гильзы.
    Shells,
    /// Дыра в стене или снятая решётка.
    Breach,
}
impl Clue {
    pub fn name(self) -> &'static str {
        match self {
            Clue::Window => "выбитое окно",
            Clue::Boards => "снятые доски",
            Clue::Blood => "свежая кровь",
            Clue::Shells => "стреляные гильзы",
            Clue::Breach => "пролом",
        }
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Mark {
    pub kind: Clue,
    pub at: Cell,
    /// Когда оставлен.
    pub t: f32,
}

/// Кровь высыхает и больше никуда не ведёт.
const DRY: f32 = 600.0;
/// Больше следов не помнят: самые старые затаптывают.
const MARKS: usize = 120;

impl Traces {
    /// Человек оставил след. Рядом с таким же нового не видно, он только освежает старый.
    pub fn leave(&mut self, kind: Clue, at: Cell, t: f32) {
        if let Some(m) = self.marks.iter_mut().find(|m| m.kind == kind && dist(mid(m.at), mid(at)) < 3.0) {
            m.t = t;
            return;
        }
        if self.marks.len() >= MARKS {
            self.marks.remove(0);
        }
        self.marks.push(Mark { kind, at, t });
    }
}

/// Следы людей, которые тела ещё не заметили.
#[derive(Default, Serialize, Deserialize)]
pub struct Traces {
    /// Двери, которые открыл человек. Улей свои закрывает.
    pub doors: Vec<Cell>,
    /// Обысканные ящики.
    pub boxes: Vec<Cell>,
    /// Что ещё осталось после человека.
    pub marks: Vec<Mark>,
    /// Где люди готовят побег: машина или самолёт, в который уже что-то поставили.
    pub work: Option<Cell>,
}

/// Всё, что улей читает и меняет в игре за один вызов.
pub struct Env<'a> {
    pub city: &'a mut City,
    pub nav: &'a Nav,
    /// Шаги от старта по графу: FAR — туда с улиц не дойти.
    pub links: &'a [u16],
    /// Прочность заколоченных и запертых дверей.
    pub boards: &'a mut Map<Cell, f32>,
    pub rng: &'a mut Rng,
    pub events: &'a mut Vec<Event>,
    pub fx: &'a mut Vec<(Fx, V3)>,
    pub time: f32,
    /// Числа поведения тел.
    pub tune: &'a Tuning,
}

/// Поле шагов до места сбоку от человека: туда идёт обход.
#[derive(Default, Serialize, Deserialize)]
struct Way {
    #[serde(with = "save::sparse")]
    field: Vec<u16>,
    at: u32,
}

/// Поле шагов до человека, за которым гонятся.
#[derive(Serialize, Deserialize)]
struct Chase {
    #[serde(with = "save::sparse")]
    field: Vec<u16>,
    at: u32,
    t: f32,
    /// Где его в последний раз видел кто-то из погони. Дальше этого места погоня не знает ничего.
    last: Option<V3>,
    /// Слева и справа от него.
    sides: [Way; 2],
    /// Секунд до пересчёта обхода.
    turn: f32,
    /// Дорога в дом другим входом. Пусто, если такого нет или улей ещё не умеет заходить с двух сторон.
    back: Way,
    /// Входы дома, где сидит человек: номер дома и клетки каждого входа. Ищутся один раз за погоню.
    doors: Option<(usize, Vec<Vec<u32>>)>,
    /// Который из них занимает погоня, идущая в лоб.
    front: Option<usize>,
    /// Сколько секунд у двери уже шумят, не торопясь её выломать, до какого времени надо ещё и надо ли сейчас.
    din: f32,
    until: f32,
    stall: bool,
    /// Когда в этой драке падали тела и когда человека достали в последний раз.
    fallen: Vec<f32>,
    bite: f32,
    /// Где и когда человек последний раз заметно сдвинулся.
    anchor: V3,
    moved: f32,
}
impl Chase {
    fn new() -> Self {
        Chase { field: vec![], at: NONE, t: 0.0, last: None, sides: Default::default(), turn: 0.0, back: Way::default(), doors: None, front: None, din: 0.0, until: 0.0, stall: false, fallen: vec![], bite: -999.0, anchor: [0.0; 3], moved: 0.0 }
    }
}

/// Удар человека по телу.
pub struct Strike {
    pub dead: bool,
}

#[derive(Default, Serialize, Deserialize)]
pub struct Horde {
    pub bodies: Vec<Body>,
    pub groups: Vec<Group>,
    /// Спящие в домах, пока рядом нет людей.
    pub sleepers: Vec<Sleeper>,
    /// Стая, в которой числятся спящие тела.
    dorm: Option<usize>,
    /// Который это шаг партии.
    tick: u32,
    /// По номеру игрока.
    pub seen: Vec<Sighting>,
    pub traces: Traces,
    /// Двери, которые тела открыли и скоро закроют за собой.
    doors: Vec<(Cell, f32)>,
    /// По номеру игрока.
    chase: Vec<Chase>,
    /// Чему улей научился. Менять через `Horde::learn`.
    pub crafts: Crafts,
    /// Свет, который улей может погасить: ставит игра через `light_up`, погашенного здесь нет.
    pub lamps: Vec<Lamp>,
    /// Что тела сейчас передают улью.
    notes: Vec<Note>,
    /// Сколько шумов уже передано: номер следующего.
    noises: u32,
    noise_t: f32,
    /// Сколько стай уже прибыло за партию.
    grown: u32,
    /// Сколько тел было в начале партии: больше их не становится.
    first: u32,
    /// 0 днём, 1 ночью: от этого зависит, кто придёт в новой стае. Ставит игра перед каждым шагом.
    #[serde(skip)]
    pub night: f32,
    /// Ступень умения улья: день партии, от 1 до 6. От неё зависит, насколько умело стая исполняет приказ. Ставит игра перед каждым шагом.
    #[serde(skip)]
    pub skill: u32,
    /// Идёт приступ к самолёту: ведёт его разум (`rush.rs` в hive), и до взлёта считаные минуты. Стаи не отходят, не загоняют
    /// и никого не оставляют ждать, а мешающий свет ломает каждый, кто рядом. Ставит игра перед каждым шагом.
    #[serde(skip)]
    pub rush: bool,
    /// Где горит на полу: дым над огнём закрывает людей. Ставит игра перед каждым шагом.
    #[serde(skip)]
    pub smoke: Vec<V3>,
    /// Приказы после прошлого шага: их забирает запись партии. Менять улей снаружи можно только приказами.
    #[serde(skip)]
    pub said: Vec<Order>,
    /// Узлы A* на этот шаг.
    budget: i32,
    /// Дороги, которых не нашлось: откуда, куда и до какого времени их не ищут снова.
    pub(crate) vain: Vec<(u32, u32, f32)>,
    /// Сколько стай ещё могут начать считать дорогу на этом шаге: поле шагов занимает мегабайты, сотня сразу заметна как рывок.
    roads: i32,
    /// Рабочая память поиска пути: между шагами в ней ничего нужного нет.
    #[serde(skip)]
    maze: path::Maze,
    /// Рабочая память звука, такая же.
    #[serde(skip)]
    echo: echo::Echo,
    /// Клетка и тело погони, которое в ней стоит или уже шагает в неё. Собирается заново каждый шаг.
    #[serde(skip)]
    held: Map<u32, usize>,
    /// Какая стая считает маршрут до этой клетки. На один шаг.
    #[serde(skip)]
    ahead: Map<u32, usize>,
}

impl Horde {
    /// Расставляет стаи по городу: часть в гнёздах, остальные по улицам подальше от старта.
    /// groups — сколько стай, обычно `GROUPS`; жильцы больницы и других таких мест сверх них.
    pub fn populate(&mut self, env: &mut Env, start: V3, groups: usize) {
        let size = env.city.size;
        for g in 0..groups {
            let r = &mut *env.rng;
            let nest = env.city.nests.get(g * 3).filter(|n| g < 12 && dist(mid(**n), start) > 60.0).and_then(|n| env.nav.at(*n)).filter(|&n| env.links[n as usize] != FAR);
            // Когда стай много, места на всех не хватает: чем дольше ищем, тем ближе друг к другу их ставим.
            let mut gap = 45.0f32;
            let at = loop {
                if let Some(n) = nest {
                    break n;
                }
                gap *= 0.9999;
                let c = if g % 8 == 7 { [r.range(20, NX - 20), G + 1, r.range(20, NZ - 20)] } else { [r.range(size.lo(), size.hi()), G + 1, r.range(size.lo(), size.hi())] };
                if let Some(n) = env.nav.at(c).filter(|&n| env.links[n as usize] != FAR)
                    && dist(mid(c), start) > 45.0 && self.groups.iter().all(|o| o.spots.first().is_none_or(|&q| dist(mid(env.nav.cells[q as usize]), mid(c)) > gap.min(40.0))) {
                        break n;
                    }
            };
            // Одни бродят вдвоём, другие толпой.
            let n = [5, 3, 10, 7, 2, 9, 6, 12][g % 8];
            self.pack(env, at, if nest.is_some() { Task::Ambush } else { Task::Rest }, n);
        }
        self.settle(env, start, groups as f32 / (GROUPS as f32 * size.share()));
        // Спящих кладут после: стаи замещают убитых, а не их.
        self.first = self.bodies.len() as u32;
        self.lull(env, start, groups as f32 / GROUPS as f32);
    }

    /// Места стаи у клетки at.
    fn ground(env: &Env, at: u32, task: &Task) -> Vec<u32> {
        if matches!(task, Task::Ambush) { around(env.nav, at, PER * 5, 3) } else { yard(&env.city.w, env.nav, at, PER * 5, SPREAD) }
    }

    /// Новая стая у клетки at.
    fn pack(&mut self, env: &mut Env, at: u32, task: Task, size: usize) {
        let (g, spots) = (self.groups.len(), Self::ground(env, at, &task));
        let mix = env.tune.breeds.mix(env.city, mid(env.nav.cells[at as usize]), self.night);
        for k in 0..size {
            let n = spots[(k * 7) % spots.len()];
            let breed = Breeds::pick(&mix, env.rng);
            self.bodies.push(Body::new(mid(env.nav.cells[n as usize]), g, n, env.rng).of(breed, env.tune));
        }
        let mut group = Group::new(task, String::new(), spots, None, true);
        group.drift = env.rng.f() * DRIFT;
        self.groups.push(group);
    }

    /// Новый человек в партии: место в списках «где видели» и «поле погони».
    pub fn join(&mut self) {
        self.seen.push(Sighting::default());
        self.chase.push(Chase::new());
    }

    pub fn count(&self, g: usize) -> usize {
        self.bodies.iter().filter(|b| b.group == g && b.alive()).count()
    }
    /// Сколько тел в стае, как думает улей: ненайденные убитые для него ещё живы, а о спящих он не знает.
    pub fn felt(&self, g: usize) -> usize {
        self.bodies.iter().filter(|b| b.group == g && !b.asleep && (b.alive() || b.missed)).count()
    }
    /// Сколько тел гонится за людьми.
    pub fn hunted(&self) -> usize {
        self.bodies.iter().filter(|b| b.mode == Mode::Chase).count()
    }
    /// Сколько тел гонится за этим человеком.
    pub fn hunting(&self, who: usize) -> usize {
        self.bodies.iter().filter(|b| b.mode == Mode::Chase && b.target == Some(who)).count()
    }
    pub fn node_of(&self, nav: &Nav, i: usize) -> Cell {
        nav.cells[self.bodies[i].node as usize]
    }
    /// Поставить тело i на клетку графа node и пустить в погоню за человеком who, которого оно видит. Для проверок.
    pub fn put(&mut self, i: usize, p: V3, node: u32, who: usize) {
        let b = &mut self.bodies[i];
        (b.p, b.node, b.aware, b.saw) = (p, node, 1.0, Some(p));
        // Средняя скорость: проверка не зависит от того, какое тело попалось.
        b.pace = 1.0;
        // Только что заметило: иначе тело, которое случайно стоит спиной, теряет человека на первом же шаге.
        (b.sees, b.since) = (true, 0.0);
        // Кому нужен другой вид, тот ставит его после.
        b.breed = Breed::Plain;
        b.hunt(i, who, 0.0);
    }
    /// Мёртвое тело рядом с точкой.
    pub fn corpse(&self, p: V3, r: f32) -> Option<usize> {
        (0..self.bodies.len()).find(|&i| !self.bodies[i].alive() && dist(self.bodies[i].p, p) < r)
    }

    /// Шаг улья после ходов людей: тела смотрят, гонятся, исполняют задания, закрывают двери.
    /// Возвращает удары по людям: (номер, урон) в порядке ударов.
    pub fn step(&mut self, env: &mut Env, humans: &[Human], dt: f32) -> Vec<(usize, f32)> {
        self.said.clear();
        self.tick = self.tick.wrapping_add(1);
        // Умение растёт по дням. Приём, которому разум научил раньше срока, остаётся.
        self.crafts = self.crafts.and(Crafts::level(self.skill.saturating_sub(1) as usize));
        self.stir(env, humans);
        self.roam(env, dt);
        self.tactics(env, humans, dt);
        let mut hits = vec![];
        self.bodies_step(env, humans, dt, &mut hits);
        self.rouse(env);
        self.deliver(env, dt);
        self.close_doors(env, humans, dt);
        hits
    }

    /// В графе появились новые пути (окно): погоня пересчитает дорогу, даже если человек стоит на месте.
    pub fn new_paths(&mut self) {
        self.vain.clear();
        for c in &mut self.chase {
            c.field.clear();
            c.sides.iter_mut().for_each(|s| s.field.clear());
            c.back.field.clear();
            c.doors = None;
            (c.t, c.turn) = (0.0, 0.0);
        }
    }

    /// Человек закрыл дверь: следа больше нет, и тела её не закрывают.
    pub fn door_closed(&mut self, c: Cell) {
        self.traces.doors.retain(|d| *d != c);
        self.doors.retain(|d| d.0 != c);
    }

    /// Человек ударил тело. stealth — удар оружием без шума: со спины такой убивает сразу.
    /// daze — во сколько раз дольше обычного тело приходит в себя.
    pub fn strike(&mut self, i: usize, dmg: f32, stealth: bool, daze: f32, env: &mut Env) -> Strike {
        let b = &mut self.bodies[i];
        // Со спины, пока тело ничего не заметило.
        let quiet = stealth && b.aware < 0.5;
        b.hp -= if quiet { 100.0 } else { dmg };
        // Удар сбивает замах, но не подряд: иначе одно тело в дверях можно было бы держать оглушённым, сколько хватит сил.
        if b.stun <= -body::STEADY || quiet {
            b.stun = b.stun.max(0.55 * daze * env.tune.breeds.of(b.breed).daze);
        }
        b.aware = b.aware.max(if quiet { 0.0 } else { 0.8 });
        b.asleep = false;
        let (at, dead, g) = (b.p, b.hp <= 0.0, b.group);
        env.fx.push((Fx::Hit, at));
        let foe = b.target;
        // Засаду выдали выстрелом: прятаться больше незачем. Загонщики, получив отпор, бросаются.
        if self.poised(i) {
            // Толпа у самолёта ждёт своей минуты: на выстрел срываются тот, в кого попали, и кто стоит вплотную к нему.
            for k in 0..self.bodies.len() {
                if dist(self.bodies[k].p, at) < BESIDE && self.poised(k) {
                    self.bodies[k].aware = 1.0;
                }
            }
        } else {
            self.groups[g].roused = 25.0;
        }
        if dead {
            if let Some(k) = foe {
                self.chase[k].fallen.push(env.time);
            }
            self.leave(i);
            let b = &mut self.bodies[i];
            b.mode = Mode::Dead;
            // Убитый на лестнице падает вниз.
            let mut c = cell(b.p);
            while c[1] > 1 && !env.city.w.get([c[0], c[1] - 1, c[2]]).solid() {
                c[1] -= 1;
                b.p[1] = c[1] as f32;
            }
            // Замах убитого не считается: иначе он навсегда занимал бы место среди бьющих.
            (b.hit, b.target) = (0.0, None);
            b.since = env.time;
            // Если тело не успело передать, что видит человека, улей узнает о потере только по трупу.
            b.missed = !b.told;
            if b.told {
                env.events.push(Event::Silent { g, at: cell(at), told: true });
            }
        }
        Strike { dead }
    }

    /// Телу перебили ногу: k — насколько, 1 — волочит. Дальше оно хромает до конца.
    pub fn maim(&mut self, i: usize, k: f32) {
        let b = &mut self.bodies[i];
        b.lame = (b.lame + k).min(1.0);
    }

    /// Сверка состояния тел.
    pub fn digest(&self, d: &mut Digest) {
        for b in &self.bodies {
            d.v3(b.p);
            for v in [b.yaw, b.hp, b.aware, b.lame] {
                d.f(v);
            }
            d.put(b.group as u64 | (b.asleep as u64) << 32);
            d.put(match b.mode {
                Mode::Duty => 1,
                Mode::Look { at, .. } => 2 + ((at as u64) << 8),
                Mode::Chase => 3,
                Mode::Dead => 4,
            });
        }
        d.put(self.groups.len() as u64);
        d.put(self.sleepers.len() as u64);
        self.digest_plans(d);
    }

    /// Тела закрывают за собой двери, которые открыли сами, если в проёме никого нет.
    fn close_doors(&mut self, env: &mut Env, humans: &[Human], dt: f32) {
        self.doors.iter_mut().for_each(|d| d.1 -= dt);
        while let Some(k) = self.doors.iter().position(|d| d.1 <= 0.0) {
            let (c, _) = self.doors.swap_remove(k);
            let busy = humans.iter().any(|h| h.alive && dist(mid(c), h.p) < 1.3) || self.bodies.iter().any(|b| b.alive() && dist(b.p, mid(c)) < 1.1);
            if busy {
                self.doors.push((c, 0.5));
            } else if env.city.w.get(c).ajar() {
                env.city.w.set_door(c, env.city.w.get(c).closed());
                self.traces.doors.retain(|d| *d != c);
            }
        }
    }
}

pub(crate) fn turn_to(a: f32, b: f32, max: f32) -> f32 {
    let mut d = (b - a) % std::f32::consts::TAU;
    if d > std::f32::consts::PI {
        d -= std::f32::consts::TAU
    }
    if d < -std::f32::consts::PI {
        d += std::f32::consts::TAU
    }
    a + d.clamp(-max, max)
}
pub(crate) fn yaw_to(a: V3, b: V3) -> f32 {
    math::atan2(-(b[0] - a[0]), -(b[2] - a[2]))
}
