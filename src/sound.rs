//! Звуки партии. Каждый собирается кодом при старте: шум, удары и тоны, без чужих файлов.
use crate::{
    Phase,
    echo::{Clip, RATE, Room, Wall, pack},
    effects::{News, metal},
    hands::{Cue, Moves, tone},
    keeper,
    player::Eye,
    session::{Session, View, Walker, melee},
    settings::{Group, Settings},
    voice,
};
use bevy::{
    audio::{AddAudioSource, AudioSinkPlayback, PlaybackMode, SpatialScale, Volume},
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, futures::check_ready},
    window::AppLifecycle,
};
use sim::Item;
use std::{cell::Cell, f32::consts::TAU, sync::Arc};
use world::{B, Fx, Rng, World, cell};

/// Вариантов каждого звука. Один и тот же отсчёт подряд слышится как стук.
const TAKES: usize = 4;
/// Тише этого звук не запускаем: его всё равно закроет ветер.
const FAINT: f32 = 0.012;
/// Во сколько раз тише звук за каждой следующей стеной. Первая ещё и глушит верха.
const WALL: f32 = 0.55;
/// Во сколько раз свои шаги тише чужих: к своим человек не прислушивается.
const OWN: f32 = 0.85;
/// Выше этого через стену не проходит, герц.
const MUFFLED: f32 = 380.0;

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
    /// Хрип того, кто гонится, и рык перед ударом.
    Growl,
    Snarl,
    /// Тело повалилось.
    Fall,
    /// Шаг по железу и по воде.
    Iron,
    Splash,
    /// Свой голос: выдохся после бега.
    Pant,
    /// Живой фон: днём птицы, ночью сверчки и вой вдали, в домах скрипит и капает.
    Crow,
    Bird,
    Cricket,
    Howl,
    Creak,
    Drip,
    /// Низкий гул, когда за игроком гонятся.
    Dread,
    /// Город шумит сам: лай, посуда, лист железа, обвал, гудение проводов, сломанная ветка.
    Bark,
    Dishes,
    Clang,
    Rubble,
    Hum,
    Crack,
    /// По гравию и обломкам, по ковру.
    Gravel,
    Rug,
    /// Удар или пуля в камень, дерево и в железо.
    Knock,
    Tink,
}
const ALL: [Kind; 53] = {
    use Kind::*;
    [Step, Soft, Plank, Door, Glass, Shot, Swing, Hit, Hurt, Loot, Nail, Pound, Crash, Spotted, Engine, Drink, Bow, Reload, Click, Blast, Ignite, Pop, Trap, Alarm, Music, Siren, Crackle, Groan, Shuffle, Wind, Growl, Snarl, Fall, Iron, Splash, Pant, Crow, Bird, Cricket, Howl, Creak, Drip, Dread, Bark, Dishes, Clang, Rubble, Hum, Crack, Gravel, Rug, Knock, Tink]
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
            // Гром звучит в weather.rs, `play` его пропускает.
            Fx::Thunder => Kind::Blast,
            Fx::Dog => Kind::Bark,
            Fx::Dishes => Kind::Dishes,
            Fx::Clang => Kind::Clang,
            Fx::Rubble => Kind::Rubble,
            Fx::Hum => Kind::Hum,
            Fx::Crack => Kind::Crack,
            Fx::Creak => Kind::Creak,
            Fx::Knock | Fx::Chip => Kind::Knock,
        }
    }
    /// Громкость и расстояние в блоках, до которого звук слышно в полную силу. Дальше гаснет с квадратом.
    fn level(self) -> (f32, f32) {
        match self {
            Kind::Step | Kind::Plank | Kind::Gravel => (0.16, 3.0),
            Kind::Soft | Kind::Rug => (0.12, 3.0),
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
            Kind::Growl => (0.6, 7.0),
            Kind::Snarl => (0.75, 6.0),
            Kind::Fall => (0.6, 5.0),
            Kind::Iron => (0.15, 4.0),
            Kind::Splash => (0.2, 4.0),
            Kind::Pant => (0.16, 2.0),
            Kind::Crow => (0.30, 22.0),
            Kind::Bird => (0.14, 14.0),
            Kind::Cricket => (0.07, 12.0),
            Kind::Howl => (0.22, 30.0),
            Kind::Creak => (0.16, 7.0),
            Kind::Drip => (0.16, 6.0),
            Kind::Dread => (0.22, 1.0),
            Kind::Bark => (0.6, 16.0),
            Kind::Dishes => (0.5, 7.0),
            Kind::Clang => (0.6, 12.0),
            Kind::Rubble => (0.9, 22.0),
            Kind::Hum => (0.35, 7.0),
            Kind::Crack => (0.7, 11.0),
            Kind::Knock => (0.6, 5.0),
            Kind::Tink => (0.5, 6.0),
        }
    }
    fn secs(self) -> f32 {
        match self {
            Kind::Step | Kind::Soft | Kind::Plank | Kind::Gravel | Kind::Rug => 0.3,
            Kind::Door => 0.7,
            Kind::Glass => 0.9,
            Kind::Shot => 1.1,
            Kind::Swing => 0.25,
            Kind::Hit | Kind::Knock => 0.3,
            Kind::Tink => 0.45,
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
            Kind::Wind | Kind::Dread => 8.0,
            Kind::Growl => 0.9,
            Kind::Snarl => 0.55,
            Kind::Fall => 0.7,
            Kind::Iron => 0.4,
            Kind::Splash => 0.3,
            Kind::Pant => 0.62,
            Kind::Crow => 1.3,
            Kind::Bird => 1.0,
            Kind::Cricket => 2.4,
            Kind::Howl => 4.2,
            Kind::Creak => 1.1,
            Kind::Drip => 0.5,
            Kind::Bark => 0.55,
            Kind::Dishes => 0.9,
            Kind::Clang => 1.2,
            Kind::Rubble => 2.4,
            Kind::Hum => 1.8,
            Kind::Crack => 0.8,
        }
    }
    /// Какая ручка в настройках крутит громкость.
    fn group(self) -> Group {
        match self {
            Kind::Step | Kind::Soft | Kind::Plank | Kind::Gravel | Kind::Rug | Kind::Iron | Kind::Splash | Kind::Pant => Group::Steps,
            Kind::Pound | Kind::Crash | Kind::Spotted | Kind::Groan | Kind::Shuffle | Kind::Growl | Kind::Snarl | Kind::Fall | Kind::Howl => Group::Horde,
            Kind::Wind | Kind::Crackle | Kind::Crow | Kind::Bird | Kind::Cricket | Kind::Creak | Kind::Drip | Kind::Dread | Kind::Bark | Kind::Dishes | Kind::Clang | Kind::Rubble | Kind::Hum | Kind::Crack => Group::Air,
            _ => Group::Things,
        }
    }
    /// Сколько вариантов нужно: у петли и у приборов голос один.
    fn takes(self) -> usize {
        match self {
            Kind::Wind | Kind::Dread | Kind::Alarm | Kind::Music | Kind::Siren => 1,
            // У каждого тела свой голос.
            Kind::Groan | Kind::Growl | Kind::Snarl => TAKES * 2,
            // Сколько записано, столько и есть.
            _ => self.records().map_or(TAKES, <[_]>::len),
        }
    }
}

