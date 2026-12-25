//! Выживший: тело, движение, голод, жажда, силы.
use crate::arms::Blow;
use crate::deeds::ledge;
use crate::*;

/// Действие, которое держат кнопкой.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Job {
    StartCar,
    /// Номер способа в `rules.ways.list`.
    Lock(usize),
    Unboard,
    Search,
    Smear,
    /// Съесть, выпить или применить лекарство.
    Use(Item),
    /// Набрать бутылку; true — из крана.
    Fill(bool),
    /// Попить без бутылки; true — из крана.
    Sip(bool),
    /// Перелезть через препятствие в два блока.
    Vault,
    Reload,
    /// Поставить ловушку.
    Place(Item),
    /// Прибить доску к двери или окну.
    Board,
    /// Поднять упавшего товарища: его номер.
    Revive(usize),
    /// Поднять камень с насыпи.
    Stone,
    /// Убрать вещь с полосы: номер в `Field::junk`.
    Haul(usize),
    /// Заложить досками проём: номер в `Field::gaps`.
    Wall(usize),
    /// Включить прожекторы, запустить мотор, взлететь.
    Lamps,
    Ignite,
    /// Подпереть дверь шкафом.
    Prop,
    /// Спустить верёвку и смотать её.
    Rope,
    Coil,
    /// Посмотреть под ковриком.
    Mat,
}
impl Job {
    /// Идёт само после нажатия, держать кнопку не нужно.
    pub fn auto(self) -> bool {
        matches!(self, Job::Use(_) | Job::Vault | Job::Reload | Job::Place(_) | Job::Board | Job::Wall(_) | Job::Prop | Job::Rope)
    }
    /// Можно идти шагом, не прерывая: есть и пить на ходу удобно, перевязываться нет.
    pub fn mobile(self, r: &Rules) -> bool {
        self == Job::Reload || matches!(self, Job::Use(i) if !r.item(i).medicine() && !r.item(i).cook && r.item(i).uses == 0)
    }
    /// Подпись над полосой прогресса.
    pub fn label(self, r: &Rules) -> &str {
        match self {
            Job::StartCar => "Завожу",
            Job::Lock(k) => &r.ways.list[k].how,
            Job::Unboard => "Снимаю доски",
            Job::Search => "Обыскиваю",
            Job::Smear => "Мажусь слизью",
            Job::Use(i) => &r.item(i).name,
            Job::Fill(_) => "Набираю воду",
            Job::Sip(_) => "Пью",
            Job::Vault => "Перелезаю",
            Job::Reload => "Перезаряжаю",
            Job::Place(_) => "Ставлю",
            Job::Board => "Заколачиваю",
            Job::Revive(_) => "Поднимаю товарища",
            Job::Stone => "Беру камень",
            Job::Haul(_) => "Убираю с полосы",
            Job::Wall(_) => "Закладываю проём",
            Job::Lamps => "Завожу генератор",
            Job::Ignite => "Запускаю мотор",
            Job::Prop => "Двигаю шкаф",
            Job::Rope => "Креплю верёвку",
            Job::Coil => "Сматываю верёвку",
            Job::Mat => "Смотрю под ковриком",
        }
    }
}

