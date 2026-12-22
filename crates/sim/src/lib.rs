//! Правила игры: выжившие (до `MAX_PLAYERS` в кооперативе), их вещи, движение, потребности, шум.
//! Город строит `citygen`, тела улья живут в `horde`, стратегию улья решает `hive`.
//! Числа баланса лежат в data/*.ron (см. `rules`).
pub mod bot;
mod hands;
mod loot;
mod player;
pub mod rules;

pub use horde::{Body, Event, Group, Horde, Mode, Task};
pub use player::{Act, Job, Player};
pub use rules::{Rules, Sound};

use citygen::City;
use horde::{Env, Human};
use serde::Deserialize;
use std::collections::VecDeque;
use world::*;

/// Сколько людей может быть в одной партии.
pub const MAX_PLAYERS: usize = 4;
/// Секунд на игровой час.
pub const HOUR: f32 = 50.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord, Deserialize)]
#[repr(u8)]
pub enum Item {
    Can,
    Water,
    Bandage,
    Medkit,
    Bottle,
    Boards,
    Knife,
    Axe,
    Pistol,
    Ammo,
    Key,
    Battery,
    Fuel,
    Pick,
}
pub const ITEMS: usize = 14;
pub const ALL_ITEMS: [Item; ITEMS] = {
    use Item::*;
    [Can, Water, Bandage, Medkit, Bottle, Boards, Knife, Axe, Pistol, Ammo, Key, Battery, Fuel, Pick]
};

/// Что игрок делает в этот кадр. По сети передаётся именно это.
#[derive(Clone, Copy, Default, Debug)]
pub struct Input {
    /// Вправо и вперёд, от -1 до 1.
    pub go: [f32; 2],
    pub yaw: f32,
    pub pitch: f32,
    pub run: bool,
    pub crouch: bool,
    pub jump: bool,
    /// Удерживается «использовать».
    pub hold: bool,
    pub press: bool,
    pub attack: bool,
    pub throw: bool,
    pub board: bool,
    pub light: bool,
    pub item: Option<Item>,
}
impl Input {
    /// Ничего не делать и смотреть туда же, куда смотрел.
    pub fn idle(p: &Player) -> Self {
        Input { yaw: p.yaw, pitch: p.pitch, ..Default::default() }
    }
}

pub struct Bottle {
    pub p: V3,
    pub v: V3,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum End {
    Won,
    Taken,
}

pub struct Game {
    pub rules: Rules,
    pub c: City,
    pub nav: Nav,
    /// Номер игрока — место в списке, игроки из списка не удаляются.
    pub players: Vec<Player>,
    pub horde: Horde,
    pub loot: Map<Cell, Vec<Item>>,
    /// Обысканные ящики.
    pub opened: Set<Cell>,
    /// Прочность заколоченных и запертых дверей.
    pub boards: Map<Cell, f32>,
    pub bottles: Vec<Bottle>,
    /// Для разума улья: что узнали тела. Забирает hive.
    pub events: Vec<Event>,
    /// Для графики и звука: что случилось за кадр. Забирает клиент.
    pub fx: Vec<(Fx, V3)>,
    pub time: f32,
    /// Часы: 0..24.
    pub clock: f32,
    /// Сколько каждой детали из `rules.car` уже стоит в машине.
    pub parts: Vec<u32>,
    pub engine: f32,
    pub end: Option<End>,
    /// Где ключи: здание и этаж.
    pub key_at: (usize, i32),
    /// Шаги от старта: чего здесь нет, туда не дойти.
    pub links: Vec<u16>,
    pub rng: Rng,
}

impl Game {
    /// Партия на одного человека со стандартными правилами.
    pub fn new(seed: u64) -> Self {
        Self::with_rules(seed, Rules::standard())
    }