/// Записи шагов: `assets/steps`, собраны из настоящих, откуда и на каких условиях, написано там же.
macro_rules! steps {
    ($name:literal: $($n:literal)*) => { &[$(include_bytes!(concat!("../assets/steps/", $name, $n, ".wav"))),*] };
}
impl Kind {
    fn records(self) -> Option<&'static [&'static [u8]]> {
        Some(match self {
            // По ковру ступают той же ногой, глуше его делает `takes`.
            Kind::Step | Kind::Rug => steps!("hard": 0 1 2 3 4 5 6 7),
            Kind::Soft => steps!("grass": 0 1 2 3 4 5 6 7),
            Kind::Gravel => steps!("gravel": 0 1 2 3 4 5 6 7),
            Kind::Plank => steps!("wood": 0 1 2 3 4 5 6 7),
            Kind::Iron => steps!("metal": 0 1 2 3 4 5 6 7),
            Kind::Shuffle => steps!("drag": 0 1 2 3 4 5),
            _ => return None,
        })
    }
}
/// Отсчёты записи: восемь бит на каждый, порядок и знак как в G.711.
fn unpack(file: &[u8]) -> Vec<f32> {
    file[HEAD..]
        .iter()
        .map(|b| {
            let b = !b;
            let v = (((b & 15) as i32 * 2 + 33) << (b >> 4 & 7)) - 33;
            (if b & 128 == 0 { v } else { -v }) as f32 / 8192.0
        })
        .collect()
}
/// Заголовок этих файлов всегда одной длины.
const HEAD: usize = 58;

/// Готовый к игре звук: запись или то, что собрал код.
fn voice_of(k: Kind, take: usize) -> Vec<f32> {
    let Some(files) = k.records() else { return even(synth(k, take)) };
    let mut s = unpack(files[take]);
    if k == Kind::Rug {
        let mut wall = Wall::new(900.0);
        s.iter_mut().for_each(|v| *v = wall.step(*v) * 1.1);
    }
    s
}

/// По чему ступают.
fn ground(b: B) -> Kind {
    match b {
        B::Grass | B::Chalk | B::Dirt | B::Sand | B::Moss | B::Leaves | B::Pine | B::Hedge | B::Snow | B::Crop | B::Slime | B::Cloth | B::Remains => Kind::Soft,
        B::Gravel | B::Burnt => Kind::Gravel,
        B::Carpet | B::Mat => Kind::Rug,
        B::Wood | B::WoodD | B::Floor | B::Parquet | B::Log | B::Table | B::Planks | B::Boards | B::Prop => Kind::Plank,
        B::Metal | B::Ladder | B::Profile | B::Mail | B::Welded => Kind::Iron,
        B::Water | B::Puddle => Kind::Splash,
        _ => Kind::Step,
    }
}

