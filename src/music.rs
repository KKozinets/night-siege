//! Музыка партии: одна бесконечная пьеса, которую код сочиняет на ходу. Часы у неё одни, а слоёв три: тишина,
//! тревога, погоня. Опасность только прибавляет и убавляет слои, поэтому переход никогда не рвёт такт.
use crate::{
    Phase,
    echo::{Hall, RATE, Room, pack},
    player::Eye,
    session::{Session, View},
    settings::{Group, Settings},
};
use bevy::{
    audio::{AddAudioSource, AudioSinkPlayback, ChannelCount, Decodable, SampleRate, Source, Volume},
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, futures::check_ready},
};
use std::{
    f32::consts::TAU,
    num::NonZero,
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering::Relaxed},
    },
    time::Duration,
};
use world::Rng;

/// Отсчётов в шестнадцатой доле: 126 четвертей в минуту.
const TICK: u32 = RATE * 60 / 126 / 4;
/// Шестнадцатых в такте.
const BAR: u32 = 16;
/// Громкость музыки против остальных звуков.
const LEVEL: f32 = 0.34;

/// Накал: 0 — тишина, 1 — тревога, 2 — погоня.
const CALM: f32 = 0.0;
const ALARM: f32 = 1.0;
const CHASE: f32 = 2.0;

// ---------- Инструменты ----------

