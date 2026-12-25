//! Побег глазами клиента: что нужно, где искать, что уже сделано и кем. Здесь состояние и слова,
//! рисуют их `list` (письмо, список, строка цели) и `marks` (метки на карте).
//! Всё берётся из сводки сюжета `sim::StoryView`, она одна на всех, и из мест аэродрома `citygen::Field`.
use citygen::{City, Kind, Need};
use bevy::prelude::*;
use sim::{Stage, StoryView};
use world::{B, Cell, FLOOR, G, V3};

/// Всё, что отмечено в списке и на карте. Сначала обязательное, потом то, что облегчает осаду.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum What {
    Magneto,
    Battery,
    Fuel,
    Strip,
    Engine,
    Gate,
    Breach,
    Lamps,
    Armory,
    /// Главный участок полиции. В списке побега его нет, он отмечен на карте в любой партии.
    Police,
}
use What::*;
pub const ALL: [What; 10] = [Magneto, Battery, Fuel, Strip, Engine, Gate, Breach, Lamps, Armory, Police];
/// Что приносят к самолёту.
pub const THINGS: [What; 3] = [Magneto, Battery, Fuel];

fn of(n: Need) -> What {
    match n {
        Need::Magneto => Magneto,
        Need::Battery => Battery,
        Need::Fuel => Fuel,
    }
}

impl What {
    /// По имени из ключа проверочного снимка.
    pub fn named(s: &str) -> Option<Self> {
        ALL.into_iter().find(|w| format!("{w:?}") == s)
    }
    pub fn thing(self) -> bool {
        THINGS.contains(&self)
    }
    /// Без этого не улететь.
    pub fn must(self) -> bool {
        self.thing() || matches!(self, Strip | Engine)
    }
    /// Строка списка.
    pub fn name(self) -> &'static str {
        match self {
            Magneto => "Магнето",
            Battery => "Аккумулятор",
            Fuel => "Бензин",
            Strip => "Расчистить полосу",
            Engine => "Прогреть мотор",
            Gate => "Заложить ворота",
            Breach => "Заложить пролом",
            Lamps => "Включить прожекторы",
            Armory => "Вскрыть оружейную",
            Police => "Полиция",
        }
    }
    /// Зачем это и чего будет стоить.
    pub fn about(self) -> &'static str {
        match self {
            Magneto => "Без него в моторе нет искры. Хватит одного, любого из отмеченных",
            Battery => "Крутит стартёр. Тяжёлый: с ним далеко не убежать, поэтому сначала разведайте дорогу",
            Fuel => "Канистры тяжёлые, за один раз все не унести. Носите по одной и ставьте в самолёт",
            Strip => "Машины, бочки и железо оттаскивают на обочину руками. Скрежет слышат зомби вокруг",
            Engine => "Мотор греется пять минут и ревёт на весь город. Запускайте, когда готовы: зомби придут отовсюду",
            Gate => "В осаду зомби не пройдут через ворота, пока целы доски. Доски лежат у самолёта",
            Breach => "Вместе с воротами оставит зомби один путь, по полосе. Доски лежат у самолёта",
            Lamps => "Ночью видно, кто идёт по полосе. Горят пятнадцать минут, генератор слышно, поэтому включайте перед запуском",
            Armory => "Автоматы, гранаты, патроны: на осаду уйдёт сотни две. Ключи у Лизуна дома и в штабе. Без ключа двери ломать долго и громко",
            Police => "В железных шкафах пистолеты, автоматы, ружьё и патроны, хватит на нескольких человек",
        }
    }
}

/// Что с местом.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum State {
    /// Вещь на месте, дело не сделано.
    Open,
    /// Вещь отсюда уже забрали: идти незачем.
    Empty,
    /// Сделано.
    Done,
}

