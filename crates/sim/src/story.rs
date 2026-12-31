//! Побег на самолёте (docs/story.md): что собрано, что убрано с полосы, мотор, последняя осада и кто улетел.
//! Места и хлам лежат в `City::field`, числа в data/story.ron. Клиент видит не саму партию, а сводку `StoryView`.
use crate::*;
use citygen::{Junk, Need};
use std::collections::HashMap;

#[derive(Deserialize, Clone, Debug)]
pub struct Haul {
    /// Не меньше стольких секунд. Если с вещью идут, то столько, сколько занимает путь.
    pub secs: f32,
    /// Какую долю пути до обочины она проходит в руках. Остальное докатится или доскользит сама.
    pub far: f32,
    /// Человек идёт вместе с вещью. Иначе он толкает её с места.
    pub walk: bool,
    pub how: String,
    pub noise: f32,
}
#[derive(Deserialize, Clone, Debug)]
pub struct Wall {
    pub secs: f32,
    pub hp: f32,
}
#[derive(Deserialize, Clone, Debug)]
pub struct Lamps {
    pub secs: f32,
    pub lasts: f32,
    pub noise: f32,
    pub every: f32,
    /// Столько секунд обычное тело рвёт провода, прежде чем прожекторы погаснут.
    pub hp: f32,
}
#[derive(Deserialize, Clone, Debug)]
pub struct Motor {
    pub start: f32,
    pub warm: f32,
    pub near: f32,
    pub jam: usize,
    pub choke: f32,
    pub keep: f32,
    pub cool: f32,
    pub every: f32,
    /// Последние столько секунд мотор уже не заглушить.
    pub sure: f32,
    /// Спящих не дальше этого мотор будит в миг запуска.
    pub wake: f32,
    /// Сколько тел в первой волне на одного человека. Остальные стоят вокруг и ждут своей.
    pub crowd: usize,
    /// Больше стольких тел вокруг не собирается.
    pub most: usize,
    /// Во сколько раз волны растут к концу прогрева.
    pub swell: f32,
    /// Во сколько раз больше от этого прибавляет каждый следующий человек. Больше единицы: группа поднимает упавших и делит дела,
    /// и с прибавкой поровну ей было бы легче, чем одному.
    pub mates: f32,
}
impl Motor {
    /// Сколько тел в первой волне, когда людей столько.
    pub fn mob(&self, people: usize) -> usize {
        (self.crowd as f32 * (1.0 + self.mates * (people.max(1) - 1) as f32)).round() as usize
    }
}
#[derive(Deserialize, Clone, Debug)]
pub struct StoryRules {
    pub needs: Vec<(Need, u32)>,
    pub planks: u32,
    pub junk: HashMap<Junk, Haul>,
    pub wall: Wall,
    pub lamps: Lamps,
    pub motor: Motor,
}

/// Какой предмет закрывает нужду.
pub fn item_of(n: Need) -> Item {
    match n {
        Need::Magneto => Item::Magneto,
        Need::Battery => Item::Battery,
        Need::Fuel => Item::Fuel,
    }
}

/// Ход сюжета. Вся осада держится на этих числах, поэтому сохранение продолжает её с той же секунды.
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct Story {
    /// Поставлено в самолёт, по порядку `StoryRules::needs`.
    pub fitted: Vec<u32>,
    /// Кто что поставил, по порядку `StoryRules::needs`.
    pub fitters: Vec<Vec<u8>>,
    /// Кто забрал вещь с её места, по номерам `Field::relics`.
    pub found: Vec<Option<u8>>,
    /// Убрано с полосы, по номерам `Field::junk`.
    pub cleared: Vec<bool>,
    /// Какая доля работы с каждой уже сделана, 0..1. Общая: вдвоём одну вещь двигают вдвое быстрее, брошенная остаётся, где бросили.
    pub hauled: Vec<f32>,
    /// Сколько секунд ещё горят прожекторы.
    pub lamps: f32,
    /// Мотор работает.
    pub motor: bool,
    /// Прогрев и насколько мотор захлебнулся, от 0 до 1.
    pub warm: f32,
    pub choke: f32,
    /// Кто улетел, по номеру игрока. Пусто, пока не взлетели.
    pub flown: Vec<bool>,
}

