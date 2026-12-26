//! Записи, из которых сделан весь звук игры: `assets/sounds` и `assets/music`, Ogg Vorbis, 44,1 кГц. Откуда они и на каких
//! условиях, написано там же, собирают их `tools/sounds` и `tools/music`.
use crate::echo::RATE;
use lewton::inside_ogg::OggStreamReader;
use bevy::tasks::{AsyncComputeTaskPool, Task};
use std::{io::Cursor, sync::Arc};

macro_rules! shelf {
    ($($name:literal)*) => { const SHELF: &[(&str, &[u8])] = &[$(($name, include_bytes!(concat!("../assets/sounds/", $name, ".ogg")))),*]; };
}
shelf!("step" "boot" "bare" "lino" "plank" "rug" "dirt" "rustle" "gravel" "snow" "iron" "splash" "drag"
    "groan" "growl" "snarl" "wheeze" "spotted" "dying" "fall" "pant" "hurt"
    "hit" "gore" "swing" "blade" "stab" "chop" "crunch" "hew" "ring" "draw" "knock" "stone" "tink" "nail" "pound" "clatter" "crash" "splinter"
    "open" "close" "creak" "gate" "glass" "dishes" "clang" "rubble" "branch"
    "pistol" "heavy" "revolver" "shotgun" "sawnoff" "carbine" "rifle" "machine" "distant" "silencer"
    "magazine" "clack" "shell" "rack" "dry" "brass" "bow" "trap" "blast" "pop" "ignite"
    "loot" "drink" "drip" "crow" "bird" "cricket" "howl" "owl" "bark" "hum"
    "wind" "night" "gust" "fire" "rain" "roof" "alarm" "radio" "siren" "radial" "diesel" "truck" "peal" "rumble" "march" "moans"
    "haul-scrape" "haul-drum" "haul-timber" "haul-tin" "haul-leaves" "haul-soft"
    "kit-bow" "kit-keys" "kit-jab" "kit-drum" "kit-rim" "kit-horn" "kit-shiver");
/// Длины вариантов в каждом файле, в отсчётах. Между ними `GAP` тишины: при сжатии звук чуть расплывается за край.
const CUTS: &str = include_str!("../assets/sounds/cuts.txt");
const GAP: usize = 2048;

/// Все варианты звука из одного файла.
pub fn takes(name: &str) -> Vec<Arc<[i16]>> {
    let file = SHELF.iter().find(|s| s.0 == name).unwrap_or_else(|| panic!("нет записи {name}")).1;
    let cuts = CUTS.lines().filter_map(|l| l.split_once(' ')).find(|l| l.0 == name).expect("нет длин записи").1;
    let mut tape = Tape::new(file, 0);
    let mut s = vec![];
    while tape.more(&mut s) {}
    let mut at = 0;
    cuts.split(' ')
        .map(|n| {
            let n: usize = n.parse().expect("длина записи");
            let take = s[at.min(s.len())..(at + n).min(s.len())].into();
            at += n + GAP;
            take
        })
        .collect()
}

/// Записи, которые распаковываются в стороне: старт игры их не ждёт.
pub type Coming = Task<Vec<Vec<Arc<[i16]>>>>;
pub fn fetch(names: &'static [&'static str]) -> Coming {
    AsyncComputeTaskPool::get().spawn(async move { names.iter().map(|n| takes(n)).collect() })
}

/// Файл, который читают по кускам.
struct Tape(Option<OggStreamReader<Cursor<&'static [u8]>>>);
impl Tape {
    /// `from` — с какого отсчёта начать.
    fn new(file: &'static [u8], from: usize) -> Self {
        let mut r = OggStreamReader::new(Cursor::new(file)).expect("запись не читается");
        assert_eq!(r.ident_hdr.audio_sample_rate, RATE);
        // Промотка точна до страницы файла, это доли секунды.
        let ok = from == 0 || r.seek_absgp_pg(from as u64).is_ok();
        Tape(ok.then_some(r))
    }
    /// Следующий кусок в конец `out`. `false` — запись кончилась.
    fn more(&mut self, out: &mut Vec<i16>) -> bool {
        match self.0.as_mut().and_then(|r| r.read_dec_packet_itl().ok().flatten()) {
            Some(s) => {
                out.extend(s);
                true
            }
            None => {
                self.0 = None;
                false
            }
        }
    }
}

/// Готовая музыка: стерео, распаковывается на ходу, пока звучит.
pub struct Song {
    tape: Tape,
    buf: Vec<i16>,
    at: usize,
}
pub const MENU: &[u8] = include_bytes!("../assets/music/menu.ogg");
/// Финальная сцена: до двери, план с оставшимися, от двери до конца.
pub const FINALE: [&[u8]; 3] = [include_bytes!("../assets/music/finale0.ogg"), include_bytes!("../assets/music/finale1.ogg"), include_bytes!("../assets/music/finale2.ogg")];
impl Song {
    /// С какой секунды играть.
    pub fn new(file: &'static [u8], from: f32) -> Self {
        Song { tape: Tape::new(file, (from * RATE as f32) as usize), buf: vec![], at: 0 }
    }
}
impl Iterator for Song {
    type Item = [f32; 2];
    fn next(&mut self) -> Option<[f32; 2]> {
        while self.at + 1 >= self.buf.len() {
            self.buf.clear();
            self.at = 0;
            if !self.tape.more(&mut self.buf) {
                return None;
            }
        }
        let s = [self.buf[self.at], self.buf[self.at + 1]].map(|v| v as f32 / i16::MAX as f32);
        self.at += 2;
        Some(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Каждый файл распаковывается ровно до той длины, что записана в списке, и у каждого варианта есть звук.
    #[test]
    fn tapes_match_their_list() {
        std::thread::scope(|t| {
            for part in SHELF.chunks(SHELF.len().div_ceil(4)) {
                t.spawn(move || {
                    for (name, file) in part {
                        let all = takes(name);
                        let mut tape = Tape::new(file, 0);
                        let mut s = vec![];
                        while tape.more(&mut s) {}
                        let cuts: Vec<usize> = CUTS.lines().filter_map(|l| l.split_once(' ')).find(|l| l.0 == *name).unwrap().1.split(' ').map(|n| n.parse().unwrap()).collect();
                        let want = cuts.iter().sum::<usize>();
                        // Последний блок файла распаковывается целиком, поэтому в конце бывает до блока лишнего.
                        assert!([want, want + cuts.len() * GAP].iter().any(|n| (0..2048).contains(&(s.len() as i64 - *n as i64))), "{name}: {} вместо {want}", s.len());
                        for (k, (s, n)) in all.iter().zip(&cuts).enumerate() {
                            assert_eq!(s.len(), *n, "{name}{k}");
                            assert!(s.iter().any(|v| v.unsigned_abs() > 3000), "{name}{k} почти не слышно");
                        }
                    }
                });
            }
        });
        assert_eq!(SHELF.len(), CUTS.lines().count());
    }

    #[test]
    fn songs_play_from_any_second() {
        for (file, secs) in [(MENU, 134.0), (FINALE[0], 30.0), (FINALE[1], 13.0), (FINALE[2], 47.0)] {
            let left = Song::new(file, secs - 5.0).count() as f32 / RATE as f32;
            assert!((4.5..8.0).contains(&left), "{secs}: {left}");
        }
    }
}