/// Место из списка.
#[derive(Clone, PartialEq, Debug)]
pub struct Spot {
    pub what: What,
    pub at: Cell,
    pub state: State,
    /// Сколько здесь вещей.
    pub n: u32,
    /// Кто забрал: номер игрока.
    pub by: Option<usize>,
    /// Дом, этаж и комната словами.
    pub site: Site,
}

/// Строка списка.
#[derive(Clone, PartialEq, Debug)]
pub struct Task {
    pub what: What,
    pub need: u32,
    /// Стоит в самолёте, убрано, сделано.
    pub set: u32,
    /// У кого сейчас на руках и сколько.
    pub hold: Vec<(usize, u32)>,
    /// Кто поставил.
    pub by: Vec<usize>,
}
impl Task {
    pub fn done(&self) -> bool {
        self.set >= self.need
    }
    /// Найдено, вместе с тем, что уже стоит на месте.
    fn got(&self) -> u32 {
        self.set + self.hold.iter().map(|h| h.1).sum::<u32>()
    }
    fn found(&self) -> bool {
        self.got() >= self.need
    }
    /// «2 из 3», когда нужно больше одного.
    pub fn count(&self) -> Option<String> {
        (self.need > 1).then(|| format!("{} из {}", self.got().min(self.need), self.need))
    }
}

/// Весь побег. Один на партию: что отметил один, видят все.
#[derive(Clone, PartialEq, Debug)]
pub struct Quest {
    pub stage: Stage,
    pub tasks: Vec<Task>,
    pub spots: Vec<Spot>,
    /// Сколько секунд ещё греть мотор и глохнет ли он.
    pub warm: f32,
    choke: bool,
    /// Секунд до взлёта и кто не у самолёта: номер и сколько ему идти.
    secs: Option<u16>,
    far: Vec<(usize, u16)>,
    pub plane: Cell,
    /// Концы полосы.
    pub runway: [Cell; 2],
}

impl Quest {
    /// `warm` — сколько секунд мотор греется целиком.
    pub fn new(c: &City, v: &StoryView, warm: f32) -> Self {
        let f = &c.field;
        let task = |what: What, need: usize, set: usize| Task { what, need: need as u32, set: set as u32, hold: vec![], by: vec![] };
        let mut tasks: Vec<Task> = v
            .needs
            .iter()
            .enumerate()
            .map(|(k, n)| Task {
                what: of(n.0),
                need: n.2,
                set: n.1,
                hold: v.held.iter().filter(|h| h.0 == n.0 && n.1 < n.2).map(|h| (h.1.into(), h.2)).collect(),
                by: v.fitters.get(k).into_iter().flatten().map(|k| (*k).into()).collect(),
            })
            .collect();
        let open = f.armory.iter().all(|d| c.w.get(*d) != B::Locked);
        let on = |b: bool| usize::from(b);
        tasks.push(task(Strip, v.cleared.len(), v.cleared.len() - v.litter()));
        tasks.push(task(Engine, 1, on(matches!(v.stage, Stage::Board | Stage::Flown))));
        for (k, what) in [Gate, Breach].into_iter().enumerate() {
            tasks.push(task(what, 1, on(v.walled.get(k).is_some_and(|w| *w))));
        }
        tasks.push(task(Lamps, 1, on(v.lamps)));
        tasks.push(task(Armory, 1, on(open)));

        let mut spots = vec![];
        for (k, r) in f.relics.iter().enumerate() {
            let by = v.found.get(k).copied().flatten().map(usize::from);
            spots.push(Spot { what: of(r.need), at: r.at, state: if by.is_some() { State::Empty } else { State::Open }, n: r.n, by, site: Site::of(c, r.at, Some(r.room)) });
        }
        // Оставленное по дороге: лежит не там, где лежало сначала.
        for (need, at) in &v.marks {
            if f.relics.iter().enumerate().all(|(k, r)| r.need != *need || r.at != *at || v.found.get(k).is_some_and(|f| f.is_some())) {
                spots.push(Spot { what: of(*need), at: *at, state: State::Open, n: 1, by: None, site: Site::of(c, *at, None) });
            }
        }
        let mut add = |what: What, at: Cell, done: bool| spots.push(Spot { what, at, state: if done { State::Done } else { State::Open }, n: 1, by: None, site: Site::of(c, at, None) });
        for (k, j) in f.junk.iter().enumerate() {
            add(Strip, [(j.r.x0 + j.r.x1) / 2, G + 1, (j.r.z0 + j.r.z1) / 2], v.cleared.get(k).is_some_and(|c| *c));
        }
        add(Engine, f.plane.0, false);
        for (k, what) in [Gate, Breach].into_iter().enumerate() {
            if let Some(g) = f.gaps.get(k).filter(|g| !g.is_empty()) {
                add(what, g[g.len() / 2], v.walled.get(k).is_some_and(|w| *w));
            }
        }
        f.gen_set.first().into_iter().for_each(|c| add(Lamps, *c, v.lamps));
        f.armory.first().into_iter().for_each(|c| add(Armory, *c, open));
        Quest { stage: v.stage, tasks, spots, warm: warm * (100 - v.warm.min(100)) as f32 / 100.0, choke: v.choke > 35, secs: v.secs, far: v.far.clone(), plane: f.plane.0, runway: f.run }
    }

