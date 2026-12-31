//! Как стая исполняет приказ хитростью: штурм с двух сторон, засада молча, ложный уход, загон, отход из безнадёжной драки, свет.
//!
//! Чему улей научился, лежит в `Horde::crafts`. Без приёмов здесь ничего не происходит, и партия идёт как раньше.
//! Всё это знают только сами тела: где человек, стая берёт из того, что видела или слышала.
use crate::*;

/// Вход в место: клетка прохода и место снаружи, где перед ним встают.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Gate {
    pub at: u32,
    pub post: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Stage {
    /// Расходятся по местам снаружи.
    Close,
    /// Одни шумят у двери, другие входят с другой стороны.
    Knock,
    /// Все внутри, обыск.
    Sweep,
}

/// Как стая исполняет задание, если умеет больше, чем просто прийти.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Plan {
    /// Штурм: задание — обыск. Несколько стай у одного дома делят входы и выходы.
    Storm {
        gates: Vec<Gate>,
        stair: Option<u32>,
        stage: Stage,
        /// Секунд на этой ступени.
        t: f32,
        /// Вход, у которого шумят: номер в gates.
        loud: usize,
    },
    /// Засада: куда смотрят из укрытия.
    Lurk { watch: u32 },
    /// Гонят человека к этой клетке. t — сколько ещё.
    Drive { to: u32, t: f32 },
}
impl Plan {
    pub fn storm(gates: Vec<Gate>, stair: Option<u32>) -> Self {
        Plan::Storm { gates, stair, stage: Stage::Close, t: 0.0, loud: 0 }
    }
    pub fn drive(to: u32) -> Self {
        Plan::Drive { to, t: HERD }
    }
    /// Какой приём нужен, чтобы план хоть чем-то отличался от простого приказа.
    fn known(&self, c: Crafts) -> bool {
        match self {
            Plan::Storm { .. } => [Craft::Pincer, Craft::Seal, Craft::Rooms, Craft::Knock].iter().any(|&k| c.has(k)),
            Plan::Lurk { .. } => c.has(Craft::Hush),
            Plan::Drive { .. } => c.has(Craft::Drive),
        }
    }
    /// Все клетки, на которые ссылается план: для проверки загруженного файла.
    pub(crate) fn cells(&self) -> Vec<u32> {
        match self {
            Plan::Storm { gates, stair, .. } => gates.iter().flat_map(|g| [g.at, g.post]).chain(*stair).collect(),
            Plan::Lurk { watch } => vec![*watch],
            Plan::Drive { to, .. } => vec![*to],
        }
    }
    pub(crate) fn fits(&self) -> bool {
        if let Plan::Storm { gates, loud, .. } = self { *loud < gates.len() } else { true }
    }
}

/// Своё дело тела внутри плана стаи.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub(crate) enum Role {
    /// Как все.
    Free,
    /// Стоит на месте at лицом к face.
    Post { at: u32, face: u32 },
    /// Входит через проход gate, до этого ждёт у него на клетке at.
    Team { gate: usize, at: u32 },
    /// Остался в обысканном доме, когда стая ушла. t — сколько ему ещё ждать.
    Stay { at: u32, face: u32, t: f32 },
}

/// Стая отошла из драки.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) struct Flee {
    /// Где собирается.
    pub to: u32,
    /// Куда вернётся.
    pub back: u32,
    pub t: f32,
}

/// Чем улей лишает людей света: генератор или прожектор. Ставит и убирает игра, ломают тела.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Lamp {
    pub at: Cell,
    /// Секунд работы обычного тела.
    pub hp: f32,
    /// Клетка, с которой до неё достают.
    pub(crate) node: u32,
}

/// Столько секунд ждут отставших, когда часть стаи уже на местах.
const SLOW: f32 = 20.0;
/// Сколько секунд шумят у двери и когда по счёту остальные начинают лезть с другой стороны.
const DIN: f32 = 9.0;
const SLIP: f32 = 3.0;
/// Раз в столько секунд удар в дверь.
const THUMP: f32 = 0.8;
/// Ждущие приступа у самолёта не подпускают человека ближе.
const STARE: f32 = 9.0;
/// Засада бросается, если человек не дальше этого и внутри.
const POUNCE: f32 = 9.0;
/// Так близко прятаться уже незачем.
const TOUCH: f32 = 3.0;
/// Столько секунд после броска или удара засада не прячется снова.
const ROUSED: f32 = 25.0;
/// Сколько секунд ждут оставшиеся после ложного ухода.
const WAIT: f32 = 150.0;
/// Не дальше этого от ушедших слышно, что оставшиеся нашли человека.
const CALL: f32 = 110.0;
/// Сколько секунд гонят, с какого расстояния и как близко к засаде бросаются.
const HERD: f32 = 90.0;
const APART: u16 = 6;
const TRAP: f32 = 11.0;
/// Столько секунд человек стоит на месте, и его перестают гнать и нападают.
const STILL: f32 = 4.0;
/// Драка безнадёжна: за столько секунд убито не меньше трёх и не меньше, чем осталось, а человека давно не достали.
const FIGHT: f32 = 25.0;
const LOST: usize = 3;
const VAIN: f32 = 6.0;
/// Сколько секунд стая приходит в себя.
const REST: f32 = 45.0;
/// Из драки уходят на столько шагов.
const AWAY: std::ops::Range<u16> = 28..62;
/// Свет замечают отсюда, гасят столько тел.
const GLOW: f32 = 45.0;
const HANDS: usize = 3;
/// Дотуда от прибора до него достают руки.
const ARM: f32 = 2.3;

