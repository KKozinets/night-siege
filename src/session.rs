//! Партия глазами клиента. Единственный модуль, который знает, откуда она берётся: игру всегда ведёт сервер
//! (`net::Client`), в одиночной партии он работает в этой же программе. Остальные модули берут отсюда снимок
//! `View`, изменённые блоки и события звука.
use crate::{
    about::{Deed, about, deed},
    belt::{Doing, Grip, QUICK, Quick, doing, grip, row},
    home::Mark,
    icons::Glyph,
    input::Order,
    mesher::{Marks, home_of},
};
use bevy::prelude::Resource;
use citygen::City;
use net::Client;
use sim::{ALL_ITEMS, Air, Breed, Game, Hurt, Input, Item, Player, Rules, Setup, Summary, Takeoff, Thing, Wound};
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
    /// В городе. Кто не на связи, того не видно.
    pub here: bool,
    /// Упал: сколько секунд его ещё можно поднять.
    pub fallen: Option<f32>,
    pub weapon: Option<Item>,
    /// Сколько секунд осталось до следующего удара.
    pub swing: f32,
    /// Что в руке, кроме оружия, и чем заняты руки: дело и его доля.
    pub thing: Option<Item>,
    pub act: Option<(sim::Job, f32)>,
    /// Целится; насколько натянут лук.
    pub aim: bool,
    pub draw: f32,
}

/// Тело улья для рисования. Между снимками тела сопоставляют по `id`: список может быть неполным и в другом порядке.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Walker {
    pub id: u32,
    pub p: V3,
    pub yaw: f32,
    /// Только что ранено.
    pub hit: bool,
    /// Фаза шага.
    pub walk: f32,
    pub speed: f32,
    /// Замах: сколько секунд до удара, 0 — не бьёт.
    pub windup: f32,
    /// Оглушено ударом: сколько ещё секунд.
    pub stun: f32,
    pub hunting: bool,
    /// Проверяет место: что-то услышало или увидело.
    pub searching: bool,
    pub dead: bool,
    /// Вид: по нему наряд и походка.
    pub breed: Breed,
    /// Нога перебита выстрелом.
    pub lame: bool,
    /// Спит стоя, голова на груди.
    pub asleep: bool,
    /// Притаилось в засаде: ни стона, ни хрипа.
    pub hush: bool,
}

/// Чего не хватает организму: знак на экране игры, слова в сумке. `bad` — здоровье уже уходит или скоро начнёт.
#[derive(Clone, Debug, PartialEq)]
pub struct Sign {
    pub mark: Glyph,
    pub text: String,
    pub bad: bool,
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
    /// Сдвиг нарисованной земли под ногами, как в `sim::Player`.
    pub lift: f32,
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
    /// Насколько замёрз и насколько хочет спать, от 0 до 1.
    pub cold: f32,
    pub sleepy: f32,
    pub bleeding: bool,
    pub asleep: bool,
    pub weapon: Option<Item>,
    /// Стрелковое в руках: сколько заряжено и сколько в запасе. У лука заряда нет.
    pub ammo: Option<(Option<u32>, u32)>,
    pub jammed: bool,
    /// Сколько чего в сумке: по разнице видно, что подобрали.
    pub bag: Vec<u32>,
    /// Есть ли чем заколотить проём.
    pub boards: bool,
    /// Чем заняты руки: номер дела нужен их движениям, подпись — `act`.
    pub job: Option<sim::Job>,
    /// Сколько секунд длится это дело целиком.
    pub need: f32,
    /// Насколько оружие поднято к глазам, от 0 до 1.
    pub sight: f32,
    /// Замах, который ещё не долетел: сколько секунд до касания.
    pub blow: Option<f32>,
    pub muffled: bool,
    /// Разброс оружия сейчас, радианы: на столько расходится прицел.
    pub spread: f32,
    /// Насколько натянут лук, от 0 до 1.
    pub draw: f32,
    /// Удар или выстрел повторяется, пока кнопку держат: холодное оружие, лук, автомат.
    pub repeat: bool,
    /// Нижний ряд, выбранная ячейка и что сделает кнопка удара с тем, что в ней.
    pub quick: [Option<Quick>; QUICK],
    pub hand: u8,
    pub grip: Grip,
    /// Начатое действие: подпись и доля сделанного.
    pub act: Option<(String, f32)>,
    /// Какую вещь сейчас используют.
    pub doing: Option<Doing>,
    /// Из какой ячейки она уйдёт.
    pub spent: Option<usize>,
    pub hint: Option<String>,
    /// Последние сообщения: время и текст.
    pub log: Vec<(f32, String)>,
    pub journal: Vec<(String, Option<Cell>)>,
    pub down: bool,
}

/// Снимок партии после шага.
#[derive(Clone, Debug, Default)]
pub struct View {
    /// Номер своего игрока в `people`.
    pub k: usize,
    pub time: f32,
    /// Часы 0..24.
    pub clock: f32,
    /// Какой идёт день, с первого.
    pub day: u32,
    /// Прожитое время, секунд.
    pub lived: f64,
    /// Тучи, дождь и туман.
    pub air: Air,
    pub people: Vec<Person>,
    /// Имена людей по номерам. Пусто, если играют не по сети.
    pub names: Vec<String>,
    pub bodies: Vec<Walker>,
    /// Бутылки, камни, гранаты, стрелы в полёте.
    pub flying: Vec<Flyer>,
    /// Вещи на земле и поставленные ловушки.
    pub drops: Vec<(Item, V3)>,
    pub traps: Vec<(Item, V3)>,
    /// Горящие места.
    pub fires: Vec<V3>,
    pub me: Me,
    /// Побег на самолёте: этап, вещи, полоса. None в других режимах.
    pub story: Option<sim::StoryView>,
    /// Итог, когда партия кончилась.
    pub summary: Option<Summary>,
    /// Самолёт взлетел: идёт финальная сцена, см. `finale`.
    pub flight: Option<Takeoff>,
}
impl View {
    pub fn name(&self, k: usize) -> String {
        self.names.get(k).filter(|n| !n.is_empty()).cloned().unwrap_or(format!("Игрок {}", k + 1))
    }
    pub fn body(&self, id: u32) -> Option<&Walker> {
        // Обычно список идёт по порядку, и искать не нужно.
        self.bodies.get(id as usize).filter(|b| b.id == id).or_else(|| self.bodies.iter().find(|b| b.id == id))
    }
}