    pub fn task(&self, w: What) -> Option<&Task> {
        self.tasks.iter().find(|t| t.what == w)
    }
    /// Идти ли сюда ещё: вещь нужна и её отсюда не забрали. У остального важно только, сделано ли.
    pub fn wanted(&self, s: &Spot) -> bool {
        s.state == State::Open && self.task(s.what).is_none_or(|t| if s.what.thing() { !t.found() } else { !t.done() })
    }
    /// За что браться сейчас. Вещи раньше полосы: с пустыми руками на аэродроме делать нечего,
    /// но тому, кто уже там и ничего не принёс, ближе полоса.
    pub fn next(&self, k: usize, near: bool) -> What {
        let of = |ok: &dyn Fn(&Task) -> bool| self.tasks.iter().find(|t| t.what.thing() && ok(t)).map(|t| t.what);
        let mine = of(&|t| t.hold.iter().any(|h| h.0 == k));
        let seek = of(&|t| !t.found());
        let strip = self.task(Strip).filter(|t| !t.done()).map(|_| Strip);
        let next = match self.stage {
            Stage::Gather if near => mine.or(strip).or(seek),
            // Всё найдено, но несут другие: этому остаётся полоса.
            Stage::Gather => seek.or(mine).or(strip),
            Stage::Clear => strip,
            _ => None,
        };
        next.unwrap_or(Engine)
    }
    /// На аэродроме ли человек.
    pub fn near(&self, me: V3) -> bool {
        self.spots.iter().any(|s| !s.what.thing() && flat(me, s.at) < 45.0)
    }
    /// Что делать сейчас человеку с этим номером, одной строкой.
    pub fn goal(&self, k: usize, me: V3) -> String {
        match self.stage {
            Stage::Siege if self.choke => return "Отогнать зомби от винта, мотор глохнет".into(),
            Stage::Siege => {
                // Последняя минута: счёт по секундам и кого не возьмут.
                let Some(s) = self.secs.filter(|s| *s <= 60) else { return format!("Не подпускать зомби к мотору, до взлёта {}", span(self.warm)) };
                return match (self.far.iter().find(|f| f.0 == k), self.far.iter().map(|f| f.1).max()) {
                    (Some((_, d)), _) => format!("Взлёт через {s} с, до самолёта {d} м. Без вас улетят"),
                    (None, Some(d)) => format!("Взлёт через {s} с. Не все здесь, до дальнего {d} м"),
                    _ => format!("Взлёт через {s} с. Все здесь"),
                };
            }
            Stage::Board | Stage::Flown => return "Самолёт прогрет и ждёт. Подойти к нему".into(),
            _ => {}
        }
        let list = |of: &dyn Fn(&Task) -> bool, count: bool| {
            let all: Vec<String> = self.tasks.iter().filter(|t| t.what.thing() && of(t)).map(|t| t.count().filter(|_| count).map_or(t.what.name().to_lowercase(), |n| format!("{} {n}", t.what.name().to_lowercase()))).collect();
            all.join(", ")
        };
        match self.next(k, self.near(me)) {
            Strip => format!("Расчистить полосу, осталось убрать: {}", self.task(Strip).map_or(0, |t| t.need - t.set.min(t.need))),
            w if w.thing() && self.task(w).is_some_and(|t| t.hold.iter().any(|h| h.0 == k)) && (self.near(me) || self.task(w).is_some_and(Task::found)) => format!("Отнести в самолёт: {}", list(&|t| t.hold.iter().any(|h| h.0 == k), false)),
            w if w.thing() => format!("Найти: {}", list(&|t| !t.found(), true)),
            _ => "Запустить мотор, когда все готовы к осаде".into(),
        }
    }
    /// Куда идти за этим: ближайшее нужное место, а с находкой к самолёту.
    pub fn target(&self, k: usize, me: V3) -> Cell {
        let next = self.next(k, self.near(me));
        // Нужно несколько вещей: ведём к той, что ближе.
        let of = |s: &&Spot| if next.thing() { s.what.thing() } else { s.what == next };
        let carry = next.thing() && self.task(next).is_some_and(Task::found);
        self.spots.iter().filter(|s| !carry && self.wanted(s)).filter(of).min_by(|a, b| flat(me, a.at).total_cmp(&flat(me, b.at))).map_or(self.plane, |s| s.at)
    }
    /// Нужное место, у которого человек уже стоит: в этом доме или у самого входа.
    pub fn beside(&self, c: &City, me: V3) -> Option<&Spot> {
        let house = c.place_at(world::cell(me));
        let close = |s: &&Spot| {
            let far = flat(me, s.at);
            s.what.thing() && self.wanted(s) && (far < 16.0 || far < 70.0 && house.is_some() && c.place_at(s.at) == house)
        };
        let deep = |s: &Spot| flat(me, s.at) + (level(world::cell(me)) - level(s.at)).abs() as f32 * 8.0;
        self.spots.iter().filter(close).min_by(|a, b| deep(a).total_cmp(&deep(b)))
    }
}