impl Horde {
    /// Чему улей научился. Менять можно только здесь: перемена попадает в запись партии.
    pub fn learn(&mut self, crafts: Crafts) {
        if self.crafts != crafts {
            self.said.push(Order::Learn(crafts));
            self.crafts = crafts;
        }
    }

    /// Как исполнять приказ, который стая только что получила. Чего улей не умеет, то пропускается: остаётся простой приказ.
    pub fn plan(&mut self, w: &World, nav: &Nav, g: usize, plan: Plan) {
        self.said.push(Order::Plan { g, plan: plan.clone() });
        if !plan.known(self.crafts) {
            return;
        }
        match &plan {
            Plan::Storm { gates, .. } if gates.is_empty() => return,
            Plan::Storm { gates, .. } => {
                let loud = self.cast(w, nav, g, gates);
                let (gates, stair) = if let Plan::Storm { gates, stair, .. } = plan { (gates, stair) } else { return };
                // Не умеют ни закрывать выходы, ни делиться: идут сразу внутрь.
                let stage = if self.crafts.has(Craft::Seal) || self.crafts.has(Craft::Pincer) { Stage::Close } else { Stage::Sweep };
                self.groups[g].plan = Some(Plan::Storm { gates, stair, stage, t: 0.0, loud });
                return;
            }
            Plan::Lurk { .. } | Plan::Drive { .. } => {}
        }
        self.groups[g].plan = Some(plan);
    }

    /// Тела стаи, какой её помнит улей.
    fn members(&self, g: usize) -> Vec<usize> {
        (0..self.bodies.len()).filter(|&i| self.bodies[i].group == g && !self.bodies[i].asleep && (self.bodies[i].alive() || self.bodies[i].missed)).collect()
    }
    /// Другие стаи, которые штурмуют то же место.
    fn twins(&self, g: usize) -> Vec<usize> {
        let place = self.groups[g].place;
        (0..self.groups.len()).filter(|&o| o != g && place.is_some() && self.groups[o].place == place && matches!(self.groups[o].plan, Some(Plan::Storm { .. }))).collect()
    }

    /// Раздать роли перед штурмом. Возвращает вход, у которого шумят.
    fn cast(&mut self, w: &World, nav: &Nav, g: usize, gates: &[Gate]) -> usize {
        let turn = self.twins(g).len();
        let roles = self.crafts.has(Craft::Roles);
        let mut who = self.members(g);
        if roles {
            // Тяжёлые первыми к двери, слепые и зоркие последними: им сторожить.
            let key = |b: Breed| match b {
                Breed::Heavy => 0,
                Breed::Blind => 4,
                Breed::Sharp => 3,
                Breed::Hurt => 2,
                _ => 1,
            };
            who.sort_by_key(|&i| (key(self.bodies[i].breed), i));
        }
        let p = |k: usize| mid(nav.cells[gates[k].at as usize]);
        let front = turn % gates.len();
        let back = if self.crafts.has(Craft::Pincer) { (0..gates.len()).filter(|&k| k != front).max_by(|&a, &b| dist(p(a), p(front)).total_cmp(&dist(p(b), p(front))).then(b.cmp(&a))).unwrap_or(front) } else { front };
        // Сторожа у остальных выходов. Сторожат не больше четверти стаи: кто-то должен и войти.
        let place = self.groups[g].place;
        let ringed = self.groups.iter().any(|o| place.is_some() && o.place == place && matches!(o.task, Task::Surround | Task::Trap { .. }));
        let most = if self.crafts.has(Craft::Seal) && who.len() >= 4 && !ringed { (who.len() / 4).max(1) } else { 0 };
        let mut posts: Vec<usize> = (0..gates.len()).filter(|&k| k != front && k != back).skip(turn * most).take(most).collect();
        // У своего входа тоже остаётся один: мимо вошедших проскочить нельзя.
        for k in [back, front] {
            if posts.len() < most && !posts.contains(&k) {
                posts.push(k);
            }
        }
        let guards = who.split_off(who.len() - posts.len().min(who.len()));
        for (i, k) in guards.into_iter().zip(posts) {
            self.bodies[i].part = Role::Post { at: gates[k].post, face: gates[k].at };
        }
        let half = if back == front { who.len() } else { who.len().div_ceil(2) };
        let spots = [front, back].map(|k| yard(w, nav, gates[k].post, 12, 2));
        for (n, i) in who.into_iter().enumerate() {
            let (gate, line, n) = if n < half { (front, &spots[0], n) } else { (back, &spots[1], n - half) };
            self.bodies[i].part = Role::Team { gate, at: line[n % line.len()] };
        }
        front
    }

