//! Партия глазами клиента. Единственный модуль, который знает о `sim::Game`: вызывает шаг и меняет игру.
//! Остальные модули берут отсюда снимки `View`, изменённые блоки и события звука. Чтобы играть по сети,
//! достаточно заполнять те же снимки тем, что прислал сервер: `me`, `signs`, `quick` и `rows` считают всё
//! по одному `sim::Player` и правилам.
use bevy::prelude::Resource;
use sim::{ALL_ITEMS, Game, Hurt, Input, Item, Player, Rules, Setup, Summary, Thing};
use world::{Cell, FLOOR, Fx, G, V3, World};

pub use sim::End;

/// Человек для рисования. Место в списке — номер игрока, оно не меняется.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Person {
    pub p: V3,
    pub yaw: f32,
    pub pitch: f32,
    pub crouch: bool,
    /// Ползёт или спит: лежит на земле.
    pub prone: bool,
    pub moving: bool,
    pub running: bool,
    pub light: bool,
    pub down: bool,
    /// Упал: сколько секунд его ещё можно поднять.
    pub fallen: Option<f32>,
    pub weapon: Option<Item>,
    /// Сколько секунд осталось до следующего удара.
    pub swing: f32,
}

/// Тело улья для рисования. Между снимками тела сопоставляют по `id`: список может быть неполным и в другом порядке.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Walker {
    pub id: u32,
    pub p: V3,
    pub yaw: f32,
    pub hp: f32,
    /// Фаза шага.
    pub walk: f32,
    pub speed: f32,
    /// Замах: сколько секунд до удара, 0 — не бьёт.
    pub windup: f32,
    /// Оглушено ударом: сколько ещё секунд.
    pub stun: f32,
    pub hunting: bool,
    pub dead: bool,
}

/// Чего не хватает организму, строкой для экрана. `bad` — здоровье уже уходит или скоро начнёт.
#[derive(Clone, Debug, PartialEq)]
pub struct Sign {
    pub text: String,
    pub bad: bool,
}

/// Быстрых клавиш: холодное, лук или арбалет, огнестрел, еда, питьё, лечение, бросок.
pub const QUICK: usize = 7;
/// Что на быстрой клавише. Повторное нажатие берёт следующее того же рода, поэтому `press` и `show` бывают разными.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quick {
    pub press: Item,
    pub show: Item,
    pub n: u32,
}

/// Брошенное или выпущенное.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flyer {
    pub item: Item,
    pub p: V3,
    pub v: V3,
}

/// Состояние своего человека для интерфейса.
#[derive(Clone, Debug, Default)]
pub struct Me {
    pub hp: f32,
    pub food: f32,
    pub water: f32,
    pub stamina: f32,
    /// 1 сразу после ранения, гаснет до 0.
    pub hurt: f32,
    /// Насколько заметен для улья: около 0.05 ночью ползком, до 1.35 на бегу днём.
    pub visible: f32,
    /// Раны, болезни, холод, усталость, груз. Пусто, когда всё в порядке.
    pub signs: Vec<Sign>,
    pub asleep: bool,
    pub weapon: Option<Item>,
    /// Оружие в руках одной строкой: название, патроны, осечка, износ. Пусто — руки свободны.
    pub arms: String,
    /// Разброс оружия сейчас, радианы: на столько расходится прицел.
    pub spread: f32,
    /// Насколько натянут лук, от 0 до 1.
    pub draw: f32,
    /// Удар или выстрел повторяется, пока кнопку держат: холодное оружие, лук, автомат.
    pub repeat: bool,
    /// Это надо выбрать перед броском: того, что бросали раньше, больше нет.
    pub toss: Option<Item>,
    pub quick: [Option<Quick>; QUICK],
    /// Начатое действие: подпись и доля сделанного.
    pub act: Option<(String, f32)>,
    pub hint: Option<String>,
    /// Последние сообщения: время и текст.
    pub log: Vec<(f32, String)>,
    pub journal: Vec<(String, Option<Cell>)>,
    pub down: bool,
}