    pub fn with_rules(seed: u64, rules: Rules) -> Self {
        let c = City::new(seed);
        let nav = Nav::new(&c.w);
        let start = mid(c.start);
        let mut g = Game {
            players: vec![],
            horde: Horde::new(rules.horde.clone()),
            loot: Map::default(),
            opened: Set::default(),
            boards: Map::default(),
            bottles: vec![],
            events: vec![],
            fx: vec![],
            time: 0.0,
            clock: 9.0,
            parts: vec![0; rules.car.len()],
            engine: 0.0,
            end: None,
            key_at: (0, 0),
            links: vec![],
            rng: Rng::new(seed ^ 0xBEE),
            rules,
            nav,
            c,
        };
        g.links = g.nav.field(g.nav.snap(g.c.start).unwrap_or(0), FAR - 1);
        g.fill();
        g.hive(|h, env| h.populate(env, start));
        g.join().expect("первый игрок");
        g
    }

    /// Новый человек в партии, рядом с остальными. None, если мест нет.
    pub fn join(&mut self) -> Option<usize> {
        let k = self.players.len();
        if k >= MAX_PLAYERS {
            return None;
        }
        let start = self.c.start;
        let p = if k == 0 {
            mid(start)
        } else {
            // Свободные клетки вокруг старта, через одну, чтобы не стоять друг в друге.
            let n = self.nav.snap(start).unwrap_or(0);
            let spots = horde::around(&self.nav, n, MAX_PLAYERS * 2, 2);
            mid(self.nav.cells[spots[k % spots.len()] as usize])
        };
        self.players.push(Player::new(p, &self.rules));
        self.horde.join();
        Some(k)
    }

    /// Улей в окружении этой партии.
    fn hive<R>(&mut self, f: impl FnOnce(&mut Horde, &mut Env) -> R) -> R {
        let Game { horde, c, nav, links, boards, rng, events, fx, time, .. } = self;
        let mut env = Env { city: c, nav, links, boards, rng, events, fx, time: *time };
        f(horde, &mut env)
    }

    /// Звук в точке: ближайшие тела идут проверить.
    pub fn noise(&mut self, at: V3, s: Sound, radius: f32) {
        let spec = self.rules.sound(s);
        let (what, quiet) = (spec.label.clone(), spec.quiet);
        self.hive(|h, env| h.noise(env, at, radius, &what, quiet));
    }
    /// Звук со стандартным радиусом.
    pub fn sound(&mut self, at: V3, s: Sound) {
        let r = self.rules.sound(s).radius;
        self.noise(at, s, r);
    }

    /// 1 днём, 0 глубокой ночью.
    pub fn sun(&self) -> f32 {
        let h = self.clock;
        ((h - 5.0) / 2.0).clamp(0.0, 1.0).min(((21.5 - h) / 2.0).clamp(0.0, 1.0))
    }
    /// Клетка, до которой можно дойти по городу, а не островок на крыше или дереве.
    pub fn main(&self, n: u32) -> bool {
        self.links[n as usize] != FAR
    }
    /// Убито тел всеми игроками.
    pub fn kills(&self) -> u32 {
        self.players.iter().map(|p| p.kills).sum()
    }

    /// Шаг партии. inputs — по одному на игрока по номеру; кого нет в списке, стоит на месте.
    pub fn step(&mut self, dt: f32, inputs: &[Input]) {
        if self.end.is_some() {
            return;
        }
        let dt = dt.min(0.05);
        self.time += dt;
        self.clock = (self.clock + dt / HOUR) % 24.0;
        self.horde.waves(&self.nav);
        for k in 0..self.players.len() {
            if self.players[k].down {
                continue;
            }
            let i = inputs.get(k).copied().unwrap_or_else(|| Input::idle(&self.players[k]));
            self.player(k, dt, &i);
            self.hands(k, dt, &i);
        }
        self.flying(dt);
        let humans: Vec<Human> = (0..self.players.len()).map(|k| self.human(k)).collect();
        let hits = self.hive(|h, env| h.step(env, &humans, dt));
        for (k, d) in hits {
            let p = &mut self.players[k];
            p.hp -= d;
            p.hurt = 1.0;
        }
        let Game { horde, events, nav, .. } = self;
        horde.progress(events, nav);
        for p in &mut self.players {
            if p.hp <= 0.0 {
                p.down = true;
            }
        }
        if self.players.iter().all(|p| p.down) {
            self.end = Some(End::Taken);
        }
    }