    /// Всё, что стаи делают по планам между шагами тел.
    pub(crate) fn tactics(&mut self, env: &mut Env, humans: &[Human], dt: f32) {
        // Дважды в секунду.
        let beat = (env.time * 2.0) as i32 != ((env.time - dt) * 2.0) as i32;
        if beat {
            self.dim(env);
        }
        if self.crafts.is_empty() {
            return;
        }
        for g in &mut self.groups {
            g.roused = (g.roused - dt).max(0.0);
        }
        self.storms(env, dt);
        self.timers(env, dt);
        self.stay_behind(env);
        if beat {
            self.yield_to_ambush(env);
            self.omens(env, humans);
            if !self.rush {
                self.falter(env, humans);
                self.herd(env, humans);
            }
            self.snuff(env, humans);
        }
    }

    /// Штурм: ждут, пока все встанут, шумят, входят.
    fn storms(&mut self, env: &mut Env, dt: f32) {
        for g in 0..self.groups.len() {
            let Some(Plan::Storm { gates, stair, stage, t, loud }) = &self.groups[g].plan else { continue };
            let (stage, t, loud, stair) = (*stage, *t, *loud, *stair);
            if stage == Stage::Sweep {
                continue;
            }
            let door = gates[loud].at;
            let mine = |b: &&Body| b.group == g && b.alive();
            // Человек уже найден: дальше ведёт погоня, прятаться незачем.
            let blown = self.bodies.iter().filter(mine).any(|b| b.mode == Mode::Chase);
            let next = match stage {
                _ if blown => (Stage::Sweep, 0.0),
                Stage::Close => {
                    let all = self.twins(g);
                    let late = |o: usize| matches!(self.groups[o].plan, Some(Plan::Storm { stage: Stage::Close, .. }));
                    let (mut size, mut there) = (0, 0);
                    for b in self.bodies.iter().filter(|b| b.alive() && (b.group == g || all.contains(&b.group) && late(b.group))) {
                        size += 1;
                        there += usize::from(match b.part {
                            Role::Post { at, .. } | Role::Team { at, .. } => b.mode == Mode::Duty && dist(b.p, mid(env.nav.cells[at as usize])) < 3.5,
                            Role::Free | Role::Stay { .. } => true,
                        });
                    }
                    let t = if there * 3 >= size { t + dt } else { t };
                    if size == 0 {
                        continue;
                    } else if there * 4 >= size * 3 || t > SLOW {
                        let b = env.city.w.get(env.nav.cells[door as usize]);
                        let shut = b.door() && !b.ajar();
                        (if self.crafts.has(Craft::Knock) && shut { Stage::Knock } else { Stage::Sweep }, 0.0)
                    } else {
                        (Stage::Close, t)
                    }
                }
                Stage::Knock => {
                    let now = t + dt;
                    if (now / THUMP) as i32 != (t / THUMP) as i32 && self.bodies.iter().filter(mine).any(|b| b.mode == Mode::Duty && dist(b.p, mid(env.nav.cells[door as usize])) < 4.5) {
                        env.fx.push((Fx::Boards, mid(env.nav.cells[door as usize])));
                    }
                    if now > DIN { (Stage::Sweep, 0.0) } else { (Stage::Knock, now) }
                }
                Stage::Sweep => continue,
            };
            if next.0 == Stage::Sweep {
                self.enter(g, stair, blown);
            }
            if let Some(Plan::Storm { stage, t, .. }) = &mut self.groups[g].plan {
                (*stage, *t) = next;
            }
        }
    }
    /// Стая входит: последний из команд встаёт у лестницы, если там ещё никого.
    fn enter(&mut self, g: usize, stair: Option<u32>, blown: bool) {
        let team: Vec<usize> = (0..self.bodies.len()).filter(|&i| self.bodies[i].group == g && matches!(self.bodies[i].part, Role::Team { .. })).collect();
        if let Some(at) = stair.filter(|_| !blown && self.crafts.has(Craft::Rooms) && team.len() >= 3)
            && !self.bodies.iter().any(|b| b.alive() && matches!(b.part, Role::Post { at: p, .. } if p == at))
            && let Some(&i) = team.iter().rev().find(|&&i| self.bodies[i].alive())
        {
            self.bodies[i].part = Role::Post { at, face: at };
        }
        for i in team {
            let b = &mut self.bodies[i];
            if matches!(b.part, Role::Team { .. }) {
                b.part = Role::Free;
            }
            b.rest = b.rest.min(0.5);
        }
    }

