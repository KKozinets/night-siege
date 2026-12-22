//! Запись партии и точный повтор (X-04): начало партии, ввод людей и приказы улья шаг за шагом.
//!
//! Правила детерминированы, поэтому этого хватает, чтобы пройти партию заново до бита и поймать ошибку там, где она случилась.
//! Сам разум при повторе не нужен: записаны приказы, которые он отдал.
use crate::state::{full, unpack_with};
use crate::{Blocks, Error, Meta, now, pack};
use horde::Order;
use serde::{Deserialize, Serialize};
use sim::{Game, Input, Rules};
use std::io::Write;
use world::V3;

const MAGIC: [u8; 8] = *b"NSREC\r\n\x01";
/// Раз в сколько шагов писать сверку. По ней видно, на какой секунде повтор разошёлся.
const CHECK: u32 = 30;

#[derive(Serialize, Deserialize)]
enum Frame {
    /// Шаг партии. None — то же, что в прошлый раз.
    Step { dt: Option<f32>, inputs: Vec<Option<Input>> },
    Join,
    /// Человека переставили в обход правил: так бот выбирается из ловушки.
    Move { who: u32, to: V3 },
    Orders(Vec<Order>),
    /// Сверка людей и улья.
    Pulse(u64),
    /// Партию закончили записывать. Сверка всего состояния.
    End(u64),
}

/// Пишет партию по ходу игры. Если игра упадёт, в файле останется всё до упавшего шага включительно.
pub struct Recorder<W: Write> {
    out: W,
    dt: f32,
    last: Vec<Input>,
    steps: u32,
    /// Первая ошибка записи. После неё запись стоит, а игра продолжается.
    pub error: Option<Error>,
}

/// Сверка для записи: люди, улей и случайные числа.
fn pulse(g: &Game) -> u64 {
    let mut d = g.pulse();
    d.put(g.rng.0);
    d.value()
}

impl<W: Write> Recorder<W> {
    /// Начать запись с этого места: с начала партии или сразу после загрузки.
    pub fn new(mut out: W, g: &Game) -> Result<Self, Error> {
        let start = pack(g, &Meta::new(g, "", now()), &Blocks::new())?;
        let io = |e: std::io::Error| Error::Io(e.to_string());
        out.write_all(&MAGIC).map_err(io)?;
        out.write_all(&(start.len() as u64).to_le_bytes()).map_err(io)?;
        out.write_all(&start).map_err(io)?;
        out.flush().map_err(io)?;
        Ok(Recorder { out, dt: f32::NAN, last: vec![], steps: 0, error: None })
    }

    fn put(&mut self, f: Frame) {
        if self.error.is_none() {
            let r = postcard::to_stdvec(&f).map_err(|e| Error::Broken(e.to_string())).and_then(|b| self.out.write_all(&b).map_err(|e| Error::Io(e.to_string())));
            self.error = r.err();
        }
    }
    fn orders(&mut self, g: &mut Game) {
        if !g.horde.said.is_empty() {
            self.put(Frame::Orders(std::mem::take(&mut g.horde.said)));
        }
    }

    /// Шаг партии вместо `Game::step`. mind — что происходит сразу после шага: ход разума улья, он отдаёт приказы и забирает события.
    pub fn step(&mut self, g: &mut Game, dt: f32, inputs: &[Input], mind: impl FnOnce(&mut Game)) {
        self.orders(g);
        let new = inputs.iter().enumerate().map(|(k, i)| (self.last.get(k) != Some(i)).then_some(*i)).collect();
        self.last = inputs.to_vec();
        self.put(Frame::Step { dt: (self.dt != dt).then_some(dt), inputs: new });
        self.dt = dt;
        g.step(dt, inputs);
        mind(g);
        self.orders(g);
        self.steps += 1;
        if self.steps.is_multiple_of(CHECK) {
            self.put(Frame::Pulse(pulse(g)));
            if let Err(e) = self.out.flush() {
                self.error.get_or_insert(Error::Io(e.to_string()));
            }
        }
    }

