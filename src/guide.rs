//! Подсказки первых минут: что нажать и чем это кончится. Каждая появляется там, где пригодится, и один раз.
//! Кто сделал сам, тому не подсказывают. Что уже показано, хранится в `guide.txt`,
//! выключатель стоит на экране настроек. Клавиши называются те, что выбрал игрок.
use crate::{
    Phase,
    icons::{Glyph, Icons},
    keys::{Action, Keys},
    player::{LIE, SIT, STAND},
    session::{Me, Person, Session, View, melee},
    settings::Settings,
    shot::Shots,
    ui::*,
};
use bevy::{prelude::*, ui::FocusPolicy};
use sim::Item;
use std::path::PathBuf;
use world::{B, Cell, V3, World, dist};

/// Чему учит подсказка. Порядок — кто важнее, если к месту сразу две.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(usize)]
pub enum Lesson {
    Run,
    Heal,
    Stab,
    Crouch,
    Walk,
    Door,
    Search,
    Close,
    Bag,
    Board,
    Lamp,
    Drink,
}
use Lesson::*;
const N: usize = 12;
const ALL: [Lesson; N] = [Run, Heal, Stab, Crouch, Walk, Door, Search, Close, Bag, Board, Lamp, Drink];

/// Секунд подсказка видна: не меньше, даже если отошли, и не больше.
const LEAST: f32 = 4.0;
const MOST: f32 = 9.0;
/// Столько её должны были видеть, чтобы больше не повторять.
const READ: f32 = 3.0;
/// Сколько она ещё видна, когда её послушались.
const DONE: f32 = 0.8;
/// Отдых между подсказками и в начале партии, пока читают цель. Срочные его не ждут.
const REST: f32 = 6.0;
/// Место должно подходить столько секунд: мимо двери часто просто проходят.
const DWELL: f32 = 0.4;
/// Столько стоят на месте в начале партии, когда не знают, как идти.
const LOST: f32 = 7.0;
/// Рядом ли зомби: спокойный, который за кем-то гонится, и спиной на расстоянии удара.
const NEAR: f32 = 16.0;
const CHASED: f32 = 22.0;
const REACH: f32 = 3.5;

/// Слова партии, по которым видно, что перед человеком. Их сверяет с игрой тест `game_still_says_so`.
const SHUT: &str = "E: открыть";
const OPEN: &str = "E: закрыть";
const RUMMAGE: &str = "обыскать";
const NAIL: &str = "B: заколотить";