/// Побег этой партии. Пересчитывается, когда меняется сводка, и раз в полсекунды: доски и двери стоят в самом городе.
#[derive(Resource, Default)]
pub struct Escape {
    pub now: Option<Quest>,
    seen: Option<StoryView>,
    wait: f32,
    /// Секунд до прогрева по сводке: она меняется реже, чем идут секунды.
    warm: f32,
}
pub fn follow(s: Res<crate::session::Session>, time: Res<Time>, mut e: ResMut<Escape>) {
    let story = &s.now().story;
    e.wait -= time.delta_secs();
    if e.wait <= 0.0 || e.seen != *story {
        let news = e.seen != *story;
        let q = story.as_ref().map(|v| Quest::new(s.city(), v, s.warming()));
        let left = e.now.as_ref().map(|q| q.warm);
        (e.wait, e.seen, e.now) = (0.5, story.clone(), q);
        match (news, left, &mut e.now) {
            (false, Some(left), Some(q)) => q.warm = left,
            (true, _, Some(q)) => {
                let warm = q.warm;
                e.warm = warm;
            }
            _ => {}
        }
    }
    let (least, dt) = (e.warm - s.warming() / 100.0, time.delta_secs());
    if let Some(q) = e.now.as_mut().filter(|q| q.stage == Stage::Siege && !q.choke) {
        q.warm = (q.warm - dt).max(least).max(0.0);
    }
}

