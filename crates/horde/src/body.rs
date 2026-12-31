//! Одно тело: как оно ходит, ломает двери, бьёт и что делает без приказа.
use crate::*;
use path::ledge;
use ring::{LANE, NEAR, REACH, Spot, settle};

/// После удара тело собирается с силами: в эту щель человек бьёт в ответ или вырывается.
const AGAIN: f32 = 0.7;
/// Скорость на приставной и пожарной лестнице. Человек лезет со скоростью 2.8.
const CLIMB: f32 = 1.6;
/// Скорость через подоконник и низкий забор: тело опирается руками и переваливается.
const OVER: f32 = 1.3;
/// Насколько медленнее идёт тело с перебитой ногой.
const LIMP: f32 = 0.6;
/// Как быстро тело поворачивается, осматривая комнату, радиан в секунду.
const AROUND: f32 = 3.0;
/// Столько секунд после оглушения новый удар ранит, но не сбивает.
pub(crate) const STEADY: f32 = 0.9;
/// Больше стольких тел на одного человека сразу не замахивается: иначе толпа убивает за две секунды и вырваться нельзя.
const CLAWS: usize = 2;
/// Сколько узлов поиска дорог приходится на один шаг всем телам вместе.
pub(crate) const NODES: i32 = 14_000;
/// Сколько из них должно остаться, чтобы дорогу начало искать тело, которое ни за кем не гонится. Не меньше `NODES` — и такие тела не пойдут никуда.
const CALM: i32 = 10_000;
const _: () = assert!(CALM < NODES);
/// Столько секунд не ищут дорогу, которой не нашлось. Открылся проём — ищут сразу.
const VAIN: f32 = 12.0;
/// Отсюда и оттуда дорога одна и та же.
fn beside(a: Cell, b: Cell) -> bool {
    (a[0] - b[0]).abs() + (a[2] - b[2]).abs() <= 12 && (a[1] - b[1]).abs() <= 2
}
/// Раз в столько секунд тело, проверяющее место, идёт дальше.
const SNOOP: f32 = 4.0;
/// С такой уверенности тело без дела поворачивается туда, где ему кого-то видно.
pub(crate) const GUESS: f32 = 0.35;
/// Так близко к упавшему тело стоит и ждёт тех, кто придёт его поднять.
const BESIDE: f32 = 6.0;
/// Комнаты не дальше этого, считая по плоскости, в одном подъезде: по лестнице до них ближе, чем через улицу.
const WELL: f32 = 18.0;
/// На сколько шагов дальний вход может быть длиннее ближнего.
const LONG: u16 = 110;
/// Дольше этого тело погони не ждёт, пока освободится клетка впереди: протискивается мимо.
const PATIENCE: f32 = 2.5;

/// Сторона обхода, если смотреть от погони на человека.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Side {
    Left,
    Right,
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Mode {
    Duty,
    /// Проверяет место, где что-то услышал или потерял человека.
    Look { at: u32, t: f32, lost: bool },
    Chase,
    Dead,
}

