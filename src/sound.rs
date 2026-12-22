//! Звуки партии. Каждый собирается кодом при старте: шум, удары и тоны, без чужих файлов.
use crate::{Phase, effects::News, player::Eye, session::Session};
use bevy::{
    audio::{PlaybackMode, SpatialScale, Volume},
    prelude::*,
};
use sim::Item;
use std::f32::consts::TAU;
use world::{Fx, Rng};

const RATE: u32 = 32_000;

/// Все звуки: по одному на событие партии и свои для тел и ветра.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Step,
    Door,
    Glass,
    Shot,
    Swing,
    Hit,
    Hurt,
    Loot,
    Boards,
    Spotted,
    Engine,
    Drink,
    Bow,
    Reload,
    Click,
    Blast,
    Ignite,
    Pop,
    Trap,
    Alarm,
    /// Магнитола и сигнализация шлют то же событие, что будильник.
    Music,
    Siren,
    Crackle,
    Groan,
    Shuffle,
    Wind,
}
const ALL: [Kind; 26] = {
    use Kind::*;
    [Step, Door, Glass, Shot, Swing, Hit, Hurt, Loot, Boards, Spotted, Engine, Drink, Bow, Reload, Click, Blast, Ignite, Pop, Trap, Alarm, Music, Siren, Crackle, Groan, Shuffle, Wind]
};

impl Kind {
    fn of(f: Fx) -> Self {
        match f {
            Fx::Step => Kind::Step,
            Fx::Door => Kind::Door,
            Fx::Glass => Kind::Glass,
            Fx::Shot => Kind::Shot,
            Fx::Swing => Kind::Swing,
            Fx::Hit => Kind::Hit,
            Fx::Hurt => Kind::Hurt,
            Fx::Loot => Kind::Loot,
            Fx::Boards => Kind::Boards,
            Fx::Spotted => Kind::Spotted,
            Fx::Engine => Kind::Engine,
            Fx::Drink => Kind::Drink,
            Fx::Bow => Kind::Bow,
            Fx::Reload => Kind::Reload,
            Fx::Click => Kind::Click,
            Fx::Blast => Kind::Blast,
            Fx::Fire => Kind::Ignite,
            Fx::Pop => Kind::Pop,
            Fx::Trap => Kind::Trap,
            Fx::Alarm => Kind::Alarm,
        }
    }
    /// Громкость и расстояние в блоках, до которого звук слышно в полную силу. Дальше гаснет с квадратом.
    fn level(self) -> (f32, f32) {
        match self {
            Kind::Step => (0.35, 3.0),
            Kind::Door => (0.6, 7.0),
            Kind::Glass => (0.8, 14.0),
            Kind::Shot => (1.0, 40.0),
            Kind::Swing => (0.4, 3.0),
            Kind::Hit => (0.8, 6.0),
            Kind::Hurt => (0.8, 5.0),
            Kind::Loot => (0.45, 3.0),
            Kind::Boards => (0.8, 12.0),
            Kind::Spotted => (0.9, 18.0),
            Kind::Engine => (1.0, 25.0),
            Kind::Drink => (0.5, 3.0),
            Kind::Bow => (0.5, 4.0),
            Kind::Reload => (0.5, 4.0),
            Kind::Click => (0.45, 3.0),
            Kind::Blast => (1.0, 60.0),
            Kind::Ignite => (0.8, 10.0),
            Kind::Pop => (0.9, 25.0),
            Kind::Trap => (0.7, 7.0),
            Kind::Alarm => (0.7, 14.0),
            Kind::Music => (0.7, 18.0),
            Kind::Siren => (0.8, 16.0),
            Kind::Crackle => (0.5, 7.0),
            Kind::Groan => (0.55, 6.0),
            Kind::Shuffle => (0.3, 3.0),
            Kind::Wind => (0.16, 1.0),
        }
    }
    fn secs(self) -> f32 {
        match self {
            Kind::Step => 0.16,
            Kind::Door => 0.7,
            Kind::Glass => 0.9,
            Kind::Shot => 1.1,
            Kind::Swing => 0.25,
            Kind::Hit => 0.3,
            Kind::Hurt => 0.35,
            Kind::Loot => 0.45,
            Kind::Boards => 0.35,
            Kind::Spotted => 1.3,
            Kind::Engine => 1.4,
            Kind::Drink => 0.9,
            Kind::Bow => 0.35,
            Kind::Reload => 0.6,
            Kind::Click => 0.1,
            Kind::Blast => 2.6,
            Kind::Ignite => 1.0,
            Kind::Pop => 0.35,
            Kind::Trap => 0.4,
            Kind::Alarm | Kind::Music => 1.0,
            Kind::Siren => 3.0,
            Kind::Crackle => 1.1,
            Kind::Groan => 1.6,
            Kind::Shuffle => 0.3,
            Kind::Wind => 8.0,
        }
    }
}