    /// Сроки ложного ухода, загона и отхода.
    fn timers(&mut self, env: &mut Env, dt: f32) {
        for b in &mut self.bodies {
            if let Role::Stay { t, .. } = &mut b.part {
                *t -= dt;
                if *t <= 0.0 {
                    b.part = Role::Free;
                }
            }
        }
        for g in 0..self.groups.len() {
            let s = &mut self.groups[g];
            if let Some(Plan::Drive { t, .. }) = &mut s.plan {
                *t -= dt;
                if *t <= 0.0 {
                    self.settle_down(g);
                }
            }
            if let Some(f) = &mut self.groups[g].flee {
                f.t -= dt;
                if f.t <= 0.0 {
                    let back = f.back;
                    self.groups[g].flee = None;
                    self.recall(env.nav, g, back, f32::INFINITY);
                }
            }
        }
    }
    /// Дом обыскан, стая уходит на виду. Двое или трое остаются внутри и молчат.
    fn stay_behind(&mut self, env: &Env) {
        for g in 0..self.groups.len() {
            if !std::mem::take(&mut self.groups[g].searched) || !self.crafts.has(Craft::Feint) || self.rush {
                continue;
            }
            let Some(place) = self.groups[g].place else { continue };
            let r = env.city.places[place].r;
            let inside = |b: &Body| {
                let c = env.nav.cells[b.node as usize];
                r.has(c[0], c[2])
            };
            let who: Vec<usize> = self.members(g).into_iter().filter(|&i| self.bodies[i].mode == Mode::Duty && inside(&self.bodies[i])).collect();
            let n = (self.count(g) / 3).min(3).min(who.len());
            let doors: Vec<u32> = gates(env.city, env.nav, env.links, place).into_iter().map(|d| d.at).collect();
            if n < 2 || doors.is_empty() {
                continue;
            }
            let spots = lurk(&env.city.w, env.nav, self.bodies[who[0]].node, &doors, n);
            for (i, at) in who.into_iter().zip(spots) {
                let b = &mut self.bodies[i];
                (b.part, b.rest) = (Role::Stay { at, face: doors[0], t: WAIT }, 0.0);
                self.groups[g].left = true;
            }
        }
    }
    /// Засаду в обысканный дом поставил сам разум (его ложный уход): оставшиеся там раньше не нужны и догоняют свою стаю.
    fn yield_to_ambush(&mut self, env: &Env) {
        for i in 0..self.bodies.len() {
            let Role::Stay { at, .. } = self.bodies[i].part else { continue };
            let own = self.bodies[i].group;
            let home = env.city.place_at(env.nav.cells[at as usize]);
            if home.is_some() && self.groups.iter().enumerate().any(|(g, s)| g != own && s.place == home && s.arrived && !s.lair && !s.what.is_empty() && matches!(s.task, Task::Ambush)) {
                self.bodies[i].part = Role::Free;
            }
        }
    }
    /// Погоня идёт к своей засаде: человека не хватают, а подгоняют туда, где его уже ждут.
    fn herd(&mut self, env: &Env, humans: &[Human]) {
        if !self.crafts.has(Craft::Drive) {
            return;
        }
        for (k, h) in humans.iter().enumerate().filter(|(_, h)| h.alive) {
            let Some(at) = self.chase[k].last else { continue };
            let who: Vec<usize> = (0..self.bodies.len()).filter(|&i| self.bodies[i].mode == Mode::Chase && self.bodies[i].target == Some(k)).collect();
            // В доме гнать некуда, а вплотную поздно.
            if who.is_empty() || env.city.place_at(cell(h.p)).is_some() || who.iter().any(|&i| dist(self.bodies[i].p, at) < TOUCH) {
                continue;
            }
            let mean: V3 = std::array::from_fn(|a| who.iter().map(|&i| self.bodies[i].p[a]).sum::<f32>() / who.len() as f32);
            let v = [at[0] - mean[0], at[2] - mean[2]];
            let l = math::hypot(v[0], v[1]).max(0.1);
            let trap = self.groups.iter().filter(|g| g.arrived && !g.lair && !g.what.is_empty() && matches!(g.task, Task::Ambush)).filter_map(|g| g.spots.first().copied()).filter_map(|n| {
                let p = mid(env.nav.cells[n as usize]);
                let w = [p[0] - at[0], p[2] - at[2]];
                let d = math::hypot(w[0], w[1]).max(0.1);
                ((TRAP + 6.0..90.0).contains(&d) && (v[0] * w[0] + v[1] * w[1]) / (l * d) > 0.7).then_some((d, n))
            }).min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            let Some((_, to)) = trap else { continue };
            for i in who {
                let g = self.bodies[i].group;
                if self.groups[g].plan.is_none() && self.groups[g].roused <= 0.0 {
                    self.groups[g].plan = Some(Plan::drive(to));
                }
            }
        }
    }
    /// План кончился: тела снова как все.
    pub(crate) fn settle_down(&mut self, g: usize) {
        self.groups[g].plan = None;
        self.bodies.iter_mut().filter(|b| b.group == g && !matches!(b.part, Role::Stay { .. })).for_each(|b| b.part = Role::Free);
    }
    /// Свободные тела стаи не дальше far спешат к клетке at и ищут там.
    fn recall(&mut self, nav: &Nav, g: usize, at: u32, far: f32) {
        let spots = around(nav, at, 12, 7);
        let p = mid(nav.cells[at as usize]);
        let mut k = 0;
        for i in 0..self.bodies.len() {
            let b = &self.bodies[i];
            if b.group == g && matches!(b.mode, Mode::Duty | Mode::Look { .. }) && dist(b.p, p) < far {
                self.leave(i);
                self.bodies[i].part = Role::Free;
                self.bodies[i].check(spots[k % spots.len()], 18.0, true);
                self.bodies[i].rush = true;
                k += 1;
            }
        }
    }