/// Голос: связки и три полости рта, которые гудят каждая на своей высоте.
#[derive(Default)]
struct Throat {
    phase: f32,
    /// Чётные толчки связок слабее нечётных: отсюда хрип.
    odd: bool,
    was: f32,
    mouth: [[f32; 2]; 3],
}
impl Throat {
    /// f — высота, `shape` — полости рта, rough — хрип 0..1, air — шум дыхания.
    fn say(&mut self, f: f32, shape: [f32; 3], rough: f32, air: f32) -> f32 {
        self.phase += f / RATE as f32;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
            self.odd = !self.odd;
        }
        let p = self.phase;
        let flow = if p < 0.42 { 0.5 - 0.5 * (p / 0.42 * TAU * 0.5).cos() } else if p < 0.58 { ((p - 0.42) / 0.16 * TAU * 0.25).cos() } else { 0.0 } * if self.odd { 1.0 - rough * 0.75 } else { 1.0 };
        let push = (flow - self.was) * 9.0 + air;
        self.was = flow;
        let mut sum = 0.0;
        for ((m, f), (wide, gain)) in self.mouth.iter_mut().zip(shape).zip([(90.0, 1.0), (130.0, 0.65), (220.0, 0.35)]) {
            let r = (-TAU * 0.5 * wide / RATE as f32).exp();
            let v = push * (1.0 - r) + 2.0 * r * (TAU * f / RATE as f32).cos() * m[0] - r * r * m[1];
            *m = [v, m[0]];
            sum += v * gain;
        }
        sum
    }
}
/// Рот между двумя гласными.
fn mouth(a: [f32; 3], b: [f32; 3], k: f32) -> [f32; 3] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)
}
const AA: [f32; 3] = [720.0, 1150.0, 2450.0];
const OO: [f32; 3] = [330.0, 780.0, 2250.0];
const UH: [f32; 3] = [500.0, 1020.0, 2380.0];
const EH: [f32; 3] = [560.0, 1700.0, 2500.0];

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
    let mut sand = Noise::new((take * 100 + k as usize) as u64 + 503);
    let mut r = Rng::new((take * 100 + k as usize) as u64 + 77);
    // Чем варианты отличаются: высота, когда носок догоняет пятку, насколько второй удар слабее.
    let (tune, toe, weak) = (0.88 + r.f() * 0.24, 0.05 + r.f() * 0.035, 0.45 + r.f() * 0.35);
    // Звон осколков: два десятка нот в случайные моменты.
    let bells: Vec<(f32, f32, f32)> = (0..22).map(|_| (r.f().powi(2) * 0.45, 2300.0 + r.f() * 5200.0, 0.3 + r.f() * 0.7)).collect();
    // Рост и глотка у каждого голоса свои: высокий, низкий, сиплый.
    let (pitch, size, hoarse) = (0.72 + r.f() * 0.75, 0.86 + r.f() * 0.3, r.f());
    let (peak, slide) = (0.25 + r.f() * 0.5, r.f() * 2.0 - 1.0);
    let mut throat = Throat::default();
    let mut shake = 0.0f32;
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
                Kind::Step | Kind::Soft | Kind::Plank | Kind::Gravel | Kind::Rug | Kind::Iron | Kind::Shuffle => unreachable!("шаги записаны"),
                Kind::Door => {
                    // Скрип петель и хлопок в конце.
                    let creak = (tone(210.0 + 160.0 * p + 25.0 * (t * 60.0).sin()) * 2.0 - 1.0) * (p * 1.6).min(1.0) * (1.0 - step(0.55, 0.7, p)) * 0.28;
                    creak * (0.6 + 0.4 * (t * 95.0).sin()) + (z.below(420.0) * 3.4) * decay(t, 0.45, 22.0)
                }
                Kind::Glass => bells.iter().map(|b| (TAU * b.1 * t).sin() * decay(t, b.0, 26.0) * b.2 * 0.24).sum::<f32>() + z.band(1800.0, 9000.0) * decay(t, 0.0, 15.0) * 1.6,
                Kind::Shot => z.white() * decay(t, 0.0, 40.0) * 1.2 + z.below(900.0) * decay(t, 0.0, 7.0) * 3.2 + (TAU * 62.0 * t).sin() * decay(t, 0.0, 14.0) * 0.8,
                Kind::Swing => z.band(500.0, 900.0 + 3200.0 * p) * (p * TAU * 0.5).sin().powi(2) * 1.6,
                Kind::Hit => z.below(700.0) * decay(t, 0.0, 22.0) * 4.0 + (TAU * (110.0 - 120.0 * t) * t).sin() * decay(t, 0.0, 20.0) * 0.9 + z.band(900.0, 3000.0) * decay(t, 0.02, 30.0) * 0.9,
                Kind::Knock => z.below(900.0) * decay(t, 0.0, 34.0) * 3.4 + (TAU * (150.0 * tune - 90.0 * t) * t).sin() * decay(t, 0.0, 26.0) * 0.7 + z.band(1200.0, 5200.0) * decay(t, 0.0, 70.0) * 1.3,
                Kind::Tink => ((TAU * 1480.0 * tune * t).sin() * 0.30 + (TAU * 2390.0 * tune * t).sin() * 0.24 + (TAU * 3710.0 * tune * t).sin() * 0.14) * decay(t, 0.0, 13.0) + z.band(900.0, 6000.0) * decay(t, 0.0, 60.0) * 1.8 + z.below(500.0) * decay(t, 0.0, 40.0) * 1.6,
                Kind::Hurt => z.body(90.0, 700.0) * decay(t, 0.0, 26.0) * 0.8 + throat.say(172.0 - 62.0 * p, mouth(AA, UH, p), 0.25, z.white() * 0.25) * (p * TAU * 0.5).sin() * 0.55,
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
                    throat.say(f, mouth(AA, EH, p).map(|v| v * 1.15), 0.35 + 0.5 * p, z.white() * (0.35 + 0.5 * p)) * (p * TAU * 0.5).sin().powf(0.6)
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
                    // Протяжный стон: рот открывается и закрывается, голос ползёт и дрожит.
                    shake += (z.white() - shake) * 0.004;
                    let swell = if p < peak { p / peak } else { (1.0 - p) / (1.0 - peak) };
                    let f = (96.0 + 24.0 * swell + 22.0 * slide * p + shake * 160.0) * pitch;
                    let shape = mouth(if hoarse > 0.5 { OO } else { UH }, AA, swell * 0.8).map(|v| v * size);
                    throat.say(f, shape, 0.3 + 0.6 * hoarse, z.white() * (0.10 + 0.22 * hoarse)) * (swell * TAU * 0.25).sin().powf(1.3)
                }
                Kind::Growl => {
                    // Хрип на вдохе и выдохе.
                    shake += (z.white() - shake) * 0.01;
                    let f = (62.0 + 16.0 * (p * TAU).sin() + shake * 200.0) * pitch;
                    let gate = (p * TAU * 0.5).sin().powf(0.7) * (0.55 + 0.45 * (p * TAU * 1.5 + slide).cos().abs());
                    throat.say(f, mouth(UH, EH, p).map(|v| v * size), 0.9, z.white() * 0.42) * gate
                }
                Kind::Snarl => {
                    let f = (185.0 - 85.0 * p + 18.0 * (t * 170.0).sin()) * pitch;
                    throat.say(f, mouth(AA, EH, p).map(|v| v * size), 0.75, z.white() * 0.7) * (p * 9.0).min(1.0) * (1.0 - p).powf(0.8)
                }
                Kind::Pant => {
                    // Вдох выше и тише, выдох ниже.
                    let inn = (p / 0.42).clamp(0.0, 1.0);
                    let out = ((p - 0.48) / 0.52).clamp(0.0, 1.0);
                    let shape = if p < 0.45 { EH } else { AA };
                    throat.say(1.0, shape, 0.0, z.white() * ((inn * TAU * 0.5).sin().powi(2) * 0.6 + (out * TAU * 0.5).sin().powi(2)))
                }
                Kind::Fall => {
                    // Колени, потом всё тело, следом рука.
                    let thud = push(t, 0.0, 0.006, 22.0) * 0.5 + push(t, 0.17 + toe, 0.006, 15.0) + push(t, 0.36 + toe, 0.005, 26.0) * 0.4 * weak;
                    z.body(80.0, 620.0) * thud
                }
                Kind::Splash => {
                    // Нога входит в воду и выходит: один короткий плеск и несколько капель.
                    let drops: f32 = bells.iter().take(7).map(|b| (TAU * (b.1 * 0.13 + 500.0 * (t - b.0).max(0.0)) * t).sin() * decay(t, b.0 * 0.35 + 0.03, 70.0) * b.2 * 0.12).sum();
                    z.body(260.0 * tune, 1500.0) * (push(t, 0.0, 0.008, 34.0) + push(t, toe, 0.012, 30.0) * weak * 0.6) + drops
                }
                Kind::Crow => {
                    // Три-четыре карканья подряд.
                    let n = if weak > 0.62 { 4.0 } else { 3.0 };
                    let q = (p * n).fract();
                    let f = (560.0 - 130.0 * q) * tune;
                    let gate = (q / 0.62).min(1.0);
                    throat.say(f, [1180.0 * tune, 1750.0, 2900.0], 0.55, z.white() * 0.45) * (gate * TAU * 0.5).sin().max(0.0).powf(0.6)
                }
                Kind::Bird => {
                    // Щебет: короткие свисты, каждый едет вверх или вниз.
                    let n = 5.0;
                    let (j, q) = ((p * n) as usize, (p * n).fract());
                    let (base, up) = (bells[j].1 * 0.35 + 2700.0, bells[j].2 - 0.65);
                    let s = tone(base + up * 2600.0 * q + 260.0 * (t * 210.0).sin());
                    (TAU * s).sin() * ((q / 0.7).min(1.0) * TAU * 0.5).sin().max(0.0).powi(2) * bells[j].2
                }
                Kind::Cricket => {
                    // Стрёкот тройками.
                    let beat = (t * 2.5).fract();
                    let q = (beat * 9.0).fract();
                    let on = if beat < 3.0 / 9.0 { (q * TAU * 0.5).sin().powi(2) } else { 0.0 };
                    ((TAU * 4350.0 * tune * t).sin() + 0.3 * (TAU * 8700.0 * tune * t).sin()) * on * (p * TAU * 0.5).sin().powf(0.4)
                }
                Kind::Howl => {
                    // Вой далеко: верхов почти нет, долго тянется.
                    let bend = step(0.0, 0.28, p) - step(0.62, 1.0, p) * 0.8;
                    let f = (168.0 + 175.0 * bend + 5.0 * (t * 26.0).sin()) * (0.8 + 0.3 * tune);
                    throat.say(f, mouth(OO, UH, bend * 0.5), 0.15, z.white() * 0.05) * (p * TAU * 0.5).sin().powf(0.8)
                }
                Kind::Creak => {
                    // Доска трётся о гвоздь: частые рывки, каждый звенит деревом.
                    let rub = tone(24.0 + 46.0 * (p * TAU * (0.5 + 0.5 * weak)).sin().abs());
                    throat.say(1.0, [430.0 * tune, 980.0 * tune, 1900.0], 0.0, (-rub * 22.0).exp() * (0.6 + 0.4 * z.white())) * (p * TAU * 0.5).sin().powi(2)
                }
                Kind::Drip => {
                    let plink = |at: f32| {
                        let q = (t - at).max(0.0);
                        (TAU * (780.0 * tune + 2600.0 * q) * q).sin() * decay(t, at, 48.0)
                    };
                    plink(0.0) + 0.35 * plink(0.13) + 0.14 * plink(0.27)
                }
                Kind::Bark => {
                    // Два коротких гавка: голос срывается вниз, в начале каждого рывок воздуха.
                    let q = (p * 2.0).fract();
                    let gate = (1.0 - q / 0.6).max(0.0).powf(0.7) * (q * 40.0).min(1.0);
                    throat.say((430.0 - 210.0 * q) * tune, [820.0 * tune, 1500.0, 2700.0], 0.6, z.white() * 0.4) * gate
                }
                Kind::Dishes => {
                    // Тарелка падает, раскалывается, и осколок докатывается.
                    let ring = bells.iter().map(|b| (TAU * b.1 * 0.55 * t).sin() * (decay(t, b.0, 30.0) + 0.4 * decay(t, 0.26 + b.0, 34.0) + 0.2 * decay(t, 0.44 + b.0, 40.0)) * b.2 * 0.24).sum::<f32>();
                    ring + z.band(1200.0, 5200.0) * (decay(t, 0.0, 40.0) + 0.4 * decay(t, 0.26, 46.0)) * 1.1
                }
                Kind::Clang => {
                    // Лист железа: негармоничные тона гудят вразнобой и медленно гаснут.
                    let sheet: f32 = [(143.0, 5.0, 0.5), (331.0, 6.0, 0.45), (547.0, 8.0, 0.35), (911.0, 12.0, 0.22)].iter().map(|m| (TAU * m.0 * tune * t).sin() * decay(t, 0.0, m.1) * m.2).sum();
                    sheet * (1.0 + 0.35 * (t * 70.0).sin()) + z.body(400.0, 2400.0) * decay(t, 0.0, 28.0) * 0.9
                }
                Kind::Rubble => {
                    // Кусок стены ударяет о землю, за ним сыплется мелочь.
                    let fall = z.below(300.0) * decay(t, 0.05, 4.5) * 4.0 + (TAU * 48.0 * t).sin() * decay(t, 0.05, 7.0) * 0.7;
                    let bits = sand.body(500.0, 2400.0) * (0.5 + 0.5 * (t * 37.0 + 3.0 * (t * 11.0).sin()).sin()).powi(3) * decay(t, 0.2, 1.8) * 0.9;
                    fall + bits
                }
                Kind::Hum => {
                    // Пятьдесят герц с обертонами и редкий треск искры.
                    let hum = (TAU * 100.0 * t).sin() * 0.5 + (TAU * 200.0 * t).sin() * 0.3 + (TAU * 300.0 * t).sin() * 0.2;
                    let spark = z.band(1500.0, 7000.0) * bells.iter().map(|b| decay(t, 0.3 + b.0 * 12.0, 90.0)).sum::<f32>() * 0.8;
                    (hum * 0.5 + spark) * (p * TAU * 0.5).sin().powf(0.3)
                }
                Kind::Crack => {
                    // Ветка ломается в два приёма и шуршит, падая.
                    let snap = (z.body(500.0, 3000.0) * 0.9 + (TAU * 410.0 * tune * t).sin() * 0.4) * (decay(t, 0.0, 60.0) + decay(t, 0.09 + 0.05 * weak, 45.0));
                    snap + sand.body(1200.0, 4200.0) * step(0.2, 0.4, p) * (1.0 - step(0.6, 1.0, p)) * 0.25
                }
                Kind::Dread => {
                    // Два близких низких тона бьются друг о друга; все частоты укладываются в петлю целое число раз.
                    let hum = (TAU * 55.0 * t).sin() + 0.8 * (TAU * 58.25 * t).sin() + 0.35 * (TAU * 82.5 * t).sin() * (0.5 + 0.5 * (p * TAU * 2.0).sin()) + 0.25 * (TAU * 116.5 * t).sin();
                    hum * 0.4 + z.body(70.0, 260.0) * (0.35 + 0.2 * (p * TAU).cos())
                }
                Kind::Wind => z.below(260.0) * (0.6 + 0.4 * (p * TAU).sin()) * 3.2 + z.band(500.0, 1100.0) * (0.3 + 0.3 * (p * TAU * 2.0).cos()),
            }
        })
        .collect();
    // Петля ветра склеивается наложением концов.
    if matches!(k, Kind::Wind | Kind::Dread) {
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
/// Громкость по самому громкому месту.
fn even(mut s: Vec<f32>) -> Vec<f32> {
    let peak = s.iter().fold(1e-6f32, |a, v| a.max(v.abs()));
    s.iter_mut().for_each(|v| *v *= 0.92 / peak);
    s
}
/// Варианты одного звука. Стену и комнату к ним добавляет `Clip` при запуске.
struct Voice {
    takes: Vec<Arc<[i16]>>,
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
    /// Которая нога ступит следующей и шаг, который вот-вот прозвучит: ждать секунд, чем, громкость, скорость записи.
    left: bool,
    stride: Option<(f32, Kind, f32, f32)>,
    /// Удары тел, которые прозвучат чуть позже: партия шлёт их ровно раз в 0,9 секунды, а живые так не бьют.
    later: Vec<(f32, Kind, Vec3)>,
    /// Кто замахивается и кто жив: по разнице с прошлым кадром слышны рык и падение.
    raised: Vec<u32>,
    living: Vec<(u32, Vec3)>,
    /// Секунд до следующего звука фона, до сверчка и до вдоха.
    mood: f32,
    cricket: f32,
    pant: f32,
    /// Время последней строки журнала, которую просмотрели в поисках слов улья. `None` — партия только началась.
    heard: Option<f32>,
    /// Фраза, которую сейчас собирают в стороне, потом она же готовая, и рты, которые её скажут.
    speech: Option<(Task<Arc<[i16]>>, Vec<Line>)>,
    chorus: Option<(Arc<[i16]>, Vec<Line>)>,
}

/// Чей рот и когда произнесёт фразу.
struct Line {
    wait: f32,
    id: u32,
    gain: f32,
    speed: f32,
}
/// Звук идёт от этого тела и движется вместе с ним.
#[derive(Component)]
struct Mouth(u32);

/// Сколько ещё секунд хранить разовый звук. Без устройства вывода он не кончается сам и копился бы вечно.
#[derive(Component)]
struct Spent(f32);
impl Spent {
    fn after(c: &Clip) -> Self {
        Spent(c.secs() * 1.3 + 3.0)
    }
}
fn sweep(mut commands: Commands, time: Res<Time<Real>>, mut all: Query<(Entity, &mut Spent)>) {
    for (e, mut s) in &mut all {
        s.0 -= time.delta_secs();
        if s.0 < 0.0 {
            commands.entity(e).try_despawn();
        }
    }
}

/// Свёрнутая игра молчит: система кадров не даёт, а звук идёт сам по себе.
fn hush(mut life: MessageReader<AppLifecycle>, near: Query<&AudioSink>, far: Query<&SpatialAudioSink>) {
    for l in life.read() {
        match l {
            AppLifecycle::WillSuspend | AppLifecycle::Suspended => {
                near.iter().for_each(|s| s.pause());
                far.iter().for_each(|s| s.pause());
            }
            AppLifecycle::WillResume | AppLifecycle::Running => {
                near.iter().for_each(|s| s.play());
                far.iter().for_each(|s| s.play());
            }
            AppLifecycle::Idle => {}
        }
    }
}

/// Петля, которая звучит всегда, меняется только громкость.
#[derive(Component)]
struct Breeze(Kind);

fn setup(mut commands: Commands, mut clips: ResMut<Assets<Clip>>) {
    let all: Vec<Voice> = ALL.iter().map(|k| Voice { takes: (0..k.takes()).map(|v| pack(&voice_of(*k, v))).collect(), last: 0 }).collect();
    for k in [Kind::Wind, Kind::Dread] {
        let clip = Clip { s: all[k as usize].takes[0].clone(), wall: None, room: Room::OPEN };
        commands.spawn((Breeze(k), AudioPlayer(clips.add(clip)), PlaybackSettings { mode: PlaybackMode::Loop, volume: Volume::SILENT, ..default() }));
    }
    commands.insert_resource(Bank { all, r: Rng::new(5), groan: 3.0, paces: vec![], crackle: 0.0, trod: Vec3::INFINITY, left: false, stride: None, later: vec![], raised: vec![], living: vec![], mood: 4.0, cricket: 0.0, pant: 0.0, heard: None, speech: None, chorus: None });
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
    clips: &'a mut Assets<Clip>,
    bank: &'a mut Bank,
    set: &'a Settings,
    world: &'a World,
    eye: Vec3,
    /// Во сколько раз быстрее обычного играет следующий звук.
    speed: f32,
}
impl Ears<'_, '_, '_> {
    fn emit(&mut self, k: Kind, at: Vec3) -> bool {
        self.play(k, at, 1.0)
    }
    /// Голос тела: у одного и того же он всегда один.
    fn say(&mut self, k: Kind, at: Vec3, id: u32) -> bool {
        self.sound(k, at, 1.0, Some(id as usize))
    }
    /// Свой шаг: звучит в голове, без направления, из комнаты вокруг.
    fn tread(&mut self, k: Kind, gain: f32, speed: f32) {
        let volume = k.level().0 * gain * self.set.volume(k.group());
        if volume > 0.0 {
            let room = self.room(self.eye);
            let v = &mut self.bank.all[k as usize];
            v.last = (v.last + self.bank.r.range(1, v.takes.len() as i32) as usize) % v.takes.len();
            let clip = Clip { s: v.takes[v.last].clone(), wall: None, room };
            self.commands.spawn((Spent::after(&clip), AudioPlayer(self.clips.add(clip)), PlaybackSettings { mode: PlaybackMode::Despawn, volume: Volume::Linear(volume), speed, ..default() }));
        }
    }
    /// Слышно ли звук; `gain` — насколько он громче обычного.
    fn play(&mut self, k: Kind, at: Vec3, gain: f32) -> bool {
        self.sound(k, at, gain, None)
    }
    /// Тем же звуком, но с другой скоростью: у тяжёлого он ниже.
    fn pitched(&mut self, k: Kind, at: Vec3, gain: f32, speed: f32) -> bool {
        self.speed = speed;
        let heard = self.sound(k, at, gain, None);
        self.speed = 1.0;
        heard
    }
    /// Звук фона: преграды не считаются.
    fn free(&mut self, k: Kind, at: Vec3) {
        let v = &mut self.bank.all[k as usize];
        v.last = (v.last + self.bank.r.range(1, v.takes.len() as i32) as usize) % v.takes.len();
        let (volume, reach) = k.level();
        let volume = volume * (0.5 + self.bank.r.f() * 0.5) * self.set.volume(k.group());
        if volume > 0.0 {
            let far = PlaybackSettings { mode: PlaybackMode::Despawn, volume: Volume::Linear(volume), speed: 0.9 + self.bank.r.f() * 0.2, spatial: true, spatial_scale: Some(SpatialScale::new(1.0 / reach)), ..default() };
            // Скрип и капель живут в той же комнате, что и слушатель.
            let clip = Clip { s: v.takes[v.last].clone(), wall: None, room: Room::around(self.world, at) };
            self.commands.spawn((Spent::after(&clip), AudioPlayer(self.clips.add(clip)), far, Transform::from_translation(at)));
        }
    }
    fn sound(&mut self, k: Kind, at: Vec3, gain: f32, who: Option<usize>) -> bool {
        let d = at.distance(self.eye);
        let own = d < 2.2;
        if loud(k, d, 0) < FAINT {
            return false;
        }
        let walls = if own { 0 } else { walls(self.world, self.eye, at) };
        if loud(k, d, walls) < FAINT {
            return false;
        }
        let room = self.room(at);
        let bank = &mut *self.bank;
        let v = &mut bank.all[k as usize];
        // Любой вариант, кроме прошлого.
        let n = v.takes.len();
        if let Some(i) = who {
            v.last = i % n;
        } else if n > 1 {
            v.last = (v.last + bank.r.range(1, n as i32) as usize) % n;
        }
        let s = v.takes[v.last].clone();
        let (volume, reach) = k.level();
        let volume = volume * gain * WALL.powi((walls - 1).max(0)) * self.set.volume(k.group());
        if volume <= 0.0 {
            return false;
        }
        let clip = Clip { s, wall: (walls > 0).then_some(MUFFLED), room };
        // Свои звуки идут без направления: источник в голове игрока щёлкал бы между ушами.
        self.commands.spawn((
            Spent::after(&clip),
            AudioPlayer(self.clips.add(clip)),
            PlaybackSettings { mode: PlaybackMode::Despawn, volume: Volume::Linear(volume), speed: (0.92 + bank.r.f() * 0.16) * self.speed, spatial: !own, spatial_scale: Some(SpatialScale::new(1.0 / reach)), ..default() },
            Transform::from_translation(at),
        ));
        true
    }
    /// Комната, в которой родился звук. Удар по двери рождается внутри неё: слушаем с ближней стороны.
    fn room(&self, at: Vec3) -> Room {
        let full = !self.world.get(cell(at.into())).clear();
        Room::around(self.world, if full { at + (self.eye - at).normalize_or_zero() * 1.2 } else { at })
    }

    /// Фраза улья изо рта этого тела.
    fn speak(&mut self, s: &Arc<[i16]>, line: &Line, at: Vec3) {
        let walls = walls(self.world, self.eye, at);
        // Слова должны доходить и через стену, поэтому она глушит их мягче, чем остальные звуки.
        let volume = VOICE.0 * line.gain * WALL.sqrt().powi(walls) * self.set.volume(Group::Horde);
        if volume <= 0.0 {
            return;
        }
        let clip = Clip { s: s.clone(), wall: [None, Some(1100.0)].get(walls as usize).copied().unwrap_or(Some(600.0)), room: self.room(at) };
        self.commands.spawn((
            Mouth(line.id),
            Spent::after(&clip),
            AudioPlayer(self.clips.add(clip)),
            PlaybackSettings { mode: PlaybackMode::Despawn, volume: Volume::Linear(volume), speed: line.speed, spatial: true, spatial_scale: Some(SpatialScale::new(1.0 / VOICE.1)), ..default() },
            Transform::from_translation(at),
        ));
    }
}