    /// Человек глазами улья.
    fn human(&self, k: usize) -> Human {
        let p = &self.players[k];
        Human {
            p: p.p,
            eye: p.eye(),
            vis: self.visible(k),
            far: self.seen_from(k),
            crouch: p.crouch,
            slime: p.slime > 0.0,
            loud: p.running || p.swing > 0.0,
            gun: p.weapon.and_then(|w| self.rules.weapon(w)).is_some_and(|w| w.ammo.is_some()),
            alive: !p.down,
        }
    }

    /// Насколько заметен человек, от 0 до `run`: темнота, поза, вода, фонарь. Чем больше, тем быстрее его узнают.
    pub fn visible(&self, k: usize) -> f32 {
        let (s, me) = (&self.rules.sight, &self.players[k]);
        let pose = if me.crouch { s.crouch } else { self.stir(k) };
        let v = self.light(k) * pose * if me.wet { s.wet } else { 1.0 };
        v.max(self.glare(k) * s.lamp.vis)
    }

    /// С какого расстояния человека можно разглядеть, в клетках.
    pub fn seen_from(&self, k: usize) -> f32 {
        let (s, me) = (&self.rules.sight, &self.players[k]);
        let v = self.light(k) * self.stir(k) * if me.wet { s.wet } else { 1.0 };
        let body = s.far * v.clamp(s.dark, 1.0) * if me.crouch { s.crouch } else { 1.0 };
        body.max(s.least).max(self.glare(k) * s.lamp.far)
    }

    /// Бегущий бросается в глаза.
    fn stir(&self, k: usize) -> f32 {
        if self.players[k].running { self.rules.sight.run } else { 1.0 }
    }

    /// Сколько света на человеке: 1 днём под открытым небом.
    fn light(&self, k: usize) -> f32 {
        let s = &self.rules.sight;
        let c = cell(self.players[k].p);
        let roof = (c[1] + 2..(c[1] + 7).min(NY)).any(|y| self.c.w.get([c[0], y, c[2]]).solid());
        (s.night + (1.0 - s.night) * self.sun()) * if roof { s.roof } else { 1.0 }
    }

    /// Как сильно выделяется фонарь человека: 0 выключен или на дневном свету, 1 глубокой ночью. Поза не важна.
    fn glare(&self, k: usize) -> f32 {
        if self.players[k].light { ((1.0 - self.light(k)) / (1.0 - self.rules.sight.night)).min(1.0) } else { 0.0 }
    }

    fn flying(&mut self, dt: f32) {
        let mut hit = vec![];
        for b in &mut self.bottles {
            b.v[1] -= 16.0 * dt;
            let l = b.v.iter().map(|v| v * v).sum::<f32>().sqrt();
            let d = b.v.map(|v| v / l);
            if let Some((_, prev, _)) = self.c.w.ray(b.p, d, l * dt, |b| b.solid()) {
                b.p = mid(prev);
                hit.push(b.p);
                b.v = [0.0; 3];
            } else {
                b.p = std::array::from_fn(|i| b.p[i] + b.v[i] * dt);
                if b.p[1] < 1.0 {
                    b.v = [0.0; 3];
                }
            }
        }
        self.bottles.retain(|b| b.v != [0.0; 3]);
        for p in hit {
            self.fx.push((Fx::Glass, p));
            self.sound(p, Sound::Bottle);
        }
    }

    /// Сверка состояния партии: одинакова на всех машинах при одних и тех же входах.
    pub fn digest(&self) -> u64 {
        let mut d = Digest::default();
        d.f(self.time);
        for p in &self.players {
            d.v3(p.p);
            for v in [p.hp, p.food, p.water, p.stamina, p.slime, p.yaw] {
                d.f(v);
            }
            for v in p.bag {
                d.put(v as u64);
            }
        }
        self.horde.digest(&mut d);
        self.c.w.digest(&mut d);
        d.value()
    }
}
