//! Выживший: тело, движение, голод, жажда, силы.
use crate::*;

/// Действие, которое держат кнопкой.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Job {
    StartCar,
    /// Номер способа в `rules.locks`.
    Lock(usize),
    Unboard,
    Search,
    Smear,
}
impl Job {
    /// Подпись над полосой прогресса.
    pub fn label(self, r: &Rules) -> &str {
        match self {
            Job::StartCar => "Завожу",
            Job::Lock(k) => &r.locks[k].how,
            Job::Unboard => "Снимаю доски",
            Job::Search => "Обыскиваю",
            Job::Smear => "Мажусь слизью",
        }
    }
}

/// Действие с удержанием: где, что, сколько уже, сколько надо.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Act {
    pub at: Cell,
    pub job: Job,
    pub done: f32,
    pub need: f32,
}

pub struct Player {
    pub p: V3,
    pub vy: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub ground: bool,
    pub crouch: bool,
    pub running: bool,
    pub moving: bool,
    pub wet: bool,
    pub light: bool,
    pub hp: f32,
    pub food: f32,
    pub water: f32,
    pub stamina: f32,
    pub bag: [u32; ITEMS],
    pub weapon: Option<Item>,
    /// Сколько ещё секунд пахнет ульем.
    pub slime: f32,
    pub swing: f32,
    pub hurt: f32,
    /// Выбыл: здоровье кончилось. Остальные играют дальше.
    pub down: bool,
    pub act: Option<Act>,
    pub kills: u32,
    /// Последние сообщения игроку.
    pub log: VecDeque<(f32, String)>,
    /// Прочитанные записки и места, о которых в них сказано.
    pub journal: Vec<(String, Option<Cell>)>,
    step: f32,
}

impl Player {
    pub fn new(p: V3, r: &Rules) -> Self {
        let s = &r.needs.start;
        Player {
            p,
            vy: 0.0,
            yaw: 0.0,
            pitch: 0.0,
            ground: true,
            crouch: false,
            running: false,
            moving: false,
            wet: false,
            light: false,
            hp: s.hp,
            food: s.food,
            water: s.water,
            stamina: s.stamina,
            bag: [0; ITEMS],
            weapon: None,
            slime: 0.0,
            swing: 0.0,
            hurt: 0.0,
            down: false,
            act: None,
            kills: 0,
            log: VecDeque::new(),
            journal: vec![],
            step: 0.0,
        }
    }
    pub fn eye(&self) -> V3 {
        [self.p[0], self.p[1] + if self.crouch { 1.05 } else { 1.62 }, self.p[2]]
    }
    pub fn dir(&self) -> V3 {
        let (s, c) = math::sin_cos(self.yaw);
        let (ps, pc) = math::sin_cos(self.pitch);
        [-s * pc, ps, -c * pc]
    }
    pub fn has(&self, i: Item) -> u32 {
        self.bag[i as usize]
    }
}

impl Game {
    pub fn say(&mut self, k: usize, s: impl Into<String>) {
        let log = &mut self.players[k].log;
        log.push_back((self.time, s.into()));
        if log.len() > 6 {
            log.pop_front();
        }
    }

    pub fn hurt(&mut self, k: usize, d: f32) {
        let me = &mut self.players[k];
        me.hp -= d;
        me.hurt = 1.0;
        let p = me.p;
        self.fx.push((Fx::Hurt, p));
    }

    /// Тело человека задевает блоки.
    fn hits(&self, k: usize, p: V3) -> bool {
        let h = if self.players[k].crouch { 1.25 } else { 1.75 };
        let lo = cell([p[0] - 0.3, p[1] + 0.001, p[2] - 0.3]);
        let hi = cell([p[0] + 0.3, p[1] + h, p[2] + 0.3]);
        (lo[0]..=hi[0]).any(|x| (lo[1]..=hi[1]).any(|y| (lo[2]..=hi[2]).any(|z| self.c.w.get([x, y, z]).solid())))
    }

