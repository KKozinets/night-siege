//! Долгие звуки аэродрома: скрежет вещи, пока её тянут, и моторы. Петля живёт на своём месте, её громкость и высота меняются на ходу.
//! Записи лежат в `assets/haul`, откуда они, написано там же. Моторы собирает код.
use crate::{
    Phase,
    echo::{Clip, RATE, Room, pack},
    litter::Noise,
    settings::{Group, Settings},
};
use bevy::{
    audio::{AudioSinkPlayback, PlaybackMode, SpatialScale, Volume},
    prelude::*,
};
use std::{f32::consts::TAU, sync::Arc};
use world::Rng;

/// Что звучит по кругу.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hum {
    Haul(Noise),
    /// Звёздообразный мотор самолёта и генератор прожекторов.
    Radial,
    Diesel,
}
/// Петля у этой сущности. `loud` 0 — молчит, `pitch` — скорость.
#[derive(Component, Clone, Copy, Debug)]
#[require(Transform)]
pub struct Din {
    pub what: Hum,
    pub loud: f32,
    pub pitch: f32,
    /// До скольких метров слышно в полную силу.
    pub reach: f32,
}

macro_rules! wavs {
    ($name:literal) => {
        [include_bytes!(concat!("../assets/haul/", $name, "_loop.wav")).as_slice(), include_bytes!(concat!("../assets/haul/", $name, "0.wav")), include_bytes!(concat!("../assets/haul/", $name, "1.wav"))]
    };
}
const NOISES: [Noise; 6] = [Noise::Scrape, Noise::Drum, Noise::Timber, Noise::Tin, Noise::Leaves, Noise::Soft];
fn files(n: Noise) -> [&'static [u8]; 3] {
    match n {
        Noise::Scrape => wavs!("scrape"),
        Noise::Drum => wavs!("drum"),
        Noise::Timber => wavs!("timber"),
        Noise::Tin => wavs!("tin"),
        Noise::Leaves => wavs!("leaves"),
        Noise::Soft => wavs!("soft"),
    }
}
/// Запись 16 кГц, G.711: каждый отсчёт повторяется с серединой между соседями.
fn unpack(file: &[u8], ring: bool) -> Vec<f32> {
    let v: Vec<f32> = file[58..]
        .iter()
        .map(|b| {
            let b = !b;
            let v = (((b & 15) as i32 * 2 + 33) << (b >> 4 & 7)) - 33;
            (if b & 128 == 0 { v } else { -v }) as f32 / 8192.0
        })
        .collect();
    (0..v.len() * 2)
        .map(|i| {
            let next = if i / 2 + 1 < v.len() { v[i / 2 + 1] } else if ring { v[0] } else { 0.0 };
            if i % 2 == 0 { v[i / 2] } else { (v[i / 2] + next) * 0.5 }
        })
        .collect()
}

