//! Состояние партии в байтах и обратно.
use crate::{Error, layout};
use horde::{Event, Flow, Horde, Trails};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use sim::{Bottle, Drop, End, Fire, Game, Item, MAX_PLAYERS, Origin, Player, Rules, Setup, Shaft, Story, Stray, Takeoff, Trap, Weather};
use std::collections::BTreeMap;
use std::hash::Hasher;
use world::*;

/// Поднимается, когда меняется смысл сохранённых чисел. Изменение полей ловится само, по раскладке.
pub const VERSION: u32 = 1;
const MAGIC: [u8; 8] = *b"NSIEGE\r\n";
/// MAGIC, версия, раскладка, сверка остального.
const HEAD: usize = 8 + 4 + 8 + 8;

/// Блоки других частей игры по имени: разум улья, клиент. Что внутри, знает только хозяин блока.
pub type Blocks = BTreeMap<String, Vec<u8>>;

/// Кто играет под этим номером в партии по сети. В раскладке файла имена типов не повторяются, а `Seat` там уже есть: место в финальной сцене.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename = "Guest")]
pub struct Seat {
    pub name: String,
    /// Постоянный номер игрока на его компьютере: по нему он получит своего человека назад.
    pub id: u64,
}

/// Что показать в списке сохранений, не загружая партию.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Meta {
    pub name: String,
    /// Секунды с начала 1970 года.
    pub at: u64,
    pub setup: Setup,
    pub lived: f64,
    pub day: u32,
    pub players: u32,
    /// Места по номерам игроков. Пусто — партия на одного.
    pub seats: Vec<Seat>,
}
impl Meta {
    pub fn new(g: &Game, name: &str, at: u64) -> Self {
        Meta { name: name.into(), at, setup: g.setup, lived: g.lived, day: g.day, players: g.players.len() as u32, seats: vec![] }
    }
}

/// При записи — ссылка на живую партию, при чтении — своё значение. Так запись и чтение описаны одной структурой.
enum Ref<'a, T> {
    Live(&'a T),
    Read(T),
}
impl<T> Ref<'_, T> {
    fn own(self) -> T {
        match self {
            Ref::Read(v) => v,
            Ref::Live(_) => unreachable!("состояние для записи не разбирают"),
        }
    }
}
impl<T: Serialize> Serialize for Ref<'_, T> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            Ref::Live(v) => v.serialize(s),
            Ref::Read(v) => v.serialize(s),
        }
    }
}
impl<'de, T: Deserialize<'de>> Deserialize<'de> for Ref<'_, T> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        T::deserialize(d).map(Ref::Read)
    }
}