#[derive(Serialize, Deserialize)]
pub struct Body {
    pub p: V3,
    pub yaw: f32,
    pub hp: f32,
    pub breed: Breed,
    pub group: usize,
    pub mode: Mode,
    /// За кем гонится (номер игрока).
    pub target: Option<usize>,
    /// 0..1 насколько уверен, что видит человека.
    pub aware: f32,
    /// Секунды до передачи увиденного всему улью.
    pub sending: f32,
    pub told: bool,
    /// Убито, а улей об этом не знает: труп ещё не нашли.
    pub missed: bool,
    /// Больше нуля — оглушено столько секунд; меньше — сколько прошло с тех пор.
    pub stun: f32,
    pub hit: f32,
    /// Насколько перебита нога: 0 — цела, 1 — волочится.
    pub lame: f32,
    /// Секунд до следующего замаха после удара.
    recover: f32,
    /// Фаза шага для анимации.
    pub walk: f32,
    pub speed: f32,
    pub since: f32,
    pub sees: bool,
    /// Спит стоя: не видит, слышит хуже и ничего не делает, пока не проснётся.
    pub asleep: bool,
    /// Время, которое тело вдали от людей ещё не прожило: его считают не каждый шаг.
    pub(crate) late: f32,
    /// Где тело само в последний раз видело человека, за которым гонится.
    pub(crate) saw: Option<V3>,
    pub(crate) node: u32,
    pub(crate) path: Vec<u32>,
    pub(crate) want: Option<u32>,
    pub(crate) rest: f32,
    pub(crate) off: [f32; 2],
    pub(crate) turn: f32,
    /// Своя скорость: одни волочат ноги, другие идут бодрее.
    pub(crate) pace: f32,
    /// Бежит туда, где громко шумели.
    pub(crate) rush: bool,
    /// В какую сторону тело обходит человека в этой погоне. None — идёт прямо.
    pub(crate) flank: Option<Side>,
    /// Своё дело в плане стаи: сторожить выход, ждать у входа.
    pub(crate) part: Role,
    /// Место у цели погони. Считается заново каждый шаг.
    #[serde(skip)]
    pub(crate) spot: Option<Spot>,
}
impl Body {
    // 6.28 вместо TAU оставлено намеренно: смена числа меняет все партии на всех сидах.
    #[allow(clippy::approx_constant)]
    pub(crate) fn new(p: V3, group: usize, node: u32, r: &mut Rng) -> Self {
        // Порядок вызовов r важен: от него зависит вся партия на этом сиде.
        Body {
            p,
            yaw: r.f() * 6.28,
            hp: 60.0,
            breed: Breed::Plain,
            group,
            mode: Mode::Duty,
            target: None,
            aware: 0.0,
            sending: 0.0,
            told: false,
            missed: false,
            stun: -STEADY,
            hit: 0.0,
            lame: 0.0,
            recover: 0.0,
            walk: r.f() * 6.0,
            speed: 0.0,
            since: 0.0,
            sees: false,
            asleep: false,
            late: 0.0,
            saw: None,
            node,
            path: vec![],
            want: None,
            rest: r.f() * 5.0,
            off: [r.f() * 0.5 - 0.25, r.f() * 0.5 - 0.25],
            turn: r.f() * 6.28,
            pace: 0.86 + r.f() * 0.26,
            rush: false,
            flank: None,
            part: Role::Free,
            spot: None,
        }
    }
    /// Тело этого вида, со своим запасом здоровья.
    pub(crate) fn of(self, breed: Breed, t: &Tuning) -> Self {
        Body { breed, hp: t.breeds.of(breed).hp, ..self }
    }
    pub fn alive(&self) -> bool {
        self.mode != Mode::Dead
    }
    /// Хромает так, что это видно.
    pub fn limps(&self) -> bool {
        self.lame > 0.15
    }
    /// Пойти проверить место и осмотреться там t секунд.
    pub(crate) fn check(&mut self, at: u32, t: f32, lost: bool) {
        self.mode = Mode::Look { at, t, lost };
        self.asleep = false;
        self.rush = false;
        self.path.clear();
        self.want = Some(at);
    }
    /// Броситься в погоню за человеком who. Кто идёт в лоб, а кто в обход, решает номер тела: стая расходится сама.
    pub(crate) fn hunt(&mut self, i: usize, who: usize, sending: f32) {
        self.mode = Mode::Chase;
        self.asleep = false;
        self.target = Some(who);
        self.sending = sending;
        self.path.clear();
        self.want = None;
        self.rest = 0.0;
        self.flank = [None, Some(Side::Left), Some(Side::Right), None, Some(Side::Right), Some(Side::Left)][i * 5 % 6];
    }
}

/// Случайное число тела для этого места: одинаковое на любой машине.
fn mark(i: usize, n: u32) -> u32 {
    let h = (i as u32).wrapping_mul(0x9E37_79B1) ^ n.wrapping_mul(0x85EB_CA77);
    (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D) >> 16
}

/// Между телом и человеком нет стены: через угол и косяк не достать ни рукой, ни ножом.
fn open(w: &World, a: V3, b: V3) -> bool {
    let (from, to) = ([a[0], a[1] + 1.2, a[2]], [b[0], b[1] + 1.0, b[2]]);
    let d: V3 = std::array::from_fn(|k| to[k] - from[k]);
    let l = dist(from, to);
    l < 0.3 || w.ray(from, d.map(|v| v / l), l, |b| b.solid() && !b.rail() && !b.leafy()).is_none()
}

