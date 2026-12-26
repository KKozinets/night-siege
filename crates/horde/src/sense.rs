//! Зрение, погоня, слух и следы: как тела замечают людей.
use crate::sleep::{LAZY, nearest};
use crate::*;

/// Столько секунд тело стоит и слушает после шороха.
const HARK: f32 = 2.5;
/// Настороженность, при которой следующего шороха хватает, чтобы пойти на него.
const WARY: f32 = 0.2;
/// Дольше DIN секунд дверь ради обходящих не придерживают, а когда они дошли, дают им ещё SPARE.
const DIN: f32 = 18.0;
const SPARE: f32 = 3.0;

/// Столб дыма над огнём: полуширина и высота, клетки.
const SMOKE: [f32; 2] = [1.7, 3.6];
/// Проходит ли взгляд из a в b сквозь дым над одним из огней.
fn smoky(fires: &[V3], a: V3, b: V3) -> bool {
    let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let flat = (d[0] * d[0] + d[2] * d[2]).max(1e-6);
    fires.iter().any(|f| {
        let t = (((f[0] - a[0]) * d[0] + (f[2] - a[2]) * d[2]) / flat).clamp(0.0, 1.0);
        let [x, y, z] = [a[0] + d[0] * t - f[0], a[1] + d[1] * t - f[1], a[2] + d[2] * t - f[2]];
        x * x + z * z < SMOKE[0] * SMOKE[0] && (-0.5..SMOKE[1]).contains(&y)
    })
}