/// Действие с удержанием: где, что, сколько уже, сколько надо.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Act {
    pub at: Cell,
    pub job: Job,
    pub done: f32,
    pub need: f32,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Player {
    pub p: V3,
    /// На сколько нарисованная земля выше блоков под ногами (`world::ground`): глаза сдвинуты вместе с ней.
    pub lift: f32,
    pub vy: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub ground: bool,
    pub crouch: bool,
    /// Ползёт: помещается в щель высотой в блок.
    pub prone: bool,
    pub running: bool,
    pub moving: bool,
    pub wet: bool,
    pub light: bool,
    pub hp: f32,
    pub food: f32,
    pub water: f32,
    pub stamina: f32,
    /// Усталость: 0 — выспался, 50 — сутки без сна, 100 — двое.
    pub tired: f32,
    /// Температура тела.
    pub heat: f32,
    /// Насколько мокрая одежда.
    pub soaked: f32,
    pub asleep: Option<Sleep>,
    pub health: Health,
    #[serde(with = "counts")]
    pub bag: [u32; ITEMS],
    /// Состояние тех вещей из bag, у которых оно есть. Меняются только вместе: `put` и `take`.
    pub things: Vec<Thing>,
    pub weapon: Option<Item>,
    /// Что полетит при броске.
    pub toss: Item,
    /// Насколько натянут лук, от 0 до 1.
    pub draw: f32,
    /// Увод ствола после выстрелов, радианы. Клиент может поднять на столько же прицел.
    pub kick: f32,
    /// Насколько оружие поднято к глазам, от 0 до 1. Хранить незачем: поднимут снова.
    #[serde(skip)]
    pub sight: f32,
    /// Сколько ещё секунд пахнет ульем.
    pub slime: f32,
    /// Сколько секунд до следующего удара или выстрела.
    pub swing: f32,
    /// Замах, который ещё не долетел.
    pub blow: Option<Blow>,
    pub hurt: f32,
    /// Лежит без сил: сколько ещё секунд товарищ может его поднять.
    pub fallen: Option<f32>,
    /// Умер до конца партии. Остальные играют дальше, он смотрит за ними.
    pub down: bool,
    /// Когда выбыл, по `Game::lived`.
    pub fell: Option<f64>,
    /// Не играет: сколько ещё секунд его ждут, если остальные упадут. Хранить незачем: кто на связи, знает сервер.
    #[serde(skip)]
    pub away: Option<f32>,
    pub act: Option<Act>,
    pub kills: u32,
    /// Последние сообщения игроку.
    pub log: VecDeque<(f32, String)>,
    /// Прочитанные записки и места, о которых в них сказано.
    pub journal: Vec<(String, Option<Cell>)>,
    /// Двери, от которых есть ключ: нижние клетки.
    pub keys: Vec<Cell>,
    /// Способ открывать, который игрок выбрал сам: номер в `rules.ways.list`.
    pub way: Option<u8>,
    /// Пройдено с прошлого звука шага.
    pub step: f32,
    /// О каких порогах уже предупредили.
    pub(crate) warned: u8,
}

impl Player {
    pub fn new(p: V3, r: &Rules) -> Self {
        let s = &r.needs.start;
        Player {
            p,
            lift: 0.0,
            vy: 0.0,
            yaw: 0.0,
            pitch: 0.0,
            ground: true,
            crouch: false,
            prone: false,
            running: false,
            moving: false,
            wet: false,
            light: false,
            hp: s.hp,
            food: s.food,
            water: s.water,
            stamina: s.stamina,
            tired: s.tired,
            heat: 36.6,
            soaked: 0.0,
            asleep: None,
            health: Health::default(),
            bag: [0; ITEMS],
            things: vec![],
            weapon: None,
            toss: Item::Bottle,
            draw: 0.0,
            kick: 0.0,
            sight: 0.0,
            slime: 0.0,
            swing: 0.0,
            blow: None,
            hurt: 0.0,
            fallen: None,
            down: false,
            fell: None,
            away: None,
            act: None,
            kills: 0,
            log: VecDeque::new(),
            journal: vec![],
            keys: vec![],
            way: None,
            step: 0.0,
            warned: 0,
        }
    }
    pub fn eye(&self) -> V3 {
        // Лёжа на склоне глаза не уходят внутрь блока.
        [self.p[0], self.p[1] + (self.lift + if self.prone { 0.45 } else if self.crouch { 1.05 } else { 1.62 }).max(0.15), self.p[2]]
    }
    /// Что видят тела: голова и грудь стоящего, у присевшего и лежащего только то, что не выше груди.
    pub fn aim(&self) -> [V3; 2] {
        let at = |y: f32| [self.p[0], self.p[1] + y, self.p[2]];
        if self.prone { [at(0.3); 2] } else if self.crouch { [at(0.7); 2] } else { [at(1.62), at(0.7)] }
    }
    pub fn dir(&self) -> V3 {
        let (s, c) = math::sin_cos(self.yaw);
        let (ps, pc) = math::sin_cos(self.pitch);
        [-s * pc, ps, -c * pc]
    }
    /// В игре и на ногах: не лежит и не умер.
    pub fn up(&self) -> bool {
        !self.down && self.fallen.is_none() && self.away.is_none()
    }
    pub fn has(&self, i: Item) -> u32 {
        self.bag[i as usize]
    }
}