/// Громкость голоса улья и расстояние, на котором он слышен в полную силу.
const VOICE: (f32, f32) = (0.9, 9.0);
/// Откуда идёт голос: рост тела до рта.
const LIPS: Vec3 = Vec3::new(0.0, 1.5, 0.0);

/// Кто скажет фразу: ближайшее живое тело, за ним вразнобой ещё двое, тише и другим голосом.
fn mouths(bodies: &[Walker], eye: Vec3) -> Vec<Line> {
    let mut near: Vec<(f32, u32)> = bodies.iter().filter(|b| !b.dead && !b.asleep && !b.hush).map(|b| (Vec3::from(b.p).distance(eye), b.id)).filter(|b| b.0 < keeper::EARSHOT + 2.0).collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    let voice = |id: u32| 0.94 + (id * 7 % 5) as f32 * 0.03;
    near.iter().zip([(0.0, 1.0), (0.16, 0.4), (0.34, 0.3)]).map(|(b, (wait, gain))| Line { wait, id: b.1, gain, speed: voice(b.1) }).collect()
}

/// Новые слова улья: строка в журнале уже есть, голос собирается в стороне и звучит с места тела.
fn listen(ears: &mut Ears, view: &View, dt: f32) {
    let last = view.me.log.last().map_or(f32::MIN, |l| l.0);
    // Старые слова из загруженной партии повторять незачем.
    let since = *ears.bank.heard.get_or_insert(last);
    if last > since {
        ears.bank.heard = Some(last);
        if let Some(text) = view.me.log.iter().rev().take_while(|l| l.0 > since).find_map(|l| keeper::words(&l.1)) {
            let (text, seed) = (text.to_string(), view.time.to_bits() as u64);
            let task = AsyncComputeTaskPool::get().spawn(async move { pack(&even(voice::speak(&text, seed))) });
            ears.bank.speech = Some((task, mouths(&view.bodies, ears.eye)));
        }
    }
    if let Some(s) = ears.bank.speech.as_mut().and_then(|s| check_ready(&mut s.0)) {
        // Пока говорят, стоны молчат: иначе слов не разобрать.
        ears.bank.groan = ears.bank.groan.max(s.len() as f32 / RATE as f32);
        ears.bank.chorus = ears.bank.speech.take().map(|(_, lines)| (s, lines));
    }
    let Some((s, mut lines)) = ears.bank.chorus.take() else { return };
    lines.iter_mut().for_each(|l| l.wait -= dt);
    for l in lines.extract_if(.., |l| l.wait <= 0.0) {
        if let Some(b) = view.body(l.id).filter(|b| !b.dead) {
            ears.speak(&s, &l, Vec3::from(b.p) + LIPS);
        }
    }
    ears.bank.chorus = (!lines.is_empty()).then_some((s, lines));
}
/// Голос не отстаёт от идущего тела и обрывается вместе с ним.
fn follow(mut commands: Commands, s: Res<Session>, mut all: Query<(Entity, &Mouth, &mut Transform)>) {
    for (e, m, mut t) in &mut all {
        match s.now().body(m.0) {
            Some(b) if !b.dead => t.translation = Vec3::from(b.p) + LIPS,
            Some(_) => commands.entity(e).try_despawn(),
            // Ушло из виду: договорит оттуда, где его слышали.
            None => {}
        }
    }
}