/// Бежавший останавливается не за один шаг: гасит разгон, пока не упрётся в край своей клетки или в человека.
fn brake(b: &mut Body, home: Cell, ran: f32, near: f32, dt: f32) {
    const STOP: f32 = 32.0;
    let v = ran - STOP * dt;
    if v <= 0.0 || near < 0.9 {
        return;
    }
    let (s, c) = math::sin_cos(b.yaw);
    let to = [b.p[0] - s * v * dt, b.p[2] - c * v * dt];
    if [to[0] - home[0] as f32 - 0.5, to[1] - home[2] as f32 - 0.5].iter().all(|d| d.abs() < 0.42) {
        (b.p[0], b.p[2], b.speed) = (to[0], to[1], v);
    }
}

impl Horde {
    /// Ход тела. near — ближайший человек (для погони — тот, за кем гонится): расстояние и номер.
    pub(crate) fn act_body(&mut self, env: &mut Env, humans: &[Human], i: usize, dt: f32, near: Option<(f32, usize)>, hits: &mut Vec<(usize, f32)>) {
        let d = near.map_or(f32::INFINITY, |n| n.0);
        // Дотянется ли до человека: на забор или кузов в два блока рука достаёт, на этаж выше нет.
        let reaches = |b: &Body, far: f32| near.is_some_and(|(_, k)| {
            let p = humans[k].p;
            math::hypot(p[0] - b.p[0], p[2] - b.p[2]) < far && (-1.5..2.3).contains(&(p[1] - b.p[1])) && open(&env.city.w, b.p, p)
        });
        let ready = reaches(&self.bodies[i], REACH) && self.bodies[i].mode == Mode::Chase && self.bodies[i].recover <= dt;
        let crowded = ready && self.bodies.iter().filter(|b| b.alive() && b.hit > 0.0 && b.target == self.bodies[i].target).count() >= CLAWS;
        let b = &mut self.bodies[i];
        let ran = std::mem::take(&mut b.speed);
        b.recover -= dt;
        if ran > 0.0 && (b.hit > 0.0 || b.stun > 0.0) {
            brake(b, env.nav.cells[b.node as usize], ran, near.map_or(f32::INFINITY, |n| n.0), dt);
        }
        if b.hit > 0.0 {
            // Замах: ударит, если человек не отскочил.
            b.hit -= dt;
            if b.hit <= 0.0 {
                b.recover = AGAIN;
            }
            if b.hit <= 0.0 && b.stun <= 0.0 && reaches(b, 1.75)
                && let Some((_, k)) = near {
                    hits.push((k, env.tune.breeds.of(b.breed).bite));
                    self.chase[k].bite = env.time;
                    env.fx.push((Fx::Hurt, humans[k].p));
                }
            return;
        }
        if b.stun > 0.0 {
            b.stun -= dt;
            return;
        }
        b.stun = (b.stun - dt).max(-STEADY);
        let pace = &env.tune.pace;
        let kind = env.tune.breeds.of(b.breed);
        let legs = 1.0 - LIMP * b.lame;
        let (chases, who) = (b.mode == Mode::Chase, b.target);
        let herds = chases && who.is_some_and(|k| self.herds(env, k, i));
        let keeps = herds && who.is_some_and(|k| self.keeps(k, i));
        let b = &mut self.bodies[i];
        let run = match b.mode {
            Mode::Chase => {
                let Some(k) = b.target else { return };
                let last = self.chase[k].last.unwrap_or(humans[k].p);
                b.yaw = turn_to(b.yaw, yaw_to(b.p, if b.sees { humans[k].p } else { last }), dt * 9.0);
                if reaches(b, REACH) && b.sees {
                    if b.recover <= 0.0 && !crowded {
                        b.hit = 0.5;
                        return;
                    }
                    // Бить пока нельзя: дотягивается отсюда, но дорогу другим освобождает.
                    if b.spot.is_none_or(|s| s.cell == b.node) {
                        settle(b, env.nav.cells[b.node as usize], dt);
                        return;
                    }
                }
                if keeps {
                    // Загоняют: ближе не подходят, пока человек сам идёт куда надо.
                    b.path.clear();
                    b.want = None;
                    return;
                }
                let c = &self.chase[k];
                if let Some(s) = b.spot {
                    (b.flank, b.want) = (None, None);
                    if s.cell == b.node {
                        // Дверь ломают те, кто до неё достаёт, остальные стоят позади.
                        b.path.clear();
                        match s.door.filter(|&d| shut(env.city.w.get(env.nav.cells[d as usize]))) {
                            Some(d) => b.path.push(d),
                            None => {
                                settle(b, env.nav.cells[b.node as usize], dt);
                                return;
                            }
                        }
                    }
                } else {
                    // В обход идут, пока не дошли до своей стороны и пока до человека ещё далеко.
                    let back = !c.back.field.is_empty();
                    // Тяжёлому дело у двери: в обход оно не ходит.
                    if back && b.breed == Breed::Heavy && self.crafts.has(Craft::Roles) || herds {
                        b.flank = None;
                    }
                    if back && b.flank == Some(Side::Right) {
                        // Через другой вход идёт треть: у этого тоже должны шуметь.
                        b.flank = None;
                    } else if let Some(Side::Left) = b.flank.filter(|_| back) {
                        let here = c.back.field.get(b.node as usize).copied().unwrap_or(FAR);
                        let near = c.field.get(b.node as usize).copied().unwrap_or(FAR);
                        if here < NEAR || here == FAR || here > near.saturating_add(LONG) {
                            b.flank = None;
                        }
                    } else if let Some(s) = b.flank {
                        let side = &c.sides[s as usize];
                        let here = side.field.get(b.node as usize).copied().unwrap_or(FAR);
                        let near = c.field.get(b.node as usize).copied().unwrap_or(FAR);
                        if here <= 2 || near < NEAR || here == FAR || here > near.saturating_add(26) {
                            b.flank = None;
                        }
                    }
                    let field = b.flank.map_or(&c.field, |s| if back { &c.back.field } else { &c.sides[s as usize].field });
                    let at = field.get(b.node as usize).copied().unwrap_or(FAR);
                    if at == FAR {
                        // Человек недосягаем: идёт к месту, где его видели.
                        // Дороги не нашлось — следующая попытка не сразу: поиск по всему городу дорог.
                        b.rest -= dt;
                        if b.path.is_empty() && b.rest <= 0.0 {
                            b.want = reach(env.nav, env.links, cell(last)).filter(|&n| n != b.node);
                        }
                    } else {
                        let near = env.nav.near[b.node as usize];
                        // Из равных дорог тело каждые несколько клеток берёт то одну, то другую: погоня идёт веером, а не цепочкой.
                        let next = near.into_iter().filter(|&n| n != NONE).min_by_key(|&n| {
                            let f = field.get(n as usize).copied().unwrap_or(FAR);
                            // Занятая клетка хуже свободной, но назад ради свободной не идут.
                            let held = self.held.get(&n);
                            (f >= at, held.is_some_and(|&o| o != i), f, held.is_none(), mark(i, n / 6))
                        });
                        b.path.clear();
                        b.want = None;
                        if let Some(n) = next.filter(|&n| field[n as usize] < at) {
                            b.path.push(n);
                        }
                    }
                }
                pace.chase
            }
            Mode::Look { at, t, lost } => {
                if b.path.is_empty() && b.want.is_none() {
                    b.yaw += math::sin(env.time * 0.9 + i as f32) * dt * 1.8;
                    // Осмотрелся и идёт дальше по округе: человек где-то рядом. От упавшего не отходят: за ним придут.
                    let watch = self.lamps.iter().any(|l| l.node == at) || humans.iter().any(|h| h.lying && dist(h.p, b.p) < BESIDE);
                    if t > 0.0 && !watch && (t / SNOOP) as i32 != ((t - dt) / SNOOP) as i32 {
                        b.path = stroll(&env.city.w, env.nav, env.rng, b.node, if lost { 12 } else { 7 });
                    }
                    if t <= 0.0 {
                        b.mode = Mode::Duty;
                        b.rest = 0.5;
                    } else {
                        b.mode = Mode::Look { at, t: t - dt, lost };
                    }
                    return;
                }
                if lost || b.rush { pace.seek } else { pace.look }
            }
            Mode::Duty => {
                if b.path.is_empty() && b.want.is_none() {
                    b.rest -= dt;
                    // При обыске в комнате осматриваются кругом.
                    // Почудилось что-то — оборачиваются туда и всматриваются (`turn` ставит зрение), а не крутятся дальше.
                    let search = matches!(self.groups[b.group].task, Task::Search { .. }) && b.aware <= GUESS;
                    b.yaw = if search { (b.yaw + dt * AROUND) % std::f32::consts::TAU } else { turn_to(b.yaw, b.turn, dt * 2.5) };
                    if b.rest <= 0.0 {
                        self.duty(env, i);
                    }
                    return;
                }
                let g = &self.groups[b.group];
                if g.flee.is_some() { pace.chase } else if self.rush && !g.arrived && !matches!(g.task, Task::Rest) { pace.storm } else if matches!(g.task, Task::Rest) || g.arrived && matches!(g.task, Task::Guard | Task::Go) { pace.roam } else { pace.march }
            }
            Mode::Dead => return,
        } * b.pace * legs * if b.mode == Mode::Duty || matches!(b.mode, Mode::Look { lost: false, .. }) { kind.speed.min(1.0) } else { kind.speed };
        let b = &self.bodies[i];
        if b.path.is_empty() {
            let (a, Some(w)) = (b.node, b.want) else { return };
            let (from, to) = (env.nav.cells[a as usize], env.nav.cells[w as usize]);
            let far = (from[0] - to[0]).abs() + (from[2] - to[2]).abs() > 70;
            if far && b.mode == Mode::Duty {
                // Издалека стая идёт по общему полю шагов до цели приказа.
                let g = b.group;
                let Some(o) = self.route(env.nav.cells.len(), g, a) else { return };
                let flow = &self.groups[o].flow;
                let at = |n: u32| flow.get(n as usize).copied().unwrap_or(FAR);
                let (mut k, mut p) = (a, vec![]);
                for _ in 0..14 {
                    let n = env.nav.near[k as usize].into_iter().filter(|&n| n != NONE).min_by_key(|&n| (at(n), mark(i, n / 9)));
                    match n.filter(|&n| at(n) < at(k)) {
                        Some(n) => p.push(n),
                        None => break,
                    }
                    k = p[p.len() - 1];
                }
                if p.len() > 3 {
                    p.reverse();
                    self.bodies[i].path = p;
                    return;
                }
            }
            // Погоня ищет дорогу сразу, остальные ждут шага, где поиск почти не тратили: на один выстрел сбегается дюжина тел.
            let spare = if self.bodies[i].mode == Mode::Chase { 0 } else { CALM };
            if self.budget > spare {
                // Кто-то рядом уже искал дорогу туда и не нашёл. Поиск по всему городу дорог, а толпа под крышей спрашивала бы об одном и том же.
                self.vain.retain(|v| v.2 > env.time);
                // Туда не дойти ни с одной улицы: остров на крыше, запертый двор.
                let cut = |n: u32| env.links.get(n as usize) == Some(&FAR);
                let r = if cut(w) && !cut(a) || self.vain.iter().any(|v| v.1 == w && beside(env.nav.cells[v.0 as usize], from)) {
                    None
                } else {
                    let shun = self.shuns(env, i);
                    let r = self.path(&env.city.w, env.nav, a, w, i as u32, shun);
                    if r.is_none() {
                        self.vain.push((a, w, env.time + VAIN));
                    }
                    r
                };
                let b = &mut self.bodies[i];
                b.want = None;
                if r.is_none() && b.mode == Mode::Chase {
                    b.rest = 3.0;
                }
                b.path = r.unwrap_or_default();
            }
            return;
        }
        // Шаг к следующей клетке.
        let b = &mut self.bodies[i];
        let next = b.path[b.path.len() - 1];
        let c = env.nav.cells[next as usize];
        let block = env.city.w.get(c);
        if shut(block) {
            b.walk += dt * 6.0;
            let hp = env.boards.entry(c).or_insert(env.tune.doors.of(block));
            let old = *hp;
            // Пока другие лезут с той стороны, у двери больше шумят, чем ломают.
            let slow = if b.mode == Mode::Chase && b.target.is_some_and(|k| self.chase[k].stall) { 0.1 } else { 1.0 };
            *hp -= dt * 2.2 * kind.force * slow;
            if *hp <= 0.0 {
                env.boards.remove(&c);
                if matches!(block, B::Planks | B::Glass | B::Prop) {
                    // Окно выбито целиком, шкаф опрокинут: пролезут и остальные.
                    for y in 0..3 {
                        let k = [c[0], c[1] + y, c[2]];
                        if env.city.w.get(k) == block {
                            env.city.w.set(k, B::Air);
                        }
                    }
                } else if env.city.field.gap(c).is_some() {
                    // Ворота или пролом у самолёта: доски падают, двери там нет.
                    env.city.w.set_door(c, B::Air);
                } else {
                    env.city.w.set_door(c, block.opened());
                    self.doors.push((c, 4.0));
                }
                env.fx.push((Fx::Glass, mid(c)));
                // Проём открыт: погоня посчитает дорогу через него.
                self.new_paths();
            } else if (old / 2.0) as i32 != (*hp / 2.0) as i32 {
                env.fx.push((Fx::Boards, mid(c)));
            }
            return;
        }
        // Клетку впереди занял другой из погони: ждёт, пока тот пройдёт.
        if b.mode == Mode::Chase && *self.held.entry(next).or_insert(i) != i && b.rest < PATIENCE {
            b.rest += dt;
            return;
        }
        if block.latched() {
            env.city.w.set_door(c, block.opened());
            self.doors.push((c, 1.6));
            if d < 14.0 {
                env.fx.push((Fx::Door, mid(c)));
            }
        }
        // По лестнице лезут вдвое медленнее человека: он успевает уйти, но не отсидеться.
        let h = env.nav.cells[self.bodies[i].node as usize];
        if (h[0], h[2]) == (c[0], c[2]) && h[1] != c[1] {
            let b = &mut self.bodies[i];
            let up = CLIMB * legs * kind.speed.min(1.0);
            let s = up * dt;
            (b.speed, b.walk) = (up, b.walk + s * 2.4);
            for (k, to) in [(0, c[0] as f32 + 0.5), (2, c[2] as f32 + 0.5)] {
                b.p[k] += (to - b.p[k]).clamp(-s, s);
            }
            let dy = c[1] as f32 - b.p[1];
            b.p[1] += dy.clamp(-s, s);
            if dy.abs() <= s {
                self.arrive(i, next);
            }
            return;
        }
        // Угол из двух шагов срезают наискось, если там чисто: иначе тело ходит по клеткам, как ладья.
        let b = &mut self.bodies[i];
        let (mut next, mut c) = (next, c);
        if let [.., after, _] = b.path[..] {
            let (h, d) = (env.nav.cells[b.node as usize], env.nav.cells[after as usize]);
            let other = [h[0] + d[0] - c[0], h[1], h[2] + d[2] - c[2]];
            let bent = (d[0] - h[0]).abs() == 1 && (d[2] - h[2]).abs() == 1 && h[1] == c[1] && h[1] == d[1];
            if bent && [h, c, d, other].iter().all(|&c| env.city.w.get(c) == B::Air) && env.nav.at(other).is_some() {
                b.path.pop();
                (next, c) = (after, d);
            }
        }
        // На просторе каждый держится своей полосы, в дверях и коридорах — середины.
        let wide = !block.door() && env.nav.near[next as usize][..4].iter().all(|n| *n != NONE);
        let k = if block.door() { 0.0 } else if b.spot.is_some() { LANE } else if wide { 1.5 } else { 0.8 };
        let to = [c[0] as f32 + 0.5 + b.off[0] * k, c[1] as f32, c[2] as f32 + 0.5 + b.off[1] * k];
        let v = [to[0] - b.p[0], to[2] - b.p[2]];
        let l = (v[0] * v[0] + v[1] * v[1]).sqrt();
        // Из-за одного тела на подоконнике ждут и остальные: у окна человек выигрывает время.
        let h = env.nav.cells[b.node as usize];
        let way = [c[0] - h[0], c[2] - h[2]];
        let run = if h[1] != c[1] && (ledge(&env.city.w, c, way) || ledge(&env.city.w, h, way)) { run.min(OVER * legs) } else { run };
        let s = run * dt;
        b.speed = run;
        b.walk += s * 2.4;
        if b.mode != Mode::Chase || !b.sees {
            // Не спеша поворачивает и плечами: рывком разворачиваются только в погоне.
            b.yaw = turn_to(b.yaw, math::atan2(-v[0], -v[1]), dt * if b.mode == Mode::Duty { 5.0 } else { 6.5 });
        }
        if l <= s.max(0.05) {
            b.p = [to[0], b.p[1], to[2]];
            // Вдали от людей шаг большой: остаток времени уходит на следующую клетку, иначе стаи там шли бы медленнее.
            b.late = dt * (1.0 - l / s).clamp(0.0, 1.0);
            self.arrive(i, next);
        } else {
            b.p[0] += v[0] / l * s;
            b.p[2] += v[1] / l * s;
        }
        let b = &mut self.bodies[i];
        let dy = to[1] - b.p[1];
        b.p[1] += dy.clamp(-s * 1.6, s * 1.6);
        if b.path.is_empty() {
            b.p[1] = to[1];
        }
    }

