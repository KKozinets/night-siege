//! Правила игры: выжившие (до `MAX_PLAYERS` в кооперативе), их вещи, движение, потребности, шум.
//! Город строит `citygen`, тела улья живут в `horde`, стратегию улья решает `hive`.
//! Числа баланса лежат в data/*.ron (см. `rules`).
mod arms;
mod away;
mod bars;
mod bombs;
pub mod bot;
mod deeds;
mod flight;
mod hands;
mod health;
mod item;
mod loot;
mod mode;
mod needs;
mod keys;
mod player;
mod revive;
pub mod pilot;
pub mod rules;
pub mod scout;
mod shelter;
mod story;
mod stray;
pub mod survey;
mod ways;
mod weather;

pub use horde::{BREEDS, Body, Breed, Clue, Event, Group, Horde, Mode, Task, ledge};
pub use arms::{Blow, Shaft, Touch, Zone, lands, touch};
pub use bombs::{Bottle, Fire, Trap};
pub use deeds::foresee;
pub use flight::{BAR, BARS, SKIP, STAY, Seat, Takeoff};
pub use health::{Cause, Health, Hurt, Part, Wound};
pub use item::{ALL_ITEMS, CELLS, Drop, ITEMS, Item, Pile, ROW, Thing};
pub use mode::{AIMS, Aim, DIFFICULTIES, Difficulty, Fate, Origin, Setup, Summary, span};
pub use needs::Sleep;
pub use player::{Act, Job, Made, Player, hop, walk};
pub use rules::{Rules, Sound};
pub use story::{Haul, Stage, Story, StoryView, item_of};
pub use ways::{By, Gate, relink};
pub use stray::Stray;
pub use weather::{Air, Sky, Weather, open_sky, sheds};

use citygen::City;
pub use citygen::{SIZES, Size};
use horde::{Env, Human};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use world::*;

/// Сколько людей может быть в одной партии.
pub const MAX_PLAYERS: usize = 4;
/// Секунд на игровой час при обычной длине суток. На неё рассчитаны числа в data/*.ron; в партии — `Setup::hour`.
pub const HOUR: f32 = 50.0;