/// Что нужно сделать сейчас.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Stage {
    /// Собрать вещи и отнести к самолёту.
    Gather,
    /// Всё поставлено, на полосе ещё лежит хлам.
    Clear,
    /// Можно запускать мотор.
    Ready,
    /// Мотор греется, идёт осада.
    Siege,
    /// Мотор прогрет, но у самолёта никого: взлетит, как только кто-то подойдёт.
    Board,
    Flown,
}

/// Сводка сюжета для интерфейса, карты и финальной сцены. Одна на всех, сервер шлёт её при каждом изменении.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct StoryView {
    pub stage: Stage,
    /// Вещь, сколько поставлено и сколько нужно.
    pub needs: Vec<(Need, u32, u32)>,
    /// Где вещи лежат сейчас: и на своих местах из `Field::relics`, и брошенные по дороге. Только те, которых ещё не хватает.
    pub marks: Vec<(Need, Cell)>,
    /// У кого вещи на руках и сколько.
    pub held: Vec<(Need, u8, u32)>,
    /// Кто что поставил, по порядку `needs`, и кто забрал вещь с её места, по номерам `Field::relics`.
    pub fitters: Vec<Vec<u8>>,
    pub found: Vec<Option<u8>>,
    /// Убрано с полосы, по номерам `Field::junk`.
    pub cleared: Vec<bool>,
    /// Какая доля каждой уже оттащена, в двадцатых: 20 — убрана.
    pub hauled: Vec<u8>,
    /// Заложены ли проёмы, по номерам `Field::gaps`.
    pub walled: Vec<bool>,
    pub lamps: bool,
    pub motor: bool,
    /// Прогрев и захлёб в процентах.
    pub warm: u8,
    pub choke: u8,
    /// Секунд до взлёта, пока мотор работает: в ноль самолёт уходит сам. Пока мотор душат, отсчёт стоит.
    pub secs: Option<u16>,
    /// Кто не у самолёта, пока мотор работает: номер игрока и сколько клеток ему идти. Их не возьмут.
    pub far: Vec<(usize, u16)>,
    pub flown: Vec<bool>,
}
impl StoryView {
    /// Сколько вещей ещё лежит на полосе.
    pub fn litter(&self) -> usize {
        self.cleared.iter().filter(|c| !**c).count()
    }
}

impl Game {
    /// Идёт ли режим «Самолёт».
    pub fn plane(&self) -> bool {
        self.setup.aim == Aim::Plane
    }
    /// Что люди готовят к побегу и где у него стоят. None, если бежать не на чем.
    pub fn prize(&self) -> Option<Cell> {
        match self.setup.aim {
            Aim::Plane => Some(self.c.field.stand),
            Aim::Car => Some(self.c.car),
            Aim::Hold => None,
        }
    }
    pub(crate) fn story_begin(&mut self) {
        self.story = Story { fitted: vec![0; self.rules.story.needs.len()], fitters: vec![vec![]; self.rules.story.needs.len()], found: vec![None; self.c.field.relics.len()], cleared: vec![false; self.c.field.junk.len()], hauled: vec![0.0; self.c.field.junk.len()], ..Default::default() };
        if !self.plane() {
            return;
        }
        for r in self.c.field.relics.clone() {
            self.drops.push(Drop { p: lying(r.at), item: item_of(r.need), n: r.n, thing: None });
        }
        self.drops.push(Drop { p: lying(self.c.field.planks), item: Item::Boards, n: self.rules.story.planks, thing: None });
    }

