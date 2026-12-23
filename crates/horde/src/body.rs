//! Одно тело: как оно ходит, ломает двери, бьёт и что делает без приказа.
use crate::*;
use std::collections::VecDeque;

/// Ближе стольких шагов обходить уже поздно: бросаются все.
const NEAR: u16 = 8;
/// После удара тело собирается с силами: в эту щель человек бьёт в ответ или вырывается.
const AGAIN: f32 = 0.7;
/// Скорость на приставной и пожарной лестнице. Человек лезет со скоростью 2.8.
const CLIMB: f32 = 1.6;
/// Как быстро тело поворачивается, осматривая комнату, радиан в секунду.
const AROUND: f32 = 3.0;
/// Столько секунд после оглушения новый удар ранит, но не сбивает.
pub(crate) const STEADY: f32 = 0.9;
/// Больше стольких тел на одного человека сразу не замахивается: иначе толпа убивает за две секунды и вырваться нельзя.
const CLAWS: usize = 2;
/// С такого расстояния тело замахивается.
const REACH: f32 = 1.45;
/// Больше стольких тел в одной клетке дверь не ломают: остальные ждут позади.
const JAM: usize = 3;
/// Раз в столько секунд тело, проверяющее место, идёт дальше.
const SNOOP: f32 = 4.0;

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
    /// Секунд до следующего замаха после удара.
    recover: f32,
    /// Фаза шага для анимации.
    pub walk: f32,
    pub speed: f32,
    pub since: f32,
    pub sees: bool,
    /// Где тело само в последний раз видело человека, за которым гонится.
    pub(crate) saw: Option<V3>,
    pub(crate) node: u32,
    pub(crate) path: Vec<u32>,
    pub(crate) want: Option<u32>,
    pub(crate) rest: f32,
    pub(crate) off: [f32; 2],
    pub(crate) turn: f32,
    /// Своя скорость: одни волочат ноги, другие идут бодрее.
    pace: f32,
    /// В какую сторону тело обходит человека в этой погоне. None — идёт прямо.
    flank: Option<Side>,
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
            recover: 0.0,
            walk: r.f() * 6.0,
            speed: 0.0,
            since: 0.0,
            sees: false,
            saw: None,
            node,
            path: vec![],
            want: None,
            rest: r.f() * 5.0,
            off: [r.f() * 0.5 - 0.25, r.f() * 0.5 - 0.25],
            turn: r.f() * 6.28,
            pace: 0.86 + r.f() * 0.26,
            flank: None,
        }
    }
    /// Тело этого вида, со своим запасом здоровья.
    pub(crate) fn of(self, breed: Breed, t: &Tuning) -> Self {
        Body { breed, hp: t.breeds.of(breed).hp, ..self }
    }
    pub fn alive(&self) -> bool {
        self.mode != Mode::Dead
    }
    /// Пойти проверить место и осмотреться там t секунд.
    pub(crate) fn check(&mut self, at: u32, t: f32, lost: bool) {
        self.mode = Mode::Look { at, t, lost };
        self.path.clear();
        self.want = Some(at);
    }
    /// Броситься в погоню за человеком who. Кто идёт в лоб, а кто в обход, решает номер тела: стая расходится сама.
    pub(crate) fn hunt(&mut self, i: usize, who: usize, sending: f32) {
        self.mode = Mode::Chase;
        self.target = Some(who);
        self.sending = sending;
        self.path.clear();
        self.want = None;
        self.rest = 0.0;
        self.flank = [None, Some(Side::Left), Some(Side::Right), None, Some(Side::Right), Some(Side::Left)][i * 5 % 6];
    }
}

