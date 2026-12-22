//! Звуки партии. Каждый собирается кодом при старте: шум, удары и тоны, без чужих файлов.
use crate::{
    Phase,
    effects::News,
    player::Eye,
    session::Session,
    settings::{Group, Settings},
};
use bevy::{
    audio::{AudioSinkPlayback, PlaybackMode, SpatialScale, Volume},
    prelude::*,
};
use sim::Item;
use std::{cell::Cell, f32::consts::TAU};
use world::{B, Fx, Rng, World, cell};

const RATE: u32 = 32_000;

/// Вариантов каждого звука. Один и тот же отсчёт подряд слышится как стук.
const TAKES: usize = 4;
/// Тише этого звук не запускаем: его всё равно закроет ветер.
const FAINT: f32 = 0.012;
/// Во сколько раз тише звук за каждой следующей стеной. Первая ещё и глушит верха.
const WALL: f32 = 0.55;

/// Все звуки: по одному на событие партии и свои для тел и ветра.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    /// Шаг по асфальту, бетону, плитке.
    Step,
    /// По траве, земле, песку.
    Soft,
    /// По дощатому полу.
    Plank,
    Door,
    Glass,
    Shot,
    Swing,
    Hit,
    Hurt,
    Loot,
    /// Человек забивает или отрывает доску, ломает замок.
    Nail,
    /// Тело бьётся в дверь или в доски.
    Pound,
    /// Дверь не выдержала.
    Crash,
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
const ALL: [Kind; 30] = {
    use Kind::*;
    [Step, Soft, Plank, Door, Glass, Shot, Swing, Hit, Hurt, Loot, Nail, Pound, Crash, Spotted, Engine, Drink, Bow, Reload, Click, Blast, Ignite, Pop, Trap, Alarm, Music, Siren, Crackle, Groan, Shuffle, Wind]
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
            Fx::Boards => Kind::Nail,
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
            Kind::Step | Kind::Plank => (0.16, 3.0),
            Kind::Soft => (0.13, 3.0),
            Kind::Door => (0.6, 6.0),
            Kind::Glass => (0.8, 10.0),
            Kind::Shot => (1.0, 40.0),
            Kind::Swing => (0.4, 3.0),
            Kind::Hit => (0.8, 6.0),
            Kind::Hurt => (0.8, 5.0),
            Kind::Loot => (0.45, 3.0),
            Kind::Nail => (0.6, 6.0),
            Kind::Pound => (0.75, 5.0),
            Kind::Crash => (0.9, 8.0),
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
            Kind::Wind => (0.11, 1.0),
        }
    }
    fn secs(self) -> f32 {
        match self {
            Kind::Step | Kind::Soft | Kind::Plank => 0.24,
            Kind::Door => 0.7,
            Kind::Glass => 0.9,
            Kind::Shot => 1.1,
            Kind::Swing => 0.25,
            Kind::Hit => 0.3,
            Kind::Hurt => 0.35,
            Kind::Loot => 0.45,
            Kind::Nail => 0.3,
            Kind::Pound => 0.6,
            Kind::Crash => 1.0,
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
    /// Какая ручка в настройках крутит громкость.
    fn group(self) -> Group {
        match self {
            Kind::Step | Kind::Soft | Kind::Plank => Group::Steps,
            Kind::Pound | Kind::Crash | Kind::Spotted | Kind::Groan | Kind::Shuffle => Group::Horde,
            Kind::Wind | Kind::Crackle => Group::Air,
            _ => Group::Things,
        }
    }
    /// Сколько вариантов нужно: у петли и у приборов голос один.
    fn takes(self) -> usize {
        if matches!(self, Kind::Wind | Kind::Alarm | Kind::Music | Kind::Siren) { 1 } else { TAKES }
    }
}

/// По чему ступают.
fn ground(b: B) -> Kind {
    match b {
        B::Grass | B::Dirt | B::Sand | B::Moss | B::Leaves | B::Pine | B::Hedge | B::Snow | B::Crop | B::Slime | B::Cloth | B::Gravel | B::Burnt => Kind::Soft,
        B::Wood | B::WoodD | B::Floor | B::Stair | B::Log | B::Table | B::Planks | B::Boards => Kind::Plank,
        _ => Kind::Step,
    }
}

/// Источник шума с двумя сглаживаниями: низкий гул и шорох без низов.
struct Noise {
    r: Rng,
    low: f32,
    mid: f32,
    /// Каскад для `body`.
    pole: [f32; 5],
}
impl Noise {
    fn new(seed: u64) -> Self {
        Noise { r: Rng::new(seed), low: 0.0, mid: 0.0, pole: [0.0; 5] }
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
impl Noise {
    /// Шум между частотами a и b с крутыми краями. У `band` верха почти не срезаны, и глухой удар с ним шипит.
    fn body(&mut self, a: f32, b: f32) -> f32 {
        let (ka, kb) = ((TAU * a / RATE as f32).min(1.0), (TAU * b / RATE as f32).min(1.0));
        let mut v = self.white();
        for p in &mut self.pole[..3] {
            *p += (v - *p) * kb;
            v = *p;
        }
        for p in &mut self.pole[3..] {
            *p += (v - *p) * ka;
            v -= *p;
        }
        // Чем уже полоса, тем тише остаток.
        v * (RATE as f32 / (b - a)).sqrt() * 0.7
    }
}
/// Мягкий толчок: нарастает за `rise` секунд и гаснет.
fn push(t: f32, at: f32, rise: f32, k: f32) -> f32 {
    if t < at { 0.0 } else { (1.0 - (-(t - at) / rise).exp()) * (-(t - at) * k).exp() }
}
/// Затухание от удара в момент at.
fn decay(t: f32, at: f32, k: f32) -> f32 {
    if t < at { 0.0 } else { (-(t - at) * k).exp() * ((t - at) * 900.0).min(1.0) }
}

/// Отсчёты звука, -1..1. `take` — номер варианта.
fn synth(k: Kind, take: usize) -> Vec<f32> {
    let n = (k.secs() * RATE as f32) as usize;
    let mut z = Noise::new((take * 100 + k as usize) as u64 + 11);
    let mut r = Rng::new((take * 100 + k as usize) as u64 + 77);
    // Чем варианты отличаются: высота, когда носок догоняет пятку, насколько второй удар слабее.
    let (tune, toe, weak) = (0.88 + r.f() * 0.24, 0.05 + r.f() * 0.035, 0.45 + r.f() * 0.35);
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
                // Подошва: пятка, потом носок. Низов мало, иначе ходьба звучит как стук в дверь.
                Kind::Step => z.body(520.0 * tune, 2300.0 * tune) * (push(t, 0.0, 0.004, 42.0) + push(t, toe, 0.006, 36.0) * weak),
                Kind::Soft => z.body(380.0 * tune, 1300.0 * tune) * (push(t, 0.0, 0.03, 26.0) + push(t, toe, 0.02, 30.0) * weak),
                Kind::Plank => z.body(330.0 * tune, 1500.0 * tune) * (push(t, 0.0, 0.004, 40.0) + push(t, toe, 0.006, 34.0) * weak) + (TAU * 205.0 * tune * t).sin() * push(t, 0.0, 0.004, 38.0) * 0.25,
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
                Kind::Nail => (z.body(600.0, 3200.0) * 0.8 + (TAU * 640.0 * tune * t).sin() * 0.5 + (TAU * 287.0 * tune * t).sin() * 0.6) * decay(t, 0.0, 34.0),
                Kind::Pound => {
                    // Удар всем телом, вслед за ним дребезжит полотно.
                    let body = (TAU * (128.0 * tune - 60.0 * t) * t).sin() * push(t, 0.0, 0.003, 16.0) * 0.6;
                    let rattle = z.body(240.0 * tune, 1100.0 * tune) * (push(t, 0.0, 0.004, 20.0) + push(t, 0.05 + toe, 0.004, 24.0) * weak) * 0.7;
                    body + rattle
                }
                Kind::Crash => {
                    // Треск, полотно падает, сыплются щепки.
                    let snaps: f32 = bells.iter().map(|b| decay(t, b.0 * 1.4, 70.0) * b.2).sum();
                    z.body(220.0, 1900.0) * (decay(t, 0.0, 12.0) * 0.8 + snaps * 0.35 + push(t, 0.3, 0.004, 15.0) * 0.6) + (TAU * 96.0 * t).sin() * (push(t, 0.0, 0.004, 14.0) + push(t, 0.3, 0.004, 14.0)) * 0.4
                }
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
                    let f = (78.0 + 22.0 * (p * TAU * 0.5).sin() + 5.0 * (t * (17.0 + 9.0 * weak)).sin()) * tune;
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

/// Громкость по самому громкому месту.
fn even(mut s: Vec<f32>) -> Vec<f32> {
    let peak = s.iter().fold(1e-6f32, |a, v| a.max(v.abs()));
    s.iter_mut().for_each(|v| *v *= 0.92 / peak);
    s
}
/// Тот же звук из-за стены: верха не проходят, поэтому он и тише.
fn dull(s: &[f32]) -> Vec<f32> {
    let k = (TAU * 380.0 / RATE as f32).min(1.0);
    let (mut a, mut b) = (0.0, 0.0);
    s.iter()
        .map(|v| {
            a += (v - a) * k;
            b += (a - b) * k;
            b
        })
        .collect()
}

/// Одноканальный wav, 16 бит.
fn wav(s: &[f32]) -> Vec<u8> {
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
    b.extend(s.iter().flat_map(|v| ((v.clamp(-1.0, 1.0) * i16::MAX as f32) as i16).to_le_bytes()));
    b
}

/// Варианты одного звука: на открытом месте и из-за стены.
struct Voice {
    clear: Vec<Handle<AudioSource>>,
    dull: Vec<Handle<AudioSource>>,
    /// Какой вариант звучал последним.
    last: usize,
}

#[derive(Resource)]
struct Bank {
    all: Vec<Voice>,
    r: Rng,
    /// Секунд до следующего стона поблизости.
    groan: f32,
    /// Шаги ближних тел: номер и сколько полушагов уже прозвучало.
    paces: Vec<(u32, i32)>,
    /// Секунд до следующего треска огня.
    crackle: f32,
    /// Где прозвучал свой прошлый шаг.
    trod: Vec3,
    /// Удары тел, которые прозвучат чуть позже: партия шлёт их ровно раз в 0,9 секунды, а живые так не бьют.
    later: Vec<(f32, Kind, Vec3)>,
}

#[derive(Component)]
struct Breeze;

fn setup(mut commands: Commands, mut sounds: ResMut<Assets<AudioSource>>) {
    let mut add = |s: &[f32]| sounds.add(AudioSource { bytes: wav(s).into() });
    let all: Vec<Voice> = ALL
        .iter()
        .map(|k| {
            let takes: Vec<Vec<f32>> = (0..k.takes()).map(|v| even(synth(*k, v))).collect();
            Voice { clear: takes.iter().map(|s| add(s)).collect(), dull: takes.iter().map(|s| add(&dull(s))).collect(), last: 0 }
        })
        .collect();
    commands.spawn((Breeze, AudioPlayer(all[Kind::Wind as usize].clear[0].clone()), PlaybackSettings { mode: PlaybackMode::Loop, volume: Volume::SILENT, ..default() }));
    commands.insert_resource(Bank { all, r: Rng::new(5), groan: 3.0, paces: vec![], crackle: 0.0, trod: Vec3::INFINITY, later: vec![] });
}

/// Сколько стен и закрытых дверей между ушами и звуком. Больше трёх считать незачем.
fn walls(w: &World, eye: Vec3, at: Vec3) -> i32 {
    let d = at - eye;
    let far = d.length();
    let (n, inside) = (Cell::new(0), Cell::new(false));
    // Дверь или стена, по которой бьют, сама не преграда: последний блок не в счёт.
    w.ray(eye.into(), (d / far.max(1e-3)).into(), (far - 1.2).max(0.0), |b| {
        let full = !b.clear();
        if full && !inside.replace(full) {
            n.set(n.get() + 1);
        }
        inside.set(full);
        n.get() > 3
    });
    n.get()
}
/// Громкость у ушей: дальше `reach` гаснет с квадратом расстояния, каждая стена убавляет ещё.
fn loud(k: Kind, d: f32, walls: i32) -> f32 {
    let (volume, reach) = k.level();
    volume * (reach / d.max(0.01)).powi(2).min(1.0) * WALL.powi(walls)
}

/// Всё, что нужно, чтобы звук зазвучал.
struct Ears<'a, 'w, 's> {
    commands: &'a mut Commands<'w, 's>,
    bank: &'a mut Bank,
    set: &'a Settings,
    world: &'a World,
    eye: Vec3,
}
impl Ears<'_, '_, '_> {
    fn emit(&mut self, k: Kind, at: Vec3) -> bool {
        self.play(k, at, 1.0)
    }
    /// Слышно ли звук; `gain` — насколько он громче обычного.
    fn play(&mut self, k: Kind, at: Vec3, gain: f32) -> bool {
        let d = at.distance(self.eye);
        let own = d < 2.2;
        if loud(k, d, 0) < FAINT {
            return false;
        }
        let walls = if own { 0 } else { walls(self.world, self.eye, at) };
        if loud(k, d, walls) < FAINT {
            return false;
        }
        let bank = &mut *self.bank;
        let v = &mut bank.all[k as usize];
        // Любой вариант, кроме прошлого.
        let n = v.clear.len();
        if n > 1 {
            v.last = (v.last + bank.r.range(1, n as i32) as usize) % n;
        }
        let sound = if walls > 0 { &v.dull } else { &v.clear }[v.last].clone();
        let (volume, reach) = k.level();
        let volume = volume * gain * WALL.powi((walls - 1).max(0)) * self.set.volume(k.group());
        if volume <= 0.0 {
            return false;
        }
        // Свои звуки идут без направления: источник в голове игрока щёлкал бы между ушами.
        self.commands.spawn((
            AudioPlayer(sound),
            PlaybackSettings { mode: PlaybackMode::Despawn, volume: Volume::Linear(volume), speed: 0.92 + bank.r.f() * 0.16, spatial: !own, spatial_scale: Some(SpatialScale::new(1.0 / reach)), ..default() },
            Transform::from_translation(at),
        ));
        true
    }
}

fn play(mut commands: Commands, s: Res<Session>, news: Res<News>, set: Res<Settings>, mut bank: ResMut<Bank>, time: Res<Time>, eye: Single<&Transform, With<Eye>>) {
    let dt = time.delta_secs();
    let mut ears = Ears { commands: &mut commands, bank: &mut bank, set: &set, world: s.world(), eye: eye.translation };
    let (view, eye) = (s.now(), eye.translation);
    let me = view.people[s.me()];
    let alive = || view.bodies.iter().filter(|b| !b.dead);
    for &(f, q) in &news.0 {
        let p = Vec3::from(q);
        // Что именно звенит, видно по ловушке на этом месте.
        let what = view.traps.iter().find(|t| Vec3::from(t.1).distance_squared(p) < 0.01).map(|t| t.0);
        let k = match (Kind::of(f), what) {
            (Kind::Alarm, Some(Item::Boombox)) => Kind::Music,
            (Kind::Alarm, Some(Item::Siren)) => Kind::Siren,
            // Выломанная дверь приходит тем же событием, что разбитое стекло.
            (Kind::Glass, _) if s.world().get(cell(q)) == B::DoorOpen => Kind::Crash,
            (Kind::Nail, _) if alive().any(|b| Vec3::from(b.p).distance_squared(p) < 2.5 * 2.5) => {
                let wait = ears.bank.r.f() * 0.4;
                ears.bank.later.push((wait, Kind::Pound, p + Vec3::Y));
                continue;
            }
            (Kind::Step, _) => {
                let k = ground(s.world().get(cell([q[0], q[1] - 0.5, q[2]])));
                let own = p.distance_squared(Vec3::from(me.p)) < 1.0;
                // Упёрся в стену: партия считает шаги, а человек стоит.
                if own && ears.bank.trod.distance_squared(p) < 0.9 * 0.9 {
                    continue;
                }
                let gain = if own && me.running { 1.6 } else { 1.0 } * (0.8 + ears.bank.r.f() * 0.4);
                if own {
                    ears.bank.trod = p;
                }
                ears.play(k, p + Vec3::Y, gain);
                continue;
            }
            (k, _) => k,
        };
        ears.emit(k, p + Vec3::Y);
    }
    ears.bank.later.iter_mut().for_each(|l| l.0 -= dt);
    let ripe: Vec<_> = ears.bank.later.extract_if(.., |l| l.0 <= 0.0).collect();
    for (_, k, p) in ripe {
        // Кто бьёт, слышно по голосу.
        if ears.emit(k, p) && ears.bank.r.chance(0.2) {
            ears.emit(Kind::Groan, p);
        }
    }
    ears.bank.crackle -= dt;
    if ears.bank.crackle < 0.0 {
        ears.bank.crackle = 0.8;
        for f in &view.fires {
            ears.emit(Kind::Crackle, Vec3::from(*f));
        }
    }
    // Тела поблизости шаркают и стонут: их слышно раньше, чем видно.
    let near: Vec<_> = alive().map(|b| (b.id, Vec3::from(b.p) + Vec3::Y, b.walk)).filter(|b| b.1.distance_squared(eye) < 30.0 * 30.0).collect();
    let mut paces = vec![];
    for &(i, p, walk) in &near {
        let pace = (walk / (TAU * 0.5)) as i32;
        if ears.bank.paces.iter().any(|o| o.0 == i && o.1 != pace) {
            ears.emit(Kind::Shuffle, p - Vec3::Y);
        }
        paces.push((i, pace));
    }
    ears.bank.paces = paces;
    ears.bank.groan -= dt;
    if ears.bank.groan < 0.0 && !near.is_empty() {
        ears.bank.groan = 2.0 + ears.bank.r.f() * 6.0;
        let k = ears.bank.r.range(0, near.len() as i32) as usize;
        ears.emit(Kind::Groan, near[k].1);
    }
}

/// Ветер звучит всегда, под крышей тише. Громкость меняется плавно.
fn breeze(s: Option<Res<Session>>, eye: Single<&Transform, With<Eye>>, set: Res<Settings>, time: Res<Time<Real>>, mut wind: Query<&mut AudioSink, With<Breeze>>, mut now: Local<f32>) {
    let roof = s.is_some_and(|s| s.world().ray(eye.translation.into(), [0.0, 1.0, 0.0], world::NY as f32, |b| !b.clear()).is_some());
    let to = Kind::Wind.level().0 * if roof { 0.4 } else { 1.0 } * set.volume(Group::Air);
    *now += (to - *now) * (1.0 - (-3.0 * time.delta_secs()).exp());
    for mut w in &mut wind {
        w.set_volume(Volume::Linear(*now));
    }
}

/// Пока крутят громкость, звучит образец: слышно, что именно меняется.
fn sample(mut commands: Commands, mut set: ResMut<Settings>, bank: Res<Bank>) {
    if set.sample.is_none() {
        return;
    }
    let k = match set.sample.take() {
        Some(Group::Steps) => Kind::Step,
        Some(Group::Horde) => Kind::Groan,
        // Ветер и так слышно.
        Some(Group::Air) | None => return,
        Some(Group::All | Group::Things) => Kind::Loot,
    };
    let volume = k.level().0 * set.volume(k.group());
    commands.spawn((AudioPlayer(bank.all[k as usize].clear[0].clone()), PlaybackSettings { mode: PlaybackMode::Despawn, volume: Volume::Linear(volume), ..default() }));
}

fn begin(mut bank: ResMut<Bank>) {
    (bank.trod, bank.paces, bank.later) = (Vec3::INFINITY, vec![], vec![]);
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(OnEnter(Phase::Play), begin).add_systems(Update, (play.after(crate::effects::drain).run_if(in_state(Phase::Play)), breeze, sample));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Каждый звук слышен, не обрывается щелчком и правильно упакован.
    #[test]
    fn sounds_are_sane() {
        for k in ALL {
            for take in 0..k.takes() {
                let s = synth(k, take);
                assert!(s.iter().all(|v| v.is_finite()), "{k:?}");
                let peak = s.iter().fold(0.0f32, |a, v| a.max(v.abs()));
                assert!(peak > 0.05, "{k:?} тихий: {peak}");
                if k != Kind::Wind {
                    assert!(s.last().unwrap().abs() < peak * 0.06, "{k:?} обрывается");
                }
                let w = wav(&even(s));
                assert_eq!(&w[..4], b"RIFF");
            }
        }
        assert!(ALL.iter().enumerate().all(|(i, k)| *k as usize == i));
    }

    /// Доля силы звука ниже 380 Гц.
    fn low(k: Kind) -> f32 {
        let s = even(synth(k, 0));
        let power = |s: &[f32]| s.iter().map(|v| v * v).sum::<f32>();
        power(&dull(&s)) / power(&s)
    }
    /// Шаги слышны дольше всего. Они не должны быть похожи на глухие удары в дверь.
    #[test]
    fn steps_do_not_knock() {
        for k in [Kind::Step, Kind::Soft, Kind::Plank] {
            assert!(low(k) < 0.2, "{k:?}: {}", low(k));
        }
        assert!(low(Kind::Pound) > 0.4, "{}", low(Kind::Pound));
    }

    /// Удары в соседнем доме не слышны, в своём подъезде слышны.
    #[test]
    fn far_pounding_is_silent() {
        assert!(loud(Kind::Pound, 8.0, 1) > FAINT * 4.0);
        assert!(loud(Kind::Pound, 45.0, 0) < FAINT);
        assert!(loud(Kind::Pound, 30.0, 2) < FAINT);
    }

    #[test]
    fn walls_are_counted_once_each() {
        let mut w = World { b: vec![B::Air; (world::NX * world::NY * world::NZ) as usize], dirty: vec![], edits: default() };
        for y in 0..5 {
            for z in 0..9 {
                // Стена в два блока и ещё одна в один.
                [3, 4, 8].into_iter().for_each(|x| w.put(x, y, z, B::Brick));
            }
        }
        let eye = Vec3::new(1.5, 2.5, 4.5);
        assert_eq!([2.5, 6.5, 11.5].map(|x| walls(&w, eye, Vec3::new(x, 2.5, 4.5))), [0, 1, 2]);
        // По самой стене бьют: она не преграда.
        assert_eq!(walls(&w, eye, Vec3::new(3.5, 2.5, 4.5)), 0);
    }
}