    /// Тело дошло до следующей клетки: прошлую может занять другой.
    fn arrive(&mut self, i: usize, next: u32) {
        let b = &mut self.bodies[i];
        if b.mode == Mode::Chase {
            if self.held.get(&b.node) == Some(&i) {
                self.held.remove(&b.node);
            }
            b.rest = 0.0;
        }
        b.node = next;
        b.path.pop();
    }

    /// Тело отвлекли от обыска: точка, до которой оно не дошло, снова ждёт осмотра. Вызывать до `hunt` и `check`.
    pub(crate) fn leave(&mut self, i: usize) {
        let b = &self.bodies[i];
        if b.mode == Mode::Duty
            && let Some(n) = b.want.or(b.path.first().copied())
            && let Task::Search { left, .. } = &mut self.groups[b.group].task {
                left.push(n);
            }
    }

    /// Тело без дела берёт следующую точку из задания своей стаи.
    fn duty(&mut self, env: &mut Env, i: usize) {
        if !self.crafts.is_empty() && self.play(env, i) {
            return;
        }
        let g = self.bodies[i].group;
        let p = self.bodies[i].p;
        // Найденные убитые мест не занимают: их выход закроет следующий.
        // Две стаи, посланные вместе окружить один дом, делят места между собой, а не встают по двое на одно.
        let mine = &self.groups[g];
        let twin: Vec<bool> = self.groups.iter().enumerate().map(|(k, o)| k == g || matches!((&o.task, &mine.task), (Task::Surround, Task::Surround) | (Task::Trap { .. }, Task::Trap { .. })) && o.place.is_some() && o.place == mine.place).collect();
        let id = self.bodies[..i].iter().filter(|b| twin[b.group] && (b.alive() || b.missed)).count();
        let size = self.bodies.iter().filter(|b| b.group == g && (b.alive() || b.missed)).count();
        let spots = self.groups[g].spots.clone();
        if spots.is_empty() {
            self.bodies[i].rest = 3.0;
            return;
        }
        let r = env.rng.f();
        let there = self.groups[g].arrived;
        let any = spots[(r * 9973.0) as usize % spots.len()];
        let rooms = self.crafts.has(Craft::Rooms) && self.groups[g].place.is_some();
        let (goal, rest, turn) = match &mut self.groups[g].task {
            // Без дела бродят: кто-то стоит и озирается, кто-то плетётся куда глаза глядят, но далеко от своих не уходит.
            Task::Rest | Task::Guard | Task::Go if there => {
                let far = dist(p, mid(env.nav.cells[any as usize])) > 24.0;
                let b = &mut self.bodies[i];
                b.turn = r * 21.0;
                b.rest = 2.0 + r * 9.0;
                if !far && r < 0.3 {
                    return;
                }
                if !far && r < 0.65 {
                    b.path = stroll(&env.city.w, env.nav, env.rng, b.node, 14);
                    return;
                }
                (any, b.rest, r * 21.0)
            }
            Task::Rest => (any, 5.0 + r * 5.0, r * 21.0),
            Task::Guard => (any, 2.0 + r * 4.0, r * 21.0),
            Task::Go => (spots[(id * 3) % spots.len()], 1.0, r * 21.0),
            Task::Ambush | Task::Surround | Task::Trap { .. } => {
                // У кольца первыми в списке выходы дома: их закрывают раньше, чем встают вокруг.
                let ring = !matches!(self.groups[g].task, Task::Ambush);
                // В ловушке каждый второй прячется напротив свободного выхода.
                let hide = match &self.groups[g].task {
                    Task::Trap { hide } if id % 2 == 1 => hide.get(id / 2 % hide.len().max(1)).copied(),
                    Task::Trap { .. } => Some(spots[id / 2 % spots.len()]),
                    _ => None,
                };
                // У самолёта рядом ждут несколько стай: каждая занимает свою часть мест.
                let shift = if self.rush && !ring { g * 7 } else { 0 };
                let s = if let Some(s) = hide { s } else if ring { spots[id % spots.len()] } else { spots[(id * spots.len() / PER.max(size) + shift) % spots.len()] };
                let c = env.nav.cells[s as usize];
                let place = self.groups[g].place.map(|k| env.city.places[k].r);
                let look = match place {
                    _ if self.rush && !ring => yaw_to(mid(c), mid(env.city.field.plane.0)),
                    Some(r) if ring => yaw_to(mid(c), [(r.x0 + r.x1) as f32 / 2.0, 0.0, (r.z0 + r.z1) as f32 / 2.0]),
                    _ => match self.groups[g].plan {
                        // Засада смотрит на вход, а не по сторонам.
                        Some(Plan::Lurk { watch }) => yaw_to(mid(c), mid(env.nav.cells[watch as usize])),
                        _ => r * 21.0,
                    },
                };
                if self.bodies[i].node == s {
                    self.bodies[i].rest = 3.0;
                    self.bodies[i].turn = look + r - 0.5;
                    return;
                }
                (s, 0.5, look)
            }
            Task::Search { left, .. } => {
                // Ближайшая неосмотренная точка; этаж важнее расстояния по плоскости.
                let cells = &env.nav.cells;
                // Умеют обходить дом по порядку: подъезд за подъездом, в каждом снизу вверх, подвал последним. Мимо не проскочить.
                let floor = |n: u32| match (cells[n as usize][1] - G - 1).div_euclid(FLOOR) {
                    f if f < 0 => 100 - f,
                    f => f,
                };
                let flat = |n: u32| (cells[n as usize][0] as f32 - p[0]).abs() + (cells[n as usize][2] as f32 - p[2]).abs();
                let near = |n: u32| flat(n) < WELL;
                let first = if rooms { left.iter().filter(|&&n| near(n)).map(|&n| floor(n)).min() } else { None };
                let best = left.iter().enumerate().filter(|(_, n)| first.is_none_or(|f| near(**n) && floor(**n) == f)).min_by_key(|(_, n)| {
                    let c = cells[**n as usize];
                    ((c[0] as f32 - p[0]).abs() + (c[2] as f32 - p[2]).abs()) as i32 + (c[1] - p[1] as i32).abs() * 5 + ((id as i32 * 7 + **n as i32) % 5)
                });
                match best {
                    Some((k, _)) => (left.swap_remove(k), std::f32::consts::TAU / AROUND, r * 21.0),
                    None => {
                        self.bodies[i].rest = 2.0;
                        return;
                    }
                }
            }
        };
        let b = &mut self.bodies[i];
        b.want = Some(goal);
        b.rest = rest;
        b.turn = turn;
    }
}
