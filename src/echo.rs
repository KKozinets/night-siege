//! Запись, которую играет колонка, и отзвук помещения вокруг неё. Эхо считается прямо при воспроизведении:
//! один и тот же шаг в подъезде гудит, в комнате с коврами глохнет, на улице остаётся сухим.
use bevy::{
    audio::{ChannelCount, Decodable, SampleRate, Source},
    prelude::*,
};
use std::{num::NonZero, sync::Arc, time::Duration};
use world::{B, World};

/// Отсчётов в секунду у всех звуков игры.
pub const RATE: u32 = 32_000;
/// Секунд, за которые звук проходит один блок.
const TRAVEL: f32 = 1.0 / 343.0;
/// Дальше этого стен не ищем: такой отзвук уже не комната.
const REACH: f32 = 26.0;
/// Слабее этого эхо не слышно, и считать его незачем.
const FAINT: f32 = 0.1;
/// Линий задержки. Меньше восьми слышны как звон трубы.
const LINES: usize = 8;

/// Как помещение отвечает на звук.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Room {
    /// Путь звука от стены до стены, блоков.
    size: f32,
    /// За сколько секунд отзвук стихает в тысячу раз.
    pub secs: f32,
    /// Сила отзвука рядом с самим звуком.
    pub wet: f32,
}

/// Какую долю звука забирает поверхность.
fn soaks(b: B) -> f32 {
    match b {
        B::Concrete | B::Panel | B::PanelB | B::PanelT | B::Tile | B::Granite | B::Metal | B::Profile | B::Brick | B::BrickY | B::BrickW | B::Glass | B::CarBody | B::Locker | B::Stair | B::Walk | B::Asphalt | B::Paver => 0.05,
        B::Stucco | B::StuccoG | B::StuccoR | B::StuccoB | B::StuccoY | B::Clinker | B::Siding | B::Lino | B::Bath | B::Stove | B::Sink | B::Fridge => 0.09,
        B::Wood | B::WoodD | B::Floor | B::Parquet | B::Door | B::Locked | B::Boards | B::Planks | B::Log | B::Table => 0.16,
        B::Wallpaper => 0.22,
        B::Carpet | B::Cloth | B::Bed | B::Sofa | B::Snow | B::Grass | B::Dirt | B::Sand | B::Moss | B::Leaves | B::Pine | B::Hedge | B::Crop | B::Slime => 0.6,
        // Мебель, полки, ящики: рассеивают и глушат.
        _ => 0.3,
    }
}

impl Room {
    /// Улица: отзвука нет.
    pub const OPEN: Self = Room { size: 1.0, secs: 0.0, wet: 0.0 };
    /// Большой зал, в котором звучит музыка.
    pub const HALL: Self = Room { size: 11.0, secs: 2.6, wet: 0.5 };

    /// Помещение с известными свойствами: послушать образцы.
    #[cfg(test)]
    pub const fn like(size: f32, secs: f32, wet: f32) -> Self {
        Room { size, secs, wet }
    }

    /// Что вокруг точки: по шести сторонам и восьми углам смотрим, далеко ли до стены и из чего она.
    pub fn around(w: &World, at: Vec3) -> Self {
        let (mut path, mut soak) = (0.0, 0.0);
        let side = 1.0 / 3f32.sqrt();
        let corners = (0..8).map(|i| Vec3::from_array(std::array::from_fn(|k| if i >> k & 1 == 1 { side } else { -side })));
        let sides = [Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y, Vec3::Z, Vec3::NEG_Z];
        for d in corners.chain(sides) {
            // Сквозь стекло видно, но звук от него отскакивает.
            match w.ray(at.into(), d.into(), REACH, |b| !b.clear() || b == B::Glass) {
                Some((c, _, far)) => {
                    path += far;
                    soak += soaks(w.get(c));
                }
                // Ушло в небо или в открытую дверь и не вернулось.
                None => {
                    path += REACH;
                    soak += 1.0;
                }
            }
        }
        let (size, soak) = ((path / 14.0 * 1.2).clamp(1.2, 16.0), soak / 14.0);
        let secs = (0.04 * size / soak).min(3.2);
        let wet = 0.62 * (1.0 - soak).powi(4) * (secs / 0.9).min(1.0).sqrt();
        if wet < FAINT { Self::OPEN } else { Room { size, secs, wet } }
    }
}

