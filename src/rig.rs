//! Настройки графики под железо: какая видеокарта, сколько ядер и памяти, какой экран, и что из этого следует.
//!
//! Подбор идёт при первом запуске, пока файла настроек нет, и по кнопке. Строку, которую игрок поправил сам, он больше не трогает.
//! Название карты даёт только прикидку, поэтому первые минуты партии игра сверяет её с настоящими кадрами и, если их мало,
//! берёт набор проще. Вверх она сама не поднимает: при вертикальной синхронизации запаса по кадрам не видно.
use crate::{
    canvas::phone,
    input::Captured,
    quality::{Opt, Quality},
    ui::Press,
};
use bevy::{
    ecs::system::SystemParam,
    prelude::*,
    render::renderer::RenderAdapterInfo,
    time::Real,
    ui_widgets::Activate,
    window::{Monitor, OnMonitor, PrimaryMonitor},
};
use wgpu_types::DeviceType;

/// Что за видеокарта, по словам драйвера.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// Отдельная, со своей памятью.
    Own,
    /// Встроенная в процессор и всё, о чём драйвер не говорит.
    Shared,
    /// Видеокарты нет, рисует процессор.
    None,
}

/// Железо, на котором идёт игра.
#[derive(Clone, PartialEq, Debug)]
pub struct Rig {
    pub card: String,
    pub kind: Kind,
    pub phone: bool,
    /// Потоков процессора.
    pub threads: usize,
    /// Оперативной памяти, ГБ. Система показывает чуть меньше, чем стоит: часть занята ею самой и встроенной видеокартой.
    pub memory: f32,
    pub screen: UVec2,
}

/// Набор и чёткость картинки.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Pick {
    pub level: usize,
    /// Номер варианта у `Opt::Scale`.
    pub scale: usize,
}
const AUTO: usize = 0;
const NEAR_FULL: usize = 3;
const FULL: usize = 4;

/// Сколько миллисекунд кадр каждого набора занимает у RTX 4070 Ti SUPER на 3840×1600 в тяжёлых местах. «Ультра» замерена,
/// у остальных к замеру прошлых наборов прибавлена оценка новой дали и теней, см. docs/left/low.md.
const COST: [f32; 4] = [2.8, 4.4, 6.3, 11.0];
/// Точек на том экране, миллионов, и доля кадра, которая от их числа не зависит.
const PIXELS: f32 = 6.144;
const FIXED: f32 = 0.32;
/// Мощность той карты. Остальные меряются в процентах от неё.
const FULL_POWER: f32 = 100.0;
/// Во сколько миллисекунд должен уложиться кадр: на компьютере это 60 кадров с запасом на бой, на телефоне 30 с запасом на нагрев.
const GOAL: f32 = 12.0;
const PHONE_GOAL: f32 = 20.0;
/// С такого экрана, миллионов точек, картинка в 85% выглядит чётко. На меньших мыло заметно.
const DENSE: f32 = 5.0;
/// Мощность отдельной карты, которой нет в таблицах: рабочая, редкая или старая.
const UNKNOWN: f32 = 22.0;
/// То же у встроенной.
const UNKNOWN_SHARED: f32 = 3.0;

/// Поколение карт и мощность классов 50, 60, 70, 80 и 90. Прикидка по обзорам, точность 10–15%.
/// Поколение новее последней строки считается как последнее: слабее оно не бывает.
const NVIDIA: [(u32, [f32; 5]); 7] = [
    (9, [9.0, 12.0, 19.0, 23.0, 28.0]),
    (10, [9.0, 21.0, 30.0, 37.0, 37.0]),
    (16, [15.0, 24.0, 24.0, 24.0, 24.0]),
    (20, [15.0, 33.0, 40.0, 48.0, 48.0]),
    (30, [29.0, 41.0, 60.0, 80.0, 90.0]),
    (40, [33.0, 47.0, 75.0, 115.0, 155.0]),
    (50, [38.0, 56.0, 85.0, 125.0, 200.0]),
];
/// Radeon RX с четырьмя цифрами.
const RADEON: [(u32, [f32; 5]); 4] = [
    (5, [20.0, 32.0, 36.0, 36.0, 36.0]),
    (6, [14.0, 35.0, 48.0, 68.0, 75.0]),
    (7, [30.0, 44.0, 62.0, 74.0, 98.0]),
    (9, [30.0, 48.0, 93.0, 93.0, 93.0]),
];
/// Radeon RX 400 и 500.
const POLARIS: [f32; 5] = [4.0, 8.0, 18.0, 21.0, 23.0];
/// Карты ноутбуков с тем же названием медленнее: им дают меньше ватт.
const LAPTOP: f32 = 0.7;