impl Lesson {
    /// Имя строки в файле и в ключе `--guide`.
    fn code(self) -> &'static str {
        match self {
            Run => "run",
            Heal => "heal",
            Stab => "stab",
            Crouch => "crouch",
            Walk => "walk",
            Door => "door",
            Search => "search",
            Close => "close",
            Bag => "bag",
            Board => "board",
            Lamp => "lamp",
            Drink => "drink",
        }
    }
    pub fn named(s: &str) -> Option<Self> {
        ALL.into_iter().find(|l| l.code() == s)
    }
    /// Опасность рядом: ждать очереди некогда.
    fn urgent(self) -> bool {
        matches!(self, Run | Heal | Stab | Crouch)
    }
    /// Чем это делают.
    fn acts(self) -> &'static [Action] {
        match self {
            Walk => &[Action::Ahead, Action::Left, Action::Back, Action::Right],
            Run => &[Action::Run],
            Door | Crouch => &[Action::Crouch],
            Search | Close => &[Action::Use],
            Stab => &[Action::Strike],
            Bag => &[Action::Bag],
            Board => &[Action::Board],
            Lamp => &[Action::Light],
            Drink | Heal => &[Action::Strike],
        }
    }
    /// То же под пальцами: кнопка или сторона экрана, как на странице управления.
    fn button(self) -> &'static str {
        match self {
            Walk | Run => "Слева",
            Door | Crouch => "Сесть",
            Search | Close => "Действие",
            Stab => "Удар",
            Bag => "Сумка",
            Board => "Доска",
            Lamp => "Фонарь",
            Drink | Heal => "Внизу",
        }
    }
    fn names(self, touch: bool, keys: &Keys) -> Vec<&'static str> {
        if touch { vec![self.button()] } else { self.acts().iter().map(|a| keys.name(*a)).collect() }
    }
    fn text(self, touch: bool) -> &'static str {
        match self {
            Walk if touch => "Ведите пальцем, чтобы идти. Справа так же осматриваются",
            Walk => "Идите. Осматриваются мышью",
            Run if touch => "Отведите палец дальше, чтобы бежать: шагом от погони не уйти",
            Run => "Бегите: шагом от погони не уйти, а сил хватит ненадолго",
            Heal if touch => "Нажмите бинт внизу дважды: кровь отнимает здоровье",
            Heal => "Возьмите бинт в нижнем ряду и примените: кровь отнимает здоровье",
            Stab => "Бейте в спину, пока вас не заметили: часто хватает одного удара",
            Crouch => "Пригнитесь, чтобы не заметили. Глаз в углу открыт — вас видно",
            Door => "Открывайте дверь пригнувшись, тогда скрип слышно только рядом",
            Search => "Держите, пока круг не замкнётся, иначе обыск начнётся заново",
            Close => "Закройте за собой: открытую дверь зомби заметят и проверят",
            Bag => "Откройте сумку: в ней находки и раны. Время при этом идёт",
            Board => "Прибейте доску: дверь продержится дольше, но стук услышат зомби",
            Lamp => "Включите фонарик. Ночью зомби видят его издалека",
            Drink if touch => "Нажмите воду внизу дважды: без неё здоровье не растёт",
            Drink => "Возьмите воду в нижнем ряду и выпейте: без неё здоровье не растёт",
        }
    }
}

/// Что вокруг человека, если это не сказано в снимке партии.
#[derive(Clone, Copy, Default)]
struct Around {
    /// Гонятся и уже видны.
    chased: bool,
    /// Спокойный зомби на виду.
    calm: bool,
    /// Он же стоит спиной, и до него можно достать.
    back: bool,
    /// Сколько клеток до двери, которую человек открыл и не закрыл.
    door: Option<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Shown {
    what: Lesson,
    /// Сколько видна и когда погаснет.
    seen: f32,
    until: f32,
}

#[derive(Resource)]
pub struct Guide {
    /// Показывать ли вообще. За этим следит `switch`.
    on: bool,
    known: [bool; N],
    now: Option<Shown>,
    rest: f32,
    dwell: [f32; N],
    /// Сколько стоят на месте с начала партии. None — уже ходили.
    still: Option<f32>,
    /// Вещей в сумке: в начале партии и в прошлом кадре.
    had: u32,
    bag: u32,
    boards: u32,
    water: f32,
    bled: bool,
    /// Перед глазами была закрытая дверь; было куда прибить доску.
    shut: bool,
    nail: bool,
    /// Дверь, которую открыли и не закрыли.
    door: Option<Cell>,
    /// Записывать ли в файл. Снимкам и проверкам нельзя.
    keep: bool,
}
impl Default for Guide {
    fn default() -> Self {
        Guide { on: true, known: [false; N], now: None, rest: REST, dwell: [0.0; N], still: Some(0.0), had: 0, bag: 0, boards: 0, water: 0.0, bled: false, shut: false, nail: false, door: None, keep: false }
    }
}

fn file() -> PathBuf {
    save::home().join("guide.txt")
}

impl Guide {
    fn load() -> Self {
        Guide { keep: true, ..std::fs::read_to_string(file()).map(|t| Self::parse(&t)).unwrap_or_default() }
    }
    /// Незнакомые строки пропускаются.
    fn parse(text: &str) -> Self {
        let mut g = Self::default();
        for l in text.lines().map(str::trim) {
            if let Some(l) = Lesson::named(l) {
                g.known[l as usize] = true;
            }
        }
        g
    }
    fn write(&self) -> String {
        ALL.into_iter().filter(|l| self.known[*l as usize]).map(|l| format!("{}\n", l.code())).collect()
    }
    fn save(&self) {
        if !self.keep {
            return;
        }
        let path = file();
        if let Err(e) = std::fs::create_dir_all(save::home()).and_then(|()| std::fs::write(&path, self.write())) {
            warn!("{}: {e}", path.display());
        }
    }
    /// Выключить или включить. Включённые заново начинаются сначала.
    fn switch(&mut self, on: bool) {
        if self.on == on {
            return;
        }
        (self.on, self.now) = (on, None);
        if on {
            self.known = [false; N];
            self.save();
        }
    }
    /// Для снимка: эта подсказка на экране и не гаснет.
    pub fn pose(&mut self, l: Option<Lesson>) {
        self.now = l.map(|what| Shown { what, seen: READ, until: MOST });
    }
    /// Новая партия. Показанное раньше остаётся показанным.
    fn reset(&mut self, me: &Me) {
        let bag = me.bag.iter().sum();
        *self = Guide { on: self.on, known: self.known, keep: self.keep, had: bag, bag, boards: planks(me), water: me.water, ..default() };
    }