    /// Новый человек вместо `Game::join`.
    pub fn join(&mut self, g: &mut Game) -> Option<usize> {
        let k = g.join()?;
        self.put(Frame::Join);
        Some(k)
    }

    /// Переставить человека.
    pub fn place(&mut self, g: &mut Game, who: usize, to: V3) {
        g.players[who].p = to;
        self.put(Frame::Move { who: who as u32, to });
    }

    /// Закончить запись и вернуть то, куда писали.
    pub fn finish(mut self, g: &mut Game) -> Result<W, Error> {
        self.orders(g);
        // События забирает разум, а при повторе разума нет: в сверку они не идут.
        g.events.clear();
        self.put(Frame::End(full(g)?));
        if let Some(e) = self.error {
            return Err(e);
        }
        self.out.flush().map_err(|e| Error::Io(e.to_string()))?;
        Ok(self.out)
    }
}

/// Чем кончился повтор.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Verdict {
    /// Всё состояние совпало до бита.
    Same,
    /// Запись обрывается (игра упала или её закрыли), но до обрыва всё совпало.
    Cut,
    /// Партия пошла иначе: сверка не сошлась после этого шага, на этой секунде партии.
    Differs { step: u32, lived: f64 },
}

/// Повтор записанной партии по шагам.
pub struct Replay {
    pub game: Game,
    /// Сколько шагов пройдено.
    pub steps: u32,
    data: Vec<u8>,
    at: usize,
    dt: f32,
    last: Vec<Input>,
}

impl Replay {
    /// rules — данные игры, с которыми шла партия, обычно `Rules::standard()`.
    pub fn open(data: Vec<u8>, rules: Rules) -> Result<Self, Error> {
        let rest = data.strip_prefix(&MAGIC).ok_or(Error::Foreign)?;
        let cut = || Error::Broken("запись обрывается в самом начале".into());
        let (len, rest) = rest.split_first_chunk::<8>().ok_or_else(cut)?;
        let len = usize::try_from(u64::from_le_bytes(*len)).map_err(|_| cut())?;
        let start = rest.get(..len).ok_or_else(cut)?;
        let (game, same, ..) = unpack_with(start, rules)?;
        if !same {
            return Err(Error::Rules);
        }
        Ok(Replay { game, steps: 0, at: MAGIC.len() + 8 + len, data, dt: f32::NAN, last: vec![] })
    }

    /// Пройти до следующего шага включительно. Some — повтор кончился.
    pub fn step(&mut self) -> Option<Verdict> {
        loop {
            let Ok((f, rest)) = postcard::take_from_bytes::<Frame>(&self.data[self.at..]) else { return Some(Verdict::Cut) };
            self.at = self.data.len() - rest.len();
            let g = &mut self.game;
            let differs = Verdict::Differs { step: self.steps, lived: g.lived };
            match f {
                Frame::Step { dt, inputs } => {
                    self.dt = dt.unwrap_or(self.dt);
                    // «То же, что в прошлый раз» без прошлого раза бывает только в испорченной записи.
                    let all: Option<Vec<Input>> = inputs.into_iter().enumerate().map(|(k, i)| i.or(self.last.get(k).copied())).collect();
                    let Some(all) = all else { return Some(Verdict::Cut) };
                    self.last = all;
                    g.step(self.dt, &self.last);
                    g.events.clear();
                    self.steps += 1;
                    return None;
                }
                Frame::Join => {
                    g.join();
                }
                Frame::Move { who, to } => match g.players.get_mut(who as usize) {
                    Some(p) => p.p = to,
                    None => return Some(differs),
                },
                Frame::Orders(all) => {
                    for o in all {
                        if g.horde.obey(&g.nav, &g.c, &mut g.rng, o).is_err() {
                            return Some(differs);
                        }
                    }
                }
                Frame::Pulse(want) => {
                    if pulse(g) != want {
                        return Some(differs);
                    }
                }
                Frame::End(want) => return Some(if full(g) == Ok(want) { Verdict::Same } else { differs }),
            }
        }
    }

    /// Пройти до конца.
    pub fn run(&mut self) -> Verdict {
        loop {
            if let Some(v) = self.step() {
                return v;
            }
        }
    }
}