fn play(mut commands: Commands, s: Res<Session>, (news, hands): (Res<News>, Res<Moves>), set: Res<Settings>, mut bank: ResMut<Bank>, mut clips: ResMut<Assets<Clip>>, time: Res<Time>, eye: Single<&Transform, With<Eye>>) {
    let dt = time.delta_secs();
    let mut ears = Ears { commands: &mut commands, clips: &mut clips, bank: &mut bank, set: &set, world: s.world(), eye: eye.translation, speed: 1.0 };
    let (view, eye) = (s.now(), eye.translation);
    let me = view.people[s.me()];
    let alive = || view.bodies.iter().filter(|b| !b.dead && !b.asleep);
    // Свои руки слышно сразу, а не когда ответит сервер.
    for &(n, gain, speed) in &hands.noise {
        let k = match n {
            Cue::Swing => Kind::Swing,
            Cue::Shot => Kind::Shot,
            Cue::Click => Kind::Click,
            Cue::Rung => {
                ears.tread(Kind::Iron, gain * 0.7, speed);
                continue;
            }
        };
        ears.pitched(k, eye, gain, speed);
    }
    for &(f, q) in news.0.iter().filter(|f| f.0 != Fx::Thunder) {
        let p = Vec3::from(q);
        let own = p.distance_squared(Vec3::from(me.p)) < 0.3;
        if own && (matches!(f, Fx::Shot | Fx::Reload) || f == Fx::Swing && !hands.tossing()) {
            continue;
        }
        // Чьё оружие: того, кто на этом месте стоит, а для удара и попадания — ближнего к нему человека.
        let whose = || view.people.iter().filter(|a| a.here).min_by(|a, b| Vec3::from(a.p).distance_squared(p).total_cmp(&Vec3::from(b.p).distance_squared(p))).filter(|a| Vec3::from(a.p).distance(p) < 3.2);
        match f {
            Fx::Shot | Fx::Swing => {
                let (gain, speed) = tone(whose().and_then(|w| w.weapon), false);
                ears.pitched(Kind::of(f), p + Vec3::Y, gain, speed);
                continue;
            }
            // Тяжёлым бьют глухо, ножом коротко.
            Fx::Hit => {
                let arm = whose().and_then(|w| w.weapon).filter(|i| melee(*i));
                let (gain, speed) = arm.map_or((1.0, 1.0), |i| tone(Some(i), false));
                ears.pitched(Kind::Hit, p + Vec3::Y, gain.max(0.8), speed.sqrt());
                continue;
            }
            Fx::Knock | Fx::Chip => {
                let k = if metal(s.world().get(cell(q))) { Kind::Tink } else { Kind::Knock };
                let (gain, speed) = if f == Fx::Chip { (0.4, 1.5) } else { tone(whose().and_then(|w| w.weapon), false) };
                ears.pitched(k, p, gain, speed.sqrt());
                continue;
            }
            _ => {}
        }
        // Что именно звенит, видно по ловушке на этом месте.
        let what = view.traps.iter().find(|t| Vec3::from(t.1).distance_squared(p) < 0.01).map(|t| t.0);
        let k = match (Kind::of(f), what) {
            (Kind::Alarm, Some(Item::Boombox)) => Kind::Music,
            (Kind::Alarm, Some(Item::Siren)) => Kind::Siren,
            // Сигнализация брошенной машины: ни будильника, ни ловушки на этом месте нет.
            (Kind::Alarm, None) => Kind::Siren,
            // Качели слышно через двор, а половицу только в комнате.
            (Kind::Creak, _) => {
                ears.play(Kind::Creak, p, 2.5);
                continue;
            }
            // Выломанная дверь приходит тем же событием, что разбитое стекло.
            (Kind::Glass, _) if s.world().get(cell(q)).ajar() => Kind::Crash,
            (Kind::Nail, _) if alive().any(|b| Vec3::from(b.p).distance_squared(p) < 2.5 * 2.5) => {
                let wait = ears.bank.r.f() * 0.4;
                ears.bank.later.push((wait, Kind::Pound, p + Vec3::Y));
                continue;
            }
            (Kind::Step, _) => {
                let k = if matches!(s.world().get(cell(q)), B::Water | B::Puddle) { Kind::Splash } else { ground(s.world().get(cell([q[0], q[1] - 0.5, q[2]]))) };
                let own = p.distance_squared(Vec3::from(me.p)) < 1.0;
                // Упёрся в стену: партия считает шаги, а человек стоит.
                if own && ears.bank.trod.distance_squared(p) < 0.9 * 0.9 {
                    continue;
                }
                if own {
                    ears.bank.trod = p;
                    // Партия шлёт шаги ровно через 1,9 блока. Живой человек не метроном: ноги у него ступают чуть по-разному.
                    let (left, r) = (ears.bank.left, &mut ears.bank.r);
                    let gain = OWN * if me.running { 1.6 } else { 1.0 } * if left { 1.0 } else { 0.83 } * (0.86 + r.f() * 0.28);
                    ears.bank.stride = Some((r.f() * 0.04 + if left { 0.012 } else { 0.0 }, k, gain, if left { 1.0 } else { 1.06 } * (0.97 + r.f() * 0.06)));
                    ears.bank.left = !left;
                } else {
                    let gain = 0.8 + ears.bank.r.f() * 0.4;
                    ears.play(k, p + Vec3::Y, gain);
                }
                continue;
            }
            (k, _) => k,
        };
        ears.emit(k, p + Vec3::Y);
    }
    if let Some((wait, k, gain, speed)) = ears.bank.stride.take() {
        if wait > dt { ears.bank.stride = Some((wait - dt, k, gain, speed)) } else { ears.tread(k, gain, speed) }
    }
    // Под итогом партии тела застыли: ни стонов, ни огня. У финальной сцены свои звуки.
    if view.summary.is_some() || view.flight.is_some() {
        return;
    }
    ears.bank.later.iter_mut().for_each(|l| l.0 -= dt);
    let ripe: Vec<_> = ears.bank.later.extract_if(.., |l| l.0 <= 0.0).collect();
    for (_, k, p) in ripe {
        // Кто бьёт, слышно по голосу.
        if ears.emit(k, p) && k == Kind::Pound && ears.bank.r.chance(0.2) {
            ears.emit(Kind::Growl, p);
        }
    }
    ears.bank.crackle -= dt;
    if ears.bank.crackle < 0.0 {
        ears.bank.crackle = 0.8;
        for f in &view.fires {
            ears.emit(Kind::Crackle, Vec3::from(*f));
        }
    }
    // Тела поблизости шаркают и стонут: их слышно раньше, чем видно. Засада себя не выдаёт: о ней говорят только скрипы, которые шлёт сам улей.
    let near: Vec<_> = alive().filter(|b| !b.hush).map(|b| (b.id, Vec3::from(b.p) + Vec3::Y, b.walk, b.hunting)).filter(|b| b.1.distance_squared(eye) < 30.0 * 30.0).collect();
    let mut paces = vec![];
    for &(i, p, walk, _) in &near {
        let pace = (walk / (TAU * 0.5)) as i32;
        if ears.bank.paces.iter().any(|o| o.0 == i && o.1 != pace) {
            ears.emit(Kind::Shuffle, p - Vec3::Y);
        }
        paces.push((i, pace));
    }
    ears.bank.paces = paces;
    ears.bank.groan -= dt;
    if ears.bank.groan < 0.0 && !near.is_empty() {
        let k = ears.bank.r.range(0, near.len() as i32) as usize;
        let (id, p, _, hunting) = near[k];
        // Погоня хрипит чаще, чем стонут те, кто бродит.
        ears.bank.groan = if near.iter().any(|b| b.3) { 0.7 + ears.bank.r.f() * 1.6 } else { 2.0 + ears.bank.r.f() * 6.0 };
        ears.say(if hunting { Kind::Growl } else { Kind::Groan }, p, id);
    }
    // Рык в начале замаха.
    let raised: Vec<_> = alive().filter(|b| b.windup > 0.0).map(|b| (b.id, Vec3::from(b.p) + Vec3::Y * 1.5)).collect();
    for &(id, p) in raised.iter().filter(|b| !ears.bank.raised.contains(&b.0)).collect::<Vec<_>>() {
        ears.say(Kind::Snarl, p, id);
    }
    ears.bank.raised = raised.into_iter().map(|b| b.0).collect();
    // Был жив, теперь лежит.
    let lost: Vec<_> = ears.bank.living.iter().filter(|b| view.body(b.0).is_some_and(|b| b.dead)).map(|b| b.1).collect();
    for p in lost {
        ears.bank.later.push((0.3, Kind::Fall, p - Vec3::Y));
    }
    ears.bank.living = near.iter().map(|b| (b.0, b.1)).collect();
    // Своё дыхание после долгого бега.
    ears.bank.pant -= dt;
    if view.me.stamina < 25.0 && !view.me.down && ears.bank.pant < 0.0 {
        ears.bank.pant = 0.75 + view.me.stamina * 0.012;
        ears.emit(Kind::Pant, eye);
    }
    listen(&mut ears, view, dt);
    mood(&mut ears, view.clock, dt);
}