/// Ячейка сумки.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    /// Номер ячейки: первые `QUICK` — нижний ряд.
    pub cell: usize,
    pub item: Item,
    pub name: String,
    pub n: u32,
    /// Вес всех штук.
    pub kg: f32,
    /// Для чего вещь и срок, заряд, износ словами.
    pub about: String,
    pub note: String,
    /// Полоска по нижнему краю: сколько осталось от целого или от срока. None — не расходуется.
    pub left: Option<f32>,
    pub rotten: bool,
    pub held: bool,
    /// Надето на человека.
    pub worn: bool,
    pub deed: Option<Deed>,
}

/// Груз для заголовка сумки: литры занятые и всего, килограммы.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cargo {
    pub litres: f32,
    pub room: f32,
    pub kg: f32,
    /// Груз до стольких килограммов не мешает.
    pub easy: f32,
}

/// Что подставить в партию для проверочного снимка.
#[derive(Clone, Debug, Default)]
pub struct Stage {
    /// Место ног и взгляд: x, y, z, yaw, pitch.
    pub at: Option<[f32; 5]>,
    pub hour: Option<f32>,
    /// Погода, которая уже разошлась в полную силу.
    pub sky: Option<sim::Sky>,
    /// Погода меняется с ясной на эту, и какая доля перемены прошла: у дождя сначала собираются тучи, потом льёт.
    pub front: Option<(sim::Sky, f32)>,
    /// Молния бьёт в стольких блоках впереди.
    pub bolt: Option<f32>,
    /// Поставить тело на столько блоков впереди, второе рядом лежит.
    pub body: Option<f32>,
    /// Дать вещи, записки, раны и болезни, чтобы интерфейс был не пустым.
    pub kit: bool,
    /// Здоровье, еда, вода, силы.
    pub body_at: Option<[f32; 4]>,
    /// Подобрать две банки, антибиотик и куртку.
    pub loot: bool,
    /// Разложить перед игроком все вещи.
    pub drops: bool,
    /// Поставить впереди ловушки, огонь и стрелу в полёте.
    pub traps: bool,
    /// Что держать в руках.
    pub hold: Option<Item>,
    /// Пустые руки.
    pub empty: bool,
    /// Заколотить все окна вокруг.
    pub planks: bool,
    /// Распахнуть их.
    pub ajar: bool,
    /// Уснуть.
    pub sleep: bool,
    /// Закончить партию.
    pub end: bool,
    /// Ещё трое: рядом, поодаль и далеко без сил.
    pub mates: bool,
    /// Полоса: сколько вещей с начала списка убрано, дробная часть — насколько сдвинута следующая.
    pub strip: Option<f32>,
    /// Самолёт: 0 под чехлом, 1 всё поставлено, 2 холодный мотор, 3 прогрет, горят прожекторы.
    pub plane: Option<u8>,
    /// Осада самолёта, которая идёт уже столько секунд.
    pub siege: Option<f32>,
    /// Улей говорит эти слова.
    pub say: Option<String>,
    /// Насколько далеко зашёл побег, см. `quest::sample`.
    pub story: Option<u8>,
    /// Финальная сцена с этой секунды.
    pub film: Option<f32>,
}

/// Осада самолёта до этой секунды с настоящим разумом улья. Человек стоит на месте и невредим, а кто подошёл вплотную, тот падает:
/// так снимок показывает толпу, какой её видит игрок, который держится.
fn besiege(g: &mut Game, secs: f32) {
    const DT: f32 = 1.0 / 30.0;
    let (at, look, all) = (g.players[0].p, [g.players[0].yaw, g.players[0].pitch], g.rules.story.motor.warm);
    g.story.fitted = g.rules.story.needs.iter().map(|n| n.1).collect();
    g.story.cleared.iter_mut().for_each(|c| *c = true);
    g.story.motor = true;
    let mut mind = hive::Mind::new(g);
    for n in 1..=(secs / DT) as u32 {
        (g.story.motor, g.story.choke, g.story.warm) = (true, 0.0, (n as f32 * DT / all).min(0.99));
        let p = &mut g.players[0];
        (p.p, p.hp) = (at, 100.0);
        [p.yaw, p.pitch] = look;
        g.step(DT, &[]);
        mind.tick(g);
        (g.events, g.fx) = Default::default();
        g.horde.bodies.iter_mut().filter(|b| b.alive() && world::dist(b.p, at) < 7.0).for_each(|b| b.mode = sim::Mode::Dead);
    }
}

/// Откуда берётся партия.
enum Source {
    /// Сервер: в этой же программе или на другом компьютере.
    Net(Box<Client>),
    /// Партия в руках у проверочных снимков: им нужно расставлять всё самим.
    Here(Box<Game>),
}

#[derive(Resource)]
pub struct Session {
    from: Source,
    now: View,
    /// Обысканные ящики, чтобы рисовать их открытыми, и какими по счёту они были, когда это считалось.
    marks: Marks,
    stock: Option<u32>,
    /// Ящики, которые стали выглядеть иначе.
    restocked: Vec<Cell>,
    /// Сводка сюжета, подставленная для снимка.
    staged: Option<sim::StoryView>,
}

impl Session {
    /// Партия, которая уже идёт на сервере. Город к этому времени построен.
    pub fn net(mut c: Client) -> Self {
        // Звуки, накопленные на экране загрузки, уже отзвучали.
        c.take_fx();
        let mut now = net_view(&c);
        [now.people[now.k].yaw, now.people[now.k].pitch] = c.look();
        let mut s = Session { from: Source::Net(Box::new(c)), now, marks: Marks::default(), stock: None, restocked: vec![], staged: None };
        s.restock();
        s
    }
    /// Партия для снимков. Город строится несколько секунд, поэтому зовут из фонового потока.
    /// Ошибка — текст для экрана.
    pub fn here(setup: Setup) -> Result<Self, String> {
        let game = Game::start(setup, Rules::standard())?;
        let now = view(&game);
        let mut s = Session { from: Source::Here(Box::new(game)), now, marks: Marks::default(), stock: None, restocked: vec![], staged: None };
        s.restock();
        Ok(s)
    }
    /// Рядом с человеком нечего открыть и взять, в какой бы комнате он ни начал.
    #[cfg(test)]
    pub fn bare(mut self) -> Self {
        self.now.me.hint = None;
        self
    }
    /// Пересчитать, как выглядят ящики, если что-то обыскали.
    fn restock(&mut self) {
        let stock = match &self.from {
            Source::Net(c) => c.view().stock,
            Source::Here(g) => g.opened.len() as u32,
        };
        if self.stock == Some(stock) {
            return;
        }
        self.stock = Some(stock);
        let mark = |c: Cell| {
            let (opened, kept, bare) = match &self.from {
                Source::Net(n) => {
                    let v = n.view();
                    (v.opened.contains(&c), v.kept.contains(&c), v.bare.contains(&c))
                }
                Source::Here(g) => (g.opened.contains(&c), g.kept(c), g.bare(c)),
            };
            match (opened, kept, bare) {
                (true, true, _) => Mark::Kept,
                (true, ..) => Mark::Empty,
                (_, _, true) => Mark::Bare,
                _ => Mark::Shut,
            }
        };
        let mut new = Marks::default();
        for b in &self.city().boxes {
            let m = mark(b.0);
            if m != Mark::Shut {
                new.entry(home_of(b.0)).or_default().push((b.0, m));
            }
        }
        for (a, b) in [(&new, &self.marks), (&self.marks, &new)] {
            self.restocked.extend(a.iter().filter(|(k, l)| b.get(*k) != Some(*l)).flat_map(|(k, l)| l.iter().filter(|m| !b.get(k).is_some_and(|o| o.contains(m)))).map(|m| m.0));
        }
        self.marks = new;
    }
    /// Как выглядят тронутые ящики.
    pub fn marks(&self) -> &Marks {
        &self.marks
    }
    /// Забрать ящики, которые стали выглядеть иначе.
    pub fn take_restocked(&mut self) -> Vec<Cell> {
        std::mem::take(&mut self.restocked)
    }

