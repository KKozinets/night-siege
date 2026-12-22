//! Партия без графики: выживший-программа против улья. Одна и та же для `run`, `trial` и тестов.
use crate::Mind;
use save::Recorder;
use sim::bot::{Bot, Drive};
use sim::*;
use std::fs::File;
use std::io::BufWriter;

/// Кадров в секунду.
pub const RATE: f32 = 30.0;

pub struct Play {
    pub g: Game,
    pub mind: Option<Mind>,
    /// Запись партии для повтора.
    pub rec: Option<Recorder<BufWriter<File>>>,
    bot: Bot,
    pub steps: u32,
    /// Когда началась каждая погоня.
    pub chases: Vec<f32>,
    hunted: bool,
}

/// Чем кончилась партия для человека.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome {
    /// Убит телами или умер от их ран и заразы.
    Caught,
    /// Умер от голода, жажды, падения и прочего без помощи улья.
    Died,
    Escaped,
    /// Время вышло, жив.
    Alive,
}
impl Outcome {
    pub fn name(self) -> &'static str {
        match self {
            Outcome::Caught => "схвачен",
            Outcome::Died => "умер сам",
            Outcome::Escaped => "сбежал",
            Outcome::Alive => "жив",
        }
    }
}

impl Play {
    pub fn new(seed: u64, escape: bool) -> Self {
        let rules = Rules::standard();
        let g = Game::start(Setup { escape, ..Setup::new(seed, &rules) }, rules).expect("обычные настройки подходят");
        Self::of(g)
    }
    pub fn of(g: Game) -> Self {
        Play { g, mind: None, rec: None, bot: Bot::new(), steps: 0, chases: vec![], hunted: false }
    }

    /// Выживший бежит от погони и прячется.
    pub fn careful(mut self) -> Self {
        self.bot = Bot::careful();
        self
    }

    /// Один кадр: ход бота, шаг игры, ход разума. Без разума события остаются в `g.events`: их забирает вызывающий.
    pub fn step(&mut self) {
        let dt = 1.0 / RATE;
        let Play { g, mind, rec, .. } = self;
        let i = loop {
            match self.bot.drive(g, 0, dt) {
                Drive::Step(i) => break i,
                Drive::Lift(i) => {
                    // Бот оказался вне путей: поднимаем, пока не встанет на них.
                    let mut p = g.players[0].p;
                    p[1] += 1.0;
                    match rec {
                        Some(r) => r.place(g, 0, p),
                        None => g.players[0].p = p,
                    }
                    break i;
                }
                Drive::Skip => {}
            }
        };
        let mut think = |g: &mut Game| {
            if let Some(m) = mind {
                m.tick(g);
            }
        };
        match rec {
            Some(r) => r.step(g, dt, &[i], think),
            None => {
                g.step(dt, &[i]);
                think(g);
            }
        }
        self.steps += 1;
        let hunted = self.g.horde.hunted() > 0;
        if hunted && !self.hunted {
            self.chases.push(self.g.time);
        }
        self.hunted = hunted;
    }

    pub fn outcome(&self) -> Outcome {
        match self.g.end {
            None => Outcome::Alive,
            Some(End::Won) => Outcome::Escaped,
            Some(End::Taken) => match self.g.players[0].health.cause {
                Some(Cause::Horde | Cause::Blood | Cause::Infection) => Outcome::Caught,
                _ => Outcome::Died,
            },
        }
    }
}
