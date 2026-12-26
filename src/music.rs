//! Музыка. В меню и в финальной сцене звучат готовые темы, а в партии одна бесконечная пьеса, которую код сочиняет на
//! ходу из записей живых инструментов. Часы у неё одни, а слоёв три: тишина, тревога, погоня. Опасность только прибавляет
//! и убавляет слои, поэтому переход никогда не рвёт такт.
use crate::{
    Phase,
    echo::{Hall, RATE, Room},
    player::Eye,
    session::{Session, View},
    settings::{Group, Settings},
    tape::{self, Song},
};
use bevy::{
    audio::{AddAudioSource, AudioSinkPlayback, ChannelCount, Decodable, SampleRate, Source, Volume},
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, futures::check_ready},
};
use std::{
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
/// Готовые темы записаны тише пьесы: во столько раз их прибавляют.
const READY: f32 = 1.7;

/// Накал: 0 — тишина, 1 — тревога, 2 — погоня.
const CALM: f32 = 0.0;
const ALARM: f32 = 1.0;
const CHASE: f32 = 2.0;

// ---------- Инструменты ----------

/// Записи инструментов: у каждого несколько нот, остальные получаются из ближайшей скоростью.
struct Kit {
    all: [Vec<(i32, Arc<[i16]>)>; TOOLS],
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
    /// Записи и их ноты в полутонах от ля большой октавы: 55 Гц × 2^(n/12). Порядок задаёт `tools/music/kit.py`.
    fn record(self) -> (&'static str, &'static [i32]) {
        match self {
            Tool::Bow => ("kit-bow", &[0, 3, 7, 11, 15, 19, 23, 27, 31]),
            Tool::Keys => ("kit-keys", &[24, 28, 32, 36, 40, 44]),
            Tool::Jab => ("kit-jab", &[8, 8, 12, 12, 16, 16, 20, 20, 25, 25, 30, 30]),
            Tool::Drum => ("kit-drum", &[0, 0, 0]),
            Tool::Rim => ("kit-rim", &[0, 0]),
            Tool::Horn => ("kit-horn", &[-4, 0, 3, 7]),
            Tool::Shiver => ("kit-shiver", &[43]),
        }
    }
}
impl Kit {
    fn new() -> Self {
        Kit {
            all: Tool::ALL.map(|t| {
                let (name, notes) = t.record();
                notes.iter().copied().zip(tape::takes(name)).collect()
            }),
        }
    }
    /// Запись, ближайшая к ноте. Одинаково близкие чередует `dice`.
    fn near(&self, tool: Tool, note: i32, dice: usize) -> usize {
        let all = &self.all[tool as usize];
        let best = all.iter().map(|t| (t.0 - note).abs()).min().unwrap_or(0);
        let same = || all.iter().enumerate().filter(move |t| (t.1.0 - note).abs() == best).map(|t| t.0);
        same().nth(dice % same().count().max(1)).unwrap_or(0)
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
    }
}

/// Звучащая нота.
struct Note {
    tool: Tool,
    /// Которая из записей инструмента.
    take: usize,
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
    /// В меню звучит его тема.
    menu: AtomicU32,
    /// На паузе пьеса идёт без долгих пауз.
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
        Player { kit: self.kit.clone(), wish: self.wish.clone(), r: Rng::new(self.seed), heat: 0.0, tick: 0, left: 0, chord: 0, since: 0, chased: false, rest: 0, phrase: 3, film: None, theme: None, front: 0.0, rest_theme: 0, notes: Vec::with_capacity(48), hall: Hall::new(Room::HALL), right: None }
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
    film: Option<Film>,
    /// Тема меню, насколько она вытеснила пьесу и сколько отсчётов молчать до её повтора.
    theme: Option<Song>,
    front: f32,
    rest_theme: u32,
    notes: Vec<Note>,
    hall: Hall,
    right: Option<f32>,
}

/// Музыка финальной сцены: куски вступают каждый на свой такт, хвост прошлого звучит под началом следующего.
struct Film {
    /// Секунда сцены.
    t: f64,
    left: bool,
    on: Vec<(usize, Song)>,
    /// Громкость: вступаем без щелчка.
    gain: f32,
}
impl Film {
    /// С какого такта какой кусок.
    fn plan(left: bool) -> &'static [(u32, usize)] {
        // План с оставшимися вставлен после отрыва.
        const { assert!(sim::STAY == 4 && sim::BARS == 35) };
        if left { &[(0, 0), (13, 1), (17, 2)] } else { &[(0, 0), (13, 2)] }
    }
    fn frame(&mut self) -> [f32; 2] {
        for &(bar, k) in Self::plan(self.left) {
            let since = self.t - bar as f64 * sim::BAR as f64;
            // Кусок вступает на своей доле, а если сцену застали посередине — с нужного места.
            if since >= 0.0 && self.on.iter().all(|s| s.0 != k) {
                self.on.push((k, Song::new(tape::FINALE[k], since as f32)));
            }
        }
        self.t += 1.0 / RATE as f64;
        self.gain = (self.gain + 25.0 / RATE as f32).min(1.0);
        let mut out = [0.0; 2];
        for [l, r] in self.on.iter_mut().filter_map(|s| s.1.next()) {
            out[0] += l;
            out[1] += r;
        }
        out.map(|v| v * self.gain * READY)
    }
}