    /// Кадр: отдать ввод, забрать новое состояние.
    pub fn step(&mut self, dt: f32, i: Input) {
        match &mut self.from {
            Source::Net(c) => {
                c.poll(dt, &i);
                // Пока связи нет, картинка стоит. После возвращения ждём и сумку: пустая, а потом полная выглядела бы как находка.
                if c.settled() {
                    self.now = net_view(c);
                }
            }
            Source::Here(g) => {
                g.step(dt, &[i]);
                // События для разума улья забирает hive; без него список не должен расти.
                g.events.clear();
                self.now = view(g);
                self.now.story = self.staged.clone().or(self.now.story.take());
            }
        }
        self.restock();
    }
    /// Что лежит в ячейке и сколько.
    pub fn at(&self, c: usize) -> Option<(Item, u32)> {
        self.parts().0.pile(c).map(|p| (p.item, p.n))
    }
    /// Первая ячейка с такой вещью.
    pub fn find(&self, i: Item) -> Option<usize> {
        self.parts().0.source(i, self.now.time)
    }
    /// Переложить всё из этой ячейки в ряд или из ряда в сумку.
    pub fn across(&self, c: usize) -> Option<Order> {
        let p = self.parts().0;
        Some(Order::Move(c, p.across(c)?, p.pile(c)?.n))
    }
    /// Что со связью. У партии для снимков её нет.
    pub fn phase(&self) -> net::Phase {
        if let Source::Net(c) = &self.from { c.phase() } else { net::Phase::Playing }
    }
    /// Вход через интернет: код видит только создатель.
    pub fn door(&self) -> net::far::Door {
        if let Source::Net(c) = &self.from { c.door() } else { net::far::Door::Shut }
    }
    /// Создателя партии больше нет, гость досматривает финал и итог.
    pub fn alone(&self) -> bool {
        matches!(&self.from, Source::Net(c) if c.alone())
    }
    /// Партию ведёт этот компьютер: отчёты об ошибках остаются на нём же.
    pub fn hosts(&self) -> bool {
        if let Source::Net(c) = &self.from { c.hosts() } else { true }
    }
    /// Отправить отчёт создателю и узнать, что с ним.
    pub fn report(&mut self, data: Vec<u8>) {
        if let Source::Net(c) = &mut self.from {
            c.report(data);
        }
    }
    pub fn posting(&mut self) -> Option<net::Posting> {
        if let Source::Net(c) = &mut self.from { c.posting() } else { None }
    }
    /// Для отчёта: город, имя создателя, задержка до него в миллисекундах.
    pub fn facts(&self) -> (Setup, String, u16) {
        match &self.from {
            Source::Net(c) => (*c.setup(), c.members().get(c.host_index()).map_or(String::new(), |m| m.name.clone()), if c.hosts() { 0 } else { (c.traffic().rtt * 1000.0) as u16 }),
            Source::Here(g) => (g.setup, String::new(), 0),
        }
    }
    /// Сколько секунд ещё ждать пропавшую связь.
    pub fn patience(&self) -> f32 {
        if let Source::Net(c) = &self.from { c.patience() } else { 0.0 }
    }
    /// Остановить партию. Получится, только пока в ней один человек.
    pub fn pause(&mut self, on: bool) {
        if let Source::Net(c) = &mut self.from {
            c.pause(on);
        }
    }
    /// Забрать связь: все вернулись в лобби или партия потеряна.
    pub fn into_client(self) -> Option<Client> {
        if let Source::Net(c) = self.from { Some(*c) } else { None }
    }
    /// Собрать всех снова после итога может только создатель партии.
    pub fn can_gather(&self) -> bool {
        matches!(&self.from, Source::Net(c) if self.now.people.len() > 1 && c.host_index() == c.my_index())
    }
    pub fn gather(&mut self) {
        if let Source::Net(c) = &mut self.from {
            c.again();
        }
    }
    /// Настоящая ли это партия: снимки в рекорды не идут.
    pub fn real(&self) -> bool {
        matches!(self.from, Source::Net(_))
    }
    fn parts(&self) -> (&Player, &Rules, &City) {
        match &self.from {
            Source::Net(c) => (&c.view().me, c.rules(), c.city().expect("партия идёт, город построен")),
            Source::Here(g) => (&g.players[0], &g.rules, &g.c),
        }
    }

