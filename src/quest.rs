//! Побег глазами клиента: что нужно, где искать, что уже сделано и кем. Здесь состояние и слова,
//! рисуют их `list` (письмо, список, строка цели) и `marks` (метки на карте).
//! Откуда берётся состояние, знает только `session`.
use citygen::{City, Kind};
use std::collections::HashSet;
use world::{Cell, FLOOR, G, V3, World};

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
    Spare,
    Armory,
}
use What::*;
pub const ALL: [What; 10] = [Magneto, Battery, Fuel, Strip, Engine, Gate, Breach, Lamps, Spare, Armory];
/// Что приносят к самолёту.
pub const THINGS: [What; 3] = [Magneto, Battery, Fuel];

impl What {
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
            Spare => "Лишний бензин",
            Armory => "Вскрыть оружейную",
        }
    }
    /// Зачем это и чего будет стоить.
    pub fn about(self) -> &'static str {
        match self {
            Magneto => "Без него в моторе нет искры. Прапорщик Лизун снял его, чтобы самолёт не угнали, и спрятал в городе",
            Battery => "Крутит стартёр. Тяжёлый: с ним далеко не убежать, поэтому сначала разведайте дорогу",
            Fuel => "Канистры тяжёлые, за один раз все не унести. Можно носить по одной и складывать у самолёта",
            Strip => "Брёвна растаскивают руками. Стук слышат зомби вокруг, поэтому сначала оглядитесь",
            Engine => "Холодный мотор греется несколько минут и ревёт на весь город. Запускайте, когда всё готово: зомби придут отовсюду",
            Gate => "Пока доски на воротах целы, зомби через них не пройдут",
            Breach => "Вместе с воротами оставляет зомби один путь: по полосе",
            Lamps => "Ночью видно тех, кто идёт по полосе, за сорок метров. Генератору нужен бензин, и его слышно",
            Spare => "Если мотор заглохнет, хватит на вторую попытку",
            Armory => "Внутри автоматы, пулемёт и гранаты. Двери заперты, ломать их долго и громко",
        }
    }
}

/// Что с местом.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum State {
    /// Ещё не смотрели или не сделали.
    Open,
    /// Проверено, пусто.
    Empty,
    /// Забрали, убрали, сделали.
    Done,
}

/// Место из списка.
#[derive(Clone, PartialEq, Debug)]
pub struct Spot {
    pub what: What,
    pub at: Cell,
    pub state: State,
    /// Кто здесь был: номер игрока.
    pub by: Option<usize>,
    /// Комната словами, если её мало назвать этажом и квартирой: «кабинет начальника».
    pub room: Option<String>,
}

/// Строка списка.
#[derive(Clone, PartialEq, Debug)]
pub struct Task {
    pub what: What,
    pub need: u32,
    /// Найдено, вместе с тем, что уже стоит на месте.
    pub got: u32,
    /// Стоит в самолёте, убрано, сделано.
    pub set: u32,
    /// У кого сейчас на руках и сколько.
    pub hold: Vec<(usize, u32)>,
    /// Кто поставил, убрал или сделал.
    pub by: Vec<usize>,
}
impl Task {
    pub fn done(&self) -> bool {
        self.set >= self.need
    }
    fn found(&self) -> bool {
        self.got.max(self.set) >= self.need
    }
    /// «2 из 4», когда нужно больше одного.
    pub fn count(&self) -> Option<String> {
        (self.need > 1).then(|| format!("{} из {}", if self.what.thing() { self.got.max(self.set) } else { self.set }.min(self.need), self.need))
    }
}

/// Записка по делу: найденную видят все.
#[derive(Clone, PartialEq, Debug)]
pub struct Note {
    pub text: String,
    pub at: Option<Cell>,
    pub by: Option<usize>,
}

/// Что происходит с мотором.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Motor {
    #[default]
    Cold,
    /// Греется: сколько секунд осталось.
    Warm(f32),
    /// Можно взлетать.
    Hot,
}

/// Весь побег. Один на партию: что отметил один, видят все.
#[derive(Clone, PartialEq, Debug)]
pub struct Quest {
    pub tasks: Vec<Task>,
    pub spots: Vec<Spot>,
    pub notes: Vec<Note>,
    pub motor: Motor,
    pub plane: Cell,
    /// Концы полосы.
    pub runway: [Cell; 2],
}