    /// Тело ждёт в засаде: молчит, на шорохи не идёт.
    pub(crate) fn hushed(&self, i: usize) -> bool {
        let b = &self.bodies[i];
        let g = &self.groups[b.group];
        self.crafts.has(Craft::Hush) && b.mode == Mode::Duty && !g.lair && g.roused <= 0.0 && (matches!(g.task, Task::Ambush | Task::Trap { .. }) || matches!(b.part, Role::Stay { .. }))
    }
    /// Тело стоит в засаде и его не должно быть слышно: для клиента.
    pub fn silent(&self, i: usize) -> bool {
        self.bodies[i].path.is_empty() && self.hushed(i)
    }
    /// Тело ждёт приступа на виду у самолёта: на шум не идёт, на людей смотрит, но не бросается, пока в него не попали.
    pub(crate) fn poised(&self, i: usize) -> bool {
        let b = &self.bodies[i];
        let g = &self.groups[b.group];
        self.rush && matches!(b.mode, Mode::Duty | Mode::Look { .. }) && !g.lair && !g.what.is_empty() && matches!(g.task, Task::Ambush)
    }
    /// Телу не до шорохов и следов: оно в засаде, сторожит выход или уходит из драки.
    pub(crate) fn deaf(&self, i: usize) -> bool {
        self.poised(i) || !self.crafts.is_empty() && (self.groups[self.bodies[i].group].flee.is_some() || self.bodies[i].part != Role::Free || self.hushed(i))
    }

    /// Тело узнало человека, но пока не бросается: засада ждёт, пока он зайдёт глубже, отступающие уходят, а кто гасит свет, тот гасит.
    pub(crate) fn holds(&mut self, env: &Env, h: &Human, i: usize) -> bool {
        if self.poised(i) {
            return self.bodies[i].aware < 0.99 && dist(self.bodies[i].p, h.p) > STARE;
        }
        if self.crafts.is_empty() {
            return false;
        }
        let b = &self.bodies[i];
        let (d, g) = (dist(b.p, h.p), b.group);
        if let Some(f) = self.groups[g].flee {
            // Первые секунды уходят и от того, кто стоит вплотную.
            return d > TOUCH || f.t > REST - 6.0;
        }
        if let Mode::Look { at, .. } = b.mode
            && self.lamps.iter().any(|l| l.node == at)
        {
            return d > TOUCH;
        }
        if !self.hushed(i) {
            return false;
        }
        // Кто остался в доме, ждёт в этом доме, даже если стая уже получила другой приказ.
        let home = if let Role::Stay { at, .. } = b.part { env.city.place_at(env.nav.cells[at as usize]) } else { self.groups[g].place };
        let within = match home {
            // Напротив свободного выхода ждут того, кто вышел.
            _ if matches!(self.groups[g].task, Task::Trap { .. }) => true,
            Some(p) => {
                let r = env.city.places[p].r;
                let deep = (h.p[0] - r.x0 as f32).min(r.x1 as f32 + 1.0 - h.p[0]).min(h.p[2] - r.z0 as f32).min(r.z1 as f32 + 1.0 - h.p[2]);
                deep >= (r.w().min(r.d()) as f32 / 4.0).min(4.0)
            }
            None => self.groups[g].spots.first().is_some_and(|&n| dist(h.p, mid(env.nav.cells[n as usize])) < POUNCE),
        };
        if d < TOUCH || within && d < POUNCE || h.loud && d < POUNCE * 0.7 {
            self.groups[g].roused = ROUSED;
            return false;
        }
        true
    }
    /// Засада бросается вся разом: молчание кончилось.
    pub(crate) fn pounce(&mut self, i: usize, who: usize, at: V3, sending: f32) {
        let g = self.bodies[i].group;
        if self.crafts.is_empty() || self.groups[g].roused < ROUSED {
            return;
        }
        for k in 0..self.bodies.len() {
            let b = &mut self.bodies[k];
            if k != i && b.group == g && !b.asleep && b.mode == Mode::Duty && dist(b.p, at) < 30.0 {
                b.hunt(k, who, sending);
                (b.aware, b.saw, b.part) = (1.0, Some(at), Role::Free);
            }
        }
    }
    /// Стая передала, что видит человека: ушедшие для вида возвращаются.
    pub(crate) fn return_all(&mut self, nav: &Nav, g: usize, at: V3) {
        if self.bodies.iter().any(|b| b.group == g && matches!(b.part, Role::Stay { .. }))
            && let Some(n) = nav.snap(cell(at))
        {
            self.recall(nav, g, n, CALL);
        }
    }

