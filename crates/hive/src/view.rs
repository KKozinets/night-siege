//! Что улей может знать напрямую: план города, свои тела, часы. Людей здесь нет намеренно:
//! о них разум узнаёт только из событий, которые передали тела (U-02). Игроки остаются за этой границей.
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
    pub skill: u32,
    /// Дождь и туман: 0 — ясно, 1 — самая сильная непогода.
    pub murk: f32,
    /// Где люди готовят побег: машина или самолёт. Улей стережёт это место, когда заметит, что там кто-то был.
    pub prize: Option<Cell>,
    /// Мотор самолёта работает. Его слышит весь город, поэтому улей узнаёт о нём сразу: это единственное, что он знает не от тел.
    pub engine: Option<Engine>,
}

/// Самолёт, который вот-вот улетит.
#[derive(Clone, Copy, Debug)]
pub struct Engine {
    /// Где он стоит и сколько секунд ещё греется.
    pub at: Cell,
    pub left: f32,
    /// Генератор прожекторов, пока они горят.
    pub lamps: Option<Cell>,
    /// Сколько тел в этой волне, секунд между волнами и за сколько до взлёта бросаются все.
    pub crowd: usize,
    /// Больше стольких тел вокруг не собирают.
    pub most: usize,
    pub pause: f32,
    pub last: f32,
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
        let skill = g.rules.level.skill(g.day);
        let minds = &g.rules.horde.minds;
        let share = minds.get(skill as usize - 1).or(minds.last()).copied().unwrap_or(1.0);
        let (s, f) = (&g.story, &g.c.field);
        let (m, level) = (&g.rules.story.motor, &g.rules.level);
        let engine = s.motor.then(|| {
            let people = g.players.iter().filter(|p| p.up()).count();
            let wave = m.mob(people) as f32 * (1.0 + (m.swell - 1.0) * s.warm.min(1.0));
            Engine { at: f.stand, left: (1.0 - s.warm).max(0.0) * m.warm, lamps: f.gen_set.first().copied().filter(|_| s.lamps > 0.0), crowd: wave.round() as usize, most: m.most, pause: level.pause, last: level.charge(people) }
        });
        View { share, engine, prize: g.prize(), skill, murk: g.weather.air.rain.max(g.weather.air.fog), c: &g.c, nav: &g.nav, horde: &g.horde, time: g.time, clock: g.clock, sun: g.sun(), taken: g.players.iter().map(|p| p.down).collect() }
    }

    /// Все стаи, в которых кто-то есть. Молчащее тело улей числит там, где оно было.
    pub fn packs(&self) -> Vec<Pack> {
        let mut all: Vec<Pack> = (0..self.horde.groups.len()).map(|g| Pack { g, n: 0, at: [0.0; 3], chase: 0, look: 0 }).collect();
        // Спящими улей не командует и о них не знает.
        let here = |b: &&Body| (b.alive() || b.missed) && !b.asleep;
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