/// Живой фон вокруг: что слышно, зависит от часа и от крыши над головой.
fn mood(ears: &mut Ears, clock: f32, dt: f32) {
    let hour = clock.rem_euclid(24.0);
    let day = (6.0..20.5).contains(&hour);
    ears.bank.mood -= dt;
    ears.bank.cricket -= dt;
    if ears.bank.mood > 0.0 && (day || ears.bank.cricket > 0.0) {
        return;
    }
    let roof = ears.world.ray(ears.eye.into(), [0.0, 1.0, 0.0], world::NY as f32, |b| !b.clear()).is_some();
    // Звук приходит со случайной стороны.
    let mut around = |far: f32, up: f32| {
        let a = ears.bank.r.f() * TAU;
        ears.eye + Vec3::new(a.sin() * far, up, a.cos() * far)
    };
    let (near, tree, field) = (around(5.0, 0.8), around(16.0, 7.0), around(26.0, 3.0));
    if !day && ears.bank.cricket <= 0.0 {
        ears.bank.cricket = 2.2 + ears.bank.r.f() * 2.5;
        if !roof {
            ears.emit(Kind::Cricket, tree - Vec3::Y * 7.5);
        }
    }
    if ears.bank.mood <= 0.0 {
        ears.bank.mood = 6.0 + ears.bank.r.f() * 14.0;
        let odd = ears.bank.r.chance(0.5);
        let (k, at) = match (roof, day) {
            (true, _) if ears.eye.y < world::G as f32 + 1.0 || odd && !day => (Kind::Drip, near),
            (true, _) => (Kind::Creak, near),
            (false, true) => if odd { (Kind::Crow, field) } else { (Kind::Bird, tree) },
            (false, false) => (Kind::Howl, field),
        };
        // Далёкое слышно и из-за домов: стены на пути к нему не считаем.
        ears.free(k, at);
    }
}