/// Отзвук: восемь линий задержки, выход каждой расходится по всем остальным.
pub struct Hall {
    line: [Vec<f32>; LINES],
    at: [usize; LINES],
    keep: [f32; LINES],
    /// Стены гасят верха быстрее низов.
    low: [f32; LINES],
    dark: f32,
    feed: f32,
}
impl Hall {
    pub fn new(r: Room) -> Self {
        let base = (r.size * TRAVEL * 1.4).clamp(0.009, 0.045) * RATE as f32;
        let len: [usize; LINES] = [1.0, 1.127, 1.273, 1.409, 1.571, 1.733, 1.891, 2.069].map(|k| (base * k) as usize | 1);
        let keep = len.map(|n| 10f32.powf(-3.0 * n as f32 / (r.secs.max(0.05) * RATE as f32)));
        // Долгий отзвук копит больше силы: вход убавлен настолько, чтобы громкость задавал только `wet`.
        let mean = keep.iter().sum::<f32>() / LINES as f32;
        // Верха стихают примерно вдвое быстрее.
        let dark = (-20.0 * mean.log10() * 0.27).clamp(0.05, 0.5);
        Hall { line: len.map(|n| vec![0.0; n]), at: [0; LINES], keep, low: [0.0; LINES], dark, feed: r.wet * (1.0 - mean * mean).sqrt() }
    }
    /// Отзвук слева и справа.
    pub fn step(&mut self, x: f32) -> [f32; 2] {
        let mut out = [0.0; LINES];
        for i in 0..LINES {
            self.low[i] += (self.line[i][self.at[i]] * self.keep[i] - self.low[i]) * (1.0 - self.dark);
        }
        out.copy_from_slice(&self.low);
        let spread = out.iter().sum::<f32>() * 2.0 / LINES as f32;
        for i in 0..LINES {
            self.line[i][self.at[i]] = out[i] - spread + x * self.feed;
            self.at[i] = (self.at[i] + 1) % self.line[i].len();
        }
        [out[0] - out[2] + out[4] - out[6], out[1] - out[3] + out[5] - out[7]]
    }
}

/// Тот же звук из-за стены: верха не проходят, поэтому он и тише.
pub struct Wall([f32; 2], f32);
impl Wall {
    /// Проходит только то, что ниже `top` герц.
    pub fn new(top: f32) -> Self {
        Wall([0.0; 2], (std::f32::consts::TAU * top / RATE as f32).min(1.0))
    }
    pub fn step(&mut self, v: f32) -> f32 {
        self.0[0] += (v - self.0[0]) * self.1;
        self.0[1] += (self.0[0] - self.0[1]) * self.1;
        self.0[1]
    }
}

/// Звук, готовый к запуску: сама запись общая, стена и комната у каждого запуска свои.
#[derive(Asset, TypePath, Clone)]
pub struct Clip {
    pub s: Arc<[i16]>,
    /// Преграда на пути: до скольки герц она пропускает.
    pub wall: Option<f32>,
    pub room: Room,
}
impl Clip {
    /// Сколько секунд звучит вместе с отзвуком.
    pub fn secs(&self) -> f32 {
        self.s.len() as f32 / RATE as f32 + self.tail()
    }
    /// Отзвук тише −45 дБ не дослушиваем.
    fn tail(&self) -> f32 {
        if self.room.wet > 0.0 { self.room.secs * 0.75 } else { 0.0 }
    }
}
impl Decodable for Clip {
    type Decoder = Reel;
    fn decoder(&self) -> Reel {
        let hall = (self.room.wet > 0.0).then(|| Hall::new(self.room));
        Reel { end: (self.secs() * RATE as f32) as usize, wall: self.wall.map(Wall::new), clip: self.clone(), at: 0, hall }
    }
}

/// Проигрыватель `Clip`.
pub struct Reel {
    clip: Clip,
    at: usize,
    end: usize,
    wall: Option<Wall>,
    hall: Option<Hall>,
}
impl Iterator for Reel {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if self.at >= self.end {
            return None;
        }
        let mut x = self.clip.s.get(self.at).map_or(0.0, |v| *v as f32 / i16::MAX as f32);
        if let Some(w) = &mut self.wall {
            x = w.step(x);
        }
        if let Some(h) = &mut self.hall {
            // Последние сто долей секунды отзвук сводится в тишину, чтобы не щёлкнуть.
            let fade = ((self.end - self.at) as f32 / (RATE as f32 * 0.1)).min(1.0);
            let [a, b] = h.step(x);
            x += (a + b) * 0.7 * fade;
        }
        self.at += 1;
        Some(x)
    }
}
impl Source for Reel {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> ChannelCount {
        NonZero::<u16>::MIN
    }
    fn sample_rate(&self) -> SampleRate {
        const { NonZero::new(RATE).unwrap() }
    }
    fn total_duration(&self) -> Option<Duration> {
        Some(Duration::from_secs_f32(self.end as f32 / RATE as f32))
    }
}

/// Отсчёты -1..1 в шестнадцати битах.
pub fn pack(s: &[f32]) -> Arc<[i16]> {
    s.iter().map(|v| (v.clamp(-1.0, 1.0) * i16::MAX as f32) as i16).collect()
}