impl Horde {
    pub(crate) fn bodies_step(&mut self, env: &mut Env, humans: &[Human], dt: f32, hits: &mut Vec<(usize, f32)>) {
        self.budget = body::NODES;
        self.roads = 2;
        // Поля погони за разными людьми считаются в разные шаги: четыре подряд заметны как рывок.
        let mut fields = 2;
        self.ahead.clear();
        // Поле расстояний до каждого человека, за которым гонятся. Пока его видит хоть одно тело, погоня знает, где он;
        // потом она идёт к месту, где его видели последний раз.
        for (k, h) in humans.iter().enumerate() {
            self.chase[k].t -= dt;
            let chased = self.bodies.iter().any(|b| b.mode == Mode::Chase && b.target == Some(k));
            if self.bodies.iter().any(|b| b.mode == Mode::Chase && b.target == Some(k) && b.sees) {
                let c = &mut self.chase[k];
                c.last = Some(h.p);
                if dist(c.anchor, h.p) > 1.5 {
                    (c.anchor, c.moved) = (h.p, env.time);
                }
            }
            if chased && h.alive && self.chase[k].t <= 0.0 && fields > 0
                && let Some(n) = reach(env.nav, env.links, cell(self.chase[k].last.unwrap_or(h.p))) {
                    let c = &mut self.chase[k];
                    c.t = 0.2;
                    if n != c.at || c.field.is_empty() {
                        fields -= 1;
                        c.field = hound(&env.city.w, env.nav, n, 90, std::mem::take(&mut c.field), &[]);
                        c.at = n;
                    }
                }
            self.flanks(env, k, h, chased, dt, &mut fields);
        }
        // Погоня за тем, кого больше нет, кончается.
        for b in &mut self.bodies {
            if b.mode == Mode::Chase && b.target.is_none_or(|k| !humans[k].alive) {
                // Над упавшим стоят и ждут тех, кто за ним придёт.
                b.mode = if b.target.is_some_and(|k| humans[k].lying) { Mode::Look { at: b.node, t: WATCH, lost: false } } else { Mode::Duty };
                b.target = None;
                b.told = false;
                b.path.clear();
                b.want = None;
            }
        }
        self.rings(env, humans);
        self.hold();
        let eyes = env.tune.eyes.clone();
        let mut sees_any = vec![false; humans.len()];
        let mut lost = vec![false; humans.len()];
        for i in 0..self.bodies.len() {
            if !self.bodies[i].alive() {
                continue;
            }
            let p = self.bodies[i].p;
            let chase = self.bodies[i].mode == Mode::Chase;
            // Далеко от всех людей тело живёт теми же правилами, но крупными шагами. Каждый шаг в своей очереди, чтобы работа шла ровно.
            let b = &mut self.bodies[i];
            let dt = if !chase && nearest(humans, p) > env.tune.away {
                b.late += dt;
                if b.asleep || !(self.tick.wrapping_add(i as u32)).is_multiple_of(LAZY) {
                    continue;
                }
                std::mem::take(&mut b.late)
            } else {
                b.late = 0.0;
                dt
            };
            // Кто ближе всех; в погоне — за кем гонится.
            let near = match self.bodies[i].target.filter(|_| chase) {
                Some(k) => Some((dist(p, humans[k].p), k)),
                None => humans.iter().enumerate().filter(|h| h.1.alive).map(|(k, h)| (dist(p, h.p), k)).min_by(|a, b| a.0.total_cmp(&b.0)),
            };
            self.bodies[i].since += dt;
            // Зрение: пять раз в секунду и только рядом с людьми. Слепое вместо этого слышит шаги, если между ним и человеком нет стены.
            let kind = env.tune.breeds.of(self.bodies[i].breed);
            let asleep = self.bodies[i].asleep;
            let blind = kind.eyes <= 0.0 || asleep;
            let ears = kind.ears * if asleep { env.tune.sleep.ears } else { 1.0 };
            let limit = |h: &Human| if blind { (h.steps * ears).max(eyes.touch) } else { h.far.max(eyes.chase) * kind.eyes };
            let reach = |h: &Human| if blind || chase { limit(h) } else { h.far * kind.eyes };
            let close = humans.iter().any(|h| h.alive && dist(p, h.p) < limit(h));
            if !close {
                // Дальше предела видимости не видно никого, даже того, на кого только что смотрели.
                self.bodies[i].sees = false;
            }
            if close && self.bodies[i].since > 0.2 {
                // Пока людей рядом не было, время копилось: первый взгляд не длиннее обычного.
                let k = self.bodies[i].since.min(0.25);
                self.bodies[i].since = 0.0;
                let from = [p[0], p[1] + 1.6, p[2]];
                // Каждый человек рядом: видно ли его и как быстро растёт уверенность.
                let mut look: Vec<(usize, bool, f32)> = vec![];
                for (n, h) in humans.iter().enumerate() {
                    let d = dist(p, h.p);
                    if !h.alive || d >= limit(h) {
                        continue;
                    }
                    let side = turn_to(self.bodies[i].yaw, yaw_to(p, h.p), 9.0) - self.bodies[i].yaw;
                    let ahead = side.abs() < eyes.cone;
                    let sees = d < reach(h) && (blind || ahead || d < eyes.touch || (chase && side.abs() < eyes.cone_chase)) && h.aim.iter().any(|&a| env.city.w.sees(from, a)) && (blind || d < eyes.touch || !smoky(&self.smoke, from, h.aim[0]));
                    let mut rate = if !sees { -0.25 } else if blind { (0.5 * limit(h) / d.max(1.0)).min(eyes.sure) } else { h.vis * (9.0 * kind.eyes / d.max(2.0)).min(3.0) };
                    if sees && ahead && d < eyes.touch {
                        rate = rate.max(eyes.sure);
                    }
                    if sees && h.slime && !chase {
                        // Своего улей не разглядывает, пока тот не бежит и не вплотную.
                        rate *= if h.loud { 0.8 } else if d < 2.5 { 0.35 } else { 0.03 };
                    }
                    look.push((n, sees, rate));
                }
                // В погоне тело смотрит на свою цель, иначе на самого заметного.
                let target = self.bodies[i].target.filter(|_| chase);
                let focus = target
                    .and_then(|t| look.iter().find(|l| l.0 == t))
                    .or_else(|| look.iter().filter(|l| l.1).max_by(|a, b| a.2.total_cmp(&b.2).then(b.0.cmp(&a.0))))
                    .or_else(|| near.and_then(|(_, t)| look.iter().find(|l| l.0 == t)))
                    .or(look.first())
                    .copied();
                if let Some((who, sees, rate)) = focus {
                    let hp = humans[who].p;
                    let known = !chase && self.bodies[i].aware + rate * k >= 1.0;
                    let holds = known && self.holds(env, &humans[who], i);
                    if known && !holds {
                        self.leave(i);
                    }
                    let b = &mut self.bodies[i];
                    b.sees = sees;
                    if sees {
                        b.saw = Some(hp);
                    }
                    b.aware = (b.aware + rate * k).clamp(0.0, 1.3);
                    if sees && b.aware > body::GUESS && b.mode == Mode::Duty {
                        b.turn = yaw_to(p, hp);
                        b.rest = b.rest.max(0.8);
                    }
                    if holds {
                        // Узнало, но ждёт своего часа: только провожает взглядом.
                        b.aware = b.aware.min(0.95);
                    } else if b.aware >= 1.0 && !chase {
                        b.hunt(i, who, env.tune.send);
                        env.fx.push((Fx::Spotted, p));
                        self.pounce(i, who, hp, env.tune.send);
                    }
                }
            }
            if self.bodies[i].asleep {
                continue;
            }
            let b = &mut self.bodies[i];
            let mut call = None;
            if let (Mode::Chase, Some(k)) = (b.mode, b.target) {
                if b.sees && b.stun <= 0.0 {
                    b.sending -= dt;
                    if b.sending <= 0.0 {
                        sees_any[k] = true;
                        if !b.told {
                            call = Some((b.group, humans[k].p));
                        }
                        b.told = true;
                    }
                }
                if !b.sees {
                    lost[k] = true;
                }
            }
            if let Some((g, at)) = call.filter(|_| !self.crafts.is_empty()) {
                self.return_all(env.nav, g, at);
            }
            // Тот, кто только что бросился в погоню, дальше считает расстояние до своей цели.
            let near = match self.bodies[i].target.filter(|_| self.bodies[i].mode == Mode::Chase) {
                Some(k) => Some((dist(p, humans[k].p), k)),
                None => near,
            };
            self.act_body(env, humans, i, dt, near, hits);
        }
        for (k, h) in humans.iter().enumerate() {
            self.report_sight(env, k, h, sees_any[k], lost[k]);
        }
        self.evidence(env);
        self.jostle(&env.city.w, env.nav, dt);
    }