    /// Приметы засады: в тихом доме кто-то переступил с ноги на ногу. Внимательный услышит и уйдёт.
    fn omens(&mut self, env: &mut Env, humans: &[Human]) {
        if !self.crafts.has(Craft::Hush) {
            return;
        }
        for g in 0..self.groups.len() {
            if !matches!(self.groups[g].task, Task::Ambush | Task::Trap { .. }) && !self.groups[g].left {
                continue;
            }
            let near = |i: &usize| self.bodies[*i].group == g && self.silent(*i) && humans.iter().any(|h| h.alive && dist(h.p, self.bodies[*i].p) < 15.0);
            let Some(i) = (0..self.bodies.len()).find(near) else { continue };
            let s = &mut self.groups[g];
            s.omen -= 0.5;
            if s.omen <= 0.0 {
                s.omen = 6.0 + env.rng.f() * 7.0;
                env.fx.push((Fx::Step, self.bodies[i].p));
            }
        }
    }

    /// Стая, которую перебивают, а она человека не достаёт, отходит с глаз, собирается и возвращается.
    fn falter(&mut self, env: &mut Env, humans: &[Human]) {
        for (k, h) in humans.iter().enumerate() {
            self.chase[k].fallen.retain(|t| env.time - t < FIGHT);
            let c = &self.chase[k];
            if !self.crafts.has(Craft::Retreat) || !h.alive || c.fallen.len() < LOST || env.time - c.bite < VAIN {
                continue;
            }
            let at = c.last.unwrap_or(h.p);
            let who: Vec<usize> = (0..self.bodies.len()).filter(|&i| self.bodies[i].mode == Mode::Chase && self.bodies[i].target == Some(k) && dist(self.bodies[i].p, at) < 30.0).collect();
            if who.is_empty() || who.len() > c.fallen.len() {
                continue;
            }
            let mean: V3 = std::array::from_fn(|a| who.iter().map(|&i| self.bodies[i].p[a]).sum::<f32>() / who.len() as f32);
            let Some(to) = self.cover(env, k, at, mean) else { continue };
            let back = c.at;
            let mut packs: Vec<usize> = who.iter().map(|&i| self.bodies[i].group).collect();
            packs.sort_unstable();
            packs.dedup();
            self.chase[k].fallen.clear();
            for g in packs {
                self.settle_down(g);
                self.groups[g].flee = Some(Flee { to, back, t: REST });
                for b in self.bodies.iter_mut().filter(|b| b.group == g && b.alive()) {
                    b.mode = Mode::Duty;
                    (b.target, b.told, b.want, b.saw) = (None, false, None, None);
                    (b.rest, b.aware) = (0.0, 0.5);
                    b.path.clear();
                }
                env.events.push(Event::Fled { g, at: cell(at), left: self.count(g) });
            }
        }
    }
    /// Куда отойти: недалеко, но от человека не видно.
    fn cover(&self, env: &Env, k: usize, at: V3, from: V3) -> Option<u32> {
        let field = &self.chase[k].field;
        let eye = [at[0], at[1] + 1.6, at[2]];
        let mut all: Vec<(f32, u32)> = field.iter().enumerate().filter(|(n, d)| AWAY.contains(d) && env.links.get(*n).is_some_and(|&l| l != FAR)).map(|(n, _)| (dist(mid(env.nav.cells[n]), from), n as u32)).filter(|c| c.0 > 14.0).collect();
        all.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let hidden = |n: u32| {
            let c = env.nav.cells[n as usize];
            env.city.w.get(c) == B::Air && !env.city.w.sees(eye, [c[0] as f32 + 0.5, c[1] as f32 + 1.5, c[2] as f32 + 0.5])
        };
        // Лучей не больше полутора сотен: иначе на пустом месте это рывок.
        all.iter().step_by(1 + all.len() / 150).map(|c| c.1).find(|&n| hidden(n)).or(all.last().map(|c| c.1))
    }

