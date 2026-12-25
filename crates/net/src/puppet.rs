//! Бот для сетевого клиента: проверяет игру без человека и без графики.
//! Решает `sim::bot::Bot` или осторожный `sim::scout::Scout`, а они смотрят на `Game`. Поэтому у куклы своя копия
//! партии из того же сида, в которую перед каждым решением переносится то, что пришло с сервера. Шаги этой копии не считаются.
use crate::{Client, DT};
use sim::bot::{Bot, Drive};
use sim::scout::{Scout, Style};
use sim::{Game, Input, Item, Mode, Rules, Setup};
use world::*;

enum Head {
    /// Ходит по ящикам и не боится.
    Bot(Bot),
    /// Прячется, ест, спит и лечится, как человек.
    Scout(Scout),
}

pub struct Puppet {
    game: Box<Game>,
    head: Head,
    medic: Medic,
    /// Обысканные ящики, вещи из которых уже убраны.
    empty: Set<Cell>,
    seen: Vec<Cell>,
    left: f32,
    last: Input,
}

impl Puppet {
    /// Строит вторую копию города: около секунды.
    pub fn new(setup: Setup, players: usize) -> Result<Self, String> {
        let mut game = Box::new(Game::start(setup, Rules::standard())?);
        // Что в ящиках, знает только сервер: бот, как человек, обыскивает ближайшие.
        game.loot.values_mut().for_each(Vec::clear);
        while game.players.len() < players && game.join().is_some() {}
        Ok(Puppet { game, head: Head::Bot(Bot::new()), medic: Medic::default(), empty: Set::default(), seen: vec![], left: 0.0, last: Input::default() })
    }

    /// Вместо обходчика ящиков — выживший, который играет как человек: для длинной партии.
    pub fn scout(mut self, style: Style) -> Self {
        self.head = Head::Scout(Scout::new(style));
        self
    }

    /// Блоки из `Client::take_dirty`: бот должен знать об открытых дверях и разбитых окнах.
    pub fn changed(&mut self, cells: Vec<Cell>) {
        self.seen.extend(cells);
    }

    /// Ввод на этот кадр.
    pub fn input(&mut self, c: &Client, dt: f32) -> Input {
        let v = c.view();
        self.left -= dt;
        if self.left > 0.0 || !v.me.up() || v.summary.is_some() || v.flight.is_some() {
            // Между решениями нажатия не повторяются.
            return Input { press: false, throw: false, board: false, jump: false, item: None, sleep: false, drop: None, scrap: None, reload: false, trigger: false, switch: false, ..self.last };
        }
        self.left += DT;
        let g = &mut *self.game;
        if let Some(city) = c.city() {
            for at in self.seen.drain(..) {
                g.c.w.set(at, city.w.get(at));
                if city.w.get(at) == B::Air {
                    for _ in g.nav.open(&g.c.w, at) {
                        g.links.push(1);
                    }
                }
            }
            g.c.w.dirty.clear();
        }
        for at in &v.opened {
            if self.empty.insert(*at)
                && let Some(l) = g.loot.get_mut(at) {
                    l.clear();
                }
            g.opened.insert(*at);
        }
        g.players[v.k] = v.me.clone();
        for m in &v.others {
            if let Some(p) = g.players.get_mut(m.k) {
                p.clone_from(&m.player);
            }
        }
        g.parts.clone_from(&v.parts);
        g.drops.clone_from(&v.drops);
        (g.time, g.lived, g.clock, g.day) = (v.time, v.lived, v.clock, v.day);
        // Улей растёт: телам, которых не было в начале, тоже нужно место.
        let most = v.bodies.iter().map(|b| b.id as usize + 1).max().unwrap_or(0);
        if most > g.horde.bodies.len()
            && let Some(like) = g.horde.bodies.first().and_then(|b| postcard::to_stdvec(b).ok()) {
                while g.horde.bodies.len() < most {
                    g.horde.bodies.push(postcard::from_bytes(&like).expect("только что записано"));
                }
            }
        // Кого не видно, того для бота нет.
        for b in &mut g.horde.bodies {
            (b.mode, b.target) = (Mode::Dead, None);
        }
        for b in &v.bodies {
            if let Some(o) = g.horde.bodies.get_mut(b.id as usize) {
                (o.p, o.speed) = (b.p, b.speed);
                o.mode = if !b.alive { Mode::Dead } else if b.chase { Mode::Chase } else { Mode::Duty };
                // За кем именно гонятся, по сети не приходит: считаем, что за ближним.
                o.target = b.chase.then(|| (0..g.players.len()).filter(|k| g.players[*k].up()).min_by(|x, y| dist(g.players[*x].p, b.p).total_cmp(&dist(g.players[*y].p, b.p)))).flatten();
            }
        }
        self.last = if let Some(i) = self.medic.drive(g, v.k, DT) {
            i
        } else {
            match &mut self.head {
                Head::Scout(s) => s.drive(g, v.k, DT),
                Head::Bot(b) => match b.drive(g, v.k, DT) {
                    Drive::Step(i) => i,
                    // Поднять себя может только сервер: пробуем выпрыгнуть.
                    Drive::Lift(i) => Input { jump: true, ..i },
                    Drive::Skip => Input { yaw: v.me.yaw, pitch: v.me.pitch, ..Default::default() },
                },
            }
        };
        self.last
    }
}

