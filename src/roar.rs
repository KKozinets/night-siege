//! Шум финальной сцены: мотор, вой толпы и ветер. Записи крутятся по кругу, а сцена каждый кадр говорит, насколько
//! мотор близко, быстро ли он приближается и сколько мёртвых вокруг.
use crate::{
    echo::RATE,
    settings::{Group, Settings},
    tape,
};
use bevy::{
    audio::{AddAudioSource, AudioSinkPlayback, ChannelCount, Decodable, SampleRate, Source, Volume},
    prelude::*,
    tasks::AsyncComputeTaskPool,
};
use std::{
    f32::consts::TAU,
    num::NonZero,
    sync::{
        Arc, OnceLock,
        atomic::{AtomicU32, Ordering::Relaxed},
    },
    time::Duration,
};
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
        Player { wish: self.0.clone(), now: [0.0; N], first: true, reels: REELS.get_or_init(reels), motor: 0.0, at: 0, low: [0.0; 2], right: None }
    }
}

/// Мотор, толпа и ветер. Распаковываются при старте игры, чтобы сцена не ждала.
static REELS: OnceLock<[Arc<[i16]>; 3]> = OnceLock::new();
fn reels() -> [Arc<[i16]>; 3] {
    ["radial", "moans", "gust"].map(|n| tape::takes(n)[0].clone())
}
/// Оборотов в секунду, на которых записан мотор.
const TURNS: f32 = 30.0;

struct Player {
    wish: Arc<Wish>,
    now: [f32; N],
    first: bool,
    reels: &'static [Arc<[i16]>; 3],
    /// Место в записи мотора: её скорость меняется. Остальные идут своим ходом.
    motor: f64,
    at: usize,
    low: [f32; 2],
    right: Option<f32>,
}
impl Player {
    fn frame(&mut self) -> [f32; 2] {
        let dt = 1.0 / RATE as f32;
        for k in 0..N {
            let to = f32::from_bits(self.wish.0[k].load(Relaxed));
            // Смена плана слышна за десятую секунды, щелчка при этом нет.
            self.now[k] += (to - self.now[k]) * if self.first { 1.0 } else { 14.0 * dt };
        }
        self.first = false;
        self.at += 1;
        let [rev, engine, bright, crowd, wind, pan] = self.now;
        let [motor, moans, gust] = self.reels;
        // Петля со сдвигом: слева и справа звучат разные её места, поэтому толпа и ветер стоят вокруг.
        let at = |s: &[i16], k: f32| s[(self.at + (k * s.len() as f32) as usize) % s.len()] as f32 / i16::MAX as f32;
        let mut out = [0.0; 2];
        if engine > 0.001 {
            self.motor = (self.motor + (rev / TURNS) as f64) % motor.len() as f64;
            let (i, part) = (self.motor as usize, self.motor.fract() as f32);
            let (a, b) = (motor[i] as f32, motor[(i + 1) % motor.len()] as f32);
            let raw = (a + (b - a) * part) / i16::MAX as f32;
            let a = (TAU * bright * dt).min(1.0);
            self.low[0] += (raw - self.low[0]) * a;
            self.low[1] += (self.low[0] - self.low[1]) * a;
            let v = self.low[1] * 2.6 * engine;
            out = [v * (1.0 - pan * 0.45), v * (1.0 + pan * 0.45)];
        }
        if crowd > 0.001 {
            out[0] += (at(moans, 0.0) + at(moans, 0.31) * 0.6) * crowd * 1.5;
            out[1] += (at(moans, 0.55) + at(moans, 0.31) * 0.6) * crowd * 1.5;
        }
        if wind > 0.001 {
            out[0] += at(gust, 0.0) * wind * 1.6;
            out[1] += at(gust, 0.45) * wind * 1.6;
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
    app.add_audio_source::<Din>().init_resource::<Desk>().add_systems(Startup, || {
        AsyncComputeTaskPool::get().spawn(async { REELS.get_or_init(reels); }).detach();
    }).add_systems(PostUpdate, follow);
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