/// Снимок партии после шага.
#[derive(Clone, Debug, Default)]
pub struct View {
    pub time: f32,
    /// Часы 0..24.
    pub clock: f32,
    /// Какой идёт день, с первого.
    pub day: u32,
    pub people: Vec<Person>,
    pub bodies: Vec<Walker>,
    /// Бутылки, камни, гранаты, стрелы в полёте.
    pub flying: Vec<Flyer>,
    /// Вещи на земле и поставленные ловушки.
    pub drops: Vec<(Item, V3)>,
    pub traps: Vec<(Item, V3)>,
    /// Горящие места и сколько секунд ещё гореть.
    pub fires: Vec<(V3, f32)>,
    pub me: Me,
    /// Итог, когда партия кончилась.
    pub summary: Option<Summary>,
}
impl View {
    pub fn body(&self, id: u32) -> Option<&Walker> {
        // Обычно список идёт по порядку, и искать не нужно.
        self.bodies.get(id as usize).filter(|b| b.id == id).or_else(|| self.bodies.iter().find(|b| b.id == id))
    }
}

/// Строка сумки.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub item: Item,
    pub group: &'static str,
    pub name: String,
    pub n: u32,
    /// Срок, остаток, «в руках».
    pub note: String,
    /// Вес всех штук.
    pub kg: f32,
    /// Что сделает нажатие, None — вещь не используют из сумки.
    pub verb: Option<&'static str>,
}

/// Груз для заголовка сумки: литры занятые и всего, килограммы.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cargo {
    pub litres: f32,
    pub room: f32,
    pub kg: f32,
}

/// Что подставить в партию для проверочного снимка.
#[derive(Clone, Debug, Default)]
pub struct Stage {
    /// Место ног и взгляд: x, y, z, yaw, pitch.
    pub at: Option<[f32; 5]>,
    pub hour: Option<f32>,
    /// Поставить тело на столько блоков впереди, второе рядом лежит.
    pub body: Option<f32>,
    /// Дать вещи, записки, раны и болезни, чтобы интерфейс был не пустым.
    pub kit: bool,
    /// Разложить перед игроком все вещи.
    pub drops: bool,
    /// Поставить впереди ловушки, огонь и стрелу в полёте.
    pub traps: bool,
    /// Что держать в руках.
    pub hold: Option<Item>,
    /// Заколотить все окна вокруг.
    pub planks: bool,
    /// Уснуть.
    pub sleep: bool,
    /// Закончить партию.
    pub end: bool,
}

#[derive(Resource)]
pub struct Session {
    game: Game,
    me: usize,
    was: View,
    now: View,
}

impl Session {
    /// Новая партия на одного. Город строится несколько секунд, поэтому зовут из фонового потока.
    /// Ошибка — текст для экрана.
    pub fn start(setup: Setup) -> Result<Self, String> {
        let game = Game::start(setup, Rules::standard())?;
        let now = view(&game, 0);
        Ok(Session { game, me: 0, was: now.clone(), now })
    }

    /// Шаг партии с вводом своего игрока.
    pub fn step(&mut self, dt: f32, i: Input) {
        let mut inputs: Vec<Input> = self.game.players.iter().map(Input::idle).collect();
        inputs[self.me] = i;
        self.game.step(dt, &inputs);
        // События для разума улья забирает hive; без него список не должен расти.
        self.game.events.clear();
        self.was = std::mem::replace(&mut self.now, view(&self.game, self.me));
    }

    /// Номер своего игрока в `View::people`.
    pub fn me(&self) -> usize {
        self.me
    }
    /// Состояние после последнего шага.
    pub fn now(&self) -> &View {
        &self.now
    }
    /// Состояние шагом раньше: кадры между шагами рисуют плавный переход.
    pub fn was(&self) -> &View {
        &self.was
    }
    pub fn world(&self) -> &World {
        &self.game.c.w
    }
    /// Забрать изменённые блоки.
    pub fn take_dirty(&mut self) -> Vec<Cell> {
        std::mem::take(&mut self.game.c.w.dirty)
    }
    /// Забрать звуки и вспышки.
    pub fn take_fx(&mut self) -> Vec<(Fx, V3)> {
        std::mem::take(&mut self.game.fx)
    }
    /// Имя предмета, как его видит игрок.
    pub fn item_name(&self, i: Item) -> &str {
        &self.game.rules.item(i).name
    }
    /// Сумка по строкам: оружие, еда, лекарства, прочее.
    pub fn rows(&self) -> Vec<Row> {
        rows(&self.game.players[self.me], &self.game.rules, self.game.time)
    }
    pub fn cargo(&self) -> Cargo {
        let (p, r) = (&self.game.players[self.me], &self.game.rules);
        Cargo { litres: p.litres(r), room: p.room(r), kg: p.kg(r) }
    }
    /// Место из записки словами: дом, этаж, сколько идти и куда.
    pub fn place(&self, c: Cell) -> String {
        let city = &self.game.c;
        let me = self.now.people[self.me].p;
        let (dx, dz) = (c[0] as f32 - me[0], c[2] as f32 - me[2]);
        let side = ["восток", "юго-восток", "юг", "юго-запад", "запад", "северо-запад", "север", "северо-восток"];
        let k = (dz.atan2(dx) / std::f32::consts::FRAC_PI_4).round().rem_euclid(8.0) as usize % 8;
        let way = format!("{:.0} м на {}", (dx * dx + dz * dz).sqrt(), side[k]);
        let Some(i) = city.place_at(c) else { return format!("{}, {way}", city.district(c[0], c[2])) };
        let p = &city.places[i];
        let floor = (c[1] - G - 1).div_euclid(FLOOR) + 1;
        let floor = if floor > p.floors { "крыша".into() } else if floor < 1 { "подвал".into() } else { format!("{floor} этаж") };
        format!("{}, {floor}, {way}", p.name)
    }
    /// Останавливается ли партия на паузе. По сети остальные продолжают играть.
    pub fn pausable(&self) -> bool {
        self.game.players.len() == 1
    }