    /// Игра включила свет, который улей может погасить.
    pub fn light_up(&mut self, nav: &Nav, links: &[u16], at: Cell, hp: f32) {
        if let Some(node) = reach(nav, links, at) {
            self.lamps.retain(|l| l.at != at);
            self.lamps.push(Lamp { at, hp, node });
        }
    }
    /// Света там больше нет: погасили сами или разобрали.
    pub fn light_out(&mut self, at: Cell) {
        self.lamps.retain(|l| l.at != at);
    }
    /// Кто при деле и видит свет, идёт его гасить раньше, чем к человеку.
    fn snuff(&mut self, env: &mut Env, humans: &[Human]) {
        if !self.crafts.has(Craft::Lights) {
            return;
        }
        for l in 0..self.lamps.len() {
            let Lamp { at, node, .. } = self.lamps[l];
            let p = mid(at);
            let busy = |b: &Body| b.alive() && matches!(b.mode, Mode::Look { at, .. } if at == node);
            let mut need = HANDS.saturating_sub(self.bodies.iter().filter(|b| busy(b)).count());
            if need > 0 {
                let free = |i: &usize| {
                    let b = &self.bodies[*i];
                    let task = &self.groups[b.group].task;
                    let on = b.mode == Mode::Chase || b.mode == Mode::Duty && matches!(task, Task::Go | Task::Search { .. } | Task::Surround) || matches!(b.mode, Mode::Look { .. }) && !busy(b);
                    // Кто уже вцепился в человека, того свет не отвлечёт.
                    on && !b.asleep && dist(b.p, p) < GLOW && self.groups[b.group].flee.is_none() && !humans.iter().any(|h| h.alive && dist(h.p, b.p) < TOUCH + 1.0) && {
                        let eye = [b.p[0], b.p[1] + 1.6, b.p[2]];
                        let d = dist(eye, p).max(0.1);
                        // Сам прибор луч не пропустит: смотрят на точку перед ним.
                        let to = std::array::from_fn(|a| p[a] + if a == 1 { 0.5 } else { 0.0 } + (eye[a] - p[a]) / d * 0.95);
                        d < 1.5 || env.city.w.sees(eye, to)
                    }
                };
                let mut all: Vec<usize> = (0..self.bodies.len()).filter(free).collect();
                let heavy = self.crafts.has(Craft::Roles);
                all.sort_by(|&a, &b| {
                    let key = |i: usize| (!(heavy && self.bodies[i].breed == Breed::Heavy), dist(self.bodies[i].p, p));
                    key(a).0.cmp(&key(b).0).then(key(a).1.total_cmp(&key(b).1)).then(a.cmp(&b))
                });
                for i in all {
                    if need == 0 {
                        break;
                    }
                    self.leave(i);
                    let b = &mut self.bodies[i];
                    (b.target, b.told) = (None, false);
                    b.check(node, 12.0, true);
                    b.rush = true;
                    need -= 1;
                }
            }
        }
    }
    /// Кто дошёл до прибора, ломает его: больше трёх разом к нему не подступиться. Обычно это те, кого послали гасить,
    /// а при осаде самолёта — любой, кто оказался рядом.
    fn dim(&mut self, env: &mut Env) {
        if self.lamps.is_empty() {
            return;
        }
        for l in &mut self.lamps {
            let p = mid(l.at);
            let tears = |b: &&Body| b.alive() && !b.asleep && b.stun <= 0.0 && dist(b.p, p) < ARM && (self.rush || matches!(b.mode, Mode::Look { at, .. } if at == l.node));
            let force: f32 = self.bodies.iter().filter(tears).take(HANDS).map(|b| env.tune.breeds.of(b.breed).force).sum();
            if force > 0.0 {
                l.hp -= force * 0.5;
                env.fx.push((if l.hp > 0.0 { Fx::Clang } else { Fx::Glass }, p));
            }
        }
        let dark: Vec<u32> = self.lamps.iter().filter(|l| l.hp <= 0.0).map(|l| l.node).collect();
        self.lamps.retain(|l| l.hp > 0.0);
        for b in self.bodies.iter_mut().filter(|b| matches!(b.mode, Mode::Look { at, .. } if dark.contains(&at))) {
            (b.mode, b.rest, b.want) = (Mode::Duty, 0.3, None);
            b.path.clear();
        }
    }
    /// Тело гасит свет: от прибора не отходит.
    pub(crate) fn at_lamp(&self, node: u32) -> bool {
        self.lamps.iter().any(|l| l.node == node)
    }