    pub fn stage(&self) -> Stage {
        let s = &self.story;
        if !s.flown.is_empty() {
            Stage::Flown
        } else if s.motor && s.warm >= 1.0 {
            Stage::Board
        } else if s.motor {
            Stage::Siege
        } else if !self.fitted() {
            Stage::Gather
        } else if s.cleared.contains(&false) {
            Stage::Clear
        } else {
            Stage::Ready
        }
    }
    /// Всё нужное уже в самолёте.
    fn fitted(&self) -> bool {
        self.rules.story.needs.iter().zip(&self.story.fitted).all(|(n, have)| *have >= n.1)
    }
    /// Сводка для людей. None в других режимах.
    pub fn story_view(&self) -> Option<StoryView> {
        if !self.plane() {
            return None;
        }
        let s = &self.story;
        let needs: Vec<(Need, u32, u32)> = self.rules.story.needs.iter().zip(&s.fitted).map(|(n, have)| (n.0, *have, n.1)).collect();
        let marks = self.drops.iter().filter_map(|d| needs.iter().find(|n| item_of(n.0) == d.item && n.1 < n.2).map(|n| (n.0, cell(d.p)))).collect();
        let walled = self.c.field.gaps.iter().map(|g| g.iter().all(|c| self.c.w.get(*c) == B::Boards)).collect();
        let part = |v: f32| (v * 100.0) as u8;
        let held = needs.iter().flat_map(|n| self.players.iter().enumerate().map(move |(k, p)| (n.0, k as u8, p.has(item_of(n.0))))).filter(|h| h.2 > 0).collect();
        Some(StoryView { stage: self.stage(), needs, marks, held, fitters: s.fitters.clone(), found: s.found.clone(), cleared: s.cleared.clone(), hauled: s.hauled.iter().map(|h| (h * 20.0) as u8).collect(), walled, lamps: s.lamps > 0.0, motor: s.motor, warm: part(s.warm), choke: part(s.choke), secs: s.motor.then(|| ((1.0 - s.warm) * self.rules.story.motor.warm).ceil() as u16), far: if s.motor { self.behind().into_iter().map(|(k, d)| (k, d as u16)).collect() } else { vec![] }, flown: s.flown.clone() })
    }
}

/// «3 минуты».
fn minutes(secs: f32) -> String {
    let n = (secs / 60.0).round() as u32;
    let word = match (n % 10, n % 100) {
        (_, 11..=14) => "минут",
        (1, _) => "минуту",
        (2..=4, _) => "минуты",
        _ => "минут",
    };
    format!("{n} {word}")
}

/// Место на полу клетки.
fn lying(c: Cell) -> V3 {
    [c[0] as f32 + 0.5, c[1] as f32, c[2] as f32 + 0.5]
}

/// Что под рукой у человека на аэродроме.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Spot {
    Plane,
    Junk(usize),
    Lamps,
}