    /// Обход: места слева и справа от человека, чуть дальше него, если смотреть от погони. Часть тел идёт к ним, пока остальные идут в лоб.
    fn flanks(&mut self, env: &Env, k: usize, h: &Human, chased: bool, dt: f32, fields: &mut i32) {
        self.chase[k].turn -= dt;
        if !chased || !h.alive || self.chase[k].turn > 0.0 || *fields <= 0 || self.chase[k].field.is_empty() {
            return;
        }
        self.chase[k].turn = 0.7;
        if self.crafts.has(Craft::Pincer) && self.behind(env, k, h, fields) {
            return;
        }
        let me = self.chase[k].last.unwrap_or(h.p);
        let (mut sum, mut n) = ([0.0f32; 2], 0.0f32);
        for b in self.bodies.iter().filter(|b| b.mode == Mode::Chase && b.target == Some(k)) {
            sum = [sum[0] + b.p[0], sum[1] + b.p[2]];
            n += 1.0;
        }
        let v = [me[0] - sum[0] / n, me[2] - sum[1] / n];
        let l = math::hypot(v[0], v[1]).max(0.1);
        let v = [v[0] / l, v[1] / l];
        for (s, side) in [-1.0f32, 1.0].into_iter().enumerate() {
            // Стена или вода на пути — берётся место поближе.
            let place = [(9.0f32, 6.0f32), (6.0, 4.0), (4.0, 1.0)].into_iter().find_map(|(out, past)| {
                let at = [me[0] + v[0] * past - v[1] * out * side, me[1], me[2] + v[1] * past + v[0] * out * side];
                env.nav.snap(cell(at)).filter(|&n| self.chase[k].field.get(n as usize).is_some_and(|&d| d < 40))
            });
            let way = &mut self.chase[k].sides[s];
            match place {
                Some(n) if n != way.at || way.field.is_empty() => {
                    *fields -= 1;
                    *way = Way { field: hound(&env.city.w, env.nav, n, 60, std::mem::take(&mut way.field), &[]), at: n };
                }
                Some(_) => {}
                None => way.field.clear(),
            }
        }
    }