    /// Стая гонит человека, а не хватает: держится поодаль, пока он идёт сам.
    pub(crate) fn herds(&self, env: &Env, k: usize, i: usize) -> bool {
        let g = &self.groups[self.bodies[i].group];
        let Some(Plan::Drive { to, .. }) = g.plan else { return false };
        let c = &self.chase[k];
        let Some(at) = c.last else { return false };
        g.roused <= 0.0 && env.time - c.moved < STILL && dist(at, mid(env.nav.cells[to as usize])) > TRAP
    }
    pub(crate) fn keeps(&self, k: usize, i: usize) -> bool {
        self.chase[k].field.get(self.bodies[i].node as usize).is_some_and(|&d| d <= APART)
    }

    /// Дом, который тело обходит снаружи, пока штурм не начался или пока оно сторожит выход.
    pub(crate) fn shuns(&self, env: &Env, i: usize) -> Option<citygen::Rect> {
        if self.poised(i) {
            return Some(pack::aside(env.city));
        }
        let b = &self.bodies[i];
        if b.mode != Mode::Duty || b.part == Role::Free || !matches!(self.groups[b.group].plan, Some(Plan::Storm { .. })) {
            return None;
        }
        let r = env.city.places[self.groups[b.group].place?].r;
        let out = |n: u32| {
            let c = env.nav.cells[n as usize];
            !r.has(c[0], c[2])
        };
        (out(b.node) && b.want.is_some_and(out)).then_some(r)
    }

    /// Своё дело тела в плане стаи. false — дела нет, тело берёт точку из задания.
    pub(crate) fn play(&mut self, env: &Env, i: usize) -> bool {
        let b = &self.bodies[i];
        let g = &self.groups[b.group];
        let (at, face) = match (b.part, &g.plan) {
            _ if g.flee.is_some() => {
                let to = g.flee.map_or(b.node, |f| f.to);
                let spots = yard(&env.city.w, env.nav, to, 12, 3);
                (spots[i % spots.len()], g.flee.map_or(to, |f| f.back))
            }
            (Role::Free, _) => return false,
            (Role::Post { at, face } | Role::Stay { at, face, .. }, _) => (at, face),
            (Role::Team { gate, at }, Some(Plan::Storm { gates, stage, t, loud, .. })) => match stage {
                Stage::Close => (at, gates[gate].at),
                Stage::Knock if gate == *loud || *t < SLIP => (at, gates[gate].at),
                _ => return false,
            },
            (Role::Team { .. }, _) => return false,
        };
        let b = &mut self.bodies[i];
        b.turn = if at == face { env.time * 0.7 } else { yaw_to(b.p, mid(env.nav.cells[face as usize])) };
        if b.node == at {
            b.rest = 0.4;
        } else {
            (b.want, b.rest) = (Some(at), 0.4);
        }
        true
    }

    /// Сверка планов: приёмы, своё дело каждого тела, отход, свет и чем занята погоня.
    pub(crate) fn digest_plans(&self, d: &mut Digest) {
        d.put(self.crafts.bits() as u64);
        for b in &self.bodies {
            let (kind, at, t) = match b.part {
                Role::Free => continue,
                Role::Post { at, .. } => (1, at, 0.0),
                Role::Team { at, .. } => (2, at, 0.0),
                Role::Stay { at, t, .. } => (3, at, t),
            };
            d.put(kind << 32 | at as u64);
            d.f(t);
        }
        for g in &self.groups {
            let (kind, t) = match &g.plan {
                None => (0, 0.0),
                Some(Plan::Storm { stage, t, .. }) => (1 + *stage as u64, *t),
                Some(Plan::Lurk { watch }) => (4 | (*watch as u64) << 8, 0.0),
                Some(Plan::Drive { to, t }) => (5 | (*to as u64) << 8, *t),
            };
            d.put(kind);
            for v in [t, g.flee.map_or(0.0, |f| f.t), g.roused, g.omen] {
                d.f(v);
            }
        }
        for c in &self.chase {
            d.put((c.stall as u64) << 32 | c.fallen.len() as u64);
            for v in [c.din, c.until, c.bite, c.moved] {
                d.f(v);
            }
        }
        for l in &self.lamps {
            d.put(l.node as u64);
            d.f(l.hp);
        }
    }
}
