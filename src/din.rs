//! Долгие звуки аэродрома: скрежет вещи, пока её тянут, и моторы. Петля живёт на своём месте, её громкость и высота меняются на ходу.
use crate::{
    Phase,
    echo::{Clip, Room},
    litter::Noise,
    settings::{Group, Settings},
    tape,
};
use bevy::{
    audio::{AudioSinkPlayback, PlaybackMode, SpatialScale, Volume},
    prelude::*,
    tasks::futures::check_ready,
};
use std::sync::Arc;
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

const NOISES: [Noise; 6] = [Noise::Scrape, Noise::Drum, Noise::Timber, Noise::Tin, Noise::Leaves, Noise::Soft];
/// Петли по порядку `NOISES`, моторы и то, чем вещи стукаются.
const TAPES: [&str; 13] = ["haul-scrape", "haul-drum", "haul-timber", "haul-tin", "haul-leaves", "haul-soft", "radial", "diesel", "clang", "clatter", "knock", "rustle", "fall"];
fn thud(n: Noise) -> usize {
    match n {
        Noise::Scrape | Noise::Tin => 8,
        Noise::Drum => 9,
        Noise::Timber => 10,
        Noise::Leaves => 11,
        Noise::Soft => 12,
    }
}

#[derive(Resource)]
struct Tape {
    coming: Option<tape::Coming>,
    all: Vec<Vec<Arc<[i16]>>>,
    r: Rng,
}
fn setup(mut commands: Commands) {
    commands.insert_resource(Tape { coming: Some(tape::fetch(&TAPES)), all: vec![], r: Rng::new(9) });
}
fn load(mut tape: ResMut<Tape>) {
    if let Some(all) = tape.coming.as_mut().and_then(check_ready) {
        (tape.all, tape.coming) = (all, None);
    }
}
/// На каких оборотах в секунду записана петля самолёта: во столько раз меняют `pitch`.
pub const RADIAL: f32 = 27.0;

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
        let k = match d.what {
            Hum::Haul(n) => NOISES.iter().position(|o| *o == n).unwrap_or(0),
            Hum::Radial => 6,
            Hum::Diesel => 7,
        };
        let Some(s) = tape.all.get(k).map(|t| t[0].clone()) else { continue };
        let clip = Clip { s, wall: None, room: Room::OPEN };
        commands.entity(e).insert((AudioPlayer(clips.add(clip)), PlaybackSettings { mode: PlaybackMode::Loop, volume: Volume::Linear(d.loud * volume), speed: d.pitch.max(0.05), spatial: true, spatial_scale: Some(SpatialScale::new(1.0 / d.reach)), ..default() }));
    }
    for (d, mut sink) in &mut on {
        sink.set_volume(Volume::Linear(d.loud * volume));
        sink.set_speed(d.pitch.max(0.05));
    }
    for (n, at, loud) in thuds.0.drain(..) {
        let dice = tape.r.f();
        let Some(s) = tape.all.get(thud(n)).map(|t| t[(dice * t.len() as f32) as usize % t.len()].clone()) else { continue };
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
        .add_systems(Update, (load.run_if(|t: Res<Tape>| t.coming.is_some()), (play, hold).run_if(in_state(Phase::Play))))
        .add_systems(OnExit(Phase::Play), |mut c: Commands, all: Query<Entity, Or<(With<Din>, With<Once>)>>| all.iter().for_each(|e| c.entity(e).despawn()));
}