    /// Человек в доме или за оградой, и входов туда несколько: погоня делится. Одни идут ближним, треть — в обход через другой.
    /// false — другого входа нет, обход считают как на улице.
    fn behind(&mut self, env: &Env, k: usize, h: &Human, fields: &mut i32) -> bool {
        let me = self.chase[k].last.unwrap_or(h.p);
        let c = cell(me);
        let place = env.city.place_at(c);
        if self.chase[k].doors.as_ref().map(|d| d.0) != place {
            (self.chase[k].doors, self.chase[k].front, self.chase[k].din) = (None, None, 0.0);
        }
        let (w, nav) = (&env.city.w, env.nav);
        let Some(p) = place else {
            self.chase[k].back.field.clear();
            self.chase[k].stall = false;
            return false;
        };
        let r = env.city.places[p].r;
        if self.chase[k].doors.is_none() {
            let open = !(c[1] + 2..NY).any(|y| w.get([c[0], y, c[2]]).solid());
            let mut all: Vec<Vec<u32>> = if open { ways::breaches(nav, env.links, r).into_iter().map(|b| b.cells).collect() } else { vec![] };
            if all.len() < 2 {
                // Вход со всеми клетками рядом: створок бывает две, и порог проходят наискось.
                let span = |c: Cell| (0..27).filter_map(|j| nav.at([c[0] + j % 3 - 1, c[1] + j / 9 - 1, c[2] + j / 3 % 3 - 1])).filter(|&n| !outdoor(w, nav.cells[n as usize])).collect();
                all = ways(env.city, nav, r).into_iter().map(|e| span(e.at)).collect();
            }
            self.chase[k].doors = Some((p, all));
            self.chase[k].front = None;
        }
        // Чем заходит погоня, идущая в лоб: первый вход на пути ближайшего тела снаружи.
        let chase = &self.chase[k];
        let field = &chase.field;
        let steps = |n: u32| field.get(n as usize).copied().unwrap_or(FAR);
        let doors = chase.doors.as_ref().map_or(&[][..], |d| &d.1[..]);
        let mut front = chase.front;
        if front.is_none() {
            let out = self.bodies.iter().filter(|b| b.mode == Mode::Chase && b.target == Some(k) && steps(b.node) != FAR).min_by_key(|b| (steps(b.node), b.node));
            let mut n = out.map(|b| b.node);
            while let Some(m) = n {
                front = doors.iter().position(|d| d.contains(&m));
                if front.is_some() {
                    break;
                }
                n = nav.near[m as usize].into_iter().filter(|&x| x != NONE).min_by_key(|&x| (steps(x), x)).filter(|&x| steps(x) < steps(m));
            }
        }
        let Some(f) = front.filter(|_| doors.len() > 1 || !doors.is_empty() && env.city.places[p].floors < 3) else {
            self.chase[k].back.field.clear();
            self.chase[k].stall = false;
            return false;
        };
        let (bar, core) = (doors[f].clone(), chase.at);
        self.chase[k].front = front;
        if bar.contains(&core) {
            self.chase[k].back.field.clear();
            return false;
        }
        if self.chase[k].back.at != core || self.chase[k].back.field.is_empty() {
            let old = std::mem::take(&mut self.chase[k].back.field);
            *fields -= 1;
            // Вокруг большого места идти дольше.
            let far = 120 + (r.w() + r.d()) as u16;
            self.chase[k].back = Way { field: hound(w, nav, core, far, old, &bar), at: core };
        }
        // Пока обходящие в пути, у двери шумят и не спешат.
        let back = &self.chase[k].back.field;
        let going = self.bodies.iter().any(|b| b.mode == Mode::Chase && b.target == Some(k) && b.flank == Some(Side::Left) && back.get(b.node as usize).is_some_and(|&d| d != FAR));
        let c = &mut self.chase[k];
        if going {
            c.until = env.time + SPARE;
        }
        c.stall = self.crafts.has(Craft::Knock) && env.time < c.until && c.din < DIN;
        if c.stall {
            c.din += 0.7;
        }
        true
    }

