//! Раскадровка движений рук: партия идёт по сценарию, каждый кадр снимается с одинаковым шагом времени.
//!
//! `--shot папка/имя.png … --clip 30:2.5 --do 0.2:reload --do 1:aim`: 30 кадров в секунду, две с половиной секунды,
//! кадры ложатся рядом как имя-000.png, имя-001.png и дальше. Рядом же имя.csv: где оружие в каждом кадре.
//! `--clip 30:3:4` снимает каждый четвёртый кадр. `--clip 120:3:dry` снимков не делает, только таблицу: по ней видно рывки при любой частоте кадров.
//! Что умеет `--do`: attack (одно нажатие), throw (бросить), fire и hold (держать и отпустить), aim и rest (прицелиться и опустить), reload, walk, run и
//! stop, crouch, turn=1.5 (поворот, радиан в секунду), look=0.4 (вверх), или имя вещи: съесть, применить, взять в руки.
use sim::{Input, Item};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Do {
    Attack,
    Throw,
    Fire(bool),
    Aim(bool),
    Reload,
    Go(bool, bool),
    Crouch,
    Turn(f32),
    Look(f32),
    Take(Item),
}

#[derive(Clone, Debug, Default)]
pub struct Clip {
    pub fps: f32,
    pub secs: f32,
    /// Снимать каждый такой кадр, 0 — ни одного.
    pub every: u32,
    pub acts: Vec<(f32, Do)>,
}
impl Clip {
    pub fn named(s: &str) -> Option<Self> {
        let mut v = s.split(':');
        let (fps, secs) = (v.next()?.parse().ok()?, v.next()?.parse().ok()?);
        let every = v.next().map_or(Some(1), |v| if v == "dry" { Some(0) } else { v.parse().ok() })?;
        (fps >= 30.0).then_some(Clip { fps, secs, every, acts: vec![] })
    }
    pub fn add(&mut self, s: &str) -> Option<()> {
        let (t, what) = s.split_once(':')?;
        let num = |k: &str| what.strip_prefix(k).and_then(|v| v.parse::<f32>().ok());
        let act = match what {
            "attack" => Do::Attack,
            "throw" => Do::Throw,
            "fire" => Do::Fire(true),
            "hold" => Do::Fire(false),
            "aim" => Do::Aim(true),
            "rest" => Do::Aim(false),
            "reload" => Do::Reload,
            "walk" => Do::Go(true, false),
            "run" => Do::Go(true, true),
            "stop" => Do::Go(false, false),
            "crouch" => Do::Crouch,
            _ if num("turn=").is_some() => Do::Turn(num("turn=")?),
            _ if num("look=").is_some() => Do::Look(num("look=")?),
            _ => Do::Take(sim::ALL_ITEMS.into_iter().find(|i| format!("{i:?}") == what)?),
        };
        self.acts.push((t.parse().ok()?, act));
        Some(())
    }
    pub fn frames(&self) -> u32 {
        (self.fps * self.secs) as u32
    }
}

/// Что зажато сейчас.
#[derive(Default)]
pub struct Hold {
    input: Input,
    fire: bool,
    turn: f32,
    look: f32,
}
/// Шаг партии на 30 в секунду, как у сервера.
const TICK: f32 = 1.0 / 30.0;
impl Hold {
    /// Кадр `n`: на сколько повернуть взгляд и ввод партии, если в этом кадре у неё шаг.
    pub fn frame(&mut self, c: &Clip, n: u32) -> ([f32; 2], Option<Input>) {
        if n == 0 {
            *self = Hold::default();
        }
        let at = |n: u32| n as f32 / c.fps;
        let (t, was) = (at(n), if n == 0 { -1.0 } else { at(n - 1) });
        for (_, d) in c.acts.iter().filter(|a| a.0 > was && a.0 <= t) {
            let i = &mut self.input;
            match *d {
                Do::Attack => i.attack = true,
                Do::Throw => i.throw = true,
                Do::Fire(on) => (self.fire, i.attack) = (on, on),
                Do::Aim(on) => i.aim = on,
                Do::Reload => i.reload = true,
                Do::Go(go, run) => (i.go, i.run) = ([0.0, if go { 1.0 } else { 0.0 }], run),
                Do::Crouch => i.crouch = !i.crouch,
                Do::Turn(v) => self.turn = v,
                Do::Look(v) => self.look = v,
                Do::Take(it) => i.item = Some(it),
            }
        }
        let tick = |t: f32| (t / TICK + 0.001).floor();
        let step = (tick(t) > tick(was)).then(|| {
            let i = self.input;
            (self.input.attack, self.input.reload, self.input.item, self.input.throw) = (self.fire, false, None, false);
            i
        });
        ([self.turn / c.fps, self.look / c.fps], step)
    }
}
