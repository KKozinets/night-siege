//! Бот для сетевого клиента: проверяет игру без человека и без графики.
//! Решает `sim::bot::Bot`, а он смотрит на `Game`. Поэтому у куклы своя копия партии из того же
//! сида, в которую перед каждым решением переносится то, что пришло с сервера. Шаги этой копии не считаются.
use crate::{Client, DT};
use sim::bot::{Bot, Drive};
use sim::{Game, Input, Mode, Rules, Setup};
use world::*;

pub struct Puppet {
    game: Box<Game>,
    bot: Bot,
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
        while game.players.len() < players && game.join().is_some() {}
        Ok(Puppet { game, bot: Bot::new(), empty: Set::default(), seen: vec![], left: 0.0, last: Input::default() })
    }

    /// Блоки из `Client::take_dirty`: бот должен знать об открытых дверях и разбитых окнах.
    pub fn changed(&mut self, cells: Vec<Cell>) {
        self.seen.extend(cells);
    }

    /// Ввод на этот кадр.
    pub fn input(&mut self, c: &Client, dt: f32) -> Input {
        let v = c.view();
        self.left -= dt;
        if self.left > 0.0 || !v.me.up() || v.summary.is_some() {
            // Между решениями нажатия не повторяются.
            return Input { press: false, throw: false, board: false, jump: false, item: None, sleep: false, drop: None, scrap: None, reload: false, trigger: false, ..self.last };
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
        g.parts.clone_from(&v.parts);
        g.drops.clone_from(&v.drops);
        (g.time, g.lived, g.clock, g.day) = (v.time, v.lived, v.clock, v.day);
        // Кого не видно, того для бота нет.
        for b in &mut g.horde.bodies {
            b.mode = Mode::Duty;
        }
        for b in &v.bodies {
            if let Some(o) = g.horde.bodies.get_mut(b.id as usize) {
                o.p = b.p;
                o.mode = if !b.alive { Mode::Dead } else if b.chase { Mode::Chase } else { Mode::Duty };
            }
        }
        self.last = match self.bot.drive(g, v.k, DT) {
            Drive::Step(i) => i,
            // Поднять себя может только сервер: пробуем выпрыгнуть.
            Drive::Lift(i) => Input { jump: true, ..i },
            Drive::Skip => Input { yaw: v.me.yaw, pitch: v.me.pitch, ..Default::default() },
        };
        self.last
    }
}