/// Что делать телу рядом с человеком, чтобы толпа встала кругом, а не друг в друге.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Place {
    /// Место своё: подходить и бить.
    Free,
    /// Шаг в сторону по кругу.
    Round(u32),
    /// Вокруг человека занято.
    Wait,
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
    l < 0.3 || w.ray(from, d.map(|v| v / l), l, |b| b.solid() && b != B::Fence).is_none()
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
        let place = near.filter(|n| n.0 < 6.0 && self.bodies[i].mode == Mode::Chase && self.bodies[i].sees).map(|(_, k)| self.place(env.nav, i, k, humans[k].p));
        let b = &mut self.bodies[i];
        b.speed = 0.0;
        b.recover -= dt;
        if b.hit > 0.0 {
            // Замах: ударит, если человек не отскочил.
            b.hit -= dt;
            if b.hit <= 0.0 {
                b.recover = AGAIN;
            }
            if b.hit <= 0.0 && b.stun <= 0.0 && reaches(b, 1.75)
                && let Some((_, k)) = near {
                    hits.push((k, env.tune.breeds.of(b.breed).bite));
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
                    // Место уже занято: обходит человека, а не встаёт в затылок.
                    let Some(Place::Round(n)) = place else { return };
                    b.path = vec![n];
                } else if place == Some(Place::Wait) {
                    return;
                } else {
                    let c = &self.chase[k];
                    // В обход идут, пока не дошли до своей стороны и пока до человека ещё далеко.
                    if let Some(s) = b.flank {
                        let side = &c.sides[s as usize];
                        let here = side.field.get(b.node as usize).copied().unwrap_or(FAR);
                        let near = c.field.get(b.node as usize).copied().unwrap_or(FAR);
                        if here <= 2 || near < NEAR || here == FAR || here > near.saturating_add(26) {
                            b.flank = None;
                        }
                    }
                    let field = b.flank.map_or(&c.field, |s| &c.sides[s as usize].field);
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
                        let next = near.into_iter().filter(|&n| n != NONE).min_by_key(|&n| (field.get(n as usize).copied().unwrap_or(FAR), mark(i, n / 6)));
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
                    // Осмотрелся и идёт дальше по округе: человек где-то рядом.
                    if t > 0.0 && (t / SNOOP) as i32 != ((t - dt) / SNOOP) as i32 {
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
                if lost { pace.seek } else { pace.look }
            }
            Mode::Duty => {
                if b.path.is_empty() && b.want.is_none() {
                    b.rest -= dt;
                    // При обыске в комнате осматриваются кругом.
                    let search = matches!(self.groups[b.group].task, Task::Search { .. });
                    b.yaw = if search { (b.yaw + dt * AROUND) % std::f32::consts::TAU } else { turn_to(b.yaw, b.turn, dt * 2.5) };
                    if b.rest <= 0.0 {
                        self.duty(env, i);
                    }
                    return;
                }
                let g = &self.groups[b.group];
                if matches!(g.task, Task::Rest) || g.arrived && matches!(g.task, Task::Guard | Task::Go) { pace.roam } else { pace.march }
            }
            Mode::Dead => return,
        } * b.pace;
        let b = &self.bodies[i];
        if b.path.is_empty() {
            let (a, Some(w)) = (b.node, b.want) else { return };
            let (from, to) = (env.nav.cells[a as usize], env.nav.cells[w as usize]);
            let far = (from[0] - to[0]).abs() + (from[2] - to[2]).abs() > 70;
            if far && b.mode == Mode::Duty {
                // Издалека стая идёт по общему полю шагов до цели приказа.
                let g = b.group;
                if self.groups[g].flow.is_empty() {
                    if self.roads == 0 {
                        return;
                    }
                    self.roads -= 1;
                    let s = self.groups[g].spots[0];
                    let mut f = vec![FAR; env.nav.cells.len()];
                    f[s as usize] = 0;
                    self.groups[g].flow = f;
                    (self.groups[g].wave, self.groups[g].done) = (VecDeque::from([s]), 0);
                }
                if self.groups[g].flow.get(a as usize).is_none_or(|&v| v == FAR) && !self.groups[g].wave.is_empty() {
                    self.groups[g].wait = true;
                    return;
                }
                let flow = &self.groups[g].flow;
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
            if self.budget > 0 {
                let r = self.path(&env.city.w, env.nav, a, w, i as u32);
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
            let (at, who) = (b.node, b.target);
            if b.mode == Mode::Chase && self.bodies[..i].iter().filter(|o| o.mode == Mode::Chase && o.node == at && o.target == who).count() >= JAM {
                return;
            }
            let b = &mut self.bodies[i];
            b.walk += dt * 6.0;
            let hp = env.boards.entry(c).or_insert(if block == B::Glass { 2.0 } else { 16.0 });
            let old = *hp;
            *hp -= dt * 2.2;
            if *hp <= 0.0 {
                env.boards.remove(&c);
                if matches!(block, B::Planks | B::Glass) {
                    // Окно выбито целиком: через него пролезут и остальные.
                    for y in 0..3 {
                        let k = [c[0], c[1] + y, c[2]];
                        if env.city.w.get(k) == block {
                            env.city.w.set(k, B::Air);
                        }
                    }
                } else {
                    env.city.w.set_door(c, B::DoorOpen);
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
        if block == B::Door {
            env.city.w.set_door(c, B::DoorOpen);
            self.doors.push((c, 1.6));
            if d < 14.0 {
                env.fx.push((Fx::Door, mid(c)));
            }
        }
        // По лестнице лезут вдвое медленнее человека: он успевает уйти, но не отсидеться.
        let h = env.nav.cells[self.bodies[i].node as usize];
        if (h[0], h[2]) == (c[0], c[2]) && h[1] != c[1] {
            let b = &mut self.bodies[i];
            let s = CLIMB * dt;
            (b.speed, b.walk) = (CLIMB, b.walk + s * 2.4);
            for (k, to) in [(0, c[0] as f32 + 0.5), (2, c[2] as f32 + 0.5)] {
                b.p[k] += (to - b.p[k]).clamp(-s, s);
            }
            let dy = c[1] as f32 - b.p[1];
            b.p[1] += dy.clamp(-s, s);
            if dy.abs() <= s {
                b.node = next;
                b.path.pop();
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
        let wide = !matches!(block, B::Door | B::DoorOpen) && env.nav.near[next as usize][..4].iter().all(|n| *n != NONE);
        let k = if matches!(block, B::Door | B::DoorOpen) { 0.0 } else if wide { 1.5 } else { 0.8 };
        let to = [c[0] as f32 + 0.5 + b.off[0] * k, c[1] as f32, c[2] as f32 + 0.5 + b.off[1] * k];
        let v = [to[0] - b.p[0], to[2] - b.p[2]];
        let l = (v[0] * v[0] + v[1] * v[1]).sqrt();
        let s = run * dt;
        b.speed = run;
        b.walk += s * 2.4;
        if b.mode != Mode::Chase || !b.sees {
            b.yaw = turn_to(b.yaw, math::atan2(-v[0], -v[1]), dt * 8.0);
        }
        if l <= s.max(0.05) {
            b.p = [to[0], b.p[1], to[2]];
            b.node = next;
            b.path.pop();
        } else {
            b.p[0] += v[0] / l * s;
            b.p[2] += v[1] / l * s;
        }
        let dy = to[1] - b.p[1];
        b.p[1] += dy.clamp(-s * 1.6, s * 1.6);
        if b.path.is_empty() {
            b.p[1] = to[1];
        }
    }

    /// Как телу i встать у человека k: вокруг него восемь клеток, и каждая вмещает одного.
    fn place(&self, nav: &Nav, i: usize, k: usize, me: V3) -> Place {
        let core = self.chase[k].at;
        let (Some(&c), node) = (nav.cells.get(core as usize), self.bodies[i].node) else { return Place::Free };
        // Человек на заборе или уже отошёл: круг вокруг пустого места не нужен.
        if dist(mid(c), me) > 1.0 {
            return Place::Free;
        }
        let near = |n: u32| nav.near[n as usize].into_iter().filter(|&n| n != NONE);
        // Восемь клеток по кругу; None — стена.
        const ROUND: [(i32, i32); 8] = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)];
        let ring: [Option<u32>; 8] = ROUND.map(|(x, z)| [0, 1, -1].into_iter().find_map(|y| nav.at([c[0] + x, c[1] + y, c[2] + z])));
        let others = || self.bodies.iter().enumerate().filter(|(j, o)| *j != i && o.mode == Mode::Chase && o.target == Some(k));
        let mut busy = [false; 8];
        for (_, o) in others() {
            if let Some(r) = ring.iter().position(|n| *n == Some(o.node)) {
                busy[r] = true;
            }
        }
        let open = |r: usize| ring[r].is_some() && !busy[r];
        if node == core {
            // В одной клетке с человеком не стоят.
            return near(node).find(|n| ring.iter().zip(busy).any(|(r, b)| *r == Some(*n) && !b)).map_or(Place::Free, Place::Round);
        }
        let Some(mine) = ring.iter().position(|n| *n == Some(node)) else {
            // Второй ряд: пока вокруг человека нет места, стоят поодаль.
            let next = near(node).any(|n| ring.contains(&Some(n)));
            return if next && !(0..8).any(open) { Place::Wait } else { Place::Free };
        };
        if !others().any(|(j, o)| j < i && o.node == node) {
            // С угла круга не всегда достать; ближе подходят, только если там свободно.
            let far = math::hypot(self.bodies[i].p[0] - me[0], self.bodies[i].p[2] - me[2]) >= REACH;
            return if far && mine % 2 == 1 && !open((mine + 1) % 8) && !open(mine - 1) { Place::Wait } else { Place::Free };
        }
        // Ближайшая свободная клетка в ту или другую сторону, если дотуда можно пройти по кругу.
        for d in 1..5 {
            for step in [1, 7] {
                let way = |s: usize| (mine + step * s) % 8;
                if open(way(d)) && (0..d).all(|s| ring[way(s)].is_some_and(|a| near(a).any(|n| Some(n) == ring[way(s + 1)]))) {
                    return ring[way(1)].map_or(Place::Free, Place::Round);
                }
            }
        }
        Place::Free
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
        let g = self.bodies[i].group;
        let p = self.bodies[i].p;
        // Найденные убитые мест не занимают: их выход закроет следующий.
        let id = self.bodies[..i].iter().filter(|b| b.group == g && (b.alive() || b.missed)).count();
        let spots = self.groups[g].spots.clone();
        if spots.is_empty() {
            self.bodies[i].rest = 3.0;
            return;
        }
        let r = env.rng.f();
        let there = self.groups[g].arrived;
        let any = spots[(r * 9973.0) as usize % spots.len()];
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
            Task::Ambush | Task::Surround => {
                // У кольца первыми в списке выходы дома: их закрывают раньше, чем встают вокруг.
                let ring = matches!(self.groups[g].task, Task::Surround);
                let s = if ring { spots[id % spots.len()] } else { spots[id * spots.len() / PER.max(id + 1) % spots.len()] };
                let c = env.nav.cells[s as usize];
                let place = self.groups[g].place.map(|k| env.city.places[k].r);
                let look = match place {
                    Some(r) if matches!(self.groups[g].task, Task::Surround) => yaw_to(mid(c), [(r.x0 + r.x1) as f32 / 2.0, 0.0, (r.z0 + r.z1) as f32 / 2.0]),
                    _ => r * 21.0,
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
                let best = left.iter().enumerate().min_by_key(|(_, n)| {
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