/// Что игрок делает в этот кадр. По сети передаётся именно это.
#[derive(Clone, Copy, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct Input {
    /// Вправо и вперёд, от -1 до 1.
    pub go: [f32; 2],
    pub yaw: f32,
    pub pitch: f32,
    pub run: bool,
    pub crouch: bool,
    pub jump: bool,
    /// Удерживается «использовать».
    pub hold: bool,
    pub press: bool,
    pub attack: bool,
    pub throw: bool,
    pub board: bool,
    pub light: bool,
    /// Съесть, выпить, применить лекарство или взять в руки.
    pub item: Option<Item>,
    /// Взяться за ячейку нижнего ряда.
    pub slot: Option<u8>,
    /// Переложить из ячейки в ячейку столько штук.
    pub shift: Option<(u8, u8, u32)>,
    /// Из какой ячейки item, drop и scrap. Если там уже другое, ничего не происходит. Без ячейки вещь ищется сама.
    pub from: Option<u8>,
    /// Ползти.
    pub crawl: bool,
    /// Лечь спать. Разбудит любое действие.
    pub sleep: bool,
    /// Положить на землю столько штук.
    pub drop: Option<(Item, u32)>,
    /// Уничтожить столько штук: их уже никто не поднимет.
    pub scrap: Option<(Item, u32)>,
    /// Перезарядить или убрать осечку.
    pub reload: bool,
    /// Подорвать свои заряды с пульта.
    pub trigger: bool,
    /// Взяться за дверь другим способом.
    pub switch: bool,
    /// Целиться: стрелковое поднимают к глазам, пока держат.
    pub aim: bool,
}
impl Input {
    /// Ничего не делать и смотреть туда же, куда смотрел.
    pub fn idle(p: &Player) -> Self {
        Input { yaw: p.yaw, pitch: p.pitch, ..Default::default() }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum End {
    /// Выбрались из города: улетели или уехали.
    Won,
    /// Схвачены все.
    Taken,
}

pub struct Game {
    pub setup: Setup,
    /// Каким город был построен: по нему узнают свой город сеть, сохранение и повтор.
    pub origin: Origin,
    /// Данные игры с поправкой на сложность партии.
    pub rules: Rules,
    pub c: City,
    pub nav: Nav,
    /// Номер игрока — место в списке, игроки из списка не удаляются.
    pub players: Vec<Player>,
    pub horde: Horde,
    pub loot: Map<Cell, Vec<Item>>,
    /// Обысканные ящики.
    pub opened: Set<Cell>,
    /// Ключи: ящик или коврик, где они лежат, и нижние клетки дверей, к которым подходят. Знает только сервер.
    pub keys: Map<Cell, Vec<Cell>>,
    /// Записки на дверях квартир.
    pub signs: Map<Cell, String>,
    /// Прочность заколоченных и запертых дверей.
    pub boards: Map<Cell, f32>,
    /// Окна, которые били или заколачивали: нижняя клетка и цело ли стекло под досками.
    pub windows: Map<Cell, bool>,
    pub bottles: Vec<Bottle>,
    /// Вещи на земле.
    pub drops: Vec<Drop>,
    /// Стрелы и болты в полёте.
    pub shafts: Vec<Shaft>,
    pub fires: Vec<Fire>,
    pub traps: Vec<Trap>,
    /// Для разума улья: что узнали тела. Забирает hive.
    pub events: Vec<Event>,
    /// Для графики и звука: что случилось за кадр. Забирает клиент.
    pub fx: Vec<(Fx, V3)>,
    pub time: f32,
    /// Прожитое время в секундах: счётчик на экране, итог и рекорд. Точное и через сутки игры, в отличие от `time`.
    pub lived: f64,
    /// Часы: 0..24.
    pub clock: f32,
    /// День по игровому календарю, счёт с первого.
    pub day: u32,
    /// Сколько каждой детали из `rules.car` уже стоит в машине.
    pub parts: Vec<u32>,
    pub engine: f32,
    pub end: Option<End>,
    /// Самолёт взлетел: идёт финальная сцена.
    pub flight: Option<Takeoff>,
    /// Где ключи: здание и этаж.
    pub key_at: (usize, i32),
    /// Шаги от старта: чего здесь нет, туда не дойти.
    pub links: Vec<u16>,
    pub rng: Rng,
    /// Город, который шумит сам.
    pub stray: Stray,
    pub weather: Weather,
    /// Побег на самолёте.
    pub story: Story,
}

impl Game {
    /// Партия на одного человека с обычными настройками и стандартными правилами.
    pub fn new(seed: u64) -> Self {
        let rules = Rules::standard();
        Self::start(Setup::new(seed, &rules), rules).expect("обычные настройки подходят")
    }

    /// Партия с этими настройками, в ней один человек; остальных добавляет `join`.
    pub fn start(setup: Setup, rules: Rules) -> Result<Self, String> {
        Self::start_secret(setup, rules, 0)
    }

    /// То же с тайной сервера: город по-прежнему задаёт сид, а вещи в ящиках и места тел — сид вместе с тайной (M-08).
    /// С одной тайной партия начинается одинаково. Игрокам тайну не сообщают.
    pub fn start_secret(setup: Setup, mut rules: Rules, secret: u64) -> Result<Self, String> {
        setup.check(&rules)?;
        rules.tune(&setup);
        let c = City::shared(setup.seed, setup.size);
        let nav = Nav::new(&c.w);
        let start = mid(c.start);
        let mut g = Game {
            players: vec![],
            horde: Horde::default(),
            loot: Map::default(),
            opened: Set::default(),
            keys: Map::default(),
            signs: Map::default(),
            boards: Map::default(),
            windows: Map::default(),
            bottles: vec![],
            drops: vec![],
            shafts: vec![],
            fires: vec![],
            traps: vec![],
            events: vec![],
            fx: vec![],
            time: 0.0,
            lived: 0.0,
            clock: 9.0,
            day: 1,
            parts: vec![0; rules.car.len()],
            engine: 0.0,
            end: None,
            flight: None,
            key_at: (0, 0),
            links: vec![],
            stray: Stray::new(setup.seed, &rules),
            rng: Rng::new(setup.seed ^ 0xBEE ^ secret),
            weather: Weather::new(setup.seed, &rules),
            story: Story::default(),
            setup,
            origin: Origin::default(),
            rules,
            nav,
            c,
        };
        g.links = g.nav.field(g.nav.snap(g.c.start).unwrap_or(0), FAR - 1);
        g.origin = Origin::new(&g.c, &g.links);
        g.fill();
        g.hide_keys();
        g.story_begin();
        g.horde.night = 1.0 - g.sun();
        g.hive(|h, env| h.populate(env, start, setup.groups()));
        g.join().expect("первый игрок");
        Ok(g)
    }

    /// Новый человек в партии, рядом с остальными. None, если мест нет.
    pub fn join(&mut self) -> Option<usize> {
        let k = self.players.len();
        if k >= MAX_PLAYERS {
            return None;
        }
        let start = self.c.start;
        let p = if k == 0 {
            mid(start)
        } else {
            // Свободные клетки вокруг того, кто уже играет, через одну, чтобы не стоять друг в друге.
            let near = self.players.iter().find(|p| p.up()).map_or(start, |p| cell(p.p));
            let n = self.nav.snap(near).unwrap_or(0);
            let spots = horde::around(&self.nav, n, MAX_PLAYERS * 2, 2);
            mid(self.nav.cells[spots[k % spots.len()] as usize])
        };
        self.players.push(Player { yaw: self.open_side(p), ..Player::new(p, &self.rules) });
        // Своя случайность: износ ножа не должен менять остальную партию.
        let mut rng = Rng::new(self.setup.seed ^ 0xCA44 ^ (k as u64) << 32);
        for (i, n) in self.rules.loot.carry.clone() {
            for _ in 0..n {
                let t = item::found(i, &self.rules, &mut rng);
                self.players[k].put(i, 1, t);
            }
        }
        // Еда и бинты с самого начала под рукой, рядом свободные ячейки для оружия.
        for (c, i) in [(5, Item::Can), (6, Item::Water), (7, Item::Bandage), (8, Item::Medkit)] {
            let me = &mut self.players[k];
            let from = me.piles().find(|p| p.1.item == i).map(|p| p.0);
            if let Some(from) = from {
                me.shift(&self.rules, from, c, u32::MAX);
            }
        }
        self.read_letter(k);
        self.horde.join();
        self.say(k, self.goal().to_string());
        Some(k)
    }

    /// Куда повернуть того, кто встал в `p`, чтобы перед глазами была комната, а не стена вплотную.
    fn open_side(&self, p: V3) -> f32 {
        let eye = [p[0], p[1] + 1.62, p[2]];
        let far = |yaw: f32| {
            let (s, c) = world::math::sin_cos(yaw);
            self.c.w.ray(eye, [-s, 0.0, -c], 9.0, |b| !b.pass()).map_or(9.0, |h| h.2)
        };
        let sides = (0..8).map(|k| k as f32 * std::f32::consts::FRAC_PI_4).map(|yaw| (yaw, far(yaw)));
        sides.reduce(|a, b| if b.1 > a.1 + 0.01 { b } else { a }).map_or(0.0, |s| s.0)
    }

    /// Улей в окружении этой партии.
    fn hive<R>(&mut self, f: impl FnOnce(&mut Horde, &mut Env) -> R) -> R {
        let Game { horde, c, nav, links, boards, rng, events, fx, time, rules, .. } = self;
        let mut env = Env { city: c, nav, links, boards, rng, events, fx, time: *time, tune: &rules.horde };
        f(horde, &mut env)
    }

    /// Звук в точке: ближайшие тела идут проверить.
    pub fn noise(&mut self, at: V3, s: Sound, radius: f32) {
        let spec = self.rules.sound(s);
        let (what, quiet) = (spec.label.clone(), spec.quiet);
        self.loud(at, radius, &what, quiet);
    }
    /// Любой звук, и человека, и самого города: он будит спящих и доходит до тел.
    pub(crate) fn loud(&mut self, at: V3, radius: f32, what: &str, quiet: bool) {
        let radius = radius * self.hush(at, quiet);
        self.stir(at, radius, what);
        self.hive(|h, env| h.noise(env, at, radius, what, quiet));
    }
    /// Звук со стандартным радиусом.
    pub fn sound(&mut self, at: V3, s: Sound) {
        let r = self.rules.sound(s).radius;
        self.noise(at, s, r);
    }

    /// 1 днём, 0 глубокой ночью.
    pub fn sun(&self) -> f32 {
        let h = self.clock;
        ((h - 5.0) / 2.0).clamp(0.0, 1.0).min(((21.5 - h) / 2.0).clamp(0.0, 1.0))
    }
    /// Клетка, до которой можно дойти по городу, а не островок на крыше или дереве.
    pub fn main(&self, n: u32) -> bool {
        self.links[n as usize] != FAR
    }
    /// Убито тел всеми игроками.
    pub fn kills(&self) -> u32 {
        self.players.iter().map(|p| p.kills).sum()
    }

    /// Шаг партии. inputs — по одному на игрока по номеру; кого нет в списке, стоит на месте.
    /// Когда спят все, за один вызов проходит `needs.sleep.fast` шагов, пока кто-нибудь не проснётся.
    pub fn step(&mut self, dt: f32, inputs: &[Input]) {
        self.step_around(dt, inputs, &mut |_, _, _| ());
    }
    /// Как `step`, но `hands` вызывается до (true) и после (false) дел рук каждого человека: сервер на это время
    /// ставит тела туда, где их видел игрок, когда бил.
    pub fn step_around(&mut self, dt: f32, inputs: &[Input], hands: &mut dyn FnMut(&mut Game, usize, bool)) {
        let n = if self.all_asleep() { self.rules.needs.sleep.fast } else { 1 };
        for k in 0..n {
            if k > 0 && !self.all_asleep() {
                break;
            }
            self.tick(dt, inputs, hands);
        }
    }

    fn tick(&mut self, dt: f32, inputs: &[Input], hands: &mut dyn FnMut(&mut Game, usize, bool)) {
        if self.end.is_some() {
            return;
        }
        let dt = dt.min(0.05);
        if self.flight.is_some() {
            return self.fly(dt, inputs);
        }
        self.pass(dt);
        self.weather_step(dt);
        self.horde.waves(&self.c.w, &self.nav);
        for k in 0..self.players.len() {
            if !self.players[k].up() {
                continue;
            }
            let i = inputs.get(k).copied().unwrap_or_else(|| Input::idle(&self.players[k]));
            self.doze(k, &i);
            let i = if self.players[k].asleep.is_some() { Input::idle(&self.players[k]) } else { i };
            self.player(k, dt, &i);
            if self.players[k].asleep.is_none() {
                hands(self, k, true);
                self.deeds(k, dt, &i);
                hands(self, k, false);
            }
        }
        // Дважды в секунду, чтобы не перебирать стены каждый кадр.
        if (self.time * 2.0) as i32 != ((self.time - dt) * 2.0) as i32 {
            for k in 0..self.players.len() {
                self.windows_give_way(k);
            }
        }
        self.flying(dt);
        self.shafts_fly(dt);
        self.burn(dt);
        self.traps_step(dt);
        self.story_step(dt);
        self.stray_step(dt);
        let humans: Vec<Human> = (0..self.players.len()).map(|k| self.human(k)).collect();
        let from = self.fx.len();
        self.horde.night = 1.0 - self.sun();
        self.horde.skill = self.day.clamp(1, horde::TOP);
        self.horde.rush = self.story.motor;
        self.horde.smoke = self.fires.iter().map(|f| f.p).collect();
        let lit = self.horde.lamps.len();
        let hits = self.hive(|h, env| h.step(env, &humans, dt));
        if self.horde.lamps.len() < lit {
            self.blackout();
        }
        let (lived, groups) = (self.lived, self.setup.groups());
        self.hive(|h, env| h.grow(env, &humans, lived, groups, dt));
        let bite = self.rules.level.bite;
        for (k, d) in hits {
            self.bitten(k, d * bite);
            self.wake(k, "Вас ударили во сне");
        }
        self.hear_horde(from);
        let Game { horde, events, nav, .. } = self;
        horde.progress(events, nav);
        self.settle(dt);
    }

    /// Тела сами шумят: ломают доски, бьют окна, хлопают дверьми. Это будит спящих рядом. Улей свой шум знает и на него не сбегается:
    /// иначе стаи по всему городу шли бы друг к другу и толпились у чужих домов.
    fn hear_horde(&mut self, from: usize) {
        for n in from..self.fx.len() {
            let (what, at) = self.fx[n];
            let s = match what {
                Fx::Boards | Fx::Glass => Sound::Pound,
                Fx::Door => Sound::Door,
                _ => continue,
            };
            let mut s = self.rules.sound(s).clone();
            if what == Fx::Glass {
                s.radius = self.rules.sound(Sound::Window).radius;
            }
            self.stir(at, s.radius * self.hush(at, s.quiet), &s.label);
        }
    }

    /// Человек глазами улья.
    fn human(&self, k: usize) -> Human {
        let p = &self.players[k];
        Human {
            p: p.p,
            eye: p.eye(),
            vis: self.visible(k) * self.rules.level.notice,
            far: self.seen_from(k),
            aim: p.aim(),
            slime: p.slime > 0.0,
            loud: p.running || p.swing > 0.0,
            steps: self.steps(k),
            gun: p.weapon.and_then(|w| self.rules.weapon(w)).is_some_and(|w| w.gun()),
            alive: p.up(),
            lying: p.fallen.is_some() && p.away.is_none(),
        }
    }

    /// На сколько клеток слышно, как человек идёт или машет оружием. Стоящего, крадущегося и ползущего не слышно.
    fn steps(&self, k: usize) -> f32 {
        let p = &self.players[k];
        if p.running || p.swing > 0.0 {
            self.rules.sound(Sound::Stomp).radius
        } else if p.moving && !p.crouch && !p.prone {
            self.rules.sound(Sound::Steps).radius
        } else {
            0.0
        }
    }

    /// Насколько заметен человек, от 0 до `run`: темнота, поза, вода, фонарь. Чем больше, тем быстрее его узнают.
    pub fn visible(&self, k: usize) -> f32 {
        let (s, me) = (&self.rules.sight, &self.players[k]);
        let pose = if me.prone { s.prone } else if me.crouch { s.crouch } else { self.haste(k) };
        let v = self.light(k) * pose * if me.wet { s.wet } else { 1.0 };
        let haze = if self.roofed(cell(me.p)) { 1.0 } else { self.weather.haze(&self.rules) };
        v.max(self.glare(k) * s.lamp.vis) * haze
    }

    /// С какого расстояния человека можно разглядеть, в клетках. Сложность партии учтена.
    pub fn seen_from(&self, k: usize) -> f32 {
        let (s, me) = (&self.rules.sight, &self.players[k]);
        let v = self.light(k) * self.haste(k) * self.rules.level.notice * if me.wet { s.wet } else { 1.0 };
        let body = s.far * v.clamp(s.dark, 1.0) * if me.prone { s.prone } else if me.crouch { s.crouch } else { 1.0 };
        self.through_air(body.max(self.glare(k) * s.lamp.far)).max(s.least)
    }

    /// Бегущий бросается в глаза.
    fn haste(&self, k: usize) -> f32 {
        if self.players[k].running { self.rules.sight.run } else { 1.0 }
    }

    /// Сколько света на человеке: 1 днём под открытым небом.
    fn light(&self, k: usize) -> f32 {
        let s = &self.rules.sight;
        let roof = self.roofed(cell(self.players[k].p));
        let gloom = 1.0 - self.rules.weather.gloom * self.weather.air.cloud;
        (s.night + (1.0 - s.night) * self.sun() * gloom) * if roof { s.roof } else { 1.0 }
    }

    /// Как сильно выделяется фонарь человека: 0 выключен или на дневном свету, 1 глубокой ночью. Поза не важна.
    fn glare(&self, k: usize) -> f32 {
        if self.players[k].light { ((1.0 - self.light(k)) / (1.0 - self.rules.sight.night)).min(1.0) } else { 0.0 }
    }

    /// Сверка состояния партии: одинакова на всех машинах при одних и тех же входах.
    pub fn digest(&self) -> u64 {
        let mut d = self.pulse();
        self.c.w.digest(&mut d);
        d.value()
    }

    /// Сверка людей и улья без блоков города: дешёвая, её можно считать хоть каждый шаг.
    pub fn pulse(&self) -> Digest {
        let mut d = Digest::default();
        d.f(self.time);
        d.put(self.rng.0);
        self.stray.digest(&mut d);
        let w = &self.weather;
        d.put(w.rng.0);
        for v in [w.air.cloud, w.air.rain, w.air.fog, w.left, w.next] {
            d.f(v);
        }
        for v in &w.vessels {
            d.put(idx(v.0) as u64);
            d.f(v.1);
        }
        for v in [self.loot.len(), self.opened.len()] {
            d.put(v as u64);
        }
        for p in &self.players {
            d.v3(p.p);
            for v in [p.hp, p.food, p.water, p.stamina, p.slime, p.yaw] {
                d.f(v);
            }
            d.put(p.hand as u64);
            for (c, v) in p.piles() {
                d.put((c as u64) << 40 | (v.item as u64) << 32 | v.n as u64);
            }
            let h = &p.health;
            for v in [p.tired, p.heat, p.soaked, h.germ, h.poison, h.illness, h.numb] {
                d.f(v);
            }
            for w in &h.wounds {
                d.put((w.part as u64) << 8 | (w.kind as u64) << 4 | w.dressed as u64);
                d.f(w.size);
            }
            for t in p.things() {
                d.put(t.item as u64);
                d.f(t.wear);
                d.f(t.until);
                d.put((t.load as u64) << 16 | (t.round.map_or(0, |r| r as u64 + 1)) << 1 | t.jammed as u64);
                d.f(t.muffler.unwrap_or(0.0));
            }
            d.put(p.asleep.is_some() as u64);
            d.put(p.down as u64);
            d.f(p.fallen.unwrap_or(-1.0));
        }
        // По порядку клеток: после загрузки сохранения порядок в таблице другой.
        let mut boards: Vec<(usize, f32)> = self.boards.iter().map(|(c, hp)| (idx(*c), *hp)).collect();
        boards.sort_by_key(|b| b.0);
        for (c, hp) in boards {
            d.put(c as u64);
            d.f(hp);
        }
        for s in &self.shafts {
            d.v3(s.p);
            d.v3(s.v);
        }
        for f in &self.fires {
            d.v3(f.p);
            d.f(f.t);
        }
        for t in &self.traps {
            d.v3(t.p);
            d.put(t.item as u64);
            d.f(t.t);
        }
        for t in &self.drops {
            d.v3(t.p);
            d.put((t.item as u64) << 32 | t.n as u64);
        }
        self.horde.digest(&mut d);
        // Пока самолёт на земле, сверка прежняя.
        if let Some(f) = &self.flight {
            d.f(f.t);
            f.who.iter().for_each(|s| d.put(*s as u64));
            f.skip.iter().for_each(|s| d.f(*s));
        }
        d
    }
}
