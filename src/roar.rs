//! Шум финальной сцены: звездообразный мотор, вой толпы и ветер. Всё считает код прямо при воспроизведении, сцена
//! каждый кадр говорит, насколько мотор близко, быстро ли он приближается и сколько мёртвых вокруг.
use crate::{echo::RATE, settings::{Group, Settings}};
use bevy::{
    audio::{AddAudioSource, AudioSinkPlayback, ChannelCount, Decodable, SampleRate, Source, Volume},
    prelude::*,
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

/// Чего хочет сцена.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Mix {
    /// Оборотов мотора в секунду, уже со сдвигом от движения.
    pub rev: f32,
    /// Громкость мотора и выше какой частоты его не слышно, герц.
    pub engine: f32,
    pub bright: f32,
    pub crowd: f32,
    pub wind: f32,
    /// От −1 слева до 1 справа.
    pub pan: f32,
}
const N: usize = 6;
impl Mix {
    fn list(self) -> [f32; N] {
        [self.rev, self.engine, self.bright, self.crowd, self.wind, self.pan]
    }
}

#[derive(Default)]
struct Wish([AtomicU32; N]);

#[derive(Asset, TypePath, Clone)]
struct Din(Arc<Wish>);
impl Decodable for Din {
    type Decoder = Player;
    fn decoder(&self) -> Player {
        let mut r = Rng::new(41);
        let throats = std::array::from_fn(|_| Throat { f: 78.0 + r.f() * 95.0, at: r.f(), gate: r.f() * 6.0, pace: 0.16 + r.f() * 0.32, pan: r.f() * 2.0 - 1.0, open: 380.0 + r.f() * 520.0, low: [0.0; 2] });
        // Цилиндры стучат неодинаково: из-за этого мотор урчит, а не гудит.
        let hit = std::array::from_fn(|_| 0.72 + 0.56 * r.f());
        Player { wish: self.0.clone(), now: [0.0; N], first: true, r, turn: 0.0, hit, low: [0.0; 3], gust: [0.0; 3], throats, t: 0.0, right: None }
    }
}

/// Одно горло в толпе.
#[derive(Clone, Copy)]
struct Throat {
    f: f32,
    at: f32,
    gate: f32,
    pace: f32,
    pan: f32,
    open: f32,
    low: [f32; 2],
}
const THROATS: usize = 14;
/// Цилиндров у мотора: рабочий ход каждого раз в два оборота.
const CYLINDERS: usize = 9;