impl Game {
    pub fn say(&mut self, k: usize, s: impl Into<String>) {
        let log = &mut self.players[k].log;
        log.push_back((self.time, s.into()));
        if log.len() > 6 {
            log.pop_front();
        }
    }

    pub fn hurt(&mut self, k: usize, d: f32) {
        let me = &mut self.players[k];
        me.hp -= d;
        me.hurt = 1.0;
        let p = me.p;
        self.fx.push((Fx::Hurt, p));
    }

    /// Ход игрока k: движение по общей с сетевым клиентом физике, потом его последствия в том же порядке.
    pub(crate) fn player(&mut self, k: usize, dt: f32, i: &Input) {
        let mut made = vec![];
        walk(&mut self.players[k], &self.c.w, &self.rules, dt, i, &mut made);
        for m in made {
            match m {
                Made::Step(p) => self.fx.push((Fx::Step, p)),
                Made::Noise(p, s, r) => self.noise(p, s, r),
                Made::Fall(p, d) => {
                    self.fell(k, d);
                    self.sound(p, Sound::Fall);
                }
            }
        }
        self.wither(k, dt);
        self.ail(k, dt);
        fade(&mut self.players[k], &self.rules, dt);
    }
}

/// Запах слизи, замах и вспышка боли убывают сами.
pub(crate) fn fade(me: &mut Player, r: &Rules, dt: f32) {
    let slime = &r.needs.slime;
    me.slime = (me.slime - dt * if me.wet { slime.fade_wet } else { slime.fade }).max(0.0);
    me.swing = (me.swing - dt).max(0.0);
    me.hurt = (me.hurt - dt * 1.5).max(0.0);
}

/// Последствия шага движения.
pub enum Made {
    /// Звук шага для графики.
    Step(V3),
    /// Шум, который слышит улей, и его радиус.
    Noise(V3, Sound, f32),
    /// Жёсткое приземление и урон от него.
    Fall(V3, f32),
}

/// Тело человека в этой позе задевает блоки. Ветви на уровне груди и головы он раздвигает: иначе нижние лапы ели
/// не дают подняться на ровный с виду склон.
fn hits(w: &World, me: &Player, p: V3) -> bool {
    let h = if me.prone { 0.8 } else if me.crouch { 1.25 } else { 1.75 };
    let lo = cell([p[0] - 0.3, p[1] + 0.001, p[2] - 0.3]);
    let hi = cell([p[0] + 0.3, p[1] + h, p[2] + 0.3]);
    (lo[0]..=hi[0]).any(|x| (lo[1]..=hi[1]).any(|y| (lo[2]..=hi[2]).any(|z| {
        let b = w.get([x, y, z]);
        b.solid() && !(y > lo[1] && b.leafy())
    })))
}

/// Человека ведёт вещь, которую он тянет: сдвиг по земле, пока не упрётся.
pub(crate) fn shove(me: &mut Player, w: &World, by: [f32; 2]) {
    for (a, v) in [(0, by[0]), (2, by[1])] {
        let mut n = me.p;
        n[a] += v;
        if !hits(w, me, n) {
            me.p = n;
            me.moving |= v != 0.0;
        }
    }
}
/// Шаг с верёвки из a в b: остаётся в том же столбце или под ногами будет опора.
fn footing(w: &World, a: V3, b: V3) -> bool {
    let (a, b) = (cell(a), cell([b[0], b[1] + 0.1, b[2]]));
    (a[0], a[2]) == (b[0], b[2]) || (1..=2).any(|d| w.get([b[0], b[1] - d, b[2]]).solid())
}

/// Есть ли человеку место там, где он стоит или лежит.
pub(crate) fn fits(w: &World, me: &Player) -> bool {
    !hits(w, me, me.p)
}

/// На сколько блоков нарисованная земля может опуститься за один шаг человека.
const CLIFF: f32 = 0.6;

/// Нарисованная земля, на которой стоит человек, раньше стоявший на высоте was. Если она далеко внизу под центром тела,
/// это край крыши или машины, а ноги ещё на нём: склон и лестница так резко не уходят.
fn tread(w: &World, p: V3, was: f32) -> Option<f32> {
    let own = w.get(cell([p[0], p[1] - 0.5, p[2]])).solid();
    ground::surface(&|c| w.get(c), p).filter(|s| own || was - s < CLIFF)
}

