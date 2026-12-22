//! Партия без графики: выживший-программа против улья. Одна и та же для `run`, `trial` и тестов.
use crate::Mind;
use sim::bot::{Bot, Drive};
use sim::*;
use world::*;

/// Кадров в секунду.
pub const RATE: f32 = 30.0;

pub struct Play {
    pub g: Game,
    pub mind: Option<Mind>,
    bot: Bot,
    pub steps: u32,
    /// Когда началась каждая погоня.
    pub chases: Vec<f32>,
    hunted: bool,
}

/// Чем кончилась партия для человека.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fate {
    /// Схвачен телами.
    Caught,
    /// Умер от голода, жажды или падения, без тел.
    Died,
    Escaped,
    /// Время вышло, жив.
    Alive,
}
impl Fate {
    pub fn name(self) -> &'static str {
        match self {
            Fate::Caught => "схвачен",
            Fate::Died => "умер сам",
            Fate::Escaped => "сбежал",
            Fate::Alive => "жив",
        }
    }
}

impl Play {
    pub fn new(seed: u64) -> Self {
        Play { g: Game::new(seed), mind: None, bot: Bot::new(), steps: 0, chases: vec![], hunted: false }
    }

    /// Один кадр: ход бота, шаг игры, ход разума. Без разума события остаются в `g.events`: их забирает вызывающий.
    pub fn step(&mut self) {
        let dt = 1.0 / RATE;
        let g = &mut self.g;
        let i = loop {
            match self.bot.drive(g, 0, dt) {
                Drive::Step(i) => break i,
                Drive::Lift(i) => {
                    g.players[0].p[1] += 1.0;
                    break i;
                }
                Drive::Skip => {}
            }
        };
        g.step(dt, &[i]);
        if let Some(m) = &mut self.mind {
            m.tick(g);
        }
        self.steps += 1;
        let hunted = g.horde.hunted() > 0;
        if hunted && !self.hunted {
            self.chases.push(g.time);
        }
        self.hunted = hunted;
    }

    pub fn fate(&self) -> Fate {
        match self.g.end {
            None => Fate::Alive,
            Some(End::Won) => Fate::Escaped,
            Some(End::Taken) if self.g.horde.bodies.iter().any(|b| b.mode == Mode::Chase && dist(b.p, self.g.players[0].p) < 3.0) => Fate::Caught,
            Some(End::Taken) => Fate::Died,
        }
    }
}
