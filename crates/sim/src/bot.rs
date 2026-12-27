//! Выживший-программа: ищет еду, воду, оружие, детали для машины (в режиме «Побег») или обыскивает всё подряд, бежит от погони, отбивается.
//! Нужен для прогонов без графики (`run`) и для тестов: партия с ботом на одном сиде всегда одинакова.
use crate::*;

/// Что бот хочет сделать в этот кадр.
pub enum Drive {
    /// Обычный шаг игры с этим вводом.
    Step(Input),
    /// Бот застрял вне графа путей: поднять его на клетку и сделать шаг.
    Lift(Input),
    /// Цель недостижима, бот её вычеркнул: шаг не делать, подумать снова.
    Skip,
}

#[derive(Default)]
pub struct Bot {
    path: Vec<u32>,
    goal: u32,
    stuck: f32,
    last: V3,
    bad: Set<Cell>,
    /// Ящик, к которому идёт, когда ничего срочного не нужно.
    chest: Option<Cell>,
    since: f32,
    press: f32,
    /// Сколько раз подряд застрял по дороге к одной цели: после пятого раза бот ищет другую.
    tries: u32,
    /// Выбранный ящик: его бросают, только если другой заметно ближе, иначе бот мечется между двумя равными.
    now: Option<Cell>,
    /// Осторожный: от погони убегает и прячется, как человек, а не идёт дальше по делам.
    careful: bool,
    /// Сколько ещё секунд бродить наугад: оттуда, где стоит, ни к чему не пройти.
    lost: f32,
    skips: u32,
    /// Куда бежит, шаги с конца, и сколько ещё секунд не передумает.
    away: Vec<u32>,
    think: f32,
    /// Сколько ещё секунд сидеть тихо после погони.
    hide: f32,
}

impl Bot {
    pub fn new() -> Self {
        Bot { goal: NONE, ..Default::default() }
    }

    pub fn careful() -> Self {
        Bot { careful: true, ..Self::new() }
    }