impl Quest {
    pub fn task(&self, w: What) -> Option<&Task> {
        self.tasks.iter().find(|t| t.what == w)
    }
    /// Искать ли это место ещё: вещь нужна, а здесь не смотрели. У остального важно только, сделано ли.
    pub fn wanted(&self, s: &Spot) -> bool {
        s.state == State::Open && self.task(s.what).is_none_or(|t| if s.what.thing() { !t.found() } else { !t.done() })
    }
    /// Обязательное, за что браться сейчас. Вещи раньше полосы: с пустыми руками на аэродроме делать нечего,
    /// но тому, кто уже там, ближе полоса.
    pub fn next(&self, near: bool) -> Option<What> {
        let open = |w: What| self.task(w).is_some_and(|t| !t.done());
        let seek = THINGS.into_iter().find(|w| self.task(*w).is_some_and(|t| !t.found()));
        let carry = THINGS.into_iter().find(|w| open(*w));
        let strip = Some(Strip).filter(|w| open(*w));
        let first = if near { strip.or(seek) } else { seek.or(carry).or(strip) };
        first.or(carry).or(Some(Engine)).filter(|_| self.motor == Motor::Cold)
    }
    /// Рядом ли аэродром.
    pub fn near(&self, me: V3) -> bool {
        flat(me, self.plane) < 110.0
    }
    /// Что делать сейчас, одной строкой.
    pub fn goal(&self, me: V3) -> String {
        match self.motor {
            Motor::Warm(left) => return format!("Не подпускать зомби к мотору, ещё {}", span(left)),
            Motor::Hot => return "Всем к самолёту, пора взлетать".into(),
            Motor::Cold => {}
        }
        let list = |of: &dyn Fn(&Task) -> bool, count: bool| {
            let all: Vec<String> = self.tasks.iter().filter(|t| t.what.thing() && of(t)).map(|t| t.count().filter(|_| count).map_or(t.what.name().to_lowercase(), |n| format!("{} {n}", t.what.name().to_lowercase()))).collect();
            all.join(", ")
        };
        match self.next(self.near(me)) {
            Some(Strip) => {
                let left = self.task(Strip).map_or(0, |t| t.need - t.set.min(t.need));
                format!("Расчистить полосу, осталось {left} {}", plural(left, ["завал", "завала", "завалов"]))
            }
            Some(Engine) | None => "Запустить мотор, когда все готовы к осаде".into(),
            Some(w) if self.task(w).is_some_and(|t| t.found()) => format!("Отнести к самолёту: {}", list(&|t| !t.done(), false)),
            Some(_) => format!("Найти: {}", list(&|t| !t.found(), true)),
        }
    }
    /// Куда идти за этим: ближайшее место, где ещё не смотрели, а с находкой к самолёту.
    pub fn target(&self, me: V3) -> Cell {
        let near = self.near(me);
        let Some(next) = self.next(near) else { return self.plane };
        // Нужно несколько вещей: ведём к той, что ближе.
        let of = |s: &&Spot| if next.thing() { s.what.thing() } else { s.what == next };
        self.spots.iter().filter(|s| self.wanted(s)).filter(of).min_by(|a, b| flat(me, a.at).total_cmp(&flat(me, b.at))).map_or(self.plane, |s| s.at)
    }
    /// Непроверенное место, у которого человек уже стоит: в этом доме или у самого входа.
    pub fn beside(&self, c: &City, me: V3) -> Option<&Spot> {
        let house = c.place_at(world::cell(me));
        let close = |s: &&Spot| {
            let far = flat(me, s.at);
            s.what.thing() && self.wanted(s) && (far < 14.0 || far < 70.0 && house.is_some() && c.place_at(s.at) == house)
        };
        let deep = |s: &Spot| flat(me, s.at) + (level(world::cell(me)) - level(s.at)).abs() as f32 * 8.0;
        self.spots.iter().filter(close).min_by(|a, b| deep(a).total_cmp(&deep(b)))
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
fn cans(n: u32) -> String {
    const ALL: [&str; 11] = ["ни одной", "одна", "две", "три", "четыре", "пять", "шесть", "семь", "восемь", "девять", "десять"];
    ALL.get(n as usize).map_or(n.to_string(), |s| s.to_string()) + " " + plural(n, ["канистра", "канистры", "канистр"])
}

/// Место словами: дом отдельно, этаж и квартира отдельно.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Room {
    /// Вид дома и адрес: «панельный дом, Садовая 12».
    pub house: String,
    /// «2 этаж, квартира 14». Пусто, если дом в один этаж.
    pub room: String,
    floor: i32,
}
impl Room {
    pub fn of(c: &City, s: &Spot) -> Self {
        let place = c.place_at(s.at).map(|i| &c.places[i]);
        let floor = level(s.at);
        let base = place.is_some_and(|p| p.kind == Kind::Army);
        let mut room = vec![];
        if let Some(p) = place.filter(|p| !base && (p.floors > 1 || floor != 0)) {
            room.push(if floor >= p.floors { "крыша".into() } else if floor < 0 { "подвал".into() } else { format!("{} этаж", floor + 1) });
        }
        room.extend(s.room.clone().or_else(|| flat_at(&c.w, c, s.at).map(|n| format!("квартира {n}"))));
        Room { house: place.map_or_else(|| c.district(s.at[0], s.at[2]).into(), |p| p.name.clone()), room: room.join(", "), floor }
    }
    /// Для тесной карты на телефоне.
    pub fn short(&self) -> String {
        self.room.replace(" этаж", " эт.").replace("квартира ", "кв. ")
    }
    /// Дом, этаж и квартира одной строкой.
    pub fn full(&self) -> String {
        let house = crate::session::capital(&self.house);
        if self.room.is_empty() { house } else { format!("{house}, {}", self.room) }
    }
    /// Подсказка тому, кто уже у дома или внутри: на какой этаж и к какой двери.
    pub fn hint(&self, c: &City, s: &Spot, me: V3) -> String {
        let here = world::cell(me);
        let thing = s.what.name().to_lowercase();
        let inside = c.place_at(here).is_some() && c.place_at(here) == c.place_at(s.at);
        if !inside {
            return if self.room.is_empty() { format!("Здесь может быть {thing}") } else { format!("Здесь может быть {thing}: {}", self.room) };
        }
        let up = self.floor - level(here);
        let door = self.room.split_once(", ").map_or("", |r| r.1);
        let tail = if door.is_empty() { String::new() } else { format!(", {door}") };
        match up {
            0 if flat(me, s.at) < 4.5 => format!("Ищите в этой комнате: {thing}"),
            0 => format!("На этом этаже{tail}: {thing}"),
            _ => {
                let n = up.unsigned_abs();
                format!("{} на {n} {}{tail}: {thing}", if up > 0 { "Подняться" } else { "Спуститься" }, plural(n, ["этаж", "этажа", "этажей"]))
            }
        }
    }
}

/// Номер квартиры, в которой лежит клетка: идём по комнатам до входной двери. None — это не квартира:
/// коридор с несколькими дверями, склад, улица.
fn flat_at(w: &World, c: &City, at: Cell) -> Option<u32> {
    /// Больше любой квартиры.
    const MOST: usize = 900;
    let y = G + 1 + level(at) * FLOOR;
    let start = [at[0], y, at[2]];
    let (mut seen, mut queue, mut found) = (HashSet::from([start]), vec![start], None);
    while let Some(q) = queue.pop() {
        for (x, z) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let n = [q[0] + x, y, q[2] + z];
            if let Some(k) = c.flats.get(&n) {
                if found.is_some_and(|f| f != *k) {
                    return None;
                }
                found = Some(*k);
            } else if w.get(n).pass() && seen.insert(n) {
                queue.push(n);
            }
        }
        if seen.len() > MOST {
            return None;
        }
    }
    found
}