/// Поднимает упавшего товарища: идёт к нему и держит «использовать». Остальное боту не до него.
#[derive(Default)]
pub struct Medic {
    /// К кому идёт и по каким клеткам, ближняя в конце.
    to: Option<usize>,
    path: Vec<u32>,
    /// Секунд до новой дороги.
    think: f32,
    stuck: f32,
}
impl Medic {
    /// Дальше стольких шагов за минуту не успеть.
    const FAR: u16 = 150;

    /// None — поднимать некого, нечем или не дойти.
    pub fn drive(&mut self, g: &Game, k: usize, dt: f32) -> Option<Input> {
        let me = &g.players[k];
        let mate = (0..g.players.len()).filter(|m| *m != k && g.players[*m].fallen.is_some() && g.players[*m].away.is_none()).min_by(|a, b| dist(g.players[*a].p, me.p).total_cmp(&dist(g.players[*b].p, me.p)));
        let Some(m) = mate.filter(|_| me.up() && me.asleep.is_none() && me.has(Item::Bandage) + me.has(Item::Medkit) > 0) else {
            self.to = None;
            return None;
        };
        let (e, p) = (me.eye(), g.players[m].p);
        let look = |p: V3| {
            let v = [p[0] - e[0], p[1] - e[1], p[2] - e[2]];
            Input { yaw: math::atan2(-v[0], -v[2]), pitch: math::atan2(v[1], math::hypot(v[0], v[2])), ..Default::default() }
        };
        let near = look([p[0], p[1] + 0.3, p[2]]);
        if g.fallen_mate(k) == Some(m) || dist(p, me.p) < 0.9 {
            // Вплотную взгляд под ноги не всегда ловит лежащего: отходит на шаг.
            return Some(Input { hold: true, go: [0.0, if dist(p, me.p) < 0.5 { -0.5 } else { 0.0 }], ..near });
        }
        self.think -= dt;
        if self.to != Some(m) || self.think <= 0.0 {
            (self.to, self.think) = (Some(m), 2.0);
            self.path.clear();
            let (Some(from), Some(goal)) = (g.nav.snap(cell(me.p)), g.nav.snap(cell(p))) else { return None };
            let f = g.nav.field(goal, Self::FAR);
            let mut n = from;
            while f[n as usize] != 0 && f[n as usize] != FAR {
                let next = g.nav.near[n as usize].into_iter().filter(|n| *n != NONE).min_by_key(|n| (f[*n as usize], *n))?;
                if f[next as usize] >= f[n as usize] {
                    break;
                }
                self.path.push(next);
                n = next;
            }
            if f[n as usize] != 0 {
                self.path.clear();
            }
            self.path.reverse();
        }
        while let Some(&n) = self.path.last() {
            let t = mid(g.nav.cells[n as usize]);
            if math::hypot(t[0] - me.p[0], t[2] - me.p[2]) < 0.35 {
                self.path.pop();
                self.stuck = 0.0;
                continue;
            }
            self.stuck += dt;
            let ahead = g.target(k).map(|t| t.1);
            let press = ahead.is_some_and(B::latched) && self.stuck > 0.3 && self.stuck % 0.5 < dt;
            let to = look([t[0], e[1], t[2]]);
            let jump = sim::hop(me, &g.c.w, to.yaw) || self.stuck > 1.0 && self.stuck % 1.0 < dt;
            return Some(Input { go: [0.0, 1.0], run: true, jump, press, ..to });
        }
        // Дорога кончилась рядом: последний шаг прямо к нему.
        (dist(p, me.p) < 3.0).then_some(Input { go: [0.0, 1.0], ..near })
    }
}