/// Файл wav, 16 бит: послушать то, что собрал код.
#[cfg(test)]
pub fn wav(s: &[f32], channels: u16) -> Vec<u8> {
    let (len, frame) = (s.len() as u32 * 2, channels * 2);
    let mut b = Vec::with_capacity(44 + len as usize);
    b.extend(b"RIFF");
    b.extend((36 + len).to_le_bytes());
    b.extend(b"WAVEfmt ");
    b.extend(16u32.to_le_bytes());
    b.extend(1u16.to_le_bytes());
    b.extend(channels.to_le_bytes());
    b.extend(RATE.to_le_bytes());
    b.extend((RATE * frame as u32).to_le_bytes());
    b.extend(frame.to_le_bytes());
    b.extend(16u16.to_le_bytes());
    b.extend(b"data");
    b.extend(len.to_le_bytes());
    b.extend(pack(s).iter().flat_map(|v| v.to_le_bytes()));
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Коробка изнутри 6×3×6 блоков; `lid` — есть ли потолок.
    fn boxed(wall: B, floor: B, lid: bool) -> World {
        let mut w = World::empty();
        for x in 10..18 {
            for z in 10..18 {
                w.put(x, 9, z, floor);
                if lid {
                    w.put(x, 13, z, wall);
                }
                for y in 10..13 {
                    if x == 10 || x == 17 || z == 10 || z == 17 {
                        w.put(x, y, z, wall);
                    }
                }
            }
        }
        w
    }
    const MID: Vec3 = Vec3::new(14.0, 11.5, 14.0);

    #[test]
    fn rooms_answer_and_streets_do_not() {
        let stairs = Room::around(&boxed(B::Concrete, B::Concrete, true), MID);
        let flat = Room::around(&boxed(B::Wallpaper, B::Carpet, true), MID);
        assert!(stairs.secs > flat.secs * 3.0 && stairs.wet > flat.wet * 1.5, "{stairs:?} {flat:?}");
        assert!((1.0..3.3).contains(&stairs.secs), "{stairs:?}");
        assert_eq!(Room::around(&boxed(B::Brick, B::Asphalt, false), MID), Room::OPEN);
        let mut w = World::empty();
        (0..30).for_each(|x| (0..30).for_each(|z| w.put(x, 9, z, B::Asphalt)));
        assert_eq!(Room::around(&w, MID), Room::OPEN);
    }

    /// Настоящий город: на улице сухо, под крышей слышно помещение, и помещения звучат по-разному.
    #[test]
    fn city_rooms_differ() {
        let w = citygen::City::new(3).w;
        let mut r = world::Rng::new(1);
        let (mut street, mut inside) = (vec![], vec![]);
        while street.len() < 300 || inside.len() < 300 {
            let c = [r.range(40, world::NX - 40), r.range(world::G + 1, world::G + 16), r.range(40, world::NZ - 40)];
            let (floor, here) = (w.get([c[0], c[1] - 1, c[2]]), w.get(c));
            let at = Vec3::new(c[0] as f32 + 0.5, c[1] as f32 + 1.0, c[2] as f32 + 0.5);
            if here != B::Air || !floor.solid() {
                continue;
            }
            let roof = w.ray(at.into(), [0.0, 1.0, 0.0], 5.0, |b| !b.clear()).is_some();
            if roof && (floor.floor() || floor == B::Concrete) {
                inside.push(Room::around(&w, at));
            } else if !roof && matches!(floor, B::Asphalt | B::Walk | B::Grass) {
                street.push(Room::around(&w, at));
            }
        }
        let share = |v: &[Room], f: &dyn Fn(&Room) -> bool| v.iter().filter(|r| f(r)).count() as f32 / v.len() as f32;
        let mut secs: Vec<f32> = inside.iter().map(|r| r.secs).collect();
        secs.sort_by(f32::total_cmp);
        assert!(share(&street, &|r| r.wet == 0.0) > 0.9);
        assert!(share(&inside, &|r| r.wet > 0.0) > 0.5);
        assert!(secs[285] > secs[75] + 0.3, "{secs:?}");
    }

    /// Отзвук стихает за своё время, не разгоняется и кончается без щелчка.
    #[test]
    fn echo_dies_away() {
        for size in [1.2, 2.5, 6.0, 16.0] {
            for secs in [0.3, 1.0, 3.2] {
                let clip = Clip { s: pack(&[0.9; 40]), wall: None, room: Room { size, secs, wet: 0.5 } };
                let s: Vec<f32> = clip.decoder().collect();
                let power = |a: f32, b: f32| s[(a * RATE as f32) as usize..(b * RATE as f32) as usize].iter().map(|v| v * v).sum::<f32>();
                let (early, late) = (power(0.06, 0.06 + secs * 0.1), power(secs * 0.5, secs * 0.6));
                assert!(late < early * 0.03, "{size} {secs}: {early} {late}");
                assert!(late > 0.0, "{size} {secs}");
                assert!(s.iter().all(|v| v.abs() <= 1.2) && s.last().unwrap().abs() < 1e-3, "{size} {secs}");
            }
        }
    }

    /// На улице запись идёт как есть.
    #[test]
    fn dry_is_untouched() {
        let clip = Clip { s: pack(&[0.5, -0.5, 0.25]), wall: None, room: Room::OPEN };
        let s: Vec<f32> = clip.decoder().collect();
        assert_eq!(s.len(), 3);
        assert!((s[1] + 0.5).abs() < 1e-3);
    }
}