impl Game {
    fn spot(&self, k: usize) -> Option<Spot> {
        if !self.plane() {
            return None;
        }
        // Вещь уже сдвинута: блоков под ней нет, рука находит её по месту. С длинной мачтой уходят и дальше шести клеток от полосы.
        if let Some(i) = self.held(k).or_else(|| self.shifted(k)) {
            return Some(Spot::Junk(i));
        }
        let f = &self.c.field;
        if !f.near(cell(self.players[k].p), 6) {
            return None;
        }
        let (c, _) = self.target(k).filter(|t| t.1 == B::CarBody)?;
        if f.hull.contains(&c) {
            Some(Spot::Plane)
        } else if f.gen_set.contains(&c) {
            Some(Spot::Lamps)
        } else {
            f.litter(c).filter(|&i| !self.story.cleared[i]).map(Spot::Junk)
        }
    }
    /// Вещь, которую человек уже тянет и от которой не отошёл.
    fn held(&self, k: usize) -> Option<usize> {
        let Job::Haul(i) = self.players[k].act?.job else { return None };
        let (p, at) = (self.players[k].p, self.junk_at(i)?);
        let half = self.c.field.junk[i].r;
        let reach = 3.4 + (half.w().max(half.d()) as f32) / 2.0;
        ((p[0] - at[0]).powi(2) + (p[2] - at[2]).powi(2) < reach * reach).then_some(i)
    }
    /// Сдвинутая и брошенная на полпути вещь, на которую смотрит человек.
    fn shifted(&self, k: usize) -> Option<usize> {
        let (e, d) = (self.players[k].eye(), self.players[k].dir());
        (0..self.c.field.junk.len()).filter(|&i| self.story.hauled[i] > 0.0).find(|&i| {
            let (r, Some(at)) = (self.c.field.junk[i].r, self.junk_at(i)) else { return false };
            let (w, h) = (r.w() as f32 / 2.0 + 0.2, r.d() as f32 / 2.0 + 0.2);
            (0..32).map(|s| s as f32 * 0.1).any(|s| (e[0] + d[0] * s - at[0]).abs() < w && (e[2] + d[2] * s - at[2]).abs() < h && (0.0..1.4).contains(&(e[1] + d[1] * s - at[1])))
        })
    }
    /// Где сейчас середина вещи с полосы, на земле. None — уже убрана.
    pub fn junk_at(&self, i: usize) -> Option<V3> {
        if self.story.cleared[i] {
            return None;
        }
        let j = &self.c.field.junk[i];
        let part = self.story.hauled[i] * self.rules.story.junk[&j.kind].far;
        Some([(j.r.x0 + j.r.x1 + 1) as f32 / 2.0 + j.by.0 as f32 * part, (G + 1) as f32, (j.r.z0 + j.r.z1 + 1) as f32 / 2.0 + j.by.1 as f32 * part])
    }
    /// Сколько секунд убирать вещь одному: с ней идут не быстрее шага с грузом.
    fn haul_secs(&self, i: usize) -> f32 {
        const PACE: f32 = 2.4;
        let j = &self.c.field.junk[i];
        let r = &self.rules.story.junk[&j.kind];
        if r.walk { r.secs.max(math::hypot(j.by.0 as f32, j.by.1 as f32) * r.far / PACE) } else { r.secs }
    }
    /// Человек тянет вещь ещё dt секунд и идёт вместе с ней.
    fn haul(&mut self, k: usize, i: usize, need: f32, dt: f32) {
        if self.story.hauled[i] == 0.0 {
            self.uproot(i);
        }
        let was = self.story.hauled[i];
        self.story.hauled[i] = (was + dt / need).min(1.0);
        let (by, r) = (self.c.field.junk[i].by, &self.rules.story.junk[&self.c.field.junk[i].kind]);
        if r.walk {
            let part = (self.story.hauled[i] - was) * r.far;
            // Вдвоём идут оба.
            for m in 0..self.players.len() {
                if m == k || self.players[m].up() && self.players[m].act.is_some_and(|a| a.job == Job::Haul(i)) {
                    crate::player::shove(&mut self.players[m], &self.c.w, [by.0 as f32 * part, by.1 as f32 * part]);
                }
            }
        }
        if let Some(a) = &mut self.players[k].act {
            a.done = self.story.hauled[i] * need;
        }
    }
    /// Блоки под вещью исчезают, когда она стронулась с места.
    fn uproot(&mut self, i: usize) {
        let r = self.c.field.junk[i].r;
        for x in r.x0..=r.x1 {
            for z in r.z0..=r.z1 {
                self.reblock([x, G + 1, z], B::Air);
            }
        }
        self.horde.new_paths();
    }
    fn reblock(&mut self, c: Cell, b: B) {
        self.c.w.set(c, b);
        for _ in self.nav.open(&self.c.w, c) {
            self.links.push(1);
        }
    }
    /// На обочине тяжёлая вещь снова преграда. Через лист, мачту, ветки и чемоданы перешагивают.
    fn rest(&mut self, i: usize) {
        let j = self.c.field.junk[i];
        if matches!(j.kind, Junk::Sheet | Junk::Mast | Junk::Birch | Junk::Bags) {
            return;
        }
        for x in j.r.x0..=j.r.x1 {
            for z in j.r.z0..=j.r.z1 {
                let c = [x + j.by.0, G + 1, z + j.by.1];
                if self.c.w.get(c) == B::Air && self.c.w.get([c[0], G, c[2]]).solid() && !self.blocked(c) {
                    self.reblock(c, B::CarBody);
                }
            }
        }
    }
    /// Проём, на который смотрит человек: ворота или пролом.
    fn gap_at(&self, k: usize) -> Option<usize> {
        if !self.plane() {
            return None;
        }
        let me = &self.players[k];
        let (e, d) = (me.eye(), me.dir());
        (0..70).map(|s| cell(std::array::from_fn(|i| e[i] + d[i] * s as f32 * 0.05))).take_while(|c| !self.c.w.get(*c).solid() || self.c.w.get(*c) == B::Boards).find_map(|c| self.c.field.gap(c))
    }
    /// Проём ещё можно закладывать: хоть один столбец пуст.
    fn gaping(&self, g: usize) -> bool {
        self.c.field.gaps[g].iter().any(|c| self.c.w.get(*c) != B::Boards)
    }
    /// Нужная вещь, которая есть у человека: её номер в списке.
    fn brings(&self, k: usize) -> Option<usize> {
        (0..self.rules.story.needs.len()).find(|&n| {
            let (need, all) = self.rules.story.needs[n];
            self.story.fitted[n] < all && self.players[k].has(item_of(need)) > 0
        })
    }
    /// Живые, кто не успеет к самолёту: имя им даст клиент, здесь номер и расстояние.
    fn behind(&self) -> Vec<(usize, f32)> {
        (0..self.players.len()).filter(|&k| !self.players[k].down && self.players[k].away.is_none()).map(|k| (k, self.to_plane(self.players[k].p))).filter(|x| x.1 > self.rules.story.motor.near).collect()
    }
    /// Сколько клеток до корпуса или крыла.
    pub fn to_plane(&self, p: V3) -> f32 {
        self.c.field.hull.iter().map(|c| { let m = mid(*c); let v = [m[0] - p[0], m[2] - p[2]]; (v[0] * v[0] + v[1] * v[1]).sqrt() }).fold(f32::INFINITY, f32::min)
    }