    /// Расставить партию для проверочного снимка.
    pub fn stage(&mut self, s: &Stage) {
        let g = &mut self.game;
        if let Some(h) = s.hour {
            g.clock = h;
        }
        let p = &mut g.players[self.me];
        if let Some([x, y, z, yaw, pitch]) = s.at {
            (p.p, p.yaw, p.pitch) = ([x, y, z], yaw, pitch);
        }
        if s.kit {
            // Снимков за запуск бывает несколько: вещи не копятся.
            p.bag = [0; sim::ITEMS];
            p.things.clear();
            let time = g.time;
            let mut give = |i: Item, n: u32, wear: f32, until: f32| {
                let thing = g.rules.tracked(i).then(|| Thing { wear, until, load: if i == Item::Pistol { 5 } else { 0 }, round: (i == Item::Pistol).then_some(Item::Ammo), ..Thing::new(i) });
                (0..n).for_each(|_| p.put(i, 1, thing));
            };
            use Item::*;
            for (i, n) in [(Backpack, 1), (Knife, 1), (Pistol, 1), (Ammo, 12), (Can, 2), (Water, 3), (RawWater, 1), (Bandage, 2), (Splint, 1), (Antibiotic, 1), (Boards, 1), (Pick, 3), (Grain, 1), (Stone, 2), (SportBow, 1), (Arrow, 7), (Snare, 1)] {
                give(i, n, 1.0, f32::MAX);
            }
            give(Bread, 1, 1.0, time + 600.0);
            give(Sausage, 1, 1.0, time - 1.0);
            give(Burner, 1, 0.625, f32::MAX);
            p.weapon = Some(Pistol);
            (p.hp, p.food, p.water, p.stamina, p.tired, p.heat) = (64.0, 38.0, 71.0, 85.0, 63.0, 35.7);
            p.health.wounds = vec![sim::Wound { part: sim::Part::ArmL, kind: Hurt::Cut, size: 0.6, dressed: false, tied: 0.0 }, sim::Wound { part: sim::Part::LegR, kind: Hurt::Bruise, size: 0.4, dressed: false, tied: 0.0 }];
            p.health.germ = 23.0;
            // Записки из этого же города: настоящие тексты и места.
            p.journal = g.c.notes.values().take(4).cloned().collect();
            g.say(self.me, "Нашли: консервы");
            g.say(self.me, "Нашли записку. J: читать");
        }
        let p = &g.players[self.me];
        let (fx, fz) = (-p.yaw.sin(), -p.yaw.cos());
        let at = p.p;
        let put = |f: f32, r: f32| [at[0] + fx * f - fz * r, at[1], at[2] + fz * f + fx * r];
        if let Some(d) = s.body {
            let yaw = p.yaw;
            for (k, (f, r, turn, dead)) in [(d, 0.0, 3.0, false), (d + 1.2, 1.4, 2.4, false), (d + 0.6, -1.5, 0.7, true)].into_iter().enumerate() {
                let b = &mut g.horde.bodies[k];
                (b.p, b.yaw, b.walk, b.speed) = (put(f, r), yaw + turn, 1.1 + k as f32, 1.2);
                if dead {
                    b.mode = sim::Mode::Dead;
                }
            }
        }
        if s.drops {
            for (k, i) in ALL_ITEMS.into_iter().enumerate() {
                g.drops.push(sim::Drop { p: put(1.6 + (k / 6) as f32 * 0.6, (k % 6) as f32 * 0.55 - 1.4), item: i, n: 1, thing: None });
            }
        }
        if s.traps {
            use Item::*;
            for (k, i) in [Tripwire, Snare, Charge, Alarm, Boombox, GasTank, Siren].into_iter().enumerate() {
                g.traps.push(sim::Trap { item: i, p: put(2.4 + (k % 2) as f32 * 0.9, k as f32 * 0.75 - 2.2), by: self.me, t: 0.0 });
            }
            g.fires.push(sim::Fire { p: put(6.0, 0.5), t: 9.0, by: self.me });
            let p = put(2.2, -0.6);
            g.shafts.push(sim::Shaft { p: [p[0], p[1] + 1.6, p[2]], v: [fx * 1.5 - fz * 1.5, 0.2, fz * 1.5 + fx * 1.5], item: Arrow, damage: 0.0, stealth: 0.0, by: self.me });
        }
        if let Some(i) = s.hold {
            let p = &mut g.players[self.me];
            if p.has(i) == 0 {
                let w = g.rules.weapon(i).cloned();
                let ammo = w.as_ref().and_then(|w| w.ammo.first().copied());
                p.put(i, 1, g.rules.tracked(i).then(|| Thing { load: w.map_or(0, |w| w.mag), round: ammo, ..Thing::new(i) }));
                ammo.into_iter().for_each(|a| p.put(a, 24, None));
            }
            p.weapon = Some(i);
        }
        if s.planks {
            let c = world::cell(at);
            for x in -8..=8 {
                for y in 0..=3 {
                    for z in -8..=8 {
                        let q = [c[0] + x, c[1] + y, c[2] + z];
                        if g.c.w.get(q) == world::B::Glass {
                            g.c.w.set(q, world::B::Planks);
                        }
                    }
                }
            }
        }
        if s.sleep {
            g.players[self.me].asleep = Some(sim::Sleep { t: 0.0, faint: true, rest: 1.0 });
            g.players[self.me].tired = 99.0;
        }
        if s.end {
            g.harm(self.me, 1000.0, sim::Cause::Thirst);
        }
        self.now = view(&self.game, self.me);
        self.was = self.now.clone();
    }
}