fn row<const N: usize>(all: &[(u32, [f32; 5]); N], age: u32, class: u32) -> Option<f32> {
    let k = (class / 10).checked_sub(5)?;
    all.iter().rev().find(|r| r.0 <= age).and_then(|r| r.1.get(k as usize)).copied()
}

/// Мощность по названию. None — названия нет в таблицах.
fn power(card: &str) -> Option<f32> {
    let name = card.to_lowercase().replace("(tm)", " ").replace("(r)", " ");
    let words: Vec<&str> = name.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let has = |w: &str| words.contains(&w);
    // Номер модели и буквы, которые к нему приписаны: 1050Ti, 6800M, 7600S. Память (6GB) номером не считается.
    let models = || {
        words.iter().filter_map(|w| {
            let n = w.len() - w.trim_start_matches(|c: char| c.is_ascii_digit()).len();
            let tail = &w[n..];
            (n >= 3 && tail != "gb").then(|| Some((w[..n].parse::<u32>().ok()?, tail)))?
        })
    };
    let (number, tail) = models().next().unwrap_or((0, ""));
    let mobile = if has("laptop") || has("mobile") || has("q") || matches!(tail, "m" | "s" | "xm") { LAPTOP } else { 1.0 };
    let is = |w: &str| has(w) || tail == w;
    if has("geforce") || has("gtx") || has("rtx") {
        // У рабочих карт (RTX A2000, RTX 4000 Ada) цифры значат другое.
        if !has("geforce") && number % 100 == 0 {
            return None;
        }
        // MX450, GT 1030, 940MX и всё, что старше девятисотых.
        if number / 100 < 9 || number % 100 < 50 {
            return Some(5.0);
        }
        return row(&NVIDIA, number / 100, number % 100).map(|p| p * if is("ti") { 1.2 } else { 1.0 } * if is("super") { 1.1 } else { 1.0 } * mobile);
    }
    if has("radeon") {
        if has("vega") {
            return Some(if has("rx") && (has("56") || has("64")) { 30.0 } else { 3.0 });
        }
        if !has("rx") {
            // Встроенные: 780M, 890M, 8060S.
            return match (number, tail) {
                (8050..=8060, "s") => Some(35.0),
                (880..=890, "m") => Some(11.0),
                (780, "m") => Some(9.0),
                (680, "m") => Some(8.0),
                (_, "m") => Some(5.0),
                (0, _) => Some(4.0),
                _ => None,
            };
        }
        let extra = if is("xtx") { 1.25 } else if is("xt") { 1.12 } else { 1.0 };
        return match number {
            400..=599 => POLARIS.get((number % 100 / 10).saturating_sub(5) as usize).copied().map(|p| p * mobile),
            // С 9000-х класс стоит в конце, как у NVIDIA.
            9000.. => row(&RADEON, number / 1000, number % 100).map(|p| p * extra * mobile),
            1000.. => row(&RADEON, number / 1000, (number % 1000 / 10).max(50)).map(|p| p * extra * mobile),
            _ => None,
        };
    }
    if has("intel") {
        let arc = words.iter().find_map(|w| {
            let (series, n) = (w.chars().next()?, w.get(1..4)?.parse::<u32>().ok()?);
            matches!(series, 'a'..='e').then_some((series, n, w.ends_with('m')))
        });
        return Some(match arc {
            Some((_, _, true)) => 10.0,
            Some(('a', 700.., _)) => 38.0,
            Some(('a', 500.., _)) => 30.0,
            Some(('a', ..)) => 12.0,
            Some((_, 500.., _)) => 45.0,
            Some(_) => 20.0,
            None if has("arc") => 8.0,
            None if has("iris") => 5.0,
            None => 1.5,
        });
    }
    if has("adreno") {
        // У ноутбуков на Snapdragon номер после буквы: X1-85.
        return Some(match number {
            840..=899 => 14.0,
            830..=839 => 12.0,
            740..=829 => 8.0,
            0 => 8.0,
            _ => 3.0,
        });
    }
    None
}