/// Письмо, с которого начинается партия. Числа и сторона света настоящие, из этой партии.
pub fn letter(c: &City, q: &Quest) -> String {
    let fuel = q.task(Fuel).map_or(4, |t| t.need);
    let (x, z) = (q.plane[0] - c.start[0], q.plane[2] - c.start[2]);
    let side = match (x.abs() > z.abs(), x > 0, z > 0) {
        (true, true, _) => "к востоку",
        (true, false, _) => "к западу",
        (_, _, true) => "к югу",
        _ => "к северу",
    };
    format!(
        "Сосед, это Лунин Аркадий с первого этажа, у которого вечно куртка на перилах сохла.\n\
         Ворота из города заварили, сам ходил смотреть. Зато в части {}, это {side} отсюда, стоит Ан-2, борт 41. \
         Я на таком двадцать лет поля опылял. Он целый, только пустой. Нужно вот что:\n\
         \x20   1. Магнето. Прапорщик Лизун снял и унёс, чтобы не угнали.\n\
         \x20   2. Аккумулятор, один.\n\
         \x20   3. Бензин, {}.\n\
         Где это может лежать, я отметил на твоей карте. Пустые места вычёркивай.\n\
         Полосу солдаты завалили брёвнами, растащи. И грей мотор до конца, холодный он от земли не оторвётся. \
         Ревёт так, что сбежится весь город, так что приготовься заранее.\n\
         Я бы сам, да ногу сломал на лестнице. Лети. Если увидишь с воздуха мой балкон, помаши.\n\
         А. Лунин",
        citygen::UNIT,
        cans(fuel),
    )
}