/// Мотор: вспышки цилиндров по очереди, каждый чуть иной, лязг клапанов и ветер от лопастей. Петля из целого числа оборотов.
fn motor(cylinders: usize, turns: usize, per: f32, low: f32, blades: usize) -> Vec<f32> {
    let n = (turns as f32 / per * RATE as f32) as usize;
    let mut r = Rng::new(cylinders as u64 * 31 + 7);
    // Четырёхтактный: каждый цилиндр вспыхивает раз в два оборота.
    let fires = turns * cylinders / 2;
    let own: Vec<(f32, f32)> = (0..cylinders).map(|_| (0.65 + 0.5 * r.f(), 0.88 + 0.24 * r.f())).collect();
    let mut out = vec![0.0f32; n];
    for k in 0..fires {
        let (gain, tone) = own[k * 2 % cylinders];
        let at = (k as f32 + 0.10 * (r.f() - 0.5)) / fires as f32 * n as f32;
        let gain = gain * (0.85 + 0.3 * r.f());
        let mut hiss = 0.0;
        for i in 0..(0.075 * RATE as f32) as usize {
            let t = i as f32 / RATE as f32;
            hiss += (r.f() * 2.0 - 1.0 - hiss) * 0.16;
            let thump = (TAU * low * tone * t * (1.0 + 1.2 * (-t * 60.0).exp())).sin() * (-t * 42.0).exp();
            let bark = (TAU * low * 2.7 * tone * t).sin() * (-t * 75.0).exp() * 0.5;
            let spit = hiss * (-t * 60.0).exp() * 1.5;
            out[(at as usize + i) % n] += (thump + bark + spit) * gain * (t * 1500.0).min(1.0);
        }
    }
    // Ветер лопастей и шорох железа: шум по кругу, начало сходится с концом.
    let mut wind: Vec<f32> = vec![0.0; n];
    let (mut a, mut b) = (0.0f32, 0.0f32);
    let seedling: Vec<f32> = (0..n).map(|_| r.f() * 2.0 - 1.0).collect();
    for i in 0..n * 2 {
        a += (seedling[i % n] - a) * 0.09;
        b += (a - b) * 0.02;
        wind[i % n] = a - b;
    }
    for (i, v) in out.iter_mut().enumerate() {
        let turn = i as f32 / n as f32 * turns as f32;
        let beat = if blades > 0 { 0.55 + 0.45 * (TAU * turn * blades as f32).cos() } else { 0.4 };
        *v += wind[i] * beat * if blades > 0 { 1.5 } else { 0.7 };
    }
    let peak = out.iter().fold(1e-6f32, |m, v| m.max(v.abs()));
    out.iter().map(|v| (v / peak * 1.7).tanh() * 0.9).collect()
}

#[derive(Resource)]
struct Tape {
    haul: Vec<[Arc<[i16]>; 3]>,
    radial: Arc<[i16]>,
    diesel: Arc<[i16]>,
    r: Rng,
}
fn setup(mut commands: Commands) {
    commands.insert_resource(Tape {
        haul: NOISES.iter().map(|n| { let f = files(*n); [pack(&unpack(f[0], true)), pack(&unpack(f[1], false)), pack(&unpack(f[2], false))] }).collect(),
        radial: pack(&motor(9, 16, 10.0, 62.0, 4)),
        diesel: pack(&motor(4, 24, 25.0, 88.0, 0)),
        r: Rng::new(9),
    });
}
/// На каких оборотах в секунду записана петля самолёта: во столько раз меняют `pitch`.
pub const RADIAL: f32 = 10.0;

/// Разовый удар: вещь легла или стукнулась.
#[derive(Resource, Default)]
pub struct Thuds(Vec<(Noise, Vec3, f32)>);
impl Thuds {
    pub fn add(&mut self, n: Noise, at: Vec3, loud: f32) {
        self.0.push((n, at, loud));
    }
}
#[derive(Component)]
struct Once(f32);

