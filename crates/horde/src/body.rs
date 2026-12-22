//! Одно тело: как оно ходит, ломает двери, бьёт и что делает без приказа.
use crate::*;
use std::collections::VecDeque;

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
    pub stun: f32,
    pub hit: f32,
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
            group,
            mode: Mode::Duty,
            target: None,
            aware: 0.0,
            sending: 0.0,
            told: false,
            missed: false,
            stun: 0.0,
            hit: 0.0,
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
        }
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
}

impl Horde {
    /// Ход тела. near — ближайший человек (для погони — тот, за кем гонится): расстояние и номер.
    pub(crate) fn act_body(&mut self, env: &mut Env, humans: &[Human], i: usize, dt: f32, near: Option<(f32, usize)>, hits: &mut Vec<(usize, f32)>) {
        let d = near.map_or(f32::INFINITY, |n| n.0);
        let b = &mut self.bodies[i];
        b.speed = 0.0;
        if b.hit > 0.0 {
            // Замах: ударит, если человек не отскочил.
            b.hit -= dt;
            if b.hit <= 0.0 && b.stun <= 0.0 && d < 1.75
                && let Some((_, k)) = near {
                    hits.push((k, BITE));
                    env.fx.push((Fx::Hurt, humans[k].p));
                }
            return;
        }
        if b.stun > 0.0 {
            b.stun -= dt;
            return;
        }
        let run = match b.mode {
            Mode::Chase => {
                let Some(k) = b.target else { return };
                let last = self.chase[k].last.unwrap_or(humans[k].p);
                b.yaw = turn_to(b.yaw, yaw_to(b.p, if b.sees { humans[k].p } else { last }), dt * 9.0);
                if d < 1.45 && b.sees {
                    b.hit = 0.5;
                    return;
                }
                let field = &self.chase[k].field;
                let at = field.get(b.node as usize).copied().unwrap_or(FAR);
                if at == FAR {
                    // Человек недосягаем: идёт к месту, где его видели.
                    if b.path.is_empty() {
                        b.want = env.nav.snap(cell(last));
                    }
                } else {
                    let near = env.nav.near[b.node as usize];
                    let next = near.into_iter().filter(|&n| n != NONE).min_by_key(|&n| field[n as usize]);
                    b.path.clear();
                    b.want = None;
                    if let Some(n) = next.filter(|&n| field[n as usize] < at) {
                        b.path.push(n);
                    }
                }
                4.35
            }
            Mode::Look { at, t, lost } => {
                if b.path.is_empty() && b.want.is_none() {
                    b.yaw += math::sin(env.time * 0.9 + i as f32) * dt * 1.8;
                    if t <= 0.0 {
                        b.mode = Mode::Duty;
                        b.rest = 0.5;
                    } else {
                        b.mode = Mode::Look { at, t: t - dt, lost };
                    }
                    return;
                }
                if lost { 4.2 } else { 2.6 }
            }
            Mode::Duty => {
                if b.path.is_empty() && b.want.is_none() {
                    b.rest -= dt;
                    b.yaw = turn_to(b.yaw, b.turn, dt * 2.5);
                    if b.rest <= 0.0 {
                        self.duty(env, i);
                    }
                    return;
                }
                if matches!(self.groups[b.group].task, Task::Rest | Task::Guard) { 1.4 } else { 2.9 }
            }
            Mode::Dead => return,
        };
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
                    self.groups[g].wave = VecDeque::from([s]);
                }
                if self.groups[g].flow.get(a as usize).is_none_or(|&v| v == FAR) && !self.groups[g].wave.is_empty() {
                    self.groups[g].wait = true;
                    return;
                }
                let flow = &self.groups[g].flow;
                let at = |n: u32| flow.get(n as usize).copied().unwrap_or(FAR);
                let (mut k, mut p) = (a, vec![]);
                for _ in 0..14 {
                    let n = env.nav.near[k as usize].into_iter().filter(|&n| n != NONE).min_by_key(|&n| at(n));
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
                let r = self.path(env.nav, a, w);
                let b = &mut self.bodies[i];
                b.want = None;
                b.path = r.unwrap_or_default();
            }
            return;
        }
        // Шаг к следующей клетке.
        let b = &mut self.bodies[i];
        let next = b.path[b.path.len() - 1];
        let c = env.nav.cells[next as usize];
        let block = env.city.w.get(c);
        if matches!(block, B::Boards | B::Locked | B::Planks | B::Glass) {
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
        let b = &mut self.bodies[i];
        let door = matches!(block, B::Door | B::DoorOpen);
        let k = if door { 0.0 } else { 1.0 };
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

    /// Тело без дела берёт следующую точку из задания своей стаи.
    fn duty(&mut self, env: &mut Env, i: usize) {
        let g = self.bodies[i].group;
        let p = self.bodies[i].p;
        let id = self.bodies[..i].iter().filter(|b| b.group == g).count();
        let spots = self.groups[g].spots.clone();
        if spots.is_empty() {
            self.bodies[i].rest = 3.0;
            return;
        }
        let r = env.rng.f();
        let (goal, rest, turn) = match &mut self.groups[g].task {
            Task::Rest => {
                if r < 0.6 {
                    self.bodies[i].rest = 4.0 + r * 8.0;
                    self.bodies[i].turn = r * 21.0;
                    return;
                }
                (spots[(r * 9973.0) as usize % spots.len()], 5.0 + r * 5.0, r * 21.0)
            }
            Task::Guard => (spots[(r * 9973.0) as usize % spots.len()], 2.0 + r * 4.0, r * 21.0),
            Task::Go => (spots[(id * 3) % spots.len()], 1.0, r * 21.0),
            Task::Ambush | Task::Surround => {
                let s = spots[id * spots.len() / PER.max(id + 1) % spots.len()];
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
                    Some((k, _)) => (left.swap_remove(k), 0.7, r * 21.0),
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