    /// Такое надевают сами, как только взяли.
    pub fn worn(&self, i: Item) -> bool {
        let s = self.parts().1.item(i);
        s.room > 0.0 || s.warm > 0.0
    }
    /// Сколько секунд мотор самолёта греется целиком.
    pub fn warming(&self) -> f32 {
        self.parts().1.story.motor.warm
    }
    /// Номер своего игрока в `View::people`.
    pub fn me(&self) -> usize {
        self.now.k
    }
    pub fn now(&self) -> &View {
        &self.now
    }
    pub fn world(&self) -> &World {
        &self.parts().2.w
    }
    /// На сколько нарисованная земля в точке выше блоков под ней: туда ставятся тела и вещи.
    pub fn rise(&self, p: [f32; 3]) -> f32 {
        let w = self.world();
        world::ground::lift(&|c| w.get(c), p)
    }
    /// Для снимков: чем заняты руки и какая доля дела сделана. Сама партия стоит.
    pub fn busy(&mut self, b: Option<(sim::Job, f32)>) {
        if let Some((job, part)) = b {
            let need = if let sim::Job::Use(i) = job { self.parts().1.item(i).secs } else { 1.0 };
            let what = doing(job, part * need, need, self.parts().1);
            self.now.me.spent = what.as_ref().and_then(|d| self.parts().0.source(d.item, self.now.time));
            (self.now.me.job, self.now.me.act, self.now.me.doing) = (Some(job), Some((String::new(), part)), what);
        }
    }
    /// Во что упрётся удар прямо сейчас, если смотреть туда: тело (его номер в улье), блок или воздух. Правило то же, что у партии.
    /// Стреляющее в руках не бьёт, поэтому для него None.
    pub fn touch(&self, yaw: f32, pitch: f32) -> Option<sim::Touch> {
        let (p, r, c) = self.parts();
        let w = match p.weapon {
            Some(i) => r.weapon(i).filter(|w| w.melee())?,
            None => &r.fists,
        };
        let (eye, at) = (p.eye(), self.now.people[self.me()].p);
        let eye = std::array::from_fn(|i| eye[i] + at[i] - p.p[i]);
        let look = [-yaw.sin() * pitch.cos(), pitch.sin(), -yaw.cos() * pitch.cos()];
        let bodies = self.now.bodies.iter().filter(|b| !b.dead).map(|b| (b.id as usize, b.p));
        Some(sim::touch(w, &c.w, eye, look, bodies))
    }
    /// Для раскадровки: зомби в городе нет, движениям никто не мешает.
    pub fn calm(&mut self) {
        if let Source::Here(g) = &mut self.from {
            g.horde.bodies.clear();
            g.horde.sleepers.clear();
        }
    }
    /// Правила того, что в руках. У пустых рук — кулаки.
    /// Сколько секунд едят, пьют или накладывают эту вещь.
    pub fn secs(&self, i: Item) -> f32 {
        self.parts().1.item(i).secs
    }
    pub fn arm(&self, i: Option<Item>) -> &sim::rules::Weapon {
        let r = self.parts().1;
        i.and_then(|i| r.weapon(i)).unwrap_or(&r.fists)
    }
    /// Забрать изменённые блоки.
    pub fn take_dirty(&mut self) -> Vec<Cell> {
        match &mut self.from {
            Source::Net(c) => c.take_dirty(),
            Source::Here(g) => std::mem::take(&mut g.c.w.dirty),
        }
    }
    /// Забрать звуки и вспышки.
    pub fn take_fx(&mut self) -> Vec<(Fx, V3)> {
        match &mut self.from {
            Source::Net(c) => c.take_fx(),
            Source::Here(g) => std::mem::take(&mut g.fx),
        }
    }
    /// Имя предмета, как его видит игрок.
    pub fn item_name(&self, i: Item) -> &str {
        &self.parts().1.item(i).name
    }
    /// Раны своего человека: для рисунка тела.
    pub fn wounds(&self) -> &[Wound] {
        &self.parts().0.health.wounds
    }
    /// Ячейки сумки: оружие, еда, лекарства, ловушки, снаряжение.
    pub fn rows(&self) -> Vec<Row> {
        let (p, r, _) = self.parts();
        rows(p, r, self.now.time, |i| p.helps(i, r))
    }
    pub fn cargo(&self) -> Cargo {
        let (p, r, _) = self.parts();
        Cargo { litres: p.litres(r), room: p.room(r), kg: p.kg(r), easy: r.needs.load.easy }
    }
    /// Место из записки словами: дом, этаж, сколько идти и куда.
    pub fn place(&self, c: Cell) -> String {
        let way = self.way(c);
        self.building(c).map_or_else(|| format!("{}, {way}", self.city().district(c[0], c[2])), |b| format!("{b}, {way}"))
    }
    pub fn city(&self) -> &City {
        self.parts().2
    }
    /// Из какого числа построен город.
    pub fn seed(&self) -> u64 {
        match &self.from {
            Source::Net(c) => c.seed().unwrap_or_default(),
            Source::Here(g) => g.setup.seed,
        }
    }
    /// Сколько идти до места и куда.
    pub fn way(&self, c: Cell) -> String {
        let me = self.now.people[self.me()].p;
        let (dx, dz) = (c[0] as f32 - me[0], c[2] as f32 - me[2]);
        let side = ["восток", "юго-восток", "юг", "юго-запад", "запад", "северо-запад", "север", "северо-восток"];
        let k = (dz.atan2(dx) / std::f32::consts::FRAC_PI_4).round().rem_euclid(8.0) as usize % 8;
        format!("{:.0} м на {}", (dx * dx + dz * dz).sqrt(), side[k])
    }
    /// Дом и этаж. None — под открытым небом.
    pub fn building(&self, c: Cell) -> Option<String> {
        let city = self.city();
        let p = &city.places[city.place_at(c)?];
        let floor = (c[1] - G - 1).div_euclid(FLOOR) + 1;
        let floor = if floor > p.floors { "крыша".into() } else if floor < 1 { "подвал".into() } else { format!("{floor} этаж") };
        Some(format!("{}, {floor}", p.name))
    }
    /// Останавливается ли партия на паузе. По сети остальные продолжают играть.
    pub fn pausable(&self) -> bool {
        self.now.people.len() == 1
    }