    /// Улей узнаёт, что человека видно или что его потеряли.
    fn report_sight(&mut self, env: &mut Env, k: usize, h: &Human, sees: bool, lost: bool) {
        let me = h.p;
        let time = env.time;
        let mine = |b: &Body| b.mode == Mode::Chase && b.target == Some(k);
        if sees {
            let s = &mut self.seen[k];
            let fresh = time - s.t;
            if fresh > 3.0 {
                // Прошлая встреча была давно: куда он идёт теперь, ещё не видно.
                s.dir = [0.0; 2];
            } else if fresh > 0.4 {
                s.dir = [(me[0] - s.at[0]) / fresh, (me[2] - s.at[2]) / fresh];
            }
            if fresh > 12.0 {
                let g = self.bodies.iter().find(|b| b.told && b.sees && mine(b)).map_or(0, |b| b.group);
                env.events.push(Event::Sight { who: k, g, at: cell(me), slime: h.slime, gun: h.gun });
            }
            if fresh > 0.4 {
                s.at = me;
                s.t = time;
            }
            // Кто рядом, бросается помогать: это рефлекс стаи, а не стратегия.
            let mut pack = self.bodies.iter().filter(|b| b.alive() && mine(b)).count();
            for i in 0..self.bodies.len() {
                if pack >= env.tune.eyes.most {
                    break;
                }
                let b = &self.bodies[i];
                if b.alive() && !b.asleep && b.mode != Mode::Chase && dist(b.p, me) < env.tune.eyes.help && (self.crafts.is_empty() || self.groups[b.group].flee.is_none() && !matches!(b.mode, Mode::Look { at, .. } if self.at_lamp(at))) {
                    self.leave(i);
                    let b = &mut self.bodies[i];
                    b.hunt(i, k, 0.0);
                    pack += 1;
                    b.aware = 1.0;
                    b.saw = Some(me);
                }
            }
        } else if lost && time - self.seen[k].t > 2.5 && self.bodies.iter().all(|b| !mine(b) || !b.sees) {
            let told = self.bodies.iter().any(|b| mine(b) && b.told);
            // Не успели передать — ищут там, где видели сами.
            let at = if told { self.seen[k].at } else { self.bodies.iter().find(|b| mine(b)).and_then(|b| b.saw).or(self.chase[k].last).unwrap_or(h.p) };
            let n = reach(env.nav, env.links, cell(at)).unwrap_or(0);
            let spots = around(env.nav, n, 30, 11);
            let mut i = 0;
            for b in &mut self.bodies {
                if mine(b) {
                    let goal = spots[i % spots.len()];
                    i += 1;
                    b.check(goal, 18.0, true);
                    b.target = None;
                    b.told = false;
                    b.saw = None;
                }
            }
            if told {
                env.events.push(Event::Lost { who: k, at: cell(at), dir: self.seen[k].dir });
                self.seen[k].t = -999.0;
            }
        }
    }

    /// Во сколько раз дальше обычного слышит тело: засада прислушивается, слепое живёт слухом, остальные одинаково с первого дня.
    fn ears(&self, env: &Env, b: &Body) -> f32 {
        (if !b.asleep && matches!(self.groups[b.group].task, Task::Ambush) { 1.4 } else { 1.0 }) * env.tune.breeds.of(b.breed).ears * if b.asleep { env.tune.sleep.ears } else { 1.0 }
    }