/// Раны, болезни и прочее, что не в порядке. Сначала то, от чего умирают.
pub fn signs(p: &Player, r: &Rules) -> Vec<Sign> {
    let h = &p.health;
    let mut v = vec![];
    let mut add = |bad: bool, text: String| v.push(Sign { text, bad });
    for w in &h.wounds {
        add(w.bleeds() || w.kind == Hurt::Fracture && !w.dressed, capital(&w.label()));
    }
    if h.germ > 0.0 {
        add(true, format!("Заражение {:.0}%", h.germ.ceil()));
    }
    if h.poison > 0.0 {
        add(true, format!("Отравление {:.0}%", h.poison.ceil()));
    }
    // Ниже пяти лекарства не помогают, и делать с этим нечего.
    if h.illness > 5.0 {
        add(h.illness > r.health.illness_bad, format!("Болезнь {:.0}%", h.illness));
    }
    let c = &r.needs.cold;
    if p.heat < c.shiver {
        add(p.heat < c.freeze, format!("{}, {:.1}°", if p.heat < c.freeze { "Коченеете" } else { "Мёрзнете" }, p.heat).replace('.', ","));
    }
    if p.tired > r.needs.sleep.sleepy {
        add(p.tired > 85.0, if p.tired > 85.0 { "Засыпаете на ходу" } else { "Хочется спать" }.into());
    }
    if p.over(r) > 0.0 {
        add(false, format!("Тяжёлая сумка, {:.0} кг", p.kg(r)));
    }
    if p.slime > 0.0 {
        add(false, format!("Запах улья ещё {:.0} с", p.slime.ceil()));
    }
    v.sort_by_key(|s| !s.bad);
    v
}

/// Холодное ли оружие. По правилам партии, чтобы не держать второй список.
pub fn melee(i: Item) -> bool {
    static KIND: std::sync::LazyLock<Vec<bool>> = std::sync::LazyLock::new(|| {
        let r = Rules::standard();
        ALL_ITEMS.iter().map(|i| r.weapon(*i).is_some_and(|w| w.melee())).collect()
    });
    KIND[i as usize]
}