/// Ветер звучит всегда, под крышей тише; гул нарастает, когда за игроком гонятся. Громкость меняется плавно.
fn breeze(s: Option<Res<Session>>, eye: Single<&Transform, With<Eye>>, set: Res<Settings>, time: Res<Time<Real>>, game: Res<Time<Virtual>>, mut loops: Query<(&Breeze, &mut AudioSink)>, mut now: Local<[f32; 2]>) {
    let roof = s.as_ref().is_some_and(|s| s.world().ray(eye.translation.into(), [0.0, 1.0, 0.0], world::NY as f32, |b| !b.clear()).is_some());
    // На паузе и после конца никто не гонится.
    let chase = s.as_ref().filter(|s| !game.is_paused() && s.now().summary.is_none()).map_or(0, |s| s.now().bodies.iter().filter(|b| b.hunting && !b.dead && Vec3::from(b.p).distance_squared(eye.translation) < 28.0 * 28.0).count());
    let to = [if roof { 0.4 } else { 1.0 }, (chase as f32 / 5.0).min(1.0)];
    for (b, mut sink) in &mut loops {
        let i = usize::from(b.0 == Kind::Dread);
        // Гул приходит быстро, уходит медленно.
        let pace = if i == 1 { if to[1] > now[1] { 0.8 } else { 0.25 } } else { 3.0 };
        now[i] += (to[i] - now[i]) * (1.0 - (-pace * time.delta_secs()).exp());
        sink.set_volume(Volume::Linear(now[i] * b.0.level().0 * set.volume(Group::Air)));
    }
}

/// Пока крутят громкость, звучит образец: слышно, что именно меняется.
fn sample(mut commands: Commands, mut set: ResMut<Settings>, mut clips: ResMut<Assets<Clip>>, bank: Res<Bank>) {
    if set.sample.is_none() {
        return;
    }
    let k = match set.sample.take() {
        Some(Group::Steps) => Kind::Step,
        Some(Group::Horde) => Kind::Groan,
        // Ветер и музыку и так слышно.
        Some(Group::Air | Group::Music) | None => return,
        Some(Group::All | Group::Things) => Kind::Loot,
    };
    let volume = k.level().0 * set.volume(k.group());
    let clip = Clip { s: bank.all[k as usize].takes[0].clone(), wall: None, room: Room::OPEN };
    commands.spawn((Spent::after(&clip), AudioPlayer(clips.add(clip)), PlaybackSettings { mode: PlaybackMode::Despawn, volume: Volume::Linear(volume), ..default() }));
}

fn begin(mut bank: ResMut<Bank>) {
    (bank.trod, bank.stride, bank.paces, bank.later) = (Vec3::INFINITY, None, vec![], vec![]);
    (bank.raised, bank.living, bank.mood) = (vec![], vec![], 4.0);
    (bank.heard, bank.speech, bank.chorus) = (None, None, None);
}