impl Player {
    /// `pan` от −1 слева до 1 справа, `secs` — сколько держать, 0 — пока не отзвучит.
    fn hit(&mut self, layer: Layer, tool: Tool, note: i32, gain: f32, pan: f32, secs: f32) {
        // Неслышный слой нот не берёт: войдя, он начнёт с доли, а не с хвоста.
        if share(layer, self.heat) < 0.02 {
            return;
        }
        let take = self.kit.near(tool, note, self.r.range(0, 1 << 16) as usize);
        let pace = 2f64.powf((note - self.kit.all[tool as usize][take].0) as f64 / 12.0);
        let gain = gain * (0.9 + 0.2 * self.r.f());
        self.notes.push(Note { tool, take, layer, at: 0.0, pace, gain: [gain * (1.0 - pan * 0.6), gain * (1.0 + pan * 0.6)], hold: (secs * RATE as f32) as u32, fade: 1.0 });
    }

    /// Очередная шестнадцатая: кому вступать.
    fn beat(&mut self) {
        let at = self.tick % BAR;
        let bar = self.tick / BAR;
        self.tick = self.tick.wrapping_add(1);
        let (alarm, chase) = (self.heat > 0.4, self.heat > 1.5);
        if at == 0 {
            let long = if chase { 2 } else { 4 };
            if self.since >= long || self.since == 0 {
                self.turn(alarm);
            }
            // Запись смычка короче четырёх тактов: посередине аккорда его меняют, как это делают живые струнные.
            if self.since == 2 && self.rest == 0 {
                let c = CHORDS[self.chord];
                self.hit(Layer::Calm, Tool::Bow, c[0] + 12, 0.12, 0.25, 6.0);
                self.hit(Layer::Calm, Tool::Bow, c[1] + 12, 0.08, -0.6, 6.0);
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
        self.hit(Layer::Calm, Tool::Bow, c[0], 0.11, 0.0, 6.0);
        self.hit(Layer::Calm, Tool::Bow, c[0] + 12, 0.145, 0.25, 6.0);
        self.hit(Layer::Calm, Tool::Bow, c[1] + 12, 0.11, -0.6, 5.4);
        let top = c[2 + self.r.range(0, 2) as usize];
        self.hit(Layer::Calm, Tool::Bow, top + 12, 0.085, 0.6, 4.6);
        self.hit(Layer::Chase, Tool::Horn, c[0], 0.42, 0.0, 0.0);
    }

    /// Одинокие ноты пианино в тихих местах.
    fn keys(&mut self) {
        if self.rest == 0 && self.tick % 8 == 5 && self.r.chance(0.17) {
            let c = CHORDS[self.chord];
            let note = c[1 + self.r.range(0, 3) as usize] + 24 + if self.r.chance(0.2) { 1 } else { 0 };
            let pan = self.r.f() - 0.5;
            self.hit(Layer::Calm, Tool::Keys, note, 0.17, pan, 0.0);
        }
    }

    /// Финальная сцена. Часы у музыки свои, со сценой сверяемся, только если разошлись на полсекунды: после загрузки или обрыва.
    fn scene(&mut self) -> Option<[f32; 2]> {
        let film = f32::from_bits(self.wish.film.load(Relaxed));
        if film <= 0.0 {
            if self.film.take().is_some() {
                // Сцена кончилась: тихая музыка начинается с начала фразы.
                (self.tick, self.left, self.since, self.rest, self.phrase, self.chord, self.chased) = (0, 0, 0, 2, 3, 0, false);
            }
            return None;
        }
        let (t, left) = (film as f64 - 1.0, self.wish.left.load(Relaxed) != 0);
        if self.film.as_ref().is_none_or(|f| f.left != left || (f.t - t).abs() > 0.5) {
            self.film = Some(Film { t, left, on: vec![], gain: 0.0 });
            self.notes.clear();
        }
        self.film.as_mut().map(Film::frame)
    }

    /// Тема меню: вступает за секунду, перед партией уходит за две, повторяется после паузы.
    fn title(&mut self) -> [f32; 2] {
        let on = self.wish.menu.load(Relaxed) != 0;
        self.front = (self.front + if on { 1.0 } else { -0.5 } / RATE as f32).clamp(0.0, 1.0);
        if self.front <= 0.0 {
            (self.theme, self.rest_theme) = (None, 0);
            return [0.0; 2];
        }
        if self.rest_theme > 0 {
            self.rest_theme -= 1;
            return [0.0; 2];
        }
        match self.theme.get_or_insert_with(|| Song::new(tape::MENU, 0.0)).next() {
            Some(s) => s.map(|v| v * self.front * READY),
            None => {
                (self.theme, self.rest_theme) = (None, RATE * 5);
                [0.0; 2]
            }
        }
    }

    fn frame(&mut self) -> [f32; 2] {
        let title = self.title();
        if let Some(s) = self.scene() {
            return [s[0] + title[0], s[1] + title[1]];
        }
        // Под темой меню пьеса молчит и ждёт начала партии.
        if self.front >= 1.0 {
            (self.left, self.tick, self.since) = (0, 0, 0);
            self.notes.clear();
            return title;
        }
        if self.left == 0 {
            self.left = TICK;
            self.beat();
            self.keys();
        }
        self.left -= 1;
        // Накал растёт за секунду-полторы, остывает за десяток.
        let want = f32::from_bits(self.wish.heat.load(Relaxed));
        let pace = if want > self.heat { 1.5 } else { 0.16 } / RATE as f32;
        self.heat += (want - self.heat).clamp(-pace, pace);
        let gain = [Layer::Calm, Layer::Alarm, Layer::Chase].map(|l| share(l, self.heat));
        let mut out = [0.0; 2];
        for n in &mut self.notes {
            let s = &self.kit.all[n.tool as usize][n.take].1;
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
        self.notes.retain(|n| n.fade > 0.0 && (n.at as usize) < self.kit.all[n.tool as usize][n.take].1.len());
        let wet = self.hall.step(out[0] + out[1]);
        // Мягкий предел: на пике погони ничего не хрипит.
        std::array::from_fn(|i| ((out[i] + wet[i] * 0.5) * 0.8).tanh() * (1.0 - self.front) + title[i])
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
    concert.wish.menu.store((*phase.get() != Phase::Play) as u32, Relaxed);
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

    /// В долгой тишине музыка делает паузы, а на паузе игры играет без них.
    #[test]
    fn quiet_has_rests() {
        // Самая долгая тишина, в секундах. Вдох между аккордами паузой не считается.
        let idle = |steady| power(&perform(&[(CALM, 240.0)], steady))[40..].split(|p| *p >= 0.002).map(|q| q.len()).max().unwrap_or(0) as f32 / 4.0;
        let (free, steady) = (idle(false), idle(true));
        assert!(free > 5.0 && steady < 1.5, "{free} {steady}");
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

    /// Финал: куски вступают без провала на стыке, с середины сцена продолжается с нужного места, а после неё возвращается пьеса.
    #[test]
    fn the_finale_joins_its_parts() {
        let kit = Arc::new(Kit::new());
        let play = |left: bool, from: f32, secs: f32| {
            let wish = Arc::new(Wish::default());
            wish.left.store(left as u32, Relaxed);
            wish.film.store((from + 1.0).to_bits(), Relaxed);
            let mut p = Score { kit: kit.clone(), wish: wish.clone(), seed: 4 }.decoder();
            // Сцена идёт в ногу с музыкой: сверка раз в десятую секунды.
            let mut out = vec![];
            for k in 0..(secs * 10.0) as usize {
                wish.film.store((from + 1.0 + k as f32 * 0.1).to_bits(), Relaxed);
                out.extend(p.by_ref().take(RATE as usize / 10 * 2));
            }
            out
        };
        let join = 13.0 * sim::BAR;
        for left in [false, true] {
            let s = play(left, join - 3.0, 6.0);
            assert!(power(&s)[1..].iter().all(|p| *p > 0.004), "{left}: {:?}", power(&s));
        }
        // С сороковой секунды звучит то же, что звучало бы, начнись сцена сначала. Промотка точна до страницы файла.
        let (a, b) = (power(&play(false, 40.0, 8.0)), power(&play(false, 30.0, 18.0)[RATE as usize * 20..]));
        let near = a[2..].iter().zip(&b[2..]).map(|(a, b)| (a - b).abs()).sum::<f32>() / b[2..].iter().sum::<f32>();
        assert!(near < 0.5, "{near}");
    }

    /// В меню звучит тема, с началом партии она уходит и уступает пьесе.
    #[test]
    fn the_menu_has_its_own_theme() {
        let wish = Arc::new(Wish::default());
        wish.menu.store(1, Relaxed);
        let mut p = Score { kit: Arc::new(Kit::new()), wish: wish.clone(), seed: 4 }.decoder();
        let s: Vec<f32> = p.by_ref().take(RATE as usize * 2 * 12).collect();
        assert!(p.theme.is_some() && power(&s)[8..].iter().sum::<f32>() > 0.1);
        wish.menu.store(0, Relaxed);
        p.by_ref().take(RATE as usize * 2 * 4).for_each(drop);
        assert!(p.theme.is_none() && !p.notes.is_empty());
    }

    /// Послушать: SOUNDS=папка cargo test --release -p night-siege music_to_files.
    #[test]
    fn music_to_files() {
        let Ok(dir) = std::env::var("SOUNDS") else { return };
        let s = perform(&[(CALM, 22.0), (ALARM, 18.0), (CHASE, 22.0), (0.7, 14.0), (CALM, 14.0)], true);
        std::fs::write(format!("{dir}/music.wav"), wav(&s, 2)).expect("папка для звуков");
    }
}