/// Строка про оружие в руках.
pub fn arms(p: &Player, r: &Rules) -> String {
    let Some((i, w)) = p.weapon.and_then(|i| Some((i, r.weapon(i)?))) else { return String::new() };
    let mut s = r.item(i).name.clone();
    let spare: u32 = w.ammo.iter().map(|a| p.has(*a)).sum();
    let t = p.armed();
    if w.mag > 0 {
        s += &format!(": {} из {}, в запасе {spare}", t.map_or(0, |t| t.load), w.mag);
    } else if !w.melee() {
        s += &format!(": стрел {spare}");
    }
    if let Some(t) = t {
        if t.jammed {
            s += ". Осечка, R: выбросить патрон";
        } else if t.wear < 0.2 {
            s += ". Скоро сломается";
        }
    }
    s
}

/// Разброс, как его считает партия при выстреле.
pub fn spread(p: &Player, r: &Rules) -> f32 {
    match p.weapon.and_then(|w| r.weapon(w)) {
        Some(w) if !w.melee() => (w.spread + p.kick) / p.health.grip() * if p.moving { 1.8 } else { 1.0 } * if p.crouch { 0.7 } else { 1.0 },
        _ => 0.0,
    }
}

/// Что полетит при броске.
pub fn toss(p: &Player, r: &Rules) -> Option<Item> {
    [p.toss, Item::Bottle].into_iter().chain(ALL_ITEMS).find(|i| p.has(*i) > 0 && r.bombs.throws.contains_key(i))
}

/// Что возьмёт быстрая клавиша. Еда — та, что испортится раньше, лекарство — то, что сейчас поможет.
pub fn quick(p: &Player, r: &Rules, time: f32, helps: impl Fn(Item) -> bool) -> [Option<Quick>; QUICK] {
    use Item::*;
    // Следующее того же рода по кругу, начиная с того, что выбрано сейчас.
    let cycle = |now: Option<Item>, of: &dyn Fn(Item) -> bool| {
        let mine: Vec<Item> = ALL_ITEMS.into_iter().filter(|i| p.has(*i) > 0 && of(*i)).collect();
        let at = now.and_then(|n| mine.iter().position(|i| *i == n));
        let press = *mine.get(at.map_or(0, |k| (k + 1) % mine.len()))?;
        let show = at.map_or(press, |k| mine[k]);
        Some(Quick { press, show, n: p.has(show) })
    };
    let kind = |f: fn(&sim::rules::Weapon) -> bool| move |i: Item| r.weapon(i).is_some_and(f);
    let one = |i: Item| Quick { press: i, show: i, n: p.has(i) };
    let own = |i: &Item| p.has(*i) > 0;
    let fresh = |i: &Item| own(i) && p.pick_thing(*i, time).is_none_or(|k| !p.things[k].rotten(time));
    let cure = [Tourniquet, Bandage, Splint, Antibiotic, Charcoal, Medkit, Painkiller];
    [
        cycle(p.weapon, &kind(|w| w.melee())),
        cycle(p.weapon, &kind(|w| !w.melee() && !w.gun())),
        cycle(p.weapon, &kind(|w| w.gun())),
        [Bread, Sausage, Can, Rusk].into_iter().find(fresh).map(one),
        Some(Water).filter(own).map(one),
        cure.into_iter().find(|i| own(i) && helps(*i)).map(one),
        cycle(toss(p, r), &|i| r.bombs.throws.contains_key(&i)),
    ]
}