impl Rig {
    fn power(&self) -> f32 {
        power(&self.card).unwrap_or(if self.kind == Kind::Own { UNKNOWN } else { UNKNOWN_SHARED })
    }
    /// Самый тяжёлый набор, который потянут процессор и память. Процессор готовит кадр и город вокруг, а память держит дальний город.
    fn most(&self) -> usize {
        let by_threads = match self.threads {
            0..5 => 1,
            5..8 => 2,
            _ => 3,
        };
        let by_memory = match self.memory {
            m if m < 7.0 => 0,
            m if m < 11.0 => 1,
            m if m < 14.0 => 2,
            _ => 3,
        };
        // На телефоне выше «Среднего» нечему работать: лучей, объёмного неба и подробных моделей там нет.
        by_threads.min(by_memory).min(if self.phone { 1 } else { 3 })
    }
    /// Миллисекунд на кадр в тяжёлом месте.
    fn cost(&self, p: Pick) -> f32 {
        let part = if self.phone { crate::canvas::first(true) } else { [1.0, 0.5, 0.7, 0.85, 1.0][p.scale] };
        let to = crate::canvas::size(self.screen, part, self.phone).as_vec2();
        COST[p.level] * (FIXED + (1.0 - FIXED) * to.x * to.y / 1e6 / PIXELS) * FULL_POWER / self.power()
    }
    /// Лучшее из того, что эта машина рисует без рывков.
    pub fn pick(&self) -> Pick {
        let least = Pick { level: 0, scale: AUTO };
        if self.kind == Kind::None {
            return least;
        }
        let goal = if self.phone { PHONE_GOAL } else { GOAL };
        let dense = (self.screen.x * self.screen.y) as f32 / 1e6 > DENSE;
        let scales: &[usize] = if self.phone { &[AUTO] } else if dense { &[FULL, NEAR_FULL] } else { &[FULL] };
        (1..=self.most()).rev().flat_map(|level| scales.iter().map(move |s| Pick { level, scale: *s })).find(|p| self.cost(*p) <= goal).unwrap_or(least)
    }
    fn step(&self, level: usize) -> Pick {
        Pick { level, scale: if self.phone || level == 0 { AUTO } else { FULL } }
    }
    /// «NVIDIA GeForce RTX 4070 Ti SUPER, 64 ГБ памяти».
    fn text(&self) -> String {
        // Драйвер дописывает к названию своё имя в скобках.
        let card = self.card.split(" (").next().filter(|_| !self.card.contains("(TM)") && !self.card.contains("(R)")).unwrap_or(&self.card);
        let card = card.replace("(TM)", "").replace("(R)", "");
        format!("{}, {:.0} ГБ памяти", card.split_whitespace().collect::<Vec<_>>().join(" "), (self.memory / 2.0).ceil() * 2.0)
    }
}

impl Pick {
    /// Меняет строки набора, а на телефоне ещё предел кадров. Угол обзора, яркость, окно и прочее остаются за игроком.
    fn give(self, q: &mut Quality, phone: bool) {
        q.set(Opt::Preset, self.level);
        q.set(Opt::Scale, self.scale);
        if phone {
            q.set(Opt::Rate, 0);
        }
    }
}

/// Секунд в одном замере и сколько ждать после смены набора и начала партии: город ещё строится.
const SPAN: f32 = 10.0;
const REST: f32 = 8.0;
/// Столько хороших замеров подряд, и подбор окончен.
const ENOUGH: u32 = 12;