    /// Пора ли этому учить.
    fn fits(&self, l: Lesson, me: &Me, own: &Person, clock: f32, a: &Around) -> bool {
        let hint = me.hint.as_deref().unwrap_or_default();
        let low = own.crouch || own.prone;
        let quick = |all: &[Item]| me.quick.iter().flatten().any(|q| all.contains(&q.item));
        match l {
            Run => a.chased && !own.running && me.stamina > 20.0,
            Heal => me.bleeding && quick(&[Item::Bandage, Item::Medkit, Item::Tourniquet]) && me.act.is_none(),
            Stab => a.back && !a.chased && me.weapon.is_some_and(melee),
            Crouch => a.calm && !a.chased && !low,
            Walk => self.still.is_some_and(|t| t > LOST),
            Door => hint.starts_with(SHUT) && !low,
            Search => hint.contains(RUMMAGE) && me.act.is_none(),
            Close => a.door.is_some_and(|d| (1.2..7.0).contains(&d)),
            Bag => self.bag > self.had && me.act.is_none(),
            Board => me.boards && hint.contains(NAIL) && me.act.is_none(),
            Lamp => !own.light && !(5.5..21.0).contains(&clock),
            Drink => me.water < LOW && quick(&[Item::Water]) && me.act.is_none(),
        }
    }
    /// Сделал ли человек это сам.
    fn did(&self, l: Lesson, me: &Me, own: &Person, screen: Screen, a: &Around) -> bool {
        let hint = me.hint.as_deref().unwrap_or_default();
        match l {
            Run => a.chased && own.running,
            Heal => self.bled && !me.bleeding && !me.down,
            Stab => a.back && own.swing > 0.0 && me.weapon.is_some_and(melee),
            Crouch => a.calm && (own.crouch || own.prone),
            Walk => own.moving,
            Door => self.shut && hint.starts_with(OPEN) && own.crouch,
            Search => hint.contains(RUMMAGE) && me.act.as_ref().is_some_and(|a| a.1 > 0.85),
            Close => self.door.is_some() && hint.starts_with(SHUT) && a.door.is_none(),
            Bag => screen == Screen::Bag,
            Board => self.nail && planks(me) < self.boards,
            Lamp => own.light,
            Drink => me.water > self.water + 5.0,
        }
    }

