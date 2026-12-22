//! Зрение, погоня, слух и следы: как тела замечают людей.
use crate::*;

impl Horde {
    pub(crate) fn bodies_step(&mut self, env: &mut Env, humans: &[Human], dt: f32, hits: &mut Vec<(usize, f32)>) {
        self.budget = 70_000;
        // Поле расстояний до каждого человека, за которым гонятся. Пока его видит хоть одно тело, погоня знает, где он;
        // потом она идёт к месту, где его видели последний раз.
        for (k, h) in humans.iter().enumerate() {
            self.chase[k].t -= dt;
            let chased = self.bodies.iter().any(|b| b.mode == Mode::Chase && b.target == Some(k));
            if self.bodies.iter().any(|b| b.mode == Mode::Chase && b.target == Some(k) && b.sees) {
                self.chase[k].last = Some(h.p);
            }
            if chased && h.alive && self.chase[k].t <= 0.0
                && let Some(n) = env.nav.snap(cell(self.chase[k].last.unwrap_or(h.p))) {
                    let c = &mut self.chase[k];
                    c.t = 0.2;
                    if n != c.at || c.field.is_empty() {
                        c.field = env.nav.field(n, 90);
                        c.at = n;
                    }
                }
        }
        // Погоня за тем, кого больше нет, кончается.
        for b in &mut self.bodies {
            if b.mode == Mode::Chase && b.target.is_none_or(|k| !humans[k].alive) {
                b.mode = Mode::Duty;
                b.target = None;
                b.told = false;
                b.path.clear();
                b.want = None;
            }
        }
        let eyes = env.tune.eyes.clone();
        let mut sees_any = vec![false; humans.len()];
        let mut lost = vec![false; humans.len()];
        for i in 0..self.bodies.len() {
            if !self.bodies[i].alive() {
                continue;
            }
            let p = self.bodies[i].p;
            let chase = self.bodies[i].mode == Mode::Chase;
            // Кто ближе всех; в погоне — за кем гонится.
            let near = match self.bodies[i].target.filter(|_| chase) {
                Some(k) => Some((dist(p, humans[k].p), k)),
                None => humans.iter().enumerate().filter(|h| h.1.alive).map(|(k, h)| (dist(p, h.p), k)).min_by(|a, b| a.0.total_cmp(&b.0)),
            };
            self.bodies[i].since += dt;
            // Зрение: пять раз в секунду и только рядом с людьми.
            let reach = |h: &Human| if chase { h.far.max(eyes.chase) } else { h.far };
            let close = humans.iter().any(|h| h.alive && dist(p, h.p) < h.far.max(eyes.chase));
            if close && self.bodies[i].since > 0.2 {
                let k = self.bodies[i].since;
                self.bodies[i].since = 0.0;
                let from = [p[0], p[1] + 1.6, p[2]];
                // Каждый человек рядом: видно ли его и как быстро растёт уверенность.
                let mut look: Vec<(usize, bool, f32)> = vec![];
                for (n, h) in humans.iter().enumerate() {
                    let d = dist(p, h.p);
                    if !h.alive || d >= h.far.max(eyes.chase) {
                        continue;
                    }
                    let side = turn_to(self.bodies[i].yaw, yaw_to(p, h.p), 9.0) - self.bodies[i].yaw;
                    let ahead = side.abs() < eyes.cone;
                    let sees = d < reach(h) && (ahead || d < eyes.touch || (chase && side.abs() < eyes.cone_chase)) && h.aim.iter().any(|&a| env.city.w.sees(from, a));
                    let mut rate = if sees { h.vis * (9.0 / d.max(2.0)).min(3.0) } else { -0.25 };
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
                    let b = &mut self.bodies[i];
                    b.sees = sees;
                    if sees {
                        b.saw = Some(hp);
                    }
                    b.aware = (b.aware + rate * k).clamp(0.0, 1.3);
                    if sees && b.aware > 0.35 && b.mode == Mode::Duty {
                        b.turn = yaw_to(p, hp);
                        b.rest = b.rest.max(0.8);
                    }
                    if b.aware >= 1.0 && !chase {
                        b.mode = Mode::Chase;
                        b.target = Some(who);
                        b.path.clear();
                        b.sending = env.tune.send;
                        env.fx.push((Fx::Spotted, p));
                    }
                }
            }
            let b = &mut self.bodies[i];
            if let (Mode::Chase, Some(k)) = (b.mode, b.target) {
                if b.sees && b.stun <= 0.0 {
                    b.sending -= dt;
                    if b.sending <= 0.0 {
                        sees_any[k] = true;
                        b.told = true;
                    }
                }
                if !b.sees {
                    lost[k] = true;
                }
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
        // Тела не стоят друг в друге.
        for i in 0..self.bodies.len() {
            for j in i + 1..self.bodies.len() {
                let (a, b) = (&self.bodies[i], &self.bodies[j]);
                let v = [a.p[0] - b.p[0], a.p[2] - b.p[2]];
                let l = v[0] * v[0] + v[1] * v[1];
                if l < 0.36 && (a.p[1] - b.p[1]).abs() < 1.0 && a.alive() && b.alive() {
                    let l = l.sqrt().max(0.05);
                    for (n, s) in [(i, 1.0), (j, -1.0)] {
                        for a in 0..2 {
                            let o = &mut self.bodies[n].off[a];
                            *o = (*o + s * v[a] / l * dt * 0.8).clamp(-0.3, 0.3);
                        }
                    }
                }
            }
        }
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
            for b in &mut self.bodies {
                if b.alive() && b.mode != Mode::Chase && dist(b.p, me) < 22.0 {
                    b.mode = Mode::Chase;
                    b.target = Some(k);
                    b.sending = 0.0;
                    b.aware = 1.0;
                    b.saw = Some(me);
                    b.path.clear();
                }
            }
        } else if lost && time - self.seen[k].t > 2.5 && self.bodies.iter().all(|b| !mine(b) || !b.sees) {
            let told = self.bodies.iter().any(|b| mine(b) && b.told);
            // Не успели передать — ищут там, где видели сами.
            let at = if told { self.seen[k].at } else { self.bodies.iter().find(|b| mine(b)).and_then(|b| b.saw).or(self.chase[k].last).unwrap_or(h.p) };
            let n = env.nav.snap(cell(at)).unwrap_or(0);
            let spots = around(env.nav, n, 30, 4);
            let mut i = 0;
            for b in &mut self.bodies {
                if mine(b) {
                    let goal = spots[i % spots.len()];
                    i += 1;
                    b.check(goal, 9.0, true);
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

    /// Шум: ближайшие тела сразу идут проверить и передают услышанное улью. quiet — тихий звук (шаги, скрип),
    /// его слышат только в радиусе и не считают срочным.
    pub fn noise(&mut self, env: &mut Env, at: V3, r: f32, what: &str, quiet: bool) {
        let mut near: Vec<(f32, usize)> = vec![];
        for (i, b) in self.bodies.iter().enumerate() {
            let d = dist([b.p[0], at[1], b.p[2]], at) + (b.p[1] - at[1]).abs() * 2.2;
            let k = if matches!(self.groups[b.group].task, Task::Ambush) { 1.4 } else { 1.0 };
            if b.alive() && d < r * k {
                near.push((d, i));
            }
        }
        if near.is_empty() {
            return;
        }
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        let Some(n) = env.nav.snap(cell(at)) else { return };
        let mut sent = 0;
        for &(d, i) in &near {
            if sent >= if r > 50.0 { 12 } else { 3 } || (quiet && d > r) {
                break;
            }
            // Слышат направление, а не точное место.
            let blur = (d * 0.12) as i32;
            let c = env.nav.cells[n as usize];
            let k = [c[0] + env.rng.range(-blur, blur + 1), c[1], c[2] + env.rng.range(-blur, blur + 1)];
            let goal = env.nav.snap(k).unwrap_or(n);
            let b = &mut self.bodies[i];
            if b.mode == Mode::Duty || matches!(b.mode, Mode::Look { lost: false, .. }) {
                b.check(goal, 6.0, false);
                b.aware = b.aware.max(0.15);
                sent += 1;
            }
        }
        if env.time - self.noise_t > 4.0 || r > 20.0 {
            self.noise_t = env.time;
            self.noises += 1;
            // Передают трое ближайших: убьют одного, дойдёт от другого.
            for &(d, i) in near.iter().take(3) {
                let err = d * 0.12;
                let (k, c) = (err as i32, cell(at));
                let at = [c[0] + env.rng.range(-k, k + 1), c[1], c[2] + env.rng.range(-k, k + 1)];
                self.note(env, i, News::Noise { id: self.noises, what: what.to_string(), quiet, at, near: d < 8.0, err });
            }
        }
    }

    /// Раз в секунду тела замечают открытые двери, выпотрошенные ящики и убитых сородичей, проверяют место и передают улью.
    fn evidence(&mut self, env: &mut Env) {
        let tick = (env.time * 20.0) as usize;
        let missed: Vec<usize> = (0..self.bodies.len()).filter(|&i| self.bodies[i].missed).collect();
        for i in (0..self.bodies.len()).filter(|i| (i + tick).is_multiple_of(20)) {
            if !self.bodies[i].alive() {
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
            let far = env.tune.trace;
            let mut found = vec![];
            if let Some(&c) = self.traces.doors.iter().find(|&&c| see(c, far) && !self.sent(|n| matches!(n, News::Door(d) if *d == c))) {
                self.doors.push((c, 3.0));
                found.push((News::Door(c), c));
            }
            if let Some(&c) = self.traces.boxes.iter().find(|&&c| see(c, far) && !self.sent(|n| matches!(n, News::Box(d) if *d == c))) {
                found.push((News::Box(c), c));
            }
            if let Some(&k) = missed.iter().find(|&&k| see(cell(self.bodies[k].p), env.tune.corpse) && !self.sent(|n| matches!(n, News::Corpse(d) if *d == k))) {
                found.push((News::Corpse(k), cell(self.bodies[k].p)));
            }
            let car = env.city.car;
            if self.traces.car_work && see(car, far) && env.rng.chance(0.2) && !self.sent(|n| matches!(n, News::Car)) {
                found.push((News::Car, car));
            }
            for (news, c) in found {
                self.note(env, i, news);
                if self.bodies[i].mode == Mode::Duty
                    && let Some(n) = env.nav.snap(c) {
                        self.bodies[i].check(n, 6.0, false);
                    }
            }
        }
    }
}