fn play(
    mut commands: Commands,
    time: Res<Time>,
    set: Res<Settings>,
    mut tape: ResMut<Tape>,
    mut clips: ResMut<Assets<Clip>>,
    mut thuds: ResMut<Thuds>,
    new: Query<(Entity, &Din), Without<SpatialAudioSink>>,
    started: Query<(), With<AudioPlayer<Clip>>>,
    mut on: Query<(&Din, &mut SpatialAudioSink)>,
    mut spent: Query<(Entity, &mut Once)>,
) {
    let volume = set.volume(Group::Things);
    for (e, d) in &new {
        if d.loud <= 0.01 || started.contains(e) || volume <= 0.0 {
            continue;
        }
        let s = match d.what {
            Hum::Haul(n) => tape.haul[n as usize][0].clone(),
            Hum::Radial => tape.radial.clone(),
            Hum::Diesel => tape.diesel.clone(),
        };
        let clip = Clip { s, wall: None, room: Room::OPEN };
        commands.entity(e).insert((AudioPlayer(clips.add(clip)), PlaybackSettings { mode: PlaybackMode::Loop, volume: Volume::Linear(d.loud * volume), speed: d.pitch.max(0.05), spatial: true, spatial_scale: Some(SpatialScale::new(1.0 / d.reach)), ..default() }));
    }
    for (d, mut sink) in &mut on {
        sink.set_volume(Volume::Linear(d.loud * volume));
        sink.set_speed(d.pitch.max(0.05));
    }
    for (n, at, loud) in thuds.0.drain(..) {
        let k = 1 + tape.r.range(0, 2) as usize;
        let s = tape.haul[n as usize][k].clone();
        if volume * loud > 0.0 {
            let speed = 0.92 + tape.r.f() * 0.16;
            commands.spawn((Once(4.0), AudioPlayer(clips.add(Clip { s, wall: None, room: Room::OPEN })), PlaybackSettings { mode: PlaybackMode::Despawn, volume: Volume::Linear(loud * volume), speed, spatial: true, spatial_scale: Some(SpatialScale::new(1.0 / 14.0)), ..default() }, Transform::from_translation(at)));
        }
    }
    for (e, mut o) in &mut spent {
        o.0 -= time.delta_secs();
        if o.0 < 0.0 {
            commands.entity(e).despawn();
        }
    }
}
/// На паузе партии молчат и моторы.
fn hold(time: Res<Time<Virtual>>, all: Query<&SpatialAudioSink, With<Din>>) {
    for s in &all {
        if time.is_paused() != s.is_paused() {
            if time.is_paused() { s.pause() } else { s.play() }
        }
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Thuds>()
        .add_systems(Startup, setup)
        .add_systems(Update, (play, hold).run_if(in_state(Phase::Play)))
        .add_systems(OnExit(Phase::Play), |mut c: Commands, all: Query<Entity, Or<(With<Din>, With<Once>)>>| all.iter().for_each(|e| c.entity(e).despawn()));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Петли сходятся без щелчка, удары гаснут, ничего не хрипит через край.
    #[test]
    fn loops_are_whole() {
        for n in NOISES {
            let f = files(n);
            let s = unpack(f[0], true);
            let step = s.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
            assert!((s[0] - s[s.len() - 1]).abs() <= step, "{n:?}");
            assert!(s.iter().all(|v| v.abs() <= 1.0) && s.iter().map(|v| v * v).sum::<f32>() / s.len() as f32 > 0.002, "{n:?}");
            for f in &f[1..] {
                let s = unpack(f, false);
                let power = |v: &[f32]| v.iter().map(|v| v * v).sum::<f32>() / v.len() as f32;
                assert!(power(&s[s.len() * 9 / 10..]) < power(&s[..s.len() / 4]) * 0.2, "{n:?}: удар не гаснет");
            }
        }
        for s in [motor(9, 16, 10.0, 62.0, 4), motor(4, 24, 25.0, 88.0, 0)] {
            let step = s.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
            assert!((s[0] - s[s.len() - 1]).abs() <= step && s.iter().all(|v| v.is_finite() && v.abs() < 1.0));
        }
    }

    /// Послушать: SOUNDS=папка cargo test --release -p night-siege hums_to_files
    #[test]
    fn hums_to_files() {
        let Ok(dir) = std::env::var("SOUNDS") else { return };
        let save = |name: String, s: &[f32]| std::fs::write(format!("{dir}/{name}.wav"), crate::echo::wav(s, 1)).unwrap();
        for n in NOISES {
            let f = files(n);
            let (l, a) = (unpack(f[0], true), unpack(f[1], false));
            save(format!("хлам {n:?}"), &[l.clone(), l, a, vec![0.0; 9000]].concat());
        }
        save("мотор".into(), &motor(9, 16, 10.0, 62.0, 4).repeat(4));
        save("генератор".into(), &motor(4, 24, 25.0, 88.0, 0).repeat(4));
    }
}