    /// Куда бежать от погони: туда, куда сам доберёшься раньше тел, и лучше под крышу, с глаз долой.
    fn flee(g: &Game, me: V3, here: u32) -> Vec<u32> {
        let mut theirs = vec![FAR; g.nav.cells.len()];
        let mut bodies: Vec<V3> = g.horde.bodies.iter().filter(|b| b.alive() && b.mode == Mode::Chase && dist(b.p, me) < 45.0).map(|b| b.p).collect();
        bodies.sort_by(|a, b| dist(*a, me).total_cmp(&dist(*b, me)));
        for p in bodies.iter().take(4) {
            if let Some(n) = g.nav.snap(cell(*p)) {
                theirs.iter_mut().zip(g.nav.field(n, 110)).for_each(|(a, b)| *a = (*a).min(b));
            }
        }
        // Шаги только по тем местам, где он окажется раньше тел, и мимо запертых дверей.
        let mut mine = vec![FAR; g.nav.cells.len()];
        let mut q = std::collections::VecDeque::from([here]);
        let mut back = vec![NONE; g.nav.cells.len()];
        mine[here as usize] = 0;
        while let Some(c) = q.pop_front() {
            let k = mine[c as usize] + 1;
            for n in g.nav.near[c as usize] {
                if k <= 70 && n != NONE && mine[n as usize] == FAR && (theirs[n as usize] as i32) * 3 > k as i32 * 2 + 3 && !{ let b = g.c.w.get(g.nav.cells[n as usize]); b.locked() || matches!(b, B::Boards | B::Prop) } {
                    mine[n as usize] = k;
                    back[n as usize] = c;
                    q.push_back(n);
                }
            }
        }
        let score = |n: usize| {
            let (a, b) = (mine[n] as i32, (theirs[n] as i32).min(140));
            let c = g.nav.cells[n];
            let roof = (2..6).any(|y| g.c.w.get([c[0], c[1] + y, c[2]]).solid());
            // Человек бежит почти вдвое быстрее тел, но выдыхается.
            (a >= 12 && a != FAR as i32 && b * 3 > a * 2 + 12).then_some(b * 2 - a + if roof { 25 } else { 0 })
        };
        let Some((_, mut n)) = (0..mine.len()).filter_map(|n| score(n).map(|s| (s, n))).max_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1))) else { return vec![] };
        let mut p = vec![n as u32];
        // Начинает с середины своей клетки: иначе цепляется за угол. Вниз прыгают, вверх нет, поэтому идём по запомненному пути.
        while back[n] != NONE {
            n = back[n] as usize;
            p.push(n as u32);
        }
        p
    }

    /// Ближайший ящик с нужной вещью и признак «это машина».
    fn next_goal(&mut self, g: &Game, k: usize) -> Option<(Cell, bool)> {
        let m = &g.players[k];
        // При равных расстояниях — меньшая клетка, чтобы выбор не зависел от порядка в таблице.
        let want = |i: Item| g.loot.iter().filter(|(c, v)| v.contains(&i) && !self.bad.contains(*c)).map(|x| *x.0).min_by_key(|c| ((dist(mid(*c), m.p) * 10.0) as i32 - if self.now == Some(*c) { 40 } else { 0 }, *c));
        if m.water < 35.0 && m.has(Item::Water) == 0
            && let Some(c) = want(Item::Water) {
                return Some((c, false));
            }
        if m.food < 30.0 && m.has(Item::Can) == 0
            && let Some(c) = want(Item::Can) {
                return Some((c, false));
            }
        if m.weapon.is_none()
            && let Some(c) = want(Item::Knife) {
                return Some((c, false));
            }
        if g.setup.aim != Aim::Car {
            // Обыскивает ближайшее и не бросает начатое, если по дороге что-то оказалось ближе.
            // Слишком долго идёт к одному ящику: значит, застрял.
            if let Some(c) = self.chest.filter(|_| g.time - self.since > 120.0) {
                self.bad.insert(c);
            }
            if self.chest.is_none_or(|c| g.opened.contains(&c) || self.bad.contains(&c)) {
                self.since = g.time;
                self.chest = g.loot.keys().filter(|c| !g.opened.contains(*c) && !g.bare(**c) && !self.bad.contains(*c)).min_by_key(|c| ((dist(mid(**c), m.p) * 10.0) as i32, **c)).copied();
            }
            return self.chest.map(|c| (c, false));
        }
        for (n, (i, need)) in g.rules.car.iter().enumerate() {
            if g.parts[n] + m.has(*i) < *need {
                return want(*i).map(|c| (c, false));
            }
        }
        Some((g.c.car, true))
    }

    /// Решение на один кадр за игрока k.
    pub fn drive(&mut self, g: &Game, k: usize, dt: f32) -> Drive {
        let me = &g.players[k];
        let mut i = Input { yaw: me.yaw, pitch: 0.0, ..Default::default() };
        let danger = g.horde.bodies.iter().filter(|b| b.mode == Mode::Chase && b.alive()).map(|b| dist(b.p, me.p)).fold(99.0, f32::min);
        // Перевязка: стоит на месте, пока рядом никого.
        if me.act.is_some_and(|a| a.job.auto() && !a.job.mobile(&g.rules)) && danger > 6.0 {
            return Drive::Step(i);
        }
        if danger > 10.0 && me.health.bleeding() && me.has(Item::Bandage) > 0 {
            i.item = Some(Item::Bandage)
        } else if me.food < 40.0 && me.has(Item::Can) > 0 {
            i.item = Some(Item::Can)
        } else if me.water < 50.0 && me.has(Item::Water) > 0 {
            i.item = Some(Item::Water)
        } else if danger > 10.0 && me.hp < 60.0 && me.has(Item::Medkit) > 0 {
            i.item = Some(Item::Medkit)
        }
        self.press -= dt;
        if self.careful
            && let Some(i) = self.escape(g, k, i, danger, dt) {
                return Drive::Step(i);
            }
        if self.lost > 0.0 {
            self.lost -= dt;
            i.yaw = (g.time as i32 / 4 * 2) as f32;
            i.go = [0.0, 1.0];
            i.jump = g.time.fract() < 0.1;
            return Drive::Step(i);
        }
        let Some((c, car)) = self.next_goal(g, k) else { return Drive::Step(i) };
        self.now = Some(c);
        let at = [mid(c)[0], c[1] as f32 + 0.5, mid(c)[2]];
        let e = me.eye();
        let near = dist(e, at) < 2.6 && g.target(k).is_some_and(|t| if car { g.at_car(t.0) } else { t.0 == c || t.0 == [c[0], c[1] + 1, c[2]] });
        let aim = |i: &mut Input, p: V3| {
            let v = [p[0] - e[0], p[1] - e[1], p[2] - e[2]];
            i.yaw = math::atan2(-v[0], -v[2]);
            i.pitch = math::atan2(v[1], (v[0] * v[0] + v[2] * v[2]).sqrt());
        };
        // Падает с высоты: скоро приземлится сам. Поднятый в воздухе не опустился бы уже никогда.
        let Some(here) = g.nav.snap(cell(me.p)) else { return if me.ground { Drive::Lift(i) } else { Drive::Step(i) } };
        let goal = [(1, 0), (-1, 0), (0, 1), (0, -1), (2, 0), (0, 4), (-1, 1), (2, 1)].iter().flat_map(|(x, z)| [0, -1].map(|y| [c[0] + x, c[1] + y, c[2] + z])).filter_map(|c| g.nav.at(c)).find(|&n| g.main(n));
        let Some(goal) = goal else {
            if car {
                // Другой машины нет: ждать, а не думать вечно об одном и том же.
                return Drive::Step(i);
            }
            self.bad.insert(c);
            return Drive::Skip;
        };
        if near || (here == goal && dist(e, at) < 3.0) {
            aim(&mut i, at);
            i.hold = near;
            i.press = near && self.press <= 0.0;
            if i.press {
                self.press = 0.4
            }
            self.stuck += dt;
            if self.stuck > 25.0 {
                self.bad.insert(c);
                self.stuck = 0.0;
            }
        } else {
            if self.goal != goal || self.path.is_empty() || self.stuck > 2.0 {
                let f = g.nav.field(goal, FAR - 1);
                let mut p = vec![];
                let mut n = here;
                while f[n as usize] != 0 && f[n as usize] != FAR {
                    let next = *g.nav.near[n as usize].iter().filter(|n| **n != NONE).min_by_key(|n| f[**n as usize]).expect("сосед на пути");
                    // Обратно в одностороннем месте не подняться: такой путь никуда не ведёт.
                    if f[next as usize] >= f[n as usize] {
                        p.clear();
                        break;
                    }
                    n = next;
                    p.push(n);
                }
                p.reverse();
                // Дойти нельзя или уже на месте, а ящик не достать: другой цели, кроме машины, есть замена.
                if p.is_empty() && !car {
                    self.skips += 1;
                    if self.skips > 12 {
                        // Дело не в ящиках: сам забрался туда, откуда пути нет. Слезет, если походит.
                        (self.skips, self.lost) = (0, 4.0);
                        return Drive::Step(i);
                    }
                    self.bad.insert(c);
                    return Drive::Skip;
                }
                self.skips = 0;
                self.path = p;
                if self.goal != goal {
                    self.goal = goal;
                    self.tries = 0;
                }
                // Дошёл, а до вещи не дотянуться: это тоже тупик.
                if self.stuck > 2.0 || self.path.is_empty() {
                    i.jump = true;
                    self.stuck = 0.0;
                    self.tries += 1;
                    if self.tries > 5 {
                        self.tries = 0;
                        self.bad.insert(c);
                    }
                }
            }
            if let Some(&n) = self.path.last() {
                let t = mid(g.nav.cells[n as usize]);
                let climb = rungs(g, me, g.nav.cells[n as usize]);
                aim(&mut i, climb.unwrap_or([t[0], e[1], t[2]]));
                if climb.is_none() && (t[0] - me.p[0]).abs() + (t[2] - me.p[2]).abs() < 0.35 {
                    self.path.pop();
                }
                i.go = [0.0, 1.0];
                i.jump |= climb.is_none() && player::hop(me, &g.c.w, i.yaw);
                i.run = danger < 20.0 || (me.stamina > 70.0 && self.path.len() > 80 && g.time as i32 % 3 == 0);
                if g.target(k).is_some_and(|t| t.1.locked() || matches!(t.1, B::Boards | B::Prop)) {
                    i.hold = true;
                    i.go = [0.0; 2];
                    self.stuck = 0.0;
                }
                if g.target(k).is_some_and(|t| t.1.latched()) && self.press <= 0.0 {
                    i.press = true;
                    self.press = 0.4;
                }
            }
            self.stuck = if dist(self.last, me.p) < 0.02 { self.stuck + dt } else { 0.0 };
            self.last = me.p;
        }
        if danger < g.arm(k) + 0.2 && me.swing <= 0.0
            && let Some(b) = g.horde.bodies.iter().filter(|b| b.alive()).min_by(|a, b| dist(a.p, me.p).total_cmp(&dist(b.p, me.p))) {
                let p = b.p;
                aim(&mut i, [p[0], p[1] + 1.1, p[2]]);
                i.attack = true;
            }
        Drive::Step(i)
    }

    /// Погоня: бежать, пока тела близко, потом посидеть тихо. None — опасности нет, можно заниматься делами.
    fn escape(&mut self, g: &Game, k: usize, mut i: Input, danger: f32, dt: f32) -> Option<Input> {
        let me = &g.players[k];
        self.think -= dt;
        self.hide -= dt;
        if danger < 30.0 {
            self.hide = 15.0;
            let here = g.nav.snap(cell(me.p))?;
            if self.think <= 0.0 || self.away.is_empty() && self.think < 1.5 {
                self.think = 2.0;
                self.away = Self::flee(g, me.p, here);
                self.path.clear();
            }
        } else if self.hide <= 0.0 {
            self.away.clear();
            return None;
        }
        let Some(&n) = self.away.last() else {
            // Бежать некуда — отбивается обычный бот; погоня отстала — сидит.
            i.crouch = true;
            return (danger >= 30.0).then_some(i);
        };
        let (t, e) = (mid(g.nav.cells[n as usize]), me.eye());
        i.yaw = math::atan2(-(t[0] - e[0]), -(t[2] - e[2]));
        if (t[0] - me.p[0]).abs() + (t[2] - me.p[2]).abs() < 0.3 {
            self.away.pop();
        }
        i.go = [0.0, 1.0];
        i.jump |= player::hop(me, &g.c.w, i.yaw);
        // Бережёт силы: бегом, пока тела рядом, дальше шагом.
        i.run = danger < 9.0 || danger < 20.0 && me.stamina > 50.0;
        self.stuck = if dist(self.last, me.p) < 0.02 { self.stuck + dt } else { 0.0 };
        self.last = me.p;
        if self.stuck > 0.6 {
            i.jump = true;
            self.away.clear();
            self.stuck = 0.0;
        }
        if g.target(k).is_some_and(|t| t.1.latched()) && self.press <= 0.0 {
            (i.press, self.press) = (true, 0.4);
        }
        // Загородивших дорогу бьют на ходу.
        if danger < g.arm(k) + 0.2 && me.swing <= 0.0
            && let Some(b) = g.horde.bodies.iter().filter(|b| b.alive()).min_by(|a, b| dist(a.p, me.p).total_cmp(&dist(b.p, me.p))) {
                let v = [b.p[0] - e[0], b.p[1] + 1.1 - e[1], b.p[2] - e[2]];
                let ahead = v[0] * (t[0] - e[0]) + v[2] * (t[2] - e[2]) > 0.0;
                if ahead {
                    i.yaw = math::atan2(-v[0], -v[2]);
                    i.pitch = math::atan2(v[1], (v[0] * v[0] + v[2] * v[2]).sqrt());
                    i.attack = true;
                }
            }
        Some(i)
    }
}

/// Следующая клетка пути выше или ниже по лестнице: куда смотреть, чтобы лезть. Лицом к стене, за которую лестница держится.
pub(crate) fn rungs(g: &Game, me: &Player, to: Cell) -> Option<V3> {
    let (w, t, e) = (&g.c.w, mid(to), me.eye());
    let over = math::hypot(t[0] - me.p[0], t[2] - me.p[2]) < 0.35;
    let dy = t[1] - me.p[1];
    if !over || !w.rung(to) || dy.abs() < 0.25 {
        return None;
    }
    let side = [(1, 0), (-1, 0), (0, 1), (0, -1)].into_iter().find(|(x, z)| [0, -1].iter().any(|y| w.get([to[0] + x, to[1] + y, to[2] + z]).solid()))?;
    Some([t[0] + side.0 as f32, e[1] + 2.0 * dy.signum(), t[2] + side.1 as f32])
}