    /// Кадр партии длиной `dt`. `aim` — дверь, на которую смотрят.
    fn step(&mut self, me: &Me, own: &Person, clock: f32, screen: Screen, a: &Around, aim: Option<Cell>, dt: f32) {
        let mut learnt = false;
        for l in ALL {
            if !self.known[l as usize] && self.did(l, me, own, screen, a) {
                self.known[l as usize] = true;
                learnt = true;
                if let Some(n) = self.now.as_mut().filter(|n| n.what == l) {
                    n.until = n.until.min(n.seen + DONE);
                }
            }
        }
        // Что было, для сравнения в следующем кадре.
        let hint = me.hint.as_deref().unwrap_or_default();
        self.door = if self.shut && hint.starts_with(OPEN) { aim } else { self.door.filter(|_| a.door.is_some()) };
        (self.shut, self.nail) = (hint.starts_with(SHUT), hint.contains(NAIL));
        (self.bag, self.boards, self.water, self.bled) = (me.bag.iter().sum(), planks(me), me.water, me.bleeding);
        self.still = self.still.filter(|_| !own.moving).map(|t| t + dt);

        // Пока открыт другой экран или человек лежит без сил, подсказка ждёт.
        if self.on && screen == Screen::Game && !me.asleep && !me.down && own.fallen.is_none() {
            learnt |= self.turn(me, own, clock, a, dt);
        }
        if learnt {
            self.save();
        }
    }
    /// Какую подсказку показывать дальше. Ответ — запомнилась ли новая.
    fn turn(&mut self, me: &Me, own: &Person, clock: f32, a: &Around, dt: f32) -> bool {
        let fit = ALL.map(|l| !self.known[l as usize] && self.fits(l, me, own, clock, a));
        for (t, on) in self.dwell.iter_mut().zip(fit) {
            *t = if on { *t + dt } else { 0.0 };
        }
        self.rest -= dt;
        let mut learnt = false;
        if let Some(n) = &mut self.now {
            n.seen += dt;
            let k = n.what as usize;
            if n.seen >= READ && !self.known[k] {
                self.known[k] = true;
                learnt = true;
            }
            if n.seen >= n.until {
                (self.now, self.rest) = (None, REST);
            }
        }
        // Под погоней и в крови про сумку не читают.
        let hot = a.chased || me.bleeding;
        let next = ALL.into_iter().find(|l| {
            let free = match self.now {
                Some(n) => l.urgent() && !n.what.urgent() || *l == Run && n.what != Run,
                None => l.urgent() || self.rest <= 0.0 && !hot,
            };
            free && self.dwell[*l as usize] >= DWELL
        });
        if let Some(what) = next {
            self.now = Some(Shown { what, seen: 0.0, until: MOST });
        } else if self.now.is_some_and(|n| n.seen >= LEAST && !self.fits(n.what, me, own, clock, a)) {
            // Дочитали, а место уже не то.
            (self.now, self.rest) = (None, REST);
        }
        learnt
    }
}

fn planks(me: &Me) -> u32 {
    me.bag.get(sim::Item::Boards as usize).copied().unwrap_or(0)
}
fn eye(p: &Person) -> V3 {
    [p.p[0], p.p[1] + if p.prone { LIE } else if p.crouch { SIT } else { STAND }, p.p[2]]
}
/// Дверь под прицелом. Луч тот же, что у партии.
fn door(w: &World, p: &Person) -> Option<Cell> {
    let ((s, c), (up, flat)) = (p.yaw.sin_cos(), p.pitch.sin_cos());
    w.ray(eye(p), [-s * flat, up, -c * flat], 3.0, B::grab).map(|h| h.0).filter(|c| w.get(*c).ajar())
}
/// Кто из зомби рядом и на виду.
fn around(w: &World, v: &View, own: &Person, left: Option<Cell>) -> Around {
    let from = eye(own);
    let mut a = Around { door: left.filter(|c| w.get(*c).ajar()).map(|c| dist(own.p, [c[0] as f32 + 0.5, own.p[1], c[2] as f32 + 0.5])), ..default() };
    for b in v.bodies.iter().filter(|b| !b.dead) {
        let d = dist(own.p, b.p);
        if d > if b.hunting { CHASED } else { NEAR } || !w.sees(from, [b.p[0], b.p[1] + 1.5, b.p[2]]) {
            continue;
        }
        a.chased |= b.hunting;
        a.calm |= !b.hunting;
        // Куда смотрит тело и где человек: спина, если стороны противоположны.
        let ahead = -b.yaw.sin() * (own.p[0] - b.p[0]) - b.yaw.cos() * (own.p[2] - b.p[2]);
        a.back |= !b.hunting && d < REACH && ahead < -0.3 * d;
    }
    a
}

fn follow(s: Res<Session>, screen: Res<Screen>, mut g: ResMut<Guide>, time: Res<Time>, auto: Option<Res<Shots>>) {
    if auto.is_some() {
        return;
    }
    let v = s.now();
    let own = &v.people[s.me()];
    let a = around(s.world(), v, own, g.door);
    g.step(&v.me, own, v.clock, *screen, &a, door(s.world(), own), time.delta_secs());
}

/// Место подсказки на экране.
#[derive(Component)]
struct Place;
/// Клавиша по порядку: их бывает до четырёх.
#[derive(Component)]
struct Key(usize);
/// Под пальцы: знак кнопки, подложка или заливка.
#[derive(Component)]
struct Mark(bool);
#[derive(Component)]
struct Words;

/// Верх подсказки. На компьютере над ней строка цели в две строки. На телефоне над ней ряд кнопок, а ниже и правее кнопки действий.
const HIGH: f32 = 132.0;
const LOWER: f32 = 112.0;
/// Самая длинная строка.
const WIDE: f32 = 960.0;
const NARROW: f32 = 460.0;
/// На телефоне слева строка цели, поэтому подсказка стоит чуть правее середины.
const ASIDE: f32 = 50.0;

fn setup(mut commands: Commands, f: Res<Fonts>, icons: Res<Icons>) {
    commands.spawn((Inset, full(), FocusPolicy::Pass, Pickable::IGNORE, GlobalZIndex(2))).with_children(|p| {
        let node = Node { position_type: PositionType::Absolute, top: px(f.pick(HIGH, LOWER)), width: percent(100), padding: UiRect::left(px(f.pick(0.0, ASIDE))), justify_content: JustifyContent::Center, display: Display::None, ..default() };
        p.spawn((Place, node, Pickable::IGNORE, FocusPolicy::Pass)).with_children(|p| {
            // Та же тёмная полоса, что под сообщениями партии.
            p.spawn((Node { padding: UiRect::axes(px(14), px(8)), ..row(14.0) }, BackgroundColor(INK.with_alpha(PLATE)), Pickable::IGNORE)).with_children(|p| {
                if f.touch {
                    let (node, all) = glyph(44.0);
                    p.spawn((Mark(false), Pickable::IGNORE, node, ImageNode::new(icons.base(Glyph::Hand)))).with_child((Mark(true), Pickable::IGNORE, Node { position_type: PositionType::Absolute, ..picture(all) }, ImageNode { color: BONE, ..ImageNode::new(icons.fill(Glyph::Hand)) }));
                }
                p.spawn((row(6.0), Pickable::IGNORE)).with_children(|p| (0..4).for_each(|k| _ = p.spawn((Key(k), key(&f, "", BONE)))));
                p.spawn((Words, text(&f, "", 27.0, BONE), Node { max_width: px(f.pick(WIDE, NARROW)), ..default() }, shade(), Pickable::IGNORE));
            });
        });
    });
}

fn draw(g: Res<Guide>, s: Option<Res<Session>>, screen: Res<Screen>, (f, set, icons): (Res<Fonts>, Res<Settings>, Res<Icons>), mut place: Single<&mut Node, (With<Place>, Without<Key>)>, mut marks: Query<(&Mark, &mut Node, &mut ImageNode), (Without<Key>, Without<Place>)>, mut keys: Query<(&Key, &mut Node, &Children), Without<Place>>, mut texts: Query<&mut Text, Without<Words>>, mut words: Single<&mut Text, With<Words>>) {
    // Беда с товарищем написана на том же месте и важнее.
    let clear = s.is_some_and(|s| {
        let v = s.now();
        v.summary.is_none() && !v.me.asleep && !v.me.down && v.people.iter().all(|p| p.fallen.is_none()) && s.phase() == net::Phase::Playing
    });
    let now = g.now.filter(|_| clear && g.on && *screen == Screen::Game);
    show(&mut place, now.is_some());
    let Some(n) = now else { return };
    let names = n.what.names(f.touch, &set.keys);
    // У кнопки под пальцы вместо названия её знак.
    let mark = f.touch.then(|| n.what.button()).and_then(crate::touch::mark);
    for (Mark(solid), mut node, mut image) in &mut marks {
        show(&mut node, mark.is_some());
        if let Some(new) = mark.map(|g| if *solid { icons.fill(g) } else { icons.base(g) }).filter(|new| *new != image.image) {
            image.image = new;
        }
    }
    for (k, mut node, kids) in &mut keys {
        let name = names.get(k.0).copied().filter(|_| mark.is_none()).unwrap_or_default();
        show(&mut node, !name.is_empty());
        if let Some(mut t) = kids.first().and_then(|c| texts.get_mut(*c).ok()) {
            t.set_if_neq(Text(name.into()));
        }
    }
    let new = n.what.text(f.touch);
    if words.0 != new {
        words.0 = new.into();
    }
}

fn enter(s: Res<Session>, mut g: ResMut<Guide>) {
    g.reset(&s.now().me);
}
/// Снимок показывает только ту подсказку, которую просили ключом.
fn recall(mut g: ResMut<Guide>, set: Res<Settings>, auto: Option<Res<Shots>>) {
    if auto.is_none() {
        *g = Guide { on: set.hints(), ..Guide::load() };
    }
}
fn switch(set: Res<Settings>, mut g: ResMut<Guide>, auto: Option<Res<Shots>>) {
    if set.is_changed() && auto.is_none() {
        g.switch(set.hints());
    }
}
fn leave(mut g: ResMut<Guide>, mut place: Single<&mut Node, With<Place>>) {
    g.now = None;
    show(&mut place, false);
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Guide>()
        .add_systems(Startup, (setup, recall))
        .add_systems(OnEnter(Phase::Play), enter)
        .add_systems(OnExit(Phase::Play), leave)
        .add_systems(Update, switch)
        .add_systems(Update, (follow, draw).chain().run_if(in_state(Phase::Play)));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::belt::Quick;
    use sim::Item;

    const DAY: f32 = 12.0;

    /// Человек в партии: снимок, поза и всё, что вокруг.
    struct Desk {
        g: Guide,
        me: Me,
        own: Person,
        a: Around,
        clock: f32,
        screen: Screen,
        aim: Option<Cell>,
    }
    impl Desk {
        fn new() -> Self {
            let me = Me { hp: 100.0, food: 75.0, water: 60.0, stamina: 100.0, bag: vec![0; sim::ITEMS], ..default() };
            let own = Person { p: [0.0; 3], yaw: 0.0, pitch: 0.0, crouch: false, prone: false, moving: true, running: false, light: false, down: false, here: true, fallen: None, weapon: None, swing: 0.0, thing: None, act: None, aim: false, draw: 0.0 };
            let mut d = Desk { g: Guide::default(), me, own, a: Around::default(), clock: DAY, screen: Screen::Game, aim: None };
            d.g.reset(&d.me);
            d
        }
        /// Прожить столько секунд. Ответ — что стоит на экране.
        fn live(&mut self, secs: f32) -> Option<Lesson> {
            for _ in 0..(secs * 10.0).round() as usize {
                self.g.step(&self.me, &self.own, self.clock, self.screen, &self.a, self.aim, 0.1);
            }
            self.g.now.map(|n| n.what)
        }
        fn hint(&mut self, s: &str) {
            self.me.hint = Some(s.into()).filter(|s: &String| !s.is_empty());
        }
    }

    /// Подсказка приходит к двери, видна несколько секунд и больше не повторяется, даже в следующей партии.
    #[test]
    fn each_is_shown_once() {
        let mut d = Desk::new();
        assert_eq!(d.live(REST + 1.0), None);
        d.hint("E: открыть.  B: заколотить");
        assert_eq!(d.live(1.0), Some(Door));
        assert_eq!(d.live(MOST + 1.0), None);
        assert_eq!(d.live(60.0), None);
        d.g.reset(&d.me);
        assert_eq!(d.live(60.0), None);
    }

    /// Мимо двери прошли: подсказки нет. Начали читать и отвернулись: дочитать дают.
    #[test]
    fn a_glance_is_not_enough() {
        let mut d = Desk::new();
        d.live(REST + 1.0);
        d.hint("E: открыть");
        assert_eq!(d.live(0.2), None);
        d.hint("");
        assert_eq!(d.live(1.0), None);
        d.hint("E: открыть");
        d.live(1.0);
        d.hint("");
        assert_eq!(d.live(2.0), Some(Door));
        assert_eq!(d.live(2.0), None);
    }

    /// Сделал сам — не подсказываем. Сделал при подсказке — она уходит.
    #[test]
    fn doing_it_is_knowing_it() {
        let mut d = Desk::new();
        d.live(REST + 1.0);
        d.hint("Держите E: обыскать шкаф");
        d.me.act = Some(("Обыскиваю".into(), 0.9));
        d.live(0.2);
        d.me.act = None;
        assert_eq!(d.live(5.0), None);
        d.hint("");
        d.me.bag[Item::Can as usize] = 1;
        assert_eq!(d.live(1.0), Some(Bag));
        d.screen = Screen::Bag;
        d.live(0.2);
        d.screen = Screen::Game;
        assert_eq!(d.live(1.0), None);
    }

    /// Открыл, вошёл, забыл: про дверь напоминают, когда от неё отошли. Закрыл — не напоминают.
    #[test]
    fn open_door_is_remembered() {
        for shut in [false, true] {
            let mut d = Desk::new();
            d.g.known[Door as usize] = true;
            d.live(REST + 1.0);
            d.hint("E: открыть");
            d.live(0.2);
            (d.aim, d.a.door) = (Some([1, 1, 1]), Some(1.0));
            d.hint("E: закрыть");
            d.live(0.2);
            assert_eq!(d.g.door, Some([1, 1, 1]));
            if shut {
                d.hint("E: открыть");
                d.a.door = None;
                d.live(0.2);
            } else {
                d.a.door = Some(3.0);
            }
            d.hint("");
            assert_eq!(d.live(1.0), (!shut).then_some(Close));
        }
    }

    /// Погоня важнее сумки и обрывает её на полуслове; недочитанная потом вернётся.
    #[test]
    fn danger_comes_first() {
        let mut d = Desk::new();
        d.live(REST + 1.0);
        d.me.bag[Item::Can as usize] = 1;
        assert_eq!(d.live(1.0), Some(Bag));
        d.a.chased = true;
        assert_eq!(d.live(1.0), Some(Run));
        d.own.running = true;
        assert_eq!(d.live(2.0), None);
        assert_eq!(d.live(20.0), None);
        d.a.chased = false;
        assert_eq!(d.live(1.0), Some(Bag));
    }

    /// Кровь: подсказка есть, только когда есть чем её остановить.
    #[test]
    fn bandage_needs_a_bandage() {
        let mut d = Desk::new();
        d.me.bleeding = true;
        assert_eq!(d.live(20.0), None);
        d.me.quick[7] = Some(Quick::one(Item::Bandage));
        assert_eq!(d.live(1.0), Some(Heal));
        d.me.bleeding = false;
        assert_eq!(d.live(2.0), None);
    }

    /// На паузе подсказка ждёт, выключенные молчат, включённые заново начинаются сначала.
    #[test]
    fn pause_and_switch() {
        let mut d = Desk::new();
        d.live(REST + 1.0);
        d.hint("E: открыть");
        d.live(1.0);
        d.screen = Screen::Pause;
        assert_eq!(d.live(60.0), Some(Door));
        d.screen = Screen::Game;
        d.live(MOST);
        d.g.switch(false);
        assert_eq!(d.live(30.0), None);
        d.g.switch(true);
        assert_eq!(d.live(REST + 1.0), Some(Door));
    }

    #[test]
    fn file_survives_garbage() {
        let g = Guide::parse("door\r\nчто-то\n bag \n");
        assert!(g.known[Door as usize] && g.known[Bag as usize] && !g.known[Run as usize]);
        assert_eq!(Guide::parse(&g.write()).known, g.known);
        assert!(ALL.into_iter().enumerate().all(|(k, l)| l as usize == k && Lesson::named(l.code()) == Some(l)));
    }

    /// Подсказка называет клавишу или кнопку с экрана управления, помещается в две строки и ничем не кончается, как и остальные надписи.
    #[test]
    fn texts_fit() {
        for l in ALL {
            for touch in [false, true] {
                let (s, keys) = (l.text(touch), l.names(touch, &Keys::default()));
                assert!(!keys.is_empty() && keys.iter().all(|k| !k.is_empty()) && (!touch || crate::touch::HELP.iter().any(|h| h.0.contains(&keys[0]))), "{keys:?}");
                // Знак этого шрифта в среднем уже половины его высоты.
                let (size, wide) = if touch { (28.0, NARROW) } else { (27.0, WIDE) };
                assert!(s.chars().count() as f32 * size * 0.47 < 2.0 * wide * 0.92, "{s}");
                assert!(!s.ends_with('.') && !s.contains("клавиш"), "{s}");
            }
        }
    }

    /// Слова партии, по которым узнаём дверь, шкаф и доску, в ней ещё те же.
    #[test]
    fn game_still_says_so() {
        let mut g = sim::Game::new(1);
        // Встать вплотную с каждой стороны от блока и смотреть на него.
        let mut at = |want: &[B], says: &str| {
            let s = g.c.start;
            let near = |r: i32| (-r..=r).flat_map(move |x| (-r..=r).map(move |z| [s[0] + x, s[1], s[2] + z]));
            for c in near(40).filter(|c| want.contains(&g.c.w.get(*c))).collect::<Vec<_>>() {
                for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let p = [c[0] + dx, c[1], c[2] + dz];
                    if !g.c.w.stand(p) {
                        continue;
                    }
                    // Вперёд — это минус синус и минус косинус поворота.
                    (g.players[0].p, g.players[0].yaw, g.players[0].pitch) = (world::mid(p), (dx as f32).atan2(dz as f32), -0.5);
                    if let Some(h) = g.hint(0).filter(|h| h.contains(says) && g.target(0).is_some_and(|t| want.contains(&t.1))) {
                        return Some((h, c));
                    }
                }
            }
            None
        };
        let boxes = [B::Fridge, B::Cabinet, B::Wardrobe, B::Shelf];
        // Первый ящик мог быть вынесен: ищем нетронутый.
        assert!(at(&boxes, RUMMAGE).is_some());
        let (h, c) = at(&[B::Door], "").unwrap();
        assert!(h.starts_with(SHUT) && h.contains(NAIL), "{h}");
        g.c.w.set_door(c, B::DoorOpen);
        assert!(g.hint(0).unwrap().starts_with(OPEN));
        // Открытую дверь находим сами, тем же лучом.
        let p = &g.players[0];
        let own = Person { p: p.p, yaw: p.yaw, pitch: p.pitch, ..Desk::new().own };
        let left = door(&g.c.w, &own);
        assert!(left.is_some_and(|d| d[0] == c[0] && d[2] == c[2]), "{left:?}");
        // Зомби в шаге перед человеком: спиной, лицом и в погоне.
        let mut b = crate::session::Walker { id: 0, p: [p.p[0] - p.yaw.sin() * 0.8, p.p[1], p.p[2] - p.yaw.cos() * 0.8], yaw: p.yaw, hit: false, walk: 0.0, speed: 0.0, windup: 0.0, stun: 0.0, hunting: false, dead: false, breed: sim::Breed::Plain, lame: false, asleep: false, hush: false, searching: false };
        let mut look = |yaw: f32, hunting: bool| {
            (b.yaw, b.hunting) = (yaw, hunting);
            let a = around(&g.c.w, &View { bodies: vec![b], ..default() }, &own, left);
            assert!(a.door.is_some_and(|d| d < 1.2));
            (a.chased, a.calm, a.back)
        };
        assert_eq!(look(own.yaw, false), (false, true, true));
        assert_eq!(look(own.yaw + std::f32::consts::PI, false), (false, true, false));
        assert_eq!(look(own.yaw, true), (true, false, false));
    }
}