/// Побег, расставленный по настоящим ящикам города: для снимков экрана и проверок. `far` — сколько уже сделано:
/// 0 начало, 1 середина поисков, 2 аэродром, 3 мотор греется.
pub fn sample(c: &City, far: u8) -> Quest {
    let base = c.places.iter().find(|p| p.kind == Kind::Army).map_or(citygen::Rect::new(0, 0, 60, 60), |p| p.r);
    let y = G + 1;
    // По ящику на дом, дома разные и подальше друг от друга.
    let mut used: Vec<Cell> = vec![];
    let mut find = |kinds: &[Kind], n: usize, tall: bool| -> Vec<Cell> {
        let mut out = vec![];
        for b in c.boxes.iter().filter(|b| kinds.contains(&b.1) && (!tall || b.0[1] > G + 1 + FLOOR)) {
            if out.len() < n && used.iter().all(|u| (u[0] - b.0[0]).abs() + (u[2] - b.0[2]).abs() > 90) {
                used.push(b.0);
                out.push(b.0);
            }
        }
        out
    };
    let mut spots: Vec<Spot> = vec![];
    let mut add = |what: What, all: Vec<Cell>| spots.extend(all.into_iter().map(|at| Spot { what, at, state: State::Open, by: None, room: None }));
    add(Magneto, [find(&[Kind::Flat], 1, true), find(&[Kind::Factory, Kind::Service], 2, false)].concat());
    add(Battery, find(&[Kind::Garage, Kind::Service, Kind::Gas, Kind::Village], 3, false));
    add(Fuel, find(&[Kind::Gas, Kind::Garage, Kind::Factory, Kind::Market, Kind::Village], 4, false));
    let (x, z) = ((base.x0 + base.x1) / 2, (base.z0 + base.z1) / 2);
    // Полоса вдоль длинной стороны части, на той её стороне, что ближе к середине мира.
    let (long, half) = (base.w() >= base.d(), 85);
    let off = if long { base.z1 + 14 } else { base.x1 + 14 };
    let on = |k: i32| if long { [(x + k).clamp(8, world::NX - 9), y, off.min(world::NZ - 9)] } else { [off.min(world::NX - 9), y, (z + k).clamp(8, world::NZ - 9)] };
    let plane = on(-half + 8);
    add(Strip, [-40, -8, 26, 58].map(on).to_vec());
    add(Engine, vec![plane]);
    for (what, u, v) in [(Gate, 0.5, 0.0), (Breach, 0.62, 1.0), (Lamps, 0.85, 0.3), (Armory, 0.78, 0.9)] {
        add(what, vec![[base.x0 + (base.w() as f32 * u) as i32, y, base.z0 + (base.d() as f32 * v) as i32]]);
    }
    let task = |what: What, need: u32| Task { what, need, got: 0, set: 0, hold: vec![], by: vec![] };
    let tasks = [(Magneto, 1), (Battery, 1), (Fuel, 4), (Strip, 4), (Engine, 1), (Gate, 1), (Breach, 1), (Lamps, 1), (Spare, 1), (Armory, 1)].map(|t| task(t.0, t.1)).to_vec();
    let mut q = Quest { tasks, spots, notes: vec![], motor: Motor::Cold, plane, runway: [on(-half), on(half)] };
    fn set(q: &mut Quest, what: What, got: u32, set: u32, hold: Vec<(usize, u32)>, by: Vec<usize>) {
        let t = q.tasks.iter_mut().find(|t| t.what == what).expect("строка есть");
        (t.got, t.set, t.hold, t.by) = (got, set, hold, by);
    }
    fn mark(q: &mut Quest, what: What, k: usize, state: State, by: usize) {
        if let Some(s) = q.spots.iter_mut().filter(|s| s.what == what).nth(k) {
            (s.state, s.by) = (state, Some(by));
        }
    }
    if far >= 1 {
        set(&mut q, Fuel, 2, 0, vec![(0, 1), (1, 1)], vec![]);
        set(&mut q, Battery, 1, 1, vec![], vec![1]);
        for (w, k, s, by) in [(Magneto, 1, State::Empty, 1), (Battery, 0, State::Done, 1), (Fuel, 0, State::Done, 0), (Fuel, 1, State::Empty, 0)] {
            mark(&mut q, w, k, s, by);
        }
        let at = q.spots.iter().find(|s| s.what == Magneto).map(|s| s.at);
        q.notes.push(Note { text: "«Валя, если придут из части за железкой, не отдавай. Лежит дома, где и вся моя рыбалка. Без неё самолёт просто мебель. Лизун».".into(), at, by: Some(1) });
    }
    if far >= 2 {
        set(&mut q, Magneto, 1, 1, vec![], vec![0]);
        set(&mut q, Fuel, 4, 4, vec![], vec![0, 1]);
        set(&mut q, Strip, 0, 2, vec![], vec![0, 1]);
        set(&mut q, Gate, 0, 1, vec![], vec![1]);
        for (w, k, by) in [(Magneto, 0, 0), (Fuel, 2, 1), (Strip, 0, 0), (Strip, 1, 1), (Gate, 0, 1)] {
            mark(&mut q, w, k, State::Done, by);
        }
    }
    if far >= 3 {
        set(&mut q, Strip, 0, 4, vec![], vec![0, 1]);
        (2..4).for_each(|k| mark(&mut q, Strip, k, State::Done, 0));
        q.motor = Motor::Warm(199.4);
    }
    q
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::LazyLock;

    static CITY: LazyLock<City> = LazyLock::new(|| City::new(1));
    fn feet(c: Cell) -> V3 {
        world::mid(c)
    }

    /// Строка цели идёт за партией: найти, отнести, расчистить, завести, держаться.
    #[test]
    fn goal_follows_the_match() {
        let c = &*CITY;
        let home = feet(c.start);
        let of = |far: u8| sample(c, far);
        assert_eq!(of(0).goal(home), "Найти: магнето, аккумулятор, бензин 0 из 4");
        assert_eq!(of(1).goal(home), "Найти: магнето, бензин 2 из 4");
        assert_eq!(of(2).goal(home), "Расчистить полосу, осталось 2 завала");
        assert_eq!(of(3).goal(home), "Не подпускать зомби к мотору, ещё 3:20");
        // Всё нашли, но ещё несут.
        let mut q = of(2);
        q.tasks[0].set = 0;
        assert_eq!(q.goal(home), "Отнести к самолёту: магнето");
        assert_eq!(q.target(home), q.plane);
        // Кто уже на аэродроме, занимается полосой.
        assert_eq!(of(0).goal(feet(of(0).plane)), "Расчистить полосу, осталось 4 завала");
        let mut q = of(3);
        q.motor = Motor::Cold;
        assert_eq!(q.goal(home), "Запустить мотор, когда все готовы к осаде");
        q.motor = Motor::Hot;
        assert_eq!(q.goal(home), "Всем к самолёту, пора взлетать");
    }

    /// Стрелка ведёт к ближайшему месту, где ещё не смотрели, а не к пустому.
    #[test]
    fn target_skips_checked_places() {
        let c = &*CITY;
        let mut q = sample(c, 0);
        let at = q.spots[1].at;
        assert_eq!(q.target(feet(at)), at);
        q.spots[1].state = State::Empty;
        assert_ne!(q.target(feet(at)), at);
        assert!(!q.wanted(&q.spots[1]));
        // Лишнего не ищут: аккумулятор уже есть.
        let q = sample(c, 1);
        assert!(q.spots.iter().filter(|s| s.what == Battery).all(|s| !q.wanted(s)));
    }

    /// Квартиру называем верно: до её двери от вещи можно дойти, не выходя из квартиры.
    #[test]
    fn flats_are_named() {
        let c = &*CITY;
        let (mut all, mut named) = (0, 0);
        for b in c.boxes.iter().filter(|b| b.1 == Kind::Flat).step_by(7) {
            all += 1;
            let Some(n) = flat_at(&c.w, c, b.0) else { continue };
            named += 1;
            let door = c.flats.iter().filter(|f| *f.1 == n && c.place_at(*f.0) == c.place_at(b.0)).map(|f| *f.0).next().expect("дверь этой квартиры в этом же доме");
            assert_eq!(level(door), level(b.0), "квартира {n} на другом этаже");
            assert!((door[0] - b.0[0]).abs() + (door[2] - b.0[2]).abs() < 60);
        }
        assert!(all > 100 && named * 10 > all * 7, "названо {named} из {all}");
    }

    /// У дома подсказка называет этаж и квартиру, на лестнице — сколько ещё подниматься, в комнате — что искать.
    #[test]
    fn hint_leads_to_the_door() {
        let c = &*CITY;
        let q = sample(c, 0);
        let s = &q.spots[0];
        let r = Room::of(c, s);
        assert!(r.room.contains("этаж, квартира "), "{r:?}");
        assert!(r.short().contains("эт., кв. ") && r.full().ends_with(&r.room));
        let street = [s.at[0] as f32, (G + 1) as f32, c.places[c.place_at(s.at).unwrap()].r.z1 as f32 + 3.0];
        assert_eq!(r.hint(c, s, street), format!("Здесь может быть магнето: {}", r.room));
        let below = [s.at[0] as f32, (G + 1) as f32, s.at[2] as f32];
        let up = level(s.at) as u32;
        assert!(r.hint(c, s, below).starts_with(&format!("Подняться на {up} {}, квартира ", plural(up, ["этаж", "этажа", "этажей"]))), "{}", r.hint(c, s, below));
        assert_eq!(r.hint(c, s, feet(s.at)), "Ищите в этой комнате: магнето");
        assert_eq!(q.beside(c, below).map(|s| s.at), Some(s.at));
    }

    /// В письме настоящие числа, и список в нём тот же, что потом на экране.
    #[test]
    fn letter_matches_the_list() {
        let c = &*CITY;
        let mut q = sample(c, 0);
        q.tasks[2].need = 6;
        let t = letter(c, &q);
        assert!(t.contains("шесть канистр") && t.contains(citygen::UNIT) && THINGS.iter().all(|w| t.contains(w.name())), "{t}");
        // Почерк: длинное тире и кавычки из учебника в записке соседа ни к чему.
        assert!(!t.contains('—') && t.lines().last() == Some("А. Лунин"));
    }

    /// Каждая строка объясняет, зачем это: у обязательного — чего стоит, у остального — чем поможет в осаду.
    #[test]
    fn every_line_says_why() {
        for (k, w) in ALL.iter().enumerate() {
            assert!(ALL[..k].iter().all(|o| o.name() != w.name() && o.about() != w.about()));
            assert!(!w.about().is_empty() && !w.about().ends_with('.') && w.about().chars().count() < 150, "{}", w.about());
        }
        assert_eq!([1, 2, 5, 11, 21].map(|n| plural(n, ["завал", "завала", "завалов"])), ["завал", "завала", "завалов", "завалов", "завал"]);
    }
}
