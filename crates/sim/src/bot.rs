//! Выживший-программа: ищет еду, воду, оружие и детали для машины, бежит от погони, отбивается.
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
    press: f32,
    /// Сколько раз подряд застрял по дороге к одной цели: после пятого раза бот ищет другую.
    tries: u32,
    /// Выбранный ящик: его бросают, только если другой заметно ближе, иначе бот мечется между двумя равными.
    now: Option<Cell>,
}

impl Bot {
    pub fn new() -> Self {
        Bot { goal: NONE, ..Default::default() }
    }

    /// Ближайший ящик с нужной вещью и признак «это машина».
    fn next_goal(&self, g: &Game, k: usize) -> Option<(Cell, bool)> {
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
        if me.food < 40.0 && me.has(Item::Can) > 0 {
            i.item = Some(Item::Can)
        } else if me.water < 50.0 && me.has(Item::Water) > 0 {
            i.item = Some(Item::Water)
        } else if me.hp < 60.0 && me.has(Item::Medkit) > 0 {
            i.item = Some(Item::Medkit)
        } else if me.hp < 75.0 && me.has(Item::Bandage) > 0 {
            i.item = Some(Item::Bandage)
        }
        self.press -= dt;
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
        let Some(here) = g.nav.snap(cell(me.p)) else { return Drive::Lift(i) };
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
                    n = *g.nav.near[n as usize].iter().filter(|n| **n != NONE).min_by_key(|n| f[**n as usize]).expect("сосед на пути");
                    p.push(n);
                }
                p.reverse();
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
                aim(&mut i, [t[0], e[1], t[2]]);
                if (t[0] - me.p[0]).abs() + (t[2] - me.p[2]).abs() < 0.35 {
                    self.path.pop();
                }
                i.go = [0.0, 1.0];
                i.run = danger < 20.0 || (me.stamina > 70.0 && self.path.len() > 80 && g.time as i32 % 3 == 0);
                if g.target(k).is_some_and(|t| matches!(t.1, B::Locked | B::Boards)) {
                    i.hold = true;
                    i.go = [0.0; 2];
                    self.stuck = 0.0;
                }
                if g.target(k).is_some_and(|t| t.1 == B::Door) && self.press <= 0.0 {
                    i.press = true;
                    self.press = 0.4;
                }
            }
            self.stuck = if dist(self.last, me.p) < 0.02 { self.stuck + dt } else { 0.0 };
            self.last = me.p;
        }
        if danger < 2.0 && me.swing <= 0.0
            && let Some(b) = g.horde.bodies.iter().filter(|b| b.alive()).min_by(|a, b| dist(a.p, me.p).total_cmp(&dist(b.p, me.p))) {
                let p = b.p;
                aim(&mut i, [p[0], p[1] + 1.1, p[2]]);
                i.attack = true;
            }
        Drive::Step(i)
    }
}
