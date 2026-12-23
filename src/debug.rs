//! Отладка улья на F3: карта того, что он знает о людях, дороги тел, приказы стаям и кто что услышал (X-03, U-03, N-02).
//!
//! Есть только в сборке разработчика: `cargo run --release --features dev`. Снимок делает разум улья, а он живёт
//! в процессе создателя партии. По сети отсюда не уходит ничего, поэтому гость этой карты не получит и в такой сборке.
use crate::{
    Phase,
    keeper::{Shared, lock},
    lobby::Lobby,
    plan,
    session::Session,
    ui::*,
};
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    ui::FocusPolicy,
};
use hive::{Mind, View, flat};
use horde::{Event, Mode, Task};
use sim::Game;
use std::{collections::BTreeSet, sync::Arc};
use world::{NX, V3, mid};

/// Сторона карты на экране и в точках картинки.
const SIDE: usize = 680;
/// Блоков поперёк карты, когда она показывает округу.
const NEAR: f32 = 176.0;
/// Как часто разум отдаёт снимок, секунд игры.
const EVERY: f32 = 0.25;
/// Сколько последних шумов помнить и сколько показывать.
const KEEP: usize = 24;
const SOUNDS: usize = 7;
/// Сколько стай показать в списке и подписать на карте.
const PACKS: usize = 14;
/// Столько секунд обысканный дом остаётся обведённым.
const FRESH: f32 = 600.0;
/// Так близко к человеку улей считается попавшим.
const HIT: f32 = 24.0;

type Rgb = [f32; 3];
/// Где может быть человек.
const HEAT: Rgb = [226.0, 120.0, 30.0];
const DUTY: Rgb = [214.0, 206.0, 188.0];
const LOOK: Rgb = [92.0, 170.0, 226.0];
const CHASE: Rgb = [232.0, 48.0, 40.0];
const DONE: Rgb = [112.0, 178.0, 104.0];
const HUMAN: Rgb = [255.0, 255.0, 255.0];

/// Стол отладки: клиент просит смотреть, разум кладёт снимок.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Glass {
    watch: bool,
    scene: Option<Arc<Scene>>,
}