/// Сумка по строкам.
pub fn rows(p: &Player, r: &Rules, time: f32) -> Vec<Row> {
    let mut v: Vec<Row> = ALL_ITEMS
        .into_iter()
        .filter(|i| p.has(*i) > 0)
        .map(|i| {
            let s = r.item(i);
            let weapon = r.weapon(i).is_some();
            let (round, throw, trap) = (r.rounds[i as usize].is_some(), r.bombs.throws.contains_key(&i), r.bombs.traps.contains_key(&i));
            let shot = round || matches!(i, Item::Arrow | Item::Bolt | Item::Silencer);
            let group = if weapon || shot || throw && i != Item::Bottle {
                GROUPS[0]
            } else if s.eaten() || matches!(i, Item::Burner | Item::Tablets | Item::Bottle) {
                GROUPS[1]
            } else if s.medicine() {
                GROUPS[2]
            } else if trap {
                GROUPS[3]
            } else {
                GROUPS[4]
            };
            let verb = match i {
                _ if weapon => (p.weapon != Some(i)).then_some("Взять в руки"),
                Item::Silencer => Some("Надеть или снять"),
                _ if round => Some("Заряжать этим"),
                _ if throw => (p.toss != i).then_some("Бросать это"),
                _ if trap => Some("Поставить"),
                Item::Burner => Some("Вскипятить воду"),
                Item::Tablets => Some("Обеззаразить воду"),
                _ if s.secs <= 0.0 => None,
                _ if s.cook => Some("Сварить"),
                _ if s.water > s.food => Some("Выпить"),
                _ if s.eaten() => Some("Съесть"),
                _ => Some("Применить"),
            };
            let mut note = match p.pick_thing(i, time).map(|k| p.things[k]) {
                Some(t) if t.rotten(time) => "испорчено".into(),
                Some(t) if weapon => {
                    let mut s = vec![];
                    if t.load > 0 {
                        s.push(format!("заряжен {}", t.load));
                    }
                    // Целое оружие износом не хвалим.
                    if t.wear < 0.95 {
                        s.push(format!("износ {:.0}%", (1.0 - t.wear) * 100.0));
                    }
                    s.join(", ")
                }
                Some(t) if s.uses > 0 => format!("хватит на {:.0}", (t.wear * s.uses as f32).round()),
                Some(t) if t.until < f32::MAX => format!("годится ещё {:.0} ч", ((t.until - time) / r.hour).ceil()),
                _ if s.raw => "сырая".into(),
                _ if s.room > 0.0 || s.warm > 0.0 => "надето".into(),
                _ => String::new(),
            };
            if p.weapon == Some(i) {
                note = if note.is_empty() { "в руках".into() } else { format!("в руках, {note}") };
            }
            let n = p.has(i);
            Row { item: i, group, name: s.name.clone(), n, note, kg: s.kg * n as f32, verb }
        })
        .collect();
    v.sort_by_key(|r| GROUPS.iter().position(|g| *g == r.group));
    v
}
const GROUPS: [&str; 5] = ["Оружие", "Еда и вода", "Лекарства", "Ловушки", "Снаряжение"];

pub fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