/// Поднимается ли человек на этот блок шагом, если идёт на него в сторону d. Блок стоит на уровне ног, над ним свободно.
/// Шагом идут по лестнице, склону, крыльцу и скату. На перила, парапет, забор, машину и мебель запрыгивают.
fn stride(w: &World, c: Cell, d: [i32; 2]) -> bool {
    use B::*;
    // Блок в s клетках дальше по ходу и на y выше.
    let get = |s: i32, y: i32| w.get([c[0] + d[0] * s, c[1] + y, c[2] + d[1] * s]);
    let b = get(0, 0);
    // Склон и дорога нарисованы скатом.
    if b == Stair || matches!(ground::soil(b), Some(ground::Soil::Soft | ground::Soil::Road)) {
        return true;
    }
    // Порог и крыльцо: на этом блоке стоит дверь или с него в неё входят.
    let porch = || [[0; 3]].iter().chain(&world::TURNS).any(|t| w.get([c[0] + t[0], c[1] + 1, c[2] + t[2]]).door() && !w.get([c[0] + t[0], c[1], c[2] + t[2]]).door());
    // Скат крыши, рампа и трибуна: дальше ступень из того же материала или такая же только что пройдена.
    // Поэтому на конёк со ската поднимаются, а на парапет плоской крыши нет.
    let pitch = || {
        (b.bearing() || b.planking() || matches!(b, Roof | RoofR))
            && ((1..=2).any(|s| get(s, 1) == b && !get(s, 2).solid() && get(s - 1, 0).solid()) || (2..=3).any(|s| get(-s, -2) == b && !get(-s, -1).solid() && get(-1, -1) == b))
    };
    // За бортиком в один блок снова ниже, за ступенью нет.
    let broad = get(1, 0).solid();
    broad && (b.floor() || matches!(b, Paver | Granite) || get(-1, -1) == Stair && !b.thing()) || porch() || pitch()
}

/// Мешает ли человеку, который идёт в клетку n вдоль d, что-то, на что шагом не подняться.
fn barred(w: &World, n: V3, d: [i32; 2]) -> bool {
    let (lo, hi) = (cell([n[0] - 0.3, n[1] + 0.001, n[2] - 0.3]), cell([n[0] + 0.3, n[1], n[2] + 0.3]));
    (lo[0]..=hi[0]).any(|x| (lo[2]..=hi[2]).any(|z| w.get([x, lo[1], z]).solid() && !stride(w, [x, lo[1], z], d)))
}

/// Стоит ли прямо на пути преграда в один блок, на которую надо запрыгнуть. По этому прыгают боты.
pub fn hop(me: &Player, w: &World, yaw: f32) -> bool {
    let (s, c) = math::sin_cos(yaw);
    me.ground
        && [(0, -s), (2, -c)].into_iter().filter(|v| v.1.abs() > 0.3).any(|(ax, v)| {
            let mut n = me.p;
            n[ax] += v.signum() * 0.15;
            let d = if ax == 0 { [v.signum() as i32, 0] } else { [0, v.signum() as i32] };
            let up = [n[0], n[1] + 1.0, n[2]];
            hits(w, me, n) && !hits(w, me, up) && barred(w, n, d)
        })
}