    /// Шум радиуса r. До каждого тела он доходит через двери, стены и перекрытия (`Echo`), и от того, что осталось,
    /// зависит ответ: повернуть голову, пойти проверить, бежать, сойтись всей округой. Кто шумел, человек или город, тело не знает.
    /// quiet — тихий звук (шаги, скрип): разуму о нём говорят, но не срочно.
    pub fn noise(&mut self, env: &mut Env, at: V3, r: f32, what: &str, quiet: bool) {
        let law = &env.tune.hearing;
        let near: Vec<(usize, f32)> = self.bodies.iter().enumerate().filter(|(_, b)| b.alive()).map(|(i, b)| (i, r * self.ears(env, b))).filter(|&(i, far)| dist(self.bodies[i].p, at) < far).collect();
        let Some(far) = near.iter().map(|n| n.1).reduce(f32::max) else { return };
        let mut echo = std::mem::take(&mut self.echo);
        echo.spread(&env.city.w, at, r, far, &law.muffle);
        // Дорога звука до тела и сколько клеток слышимости от него осталось.
        let mut heard: Vec<(f32, f32, usize)> = near.into_iter().filter_map(|(i, far)| echo.way(&env.city.w, self.bodies[i].p).filter(|&d| d < far).map(|d| (d, far - d, i))).collect();
        self.echo = echo;
        heard.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.2.cmp(&b.2)));
        // Посреди реки и над котлованом встать негде: на такой шум выходят к краю, туда, где его услышал ближайший.
        let Some(n) = heard.first().map(|h| env.nav.snap(cell(at)).unwrap_or(self.bodies[h.2].node)) else { return };
        let Acts { check, run, gather, .. } = law.act;
        let mut sent = 0;
        // Сходятся к месту, но не в одну точку.
        let ways = around(env.nav, n, 12, 7);
        for &(d, left, i) in &heard {
            // Слышат направление, а не точное место.
            let blur = (d * law.blur) as i32;
            let c = env.nav.cells[n as usize];
            let k = [c[0] + env.rng.range(-blur, blur + 1), c[1], c[2] + env.rng.range(-blur, blur + 1)];
            let b = &self.bodies[i];
            if !matches!(b.mode, Mode::Duty | Mode::Look { lost: false, .. }) {
                continue;
            }
            // Кто идёт гасить свет, на другой шум не сворачивает: между генератором и самолётом так и бегали бы без толку.
            if matches!(b.mode, Mode::Look { at, .. } if self.at_lamp(at)) {
                continue;
            }
            // Засада и сторожа с места не сходят, но улью о шуме передадут.
            if self.deaf(i) {
                continue;
            }
            // Второй шорох подряд уже не кажется: тело идёт посмотреть.
            let again = b.aware >= WARY;
            let act = if left >= gather.from { gather } else if left >= run.from { run } else if left >= check.from || again { check } else { Act::default() };
            if sent < act.most {
                // Мимо дома может оказаться крыша без лестницы: туда дорогу искали бы по всему кварталу и не нашли.
                let near = if blur < 3 { None } else { env.nav.snap(k).filter(|&g| env.links[g as usize] != FAR) };
                // При штурме на мотор прожекторов идут прямо к нему: он гудит без остановки, и мимо не проскочить.
                let motor = self.lamps.iter().find(|l| self.rush && dist(mid(l.at), at) < 3.0).map(|l| l.node);
                let goal = motor.or(near).unwrap_or(ways[sent % ways.len()]);
                self.leave(i);
                let b = &mut self.bodies[i];
                b.check(goal, 6.0, false);
                b.rush = left >= run.from;
                b.aware = b.aware.max(0.15);
                sent += 1;
            } else {
                self.listen(i, k);
            }
        }
        // Тот, кому только показалось, улью не говорит. Кто не проснулся, тоже.
        let sure: Vec<(f32, f32, usize)> = heard.into_iter().filter(|h| h.1 >= check.from && !self.bodies[h.2].asleep).take(3).collect();
        if !sure.is_empty() && (env.time - self.noise_t > 4.0 || r > 20.0) {
            self.noise_t = env.time;
            self.noises += 1;
            // Передают трое, кому слышнее всех: убьют одного, дойдёт от другого.
            for (d, left, i) in sure {
                let err = d * law.blur;
                let (k, c) = (err as i32, cell(at));
                let at = [c[0] + env.rng.range(-k, k + 1), c[1], c[2] + env.rng.range(-k, k + 1)];
                self.note(env, i, News::Noise { id: self.noises, what: what.to_string(), quiet, at, near: d < 8.0, err, all: left >= gather.from });
            }
        }
    }

    /// Сколько клеток слышимости останется у звука радиуса r из точки at, когда он дойдёт до стоящего в p обычного тела. 0 — не слышно.
    pub fn loudness(&mut self, w: &World, tune: &Tuning, at: V3, r: f32, p: V3) -> f32 {
        self.echo.spread(w, at, r, r, &tune.hearing.muffle);
        self.echo.way(w, p).map_or(0.0, |d| (r - d).max(0.0))
    }

    /// Тело замерло и повернулось на звук. Тех, кто идёт по приказу, шорох не останавливает.
    fn listen(&mut self, i: usize, at: Cell) {
        let b = &self.bodies[i];
        let idle = b.path.is_empty() && b.want.is_none();
        if b.mode != Mode::Duty || !(idle || matches!(self.groups[b.group].task, Task::Rest)) {
            return;
        }
        let b = &mut self.bodies[i];
        b.path.clear();
        b.want = None;
        b.turn = yaw_to(b.p, mid(at));
        b.rest = b.rest.max(HARK);
        // Удар со спины ещё возможен: насторожилось, но человека не видит.
        b.aware = b.aware.max((b.aware + 0.25).min(0.45));
    }

    /// Раз в секунду тела замечают открытые двери, выпотрошенные ящики, кровь, гильзы, выбитые окна и убитых сородичей, проверяют место и передают улью.
    fn evidence(&mut self, env: &mut Env) {
        let tick = (env.time * 20.0) as usize;
        self.traces.marks.retain(|m| m.kind != Clue::Blood || env.time - m.t < DRY);
        let missed: Vec<usize> = (0..self.bodies.len()).filter(|&i| self.bodies[i].missed).collect();
        for i in (0..self.bodies.len()).filter(|i| (i + tick).is_multiple_of(20)) {
            if !self.bodies[i].alive() || self.bodies[i].asleep {
                continue;
            }
            let p = self.bodies[i].p;
            let from = [p[0], p[1] + 1.6, p[2]];
            let w = &env.city.w;
            let see = |c: Cell, far: f32| {
                let m = mid(c);
                dist(m, p) < far && (m[1] - p[1]).abs() < 2.5 && {
                    let l = dist([m[0], m[1] + 0.5, m[2]], from);
                    let d = std::array::from_fn(|a| ([m[0], m[1] + 0.5, m[2]][a] - from[a]) / l);
                    w.ray(from, d, l - 0.9, |b| !b.clear()).is_none()
                }
            };
            let kind = env.tune.breeds.of(self.bodies[i].breed);
            let far = env.tune.trace * kind.eyes;
            let mut found = vec![];
            if let Some(&c) = self.traces.doors.iter().find(|&&c| see(c, far) && !self.sent(|n| matches!(n, News::Door(d) if *d == c))) {
                self.doors.push((c, 3.0));
                found.push((News::Door(c), c));
            }
            if let Some(&c) = self.traces.boxes.iter().find(|&&c| see(c, far) && !self.sent(|n| matches!(n, News::Box(d) if *d == c))) {
                found.push((News::Box(c), c));
            }
            let seen = &env.tune.hearing.marks;
            let clear = |k: Clue| match k {
                Clue::Window => seen.window,
                Clue::Boards => seen.boards,
                Clue::Blood => seen.blood,
                Clue::Shells => seen.shells,
                Clue::Breach => seen.breach,
            };
            if let Some(m) = self.traces.marks.iter().rev().find(|m| see(m.at, clear(m.kind) * kind.eyes) && !self.sent(|n| matches!(n, News::Clue(k, c) if (*k, *c) == (m.kind, m.at)))) {
                found.push((News::Clue(m.kind, m.at), m.at));
            }
            if let Some(&k) = missed.iter().find(|&&k| see(cell(self.bodies[k].p), env.tune.corpse * kind.eyes) && !self.sent(|n| matches!(n, News::Corpse(d) if *d == k))) {
                found.push((News::Corpse(k), cell(self.bodies[k].p)));
            }
            if let Some(at) = self.traces.work && see(at, far) && env.rng.chance(0.2) && !self.sent(|n| matches!(n, News::Work(_))) {
                found.push((News::Work(at), at));
            }
            for (news, c) in found {
                // По кровавому следу идут от пятна к пятну, не дожидаясь, пока осмотрятся у первого.
                let trail = matches!(news, News::Clue(Clue::Blood, _));
                self.note(env, i, news);
                let b = &self.bodies[i];
                if !self.deaf(i) && (b.mode == Mode::Duty || trail && b.path.is_empty() && matches!(b.mode, Mode::Look { lost: false, .. }))
                    && let Some(n) = env.nav.snap(c) {
                        self.leave(i);
                        self.bodies[i].check(n, 6.0, false);
                    }
            }
        }
    }
}