/// Источник шума с двумя сглаживаниями: низкий гул и шорох без низов.
struct Noise {
    r: Rng,
    low: f32,
    mid: f32,
}
impl Noise {
    fn new(seed: u64) -> Self {
        Noise { r: Rng::new(seed), low: 0.0, mid: 0.0 }
    }
    fn white(&mut self) -> f32 {
        self.r.f() * 2.0 - 1.0
    }
    /// Шум ниже частоты f.
    fn below(&mut self, f: f32) -> f32 {
        let w = self.white();
        self.low += (w - self.low) * (TAU * f / RATE as f32).min(1.0);
        self.low
    }
    /// Шум между частотами a и b.
    fn band(&mut self, a: f32, b: f32) -> f32 {
        let l = self.below(b);
        self.mid += (l - self.mid) * (TAU * a / RATE as f32).min(1.0);
        l - self.mid
    }
}
/// Затухание от удара в момент at.
fn decay(t: f32, at: f32, k: f32) -> f32 {
    if t < at { 0.0 } else { (-(t - at) * k).exp() * ((t - at) * 900.0).min(1.0) }
}

/// Отсчёты звука, -1..1.
fn synth(k: Kind) -> Vec<f32> {
    let n = (k.secs() * RATE as f32) as usize;
    let mut z = Noise::new(k as u64 + 11);
    let mut r = Rng::new(k as u64 + 77);
    // Звон осколков: два десятка нот в случайные моменты.
    let bells: Vec<(f32, f32, f32)> = (0..22).map(|_| (r.f().powi(2) * 0.45, 2300.0 + r.f() * 5200.0, 0.3 + r.f() * 0.7)).collect();
    let mut phase = 0.0f32;
    let mut tone = |f: f32| {
        phase = (phase + f / RATE as f32).fract();
        phase
    };
    let out: Vec<f32> = (0..n)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let p = i as f32 / n as f32;
            match k {
                Kind::Step => z.band(120.0, 900.0) * decay(t, 0.0, 34.0) * 2.4 + z.below(160.0) * decay(t, 0.0, 26.0) * 2.0,
                Kind::Shuffle => z.band(300.0, 2200.0) * (p * TAU * 0.5).sin() * 1.1,
                Kind::Door => {
                    // Скрип петель и хлопок в конце.
                    let creak = (tone(210.0 + 160.0 * p + 25.0 * (t * 60.0).sin()) * 2.0 - 1.0) * (p * 1.6).min(1.0) * (1.0 - step(0.55, 0.7, p)) * 0.28;
                    creak * (0.6 + 0.4 * (t * 95.0).sin()) + (z.below(420.0) * 3.4) * decay(t, 0.45, 22.0)
                }
                Kind::Glass => bells.iter().map(|b| (TAU * b.1 * t).sin() * decay(t, b.0, 26.0) * b.2 * 0.24).sum::<f32>() + z.band(1800.0, 9000.0) * decay(t, 0.0, 15.0) * 1.6,
                Kind::Shot => z.white() * decay(t, 0.0, 40.0) * 1.2 + z.below(900.0) * decay(t, 0.0, 7.0) * 3.2 + (TAU * 62.0 * t).sin() * decay(t, 0.0, 14.0) * 0.8,
                Kind::Swing => z.band(500.0, 900.0 + 3200.0 * p) * (p * TAU * 0.5).sin().powi(2) * 1.6,
                Kind::Hit => z.below(700.0) * decay(t, 0.0, 22.0) * 4.0 + (TAU * (110.0 - 120.0 * t) * t).sin() * decay(t, 0.0, 20.0) * 0.9 + z.band(900.0, 3000.0) * decay(t, 0.02, 30.0) * 0.9,
                Kind::Hurt => z.below(500.0) * decay(t, 0.0, 16.0) * 3.0 + voice(tone(165.0 - 60.0 * p), t, 640.0) * (p * TAU * 0.5).sin() * 0.7,
                Kind::Loot => z.band(700.0, 5200.0) * (decay(t, 0.0, 26.0) + decay(t, 0.13, 20.0) * 0.8 + decay(t, 0.27, 22.0)) * 1.5,
                Kind::Boards => z.below(1300.0) * decay(t, 0.0, 26.0) * 3.4 + ((TAU * 190.0 * t).sin() + (TAU * 287.0 * t).sin() * 0.6) * decay(t, 0.0, 24.0) * 0.6,
                Kind::Spotted => {
                    // Визг: тон взлетает и срывается.
                    let f = 330.0 + 520.0 * step(0.0, 0.3, p) - 240.0 * step(0.55, 1.0, p) + 26.0 * (t * 43.0).sin();
                    (voice(tone(f), t, 1500.0) * 0.8 + z.band(900.0, 4200.0) * 1.0) * (p * TAU * 0.5).sin().powf(0.6)
                }
                Kind::Engine => {
                    let f = 21.0 + 5.0 * (t * 9.0).sin();
                    let s = tone(f);
                    ((1.0 - s).powi(5) * 1.6 - 0.25 + z.below(240.0) * 2.0) * (p * TAU * 0.5).sin().powf(0.4)
                }
                Kind::Drink => {
                    // Три глотка.
                    let g = (p * 3.0).fract();
                    (TAU * (300.0 + 260.0 * g) * t).sin() * (g * TAU * 0.5).sin().powi(3) * 0.5 + z.band(400.0, 1600.0) * (g * TAU * 0.5).sin().powi(6) * 0.8
                }
                // Тетива: низкая струна, которая быстро глохнет, и щелчок плеч.
                Kind::Bow => ((TAU * 118.0 * t).sin() + 0.5 * (TAU * 239.0 * t).sin()) * decay(t, 0.0, 17.0) * 0.8 + z.band(600.0, 3800.0) * decay(t, 0.0, 60.0) * 2.0,
                Kind::Reload => {
                    // Магазин вошёл, затвор назад, затвор вперёд.
                    let clack = decay(t, 0.0, 45.0) + decay(t, 0.28, 50.0) * 0.8 + decay(t, 0.4, 40.0) * 1.1;
                    (z.band(900.0, 6500.0) * 2.2 + (TAU * 1730.0 * t).sin() * 0.25 + (TAU * 410.0 * t).sin() * 0.4) * clack
                }
                Kind::Click => (z.band(1500.0, 7000.0) * 2.0 + (TAU * 2300.0 * t).sin() * 0.4) * decay(t, 0.0, 90.0),
                Kind::Blast => z.white() * decay(t, 0.0, 22.0) + z.below(420.0) * decay(t, 0.0, 2.6) * 5.0 + (TAU * (58.0 - 14.0 * p) * t).sin() * decay(t, 0.0, 4.0) * 1.2,
                Kind::Ignite => z.band(120.0, 1900.0) * (p * TAU * 0.5).sin().powf(0.7) * (1.0 - p) * 3.0,
                Kind::Pop => z.white() * decay(t, 0.0, 55.0) * 1.2 + z.below(1600.0) * decay(t, 0.0, 18.0) * 2.0,
                Kind::Trap => ((TAU * 1210.0 * t).sin() * 0.5 + (TAU * 1873.0 * t).sin() * 0.4 + (TAU * 2790.0 * t).sin() * 0.25) * decay(t, 0.0, 16.0) + z.band(500.0, 5000.0) * decay(t, 0.0, 40.0) * 2.0,
                Kind::Alarm => {
                    // Молоточек двадцать раз в секунду бьёт то по одной чашке, то по другой.
                    let beat = (t * 20.0).fract() / 20.0;
                    let f = if (t * 20.0) as i32 % 2 == 0 { 2093.0 } else { 2349.0 };
                    ((TAU * f * t).sin() + 0.5 * (TAU * f * 2.76 * t).sin()) * (-beat * 38.0).exp() * (1.0 - step(0.9, 1.0, p))
                }
                Kind::Music => {
                    // Такт из четырёх долей: бочка, тарелка и бас, сквозь дешёвый динамик.
                    let q = (t * 4.0).fract() / 4.0;
                    let n = (t * 4.0) as usize % 4;
                    let kick = if n.is_multiple_of(2) { (TAU * (95.0 - 160.0 * q) * q).sin() * (-q * 16.0).exp() } else { 0.0 };
                    let hat = z.band(4000.0, 12000.0) * (-((t * 8.0).fract() / 8.0) * 45.0).exp();
                    let bass = tone([98.0, 98.0, 117.0, 131.0][n]);
                    (kick + hat * 0.7 + (if bass < 0.5 { 0.22 } else { -0.22 }) * (-q * 6.0).exp()) * (1.0 - step(0.95, 1.0, p))
                }
                Kind::Siren => {
                    let s = tone(760.0 + 380.0 * (TAU * 1.6 * t).sin());
                    (if s < 0.5 { 0.5 } else { -0.5 }) * (1.0 - step(0.93, 1.0, p)) * (t * 60.0).min(1.0)
                }
                Kind::Crackle => {
                    // Ровный гул и редкие щелчки углей.
                    let snaps: f32 = bells.iter().map(|b| decay(t, b.0 * 2.2, 180.0) * b.2).sum();
                    (z.below(300.0) * 0.8 + z.white() * snaps * 0.6) * (p * TAU * 0.5).sin().powf(0.4)
                }
                Kind::Groan => {
                    let f = 78.0 + 22.0 * (p * TAU * 0.5).sin() + 5.0 * (t * 21.0).sin();
                    (voice(tone(f), t, 420.0) * 0.9 + z.band(200.0, 1100.0) * 0.6) * (p * TAU * 0.5).sin().powi(2)
                }
                Kind::Wind => z.below(260.0) * (0.6 + 0.4 * (p * TAU).sin()) * 3.2 + z.band(500.0, 1100.0) * (0.3 + 0.3 * (p * TAU * 2.0).cos()),
            }
        })
        .collect();
    // Петля ветра склеивается наложением концов.
    if k == Kind::Wind {
        let fade = RATE as usize / 2;
        let m = n - fade;
        return (0..m).map(|i| if i < fade { let a = i as f32 / fade as f32; out[i] * a + out[m + i] * (1.0 - a) } else { out[i] }).collect();
    }
    out
}
fn step(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
/// Голосовые связки: пила, приглушённая вокруг частоты рта f.
fn voice(phase: f32, t: f32, f: f32) -> f32 {
    let buzz = (1.0 - phase).powi(2) * 2.0 - 0.66;
    buzz * (0.6 + 0.4 * (TAU * f * t).sin())
}

/// Одноканальный wav, 16 бит. Громкость выравнивается по самому громкому месту.
fn wav(s: &[f32]) -> Vec<u8> {
    let peak = s.iter().fold(1e-6f32, |a, v| a.max(v.abs()));
    let len = s.len() as u32 * 2;
    let mut b = Vec::with_capacity(44 + len as usize);
    b.extend(b"RIFF");
    b.extend((36 + len).to_le_bytes());
    b.extend(b"WAVEfmt ");
    b.extend(16u32.to_le_bytes());
    b.extend(1u16.to_le_bytes());
    b.extend(1u16.to_le_bytes());
    b.extend(RATE.to_le_bytes());
    b.extend((RATE * 2).to_le_bytes());
    b.extend(2u16.to_le_bytes());
    b.extend(16u16.to_le_bytes());
    b.extend(b"data");
    b.extend(len.to_le_bytes());
    b.extend(s.iter().flat_map(|v| ((v / peak * 0.92 * i16::MAX as f32) as i16).to_le_bytes()));
    b
}

#[derive(Resource)]
struct Bank {
    all: Vec<Handle<AudioSource>>,
    r: Rng,
    /// Секунд до следующего стона поблизости.
    groan: f32,
    /// Шаги ближних тел: номер и сколько полушагов уже прозвучало.
    paces: Vec<(u32, i32)>,
    /// Секунд до следующего треска огня.
    crackle: f32,
}

#[derive(Component)]
struct Breeze;

fn setup(mut commands: Commands, mut sounds: ResMut<Assets<AudioSource>>) {
    let all: Vec<_> = ALL.iter().map(|k| sounds.add(AudioSource { bytes: wav(&synth(*k)).into() })).collect();
    commands.spawn((Breeze, AudioPlayer(all[Kind::Wind as usize].clone()), PlaybackSettings { mode: PlaybackMode::Loop, volume: Volume::Linear(Kind::Wind.level().0), ..default() }));
    commands.insert_resource(Bank { all, r: Rng::new(5), groan: 3.0, paces: vec![], crackle: 0.0 });
}

fn emit(commands: &mut Commands, bank: &mut Bank, k: Kind, at: Vec3, eye: Vec3) {
    let (volume, reach) = k.level();
    let d = at.distance(eye);
    // Тише одной сотой уже не слышно.
    if d > reach * 10.0 {
        return;
    }
    // Свои звуки идут без направления: источник в голове игрока щёлкал бы между ушами.
    let own = d < 2.2;
    commands.spawn((
        AudioPlayer(bank.all[k as usize].clone()),
        PlaybackSettings { mode: PlaybackMode::Despawn, volume: Volume::Linear(volume), speed: 0.92 + bank.r.f() * 0.16, spatial: !own, spatial_scale: Some(SpatialScale::new(1.0 / reach)), ..default() },
        Transform::from_translation(at),
    ));
}

fn play(mut commands: Commands, s: Res<Session>, news: Res<News>, mut bank: ResMut<Bank>, time: Res<Time>, eye: Single<&Transform, With<Eye>>) {
    let eye = eye.translation;
    for &(f, p) in &news.0 {
        let p = Vec3::from(p);
        // Что именно звенит, видно по ловушке на этом месте.
        let what = s.now().traps.iter().find(|t| Vec3::from(t.1).distance_squared(p) < 0.01).map(|t| t.0);
        let k = match (Kind::of(f), what) {
            (Kind::Alarm, Some(Item::Boombox)) => Kind::Music,
            (Kind::Alarm, Some(Item::Siren)) => Kind::Siren,
            (k, _) => k,
        };
        emit(&mut commands, &mut bank, k, p + Vec3::Y, eye);
    }
    bank.crackle -= time.delta_secs();
    if bank.crackle < 0.0 {
        bank.crackle = 0.8;
        for f in &s.now().fires {
            emit(&mut commands, &mut bank, Kind::Crackle, Vec3::from(f.0), eye);
        }
    }
    // Тела поблизости шаркают и стонут: их слышно раньше, чем видно.
    let near: Vec<_> = s.now().bodies.iter().filter(|b| !b.dead).map(|b| (b.id, Vec3::from(b.p) + Vec3::Y, b.walk)).filter(|b| b.1.distance_squared(eye) < 30.0 * 30.0).collect();
    let b = &mut *bank;
    let mut paces = vec![];
    for &(i, p, walk) in &near {
        let pace = (walk / (TAU * 0.5)) as i32;
        if b.paces.iter().any(|o| o.0 == i && o.1 != pace) {
            emit(&mut commands, b, Kind::Shuffle, p - Vec3::Y, eye);
        }
        paces.push((i, pace));
    }
    b.paces = paces;
    b.groan -= time.delta_secs();
    if b.groan < 0.0 && !near.is_empty() {
        b.groan = 2.0 + b.r.f() * 6.0;
        let k = b.r.range(0, near.len() as i32) as usize;
        emit(&mut commands, b, Kind::Groan, near[k].1, eye);
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, play.after(crate::effects::drain).run_if(in_state(Phase::Play)));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Каждый звук слышен, не обрывается щелчком и правильно упакован.
    #[test]
    fn sounds_are_sane() {
        for k in ALL {
            let s = synth(k);
            assert!(s.iter().all(|v| v.is_finite()), "{k:?}");
            let peak = s.iter().fold(0.0f32, |a, v| a.max(v.abs()));
            assert!(peak > 0.05, "{k:?} тихий: {peak}");
            if k != Kind::Wind {
                assert!(s.last().unwrap().abs() < peak * 0.06, "{k:?} обрывается");
            }
            let w = wav(&s);
            assert_eq!(w.len(), 44 + s.len() * 2);
            assert_eq!(&w[..4], b"RIFF");
        }
        assert!(ALL.iter().enumerate().all(|(i, k)| *k as usize == i));
    }
}