fn view(g: &Game, me: usize) -> View {
    let (p, r) = (&g.players[me], &g.rules);
    View {
        time: g.time,
        clock: g.clock,
        day: g.day,
        people: g
            .players
            .iter()
            .map(|p| Person {
                p: p.p,
                yaw: p.yaw,
                pitch: p.pitch,
                crouch: p.crouch,
                prone: p.prone || p.asleep.is_some(),
                moving: p.moving,
                running: p.running,
                light: p.light,
                down: p.down,
                fallen: p.fallen,
                weapon: p.weapon,
                swing: p.swing,
            })
            .collect(),
        bodies: g
            .horde
            .bodies
            .iter()
            .enumerate()
            .map(|(i, b)| Walker { id: i as u32, p: b.p, yaw: b.yaw, hp: b.hp, walk: b.walk, speed: b.speed, windup: b.hit.max(0.0), stun: b.stun.max(0.0), hunting: b.mode == sim::Mode::Chase, dead: !b.alive() })
            .collect(),
        flying: g.bottles.iter().map(|b| Flyer { item: b.item, p: b.p, v: b.v }).chain(g.shafts.iter().map(|s| Flyer { item: s.item, p: s.p, v: s.v })).collect(),
        traps: g.traps.iter().map(|t| (t.item, t.p)).collect(),
        fires: g.fires.iter().map(|f| (f.p, f.t)).collect(),
        drops: g.drops.iter().map(|d| (d.item, d.p)).collect(),
        me: Me {
            hp: p.hp,
            food: p.food,
            water: p.water,
            stamina: p.stamina,
            hurt: p.hurt,
            visible: g.visible(me),
            signs: signs(p, r),
            asleep: p.asleep.is_some(),
            weapon: p.weapon,
            arms: arms(p, r),
            spread: spread(p, r),
            draw: p.draw,
            repeat: p.weapon.and_then(|w| r.weapon(w)).is_none_or(|w| w.melee() || w.draw > 0.0 || w.gun() && w.cooldown < 0.15),
            toss: toss(p, r).filter(|t| *t != p.toss),
            quick: quick(p, r, g.time, |i| g.helps(me, i)),
            act: p.act.map(|a| (a.job.label(r).to_string(), (a.done / a.need).clamp(0.0, 1.0))),
            hint: if p.down || p.asleep.is_some() { None } else { g.hint(me) },
            log: p.log.iter().cloned().collect(),
            journal: p.journal.clone(),
            down: p.down,
        },
        summary: g.summary(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::ITEMS;

    fn man() -> (Player, Rules) {
        let r = Rules::standard();
        (Player::new([0.0; 3], &r), r)
    }

    /// Здоровому показывать нечего.
    #[test]
    fn healthy_has_no_signs() {
        let (mut p, r) = man();
        assert_eq!(signs(&p, &r), []);
        p.heat = 35.5;
        p.health.wounds.push(sim::Wound { part: sim::Part::ArmL, kind: Hurt::Cut, size: 0.5, dressed: false, tied: 0.0 });
        let v = signs(&p, &r);
        assert_eq!(v[0], Sign { text: "Рана, левая рука, кровит".into(), bad: true });
        assert_eq!(v[1], Sign { text: "Мёрзнете, 35,5°".into(), bad: false });
    }

    /// Клавиша еды не берёт испорченное, клавиша лечения — бесполезное.
    #[test]
    fn quick_skips_useless() {
        let (mut p, r) = man();
        p.put(Item::Bread, 1, Some(Thing { until: 5.0, ..Thing::new(Item::Bread) }));
        p.put(Item::Can, 2, None);
        p.put(Item::Bandage, 1, None);
        let keys = |t: f32, h: bool| quick(&p, &r, t, |_| h).map(|q| q.map(|q| (q.press, q.n)));
        assert_eq!(keys(1.0, false)[3..], [Some((Item::Bread, 1)), None, None, None]);
        assert_eq!(keys(9.0, true)[3..], [Some((Item::Can, 2)), None, Some((Item::Bandage, 1)), None]);
    }

    /// Повторное нажатие перебирает оружие одного рода и возвращается к первому.
    #[test]
    fn quick_cycles_weapons() {
        let (mut p, r) = man();
        for i in [Item::Knife, Item::Axe, Item::Bat, Item::Rifle, Item::Crossbow] {
            p.put(i, 1, Some(Thing::new(i)));
        }
        let mut seen = vec![];
        for _ in 0..4 {
            let q = quick(&p, &r, 0.0, |_| false)[0].unwrap();
            p.weapon = Some(q.press);
            seen.push(q.press);
        }
        assert_eq!(seen, [Item::Knife, Item::Axe, Item::Bat, Item::Knife]);
        let q = quick(&p, &r, 0.0, |_| false);
        assert_eq!((q[1].unwrap().press, q[2].unwrap().press), (Item::Crossbow, Item::Rifle));
    }

    #[test]
    fn arms_line_counts_rounds() {
        let (mut p, r) = man();
        assert_eq!(arms(&p, &r), "");
        p.put(Item::Pistol, 1, Some(Thing { load: 5, ..Thing::new(Item::Pistol) }));
        p.put(Item::Ammo, 12, None);
        p.weapon = Some(Item::Pistol);
        assert_eq!(arms(&p, &r), "Пистолет 9 мм: 5 из 8, в запасе 12");
    }

    /// Бросать нечего — выбирать нечего; кончились бутылки — выбирается камень.
    #[test]
    fn toss_falls_back() {
        let (mut p, r) = man();
        assert_eq!(toss(&p, &r), None);
        p.put(Item::Stone, 1, None);
        assert_eq!(toss(&p, &r), Some(Item::Stone));
        p.put(Item::Bottle, 1, None);
        assert_eq!(toss(&p, &r), Some(Item::Bottle));
    }

    /// Каждая вещь в сумке одной строкой, по группам.
    #[test]
    fn rows_cover_bag() {
        let (mut p, r) = man();
        ALL_ITEMS.into_iter().for_each(|i| p.put(i, 2, None));
        let v = rows(&p, &r, 0.0);
        assert_eq!(v.len(), ITEMS);
        assert!(v.windows(2).all(|w| GROUPS.iter().position(|g| *g == w[0].group) <= GROUPS.iter().position(|g| *g == w[1].group)));
        assert!(v.iter().all(|r| r.verb.is_some() || !r.name.is_empty()));
    }
}
