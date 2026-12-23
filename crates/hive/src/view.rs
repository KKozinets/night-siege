//! Что улей может знать напрямую: план города, свои тела, часы. Людей здесь нет намеренно:
//! о них разум узнаёт только из событий, которые передали тела (U-02). Игроки остаются за этой границей.
use crate::skill;
use citygen::City;
use horde::{Body, Horde, Mode};
use sim::Game;
use world::*;

pub struct View<'a> {
    pub c: &'a City,
    pub nav: &'a Nav,
    pub horde: &'a Horde,
    pub time: f32,
    /// Часы: 0..24.
    pub clock: f32,
    /// 1 днём, 0 глубокой ночью.
    pub sun: f32,
    /// По номеру человека: схвачен. Остальные ещё на свободе.
    pub taken: Vec<bool>,
    /// Какой долей стай командует встроенный разум (`minds` в данных) и на какой ступени его умение (`skill`): то и другое растёт по дням (P-01).
    pub share: f32,
    /// Где люди готовят побег: машина или самолёт. Улей стережёт это место, когда заметит, что там кто-то был.
    pub prize: Option<Cell>,
    pub skill: u32,
    /// Дождь и туман: 0 — ясно, 1 — самая сильная непогода.
    pub murk: f32,
}

/// Стая глазами улья.
#[derive(Clone, Copy, Debug)]
pub struct Pack {
    pub g: usize,
    /// Сколько в ней тел. Ненайденные убитые для улья ещё живы.
    pub n: usize,
    pub at: V3,
    pub chase: usize,
    pub look: usize,
}

impl<'a> View<'a> {
    pub fn new(g: &'a Game) -> Self {
        let growth = &g.rules.horde.growth;
        let share = growth.mind + (1.0 - growth.mind) * growth.power(g.lived);
        View { share, prize: g.prize(), c: &g.c, nav: &g.nav, horde: &g.horde, time: g.time, clock: g.clock, sun: g.sun(), taken: g.players.iter().map(|p| p.down).collect() }
        let minds = &g.rules.horde.minds;
        let share = minds.get(g.day.max(1) as usize - 1).or(minds.last()).copied().unwrap_or(1.0);
        View { share, skill: g.day.clamp(1, skill::TOP), murk: g.weather.air.rain.max(g.weather.air.fog), c: &g.c, nav: &g.nav, horde: &g.horde, time: g.time, clock: g.clock, sun: g.sun(), taken: g.players.iter().map(|p| p.down).collect() }
    }

    /// Все стаи, в которых кто-то есть. Молчащее тело улей числит там, где оно было.
    pub fn packs(&self) -> Vec<Pack> {
        let mut all: Vec<Pack> = (0..self.horde.groups.len()).map(|g| Pack { g, n: 0, at: [0.0; 3], chase: 0, look: 0 }).collect();
        let here = |b: &&Body| b.alive() || b.missed;
        for b in self.horde.bodies.iter().filter(here) {
            let p = &mut all[b.group];
            p.n += 1;
            for a in 0..3 {
                p.at[a] += b.p[a];
            }
            match b.mode {
                Mode::Chase => p.chase += 1,
                Mode::Look { .. } => p.look += 1,
                _ => {}
            }
        }
        all.retain(|p| p.n > 0);
        for p in &mut all {
            p.at = p.at.map(|v| v / p.n as f32);
        }
        all
    }
}