    /// Бой для замера: вокруг всегда `n` живых тел, человек без промаха палит по ближнему, убитые остаются лежать.
    /// Здоровье и патроны не кончаются. Возвращает взгляд и сколько миллисекунд заняла сама партия: в настоящей игре она
    /// идёт в своём потоке и кадр не держит.
    pub fn brawl(&mut self, n: usize, dt: f32, light: bool) -> (f32, f32, f32) {
        let Source::Here(g) = &mut self.from else { return (0.0, 0.0, 0.0) };
        let me = g.players[0].p;
        let flat = |p: V3| (p[0] - me[0]).hypot(p[2] - me[2]);
        let near = |b: &sim::Body| b.alive() && !b.asleep && flat(b.p) < 24.0 && (b.p[1] - me[1]).abs() < 3.0;
        let lack = n.saturating_sub(g.horde.bodies.iter().filter(|b| near(b)).count());
        // Тело с другого этажа пошло бы к своей прежней дороге по воздуху.
        let mut spare: Vec<usize> = (0..g.horde.bodies.len()).filter(|i| { let b = &g.horde.bodies[*i]; b.alive() && flat(b.p) >= 24.0 && (b.p[1] - me[1]).abs() < 2.0 }).collect();
        let look = g.players[0].yaw;
        for k in 0..lack {
            let Some(i) = spare.pop() else { break };
            // Места по кругу, чаще перед глазами. Число берём от номера тела: повтор замера расставит так же.
            let at = (0..40u32).find_map(|t| {
                let r = |j: u32| ((i as u32 * 7919 + t * 104_729 + j * 31 + k as u32).wrapping_mul(2_654_435_761) >> 8 & 0xFFFF) as f32 / 65535.0;
                let (a, d) = (look + (r(1) - 0.5) * 2.4, 4.0 + 13.0 * r(2));
                let p = [me[0] - a.sin() * d, me[1], me[2] - a.cos() * d];
                let c = world::cell([p[0], p[1] + 0.1, p[2]]);
                let free = |y: i32| !g.c.w.get([c[0], c[1] + y, c[2]]).solid();
                (free(0) && free(1) && !free(-1)).then_some(p)
            });
            if let Some(p) = at {
                let b = &mut g.horde.bodies[i];
                (b.p, b.mode, b.target, b.aware, b.sees) = (p, sim::Mode::Chase, Some(0), 1.0, true);
            }
        }
        let p = &mut g.players[0];
        (p.hp, p.stamina, p.food, p.water) = (100.0, 100.0, 90.0, 90.0);
        p.health.wounds.clear();
        if let Some(a) = p.weapon.and_then(|i| g.rules.weapon(i)).and_then(|w| w.ammo.first().copied())
            && p.has(a) < 60
        {
            p.put(a, 120, None);
        }
        let eye = p.eye();
        let to = g.horde.bodies.iter().filter(|b| near(b)).min_by(|a, b| flat(a.p).total_cmp(&flat(b.p))).map(|b| b.p);
        let (yaw, pitch) = to.map_or((p.yaw, 0.0), |q| {
            let d = [q[0] - eye[0], q[1] + 1.2 - eye[1], q[2] - eye[2]];
            ((-d[0]).atan2(-d[2]), d[1].atan2(d[0].hypot(d[2])))
        });
        let began = std::time::Instant::now();
        self.step(dt, Input { yaw, pitch, attack: true, light, ..Default::default() });
        (yaw, pitch, began.elapsed().as_secs_f32() * 1000.0)
    }

    /// Расставить партию для проверочного снимка.
    pub fn stage(&mut self, s: &Stage) {
        let Source::Here(g) = &mut self.from else { return };
        if let Some(h) = s.hour {
            g.clock = h;
        }
        if let Some(sky) = s.sky {
            let w = &mut g.weather;
            (w.sky, w.power, w.left) = (sky, 1.0, 1e9);
            let (wet, fog) = (matches!(sky, sim::Sky::Rain | sim::Sky::Storm) as u8 as f32, (sky == sim::Sky::Fog) as u8 as f32);
            w.air = Air { cloud: wet, rain: wet, fog };
        }
        if let Some((sky, k)) = s.front {
            let wet = f32::from(u8::from(matches!(sky, sim::Sky::Rain | sim::Sky::Storm)));
            g.weather.air = Air { cloud: wet * (k * 2.0).min(1.0), rain: wet * (k * 2.0 - 1.0).max(0.0), fog: if sky == sim::Sky::Fog { k } else { 0.0 } };
        }
        if let Some(d) = s.bolt {
            let p = &g.players[0];
            g.fx.push((Fx::Thunder, [p.p[0] - p.yaw.sin() * d, p.p[1], p.p[2] - p.yaw.cos() * d]));
        }
        if let Some(n) = s.strip {
            for i in 0..g.story.cleared.len() {
                let part = (n - i as f32).clamp(0.0, 1.0);
                (g.story.cleared[i], g.story.hauled[i]) = (part >= 1.0, part);
            }
        }
        if let Some(n) = s.plane {
            let all: Vec<u32> = g.rules.story.needs.iter().map(|need| if n > 0 { need.1 } else { 0 }).collect();
            (g.story.fitted, g.story.motor, g.story.warm, g.story.lamps) = (all, n > 1, if n > 2 { 1.0 } else { 0.05 }, if n > 2 { 900.0 } else { 0.0 });
        }
        let p = &mut g.players[0];
        if let Some([x, y, z, yaw, pitch]) = s.at {
            (p.p, p.yaw, p.pitch) = ([x, y, z], yaw, pitch);
        }
        if let Some(secs) = s.siege {
            besiege(g, secs);
        }
        let p = &mut g.players[0];
        if s.kit {
            // Снимков за запуск бывает несколько: вещи не копятся.
            p.strip();
            let time = g.time;
            let mut give = |i: Item, n: u32, wear: f32, until: f32| {
                let thing = g.rules.tracked(i).then(|| Thing { wear, until, load: if i == Item::Pistol { 5 } else { 0 }, round: (i == Item::Pistol).then_some(Item::Ammo), ..Thing::new(i) });
                (0..n).for_each(|_| p.put(i, 1, thing));
            };
            use Item::*;
            for (i, n) in [(Backpack, 1), (Vest, 1), (Jacket, 1), (Knife, 1), (Pistol, 1), (Ammo, 12), (Can, 2), (Water, 3), (RawWater, 1), (Bandage, 2), (Splint, 1), (Antibiotic, 1), (Boards, 1), (Pick, 3), (Grain, 1), (Stone, 2), (Arrow, 7), (Snare, 1)] {
                give(i, n, 1.0, f32::MAX);
            }
            give(Bread, 1, 1.0, time + 600.0);
            give(Sausage, 1, 1.0, time - 1.0);
            give(Burner, 1, 0.625, f32::MAX);
            give(SportBow, 1, 0.55, f32::MAX);
            // Ряд, каким его собирает человек.
            for (c, i) in [(2, SportBow), (3, Stone), (5, Bread), (6, Water), (7, Bandage), (8, Snare)] {
                if let Some(from) = p.source(i, time) {
                    p.shift(&g.rules, from, c, u32::MAX);
                }
            }
            p.wield(Pistol, None);
            (p.hp, p.food, p.water, p.stamina, p.tired, p.heat) = (64.0, 38.0, 71.0, 85.0, 63.0, 35.7);
            p.health.wounds = vec![sim::Wound { part: sim::Part::ArmL, kind: Hurt::Cut, size: 0.6, dressed: false, tied: 0.0 }, sim::Wound { part: sim::Part::LegR, kind: Hurt::Bruise, size: 0.4, dressed: false, tied: 0.0 }];
            p.health.germ = 23.0;
            // Записки из этого же города: настоящие тексты и места.
            p.journal = g.c.notes.values().take(4).cloned().collect();
        }
        if let Some(v) = s.body_at {
            [p.hp, p.food, p.water, p.stamina] = v;
        }
        if s.loot {
            p.put(Item::Can, 2, None);
            p.put(Item::Antibiotic, 1, None);
            p.put(Item::Jacket, 1, None);
        }
        let p = &g.players[0];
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
                g.traps.push(sim::Trap { item: i, p: put(2.4 + (k % 2) as f32 * 0.9, k as f32 * 0.75 - 2.2), by: 0, t: 0.0 });
            }
            g.fires.push(sim::Fire { p: put(6.0, 0.5), t: 9.0, by: 0 });
            let p = put(2.2, -0.6);
            g.shafts.push(sim::Shaft { p: [p[0], p[1] + 1.6, p[2]], v: [fx * 1.5 - fz * 1.5, 0.2, fz * 1.5 + fx * 1.5], item: Arrow, damage: 0.0, stealth: 0.0, by: 0 });
        }
        if s.empty {
            let p = &mut g.players[0];
            let c = (0..QUICK).find(|c| p.pile(*c).is_none()).unwrap_or(0);
            p.select(c);
            p.swing = 0.0;
        }
        if let Some(i) = s.hold {
            let p = &mut g.players[0];
            if p.has(i) == 0 {
                let w = g.rules.weapon(i).cloned();
                let ammo = w.as_ref().and_then(|w| w.ammo.first().copied());
                p.put(i, 1, g.rules.tracked(i).then(|| Thing { load: w.map_or(0, |w| w.mag), round: ammo, ..Thing::new(i) }));
                ammo.into_iter().for_each(|a| p.put(a, 24, None));
            }
            if i.arm() {
                p.wield(i, None);
            } else if let Some(c) = p.source(i, g.time) {
                let to = if c < QUICK { c } else { p.across(c).unwrap_or(0) };
                p.shift(&g.rules, c, to, u32::MAX);
                p.select(to);
            }
            p.swing = 0.0;
        }
        if let Some(to) = [(s.planks, world::B::Planks), (s.ajar, world::B::Sash)].into_iter().find(|v| v.0).map(|v| v.1) {
            let c = world::cell(at);
            for x in -8..=8 {
                for y in 0..=3 {
                    for z in -8..=8 {
                        let q = [c[0] + x, c[1] + y, c[2] + z];
                        if g.c.w.get(q) == world::B::Glass {
                            g.c.w.set(q, to);
                        }
                    }
                }
            }
        }
        if s.mates {
            while g.join().is_some() {}
            for (k, (f, r)) in [(7.0, 1.5), (46.0, -30.0), (-190.0, 60.0)].into_iter().enumerate() {
                let p = put(f, r);
                // Ставим на землю или крышу: место выбрано наугад.
                let [x, _, z] = world::cell(p);
                let y = (1..world::NY - 2).rev().find(|y| g.c.w.get([x, *y - 1, z]).solid()).unwrap_or(G + 1);
                (g.players[k + 1].p, g.players[k + 1].yaw) = ([p[0], y as f32, p[2]], 1.0 + 1.7 * k as f32);
            }
            g.players[3].fallen = Some(41.0);
        }
        if s.sleep {
            g.players[0].asleep = Some(sim::Sleep { t: 0.0, faint: true, rest: 1.0 });
            g.players[0].tired = 99.0;
        }
        if let Some(v) = &s.say {
            crate::keeper::speak(g, v);
        }
        if let Some(t) = s.film {
            // Рядом стоит самолёт или нет, снимку всё равно: летят все, кроме последнего из четверых.
            g.depart(&[true, true, true, false]);
            g.flight.iter_mut().for_each(|f| f.t = t);
        }
        if s.end {
            g.harm(0, 1000.0, sim::Cause::Thirst);
        }
        self.now = view(g);
        if let Some(far) = s.story {
            // Сводка для снимка держится, пока её не заменит новая расстановка.
            self.staged = Some(crate::quest::sample(self.city(), far));
        }
        self.now.story = self.staged.clone().or(self.now.story.take());
    }
}