/// Движение и силы одного человека за шаг. Зависит только от него самого, блоков и ввода, без случайных чисел:
/// сетевой клиент предсказывает своё движение этой же функцией, а сервер его проверяет.
/// Голод, раны и болезни считает `Game`: их клиент получает готовыми.
pub fn walk(me: &mut Player, w: &World, rules: &Rules, dt: f32, i: &Input, out: &mut Vec<Made>) {
    let n = &rules.needs;
    // Груз и больные ноги замедляют, усталость не даёт отдышаться.
    let over = me.over(rules);
    let slow = (1.0 - n.load.slow * over) * me.health.pace();
    let vigor = me.vigor(rules);
    let can_run = me.health.can_run();
    me.yaw = i.yaw;
    me.pitch = i.pitch;
    me.light = i.light;
    // Встаёт, только если над головой есть место.
    let lie = i.crawl || me.asleep.is_some();
    if me.prone && !lie {
        me.prone = false;
        me.crouch = true;
        if hits(w, me, me.p) {
            me.prone = true;
        }
    } else if lie && !me.wet {
        me.prone = true;
        me.crouch = true;
    }
    if !me.prone {
        if me.crouch && !i.crouch {
            me.crouch = false;
            if hits(w, me, me.p) {
                me.crouch = true;
            }
        } else {
            me.crouch = i.crouch;
        }
    }
    let (pos, stood) = (me.p, me.lift);
    let wet = w.get(cell([pos[0], pos[1] + 0.6, pos[2]])) == B::Water;
    me.wet = wet;
    let len = (i.go[0].powi(2) + i.go[1].powi(2)).sqrt();
    let busy = me.act.is_some_and(|a| !a.job.mobile(rules));
    let eating = me.act.is_some();
    me.moving = len > 0.1 && !busy;
    let aims = aiming(me, rules, i) && !wet;
    me.running = me.moving && i.run && !aims && can_run && !eating && !me.crouch && !wet && me.stamina > n.stamina.run_min;
    // За верёвку держатся: с неё сходят на подоконник, балкон или землю, а не в пустоту.
    let held = !me.ground && [0.5, -0.5].iter().any(|y| w.get(cell([pos[0], pos[1] + y, pos[2]])) == B::Rope);
    // С верха лестницы шагает на уступ рядом: на бортик крыши или край площадки.
    let rung = [0.5, -0.5].iter().any(|y| w.get(cell([pos[0], pos[1] + y, pos[2]])) == B::Ladder);
    // Поднять оружие к глазам нужно время, опускают его быстрее. С ним у глаз не бегут, а идут осторожно.
    let raise = me.weapon.and_then(|w| rules.weapon(w)).map_or(0.2, |w| w.raise.max(0.05));
    me.sight = if aims { (me.sight + dt / raise).min(1.0) } else { (me.sight - dt / 0.16).max(0.0) };
    let speed = slow * (1.0 - 0.4 * me.sight) * if wet { 1.9 } else if me.prone { 0.8 } else if me.crouch { 1.6 } else if me.running { 5.6 } else { 3.2 };
    let s = &n.stamina;
    let use_up = if me.running { s.run } else if wet { s.swim } else if me.moving { s.walk } else { s.rest };
    let use_up = if use_up > 0.0 { use_up * vigor } else { use_up * (1.0 + over) };
    me.stamina = (me.stamina + use_up * dt).clamp(0.0, 100.0);
    if me.moving {
        let (s, c) = math::sin_cos(i.yaw);
        let (r, f) = (i.go[0] / len.max(1.0), i.go[1] / len.max(1.0));
        let v = [(c * r - s * f) * speed * dt, (-s * r - c * f) * speed * dt];
        for a in 0..2 {
            let ax = a * 2;
            let mut n = me.p;
            n[ax] += v[a];
            if held && !footing(w, me.p, n) {
                continue;
            }
            if !hits(w, me, n) {
                me.p = n;
            } else if wet || rung && !me.ground || me.ground && !barred(w, n, if a == 0 { [v[a].signum() as i32, 0] } else { [0, v[a].signum() as i32] }) {
                // На ступеньку заходит сам.
                n[1] = (n[1] + 0.02).floor() + 1.0;
                let mut up = me.p;
                up[1] = n[1];
                if !hits(w, me, n) && !hits(w, me, up) {
                    me.p = n;
                }
            }
        }
        me.step += speed * dt;
        if me.step > if me.running { 2.6 } else { 1.9 } {
            me.step = 0.0;
            let (p, ground, crouch, running) = (me.p, me.ground, me.crouch, me.running);
            if ground && !crouch {
                out.push(Made::Step(p));
            }
            // С тяжёлой сумкой шаги слышно дальше.
            let s = if running { Sound::Stomp } else { Sound::Steps };
            if running || !crouch {
                // И по воде тоже.
                let splash = if w.get(cell([p[0], p[1] + 0.2, p[2]])) == B::Puddle { rules.ways.splash } else { 1.0 };
                out.push(Made::Noise(p, s, rules.sound(s).radius * (1.0 + n.load.loud * over) * splash));
            }
        }
    }
    let at = cell([me.p[0], me.p[1] + 0.5, me.p[2]]);
    let climb = [[0, 0, 0], [0, -1, 0]].iter().any(|o| w.get([at[0] + o[0], at[1] + o[1], at[2] + o[2]]).grip());
    let head = w.get(cell([me.p[0], me.p[1] + 1.35, me.p[2]])) == B::Water;
    // Через препятствие в два блока перелезает руками (deeds.rs), а не прыжком.
    let vault = i.jump && ledge(me, w, rules, i).is_some();
    if climb && !wet {
        // По лестнице: вперёд и взгляд вверх поднимают, взгляд вниз опускает.
        let up = if i.go[1] > 0.1 && !busy {
            if me.pitch > -0.45 { 2.8 } else { -2.8 }
        } else if i.jump {
            2.8
        } else if i.go[1] < -0.1 && !me.ground {
            -2.8
        } else {
            0.0
        };
        me.vy = up;
    } else if wet {
        me.vy += ((if head { 2.2 } else { -0.4 }) - me.vy) * (dt * 4.0).min(1.0);
    } else {
        if i.jump && !vault && me.ground && !me.crouch && me.stamina > s.jump_min {
            me.vy = 7.4;
            me.stamina -= s.jump;
        } else if me.ground && me.moving {
            // Вниз по лестнице и склону сходит, а не падает с каждой ступени: иначе бегущий летит над ними и цепляет потолок.
            let under = |y: f32| [me.p[0], me.p[1] - y, me.p[2]];
            if tread(w, me.p, pos[1] + stood).is_some() && !hits(w, me, under(0.05)) && !hits(w, me, under(1.0)) && hits(w, me, under(1.05)) {
                me.p = under(1.0);
            }
        }
        me.vy = (me.vy - 22.0 * dt).max(-30.0);
    }
    let mut np = me.p;
    np[1] += me.vy * dt;
    me.ground = false;
    if hits(w, me, np) {
        if me.vy < 0.0 {
            me.ground = true;
            np[1] = np[1].ceil();
            if !hits(w, me, np) {
                me.p = np;
            }
            if me.vy < -n.fall.safe {
                let (d, p) = ((-me.vy - n.fall.safe) * n.fall.damage, me.p);
                out.push(Made::Fall(p, d));
            }
        }
        me.vy = 0.0;
    } else {
        me.p = np;
    }
    // Идущий держится нарисованной земли, и сходя со ступеньки тоже. В прыжке сдвиг тает, у земли появляется снова.
    let land = if me.ground { tread(w, me.p, pos[1] + stood) } else { ground::surface(&|c| w.get(c), me.p).filter(|s| me.vy <= 0.0 && me.p[1] + me.lift - s < 0.12) };
    match land {
        Some(s) if !wet => me.lift = s - me.p[1],
        _ => me.lift -= me.lift * (dt * 6.0).min(1.0),
    }
}