/// Докуда дошли с побегом: строка итога погибших.
pub fn reached(v: &StoryView) -> String {
    let (have, all) = v.needs.iter().fold((0, 0), |s, n| (s.0 + n.1.min(n.2), s.1 + n.2));
    match v.stage {
        Stage::Gather => format!("в самолёт поставили {have} из {all}"),
        Stage::Clear => format!("всё в самолёте, на полосе остался хлам, {} из {}", v.litter(), v.cleared.len()),
        Stage::Ready => "оставалось запустить мотор".into(),
        Stage::Siege => format!("мотор прогрелся на {}%", v.warm),
        Stage::Board | Stage::Flown => "мотор прогрелся, до самолёта не добрались".into(),
    }
}

/// Сколько до клетки по карте.
pub fn flat(a: V3, c: Cell) -> f32 {
    (a[0] - c[0] as f32 - 0.5).hypot(a[2] - c[2] as f32 - 0.5)
}
/// Этаж клетки, первый — ноль.
fn level(c: Cell) -> i32 {
    (c[1] - G - 1).div_euclid(FLOOR)
}
/// «3:20».
fn span(s: f32) -> String {
    let s = s.max(0.0).ceil() as u32;
    format!("{}:{:02}", s / 60, s % 60)
}
pub fn plural(n: u32, forms: [&'static str; 3]) -> &'static str {
    match (n % 10, n % 100) {
        (_, 11..=14) => forms[2],
        (1, _) => forms[0],
        (2..=4, _) => forms[1],
        _ => forms[2],
    }
}

/// Место словами: дом отдельно, этаж и комната отдельно.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Site {
    /// Вид дома и адрес: «панельный дом, Садовая 12».
    pub house: String,
    /// «2 этаж», «подвал». Пусто, если в доме один этаж.
    pub floor: String,
    /// «квартира 14», «кабинет». Пусто, если искать негде: гараж, заправка.
    pub door: String,
}
impl Site {
    pub fn of(c: &City, at: Cell, room: Option<citygen::Room>) -> Self {
        let (place, k) = (c.place_at(at).map(|i| &c.places[i]), level(at));
        let house = place.map_or_else(|| c.district(at[0], at[2]).to_lowercase(), |p| p.name.clone());
        let floor = place.filter(|p| p.kind != Kind::Army && (p.floors > 1 || k != 0) || k != 0).map(|p| if k >= p.floors.max(1) { "крыша".into() } else if k < 0 { "подвал".into() } else { format!("{} этаж", k + 1) }).unwrap_or_default();
        let door = match room {
            Some(citygen::Room::Flat(n)) => format!("квартира {n}"),
            _ => String::new(),
        };
        let house = match room {
            Some(citygen::Room::Hangar) => format!("ангар, {house}"),
            _ => house,
        };
        Site { house, floor, door }
    }
    /// «2 этаж, квартира 14».
    pub fn room(&self) -> String {
        [&self.floor, &self.door].into_iter().filter(|s| !s.is_empty()).map(String::as_str).collect::<Vec<_>>().join(", ")
    }
    /// Подпись на карте: этаж и дверь, а где их нет — что это за место.
    pub fn label(&self, tight: bool) -> String {
        let what = crate::session::capital(self.house.split(", ").next().unwrap_or_default());
        let all = match (self.floor.is_empty(), self.door.starts_with("квартира")) {
            (true, _) => what,
            (_, true) => self.room(),
            _ => format!("{what}, {}", self.floor),
        };
        if tight { all.replace(" этаж", " эт.").replace("квартира ", "кв. ") } else { all }
    }
    /// Дом, этаж и дверь одной строкой.
    pub fn full(&self) -> String {
        let house = crate::session::capital(&self.house);
        if self.room().is_empty() { house } else { format!("{house}, {}", self.room()) }
    }
}
impl Spot {
    /// Подсказка тому, кто уже у дома или внутри: на какой этаж и к какой двери.
    pub fn hint(&self, c: &City, me: V3) -> String {
        let here = world::cell(me);
        let (thing, s) = (self.what.name().to_lowercase(), &self.site);
        let inside = c.place_at(here).is_some() && c.place_at(here) == c.place_at(self.at);
        let up = level(self.at) - level(here);
        if flat(me, self.at) < 6.0 && up == 0 {
            return format!("Где-то здесь на полу {thing}");
        }
        let tail = |s: &str| if s.is_empty() { String::new() } else { format!(", {s}") };
        if !inside || c.places[c.place_at(here).unwrap_or(0)].kind == Kind::Army {
            return format!("Здесь {thing}: {}", if s.room().is_empty() { s.house.split(", ").next().unwrap_or_default().into() } else { s.room() });
        }
        match up {
            0 => format!("На этом этаже {thing}{}", tail(&s.door)),
            _ => {
                let n = up.unsigned_abs();
                format!("{} на {n} {}{}, там {thing}", if up > 0 { "Подняться" } else { "Спуститься" }, plural(n, ["этаж", "этажа", "этажей"]), tail(&s.door))
            }
        }
    }
}

/// Сводка партии для снимков и проверок. `far` — сколько уже сделано: 0 начало, 1 середина поисков, 2 аэродром, 3 мотор греется, 4 последняя минута.
/// Игроки: 0 — свой, 1 — товарищ.
pub fn sample(c: &City, far: u8) -> StoryView {
    use Need::*;
    let f = &c.field;
    let mut v = StoryView {
        stage: Stage::Gather,
        needs: vec![(Magneto, 0, 1), (Battery, 0, 1), (Fuel, 0, 3)],
        marks: f.relics.iter().map(|r| (r.need, r.at)).collect(),
        held: vec![],
        fitters: vec![vec![]; 3],
        found: vec![None; f.relics.len()],
        cleared: vec![false; f.junk.len()],
        walled: vec![false; f.gaps.len()],
        lamps: false,
        motor: false,
        warm: 0,
        choke: 0,
        hauled: vec![0; f.junk.len()],
        secs: None,
        far: vec![],
        flown: vec![],
    };
    let take = |v: &mut StoryView, need: Need, nth: usize, by: u8| {
        if let Some((k, r)) = f.relics.iter().enumerate().filter(|r| r.1.need == need).nth(nth) {
            v.found[k] = Some(by);
            v.marks.retain(|m| m.1 != r.at);
        }
    };
    if far >= 1 {
        take(&mut v, Battery, 0, 1);
        take(&mut v, Fuel, 0, 0);
        v.needs = vec![(Magneto, 0, 1), (Battery, 1, 1), (Fuel, 0, 3)];
        v.held = vec![(Fuel, 0, 1), (Fuel, 1, 1)];
        v.fitters[1] = vec![1];
    }
    if far >= 2 {
        take(&mut v, Magneto, 0, 0);
        take(&mut v, Fuel, 1, 1);
        v.needs = vec![(Magneto, 1, 1), (Battery, 1, 1), (Fuel, 3, 3)];
        (v.stage, v.held, v.marks) = (Stage::Clear, vec![], vec![]);
        v.fitters = vec![vec![0], vec![1], vec![0, 1]];
        v.cleared.iter_mut().step_by(2).for_each(|c| *c = true);
        v.walled[0] = true;
    }
    if far >= 3 {
        v.cleared.iter_mut().for_each(|c| *c = true);
        (v.stage, v.motor, v.warm, v.lamps) = (Stage::Siege, true, 33, true);
    }
    if far >= 4 {
        (v.warm, v.secs, v.far) = (85, Some(45), vec![(1, 38)]);
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::LazyLock;

    static CITY: LazyLock<City> = LazyLock::new(|| City::new(1));
    fn at(far: u8) -> Quest {
        Quest::new(&CITY, &sample(&CITY, far), 300.0)
    }
    fn home() -> V3 {
        world::mid(CITY.start)
    }

    /// Строка цели идёт за партией и за человеком: найти, отнести, расчистить, завести, держаться.
    #[test]
    fn goal_follows_the_match() {
        assert_eq!(at(0).goal(0, home()), "Найти: магнето, аккумулятор, бензин 0 из 3");
        assert_eq!(at(1).goal(0, home()), "Найти: магнето, бензин 2 из 3");
        assert_eq!(at(2).goal(0, home()), "Расчистить полосу, осталось убрать: 8");
        assert_eq!(at(3).goal(0, home()), "Не подпускать зомби к мотору, до взлёта 3:21");
        // Последнее уже несут: кто несёт, тому в самолёт, остальным на полосу.
        let mut v = sample(&CITY, 1);
        v.held = vec![(Need::Magneto, 1, 1), (Need::Fuel, 1, 3)];
        let q = Quest::new(&CITY, &v, 300.0);
        assert_eq!(q.goal(1, home()), "Отнести в самолёт: магнето, бензин");
        assert_eq!(q.target(1, home()), q.plane);
        assert_eq!(q.goal(0, home()), "Расчистить полосу, осталось убрать: 16");
        // Кто пришёл на аэродром с пустыми руками, тот убирает полосу, а с канистрой идёт к самолёту.
        let plane = world::mid(q.plane);
        assert_eq!(at(0).goal(0, plane), "Расчистить полосу, осталось убрать: 16");
        assert_eq!(at(1).goal(0, plane), "Отнести в самолёт: бензин");
        let mut v = sample(&CITY, 3);
        v.choke = 60;
        assert_eq!(Quest::new(&CITY, &v, 300.0).goal(0, home()), "Отогнать зомби от винта, мотор глохнет");
        (v.stage, v.choke) = (Stage::Ready, 0);
        assert_eq!(Quest::new(&CITY, &v, 300.0).goal(0, home()), "Запустить мотор, когда все готовы к осаде");
    }

    /// Стрелка ведёт к ближайшему месту, где вещь ещё лежит. Забрали — ведёт к другому, а найденного лишним не ищут.
    #[test]
    fn target_skips_taken_places() {
        let mut v = sample(&CITY, 0);
        let spot = CITY.field.relics[0].at;
        assert_eq!(at(0).target(0, world::mid(spot)), spot);
        v.found[0] = Some(1);
        v.marks.retain(|m| m.1 != spot);
        let q = Quest::new(&CITY, &v, 300.0);
        assert_ne!(q.target(0, world::mid(spot)), spot);
        assert!(q.spots.iter().any(|s| s.at == spot && s.state == State::Empty && s.by == Some(1)));
        let q = at(1);
        assert!(q.spots.iter().filter(|s| s.what == Battery).all(|s| !q.wanted(s)));
    }

    /// Вещь бросили по дороге: у неё своя метка, а прежнее место зачёркнуто.
    #[test]
    fn dropped_thing_gets_its_own_mark() {
        let mut v = sample(&CITY, 0);
        let (from, to) = (CITY.field.relics[0].at, CITY.start);
        v.found[0] = Some(0);
        v.marks[0].1 = to;
        let q = Quest::new(&CITY, &v, 300.0);
        let all: Vec<_> = q.spots.iter().filter(|s| s.what == Magneto && (s.at == from || s.at == to)).map(|s| (s.at, s.state)).collect();
        assert_eq!(all, [(from, State::Empty), (to, State::Open)]);
    }

    /// Места названы так, что дом не надо обыскивать: в многоэтажном доме всегда есть этаж, в жилом ещё и квартира.
    #[test]
    fn places_name_floor_and_door() {
        for (seed, size) in [(1, citygen::Size::Medium), (2, citygen::Size::Small), (3, citygen::Size::Large)] {
            let c = City::shared(seed, size);
            let q = Quest::new(&c, &sample(&c, 0), 300.0);
            for s in q.spots.iter().filter(|s| s.what.thing()) {
                let p = &c.places[c.place_at(s.at).expect("вещи лежат в домах")];
                assert!(p.floors < 2 || p.kind == Kind::Army || !s.site.floor.is_empty(), "{:?}", s.site);
                assert!(p.kind != Kind::Flat || s.site.door.starts_with("квартира "), "{:?}", s.site);
                assert!(!s.site.label(true).is_empty() && s.site.label(true).chars().count() <= 24, "{}", s.site.label(true));
            }
            let kinds = |w: What| q.spots.iter().filter(|s| s.what == w).count();
            assert!(THINGS.iter().all(|w| kinds(*w) >= 2) && [Engine, Gate, Breach, Lamps, Armory].iter().all(|w| kinds(*w) == 1));
        }
    }

    /// У дома подсказка называет этаж и квартиру, на лестнице — сколько подниматься, рядом — что искать.
    #[test]
    fn hint_leads_to_the_door() {
        let q = at(0);
        let s = q.spots.iter().find(|s| s.what == Magneto && s.site.door.starts_with("квартира")).expect("квартира прапорщика");
        let [x, y, z] = s.at;
        let floor = |k: i32| [x as f32 + 0.5, (G + 1 + k * FLOOR) as f32, z as f32 + 0.5];
        assert_eq!(s.hint(&CITY, world::mid(s.at)), "Где-то здесь на полу магнето");
        let k = (y - G - 1) / FLOOR;
        assert_eq!(s.hint(&CITY, floor(k + 2)), format!("Спуститься на 2 этажа, {}, там магнето", s.site.door));
        let r = CITY.places[CITY.place_at(s.at).unwrap()].r;
        let street = [x as f32, (G + 1) as f32, r.z1 as f32 + 6.0];
        assert_eq!(s.hint(&CITY, street), format!("Здесь магнето: {}", s.site.room()));
        assert_eq!(q.beside(&CITY, floor(0)).map(|s| s.at), Some(s.at));
    }

    /// Числа письма те же, что в правилах партии: список на экране ему не противоречит.
    #[test]
    fn letter_matches_the_rules() {
        let (t, r) = (&CITY.field.letter, sim::Rules::standard());
        assert_eq!(r.story.needs, [(Need::Magneto, 1), (Need::Battery, 1), (Need::Fuel, 3)]);
        assert!(t.contains("Три канистры бензина") && t.contains("Магнето.") && t.contains("Аккумулятор.") && t.contains(citygen::UNIT));
        assert_eq!((r.story.motor.warm, t.contains("пять минут")), (300.0, true));
        assert_eq!((r.story.lamps.lasts, Lamps.about().contains("пятнадцать минут")), (900.0, true));
        assert!(!t.contains('—'));
    }

    /// Итог погибших называет, на чём всё кончилось.
    #[test]
    fn summary_names_the_last_step() {
        let all = [0, 1, 2, 3].map(|k| reached(&sample(&CITY, k)));
        assert_eq!(all[..2], ["в самолёт поставили 0 из 5", "в самолёт поставили 1 из 5"]);
        assert_eq!(all[2], format!("всё в самолёте, на полосе остался хлам, 8 из {}", CITY.field.junk.len()));
        assert_eq!(all[3], "мотор прогрелся на 33%");
    }

    /// Каждая строка объясняет, зачем это: у обязательного — чего стоит, у остального — чем поможет в осаду.
    #[test]
    fn every_line_says_why() {
        for (k, w) in ALL.iter().enumerate() {
            assert!(*w as usize == k && ALL[..k].iter().all(|o| o.name() != w.name() && o.about() != w.about()));
            assert!(!w.about().is_empty() && !w.about().ends_with('.') && w.about().chars().count() < 130, "{}", w.about());
        }
        assert_eq!([1, 2, 5, 11, 21].map(|n| plural(n, ["этаж", "этажа", "этажей"])), ["этаж", "этажа", "этажей", "этажей", "этаж"]);
    }
}