    pub(crate) fn player(&mut self, k: usize, dt: f32, i: &Input) {
        let n = self.rules.needs.clone();
        // Тяжёлые вещи в сумке замедляют.
        let mut slow = 1.0;
        for it in ALL_ITEMS {
            let s = self.rules.item(it);
            if s.slow > 0.0 {
                slow -= s.slow * self.players[k].has(it).min(s.slow_max) as f32;
            }
        }
        let me = &mut self.players[k];
        me.yaw = i.yaw;
        me.pitch = i.pitch;
        me.light = i.light;
        if me.crouch && !i.crouch {
            me.crouch = false;
            if self.hits(k, self.players[k].p) {
                self.players[k].crouch = true;
            }
        } else {
            me.crouch = i.crouch;
        }
        let pos = self.players[k].p;
        let wet = self.c.w.get(cell([pos[0], pos[1] + 0.6, pos[2]])) == B::Water;
        let me = &mut self.players[k];
        me.wet = wet;
        let len = (i.go[0].powi(2) + i.go[1].powi(2)).sqrt();
        let busy = me.act.is_some();
        me.moving = len > 0.1 && !busy;
        me.running = me.moving && i.run && !me.crouch && !wet && me.stamina > n.stamina.run_min;
        let speed = slow * if wet { 1.9 } else if me.crouch { 1.6 } else if me.running { 5.6 } else { 3.2 };
        let s = &n.stamina;
        let use_up = if me.running { s.run } else if wet { s.swim } else if me.moving { s.walk } else { s.rest };
        me.stamina = (me.stamina + use_up * dt).clamp(0.0, 100.0);
        if me.moving {
            let (s, c) = math::sin_cos(i.yaw);
            let (r, f) = (i.go[0] / len.max(1.0), i.go[1] / len.max(1.0));
            let v = [(c * r - s * f) * speed * dt, (-s * r - c * f) * speed * dt];
            for a in 0..2 {
                let ax = a * 2;
                let me = &self.players[k];
                let mut n = me.p;
                n[ax] += v[a];
                if !self.hits(k, n) {
                    self.players[k].p = n;
                } else if me.ground || wet {
                    // На ступеньку заходит сам.
                    n[1] = (n[1] + 0.02).floor() + 1.0;
                    let mut up = me.p;
                    up[1] = n[1];
                    if !self.hits(k, n) && !self.hits(k, up) {
                        self.players[k].p = n;
                    }
                }
            }
            let me = &mut self.players[k];
            me.step += speed * dt;
            if me.step > if me.running { 2.6 } else { 1.9 } {
                me.step = 0.0;
                let (p, ground, crouch, running) = (me.p, me.ground, me.crouch, me.running);
                if ground && !crouch {
                    self.fx.push((Fx::Step, p));
                }
                if running {
                    self.sound(p, Sound::Stomp);
                } else if !crouch {
                    self.sound(p, Sound::Steps);
                }
            }
        }
        let me = &self.players[k];
        let at = cell([me.p[0], me.p[1] + 0.5, me.p[2]]);
        let climb = [[0, 0, 0], [0, -1, 0]].iter().any(|o| self.c.w.get([at[0] + o[0], at[1] + o[1], at[2] + o[2]]) == B::Ladder);
        let head = self.c.w.get(cell([me.p[0], me.p[1] + 1.35, me.p[2]])) == B::Water;
        let me = &mut self.players[k];
        if climb && !wet {
            // По лестнице: вперёд и взгляд вверх поднимают, взгляд вниз опускает.
            let up = if i.go[1] > 0.1 && !busy {
                if me.pitch > -0.45 { 2.8 } else { -2.8 }
            } else if i.jump {
                2.8
            } else if i.go[1] < -0.1 && !me.ground {
                -2.8
            } else {
                0.0
            };
            me.vy = up;
        } else if wet {
            me.vy += ((if head { 2.2 } else { -0.4 }) - me.vy) * (dt * 4.0).min(1.0);
        } else {
            if i.jump && me.ground && !me.crouch && me.stamina > s.jump_min {
                me.vy = 7.4;
                me.stamina -= s.jump;
            }
            me.vy = (me.vy - 22.0 * dt).max(-30.0);
        }
        let mut np = me.p;
        np[1] += me.vy * dt;
        me.ground = false;
        if self.hits(k, np) {
            let me = &mut self.players[k];
            if me.vy < 0.0 {
                me.ground = true;
                np[1] = np[1].ceil();
                if !self.hits(k, np) {
                    self.players[k].p = np;
                }
                let me = &self.players[k];
                if me.vy < -n.fall.safe {
                    let (d, p) = ((-me.vy - n.fall.safe) * n.fall.damage, me.p);
                    self.hurt(k, d);
                    self.sound(p, Sound::Fall);
                }
            }
            self.players[k].vy = 0.0;
        } else {
            self.players[k].p = np;
        }
        // Голод, жажда, лечение покоем.
        let me = &mut self.players[k];
        me.food = (me.food - dt * n.hunger).max(0.0);
        me.water = (me.water - dt * if me.running { n.thirst_run } else { n.thirst }).max(0.0);
        for v in [me.food, me.water] {
            if v <= 0.0 {
                me.hp -= dt * n.starve;
            }
        }
        if me.food > n.heal_above && me.water > n.heal_above {
            me.hp = (me.hp + dt * n.heal).min(100.0);
        }
        me.slime = (me.slime - dt * if wet { n.slime.fade_wet } else { n.slime.fade }).max(0.0);
        me.swing = (me.swing - dt).max(0.0);
        me.hurt = (me.hurt - dt * 1.5).max(0.0);
    }
}