/// Целится ли: стрелковое в руках, и руки не заняты другим.
fn aiming(me: &Player, r: &Rules, i: &Input) -> bool {
    i.aim && me.act.is_none() && me.asleep.is_none() && me.weapon.and_then(|w| r.weapon(w)).is_some_and(|w| !w.melee())
}

/// Счётчики по предметам. serde сам умеет массивы только до 32 чисел, а предметов будет больше.
mod counts {
    use serde::de::{Deserializer, Error, SeqAccess, Visitor};
    use serde::ser::{SerializeTuple, Serializer};

    pub fn serialize<S: Serializer, const N: usize>(v: &[u32; N], s: S) -> Result<S::Ok, S::Error> {
        let mut t = s.serialize_tuple(N)?;
        v.iter().try_for_each(|x| t.serialize_element(x))?;
        t.end()
    }

    pub fn deserialize<'de, D: Deserializer<'de>, const N: usize>(d: D) -> Result<[u32; N], D::Error> {
        struct Counts<const N: usize>;
        impl<'de, const N: usize> Visitor<'de> for Counts<N> {
            type Value = [u32; N];
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                write!(f, "{N} чисел")
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut a: A) -> Result<[u32; N], A::Error> {
                let mut v = [0; N];
                for (n, x) in v.iter_mut().enumerate() {
                    *x = a.next_element()?.ok_or_else(|| A::Error::invalid_length(n, &self))?;
                }
                Ok(v)
            }
        }
        d.deserialize_tuple(N, Counts)
    }
}