    pub(crate) fn story_hint(&self, k: usize) -> Option<String> {
        let r = &self.rules.story;
        if let Some(g) = self.gap_at(k).filter(|&g| self.gaping(g)) {
            let what = if g == 0 { "ворота" } else { "пролом" };
            return Some(if self.players[k].has(Item::Boards) > 0 { format!("B: заложить {what} досками") } else { format!("Чтобы заложить {what}, нужны доски. Они у самолёта") });
        }
        Some(match self.spot(k)? {
            Spot::Junk(i) => format!("Держите E: {}", r.junk[&self.c.field.junk[i].kind].how),
            Spot::Lamps if self.story.lamps > 0.0 => "Прожекторы горят".into(),
            Spot::Lamps => "Держите E: включить прожекторы, будет шумно".into(),
            Spot::Plane => {
                if let Some(n) = self.brings(k) {
                    return Some(format!("E: поставить {}", crate::item::whom(&self.rules.item(item_of(r.needs[n].0)).name.to_lowercase())));
                }
                match self.stage() {
                    Stage::Gather => {
                        let lack: Vec<String> = r.needs.iter().zip(&self.story.fitted).filter(|(n, have)| **have < n.1).map(|(n, have)| { let name = self.rules.item(item_of(n.0)).name.to_lowercase(); if n.1 > 1 { format!("{name} ({have} из {})", n.1) } else { name } }).collect();
                        format!("Не хватает: {}", lack.join(", "))
                    }
                    Stage::Clear => format!("Сначала расчистите полосу, осталось: {}", self.story.cleared.iter().filter(|c| !**c).count()),
                    Stage::Ready => format!("Держите E: запустить мотор. Взлёт через {}, на шум придут зомби", minutes(r.motor.warm)),
                    Stage::Siege => format!("До взлёта {:.0} с. Не отходите", (1.0 - self.story.warm) * r.motor.warm),
                    Stage::Board | Stage::Flown => return None,
                }
            }
        })
    }
    /// Короткое нажатие E. true — дело сделано.
    pub(crate) fn story_press(&mut self, k: usize) -> bool {
        if self.spot(k) != Some(Spot::Plane) {
            return false;
        }
        let Some(n) = self.brings(k) else { return false };
        let (need, all) = self.rules.story.needs[n];
        let item = item_of(need);
        // Всё, что принёс, но не больше нужного: лишнее остаётся у него.
        while self.story.fitted[n] < all && self.players[k].take(item, self.time).is_some() {
            self.story.fitted[n] += 1;
        }
        if !self.story.fitters[n].contains(&(k as u8)) {
            self.story.fitters[n].push(k as u8);
        }
        self.horde.traces.work = self.prize();
        let p = self.players[k].p;
        self.fx.push((Fx::Loot, p));
        let name = self.rules.item(item).name.to_lowercase();
        let text = if all > 1 { format!("В самолёте: {name}, {} из {all}", self.story.fitted[n]) } else { format!("В самолёте: {name}") };
        self.say_all(&text);
        true
    }
    /// Дело, пока держат E.
    pub(crate) fn story_job(&self, k: usize) -> Option<(Cell, Job, f32)> {
        let r = &self.rules.story;
        let c = cell(self.players[k].p);
        match self.spot(k)? {
            Spot::Junk(i) => { let j = &self.c.field.junk[i]; Some(([j.r.x0, c[1], j.r.z0], Job::Haul(i), self.haul_secs(i))) }
            Spot::Lamps => (self.story.lamps <= 0.0).then_some((self.c.field.gen_set[0], Job::Lamps, r.lamps.secs)),
            Spot::Plane if self.brings(k).is_some() => None,
            Spot::Plane => {
                let at = self.c.field.plane.0;
                match self.stage() {
                    Stage::Ready => Some((at, Job::Ignite, r.motor.start)),
                    _ => None,
                }
            }
        }
    }
    /// Пока дело идёт: шум и предупреждение тем, кого оставляют.
    pub(crate) fn story_work(&mut self, k: usize, job: Job, at: Cell, had: f32, dt: f32) {
        let every = |s: f32| (had / s) as i32 != ((had - dt) / s) as i32;
        if let Job::Haul(i) = job {
            let need = self.haul_secs(i);
            self.haul(k, i, need, dt);
        }
        match job {
            Job::Haul(i) if had == dt || every(1.0) => {
                let at = self.junk_at(i).map_or(at, cell);
                let r = self.rules.story.junk[&self.c.field.junk[i].kind].noise * self.rules.level.hearing;
                self.noise(mid(at), Sound::Haul, r);
            }
            _ => {}
        }
    }
    pub(crate) fn story_done(&mut self, k: usize, job: Job) {
        match job {
            // Вдвоём могли тянуть одну вещь: второй раз она не сдвинется.
            Job::Haul(i) if !self.story.cleared[i] => {
                self.story.cleared[i] = true;
                self.story.hauled[i] = 1.0;
                self.rest(i);
                self.horde.new_paths();
                match self.story.cleared.iter().filter(|c| !**c).count() {
                    0 => self.say_all("Полоса чистая"),
                    n => self.say(k, format!("Осталось убрать: {n}")),
                }
            }
            Job::Wall(g) if self.gaping(g) => {
                if self.players[k].take(Item::Boards, self.time).is_none() {
                    return;
                }
                let hp = self.rules.story.wall.hp;
                for c in self.c.field.gaps[g].clone() {
                    self.c.w.set_door(c, B::Boards);
                    self.boards.insert(c, hp);
                    self.fx.push((Fx::Boards, mid(c)));
                }
                self.horde.new_paths();
                self.say_all(if g == 0 { "Ворота заложены досками" } else { "Пролом заложен досками" });
            }
            Job::Lamps => self.story.lamps = self.rules.story.lamps.lasts,
            Job::Ignite if self.stage() == Stage::Ready => {
                self.story.motor = true;
                self.fx.push((Fx::Engine, mid(self.c.field.plane.0)));
                self.say_all(&format!("Мотор запущен, взлёт через {}. Не подпускайте зомби к винту", minutes(self.rules.story.motor.warm)));
                let at = self.c.field.stand;
                self.events.push(Event::Motor { at, on: true });
                let far = self.rules.story.motor.wake;
                self.hive(|h, env| h.awaken(env, mid(at), far));
            }
            _ => {}
        }
    }
    /// B у ворот или пролома. true — это был он.
    pub(crate) fn wall_up(&mut self, k: usize) -> bool {
        let Some(g) = self.gap_at(k).filter(|&g| self.gaping(g)) else { return false };
        let busy = self.c.field.gaps[g].iter().any(|c| self.blocked(*c));
        if self.players[k].has(Item::Boards) == 0 {
            self.say(k, "Нет досок");
        } else if busy {
            self.say(k, "В проёме кто-то есть");
        } else {
            let at = self.c.field.gaps[g][0];
            self.players[k].act = Some(Act { at, job: Job::Wall(g), done: 0.0, need: self.rules.story.wall.secs });
        }
        true
    }