#[derive(Serialize, Deserialize)]
pub(crate) struct State<'a> {
    /// Версия генератора: с другой город не строим, он всё равно не совпадёт. Первое поле: его читает `meta`.
    gen_version: u32,
    origin: Origin,
    /// Сверка файлов данных, с которыми шла партия.
    rules: u64,
    players: Ref<'a, Vec<Player>>,
    horde: Ref<'a, Horde>,
    flows: Vec<Option<Flow>>,
    // Таблицы записаны по порядку клеток: одинаковые партии дают одинаковые файлы.
    loot: Vec<(Cell, Ref<'a, Vec<Item>>)>,
    opened: Vec<Cell>,
    /// Где лежат ключи и что написано на дверях.
    keys: Vec<(Cell, Ref<'a, Vec<Cell>>)>,
    signs: Vec<(Cell, Ref<'a, String>)>,
    boards: Vec<(Cell, f32)>,
    windows: Vec<(Cell, bool)>,
    bottles: Ref<'a, Vec<Bottle>>,
    drops: Ref<'a, Vec<Drop>>,
    shafts: Ref<'a, Vec<Shaft>>,
    fires: Ref<'a, Vec<Fire>>,
    traps: Ref<'a, Vec<Trap>>,
    events: Ref<'a, Vec<Event>>,
    time: f32,
    lived: f64,
    clock: f32,
    day: u32,
    parts: Ref<'a, Vec<u32>>,
    engine: f32,
    end: Option<End>,
    flight: Option<Takeoff>,
    key_at: (usize, i32),
    rng: Ref<'a, Rng>,
    stray: Ref<'a, Stray>,
    weather: Ref<'a, Weather>,
    story: Ref<'a, Story>,
    /// Изменённые блоки города.
    blocks: Vec<(Cell, B)>,
    nav: NavPatch,
    /// Шаги от старта для клеток, которых в целом городе не было.
    links: Vec<u16>,
    /// Ящики, где записка ещё лежит.
    notes: Vec<Cell>,
}

fn sorted<K: Ord + Copy, V>(m: impl Iterator<Item = (K, V)>) -> Vec<(K, V)> {
    let mut v: Vec<(K, V)> = m.collect();
    v.sort_by_key(|x| x.0);
    v
}
fn keys<K: Ord + Copy>(m: impl Iterator<Item = K>) -> Vec<K> {
    let mut v: Vec<K> = m.collect();
    v.sort();
    v
}

impl<'a> State<'a> {
    /// Партия как есть, со всем, что в файле.
    pub(crate) fn new(g: &'a Game) -> Result<Self, Error> {
        Ok(State { flows: g.horde.flows(&g.c.w, &g.nav), ..Self::bare(g)? })
    }
    /// Без полей шагов: их дольше всего считать, и это можно сделать потом.
    fn bare(g: &'a Game) -> Result<Self, Error> {
        if !g.intact() {
            return Err(Error::Unknown("постоянная часть города"));
        }
        // Без «..»: новое поле партии не даст собрать проект, пока его не добавят сюда или явно не пропустят.
        let Game {
            setup: _, // в Meta
            origin,
            rules,
            c,
            nav,
            players,
            horde,
            loot,
            opened,
            keys: found,
            signs,
            boards,
            windows,
            bottles,
            drops,
            shafts,
            fires,
            traps,
            events,
            fx: _, // звуки и вспышки одного кадра
            time,
            lived,
            clock,
            day,
            parts,
            engine,
            end,
            flight,
            key_at,
            links,
            rng,
            stray,
            weather,
            story,
        } = g;
        Ok(State {
            gen_version: citygen::GEN,
            origin: *origin,
            rules: rules.print,
            players: Ref::Live(players),
            horde: Ref::Live(horde),
            flows: vec![],
            loot: sorted(loot.iter().map(|(k, v)| (*k, Ref::Live(v)))),
            opened: keys(opened.iter().copied()),
            keys: sorted(found.iter().map(|(k, v)| (*k, Ref::Live(v)))),
            signs: sorted(signs.iter().map(|(k, v)| (*k, Ref::Live(v)))),
            boards: sorted(boards.iter().map(|(k, v)| (*k, *v))),
            windows: sorted(windows.iter().map(|(k, v)| (*k, *v))),
            bottles: Ref::Live(bottles),
            drops: Ref::Live(drops),
            shafts: Ref::Live(shafts),
            fires: Ref::Live(fires),
            traps: Ref::Live(traps),
            events: Ref::Live(events),
            time: *time,
            lived: *lived,
            clock: *clock,
            day: *day,
            parts: Ref::Live(parts),
            engine: *engine,
            end: *end,
            flight: *flight,
            key_at: *key_at,
            rng: Ref::Live(rng),
            stray: Ref::Live(stray),
            weather: Ref::Live(weather),
            story: Ref::Live(story),
            blocks: sorted(c.w.edits.iter().map(|&k| (k, c.w.get(k)))),
            nav: nav.patch(),
            links: links[nav.base()..].to_vec(),
            notes: keys(c.notes.keys().copied()),
        })
    }

    fn players(&self) -> usize {
        match &self.players {
            Ref::Live(p) => p.len(),
            Ref::Read(p) => p.len(),
        }
    }

    /// Партия и то, совпали ли данные игры.
    fn game(self, setup: Setup, rules: Rules) -> Result<(Game, bool), Error> {
        let broken = |e: &str| Error::Broken(e.into());
        if self.gen_version != citygen::GEN {
            return Err(Error::City);
        }
        let fresh = Game::start(setup, rules).map_err(Error::Broken)?;
        if fresh.origin != self.origin {
            return Err(Error::City);
        }
        let same_rules = fresh.rules.print == self.rules;
        let Game { rules, mut c, mut nav, mut links, stray, .. } = fresh;
        for (at, b) in self.blocks {
            c.w.set(at, b);
            // Дверь открыли и закрыли: блок прежний, но клетка числится изменённой.
            c.w.edits.insert(at);
        }
        // Клиент построит город сразу в этом виде, перестраивать нечего.
        c.w.dirty.clear();
        let left: Set<Cell> = self.notes.into_iter().collect();
        c.notes.retain(|k, _| left.contains(k));
        nav.apply(self.nav).map_err(Error::Broken)?;
        links.extend(self.links);
        sim::relink(&nav, &mut links);
        let mut players = self.players.own();
        let mut horde = self.horde.own();
        if links.len() != nav.cells.len() || players.is_empty() || players.len() > MAX_PLAYERS || self.key_at.0 >= c.places.len() {
            return Err(broken("части файла не подходят друг к другу"));
        }
        horde.check(&nav, &c, players.len()).map_err(Error::Broken)?;
        horde.set_flows(&c.w, &nav, self.flows).map_err(Error::Broken)?;
        let mut parts = self.parts.own();
        if !same_rules {
            // Данные игры поправили: начатые действия ссылаются на них номерами, их нужно начать заново.
            players.iter_mut().for_each(|p| p.act = None);
            parts.resize(rules.car.len(), 0);
        }
        // Шум, которого в новых данных нет, обрывается.
        let stray = Some(self.stray.own()).filter(|s| s.fits(&rules)).unwrap_or(stray);
        let game = Game {
            setup,
            origin: self.origin,
            rules,
            c,
            nav,
            players,
            horde,
            loot: self.loot.into_iter().map(|(k, v)| (k, v.own())).collect(),
            opened: self.opened.into_iter().collect(),
            keys: self.keys.into_iter().map(|(k, v)| (k, v.own())).collect(),
            signs: self.signs.into_iter().map(|(k, v)| (k, v.own())).collect(),
            boards: self.boards.into_iter().collect(),
            windows: self.windows.into_iter().collect(),
            bottles: self.bottles.own(),
            drops: self.drops.own(),
            shafts: self.shafts.own(),
            fires: self.fires.own(),
            traps: self.traps.own(),
            events: self.events.own(),
            fx: vec![],
            time: self.time,
            lived: self.lived,
            clock: self.clock,
            day: self.day,
            parts,
            engine: self.engine,
            end: self.end,
            flight: self.flight,
            key_at: self.key_at,
            links,
            rng: self.rng.own(),
            stray,
            weather: self.weather.own(),
            story: self.story.own(),
        };
        Ok((game, same_rules))
    }
}

/// FNV-1a по байтам: ловит обрезанный и испорченный файл.
pub(crate) fn sum(b: &[u8]) -> u64 {
    let mut d = Digest::default();
    d.write(b);
    d.finish()
}
/// Сверка раскладки всего, что лежит в файле.
fn print() -> u64 {
    sum(layout().as_bytes())
}

/// Партия, снятая для записи. Снимают её между шагами за несколько миллисекунд, а в байты файла её превращает другой поток:
/// партия в это время идёт дальше.
pub struct Draft {
    /// Описание, блоки и состояние, где полей шагов ещё нет.
    body: Vec<u8>,
    /// Где в `body` их место.
    at: usize,
    trails: Trails,
}
fn bytes(v: &impl Serialize) -> Result<Vec<u8>, Error> {
    postcard::to_stdvec(v).map_err(|e| Error::Broken(e.to_string()))
}
impl Draft {
    /// blocks — что добавили разум улья и клиент.
    pub fn new(g: &Game, meta: &Meta, blocks: &Blocks) -> Result<Self, Error> {
        let s = State::bare(g)?;
        // Перед полями шагов лежат эти поля `State`, по порядку.
        let at = bytes(&(meta, blocks, s.gen_version, &s.origin, s.rules, &s.players, &s.horde))?.len();
        Ok(Draft { body: bytes(&(meta, blocks, &s))?, at, trails: g.horde.trails(&g.c.w, &g.nav) })
    }
    /// Файл сохранения.
    pub fn file(self) -> Result<Vec<u8>, Error> {
        let flows = bytes(&self.trails.flows())?;
        // Пустой список — один байт.
        debug_assert_eq!(self.body[self.at], 0);
        Ok(seal([&self.body[..self.at], &flows, &self.body[self.at + 1..]].concat()))
    }
}
/// Партия в байтах файла сразу.
pub fn pack(g: &Game, meta: &Meta, blocks: &Blocks) -> Result<Vec<u8>, Error> {
    Draft::new(g, meta, blocks)?.file()
}
fn seal(body: Vec<u8>) -> Vec<u8> {
    let mut out = Vec::with_capacity(HEAD + body.len());
    out.extend(MAGIC);
    out.extend(VERSION.to_le_bytes());
    out.extend(print().to_le_bytes());
    out.extend(sum(&body).to_le_bytes());
    out.extend(body);
    out
}

/// Проверенное содержимое файла.
fn body(file: &[u8]) -> Result<&[u8], Error> {
    let Some((head, body)) = file.split_at_checked(HEAD).filter(|x| x.0.starts_with(&MAGIC)) else { return Err(Error::Foreign) };
    let int = |a: usize| u64::from_le_bytes(head[a..a + 8].try_into().expect("восемь байт"));
    let version = u32::from_le_bytes(head[8..12].try_into().expect("четыре байта"));
    if version != VERSION || int(12) != print() {
        return Err(Error::Version);
    }
    if int(20) != sum(body) {
        return Err(Error::Broken("сверка не совпала".into()));
    }
    Ok(body)
}

/// Описание сохранения без загрузки партии. Партию из города прошлой версии игры не открыть, об этом сказано сразу.
pub fn meta(file: &[u8]) -> Result<Meta, Error> {
    // За описанием и блоками идёт состояние, а в нём первой — версия генератора.
    let ((meta, _, made), _): ((Meta, Blocks, u32), _) = postcard::take_from_bytes(body(file)?).map_err(|e| Error::Broken(e.to_string()))?;
    if made == citygen::GEN { Ok(meta) } else { Err(Error::City) }
}

/// Партия из байтов. rules — данные игры, обычно `Rules::standard()`; если они с тех пор изменились, партия идёт по новым.
pub fn unpack(file: &[u8], rules: Rules) -> Result<(Game, Meta, Blocks), Error> {
    unpack_with(file, rules).map(|(game, _, meta, blocks)| (game, meta, blocks))
}
/// То же и совпали ли данные игры с теми, что были при записи.
pub(crate) fn unpack_with(file: &[u8], rules: Rules) -> Result<(Game, bool, Meta, Blocks), Error> {
    let (meta, blocks, state): (Meta, Blocks, State) = postcard::from_bytes(body(file)?).map_err(|e| Error::Broken(e.to_string()))?;
    if !meta.seats.is_empty() && meta.seats.len() != state.players() {
        return Err(Error::Broken("мест больше или меньше, чем людей".into()));
    }
    let (game, same) = state.game(meta.setup, rules)?;
    Ok((game, same, meta, blocks))
}

/// Сверка всего состояния партии, до последнего поля.
pub(crate) fn full(g: &Game) -> Result<u64, Error> {
    postcard::to_stdvec(&State::new(g)?).map(|b| sum(&b)).map_err(|e| Error::Broken(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Сохранение из города прошлой версии видно в списке как непригодное, а не падает при загрузке.
    #[test]
    fn old_city_is_refused_at_once() {
        let g = Game::new(3);
        let (blocks, m) = (Blocks::from([("hive".to_string(), vec![1, 2, 3])]), Meta::new(&g, "", 7));
        let file = pack(&g, &m, &blocks).unwrap();
        assert_eq!(meta(&file), Ok(m.clone()));
        let old = State { gen_version: citygen::GEN - 1, ..State::new(&g).unwrap() };
        let body = postcard::to_stdvec(&(&m, &blocks, old)).unwrap();
        let mut file = file[..HEAD - 8].to_vec();
        file.extend(sum(&body).to_le_bytes());
        file.extend(body);
        assert_eq!(meta(&file), Err(Error::City));
        assert_eq!(unpack(&file, Rules::standard()).err(), Some(Error::City));
    }
}