/// Проверка подбора настоящими кадрами.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Trial {
    secs: f32,
    frames: u32,
    good: u32,
    /// Длина кадра до того, как набор убавили в первый раз.
    was: Option<f32>,
}
impl Default for Trial {
    fn default() -> Self {
        Trial { secs: -REST, frames: 0, good: 0, was: None }
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Verdict {
    Less,
    /// Кадров хватает, больше не проверяем.
    Fine,
    /// Проще некуда, а кадров не прибавилось: дело не в графике, вернуть как было.
    Back,
}
impl Trial {
    /// Прошёл кадр длиной dt, а должен укладываться в goal.
    fn step(&mut self, dt: f32, goal: f32, level: usize) -> Option<Verdict> {
        // Окно двигали или игра сохранялась.
        if dt > 1.0 {
            return None;
        }
        self.secs += dt;
        if self.secs <= 0.0 {
            return None;
        }
        self.frames += 1;
        if self.secs < SPAN {
            return None;
        }
        let mean = self.secs / self.frames as f32;
        (self.secs, self.frames) = (0.0, 0);
        if mean <= goal * 1.25 {
            self.good += 1;
            return (self.good >= ENOUGH).then_some(Verdict::Fine);
        }
        if level > 0 {
            *self = Trial { was: self.was.or(Some(mean)), ..default() };
            return Some(Verdict::Less);
        }
        Some(if self.was.is_some_and(|w| mean > w * 0.9) { Verdict::Back } else { Verdict::Fine })
    }
}

/// Что игра выбрала сама. Пока `on`, строки набора никто не правил.
#[derive(Resource, Clone, PartialEq, Default, Debug)]
pub struct Fitted {
    on: bool,
    /// Для какой карты: со сменой карты подбор идёт заново.
    card: String,
    /// Набор сейчас и набор по прикидке.
    level: usize,
    first: Option<Pick>,
    /// Ещё сверяется с кадрами.
    trial: Option<Trial>,
    given: Option<Quality>,
}
impl Fitted {
    /// Две строки в конце файла настроек графики. Прошлые версии игры их пропускают.
    pub fn text(&self) -> String {
        match self.first {
            Some(f) if self.on => format!("auto {} {} {} {}\ncard {}\n", self.level, f.level, f.scale, self.trial.is_some() as u8, self.card),
            _ => String::new(),
        }
    }
    pub fn parse(s: &str, q: Quality) -> Self {
        let line = |k: &str| s.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix(' ')).map(str::trim);
        let auto: Option<Vec<usize>> = line("auto").and_then(|l| l.split(' ').map(|n| n.parse().ok()).collect());
        match auto.as_deref() {
            Some(&[level @ 0..4, first @ 0..4, scale @ 0..5, trial]) => Fitted {
                on: true,
                // Наборы стали другими: подбираем заново, как после смены карты.
                card: line("card").filter(|_| crate::quality::current(s)).unwrap_or_default().into(),
                level,
                first: Some(Pick { level: first, scale }),
                trial: (trial == 1).then(Trial::default),
                given: Some(q),
            },
            _ => Fitted::default(),
        }
    }
    fn take(&mut self, rig: &Rig, q: &mut Quality) {
        let p = rig.pick();
        p.give(q, rig.phone);
        *self = Fitted { on: true, card: rig.card.trim().into(), level: p.level, first: Some(p), trial: (p.level > 0).then(Trial::default), given: Some(*q) };
    }
    /// Игрок поправил набор сам, или игра убавила его после вылета: дальше подбор молчит.
    pub fn heed(&mut self, q: &Quality) {
        if self.on && self.given.is_none_or(|g| !g.same_set(q)) {
            *self = default();
        }
    }
    fn heard(&mut self, v: Verdict, rig: &Rig, q: &mut Quality) {
        let Some(first) = self.first else { return };
        let to = match v {
            Verdict::Fine => {
                self.trial = None;
                return;
            }
            Verdict::Less => rig.step(self.level.saturating_sub(1)),
            Verdict::Back => {
                self.trial = None;
                first
            }
        };
        self.level = to.level;
        to.give(q, rig.phone);
        self.given = Some(*q);
    }
    /// Пояснение под кнопкой.
    pub fn about(&self, rig: Option<&Rig>) -> String {
        let Some(rig) = rig else { return String::new() };
        match self.first {
            Some(f) if self.on && self.level < f.level => format!("{}. Убавлено: в партии не хватало кадров", rig.text()),
            Some(_) if self.on => format!("Подобрано под {}", rig.text()),
            _ => rig.text(),
        }
    }
}

/// Железо, каким оно было при последнем взгляде.
#[derive(Resource, Default)]
pub struct Known(pub Option<Rig>);

#[derive(SystemParam)]
struct Look<'w, 's> {
    card: Option<Res<'w, RenderAdapterInfo>>,
    windows: Query<'w, 's, (&'static Window, Option<&'static OnMonitor>)>,
    monitors: Query<'w, 's, (&'static Monitor, Has<PrimaryMonitor>)>,
}
impl Look<'_, '_> {
    fn rig(&self) -> Option<Rig> {
        let info = self.card.as_ref()?;
        let (window, on) = self.windows.iter().next()?;
        // Окно растянут на весь экран, поэтому решает экран, а не окно. У телефона окно и есть экран.
        let monitor = on.and_then(|m| self.monitors.get(m.0).ok()).or_else(|| self.monitors.iter().max_by_key(|m| m.1)).map(|m| m.0.physical_size());
        let screen = monitor.filter(|m| !phone() && m.min_element() > 0).unwrap_or(window.physical_size());
        Some(Rig {
            card: info.name.clone(),
            kind: match info.device_type {
                DeviceType::DiscreteGpu => Kind::Own,
                DeviceType::Cpu => Kind::None,
                _ => Kind::Shared,
            },
            phone: phone(),
            threads: std::thread::available_parallelism().map_or(4, |n| n.get()),
            memory: memory(),
            screen,
        })
    }
}
fn memory() -> f32 {
    use sysinfo::{MemoryRefreshKind, RefreshKind, System};
    let s = System::new_with_specifics(RefreshKind::nothing().with_memory(MemoryRefreshKind::nothing().with_ram()));
    (s.total_memory() as f64 / f64::from(1 << 30)) as f32
}

/// Первый запуск или другая видеокарта.
fn first(look: Look, mut known: ResMut<Known>, mut chosen: ResMut<Fitted>, mut q: ResMut<Quality>, still: Option<Res<crate::shot::Shots>>) {
    known.0 = look.rig();
    // Снимки не зависят от машины, на которой их делают.
    let Some(rig) = known.0.as_ref().filter(|_| still.is_none()) else { return };
    let new = !crate::quality::path().exists();
    if new || chosen.on && chosen.card != rig.card.trim() {
        chosen.take(rig, &mut q);
        info!("железо: {rig:?}, мощность {:.0}, набор {:?}", rig.power(), rig.pick());
    }
}

fn pressed(e: On<Activate>, all: Query<&Press>, look: Look, mut known: ResMut<Known>, mut chosen: ResMut<Fitted>, mut q: ResMut<Quality>) {
    if !matches!(all.get(e.entity), Ok(Press::Fit)) {
        return;
    }
    known.0 = look.rig();
    if let Some(rig) = &known.0 {
        chosen.take(rig, &mut q);
    }
}

/// Кадры считаются, пока игрок играет: в меню и на паузе они ничего не говорят.
fn watch(time: Res<Time<Real>>, on: Res<Captured>, known: Res<Known>, mut chosen: ResMut<Fitted>, mut q: ResMut<Quality>) {
    let level = chosen.level;
    let Some(rig) = &known.0 else { return };
    // Сами замеры в файл не идут, поэтому изменением не считаются.
    let quiet = chosen.bypass_change_detection();
    let Some(trial) = quiet.trial.as_mut().filter(|_| quiet.on) else { return };
    if !on.0 {
        (trial.secs, trial.frames) = (trial.secs.min(-2.0), 0);
        return;
    }
    let goal = 1.0 / q.rate().unwrap_or(60.0).min(60.0);
    if let Some(v) = trial.step(time.delta_secs(), goal, level) {
        info!("проверка подбора: {v:?}, набор {level}");
        chosen.heard(v, rig, &mut q);
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Known>().init_resource::<Fitted>().add_systems(Startup, first).add_observer(pressed);
    app.add_systems(Update, watch.run_if(|s: Option<Res<crate::shot::Shots>>| s.is_none()));
}

#[cfg(test)]
mod tests {
    use super::*;

    const HD: (u32, u32) = (1920, 1080);
    const QHD: (u32, u32) = (2560, 1440);
    const UHD: (u32, u32) = (3840, 2160);

    fn pc(card: &str, kind: Kind, threads: usize, memory: f32, screen: (u32, u32)) -> Rig {
        Rig { card: card.into(), kind, phone: false, threads, memory, screen: screen.into() }
    }
    fn phone(card: &str, memory: f32, screen: (u32, u32)) -> Rig {
        Rig { card: card.into(), kind: Kind::Shared, phone: true, threads: 8, memory, screen: screen.into() }
    }
    fn pick(level: usize, scale: usize) -> Pick {
        Pick { level, scale }
    }

    /// Что получают разные машины. Памяти столько, сколько её показывает система.
    #[test]
    fn sample_machines() {
        use Kind::{None as Soft, Own, Shared};
        let all = [
            // Компьютер автора: ультраширокий экран, 1440p и 4K.
            (pc("NVIDIA GeForce RTX 4070 Ti SUPER", Own, 24, 63.4, (3840, 1600)), pick(3, FULL)),
            (pc("NVIDIA GeForce RTX 4070 Ti SUPER", Own, 24, 63.4, QHD), pick(3, FULL)),
            (pc("NVIDIA GeForce RTX 4070 Ti SUPER", Own, 24, 63.4, UHD), pick(3, NEAR_FULL)),
            (pc("NVIDIA GeForce RTX 5090", Own, 32, 63.4, UHD), pick(3, FULL)),
            (pc("AMD Radeon RX 9070 XT", Own, 16, 31.2, QHD), pick(3, FULL)),
            (pc("NVIDIA GeForce RTX 3060", Own, 12, 15.9, HD), pick(2, FULL)),
            (pc("NVIDIA GeForce RTX 3060 Ti", Own, 12, 15.9, HD), pick(2, FULL)),
            (pc("NVIDIA GeForce RTX 3070", Own, 12, 15.9, HD), pick(3, FULL)),
            (pc("NVIDIA GeForce RTX 4060 Laptop GPU", Own, 16, 15.6, HD), pick(2, FULL)),
            (pc("AMD Radeon RX 6600", Own, 12, 15.9, HD), pick(2, FULL)),
            (pc("Intel(R) Arc(TM) B580 Graphics", Own, 12, 31.9, HD), pick(2, FULL)),
            (pc("NVIDIA GeForce GTX 1660 SUPER", Own, 12, 15.9, HD), pick(1, FULL)),
            (pc("NVIDIA GeForce GTX 1060 6GB", Own, 8, 15.9, HD), pick(1, FULL)),
            (pc("Radeon RX 580 Series", Own, 12, 15.9, HD), pick(1, FULL)),
            (pc("NVIDIA GeForce GTX 1050 Ti", Own, 8, 7.9, HD), pick(0, AUTO)),
            (pc("NVIDIA GeForce MX450", Own, 8, 7.8, HD), pick(0, AUTO)),
            // Встроенные.
            (pc("Intel(R) Iris(R) Xe Graphics", Shared, 8, 15.7, HD), pick(0, AUTO)),
            (pc("Intel(R) UHD Graphics 620", Shared, 8, 7.9, HD), pick(0, AUTO)),
            (pc("AMD Radeon(TM) 780M Graphics", Shared, 16, 27.8, HD), pick(0, AUTO)),
            // Сильная карта рядом со слабым процессором или малой памятью.
            (pc("NVIDIA GeForce RTX 4070", Own, 4, 15.9, HD), pick(1, FULL)),
            (pc("NVIDIA GeForce RTX 4070", Own, 16, 7.9, HD), pick(1, FULL)),
            (pc("NVIDIA GeForce RTX 4070", Own, 6, 15.9, HD), pick(2, FULL)),
            // Незнакомые: новое поколение не слабее прошлого, редкая карта получает набор попроще, без карты — самый лёгкий.
            (pc("NVIDIA GeForce RTX 6070", Own, 16, 31.9, QHD), pick(3, FULL)),
            (pc("NVIDIA RTX A2000", Own, 16, 31.9, HD), pick(1, FULL)),
            (pc("Neizvestnaya 9000", Own, 16, 31.9, HD), pick(1, FULL)),
            (pc("Neizvestnaya 9000", Own, 16, 31.9, UHD), pick(0, AUTO)),
            (pc("Neizvestnaya", Shared, 16, 31.9, HD), pick(0, AUTO)),
            (pc("Microsoft Basic Render Driver", Soft, 16, 31.9, HD), pick(0, AUTO)),
            // Телефоны: Xiaomi 17, Xiaomi 15T Pro, средний.
            (phone("Adreno (TM) 840", 11.2, (2656, 1220)), pick(1, AUTO)),
            (phone("Mali-G720-Immortalis MC12", 11.2, (2772, 1280)), pick(0, AUTO)),
            (phone("Adreno (TM) 710", 7.3, (2400, 1080)), pick(0, AUTO)),
            (phone("Adreno (TM) 840", 5.4, (2656, 1220)), pick(0, AUTO)),
        ];
        for (rig, want) in all {
            println!("{:<36} {:>2} потоков {:>4.0} ГБ {}×{}: мощность {:.0}, {}, чёткость {}", rig.card, rig.threads, rig.memory, rig.screen.x, rig.screen.y, rig.power(), Opt::Preset.values()[rig.pick().level], Opt::Scale.values()[rig.pick().scale]);
            assert_eq!(rig.pick(), want, "{rig:?}, мощность {:.0}", rig.power());
        }
    }

    #[test]
    fn names_are_read() {
        let p = |s: &str| power(s).map(|p| p.round());
        assert_eq!(p("NVIDIA GeForce RTX 4070 Ti SUPER"), Some(99.0));
        assert_eq!(p("NVIDIA GeForce GTX 1050Ti"), p("NVIDIA GeForce GTX 1050 Ti"));
        assert_eq!(p("NVIDIA GeForce RTX 3050 6GB Laptop GPU"), Some(20.0));
        assert_eq!(p("NVIDIA GeForce GTX 1650 with Max-Q Design"), Some(11.0));
        assert_eq!([p("NVIDIA GeForce GT 1030"), p("NVIDIA GeForce 940MX"), p("NVIDIA GeForce GTX 660")], [Some(5.0); 3]);
        assert_eq!([p("NVIDIA RTX 6000 Ada Generation"), p("Quadro RTX 4000"), p("NVIDIA RTX A2000"), p("Mali-G720")], [None; 4]);
        assert_eq!([p("AMD Radeon RX 6700 XT"), p("AMD Radeon RX 6750 XT"), p("AMD Radeon RX 7900 XTX")], [Some(54.0), Some(54.0), Some(123.0)]);
        assert_eq!([p("AMD Radeon(TM) Graphics"), p("AMD Radeon(TM) 8060S Graphics"), p("AMD Radeon RX Vega 56")], [Some(4.0), Some(35.0), Some(30.0)]);
        assert_eq!([p("Intel(R) Arc(TM) A770 Graphics"), p("Intel(R) Arc(TM) 140V GPU (16GB)"), p("Intel(R) UHD Graphics")], [Some(38.0), Some(8.0), Some(2.0)]);
    }

    /// Больше экран — не лучше набор, сильнее карта — не хуже.
    #[test]
    fn choice_is_monotone() {
        let rank = |p: Pick| p.level * 8 + if p.scale == NEAR_FULL { 0 } else { 1 };
        let screens = [HD, QHD, (3840, 1600), UHD];
        let cards = ["NVIDIA GeForce GTX 1050", "NVIDIA GeForce RTX 3050", "NVIDIA GeForce RTX 3070", "NVIDIA GeForce RTX 4080", "NVIDIA GeForce RTX 5090"];
        for c in cards {
            assert!(screens.map(|s| rank(pc(c, Kind::Own, 16, 32.0, s).pick())).is_sorted_by(|a, b| a >= b), "{c}");
        }
        for s in screens {
            assert!(cards.map(|c| rank(pc(c, Kind::Own, 16, 32.0, s).pick())).is_sorted(), "{s:?}");
        }
    }

    fn mine() -> Rig {
        pc("NVIDIA GeForce RTX 4070 Ti SUPER", Kind::Own, 24, 63.4, (3840, 1600))
    }

    /// Подбор меняет только набор. Правка игрока его выключает, а угол обзора и яркость — нет.
    #[test]
    fn own_choice_stays() {
        let (mut f, mut q) = (Fitted::default(), Quality::default());
        q.set(Opt::Fov, 5);
        q.set(Opt::Rate, 2);
        f.take(&mine(), &mut q);
        assert_eq!((q.get(Opt::Preset), q.get(Opt::Fov), q.get(Opt::Rate)), (3, 5, 2));
        q.set(Opt::Bright, 4);
        f.heed(&q);
        assert!(f.on && f.about(Some(&mine())) == "Подобрано под NVIDIA GeForce RTX 4070 Ti SUPER, 64 ГБ памяти");
        q.set(Opt::Shadows, 0);
        f.heed(&q);
        assert!(!f.on && f.text().is_empty());
        assert_eq!(f.about(Some(&mine())), "NVIDIA GeForce RTX 4070 Ti SUPER, 64 ГБ памяти");
    }

    /// Файл, где подбора не было, остаётся выбором игрока.
    #[test]
    fn file_tells_who_chose() {
        let (mut f, mut q) = (Fitted::default(), Quality::default());
        f.take(&mine(), &mut q);
        let back = Fitted::parse(&(q.text() + &f.text()), q);
        assert_eq!(back, f);
        // Наборы с прошлой версии поменялись: карта та же, а подобрать надо заново.
        let old = Fitted::parse(&f.text(), q);
        assert!(old.on && old.card.is_empty());
        assert_eq!(Fitted::parse("preset 3\nscale 4\n", q), Fitted::default());
        assert_eq!(Fitted::parse("auto 9 1 1 1\ncard X", q), Fitted::default());
        assert_eq!(Fitted::parse("auto 1 2", q), Fitted::default());
    }

    /// Партия с кадрами такой длины, пока проверка не кончится. `ms` — длина кадра на каждом наборе.
    fn play(ms: [f32; 4]) -> (Fitted, Quality) {
        let (mut f, mut q) = (Fitted::default(), Quality::default());
        f.take(&mine(), &mut q);
        for _ in 0..100_000 {
            let level = f.level;
            let Some(v) = f.trial.as_mut().and_then(|t| t.step(ms[level] / 1000.0, 1.0 / 60.0, level)) else {
                if f.trial.is_none() { break } else { continue }
            };
            f.heard(v, &mine(), &mut q);
        }
        assert!(f.trial.is_none());
        f.heed(&q);
        assert!(f.on);
        (f, q)
    }

    #[test]
    fn trial_lowers_what_is_slow() {
        assert_eq!(play([4.0, 6.0, 8.0, 12.0]).0.level, 3);
        let (f, q) = play([8.0, 12.0, 17.0, 30.0]);
        assert_eq!((f.level, q.get(Opt::Preset)), (2, 2));
        assert!(f.about(Some(&mine())).ends_with("Убавлено: в партии не хватало кадров"));
        assert_eq!(play([25.0, 40.0, 60.0, 90.0]).0.level, 0);
        // Ноутбук от батареи держит 30 кадров на любом наборе: графика ни при чём.
        let (f, q) = play([33.3; 4]);
        assert_eq!((f.level, q.get(Opt::Preset)), (3, 3));
    }

    /// Одна заминка и короткая толпа проверку не портят.
    #[test]
    fn hitch_is_not_slow() {
        let mut t = Trial::default();
        assert!((0..3000).all(|k| t.step(if k == 1500 { 0.9 } else { 0.012 }, 1.0 / 60.0, 3).is_none()));
        assert_eq!(t.step(5.0, 1.0 / 60.0, 3), None);
    }
}