    /// Ход мотора, прожекторов и прогрева.
    pub(crate) fn story_step(&mut self, dt: f32) {
        if !self.plane() {
            return;
        }
        let r = self.rules.story.clone();
        let every = |t: f32, s: f32| (t / s) as i32 != ((t - dt) / s) as i32;
        if self.story.lamps > 0.0 {
            self.story.lamps = (self.story.lamps - dt).max(0.0);
            if every(self.time, r.lamps.every) {
                let at = mid(self.c.field.gen_set[0]);
                self.noise(at, Sound::Generator, r.lamps.noise * self.rules.level.hearing);
            }
        }
        // Улей знает о горящем генераторе и ломает его сам (`Horde::dim`).
        if let Some(&at) = self.c.field.gen_set.first() {
            let known = self.horde.lamps.iter().any(|l| l.at == at);
            if self.story.lamps > 0.0 && !known {
                self.horde.light_up(&self.nav, &self.links, at, r.lamps.hp);
            } else if self.story.lamps <= 0.0 && known {
                self.horde.light_out(at);
            }
        }
        let m = &r.motor;
        if !self.story.motor {
            self.story.warm = (self.story.warm - dt / m.cool).max(0.0);
            return;
        }
        // О запуске улей узнал сразу (Event::Motor), кого послать, решает его разум. А кто рядом, тот слышит и сам.
        if every(self.time, m.every) {
            let at = mid(self.c.field.stand);
            self.sound(at, Sound::Plane);
        }
        let near = self.horde.bodies.iter().filter(|b| b.alive() && self.c.field.near(cell(b.p), 0) && self.to_plane(b.p) < 1.9).count();
        // Перед самым взлётом бросаются все, кто собрался вокруг.
        let (left, last) = ((1.0 - self.story.warm) * m.warm, self.rules.level.charge(self.players.iter().filter(|p| p.up()).count()));
        if left > last && left - dt <= last {
            self.say_all("Зомби бросились все разом. Не отходите от самолёта");
        }
        if near >= m.jam && (1.0 - self.story.warm) * m.warm > m.sure {
            self.story.choke += dt / m.choke * (near as f32 / m.jam as f32).min(3.0);
        } else {
            self.story.choke = (self.story.choke - dt / m.choke).max(0.0);
            let was = self.story.warm;
            self.story.warm = (was + dt / m.warm).min(1.0);
            self.count_down((1.0 - was) * m.warm, (1.0 - self.story.warm) * m.warm);
        }
        if self.story.choke >= 1.0 {
            (self.story.motor, self.story.choke, self.story.warm) = (false, 0.0, self.story.warm.min(1.0) * m.keep);
            self.say_all("Мотор заглох. Отгоните зомби и запустите снова");
            let at = self.c.field.stand;
            self.events.push(Event::Motor { at, on: false });
        }
    }
    /// Тела добрались до генератора и порвали провода.
    pub(crate) fn blackout(&mut self) {
        self.story.lamps = 0.0;
        self.say_all("Прожекторы погасли: зомби у генератора. Включите его снова");
    }
    /// Последняя минута: каждый знает, сколько осталось и кого нет. В ноль самолёт уходит с теми, кто рядом с ним.
    fn count_down(&mut self, was: f32, now: f32) {
        let far = self.behind();
        for s in [60.0f32, 30.0, 10.0] {
            if was > s && now <= s {
                for k in 0..self.players.len() {
                    let text = match far.iter().find(|x| x.0 == k) {
                        Some((_, d)) => format!("До взлёта {s:.0} с, до самолёта {d:.0} м"),
                        None => match far.iter().map(|x| x.1).reduce(f32::max) {
                            Some(d) => format!("До взлёта {s:.0} с. Не все здесь, до дальнего {d:.0} м"),
                            None => format!("До взлёта {s:.0} с. Все здесь"),
                        },
                    };
                    self.say(k, text);
                }
            }
        }
        if now <= 0.0 {
            let near = self.rules.story.motor.near;
            let here: Vec<bool> = self.players.iter().map(|p| !p.down && p.away.is_none() && self.to_plane(p.p) <= near).collect();
            if here.contains(&true) {
                // Дальше идёт финальная сцена, и партия кончается вместе с ней.
                self.depart(&here);
                self.story.flown = here;
            } else if was > 0.0 {
                self.say_all("Мотор прогрет. Подойдите к самолёту");
            }
        }
    }