/// Раны, болезни и прочее, что не в порядке, самое срочное первым. Ушибы проходят сами, их видно только на теле.
pub fn signs(p: &Player, r: &Rules) -> Vec<Sign> {
    let h = &p.health;
    let mut v = vec![];
    let mut add = |mark: Glyph, bad: bool, text: String| v.push(Sign { mark, text, bad });
    let open = |k: Hurt| h.wounds.iter().filter(|w| w.kind == k && !w.dressed).count();
    if h.bleeding() {
        add(Glyph::Blood, true, "Кровь идёт".into());
    }
    if p.heat < r.needs.cold.shiver {
        let bad = p.heat < r.needs.cold.freeze;
        add(Glyph::Cold, bad, format!("{}, {:.1}°", if bad { "Коченеете" } else { "Мёрзнете" }, p.heat).replace('.', ","));
    }
    if h.poison > 0.0 {
        add(Glyph::Poison, true, format!("Отравление {:.0}%", h.poison.ceil()));
    }
    if open(Hurt::Fracture) > 0 {
        add(Glyph::Fracture, true, "Перелом без шины".into());
    }
    if h.germ > 0.0 {
        add(Glyph::Germ, true, format!("Заражение {:.0}%", h.germ.ceil()));
    }
    if open(Hurt::Burn) > 0 {
        add(Glyph::Burn, false, "Ожог не перевязан".into());
    }
    // Ниже пяти лекарства не помогают, и делать с этим нечего.
    if h.illness > 5.0 {
        add(Glyph::Illness, h.illness > r.health.illness_bad, format!("Болезнь {:.0}%", h.illness));
    }
    if p.tired > r.needs.sleep.sleepy {
        let bad = p.tired > 85.0;
        add(Glyph::Tired, bad, if bad { "Засыпаете на ходу" } else { "Хочется спать" }.into());
    }
    if p.over(r) > 0.0 {
        add(Glyph::Load, false, "Тяжело идти".into());
    }
    if p.slime > 0.0 {
        add(Glyph::Slime, false, format!("Запах улья ещё {:.0} с", p.slime.ceil()));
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

/// Заряжено и в запасе. None — в руках ничего стреляющего.
pub fn ammo(p: &Player, r: &Rules) -> Option<(Option<u32>, u32)> {
    let w = p.weapon.and_then(|i| r.weapon(i)).filter(|w| !w.melee())?;
    let spare = w.ammo.iter().map(|a| p.has(*a)).sum();
    Some(((w.mag > 0).then(|| p.armed().map_or(0, |t| t.load)), spare))
}

/// Разброс, как его считает партия при выстреле.
pub fn spread(p: &Player, r: &Rules) -> f32 {
    match p.weapon.and_then(|w| r.weapon(w)) {
        Some(w) if !w.melee() => p.spread(w),
        _ => 0.0,
    }
}

/// Занятые ячейки ряда и сумки по порядку.
pub fn rows(p: &Player, r: &Rules, time: f32, helps: impl Fn(Item) -> bool) -> Vec<Row> {
    p.piles()
        .map(|(cell, pile)| {
            let (i, n) = (pile.item, pile.n);
            let s = r.item(i);
            // В стопке показана та штука, которую возьмут первой.
            let t = p.first(cell, time);
            let rotten = t.is_some_and(|t| t.rotten(time));
            let ages = t.filter(|t| t.until < f32::MAX);
            let left = ages.map(|t| if rotten { 1.0 } else { ((t.until - time) / (s.fresh * r.hour).max(1.0)).clamp(0.04, 1.0) }).or(t.filter(|_| i.arm() || s.uses > 0).map(|t| t.wear)).map(|v| (v * 50.0).ceil() / 50.0);
            let held = p.hand as usize == cell;
            // Надевают первую такую вещь, остальные запасные.
            let worn = (s.room > 0.0 || s.warm > 0.0) && !p.cells[..cell].iter().flatten().any(|q| q.item == i);
            let mut note = vec![];
            if held {
                note.push("В руках".to_string());
            }
            if worn && s.warm > 0.0 {
                note.push(format!("Надето, теплее на {:.0}°", s.warm));
            } else if worn {
                note.push(format!("Надето, места больше на {:.0} л", s.room));
            }
            if let Some(t) = ages {
                note.push(if rotten { "Испорчено".into() } else { format!("Годится ещё {:.0} ч", ((t.until - time) / r.hour).ceil()) });
            }
            if let Some(t) = t {
                if let Some(w) = r.weapon(i).filter(|w| w.mag > 0) {
                    note.push(format!("Заряжено {} из {}", t.load, w.mag));
                }
                if t.muffler.is_some() {
                    note.push("С глушителем".into());
                }
                if i.arm() && t.wear < 0.95 {
                    note.push(format!("Износ {:.0}%", (1.0 - t.wear) * 100.0));
                } else if s.uses > 0 && i != Item::Silencer {
                    note.push(format!("Хватит на {:.0}", (t.wear * s.uses as f32).round()));
                }
            }
            let deed = deed(p, r, i, time, helps(i)).filter(|_| !(i.arm() && held));
            Row { cell, item: i, name: s.name.clone(), n, kg: s.kg * n as f32, about: about(i, r), note: note.join(". "), left, rotten, held, worn, deed }
        })
        .collect()
}

pub fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

fn person(p: &Player) -> Person {
    Person {
        p: p.p,
        yaw: p.yaw,
        pitch: p.pitch,
        crouch: p.crouch,
        prone: p.prone || p.asleep.is_some(),
        moving: p.moving,
        running: p.running,
        light: p.light,
        down: p.down,
        here: p.away.is_none(),
        fallen: p.fallen.filter(|_| p.away.is_none()),
        weapon: p.weapon,
        swing: p.swing,
        thing: p.cells.get(p.hand as usize).and_then(|c| Some(c.as_ref()?.item)).filter(|i| !i.arm()),
        act: p.act.map(|a| (a.job, (a.done / a.need.max(0.01)).clamp(0.0, 1.0))),
        aim: p.sight > 0.0,
        draw: p.draw,
    }
}

/// Свой человек для интерфейса.
fn me(p: &Player, r: &Rules, time: f32, visible: f32, hint: Option<String>) -> Me {
    let cold = r.needs.cold.shiver + 0.1;
    Me {
        lift: p.lift,
        hp: p.hp,
        food: p.food,
        water: p.water,
        stamina: p.stamina,
        hurt: p.hurt,
        visible,
        signs: signs(p, r),
        asleep: p.asleep.is_some(),
        weapon: p.weapon,
        cold: ((cold - p.heat) / (cold - r.needs.cold.freeze)).clamp(0.0, 1.0),
        sleepy: ((p.tired - r.needs.sleep.sleepy) / (100.0 - r.needs.sleep.sleepy)).clamp(0.0, 1.0),
        bleeding: p.health.bleeding(),
        ammo: ammo(p, r),
        jammed: p.armed().is_some_and(|t| t.jammed),
        bag: ALL_ITEMS.map(|i| p.has(i)).to_vec(),
        boards: p.has(Item::Boards) > 0,
        job: p.act.map(|a| a.job),
        need: p.act.map_or(0.0, |a| a.need),
        sight: p.sight,
        blow: p.blow.map(|b| b.left),
        muffled: p.armed().is_some_and(|t| t.muffler.is_some()),
        spread: spread(p, r),
        draw: p.draw,
        repeat: p.weapon.and_then(|w| r.weapon(w)).is_none_or(|w| w.melee() || w.draw > 0.0 || w.gun() && w.cooldown < 0.15),
        quick: row(p, r, time),
        hand: p.hand,
        grip: grip(p.held().map(|h| h.item), r),
        spent: p.act.and_then(|a| if let sim::Job::Use(i) | sim::Job::Place(i) = a.job { p.source(i, time) } else { None }),
        doing: p.act.and_then(|a| doing(a.job, a.done, a.need, r)),
        act: p.act.map(|a| (a.job.label(r).to_string(), (a.done / a.need).clamp(0.0, 1.0))),
        hint: hint.filter(|_| p.up() && p.asleep.is_none()),
        log: p.log.iter().cloned().collect(),
        journal: p.journal.clone(),
        down: p.down,
    }
}

fn view(g: &Game) -> View {
    let p = &g.players[0];
    View {
        k: 0,
        time: g.time,
        clock: g.clock,
        day: g.day,
        lived: g.lived,
        air: g.weather.air,
        people: g.players.iter().map(person).collect(),
        names: vec![],
        bodies: g
            .horde
            .bodies
            .iter()
            .enumerate()
            .map(|(i, b)| Walker { id: i as u32, p: b.p, yaw: b.yaw, hit: b.stun > 0.0, walk: b.walk, speed: b.speed, windup: b.hit.max(0.0), stun: b.stun.max(0.0), hunting: b.mode == sim::Mode::Chase, searching: matches!(b.mode, sim::Mode::Look { .. }), dead: !b.alive(), breed: b.breed, lame: b.limps(), asleep: b.asleep, hush: g.horde.silent(i) })
            .collect(),
        flying: g.bottles.iter().map(|b| Flyer { item: b.item, p: b.p, v: b.v }).chain(g.shafts.iter().map(|s| Flyer { item: s.item, p: s.p, v: s.v })).collect(),
        traps: g.traps.iter().map(|t| (t.item, t.p)).collect(),
        fires: g.fires.iter().map(|f| f.p).collect(),
        drops: g.drops.iter().map(|d| (d.item, d.p)).collect(),
        me: me(p, &g.rules, g.time, g.visible(0), g.hint(0)),
        story: g.story_view(),
        summary: g.summary(),
        flight: g.flight,
    }
}

/// То же самое из того, что прислал сервер. Места уже сглажены между тиками.
fn net_view(c: &Client) -> View {
    let v = c.view();
    // Своё имя нужно в титрах: без него там стоял бы «Игрок 1». Один играет без имени, он «Вы».
    let own = c.members().get(c.my_index()).filter(|_| !v.others.is_empty()).map(|m| m.name.clone()).unwrap_or_default();
    let mut people = vec![(v.k, person(&v.me), own)];
    people.extend(v.others.iter().map(|m| (m.k, person(&m.player), m.name.clone())));
    people.sort_by_key(|p| p.0);
    let mut own = me(&v.me, c.rules(), v.time, v.visible, v.hint.clone());
    // Партия зовёт людей номерами, а на экране у них имена.
    for (k, _, name) in people.iter().filter(|p| p.0 != v.k) {
        own.log.iter_mut().for_each(|l| l.1 = l.1.replace(&format!("Игрок {} ", k + 1), &format!("{name} ")));
    }
    View {
        k: v.k,
        time: v.time,
        clock: v.clock,
        day: v.day,
        lived: v.lived,
        air: v.air,
        names: people.iter().map(|p| p.2.clone()).collect(),
        people: people.into_iter().map(|p| p.1).collect(),
        bodies: v
            .bodies
            .iter()
            .map(|b| Walker { id: b.id as u32, p: b.p, yaw: b.yaw, hit: b.stun > 0.0, walk: b.walk, speed: b.speed, windup: if b.hit > 0.0 { (0.5 - b.hit).max(0.01) } else { 0.0 }, stun: b.stun, hunting: b.chase, searching: b.look, dead: !b.alive, breed: b.breed, lame: b.lame, asleep: b.asleep, hush: b.hush })
            .collect(),
        flying: v.bottles.iter().chain(&v.shafts).map(|f| Flyer { item: f.item, p: f.p, v: f.v }).collect(),
        traps: v.traps.iter().map(|t| (t.item, t.p)).collect(),
        fires: v.fires.iter().map(|f| f.p).collect(),
        drops: v.drops.iter().map(|d| (d.item, d.p)).collect(),
        me: own,
        story: v.story.clone(),
        summary: v.summary.clone(),
        flight: v.flight,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Обыскали ящик: он один просится на перестройку и выглядит обысканным, вынесенные видны с начала.
    #[test]
    fn searched_box_is_redrawn_alone() {
        let mut s = Session::here(Setup::new(3, &Rules::standard())).unwrap();
        let look = |s: &Session, c: Cell| s.marks().get(&home_of(c)).and_then(|l| l.iter().find(|m| m.0 == c)).map_or(Mark::Shut, |m| m.1);
        let Source::Here(g) = &s.from else { unreachable!() };
        let bare = g.c.boxes.iter().map(|b| b.0).find(|c| g.bare(*c)).unwrap();
        let mut full: Vec<Cell> = g.loot.iter().filter(|l| !l.1.is_empty()).map(|l| *l.0).collect();
        full.sort_unstable();
        assert_eq!((look(&s, bare), look(&s, full[0])), (Mark::Bare, Mark::Shut));
        s.take_restocked();
        for (n, take) in [(0, false), (1, true)] {
            let Source::Here(g) = &mut s.from else { unreachable!() };
            g.opened.insert(full[n]);
            if take {
                g.loot.get_mut(&full[n]).unwrap().clear();
            }
            s.restock();
            assert_eq!(s.take_restocked(), [full[n]]);
            assert_eq!(look(&s, full[n]), if take { Mark::Empty } else { Mark::Kept });
        }
        s.restock();
        assert!(s.take_restocked().is_empty());
    }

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
        assert_eq!(v[0], Sign { mark: Glyph::Blood, text: "Кровь идёт".into(), bad: true });
        assert_eq!(v[1], Sign { mark: Glyph::Cold, text: "Мёрзнете, 35,5°".into(), bad: false });
    }

    /// Число у оружия: заряжено и в запасе. У лука заряда нет, у ножа нет ничего.
    #[test]
    fn ammo_counts_rounds() {
        let (mut p, r) = man();
        assert_eq!(ammo(&p, &r), None);
        p.put(Item::Pistol, 1, Some(Thing { load: 5, ..Thing::new(Item::Pistol) }));
        for (i, n) in [(Item::Ammo, 12), (Item::Arrow, 7), (Item::SportBow, 1), (Item::Knife, 1)] {
            p.put(i, n, r.weapon(i).map(|_| Thing::new(i)));
        }
        let mut with = |i: Item| {
            p.wield(i, None);
            ammo(&p, &r)
        };
        assert_eq!((with(Item::Pistol), with(Item::SportBow), with(Item::Knife)), (Some((Some(5), 12)), Some((None, 7)), None));
    }

    /// Строка на каждую занятую ячейку. Два ножа лежат отдельно. Испорченное видно, полоска есть только у того, что расходуется.
    #[test]
    fn rows_cover_cells() {
        let (mut p, r) = man();
        p.put(Item::Axe, 1, Some(Thing { wear: 0.4, ..Thing::new(Item::Axe) }));
        p.put(Item::Axe, 1, None);
        p.put(Item::Can, 2, None);
        p.put(Item::Bread, 1, Some(Thing { until: 5.0, ..Thing::new(Item::Bread) }));
        (0..2).for_each(|_| p.put(Item::Backpack, 1, None));
        let v = rows(&p, &r, 9.0, |_| false);
        assert_eq!(v.iter().map(|r| (r.cell, r.item, r.n)).collect::<Vec<_>>(), [(0, Item::Axe, 1), (1, Item::Axe, 1), (9, Item::Can, 2), (10, Item::Bread, 1), (11, Item::Backpack, 1), (12, Item::Backpack, 1)]);
        assert!(v[0].held && v[0].left == Some(0.4) && v[0].deed.is_none() && !v[1].held && v[1].deed.is_some());
        assert!(v[3].rotten && v[3].deed.as_ref().is_some_and(|d| d.text == "Съесть испорченное"));
        assert_eq!((v[2].left, v[4].worn, v[5].worn), (None, true, false));
    }
}