/// Записи инструментов, каждая на одной ноте. Другие ноты получаются из неё скоростью.
struct Kit {
    all: [Arc<[i16]>; TOOLS],
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tool {
    /// Смычок, долгая нота.
    Bow,
    /// Старое пианино через стену.
    Keys,
    /// Короткий удар смычком по низкой струне.
    Jab,
    /// Большой барабан и удар по ободу.
    Drum,
    Rim,
    /// Медь: рёв на сильную долю.
    Horn,
    /// Скрипки дрожат на соседних нотах.
    Shiver,
}
const TOOLS: usize = 7;
impl Tool {
    const ALL: [Tool; TOOLS] = [Tool::Bow, Tool::Keys, Tool::Jab, Tool::Drum, Tool::Rim, Tool::Horn, Tool::Shiver];
    /// Нота записи в полутонах от ля большой октавы (55 Гц × 2^(n/12)) и длина в секундах.
    fn base(self) -> (f32, f32) {
        match self {
            Tool::Bow => (12.0, 7.0),
            Tool::Keys => (36.0, 3.6),
            Tool::Jab => (12.0, 0.42),
            Tool::Drum => (0.0, 1.1),
            Tool::Rim => (0.0, 0.16),
            Tool::Horn => (0.0, 2.6),
            Tool::Shiver => (43.0, 3.8),
        }
    }
    fn record(self) -> Vec<f32> {
        let (note, secs) = self.base();
        let (f, n) = (55.0 * 2f32.powf(note / 12.0), (secs * RATE as f32) as usize);
        let mut r = Rng::new(self as u64 + 301);
        let mut white = Rng::new(self as u64 + 17);
        let (mut low, mut mid) = (0.0f32, 0.0f32);
        // Строй: фаза каждой гармоники и её медленное дыхание у каждого музыканта свои.
        let odd: Vec<[f32; 3]> = (0..64).map(|_| [r.f(), r.f() * TAU, 0.13 + r.f() * 0.5]).collect();
        let mut s: Vec<f32> = (0..n)
            .map(|i| {
                let (t, p) = (i as f32 / RATE as f32, i as f32 / n as f32);
                let noise = white.f() * 2.0 - 1.0;
                low += (noise - low) * 0.05;
                mid += (noise - mid) * 0.25;
                match self {
                    Tool::Bow => {
                        // Трое играют вместе, чуть расходясь.
                        let gate = (p / 0.26).min(1.0).powi(2) * ((1.0 - p) / 0.4).min(1.0).powi(2);
                        let mut v = 0.0;
                        for (j, cents) in [-4.0f32, 0.0, 5.0].into_iter().enumerate() {
                            let sway = 0.0009 * (TAU * (4.3 + 0.4 * j as f32) * t).sin() / 4.5;
                            let at = f * 2f32.powf(cents / 1200.0) * (t + sway);
                            for h in 1..=8 {
                                let o = odd[j * 8 + h];
                                let breath = 0.7 + 0.3 * (TAU * o[2] * t + o[1]).sin();
                                v += (TAU * (at * h as f32 + o[0]).fract()).sin() * breath / (h as f32).powf(1.15);
                            }
                        }
                        (v + mid * 0.18) * gate
                    }
                    Tool::Keys => {
                        // Две струны на ноту, верхние гармоники жёстче и гаснут раньше.
                        let mut v = 0.0;
                        for h in 1..=7 {
                            let hf = h as f32;
                            let up = f * hf * (1.0 + 0.0007 * hf * hf).sqrt();
                            v += ((TAU * up * t).sin() + (TAU * up * 1.0016 * t + 1.0).sin()) * (-t * (0.9 + 0.75 * hf)).exp() / hf.powf(1.5);
                        }
                        (v + low * 3.0 * (-t * 70.0).exp()) * (t * 260.0).min(1.0) * ((1.0 - p) * 6.0).min(1.0)
                    }
                    Tool::Jab => {
                        let mut v = 0.0;
                        for h in 1..=12 {
                            let hf = h as f32;
                            v += (TAU * (f * hf * t + odd[h][0])).sin() * (-t * (6.0 + 1.6 * hf)).exp() / hf.powf(0.95);
                        }
                        (v + mid * 1.6 * (-t * 45.0).exp()) * (t * 180.0).min(1.0) * ((1.0 - p) * 8.0).min(1.0)
                    }
                    Tool::Drum => {
                        // Кожа: тон падает; второй тон выше слышен и в телефоне.
                        let at = 47.0 * t + 34.0 / 24.0 * (1.0 - (-t * 24.0).exp());
                        let skin = (TAU * at).sin() * (-t * 5.0).exp() + 0.7 * (TAU * at * 2.31).sin() * (-t * 8.0).exp();
                        (skin + low * 5.0 * (-t * 30.0).exp()) * (t * 500.0).min(1.0) * ((1.0 - p) * 6.0).min(1.0)
                    }
                    Tool::Rim => {
                        let ring = [1240.0, 1873.0, 2977.0].iter().enumerate().map(|(j, f)| (TAU * f * t).sin() * (-t * (38.0 + 14.0 * j as f32)).exp()).sum::<f32>();
                        (ring * 0.5 + (noise - mid) * 0.7 * (-t * 60.0).exp()) * (t * 900.0).min(1.0) * ((1.0 - p) * 5.0).min(1.0)
                    }
                    Tool::Horn => {
                        // Раструб раскрывается: верха приходят позже и уходят раньше.
                        let open = (p / 0.16).min(1.0) * (1.0 - p).powf(1.6);
                        let mut v = 0.0;
                        for (j, cents) in [-7.0f32, 6.0].into_iter().enumerate() {
                            let at = f * 2f32.powf(cents / 1200.0) * t;
                            for h in 1..=18 {
                                let hf = h as f32;
                                v += (TAU * (at * hf + odd[j * 18 + h][0]).fract()).sin() * open.powf(0.25 + hf * 0.11) / hf.powf(0.7);
                            }
                        }
                        v * (t * 30.0).min(1.0)
                    }
                    Tool::Shiver => {
                        let swell = (p * TAU * 0.5).sin().powi(2);
                        let mut v = 0.0;
                        // Полтона врозь.
                        for (j, step) in [0.0f32, 1.0, 7.0].into_iter().enumerate() {
                            let bow = 0.6 + 0.4 * (TAU * (10.5 + 0.9 * j as f32) * t + odd[j][1]).sin();
                            let at = f * 2f32.powf(step / 12.0) * t;
                            for h in 1..=4 {
                                v += (TAU * (at * h as f32 + odd[j * 4 + h][0]).fract()).sin() * bow / (h as f32).powf(1.6);
                            }
                        }
                        (v + (noise - mid) * 0.12) * swell
                    }
                }
            })
            .collect();
        let peak = s.iter().fold(1e-6f32, |a, v| a.max(v.abs()));
        s.iter_mut().for_each(|v| *v /= peak);
        s
    }
}
impl Kit {
    fn new() -> Self {
        Kit { all: Tool::ALL.map(|t| pack(&t.record())) }
    }
}

// ---------- Пьеса ----------

/// Аккорды: бас и три голоса, полутоны от ля. Второй ход вниз на полтона (си-бемоль) и держит жуть.
const CHORDS: [[i32; 4]; 5] = [[0, 7, 12, 15], [1, 8, 13, 17], [-4, 3, 8, 12], [5, 12, 17, 20], [-2, 5, 10, 13]];
/// Куда можно пойти после каждого.
const NEXT: [&[usize]; 5] = [&[1, 2, 3, 4], &[0, 0, 4], &[1, 4, 0], &[0, 1], &[0, 2]];

/// Слой пьесы.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Layer {
    Calm,
    Alarm,
    Chase,
    /// Финальная сцена: от накала не зависит.
    Film,
}
/// Насколько слышен слой при этом накале.
fn share(l: Layer, heat: f32) -> f32 {
    let rise = |a: f32, b: f32| {
        let t = ((heat - a) / (b - a)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    match l {
        Layer::Calm => 1.0 - 0.45 * rise(0.6, 1.8),
        Layer::Alarm => rise(0.1, 0.9),
        Layer::Chase => rise(1.15, 1.8),
        Layer::Film => 1.0,
    }
}

/// Звучащая нота.
struct Note {
    tool: Tool,
    layer: Layer,
    at: f64,
    pace: f64,
    /// Громкость слева и справа.
    gain: [f32; 2],
    /// Отсчётов до того, как смычок снимут. Ноль у тех, кто гаснет сам.
    hold: u32,
    fade: f32,
}

/// Что игра сообщает музыке. Пишет система раз в кадр, читает звуковой поток.
#[derive(Default)]
struct Wish {
    heat: AtomicU32,
    /// В меню и на паузе пьеса идёт без долгих пауз.
    steady: AtomicU32,
    /// Секунда финальной сцены плюс один, 0 — сцены нет. И есть ли в ней план с оставшимися.
    film: AtomicU32,
    left: AtomicU32,
}

/// Пьеса как источник звука.
#[derive(Asset, TypePath, Clone)]
struct Score {
    kit: Arc<Kit>,
    wish: Arc<Wish>,
    seed: u64,
}
impl Decodable for Score {
    type Decoder = Player;
    fn decoder(&self) -> Player {
        Player { kit: self.kit.clone(), wish: self.wish.clone(), r: Rng::new(self.seed), heat: 0.0, tick: 0, left: 0, chord: 0, since: 0, chased: false, rest: 0, phrase: 3, film: None, notes: Vec::with_capacity(48), hall: Hall::new(Room::HALL), right: None }
    }
}

struct Player {
    kit: Arc<Kit>,
    wish: Arc<Wish>,
    r: Rng,
    heat: f32,
    /// Шестнадцатая от начала и сколько отсчётов до следующей.
    tick: u32,
    left: u32,
    chord: usize,
    /// Тактов звучит этот аккорд.
    since: u32,
    /// Погоня уже началась: медь ревёт только в первый миг и на смене аккорда.
    chased: bool,
    /// Аккордов тишины впереди и аккордов до неё.
    rest: u32,
    phrase: u32,
    /// Шестнадцатая финальной сцены.
    film: Option<u32>,
    notes: Vec<Note>,
    hall: Hall,
    right: Option<f32>,
}

impl Player {
    /// `pan` от −1 слева до 1 справа, `secs` — сколько держать, 0 — пока не отзвучит.
    fn hit(&mut self, layer: Layer, tool: Tool, note: i32, gain: f32, pan: f32, secs: f32) {
        // Неслышный слой нот не берёт: войдя, он начнёт с доли, а не с хвоста.
        if share(layer, self.heat) < 0.02 {
            return;
        }
        let pace = 2f64.powf((note as f64 - tool.base().0 as f64) / 12.0);
        let gain = gain * (0.9 + 0.2 * self.r.f());
        self.notes.push(Note { tool, layer, at: 0.0, pace, gain: [gain * (1.0 - pan * 0.6), gain * (1.0 + pan * 0.6)], hold: (secs * RATE as f32) as u32, fade: 1.0 });
    }

    /// Очередная шестнадцатая: кому вступать.
    fn beat(&mut self) {
        let film = f32::from_bits(self.wish.film.load(Relaxed));
        if film > 0.0 {
            // Часы у музыки свои. Сверяемся со сценой, только если разошлись на две четверти: после загрузки или обрыва.
            let real = ((film - 1.0) * RATE as f32 / TICK as f32).round() as u32;
            let at = self.film.filter(|f| f.abs_diff(real) < 8).unwrap_or(real);
            self.film = Some(at + 1);
            self.epic(at);
            return;
        }
        if self.film.take().is_some() {
            // Сцена кончилась: тихая музыка начинается с начала фразы.
            (self.tick, self.since, self.rest, self.phrase, self.chord, self.chased) = (0, 0, 2, 3, 0, false);
        }
        let at = self.tick % BAR;
        let bar = self.tick / BAR;
        self.tick = self.tick.wrapping_add(1);
        let (alarm, chase) = (self.heat > 0.4, self.heat > 1.5);
        if at == 0 {
            let long = if chase { 2 } else { 4 };
            if self.since >= long || self.since == 0 {
                self.turn(alarm);
            }
            self.since += 1;
        }
        let root = CHORDS[self.chord][0];
        // Тревога: сердце стучит дважды в такт, низкие струны отбивают четверти.
        if at == 0 || at == 3 {
            self.hit(Layer::Alarm, Tool::Drum, 0, if at == 0 { 0.5 } else { 0.32 }, 0.0, 0.0);
        }
        if !chase && (at.is_multiple_of(4) || at == 14) {
            let last = bar % 2 == 1 && at >= 12;
            self.hit(Layer::Alarm, Tool::Jab, root + if last { 13 } else { 12 }, if at == 0 { 0.34 } else { 0.22 }, -0.3, 0.0);
        }
        if at == 8 && bar.is_multiple_of(4) {
            let up = [0, 1, -2, 5][self.r.range(0, 4) as usize];
            self.hit(Layer::Alarm, Tool::Shiver, 43 + up, 0.17, 0.5, 0.0);
        }
        if chase && !self.chased {
            self.hit(Layer::Chase, Tool::Horn, root, 0.5, 0.0, 0.0);
        }
        self.chased = chase;
        self.run(at, bar, root);
    }

    /// Финальная сцена. Начинается той же погоней на ту же долю, на отрыве минор раскрывается в мажор, над домом
    /// остаётся одна тема, у стены она звучит в полную силу и кончается на пианино.
    fn epic(&mut self, tick: u32) {
        use Tool::*;
        let (bar, at) = (tick / BAR, tick % BAR);
        // План с оставшимися вставлен после отрыва, такты за ним сдвинуты.
        let left = self.wish.left.load(Relaxed) != 0;
        let (bar, alone) = if !left || bar < 13 { (bar, false) } else if bar < 13 + sim::STAY { (bar - 13, true) } else { (bar - sim::STAY, false) };
        let f = Layer::Film;
        if alone {
            // Один смычок и редкие ноты: самолёт ушёл.
            if at == 0 && bar.is_multiple_of(2) {
                self.hit(f, Bow, if bar == 0 { 12 } else { 8 }, 0.30, -0.2, 7.0);
                self.hit(f, Bow, if bar == 0 { 19 } else { 15 }, 0.18, 0.3, 6.0);
            }
            if let Some(n) = [(0, 4, 39), (0, 10, 38), (1, 4, 36), (2, 4, 39), (2, 10, 36), (3, 4, 34)].iter().find(|n| (n.0, n.1) == (bar, at)) {
                self.hit(f, Keys, n.2, 0.30, 0.1, 0.0);
            }
            return;
        }
        // Бас по тактам, полутоны от ля: фа −4, соль −2, ля 0, до 3.
        const BASS: [i32; 35] = [0, 0, 0, -4, -2, 0, -4, -2, 0, -4, -2, 3, 3, 3, -2, 0, -4, -4, 3, -2, 0, -4, -2, -2, -4, -2, 0, 3, -4, 3, -2, 0, -4, 3, 3];
        let Some(&root) = BASS.get(bar as usize) else { return };
        // Трезвучие над басом: минор только на ля.
        let third = if root == 0 { 3 } else { 4 };
        let run = bar < 12;
        let full = (24..28).contains(&bar);
        if run {
            const DRUM: [f32; 16] = [1.0, 0.0, 0.0, 0.6, 0.0, 0.0, 0.75, 0.0, 0.9, 0.0, 0.0, 0.6, 0.0, 0.0, 0.8, 0.0];
            const LINE: [i32; 16] = [0, 0, 12, 0, 0, 12, 0, 0, 7, 0, 12, 0, 7, 0, 12, 7];
            let i = at as usize;
            let rise = 0.75 + 0.03 * bar as f32;
            // Перед отрывом барабаны бьют сплошной дробью.
            let roll = bar == 10 && at >= 8;
            let drum = if roll { 0.5 + 0.06 * (at - 8) as f32 } else { DRUM[i] };
            if drum > 0.0 && bar != 11 {
                self.hit(f, Drum, if i.is_multiple_of(8) { 0 } else { 4 }, drum * 0.62 * rise, if i.is_multiple_of(8) { 0.0 } else { 0.35 }, 0.0);
            }
            if i % 8 == 4 && bar != 11 {
                self.hit(f, Rim, 0, 0.26, 0.45, 0.0);
            }
            if bar < 11 {
                self.hit(f, Jab, root + 12 + LINE[i], if i.is_multiple_of(4) { 0.42 } else { 0.26 } * rise, if LINE[i] == 0 { -0.35 } else { 0.35 }, 0.0);
            }
        }
        // Долгие ноты: на разбеге поднимаются, дальше держат аккорд.
        if at == 0 {
            let loud = match bar { 0..3 => 0.12, 3..11 => 0.20, 11..13 => 0.30, 13..17 => 0.13, 17..21 => 0.20, 21..24 => 0.12, 24..28 => 0.30, _ => 0.13 };
            let last = bar == 33;
            if bar != 12 && bar != 34 && bar != 15 {
                let hold = if last { 7.0 } else if matches!(bar, 11 | 14) { 4.2 } else { 2.4 };
                self.hit(f, Bow, root + 12, loud * 1.25, 0.1, hold);
                self.hit(f, Bow, root + 19, loud, -0.6, hold);
                self.hit(f, Bow, root + 12 + 12 + third, loud * 0.85, 0.6, hold);
            }
            if matches!(bar, 0 | 3 | 5 | 8 | 11 | 24 | 26 | 27) {
                self.hit(f, Horn, root, if bar == 11 || full { 0.60 } else { 0.42 }, 0.0, 0.0);
            }
            if bar == 11 || full {
                self.hit(f, Horn, root + 7, 0.34, 0.4, 0.0);
                self.hit(f, Drum, 0, 0.95, 0.0, 0.0);
            }
        }
        if full && (at == 8 || at == 14) {
            self.hit(f, Drum, 0, if at == 8 { 0.6 } else { 0.4 }, 0.1, 0.0);
        }
        if (bar == 9 || bar == 10) && at == 0 {
            self.hit(f, Shiver, 43, 0.16, 0.5, 0.0);
        }
        // Тема: четыре такта, (такт, доля, нота).
        const THEME: [(u32, u32, i32); 12] = [(0, 0, 39), (0, 6, 36), (0, 8, 39), (0, 12, 43), (1, 0, 43), (1, 8, 41), (1, 12, 39), (2, 0, 41), (2, 6, 38), (2, 8, 34), (3, 0, 39), (3, 8, 43)];
        let note = |bar: u32| THEME.iter().find(|n| (n.0, n.1) == (bar, at)).map(|n| n.2);
        match bar {
            // В дверях: первые ноты темы, с паузами.
            13..17 => {
                if let Some(n) = [(13, 8, 43), (14, 0, 41), (14, 8, 38), (15, 4, 39), (16, 0, 36), (16, 8, 39)].iter().find(|n| (n.0, n.1) == (bar, at)) {
                    self.hit(f, Keys, n.2, 0.40, -0.1, 0.0);
                }
            }
            17..21 => {
                if let Some(n) = note(bar - 17) {
                    self.hit(f, Keys, n, 0.44, -0.1, 0.0);
                    self.hit(f, Keys, n - 12, 0.20, 0.2, 0.0);
                }
                if at % 8 == 4 {
                    self.hit(f, Keys, root + 24 + third, 0.14, 0.4, 0.0);
                }
            }
            21..24 => {
                if at == 4 && bar < 23 {
                    self.hit(f, Keys, root + 36, 0.26, 0.2, 0.0);
                }
                if bar == 23 && at >= 8 {
                    self.hit(f, Drum, 0, 0.16 + 0.05 * (at - 8) as f32, 0.0, 0.0);
                }
            }
            24..28 => {
                if let Some(n) = note(bar - 24) {
                    self.hit(f, Keys, n, 0.42, -0.1, 0.0);
                    self.hit(f, Bow, n - 12, 0.34, 0.3, 1.1);
                    self.hit(f, Bow, n - 24, 0.24, -0.4, 1.4);
                }
                if at.is_multiple_of(2) {
                    self.hit(f, Jab, root + 12 + [0, 7, 12, 7][(at / 2 % 4) as usize], 0.20, 0.35, 0.0);
                }
            }
            28..=31 => {
                if let Some(n) = note(bar - 28) {
                    self.hit(f, Keys, n, 0.40, -0.1, 0.0);
                }
            }
            33 if at == 0 => [(15, 0.34), (27, 0.32), (31, 0.28), (34, 0.24), (43, 0.24)].iter().for_each(|n| self.hit(f, Keys, n.0, n.1, 0.0, 0.0)),
            _ => {}
        }
    }

    /// Погоня: струны бегут шестнадцатыми, барабаны ломают такт.
    fn run(&mut self, at: u32, bar: u32, root: i32) {
        const DRUM: [f32; 16] = [1.0, 0.0, 0.0, 0.6, 0.0, 0.0, 0.75, 0.0, 0.9, 0.0, 0.0, 0.6, 0.0, 0.0, 0.8, 0.0];
        const FILL: [f32; 16] = [1.0, 0.0, 0.0, 0.6, 0.0, 0.0, 0.75, 0.0, 0.9, 0.5, 0.6, 0.7, 0.8, 0.8, 0.9, 1.0];
        const LINE: [i32; 16] = [0, 0, 12, 0, 0, 12, 0, 0, 0, 0, 12, 0, 13, 0, 12, 0];
        let i = at as usize;
        let drum = if bar % 4 == 3 { FILL } else { DRUM }[i];
        if drum > 0.0 {
            let (note, pan) = if i.is_multiple_of(8) { (0, 0.0) } else { (4, 0.35) };
            self.hit(Layer::Chase, Tool::Drum, note, drum * 0.62, pan, 0.0);
        }
        if i % 8 == 4 || self.r.chance(0.07) {
            self.hit(Layer::Chase, Tool::Rim, 0, if i % 8 == 4 { 0.26 } else { 0.1 }, 0.45, 0.0);
        }
        self.hit(Layer::Chase, Tool::Jab, root + 12 + LINE[i], if i.is_multiple_of(4) { 0.4 } else { 0.24 }, if LINE[i] == 0 { -0.35 } else { 0.35 }, 0.0);
    }

    /// Новый аккорд. После нескольких подряд тихая музыка замолкает: иначе за сорок минут она надоест.
    fn turn(&mut self, alarm: bool) {
        self.since = 0;
        let to = NEXT[self.chord];
        self.chord = to[self.r.range(0, to.len() as i32) as usize];
        let steady = alarm || self.wish.steady.load(Relaxed) != 0;
        if self.rest > 0 && !steady {
            self.rest -= 1;
            if self.rest == 0 {
                (self.phrase, self.chord) = (3 + self.r.range(0, 3) as u32, 0);
            }
            return;
        }
        self.rest = 0;
        if self.phrase == 0 {
            if !steady {
                self.rest = 2 + self.r.range(0, 4) as u32;
                return;
            }
            self.phrase = 4;
        }
        self.phrase -= 1;
        let c = CHORDS[self.chord];
        // Самый низ слышен только в наушниках, поэтому тот же бас звучит и октавой выше.
        self.hit(Layer::Calm, Tool::Bow, c[0], 0.17, 0.0, 6.0);
        self.hit(Layer::Calm, Tool::Bow, c[0] + 12, 0.22, 0.25, 6.0);
        self.hit(Layer::Calm, Tool::Bow, c[1] + 12, 0.17, -0.6, 5.4);
        let top = c[2 + self.r.range(0, 2) as usize];
        self.hit(Layer::Calm, Tool::Bow, top + 12, 0.13, 0.6, 4.6);
        self.hit(Layer::Chase, Tool::Horn, c[0], 0.42, 0.0, 0.0);
    }

    /// Одинокие ноты пианино в тихих местах.
    fn keys(&mut self) {
        if self.rest == 0 && self.tick % 8 == 5 && self.r.chance(0.17) {
            let c = CHORDS[self.chord];
            let note = c[1 + self.r.range(0, 3) as usize] + 24 + if self.r.chance(0.2) { 1 } else { 0 };
            let pan = self.r.f() - 0.5;
            self.hit(Layer::Calm, Tool::Keys, note, 0.2, pan, 0.0);
        }
    }

    fn frame(&mut self) -> [f32; 2] {
        if self.left == 0 {
            self.left = TICK;
            self.beat();
            if self.film.is_none() {
                self.keys();
            }
        }
        self.left -= 1;
        // Накал растёт за секунду-полторы, остывает за десяток.
        let want = f32::from_bits(self.wish.heat.load(Relaxed));
        let pace = if want > self.heat { 1.5 } else { 0.16 } / RATE as f32;
        self.heat += (want - self.heat).clamp(-pace, pace);
        let gain = [Layer::Calm, Layer::Alarm, Layer::Chase, Layer::Film].map(|l| share(l, self.heat));
        let mut out = [0.0; 2];
        for n in &mut self.notes {
            let s = &self.kit.all[n.tool as usize];
            let i = n.at as usize;
            let (a, b) = (s[i] as f32, s.get(i + 1).map_or(0.0, |v| *v as f32));
            let v = (a + (b - a) * n.at.fract() as f32) / i16::MAX as f32 * n.fade * gain[n.layer as usize];
            out[0] += v * n.gain[0];
            out[1] += v * n.gain[1];
            n.at += n.pace;
            if n.hold > 0 {
                n.hold -= 1;
                // Смычок снят: ещё две секунды нота гаснет.
                if n.hold == 0 {
                    n.fade = 0.99999;
                }
            } else if n.fade < 1.0 {
                n.fade -= 0.5 / RATE as f32;
            }
        }
        self.notes.retain(|n| n.fade > 0.0 && (n.at as usize) < self.kit.all[n.tool as usize].len());
        let wet = self.hall.step(out[0] + out[1]);
        // Мягкий предел: на пике погони ничего не хрипит.
        std::array::from_fn(|i| ((out[i] + wet[i] * 0.5) * 0.8).tanh())
    }
}
impl Iterator for Player {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if let Some(r) = self.right.take() {
            return Some(r);
        }
        let [l, r] = self.frame();
        self.right = Some(r);
        Some(l)
    }
}
impl Source for Player {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> ChannelCount {
        const { NonZero::new(2).unwrap() }
    }
    fn sample_rate(&self) -> SampleRate {
        const { NonZero::new(RATE).unwrap() }
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

// ---------- Игра ----------

/// Накал по тому, что творится вокруг игрока.
fn danger(v: &View, eye: Vec3) -> f32 {
    if v.summary.is_some() {
        return CALM;
    }
    let mut chase = 0u32;
    let mut alarm = 0.0f32;
    for b in v.bodies.iter().filter(|b| !b.dead) {
        let d = Vec3::from(b.p).distance(eye);
        if b.hunting && d < 28.0 {
            chase += 1;
        }
        // Гонятся поодаль, рядом что-то проверяют или просто подошли вплотную.
        let far = if b.hunting { 70.0 } else if b.searching { 35.0 } else { 9.0 };
        if d < far {
            alarm = alarm.max(0.7 + 0.3 * (1.0 - d / far));
        }
    }
    if chase > 0 { CHASE - 0.3 / chase as f32 } else { alarm }
}

/// Сколько секунд музыка ещё помнит опасность: погоня за углом не кончилась.
#[derive(Default)]
struct Memory {
    chase: f32,
    alarm: f32,
}
impl Memory {
    fn feel(&mut self, now: f32, dt: f32) -> f32 {
        self.chase = if now > ALARM { 5.0 } else { (self.chase - dt).max(0.0) };
        self.alarm = if now > CALM { 14.0 } else { (self.alarm - dt).max(0.0) };
        if self.chase > 0.0 { now.max(CHASE - 0.3) } else if self.alarm > 0.0 { now.max(0.7) } else { now }
    }
}

#[derive(Resource)]
struct Concert {
    tuning: Option<Task<Kit>>,
    wish: Arc<Wish>,
    seed: u64,
}
#[derive(Component)]
struct Orchestra;

/// Инструменты записываются в стороне: старт игры их не ждёт.
fn tune(mut commands: Commands) {
    let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_secs());
    commands.insert_resource(Concert { tuning: Some(AsyncComputeTaskPool::get().spawn(async { Kit::new() })), wish: default(), seed });
}
fn start(mut commands: Commands, mut concert: ResMut<Concert>, mut scores: ResMut<Assets<Score>>) {
    let Some(kit) = concert.tuning.as_mut().and_then(check_ready) else { return };
    concert.tuning = None;
    let score = Score { kit: Arc::new(kit), wish: concert.wish.clone(), seed: concert.seed };
    commands.spawn((Orchestra, AudioPlayer(scores.add(score)), PlaybackSettings { volume: Volume::SILENT, ..PlaybackSettings::ONCE }));
}

fn conduct(concert: Res<Concert>, film: Res<crate::finale::Film>, phase: Res<State<Phase>>, s: Option<Res<Session>>, eye: Single<&Transform, With<Eye>>, set: Res<Settings>, real: Res<Time<Real>>, game: Res<Time<Virtual>>, all: Query<&mut AudioSink, With<Orchestra>>, mut memory: Local<Memory>) {
    let live = s.filter(|_| *phase.get() == Phase::Play && !game.is_paused());
    let heat = match &live {
        Some(s) if s.now().summary.is_none() => memory.feel(danger(s.now(), eye.translation), real.delta_secs()),
        // На паузе погоня не забыта, в меню и под итогом вспоминать нечего.
        _ => {
            if !game.is_paused() {
                *memory = default();
            }
            CALM
        }
    };
    concert.wish.heat.store(heat.to_bits(), Relaxed);
    let scene = live.as_ref().filter(|s| s.now().summary.is_none()).and_then(|s| s.now().flight);
    concert.wish.film.store(scene.map_or(0.0, |_| film.t + 1.0).to_bits(), Relaxed);
    concert.wish.left.store(scene.is_some_and(|f| f.left()) as u32, Relaxed);
    concert.wish.steady.store(live.is_none() as u32, Relaxed);
    let volume = LEVEL * set.volume(Group::Music);
    for mut sink in all {
        sink.set_volume(Volume::Linear(volume));
        // Выключенная музыка не занимает процессор.
        if (volume <= 0.0) != sink.is_paused() {
            if volume <= 0.0 { sink.pause() } else { sink.play() }
        }
    }
}

pub fn plugin(app: &mut App) {
    app.add_audio_source::<Score>().add_systems(Startup, tune).add_systems(Update, (start.run_if(|s: Res<Concert>| s.tuning.is_some()), conduct));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::echo::wav;

    /// Пьеса по часам: (накал, секунд).
    fn perform(plan: &[(f32, f32)], steady: bool) -> Vec<f32> {
        let wish = Arc::new(Wish::default());
        wish.steady.store(steady as u32, Relaxed);
        let mut p = Score { kit: Arc::new(Kit::new()), wish: wish.clone(), seed: 4 }.decoder();
        let mut out = vec![];
        for &(heat, secs) in plan {
            wish.heat.store(heat.to_bits(), Relaxed);
            out.extend(p.by_ref().take((secs * RATE as f32) as usize * 2));
        }
        out
    }
    /// Сила звука по четвертям секунды.
    fn power(s: &[f32]) -> Vec<f32> {
        s.chunks(RATE as usize / 2).map(|c| (c.iter().map(|v| v * v).sum::<f32>() / c.len() as f32).sqrt()).collect()
    }

    /// Погоня громче тревоги, тревога громче тишины. На переходах нет ни провалов, ни щелчков.
    #[test]
    fn music_follows_danger_without_breaks() {
        let s = perform(&[(CALM, 12.0), (ALARM, 16.0), (CHASE, 16.0), (ALARM, 20.0), (CALM, 20.0)], true);
        assert!(s.iter().all(|v| v.is_finite() && v.abs() < 1.0));
        let p = power(&s);
        let mean = |a: usize, b: usize| p[a * 4..b * 4].iter().sum::<f32>() / ((b - a) * 4) as f32;
        let (calm, alarm, chase, after) = (mean(4, 12), mean(18, 28), mean(32, 44), mean(76, 84));
        assert!(chase > alarm * 1.2 && alarm > calm * 1.1, "{calm} {alarm} {chase}");
        assert!(after < chase * 0.6, "{after} {chase}");
        // После вступления музыка не пропадает ни на четверть секунды.
        let hole = p[8..].iter().fold(1.0f32, |a, v| a.min(*v));
        assert!(hole > 0.004, "провал: {hole}");
        // Щелчок — скачок между соседними отсчётами, какого нет внутри ровной погони.
        let jump = |a: usize, b: usize| s[a * RATE as usize * 2..b * RATE as usize * 2].windows(3).fold(0.0f32, |m, w| m.max((w[2] - w[0]).abs()));
        assert!(jump(0, 84) <= jump(32, 44) * 1.5, "{} {}", jump(0, 84), jump(32, 44));
    }

    /// В долгой тишине музыка делает паузы, а в меню играет без них.
    #[test]
    fn quiet_has_rests() {
        let idle = |steady| power(&perform(&[(CALM, 240.0)], steady))[40..].iter().filter(|p| **p < 0.002).count();
        assert!(idle(false) > 60, "{}", idle(false));
        assert_eq!(idle(true), 0);
    }

    #[test]
    fn memory_keeps_the_fear() {
        let mut m = Memory::default();
        assert_eq!(m.feel(CALM, 0.1), CALM);
        assert_eq!(m.feel(2.0, 0.1), 2.0);
        assert!(m.feel(CALM, 3.0) > ALARM);
        assert!((0.5..ALARM).contains(&m.feel(CALM, 3.0)));
        assert_eq!(m.feel(CALM, 30.0), CALM);
    }

    /// Послушать: SOUNDS=папка cargo test --release -p night-siege music_to_files.
    #[test]
    fn music_to_files() {
        let Ok(dir) = std::env::var("SOUNDS") else { return };
        for t in Tool::ALL {
            std::fs::write(format!("{dir}/tool-{t:?}.wav"), wav(&t.record(), 1)).expect("папка для звуков");
        }
        let s = perform(&[(CALM, 22.0), (ALARM, 18.0), (CHASE, 22.0), (0.7, 14.0), (CALM, 14.0)], true);
        std::fs::write(format!("{dir}/music.wav"), wav(&s, 2)).expect("папка для звуков");
    }
}