    pub(crate) fn say_all(&mut self, s: &str) {
        for k in 0..self.players.len() {
            self.say(k, s);
        }
    }
    /// Записку, которую нашёл один, читают все.
    pub(crate) fn share_note(&mut self, k: usize, n: (String, Option<Cell>)) {
        for m in 0..self.players.len() {
            self.say(m, if m == k { "Нашли записку. J: читать" } else { "Товарищ нашёл записку. J: читать" });
            self.players[m].journal.push(n.clone());
        }
    }
    /// Письмо лётчика у каждого с начала партии.
    pub(crate) fn read_letter(&mut self, k: usize) {
        if self.plane() {
            let at = self.c.field.plane.0;
            self.players[k].journal.push((self.c.field.letter.clone(), Some(at)));
        }
    }
    /// Человек поднял вещь с пола: если это было её место из `Field::relics`, список запомнит, кто его проверил.
    pub(crate) fn note_found(&mut self, k: usize, item: Item, at: Cell) {
        if let Some(i) = self.c.field.relics.iter().position(|r| r.at == at && item_of(r.need) == item)
            && let Some(f @ None) = self.story.found.get_mut(i)
        {
            *f = Some(k as u8);
        }
    }
    /// Вещи для самолёта не уходят из города вместе с тем, у кого пропала связь.
    pub(crate) fn lay_needed(&mut self, k: usize) {
        if !self.plane() || self.players[k].down {
            return;
        }
        for (need, _) in self.rules.story.needs.clone() {
            let n = self.players[k].has(item_of(need));
            if n > 0 {
                self.drop_item(k, item_of(need), n, None);
            }
        }
    }
}