pub fn plugin(app: &mut App) {
    app.add_audio_source::<Clip>().add_systems(Startup, setup).add_systems(OnEnter(Phase::Play), begin).add_systems(Update, ((play.after(crate::effects::drain), follow).chain().run_if(in_state(Phase::Play)), breeze, sample, sweep)).add_systems(Last, hush);
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::audio::Decodable;
    use crate::{
        echo::wav,
        session::Stage,
    };

    /// Каждый звук слышен, не обрывается щелчком и правильно упакован.
    #[test]
    fn sounds_are_sane() {
        for k in ALL {
            for take in 0..k.takes() {
                let s = voice_of(k, take);
                assert!(s.iter().all(|v| v.is_finite()), "{k:?}");
                let peak = s.iter().fold(0.0f32, |a, v| a.max(v.abs()));
                assert!(peak > 0.05, "{k:?} тихий: {peak}");
                if !matches!(k, Kind::Wind | Kind::Dread) {
                    assert!(s.last().unwrap().abs() < peak * 0.06, "{k:?} обрывается");
                }
                let w = wav(&even(s), 1);
                assert_eq!(&w[..4], b"RIFF");
            }
        }
        assert!(ALL.iter().enumerate().all(|(i, k)| *k as usize == i));
    }

    /// Послушать ушами: SOUNDS=папка cargo test -p night-siege sounds_to_files.
    #[test]
    fn sounds_to_files() {
        let Ok(dir) = std::env::var("SOUNDS") else { return };
        for k in ALL {
            for take in 0..k.takes() {
                std::fs::write(format!("{dir}/{k:?}{take}.wav"), wav(&voice_of(k, take), 1)).expect("папка для звуков");
            }
        }
        // Один человек идёт по каждой поверхности: темп, сила и разница между шагами те же, что в партии.
        // Идёт он 3,2 блока в секунду, шаг слышен каждые 1,9 блока; бежит 5,6, шаг через 2,6.
        let (walk, run) = (1.9 / 3.2, 2.6 / 5.6);
        let mut r = Rng::new(5);
        let mut go = |k: Kind, pace: f32, gain: f32, n: usize| {
            let mut out = vec![0.0; ((n as f32 * pace + 0.4) * RATE as f32) as usize];
            let mut last = 0;
            for i in 0..n {
                last = (last + r.range(1, k.takes() as i32) as usize) % k.takes();
                let left = i % 2 == 0;
                let (s, speed) = (voice_of(k, last), if left { 1.0 } else { 1.06 } * (0.97 + r.f() * 0.06));
                let gain = gain * if left { 1.0 } else { 0.83 } * (0.86 + r.f() * 0.28) * 0.35;
                let from = ((i as f32 * pace + r.f() * 0.04 + if left { 0.012 } else { 0.0 }) * RATE as f32) as usize;
                for (j, v) in out[from..].iter_mut().enumerate().take_while(|(j, _)| (*j as f32 * speed) as usize + 1 < s.len()) {
                    let at = j as f32 * speed;
                    *v += (s[at as usize] + (s[at as usize + 1] - s[at as usize]) * at.fract()) * gain;
                }
            }
            out
        };
        for (name, k) in [("hard", Kind::Step), ("grass", Kind::Soft), ("gravel", Kind::Gravel), ("wood", Kind::Plank), ("rug", Kind::Rug), ("metal", Kind::Iron), ("water", Kind::Splash)] {
            std::fs::write(format!("{dir}/walk-{name}.wav"), wav(&go(k, walk, 1.0, 9), 1)).expect("папка для звуков");
        }
        let mut both = go(Kind::Step, walk, 1.0, 8);
        both.extend(vec![0.0; RATE as usize]);
        both.extend(go(Kind::Step, run, 1.6, 10));
        std::fs::write(format!("{dir}/walk-run.wav"), wav(&both, 1)).expect("папка для звуков");
        // Одни и те же шаги, удар в дверь и слова на улице, в квартире, на лестнице и за стеной.
        let mut walk = vec![0.0; RATE as usize * 9];
        let mut put = |at: f32, gain: f32, s: Vec<f32>| s.iter().zip(&mut walk[(at * RATE as f32) as usize..]).for_each(|(v, w)| *w += v * gain);
        (0..6).for_each(|i| put(i as f32 * 0.48, 0.35, voice_of(Kind::Step, i % 8)));
        put(3.2, 0.7, even(synth(Kind::Pound, 1)));
        put(4.6, 0.8, even(voice::speak("Он на втором этаже. Поднимаемся.", 7)));
        for (name, wall, room) in [("street", None, Room::OPEN), ("flat", None, Room::like(2.6, 0.55, 0.15)), ("stairs", None, Room::like(2.8, 1.5, 0.35)), ("wall", Some(1100.0), Room::like(2.6, 0.55, 0.15))] {
            let s: Vec<f32> = Clip { s: pack(&walk), wall, room }.decoder().collect();
            std::fs::write(format!("{dir}/scene-{name}.wav"), wav(&s, 1)).expect("папка для звуков");
        }
    }

    /// Шаг — короткое касание: через восьмую долю секунды от него ничего не остаётся. С длинным хвостом один человек
    /// звучит как толпа в ногу. Самого низа, как в ударе по двери, в нём тоже нет.
    #[test]
    fn steps_are_short_and_do_not_knock() {
        let power = |s: &[f32]| s.iter().map(|v| v * v).sum::<f32>();
        let deep = |k: Kind| {
            let (s, mut wall) = (voice_of(k, 0), Wall::new(90.0));
            power(&s.iter().map(|v| wall.step(*v)).collect::<Vec<_>>()) / power(&s)
        };
        for k in [Kind::Step, Kind::Soft, Kind::Gravel, Kind::Rug, Kind::Plank, Kind::Iron] {
            for take in 0..k.takes() {
                let s = voice_of(k, take);
                let tail = power(&s[s.len().min(RATE as usize / 8)..]) / power(&s);
                assert!(tail < 0.03, "{k:?}{take}: хвост {tail}");
            }
            assert!(deep(k) < deep(Kind::Pound) * 0.4, "{k:?}: {} {}", deep(k), deep(Kind::Pound));
        }
        // Зомби шаркает долго: с человеком не спутать.
        let s = voice_of(Kind::Shuffle, 0);
        assert!(power(&s[RATE as usize / 8..]) > power(&s) * 0.3);
    }

    /// Записи целы: нужная длина, не хрипят, и одинаковых среди них нет.
    #[test]
    fn records_are_whole() {
        for k in ALL.into_iter().filter(|k| k.records().is_some()) {
            let all: Vec<Vec<f32>> = (0..k.takes()).map(|i| voice_of(k, i)).collect();
            assert!(all.len() >= 5, "{k:?}");
            for (i, s) in all.iter().enumerate() {
                assert!((0.1..0.4).contains(&(s.len() as f32 / RATE as f32)) && s.iter().all(|v| v.abs() <= 1.0), "{k:?}{i}");
                assert!(all[..i].iter().all(|o| o.iter().zip(s).map(|(a, b)| (a - b).abs()).sum::<f32>() > 10.0), "{k:?}{i} повторяется");
            }
            for f in k.records().unwrap() {
                assert!(&f[..4] == b"RIFF" && &f[50..54] == b"data" && f[20] == 7, "{k:?}");
            }
        }
    }

    /// Говорят трое ближайших живых: первый в полный голос и сразу, дальние молчат.
    #[test]
    fn the_nearest_body_speaks() {
        let body = |id: u32, x: f32, dead: bool| Walker { id, p: [x, 0.0, 0.0], yaw: 0.0, hit: false, walk: 0.0, speed: 0.0, windup: 0.0, stun: 0.0, hunting: false, searching: false, dead, breed: sim::Breed::Plain, lame: false, asleep: false, hush: id == 6 };
        // Шестой ближе всех, но сидит в засаде.
        let all = [body(6, 2.0, false), body(0, 20.0, false), body(1, 3.0, true), body(2, 9.0, false), body(3, 80.0, false), body(4, 25.0, false), body(5, 12.0, false)];
        let lines = mouths(&all, Vec3::ZERO);
        assert_eq!(lines.iter().map(|l| l.id).collect::<Vec<_>>(), [2, 5, 0]);
        assert!(lines[0].wait == 0.0 && lines[0].gain > lines[1].gain);
        assert!(mouths(&all[4..5], Vec3::ZERO).is_empty());
    }

    /// Вся цепочка в настоящей партии: улей сказал, строка пришла в журнал, голос звучит из ближайшего тела и идёт за ним.
    #[test]
    fn the_hive_is_heard_from_a_body() {
        use bevy::state::app::StatesPlugin;
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default(), bevy::audio::AudioPlugin::default(), StatesPlugin, plugin, crate::music::plugin)).insert_state(Phase::Loading).add_message::<AppLifecycle>();
        let mut s = Session::here(sim::Setup::new(3, &sim::Rules::standard())).expect("город");
        s.stage(&Stage { body: Some(5.0), say: Some("старые слова".into()), ..default() });
        let eye = Vec3::from(s.now().people[0].p) + Vec3::Y * 1.6;
        app.insert_resource(s).insert_resource(Settings::default()).insert_resource(News::default()).init_resource::<crate::finale::Film>().init_resource::<crate::hands::Moves>();
        app.world_mut().spawn((Eye, Transform::from_translation(eye), SpatialListener::new(0.3)));
        app.update();
        app.insert_state(Phase::Play);
        fn turn(app: &mut App, until: impl Fn(&[Vec3]) -> bool) -> Vec<Vec3> {
            let mut now = vec![];
            for _ in 0..400 {
                app.update();
                now = app.world_mut().query_filtered::<&Transform, With<Mouth>>().iter(app.world()).map(|t| t.translation).collect();
                if until(&now) {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            now
        }
        // Что сказано до начала, не повторяется.
        assert!(turn(&mut app, |m| !m.is_empty()).is_empty());
        app.world_mut().resource_mut::<Session>().step(0.05, default());
        app.world_mut().resource_mut::<Session>().stage(&Stage { say: Some("Мы тебя видим.".into()), ..default() });
        let heard = turn(&mut app, |m| !m.is_empty());
        let body = |app: &App, k: usize| Vec3::from(app.world().resource::<Session>().now().bodies[k].p) + LIPS;
        assert!(heard.iter().any(|m| m.distance(body(&app, 0)) < 0.1), "{heard:?} {}", body(&app, 0));
        // Тело отошло, и голос с ним.
        app.world_mut().resource_mut::<Session>().stage(&Stage { body: Some(9.0), ..default() });
        let heard = turn(&mut app, |_| true);
        assert!(heard.iter().any(|m| m.distance(body(&app, 0)) < 0.1), "{heard:?} {}", body(&app, 0));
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
        let mut w = World::empty();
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