/// Чем занято тело.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Doing {
    Duty,
    Look,
    Chase,
}
impl Doing {
    fn color(self) -> Rgb {
        match self {
            Doing::Duty => DUTY,
            Doing::Look => LOOK,
            Doing::Chase => CHASE,
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
struct Walker {
    at: [f32; 2],
    doing: Doing,
    way: Vec<[f32; 2]>,
}
#[derive(Clone, PartialEq, Debug)]
struct Band {
    /// Номер, каким его пишет разум: с единицы.
    n: usize,
    size: usize,
    at: [f32; 2],
    /// Приказ, пустой у стаи без дела и у жильцов больниц и участков: ими разум не командует.
    task: String,
    chase: usize,
    look: usize,
}
#[derive(Clone, PartialEq, Debug)]
struct House {
    /// x0, z0, x1, z1.
    r: [i32; 4],
    chance: f32,
    /// Сколько секунд назад обыскан.
    searched: Option<f32>,
}
#[derive(Clone, PartialEq, Debug)]
struct Prey {
    at: [f32; 2],
    up: bool,
    /// Где улей видел его в последний раз и сколько секунд назад.
    seen: Option<([f32; 2], f32)>,
    /// С какой вероятностью улей ищет его там, где он и есть.
    guess: f32,
}

/// Шум: кто из тел о нём передаёт и дошло ли до улья.
#[derive(Clone, PartialEq, Debug)]
struct Sound {
    id: u32,
    t: f32,
    what: String,
    quiet: bool,
    /// Тело, его стая с единицы, где оно стояло и откуда, как ему показалось, был шум.
    ears: Vec<(usize, usize, [f32; 2], world::Cell)>,
    fate: Fate,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Fate {
    Sending,
    Told,
    /// Все, кто слышал, убиты раньше, чем передали.
    Lost,
}

/// Улей в один момент.
#[derive(Clone, PartialEq, Debug)]
pub struct Scene {
    time: f32,
    /// Вероятность встретить человека на улице, по клеткам карты знаний.
    out: Vec<f32>,
    houses: Vec<House>,
    walkers: Vec<Walker>,
    bands: Vec<Band>,
    people: Vec<Prey>,
    sounds: Vec<Sound>,
    /// Следы и трупы: где, что, сколько секунд назад.
    marks: Vec<([f32; 2], String, f32)>,
    author: String,
    thought: String,
    /// Расход модели и её ошибка; у встроенного разума пусто.
    model: String,
}

fn over(p: V3) -> [f32; 2] {
    [p[0], p[2]]
}

/// Сторона разума: следит за партией каждый шаг и отдаёт снимок, когда на карту смотрят.
#[derive(Default)]
pub struct Probe {
    sounds: Vec<Sound>,
    last: f32,
}
impl Probe {
    /// После шага партии, до хода разума: он забирает события себе.
    pub fn listen(&mut self, g: &Game) {
        for w in g.horde.whispers() {
            let k = self.sounds.iter().position(|s| s.id == w.id).unwrap_or_else(|| {
                self.sounds.push(Sound { id: w.id, t: g.time, what: w.what.into(), quiet: w.quiet, ears: vec![], fate: Fate::Sending });
                self.sounds.len() - 1
            });
            let ears = &mut self.sounds[k].ears;
            if !ears.iter().any(|e| e.0 == w.body) {
                let b = &g.horde.bodies[w.body];
                ears.push((w.body, b.group + 1, over(b.p), w.at));
            }
        }
        for e in &g.events {
            if let Event::Noise { what, at, .. } = e
                && let Some(s) = self.sounds.iter_mut().rev().find(|s| s.fate == Fate::Sending && s.what == *what && s.ears.iter().any(|e| e.3 == *at))
            {
                s.fate = Fate::Told;
            }
        }
        let going: BTreeSet<u32> = g.horde.whispers().map(|w| w.id).collect();
        for s in self.sounds.iter_mut().filter(|s| s.fate == Fate::Sending && !going.contains(&s.id)) {
            s.fate = Fate::Lost;
        }
        let extra = self.sounds.len().saturating_sub(KEEP);
        self.sounds.drain(..extra);
    }

    /// После хода разума.
    pub fn publish(&mut self, g: &Game, m: &Mind, to: &Shared) {
        if (0.0..EVERY).contains(&(g.time - self.last)) || !lock(to).glass.watch {
            return;
        }
        self.last = g.time;
        let s = Arc::new(self.scene(g, m));
        lock(to).glass.scene = Some(s);
    }

    fn scene(&self, g: &Game, m: &Mind) -> Scene {
        let (k, h) = (&m.know, &g.horde);
        // Людей несколько, а карта одна: показываем самую большую вероятность из их карт.
        let most = |of: &dyn Fn(&hive::Field) -> f32| k.fields.iter().map(of).fold(0.0, f32::max);
        // Дорога целиком нужна у одного тела стаи, остальные идут туда же; у погони она у каждого своя.
        let mut led = BTreeSet::new();
        let walkers = (h.bodies.iter().enumerate().filter(|(_, b)| b.alive()))
            .map(|(i, b)| {
                let doing = match b.mode {
                    Mode::Chase => Doing::Chase,
                    Mode::Look { .. } => Doing::Look,
                    _ => Doing::Duty,
                };
                let whole = doing != Doing::Duty || led.insert(b.group);
                Walker { at: over(b.p), doing, way: h.way(&g.nav, i, whole).into_iter().map(|c| over(mid(c))).collect() }
            })
            .collect();
        let bands = View::new(g)
            .packs()
            .into_iter()
            .map(|p| {
                let d = &h.groups[p.g];
                let task = match &d.task {
                    Task::Rest => String::new(),
                    _ if d.lair => String::new(),
                    Task::Search { left, total } => format!("обыскивает: {}, осталось мест {} из {total}", d.what, left.len()),
                    _ if d.what.is_empty() => String::new(),
                    t => format!("{}: {}{}", t.name(), d.what, if d.arrived { ", на месте" } else { "" }),
                };
                Band { n: p.g + 1, size: p.n, at: over(p.at), task, chase: p.chase, look: p.look }
            })
            .collect();
        let people = (g.players.iter().enumerate())
            .map(|(i, p)| {
                let f = k.fields.get(i);
                let seen = f.and_then(|f| f.seen).map(|c| (over(mid(c.at)), (g.time - c.t).max(0.0)));
                Prey { at: over(p.p), up: p.up(), seen, guess: f.map_or(0.0, |f| k.within(f, p.p, HIT)) }
            })
            .collect();
        Scene {
            time: g.time,
            out: (0..k.fields.first().map_or(0, |f| f.out.len())).map(|c| most(&|f| f.out[c])).collect(),
            houses: (k.sites.iter().enumerate())
                .map(|(i, s)| House { r: [s.r.x0, s.r.z0, s.r.x1, s.r.z1], chance: most(&|f| f.inn[i]), searched: k.searched[i].map(|t| g.time - t) })
                .collect(),
            walkers,
            bands,
            people,
            sounds: self.sounds.clone(),
            // Шумы показаны отдельно, вместе с теми, кто их слышал.
            marks: k.marks.iter().filter(|m| m.what != "шум").map(|m| (over(mid(m.at)), m.what.clone(), g.time - m.t)).collect(),
            author: m.author.clone(),
            thought: m.thought.clone(),
            model: [cost(m, g.time), asked(m), m.error.clone()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n"),
        }
    }
}

/// Расход модели за партию и за час такой игры (U-12).
fn cost(m: &Mind, time: f32) -> String {
    let s = m.spend();
    if s.requests == 0 {
        return String::new();
    }
    let hour = s.hour(time).filter(|h| *h > 0.0).map(|h| format!(", за час игры ${h:.2}")).unwrap_or_default();
    s.text() + &hour
}
fn asked(m: &Mind) -> String {
    if m.questions.is_empty() { String::new() } else { format!("перед ответом спросила: {}", m.questions.join("; ")) }
}

/// Какой кусок мира на карте: середина и ширина, блоков.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Frame {
    mid: [f32; 2],
    wide: f32,
}
impl Frame {
    fn city(size: sim::Size) -> Self {
        Frame { mid: [(size.lo() + size.hi()) as f32 / 2.0; 2], wide: size.side() as f32 + 100.0 }
    }
    fn around(p: [f32; 2]) -> Self {
        // Целые блоки: карта не дрожит, когда человек стоит.
        Frame { mid: p.map(f32::round), wide: NEAR }
    }
    /// Точка картинки.
    fn place(&self, p: [f32; 2]) -> [f32; 2] {
        std::array::from_fn(|i| ((p[i] - self.mid[i]) / self.wide + 0.5) * SIDE as f32)
    }
    /// Место в мире.
    fn world(&self, p: [f32; 2]) -> [f32; 2] {
        std::array::from_fn(|i| (p[i] / SIDE as f32 - 0.5) * self.wide + self.mid[i])
    }
}

struct Paper {
    px: Vec<Rgb>,
    f: Frame,
}
impl Paper {
    fn dab(&mut self, x: i32, z: i32, c: Rgb, a: f32) {
        if (0..SIDE as i32).contains(&x) && (0..SIDE as i32).contains(&z) {
            let p = &mut self.px[z as usize * SIDE + x as usize];
            *p = std::array::from_fn(|i| p[i] + (c[i] - p[i]) * a);
        }
    }
    fn line(&mut self, a: [f32; 2], b: [f32; 2], c: Rgb, alpha: f32) {
        let (a, b) = (self.f.place(a), self.f.place(b));
        let side = SIDE as f32;
        // Отрезок целиком за краем.
        if (0..2).any(|i| a[i].max(b[i]) < 0.0 || a[i].min(b[i]) > side) {
            return;
        }
        let n = (a[0] - b[0]).abs().max((a[1] - b[1]).abs()).ceil().clamp(1.0, 8.0 * side) as i32;
        for k in 0..n {
            let t = k as f32 / n as f32;
            self.dab((a[0] + (b[0] - a[0]) * t) as i32, (a[1] + (b[1] - a[1]) * t) as i32, c, alpha);
        }
    }
    /// Круг: от `from` до `to` точек от середины.
    fn ring(&mut self, at: [f32; 2], from: f32, to: f32, c: Rgb) {
        let p = self.f.place(at);
        let n = to.ceil() as i32;
        for z in -n..=n {
            for x in -n..=n {
                if (from..=to).contains(&((x * x + z * z) as f32).sqrt()) {
                    self.dab(p[0] as i32 + x, p[1] as i32 + z, c, 1.0);
                }
            }
        }
    }
    /// Прямоугольник мира: заливка и обводка.
    fn rect(&mut self, r: [i32; 4], fill: Option<(Rgb, f32)>, edge: Option<(Rgb, f32)>) {
        let (a, b) = (self.f.place([r[0] as f32, r[1] as f32]), self.f.place([r[2] as f32 + 1.0, r[3] as f32 + 1.0]));
        let side = SIDE as i32;
        let ([x0, z0], [x1, z1]) = (a.map(|v| v as i32), b.map(|v| v as i32));
        for z in z0.max(0)..z1.min(side) {
            for x in x0.max(0)..x1.min(side) {
                let border = x == x0 || z == z0 || x == x1 - 1 || z == z1 - 1;
                if let Some((c, k)) = if border { edge.or(fill) } else { fill } {
                    self.dab(x, z, c, k);
                }
            }
        }
    }
}

/// Насколько закрашено: и доля процента должна быть видна, а уверенность — бросаться в глаза.
fn heat(chance: f32) -> f32 {
    (chance * 12.0).sqrt().min(1.0) * 0.8
}

/// Картинка карты, RGBA по рядам. `town` — план города из `plan::draw`.
fn paint(town: &[u8], s: &Scene, f: Frame) -> Vec<u8> {
    let cells = NX / hive::STEP;
    let mut p = Paper { px: Vec::with_capacity(SIDE * SIDE), f };
    let fine = plan::SIDE as f32 / NX as f32;
    for i in 0..SIDE * SIDE {
        let w = f.world([(i % SIDE) as f32 + 0.5, (i / SIDE) as f32 + 0.5]);
        let [x, z] = w.map(|v| (v * fine) as i32);
        let inside = |v: i32| (0..plan::SIDE as i32).contains(&v);
        // План темнее обычного, чтобы краски отладки читались.
        let base = if inside(x) && inside(z) {
            let k = (z as usize * plan::SIDE + x as usize) * 4;
            std::array::from_fn(|c| town[k + c] as f32 * 0.42)
        } else {
            [12.0; 3]
        };
        let [x, z] = w.map(|v| v as i32 / hive::STEP);
        let chance = if (0..cells).contains(&x) && (0..cells).contains(&z) { s.out.get((z * cells + x) as usize).copied().unwrap_or(0.0) } else { 0.0 };
        let a = heat(chance);
        p.px.push(std::array::from_fn(|c| base[c] + (HEAT[c] - base[c]) * a));
    }
    for h in &s.houses {
        let done = h.searched.filter(|t| *t < FRESH).map(|t| (DONE, 1.0 - 0.7 * t / FRESH));
        p.rect(h.r, Some((HEAT, heat(h.chance))), done);
    }
    for w in &s.walkers {
        let alpha = if w.doing == Doing::Duty { 0.45 } else { 0.9 };
        let mut from = w.at;
        for &to in &w.way {
            p.line(from, to, w.doing.color(), alpha);
            from = to;
        }
    }
    // Недавний шум: от каждого, кто слышал, туда, где ему показалось.
    for n in s.sounds.iter().filter(|n| s.time - n.t < 20.0) {
        for (_, _, ear, at) in &n.ears {
            p.line(*ear, over(mid(*at)), LOOK, 0.7);
            p.ring(over(mid(*at)), 4.0, 5.5, LOOK);
        }
    }
    for (at, ..) in s.marks.iter().filter(|m| m.2 < FRESH) {
        p.rect([at[0] as i32 - 1, at[1] as i32 - 1, at[0] as i32 + 1, at[1] as i32 + 1], Some((DONE, 1.0)), None);
    }
    // Погоня поверх остальных.
    let mut order: Vec<&Walker> = s.walkers.iter().collect();
    order.sort_by_key(|w| w.doing as u8);
    let r = if f.wide > NEAR { 1.5 } else { 3.0 };
    order.into_iter().for_each(|w| p.ring(w.at, 0.0, r, w.doing.color()));
    for h in &s.people {
        if let Some((at, _)) = h.seen {
            p.line(h.at, at, HUMAN, 0.5);
            p.ring(at, 5.0, 6.5, HUMAN);
        }
        p.ring(h.at, 0.0, 4.0, HUMAN);
    }
    p.px.into_iter().flat_map(|c| [c[0] as u8, c[1] as u8, c[2] as u8, 255]).collect()
}

/// Сколько прошло.
fn ago(t: f32) -> String {
    let t = t.max(0.0) as u32;
    if t < 60 { format!("{t} с") } else { format!("{} мин {} с", t / 60, t % 60) }
}
fn gap(a: [f32; 2], b: [f32; 2]) -> f32 {
    flat([a[0], 0.0, a[1]], [b[0], 0.0, b[1]])
}

/// Стаи для списка: сначала те, что гонятся и проверяют шум, потом с приказом; среди равных ближние к человеку.
fn listed(s: &Scene, me: [f32; 2]) -> Vec<&Band> {
    let mut all: Vec<&Band> = s.bands.iter().filter(|b| b.chase + b.look > 0 || !b.task.is_empty()).collect();
    let rank = |b: &Band| if b.chase > 0 { 0 } else if b.look > 0 { 1 } else { 2 };
    all.sort_by(|a, b| rank(a).cmp(&rank(b)).then(gap(a.at, me).total_cmp(&gap(b.at, me))));
    all.truncate(PACKS);
    all
}

fn band(b: &Band, me: [f32; 2]) -> String {
    let mut what = vec![];
    if b.chase > 0 {
        what.push(format!("гонятся {}", b.chase));
    }
    if b.look > 0 {
        what.push(format!("проверяют {}", b.look));
    }
    if !b.task.is_empty() {
        what.push(b.task.clone());
    }
    format!("{}: тел {}, {:.0} м, {}", b.n, b.size, gap(b.at, me), what.join("; "))
}

fn sound(s: &Sound, now: f32) -> String {
    let mut packs: Vec<usize> = s.ears.iter().map(|e| e.1).collect();
    packs.sort_unstable();
    packs.dedup();
    let who = if packs.len() == 1 { "Слышала стая" } else { "Слышали стаи" };
    let packs = packs.iter().map(usize::to_string).collect::<Vec<_>>().join(", ");
    let fate = match s.fate {
        Fate::Sending => "передают",
        Fate::Told => "улей знает",
        Fate::Lost => "убиты, не передали",
    };
    let far = s.ears.iter().map(|e| gap(e.2, over(mid(e.3)))).fold(f32::INFINITY, f32::min);
    format!("{} назад: {}{}. {who} {packs}, ближнее тело в {far:.0} м, {fate}", ago(now - s.t), s.what, if s.quiet { ", тихо" } else { "" })
}

/// Столбец справа: заголовок и строки под ним.
fn words(s: &Scene, me: usize, name: impl Fn(usize) -> String) -> [(&'static str, String); 4] {
    let at = s.people.get(me).map_or([0.0; 2], |p| p.at);
    let people = (s.people.iter().enumerate())
        .map(|(k, p)| {
            let who = if k == me { "Вы".into() } else { name(k) };
            if !p.up {
                return format!("{who}: не на ногах");
            }
            let seen = match p.seen {
                None => "ещё не видели".into(),
                Some((_, t)) if t < 1.0 => "видят сейчас".into(),
                Some((to, t)) => format!("видели {} назад в {:.0} м отсюда", ago(t), gap(p.at, to)),
            };
            format!("{who}: {seen}. Улей ждёт человека не дальше {HIT:.0} м от этого места с вероятностью {:.0}%", p.guess * 100.0)
        })
        .collect::<Vec<_>>()
        .join("\n");
    let count = |d: Doing| s.walkers.iter().filter(|w| w.doing == d).count();
    let mut mind = format!("{}. Тел {}, стай {}. Гонятся {}, проверяют {}", crate::session::capital(&s.author), s.walkers.len(), s.bands.len(), count(Doing::Chase), count(Doing::Look));
    for more in [&s.thought, &s.model] {
        if !more.is_empty() {
            mind += &format!("\n{more}");
        }
    }
    let list = listed(s, at);
    let packs = if list.is_empty() { "Все стаи ждут приказа".into() } else { list.iter().map(|b| band(b, at)).collect::<Vec<_>>().join("\n") };
    let mut heard: Vec<String> = s.sounds.iter().rev().take(SOUNDS).map(|n| sound(n, s.time)).collect();
    heard.extend(s.marks.iter().rev().take(3).map(|m| format!("{} назад нашли: {}", ago(m.2), m.1)));
    let heard = if heard.is_empty() { "Ничего".into() } else { heard.join("\n") };
    [("УЛЕЙ", mind), ("ЛЮДИ", people), ("ПРИКАЗЫ СТАЯМ", packs), ("УСЛЫШАЛИ И НАШЛИ", heard)]
}

/// Что показывает F3.
#[derive(Resource, Default, Clone, Copy, PartialEq, Eq, Debug)]
enum Open {
    #[default]
    Off,
    City,
    Near,
}
impl Open {
    fn next(self) -> Self {
        match self {
            Open::Off => Open::City,
            Open::City => Open::Near,
            Open::Near => Open::Off,
        }
    }
}

#[derive(Component)]
struct Sheet;
#[derive(Component)]
struct Picture;
/// Номер стаи на карте.
#[derive(Component)]
struct Number(usize);
/// Текст раздела справа.
#[derive(Component)]
struct Part(usize);

/// План города этой партии. Рисуется при первом открытии: игроку без отладки он не нужен.
#[derive(Resource, Default)]
struct Town(Vec<u8>);

fn setup(mut commands: Commands, f: Res<Fonts>) {
    let plate = BackgroundColor(INK.with_alpha(0.88));
    commands.spawn((Sheet, full(), FocusPolicy::Pass, GlobalZIndex(2), Visibility::Hidden)).with_children(|p| {
        p.spawn((Node { padding: UiRect::all(px(12)), ..at(20.0, 20.0) }, plate)).with_children(|p| {
            p.spawn(column(10.0)).with_children(|p| {
                p.spawn(Node { width: px(SIDE as f32), height: px(SIDE as f32), overflow: Overflow::clip(), ..default() }).with_children(|p| {
                    p.spawn((Picture, Node { position_type: PositionType::Absolute, ..picture(SIDE as f32) }, ImageNode::default()));
                    for k in 0..PACKS {
                        p.spawn((Number(k), at(0.0, 0.0), stencil(&f, "", 17.0, 500, BONE), shade()));
                    }
                });
                let ink = |c: Rgb| Color::srgb_u8(c[0] as u8, c[1] as u8, c[2] as u8);
                p.spawn(Node { width: px(SIDE as f32), flex_wrap: FlexWrap::Wrap, ..row(18.0) }).with_children(|p| {
                    for (what, c) in [("Где ищут человека", HEAT), ("Идут по приказу", DUTY), ("Проверяют шум", LOOK), ("Гонятся", CHASE), ("Дом обыскан, найден след", DONE), ("Человек и где его видели", HUMAN)] {
                        p.spawn(text(&f, what, 20.0, ink(c)));
                    }
                });
                p.spawn(text(&f, "F3: город, округа, закрыть", 20.0, DIM));
            });
        });
        p.spawn((Node { position_type: PositionType::Absolute, right: px(20), top: px(20), width: px(520), padding: UiRect::all(px(16)), ..column(14.0) }, plate)).with_children(|p| {
            for k in 0..4 {
                p.spawn(column(2.0)).with_children(|p| {
                    p.spawn((Part(2 * k), stencil(&f, "", 22.0, 600, BONE)));
                    p.spawn((Part(2 * k + 1), text(&f, "", 19.0, DIM)));
                });
            }
        });
    });
}

fn toggle(keys: Res<ButtonInput<KeyCode>>, s: Res<Session>, l: Res<Lobby>, screen: Res<Screen>, mut open: ResMut<Open>, mut sheet: Single<&mut Visibility, With<Sheet>>) {
    if keys.just_pressed(KeyCode::F3) {
        *open = open.next();
    }
    let on = *open != Open::Off;
    lock(&l.report).glass.watch = on;
    let free = *screen == Screen::Game && s.now().summary.is_none();
    sheet.set_if_neq(if on && free { Visibility::Inherited } else { Visibility::Hidden });
}

fn show_scene(
    s: Res<Session>,
    l: Res<Lobby>,
    open: Res<Open>,
    mut town: ResMut<Town>,
    mut images: ResMut<Assets<Image>>,
    mut picture: Single<&mut ImageNode, With<Picture>>,
    mut numbers: Query<(&Number, &mut Node, &mut Text), Without<Part>>,
    mut parts: Query<(&Part, &mut Text), Without<Number>>,
    mut shown: Local<Option<(Arc<Scene>, Frame)>>,
) {
    if *open == Open::Off {
        *shown = None;
        return;
    }
    let Some(scene) = lock(&l.report).glass.scene.clone() else {
        // У гостя разума нет, и снимка не будет.
        let host = s.pausable() || s.can_gather();
        let why = if host { "Снимок появится, когда пойдёт время" } else { "Карту улья видит только создатель партии" };
        for (p, mut t) in &mut parts {
            t.set_if_neq(Text(if p.0 == 0 { "УЛЕЙ".into() } else if p.0 == 1 { why.into() } else { String::new() }));
        }
        return;
    };
    let me = s.me();
    let at = scene.people.get(me).map_or([0.0; 2], |p| p.at);
    let f = if *open == Open::City { Frame::city(s.city().size) } else { Frame::around(at) };
    if shown.as_ref().is_some_and(|(old, g)| Arc::ptr_eq(old, &scene) && *g == f) {
        return;
    }
    if town.0.is_empty() {
        town.0 = plan::draw(s.city());
    }
    let size = Extent3d { width: SIDE as u32, height: SIDE as u32, depth_or_array_layers: 1 };
    picture.image = images.add(Image::new(size, TextureDimension::D2, paint(&town.0, &scene, f), TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD));
    let list = listed(&scene, at);
    for (n, mut node, mut t) in &mut numbers {
        let spot = list.get(n.0).map(|b| (b, f.place(b.at))).filter(|(_, p)| p.iter().all(|v| (0.0..SIDE as f32 - 20.0).contains(v)));
        show(&mut node, spot.is_some());
        if let Some((b, p)) = spot {
            (node.left, node.top) = (px(p[0] + 5.0), px(p[1] - 10.0));
            t.set_if_neq(Text(b.n.to_string()));
        }
    }
    let all = words(&scene, me, |k| s.now().name(k));
    for (p, mut t) in &mut parts {
        let (head, body) = &all[p.0 / 2];
        t.set_if_neq(Text(if p.0 % 2 == 0 { (*head).into() } else { body.clone() }));
    }
    *shown = Some((scene, f));
}

/// Партия закончилась: у следующей свой город и свой улей.
fn leave(l: Res<Lobby>, mut open: ResMut<Open>, mut town: ResMut<Town>, mut sheet: Single<&mut Visibility, With<Sheet>>) {
    lock(&l.report).glass = Glass::default();
    (*open, town.0) = (Open::Off, vec![]);
    **sheet = Visibility::Hidden;
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Open>()
        .init_resource::<Town>()
        .add_systems(Startup, setup)
        .add_systems(Update, (toggle, show_scene).chain().run_if(in_state(Phase::Play)))
        .add_systems(OnExit(Phase::Play), leave);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Партия со встроенным разумом: выстрел слышат, он доходит до улья, у стай есть приказы, у тел дороги.
    /// `HIVE_MAP=карта` записывает обе карты в карта-город.ppm и карта-округа.ppm.
    #[test]
    fn a_shot_is_heard_and_shown() {
        let mut g = Game::new(2);
        let mut m = Mind::new(&g);
        let mut probe = Probe::default();
        let report = Shared::default();
        for k in 0..30 * 25 {
            g.players[0].hp = 100.0;
            g.step(1.0 / 30.0, &[]);
            if k == 60 {
                let at = g.players[0].p;
                g.sound(at, sim::Sound::Rifle);
            }
            probe.listen(&g);
            m.tick(&mut g);
            g.fx.clear();
            // Пока на карту не смотрят, снимков нет.
            probe.publish(&g, &m, &report);
        }
        assert!(lock(&report).glass.scene.is_none());
        lock(&report).glass.watch = true;
        probe.last = 0.0;
        probe.publish(&g, &m, &report);
        let s = lock(&report).glass.scene.clone().expect("снимок готов");
        assert_eq!(s.people.len(), 1);
        assert!(s.sounds.iter().any(|n| n.fate == Fate::Told), "{:?}", s.sounds);
        assert!(s.sounds.iter().all(|n| !n.ears.is_empty()));
        assert!(s.bands.iter().any(|b| !b.task.is_empty()) && s.walkers.iter().any(|w| w.way.len() > 1));
        let sum: f32 = s.out.iter().sum::<f32>() + s.houses.iter().map(|h| h.chance).sum::<f32>();
        assert!((sum - 1.0).abs() < 0.01, "вероятности одного человека дают {sum}");
        let town = plan::draw(&g.c);
        for (name, f) in [("город", Frame::city(g.c.size)), ("округа", Frame::around(s.people[0].at))] {
            let px = paint(&town, &s, f);
            assert_eq!(px.len(), SIDE * SIDE * 4);
            if let Ok(to) = std::env::var("HIVE_MAP") {
                let mut out = format!("P6 {SIDE} {SIDE} 255\n").into_bytes();
                out.extend(px.chunks(4).flat_map(|c| [c[0], c[1], c[2]]));
                std::fs::write(format!("{to}-{name}.ppm"), out).expect("картинка записана");
            }
        }
        for (head, body) in words(&s, 0, |k| k.to_string()) {
            println!("{head}\n{body}\n");
        }
    }

    #[test]
    fn map_places_and_finds() {
        let f = Frame::around([300.4, 512.6]);
        let p = f.place([310.0, 500.0]);
        let w = f.world(p);
        assert!((w[0] - 310.0).abs() < 1e-3 && (w[1] - 500.0).abs() < 1e-3);
        assert_eq!(f.place([300.0, 513.0]), [SIDE as f32 / 2.0; 2]);
    }

    /// Убитый раньше, чем передал, уносит услышанное с собой.
    #[test]
    fn sound_tells_who_heard_and_what_came_of_it() {
        let ears = vec![(4, 3, [10.0, 10.0], [20, 9, 10]), (9, 1, [40.0, 10.0], [20, 9, 10]), (5, 3, [50.0, 10.0], [22, 9, 10])];
        let s = Sound { id: 1, t: 100.0, what: "Выстрел".into(), quiet: false, ears, fate: Fate::Lost };
        assert_eq!(sound(&s, 175.0), "1 мин 15 с назад: Выстрел. Слышали стаи 1, 3, ближнее тело в 11 м, убиты, не передали");
    }
}