struct Player {
    wish: Arc<Wish>,
    now: [f32; N],
    first: bool,
    r: Rng,
    /// Место в двух оборотах вала, 0..1.
    turn: f32,
    hit: [f32; CYLINDERS],
    low: [f32; 3],
    gust: [f32; 3],
    throats: [Throat; THROATS],
    t: f32,
    right: Option<f32>,
}
impl Player {
    fn frame(&mut self) -> [f32; 2] {
        let dt = 1.0 / RATE as f32;
        self.t += dt;
        for k in 0..N {
            let to = f32::from_bits(self.wish.0[k].load(Relaxed));
            // Смена плана слышна за десятую секунды, щелчка при этом нет.
            self.now[k] += (to - self.now[k]) * if self.first { 1.0 } else { 14.0 * dt };
        }
        self.first = false;
        let [rev, engine, bright, crowd, wind, pan] = self.now;
        let white = self.r.f() * 2.0 - 1.0;
        let mut out = [0.0; 2];

        if engine > 0.001 {
            self.turn = (self.turn + rev * 0.5 * dt).fract();
            let place = self.turn * CYLINDERS as f32;
            let k = place as usize % CYLINDERS;
            let x = place.fract();
            // Выхлоп: резкий удар и спад, за ним тяжёлый низ винта.
            let bang = (-x * 5.5).exp() * (x * 26.0).min(1.0) * self.hit[k];
            let blades = (TAU * (self.turn * 2.0 * 4.0 * 0.6875)).sin();
            let shaft = (TAU * self.turn * 2.0).sin();
            let raw = (bang - 0.22) * 1.5 + white * bang * 0.55 + blades * 0.30 + shaft * 0.16;
            let a = (TAU * bright * dt).min(1.0);
            self.low[0] += (raw - self.low[0]) * a;
            self.low[1] += (self.low[0] - self.low[1]) * a;
            let v = (self.low[1] * 1.5).tanh() * engine;
            out[0] += v * (1.0 - pan * 0.45);
            out[1] += v * (1.0 + pan * 0.45);
        }
        if crowd > 0.001 {
            for h in &mut self.throats {
                h.gate += h.pace * dt;
                let swell = (h.gate * TAU * 0.5).sin().max(0.0).powi(2);
                if swell < 1e-3 {
                    h.at = (h.at + h.f * dt).fract();
                    continue;
                }
                // Голос сползает вниз к концу крика и дрожит.
                let bend = 1.0 + 0.22 * (h.gate * TAU).sin() + 0.02 * (self.t * 31.0 + h.f).sin();
                h.at = (h.at + h.f * bend * dt).fract();
                let saw = h.at * 2.0 - 1.0 + white * 0.7;
                let a = TAU * h.open * (0.7 + 0.6 * swell) * dt;
                h.low[0] += (saw - h.low[0]) * a.min(1.0);
                h.low[1] += (h.low[0] - h.low[1]) * (a * 0.32).min(1.0);
                let v = (h.low[0] - h.low[1]) * swell * crowd * 0.30;
                out[0] += v * (1.0 - h.pan * 0.7);
                out[1] += v * (1.0 + h.pan * 0.7);
            }
        }
        if wind > 0.001 {
            let sway = 0.65 + 0.35 * (self.t * 0.9).sin() * (self.t * 0.37 + 1.0).cos();
            self.gust[0] += (white - self.gust[0]) * (TAU * 900.0 * sway * dt).min(1.0);
            self.gust[1] += (self.gust[0] - self.gust[1]) * TAU * 140.0 * dt;
            let v = (self.gust[0] - self.gust[1]) * wind * 0.85;
            self.gust[2] += (v - self.gust[2]) * 0.25;
            out[0] += v;
            out[1] += self.gust[2] * 1.1;
        }
        out.map(|v| (v * 0.8).tanh())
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

/// Ручки шума: сцена пишет сюда, пока идёт.
#[derive(Resource, Default)]
pub struct Desk {
    wish: Arc<Wish>,
    /// None — сцены нет, звук не считается вовсе.
    pub mix: Option<Mix>,
}
#[derive(Component)]
struct Horn;

fn follow(mut commands: Commands, desk: Res<Desk>, set: Res<Settings>, time: Res<Time<Virtual>>, mut all: ResMut<Assets<Din>>, mut on: Query<(Entity, &mut AudioSink), With<Horn>>, born: Query<(), With<Horn>>) {
    let Some(m) = desk.mix else {
        on.iter().for_each(|e| commands.entity(e.0).despawn());
        return;
    };
    desk.wish.0.iter().zip(m.list()).for_each(|(w, v)| w.store(v.to_bits(), Relaxed));
    let volume = 0.62 * set.volume(Group::Air).max(set.volume(Group::Things));
    if born.is_empty() {
        commands.spawn((Horn, AudioPlayer(all.add(Din(desk.wish.clone()))), PlaybackSettings { volume: Volume::Linear(volume), ..PlaybackSettings::DESPAWN }));
    }
    for (_, mut sink) in &mut on {
        sink.set_volume(Volume::Linear(volume));
        if time.is_paused() != sink.is_paused() {
            if time.is_paused() { sink.pause() } else { sink.play() }
        }
    }
}

pub fn plugin(app: &mut App) {
    app.add_audio_source::<Din>().init_resource::<Desk>().add_systems(PostUpdate, follow);
}

/// Шум по записи ручек: (настройка, секунд). Для проверок и прослушивания.
#[cfg(test)]
pub fn perform(plan: &[(Mix, f32)]) -> Vec<f32> {
    let wish = Arc::new(Wish::default());
    let mut p = Din(wish.clone()).decoder();
    let mut out = vec![];
    for (m, secs) in plan {
        wish.0.iter().zip(m.list()).for_each(|(w, v)| w.store(v.to_bits(), Relaxed));
        out.extend(p.by_ref().take((secs * RATE as f32) as usize * 2));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Мотор слышен, вдали тише, и нигде ничего не хрипит.
    #[test]
    fn engine_fades_with_distance() {
        let near = Mix { rev: 36.0, engine: 1.0, bright: 4000.0, ..default() };
        let s = perform(&[(near, 1.0), (Mix { engine: 0.1, bright: 700.0, ..near }, 1.0), (Mix { crowd: 1.0, wind: 0.5, ..default() }, 3.0)]);
        assert!(s.iter().all(|v| v.is_finite() && v.abs() <= 1.0));
        let power = |a: f32, b: f32| { let r = RATE as f32 * 2.0; let p = &s[(a * r) as usize..(b * r) as usize]; (p.iter().map(|v| v * v).sum::<f32>() / p.len() as f32).sqrt() };
        assert!(power(0.3, 1.0) > 0.1 && power(1.5, 2.0) < power(0.3, 1.0) * 0.3, "{} {}", power(0.3, 1.0), power(1.5, 2.0));
        assert!(power(2.5, 5.0) > 0.02, "{}", power(2.5, 5.0));
    }
}
